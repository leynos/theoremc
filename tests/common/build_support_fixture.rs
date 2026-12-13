//! Shared crate inputs for build-support fixture crates.
//!
//! A build-support fixture needs two things that every such fixture would
//! otherwise repeat: the manifest that pulls in `theoremc-build-support` as a
//! build dependency ([`build_support_fixture_manifest`]), and, for fixtures
//! that must compile the suite its build script generates, the library source
//! that includes `OUT_DIR/theorem_suite.rs` ([`SUITE_FIXTURE_LIB_RS`]).
//! Including the generated file compiles it as Rust and resolves every theorem
//! path it names, so a suite that points at a missing theorem fails the
//! fixture build. The stub macro it expands against is not the real procedural
//! macro, so this does not validate theorem documents; a fixture that only
//! reads the suite back may pass a minimal library instead.

use super::fixture_crate::FixtureCrate;
use super::fixture_isolation::{Env, FixtureLockTemplate};

/// Fixture library source that compiles the generated theorem suite.
///
/// A build-script-enabled fixture must include `OUT_DIR/theorem_suite.rs` for
/// the generated suite to be compiled and for each theorem path it names to be
/// resolved. The `theorem_file!` stub expands to `include_str!`, so the suite
/// is checked as Rust and its paths must exist, but the real procedural macro
/// never runs and theorem documents are not validated. Fixtures that only read
/// the generated file back may use a minimal library instead.
pub const SUITE_FIXTURE_LIB_RS: &str = concat!(
    "//! Fixture crate for build suite behavioural tests.\n",
    "\n",
    "#[doc(hidden)]\n",
    "mod __theoremc_generated_suite {\n",
    "    macro_rules! theorem_file {\n",
    "        ($path:literal) => {\n",
    "            const _: &str =\n",
    "                include_str!(concat!(env!(\"CARGO_MANIFEST_DIR\"), \"/\", $path));\n",
    "        };\n",
    "    }\n",
    "\n",
    "    // An empty generated suite invokes no theorem, so a guaranteed\n",
    "    // invocation keeps the macro used without silencing a lint.\n",
    "    theorem_file!(\"Cargo.toml\");\n",
    "\n",
    "    include!(concat!(env!(\"OUT_DIR\"), \"/theorem_suite.rs\"));\n",
    "}\n",
);

use super::manifest_paths::build_support_dependency;

/// Builds a minimal manifest for a build-support integration fixture.
///
/// The fixture is its own workspace root, because it is created inside the
/// repository tree and would otherwise be treated as a candidate member of this
/// repository's workspace. It depends on the checkout's build-support crate by
/// path, so every fixture shares one identity for that crate in the warm target.
///
/// # Examples
///
/// ```
/// let manifest = test_helpers::build_support_fixture_manifest("sample_fixture");
/// assert!(manifest.contains("name = \"sample_fixture\""));
/// ```
#[must_use]
pub fn build_support_fixture_manifest(package_name: &str) -> String {
    format!(
        concat!(
            "[package]\n",
            "name = \"{package_name}\"\n",
            "version = \"0.1.0\"\n",
            "edition = \"2024\"\n\n",
            "[workspace]\n\n",
            "[build-dependencies]\n",
            "{dependency}\n",
        ),
        package_name = package_name,
        dependency = build_support_dependency(),
    )
}

/// Creates a build-support fixture crate with the supplied library source.
///
/// The manifest and the lock it resolves against are chosen together, so a
/// caller cannot pair this manifest with another dependency graph's template.
/// The lock must match, because every fixture build runs `--frozen`.
///
/// # Errors
///
/// Returns the error [`FixtureCrate::new`] reports.
pub fn build_support_fixture(
    package_name: &str,
    lib_rs: &str,
    environment: &impl Env,
) -> Result<FixtureCrate, String> {
    FixtureCrate::new(
        &build_support_fixture_manifest(package_name),
        lib_rs,
        FixtureLockTemplate::BuildSupport,
        environment,
    )
}
