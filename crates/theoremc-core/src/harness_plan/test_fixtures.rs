//! Shared plan fixtures for unit tests, snapshots, and later renderer tests.
//!
//! The central fixture is the *longhand idempotence* theorem that ADR-0011
//! decision 6 selects for the first vertical slice, written out as plan values:
//!
//! ```text
//! forall[0]  x: u8
//! assume[0]  x <= 200            because "keep the domain small"
//! let[0]     once = demo.normalize(value: x)   where value: &u8, returns u8
//! let[1]     twice = demo.normalize(value: once)
//! prove[0]   once == twice       because "normalizing twice equals normalizing once"
//! witness[0] once != x           because "some input changes under normalization"
//! ```
//!
//! Variants exist for the cases the plan must reject: swapped invocations
//! (binding used before definition), a renamed result (duplicate binding), and a
//! witness-free plan. Each variant returns ready-made operations so a test can
//! state only what it changes.
//!
//! Enabled for unit tests and behind the `test-support` feature, matching
//! `schema::test_fixtures` (decision D12).

use indexmap::IndexMap;

use crate::canonical_action_name::CanonicalActionName;
use crate::harness_plan::{
    ActionParameter, ArgumentValue, BindingId, EvidencePlan, FieldName, HarnessPlan,
    KaniEvidencePlan, Operation, ParameterName, PlanLiteral, PlanProvenance, PlanValue, Predicate,
    Rationale, RecordField, ResolvedAction, RustExpression, RustType, TheoremIdentity, TheoremPath,
    VacuityPolicy,
};
use crate::schema::{KaniExpectation, TheoremName};
use std::num::NonZeroU32;

/// The fixture theorem's source path.
pub const THEOREM_PATH: &str = "theorems/idempotence.theorem";

/// The fixture theorem's name.
pub const THEOREM_NAME: &str = "NormalizeIsIdempotent";

/// The canonical action the fixture invokes twice.
pub const NORMALIZE: &str = "demo.normalize";

/// Why a fixture could not be built.
///
/// The fixtures are constants in effect; this type exists so the builders stay
/// fallible and a broken fixture reports what broke instead of panicking.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("the fixture is invalid: {reason}")]
pub struct FixtureError {
    /// What failed to validate.
    reason: String,
}

impl FixtureError {
    /// Records why a fixture value was rejected.
    fn new(reason: impl Into<String>) -> Self {
        Self {
            reason: reason.into(),
        }
    }
}

/// Builds the fixture theorem identity.
///
/// # Errors
///
/// Returns [`FixtureError`] if the fixture's path or name is no longer valid.
pub fn theorem_identity() -> Result<TheoremIdentity, FixtureError> {
    let path = TheoremPath::try_new(THEOREM_PATH)
        .map_err(|error| FixtureError::new(format!("theorem path: {error}")))?;
    let name = TheoremName::new(THEOREM_NAME.to_owned())
        .map_err(|error| FixtureError::new(format!("theorem name: {error}")))?;
    Ok(TheoremIdentity::new(path, name))
}

/// Builds the fixture provenance: document zero.
#[must_use]
pub const fn provenance() -> PlanProvenance {
    PlanProvenance::new(0)
}

/// Builds the `demo.normalize` signature: `fn(&u8) -> u8`.
///
/// # Errors
///
/// Returns [`FixtureError`] if any part of the fixture signature is no longer
/// valid, which would mean the fixture itself is broken.
pub fn normalize_action() -> Result<ResolvedAction, FixtureError> {
    ResolvedAction::try_new(
        action_name(NORMALIZE)?,
        vec![ActionParameter::new(
            parameter_name("value")?,
            rust_type("&u8")?,
        )],
        rust_type("u8")?,
    )
    .map_err(|error| FixtureError::new(format!("normalize signature: {error}")))
}

/// Validates a fixture action name.
fn action_name(name: &str) -> Result<CanonicalActionName, FixtureError> {
    CanonicalActionName::new(name)
        .map_err(|error| FixtureError::new(format!("action name '{name}': {error}")))
}

/// Validates a fixture parameter name.
fn parameter_name(name: &str) -> Result<ParameterName, FixtureError> {
    ParameterName::try_new(name)
        .map_err(|error| FixtureError::new(format!("parameter name '{name}': {error}")))
}

/// Validates a fixture Rust type.
fn rust_type(source: &str) -> Result<RustType, FixtureError> {
    RustType::try_new(source)
        .map_err(|error| FixtureError::new(format!("Rust type '{source}': {error}")))
}

/// Validates a fixture binding name.
fn binding_name(name: &str) -> Result<BindingId, FixtureError> {
    BindingId::source(name)
        .map_err(|error| FixtureError::new(format!("binding name '{name}': {error}")))
}

