//! Diagnostic precedence tests against an independent operation-level oracle.
//!
//! The validator combines two structural scans. The oracle in `plan_oracle.rs`
//! does not call the adapter, the scope kernel, intern tables, or the candidate
//! selector: it walks the public operation views directly and states the
//! expected first error. Every case checks both the specific error and agreement
//! with the oracle, including competing errors at different and the same
//! operations, multiple scope failures in one operation, nested argument paths,
//! and missing-witness ordering.

use rstest::rstest;

use super::plan_oracle::{
    OracleError, binding_arg, compare_outcome, literal_arg, pair_action, pair_map,
};
use super::plan_test_support::{action_with, binding_map, call_action, strict};
use super::test_fixtures_infallible as test_fixtures;
use super::{
    ArgumentValue, BindingId, FieldName, ObligationId, Operation, PlanLiteral, PlanSection,
    PlanValue, RecordField, RustType,
};
use crate::canonical_action_name::CanonicalActionName;

/// An earlier action conflict outranks a later scope failure.
#[test]
fn an_earlier_action_conflict_survives_a_later_scope_error() {
    let operations = vec![
        test_fixtures::symbolic_x(),
        Operation::do_call(0, call_action("demo.first"), &binding_map("x"), None)
            .expect("the call must succeed"),
        Operation::do_call(
            1,
            action_with("demo.first", "&mut u8"),
            &binding_map("x"),
            None,
        )
        .expect("the call must succeed"),
        Operation::do_call(2, call_action("demo.second"), &binding_map("missing"), None)
            .expect("the call must succeed"),
    ];
    let error = compare_outcome(strict(), operations).expect_err("the plan is invalid");
    assert_eq!(
        error,
        OracleError::InconsistentAction {
            action: CanonicalActionName::new("demo.first").expect("canonical"),
            site: ObligationId::root(PlanSection::Do, 1),
        },
        "an action conflict at operation 1 outranks a scope error at operation 2",
    );
}

/// Scope wins at the same operation and when it occurs earlier.
#[rstest]
#[case::same_operation_scope_precedes_action("x", "missing", 1)]
#[case::earlier_scope_outranks_later_action("missing", "x", 0)]
fn scope_precedes_action_at_the_same_or_earlier_operation(
    #[case] first_binding: &str,
    #[case] second_binding: &str,
    #[case] expected_site: usize,
) {
    let operations = vec![
        test_fixtures::symbolic_x(),
        Operation::do_call(
            0,
            call_action("demo.first"),
            &binding_map(first_binding),
            None,
        )
        .expect("the call must succeed"),
        Operation::do_call(
            1,
            action_with("demo.first", "&mut u8"),
            &binding_map(second_binding),
            None,
        )
        .expect("the call must succeed"),
    ];
    let error = compare_outcome(strict(), operations).expect_err("the plan is invalid");
    assert_eq!(
        error,
        OracleError::UndefinedBinding {
            binding: BindingId::source("missing").expect("binding"),
            site: ObligationId::root(PlanSection::Do, expected_site),
            argument: "value".to_owned(),
        },
        "scope outranks an action conflict at the same operation, and an earlier scope error outranks a later conflict",
    );
}

/// Use, definition, and identity rules keep their local order.
#[test]
fn multiple_scope_failures_at_one_operation_keep_local_precedence() {
    let operations = vec![
        test_fixtures::symbolic_x(),
        Operation::do_call(
            0,
            pair_action("demo.multi", "&u8", "&u8"),
            &pair_map(binding_arg("x"), binding_arg("x")),
            None,
        )
        .expect("the call must succeed"),
        Operation::do_call(
            0,
            pair_action("demo.multi", "&u8", "&u8"),
            &pair_map(
                binding_arg("missing_first"),
                ArgumentValue::value(PlanValue::List(vec![
                    PlanValue::Binding(BindingId::source("missing_second").expect("binding")),
                    PlanValue::Binding(BindingId::source("missing_third").expect("binding")),
                ])),
            ),
            Some(BindingId::source("x").expect("binding")),
        )
        .expect("the call must succeed"),
    ];
    let error = compare_outcome(strict(), operations).expect_err("the plan is invalid");
    assert_eq!(
        error,
        OracleError::UndefinedBinding {
            binding: BindingId::source("missing_first").expect("binding"),
            site: ObligationId::root(PlanSection::Do, 0),
            argument: "first".to_owned(),
        },
        "the first undefined use wins over later undefined uses, a duplicate definition, and a repeated identity",
    );
}

