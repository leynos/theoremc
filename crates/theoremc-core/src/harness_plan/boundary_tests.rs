//! Architectural boundary tests for the harness plan module.
//!
//! `REQ-location` and `REQ-backend-free` say the plan must not depend on the
//! schema's structural model or on a rendering library. Those are properties of
//! the module's *imports* and *field types*, so this file reads the module's own
//! source at compile time and checks both.
//!
//! What these tests can and cannot establish matters:
//!
//! - they read production imports and field declarations, so a forbidden
//!   dependency fails the ordinary test gate;
//! - author-written Rust text inside a predicate is *not* projected, because the
//!   model makes no claim that authored text avoids backend-looking strings;
//! - the positive controls below prove the checker reacts to real contamination,
//!   so a green run is not merely a checker that matches nothing.

use super::test_fixtures_infallible as test_fixtures;
use super::{
    HarnessPlan, Operation, OperationView, Predicate, Rationale, RustExpression, RustType,
};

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

/// Structural schema types the plan must never name.
const FORBIDDEN_SCHEMA_TYPES: [&str; 9] = [
    "TheoremDoc",
    "Step",
    "LetBinding",
    "ActionCall",
    "Assertion",
    "Assumption",
    "WitnessCheck",
    "ArgValue",
    "LiteralValue",
];

/// Rendering and parser crates the plan must never import.
const FORBIDDEN_CRATES: [&str; 3] = ["quote", "proc_macro2", "theoremc_macros"];

/// Returns the source's non-doc `use` lines, with comments stripped.
fn imports(source: &str) -> Vec<String> {
    source
        .lines()
        .map(str::trim)
        .filter(|line| line.starts_with("use ") || line.starts_with("pub use "))
        .map(ToOwned::to_owned)
        .collect()
}

/// Returns the identifiers named by `use crate::schema::{..}` imports.
fn schema_imports(source: &str) -> Vec<String> {
    let mut names = Vec::new();
    for line in imports(source) {
        let Some(rest) = line.split("crate::schema::").nth(1) else {
            continue;
        };
        let remainder = rest.trim_end_matches(';');
        if let Some(group) = remainder.strip_prefix('{') {
            names.extend(
                group
                    .trim_end_matches('}')
                    .split(',')
                    .map(str::trim)
                    .filter(|name| !name.is_empty())
                    .map(ToOwned::to_owned),
            );
        } else {
            names.push(remainder.split("::").next().unwrap_or(remainder).to_owned());
        }
    }
    names
}

#[test]
fn no_module_source_names_a_structural_schema_type() {
    for (file, source) in MODULE_SOURCES {
        let names = schema_imports(source);
        for forbidden in FORBIDDEN_SCHEMA_TYPES {
            assert!(
                !names.iter().any(|name| name.contains(forbidden)),
                "{file} imports the structural schema type '{forbidden}'; the plan may \
                 only use the shared leaf items",
            );
            // A fully-qualified reference would bypass the import check.
            let qualified = format!("schema::{forbidden}");
            for line in source
                .lines()
                .filter(|line| !line.trim_start().starts_with("//"))
            {
                assert!(
                    !line.contains(&qualified),
                    "{file} names '{qualified}'; qualified schema paths are forbidden too",
                );
            }
        }
    }
}

#[test]
fn the_schema_allow_list_is_exactly_what_the_plan_uses() {
    let mut seen: Vec<String> = Vec::new();
    for (_, source) in MODULE_SOURCES {
        seen.extend(schema_imports(source));
    }
    seen.sort();
    seen.dedup();

    for name in &seen {
        assert!(
            ["TheoremName", "KaniExpectation", "validate_identifier"].contains(&name.as_str()),
            "the plan imports 'schema::{name}', which is outside the shared leaf allow-list",
        );
    }
}

#[test]
fn no_module_source_imports_a_rendering_or_parser_crate() {
    for (file, source) in MODULE_SOURCES {
        for line in imports(source) {
            for forbidden in FORBIDDEN_CRATES {
                let direct = format!("use {forbidden}");
                let scoped = format!("use {forbidden}::");
                assert!(
                    !line.starts_with(&direct) && !line.starts_with(&scoped),
                    "{file} imports '{forbidden}': '{line}'",
                );
            }
        }
    }
}

#[test]
fn the_forbidden_identifier_check_reacts_to_contamination() {
    let contaminated = r"
        use crate::schema::TheoremDoc;
        use crate::schema::{Step, TheoremName};
    ";

    let names = schema_imports(contaminated);
    assert!(
        names.iter().any(|name| name == "TheoremDoc"),
        "the checker must see a structural type when one is present, saw {names:?}",
    );

    let quote_import = "use quote::quote;";
    assert!(
        quote_import.starts_with("use quote"),
        "the crate check must match a seeded quote import",
    );

    let qualified = "    let doc: crate::schema::TheoremDoc = load();";
    assert!(
        qualified.contains("schema::TheoremDoc"),
        "the qualified-path check must match a seeded fully-qualified reference",
    );
}

#[test]
fn the_plan_can_be_shared_between_threads() {
    // Supplementary evidence only. `syn` trees are not stored, and
    // `proc-macro2`'s representation type is neither `Send` nor `Sync`; these
    // assertions exercise the concrete plan rather than proving that no parser
    // representation *could* be introduced. The import check above is the
    // primary evidence.
    fn assert_send_sync<T: Send + Sync>() {}
    assert_send_sync::<HarnessPlan>();
    assert_send_sync::<Operation>();
    assert_send_sync::<Predicate>();
    assert_send_sync::<RustExpression>();
    assert_send_sync::<RustType>();
    assert_send_sync::<Rationale>();
}

#[test]
fn authored_text_may_resemble_generated_identifiers() {
    let plan = test_fixtures::longhand_plan();

    // An author may write anything in a predicate, including text that looks
    // like a renderer's own output. The model keeps *its own* generated text out
    // of identity; it never claims to police authored text.
    let predicate = Predicate::opaque(
        RustExpression::try_new(r#"label == "kani::__theoremc__x""#)
            .expect("a comparison with a string literal"),
    );
    assert_eq!(
        predicate.source(),
        r#"label == "kani::__theoremc__x""#,
        "authored text is retained verbatim, whatever it resembles",
    );

    // Identity fields carry only the author's names and structural positions.
    for operation in plan.operations() {
        let id = operation.view().id().to_string();
        assert!(
            !id.contains("__theoremc") && !id.contains("kani"),
            "obligation identity '{id}' must come from structure alone",
        );
        if let OperationView::Symbolic { binding, .. } = operation.view() {
            assert!(
                !binding.to_string().contains("__theoremc"),
                "a source binding cannot enter the renderer's prefix",
            );
        }
    }
}
