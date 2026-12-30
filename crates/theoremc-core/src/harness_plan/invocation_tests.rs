//! Tests for invocation construction: ordering, arity, and recorded sites.

use indexmap::IndexMap;

use super::test_fixtures_infallible as test_fixtures;
use super::{
    ActionParameter, ArgumentValue, BindingId, FieldName, InvocationErrorKind, InvocationMode,
    InvocationSite, ParameterName, PlanLiteral, PlanValue, RecordField, ResolvedAction,
    ResolvedInvocation, RustType,
};
use crate::canonical_action_name::CanonicalActionName;
use crate::harness_plan::PlanSection;

/// Builds a one-parameter action with the given declared type.
pub(super) fn action_with(declared: &str) -> ResolvedAction {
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
pub(super) fn binding(name: &str) -> ArgumentValue {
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

/// Arguments are reordered to the signature's declared parameter order.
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

/// An argument naming an undeclared parameter is rejected with its name.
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

/// A declared parameter with no supplied argument is rejected.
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

/// A record target for a generic parameter is refused as a type-shape error.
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

/// A shared path parameter accepts a record argument.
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

/// A standalone let invocation without a result binding is rejected.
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

/// An invocation records its site, call mode, and result.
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
