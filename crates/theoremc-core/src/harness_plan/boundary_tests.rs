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
//! - field types are checked through aliases and local type definitions, the
//!   local type graph is followed transitively by resolved identity (including
//!   types declared in nested modules), and every field must be a declared
//!   local type, an allow-listed leaf, or a crate-internal module in the shared
//!   allow-list; crate-internal glob imports outside that allow-list fail;
//! - seeded contamination controls call the same clean-boundary predicate as
//!   the production test, so a green run is not a checker that matches nothing;
//! - author-written Rust text inside a predicate is not in the identity
//!   projection, because no claim excludes backend-looking authored strings.

use std::collections::BTreeSet;

use super::boundary_parser::{ALLOWED_SCHEMA_ITEMS, BoundaryReport};
use super::{HarnessPlan, Operation, Predicate, Rationale, RustExpression, RustType};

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

/// Seeded boundary contaminants: label, source, and expected finding fragment.
const SEEDED_CASES: [(&str, &str, &str); 31] = [
    (
        "quote import",
        "use quote::quote;\nstruct S;\n",
        "forbidden crate 'quote'",
    ),
    (
        "syn import",
        "use syn::Type;\nstruct S;\n",
        "forbidden crate 'syn'",
    ),
    (
        "single-segment syn import",
        "pub use ::syn as parser;\n",
        "forbidden crate 'syn'",
    ),
    (
        "aliased extern crate syn",
        "extern crate syn as parser;\npub struct Stored { pub ast: parser::Type }\n",
        "forbidden crate 'syn'",
    ),
    (
        "nested module hides an outer alias",
        "use core as syn;\npub mod nested { pub struct Stored { pub ast: syn::Type } }\n",
        "forbidden crate 'syn'",
    ),
    (
        "unaliased extern crate syn",
        "extern crate syn;\n",
        "forbidden crate 'syn'",
    ),
    (
        "absolute syn import shadowed by a local alias",
        "use ::syn::Type;\nuse crate::rust_syntax as syn;\npub struct Stored { pub ast: Type }\n",
        "forbidden crate 'syn'",
    ),
    (
        "absolute syn type path beside a local alias",
        "use crate::rust_syntax as syn;\npub struct Stored { pub ast: ::syn::Type }\n",
        "forbidden crate 'syn'",
    ),
    (
        "nested alias shadowing an outer syn import",
        "use syn::Type;\npub struct Stored { pub ast: Type }\npub mod safe {}\npub mod nested { use super::safe as syn; }\n",
        "forbidden crate 'syn'",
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
        "glob schema import",
        "use crate::schema::*;\nfn scan() {}\n",
        "forbidden glob import crate::schema",
    ),
    (
        "whole schema import",
        "use crate::schema;\nfn scan() {}\n",
        "import of the whole schema module",
    ),
    ("unparsable source", "fn broken( {\n", "failed to parse"),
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
    (
        "cross-module generated-identifier field",
        "pub struct S { pub action: crate::mangle::MangledAction }\n",
        "forbidden crate module 'mangle'",
    ),
    (
        "cross-module generated-identifier wrapper",
        "use crate::mangle::MangledAction as Wrapper;\npub struct S { pub action: Wrapper }\n",
        "forbidden crate module 'mangle'",
    ),
    (
        "undeclared crate-local field type",
        "pub struct S { pub value: MissingType }\n",
        "field type 'MissingType' is outside the model and allowed leaves",
    ),
    (
        "forbidden internal-module glob import",
        "use crate::mangle::*;\nfn scan() {}\n",
        "forbidden crate module 'mangle' in glob import",
    ),
    (
        "forbidden whole-crate glob import",
        "use crate::*;\nfn scan() {}\n",
        "forbidden whole-crate glob import",
    ),
    (
        "same-leaf field in an unrelated module",
        "mod local { pub struct MangledAction; }\npub struct S { pub action: MangledAction }\n",
        "field type 'MangledAction' is outside the model and allowed leaves",
    ),
    (
        "nested undeclared field type",
        "pub mod nested { pub struct S { pub value: MissingType } }\n",
        "field type 'MissingType' is outside the model and allowed leaves",
    ),
    (
        "glob-imported same-leaf field",
        "use crate::mangle::*;\nmod local { pub struct MangledAction; }\npub struct S { pub action: MangledAction }\n",
        "forbidden crate module 'mangle' in glob import",
    ),
    (
        "relative super generated-identifier import",
        "use super::super::mangle::hash12;\npub fn scan() {}\n",
        "forbidden crate module 'mangle' in path",
    ),
    (
        "relative super generated-identifier glob",
        "use super::super::mangle::*;\npub fn scan() {}\n",
        "forbidden crate module 'mangle' in glob import",
    ),
    (
        "relative super whole-crate glob",
        "pub mod child { use super::super::super::*; pub fn scan() {} }\n",
        "forbidden whole-crate glob import",
    ),
];

/// Runs the production boundary predicate over `sources`.
///
/// Every finding is a failure, including forbidden glob imports, whole-schema
/// imports, and parse failures. Seeded controls call this same predicate.
fn clean_boundary(sources: &[(&str, &str)]) -> Result<BoundaryReport, Vec<String>> {
    let report = BoundaryReport::from_sources(sources);
    if report.findings.is_empty() {
        Ok(report)
    } else {
        Err(report.findings)
    }
}

