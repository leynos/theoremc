//! Injected command requests and their shared validation.
//!
//! A [`CommandRequest`] binds a [`CommandSpec`] to an optional protected-input
//! channel and an optional cancellation signal. [`CommandRequest::validate`]
//! runs before any process is created, and both the production and scripted
//! runners call it, so a request rejected by one is rejected by the other.

use crate::{
    binding_kernel::{bind_keys, project_fault},
    cancel::CancellationSignal,
    error::CommandError,
    protected::{
        DeliveryMode, ProtectedInputChannel, ProtectedInputDeclaration, ProtectedInputRef,
    },
    spec::CommandSpec,
};

/// One command invocation with its optional protected inputs and cancellation.
///
/// # Examples
///
/// ```
/// use theoremc_runner::{CommandRequest, CommandSpec};
///
/// let spec = CommandSpec::new("cargo", ["metadata"], "/tmp");
/// let request = CommandRequest::new(&spec);
/// assert!(
///     request.validate().is_ok(),
///     "an unprotected request must validate"
/// );
/// ```
#[derive(Debug)]
pub struct CommandRequest<'a> {
    /// The command to run.
    spec: &'a CommandSpec,
    /// The protected values the request supplies.
    inputs: Option<&'a ProtectedInputChannel>,
    /// The caller's cancellation signal.
    cancellation: Option<&'a CancellationSignal>,
}

impl<'a> CommandRequest<'a> {
    /// Bind a specification with no protected inputs and no cancellation.
    #[must_use]
    pub const fn new(spec: &'a CommandSpec) -> Self {
        Self {
            spec,
            inputs: None,
            cancellation: None,
        }
    }

    /// Supply the channel that binds this request's protected declarations.
    #[must_use]
    pub const fn with_inputs(mut self, inputs: &'a ProtectedInputChannel) -> Self {
        self.inputs = Some(inputs);
        self
    }

    /// Attach the caller's cancellation signal.
    #[must_use]
    pub const fn with_cancellation(mut self, cancellation: &'a CancellationSignal) -> Self {
        self.cancellation = Some(cancellation);
        self
    }

    /// Return the command specification.
    #[must_use]
    pub const fn spec(&self) -> &'a CommandSpec {
        self.spec
    }

    /// Validate the request before any process is created.
    ///
    /// Validation fails, in order, when the cancellation signal is already
    /// raised, when more than one declaration requests standard input, or when
    /// the declarations and the channel do not bind exactly once.
    ///
    /// # Errors
    ///
    /// Returns [`CommandError::CancelledBeforeStart`],
    /// [`CommandError::UnsupportedDelivery`], or
    /// [`CommandError::ProtectedInput`].
    ///
    /// # Examples
    ///
    /// ```
    /// use theoremc_runner::{CancellationSignal, CommandRequest, CommandSpec};
    ///
    /// let spec = CommandSpec::new("cargo", ["metadata"], "/tmp");
    /// let signal = CancellationSignal::new();
    /// signal.cancel();
    /// let request = CommandRequest::new(&spec).with_cancellation(&signal);
    /// assert!(
    ///     matches!(
    ///         request.validate(),
    ///         Err(theoremc_runner::CommandError::CancelledBeforeStart)
    ///     ),
    ///     "a raised signal must be rejected before start"
    /// );
    /// ```
    pub fn validate(&self) -> Result<ValidatedRequest<'a>, CommandError> {
        if self
            .cancellation
            .is_some_and(crate::cancel::CancellationSignal::is_cancelled)
        {
            return Err(CommandError::CancelledBeforeStart);
        }
        validate_delivery_modes(&self.spec.protected_inputs)?;
        let declared: Vec<ProtectedInputRef> = self
            .spec
            .protected_inputs
            .iter()
            .map(|declaration| declaration.input_ref)
            .collect();
        let supplied: Vec<ProtectedInputRef> = self
            .inputs
            .map(ProtectedInputChannel::keys)
            .into_iter()
            .flatten()
            .collect();
        if let Err(fault) = bind_keys(&declared, &supplied) {
            return Err(CommandError::ProtectedInput(project_fault(
                fault,
                &self.spec.protected_inputs,
            )));
        }
        Ok(ValidatedRequest {
            spec: self.spec,
            inputs: self.inputs,
        })
    }
}

/// A request that passed validation.
///
/// The type is only constructed by [`CommandRequest::validate`], so a runner
/// that requires it cannot observe an invalid request.
#[derive(Debug)]
pub struct ValidatedRequest<'a> {
    /// The validated command.
    spec: &'a CommandSpec,
    /// The channel that supplies the declared values.
    inputs: Option<&'a ProtectedInputChannel>,
}

impl<'a> ValidatedRequest<'a> {
    /// Return the validated command specification.
    #[must_use]
    pub const fn spec(&self) -> &'a CommandSpec {
        self.spec
    }

    /// Return the channel that supplies the declared protected values.
    #[must_use]
    pub const fn inputs(&self) -> Option<&'a ProtectedInputChannel> {
        self.inputs
    }
}

/// Reject declarations that ask for the one delivery mode more than once.
///
/// Only standard input is supported today. The match is exhaustive by
/// construction, so adding a delivery mode forces this function to classify it
/// rather than silently accepting it.
fn validate_delivery_modes(declarations: &[ProtectedInputDeclaration]) -> Result<(), CommandError> {
    let mut stdin_declared = false;
    for declaration in declarations {
        match declaration.delivery {
            DeliveryMode::Stdin => {
                if stdin_declared {
                    return Err(CommandError::UnsupportedDelivery {
                        name: declaration.name.clone(),
                    });
                }
                stdin_declared = true;
            }
        }
    }
    Ok(())
}

#[cfg(test)]
#[path = "request_tests.rs"]
mod tests;
