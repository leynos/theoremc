//! Internal backend-neutral harness plan.
//!
//! Theoremc validates a `.theorem` document into schema types and then renders
//! a Kani harness. Those two steps must not touch each other directly: the
//! renderer lives in `theoremc-macros`, while proof meaning belongs to
//! `theoremc-core` ([ADR-0006]). This module is the middle seam. It holds a
//! plan of resolved operations - acquire a symbolic value, assume a predicate,
//! invoke a resolved action and bind its result, assert a predicate, cover a
//! witness - expressed without Kani syntax, token streams, or generated Rust
//! names.
//!
//! # Stability
//!
//! This is an **unstable internal interface**. It is hidden from rendered
//! documentation, carries no semantic-versioning commitment, is not
//! re-exported by the `theoremc` facade, and may change with any later task
//! that consumes it ([ADR-0006] non-goals). It is public at all only because
//! the Kani renderer in `theoremc-macros` reaches it across a crate boundary.
//!
//! # Construction contract
//!
//! Plans exist only through validating constructors. Leaf values validate their
//! own invariants; aggregates validate cross-item invariants;
//! [`HarnessPlan::try_new`] checks every plan-level invariant exactly once. A
//! renderer may therefore rely on a constructed plan being well formed without
//! re-checking it. No accessor permits mutation.
//!
//! The well-formedness contract is:
//!
//! - every binding used by an operation is defined by an earlier operation
//!   (`INV-scope`);
//! - no binding is defined twice, plan-wide (`INV-unique-binding`);
//! - no obligation identity is repeated (`INV-unique-identity`);
//! - repeated invocations of one canonical action agree on its signature
//!   (`INV-consistent-action`);
//! - an operation's identity section agrees with its kind
//!   (`INV-section-kind`), which the typed constructors make unrepresentable
//!   otherwise;
//! - a plan that requires a witness contains a `cover` operation
//!   (`INV-witness`).
//!
//! The first violation is selected deterministically: the earliest operation
//! with a scope violation, or the earliest operation with an inconsistent
//! action signature, choosing the smaller operation index and, at one
//! operation, scope before action consistency. Missing-witness validation runs
//! only after both structural scans are clean (decision D24).
//!
//! # What this module deliberately does not contain
//!
//! No lowering from `TheoremDoc`, no Kani rendering, no nested `maybe` scopes,
//! no semantic-law expansion, no operation-equivalence relation, and no
//! backend trait. Those belong to roadmap tasks 5.1.2 to 5.4.
//!
//! [ADR-0006]: https://github.com/leynos/theoremc/blob/main/docs/adrs/adr-0006-backend-neutral-harness-planning-boundary.md

mod action;
mod evidence;
mod identity;
mod invocation;
mod invocation_error;
mod kernel;
mod names;
mod operation;
mod operation_scan;
mod operation_view;
mod plan;
mod syntax;
mod values;

#[cfg(test)]
#[path = "kernel_tests.rs"]
mod kernel_tests;

#[cfg(test)]
#[path = "kernel_oracle_tests.rs"]
mod kernel_oracle_tests;

#[cfg(test)]
#[path = "kernel_property_tests.rs"]
mod kernel_property_tests;

#[cfg(test)]
#[path = "kernel_differential_tests.rs"]
mod kernel_differential_tests;

#[cfg(test)]
#[path = "kernel_classification_tests.rs"]
mod kernel_classification_tests;

#[cfg(test)]
#[path = "identity_tests.rs"]
mod identity_tests;

#[cfg(test)]
#[path = "values_tests.rs"]
mod values_tests;

#[cfg(test)]
#[path = "action_tests.rs"]
mod action_tests;

#[cfg(test)]
#[path = "invocation_tests.rs"]
mod invocation_tests;

#[cfg(test)]
#[path = "invocation_view_tests.rs"]
mod invocation_view_tests;

#[cfg(test)]
#[path = "operation_tests.rs"]
mod operation_tests;

#[cfg(test)]
#[path = "plan_test_support.rs"]
mod plan_test_support;

#[cfg(test)]
#[path = "plan_tests.rs"]
mod plan_tests;

#[cfg(test)]
#[path = "plan_oracle.rs"]
mod plan_oracle;

#[cfg(test)]
#[path = "plan_precedence_tests.rs"]
mod plan_precedence_tests;

#[cfg(test)]
#[path = "boundary_rules.rs"]
mod boundary_rules;

#[cfg(test)]
#[path = "boundary_fields.rs"]
mod boundary_fields;

#[cfg(test)]
#[path = "boundary_imports.rs"]
mod boundary_imports;

#[cfg(test)]
#[path = "boundary_parser.rs"]
mod boundary_parser;

#[cfg(test)]
#[path = "boundary_tests.rs"]
mod boundary_tests;

#[cfg(test)]
#[path = "boundary_identity_tests.rs"]
mod boundary_identity_tests;

#[cfg(test)]
#[path = "display_tests.rs"]
mod display_tests;

#[cfg(test)]
#[path = "accessor_tests.rs"]
mod accessor_tests;

#[cfg(any(test, feature = "test-support"))]
#[doc(hidden)]
pub mod test_fixtures;

#[cfg(test)]
#[path = "test_fixtures_infallible.rs"]
pub mod test_fixtures_infallible;

pub use action::{ActionError, ActionParameter, InvocationMode, PassingMode, ResolvedAction};
pub use evidence::{EvidencePlan, KaniEvidencePlan, VacuityPolicy};
pub use identity::{
    ObligationId, PathError, PlanProvenance, PlanSection, TheoremIdentity, TheoremPath,
};
pub use invocation::{
    InvocationSite, ResolvedArgument, ResolvedInvocation, ResolvedInvocationView,
};
pub use invocation_error::{ArgumentPath, ArgumentSegment, InvocationError, InvocationErrorKind};
pub use kernel::{
    ScopeEvent, ScopeViolation, ScopeViolationKind, contains_ordinal, first_scope_violation,
};
pub use names::{
    BindingId, BindingName, FieldName, NameDomain, NameError, ParameterName,
    RESERVED_BINDING_PREFIX,
};
pub use operation::Operation;
pub use operation_view::OperationView;
pub use plan::{HarnessPlan, PlanError};
pub use syntax::{Predicate, Rationale, RustExpression, RustType, SyntaxError};
pub use values::{
    ArgumentValue, ArgumentValueView, FiniteF64, PlanLiteral, PlanValue, PlanValueError,
    RecordField,
};

/// Construction-boundary compile-time contracts.
///
/// The type system keeps an ill-typed operation from existing and keeps a plan
/// immutable after construction. Negative compile-fail fixtures and matching
/// compile-pass fixtures live in `tests/construction_contracts.rs` and
/// `tests/ui/`.
///
/// A valid construction through the checked API:
///
/// ```
/// use theoremc_core::harness_plan::{
///     BindingId, ObligationId, Operation, OperationView, PlanSection, RustType,
/// };
/// let operation = Operation::symbolic(
///     0,
///     BindingId::source("x").expect("a legal binding name"),
///     RustType::try_new("u8").expect("a Rust type"),
/// );
/// assert_eq!(
///     operation.view().id(),
///     &ObligationId::root(PlanSection::Forall, 0),
///     "the constructor derives the identity from the operation kind",
/// );
/// ```
#[cfg(doctest)]
mod construction_doctests {}
