//! The fake backend's run-argument shaping and output protocol.
//!
//! The protocol is deliberately small: one `target=<name> status=<status>`
//! line per outcome, with an optional `reason=<reason>`.

use crate::backend::{
    BackendArgument, BackendError, BackendRunRequest, BackendRunResult, NativeTarget, OutputReason,
    ProofStatus, RunTarget, StatusReason, TargetOutcome,
};
use crate::{CapturedStream, CommandOutput};

/// Build the argument vector one run request implies.
pub(super) fn run_arguments(request: &BackendRunRequest) -> Vec<String> {
    let mut args = match &request.target {
        RunTarget::Suite { harnesses } => {
            let mut args = vec![String::from("prove-suite")];
            args.extend(harnesses.iter().map(|harness| harness.as_str().to_owned()));
            args
        }
        RunTarget::ProofFile(path) => {
            vec![String::from("prove"), path.as_str().to_owned()]
        }
    };
    for argument in &request.arguments {
        match argument {
            BackendArgument::Public { name, value } => {
                args.push(format!("--{}={value}", name.as_str()));
            }
            BackendArgument::ProtectedSecret { .. } => {
                // A protected value never enters argv.
            }
        }
    }
    args
}

/// Parse the fake line protocol into per-target outcomes.
///
/// A truncated capture is parsed as two regions, because the retained prefix
/// and suffix are not adjacent in the child's output; a line spanning the
/// discarded gap must not become a verdict.
pub(super) fn parse_outcomes(
    output: &CommandOutput,
    request: &BackendRunRequest,
) -> Result<BackendRunResult, BackendError> {
    let outcomes: Vec<TargetOutcome> = protocol_lines(&output.stdout)
        .iter()
        .filter_map(|line| parse_line(line))
        .collect();
    if outcomes.is_empty() {
        return Err(missing_verdict());
    }
    let requested = request.target.native_targets();
    if !requested.is_empty()
        && requested.iter().any(|target| {
            !outcomes
                .iter()
                .any(|outcome| outcome.native_target == *target)
        })
    {
        return Err(missing_verdict());
    }
    Ok(BackendRunResult::new(outcomes, false))
}

/// Return the complete protocol lines a capture can safely contribute.
fn protocol_lines(stream: &CapturedStream) -> Vec<String> {
    if stream.truncated {
        let mut lines = complete_lines(stream.head(), false, true);
        lines.extend(complete_lines(stream.tail(), true, false));
        lines
    } else {
        String::from_utf8_lossy(&stream.bytes)
            .lines()
            .map(str::to_owned)
            .collect()
    }
}

/// Split one retained region into complete lines.
///
/// `drop_first` discards a leading fragment whose start was dropped, and
/// `drop_last` discards a trailing fragment whose end was dropped.
fn complete_lines(bytes: &[u8], drop_first: bool, drop_last: bool) -> Vec<String> {
    let text = String::from_utf8_lossy(bytes);
    let mut lines: Vec<String> = text.split('\n').map(str::to_owned).collect();
    if drop_last {
        lines.pop();
    }
    if drop_first && !lines.is_empty() {
        lines.remove(0);
    }
    lines.retain(|line| !line.is_empty());
    lines
}

/// Parse one protocol line, ignoring anything outside the protocol.
fn parse_line(line: &str) -> Option<TargetOutcome> {
    let (target_cell, status_cell) = line.split_once(" status=")?;
    let target_name = target_cell.strip_prefix("target=")?;
    let (status_name, reason) = status_cell
        .split_once(" reason=")
        .map_or((status_cell, None), |(status_name, reason_text)| {
            (status_name, parse_reason(reason_text))
        });
    Some(TargetOutcome::new(
        NativeTarget::new(target_name),
        parse_status(status_name),
        reason,
    ))
}

/// Build the error for output that does not cover every requested target.
const fn missing_verdict() -> BackendError {
    BackendError::UnexpectedOutput {
        reason: OutputReason::MissingVerdict,
    }
}

/// Parse a proof status name.
fn parse_status(status: &str) -> ProofStatus {
    match status {
        "proved" => ProofStatus::Proved,
        "falsified" => ProofStatus::Falsified,
        "unreachable" => ProofStatus::Unreachable,
        "unsupported" => ProofStatus::Unsupported,
        "execution_error" => ProofStatus::ExecutionError,
        _ => ProofStatus::Undetermined,
    }
}

/// Parse a status reason name.
fn parse_reason(reason: &str) -> Option<StatusReason> {
    match reason {
        "resource_exhaustion" => Some(StatusReason::ResourceExhaustion),
        "timed_out" => Some(StatusReason::TimedOut),
        "cancelled" => Some(StatusReason::Cancelled),
        "output_truncated" => Some(StatusReason::OutputTruncated),
        _ => None,
    }
}

#[cfg(test)]
#[path = "fake_protocol_tests.rs"]
mod tests;
