//! Fixture builds and the lookup of the suite they generate.
//!
//! A fixture failure has three shapes and each needs its own message: a child
//! that never started, a child that ran and failed, and a successful build whose
//! generated suite cannot then be found. Keeping the three apart here means a
//! captured failure says which one happened.

#[cfg(unix)]
use std::os::unix::process::CommandExt;
use std::process::{Command, Stdio};
use std::time::Duration;

use camino::{Utf8Path, Utf8PathBuf};

use super::BuildLog;
use super::command_run;
use super::fixture_inspection::{find_suite_in_build_root, suite_candidates};
use super::fixture_running_build::{
    BUILD_STDERR_FILE, BUILD_STDOUT_FILE, RunningBuild, create_log,
};
use super::hermetic_cargo::hermetic_cargo_build;

/// The directory Cargo writes build-script output under, relative to a target.
const BUILD_SUBDIRECTORY: &str = "debug/build";

/// The deadline every blocking fixture build carries.
///
/// Nextest bounds each test, but a direct `cargo test` run does not, so a
/// fixture build that never finishes must fail with the child reaped rather
/// than hang the suite. An hour matches the bound the concurrency suite applies
/// to its own builds and is well inside the nested-build allowance.
pub const FIXTURE_BUILD_BOUND: Duration = Duration::from_secs(3600);

/// Identifies the fixture whose build or lookup is being described.
#[derive(Clone)]
pub(super) struct FixtureIdentity {
    /// The rewritten `fx_` package name, which names the build directories.
    pub(super) package_name: String,
    /// The fixture's temporary source root.
    pub(super) root: Utf8PathBuf,
    /// The shared target every fixture builds into.
    pub(super) target_dir: Utf8PathBuf,
    /// The Cargo home the fixture build resolves from.
    pub(super) cargo_home: Utf8PathBuf,
}

impl FixtureIdentity {
    /// Captures the identity of a fixture at `root` building into `target_dir`.
    pub(super) fn new(
        package_name: &str,
        root: &Utf8Path,
        target_dir: &Utf8Path,
        cargo_home: &Utf8Path,
    ) -> Self {
        Self {
            package_name: package_name.to_owned(),
            root: root.to_path_buf(),
            target_dir: target_dir.to_path_buf(),
            cargo_home: cargo_home.to_path_buf(),
        }
    }

    /// Describes the fixture for interpolation into an error message.
    pub(super) fn describe(&self) -> String {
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

/// Starts `cargo build -vv --color never` in the fixture without waiting for it.
///
/// The child's streams are redirected to files in the fixture root, so nothing
/// has to drain them while the build runs and their content outlives a failed
/// readiness check.
///
/// # Errors
///
/// Returns a message naming the command and directory when Cargo cannot start,
/// or the log paths when they cannot be created.
pub(super) fn spawn_build(identity: &FixtureIdentity) -> Result<RunningBuild, String> {
    spawn_build_in(identity, &identity.cargo_home)
}

/// Starts a build against `cargo_home` instead of the fixture's own.
///
/// This is the narrow seam the offline-failure regression needs: a build
/// pointed at an unfetched home must fail at once rather than resolving.
///
/// # Errors
///
/// Returns the same errors as [`spawn_build`].
pub(super) fn spawn_build_in(
    identity: &FixtureIdentity,
    cargo_home: &Utf8Path,
) -> Result<RunningBuild, String> {
    let mut command = hermetic_cargo_build(&identity.root, &identity.target_dir, cargo_home);
    command.args(["build", "-vv", "--color", "never", "--frozen"]);
    spawn_redirected(identity, command)
}

/// Starts `command`, redirecting both streams to the fixture's own log files.
///
/// This is the seam the log-reading test uses: it can supply a stub command and
/// still exercise the real redirection and collection path.
///
/// # Errors
///
/// Returns the log path when it cannot be created, or the command and directory
/// when the child cannot be started.
fn spawn_redirected(
    identity: &FixtureIdentity,
    mut command: Command,
) -> Result<RunningBuild, String> {
    let stdout_path = identity
        .target_dir
        .join(format!("{}-{BUILD_STDOUT_FILE}", identity.package_name));
    let stderr_path = identity
        .target_dir
        .join(format!("{}-{BUILD_STDERR_FILE}", identity.package_name));
    let stdout = create_log(&stdout_path)
        .map_err(|error| format!("{error}; {}", identity.describe()))?
        .into_std();
    let stderr = create_log(&stderr_path)
        .map_err(|error| format!("{error}; {}", identity.describe()))?
        .into_std();
    // On Unix, put the child in its own process group so cleanup can kill
    // Cargo's descendants (the build script, rustc) along with Cargo itself.
    // Killing only Cargo leaves a barrier script polling and holding the shared
    // lock. Windows has no process-group API in `std`, so there the child is
    // reaped and descendants are left to their own exit; the fixture suites are
    // Unix-only in practice. See `terminate_process_group`.
    #[cfg(unix)]
    command.process_group(0);
    command
        .stdout(Stdio::from(stdout))
        .stderr(Stdio::from(stderr));
    let child = command.spawn().map_err(|error| {
        format!(
            "{}; {} could not be built",
            command_run::spawn_failure(&command, &error),
            identity.describe(),
        )
    })?;
    Ok(RunningBuild {
        command,
        child: Some(child),
        identity: identity.clone(),
    })
}

/// Runs `cargo build -vv --color never` in the fixture and returns its log.
///
/// # Errors
///
/// Returns a message naming the command and directory when Cargo cannot start,
/// the exit status with labelled streams when it fails, the fixture identity
/// when the child outlives [`FIXTURE_BUILD_BOUND`], and an empty log on
/// success.
pub(super) fn build_log(identity: &FixtureIdentity) -> Result<BuildLog, String> {
    spawn_build(identity)?.wait_within(FIXTURE_BUILD_BOUND)
}

/// Runs a build against `cargo_home` and returns its log.
///
/// # Errors
///
/// Returns the same errors as [`build_log`].
pub(super) fn build_log_in(
    identity: &FixtureIdentity,
    cargo_home: &Utf8Path,
) -> Result<BuildLog, String> {
    spawn_build_in(identity, cargo_home)?.wait_within(FIXTURE_BUILD_BOUND)
}

/// Reads the theorem suite the fixture's build script generated.
///
/// # Errors
///
/// Returns a message naming the build root when it cannot be inspected, and
/// naming the package, target and every attempted candidate when no candidate
/// holds a suite.
pub(super) fn generated_suite_contents(identity: &FixtureIdentity) -> Result<String, String> {
    let build_dir_path = identity.build_dir();
    match find_suite_in_build_root(&build_dir_path, &identity.package_name) {
        Ok(Some(contents)) => Ok(contents),
        Ok(None) => {
            let attempted = suite_candidates(&build_dir_path, &identity.package_name).map_or_else(
                |error| format!("<candidate scan failed: {error}>"),
                |candidates| candidates.join(", "),
            );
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
