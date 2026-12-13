//! Locates where a build script wrote `theorem_suite.rs` inside a fixture.
//!
//! Cargo's classic layout keeps a build script's output at
//! `build/<package>-<hash>/out`; newer nightlies add a directory level,
//! `build/<package>/<hash>/out`. Both places are searched.
//!
//! A sibling fixture, or Cargo itself, may remove a directory between the
//! moment it is listed and the moment it is read. That race is expected in a
//! shared target, so an entry that vanished is treated as absent rather than as
//! a failure; every other I/O error stays fail-closed.

use cap_std::fs_utf8::Dir;

/// Lists the build directories that belong to one package, relative to the
/// `build` directory, in both layouts.
///
/// # Errors
///
/// Returns an error when the `build` directory cannot be listed, and when an
/// entry named after the package is a file rather than a directory.
pub fn package_directories(build_dir: &Dir, package_name: &str) -> Result<Vec<String>, String> {
    let prefix = format!("{package_name}-");
    let mut names = Vec::new();
    let entries = build_dir
        .entries()
        .map_err(|error| format!("listing the build directory: {error}"))?;
    for listing in entries {
        let Some(found) = classify_entry(listing, "reading a build-directory entry")? else {
            continue;
        };
        let name = found
            .file_name()
            .map_err(|error| format!("reading a build-directory entry: {error}"))?;
        if name.starts_with(&prefix) {
            names.push(name);
        } else if name == package_name {
            names.extend(hash_directories(build_dir, &name)?);
        }
    }
    names.sort();
    Ok(names)
}

/// Lists the per-hash directories below a package directory (newer layout).
fn hash_directories(build_dir: &Dir, package_dir: &str) -> Result<Vec<String>, String> {
    let children = match build_dir.read_dir(package_dir) {
        Ok(children) => children,
        // A missing package directory is simply absent. A package entry that
        // is a file is a malformed build layout, not an unbuilt fixture, so it
        // must not read as "no children".
        Err(error) if is_not_found(&error) => return Ok(Vec::new()),
        Err(error) => return Err(format!("read {package_dir}: {error}")),
    };
    let mut names = Vec::new();
    for entry in children {
        let Some(found) = classify_entry(entry, &format!("reading {package_dir}"))? else {
            continue;
        };
        let name = found
            .file_name()
            .map_err(|error| format!("reading {package_dir}: {error}"))?;
        names.push(format!("{package_dir}/{name}"));
    }
    Ok(names)
}

/// Reads a build directory's generated suite, or `None` when it has none.
///
/// # Errors
///
/// Returns an error when the suite exists but cannot be read, and when a path
/// component that should be a directory is a file.
pub fn read_suite(build_dir: &Dir, name: &str) -> Result<Option<String>, String> {
    let suite = format!("{name}/out/theorem_suite.rs");
    match build_dir.read_to_string(&suite) {
        Ok(contents) => Ok(Some(contents)),
        Err(error) if is_not_found(&error) => Ok(None),
        Err(error) => Err(format!("reading {suite}: {error}")),
    }
}

/// Whether a read failed because the path does not exist.
///
/// `NotADirectory` is deliberately excluded. A build entry that is a file
/// where a directory is expected is a malformed layout, and reporting it as
/// absence would let a broken fixture pass as an unbuilt one.
fn is_not_found(error: &std::io::Error) -> bool {
    error.kind() == std::io::ErrorKind::NotFound
}

/// Classifies one directory-listing result.
///
/// A sibling fixture, or Cargo itself, may remove a directory between the
/// listing and the read, so a `NotFound` entry is reported as `None` and the
/// caller skips it. Every other error keeps its context and stops the scan:
/// a listing that cannot be read must not pass as a short one.
fn classify_entry(
    entry: std::io::Result<cap_std::fs_utf8::DirEntry>,
    context: &str,
) -> Result<Option<cap_std::fs_utf8::DirEntry>, String> {
    match entry {
        Ok(found) => Ok(Some(found)),
        Err(error) if is_not_found(&error) => Ok(None),
        Err(error) => Err(format!("{context}: {error}")),
    }
}

#[cfg(test)]
mod tests {
    //! Finds the generated suite in each build-directory layout Cargo uses.

    use camino::Utf8PathBuf;
    use cap_std::{ambient_authority, fs_utf8::Dir};

    use super::{classify_entry, hash_directories, package_directories, read_suite};

    /// Opens a fresh scratch directory as a `build` directory.
    ///
    /// The returned temporary directory must stay alive while `build_dir` is
    /// used, because dropping it removes the scratch tree.
    fn scratch_build_dir() -> (tempfile::TempDir, Utf8PathBuf, Dir) {
        let scratch = tempfile::tempdir().expect("create a scratch directory");
        let root = Utf8PathBuf::from_path_buf(scratch.path().to_path_buf())
            .expect("the scratch directory path should be UTF-8");
        let build_dir =
            Dir::open_ambient_dir(&root, ambient_authority()).expect("open the scratch directory");
        (scratch, root, build_dir)
    }

