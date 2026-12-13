//! Regression tests for the fixture Cargo home.
//!
//! The home decides which package-cache lock a fixture build takes, so every
//! rule it applies is covered here: the fallback, an injected configuration,
//! and the absolute-path requirement. Each case drives the public seam with an
//! injected environment, so no test mutates process state.

use camino::{Utf8Path, Utf8PathBuf};

use mockable::MockEnv;
use rstest::{fixture, rstest};
use tempfile::TempDir;

use super::{
    FIXTURE_CARGO_HOME_VARIABLE, fixture_cargo_home, prepared_cargo_home, resolved_cargo_home,
};

/// Checks that an unconfigured home sits beside the shared target.
#[test]
fn the_fixture_home_falls_back_beside_the_shared_target() {
    let home = resolved_cargo_home(None);

    assert!(
        home.as_str()
            .ends_with("target/theoremc-fixture-cargo-home"),
        "{home} must sit beside the shared target directory",
    );
}

/// Checks that a configured home wins over the fallback.
#[test]
fn an_exported_fixture_home_wins() {
    let home = resolved_cargo_home(Some(Utf8PathBuf::from("/elsewhere/fixture-home")));

    assert_eq!(
        home,
        Utf8Path::new("/elsewhere/fixture-home"),
        "the fetch step exports the home it populated",
    );
}

/// A temporary directory under the working directory, canonicalized.
///
/// Keeping the `TempDir` in the fixture result holds it open for the whole
/// test, so cleanup happens after the consuming test rather than when a local
/// binding is dropped.
#[fixture]
fn temp_root() -> Result<(TempDir, Utf8PathBuf), String> {
    let temp = tempfile::tempdir().map_err(|error| error.to_string())?;
    let root = Utf8Path::from_path(temp.path())
        .ok_or_else(|| "temp dir path is not valid UTF-8".to_owned())?
        .canonicalize_utf8()
        .map_err(|error| error.to_string())?;
    Ok((temp, root))
}

/// Checks that a relative home comes back absolute and keeps its name.
///
/// Cargo resolves a relative `CARGO_HOME` against its own working directory,
/// and every fixture build runs in the fixture's temporary directory. A
/// relative home would therefore send each fixture to a different, empty
/// cache, and every frozen build would fail. The value is injected rather than
/// exported, so the test mutates no process state.
#[rstest]
fn a_relative_fixture_home_is_resolved_to_an_absolute_path() -> Result<(), String> {
    let temp = tempfile::Builder::new()
        .prefix("relative-fixture-home-")
        .tempdir_in(".")
        .map_err(|error| error.to_string())?;
    let name = temp
        .path()
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or_else(|| "temp dir name is not valid UTF-8".to_owned())?
        .to_owned();

    let home = prepared_cargo_home(Some(Utf8PathBuf::from(&name)))?;
    let expected_name = Utf8Path::new(&name);

    if home.is_absolute() && home.file_name() == Some(expected_name.as_str()) {
        Ok(())
    } else {
        let message = concat!(
            " must be absolute and keep the configured name so a build cannot ",
            "resolve it from its own directory",
        );
        Err(format!("{home}{message}"))
    }
}

/// Checks that an absolute configured home survives unchanged.
///
/// The comparison uses the canonical spelling: the helper canonicalizes, and a
/// temporary root containing a symlink would otherwise compare unequal.
#[rstest]
fn an_absolute_fixture_home_is_unchanged(
    temp_root: Result<(TempDir, Utf8PathBuf), String>,
) -> Result<(), String> {
    let (_temp, root) = temp_root?;
    let configured = root.join("fixture-home");

    let home = prepared_cargo_home(Some(configured.clone()))?;

    if home == configured {
        Ok(())
    } else {
        Err(format!(
            "an absolute configuration must survive unchanged, expected {configured}, got {home}"
        ))
    }
}

/// An environment holding one fixed variable value.
///
/// [`MockEnv`] is the seam's test implementation, so a case supplies exactly
/// the value it wants read and nothing else.
fn environment_with(name: &str, value: &str) -> MockEnv {
    let expected_key = name.to_owned();
    let returned_value = value.to_owned();
    let mut environment = MockEnv::new();
    environment
        .expect_string()
        .withf(move |key| key == expected_key)
        .returning(move |_| Some(returned_value.clone()));
    environment
}

/// An environment with nothing configured.
///
/// `MockEnv` panics on an unrecorded call, so the expectation is declared and
/// answers `None`, which is how an unset variable reads.
fn empty_environment() -> MockEnv {
    let mut environment = MockEnv::new();
    environment.expect_string().returning(|_| None);
    environment
}

/// The configured value is honoured through the public seam.
///
/// This drives [`fixture_cargo_home`] itself, so it fails if the seam
/// stops forwarding the injected value to the resolver, or reads the process
/// environment instead.
#[test]
fn a_configured_home_reaches_the_public_seam() -> Result<(), String> {
    let temp = tempfile::tempdir().map_err(|error| error.to_string())?;
    let root = Utf8Path::from_path(temp.path())
        .ok_or_else(|| "temp dir path is not valid UTF-8".to_owned())?
        .canonicalize_utf8()
        .map_err(|error| error.to_string())?;
    let configured = root.join("injected-home");
    let environment = environment_with(FIXTURE_CARGO_HOME_VARIABLE, configured.as_str());

    let home = fixture_cargo_home(&environment)?;

    if home == configured {
        Ok(())
    } else {
        Err(format!(
            "the injected configuration must be resolved as the home, expected {configured}, got {home}"
        ))
    }
}

/// An unset value falls back beside the shared target through the seam.
#[test]
fn an_unset_home_reaches_the_public_fallback() -> Result<(), String> {
    let home = fixture_cargo_home(&empty_environment())?;

    if home
        .as_str()
        .ends_with("target/theoremc-fixture-cargo-home")
    {
        Ok(())
    } else {
        Err(format!(
            "{home} must be the repository-target fallback when nothing is configured"
        ))
    }
}
