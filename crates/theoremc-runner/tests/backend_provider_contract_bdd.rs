//! Behavioural tests for the backend provider contract.
//!
//! The fake provider exercises every capability through the scripted runner,
//! and the scenarios check that no process-global state is involved.

use std::{cell::RefCell, io, path::PathBuf, thread, time::Duration};

use camino::{Utf8Path, Utf8PathBuf};
use rstest::fixture;
use rstest_bdd_macros::{given, scenario, then, when};
use theoremc_runner::backend::{
    BackendError, BackendProvider, BackendRunRequest, BackendRunResult, BackendVersion, Capability,
    ChecksumPins, DiscoveryRequest, EnvironmentSnapshot, HealthReport, HealthStatus, HostTarget,
    InstallPlan, InstallRequest, Installation, NativeTarget, PlanningContext, PreparationPolicy,
    PreparationRequest, ProbeContext, ProofStatus, ReleaseSourcePolicy, ReplayRequest,
    ReplayResult, ResolvedRelease, RunPlan, RunTarget, StatusReason, VersionRequest,
    interpret_runner_failure,
};
use theoremc_runner::test_support::{FakeBackend, ScriptedCommandRunner};

#[path = "backend_provider_contract_bdd/capabilities.rs"]
mod capabilities;

mod support;

use support::fixture;
use theoremc_runner::{
    BindingFault, CapturedStream, CommandError, CommandOutput, CommandRequest, CommandRunner,
    CommandSpec, DeliveryMode, ProcessExit, ProtectedInputChannel, ProtectedInputDeclaration,
    ProtectedInputName, ProtectedInputRef,
};

/// The state one scenario shares across its steps.
#[derive(Default)]
struct World {
    /// The scripted command runner.
    runner: ScriptedCommandRunner,
    /// The injected environment pairs.
    environment: Vec<(String, String)>,
    /// The backend under test.
    backend: Option<FakeBackend>,
    /// A second backend for the isolation scenario.
    second_backend: Option<FakeBackend>,
    /// The second backend's injected environment pairs.
    second_environment: Vec<(String, String)>,
    /// The backend's discovered installation.
    installation: Option<Installation>,
    /// The second backend's discovered installation.
    second_installation: Option<Installation>,
    /// The capability exercise rows.
    rows: Vec<Vec<String>>,
    /// The first backend's failure.
    failure: Option<BackendError>,
    /// The interpreted failure.
    interpreted: Option<BackendRunResult>,
    /// The targets the interpreted request asked for.
    requested_targets: Vec<NativeTarget>,
    /// The run plan's command specification.
    spec: Option<CommandSpec>,
    /// The protected-input channel.
    channel: Option<ProtectedInputChannel>,
    /// The error a submitted command produced.
    command_error: Option<CommandError>,
    /// Whether replay is available.
    replay_available: Option<bool>,
}

/// A fresh world per scenario.
#[fixture]
fn world() -> RefCell<World> {
    RefCell::new(World::default())
}

/// Build the injected environment snapshot.
fn environment(pairs: &[(String, String)]) -> EnvironmentSnapshot {
    EnvironmentSnapshot::from_pairs(pairs.iter().cloned())
}

/// Build one captured stream.
fn stream(bytes: &[u8]) -> CapturedStream {
    CapturedStream::new(
        bytes.to_vec(),
        fixture(u64::try_from(bytes.len()), "the length fits in u64"),
        4096,
    )
}

/// Build one successful output.
fn output(stdout: &[u8]) -> CommandOutput {
    CommandOutput::new(
        ProcessExit::Code(0),
        stream(stdout),
        stream(b""),
        Duration::ZERO,
    )
}

/// The output a version probe returns.
fn version_output() -> CommandOutput {
    output(b"fake 1.2.3\n")
}

/// The output a health probe returns.
fn check_output() -> CommandOutput {
    output(b"fake 1.2.3\ntoolchain missing\n")
}

/// Strip the quotes a quoted Gherkin placeholder captures.
fn unquote(value: &str) -> String {
    value.trim_matches('"').to_owned()
}

