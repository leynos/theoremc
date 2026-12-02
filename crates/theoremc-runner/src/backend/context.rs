//! Injected planning and probe contexts.
//!
//! Planning methods are pure functions of their inputs, so they receive an
//! immutable environment snapshot, the host target, the workspace root, and the
//! release-source policy. Only discovery and health checks receive the injected
//! command runner, through a probe context that may also carry the caller's
//! cancellation signal.

use std::collections::BTreeMap;

use camino::{Utf8Path, Utf8PathBuf};

use super::identity::HostTarget;
use super::release::ReleaseSourcePolicy;
use crate::{CancellationSignal, CommandRunner};

/// The environment values a provider may read.
///
/// Nothing in this type reads or mutates the process environment; the
/// composition root supplies the snapshot.
///
/// # Examples
///
/// ```
/// use theoremc_runner::backend::EnvironmentSnapshot;
///
/// let environment = EnvironmentSnapshot::from_pairs([("FAKE_HOME", "/opt/fake")]);
/// assert_eq!(environment.get("FAKE_HOME"), Some("/opt/fake"));
/// ```
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct EnvironmentSnapshot {
    /// The environment values.
    values: BTreeMap<String, String>,
}

impl EnvironmentSnapshot {
    /// Build a snapshot from key-value pairs.
    #[must_use]
    pub fn from_pairs<I, K, V>(pairs: I) -> Self
    where
        I: IntoIterator<Item = (K, V)>,
        K: Into<String>,
        V: Into<String>,
    {
        Self {
            values: pairs
                .into_iter()
                .map(|(key, value)| (key.into(), value.into()))
                .collect(),
        }
    }

    /// Return one value.
    #[must_use]
    pub fn get(&self, name: &str) -> Option<&str> {
        self.values.get(name).map(String::as_str)
    }

    /// Return the absolute candidates for a bare program name.
    ///
    /// An absolute path is returned unchanged. Otherwise each `PATH` entry
    /// contributes `<entry>/<program>`, in order, skipping entries that are not
    /// UTF-8. The function never consults the process environment.
    #[must_use]
    pub fn program_candidates(&self, program: &str) -> Vec<Utf8PathBuf> {
        let path = Utf8Path::new(program);
        if path.is_absolute() {
            return vec![path.to_owned()];
        }
        let Some(search) = self.get("PATH") else {
            return Vec::new();
        };
        let separator = if cfg!(windows) { ';' } else { ':' };
        search
            .split(separator)
            .filter(|directory| !directory.is_empty())
            .filter_map(|directory| {
                let candidate = Utf8PathBuf::from(directory).join(program);
                candidate.is_absolute().then_some(candidate)
            })
            .collect()
    }
}

/// Everything a planning method needs that does not involve I/O.
///
/// # Examples
///
/// ```
/// use theoremc_runner::backend::{
///     EnvironmentSnapshot, HostTarget, PlanningContext, ReleaseSourcePolicy,
/// };
///
/// let environment = EnvironmentSnapshot::default();
/// let sources = ReleaseSourcePolicy::https_only();
/// let planning = PlanningContext::new(
///     &environment,
///     HostTarget::new("x86-linux"),
///     camino::Utf8Path::new("/workspace"),
///     &sources,
/// );
/// assert_eq!(planning.host.as_str(), "x86-linux");
/// ```
#[derive(Debug, Clone)]
pub struct PlanningContext<'a> {
    /// The injected environment values.
    pub environment: &'a EnvironmentSnapshot,
    /// The host the plan targets.
    pub host: HostTarget,
    /// The workspace root.
    pub workspace_root: &'a Utf8Path,
    /// The release-source policy.
    pub sources: &'a ReleaseSourcePolicy,
}

impl<'a> PlanningContext<'a> {
    /// Build a planning context.
    #[must_use]
    pub const fn new(
        environment: &'a EnvironmentSnapshot,
        host: HostTarget,
        workspace_root: &'a Utf8Path,
        sources: &'a ReleaseSourcePolicy,
    ) -> Self {
        Self {
            environment,
            host,
            workspace_root,
            sources,
        }
    }
}

/// A planning context plus the injected command runner and cancellation signal.
///
/// # Examples
///
/// ```
/// use theoremc_runner::backend::{
///     EnvironmentSnapshot, HostTarget, PlanningContext, ProbeContext,
///     ReleaseSourcePolicy,
/// };
/// use theoremc_runner::{CommandError, CommandOutput, CommandRequest, CommandRunner};
///
/// struct Never;
/// impl CommandRunner for Never {
///     fn run(&self, _request: &CommandRequest<'_>) -> Result<CommandOutput, CommandError> {
///         Err(CommandError::CancelledBeforeStart)
///     }
/// }
///
/// let environment = EnvironmentSnapshot::default();
/// let sources = ReleaseSourcePolicy::https_only();
/// let planning = PlanningContext::new(
///     &environment,
///     HostTarget::new("x86-linux"),
///     camino::Utf8Path::new("/workspace"),
///     &sources,
/// );
/// let probe = ProbeContext::new(&planning, &Never);
/// assert!(probe.cancellation.is_none());
/// ```
#[derive(Clone, Copy)]
pub struct ProbeContext<'a> {
    /// The planning inputs.
    pub planning: &'a PlanningContext<'a>,
    /// The injected command runner.
    pub runner: &'a dyn CommandRunner,
    /// The caller's cancellation signal.
    pub cancellation: Option<&'a CancellationSignal>,
}

impl<'a> ProbeContext<'a> {
    /// Build a probe context with no cancellation signal.
    #[must_use]
    pub const fn new(planning: &'a PlanningContext<'a>, runner: &'a dyn CommandRunner) -> Self {
        Self {
            planning,
            runner,
            cancellation: None,
        }
    }

    /// Attach the caller's cancellation signal.
    #[must_use]
    pub const fn with_cancellation(mut self, cancellation: &'a CancellationSignal) -> Self {
        self.cancellation = Some(cancellation);
        self
    }
}

#[cfg(test)]
#[path = "context_tests.rs"]
mod tests;
