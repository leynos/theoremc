//! Tests for bounded process control during fixture cleanup.
//!
//! The cleanup helpers must not block on a stalled signal or child, and a
//! failure to signal must surface rather than pass silently. These exercise
//! `run_within` and `terminate_process_group` through their real seams.

use std::process::Command;
use std::time::{Duration, Instant};

use super::{run_within, stop_after_timeout, stop_after_timeout_within};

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

/// A helper that ignores the signal and is not reaped is reported as such.
///
/// The helper ignores `SIGTERM`, and a zero reap grace means the child will not
/// be observed to exit inside it. The message must say the child was not reaped
/// within the grace period and must not claim "killed and reaped", so it never
/// asserts a cleanup it did not establish.
#[test]
fn an_unreaped_helper_is_reported_as_not_reaped() {
    let mut child = Command::new("sh")
        .args(["-c", "trap '' TERM; exec sleep 30"])
        .spawn()
        .expect("start a helper that ignores SIGTERM");

    let report = stop_after_timeout_within(&mut child, Duration::from_millis(10), Duration::ZERO);

    // The helper ignores SIGTERM, so the kill signal does not stop it.
    drop(child.kill());
    drop(child.wait());

    assert!(
        report.contains("not reaped within the grace period"),
        "the report must say the helper was not reaped in time: {report}",
    );
    assert!(
        !report.contains("killed and reaped"),
        "the report must not claim a reap it did not observe: {report}",
    );
}
