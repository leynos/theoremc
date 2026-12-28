//! Compile-pass fixture: a complete `Operation::let_call` with a bound result.
use indexmap::IndexMap;
use theoremc_core::canonical_action_name::CanonicalActionName;
use theoremc_core::harness_plan::{
    ActionParameter, ArgumentValue, BindingId, Operation, ParameterName, PlanSection, PlanValue,
    ResolvedAction, RustType,
};

/// Builds a valid `Operation::let_call` and checks the let section.
fn main() {
    let action = ResolvedAction::try_new(
        CanonicalActionName::new("demo.call").expect("canonical"),
        vec![ActionParameter::new(
            ParameterName::try_new("value").expect("parameter"),
            RustType::try_new("u8").expect("type"),
        )],
        RustType::try_new("()").expect("unit"),
    )
    .expect("distinct parameters");
    let arguments: IndexMap<ParameterName, ArgumentValue> = IndexMap::from([(
        ParameterName::try_new("value").expect("parameter"),
        ArgumentValue::value(PlanValue::Binding(
            BindingId::source("x").expect("binding"),
        )),
    )]);
    let operation = Operation::let_call(
        0,
        action,
        &arguments,
        BindingId::source("result").expect("binding"),
    )
    .expect("complete arguments");
    assert_eq!(
        operation.section(),
        PlanSection::Let,
        "a valid let invocation records the let section",
    );
}
