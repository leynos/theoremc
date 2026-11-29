//! Bounded exhaustive check of the selection kernel against a bitmask oracle.
//!
//! The oracle shares no code with the kernel. Members are bit positions, and
//! every combination of insertion order, default subset, package subset, and
//! exclusion subset is enumerated up to four members. The test states its
//! exact case count and requires each outcome class to occur often enough that
//! no class is vacuous.

use pretty_assertions::assert_eq;

use crate::workspace::error::{SelectionError, SpecFlag};
use crate::workspace::model::{PackageId, PackageName, WorkspaceMember, WorkspaceSnapshot};
use crate::workspace::selection::{SelectionRequest, select};
use crate::workspace::spec::PackageSpec;

/// The member names, in the order the domain grows.
const NAMES: [&str; 4] = ["foo_bar", "foo-bar", "app", "foo"];
/// The name no fixture member has.
const UNKNOWN: &str = "fop";

/// The oracle's expectation for one case.
enum Expected {
    /// The selection names, sorted ascending.
    Ok(Vec<&'static str>),
    /// The single unmatched specification.
    Unknown,
    /// The selection is empty.
    Empty,
}

/// Per-class occurrence counts.
#[derive(Debug, Default)]
struct Tally {
    cases: usize,
    ok: usize,
    unknown: usize,
    empty: usize,
    ambiguous: usize,
}

/// Build a member for one name index.
fn member(index: usize) -> WorkspaceMember {
    let name = NAMES.get(index).copied().expect("the index is in range");
    WorkspaceMember::new(
        PackageName::new(name),
        semver::Version::new(0, 1, 0),
        PackageId::new(name),
        camino::Utf8PathBuf::from(format!("{name}/Cargo.toml")),
    )
}

/// Generate every permutation of the supplied indices.
fn permutations(items: &[usize]) -> Vec<Vec<usize>> {
    if items.len() <= 1 {
        return vec![items.to_vec()];
    }
    let mut result = Vec::new();
    for (index, item) in items.iter().enumerate() {
        let mut rest = items.to_vec();
        rest.remove(index);
        for mut permutation in permutations(&rest) {
            permutation.insert(0, *item);
            result.push(permutation);
        }
    }
    result
}

/// Return whether `bit` is set in `mask`.
fn is_set(mask: u32, bit: usize) -> bool {
    (mask >> bit) & 1 == 1
}

/// Return the ascending names selected by a member mask.
fn names_of(k: usize, mask: u32) -> Vec<&'static str> {
    let mut names = (0..k)
        .filter(|index| is_set(mask, *index))
        .filter_map(|index| NAMES.get(index).copied())
        .collect::<Vec<_>>();
    names.sort_unstable();
    names
}

/// Build the specification list in descending name order for a request mask.
///
/// Slot `k` is the unknown name, so descending order differs from the
/// ascending order the selection must produce.
fn specs_of(k: usize, mask: u32) -> Vec<PackageSpec> {
    let mut slots = (0..k)
        .filter_map(|index| NAMES.get(index).copied().map(|name| (index, name)))
        .collect::<Vec<_>>();
    slots.push((k, UNKNOWN));
    slots.sort_by(|left, right| right.1.cmp(left.1));
    slots
        .into_iter()
        .filter(|(slot, _)| is_set(mask, *slot))
        .map(|(_, text)| PackageSpec::parse(text).expect("the fixture name must parse"))
        .collect()
}

/// Build the oracle expectation for one request mask.
fn expected(k: usize, mask: u32, request: RequestKind) -> Expected {
    let names_mask = mask & ((1 << k) - 1);
    let unknown = is_set(mask, k);
    match request {
        RequestKind::Packages => {
            if unknown {
                Expected::Unknown
            } else if names_mask == 0 {
                Expected::Empty
            } else {
                Expected::Ok(names_of(k, names_mask))
            }
        }
        RequestKind::Workspace => {
            if unknown {
                Expected::Unknown
            } else {
                let remaining = ((1 << k) - 1) & !names_mask;
                if remaining == 0 {
                    Expected::Empty
                } else {
                    Expected::Ok(names_of(k, remaining))
                }
            }
        }
    }
}

/// The request form under test.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RequestKind {
    /// An explicit package request.
    Packages,
    /// A workspace request with exclusions.
    Workspace,
}

