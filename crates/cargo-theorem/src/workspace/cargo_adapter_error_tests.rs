//! Error-mapping tests for the `cargo metadata` adapter.
//!
//! These live in a child module so the parent test module stays inside the
//! 400-line limit.

use std::time::Duration;

use ortho_config::MapEnv;
use pretty_assertions::assert_eq;
use rstest::rstest;
use theoremc_runner::{CapturedStream, CommandOutput, ProcessExit};

use crate::diagnostic::DiagnosticCode;
use crate::workspace::error::MetadataError;

use super::{NON_UTF8, Script, ScriptError, VIRTUAL, discover, load_with, metadata_output, output};

#[test]
fn non_utf8_stdout_is_metadata_invalid() {
    let (result, _) = load_with(
        Script::Output(output(ProcessExit::Code(0), NON_UTF8, b"")),
        &discover(),
        &MapEnv::new(),
    );
    let error = result.expect_err("the document is not UTF-8");

    assert!(
        matches!(
            error,
            MetadataError::CargoMetadataInvalid {
                reason: ref text
            } if text.contains("UTF-8")
        ),
        "unexpected error: {error:?}"
    );
}

#[test]
fn a_non_zero_exit_keeps_the_stderr_excerpt_and_exit_code() {
    let stderr = vec![b'e'; 5000];
    let (result, _) = load_with(
        Script::Output(output(ProcessExit::Code(101), b"", &stderr)),
        &discover(),
        &MapEnv::new(),
    );
    let error = result.expect_err("a non-zero exit is a project-state failure");

    let MetadataError::WorkspaceMetadataFailed(failure) = &error else {
        panic!("unexpected error: {error:?}");
    };
    assert_eq!(failure.exit_code, 101);
    assert_eq!(failure.stderr_excerpt.len(), 4096);
    assert!(!failure.stderr_truncated);
    let diagnostic = error.diagnostic();
    assert_eq!(diagnostic.code, DiagnosticCode::WorkspaceMetadataFailed);
    assert_eq!(
        diagnostic.arguments.get("cargo_exit_code"),
        Some(&serde_json::json!(101))
    );
}

#[test]
fn a_signalled_cargo_is_terminated() {
    let (result, _) = load_with(
        Script::Output(output(ProcessExit::Signal(9), b"", b"")),
        &discover(),
        &MapEnv::new(),
    );
    let error = result.expect_err("a signalled child has no result");

    assert!(
        matches!(error, MetadataError::CargoTerminated { signal: 9 }),
        "unexpected error: {error:?}"
    );
}

#[rstest]
#[case::spawn(ScriptError::Spawn, DiagnosticCode::CargoUnavailable)]
#[case::timed_out(ScriptError::TimedOut, DiagnosticCode::CargoTimedOut)]
#[case::stdout_limit(ScriptError::StdoutLimit, DiagnosticCode::CargoOutputLimit)]
#[case::streams_held_open(ScriptError::StreamsHeldOpen, DiagnosticCode::CargoTimedOut)]
#[case::io(ScriptError::Io, DiagnosticCode::CargoUnavailable)]
fn runner_failures_map_to_their_diagnostic_codes(
    #[case] script: ScriptError,
    #[case] expected: DiagnosticCode,
) {
    let (result, _) = load_with(Script::Fails(script), &discover(), &MapEnv::new());
    let error = result.expect_err("the scripted run fails");

    assert_eq!(
        error.diagnostic().code,
        expected,
        "unexpected mapping for {script:?}"
    );
}

#[test]
fn stderr_truncation_facts_are_kept_on_the_load() {
    let mut output = metadata_output(VIRTUAL);
    output.stderr = CapturedStream::new(vec![b'x'; 64], 70_000, 64);
    assert!(output.stderr.truncated, "the fixture must be truncated");

    let (result, _) = load_with(Script::Output(output), &discover(), &MapEnv::new());
    let load = result.expect("the fixture document is valid");

    assert!(load.stderr_truncated, "the load must report truncation");
    assert_eq!(load.stderr_bytes_seen, 70_000);
}

#[test]
fn a_truncated_stderr_excerpt_keeps_the_final_marker() {
    let marker = b"final-error-marker";
    let mut tail = vec![b'x'; 64 * 1024 - marker.len()];
    tail.extend_from_slice(marker);
    let output = CommandOutput::new(
        ProcessExit::Code(101),
        CapturedStream::new(Vec::new(), 0, 16 * 1024 * 1024),
        CapturedStream::new(tail, 200_000, 64 * 1024),
        Duration::from_millis(1),
    );

    let (result, _) = load_with(Script::Output(output), &discover(), &MapEnv::new());
    let error = result.expect_err("a non-zero exit is a project-state failure");
    let MetadataError::WorkspaceMetadataFailed(failure) = &error else {
        panic!("unexpected error: {error:?}");
    };

    assert!(
        failure.stderr_truncated,
        "the stream must report truncation"
    );
    assert!(
        failure.stderr_excerpt.contains("final-error-marker"),
        "the excerpt must keep the end of the retained tail"
    );
}

#[test]
fn a_cleanup_failure_keeps_the_unavailable_code_and_its_context() {
    let (result, _) = load_with(
        Script::Fails(ScriptError::Cleanup),
        &discover(),
        &MapEnv::new(),
    );
    let error = result.expect_err("the scripted run cannot be cleaned up");

    assert_eq!(
        error.diagnostic().code,
        DiagnosticCode::CargoUnavailable,
        "cleanup failures keep the external-tool code"
    );
    assert!(
        error.to_string().contains("clean up"),
        "the message must say cleanup failed: {error}"
    );
}
