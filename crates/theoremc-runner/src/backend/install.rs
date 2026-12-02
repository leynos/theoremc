//! Install plans and their validation.
//!
//! An install plan is data: downloads, extractions, directory normalizations,
//! and command steps. Nothing in this module performs I/O. `InstallPlan::validate`
//! rejects a plan whose release source, digest, download bounds, or paths the
//! production policy cannot accept.

use std::time::Duration;

use camino::Utf8Path;

use super::context::PlanningContext;
use super::error::{BackendError, InvalidRequestReason};
use super::release::{ReleaseArtefact, ReleaseSourcePolicy, ResolvedRelease};
use crate::CommandSpec;

/// The largest archive a download may accept.
pub const MAX_DOWNLOAD_BYTES: u64 = 2 * 1024 * 1024 * 1024;

/// Bounds for one download.
///
/// # Examples
///
/// ```
/// use std::time::Duration;
/// use theoremc_runner::backend::DownloadLimits;
///
/// let limits = DownloadLimits::new(1024, Duration::from_secs(15), Duration::from_secs(300));
/// assert!(limits.are_within_bounds());
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct DownloadLimits {
    /// The maximum number of bytes to accept.
    pub max_bytes: u64,
    /// The connection timeout.
    pub connect_timeout: Duration,
    /// The total transfer deadline.
    pub total_timeout: Duration,
}

impl DownloadLimits {
    /// Build download bounds.
    #[must_use]
    pub const fn new(max_bytes: u64, connect_timeout: Duration, total_timeout: Duration) -> Self {
        Self {
            max_bytes,
            connect_timeout,
            total_timeout,
        }
    }

    /// Return whether the bounds are positive and within the archive ceiling.
    #[must_use]
    pub const fn are_within_bounds(&self) -> bool {
        self.max_bytes > 0
            && self.max_bytes <= MAX_DOWNLOAD_BYTES
            && !self.connect_timeout.is_zero()
            && !self.total_timeout.is_zero()
    }
}

/// One step of an install plan.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum InstallStep {
    /// Download one artefact with bounded transfer.
    Download {
        /// The artefact to download.
        artefact: ReleaseArtefact,
        /// The transfer bounds.
        limits: DownloadLimits,
    },
    /// Extract an archive into a destination.
    Extract {
        /// The archive, relative to the staging root.
        archive: camino::Utf8PathBuf,
        /// The destination, relative to the staging root.
        destination: camino::Utf8PathBuf,
    },
    /// Normalize the extracted tree to its expected root.
    Normalize {
        /// The expected root, relative to the staging root.
        expected_root: camino::Utf8PathBuf,
    },
    /// Run one command.
    Command(CommandSpec),
}

/// An ordered install plan.
///
/// # Examples
///
/// ```
/// use theoremc_runner::backend::{InstallPlan, ReleaseSourcePolicy};
///
/// let plan = InstallPlan::new(Vec::new());
/// assert!(plan.validate(&ReleaseSourcePolicy::https_only()).is_ok());
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct InstallPlan {
    /// The ordered steps.
    steps: Vec<InstallStep>,
}

impl InstallPlan {
    /// Build a plan from its steps.
    #[must_use]
    pub const fn new(steps: Vec<InstallStep>) -> Self {
        Self { steps }
    }

    /// Return the plan's steps.
    #[must_use]
    pub fn steps(&self) -> &[InstallStep] {
        &self.steps
    }

    /// Validate the plan against the release-source policy.
    ///
    /// # Errors
    ///
    /// Returns [`BackendError::InvalidRequest`] for a disallowed source, an
    /// invalid digest, out-of-bounds download limits, an unsafe relative path,
    /// or a command that is not an absolute, UTF-8 argument vector within the
    /// retention ceiling.
    pub fn validate(&self, policy: &ReleaseSourcePolicy) -> Result<(), BackendError> {
        for step in &self.steps {
            validate_step(step, *policy)?;
        }
        Ok(())
    }
}

/// Validate one install step.
fn validate_step(step: &InstallStep, policy: ReleaseSourcePolicy) -> Result<(), BackendError> {
    match step {
        InstallStep::Download { artefact, limits } => validate_download(artefact, *limits, policy),
        InstallStep::Extract {
            archive,
            destination,
        } => {
            validate_relative(archive)?;
            validate_relative(destination)
        }
        InstallStep::Normalize { expected_root } => validate_relative(expected_root),
        InstallStep::Command(spec) => super::validate::validate_command_spec(spec),
    }
}

/// Validate one download's source, digest, and bounds.
fn validate_download(
    artefact: &ReleaseArtefact,
    limits: DownloadLimits,
    policy: ReleaseSourcePolicy,
) -> Result<(), BackendError> {
    if !policy.accepts(&artefact.source) {
        return Err(invalid(InvalidRequestReason::ReleaseSource));
    }
    if !artefact.sha256.is_valid() {
        return Err(invalid(InvalidRequestReason::Digest));
    }
    if !limits.are_within_bounds() {
        return Err(invalid(InvalidRequestReason::DownloadLimits));
    }
    Ok(())
}

/// Reject a path that is absolute, empty, or escapes its root.
fn validate_relative(path: &Utf8Path) -> Result<(), BackendError> {
    super::validate::is_safe_relative(path)
        .then_some(())
        .ok_or_else(|| invalid(InvalidRequestReason::InstallPath))
}

/// Build an invalid-request error.
const fn invalid(reason: InvalidRequestReason) -> BackendError {
    BackendError::InvalidRequest { reason }
}

/// What a provider is asked to install.
///
/// # Examples
///
/// ```
/// use theoremc_runner::backend::{
///     BackendId, BackendVersion, EnvironmentSnapshot, HostTarget, InstallRequest,
///     PlanningContext, ReleaseSourcePolicy, ResolvedRelease,
/// };
///
/// let release = ResolvedRelease::new(BackendId::new("fake"), BackendVersion::new("1.2.3"));
/// let environment = EnvironmentSnapshot::default();
/// let sources = ReleaseSourcePolicy::https_only();
/// let planning = PlanningContext::new(
///     &environment,
///     HostTarget::new("x86-linux"),
///     camino::Utf8Path::new("/work"),
///     &sources,
/// );
/// let request = InstallRequest::new(
///     &release,
///     &planning,
///     camino::Utf8Path::new("/work/staging"),
/// );
/// assert_eq!(request.staging_root.as_str(), "/work/staging");
/// ```
#[derive(Debug, Clone, Copy)]
pub struct InstallRequest<'a> {
    /// The release to install.
    pub release: &'a ResolvedRelease,
    /// The planning inputs.
    pub planning: &'a PlanningContext<'a>,
    /// The staging root every path is relative to.
    pub staging_root: &'a Utf8Path,
}

impl<'a> InstallRequest<'a> {
    /// Build an install request.
    #[must_use]
    pub const fn new(
        release: &'a ResolvedRelease,
        planning: &'a PlanningContext<'a>,
        staging_root: &'a Utf8Path,
    ) -> Self {
        Self {
            release,
            planning,
            staging_root,
        }
    }
}
