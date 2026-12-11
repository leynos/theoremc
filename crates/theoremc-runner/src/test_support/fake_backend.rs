//! A fake proof backend that exercises every provider capability.
//!
//! The backend reads only its injected [`EnvironmentSnapshot`] and probes only
//! through the injected runner. It models the documented prover-tools
//! behaviours a real backend needs: a version probe during discovery, a
//! toolchain check whose absence preparation answers, one proof-file command,
//! and a playback command.

use camino::Utf8PathBuf;

use super::fake_protocol::{parse_outcomes, run_arguments};
use crate::backend::{
    BackendArgument, BackendDescriptor, BackendError, BackendExecution, BackendId,
    BackendLifecycle, BackendProvider, BackendReplay, BackendRunRequest, BackendRunResult,
    BackendVersion, Capability, CapabilitySet, DiscoveryRequest, DownloadLimits,
    EnvironmentSnapshot, ExpectedArtefact, HealthProbe, HealthReport, HealthStatus, HostTarget,
    InstallPlan, InstallRequest, InstallStep, Installation, NotInstalledReason, OutputReason,
    PlanningContext, PreparationPolicy, PreparationRequest, ProbeContext, ReleaseArtefact,
    ReleaseSource, ReplayRequest, ReplayResult, RequiredToolchain, ResolvedRelease, RunPlan,
    Sha256Digest, ToolchainName, VersionRequest,
};
use crate::{
    CommandError, CommandOutput, CommandRequest, CommandSpec, DeliveryMode,
    ProtectedInputDeclaration, StreamLimit,
};

/// The environment variable that selects the fake installation root.
pub const FAKE_HOME: &str = "FAKE_HOME";

/// The default fake installation root.
pub const DEFAULT_FAKE_HOME: &str = "/opt/fake";

/// The version every fake probe reports.
pub const FAKE_VERSION: &str = "1.2.3";

/// A fake provider for behavioural tests.
///
/// # Examples
///
/// ```
/// use theoremc_runner::backend::{
///     BackendProvider, EnvironmentSnapshot, HostTarget, PlanningContext, ProbeContext,
///     ReleaseSourcePolicy,
/// };
/// use theoremc_runner::test_support::FakeBackend;
/// use theoremc_runner::{CommandError, CommandOutput, CommandRequest, CommandRunner};
///
/// struct Never;
/// impl CommandRunner for Never {
///     fn run(&self, _request: &CommandRequest<'_>) -> Result<CommandOutput, CommandError> {
///         Err(CommandError::CancelledBeforeStart)
///     }
/// }
///
/// let environment = EnvironmentSnapshot::from_pairs([("FAKE_HOME", "/opt/fake")]);
/// let backend = FakeBackend::new(environment.clone());
/// assert_eq!(backend.descriptor().id.as_str(), "fake");
/// let sources = ReleaseSourcePolicy::https_only();
/// let planning = PlanningContext::new(
///     &environment,
///     HostTarget::new("x86-linux"),
///     camino::Utf8Path::new("/work"),
///     &sources,
/// );
/// let probe = ProbeContext::new(&planning, &Never);
/// assert!(backend.lifecycle().discover(&probe, &Default::default()).is_err());
/// ```
pub struct FakeBackend {
    /// The declared descriptor.
    descriptor: BackendDescriptor,
    /// The injected environment.
    environment: EnvironmentSnapshot,
    /// Whether replay is offered.
    replay: bool,
}

impl FakeBackend {
    /// Build a fake backend that offers replay.
    #[must_use]
    pub fn new(environment: EnvironmentSnapshot) -> Self {
        Self {
            descriptor: descriptor(),
            environment,
            replay: true,
        }
    }

    /// Build a fake backend that offers no replay.
    #[must_use]
    pub fn without_replay(environment: EnvironmentSnapshot) -> Self {
        Self {
            descriptor: descriptor(),
            environment,
            replay: false,
        }
    }

    /// Return the installation root this backend uses.
    #[must_use]
    pub fn home(&self) -> Utf8PathBuf {
        Utf8PathBuf::from(self.environment.get(FAKE_HOME).unwrap_or(DEFAULT_FAKE_HOME))
    }

    /// Return the program path this backend probes.
    #[must_use]
    pub fn program(&self) -> Utf8PathBuf {
        self.home().join("bin").join("fake")
    }

