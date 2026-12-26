//! Executable mirror of the flat binding-scope kernel.
//!
//! These are the executable functions whose bodies are compared with
//! `crates/theoremc-core/src/harness_plan/kernel.rs` by `verus_mirror.rs`.
//! The abstract model and proof obligations live in `model.rs` and the proof
//! modules beside it.

use vstd::prelude::*;

verus! {

use super::model::{
    ScopeEvent, ScopeViolation, ScopeViolationKind, admissible, contains_ordinal_spec,
    definition_is_fresh, definitions_of, first_undefined, identities_of, is_least_violation, scan,
    scan_from, uses_are_defined, wf,
};
use super::proofs_core::{
    lemma_first_undefined_use_agrees, lemma_kind_clean, lemma_kind_duplicate_definition,
    lemma_kind_duplicate_identity, lemma_kind_undefined,
};
use super::proofs_scan::{lemma_scan_first, lemma_scan_iff_wf, lemma_scan_some_not_wf};

/// The executable scan helpers, mirrored from production.
///
/// These sit beside the abstract model so the proof and the executable body
/// are reviewable together, and the mirror checker compares the marked bodies
/// with `crates/theoremc-core/src/harness_plan/kernel.rs`.
pub fn ordinal_at(keys: &[u32], index: usize) -> (result: Option<u32>)
    ensures
        match result {
            Some(key) => (index as int) < keys@.len() && key == keys@[index as int],
            None => (index as int) >= keys@.len(),
        },
{
    // MIRROR-BEGIN scope_ordinal_at
    keys.get(index).copied()
    // MIRROR-END scope_ordinal_at
}

/// The event at one position.
pub fn event_at(events: &[ScopeEvent], index: usize) -> (result: Option<&ScopeEvent>)
    ensures
        match result {
            Some(event) => (index as int) < events@.len() && event == events@[index as int],
            None => (index as int) >= events@.len(),
        },
{
    // MIRROR-BEGIN scope_event_at
    events.get(index)
    // MIRROR-END scope_event_at
}

/// The use ordinal at one position within `event`.
pub fn use_at(event: &ScopeEvent, position: usize) -> (result: Option<u32>)
    ensures
        match result {
            Some(key) => (position as int) < event.used@.len()
                && key == event.used@[position as int],
            None => (position as int) >= event.used@.len(),
        },
{
    // MIRROR-BEGIN scope_use_at
    event.used.get(position).copied()
    // MIRROR-END scope_use_at
}

/// Linear membership in an ordered vector.
pub fn contains_ordinal(keys: &[u32], key: u32) -> (found: bool)
    ensures
        found == contains_ordinal_spec(keys@, key),
{
    // MIRROR-BEGIN scope_contains_ordinal
    let mut index = 0;
    while index < keys.len()
        // ghost
        invariant // ghost
            index <= keys@.len(), // ghost
            forall|candidate: int| 0 <= candidate < index ==> keys@[candidate] != key, // ghost
        decreases keys.len() - index, // ghost
    {
        let candidate = ordinal_at(keys, index);
        if candidate == Some(key) {
            return true;
        }
        index += 1;
    }
    false
    // MIRROR-END scope_contains_ordinal
}

/// The first undefined use of `event`, as its ordered position.
pub fn first_undefined_use(event: &ScopeEvent, prior: &[u32]) -> (found: Option<usize>)
    ensures
        match found {
            Some(position) => {
                &&& (position as int) < event.used@.len()
                &&& !contains_ordinal_spec(prior@, event.used@[position as int])
                &&& forall|earlier: int| 0 <= earlier < position ==> contains_ordinal_spec(
                    prior@,
                    #[trigger] event.used@[earlier],
                )
            },
            None => uses_are_defined(event.used@, prior@),
        },
{
    // MIRROR-BEGIN scope_first_undefined_use
    let mut position = 0;
    while position < event.used.len()
        // ghost
        invariant // ghost
            position <= event.used@.len(), // ghost
            forall|earlier: int| 0 <= earlier < position ==> contains_ordinal_spec(prior@, #[trigger] event.used@[earlier]), // ghost
        decreases event.used.len() - position, // ghost
    {
        let key = use_at(event, position)?;
        if !contains_ordinal(prior, key) {
            return Some(position);
        }
        position += 1;
    }
    None
    // MIRROR-END scope_first_undefined_use
}

/// Returns which scope rule `event` breaks against the prefix before it.
///
/// The check order is the contract: an undefined use, then a duplicate
/// definition, then a duplicate identity.
pub fn violation_kind(
    event: &ScopeEvent,
    prior_bindings: &[u32],
    prior_identities: &[u32],
) -> (kind: Option<ScopeViolationKind>)
    ensures
        ({
            let prior_definitions = prior_bindings@;
            let prior_seen = prior_identities@;
            match kind {
                Some(ScopeViolationKind::UndefinedUse { position }) => {
                    &&& !uses_are_defined(event.used@, prior_definitions)
                    &&& (position as int) < event.used@.len()
                    &&& !contains_ordinal_spec(prior_definitions, event.used@[position as int])
                    &&& forall|earlier: int| 0 <= earlier < position ==> contains_ordinal_spec(
                        prior_definitions,
                        #[trigger] event.used@[earlier],
                    )
                },
                Some(ScopeViolationKind::DuplicateDefinition) => {
                    &&& uses_are_defined(event.used@, prior_definitions)
                    &&& !definition_is_fresh(event.defined, prior_definitions)
                },
                Some(ScopeViolationKind::DuplicateIdentity) => {
                    &&& uses_are_defined(event.used@, prior_definitions)
                    &&& definition_is_fresh(event.defined, prior_definitions)
                    &&& contains_ordinal_spec(prior_seen, event.identity)
                },
                None => {
                    &&& uses_are_defined(event.used@, prior_definitions)
                    &&& definition_is_fresh(event.defined, prior_definitions)
                    &&& !contains_ordinal_spec(prior_seen, event.identity)
                },
            }
        }),
{
    // MIRROR-BEGIN scope_violation_kind
    if let Some(position) = first_undefined_use(event, prior_bindings) {
        return Some(ScopeViolationKind::UndefinedUse { position });
    }
    if definition_repeats(event, prior_bindings) {
        return Some(ScopeViolationKind::DuplicateDefinition);
    }
    if contains_ordinal(prior_identities, event.identity) {
        return Some(ScopeViolationKind::DuplicateIdentity);
    }
    None
    // MIRROR-END scope_violation_kind
}

/// Reports whether `event` defines a binding the prefix already defines.
pub fn definition_repeats(event: &ScopeEvent, prior_bindings: &[u32]) -> (repeats: bool)
    ensures
        repeats <==> !definition_is_fresh(event.defined, prior_bindings@),
{
    // MIRROR-BEGIN scope_definition_repeats
    matches!(event.defined, Some(key) if contains_ordinal(prior_bindings, key))
    // MIRROR-END scope_definition_repeats
}

/// The executable scan, from the start of `events`.
pub fn first_scope_violation(events: &[ScopeEvent]) -> (result: Option<ScopeViolation>)
    requires
        events@.len() < usize::MAX,
    ensures
        result == scan(events@),
        result.is_none() <==> wf(events@),
        forall|violation: ScopeViolation| result == Some(violation) ==> is_least_violation(
            events@,
            0,
            violation,
        ),
{
    // MIRROR-BEGIN scope_first_violation
    let mut prior_bindings: Vec<u32> = Vec::new();
    let mut prior_identities: Vec<u32> = Vec::new();
    let mut index = 0;
    while index < events.len()
        // ghost
        invariant // ghost
            index <= events@.len(), // ghost
            events@.len() < usize::MAX, // ghost
            prior_bindings@ == definitions_of(events@, index as int), // ghost
            prior_identities@ == identities_of(events@, index as int), // ghost
            forall|candidate: int| 0 <= candidate < index ==> admissible(events@, candidate), // ghost
            scan_from(events@, index as int) == scan_from(events@, 0), // ghost
        decreases events.len() - index, // ghost
    {
        let event = event_at(events, index)?;
        if let Some(kind) = violation_kind(event, &prior_bindings, &prior_identities) {
            proof { // ghost
                match kind { // ghost
                    ScopeViolationKind::UndefinedUse { position } => { // ghost
                        lemma_first_undefined_use_agrees( // ghost
                            events@[index as int].used@, // ghost
                            definitions_of(events@, index as int), // ghost
                            position, // ghost
                        ); // ghost
                        lemma_kind_undefined(events@, index as int, position); // ghost
                    }, // ghost
                    ScopeViolationKind::DuplicateDefinition => { // ghost
                        lemma_kind_duplicate_definition(events@, index as int); // ghost
                    }, // ghost
                    ScopeViolationKind::DuplicateIdentity => { // ghost
                        lemma_kind_duplicate_identity(events@, index as int); // ghost
                    }, // ghost
                } // ghost
                lemma_scan_some_not_wf(events@); // ghost
                assert(scan_from(events@, index as int) == Some(ScopeViolation { index, kind })); // ghost
                assert(Some(ScopeViolation { index, kind }) == scan(events@)); // ghost
            } // ghost
            return Some(ScopeViolation { index, kind });
        }
        if let Some(key) = event.defined {
            prior_bindings.push(key);
        }
        prior_identities.push(event.identity);
        index += 1;
    }
    None
    // MIRROR-END scope_first_violation
}

} // verus!
