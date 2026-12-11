//! Unit tests for the fake backend's request translation.
//!
//! The behavioural scenarios exercise the fake's full flow; these cases pin
//! the narrow contract that a request's protected declarations and its
//! cancellation signal reach the command boundary unchanged.

use std::time::Duration;

use camino::{Utf8Path, Utf8PathBuf};

use super::{DEFAULT_FAKE_HOME, FAKE_HOME, FakeBackend};
use crate::backend::{
    BackendArgument, BackendError, BackendId, BackendProvider, BackendRunRequest, BackendVersion,
    DiscoveryRequest, EnvironmentSnapshot, HealthReport, HealthStatus, HostTarget, HttpsUrl,
    InstallPlan, InstallRequest, InstallStep, PlanningContext, PreparationPolicy,
    PreparationRequest, ProbeContext, ReleaseArtefact, ReleaseSource, ReleaseSourcePolicy,
    ResolvedRelease, RunTarget, Sha256Digest,
};
use crate::test_support::ScriptedCommandRunner;
use crate::{
    CancellationSignal, CapturedStream, CommandError, CommandOutput, DeliveryMode, ProcessExit,
    ProtectedInputName, ProtectedInputRef,
};

/// Build one captured stream.
fn stream(bytes: &[u8]) -> CapturedStream {
    CapturedStream::new(bytes.to_vec(), bytes.len() as u64, 4096)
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

/// Build the planning context a fake run needs.
fn planning_context<'a>(
    environment: &'a EnvironmentSnapshot,
    sources: &'a ReleaseSourcePolicy,
) -> PlanningContext<'a> {
    PlanningContext::new(
        environment,
        HostTarget::new("x86-linux"),
        Utf8Path::new("/workspace"),
        sources,
    )
}

#[test]
fn a_run_plan_declares_the_protected_inputs_it_is_given() {
    let environment = EnvironmentSnapshot::from_pairs([(FAKE_HOME, DEFAULT_FAKE_HOME)]);
    let backend = FakeBackend::new(environment.clone());
    let sources = ReleaseSourcePolicy::https_only();
    let planning = planning_context(&environment, &sources);
    let installation = backend.installation();
    let request = BackendRunRequest::new(RunTarget::ProofFile(Utf8PathBuf::from("proof.rs")))
        .with_argument(BackendArgument::ProtectedSecret {
            name: ProtectedInputName::new("token"),
            input_ref: ProtectedInputRef::new(7),
        });

    let plan = backend
        .execution()
        .expect("the fake backend offers execution")
        .plan_run(&planning, &installation, &request)
        .expect("a protected argument must plan");

    assert_eq!(
        plan.command.protected_inputs.len(),
        1,
        "the plan must declare exactly the protected argument it was given"
    );
    let declaration = plan
        .command
        .protected_inputs
        .first()
        .expect("the plan must declare one protected input");
    assert_eq!(
        declaration.name.as_str(),
        "token",
        "the declaration must keep the public name"
    );
    assert_eq!(
        declaration.input_ref,
        ProtectedInputRef::new(7),
        "the declaration must keep the bound reference"
    );
    assert_eq!(
        declaration.delivery,
        DeliveryMode::Stdin,
        "the fake delivers protected values over standard input"
    );
}

