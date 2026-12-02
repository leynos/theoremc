//! The runner contract, exercised against both runners.
//!
//! A request rejected by the production runner must be rejected identically by
//! the scripted runner, and neither may create a process for an invalid
//! request. A valid request that declares a protected input is refused by the
//! production runner until roadmap 4.4.2 and recorded by the scripted runner.

#![cfg(unix)]

use std::time::Duration;

use proptest::{prelude::*, test_runner::Config as ProptestConfig};
use theoremc_runner::test_support::ScriptedCommandRunner;

mod support;

use support::fixture;
use theoremc_runner::{
    BindingFault, CancellationSignal, CapturedStream, CommandError, CommandOutput, CommandRequest,
    CommandRunner, CommandSpec, DeliveryMode, ProcessExit, ProtectedInputChannel,
    ProtectedInputDeclaration, ProtectedInputName, ProtectedInputRef, ProtectedValue,
    SystemCommandRunner,
};

/// Build a temporary directory and marker path.
fn marker() -> (tempfile::TempDir, String) {
    let directory = fixture(tempfile::tempdir(), "a temporary directory must be created");
    let path = directory.path().join("marker");
    (directory, path.to_string_lossy().into_owned())
}

/// Build the marker command both runners receive.
fn marker_spec(path: &str) -> CommandSpec {
    CommandSpec::new(
        "/bin/sh",
        [
            String::from("-c"),
            String::from("touch \"$1\""),
            String::from("sh"),
            path.to_owned(),
        ],
        "/tmp",
    )
}

/// Build a protected declaration.
fn declaration(name: &str, token: u64) -> ProtectedInputDeclaration {
    ProtectedInputDeclaration::new(
        ProtectedInputName::new(name),
        ProtectedInputRef::new(token),
        DeliveryMode::Stdin,
    )
}

/// Build a channel with the supplied values.
fn channel(values: &[(u64, &[u8])]) -> ProtectedInputChannel {
    let mut channel = ProtectedInputChannel::new();
    for (token, bytes) in values {
        fixture(
            channel.insert(
                ProtectedInputRef::new(*token),
                ProtectedValue::new(bytes.to_vec()),
            ),
            "the fixture channel must accept one value per reference",
        );
    }
    channel
}

/// Build a marker command with protected declarations and a channel.
fn protected_marker(
    declarations: &[(&str, u64)],
    values: &[(u64, &[u8])],
) -> (
    tempfile::TempDir,
    String,
    CommandSpec,
    ProtectedInputChannel,
) {
    let (directory, path) = marker();
    let mut spec = marker_spec(&path);
    for (name, token) in declarations {
        spec = spec.with_protected_input(declaration(name, *token));
    }
    (directory, path, spec, channel(values))
}

/// An empty successful output.
fn success() -> CommandOutput {
    let empty = || CapturedStream::new(Vec::new(), 0, 16);
    CommandOutput::new(ProcessExit::Code(0), empty(), empty(), Duration::ZERO)
}

/// Assert that both runners reject a request with the same fault.
fn assert_both_reject(
    request: &CommandRequest<'_>,
    predicate: impl Fn(&CommandError) -> bool,
    label: &str,
) {
    let scripted_runner = ScriptedCommandRunner::new();
    let (Err(production), Err(scripted)) = (
        SystemCommandRunner.run(request),
        scripted_runner.run(request),
    ) else {
        panic!("{label}: both runners must reject the request");
    };

    assert!(
        predicate(&production),
        "{label}: production error {production:?}"
    );
    assert!(predicate(&scripted), "{label}: scripted error {scripted:?}");
    assert!(
        scripted_runner.recorded().is_empty(),
        "{label}: a rejected request must not be recorded"
    );
    assert_eq!(
        scripted_runner.unmatched_runs(),
        0,
        "{label}: a rejected request consumes no scripted outcome"
    );
}

