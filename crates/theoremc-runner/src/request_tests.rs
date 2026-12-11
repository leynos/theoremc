//! Validation tests for injected command requests.
//!
//! The cases pin the fault order, the one-standard-input rule, the
//! cancellation-before-start rule, and the production runner's interim refusal
//! of protected-input delivery.

use crate::{
    BindingFault, CancellationSignal, CommandError, CommandRequest, CommandRunner, CommandSpec,
    DeliveryMode, ProtectedInputChannel, ProtectedInputDeclaration, ProtectedInputName,
    ProtectedInputRef, ProtectedValue, SystemCommandRunner, ValidatedRequest,
};

/// Build one declaration under the standard-input delivery mode.
fn declaration(name: &str, token: u64) -> ProtectedInputDeclaration {
    ProtectedInputDeclaration::new(
        ProtectedInputName::new(name),
        ProtectedInputRef::new(token),
        DeliveryMode::Stdin,
    )
}

/// Build a specification that declares the named protected inputs.
fn spec_declaring(declarations: &[(&str, u64)]) -> CommandSpec {
    let mut spec = CommandSpec::new("/bin/sh", ["-c", "printf hello"], "/tmp");
    for (name, token) in declarations {
        spec = spec.with_protected_input(declaration(name, *token));
    }
    spec
}

/// Build a channel with the supplied values.
fn build_channel(values: &[(u64, &[u8])]) -> ProtectedInputChannel {
    let mut channel = ProtectedInputChannel::new();
    for (token, bytes) in values {
        channel
            .insert(
                ProtectedInputRef::new(*token),
                ProtectedValue::new(bytes.to_vec()),
            )
            .expect("the fixture channel must accept one value per reference");
    }
    channel
}

/// Validate a request against its channel.
fn rejection<'a>(
    spec: &'a CommandSpec,
    channel: &'a ProtectedInputChannel,
) -> Result<ValidatedRequest<'a>, CommandError> {
    CommandRequest::new(spec).with_inputs(channel).validate()
}

#[test]
fn a_missing_declared_input_is_rejected() {
    let spec = spec_declaring(&[("token", 1)]);
    let channel = build_channel(&[]);
    assert!(
        matches!(
            rejection(&spec, &channel),
            Err(CommandError::ProtectedInput(BindingFault::Missing { name }))
                if name.as_str() == "token"
        ),
        "a missing value must name its declaration"
    );
}

#[test]
fn an_extra_channel_value_is_rejected() {
    let spec = spec_declaring(&[]);
    let channel = build_channel(&[(1, b"secret")]);
    assert!(
        matches!(
            rejection(&spec, &channel),
            Err(CommandError::ProtectedInput(BindingFault::Extra {
                position: 0
            }))
        ),
        "an unclaimed value must report its channel position"
    );
}

#[test]
fn a_second_standard_input_declaration_is_rejected() {
    let spec = spec_declaring(&[("token", 1), ("other", 2)]);
    let channel = build_channel(&[(1, b"one"), (2, b"two")]);
    assert!(
        matches!(
            rejection(&spec, &channel),
            Err(CommandError::UnsupportedDelivery { name }) if name.as_str() == "other"
        ),
        "only one declaration may request standard input"
    );
}

#[test]
fn a_raised_signal_is_rejected_before_binding() {
    let spec = spec_declaring(&[("token", 1)]);
    let channel = build_channel(&[]);
    let signal = CancellationSignal::new();
    signal.cancel();
    let request = CommandRequest::new(&spec)
        .with_inputs(&channel)
        .with_cancellation(&signal);

    assert!(
        matches!(request.validate(), Err(CommandError::CancelledBeforeStart)),
        "cancellation must be checked before the binding fault"
    );
}

#[test]
fn delivery_modes_are_checked_before_binding() {
    // Two standard-input declarations are invalid before the channel is
    // consulted, so the delivery fault precedes any binding fault.
    let spec = spec_declaring(&[("token", 1), ("other", 1)]);
    let channel = build_channel(&[]);
    assert!(
        matches!(
            rejection(&spec, &channel),
            Err(CommandError::UnsupportedDelivery { name }) if name.as_str() == "other"
        ),
        "the delivery fault must precede the binding fault"
    );
}

#[test]
fn a_valid_request_with_one_protected_input_validates() {
    let spec = spec_declaring(&[("token", 1)]);
    let channel = build_channel(&[(1, b"secret")]);
    let request = CommandRequest::new(&spec).with_inputs(&channel);

    let validated = request.validate().expect("the request must validate");
    assert_eq!(
        validated.spec().protected_inputs.len(),
        1,
        "the validated spec must retain its one protected declaration"
    );
    assert!(validated.inputs().is_some(), "the channel must be retained");
}

#[test]
fn a_valid_request_without_protected_inputs_validates() {
    let spec = spec_declaring(&[]);
    let request = CommandRequest::new(&spec);

    assert!(
        request.validate().is_ok(),
        "an unprotected request is valid"
    );
}

#[test]
fn the_system_runner_refuses_a_valid_protected_request_before_spawning() {
    let directory = tempfile::tempdir().expect("a temporary directory must be created");
    let marker = directory.path().join("marker");
    let script = format!("touch {}", marker.display());
    let mut spec = CommandSpec::new("/bin/sh", ["-c", script.as_str()], "/tmp");
    spec = spec.with_protected_input(declaration("token", 1));
    let channel = build_channel(&[(1, b"secret")]);
    let request = CommandRequest::new(&spec).with_inputs(&channel);

    let error = SystemCommandRunner
        .run(&request)
        .expect_err("the production runner must refuse delivery");
    assert!(
        matches!(
            &error,
            CommandError::ProtectedDeliveryUnavailable { name } if name.as_str() == "token"
        ),
        "unexpected error: {error:?}"
    );
    assert!(!marker.exists(), "no child may be created");
}

#[test]
fn the_system_runner_runs_an_unprotected_request() {
    let spec = CommandSpec::new("/bin/sh", ["-c", "printf hello"], "/tmp");
    let request = CommandRequest::new(&spec);

    let output = SystemCommandRunner
        .run(&request)
        .expect("an unprotected request must run");
    assert_eq!(output.stdout.bytes, b"hello", "stdout must be captured");
}
