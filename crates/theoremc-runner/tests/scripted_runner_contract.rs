//! The scripted runner's own failure reporting.
//!
//! These cases pin the test double's diagnostics: an unscripted command is an
//! I/O failure that `verify` reports, and a scripted error is returned
//! unchanged.

use std::time::Duration;

use theoremc_runner::test_support::ScriptedCommandRunner;
use theoremc_runner::{CommandError, CommandRequest, CommandRunner, CommandSpec};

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
