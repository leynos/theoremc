//! AST-based boundary checker used by the harness plan's architecture tests.
//!
//! The checker reads production module sources with `syn`, collects imports and
//! aliases, walks every path in types and expressions, and builds a graph of
//! local field types so nested references are reviewed as well as direct ones.
//! It is test support only; no production code depends on it.

use std::collections::{BTreeMap, BTreeSet};

use syn::visit::{self, Visit};
use syn::{Block, File, Item, Type};

use super::boundary_fields::{FieldContext, check_field_type, field_type_identity};
use super::boundary_imports::{
    AliasTable, ImportLeaf, ImportScan, PathScan, ScopeIds, collect_aliases, type_paths,
};
use super::boundary_rules::{
    PathSite, ResolvedPath, check_glob_internal_module, check_import_path, check_path,
    source_module,
};

pub(super) use super::boundary_rules::{ALLOWED_SCHEMA_ITEMS, FORBIDDEN_CRATES};

/// One resolved field type occurrence awaiting identity resolution.
#[derive(Debug, Clone)]
struct FieldSite {
    /// Canonical identity of the type that declares the field.
    owner: String,
    /// Canonical module path where the field is declared.
    module: Vec<String>,
    /// Alias-resolved type path written in the field.
    path: Vec<String>,
}

/// Field-type graph collected from parsed modules.
#[derive(Debug, Default)]
struct FieldGraph {
    /// Canonical identities of declared local types.
    declarations: BTreeSet<String>,
    /// Canonical module paths seen in the parsed sources.
    modules: BTreeSet<String>,
    /// Alias-resolved field-type occurrences.
    sites: Vec<FieldSite>,
}

/// AST walker collecting local field types with their lexical scope.
struct FieldScan<'a> {
    /// File aliases resolved against each declaration's lexical scope.
    aliases: &'a AliasTable,
    /// Scope tracker matching `ImportScan`'s identifier assignment order.
    scopes: ScopeIds,
    /// Canonical module path of the node being visited.
    module: Vec<String>,
    /// Destination field graph.
    graph: &'a mut FieldGraph,
}

impl FieldScan<'_> {
    /// Builds the canonical identity for a type declared in the current module.
    fn identity(&self, name: &str) -> String {
        let mut segments = self.module.clone();
        segments.push(name.to_owned());
        segments.join("::")
    }

    /// Records the resolved type paths of one field against its owner identity.
    fn record(&mut self, owner: &str, ty: &Type) {
        let paths = type_paths(ty, self.aliases, self.scopes.chain());
        self.graph.declarations.insert(owner.to_owned());
        for path in paths {
            self.graph.sites.push(FieldSite {
                owner: owner.to_owned(),
                module: self.module.clone(),
                path,
            });
        }
    }

    /// Registers a declaration identity even when it declares no fields.
    fn register(&mut self, owner: &str) {
        self.graph.declarations.insert(owner.to_owned());
    }

    /// Records every field type in `fields` against its owner identity.
    fn record_fields<'a>(&mut self, owner: &str, fields: impl Iterator<Item = &'a syn::Field>) {
        self.register(owner);
        for field in fields {
            self.record(owner, &field.ty);
        }
    }
}

impl<'ast> Visit<'ast> for FieldScan<'_> {
    fn visit_item(&mut self, item: &'ast Item) {
        match item {
            Item::Struct(item_struct) => {
                let owner = self.identity(&item_struct.ident.to_string());
                self.record_fields(&owner, item_struct.fields.iter());
            }
            Item::Enum(item_enum) => {
                let owner = self.identity(&item_enum.ident.to_string());
                let fields = item_enum
                    .variants
                    .iter()
                    .flat_map(|variant| variant.fields.iter());
                self.record_fields(&owner, fields);
            }
            Item::Union(item_union) => {
                let owner = self.identity(&item_union.ident.to_string());
                self.record_fields(&owner, item_union.fields.named.iter());
            }
            Item::Type(item_type) => {
                let owner = self.identity(&item_type.ident.to_string());
                self.record(&owner, &item_type.ty);
            }
            _ => {}
        }
        // Recurse in the same order as `ImportScan` so scope identifiers stay
        // aligned with the import and path traversals.
        visit::visit_item(self, item);
    }

    fn visit_item_mod(&mut self, item: &'ast syn::ItemMod) {
        self.module.push(item.ident.to_string());
        self.graph.modules.insert(self.module.join("::"));
        self.scopes.enter(true);
        visit::visit_item_mod(self, item);
        self.scopes.leave();
        self.module.pop();
    }

    fn visit_block(&mut self, block: &'ast Block) {
        self.scopes.enter(false);
        visit::visit_block(self, block);
        self.scopes.leave();
    }
}

