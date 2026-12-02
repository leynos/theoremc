//! Cargo workspace and package resolution.
//!
//! `cargo theorem` is a Cargo external subcommand, so Cargo does not tell it
//! which workspace or package the caller means. This module turns the common
//! project-command selectors into a deterministic, bounded, ordered set of
//! workspace members:
//!
//! - [`ManifestAnchor`] chooses the manifest that anchors resolution;
//! - [`SelectionRequest`] chooses default members, named packages, or the whole
//!   workspace minus exclusions;
//! - [`select`] is the pure kernel, and [`PackageSelection`] is its result;
//! - [`CargoMetadataSource`] loads the workspace through the stable
//!   `cargo metadata` JSON protocol.
//!
//! The module is application-level because every consumer is a CLI command.
//! It is `pub` so the contract can be exercised across the crate boundary, but
//! that establishes no downstream contract beyond pre-1.0 semantic versioning.
//!
//! # Examples
//!
//! ```
//! use cargo_theorem::workspace::{
//!     ManifestAnchor, PackageSpec, ResolutionInput, SelectionRequest,
//! };
//! use camino::Utf8PathBuf;
//!
//! let input = ResolutionInput::new(
//!     ManifestAnchor::Discover {
//!         start_dir: Utf8PathBuf::from("."),
//!     },
//!     SelectionRequest::Packages(vec![
//!         PackageSpec::parse("app").expect("the spec is valid"),
//!     ]),
//! );
//! assert!(matches!(input.request, SelectionRequest::Packages(_)));
//! ```

mod ambiguous;
mod cargo_adapter;
mod error;
mod identity;
mod metadata;
mod metadata_error;
mod metadata_load;
mod model;
mod partial_version;
mod selection;
mod selectors;
mod snapshot;
mod spec;
mod suggest;

pub use cargo_adapter::{CargoMetadataSource, CargoProgram};
pub use error::{
    AmbiguousSelection, MetadataError, MetadataFailure, ResolutionError, SelectionError, SpecFlag,
    UnknownPackage, UnknownPackageParts,
};
pub use metadata_load::MetadataLoad;
pub use model::{
    ManifestAnchor, PackageId, PackageName, SnapshotError, WorkspaceMember, WorkspaceSnapshot,
};
pub use selection::{PackageSelection, SelectionRequest, select};
pub use selectors::{SinglePackageArgs, WorkspaceSelectorArgs};
pub use spec::{PackageSpec, PartialVersion, SpecError};

use theoremc_runner::CommandRunner;

/// Maximum number of enumerated values in one diagnostic.
///
/// The bound matches the default list limit in the CLI design, so a diagnostic
/// that names every valid choice never exceeds a list response.
pub const MAX_ENUMERATED_VALUES: usize = 50;

/// Maximum number of suggestions attached to one diagnostic.
pub const MAX_SUGGESTIONS: usize = 5;

/// One resolution request: where to anchor and what to select.
///
/// The type is the single input of the resolution service. It contains no
/// configuration values, so resolution can run before configuration discovery.
///
/// # Examples
///
/// ```
/// use cargo_theorem::workspace::{ManifestAnchor, ResolutionInput, SelectionRequest};
/// use camino::Utf8PathBuf;
///
/// let input = ResolutionInput::new(
///     ManifestAnchor::Discover {
///         start_dir: Utf8PathBuf::from("."),
///     },
///     SelectionRequest::Default,
/// );
/// assert!(matches!(input.request, SelectionRequest::Default));
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct ResolutionInput {
    /// Where resolution starts.
    pub anchor: ManifestAnchor,
    /// What to select.
    pub request: SelectionRequest,
}

impl ResolutionInput {
    /// Build one resolution request from its parts.
    ///
    /// # Examples
    ///
    /// ```
    /// use cargo_theorem::workspace::{
    ///     ManifestAnchor, ResolutionInput, SelectionRequest,
    /// };
    /// use camino::Utf8PathBuf;
    ///
    /// let input = ResolutionInput::new(
    ///     ManifestAnchor::Discover {
    ///         start_dir: Utf8PathBuf::from("."),
    ///     },
    ///     SelectionRequest::Default,
    /// );
    /// assert!(matches!(input.request, SelectionRequest::Default));
    /// ```
    #[must_use]
    pub const fn new(anchor: ManifestAnchor, request: SelectionRequest) -> Self {
        Self { anchor, request }
    }
}

/// A resolved workspace and the selection made within it.
///
/// It keeps the snapshot, the selection, the workspace root, and the Cargo
/// stderr truncation facts, so a command runs `cargo metadata` once and can
/// still report what Cargo said.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct ResolvedSelection {
    /// The full workspace snapshot.
    snapshot: WorkspaceSnapshot,
    /// The selected packages.
    selection: PackageSelection,
    /// The Cargo workspace root.
    workspace_root: camino::Utf8PathBuf,
    /// Whether Cargo's stderr was truncated.
    stderr_truncated: bool,
    /// How many stderr bytes Cargo emitted.
    stderr_bytes_seen: u64,
}

