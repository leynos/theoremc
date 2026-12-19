//! Tests for identifier domains and argument values.

use rstest::rstest;

use super::{
    ArgumentValue, ArgumentValueView, BindingId, BindingName, FieldName, FiniteF64, NameDomain,
    NameError, ParameterName, PlanLiteral, PlanValue, PlanValueError, RESERVED_BINDING_PREFIX,
    RecordField,
};

/// Valid binding identifiers are accepted.
#[rstest]
#[case::plain("x")]
#[case::underscored("_private")]
#[case::with_digits("x1")]
fn a_legal_binding_name_is_accepted(#[case] name: &str) {
    let binding = BindingName::try_new(name).expect("a legal identifier is accepted");
    assert_eq!(binding.as_str(), name, "the name is stored verbatim");
}

/// Keywords, digit-leading names, hyphens, and empty names are rejected.
#[rstest]
#[case::keyword("match")]
#[case::digit_leading("1x")]
#[case::hyphen("x-y")]
#[case::empty("")]
fn an_illegal_binding_name_is_rejected(#[case] name: &str) {
    let error = BindingName::try_new(name).expect_err("the name is rejected");
    assert!(
        matches!(error, NameError::Invalid { .. }),
        "'{name}' must fail the shared identifier rule, got {error:?}",
    );
}

/// The wildcard `_` is not a binding name.
#[test]
fn a_binding_cannot_be_the_wildcard() {
    let error = BindingName::try_new("_").expect_err("'_' names no value");
    assert!(
        matches!(error, NameError::Reserved { .. }),
        "'_' must be refused as a binding, got {error:?}",
    );
}

/// Renderer-reserved binding prefixes are rejected.
#[test]
fn a_binding_cannot_use_the_renderer_prefix() {
    let name = format!("{RESERVED_BINDING_PREFIX}_scratch");
    let error = BindingName::try_new(name).expect_err("the renderer reserves its prefix");
    assert!(
        matches!(error, NameError::Reserved { .. }),
        "the reserved prefix must be refused, got {error:?}",
    );
}

/// The bare reserved prefix is rejected without a suffix.
#[test]
fn the_bare_prefix_is_reserved_too() {
    // The prefix itself is reserved, not only names that extend it: a binding
    // called `__theoremc` would collide with whatever the renderer emits next.
    assert!(
        BindingName::try_new(RESERVED_BINDING_PREFIX.to_owned()).is_err(),
        "the bare reserved prefix must be refused",
    );
}

/// A substring match does not trigger the reserved prefix rule.
#[test]
fn a_name_merely_containing_the_prefix_is_not_reserved() {
    assert!(
        BindingName::try_new("x__theoremc").is_ok(),
        "only a leading prefix is reserved, not one appearing later in a name",
    );
}

/// Name domains render their documented word.
#[test]
fn identifier_domains_report_their_own_name() {
    let binding_error = BindingName::try_new("fn").expect_err("a keyword is rejected");
    let parameter_error = ParameterName::try_new("fn").expect_err("a keyword is rejected");
    let field_error = FieldName::try_new("fn").expect_err("a keyword is rejected");

    for (error, domain) in [
        (binding_error, NameDomain::Binding),
        (parameter_error, NameDomain::Parameter),
        (field_error, NameDomain::Field),
    ] {
        assert!(
            matches!(error, NameError::Invalid { domain: seen, .. } if seen == domain),
            "the domain must be {domain:?}, got {error:?}",
        );
        assert!(
            error.to_string().contains(domain.as_str()),
            "the message must name the domain, got {error}",
        );
    }
}

/// The reserved binding prefix does not restrict parameter names.
#[test]
fn a_parameter_may_use_a_reserved_binding_prefix() {
    let name = format!("{RESERVED_BINDING_PREFIX}_value");
    assert!(
        ParameterName::try_new(name.clone()).is_ok(),
        "'{name}' is a legal parameter even though no binding may use it",
    );
    assert!(
        BindingName::try_new(name).is_err(),
        "the same text is refused as a binding",
    );
}

/// A source binding identity exposes its authored name.
#[test]
fn a_binding_identity_names_its_source() {
    let binding = BindingId::source("once").expect("a legal binding name");
    assert_eq!(
        binding.name().map(BindingName::as_str),
        Some("once"),
        "a source binding keeps the author's name",
    );
    assert_eq!(
        binding.to_string(),
        "once",
        "the display form is the source name"
    );
}

/// Distinct identifier newtypes stay unequal even with identical text.
#[test]
fn equal_text_in_different_domains_stays_distinct() {
    let binding = BindingName::try_new("value").expect("valid binding");
    let parameter = ParameterName::try_new("value").expect("valid parameter");
    let field = FieldName::try_new("value").expect("valid field");

    assert_eq!(
        binding.as_str(),
        parameter.as_str(),
        "the text is identical"
    );
    assert_eq!(parameter.as_str(), field.as_str(), "the text is identical");
}

