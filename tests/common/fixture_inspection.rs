//! Fixture inspection that separates absence from failed inspection.
//!
//! The fixture isolation contract asserts that one fixture cannot see another
//! fixture's sources or generated suite. An `is_err()` test cannot support that
//! assertion, because an absent path and an unreadable one both fail. These
//! helpers answer absence with `Ok(false)` or `Ok(None)` and report every other
//! failure, so an environmental fault cannot masquerade as the isolation the
//! contract is checking.

use std::io::ErrorKind;

use camino::Utf8Path;
use cap_std::{ambient_authority, fs_utf8::Dir};

use super::suite_layout::{package_directories, read_suite};

/// Reports whether `path` exists inside `dir`.
///
/// # Errors
///
/// Returns an error for any inspection failure other than a missing path, so
/// a caller cannot mistake an unreadable path for an absent one.
///
/// # Examples
///
/// ```rust,ignore
/// let present = path_is_present(&dir, Utf8Path::new("Cargo.toml"))?;
/// let absent = path_is_present(&dir, Utf8Path::new("missing.rs"))?;
/// assert!(present && !absent);
/// ```
pub fn path_is_present(dir: &Dir, path: &Utf8Path) -> Result<bool, String> {
    match dir.metadata(path.as_str()) {
        Ok(_) => Ok(true),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(false),
        Err(error) => Err(format!("cannot inspect {path}: {error}")),
    }
}

/// Reads the suite generated under `build_root` for `package_name`.
///
/// Returns `Ok(None)` when the fixture has not been built, or when its build
/// wrote no `theorem_suite.rs`; every other inspection failure is an error.
///
/// # Errors
///
/// Returns an error when the build output or one of its package directories
/// cannot be inspected.
pub fn find_suite_in_build_root(
    build_root: &Utf8Path,
    package_name: &str,
) -> Result<Option<String>, String> {
    let Some(build_dir) = open_build_root(build_root)? else {
        return Ok(None);
    };
    for name in package_directories(&build_dir, package_name)? {
        if let Some(contents) = read_suite(&build_dir, &name)? {
            return Ok(Some(contents));
        }
    }
    Ok(None)
}

/// Lists the candidate build directories inspected for `package_name`.
///
/// A caller uses this to report what it looked at when no suite was found. An
/// absent build root has no candidates.
///
/// # Errors
///
/// Returns an error when the build root or its entries cannot be inspected.
pub fn suite_candidates(build_root: &Utf8Path, package_name: &str) -> Result<Vec<String>, String> {
    let Some(build_dir) = open_build_root(build_root)? else {
        return Ok(Vec::new());
    };
    package_directories(&build_dir, package_name)
}

/// Describes where a failed suite lookup looked, for a "not found" message.
///
/// A bare "not found" cannot distinguish an unbuilt fixture from one whose
/// build wrote its suite elsewhere, so this names every candidate suite path.
/// Both a failed scan and an empty one are described rather than returned as
/// errors: this is diagnostic text for an error that has already happened, and
/// replacing it with the scan's failure would hide the lookup that prompted it.
pub fn candidate_suite_paths(build_root: &Utf8Path, package_name: &str) -> String {
    match suite_candidates(build_root, package_name) {
        Ok(names) if names.is_empty() => {
            format!("<no {package_name} build directory under {build_root}>")
        }
        Ok(names) => names
            .into_iter()
            .map(|name| format!("{name}/out/theorem_suite.rs"))
            .collect::<Vec<_>>()
            .join(", "),
        Err(error) => format!("<candidate scan failed: {error}>"),
    }
}

/// Describes a suite lookup that found nothing, naming what it searched.
///
/// A bare "not found" cannot distinguish an unbuilt fixture from one whose
/// build wrote its suite somewhere else, so the message carries the package,
/// the fixture root, the shared target and every candidate path tried. Pure, so
/// the diagnostic is tested without provoking a real missing-suite state.
pub fn suite_not_found_message(
    package_name: &str,
    manifest_dir: &Utf8Path,
    target_dir: &Utf8Path,
) -> String {
    let build_root = target_dir.join("debug/build");
    let attempted = candidate_suite_paths(&build_root, package_name);
    format!(
        concat!(
            "no generated theorem_suite.rs was found for fixture package {package_name} at ",
            "{manifest_dir} (shared target {target_dir}); attempted under {build_root}: ",
            "[{attempted}]",
        ),
        package_name = package_name,
        manifest_dir = manifest_dir,
        target_dir = target_dir,
        build_root = build_root,
        attempted = attempted,
    )
}

/// Opens a fixture's build root, reporting absence separately from failure.
fn open_build_root(build_root: &Utf8Path) -> Result<Option<Dir>, String> {
    match Dir::open_ambient_dir(build_root, ambient_authority()) {
        Ok(dir) => Ok(Some(dir)),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
        Err(error) => Err(format!("cannot inspect {build_root}: {error}")),
    }
}

#[cfg(test)]
mod tests {
    //! Fixture inspection over scratch directories: presence, absence, and the
    //! inspection failures that must not read as absence.

    use camino::{Utf8Path, Utf8PathBuf};
    use cap_std::{ambient_authority, fs_utf8::Dir};

    use super::{find_suite_in_build_root, path_is_present, suite_not_found_message};

    /// Opens a scratch directory as a fixture root.
    fn scratch() -> (tempfile::TempDir, Utf8PathBuf, Dir) {
        let temp = tempfile::tempdir().expect("create a scratch directory");
        let root = Utf8PathBuf::from_path_buf(temp.path().to_path_buf())
            .expect("the scratch directory path should be UTF-8");
        let dir =
            Dir::open_ambient_dir(&root, ambient_authority()).expect("open the scratch directory");
        (temp, root, dir)
    }