#[test]
fn a_missing_protected_input_is_rejected_before_any_process() {
    let (_directory, path, spec, channel) = protected_marker(&[("token", 1)], &[]);
    let request = CommandRequest::new(&spec).with_inputs(&channel);

    assert_both_reject(
        &request,
        |error| {
            matches!(
                error,
                CommandError::ProtectedInput(BindingFault::Missing { name })
                    if name.as_str() == "token"
            )
        },
        "missing",
    );
    assert!(
        !std::path::Path::new(&path).exists(),
        "no marker may be created"
    );
}

#[test]
fn an_extra_channel_value_is_rejected_before_any_process() {
    let (_directory, path) = marker();
    let spec = marker_spec(&path);
    let channel = channel(&[(1, b"secret")]);
    let request = CommandRequest::new(&spec).with_inputs(&channel);

    assert_both_reject(
        &request,
        |error| {
            matches!(
                error,
                CommandError::ProtectedInput(BindingFault::Extra { position: 0 })
            )
        },
        "extra",
    );
    assert!(
        !std::path::Path::new(&path).exists(),
        "no marker may be created"
    );
}

#[test]
fn two_standard_input_declarations_are_rejected() {
    let (_directory, path, spec, channel) =
        protected_marker(&[("token", 1), ("other", 2)], &[(1, b"one"), (2, b"two")]);
    let request = CommandRequest::new(&spec).with_inputs(&channel);

    // With only `Stdin` available, a duplicate declaration is also two
    // standard-input declarations; D39 records that the delivery fault precedes
    // the binding fault. The duplicate witness itself is proved by the kernel's
    // exhaustive enumeration.
    assert_both_reject(
        &request,
        |error| {
            matches!(
                error,
                CommandError::UnsupportedDelivery { name } if name.as_str() == "other"
            )
        },
        "two stdin declarations",
    );
    assert!(
        !std::path::Path::new(&path).exists(),
        "no marker may be created"
    );
}

#[test]
fn a_raised_signal_is_rejected_before_any_process() {
    let (_directory, path, spec, channel) = protected_marker(&[("token", 1)], &[(1, b"secret")]);
    let signal = CancellationSignal::new();
    signal.cancel();
    let request = CommandRequest::new(&spec)
        .with_inputs(&channel)
        .with_cancellation(&signal);

    assert_both_reject(
        &request,
        |error| matches!(error, CommandError::CancelledBeforeStart),
        "cancelled",
    );
    assert!(
        !std::path::Path::new(&path).exists(),
        "no marker may be created"
    );
}

#[test]
fn a_valid_unprotected_request_runs_and_is_recorded() {
    let (_directory, path) = marker();
    let spec = marker_spec(&path);
    let request = CommandRequest::new(&spec);

    SystemCommandRunner
        .run(&request)
        .expect("the production runner must run the marker command");
    assert!(
        std::path::Path::new(&path).exists(),
        "the production runner must create the marker"
    );

    let scripted_runner = ScriptedCommandRunner::new();
    scripted_runner.expect(success());
    scripted_runner
        .run(&request)
        .expect("the scripted runner must answer");
    assert_eq!(
        scripted_runner.recorded().len(),
        1,
        "the scripted runner must record the command"
    );
    assert!(
        scripted_runner.recorded().first().is_some_and(|recorded| {
            recorded.spec.program.is_absolute() && recorded.protected_inputs.is_empty()
        }),
        "the recorded command must be absolute and unprotected"
    );
    scripted_runner
        .verify()
        .expect("the script must be consumed");
}

