//! Regression tests for the fixture command entry point.
//!
//! The lock and the deadline have their own tests; these cover the composition
//! and the operator override. The override is parsed by a pure function so the
//! tests never mutate the process environment, which the workspace's testing
//! policy forbids.

use std::ffi::OsStr;
use std::process::Command;
use std::time::Duration;

use super::{
    DEFAULT_FIXTURE_COMMAND_TIMEOUT, FixtureOutcome, MINIMUM_FIXTURE_DEADLINE, TEST_FIXTURE_BUDGET,
    command_deadline, deadline_from_override, remaining_fixture_budget, run_locked,
};
use crate::integration::fixture_lock::FixtureLock;

#[test]
fn the_default_deadline_fires_before_nextest_allows_the_group() {
    assert!(
        DEFAULT_FIXTURE_COMMAND_TIMEOUT < Duration::from_secs(600),
        "the deadline must stay below ten warning periods so an ordinary host \
         reports the overrun itself; got {DEFAULT_FIXTURE_COMMAND_TIMEOUT:?}",
    );
    assert!(
        DEFAULT_FIXTURE_COMMAND_TIMEOUT >= Duration::from_secs(60),
        "a deadline below a minute would fail ordinary cold builds; got {DEFAULT_FIXTURE_COMMAND_TIMEOUT:?}",
    );
}

#[test]
fn the_per_test_budget_leaves_room_inside_the_group_allowance() {
    assert!(
        TEST_FIXTURE_BUDGET < Duration::from_secs(1_200),
        "the per-test budget must fire before the group allowance; got \
         {TEST_FIXTURE_BUDGET:?}",
    );
    assert!(
        TEST_FIXTURE_BUDGET >= DEFAULT_FIXTURE_COMMAND_TIMEOUT,
        "the budget must admit at least one command at its default deadline; \
         got {TEST_FIXTURE_BUDGET:?}",
    );
}

#[test]
fn the_budget_lowers_a_configured_deadline_but_never_raises_it() {
    let configured = Duration::from_secs(540);
    let almost_spent = Duration::from_secs(30);

    assert_eq!(
        command_deadline(configured, almost_spent),
        almost_spent,
        "a command must not outlive the test's remaining budget",
    );
    assert_eq!(
        command_deadline(configured, Duration::from_secs(1_140)),
        configured,
        "a fresh test must not give a command more than its configured deadline",
    );
}

#[test]
fn a_fresh_test_still_has_almost_all_of_its_budget() {
    let remaining = remaining_fixture_budget();

    assert!(
        remaining <= TEST_FIXTURE_BUDGET
            && remaining > TEST_FIXTURE_BUDGET / 2
            && remaining >= MINIMUM_FIXTURE_DEADLINE,
        "a test that has just started must still have nearly its whole \
         budget, and never less than one command's minimum; got {remaining:?} \
         of {TEST_FIXTURE_BUDGET:?}",
    );
}

#[test]
fn an_absent_override_keeps_the_default() {
    assert_eq!(
        deadline_from_override(None),
        DEFAULT_FIXTURE_COMMAND_TIMEOUT,
        "no override means the default deadline",
    );
}

#[test]
fn a_positive_override_replaces_the_default() {
    let timeout = deadline_from_override(Some(OsStr::new("1200")));

    assert_eq!(timeout, Duration::from_secs(1200), "the override must win");
}

#[test]
fn surrounding_whitespace_is_tolerated_in_the_override() {
    let timeout = deadline_from_override(Some(OsStr::new(" 90 ")));

    assert_eq!(
        timeout,
        Duration::from_secs(90),
        "the value must be trimmed"
    );
}

#[test]
fn a_malformed_override_falls_back_to_the_default() {
    for value in ["", "  ", "soon", "0", "-5", "1.5"] {
        assert_eq!(
            deadline_from_override(Some(OsStr::new(value))),
            DEFAULT_FIXTURE_COMMAND_TIMEOUT,
            "{value:?} must not replace the default deadline",
        );
    }
}

#[cfg(unix)]
#[test]
fn a_shell_command_runs_through_the_entry_point() -> Result<(), String> {
    let temp = tempfile::tempdir().map_err(|error| error.to_string())?;
    let directory = camino::Utf8Path::from_path(temp.path())
        .ok_or_else(|| "the scratch path is not UTF-8".to_owned())?;
    let lock = FixtureLock::acquire_in(directory, Duration::from_secs(5))?;
    let mut command = Command::new("sh");
    command.args(["-c", "echo through-the-entry-point"]);

    let outcome = run_locked(&lock, command, super::fixture_command_timeout())?;
    let FixtureOutcome::Completed(output) = outcome else {
        return Err("a short shell command must complete".to_owned());
    };

    if !output.stdout.contains("through-the-entry-point") {
        return Err(format!(
            "the entry point must return the command's output, got: {:?}",
            output.stdout
        ));
    }
    Ok(())
}

