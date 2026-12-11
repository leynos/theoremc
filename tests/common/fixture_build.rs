//! Running `cargo` against a fixture crate.
//!
//! Every fixture build resolves from the fixture Cargo home and runs
//! `--frozen`, so this is the one place that policy is expressed for a plain
//! `cargo build`. Keeping it beside the fixture's own scaffolding — rather than
//! inside it — leaves each module with a single concern: `fixture_crate` owns
//! the files, and this owns the process.

use camino::Utf8Path;

use super::BuildLog;
use super::fixture_crate::FixtureCrate;
use super::hermetic_cargo::hermetic_cargo;

impl FixtureCrate {
    /// Runs `cargo build` in the fixture crate.
    ///
    /// # Errors
    ///
    /// Returns the combined Cargo output when the command fails or cannot be
    /// executed.
    pub fn cargo_build(&self) -> Result<(), String> {
        self.cargo_build_log().map(|_| ())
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
    pub fn cargo_build_log_in(&self, cargo_home: &Utf8Path) -> Result<BuildLog, String> {
        let output = hermetic_cargo(self.manifest_dir(), self.target_dir(), cargo_home)
            .args(["build", "-vv", "--color", "never", "--frozen"])
            .output()
            .map_err(|error| error.to_string())?;
        let log = format!(
            "{}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr),
        );

        if output.status.success() {
            Ok(BuildLog(log))
        } else {
            Err(log)
        }
    }
}
