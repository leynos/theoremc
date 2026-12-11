//! Secrecy tests for protected values and the types that carry them.
//!
//! Every rendering a caller can reach is checked against the secret bytes, and
//! a negative control proves that the check would notice an unredacted
//! rendering. Snapshots pin the redacted shapes so a later derive cannot
//! quietly change them.

#[cfg(feature = "test-support")]
use std::time::Duration;

use proptest::prelude::*;
use proptest::test_runner::TestCaseError;
use tracing_subscriber::prelude::*;

use crate::telemetry_test_support::RecordingLayer;
use crate::{
    BindingFault, CancellationSignal, CommandError, CommandRequest, CommandRunner, CommandSpec,
    DeliveryMode, ProtectedInputChannel, ProtectedInputDeclaration, ProtectedInputName,
    ProtectedInputRef, ProtectedValue, SystemCommandRunner,
};

#[cfg(feature = "test-support")]
use crate::test_support::ScriptedCommandRunner;
#[cfg(feature = "test-support")]
use crate::{CapturedStream, CommandOutput, ProcessExit};

/// Build the declaration every case uses.
fn declaration() -> ProtectedInputDeclaration {
    ProtectedInputDeclaration::new(
        ProtectedInputName::new("token"),
        ProtectedInputRef::new(1),
        DeliveryMode::Stdin,
    )
}

/// Build a spec declaring the protected input.
fn spec_declaring_token() -> CommandSpec {
    CommandSpec::new("true", Vec::<String>::new(), "/tmp").with_protected_input(declaration())
}

/// Run one protected request through the scripted double and render its records.
#[cfg(feature = "test-support")]
fn scripted_renders(request: &CommandRequest<'_>) -> Vec<String> {
    let empty = || CapturedStream::new(Vec::new(), 0, 16);
    let runner = ScriptedCommandRunner::new();
    runner.expect(CommandOutput::new(
        ProcessExit::Code(0),
        empty(),
        empty(),
        Duration::ZERO,
    ));
    runner
        .run(request)
        .expect("the scripted runner must accept the request");
    runner
        .recorded()
        .iter()
        .map(|record| format!("{record:?}"))
        .collect()
}

/// The companion command every platform can start.
#[cfg(not(windows))]
fn companion_spec() -> CommandSpec {
    CommandSpec::new("/bin/true", Vec::<String>::new(), "/")
}

