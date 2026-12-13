//! A fixture build that is running, with its output redirected to files.
//!
//! The streams go to files rather than pipes: a piped stream that nobody drains
//! can fill and block Cargo, and a build that blocks never reaches a test's
//! readiness barrier. Files also survive the wait, so a readiness failure can
//! still report what Cargo said, and a poll can inspect what Cargo has written
//! so far. The type keeps the child accessible so a concurrency test can prove
//! overlap with another build instead of hoping for it.

use std::process::{Child, Command};
use std::time::{Duration, Instant};

use camino::{Utf8Path, Utf8PathBuf};
use cap_std::{ambient_authority, fs_utf8::Dir};

use super::BuildLog;
use super::command_run;
use super::fixture_build::FixtureIdentity;
use super::io_context::path_error;

/// Cargo's notice that it is waiting for the shared build-directory lock.
///
/// The bare phrase `Blocking waiting for file lock` also covers the package
/// cache, and two builds can contend on that cache without sharing a build
/// directory. Matching the whole notice keeps the contention evidence specific
/// to the lock the fixtures are meant to share.
const BUILD_DIRECTORY_LOCK: &str = "Blocking waiting for file lock on build directory";

/// Returns whether `stderr` contains Cargo's build-directory lock notice.
fn contains_build_directory_lock(stderr: &str) -> bool {
    stderr.contains(BUILD_DIRECTORY_LOCK)
}

/// Turns an attempted stderr read into the lock observation.
///
/// A successful read answers the question either way; a failed read is itself
/// the answer's problem, so it propagates rather than collapsing into "not
/// waiting".
fn observe_build_lock(stderr: Result<Vec<u8>, String>) -> Result<bool, String> {
    let bytes = stderr?;
    Ok(contains_build_directory_lock(
        String::from_utf8_lossy(&bytes).as_ref(),
    ))
}

/// Suffix of the file a fixture build redirects its standard output to.
pub(super) const BUILD_STDOUT_FILE: &str = "build-stdout.log";

/// Suffix of the file a fixture build redirects its standard error to.
pub(super) const BUILD_STDERR_FILE: &str = "build-stderr.log";

/// A fixture build that has started but has not been waited for.
///
/// Keeping the child accessible lets a concurrency test prove that a sibling's
/// source root is removed while this build is still running, instead of hoping
/// that two threads happen to overlap.
///
/// The type deliberately holds process control, log storage and diagnostic
/// rendering together. A fixture build's whole contract is that its stdout and
/// stderr go to files in the shared target and its exit status, streams and
/// command are reported as one labelled shape; splitting them would scatter
/// that contract across units that must agree on the same paths and identity.
/// The log helpers (`create_log`, `read_log`, `open_log_parent`) and the
/// renderers (`finish`, `finish_status`, `kill_and_report`) are already
/// separate free functions and private methods, so each concern has one home
/// even though the handle spans them.
pub struct RunningBuild {
    /// The prepared command, retained so a failure can name it.
    pub(super) command: Command,
    /// The child process that is running it, until it is collected.
    pub(super) child: Option<Child>,
    /// The fixture the build belongs to.
    pub(super) identity: FixtureIdentity,
}

/// The result of one non-blocking poll of a fixture build.
enum BuildPoll {
    /// The child has exited with this status.
    Exited(std::process::ExitStatus),
    /// The child is still running.
    Waiting,
}

impl RunningBuild {
    /// Waits for the build to finish and returns its log.
    ///
    /// # Errors
    ///
    /// Returns the exit status with labelled streams when Cargo fails, and a
    /// diagnostic naming the unreadable log when its output cannot be read.
    pub fn wait(mut self) -> Result<BuildLog, String> {
        let mut child = self.take_child()?;
        let status = child.wait().map_err(|error| {
            format!(
                "waiting for {}: {error}; {} could not be built",
                command_run::describe(&self.command),
                self.identity.describe(),
            )
        })?;
        // The streams went to files, so `wait_with_output` would return nothing.
        // Collect them through the same path as `wait_within`, so a vanished log
        // keeps the completed status and the surviving stream either way.
        self.child = None;
        self.finish_status(status)
    }

    /// Waits for the build to finish, failing if it outlives `timeout`.
    ///
    /// `wait` blocks until the child exits, which nextest bounds but a direct
    /// run does not. A concurrency test uses this form so a stalled child fails
    /// the test with its own diagnostics and is reaped rather than left holding
    /// the shared build-directory lock.
    ///
    /// # Errors
    ///
    /// Returns the timeout with the fixture identity when the child outlives
    /// `timeout`, the labelled streams when Cargo fails, and the underlying
    /// error when its status or output cannot be read.
    pub fn wait_within(mut self, timeout: Duration) -> Result<BuildLog, String> {
        let deadline = Instant::now() + timeout;
        loop {
            match self.poll()? {
                BuildPoll::Exited(status) => return self.finish_status(status),
                BuildPoll::Waiting if Instant::now() < deadline => {
                    std::thread::sleep(Duration::from_millis(50));
                }
                BuildPoll::Waiting => return Err(self.kill_and_report_timeout(timeout)),
            }
        }
    }

