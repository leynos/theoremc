//! Shared boundary allow-lists and path checks for the harness plan checker.
//!
//! This test-support module owns the forbidden crate and structural schema
//! sets, the allowed schema leaves, and the resolved-path check.

use std::collections::BTreeSet;

/// Structural schema types the plan must never name.
pub(super) const FORBIDDEN_SCHEMA_TYPES: [&str; 9] = [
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

/// Rendering, parser, and backend crates the plan must never import or name.
pub(super) const FORBIDDEN_CRATES: [&str; 4] = ["quote", "proc_macro2", "theoremc_macros", "kani"];

/// Schema leaf items the plan may use; any other schema item is an error.
pub(super) const ALLOWED_SCHEMA_ITEMS: [&str; 3] =
    ["TheoremName", "KaniExpectation", "validate_identifier"];

/// Reports whether a resolved path starts with a forbidden crate root.
///
/// A bare single-segment name is a local item, not a crate path.
fn starts_with_forbidden_crate(path: &[String]) -> bool {
    path.len() > 1
        && path
            .first()
            .is_some_and(|first| FORBIDDEN_CRATES.contains(&first.as_str()))
}

/// Checks resolved path segments for forbidden crates, schema types, and leaves.
pub(super) fn check_path(
    path: &[String],
    file: &str,
    findings: &mut Vec<String>,
    schema_leaves: &mut BTreeSet<String>,
) {
    if starts_with_forbidden_crate(path) {
        let first = path.first().map_or("", String::as_str);
        findings.push(format!(
            "{file}: forbidden crate '{first}' in path {}",
            path.join("::")
        ));
    }
    for segment in path {
        if FORBIDDEN_SCHEMA_TYPES.contains(&segment.as_str()) {
            findings.push(format!(
                "{file}: forbidden structural schema type '{segment}' in {}",
                path.join("::")
            ));
        }
    }
    for (index, segment) in path.iter().enumerate() {
        if segment != "schema" {
            continue;
        }
        let Some(leaf) = path.get(index + 1) else {
            findings.push(format!(
                "{file}: import of the whole schema module in {}",
                path.join("::")
            ));
            continue;
        };
        if FORBIDDEN_SCHEMA_TYPES.contains(&leaf.as_str())
            || !ALLOWED_SCHEMA_ITEMS.contains(&leaf.as_str())
        {
            findings.push(format!(
                "{file}: schema item '{leaf}' is outside the shared leaf allow-list in {}",
                path.join("::")
            ));
        } else {
            schema_leaves.insert(leaf.clone());
        }
    }
}
