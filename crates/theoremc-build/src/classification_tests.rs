//! Verifies theorem-tree entry classification at the public preparation API.

use std::io;

use camino::Utf8Path;
use cap_std::{ambient_authority, fs_utf8::Dir};
use rstest::rstest;

use super::{BuildDiagnosticCode, PrepareError, prepare_suite};

struct Tree {
    _temp: tempfile::TempDir,
    root: Dir,
}

impl Tree {
    fn new() -> Result<Self, Box<dyn std::error::Error>> {
        let temp = tempfile::tempdir()?;
        let path = Utf8Path::from_path(temp.path())
            .ok_or_else(|| io::Error::other("temporary path is not UTF-8"))?;
        let root = Dir::open_ambient_dir(path, ambient_authority())?;
        Ok(Self { _temp: temp, root })
    }
}

#[cfg(unix)]
#[rstest]
#[case::theorem_file("theorems/link.theorem", "target.theorem")]
#[case::directory("theorems/link", "target")]
#[case::outside("theorems/link.theorem", "outside")]
#[case::root("theorems", "target")]
fn rejects_symbolic_links_at_each_tree_position(#[case] link: &str, #[case] target: &str) {
    let tree = Tree::new().expect("classification fixture operation succeeds");
    let external = tempfile::tempdir().expect("classification fixture operation succeeds");
    if link == "theorems" {
        tree.root
            .create_dir("target")
            .expect("classification fixture operation succeeds");
    } else {
        tree.root
            .create_dir_all("theorems/target")
            .expect("classification fixture operation succeeds");
        tree.root
            .write("theorems/target.theorem", "content")
            .expect("classification fixture operation succeeds");
    }
    let external_path =
        Utf8Path::from_path(external.path()).expect("external fixture path is UTF-8");
    let external_dir = Dir::open_ambient_dir(external_path, ambient_authority())
        .expect("classification fixture operation succeeds");
    external_dir
        .write("outside.theorem", "outside")
        .expect("classification fixture operation succeeds");
    let outside = external_path.join("outside.theorem");
    let link_target = if target == "outside" {
        outside.as_str()
    } else {
        target
    };
    tree.root
        .symlink_contents(link_target, link)
        .expect("classification fixture operation succeeds");
    if link_target == outside.as_str() {
        assert!(
            external_dir.metadata("outside.theorem").is_ok(),
            "external target exists"
        );
    } else {
        assert!(
            tree.root.metadata(link).is_ok(),
            "link target exists before rejection"
        );
    }
    let metadata = tree
        .root
        .symlink_metadata(link)
        .expect("classification fixture operation succeeds");
    assert!(
        metadata.is_symlink(),
        "the test entry must be a symbolic link"
    );

    let error = prepare_suite(&tree.root).expect_err("symbolic links must be rejected");
    assert_eq!(
        error.code(),
        BuildDiagnosticCode::SymlinkUnsupported,
        "links use the stable unsupported-link code"
    );
    assert!(
        matches!(error, PrepareError::SymlinkUnsupported { path } if path.as_str() == link),
        "a link must have its semantic error variant"
    );
}

#[test]
fn directories_are_watched_but_not_treated_as_theorems() {
    let tree = Tree::new().expect("classification fixture operation succeeds");
    tree.root
        .create_dir_all("theorems/nested/empty")
        .expect("classification fixture operation succeeds");

    let prepared = prepare_suite(&tree.root).expect("classification fixture operation succeeds");

    assert!(
        !prepared.has_theorems(),
        "a directory-only tree has no theorem files"
    );
    assert_eq!(
        prepared.contents(),
        "\n",
        "a directory-only tree renders an empty suite"
    );
    assert!(
        prepared
            .rerun_paths()
            .any(|path| path == Utf8Path::new("theorems/nested/empty")),
        "nested directories must be watched"
    );
}

#[cfg(unix)]
#[rstest]
#[case::file(false)]
#[case::directory(true)]
fn rejects_non_utf8_entry_names(#[case] is_directory: bool) {
    use std::os::unix::ffi::OsStrExt;

    let tree = Tree::new().expect("create isolated crate");
    tree.root
        .create_dir("theorems")
        .expect("create theorem root");
    let directory = tree
        .root
        .as_cap_std()
        .open_dir("theorems")
        .expect("open byte-oriented directory");
    let raw = std::ffi::OsStr::from_bytes(b"nonutf8-\xff");
    if is_directory {
        directory
            .create_dir(raw)
            .expect("create non-UTF-8 directory");
    } else {
        directory
            .write(raw, "content")
            .expect("create non-UTF-8 file");
    }
    let metadata = directory
        .symlink_metadata(raw)
        .expect("invalid name must exist");
    assert_eq!(
        metadata.is_dir(),
        is_directory,
        "fixture must have the requested kind"
    );

    let error = prepare_suite(&tree.root).expect_err("non-UTF-8 entries must be rejected");
    assert_eq!(
        error.code(),
        BuildDiagnosticCode::NonUtf8Entry,
        "invalid names use their stable code"
    );
    assert!(
        matches!(error, PrepareError::NonUtf8Entry { parent } if parent.as_str() == "theorems"),
        "invalid names must retain their semantic error"
    );
}
