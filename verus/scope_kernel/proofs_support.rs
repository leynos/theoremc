//! Finite-support helpers for `L-renaming`.
//!
//! These lemmas collect every key needed by the scan into the finite binding or
//! identity support and prove equality is preserved and reflected on it.

use vstd::prelude::*;

verus! {

use super::model::{
    ScopeEvent, binding_keys, binding_keys_from, contains_ordinal_spec, definitions_of,
    event_binding_keys, identities_of, injective_on, mapped_seq,
};

/// Membership after appending one key.
pub proof fn lemma_seq_push_member(keys: Seq<u32>, appended: u32, key: u32)
    ensures
        contains_ordinal_spec(keys.push(appended), key) <==> (contains_ordinal_spec(keys, key)
            || key == appended),
{
    if contains_ordinal_spec(keys.push(appended), key) {
        let i = choose|i: int| 0 <= i < keys.push(appended).len()
            && keys.push(appended)[i] == key;
        if i < keys.len() {
            assert(contains_ordinal_spec(keys, key));
        } else {
            assert(i == keys.len());
            assert(key == appended);
        }
    }
    if contains_ordinal_spec(keys, key) {
        let i = choose|i: int| 0 <= i < keys.len() && keys[i] == key;
        assert(keys.push(appended)[i] == key);
        assert(contains_ordinal_spec(keys.push(appended), key));
    }
    if key == appended {
        assert(keys.push(appended)[keys.len() as int] == key);
        assert(contains_ordinal_spec(keys.push(appended), key));
    }
}

/// Membership in a concatenation.
pub proof fn lemma_seq_concat_member(left: Seq<u32>, right: Seq<u32>, key: u32)
    ensures
        contains_ordinal_spec(left + right, key) <==> (contains_ordinal_spec(left, key)
            || contains_ordinal_spec(right, key)),
{
    if contains_ordinal_spec(left, key) {
        let i = choose|i: int| 0 <= i < left.len() && left[i] == key;
        assert((left + right)[i] == key);
        assert(contains_ordinal_spec(left + right, key));
    }
    if contains_ordinal_spec(right, key) {
        let i = choose|i: int| 0 <= i < right.len() && right[i] == key;
        assert((left + right)[left.len() + i] == key);
        assert(contains_ordinal_spec(left + right, key));
    }
    if contains_ordinal_spec(left + right, key) {
        let i = choose|i: int| 0 <= i < (left + right).len() && (left + right)[i] == key;
        if i < left.len() {
            assert(left[i] == key);
            assert(contains_ordinal_spec(left, key));
        } else {
            assert(right[i - left.len()] == key);
            assert(contains_ordinal_spec(right, key));
        }
    }
}

/// A mapped sequence has the original length.
pub proof fn lemma_mapped_len(keys: Seq<u32>, mapping: spec_fn(u32) -> u32)
    ensures
        mapped_seq(keys, mapping).len() == keys.len(),
{
}

/// Indexing a mapped sequence applies the mapping.
pub proof fn lemma_mapped_index(keys: Seq<u32>, mapping: spec_fn(u32) -> u32, index: int)
    requires
        0 <= index < keys.len(),
    ensures
        mapped_seq(keys, mapping)[index] == mapping(keys[index]),
{
}

/// Mapping an empty sequence leaves it empty.
pub proof fn lemma_mapped_empty(mapping: spec_fn(u32) -> u32)
    ensures
        mapped_seq(Seq::empty(), mapping) == Seq::<u32>::empty(),
{
    assert(mapped_seq(Seq::empty(), mapping) =~= Seq::<u32>::empty());
}

/// Mapping a pushed key equals pushing the mapped key.
pub proof fn lemma_mapped_push(keys: Seq<u32>, mapping: spec_fn(u32) -> u32, key: u32)
    ensures
        mapped_seq(keys.push(key), mapping) == mapped_seq(keys, mapping).push(mapping(key)),
{
    assert(mapped_seq(keys.push(key), mapping) =~= mapped_seq(keys, mapping).push(mapping(key)));
}

/// Equality is preserved and reflected on the finite support.
pub proof fn lemma_support_equality_preserved_reflected(
    support: Seq<u32>,
    mapping: spec_fn(u32) -> u32,
    left: u32,
    right: u32,
)
    requires
        injective_on(support, mapping),
        contains_ordinal_spec(support, left),
        contains_ordinal_spec(support, right),
    ensures
        mapping(left) == mapping(right) <==> left == right,
{
    let i = choose|i: int| 0 <= i < support.len() && support[i] == left;
    let j = choose|j: int| 0 <= j < support.len() && support[j] == right;
    assert(mapping(support[i]) == mapping(left));
    assert(mapping(support[j]) == mapping(right));
}

/// Forward direction of mapped membership.
pub proof fn lemma_mapped_member_forward(
    keys: Seq<u32>,
    mapping: spec_fn(u32) -> u32,
    key: u32,
)
    requires
        contains_ordinal_spec(keys, key),
    ensures
        contains_ordinal_spec(mapped_seq(keys, mapping), mapping(key)),
{
    let i = choose|i: int| 0 <= i < keys.len() && keys[i] == key;
    lemma_mapped_index(keys, mapping, i);
    assert(mapped_seq(keys, mapping)[i] == mapping(key));
}

/// Reflection direction of mapped membership on an injective support.
pub proof fn lemma_mapped_member_reflect(
    keys: Seq<u32>,
    support: Seq<u32>,
    mapping: spec_fn(u32) -> u32,
    key: u32,
)
    requires
        injective_on(support, mapping),
        contains_ordinal_spec(support, key),
        forall|i: int| 0 <= i < keys.len() ==> contains_ordinal_spec(
            support,
            #[trigger] keys[i],
        ),
        contains_ordinal_spec(mapped_seq(keys, mapping), mapping(key)),
    ensures
        contains_ordinal_spec(keys, key),
{
    let j = choose|j: int| 0 <= j < mapped_seq(keys, mapping).len()
        && mapped_seq(keys, mapping)[j] == mapping(key);
    lemma_mapped_len(keys, mapping);
    assert(0 <= j < keys.len());
    lemma_mapped_index(keys, mapping, j);
    assert(mapping(keys[j]) == mapping(key));
    assert(contains_ordinal_spec(support, keys[j]));
    lemma_support_equality_preserved_reflected(support, mapping, keys[j], key);
    assert(keys[j] == key);
    assert(contains_ordinal_spec(keys, key));
}

/// Mapped membership is an equivalence on injective support.
pub proof fn lemma_mapped_member_iff(
    keys: Seq<u32>,
    support: Seq<u32>,
    mapping: spec_fn(u32) -> u32,
    key: u32,
)
    requires
        injective_on(support, mapping),
        contains_ordinal_spec(support, key),
        forall|i: int| 0 <= i < keys.len() ==> contains_ordinal_spec(
            support,
            #[trigger] keys[i],
        ),
    ensures
        contains_ordinal_spec(mapped_seq(keys, mapping), mapping(key))
            <==> contains_ordinal_spec(keys, key),
{
    if contains_ordinal_spec(keys, key) {
        lemma_mapped_member_forward(keys, mapping, key);
    }
    if contains_ordinal_spec(mapped_seq(keys, mapping), mapping(key)) {
        lemma_mapped_member_reflect(keys, support, mapping, key);
    }
}

/// An event key is in the binding support from any earlier start index.
pub proof fn lemma_event_key_in_binding_keys_from(
    events: Seq<ScopeEvent>,
    start: int,
    index: int,
    key: u32,
)
    requires
        0 <= start <= index < events.len(),
        contains_ordinal_spec(event_binding_keys(events[index]), key),
    ensures
        contains_ordinal_spec(binding_keys_from(events, start), key),
    decreases index - start,
{
    lemma_seq_concat_member(
        event_binding_keys(events[start]),
        binding_keys_from(events, start + 1),
        key,
    );
    if start == index {
        assert(contains_ordinal_spec(event_binding_keys(events[start]), key));
    } else {
        lemma_event_key_in_binding_keys_from(events, start + 1, index, key);
    }
}

/// A used key at `position` is in the binding support.
pub proof fn lemma_used_key_in_binding_keys(
    events: Seq<ScopeEvent>,
    index: int,
    position: int,
    key: u32,
)
    requires
        0 <= index < events.len(),
        0 <= position < events[index].used@.len(),
        events[index].used@[position] == key,
    ensures
        contains_ordinal_spec(binding_keys(events), key),
{
    assert(contains_ordinal_spec(events[index].used@, key));
    match events[index].defined {
        Some(defined) => {
            lemma_seq_push_member(events[index].used@, defined, key);
            assert(contains_ordinal_spec(event_binding_keys(events[index]), key));
        },
        None => {
            assert(contains_ordinal_spec(event_binding_keys(events[index]), key));
        },
    }
    lemma_event_key_in_binding_keys_from(events, 0, index, key);
}

/// A defined key at `index` is in the binding support.
pub proof fn lemma_defined_key_in_binding_keys(
    events: Seq<ScopeEvent>,
    index: int,
    key: u32,
)
    requires
        0 <= index < events.len(),
        events[index].defined == Some(key),
    ensures
        contains_ordinal_spec(binding_keys(events), key),
{
    lemma_seq_push_member(events[index].used@, key, key);
    assert(contains_ordinal_spec(event_binding_keys(events[index]), key));
    lemma_event_key_in_binding_keys_from(events, 0, index, key);
}

/// Every key in a definitions prefix is in the binding support.
pub proof fn lemma_definitions_entries_in_binding_keys(events: Seq<ScopeEvent>, end: int)
    requires
        0 <= end <= events.len(),
    ensures
        forall|i: int| 0 <= i < definitions_of(events, end).len() ==> contains_ordinal_spec(
            binding_keys(events),
            #[trigger] definitions_of(events, end)[i],
        ),
    decreases end,
{
    if end <= 0 {
    } else {
        lemma_definitions_entries_in_binding_keys(events, end - 1);
        let prior = definitions_of(events, end - 1);
        match events[end - 1].defined {
            Some(key) => {
                lemma_defined_key_in_binding_keys(events, end - 1, key);
                assert forall|i: int| 0 <= i < definitions_of(events, end).len() implies contains_ordinal_spec(
                    binding_keys(events),
                    #[trigger] definitions_of(events, end)[i],
                ) by {
                    if i < prior.len() {
                        assert(definitions_of(events, end)[i] == prior[i]);
                    } else {
                        assert(i == prior.len());
                        assert(definitions_of(events, end)[i] == key);
                    }
                }
            },
            None => {
                assert(definitions_of(events, end) == prior);
            },
        }
    }
}

/// An event's identity is in the identity prefix that ends at `end`.
pub proof fn lemma_identity_in_identities_of(
    events: Seq<ScopeEvent>,
    end: int,
    index: int,
)
    requires
        0 <= index < end <= events.len(),
    ensures
        contains_ordinal_spec(identities_of(events, end), events[index].identity),
    decreases end,
{
    let prior = identities_of(events, end - 1);
    let last = events[end - 1].identity;
    assert(identities_of(events, end) == prior.push(last));
    lemma_seq_push_member(prior, last, events[index].identity);
    if index == end - 1 {
        assert(events[index].identity == last);
    } else {
        lemma_identity_in_identities_of(events, end - 1, index);
    }
}

/// An event's identity is in the full identity support.
pub proof fn lemma_identity_in_support(events: Seq<ScopeEvent>, index: int)
    requires
        0 <= index < events.len(),
    ensures
        contains_ordinal_spec(identities_of(events, events.len() as int), events[index].identity),
{
    lemma_identity_in_identities_of(events, events.len() as int, index);
}

/// Every identity in an identities prefix is in the full identity support.
pub proof fn lemma_identities_entries_in_support(events: Seq<ScopeEvent>, end: int)
    requires
        0 <= end <= events.len(),
    ensures
        forall|i: int| 0 <= i < identities_of(events, end).len() ==> contains_ordinal_spec(
            identities_of(events, events.len() as int),
            #[trigger] identities_of(events, end)[i],
        ),
    decreases end,
{
    if end <= 0 {
    } else {
        lemma_identities_entries_in_support(events, end - 1);
        let prior = identities_of(events, end - 1);
        let last = events[end - 1].identity;
        lemma_identity_in_support(events, end - 1);
        assert(identities_of(events, end) == prior.push(last));
        assert forall|i: int| 0 <= i < identities_of(events, end).len() implies contains_ordinal_spec(
            identities_of(events, events.len() as int),
            #[trigger] identities_of(events, end)[i],
        ) by {
            if i < prior.len() {
                assert(identities_of(events, end)[i] == prior[i]);
            } else {
                assert(i == prior.len());
                assert(identities_of(events, end)[i] == last);
            }
        }
    }
}

} // verus!
