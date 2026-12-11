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
    CommandError, CommandOutput, CommandRequest, CommandRunner, CommandSpec, OverflowPolicy,
    ProcessExit, StreamLimit, SystemCommandRunner,
};

/// The largest acceptable wall-clock time for a bounded run.
const BOUND: Duration = Duration::from_secs(5);

/// Run a specification through the production runner.
fn run(spec: &CommandSpec) -> Result<CommandOutput, CommandError> {
    SystemCommandRunner.run(&CommandRequest::new(spec))
}

/// Build a shell command with the supplied deadline.
fn shell(script: &str, deadline: Duration) -> CommandSpec {
    CommandSpec::new("/bin/sh", ["-c", script], "/tmp").with_deadline(deadline)
}

/// Run a spec that must fail, asserting the error kind and the wall-clock bound.
fn expect_bounded_failure(
    spec: &CommandSpec,
    expected: impl Fn(&CommandError) -> bool,
    label: &str,
) -> CommandError {
    let started = Instant::now();
    let error = run(spec).expect_err(label);
    assert!(expected(&error), "{label}: unexpected error {error:?}");
    assert!(
        started.elapsed() < BOUND,
        "{label}: the run must return within its bound, took {:?}",
        started.elapsed()
    );
    error
}

#[test]
fn a_normal_exit_returns_captured_output_and_elapsed() {
    let output = run(&shell("printf hello", Duration::from_secs(5))).expect("printf must succeed");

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

    let error = run(&spec).expect_err("stdout must exceed the limit");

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
fn stderr_over_a_truncate_limit_keeps_the_final_bytes() {
    let spec = shell(
        "yes x | head -c 1048576 >&2; printf 'TAIL-MARKER' >&2",
        Duration::from_secs(10),
    )
    .with_stderr(StreamLimit::truncate(1024));

    let output = run(&spec).expect("a truncated stream still succeeds");

    assert!(output.stderr.truncated, "stderr must report truncation");
    assert_eq!(output.stderr.bytes_seen, 1_048_587);
    assert_eq!(output.stderr.bytes_retained, 1024);
    assert_eq!(output.stderr.bytes.len(), 1024);
    assert_eq!(output.stderr.limit_bytes, 1024);
    assert!(
        output.stderr.bytes.ends_with(b"TAIL-MARKER"),
        "a truncated stream must retain the end of the stream"
    );
}

#[test]
fn a_deadline_kills_and_reaps_the_child() {
    expect_bounded_failure(
        &shell("sleep 30", Duration::from_millis(200)),
        |error| matches!(error, CommandError::TimedOut { .. }),
        "the deadline must expire",
    );
}

#[test]
fn a_missing_program_is_a_spawn_error() {
    let spec = CommandSpec::new("/nonexistent/theoremc-test-binary", ["--help"], "/tmp");

    let error = run(&spec).expect_err("the program does not exist");

    assert!(
        matches!(error, CommandError::Spawn { .. }),
        "unexpected error: {error:?}"
    );
}

#[test]
fn a_non_zero_exit_is_returned_as_data() {
    let output = run(&shell("exit 3", Duration::from_secs(5)))
        .expect("a non-zero exit is not a runner failure");

    assert_eq!(output.exit, ProcessExit::Code(3));
    assert_eq!(output.exit_code(), Some(3));
}

#[test]
fn closed_pipes_with_a_running_child_still_hit_the_deadline() {
    expect_bounded_failure(
        &shell("exec >&- 2>&-; sleep 30", Duration::from_millis(200)),
        |error| matches!(error, CommandError::TimedOut { .. }),
        "closed pipes must not defeat the deadline",
    );
}

#[test]
fn a_grandchild_holding_the_pipes_is_reported_as_held_open() {
    expect_bounded_failure(
        &shell("sleep 30 & echo ok", Duration::from_secs(10)),
        |error| matches!(error, CommandError::StreamsHeldOpen { .. }),
        "the grandchild holds the pipes",
    );
}

#[test]
fn a_child_killed_by_signal_reports_the_signal() {
    let output = run(&shell("kill -9 $$", Duration::from_secs(5)))
        .expect("a signalled child still produces a wait status");

    assert_eq!(output.exit, ProcessExit::Signal(9));
    assert_eq!(output.exit_code(), None);
}

#[test]
fn reaping_an_already_reaped_child_returns_its_status() {
    let mut child = std::process::Command::new("/bin/sh")
        .args(["-c", "exit 7"])
        .spawn()
        .expect("the probe child must start");
    let status = child.wait().expect("the probe child must exit");
    assert_eq!(status.code(), Some(7), "the probe must exit with its code");

    let reaped = super::reap(&mut child).expect("an exited child must be observed");

    assert_eq!(reaped.code(), Some(7));
}

#[test]
fn a_cleanup_failure_is_reported_instead_of_the_original_error() {
    let original = std::io::Error::other("wait failed");
    let cleanup = CommandError::Cleanup {
        source: std::io::Error::other("kill failed"),
    };

    let reported = super::report_cleanup_failure(&original, cleanup);

    let CommandError::Cleanup { source } = reported else {
        panic!("cleanup failures are reported as Cleanup");
    };
    assert!(
        source.to_string().contains("kill failed"),
        "the caller must see the cleanup failure, got {source}"
    );
}

#[test]
fn a_killed_child_with_a_grandchild_keeps_the_combined_bound() {
    let started = Instant::now();
    let deadline = Duration::from_millis(200);
    let spec = shell("sleep 30 & sleep 30", deadline);

    let error = run(&spec).expect_err("the deadline expires while the grandchild holds the pipes");

    assert!(
        matches!(error, CommandError::TimedOut { .. }),
        "unexpected error: {error:?}"
    );
    let bound = deadline + super::PIPE_GRACE + Duration::from_secs(1);
    assert!(
        started.elapsed() < bound,
        "cleanup and pipe grace must share the bound, took {:?}",
        started.elapsed()
    );
}

#[test]
fn a_failed_signal_on_a_running_child_is_a_cleanup_failure() {
    let mut child = std::process::Command::new("/bin/sh")
        .args(["-c", "sleep 5"])
        .spawn()
        .expect("the probe child must start");
    let refused = std::io::Error::other("signal refused");

    let error = super::observe_after_failed_signal(&mut child, &refused)
        .expect_err("a running child cannot be reaped without a signal");

    assert!(
        matches!(error, CommandError::Cleanup { .. }),
        "the failure must be classified as cleanup: {error:?}"
    );
    child.kill().expect("the probe child must be killed");
    child.wait().expect("the probe child must be reaped");
}

#[test]
fn stderr_over_a_fail_limit_is_reported_as_a_stderr_limit() {
    let spec =
        shell("printf 0123456789 >&2", Duration::from_secs(5)).with_stderr(StreamLimit::fail(4));

    let error = run(&spec).expect_err("stderr must exceed the limit");

    assert!(
        matches!(error, CommandError::StderrLimitExceeded { limit_bytes: 4 }),
        "unexpected error: {error:?}"
    );
}

#[test]
fn an_unrepresentable_deadline_is_rejected_before_spawning() {
    let spec = CommandSpec::new("/nonexistent/theoremc-never-started", ["--help"], "/tmp")
        .with_deadline(Duration::MAX);

    let error = run(&spec).expect_err("the deadline cannot be represented");

    assert!(
        matches!(
            error,
            CommandError::DeadlineUnrepresentable { deadline } if deadline == Duration::MAX
        ),
        "the deadline must be rejected before the child starts: {error:?}"
    );
}

#[test]
fn a_malformed_bookend_pair_cannot_exceed_its_reported_bound() {
    // The fields are public inside the crate, so a caller can bypass
    // `bookend`'s clamping. The reader must still retain no more than the
    // reported bound.
    let spec = shell("yes out | head -c 100", Duration::from_secs(10)).with_stdout(StreamLimit {
        bytes: 2,
        policy: OverflowPolicy::Bookend {
            head_bytes: 20_000_000,
        },
    });

    let output = run(&spec).expect("the malformed-bound script must succeed");

    assert_eq!(
        output.stdout.bytes_seen, 100,
        "every produced byte must still be counted"
    );
    assert_eq!(
        output.stdout.bytes_retained, 2,
        "a malformed pair must not exceed the reported bound"
    );
    assert_eq!(
        output.stdout.bytes, b"ou",
        "the clamped head keeps the first reported bytes"
    );
    assert!(output.stdout.truncated, "the stream exceeds its bound");
}