#[test]
fn a_valid_protected_request_is_refused_by_production_and_recorded_by_the_script() {
    let (_directory, path, spec, channel) = protected_marker(&[("token", 1)], &[(1, b"secret")]);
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
    assert!(
        !std::path::Path::new(&path).exists(),
        "no marker may be created"
    );

    let scripted_runner = ScriptedCommandRunner::new();
    scripted_runner.expect(success());
    scripted_runner
        .run(&request)
        .expect("the scripted runner must answer");
    let recorded = scripted_runner.recorded();
    assert_eq!(
        recorded.len(),
        1,
        "the scripted runner must record the call"
    );
    assert_eq!(
        recorded.first().map(|entry| entry.protected_inputs.clone()),
        Some(vec![ProtectedInputName::new("token")]),
        "only the public name may be recorded"
    );
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 64, max_shrink_iters: 64, .. ProptestConfig::default() })]

    #[test]
    fn argv_round_trips_byte_for_byte(
        args in proptest::collection::vec(
            proptest::collection::vec(
                proptest::sample::select(vec![
                    ' ', '\t', '"', '\'', '$', ';', '*', '\\', '\n', 'a', 'Z', '0', '-',
                ]),
                0..32,
            ),
            0..8,
        ),
    ) {
        let arguments: Vec<String> = args
            .into_iter()
            .map(|characters| characters.into_iter().collect())
            .collect();
        let directory = fixture(tempfile::tempdir(), "a temporary directory must be created");
        let mut argv = vec![
            String::from("-c"),
            String::from("printf '%s\\0' \"$@\""),
            String::from("sh"),
        ];
        argv.extend(arguments.iter().cloned());
        let spec = CommandSpec::new(
            "/bin/sh",
            argv,
            directory.path().to_string_lossy().into_owned(),
        )
        .with_deadline(Duration::from_secs(10));
        let output = SystemCommandRunner
            .run(&CommandRequest::new(&spec))
            .expect("the round-trip child must run");
        let mut expected = Vec::new();
        if arguments.is_empty() {
            // A `printf` format with no arguments still runs once.
            expected.push(0);
        } else {
            for argument in &arguments {
                expected.extend_from_slice(argument.as_bytes());
                expected.push(0);
            }
        }
        prop_assert_eq!(output.stdout.bytes, expected);
    }
}

#[test]
fn shell_metacharacters_reach_the_child_verbatim() {
    let directory = fixture(tempfile::tempdir(), "a temporary directory must be created");
    let arguments = [String::from("$(touch x)"), String::from("; exit 1")];
    let mut argv = vec![
        String::from("-c"),
        String::from("printf '%s\\0' \"$@\""),
        String::from("sh"),
    ];
    argv.extend(arguments.iter().cloned());
    let spec = CommandSpec::new(
        "/bin/sh",
        argv,
        directory.path().to_string_lossy().into_owned(),
    );

    let output = SystemCommandRunner
        .run(&CommandRequest::new(&spec))
        .expect("the metacharacter child must run");

    assert_eq!(
        output.stdout.bytes, b"$(touch x)\0; exit 1\0",
        "the child must receive the argument vector verbatim"
    );
    assert!(
        !directory.path().join("x").exists(),
        "no argument may be interpreted as a shell command"
    );
}

#[test]
fn an_unscripted_command_is_reported() {
    let scripted_runner = ScriptedCommandRunner::new();
    let spec = CommandSpec::new("/bin/true", Vec::<String>::new(), "/tmp");
    let error = scripted_runner
        .run(&CommandRequest::new(&spec))
        .expect_err("an unscripted command must fail");
    assert!(
        matches!(error, CommandError::Io { .. }),
        "an unscripted command must be an I/O failure"
    );
    assert_eq!(scripted_runner.unmatched_runs(), 1);
    assert!(
        scripted_runner.verify().is_err(),
        "verify must report the gap"
    );
}

#[test]
fn a_failed_scripted_outcome_is_returned() {
    let scripted_runner = ScriptedCommandRunner::new();
    scripted_runner.expect_error(CommandError::TimedOut {
        deadline: Duration::from_secs(1),
    });
    let spec = CommandSpec::new("/bin/true", Vec::<String>::new(), "/tmp");
    assert!(
        matches!(
            scripted_runner.run(&CommandRequest::new(&spec)),
            Err(CommandError::TimedOut { .. })
        ),
        "the scripted error must be returned unchanged"
    );
    scripted_runner
        .verify()
        .expect("the error consumes the expectation");
}
