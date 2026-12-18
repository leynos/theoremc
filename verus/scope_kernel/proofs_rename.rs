//! Renaming preservation for prefix definitions and identities.
//!
//! These lemmas push the event renaming relation through `definitions_of` and
//! `identities_of`; the scan-preservation proof uses them index by index.

use vstd::prelude::*;

verus! {

use super::model::{
    ScopeEvent, definitions_of, event_is_renamed, identities_of, mapped_seq,
};
use super::proofs_support::{lemma_mapped_empty, lemma_mapped_push};

/// Definitions in `renamed` are the mapped definitions in `original`.
pub proof fn lemma_definitions_of_renamed(
    original: Seq<ScopeEvent>,
    renamed: Seq<ScopeEvent>,
    binding: spec_fn(u32) -> u32,
    identity: spec_fn(u32) -> u32,
    end: int,
)
    requires
        0 <= end <= original.len(),
        original.len() == renamed.len(),
        forall|i: int| 0 <= i < original.len() ==> event_is_renamed(
            original[i],
            renamed[i],
            binding,
            identity,
        ),
    ensures
        definitions_of(renamed, end) == mapped_seq(definitions_of(original, end), binding),
    decreases end,
{
    if end <= 0 {
        lemma_mapped_empty(binding);
    } else {
        lemma_definitions_of_renamed(original, renamed, binding, identity, end - 1);
        let prior_original = definitions_of(original, end - 1);
        let prior_renamed = definitions_of(renamed, end - 1);
        assert(event_is_renamed(
            original[end - 1],
            renamed[end - 1],
            binding,
            identity,
        ));
        match original[end - 1].defined {
            Some(key) => {
                assert(renamed[end - 1].defined == Some(binding(key)));
                assert(definitions_of(original, end) == prior_original.push(key));
                assert(definitions_of(renamed, end) == prior_renamed.push(binding(key)));
                lemma_mapped_push(prior_original, binding, key);
            },
            None => {
                assert(renamed[end - 1].defined.is_none());
                assert(definitions_of(original, end) == prior_original);
                assert(definitions_of(renamed, end) == prior_renamed);
            },
        }
    }
}

/// Identities in `renamed` are the mapped identities in `original`.
pub proof fn lemma_identities_of_renamed(
    original: Seq<ScopeEvent>,
    renamed: Seq<ScopeEvent>,
    binding: spec_fn(u32) -> u32,
    identity: spec_fn(u32) -> u32,
    end: int,
)
    requires
        0 <= end <= original.len(),
        original.len() == renamed.len(),
        forall|i: int| 0 <= i < original.len() ==> event_is_renamed(
            original[i],
            renamed[i],
            binding,
            identity,
        ),
    ensures
        identities_of(renamed, end) == mapped_seq(identities_of(original, end), identity),
    decreases end,
{
    if end <= 0 {
        lemma_mapped_empty(identity);
    } else {
        lemma_identities_of_renamed(original, renamed, binding, identity, end - 1);
        let prior_original = identities_of(original, end - 1);
        let prior_renamed = identities_of(renamed, end - 1);
        assert(event_is_renamed(
            original[end - 1],
            renamed[end - 1],
            binding,
            identity,
        ));
        assert(renamed[end - 1].identity == identity(original[end - 1].identity));
        assert(identities_of(original, end) == prior_original.push(original[end - 1].identity));
        assert(identities_of(renamed, end) == prior_renamed.push(renamed[end - 1].identity));
        lemma_mapped_push(prior_original, identity, original[end - 1].identity);
    }
}

} // verus!