/// Validates a fixture expression.
fn expression(source: &str) -> Result<RustExpression, FixtureError> {
    RustExpression::try_new(source)
        .map_err(|error| FixtureError::new(format!("expression '{source}': {error}")))
}

/// Validates a fixture rationale.
fn rationale_of(text: &str) -> Result<Rationale, FixtureError> {
    Rationale::try_new(text)
        .map_err(|error| FixtureError::new(format!("rationale '{text}': {error}")))
}

/// Builds a two-parameter action `demo.combine: fn(left: u8, right: u8) -> u8`.
///
/// # Errors
///
/// Returns [`FixtureError`] if the fixture signature is no longer valid.
pub fn combine_action() -> Result<ResolvedAction, FixtureError> {
    ResolvedAction::try_new(
        action_name("demo.combine")?,
        vec![
            ActionParameter::new(parameter_name("left")?, rust_type("u8")?),
            ActionParameter::new(parameter_name("right")?, rust_type("u8")?),
        ],
        rust_type("u8")?,
    )
    .map_err(|error| FixtureError::new(format!("combine signature: {error}")))
}

/// Builds the `forall[0]` symbolic operation for `x: u8`.
///
/// # Errors
///
/// Returns [`FixtureError`] if the fixture binding or type is no longer valid.
pub fn symbolic_x() -> Result<Operation, FixtureError> {
    Ok(Operation::symbolic(0, binding_name("x")?, rust_type("u8")?))
}

/// Builds the `assume[0]` operation for `x <= 200`.
///
/// # Errors
///
/// Returns [`FixtureError`] if the fixture expression or rationale is invalid.
pub fn assume_small_domain() -> Result<Operation, FixtureError> {
    Ok(Operation::assume(
        0,
        Predicate::opaque(expression("x <= 200")?),
        rationale_of("keep the domain small")?,
    ))
}

/// Builds the first invocation, binding `once` from `x`.
///
/// # Errors
///
/// Returns [`FixtureError`] when a fixture value is invalid or the arguments no
/// longer match the action signature.
pub fn let_once_from_x() -> Result<Operation, FixtureError> {
    let_call(0, "x", "once")
}

/// Builds the second invocation, binding `twice` from `once`.
///
/// # Errors
///
/// Returns [`FixtureError`] when a fixture value is invalid or the arguments no
/// longer match the action signature.
pub fn let_twice_from_once() -> Result<Operation, FixtureError> {
    let_call(1, "once", "twice")
}

/// Builds the second invocation with a caller-chosen result binding.
///
/// # Errors
///
/// Returns [`FixtureError`] when a fixture value is invalid or the arguments no
/// longer match the action signature.
pub fn let_with_result(result: &str) -> Result<Operation, FixtureError> {
    let_call(1, "once", result)
}

/// Builds one `demo.normalize` invocation at `position`.
fn let_call(position: usize, argument: &str, result: &str) -> Result<Operation, FixtureError> {
    Operation::let_call(
        position,
        normalize_action()?,
        &IndexMap::from([(parameter_name("value")?, binding_argument(argument)?)]),
        binding_name(result)?,
    )
    .map_err(|error| FixtureError::new(format!("invocation: {error}")))
}

/// Builds the `prove[0]` assertion `once == twice`.
///
/// # Errors
///
/// Returns [`FixtureError`] if the fixture expression or rationale is invalid.
pub fn prove_idempotence() -> Result<Operation, FixtureError> {
    Ok(Operation::assertion(
        0,
        Predicate::opaque(expression("once == twice")?),
        rationale_of("normalizing twice equals normalizing once")?,
    ))
}

/// Builds the `witness[0]` cover `once != x`.
///
/// # Errors
///
/// Returns [`FixtureError`] if the fixture expression or rationale is invalid.
pub fn witness_changes_input() -> Result<Operation, FixtureError> {
    Ok(Operation::cover(
        0,
        Predicate::opaque(expression("once != x")?),
        rationale_of("some input changes under normalization")?,
    ))
}

/// Builds the fixture evidence: require a witness, Kani unwind 1, expect success.
#[must_use]
pub fn evidence() -> EvidencePlan {
    EvidencePlan::new(
        VacuityPolicy::RequireWitness,
        Some(KaniEvidencePlan::new(
            NonZeroU32::new(1).unwrap_or(NonZeroU32::MIN),
            KaniExpectation::Success,
        )),
    )
}

