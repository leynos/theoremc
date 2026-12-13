//! Regression tests for the fixture Cargo home.
//!
//! The home decides which package-cache lock a fixture build takes, so every
//! rule it applies is covered here: the fallback, an injected configuration,
//! and the absolute-path requirement. Each case drives the public seam with an
//! injected environment, so no test mutates process state.

use camino::{Utf8Path, Utf8PathBuf};

use super::{
    FIXTURE_CARGO_HOME_VARIABLE, FixtureEnvironment, fixture_cargo_home, prepared_cargo_home,
    resolved_cargo_home,
};

#[test]
fn the_fixture_home_falls_back_beside_the_shared_target() {
    let home = resolved_cargo_home(None);

    assert!(
        home.as_str()
            .ends_with("target/theoremc-fixture-cargo-home"),
        "{home} must sit beside the shared target directory",
    );
}

#[test]
fn an_exported_fixture_home_wins() {
    let home = resolved_cargo_home(Some(Utf8PathBuf::from("/elsewhere/fixture-home")));

    assert_eq!(
        home,
        Utf8Path::new("/elsewhere/fixture-home"),
        "the fetch step exports the home it populated",
    );
}

/// A relative configured home must come back absolute.
///
/// Cargo resolves a relative `CARGO_HOME` against its own working directory,
/// and every fixture build runs in the fixture's temporary directory. A
/// relative home would therefore send each fixture to a different, empty
/// cache, and every frozen build would fail. The value is injected rather than
/// exported, so the test mutates no process state.
#[test]
fn a_relative_fixture_home_is_resolved_to_an_absolute_path() -> Result<(), String> {
    // A unique directory in the working directory, so a relative name can be
    // handed over without two runs sharing one path. Keeping the `TempDir` in
    // scope removes the directory when the test ends.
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
        Err(format!(
            "{home} must be absolute and keep the configured name \
             so a build cannot resolve it from its own directory"
        ))
    }
}

/// An absolute configured home is kept as it is.
#[test]
fn an_absolute_fixture_home_is_unchanged() -> Result<(), String> {
    let temp = tempfile::tempdir().map_err(|error| error.to_string())?;
    // Compare against the canonical spelling: the helper canonicalizes, and a
    // temporary root containing a symlink would otherwise compare unequal.
    let root = Utf8Path::from_path(temp.path())
        .ok_or_else(|| "temp dir path is not valid UTF-8".to_owned())?
        .canonicalize_utf8()
        .map_err(|error| error.to_string())?;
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
struct MapEnvironment {
    name: String,
    value: String,
}

impl MapEnvironment {
    /// Configures `name` with `value`, and nothing else.
    fn new(name: &str, value: &str) -> Self {
        Self {
            name: name.to_owned(),
            value: value.to_owned(),
        }
    }
}

impl FixtureEnvironment for MapEnvironment {
    fn value(&self, name: &str) -> Option<String> {
        (name == self.name).then(|| self.value.clone())
    }
}

/// An environment with nothing configured.
struct EmptyEnvironment;

impl FixtureEnvironment for EmptyEnvironment {
    fn value(&self, _name: &str) -> Option<String> {
        None
    }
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
    let environment = MapEnvironment::new(FIXTURE_CARGO_HOME_VARIABLE, configured.as_str());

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
    let home = fixture_cargo_home(&EmptyEnvironment)?;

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
