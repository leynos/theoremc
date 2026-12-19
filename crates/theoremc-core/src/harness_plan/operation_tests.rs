//! Tests for operation construction, views, and the operation-to-event adapter.

use indexmap::IndexMap;
use rstest::rstest;

use super::test_fixtures_infallible as test_fixtures;
use super::{
    ActionParameter, ArgumentValue, BindingId, FieldName, InvocationSite, ObligationId, Operation,
    OperationView, ParameterName, PlanLiteral, PlanSection, PlanValue, Predicate, Rationale,
    RecordField, ResolvedAction, RustExpression, RustType,
};
use crate::canonical_action_name::CanonicalActionName;
use crate::harness_plan::operation_scan::OperationScan;

/// Builds a predicate from source text.
fn predicate(source: &str) -> Predicate {
    Predicate::opaque(RustExpression::try_new(source).expect("a parsed expression"))
}

/// Builds a rationale.
fn rationale(text: &str) -> Rationale {
    Rationale::try_new(text).expect("a non-empty rationale")
}

/// Builds an action whose single parameter is `T`, returning `()`.
fn action(declared: &str) -> ResolvedAction {
    ResolvedAction::try_new(
        CanonicalActionName::new("demo.call").expect("canonical"),
        vec![ActionParameter::new(
            ParameterName::try_new("value").expect("parameter"),
            RustType::try_new(declared).expect("type"),
        )],
        RustType::try_new("()").expect("unit"),
    )
    .expect("distinct parameters")
}

/// Builds an argument map binding `value` to the named source binding.
fn binding_map(name: &str) -> IndexMap<ParameterName, ArgumentValue> {
    IndexMap::from([(
        ParameterName::try_new("value").expect("parameter"),
        ArgumentValue::value(PlanValue::Binding(
            BindingId::source(name).expect("legal binding"),
        )),
    )])
}

/// A symbolic operation carries a forall obligation identity.
#[rstest]
#[case::forall(0, PlanSection::Forall, "forall[0]")]
#[case::forall_second(2, PlanSection::Forall, "forall[2]")]
fn a_symbolic_operation_carries_a_forall_identity(
    #[case] position: usize,
    #[case] section: PlanSection,
    #[case] expected: &str,
) {
    let operation = Operation::symbolic(
        position,
        BindingId::source("x").expect("legal binding"),
        RustType::try_new("u8").expect("type"),
    );

    assert_eq!(
        operation.section(),
        section,
        "a symbolic operation is a forall"
    );
    assert_eq!(
        operation.id().to_string(),
        expected,
        "the identity follows the position",
    );
}

/// An assumption gets an assume-section identity and view.
#[test]
fn an_assumption_identity_is_in_the_assume_section() {
    let operation = Operation::assume(0, predicate("x > 0"), rationale("positive"));
    assert_eq!(
        operation.section(),
        PlanSection::Assume,
        "an assumption is never an assertion",
    );
    assert!(
        matches!(operation.view(), OperationView::Assume { .. }),
        "an assumption must expose OperationView::Assume",
    );
}

/// An assertion gets a prove-section identity and view.
#[test]
fn an_assertion_identity_is_in_the_prove_section() {
    let operation = Operation::assertion(0, predicate("x > 0"), rationale("positive"));
    assert_eq!(
        operation.section(),
        PlanSection::Prove,
        "an assertion is never an assumption",
    );
    assert!(
        matches!(operation.view(), OperationView::Assert { .. }),
        "an assertion must expose OperationView::Assert",
    );
}

/// A cover gets a witness-section identity and counts as a source witness.
#[test]
fn a_cover_identity_is_in_the_witness_section() {
    let operation = Operation::cover(0, predicate("x == 1"), rationale("reachable"));
    assert_eq!(
        operation.section(),
        PlanSection::Witness,
        "a cover carries the witness identity",
    );
    assert!(
        operation.view().is_source_witness(),
        "a cover in the witness section is a source witness",
    );
}

/// A let invocation has a let identity and binds a result.
#[test]
fn a_let_invocation_requires_a_result() {
    let operation = Operation::let_call(
        1,
        action("&u8"),
        &binding_map("x"),
        BindingId::source("once").expect("legal binding"),
    )
    .expect("complete arguments");

    assert_eq!(
        operation.section(),
        PlanSection::Let,
        "a let invocation belongs to the let section",
    );
    match operation.view() {
        OperationView::Invoke { invocation, .. } => {
            assert_eq!(
                invocation.site(),
                InvocationSite::Let(1),
                "the site records the let position",
            );
            assert!(invocation.result().is_some(), "a let always binds a result");
        }
        _ => panic!("a let_call must view as an invocation"),
    }
}

