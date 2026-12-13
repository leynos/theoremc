//! Regression tests for fixture package naming and suffix reservation.

use std::collections::HashSet;
use std::sync::{Arc, Barrier};

use camino::Utf8Path;
use cap_std::{ambient_authority, fs_utf8::Dir};

use super::{
    Claim, FixtureLock, LockText, PackageName, Reservations, Suffix, entry_matches,
    first_unused_suffix, seeded_lock, suffix_is_taken, unique_suffix, with_unique_package_name,
};

/// Opens a scratch directory as the shared target a reservation lives in.
///
/// Each test keeps the returned `TempDir` alive for its own full lifetime.
fn scratch_target() -> (tempfile::TempDir, camino::Utf8PathBuf) {
    let temp = tempfile::tempdir().expect("temp dir");
    let root = Utf8Path::from_path(temp.path())
        .expect("temp dir path is UTF-8")
        .to_path_buf();
    (temp, root)
}

/// Runs `count` allocators that all offer the same `offered` names, starting
/// together on a barrier, and returns the suffixes they reserved.
fn race_allocators(target: &Utf8Path, count: usize, offered: &[String]) -> HashSet<Suffix> {
    let gate = Arc::new(Barrier::new(count));
    let mut workers = Vec::with_capacity(count);
    for _ in 0..count {
        let thread_gate = Arc::clone(&gate);
        let thread_target = target.to_path_buf();
        let thread_offered = offered.to_vec();
        workers.push(std::thread::spawn(move || {
            // Reach the barrier before any fallible setup. A worker that
            // panicked in `Reservations::open_or_create` would otherwise never arrive,
            // and the remaining workers would block forever in `wait` while
            // the parent joins them.
            thread_gate.wait();
            let reservations =
                Reservations::open_or_create(&thread_target).expect("open the reservation root");
            let mut candidates =
                thread_offered
                    .into_iter()
                    .map(Suffix::new)
                    .chain(std::iter::repeat_with(|| {
                        Suffix::new(format!("spare-{}", unique_suffix()))
                    }));
            first_unused_suffix(
                || candidates.next().expect("an endless candidate stream"),
                |candidate| reservations.claim(candidate),
            )
            .expect("every allocator must eventually reserve a name")
        }));
    }
    workers
        .into_iter()
        .map(|worker| worker.join().expect("the allocator thread must not panic"))
        .collect()
}

/// Checks that only the `[package]` name is rewritten.
#[test]
fn renames_only_the_package_name() {
    let manifest = concat!(
        "[package]\nname = \"fixture\"\nversion = \"0.1.0\"\n\n",
        "[dependencies]\nname = { path = \"other\" }\n",
        "[dependencies.renamed]\nname = \"not-the-package\"\n",
    );

    let (renamed, name) = with_unique_package_name(manifest, &Suffix::new("abc_1"))
        .expect("the manifest names its package");

    assert_eq!(
        name, "fx_abc_1",
        "the fixture package must be renamed uniquely"
    );
    assert!(
        renamed.contains("[package]\nname = \"fx_abc_1\"\nversion = \"0.1.0\""),
        "only the package name must change, got:\n{renamed}",
    );
    assert!(
        renamed.contains("name = { path = \"other\" }"),
        "dependency keys must survive, got:\n{renamed}",
    );
    assert!(
        renamed.contains("name = \"not-the-package\""),
        "dependency table names must survive, got:\n{renamed}",
    );
}

/// Checks that a repeated `name` key keeps the first assignment.
#[test]
fn renames_the_first_package_name_when_two_appear() {
    let manifest = "[package]\nname = \"a\"\nname = \"b\"\n";

    let (renamed, name) = with_unique_package_name(manifest, &Suffix::new("s"))
        .expect("the manifest names its package");

    assert_eq!(name, "fx_s", "the first package name must be rewritten");
    assert!(
        renamed.contains("name = \"b\""),
        "a later duplicate must be left alone, got:\n{renamed}",
    );
}

/// Checks that a manifest without a package name is an error.
#[test]
fn rejects_a_manifest_that_names_no_package() {
    let result = with_unique_package_name("[dependencies]\nname = \"x\"\n", &Suffix::new("s"));

    assert_eq!(
        result,
        Err("fixture manifest must name its package".to_owned()),
        "a manifest without a [package] name must be rejected",
    );
}

/// Checks that two allocations in one process differ.
#[test]
fn two_fixtures_never_share_a_suffix() {
    assert_ne!(
        unique_suffix(),
        unique_suffix(),
        "two suffixes in one process must differ by sequence number",
    );
}

