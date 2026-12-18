//! Import flattening, alias resolution, and path scanning for the boundary checker.
//!
//! Test support only. The scanner flattens `use` trees, resolves leading
//! import aliases, and walks every path in production types and expressions.

use std::collections::{BTreeMap, BTreeSet};

use syn::visit::{self, Visit};
use syn::{Path, Type, UseTree};

use super::boundary_rules::check_path;

/// One flattened `use` leaf: its full path, local alias, and glob flag.
#[derive(Debug, Clone)]
pub(super) struct ImportLeaf {
    /// Path segments below the crate root or leading module.
    pub(super) segments: Vec<String>,
    /// The name introduced locally, when the leaf is not a glob.
    pub(super) alias: Option<String>,
    /// Whether the leaf imported a glob.
    pub(super) is_glob: bool,
}

/// Collects every `use` tree in a parsed file.
#[derive(Default)]
pub(super) struct ImportScan {
    /// Flattened use leaves in source order.
    pub(super) leaves: Vec<ImportLeaf>,
}

impl<'ast> Visit<'ast> for ImportScan {
    fn visit_item_use(&mut self, item: &'ast syn::ItemUse) {
        collect_use_tree(&item.tree, &mut Vec::new(), &mut self.leaves);
    }
}

/// Flattens one use tree into full paths and local aliases.
fn collect_use_tree(tree: &UseTree, prefix: &mut Vec<String>, out: &mut Vec<ImportLeaf>) {
    match tree {
        UseTree::Path(path) => {
            prefix.push(path.ident.to_string());
            collect_use_tree(&path.tree, prefix, out);
            prefix.pop();
        }
        UseTree::Name(name) => {
            let mut segments = prefix.clone();
            let imported = name.ident.to_string();
            segments.push(imported.clone());
            out.push(ImportLeaf {
                segments,
                alias: Some(imported),
                is_glob: false,
            });
        }
        UseTree::Rename(rename) => {
            let mut segments = prefix.clone();
            segments.push(rename.ident.to_string());
            out.push(ImportLeaf {
                segments,
                alias: Some(rename.rename.to_string()),
                is_glob: false,
            });
        }
        UseTree::Glob(_) => out.push(ImportLeaf {
            segments: prefix.clone(),
            alias: None,
            is_glob: true,
        }),
        UseTree::Group(group) => {
            for item in &group.items {
                collect_use_tree(item, prefix, out);
            }
        }
    }
}

/// Resolves leading import aliases in a path, with a cycle guard.
pub(super) fn resolve_path(
    segments: &[String],
    aliases: &BTreeMap<String, Vec<String>>,
) -> Vec<String> {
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

/// Walks every path in a parsed file with the file's import aliases.
pub(super) struct PathScan<'a> {
    /// File label used in diagnostics.
    pub(super) file: &'a str,
    /// Resolved import aliases for this file.
    pub(super) aliases: &'a BTreeMap<String, Vec<String>>,
    /// Findings accumulated across files.
    pub(super) findings: &'a mut Vec<String>,
    /// Allow-listed schema leaves seen in this file.
    pub(super) schema_leaves: &'a mut BTreeSet<String>,
}

impl<'ast> Visit<'ast> for PathScan<'_> {
    fn visit_path(&mut self, path: &'ast Path) {
        let raw = path_segments(path);
        let resolved = resolve_path(&raw, self.aliases);
        check_path(&resolved, self.file, self.findings, self.schema_leaves);
        visit::visit_path(self, path);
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
    /// Resolved import aliases for the file.
    aliases: &'a BTreeMap<String, Vec<String>>,
    /// Resolved paths found in the type.
    paths: Vec<Vec<String>>,
}

impl<'ast> Visit<'ast> for TypePathScan<'_> {
    fn visit_path(&mut self, path: &'ast Path) {
        let raw = path_segments(path);
        self.paths.push(resolve_path(&raw, self.aliases));
        visit::visit_path(self, path);
    }
}

/// Returns the referenced type paths in one field type.
pub(super) fn type_paths(ty: &Type, aliases: &BTreeMap<String, Vec<String>>) -> Vec<Vec<String>> {
    let mut scan = TypePathScan {
        aliases,
        paths: Vec::new(),
    };
    scan.visit_type(ty);
    scan.paths
}

/// Collects local aliases from flattened use leaves.
pub(super) fn collect_aliases(leaves: &[ImportLeaf]) -> BTreeMap<String, Vec<String>> {
    let mut aliases = BTreeMap::new();
    for leaf in leaves {
        if let Some(alias) = &leaf.alias {
            aliases.insert(alias.clone(), leaf.segments.clone());
        }
    }
    aliases
}
