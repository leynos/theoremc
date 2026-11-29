//! The validated, pure snapshot of one Cargo workspace.
//!
//! [`WorkspaceSnapshot`] is the projection of one `cargo metadata` document:
//! the workspace root, its members keyed by name, and Cargo's default
//! members. Construction rejects the states Cargo itself cannot produce.

use camino::{Utf8Path, Utf8PathBuf};

use super::identity::{PackageId, PackageName};
use super::model::WorkspaceMember;

/// Cargo's validated view of one workspace.
///
/// Construction sorts members by name and rejects duplicate names, duplicate
/// identifiers, and default members that are not members. Those are Cargo's
/// own invariants; a violation means the metadata document was not produced by
/// Cargo.
///
/// # Examples
///
/// ```
/// use cargo_theorem::workspace::{PackageId, PackageName, WorkspaceMember, WorkspaceSnapshot};
/// use camino::Utf8PathBuf;
/// use semver::Version;
///
/// let member = WorkspaceMember::new(
///     PackageName::new("app"),
///     Version::new(0, 1, 0),
///     PackageId::new("app-id"),
///     Utf8PathBuf::from("/ws/app/Cargo.toml"),
/// );
/// let snapshot = WorkspaceSnapshot::new(
///     Utf8PathBuf::from("/ws"),
///     vec![member],
///     &[PackageId::new("app-id")],
/// )
/// .expect("the snapshot parts are consistent");
/// assert_eq!(snapshot.members().len(), 1);
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct WorkspaceSnapshot {
    /// The workspace root Cargo reported.
    root: Utf8PathBuf,
    /// Every member, sorted by name.
    members: Vec<WorkspaceMember>,
    /// Cargo's default members, in Cargo's order.
    default_members: Vec<PackageName>,
    /// Whether Cargo's stderr was truncated.
    stderr_truncated: bool,
    /// How many stderr bytes Cargo emitted.
    stderr_bytes_seen: u64,
}

impl WorkspaceSnapshot {
    /// Validate and sort the raw snapshot parts.
    ///
    /// # Errors
    ///
    /// Returns [`SnapshotError::DuplicateName`] when two members share a name,
    /// [`SnapshotError::DuplicateId`] when two share an identifier, and
    /// [`SnapshotError::UnknownDefaultMember`] when a default identifier names
    /// no member.
    ///
    /// # Examples
    ///
    /// ```
    /// use cargo_theorem::workspace::{PackageId, PackageName, SnapshotError,
    ///     WorkspaceMember, WorkspaceSnapshot};
    /// use camino::Utf8PathBuf;
    /// use semver::Version;
    ///
    /// let member = WorkspaceMember::new(
    ///     PackageName::new("app"),
    ///     Version::new(0, 1, 0),
    ///     PackageId::new("app-id"),
    ///     Utf8PathBuf::from("/ws/app/Cargo.toml"),
    /// );
    /// let error = WorkspaceSnapshot::new(
    ///     Utf8PathBuf::from("/ws"),
    ///     vec![member],
    ///     &[PackageId::new("missing")],
    /// )
    /// .expect_err("the default member does not exist");
    /// assert!(matches!(error, SnapshotError::UnknownDefaultMember(_)));
    /// ```
    pub fn new(
        root: Utf8PathBuf,
        mut members: Vec<WorkspaceMember>,
        default_member_ids: &[PackageId],
    ) -> Result<Self, SnapshotError> {
        members.sort_by(|left, right| left.name().cmp(right.name()));
        reject_duplicates(&members)?;
        let default_members = default_member_ids
            .iter()
            .map(|id| {
                members
                    .iter()
                    .find(|member| member.id() == id)
                    .map(|member| member.name().clone())
                    .ok_or_else(|| SnapshotError::UnknownDefaultMember(id.clone()))
            })
            .collect::<Result<Vec<_>, _>>()?;
        Ok(Self {
            root,
            members,
            default_members,
            stderr_truncated: false,
            stderr_bytes_seen: 0,
        })
    }

