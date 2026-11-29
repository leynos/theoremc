//! Named cases for the selection kernel over the virtual-workspace snapshot.

use pretty_assertions::assert_eq;
use rstest::{fixture, rstest};

use super::{PackageSelection, SelectionRequest, select};
use crate::workspace::MAX_ENUMERATED_VALUES;
use crate::workspace::error::{SelectionError, SpecFlag};
use crate::workspace::model::{PackageId, PackageName, WorkspaceMember, WorkspaceSnapshot};
use crate::workspace::spec::PackageSpec;

/// Build a member with a deterministic identifier and manifest path.
fn member(name: &str, version: &str) -> WorkspaceMember {
    WorkspaceMember::new(
        PackageName::new(name),
        version.parse().expect("the test version must be valid"),
        PackageId::new(name),
        camino::Utf8PathBuf::from(format!("{name}/Cargo.toml")),
    )
}

/// The virtual workspace from the `ExecPlan` with Cargo's default members.
#[fixture]
fn virtual_snapshot() -> WorkspaceSnapshot {
    WorkspaceSnapshot::new(
        camino::Utf8PathBuf::from("/fixture"),
        vec![
            member("app", "0.1.0"),
            member("foo", "0.1.0"),
            member("foo-bar", "0.1.0"),
            member("foo_bar", "0.1.0"),
        ],
        &[PackageId::new("app"), PackageId::new("foo")],
    )
    .expect("the fixture snapshot must be consistent")
}

/// The names of a selection.
fn names(selection: &PackageSelection) -> Vec<&str> {
    selection
        .members()
        .iter()
        .map(|member| member.name().as_str())
        .collect()
}

/// Parse a list of specifications, failing the test on a grammar error.
fn specs(texts: &[&str]) -> Vec<PackageSpec> {
    texts
        .iter()
        .map(|text| PackageSpec::parse(text).expect("the test specification must parse"))
        .collect()
}

#[rstest]
fn default_request_uses_cargo_default_members(virtual_snapshot: WorkspaceSnapshot) {
    let selection = select(&virtual_snapshot, &SelectionRequest::Default)
        .expect("the defaults must select two members");

    assert_eq!(names(&selection), ["app", "foo"]);
}

#[rstest]
fn explicit_packages_select_only_members(virtual_snapshot: WorkspaceSnapshot) {
    let request = SelectionRequest::Packages(specs(&["foo"]));
    let selection = select(&virtual_snapshot, &request).expect("foo is a member");

    assert_eq!(names(&selection), ["foo"]);
    assert_eq!(
        selection
            .members()
            .first()
            .map(|member| member.version().clone()),
        Some(semver::Version::new(0, 1, 0)),
        "the member foo must be 0.1.0, never a same-named non-member"
    );
}

#[rstest]
fn repeated_packages_are_deduplicated_and_sorted(virtual_snapshot: WorkspaceSnapshot) {
    let request = SelectionRequest::Packages(specs(&["foo_bar", "app", "app"]));
    let selection = select(&virtual_snapshot, &request).expect("all specifications match");

    assert_eq!(names(&selection), ["app", "foo_bar"]);
}

#[rstest]
fn workspace_request_selects_every_member(virtual_snapshot: WorkspaceSnapshot) {
    let request = SelectionRequest::Workspace { exclude: vec![] };
    let selection = select(&virtual_snapshot, &request).expect("the workspace is non-empty");

    assert_eq!(names(&selection), ["app", "foo", "foo-bar", "foo_bar"]);
}

#[rstest]
fn exclusions_are_removed_from_the_workspace(virtual_snapshot: WorkspaceSnapshot) {
    let request = SelectionRequest::Workspace {
        exclude: specs(&["foo-bar", "app"]),
    };
    let selection = select(&virtual_snapshot, &request).expect("both exclusions match");

    assert_eq!(names(&selection), ["foo", "foo_bar"]);
}

