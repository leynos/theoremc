//! Telemetry tests for the `process.run` span.
//!
//! The tests install a recording layer through
//! `tracing::subscriber::with_default`, so no global subscriber is created.
//! They assert that the span carries bounded operational fields and none of
//! the values that must never leave the process, such as paths or command
//! text.

#![cfg(unix)]

use std::{
    collections::BTreeMap,
    fmt,
    sync::{Arc, Mutex},
    time::Duration,
};

use pretty_assertions::assert_eq;
use tracing::Subscriber;
use tracing::field::{Field, Visit};
use tracing::span::{Attributes, Id};
use tracing_subscriber::layer::{Context, Layer, SubscriberExt};
use tracing_subscriber::registry;
use tracing_subscriber::registry::LookupSpan;

use crate::{CommandRequest, CommandRunner, CommandSpec, SystemCommandRunner};

/// One recorded span's name and fields.
#[derive(Debug, Clone, Default)]
pub(crate) struct Recorded {
    id: u64,
    pub(crate) name: String,
    pub(crate) fields: BTreeMap<String, String>,
}

/// A layer that records every new span.
#[derive(Clone, Default)]
pub(crate) struct RecordingLayer {
    spans: Arc<Mutex<Vec<Recorded>>>,
}

impl RecordingLayer {
    /// Take the recorded spans.
    pub(crate) fn take(&self) -> Vec<Recorded> {
        let mut spans = self
            .spans
            .lock()
            .expect("the recorder lock must not be poisoned");
        std::mem::take(&mut *spans)
    }
}

impl<S> Layer<S> for RecordingLayer
where
    S: Subscriber + for<'lookup> LookupSpan<'lookup>,
{
    fn on_new_span(&self, attributes: &Attributes<'_>, id: &Id, _context: Context<'_, S>) {
        let mut visitor = FieldVisitor::default();
        attributes.record(&mut visitor);
        let mut spans = self
            .spans
            .lock()
            .expect("the recorder lock must not be poisoned");
        spans.push(Recorded {
            id: id.into_u64(),
            name: attributes.metadata().name().to_owned(),
            fields: visitor.fields,
        });
    }

    fn on_record(&self, id: &Id, values: &tracing::span::Record<'_>, _context: Context<'_, S>) {
        let mut spans = self
            .spans
            .lock()
            .expect("the recorder lock must not be poisoned");
        if let Some(recorded) = spans
            .iter_mut()
            .find(|recorded| recorded.id == id.into_u64())
        {
            values.record(&mut MergeVisitor {
                fields: &mut recorded.fields,
            });
        }
    }
}

/// Collect field values as text.
#[derive(Debug, Default)]
struct FieldVisitor {
    fields: BTreeMap<String, String>,
}

impl Visit for FieldVisitor {
    fn record_debug(&mut self, field: &Field, value: &dyn fmt::Debug) {
        self.fields
            .insert(field.name().to_owned(), format!("{value:?}"));
    }

    fn record_str(&mut self, field: &Field, value: &str) {
        self.fields
            .insert(field.name().to_owned(), value.to_owned());
    }

    fn record_i64(&mut self, field: &Field, value: i64) {
        self.fields
            .insert(field.name().to_owned(), value.to_string());
    }

    fn record_u64(&mut self, field: &Field, value: u64) {
        self.fields
            .insert(field.name().to_owned(), value.to_string());
    }

    fn record_bool(&mut self, field: &Field, value: bool) {
        self.fields
            .insert(field.name().to_owned(), value.to_string());
    }
}

/// Merge later `record` calls into an existing span's fields.
struct MergeVisitor<'a> {
    /// The fields being completed.
    fields: &'a mut BTreeMap<String, String>,
}

impl Visit for MergeVisitor<'_> {
    fn record_debug(&mut self, field: &Field, value: &dyn fmt::Debug) {
        self.fields
            .insert(field.name().to_owned(), format!("{value:?}"));
    }

    fn record_str(&mut self, field: &Field, value: &str) {
        self.fields
            .insert(field.name().to_owned(), value.to_owned());
    }

    fn record_u64(&mut self, field: &Field, value: u64) {
        self.fields
            .insert(field.name().to_owned(), value.to_string());
    }

    fn record_i64(&mut self, field: &Field, value: i64) {
        self.fields
            .insert(field.name().to_owned(), value.to_string());
    }

    fn record_bool(&mut self, field: &Field, value: bool) {
        self.fields
            .insert(field.name().to_owned(), value.to_string());
    }
}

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
