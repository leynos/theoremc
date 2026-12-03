//! Backend lifecycle: discovery, release resolution, installation, and health.

use super::context::ProbeContext;
use super::error::BackendError;
use super::health::{HealthReport, PreparationRequest};
use super::identity::Installation;
use super::install::{InstallPlan, InstallRequest};
use super::outcome::DiscoveryRequest;
use super::release::{ResolvedRelease, VersionRequest};

/// Discovery, release resolution, installation planning, and health checks.
pub trait BackendLifecycle: Send + Sync {
    /// Discover an installation, probing only through the injected runner.
    ///
    /// # Errors
    ///
    /// Returns [`BackendError`] when no installation is usable.
    fn discover(
        &self,
        probe: &ProbeContext<'_>,
        request: &DiscoveryRequest,
    ) -> Result<Installation, BackendError>;

    /// Resolve an exact version to its host artefacts.
    ///
    /// # Errors
    ///
    /// Returns [`BackendError`] when the version has no supported release.
    fn resolve(&self, request: &VersionRequest) -> Result<ResolvedRelease, BackendError>;

    /// Plan an installation of a resolved release.
    ///
    /// # Errors
    ///
    /// Returns [`BackendError`] when the release cannot be installed here.
    fn plan_install(&self, request: &InstallRequest<'_>) -> Result<InstallPlan, BackendError>;

    /// Check an installation's health.
    ///
    /// # Errors
    ///
    /// Returns [`BackendError`] when the check itself cannot run.
    fn check(
        &self,
        probe: &ProbeContext<'_>,
        installation: &Installation,
    ) -> Result<HealthReport, BackendError>;

    /// Plan post-install preparation.
    ///
    /// # Errors
    ///
    /// Returns [`BackendError`] when preparation cannot be planned.
    fn plan_preparation(
        &self,
        request: &PreparationRequest<'_>,
    ) -> Result<InstallPlan, BackendError>;
}