/// Checks that a thousand allocations in one process stay distinct.
#[test]
fn a_thousand_suffixes_in_one_process_are_all_distinct() {
    let suffixes: HashSet<Suffix> = (0..1000).map(|_| unique_suffix()).collect();

    assert_eq!(
        suffixes.len(),
        1000,
        "a thousand suffixes must all be distinct"
    );
}

/// Checks that the suffix carries the process id, so concurrent processes differ.
#[test]
fn the_suffix_carries_the_process_id_so_concurrent_runs_cannot_collide() {
    let suffix = unique_suffix();

    assert!(
        suffix
            .as_str()
            .starts_with(&format!("{:x}_", std::process::id())),
        "{suffix} must begin with this process's id",
    );
}

/// Checks that a name stays short enough for the derived file names.
#[test]
fn a_fixture_name_stays_short_enough_for_the_files_tools_derive_from_it() {
    let (_, name) = with_unique_package_name("[package]\nname = \"x\"\n", &unique_suffix())
        .expect("the manifest names its package");

    assert!(name.len() <= 20, "{name} is too long to be a safe prefix");
}

/// Checks that a suffix a stale build directory holds is skipped.
#[test]
fn a_suffix_a_stale_build_directory_already_uses_is_skipped() {
    let mut offered = ["taken", "also_taken", "free"].into_iter().map(Suffix::new);

    let chosen = first_unused_suffix(
        || offered.next().expect("a free suffix is offered"),
        |suffix| {
            Ok(if suffix.as_str().ends_with("taken") {
                Claim::Taken
            } else {
                Claim::Reserved
            })
        },
    );

    assert_eq!(
        chosen,
        Ok(Suffix::new("free")),
        "a claimed suffix must be passed over for the next candidate",
    );
}

/// Checks that a failed scan fails the allocation rather than guessing.
#[test]
fn a_scan_that_fails_stops_the_allocation_instead_of_calling_the_name_free() {
    let chosen = first_unused_suffix(|| Suffix::new("any"), |_| Err("cannot read".to_owned()));

    assert_eq!(
        chosen,
        Err("cannot read".to_owned()),
        "a scan that cannot run must not report a name free",
    );
}

/// A suffix another allocator already reserved is skipped.
#[test]
fn a_pre_existing_reservation_marker_is_skipped() {
    let (_temp, root) = scratch_target();
    let reservations = Reservations::open_or_create(&root).expect("open the reservation root");
    assert_eq!(
        reservations
            .claim(&Suffix::new("already"))
            .expect("claim the first name"),
        Claim::Reserved,
        "the first claim must succeed",
    );

    let chosen = first_unused_suffix(
        {
            let mut offered = ["already", "fresh"].into_iter().map(Suffix::new);
            move || offered.next().expect("a free suffix is offered")
        },
        |candidate| reservations.claim(candidate),
    );

    assert_eq!(
        chosen,
        Ok(Suffix::new("fresh")),
        "a suffix another allocator holds must be skipped",
    );
}

/// Allocators racing on the same names receive distinct suffixes.
#[test]
fn competing_allocators_never_receive_the_same_suffix() {
    let (_temp, root) = scratch_target();
    // Every worker offers the same names first, so a non-atomic check would
    // hand the same suffix to more than one of them.
    let contested: Vec<String> = (0..8).map(|index| format!("contested{index}")).collect();

    let reserved = race_allocators(&root, 6, &contested);

    assert_eq!(
        reserved.len(),
        6,
        "six allocators must reserve six distinct suffixes, got {reserved:?}",
    );
}

/// A scan entry that vanished is absent; any other read failure is an error.
///
/// The seam takes the entry result directly, so the classification is exercised
/// without depending on a concurrent clean-up happening at the right moment.
#[test]
fn a_vanished_scan_entry_is_absent_and_other_errors_fail_closed() {
    let build = Utf8Path::new("/fixture/target/debug/build");
    let vanished = entry_matches(
        Err(std::io::Error::from(std::io::ErrorKind::NotFound)),
        "fx_ab",
        "fx_ab-",
        build,
    );
    assert_eq!(
        vanished,
        Ok(None),
        "an entry removed during the scan is simply absent",
    );

    let denied = entry_matches(
        Err(std::io::Error::from(std::io::ErrorKind::PermissionDenied)),
        "fx_ab",
        "fx_ab-",
        build,
    );
    let error = denied.expect_err("a read failure must not read as absence");
    assert!(
        error.contains(build.as_str()),
        "the error must name the build path: {error}",
    );
    assert!(
        error.contains("permission denied"),
        "the error must keep the underlying cause: {error}",
    );
}

