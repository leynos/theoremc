//! Fixture builds and the lookup of the suite they generate.
//!
//! A fixture failure has three shapes and each needs its own message: a child
//! that never started, a child that ran and failed, and a successful build whose
//! generated suite cannot then be found. Keeping the three apart here means a
//! captured failure says which one happened.

use camino::{Utf8Path, Utf8PathBuf};

use super::BuildLog;
use super::command_run;
use super::hermetic_cargo::hermetic_cargo;
use super::fixture_inspection::{find_suite_in_build_root, suite_candidates};

/// The directory Cargo writes build-script output under, relative to a target.
const BUILD_SUBDIRECTORY: &str = "debug/build";

/// Identifies the fixture whose build or lookup is being described.
pub(super) struct FixtureIdentity<'a> {
    /// The rewritten `fx_` package name, which names the build directories.
    pub(super) package_name: &'a str,
    /// The fixture's temporary source root.
    pub(super) root: &'a Utf8Path,
    /// The shared target every fixture builds into.
    pub(super) target_dir: &'a Utf8Path,
}

impl FixtureIdentity<'_> {
    /// Describes the fixture for interpolation into an error message.
    fn describe(&self) -> String {
        format!(
            "fixture package {} at {} (shared target {})",
            self.package_name, self.root, self.target_dir
        )
    }

    /// Returns the full path Cargo writes build-script output under.
    fn build_dir(&self) -> Utf8PathBuf {
        self.target_dir.join(BUILD_SUBDIRECTORY)
    }
}

/// Runs `cargo build -vv --color never` in the fixture and returns its log.
///
/// # Errors
///
/// Returns a message naming the command and directory when Cargo cannot start,
/// the exit status with labelled streams when it fails, and an empty log on
/// success.
pub(super) fn build_log(identity: &FixtureIdentity<'_>) -> Result<BuildLog, String> {
    let mut command = hermetic_cargo(identity.root, identity.target_dir)?;
    command.args(["build", "-vv", "--color", "never"]);
    let output = command_run::run(&mut command)
        .map_err(|error| format!("{error}; {} could not be built", identity.describe(),))?;
    if !output.status.success() {
        return Err(format!(
            "{}\n{}",
            command_run::completed_failure(&command, &output),
            identity.describe(),
        ));
    }
    Ok(BuildLog(format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr),
    )))
}

/// Reads the theorem suite the fixture's build script generated.
///
/// # Errors
///
/// Returns a message naming the build directory when it cannot be opened, and
/// naming the package, target and every attempted candidate when no candidate
/// holds a suite.
pub(super) fn generated_suite_contents(identity: &FixtureIdentity<'_>) -> Result<String, String> {
    let build_dir_path = identity.build_dir();
    match find_suite_in_build_root(&build_dir_path, identity.package_name) {
        Ok(Some(contents)) => Ok(contents),
        Ok(None) => {
            let attempted = suite_candidates(&build_dir_path, identity.package_name)
                .map(|candidates| candidates.join(", "))
                .unwrap_or_else(|error| format!("<candidate scan failed: {error}>"));
            Err(format!(
                "no generated theorem_suite.rs was found for {}; attempted under {}: [{}]",
                identity.describe(),
                build_dir_path,
                attempted,
            ))
        }
        Err(error) => Err(format!("{error}; {}", identity.describe())),
    }
}

#[cfg(test)]
#[path = "fixture_build_tests.rs"]
mod tests;
