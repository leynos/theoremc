//! Resolved action signatures.
//!
//! A theorem's `Let.call` and `Do.call` steps both lower to one representation:
//! [`ResolvedInvocation`](super::ResolvedInvocation). Its *signature* half lives
//! here: the declared parameters in order, the return type, the passing mode each
//! parameter implies, and the semantic action identity.
//!
//! The declared signature is embedded in the invocation rather than looked up in
//! a plan-level table: ADR-0007 invariant 2 keeps the canonical action name as
//! semantic identity and treats any mangled Rust path as backend binding, so a
//! renderer derives `crate::theorem_actions::...` itself. Embedding also hands a
//! renderer the signature at the call site (decision D8).
//!
//! The passing mode is derived from the declared type and never chosen by the
//! caller, so a plan cannot claim a borrow the signature does not describe
//! (ADR-0007 invariant 12).

use std::fmt;

use crate::canonical_action_name::CanonicalActionName;
use crate::harness_plan::syntax::RustType;

/// How a renderer passes one argument.
///
/// The plan records the mode the *declared parameter type* implies; it is not
/// chosen by the caller and never applies a conversion of its own (ADR-0006
/// decision 5, ADR-0007 invariant 12).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PassingMode {
    /// The parameter takes the value by move.
    Move,
    /// The parameter takes a shared reference.
    SharedBorrow,
    /// The parameter takes a mutable reference.
    MutableBorrow,
}

impl PassingMode {
    /// Returns the mode's spelling in diagnostics.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Move => "move",
            Self::SharedBorrow => "shared borrow",
            Self::MutableBorrow => "mutable borrow",
        }
    }
}

impl fmt::Display for PassingMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// How a renderer invokes the action.
///
/// Only plain calls exist in this task; `Must` arrives with roadmap 5.2.2 and
/// is a semantic policy on the invocation rather than a rendering special case
/// (ADR-0006 decision 4).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum InvocationMode {
    /// Call the action and continue.
    Call,
}

impl InvocationMode {
    /// Returns the mode's spelling in diagnostics.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Call => "call",
        }
    }
}

impl fmt::Display for InvocationMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// One parameter of a resolved action signature.
///
/// The passing mode is derived from the declared type, never supplied by the
/// caller, so a plan cannot claim a borrow the signature does not describe.
///
/// # Examples
///
/// ```
/// use theoremc_core::harness_plan::{ActionParameter, ParameterName, PassingMode, RustType};
///
/// let parameter = ActionParameter::new(
///     ParameterName::try_new("value").expect("valid"),
///     RustType::try_new("&u8").expect("valid"),
/// );
/// assert_eq!(parameter.passing_mode(), PassingMode::SharedBorrow);
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ActionParameter {
    /// The declared parameter name.
    name: ParameterName,
    /// The declared parameter type.
    declared: RustType,
}

impl ActionParameter {
    /// Builds one declared parameter.
    #[must_use]
    pub const fn new(name: ParameterName, declared: RustType) -> Self {
        Self { name, declared }
    }

    /// Returns the parameter's name.
    #[must_use]
    pub const fn name(&self) -> &ParameterName {
        &self.name
    }

    /// Returns the parameter's declared type.
    #[must_use]
    pub const fn declared(&self) -> &RustType {
        &self.declared
    }

    /// Returns the passing mode the declared type implies.
    ///
    /// Only the outermost reference counts: `&mut T` is a mutable borrow, `&T`
    /// and `&'static T` are shared borrows, and everything else, including
    /// `Box<&mut T>` and `Option<&T>`, moves.
    #[must_use]
    pub fn passing_mode(&self) -> PassingMode {
        match crate::rust_syntax::rust_type::parse(self.declared.source()) {
            Ok(syn::Type::Reference(reference)) if reference.mutability.is_some() => {
                PassingMode::MutableBorrow
            }
            Ok(syn::Type::Reference(_)) => PassingMode::SharedBorrow,
            _ => PassingMode::Move,
        }
    }

