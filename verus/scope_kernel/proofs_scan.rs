//! Prefix, soundness, and exact-first-violation proofs for the scope kernel.
//!
//! This module proves `L-prefix`, `L-sound`, `L-complete`, and `L-first`. The
//! least violation records an in-range index, a clean earlier prefix, and the
//! exact local rule (including the first undefined-use position).

use vstd::prelude::*;

verus! {

use super::model::{
    ScopeEvent, ScopeViolation, ScopeViolationKind, admissible, contains_ordinal_spec,
    definition_is_fresh, definitions_of, duplicate_definition_at, duplicate_identity_at,
    first_undefined, identities_of, is_least_violation, local_kind_is_exact, prefix_is_clean,
    reports_index, scan_from, undefined_use_at, uses_are_defined, wf,
};
use super::proofs_core::{
    lemma_first_undefined_from_none, lemma_first_undefined_from_some,
    lemma_index_roundtrip, lemma_int_usize_roundtrip,
};

// ── prefix arithmetic ─────────────────────────────────────────────

/// Indexing a sequence after a push keeps the earlier element.
pub proof fn lemma_push_element(events: Seq<ScopeEvent>, appended: ScopeEvent, index: int)
    requires
        0 <= index < events.len(),
    ensures
        events.push(appended)[index] == events[index],
{
    assert(events.push(appended) =~= events + seq![appended]);
}

/// Definitions before `end` survive appending an event.
pub proof fn lemma_definitions_of_prefix(events: Seq<ScopeEvent>, appended: ScopeEvent, end: int)
    requires
        0 <= end <= events.len(),
    ensures
        definitions_of(events.push(appended), end) == definitions_of(events, end),
    decreases end,
{
    if end <= 0 {
    } else {
        lemma_definitions_of_prefix(events, appended, end - 1);
        lemma_push_element(events, appended, end - 1);
    }
}

/// Identities before `end` survive appending an event.
pub proof fn lemma_identities_of_prefix(events: Seq<ScopeEvent>, appended: ScopeEvent, end: int)
    requires
        0 <= end <= events.len(),
    ensures
        identities_of(events.push(appended), end) == identities_of(events, end),
    decreases end,
{
    if end <= 0 {
    } else {
        lemma_identities_of_prefix(events, appended, end - 1);
        lemma_push_element(events, appended, end - 1);
    }
}

/// Admissibility of an earlier event is unchanged by appending one.
pub proof fn lemma_admissible_prefix(events: Seq<ScopeEvent>, appended: ScopeEvent, index: int)
    requires
        0 <= index < events.len(),
    ensures
        admissible(events.push(appended), index) <==> admissible(events, index),
{
    lemma_push_element(events, appended, index);
    lemma_definitions_of_prefix(events, appended, index);
    lemma_identities_of_prefix(events, appended, index);
}

/// `L-prefix`: appending one event extends a well-formed prefix exactly when
/// the event is admissible against that prefix.
pub proof fn lemma_prefix_extension(events: Seq<ScopeEvent>, appended: ScopeEvent)
    ensures
        wf(events.push(appended)) <==> (wf(events) && admissible(
            events.push(appended),
            events.len() as int,
        )),
{
    if wf(events.push(appended)) {
        assert forall|candidate: int| 0 <= candidate < events.len() implies admissible(
            events,
            candidate,
        ) by {
            lemma_admissible_prefix(events, appended, candidate);
        }
    }
    if wf(events) && admissible(events.push(appended), events.len() as int) {
        assert forall|candidate: int| 0 <= candidate < events.push(appended).len() implies admissible(
            events.push(appended),
            candidate,
        ) by {
            if candidate < events.len() {
                lemma_admissible_prefix(events, appended, candidate);
            }
        }
    }
}

// ── soundness and completeness ────────────────────────────────────

/// `L-sound`: a clean scan result implies every event from `index` is
/// admissible.
pub proof fn lemma_scan_sound(events: Seq<ScopeEvent>, index: int)
    requires
        0 <= index <= events.len(),
        scan_from(events, index).is_none(),
    ensures
        forall|candidate: int| index <= candidate < events.len() ==> admissible(events, candidate),
    decreases events.len() - index,
{
    if index >= events.len() {
    } else {
        assert(uses_are_defined(events[index].used@, definitions_of(events, index)));
        assert(definition_is_fresh(events[index].defined, definitions_of(events, index)));
        assert(admissible(events, index));
        lemma_scan_sound(events, index + 1);
    }
}

/// `L-complete`: if every event from `index` is admissible, the scan reports
/// nothing.
pub proof fn lemma_scan_complete(events: Seq<ScopeEvent>, index: int)
    requires
        0 <= index <= events.len(),
        forall|candidate: int| index <= candidate < events.len() ==> admissible(events, candidate),
    ensures
        scan_from(events, index).is_none(),
    decreases events.len() - index,
{
    if index >= events.len() {
    } else {
        assert(admissible(events, index));
        assert(uses_are_defined(events[index].used@, definitions_of(events, index)));
        assert(definition_is_fresh(events[index].defined, definitions_of(events, index)));
        lemma_scan_complete(events, index + 1);
    }
}

/// A scan result of `Some` means the sequence is not well formed.
pub proof fn lemma_scan_some_not_wf(events: Seq<ScopeEvent>)
    requires
        scan_from(events, 0).is_some(),
    ensures
        !wf(events),
{
    if wf(events) {
        lemma_scan_complete(events, 0);
        assert(scan_from(events, 0).is_none());
    }
}

/// `L-sound` and `L-complete` combined: the scan is clean exactly for
/// well-formed sequences.
pub proof fn lemma_scan_iff_wf(events: Seq<ScopeEvent>)
    ensures
        scan_from(events, 0).is_none() <==> wf(events),
{
    if scan_from(events, 0).is_none() {
        lemma_scan_sound(events, 0);
    } else if wf(events) {
        lemma_scan_complete(events, 0);
        assert(false);
    }
}

// ── exact first violation ─────────────────────────────────────────

/// The exact local rule at an inadmissible event determines its violation.
pub proof fn lemma_violation_at_index(events: Seq<ScopeEvent>, index: int)
    requires
        0 <= index <= events.len(),
        events.len() < usize::MAX,
        index < events.len() ==> !admissible(events, index),
    ensures
        forall|violation: ScopeViolation| scan_from(events, index) == Some(violation)
            ==> is_least_violation(events, index, violation),
{
    if index >= events.len() {
        assert(scan_from(events, index).is_none());
    } else {
        if !uses_are_defined(events[index].used@, definitions_of(events, index)) {
            let used = events[index].used@;
            let prior = definitions_of(events, index);
            if first_undefined(used, prior).is_none() {
                lemma_first_undefined_from_none(used, prior, 0);
                assert(uses_are_defined(used, prior));
            }
            let position_int = first_undefined(used, prior).unwrap();
            lemma_first_undefined_from_some(used, prior, 0, position_int);
            lemma_violation_undefined_exact(events, index);
        } else if !definition_is_fresh(events[index].defined, definitions_of(events, index)) {
            lemma_violation_duplicate_definition_exact(events, index);
        } else {
            lemma_violation_duplicate_identity_exact(events, index);
        }
    }
}

/// Helper: the undefined-use violation at `index` has the exact first position.
pub proof fn lemma_violation_undefined_exact(events: Seq<ScopeEvent>, index: int)
    requires
        0 <= index < events.len(),
        events.len() < usize::MAX,
        !uses_are_defined(events[index].used@, definitions_of(events, index)),
    ensures
        is_least_violation(events, index, undefined_use_at(events, index)),
{
    lemma_index_roundtrip(index, events.len());
    let used = events[index].used@;
    let prior = definitions_of(events, index);
    if first_undefined(used, prior).is_none() {
        lemma_first_undefined_from_none(used, prior, 0);
        assert(uses_are_defined(used, prior));
    }
    let position_int = first_undefined(used, prior).unwrap();
    lemma_first_undefined_from_some(used, prior, 0, position_int);
    assert(0 <= position_int < used.len());
    assert(events[index].used@.len() == events[index].used.len() as int);
    assert(events[index].used.len() as int <= usize::MAX);
    assert(position_int < usize::MAX);
    lemma_int_usize_roundtrip(position_int);
    let violated = undefined_use_at(events, index);
    assert(((violated.index as int) == index));
    assert(local_kind_is_exact(events, index, violated.kind));
    assert(reports_index(events, index, violated));
    assert(prefix_is_clean(events, index, violated)) by {
        assert forall|candidate: int| index <= candidate < (violated.index as int) implies admissible(
            events,
            candidate,
        ) by {
            assert(false);
        }
    };
    assert(is_least_violation(events, index, violated));
}

/// Helper: the duplicate-definition violation at `index` is exact.
pub proof fn lemma_violation_duplicate_definition_exact(events: Seq<ScopeEvent>, index: int)
    requires
        0 <= index < events.len(),
        events.len() < usize::MAX,
        uses_are_defined(events[index].used@, definitions_of(events, index)),
        !definition_is_fresh(events[index].defined, definitions_of(events, index)),
    ensures
        is_least_violation(events, index, duplicate_definition_at(index)),
{
    lemma_index_roundtrip(index, events.len());
    let violation = duplicate_definition_at(index);
    assert(((violation.index as int) == index));
    assert(local_kind_is_exact(events, index, violation.kind));
    assert(reports_index(events, index, violation));
    assert(prefix_is_clean(events, index, violation)) by {
        assert forall|candidate: int| index <= candidate < (violation.index as int) implies admissible(
            events,
            candidate,
        ) by {
            assert(false);
        }
    };
    assert(is_least_violation(events, index, violation));
}

/// Helper: the duplicate-identity violation at `index` is exact.
pub proof fn lemma_violation_duplicate_identity_exact(events: Seq<ScopeEvent>, index: int)
    requires
        0 <= index < events.len(),
        events.len() < usize::MAX,
        uses_are_defined(events[index].used@, definitions_of(events, index)),
        definition_is_fresh(events[index].defined, definitions_of(events, index)),
        !admissible(events, index),
    ensures
        is_least_violation(events, index, duplicate_identity_at(index)),
{
    lemma_index_roundtrip(index, events.len());
    assert(contains_ordinal_spec(identities_of(events, index), events[index].identity));
    let violation = duplicate_identity_at(index);
    assert(((violation.index as int) == index));
    assert(local_kind_is_exact(events, index, violation.kind));
    assert(reports_index(events, index, violation));
    assert(prefix_is_clean(events, index, violation)) by {
        assert forall|candidate: int| index <= candidate < (violation.index as int) implies admissible(
            events,
            candidate,
        ) by {
            assert(false);
        }
    };
    assert(is_least_violation(events, index, violation));
}

/// `L-first`: every violation reported from `index` is the least one, with an
/// exact local kind and first undefined-use position.
pub proof fn lemma_scan_first(events: Seq<ScopeEvent>, index: int)
    requires
        0 <= index <= events.len(),
        events.len() < usize::MAX,
    ensures
        forall|violation: ScopeViolation| scan_from(events, index) == Some(violation)
            ==> is_least_violation(events, index, violation),
    decreases events.len() - index,
{
    if index >= events.len() {
    } else if !admissible(events, index) {
        lemma_violation_at_index(events, index);
    } else {
        lemma_scan_first(events, index + 1);
        assert(scan_from(events, index) == scan_from(events, index + 1));
        assert forall|violation: ScopeViolation| scan_from(events, index) == Some(violation) implies is_least_violation(
            events,
            index,
            violation,
        ) by {
            assert(is_least_violation(events, index + 1, violation));
            assert(reports_index(events, index, violation));
            assert(prefix_is_clean(events, index, violation)) by {
                assert forall|candidate: int| index <= candidate < (violation.index as int) implies admissible(
                    events,
                    candidate,
                ) by {
                    if candidate > index {
                        assert(index + 1 <= candidate < (violation.index as int));
                    }
                }
            };
            assert(local_kind_is_exact(
                events,
                violation.index as int,
                violation.kind,
            ));
        }
    }
}

} // verus!
