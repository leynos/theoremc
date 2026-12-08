//! Tests for the fake backend's argument shaping and line protocol.

use std::time::Duration;

use camino::Utf8PathBuf;
use rstest::rstest;

use super::{parse_outcomes, run_arguments};
use crate::backend::{
    ArgumentName, BackendArgument, BackendError, BackendRunRequest, HarnessName, NativeTarget,
    OutputReason, ProofStatus, RunTarget, StatusReason, TargetOutcome,
};
use crate::{CapturedStream, CommandOutput, ProcessExit, ProtectedInputName, ProtectedInputRef};

/// Build a run whose stdout carries the supplied text and whose stderr is empty.
fn output_with_stdout(text: &str) -> CommandOutput {
    let empty = || CapturedStream::new(Vec::new(), 0, 16);
    let stdout = CapturedStream::new(text.as_bytes().to_vec(), text.len() as u64, 1024);
    CommandOutput::new(ProcessExit::Code(0), stdout, empty(), Duration::ZERO)
}

/// A request targeting one proof file.
fn proof_request() -> BackendRunRequest {
    BackendRunRequest::new(RunTarget::ProofFile(Utf8PathBuf::from("proof.rs")))
}

/// Parse one protocol line and return the single outcome it reports.
fn single_outcome(line: &str) -> TargetOutcome {
    let mut result =
        parse_outcomes(&output_with_stdout(line), &proof_request()).expect("the line must parse");
    assert_eq!(
        result.outcomes.len(),
        1,
        "one line must produce one outcome"
    );
    assert!(!result.partial, "a parsed result must not be partial");
    result.outcomes.pop().expect("the outcome must exist")
}

#[test]
fn a_proof_file_target_is_prefixed_with_prove() {
    let request = BackendRunRequest::new(RunTarget::ProofFile(Utf8PathBuf::from("proofs/a.rs")));
    assert_eq!(
        run_arguments(&request),
        vec![String::from("prove"), String::from("proofs/a.rs")],
        "a proof-file run must pass the file to `prove`"
    );
}

#[test]
fn a_suite_target_names_every_harness() {
    let request = BackendRunRequest::new(RunTarget::Suite {
        harnesses: vec![HarnessName::new("first"), HarnessName::new("second")],
    });
    assert_eq!(
        run_arguments(&request),
        vec![
            String::from("prove-suite"),
            String::from("first"),
            String::from("second"),
        ],
        "a suite run must pass `prove-suite` and each harness in order"
    );
}

#[test]
fn a_public_argument_enters_the_argument_vector() {
    let request = BackendRunRequest::new(RunTarget::Suite {
        harnesses: Vec::new(),
    })
    .with_argument(BackendArgument::Public {
        name: ArgumentName::new("output-format"),
        value: String::from("terse"),
    });
    assert_eq!(
        run_arguments(&request),
        vec![
            String::from("prove-suite"),
            String::from("--output-format=terse"),
        ],
        "a public argument must be rendered as a name-value flag"
    );
}

#[test]
fn a_protected_argument_never_enters_the_argument_vector() {
    let request = BackendRunRequest::new(RunTarget::ProofFile(Utf8PathBuf::from("proof.rs")))
        .with_argument(BackendArgument::ProtectedSecret {
            name: ProtectedInputName::new("token"),
            input_ref: ProtectedInputRef::new(1),
        });
    assert_eq!(
        run_arguments(&request),
        vec![String::from("prove"), String::from("proof.rs")],
        "a protected argument must contribute no element to argv"
    );
}

#[rstest]
#[case::proved("proved", ProofStatus::Proved)]
#[case::falsified("falsified", ProofStatus::Falsified)]
#[case::unreachable("unreachable", ProofStatus::Unreachable)]
#[case::unsupported("unsupported", ProofStatus::Unsupported)]
#[case::execution_error("execution_error", ProofStatus::ExecutionError)]
#[case::undetermined("undetermined", ProofStatus::Undetermined)]
#[case::unknown_status("mystery", ProofStatus::Undetermined)]
fn a_status_name_becomes_the_terminal_status(
    #[case] status_name: &str,
    #[case] expected_status: ProofStatus,
) {
    let line = format!("target=proof.rs status={status_name}");
    let outcome = single_outcome(&line);
    assert_eq!(
        outcome.native_target,
        NativeTarget::new("proof.rs"),
        "the outcome must name the reported target"
    );
    assert_eq!(
        outcome.status, expected_status,
        "the status name must map to its terminal status: {status_name}"
    );
    assert_eq!(
        outcome.reason, None,
        "a status without a reason must carry none"
    );
}

#[rstest]
#[case::resource_exhaustion("resource_exhaustion", Some(StatusReason::ResourceExhaustion))]
#[case::timed_out("timed_out", Some(StatusReason::TimedOut))]
#[case::cancelled("cancelled", Some(StatusReason::Cancelled))]
#[case::output_truncated("output_truncated", Some(StatusReason::OutputTruncated))]
#[case::unknown_reason("mystery", None)]
fn a_reason_name_becomes_the_status_reason(
    #[case] reason_name: &str,
    #[case] expected_reason: Option<StatusReason>,
) {
    let line = format!("target=proof.rs status=undetermined reason={reason_name}");
    let outcome = single_outcome(&line);
    assert_eq!(
        outcome.status,
        ProofStatus::Undetermined,
        "a reasoned status must stay undetermined"
    );
    assert_eq!(
        outcome.reason, expected_reason,
        "the reason name must map to its status reason: {reason_name}"
    );
}

