//! Capability-scoped build-fixture helpers for integration tests.

use std::time::{Duration, SystemTime};

use camino::{Utf8Path, Utf8PathBuf};
use cap_std::{ambient_authority, fs_utf8::Dir};
use filetime::FileTime;

use super::BuildLog;
use super::fixture_inspection::{find_suite_in_build_root, path_is_present};
use super::fixture_isolation::{
    FixtureLock, first_unused_suffix, fixture_cargo_home, seeded_lock, shared_target_dir,
    suffix_is_taken, unique_suffix, with_unique_package_name,
};
use super::hermetic_cargo::hermetic_cargo;
use super::lock_file::PackageName;

/// Source for the repository build script copied into fixture crates.
pub const BUILD_SCRIPT_SOURCE: &str = include_str!("../../build.rs");

/// Manifest for the internal build-support crate copied into fixture crates.
pub const BUILD_SUPPORT_CARGO_TOML: &str =
    include_str!("../../crates/theoremc-build-support/Cargo.toml");

/// Root source for the internal build-support crate copied into fixture crates.
pub const BUILD_SUPPORT_LIB_SOURCE: &str =
    include_str!("../../crates/theoremc-build-support/src/lib.rs");

/// Build-script source for the internal build-support crate copied into fixtures.
pub const BUILD_SUPPORT_BUILD_SCRIPT_SOURCE: &str =
    include_str!("../../crates/theoremc-build-support/src/build_script.rs");

/// Discovery source for the internal build-support crate copied into fixtures.
pub const BUILD_DISCOVERY_SOURCE: &str =
    include_str!("../../crates/theoremc-build-support/src/discovery.rs");

/// Suite source for the internal build-support crate copied into fixtures.
pub const BUILD_SUITE_SOURCE: &str =
    include_str!("../../crates/theoremc-build-support/src/suite.rs");

/// Minimal valid theorem document used by build-script fixture crates.
pub const TRIVIAL_THEOREM: &str = concat!(
    "Theorem: Smoke\n",
    "About: Smoke theorem\n",
    "Witness:\n",
    "  - cover: \"true\"\n",
    "    because: \"reachable\"\n",
    "Prove:\n",
    "  - assert: \"true\"\n",
    "    because: \"trivial\"\n",
    "Evidence:\n",
    "  kani:\n",
    "    unwind: 1\n",
    "    expect: SUCCESS\n",
);

/// Temporary Cargo crate used by integration tests that exercise build scripts.
pub struct FixtureCrate {
    /// Temporary directory kept alive for the fixture's lifetime.
    _temp_dir: tempfile::TempDir,
    /// Absolute path to the fixture crate's manifest directory.
    manifest_dir: Utf8PathBuf,
    /// Shared target directory used by all fixture builds.
    target_dir: Utf8PathBuf,
    /// Cargo home every fixture build resolves from.
    cargo_home: Utf8PathBuf,
    /// Package name used in generated manifests and lookups.
    package_name: String,
    /// Capability-scoped handle to the fixture's manifest directory.
    dir: Dir,
}

impl FixtureCrate {
    /// Creates a fixture crate with the supplied manifest and library source.
    ///
    /// The crate builds into a target directory shared by every fixture, so
    /// third-party dependencies compile once per run rather than once per
    /// fixture, and resolves from the fixture Cargo home, so it never waits on
    /// the caller's package-cache lock. Its package gets a short unique name,
    /// which keeps each fixture's build artefacts apart inside that directory.
    ///
    /// `lock` names the committed template whose versions the fixture starts
    /// from, so it must describe exactly the manifest's dependency graph: the
    /// build runs `--frozen` and would rather fail than re-resolve.
    ///
    /// # Errors
    ///
    /// Returns an error when the temporary directory cannot be created, when
    /// the manifest names no package, when the template lock cannot be seeded,
    /// or when fixture files cannot be written.
    pub fn new(cargo_toml: &str, lib_rs: &str, lock: FixtureLock) -> Result<Self, String> {
        let target_dir = shared_target_dir()?;
        let cargo_home = fixture_cargo_home()?;
        let suffix =
            first_unused_suffix(unique_suffix, |taken| suffix_is_taken(&target_dir, taken))?;
        let (manifest, package_name) = with_unique_package_name(cargo_toml, &suffix)?;
        let seed = seeded_lock(lock, PackageName(&package_name))?;
        let temp_dir = tempfile::tempdir().map_err(|error| error.to_string())?;
        let manifest_dir = Utf8Path::from_path(temp_dir.path())
            .ok_or_else(|| "temp dir path is not valid UTF-8".to_owned())?
            .to_path_buf();
        let dir = Dir::open_ambient_dir(&manifest_dir, ambient_authority())
            .map_err(|error| error.to_string())?;
        let fixture = Self {
            _temp_dir: temp_dir,
            manifest_dir,
            target_dir,
            cargo_home,
            package_name,
            dir,
        };

        fixture.write_scaffold(&manifest, lib_rs, &seed)?;

        Ok(fixture)
    }

