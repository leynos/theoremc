//! Outcome-interpretation and protected-input scenarios.
//!
//! These steps exercise the failure paths that do not need a live process: a
//! deadline that elapses, a protected value that is missing, and a provider
//! that offers no replay object.

use super::*;

#[given("the scripted runner reports that the run exceeded its deadline")]
fn given_the_run_exceeded_its_deadline(world: &RefCell<World>) {
    let state = world.borrow();
    state.runner.expect_error(CommandError::TimedOut {
        deadline: Duration::from_secs(30),
    });
}

#[when("the caller interprets the runner failure")]
fn when_interprets(world: &RefCell<World>) -> Result<(), String> {
    let mut state = world.borrow_mut();
    let request = BackendRunRequest::new(RunTarget::Suite {
        harnesses: vec![
            theoremc_runner::backend::HarnessName::new("smoke"),
            theoremc_runner::backend::HarnessName::new("regression"),
        ],
    });
    state.requested_targets = request.target.native_targets();
    let spec = CommandSpec::new("/bin/true", Vec::<String>::new(), "/tmp");
    let Err(error) = state.runner.run(&CommandRequest::new(&spec)) else {
        return Err(String::from("the scripted runner must report its deadline"));
    };
    state.interpreted =
        Some(interpret_runner_failure(&request, &error).map_err(|failure| failure.to_string())?);
    Ok(())
}

/// Map the scenario's status text to a proof status.
fn expected_status(status: &str) -> Result<ProofStatus, String> {
    match unquote(status).as_str() {
        "undetermined" => Ok(ProofStatus::Undetermined),
        other => Err(format!("unknown status {other}")),
    }
}

/// Map the scenario's reason text to a status reason.
fn expected_reason(reason: &str) -> Result<StatusReason, String> {
    match unquote(reason).as_str() {
        "timed_out" => Ok(StatusReason::TimedOut),
        other => Err(format!("unknown reason {other}")),
    }
}

/// Check that every requested target has the expected outcome.
fn check_outcomes(
    result: &BackendRunResult,
    requested: &[NativeTarget],
    status: ProofStatus,
    reason: StatusReason,
) -> Result<(), String> {
    if result.outcomes.len() != requested.len() {
        return Err(String::from("the outcome count does not match the request"));
    }
    for (outcome, target) in result.outcomes.iter().zip(requested) {
        if &outcome.native_target != target {
            return Err(format!(
                "outcome target {} does not match requested {}",
                outcome.native_target.as_str(),
                target.as_str()
            ));
        }
        if outcome.status != status || outcome.reason != Some(reason) {
            return Err(format!("unexpected outcome {outcome:?}"));
        }
    }
    Ok(())
}

#[then("every requested target is {status} with reason {reason}")]
fn then_every_target(world: &RefCell<World>, status: String, reason: String) -> Result<(), String> {
    let state = world.borrow();
    let result = state
        .interpreted
        .as_ref()
        .ok_or_else(|| String::from("no interpreted result"))?;
    check_outcomes(
        result,
        &state.requested_targets,
        expected_status(&status)?,
        expected_reason(&reason)?,
    )
}

#[given("a run plan that declares the protected input {name}")]
fn given_a_protected_declaration(world: &RefCell<World>, name: String) {
    let mut state = world.borrow_mut();
    let spec = CommandSpec::new("/bin/true", Vec::<String>::new(), "/tmp")
        .with_protected_input(declaration(&unquote(&name), 1));
    state.spec = Some(spec);
}

#[given("a protected input channel without {name}")]
fn given_a_channel_without(world: &RefCell<World>, _name: String) {
    let mut state = world.borrow_mut();
    state.channel = Some(ProtectedInputChannel::new());
}

#[when("the caller submits the command")]
fn when_submits(world: &RefCell<World>) -> Result<(), String> {
    let mut state = world.borrow_mut();
    let spec = state
        .spec
        .as_ref()
        .ok_or_else(|| String::from("no command specification"))?;
    let channel = state
        .channel
        .as_ref()
        .ok_or_else(|| String::from("no protected-input channel"))?;
    let request = CommandRequest::new(spec).with_inputs(channel);
    state.command_error = state.runner.run(&request).err();
    Ok(())
}

