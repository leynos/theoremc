//! Command specifications and stream limits.
//!
//! A specification is an argument vector plus per-stream bounds, environment
//! overrides, a working directory, and one deadline. Construction uses
//! [`CommandSpec::new`] and the `with_*` methods so later fields can be added
//! without breaking callers.

use std::{
    ffi::OsString,
    path::{Path, PathBuf},
    time::Duration,
};

use crate::protected::ProtectedInputDeclaration;

/// The largest number of bytes one stream may retain.
///
/// Bookend limits are clamped to this ceiling, so a provider cannot ask for a
/// buffer larger than the design's per-stream bound. Existing `Fail` and
/// `Truncate` limits are not reinterpreted; the ceiling governs the limits
/// this crate introduces and the specs a provider plans.
///
/// # Examples
///
/// ```
/// use theoremc_runner::MAX_RETAINED_BYTES;
///
/// assert_eq!(
///     MAX_RETAINED_BYTES,
///     16 * 1024 * 1024,
///     "the ceiling must be 16 MiB"
/// );
/// ```
pub const MAX_RETAINED_BYTES: usize = 16 * 1024 * 1024;

/// What a reader does when a stream exceeds its byte limit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum OverflowPolicy {
    /// Stop retaining, mark the stream truncated, and fail the run.
    Fail,
    /// Keep counting bytes but retain only the limit, then succeed.
    Truncate,
    /// Retain the first `head_bytes` and the most recent bytes, then succeed.
    Bookend {
        /// How many of the retained bytes are the stream's prefix.
        head_bytes: usize,
    },
}

/// A byte bound and the policy that applies when it is crossed.
///
/// # Examples
///
/// ```
/// use theoremc_runner::{OverflowPolicy, StreamLimit};
///
/// let limit = StreamLimit::truncate(1024);
/// assert_eq!(limit.bytes, 1024);
/// assert_eq!(limit.policy, OverflowPolicy::Truncate);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct StreamLimit {
    /// Maximum number of bytes to retain.
    pub bytes: usize,
    /// Policy applied when the bound is crossed.
    pub policy: OverflowPolicy,
}

impl StreamLimit {
    /// Retain at most `bytes` and fail the run on overflow.
    ///
    /// # Examples
    ///
    /// ```
    /// use theoremc_runner::StreamLimit;
    ///
    /// assert_eq!(StreamLimit::fail(16).policy, theoremc_runner::OverflowPolicy::Fail);
    /// ```
    #[must_use]
    pub const fn fail(bytes: usize) -> Self {
        Self {
            bytes,
            policy: OverflowPolicy::Fail,
        }
    }

    /// Retain the most recent `bytes` and keep counting after overflow.
    ///
    /// # Examples
    ///
    /// ```
    /// use theoremc_runner::StreamLimit;
    ///
    /// assert_eq!(StreamLimit::truncate(8).bytes, 8);
    /// ```
    #[must_use]
    pub const fn truncate(bytes: usize) -> Self {
        Self {
            bytes,
            policy: OverflowPolicy::Truncate,
        }
    }

    /// Retain the first `head_bytes` and the most recent `tail_bytes`.
    ///
    /// The pair is clamped to [`MAX_RETAINED_BYTES`]: the head keeps its
    /// requested share first, and the tail receives whatever room remains.
    ///
    /// # Examples
    ///
    /// ```
    /// use theoremc_runner::{OverflowPolicy, StreamLimit};
    ///
    /// let limit = StreamLimit::bookend(1024, 3072);
    /// assert_eq!(
    ///     limit.bytes,
    ///     4096,
    ///     "the clamped limit must retain head plus tail"
    /// );
    /// assert_eq!(
    ///     limit.policy,
    ///     OverflowPolicy::Bookend { head_bytes: 1024 },
    ///     "the head must keep its requested share"
    /// );
    /// ```
    #[must_use]
    pub const fn bookend(head_bytes: usize, tail_bytes: usize) -> Self {
        let head = if head_bytes > MAX_RETAINED_BYTES {
            MAX_RETAINED_BYTES
        } else {
            head_bytes
        };
        let tail_room = MAX_RETAINED_BYTES - head;
        let tail = if tail_bytes > tail_room {
            tail_room
        } else {
            tail_bytes
        };
        Self {
            bytes: head + tail,
            policy: OverflowPolicy::Bookend { head_bytes: head },
        }
    }

