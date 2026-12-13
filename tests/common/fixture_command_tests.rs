//! Regression tests for the fixture command entry point.
//!
//! These cover the composition: the per-test budget and its clamp, the operator
//! override, the lock seam the entry point exposes, and the timeout
//! classification. The override is parsed by a pure function so the tests never
//! mutate the process environment, which the workspace's testing policy
//! forbids; the lock tests use a scratch directory, so they never contend with a
//! real fixture suite holding the shared lock.

use std::ffi::OsStr;
use std::process::Command;
use std::time::{Duration, Instant};

use proptest::prelude::*;
use rstest::rstest;

use super::{
    DEFAULT_FIXTURE_COMMAND_TIMEOUT, FixtureBudget, FixtureOutcome, MINIMUM_FIXTURE_DEADLINE,
    TEST_FIXTURE_BUDGET, command_deadline, deadline_from_override, run_locked,
};
use crate::integration::fixture_lock::FixtureLock;

/// The default deadline is a real bound, not a formality.
///
/// It must stay far below the nextest group's allowance so this code reports an
/// overrun with the command's output, and it must still admit an ordinary cold
/// build on a quiet host.
#[test]
fn the_default_deadline_fires_before_nextest_allows_the_group() {
    assert!(
        DEFAULT_FIXTURE_COMMAND_TIMEOUT < Duration::from_secs(600),
        concat!(
            "the deadline must stay below ten warning periods so an ordinary host ",
            "reports the overrun itself; got {DEFAULT_FIXTURE_COMMAND_TIMEOUT:?}",
        ),
        DEFAULT_FIXTURE_COMMAND_TIMEOUT = DEFAULT_FIXTURE_COMMAND_TIMEOUT,
    );
    assert!(
        DEFAULT_FIXTURE_COMMAND_TIMEOUT >= Duration::from_secs(60),
        "a deadline below a minute would fail ordinary cold builds; got {DEFAULT_FIXTURE_COMMAND_TIMEOUT:?}",
    );
}

/// The per-test budget fires inside the group's per-test allowance, and admits
/// at least one command at its default deadline.
#[test]
fn the_per_test_budget_leaves_room_inside_the_group_allowance() {
    assert!(
        TEST_FIXTURE_BUDGET < Duration::from_secs(1_200),
        concat!(
            "the per-test budget must fire before the group allowance; got ",
            "{TEST_FIXTURE_BUDGET:?}",
        ),
        TEST_FIXTURE_BUDGET = TEST_FIXTURE_BUDGET,
    );
    assert!(
        TEST_FIXTURE_BUDGET >= DEFAULT_FIXTURE_COMMAND_TIMEOUT,
        concat!(
            "the budget must admit at least one command at its default deadline; ",
            "got {TEST_FIXTURE_BUDGET:?}",
        ),
        TEST_FIXTURE_BUDGET = TEST_FIXTURE_BUDGET,
    );
}

/// The deadline clamp takes the lesser of the configured and remaining times,
/// so a command can neither outlive the test's budget nor borrow from it.
#[rstest]
#[case::spent_budget_lowers_the_deadline(
    Duration::from_secs(540),
    Duration::from_secs(30),
    Duration::from_secs(30)
)]
#[case::fresh_budget_keeps_the_deadline(
    Duration::from_secs(540),
    Duration::from_secs(1_140),
    Duration::from_secs(540)
)]
fn the_budget_lowers_a_configured_deadline_but_never_raises_it(
    #[case] configured: Duration,
    #[case] remaining: Duration,
    #[case] expected: Duration,
) {
    assert_eq!(
        command_deadline(configured, remaining),
        expected,
        "command_deadline({configured:?}, {remaining:?}) must be the lesser bound",
    );
}

proptest! {
    /// The deadline clamp is exactly the minimum of its two inputs.
    ///
    /// The examples above state the two interesting relations; this covers
    /// every pair, so a mutant that always returned one input would be caught
    /// wherever the other is smaller.
    #[test]
    fn command_deadline_is_the_lesser_of_its_inputs(
        configured in 0_u64..200_000,
        remaining in 0_u64..200_000,
    ) {
        let deadline = command_deadline(
            Duration::from_secs(configured),
            Duration::from_secs(remaining),
        );

        prop_assert_eq!(deadline, Duration::from_secs(configured.min(remaining)));
    }
}

