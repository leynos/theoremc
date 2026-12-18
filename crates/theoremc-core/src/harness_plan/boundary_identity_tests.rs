//! Identity-projection boundary checks for the harness plan.
//!
//! Backend markers are forbidden in generated and structural identity fields,
//! while authored Rust source text stays outside that projection. These tests
//! use the plan model directly; `boundary_tests` owns the source-level checks.

use std::collections::BTreeSet;

use super::test_fixtures_infallible as test_fixtures;
use super::{
    ArgumentValue, ArgumentValueView, BindingId, HarnessPlan, Operation, OperationView, PlanValue,
    Predicate, Rationale, RecordField, RustExpression, RustType, TheoremIdentity, TheoremPath,
};
use crate::schema::TheoremName;

/// Backend markers forbidden in generated or structural identity fields.
const BACKEND_MARKERS: [&str; 4] = ["__theoremc", "kani", "proc_macro2", "theoremc_macros"];

/// Structural identity fields of a plan, excluding author Rust source text.
#[derive(Debug, PartialEq, Eq)]
struct IdentityProjection {
    /// Theorem identity key.
    theorem_key: String,
    /// Generated obligation identities in operation order.
    obligation_ids: Vec<String>,
    /// Source binding names referenced or defined by operations.
    binding_names: BTreeSet<String>,
}

/// Projects only structural identity fields, excluding Rust text.
fn identity_projection(plan: &HarnessPlan) -> IdentityProjection {
    let mut obligation_ids = Vec::new();
    let mut binding_names = BTreeSet::new();
    for operation in plan.operations() {
        let view = operation.view();
        obligation_ids.push(view.id().to_string());
        match view {
            OperationView::Symbolic { binding, .. } => {
                binding_names.insert(binding.to_string());
            }
            OperationView::Invoke { invocation, .. } => {
                if let Some(result) = invocation.result() {
                    binding_names.insert(result.to_string());
                }
                for argument in invocation.arguments() {
                    collect_argument_bindings(argument.value(), &mut binding_names);
                }
            }
            OperationView::Assume { .. }
            | OperationView::Assert { .. }
            | OperationView::Cover { .. } => {}
        }
    }
    IdentityProjection {
        theorem_key: plan.theorem().key(),
        obligation_ids,
        binding_names,
    }
}

/// Collects binding names from one argument value without reading Rust text.
fn collect_argument_bindings(value: &ArgumentValue, bindings: &mut BTreeSet<String>) {
    match value.view() {
        ArgumentValueView::Value(plan_value) => collect_value_bindings(plan_value, bindings),
        ArgumentValueView::Record(fields) => {
            for field in fields {
                collect_record_bindings(field, bindings);
            }
        }
    }
}

/// Collects binding names from a record field's value.
fn collect_record_bindings(field: &RecordField, bindings: &mut BTreeSet<String>) {
    collect_value_bindings(field.value(), bindings);
}

/// Collects binding names from a plan value, ignoring literals.
fn collect_value_bindings(value: &PlanValue, bindings: &mut BTreeSet<String>) {
    match value {
        PlanValue::Literal(_) => {}
        PlanValue::Binding(binding) => {
            bindings.insert(binding.to_string());
        }
        PlanValue::List(elements) => {
            for element in elements {
                collect_value_bindings(element, bindings);
            }
        }
    }
}

/// Returns projected fields that contain a forbidden backend marker.
fn marker_findings(projection: &IdentityProjection) -> Vec<String> {
    let mut fields = vec![format!("theorem:{}", projection.theorem_key)];
    fields.extend(
        projection
            .obligation_ids
            .iter()
            .map(|id| format!("obligation:{id}")),
    );
    fields.extend(
        projection
            .binding_names
            .iter()
            .map(|name| format!("binding:{name}")),
    );
    fields
        .into_iter()
        .filter(|field| BACKEND_MARKERS.iter().any(|marker| field.contains(marker)))
        .collect()
}

/// Backend-looking authored Rust text stays out of the identity projection.
#[test]
fn authored_text_may_resemble_generated_identifiers() {
    let authored = "label == \"kani::__theoremc__x\"";
    let predicate = Predicate::opaque(
        RustExpression::try_new(authored).expect("a comparison with a string literal"),
    );
    let plan = HarnessPlan::try_new(
        test_fixtures::theorem_identity(),
        test_fixtures::provenance(),
        test_fixtures::vacuous_evidence(),
        vec![Operation::assume(
            0,
            predicate,
            Rationale::try_new("authored text may resemble backend syntax").expect("rationale"),
        )],
    )
    .expect("an assumption with a valid opaque predicate is accepted");
    let projection = identity_projection(&plan);
    assert!(
        marker_findings(&projection).is_empty(),
        "backend markers in authored Rust text must not enter the structural projection"
    );
    assert!(
        !projection
            .obligation_ids
            .iter()
            .chain(projection.binding_names.iter())
            .any(|field| field.contains("kani::__theoremc__x")),
        "source text must not be projected into identity fields"
    );
    let assumed = plan
        .operations()
        .first()
        .and_then(|operation| match operation.view() {
            OperationView::Assume {
                predicate: assumed, ..
            } => Some(assumed.source()),
            _ => None,
        })
        .expect("the plan contains its assumption");
    assert_eq!(assumed, authored, "authored source is retained verbatim");
}

/// A backend marker in a structural identity field is reported.
#[test]
fn a_contaminated_structural_identity_is_rejected() {
    let contaminated_path =
        TheoremPath::try_new("theorems/kani_structural.theorem").expect("a relative path");
    let contaminated_name =
        TheoremName::new("kani_structural".to_owned()).expect("a valid theorem name");
    let plan = HarnessPlan::try_new(
        TheoremIdentity::new(contaminated_path.clone(), contaminated_name),
        test_fixtures::provenance(),
        test_fixtures::vacuous_evidence(),
        vec![
            Operation::symbolic(
                0,
                BindingId::source("kani_binding").expect("a legal binding name"),
                RustType::try_new("u8").expect("a Rust type"),
            ),
            Operation::symbolic(
                1,
                BindingId::source("second_kani_binding").expect("a legal binding name"),
                RustType::try_new("u8").expect("a Rust type"),
            ),
        ],
    )
    .expect("two distinct binding names make a valid plan");
    assert_eq!(
        plan.theorem().path().as_str(),
        "theorems/kani_structural.theorem",
        "the seeded plan must retain the contaminated path"
    );
    let projection = identity_projection(&plan);
    assert!(
        !marker_findings(&projection).is_empty(),
        "a backend marker in a structural identity field must be reported"
    );
}
