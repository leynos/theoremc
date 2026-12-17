//! Regression tests for the shared fixture target directory.
//!
//! The target-directory pair is exercised from explicit bases: the pure
//! `fixture_target_path` query touches no filesystem, and
//! `ensure_fixture_target_dir` creates and canonicalizes. The module is the
//! `cfg(test)` `#[path]` child of `tests/common/fixture_target.rs`.

use camino::Utf8Path;
use proptest::prelude::*;

use super::{ensure_fixture_target_dir, fixture_target_path, repository_root};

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
    );
}

/// A relative base resolves against the process working directory and is
/// canonicalized. `tempdir_in(".")` returns an absolute path, so the case
/// strips the working directory to produce a genuinely relative base; the
/// temporary directory guard still removes it.
#[test]
fn a_relative_base_resolves_against_the_working_directory() {
    let temp =
        tempfile::tempdir_in(".").expect("a temporary directory under the working directory");
    let absolute = Utf8Path::from_path(temp.path()).expect("temp dir path is UTF-8");
    let cwd = std::env::current_dir().expect("the working directory is available");
    let cwd_path = Utf8Path::from_path(&cwd).expect("the working directory path is UTF-8");
    let base = absolute
        .strip_prefix(cwd_path)
        .expect("the temporary directory sits under the working directory");
    assert!(
        !base.is_absolute(),
        "this case needs a relative base, got {base}"
    );

    let target = ensure_fixture_target_dir(Some(base)).expect("a relative base is usable");

    let expected = absolute
        .canonicalize_utf8()
        .expect("the temporary directory canonicalizes")
        .join("theoremc-fixture-builds");
    assert_eq!(
        target, expected,
        "a relative base must resolve against the working directory and canonicalize"
    );
}

/// With no injected base, the fixture target falls inside the repository's
/// `target`, which is what keeps it warm and removable by `cargo clean`.
///
/// A base is supplied explicitly here so the test never creates a directory
/// under the real repository target: `None` resolves to the same leaf, and the
/// temporary base gives the created directory an owner that cleans it up.
#[test]
fn an_absent_base_falls_back_to_the_repository_target() {
    let leaf = fixture_target_path(None);
    assert_eq!(
        leaf,
        repository_root()
            .join("target")
            .join("theoremc-fixture-builds"),
        "an absent base must select the repository fixture target"
    );

    let temp = tempfile::tempdir().expect("temp dir");
    let base = Utf8Path::from_path(temp.path()).expect("temp dir path is UTF-8");
    let created = ensure_fixture_target_dir(Some(base)).expect("a temporary base is usable");
    assert_eq!(
        created,
        base.canonicalize_utf8()
            .expect("the temporary directory canonicalizes")
            .join("theoremc-fixture-builds"),
        "the creating command must append the same leaf under the base it is given"
    );
}

/// The query half of the selector joins the fixed leaf onto an explicit base
/// without touching the filesystem.
#[test]
fn the_fixture_target_path_joins_the_fixed_leaf_onto_the_base() {
    let base = Utf8Path::new("lexical/base/that/need/not/exist");

    let path = fixture_target_path(Some(base));

    assert_eq!(
        path,
        base.join("theoremc-fixture-builds"),
        "the path selector must append the fixed leaf and nothing else"
    );
    assert!(
        path.is_relative(),
        "the lexical base must stay relative; got {path}"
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
