//! Prepares deterministic suites without performing output writes.
use crate::{CargoDirectives, PrepareError, WriteError, WriteOutcome};
use camino::{Utf8Path, Utf8PathBuf};
use cap_std::fs_utf8::Dir;

/// Rendered suite and its ordered discovery inputs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreparedSuite {
    /// Generated Rust source.
    contents: String,
    /// Sorted theorem paths.
    files: Vec<Utf8PathBuf>,
    /// Directory watches followed by theorem paths.
    rerun: Vec<Utf8PathBuf>,
}
/// Discovers and renders a crate without writing to its output directory.
///
/// # Examples
/// ```no_run
/// # fn example(root: &cap_std::fs_utf8::Dir) -> Result<(), theoremc_build::PrepareError> {
/// let suite = theoremc_build::prepare_suite(root)?;
/// assert_eq!(suite.has_theorems(), suite.theorem_files().next().is_some(),
///            "presence must match the discovered paths");
/// # Ok(()) }
/// ```
/// # Errors
/// Returns a classified traversal error for inaccessible or invalid entries.
pub fn prepare_suite(crate_root: &Dir) -> Result<PreparedSuite, PrepareError> {
    let discovery = crate::discovery::discover_theorem_inputs(crate_root)?;
    let files: Vec<_> = discovery.theorem_files().map(ToOwned::to_owned).collect();
    Ok(PreparedSuite {
        contents: render_theorem_suite(files.iter().map(Utf8PathBuf::as_path)),
        files,
        rerun: discovery.rerun_paths().map(ToOwned::to_owned).collect(),
    })
}
impl PreparedSuite {
    /// Returns generated Rust, including its terminating newline.
    ///
    /// ```text
    /// suite.contents() // "theorem_file!(\"theorems/a.theorem\");\n"
    /// ```
    #[must_use]
    pub fn contents(&self) -> &str {
        &self.contents
    }
    /// Reports whether any theorem was discovered.
    ///
    /// ```text
    /// empty_suite.has_theorems() // false
    /// ```
    #[must_use]
    pub const fn has_theorems(&self) -> bool {
        !self.files.is_empty()
    }
    /// Iterates theorem paths in segment order.
    ///
    /// ```text
    /// suite.theorem_files().next() // Some("theorems/a.theorem")
    /// ```
    pub fn theorem_files(&self) -> impl Iterator<Item = &Utf8Path> {
        self.files.iter().map(Utf8PathBuf::as_path)
    }
    /// Iterates directory watches followed by theorem files.
    ///
    /// ```text
    /// empty_suite.rerun_paths() // ["theorems"]
    /// ```
    pub fn rerun_paths(&self) -> impl Iterator<Item = &Utf8Path> {
        self.rerun.iter().map(Utf8PathBuf::as_path)
    }
    /// Renders the complete successful Cargo directive block.
    ///
    /// ```text
    /// suite.cargo_directives().lines() // cfg declaration, watches, warnings
    /// ```
    #[must_use]
    pub fn cargo_directives(&self) -> CargoDirectives {
        CargoDirectives::new(self.has_theorems(), self.rerun_paths())
    }
    /// Atomically replaces the suite when the existing bytes differ.
    ///
    /// Callers must exclusively own the output directory during this call.
    /// The reserved `.theorem_suite.rs.tmp` entry is unlinked on changed writes
    /// so interrupted attempts can recover. Symbolic links are never followed
    /// during that cleanup and directories are preserved.
    ///
    /// ```text
    /// suite.write_to(&output_dir)? // Written, then Unchanged on repetition
    /// ```
    /// # Errors
    /// Returns the failed output operation without hiding its cause.
    pub fn write_to(&self, out_dir: &Dir) -> Result<WriteOutcome, WriteError> {
        crate::write::write(out_dir, &self.contents)
    }
}
/// Produces one macro call per path, or a newline for an empty suite.
fn render_theorem_suite<'a>(paths: impl IntoIterator<Item = &'a Utf8Path>) -> String {
    let mut output = String::new();
    for path in paths {
        output.push_str("theorem_file!(\"");
        output.push_str(&crate::escape::esc(path.as_str()));
        output.push_str("\");\n");
    }
    if output.is_empty() {
        output.push('\n');
    }
    output
}
#[cfg(test)]
#[path = "suite_tests.rs"]
mod tests;
