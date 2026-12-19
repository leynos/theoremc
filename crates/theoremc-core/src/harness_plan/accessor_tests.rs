//! Tests for accessors, conversions, and fixture wrappers that the display
//! forms and plan construction rely on.
//!
//! These cases pin the read-only accessor surfaces and the fixture error
//! conversions, so a refactor that drops a getter or loses an error message
//! fails here rather than only in a downstream diagnostic.

use super::test_fixtures_infallible as test_fixtures;
use super::{
    ArgumentValueView, BindingId, PlanValue, Predicate, Rationale, RustExpression, RustType,
    TheoremPath,
};

/// A rationale lends its stored text as a string slice.
#[test]
fn a_rationale_is_reachable_as_a_str() {
    let rationale = Rationale::try_new("documented").expect("rationale");
    let borrowed: &str = rationale.as_ref();
    assert_eq!(
        borrowed, "documented",
        "a rationale lends its text as a str"
    );
}

/// Canonical type and expression text supports equality and consistent hashing.
#[test]
fn canonical_text_is_reachable_for_equality_and_hashing() {
    use std::collections::hash_map::DefaultHasher;
    use std::hash::{Hash, Hasher};

    /// Hashes `value` with a fresh `DefaultHasher` so equal values compare as
    /// independent digests.
    fn hash_of<T: Hash>(value: &T) -> u64 {
        let mut hasher = DefaultHasher::new();
        value.hash(&mut hasher);
        hasher.finish()
    }

    let loose = RustType::try_new("Vec < u8 >").expect("a valid type");
    let tight = RustType::try_new("Vec<u8>").expect("a valid type");
    assert_eq!(
        loose.canonical(),
        tight.canonical(),
        "equivalent types share canonical text",
    );
    assert_eq!(
        hash_of(&loose),
        hash_of(&tight),
        "equal types hash equally, so they can key a map",
    );

    let spaced = RustExpression::try_new("once == twice").expect("a valid expression");
    let packed = RustExpression::try_new("once==twice").expect("a valid expression");
    assert_eq!(
        spaced.canonical(),
        packed.canonical(),
        "equivalent expressions share canonical text",
    );
    assert_eq!(
        spaced.source(),
        "once == twice",
        "the author's source survives alongside the canonical text",
    );
    assert_eq!(
        hash_of(&spaced),
        hash_of(&packed),
        "equal expressions hash equally",
    );
}

/// A predicate borrows the Rust expression it wraps.
#[test]
fn a_predicate_lends_its_expression() {
    let expression = RustExpression::try_new("x > 0").expect("a valid expression");
    let predicate = Predicate::opaque(expression.clone());
    assert_eq!(
        predicate.expression(),
        &expression,
        "a predicate lends the expression it wraps",
    );
}

/// A resolved action exposes its name, parameters, and return type.
#[test]
fn action_accessors_report_their_signature() {
    let action = test_fixtures::normalize_action();
    assert_eq!(
        action.name().as_str(),
        "demo.normalize",
        "the action name round-trips",
    );
    assert_eq!(
        action.parameters().len(),
        1,
        "the declared parameter list round-trips",
    );
    assert_eq!(
        action.returns().source(),
        "u8",
        "the declared return type round-trips",
    );
}

/// Fixture error conversions preserve the source diagnostic message.
#[test]
fn every_fixture_error_converts_without_losing_its_message() {
    use super::test_fixtures::FixtureError;

    // Each conversion forwards the source error's own message, so a broken
    // fixture reports why rather than only that something failed.
    let invalid_name = crate::canonical_action_name::CanonicalActionName::new("not-canonical")
        .expect_err("a single segment is not canonical");
    let converted = FixtureError::from(invalid_name);
    assert!(
        converted.to_string().contains("not-canonical"),
        "a converted error keeps the source message, got: {converted}",
    );

    let bad_path = TheoremPath::try_new("/absolute").expect_err("absolute paths are refused");
    assert!(
        FixtureError::from(bad_path)
            .to_string()
            .contains("absolute"),
        "a path error keeps its message",
    );
}

/// Fixture wrappers build record and binding arguments with their intended shapes.
#[test]
fn the_record_and_binding_fixture_wrappers_build_their_arguments() {
    let record = test_fixtures::record_argument();
    assert!(
        matches!(record.view(), ArgumentValueView::Record(_)),
        "the fixture record argument views as a record",
    );

    let binding = test_fixtures::binding_argument("once");
    assert_eq!(
        binding.view(),
        ArgumentValueView::Value(&PlanValue::Binding(
            BindingId::source("once").expect("legal binding"),
        )),
        "the fixture binding argument refers to the named binding",
    );
}
