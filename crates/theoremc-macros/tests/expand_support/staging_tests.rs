//! Direct tests for trybuild fixture staging.
//!
//! The parser is exercised against supplied JSON documents, staging against
//! temporary directories, and one case runs a child `cargo metadata` against a
//! temporary package to show the lookup follows an explicit child context
//! rather than changing the parent process.

use camino::{Utf8Path, Utf8PathBuf};
use cap_std::{ambient_authority, fs_utf8::Dir};
use rstest::rstest;

use std::ffi::OsString;

use super::{cargo_from, stage_fixtures, target_directory_from_metadata, target_directory_in};

/// Reports mismatched values without panicking inside a fallible test.
fn require_equal<T: std::fmt::Debug + PartialEq + ?Sized>(
    actual: &T,
    expected: &T,
    context: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    if actual == expected {
        Ok(())
    } else {
        Err(
            std::io::Error::other(format!("{context}: expected {expected:?}, got {actual:?}"))
                .into(),
        )
    }
}

/// Extracts an error message, retaining unexpected success.
fn require_error<T: std::fmt::Debug>(
    result: Result<T, String>,
    context: &str,
) -> Result<String, Box<dyn std::error::Error>> {
    match result {
        Err(message) => Ok(message),
        Ok(value) => Err(std::io::Error::other(format!("{context}: got {value:?}")).into()),
    }
}

/// The target directory is read from the metadata document's key.
#[test]
fn target_directory_is_read_from_metadata() -> Result<(), Box<dyn std::error::Error>> {
    let document = br#"{"target_directory":"/workspace/target","packages":[]}"#;

    let target = target_directory_from_metadata(document)?;

    require_equal(
        &target,
        &Utf8PathBuf::from("/workspace/target"),
        "metadata target directory",
    )?;
    Ok(())
}

/// Each unusable metadata document is reported with the cause it carries.
#[rstest]
#[case::missing_key(br#"{"packages":[]}"#, "no target_directory")]
#[case::not_a_string(br#"{"target_directory":7}"#, "no target_directory")]
#[case::invalid_json(b"not json", "invalid JSON")]
#[case::not_an_object(b"[]", "no target_directory")]
fn unusable_metadata_is_reported_with_its_cause(
    #[case] document: &[u8],
    #[case] expected_fragment: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    let message = require_error(
        target_directory_from_metadata(document),
        "unusable metadata should fail",
    )?;

    if message.contains(expected_fragment) {
        Ok(())
    } else {
        Err(std::io::Error::other(format!(
            "message should mention {expected_fragment:?}, got {message:?}"
        ))
        .into())
    }
}

/// A temporary crate root with a `tests/expand` fixture directory.
struct StagingFixture {
    /// Keeps the temporary directory alive for the fixture's lifetime.
    _temp_dir: tempfile::TempDir,
    /// The temporary crate root whose fixtures are staged.
    crate_root: Utf8PathBuf,
    /// The temporary output directory staging writes into.
    target: Utf8PathBuf,
    /// Capability-scoped handle to the fixture source directory.
    source: Dir,
}

impl StagingFixture {
    /// Builds a fixture holding two theorem documents under `tests/expand`.
    ///
    /// # Errors
    ///
    /// Returns the reason when a temporary directory or fixture file cannot be
    /// created.
    fn new() -> Result<Self, Box<dyn std::error::Error>> {
        let temp_dir = tempfile::tempdir()?;
        let root = Utf8Path::from_path(temp_dir.path())
            .ok_or_else(|| std::io::Error::other("temp dir path is not valid UTF-8"))?
            .to_path_buf();
        let crate_root = root.join("crate");
        let target = root.join("target");
        let source_dir = crate_root.join("tests/expand");
        let source = Dir::create_ambient_dir_all(&source_dir, ambient_authority())
            .and_then(|()| Dir::create_ambient_dir_all(&target, ambient_authority()))
            .and_then(|()| Dir::open_ambient_dir(&source_dir, ambient_authority()))?;
        source.write("valid_theorem.theorem", "theorem: valid\n")?;
        source.write("invalid_theorem.theorem", "theorem: invalid\n")?;
        Ok(Self {
            _temp_dir: temp_dir,
            crate_root,
            target,
            source,
        })
    }
}

