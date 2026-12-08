//! Platform-neutral span recording for secrecy and telemetry tests.
//!
//! The recorder installs a thread-local subscriber through
//! `tracing::subscriber::with_default`, so no global subscriber is created. It
//! is separate from the Unix-only telemetry tests so secrecy tests can compile
//! and run on every platform.

use std::{
    collections::BTreeMap,
    fmt,
    sync::{Arc, Mutex},
};

use tracing::Subscriber;
use tracing::field::{Field, Visit};
use tracing::span::{Attributes, Id};
use tracing_subscriber::layer::{Context, Layer};
use tracing_subscriber::registry::LookupSpan;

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

#[cfg(test)]
mod tests {
    //! Tests for the shared span recorder.

    use super::*;
    use tracing_subscriber::layer::SubscriberExt;

    #[test]
    fn the_recorder_captures_every_field_type_and_later_records() {
        let layer = RecordingLayer::default();
        let subscriber = tracing_subscriber::registry().with(layer.clone());
        tracing::subscriber::with_default(subscriber, || {
            let span = tracing::info_span!(
                "typed",
                text = "value",
                count = 7u64,
                signed = -3i64,
                flag = true,
                debug = ?Some(1)
            );
            span.in_scope(|| {
                span.record("text", "later");
                span.record("count", 8u64);
                span.record("signed", -9i64);
                span.record("flag", false);
                span.record("debug", tracing::field::debug(Some(2)));
            });
        });

        let spans = layer.take();
        assert_eq!(spans.len(), 1, "one span must be recorded");
        let fields = &spans.first().expect("the recorded span must exist").fields;
        assert_eq!(fields.get("text").map(String::as_str), Some("later"));
        assert_eq!(fields.get("count").map(String::as_str), Some("8"));
        assert_eq!(fields.get("signed").map(String::as_str), Some("-9"));
        assert_eq!(fields.get("flag").map(String::as_str), Some("false"));
        assert!(
            fields
                .get("debug")
                .is_some_and(|value| value.contains("Some(2)")),
            "the debug field must be merged"
        );
    }
}