#[then("the runner rejects it with fault {fault} naming {name}")]
fn then_the_runner_rejects(
    world: &RefCell<World>,
    fault: String,
    name: String,
) -> Result<(), String> {
    let state = world.borrow();
    let error = state
        .command_error
        .as_ref()
        .ok_or_else(|| String::from("the command was not rejected"))?;
    let matching = match unquote(&fault).as_str() {
        "missing" => matches!(
            error,
            CommandError::ProtectedInput(BindingFault::Missing { name: declared })
                if declared.as_str() == unquote(&name)
        ),
        other => return Err(format!("unknown fault {other}")),
    };
    if !matching {
        return Err(format!("unexpected error {error:?}"));
    }
    Ok(())
}

#[then("the scripted runner recorded no execution")]
fn then_no_execution(world: &RefCell<World>) -> Result<(), String> {
    let state = world.borrow();
    if state.runner.recorded().is_empty() {
        Ok(())
    } else {
        Err(String::from("the runner recorded an execution"))
    }
}

#[given("a fake backend without replay capability")]
fn given_a_backend_without_replay(world: &RefCell<World>) {
    let mut state = world.borrow_mut();
    let backend = FakeBackend::without_replay(environment(&state.environment));
    state.backend = Some(backend);
}

#[when("the caller asks for the replay capability")]
fn when_asks_for_replay(world: &RefCell<World>) -> Result<(), String> {
    let mut state = world.borrow_mut();
    let backend = state
        .backend
        .as_ref()
        .ok_or_else(|| String::from("no fake backend is registered"))?;
    state.replay_available = Some(backend.replay().is_some());
    Ok(())
}

#[then("no replay capability is available")]
fn then_no_replay(world: &RefCell<World>) -> Result<(), String> {
    let state = world.borrow();
    match state.replay_available {
        Some(false) => Ok(()),
        Some(true) => Err(String::from("replay was available")),
        None => Err(String::from("replay was not inspected")),
    }
}

#[then("the descriptor does not declare replay")]
fn then_descriptor_without_replay(world: &RefCell<World>) -> Result<(), String> {
    let state = world.borrow();
    let backend = state
        .backend
        .as_ref()
        .ok_or_else(|| String::from("no fake backend is registered"))?;
    if backend
        .descriptor()
        .capabilities
        .contains(Capability::Replay)
    {
        Err(String::from("the descriptor declared replay"))
    } else {
        Ok(())
    }
}

#[scenario(
    path = "tests/features/backend_provider_contract.feature",
    name = "A fake provider exercises every capability without process-global state"
)]
fn a_fake_provider_exercises_every_capability(#[from(world)] _: RefCell<World>) {}

#[scenario(
    path = "tests/features/backend_provider_contract.feature",
    name = "Independent providers do not share state"
)]
fn independent_providers_do_not_share_state(#[from(world)] _: RefCell<World>) {}

#[scenario(
    path = "tests/features/backend_provider_contract.feature",
    name = "Discovery reports a missing installation"
)]
fn discovery_reports_a_missing_installation(#[from(world)] _: RefCell<World>) {}

#[scenario(
    path = "tests/features/backend_provider_contract.feature",
    name = "A run that exceeds its deadline is reported as undetermined"
)]
fn a_run_that_exceeds_its_deadline(#[from(world)] _: RefCell<World>) {}

#[scenario(
    path = "tests/features/backend_provider_contract.feature",
    name = "A command with a missing protected input is rejected before any process is created"
)]
fn a_command_with_a_missing_protected_input(#[from(world)] _: RefCell<World>) {}

#[scenario(
    path = "tests/features/backend_provider_contract.feature",
    name = "Replay is unavailable for a provider without replay capability"
)]
fn replay_is_unavailable_without_capability(#[from(world)] _: RefCell<World>) {}
