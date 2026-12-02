//! Run requests, plans, and per-target proof outcomes.
//!
//! Outcomes use the six terminal statuses ADR-0007 invariant 10 fixes, with an
//! optional reason. A runner failure that leaves partial evidence is reported as
//! `Undetermined` with a reason rather than flattened into an execution error.

use camino::{Utf8Path, Utf8PathBuf};

use super::identity::{ArgumentName, HarnessName, NativeTarget};
use crate::{CommandSpec, ProtectedInputName, ProtectedInputRef};

/// What a provider is asked to discover.
///
/// # Examples
///
/// ```
/// use theoremc_runner::backend::DiscoveryRequest;
///
/// let request = DiscoveryRequest::default();
/// assert!(request.configured_program.is_none());
/// ```
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct DiscoveryRequest {
    /// A program path the caller configured explicitly.
    pub configured_program: Option<Utf8PathBuf>,
    /// A managed installation root the caller configured.
    pub managed_root: Option<Utf8PathBuf>,
}

/// What a run asks the backend to prove.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum RunTarget {
    /// A theorem suite, optionally restricted to named harnesses.
    Suite {
        /// The harnesses to run; empty means every harness.
        harnesses: Vec<HarnessName>,
    },
    /// One raw proof file.
    ProofFile(Utf8PathBuf),
}

impl RunTarget {
    /// Return the native targets this request can report.
    #[must_use]
    pub fn native_targets(&self) -> Vec<NativeTarget> {
        match self {
            Self::Suite { harnesses } if harnesses.is_empty() => Vec::new(),
            Self::Suite { harnesses } => harnesses
                .iter()
                .map(|harness| NativeTarget::new(harness.as_str()))
                .collect(),
            Self::ProofFile(path) => vec![NativeTarget::new(path.as_str())],
        }
    }
}

/// One backend argument.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum BackendArgument {
    /// A public name and value that may enter the argument vector.
    Public {
        /// The argument's name.
        name: ArgumentName,
        /// The public value.
        value: String,
    },
    /// A declaration that a protected input supplies the value.
    ProtectedSecret {
        /// The protected input's public name.
        name: ProtectedInputName,
        /// The reference bound by the request's channel.
        input_ref: ProtectedInputRef,
    },
}

/// One run request.
///
/// # Examples
///
/// ```
/// use theoremc_runner::backend::{BackendRunRequest, RunTarget};
/// use camino::Utf8PathBuf;
///
/// let request = BackendRunRequest::new(RunTarget::ProofFile(Utf8PathBuf::from("proof.rs")));
/// assert_eq!(request.target.native_targets()[0].as_str(), "proof.rs");
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct BackendRunRequest {
    /// What to run.
    pub target: RunTarget,
    /// The backend arguments.
    pub arguments: Vec<BackendArgument>,
}

impl BackendRunRequest {
    /// Build a run request with no arguments.
    #[must_use]
    pub const fn new(target: RunTarget) -> Self {
        Self {
            target,
            arguments: Vec::new(),
        }
    }

    /// Add one backend argument.
    #[must_use]
    pub fn with_argument(mut self, argument: BackendArgument) -> Self {
        self.arguments.push(argument);
        self
    }
}

/// One artefact a run is expected to produce.
///
/// # Examples
///
/// ```
/// use theoremc_runner::backend::ExpectedArtefact;
///
/// let artefact = ExpectedArtefact::new("verdict.json", "the machine-readable verdict");
/// assert_eq!(artefact.path.as_str(), "verdict.json");
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct ExpectedArtefact {
    /// The artefact's path, relative to the run directory.
    pub path: Utf8PathBuf,
    /// What the artefact contains.
    pub description: String,
}

impl ExpectedArtefact {
    /// Build an expected artefact.
    #[must_use]
    pub fn new(path: impl Into<Utf8PathBuf>, description: impl Into<String>) -> Self {
        Self {
            path: path.into(),
            description: description.into(),
        }
    }
}

/// One command plan and the artefacts it should leave behind.
///
/// # Examples
///
/// ```
/// use theoremc_runner::backend::RunPlan;
/// use theoremc_runner::CommandSpec;
///
/// let plan = RunPlan::new(CommandSpec::new("/bin/true", Vec::<String>::new(), "/tmp"));
/// assert!(plan.artefacts.is_empty());
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct RunPlan {
    /// The command to run.
    pub command: CommandSpec,
    /// The artefacts the command should produce.
    pub artefacts: Vec<ExpectedArtefact>,
}