/// A do invocation keeps its do identity even when it binds a result.
#[test]
fn a_do_invocation_with_a_result_keeps_a_do_identity() {
    let operation = Operation::do_call(
        0,
        action("&u8"),
        &binding_map("x"),
        Some(BindingId::source("once").expect("legal binding")),
    )
    .expect("complete arguments");

    assert_eq!(
        operation.section(),
        PlanSection::Do,
        "section follows the source step, not whether the result is named",
    );
    assert_eq!(
        operation.id().to_string(),
        "do[0]",
        "a do step that binds a result carries a do identity",
    );
    match operation.view() {
        OperationView::Invoke { invocation, .. } => assert_eq!(
            invocation.site(),
            InvocationSite::Do(0),
            "the site records the do position",
        ),
        _ => panic!("a do_call must view as an invocation"),
    }
}

/// A do invocation without a result remains a do operation.
#[test]
fn a_do_invocation_without_a_result_is_a_do() {
    let operation =
        Operation::do_call(2, action("&u8"), &binding_map("x"), None).expect("complete arguments");

    assert_eq!(
        operation.section(),
        PlanSection::Do,
        "an unbound do step carries a do identity",
    );
    assert_eq!(
        operation.id().to_string(),
        "do[2]",
        "the identity renders the do position",
    );
}

/// Only a cover operation is a source witness.
#[test]
fn a_non_witness_operation_is_not_a_source_witness() {
    let operation = Operation::assume(0, predicate("x > 0"), rationale("positive"));
    assert!(
        !operation.view().is_source_witness(),
        "only a cover in the witness section satisfies a witness policy",
    );
}

/// The adapter emits one binding definition for a symbolic operation.
#[test]
fn the_adapter_gives_a_symbolic_operation_one_definition() {
    let mut scan = OperationScan::default();
    scan.push(&test_fixtures::symbolic_x())
        .expect("the plan is representable");

    assert_eq!(scan.events().len(), 1, "one operation makes one event");
    let event = scan.events().first().expect("one event was recorded");
    assert_eq!(
        event.defined(),
        Some(0),
        "the first binding gets ordinal zero"
    );
    assert!(event.used().is_empty(), "a symbolic operation uses nothing");
    assert_eq!(event.identity(), 0, "the first identity gets ordinal zero");
}

/// The adapter allocates binding and identity ordinals independently.
#[test]
fn the_adapter_separates_binding_and_identity_ordinals() {
    let mut scan = OperationScan::default();
    for operation in test_fixtures::longhand_operations() {
        scan.push(&operation).expect("the plan is representable");
    }

    let events = scan.events();
    assert_eq!(events.len(), 6, "six operations make six events");
    let once = events.get(2).expect("let[0] is the third event");
    assert_eq!(once.defined(), Some(1), "`once` is the second binding");
    assert_eq!(once.used(), &[0], "`once` uses `x`, the first binding");
    let twice = events.get(3).expect("let[1] is the fourth event");
    assert_eq!(twice.defined(), Some(2), "`twice` is the third binding");
    assert_eq!(twice.used(), &[1], "`twice` uses `once`");
    let prove = events.get(4).expect("prove[0] is the fifth event");
    assert_eq!(prove.identity(), 4, "identities are interned separately");
}

/// Nested record and list uses report their full argument paths.
#[test]
fn nested_uses_are_reported_with_their_argument_paths() {
    let record = ArgumentValue::record(vec![
        RecordField::new(
            FieldName::try_new("id").expect("field"),
            PlanValue::from(PlanLiteral::Integer(1)),
        ),
        RecordField::new(
            FieldName::try_new("label").expect("field"),
            PlanValue::Binding(BindingId::source("x").expect("legal binding")),
        ),
    ])
    .expect("distinct fields");
    let supplied = IndexMap::from([(ParameterName::try_new("value").expect("parameter"), record)]);
    let operation = Operation::let_call(
        0,
        action("&Config"),
        &supplied,
        BindingId::source("out").expect("legal binding"),
    )
    .expect("a path type accepts a record");

    let mut scan = OperationScan::default();
    scan.push(&test_fixtures::symbolic_x())
        .expect("the plan is representable");
    scan.push(&operation).expect("the plan is representable");

    assert_eq!(
        scan.use_path(1, 0).map(ToString::to_string),
        Some("value.label".to_owned()),
        "a nested record-field use reports its full path",
    );
}

