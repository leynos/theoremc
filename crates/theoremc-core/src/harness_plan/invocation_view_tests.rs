//! Tests for invocation views and argument paths.

use indexmap::IndexMap;
use rstest::rstest;

use super::invocation_tests::{action_with, binding};
use super::{
    ActionParameter, ArgumentPath, ArgumentSegment, ArgumentValue, FieldName, InvocationMode,
    InvocationSite, ParameterName, PlanLiteral, PlanValue, RecordField, ResolvedAction,
    ResolvedInvocation, RustType,
};
use crate::canonical_action_name::CanonicalActionName;

/// An invocation view borrows the recorded site, mode, result, and arguments.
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

/// An argument path renders the root parameter and each field or element step.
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

/// Argument path segments render field names and element indices.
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

/// Record targets are checked against every declared parameter type.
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
