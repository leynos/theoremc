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
pub(super) const FORBIDDEN_CRATES: [&str; 5] =
    ["quote", "proc_macro2", "syn", "theoremc_macros", "kani"];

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

/// Mutable destination for boundary findings and allowed schema leaves.
struct PathCheck<'a> {
    /// Label of the source being checked.
    file: &'a str,
    /// Violations appended by the check.
    findings: &'a mut Vec<String>,
    /// Allow-listed schema leaves recorded by the check.
    schema_leaves: &'a mut BTreeSet<String>,
}

/// Reports a forbidden crate root in a resolved path.
fn report_forbidden_crate(path: &[String], check: &mut PathCheck<'_>) {
    if starts_with_forbidden_crate(path) {
        let first = path.first().map_or("", String::as_str);
        check.findings.push(format!(
            "{}: forbidden crate '{first}' in path {}",
            check.file,
            path.join("::")
        ));
    }
}

/// Reports every structural schema type named in a resolved path.
fn report_forbidden_schema_types(path: &[String], check: &mut PathCheck<'_>) {
    for segment in path {
        if FORBIDDEN_SCHEMA_TYPES.contains(&segment.as_str()) {
            check.findings.push(format!(
                "{}: forbidden structural schema type '{segment}' in {}",
                check.file,
                path.join("::")
            ));
        }
    }
}

/// Checks the item following one `schema` path segment.
fn check_schema_segment(path: &[String], index: usize, check: &mut PathCheck<'_>) {
    let Some(leaf) = path.get(index + 1) else {
        check.findings.push(format!(
            "{}: import of the whole schema module in {}",
            check.file,
            path.join("::")
        ));
        return;
    };
    if FORBIDDEN_SCHEMA_TYPES.contains(&leaf.as_str())
        || !ALLOWED_SCHEMA_ITEMS.contains(&leaf.as_str())
    {
        check.findings.push(format!(
            "{}: schema item '{leaf}' is outside the shared leaf allow-list in {}",
            check.file,
            path.join("::")
        ));
    } else {
        check.schema_leaves.insert(leaf.clone());
    }
}

/// Checks resolved path segments for forbidden crates, schema types, and leaves.
pub(super) fn check_path(
    path: &[String],
    file: &str,
    findings: &mut Vec<String>,
    schema_leaves: &mut BTreeSet<String>,
) {
    let mut check = PathCheck {
        file,
        findings,
        schema_leaves,
    };
    report_forbidden_crate(path, &mut check);
    report_forbidden_schema_types(path, &mut check);
    for (index, segment) in path.iter().enumerate() {
        if segment == "schema" {
            check_schema_segment(path, index, &mut check);
        }
    }
}
