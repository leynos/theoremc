//! AST-based boundary checker used by the harness plan's architecture tests.
//!
//! The checker reads production module sources with `syn`, collects imports and
//! aliases, walks every path in types and expressions, and builds a graph of
//! local field types so nested references are reviewed as well as direct ones.
//! It is test support only; no production code depends on it.

use std::collections::{BTreeMap, BTreeSet};

use syn::visit::Visit;
use syn::{File, Item, Type};

use super::boundary_imports::{
    ImportLeaf, ImportScan, PathScan, collect_aliases, resolve_path, type_paths,
};
use super::boundary_rules::check_path;

pub(super) use super::boundary_rules::{ALLOWED_SCHEMA_ITEMS, FORBIDDEN_CRATES};

/// Field-type graph collected from parsed modules.
#[derive(Debug, Default)]
struct FieldGraph {
    /// Local type -> referenced local type names.
    edges: BTreeMap<String, BTreeSet<String>>,
    /// Local type -> resolved paths in its field types.
    paths: BTreeMap<String, Vec<Vec<String>>>,
}

impl FieldGraph {
    /// Records the resolved type paths of one field against its owner type.
    fn record(&mut self, owner: &str, ty: &Type, aliases: &BTreeMap<String, Vec<String>>) {
        let paths = type_paths(ty, aliases);
        let entry = self.edges.entry(owner.to_owned()).or_default();
        let field_entry = self.paths.entry(owner.to_owned()).or_default();
        for path in paths {
            if let Some(last) = path.last() {
                entry.insert(last.clone());
            }
            field_entry.push(path);
        }
    }

    /// Records all fields of a struct or enum variant.
    fn record_fields(
        &mut self,
        owner: &str,
        fields: &syn::Fields,
        aliases: &BTreeMap<String, Vec<String>>,
    ) {
        for field in fields {
            self.record(owner, &field.ty, aliases);
        }
    }

    /// Records all variants' fields of an enum.
    fn record_variants(
        &mut self,
        owner: &str,
        variants: &syn::punctuated::Punctuated<syn::Variant, syn::token::Comma>,
        aliases: &BTreeMap<String, Vec<String>>,
    ) {
        for variant in variants {
            self.record_fields(owner, &variant.fields, aliases);
        }
    }

    /// Records all named fields of a union or struct payload.
    fn record_named_fields(
        &mut self,
        owner: &str,
        fields: &syn::punctuated::Punctuated<syn::Field, syn::token::Comma>,
        aliases: &BTreeMap<String, Vec<String>>,
    ) {
        for field in fields {
            self.record(owner, &field.ty, aliases);
        }
    }

    /// Collects fields declared on local structs, enums, unions, and aliases.
    fn collect(&mut self, file: &File, aliases: &BTreeMap<String, Vec<String>>) {
        for item in &file.items {
            match item {
                Item::Struct(item_struct) => {
                    let owner = item_struct.ident.to_string();
                    self.record_fields(&owner, &item_struct.fields, aliases);
                }
                Item::Enum(item_enum) => {
                    let owner = item_enum.ident.to_string();
                    self.record_variants(&owner, &item_enum.variants, aliases);
                }
                Item::Union(item_union) => {
                    let owner = item_union.ident.to_string();
                    self.record_named_fields(&owner, &item_union.fields.named, aliases);
                }
                Item::Type(item_type) => {
                    let owner = item_type.ident.to_string();
                    self.record(&owner, &item_type.ty, aliases);
                }
                _ => {}
            }
        }
    }
}

/// Boundary inspection result over a set of parsed sources.
#[derive(Debug, Default)]
pub(super) struct BoundaryReport {
    /// All violations found, sorted and deduplicated.
    pub(super) findings: Vec<String>,
    /// Allow-listed schema leaves imported by production sources.
    pub(super) schema_leaves: BTreeSet<String>,
    /// Local type -> referenced type names.
    field_graph: BTreeMap<String, BTreeSet<String>>,
    /// Local type -> resolved paths in its field types.
    field_paths: BTreeMap<String, Vec<Vec<String>>>,
}

impl BoundaryReport {
    /// Records a forbidden glob import when `resolved` names one.
    fn check_glob_import(&mut self, file: &str, resolved: &[String]) {
        let forbidden = resolved
            .first()
            .is_some_and(|first| FORBIDDEN_CRATES.contains(&first.as_str()))
            || resolved.iter().any(|segment| segment == "schema");
        if forbidden {
            self.findings.push(format!(
                "{file}: forbidden glob import {}",
                resolved.join("::")
            ));
        }
    }

    /// Checks one file's flattened imports against the boundary rules.
    fn check_imports(
        &mut self,
        file: &str,
        leaves: &[ImportLeaf],
        aliases: &BTreeMap<String, Vec<String>>,
    ) {
        for leaf in leaves {
            let resolved = resolve_path(&leaf.segments, aliases);
            if leaf.is_glob {
                self.check_glob_import(file, &resolved);
                continue;
            }
            check_path(&resolved, file, &mut self.findings, &mut self.schema_leaves);
        }
    }

    /// Parses and inspects the given `(name, source)` pairs.
    pub(super) fn from_sources(sources: &[(&str, &str)]) -> Self {
        let mut report = Self::default();
        let mut parsed_files = Vec::new();
        for (file, source) in sources {
            let parsed = match syn::parse_file(source) {
                Ok(parsed) => parsed,
                Err(error) => {
                    report
                        .findings
                        .push(format!("{file}: failed to parse: {error}"));
                    continue;
                }
            };
            let mut imports = ImportScan::default();
            imports.visit_file(&parsed);
            let aliases = collect_aliases(&imports.leaves);
            report.check_imports(file, &imports.leaves, &aliases);
            parsed_files.push(((*file).to_owned(), aliases, parsed));
        }
        for (file, aliases, parsed) in &parsed_files {
            let mut scan = PathScan {
                file,
                aliases,
                findings: &mut report.findings,
                schema_leaves: &mut report.schema_leaves,
            };
            scan.visit_file(parsed);
            let mut graph = FieldGraph::default();
            graph.collect(parsed, aliases);
            for (owner, targets) in graph.edges {
                report.field_graph.entry(owner).or_default().extend(targets);
            }
            for (owner, paths) in graph.paths {
                report.field_paths.entry(owner).or_default().extend(paths);
            }
        }
        for (owner, paths) in &report.field_paths {
            for path in paths {
                check_path(path, owner, &mut report.findings, &mut report.schema_leaves);
            }
        }
        report.findings.sort();
        report.findings.dedup();
        report
    }

    /// Returns the transitive local-type closure reachable from `root`.
    pub(super) fn reachable_types(&self, root: &str) -> BTreeSet<String> {
        let mut seen = BTreeSet::new();
        let mut pending = vec![root.to_owned()];
        while let Some(current) = pending.pop() {
            if !seen.insert(current.clone()) {
                continue;
            }
            if let Some(edges) = self.field_graph.get(&current) {
                pending.extend(
                    edges
                        .iter()
                        .filter(|edge| self.field_graph.contains_key(*edge))
                        .cloned(),
                );
            }
        }
        seen
    }
}
