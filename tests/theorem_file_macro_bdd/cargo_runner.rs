//! Cargo command helpers for theorem-file macro fixtures.
//!
//! This module is the process boundary for `theorem_file_macro_bdd.rs`.
//! `fixture_crate.rs` builds temporary crates, then delegates all Cargo
//! invocations here so fixture builds and `cargo kani list` runs share one
//! lock, one deadline and one error-reporting format.
//!
//! The lock is a lock *file*, not a mutex: `cargo nextest` runs every test in
//! its own process, so an in-process mutex would serialize nothing and every
//! fixture build would start at once. See `test_helpers::FixtureLock`. Each
//! command also runs under a deadline, so a stall fails its own test with the
//! command and its output rather than waiting for nextest to kill the run.

use std::process::Command;
use std::time::{Duration, Instant};

use camino::Utf8Path;
use test_helpers::{
    CommandFailure, Env, FIXTURE_PREPARATION_DEADLINE, FixtureBudget, FixtureOutcome,
    hermetic_cargo, run_fixture_command, run_fixture_command_within, run_within_deadline,
};

/// How long one `cargo kani` build may take before the test fails.
///
/// Kani compiles the whole fixture graph with its own compiler into its own
/// target directory, so its first run is a second cold build and is much slower
/// than a fixture `cargo build`. It is clamped to what remains of the test's
/// fixture budget, so a build that ran first cannot push the Kani command past
/// nextest's per-test allowance.
const KANI_COMMAND_DEADLINE: Duration = Duration::from_secs(1_080);

/// How long the Kani probe may take before it is reported as a failure.
///
/// `cargo kani --version` starts a toolchain lookup, not a build, so a probe
/// that outlives a minute is a broken environment rather than a slow one.
/// Bounding it separately keeps a hung probe from spending a whole build
/// deadline, and a timeout is a failure rather than a skip.
const KANI_PROBE_DEADLINE: Duration = Duration::from_secs(60);

use super::rustflags::{
    STANDARD_RUSTFLAGS, compose_rustflags, inherited_rustflags, reject_unfilterable_flags,
};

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
            Self::Build => &["build", "--color", "never", "--frozen"],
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

/// Where one fixture Cargo invocation runs and against which home.
///
/// The three directories always travel together — a fixture's manifest
/// directory, the shared target, and the fixture Cargo home — so grouping them
/// keeps every call site stating the same three values in one place. The home
/// is supplied by the caller rather than read here, so a test can drive an
/// invocation against its own environment.
pub(crate) struct CargoInvocation<'a> {
    /// The fixture's own directory, where Cargo finds its manifest.
    pub(crate) manifest_dir: &'a Utf8Path,
    /// The warm target directory every fixture shares.
    pub(crate) target_dir: &'a Utf8Path,
    /// The resolved fixture Cargo home, whose package cache the run takes.
    pub(crate) cargo_home: &'a Utf8Path,
    /// The Cargo subcommand and its fixed arguments.
    pub(crate) subcommand: CargoSubcommand,
}

/// Runs a Cargo subcommand in the fixture crate directory.
///
/// `CARGO_TARGET_DIR` is set to the target directory every fixture shares, so
/// third-party dependencies compile once per run; fixtures keep their own
/// artefacts apart through unique package names. `CARGO_HOME` is the dedicated
/// fixture home, so a build never waits on the caller's package-cache lock. The
/// run holds the cross-process fixture lock for its whole lifetime and is
/// bounded by the shared fixture deadline, so two fixtures cannot build at once
/// on the shared target and a stall fails its own test.
pub(crate) fn cargo_run_output(invocation: &CargoInvocation<'_>) -> Result<String, String> {
    run_bounded(run_cargo(invocation), invocation.subcommand)
}

/// Runs a Cargo subcommand in the fixture crate with warnings denied.
///
/// The child process owns its flags, so this does not mutate the test
/// process. Assigning `RUSTFLAGS` makes Cargo ignore the `rustflags` in
/// `.cargo/config.toml`, so the development build standard is composed in
/// explicitly. Failing rather than guessing is deliberate: an inherited flag
/// set that this helper cannot read safely would silently weaken the very
/// check the scenario exists to perform.
pub(crate) fn cargo_run_denying_warnings(
    invocation: &CargoInvocation<'_>,
    environment: &impl Env,
) -> Result<(), String> {
    let command = denying_warnings_command(invocation, environment)?;
    run_bounded(command, invocation.subcommand).map(|_| ())
}

/// Compiles the strict-warning build outside any timed test.
///
/// Its composed flags differ from a plain build's, so Cargo compiles the
/// dependency graph separately for it and a plain preparation does not cover it.
///
/// # Errors
///
/// Returns the Cargo output when the build fails, overruns or cannot start.
pub(crate) fn cargo_prepare_denying_warnings(
    invocation: &CargoInvocation<'_>,
    environment: &impl Env,
) -> Result<(), String> {
    let command = denying_warnings_command(invocation, environment)?;
    let outcome = run_fixture_command_within(command, FIXTURE_PREPARATION_DEADLINE)
        .map_err(|error| error.to_string())?;
    outcome_to_result(outcome, invocation.subcommand).map(|_| ())
}