/// Build a protected declaration.
fn declaration(name: &str, token: u64) -> ProtectedInputDeclaration {
    ProtectedInputDeclaration::new(
        ProtectedInputName::new(name),
        ProtectedInputRef::new(token),
        DeliveryMode::Stdin,
    )
}

/// Build a planning context.
fn planning<'a>(
    environment: &'a EnvironmentSnapshot,
    sources: &'a ReleaseSourcePolicy,
) -> PlanningContext<'a> {
    PlanningContext::new(
        environment,
        HostTarget::current(),
        Utf8Path::new("/work"),
        sources,
    )
}

#[given("a fake backend registered as {name}")]
fn given_a_fake_backend(world: &RefCell<World>, name: String) {
    let _name = unquote(&name);
    let mut state = world.borrow_mut();
    let backend = FakeBackend::new(environment(&state.environment));
    state.backend = Some(backend);
}

#[given("a scripted command runner")]
fn given_a_scripted_runner(_world: &RefCell<World>) {}

#[given("an injected environment with {key} set to {value}")]
fn given_an_environment(world: &RefCell<World>, key: String, value: String) {
    let mut state = world.borrow_mut();
    state.environment.push((unquote(&key), unquote(&value)));
    let backend = FakeBackend::new(environment(&state.environment));
    state.backend = Some(backend);
}

#[when("the caller exercises each capability in order")]
fn when_exercises_each_capability(world: &RefCell<World>) -> Result<(), String> {
    let mut state = world.borrow_mut();
    capabilities::exercise(&mut state)
}

/// Return one recorded command's program.
fn recorded_program(runner: &ScriptedCommandRunner, index: usize) -> Result<String, String> {
    runner
        .recorded()
        .get(index)
        .map(|recorded| recorded.spec.program.to_string_lossy().into_owned())
        .ok_or_else(|| format!("no recorded command at position {index}"))
}

impl World {
    /// Return the fake installation root the backend was given.
    fn home(&self) -> String {
        self.environment
            .iter()
            .find(|(key, _)| key == theoremc_runner::test_support::FAKE_HOME)
            .map_or_else(
                || String::from(theoremc_runner::test_support::DEFAULT_FAKE_HOME),
                |(_, value)| value.clone(),
            )
    }
}

#[then("each capability produces the expected outcome:")]
fn then_each_capability(world: &RefCell<World>, datatable: Vec<Vec<String>>) -> Result<(), String> {
    let state = world.borrow();
    let mut expected = datatable;
    if expected
        .first()
        .is_some_and(|row| row.first().is_some_and(|column| column == "capability"))
    {
        expected.remove(0);
    }
    if expected != state.rows {
        return Err(format!(
            "capability rows differed\nexpected: {expected:?}\nactual: {:?}",
            state.rows
        ));
    }
    Ok(())
}

#[then("every recorded command uses an absolute program and the injected environment")]
fn then_recorded_commands_are_absolute(world: &RefCell<World>) -> Result<(), String> {
    let state = world.borrow();
    let home = state.home();
    let recorded = state.runner.recorded();
    if recorded.is_empty() {
        return Err(String::from("no command was recorded"));
    }
    for entry in &recorded {
        if !entry.spec.program.is_absolute() {
            return Err(format!(
                "a recorded program is relative: {}",
                entry.spec.program.display()
            ));
        }
        let expected = theoremc_runner::test_support::FAKE_HOME;
        let present = entry.spec.env.iter().any(|(key, value)| {
            key.to_string_lossy() == expected && value.to_string_lossy() == home
        });
        if !present {
            return Err(format!(
                "a recorded command lacks the injected environment: {:?}",
                entry.spec.env
            ));
        }
    }
    Ok(())
}

#[given("a second fake backend with {key} set to {value}")]
fn given_a_second_backend(world: &RefCell<World>, key: String, value: String) {
    let mut state = world.borrow_mut();
    state.second_environment = vec![(unquote(&key), unquote(&value))];
    let second = FakeBackend::new(environment(&state.second_environment));
    state.second_backend = Some(second);
}

