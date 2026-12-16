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
use crate::harness_plan::invocation::{InvocationSite, ParameterName, ResolvedInvocation};
use crate::harness_plan::invocation_error::{ArgumentPath, InvocationError};
use crate::harness_plan::kernel::ScopeEvent;
use crate::harness_plan::names::BindingId;
use crate::harness_plan::syntax::{Predicate, Rationale, RustType};
use crate::harness_plan::values::{ArgumentValue, BindingUse};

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
///         assert_eq!(id, &ObligationId::root(PlanSection::Forall, 0));
///         assert_eq!(binding.to_string(), "x");
///         assert_eq!(declared.source(), "u8");
///     }
///     _ => panic!("a symbolic operation must view as symbolic"),
/// }
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Operation(OperationRepr);

/// The private shape of an [`Operation`].
///
/// Each variant stores its fields once: the identity carries the section and the
/// position, so duplicating the position beside it would let the two disagree.
#[derive(Debug, Clone, PartialEq, Eq)]
enum OperationRepr {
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
    pub fn symbolic(position: usize, binding: BindingId, declared: RustType) -> Self {
        Self(OperationRepr::Symbolic {
            id: ObligationId::root(PlanSection::Forall, position),
            binding,
            declared,
        })
    }

    /// Assumes a predicate.
    #[must_use]
    pub fn assume(position: usize, predicate: Predicate, rationale: Rationale) -> Self {
        Self(OperationRepr::Assume {
            id: ObligationId::root(PlanSection::Assume, position),
            predicate,
            rationale,
        })
    }

    /// Asserts a predicate.
    #[must_use]
    pub fn assertion(position: usize, predicate: Predicate, rationale: Rationale) -> Self {
        Self(OperationRepr::Assert {
            id: ObligationId::root(PlanSection::Prove, position),
            predicate,
            rationale,
        })
    }

