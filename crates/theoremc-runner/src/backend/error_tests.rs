//! Tests for backend error codes and the failures they wrap.
//!
//! Every variant's stable dotted code and human-readable text are pinned, so a
//! later message edit is a deliberate diagnostic-contract change.

use std::io;

use rstest::rstest;

use super::{BackendError, InvalidRequestReason, NotInstalledReason, OutputReason};
use crate::backend::{Capability, HostTarget};
use crate::{BindingFault, CommandError, ProtectedInputName};

#[rstest]
#[case::unsupported(
    BackendError::Unsupported { capability: Capability::Replay },
    "backend.unsupported",
    "the backend does not support Replay"
)]
#[case::not_installed(
    BackendError::NotInstalled { reason: NotInstalledReason::MissingProgram },
    "backend.not_installed",
    "the backend is not installed: MissingProgram"
)]
#[case::invalid_request(
    BackendError::InvalidRequest { reason: InvalidRequestReason::RelativeProgram },
    "backend.invalid_request",
    "the backend request is invalid: RelativeProgram"
)]
#[case::unsupported_host(
    BackendError::UnsupportedHost { host: HostTarget::new("arm64-macos") },
    "backend.unsupported_host",
    "the backend does not support host arm64-macos"
)]
#[case::unexpected_output(
    BackendError::UnexpectedOutput { reason: OutputReason::Unrecognized },
    "backend.unexpected_output",
    "the backend output is unexpected: Unrecognized"
)]
#[case::command(
    BackendError::Command(Box::new(CommandError::CancelledBeforeStart)),
    "backend.command_failed",
    "the command runner failed: the request was cancelled before it started"
)]
fn every_backend_error_carries_its_stable_code_and_text(
    #[case] error: BackendError,
    #[case] code: &str,
    #[case] text: &str,
) {
    assert_eq!(
        error.code().as_str(),
        code,
        "the error code must stay stable"
    );
    assert_eq!(
        error.code().to_string(),
        code,
        "the code's Display must match as_str"
    );
    assert_eq!(
        error.to_string(),
        text,
        "the error text must name the failure"
    );
}

#[rstest]
#[case::io(CommandError::Io { source: io::Error::other("failed") }, "io")]
#[case::cleanup(
    CommandError::Cleanup { source: io::Error::other("failed") },
    "cleanup"
)]
#[case::protected_input(
    CommandError::ProtectedInput(BindingFault::Missing {
        name: ProtectedInputName::new("token"),
    }),
    "protected_input"
)]
#[case::unsupported_delivery(
    CommandError::UnsupportedDelivery { name: ProtectedInputName::new("token") },
    "unsupported_delivery"
)]
#[case::delivery_unavailable(
    CommandError::ProtectedDeliveryUnavailable { name: ProtectedInputName::new("token") },
    "protected_delivery_unavailable"
)]
#[case::cancelled(CommandError::CancelledBeforeStart, "cancelled_before_start")]
fn a_wrapped_command_failure_reports_its_telemetry_outcome(
    #[case] error: CommandError,
    #[case] outcome: &str,
) {
    assert_eq!(
        error.outcome(),
        outcome,
        "the wrapped failure's outcome name must stay stable: {error:?}"
    );
}

#[test]
fn backend_error_displays_are_stable() {
    insta::assert_snapshot!(
        "backend_error_unsupported",
        BackendError::Unsupported {
            capability: Capability::Replay,
        }
        .to_string()
    );
    insta::assert_snapshot!(
        "backend_error_not_installed",
        BackendError::NotInstalled {
            reason: NotInstalledReason::MissingProgram,
        }
        .to_string()
    );
    insta::assert_snapshot!(
        "backend_error_invalid_request",
        BackendError::InvalidRequest {
            reason: InvalidRequestReason::RelativeProgram,
        }
        .to_string()
    );
    insta::assert_snapshot!(
        "backend_error_unsupported_host",
        BackendError::UnsupportedHost {
            host: HostTarget::new("arm64-macos"),
        }
        .to_string()
    );
    insta::assert_snapshot!(
        "backend_error_unexpected_output",
        BackendError::UnexpectedOutput {
            reason: OutputReason::Unrecognized,
        }
        .to_string()
    );
    insta::assert_snapshot!(
        "backend_error_command",
        BackendError::Command(Box::new(CommandError::CancelledBeforeStart)).to_string()
    );
}
