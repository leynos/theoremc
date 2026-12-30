//! Structured invocation errors and the argument paths that locate them.
//!
//! An [`InvocationError`] carries the action, the offending parameter when it
//! names one, a kind that distinguishes arity from type shape, and — when the
//! failure is nested — an [`ArgumentPath`] locating it below the argument root.
//! A path renders as `parameter.field[0].field`, which is the same information a
//! reader needs to find the YAML item, without claiming a line number the model
//! does not have (decision D18).

use std::fmt;

use crate::canonical_action_name::CanonicalActionName;
use crate::harness_plan::names::{FieldName, ParameterName};

/// One step of a path from an argument root to a nested value.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ArgumentSegment<'a> {
    /// A record field, by author-written name.
    Field(&'a FieldName),
    /// A list element, by zero-based index.
    Element(usize),
}

impl fmt::Display for ArgumentSegment<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Field(name) => name.fmt(f),
            Self::Element(index) => write!(f, "[{index}]"),
        }
    }
}

/// A path from an invocation's argument root to one nested value.
///
/// The first segment names the declared parameter; later segments name record
/// fields and list elements in traversal order.
///
/// # Examples
///
/// ```
/// use theoremc_core::harness_plan::{ArgumentPath, ArgumentSegment, ParameterName};
///
/// let path = ArgumentPath::new(
///     ParameterName::try_new("config").expect("valid"),
///     vec![ArgumentSegment::Element(0)],
/// );
/// assert_eq!(
///     path.to_string(),
///     "config[0]",
///     "an argument path renders its parameter and steps",
/// );
/// ```
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ArgumentPath {
    /// The declared parameter the path starts at.
    parameter: ParameterName,
    /// Field and element steps below the argument root.
    segments: Vec<OwnedSegment>,
}

/// An owned mirror of [`ArgumentSegment`], so a path outlives the argument.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
enum OwnedSegment {
    /// A record field, by name.
    Field(FieldName),
    /// A list element, by zero-based index.
    Element(usize),
}

impl ArgumentPath {
    /// Builds a path from a parameter name and borrowed segments.
    #[must_use]
    pub fn new(parameter: ParameterName, segments: Vec<ArgumentSegment<'_>>) -> Self {
        Self {
            parameter,
            segments: segments
                .into_iter()
                .map(|segment| match segment {
                    ArgumentSegment::Field(name) => OwnedSegment::Field(name.clone()),
                    ArgumentSegment::Element(index) => OwnedSegment::Element(index),
                })
                .collect(),
        }
    }

    /// Returns the declared parameter the path starts at.
    #[must_use]
    pub const fn parameter(&self) -> &ParameterName {
        &self.parameter
    }
}

impl fmt::Display for ArgumentPath {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.parameter.fmt(f)?;
        for segment in &self.segments {
            match segment {
                OwnedSegment::Field(name) => write!(f, ".{name}")?,
                OwnedSegment::Element(index) => write!(f, "[{index}]")?,
            }
        }
        Ok(())
    }
}

/// Why an invocation's arguments did not match the declared signature.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct InvocationError {
    /// The action being invoked.
    pub action: CanonicalActionName,
    /// The parameter the failure concerns, when it names one.
    pub parameter: Option<ParameterName>,
    /// Which kind of mismatch occurred.
    pub kind: InvocationErrorKind,
    /// Where below the argument root the failure occurred, when nested.
    pub path: Option<ArgumentPath>,
}

impl std::error::Error for InvocationError {}

impl fmt::Display for InvocationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "action '{}'", self.action)?;
        if let Some(parameter) = &self.parameter {
            write!(f, ", parameter '{parameter}'")?;
        }
        if let Some(path) = &self.path {
            write!(f, ", at argument '{path}'")?;
        }
        write!(f, ": ")?;
        self.kind.fmt(f)
    }
}

/// The kind of an [`InvocationError`].
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum InvocationErrorKind {
    /// An argument named a parameter the signature does not declare.
    #[error("the signature declares no such parameter")]
    UndeclaredParameter,
    /// A declared parameter had no argument.
    #[error("the signature declares this parameter but no argument was supplied")]
    MissingParameter,
    /// A `let` invocation had no result binding.
    #[error("a let invocation must bind its result to a name")]
    MissingLetResult,
    /// A record argument targeted a parameter type that cannot name a struct.
    #[error(
        "a record argument needs a path type with no generic arguments, \
         but the declared type is '{declared}'"
    )]
    UnsupportedRecordType {
        /// The declared parameter type that refused a record.
        declared: String,
    },
}
