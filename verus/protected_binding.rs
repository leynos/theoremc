//! Mirror of crates/theoremc-runner/src/binding_kernel.rs, proved with Verus.
//!
//! The abstract model (design §§11.3 and 16): a command declares a finite
//! sequence D of protected-input references and the request supplies a finite
//! sequence S of channel keys, which are distinct because the channel is a map.
//! The kernel checks duplicate declarations, missing values, and extra values in
//! that order and returns either the declaration-to-channel index map or one
//! genuine witness.

use vstd::prelude::*;

verus! {

mod scan;

use scan::{contains_key, find_duplicate, find_key, key_at};

/// A binding failure stated as declaration or channel positions.
pub enum KernelFault {
    /// Declarations at `first` and `second` share a reference.
    DuplicateDeclared { first: usize, second: usize },
    /// The declaration at `index` has no supplied value.
    Missing { index: usize },
    /// The supplied value at `index` is unclaimed.
    Extra { index: usize },
}

/// Every pair of keys at distinct positions differs.
pub open spec fn distinct_keys(keys: Seq<u64>) -> bool {
    forall|first: int, second: int|
        0 <= first < second < keys.len() ==> keys[first] != keys[second]
}

/// `key` occurs in `keys`.
pub open spec fn contains_key_spec(keys: Seq<u64>, key: u64) -> bool {
    exists|index: int| 0 <= index < keys.len() && keys[index] == key
}

/// The returned map is a sound, injective binding of every declaration.
pub open spec fn injective_binding(
    declared: Seq<u64>,
    supplied: Seq<u64>,
    bound: Seq<usize>,
) -> bool {
    &&& bound.len() == declared.len()
    &&& forall|index: int| 0 <= index < bound.len() ==>
        (bound[index] < supplied.len() && supplied[bound[index] as int] == declared[index])
    &&& forall|first: int, second: int|
        0 <= first < second < bound.len() ==> bound[first] != bound[second]
}

/// The returned map is a bijection between declarations and supplied keys.
pub open spec fn bound_ok(declared: Seq<u64>, supplied: Seq<u64>, bound: Seq<usize>) -> bool {
    &&& injective_binding(declared, supplied, bound)
    &&& forall|slot: int| 0 <= slot < supplied.len() ==> {
        &&& contains_key_spec(declared, #[trigger] supplied[slot])
        &&& exists|index: int| 0 <= index < bound.len() && #[trigger] bound[index] == slot
    }
}

/// The fault names a genuine witness in the two slices.
pub open spec fn fault_witness(
    declared: Seq<u64>,
    supplied: Seq<u64>,
    fault: KernelFault,
) -> bool {
    match fault {
        KernelFault::DuplicateDeclared { first, second } => {
            &&& (first as int) < (second as int)
            &&& (second as int) < declared.len()
            &&& declared[first as int] == declared[second as int]
        },
        KernelFault::Missing { index } => {
            &&& (index as int) < declared.len()
            &&& !contains_key_spec(supplied, declared[index as int])
        },
        KernelFault::Extra { index } => {
            &&& (index as int) < supplied.len()
            &&& !contains_key_spec(declared, supplied[index as int])
        },
    }
}

/// Bind every declaration to its first supplied position.
fn bind_each(declared: &[u64], supplied: &[u64]) -> (result: Result<Vec<usize>, usize>)
    requires
        distinct_keys(declared@),
        distinct_keys(supplied@),
    ensures
        match result {
            Ok(bound) => injective_binding(declared@, supplied@, bound@),
            Err(index) => {
                &&& (index as int) < declared@.len()
                &&& !contains_key_spec(supplied@, declared@[index as int])
            },
        },
{
    // MIRROR-BEGIN protected_bind_each
    let mut bound: Vec<usize> = Vec::with_capacity(declared.len());
    let mut index = 0;
    while index < declared.len()
        // ghost
        invariant // ghost
            index <= declared@.len(), // ghost
            bound@.len() == index, // ghost
            forall|slot: int| 0 <= slot < index ==> bound@[slot] < supplied@.len(), // ghost
            forall|slot: int| 0 <= slot < index // ghost
                ==> supplied@[bound@[slot] as int] == declared@[slot], // ghost
            forall|left: int, right: int| // ghost
                0 <= left < right < index ==> bound@[left] != bound@[right], // ghost
            distinct_keys(declared@), // ghost
            distinct_keys(supplied@), // ghost
        decreases declared.len() - index, // ghost
    {
        assert((index as int) < (declared@.len() as int)); // ghost
        let key = key_at(declared, index);
        match key {
            Some(declared_key) => match find_key(declared_key, supplied) {
                Some(supplied_index) => {
                    proof { // ghost
                        assert(supplied@[supplied_index as int] == declared@[index as int]); // ghost
                        assert(supplied_index < supplied@.len()); // ghost
                        assert forall|slot: int| 0 <= slot < index implies supplied_index != bound@[slot] by { // ghost
                            if supplied_index == bound@[slot] { // ghost
                                assert(supplied@[supplied_index as int] == supplied@[bound@[slot] as int]); // ghost
                                assert(declared@[slot] == declared@[index as int]); // ghost
                                assert(false); // ghost
                            } // ghost
                        } // ghost
                    } // ghost
                    let ghost previous: Seq<usize> = bound@; // ghost
                    proof { // ghost
                        assert forall|slot: int| 0 <= slot < index implies previous[slot] < supplied@.len() by { // ghost
                            assert(previous[slot] == bound@[slot]); // ghost
                        } // ghost
                        assert forall|slot: int| 0 <= slot < index implies // ghost
                            supplied@[previous[slot] as int] == declared@[slot] by { // ghost
                            assert(previous[slot] == bound@[slot]); // ghost
                        } // ghost
                        assert forall|left: int, right: int| // ghost
                            0 <= left < right < index implies previous[left] != previous[right] by { // ghost
                            assert(previous[left] == bound@[left]); // ghost
                            assert(previous[right] == bound@[right]); // ghost
                        } // ghost
                    } // ghost
                    bound.push(supplied_index);
                    proof { // ghost
                        assert(bound@ == previous.push(supplied_index)); // ghost
                        assert(bound@.len() == index + 1); // ghost
                        assert(bound@[index as int] == supplied_index); // ghost
                        assert(supplied@[supplied_index as int] == declared@[index as int]); // ghost
                        assert(supplied_index < supplied@.len()); // ghost
                        assert forall|slot: int| 0 <= slot < index + 1 implies // ghost
                            bound@[slot] < supplied@.len() by { // ghost
                            if slot < index { // ghost
                                assert(bound@[slot] == previous[slot]); // ghost
                                assert(previous[slot] < supplied@.len()); // ghost
                            } else { // ghost
                                assert(slot == index); // ghost
                            } // ghost
                        } // ghost
                        assert forall|slot: int| 0 <= slot < index + 1 implies // ghost
                            supplied@[bound@[slot] as int] == declared@[slot] by { // ghost
                            if slot < index { // ghost
                                assert(bound@[slot] == previous[slot]); // ghost
                                assert(supplied@[previous[slot] as int] == declared@[slot]); // ghost
                            } else { // ghost
                                assert(slot == index); // ghost
                            } // ghost
                        } // ghost
                        assert forall|left: int, right: int| // ghost
                            0 <= left < right < index + 1 implies bound@[left] != bound@[right] by { // ghost
                            if right < index { // ghost
                            } else { // ghost
                                assert(right == index); // ghost
                            } // ghost
                        } // ghost
                    } // ghost
                }
                None => return Err(index),
            },
            None => return Err(index),
        }
        index += 1;
        proof { // ghost
            assert forall|slot: int| 0 <= slot < index implies // ghost
                bound@[slot] < supplied@.len() by { // ghost
                if slot < index - 1 { // ghost
                } else { // ghost
                    assert(slot == index - 1); // ghost
                } // ghost
            } // ghost
            assert forall|slot: int| 0 <= slot < index implies // ghost
                supplied@[bound@[slot] as int] == declared@[slot] by { // ghost
                if slot < index - 1 { // ghost
                } else { // ghost
                    assert(slot == index - 1); // ghost
                } // ghost
            } // ghost
            assert forall|left: int, right: int| // ghost
                0 <= left < right < index implies bound@[left] != bound@[right] by { // ghost
            } // ghost
        } // ghost
    }
    Ok(bound)
    // MIRROR-END protected_bind_each
}

/// Find the first supplied value no declaration claims.
fn find_extra(declared: &[u64], supplied: &[u64]) -> (extra: Option<usize>)
    ensures
        match extra {
            Some(index) => {
                &&& (index as int) < supplied@.len()
                &&& !contains_key_spec(declared@, supplied@[index as int])
            },
            None => forall|slot: int| 0 <= slot < supplied@.len() ==> contains_key_spec(
                declared@,
                supplied@[slot],
            ),
        },
{
    // MIRROR-BEGIN protected_find_extra
    let mut position = 0;
    while position < supplied.len()
        // ghost
        invariant // ghost
            position <= supplied@.len(), // ghost
            forall|slot: int| 0 <= slot < position ==> contains_key_spec(declared@, supplied@[slot]), // ghost
        decreases supplied.len() - position, // ghost
    {
        assert(position < supplied@.len()); // ghost
        let key = key_at(supplied, position);
        match key {
            Some(supplied_key) => {
                if !contains_key(supplied_key, declared) {
                    return Some(position);
                }
            }
            None => return Some(position),
        }
        position += 1;
    }
    None
    // MIRROR-END protected_find_extra
}

/// Bind every declaration to exactly one supplied value.
///
/// Returns the declaration-to-channel index map. Faults are checked in order:
/// duplicate declarations, then missing values, then extra values.
fn bind_keys(declared: &[u64], supplied: &[u64]) -> (result: Result<Vec<usize>, KernelFault>)
    requires
        distinct_keys(supplied@),
    ensures
        match result {
            Ok(bound) => bound_ok(declared@, supplied@, bound@),
            Err(fault) => fault_witness(declared@, supplied@, fault),
        },
        (distinct_keys(declared@) && forall|key: u64|
            contains_key_spec(declared@, key) == contains_key_spec(supplied@, key)) ==> result.is_ok(),
{
    // MIRROR-BEGIN protected_bind_keys
    if let Some((first, second)) = find_duplicate(declared) {
        return Err(KernelFault::DuplicateDeclared { first, second });
    }
    match bind_each(declared, supplied) {
        Ok(bound) => {
            assert(injective_binding(declared@, supplied@, bound@)); // ghost
            if let Some(index) = find_extra(declared, supplied) {
                return Err(KernelFault::Extra { index });
            }
            proof { // ghost
                assert forall|slot: int| 0 <= slot < supplied@.len() implies ({ // ghost
                    &&& contains_key_spec(declared@, #[trigger] supplied@[slot]) // ghost
                    &&& exists|index: int| 0 <= index < bound@.len() && bound@[index] == slot // ghost
                }) by { // ghost
                    let key = supplied@[slot]; // ghost
                    assert(contains_key_spec(declared@, key)); // ghost
                    let declared_index = choose|index: int| // ghost
                        0 <= index < declared@.len() && declared@[index] == key; // ghost
                    assert(0 <= declared_index < declared@.len()); // ghost
                    assert(declared@[declared_index] == key); // ghost
                    assert(0 <= declared_index < bound@.len()); // ghost
                    assert(bound@[declared_index] < supplied@.len()); // ghost
                    assert(supplied@[bound@[declared_index] as int] == declared@[declared_index]); // ghost
                    assert(supplied@[bound@[declared_index] as int] == supplied@[slot]); // ghost
                    let bound_position = bound@[declared_index]; // ghost
                    if bound_position != slot { // ghost
                        if (bound_position as int) < slot { // ghost
                            assert(supplied@[bound_position as int] != supplied@[slot]); // ghost
                        } else { // ghost
                            assert(supplied@[slot] != supplied@[bound_position as int]); // ghost
                        } // ghost
                        assert(false); // ghost
                    } // ghost
                    assert(bound@[declared_index] == slot); // ghost
                } // ghost
                assert(bound_ok(declared@, supplied@, bound@)); // ghost
            } // ghost
            Ok(bound)
        }
        Err(index) => Err(KernelFault::Missing { index }),
    }
    // MIRROR-END protected_bind_keys
}

/// Each binding fault predicate has a concrete inhabitant.
proof fn lemma_fault_witnesses_are_inhabited()
    ensures
        fault_witness(
            seq![1u64, 1u64],
            seq![1u64],
            KernelFault::DuplicateDeclared { first: 0, second: 1 },
        ),
        fault_witness(
            seq![1u64],
            Seq::<u64>::empty(),
            KernelFault::Missing { index: 0 },
        ),
        fault_witness(
            Seq::<u64>::empty(),
            seq![1u64],
            KernelFault::Extra { index: 0 },
        ),
{
}

/// The completeness antecedent holds for two distinct equal key sets.
proof fn lemma_completeness_antecedent_is_inhabited()
    ensures
        distinct_keys(seq![1u64, 2u64]),
        distinct_keys(seq![2u64, 1u64]),
        forall|key: u64|
            contains_key_spec(seq![1u64, 2u64], key)
                == contains_key_spec(seq![2u64, 1u64], key),
{
    lemma_two_key_sets_agree();
}

/// Two distinct sequences with the same two keys contain the same key set.
proof fn lemma_two_key_sets_agree()
    ensures
        forall|key: u64|
            contains_key_spec(seq![1u64, 2u64], key)
                == contains_key_spec(seq![2u64, 1u64], key),
{
    assert forall|key: u64|
        contains_key_spec(seq![1u64, 2u64], key)
            == contains_key_spec(seq![2u64, 1u64], key) by {
        if key == 1 || key == 2 {
        } else {
        }
    }
}

/// The completeness antecedent is inhabited, and its result is a bijection.
fn witness_binding_accepts_distinct_equal_sets() {
    let declared = [1u64, 2u64];
    let supplied = [2u64, 1u64];
    proof { lemma_two_key_sets_agree(); }
    match bind_keys(&declared, &supplied) {
        Ok(bound) => {
            assert(bound_ok(declared@, supplied@, bound@));
            assert(bound@.len() == 2);
        }
        Err(_) => assert(false),
    }
}

} // verus!
