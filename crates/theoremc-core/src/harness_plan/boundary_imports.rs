//! Import flattening, alias resolution, and path scanning for the boundary checker.
//!
//! Test support only. The scanner flattens `use` trees, resolves leading
//! import aliases, and walks every path in production types and expressions.

use std::collections::{BTreeMap, BTreeSet};

use syn::visit::{self, Visit};
use syn::{Block, ItemMod, Path, Type, UseTree};

use super::boundary_rules::{PathSite, ResolvedPath, check_path};

/// One lexical scope frame: a scope identifier and whether it is a module.
#[derive(Debug, Clone, Copy)]
pub(super) struct ScopeFrame {
    /// Identifier used to key aliases declared in this scope.
    id: usize,
    /// Whether the frame is a module body, which hides outer module aliases.
    is_module: bool,
}

/// One flattened `use` leaf: its full path, local alias, and glob flag.
#[derive(Debug, Clone)]
pub(super) struct ImportLeaf {
    /// Path segments below the crate root or leading module.
    pub(super) segments: Vec<String>,
    /// The name introduced locally, when the leaf is not a glob.
    pub(super) alias: Option<String>,
    /// Whether the leaf imported a glob.
    pub(super) is_glob: bool,
    /// Whether the leaf names an absolute crate root: a leading `::` marker or
    /// an `extern crate` item.
    pub(super) is_absolute: bool,
    /// Lexical scope chain from the file root to the `use` item.
    pub(super) scope: Vec<ScopeFrame>,
    /// Canonical module path where the `use` item is written.
    pub(super) module: Vec<String>,
}

/// Lexical scope identifiers shared by the import, path, and field traversals.
pub(super) struct ScopeIds {
    /// Scope chain from root (`0`) to the current traversal node.
    chain: Vec<ScopeFrame>,
    /// Next identifier assigned to a nested scope.
    next: usize,
}

impl Default for ScopeIds {
    fn default() -> Self {
        Self {
            chain: vec![ScopeFrame {
                id: 0,
                is_module: true,
            }],
            next: 1,
        }
    }
}

impl ScopeIds {
    /// Enters one nested lexical scope, recording whether it is a module body.
    pub(super) fn enter(&mut self, is_module: bool) {
        let id = self.next;
        self.next += 1;
        self.chain.push(ScopeFrame { id, is_module });
    }

    /// Leaves the current lexical scope.
    pub(super) fn leave(&mut self) {
        let _ = self.chain.pop();
    }

    /// Returns the scope chain visible at the current node.
    pub(super) fn chain(&self) -> &[ScopeFrame] {
        &self.chain
    }
}

/// Collects every `use` tree in a parsed file with its lexical scope.
pub(super) struct ImportScan {
    /// Flattened use leaves in source order.
    pub(super) leaves: Vec<ImportLeaf>,
    /// Scope tracker matching the path traversal's scope identifiers.
    scopes: ScopeIds,
    /// Canonical module path of the node being visited.
    module: Vec<String>,
}

impl ImportScan {
    /// Builds an import scan rooted at `module`.
    pub(super) fn for_module(module: Vec<String>) -> Self {
        Self {
            leaves: Vec::new(),
            scopes: ScopeIds::default(),
            module,
        }
    }
}

impl<'ast> Visit<'ast> for ImportScan {
    fn visit_item_use(&mut self, item: &'ast syn::ItemUse) {
        let mut collector = UseTreeCollector {
            prefix: Vec::new(),
            is_absolute: item.leading_colon.is_some(),
            scope: self.scopes.chain(),
            module: &self.module,
            out: &mut self.leaves,
        };
        collector.collect(&item.tree);
    }

    fn visit_item_extern_crate(&mut self, item: &'ast syn::ItemExternCrate) {
        let imported = item.ident.to_string();
        let alias = item
            .rename
            .as_ref()
            .map_or_else(|| imported.clone(), |(_, rename)| rename.to_string());
        self.leaves.push(ImportLeaf {
            segments: vec![imported],
            alias: Some(alias),
            is_glob: false,
            is_absolute: true,
            scope: self.scopes.chain().to_vec(),
            module: self.module.clone(),
        });
    }

