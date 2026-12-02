//! The production command runner.
//!
//! `SystemCommandRunner` is the only production `Command::new` site in the
//! workspace. Each run drains both pipes on their own thread, waits in short
//! slices against one deadline, and kills and reaps the child on overflow or
//! timeout. The reader joins are bounded by a shared pipe grace, because a
//! grandchild can hold a pipe open after the direct child exits.

use std::{
    io,
    process::{Child, Command, ExitStatus, Stdio},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

use wait_timeout::ChildExt;

use crate::stream::{Reader, collect};
use crate::{
    CapturedStream, CommandError, CommandOutput, CommandRequest, CommandRunner, CommandSpec,
    OverflowPolicy, ProcessExit, StreamLimit,
};

/// Poll interval while waiting for the child.
const WAIT_SLICE: Duration = Duration::from_millis(25);
/// Shared grace for both readers after the child exits.
const PIPE_GRACE: Duration = Duration::from_secs(2);
/// Grace for a signalled child to exit before cleanup reports failure.
const CLEANUP_GRACE: Duration = Duration::from_millis(500);

/// The production implementation of [`CommandRunner`].
///
/// # Examples
///
/// ```no_run
/// use theoremc_runner::{CommandRequest, CommandRunner, CommandSpec, SystemCommandRunner};
///
/// let spec = CommandSpec::new("true", Vec::<String>::new(), ".");
/// let output = SystemCommandRunner
///     .run(&CommandRequest::new(&spec))
///     .expect("`true` must run");
/// assert_eq!(output.exit_code(), Some(0));
/// ```
#[derive(Debug, Clone, Copy, Default)]
pub struct SystemCommandRunner;

impl CommandRunner for SystemCommandRunner {
    fn run(&self, request: &CommandRequest<'_>) -> Result<CommandOutput, CommandError> {
        let validated = request.validate()?;
        if let Some(declaration) = validated.spec().protected_inputs.first() {
            return Err(CommandError::ProtectedDeliveryUnavailable {
                name: declaration.name.clone(),
            });
        }
        Self::run_spec(validated.spec())
    }
}

impl SystemCommandRunner {
    /// Run one already-validated specification.
    fn run_spec(spec: &CommandSpec) -> Result<CommandOutput, CommandError> {
        let span = tracing::info_span!(
            "process.run",
            program = %spec.program_name(),
            exit_code = tracing::field::Empty,
            elapsed_ms = tracing::field::Empty,
            stdout_bytes = tracing::field::Empty,
            stderr_truncated = tracing::field::Empty,
            outcome = tracing::field::Empty,
        );
        let _entered = span.enter();
        let started = Instant::now();
        let outcome = run_command(spec, started);
        let elapsed = started.elapsed();
        record_process_span(&span, &outcome, elapsed);
        outcome.map(|(exit, stdout, stderr)| CommandOutput {
            exit,
            stdout,
            stderr,
            elapsed,
        })
    }
}

/// Run one command and return its exit description and streams.
fn run_command(
    spec: &CommandSpec,
    started: Instant,
) -> Result<(ProcessExit, CapturedStream, CapturedStream), CommandError> {
    let deadline =
        started
            .checked_add(spec.deadline)
            .ok_or(CommandError::DeadlineUnrepresentable {
                deadline: spec.deadline,
            })?;
    let overflow = Arc::new(AtomicBool::new(false));
    let mut child = spawn(spec)?;
    let Some(stdout) = child.stdout.take() else {
        return Err(abort(
            &mut child,
            io::Error::other("the child has no stdout pipe"),
        ));
    };
    let Some(stderr) = child.stderr.take() else {
        return Err(abort(
            &mut child,
            io::Error::other("the child has no stderr pipe"),
        ));
    };
    let stdout_reader = match Reader::spawn(stdout, spec.stdout, Arc::clone(&overflow)) {
        Ok(reader) => reader,
        Err(source) => return Err(abort(&mut child, source)),
    };
    let stderr_reader = match Reader::spawn(stderr, spec.stderr, Arc::clone(&overflow)) {
        Ok(reader) => reader,
        Err(source) => return Err(abort(&mut child, source)),
    };
    let (status, timed_out) = wait_for_exit(&mut child, deadline, &overflow)?;
    let grace_deadline = Instant::now() + PIPE_GRACE;
    let (stdout_captured, stderr_captured) = (
        collect(stdout_reader, grace_deadline)?,
        collect(stderr_reader, grace_deadline)?,
    );
    finish(
        spec,
        FinishedRun {
            status,
            timed_out,
            stdout: stdout_captured,
            stderr: stderr_captured,
        },
    )
}

/// The child's exit and the readers' results, before the outcome is decided.
struct FinishedRun {
    /// The child's wait status.
    status: ExitStatus,
    /// Whether the deadline expired before the child exited.
    timed_out: bool,
    /// Captured stdout, or `None` when its reader was detached.
    stdout: Option<CapturedStream>,
    /// Captured stderr, or `None` when its reader was detached.
    stderr: Option<CapturedStream>,
}

/// Decide the outcome once the child has exited and the readers are bounded.
fn finish(
    spec: &CommandSpec,
    run: FinishedRun,
) -> Result<(ProcessExit, CapturedStream, CapturedStream), CommandError> {
    if let Some(stream) = run
        .stdout
        .as_ref()
        .filter(|stream| is_over_limit(stream, spec.stdout))
    {
        return Err(CommandError::StdoutLimitExceeded {
            limit_bytes: stream.limit_bytes,
        });
    }
    if let Some(stream) = run
        .stderr
        .as_ref()
        .filter(|stream| is_over_limit(stream, spec.stderr))
    {
        return Err(CommandError::StderrLimitExceeded {
            limit_bytes: stream.limit_bytes,
        });
    }
    if run.timed_out {
        return Err(CommandError::TimedOut {
            deadline: spec.deadline,
        });
    }
    let (Some(captured_stdout), Some(captured_stderr)) = (run.stdout, run.stderr) else {
        return Err(CommandError::StreamsHeldOpen { grace: PIPE_GRACE });
    };
    Ok((
        ProcessExit::from_status(run.status),
        captured_stdout,
        captured_stderr,
    ))
}

/// Return whether a `Fail`-limited stream crossed its bound.
fn is_over_limit(stream: &CapturedStream, limit: StreamLimit) -> bool {
    limit.policy == OverflowPolicy::Fail && stream.bytes_seen > stream.limit_bytes
}

/// Spawn the child with null stdin and captured output streams.
fn spawn(spec: &CommandSpec) -> Result<Child, CommandError> {
    let mut command = Command::new(&spec.program);
    command
        .args(&spec.argv)
        .current_dir(&spec.current_dir)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .envs(
            spec.env
                .iter()
                .map(|(key, value)| (key.as_os_str(), value.as_os_str())),
        );
    command.spawn().map_err(|source| CommandError::Spawn {
        program: spec.program.clone(),
        source,
    })
}

/// Terminate and reap the child after an internal failure.
///
/// Cleanup is always attempted. A cleanup failure is reported in place of the
/// original failure, with both logged, so a child that may still be running is
/// never hidden.
fn abort(child: &mut Child, source: io::Error) -> CommandError {
    match reap(child) {
        Ok(_) => CommandError::Io { source },
        Err(cleanup) => report_cleanup_failure(&source, cleanup),
    }
}

/// Report a cleanup failure in place of the process-management error.
///
/// Cleanup failing means the child may still be running, which is more
/// consequential than the original failure, so the caller receives the
/// cleanup error rather than a message that hides it.
fn report_cleanup_failure(original: &io::Error, cleanup: CommandError) -> CommandError {
    tracing::error!(
        error = %cleanup,
        original = %original,
        "the child could not be terminated or reaped"
    );
    cleanup
}

/// Wait for the child, killing it on overflow or deadline.
///
/// Returns the wait status and whether the deadline expired.
fn wait_for_exit(
    child: &mut Child,
    deadline: Instant,
    overflow: &AtomicBool,
) -> Result<(ExitStatus, bool), CommandError> {
    loop {
        if overflow.load(Ordering::SeqCst) {
            return Ok((reap(child)?, false));
        }
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            return Ok((reap(child)?, true));
        }
        match child.wait_timeout(remaining.min(WAIT_SLICE)) {
            Ok(Some(status)) => return Ok((status, false)),
            Ok(None) => {}
            Err(source) => return Err(abort(child, source)),
        }
    }
}

