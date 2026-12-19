//! An independent oracle for the flat scope kernel, exhaustively enumerated.
//!
//! This file deliberately shares nothing with the kernel: no helper, no
//! traversal order, no notion of "first undefined use". It states the
//! specification directly:
//!
//! - a sequence is well formed exactly when every event's uses appear among the
//!   definitions of its strict prefix, no binding is defined twice, and no
//!   identity is introduced twice;
//! - the first violation is the least index that breaks one of those rules,
//!   with an undefined use, then a duplicate definition, then a duplicate
//!   identity as the local order.
//!
//! The enumeration is exact and small: events draw their definition from
//! `{none, 0, 1}`, their ordered uses from the seven sequences of length 0 to 2
//! over `{0, 1}`, and their identity from `{0, 1, 2}`, giving 63 distinct
//! events; every sequence of length 0 to 3 over those events is checked, which
//! is 254,080 sequences.
//!
//! The bound is small on purpose. The unbounded statement is the Verus proof in
//! `verus/scope_kernel.rs`; this test is the independent check that the
//! production kernel implements that statement, including the diagnostic
//! details the proof abstracts over.

use super::{ScopeEvent, ScopeViolationKind, first_scope_violation};

/// One enumerated event, independent of the production representation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Event {
    /// The defined binding, when there is one.
    defined: Option<u32>,
    /// The ordered uses.
    used: [Option<u32>; 2],
    /// How many entries of `used` are present.
    used_len: usize,
    /// The identity ordinal.
    identity: u32,
}

impl Event {
    /// Returns the event's uses as a slice-like iterator.
    fn uses(&self) -> impl Iterator<Item = u32> + '_ {
        self.used
            .iter()
            .take(self.used_len)
            .filter_map(|entry| *entry)
    }

    /// Converts into the production event shape.
    fn to_scope_event(self) -> ScopeEvent {
        ScopeEvent::new(self.defined, self.uses().collect(), self.identity)
    }
}

/// The expected violation, stated without the kernel's types.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Expected {
    /// The sequence satisfies every scope rule.
    Clean,
    /// The event at this index uses a binding its prefix does not define, at
    /// this use position.
    UndefinedUse {
        /// The violating event index.
        index: usize,
        /// The first undefined use position.
        position: usize,
    },
    /// The event at this index defines a binding an earlier event defined.
    DuplicateDefinition {
        /// The violating event index.
        index: usize,
    },
    /// The event at this index introduces an identity an earlier event used.
    DuplicateIdentity {
        /// The violating event index.
        index: usize,
    },
}

/// Returns the definitions of `events[0..end)`, in order.
fn definitions(events: &[Event], end: usize) -> Vec<u32> {
    events
        .iter()
        .take(end)
        .filter_map(|event| event.defined)
        .collect()
}

/// Returns the identities of `events[0..end)`, in order.
fn identities(events: &[Event], end: usize) -> Vec<u32> {
    events
        .iter()
        .take(end)
        .map(|event| event.identity)
        .collect()
}

/// Returns the first use position whose binding is absent from `prior`.
fn first_undefined(uses: &[u32], prior: &[u32]) -> Option<usize> {
    uses.iter().position(|used| !prior.contains(used))
}

/// States the expected result of scanning `events`, independently of the kernel.
fn expected(events: &[Event]) -> Expected {
    for (index, event) in events.iter().enumerate() {
        let prior_definitions = definitions(events, index);
        let uses: Vec<u32> = event.uses().collect();
        if let Some(position) = first_undefined(&uses, &prior_definitions) {
            return Expected::UndefinedUse { index, position };
        }
        if event
            .defined
            .is_some_and(|defined| prior_definitions.contains(&defined))
        {
            return Expected::DuplicateDefinition { index };
        }
        if identities(events, index).contains(&event.identity) {
            return Expected::DuplicateIdentity { index };
        }
    }
    Expected::Clean
}

/// Converts the kernel's result into the oracle's vocabulary.
fn observed(events: &[ScopeEvent]) -> Expected {
    first_scope_violation(events).map_or(Expected::Clean, |violation| match violation.kind() {
        ScopeViolationKind::UndefinedUse { position } => Expected::UndefinedUse {
            index: violation.index(),
            position,
        },
        ScopeViolationKind::DuplicateDefinition => Expected::DuplicateDefinition {
            index: violation.index(),
        },
        ScopeViolationKind::DuplicateIdentity => Expected::DuplicateIdentity {
            index: violation.index(),
        },
    })
}

