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

/// Runs `script` through the entry point on a scratch lock.
#[cfg(unix)]
fn run_script(script: &str, deadline: Duration) -> Result<FixtureOutcome, String> {
    let temp = tempfile::tempdir().map_err(|error| error.to_string())?;
    let directory = camino::Utf8Path::from_path(temp.path())
        .ok_or_else(|| "the scratch path is not UTF-8".to_owned())?;
    let lock = FixtureLock::acquire_in(directory, Duration::from_secs(5))?;
    let mut command = Command::new("sh");
    command.args(["-c", script]);

    run_locked(&lock, command, deadline)
}

#[cfg(unix)]
#[test]
fn a_shell_command_runs_through_the_entry_point() -> Result<(), String> {
    let outcome = run_script(
        "echo through-the-entry-point",
        super::fixture_command_timeout(),
    )?;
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

/// A survivor keeps the fixture lock held after its owner is killed.
///
/// The lock descriptor is inherited by every child, so a fixture command's
/// supervisor keeps holding it when the test that started it dies. A later run
/// therefore cannot start beside the survivor: its lock acquisition fails while
/// the survivor lives, and succeeds once it is gone. The child here stands in
/// for the supervisor; it inherits the descriptor from this process and starts
/// in its own group, as the supervised command does.
#[cfg(unix)]
#[test]
fn a_survivor_keeps_the_fixture_lock_held() -> Result<(), String> {
    use std::os::unix::process::CommandExt;

    let temp = tempfile::tempdir().map_err(|error| error.to_string())?;
    let directory = camino::Utf8Path::from_path(temp.path())
        .ok_or_else(|| "the scratch path is not UTF-8".to_owned())?;
    let lock = FixtureLock::acquire_in(directory, Duration::from_secs(5))?;
    let mut survivor_command = Command::new("sh");
    survivor_command
        .args(["-c", "exec sleep 30"])
        .process_group(0);
    let mut survivor = survivor_command
        .spawn()
        .map_err(|error| error.to_string())?;

    // The owner dies: its own descriptor closes, but the survivor's keeps the
    // open file description, and with it the lock, alive.
    drop(lock);

    let second = FixtureLock::acquire_in(directory, Duration::from_millis(300));
    let held = second.is_err();
    drop(second);

    let _kill = survivor.kill();
    let _reap = survivor.wait();
    if !held {
        return Err(
            "a later run must not take the lock while the survivor still holds it".to_owned(),
        );
    }

    // Once the survivor is gone the lock is free again.
    FixtureLock::acquire_in(directory, Duration::from_secs(5)).map(|_lock| ())
}

/// A command that finishes well inside a short deadline completes.
///
/// The supervisor notices the status file within one second; the outer bound
/// must not mistake that lag for an overrun.
#[cfg(unix)]
#[test]
fn a_fast_command_under_a_short_deadline_completes() -> Result<(), String> {
    let outcome = run_script("exit 0", Duration::from_millis(200))?;

    let super::super::fixture_command::FixtureOutcome::Completed(output) = outcome else {
        return Err("a fast command must complete, not time out".to_owned());
    };
    if !output.is_success() {
        return Err(format!(
            "a fast command must succeed, got {}",
            output.status
        ));
    }
    Ok(())
}

/// The fallback path reports an overrun as a timeout, not an error.
///
/// Non-Linux hosts run the command directly under the runner's own deadline;
/// the outcome must still be `TimedOut`, which is what the Kani probe and the
/// negative-build assertions rely on.
#[cfg(all(unix, not(target_os = "linux")))]
#[test]
fn an_overrun_is_a_timeout_on_non_linux_unix_hosts() -> Result<(), String> {
    let temp = tempfile::tempdir().map_err(|error| error.to_string())?;
    let directory = camino::Utf8Path::from_path(temp.path())
        .ok_or_else(|| "the scratch path is not UTF-8".to_owned())?;
    let lock = FixtureLock::acquire_in(directory, Duration::from_secs(5))?;
    let mut command = Command::new("sh");
    command.args(["-c", "exec sleep 30"]);

    let outcome = run_locked(&lock, command, Duration::from_millis(300))?;

    if matches!(outcome, FixtureOutcome::TimedOut { .. }) {
        Ok(())
    } else {
        Err(format!(
            "an overrun on a non-Linux host must be a timeout, got {outcome:?}"
        ))
    }
}
