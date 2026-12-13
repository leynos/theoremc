//! Tests for the manifest a theorem-file macro fixture uses.
//!
//! The manifest is what makes the fixture reuse a warm target: it has to be its
//! own workspace root, and it has to name the checkout's build-support crate by a
//! path that does not change between fixtures.

use camino::Utf8Path;

use super::{CargoRunFailure, completed_build_failure, fixture_cargo_toml_for};

/// The manifest is its own workspace root.
///
/// Without the empty table, a fixture created inside the repository tree would
/// be a candidate member of the repository workspace.
#[test]
fn the_manifest_is_its_own_workspace_root() {
    let manifest = fixture_cargo_toml_for(Utf8Path::new("/checkout"));

    assert!(
        manifest.contains("\n[workspace]\n"),
        "a fixture inside the repository must not join the repository workspace; got:\n{manifest}",
    );
}

/// The build-support crate comes from the checkout, by a stable path.
///
/// A copied crate would be a different unit per fixture, so nothing would be
/// reused from the shared target.
#[test]
fn the_manifest_names_the_checkout_build_support_by_path() {
    let manifest = fixture_cargo_toml_for(Utf8Path::new("/checkout"));

    assert!(
        manifest.contains("path = \"/checkout/crates/theoremc-build-support\""),
        "the build-support dependency must point at the checkout; got:\n{manifest}",
    );
}

/// The theorem crate comes from the checkout, not from a registry copy.
#[test]
fn the_manifest_names_the_checkout_root_by_path() {
    let manifest = fixture_cargo_toml_for(Utf8Path::new("/checkout"));

    assert!(
        manifest.contains("theoremc = { path = \"/checkout\", features = [\"test-support\"] }"),
        "the theorem crate must come from the checkout; got:\n{manifest}",
    );
}

/// A Windows path is written with forward slashes and no raw backslash.
///
/// Only a Windows host may rewrite separators: on a Unix host a backslash is an
/// ordinary filename character, so rewriting it there would point the dependency
/// at a different directory. This test asserts the Windows branch directly, so
/// it does not depend on where it runs.
#[test]
fn a_windows_path_is_written_with_forward_slashes() {
    let path = Utf8Path::new(r"C:\Users\user\projects\theoremc");

    assert_eq!(
        test_helpers::toml_path_on_windows(path),
        "\"C:/Users/user/projects/theoremc\"",
        "a Windows path must be written with forward slashes and no raw backslash",
    );
}

#[test]
fn the_manifest_escapes_quotes_in_the_checkout_path() {
    let manifest = fixture_cargo_toml_for(Utf8Path::new("/home/user/project's/\"theoremc\""));

    assert!(
        manifest.contains("path = \"/home/user/project's/\\\"theoremc\\\"\""),
        "a quote in the checkout path must be escaped for TOML; got:\n{manifest}",
    );
}

/// A timed-out build is not evidence of a compile diagnostic.
///
/// The timeout carries whatever the command printed first. If that partial log
/// happens to contain the expected fragment, a string-only assertion would
/// accept a killed build as the failure under test.
#[test]
fn a_timed_out_build_is_not_a_completed_failure() {
    let timeout = CargoRunFailure::TimedOut(
        "cargo build did not finish; it printed:\n         error[E0412]: cannot find type `MissingAccount` in the crate root"
            .to_owned(),
    );

    let result = completed_build_failure(timeout);

    assert!(
        result.is_err(),
        "a timeout must not satisfy a compile-failure assertion, got {result:?}",
    );
}

/// A completed, non-zero build carries the message the assertions search.
#[test]
fn a_completed_failure_carries_its_message() -> Result<(), String> {
    let failure = CargoRunFailure::Failed("error[E0412]: cannot find type".to_owned());

    let message = completed_build_failure(failure)?;

    if message.contains("E0412") {
        Ok(())
    } else {
        Err(format!("the message must be preserved, got: {message}"))
    }
}