/// The syntactic boundary checks fail on any forbidden crate or schema type.
#[test]
fn production_modules_stay_inside_the_shared_boundary() {
    let report = clean_boundary(&MODULE_SOURCES).unwrap_or_else(|findings| {
        panic!("production modules must stay inside the shared boundary: {findings:?}")
    });
    assert!(
        !report.schema_leaves.is_empty(),
        "the production modules must import shared schema leaves"
    );
}

/// The production module imports exactly the three allow-listed schema leaves.
#[test]
fn the_schema_allow_list_is_exactly_what_the_plan_uses() {
    let report =
        clean_boundary(&MODULE_SOURCES).expect("production modules must stay inside the boundary");
    assert_eq!(
        report.schema_leaves,
        ALLOWED_SCHEMA_ITEMS
            .iter()
            .map(ToString::to_string)
            .collect::<BTreeSet<_>>(),
        "the production module must use exactly the three allowed schema leaves"
    );
}

/// Seeded contaminants fail the same predicate the production test uses.
#[test]
fn seeded_boundary_violations_are_rejected_by_the_real_checker() {
    for (label, source, expected) in SEEDED_CASES {
        let findings = clean_boundary(&[("seeded.rs", source)])
            .expect_err("the production boundary predicate must reject a seed");
        assert!(
            findings.iter().any(|finding| finding.contains(expected)),
            "the checker must reject the seeded {label}; findings: {findings:?}",
        );
    }
}

/// Reachable local-type closures follow canonical module-qualified identities.
#[test]
fn field_graph_uses_canonical_module_identities() {
    let transitive = BoundaryReport::from_sources(&[(
        "seeded.rs",
        "pub struct Outer { pub inner: Inner }\npub struct Inner { pub doc: crate::schema::TheoremDoc }\n",
    )]);
    assert!(
        transitive
            .reachable_types("harness_plan::seeded::Outer")
            .contains("harness_plan::seeded::Inner"),
        "the transitive field graph must follow Outer to Inner"
    );
    let fieldless = BoundaryReport::from_sources(&[(
        "seeded.rs",
        "pub struct Outer { pub inner: Inner, pub other: Choice }\npub struct Inner;\npub enum Choice {}\n",
    )]);
    let reachable = fieldless.reachable_types("harness_plan::seeded::Outer");
    assert!(
        reachable.contains("harness_plan::seeded::Inner")
            && reachable.contains("harness_plan::seeded::Choice"),
        "fieldless structs and enums must belong to the reachable local-type closure: {reachable:?}"
    );
    let nested = BoundaryReport::from_sources(&[(
        "seeded.rs",
        "pub struct Outer { pub inner: nested::Inner }\npub mod nested { pub struct Inner; }\n",
    )]);
    let nested_reachable = nested.reachable_types("harness_plan::seeded::Outer");
    assert!(
        nested_reachable.contains("harness_plan::seeded::nested::Inner"),
        "a field type declared in a nested module must belong to the reachable local-type closure: {nested_reachable:?}"
    );
}

/// Clean controls exercise the allow-lists without reporting a finding.
#[test]
fn clean_boundary_controls_are_accepted() {
    let clean = clean_boundary(&[(
        "clean.rs",
        "use crate::schema::TheoremName;\npub struct S { pub name: TheoremName }\n",
    )])
    .expect("the positive control must be clean");
    assert!(
        !clean.schema_leaves.is_empty(),
        "the positive control must exercise the schema allow-list"
    );
    clean_boundary(&[(
        "shadowed.rs",
        "pub mod safe { pub struct Thing; }\npub mod nested { use super::safe as syn; pub struct S { pub value: syn::Thing } }\n",
    )])
    .expect("a shadowing alias inside a nested module must not be treated as the syn crate");
    clean_boundary(&[(
        "absolute_safe.rs",
        "use ::safe as alias;\npub struct S { pub value: alias::Thing }\n",
    )])
    .expect("an absolute path to an allowed crate must stay clean");
    clean_boundary(&[(
        "extern_core.rs",
        "extern crate core as parser;\npub struct S { pub value: parser::Thing }\n",
    )])
    .expect("an aliased extern crate of an allowed crate must stay clean");
    clean_boundary(&[(
        "block_alias.rs",
        "use crate::schema::TheoremName as Name;\nfn use_alias() {\n    let _: Name;\n}\n",
    )])
    .expect("a function block must inherit its enclosing module's allowed alias");
    clean_boundary(&[(
        "relative_super_allowed.rs",
        "use super::super::schema::TheoremName;\npub struct S { pub name: TheoremName }\n",
    )])
    .expect("a relative super path to an allowed internal module must stay clean");
    clean_boundary(&[(
        "relative_super_glob_allowed.rs",
        "use super::super::path_format::*;\nfn scan() {}\n",
    )])
    .expect("a relative super glob of an allowed internal module must stay clean");
}

/// The plan representation is Send and Sync despite parser crate internals.
#[test]
fn the_plan_can_be_shared_between_threads() {
    // Supplementary evidence only. Pinned proc-macro2 1.0.107 embeds
    // `PhantomData<Rc<()>>` in `ProcMacroAutoTraits` (`src/marker.rs`), so its
    // token and syntax trees are neither Send nor Sync. These assertions check
    // the concrete plan representation, not every possible parser storage.
    /// Compiles only when `T` is both `Send` and `Sync`.
    fn assert_send_sync<T: Send + Sync>() {}
    assert_send_sync::<HarnessPlan>();
    assert_send_sync::<Operation>();
    assert_send_sync::<Predicate>();
    assert_send_sync::<RustExpression>();
    assert_send_sync::<RustType>();
    assert_send_sync::<Rationale>();
}
