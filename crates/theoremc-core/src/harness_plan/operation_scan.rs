//! The operation-to-scope-event adapter.
//!
//! The validator never sees operations directly. This module reduces each one to
//! a [`ScopeEvent`]: an optional defined *binding ordinal*, an ordered sequence
//! of *used* binding ordinals, and an *identity ordinal*. Both domains are
//! interned separately, in first-appearance order, because the verified kernel
//! reasons over integers and must not be able to conflate a binding with an
//! obligation identity (decision D23).
//!
//! Because the plan is scanned in source order and each event is built as its
//! operation is examined, an ordinal is simply the index of that identity in the
//! order it first appeared. The ordinals never leave the validation run; the
//! diagnostics keep the domain values, which this adapter also records beside
//! each event so an error can name the binding and argument it blames.

use crate::harness_plan::action::ResolvedAction;
use crate::harness_plan::identity::ObligationId;
use crate::harness_plan::invocation::ResolvedInvocation;
use crate::harness_plan::invocation_error::ArgumentPath;
use crate::harness_plan::kernel::ScopeEvent;
use crate::harness_plan::names::BindingId;
use crate::harness_plan::operation::{Operation, OperationRepr};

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

/// One operation's contribution to a scope event, before interning collapses
/// the domain bindings into ordinals.
type OperationEvents = (
    Option<(u32, BindingId)>,
    Vec<(u32, BindingId)>,
    Vec<ArgumentPath>,
);

/// An ordinal would not fit the kernel's integer representation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("the plan has more operations or bindings than can be represented as ordinals")]
pub(crate) struct OrdinalOverflow;

/// Interns an identity, returning its ordinal.
fn intern_identity(identities: &[ObligationId], id: &ObligationId) -> Result<u32, OrdinalOverflow> {
    ordinal_of(
        identities
            .iter()
            .position(|seen| seen == id)
            .unwrap_or(identities.len()),
    )
}

/// Interns a binding identity, returning its ordinal.
fn intern_binding(
    bindings: &mut Vec<BindingId>,
    binding: &BindingId,
) -> Result<u32, OrdinalOverflow> {
    if let Some(ordinal) = bindings.iter().position(|seen| seen == binding) {
        return ordinal_of(ordinal);
    }
    let ordinal = ordinal_of(bindings.len())?;
    bindings.push(binding.clone());
    Ok(ordinal)
}

/// Converts a zero-based interning position to an ordinal.
fn ordinal_of(position: usize) -> Result<u32, OrdinalOverflow> {
    u32::try_from(position).map_err(|_| OrdinalOverflow)
}

/// Returns an operation's defined ordinal, use ordinals and use paths.
fn operation_events(
    operation: &Operation,
    bindings: &mut Vec<BindingId>,
) -> Result<OperationEvents, OrdinalOverflow> {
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
