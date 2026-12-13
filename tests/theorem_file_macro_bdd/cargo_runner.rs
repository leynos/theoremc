//! Cargo command serialization helpers for theorem-file macro fixtures.
//!
//! This module is the process boundary for `theorem_file_macro_bdd.rs`.
//! `fixture_crate.rs` builds temporary crates, then delegates all Cargo
//! invocations here so fixture builds and `cargo kani list` runs share one
//! lock, target-directory policy, and error-reporting format.

use std::process::Command;
use std::sync::{Mutex, MutexGuard, PoisonError};

use camino::Utf8Path;
use test_helpers::hermetic_cargo;

use test_helpers::Env;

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

/// Proof that `FIXTURE_CARGO_LOCK` is held by the current thread.
///
/// Pass a `CargoGuard<'_>` to fixture Cargo helpers to enforce at compile time
/// that no caller bypasses the serialization contract.
pub(crate) struct CargoGuard<'a> {
    _guard: std::sync::MutexGuard<'a, ()>,
}

impl CargoGuard<'_> {
    pub(crate) fn acquire() -> Self {
        Self {
            _guard: recover_mutex_guard(&FIXTURE_CARGO_LOCK),
        }
    }
}

/// Serializes fixture Cargo commands within a libtest process.
///
/// `cargo` writes lock files, registry caches, and incremental artefacts to
/// paths derived from the manifest directory. When multiple fixture crates run
/// `cargo build` concurrently they race on the shared registry cache and on
/// any workspace-level `Cargo.lock`, producing spurious build failures even
/// though every fixture builds into the shared warm target. Nextest's
/// `nested-cargo-builds` group serializes these tests across processes; this
/// mutex covers the libtest threads inside one process.
///
/// Every fixture build resolves from the dedicated fixture Cargo home, so it
/// takes that home's package-cache lock rather than the caller's, and it runs
/// `--frozen`, so it never needs the lock for an index update. Two fixture
/// builds still share one warm target directory and one Cargo home, so running
/// them at once would have them contend for the same lock and interleave their
/// artefacts. A single global mutex keeps them apart; the alternative, a
/// private home and target per fixture, would lose the warm cache that keeps
/// these builds to seconds.
pub(crate) static FIXTURE_CARGO_LOCK: Mutex<()> = Mutex::new(());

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
/// caller must supply a [`CargoGuard`] proving that `FIXTURE_CARGO_LOCK` is
/// held, because the target, the home, and workspace-level lock files are
/// still shared across invocations.
pub(crate) fn cargo_run_output(
    invocation: &CargoInvocation<'_>,
    _guard: &CargoGuard<'_>,
) -> Result<String, String> {
    let output = run_cargo(invocation)
        .output()
        .map_err(|error| error.to_string())?;
    command_result(invocation.subcommand, &output)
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
    _guard: &CargoGuard<'_>,
) -> Result<(), String> {
    let inherited = inherited_rustflags(environment)?;
    reject_unfilterable_flags(&inherited)?;
    let composed = compose_rustflags(STANDARD_RUSTFLAGS, &inherited);
    // Filtering can create a suppression the raw list did not show — a bare
    // `-Z` followed by `crate-attr=...` is harmless until an `-A` between them
    // is dropped — so the composed list carries the same rejection.
    reject_unfilterable_flags(&composed)?;
    let encoded = composed.join("\u{1f}");
    let output = run_cargo(invocation)
        .env_remove("RUSTFLAGS")
        .env("CARGO_ENCODED_RUSTFLAGS", encoded)
        .output()
        .map_err(|error| error.to_string())?;
    command_result(invocation.subcommand, &output).map(|_| ())
}

/// Builds the child command shared by every fixture invocation.
///
/// The directories and the subcommand come from `invocation`, so a caller that
/// states them once cannot pass the manifest directory to one place and a
/// different home to another.
pub(crate) fn run_cargo(invocation: &CargoInvocation<'_>) -> Command {
    let mut command = match invocation.subcommand {
        // A plain build pins build-script output to the shared target, where the
        // fixture looks for the generated suite; `cargo kani` keeps its own build
        // directory under `<target>/kani` and fails if one is imposed.
        CargoSubcommand::Build => test_helpers::hermetic_cargo_build(
            invocation.manifest_dir,
            invocation.target_dir,
            invocation.cargo_home,
        ),
        CargoSubcommand::KaniList | CargoSubcommand::Kani => hermetic_cargo(
            invocation.manifest_dir,
            invocation.target_dir,
            invocation.cargo_home,
        ),
    };
    command.args(invocation.subcommand.args());
    command
}

pub(crate) fn recover_mutex_guard(mutex: &Mutex<()>) -> MutexGuard<'_, ()> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Returns `true` if `cargo kani` is available in the current environment.
///
/// Probes by running `cargo kani --version`. When `cargo-kani` is not
/// installed, `cargo` exits with a non-zero status and emits
/// `error: no such command: 'kani'`; `Command::output()` itself still succeeds
/// because the `cargo` binary was found. The boolean is derived from the exit
/// status alone, so no stderr parsing is required.
///
/// The probe uses the fixture Cargo home, the same one the fixture's own
/// `cargo kani` run uses, so both find an external subcommand by one rule.
/// Cargo searches `$CARGO_HOME/bin` before `PATH`, so a probe inheriting the
/// caller's home could succeed where the fixture run then fails: it would see
/// a `cargo-kani` in the caller's `$CARGO_HOME/bin` that the fixture build,
/// searching the fixture home and then `PATH`, cannot reach. A `cargo-kani`
/// that is only in a `$CARGO_HOME/bin` absent from `PATH` is therefore not
/// found by either, and the Kani scenarios skip together rather than one
/// passing on another's behalf.
///
/// Using the fixture home costs nothing here: a version probe never opens the
/// package cache, so it cannot contend for the lock the fixture builds avoid.
///
/// `cargo_home` is the same resolved home the fixture builds receive, so the
/// probe and the run look for `cargo-kani` in one place.
pub(crate) fn kani_is_installed(cargo_home: &Utf8Path) -> bool {
    Command::new("cargo")
        .args(["kani", "--version"])
        .env("CARGO_HOME", cargo_home.as_str())
        .output()
        .is_ok_and(|output| output.status.success())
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
    is_installed: bool,
    require_kani: bool,
    run: F,
) -> Result<KaniOutcome, String>
where
    F: FnOnce() -> Result<String, String>,
{
    if !is_installed {
        let reason = "the cargo kani --version probe failed";
        return if require_kani {
            Err(format!(
                "THEOREMC_REQUIRE_KANI=1 forbids skipping the Kani {check} check: {reason}"
            ))
        } else {
            Ok(KaniOutcome::Skipped(reason.to_owned()))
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
    is_installed: bool,
    require_kani: Option<&std::ffi::OsStr>,
    run: F,
) -> Result<KaniOutcome, String>
where
    F: FnOnce() -> Result<String, String>,
{
    classify_kani_run(check, is_installed, kani_required_from(require_kani), run)
}

fn command_result(
    subcommand: CargoSubcommand,
    output: &std::process::Output,
) -> Result<String, String> {
    if output.status.success() {
        return Ok(format!(
            "{}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr),
        ));
    }

    Err(format!(
        "cargo {} failed with status {}\nstdout:\n{}\nstderr:\n{}",
        subcommand.label(),
        output.status,
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr),
    ))
}

#[cfg(test)]
#[path = "cargo_runner_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "cargo_prepared_command_tests.rs"]
mod prepared_command_tests;
