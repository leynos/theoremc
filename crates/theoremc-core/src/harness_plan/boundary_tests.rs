//! Architectural boundary tests for the harness plan module.
//!
//! `REQ-location` and `REQ-backend-free` say the plan must not depend on the
//! schema's structural model, on a rendering library, or on backend syntax.
//! These are properties of module paths, imports, aliases, and field types, so
//! this file parses every production module source with `syn` instead of
//! matching individual text lines.
//!
//! What these tests establish, and what they do not:
//!
//! - the parser checks every `use` tree, including groups, renames, globs, and
//!   qualified paths, and every path reference in types and expressions;
//! - field types are checked through aliases and local type definitions, and the
//!   local type graph is followed transitively;
//! - seeded contamination controls run the same checker as production, so a
//!   green run is not a checker that matches nothing;
//! - author-written Rust text inside a predicate is not in the identity
//!   projection, because no claim excludes backend-looking authored strings.

use std::collections::BTreeSet;

use super::boundary_parser::{ALLOWED_SCHEMA_ITEMS, BoundaryReport};
use super::test_fixtures_infallible as test_fixtures;
use super::{
    ArgumentValueView, BindingId, HarnessPlan, Operation, OperationView, PlanValue, Predicate,
    Rationale, RecordField, RustExpression, RustType, TheoremIdentity, TheoremPath,
};
use crate::schema::TheoremName;

/// Every source file that makes up the harness plan module.
const MODULE_SOURCES: [(&str, &str); 15] = [
    ("mod.rs", include_str!("mod.rs")),
    ("identity.rs", include_str!("identity.rs")),
    ("names.rs", include_str!("names.rs")),
    ("syntax.rs", include_str!("syntax.rs")),
    ("values.rs", include_str!("values.rs")),
    ("evidence.rs", include_str!("evidence.rs")),
    ("action.rs", include_str!("action.rs")),
    ("invocation.rs", include_str!("invocation.rs")),
    ("invocation_error.rs", include_str!("invocation_error.rs")),
    ("operation.rs", include_str!("operation.rs")),
    ("operation_scan.rs", include_str!("operation_scan.rs")),
    ("operation_view.rs", include_str!("operation_view.rs")),
    ("plan.rs", include_str!("plan.rs")),
    ("kernel.rs", include_str!("kernel.rs")),
    ("test_fixtures.rs", include_str!("test_fixtures.rs")),
];

/// Backend markers forbidden in generated or structural identity fields.
const BACKEND_MARKERS: [&str; 4] = ["__theoremc", "kani", "proc_macro2", "theoremc_macros"];

/// Seeded boundary contaminants: label, source, and expected finding fragment.
const SEEDED_CASES: [(&str, &str, &str); 9] = [
    (
        "quote import",
        "use quote::quote;\nstruct S;\n",
        "forbidden crate 'quote'",
    ),
    (
        "qualified renderer path",
        "fn emit() { let _ = quote::quote! { fn generated() {} }; }\n",
        "forbidden crate 'quote'",
    ),
    (
        "grouped quote import",
        "use quote::{quote, format_ident};\nfn emit() { let _ = quote!(x); }\n",
        "forbidden crate 'quote'",
    ),
    (
        "renamed quote import",
        "use quote::quote as emit_tokens;\nfn emit() { let _ = emit_tokens!(x); }\n",
        "forbidden crate 'quote'",
    ),
    (
        "glob parser import",
        "use proc_macro2::*;\nfn scan() {}\n",
        "forbidden glob import proc_macro2",
    ),
    (
        "schema field",
        "pub struct S { pub doc: crate::schema::TheoremDoc }\n",
        "structural schema type 'TheoremDoc'",
    ),
    (
        "aliased schema field",
        "use crate::schema::TheoremDoc as Doc;\npub struct S { pub doc: Doc }\n",
        "structural schema type 'TheoremDoc'",
    ),
    (
        "module-aliased schema field",
        "use crate::schema as schema_mod;\npub struct S { pub doc: schema_mod::TheoremDoc }\n",
        "structural schema type 'TheoremDoc'",
    ),
    (
        "transitive field type",
        "pub struct Outer { pub inner: Inner }\npub struct Inner { pub doc: crate::schema::TheoremDoc }\n",
        "structural schema type 'TheoremDoc'",
    ),
];

