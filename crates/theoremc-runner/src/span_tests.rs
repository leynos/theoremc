//! Telemetry tests for the `process.run` span.
//!
//! The tests install a recording layer through
//! `tracing::subscriber::with_default`, so no global subscriber is created.
//! They assert that the span carries bounded operational fields and none of
//! the values that must never leave the process, such as paths or command
//! text.

#![cfg(unix)]

use std::time::Duration;

use pretty_assertions::assert_eq;
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::registry;

use crate::telemetry_test_support::{Recorded, RecordingLayer};
use crate::{CommandRequest, CommandRunner, CommandSpec, SystemCommandRunner};

/// Run one command with the recording layer installed.
fn record(script: &str) -> (Vec<Recorded>, Result<(), String>) {
    let layer = RecordingLayer::default();
    let subscriber = registry().with(layer.clone());
    let spec =
        CommandSpec::new("/bin/sh", ["-c", script], "/tmp").with_deadline(Duration::from_secs(5));
    let result = tracing::subscriber::with_default(subscriber, || {
        SystemCommandRunner.run(&CommandRequest::new(&spec))
    });
    let outcome = result.map(|_| ()).map_err(|error| error.to_string());
    (layer.take(), outcome)
}

#[test]
fn a_successful_run_records_the_bounded_process_span() {
    let (spans, outcome) = record("printf hello");
    outcome.expect("printf must succeed");
    let span = spans
        .iter()
        .find(|span| span.name == "process.run")
        .expect("the process.run span must be recorded");

    for field in [
        "program",
        "exit_code",
        "elapsed_ms",
        "stdout_bytes",
        "stderr_truncated",
        "outcome",
    ] {
        assert!(
            span.fields.contains_key(field),
            "the span must record {field}: {:?}",
            span.fields
        );
    }
    assert_eq!(span.fields.get("program").map(String::as_str), Some("sh"));
    assert_eq!(span.fields.get("outcome").map(String::as_str), Some("ok"));
    assert_eq!(
        span.fields.get("stdout_bytes").map(String::as_str),
        Some("5")
    );
}

#[test]
fn a_failed_run_records_its_outcome() {
    let layer = RecordingLayer::default();
    let subscriber = registry().with(layer.clone());
    let spec = CommandSpec::new("/nonexistent/theoremc-test-binary", ["--help"], "/tmp");
    let result = tracing::subscriber::with_default(subscriber, || {
        SystemCommandRunner.run(&CommandRequest::new(&spec))
    });
    result.expect_err("the program does not exist");
    let spans = layer.take();
    let span = spans
        .iter()
        .find(|span| span.name == "process.run")
        .expect("the process.run span must be recorded");

    assert_eq!(
        span.fields.get("outcome").map(String::as_str),
        Some("spawn")
    );
    assert_eq!(span.fields.get("exit_code").map(String::as_str), Some("-1"));
}

#[test]
fn the_span_never_contains_paths_or_command_text() {
    let (spans, outcome) = record("printf secret-command-text");
    outcome.expect("printf must succeed");
    let span = spans
        .iter()
        .find(|span| span.name == "process.run")
        .expect("the process.run span must be recorded");

    let rendered = span
        .fields
        .iter()
        .map(|(key, value)| format!("{key}={value}"))
        .collect::<Vec<_>>()
        .join(",");
    for forbidden in ["/bin/sh", "/tmp", "secret-command-text"] {
        assert!(
            !rendered.contains(forbidden),
            "the span must not contain {forbidden}: {rendered}"
        );
    }
}