    /// Record the stderr truncation facts of the Cargo run that produced this
    /// snapshot.
    ///
    /// # Examples
    ///
    /// ```
    /// use cargo_theorem::workspace::{PackageId, PackageName, WorkspaceMember, WorkspaceSnapshot};
    /// use camino::Utf8PathBuf;
    /// use semver::Version;
    ///
    /// let member = WorkspaceMember::new(
    ///     PackageName::new("app"),
    ///     Version::new(0, 1, 0),
    ///     PackageId::new("app-id"),
    ///     Utf8PathBuf::from("/ws/app/Cargo.toml"),
    /// );
    /// let snapshot = WorkspaceSnapshot::new(
    ///     Utf8PathBuf::from("/ws"),
    ///     vec![member],
    ///     &[PackageId::new("app-id")],
    /// )
    /// .expect("the snapshot parts are consistent")
    /// .with_stderr_facts(true, 70_000);
    /// assert!(snapshot.stderr_truncated());
    /// assert_eq!(snapshot.stderr_bytes_seen(), 70_000);
    /// ```
    #[must_use]
    pub const fn with_stderr_facts(mut self, truncated: bool, bytes_seen: u64) -> Self {
        self.stderr_truncated = truncated;
        self.stderr_bytes_seen = bytes_seen;
        self
    }

    /// Return the workspace root Cargo reported.
    ///
    /// # Examples
    ///
    /// ```
    /// use cargo_theorem::workspace::{PackageId, PackageName, WorkspaceMember, WorkspaceSnapshot};
    /// use camino::Utf8PathBuf;
    /// use semver::Version;
    ///
    /// let member = WorkspaceMember::new(
    ///     PackageName::new("app"),
    ///     Version::new(0, 1, 0),
    ///     PackageId::new("app-id"),
    ///     Utf8PathBuf::from("/ws/app/Cargo.toml"),
    /// );
    /// let snapshot = WorkspaceSnapshot::new(
    ///     Utf8PathBuf::from("/ws"),
    ///     vec![member],
    ///     &[PackageId::new("app-id")],
    /// )
    /// .expect("the snapshot parts are consistent");
    /// assert_eq!(snapshot.root(), camino::Utf8Path::new("/ws"));
    /// ```
    #[must_use]
    pub fn root(&self) -> &Utf8Path {
        &self.root
    }

    /// Return every member, sorted by name.
    ///
    /// # Examples
    ///
    /// ```
    /// use cargo_theorem::workspace::{PackageId, PackageName, WorkspaceMember, WorkspaceSnapshot};
    /// use camino::Utf8PathBuf;
    /// use semver::Version;
    ///
    /// let member = WorkspaceMember::new(
    ///     PackageName::new("app"),
    ///     Version::new(0, 1, 0),
    ///     PackageId::new("app-id"),
    ///     Utf8PathBuf::from("/ws/app/Cargo.toml"),
    /// );
    /// let snapshot = WorkspaceSnapshot::new(
    ///     Utf8PathBuf::from("/ws"),
    ///     vec![member],
    ///     &[PackageId::new("app-id")],
    /// )
    /// .expect("the snapshot parts are consistent");
    /// assert_eq!(snapshot.members()[0].name().as_str(), "app");
    /// ```
    #[must_use]
    pub fn members(&self) -> &[WorkspaceMember] {
        &self.members
    }

    /// Return Cargo's default members, in Cargo's order.
    ///
    /// # Examples
    ///
    /// ```
    /// use cargo_theorem::workspace::{PackageId, PackageName, WorkspaceMember, WorkspaceSnapshot};
    /// use camino::Utf8PathBuf;
    /// use semver::Version;
    ///
    /// let member = WorkspaceMember::new(
    ///     PackageName::new("app"),
    ///     Version::new(0, 1, 0),
    ///     PackageId::new("app-id"),
    ///     Utf8PathBuf::from("/ws/app/Cargo.toml"),
    /// );
    /// let snapshot = WorkspaceSnapshot::new(
    ///     Utf8PathBuf::from("/ws"),
    ///     vec![member],
    ///     &[PackageId::new("app-id")],
    /// )
    /// .expect("the snapshot parts are consistent");
    /// assert_eq!(snapshot.default_members(), [PackageName::new("app")]);
    /// ```
    #[must_use]
    pub fn default_members(&self) -> &[PackageName] {
        &self.default_members
    }

