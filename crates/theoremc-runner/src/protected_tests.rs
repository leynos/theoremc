//! Tests for protected input names, values, and the binding channel.

use super::{
    ChannelError, ProtectedInputChannel, ProtectedInputName, ProtectedInputRef, ProtectedValue,
};

#[test]
fn a_protected_input_name_exposes_its_text() {
    let name = ProtectedInputName::new("token");
    let from = ProtectedInputName::from("token");
    let as_ref: &str = name.as_ref();
    assert_eq!(name.as_str(), "token", "as_str must return the name's text");
    assert_eq!(name.to_string(), "token", "Display must render the name");
    assert_eq!(
        format!("{name}"),
        "token",
        "formatting must render the name"
    );
    assert_eq!(from, name, "From<&str> must build the same name");
    assert_eq!(as_ref, "token", "AsRef<str> must return the name's text");
}

#[test]
fn a_protected_value_reports_its_byte_length() {
    let empty = ProtectedValue::new(Vec::new());
    assert_eq!(empty.len(), 0, "an empty value must report no bytes");
    assert!(empty.is_empty(), "an empty value must report emptiness");

    let populated = ProtectedValue::new(b"secret".to_vec());
    assert_eq!(
        populated.len(),
        6,
        "a populated value must report its byte length"
    );
    assert!(
        !populated.is_empty(),
        "a populated value must not report emptiness"
    );
}

#[test]
fn a_new_channel_is_empty() {
    let channel = ProtectedInputChannel::new();
    assert_eq!(channel.len(), 0, "a new channel must hold no value");
    assert!(channel.is_empty(), "a new channel must report emptiness");
    assert_eq!(
        channel.keys().count(),
        0,
        "a new channel must bind no reference"
    );
}

#[test]
fn keys_are_returned_in_reference_order() {
    let mut channel = ProtectedInputChannel::new();
    for token in [3_u64, 1, 2] {
        channel
            .insert(ProtectedInputRef::new(token), ProtectedValue::new(vec![0]))
            .expect("a distinct reference must bind");
    }
    assert_eq!(channel.len(), 3, "each insert must add one binding");
    assert!(!channel.is_empty(), "a populated channel must not be empty");
    assert_eq!(
        channel.keys().collect::<Vec<_>>(),
        vec![
            ProtectedInputRef::new(1),
            ProtectedInputRef::new(2),
            ProtectedInputRef::new(3),
        ],
        "keys must follow the reference's numeric order"
    );
}

#[test]
fn a_duplicate_reference_is_rejected_and_keeps_the_first_binding() {
    let mut channel = ProtectedInputChannel::new();
    let input_ref = ProtectedInputRef::new(7);
    channel
        .insert(input_ref, ProtectedValue::new(vec![1, 2, 3]))
        .expect("the first insert must succeed");

    let error = channel
        .insert(input_ref, ProtectedValue::new(vec![4]))
        .expect_err("a repeated reference must be rejected");
    assert_eq!(
        error,
        ChannelError::DuplicateReference { input_ref },
        "the error must name the repeated reference"
    );
    let text = error.to_string();
    assert!(
        text.contains("already bound"),
        "the error text must explain the rejection: {text}"
    );
    assert!(
        text.contains('7'),
        "the error text must name the repeated reference: {text}"
    );
    assert_eq!(
        channel.len(),
        1,
        "the rejected insert must not add a binding"
    );
    assert_eq!(
        channel.keys().collect::<Vec<_>>(),
        vec![input_ref],
        "the first binding must remain the only binding"
    );
    assert_eq!(
        channel
            .values
            .get(&input_ref)
            .map(|value| value.bytes.as_slice()),
        Some([1, 2, 3].as_slice()),
        "the rejected insert must retain the original value"
    );
}

#[test]
fn the_channel_debug_reports_its_size_after_two_inserts() {
    let mut channel = ProtectedInputChannel::new();
    channel
        .insert(ProtectedInputRef::new(1), ProtectedValue::new(vec![1]))
        .expect("the first insert must succeed");
    channel
        .insert(ProtectedInputRef::new(2), ProtectedValue::new(vec![2]))
        .expect("the second insert must succeed");
    assert_eq!(
        format!("{channel:?}"),
        "ProtectedInputChannel { inputs: 2 }",
        "the channel must render its size, never its values"
    );
}