/// Run one probe call with an already-raised signal and assert it was refused.
fn assert_raised_signal_stops<T>(
    call: impl FnOnce(&ProbeContext<'_>, &FakeBackend) -> Result<T, BackendError>,
) {
    let environment = EnvironmentSnapshot::from_pairs([(FAKE_HOME, DEFAULT_FAKE_HOME)]);
    let backend = FakeBackend::new(environment.clone());
    let sources = ReleaseSourcePolicy::https_only();
    let planning = planning_context(&environment, &sources);
    let runner = ScriptedCommandRunner::new();
    let signal = CancellationSignal::new();
    signal.cancel();
    let probe = ProbeContext::new(&planning, &runner).with_cancellation(&signal);

    let result = call(&probe, &backend);

    assert!(
        matches!(
            result,
            Err(BackendError::Command(error))
                if matches!(*error, CommandError::CancelledBeforeStart)
        ),
        "a raised signal must reach the probe request"
    );
    assert!(
        runner.recorded().is_empty(),
        "a cancelled probe must not reach the runner"
    );
}

#[test]
fn a_raised_signal_stops_health_check_before_the_probe_runs() {
    assert_raised_signal_stops(|probe, backend| {
        let installation = backend.installation();
        backend.lifecycle().check(probe, &installation)
    });
}

#[test]
fn a_raised_signal_stops_discovery_before_the_probe_runs() {
    assert_raised_signal_stops(|probe, backend| {
        backend
            .lifecycle()
            .discover(probe, &DiscoveryRequest::default())
    });
}

#[test]
fn the_fake_install_plan_is_stable() {
    let environment = EnvironmentSnapshot::from_pairs([(FAKE_HOME, DEFAULT_FAKE_HOME)]);
    let backend = FakeBackend::new(environment.clone());
    let sources = ReleaseSourcePolicy::https_only();
    let planning = planning_context(&environment, &sources);
    let mut release = ResolvedRelease::new(
        BackendId::new("fake"),
        BackendVersion::new(super::FAKE_VERSION),
    );
    release.insert_artefact(
        HostTarget::current(),
        ReleaseArtefact::new(
            ReleaseSource::Https(HttpsUrl::new("https://example.invalid/fake.zip")),
            Sha256Digest::new("00"),
        ),
    );
    let request = InstallRequest::new(&release, &planning, Utf8Path::new("/work/staging"));

    let plan = backend
        .lifecycle()
        .plan_install(&request)
        .expect("the fake release has an artefact for this host");

    insta::assert_debug_snapshot!("fake_install_plan", plan);
}

#[test]
fn the_success_scenario_records_stable_commands() {
    let environment = EnvironmentSnapshot::from_pairs([(FAKE_HOME, DEFAULT_FAKE_HOME)]);
    let backend = FakeBackend::new(environment.clone());
    let sources = ReleaseSourcePolicy::https_only();
    let planning = planning_context(&environment, &sources);
    let runner = ScriptedCommandRunner::new();
    let probe = ProbeContext::new(&planning, &runner);
    runner.expect(output(b"fake 1.2.3\n"));
    let installation = backend
        .lifecycle()
        .discover(&probe, &DiscoveryRequest::default())
        .expect("the fake version probe succeeds");
    runner.expect(output(b"fake 1.2.3\ntoolchain missing\n"));
    backend
        .lifecycle()
        .check(&probe, &installation)
        .expect("the fake health probe succeeds");

    insta::assert_debug_snapshot!("success_scenario_commands", runner.recorded());
}

/// Plan preparation for one health status and policy.
fn preparation_plan(status: HealthStatus, policy: PreparationPolicy) -> InstallPlan {
    let environment = EnvironmentSnapshot::from_pairs([(FAKE_HOME, DEFAULT_FAKE_HOME)]);
    let backend = FakeBackend::new(environment.clone());
    let sources = ReleaseSourcePolicy::https_only();
    let planning = planning_context(&environment, &sources);
    let installation = backend.installation();
    let health = HealthReport::new(Vec::new(), None, status);
    let request = PreparationRequest::new(&installation, &health, &planning, policy);
    backend
        .lifecycle()
        .plan_preparation(&request)
        .expect("the fake backend must plan preparation")
}

#[test]
fn a_healthy_installation_needs_no_preparation() {
    let plan = preparation_plan(
        HealthStatus::Healthy,
        PreparationPolicy::AllowToolchainInstall,
    );
    assert!(
        plan.steps().is_empty(),
        "a healthy installation must need no preparation"
    );
}

#[test]
fn a_report_only_policy_plans_nothing_for_a_missing_toolchain() {
    let plan = preparation_plan(
        HealthStatus::MissingToolchain,
        PreparationPolicy::ReportOnly,
    );
    assert!(
        plan.steps().is_empty(),
        "a report-only policy must not plan an install"
    );
}

#[test]
fn an_allowed_install_plans_the_toolchain_command() {
    let plan = preparation_plan(
        HealthStatus::MissingToolchain,
        PreparationPolicy::AllowToolchainInstall,
    );
    assert!(
        matches!(plan.steps(), [InstallStep::Command(_)]),
        "an allowed install must plan exactly the toolchain command"
    );
}