    fn visit_item_mod(&mut self, item: &'ast ItemMod) {
        self.module.push(item.ident.to_string());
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

/// Shared state for flattening one `use` tree into import leaves.
struct UseTreeCollector<'a> {
    /// Path segments collected below the leading item path.
    prefix: Vec<String>,
    /// Whether the item started with a leading `::` absolute path marker.
    is_absolute: bool,
    /// Lexical scope chain of the `use` item.
    scope: &'a [ScopeFrame],
    /// Canonical module path of the `use` item.
    module: &'a [String],
    /// Flattened leaves emitted into the destination.
    out: &'a mut Vec<ImportLeaf>,
}

impl UseTreeCollector<'_> {
    /// Flattens one use tree into full paths, local aliases, and lexical scope.
    fn collect(&mut self, tree: &UseTree) {
        match tree {
            UseTree::Path(path) => {
                self.prefix.push(path.ident.to_string());
                self.collect(&path.tree);
                self.prefix.pop();
            }
            UseTree::Name(name) => {
                let mut segments = self.prefix.clone();
                let imported = name.ident.to_string();
                segments.push(imported.clone());
                self.out.push(self.leaf(segments, Some(imported), false));
            }
            UseTree::Rename(rename) => {
                let mut segments = self.prefix.clone();
                segments.push(rename.ident.to_string());
                self.out
                    .push(self.leaf(segments, Some(rename.rename.to_string()), false));
            }
            UseTree::Glob(_) => self.out.push(self.leaf(self.prefix.clone(), None, true)),
            UseTree::Group(group) => {
                for item in &group.items {
                    self.collect(item);
                }
            }
        }
    }

    /// Builds one import leaf attached to the current `use` item's module.
    fn leaf(&self, segments: Vec<String>, alias: Option<String>, is_glob: bool) -> ImportLeaf {
        ImportLeaf {
            segments,
            alias,
            is_glob,
            is_absolute: self.is_absolute,
            scope: self.scope.to_vec(),
            module: self.module.to_vec(),
        }
    }
}

/// Import aliases grouped by lexical scope.
#[derive(Default)]
pub(super) struct AliasTable {
    /// Aliases declared in each scope identifier.
    by_scope: BTreeMap<usize, BTreeMap<String, Vec<String>>>,
}

impl AliasTable {
    /// Resolves a relative path using aliases visible along `scope`.
    ///
    /// A module frame hides aliases from enclosing modules, while blocks
    /// inherit aliases from their enclosing module and outer blocks. Absolute
    /// paths keep their written segments: a leading `::` selects an external
    /// crate root and cannot be shadowed by a local alias.
    pub(super) fn resolve(
        &self,
        scope: &[ScopeFrame],
        segments: &[String],
        is_absolute: bool,
    ) -> Vec<String> {
        if is_absolute {
            return segments.to_vec();
        }
        let mut aliases = BTreeMap::new();
        for frame in scope.iter().rev() {
            self.extend_scope_aliases(frame.id, &mut aliases);
            if frame.is_module {
                break;
            }
        }
        resolve_path(segments, &aliases)
    }

    /// Merges the aliases declared at `scope_id` into `aliases`, keeping
    /// entries from inner scopes that already shadow them.
    fn extend_scope_aliases(&self, scope_id: usize, aliases: &mut BTreeMap<String, Vec<String>>) {
        let Some(local) = self.by_scope.get(&scope_id) else {
            return;
        };
        for (name, target) in local {
            aliases
                .entry(name.clone())
                .or_insert_with(|| target.clone());
        }
    }
}

