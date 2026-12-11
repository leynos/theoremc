//! Health reports and post-install preparation.
//!
//! A health report records one probe per check and distinguishes a missing
//! Rust toolchain from a generally unhealthy installation, because preparation
//! has a specific answer for the first.

use super::context::PlanningContext;
use super::identity::{Installation, ToolchainName};

/// One health probe's result.
///
/// # Examples
///
/// ```
/// use theoremc_runner::backend::HealthProbe;
///
/// let probe = HealthProbe::new("version", true, None);
/// assert!(probe.healthy);
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct HealthProbe {
    /// The probe's name.
    pub name: String,
    /// Whether the probe passed.
    pub healthy: bool,
    /// Optional detail for a failed probe.
    pub detail: Option<String>,
}

impl HealthProbe {
    /// Build a probe result.
    #[must_use]
    pub fn new(name: impl Into<String>, healthy: bool, detail: Option<String>) -> Self {
        Self {
            name: name.into(),
            healthy,
            detail,
        }
    }
}

/// The Rust toolchain a backend needs and whether it is installed.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct RequiredToolchain {
    /// The toolchain's name.
    pub name: ToolchainName,
    /// Whether the toolchain is installed.
    pub installed: bool,
}

impl RequiredToolchain {
    /// Record one toolchain's state.
    #[must_use]
    pub const fn new(name: ToolchainName, installed: bool) -> Self {
        Self { name, installed }
    }
}

/// The overall health of an installation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum HealthStatus {
    /// Every probe passed.
    Healthy,
    /// The installation works but a required toolchain is missing.
    MissingToolchain,
    /// At least one probe failed.
    Unhealthy,
}

/// The result of checking one installation.
///
/// # Examples
///
/// ```
/// use theoremc_runner::backend::{HealthReport, HealthStatus};
///
/// let report = HealthReport::new(Vec::new(), None, HealthStatus::Healthy);
/// assert_eq!(report.status, HealthStatus::Healthy);
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct HealthReport {
    /// The individual probe results.
    pub probes: Vec<HealthProbe>,
    /// The required toolchain's state, when the backend names one.
    pub required_toolchain: Option<RequiredToolchain>,
    /// The overall status.
    pub status: HealthStatus,
}

impl HealthReport {
    /// Build a health report.
    #[must_use]
    pub const fn new(
        probes: Vec<HealthProbe>,
        required_toolchain: Option<RequiredToolchain>,
        status: HealthStatus,
    ) -> Self {
        Self {
            probes,
            required_toolchain,
            status,
        }
    }
}

/// How preparation may change the host.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum PreparationPolicy {
    /// Preparation may install a missing Rust toolchain.
    AllowToolchainInstall,
    /// Preparation must only report what it would do.
    ReportOnly,
}

/// What a provider is asked to prepare after installation.
///
/// # Examples
///
/// ```
/// use theoremc_runner::backend::{
///     BackendId, BackendVersion, EnvironmentSnapshot, HealthReport, HealthStatus,
///     HostTarget, Installation, PlanningContext, PreparationPolicy,
///     PreparationRequest, ReleaseSourcePolicy,
/// };
///
/// let installation = Installation::new(
///     BackendId::new("fake"),
///     BackendVersion::new("1.2.3"),
///     "/opt/fake",
///     "/opt/fake/bin/fake",
/// );
/// let health = HealthReport::new(Vec::new(), None, HealthStatus::Healthy);
/// let environment = EnvironmentSnapshot::default();
/// let sources = ReleaseSourcePolicy::https_only();
/// let planning = PlanningContext::new(
///     &environment,
///     HostTarget::new("x86-linux"),
///     camino::Utf8Path::new("/work"),
///     &sources,
/// );
/// let request = PreparationRequest::new(&installation, &health, &planning, PreparationPolicy::ReportOnly);
/// assert_eq!(request.installation.program.as_str(), "/opt/fake/bin/fake");
/// ```
#[derive(Debug, Clone, Copy)]
pub struct PreparationRequest<'a> {
    /// The installation to prepare.
    pub installation: &'a Installation,
    /// The health report preparation responds to.
    pub health: &'a HealthReport,
    /// The planning inputs.
    pub planning: &'a PlanningContext<'a>,
    /// What preparation may change.
    pub policy: PreparationPolicy,
}

impl<'a> PreparationRequest<'a> {
    /// Build a preparation request.
    #[must_use]
    pub const fn new(
        installation: &'a Installation,
        health: &'a HealthReport,
        planning: &'a PlanningContext<'a>,
        policy: PreparationPolicy,
    ) -> Self {
        Self {
            installation,
            health,
            planning,
            policy,
        }
    }
}
