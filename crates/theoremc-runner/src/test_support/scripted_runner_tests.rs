//! Tests for the scripted command runner, its recording, and verification.

use std::{path::Path, time::Duration};

use super::{RecordedCommand, ScriptError, ScriptedCommandRunner};
use crate::{
    CapturedStream, CommandError, CommandOutput, CommandRequest, CommandRunner, CommandSpec,
    ProcessExit, ProtectedInputName,
};

/// Build a successful output with the supplied exit code.
fn successful_output(code: i32) -> CommandOutput {
    let empty = || CapturedStream::new(Vec::new(), 0, 16);
    CommandOutput::new(ProcessExit::Code(code), empty(), empty(), Duration::ZERO)
}

/// Build a specification that asks the named program for its version.
fn spec(program: &str) -> CommandSpec {
    CommandSpec::new(program, ["--version"], "/tmp")
}

#[test]
fn scripted_outcomes_are_returned_in_order() {
    let runner = ScriptedCommandRunner::new();
    runner.expect(successful_output(1));
    runner.expect_error(CommandError::CancelledBeforeStart);
    runner.expect(successful_output(2));

    let command = spec("fake");
    let request = CommandRequest::new(&command);
    let first = runner
        .run(&request)
        .expect("the first scripted outcome must answer");
    assert_eq!(
        first.exit_code(),
        Some(1),
        "the first outcome must be first"
    );
    let second = runner
        .run(&request)
        .expect_err("the second scripted outcome is an error");
    assert!(
        matches!(second, CommandError::CancelledBeforeStart),
        "the second outcome must be the scripted error"
    );
    let third = runner
        .run(&request)
        .expect("the third scripted outcome must answer");
    assert_eq!(
        third.exit_code(),
        Some(2),
        "the third outcome must be third"
    );
    runner.verify().expect("every expectation must be consumed");
}

#[test]
fn the_runner_records_each_validated_command() {
    let runner = ScriptedCommandRunner::new();
    runner.expect(successful_output(0));
    let command = spec("fake");
    let request = CommandRequest::new(&command);
    assert_eq!(
        request.spec(),
        &command,
        "the request must expose its specification"
    );
    runner
        .run(&request)
        .expect("the scripted outcome must answer");

    let recorded = runner.recorded();
    assert_eq!(
        recorded.len(),
        1,
        "one accepted run must record one command"
    );
    let entry = recorded.first().expect("the command must be recorded");
    assert_eq!(
        entry.spec, command,
        "the record must hold the validated specification"
    );
    assert_eq!(
        entry.spec.current_dir(),
        Path::new("/tmp"),
        "the record must keep the working directory"
    );
    assert!(
        entry.protected_inputs.is_empty(),
        "an unprotected command must bind no name"
    );
    runner.verify().expect("the script must be exhausted");
}

#[test]
fn a_recorded_command_exposes_its_specification_and_names() {
    let command = spec("fake");
    let names = vec![ProtectedInputName::new("token")];
    let recorded = RecordedCommand::new(command.clone(), names.clone());
    assert_eq!(
        recorded.spec, command,
        "the record must expose the specification"
    );
    assert_eq!(
        recorded.protected_inputs, names,
        "the record must expose the bound protected input names"
    );
}

#[test]
fn an_unscripted_run_is_unmatched_and_reported() {
    let runner = ScriptedCommandRunner::new();
    let command = spec("fake");
    let error = runner
        .run(&CommandRequest::new(&command))
        .expect_err("an unscripted run must not answer");
    assert!(
        matches!(error, CommandError::Io { .. }),
        "an unscripted run must report an input/output failure"
    );
    assert_eq!(runner.unmatched_runs(), 1, "one run must be unmatched");

    let script_error = runner
        .verify()
        .expect_err("an unmatched run must fail verification");
    let expected = vec![String::from("1 run(s) had no scripted outcome")];
    assert_eq!(
        script_error.details(),
        expected.as_slice(),
        "verification must report the unmatched run"
    );
    assert_eq!(
        script_error.to_string(),
        "1 run(s) had no scripted outcome",
        "the error text must join its details"
    );
}

#[test]
fn an_unconsumed_expectation_fails_verification() {
    let runner = ScriptedCommandRunner::new();
    runner.expect(successful_output(0));
    let script_error = runner
        .verify()
        .expect_err("a leftover expectation must fail verification");
    let expected = vec![String::from("1 expectation(s) were not consumed")];
    assert_eq!(
        script_error.details(),
        expected.as_slice(),
        "verification must report the leftover expectation"
    );
}

#[test]
fn verification_reports_every_mismatch() {
    let runner = ScriptedCommandRunner::new();
    let command = spec("fake");
    runner
        .run(&CommandRequest::new(&command))
        .expect_err("no outcome is scripted yet");
    runner.expect(successful_output(0));

    let script_error = runner
        .verify()
        .expect_err("both mismatches must fail verification");
    let expected = vec![
        String::from("1 run(s) had no scripted outcome"),
        String::from("1 expectation(s) were not consumed"),
    ];
    assert_eq!(
        script_error.details(),
        expected.as_slice(),
        "verification must list every mismatch"
    );
    assert_eq!(
        script_error.to_string(),
        "1 run(s) had no scripted outcome; 1 expectation(s) were not consumed",
        "the error text must join every detail"
    );
}

#[test]
fn a_script_error_keeps_its_details() {
    let error = ScriptError::new(vec![String::from("first"), String::from("second")]);
    assert_eq!(error.details().len(), 2, "the error must keep every detail");
    assert_eq!(
        error.to_string(),
        "first; second",
        "the error text must join the details"
    );
}