    /// Build a probe command with the fake environment.
    fn probe_command(&self, mode: &str) -> CommandSpec {
        let home = self.home();
        CommandSpec::new(
            self.program().into_std_path_buf(),
            ["--version"],
            home.clone().into_std_path_buf(),
        )
        .with_env([(FAKE_HOME, home.as_str()), ("FAKE_MODE", mode)])
    }

    /// Run one probe and return its output.
    fn probe(probe: &ProbeContext<'_>, spec: &CommandSpec) -> Result<CommandOutput, BackendError> {
        let mut request = CommandRequest::new(spec);
        if let Some(cancellation) = probe.cancellation {
            request = request.with_cancellation(cancellation);
        }
        probe.runner.run(&request).map_err(map_command_error)
    }

    /// Return the installation one successful probe describes.
    fn installation(&self) -> Installation {
        Installation::new(
            BackendId::new("fake"),
            BackendVersion::new(FAKE_VERSION),
            self.home(),
            self.program(),
        )
    }
}

/// Map a runner failure onto a backend error.
fn map_command_error(error: CommandError) -> BackendError {
    match &error {
        CommandError::Spawn { .. } => BackendError::NotInstalled {
            reason: NotInstalledReason::MissingProgram,
        },
        _ => BackendError::Command(Box::new(error)),
    }
}

/// The fake provider's descriptor.
fn descriptor() -> BackendDescriptor {
    let mut capabilities = CapabilitySet::new();
    capabilities.insert(Capability::Install);
    capabilities.insert(Capability::Preparation);
    capabilities.insert(Capability::SuiteExecution);
    capabilities.insert(Capability::ProofFileExecution);
    BackendDescriptor::new(BackendId::new("fake"), "Fake", capabilities)
}

impl BackendProvider for FakeBackend {
    fn descriptor(&self) -> &BackendDescriptor {
        &self.descriptor
    }

    fn lifecycle(&self) -> &dyn BackendLifecycle {
        self
    }

    fn execution(&self) -> Option<&dyn BackendExecution> {
        Some(self)
    }

    fn replay(&self) -> Option<&dyn BackendReplay> {
        self.replay.then_some(self as &dyn BackendReplay)
    }
}

impl BackendLifecycle for FakeBackend {
    fn discover(
        &self,
        probe: &ProbeContext<'_>,
        _request: &DiscoveryRequest,
    ) -> Result<Installation, BackendError> {
        let output = Self::probe(probe, &self.probe_command("discover"))?;
        let stdout = String::from_utf8_lossy(&output.stdout.bytes);
        if !stdout.lines().any(|line| line.starts_with("fake ")) {
            return Err(BackendError::UnexpectedOutput {
                reason: OutputReason::Unrecognized,
            });
        }
        Ok(self.installation())
    }

    fn resolve(&self, request: &VersionRequest) -> Result<ResolvedRelease, BackendError> {
        let host = HostTarget::current();
        let digest = request
            .checksums
            .get(&host)
            .cloned()
            .unwrap_or_else(|| Sha256Digest::new("a".repeat(64)));
        let mut release = ResolvedRelease::new(BackendId::new("fake"), request.version.clone());
        release.insert_artefact(
            host,
            ReleaseArtefact::new(
                ReleaseSource::Https(crate::backend::HttpsUrl::new(
                    "https://example.invalid/fake.zip",
                )),
                digest,
            ),
        );
        Ok(release)
    }

    fn plan_install(&self, request: &InstallRequest<'_>) -> Result<InstallPlan, BackendError> {
        let host = HostTarget::current();
        let Some(artefact) = request.release.artefacts.get(&host).cloned() else {
            return Err(BackendError::UnsupportedHost { host });
        };
        let home = self.home();
        let command = CommandSpec::new(
            self.program().into_std_path_buf(),
            ["install"],
            request.staging_root.as_std_path().to_path_buf(),
        )
        .with_env([(FAKE_HOME, home.as_str()), ("FAKE_MODE", "install")]);
        Ok(InstallPlan::new(vec![
            InstallStep::Download {
                artefact,
                limits: DownloadLimits::new(
                    1024 * 1024,
                    std::time::Duration::from_secs(15),
                    std::time::Duration::from_secs(300),
                ),
            },
            InstallStep::Extract {
                archive: Utf8PathBuf::from("archive.zip"),
                destination: Utf8PathBuf::from("staging"),
            },
            InstallStep::Normalize {
                expected_root: Utf8PathBuf::from("staging/fake"),
            },
            InstallStep::Command(command),
        ]))
    }

