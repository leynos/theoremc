//! Cargo command helpers for theorem-file macro fixtures.
//!
//! This module is the process boundary for `theorem_file_macro_bdd.rs`.
//! `fixture_crate.rs` builds temporary crates, then delegates all Cargo
//! invocations here so fixture builds and `cargo kani` runs share one lock, one
//! deadline and one error-reporting format.
//!
//! The lock is a lock *file*, not a mutex: `cargo nextest` runs every test in its
//! own process, so an in-process mutex would serialize nothing and every fixture
//! build would start at once. See `test_helpers::FixtureLock`.

use std::env::VarError;
use std::process::Command;
use std::time::Duration;

use camino::Utf8Path;
use test_helpers::{
    CommandFailure, FixtureOutcome, hermetic_cargo, remaining_fixture_budget, run_fixture_command,
    run_fixture_command_within, run_within_deadline,
};

/// How long one `cargo kani` build may take before the test fails.
///
/// Kani compiles the whole fixture graph with its own compiler into its own
/// target directory, so its first run is a second cold build and is much slower
/// than a fixture `cargo build`. Giving it the ordinary fixture deadline would
/// fail a legitimate verification run on a slow or busy host. It is clamped to
/// what remains of the test's fixture budget, so a build that ran first cannot
/// push the Kani command past nextest's per-test allowance.
const KANI_COMMAND_DEADLINE: Duration = Duration::from_secs(1_080);

/// How long the Kani probe may take before it is reported as a failure.
///
/// `cargo kani --version` starts a toolchain lookup, not a build, so a probe that
/// outlives a minute is a broken environment rather than a slow one. Bounding it
/// separately keeps a hung probe from spending the whole fixture deadline. It
/// also starts the test's fixture budget, so the later build is charged for the
/// probe's time.
const KANI_PROBE_DEADLINE: Duration = Duration::from_secs(60);

#[derive(Clone, Copy)]
pub(crate) enum CargoSubcommand {
    Build,
    KaniList,
    /// Verifies every generated harness rather than only listing them.
    Kani,
}

impl CargoSubcommand {
    const fn args(self) -> &'static [&'static str] {
        match self {
            Self::Build => &["build", "--color", "never"],
            Self::KaniList => &["kani", "list"],
            Self::Kani => &["kani"],
        }
    }

    const fn label(self) -> &'static str {
        match self {
            Self::Build => "build",
            Self::KaniList => "kani list",
            Self::Kani => "kani",
        }
    }
}

/// Runs a Cargo subcommand in the fixture crate directory.
///
/// `CARGO_TARGET_DIR` is set to the target directory every fixture shares, so
/// third-party dependencies compile once per warm target rather than once per
/// fixture; a `cargo clean` or a different `CARGO_TARGET_DIR` starts a new one.
/// Fixtures keep their own artefacts apart through unique package names. The
/// command holds the fixture lock for its whole lifetime and is bounded by the
/// fixture deadline, so it cannot start beside another fixture build or outlive
/// its allowance.
pub(crate) fn cargo_run(
    manifest_dir: &Utf8Path,
    target_dir: &Utf8Path,
    subcommand: CargoSubcommand,
) -> Result<(), CargoRunFailure> {
    cargo_run_output(manifest_dir, target_dir, subcommand).map(|_| ())
}

/// Why a fixture Cargo command did not complete successfully.
///
/// The variants exist because the Kani scenarios skip when the *environment* is
/// unusable but must fail when the command overran: a partial log that happens
/// to contain a library-loader message must not turn a timeout into a skip.
#[derive(Debug)]
pub(crate) enum CargoRunFailure {
    /// The command was never run, or the fixture lock could not be taken.
    NotRun(String),
    /// The command completed with a non-zero exit status.
    Failed(String),
    /// The command overran its deadline.
    TimedOut(String),
}

impl std::fmt::Display for CargoRunFailure {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NotRun(reason) | Self::Failed(reason) | Self::TimedOut(reason) => {
                formatter.write_str(reason)
            }
        }
    }
}

pub(crate) fn cargo_run_output(
    manifest_dir: &Utf8Path,
    target_dir: &Utf8Path,
    subcommand: CargoSubcommand,
) -> Result<String, CargoRunFailure> {
    let mut command = hermetic_cargo(manifest_dir, target_dir);
    command.args(subcommand.args());
    run_locked_command(command, subcommand)
}