/// Resolves leading import aliases in a path, with a cycle guard.
fn resolve_path(segments: &[String], aliases: &BTreeMap<String, Vec<String>>) -> Vec<String> {
    let mut current = segments.to_vec();
    for _ in 0..8 {
        let Some(first) = current.first() else { break };
        let Some(target) = aliases.get(first) else {
            break;
        };
        // An item alias such as `use quote::quote;` names an item, not a module.
        if target.last() == Some(first) && current.len() > 1 {
            break;
        }
        let mut next = target.clone();
        if let Some(rest) = current.get(1..) {
            next.extend_from_slice(rest);
        }
        if next == current {
            break;
        }
        current = next;
    }
    current
}

/// Walks every path in a parsed file with the import aliases in scope.
pub(super) struct PathScan<'a> {
    /// Source label and enclosing module used in diagnostics.
    pub(super) site: PathSite<'a>,
    /// Canonical module path of the node being visited.
    module: Vec<String>,
    /// Lexically grouped import aliases for this file.
    pub(super) aliases: &'a AliasTable,
    /// Findings accumulated across files.
    pub(super) findings: &'a mut Vec<String>,
    /// Allow-listed schema leaves seen in this file.
    pub(super) schema_leaves: &'a mut BTreeSet<String>,
    /// Scope tracker matching `ImportScan`'s identifiers.
    scopes: ScopeIds,
}

impl<'a> PathScan<'a> {
    /// Builds a path scan for one parsed file rooted at `site`.
    pub(super) fn new(
        site: PathSite<'a>,
        aliases: &'a AliasTable,
        findings: &'a mut Vec<String>,
        schema_leaves: &'a mut BTreeSet<String>,
    ) -> Self {
        let module = site.module.to_vec();
        Self {
            site,
            module,
            aliases,
            findings,
            schema_leaves,
            scopes: ScopeIds::default(),
        }
    }
}

impl<'ast> Visit<'ast> for PathScan<'_> {
    fn visit_path(&mut self, path: &'ast Path) {
        let raw = path_segments(path);
        let resolved =
            self.aliases
                .resolve(self.scopes.chain(), &raw, path.leading_colon.is_some());
        let site = PathSite {
            file: self.site.file,
            module: &self.module,
        };
        check_path(
            ResolvedPath::new(&resolved),
            site,
            self.findings,
            self.schema_leaves,
        );
        visit::visit_path(self, path);
    }

    fn visit_item_mod(&mut self, item: &'ast ItemMod) {
        self.module.push(item.ident.to_string());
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

/// Converts a path to its identifier segments.
pub(super) fn path_segments(path: &Path) -> Vec<String> {
    path.segments
        .iter()
        .map(|segment| segment.ident.to_string())
        .collect()
}

/// Collects every path in a type expression, including generic arguments.
struct TypePathScan<'a> {
    /// Lexically grouped import aliases for the file.
    aliases: &'a AliasTable,
    /// Lexical scope chain of the type expression.
    scope: &'a [ScopeFrame],
    /// Resolved paths found in the type.
    paths: Vec<Vec<String>>,
}

impl<'ast> Visit<'ast> for TypePathScan<'_> {
    fn visit_path(&mut self, path: &'ast Path) {
        let raw = path_segments(path);
        self.paths.push(
            self.aliases
                .resolve(self.scope, &raw, path.leading_colon.is_some()),
        );
        visit::visit_path(self, path);
    }
}

/// Returns the referenced type paths in one field type using `scope`.
pub(super) fn type_paths(
    ty: &Type,
    aliases: &AliasTable,
    scope: &[ScopeFrame],
) -> Vec<Vec<String>> {
    let mut scan = TypePathScan {
        aliases,
        scope,
        paths: Vec::new(),
    };
    scan.visit_type(ty);
    scan.paths
}

/// Collects lexical aliases from flattened use leaves.
pub(super) fn collect_aliases(leaves: &[ImportLeaf]) -> AliasTable {
    let mut aliases = AliasTable::default();
    for leaf in leaves {
        if let Some(alias) = &leaf.alias {
            let scope = leaf.scope.last().map_or(0, |frame| frame.id);
            aliases
                .by_scope
                .entry(scope)
                .or_default()
                .insert(alias.clone(), leaf.segments.clone());
        }
    }
    aliases
}
