//! Author-written Rust text and the predicates built from it.
//!
//! A theorem plan contains three kinds of author-written Rust: a symbolic
//! value's declared type, an action signature's parameter and return types, and
//! opaque expressions used as assumptions, assertions, and witnesses. All three
//! are *source text*, validated syntactically and then kept as text.
//!
//! Each value stores two strings:
//!
//! - the author's trimmed source, for messages and for rendering; and
//! - the canonical token text produced by `syn`, used for equality and hashing.
//!
//! Canonical text makes `a==b` and `a == b` compare equal, which a future
//! plan-equivalence check needs, and matches how the schema already compares
//! types (`rust_syntax::rust_type::canonical_token_stream`, decision D2).
//! `syn` trees are not stored: they lack `Eq` under the pinned feature set,
//! would bind the plan to one parser version, and their `proc-macro2`-derived
//! representation is neither `Send` nor `Sync`.
//!
//! Author text may contain anything a Rust expression or type may contain,
//! including identifiers that resemble a renderer's output. The model makes no
//! claim to the contrary; what it does keep out of identity is text *it* would
//! generate (ADR-0007 invariant 7).

use std::fmt;

use crate::rust_syntax::{expr, rust_type};

/// A validated Rust type, kept as source and canonical text.
///
/// # Examples
///
/// ```
/// use theoremc_core::harness_plan::RustType;
///
/// let loose = RustType::try_new("Vec < u8 >").expect("a valid Rust type");
/// let tight = RustType::try_new("Vec<u8>").expect("a valid Rust type");
/// assert_eq!(loose, tight, "types compare by canonical text");
/// assert_eq!(
///     loose.source(),
///     "Vec < u8 >",
///     "the source text is retained beside canonical text",
/// );
///
/// assert!(RustType::try_new("not a type %%").is_err(), "malformed types are rejected");
/// ```
#[derive(Debug, Clone)]
pub struct RustType {
    /// The author's trimmed source text.
    source: String,
    /// The canonical token text used for equality.
    canonical: String,
}

impl RustType {
    /// Validates a Rust type string.
    ///
    /// # Errors
    ///
    /// Returns [`SyntaxError::Type`] when the text does not parse as one Rust
    /// type.
    pub fn try_new(source: impl Into<String>) -> Result<Self, SyntaxError> {
        let raw = source.into();
        let trimmed = raw.trim();
        let canonical = rust_type::canonical_token_stream(trimmed)
            .ok_or_else(|| SyntaxError::Type { text: raw.clone() })?;
        Ok(Self {
            source: trimmed.to_owned(),
            canonical,
        })
    }

    /// Returns the author's trimmed source text.
    #[must_use]
    pub fn source(&self) -> &str {
        &self.source
    }

    /// Returns the canonical token text.
    #[must_use]
    pub fn canonical(&self) -> &str {
        &self.canonical
    }
}

impl PartialEq for RustType {
    fn eq(&self, other: &Self) -> bool {
        self.canonical == other.canonical
    }
}

impl Eq for RustType {}

impl std::hash::Hash for RustType {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.canonical.hash(state);
    }
}

impl fmt::Display for RustType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.source)
    }
}

/// A validated Rust expression, kept as source and canonical text.
///
/// The expression must be one expression: blocks, loops, `let`, assignments,
/// and flow-control forms are refused, exactly as the schema refuses them.
///
/// # Examples
///
/// ```
/// use theoremc_core::harness_plan::RustExpression;
///
/// let spaced = RustExpression::try_new("once == twice").expect("one comparison");
/// let tight = RustExpression::try_new("once==twice").expect("one comparison");
/// assert_eq!(spaced, tight, "expressions compare by canonical text");
///
/// assert!(
///     RustExpression::try_new("{ let x = 1; x }").is_err(),
///     "a block is not a single expression",
/// );
/// ```
#[derive(Debug, Clone)]
pub struct RustExpression {
    /// The author's trimmed source text.
    source: String,
    /// The canonical token text used for equality.
    canonical: String,
}

impl RustExpression {
    /// Validates a Rust expression string.
    ///
    /// # Errors
    ///
    /// Returns [`SyntaxError::Expression`] when the text does not parse as one
    /// non-statement Rust expression.
    pub fn try_new(source: impl Into<String>) -> Result<Self, SyntaxError> {
        let raw = source.into();
        let trimmed = raw.trim();
        let (_, canonical) =
            expr::canonical_token_stream(trimmed).map_err(|reason| SyntaxError::Expression {
                text: raw.clone(),
                reason,
            })?;
        Ok(Self {
            source: trimmed.to_owned(),
            canonical,
        })
    }

