//! Regression tests for fixture package naming.

use camino::Utf8Path;
use cap_std::{ambient_authority, fs_utf8::Dir};
use proptest::prelude::*;

use super::{
<<<<<<< ours — interstitial `file_header` (F, confidence: medium)
// refused_by: merge_ladder_exhausted · collision: `first_unused_suffix, fixture_target_dir, repository_root, suffi…`
    FixtureLockTemplate, LockText, PackageName, ensure_fixture_target_dir, first_unused_suffix,
    fixture_target_path, repository_root, seeded_lock, suffix_is_taken, unique_suffix,
    with_unique_package_name,
=======
    ensure_fixture_target_dir, first_unused_suffix, fixture_target_path, repository_root,
    suffix_is_taken, unique_suffix, with_unique_package_name,
>>>>>>> theirs — interstitial `file_header` (F, confidence: medium) · weave: run 'weave explain tests/common/fixture_isolation_tests.rs' for per-hunk detail, 'weave check' to verify your resolution
};

/// Checks that only the `[package]` name is rewritten.
#[test]
fn renames_only_the_package_name() {
    let manifest = concat!(
        "[package]\nname = \"fixture\"\nversion = \"0.1.0\"\n\n",
        "[dependencies]\nname = { path = \"other\" }\n",
        "[dependencies.renamed]\nname = \"not-the-package\"\n",
    );

    let (renamed, name) =
        with_unique_package_name(manifest, "abc_1").expect("the manifest names its package");

    assert_eq!(name, "fx_abc_1");
    assert!(renamed.contains("[package]\nname = \"fx_abc_1\"\nversion = \"0.1.0\""));
    assert!(renamed.contains("name = { path = \"other\" }"));
    assert!(renamed.contains("name = \"not-the-package\""));
}

/// Checks that a repeated `name` key keeps the first assignment.
#[test]
fn renames_the_first_package_name_when_two_appear() {
    let manifest = "[package]\nname = \"a\"\nname = \"b\"\n";

    let (renamed, name) =
        with_unique_package_name(manifest, "s").expect("the manifest names its package");

    assert_eq!(name, "fx_s");
    assert!(renamed.contains("name = \"b\""));
}

/// Checks that a manifest without a package name is an error.
#[test]
fn rejects_a_manifest_that_names_no_package() {
    let result = with_unique_package_name("[dependencies]\nname = \"x\"\n", "s");

    assert_eq!(
        result,
        Err("fixture manifest must name its package".to_owned())
    );
}

/// Checks that two allocations in one process differ.
#[test]
fn two_fixtures_never_share_a_suffix() {
    assert_ne!(unique_suffix(), unique_suffix());
}

/// Checks that a thousand allocations in one process stay distinct.
#[test]
fn a_thousand_suffixes_in_one_process_are_all_distinct() {
    let suffixes: std::collections::HashSet<String> = (0..1000).map(|_| unique_suffix()).collect();

    assert_eq!(suffixes.len(), 1000);
}

