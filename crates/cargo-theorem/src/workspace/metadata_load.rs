//! The adapter's successful load result.

use super::model::WorkspaceSnapshot;

/// One successful metadata load: the domain snapshot plus the run's stderr
/// facts.
///
/// The stderr facts describe how Cargo ran, not the workspace, so they stay
/// beside the snapshot in the adapter result and reach `ResolvedSelection`
/// without entering the domain model.
///
/// # Examples
///
/// ```
/// use cargo_theorem::workspace::{MetadataLoad, WorkspaceSnapshot};
/// use camino::Utf8PathBuf;
///
/// let snapshot = WorkspaceSnapshot::new(Utf8PathBuf::from("/ws"), Vec::new(), &[])
///     .expect("an empty snapshot is consistent");
/// let load = MetadataLoad::new(snapshot, true, 70_000);
/// assert!(load.stderr_truncated);
/// assert_eq!(load.stderr_bytes_seen, 70_000);
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct MetadataLoad {
    /// The translated workspace.
    pub snapshot: WorkspaceSnapshot,
    /// Whether Cargo's stderr was truncated.
    pub stderr_truncated: bool,
    /// How many stderr bytes Cargo emitted.
    pub stderr_bytes_seen: u64,
}

impl MetadataLoad {
    /// Build one load result from its parts.
    ///
    /// # Examples
    ///
    /// ```
    /// use cargo_theorem::workspace::{MetadataLoad, WorkspaceSnapshot};
    /// use camino::Utf8PathBuf;
    ///
    /// let snapshot = WorkspaceSnapshot::new(Utf8PathBuf::from("/ws"), Vec::new(), &[])
    ///     .expect("an empty snapshot is consistent");
    /// let load = MetadataLoad::new(snapshot, false, 12);
    /// assert!(!load.stderr_truncated);
    /// ```
    #[must_use]
    pub const fn new(
        snapshot: WorkspaceSnapshot,
        stderr_truncated: bool,
        stderr_bytes_seen: u64,
    ) -> Self {
        Self {
            snapshot,
            stderr_truncated,
            stderr_bytes_seen,
        }
    }
}
