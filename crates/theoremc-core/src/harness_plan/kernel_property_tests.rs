//! Generated differential tests for the flat scope kernel and the plan adapter.
//!
//! The exhaustive oracle in `kernel_oracle_tests.rs` is exact but tiny. These
//! properties reach longer interleavings over a wider key space: sequences of up
//! to twelve events, four binding keys, and six identity keys. The oracle used
//! here is written independently of the kernel — it states well-formedness
//! directly and searches for the first violation itself — so agreement is real
//! evidence rather than two copies of one algorithm.
//!
//! Non-vacuity is tracked explicitly. A property that never generated an
//! undefined use would pass while proving nothing, so the deterministic
//! sampling test records which outcome classes it reached and requires every
//! class to appear.

use std::collections::BTreeSet;

use indexmap::IndexMap;
use proptest::prelude::*;
use proptest::strategy::ValueTree;
use proptest::test_runner::TestRunner;

use super::test_fixtures_infallible as test_fixtures;
use super::{
    ActionParameter, ArgumentValue, BindingId, EvidencePlan, HarnessPlan, Operation, OperationView,
    ParameterName, PlanError, PlanLiteral, PlanValue, ResolvedAction, RustType, ScopeEvent,
    ScopeViolationKind, VacuityPolicy, first_scope_violation,
};
use crate::canonical_action_name::CanonicalActionName;

/// The binding ordinals the generator may use.
const BINDING_KEYS: std::ops::Range<u32> = 0..4;

/// The identity ordinals the generator may use.
const IDENTITY_KEYS: std::ops::Range<u32> = 0..6;

/// One generated event, stated without the production representation.
#[derive(Debug, Clone)]
struct GeneratedEvent {
    /// The defined binding, when there is one.
    defined: Option<u32>,
    /// The ordered uses.
    used: Vec<u32>,
    /// The identity ordinal.
    identity: u32,
}

/// Generates one event with zero to three uses.
fn generated_event() -> impl Strategy<Value = GeneratedEvent> {
    (
        prop::option::of(BINDING_KEYS),
        prop::collection::vec(BINDING_KEYS, 0..=3),
        IDENTITY_KEYS,
    )
        .prop_map(|(defined, used, identity)| GeneratedEvent {
            defined,
            used,
            identity,
        })
}

/// Generates a whole sequence of up to twelve events.
fn generated_sequence() -> impl Strategy<Value = Vec<GeneratedEvent>> {
    prop::collection::vec(generated_event(), 0..=12)
}

/// The oracle's verdict for one sequence.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Oracle {
    /// The sequence is well formed.
    Clean,
    /// An event used a binding its prefix does not define.
    UndefinedUse {
        /// The violating event.
        index: usize,
        /// The first undefined use position.
        position: usize,
    },
    /// An event redefined a binding an earlier event defined.
    DuplicateDefinition {
        /// The violating event.
        index: usize,
    },
    /// An event reused an identity.
    DuplicateIdentity {
        /// The violating event.
        index: usize,
    },
}

impl Oracle {
    /// Returns a stable label for coverage accounting.
    const fn label(self) -> &'static str {
        match self {
            Self::Clean => "clean",
            Self::UndefinedUse { .. } => "undefined use",
            Self::DuplicateDefinition { .. } => "duplicate definition",
            Self::DuplicateIdentity { .. } => "duplicate identity",
        }
    }
}

/// States the expected verdict directly, searching the strict prefix each time.
fn oracle(sequence: &[GeneratedEvent]) -> Oracle {
    for (index, event) in sequence.iter().enumerate() {
        let defined: Vec<u32> = sequence
            .iter()
            .take(index)
            .filter_map(|earlier| earlier.defined)
            .collect();
        if let Some(position) = event.used.iter().position(|used| !defined.contains(used)) {
            return Oracle::UndefinedUse { index, position };
        }
        if event.defined.is_some_and(|key| defined.contains(&key)) {
            return Oracle::DuplicateDefinition { index };
        }
        let identities: Vec<u32> = sequence
            .iter()
            .take(index)
            .map(|earlier| earlier.identity)
            .collect();
        if identities.contains(&event.identity) {
            return Oracle::DuplicateIdentity { index };
        }
    }
    Oracle::Clean
}

