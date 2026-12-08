//! The workspace's single bounded command-execution boundary.
//!
//! Every child process in theoremc is created through a [`CommandRunner`] with
//! an argument vector: no shell, no string interpolation. The production
//! adapter, [`SystemCommandRunner`], gives each run one deadline, bounded
//! stdout and stderr retention, and reaping: every child is reaped, or killed
//! and then reaped, and a refusal to signal or reap is reported as
//! [`CommandError::Cleanup`]. ADR-0015 records the guarantee and its
//! qualification. Tests supply a fake
//! runner that records the [`CommandSpec`] and returns scripted outcomes.
//!
//! `OrthoConfig`, Clap, and `cargo_metadata` must never appear here: backend
//! providers that live in library crates depend on this crate, not on the CLI
//! package.
//!
//! # Examples
//!
//! ```
//! use std::time::Duration;
//! use theoremc_runner::{CommandSpec, StreamLimit};
//!
//! let spec = CommandSpec::new("cargo", ["metadata"], "/tmp")
//!     .with_stdout(StreamLimit::fail(16 * 1024 * 1024))
//!     .with_stderr(StreamLimit::truncate(64 * 1024))
//!     .with_deadline(Duration::from_secs(30));
//!
//! assert_eq!(spec.argv.len(), 1);
//! assert_eq!(spec.deadline, Duration::from_secs(30));
//! ```

pub mod backend;
#[cfg(feature = "test-support")]
pub mod test_support;

mod binding_kernel;
mod cancel;
mod capture;
mod error;
mod output;
mod protected;
mod request;
mod spec;
mod stream;
mod system;

pub use binding_kernel::BindingFault;
pub use cancel::CancellationSignal;
pub use error::CommandError;
pub use output::{CapturedStream, CommandOutput, ProcessExit};
pub use protected::{
    ChannelError, DeliveryMode, ProtectedInputChannel, ProtectedInputDeclaration,
    ProtectedInputName, ProtectedInputRef, ProtectedValue,
};
pub use request::{CommandRequest, ValidatedRequest};
pub use spec::{CommandSpec, MAX_RETAINED_BYTES, OverflowPolicy, StreamLimit};
pub use system::SystemCommandRunner;

/// The abstraction every child process goes through.
///
/// Implementations are synchronous. A provider that needs cancellation adds it
/// in a later slice that updates every caller in the same change.
///
/// # Examples
///
/// ```
/// use theoremc_runner::{
///     CommandError, CommandOutput, CommandRequest, CommandRunner, CommandSpec,
/// };
///
/// struct Never;
/// impl CommandRunner for Never {
///     fn run(&self, request: &CommandRequest<'_>) -> Result<CommandOutput, CommandError> {
///         Err(CommandError::TimedOut {
///             deadline: request.spec().deadline,
///         })
///     }
/// }
///
/// let spec = CommandSpec::new("cargo", ["--version"], ".");
/// assert!(Never.run(&CommandRequest::new(&spec)).is_err());
/// ```
pub trait CommandRunner {
    /// Run one command and return its exit description and captured streams.
    ///
    /// The request is validated before any process is created.
    ///
    /// # Errors
    ///
    /// Returns [`CommandError`] for an invalid request, a spawn failure, a
    /// deadline, a stdout limit, a pipe held open past the grace, or an
    /// operating-system error.
    fn run(&self, request: &CommandRequest<'_>) -> Result<CommandOutput, CommandError>;
}

#[cfg(test)]
mod telemetry_test_support;

#[cfg(test)]
#[path = "span_tests.rs"]
mod span_tests;
