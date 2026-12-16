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
    ActionParameter, ArgumentValue, BindingId, EvidencePlan, HarnessPlan, InvocationError,
    KaniEvidencePlan, Operation, ParameterName, PlanProvenance, PlanValue, PlanValueError,
    Predicate, Rationale, ResolvedAction, RustExpression, RustType, TheoremIdentity, TheoremPath,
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

/// Builds the fixture theorem identity.
#[must_use]
pub fn theorem_identity() -> TheoremIdentity {
    TheoremIdentity::new(
        TheoremPath::try_new(THEOREM_PATH).expect("the fixture path is relative"),
        TheoremName::new(THEOREM_NAME.to_owned()).expect("the fixture name is an identifier"),
    )
}

/// Builds the fixture provenance: document zero.
#[must_use]
pub const fn provenance() -> PlanProvenance {
    PlanProvenance::new(0)
}

/// Builds the `demo.normalize` signature: `fn(&u8) -> u8`.
#[must_use]
pub fn normalize_action() -> ResolvedAction {
    ResolvedAction::try_new(
        CanonicalActionName::new(NORMALIZE).expect("the fixture action name is canonical"),
        vec![ActionParameter::new(
            ParameterName::try_new("value").expect("'value' is a parameter name"),
            RustType::try_new("&u8").expect("'&u8' is a Rust type"),
        )],
        RustType::try_new("u8").expect("'u8' is a Rust type"),
    )
    .expect("the fixture signature declares distinct parameters")
}

/// Builds a two-parameter action `demo.combine: fn(left: u8, right: u8) -> u8`.
#[must_use]
pub fn combine_action() -> ResolvedAction {
    ResolvedAction::try_new(
        CanonicalActionName::new("demo.combine").expect("canonical"),
        vec![
            ActionParameter::new(
                ParameterName::try_new("left").expect("parameter name"),
                RustType::try_new("u8").expect("Rust type"),
            ),
            ActionParameter::new(
                ParameterName::try_new("right").expect("parameter name"),
                RustType::try_new("u8").expect("Rust type"),
            ),
        ],
        RustType::try_new("u8").expect("Rust type"),
    )
    .expect("distinct parameters")
}

/// Builds the `forall[0]` symbolic operation for `x: u8`.
#[must_use]
pub fn symbolic_x() -> Operation {
    Operation::symbolic(
        0,
        BindingId::source("x").expect("'x' is a binding name"),
        RustType::try_new("u8").expect("'u8' is a Rust type"),
    )
}

/// Builds the `assume[0]` operation for `x <= 200`.
#[must_use]
pub fn assume_small_domain() -> Operation {
    Operation::assume(
        0,
        Predicate::opaque(
            RustExpression::try_new("x <= 200").expect("'x <= 200' is one expression"),
        ),
        Rationale::try_new("keep the domain small").expect("a non-empty rationale"),
    )
}

/// Builds the first invocation, binding `once` from `x`.
///
/// # Errors
///
/// Returns [`InvocationError`] when the fixture's arguments no longer match the
/// action signature.
pub fn let_once_from_x() -> Result<Operation, InvocationError> {
    Operation::let_call(
        0,
        normalize_action(),
        IndexMap::from([(
            ParameterName::try_new("value").expect("parameter name"),
            binding_argument("x"),
        )]),
        BindingId::source("once").expect("'once' is a binding name"),
    )
}

/// Builds the second invocation, binding `twice` from `once`.
///
/// # Errors
///
/// Returns [`InvocationError`] when the fixture's arguments no longer match the
/// action signature.
pub fn let_twice_from_once() -> Result<Operation, InvocationError> {
    Operation::let_call(
        1,
        normalize_action(),
        IndexMap::from([(
            ParameterName::try_new("value").expect("parameter name"),
            binding_argument("once"),
        )]),
        BindingId::source("twice").expect("'twice' is a binding name"),
    )
}

