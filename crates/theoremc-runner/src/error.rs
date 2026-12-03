//! Command-runner failures.
//!
//! Every variant either proves that the child, if one was created, has been
//! reaped, or is [`CommandError::Cleanup`], which reports that terminating or
//! reaping it failed.

use std::{path::PathBuf, time::Duration};

use crate::{binding_kernel::BindingFault, protected::ProtectedInputName};

/// Why a run could not produce a [`CommandOutput`](crate::CommandOutput).
///
/// Every variant either proves that the child, if one was created, has been
/// reaped, or is [`CommandError::Cleanup`], which reports that terminating or
/// reaping it failed. See ADR-0015.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum CommandError {
    /// The program could not be started.
    #[error("could not start '{program}': {source}")]
    Spawn {
        /// The program that failed to start.
        program: PathBuf,
        /// The operating-system error.
        #[source]
        source: std::io::Error,
    },
    /// The child exceeded its deadline and was killed.
    #[error("the command exceeded its {deadline:?} deadline")]
    TimedOut {
        /// The deadline that expired.
        deadline: Duration,
    },
    /// The deadline cannot be represented relative to the current instant.
    #[error("the {deadline:?} deadline is too large for this platform")]
    DeadlineUnrepresentable {
        /// The rejected deadline.
        deadline: Duration,
    },
    /// Stdout crossed a `Fail` limit, so the run was killed.
    #[error("stdout exceeded its {limit_bytes}-byte limit")]
    StdoutLimitExceeded {
        /// The stdout limit that was crossed.
        limit_bytes: u64,
    },
    /// Stderr crossed a `Fail` limit, so the run was killed.
    #[error("stderr exceeded its {limit_bytes}-byte limit")]
    StderrLimitExceeded {
        /// The stderr limit that was crossed.
        limit_bytes: u64,
    },
    /// A pipe stayed open after the child exited, so retained output is
    /// incomplete.
    #[error("the child exited but its output pipes stayed open for {grace:?}")]
    StreamsHeldOpen {
        /// The pipe grace that elapsed.
        grace: Duration,
    },
    /// The operating system failed while waiting for the child.
    #[error("could not manage the child process: {source}")]
    Io {
        /// The operating-system error.
        #[source]
        source: std::io::Error,
    },
    /// The child could not be terminated or reaped, so it may still be running.
    #[error("could not terminate or reap the child process: {source}")]
    Cleanup {
        /// The operating-system error that prevented cleanup.
        #[source]
        source: std::io::Error,
    },
    /// The request's protected declarations and channel did not bind.
    #[error("{0}")]
    ProtectedInput(BindingFault),
    /// The request asks for a delivery mode no runner supports.
    #[error("protected input '{name}' requests an unsupported delivery mode")]
    UnsupportedDelivery {
        /// The declaration's public name.
        name: ProtectedInputName,
    },
    /// The production runner cannot yet deliver a protected input.
    #[error("the production runner cannot deliver protected input '{name}' yet")]
    ProtectedDeliveryUnavailable {
        /// The declaration's public name.
        name: ProtectedInputName,
    },
    /// The request's cancellation signal was already raised.
    #[error("the request was cancelled before it started")]
    CancelledBeforeStart,
}

impl CommandError {
    /// Return a stable outcome name for telemetry.
    ///
    /// # Examples
    ///
    /// ```
    /// use std::time::Duration;
    /// use theoremc_runner::CommandError;
    ///
    /// assert_eq!(
    ///     CommandError::TimedOut { deadline: Duration::from_secs(1) }.outcome(),
    ///     "timed_out"
    /// );
    /// ```
    #[must_use]
    pub const fn outcome(&self) -> &'static str {
        match self {
            Self::Spawn { .. } => "spawn",
            Self::TimedOut { .. } => "timed_out",
            Self::DeadlineUnrepresentable { .. } => "deadline_unrepresentable",
            Self::StdoutLimitExceeded { .. } => "stdout_limit",
            Self::StderrLimitExceeded { .. } => "stderr_limit",
            Self::StreamsHeldOpen { .. } => "streams_held_open",
            Self::Io { .. } => "io",
            Self::Cleanup { .. } => "cleanup",
            Self::ProtectedInput(_) => "protected_input",
            Self::UnsupportedDelivery { .. } => "unsupported_delivery",
            Self::ProtectedDeliveryUnavailable { .. } => "protected_delivery_unavailable",
            Self::CancelledBeforeStart => "cancelled_before_start",
        }
    }
}
