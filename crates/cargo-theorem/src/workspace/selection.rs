//! The pure selection kernel.
//!
//! Selection maps a [`SelectionRequest`] over a validated
//! [`WorkspaceSnapshot`](super::WorkspaceSnapshot) to a non-empty,
//! name-ordered [`PackageSelection`]. It never invokes Cargo, reads a file, or
//! consults configuration; matching ([`PackageSpec::matches`]) and selection
//! are separate so each can be checked on its own.

use super::ambiguous::AmbiguousSelection;
use super::error::{SelectionError, SpecFlag, UnknownPackage};
use super::model::{PackageName, WorkspaceMember, WorkspaceSnapshot};
use super::spec::PackageSpec;

/// What the caller asked to select.
///
/// `Packages` is constructed only from a non-empty `--package` list; an empty
/// list selects nothing and yields [`SelectionError::Empty`].
///
/// # Examples
///
/// ```
/// use cargo_theorem::workspace::{PackageSpec, SelectionRequest};
///
/// let request = SelectionRequest::Packages(vec![PackageSpec::parse("app").expect("valid")]);
/// assert!(matches!(request, SelectionRequest::Packages(_)));
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum SelectionRequest {
    /// Use Cargo's default members for the anchor.
    Default,
    /// Use the union of the specifications' matches.
    Packages(Vec<PackageSpec>),
    /// Use every member that none of the exclusions matches.
    Workspace {
        /// Specifications to remove from the workspace selection.
        exclude: Vec<PackageSpec>,
    },
}

/// A non-empty package selection in strictly increasing name order.
///
/// # Examples
///
/// ```
/// use cargo_theorem::workspace::{
///     PackageId, PackageName, SelectionRequest, WorkspaceMember, WorkspaceSnapshot, select,
/// };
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
/// .expect("consistent snapshot");
/// let selection = select(&snapshot, &SelectionRequest::Default).expect("default members");
/// assert_eq!(selection.members().len(), 1);
/// assert_eq!(selection.require_single().expect("exactly one").name().as_str(), "app");
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct PackageSelection {
    /// The selected members, sorted by name.
    members: Vec<WorkspaceMember>,
}

impl PackageSelection {
    /// Build a selection from an unordered, possibly duplicated member list.
    ///
    /// Members are sorted by name and deduplicated, so the result is
    /// independent of input order. This is the single place that fixes the
    /// selection's order; production callers reach it through [`select`].
    ///
    /// # Errors
    ///
    /// Returns [`SelectionError::Empty`] when no member is supplied.
    pub(crate) fn from_members(mut members: Vec<WorkspaceMember>) -> Result<Self, SelectionError> {
        members.sort_by(|left, right| left.name().cmp(right.name()));
        members.dedup_by(|left, right| left.name() == right.name());
        if members.is_empty() {
            return Err(SelectionError::Empty);
        }
        Ok(Self { members })
    }

    /// Return the selected members, ordered by name.
    ///
    /// # Examples
    ///
    /// ```
    /// use cargo_theorem::workspace::{
    ///     PackageId, PackageName, SelectionRequest, WorkspaceMember, WorkspaceSnapshot, select,
    /// };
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
    /// .expect("consistent snapshot");
    /// let selection = select(&snapshot, &SelectionRequest::Default).expect("default members");
    /// assert_eq!(selection.members().len(), 1);
    /// ```
    #[must_use]
    pub fn members(&self) -> &[WorkspaceMember] {
        &self.members
    }

    /// Return the single selected member, or an ambiguity diagnostic.
    ///
    /// # Errors
    ///
    /// Returns [`SelectionError::Ambiguous`] when the selection holds more
    /// than one package. The error enumerates the selected names, bounded.
    ///
    /// # Examples
    ///
    /// ```
    /// use cargo_theorem::workspace::{
    ///     PackageId, PackageName, SelectionRequest, WorkspaceMember, WorkspaceSnapshot, select,
    /// };
    /// use camino::Utf8PathBuf;
    /// use semver::Version;
    ///
    /// let member = |name: &str| WorkspaceMember::new(
    ///     PackageName::new(name),
    ///     Version::new(0, 1, 0),
    ///     PackageId::new(name),
    ///     Utf8PathBuf::from(format!("{name}/Cargo.toml")),
    /// );
    /// let snapshot = WorkspaceSnapshot::new(
    ///     Utf8PathBuf::from("/ws"),
    ///     vec![member("app"), member("foo")],
    ///     &[PackageId::new("app"), PackageId::new("foo")],
    /// )
    /// .expect("consistent snapshot");
    /// let selection = select(&snapshot, &SelectionRequest::Default).expect("default members");
    /// assert!(selection.require_single().is_err());
    /// ```
    pub fn require_single(&self) -> Result<&WorkspaceMember, SelectionError> {
        match self.members.as_slice() {
            [member] => Ok(member),
            _ => Err(SelectionError::Ambiguous(Box::new(
                AmbiguousSelection::collect(&self.members),
            ))),
        }
    }
}

