//! Read-only views of a plan operation.
//!
//! A renderer must never be able to build an operation or mutate one, so the
//! representation in `super::operation` is private and this module lends the
//! fields through [`OperationView`]. The view is a plain enum over references
//! whose variants mirror the private representation, so a renderer reads an
//! operation's kind and data without being able to construct either.

use crate::harness_plan::identity::{ObligationId, PlanSection};
use crate::harness_plan::invocation::ResolvedInvocation;
use crate::harness_plan::names::BindingId;
use crate::harness_plan::operation::{Operation, OperationRepr};
use crate::harness_plan::syntax::{Predicate, Rationale, RustType};

/// A borrowed, read-only view of an [`Operation`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OperationView<'a> {
    /// A symbolic binding: its identity, binding, and declared type.
    Symbolic {
        /// The operation's obligation identity.
        id: &'a ObligationId,
        /// The binding the value is named by.
        binding: &'a BindingId,
        /// The declared type of the value.
        declared: &'a RustType,
    },
    /// An assumption: its identity, predicate, and rationale.
    Assume {
        /// The operation's obligation identity.
        id: &'a ObligationId,
        /// The assumed predicate.
        predicate: &'a Predicate,
        /// The author's justification.
        rationale: &'a Rationale,
    },
    /// A resolved invocation.
    Invoke {
        /// The operation's obligation identity.
        id: &'a ObligationId,
        /// The resolved invocation.
        invocation: &'a ResolvedInvocation,
    },
    /// An assertion: its identity, predicate, and rationale.
    Assert {
        /// The operation's obligation identity.
        id: &'a ObligationId,
        /// The asserted predicate.
        predicate: &'a Predicate,
        /// The author's justification.
        rationale: &'a Rationale,
    },
    /// A cover: its identity, predicate, and rationale.
    Cover {
        /// The operation's obligation identity.
        id: &'a ObligationId,
        /// The covered predicate.
        predicate: &'a Predicate,
        /// The author's justification.
        rationale: &'a Rationale,
    },
}

impl<'a> OperationView<'a> {
    /// Returns the operation's obligation identity.
    #[must_use]
    pub const fn id(self) -> &'a ObligationId {
        match self {
            Self::Symbolic { id, .. }
            | Self::Assume { id, .. }
            | Self::Invoke { id, .. }
            | Self::Assert { id, .. }
            | Self::Cover { id, .. } => id,
        }
    }

    /// Reports whether this operation is a `cover` in the witness section.
    #[must_use]
    pub fn is_source_witness(self) -> bool {
        matches!(self, Self::Cover { .. }) && self.id().section() == PlanSection::Witness
    }
}

impl Operation {
    /// Returns the operation's obligation identity.
    #[must_use]
    pub const fn id(&self) -> &ObligationId {
        self.view().id()
    }

    /// Returns the operation's section, which always matches its kind.
    #[must_use]
    pub const fn section(&self) -> PlanSection {
        self.id().section()
    }

    /// Lends a read-only view to a renderer.
    #[must_use]
    pub const fn view(&self) -> OperationView<'_> {
        match &self.0 {
            OperationRepr::Symbolic {
                id,
                binding,
                declared,
            } => OperationView::Symbolic {
                id,
                binding,
                declared,
            },
            OperationRepr::Assume {
                id,
                predicate,
                rationale,
            } => OperationView::Assume {
                id,
                predicate,
                rationale,
            },
            OperationRepr::Invoke { id, invocation } => OperationView::Invoke { id, invocation },
            OperationRepr::Assert {
                id,
                predicate,
                rationale,
            } => OperationView::Assert {
                id,
                predicate,
                rationale,
            },
            OperationRepr::Cover {
                id,
                predicate,
                rationale,
            } => OperationView::Cover {
                id,
                predicate,
                rationale,
            },
        }
    }
}