/// Converts a generated sequence into production events.
fn to_events(sequence: &[GeneratedEvent]) -> Vec<ScopeEvent> {
    sequence
        .iter()
        .map(|event| ScopeEvent::new(event.defined, event.used.clone(), event.identity))
        .collect()
}

/// Converts the kernel's verdict into the oracle's vocabulary.
fn observed(sequence: &[ScopeEvent]) -> Oracle {
    first_scope_violation(sequence).map_or(Oracle::Clean, |violation| match violation.kind() {
        ScopeViolationKind::UndefinedUse { position } => Oracle::UndefinedUse {
            index: violation.index(),
            position,
        },
        ScopeViolationKind::DuplicateDefinition => Oracle::DuplicateDefinition {
            index: violation.index(),
        },
        ScopeViolationKind::DuplicateIdentity => Oracle::DuplicateIdentity {
            index: violation.index(),
        },
    })
}

/// Builds a value argument bound to `name`.
fn binding_argument(name: &str) -> ArgumentValue {
    ArgumentValue::value(PlanValue::Binding(
        BindingId::source(name).expect("a legal binding name"),
    ))
}

/// Builds a one-argument map binding `value` to `name`.
fn binding_map(name: &str) -> IndexMap<ParameterName, ArgumentValue> {
    IndexMap::from([(
        ParameterName::try_new("value").expect("a parameter name"),
        binding_argument(name),
    )])
}

proptest! {
    /// The kernel agrees with the independent oracle on every generated
    /// sequence, including the reported index and use position.
    #[test]
    fn the_kernel_agrees_with_the_oracle(sequence in generated_sequence()) {
        let events = to_events(&sequence);
        prop_assert_eq!(observed(&events), oracle(&sequence));
    }

    /// A sequence the kernel accepts is exactly one the oracle accepts.
    #[test]
    fn acceptance_agrees(sequence in generated_sequence()) {
        let events = to_events(&sequence);
        prop_assert_eq!(
            first_scope_violation(&events).is_none(),
            oracle(&sequence) == Oracle::Clean,
        );
    }
}

#[test]
fn the_generator_reaches_every_outcome_class() {
    let mut reached = BTreeSet::new();
    let mut accepted_with_use = 0_usize;
    let mut accepted_with_three = 0_usize;
    let mut first_violation_at_two = 0_usize;

    let mut runner = TestRunner::deterministic();
    let strategy = generated_sequence();
    for _ in 0..1_024 {
        let Ok(tree) = strategy.new_tree(&mut runner) else {
            continue;
        };
        let sequence = tree.current();
        let verdict = oracle(&sequence);
        reached.insert(verdict.label());
        if verdict == Oracle::Clean {
            if sequence.iter().any(|event| !event.used.is_empty()) {
                accepted_with_use += 1;
            }
            if sequence.len() >= 3 {
                accepted_with_three += 1;
            }
        }
        if matches!(verdict, Oracle::UndefinedUse { index: 2, .. }) {
            first_violation_at_two += 1;
        }
    }

    for expected in [
        "clean",
        "undefined use",
        "duplicate definition",
        "duplicate identity",
    ] {
        assert!(
            reached.contains(expected),
            "the generator must reach '{expected}', saw {reached:?}",
        );
    }
    assert!(
        accepted_with_use > 0,
        "the generator must produce accepted sequences that use a binding",
    );
    assert!(
        accepted_with_three > 0,
        "the generator must produce accepted sequences of at least three events",
    );
    assert!(
        first_violation_at_two > 0,
        "the generator must reach a first violation at index two",
    );
}

