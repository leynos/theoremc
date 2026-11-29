//! The production command runner.
//!
//! `SystemCommandRunner` is the only production `Command::new` site in the
//! workspace. Each run drains both pipes on their own thread, waits in short
//! slices against one deadline, and kills and reaps the child on overflow or
//! timeout. The reader joins are bounded by a shared pipe grace, because a
//! grandchild can hold a pipe open after the direct child exits.

use std::{
    io::{self, Read},
    process::{Child, Command, ExitStatus, Stdio},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, RecvTimeoutError},
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

use wait_timeout::ChildExt;

use crate::{
    CapturedStream, CommandError, CommandOutput, CommandRunner, CommandSpec, OverflowPolicy,
    ProcessExit, StreamLimit,
};

/// Poll interval while waiting for the child.
const WAIT_SLICE: Duration = Duration::from_millis(25);
/// Shared grace for both readers after the child exits.
const PIPE_GRACE: Duration = Duration::from_secs(2);
/// Read buffer size for each pipe.
const READ_BUFFER_BYTES: usize = 8 * 1024;

/// The production implementation of [`CommandRunner`].
///
/// # Examples
///
/// ```no_run
/// use theoremc_runner::{CommandRunner, CommandSpec, SystemCommandRunner};
///
/// let spec = CommandSpec::new("true", Vec::<String>::new(), ".");
/// let output = SystemCommandRunner.run(&spec).expect("`true` must run");
/// assert_eq!(output.exit_code(), Some(0));
/// ```
#[derive(Debug, Clone, Copy, Default)]
pub struct SystemCommandRunner;

impl CommandRunner for SystemCommandRunner {
    fn run(&self, spec: &CommandSpec) -> Result<CommandOutput, CommandError> {
        let started = Instant::now();
        let outcome = run_command(spec, started);
        let elapsed = started.elapsed();
        emit_process_span(spec, &outcome, elapsed);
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
    let deadline = started + spec.deadline;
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
        return Err(CommandError::StdoutLimitExceeded {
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

/// Kill the child and reap it after an internal failure.
fn abort(child: &mut Child, source: io::Error) -> CommandError {
    terminate(child);
    match child.wait() {
        Ok(_) => CommandError::Io { source },
        Err(wait_error) => CommandError::Io { source: wait_error },
    }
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
            Err(source) => return Err(CommandError::Io { source }),
        }
    }
}

/// Kill the child if it is still running, then wait for it.
fn reap(child: &mut Child) -> Result<ExitStatus, CommandError> {
    terminate(child);
    child.wait().map_err(|source| CommandError::Io { source })
}

/// Signal the child.
///
/// A child that has already exited needs no signal; the caller's `wait` still
/// reaps it and the run reports its deadline or overflow outcome.
fn terminate(child: &mut Child) {
    if let Err(error) = child.kill() {
        tracing::debug!(%error, "the child could not be signalled; it will be reaped");
    }
}

/// One stream reader that signals completion over a channel.
struct Reader {
    /// Receives one completion signal.
    receiver: Receiver<()>,
    /// Owns the reader thread.
    handle: JoinHandle<CapturedStream>,
}

impl Reader {
    /// Start one reader thread for a pipe.
    fn spawn<R>(pipe: R, limit: StreamLimit, overflow: Arc<AtomicBool>) -> io::Result<Self>
    where
        R: Read + Send + 'static,
    {
        let (sender, receiver) = mpsc::channel();
        let handle = thread::Builder::new()
            .name(String::from("theoremc-stream"))
            .spawn(move || {
                let stream = read_stream(pipe, limit, &overflow);
                // A detached runner stops receiving, which is not an error.
                sender.send(()).ok();
                stream
            })?;
        Ok(Self { receiver, handle })
    }
}

/// Wait for one reader within the shared grace, or detach it.
fn collect(
    reader: Reader,
    grace_deadline: Instant,
) -> Result<Option<CapturedStream>, CommandError> {
    let remaining = grace_deadline.saturating_duration_since(Instant::now());
    match reader.receiver.recv_timeout(remaining) {
        Ok(()) | Err(RecvTimeoutError::Disconnected) => {
            reader
                .handle
                .join()
                .map(Some)
                .map_err(|_| CommandError::Io {
                    source: io::Error::other("a stream reader panicked"),
                })
        }
        Err(RecvTimeoutError::Timeout) => {
            // The thread may still be blocked on a pipe a grandchild holds.
            // Dropping the handle detaches it; the run reports incomplete
            // streams rather than waiting without a bound.
            drop(reader.handle);
            Ok(None)
        }
    }
}

/// Read one pipe into a bounded [`CapturedStream`].
fn read_stream(mut pipe: impl Read, limit: StreamLimit, overflow: &AtomicBool) -> CapturedStream {
    let limit_bytes = u64::try_from(limit.bytes).unwrap_or(u64::MAX);
    let mut bytes = Vec::new();
    let mut bytes_seen: u64 = 0;
    let mut buffer = [0u8; READ_BUFFER_BYTES];
    loop {
        match pipe.read(&mut buffer) {
            Ok(0) => break,
            Ok(count) => {
                bytes_seen = bytes_seen.saturating_add(u64::try_from(count).unwrap_or(u64::MAX));
                if limit.policy == OverflowPolicy::Fail && bytes_seen > limit_bytes {
                    overflow.store(true, Ordering::SeqCst);
                    break;
                }
                let room = limit.bytes.saturating_sub(bytes.len());
                if let Some(chunk) = buffer.get(..room.min(count)) {
                    bytes.extend_from_slice(chunk);
                }
            }
            Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
            Err(_) => break,
        }
    }
    CapturedStream::new(bytes, bytes_seen, limit_bytes)
}

/// Emit the `process.run` span with bounded, non-sensitive fields.
fn emit_process_span(
    spec: &CommandSpec,
    outcome: &Result<(ProcessExit, CapturedStream, CapturedStream), CommandError>,
    elapsed: Duration,
) {
    let program = spec.program_name();
    let (exit_code, stdout_bytes, stderr_truncated, outcome_name) = match outcome {
        Ok((exit, stdout, stderr)) => (
            describe_exit(*exit),
            stdout.bytes_seen,
            stderr.truncated,
            outcome_name(*exit),
        ),
        Err(error) => (-1, 0, false, error.outcome()),
    };
    let elapsed_ms = u64::try_from(elapsed.as_millis()).unwrap_or(u64::MAX);
    let span = tracing::info_span!(
        "process.run",
        program = %program,
        exit_code,
        elapsed_ms,
        stdout_bytes,
        stderr_truncated,
        outcome = outcome_name,
    );
    let _entered = span.enter();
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
