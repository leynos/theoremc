//! Workspace selection, metadata, and resolution errors.
//!
//! Every error exposes a `diagnostic` method, so a command renders one
//! structured document without parsing message text. The payloads that can
//! grow are boxed, which keeps `Result` values small. Metadata and
//! selection-result errors live in [`metadata_error`](super::metadata_error)
//! and [`selection`](super::selection); this module owns the selection-request
//! errors, the resolution aggregate, and the shared re-exports.

use std::fmt;

use serde_json::{Map, Value, json};

use crate::diagnostic::{Diagnostic, DiagnosticCode};

use super::MAX_ENUMERATED_VALUES;
pub use super::ambiguous::AmbiguousSelection;
use super::identity::PackageName;
pub use super::metadata_error::{MetadataError, MetadataFailure};
pub use super::spec::SpecFlag;
use super::spec::{PackageSpec, SpecError};
use super::suggest::suggestions;

/// One or more specifications matched no workspace member.
///
/// The specifications are bounded to [`MAX_ENUMERATED_VALUES`] entries in
/// command-line order, and the total count is kept. Valid values are the first
/// 50 member names in ascending order.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct UnknownPackage {
    /// The flag the specifications came from.
    flag: SpecFlag,
    /// The bounded parts of the diagnostic.
    parts: UnknownPackageParts,
}

/// The already bounded parts of an [`UnknownPackage`] diagnostic.
///
/// The type is a defaulted data bag: every field has a default, so adding a
/// field stays source-compatible for construction with `..Default::default()`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct UnknownPackageParts {
    /// Distinct specifications in command-line order, already truncated.
    pub specs: Vec<String>,
    /// How many distinct specifications matched nothing.
    pub specs_total: usize,
    /// Member names in ascending order, already truncated.
    pub valid_values: Vec<PackageName>,
    /// How many members the workspace has.
    pub valid_values_total: usize,
    /// Ranked suggestions for the first unmatched specification.
    pub suggestions: Vec<String>,
}

impl UnknownPackage {
    /// Collect the unmatched specifications and the workspace's valid names.
    pub(crate) fn collect(
        flag: SpecFlag,
        unmatched: &[&PackageSpec],
        members: &[PackageName],
    ) -> Self {
        let mut specs = Vec::new();
        for spec in unmatched {
            let text = spec.to_string();
            if !specs.contains(&text) {
                specs.push(text);
            }
        }
        let specs_total = specs.len();
        specs.truncate(MAX_ENUMERATED_VALUES);
        let suggestions = specs
            .first()
            .map(|spec| suggestions(spec, members))
            .unwrap_or_default();
        let valid_values = members
            .iter()
            .take(MAX_ENUMERATED_VALUES)
            .cloned()
            .collect();
        Self::new(
            flag,
            UnknownPackageParts {
                specs,
                specs_total,
                valid_values,
                valid_values_total: members.len(),
                suggestions,
            },
        )
    }

    /// Build an instance from already bounded parts.
    ///
    /// # Examples
    ///
    /// ```
    /// use cargo_theorem::workspace::{SpecFlag, UnknownPackage, UnknownPackageParts};
    ///
    /// let unknown = UnknownPackage::new(
    ///     SpecFlag::Package,
    ///     UnknownPackageParts {
    ///         specs: vec![String::from("fop")],
    ///         specs_total: 1,
    ///         ..UnknownPackageParts::default()
    ///     },
    /// );
    /// assert_eq!(unknown.flag(), SpecFlag::Package);
    /// assert_eq!(unknown.specs(), ["fop"]);
    /// assert_eq!(unknown.specs_total(), 1);
    /// ```
    #[must_use]
    pub const fn new(flag: SpecFlag, parts: UnknownPackageParts) -> Self {
        Self { flag, parts }
    }

    /// Return the flag the specifications came from.
    ///
    /// # Examples
    ///
    /// ```
    /// use cargo_theorem::workspace::{SpecFlag, UnknownPackage, UnknownPackageParts};
    ///
    /// let unknown = UnknownPackage::new(SpecFlag::Exclude, UnknownPackageParts::default());
    /// assert_eq!(unknown.flag(), SpecFlag::Exclude);
    /// ```
    #[must_use]
    pub const fn flag(&self) -> SpecFlag {
        self.flag
    }

