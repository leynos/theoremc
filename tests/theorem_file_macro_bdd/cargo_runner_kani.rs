//! The Kani availability policy for the macro fixtures.
//!
//! A scenario either lists or verifies the generated proof harnesses. Kani is
//! an optional tool, so the probe and the run have different meanings: an
//! unavailable Kani may skip, while any failure after a successful probe is a
//! broken installation and must fail.

use std::process::Command;

/// Returns `true` if `cargo kani` is available in the current environment.
///
/// Probes by running `cargo kani --version`. When `cargo-kani` is not
/// installed, `cargo` exits with a non-zero status and emits
/// `error: no such command: 'kani'`; `Command::output()` itself still succeeds
/// because the `cargo` binary was found. The boolean is derived from the exit
/// status alone, so no stderr parsing is required.
pub(crate) fn kani_is_installed() -> bool {
    Command::new("cargo")
        .args(["kani", "--version"])
        .output()
        .is_ok_and(|o| o.status.success())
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
