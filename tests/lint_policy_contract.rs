//! Semantic contract for the workspace lint policy.
//!
//! Issue #98 makes the `leynos/netsuke` lint tables the minimum `TheoremC` must
//! enforce. The behavioural test proves a copied policy is live; this test
//! proves the manifest still *declares* that minimum. It parses the manifest
//! and `clippy.toml` rather than scanning text, because a text search cannot
//! tell a denied lint from one named in a comment.
//!
//! Deleting or downgrading a baseline rule fails here even when no violation
//! exists yet, which is the window a behavioural test alone cannot close.
//!
//! The expected baseline and the manifest readers live in support modules,
//! apart from the assertions, so every file stays inside the 400-line limit and
//! a reviewer can compare the expected baseline against `leynos/netsuke`
//! without reading test logic. Those helpers return `Result` and carry no
//! assertions, so a test body is the only place that can panic; that keeps
//! `clippy::panic_in_result_fn` satisfied without an expectation.

use camino::Utf8Path;
use toml::Value;

#[path = "lint_policy_contract_support/baseline.rs"]
mod baseline;

#[path = "lint_policy_contract_support/policy.rs"]
mod policy;

#[path = "lint_policy_contract_support/precedence.rs"]
mod precedence;

#[path = "lint_policy_contract_support/precedence_proptest.rs"]
mod precedence_proptest;

use baseline::{
    BASELINE_CHECK_CFG, BASELINE_CLIPPY_DENIALS, BASELINE_DISALLOWED_METHODS,
    BASELINE_RUST_DENIALS, BASELINE_RUSTDOC_DENIALS, WORKSPACE_PACKAGES, clippy_groups,
    rustdoc_groups,
};
use policy::{
    LintNames, clippy_config, disallowed_method_paths, inherits_workspace_lints, lint_group,
    lint_level, lint_tables, rules_not_denied, rules_outranked_by_a_group, workspace_manifests,
};

/// The Clippy configuration text, scanned for recorded divergences.
const CLIPPY_CONFIG: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/clippy.toml"));

/// The ADR that records the baseline and its retrieval.
const BASELINE_ADR: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/docs/adrs/adr-0018-netsuke-lint-baseline-alignment.md"
));

/// Fails when a baseline Clippy rule is missing, downgraded, or overridden, and
/// requires every denial to have a modelled group.
#[test]
fn clippy_table_denies_the_netsuke_baseline() {
    let lints = lint_tables().expect("the root manifest should declare workspace lints");
    let clippy = lint_group(&lints, "clippy").expect("the Clippy lint table should exist");
    let downgraded = rules_not_denied(clippy, LintNames::new(&BASELINE_CLIPPY_DENIALS));

    assert!(
        downgraded.is_empty(),
        "every baseline Clippy rule must be denied; these are not: {downgraded:?}"
    );
    // A lint missing from the membership table would silently escape the
    // precedence check, so require every denial to be modelled.
    let unmodelled: Vec<&str> = BASELINE_CLIPPY_DENIALS
        .iter()
        .filter(|lint| clippy_groups(lint).is_empty())
        .copied()
        .collect();
    assert!(
        unmodelled.is_empty(),
        "every baseline denial must have a modelled Clippy group; unmodelled: {unmodelled:?}"
    );
    let outranked = rules_outranked_by_a_group(
        clippy,
        LintNames::new(&BASELINE_CLIPPY_DENIALS),
        clippy_groups,
    );
    assert!(
        outranked.is_empty(),
        "these denials are outranked by a weaker group: {outranked:?}"
    );

    let pedantic = clippy
        .get("pedantic")
        .and_then(Value::as_table)
        .expect("clippy::pedantic should be a table with a level and priority");
    assert!(
        matches!(
            pedantic.get("level").and_then(Value::as_str),
            Some("warn" | "deny" | "forbid")
        ),
        "clippy::pedantic must be at least a warning, and a stricter level is allowed"
    );
    assert_eq!(
        pedantic.get("priority").and_then(Value::as_integer),
        Some(-1),
        "clippy::pedantic should keep priority -1 so explicit denials win"
    );
}

/// Fails when a baseline Rust rule is weaker than `deny`, or when `unsafe_code`
/// can be re-opened instead of staying forbidden.
#[test]
fn rust_table_denies_the_baseline_and_forbids_unsafe() {
    let lints = lint_tables().expect("the root manifest should declare workspace lints");
    let rust = lint_group(&lints, "rust").expect("the Rust lint table should exist");
    let downgraded = rules_not_denied(rust, LintNames::new(&BASELINE_RUST_DENIALS));

    assert!(
        downgraded.is_empty(),
        "every baseline Rust rule must be denied; these are not: {downgraded:?}"
    );
    let outranked =
        rules_outranked_by_a_group(rust, LintNames::new(&BASELINE_RUST_DENIALS), |_| Vec::new());
    assert!(
        outranked.is_empty(),
        "these denials are outranked by a weaker group: {outranked:?}"
    );
    assert_eq!(
        lint_level(rust, "unsafe_code").ok(),
        Some("forbid"),
        "unsafe_code should be forbidden so no expectation can re-open it"
    );
}