proptest! {
    /// Reordering any zero-to-six argument map keeps declared order and values.
    #[test]
    fn argument_order_is_independent_of_supplied_order(
        count in 0usize..=6,
        values in prop::collection::vec(any::<u16>(), 6),
        keys in prop::collection::vec(any::<u16>(), 6),
    ) {
        let parameters: Vec<ActionParameter> = (0..count)
            .map(|index| {
                ActionParameter::new(
                    ParameterName::try_new(format!("p{index}")).expect("a parameter name"),
                    RustType::try_new("&u8").expect("a valid type"),
                )
            })
            .collect();
        let action = ResolvedAction::try_new(
            CanonicalActionName::new("demo.permute").expect("a canonical action name"),
            parameters,
            RustType::try_new("()").expect("the unit type"),
        )
        .expect("distinct parameter names");
        let value_at = |index: usize| -> u16 { values.get(index).copied().unwrap_or(0) };
        let key_at = |index: usize| -> u16 { keys.get(index).copied().unwrap_or(0) };
        let argument = |index: usize| {
            let name = ParameterName::try_new(format!("p{index}")).expect("a parameter name");
            let value = ArgumentValue::value(PlanValue::from(PlanLiteral::Integer(i64::from(
                value_at(index),
            ))));
            (name, value)
        };
        let natural: IndexMap<ParameterName, ArgumentValue> =
            (0..count).map(argument).collect();
        let mut order: Vec<usize> = (0..count).collect();
        order.sort_by_key(|&index| (key_at(index), index));
        let supplied: IndexMap<ParameterName, ArgumentValue> =
            order.into_iter().map(argument).collect();

        let first = Operation::do_call(0, action.clone(), &supplied, None)
            .expect("complete arguments");
        let second = Operation::do_call(0, action, &natural, None)
            .expect("complete arguments");
        prop_assert_eq!(&first, &second);
        let OperationView::Invoke { invocation, .. } = first.view() else {
            return Err(TestCaseError::fail("a do call must view as an invocation"));
        };
        prop_assert_eq!(invocation.arguments().len(), count);
        for (index, resolved) in invocation.arguments().iter().enumerate() {
            let expected_name = format!("p{index}");
            prop_assert_eq!(resolved.parameter().name().as_str(), expected_name.as_str());
            prop_assert_eq!(
                resolved.value(),
                &ArgumentValue::value(PlanValue::from(PlanLiteral::Integer(i64::from(
                    value_at(index),
                ))))
            );
        }
    }
}

proptest! {
    /// A plan accepts exactly the well-formed combinations of the fixture's
    /// three variable features.
    #[test]
    fn a_plan_accepts_exactly_its_well_formed_operation_lists(
        define_first in any::<bool>(),
        duplicate_result in any::<bool>(),
        include_witness in any::<bool>(),
    ) {
        let mut operations = vec![test_fixtures::symbolic_x()];
        if define_first {
            operations.push(test_fixtures::let_once_from_x());
        } else {
            operations.push(
                Operation::let_call(
                    0,
                    test_fixtures::normalize_action(),
                    &binding_map("once"),
                    BindingId::source("once").expect("binding"),
                )
                .expect("complete arguments"),
            );
        }
        if duplicate_result {
            operations.push(
                Operation::let_call(
                    1,
                    test_fixtures::normalize_action(),
                    &binding_map("once"),
                    BindingId::source("once").expect("binding"),
                )
                .expect("complete arguments"),
            );
        } else {
            operations.push(test_fixtures::let_twice_from_once());
        }
        operations.push(test_fixtures::prove_idempotence());
        if include_witness {
            operations.push(test_fixtures::witness_changes_input());
        }

        let result = HarnessPlan::try_new(
            test_fixtures::theorem_identity(),
            test_fixtures::provenance(),
            EvidencePlan::new(VacuityPolicy::RequireWitness, None),
            operations,
        );

        let structurally_sound = define_first && !duplicate_result;
        prop_assert_eq!(result.is_ok(), structurally_sound && include_witness);
        if let Err(error) = result {
            prop_assert_eq!(
                !matches!(error, PlanError::MissingWitness),
                !structurally_sound,
            );
        }
    }
}
