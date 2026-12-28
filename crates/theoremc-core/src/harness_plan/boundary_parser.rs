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
    AliasTable, ImportLeaf, ImportScan, PathScan, collect_aliases, type_paths,
};
use super::boundary_rules::{ResolvedPath, check_import_path, check_path};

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
    fn record(&mut self, owner: &str, ty: &Type, aliases: &AliasTable) {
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

    /// Registers an owner type even when it declares no fields.
    fn register(&mut self, owner: &str) {
        self.edges.entry(owner.to_owned()).or_default();
    }

    /// Records every field type in `fields` against its owner type.
    fn record_fields<'a>(
        &mut self,
        owner: &str,
        fields: impl Iterator<Item = &'a syn::Field>,
        aliases: &AliasTable,
    ) {
        self.register(owner);
        for field in fields {
            self.record(owner, &field.ty, aliases);
        }
    }

    /// Collects fields declared on local structs, enums, unions, and aliases.
    fn collect(&mut self, file: &File, aliases: &AliasTable) {
        for item in &file.items {
            match item {
                Item::Struct(item_struct) => {
                    let owner = item_struct.ident.to_string();
                    self.record_fields(&owner, item_struct.fields.iter(), aliases);
                }
                Item::Enum(item_enum) => {
                    let owner = item_enum.ident.to_string();
                    let fields = item_enum
                        .variants
                        .iter()
                        .flat_map(|variant| variant.fields.iter());
                    self.record_fields(&owner, fields, aliases);
                }
                Item::Union(item_union) => {
                    let owner = item_union.ident.to_string();
                    self.record_fields(&owner, item_union.fields.named.iter(), aliases);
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

/// One parsed source with its flattened imports and resolved aliases.
struct ParsedSource {
    /// The file label used in findings.
    file: String,
    /// The parsed syntax tree.
    syntax: File,
    /// Flattened use leaves in source order.
    leaves: Vec<ImportLeaf>,
    /// Lexically resolved import aliases.
    aliases: AliasTable,
}

/// Parses one source and records a finding when it cannot be parsed.
fn parse_source(file: &str, source: &str, findings: &mut Vec<String>) -> Option<ParsedSource> {
    let syntax = match syn::parse_file(source) {
        Ok(syntax) => syntax,
        Err(error) => {
            findings.push(format!("{file}: failed to parse: {error}"));
            return None;
        }
    };
    let mut imports = ImportScan::default();
    imports.visit_file(&syntax);
    let aliases = collect_aliases(&imports.leaves);
    Some(ParsedSource {
        file: file.to_owned(),
        syntax,
        leaves: imports.leaves,
        aliases,
    })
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
    fn check_imports(&mut self, file: &str, leaves: &[ImportLeaf], aliases: &AliasTable) {
        for leaf in leaves {
            let resolved = aliases.resolve(&leaf.scope, &leaf.segments, leaf.is_absolute);
            if leaf.is_glob {
                self.check_glob_import(file, &resolved);
                continue;
            }
            check_import_path(
                ResolvedPath::new(&resolved),
                file,
                &mut self.findings,
                &mut self.schema_leaves,
            );
        }
    }

    /// Inspects one parsed source, updating findings and the field graph.
    fn inspect_source(&mut self, parsed: &ParsedSource) {
        self.check_imports(&parsed.file, &parsed.leaves, &parsed.aliases);
        self.scan_paths(parsed);
        self.collect_field_graph(parsed);
    }

    /// Walks every path in one parsed source.
    fn scan_paths(&mut self, parsed: &ParsedSource) {
        let mut scan = PathScan::new(
            &parsed.file,
            &parsed.aliases,
            &mut self.findings,
            &mut self.schema_leaves,
        );
        scan.visit_file(&parsed.syntax);
    }

    /// Merges one parsed source's field graph into the report.
    fn collect_field_graph(&mut self, parsed: &ParsedSource) {
        let mut graph = FieldGraph::default();
        graph.collect(&parsed.syntax, &parsed.aliases);
        for (owner, targets) in graph.edges {
            self.field_graph.entry(owner).or_default().extend(targets);
        }
        for (owner, paths) in graph.paths {
            self.field_paths.entry(owner).or_default().extend(paths);
        }
    }

    /// Checks every resolved field-type path against the boundary rules.
    fn check_field_paths(&mut self) {
        for (owner, paths) in &self.field_paths {
            for path in paths {
                check_path(
                    ResolvedPath::new(path),
                    owner,
                    &mut self.findings,
                    &mut self.schema_leaves,
                );
            }
        }
    }

    /// Parses and inspects the given `(name, source)` pairs.
    pub(super) fn from_sources(sources: &[(&str, &str)]) -> Self {
        let mut report = Self::default();
        let parsed_sources: Vec<_> = sources
            .iter()
            .filter_map(|(file, source)| parse_source(file, source, &mut report.findings))
            .collect();
        for parsed in &parsed_sources {
            report.inspect_source(parsed);
        }
        report.check_field_paths();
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
