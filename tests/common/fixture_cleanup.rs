//! Terminating a fixture build's process tree and reaping it within a bound.
//!
//! A fixture build starts in its own process group, so cleanup can reach Cargo
//! and the processes it spawned: the build script, which otherwise keeps
//! polling for its barrier, and any rustc. The direct child is then reaped
//! under a grace period, so a descendant that ignores a signal cannot hang the
//! suite. Failures are reported to the caller's diagnostic rather than
//! discarded, except in `Drop`, which cannot report.

use std::process::{Child, ExitStatus};
use std::time::{Duration, Instant};

/// Reaps a child that has already been signalled, bounded in time.
///
/// After a kill the child normally exits at once, but one that ignores both
/// signals could otherwise block cleanup forever. Poll instead of waiting
/// without a bound, and report a child that outlives the grace period rather
/// than hanging the test.
pub(super) fn reap_within(child: &mut Child) -> std::io::Result<ExitStatus> {
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        match child.try_wait()? {
            Some(status) => return Ok(status),
            None if Instant::now() < deadline => {
                std::thread::sleep(Duration::from_millis(20));
            }
            None => {
                return Err(std::io::Error::other(format!(
                    "still running after the signal grace period, pid {}",
                    child.id(),
                )));
            }
        }
    }
}

/// Appends a labelled list of notes to a report when the list is non-empty.
pub(super) fn append_notes(report: String, notes: &[String], label: &str) -> String {
    if notes.is_empty() {
        report
    } else {
        format!("{report}\n{label}: {}", notes.join("; "))
    }
}

/// Terminates every process in the build's process group, best effort.
///
/// A fixture build starts in its own group (see `spawn_redirected`), so this
/// reaches Cargo and everything it spawned: the build script, which otherwise
/// keeps polling for its barrier, and any rustc. It sends `SIGTERM` first so a
/// fixture build script can exit cleanly, then `SIGKILL` so a descendant that
/// ignores the first signal still stops before the caller reaps the child. A
/// group that is already gone, or a host without `pkill`, leaves nothing to
/// signal; the direct child's own kill and reap follow regardless.
#[cfg(unix)]
pub(super) fn terminate_process_group(pid: u32) -> Result<(), String> {
    let group = pid.to_string();
    let mut failure = None;
    for signal in ["-TERM", "-KILL"] {
        // `pkill` is bounded like the reap: a stalled `pkill` must not block
        // cleanup any longer than the child itself may. It is killed if it
        // outlives the grace period, and the timeout is reported.
        let mut command = std::process::Command::new("pkill");
        command
            .args([signal, "-g", &group])
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null());
        match run_within(&mut command, Duration::from_secs(5)) {
            // `pkill` exits 1 when it matched nothing, which for a group
            // already gone is success, not failure.
            Ok(status) if status.success() || status.code() == Some(1) => {}
            Ok(status) => failure = Some(format!("pkill {signal} exited with {status}")),
            Err(error) => failure = Some(format!("pkill {signal}: {error}")),
        }
    }
    failure.map_or(Ok(()), Err)
}

/// Runs `command`, killing it if it outlives `bound`.
///
/// A signalling helper that itself stalls would defeat the bound on cleanup, so
/// this reaps the helper under the same kind of deadline as the build child.
#[cfg(unix)]
fn run_within(command: &mut std::process::Command, bound: Duration) -> Result<ExitStatus, String> {
    let mut child = command
        .spawn()
        .map_err(|error| format!("could not start: {error}"))?;
    let deadline = Instant::now() + bound;
    loop {
        match child.try_wait() {
            Ok(Some(status)) => return Ok(status),
            Ok(None) if Instant::now() < deadline => {
                std::thread::sleep(Duration::from_millis(20));
            }
            Ok(None) => return Err(stop_after_timeout(&mut child, bound)),
            Err(error) => return Err(format!("could not wait: {error}")),
        }
    }
}

/// Kills a helper that outlived its bound and reaps it without blocking.
///
/// The kill and the reap are reported separately, because either can fail on
/// its own: a `kill` error means no signal is known to have been delivered even
/// if the child later exits, and a child that ignores the signal is not reaped.
/// The message therefore states what was observed rather than assuming the
/// kill succeeded.
#[cfg(unix)]
fn stop_after_timeout(child: &mut std::process::Child, bound: Duration) -> String {
    stop_after_timeout_within(child, bound, Duration::from_secs(5))
}

/// As [`stop_after_timeout`], with an injectable reap grace for testing.
#[cfg(unix)]
fn stop_after_timeout_within(
    child: &mut std::process::Child,
    bound: Duration,
    grace: Duration,
) -> String {
    let mut notes = vec![format!("still running after {bound:?}")];
    let signalled = child.kill().is_ok();
    if !signalled {
        notes.push("the signal was not delivered".to_owned());
    }
    let reap_deadline = Instant::now() + grace;
    loop {
        match child.try_wait() {
            Ok(Some(_)) if signalled => {
                notes.push("killed and reaped".to_owned());
                return notes.join("; ");
            }
            Ok(Some(_)) => {
                notes.push("reaped without a delivered signal".to_owned());
                return notes.join("; ");
            }
            Ok(None) if Instant::now() < reap_deadline => {
                std::thread::sleep(Duration::from_millis(20));
            }
            Ok(None) => {
                notes.push("not reaped within the grace period".to_owned());
                return notes.join("; ");
            }
            Err(error) => {
                notes.push(format!("could not reap it: {error}"));
                return notes.join("; ");
            }
        }
    }
}

/// Leaves descendants alone on non-Unix platforms.
///
/// `std` exposes no process-group API on Windows, so a fixture build there is
/// reaped directly and its descendants exit on their own. Keeping the no-op
/// here lets the shared helpers compile on every platform.
#[cfg(not(unix))]
pub(super) fn terminate_process_group(_pid: u32) -> Result<(), String> {
    Ok(())
}

#[cfg(all(test, unix))]
#[path = "fixture_cleanup_tests.rs"]
mod tests;
