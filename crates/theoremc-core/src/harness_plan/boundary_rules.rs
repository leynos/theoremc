//! Shared boundary allow-lists and path checks for the harness plan checker.
//!
//! This test-support module owns the forbidden crate and structural schema
//! sets, the allowed schema leaves, and the resolved-path check. Field type
//! identities live in `boundary_fields`.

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

/// Crate-internal modules whose items the plan may reference.
///
/// Only the neutral shared leaves, validators, and path helpers may cross this
/// boundary (`REQ-location`). References to another internal module, such as
/// the generated-identifier `mangle` module, would leak representation details
/// into the plan.
pub(super) const ALLOWED_INTERNAL_MODULES: [&str; 5] = [
    "canonical_action_name",
    "harness_plan",
    "path_format",
    "rust_syntax",
    "schema",
];

/// Borrowed resolved path segments inspected against the boundary rules.
#[derive(Clone, Copy)]
pub(super) struct ResolvedPath<'a>(&'a [String]);

impl<'a> ResolvedPath<'a> {
    /// Borrows path segments for one boundary rule check.
    pub(super) fn new(segments: &'a [String]) -> Self {
        Self(segments)
    }

    /// Returns the path segments inspected by this check.
    pub(super) fn segments(self) -> &'a [String] {
        self.0
    }
}

/// Source location of a resolved path: its file label and module path.
#[derive(Clone, Copy)]
pub(super) struct PathSite<'a> {
    /// Label of the source being checked.
    pub(super) file: &'a str,
    /// Canonical module path where the path is written.
    pub(super) module: &'a [String],
}

/// Derives the canonical module path for a parsed source label.
///
/// The fifteen production sources live directly under `harness_plan`: `mod.rs`
/// names that module and every other `<stem>.rs` names its child module.
pub(super) fn source_module(file: &str) -> Vec<String> {
    let stem = file.strip_suffix(".rs").unwrap_or(file);
    let mut segments = vec!["harness_plan".to_owned()];
    if stem != "mod" {
        segments.push(stem.to_owned());
    }
    segments
}

/// Pops one module segment for each leading `super` in `path`.
fn strip_super_prefix<'a>(module: &[String], path: &'a [String]) -> (Vec<String>, &'a [String]) {
    let count = path
        .iter()
        .take_while(|segment| segment.as_str() == "super")
        .count();
    let mut base = module.to_vec();
    for _ in 0..count {
        base.pop();
    }
    let tail = path.get(count..).unwrap_or_default();
    (base, tail)
}

/// Normalizes a path written in `module` to segments below the crate root.
///
/// Only `crate`, `theoremc_core`, `self`, and `super` roots name this crate;
/// other roots may be external crates or local items and return `None`.
pub(super) fn crate_relative_segments(module: &[String], path: &[String]) -> Option<Vec<String>> {
    match path.first()?.as_str() {
        "crate" | "theoremc_core" => Some(path.get(1..).unwrap_or_default().to_vec()),
        "self" => Some(
            module
                .iter()
                .chain(path.get(1..).unwrap_or_default())
                .cloned()
                .collect(),
        ),
        "super" => {
            let (base, tail) = strip_super_prefix(module, path);
            Some(base.iter().chain(tail).cloned().collect())
        }
        _ => None,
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
    /// Source location of the path under inspection.
    site: PathSite<'a>,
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
        site: PathSite<'a>,
        findings: &'a mut Vec<String>,
        schema_leaves: &'a mut BTreeSet<String>,
        single_segment_crate_import: bool,
    ) -> Self {
        Self {
            site,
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
            check.site.file,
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
                check.site.file,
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
            check.site.file,
            path.0.join("::")
        ));
        return;
    };
    if FORBIDDEN_SCHEMA_TYPES.contains(&leaf.as_str())
        || !ALLOWED_SCHEMA_ITEMS.contains(&leaf.as_str())
    {
        check.findings.push(format!(
            "{}: schema item '{leaf}' is outside the shared leaf allow-list in {}",
            check.site.file,
            path.0.join("::")
        ));
    } else {
        check.schema_leaves.insert(leaf.clone());
    }
}

/// Reports a crate-internal module outside the shared allow-list.
///
/// `self` and `super` paths are normalized against the source module first, so
/// `use super::super::mangle::hash12;` in a child module of `harness_plan` is
/// checked as `crate::mangle::hash12`.
fn report_forbidden_internal_module(path: ResolvedPath<'_>, check: &mut PathCheck<'_>) {
    let Some(normalized) = crate_relative_segments(check.site.module, path.0) else {
        return;
    };
    let Some(module) = normalized.first() else {
        return;
    };
    if !ALLOWED_INTERNAL_MODULES.contains(&module.as_str()) {
        check.findings.push(format!(
            "{}: forbidden crate module '{module}' in path {}",
            check.site.file,
            path.0.join("::")
        ));
    }
}

/// Checks resolved path segments for forbidden crates, schema types, and leaves.
fn check_path_with(path: ResolvedPath<'_>, check: &mut PathCheck<'_>) {
    report_forbidden_crate(path, check);
    report_forbidden_internal_module(path, check);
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
    site: PathSite<'_>,
    findings: &mut Vec<String>,
    schema_leaves: &mut BTreeSet<String>,
) {
    let mut check = PathCheck::new(site, findings, schema_leaves, false);
    check_path_with(path, &mut check);
}

/// Checks a resolved import path, where a bare crate root is an import too.
pub(super) fn check_import_path(
    path: ResolvedPath<'_>,
    site: PathSite<'_>,
    findings: &mut Vec<String>,
    schema_leaves: &mut BTreeSet<String>,
) {
    let mut check = PathCheck::new(site, findings, schema_leaves, true);
    check_path_with(path, &mut check);
}

/// Reports a crate-internal glob import outside the shared module allow-list.
///
/// Glob imports bypass the ordinary import check, so a glob such as
/// `use crate::mangle::*;` or `use crate::*;` would otherwise pull
/// generated-identifier or schema items into scope unnoticed. Relative
/// `self` and `super` globs are normalized against the source module first.
pub(super) fn check_glob_internal_module(
    path: ResolvedPath<'_>,
    site: PathSite<'_>,
    findings: &mut Vec<String>,
) {
    let Some(normalized) = crate_relative_segments(site.module, path.0) else {
        return;
    };
    match normalized.first() {
        Some(module) if ALLOWED_INTERNAL_MODULES.contains(&module.as_str()) => {}
        Some(module) => findings.push(format!(
            "{}: forbidden crate module '{module}' in glob import {}",
            site.file,
            path.0.join("::")
        )),
        None => findings.push(format!(
            "{}: forbidden whole-crate glob import {}",
            site.file,
            path.0.join("::")
        )),
    }
}
