//! The fake backend's run-argument shaping and output protocol.
//!
//! The protocol is deliberately small: one `target=<name> status=<status>`
//! line per outcome, with an optional `reason=<reason>`.

use crate::CommandOutput;
use crate::backend::{
    BackendArgument, BackendError, BackendRunRequest, BackendRunResult, NativeTarget, OutputReason,
    ProofStatus, RunTarget, StatusReason, TargetOutcome,
};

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
pub(super) fn parse_outcomes(output: &CommandOutput) -> Result<BackendRunResult, BackendError> {
    let stdout = String::from_utf8_lossy(&output.stdout.bytes);
    let mut outcomes = Vec::new();
    for line in stdout.lines() {
        let Some((target_cell, status_cell)) = line.split_once(" status=") else {
            continue;
        };
        let Some(target_name) = target_cell.strip_prefix("target=") else {
            continue;
        };
        let (status_name, reason) = status_cell
            .split_once(" reason=")
            .map_or((status_cell, None), |(status_name, reason_text)| {
                (status_name, parse_reason(reason_text))
            });
        outcomes.push(TargetOutcome::new(
            NativeTarget::new(target_name),
            parse_status(status_name),
            reason,
        ));
    }
    if outcomes.is_empty() {
        return Err(BackendError::UnexpectedOutput {
            reason: OutputReason::MissingVerdict,
        });
    }
    Ok(BackendRunResult::new(outcomes, false))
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
