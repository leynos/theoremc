//! Workspace members, resolution anchors, and the model's public types.
//!
//! The name and identifier newtypes live in [`identity`](super::identity) and
//! the validated snapshot lives in [`snapshot`](super::snapshot). They are
//! re-exported here so the module stays the single import path for the model.

use camino::{Utf8Path, Utf8PathBuf};
use semver::Version;

pub use super::identity::{PackageId, PackageName};
pub use super::snapshot::{SnapshotError, WorkspaceSnapshot};

/// One workspace member as Cargo reports it.
///
/// # Examples
///
/// ```
/// use cargo_theorem::workspace::{PackageId, PackageName, WorkspaceMember};
/// use camino::Utf8PathBuf;
/// use semver::Version;
///
/// let member = WorkspaceMember::new(
///     PackageName::new("app"),
///     Version::new(0, 1, 0),
///     PackageId::new("path+file:///ws/app#0.1.0"),
///     Utf8PathBuf::from("/ws/app/Cargo.toml"),
/// );
/// assert_eq!(member.name().as_str(), "app");
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct WorkspaceMember {
    /// The member's package name.
    name: PackageName,
    /// The member's semantic version.
    version: Version,
    /// The member's opaque package identifier.
    id: PackageId,
    /// The member's manifest path, as Cargo reported it.
    manifest_path: Utf8PathBuf,
}

impl WorkspaceMember {
    /// Build a member from already validated parts.
    ///
    /// # Examples
    ///
    /// ```
    /// use cargo_theorem::workspace::{PackageId, PackageName, WorkspaceMember};
    /// use camino::Utf8PathBuf;
    /// use semver::Version;
    ///
    /// let member = WorkspaceMember::new(
    ///     PackageName::new("app"),
    ///     Version::new(1, 2, 3),
    ///     PackageId::new("id"),
    ///     Utf8PathBuf::from("/ws/app/Cargo.toml"),
    /// );
    /// assert_eq!(member.version(), &Version::new(1, 2, 3));
    /// ```
    #[must_use]
    pub const fn new(
        name: PackageName,
        version: Version,
        id: PackageId,
        manifest_path: Utf8PathBuf,
    ) -> Self {
        Self {
            name,
            version,
            id,
            manifest_path,
        }
    }

    /// Return the member's package name.
    ///
    /// # Examples
    ///
    /// ```
    /// use cargo_theorem::workspace::{PackageId, PackageName, WorkspaceMember};
    /// use camino::Utf8PathBuf;
    /// use semver::Version;
    ///
    /// let member = WorkspaceMember::new(
    ///     PackageName::new("app"),
    ///     Version::new(0, 1, 0),
    ///     PackageId::new("id"),
    ///     Utf8PathBuf::from("/ws/app/Cargo.toml"),
    /// );
    /// assert_eq!(member.name().as_str(), "app");
    /// ```
    #[must_use]
    pub const fn name(&self) -> &PackageName {
        &self.name
    }

    /// Return the member's semantic version.
    ///
    /// # Examples
    ///
    /// ```
    /// use cargo_theorem::workspace::{PackageId, PackageName, WorkspaceMember};
    /// use camino::Utf8PathBuf;
    /// use semver::Version;
    ///
    /// let member = WorkspaceMember::new(
    ///     PackageName::new("app"),
    ///     Version::new(0, 1, 0),
    ///     PackageId::new("id"),
    ///     Utf8PathBuf::from("/ws/app/Cargo.toml"),
    /// );
    /// assert_eq!(member.version().major, 0);
    /// ```
    #[must_use]
    pub const fn version(&self) -> &Version {
        &self.version
    }

    /// Return the member's opaque package identifier.
    ///
    /// # Examples
    ///
    /// ```
    /// use cargo_theorem::workspace::{PackageId, PackageName, WorkspaceMember};
    /// use camino::Utf8PathBuf;
    /// use semver::Version;
    ///
    /// let member = WorkspaceMember::new(
    ///     PackageName::new("app"),
    ///     Version::new(0, 1, 0),
    ///     PackageId::new("id"),
    ///     Utf8PathBuf::from("/ws/app/Cargo.toml"),
    /// );
    /// assert_eq!(member.id().as_str(), "id");
    /// ```
    #[must_use]
    pub const fn id(&self) -> &PackageId {
        &self.id
    }

    /// Return the member's manifest path.
    ///
    /// # Examples
    ///
    /// ```
    /// use cargo_theorem::workspace::{PackageId, PackageName, WorkspaceMember};
    /// use camino::Utf8PathBuf;
    /// use semver::Version;
    ///
    /// let member = WorkspaceMember::new(
    ///     PackageName::new("app"),
    ///     Version::new(0, 1, 0),
    ///     PackageId::new("id"),
    ///     Utf8PathBuf::from("/ws/app/Cargo.toml"),
    /// );
    /// assert_eq!(member.manifest_path(), camino::Utf8Path::new("/ws/app/Cargo.toml"));
    /// ```
    #[must_use]
    pub fn manifest_path(&self) -> &Utf8Path {
        &self.manifest_path
    }
}

/// Where workspace resolution starts.
///
/// # Examples
///
/// ```
/// use cargo_theorem::workspace::ManifestAnchor;
/// use camino::Utf8PathBuf;
///
/// let anchor = ManifestAnchor::Discover {
///     start_dir: Utf8PathBuf::from("/ws/app"),
/// };
/// assert!(matches!(anchor, ManifestAnchor::Discover { .. }));
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum ManifestAnchor {
    /// Discover the manifest by walking up from the start directory.
    Discover {
        /// Directory Cargo runs in, which anchors its discovery.
        start_dir: Utf8PathBuf,
    },
    /// Use the given manifest, independent of the current directory.
    Explicit {
        /// Directory Cargo runs in.
        start_dir: Utf8PathBuf,
        /// Manifest Cargo must use. It may be relative to `start_dir`.
        manifest_path: Utf8PathBuf,
    },
}

impl ManifestAnchor {
    /// Return the directory Cargo runs in.
    ///
    /// # Examples
    ///
    /// ```
    /// use cargo_theorem::workspace::ManifestAnchor;
    /// use camino::Utf8PathBuf;
    ///
    /// let anchor = ManifestAnchor::Discover {
    ///     start_dir: Utf8PathBuf::from("/ws/app"),
    /// };
    /// assert_eq!(anchor.start_dir(), camino::Utf8Path::new("/ws/app"));
    /// ```
    #[must_use]
    pub fn start_dir(&self) -> &Utf8Path {
        match self {
            Self::Discover { start_dir } | Self::Explicit { start_dir, .. } => start_dir,
        }
    }
}