    /// Writes a regular file at `path` in a fresh scratch build directory.
    ///
    /// A file where the layout expects a directory is the malformed case every
    /// caller of this helper is checking.
    fn build_dir_with_file(path: &str) -> (tempfile::TempDir, Utf8PathBuf, Dir) {
        let (scratch, root, build_dir) = scratch_build_dir();
        if let Some(parent) = camino::Utf8Path::new(path).parent()
            && !parent.as_str().is_empty()
        {
            build_dir
                .create_dir_all(parent.as_str())
                .expect("create the file's parent directory");
        }
        build_dir
            .write(path, "not a directory")
            .expect("write a file where a directory is expected");
        (scratch, root, build_dir)
    }

    /// Writes a suite under `<output_dir>/out` and asserts that exactly one
    /// directory of the package yields it.
    fn assert_suite_found(output_dir: &str) {
        let (_scratch, _root, build_dir) = scratch_build_dir();
        let out = format!("{output_dir}/out");
        build_dir
            .create_dir_all(&out)
            .expect("create the output directory");
        build_dir
            .write(format!("{out}/theorem_suite.rs"), "// suite")
            .expect("write the generated suite");

        let names = package_directories(&build_dir, "pkg").expect("list the package directories");

        let found: Vec<String> = names
            .iter()
            .filter_map(|name| read_suite(&build_dir, name).expect("read the suite"))
            .collect();
        assert_eq!(found, ["// suite"], "directories: {names:?}");
    }

    /// The classic layout: `build/<package>-<hash>/out`.
    #[test]
    fn the_direct_layout_yields_its_suite() {
        assert_suite_found("pkg-0123abcd");
    }

    /// The newer layout: `build/<package>/<hash>/out`.
    #[test]
    fn the_nested_layout_yields_its_suite() {
        assert_suite_found("pkg/0123abcd");
    }

    /// A package entry that is a file is a malformed layout, not an absent
    /// package, so listing its children must fail rather than report none.
    #[test]
    fn a_package_directory_that_is_a_file_is_an_error() {
        let (_scratch, _root, build_dir) = build_dir_with_file("pkg");

        let error = package_directories(&build_dir, "pkg")
            .expect_err("a package entry that is a file must not read as absent");

        assert!(error.contains("read pkg"), "{error}");
    }

    /// A build directory that is a file cannot hold a suite, and that is an
    /// inspection failure rather than an unbuilt fixture.
    #[test]
    fn a_build_directory_that_is_a_file_is_an_error() {
        let (_scratch, _root, build_dir) = build_dir_with_file("pkg-0123abcd");

        let error = read_suite(&build_dir, "pkg-0123abcd")
            .expect_err("a build directory that is a file must not read as absent");

        assert!(error.contains("pkg-0123abcd"), "{error}");
    }

    /// A package output directory that is a file cannot hold a suite, and that
    /// is an inspection failure rather than an unbuilt fixture.
    #[test]
    fn a_package_output_that_is_a_file_is_an_error() {
        let (_scratch, _root, build_dir) = build_dir_with_file("pkg-0123abcd/out");

        let error = read_suite(&build_dir, "pkg-0123abcd")
            .expect_err("an output path that is a file must not read as absent");

        assert!(
            error.contains("pkg-0123abcd/out/theorem_suite.rs"),
            "{error}"
        );
    }

    /// A package with no output reads as having no suite.
    #[test]
    fn a_missing_suite_reads_as_none() {
        let (_scratch, _root, build_dir) = scratch_build_dir();

        assert_eq!(read_suite(&build_dir, "none-0123abcd").expect("read"), None);
    }

    /// `hash_directories` on a missing package directory reads as absent.
    ///
    /// The newer layout puts `build/<package>/<hash>/out`. This calls the
    /// function directly so it exercises its own `NotFound` branch, which the
    /// `package_directories` path never reaches for an absent directory.
    #[test]
    fn hash_directories_tolerates_a_missing_package_directory() {
        let (_scratch, _root, build_dir) = scratch_build_dir();

        let names =
            hash_directories(&build_dir, "pkg").expect("a missing package directory is absent");

        assert!(
            names.is_empty(),
            "a missing package directory must yield no hashed children, got {names:?}",
        );
    }

    /// `hash_directories` lists a present package directory's hashed children.
    #[test]
    fn hash_directories_lists_a_present_package_directory() {
        let (_scratch, _root, build_dir) = scratch_build_dir();
        build_dir
            .create_dir_all("pkg/0123abcd")
            .expect("create a hashed package directory");

        let names = hash_directories(&build_dir, "pkg").expect("list the hashed children");

        assert_eq!(names, ["pkg/0123abcd"], "the hashed child must be listed");
    }

    /// A listing entry that vanished mid-scan is skipped, not failed.
    ///
    /// A sibling fixture may remove a build directory between the listing and
    /// the read. That race is expected in the shared target, so the entry
    /// reads as absent rather than failing the scan.
    #[test]
    fn a_vanished_entry_is_skipped() {
        let vanished = Err(std::io::Error::from(std::io::ErrorKind::NotFound));

        assert!(
            matches!(
                classify_entry(vanished, "reading a build-directory entry"),
                Ok(None)
            ),
            "a NotFound entry must read as absent, not fail the scan",
        );
    }

    /// Any other listing error stays fail-closed and names its context.
    #[test]
    fn a_permission_denied_entry_is_an_error() {
        let denied = Err(std::io::Error::from(std::io::ErrorKind::PermissionDenied));

        let error = classify_entry(denied, "reading a build-directory entry")
            .expect_err("a permission failure must not read as absent");

        assert!(
            error.contains("reading a build-directory entry"),
            "the error must keep the context: {error}",
        );
    }
}