    /// Reports whether a record argument may express this parameter's type.
    ///
    /// A struct literal needs a path type with no qualified self and no generic
    /// arguments, after removing at most one reference layer. `Vec<u8>`,
    /// `Box<Config>`, `Option<&T>` and a bare `&mut T` target are therefore
    /// refused before rendering, with structural context.
    #[must_use]
    pub fn accepts_record(&self) -> bool {
        let Ok(mut parsed) = crate::rust_syntax::rust_type::parse(self.declared.source()) else {
            return false;
        };
        if let syn::Type::Reference(reference) = parsed {
            parsed = *reference.elem;
        }
        let syn::Type::Path(path) = parsed else {
            return false;
        };
        path.qself.is_none()
            && path
                .path
                .segments
                .iter()
                .all(|segment| matches!(segment.arguments, syn::PathArguments::None))
    }
}

/// A resolved action: its canonical name and its declared signature.
///
/// # Examples
///
/// ```
/// use theoremc_core::harness_plan::{ActionParameter, ParameterName, ResolvedAction, RustType};
/// use theoremc_core::canonical_action_name::CanonicalActionName;
///
/// let action = ResolvedAction::try_new(
///     CanonicalActionName::new("demo.normalize").expect("canonical"),
///     vec![ActionParameter::new(
///         ParameterName::try_new("value").expect("valid"),
///         RustType::try_new("&u8").expect("valid"),
///     )],
///     RustType::try_new("u8").expect("valid"),
/// )
/// .expect("distinct parameters");
/// assert_eq!(action.name().as_str(), "demo.normalize");
/// assert_eq!(action.parameters().len(), 1);
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ResolvedAction {
    /// The canonical action name: semantic identity, not a Rust path.
    name: CanonicalActionName,
    /// Declared parameters in signature order.
    parameters: Vec<ActionParameter>,
    /// The declared return type.
    returns: RustType,
}

impl ResolvedAction {
    /// Builds a resolved action from its declared signature.
    ///
    /// # Errors
    ///
    /// Returns [`ActionError::DuplicateParameter`] when two parameters share a
    /// name.
    pub fn try_new(
        name: CanonicalActionName,
        parameters: Vec<ActionParameter>,
        returns: RustType,
    ) -> Result<Self, ActionError> {
        for (index, parameter) in parameters.iter().enumerate() {
            let earlier = parameters
                .iter()
                .take(index)
                .any(|previous| previous.name() == parameter.name());
            if earlier {
                return Err(ActionError::DuplicateParameter {
                    action: name,
                    parameter: parameter.name().clone(),
                });
            }
        }
        Ok(Self {
            name,
            parameters,
            returns,
        })
    }

    /// Returns the canonical action name.
    #[must_use]
    pub const fn name(&self) -> &CanonicalActionName {
        &self.name
    }

    /// Returns the declared parameters in signature order.
    #[must_use]
    pub fn parameters(&self) -> &[ActionParameter] {
        &self.parameters
    }

    /// Returns the declared return type.
    #[must_use]
    pub const fn returns(&self) -> &RustType {
        &self.returns
    }

    /// Reports whether two resolve of the same action describe one signature.
    ///
    /// Names, declaration order, and both parameter and return types must
    /// agree, with types compared by canonical text.
    #[must_use]
    pub fn same_signature(&self, other: &Self) -> bool {
        self.name == other.name
            && self.returns == other.returns
            && self.parameters.len() == other.parameters.len()
            && self
                .parameters
                .iter()
                .zip(other.parameters.iter())
                .all(|(left, right)| {
                    left.name() == right.name() && left.declared() == right.declared()
                })
    }
}

/// Why a resolved action was rejected.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum ActionError {
    /// Two parameters shared a name.
    #[error("action '{action}' declares parameter '{parameter}' more than once")]
    DuplicateParameter {
        /// The action whose signature repeats a name.
        action: CanonicalActionName,
        /// The repeated parameter name.
        parameter: ParameterName,
    },
}