/// A list element use reports its zero-based element index.
#[test]
fn a_list_use_reports_its_element_index() {
    let list = ArgumentValue::value(PlanValue::List(vec![
        PlanValue::from(PlanLiteral::Integer(1)),
        PlanValue::Binding(BindingId::source("x").expect("legal binding")),
    ]));
    let supplied = IndexMap::from([(ParameterName::try_new("value").expect("parameter"), list)]);
    let operation =
        Operation::do_call(0, action("&[u8]"), &supplied, None).expect("complete arguments");

    let mut scan = OperationScan::default();
    scan.push(&test_fixtures::symbolic_x())
        .expect("the plan is representable");
    scan.push(&operation).expect("the plan is representable");

    assert_eq!(
        scan.use_path(1, 0).map(ToString::to_string),
        Some("value[1]".to_owned()),
        "a list-element use reports its index",
    );
}

/// The adapter reports an inconsistent signature at the offending operation.
#[test]
fn the_adapter_reports_an_inconsistent_signature_at_its_operation() {
    let first =
        Operation::do_call(0, action("&u8"), &binding_map("x"), None).expect("complete arguments");
    let second = Operation::do_call(1, action("&mut u8"), &binding_map("x"), None)
        .expect("complete arguments");

    let mut scan = OperationScan::default();
    scan.push(&first).expect("the plan is representable");
    scan.push(&second).expect("the plan is representable");

    let (index, action) = scan
        .first_inconsistent_action()
        .expect("the second invocation contradicts the first");
    assert_eq!(index, 1, "the later invocation is the reported site");
    assert_eq!(
        action.name().as_str(),
        "demo.call",
        "the error names the conflicting action",
    );
}

/// The adapter accepts repeated identical action signatures.
#[test]
fn the_adapter_accepts_repeated_identical_signatures() {
    let first =
        Operation::do_call(0, action("&u8"), &binding_map("x"), None).expect("complete arguments");
    let second =
        Operation::do_call(1, action("& u8"), &binding_map("x"), None).expect("complete arguments");

    let mut scan = OperationScan::default();
    scan.push(&first).expect("the plan is representable");
    scan.push(&second).expect("the plan is representable");

    assert_eq!(
        scan.first_inconsistent_action().map(|(index, _)| index),
        None,
        "equivalent signatures do not conflict",
    );
}

/// The adapter records each operation's obligation identity.
#[test]
fn the_adapter_records_each_operation_identity() {
    let operations = test_fixtures::longhand_operations();
    let mut scan = OperationScan::default();
    for operation in &operations {
        scan.push(operation).expect("the plan is representable");
    }

    let identities: Vec<&ObligationId> = (0..operations.len())
        .filter_map(|index| scan.identity_at(index))
        .collect();
    assert_eq!(
        identities,
        vec![
            &ObligationId::root(PlanSection::Forall, 0),
            &ObligationId::root(PlanSection::Assume, 0),
            &ObligationId::root(PlanSection::Let, 0),
            &ObligationId::root(PlanSection::Let, 1),
            &ObligationId::root(PlanSection::Prove, 0),
            &ObligationId::root(PlanSection::Witness, 0),
        ],
        "each operation keeps its own identity",
    );
}

/// The adapter reports the binding identity of an undefined use.
#[test]
fn the_adapter_reports_the_domain_binding_of_a_use() {
    let operations = test_fixtures::longhand_operations();
    let mut scan = OperationScan::default();
    for operation in &operations {
        scan.push(operation).expect("the plan is representable");
    }

    assert_eq!(
        scan.use_binding(3, 0).map(|binding| binding.to_string()),
        Some("once".to_owned()),
        "the use at let[1] refers to the source binding `once`",
    );
    assert_eq!(
        scan.defined_binding(3).map(|binding| binding.to_string()),
        Some("twice".to_owned()),
        "the definition at let[1] is the source binding `twice`",
    );
}
