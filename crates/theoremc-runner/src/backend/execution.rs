//! Backend execution: run planning and result parsing.

use super::context::PlanningContext;
use super::error::BackendError;
use super::identity::Installation;
use super::outcome::{BackendRunRequest, BackendRunResult, RunPlan};
use crate::CommandOutput;

/// Run planning and result parsing.
pub trait BackendExecution: Send + Sync {
    /// Plan one run as an argument vector.
    ///
    /// # Errors
    ///
    /// Returns [`BackendError`] for an undeclared target or an unplannable run.
    fn plan_run(
        &self,
        planning: &PlanningContext<'_>,
        installation: &Installation,
        request: &BackendRunRequest,
    ) -> Result<RunPlan, BackendError>;

    /// Parse one command's output into per-target outcomes.
    ///
    /// # Errors
    ///
    /// Returns [`BackendError::UnexpectedOutput`] when the output does not match
    /// the provider's protocol.
    fn parse_run(
        &self,
        request: &BackendRunRequest,
        output: &CommandOutput,
    ) -> Result<BackendRunResult, BackendError>;
}