/// Builds the second invocation with a caller-chosen result binding.
///
/// # Errors
///
/// Returns [`InvocationError`] when the fixture's arguments no longer match the
/// action signature.
pub fn let_with_result(result: &str) -> Result<Operation, InvocationError> {
    Operation::let_call(
        1,
        normalize_action(),
        IndexMap::from([(
            ParameterName::try_new("value").expect("parameter name"),
            binding_argument("once"),
        )]),
        BindingId::source(result).expect("the caller supplies a legal binding name"),
    )
}

/// Builds the `prove[0]` assertion `once == twice`.
#[must_use]
pub fn prove_idempotence() -> Operation {
    Operation::assertion(
        0,
        Predicate::opaque(
            RustExpression::try_new("once == twice").expect("'once == twice' is one expression"),
        ),
        Rationale::try_new("normalizing twice equals normalizing once")
            .expect("a non-empty rationale"),
    )
}

/// Builds the `witness[0]` cover `once != x`.
#[must_use]
pub fn witness_changes_input() -> Operation {
    Operation::cover(
        0,
        Predicate::opaque(
            RustExpression::try_new("once != x").expect("'once != x' is one expression"),
        ),
        Rationale::try_new("some input changes under normalization")
            .expect("a non-empty rationale"),
    )
}

/// Builds the fixture evidence: require a witness, Kani unwind 1, expect success.
#[must_use]
pub fn evidence() -> EvidencePlan {
    EvidencePlan::new(
        VacuityPolicy::RequireWitness,
        Some(KaniEvidencePlan::new(
            NonZeroU32::new(1).expect("one is non-zero"),
            KaniExpectation::Success,
        )),
    )
}

/// Builds the fixture evidence that allows vacuous success for a recorded reason.
#[must_use]
pub fn vacuous_evidence() -> EvidencePlan {
    EvidencePlan::new(
        VacuityPolicy::allow_vacuous(
            Rationale::try_new("the claim is a pure algebraic identity")
                .expect("a non-empty rationale"),
        ),
        Some(KaniEvidencePlan::new(
            NonZeroU32::new(1).expect("one is non-zero"),
            KaniExpectation::Success,
        )),
    )
}

/// Builds the six operations of the longhand idempotence theorem.
///
/// # Errors
///
/// Returns [`InvocationError`] when an invocation's arguments no longer match
/// the fixture signature.
pub fn longhand_operations() -> Result<Vec<Operation>, InvocationError> {
    Ok(vec![
        symbolic_x(),
        assume_small_domain(),
        let_once_from_x()?,
        let_twice_from_once()?,
        prove_idempotence(),
        witness_changes_input(),
    ])
}

/// Builds the complete longhand idempotence plan.
///
/// # Errors
///
/// Returns [`PlanError`](crate::harness_plan::PlanError) when the fixture no
/// longer satisfies the plan's invariants, which would mean the fixture itself
/// is broken.
pub fn longhand_plan() -> Result<HarnessPlan, crate::harness_plan::PlanError> {
    let operations = longhand_operations().expect("the fixture invocations match their signatures");
    HarnessPlan::try_new(theorem_identity(), provenance(), evidence(), operations)
}

/// Builds a binding-reference argument for a fixture binding.
#[must_use]
pub fn binding_argument(name: &str) -> ArgumentValue {
    ArgumentValue::value(PlanValue::Binding(
        BindingId::source(name).expect("the fixture binding name is legal"),
    ))
}

/// Builds a record argument whose fields are `id` and `label`.
///
/// # Errors
///
/// Returns [`PlanValueError`] when the fields would not be distinct.
pub fn record_argument() -> Result<ArgumentValue, PlanValueError> {
    use crate::harness_plan::RecordField;
    use crate::harness_plan::{FieldName, PlanLiteral};
    ArgumentValue::record(vec![
        RecordField::new(
            FieldName::try_new("id").expect("'id' is a field name"),
            PlanValue::from(PlanLiteral::Integer(1)),
        ),
        RecordField::new(
            FieldName::try_new("label").expect("'label' is a field name"),
            PlanValue::from(PlanLiteral::String("graph".to_owned())),
        ),
    ])
}