/// The syntactic boundary checks fail on any forbidden crate or schema type.
#[test]
fn production_modules_stay_inside_the_shared_boundary() {
    let report = BoundaryReport::from_sources(&MODULE_SOURCES);
    let crate_violations: Vec<&String> = report
        .findings
        .iter()
        .filter(|finding| finding.contains("forbidden crate"))
        .collect();
    assert!(
        crate_violations.is_empty(),
        "production modules must not import or name a parser, renderer, or backend crate: {crate_violations:?}"
    );
    let schema_violations: Vec<&String> = report
        .findings
        .iter()
        .filter(|finding| finding.contains("structural schema type"))
        .collect();
    assert!(
        schema_violations.is_empty(),
        "production modules must not name a structural schema type, even through a qualified path or alias: {schema_violations:?}"
    );
    let outside: Vec<&String> = report
        .findings
        .iter()
        .filter(|finding| finding.contains("outside the shared leaf allow-list"))
        .collect();
    assert!(
        outside.is_empty(),
        "every schema item must be on the shared leaf allow-list: {outside:?}"
    );
}

/// The production module imports exactly the three allow-listed schema leaves.
#[test]
fn the_schema_allow_list_is_exactly_what_the_plan_uses() {
    let report = BoundaryReport::from_sources(&MODULE_SOURCES);
    assert_eq!(
        report.schema_leaves,
        ALLOWED_SCHEMA_ITEMS
            .iter()
            .map(ToString::to_string)
            .collect::<BTreeSet<_>>(),
        "the production module must use exactly the three allowed schema leaves"
    );
}

/// The real checker rejects seeded contaminants, including transitive fields.
#[test]
fn seeded_boundary_violations_are_rejected_by_the_real_checker() {
    for (label, source, expected) in SEEDED_CASES {
        let report = BoundaryReport::from_sources(&[("seeded.rs", source)]);
        assert!(
            report
                .findings
                .iter()
                .any(|finding| finding.contains(expected)),
            "the checker must reject the seeded {label}; findings: {:?}",
            report.findings
        );
    }
    let transitive = BoundaryReport::from_sources(&[(
        "seeded.rs",
        "pub struct Outer { pub inner: Inner }\npub struct Inner { pub doc: crate::schema::TheoremDoc }\n",
    )]);
    assert!(
        transitive.reachable_types("Outer").contains("Inner"),
        "the transitive field graph must follow Outer to Inner"
    );
    let clean = BoundaryReport::from_sources(&[(
        "clean.rs",
        "use crate::schema::TheoremName;\npub struct S { pub name: TheoremName }\n",
    )]);
    assert!(
        clean.findings.is_empty(),
        "the positive control must be clean: {:?}",
        clean.findings
    );
    assert!(
        !clean.schema_leaves.is_empty(),
        "the positive control must exercise the schema allow-list"
    );
}

/// The plan representation is Send and Sync despite parser crate internals.
#[test]
fn the_plan_can_be_shared_between_threads() {
    // Supplementary evidence only. Pinned proc-macro2 1.0.107 embeds
    // `PhantomData<Rc<()>>` in `ProcMacroAutoTraits` (`src/marker.rs`), so its
    // token and syntax trees are neither Send nor Sync. These assertions check
    // the concrete plan representation, not every possible parser storage.
    fn assert_send_sync<T: Send + Sync>() {}
    assert_send_sync::<HarnessPlan>();
    assert_send_sync::<Operation>();
    assert_send_sync::<Predicate>();
    assert_send_sync::<RustExpression>();
    assert_send_sync::<RustType>();
    assert_send_sync::<Rationale>();
}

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
fn collect_argument_bindings(value: &super::ArgumentValue, bindings: &mut BTreeSet<String>) {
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
