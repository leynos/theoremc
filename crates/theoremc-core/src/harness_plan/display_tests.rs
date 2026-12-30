//! Tests for every display form the plan exposes to diagnostics.
//!
//! Each rendered form is a contract: an error message quotes it, a snapshot
//! records it, or a renderer recognizes it. These cases pin the exact spelling
//! so a later change to a `Display` impl fails here rather than silently
//! altering every diagnostic that embeds it.

use rstest::rstest;

use super::test_fixtures_infallible as test_fixtures;
use super::{
    ActionParameter, ArgumentValue, BindingId, BindingName, FieldName, FiniteF64, InvocationMode,
    NameDomain, NameError, ObligationId, ParameterName, PassingMode, PlanLiteral, PlanSection,
    PlanValue, Predicate, Rationale, RustExpression, RustType, TheoremIdentity, TheoremPath,
};

/// Each name domain renders its documented word.
#[rstest]
#[case::binding("binding")]
#[case::parameter("parameter")]
#[case::field("field")]
fn a_name_domain_renders_its_own_word(#[case] expected: &str) {
    let domain = match expected {
        "binding" => NameDomain::Binding,
        "parameter" => NameDomain::Parameter,
        _ => NameDomain::Field,
    };
    assert_eq!(
        domain.to_string(),
        expected,
        "a name domain must render the word its diagnostics use",
    );
}

/// Identifier newtypes render their stored name.
#[test]
fn identifier_newtypes_render_their_name() {
    assert_eq!(
        BindingName::try_new("once")
            .expect("legal binding")
            .to_string(),
        "once",
        "a binding name renders verbatim",
    );
    assert_eq!(
        ParameterName::try_new("value")
            .expect("legal parameter")
            .to_string(),
        "value",
        "a parameter name renders verbatim",
    );
    assert_eq!(
        FieldName::try_new("id").expect("legal field").to_string(),
        "id",
        "a field name renders verbatim",
    );
}

/// A source binding identity renders its authored name.
#[test]
fn a_binding_identity_renders_its_source_name() {
    let binding = BindingId::source("twice").expect("legal binding");
    assert_eq!(
        binding.to_string(),
        "twice",
        "a source binding renders as the author's name",
    );
}

/// A theorem path renders its normalized relative form.
#[test]
fn a_theorem_path_renders_its_normalized_form() {
    let path = TheoremPath::try_new(r"theorems\nested\proof.theorem").expect("relative path");
    assert_eq!(
        path.to_string(),
        "theorems/nested/proof.theorem",
        "the display form uses the normalized separators",
    );
}

/// A theorem identity renders its canonical key.
#[test]
fn a_theorem_identity_renders_its_key() {
    let identity = test_fixtures::theorem_identity();
    assert_eq!(
        identity.to_string(),
        "theorems/idempotence.theorem#NormalizeIsIdempotent",
        "the display form is the same key the mangler hashes",
    );
}

/// Each plan section renders its grammar name.
#[rstest]
#[case::forall(PlanSection::Forall, "forall")]
#[case::assume(PlanSection::Assume, "assume")]
#[case::let_section(PlanSection::Let, "let")]
#[case::do_section(PlanSection::Do, "do")]
#[case::prove(PlanSection::Prove, "prove")]
#[case::witness(PlanSection::Witness, "witness")]
fn a_plan_section_renders_its_grammar_name(#[case] section: PlanSection, #[case] expected: &str) {
    assert_eq!(
        section.to_string(),
        expected,
        "every section renders the name its identities use",
    );
}

/// An obligation identity renders section and zero-based position.
#[test]
fn an_obligation_identity_renders_section_and_position() {
    assert_eq!(
        ObligationId::root(PlanSection::Let, 3).to_string(),
        "let[3]",
        "an identity renders as section[position]",
    );
}

/// Each passing mode renders its description.
#[rstest]
#[case::move_mode(PassingMode::Move, "move")]
#[case::shared(PassingMode::SharedBorrow, "shared borrow")]
#[case::mutable(PassingMode::MutableBorrow, "mutable borrow")]
fn a_passing_mode_renders_its_description(#[case] mode: PassingMode, #[case] expected: &str) {
    assert_eq!(
        mode.to_string(),
        expected,
        "a passing mode renders the words its diagnostics use",
    );
}

/// Invocation modes render their descriptions.
#[test]
fn an_invocation_mode_renders_its_description() {
    assert_eq!(
        InvocationMode::Call.to_string(),
        "call",
        "the only invocation mode renders as 'call'",
    );
}

/// A finite float renders its numeric value.
#[test]
fn a_finite_float_renders_its_value() {
    assert_eq!(
        FiniteF64::try_new(1.5).expect("1.5 is finite").to_string(),
        "1.5",
        "a float literal renders its numeric value",
    );
}

