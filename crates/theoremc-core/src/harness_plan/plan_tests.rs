//! Structural tests for the plan validator.

use rstest::rstest;

use super::plan_test_support::{
    action_with, binding_map, call_action, plan_with, strict, without_witness,
};
use super::test_fixtures;
use super::{
    ArgumentValue, BindingId, FieldName, InvocationError, Operation, PlanError, PlanLiteral,
    PlanProvenance, PlanValue, PlanValueError, Predicate, Rationale, RecordField, RustExpression,
    RustType, VacuityPolicy,
};

#[test]
fn longhand_idempotence_plan_is_accepted() -> Result<(), PlanError> {
    let plan = test_fixtures::longhand_plan()?;

    let identities: Vec<String> = plan
        .operations()
        .iter()
        .map(|operation| operation.id().to_string())
        .collect();
    assert_eq!(
        identities,
        vec![
            "forall[0]".to_owned(),
            "assume[0]".to_owned(),
            "let[0]".to_owned(),
            "let[1]".to_owned(),
            "prove[0]".to_owned(),
            "witness[0]".to_owned(),
        ],
        "each operation keeps its own stable identity",
    );
    assert_eq!(
        plan.theorem(),
        &test_fixtures::theorem_identity(),
        "the theorem identity is preserved",
    );
    assert_eq!(
        plan.provenance(),
        PlanProvenance::new(0),
        "the source document index is preserved",
    );
    assert_eq!(
        plan.operations().len(),
        6,
        "the read-only view preserves every source operation",
    );
    Ok(())
}

#[test]
fn binding_used_before_definition_is_rejected() -> Result<(), Box<dyn std::error::Error>> {
    // Swapping the invocations makes the first source `let` use `once` before
    // anything defines it, while its identity stays `let[1]` because positions
    // follow the author's numbering.
    let swapped = vec![
        test_fixtures::symbolic_x(),
        test_fixtures::assume_small_domain(),
        test_fixtures::let_twice_from_once()?,
        test_fixtures::let_once_from_x()?,
        test_fixtures::prove_idempotence(),
        test_fixtures::witness_changes_input(),
    ];

    let error = plan_with(test_fixtures::evidence(), swapped).expect_err("the plan is rejected");

    let PlanError::UndefinedBinding {
        binding,
        argument,
        site,
    } = error
    else {
        panic!("expected UndefinedBinding, got {error:?}");
    };
    assert_eq!(
        binding.to_string(),
        "once",
        "the undefined binding is `once`"
    );
    assert_eq!(
        argument.as_ref().map(ToString::to_string),
        Some("value".to_owned()),
        "the use is in the `value` argument",
    );
    assert_eq!(
        site.as_deref().map(ToString::to_string),
        Some("let[1]".to_owned()),
        "the reported site is the operation using `once`, which declares position 1",
    );
    Ok(())
}

#[test]
fn binding_defined_twice_is_rejected() -> Result<(), Box<dyn std::error::Error>> {
    let renamed = vec![
        test_fixtures::symbolic_x(),
        test_fixtures::assume_small_domain(),
        test_fixtures::let_once_from_x()?,
        test_fixtures::let_with_result("x")?,
        test_fixtures::prove_idempotence(),
        test_fixtures::witness_changes_input(),
    ];

    let error = plan_with(test_fixtures::evidence(), renamed).expect_err("the plan is rejected");

    let PlanError::DuplicateBinding { binding, site, .. } = error else {
        panic!("expected DuplicateBinding, got {error:?}");
    };
    assert_eq!(binding.to_string(), "x", "the repeated binding is `x`");
    assert_eq!(
        site.as_deref().map(ToString::to_string),
        Some("let[1]".to_owned()),
        "the second definition is reported at let[1]",
    );
    Ok(())
}

#[test]
fn plan_without_witness_is_rejected_by_default() -> Result<(), Box<dyn std::error::Error>> {
    assert_eq!(
        plan_with(test_fixtures::evidence(), without_witness()?),
        Err(PlanError::MissingWitness),
        "the default policy requires a source witness",
    );
    Ok(())
}

