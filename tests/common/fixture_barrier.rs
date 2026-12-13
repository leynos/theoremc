//! A fixture build that blocks until the test releases it.
//!
//! A concurrency test needs the build to be provably in progress at a chosen
//! moment. Polling process state cannot promise that, because the child may exit
//! immediately after any observation. This module supplies a build script the
//! fixture runs instead: it writes a readiness file and then waits for a release
//! file, so an action taken between the two is concurrent with the build.

use camino::Utf8Path;

use cap_std::{ambient_authority, fs_utf8::Dir};

use super::fixture_crate::FixtureCrate;
use super::io_context::path_error;

/// Build script that waits for the test to release it.
///
/// The script writes `barrier-ready` in the fixture root and then waits for
/// `barrier-release`, with an internal deadline so a test that never releases it
/// fails the build rather than leaving a process behind. Failures propagate as
/// `BuildScriptError::Barrier` rather than panicking, so a fixture failure is a
/// build error with the failing path, not a panic. It uses the same
/// capability-scoped filesystem types as the rest of the fixtures: `camino`
/// paths and `cap_std::fs_utf8`, so it never reaches for ambient `std::fs` or
/// `std::path`. `theoremc-build-support` already re-exports both, so the script
/// needs no extra build dependency. Once released it emits exactly what the
/// repository `build.rs` emits.
pub const BARRIER_BUILD_SCRIPT: &str = concat!(
    "//! Fixture build script that waits for the test to release it.\n",
    "\n",
    "use theoremc_build_support::{camino, cap_std};\n",
    "\n",
    "fn main() -> Result<(), theoremc_build_support::BuildScriptError> {\n",
    "    use theoremc_build_support::{BuildScriptError, BuildSuiteError};\n",
    "    let barrier = |operation: &'static str, path: camino::Utf8PathBuf, source: std::io::Error| {\n",
    "        BuildScriptError::Suite(BuildSuiteError::Io(std::io::Error::new(\n",
    "            source.kind(),\n",
    "            format!(\"fixture barrier {operation} {path}: {source}\"),\n",
    "        )))\n",
    "    };\n",
    "    let root = std::env::var_os(\"CARGO_MANIFEST_DIR\").ok_or(\n",
    "        BuildScriptError::Environment {\n",
    "            variable: \"CARGO_MANIFEST_DIR\",\n",
    "            source: std::env::VarError::NotPresent,\n",
    "        },\n",
    "    )?;\n",
    "    let root = camino::Utf8PathBuf::from_path_buf(std::path::PathBuf::from(root))\n",
    "        .map_err(|path| {\n",
    "            barrier(\n",
    "                \"reading\",\n",
    "                camino::Utf8PathBuf::from(path.display().to_string()),\n",
    "                std::io::Error::from(std::io::ErrorKind::InvalidData),\n",
    "            )\n",
    "        })?;\n",
    "    let dir = cap_std::fs_utf8::Dir::open_ambient_dir(&root, cap_std::ambient_authority())\n",
    "        .map_err(|source| barrier(\"opening\", root.clone(), source))?;\n",
    "    let deadline =\n",
    "        std::time::Instant::now() + std::time::Duration::from_secs(300);\n",
    "    dir.write(\"barrier-ready\", b\"ready\")\n",
    "        .map_err(|source| barrier(\"writing\", root.join(\"barrier-ready\"), source))?;\n",
    "    while !dir.exists(\"barrier-release\") {\n",
    "        if std::time::Instant::now() >= deadline {\n",
    "            return Err(barrier(\n",
    "                \"waiting for\",\n",
    "                root.join(\"barrier-release\"),\n",
    "                std::io::Error::from(std::io::ErrorKind::TimedOut),\n",
    "            ));\n",
    "        }\n",
    "        std::thread::sleep(std::time::Duration::from_millis(10));\n",
    "    }\n",
    "    let build_output = theoremc_build_support::prepare_build_script()?;\n",
    "\n",
    "    println!(\"cargo::rustc-check-cfg=cfg(theoremc_has_theorems)\");\n",
    "    if build_output.has_theorems() {\n",
    "        println!(\"cargo::rustc-cfg=theoremc_has_theorems\");\n",
    "    }\n",
    "    for path in build_output.rerun_paths() {\n",
    "        println!(\"cargo::rerun-if-changed={}\", path.as_str());\n",
    "    }\n",
    "\n",
    "    Ok(())\n",
    "}\n",
);

/// Name of the readiness file the barrier build script creates.
pub const BARRIER_READY_FILE: &str = "barrier-ready";

/// Name of the release file the test creates to let the build finish.
pub const BARRIER_RELEASE_FILE: &str = "barrier-release";

/// Installs the barrier build script in `fixture`.
///
/// # Errors
///
/// Returns an error when the script cannot be written.
pub fn install_barrier(fixture: &FixtureCrate) -> Result<(), String> {
    fixture.write(Utf8Path::new("build.rs"), BARRIER_BUILD_SCRIPT)
}

/// Runs the barrier build once with its release already present.
///
/// This compiles the barrier script and warms the fixture, so the measured
/// build reuses both and reaches the barrier without paying to compile it. The
/// release and readiness files are removed afterwards, and the caller must touch
/// a `rerun-if-changed` input so Cargo runs the script again.
///
/// The warm-up is still a Cargo child, so it carries the same deadline as the
/// measured build: a direct `cargo test` run has no outer bound of its own.
///
/// # Errors
///
/// Returns the same errors as [`FixtureCrate::write`], and the bounded wait's
/// diagnostic when the warm-up overruns or Cargo fails.
pub fn precompile_barrier(
    fixture: &FixtureCrate,
    bound: std::time::Duration,
) -> Result<(), String> {
    fixture.write(Utf8Path::new(BARRIER_RELEASE_FILE), "warm")?;
    fixture.spawn_cargo_build()?.wait_within(bound)?;
    remove(fixture, BARRIER_RELEASE_FILE)?;
    remove(fixture, BARRIER_READY_FILE)
}

/// Removes `name` from the fixture root.
///
/// The barrier owns its own marker files, so the removal lives here rather than
/// widening `FixtureCrate`'s surface.
///
/// # Errors
///
/// Returns the operation, path and underlying error when removal fails.
fn remove(fixture: &FixtureCrate, name: &str) -> Result<(), String> {
    let path = fixture.manifest_dir().join(name);
    Dir::open_ambient_dir(fixture.manifest_dir(), ambient_authority())
        .and_then(|dir| dir.remove_file(name))
        .map_err(|error| path_error("removing", &path, &error))
}

/// Waits until `path` exists, polling `interval` for at most `timeout`.
///
/// # Errors
///
/// Returns an error naming the path when it has not appeared within `timeout`, so
/// a build that never reaches its barrier fails the test rather than hanging it.
pub fn await_path(
    fixture: &FixtureCrate,
    path: &Utf8Path,
    timeout: std::time::Duration,
    interval: std::time::Duration,
) -> Result<(), String> {
    let deadline = std::time::Instant::now() + timeout;
    while std::time::Instant::now() < deadline {
        // An inspection failure is not absence: fail rather than poll a broken
        // fixture until the deadline hides the real reason.
        if fixture.path_exists(path)? {
            return Ok(());
        }
        std::thread::sleep(interval);
    }
    Err(format!(
        "waited {timeout:?} for {path} to appear, but the build never reached it",
    ))
}
