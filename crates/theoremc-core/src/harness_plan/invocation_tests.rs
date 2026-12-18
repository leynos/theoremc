//! Tests for invocation construction: ordering, arity, and recorded sites.

use indexmap::IndexMap;
use rstest::rstest;

use super::test_fixtures_infallible as test_fixtures;
use super::{
    ActionParameter, ArgumentPath, ArgumentSegment, ArgumentValue, BindingId, FieldName,
    InvocationErrorKind, InvocationMode, InvocationSite, ParameterName, PlanLiteral, PlanValue,
    RecordField, ResolvedAction, ResolvedInvocation, RustType,
};
use crate::canonical_action_name::CanonicalActionName;
use crate::harness_plan::PlanSection;

/// Builds a one-parameter action with the given declared type.
fn action_with(declared: &str) -> ResolvedAction {
    ResolvedAction::try_new(
        CanonicalActionName::new("demo.call").expect("canonical"),
        vec![ActionParameter::new(
            ParameterName::try_new("value").expect("parameter"),
            RustType::try_new(declared).expect("a parsed type"),
        )],
        RustType::try_new("()").expect("unit"),
    )
    .expect("distinct parameters")
}

/// Builds a binding argument for `name`.
fn binding(name: &str) -> ArgumentValue {
    ArgumentValue::value(PlanValue::Binding(
        BindingId::source(name).expect("legal binding"),
    ))
}

/// Builds a literal-integer argument.
fn integer(value: i64) -> ArgumentValue {
    ArgumentValue::value(PlanValue::from(PlanLiteral::Integer(value)))
}

/// Builds the result binding a `let` site requires.
fn let_result() -> BindingId {
    BindingId::source("result").expect("a legal binding name")
}

#[test]
fn arguments_follow_declared_order() {
    let action = test_fixtures::combine_action();
    let supplied = IndexMap::from([
        (
            ParameterName::try_new("right").expect("parameter"),
            integer(2),
        ),
        (
            ParameterName::try_new("left").expect("parameter"),
            integer(1),
        ),
    ]);

    let invocation = ResolvedInvocation::try_new(
        InvocationSite::Let(0),
        action,
        &supplied,
        Some(let_result()),
    )
    .expect("complete arguments");

    let order: Vec<&str> = invocation
        .arguments()
        .iter()
        .map(|argument| argument.parameter().name().as_str())
        .collect();
    assert_eq!(
        order,
        vec!["left", "right"],
        "author order must not survive: arguments follow the declaration",
    );
}

#[test]
fn an_undeclared_argument_is_rejected() {
    let action = test_fixtures::combine_action();
    let supplied = IndexMap::from([
        (
            ParameterName::try_new("left").expect("parameter"),
            integer(1),
        ),
        (
            ParameterName::try_new("right").expect("parameter"),
            integer(2),
        ),
        (
            ParameterName::try_new("extra").expect("parameter"),
            integer(3),
        ),
    ]);

    let error = ResolvedInvocation::try_new(
        InvocationSite::Let(0),
        action,
        &supplied,
        Some(let_result()),
    )
    .expect_err("an undeclared argument is refused");

    assert_eq!(
        error.kind,
        InvocationErrorKind::UndeclaredParameter,
        "the error distinguishes arity from type shape",
    );
    assert_eq!(
        error.parameter.as_ref().map(ParameterName::as_str),
        Some("extra"),
        "the error names the offending argument",
    );
    assert!(
        error.to_string().contains("demo.combine"),
        "the message names the action, got {error}",
    );
}

#[test]
fn a_missing_argument_is_rejected() {
    let action = test_fixtures::combine_action();
    let supplied = IndexMap::from([(
        ParameterName::try_new("left").expect("parameter"),
        integer(1),
    )]);

    let error = ResolvedInvocation::try_new(
        InvocationSite::Let(0),
        action,
        &supplied,
        Some(let_result()),
    )
    .expect_err("a missing argument is refused");

    assert_eq!(
        error.kind,
        InvocationErrorKind::MissingParameter,
        "the error distinguishes arity from type shape",
    );
    assert_eq!(
        error.parameter.as_ref().map(ParameterName::as_str),
        Some("right"),
        "the error names the unfilled parameter",
    );
}

#[test]
fn a_record_for_a_generic_parameter_is_rejected() {
    let record = ArgumentValue::record(vec![RecordField::new(
        FieldName::try_new("id").expect("field"),
        PlanValue::from(PlanLiteral::Integer(1)),
    )])
    .expect("distinct fields");
    let supplied = IndexMap::from([(ParameterName::try_new("value").expect("parameter"), record)]);

    let error = ResolvedInvocation::try_new(
        InvocationSite::Let(0),
        action_with("Vec<u8>"),
        &supplied,
        Some(let_result()),
    )
    .expect_err("a record needs a path type");

    assert!(
        matches!(
            error.kind,
            InvocationErrorKind::UnsupportedRecordType { .. }
        ),
        "the error is a type-shape error, got {:?}",
        error.kind,
    );
    assert!(
        error.to_string().contains("Vec<u8>"),
        "the message names the declared type, got {error}",
    );
}

#[test]
fn a_record_for_a_shared_path_parameter_is_accepted() {
    let record = ArgumentValue::record(vec![RecordField::new(
        FieldName::try_new("id").expect("field"),
        PlanValue::from(PlanLiteral::Integer(1)),
    )])
    .expect("distinct fields");
    let supplied = IndexMap::from([(ParameterName::try_new("value").expect("parameter"), record)]);

    let invocation = ResolvedInvocation::try_new(
        InvocationSite::Let(0),
        action_with("&Config"),
        &supplied,
        Some(let_result()),
    )
    .expect("a path type accepts a record");
    assert_eq!(
        invocation.arguments().len(),
        1,
        "the record argument fills its parameter",
    );
}

