//! Shared fixture and assertions for the build-script tests.
//!
//! Both test modules build the same temporary crate root, so the fixture and
//! the small error-extraction helpers live here rather than being duplicated.
//! Nothing here touches the process environment.

use std::{env, error::Error, fmt::Debug, io};

use camino::{Utf8Path, Utf8PathBuf};
use cap_std::{ambient_authority, fs_utf8::Dir as Utf8Dir};
use rstest::fixture;

use super::{BuildScriptContext, BuildScriptError, BuildScriptOutput, prepare_build_script};

/// A temporary crate root with a sibling output directory.
pub(super) struct BuildScriptFixture {
    /// Keeps the temporary directory alive for the fixture's lifetime.
    pub(super) _temp_dir: tempfile::TempDir,
    /// The temporary crate root handed to the context.
    pub(super) manifest_dir: Utf8PathBuf,
    /// The output directory inside that crate root.
    pub(super) out_dir: Utf8PathBuf,
    /// Capability-scoped handle to the crate root.
    pub(super) dir: Utf8Dir,
}

impl BuildScriptFixture {
    /// Builds a fixture whose crate root and output directory are temporary.
    ///
    /// # Errors
    ///
    /// Returns the reason when the temporary directory cannot be created or
    /// opened.
    pub(super) fn new() -> Result<Self, Box<dyn Error>> {
        let temp_dir = tempfile::tempdir()?;
        let manifest_dir = Utf8Path::from_path(temp_dir.path())
            .ok_or_else(|| io::Error::other("temp dir path is not valid UTF-8"))?
            .to_path_buf();
        let out_dir = manifest_dir.join("out");
        let dir = Utf8Dir::open_ambient_dir(&manifest_dir, ambient_authority())?;
        dir.create_dir_all("out")?;

        Ok(Self {
            _temp_dir: temp_dir,
            manifest_dir,
            out_dir,
            dir,
        })
    }

    /// Builds a context from this fixture's own directories.
    pub(super) fn context(&self) -> BuildScriptContext {
        BuildScriptContext::new(self.manifest_dir.clone(), self.out_dir.clone())
    }

    /// Builds a context through a stub reader seeded with this fixture.
    pub(super) fn context_from_lookup(&self) -> Result<BuildScriptContext, BuildScriptError> {
        BuildScriptContext::from_lookup(|variable| self.read_cargo_variable(variable))
    }

    /// Supplies a Cargo variable from the fixture, as the environment would.
    pub(super) fn read_cargo_variable(
        &self,
        variable: &'static str,
    ) -> Result<String, env::VarError> {
        match variable {
            "CARGO_MANIFEST_DIR" => Ok(self.manifest_dir.to_string()),
            "OUT_DIR" => Ok(self.out_dir.to_string()),
            _ => Err(env::VarError::NotPresent),
        }
    }

    /// Prepares the build script output from this fixture's context.
    ///
    /// # Errors
    ///
    /// Returns the build error when preparation fails.
    pub(super) fn prepare(&self) -> Result<BuildScriptOutput, BuildScriptError> {
        prepare_build_script(&self.context())
    }
}

/// Supplies a fresh [`BuildScriptFixture`] to each rstest case.
#[fixture]
pub(super) fn build_script_fixture() -> Result<BuildScriptFixture, Box<dyn Error>> {
    BuildScriptFixture::new()
}

/// Report mismatched values without introducing a panic into an I/O test.
pub(super) fn require_equal<T: Debug + PartialEq + ?Sized>(
    actual: &T,
    expected: &T,
    context: &str,
) -> Result<(), Box<dyn Error>> {
    if actual == expected {
        Ok(())
    } else {
        Err(io::Error::other(format!("{context}: expected {expected:?}, got {actual:?}")).into())
    }
}

/// Extract a preparation error while retaining unexpected successful output.
pub(super) fn require_build_error(
    result: Result<BuildScriptOutput, BuildScriptError>,
    context: &str,
) -> Result<BuildScriptError, Box<dyn Error>> {
    match result {
        Err(error) => Ok(error),
        Ok(output) => Err(io::Error::other(format!("{context}: got {output:?}")).into()),
    }
}

/// Extract a context error, retaining unexpected success.
pub(super) fn require_context_error(
    result: Result<BuildScriptContext, BuildScriptError>,
    context: &str,
) -> Result<BuildScriptError, Box<dyn Error>> {
    match result {
        Err(error) => Ok(error),
        Ok(built) => Err(io::Error::other(format!("{context}: got {built:?}")).into()),
    }
}

/// Extract the variable name from an environment error.
pub(super) fn environment_variable(
    error: &BuildScriptError,
    context: &str,
) -> Result<&'static str, Box<dyn Error>> {
    let BuildScriptError::Environment { variable, .. } = error else {
        return Err(io::Error::other(format!(
            "{context}: expected an environment error, got {error:?}"
        ))
        .into());
    };
    Ok(variable)
}
