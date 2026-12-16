//! Tests for resolved action signatures and their derived passing modes.

use rstest::rstest;

use super::{ActionError, ActionParameter, ParameterName, PassingMode, ResolvedAction, RustType};
use crate::canonical_action_name::CanonicalActionName;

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

#[rstest]
#[case::value("u8", PassingMode::Move)]
#[case::shared("&u8", PassingMode::SharedBorrow)]
#[case::static_shared("&'static str", PassingMode::SharedBorrow)]
#[case::mutable("&mut u8", PassingMode::MutableBorrow)]
#[case::boxed_mutable("Box<&mut u8>", PassingMode::Move)]
#[case::optional_shared("Option<&u8>", PassingMode::Move)]
#[case::array("[u8; 4]", PassingMode::Move)]
#[case::slice("&[u8]", PassingMode::SharedBorrow)]
#[case::mutable_slice("&mut [u8]", PassingMode::MutableBorrow)]
#[case::unit("()", PassingMode::Move)]
fn the_declared_type_decides_the_passing_mode(
    #[case] declared: &str,
    #[case] expected: PassingMode,
) {
    let parameter = ActionParameter::new(
        ParameterName::try_new("value").expect("parameter"),
        RustType::try_new(declared).expect("a parsed type"),
    );
    assert_eq!(
        parameter.passing_mode(),
        expected,
        "the declared type '{declared}' implies {expected:?}",
    );
}

#[rstest]
#[case::plain("Config", true)]
#[case::module_path("crate::config::Config", true)]
#[case::one_reference("&Config", true)]
#[case::mutable_reference("&mut Config", true)]
#[case::generic("Vec<u8>", false)]
#[case::boxed("Box<Config>", false)]
#[case::nested_reference("&Option<&u8>", false)]
#[case::tuple("(u8, u8)", false)]
fn only_a_plain_path_type_accepts_a_record(#[case] declared: &str, #[case] expected: bool) {
    let parameter = ActionParameter::new(
        ParameterName::try_new("value").expect("parameter"),
        RustType::try_new(declared).expect("a parsed type"),
    );
    assert_eq!(
        parameter.accepts_record(),
        expected,
        "'{declared}' must {} accept a record argument",
        if expected { "" } else { "not" },
    );
}

#[test]
fn a_repeated_parameter_is_rejected() {
    let parameter = || {
        ActionParameter::new(
            ParameterName::try_new("value").expect("parameter"),
            RustType::try_new("u8").expect("type"),
        )
    };

    let error = ResolvedAction::try_new(
        CanonicalActionName::new("demo.call").expect("canonical"),
        vec![parameter(), parameter()],
        RustType::try_new("()").expect("unit"),
    )
    .expect_err("repeated parameters are refused");

    assert!(
        matches!(error, ActionError::DuplicateParameter { .. }),
        "the error must be DuplicateParameter, got {error:?}",
    );
    assert!(
        error.to_string().contains("demo.call"),
        "the message names the action, got {error}",
    );
}

#[test]
fn identical_signatures_agree() {
    assert!(
        action_with("&u8").same_signature(&action_with("& u8")),
        "canonical type text makes equivalent signatures agree",
    );
}

#[test]
fn a_different_parameter_type_disagrees() {
    assert!(
        !action_with("&u8").same_signature(&action_with("&mut u8")),
        "a changed parameter type is a different signature",
    );
}

#[test]
fn a_different_action_disagrees() {
    let other = ResolvedAction::try_new(
        CanonicalActionName::new("demo.other").expect("canonical"),
        action_with("&u8").parameters().to_vec(),
        RustType::try_new("()").expect("unit"),
    )
    .expect("distinct parameters");

    assert!(
        !action_with("&u8").same_signature(&other),
        "different actions never share a signature",
    );
}
