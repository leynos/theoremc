//! Plan operations and the adapter from operations to scope events.
//!
//! An [`Operation`] is one of five kinds, and its kind always agrees with its
//! obligation identity's section (`INV-section-kind`). That is enforced by
//! construction, not by a check: the representation is private, so there is no
//! public way to build an assumption carrying an assertion's identity, and there
//! is no public predicate payload that could be rewrapped under the wrong
//! variant (decision D22). A renderer reads operations through
//! [`OperationView`], which borrows; it cannot construct or mutate one.
//!
//! # The adapter
//!
//! [`OperationScan`] reduces each operation to a [`ScopeEvent`] by interning
//! binding identities and obligation identities into *separate* ordinal spaces.
//! Because the plan is validated in operation order, and each event is built as
//! its operation is examined, an ordinal is simply "the index of this identity
//! in the order it first appeared". The ordinal never leaves the validation
//! run, and the two spaces never mix, so a binding named the same as a
//! parameter or a field cannot collide with it (decision D23).
//!
//! Argument uses are collected in declared parameter order and, within an
//! argument, depth-first over record fields and list elements. The adapter keeps
//! a parallel [`ArgumentPath`] per use so a diagnostic can point at the nested
//! argument a use came from; that path is diagnostic data, not event data.
//!
//! Ordinal conversion is fallible rather than saturating: a plan with more than
//! `u32::MAX` operations could not be allocated on any real host, but an
//! explicit error keeps the conversion honest and matches the proof's premise
//! that ordinals are representable.

use indexmap::IndexMap;

use crate::harness_plan::action::ResolvedAction;
use crate::harness_plan::identity::{ObligationId, PlanSection};
use crate::harness_plan::invocation::{InvocationSite, ResolvedInvocation};
use crate::harness_plan::invocation_error::InvocationError;
use crate::harness_plan::names::{BindingId, ParameterName};
use crate::harness_plan::syntax::{Predicate, Rationale, RustType};
use crate::harness_plan::values::ArgumentValue;

/// One operation in a plan.
///
/// # Examples
///
/// ```
/// use theoremc_core::harness_plan::{
///     BindingId, ObligationId, Operation, OperationView, PlanSection, RustType,
/// };
///
/// let operation = Operation::symbolic(
///     0,
///     BindingId::source("x").expect("valid binding name"),
///     RustType::try_new("u8").expect("valid type"),
/// );
/// match operation.view() {
///     OperationView::Symbolic { id, binding, declared } => {
///         assert_eq!(
///             id,
///             &ObligationId::root(PlanSection::Forall, 0),
///             "the symbolic identity names its section and position",
///         );
///         assert_eq!(binding.to_string(), "x", "the binding name round-trips");
///         assert_eq!(declared.source(), "u8", "the declared type round-trips");
///     }
///     _ => panic!("a symbolic operation must view as symbolic"),
/// }
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Operation(pub(crate) OperationRepr);

/// The private shape of an [`Operation`].
///
/// Each variant stores its fields once: the identity carries the section and the
/// position, so duplicating the position beside it would let the two disagree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum OperationRepr {
    /// Acquire a symbolic value named by a source binding.
    Symbolic {
        /// The obligation identity, always in the `forall` section.
        id: ObligationId,
        /// The binding the symbolic value is named by.
        binding: BindingId,
        /// The declared type of the symbolic value.
        declared: RustType,
    },
    /// Assume a predicate, for a recorded reason.
    Assume {
        /// The obligation identity, always in the `assume` section.
        id: ObligationId,
        /// The assumed predicate.
        predicate: Predicate,
        /// The author's justification.
        rationale: Rationale,
    },
    /// Invoke a resolved action.
    Invoke {
        /// The obligation identity, in the `let` or `do` section.
        id: ObligationId,
        /// The resolved invocation.
        invocation: ResolvedInvocation,
    },
    /// Assert a predicate, for a recorded reason.
    Assert {
        /// The obligation identity, always in the `prove` section.
        id: ObligationId,
        /// The asserted predicate.
        predicate: Predicate,
        /// The author's justification.
        rationale: Rationale,
    },
    /// Cover a predicate, recording that it is reachable.
    Cover {
        /// The obligation identity, always in the `witness` section.
        id: ObligationId,
        /// The covered predicate.
        predicate: Predicate,
        /// The author's justification.
        rationale: Rationale,
    },
}

impl Operation {
    /// Acquires a symbolic value.
    #[must_use]
    pub const fn symbolic(position: usize, binding: BindingId, declared: RustType) -> Self {
        Self(OperationRepr::Symbolic {
            id: ObligationId::root(PlanSection::Forall, position),
            binding,
            declared,
        })
    }

    /// Assumes a predicate.
    #[must_use]
    pub const fn assume(position: usize, predicate: Predicate, rationale: Rationale) -> Self {
        Self(OperationRepr::Assume {
            id: ObligationId::root(PlanSection::Assume, position),
            predicate,
            rationale,
        })
    }

    /// Asserts a predicate.
    #[must_use]
    pub const fn assertion(position: usize, predicate: Predicate, rationale: Rationale) -> Self {
        Self(OperationRepr::Assert {
            id: ObligationId::root(PlanSection::Prove, position),
            predicate,
            rationale,
        })
    }

    /// Covers a predicate, witnessing that it is reachable.
    #[must_use]
    pub const fn cover(position: usize, predicate: Predicate, rationale: Rationale) -> Self {
        Self(OperationRepr::Cover {
            id: ObligationId::root(PlanSection::Witness, position),
            predicate,
            rationale,
        })
    }

    /// Builds a `let` invocation, which always binds a result.
    ///
    /// # Errors
    ///
    /// Returns [`InvocationError`] when the arguments do not match the action's
    /// declared signature.
    pub fn let_call(
        position: usize,
        action: ResolvedAction,
        arguments: &IndexMap<ParameterName, ArgumentValue>,
        result: BindingId,
    ) -> Result<Self, InvocationError> {
        let site = InvocationSite::Let(position);
        let invocation = ResolvedInvocation::try_new(site, action, arguments, Some(result))?;
        Ok(Self(OperationRepr::Invoke {
            id: ObligationId::root(site.section(), position),
            invocation,
        }))
    }

    /// Builds a `do` invocation, whose result is optional.
    ///
    /// # Errors
    ///
    /// Returns [`InvocationError`] when the arguments do not match the action's
    /// declared signature.
    pub fn do_call(
        position: usize,
        action: ResolvedAction,
        arguments: &IndexMap<ParameterName, ArgumentValue>,
        result: Option<BindingId>,
    ) -> Result<Self, InvocationError> {
        let site = InvocationSite::Do(position);
        let invocation = ResolvedInvocation::try_new(site, action, arguments, result)?;
        // A `do` step keeps a `do` identity even when it binds a result: section
        // follows the source step, not whether the result is named.
        Ok(Self(OperationRepr::Invoke {
            id: ObligationId::root(site.section(), position),
            invocation,
        }))
    }
}
