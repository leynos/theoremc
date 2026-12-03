//! Enumeration tests for the protected-input binding kernel.
//!
//! Every declaration sequence and every distinct supplied sequence over a
//! three-symbol alphabet up to length three is compared with an oracle
//! transcribed from the Verus specification. The run also tallies each outcome
//! class, so a generator or alphabet that stopped reaching a fault class fails
//! rather than passing vacuously.

use crate::ProtectedInputRef;

use super::{KernelFault, bind_keys, find_key};

/// The outcome the oracle predicts for one pair of sequences.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Expected {
    /// Every declaration bound, with this channel index map.
    Bound(Vec<usize>),
    /// Declarations at these positions share a key.
    Duplicate { first: usize, second: usize },
    /// The declaration at this position has no value.
    Missing { index: usize },
    /// The channel value at this position is unclaimed.
    Extra { position: usize },
}

/// Find the first declaration pair sharing a key.
fn first_duplicate(declared: &[u64]) -> Option<(usize, usize)> {
    for (first, key) in declared.iter().enumerate() {
        if let Some(found) = declared
            .iter()
            .skip(first + 1)
            .position(|candidate| candidate == key)
        {
            return Some((first, first + 1 + found));
        }
    }
    None
}

/// Bind each declaration to its first supplied position.
fn bind_positions(declared: &[u64], supplied: &[u64]) -> Result<Vec<usize>, usize> {
    let mut bound = Vec::new();
    for (index, key) in declared.iter().enumerate() {
        match supplied.iter().position(|candidate| candidate == key) {
            Some(position) => bound.push(position),
            None => return Err(index),
        }
    }
    Ok(bound)
}

/// Find the first supplied value no declaration claims.
fn first_extra(declared: &[u64], supplied: &[u64]) -> Option<usize> {
    supplied.iter().position(|key| !declared.contains(key))
}

/// The oracle, transcribed from the Verus `spec fn`s and fault order.
fn oracle(declared: &[u64], supplied: &[u64]) -> Expected {
    if let Some((first, second)) = first_duplicate(declared) {
        return Expected::Duplicate { first, second };
    }
    match bind_positions(declared, supplied) {
        Ok(bound) => first_extra(declared, supplied).map_or(Expected::Bound(bound), |position| {
            Expected::Extra { position }
        }),
        Err(index) => Expected::Missing { index },
    }
}

/// Classify the kernel's result the way the oracle states it.
fn classify(result: Result<Vec<usize>, KernelFault>) -> Expected {
    match result {
        Ok(bound) => Expected::Bound(bound),
        Err(KernelFault::DuplicateDeclared { first, second }) => {
            Expected::Duplicate { first, second }
        }
        Err(KernelFault::Missing { index }) => Expected::Missing { index },
        Err(KernelFault::Extra { index }) => Expected::Extra { position: index },
    }
}

/// Every sequence over `alphabet` of length at most `max_len`.
fn sequences(alphabet: &[u64], max_len: usize) -> Vec<Vec<u64>> {
    let mut all = vec![Vec::new()];
    let mut frontier = vec![Vec::new()];
    for _ in 0..max_len {
        let mut next = Vec::new();
        for prefix in &frontier {
            for symbol in alphabet {
                let mut extended = prefix.clone();
                extended.push(*symbol);
                next.push(extended);
            }
        }
        all.extend(next.iter().cloned());
        frontier = next;
    }
    all
}

/// Whether a sequence has no repeated value.
fn is_distinct(sequence: &[u64]) -> bool {
    sequence
        .iter()
        .enumerate()
        .all(|(index, key)| !sequence.iter().skip(index + 1).any(|later| later == key))
}

/// How many cases reached each outcome class.
#[derive(Debug, Default)]
struct Tally {
    /// Valid bindings.
    bound: usize,
    /// Duplicate declarations.
    duplicate: usize,
    /// Missing values.
    missing: usize,
    /// Extra values.
    extra: usize,
}

#[test]
fn binding_matches_the_oracle_over_every_small_case() {
    let alphabet = [1, 2, 3];
    let declared_cases = sequences(&alphabet, 3);
    let supplied_cases: Vec<Vec<u64>> = sequences(&alphabet, 3)
        .into_iter()
        .filter(|sequence| is_distinct(sequence))
        .collect();
    let mut tally = Tally::default();

    for declared in &declared_cases {
        for supplied in &supplied_cases {
            let expected = oracle(declared, supplied);
            let declared_refs: Vec<ProtectedInputRef> = declared
                .iter()
                .copied()
                .map(ProtectedInputRef::new)
                .collect();
            let supplied_refs: Vec<ProtectedInputRef> = supplied
                .iter()
                .copied()
                .map(ProtectedInputRef::new)
                .collect();
            let actual = classify(bind_keys(&declared_refs, &supplied_refs));
            assert_eq!(
                actual, expected,
                "declared {declared:?}, supplied {supplied:?} did not bind correctly"
            );
            match expected {
                Expected::Bound(_) => tally.bound += 1,
                Expected::Duplicate { .. } => tally.duplicate += 1,
                Expected::Missing { .. } => tally.missing += 1,
                Expected::Extra { .. } => tally.extra += 1,
            }
        }
    }

    assert!(tally.bound > 0, "the run must produce valid bindings");
    assert!(tally.duplicate > 0, "the run must produce duplicates");
    assert!(tally.missing > 0, "the run must produce missing values");
    assert!(tally.extra > 0, "the run must produce extra values");
}

#[test]
fn the_first_supplied_position_binds_a_declaration() {
    let supplied = [ProtectedInputRef::new(9), ProtectedInputRef::new(7)];
    assert_eq!(
        find_key(ProtectedInputRef::new(7), &supplied),
        Some(1),
        "binding must use the first matching supplied position"
    );
}

#[test]
fn duplicate_declarations_are_reported_before_missing_values() {
    let declared = [
        ProtectedInputRef::new(1),
        ProtectedInputRef::new(1),
        ProtectedInputRef::new(2),
    ];
    assert_eq!(
        bind_keys(&declared, &[]),
        Err(KernelFault::DuplicateDeclared {
            first: 0,
            second: 1
        }),
        "the duplicate scan must run before the binding scan"
    );
}

#[test]
fn missing_values_are_reported_before_extra_values() {
    let declared = [ProtectedInputRef::new(1)];
    let supplied = [ProtectedInputRef::new(2)];
    assert_eq!(
        bind_keys(&declared, &supplied),
        Err(KernelFault::Missing { index: 0 }),
        "the missing scan must run before the extra scan"
    );
}
