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
    ActionError, ActionParameter, ArgumentValue, BindingId, BindingName, EvidencePlan, FieldName,
    HarnessPlan, InvocationError, KaniEvidencePlan, NameError, Operation, ParameterName, PathError,
    PlanLiteral, PlanProvenance, PlanValue, PlanValueError, Predicate, Rationale, RecordField,
    ResolvedAction, RustExpression, RustType, SyntaxError, TheoremIdentity, TheoremPath,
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

/// Every error a fixture value can raise converts into [`FixtureError`], so a
/// builder can use `?` directly and keep the source error's own message rather
/// than re-wrapping it.
macro_rules! fixture_from {
    ($($error:ty),+ $(,)?) => {
        $(
            impl From<$error> for FixtureError {
                fn from(error: $error) -> Self {
                    Self::new(error.to_string())
                }
            }
        )+
    };
}

fixture_from!(
    ActionError,
    crate::canonical_action_name::InvalidCanonicalActionName,
    InvocationError,
    NameError,
    PathError,
    PlanValueError,
    crate::schema::SchemaError,
    SyntaxError,
);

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
        CanonicalActionName::new(NORMALIZE)?,
        vec![ActionParameter::new(
            ParameterName::try_new("value")?,
            RustType::try_new("&u8")?,
        )],
        RustType::try_new("u8")?,
    )
    .map_err(FixtureError::from)
}

/// Builds a two-parameter action `demo.combine: fn(left: u8, right: u8) -> u8`.
///
/// # Errors
///
/// Returns [`FixtureError`] if the fixture signature is no longer valid.
pub fn combine_action() -> Result<ResolvedAction, FixtureError> {
    ResolvedAction::try_new(
        CanonicalActionName::new("demo.combine")?,
        vec![
            ActionParameter::new(ParameterName::try_new("left")?, RustType::try_new("u8")?),
            ActionParameter::new(ParameterName::try_new("right")?, RustType::try_new("u8")?),
        ],
        RustType::try_new("u8")?,
    )
    .map_err(FixtureError::from)
}

/// Builds the `forall[0]` symbolic operation for `x: u8`.
///
/// # Errors
///
/// Returns [`FixtureError`] if the fixture binding or type is no longer valid.
pub fn symbolic_x() -> Result<Operation, FixtureError> {
    Ok(Operation::symbolic(
        0,
        BindingId::source("x")?,
        RustType::try_new("u8")?,
    ))
}

/// Builds the `assume[0]` operation for `x <= 200`.
///
/// # Errors
///
/// Returns [`FixtureError`] if the fixture expression or rationale is invalid.
pub fn assume_small_domain() -> Result<Operation, FixtureError> {
    Ok(Operation::assume(
        0,
        Predicate::opaque(RustExpression::try_new("x <= 200")?),
        Rationale::try_new("keep the domain small")?,
    ))
}

/// Builds the first invocation, binding `once` from `x`.
///
/// # Errors
///
/// Returns [`FixtureError`] when a fixture value is invalid or the arguments no
/// longer match the action signature.
pub fn let_once_from_x() -> Result<Operation, FixtureError> {
    let_call(0, "x", BindingName::try_new("once")?)
}

/// Builds the second invocation, binding `twice` from `once`.
///
/// # Errors
///
/// Returns [`FixtureError`] when a fixture value is invalid or the arguments no
/// longer match the action signature.
pub fn let_twice_from_once() -> Result<Operation, FixtureError> {
    let_call(1, "once", BindingName::try_new("twice")?)
}

/// Builds the second invocation with a caller-chosen result binding.
///
/// # Errors
///
/// Returns [`FixtureError`] when a fixture value is invalid or the arguments no
/// longer match the action signature.
pub fn let_with_result(result: BindingName) -> Result<Operation, FixtureError> {
    let_call(1, "once", result)
}

/// Builds one `demo.normalize` invocation at `position`.
fn let_call(
    position: usize,
    argument: &str,
    result: BindingName,
) -> Result<Operation, FixtureError> {
    Operation::let_call(
        position,
        normalize_action()?,
        &IndexMap::from([(
            ParameterName::try_new("value")?,
            binding_argument(BindingName::try_new(argument)?),
        )]),
        BindingId::Source(result),
    )
    .map_err(FixtureError::from)
}

/// Builds the `prove[0]` assertion `once == twice`.
///
/// # Errors
///
/// Returns [`FixtureError`] if the fixture expression or rationale is invalid.
pub fn prove_idempotence() -> Result<Operation, FixtureError> {
    Ok(Operation::assertion(
        0,
        Predicate::opaque(RustExpression::try_new("once == twice")?),
        Rationale::try_new("normalizing twice equals normalizing once")?,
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
        Predicate::opaque(RustExpression::try_new("once != x")?),
        Rationale::try_new("some input changes under normalization")?,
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
        VacuityPolicy::allow_vacuous(Rationale::try_new(
            "the claim is a pure algebraic identity",
        )?),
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
#[must_use]
pub const fn binding_argument(name: BindingName) -> ArgumentValue {
    ArgumentValue::value(PlanValue::Binding(BindingId::Source(name)))
}

/// Builds a record argument whose fields are `id` and `label`.
///
/// # Errors
///
/// Returns [`FixtureError`] when a field name or the record itself is invalid.
pub fn record_argument() -> Result<ArgumentValue, FixtureError> {
    let id = FieldName::try_new("id")?;
    let label = FieldName::try_new("label")?;
    ArgumentValue::record(vec![
        RecordField::new(id, PlanValue::from(PlanLiteral::Integer(1))),
        RecordField::new(
            label,
            PlanValue::from(PlanLiteral::String("graph".to_owned())),
        ),
    ])
    .map_err(FixtureError::from)
}
