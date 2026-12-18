//! Panicking accessors over the harness-plan fixtures, for tests only.
//!
//! `expect` is forbidden outside `#[cfg(test)]`, and the fixtures in
//! [`super::test_fixtures`] are also compiled behind the `test-support` feature
//! for the macro crate. Keeping the unwrapping in a module only tests compile
//! means a broken fixture fails the test that used it, and never panics inside
//! code that ships.

use super::test_fixtures::{
    FixtureError, assume_small_domain as try_assume_small_domain,
    combine_action as try_combine_action, evidence as strict_evidence,
    let_once_from_x as try_let_once_from_x, let_twice_from_once as try_let_twice_from_once,
    let_with_result as try_let_with_result, longhand_operations as try_longhand_operations,
    longhand_plan as try_longhand_plan, prove_idempotence as try_prove_idempotence,
    symbolic_x as try_symbolic_x, theorem_identity as try_theorem_identity,
    witness_changes_input as try_witness_changes_input,
};
use super::{
    ArgumentValue, BindingName, EvidencePlan, HarnessPlan, Operation, ResolvedAction,
    TheoremIdentity,
};

/// Returns `result`, panicking with `what` when a fixture is broken.
///
/// A broken fixture is a defect in the test suite, not a case a test should
/// handle, so panicking here is the clearest failure.
fn unwrap<T>(result: Result<T, FixtureError>, what: &str) -> T {
    match result {
        Ok(value) => value,
        Err(error) => panic!("fixture '{what}' is broken: {error}"),
    }
}

/// Returns the fixture provenance.
#[must_use]
pub fn provenance() -> crate::harness_plan::PlanProvenance {
    super::test_fixtures::provenance()
}

/// Builds the fixture theorem identity.
#[must_use]
pub fn theorem_identity() -> TheoremIdentity {
    unwrap(try_theorem_identity(), "theorem identity")
}

/// Builds the `demo.normalize` signature.
#[must_use]
pub fn normalize_action() -> ResolvedAction {
    unwrap(super::test_fixtures::normalize_action(), "normalize action")
}

/// Builds the two-parameter `demo.combine` signature.
#[must_use]
pub fn combine_action() -> ResolvedAction {
    unwrap(try_combine_action(), "combine action")
}

/// Builds the `forall[0]` operation.
#[must_use]
pub fn symbolic_x() -> Operation {
    unwrap(try_symbolic_x(), "symbolic x")
}

/// Builds the `assume[0]` operation.
#[must_use]
pub fn assume_small_domain() -> Operation {
    unwrap(try_assume_small_domain(), "assume small domain")
}

/// Builds the first invocation.
#[must_use]
pub fn let_once_from_x() -> Operation {
    unwrap(try_let_once_from_x(), "let once from x")
}

/// Builds the second invocation.
#[must_use]
pub fn let_twice_from_once() -> Operation {
    unwrap(try_let_twice_from_once(), "let twice from once")
}

/// Builds the second invocation with a chosen result binding.
#[must_use]
pub fn let_with_result(result: &str) -> Operation {
    let name = BindingName::try_new(result).expect("the caller supplies a legal binding name");
    unwrap(try_let_with_result(name), "let with result")
}

/// Builds the `prove[0]` assertion.
#[must_use]
pub fn prove_idempotence() -> Operation {
    unwrap(try_prove_idempotence(), "prove idempotence")
}

/// Builds the `witness[0]` cover.
#[must_use]
pub fn witness_changes_input() -> Operation {
    unwrap(try_witness_changes_input(), "witness changes input")
}

/// Returns the strict evidence policy.
#[must_use]
pub fn evidence() -> EvidencePlan {
    strict_evidence()
}

/// Returns the vacuity-allowing evidence policy.
#[must_use]
pub fn vacuous_evidence() -> EvidencePlan {
    unwrap(super::test_fixtures::vacuous_evidence(), "vacuous evidence")
}

/// Returns the six longhand operations.
#[must_use]
pub fn longhand_operations() -> Vec<Operation> {
    unwrap(try_longhand_operations(), "longhand operations")
}

/// Returns the complete longhand plan.
#[must_use]
pub fn longhand_plan() -> HarnessPlan {
    unwrap(try_longhand_plan(), "longhand plan")
}

/// Returns a binding-reference argument.
#[must_use]
pub fn binding_argument(name: &str) -> ArgumentValue {
    let binding = BindingName::try_new(name).expect("the fixture binding name is legal");
    super::test_fixtures::binding_argument(binding)
}

/// Returns a record argument.
#[must_use]
pub fn record_argument() -> ArgumentValue {
    unwrap(super::test_fixtures::record_argument(), "record argument")
}