#[rstest]
fn hyphen_and_underscore_names_are_distinct(virtual_snapshot: WorkspaceSnapshot) {
    let request = SelectionRequest::Workspace {
        exclude: specs(&["foo_bar"]),
    };
    let selection = select(&virtual_snapshot, &request).expect("the exclusion matches");

    assert!(
        names(&selection).contains(&"foo-bar"),
        "excluding foo_bar must keep foo-bar: {:?}",
        names(&selection)
    );
}

#[rstest]
fn unknown_packages_report_order_and_valid_values(virtual_snapshot: WorkspaceSnapshot) {
    let request = SelectionRequest::Packages(specs(&["zzz", "fop"]));
    let error = select(&virtual_snapshot, &request).expect_err("both specifications are unknown");

    let SelectionError::Unknown(unknown) = error else {
        panic!("expected an unknown-package error, got {error:?}");
    };
    assert_eq!(unknown.flag(), SpecFlag::Package);
    assert_eq!(unknown.specs(), ["zzz", "fop"]);
    assert_eq!(unknown.specs_total(), 2);
    assert_eq!(
        unknown
            .valid_values()
            .iter()
            .map(PackageName::as_str)
            .collect::<Vec<_>>(),
        ["app", "foo", "foo-bar", "foo_bar"]
    );
    assert_eq!(unknown.valid_values_total(), 4);
}

#[rstest]
fn one_unknown_package_suggests_the_close_member(virtual_snapshot: WorkspaceSnapshot) {
    let request = SelectionRequest::Packages(specs(&["fop"]));
    let error = select(&virtual_snapshot, &request).expect_err("fop is unknown");

    let SelectionError::Unknown(unknown) = error else {
        panic!("expected an unknown-package error, got {error:?}");
    };
    assert_eq!(unknown.suggestions(), ["foo"]);
}

#[rstest]
fn unknown_exclusions_are_errors(virtual_snapshot: WorkspaceSnapshot) {
    let request = SelectionRequest::Workspace {
        exclude: specs(&["nope"]),
    };
    let error = select(&virtual_snapshot, &request).expect_err("nope matches nothing");

    let SelectionError::Unknown(unknown) = error else {
        panic!("expected an unknown-package error, got {error:?}");
    };
    assert_eq!(unknown.flag(), SpecFlag::Exclude);
    assert_eq!(unknown.specs(), ["nope"]);
}

#[rstest]
fn excluding_every_member_is_an_empty_selection(virtual_snapshot: WorkspaceSnapshot) {
    let request = SelectionRequest::Workspace {
        exclude: specs(&["app", "foo", "foo-bar", "foo_bar"]),
    };
    let error = select(&virtual_snapshot, &request).expect_err("nothing remains");

    assert!(
        matches!(error, SelectionError::Empty),
        "expected an empty selection, got {error:?}"
    );
}

#[rstest]
fn an_empty_package_list_is_an_empty_selection(virtual_snapshot: WorkspaceSnapshot) {
    let request = SelectionRequest::Packages(vec![]);
    let error = select(&virtual_snapshot, &request).expect_err("nothing is selected");

    assert!(
        matches!(error, SelectionError::Empty),
        "expected an empty selection, got {error:?}"
    );
}

#[rstest]
fn require_single_accepts_one_member(virtual_snapshot: WorkspaceSnapshot) {
    let selection = select(
        &virtual_snapshot,
        &SelectionRequest::Packages(specs(&["app"])),
    )
    .expect("one member");

    assert_eq!(
        selection
            .require_single()
            .expect("exactly one member")
            .name()
            .as_str(),
        "app"
    );
}

#[rstest]
fn require_single_rejects_several_members(virtual_snapshot: WorkspaceSnapshot) {
    let selection =
        select(&virtual_snapshot, &SelectionRequest::Default).expect("two default members");
    let error = selection
        .require_single()
        .expect_err("two members are ambiguous");

    let SelectionError::Ambiguous(ambiguous) = error else {
        panic!("expected an ambiguous error, got {error:?}");
    };
    assert_eq!(ambiguous.total(), 2);
    assert_eq!(
        ambiguous
            .names()
            .iter()
            .map(PackageName::as_str)
            .collect::<Vec<_>>(),
        ["app", "foo"]
    );
}