/// Composes the strict-warning command shared by the test and its preparation.
fn denying_warnings_command(
    invocation: &CargoInvocation<'_>,
    environment: &impl Env,
) -> Result<Command, String> {
    let inherited = inherited_rustflags(environment)?;
    reject_unfilterable_flags(&inherited)?;
    let composed = compose_rustflags(STANDARD_RUSTFLAGS, &inherited);
    // Filtering can create a suppression the raw list did not show — a bare
    // `-Z` followed by `crate-attr=...` is harmless until an `-A` between them
    // is dropped — so the composed list carries the same rejection.
    reject_unfilterable_flags(&composed)?;
    let encoded = composed.join("\u{1f}");
    let mut command = run_cargo(invocation);
    command
        .env_remove("RUSTFLAGS")
        .env("CARGO_ENCODED_RUSTFLAGS", encoded);
    Ok(command)
}

/// Builds the child command shared by every fixture invocation.
///
/// The directories and the subcommand come from `invocation`, so a caller that
/// states them once cannot pass the manifest directory to one place and a
/// different home to another.
pub(crate) fn run_cargo(invocation: &CargoInvocation<'_>) -> Command {
    let mut command = hermetic_cargo(
        invocation.manifest_dir,
        invocation.target_dir,
        invocation.cargo_home,
    );
    // A plain build pins build-script output to the shared target, where the
    // fixture looks for the generated suite; `cargo kani` keeps its own build
    // directory under `<target>/kani` and fails if one is imposed. The pin is
    // applied here rather than through a new public helper, so `test_helpers`
    // gains no entry point for it.
    if matches!(invocation.subcommand, CargoSubcommand::Build) {
        command.env("CARGO_BUILD_BUILD_DIR", invocation.target_dir.as_str());
    }
    command.args(invocation.subcommand.args());
    command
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

/// Probes for a usable `cargo kani` against the fixture Cargo home.
///
/// The probe uses the fixture home, the same one the fixture's own `cargo kani`
/// run uses, so both find an external subcommand by one rule: Cargo searches
/// `$CARGO_HOME/bin` before `PATH`, so a probe inheriting the caller's home
/// could succeed where the fixture run then fails.
///
/// The probe runs under its own short deadline but **not** under the fixture
/// lock: `cargo kani --version` only queries the toolchain, and taking the lock
/// would let an unrelated fixture build's multi-minute hold be reported as Kani
/// being unavailable. A timeout is distinguished from unavailability: the first
/// is a failure of the environment this run must report, the second a reason to
/// skip.
///
/// # Errors
///
/// Returns an error when the probe cannot be started at all, which is a broken
/// environment rather than a missing tool.
pub(crate) fn kani_is_available(
    cargo_home: &Utf8Path,
    budget: &FixtureBudget,
) -> Result<KaniAvailability, String> {
    let deadline = KANI_PROBE_DEADLINE.min(budget.remaining(Instant::now()));
    let mut command = Command::new("cargo");
    command
        .args(["kani", "--version"])
        .env("CARGO_HOME", cargo_home.as_str());
    probe_kani_within(command, deadline)
}

/// Probes `command kani --version` with an explicit deadline.
fn probe_kani_within(command: Command, deadline: Duration) -> Result<KaniAvailability, String> {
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
/// failed availability probe — a missing `cargo-kani`, a launch failure, or a
/// non-zero `--version` exit — means Kani is unavailable: a skip when the suite
/// runs without `require_kani`, and a failure when it is required.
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

/// Runs `command` under the fixture lock and deadline, mapping the outcome.
///
/// The lock is taken before the command starts and held for its whole lifetime,
/// so the shared target and Cargo home are guarded end to end; the deadline
/// fails a stall with the command and whatever it printed. Every fixture Cargo
/// command goes through here, so no call site can bypass either.
fn run_bounded(command: Command, subcommand: CargoSubcommand) -> Result<String, String> {
    let budget = FixtureBudget::start(Instant::now());
    let outcome = match subcommand {
        CargoSubcommand::Build => run_fixture_command(command, &budget),
        CargoSubcommand::KaniList | CargoSubcommand::Kani => {
            let deadline = KANI_COMMAND_DEADLINE.min(budget.remaining(Instant::now()));
            run_fixture_command_within(command, deadline)
        }
    }
    .map_err(|error| error.to_string())?;
    outcome_to_result(outcome, subcommand)
}

/// Maps a bounded fixture outcome onto a Cargo run result.
///
/// Pure, so a test can prove a timeout is reported as one, not as a completed
/// failure. A killed command's partial output could contain the very diagnostic
/// a caller asserts, so its identity must be explicit rather than implied.
fn outcome_to_result(
    outcome: FixtureOutcome,
    subcommand: CargoSubcommand,
) -> Result<String, String> {
    match outcome {
        FixtureOutcome::Completed(output) if output.is_success() => Ok(output.combined()),
        FixtureOutcome::Completed(output) => Err(format!(
            "cargo {} failed with status {}\nstdout:\n{}\nstderr:\n{}",
            subcommand.label(),
            output.status,
            output.stdout,
            output.stderr,
        )),
        FixtureOutcome::TimedOut {
            deadline,
            elapsed,
            output,
        } => Err(format!(
            concat!(
                "cargo {} did not finish within {deadline:?} ",
                "(ran for {elapsed:?}); it printed:\n{output}",
            ),
            subcommand.label(),
            deadline = deadline,
            elapsed = elapsed,
            output = output,
        )),
    }
}

#[cfg(test)]
#[path = "cargo_runner_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "cargo_prepared_command_tests.rs"]
mod prepared_command_tests;