/// Runs `command` under the fixture lock and maps the outcome to a failure.
///
/// Every fixture Cargo command — plain build, Kani, and the warnings-denied
/// build — shares this boundary, so each holds the lock for its whole lifetime
/// and is bounded by the deadline.
fn run_locked_command(
    command: Command,
    subcommand: CargoSubcommand,
) -> Result<String, CargoRunFailure> {
    let outcome = match subcommand {
        CargoSubcommand::Build => run_fixture_command(command)
            .map_err(|reason| CargoRunFailure::NotRun(reason.to_string()))?,
        CargoSubcommand::KaniList | CargoSubcommand::Kani => {
            let deadline = KANI_COMMAND_DEADLINE.min(remaining_fixture_budget());
            run_fixture_command_within(command, deadline)
                .map_err(|error| CargoRunFailure::NotRun(error.to_string()))?
        }
    };
    match outcome {
        FixtureOutcome::Completed(output) if output.is_success() => Ok(output.combined()),
        FixtureOutcome::Completed(output) => Err(CargoRunFailure::Failed(format!(
            "cargo {} failed with status {}\nstdout:\n{}\nstderr:\n{}",
            subcommand.label(),
            output.status,
            output.stdout,
            output.stderr,
        ))),
        FixtureOutcome::TimedOut {
            deadline,
            elapsed,
            output,
        } => Err(CargoRunFailure::TimedOut(format!(
            "cargo {} did not finish within {deadline:?} (ran for {elapsed:?}); \
             it printed:\n{output}",
            subcommand.label(),
        ))),
    }
}

/// The development build standard: the parallel `rustc` frontend and, on
/// Linux, the `mold` linker, matching `.cargo/config.toml` and the Makefile.
const STANDARD_RUSTFLAGS: &str = if cfg!(target_os = "linux") {
    "-Zthreads=8 -Clink-arg=-fuse-ld=mold"
} else {
    "-Zthreads=8"
};

/// Runs a Cargo subcommand in the fixture crate with warnings denied.
///
/// The child process owns its flags, so this does not mutate the test
/// process. Assigning `RUSTFLAGS` makes Cargo ignore the `rustflags` in
/// `.cargo/config.toml`, so the development build standard is composed in
/// explicitly. Failing rather than guessing is deliberate: an inherited flag
/// set that this helper cannot read safely would silently weaken the very
/// check the scenario exists to perform.
pub(crate) fn cargo_run_denying_warnings(
    manifest_dir: &Utf8Path,
    target_dir: &Utf8Path,
    subcommand: CargoSubcommand,
) -> Result<(), CargoRunFailure> {
    let inherited = inherited_rustflags().map_err(CargoRunFailure::NotRun)?;
    reject_unfilterable_flags(&inherited).map_err(CargoRunFailure::NotRun)?;
    let encoded = compose_rustflags(STANDARD_RUSTFLAGS, &inherited).join("\u{1f}");
    let mut command = hermetic_cargo(manifest_dir, target_dir);
    command
        .args(subcommand.args())
        .env_remove("RUSTFLAGS")
        .env("CARGO_ENCODED_RUSTFLAGS", encoded);
    run_locked_command(command, subcommand).map(|_| ())
}

/// Composes the build standard, inherited arguments, and the denial as one
/// argument list.
///
/// Inherited arguments keep their boundaries: an encoded argument containing a
/// space stays a single argument, which a whitespace-joined variable could not
/// express. Any inherited lint cap is dropped, because a cap of `warn` would
/// turn the denial back into a warning and let a fixture pass that should fail.
fn compose_rustflags(standard: &str, inherited: &[String]) -> Vec<String> {
    let mut composed: Vec<String> = standard.split_whitespace().map(str::to_owned).collect();
    composed.extend(without_lint_overrides(inherited));
    composed.push("-D".to_owned());
    composed.push("warnings".to_owned());
    composed
}

/// Drops inherited lint overrides that would weaken the strict build.
///
/// A `--cap-lints` cap or an `allow` flag survives the appended `-D warnings`,
/// so both are removed. The separated `--cap-lints warn`, `--allow lint` and
/// `-A lint` forms carry their value in the next argument; the joined
/// `--cap-lints=warn`, `--allow=lint` and `-Alint` forms carry it in the flag.
fn without_lint_overrides(inherited: &[String]) -> Vec<String> {
    let mut kept = Vec::with_capacity(inherited.len());
    let mut skip_value = false;
    for flag in inherited {
        if skip_value {
            skip_value = false;
            continue;
        }
        if matches!(flag.as_str(), "--cap-lints" | "--allow" | "-A") {
            skip_value = true;
            continue;
        }
        if flag.starts_with("--cap-lints=") || flag.starts_with("--allow=") {
            continue;
        }
        if flag.starts_with("-A") && flag.len() > 2 {
            continue;
        }
        kept.push(flag.clone());
    }
    kept
}