/// A snapshot with a deterministic number of members.
fn numbered_snapshot(count: usize) -> WorkspaceSnapshot {
    let members = (0..count)
        .map(|index| member(&format!("pkg{index:03}"), "0.1.0"))
        .collect::<Vec<_>>();
    let defaults = members
        .iter()
        .map(|member| member.id().clone())
        .collect::<Vec<_>>();
    WorkspaceSnapshot::new(camino::Utf8PathBuf::from("/fixture"), members, &defaults)
        .expect("the numbered snapshot must be consistent")
}

#[test]
fn valid_values_are_bounded_to_fifty_with_a_total() {
    let snapshot = numbered_snapshot(120);
    let request = SelectionRequest::Packages(specs(&["nope"]));
    let error = select(&snapshot, &request).expect_err("nope is unknown");

    let SelectionError::Unknown(unknown) = error else {
        panic!("expected an unknown-package error, got {error:?}");
    };
    assert_eq!(
        unknown.valid_values().len(),
        MAX_ENUMERATED_VALUES,
        "the enumeration must be bounded"
    );
    assert_eq!(unknown.valid_values_total(), 120);
    assert_eq!(
        unknown.valid_values().first().map(PackageName::as_str),
        Some("pkg000"),
        "the enumeration must start at the first name in order"
    );
    let diagnostic = unknown.diagnostic();
    assert_eq!(diagnostic.valid_values.len(), MAX_ENUMERATED_VALUES);
    assert_eq!(
        diagnostic.arguments.get("valid_values_truncated"),
        Some(&serde_json::Value::Bool(true))
    );
}

#[test]
fn unknown_specifications_are_bounded_to_fifty_with_a_total() {
    let snapshot = numbered_snapshot(4);
    let texts = (0..60)
        .map(|index| format!("missing{index:02}"))
        .collect::<Vec<_>>();
    let request =
        SelectionRequest::Packages(specs(&texts.iter().map(String::as_str).collect::<Vec<_>>()));
    let error = select(&snapshot, &request).expect_err("every specification is unknown");

    let SelectionError::Unknown(unknown) = error else {
        panic!("expected an unknown-package error, got {error:?}");
    };
    assert_eq!(unknown.specs().len(), MAX_ENUMERATED_VALUES);
    assert_eq!(unknown.specs_total(), 60);
    assert_eq!(
        unknown.specs().first().map(String::as_str),
        Some("missing00")
    );
}

#[test]
fn selection_is_invariant_under_specification_permutation() {
    let snapshot = numbered_snapshot(4);
    let forward_request = SelectionRequest::Packages(specs(&["pkg000", "pkg002", "pkg003"]));
    let backward_request = SelectionRequest::Packages(specs(&["pkg003", "pkg002", "pkg000"]));

    let forward = select(&snapshot, &forward_request).expect("all specifications match");
    let backward = select(&snapshot, &backward_request).expect("all specifications match");

    assert_eq!(names(&forward), names(&backward));
    assert_eq!(names(&forward), ["pkg000", "pkg002", "pkg003"]);
}

#[test]
fn version_specifications_select_by_component() {
    let snapshot = WorkspaceSnapshot::new(
        camino::Utf8PathBuf::from("/fixture"),
        vec![member("app", "1.4.3"), member("foo", "1.4.4")],
        &[PackageId::new("app")],
    )
    .expect("the fixture snapshot must be consistent");

    let request = SelectionRequest::Packages(specs(&["app@1.4", "foo@1.4.4"]));
    let selection = select(&snapshot, &request).expect("both specifications match");

    assert_eq!(names(&selection), ["app", "foo"]);
    let error = select(&snapshot, &SelectionRequest::Packages(specs(&["app@2"])))
        .expect_err("app is not 2.x");
    assert!(matches!(error, SelectionError::Unknown(_)));
}