    /// The default limits for a backend run: 4 MiB of head and 12 MiB of tail.
    ///
    /// Kani prints its verdict last and its compile errors first, so a backend
    /// that retains both ends can explain a failure that a plain tail loses.
    ///
    /// # Examples
    ///
    /// ```
    /// use theoremc_runner::{OverflowPolicy, StreamLimit};
    ///
    /// let limit = StreamLimit::backend_default();
    /// assert_eq!(
    ///     limit.bytes,
    ///     16 * 1024 * 1024,
    ///     "the backend default must stay within the ceiling"
    /// );
    /// assert_eq!(
    ///     limit.policy,
    ///     OverflowPolicy::Bookend { head_bytes: 4 * 1024 * 1024 },
    ///     "the backend default must split 4 MiB head and 12 MiB tail"
    /// );
    /// ```
    #[must_use]
    pub const fn backend_default() -> Self {
        Self::bookend(4 * 1024 * 1024, 12 * 1024 * 1024)
    }

    /// Return the head and tail bounds this limit implies.
    pub(crate) const fn retention(&self) -> (usize, usize) {
        match self.policy {
            OverflowPolicy::Fail => (self.bytes, 0),
            OverflowPolicy::Truncate => (0, self.bytes),
            OverflowPolicy::Bookend { head_bytes } => {
                // The reported bound wins over a malformed policy pair, so the
                // retained bytes can never exceed `bytes`.
                let head = if head_bytes > self.bytes {
                    self.bytes
                } else {
                    head_bytes
                };
                (head, self.bytes - head)
            }
        }
    }
}

/// One command to run, expressed only as an argument vector.
///
/// Construction uses [`CommandSpec::new`] and the `with_*` methods so that
/// later fields can be added without breaking callers.
///
/// # Examples
///
/// ```
/// use std::time::Duration;
/// use theoremc_runner::CommandSpec;
///
/// let spec = CommandSpec::new("cargo", ["metadata", "--no-deps"], "/tmp")
///     .with_env([("RUSTUP_AUTO_INSTALL", "0")])
///     .with_deadline(Duration::from_secs(30));
/// assert_eq!(spec.argv.len(), 2);
/// assert_eq!(spec.env.len(), 1);
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct CommandSpec {
    /// Executable to run.
    pub program: PathBuf,
    /// Arguments passed verbatim, without a shell.
    pub argv: Vec<OsString>,
    /// Working directory of the child.
    pub current_dir: PathBuf,
    /// Environment variables set on the child only.
    pub env: Vec<(OsString, OsString)>,
    /// Bound and policy for stdout.
    pub stdout: StreamLimit,
    /// Bound and policy for stderr.
    pub stderr: StreamLimit,
    /// Total time the child may run.
    pub deadline: Duration,
    /// Protected inputs this command declares.
    pub protected_inputs: Vec<ProtectedInputDeclaration>,
}

impl CommandSpec {
    /// Start a specification with default limits and a 30-second deadline.
    ///
    /// # Examples
    ///
    /// ```
    /// use theoremc_runner::CommandSpec;
    ///
    /// let spec = CommandSpec::new("cargo", ["--version"], ".");
    /// assert_eq!(spec.argv.len(), 1);
    /// ```
    #[must_use]
    pub fn new<I, S>(program: impl Into<PathBuf>, argv: I, current_dir: impl Into<PathBuf>) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<OsString>,
    {
        Self {
            program: program.into(),
            argv: argv.into_iter().map(Into::into).collect(),
            current_dir: current_dir.into(),
            env: Vec::new(),
            stdout: StreamLimit::fail(16 * 1024 * 1024),
            stderr: StreamLimit::truncate(64 * 1024),
            deadline: Duration::from_secs(30),
            protected_inputs: Vec::new(),
        }
    }