    /// Return the bounded, ordered, deduplicated unmatched specifications.
    ///
    /// # Examples
    ///
    /// ```
    /// use cargo_theorem::workspace::{SpecFlag, UnknownPackage, UnknownPackageParts};
    ///
    /// let unknown = UnknownPackage::new(
    ///     SpecFlag::Package,
    ///     UnknownPackageParts { specs: vec![String::from("fop")], ..Default::default() },
    /// );
    /// assert_eq!(unknown.specs(), ["fop"]);
    /// ```
    #[must_use]
    pub fn specs(&self) -> &[String] {
        &self.parts.specs
    }

    /// Return how many distinct specifications matched nothing.
    ///
    /// # Examples
    ///
    /// ```
    /// use cargo_theorem::workspace::{SpecFlag, UnknownPackage, UnknownPackageParts};
    ///
    /// let unknown = UnknownPackage::new(
    ///     SpecFlag::Exclude,
    ///     UnknownPackageParts { specs_total: 3, ..Default::default() },
    /// );
    /// assert_eq!(unknown.specs_total(), 3);
    /// ```
    #[must_use]
    pub const fn specs_total(&self) -> usize {
        self.parts.specs_total
    }

    /// Return the bounded valid member names in ascending order.
    ///
    /// # Examples
    ///
    /// ```
    /// use cargo_theorem::workspace::{PackageName, SpecFlag, UnknownPackage, UnknownPackageParts};
    ///
    /// let unknown = UnknownPackage::new(
    ///     SpecFlag::Package,
    ///     UnknownPackageParts {
    ///         valid_values: vec![PackageName::new("app")],
    ///         valid_values_total: 1,
    ///         ..Default::default()
    ///     },
    /// );
    /// assert_eq!(unknown.valid_values().len(), 1);
    /// ```
    #[must_use]
    pub fn valid_values(&self) -> &[PackageName] {
        &self.parts.valid_values
    }

    /// Return how many members the workspace has.
    ///
    /// # Examples
    ///
    /// ```
    /// use cargo_theorem::workspace::{SpecFlag, UnknownPackage, UnknownPackageParts};
    ///
    /// let unknown = UnknownPackage::new(
    ///     SpecFlag::Package,
    ///     UnknownPackageParts { valid_values_total: 7, ..Default::default() },
    /// );
    /// assert_eq!(unknown.valid_values_total(), 7);
    /// ```
    #[must_use]
    pub const fn valid_values_total(&self) -> usize {
        self.parts.valid_values_total
    }

    /// Return the ranked suggestions for the first unmatched specification.
    ///
    /// # Examples
    ///
    /// ```
    /// use cargo_theorem::workspace::{SpecFlag, UnknownPackage, UnknownPackageParts};
    ///
    /// let unknown = UnknownPackage::new(
    ///     SpecFlag::Package,
    ///     UnknownPackageParts {
    ///         specs: vec![String::from("fop")],
    ///         suggestions: vec![String::from("foo")],
    ///         ..Default::default()
    ///     },
    /// );
    /// assert_eq!(unknown.suggestions(), ["foo"]);
    /// ```
    #[must_use]
    pub fn suggestions(&self) -> &[String] {
        &self.parts.suggestions
    }