/// Nested record and list uses keep traversal order in diagnostics.
#[test]
fn nested_argument_paths_are_reported_in_traversal_order() {
    let record = ArgumentValue::record(vec![
        RecordField::new(
            FieldName::try_new("id").expect("field"),
            PlanValue::from(PlanLiteral::Integer(1)),
        ),
        RecordField::new(
            FieldName::try_new("items").expect("field"),
            PlanValue::List(vec![
                PlanValue::from(PlanLiteral::Integer(0)),
                PlanValue::Binding(BindingId::source("missing_nested").expect("binding")),
            ]),
        ),
    ])
    .expect("distinct fields");
    let operations = vec![
        Operation::do_call(
            0,
            pair_action("demo.nested", "&Config", "&u8"),
            &pair_map(record, binding_arg("missing_second")),
            None,
        )
        .expect("a path type accepts a record"),
    ];
    let error = compare_outcome(strict(), operations).expect_err("the plan is invalid");
    assert_eq!(
        error,
        OracleError::UndefinedBinding {
            binding: BindingId::source("missing_nested").expect("binding"),
            site: ObligationId::root(PlanSection::Do, 0),
            argument: "first.items[1]".to_owned(),
        },
        "the nested record/list use is reported before the later parameter use",
    );
}

/// Duplicate definitions outrank duplicate identities when both break at one
/// operation.
#[test]
fn duplicate_definition_precedes_duplicate_identity() {
    let operations = vec![
        Operation::symbolic(
            0,
            BindingId::source("x").expect("binding"),
            RustType::try_new("u8").expect("type"),
        ),
        Operation::symbolic(
            0,
            BindingId::source("x").expect("binding"),
            RustType::try_new("u8").expect("type"),
        ),
    ];
    let error = compare_outcome(strict(), operations).expect_err("the plan is invalid");
    assert_eq!(
        error,
        OracleError::DuplicateBinding {
            binding: BindingId::source("x").expect("binding"),
            site: ObligationId::root(PlanSection::Forall, 0),
        },
        "both rules compete at forall[0], and duplicate definition wins",
    );
}

/// A duplicate identity is reported when definitions and uses are clean.
#[test]
fn duplicate_identity_is_reported_when_definitions_and_uses_are_fresh() {
    let operations = vec![
        Operation::do_call(
            0,
            pair_action("demo.identity", "&u8", "&u8"),
            &pair_map(literal_arg(1), literal_arg(2)),
            Some(BindingId::source("a").expect("binding")),
        )
        .expect("the call must succeed"),
        Operation::do_call(
            0,
            pair_action("demo.identity", "&u8", "&u8"),
            &pair_map(literal_arg(3), literal_arg(4)),
            Some(BindingId::source("b").expect("binding")),
        )
        .expect("the call must succeed"),
    ];
    let error = compare_outcome(strict(), operations).expect_err("the plan is invalid");
    assert_eq!(
        error,
        OracleError::DuplicateIdentity {
            id: ObligationId::root(PlanSection::Do, 0),
        },
        "the repeated obligation identity is reported at its second occurrence",
    );
}

/// Missing witness is reported only after both structural scans are clean.
#[test]
fn missing_witness_is_reported_only_after_structural_scans_are_clean() {
    let clean_without_witness = super::plan_test_support::without_witness();
    let missing = compare_outcome(strict(), clean_without_witness).expect_err("no witness");
    assert_eq!(
        missing,
        OracleError::MissingWitness,
        "a clean plan that lacks a witness reports MissingWitness",
    );

    let structurally_invalid = vec![
        test_fixtures::symbolic_x(),
        Operation::do_call(0, call_action("demo.first"), &binding_map("missing"), None)
            .expect("the call must succeed"),
    ];
    let structural = compare_outcome(strict(), structurally_invalid).expect_err("invalid scope");
    assert_eq!(
        structural,
        OracleError::UndefinedBinding {
            binding: BindingId::source("missing").expect("binding"),
            site: ObligationId::root(PlanSection::Do, 0),
            argument: "value".to_owned(),
        },
        "a structural error is reported before the missing witness",
    );

    let vacuous = compare_outcome(
        test_fixtures::vacuous_evidence(),
        super::plan_test_support::without_witness(),
    );
    assert_eq!(
        vacuous,
        Ok(()),
        "a vacuity-allowing policy accepts a clean plan without a witness",
    );
}
