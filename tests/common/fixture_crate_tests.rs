//! Regression tests for shared fixture crate layout and build outcomes.
//!
//! The layout tests prove a fixture reads only its own build directories. The
//! outcome tests prove a killed build is never reported as a success, whatever
//! its partial log happens to contain.

use camino::Utf8Path;
use cap_std::{ambient_authority, fs_utf8::Dir};

use super::super::fixture_build::build_log_outcome;
use super::super::fixture_command::FixtureOutcome;
use super::super::fixture_crate::suite_not_found_message;
use super::super::suite_layout::{package_directories, read_suite};
use crate::CommandOutput;

/// A shared `target/debug/build` holding two builds of `fx_ab`, one of the
/// similarly named `fx_abc`, and a generated suite for the first `fx_ab` only.
fn shared_build_directory() -> (tempfile::TempDir, Dir) {
    let temp = tempfile::tempdir().expect("temp dir");
    let root = Utf8Path::from_path(temp.path()).expect("temp dir path is UTF-8");
    let dir = Dir::open_ambient_dir(root, ambient_authority()).expect("open temp dir");
    for name in ["fx_ab-111/out", "fx_ab-333", "fx_abc-222/out"] {
        dir.create_dir_all(name).expect("create build directory");
    }
    dir.write("fx_ab-111/out/theorem_suite.rs", "// suite")
        .expect("write suite");
    (temp, dir)
}

#[test]
fn a_package_claims_only_directories_named_after_it() {
    let (_temp, dir) = shared_build_directory();

    let names = package_directories(&dir, "fx_ab").expect("list build directories");

    assert_eq!(
        names,
        ["fx_ab-111", "fx_ab-333"],
        "fx_abc-222 is another package"
    );
}

#[test]
fn a_package_with_no_build_directory_claims_none() {
    let (_temp, dir) = shared_build_directory();

    assert_eq!(package_directories(&dir, "fx_zz"), Ok(Vec::new()));
}

#[test]
fn a_generated_suite_is_read_from_its_build_directory() {
    let (_temp, dir) = shared_build_directory();

    assert_eq!(
        read_suite(&dir, "fx_ab-111"),
        Ok(Some("// suite".to_owned()))
    );
}

/// A suite-not-found message names the fixture identity and the target.
///
/// The bare `ENOENT` in issue #143 could not be diagnosed because nothing in it
/// identified the fixture. This message must, so a captured CI failure says
/// which fixture was looked for and where.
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

#[test]
fn a_build_directory_without_a_suite_reads_as_none() {
    let (_temp, dir) = shared_build_directory();

    assert_eq!(read_suite(&dir, "fx_ab-333"), Ok(None));
    assert_eq!(read_suite(&dir, "fx_abc-222"), Ok(None));
}

/// Builds a completed outcome with `status` and `stdout`.
///
/// `ExitStatus::from_raw` is Unix-only, so the three outcome tests that use it
/// are gated the same way; the layout tests above run everywhere.
#[cfg(unix)]
fn completed(code: i32, stdout: &str) -> FixtureOutcome {
    use std::os::unix::process::ExitStatusExt;

    FixtureOutcome::Completed(CommandOutput {
        status: std::process::ExitStatus::from_raw(code << 8),
        stdout: stdout.to_owned(),
        stderr: String::new(),
    })
}

/// A successful build returns its log.
#[cfg(unix)]
#[test]
fn a_successful_build_returns_its_log() -> Result<(), String> {
    let log = build_log_outcome(completed(0, "Compiling fx_1 v0.1.0"))?;

    if !log.as_str().contains("Compiling fx_1") {
        return Err(format!("the log must be returned, got: {}", log.as_str()));
    }
    Ok(())
}

/// A completed failing build is an error naming its status and log.
#[cfg(unix)]
#[test]
fn a_completed_failing_build_is_an_error() {
    let error = build_log_outcome(completed(101, "error[E0308]: mismatched types"))
        .err()
        .expect("a non-zero status must fail");

    assert!(
        error.contains("cargo build failed") && error.contains("E0308"),
        "the failure must name the status and carry the log, got: {error}",
    );
}

/// A killed build is a timeout, even when its partial log contains the
/// diagnostic a caller expects.
///
/// `build_suite_bdd` asserts diagnostics against the log of a *completed*
/// failing build; if an overrun were accepted, text printed before the kill
/// could stand in for the real result.
#[test]
fn a_timed_out_build_is_reported_as_a_timeout() {
    let error = build_log_outcome(FixtureOutcome::TimedOut {
        deadline: std::time::Duration::from_secs(5),
        elapsed: std::time::Duration::from_secs(6),
        output: "error[E0308]: mismatched types".to_owned(),
    })
    .err()
    .expect("an overrun must fail");

    assert!(
        error.contains("did not finish within"),
        "an overrun must be reported as a timeout, got: {error}",
    );
    assert!(
        !error.contains("cargo build failed"),
        "an overrun must never be reported as a completed failure",
    );
}
