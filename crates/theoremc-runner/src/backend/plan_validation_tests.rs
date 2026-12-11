//! Run-plan validation cases for `validate.rs`.

use rstest::rstest;

use super::{BackendError, InvalidRequestReason, RunPlan, validate_run_plan};
use crate::{CommandSpec, OverflowPolicy, StreamLimit};

/// Build a run plan over one command.
fn plan(spec: CommandSpec) -> RunPlan {
    RunPlan::new(spec)
}

#[test]
fn an_absolute_utf8_command_passes() {
    let spec = CommandSpec::new("/opt/fake/bin/fake", ["--version"], "/tmp");
    assert!(
        validate_run_plan(&plan(spec)).is_ok(),
        "an absolute UTF-8 command must pass"
    );
}

#[rstest]
#[case::relative_program(
    CommandSpec::new("fake", ["--version"], "/tmp"),
    InvalidRequestReason::RelativeProgram
)]
#[case::over_the_ceiling(
    CommandSpec::new("/opt/fake/bin/fake", ["--version"], "/tmp")
        .with_stderr(StreamLimit::truncate(crate::MAX_RETAINED_BYTES + 1)),
    InvalidRequestReason::LimitExceeded
)]
#[case::malformed_bookend_pair(
    CommandSpec::new("/opt/fake/bin/fake", ["--version"], "/tmp").with_stdout(StreamLimit {
        bytes: 4,
        policy: OverflowPolicy::Bookend { head_bytes: 8 },
    }),
    InvalidRequestReason::LimitExceeded
)]
fn invalid_commands_are_rejected(#[case] spec: CommandSpec, #[case] reason: InvalidRequestReason) {
    assert!(
        matches!(
            validate_run_plan(&plan(spec)),
            Err(BackendError::InvalidRequest { reason: actual }) if actual == reason
        ),
        "the command must be rejected with {reason:?}"
    );
}

#[cfg(unix)]
#[test]
fn a_non_utf8_program_is_rejected() {
    use std::{ffi::OsString, os::unix::ffi::OsStringExt};

    let program = std::path::PathBuf::from(OsString::from_vec(vec![0xff, 0xfe]));
    let spec = CommandSpec::new(program, Vec::<String>::new(), "/tmp");
    assert!(
        matches!(
            validate_run_plan(&plan(spec)),
            Err(BackendError::InvalidRequest {
                reason: InvalidRequestReason::NonUtf8Program
            })
        ),
        "a non-UTF-8 program must be rejected"
    );
}

#[cfg(unix)]
#[test]
fn a_non_utf8_argument_is_rejected() {
    use std::{ffi::OsString, os::unix::ffi::OsStringExt};

    let mut spec = CommandSpec::new("/opt/fake/bin/fake", Vec::<OsString>::new(), "/tmp");
    spec.argv.push(OsString::from_vec(vec![0xff, 0xfe]));
    assert!(
        matches!(
            validate_run_plan(&plan(spec)),
            Err(BackendError::InvalidRequest {
                reason: InvalidRequestReason::NonUtf8Argument
            })
        ),
        "a non-UTF-8 argument must be rejected"
    );
}
