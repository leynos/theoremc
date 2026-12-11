//! Compile-fail contracts for the protected-value boundary.
//!
//! A protected value must not become copyable or printable through a later
//! derive. These fixtures fail to compile if either trait is added.

#[test]
fn protected_values_are_neither_cloneable_nor_displayable() {
    let cases = trybuild::TestCases::new();
    cases.compile_fail("tests/ui/protected_value_is_not_clone.rs");
    cases.compile_fail("tests/ui/protected_value_has_no_display.rs");
    cases.compile_fail("tests/ui/protected_value_is_not_serializable.rs");
}

#[test]
fn protected_values_have_no_serialization_dependency() {
    let manifest = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/Cargo.toml"));
    let production = manifest
        .split("[dev-dependencies]")
        .next()
        .unwrap_or(manifest);
    assert!(
        !production.contains("serde"),
        "the runner must not depend on a serialization framework in production"
    );
}

#[test]
fn test_support_targets_require_their_feature() {
    let manifest = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/Cargo.toml"));
    for target in [
        "runner_contract",
        "scripted_runner_contract",
        "backend_provider_contract_bdd",
        "no_global_state",
    ] {
        let marker = format!("name = \"{target}\"");
        let start = manifest
            .find(&marker)
            .expect("the test target must be declared");
        let rest = manifest
            .get(start..)
            .expect("the test target offset must be in range");
        let end = rest.find("[[test]]").unwrap_or(rest.len());
        let entry = rest
            .get(..end)
            .expect("the test target entry must be in range");
        assert!(
            entry.contains("required-features = [\"test-support\"]"),
            "{target} must require the test-support feature"
        );
    }
}
