//! The shared fixture target directory and its sources directory.
//!
//! Fixture crates build into one warm directory under the caller's
//! `CARGO_TARGET_DIR` so third-party dependencies compile once per run, and
//! their generated sources live inside that directory so `cargo clean` removes
//! both. The selector is split by effect: [`fixture_target_path`] is the pure
//! query, and [`ensure_fixture_target_dir`] creates and canonicalizes the
//! directory. This module holds this suite's only ambient read of
//! `CARGO_TARGET_DIR`, annotated at its boundary.

use camino::{Utf8Path, Utf8PathBuf};
use cap_std::{ambient_authority, fs_utf8::Dir};

/// Returns the repository checkout, which is two levels above this crate.
pub(super) fn repository_root() -> Utf8PathBuf {
    let crate_dir = Utf8Path::new(env!("CARGO_MANIFEST_DIR"));
    crate_dir
        .ancestors()
        .nth(2)
        .unwrap_or(crate_dir)
        .to_path_buf()
}

/// Creates and returns the absolute target directory shared by every fixture
/// crate.
///
/// It sits inside the caller's `CARGO_TARGET_DIR` when one is exported, else
/// inside the repository's `target`, so it is warm on a second run and `cargo
/// clean` removes it. The name says "ensure" because the call creates the
/// directory as well as resolving it. This is the composition of the one
/// ambient read with the pure selector, so a test can exercise the selector
/// from an explicit base.
///
/// # Errors
///
/// Returns an error when the directory cannot be created or its path resolved.
pub fn ensure_shared_target_dir() -> Result<Utf8PathBuf, String> {
    ensure_fixture_target_dir(ambient_target_base().as_deref())
}

/// The directory name, under the shared target, that holds fixture sources.
///
/// `suffix_is_taken` scans exactly this layout's sibling `debug/build`, so the
/// sources directory cannot be mistaken for a generated build directory.
const SOURCES_DIR_NAME: &str = "sources";

/// Reads the host's `CARGO_TARGET_DIR`, if the caller exported one.
///
/// Fixture crates must build into the target directory the host Cargo
/// invocation is using, or the warm artefacts they rely on sit somewhere the
/// build never looks. This is the test suite's one environment read for that
/// value; everything downstream receives the base explicitly.
#[expect(
    clippy::disallowed_methods,
    reason = "fixture crates must share the target directory the host Cargo invocation is using, so the helper reads the ambient CARGO_TARGET_DIR at this boundary"
)]
fn ambient_target_base() -> Option<Utf8PathBuf> {
    std::env::var("CARGO_TARGET_DIR")
        .ok()
        .map(Utf8PathBuf::from)
}

/// Creates and returns the directory every fixture crate's sources live in.
///
/// The sources live inside the shared target rather than in `$TMPDIR` so that
/// `cargo clean` removes them with the artefacts they produced, and so that an
/// interrupted run cannot leave fixture crates behind in a directory the build
/// tool never cleans.
///
/// # Errors
///
/// Returns an error when the directory cannot be created or its path resolved.
pub fn ensure_shared_target_sources_dir() -> Result<Utf8PathBuf, String> {
    let directory = ensure_shared_target_dir()?.join(SOURCES_DIR_NAME);
    Dir::create_ambient_dir_all(&directory, ambient_authority())
        .map_err(|error| error.to_string())?;
    directory
        .canonicalize_utf8()
        .map_err(|error| error.to_string())
}

/// Returns the path of the shared fixture target inside `base`, or inside the
/// repository `target` when no base was supplied.
///
/// This is the query half of the selector: it joins paths and touches no
/// filesystem, so a caller can inspect the choice without creating anything.
pub fn fixture_target_path(base: Option<&Utf8Path>) -> Utf8PathBuf {
    let resolved_base =
        base.map_or_else(|| repository_root().join("target"), Utf8Path::to_path_buf);
    resolved_base.join("theoremc-fixture-builds")
}

/// Creates the shared fixture target inside `base` and returns its canonical
/// path.
///
/// A relative base is resolved against the current directory and the result is
/// canonicalized, so child Cargo invocations receive one absolute path however
/// the caller spelled it. Unlike [`fixture_target_path`], this command writes
/// to the filesystem.
///
/// # Errors
///
/// Returns an error when the directory cannot be created or canonicalized.
pub fn ensure_fixture_target_dir(base: Option<&Utf8Path>) -> Result<Utf8PathBuf, String> {
    let directory = fixture_target_path(base);
    Dir::create_ambient_dir_all(&directory, ambient_authority())
        .map_err(|error| error.to_string())?;
    directory
        .canonicalize_utf8()
        .map_err(|error| error.to_string())
}

#[cfg(test)]
#[path = "fixture_target_tests.rs"]
mod tests;
