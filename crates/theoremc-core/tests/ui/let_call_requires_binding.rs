//! Compile-fail fixture: `Operation::let_call` requires its result binding argument.
use indexmap::IndexMap;
use theoremc_core::canonical_action_name::CanonicalActionName;
use theoremc_core::harness_plan::{
    ActionParameter, ArgumentValue, Operation, ParameterName, ResolvedAction, RustType,
};

/// Fails because `Operation::let_call` needs its result binding argument.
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
    let arguments: IndexMap<ParameterName, ArgumentValue> = IndexMap::new();
    let _operation = Operation::let_call(0, action, &arguments);
}