/// One parsed source with its flattened imports and resolved aliases.
struct ParsedSource {
    /// The file label used in findings.
    file: String,
    /// Canonical module path named by the file label.
    module: Vec<String>,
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
    let module = source_module(file);
    let mut imports = ImportScan::for_module(module.clone());
    imports.visit_file(&syntax);
    let aliases = collect_aliases(&imports.leaves);
    Some(ParsedSource {
        file: file.to_owned(),
        module,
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
    /// Canonical type identity -> canonical local type identities it references.
    field_graph: BTreeMap<String, BTreeSet<String>>,
    /// Canonical identities of every type declared in the scanned sources.
    declarations: BTreeSet<String>,
    /// Canonical module paths declared in the scanned sources.
    declared_modules: BTreeSet<String>,
    /// Alias-resolved field-type occurrences awaiting identity resolution.
    field_sites: Vec<FieldSite>,
}

impl BoundaryReport {
    /// Records a forbidden glob import when `resolved` names one.
    fn check_glob_import(&mut self, site: PathSite<'_>, resolved: &[String]) {
        let forbidden = resolved
            .first()
            .is_some_and(|first| FORBIDDEN_CRATES.contains(&first.as_str()))
            || resolved.iter().any(|segment| segment == "schema");
        if forbidden {
            self.findings.push(format!(
                "{}: forbidden glob import {}",
                site.file,
                resolved.join("::")
            ));
            return;
        }
        check_glob_internal_module(ResolvedPath::new(resolved), site, &mut self.findings);
    }

    /// Checks one file's flattened imports against the boundary rules.
    fn check_imports(&mut self, file: &str, leaves: &[ImportLeaf], aliases: &AliasTable) {
        for leaf in leaves {
            let resolved = aliases.resolve(&leaf.scope, &leaf.segments, leaf.is_absolute);
            let site = PathSite {
                file,
                module: &leaf.module,
            };
            if leaf.is_glob {
                self.check_glob_import(site, &resolved);
                continue;
            }
            check_import_path(
                ResolvedPath::new(&resolved),
                site,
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
        let site = PathSite {
            file: &parsed.file,
            module: &parsed.module,
        };
        let mut scan = PathScan::new(
            site,
            &parsed.aliases,
            &mut self.findings,
            &mut self.schema_leaves,
        );
        scan.visit_file(&parsed.syntax);
    }

    /// Merges one parsed source's field graph into the report.
    fn collect_field_graph(&mut self, parsed: &ParsedSource) {
        let mut graph = FieldGraph::default();
        let mut scan = FieldScan {
            aliases: &parsed.aliases,
            scopes: ScopeIds::default(),
            module: parsed.module.clone(),
            graph: &mut graph,
        };
        scan.visit_file(&parsed.syntax);
        self.declarations.extend(graph.declarations);
        self.declared_modules.extend(graph.modules);
        self.field_sites.extend(graph.sites);
    }

    /// Checks every resolved field-type path against the boundary rules.
    fn check_field_paths(&mut self) {
        self.field_graph = self
            .declarations
            .iter()
            .cloned()
            .map(|identity| (identity, BTreeSet::new()))
            .collect();
        for site in &self.field_sites {
            let resolved = ResolvedPath::new(&site.path);
            let context = FieldContext {
                owner: &site.owner,
                module: &site.module,
                known_types: &self.declarations,
                declared_modules: &self.declared_modules,
            };
            let path_site = PathSite {
                file: &site.owner,
                module: &site.module,
            };
            check_path(
                resolved,
                path_site,
                &mut self.findings,
                &mut self.schema_leaves,
            );
            let declared = field_type_identity(&site.module, &site.path, &self.declared_modules)
                .filter(|identity| self.declarations.contains(identity));
            if let Some(identity) = declared {
                self.field_graph
                    .entry(site.owner.clone())
                    .or_default()
                    .insert(identity);
            }
            check_field_type(resolved, &context, &mut self.findings);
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
