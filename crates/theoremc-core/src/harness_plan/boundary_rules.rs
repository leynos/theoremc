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

/// Borrowed resolved path segments inspected against the boundary rules.
#[derive(Clone, Copy)]
pub(super) struct ResolvedPath<'a>(&'a [String]);

impl<'a> ResolvedPath<'a> {
    /// Borrows path segments for one boundary rule check.
    pub(super) fn new(segments: &'a [String]) -> Self {
        Self(segments)
    }
}

/// Reports whether a resolved path starts with a forbidden crate root.
///
/// A bare single-segment name is treated as a local item unless
/// `single_segment` is set for an import path.
fn starts_with_forbidden_crate(path: ResolvedPath<'_>, single_segment: bool) -> bool {
    (single_segment || path.0.len() > 1)
        && path
            .0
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
    /// Whether a single-segment forbidden crate root is an import.
    single_segment_crate_import: bool,
}

impl<'a> PathCheck<'a> {
    /// Builds a check destination for one source and resolution mode.
    fn new(
        file: &'a str,
        findings: &'a mut Vec<String>,
        schema_leaves: &'a mut BTreeSet<String>,
        single_segment_crate_import: bool,
    ) -> Self {
        Self {
            file,
            findings,
            schema_leaves,
            single_segment_crate_import,
        }
    }
}

/// Reports a forbidden crate root in a resolved path.
fn report_forbidden_crate(path: ResolvedPath<'_>, check: &mut PathCheck<'_>) {
    if starts_with_forbidden_crate(path, check.single_segment_crate_import) {
        let first = path.0.first().map_or("", String::as_str);
        check.findings.push(format!(
            "{}: forbidden crate '{first}' in path {}",
            check.file,
            path.0.join("::")
        ));
    }
}

/// Reports every structural schema type named in a resolved path.
fn report_forbidden_schema_types(path: ResolvedPath<'_>, check: &mut PathCheck<'_>) {
    for segment in path.0 {
        if FORBIDDEN_SCHEMA_TYPES.contains(&segment.as_str()) {
            check.findings.push(format!(
                "{}: forbidden structural schema type '{segment}' in {}",
                check.file,
                path.0.join("::")
            ));
        }
    }
}

/// Checks the item following one `schema` path segment.
fn check_schema_segment(path: ResolvedPath<'_>, index: usize, check: &mut PathCheck<'_>) {
    let Some(leaf) = path.0.get(index + 1) else {
        check.findings.push(format!(
            "{}: import of the whole schema module in {}",
            check.file,
            path.0.join("::")
        ));
        return;
    };
    if FORBIDDEN_SCHEMA_TYPES.contains(&leaf.as_str())
        || !ALLOWED_SCHEMA_ITEMS.contains(&leaf.as_str())
    {
        check.findings.push(format!(
            "{}: schema item '{leaf}' is outside the shared leaf allow-list in {}",
            check.file,
            path.0.join("::")
        ));
    } else {
        check.schema_leaves.insert(leaf.clone());
    }
}

/// Checks resolved path segments for forbidden crates, schema types, and leaves.
fn check_path_with(path: ResolvedPath<'_>, check: &mut PathCheck<'_>) {
    report_forbidden_crate(path, check);
    report_forbidden_schema_types(path, check);
    for (index, segment) in path.0.iter().enumerate() {
        if segment == "schema" {
            check_schema_segment(path, index, check);
        }
    }
}

/// Checks a resolved type, expression, or field path.
pub(super) fn check_path(
    path: ResolvedPath<'_>,
    file: &str,
    findings: &mut Vec<String>,
    schema_leaves: &mut BTreeSet<String>,
) {
    let mut check = PathCheck::new(file, findings, schema_leaves, false);
    check_path_with(path, &mut check);
}

/// Checks a resolved import path, where a bare crate root is an import too.
pub(super) fn check_import_path(
    path: ResolvedPath<'_>,
    file: &str,
    findings: &mut Vec<String>,
    schema_leaves: &mut BTreeSet<String>,
) {
    let mut check = PathCheck::new(file, findings, schema_leaves, true);
    check_path_with(path, &mut check);
}