    /// Polls the child once without blocking.
    fn poll(&mut self) -> Result<BuildPoll, String> {
        let Some(child) = self.child.as_mut() else {
            return Err(format!(
                "{} was already collected",
                self.identity.describe(),
            ));
        };
        child.try_wait().map_or_else(
            |error| {
                Err(format!(
                    "checking {}: {error}; {} could not be built",
                    command_run::describe(&self.command),
                    self.identity.describe(),
                ))
            },
            |status| Ok(status.map_or(BuildPoll::Waiting, BuildPoll::Exited)),
        )
    }

    /// Collects the output of a child that has already exited.
    ///
    /// A log that cannot be read must not hide the completed status, so the
    /// status and the surviving stream stay in the error alongside the reason
    /// the other stream is missing.
    fn finish_status(&mut self, status: std::process::ExitStatus) -> Result<BuildLog, String> {
        self.child = None;
        let mut unreadable = Vec::new();
        let output = std::process::Output {
            status,
            stdout: read_log_or_record(&self.stdout_path(), &mut unreadable),
            stderr: read_log_or_record(&self.stderr_path(), &mut unreadable),
        };
        if !unreadable.is_empty() {
            return Err(format!(
                "{} finished with status {}; {}\nstdout:\n{}\nstderr:\n{}\nunreadable logs: {}",
                command_run::describe(&self.command),
                output.status,
                self.identity.describe(),
                String::from_utf8_lossy(&output.stdout),
                String::from_utf8_lossy(&output.stderr),
                unreadable.join("; "),
            ));
        }
        self.finish(&output)
    }

    /// Kills the child and reports that it outlived its deadline.
    fn kill_and_report_timeout(&mut self, timeout: Duration) -> String {
        self.kill_and_report(&format!(
            "{} did not finish within {timeout:?}",
            self.identity.describe(),
        ))
    }

    /// Reports whether the child is waiting for the shared build-directory lock.
    ///
    /// The bare phrase `Blocking waiting for file lock` also covers the package
    /// cache, which two builds can contend on without sharing the build
    /// directory. Only the full build-directory notice is evidence of the lock
    /// this fixture deliberately shares.
    ///
    /// # Errors
    ///
    /// Returns the log read's error rather than reporting an unreadable log as
    /// "not waiting": a vanished or unreadable stream is a failed observation,
    /// not evidence that contention did not occur.
    pub fn is_waiting_for_build_lock(&self) -> Result<bool, String> {
        observe_build_lock(read_log(&self.stderr_path()))
    }

    /// Kills the build, reaps it and reports its output as a failure.
    ///
    /// A concurrency test calls this when the build never reached its barrier:
    /// the exit status and streams explain why, where a bare timeout would not.
    /// The kill and reap are the reason this is a consuming method, not a query.
    ///
    /// # Errors
    ///
    /// Always returns an error; it carries the status and labelled streams when
    /// they can be read, and otherwise the reason they could not be.
    #[must_use]
    pub fn abort(mut self, reason: &str) -> String {
        self.kill_and_report(reason)
    }

    /// Kills and reaps the child, then reports why it had to be stopped.
    ///
    /// The kill is in the name because this is not a pure message builder: it
    /// mutates process state. The in-place form lets a bounded wait report a
    /// timeout without consuming the value inside its polling loop. A kill that
    /// fails is not reported separately because the child is about to be
    /// reaped anyway; if the child does not exit, the `wait` below surfaces
    /// that as "also could not reap the child".
    #[must_use]
    fn kill_and_report(&mut self, reason: &str) -> String {
        let Some(mut child) = self.child.take() else {
            return format!(
                "{reason}; {} was already collected",
                self.identity.describe()
            );
        };
        // Killing Cargo alone leaves its build script and rustc alive; the
        // process group started for this build lets one signal reach all of
        // them. Then reap the direct child as usual.
        terminate_process_group(child.id());
        drop(child.kill());
        match child.wait() {
            Ok(status) => {
                // A log that vanished is itself diagnostic, so name it instead
                // of presenting the stream as empty; whichever log survives is
                // still reported.
                let mut unreadable = Vec::new();
                let output = std::process::Output {
                    status,
                    stdout: read_log_or_record(&self.stdout_path(), &mut unreadable),
                    stderr: read_log_or_record(&self.stderr_path(), &mut unreadable),
                };
                let report = format!(
                    "{reason}\n{}",
                    command_run::completed_failure(&self.command, &output),
                );
                if unreadable.is_empty() {
                    report
                } else {
                    format!("{report}\nunreadable logs: {}", unreadable.join("; "))
                }
            }
            Err(error) => format!("{reason}; also could not reap the child: {error}"),
        }
    }

