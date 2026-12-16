//! Shared helpers for the plan validator's tests.
//!
//! The precedence tests and the structural tests build the same small actions,
//! argument maps, and policies, so the builders live here rather than being
//! duplicated across two files.

use indexmap::IndexMap;

use crate::canonical_action_name::CanonicalActionName;
use crate::harness_plan::test_fixtures;
use crate::harness_plan::{
    ActionParameter, ArgumentValue, BindingId, EvidencePlan, HarnessPlan, InvocationError,
    Operation, ParameterName, PlanError, PlanValue, ResolvedAction, RustType, VacuityPolicy,
};

/// Builds an action `name: fn(&u8) -> ()`.
pub(super) fn call_action(name: &str) -> ResolvedAction {
    action_with(name, "&u8")
}

/// Builds an action `name: fn(T) -> ()`.
pub(super) fn action_with(name: &str, declared: &str) -> ResolvedAction {
    ResolvedAction::try_new(
        CanonicalActionName::new(name).expect("canonical"),
        vec![ActionParameter::new(
            ParameterName::try_new("value").expect("parameter"),
            RustType::try_new(declared).expect("type"),
        )],
        RustType::try_new("()").expect("unit"),
    )
    .expect("distinct parameters")
}

/// Builds a one-argument map binding `value` to the source binding `name`.
pub(super) fn binding_map(name: &str) -> IndexMap<ParameterName, ArgumentValue> {
    IndexMap::from([(
        ParameterName::try_new("value").expect("parameter"),
        ArgumentValue::value(PlanValue::Binding(
            BindingId::source(name).expect("legal binding"),
        )),
    )])
}

/// A policy that needs a source witness and declares no backend evidence.
pub(super) fn strict() -> EvidencePlan {
    EvidencePlan::new(VacuityPolicy::RequireWitness, None)
}

/// Validates a plan with the fixture identity and the given operations.
pub(super) fn plan_with(
    evidence: EvidencePlan,
    operations: Vec<Operation>,
) -> Result<HarnessPlan, PlanError> {
    HarnessPlan::try_new(
        test_fixtures::theorem_identity(),
        test_fixtures::provenance(),
        evidence,
        operations,
    )
}

/// Returns the fixture operations without their witness.
pub(super) fn without_witness() -> Result<Vec<Operation>, InvocationError> {
    Ok(vec![
        test_fixtures::symbolic_x(),
        test_fixtures::assume_small_domain(),
        test_fixtures::let_once_from_x()?,
        test_fixtures::let_twice_from_once()?,
        test_fixtures::prove_idempotence(),
    ])
}