/// Rust types and expressions render their author source text.
#[test]
fn rust_text_renders_the_author_source() {
    let ty = RustType::try_new("Vec< u8 >").expect("a valid type");
    let expression = RustExpression::try_new("once==twice").expect("a valid expression");
    assert_eq!(
        ty.to_string(),
        "Vec< u8 >",
        "a type renders the author's trimmed source, not its canonical text",
    );
    assert_eq!(
        expression.to_string(),
        "once==twice",
        "an expression renders the author's trimmed source",
    );
}

/// Predicates and rationales render their stored text.
#[test]
fn a_predicate_and_rationale_render_their_text() {
    let predicate = Predicate::opaque(RustExpression::try_new("x <= 200").expect("expression"));
    let rationale = Rationale::try_new("keep the domain small").expect("rationale");
    assert_eq!(
        predicate.to_string(),
        "x <= 200",
        "a predicate renders its opaque source",
    );
    assert_eq!(
        rationale.to_string(),
        "keep the domain small",
        "a rationale renders its prose",
    );
}

/// Invocation errors render action, parameter, path, and kind.
#[test]
fn an_invocation_error_renders_action_parameter_path_and_kind() {
    use super::InvocationError;

    let error = InvocationError {
        action: crate::canonical_action_name::CanonicalActionName::new("demo.call")
            .expect("canonical action name"),
        parameter: Some(ParameterName::try_new("value").expect("legal parameter")),
        kind: super::InvocationErrorKind::UnsupportedRecordType {
            declared: "Vec<u8>".to_owned(),
        },
        path: None,
    };
    let rendered = error.to_string();
    for fragment in ["demo.call", "value", "Vec<u8>"] {
        assert!(
            rendered.contains(fragment),
            "an invocation error must mention '{fragment}', got: {rendered}",
        );
    }
}

/// Name errors render their domain and rejection reason.
#[test]
fn a_name_error_renders_its_domain_and_reason() {
    let error = NameError::Invalid {
        domain: NameDomain::Binding,
        name: "fn".to_owned(),
        reason: "a keyword is not an identifier".to_owned(),
    };
    let rendered = error.to_string();
    assert!(
        rendered.contains("binding") && rendered.contains("fn"),
        "a name error names the domain and the offending identifier, got: {rendered}",
    );
}

/// A record field borrows its name and value.
#[test]
fn a_record_field_borrows_its_parts() {
    use super::RecordField;
    let field = RecordField::new(
        FieldName::try_new("id").expect("legal field"),
        PlanValue::from(PlanLiteral::Integer(7)),
    );
    assert_eq!(
        field.value(),
        &PlanValue::from(PlanLiteral::Integer(7)),
        "a record field lends its value unchanged",
    );
    assert_eq!(
        ArgumentValue::value(field.value().clone()).view(),
        super::ArgumentValueView::Value(field.value()),
        "an argument built from the field's value views that value",
    );
}

/// An action parameter lends its declared Rust type.
#[test]
fn an_action_parameter_lends_its_declared_type() {
    let parameter = ActionParameter::new(
        ParameterName::try_new("value").expect("legal parameter"),
        RustType::try_new("&u8").expect("a valid type"),
    );
    assert_eq!(
        parameter.declared().canonical(),
        RustType::try_new("&u8").expect("a valid type").canonical(),
        "a parameter's declared type keeps its canonical text",
    );
    assert_eq!(
        parameter.name().as_str(),
        "value",
        "a parameter keeps its name",
    );
}

/// A theorem name renders its validated text verbatim.
#[test]
fn a_theorem_name_renders_verbatim() {
    use crate::schema::TheoremName;
    let name = TheoremName::new("Claim".to_owned()).expect("a valid theorem name");
    let identity = TheoremIdentity::new(
        TheoremPath::try_new("proof.theorem").expect("relative path"),
        name,
    );
    assert_eq!(
        identity.name().to_string(),
        "Claim",
        "a theorem name renders verbatim inside its identity",
    );
}

/// Evidence accessors report vacuity policy and Kani configuration.
#[test]
fn evidence_accessors_report_their_policy() {
    use super::{EvidencePlan, KaniEvidencePlan, VacuityPolicy};
    use crate::schema::KaniExpectation;
    use std::num::NonZeroU32;

    let unwind = NonZeroU32::new(5).expect("five is non-zero");
    let kani = KaniEvidencePlan::new(unwind, KaniExpectation::Failure);
    assert_eq!(kani.unwind().get(), 5, "the unwind bound round-trips");
    assert_eq!(
        kani.expectation(),
        KaniExpectation::Failure,
        "the expected outcome round-trips",
    );

    let strict = EvidencePlan::new(VacuityPolicy::RequireWitness, Some(kani));
    assert_eq!(
        strict.vacuity(),
        &VacuityPolicy::RequireWitness,
        "the strict policy round-trips",
    );
    assert!(
        strict.kani().is_some(),
        "configured Kani evidence round-trips",
    );
    assert_eq!(
        EvidencePlan::new(VacuityPolicy::RequireWitness, None).kani(),
        None,
        "an absent backend configuration is reported as absent",
    );
}
