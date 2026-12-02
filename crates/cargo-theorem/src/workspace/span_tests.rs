//! Telemetry tests for the `project.resolve` span.
//!
//! A scoped recording subscriber observes the span created by
//! `resolve_selection`. The span must carry counts and kinds only: no paths,
//! no specifications, and no raw stderr.

use std::{
    collections::BTreeMap,
    fmt,
    sync::{Arc, Mutex},
    time::Duration,
};

use anyhow::{Result, ensure};
use camino::Utf8PathBuf;
use ortho_config::MapEnv;
use pretty_assertions::assert_eq;
use theoremc_runner::{CapturedStream, CommandOutput, CommandRequest, CommandRunner, ProcessExit};
use tracing::Subscriber;
use tracing::field::{Field, Visit};
use tracing::span::{Attributes, Id};
use tracing_subscriber::layer::{Context, Layer, SubscriberExt};
use tracing_subscriber::registry;
use tracing_subscriber::registry::LookupSpan;

use super::cargo_adapter::{CargoMetadataSource, CargoProgram};
use super::{ManifestAnchor, ResolutionInput, SelectionRequest, resolve_selection};

/// A recorded span's identity and fields.
#[derive(Debug, Clone, Default)]
struct Recorded {
    /// The span's runtime identifier.
    id: u64,
    /// The span's name.
    name: String,
    /// Fields recorded at creation and completion.
    fields: BTreeMap<String, String>,
}

/// A layer that records every new span.
#[derive(Clone, Default)]
struct RecordingLayer {
    /// Recorded spans in creation order.
    spans: Arc<Mutex<Vec<Recorded>>>,
}

impl RecordingLayer {
    /// Take the recorded spans.
    fn take(&self) -> Vec<Recorded> {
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
    /// Recorded values keyed by field name.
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

/// A runner that returns one scripted output.
struct FixtureRunner {
    /// The output every run returns.
    output: CommandOutput,
}

impl CommandRunner for FixtureRunner {
    fn run(
        &self,
        _request: &CommandRequest<'_>,
    ) -> Result<CommandOutput, theoremc_runner::CommandError> {
        Ok(self.output.clone())
    }
}

/// The virtual-workspace metadata document.
const VIRTUAL: &str = include_str!("../../tests/data/metadata/virtual_workspace.json");

/// Build a captured stream for a fixture.
fn stream(bytes: &[u8], limit: u64) -> CapturedStream {
    CapturedStream::new(
        bytes.to_vec(),
        u64::try_from(bytes.len()).expect("the length fits in u64"),
        limit,
    )
}

/// Run one resolution under the recording layer.
fn record(output: CommandOutput) -> Result<Vec<Recorded>> {
    let layer = RecordingLayer::default();
    let subscriber = registry().with(layer.clone());
    let source = CargoMetadataSource::new(
        FixtureRunner { output },
        CargoProgram::from_env(&MapEnv::new()),
    );
    let input = ResolutionInput::new(
        ManifestAnchor::Discover {
            start_dir: Utf8PathBuf::from("/secret/project"),
        },
        SelectionRequest::Default,
    );

    let result =
        tracing::subscriber::with_default(subscriber, || resolve_selection(&source, &input));
    let spans = layer.take();
    result?;
    Ok(spans)
}

/// Find the `project.resolve` span.
fn resolve_span(spans: &[Recorded]) -> Result<&BTreeMap<String, String>> {
    spans
        .iter()
        .find(|recorded| recorded.name == "project.resolve")
        .map(|recorded| &recorded.fields)
        .ok_or_else(|| anyhow::anyhow!("the project.resolve span must be recorded"))
}

#[test]
fn a_successful_resolution_records_counts_and_outcome() -> Result<()> {
    let output = CommandOutput::new(
        ProcessExit::Code(0),
        stream(VIRTUAL.as_bytes(), 16 * 1024 * 1024),
        stream(b"", 64 * 1024),
        Duration::from_millis(1),
    );
    let spans = record(output)?;
    let fields = resolve_span(&spans)?;

    assert_eq!(fields.get("anchor").map(String::as_str), Some("discover"));
    assert_eq!(fields.get("request").map(String::as_str), Some("default"));
    assert_eq!(fields.get("members").map(String::as_str), Some("4"));
    assert_eq!(fields.get("selected").map(String::as_str), Some("2"));
    assert_eq!(fields.get("outcome").map(String::as_str), Some("ok"));
    ensure!(
        fields
            .get("elapsed_ms")
            .is_some_and(|value| value.parse::<u64>().is_ok()),
        "the span must record a numeric elapsed_ms: {fields:?}"
    );
    Ok(())
}

#[test]
fn a_failed_resolution_records_its_diagnostic_code() -> Result<()> {
    let output = CommandOutput::new(
        ProcessExit::Code(101),
        stream(b"", 16 * 1024 * 1024),
        stream(b"error: bad manifest", 64 * 1024),
        Duration::from_millis(1),
    );
    let layer = RecordingLayer::default();
    let subscriber = registry().with(layer.clone());
    let source = CargoMetadataSource::new(
        FixtureRunner { output },
        CargoProgram::from_env(&MapEnv::new()),
    );
    let input = ResolutionInput::new(
        ManifestAnchor::Discover {
            start_dir: Utf8PathBuf::from("/secret/project"),
        },
        SelectionRequest::Default,
    );
    let result =
        tracing::subscriber::with_default(subscriber, || resolve_selection(&source, &input));
    let spans = layer.take();

    ensure!(result.is_err(), "the fixture run must fail");
    let fields = resolve_span(&spans)?;
    assert_eq!(
        fields.get("outcome").map(String::as_str),
        Some("workspace.metadata_failed")
    );
    assert_eq!(fields.get("members").map(String::as_str), Some("0"));
    assert_eq!(fields.get("selected").map(String::as_str), Some("0"));
    Ok(())
}

#[test]
fn the_span_never_contains_paths_specs_or_stderr() -> Result<()> {
    let output = CommandOutput::new(
        ProcessExit::Code(0),
        stream(VIRTUAL.as_bytes(), 16 * 1024 * 1024),
        stream(b"warning: secret stderr text", 64 * 1024),
        Duration::from_millis(1),
    );
    let spans = record(output)?;
    let fields = resolve_span(&spans)?;

    let rendered = fields
        .iter()
        .map(|(key, value)| format!("{key}={value}"))
        .collect::<Vec<_>>()
        .join(",");
    for forbidden in ["/secret/project", "app", "foo", "secret stderr text"] {
        ensure!(
            !rendered.contains(forbidden),
            "the span must not contain {forbidden}: {rendered}"
        );
    }
    Ok(())
}
