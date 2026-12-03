//! Tests for the provider-shape validation.
//!
//! Each provider is defined in this module, so the honest and dishonest shapes
//! are explicit rather than inferred from a production backend.

use super::{
    BackendDescriptor, BackendError, BackendExecution, BackendLifecycle, BackendProvider,
    BackendReplay, BackendRunRequest, BackendRunResult, Capability, CapabilitySet,
    DiscoveryRequest, HealthReport, InstallPlan, InstallRequest, Installation, PlanningContext,
    PreparationRequest, ProbeContext, ProviderContractError, ReplayRequest, ReplayResult,
    ResolvedRelease, RunPlan, VersionRequest, validate_provider,
};
use crate::CommandOutput;

/// The error every unsupported stub returns.
fn unsupported() -> BackendError {
    BackendError::Unsupported {
        capability: Capability::Install,
    }
}

/// A lifecycle that supports nothing.
struct StubLifecycle;

impl BackendLifecycle for StubLifecycle {
    fn discover(
        &self,
        _probe: &ProbeContext<'_>,
        _request: &DiscoveryRequest,
    ) -> Result<Installation, BackendError> {
        Err(unsupported())
    }

    fn resolve(&self, _request: &VersionRequest) -> Result<ResolvedRelease, BackendError> {
        Err(unsupported())
    }

    fn plan_install(&self, _request: &InstallRequest<'_>) -> Result<InstallPlan, BackendError> {
        Err(unsupported())
    }

    fn check(
        &self,
        _probe: &ProbeContext<'_>,
        _installation: &Installation,
    ) -> Result<HealthReport, BackendError> {
        Err(unsupported())
    }

    fn plan_preparation(
        &self,
        _request: &PreparationRequest<'_>,
    ) -> Result<InstallPlan, BackendError> {
        Err(unsupported())
    }
}

/// An execution object that supports nothing.
struct StubExecution;

impl BackendExecution for StubExecution {
    fn plan_run(
        &self,
        _planning: &PlanningContext<'_>,
        _installation: &Installation,
        _request: &BackendRunRequest,
    ) -> Result<RunPlan, BackendError> {
        Err(unsupported())
    }

    fn parse_run(
        &self,
        _request: &BackendRunRequest,
        _output: &CommandOutput,
    ) -> Result<BackendRunResult, BackendError> {
        Err(unsupported())
    }
}

/// A replay object that supports nothing.
struct StubReplay;

impl BackendReplay for StubReplay {
    fn plan_replay(
        &self,
        _planning: &PlanningContext<'_>,
        _installation: &Installation,
        _request: &ReplayRequest,
    ) -> Result<RunPlan, BackendError> {
        Err(unsupported())
    }

    fn parse_replay(
        &self,
        _request: &ReplayRequest,
        _output: &CommandOutput,
    ) -> Result<ReplayResult, BackendError> {
        Err(unsupported())
    }
}

/// A provider assembled from the stubs.
struct TestProvider {
    /// The declared descriptor.
    descriptor: BackendDescriptor,
    /// The lifecycle object.
    lifecycle: StubLifecycle,
    /// The optional execution object.
    execution: Option<StubExecution>,
    /// The optional replay object.
    replay: Option<StubReplay>,
}

impl BackendProvider for TestProvider {
    fn descriptor(&self) -> &BackendDescriptor {
        &self.descriptor
    }

    fn lifecycle(&self) -> &dyn BackendLifecycle {
        &self.lifecycle
    }

    fn execution(&self) -> Option<&dyn BackendExecution> {
        self.execution
            .as_ref()
            .map(|execution| execution as &dyn BackendExecution)
    }

    fn replay(&self) -> Option<&dyn BackendReplay> {
        self.replay
            .as_ref()
            .map(|replay| replay as &dyn BackendReplay)
    }
}

/// Build a capability set from the listed capabilities.
fn capabilities(listed: &[Capability]) -> CapabilitySet {
    let mut set = CapabilitySet::new();
    for capability in listed {
        set.insert(*capability);
    }
    set
}

/// Build a provider with the listed capabilities and objects.
fn provider(listed: &[Capability], execution: bool, replay: bool) -> TestProvider {
    TestProvider {
        descriptor: BackendDescriptor::new(
            super::BackendId::new("fake"),
            "Fake",
            capabilities(listed),
        ),
        lifecycle: StubLifecycle,
        execution: execution.then_some(StubExecution),
        replay: replay.then_some(StubReplay),
    }
}

#[test]
fn an_honest_proof_file_provider_passes() {
    let provider = provider(&[Capability::ProofFileExecution], true, false);
    assert_eq!(
        validate_provider(&provider),
        Ok(()),
        "a provider with one declared run target and an execution object is valid"
    );
}

#[test]
fn a_declared_suite_without_execution_is_rejected() {
    let provider = provider(&[Capability::SuiteExecution], false, false);
    assert!(
        matches!(
            validate_provider(&provider),
            Err(ProviderContractError::MissingExecution {
                capability: Capability::SuiteExecution
            })
        ),
        "a declared suite must have an execution object"
    );
}

#[test]
fn an_execution_without_a_declared_target_is_rejected() {
    let provider = provider(&[], true, false);
    assert_eq!(
        validate_provider(&provider),
        Err(ProviderContractError::UndeclaredExecution),
        "an execution object must declare a run target"
    );
}

#[test]
fn replay_without_suite_execution_is_rejected() {
    let provider = provider(&[Capability::ProofFileExecution], true, true);
    assert_eq!(
        validate_provider(&provider),
        Err(ProviderContractError::UndeclaredReplay),
        "replay must declare suite execution"
    );
}

#[test]
fn replay_is_derived_into_the_capability_set() {
    let provider = provider(
        &[Capability::SuiteExecution, Capability::ProofFileExecution],
        true,
        true,
    );
    assert!(
        provider.capabilities().contains(Capability::Replay),
        "the capability set must derive Replay from the replay object"
    );
    assert_eq!(
        validate_provider(&provider),
        Ok(()),
        "a suite provider with replay is valid"
    );
}

#[test]
fn a_declared_replay_without_an_object_is_rejected() {
    let provider = provider(
        &[Capability::SuiteExecution, Capability::Replay],
        true,
        false,
    );
    assert_eq!(
        validate_provider(&provider),
        Err(ProviderContractError::MissingReplay),
        "a declared Replay capability must have a replay object"
    );
}

#[test]
fn a_missing_replay_object_is_not_reported_as_a_capability() {
    let provider = provider(&[Capability::SuiteExecution], true, false);
    assert!(
        !provider.capabilities().contains(Capability::Replay),
        "the capability set must not invent Replay"
    );
}
