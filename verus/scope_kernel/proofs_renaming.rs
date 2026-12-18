//! `L-renaming` admissibility lemmas for independent injective renamings.
//!
//! Binding and identity domains may be renamed independently, each injectively
//! on its finite support. These lemmas prove uses-defined, definition freshness,
//! identity freshness, admissibility, and well-formedness are preserved and
//! reflected at every index. The scan-preservation proof lives in
//! `proofs_scan_renaming.rs`.

use vstd::prelude::*;

verus! {

use super::model::{
    ScopeEvent, ScopeViolation, admissible, binding_keys, contains_ordinal_spec,
    definition_is_fresh, definitions_of, event_is_renamed, first_undefined, first_undefined_from,
    identities_of, injective_on, mapped_seq, renaming_is_injective, scan_from, undefined_use_at,
    uses_are_defined, wf,
};
use super::proofs_rename::{lemma_definitions_of_renamed, lemma_identities_of_renamed};
use super::proofs_support::{
    lemma_defined_key_in_binding_keys, lemma_definitions_entries_in_binding_keys,
    lemma_identities_entries_in_support, lemma_identity_in_support, lemma_mapped_index,
    lemma_mapped_member_forward, lemma_mapped_member_iff, lemma_support_equality_preserved_reflected,
    lemma_used_key_in_binding_keys,
};

/// Extract the renaming condition for one event.
pub proof fn lemma_event_renamed_at(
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
    ensures
        event_is_renamed(original[index], renamed[index], binding, identity),
{
}

/// Every used key of one event belongs to the binding support.
pub proof fn lemma_event_used_keys_in_support(original: Seq<ScopeEvent>, index: int)
    requires
        0 <= index < original.len(),
    ensures
        forall|position: int|
            0 <= position < original[index].used@.len() ==> contains_ordinal_spec(
                binding_keys(original),
                #[trigger] original[index].used@[position],
            ),
{
    assert forall|position: int|
        0 <= position < original[index].used@.len() implies contains_ordinal_spec(
            binding_keys(original),
            #[trigger] original[index].used@[position],
        ) by {
            let key = original[index].used@[position];
            lemma_used_key_in_binding_keys(original, index, position, key);
        }
}

/// Mapped membership is equivalent on an ordered sequence and its support.
pub proof fn lemma_uses_defined_mapped(
    used: Seq<u32>,
    prior: Seq<u32>,
    support: Seq<u32>,
    mapping: spec_fn(u32) -> u32,
)
    requires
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
        uses_are_defined(mapped_seq(used, mapping), mapped_seq(prior, mapping))
            <==> uses_are_defined(used, prior),
{
    if uses_are_defined(mapped_seq(used, mapping), mapped_seq(prior, mapping)) {
        assert forall|position: int| 0 <= position < used.len() implies contains_ordinal_spec(
            prior,
            #[trigger] used[position],
        ) by {
            let key = used[position];
            assert(contains_ordinal_spec(support, key));
            let mapped_key = mapped_seq(used, mapping)[position];
            lemma_mapped_index(used, mapping, position);
            assert(mapped_key == mapping(key));
            assert(contains_ordinal_spec(mapped_seq(prior, mapping), mapped_key));
            lemma_mapped_member_iff(prior, support, mapping, key);
        }
    }
    if uses_are_defined(used, prior) {
        assert forall|position: int|
            0 <= position < mapped_seq(used, mapping).len() implies contains_ordinal_spec(
                mapped_seq(prior, mapping),
                #[trigger] mapped_seq(used, mapping)[position],
            ) by {
                let key = used[position];
                assert(contains_ordinal_spec(support, key));
                assert(contains_ordinal_spec(prior, key));
                lemma_mapped_member_forward(prior, mapping, key);
                assert(mapped_seq(used, mapping)[position] == mapping(key));
            }
    }
}

/// Uses are defined in one sequence iff they are defined after renaming.
pub proof fn lemma_renamed_uses_defined_iff(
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
        injective_on(binding_keys(original), binding),
    ensures
        uses_are_defined(renamed[index].used@, definitions_of(renamed, index)) <==>
            uses_are_defined(original[index].used@, definitions_of(original, index)),
{
    lemma_event_renamed_at(original, renamed, binding, identity, index);
    lemma_definitions_of_renamed(original, renamed, binding, identity, index);
    assert(renamed[index].used@ == mapped_seq(original[index].used@, binding));
    lemma_event_used_keys_in_support(original, index);
    lemma_definitions_entries_in_binding_keys(original, index);
    lemma_uses_defined_mapped(
        original[index].used@,
        definitions_of(original, index),
        binding_keys(original),
        binding,
    );
}

/// Definition freshness is preserved and reflected by the renaming.
pub proof fn lemma_renamed_definition_fresh_iff(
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
        injective_on(binding_keys(original), binding),
    ensures
        definition_is_fresh(renamed[index].defined, definitions_of(renamed, index)) <==>
            definition_is_fresh(original[index].defined, definitions_of(original, index)),
{
    lemma_event_renamed_at(original, renamed, binding, identity, index);
    lemma_definitions_of_renamed(original, renamed, binding, identity, index);
    match original[index].defined {
        Some(key) => {
            assert(renamed[index].defined == Some(binding(key)));
            assert(contains_ordinal_spec(binding_keys(original), key)) by {
                lemma_defined_key_in_binding_keys(original, index, key);
            }
            assert(definitions_of(renamed, index) == mapped_seq(
                definitions_of(original, index),
                binding,
            ));
            lemma_definitions_entries_in_binding_keys(original, index);
            // Rewrite both freshness sides to mapped membership.
            assert(!contains_ordinal_spec(definitions_of(renamed, index), binding(key))
                <==> !contains_ordinal_spec(definitions_of(original, index), key)) by {
                lemma_mapped_member_iff(
                    definitions_of(original, index),
                    binding_keys(original),
                    binding,
                    key,
                );
                assert(definitions_of(renamed, index) == mapped_seq(
                    definitions_of(original, index),
                    binding,
                ));
            };
            assert(definition_is_fresh(original[index].defined, definitions_of(original, index))
                == !contains_ordinal_spec(definitions_of(original, index), key));
        },
        None => {
            assert(renamed[index].defined.is_none());
        },
    }
}

/// Identity freshness is preserved and reflected by the renaming.
pub proof fn lemma_renamed_identity_fresh_iff(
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
        injective_on(identities_of(original, original.len() as int), identity),
    ensures
        contains_ordinal_spec(identities_of(renamed, index), renamed[index].identity) <==>
            contains_ordinal_spec(identities_of(original, index), original[index].identity),
{
    lemma_event_renamed_at(original, renamed, binding, identity, index);
    lemma_identities_of_renamed(original, renamed, binding, identity, index);
    assert(identities_of(renamed, index) == mapped_seq(identities_of(original, index), identity));
    assert(renamed[index].identity == identity(original[index].identity));
    lemma_identity_in_support(original, index);
    lemma_identities_entries_in_support(original, index);
    assert(contains_ordinal_spec(
        mapped_seq(identities_of(original, index), identity),
        identity(original[index].identity),
    ) <==> contains_ordinal_spec(
        identities_of(original, index),
        original[index].identity,
    )) by {
        lemma_mapped_member_iff(
            identities_of(original, index),
            identities_of(original, original.len() as int),
            identity,
            original[index].identity,
        );
    };
}

/// Admissibility is preserved and reflected at every index.
pub proof fn lemma_renamed_admissible_iff(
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
        admissible(renamed, index) <==> admissible(original, index),
{
    lemma_renamed_uses_defined_iff(original, renamed, binding, identity, index);
    lemma_renamed_definition_fresh_iff(original, renamed, binding, identity, index);
    lemma_renamed_identity_fresh_iff(original, renamed, binding, identity, index);
}

/// The whole sequence is well formed iff its renaming is well formed.
pub proof fn lemma_renamed_wf_iff(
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
        wf(renamed) <==> wf(original),
{
    if wf(original) {
        assert forall|index: int| 0 <= index < renamed.len() implies admissible(
            renamed,
            index,
        ) by {
            lemma_renamed_admissible_iff(original, renamed, binding, identity, index);
        }
    }
    if wf(renamed) {
        assert forall|index: int| 0 <= index < original.len() implies admissible(
            original,
            index,
        ) by {
            lemma_renamed_admissible_iff(original, renamed, binding, identity, index);
        }
    }
}

} // verus!