    /// Takes the child, or explains that it was already collected.
    fn take_child(&mut self) -> Result<Child, String> {
        self.child
            .take()
            .ok_or_else(|| format!("{} was already collected", self.identity.describe()))
    }

    /// Turns a successful or failed run into a log or a labelled error.
    fn finish(&self, output: &std::process::Output) -> Result<BuildLog, String> {
        let log = format!(
            "{}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr),
        );
        if output.status.success() {
            Ok(BuildLog(log))
        } else {
            Err(format!(
                "{}\n{}",
                command_run::completed_failure(&self.command, output),
                self.identity.describe(),
            ))
        }
    }

    /// Returns the file this build redirects its standard output to.
    ///
    /// The logs live in the shared target rather than the fixture root: the
    /// target always exists, so redirecting output cannot mask the spawn failure
    /// a test is trying to observe, and the root may be removed by the time a
    /// failed build is reported.
    fn stdout_path(&self) -> Utf8PathBuf {
        self.identity.target_dir.join(format!(
            "{}-{BUILD_STDOUT_FILE}",
            self.identity.package_name
        ))
    }

    /// Returns the file this build redirects its standard error to.
    fn stderr_path(&self) -> Utf8PathBuf {
        self.identity.target_dir.join(format!(
            "{}-{BUILD_STDERR_FILE}",
            self.identity.package_name
        ))
    }
}

impl Drop for RunningBuild {
    /// Stops and reaps a build the test never waited for.
    ///
    /// A test that returns early must not leave a child holding the shared
    /// build-directory lock, because every later fixture in the run would wait
    /// on it. Cleanup is best effort: the child may already have exited.
    fn drop(&mut self) {
        if let Some(mut child) = self.child.take() {
            terminate_process_group(child.id());
            drop(child.kill());
            drop(child.wait());
        }
    }
}

/// Terminates every process in the build's process group.
///
/// A fixture build starts in its own group (see `spawn_redirected`), so this
/// reaches Cargo and everything it spawned: the build script, which otherwise
/// keeps polling for its barrier, and any rustc. Best effort, because the group
/// may already be gone; the caller reaps the direct child next.
fn terminate_process_group(pid: u32) {
    let group = pid.to_string();
    drop(
        std::process::Command::new("pkill")
            .args(["-TERM", "-g", &group])
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status(),
    );
}

/// Reads one build log, recording the failure instead of hiding it.
pub(super) fn read_log_or_record(path: &Utf8Path, unreadable: &mut Vec<String>) -> Vec<u8> {
    read_log(path).unwrap_or_else(|error| {
        unreadable.push(error);
        Vec::new()
    })
}

/// Opens the directory holding `path` and returns it with the file name.
///
/// Log operations differ only in whether they create or read that file, so the
/// path splitting and directory opening live here once.
///
/// # Errors
///
/// Returns the path and the underlying error when the parent cannot be opened,
/// or the path when it has no parent or no file name.
fn open_log_parent(path: &Utf8Path) -> Result<(Dir, String), String> {
    let parent = path
        .parent()
        .ok_or_else(|| format!("the build log {path} has no parent directory"))?;
    let name = path
        .file_name()
        .ok_or_else(|| format!("the build log {path} has no file name"))?;
    let dir = Dir::open_ambient_dir(parent, ambient_authority())
        .map_err(|error| path_error("opening the build log directory", parent, &error))?;
    Ok((dir, name.to_owned()))
}

/// Reads a build log written by the redirected child streams.
///
/// # Errors
///
/// Returns the operation, the path and the underlying error when the log cannot
/// be read, so a normal completion never reports an empty log as if the build
/// had produced no output.
pub(super) fn read_log(path: &Utf8Path) -> Result<Vec<u8>, String> {
    let (dir, name) = open_log_parent(path)?;
    dir.read(name)
        .map_err(|error| path_error("reading the build log", path, &error))
}

/// Creates the file a build stream is redirected to, or reports the failure.
///
/// # Errors
///
/// Returns the operation, the path and the underlying error when the file
/// cannot be created. The caller converts the handle for `Stdio`, so this
/// module never names `std::fs` directly.
pub(super) fn create_log(path: &Utf8Path) -> Result<cap_std::fs_utf8::File, String> {
    let (dir, name) = open_log_parent(path)?;
    dir.create(name)
        .map_err(|error| path_error("creating the build log", path, &error))
}

#[cfg(test)]
#[path = "fixture_running_build_tests.rs"]
mod tests;