/// Assert that parsing the supplied stdout reports a missing verdict.
fn assert_missing_verdict(stdout: &str) {
    let result = parse_outcomes(&output_with_stdout(stdout), &proof_request())
        .expect_err("stdout without a target line must not produce a result");
    assert!(
        matches!(
            result,
            BackendError::UnexpectedOutput {
                reason: OutputReason::MissingVerdict
            }
        ),
        "unrecognized output must report a missing verdict: {stdout:?}"
    );
}

#[rstest]
#[case::missing_status("target=proof.rs verdict=proved")]
#[case::not_a_target("note=hello status=proved")]
fn a_line_outside_the_protocol_contributes_no_outcome(#[case] line: &str) {
    assert_missing_verdict(line);
}

#[test]
fn empty_stdout_is_a_missing_verdict() {
    assert_missing_verdict("");
}

#[test]
fn an_uncovered_requested_target_is_a_missing_verdict() {
    let request = BackendRunRequest::new(RunTarget::Suite {
        harnesses: vec![HarnessName::new("first"), HarnessName::new("second")],
    });
    let output = output_with_stdout("target=first status=proved\n");
    let result = parse_outcomes(&output, &request);
    assert!(
        matches!(
            result,
            Err(BackendError::UnexpectedOutput {
                reason: OutputReason::MissingVerdict
            })
        ),
        "a verdict for only one requested target must be rejected"
    );
}

#[test]
fn verdicts_covering_every_requested_target_parse() {
    let request = BackendRunRequest::new(RunTarget::Suite {
        harnesses: vec![HarnessName::new("first"), HarnessName::new("second")],
    });
    let output = output_with_stdout("target=first status=proved\ntarget=second status=falsified\n");
    let result = parse_outcomes(&output, &request).expect("both verdicts must parse");
    assert_eq!(
        result.outcomes.len(),
        2,
        "every requested target must have an outcome"
    );
}

#[test]
fn a_line_spanning_a_discarded_gap_is_not_a_verdict() {
    let head = b"target=first status=".to_vec();
    let tail = b"proved\ntarget=second status=proved\n".to_vec();
    let stdout = CapturedStream::from_bookends(head, tail, 4096, 64);
    assert!(
        stdout.truncated,
        "the fixture must drop bytes between the ends"
    );
    let output = CommandOutput::new(
        ProcessExit::Code(0),
        stdout,
        CapturedStream::new(Vec::new(), 0, 16),
        Duration::ZERO,
    );
    let request = BackendRunRequest::new(RunTarget::Suite {
        harnesses: Vec::new(),
    });
    let result = parse_outcomes(&output, &request).expect("the complete tail line must parse");
    assert_eq!(
        result.outcomes.len(),
        1,
        "only the complete line in the retained tail may contribute"
    );
    assert_eq!(
        result
            .outcomes
            .first()
            .map(|outcome| outcome.native_target.as_str()),
        Some("second"),
        "the fabricated first verdict must not appear"
    );
}

#[test]
fn a_truncated_capture_with_no_retained_bytes_is_a_missing_verdict() {
    let stdout = CapturedStream::from_bookends(Vec::new(), Vec::new(), 4096, 0);
    let output = CommandOutput::new(
        ProcessExit::Code(0),
        stdout,
        CapturedStream::new(Vec::new(), 0, 16),
        Duration::ZERO,
    );
    let request = BackendRunRequest::new(RunTarget::Suite {
        harnesses: Vec::new(),
    });
    let result = parse_outcomes(&output, &request);
    assert!(
        matches!(
            result,
            Err(BackendError::UnexpectedOutput {
                reason: OutputReason::MissingVerdict
            })
        ),
        "a capture with no retained bytes must not parse"
    );
}

#[test]
fn a_truncated_capture_with_only_a_complete_head_line_parses() {
    let head = b"target=second status=proved\n".to_vec();
    let stdout = CapturedStream::from_bookends(head, Vec::new(), 4096, 64);
    let output = CommandOutput::new(
        ProcessExit::Code(0),
        stdout,
        CapturedStream::new(Vec::new(), 0, 16),
        Duration::ZERO,
    );
    let request = BackendRunRequest::new(RunTarget::Suite {
        harnesses: Vec::new(),
    });
    let result = parse_outcomes(&output, &request).expect("the complete head line must parse");
    assert_eq!(
        result.outcomes.len(),
        1,
        "one head line must contribute one outcome"
    );
    assert_eq!(
        result
            .outcomes
            .first()
            .map(|outcome| outcome.native_target.as_str()),
        Some("second"),
        "the outcome must name the head line's target"
    );
}
