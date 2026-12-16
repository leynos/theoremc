//! Cross-category diagnostic precedence tests.
//!
//! Two structural scans can fail at once. The validator must report the
//! deterministic first error: the smaller operation index, and at one operation
//! scope before action consistency. These tests pin that contract, and pin that
//! a missing witness is considered only once both scans are clean.

use super::plan_test_support::{action_with, binding_map, call_action, strict};
use super::test_fixtures::infallible as test_fixtures;
use super::{HarnessPlan, Operation, PlanError};

/// Validates a plan with the fixture identity and the given operations.
fn validate(operations: Vec<Operation>) -> Result<HarnessPlan, PlanError> {
    HarnessPlan::try_new(
        test_fixtures::theorem_identity(),
        test_fixtures::provenance(),
        strict(),
        operations,
    )
}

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

    let error = validate(operations).expect_err("the plan is invalid");

    assert!(
        matches!(error, PlanError::InconsistentAction { .. }),
        "an action conflict at operation 1 outranks a scope error at operation 2, got {error:?}",
    );
}

#[test]
fn scope_precedes_action_at_the_same_operation() {
    let operations = vec![
        test_fixtures::symbolic_x(),
        Operation::do_call(0, call_action("demo.first"), &binding_map("x"), None)
            .expect("the call must succeed"),
        // Uses an undefined binding and disagrees with the signature above.
        Operation::do_call(
            1,
            action_with("demo.first", "&mut u8"),
            &binding_map("missing"),
            None,
        )
        .expect("the call must succeed"),
    ];

    let error = validate(operations).expect_err("the plan is invalid");

    assert!(
        matches!(error, PlanError::UndefinedBinding { .. }),
        "at one operation, scope is reported before action consistency, got {error:?}",
    );
}

#[test]
fn a_later_scope_error_survives_no_earlier_action_conflict() {
    let operations = vec![
        test_fixtures::symbolic_x(),
        Operation::do_call(0, call_action("demo.first"), &binding_map("x"), None)
            .expect("the call must succeed"),
        Operation::do_call(1, call_action("demo.second"), &binding_map("missing"), None)
            .expect("the call must succeed"),
    ];

    let error = validate(operations).expect_err("the plan is invalid");

    assert!(
        matches!(error, PlanError::UndefinedBinding { .. }),
        "a scope violation is reported when no action conflicts, got {error:?}",
    );
}
