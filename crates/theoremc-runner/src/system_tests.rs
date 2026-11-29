//! Process-boundary tests against real `/bin/sh` children.
//!
//! Pipe and kill semantics belong to the platform, so these cases use real
//! processes. They are Unix-only: the Windows job object has different
//! behaviour, and this slice supports the Linux and macOS development hosts.

#![cfg(unix)]

use std::{
    path::Path,
    time::{Duration, Instant},
};

use pretty_assertions::assert_eq;

use crate::{
    CommandError, CommandRunner, CommandSpec, ProcessExit, StreamLimit, SystemCommandRunner,
};

/// The largest acceptable wall-clock time for a bounded run.
const BOUND: Duration = Duration::from_secs(5);

/// Build a shell command with the supplied deadline.
fn shell(script: &str, deadline: Duration) -> CommandSpec {
    CommandSpec::new("/bin/sh", ["-c", script], "/tmp").with_deadline(deadline)
}

#[test]
fn a_normal_exit_returns_captured_output_and_elapsed() {
    let output = SystemCommandRunner
        .run(&shell("printf hello", Duration::from_secs(5)))
        .expect("printf must succeed");

    assert_eq!(output.exit, ProcessExit::Code(0));
    assert_eq!(output.stdout.bytes, b"hello");
    assert_eq!(output.stdout.bytes_seen, 5);
    assert!(!output.stdout.truncated);
    assert!(output.elapsed > Duration::ZERO);
}

#[test]
fn stdout_over_a_fail_limit_is_reported_and_the_child_is_reaped() {
    let directory = tempfile::tempdir().expect("a temporary directory must be created");
    let pid_file = directory.path().join("pid");
    let script = format!("echo $$ > {}; printf 0123456789abcdef", pid_file.display());
    let spec = shell(&script, Duration::from_secs(5)).with_stdout(StreamLimit::fail(4));

    let error = SystemCommandRunner
        .run(&spec)
        .expect_err("stdout must exceed the limit");

    assert!(
        matches!(error, CommandError::StdoutLimitExceeded { limit_bytes: 4 }),
        "unexpected error: {error:?}"
    );
    let capability =
        cap_std::fs::Dir::open_ambient_dir(directory.path(), cap_std::ambient_authority())
            .expect("the temporary directory must open");
    let pid = capability
        .read_to_string("pid")
        .expect("the child must record its process ID")
        .trim()
        .to_owned();
    assert!(
        !Path::new("/proc").join(&pid).exists(),
        "a reaped child must have no /proc entry (pid {pid})"
    );
}

#[test]
fn stderr_over_a_truncate_limit_is_counted_and_bounded() {
    let spec = shell("yes x | head -c 1048576 >&2", Duration::from_secs(10))
        .with_stderr(StreamLimit::truncate(1024));

    let output = SystemCommandRunner
        .run(&spec)
        .expect("a truncated stream still succeeds");

    assert!(output.stderr.truncated, "stderr must report truncation");
    assert_eq!(output.stderr.bytes_seen, 1_048_576);
    assert_eq!(output.stderr.bytes_retained, 1024);
    assert_eq!(output.stderr.bytes.len(), 1024);
    assert_eq!(output.stderr.limit_bytes, 1024);
}

#[test]
fn a_deadline_kills_and_reaps_the_child() {
    let started = Instant::now();
    let spec = shell("sleep 30", Duration::from_millis(200));

    let error = SystemCommandRunner
        .run(&spec)
        .expect_err("the deadline must expire");

    assert!(
        matches!(error, CommandError::TimedOut { .. }),
        "unexpected error: {error:?}"
    );
    assert!(
        started.elapsed() < BOUND,
        "the run must return within its bound: {:?}",
        started.elapsed()
    );
}

#[test]
fn a_missing_program_is_a_spawn_error() {
    let spec = CommandSpec::new("/nonexistent/theoremc-test-binary", ["--help"], "/tmp");

    let error = SystemCommandRunner
        .run(&spec)
        .expect_err("the program does not exist");

    assert!(
        matches!(error, CommandError::Spawn { .. }),
        "unexpected error: {error:?}"
    );
}

#[test]
fn a_non_zero_exit_is_returned_as_data() {
    let output = SystemCommandRunner
        .run(&shell("exit 3", Duration::from_secs(5)))
        .expect("a non-zero exit is not a runner failure");

    assert_eq!(output.exit, ProcessExit::Code(3));
    assert_eq!(output.exit_code(), Some(3));
}

#[test]
fn closed_pipes_with_a_running_child_still_hit_the_deadline() {
    let started = Instant::now();
    let spec = shell("exec >&- 2>&-; sleep 30", Duration::from_millis(200));

    let error = SystemCommandRunner
        .run(&spec)
        .expect_err("the deadline must expire");

    assert!(
        matches!(error, CommandError::TimedOut { .. }),
        "unexpected error: {error:?}"
    );
    assert!(
        started.elapsed() < BOUND,
        "closed pipes must not defeat the deadline: {:?}",
        started.elapsed()
    );
}

#[test]
fn a_grandchild_holding_the_pipes_is_reported_as_held_open() {
    let started = Instant::now();
    let spec = shell("sleep 30 & echo ok", Duration::from_secs(10));

    let error = SystemCommandRunner
        .run(&spec)
        .expect_err("the grandchild holds the pipes");

    assert!(
        matches!(error, CommandError::StreamsHeldOpen { .. }),
        "unexpected error: {error:?}"
    );
    assert!(
        started.elapsed() < BOUND,
        "the pipe grace must bound the run: {:?}",
        started.elapsed()
    );
}

#[test]
fn a_child_killed_by_signal_reports_the_signal() {
    let output = SystemCommandRunner
        .run(&shell("kill -9 $$", Duration::from_secs(5)))
        .expect("a signalled child still produces a wait status");

    assert_eq!(output.exit, ProcessExit::Signal(9));
    assert_eq!(output.exit_code(), None);
}