#[test]
fn justified_vacuous_plan_is_accepted() -> Result<(), Box<dyn std::error::Error>> {
    let plan = plan_with(test_fixtures::vacuous_evidence(), without_witness()?)
        .expect("a recorded vacuity justification is accepted");

    assert!(
        !plan.evidence().vacuity().requires_witness(),
        "the plan records that vacuity was allowed",
    );
    assert_eq!(
        plan.evidence().vacuity().reason().map(ToString::to_string),
        Some("the claim is a pure algebraic identity".to_owned()),
        "the justification is retained verbatim",
    );
    Ok(())
}

#[test]
fn a_structural_violation_precedes_a_missing_witness() -> Result<(), Box<dyn std::error::Error>> {
    let broken = vec![
        test_fixtures::symbolic_x(),
        test_fixtures::let_twice_from_once()?,
    ];

    let error = plan_with(test_fixtures::evidence(), broken)
        .expect_err("the plan breaks both the scope rule and the witness rule");
    assert!(
        matches!(error, PlanError::UndefinedBinding { .. }),
        "structural well-formedness is reported before evidence policy, got {error:?}",
    );
    Ok(())
}

#[test]
fn a_repeated_identity_is_rejected() {
    let repeated = vec![
        Operation::symbolic(
            0,
            BindingId::source("x").expect("legal binding"),
            RustType::try_new("u8").expect("type"),
        ),
        Operation::symbolic(
            0,
            BindingId::source("y").expect("legal binding"),
            RustType::try_new("u8").expect("type"),
        ),
    ];

    let error = plan_with(strict(), repeated).expect_err("two operations cannot share an identity");

    assert!(
        matches!(error, PlanError::DuplicateIdentity { .. }),
        "the error is a duplicate identity, got {error:?}",
    );
}

#[test]
fn a_record_with_duplicate_fields_never_reaches_the_plan() {
    let repeated = |value: i64| {
        RecordField::new(
            FieldName::try_new("id").expect("field"),
            PlanValue::from(PlanLiteral::Integer(value)),
        )
    };

    let error = ArgumentValue::record(vec![repeated(1), repeated(2)])
        .expect_err("duplicate fields are refused at construction");
    assert_eq!(
        error,
        PlanValueError::DuplicateField {
            field: FieldName::try_new("id").expect("field"),
        },
        "the record never becomes an argument",
    );
}

#[test]
fn an_inconsistent_action_signature_is_rejected() -> Result<(), InvocationError> {
    let operations = vec![
        test_fixtures::symbolic_x(),
        Operation::do_call(0, call_action("demo.first"), binding_map("x"), None)?,
        Operation::do_call(
            1,
            action_with("demo.first", "&mut u8"),
            binding_map("x"),
            None,
        )?,
    ];

    let error = plan_with(strict(), operations).expect_err("the signatures disagree");

    let PlanError::InconsistentAction { action, site, .. } = error else {
        panic!("expected InconsistentAction, got {error:?}");
    };
    assert_eq!(
        action.as_str(),
        "demo.first",
        "the error names the conflicting action",
    );
    assert_eq!(
        site.as_deref().map(ToString::to_string),
        Some("do[1]".to_owned()),
        "the later invocation is the reported site",
    );
    Ok(())
}

#[test]
fn a_subtly_equivalent_signature_never_conflicts() -> Result<(), InvocationError> {
    let operations = vec![
        test_fixtures::symbolic_x(),
        Operation::do_call(
            0,
            action_with("demo.first", "Vec<u8>"),
            binding_map("x"),
            None,
        )?,
        Operation::do_call(
            1,
            action_with("demo.first", "Vec< u8 >"),
            binding_map("x"),
            None,
        )?,
    ];

    assert!(
        plan_with(test_fixtures::vacuous_evidence(), operations).is_ok(),
        "canonical type text means whitespace differences never conflict",
    );
    Ok(())
}

#[rstest]
#[case::requires_witness(VacuityPolicy::RequireWitness, true)]
#[case::allows_vacuity(
    VacuityPolicy::allow_vacuous(Rationale::try_new("documented").expect("rationale")),
    false
)]
fn the_vacuity_policy_reports_whether_a_witness_is_needed(
    #[case] policy: VacuityPolicy,
    #[case] expected: bool,
) {
    assert_eq!(
        policy.requires_witness(),
        expected,
        "the policy must report {expected}",
    );
}

#[test]
fn a_predicate_bears_its_author_source_text() {
    let predicate = Predicate::opaque(RustExpression::try_new("x <= 200").expect("expression"));
    assert_eq!(
        predicate.source(),
        "x <= 200",
        "the author's text is retained for messages and rendering",
    );
}