    fn check(
        &self,
        probe: &ProbeContext<'_>,
        _installation: &Installation,
    ) -> Result<HealthReport, BackendError> {
        let output = Self::probe(probe, &self.probe_command("check"))?;
        let stdout = String::from_utf8_lossy(&output.stdout.bytes);
        if !stdout.lines().any(|line| line.starts_with("fake ")) {
            return Err(BackendError::UnexpectedOutput {
                reason: OutputReason::Unrecognized,
            });
        }
        let toolchain_missing = stdout.lines().any(|line| line == "toolchain missing");
        Ok(HealthReport::new(
            vec![HealthProbe::new("version", true, None)],
            Some(RequiredToolchain::new(
                ToolchainName::new("rust"),
                !toolchain_missing,
            )),
            if toolchain_missing {
                HealthStatus::MissingToolchain
            } else {
                HealthStatus::Healthy
            },
        ))
    }

    fn plan_preparation(
        &self,
        request: &PreparationRequest<'_>,
    ) -> Result<InstallPlan, BackendError> {
        if request.health.status == HealthStatus::Healthy {
            return Ok(InstallPlan::new(Vec::new()));
        }
        if request.policy == PreparationPolicy::ReportOnly {
            return Ok(InstallPlan::new(Vec::new()));
        }
        let home = self.home();
        let command = CommandSpec::new(
            self.program().into_std_path_buf(),
            ["toolchain", "install"],
            home.clone().into_std_path_buf(),
        )
        .with_env([(FAKE_HOME, home.as_str()), ("FAKE_MODE", "prepare")]);
        Ok(InstallPlan::new(vec![InstallStep::Command(command)]))
    }
}

impl BackendExecution for FakeBackend {
    fn plan_run(
        &self,
        planning: &PlanningContext<'_>,
        installation: &Installation,
        request: &BackendRunRequest,
    ) -> Result<RunPlan, BackendError> {
        let args = run_arguments(request);
        let home = self.home();
        let mut command = CommandSpec::new(
            installation.program.clone().into_std_path_buf(),
            args,
            planning.workspace_root.as_std_path().to_path_buf(),
        )
        .with_stdout(StreamLimit::backend_default())
        .with_stderr(StreamLimit::backend_default())
        .with_env([(FAKE_HOME, home.as_str()), ("FAKE_MODE", "run")]);
        for argument in &request.arguments {
            if let BackendArgument::ProtectedSecret { name, input_ref } = argument {
                command = command.with_protected_input(ProtectedInputDeclaration::new(
                    name.clone(),
                    *input_ref,
                    DeliveryMode::Stdin,
                ));
            }
        }
        let plan = RunPlan::new(command)
            .with_artefact(ExpectedArtefact::new("verdict.txt", "the fake verdict"));
        crate::backend::validate_run_plan(&plan)?;
        Ok(plan)
    }

    fn parse_run(
        &self,
        request: &BackendRunRequest,
        output: &CommandOutput,
    ) -> Result<BackendRunResult, BackendError> {
        parse_outcomes(output, request)
    }
}

impl BackendReplay for FakeBackend {
    fn plan_replay(
        &self,
        planning: &PlanningContext<'_>,
        installation: &Installation,
        request: &ReplayRequest,
    ) -> Result<RunPlan, BackendError> {
        let home = self.home();
        let command = CommandSpec::new(
            installation.program.clone().into_std_path_buf(),
            [String::from("replay"), request.artefact.as_str().to_owned()],
            planning.workspace_root.as_std_path().to_path_buf(),
        )
        .with_stdout(StreamLimit::backend_default())
        .with_stderr(StreamLimit::backend_default())
        .with_env([(FAKE_HOME, home.as_str()), ("FAKE_MODE", "replay")]);
        let plan = RunPlan::new(command);
        crate::backend::validate_run_plan(&plan)?;
        Ok(plan)
    }

    fn parse_replay(
        &self,
        request: &ReplayRequest,
        _output: &CommandOutput,
    ) -> Result<ReplayResult, BackendError> {
        Ok(ReplayResult::new(vec![request.artefact.clone()]))
    }
}

#[cfg(test)]
#[path = "fake_backend_tests.rs"]
mod tests;
