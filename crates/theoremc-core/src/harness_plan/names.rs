//! Validated identifier domains for the harness plan.
//!
//! Bindings, action parameters, and struct-literal record fields are three
//! different identifier spaces. A parameter name is not a binding use, and a
//! field name is not either. Keeping them as distinct newtypes makes it
//! impossible to pass one where another is expected, and lets an adapter state
//! which uses it counts without first proving which names it is looking at
//! (decision D14).
//!
//! All three share [`validate_identifier`], so a plan accepts exactly the
//! identifiers the schema accepts. They differ in one extra rule:
//! [`BindingName`] additionally rejects `_` and every name beginning with the
//! reserved renderer prefix `__theoremc`, because a source binding name is
//! emitted verbatim as a Rust local by every Rust-based renderer (decision D7).

use std::fmt;

use crate::schema::validate_identifier;

/// The reserved prefix renderers use for their own generated locals.
///
/// A source binding whose name begins with this prefix could shadow or be
/// shadowed by a generated name, so bindings reject it.
pub const RESERVED_BINDING_PREFIX: &str = "__theoremc";

/// Which identifier space a [`NameDomain`] names, for diagnostics.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum NameDomain {
    /// A symbolic or result binding, emitted as a Rust local.
    Binding,
    /// An action parameter, taken from the declared signature.
    Parameter,
    /// A struct-literal record field, taken from the author's YAML key.
    Field,
}

impl NameDomain {
    /// Returns the domain's name in an error message.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Binding => "binding",
            Self::Parameter => "parameter",
            Self::Field => "field",
        }
    }
}

impl fmt::Display for NameDomain {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Why a plan identifier was rejected.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum NameError {
    /// The name failed the shared identifier rule.
    #[error("invalid {domain} name '{name}': {reason}")]
    Invalid {
        /// Which identifier space the name belongs to.
        domain: NameDomain,
        /// The rejected name.
        name: String,
        /// The shared validator's reason.
        reason: String,
    },
    /// A binding name was `_` or used the reserved renderer prefix.
    #[error(
        "invalid binding name '{name}': bindings must name a value a predicate can refer to, so \
         '_' and names beginning with the reserved prefix '__theoremc' are refused"
    )]
    Reserved {
        /// The rejected binding name.
        name: String,
    },
}

/// Declares one identifier newtype sharing the plan's validation rule.
///
/// The macro keeps the three domains textually identical apart from the
/// binding-specific reserved-name rule, so they cannot drift.
macro_rules! name_newtype {
    ($(#[$meta:meta])* $name:ident, $domain:ident, $extra:expr) => {
        $(#[$meta])*
        #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub struct $name(String);

        impl $name {
            /// Validates and wraps one name.
            ///
            /// # Errors
            ///
            /// Returns [`NameError`] when the name fails the shared identifier
            /// rule, or the binding-specific reserved-name rule.
            pub fn try_new(name: impl Into<String>) -> Result<Self, NameError> {
                let name = name.into();
                validate_identifier(&name).map_err(|error| NameError::Invalid {
                    domain: NameDomain::$domain,
                    name: name.clone(),
                    reason: error.to_string(),
                })?;
                let check: fn(&str) -> bool = $extra;
                if check(&name) {
                    return Err(NameError::Reserved {
                        name,
                    });
                }
                Ok(Self(name))
            }

            /// Returns the validated name.
            #[must_use]
            pub fn as_str(&self) -> &str {
                &self.0
            }
        }

        impl AsRef<str> for $name {
            fn as_ref(&self) -> &str {
                self.as_str()
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(&self.0)
            }
        }
    };
}

name_newtype!(
    /// A symbolic or result binding name.
    ///
    /// A binding name is emitted verbatim as a Rust local by every Rust-based
    /// renderer, because opaque predicates refer to bindings by their source
    /// names. `_` and the reserved renderer prefix are therefore refused.
    ///
    /// # Examples
    ///
    /// ```
    /// use theoremc_core::harness_plan::BindingName;
    ///
    /// let once = BindingName::try_new("once").expect("a plain identifier is accepted");
    /// assert_eq!(once.as_str(), "once", "a legal binding name keeps its text");
    ///
    /// assert!(BindingName::try_new("_").is_err(), "'_' names no value a predicate can use");
    /// assert!(
    ///     BindingName::try_new("__theoremc_scratch").is_err(),
    ///     "the renderer reserves its own prefix",
    /// );
    /// ```
    BindingName,
    Binding,
    is_reserved_binding_name
);

name_newtype!(
    /// An action parameter name, taken from the declared signature.
    ///
    /// # Examples
    ///
    /// ```
    /// use theoremc_core::harness_plan::ParameterName;
    ///
    /// assert_eq!(
    ///     ParameterName::try_new("value").expect("valid").as_str(),
    ///     "value",
    ///     "a legal parameter name keeps its text",
    /// );
    /// assert!(ParameterName::try_new("fn").is_err(), "keywords are rejected");
    /// ```
    ParameterName,
    Parameter,
    |_: &str| false
);

name_newtype!(
    /// A struct-literal record field name, taken from the author's YAML key.
    ///
    /// # Examples
    ///
    /// ```
    /// use theoremc_core::harness_plan::FieldName;
    ///
    /// assert_eq!(
    ///     FieldName::try_new("id").expect("valid").as_str(),
    ///     "id",
    ///     "a legal field name keeps its text",
    /// );
    /// assert!(FieldName::try_new("1bad").is_err(), "field names are identifiers");
    /// ```
    FieldName,
    Field,
    |_: &str| false
);

/// Reports whether a binding name collides with the renderer's own namespace.
fn is_reserved_binding_name(name: &str) -> bool {
    name == "_" || name.starts_with(RESERVED_BINDING_PREFIX)
}

/// What a binding refers to.
///
/// Only author-named source bindings exist in this task. Later work adds
/// `Derived(ObligationId)` for law intermediates that have no author name;
/// inventing a name for those would put a generated name into semantic
/// identity, which ADR-0007 invariant 7 forbids (decision D7).
///
/// # Examples
///
/// ```
/// use theoremc_core::harness_plan::{BindingId, BindingName};
///
/// let source = BindingId::source("once").expect("a valid binding name");
/// assert_eq!(
///     source.name().map(|name| name.as_str()),
///     Some("once"),
///     "a source binding exposes its author name",
/// );
/// ```
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BindingId {
    /// A binding the author named.
    Source(BindingName),
}

impl BindingId {
    /// Wraps an author-named binding.
    ///
    /// # Errors
    ///
    /// Returns [`NameError`] when the name is not a legal binding name.
    pub fn source(name: impl Into<String>) -> Result<Self, NameError> {
        Ok(Self::Source(BindingName::try_new(name)?))
    }

    /// Returns the author's name, when the binding has one.
    #[must_use]
    pub const fn name(&self) -> Option<&BindingName> {
        match self {
            Self::Source(name) => Some(name),
        }
    }
}

impl fmt::Display for BindingId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Source(name) => name.fmt(f),
        }
    }
}
