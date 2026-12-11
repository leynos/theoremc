//! A minimal reader and rewriter for the `[[package]]` entries of a Cargo lock file.
//!
//! The fixture lock contract compares three fields of each entry and nothing
//! else, so the reader stays small and dependency-free: the workspace has no
//! direct TOML parser, and adding one to read a file Cargo writes in a fixed
//! shape would be disproportionate.

use std::fmt::Write;

/// The text of a Cargo lock file.
///
/// A distinct type rather than `&str` so a caller cannot pass a package name
/// where the whole document belongs, and so the reader and rewriter share one
/// argument shape.
#[derive(Clone, Copy)]
pub struct LockText<'a>(pub &'a str);

impl<'a> LockText<'a> {
    /// Returns the wrapped text.
    #[must_use]
    pub const fn as_str(self) -> &'a str {
        self.0
    }
}

/// The name of one package in a Cargo lock file.
///
/// The rename pairs two of these, which keeps a template's root name and the
/// fixture's generated name from being transposed at a call site.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PackageName<'a>(pub &'a str);

impl<'a> PackageName<'a> {
    /// Returns the wrapped name.
    #[must_use]
    pub const fn as_str(self) -> &'a str {
        self.0
    }
}

/// One `[[package]]` entry of a Cargo lock file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LockPackage<'a> {
    /// The package name.
    pub name: &'a str,
    /// The locked version.
    pub version: &'a str,
    /// The registry or git source; `None` for a path package.
    pub source: Option<&'a str>,
}

/// Returns every `[[package]]` entry of `lock`, in file order.
///
/// Only `name`, `version` and `source` are read. A `dependencies` list, a
/// checksum and any other key are ignored, because the fixture contract asks
/// which packages a lock resolves and not what each entry records about them.
///
/// # Errors
///
/// Returns an error when an entry omits its name or version, which a lock Cargo
/// wrote cannot do; an unreadable lock must not read as an empty one.
pub fn lock_packages(lock: LockText<'_>) -> Result<Vec<LockPackage<'_>>, String> {
    let mut packages = Vec::new();
    let mut entry: Option<Entry<'_>> = None;
    for raw in lock.as_str().lines() {
        let trimmed = raw.trim();
        if trimmed == "[[package]]" {
            if let Some(complete) = entry.take() {
                packages.push(complete.finish()?);
            }
            entry = Some(Entry::default());
            continue;
        }
        if let Some(open) = entry.as_mut() {
            open.read(trimmed);
        }
    }
    if let Some(complete) = entry {
        packages.push(complete.finish()?);
    }
    Ok(packages)
}

/// The fields of one entry as they are read, before the entry is complete.
#[derive(Default)]
struct Entry<'a> {
    /// The entry's `name`, once its line has been read.
    name: Option<&'a str>,
    /// The entry's `version`, once its line has been read.
    version: Option<&'a str>,
    /// The entry's `source`, once its line has been read.
    source: Option<&'a str>,
}

impl<'a> Entry<'a> {
    /// Records `line` when it assigns one of the three fields this crate reads.
    ///
    /// The first assignment wins, so a `dependencies` string that happens to
    /// contain an `=` cannot overwrite a field the entry already stated.
    fn read(&mut self, line: &'a str) {
        for (key, slot) in [
            ("name", &mut self.name),
            ("version", &mut self.version),
            ("source", &mut self.source),
        ] {
            if slot.is_none()
                && let Some(value) = Self::assigned_string(line, key)
            {
                *slot = Some(value);
            }
        }
    }

    /// Returns the value of a `key = "value"` line.
    fn assigned_string(line: &'a str, key: &str) -> Option<&'a str> {
        let value = line
            .strip_prefix(key)?
            .trim_start()
            .strip_prefix('=')?
            .trim();
        value.strip_prefix('"')?.strip_suffix('"')
    }

    /// Returns the finished entry.
    ///
    /// # Errors
    ///
    /// Returns an error when the entry names no package or no version.
    fn finish(self) -> Result<LockPackage<'a>, String> {
        let name = self
            .name
            .ok_or_else(|| "lock entry has no name".to_owned())?;
        let version = self
            .version
            .ok_or_else(|| format!("lock entry {name} has no version"))?;
        Ok(LockPackage {
            name,
            version,
            source: self.source,
        })
    }
}

/// Returns `lock` with the path entry named `from` renamed to `to`.
///
/// A template's root entry records no `source`, which is what distinguishes it
/// from a registry package of the same name. Requiring exactly one such entry
/// keeps the rename from rewriting a dependency.
///
/// # Errors
///
/// Returns an error when no entry names `from`, when more than one does, or
/// when the only candidate records a source.
pub(super) fn with_renamed_root(
    lock: LockText<'_>,
    from: PackageName<'_>,
    to: PackageName<'_>,
) -> Result<String, String> {
    let packages = lock_packages(lock)?;
    let roots = packages
        .iter()
        .filter(|package| package.source.is_none() && package.name == from.as_str())
        .count();
    match roots {
        1 => {}
        0 => {
            return Err(format!(
                "fixture lock names no root package {:?}",
                from.as_str()
            ));
        }
        _ => {
            return Err(format!(
                "fixture lock names {:?} as a root package more than once",
                from.as_str()
            ));
        }
    }
    let target = root_line(lock, from)?;
    render_renamed(lock, target, to)
}

/// Returns the line index of the source-less entry that names `from`.
///
/// The entry is located by its block, so a registry package of the same name
/// elsewhere in the file is never chosen.
///
/// # Errors
///
/// Returns an error when no source-less entry names `from`.
fn root_line(lock: LockText<'_>, from: PackageName<'_>) -> Result<usize, String> {
    let marker = format!("name = \"{}\"", from.as_str());
    let lines: Vec<&str> = lock.as_str().lines().collect();
    let found = package_blocks(&lines).into_iter().find_map(|(start, end)| {
        let block = lines.get(start..end)?;
        let is_registry = block
            .iter()
            .any(|line| line.trim().starts_with("source = "));
        let offset = block.iter().position(|line| line.trim() == marker)?;
        (!is_registry).then_some(start + offset)
    });
    found.ok_or_else(|| format!("fixture lock names no root package {:?}", from.as_str()))
}

/// Returns `lock` with line `target` replaced by a `name` assignment for `to`.
///
/// # Errors
///
/// Returns an error when the replacement cannot be rendered.
fn render_renamed(
    lock: LockText<'_>,
    target: usize,
    to: PackageName<'_>,
) -> Result<String, String> {
    let mut rendered = String::with_capacity(lock.as_str().len());
    for (index, line) in lock.as_str().lines().enumerate() {
        if index == target {
            write!(rendered, "name = \"{}\"", to.as_str())
                .map_err(|error| format!("rendering the renamed root: {error}"))?;
        } else {
            rendered.push_str(line);
        }
        rendered.push('\n');
    }
    Ok(rendered)
}

/// Returns the `[[package]]` blocks of a lock as `[start, end)` line ranges.
fn package_blocks(lines: &[&str]) -> Vec<(usize, usize)> {
    let starts: Vec<usize> = lines
        .iter()
        .enumerate()
        .filter(|(_, line)| line.trim() == "[[package]]")
        .map(|(index, _)| index)
        .collect();
    starts
        .iter()
        .enumerate()
        .map(|(position, start)| {
            let end = starts.get(position + 1).copied().unwrap_or(lines.len());
            (*start, end)
        })
        .collect()
}

#[cfg(test)]
#[path = "lock_file_tests.rs"]
mod tests;
