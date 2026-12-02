//! Proof-backend provider contract.
//!
//! Lifecycle concerns stay separate from execution and replay. A provider
//! describes its capabilities, discovers and installs its backend, plans runs
//! and replays as argument vectors, and parses their output into the terminal
//! statuses ADR-0007 fixes. Planning is a pure function of injected data; only
//! discovery and health checks receive the command runner, through a probe
//! context.

mod context;
mod descriptor;
mod error;
mod execution;
mod health;
mod identity;
mod install;
mod lifecycle;
mod outcome;
mod provider;
mod release;
mod replay;
mod validate;

pub use context::{EnvironmentSnapshot, PlanningContext, ProbeContext};
pub use descriptor::{BackendDescriptor, Capability, CapabilitySet};
pub use error::{
    BackendError, BackendErrorCode, InvalidRequestReason, NotInstalledReason, OutputReason,
};
pub use execution::BackendExecution;
pub use health::{
    HealthProbe, HealthReport, HealthStatus, PreparationPolicy, PreparationRequest,
    RequiredToolchain,
};
pub use identity::{
    ArgumentName, BackendId, BackendVersion, CrateName, HarnessName, HostTarget, Installation,
    NativeTarget, ToolchainName,
};
pub use install::{DownloadLimits, InstallPlan, InstallRequest, InstallStep, MAX_DOWNLOAD_BYTES};
pub use lifecycle::BackendLifecycle;
pub use outcome::{
    BackendArgument, BackendRunRequest, BackendRunResult, DiscoveryRequest, ExpectedArtefact,
    ProofStatus, ReplayRequest, ReplayResult, RunPlan, RunTarget, StatusReason, TargetOutcome,
};
pub use provider::BackendProvider;
pub use release::{
    ChecksumPins, HttpsUrl, ReleaseArtefact, ReleaseSource, ReleaseSourcePolicy, ResolvedRelease,
    Sha256Digest, VersionRequest,
};
pub use replay::BackendReplay;
pub use validate::{
    ProviderContractError, interpret_runner_failure, validate_provider, validate_run_plan,
};

#[cfg(test)]
#[path = "install_plan_tests.rs"]
mod install_plan_tests;
#[cfg(test)]
#[path = "outcome_tests.rs"]
mod outcome_tests;
#[cfg(test)]
#[path = "plan_validation_tests.rs"]
mod plan_validation_tests;
#[cfg(test)]
#[path = "provider_validation_tests.rs"]
mod provider_validation_tests;