/// Rejects inherited flags the filter cannot neutralize.
///
/// `--force-warn` cannot be overridden, including by the appended
/// `-D warnings`, and an `@file` response is expanded after this filter runs,
/// so either could let a warning pass the strict consumer build. Both are
/// rejected before the child Cargo process starts.
fn reject_unfilterable_flags(inherited: &[String]) -> Result<(), String> {
    for flag in inherited {
        if flag == "--force-warn" || flag.starts_with("--force-warn=") {
            return Err(format!(
                "an inherited `--force-warn` would defeat the strict consumer build: {flag}"
            ));
        }
        if flag.starts_with('@') {
            return Err(format!(
                "an inherited response file could bypass the strict consumer build: {flag}"
            ));
        }
    }
    Ok(())
}

/// Resolves the inherited flags from the two environment reads.
///
/// Cargo treats `CARGO_ENCODED_RUSTFLAGS` as authoritative whenever it is
/// present, including when it is empty; only its absence falls back to the
/// space-separated legacy variable. `NotPresent` means unset, while
/// `NotUnicode` names the variable in an error, because silently dropping an
/// unreadable flag set would weaken the scenario it exists to strengthen.
fn inherited_rustflags_from(
    encoded: Result<String, VarError>,
    legacy: Result<String, VarError>,
) -> Result<Vec<String>, String> {
    match encoded {
        Ok(flags) => Ok(split_encoded(&flags)),
        Err(VarError::NotPresent) => match legacy {
            Ok(flags) => Ok(flags.split_whitespace().map(str::to_owned).collect()),
            Err(VarError::NotPresent) => Ok(Vec::new()),
            Err(VarError::NotUnicode(_)) => Err(non_unicode("RUSTFLAGS")),
        },
        Err(VarError::NotUnicode(_)) => Err(non_unicode("CARGO_ENCODED_RUSTFLAGS")),
    }
}

/// Splits an encoded flag list on the unit separator.
fn split_encoded(flags: &str) -> Vec<String> {
    flags
        .split('\u{1f}')
        .filter(|flag| !flag.is_empty())
        .map(str::to_owned)
        .collect()
}

/// Names an unreadable environment variable in an error.
fn non_unicode(variable: &str) -> String {
    format!("{variable} is not valid Unicode")
}

/// Returns the inherited compiler arguments, preserving encoded boundaries.
///
/// Cargo prefers `CARGO_ENCODED_RUSTFLAGS` and separates its arguments with the
/// unit separator rather than whitespace, so an encoded value is read as
/// distinct arguments. When neither variable is set the inherited list is empty
/// rather than an error: most invocations run without one.
///
/// # Errors
///
/// Returns an error naming the selected variable when its value is not valid
/// Unicode. A present `CARGO_ENCODED_RUSTFLAGS`, including an empty value,
/// hides `RUSTFLAGS` entirely, so only the selected read has to be Unicode.
#[expect(
    clippy::disallowed_methods,
    reason = "the fixture build must inherit the host Cargo invocation's rustflags, so it composes them exactly as the Makefile recipes do"
)]
fn inherited_rustflags() -> Result<Vec<String>, String> {
    inherited_rustflags_from(
        std::env::var("CARGO_ENCODED_RUSTFLAGS"),
        std::env::var("RUSTFLAGS"),
    )
}

/// Whether a usable `cargo kani` is available, and why not when it is not.
#[derive(Debug)]
pub(crate) enum KaniAvailability {
    /// `cargo kani --version` succeeded.
    Available,
    /// Kani is not installed, or its toolchain is unusable, for this reason.
    Unavailable(String),
    /// The probe itself did not finish in time.
    TimedOut(Duration),
}

/// Probes for a usable `cargo kani`.
///
/// The probe runs under its own short deadline but **not** under the fixture
/// lock: `cargo kani --version` only queries the toolchain, and taking the lock
/// would let an unrelated fixture build's 540-second hold be reported as Kani
/// being unavailable. A timeout is distinguished from unavailability: the first
/// is a failure of the environment this run must report, the second is a reason
/// to skip.
pub(crate) fn kani_is_available() -> Result<KaniAvailability, String> {
    probe_kani("cargo")
}

/// Probes `program kani --version`, using the production deadline.
///
/// Asking for the remaining budget here starts the test's clock, so the probe's
/// own time is charged to the test rather than being free.
fn probe_kani(program: impl AsRef<std::ffi::OsStr>) -> Result<KaniAvailability, String> {
    probe_kani_within(program, KANI_PROBE_DEADLINE.min(remaining_fixture_budget()))
}

