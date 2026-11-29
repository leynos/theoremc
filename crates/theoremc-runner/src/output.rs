//! Captured streams and process outcomes.
//!
//! Every completed run reports how the child terminated, both captured
//! streams with their retention facts, and the wall-clock time it took.

use std::{process::ExitStatus, time::Duration};

/// One captured stream with its retention facts.
///
/// # Examples
///
/// ```
/// use theoremc_runner::CapturedStream;
///
/// let stream = CapturedStream::new(b"ok".to_vec(), 2, 1024);
/// assert_eq!(stream.bytes_seen, 2);
/// assert_eq!(stream.bytes, b"ok");
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct CapturedStream {
    /// The retained bytes: the prefix under `Fail`, the tail under
    /// `Truncate`.
    pub bytes: Vec<u8>,
    /// How many bytes the stream produced.
    pub bytes_seen: u64,
    /// How many bytes were retained.
    pub bytes_retained: u64,
    /// The configured bound.
    pub limit_bytes: u64,
    /// Whether bytes were dropped.
    pub truncated: bool,
}

impl CapturedStream {
    /// Build a captured stream, deriving retention facts from the bytes.
    ///
    /// # Examples
    ///
    /// ```
    /// use theoremc_runner::CapturedStream;
    ///
    /// let stream = CapturedStream::new(b"ok".to_vec(), 2, 1024);
    /// assert_eq!(stream.bytes_retained, 2);
    /// assert!(!stream.truncated);
    /// ```
    #[must_use]
    pub fn new(bytes: Vec<u8>, bytes_seen: u64, limit_bytes: u64) -> Self {
        let bytes_retained = u64::try_from(bytes.len()).unwrap_or(u64::MAX);
        Self {
            truncated: bytes_seen > bytes_retained,
            bytes,
            bytes_seen,
            bytes_retained,
            limit_bytes,
        }
    }
}

/// How the child terminated.
///
/// # Examples
///
/// ```
/// use theoremc_runner::ProcessExit;
///
/// assert!(matches!(ProcessExit::Code(0), ProcessExit::Code(0)));
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum ProcessExit {
    /// The child exited with this status code.
    Code(i32),
    /// The child was killed by this signal.
    Signal(i32),
}

impl ProcessExit {
    /// Translate a wait status into the platform-neutral exit description.
    ///
    /// # Examples
    ///
    /// ```
    /// use theoremc_runner::ProcessExit;
    ///
    /// let status = std::process::Command::new("true")
    ///     .status()
    ///     .expect("`true` must run");
    /// assert_eq!(ProcessExit::from_status(status), ProcessExit::Code(0));
    /// ```
    #[must_use]
    pub fn from_status(status: ExitStatus) -> Self {
        if let Some(code) = status.code() {
            return Self::Code(code);
        }
        #[cfg(unix)]
        {
            use std::os::unix::process::ExitStatusExt;
            if let Some(signal) = status.signal() {
                return Self::Signal(signal);
            }
        }
        Self::Code(-1)
    }
}

/// One completed run's exit description and captured streams.
///
/// # Examples
///
/// ```
/// use std::time::Duration;
/// use theoremc_runner::{CapturedStream, CommandOutput, ProcessExit};
///
/// let empty = || CapturedStream::new(Vec::new(), 0, 16);
/// let output = CommandOutput::new(
///     ProcessExit::Code(0),
///     empty(),
///     empty(),
///     Duration::from_millis(1),
/// );
/// assert_eq!(output.exit, ProcessExit::Code(0));
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct CommandOutput {
    /// How the child terminated.
    pub exit: ProcessExit,
    /// Captured stdout.
    pub stdout: CapturedStream,
    /// Captured stderr.
    pub stderr: CapturedStream,
    /// Wall-clock time the run took.
    pub elapsed: Duration,
}

impl CommandOutput {
    /// Build a completed run description.
    ///
    /// # Examples
    ///
    /// ```
    /// use std::time::Duration;
    /// use theoremc_runner::{CapturedStream, CommandOutput, ProcessExit};
    ///
    /// let empty = || CapturedStream::new(Vec::new(), 0, 16);
    /// let output = CommandOutput::new(
    ///     ProcessExit::Signal(9),
    ///     empty(),
    ///     empty(),
    ///     Duration::ZERO,
    /// );
    /// assert_eq!(output.exit_code(), None);
    /// ```
    #[must_use]
    pub const fn new(
        exit: ProcessExit,
        stdout: CapturedStream,
        stderr: CapturedStream,
        elapsed: Duration,
    ) -> Self {
        Self {
            exit,
            stdout,
            stderr,
            elapsed,
        }
    }

    /// Return the exit code when the child exited normally.
    ///
    /// # Examples
    ///
    /// ```
    /// # use std::time::Duration;
    /// # use theoremc_runner::{CapturedStream, CommandOutput, ProcessExit};
    /// # fn stream() -> CapturedStream { CapturedStream::new(Vec::new(), 0, 16) }
    /// let output = CommandOutput::new(
    ///     ProcessExit::Code(3),
    ///     stream(),
    ///     stream(),
    ///     Duration::ZERO,
    /// );
    /// assert_eq!(output.exit_code(), Some(3));
    /// ```
    #[must_use]
    pub const fn exit_code(&self) -> Option<i32> {
        match self.exit {
            ProcessExit::Code(code) => Some(code),
            ProcessExit::Signal(_) => None,
        }
    }
}

#[cfg(test)]
#[path = "output_property_tests.rs"]
mod property_tests;