    /// Build the structured diagnostic for this failure.
    ///
    /// # Examples
    ///
    /// ```
    /// use cargo_theorem::workspace::{SpecFlag, UnknownPackage, UnknownPackageParts};
    /// use cargo_theorem::diagnostic::DiagnosticCode;
    ///
    /// let unknown = UnknownPackage::new(
    ///     SpecFlag::Package,
    ///     UnknownPackageParts {
    ///         specs: vec![String::from("fop")],
    ///         suggestions: vec![String::from("foo")],
    ///         ..Default::default()
    ///     },
    /// );
    /// assert_eq!(unknown.diagnostic().code, DiagnosticCode::PackageUnknown);
    /// ```
    #[must_use]
    pub fn diagnostic(&self) -> Diagnostic {
        let mut arguments = Map::new();
        arguments.insert("flag".into(), Value::from(self.flag.as_str()));
        arguments.insert("specs".into(), json!(self.parts.specs));
        arguments.insert("specs_total".into(), json!(self.parts.specs_total));
        arguments.insert(
            "valid_values_total".into(),
            json!(self.parts.valid_values_total),
        );
        arguments.insert(
            "valid_values_truncated".into(),
            Value::from(self.parts.valid_values.len() < self.parts.valid_values_total),
        );
        if !self.parts.suggestions.is_empty() {
            arguments.insert("suggestions".into(), json!(self.parts.suggestions));
        }
        Diagnostic::new(DiagnosticCode::PackageUnknown, self.to_string(), arguments)
            .with_valid_values(
                self.parts
                    .valid_values
                    .iter()
                    .map(ToString::to_string)
                    .collect(),
            )
    }
}

impl fmt::Display for UnknownPackage {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let noun = if self.parts.specs_total == 1 {
            "specification"
        } else {
            "specifications"
        };
        let quoted = self
            .parts
            .specs
            .iter()
            .map(|spec| format!("'{spec}'"))
            .collect::<Vec<_>>()
            .join(", ");
        write!(
            formatter,
            "{} {noun} {quoted} did not match any workspace member",
            self.flag.as_str()
        )
    }
}

/// Failure to turn selectors into a package selection.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum SelectionError {
    /// A specification could not be parsed.
    #[error(transparent)]
    Spec(#[from] SpecError),
    /// One or more specifications matched no member.
    #[error("{0}")]
    Unknown(Box<UnknownPackage>),
    /// The final selection was empty.
    #[error("the package selection is empty")]
    Empty,
    /// A single-target request matched several packages.
    #[error("{0}")]
    Ambiguous(Box<AmbiguousSelection>),
}

impl SelectionError {
    /// Build the structured diagnostic for this failure.
    ///
    /// # Examples
    ///
    /// ```
    /// use cargo_theorem::workspace::SelectionError;
    /// use cargo_theorem::diagnostic::DiagnosticCode;
    ///
    /// assert_eq!(
    ///     SelectionError::Empty.diagnostic().code,
    ///     DiagnosticCode::SelectionEmpty
    /// );
    /// ```
    #[must_use]
    pub fn diagnostic(&self) -> Diagnostic {
        match self {
            Self::Spec(error) => spec_diagnostic(error),
            Self::Unknown(unknown) => unknown.diagnostic(),
            Self::Empty => {
                Diagnostic::new(DiagnosticCode::SelectionEmpty, self.to_string(), Map::new())
            }
            Self::Ambiguous(ambiguous) => ambiguous.diagnostic(),
        }
    }
}

/// Build the diagnostic for a malformed or globbed specification.
fn spec_diagnostic(error: &SpecError) -> Diagnostic {
    let code = match error {
        SpecError::GlobUnsupported { .. } => DiagnosticCode::PackageGlobUnsupported,
        SpecError::Empty | SpecError::Invalid { .. } => DiagnosticCode::PackageInvalidSpec,
    };
    Diagnostic::new(code, error.to_string(), Map::new())
}

/// Failure to resolve selectors into a concrete package selection.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum ResolutionError {
    /// The selectors themselves were rejected.
    #[error(transparent)]
    Selection(#[from] SelectionError),
    /// The workspace could not be loaded or translated.
    #[error(transparent)]
    Metadata(#[from] MetadataError),
}

impl ResolutionError {
    /// Build the structured diagnostic for this failure.
    ///
    /// # Examples
    ///
    /// ```
    /// use cargo_theorem::workspace::{ResolutionError, SelectionError};
    /// use cargo_theorem::diagnostic::DiagnosticCode;
    ///
    /// let error = ResolutionError::from(SelectionError::Empty);
    /// assert_eq!(error.diagnostic().code, DiagnosticCode::SelectionEmpty);
    /// ```
    #[must_use]
    pub fn diagnostic(&self) -> Diagnostic {
        match self {
            Self::Selection(error) => error.diagnostic(),
            Self::Metadata(error) => error.diagnostic(),
        }
    }
}
