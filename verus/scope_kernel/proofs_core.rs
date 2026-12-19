//! Core lemmas for the flat binding-scope proof.
//!
//! This module proves the first-undefined search, the executable-helper
//! bridges, index cast round-trips, and the kind lemmas that connect the
//! executable rule order to the abstract scan.

use vstd::prelude::*;

verus! {

use super::model::{
    ScopeEvent, ScopeViolation, ScopeViolationKind, admissible, contains_ordinal_spec,
    definition_is_fresh, definitions_of, duplicate_definition_at, duplicate_identity_at,
    first_undefined, first_undefined_from, identities_of, scan_from, undefined_use_at,
    uses_are_defined,
};

// ── first_undefined lemmas ─────────────────────────────────────────

/// A `Some(found)` search result establishes the first undefined position.
pub proof fn lemma_first_undefined_from_some(
    used: Seq<u32>,
    prior: Seq<u32>,
    start: int,
    found: int,
)
    requires
        first_undefined_from(used, prior, start) == Some(found),
    ensures
        start <= found < used.len(),
        !contains_ordinal_spec(prior, used[found]),
        forall|earlier: int| start <= earlier < found ==> contains_ordinal_spec(
            prior,
            #[trigger] used[earlier],
        ),
    decreases used.len() - start,
{
    if start >= used.len() {
    } else if !contains_ordinal_spec(prior, used[start]) {
        assert(found == start);
    } else {
        lemma_first_undefined_from_some(used, prior, start + 1, found);
    }
}

/// A `None` search result establishes that every use from `start` is defined.
pub proof fn lemma_first_undefined_from_none(used: Seq<u32>, prior: Seq<u32>, start: int)
    requires
        first_undefined_from(used, prior, start).is_none(),
    ensures
        forall|position: int| start <= position < used.len() ==> contains_ordinal_spec(
            prior,
            #[trigger] used[position],
        ),
    decreases used.len() - start,
{
    if start >= used.len() {
    } else {
        assert(contains_ordinal_spec(prior, used[start]));
        lemma_first_undefined_from_none(used, prior, start + 1);
    }
}

/// A first-undefined witness determines the recursive search's result.
pub proof fn lemma_first_undefined_from_prefix(
    used: Seq<u32>,
    prior: Seq<u32>,
    start: int,
    position: int,
)
    requires
        start <= position < used.len(),
        forall|earlier: int| start <= earlier < position ==> contains_ordinal_spec(
            prior,
            #[trigger] used[earlier],
        ),
        !contains_ordinal_spec(prior, used[position]),
    ensures
        first_undefined_from(used, prior, start) == Some(position),
    decreases position - start,
{
    if start >= position {
        assert(start == position);
    } else {
        assert(contains_ordinal_spec(prior, used[start]));
        lemma_first_undefined_from_prefix(used, prior, start + 1, position);
    }
}

/// Every integer below a representable bound round-trips through `usize`.
pub proof fn lemma_int_usize_roundtrip(value: int)
    requires
        0 <= value < usize::MAX,
    ensures
        (value as usize) as int == value,
{
}

/// Every validated index below a representable length round-trips through
/// `usize`.
pub proof fn lemma_index_roundtrip(index: int, len: nat)
    requires
        0 <= index < len,
        len < usize::MAX,
    ensures
        (index as usize) as int == index,
{
}

/// The `usize` value of a validated index round-trips through `int`.
pub proof fn lemma_usize_index_roundtrip(index: usize, len: nat)
    requires
        (index as int) < len,
        len < usize::MAX,
    ensures
        (index as int) as usize == index,
{
    lemma_index_roundtrip(index as int, len);
    assert(((index as int) as usize) as int == index as int);
}

// ── bridging the executable helpers to the model ──────────────────

/// When the executable search reports `Some(position)`, the model's search
/// reports the same position.
pub proof fn lemma_first_undefined_use_agrees(
    used: Seq<u32>,
    prior: Seq<u32>,
    position: usize,
)
    requires
        (position as int) < used.len(),
        !contains_ordinal_spec(prior, used[position as int]),
        forall|earlier: int| 0 <= earlier < position ==> contains_ordinal_spec(
            prior,
            #[trigger] used[earlier],
        ),
    ensures
        first_undefined(used, prior) == Some(position as int),
{
    lemma_first_undefined_from_prefix(used, prior, 0, position as int);
}

/// A defined range makes the recursive search fail from `start` on.
pub proof fn lemma_first_undefined_from_defined(used: Seq<u32>, prior: Seq<u32>, start: int)
    requires
        0 <= start <= used.len(),
        forall|position: int| start <= position < used.len() ==> contains_ordinal_spec(
            prior,
            #[trigger] used[position],
        ),
    ensures
        first_undefined_from(used, prior, start).is_none(),
    decreases used.len() - start,
{
    if start >= used.len() {
    } else {
        assert(contains_ordinal_spec(prior, used[start]));
        lemma_first_undefined_from_defined(used, prior, start + 1);
    }
}

/// When every use is defined, the model's search reports nothing.
pub proof fn lemma_first_undefined_use_none(used: Seq<u32>, prior: Seq<u32>)
    requires
        uses_are_defined(used, prior),
    ensures
        first_undefined(used, prior).is_none(),
{
    lemma_first_undefined_from_defined(used, prior, 0);
}

/// The model's scan from a later index is what the scan from `index` returns
/// whenever the earlier events are admissible.
pub proof fn lemma_scan_from_stable(events: Seq<ScopeEvent>, index: int)
    requires
        0 <= index <= events.len(),
        forall|candidate: int| 0 <= candidate < index ==> admissible(events, candidate),
    ensures
        scan_from(events, index) == scan_from(events, 0),
    decreases index,
{
    if index <= 0 {
    } else {
        lemma_scan_from_stable(events, index - 1);
        assert(admissible(events, index - 1));
        assert(scan_from(events, index - 1) == scan_from(events, index));
    }
}

// ── executable kind lemmas ────────────────────────────────────────

/// An undefined use reported by `violation_kind` is what the scan reports.
pub proof fn lemma_kind_undefined(events: Seq<ScopeEvent>, index: int, position: usize)
    requires
        0 <= index < events.len(),
        events.len() < usize::MAX,
        !uses_are_defined(events[index].used@, definitions_of(events, index)),
        (position as int) < events[index].used@.len(),
        !contains_ordinal_spec(definitions_of(events, index), events[index].used@[position as int]),
        forall|earlier: int| 0 <= earlier < position ==> contains_ordinal_spec(
            definitions_of(events, index),
            #[trigger] events[index].used@[earlier],
        ),
    ensures
        scan_from(events, index) == Some(ScopeViolation {
            index: index as usize,
            kind: ScopeViolationKind::UndefinedUse { position },
        }),
{
    lemma_index_roundtrip(index, events.len());
    assert(first_undefined(events[index].used@, definitions_of(events, index))
        == Some(position as int)) by {
        lemma_first_undefined_from_prefix(
            events[index].used@,
            definitions_of(events, index),
            0,
            position as int,
        );
    };
    assert(undefined_use_at(events, index) == ScopeViolation {
        index: index as usize,
        kind: ScopeViolationKind::UndefinedUse { position },
    });
}

/// A duplicate definition reported by `violation_kind` is what the scan reports.
pub proof fn lemma_kind_duplicate_definition(events: Seq<ScopeEvent>, index: int)
    requires
        0 <= index < events.len(),
        events.len() < usize::MAX,
        uses_are_defined(events[index].used@, definitions_of(events, index)),
        !definition_is_fresh(events[index].defined, definitions_of(events, index)),
    ensures
        scan_from(events, index) == Some(duplicate_definition_at(index)),
{
    lemma_index_roundtrip(index, events.len());
}

/// A duplicate identity reported by `violation_kind` is what the scan reports.
pub proof fn lemma_kind_duplicate_identity(events: Seq<ScopeEvent>, index: int)
    requires
        0 <= index < events.len(),
        events.len() < usize::MAX,
        uses_are_defined(events[index].used@, definitions_of(events, index)),
        definition_is_fresh(events[index].defined, definitions_of(events, index)),
        contains_ordinal_spec(identities_of(events, index), events[index].identity),
    ensures
        scan_from(events, index) == Some(duplicate_identity_at(index)),
{
    lemma_index_roundtrip(index, events.len());
}

/// A clean event lets the scan continue past it.
pub proof fn lemma_kind_clean(events: Seq<ScopeEvent>, index: int)
    requires
        0 <= index < events.len(),
        uses_are_defined(events[index].used@, definitions_of(events, index)),
        definition_is_fresh(events[index].defined, definitions_of(events, index)),
        !contains_ordinal_spec(identities_of(events, index), events[index].identity),
    ensures
        scan_from(events, index) == scan_from(events, index + 1),
{
}

} // verus!
