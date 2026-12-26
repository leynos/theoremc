//! Compile-time construction contracts for the harness plan.
//!
//! The harness plan relies on private representations and distinct identifier
//! domains to reject invalid construction at compile time. These trybuild
//! fixtures pin both the compile-fail diagnostics and valid compile-pass use.

/// Compile-fail fixtures reject private variants, mutation, missing bindings,
/// and identifier-domain mixing; compile-pass fixtures build valid values.
#[test]
fn construction_boundaries_hold_at_compile_time() {
    let cases = trybuild::TestCases::new();
    cases.pass("tests/ui/valid_operation_construction.rs");
    cases.pass("tests/ui/valid_let_call_construction.rs");
    cases.pass("tests/ui/valid_plan_construction.rs");
    cases.compile_fail("tests/ui/plan_has_no_mutation_path.rs");
    cases.compile_fail("tests/ui/operation_variant_is_private.rs");
    cases.compile_fail("tests/ui/let_call_requires_binding.rs");
    cases.compile_fail("tests/ui/field_name_is_not_binding_id.rs");
    cases.compile_fail("tests/ui/obligation_id_is_not_binding_id.rs");
}
