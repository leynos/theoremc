//! Unit tests for the fixture Cargo runner's bounded Kani probe.
//!
//! The probe answers three questions — is `cargo kani` usable, unusable for a
//! reason, or did it hang? — and each answer decides whether a scenario runs,
//! skips or fails. The probe-and-run policy itself is covered by
//! [`super::kani_policy_tests`], and the pure outcome mappings by the tests
//! below, so none of these tests needs a compiler.

use std::path::PathBuf;
use std::time::Duration;

use cap_std::fs::PermissionsExt;

use super::{
    CargoRunFailure, CargoSubcommand, KANI_COMMAND_DEADLINE, KaniAvailability, kani_deadline,
    outcome_to_result, probe_kani_within,
};
use test_helpers::FixtureOutcome;

/// A stub `sh` script named `name`, on `PATH`, for the probe tests.
///
/// The probe spawns `program kani --version`, so the stub answers the probe
/// without a compiler. The directory is returned to keep the stub alive.
///
/// # Errors
///
/// Returns an error when the scratch directory, the stub file or its executable
/// permission cannot be created. Setup is fallible because a test that cannot
/// create its stub must report that, rather than panic and take the whole
/// binary down with it.
#[cfg(unix)]
fn stub_program(name: &str, body: &str) -> Result<(tempfile::TempDir, std::path::PathBuf), String> {
    let temp = tempfile::tempdir().map_err(|error| error.to_string())?;
    let dir = cap_std::fs::Dir::open_ambient_dir(temp.path(), cap_std::ambient_authority())
        .map_err(|error| error.to_string())?;
    dir.write(name, format!("#!/bin/sh\n{body}\n"))
        .map_err(|error| error.to_string())?;
    dir.set_permissions(name, cap_std::fs::Permissions::from_mode(0o755))
        .map_err(|error| error.to_string())?;
    let path = temp.path().join(name);
    Ok((temp, path))
}

/// A successful `cargo kani --version` reports Kani as usable.
#[cfg(unix)]
#[test]
fn a_probe_that_succeeds_reports_kani_as_available() -> Result<(), String> {
    let (_temp, program) = stub_program("cargo-ok", "exit 0")?;

    let outcome = probe_kani_within(&program, Duration::from_secs(10));

    if !matches!(outcome, Ok(KaniAvailability::Available)) {
        return Err(format!(
            "a successful probe must report availability, got {outcome:?}"
        ));
    }
    Ok(())
}

/// A failing probe carries the tool's own stderr, so a skip names the reason.
#[cfg(unix)]
#[test]
fn a_probe_that_fails_carries_the_reason_from_stderr() -> Result<(), String> {
    let (_temp, program) = stub_program(
        "cargo-missing",
        "echo \"error: no such command: 'kani'\" >&2; exit 101",
    )?;

    let outcome = probe_kani_within(&program, Duration::from_secs(10));

    let Ok(KaniAvailability::Unavailable(reason)) = outcome else {
        return Err(format!(
            "a failing probe must report unavailability, got {outcome:?}"
        ));
    };
    if !reason.contains("no such command") {
        return Err(format!(
            "the reason must come from the probe's stderr, got: {reason}"
        ));
    }
    Ok(())
}

/// A probe that cannot start at all is an environment error, so the caller
/// fails instead of skipping a scenario for a reason it cannot name.
#[test]
fn a_probe_that_cannot_start_is_an_error_not_a_skip() {
    let missing = PathBuf::from("/nonexistent/cargo-for-the-kani-probe");

    let outcome = probe_kani_within(&missing, Duration::from_secs(10));

    assert!(
        outcome.is_err(),
        "a probe that cannot start must fail the test, got {outcome:?}",
    );
}

/// A probe that hangs is distinguished from one that is absent, so a busy host
/// is never reported as a missing verifier.
#[cfg(unix)]
#[test]
fn a_probe_that_outlives_its_deadline_reports_a_timeout() -> Result<(), String> {
    let (_temp, program) = stub_program("cargo-hung", "exec sleep 30")?;
    let started = std::time::Instant::now();

    let outcome = probe_kani_within(&program, Duration::from_millis(300));

    if !matches!(outcome, Ok(KaniAvailability::TimedOut(_))) {
        return Err(format!(
            "a hung probe must be distinguishable from a missing one, got {outcome:?}"
        ));
    }
    if started.elapsed() >= Duration::from_secs(20) {
        return Err("the probe must return at its deadline".to_owned());
    }
    Ok(())
}

/// Builds a completed fixture outcome with `status` and `stdout`.
///
/// `ExitStatus::from_raw` is Unix-only, so the outcome tests that use it are
/// gated the same way; the Kani deadline test runs everywhere.
#[cfg(unix)]
fn completed(code: i32, stdout: &str) -> FixtureOutcome {
    use std::os::unix::process::ExitStatusExt;

    FixtureOutcome::Completed(test_helpers::CommandOutput {
        status: std::process::ExitStatus::from_raw(code << 8),
        stdout: stdout.to_owned(),
        stderr: String::new(),
    })
}

/// A successful run returns its combined output.
#[cfg(unix)]
#[test]
fn a_successful_run_returns_its_output() {
    let result = outcome_to_result(completed(0, "harnesses"), CargoSubcommand::KaniList);

    assert!(
        matches!(result, Ok(ref output) if output == "harnesses"),
        "a successful Kani run must report what it printed, got {result:?}",
    );
}

/// A completed failing run is `Failed`, with the status and both streams, so a
/// caller asserting a diagnostic gets the build's own message.
#[cfg(unix)]
#[test]
fn a_completed_failing_run_is_a_failed_failure() {
    let error = outcome_to_result(completed(1, "compile error"), CargoSubcommand::Build)
        .expect_err("a non-zero status must fail");

    assert!(
        matches!(error, CargoRunFailure::Failed(ref message) if message.contains("compile error")),
        "a completed failing build must carry its output, got {error:?}",
    );
}

/// An overrun is `TimedOut` and never `Failed`.
///
/// The Kani scenarios skip only for an unusable environment, and the negative
/// build assertions accept only `Failed`; a timeout read as either would let a
/// killed command masquerade as a real result.
#[test]
fn a_timed_out_run_is_a_timeout_and_never_a_failed_build() {
    let outcome = FixtureOutcome::TimedOut {
        deadline: Duration::from_secs(5),
        elapsed: Duration::from_secs(6),
        output: "partial output".to_owned(),
    };

    let error =
        outcome_to_result(outcome, CargoSubcommand::Kani).expect_err("an overrun must fail");

    assert!(
        matches!(error, CargoRunFailure::TimedOut(_)),
        "an overrun must map to TimedOut, got {error:?}",
    );
    assert!(
        !matches!(error, CargoRunFailure::Failed(_)),
        "an overrun must never be reported as a completed failure",
    );
}

/// The Kani deadline is the lesser of its own ceiling and the test's remaining
/// budget, so it compiles the whole graph but cannot outlive the test.
#[test]
fn the_kani_deadline_is_the_lesser_of_its_ceiling_and_the_budget() {
    assert_eq!(
        kani_deadline(KANI_COMMAND_DEADLINE * 2),
        KANI_COMMAND_DEADLINE,
        "a fresh budget must not give Kani more than its ceiling",
    );
    assert_eq!(
        kani_deadline(Duration::from_secs(30)),
        Duration::from_secs(30),
        "a nearly spent budget must cap the Kani deadline",
    );
}
