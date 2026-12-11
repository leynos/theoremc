//! Provider, plan, and runner-failure validation.
//!
//! Validation happens before any effect: a provider's declared capabilities
//! must agree with the objects it offers, a planned command must be an
//! absolute UTF-8 argument vector within the retention ceiling, and a runner
//! failure must be projected onto the outcome model without inventing a
//! verdict.

use camino::{Utf8Component, Utf8Path};

use super::descriptor::Capability;
use super::error::{BackendError, InvalidRequestReason};
use super::identity::NativeTarget;
use super::outcome::{BackendRunRequest, BackendRunResult, RunPlan, RunTarget, StatusReason};
use super::provider::BackendProvider;
use crate::{CommandError, CommandSpec, MAX_RETAINED_BYTES};

/// Why a provider's declared shape is inconsistent.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum ProviderContractError {
    /// A declared run capability has no execution object.
    #[error("the provider declares {capability:?} but offers no execution object")]
    MissingExecution {
        /// The declared run capability.
        capability: Capability,
    },
    /// An execution object has no declared run capability.
    #[error("the provider offers execution but declares no run target")]
    UndeclaredExecution,
    /// Replay is offered without suite execution.
    #[error("the provider offers replay without declaring suite execution")]
    UndeclaredReplay,
    /// Replay is declared but no replay object is offered.
    #[error("the provider declares replay but offers no replay object")]
    MissingReplay,
}

/// Check that a provider's declared capabilities match its objects.
///
/// # Errors
///
/// Returns [`ProviderContractError`] for a declared-but-missing execution
/// object, an execution object with no declared run target, or replay without
/// suite execution.
pub fn validate_provider(provider: &dyn BackendProvider) -> Result<(), ProviderContractError> {
    let declared = &provider.descriptor().capabilities;
    check_execution_declared(declared, provider.execution().is_some())?;
    check_replay_declared(declared, provider.replay().is_some())
}

/// Reject a declared run capability with no execution object, or an execution
/// object with no declared run target.
fn check_execution_declared(
    declared: &super::descriptor::CapabilitySet,
    has_execution: bool,
) -> Result<(), ProviderContractError> {
    let run_targets = [Capability::SuiteExecution, Capability::ProofFileExecution];
    let declares_a_target = run_targets
        .iter()
        .any(|capability| declared.contains(*capability));
    if !has_execution {
        for capability in run_targets {
            if declared.contains(capability) {
                return Err(ProviderContractError::MissingExecution { capability });
            }
        }
    }
    if has_execution && !declares_a_target {
        return Err(ProviderContractError::UndeclaredExecution);
    }
    Ok(())
}

/// Reject replay without declared suite execution.
fn check_replay_declared(
    declared: &super::descriptor::CapabilitySet,
    has_replay: bool,
) -> Result<(), ProviderContractError> {
    if declared.contains(Capability::Replay) && !has_replay {
        return Err(ProviderContractError::MissingReplay);
    }
    if has_replay && !declared.contains(Capability::SuiteExecution) {
        return Err(ProviderContractError::UndeclaredReplay);
    }
    Ok(())
}

/// Validate a run plan before it reaches a runner.
///
/// # Errors
///
/// Returns [`BackendError::InvalidRequest`] for a relative or non-UTF-8
/// program, a non-UTF-8 argument, or a stream limit above
/// [`MAX_RETAINED_BYTES`].
pub fn validate_run_plan(plan: &RunPlan) -> Result<(), BackendError> {
    validate_command_spec(&plan.command)
}

