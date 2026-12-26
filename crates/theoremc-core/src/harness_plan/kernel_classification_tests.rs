//! Non-vacuity classification for generated differential kernel cases.
//!
//! The deterministic differential run records which outcome and input classes
//! it reached. Asserting explicit minimum counts prevents a passing agreement
//! property from being vacuous because it never generated a use, a forward
//! reference, or a competing violation.

use std::cell::RefCell;

use proptest::prelude::*;
use proptest::test_runner::{RngAlgorithm, RngSeed, TestRunner};

use super::kernel_differential_tests::{
    CASES, GeneratedEvent, Oracle, SEED, generated_sequence, observed, oracle, to_events,
};

/// Minimum accepted cases with at least one binding use.
const MIN_ACCEPTED_WITH_USE: usize = 100;
/// Minimum accepted cases with at least three events.
const MIN_ACCEPTED_WITH_THREE: usize = 100;
/// Minimum undefined-use cases.
const MIN_UNDEFINED_USE: usize = 300;
/// Minimum undefined uses that reference the defining event itself.
const MIN_SELF_REFERENCE: usize = 40;
/// Minimum undefined uses that a later event would define.
const MIN_FORWARD_REFERENCE: usize = 150;
/// Minimum duplicate-definition cases.
const MIN_DUPLICATE_DEFINITION: usize = 1;
/// Minimum duplicate-identity cases.
const MIN_DUPLICATE_IDENTITY: usize = 5;
/// Minimum cases whose first violation is at event index two.
const MIN_FIRST_VIOLATION_AT_TWO: usize = 10;
/// Minimum cases with at least two competing violations in one event.
const MIN_COMPETING_VIOLATIONS: usize = 200;

/// Counts of generated cases by non-vacuity class.
#[derive(Debug, Default)]
struct Classification {
    /// Cases generated in total.
    cases: usize,
    /// Accepted cases with at least one binding use.
    accepted_with_use: usize,
    /// Accepted cases with at least three events.
    accepted_with_three: usize,
    /// Cases whose first violation is an undefined use.
    undefined_use: usize,
    /// Undefined uses that name the defining event itself.
    self_reference: usize,
    /// Undefined uses that a later event would define.
    forward_reference: usize,
    /// Cases whose first violation is a duplicate definition.
    duplicate_definition: usize,
    /// Cases whose first violation is a duplicate identity.
    duplicate_identity: usize,
    /// Cases whose first violation is at event index two.
    first_violation_at_two: usize,
    /// Cases with at least two competing violations in one event.
    competing_violations: usize,
}

impl Classification {
    /// Records one generated case and its oracle verdict.
    fn record(&mut self, sequence: &[GeneratedEvent], verdict: Oracle) {
        self.cases += 1;
        match verdict {
            Oracle::Clean => {
                if sequence.iter().any(|event| !event.used.is_empty()) {
                    self.accepted_with_use += 1;
                }
                if sequence.len() >= 3 {
                    self.accepted_with_three += 1;
                }
            }
            Oracle::UndefinedUse { index, position } => {
                self.record_undefined(sequence, index, position);
            }
            Oracle::DuplicateDefinition { .. } => self.duplicate_definition += 1,
            Oracle::DuplicateIdentity { .. } => self.duplicate_identity += 1,
        }
        if verdict.index() == Some(2) {
            self.first_violation_at_two += 1;
        }
        if verdict
            .index()
            .is_some_and(|index| has_competing_violations(sequence, index))
        {
            self.competing_violations += 1;
        }
    }

    /// Records the undefined-use classes for one violating event.
    fn record_undefined(&mut self, sequence: &[GeneratedEvent], index: usize, position: usize) {
        self.undefined_use += 1;
        let Some(used_key) = sequence
            .get(index)
            .and_then(|event| event.used.get(position))
            .copied()
        else {
            return;
        };
        if sequence
            .get(index)
            .is_some_and(|event| event.defined == Some(used_key))
        {
            self.self_reference += 1;
        }
        if sequence
            .iter()
            .skip(index.saturating_add(1))
            .any(|event| event.defined == Some(used_key))
        {
            self.forward_reference += 1;
        }
    }