impl ResolvedSelection {
    /// Build a resolved selection from its parts.
    fn new(
        snapshot: WorkspaceSnapshot,
        selection: PackageSelection,
        stderr_truncated: bool,
        stderr_bytes_seen: u64,
    ) -> Self {
        let workspace_root = snapshot.root().to_path_buf();
        Self {
            snapshot,
            selection,
            workspace_root,
            stderr_truncated,
            stderr_bytes_seen,
        }
    }

    /// Return the Cargo workspace root.
    #[must_use]
    pub fn workspace_root(&self) -> &camino::Utf8Path {
        &self.workspace_root
    }

    /// Return the full workspace snapshot.
    #[must_use]
    pub const fn snapshot(&self) -> &WorkspaceSnapshot {
        &self.snapshot
    }

    /// Return the selected packages.
    #[must_use]
    pub const fn selection(&self) -> &PackageSelection {
        &self.selection
    }

    /// Return whether Cargo's stderr was truncated.
    #[must_use]
    pub const fn stderr_truncated(&self) -> bool {
        self.stderr_truncated
    }

    /// Return how many stderr bytes Cargo emitted.
    #[must_use]
    pub const fn stderr_bytes_seen(&self) -> u64 {
        self.stderr_bytes_seen
    }
}

/// Load the workspace and select packages in one call.
///
/// This is the entry point every project command uses. Resolution depends only
/// on the selectors, the injected `CARGO` value, and the caller's start
/// directory, so it can run before project configuration discovery.
///
/// # Errors
///
/// Returns [`ResolutionError`] carrying either a [`SelectionError`] or a
/// [`MetadataError`]. Both expose a structured diagnostic.
///
/// # Examples
///
/// ```
/// use cargo_theorem::workspace::{
///     CargoMetadataSource, CargoProgram, ManifestAnchor, ResolutionInput,
///     SelectionRequest, resolve_selection,
/// };
/// use camino::Utf8PathBuf;
/// use ortho_config::MapEnv;
/// use theoremc_runner::{CommandError, CommandOutput, CommandRequest, CommandRunner, CommandSpec};
///
/// struct Fails;
/// impl CommandRunner for Fails {
///     fn run(&self, request: &CommandRequest<'_>) -> Result<CommandOutput, CommandError> {
///         Err(CommandError::TimedOut {
///             deadline: request.spec().deadline,
///         })
///     }
/// }
///
/// let source = CargoMetadataSource::new(Fails, CargoProgram::from_env(&MapEnv::new()));
/// let input = ResolutionInput::new(
///     ManifestAnchor::Discover { start_dir: Utf8PathBuf::from(".") },
///     SelectionRequest::Default,
/// );
/// assert!(resolve_selection(&source, &input).is_err());
/// ```
pub fn resolve_selection<R: CommandRunner>(
    source: &CargoMetadataSource<R>,
    input: &ResolutionInput,
) -> Result<ResolvedSelection, ResolutionError> {
    let span = tracing::info_span!(
        "project.resolve",
        anchor = anchor_kind(&input.anchor),
        request = request_kind(&input.request),
        members = tracing::field::Empty,
        selected = tracing::field::Empty,
        outcome = tracing::field::Empty,
        elapsed_ms = tracing::field::Empty,
    );
    let _entered = span.enter();
    let started = std::time::Instant::now();
    let mut members = 0;
    let mut selected = 0;
    let result = match source.load(&input.anchor) {
        Ok(MetadataLoad {
            snapshot,
            stderr_truncated,
            stderr_bytes_seen,
        }) => {
            members = count(snapshot.members().len());
            match select(&snapshot, &input.request) {
                Ok(selection) => {
                    selected = count(selection.members().len());
                    Ok(ResolvedSelection::new(
                        snapshot,
                        selection,
                        stderr_truncated,
                        stderr_bytes_seen,
                    ))
                }
                Err(error) => Err(ResolutionError::from(error)),
            }
        }
        Err(error) => Err(ResolutionError::from(error)),
    };
    let outcome_name = match &result {
        Ok(_) => "ok",
        Err(error) => error.diagnostic().code.as_str(),
    };
    span.record("members", members);
    span.record("selected", selected);
    span.record("outcome", outcome_name);
    span.record("elapsed_ms", count_ms(started.elapsed()));
    result
}

/// Describe an anchor without carrying its path.
const fn anchor_kind(anchor: &ManifestAnchor) -> &'static str {
    match anchor {
        ManifestAnchor::Discover { .. } => "discover",
        ManifestAnchor::Explicit { .. } => "explicit",
    }
}

/// Describe a request without carrying its specifications.
const fn request_kind(request: &SelectionRequest) -> &'static str {
    match request {
        SelectionRequest::Default => "default",
        SelectionRequest::Packages(_) => "packages",
        SelectionRequest::Workspace { .. } => "workspace",
    }
}

/// Convert a length to the telemetry field type.
fn count(value: usize) -> u64 {
    u64::try_from(value).unwrap_or(u64::MAX)
}

/// Convert a duration to whole milliseconds for telemetry.
fn count_ms(duration: std::time::Duration) -> u64 {
    u64::try_from(duration.as_millis()).unwrap_or(u64::MAX)
}
#[cfg(test)]
#[path = "span_tests.rs"]
mod span_tests;