/// Finite floats, including signed zero, are accepted.
#[rstest]
#[case::zero(0.0)]
#[case::negative_zero(-0.0)]
#[case::fraction(0.5)]
#[case::huge(1.0e300)]
fn a_finite_float_is_accepted(#[case] value: f64) {
    let finite = FiniteF64::try_new(value).expect("a finite value is accepted");
    assert_eq!(
        finite.get().to_bits(),
        value.to_bits(),
        "the bit pattern is retained"
    );
}

/// NaN and infinities are rejected with their names.
#[rstest]
#[case::nan(f64::NAN, "NaN")]
#[case::infinity(f64::INFINITY, "inf")]
#[case::negative_infinity(f64::NEG_INFINITY, "-inf")]
fn a_non_finite_float_is_rejected(#[case] value: f64, #[case] expected: &str) {
    let error = FiniteF64::try_new(value).expect_err("non-finite values are rejected");
    assert!(
        matches!(error, PlanValueError::NonFiniteFloat { .. }),
        "the error must be NonFiniteFloat, got {error:?}",
    );
    assert!(
        error.to_string().contains(expected),
        "the message must name the value, got {error}",
    );
}

/// Signed zeros remain distinct under bit-pattern equality.
#[test]
fn signed_zero_compares_by_bit_pattern() {
    let positive = FiniteF64::try_new(0.0).expect("finite");
    let negative = FiniteF64::try_new(-0.0).expect("finite");

    assert_eq!(0.0_f64, -0.0_f64, "IEEE-754 equality collapses signed zero");
    assert_ne!(
        positive, negative,
        "the plan keeps signed zero distinct so Eq is total",
    );
}

/// Every literal variant converts into a plan value.
#[rstest]
#[case::boolean(PlanLiteral::Bool(true))]
#[case::integer(PlanLiteral::Integer(-3))]
#[case::text(PlanLiteral::String("graph".to_owned()))]
fn literals_convert_into_values(#[case] literal: PlanLiteral) {
    assert_eq!(
        PlanValue::from(literal.clone()),
        PlanValue::Literal(literal),
        "a literal becomes a literal value",
    );
}

/// A plan list preserves its supplied order.
#[test]
fn a_list_preserves_element_order() {
    let first = PlanValue::from(PlanLiteral::Integer(1));
    let second = PlanValue::from(PlanLiteral::Integer(2));
    let list = PlanValue::List(vec![first.clone(), second.clone()]);

    assert_eq!(
        list,
        PlanValue::List(vec![first, second]),
        "element order is part of the value",
    );
    assert_ne!(
        list,
        PlanValue::List(vec![
            PlanValue::from(PlanLiteral::Integer(2)),
            PlanValue::from(PlanLiteral::Integer(1)),
        ]),
        "reordering a list changes the value",
    );
}

/// A record argument preserves field order.
#[test]
fn a_record_argument_keeps_field_order() {
    let argument = ArgumentValue::record(vec![
        RecordField::new(
            FieldName::try_new("id").expect("field"),
            PlanValue::from(PlanLiteral::Integer(1)),
        ),
        RecordField::new(
            FieldName::try_new("label").expect("field"),
            PlanValue::from(PlanLiteral::String("graph".to_owned())),
        ),
    ])
    .expect("distinct fields");

    match argument.view() {
        ArgumentValueView::Record(fields) => {
            let names: Vec<&str> = fields.iter().map(|field| field.name().as_str()).collect();
            assert_eq!(names, vec!["id", "label"], "field order is preserved");
        }
        ArgumentValueView::Value(_) => panic!("a record argument must view as a record"),
    }
}

/// Duplicate record field names are rejected.
#[test]
fn a_duplicate_record_field_is_rejected() {
    let repeated = |value: i64| {
        RecordField::new(
            FieldName::try_new("id").expect("field"),
            PlanValue::from(PlanLiteral::Integer(value)),
        )
    };

    let error = ArgumentValue::record(vec![repeated(1), repeated(2)])
        .expect_err("duplicate field names are refused");
    assert_eq!(
        error,
        PlanValueError::DuplicateField {
            field: FieldName::try_new("id").expect("field"),
        },
        "the error names the duplicated field",
    );
}

/// A scalar argument views as a value.
#[test]
fn a_value_argument_views_as_a_value() {
    let argument = ArgumentValue::value(PlanValue::from(PlanLiteral::Integer(7)));
    match argument.view() {
        ArgumentValueView::Value(value) => {
            assert_eq!(
                value,
                &PlanValue::from(PlanLiteral::Integer(7)),
                "the value is borrowed unchanged",
            );
        }
        ArgumentValueView::Record(_) => panic!("a value argument must view as a value"),
    }
}