/// Probes `program kani --version` with an explicit deadline.
fn probe_kani_within(
    program: impl AsRef<std::ffi::OsStr>,
    deadline: Duration,
) -> Result<KaniAvailability, String> {
    let mut command = Command::new(program);
    command.args(["kani", "--version"]);
    match run_within_deadline(command, deadline) {
        Ok(output) if output.is_success() => Ok(KaniAvailability::Available),
        Ok(output) => {
            let detail = output.stderr.trim();
            Ok(KaniAvailability::Unavailable(if detail.is_empty() {
                format!(
                    "`cargo kani --version` exited with status {}",
                    output.status
                )
            } else {
                detail.to_owned()
            }))
        }
        Err(CommandFailure::Timeout {
            deadline: overran, ..
        }) => Ok(KaniAvailability::TimedOut(overran)),
        Err(failure @ CommandFailure::Spawn(_)) => Err(failure.to_string()),
    }
}

/// The name of the variable that makes a missing Kani a failure.
pub(crate) const REQUIRE_KANI_VARIABLE: &str = "THEOREMC_REQUIRE_KANI";

/// Maps the `THEOREMC_REQUIRE_KANI` value to the required-Kani policy.
///
/// Only the exact value `1` requires Kani. The comparison is deliberate: an
/// `is_some()` rule would turn any stray value, including `0` or `false`, into
/// a required run, and treating "unset" as the required state would make every
/// developer machine red.
pub(crate) fn kani_required_from(value: Option<&std::ffi::OsStr>) -> bool {
    value.is_some_and(|declared| declared == "1")
}

/// What the Kani scenarios should do with one probe-plus-run outcome.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum KaniOutcome {
    /// The probe and the run both succeeded; the run's output follows.
    Ran(String),
    /// Kani is unavailable, so the check may be skipped.
    Skipped(String),
}

/// Classifies one availability probe and the Kani run that follows it.
///
/// The probe and the run have different meanings, and so do their failures. A
/// failed availability probe — a missing `cargo-kani`, a launch failure, or any
/// non-zero `--version` exit — means Kani is unavailable: a skip when the suite
/// runs without `require_kani`, and a failure when it is required. The probe
/// carries its own reason, so the skip and the refusal both name the observed
/// failure rather than a generic message.
///
/// Everything after a successful probe is a failure, whatever the error says.
/// A toolchain that answers `cargo kani --version` is installed, so a run that
/// then cannot load a shared library or produce output is a broken installation
/// rather than an absent optional tool. Downgrading such a failure to a skip is
/// the silent pass that the required-Kani jobs exist to prevent, so
/// [`KaniOutcome::Skipped`] is only ever produced for a failed probe.
///
/// # Errors
///
/// Returns the run's error unchanged when the probe succeeded, and the
/// required-Kani refusal when the probe failed under `require_kani`.
pub(crate) fn classify_kani_run<F>(
    check: &str,
    probe: Result<(), String>,
    require_kani: bool,
    run: F,
) -> Result<KaniOutcome, String>
where
    F: FnOnce() -> Result<String, String>,
{
    if let Err(reason) = probe {
        return if require_kani {
            Err(format!(
                "THEOREMC_REQUIRE_KANI=1 forbids skipping the Kani {check} check: {reason}"
            ))
        } else {
            Ok(KaniOutcome::Skipped(reason))
        };
    }

    run().map(KaniOutcome::Ran)
}

/// Runs one Kani check exactly as the BDD scenarios do.
///
/// This is the whole gate the scenarios execute: it reads the availability
/// probe and the raw `THEOREMC_REQUIRE_KANI` value, maps that value through
/// [`kani_required_from`], and classifies the outcome. Taking both inputs as
/// arguments means a test can drive the composition the scenarios rely on,
/// without mutating the process environment, and would fail if the mapping
/// were bypassed or replaced by an `is_some()` rule.
///
/// # Errors
///
/// Returns the required-Kani refusal when the probe failed and Kani is
/// required, and the run's error unchanged when the probe succeeded.
pub(crate) fn run_kani_check<F>(
    check: &str,
    probe: Result<(), String>,
    require_kani: Option<&std::ffi::OsStr>,
    run: F,
) -> Result<KaniOutcome, String>
where
    F: FnOnce() -> Result<String, String>,
{
    classify_kani_run(check, probe, kani_required_from(require_kani), run)
}

#[cfg(test)]
#[path = "cargo_runner_tests.rs"]
mod tests;