/// Kill the child if it is still running, then reap it.
///
/// A failed kill is not followed by a blocking wait: `try_wait` observes an
/// already-exited child without risking a wait that outlives the deadline.
fn reap(child: &mut Child) -> Result<ExitStatus, CommandError> {
    match terminate(child) {
        Ok(()) => wait_after_signal(child),
        Err(kill_error) => observe_after_failed_signal(child, &kill_error),
    }
}

/// Observe an unsignalled child without waiting for it.
///
/// A child that already exited is still reaped. A child that is still running
/// cannot be reaped without a successful signal, so the signal failure is
/// reported as a cleanup failure.
fn observe_after_failed_signal(
    child: &mut Child,
    kill_error: &io::Error,
) -> Result<ExitStatus, CommandError> {
    match child.try_wait() {
        Ok(Some(status)) => Ok(status),
        Ok(None) => Err(CommandError::Cleanup {
            source: io::Error::new(kill_error.kind(), kill_error.to_string()),
        }),
        Err(wait_error) => Err(CommandError::Cleanup { source: wait_error }),
    }
}

/// Wait a bounded time for a signalled child to exit.
fn wait_after_signal(child: &mut Child) -> Result<ExitStatus, CommandError> {
    match child.wait_timeout(CLEANUP_GRACE) {
        Ok(Some(status)) => Ok(status),
        Ok(None) => Err(CommandError::Cleanup {
            source: io::Error::other("the signalled child did not exit within the cleanup grace"),
        }),
        Err(source) => Err(CommandError::Cleanup { source }),
    }
}