/// Only the named fixtures are copied, and they land in the trybuild project.
#[test]
fn staging_copies_every_named_fixture_into_the_project_directory()
-> Result<(), Box<dyn std::error::Error>> {
    let fixture = StagingFixture::new()?;

    stage_fixtures(
        &fixture.crate_root,
        &fixture.target,
        &["valid_theorem.theorem"],
    )?;

    let staged = Dir::open_ambient_dir(
        fixture
            .target
            .join("tests/trybuild/theoremc-macros/tests/expand"),
        ambient_authority(),
    )?;
    require_equal(
        &staged.read_to_string("valid_theorem.theorem")?,
        &"theorem: valid\n".to_owned(),
        "staged fixture contents",
    )?;
    if staged.read_to_string("invalid_theorem.theorem").is_ok() {
        return Err(
            std::io::Error::other("a fixture that was not named must not be staged").into(),
        );
    }
    Ok(())
}

/// A named fixture that does not exist is reported by name.
#[test]
fn staging_reports_a_missing_source_fixture() -> Result<(), Box<dyn std::error::Error>> {
    let fixture = StagingFixture::new()?;

    let message = require_error(
        stage_fixtures(&fixture.crate_root, &fixture.target, &["absent.theorem"]),
        "an absent source fixture should fail",
    )?;

    if message.contains("absent.theorem") {
        Ok(())
    } else {
        Err(std::io::Error::other(format!("error should name the fixture, got {message:?}")).into())
    }
}

/// A caller can pass a target directory the outer build has not created. The
/// nested `cargo metadata` may then report the workspace default, so staging
/// must not depend on the directory already existing.
#[test]
fn staging_creates_the_target_directory_when_absent() -> Result<(), Box<dyn std::error::Error>> {
    let fixture = StagingFixture::new()?;
    let absent_target = fixture
        .crate_root
        .parent()
        .ok_or_else(|| std::io::Error::other("temporary root has no parent"))?
        .join("absent-target");

    stage_fixtures(
        &fixture.crate_root,
        &absent_target,
        &["valid_theorem.theorem"],
    )?;

    let staged =
        absent_target.join("tests/trybuild/theoremc-macros/tests/expand/valid_theorem.theorem");
    if staged.is_file() {
        Ok(())
    } else {
        Err(std::io::Error::other(format!("staging should create {staged}")).into())
    }
}

/// Staging creates the trybuild project directory when it does not exist yet.
#[test]
fn staging_creates_the_project_directory_when_absent() -> Result<(), Box<dyn std::error::Error>> {
    let fixture = StagingFixture::new()?;
    fixture
        .source
        .write("second.theorem", "theorem: second\n")?;

    stage_fixtures(&fixture.crate_root, &fixture.target, &["second.theorem"])?;

    let staged = fixture
        .target
        .join("tests/trybuild/theoremc-macros/tests/expand/second.theorem");
    if staged.is_file() {
        Ok(())
    } else {
        Err(std::io::Error::other(format!("staging should create {staged}")).into())
    }
}

/// trybuild falls back to bare `cargo` when `CARGO` is unset, and staging must
/// follow the same rule or the two can resolve different target directories.
#[test]
fn cargo_selection_matches_trybuilds_fallback() {
    assert_eq!(
        cargo_from(None),
        OsString::from("cargo"),
        "an unset CARGO must fall back to bare `cargo`, as trybuild does"
    );
    assert_eq!(
        cargo_from(Some(OsString::from("/opt/toolchain/bin/cargo"))),
        OsString::from("/opt/toolchain/bin/cargo"),
        "a set CARGO must be used unchanged"
    );
}

/// The lookup follows the working directory and child-only environment it is
/// given. trybuild inherits these from whoever starts it, so the test supplies
/// them explicitly rather than changing the parent process.
#[test]
fn metadata_follows_the_child_context_it_is_given() -> Result<(), Box<dyn std::error::Error>> {
    let temp = tempfile::tempdir()?;
    let root = Utf8Path::from_path(temp.path())
        .ok_or_else(|| std::io::Error::other("temp dir path is not valid UTF-8"))?
        .to_path_buf();
    Dir::create_ambient_dir_all(&root, ambient_authority())?;
    let capability = Dir::open_ambient_dir(&root, ambient_authority())?;
    capability.create_dir_all("src")?;
    capability.write(
        "Cargo.toml",
        b"[package]\nname = \"probe\"\nversion = \"0.1.0\"\nedition = \"2021\"\n",
    )?;
    capability.write("src/lib.rs", b"")?;
    let child_target = root.join("child-target");

    let resolved =
        target_directory_in(Some(&root), &[("CARGO_TARGET_DIR", child_target.as_str())])?;

    require_equal(
        &resolved,
        &child_target,
        "the metadata lookup must follow the child context it is given",
    )
}
