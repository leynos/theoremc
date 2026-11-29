//! The ambiguity payload for single-target package requests.

use std::fmt;

use serde_json::{Map, Value, json};

use crate::diagnostic::{Diagnostic, DiagnosticCode};

use super::MAX_ENUMERATED_VALUES;
use super::identity::PackageName;
use super::model::WorkspaceMember;

/// A single-target request matched several packages.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct AmbiguousSelection {
    /// The bounded selected names in ascending order.
    names: Vec<PackageName>,
    /// How many packages the selection holds.
    total: usize,
}

impl AmbiguousSelection {
    /// Collect the selected member names, bounded to the enumerated-value
    /// limit.
    pub(crate) fn collect(members: &[WorkspaceMember]) -> Self {
        Self {
            names: members
                .iter()
                .take(MAX_ENUMERATED_VALUES)
                .map(|member| member.name().clone())
                .collect(),
            total: members.len(),
        }
    }

    /// Build an instance from already bounded parts.
    ///
    /// # Examples
    ///
    /// ```
    /// use cargo_theorem::workspace::{AmbiguousSelection, PackageName};
    ///
    /// let ambiguous = AmbiguousSelection::new(
    ///     vec![PackageName::new("app"), PackageName::new("foo")],
    ///     2,
    /// );
    /// assert_eq!(ambiguous.names().len(), 2);
    /// assert_eq!(ambiguous.total(), 2);
    /// ```
    #[must_use]
    pub const fn new(names: Vec<PackageName>, total: usize) -> Self {
        Self { names, total }
    }

    /// Return the bounded selected names in ascending order.
    ///
    /// # Examples
    ///
    /// ```
    /// use cargo_theorem::workspace::{AmbiguousSelection, PackageName};
    ///
    /// let ambiguous = AmbiguousSelection::new(vec![PackageName::new("app")], 1);
    /// assert_eq!(ambiguous.names(), [PackageName::new("app")]);
    /// ```
    #[must_use]
    pub fn names(&self) -> &[PackageName] {
        &self.names
    }

    /// Return how many packages the selection holds.
    ///
    /// # Examples
    ///
    /// ```
    /// use cargo_theorem::workspace::AmbiguousSelection;
    ///
    /// let ambiguous = AmbiguousSelection::new(vec![], 4);
    /// assert_eq!(ambiguous.total(), 4);
    /// ```
    #[must_use]
    pub const fn total(&self) -> usize {
        self.total
    }

    /// Build the structured diagnostic for this failure.
    ///
    /// # Examples
    ///
    /// ```
    /// use cargo_theorem::workspace::AmbiguousSelection;
    /// use cargo_theorem::diagnostic::DiagnosticCode;
    ///
    /// let ambiguous = AmbiguousSelection::new(vec![], 0);
    /// assert_eq!(
    ///     ambiguous.diagnostic().code,
    ///     DiagnosticCode::SelectionAmbiguous
    ///   );
    /// ```
    #[must_use]
    pub fn diagnostic(&self) -> Diagnostic {
        let mut arguments = Map::new();
        arguments.insert("valid_values_total".into(), json!(self.total));
        arguments.insert(
            "valid_values_truncated".into(),
            Value::from(self.names.len() < self.total),
        );
        Diagnostic::new(
            DiagnosticCode::SelectionAmbiguous,
            "several packages match; pass --package to select exactly one",
            arguments,
        )
        .with_valid_values(self.names.iter().map(ToString::to_string).collect())
    }
}

impl fmt::Display for AmbiguousSelection {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("several packages match; pass --package to select exactly one")
    }
}