#[when("both providers discover their installations concurrently")]
fn when_both_discover_concurrently(world: &RefCell<World>) -> Result<(), String> {
    let mut state = world.borrow_mut();
    let first = state
        .backend
        .take()
        .ok_or_else(|| String::from("no first backend"))?;
    let second = state
        .second_backend
        .take()
        .ok_or_else(|| String::from("no second backend"))?;
    let first_environment = environment(&state.environment);
    let second_environment = environment(&state.second_environment);

    let (first_join, second_join) = thread::scope(|scope| {
        let first_handle = scope.spawn(|| discover_with(&first, &first_environment));
        let second_handle = scope.spawn(|| discover_with(&second, &second_environment));
        (first_handle.join(), second_handle.join())
    });
    let first_result = first_join
        .map_err(|_| String::from("the first discovery thread panicked"))?
        .map_err(|failure| failure.to_string())?;
    let second_result = second_join
        .map_err(|_| String::from("the second discovery thread panicked"))?
        .map_err(|failure| failure.to_string())?;
    state.installation = Some(first_result);
    state.second_installation = Some(second_result);
    Ok(())
}

/// Discover one backend with its own runner and environment.
fn discover_with(
    backend: &FakeBackend,
    environment: &EnvironmentSnapshot,
) -> Result<Installation, BackendError> {
    let sources = ReleaseSourcePolicy::https_only();
    let planning = PlanningContext::new(
        environment,
        HostTarget::current(),
        Utf8Path::new("/work"),
        &sources,
    );
    let runner = ScriptedCommandRunner::new();
    runner.expect(version_output());
    let probe = ProbeContext::new(&planning, &runner);
    backend
        .lifecycle()
        .discover(&probe, &DiscoveryRequest::default())
}

#[then("each installation reports its own home directory")]
fn then_each_home(world: &RefCell<World>) -> Result<(), String> {
    let state = world.borrow();
    let first = state
        .installation
        .as_ref()
        .ok_or_else(|| String::from("no first installation"))?;
    let second = state
        .second_installation
        .as_ref()
        .ok_or_else(|| String::from("no second installation"))?;
    if first.root.as_str() != "/opt/fake" {
        return Err(format!("the first root was {}", first.root));
    }
    if second.root.as_str() != "/srv/other" {
        return Err(format!("the second root was {}", second.root));
    }
    Ok(())
}

#[given("the scripted runner cannot start the discovery probe")]
fn given_discovery_cannot_start(world: &RefCell<World>) {
    let state = world.borrow();
    state.runner.expect_error(CommandError::Spawn {
        program: PathBuf::from("/opt/fake/bin/fake"),
        source: io::Error::new(io::ErrorKind::NotFound, "missing"),
    });
}

#[when("the caller discovers the installation")]
fn when_discovers(world: &RefCell<World>) -> Result<(), String> {
    let mut state = world.borrow_mut();
    let backend = state
        .backend
        .as_ref()
        .ok_or_else(|| String::from("no fake backend is registered"))?;
    let environment = environment(&state.environment);
    let sources = ReleaseSourcePolicy::https_only();
    let planning = planning(&environment, &sources);
    let probe = ProbeContext::new(&planning, &state.runner);
    state.failure = backend
        .lifecycle()
        .discover(&probe, &DiscoveryRequest::default())
        .err();
    Ok(())
}

#[then("discovery fails with error code {code}")]
fn then_discovery_fails(world: &RefCell<World>, code: String) -> Result<(), String> {
    let state = world.borrow();
    let failure = state
        .failure
        .as_ref()
        .ok_or_else(|| String::from("discovery did not fail"))?;
    if failure.code().as_str() != unquote(&code) {
        return Err(format!("the error code was {}", failure.code()));
    }
    Ok(())
}

#[path = "backend_provider_contract_bdd/outcomes.rs"]
mod outcomes;