    /// Returns the author's trimmed source text.
    #[must_use]
    pub fn source(&self) -> &str {
        &self.source
    }

    /// Returns the canonical token text.
    #[must_use]
    pub fn canonical(&self) -> &str {
        &self.canonical
    }
}

impl PartialEq for RustExpression {
    fn eq(&self, other: &Self) -> bool {
        self.canonical == other.canonical
    }
}

impl Eq for RustExpression {}

impl std::hash::Hash for RustExpression {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.canonical.hash(state);
    }
}

impl fmt::Display for RustExpression {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.source)
    }
}

/// Why author-written Rust text was rejected.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum SyntaxError {
    /// The text did not parse as one Rust type.
    #[error("'{text}' is not a valid Rust type")]
    Type {
        /// The rejected text.
        text: String,
    },
    /// The text did not parse as one non-statement Rust expression.
    #[error("'{text}' is not a valid theorem expression: {reason}")]
    Expression {
        /// The rejected text.
        text: String,
        /// The parser's or the statement-form rule's reason.
        reason: String,
    },
    /// A rationale was empty or entirely whitespace.
    #[error("a rationale must explain why the obligation holds")]
    EmptyRationale,
}

/// A predicate the plan asserts, assumes, or covers.
///
/// Exactly one form exists in this task: an *opaque* Rust expression. The
/// variant is explicit so that no part of the system can claim an arbitrary
/// Rust expression is backend-neutral; a future backend must either support a
/// documented subset or refuse the operation before emitting output (ADR-0006
/// decision 3; ADR-0007 invariant 6).
///
/// # Examples
///
/// ```
/// use theoremc_core::harness_plan::{Predicate, RustExpression};
///
/// let expression = RustExpression::try_new("x <= 200").expect("one comparison");
/// let predicate = Predicate::opaque(expression);
/// assert!(
///     matches!(predicate, Predicate::OpaqueRust(_)),
///     "an opaque predicate wraps a Rust expression",
/// );
/// assert_eq!(
///     predicate.source(),
///     "x <= 200",
///     "the predicate exposes its author text",
/// );
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Predicate {
    /// A Rust expression the plan treats as uninterpreted text.
    OpaqueRust(RustExpression),
}

impl Predicate {
    /// Tags a validated expression as opaque Rust.
    #[must_use]
    pub const fn opaque(expression: RustExpression) -> Self {
        Self::OpaqueRust(expression)
    }

    /// Returns the expression's author-written source text.
    #[must_use]
    pub fn source(&self) -> &str {
        match self {
            Self::OpaqueRust(expression) => expression.source(),
        }
    }

    /// Returns the underlying expression.
    #[must_use]
    pub const fn expression(&self) -> &RustExpression {
        match self {
            Self::OpaqueRust(expression) => expression,
        }
    }
}

impl fmt::Display for Predicate {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.source())
    }
}

/// The author's explanation of why an obligation holds.
///
/// A rationale is free prose, but it may not be empty or all whitespace: the
/// schema already requires a `because` for every assumption, assertion, and
/// witness, and the plan keeps that requirement so a renderer never has to
/// invent a justification.
///
/// # Examples
///
/// ```
/// use theoremc_core::harness_plan::Rationale;
///
/// let why = Rationale::try_new("normalizing twice equals normalizing once")
///     .expect("non-empty prose");
/// assert_eq!(
///     why.as_str(),
///     "normalizing twice equals normalizing once",
///     "a rationale keeps its text",
/// );
///
/// assert!(Rationale::try_new("   ").is_err(), "whitespace is not a reason");
/// ```
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Rationale(String);

impl Rationale {
    /// Validates and wraps a rationale.
    ///
    /// # Errors
    ///
    /// Returns [`SyntaxError::EmptyRationale`] when the text is empty or all
    /// whitespace.
    pub fn try_new(text: impl Into<String>) -> Result<Self, SyntaxError> {
        let raw = text.into();
        if raw.trim().is_empty() {
            return Err(SyntaxError::EmptyRationale);
        }
        Ok(Self(raw))
    }

    /// Returns the rationale text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl AsRef<str> for Rationale {
    fn as_ref(&self) -> &str {
        self.as_str()
    }
}

impl fmt::Display for Rationale {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}