/// Returns every enumerated event: 3 definitions x 7 use sequences x 3
/// identities.
fn all_events() -> Vec<Event> {
    let use_sequences: Vec<(usize, [Option<u32>; 2])> = vec![
        (0, [None, None]),
        (1, [Some(0), None]),
        (1, [Some(1), None]),
        (2, [Some(0), Some(0)]),
        (2, [Some(0), Some(1)]),
        (2, [Some(1), Some(0)]),
        (2, [Some(1), Some(1)]),
    ];

    let mut events = Vec::new();
    for defined in [None, Some(0), Some(1)] {
        for (used_len, used) in &use_sequences {
            for identity in 0..3 {
                events.push(Event {
                    defined,
                    used: *used,
                    used_len: *used_len,
                    identity,
                });
            }
        }
    }
    events
}

/// Converts a sequence of enumerated events into production events.
fn scope(events: &[Event]) -> Vec<ScopeEvent> {
    events.iter().map(|event| event.to_scope_event()).collect()
}

/// The event enumeration has exactly 63 distinct scope events.
#[test]
fn the_enumeration_has_the_expected_size() {
    let events = all_events();
    assert_eq!(
        events.len(),
        63,
        "3 definitions x 7 use sequences x 3 identities must enumerate 63 events",
    );
    let mut distinct = events.clone();
    distinct.sort_by_key(|event| (event.defined, event.used, event.used_len, event.identity));
    distinct.dedup();
    assert_eq!(
        distinct.len(),
        63,
        "every enumerated event must be distinct",
    );
}

/// Asserts one sequence agrees with the oracle, returning the count added.
fn check_one(events: &[Event]) -> usize {
    assert_eq!(
        observed(&scope(events)),
        expected(events),
        "sequence {events:?} disagrees with the oracle",
    );
    1
}

/// Asserts every sequence of exactly `prefix` plus one further event agrees.
fn check_with_one_more(prefix: &[Event], events: &[Event]) -> usize {
    events
        .iter()
        .map(|next| {
            let mut sequence = prefix.to_vec();
            sequence.push(*next);
            check_one(&sequence)
        })
        .sum()
}

/// Asserts every sequence of length 0 to 3 over `events` agrees with the oracle.
///
/// The enumeration is exact and small, so the whole space is checked rather
/// than sampled: 1 + 63 + 63^2 + 63^3 sequences.
fn check_every_sequence(events: &[Event]) -> usize {
    let empty: Vec<Event> = Vec::new();
    let mut checked = check_one(&empty);

    let mut length_one: Vec<Vec<Event>> = Vec::new();
    for first in events {
        let sequence = vec![*first];
        checked += check_one(&sequence);
        length_one.push(sequence);
    }

    let mut length_two: Vec<Vec<Event>> = Vec::new();
    for prefix in &length_one {
        checked += check_with_one_more(prefix, events);
        for next in events {
            let mut sequence = prefix.clone();
            sequence.push(*next);
            length_two.push(sequence);
        }
    }

    for prefix in &length_two {
        checked += check_with_one_more(prefix, events);
    }

    checked
}

/// Every sequence of length zero to three agrees with the independent oracle.
#[test]
fn every_sequence_of_length_zero_to_three_agrees_with_the_oracle() {
    let checked = check_every_sequence(&all_events());

    assert_eq!(
        checked, 254_080,
        "the enumeration must cover 1 + 63 + 63^2 + 63^3 sequences",
    );
}

/// The enumeration reaches every clean and violating outcome class.
#[test]
fn the_enumeration_reaches_every_outcome() {
    let events = all_events();
    let mut outcomes = std::collections::BTreeSet::new();

    for first in &events {
        for second in &events {
            let sequence = [*first, *second];
            outcomes.insert(match expected(&sequence) {
                Expected::Clean => "clean",
                Expected::UndefinedUse { .. } => "undefined use",
                Expected::DuplicateDefinition { .. } => "duplicate definition",
                Expected::DuplicateIdentity { .. } => "duplicate identity",
            });
        }
    }

    assert_eq!(
        outcomes.len(),
        4,
        "the enumeration must exercise every outcome, saw {outcomes:?}",
    );
}

/// A duplicate definition first appearing at the third event is found.
#[test]
fn a_violation_at_the_third_event_is_reachable() {
    let sequence = [
        Event {
            defined: Some(0),
            used: [None, None],
            used_len: 0,
            identity: 0,
        },
        Event {
            defined: None,
            used: [Some(0), None],
            used_len: 1,
            identity: 1,
        },
        Event {
            defined: Some(0),
            used: [None, None],
            used_len: 0,
            identity: 2,
        },
    ];

    assert_eq!(
        observed(&scope(&sequence)),
        Expected::DuplicateDefinition { index: 2 },
        "a violation only at the third event must be found there",
    );
}