/// Validate one planned command.
pub(crate) fn validate_command_spec(spec: &CommandSpec) -> Result<(), BackendError> {
    if spec.program.to_str().is_none() {
        return Err(invalid(InvalidRequestReason::NonUtf8Program));
    }
    if !spec.program.is_absolute() {
        return Err(invalid(InvalidRequestReason::RelativeProgram));
    }
    if spec.argv.iter().any(|argument| argument.to_str().is_none()) {
        return Err(invalid(InvalidRequestReason::NonUtf8Argument));
    }
    for limit in [spec.stdout, spec.stderr] {
        if limit.bytes > MAX_RETAINED_BYTES {
            return Err(invalid(InvalidRequestReason::LimitExceeded));
        }
        if let crate::OverflowPolicy::Bookend { head_bytes } = limit.policy
            && head_bytes > limit.bytes
        {
            return Err(invalid(InvalidRequestReason::LimitExceeded));
        }
    }
    Ok(())
}

/// Return whether a path stays inside the staging root.
pub(crate) fn is_safe_relative(path: &Utf8Path) -> bool {
    !path.as_str().is_empty()
        && path.is_relative()
        && path
            .components()
            .all(|component| matches!(component, Utf8Component::Normal(_) | Utf8Component::CurDir))
}

/// Project a runner failure onto the outcome model.
///
/// A deadline makes every requested target undetermined with reason
/// `timed_out`; a stdout limit makes them undetermined with reason
/// `output_truncated`. An unrestricted suite names no harnesses, so it reports
/// one suite-level target; every other error is an operational command failure.
///
/// # Errors
///
/// Returns [`BackendError::Command`] for any other runner failure.
pub fn interpret_runner_failure(
    request: &BackendRunRequest,
    error: &CommandError,
) -> Result<BackendRunResult, BackendError> {
    let targets = failure_targets(&request.target);
    match error {
        CommandError::TimedOut { .. } => Ok(BackendRunResult::undetermined(
            &targets,
            StatusReason::TimedOut,
        )),
        CommandError::StdoutLimitExceeded { .. } => Ok(BackendRunResult::undetermined(
            &targets,
            StatusReason::OutputTruncated,
        )),
        other => Err(BackendError::Command(Box::new(snapshot(other)))),
    }
}

/// Return the targets a failure projection names.
///
/// An unrestricted suite has no native harness names yet, so the projection
/// uses the suite-level name `suite` rather than dropping the reason.
fn failure_targets(target: &RunTarget) -> Vec<NativeTarget> {
    let targets = target.native_targets();
    if targets.is_empty() {
        vec![NativeTarget::new("suite")]
    } else {
        targets
    }
}

/// Copy a runner failure into an owned error, preserving its kind and message.
fn snapshot(error: &CommandError) -> CommandError {
    use CommandError as E;
    match error {
        E::Spawn { program, source } => E::Spawn {
            program: program.clone(),
            source: copy_io(source),
        },
        E::TimedOut { deadline } => E::TimedOut {
            deadline: *deadline,
        },
        E::DeadlineUnrepresentable { deadline } => E::DeadlineUnrepresentable {
            deadline: *deadline,
        },
        E::StdoutLimitExceeded { limit_bytes } => E::StdoutLimitExceeded {
            limit_bytes: *limit_bytes,
        },
        E::StderrLimitExceeded { limit_bytes } => E::StderrLimitExceeded {
            limit_bytes: *limit_bytes,
        },
        E::StreamsHeldOpen { grace } => E::StreamsHeldOpen { grace: *grace },
        E::Io { source } => E::Io {
            source: copy_io(source),
        },
        E::Cleanup { source } => E::Cleanup {
            source: copy_io(source),
        },
        E::ProtectedInput(fault) => E::ProtectedInput(fault.clone()),
        E::UnsupportedDelivery { name } => E::UnsupportedDelivery { name: name.clone() },
        E::ProtectedDeliveryUnavailable { name } => {
            E::ProtectedDeliveryUnavailable { name: name.clone() }
        }
        E::CancelledBeforeStart => E::CancelledBeforeStart,
    }
}

/// Copy an I/O error's kind and message.
fn copy_io(error: &std::io::Error) -> std::io::Error {
    std::io::Error::new(error.kind(), error.to_string())
}

/// Build an invalid-request error.
pub(crate) const fn invalid(reason: InvalidRequestReason) -> BackendError {
    BackendError::InvalidRequest { reason }
}
