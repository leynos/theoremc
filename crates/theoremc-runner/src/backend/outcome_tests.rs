//! Tests for the runner-failure projection and per-target outcomes.

use std::{io, path::PathBuf, time::Duration};

use camino::Utf8PathBuf;
use rstest::rstest;

use super::{
    BackendError, BackendRunRequest, BackendRunResult, HarnessName, NativeTarget, ProofStatus,
    RunTarget, StatusReason, interpret_runner_failure,
};
use crate::{BindingFault, CommandError, ProtectedInputName, ProtectedInputRef};

/// The error a spawned program failed to start.
fn spawn_error() -> CommandError {
    CommandError::Spawn {
        program: PathBuf::from("/opt/fake/bin/fake"),
        source: io::Error::new(io::ErrorKind::NotFound, "missing"),
    }
}

/// The error a child's stdout crossed its limit.
fn stdout_limit() -> CommandError {
    CommandError::StdoutLimitExceeded { limit_bytes: 4 }
}

/// The error a child's stderr crossed its limit.
fn stderr_limit() -> CommandError {
    CommandError::StderrLimitExceeded { limit_bytes: 4 }
}

/// The error a pipe stayed open after the child exited.
fn held_open() -> CommandError {
    CommandError::StreamsHeldOpen {
        grace: Duration::from_secs(2),
    }
}

/// The error a deadline cannot be represented.
fn unrepresentable() -> CommandError {
    CommandError::DeadlineUnrepresentable {
        deadline: Duration::from_secs(1),
    }
}

/// The error an operating-system call failed.
fn io_error() -> CommandError {
    CommandError::Io {
        source: io::Error::other("failed"),
    }
}

/// The error cleanup failed.
fn cleanup_error() -> CommandError {
    CommandError::Cleanup {
        source: io::Error::other("cleanup failed"),
    }
}

/// The error a protected input was missing.
fn protected_error() -> CommandError {
    CommandError::ProtectedInput(BindingFault::Missing {
        name: ProtectedInputName::new("token"),
    })
}

/// A request that targets one harness.
fn request() -> BackendRunRequest {
    BackendRunRequest::new(RunTarget::Suite {
        harnesses: vec![HarnessName::new("smoke")],
    })
}

#[rstest]
#[case::timed_out(CommandError::TimedOut { deadline: Duration::from_secs(1) }, StatusReason::TimedOut)]
#[case::stdout_limit(stdout_limit(), StatusReason::OutputTruncated)]
fn runner_failures_with_partial_evidence_are_undetermined(
    #[case] error: CommandError,
    #[case] reason: StatusReason,
) {
    let result = interpret_runner_failure(&request(), &error)
        .expect("a deadline or stdout limit is data, not an error");
    assert!(result.partial, "the result must be partial");
    assert_eq!(
        result.outcomes.len(),
        1,
        "every requested target must have an outcome"
    );
    assert_eq!(
        result.outcomes.first().map(|outcome| outcome.status),
        Some(ProofStatus::Undetermined),
        "the status must be undetermined"
    );
    assert_eq!(
        result
            .outcomes
            .first()
            .map(|outcome| outcome.native_target.as_str()),
        Some("smoke"),
        "the outcome must name the requested target"
    );
    assert_eq!(
        result.outcomes.first().and_then(|outcome| outcome.reason),
        Some(reason),
        "the status must carry the mapped reason"
    );
}

#[rstest]
#[case::timed_out(CommandError::TimedOut { deadline: Duration::from_secs(1) }, StatusReason::TimedOut)]
#[case::stdout_limit(stdout_limit(), StatusReason::OutputTruncated)]
fn an_unrestricted_suite_failure_names_the_suite_target(
    #[case] error: CommandError,
    #[case] reason: StatusReason,
) {
    let request = BackendRunRequest::new(RunTarget::Suite {
        harnesses: Vec::new(),
    });
    let result = interpret_runner_failure(&request, &error)
        .expect("a deadline or stdout limit is data, not an error");
    assert_eq!(
        result.outcomes.len(),
        1,
        "an unrestricted suite must report one suite-level outcome"
    );
    let outcome = result.outcomes.first().expect("the outcome must exist");
    assert_eq!(
        outcome.native_target.as_str(),
        "suite",
        "the outcome must name the suite-level target"
    );
    assert_eq!(
        outcome.status,
        ProofStatus::Undetermined,
        "the suite must be undetermined"
    );
    assert_eq!(
        outcome.reason,
        Some(reason),
        "the suite must retain the failure reason"
    );
    assert!(result.partial, "the result must mark the run incomplete");
}

#[rstest]
#[case::spawn(spawn_error())]
#[case::stderr_limit(stderr_limit())]
#[case::held_open(held_open())]
#[case::unrepresentable(unrepresentable())]
#[case::io(io_error())]
#[case::cleanup(cleanup_error())]
#[case::protected(protected_error())]
#[case::unsupported_delivery(CommandError::UnsupportedDelivery {
    name: ProtectedInputName::new("token"),
})]
#[case::delivery_unavailable(CommandError::ProtectedDeliveryUnavailable {
    name: ProtectedInputName::new("token"),
})]
#[case::cancelled(CommandError::CancelledBeforeStart)]
fn other_runner_failures_are_command_errors(#[case] error: CommandError) {
    assert!(
        matches!(
            interpret_runner_failure(&request(), &error),
            Err(BackendError::Command(_))
        ),
        "an operational failure must stay a command error: {error:?}"
    );
}

#[test]
fn a_suite_request_names_each_requested_harness() {
    let request = BackendRunRequest::new(RunTarget::Suite {
        harnesses: vec![HarnessName::new("first"), HarnessName::new("second")],
    });
    assert_eq!(
        request.target.native_targets(),
        vec![NativeTarget::new("first"), NativeTarget::new("second")],
        "each harness must be a native target"
    );
}

#[test]
fn a_proof_file_request_names_its_file() {
    let request = BackendRunRequest::new(RunTarget::ProofFile(Utf8PathBuf::from("proof.rs")));
    assert_eq!(
        request.target.native_targets(),
        vec![NativeTarget::new("proof.rs")],
        "a proof-file target must be named"
    );
}

#[test]
fn undetermined_results_cover_every_target() {
    let targets = vec![NativeTarget::new("first"), NativeTarget::new("second")];
    let result = BackendRunResult::undetermined(&targets, StatusReason::Cancelled);
    assert!(result.partial, "an undetermined result is partial");
    assert_eq!(
        result.outcomes.len(),
        targets.len(),
        "every target must have an outcome"
    );
    assert!(
        result
            .outcomes
            .iter()
            .all(|outcome| outcome.status == ProofStatus::Undetermined
                && outcome.reason == Some(StatusReason::Cancelled)),
        "every outcome must carry the reason"
    );
}

#[test]
fn a_protected_argument_keeps_only_its_reference() {
    let argument = super::BackendArgument::ProtectedSecret {
        name: ProtectedInputName::new("token"),
        input_ref: ProtectedInputRef::new(3),
    };
    let request = request().with_argument(argument.clone());
    assert_eq!(
        request.arguments,
        vec![argument],
        "the argument must be kept"
    );
}

#[test]
fn an_empty_target_list_still_builds_a_partial_result() {
    let result = BackendRunResult::undetermined(&[], StatusReason::TimedOut);
    assert!(
        result.outcomes.is_empty(),
        "an empty target list has no per-target outcomes"
    );
    assert!(
        result.partial,
        "a result without coverage must be marked partial"
    );
}