    /// Writes a regular file at `path` in a fresh scratch fixture and returns
    /// the suite-lookup error it provokes.
    ///
    /// A file where the build layout expects a directory is the malformed case
    /// every caller of this helper is checking.
    fn suite_error_for_file_at(path: &str) -> String {
        let (_temp, root, dir) = scratch();
        if let Some(parent) = camino::Utf8Path::new(path).parent()
            && !parent.as_str().is_empty()
        {
            dir.create_dir_all(parent.as_str())
                .expect("create the file's parent directory");
        }
        dir.write(path, "not a directory")
            .expect("write a file where a directory is expected");
        find_suite_in_build_root(&root.join("debug/build"), "fx_ab")
            .expect_err("a malformed layout must not read as absent")
    }

    #[test]
    fn a_present_path_is_reported_present() {
        let (_temp, _root, dir) = scratch();
        dir.write("Cargo.toml", "[package]\n")
            .expect("write a fixture file");

        assert_eq!(
            path_is_present(&dir, camino::Utf8Path::new("Cargo.toml")),
            Ok(true)
        );
    }

    #[test]
    fn a_missing_path_is_reported_absent() {
        let (_temp, _root, dir) = scratch();

        assert_eq!(
            path_is_present(&dir, camino::Utf8Path::new("theorems/absent.theorem")),
            Ok(false)
        );
    }

    #[test]
    fn an_unbuilt_fixture_yields_no_suite() {
        let (_temp, root, _dir) = scratch();

        assert_eq!(
            find_suite_in_build_root(&root.join("debug/build"), "fx_ab"),
            Ok(None)
        );
    }

    #[test]
    fn a_build_root_that_is_not_a_directory_is_an_error() {
        let error = suite_error_for_file_at("debug/build");

        assert!(
            error.contains("cannot inspect") && error.contains("debug/build"),
            "{error}"
        );
    }

    #[test]
    fn a_path_below_a_file_is_an_inspection_error() {
        let (_temp, _root, dir) = scratch();
        dir.write("blocker", "not a directory")
            .expect("write a file where a directory would be");

        let error = path_is_present(&dir, camino::Utf8Path::new("blocker/child"))
            .expect_err("a path below a file must not read as absent");

        assert!(error.contains("cannot inspect"), "{error}");
    }

    #[test]
    fn a_package_entry_that_is_a_file_is_an_inspection_error() {
        let error = suite_error_for_file_at("debug/build/fx_ab-111");

        assert!(error.contains("fx_ab-111"), "{error}");
    }

    /// A regular file where the generated suite's `out` directory belongs is a
    /// malformed layout. It must be reported, naming the path, rather than read
    /// as an unbuilt fixture.
    #[test]
    fn an_output_path_that_is_a_file_is_an_inspection_error() {
        let error = suite_error_for_file_at("debug/build/fx_ab-111/out");

        assert!(
            error.contains("fx_ab-111/out/theorem_suite.rs"),
            "the diagnostic should name the unreadable suite path, got: {error}"
        );
    }

    /// A suite-not-found message names the fixture identity and the target.
    ///
    /// The bare `ENOENT` in issue #143 could not be diagnosed because nothing in
    /// it identified the fixture. This message must, so a captured CI failure
    /// says which fixture was looked for and where.
    #[test]
    fn a_suite_not_found_message_names_the_fixture_and_the_target() {
        let message = suite_not_found_message(
            "fx_ab",
            Utf8Path::new("/fixtures/fx_ab"),
            Utf8Path::new("/targets/theoremc-fixture-builds"),
        );

        for fragment in [
            "fx_ab",
            "/fixtures/fx_ab",
            "/targets/theoremc-fixture-builds",
            "debug/build",
        ] {
            assert!(
                message.contains(fragment),
                "the diagnostic must name {fragment:?}, got: {message}"
            );
        }
    }

    /// A failed lookup names the suite paths it tried, not just "not found".
    #[test]
    fn a_failed_lookup_names_every_candidate_suite_path() {
        let (_temp, root, dir) = scratch();
        dir.create_dir_all("debug/build/fx_ab-111/out")
            .expect("create a package build directory");

        let described = super::candidate_suite_paths(&root.join("debug/build"), "fx_ab");

        assert!(
            described.contains("fx_ab-111/out/theorem_suite.rs"),
            "the diagnostic should name the candidate suite path, got: {described}"
        );
    }

    /// An unbuilt fixture says so, instead of listing nothing.
    #[test]
    fn a_lookup_with_no_build_directory_says_so() {
        let (_temp, root, _dir) = scratch();

        let described = super::candidate_suite_paths(&root.join("debug/build"), "fx_ab");

        assert!(
            described.contains("no fx_ab build directory"),
            "an absent build root must be described, got: {described}"
        );
    }

    #[test]
    fn a_built_fixture_yields_its_suite() {
        let (_temp, root, dir) = scratch();
        dir.create_dir_all("debug/build/fx_ab-111/out")
            .expect("create the build directory");
        dir.write("debug/build/fx_ab-111/out/theorem_suite.rs", "// suite")
            .expect("write the generated suite");

        assert_eq!(
            find_suite_in_build_root(&root.join("debug/build"), "fx_ab"),
            Ok(Some("// suite".to_owned()))
        );
    }
}