    /// Declare one protected input for this command.
    ///
    /// # Examples
    ///
    /// ```
    /// use theoremc_runner::{
    ///     CommandSpec, DeliveryMode, ProtectedInputDeclaration, ProtectedInputName,
    ///     ProtectedInputRef,
    /// };
    ///
    /// let declaration = ProtectedInputDeclaration::new(
    ///     ProtectedInputName::new("token"),
    ///     ProtectedInputRef::new(1),
    ///     DeliveryMode::Stdin,
    /// );
    /// let spec = CommandSpec::new("true", Vec::<String>::new(), "/tmp")
    ///     .with_protected_input(declaration);
    /// assert_eq!(
    ///     spec.protected_inputs.len(),
    ///     1,
    ///     "the declaration must be appended"
    /// );
    /// ```
    #[must_use]
    pub fn with_protected_input(mut self, declaration: ProtectedInputDeclaration) -> Self {
        self.protected_inputs.push(declaration);
        self
    }

    /// Set the environment variables applied to the child only.
    ///
    /// # Examples
    ///
    /// ```
    /// use theoremc_runner::CommandSpec;
    ///
    /// let spec = CommandSpec::new("cargo", ["--version"], ".").with_env([("A", "1")]);
    /// assert_eq!(spec.env.len(), 1);
    /// ```
    #[must_use]
    pub fn with_env<I, K, V>(mut self, env: I) -> Self
    where
        I: IntoIterator<Item = (K, V)>,
        K: Into<OsString>,
        V: Into<OsString>,
    {
        self.env = env
            .into_iter()
            .map(|(key, value)| (key.into(), value.into()))
            .collect();
        self
    }

    /// Set the stdout bound and policy.
    ///
    /// # Examples
    ///
    /// ```
    /// use theoremc_runner::{CommandSpec, StreamLimit};
    ///
    /// let spec = CommandSpec::new("cargo", ["--version"], ".").with_stdout(StreamLimit::fail(4));
    /// assert_eq!(spec.stdout.bytes, 4);
    /// ```
    #[must_use]
    pub const fn with_stdout(mut self, limit: StreamLimit) -> Self {
        self.stdout = limit;
        self
    }

    /// Set the stderr bound and policy.
    ///
    /// # Examples
    ///
    /// ```
    /// use theoremc_runner::{CommandSpec, StreamLimit};
    ///
    /// let spec = CommandSpec::new("cargo", ["--version"], ".").with_stderr(StreamLimit::fail(4));
    /// assert_eq!(spec.stderr.bytes, 4);
    /// ```
    #[must_use]
    pub const fn with_stderr(mut self, limit: StreamLimit) -> Self {
        self.stderr = limit;
        self
    }

    /// Set the run's total deadline.
    ///
    /// # Examples
    ///
    /// ```
    /// use std::time::Duration;
    /// use theoremc_runner::CommandSpec;
    ///
    /// let spec = CommandSpec::new("cargo", ["--version"], ".").with_deadline(Duration::ZERO);
    /// assert!(spec.deadline.is_zero());
    /// ```
    #[must_use]
    pub const fn with_deadline(mut self, deadline: Duration) -> Self {
        self.deadline = deadline;
        self
    }
}

impl CommandSpec {
    /// Return the program's file name for telemetry, with no directory.
    pub(crate) fn program_name(&self) -> String {
        self.program.file_name().map_or_else(
            || String::from("unknown"),
            |name| name.to_string_lossy().into_owned(),
        )
    }

    /// Return the current directory, exposed for adapter tests.
    #[must_use]
    pub fn current_dir(&self) -> &Path {
        &self.current_dir
    }
}