/// Fails when the manifest stops registering a cfg value the gates rely on.
#[test]
fn unexpected_cfgs_declares_the_baseline_check_cfg_values() {
    let lints = lint_tables().expect("the root manifest should declare workspace lints");
    let rust = lint_group(&lints, "rust").expect("the Rust lint table should exist");
    let unexpected = rust
        .get("unexpected_cfgs")
        .and_then(Value::as_table)
        .expect("unexpected_cfgs should be a table with a level and check-cfg");

    assert!(
        matches!(
            unexpected.get("level").and_then(Value::as_str),
            Some("warn" | "deny" | "forbid")
        ),
        "unexpected_cfgs must be at least a warning; the gates supply -D warnings"
    );
    let declared: Vec<&str> = unexpected
        .get("check-cfg")
        .and_then(Value::as_array)
        .expect("unexpected_cfgs should declare a check-cfg array")
        .iter()
        .map(|value| value.as_str().expect("every check-cfg entry is a string"))
        .collect();
    // Membership, not equality: registering an additional cfg is a policy
    // increase, while dropping a required one would hide an unexpected cfg.
    let absent: Vec<&&str> = BASELINE_CHECK_CFG
        .iter()
        .filter(|cfg| !declared.contains(cfg))
        .collect();
    assert!(
        absent.is_empty(),
        "check-cfg must declare every baseline cfg value; absent: {absent:?}"
    );
}

/// Fails when a baseline rustdoc rule is missing or weaker than `deny`.
#[test]
fn rustdoc_table_denies_the_complete_baseline() {
    let lints = lint_tables().expect("the root manifest should declare workspace lints");
    let rustdoc = lint_group(&lints, "rustdoc").expect("the rustdoc lint table should exist");
    let downgraded = rules_not_denied(rustdoc, LintNames::new(&BASELINE_RUSTDOC_DENIALS));

    assert!(
        downgraded.is_empty(),
        "every baseline rustdoc rule must be denied; these are not: {downgraded:?}"
    );
    let outranked = rules_outranked_by_a_group(
        rustdoc,
        LintNames::new(&BASELINE_RUSTDOC_DENIALS),
        rustdoc_groups,
    );
    assert!(
        outranked.is_empty(),
        "these denials are outranked by a weaker group: {outranked:?}"
    );
}

/// Keeps the baseline ADR pointing at the Netsuke commit the contract pins.
#[test]
fn the_adr_records_the_baseline_commit() {
    assert!(
        BASELINE_ADR.contains(baseline::BASELINE_COMMIT),
        "the baseline ADR should name the Netsuke commit this contract expects"
    );
}

/// Fails when `clippy.toml` stops disallowing a baseline environment method or
/// omits its reason.
#[test]
fn clippy_config_disallows_every_environment_method_with_a_reason() {
    let config = clippy_config().expect("clippy.toml should parse as TOML");
    let declared =
        disallowed_method_paths(&config).expect("every disallowed method should carry a reason");

    // Membership, not equality: the baseline is a floor, so an additional
    // restriction is an improvement rather than a contract break.
    let absent: Vec<&&str> = BASELINE_DISALLOWED_METHODS
        .iter()
        .filter(|method| !declared.iter().any(|entry| entry == *method))
        .collect();
    assert!(
        absent.is_empty(),
        "clippy.toml must disallow every baseline environment method; absent: {absent:?}"
    );
}

/// Keeps the recorded divergences visible, because a comment cannot be asserted
/// semantically.
#[test]
fn clippy_config_records_its_intentional_divergences() {
    // Comments cannot be asserted semantically, so the contract pins the two
    // entries TheoremC deliberately omits. Without them, a reader would have
    // to guess whether the omission is policy or an oversight.
    assert!(
        CLIPPY_CONFIG.contains("shell_quote::QuoteRefExt::quoted"),
        "clippy.toml should record why the shell_quote method is omitted"
    );
    assert!(
        CLIPPY_CONFIG.contains("std::io::IsTerminal::is_terminal"),
        "clippy.toml should record why terminal detection is omitted"
    );
}

/// Fails when a workspace package stops opting into the shared lint tables.
#[test]
fn every_workspace_package_inherits_the_workspace_lints() {
    let manifests = workspace_manifests().expect("cargo metadata should list the workspace");
    let discovered: Vec<&str> = manifests.iter().map(|(name, _)| name.as_str()).collect();
    for expected in WORKSPACE_PACKAGES {
        assert!(
            discovered.contains(&expected),
            "cargo metadata did not report workspace package `{expected}`"
        );
    }

    let not_inheriting: Vec<&str> = manifests
        .iter()
        .filter(|(_, manifest_path)| {
            !inherits_workspace_lints(Utf8Path::new(manifest_path)).unwrap_or(false)
        })
        .map(|(name, _)| name.as_str())
        .collect();
    assert!(
        not_inheriting.is_empty(),
        "these packages do not opt into the workspace lints: {not_inheriting:?}"
    );
}