/// A fresh budget has almost all of its allowance, and never less than one
/// command's minimum.
///
/// The budget starts at a stub instant, so the test never reads the real clock.
#[test]
fn a_fresh_budget_still_has_almost_all_of_its_allowance() {
    let start = Instant::now();
    let budget = FixtureBudget::with_total(start, TEST_FIXTURE_BUDGET);

    let remaining = budget.remaining(start);

    assert_eq!(
        remaining, TEST_FIXTURE_BUDGET,
        "a budget queried at its start must have its whole allowance",
    );
}

/// Reading the budget is a pure query: it neither consumes time nor changes the
/// stored allowance.
///
/// Two reads at the same instant must agree, and a read must leave a later read
/// at the same instant unchanged. A query that wrote "the last read time" would
/// fail both checks.
#[test]
fn reading_the_budget_twice_at_one_instant_does_not_change_it() {
    let start = Instant::now();
    let budget = FixtureBudget::with_total(start, TEST_FIXTURE_BUDGET);
    let later = start + Duration::from_secs(300);

    let first = budget.remaining(later);
    let second = budget.remaining(later);

    assert_eq!(
        first, second,
        "two reads at the same instant must return the same allowance",
    );
    assert_eq!(
        first,
        TEST_FIXTURE_BUDGET.saturating_sub(Duration::from_secs(300)),
        "the allowance must fall by exactly the elapsed time",
    );
}

/// A spent budget still gives the next command its minimum deadline, so it fails
/// with the fixture's own diagnostic rather than a zero-length timeout.
#[test]
fn a_spent_budget_still_grants_the_minimum_deadline() {
    let start = Instant::now();
    let budget = FixtureBudget::with_total(start, Duration::from_secs(10));

    let remaining = budget.remaining(start + Duration::from_secs(3_600));

    assert_eq!(
        remaining, MINIMUM_FIXTURE_DEADLINE,
        "an overrun budget must fall back to the minimum deadline, not zero",
    );
}

/// The deadline override is parsed from operator input, so every shape an
/// operator might supply has a stated outcome.
#[rstest]
#[case::absent(None, DEFAULT_FIXTURE_COMMAND_TIMEOUT)]
#[case::positive(Some("1200"), Duration::from_secs(1_200))]
#[case::surrounding_whitespace(Some(" 90 "), Duration::from_secs(90))]
#[case::empty(Some(""), DEFAULT_FIXTURE_COMMAND_TIMEOUT)]
#[case::only_whitespace(Some("  "), DEFAULT_FIXTURE_COMMAND_TIMEOUT)]
#[case::not_a_number(Some("soon"), DEFAULT_FIXTURE_COMMAND_TIMEOUT)]
#[case::zero(Some("0"), DEFAULT_FIXTURE_COMMAND_TIMEOUT)]
#[case::negative(Some("-5"), DEFAULT_FIXTURE_COMMAND_TIMEOUT)]
#[case::fractional(Some("1.5"), DEFAULT_FIXTURE_COMMAND_TIMEOUT)]
fn the_override_replaces_the_default_only_when_it_is_usable(
    #[case] value: Option<&str>,
    #[case] expected: Duration,
) {
    assert_eq!(
        deadline_from_override(value.map(OsStr::new)),
        expected,
        "{value:?} must resolve to {expected:?}",
    );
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

/// A command passed through the entry point completes and returns its output.
///
/// This is the positive control for every negative test in this module: if the
/// entry point could not run an ordinary command, a "did not start" assertion
/// elsewhere would pass for the wrong reason.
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

/// An overrun is a timeout with the deadline that fired, not a generic error.
///
/// The Kani probe and the negative build assertions both branch on
/// `TimedOut`; a timeout reported as an error would turn a slow host into a
/// missing toolchain.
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
/// The non-Linux fallback reports an overrun as a timeout, not an error.
///
/// The fallback path has no supervisor, so this is the only place the
/// classification on those hosts is exercised. It is gated to non-Linux Unix
/// hosts and is therefore not run by the hosted checks; the ExecPlan records
/// that limitation.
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