    /// Writes the manifest, seeded lock, build script, library source and the
    /// build-support crate into the fixture directory.
    fn write_scaffold(&self, manifest: &str, lib_rs: &str, seed: &str) -> Result<(), String> {
        let build_support_manifest = fixture_build_support_cargo_toml(BUILD_SUPPORT_CARGO_TOML)?;
        let files = [
            ("Cargo.toml", manifest),
            ("Cargo.lock", seed),
            ("build.rs", BUILD_SCRIPT_SOURCE),
            ("src/lib.rs", lib_rs),
            ("build-support/Cargo.toml", build_support_manifest.as_str()),
            ("build-support/src/lib.rs", BUILD_SUPPORT_LIB_SOURCE),
            (
                "build-support/src/build_script.rs",
                BUILD_SUPPORT_BUILD_SCRIPT_SOURCE,
            ),
            ("build-support/src/discovery.rs", BUILD_DISCOVERY_SOURCE),
            ("build-support/src/suite.rs", BUILD_SUITE_SOURCE),
        ];
        for (path, contents) in files {
            self.write(Utf8Path::new(path), contents)?;
        }
        Ok(())
    }

    /// Reads a file relative to the fixture crate root.
    ///
    /// # Errors
    ///
    /// Returns an error when the file cannot be read.
    pub fn read_to_string(&self, path: &Utf8Path) -> Result<String, String> {
        self.dir
            .read_to_string(path.as_str())
            .map_err(|error| error.to_string())
    }

    /// Writes `contents` to a path relative to the fixture crate root.
    ///
    /// # Errors
    ///
    /// Returns an error when the parent directory or target file cannot be
    /// created.
    pub fn write(&self, path: &Utf8Path, contents: &str) -> Result<(), String> {
        if let Some(parent) = path.parent()
            && !parent.as_str().is_empty()
        {
            self.dir
                .create_dir_all(parent)
                .map_err(|error| error.to_string())?;
        }
        self.dir
            .write(path.as_str(), contents)
            .map_err(|error| error.to_string())
    }

    /// Creates a directory relative to the fixture crate root.
    ///
    /// # Errors
    ///
    /// Returns an error when the directory cannot be created.
    pub fn create_dir(&self, path: &Utf8Path) -> Result<(), String> {
        self.dir
            .create_dir_all(path)
            .map_err(|error| error.to_string())
    }

    /// Reports whether a fixture path exists.
    ///
    /// # Errors
    ///
    /// Returns an error for any inspection failure other than a missing path,
    /// so a caller cannot mistake an unreadable path for an absent one.
    pub fn path_exists(&self, path: &Utf8Path) -> Result<bool, String> {
        path_is_present(&self.dir, path)
    }

    /// Returns a fixture path's modification time.
    ///
    /// # Errors
    ///
    /// Returns an error when metadata cannot be read or has no modification
    /// time.
    pub fn modified_time(&self, path: &Utf8Path) -> Result<SystemTime, String> {
        self.dir
            .metadata(path)
            .and_then(|metadata| metadata.modified())
            .map(cap_std::time::SystemTime::into_std)
            .map_err(|error| error.to_string())
    }

    /// Writes `contents` and advances the target and parent mtimes.
    ///
    /// This is intended for writes performed after a fixture crate has already
    /// been built. Cargo uses modification times to decide whether
    /// `rerun-if-changed` inputs are dirty, so tests can make that dirtiness
    /// explicit instead of sleeping for the filesystem timestamp tick.
    ///
    /// # Errors
    ///
    /// Returns an error when the target file cannot be written or when its
    /// modification time cannot be updated.
    pub fn write_with_advanced_mtime(&self, path: &Utf8Path, contents: &str) -> Result<(), String> {
        self.write(path, contents)?;
        self.advance_mtime(path)?;
        self.advance_parent_mtime(path)
    }

    /// Overwrites an existing fixture file through the ambient filesystem.
    ///
    /// # Errors
    ///
    /// Returns an error when the target file does not exist or cannot be
    /// written.
    pub fn overwrite_in_place(&self, path: &Utf8Path, contents: &str) -> Result<(), String> {
        self.dir
            .metadata(path.as_str())
            .map_err(|error| error.to_string())?;
        self.dir
            .write(path.as_str(), contents)
            .map_err(|error| error.to_string())
    }

    /// Overwrites an existing fixture file and advances its mtime.
    ///
    /// This is intended for after-build edits in Cargo rerun tests where the
    /// edited file is already listed by `cargo::rerun-if-changed`.
    ///
    /// # Errors
    ///
    /// Returns an error when the target file cannot be written or when its
    /// modification time cannot be updated.
    pub fn overwrite_in_place_with_advanced_mtime(
        &self,
        path: &Utf8Path,
        contents: &str,
    ) -> Result<(), String> {
        self.overwrite_in_place(path, contents)?;
        self.advance_mtime(path)?;
        self.advance_parent_mtime(path)
    }

