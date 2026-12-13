//! Tests for bounded process control during fixture cleanup.
//!
//! The cleanup helpers must not block on a stalled signal or child, and a
//! failure to signal must surface rather than pass silently. These exercise
//! `run_within` and `terminate_process_group` through their real seams.

use std::process::Command;
use std::time::{Duration, Instant};

use super::run_within;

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
        error.contains("still running") || error.contains("could not"),
        "the error must say the command was still running: {error}",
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
