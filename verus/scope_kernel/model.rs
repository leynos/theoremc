//! Abstract model for the flat binding-scope kernel.
//!
//! A plan is a finite sequence of events. Each event optionally defines one
//! binding ordinal, uses an ordered sequence of binding ordinals, and introduces
//! one identity ordinal. The scan reports the least event index whose
//! admissibility fails, applying a fixed local precedence: undefined use (at its
//! first ordered position), then duplicate definition, then duplicate identity.
//!
//! The model also states the independent binding/identity renaming relation
//! used by `L-renaming`: each domain may be renamed injectively on its finite
//! support without changing the scan result.

use vstd::prelude::*;

verus! {

/// One flat scope event: an optional binding definition, ordered uses, and an
/// obligation identity.
pub struct ScopeEvent {
    /// The binding ordinal defined by this event, if any.
    pub defined: Option<u32>,
    /// Binding ordinals used by this event in author order.
    pub used: Vec<u32>,
    /// The identity ordinal introduced by this event.
    pub identity: u32,
}

/// The local rule that rejects an event, with the first offending use position
/// when the rule is an undefined use.
pub enum ScopeViolationKind {
    /// A use at `position` has no definition in the strict prefix.
    UndefinedUse {
        /// Zero-based position of the first use without a definition in the
        /// strict prefix.
        position: usize,
    },
    /// The event redefines a binding already defined in the strict prefix.
    DuplicateDefinition,
    /// The event reuses an identity already introduced in the strict prefix.
    DuplicateIdentity,
}

/// The least rejected event index together with its exact local rule.
pub struct ScopeViolation {
    /// Zero-based index of the rejected event.
    pub index: usize,
    /// The local rule that rejects that event.
    pub kind: ScopeViolationKind,
}

/// Reports whether ordinal `key` occurs anywhere in `keys`.
pub open spec fn contains_ordinal_spec(keys: Seq<u32>, key: u32) -> bool {
    exists|index: int| 0 <= index < keys.len() && #[trigger] keys[index] == key
}

/// Reports whether every ordinal in `used` occurs in `prior`, which holds the
/// definitions in the strict prefix.
pub open spec fn uses_are_defined(used: Seq<u32>, prior: Seq<u32>) -> bool {
    forall|position: int|
        0 <= position < used.len() ==> contains_ordinal_spec(prior, #[trigger] used[position])
}

/// Returns the definitions contributed by events before `end`, in event order;
/// valid for `0 <= end <= events.len()`.
pub open spec fn definitions_of(events: Seq<ScopeEvent>, end: int) -> Seq<u32>
    decreases end,
{
    if end <= 0 {
        Seq::<u32>::empty()
    } else {
        let prior = definitions_of(events, end - 1);
        match events[end - 1].defined {
            Some(key) => prior.push(key),
            None => prior,
        }
    }
}

/// Returns the identities introduced by events before `end`, in event order;
/// valid for `0 <= end <= events.len()`.
pub open spec fn identities_of(events: Seq<ScopeEvent>, end: int) -> Seq<u32>
    decreases end,
{
    if end <= 0 {
        Seq::<u32>::empty()
    } else {
        identities_of(events, end - 1).push(events[end - 1].identity)
    }
}

/// Reports whether `defined`, when present, is absent from `prior`, which holds
/// the definitions in the strict prefix.
pub open spec fn definition_is_fresh(defined: Option<u32>, prior: Seq<u32>) -> bool {
    match defined {
        Some(key) => !contains_ordinal_spec(prior, key),
        None => true,
    }
}

/// Reports whether the event at `index` satisfies all three strict-prefix
/// rules; valid for `0 <= index < events.len()`.
pub open spec fn admissible(events: Seq<ScopeEvent>, index: int) -> bool {
    &&& uses_are_defined(events[index].used@, definitions_of(events, index))
    &&& definition_is_fresh(events[index].defined, definitions_of(events, index))
    &&& !contains_ordinal_spec(identities_of(events, index), events[index].identity)
}

/// Reports whether every event in `events` is admissible.
pub open spec fn wf(events: Seq<ScopeEvent>) -> bool {
    forall|index: int| 0 <= index < events.len() ==> admissible(events, index)
}

/// Finds the least undefined use position at or after `start`, if any; valid
/// for `0 <= start <= used.len()`.
pub open spec fn first_undefined_from(used: Seq<u32>, prior: Seq<u32>, start: int) -> Option<int>
    decreases used.len() - start,
{
    if start >= used.len() {
        None
    } else if !contains_ordinal_spec(prior, used[start]) {
        Some(start)
    } else {
        first_undefined_from(used, prior, start + 1)
    }
}

/// Finds the first undefined use position in `used`, if any.
pub open spec fn first_undefined(used: Seq<u32>, prior: Seq<u32>) -> Option<int> {
    first_undefined_from(used, prior, 0)
}

/// Builds the undefined-use violation for the event at `index`; valid for
/// `0 <= index < events.len()`, and the caller establishes that a first
/// undefined use exists.
pub open spec fn undefined_use_at(events: Seq<ScopeEvent>, index: int) -> ScopeViolation {
    ScopeViolation {
        index: index as usize,
        kind: ScopeViolationKind::UndefinedUse {
            position: first_undefined(events[index].used@, definitions_of(events, index)).unwrap()
                as usize,
        },
    }
}

/// Builds the duplicate-definition violation for the event at `index`; valid
/// for `0 <= index < events.len()`.
pub open spec fn duplicate_definition_at(index: int) -> ScopeViolation {
    ScopeViolation {
        index: index as usize,
        kind: ScopeViolationKind::DuplicateDefinition,
    }
}

/// Builds the duplicate-identity violation for the event at `index`; valid for
/// `0 <= index < events.len()`.
pub open spec fn duplicate_identity_at(index: int) -> ScopeViolation {
    ScopeViolation {
        index: index as usize,
        kind: ScopeViolationKind::DuplicateIdentity,
    }
}

/// Scans from `index` for the least inadmissible event, applying use,
/// definition, then identity precedence locally; valid for
/// `0 <= index <= events.len()`.
pub open spec fn scan_from(events: Seq<ScopeEvent>, index: int) -> Option<ScopeViolation>
    decreases events.len() - index,
{
    if index >= events.len() {
        None
    } else if !uses_are_defined(events[index].used@, definitions_of(events, index)) {
        Some(undefined_use_at(events, index))
    } else if !definition_is_fresh(events[index].defined, definitions_of(events, index)) {
        Some(duplicate_definition_at(index))
    } else if !admissible(events, index) {
        Some(duplicate_identity_at(index))
    } else {
        scan_from(events, index + 1)
    }
}

/// Scans the whole sequence from index zero.
pub open spec fn scan(events: Seq<ScopeEvent>) -> Option<ScopeViolation> {
    scan_from(events, 0)
}

/// States that `violation` points at an in-range event at or after `start`;
/// valid for `0 <= start <= events.len()`.
pub open spec fn reports_index(
    events: Seq<ScopeEvent>,
    start: int,
    violation: ScopeViolation,
) -> bool {
    &&& start <= (violation.index as int)
    &&& (violation.index as int) < events.len()
}

/// States that every event from `start` up to the violation is admissible;
/// valid for `0 <= start <= events.len()`.
pub open spec fn prefix_is_clean(
    events: Seq<ScopeEvent>,
    start: int,
    violation: ScopeViolation,
) -> bool {
    forall|candidate: int|
        start <= candidate < (violation.index as int) ==> admissible(events, candidate)
}

/// The reported kind is exactly the local rule at the violation index; valid
/// for `0 <= index < events.len()`.
pub open spec fn local_kind_is_exact(
    events: Seq<ScopeEvent>,
    index: int,
    kind: ScopeViolationKind,
) -> bool {
    match kind {
        ScopeViolationKind::UndefinedUse { position } => {
            &&& !uses_are_defined(events[index].used@, definitions_of(events, index))
            &&& (position as int) < events[index].used@.len()
            &&& first_undefined(events[index].used@, definitions_of(events, index)) == Some(
                position as int,
            )
        },
        ScopeViolationKind::DuplicateDefinition => {
            &&& uses_are_defined(events[index].used@, definitions_of(events, index))
            &&& !definition_is_fresh(events[index].defined, definitions_of(events, index))
        },
        ScopeViolationKind::DuplicateIdentity => {
            &&& uses_are_defined(events[index].used@, definitions_of(events, index))
            &&& definition_is_fresh(events[index].defined, definitions_of(events, index))
            &&& contains_ordinal_spec(identities_of(events, index), events[index].identity)
        },
    }
}

/// States that `violation` is the exact first violation at or after `start`;
/// valid for `0 <= start <= events.len()`.
pub open spec fn is_least_violation(
    events: Seq<ScopeEvent>,
    start: int,
    violation: ScopeViolation,
) -> bool {
    &&& reports_index(events, start, violation)
    &&& prefix_is_clean(events, start, violation)
    &&& local_kind_is_exact(events, violation.index as int, violation.kind)
}

// ── renaming relation ─────────────────────────────────────────────

/// The image of `keys` under `mapping`, captured as a sequence.
pub open spec fn mapped_seq(keys: Seq<u32>, mapping: spec_fn(u32) -> u32) -> Seq<u32> {
    Seq::new(keys.len(), |index: int| mapping(keys[index]))
}

/// `mapping` preserves and reflects equality on every value in `support`.
pub open spec fn injective_on(support: Seq<u32>, mapping: spec_fn(u32) -> u32) -> bool {
    forall|left: int, right: int|
        0 <= left < support.len() && 0 <= right < support.len()
            ==> (mapping(support[left]) == mapping(support[right]) <==> support[left]
                == support[right])
}

/// Every binding key mentioned by `event`, used keys first then its definition.
pub open spec fn event_binding_keys(event: ScopeEvent) -> Seq<u32> {
    match event.defined {
        Some(key) => event.used@.push(key),
        None => event.used@,
    }
}

/// All binding keys mentioned from `index` onward; valid for
/// `0 <= index <= events.len()`.
pub open spec fn binding_keys_from(events: Seq<ScopeEvent>, index: int) -> Seq<u32>
    decreases events.len() - index,
{
    if index >= events.len() {
        Seq::empty()
    } else {
        event_binding_keys(events[index]) + binding_keys_from(events, index + 1)
    }
}

/// Every binding key appearing in any event.
pub open spec fn binding_keys(events: Seq<ScopeEvent>) -> Seq<u32> {
    binding_keys_from(events, 0)
}

/// `renamed` is `original` with `binding` applied to binding keys and `identity`
/// applied to identity keys.
pub open spec fn event_is_renamed(
    original: ScopeEvent,
    renamed: ScopeEvent,
    binding: spec_fn(u32) -> u32,
    identity: spec_fn(u32) -> u32,
) -> bool {
    &&& (match original.defined {
        Some(key) => renamed.defined == Some(binding(key)),
        None => renamed.defined.is_none(),
    })
    &&& renamed.used@ == mapped_seq(original.used@, binding)
    &&& renamed.identity == identity(original.identity)
}

/// Both renamings are injective on their finite supports.
pub open spec fn renaming_is_injective(
    original: Seq<ScopeEvent>,
    binding: spec_fn(u32) -> u32,
    identity: spec_fn(u32) -> u32,
) -> bool {
    &&& injective_on(binding_keys(original), binding)
    &&& injective_on(identities_of(original, original.len() as int), identity)
}

} // verus!
