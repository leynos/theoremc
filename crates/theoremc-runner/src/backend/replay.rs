//! Backend replay: replay planning and result parsing.

use super::context::PlanningContext;
use super::error::BackendError;
use super::identity::Installation;
use super::outcome::{ReplayRequest, ReplayResult, RunPlan};
use crate::CommandOutput;

/// Replay planning and result parsing.
pub trait BackendReplay: Send + Sync {
    /// Plan a replay of one failed artefact.
    ///
    /// # Errors
    ///
    /// Returns [`BackendError`] when replay cannot be planned.
    fn plan_replay(
        &self,
        planning: &PlanningContext<'_>,
        installation: &Installation,
        request: &ReplayRequest,
    ) -> Result<RunPlan, BackendError>;

    /// Parse a replay's output.
    ///
    /// # Errors
    ///
    /// Returns [`BackendError::UnexpectedOutput`] when the output is
    /// unrecognized.
    fn parse_replay(
        &self,
        request: &ReplayRequest,
        output: &CommandOutput,
    ) -> Result<ReplayResult, BackendError>;
}