    /// Covers a predicate, witnessing that it is reachable.
    #[must_use]
    pub fn cover(position: usize, predicate: Predicate, rationale: Rationale) -> Self {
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
        arguments: IndexMap<ParameterName, ArgumentValue>,
        result: BindingId,
    ) -> Result<Self, InvocationError> {
        let invocation = ResolvedInvocation::try_new(
            InvocationSite::Let(position),
            action,
            arguments,
            Some(result),
        )?;
        Ok(Self(OperationRepr::Invoke {
            id: ObligationId::root(PlanSection::Let, position),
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
        arguments: IndexMap<ParameterName, ArgumentValue>,
        result: Option<BindingId>,
    ) -> Result<Self, InvocationError> {
        let id = ObligationId::root(PlanSection::for_invocation(result.is_some()), position);
        let invocation =
            ResolvedInvocation::try_new(InvocationSite::Do(position), action, arguments, result)?;
        Ok(Self(OperationRepr::Invoke { id, invocation }))
    }

    /// Lends a read-only view to a renderer.
    #[must_use]
    pub fn view(&self) -> OperationView<'_> {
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

    /// Returns the operation's obligation identity.
    #[must_use]
    pub fn id(&self) -> &ObligationId {
        match &self.0 {
            OperationRepr::Symbolic { id, .. }
            | OperationRepr::Assume { id, .. }
            | OperationRepr::Invoke { id, .. }
            | OperationRepr::Assert { id, .. }
            | OperationRepr::Cover { id, .. } => id,
        }
    }

    /// Returns the operation's section, which always matches its kind.
    #[must_use]
    pub fn section(&self) -> PlanSection {
        self.id().section()
    }
}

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

/// A recorded invocation and the operation index it came from.
#[derive(Debug, Clone)]
struct RecordedInvocation {
    /// The zero-based operation index of the invocation.
    operation_index: usize,
    /// The resolved invocation.
    invocation: ResolvedInvocation,
}

/// The adapter's running state: interning tables plus the events so far.
#[derive(Debug, Default)]
pub(crate) struct OperationScan {
    /// Binding identities in the order they first appeared.
    bindings: Vec<BindingId>,
    /// Obligation identities in the order they first appeared.
    identities: Vec<ObligationId>,
    /// One event per examined operation.
    events: Vec<ScopeEvent>,
    /// One identity per examined operation, for structural diagnostics.
    operation_ids: Vec<ObligationId>,
    /// The reported use path per event, per use ordinal.
    use_paths: Vec<Vec<ArgumentPath>>,
    /// Invocations seen so far, with their operation indices.
    invocations: Vec<RecordedInvocation>,
    /// The binding each event defines, when it defines one.
    defined: Vec<Option<BindingId>>,
    /// The binding each event uses, in use order.
    used: Vec<Vec<BindingId>>,
}

impl OperationScan {
    /// Records one operation and reduces it to a scope event.
    ///
    /// # Errors
    ///
    /// Returns [`OrdinalOverflow`] when an identity would need an ordinal beyond
    /// `u32::MAX`, which no allocatable plan reaches.
    pub(crate) fn push(&mut self, operation: &Operation) -> Result<(), OrdinalOverflow> {
        let position = self.events.len();
        let identity = intern_identity(&self.identities, operation.id())?;
        let (defined, uses, paths) = operation_events(operation, &mut self.bindings)?;
        self.identities.push(operation.id().clone());
        self.events.push(ScopeEvent::new(
            defined.as_ref().map(|(ordinal, _)| *ordinal),
            uses.iter().map(|(ordinal, _)| *ordinal).collect(),
            identity,
        ));
        self.defined.push(defined.map(|(_, binding)| binding));
        self.used
            .push(uses.iter().map(|(_, binding)| binding.clone()).collect());
        self.operation_ids.push(operation.id().clone());
        self.use_paths.push(paths);
        if let OperationRepr::Invoke { invocation, .. } = &operation.0 {
            self.invocations.push(RecordedInvocation {
                operation_index: position,
                invocation: invocation.clone(),
            });
        }
        Ok(())
    }

    /// Returns the events recorded so far.
    pub(crate) fn events(&self) -> &[ScopeEvent] {
        &self.events
    }

    /// Returns the binding identity an ordinal stands for.
    pub(crate) fn binding_at(&self, ordinal: u32) -> Option<&BindingId> {
        self.bindings.get(ordinal as usize)
    }

    /// Returns the binding an event defines, when it defines one.
    pub(crate) fn defined_binding(&self, index: usize) -> Option<BindingId> {
        self.defined.get(index).and_then(Option::clone)
    }

    /// Returns the binding one use refers to, by event and use position.
    pub(crate) fn use_binding(&self, index: usize, position: usize) -> Option<BindingId> {
        self.used.get(index)?.get(position).cloned()
    }

    /// Returns the operation identity at one event index.
    pub(crate) fn identity_at(&self, index: usize) -> Option<&ObligationId> {
        self.operation_ids.get(index)
    }

    /// Returns the argument path of one use within one event.
    pub(crate) fn use_path(&self, index: usize, position: usize) -> Option<&ArgumentPath> {
        self.use_paths.get(index)?.get(position)
    }

    /// Returns the operation index of the first inconsistent action signature.
    ///
    /// An invocation is inconsistent when an earlier invocation of the same
    /// canonical action declared a different signature
    /// (`INV-consistent-action`). The index is the later invocation's, because
    /// that is the operation whose resolution contradicts an earlier one.
    pub(crate) fn first_inconsistent_action(&self) -> Option<(usize, &ResolvedAction)> {
        self.invocations
            .iter()
            .enumerate()
            .find(|(index, recorded)| self.conflicts_with_earlier(*index, recorded))
            .map(|(_, recorded)| (recorded.operation_index, recorded.invocation.action()))
    }

    /// Reports whether an invocation disagrees with an earlier one.
    fn conflicts_with_earlier(&self, index: usize, recorded: &RecordedInvocation) -> bool {
        self.invocations.iter().take(index).any(|earlier| {
            earlier.invocation.action().name() == recorded.invocation.action().name()
                && !earlier
                    .invocation
                    .action()
                    .same_signature(recorded.invocation.action())
        })
    }
}

/// An ordinal would not fit the kernel's integer representation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("the plan has more than {u32::MAX} operations or bindings, which cannot be represented")]
pub(crate) struct OrdinalOverflow;

/// Interns an identity, returning its ordinal.
fn intern_identity(identities: &[ObligationId], id: &ObligationId) -> Result<u32, OrdinalOverflow> {
    match identities.iter().position(|seen| seen == id) {
        Some(ordinal) => ordinal_of(ordinal),
        None => ordinal_of(identities.len()),
    }
}

/// Interns a binding identity, returning its ordinal.
fn intern_binding(
    bindings: &mut Vec<BindingId>,
    binding: &BindingId,
) -> Result<u32, OrdinalOverflow> {
    match bindings.iter().position(|seen| seen == binding) {
        Some(ordinal) => ordinal_of(ordinal),
        None => {
            let ordinal = ordinal_of(bindings.len())?;
            bindings.push(binding.clone());
            Ok(ordinal)
        }
    }
}

/// Converts a zero-based interning position to an ordinal.
fn ordinal_of(position: usize) -> Result<u32, OrdinalOverflow> {
    u32::try_from(position).map_err(|_| OrdinalOverflow)
}

/// Returns an operation's defined ordinal, use ordinals and use paths.
fn operation_events(
    operation: &Operation,
    bindings: &mut Vec<BindingId>,
) -> Result<
    (
        Option<(u32, BindingId)>,
        Vec<(u32, BindingId)>,
        Vec<ArgumentPath>,
    ),
    OrdinalOverflow,
> {
    match &operation.0 {
        OperationRepr::Symbolic { binding, .. } => Ok((
            Some((intern_binding(bindings, binding)?, binding.clone())),
            Vec::new(),
            Vec::new(),
        )),
        OperationRepr::Assume { .. }
        | OperationRepr::Assert { .. }
        | OperationRepr::Cover { .. } => Ok((None, Vec::new(), Vec::new())),
        OperationRepr::Invoke { invocation, .. } => {
            let mut uses = Vec::new();
            let mut paths = Vec::new();
            for argument in invocation.arguments() {
                for use_site in argument.value().binding_uses() {
                    uses.push((
                        intern_binding(bindings, use_site.binding)?,
                        use_site.binding.clone(),
                    ));
                    paths.push(ArgumentPath::new(
                        argument.parameter().name().clone(),
                        use_site.path,
                    ));
                }
            }
            let defined = match invocation.result() {
                Some(result) => Some((intern_binding(bindings, result)?, result.clone())),
                None => None,
            };
            Ok((defined, uses, paths))
        }
    }
}