/// Builds the fixture evidence that allows vacuous success for a recorded
/// reason.
///
/// # Errors
///
/// Returns [`FixtureError`] if the fixture rationale is invalid.
pub fn vacuous_evidence() -> Result<EvidencePlan, FixtureError> {
    Ok(EvidencePlan::new(
        VacuityPolicy::allow_vacuous(rationale_of("the claim is a pure algebraic identity")?),
        Some(KaniEvidencePlan::new(
            NonZeroU32::new(1).unwrap_or(NonZeroU32::MIN),
            KaniExpectation::Success,
        )),
    ))
}

/// Builds the six operations of the longhand idempotence theorem.
///
/// # Errors
///
/// Returns [`FixtureError`] when a fixture value is invalid.
pub fn longhand_operations() -> Result<Vec<Operation>, FixtureError> {
    Ok(vec![
        symbolic_x()?,
        assume_small_domain()?,
        let_once_from_x()?,
        let_twice_from_once()?,
        prove_idempotence()?,
        witness_changes_input()?,
    ])
}

/// Builds the complete longhand idempotence plan.
///
/// # Errors
///
/// Returns [`FixtureError`] when a fixture value is invalid, or its message if
/// the fixture no longer satisfies the plan's invariants.
pub fn longhand_plan() -> Result<HarnessPlan, FixtureError> {
    HarnessPlan::try_new(
        theorem_identity()?,
        provenance(),
        evidence(),
        longhand_operations()?,
    )
    .map_err(|error| FixtureError::new(format!("longhand plan: {error}")))
}

/// Builds a binding-reference argument for a fixture binding.
///
/// # Errors
///
/// Returns [`FixtureError`] if `name` is not a legal binding name.
pub fn binding_argument(name: &str) -> Result<ArgumentValue, FixtureError> {
    Ok(ArgumentValue::value(PlanValue::Binding(binding_name(
        name,
    )?)))
}

/// Builds a record argument whose fields are `id` and `label`.
///
/// # Errors
///
/// Returns [`FixtureError`] when a field name or the record itself is invalid.
pub fn record_argument() -> Result<ArgumentValue, FixtureError> {
    let id = field_name("id")?;
    let label = field_name("label")?;
    ArgumentValue::record(vec![
        RecordField::new(id, PlanValue::from(PlanLiteral::Integer(1))),
        RecordField::new(
            label,
            PlanValue::from(PlanLiteral::String("graph".to_owned())),
        ),
    ])
    .map_err(|error| FixtureError::new(format!("record argument: {error}")))
}

/// Validates a fixture record field name.
fn field_name(name: &str) -> Result<FieldName, FixtureError> {
    FieldName::try_new(name)
        .map_err(|error| FixtureError::new(format!("field name '{name}': {error}")))
}

/// Panicking accessors for tests.
///
/// `expect` is forbidden outside `#[cfg(test)]`, and these fixtures are also
/// compiled behind the `test-support` feature. The unwrapping therefore lives in
/// a module that only tests compile, so a broken fixture fails the test that
/// used it rather than panicking inside shared production-visible code.
#[cfg(test)]
pub mod infallible {
    use super::{
        ArgumentValue, EvidencePlan, FixtureError, HarnessPlan, Operation, ResolvedAction,
        TheoremIdentity, assume_small_domain as try_assume_small_domain,
        combine_action as try_combine_action, evidence as strict_evidence,
        let_once_from_x as try_let_once_from_x, let_twice_from_once as try_let_twice_from_once,
        let_with_result as try_let_with_result, longhand_operations as try_longhand_operations,
        longhand_plan as try_longhand_plan, prove_idempotence as try_prove_idempotence,
        symbolic_x as try_symbolic_x, theorem_identity as try_theorem_identity,
        witness_changes_input as try_witness_changes_input,
    };

    /// Returns the fixture error's message, panicking for a test that expects
    /// the fixture to be valid.
    fn unwrap<T>(result: Result<T, FixtureError>, what: &str) -> T {
        match result {
            Ok(value) => value,
            Err(error) => panic!("fixture '{what}' is broken: {error}"),
        }
    }

    /// Returns the fixture provenance.
    #[must_use]
    pub fn provenance() -> crate::harness_plan::PlanProvenance {
        super::provenance()
    }

    /// Builds the fixture theorem identity.
    #[must_use]
    pub fn theorem_identity() -> TheoremIdentity {
        unwrap(try_theorem_identity(), "theorem identity")
    }

    /// Builds the `demo.normalize` signature.
    #[must_use]
    pub fn normalize_action() -> ResolvedAction {
        unwrap(super::normalize_action(), "normalize action")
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
        unwrap(try_let_with_result(result), "let with result")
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
        unwrap(super::vacuous_evidence(), "vacuous evidence")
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
        unwrap(super::binding_argument(name), "binding argument")
    }

    /// Returns a record argument.
    #[must_use]
    pub fn record_argument() -> ArgumentValue {
        unwrap(super::record_argument(), "record argument")
    }
}
