//! Property tests for invocation ordering and plan-level validation.
//!
//! The flat scope kernel's generated differential tests live in
//! `kernel_differential_tests.rs`. These properties cover argument-order
//! independence and the plan constructor's structural and witness rules.

use indexmap::IndexMap;
use proptest::prelude::*;

use super::test_fixtures_infallible as test_fixtures;
use super::{
    ActionParameter, ArgumentValue, BindingId, EvidencePlan, HarnessPlan, Operation, OperationView,
    ParameterName, PlanError, PlanLiteral, PlanValue, ResolvedAction, RustType, VacuityPolicy,
};
use crate::canonical_action_name::CanonicalActionName;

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