/// A stale build directory in either layout takes exactly its own suffix.
///
/// The two Cargo layouts differ only in the stale path they leave behind, so one
/// body walks both without duplicating the assertions.
#[test]
fn a_stale_build_directory_takes_only_its_own_suffix() {
    for stale_path in [
        "debug/build/fx_ab_1_0001-0123abcd/out",
        "debug/build/fx_ab_1_0001/0123abcd/out",
    ] {
        let (_temp, root) = scratch_target();
        let dir = Dir::open_ambient_dir(&root, ambient_authority()).expect("open temp dir");
        dir.create_dir_all(stale_path)
            .expect("leave a stale build directory");

        assert_eq!(
            suffix_is_taken(&root, &Suffix::new("ab_1_0001")),
            Ok(true),
            "the stale directory {stale_path} must take the suffix",
        );
        assert_eq!(
            suffix_is_taken(&root, &Suffix::new("ab_1_000")),
            Ok(false),
            "a prefix of a suffix is not the suffix",
        );
        assert_eq!(
            suffix_is_taken(&root, &Suffix::new("ab_2_0001")),
            Ok(false),
            "an unrelated suffix must remain free",
        );
        assert_eq!(
            suffix_is_taken(&root.join("missing"), &Suffix::new("ab_1_0001")),
            Ok(false),
            "a target with no build directory holds nothing",
        );
    }
}

/// A claim failure other than `AlreadyExists` fails closed, naming the path.
///
/// Removing the marker root after it is opened makes `create_dir` fail with
/// `NotFound`. That is not a lost race, so it must surface as an error rather
/// than as `Taken`; otherwise a broken reservation root would silently reject
/// every suffix forever.
#[test]
fn a_claim_failure_other_than_already_exists_is_an_error() {
    let (_temp, root) = scratch_target();
    let reservations = Reservations::open_or_create(&root).expect("open the reservation root");
    Dir::open_ambient_dir(&root, ambient_authority())
        .expect("open the shared target")
        .remove_dir_all("fixture-reservations")
        .expect("remove the reservation root");

    let error = reservations
        .claim(&Suffix::new("vacant"))
        .expect_err("a missing reservation root cannot reserve a name");

    assert!(
        error.contains("reserving"),
        "the error must name the operation: {error}",
    );
    assert!(
        error.contains("fixture-reservations"),
        "the error must name the reservation path: {error}",
    );
}

#[path = "fixture_isolation_proptests.rs"]
mod proptests;
/// Checks that only the suffix a leftover directory names is taken.
#[test]
fn leftover_build_directories_make_a_suffix_taken_and_only_that_one() {
    let temp = tempfile::tempdir().expect("temp dir");
    let root = Utf8Path::from_path(temp.path()).expect("temp dir path is UTF-8");
    let dir = Dir::open_ambient_dir(root, ambient_authority()).expect("open temp dir");
    dir.create_dir_all("debug/build/fx_ab_1_0001-0123abcd/out")
        .expect("leave a stale build directory");

    assert_eq!(suffix_is_taken(root, &Suffix::new("ab_1_0001")), Ok(true));
    assert_eq!(
        suffix_is_taken(root, &Suffix::new("ab_1_000")),
        Ok(false),
        "a prefix of a suffix is not the suffix"
    );
    assert_eq!(suffix_is_taken(root, &Suffix::new("ab_2_0001")), Ok(false));
    assert_eq!(
        suffix_is_taken(&root.join("missing"), &Suffix::new("ab_1_0001")),
        Ok(false)
    );
}
/// Checks that a stale directory in the nested layout takes its suffix.
#[test]
fn a_stale_directory_in_the_nested_layout_takes_the_suffix() {
    let temp = tempfile::tempdir().expect("temp dir");
    let root = Utf8Path::from_path(temp.path()).expect("temp dir path is UTF-8");
    let dir = Dir::open_ambient_dir(root, ambient_authority()).expect("open temp dir");
    dir.create_dir_all("debug/build/fx_ab_1_0001/0123abcd/out")
        .expect("leave a stale nested build directory");

    assert_eq!(suffix_is_taken(root, &Suffix::new("ab_1_0001")), Ok(true));
    assert_eq!(suffix_is_taken(root, &Suffix::new("ab_1_000")), Ok(false));
    assert_eq!(suffix_is_taken(root, &Suffix::new("ab_2_0001")), Ok(false));
}
/// Checks that an unlistable build directory is an error, not an absence.
#[test]
fn a_build_directory_that_cannot_be_listed_is_an_error_not_an_absence() {
    let temp = tempfile::tempdir().expect("temp dir");
    let root = Utf8Path::from_path(temp.path()).expect("temp dir path is UTF-8");
    let dir = Dir::open_ambient_dir(root, ambient_authority()).expect("open temp dir");
    dir.create_dir_all("debug").expect("create debug");
    // A file where the build directory belongs: it exists, but is not a directory.
    dir.write("debug/build", "not a directory")
        .expect("write file");

    assert!(suffix_is_taken(root, &Suffix::new("ab_1_0001")).is_err());
}