impl RunPlan {
    /// Build a plan with no expected artefacts.
    #[must_use]
    pub const fn new(command: CommandSpec) -> Self {
        Self {
            command,
            artefacts: Vec::new(),
        }
    }

    /// Add one expected artefact.
    #[must_use]
    pub fn with_artefact(mut self, artefact: ExpectedArtefact) -> Self {
        self.artefacts.push(artefact);
        self
    }
}

/// A terminal proof status.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum ProofStatus {
    /// The obligation was proved.
    Proved,
    /// The obligation was falsified.
    Falsified,
    /// The obligation was unreachable.
    Unreachable,
    /// No verdict was reached.
    Undetermined,
    /// The backend cannot express the obligation.
    Unsupported,
    /// The verifier or runner failed operationally.
    ExecutionError,
}

/// Why a target has no definite verdict.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum StatusReason {
    /// Verifier resources were exhausted.
    ResourceExhaustion,
    /// The command exceeded its deadline.
    TimedOut,
    /// The caller cancelled the run.
    Cancelled,
    /// The retained output was truncated before the verdict.
    OutputTruncated,
}

/// One target's outcome.
///
/// # Examples
///
/// ```
/// use theoremc_runner::backend::{NativeTarget, ProofStatus, TargetOutcome};
///
/// let outcome = TargetOutcome::new(NativeTarget::new("proof.rs"), ProofStatus::Proved, None);
/// assert_eq!(outcome.status, ProofStatus::Proved);
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct TargetOutcome {
    /// The target the backend reported.
    pub native_target: NativeTarget,
    /// The terminal status.
    pub status: ProofStatus,
    /// Why the status is not definite.
    pub reason: Option<StatusReason>,
}

impl TargetOutcome {
    /// Build one target's outcome.
    #[must_use]
    pub const fn new(
        native_target: NativeTarget,
        status: ProofStatus,
        reason: Option<StatusReason>,
    ) -> Self {
        Self {
            native_target,
            status,
            reason,
        }
    }
}

/// Every target's outcome from one run.
///
/// # Examples
///
/// ```
/// use theoremc_runner::backend::{BackendRunResult, TargetOutcome};
///
/// let result = BackendRunResult::new(Vec::<TargetOutcome>::new(), false);
/// assert!(!result.partial);
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct BackendRunResult {
    /// The per-target outcomes.
    pub outcomes: Vec<TargetOutcome>,
    /// Whether the run stopped before covering every target.
    pub partial: bool,
}

impl BackendRunResult {
    /// Build a run result.
    #[must_use]
    pub const fn new(outcomes: Vec<TargetOutcome>, partial: bool) -> Self {
        Self { outcomes, partial }
    }

    /// Report every requested target as undetermined with one reason.
    #[must_use]
    pub fn undetermined(targets: &[NativeTarget], reason: StatusReason) -> Self {
        let outcomes = targets
            .iter()
            .map(|target| {
                TargetOutcome::new(target.clone(), ProofStatus::Undetermined, Some(reason))
            })
            .collect();
        Self::new(outcomes, true)
    }
}

/// What a replay asks for.
///
/// # Examples
///
/// ```
/// use theoremc_runner::backend::{BackendRunRequest, ReplayRequest, RunTarget};
/// use camino::Utf8PathBuf;
///
/// let run = BackendRunRequest::new(RunTarget::ProofFile(Utf8PathBuf::from("proof.rs")));
/// let replay = ReplayRequest::new(run, "playback.rs");
/// assert_eq!(replay.artefact.as_str(), "playback.rs");
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct ReplayRequest {
    /// The run that produced the failure.
    pub run: BackendRunRequest,
    /// The failing artefact to replay.
    pub artefact: Utf8PathBuf,
}

impl ReplayRequest {
    /// Build a replay request.
    #[must_use]
    pub fn new(run: BackendRunRequest, artefact: impl Into<Utf8PathBuf>) -> Self {
        Self {
            run,
            artefact: artefact.into(),
        }
    }

    /// Return the replay artefact's path.
    #[must_use]
    pub fn artefact_path(&self) -> &Utf8Path {
        &self.artefact
    }
}

/// The artefacts a replay produced.
///
/// # Examples
///
/// ```
/// use theoremc_runner::backend::ReplayResult;
///
/// let result = ReplayResult::new(Vec::new());
/// assert!(result.artefacts.is_empty());
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct ReplayResult {
    /// The generated artefacts.
    pub artefacts: Vec<Utf8PathBuf>,
}

impl ReplayResult {
    /// Build a replay result.
    #[must_use]
    pub const fn new(artefacts: Vec<Utf8PathBuf>) -> Self {
        Self { artefacts }
    }
}
