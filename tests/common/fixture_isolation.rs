//! Isolation helpers for fixture crates built by integration tests.
//!
//! Fixture crates share one warm target directory so third-party dependencies
//! compile once per warm target rather than once per fixture, and keep their own
//! artefacts apart through unique package names. A `cargo clean`, or a different
//! `CARGO_TARGET_DIR`, starts a new target; that is the unit the reuse is
//! measured over. These helpers decide the target directory, the sources
//! directory, the package name and the lock a fixture starts from;
//! `fixture_crate` owns everything else.

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use camino::{Utf8Path, Utf8PathBuf};
use cap_std::{ambient_authority, fs_utf8::Dir};

/// The workspace's resolved dependency graph, copied into every fixture crate.
///
/// Without it each fixture resolves the registry afresh, so two fixtures can
/// resolve a crate to different versions and compile different units. Seeding
/// the lock makes them resolve to the versions the workspace already built, so
/// the units a fixture compiles match across fixtures and the shared target
/// directory reuses them instead of starting cold.
pub(super) const WORKSPACE_LOCK: &str = include_str!("../../Cargo.lock");

/// Counts fixtures in this process, so package names stay unique within it.
static FIXTURE_SEQUENCE: AtomicU64 = AtomicU64::new(0);

/// Returns a short suffix that is unlikely to clash with any other fixture's.
///
/// Three parts make a clash unlikely: the process id separates processes that
/// run at once, the sequence number separates fixtures within a process, and
/// the clock's low 16 bits separate runs that reuse a process id. They do not
/// make it impossible, because the clock bits wrap; `first_unused_suffix`
/// closes that gap by refusing a suffix the shared target already holds build
/// directories for.
pub(super) fn unique_suffix() -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_nanos());
    let clock = u32::try_from(nanos & 0xffff).unwrap_or(0);
    let sequence = FIXTURE_SEQUENCE.fetch_add(1, Ordering::Relaxed);
    format!("{:x}_{sequence:x}_{clock:04x}", std::process::id())
}

/// Returns the first suffix `in_use` does not report as taken.
///
/// A name is taken when the shared target already holds build directories for
/// it, left by an earlier process whose id was reused. Checking the directory
/// makes a name safe by construction instead of by probability.
///
/// # Errors
///
/// Returns the first error `in_use` reports: a scan that failed cannot say a
/// name is free.
pub(super) fn first_unused_suffix(
    mut next: impl FnMut() -> String,
    mut in_use: impl FnMut(&str) -> Result<bool, String>,
) -> Result<String, String> {
    loop {
        let suffix = next();
        if !in_use(&suffix)? {
            return Ok(suffix);
        }
    }
}

/// Returns whether `target_dir` already holds build directories for `suffix`,
/// in the classic layout (`build/fx_<suffix>-<hash>`) or the newer one
/// (`build/fx_<suffix>/<hash>`).
///
/// # Errors
///
/// Returns an error when the build directory exists but cannot be read; a build
/// directory that does not exist yet holds nothing.
pub(super) fn suffix_is_taken(target_dir: &Utf8Path, suffix: &str) -> Result<bool, String> {
    let package = format!("fx_{suffix}");
    let prefix = format!("{package}-");
    let build = match Dir::open_ambient_dir(target_dir.join("debug/build"), ambient_authority()) {
        Ok(build) => build,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(false),
        Err(error) => return Err(error.to_string()),
    };
    for listing in build.entries().map_err(|error| error.to_string())? {
        let name = listing
            .and_then(|found| found.file_name())
            .map_err(|error| error.to_string())?;
        if name.starts_with(&prefix) || name == package {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Reads the value of a `name = "..."` line.
fn quoted_name(line: &str) -> Option<&str> {
    let value = line
        .trim()
        .strip_prefix("name")?
        .trim_start()
        .strip_prefix('=')?
        .trim();
    value.strip_prefix('"')?.strip_suffix('"')
}

/// Names the `[package]` after *suffix* and returns the manifest and the name.
///
/// Fixtures share one target directory, so two fixtures with the same package
/// name would share build directories and a test could read another fixture's
/// generated suite. The name is short on purpose: Kani writes a file named
/// after the crate and the proof harness, and a long crate name pushed that
/// file name past the filesystem limit. Only the first `name` inside
/// `[package]` changes.
pub(super) fn with_unique_package_name(
    manifest: &str,
    suffix: &str,
) -> Result<(String, String), String> {
    let mut in_package = false;
    let mut unique = None;
    let mut lines = Vec::new();
    for line in manifest.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('[') {
            in_package = trimmed == "[package]";
        }
        match quoted_name(line).filter(|_| in_package && unique.is_none()) {
            Some(_) => {
                let name = format!("fx_{suffix}");
                lines.push(format!("name = \"{name}\""));
                unique = Some(name);
            }
            None => lines.push(line.to_owned()),
        }
    }
    let name = unique.ok_or_else(|| "fixture manifest must name its package".to_owned())?;
    Ok((format!("{}\n", lines.join("\n")), name))
}

/// Returns the repository checkout, which is two levels above this crate.
fn repository_root() -> Utf8PathBuf {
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
/// directory as well as resolving it.
///
/// # Errors
///
/// Returns an error when the directory cannot be created or its path resolved.
#[expect(
    clippy::disallowed_methods,
    reason = "fixture crates must share the target directory the host Cargo invocation is using, so the helper reads the ambient CARGO_TARGET_DIR"
)]
pub fn ensure_shared_target_dir() -> Result<Utf8PathBuf, String> {
    let base = std::env::var("CARGO_TARGET_DIR")
        .map_or_else(|_| repository_root().join("target"), Utf8PathBuf::from);
    let directory = base.join("theoremc-fixture-builds");
    Dir::create_ambient_dir_all(&directory, ambient_authority())
        .map_err(|error| error.to_string())?;
    directory
        .canonicalize_utf8()
        .map_err(|error| error.to_string())
}

/// The directory name, under the shared target, that holds fixture sources.
///
/// `suffix_is_taken` scans exactly this layout's sibling `debug/build`, so the
/// sources directory cannot be mistaken for a generated build directory.
const SOURCES_DIR_NAME: &str = "sources";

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

#[cfg(test)]
#[path = "fixture_isolation_tests.rs"]
mod tests;
