//! `L-renaming`: scan preservation for independent injective renamings.
//!
//! The abstract scan reads positions, kinds, and the first undefined-use
//! position, so an injective renaming of binding and identity ordinals on their
//! finite supports preserves the result literally.

use vstd::prelude::*;

verus! {

use super::model::{
    ScopeEvent, ScopeViolation, admissible, binding_keys, contains_ordinal_spec,
    definition_is_fresh, definitions_of, event_is_renamed, first_undefined, first_undefined_from,
    injective_on, mapped_seq, renaming_is_injective, scan, scan_from, undefined_use_at,
    uses_are_defined, wf,
};
use super::proofs_rename::{lemma_definitions_of_renamed, lemma_identities_of_renamed};
use super::proofs_renaming::{
    lemma_event_renamed_at, lemma_event_used_keys_in_support, lemma_renamed_admissible_iff,
    lemma_renamed_definition_fresh_iff, lemma_renamed_uses_defined_iff, lemma_renamed_wf_iff,
};
use super::proofs_support::{
    lemma_definitions_entries_in_binding_keys, lemma_mapped_index, lemma_mapped_member_iff,
};

/// The first undefined-use position is unchanged by an injective renaming.
pub proof fn lemma_first_undefined_from_renamed(
    used: Seq<u32>,
    prior: Seq<u32>,
    support: Seq<u32>,
    mapping: spec_fn(u32) -> u32,
    start: int,
)
    requires
        0 <= start <= used.len(),
        injective_on(support, mapping),
        forall|position: int|
            0 <= position < used.len() ==> contains_ordinal_spec(
                support,
                #[trigger] used[position],
            ),
        forall|position: int|
            0 <= position < prior.len() ==> contains_ordinal_spec(
                support,
                #[trigger] prior[position],
            ),
    ensures
        first_undefined_from(mapped_seq(used, mapping), mapped_seq(prior, mapping), start)
            == first_undefined_from(used, prior, start),
    decreases used.len() - start,
{
    if start >= used.len() {
    } else {
        let key = used[start];
        assert(contains_ordinal_spec(support, key));
        lemma_mapped_index(used, mapping, start);
        assert(mapped_seq(used, mapping)[start] == mapping(key));
        assert(contains_ordinal_spec(mapped_seq(prior, mapping), mapping(key))
            <==> contains_ordinal_spec(prior, key)) by {
            lemma_mapped_member_iff(prior, support, mapping, key);
        };
        if !contains_ordinal_spec(mapped_seq(prior, mapping), mapping(key)) {
            assert(!contains_ordinal_spec(prior, key));
        } else {
            assert(contains_ordinal_spec(prior, key));
            lemma_first_undefined_from_renamed(used, prior, support, mapping, start + 1);
        }
    }
}

/// A single renamed event has the same defined/used/identity violations.
pub proof fn lemma_renamed_violation_equal(
    original: Seq<ScopeEvent>,
    renamed: Seq<ScopeEvent>,
    binding: spec_fn(u32) -> u32,
    identity: spec_fn(u32) -> u32,
    index: int,
)
    requires
        0 <= index < original.len(),
        original.len() == renamed.len(),
        forall|i: int|
            0 <= i < original.len() ==> #[trigger] event_is_renamed(
                original[i],
                renamed[i],
                binding,
                identity,
            ),
        renaming_is_injective(original, binding, identity),
    ensures
        (first_undefined(renamed[index].used@, definitions_of(renamed, index))
            == first_undefined(original[index].used@, definitions_of(original, index))),
{
    lemma_event_renamed_at(original, renamed, binding, identity, index);
    lemma_definitions_of_renamed(original, renamed, binding, identity, index);
    assert(renamed[index].used@ == mapped_seq(original[index].used@, binding));
    lemma_event_used_keys_in_support(original, index);
    lemma_definitions_entries_in_binding_keys(original, index);
    lemma_first_undefined_from_renamed(
        original[index].used@,
        definitions_of(original, index),
        binding_keys(original),
        binding,
        0,
    );
}

/// The abstract scan is preserved at every starting index.
pub proof fn lemma_renamed_scan_from(
    original: Seq<ScopeEvent>,
    renamed: Seq<ScopeEvent>,
    binding: spec_fn(u32) -> u32,
    identity: spec_fn(u32) -> u32,
    index: int,
)
    requires
        0 <= index <= original.len(),
        original.len() == renamed.len(),
        forall|i: int|
            0 <= i < original.len() ==> #[trigger] event_is_renamed(
                original[i],
                renamed[i],
                binding,
                identity,
            ),
        renaming_is_injective(original, binding, identity),
    ensures
        scan_from(renamed, index) == scan_from(original, index),
    decreases original.len() - index,
{
    if index >= original.len() {
    } else {
        lemma_renamed_admissible_iff(original, renamed, binding, identity, index);
        let original_uses_defined = uses_are_defined(
            original[index].used@,
            definitions_of(original, index),
        );
        let renamed_uses_defined = uses_are_defined(
            renamed[index].used@,
            definitions_of(renamed, index),
        );
        assert(renamed_uses_defined <==> original_uses_defined) by {
            lemma_renamed_uses_defined_iff(original, renamed, binding, identity, index);
        };
        let original_fresh = definition_is_fresh(
            original[index].defined,
            definitions_of(original, index),
        );
        let renamed_fresh = definition_is_fresh(
            renamed[index].defined,
            definitions_of(renamed, index),
        );
        assert(renamed_fresh <==> original_fresh) by {
            lemma_renamed_definition_fresh_iff(original, renamed, binding, identity, index);
        };
        if !original_uses_defined {
            assert(!renamed_uses_defined);
            lemma_renamed_violation_equal(original, renamed, binding, identity, index);
            let v_original = undefined_use_at(original, index);
            let v_renamed = undefined_use_at(renamed, index);
            assert(v_original.index == v_renamed.index);
            assert(v_original.kind == v_renamed.kind);
            assert(v_original == v_renamed);
        } else if !original_fresh {
            assert(!renamed_fresh);
        } else if !admissible(original, index) {
            assert(!admissible(renamed, index));
        } else {
            assert(admissible(renamed, index));
            lemma_renamed_scan_from(original, renamed, binding, identity, index + 1);
        }
    }
}

/// `L-renaming`: independent injective renamings preserve the scan result.
pub proof fn lemma_renaming_preserves_scan(
    original: Seq<ScopeEvent>,
    renamed: Seq<ScopeEvent>,
    binding: spec_fn(u32) -> u32,
    identity: spec_fn(u32) -> u32,
)
    requires
        original.len() == renamed.len(),
        forall|i: int|
            0 <= i < original.len() ==> #[trigger] event_is_renamed(
                original[i],
                renamed[i],
                binding,
                identity,
            ),
        renaming_is_injective(original, binding, identity),
    ensures
        scan(renamed) == scan(original),
        wf(renamed) <==> wf(original),
{
    lemma_renamed_scan_from(original, renamed, binding, identity, 0);
    assert(scan(renamed) == scan(original));
    lemma_renamed_wf_iff(original, renamed, binding, identity);
}

} // verus!
