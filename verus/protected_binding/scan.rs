//! Scan helpers for the protected-input binding proof.
//!
//! The duplicate scan and the membership probe share one traversal so the
//! proof of fault priority rests on a single witness search.

use vstd::prelude::*;

verus! {

use super::{contains_key_spec, distinct_keys};

/// Return the key at one position, which the duplicate scan compares.
pub fn key_at(keys: &[u64], index: usize) -> (key: Option<u64>)
    requires
        (index as int) < keys@.len(),
    ensures
        key == Some(keys@[index as int]),
{
    // MIRROR-BEGIN protected_key_at
    keys.get(index).copied()
    // MIRROR-END protected_key_at
}

/// Find the first position in `keys` holding `key`.
pub fn position_of(key: u64, keys: &[u64]) -> (found: Option<usize>)
    ensures
        match found {
            Some(index) => {
                &&& (index as int) < keys@.len()
                &&& keys@[index as int] == key
            },
            None => !contains_key_spec(keys@, key),
        },
{
    // MIRROR-BEGIN protected_position_of
    let mut index = 0;
    while index < keys.len()
        // ghost
        invariant // ghost
            index <= keys@.len(), // ghost
            forall|candidate: int| 0 <= candidate < index ==> keys@[candidate] != key, // ghost
        decreases keys.len() - index, // ghost
    {
        assert(index < keys@.len()); // ghost
        if key_at(keys, index) == Some(key) {
            return Some(index);
        }
        index += 1;
    }
    None
    // MIRROR-END protected_position_of
}

/// Find the first supplied position holding `key`.
pub fn find_key(key: u64, supplied: &[u64]) -> (found: Option<usize>)
    ensures
        match found {
            Some(index) => {
                &&& (index as int) < supplied@.len()
                &&& supplied@[index as int] == key
            },
            None => !contains_key_spec(supplied@, key),
        },
{
    // MIRROR-BEGIN protected_find_key
    position_of(key, supplied)
    // MIRROR-END protected_find_key
}

/// Return whether `keys` contains `key`.
pub fn contains_key(key: u64, keys: &[u64]) -> (found: bool)
    ensures
        found == contains_key_spec(keys@, key),
{
    // MIRROR-BEGIN protected_contains_key
    position_of(key, keys).is_some()
    // MIRROR-END protected_contains_key
}

/// Find the first pair of declarations sharing a key.
pub fn find_duplicate(declared: &[u64]) -> (duplicate: Option<(usize, usize)>)
    ensures
        match duplicate {
            Some(pair) => {
                &&& ((pair.0 as int) < (pair.1 as int))
                &&& ((pair.1 as int) < declared@.len())
                &&& declared@[pair.0 as int] == declared@[pair.1 as int]
            },
            None => distinct_keys(declared@),
        },
{
    // MIRROR-BEGIN protected_find_duplicate
    let mut first = 0;
    while first < declared.len()
        // ghost
        invariant // ghost
            first <= declared@.len(), // ghost
            forall|left: int, right: int| // ghost
                0 <= left < right < first ==> declared@[left] != declared@[right], // ghost
            forall|left: int, right: int| // ghost
                0 <= left < first && first <= right < declared@.len() ==> declared@[left] != declared@[right], // ghost
        decreases declared.len() - first, // ghost
    {
        let mut second = first + 1;
        while second < declared.len()
            // ghost
            invariant // ghost
                (first as int) < (second as int), // ghost
                (first as int) < (declared@.len() as int), // ghost
                second <= declared@.len(), // ghost
                forall|left: int, right: int| // ghost
                    0 <= left < right < first ==> declared@[left] != declared@[right], // ghost
                forall|left: int, right: int| // ghost
                    0 <= left < first && first <= right < declared@.len() ==> declared@[left] != declared@[right], // ghost
                forall|right: int| first < right < second ==> declared@[first as int] != declared@[right], // ghost
            decreases declared.len() - second, // ghost
        {
            let left = key_at(declared, first);
            let right = key_at(declared, second);
            if left == right {
                return Some((first, second));
            }
            proof { // ghost
                assert((second as int) < (declared@.len() as int)); // ghost
                assert(declared@[first as int] != declared@[second as int]); // ghost
            } // ghost
            second += 1;
        }
        proof { // ghost
            assert(second == declared.len()); // ghost
            assert((second as int) == (declared@.len() as int)); // ghost
            assert forall|left: int, right: int| // ghost
                0 <= left < first + 1 && first + 1 <= right < declared@.len() // ghost
                implies declared@[left] != declared@[right] by { // ghost
                if left < first { // ghost
                    assert(declared@[left] != declared@[right]); // ghost
                } else { // ghost
                    assert(left == first); // ghost
                    assert(declared@[first as int] != declared@[right]); // ghost
                } // ghost
            } // ghost
            assert forall|left: int, right: int| // ghost
                0 <= left < right < first + 1 implies declared@[left] != declared@[right] by { // ghost
                if right == first { // ghost
                    assert(declared@[left] != declared@[first as int]); // ghost
                } else { // ghost
                    assert(declared@[left] != declared@[right]); // ghost
                } // ghost
            } // ghost
        } // ghost
        first += 1;
    }
    proof { // ghost
        assert(first == declared.len()); // ghost
        assert((first as int) == (declared@.len() as int)); // ghost
        assert forall|left: int, right: int| // ghost
            0 <= left < right < declared@.len() implies declared@[left] != declared@[right] by { // ghost
        } // ghost
    } // ghost
    None
    // MIRROR-END protected_find_duplicate
}

} // verus!