    /// Returns the fixture crate manifest directory.
    #[must_use]
    pub fn manifest_dir(&self) -> &Utf8Path {
        &self.manifest_dir
    }

    /// Returns the target directory every fixture crate builds into.
    #[must_use]
    pub fn target_dir(&self) -> &Utf8Path {
        &self.target_dir
    }

    /// Returns the Cargo home the fixture's builds resolve from.
    #[must_use]
    pub fn cargo_home(&self) -> &Utf8Path {
        &self.cargo_home
    }

    /// Returns the generated package name, which the seeded lock's root uses.
    #[must_use]
    pub fn package_name(&self) -> &str {
        &self.package_name
    }

    /// Runs `cargo build` in the fixture crate.
    ///
    /// # Errors
    ///
    /// Returns the combined Cargo output when the command fails or cannot be
    /// executed.
    pub fn cargo_build(&self) -> Result<(), String> {
        self.cargo_build_log().map(|_| ())
    }

    /// Runs `cargo build -vv --color never --frozen` and returns the log.
    ///
    /// # Errors
    ///
    /// Returns the combined Cargo output when the command fails or cannot be
    /// executed.
    pub fn cargo_build_log(&self) -> Result<BuildLog, String> {
        self.cargo_build_log_in(&self.cargo_home)
    }

    /// Runs the frozen build against `cargo_home` instead of the fixture's own.
    ///
    /// This is the narrow seam the offline-failure regression test needs: a
    /// build pointed at a Cargo home the fetch step never populated must fail
    /// at once, which a shared home would hide behind the package-cache lock.
    ///
    /// # Errors
    ///
    /// Returns the combined Cargo output when the command fails or cannot be
    /// executed.
    pub fn cargo_build_log_in(&self, cargo_home: &Utf8Path) -> Result<BuildLog, String> {
        let output = hermetic_cargo(&self.manifest_dir, &self.target_dir, cargo_home)
            .args(["build", "-vv", "--color", "never", "--frozen"])
            .output()
            .map_err(|error| error.to_string())?;
        let log = format!(
            "{}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr),
        );

        if output.status.success() {
            Ok(BuildLog(log))
        } else {
            Err(log)
        }
    }

    /// Finds the theorem suite generated by a fixture build.
    ///
    /// Returns `Ok(None)` when the fixture has not been built, or its build
    /// wrote no `theorem_suite.rs`, so a caller can distinguish an unbuilt
    /// fixture from a failed inspection.
    ///
    /// # Errors
    ///
    /// Returns an error when the build output cannot be inspected.
    pub fn find_generated_suite(&self) -> Result<Option<String>, String> {
        find_suite_in_build_root(&self.target_dir.join("debug/build"), &self.package_name)
    }

    /// Reads the theorem suite generated by a fixture build.
    ///
    /// # Errors
    ///
    /// Returns an error when the build output cannot be inspected or no
    /// generated theorem suite is present.
    pub fn generated_suite_contents(&self) -> Result<String, String> {
        self.find_generated_suite()?
            .ok_or_else(|| "generated theorem_suite.rs was not found".to_owned())
    }

    /// Advances the modification time of `path`'s parent directory.
    fn advance_parent_mtime(&self, path: &Utf8Path) -> Result<(), String> {
        if let Some(parent) = path.parent()
            && !parent.as_str().is_empty()
        {
            self.advance_mtime(parent)?;
        }
        Ok(())
    }

    /// Advances `path`'s modification time to defeat Cargo caching.
    fn advance_mtime(&self, path: &Utf8Path) -> Result<(), String> {
        let absolute_path = self.manifest_dir.join(path);
        let advanced_mtime = SystemTime::now()
            .checked_add(Duration::from_secs(2))
            .ok_or_else(|| "advanced modification time overflowed".to_owned())?;
        filetime::set_file_mtime(&absolute_path, FileTime::from_system_time(advanced_mtime))
            .map_err(|error| error.to_string())
    }
}

/// Builds a fixture manifest with lints disabled for build-script tests.
fn fixture_build_support_cargo_toml(manifest: &str) -> Result<String, String> {
    let mut removed_lints = false;
    let mut inside_lints = false;
    let mut retained_lines = Vec::new();

    for line in manifest.lines() {
        let trimmed_line = line.trim();
        let is_section_header = trimmed_line.starts_with('[') && trimmed_line.ends_with(']');
        if is_section_header {
            inside_lints = false;
            if trimmed_line == "[lints]" {
                removed_lints = true;
                inside_lints = true;
                continue;
            }
        }
        if !inside_lints {
            retained_lines.push(line);
        }
    }

    if removed_lints {
        Ok(format!("{}\n", retained_lines.join("\n")))
    } else {
        Err("build-support manifest must contain a [lints] table".to_owned())
    }
}

#[cfg(test)]
#[path = "fixture_crate_tests.rs"]
mod tests;
