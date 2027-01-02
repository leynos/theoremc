//! Running `cargo` against a fixture crate.
//!
//! Every fixture build resolves from the fixture Cargo home and runs
//! `--frozen`, so this is the one place that policy is expressed for a plain
//! `cargo build`. Keeping it beside the fixture's own scaffolding — rather than
//! inside it — leaves each module with a single concern: `fixture_crate` owns
//! the files, and this owns the process.

use std::time::Instant;

use camino::Utf8Path;

use super::BuildLog;
use super::fixture_command::{
    FIXTURE_PREPARATION_DEADLINE, FixtureBudget, FixtureOutcome, run_fixture_command,
    run_fixture_command_within,
};
use super::fixture_crate::FixtureCrate;
use super::hermetic_cargo::hermetic_cargo_build;

impl FixtureCrate {
    /// Runs a frozen build with machine-readable messages under the fixture budget.
    ///
    /// # Errors
    ///
    /// Returns process failures and timeouts with their captured diagnostics.
    /// # Examples
    ///
    /// ```text
    /// let output = fixture.cargo_build_json()?;
    /// // Parse build-script-executed events from output.stdout.
    /// ```
    pub fn cargo_build_json(&self) -> Result<super::CommandOutput, String> {
        let mut command =
            hermetic_cargo_build(self.manifest_dir(), self.target_dir(), self.cargo_home());
        command.args(["build", "--message-format=json", "--frozen"]);
        let budget = FixtureBudget::start(Instant::now());
        match run_fixture_command(command, &budget).map_err(|error| error.to_string())? {
            FixtureOutcome::Completed(output) => Ok(output),
            FixtureOutcome::TimedOut {
                deadline,
                elapsed,
                output,
            } => Err(format!(
                "cargo build --message-format=json exceeded {deadline:?} after {elapsed:?}: {output}"
            )),
        }
    }

    /// Runs `cargo build` in the fixture crate.
    ///
    /// # Errors
    ///
    /// Returns the combined Cargo output when the command fails or cannot be
    /// executed.
    pub fn cargo_build(&self) -> Result<(), String> {
        self.cargo_build_log().map(|_| ())
    }

    /// Compiles the fixture outside any timed test.
    ///
    /// Every fixture shares one target directory, so this leaves the dependency
    /// graph warm for the tests that follow. It runs under
    /// `FIXTURE_PREPARATION_DEADLINE` rather than a test's budget.
    ///
    /// # Errors
    ///
    /// Returns the combined Cargo output when the command fails, overruns or
    /// cannot be executed.
    pub fn prepare_build(&self) -> Result<(), String> {
        let mut command =
            hermetic_cargo_build(self.manifest_dir(), self.target_dir(), self.cargo_home());
        command.args(["build", "-vv", "--color", "never", "--frozen"]);
        let outcome = run_fixture_command_within(command, FIXTURE_PREPARATION_DEADLINE)
            .map_err(|error| error.to_string())?;
        build_log_outcome(outcome).map(|_| ())
    }

    /// Runs `cargo build -vv --color never --frozen` and returns the log.
    ///
    /// # Errors
    ///
    /// Returns the combined Cargo output when the command fails or cannot be
    /// executed.
    pub fn cargo_build_log(&self) -> Result<BuildLog, String> {
        self.cargo_build_log_in(self.cargo_home())
    }

    /// Runs the frozen build against `cargo_home` instead of the fixture's own.
    ///
    /// This is the narrow seam the offline-failure regression test needs: a
    /// build pointed at a Cargo home the fetch step never populated must fail
    /// at once, which a shared home would hide behind the package-cache lock.
    ///
    /// # Errors
    ///
    /// Returns the combined Cargo output when the command fails or cannot be
    /// executed.
    ///
    /// The command runs under the fixture lock and a deadline: it is a real
    /// Cargo invocation that shares the fixture target and Cargo home with every
    /// other fixture, and it can stall on either. An overrun fails the test with
    /// the command, the deadline and whatever the build printed, instead of
    /// waiting for nextest to kill the whole run.
    pub fn cargo_build_log_in(&self, cargo_home: &Utf8Path) -> Result<BuildLog, String> {
        let mut command = hermetic_cargo_build(self.manifest_dir(), self.target_dir(), cargo_home);
        command.args(["build", "-vv", "--color", "never", "--frozen"]);
        let budget = FixtureBudget::start(Instant::now());
        let outcome = run_fixture_command(command, &budget).map_err(|error| error.to_string())?;
        build_log_outcome(outcome)
    }
}

/// Maps a fixture build's outcome onto its log.
///
/// Pure, so a test can prove an overrun is a timeout and never a success: a
/// killed build's partial log could contain the very diagnostic a caller is
/// asserting, so its `Failed`/`Completed` identity must be explicit rather than
/// implied by the output.
pub(super) fn build_log_outcome(outcome: FixtureOutcome) -> Result<BuildLog, String> {
    match outcome {
        FixtureOutcome::Completed(output) if output.is_success() => Ok(BuildLog(output.combined())),
        FixtureOutcome::Completed(output) => Err(format!(
            "cargo build failed with status {}\n{}",
            output.status,
            output.combined()
        )),
        FixtureOutcome::TimedOut {
            deadline,
            elapsed,
            output,
        } => Err(format!(
            "cargo build did not finish within {deadline:?} (ran for {elapsed:?})\n{output}"
        )),
    }
}
