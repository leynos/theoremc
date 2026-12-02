//! A command runner that replays scripted outcomes and records its calls.
//!
//! The scripted runner applies the same [`CommandRequest::validate`] as the
//! production runner, so a request rejected by one is rejected by the other.
//! It records each validated command's specification and the public names of
//! its bound protected inputs, never their values.

use std::{
    collections::VecDeque,
    fmt, io,
    sync::{
        Mutex, MutexGuard,
        atomic::{AtomicUsize, Ordering},
    },
};

use crate::{
    CommandError, CommandOutput, CommandRequest, CommandRunner, CommandSpec, ProtectedInputName,
};

/// One command the scripted runner accepted.
///
/// # Examples
///
/// ```
/// # use theoremc_runner::test_support::RecordedCommand;
/// # use theoremc_runner::CommandSpec;
/// let recorded = RecordedCommand::new(CommandSpec::new("fake", ["--version"], "/tmp"), Vec::new());
/// assert_eq!(recorded.spec.program.to_string_lossy(), "fake");
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct RecordedCommand {
    /// The validated specification.
    pub spec: CommandSpec,
    /// The public names of the bound protected inputs.
    pub protected_inputs: Vec<ProtectedInputName>,
}

impl RecordedCommand {
    /// Build a recorded command.
    #[must_use]
    pub const fn new(spec: CommandSpec, protected_inputs: Vec<ProtectedInputName>) -> Self {
        Self {
            spec,
            protected_inputs,
        }
    }
}

/// Why a scripted run did not match its expectations.
///
/// # Examples
///
/// ```
/// use theoremc_runner::test_support::ScriptedCommandRunner;
///
/// let runner = ScriptedCommandRunner::new();
/// assert!(runner.verify().is_ok(), "an empty script matches an empty run");
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScriptError {
    /// The mismatches, one sentence each.
    details: Vec<String>,
}

impl ScriptError {
    /// Build an error from its details.
    #[must_use]
    pub const fn new(details: Vec<String>) -> Self {
        Self { details }
    }

    /// Return the mismatches.
    #[must_use]
    pub fn details(&self) -> &[String] {
        &self.details
    }
}

impl fmt::Display for ScriptError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.details.join("; "))
    }
}

impl std::error::Error for ScriptError {}

/// A runner that returns scripted outcomes in order.
///
/// # Examples
///
/// ```
/// use std::time::Duration;
/// use theoremc_runner::{CapturedStream, CommandOutput, CommandRequest, CommandRunner, CommandSpec, ProcessExit};
/// use theoremc_runner::test_support::ScriptedCommandRunner;
///
/// let empty = || CapturedStream::new(Vec::new(), 0, 16);
/// let runner = ScriptedCommandRunner::new();
/// runner.expect(CommandOutput::new(ProcessExit::Code(0), empty(), empty(), Duration::ZERO));
/// let spec = CommandSpec::new("fake", ["--version"], "/tmp");
/// let output = runner.run(&CommandRequest::new(&spec)).expect("the script must answer");
/// assert_eq!(output.exit_code(), Some(0));
/// assert_eq!(runner.recorded().len(), 1);
/// runner.verify().expect("the script must be exhausted");
/// ```
#[derive(Debug, Default)]
pub struct ScriptedCommandRunner {
    /// The scripted outcomes, in call order.
    expectations: Mutex<VecDeque<Result<CommandOutput, CommandError>>>,
    /// Every accepted command.
    recorded: Mutex<Vec<RecordedCommand>>,
    /// How many runs had no scripted outcome.
    unmatched: AtomicUsize,
}

impl ScriptedCommandRunner {
    /// Start a runner with no expectations.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Expect one successful output.
    pub fn expect(&self, output: CommandOutput) {
        self.push(Ok(output));
    }

    /// Expect one error.
    pub fn expect_error(&self, error: CommandError) {
        self.push(Err(error));
    }

    /// Return every command the runner accepted.
    #[must_use]
    pub fn recorded(&self) -> Vec<RecordedCommand> {
        Self::lock(&self.recorded).clone()
    }

    /// Return whether a command had no scripted outcome.
    #[must_use]
    pub fn unmatched_runs(&self) -> usize {
        self.unmatched.load(Ordering::SeqCst)
    }

    /// Check that the script matched the calls exactly.
    ///
    /// # Errors
    ///
    /// Returns [`ScriptError`] listing every unmatched run and every leftover
    /// expectation.
    pub fn verify(&self) -> Result<(), ScriptError> {
        let mut details = Vec::new();
        let unmatched = self.unmatched_runs();
        if unmatched > 0 {
            details.push(format!("{unmatched} run(s) had no scripted outcome"));
        }
        let remaining = Self::lock(&self.expectations).len();
        if remaining > 0 {
            details.push(format!("{remaining} expectation(s) were not consumed"));
        }
        if details.is_empty() {
            Ok(())
        } else {
            Err(ScriptError::new(details))
        }
    }

    /// Append one scripted outcome.
    fn push(&self, outcome: Result<CommandOutput, CommandError>) {
        Self::lock(&self.expectations).push_back(outcome);
    }

    /// Lock a mutex, recovering a poisoned guard for test support.
    fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
        mutex
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}

impl CommandRunner for ScriptedCommandRunner {
    fn run(&self, request: &CommandRequest<'_>) -> Result<CommandOutput, CommandError> {
        let validated = request.validate()?;
        let names = validated
            .spec()
            .protected_inputs
            .iter()
            .map(|declaration| declaration.name.clone())
            .collect();
        Self::lock(&self.recorded).push(RecordedCommand::new(validated.spec().clone(), names));
        Self::lock(&self.expectations)
            .pop_front()
            .unwrap_or_else(|| {
                self.unmatched.fetch_add(1, Ordering::SeqCst);
                Err(CommandError::Io {
                    source: io::Error::other("the scripted runner has no outcome for this command"),
                })
            })
    }
}

#[cfg(test)]
#[path = "scripted_runner_tests.rs"]
mod tests;