    /// Return whether Cargo's stderr was truncated.
    ///
    /// # Examples
    ///
    /// ```
    /// use cargo_theorem::workspace::{PackageId, PackageName, WorkspaceMember, WorkspaceSnapshot};
    /// use camino::Utf8PathBuf;
    /// use semver::Version;
    ///
    /// let member = WorkspaceMember::new(
    ///     PackageName::new("app"),
    ///     Version::new(0, 1, 0),
    ///     PackageId::new("app-id"),
    ///     Utf8PathBuf::from("/ws/app/Cargo.toml"),
    /// );
    /// let snapshot = WorkspaceSnapshot::new(
    ///     Utf8PathBuf::from("/ws"),
    ///     vec![member],
    ///     &[PackageId::new("app-id")],
    /// )
    /// .expect("the snapshot parts are consistent");
    /// assert!(!snapshot.stderr_truncated());
    /// ```
    #[must_use]
    pub const fn stderr_truncated(&self) -> bool {
        self.stderr_truncated
    }

    /// Return how many stderr bytes Cargo emitted, before truncation.
    ///
    /// # Examples
    ///
    /// ```
    /// use cargo_theorem::workspace::{PackageId, PackageName, WorkspaceMember, WorkspaceSnapshot};
    /// use camino::Utf8PathBuf;
    /// use semver::Version;
    ///
    /// let member = WorkspaceMember::new(
    ///     PackageName::new("app"),
    ///     Version::new(0, 1, 0),
    ///     PackageId::new("app-id"),
    ///     Utf8PathBuf::from("/ws/app/Cargo.toml"),
    /// );
    /// let snapshot = WorkspaceSnapshot::new(
    ///     Utf8PathBuf::from("/ws"),
    ///     vec![member],
    ///     &[PackageId::new("app-id")],
    /// )
    /// .expect("the snapshot parts are consistent");
    /// assert_eq!(snapshot.stderr_bytes_seen(), 0);
    /// ```
    #[must_use]
    pub const fn stderr_bytes_seen(&self) -> u64 {
        self.stderr_bytes_seen
    }

    /// Find a member by its exact name.
    pub(crate) fn member(&self, name: &PackageName) -> Option<&WorkspaceMember> {
        self.members.iter().find(|member| member.name() == name)
    }
}

/// A snapshot part violated Cargo's workspace invariants.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum SnapshotError {
    /// Two members share a package name.
    #[error("two packages named '{0}' in this workspace")]
    DuplicateName(PackageName),
    /// Two members share an opaque identifier.
    #[error("two workspace members share the package ID '{0}'")]
    DuplicateId(PackageId),
    /// A default member identifier names no member.
    #[error("default member '{0}' is not a workspace member")]
    UnknownDefaultMember(PackageId),
}

/// Reject duplicate names and identifiers in a name-sorted member list.
fn reject_duplicates(members: &[WorkspaceMember]) -> Result<(), SnapshotError> {
    if let Some((left, _)) = members
        .iter()
        .zip(members.iter().skip(1))
        .find(|(left, right)| left.name() == right.name())
    {
        return Err(SnapshotError::DuplicateName(left.name().clone()));
    }
    let mut ids = members.iter().map(WorkspaceMember::id).collect::<Vec<_>>();
    ids.sort_unstable();
    if let Some((left, _)) = ids.iter().zip(ids.iter().skip(1)).find(|(a, b)| a == b) {
        return Err(SnapshotError::DuplicateId((*left).clone()));
    }
    Ok(())
}