#[cfg(unix)]
#[test]
fn a_timed_out_command_is_reported_as_a_timeout_not_an_error() -> Result<(), String> {
    let temp = tempfile::tempdir().map_err(|error| error.to_string())?;
    let directory = camino::Utf8Path::from_path(temp.path())
        .ok_or_else(|| "the scratch path is not UTF-8".to_owned())?;
    let lock = FixtureLock::acquire_in(directory, Duration::from_secs(5))?;
    let mut command = Command::new("sh");
    command.args(["-c", "exec sleep 30"]);

    let outcome = run_locked(&lock, command, Duration::from_millis(300))?;

    match outcome {
        FixtureOutcome::TimedOut { deadline, .. } => {
            if deadline != Duration::from_millis(300) {
                return Err(format!(
                    "the reported deadline must be the one applied, got {deadline:?}"
                ));
            }
            Ok(())
        }
        FixtureOutcome::Completed(output) => Err(format!(
            "a command past its deadline must not complete, got status {}",
            output.status
        )),
    }
}

/// A child left behind by a killed owner is reaped before the next command.
///
/// A signal that kills the test skips its destructors, so its `cargo` child
/// survives in its own process group while the lock is released. The recorded
/// process id must let the next command, which holds the lock, remove that
/// survivor before it starts work of its own.
#[cfg(unix)]
#[test]
fn a_fixture_command_reaps_a_child_left_by_a_killed_owner() -> Result<(), String> {
    use std::os::unix::process::CommandExt;

    let temp = tempfile::tempdir().map_err(|error| error.to_string())?;
    let directory = camino::Utf8Path::from_path(temp.path())
        .ok_or_else(|| "the scratch path is not UTF-8".to_owned())?;
    let lock = FixtureLock::acquire_in(directory, Duration::from_secs(5))?;
    let record = super::super::child_record::record_path(lock.path());

    // Simulate a killed owner: the child leads its own process group, the
    // record names it, and the lock is released while the child still runs.
    let mut stale_command = Command::new("sh");
    stale_command.args(["-c", "exec sleep 30"]).process_group(0);
    let stale = stale_command.spawn().map_err(|error| error.to_string())?;
    let stale_pid = stale.id();
    super::super::child_record::record(&record, stale_pid);
    drop(stale);
    drop(lock);

    let replacement_lock = FixtureLock::acquire_in(directory, Duration::from_secs(5))?;
    let mut replacement = Command::new("sh");
    replacement.args(["-c", "exit 0"]);
    let outcome = run_locked(&replacement_lock, replacement, Duration::from_secs(5))?;
    let FixtureOutcome::Completed(output) = outcome else {
        return Err("the replacement command must complete".to_owned());
    };
    if !output.is_success() {
        return Err(format!(
            "the replacement command must succeed, got {}",
            output.status
        ));
    }

    if process_is_alive(stale_pid) {
        return Err(format!(
            "the stale fixture child {stale_pid} must have been reaped before the next command ran"
        ));
    }
    Ok(())
}

/// Returns whether `pid` names a live, non-zombie process.
///
/// A killed orphan is reaped by whatever inherits it, which can be a PID 1 that
/// never calls `wait`; such a process has stopped, so it counts as gone.
#[cfg(unix)]
fn process_is_alive(pid: u32) -> bool {
    let started = std::time::Instant::now();
    while started.elapsed() < Duration::from_secs(5) {
        let exists = Command::new("kill")
            .args(["-0", &pid.to_string()])
            .stderr(std::process::Stdio::null())
            .status()
            .is_ok_and(|status| status.success());
        let zombie = Command::new("ps")
            .args(["-o", "stat=", "-p", &pid.to_string()])
            .stderr(std::process::Stdio::null())
            .output()
            .is_ok_and(|output| {
                String::from_utf8_lossy(&output.stdout)
                    .trim()
                    .starts_with('Z')
            });
        if !exists || zombie {
            return false;
        }
        std::thread::sleep(Duration::from_millis(25));
    }
    true
}

/// The supervisor enforces its bound without any runner watching it.
///
/// This is the cancelled-owner case: the shell supervisor outlives the process
/// that started it and kills the whole process group itself. The margin is
/// shortened so the test does not wait for the production one.
#[cfg(unix)]
#[test]
fn the_supervisor_ends_a_command_that_outlives_its_bound() -> Result<(), String> {
    let mut command = Command::new("sh");
    command.args(["-c", "exec sleep 30"]);
    let started = std::time::Instant::now();
    let supervised = super::supervise(
        &command,
        Duration::from_millis(200),
        Duration::from_millis(200),
    );

    let outcome = super::super::run_within_deadline(supervised, Duration::from_secs(10));

    let output = outcome.map_err(|failure| failure.to_string())?;
    if output.is_success() {
        return Err("the supervisor must kill the overrunning command".to_owned());
    }
    if started.elapsed() >= Duration::from_secs(10) {
        return Err("the supervisor must end the command by its own bound".to_owned());
    }
    Ok(())
}