    /// Asserts every required class reached its minimum count.
    fn assert_minimums(&self) {
        assert_eq!(
            self.cases, CASES as usize,
            "the differential run must generate every configured case: {self:?}",
        );
        assert!(
            self.accepted_with_use >= MIN_ACCEPTED_WITH_USE,
            "accepted-with-use count {} is below {MIN_ACCEPTED_WITH_USE}: {self:?}",
            self.accepted_with_use,
        );
        assert!(
            self.accepted_with_three >= MIN_ACCEPTED_WITH_THREE,
            "accepted-with-three count {} is below {MIN_ACCEPTED_WITH_THREE}: {self:?}",
            self.accepted_with_three,
        );
        assert!(
            self.undefined_use >= MIN_UNDEFINED_USE,
            "undefined-use count {} is below {MIN_UNDEFINED_USE}: {self:?}",
            self.undefined_use,
        );
        assert!(
            self.self_reference >= MIN_SELF_REFERENCE,
            "self-reference count {} is below {MIN_SELF_REFERENCE}: {self:?}",
            self.self_reference,
        );
        assert!(
            self.forward_reference >= MIN_FORWARD_REFERENCE,
            "forward-reference count {} is below {MIN_FORWARD_REFERENCE}: {self:?}",
            self.forward_reference,
        );
        assert!(
            self.duplicate_definition >= MIN_DUPLICATE_DEFINITION,
            "duplicate-definition count {} is below {MIN_DUPLICATE_DEFINITION}: {self:?}",
            self.duplicate_definition,
        );
        assert!(
            self.duplicate_identity >= MIN_DUPLICATE_IDENTITY,
            "duplicate-identity count {} is below {MIN_DUPLICATE_IDENTITY}: {self:?}",
            self.duplicate_identity,
        );
        assert!(
            self.first_violation_at_two >= MIN_FIRST_VIOLATION_AT_TWO,
            "first-violation-at-two count {} is below {MIN_FIRST_VIOLATION_AT_TWO}: {self:?}",
            self.first_violation_at_two,
        );
        assert!(
            self.competing_violations >= MIN_COMPETING_VIOLATIONS,
            "competing-violations count {} is below {MIN_COMPETING_VIOLATIONS}: {self:?}",
            self.competing_violations,
        );
    }
}

/// Reports whether the first violating event at `index` breaks at least two
/// local rules against its strict prefix.
fn has_competing_violations(sequence: &[GeneratedEvent], index: usize) -> bool {
    let Some(event) = sequence.get(index) else {
        return false;
    };
    let defined: Vec<u32> = sequence
        .iter()
        .take(index)
        .filter_map(|earlier| earlier.defined)
        .collect();
    let identities: Vec<u32> = sequence
        .iter()
        .take(index)
        .map(|earlier| earlier.identity)
        .collect();
    let undefined = event.used.iter().any(|used| !defined.contains(used));
    let duplicate_definition = event
        .defined
        .is_some_and(|defined_key| defined.contains(&defined_key));
    let duplicate_identity = identities.contains(&event.identity);
    [undefined, duplicate_definition, duplicate_identity]
        .into_iter()
        .filter(|broken| *broken)
        .count()
        >= 2
}

/// Runs the fixed-seed differential sample and checks every non-vacuity class.
#[test]
fn generated_differential_cases_agree_with_the_kernel_and_reach_every_class() {
    let config = ProptestConfig {
        cases: CASES,
        rng_seed: RngSeed::Fixed(SEED),
        rng_algorithm: RngAlgorithm::ChaCha,
        fork: false,
        timeout: 0,
        failure_persistence: None,
        ..ProptestConfig::default()
    };
    let mut runner = TestRunner::new(config);
    let counts = RefCell::new(Classification::default());
    let strategy = generated_sequence();
    let result = runner.run(&strategy, |sequence| {
        let events = to_events(&sequence);
        let expected = oracle(&sequence);
        let actual = observed(&events);
        if actual != expected {
            return Err(TestCaseError::fail(format!(
                "oracle {expected:?} disagreed with the production kernel {actual:?} for {sequence:?}"
            )));
        }
        counts.borrow_mut().record(&sequence, actual);
        Ok(())
    });
    if let Err(error) = result {
        panic!("generated differential run failed for seed {SEED}: {error}");
    }
    let recorded = counts.into_inner();
    recorded.assert_minimums();
}