/// Checks that seeding renames only the template root entry.
#[test]
fn a_seeded_lock_renames_only_the_template_root() {
    let seeded = seeded_lock(FixtureLock::BuildSupport, PackageName("fx_ab_1_0001"))
        .expect("the build-support template names its root");

    assert!(
        seeded.contains("name = \"fx_ab_1_0001\"\nversion = \"0.1.0\""),
        "the seeded lock must name the generated package:\n{seeded}",
    );
    assert!(
        !seeded.contains("name = \"build_support_fixture\""),
        "the template's own root name must not survive",
    );
    let registry = seeded.matches("source = \"registry+").count();
    let template = super::BUILD_SUPPORT_TEMPLATE
        .lock
        .matches("source = \"registry+")
        .count();
    assert_eq!(
        registry, template,
        "a rename must not add or remove a registry entry",
    );
}

/// Checks that a dependency-free seed names only the fixture.
#[test]
fn the_dependency_free_seed_names_only_the_fixture() {
    let seeded = seeded_lock(FixtureLock::DependencyFree, PackageName("fx_ab_1_0001"))
        .expect("the dependency-free template names its root");

    assert_eq!(
        seeded.matches("[[package]]").count(),
        1,
        "a fixture with no dependencies resolves nothing but itself:\n{seeded}",
    );
    assert!(
        seeded.contains("name = \"fx_ab_1_0001\""),
        "the seeded lock must name the generated package:\n{seeded}",
    );
}

/// Checks that the templates describe different dependency graphs.
#[test]
fn each_template_seeds_a_distinct_graph() {
    let support =
        seeded_lock(FixtureLock::BuildSupport, PackageName("fx_a")).expect("build-support seed");
    let macros =
        seeded_lock(FixtureLock::TheoremFileMacro, PackageName("fx_a")).expect("macro seed");

    assert_ne!(
        support, macros,
        "the two templates describe different dependency graphs",
    );
}

/// Checks that a template without its root entry is rejected.
#[test]
fn a_template_whose_root_is_missing_is_rejected() {
    let result = super::with_renamed_root(
        LockText("[[package]]\nname = \"other\"\nversion = \"0.1.0\"\n"),
        PackageName("fixture_template"),
        PackageName("fx_a"),
    );

    assert_eq!(
        result,
        Err("fixture lock names no root package \"fixture_template\"".to_owned()),
        "a template without its root cannot be seeded",
    );
}

/// Checks that a template naming its root twice is rejected.
#[test]
fn a_template_naming_its_root_twice_is_rejected() {
    let lock = concat!(
        "[[package]]\nname = \"fixture_template\"\nversion = \"0.1.0\"\n",
        "\n",
        "[[package]]\nname = \"fixture_template\"\nversion = \"0.2.0\"\n",
    );

    let result = super::with_renamed_root(
        LockText(lock),
        PackageName("fixture_template"),
        PackageName("fx_a"),
    );

    assert!(
        matches!(&result, Err(reason) if reason.contains("more than once")),
        "an ambiguous root must not be renamed, got {result:?}",
    );
}

/// Checks that a registry package sharing the root name is left alone.
#[test]
fn a_registry_package_sharing_the_root_name_is_not_renamed() {
    let lock = concat!(
        "[[package]]\nname = \"fixture_template\"\nversion = \"0.1.0\"\n",
        "source = \"registry+https://github.com/rust-lang/crates.io-index\"\n",
        "\n",
        "[[package]]\nname = \"fixture_template\"\nversion = \"0.2.0\"\n",
    );

    let seeded = super::with_renamed_root(
        LockText(lock),
        PackageName("fixture_template"),
        PackageName("fx_a"),
    )
    .expect("the source-less entry is the root");

    assert!(
        seeded.contains(concat!(
            "name = \"fixture_template\"\nversion = \"0.1.0\"\n",
            "source = \"registry+https://github.com/rust-lang/crates.io-index\"",
        )),
        "a registry package keeps its name:\n{seeded}",
    );
    assert!(
        seeded.contains("name = \"fx_a\"\nversion = \"0.2.0\""),
        "the source-less entry is the root:\n{seeded}",
    );
}
