//! Secrecy tests for protected values and the types that carry them.
//!
//! Every rendering a caller can reach is checked against the secret bytes, and
//! a negative control proves that the check would notice an unredacted
//! rendering. Snapshots pin the redacted shapes so a later derive cannot
//! quietly change them.

use proptest::prelude::*;

use crate::{
    BindingFault, CancellationSignal, CommandError, CommandRequest, CommandSpec, DeliveryMode,
    ProtectedInputChannel, ProtectedInputDeclaration, ProtectedInputName, ProtectedInputRef,
    ProtectedValue,
};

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

proptest! {
    #[test]
    fn protected_bytes_never_render(secret in proptest::collection::vec(any::<u8>(), 16..=16)) {
        let needle = format!("{secret:?}");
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

        for (label, rendering) in [
            ("value", value_rendering),
            ("declaration", format!("{:?}", declaration())),
            ("channel", format!("{channel:?}")),
            ("request", format!("{request:?}")),
            ("signal", format!("{signal:?}")),
            ("error", error),
        ] {
            prop_assert!(
                !rendering.contains(&needle),
                "the {label} rendering leaked the protected bytes: {rendering}"
            );
        }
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
