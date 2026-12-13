//! Tests for bounded process control during fixture cleanup.
//!
//! The cleanup helpers must not block on a stalled signal or child, and a
//! failure to signal must surface rather than pass silently. These exercise
//! `run_within` and `terminate_process_group` through their real seams.

use std::process::Command;
use std::time::{Duration, Instant};

use super::{Reap, describe_stop, run_within, stop_after_timeout};

/// A command that finishes well inside the bound reports its status.
#[test]
fn a_command_inside_the_bound_reports_its_status() {
    let mut command = Command::new("true");

    let status = run_within(&mut command, Duration::from_secs(5))
        .expect("a command that exits promptly must be reaped");

    assert!(status.success(), "the stub command must exit successfully");
}

/// A command that outlives the bound is killed and reported, not awaited.
///
/// The stub sleeps far longer than the bound; the helper must return an error
/// naming the bound rather than blocking for the sleep.
#[test]
fn a_command_that_outlives_the_bound_is_killed_and_reported() {
    let mut command = Command::new("sh");
    command.args(["-c", "exec sleep 30"]);

    let started = Instant::now();
    let error = run_within(&mut command, Duration::from_millis(200))
        .expect_err("a command that outlives the bound must be reported");

    assert!(
        error.contains("still running"),
        "the error must say the command outlived the bound: {error}",
    );
    assert!(
        error.contains("killed and reaped"),
        "the error must confirm the helper was killed and reaped: {error}",
    );
    assert!(
        started.elapsed() < Duration::from_secs(10),
        "the helper must return near the bound, not after the sleep",
    );
}

/// A command that cannot be spawned is reported, not treated as success.
///
/// `terminate_process_group` runs `pkill`; if it cannot start at all, cleanup
/// must report that rather than believe it signalled the group. Spawning an
/// absent program exercises the same error path without mutating the
/// environment.
#[test]
fn a_command_that_cannot_start_is_reported() {
    let mut command = Command::new("theoremc-absent-pkill-for-tests");

    let error = run_within(&mut command, Duration::from_secs(5))
        .expect_err("a command that cannot start must be reported");

    assert!(
        error.contains("could not start"),
        "the error must say the command could not start: {error}",
    );
}

/// A helper that exits on the kill is reported as killed and reaped.
///
/// `stop_after_timeout` must not claim a kill it did not establish. With a
/// child that is still running when the bound expires, it delivers the kill and
/// then reports the outcome it observed: here, that the helper was reaped.
#[test]
fn a_helper_stopped_after_the_bound_reports_killed_and_reaped() {
    let mut child = Command::new("sh")
        .args(["-c", "exec sleep 30"])
        .spawn()
        .expect("start a helper that outlives its bound");

    let report = stop_after_timeout(&mut child, Duration::from_millis(10));

    assert!(
        report.contains("still running"),
        "the report must say the helper outlived the bound: {report}",
    );
    assert!(
        report.contains("killed and reaped"),
        "the report must confirm the observed reap: {report}",
    );
}

/// Every signal-and-reap combination is reported for what it is.
///
/// The reporting is pure (`describe_stop`), so this covers a delivered or
/// failed signal against an exited, still-running or unreadable child without
/// depending on whether a real process happens to survive `SIGKILL`.
#[test]
fn stop_reports_the_signal_and_reap_outcomes() {
    let cases = [
        (true, Reap::Exited, "killed and reaped", false),
        (
            false,
            Reap::Exited,
            "reaped without a delivered signal",
            true,
        ),
        (
            true,
            Reap::StillRunning,
            "not reaped within the grace period",
            false,
        ),
        (
            true,
            Reap::Failed,
            "could not read the child's status",
            false,
        ),
    ];

    for (signalled, reap, expected, signal_failure) in cases {
        let report = describe_stop(Duration::from_millis(10), signalled, reap);
        assert!(
            report.contains("still running after"),
            "the report must say the helper outlived its bound: {report}",
        );
        assert!(
            report.contains(expected),
            "the report must contain {expected:?}: {report}",
        );
        assert_eq!(
            report.contains("the signal was not delivered"),
            signal_failure,
            "the signal-failure note must appear only when the signal failed: {report}",
        );
        assert!(
            signalled || !report.contains("killed and reaped"),
            "the report must never claim a kill after a failed signal: {report}",
        );
    }
}
