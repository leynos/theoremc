//! Tests for the entry point's lock seam.
//!
//! These drive `run_fixture_command_in`, the injectable form of the fixture
//! entry point, against a scratch directory rather than the shared target. That
//! keeps them independent of any concurrently running fixture suite, which may
//! hold the shared lock for minutes, while still exercising the production
//! acquire-then-run path.

use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use super::{FixtureCommandError, FixtureOutcome, run_fixture_command_in};
use crate::integration::fixture_lock::FixtureLock;

/// Runs `command` through the production entry point against a scratch lock.
///
/// The lock is injected by directory, as [`FixtureLock::acquire_in`] provides,
/// so the test never contends with a real fixture suite that holds the shared
/// lock for minutes.
fn run_in_scratch(
    command: Command,
    directory: &camino::Utf8Path,
    deadline: Duration,
) -> Result<FixtureOutcome, FixtureCommandError> {
    run_fixture_command_in(command, deadline, |wait| {
        FixtureLock::acquire_in(directory, wait)
    })
}

/// The entry point does not start its command while another holder has the
/// lock.
///
/// The command would create `started`, so its absence is direct evidence that
/// the process never ran; a check on the returned error alone could not tell a
/// refused start from a command that ran and failed.
#[test]
fn a_held_lock_stops_the_entry_point_from_starting_its_command() -> Result<(), String> {
    let temp = tempfile::tempdir().map_err(|error| error.to_string())?;
    let directory = camino::Utf8Path::from_path(temp.path())
        .ok_or_else(|| "the scratch path is not UTF-8".to_owned())?;
    let marker = directory.join("started");
    let _held = FixtureLock::acquire_in(directory, Duration::from_secs(5))?;
    let mut command = Command::new("sh");
    command.args(["-c", "touch \"$1\"", "sh", marker.as_str()]);

    let outcome = run_in_scratch(command, directory, Duration::from_millis(300));

    let FixtureCommandError::Lock(reason) =
        outcome.err().ok_or("a held lock must refuse the command")?
    else {
        return Err("a held lock must be reported as a lock error, not a command error".to_owned());
    };
    if !reason.contains("timed out") {
        return Err(format!("the refusal must report the wait, got: {reason}"));
    }
    if marker.exists() {
        return Err("the command must not start while the lock is held".to_owned());
    }
    Ok(())
}

/// Reports whether the scratch lock could be taken once, right now.
///
/// A probe that can acquire the lock has found the entry point between
/// commands; the guard is dropped immediately so the probe does not hold it.
fn lock_is_free(directory: &camino::Utf8Path) -> bool {
    let taken = FixtureLock::acquire_in(directory, Duration::from_millis(20));
    taken.is_ok()
}

/// Everything the lock probe needs, borrowed from the test that owns it.
struct Probe<'a> {
    /// Created by the command once it has started.
    running: &'a camino::Utf8Path,
    /// Created by the command once it has finished.
    finished: &'a camino::Utf8Path,
    /// The scratch directory holding the lock.
    directory: &'a camino::Utf8Path,
    /// Set once the entry point has returned.
    is_done: &'a AtomicBool,
}

impl Probe<'_> {
    /// Watches the lock, reporting whether it was ever free mid-run.
    ///
    /// False is the expected answer: a successful acquisition before the
    /// command has finished would mean a second fixture could have started
    /// beside it.
    fn run(&self) -> bool {
        while !self.running.exists() && !self.is_done.load(Ordering::Relaxed) {
            std::thread::sleep(Duration::from_millis(10));
        }
        while !self.is_done.load(Ordering::Relaxed) {
            if lock_is_free(self.directory) {
                return !self.finished.exists();
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        false
    }
}

/// A completed command held the lock for its whole run.
///
/// The command signals that it has started by creating `running`, and only then
/// does a probe thread try to take the same scratch lock. The entry point must
/// already hold it by that point, and must keep holding it until the command has
/// finished: a successful probe between the two markers would mean a second
/// fixture could have started its build beside this one. Waiting for the
/// start marker avoids racing the entry point's own acquisition.
#[test]
fn a_completed_command_held_the_lock_for_its_whole_run() -> Result<(), String> {
    let temp = tempfile::tempdir().map_err(|error| error.to_string())?;
    let directory = camino::Utf8Path::from_path(temp.path())
        .ok_or_else(|| "the scratch path is not UTF-8".to_owned())?;
    let running = directory.join("running");
    let finished = directory.join("finished");
    let is_done = AtomicBool::new(false);
    let mut command = Command::new("sh");
    command.args([
        "-c",
        "touch \"$1\"; sleep 1; touch \"$2\"",
        "sh",
        running.as_str(),
        finished.as_str(),
    ]);

    let probe_args = Probe {
        running: &running,
        finished: &finished,
        directory,
        is_done: &is_done,
    };
    let (ran, violated) = std::thread::scope(|scope| {
        let probe = scope.spawn(|| probe_args.run());
        let ran = run_in_scratch(command, directory, Duration::from_secs(30));
        is_done.store(true, Ordering::Relaxed);
        let violated = probe.join().unwrap_or(false);
        (ran, violated)
    });

    if violated {
        return Err("the entry point must hold the lock for the command's whole run".to_owned());
    }
    match ran {
        Ok(FixtureOutcome::Completed(output)) if output.is_success() => Ok(()),
        other => Err(format!(
            "a command inside its deadline must complete, got {other:?}"
        )),
    }
}