/// Checks that the suffix carries the process id, so concurrent processes differ.
#[test]
fn the_suffix_carries_the_process_id_so_concurrent_runs_cannot_collide() {
    let suffix = unique_suffix();

    assert!(
        suffix.starts_with(&format!("{:x}_", std::process::id())),
        "{suffix} must begin with this process's id"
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
    let mut offered = ["taken", "also_taken", "free"]
        .into_iter()
        .map(str::to_owned);

    let chosen = first_unused_suffix(
        || offered.next().expect("a free suffix is offered"),
        |suffix| Ok(suffix.ends_with("taken")),
    );

    assert_eq!(chosen, Ok("free".to_owned()));
}

/// Checks that a failed scan fails the allocation rather than guessing.
#[test]
fn a_scan_that_fails_stops_the_allocation_instead_of_calling_the_name_free() {
    let chosen = first_unused_suffix(|| "any".to_owned(), |_| Err("cannot read".to_owned()));

    assert_eq!(chosen, Err("cannot read".to_owned()));
}

/// Checks that only the suffix a leftover directory names is taken.
#[test]
fn leftover_build_directories_make_a_suffix_taken_and_only_that_one() {
    let temp = tempfile::tempdir().expect("temp dir");
    let root = Utf8Path::from_path(temp.path()).expect("temp dir path is UTF-8");
    let dir = Dir::open_ambient_dir(root, ambient_authority()).expect("open temp dir");
    dir.create_dir_all("debug/build/fx_ab_1_0001-0123abcd/out")
        .expect("leave a stale build directory");

    assert_eq!(suffix_is_taken(root, "ab_1_0001"), Ok(true));
    assert_eq!(
        suffix_is_taken(root, "ab_1_000"),
        Ok(false),
        "a prefix of a suffix is not the suffix"
    );
    assert_eq!(suffix_is_taken(root, "ab_2_0001"), Ok(false));
    assert_eq!(
        suffix_is_taken(&root.join("missing"), "ab_1_0001"),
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

    assert_eq!(suffix_is_taken(root, "ab_1_0001"), Ok(true));
    assert_eq!(suffix_is_taken(root, "ab_1_000"), Ok(false));
    assert_eq!(suffix_is_taken(root, "ab_2_0001"), Ok(false));
}

/// The `sources` directory sits beside `debug/build`, so a suffix scan must not
/// mistake a fixture source directory for a generated build directory and refuse
/// every name.
#[test]
fn a_sources_directory_does_not_make_a_suffix_taken() {
    let temp = tempfile::tempdir().expect("temp dir");
    let root = Utf8Path::from_path(temp.path()).expect("temp dir path is UTF-8");
    let dir = Dir::open_ambient_dir(root, ambient_authority()).expect("open temp dir");
    dir.create_dir_all("sources/fixture-ab_1_0001")
        .expect("leave a fixture source directory");

    assert_eq!(
        suffix_is_taken(root, "ab_1_0001"),
        Ok(false),
        "a fixture source directory is not a build directory",
    );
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

    assert!(suffix_is_taken(root, "ab_1_0001").is_err());
}

proptest! {
    /// Whatever stale names exist and however the clock and process ids
    /// repeat, the suffix chosen is never a stale one.
    #[test]
    fn a_stale_suffix_is_never_chosen_across_pid_reuse_and_clock_wrap(
        offered in proptest::collection::vec(0u16..40, 1..60),
        stale in proptest::collection::hash_set(0u16..40, 0..39),
    ) {
        let free = (0u16..40)
            .find(|candidate| !stale.contains(candidate))
            .expect("a free name");
        let mut sequence = offered
            .into_iter()
            .map(u32::from)
            .chain(std::iter::repeat(u32::from(free)));
        let taken: std::collections::HashSet<String> =
            stale.iter().map(|value| format!("s{value}")).collect();

        let chosen = first_unused_suffix(
            || format!("s{}", sequence.next().expect("an endless sequence")),
            |candidate| Ok(taken.contains(candidate)),
        )
        .expect("the model scan cannot fail");

        prop_assert!(!taken.contains(&chosen), "{chosen} is stale");
    }
}

/// Checks that seeding renames only the template root entry.
#[test]
fn a_seeded_lock_renames_only_the_template_root() {
    let seeded = seeded_lock(
        FixtureLockTemplate::BuildSupport,
        PackageName("fx_ab_1_0001"),
    )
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

proptest! {
    /// Whatever stale names exist and however the clock and process ids
    /// repeat, the suffix chosen is never a stale one.
    #[test]
    fn a_stale_suffix_is_never_chosen_across_pid_reuse_and_clock_wrap(
        offered in proptest::collection::vec(0u16..40, 1..60),
        stale in proptest::collection::hash_set(0u16..40, 0..39),
    ) {
        let free = (0u16..40)
            .find(|candidate| !stale.contains(candidate))
            .expect("a free name");
        let mut sequence = offered
            .into_iter()
            .map(u32::from)
            .chain(std::iter::repeat(u32::from(free)));
        let taken: std::collections::HashSet<String> =
            stale.iter().map(|value| format!("s{value}")).collect();

        let chosen = first_unused_suffix(
            || format!("s{}", sequence.next().expect("an endless sequence")),
            |candidate| Ok(taken.contains(candidate)),
        )
        .expect("the model scan cannot fail");

        prop_assert!(!taken.contains(&chosen), "{chosen} is stale");
    }
}

/// The shared fixture directory inside an absolute injected base.
#[test]
fn an_absolute_base_selects_a_canonical_shared_directory() {
    let temp = tempfile::tempdir().expect("temp dir");
    let base = Utf8Path::from_path(temp.path()).expect("temp dir path is UTF-8");

    let target = ensure_fixture_target_dir(Some(base)).expect("an absolute base is usable");

    assert_eq!(
        target,
        base.canonicalize_utf8()
            .expect("the temporary directory canonicalizes")
            .join("theoremc-fixture-builds"),
        "the shared directory must sit inside the injected base and be canonical"
    );
    assert!(target.is_dir(), "{target} must be created");
}

<<<<<<< ours — function `a_non_canonical_base_is_canonicalized_before_it_is_returned` (S+F, confidence: low)
// refused_by: rename_vs_edit_guard · collision: `let target = fixture_target_dir(Some(&spelled)).expect("a non-c…`
/// A base spelled with `.` and `..` segments is canonicalised before it is
/// returned, so child Cargo invocations receive one absolute path however the
/// caller spelled it. A relative base travels the same canonicalisation step.
#[test]
fn a_non_canonical_base_is_canonicalised_before_it_is_returned() {
    let temp = tempfile::tempdir().expect("temp dir");
    let base = Utf8Path::from_path(temp.path()).expect("temp dir path is UTF-8");
    let spelled = base.join("nested").join("..");

    let target = ensure_fixture_target_dir(Some(&spelled)).expect("a non-canonical base is usable");

    assert_eq!(
        target,
        base.canonicalize_utf8()
            .expect("the temporary directory canonicalises")
            .join("theoremc-fixture-builds"),
        "canonicalisation must remove the `..` segment before the path is returned"
=======
/// A base spelled with `.` and `..` segments is canonicalized before it is
/// returned, so child Cargo invocations receive one absolute path however the
/// caller spelled it. A relative base travels the same canonicalization step.
#[test]
fn a_non_canonical_base_is_canonicalized_before_it_is_returned() {
    let temp = tempfile::tempdir().expect("temp dir");
    let base = Utf8Path::from_path(temp.path()).expect("temp dir path is UTF-8");
    let spelled = base.join("nested").join("..");

    let target = ensure_fixture_target_dir(Some(&spelled)).expect("a non-canonical base is usable");

    assert_eq!(
        target,
        base.canonicalize_utf8()
            .expect("the temporary directory canonicalizes")
            .join("theoremc-fixture-builds"),
        "canonicalization must remove the `..` segment before the path is returned"
>>>>>>> theirs — function `a_non_canonical_base_is_canonicalized_before_it_is_returned` (S+F, confidence: low)
    );
}

/// A relative base resolves against the process working directory and is
/// canonicalized. The temporary directory is created inside the working
/// directory so the base is genuinely relative, and its guard removes it.
#[test]
fn a_relative_base_resolves_against_the_working_directory() {
    let temp =
        tempfile::tempdir_in(".").expect("a temporary directory under the working directory");
    let base = Utf8Path::from_path(temp.path()).expect("temp dir path is UTF-8");
    assert!(
        !base.is_absolute(),
        "this case needs a relative base, got {base}"
    );

    let target = ensure_fixture_target_dir(Some(base)).expect("a relative base is usable");

    let expected = base
        .canonicalize_utf8()
        .expect("the relative temporary directory canonicalizes")
        .join("theoremc-fixture-builds");
    assert_eq!(
        target, expected,
        "a relative base must resolve against the working directory and canonicalize"
    );
}

/// With no injected base, the fixture target falls inside the repository's
/// `target`, which is what keeps it warm and removable by `cargo clean`.
#[test]
fn an_absent_base_falls_back_to_the_repository_target() {
    let target = ensure_fixture_target_dir(None).expect("the repository target is usable");

    let expected = repository_root()
        .join("target")
        .join("theoremc-fixture-builds")
        .canonicalize_utf8()
        .expect("the repository fixture target canonicalizes");
    assert_eq!(
        target, expected,
        "an absent base must resolve to the canonical repository fixture target"
    );
}

/// The query half of the selector joins the fixed leaf onto an explicit base
/// without creating anything.
#[test]
fn the_fixture_target_path_joins_the_fixed_leaf_onto_the_base() {
    let temp = tempfile::tempdir().expect("temp dir");
    let root = Utf8Path::from_path(temp.path()).expect("temp dir path is UTF-8");
    let base = root.join("not-created");

    let path = fixture_target_path(Some(&base));

    assert_eq!(
        path,
        base.join("theoremc-fixture-builds"),
        "the path selector must append the fixed leaf and nothing else"
    );
    assert!(!path.exists(), "the path selector must not create {path}");
}

/// With no injected base, the query half selects the repository `target`
/// without touching the filesystem.
#[test]
fn an_absent_base_path_falls_back_to_the_repository_target() {
    let path = fixture_target_path(None);

    assert_eq!(
        path,
        repository_root()
            .join("target")
            .join("theoremc-fixture-builds"),
        "an absent base must select the repository fixture target"
    );
}

/// Drops `..` segments that would climb above the temporary base.
///
/// The property must not create directories outside its own temporary tree,
/// so a `..` only survives when an earlier segment gives it a directory to
/// return from.
fn bounded_base_segments(raw: Vec<&'static str>) -> Vec<&'static str> {
    let mut depth = 0usize;
    raw.into_iter()
        .filter(|segment| match *segment {
            ".." if depth == 0 => false,
            ".." => {
                depth -= 1;
                true
            }
            "." => true,
            _ => {
                depth += 1;
                true
            }
        })
        .collect()
}

/// Generates base spellings from a bounded set of path segments.
fn base_segments() -> impl Strategy<Value = Vec<&'static str>> {
    proptest::collection::vec(
        prop_oneof![Just("plain"), Just("."), Just("nested"), Just("..")],
        0..6,
    )
    .prop_map(bounded_base_segments)
}

/// Checks that a dependency-free seed names only the fixture.
#[test]
fn the_dependency_free_seed_names_only_the_fixture() {
    let seeded = seeded_lock(
        FixtureLockTemplate::DependencyFree,
        PackageName("fx_ab_1_0001"),
    )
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
    let support = seeded_lock(FixtureLockTemplate::BuildSupport, PackageName("fx_a"))
        .expect("build-support seed");
    let macros = seeded_lock(FixtureLockTemplate::TheoremFileMacro, PackageName("fx_a"))
        .expect("macro seed");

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

proptest! {
    /// Whatever spelling the base uses, the selector returns one absolute,
    /// canonical, existing directory with the fixed leaf name.
    #[test]
    fn every_base_spelling_reaches_the_canonical_shared_directory(
        segments in base_segments(),
    ) {
        let temp = tempfile::tempdir().expect("temp dir");
        let root = Utf8Path::from_path(temp.path()).expect("temp dir path is UTF-8");
        let mut base = root.to_path_buf();
        for segment in &segments {
            base.push(segment);
        }

        let target = ensure_fixture_target_dir(Some(&base)).expect("a temporary base is usable");

        let canonical_base = base
            .canonicalize_utf8()
            .expect("the base exists after the call");
        prop_assert_eq!(
            &target,
            &canonical_base.join("theoremc-fixture-builds"),
            "the selector must canonicalize the base it was given"
        );
        prop_assert!(
            target.is_absolute(),
            "{} must be absolute",
            target
        );
        prop_assert!(target.is_dir(), "{} must be created", target);
    }
}