/// Select workspace members for one request.
///
/// The result is non-empty and ordered by name. Every specification, including
/// an exclusion, must match a member; an unmatched specification is an error
/// rather than a warning.
///
/// # Errors
///
/// Returns [`SelectionError::Unknown`] for unmatched specifications,
/// [`SelectionError::Empty`] for an empty result, and
/// [`SelectionError::Ambiguous`] only through
/// [`PackageSelection::require_single`].
///
/// # Examples
///
/// ```
/// use cargo_theorem::workspace::{
///     PackageId, PackageName, SelectionRequest, WorkspaceMember, WorkspaceSnapshot,
///     select,
/// };
/// use camino::Utf8PathBuf;
/// use semver::Version;
///
/// let member = |name: &str| WorkspaceMember::new(
///     PackageName::new(name),
///     Version::new(0, 1, 0),
///     PackageId::new(name),
///     Utf8PathBuf::from(format!("{name}/Cargo.toml")),
/// );
/// let snapshot = WorkspaceSnapshot::new(
///     Utf8PathBuf::from("/ws"),
///     vec![member("app"), member("foo")],
///     &[PackageId::new("app"), PackageId::new("foo")],
/// )
/// .expect("consistent snapshot");
/// let selection = select(&snapshot, &SelectionRequest::Default).expect("default members");
/// assert_eq!(selection.members().len(), 2);
/// ```
pub fn select(
    snapshot: &WorkspaceSnapshot,
    request: &SelectionRequest,
) -> Result<PackageSelection, SelectionError> {
    let members = match request {
        SelectionRequest::Default => default_selection(snapshot),
        SelectionRequest::Packages(specs) => package_selection(snapshot, specs)?,
        SelectionRequest::Workspace { exclude } => workspace_selection(snapshot, exclude)?,
    };
    PackageSelection::from_members(members.into_iter().cloned().collect())
}

/// Resolve Cargo's default member names to members.
fn default_selection(snapshot: &WorkspaceSnapshot) -> Vec<&WorkspaceMember> {
    snapshot
        .default_members()
        .iter()
        .filter_map(|name| snapshot.member(name))
        .collect()
}

/// Resolve an explicit `--package` request.
fn package_selection<'a>(
    snapshot: &'a WorkspaceSnapshot,
    specs: &[PackageSpec],
) -> Result<Vec<&'a WorkspaceMember>, SelectionError> {
    let mut matched = Vec::new();
    let mut unmatched = Vec::new();
    for spec in specs {
        let match_for_spec = snapshot
            .members()
            .iter()
            .find(|member| spec.matches(member));
        match match_for_spec {
            Some(member) => matched.push(member),
            None => unmatched.push(spec),
        }
    }
    if !unmatched.is_empty() {
        return Err(unknown_package(SpecFlag::Package, &unmatched, snapshot));
    }
    Ok(matched)
}

/// Resolve a `--workspace` request with its exclusions.
fn workspace_selection<'a>(
    snapshot: &'a WorkspaceSnapshot,
    exclude: &[PackageSpec],
) -> Result<Vec<&'a WorkspaceMember>, SelectionError> {
    let mut excluded = Vec::new();
    let mut unmatched = Vec::new();
    for spec in exclude {
        let matches = snapshot
            .members()
            .iter()
            .filter(|member| spec.matches(member))
            .collect::<Vec<_>>();
        if matches.is_empty() {
            unmatched.push(spec);
        } else {
            excluded.extend(matches);
        }
    }
    if !unmatched.is_empty() {
        return Err(unknown_package(SpecFlag::Exclude, &unmatched, snapshot));
    }
    Ok(snapshot
        .members()
        .iter()
        .filter(|member| !excluded.iter().any(|other| other.name() == member.name()))
        .collect())
}

/// Build the bounded unknown-package error for an unmatched specification set.
fn unknown_package(
    flag: SpecFlag,
    unmatched: &[&PackageSpec],
    snapshot: &WorkspaceSnapshot,
) -> SelectionError {
    let names = snapshot
        .members()
        .iter()
        .map(|member| member.name().clone())
        .collect::<Vec<PackageName>>();
    SelectionError::Unknown(Box::new(UnknownPackage::collect(flag, unmatched, &names)))
}
#[cfg(test)]
#[path = "selection_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "selection_exhaustive_tests.rs"]
mod exhaustive_tests;