/// Assert one case and record its outcome class.
fn check_case(
    snapshot: &WorkspaceSnapshot,
    request: &SelectionRequest,
    expected: &Expected,
    tally: &mut Tally,
) {
    tally.cases += 1;
    let outcome = select(snapshot, request);
    match (outcome, expected) {
        (Ok(selection), Expected::Ok(names)) => {
            tally.ok += 1;
            let actual = selection
                .members()
                .iter()
                .map(|member| member.name().as_str())
                .collect::<Vec<_>>();
            assert_eq!(&actual, names, "unexpected selection names");
            if names.len() == 1 {
                assert_eq!(
                    selection
                        .require_single()
                        .expect("a single-member selection is unambiguous")
                        .name()
                        .as_str(),
                    *names.first().expect("the selection is non-empty"),
                    "the single member must be the selected package"
                );
            } else {
                tally.ambiguous += 1;
                assert!(
                    selection.require_single().is_err(),
                    "several members must be ambiguous"
                );
            }
        }
        (Err(SelectionError::Unknown(unknown)), Expected::Unknown) => {
            tally.unknown += 1;
            assert_eq!(unknown.specs(), [UNKNOWN], "the unmatched spec must be fop");
            assert_eq!(unknown.specs_total(), 1);
        }
        (Err(SelectionError::Empty), Expected::Empty) => {
            tally.empty += 1;
        }
        (unexpected, _) => panic!("unexpected outcome: {unexpected:?}"),
    }
}

/// Enumerate every case for `k` members.
fn run_domain(k: usize, tally: &mut Tally) {
    let indices = (0..k).collect::<Vec<_>>();
    for order in permutations(&indices) {
        for default_mask in 0..(1u32 << k) {
            let members = order.iter().copied().map(member).collect::<Vec<_>>();
            let defaults = order
                .iter()
                .filter(|index| is_set(default_mask, **index))
                .map(|index| PackageId::new(NAMES.get(*index).copied().expect("in range")))
                .collect::<Vec<_>>();
            let snapshot =
                WorkspaceSnapshot::new(camino::Utf8PathBuf::from("/fixture"), members, &defaults)
                    .expect("the fixture snapshot must be consistent");

            let default_expected = if default_mask == 0 {
                Expected::Empty
            } else {
                Expected::Ok(names_of(k, default_mask))
            };
            check_case(
                &snapshot,
                &SelectionRequest::Default,
                &default_expected,
                tally,
            );
            check_package_and_workspace(k, &snapshot, tally);
        }
    }
}

/// Enumerate the package and workspace requests for one snapshot.
fn check_package_and_workspace(k: usize, snapshot: &WorkspaceSnapshot, tally: &mut Tally) {
    for mask in 1..(1u32 << (k + 1)) {
        let request = SelectionRequest::Packages(specs_of(k, mask));
        let expected = expected(k, mask, RequestKind::Packages);
        check_case(snapshot, &request, &expected, tally);
    }
    for mask in 0..(1u32 << (k + 1)) {
        let request = SelectionRequest::Workspace {
            exclude: specs_of(k, mask),
        };
        let expected = expected(k, mask, RequestKind::Workspace);
        check_case(snapshot, &request, &expected, tally);
    }
}

#[test]
fn kernel_matches_the_oracle_for_every_case_up_to_four_members() {
    let mut tally = Tally::default();
    let mut per_size = Vec::new();
    for k in 1..=4 {
        let before = tally.cases;
        run_domain(k, &mut tally);
        per_size.push(tally.cases - before);
    }

    assert_eq!(
        per_size,
        [16, 128, 1_536, 24_576],
        "each domain size must contribute its documented case count"
    );
    assert_eq!(
        tally.cases, 26_256,
        "the exhaustive domain has a fixed size"
    );
    assert!(
        tally.ok >= 100,
        "the Ok class must be non-vacuous: {}",
        tally.ok
    );
    assert!(
        tally.unknown >= 100,
        "the Unknown class must be non-vacuous: {}",
        tally.unknown
    );
    assert!(
        tally.empty >= 100,
        "the Empty class must be non-vacuous: {}",
        tally.empty
    );
    assert!(
        tally.ambiguous >= 100,
        "the Ambiguous class must be non-vacuous: {}",
        tally.ambiguous
    );
}

#[test]
fn exclusion_flags_are_reported_from_the_request_form() {
    let snapshot = WorkspaceSnapshot::new(
        camino::Utf8PathBuf::from("/fixture"),
        vec![member(0), member(1)],
        &[PackageId::new(
            NAMES.first().copied().expect("the first name exists"),
        )],
    )
    .expect("the fixture snapshot must be consistent");
    let packages = SelectionRequest::Packages(vec![
        PackageSpec::parse(UNKNOWN).expect("the spec must parse"),
    ]);
    let workspace = SelectionRequest::Workspace {
        exclude: vec![PackageSpec::parse(UNKNOWN).expect("the spec must parse")],
    };

    let SelectionError::Unknown(package_error) =
        select(&snapshot, &packages).expect_err("fop is unknown")
    else {
        panic!("expected an unknown-package error");
    };
    let SelectionError::Unknown(exclude_error) =
        select(&snapshot, &workspace).expect_err("fop is unknown")
    else {
        panic!("expected an unknown-package error");
    };
    assert_eq!(package_error.flag(), SpecFlag::Package);
    assert_eq!(exclude_error.flag(), SpecFlag::Exclude);
}
