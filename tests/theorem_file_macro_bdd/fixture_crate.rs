//! Fixture crate construction for theorem-file macro behavioural tests.
//!
//! This module is the filesystem side of `theorem_file_macro_bdd.rs`: it
//! creates isolated Cargo projects that include the real build script and
//! generated-suite helpers from the root crate. It depends on `cargo_runner`
//! for serialized Cargo execution, keeping fixture layout separate from
//! process orchestration.

use camino::Utf8Path;
use test_helpers::{
    FixtureCrate as CommonFixtureCrate, build_support_dependency_for, checkout_root, toml_path,
};

use super::cargo_runner::{CargoRunFailure, CargoSubcommand, cargo_run, cargo_run_output};

pub(crate) struct TheoremFixtureSpec<'a> {
    pub(crate) path: &'a str,
    pub(crate) content: &'a str,
}

pub(crate) struct FixtureCrate {
    inner: CommonFixtureCrate,
}

impl FixtureCrate {
    pub(crate) fn new(lib_rs: &str) -> Result<Self, String> {
        let cargo_toml = fixture_cargo_toml();
        Ok(Self {
            inner: CommonFixtureCrate::new(&cargo_toml, lib_rs)?,
        })
    }

    pub(crate) fn write(&self, path: &Utf8Path, contents: &str) -> Result<(), String> {
        self.inner.write(path, contents)
    }

    pub(crate) fn cargo_build(&self) -> Result<(), CargoRunFailure> {
        self.cargo_run(CargoSubcommand::Build)
    }

    pub(crate) fn cargo_kani_list(&self) -> Result<String, CargoRunFailure> {
        cargo_run_output(
            self.inner.manifest_dir(),
            self.inner.target_dir(),
            CargoSubcommand::KaniList,
        )
    }

    pub(crate) fn cargo_kani_verify(&self) -> Result<String, CargoRunFailure> {
        cargo_run_output(
            self.inner.manifest_dir(),
            self.inner.target_dir(),
            CargoSubcommand::Kani,
        )
    }

    fn cargo_run(&self, subcommand: CargoSubcommand) -> Result<(), CargoRunFailure> {
        cargo_run(
            self.inner.manifest_dir(),
            self.inner.target_dir(),
            subcommand,
        )
    }
}

/// Builds the manifest a macro fixture uses.
///
/// The fixture is its own workspace root, and it names the checkout's
/// build-support crate and the root crate by path. Both paths are stable across
/// fixtures, so the shared target compiles each of those crates once.
pub(crate) fn fixture_cargo_toml() -> String {
    fixture_cargo_toml_for(&checkout_root())
}

/// Builds the manifest a macro fixture uses for `checkout_root`.
pub(crate) fn fixture_cargo_toml_for(checkout_root: &Utf8Path) -> String {
    format!(
        concat!(
            "[package]\n",
            "name = \"theorem_file_macro_fixture\"\n",
            "version = \"0.1.0\"\n",
            "edition = \"2024\"\n\n",
            "[workspace]\n\n",
            "[dependencies]\n",
            "theoremc = {{ path = {root}, features = [\"test-support\"] }}\n\n",
            "[dev-dependencies]\n",
            "theoremc = {{ path = {root}, features = [\"test-support\"] }}\n\n",
            "[build-dependencies]\n",
            "{build_support}\n",
        ),
        root = toml_path(checkout_root),
        build_support = build_support_dependency_for(checkout_root),
    )
}

pub(crate) const FIXTURE_LIB_RS: &str = concat!(
    "//! Fixture crate for theorem_file macro behavioural tests.\n\n",
    "#[doc(hidden)]\n",
    "mod __theoremc_generated_suite {\n",
    "    #[cfg(theoremc_has_theorems)]\n",
    "    use theoremc::theorem_file;\n",
    "    include!(concat!(env!(\"OUT_DIR\"), \"/theorem_suite.rs\"));\n",
    "}\n",
);

pub(crate) fn run_valid_fixture_build(spec: &TheoremFixtureSpec<'_>) -> Result<(), String> {
    run_fixture_build(FIXTURE_LIB_RS, spec).map_err(|error| error.to_string())
}

pub(crate) fn run_fixture_build(
    lib_rs: &str,
    spec: &TheoremFixtureSpec<'_>,
) -> Result<(), CargoRunFailure> {
    fixture_with(lib_rs, spec)?.cargo_build()
}

/// Creates a fixture crate with `lib_rs` and writes the theorem document.
///
/// Every fixture command needs the same two steps before it runs; keeping them
/// in one place is what makes the three entry points below differ only in the
/// Cargo subcommand they invoke.
fn fixture_with(
    lib_rs: &str,
    spec: &TheoremFixtureSpec<'_>,
) -> Result<FixtureCrate, CargoRunFailure> {
    let fixture = FixtureCrate::new(lib_rs).map_err(CargoRunFailure::NotRun)?;
    fixture
        .write(Utf8Path::new(spec.path), spec.content)
        .map_err(CargoRunFailure::NotRun)?;
    Ok(fixture)
}

/// Returns the message of a build that finished with a non-zero status.
///
/// A timeout is not evidence of the diagnostic under test: the command was
/// killed mid-flight, and its partial output can contain the expected text for
/// an unrelated reason. A caller asserting a compile failure therefore accepts
/// only [`CargoRunFailure::Failed`].
///
/// # Errors
///
/// Returns a message naming the actual failure for every other variant.
pub(crate) fn completed_build_failure(failure: CargoRunFailure) -> Result<String, String> {
    match failure {
        CargoRunFailure::Failed(message) => Ok(message),
        other => Err(format!("expected a completed failing build, got {other:?}")),
    }
}

/// Builds the fixture crate and runs `cargo kani` over every generated harness.
pub(crate) fn build_fixture_and_verify_kani_harnesses(
    spec: &TheoremFixtureSpec<'_>,
) -> Result<String, CargoRunFailure> {
    fixture_with(FIXTURE_LIB_RS, spec)?.cargo_kani_verify()
}

pub(crate) fn build_fixture_and_list_kani_harnesses(
    spec: &TheoremFixtureSpec<'_>,
) -> Result<String, CargoRunFailure> {
    fixture_with(FIXTURE_LIB_RS, spec)?.cargo_kani_list()
}

#[cfg(test)]
#[path = "fixture_crate_tests.rs"]
mod tests;