/// The companion command every platform can start.
#[cfg(windows)]
fn companion_spec() -> CommandSpec {
    CommandSpec::new(r"C:\Windows\System32\cmd.exe", ["/C", "exit", "0"], r"C:\")
}

/// Capture the process-run span fields of one unprotected companion run.
fn captured_span_fields() -> (Vec<String>, bool) {
    let layer = RecordingLayer::default();
    let subscriber = tracing_subscriber::registry().with(layer.clone());
    let companion = companion_spec();
    let outcome = tracing::subscriber::with_default(subscriber, || {
        SystemCommandRunner.run(&CommandRequest::new(&companion))
    });
    outcome.expect("the unprotected companion must run");
    let spans = layer.take();
    let fields = spans
        .iter()
        .flat_map(|span| {
            span.fields
                .iter()
                .map(|(name, value)| format!("{name}={value}"))
        })
        .collect();
    (fields, !spans.is_empty())
}

/// Render one error and return its text.
fn missing_error_text() -> String {
    let spec = spec_declaring_token();
    let channel = ProtectedInputChannel::new();
    let request = CommandRequest::new(&spec).with_inputs(&channel);
    match request.validate() {
        Err(error) => error.to_string(),
        Ok(_) => panic!("an empty channel must not validate"),
    }
}

/// Whether a rendering carries the secret.
fn leaks(rendering: &str, needle: &str) -> bool {
    rendering.contains(needle)
}

/// Build every rendering a secret reaches and check none carries the needle.
fn assert_secret_absent(secret: Vec<u8>, needle: &str) -> Result<(), TestCaseError> {
    let value = ProtectedValue::new(secret);
    let value_rendering = format!("{value:?}");
    let mut channel = ProtectedInputChannel::new();
    channel
        .insert(ProtectedInputRef::new(1), value)
        .expect("the first insert must succeed");
    let spec = spec_declaring_token();
    let request = CommandRequest::new(&spec).with_inputs(&channel);
    let signal = CancellationSignal::new();
    let error = missing_error_text();
    let protected_layer = RecordingLayer::default();
    let protected_subscriber = tracing_subscriber::registry().with(protected_layer.clone());
    let refusal = tracing::subscriber::with_default(protected_subscriber, || {
        SystemCommandRunner.run(&request)
    })
    .expect_err("production refuses protected delivery");
    let protected_spans = protected_layer.take();
    #[cfg(feature = "test-support")]
    let records = scripted_renders(&request);
    #[cfg(not(feature = "test-support"))]
    let records: Vec<String> = Vec::new();
    let (span_fields, spans_captured) = captured_span_fields();

    for (label, rendering) in [
        ("value", value_rendering),
        ("declaration", format!("{:?}", declaration())),
        ("channel", format!("{channel:?}")),
        ("request", format!("{request:?}")),
        ("signal", format!("{signal:?}")),
        ("error", error),
        ("refusal", refusal.to_string()),
    ] {
        prop_assert!(
            !leaks(&rendering, needle),
            "the {label} rendering leaked the protected bytes: {rendering}"
        );
    }
    for (index, record) in records.iter().enumerate() {
        prop_assert!(
            !leaks(record, needle),
            "scripted record {index} leaked the protected bytes: {record}"
        );
    }
    prop_assert!(
        protected_spans.is_empty(),
        "a refused protected request must create no process span"
    );
    prop_assert!(
        spans_captured,
        "the recorder must capture the companion run's span"
    );
    for field in &span_fields {
        prop_assert!(
            !leaks(field, needle),
            "a captured span field leaked the protected bytes: {field}"
        );
    }
    prop_assert!(
        matches!(refusal, CommandError::ProtectedDeliveryUnavailable { .. }),
        "production must refuse protected delivery before any span"
    );
    Ok(())
}

proptest! {
    #[test]
    fn protected_bytes_never_render(secret in proptest::collection::vec(any::<u8>(), 16..=16)) {
        let needle = format!("{secret:?}");
        assert_secret_absent(secret, &needle)?;
    }

    #[test]
    fn protected_utf8_nonces_never_render(nonce in "[A-Za-z0-9-]{16}") {
        assert_secret_absent(nonce.as_bytes().to_vec(), &nonce)?;
    }
}

#[test]
fn the_redaction_check_detects_an_unredacted_rendering() {
    // Negative control: a type that derives `Debug` over the same bytes does
    // expose them, so the property's needle is meaningful.
    #[derive(Debug)]
    struct Unredacted {
        /// The bytes a careless derive would print.
        bytes: Vec<u8>,
    }

    let secret = b"THEOREMC-PROTECTED-NONCE".to_vec();
    let needle = format!("{secret:?}");
    let control = Unredacted { bytes: secret };
    let unredacted = format!("{control:?}");

    assert_eq!(
        control.bytes.len(),
        24,
        "the control retains the bytes it renders"
    );
    assert!(
        unredacted.contains(&needle),
        "the negative control must expose the needle"
    );
}

#[test]
fn the_redaction_check_detects_a_string_secret() {
    // A string-form secret must be caught by the same containment check the
    // property uses; otherwise a rendering that prints text rather than a byte
    // vector could pass unnoticed.
    let secret = "THEOREMC-PROTECTED-STRING-NONCE";
    let unredacted = format!("ProtectedValue {{ bytes: \"{secret}\" }}");
    assert!(
        leaks(&unredacted, secret),
        "the shared check must detect an unredacted string rendering"
    );
    let redacted = format!("{:?}", ProtectedValue::new(secret.as_bytes().to_vec()));
    assert!(
        !leaks(&redacted, secret),
        "the redacted value must not carry the string form either"
    );
}

#[test]
fn protected_value_debug_is_redacted() {
    let value = ProtectedValue::new(b"secret".to_vec());
    assert_eq!(
        format!("{value:?}"),
        "ProtectedValue { bytes: \"<redacted>\" }",
        "the value's Debug output must never carry its bytes"
    );
}

#[test]
fn the_channel_debug_reports_only_its_size() {
    let mut channel = ProtectedInputChannel::new();
    channel
        .insert(
            ProtectedInputRef::new(1),
            ProtectedValue::new(vec![1, 2, 3]),
        )
        .expect("the first insert must succeed");
    assert_eq!(
        format!("{channel:?}"),
        "ProtectedInputChannel { inputs: 1 }",
        "the channel must render its size, never its values"
    );
}

#[test]
fn a_protected_request_renders_without_its_values() {
    let mut channel = ProtectedInputChannel::new();
    channel
        .insert(
            ProtectedInputRef::new(1),
            ProtectedValue::new(b"THEOREMC-PROTECTED-NONCE".to_vec()),
        )
        .expect("the first insert must succeed");
    let spec = spec_declaring_token();
    let request = CommandRequest::new(&spec).with_inputs(&channel);
    insta::assert_snapshot!(format!("{request:?}"));
}

#[test]
fn new_command_error_displays_are_stable() {
    insta::assert_snapshot!(
        CommandError::ProtectedInput(BindingFault::Missing {
            name: ProtectedInputName::new("token"),
        })
        .to_string()
    );
    insta::assert_snapshot!(
        CommandError::ProtectedInput(BindingFault::DuplicateDeclared {
            name: ProtectedInputName::new("token"),
        })
        .to_string()
    );
    insta::assert_snapshot!(
        CommandError::ProtectedInput(BindingFault::Extra { position: 2 }).to_string()
    );
    insta::assert_snapshot!(
        CommandError::UnsupportedDelivery {
            name: ProtectedInputName::new("token"),
        }
        .to_string()
    );
    insta::assert_snapshot!(
        CommandError::ProtectedDeliveryUnavailable {
            name: ProtectedInputName::new("token"),
        }
        .to_string()
    );
    insta::assert_snapshot!(CommandError::CancelledBeforeStart.to_string());
}
