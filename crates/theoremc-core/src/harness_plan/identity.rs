//! Identity and provenance values for the harness plan.
//!
//! Three identities are deliberately separate (decision D3):
//!
//! - [`TheoremPath`] names the theorem's file, normalized and relative;
//! - `TheoremName` (from the schema) names the theorem within that file;
//! - [`ObligationId`] names one proof obligation inside the plan.
//!
//! [`PlanProvenance`] records where the plan came from without pretending to
//! know a line number. The schema domain model drops source spans after raw
//! conversion, so provenance is structural: the zero-based index of the YAML
//! document inside its file. Reordering documents therefore changes
//! provenance, never theorem identity (ADR-0007 invariant 9).

use std::fmt;

use crate::path_format::normalize_path_separators;
use crate::schema::TheoremName;

/// The theorem's source path, normalized and relative to the package root.
///
/// Separators are normalized with
/// [`normalize_path_separators`](crate::path_format::normalize_path_separators),
/// exactly as `theorem_file!` does before computing the harness key, so a plan
/// built on any host names the same file. Absolute paths and paths containing a
/// `..` segment are rejected: a plan must describe a file inside the package,
/// and snapshots must stay machine-independent (decision D16). Windows drive
/// prefixes (`C:/...` or `C:relative`) are rejected on every host, so a plan
/// validated on Unix cannot smuggle in a Windows absolute path.
///
/// A current-directory component (`./theorems/proof.theorem`) is accepted and
/// preserved unchanged, matching the existing theorem-file path policy. Removing
/// leading `./` is deferred to the canonical external theorem identifier work
/// (roadmap 4.2.2) rather than performed inconsistently here.
///
/// # Examples
///
/// ```
/// use theoremc_core::harness_plan::TheoremPath;
///
/// let path = TheoremPath::try_new(r"theorems\nested\idempotence.theorem")
///     .expect("a relative path is accepted");
/// assert_eq!(
///     path.as_str(),
///     "theorems/nested/idempotence.theorem",
///     "windows separators normalize to forward slashes",
/// );
///
/// let current_dir = TheoremPath::try_new("./theorems/proof.theorem")
///     .expect("a current-directory component is accepted");
/// assert_eq!(
///     current_dir.as_str(),
///     "./theorems/proof.theorem",
///     "current-directory components are preserved",
/// );
///
/// assert!(TheoremPath::try_new("/etc/theorem").is_err(), "absolute paths are rejected");
/// assert!(TheoremPath::try_new("../escape.theorem").is_err(), "parent traversal is rejected");
/// ```
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TheoremPath(String);

impl TheoremPath {
    /// Validates and normalizes a theorem path.
    ///
    /// # Errors
    ///
    /// Returns [`PathError`] when the path is empty, absolute, or contains a
    /// `..` segment.
    pub fn try_new(path: impl AsRef<str>) -> Result<Self, PathError> {
        let normalized = normalize_path_separators(path.as_ref());
        if normalized.is_empty() {
            return Err(PathError::Empty);
        }
        if normalized.starts_with('/') || has_windows_drive_prefix(&normalized) {
            return Err(PathError::Absolute { path: normalized });
        }
        if normalized.split('/').any(|segment| segment == "..") {
            return Err(PathError::NotRelative { path: normalized });
        }
        Ok(Self(normalized))
    }

    /// Returns the normalized path.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl AsRef<str> for TheoremPath {
    fn as_ref(&self) -> &str {
        self.as_str()
    }
}

impl fmt::Display for TheoremPath {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Reports whether `path` starts with a Windows drive designator.
///
/// A drive prefix is an ASCII letter followed by `:`; both `C:/x` (absolute on
/// Windows) and `C:relative` (drive-relative) are host-independent absolute
/// forms that have no meaning inside a package root.
fn has_windows_drive_prefix(path: &str) -> bool {
    let mut chars = path.chars();
    matches!(
        (chars.next(), chars.next()),
        (Some(letter), Some(':')) if letter.is_ascii_alphabetic()
    )
}

/// Why a [`TheoremPath`] was rejected.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum PathError {
    /// The path was empty.
    #[error("theorem path must not be empty")]
    Empty,
    /// The path was absolute.
    #[error("theorem path '{path}' must be relative to the package root")]
    Absolute {
        /// The normalized path that was rejected.
        path: String,
    },
    /// The path climbed out of the package.
    #[error("theorem path '{path}' must not contain '..' segments")]
    NotRelative {
        /// The normalized path that was rejected.
        path: String,
    },
}

/// The theorem a plan describes: its file path and its name.
///
/// Both inputs are the ones `mangle::theorem_key` uses, so a renderer that
/// needs the existing theorem key can recompute it from an identity without
/// this module owning a second canonical scheme. The still-pending canonical
/// external theorem ID (roadmap 4.2.2) is not implemented here.
///
/// # Examples
///
/// ```
/// use theoremc_core::harness_plan::{TheoremIdentity, TheoremPath};
/// use theoremc_core::schema::TheoremName;
///
/// let identity = TheoremIdentity::new(
///     TheoremPath::try_new("theorems/idempotence.theorem").expect("path is relative"),
///     TheoremName::new("NormalizeIsIdempotent".to_owned()).expect("a valid theorem name"),
/// );
/// assert_eq!(
///     identity.path().as_str(),
///     "theorems/idempotence.theorem",
///     "the identity keeps its normalized relative path",
/// );
/// assert_eq!(
///     identity.name().as_str(),
///     "NormalizeIsIdempotent",
///     "the identity keeps its theorem name",
/// );
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct TheoremIdentity {
    /// The theorem's source path.
    path: TheoremPath,
    /// The theorem's validated name.
    name: TheoremName,
}