#[test]
fn a_let_invocation_requires_a_result_binding() {
    let supplied = IndexMap::from([(
        ParameterName::try_new("value").expect("parameter"),
        binding("x"),
    )]);
    let error =
        ResolvedInvocation::try_new(InvocationSite::Let(0), action_with("&u8"), &supplied, None)
            .expect_err("a let site without a result is refused");

    assert_eq!(
        error.kind,
        InvocationErrorKind::MissingLetResult,
        "the error is the let-result invariant, got {:?}",
        error.kind,
    );
    assert_eq!(
        error.parameter, None,
        "the missing result names no parameter",
    );
    assert!(
        error.to_string().contains("demo.call"),
        "the message names the action, got {error}",
    );
    assert!(
        ResolvedInvocation::try_new(InvocationSite::Do(0), action_with("&u8"), &supplied, None,)
            .is_ok(),
        "a do site may still omit a result",
    );
}

#[test]
fn an_invocation_records_its_site_mode_and_result() {
    let supplied = IndexMap::from([(
        ParameterName::try_new("value").expect("parameter"),
        binding("x"),
    )]);
    let result = BindingId::source("once").expect("legal binding");
    let invocation = ResolvedInvocation::try_new(
        InvocationSite::Let(0),
        action_with("&u8"),
        &supplied,
        Some(result.clone()),
    )
    .expect("complete arguments");

    assert_eq!(
        invocation.site(),
        InvocationSite::Let(0),
        "the site is recorded"
    );
    assert_eq!(
        invocation.mode(),
        InvocationMode::Call,
        "the mode is a plain call"
    );
    assert_eq!(
        invocation.result(),
        Some(&result),
        "the result binding is recorded",
    );
    assert_eq!(
        invocation.site().section(),
        PlanSection::Let,
        "a let site belongs to the let section",
    );
    assert_eq!(
        InvocationSite::Do(2).section(),
        PlanSection::Do,
        "a do site belongs to the do section",
    );
}

#[test]
fn a_view_borrows_the_same_values() {
    let supplied = IndexMap::from([(
        ParameterName::try_new("value").expect("parameter"),
        binding("x"),
    )]);
    let invocation =
        ResolvedInvocation::try_new(InvocationSite::Do(1), action_with("&u8"), &supplied, None)
            .expect("complete arguments");

    let view = invocation.view();
    assert_eq!(
        view.site(),
        InvocationSite::Do(1),
        "the view keeps the site"
    );
    assert_eq!(view.mode(), InvocationMode::Call, "the view keeps the mode");
    assert_eq!(view.result(), None, "the view keeps the absent result");
    assert_eq!(
        view.arguments().len(),
        1,
        "the view keeps the argument list",
    );
}

#[test]
fn an_argument_path_renders_parameter_fields_and_elements() {
    let path = ArgumentPath::new(
        ParameterName::try_new("config").expect("parameter"),
        vec![
            ArgumentSegment::Element(0),
            ArgumentSegment::Field(&FieldName::try_new("id").expect("field")),
        ],
    );

    assert_eq!(
        path.to_string(),
        "config[0].id",
        "a path names the parameter and each step below it",
    );
    assert_eq!(
        path.parameter().as_str(),
        "config",
        "the root parameter is retained",
    );
}

#[rstest]
#[case::field(ArgumentSegment::Field(&FieldName::try_new("id").expect("field")), "id")]
#[case::element(ArgumentSegment::Element(3), "[3]")]
fn an_argument_segment_renders_its_step(
    #[case] segment: ArgumentSegment<'_>,
    #[case] expected: &str,
) {
    assert_eq!(
        segment.to_string(),
        expected,
        "each segment renders its own step",
    );
}

#[test]
fn a_record_target_checks_the_declared_type_for_each_parameter() {
    let action = ResolvedAction::try_new(
        CanonicalActionName::new("demo.records").expect("a canonical action name"),
        vec![
            ActionParameter::new(
                ParameterName::try_new("config").expect("a parameter name"),
                RustType::try_new("&Config").expect("a valid type"),
            ),
            ActionParameter::new(
                ParameterName::try_new("values").expect("a parameter name"),
                RustType::try_new("Vec<u8>").expect("a valid type"),
            ),
        ],
        RustType::try_new("()").expect("the unit type"),
    )
    .expect("distinct parameter names");
    let record = ArgumentValue::record(vec![RecordField::new(
        FieldName::try_new("id").expect("a field name"),
        PlanValue::from(PlanLiteral::Integer(1)),
    )])
    .expect("distinct field names");

    let accepted = IndexMap::from([
        (
            ParameterName::try_new("config").expect("a parameter name"),
            record.clone(),
        ),
        (
            ParameterName::try_new("values").expect("a parameter name"),
            ArgumentValue::value(PlanValue::List(Vec::new())),
        ),
    ]);
    assert!(
        ResolvedInvocation::try_new(InvocationSite::Do(0), action.clone(), &accepted, None).is_ok(),
        "a path parameter accepts a record while a generic parameter accepts a list",
    );

    let refused = IndexMap::from([
        (
            ParameterName::try_new("config").expect("a parameter name"),
            ArgumentValue::value(PlanValue::List(Vec::new())),
        ),
        (
            ParameterName::try_new("values").expect("a parameter name"),
            record,
        ),
    ]);
    let error = ResolvedInvocation::try_new(InvocationSite::Do(0), action, &refused, None)
        .expect_err("a generic parameter rejects a record target");
    assert!(
        matches!(
            error.kind,
            super::InvocationErrorKind::UnsupportedRecordType { .. }
        ),
        "the refusal must be a record-target type-shape error, got {:?}",
        error.kind
    );
}