/// Signal the child, treating an already-exited child as success.
fn terminate(child: &mut Child) -> io::Result<()> {
    match child.kill() {
        Ok(()) => Ok(()),
        Err(error)
            if error.kind() == io::ErrorKind::InvalidInput
                || error.kind() == io::ErrorKind::NotFound =>
        {
            Ok(())
        }
        Err(error) => Err(error),
    }
}

/// Record the completed run's fields on the `process.run` span.
fn record_process_span(
    span: &tracing::Span,
    outcome: &Result<(ProcessExit, CapturedStream, CapturedStream), CommandError>,
    elapsed: Duration,
) {
    let (exit_code, stdout_bytes, stderr_truncated, outcome_name) = match outcome {
        Ok((exit, stdout, stderr)) => (
            describe_exit(*exit),
            stdout.bytes_seen,
            stderr.truncated,
            outcome_name(*exit),
        ),
        Err(error) => (-1, 0, false, error.outcome()),
    };
    span.record("exit_code", exit_code);
    span.record(
        "elapsed_ms",
        u64::try_from(elapsed.as_millis()).unwrap_or(u64::MAX),
    );
    span.record("stdout_bytes", stdout_bytes);
    span.record("stderr_truncated", stderr_truncated);
    span.record("outcome", outcome_name);
}

/// Describe an exit as a signed code for telemetry.
fn describe_exit(exit: ProcessExit) -> i64 {
    match exit {
        ProcessExit::Code(code) => i64::from(code),
        ProcessExit::Signal(signal) => -i64::from(signal),
    }
}

/// Return the telemetry outcome name for a normal exit.
const fn outcome_name(exit: ProcessExit) -> &'static str {
    match exit {
        ProcessExit::Code(0) => "ok",
        ProcessExit::Code(_) => "exit",
        ProcessExit::Signal(_) => "signal",
    }
}
#[cfg(test)]
#[path = "system_tests.rs"]
mod tests;