impl TheoremIdentity {
    /// Combines a validated path and name.
    #[must_use]
    pub const fn new(path: TheoremPath, name: TheoremName) -> Self {
        Self { path, name }
    }

    /// Returns the theorem's source path.
    #[must_use]
    pub const fn path(&self) -> &TheoremPath {
        &self.path
    }

    /// Returns the theorem's name.
    #[must_use]
    pub const fn name(&self) -> &TheoremName {
        &self.name
    }

    /// Returns the literal `path#name` key the mangler hashes.
    ///
    /// This mirrors `mangle::theorem_key` for the same inputs so a renderer
    /// does not need to reconstruct the pair.
    #[must_use]
    pub fn key(&self) -> String {
        format!("{}#{}", self.path.as_str(), self.name.as_str())
    }
}

impl fmt::Display for TheoremIdentity {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}#{}", self.path, self.name)
    }
}

/// Where a plan came from: the zero-based index of its YAML document.
///
/// # Examples
///
/// ```
/// use theoremc_core::harness_plan::PlanProvenance;
///
/// assert_eq!(
///     PlanProvenance::new(0).document_index(),
///     0,
///     "zero is a valid zero-based document index",
/// );
/// assert_eq!(
///     PlanProvenance::new(3).document_index(),
///     3,
///     "three round-trips as the document index",
/// );
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PlanProvenance {
    /// Zero-based position of the document in its source file.
    document_index: usize,
}

impl PlanProvenance {
    /// Records a document's index.
    #[must_use]
    pub const fn new(document_index: usize) -> Self {
        Self { document_index }
    }

    /// Returns the zero-based document index.
    #[must_use]
    pub const fn document_index(self) -> usize {
        self.document_index
    }
}

/// The section an obligation belongs to.
///
/// Sections are the plan's operation families. An identity's section always
/// agrees with its operation's kind, because typed constructors derive both
/// from one decision (decision D17; `INV-section-kind`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PlanSection {
    /// A symbolic `forall` binding.
    Forall,
    /// An assumption.
    Assume,
    /// A `let` result binding.
    Let,
    /// A `do` step, whether or not it binds a result.
    Do,
    /// An assertion.
    Prove,
    /// A cover that witnesses reachability.
    Witness,
}

impl PlanSection {
    /// Returns the section's name in an obligation identity.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Forall => "forall",
            Self::Assume => "assume",
            Self::Let => "let",
            Self::Do => "do",
            Self::Prove => "prove",
            Self::Witness => "witness",
        }
    }
}

impl fmt::Display for PlanSection {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// The stable identity of one proof obligation.
///
/// The root form is `section[position]`, with a zero-based position among the
/// operations of that kind, for example `prove[0]` or `let[1]` (ADR-0006
/// decision 6). Positions are structural: they change when an author reorders
/// items, and stable author-facing aliases are roadmap step 6.1.
///
/// The display grammar reserves child segments,
/// `section[position](.label([index])?)*` with labels matching `[a-z][a-z0-9_]*`,
/// for later tasks: `let[1].must` (5.2.2), `do[2].maybe.do[0]` (5.2.3), and
/// `prove[2].law.idempotent.relation` (5.4.x). This task stores roots only.
///
/// The type is intentionally neither `Copy` nor `const`-constructible:
/// children can then be added inside the representation without changing any
/// call site (decision D4).
///
/// # Examples
///
/// ```
/// use theoremc_core::harness_plan::{ObligationId, PlanSection};
///
/// let id = ObligationId::root(PlanSection::Prove, 0);
/// assert_eq!(
///     id.to_string(),
///     "prove[0]",
///     "the root obligation renders section and position",
/// );
/// assert_eq!(
///     id.section(),
///     PlanSection::Prove,
///     "the root section round-trips",
/// );
/// assert_eq!(id.position(), 0, "the root position round-trips");
///
/// let child_grammar = ObligationId::root(PlanSection::Let, 1);
/// assert_eq!(
///     child_grammar.to_string(),
///     "let[1]",
///     "a later obligation renders section and position",
/// );
/// ```
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ObligationId {
    /// The operation family this identity names.
    section: PlanSection,
    /// Zero-based position among operations of that family.
    position: usize,
}

impl ObligationId {
    /// Builds the root identity `section[position]`.
    #[must_use]
    pub const fn root(section: PlanSection, position: usize) -> Self {
        Self { section, position }
    }

    /// Returns the obligation's section.
    #[must_use]
    pub const fn section(&self) -> PlanSection {
        self.section
    }

    /// Returns the obligation's zero-based position in its section.
    #[must_use]
    pub const fn position(&self) -> usize {
        self.position
    }
}

impl fmt::Display for ObligationId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}[{}]", self.section, self.position)
    }
}
