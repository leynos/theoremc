//! Fixture crate construction for theorem-file macro behavioural tests.
//!
//! This module is the filesystem side of `theorem_file_macro_bdd.rs`: it
//! creates isolated Cargo projects that include the real build script and
//! generated-suite helpers from the root crate. It depends on `cargo_runner`
//! for serialized, bounded Cargo execution, keeping fixture layout separate
//! from process orchestration.

use std::time::Instant;

use camino::Utf8Path;
use test_helpers::{
    FixtureBudget, FixtureCrate as CommonFixtureCrate, build_support_dependency_for, checkout_root,
    toml_path,
};

use super::cargo_runner::{
    CargoRunFailure, CargoSubcommand, cargo_run_denying_warnings, cargo_run_output,
};

pub(crate) struct TheoremFixtureSpec<'a> {
    pub(crate) path: &'a str,
    pub(crate) content: &'a str,
}

/// Selects whether a fixture consumer registers `cfg(kani)`.
///
/// A consumer that registers it proves the generated gate stays silent when the
/// `cfg` is expected. A consumer that does not proves the generated gate still
/// suppresses the resulting `unexpected_cfgs` warning.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ConsumerCfgRegistration {
    /// The consumer declares `check-cfg` for `cfg(kani)`.
    Registered,
    /// The consumer declares no `cfg(kani)` registration.
    Unregistered,
}

pub(crate) struct FixtureCrate {
    inner: CommonFixtureCrate,
}

impl FixtureCrate {
    pub(crate) fn new(lib_rs: &str) -> Result<Self, String> {
        Self::new_for_consumer(lib_rs, ConsumerCfgRegistration::Unregistered)
    }

    /// Creates a fixture whose manifest matches the requested registration.
    pub(crate) fn new_for_consumer(
        lib_rs: &str,
        registration: ConsumerCfgRegistration,
    ) -> Result<Self, String> {
        let cargo_toml = fixture_cargo_toml_for_consumer(&checkout_root(), registration);
        Ok(Self {
            inner: CommonFixtureCrate::new(&cargo_toml, lib_rs)?,
        })
    }

    /// Writes `contents` to a path relative to the fixture crate root.
    ///
    /// # Errors
    ///
    /// Returns an error when the parent directory or the file cannot be
    /// created.
    pub(crate) fn write(&self, path: &Utf8Path, contents: &str) -> Result<(), String> {
        self.inner.write(path, contents)
    }

    /// Builds the fixture with the fixture lock held and the deadline applied.
    pub(crate) fn cargo_build(&self, budget: &FixtureBudget) -> Result<(), CargoRunFailure> {
        self.cargo_run(CargoSubcommand::Build, budget).map(|_| ())
    }

    /// Builds the fixture with `-D warnings` in the child Cargo process.
    ///
    /// # Errors
    ///
    /// Returns the failure the child Cargo process reported, including a
    /// timeout, so a strict-warning scenario can distinguish a diagnostic from
    /// a killed build.
    pub(crate) fn cargo_build_denying_warnings(
        &self,
        budget: &FixtureBudget,
    ) -> Result<(), CargoRunFailure> {
        cargo_run_denying_warnings(
            self.inner.manifest_dir(),
            self.inner.target_dir(),
            CargoSubcommand::Build,
            budget,
        )
    }

    /// Lists the proof harnesses `cargo kani` generated, under the fixture lock.
    ///
    /// # Errors
    ///
    /// Returns the failure the Kani command reported, including a timeout.
    pub(crate) fn cargo_kani_list(
        &self,
        budget: &FixtureBudget,
    ) -> Result<String, CargoRunFailure> {
        self.cargo_run(CargoSubcommand::KaniList, budget)
    }

    /// Verifies every generated proof harness with `cargo kani`.
    ///
    /// # Errors
    ///
    /// Returns the failure the Kani command reported, including a timeout.
    pub(crate) fn cargo_kani_verify(
        &self,
        budget: &FixtureBudget,
    ) -> Result<String, CargoRunFailure> {
        self.cargo_run(CargoSubcommand::Kani, budget)
    }

    /// Runs `subcommand` in the fixture crate and returns its combined output.
    ///
    /// # Errors
    ///
    /// Returns the failure the child Cargo process reported.
    fn cargo_run(
        &self,
        subcommand: CargoSubcommand,
        budget: &FixtureBudget,
    ) -> Result<String, CargoRunFailure> {
        cargo_run_output(
            self.inner.manifest_dir(),
            self.inner.target_dir(),
            subcommand,
            budget,
        )
    }
}

/// Builds the manifest a macro fixture uses for `checkout_root`.
pub(crate) fn fixture_cargo_toml_for(checkout_root: &Utf8Path) -> String {
    fixture_cargo_toml_for_consumer(checkout_root, ConsumerCfgRegistration::Unregistered)
}

/// Builds the fixture manifest for the requested `cfg(kani)` registration.
///
/// The registration decides whether the consumer declares `check-cfg` for
/// `cfg(kani)`, which is the only difference between the two strict-warning
/// scenarios.
pub(crate) fn fixture_cargo_toml_for_consumer(
    checkout_root: &Utf8Path,
    registration: ConsumerCfgRegistration,
) -> String {
    let lint_table = match registration {
        ConsumerCfgRegistration::Registered => concat!(
            "[lints.rust]\n",
            "unexpected_cfgs = { level = \"warn\", check-cfg = [\"cfg(kani)\"] }\n",
        ),
        ConsumerCfgRegistration::Unregistered => "",
    };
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
            "{build_support}\n\n",
            "{lint_table}",
        ),
        root = toml_path(checkout_root),
        build_support = build_support_dependency_for(checkout_root),
        lint_table = lint_table,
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

/// Builds the standard fixture library with `spec` and reports any failure as
/// text.
///
/// # Errors
///
/// Returns the failure as text, for a BDD step that reports `String` errors.
pub(crate) fn run_valid_fixture_build(spec: &TheoremFixtureSpec<'_>) -> Result<(), String> {
    run_fixture_build(FIXTURE_LIB_RS, spec).map_err(|error| error.to_string())
}

/// Builds a fixture crate with `lib_rs` and `spec` inside a fresh budget.
///
/// This is the composition boundary for a single build: it starts the budget
/// that [`run_fixture_build_within`] charges, so a caller that needs several
/// builds in one test starts its own budget and calls that function instead.
///
/// # Errors
///
/// Returns the failure the child Cargo process reported, including a timeout.
pub(crate) fn run_fixture_build(
    lib_rs: &str,
    spec: &TheoremFixtureSpec<'_>,
) -> Result<(), CargoRunFailure> {
    run_fixture_build_within(lib_rs, spec, &FixtureBudget::start(Instant::now()))
}

/// Runs a fixture build inside an explicit budget.
///
/// The harness composition boundary starts one budget per test and passes it
/// here, so a test's several builds share one allowance.
pub(crate) fn run_fixture_build_within(
    lib_rs: &str,
    spec: &TheoremFixtureSpec<'_>,
    budget: &FixtureBudget,
) -> Result<(), CargoRunFailure> {
    let fixture = fixture_with(lib_rs, spec)?;
    fixture.cargo_build(budget)
}

/// Builds an independent consumer with warnings denied.
///
/// `registration` decides whether the consumer declares `check-cfg` for
/// `cfg(kani)`. The generated gate must compile under both configurations, so a
/// strict-warning build is the proof rather than a plain build.
/// Builds a fixture crate with warnings denied.
///
/// # Errors
///
/// Returns the failure the child Cargo process reported, including a timeout.
pub(crate) fn run_fixture_build_denying_warnings(
    lib_rs: &str,
    registration: ConsumerCfgRegistration,
    spec: &TheoremFixtureSpec<'_>,
    budget: &FixtureBudget,
) -> Result<(), CargoRunFailure> {
    let fixture =
        FixtureCrate::new_for_consumer(lib_rs, registration).map_err(CargoRunFailure::NotRun)?;
    fixture
        .write(Utf8Path::new(spec.path), spec.content)
        .map_err(CargoRunFailure::NotRun)?;
    fixture.cargo_build_denying_warnings(budget)
}

/// Creates a fixture crate with `lib_rs` and writes the theorem document.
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
///
/// # Errors
///
/// Returns the failure the child Cargo or Kani process reported, including a
/// timeout.
pub(crate) fn build_fixture_and_verify_kani_harnesses(
    spec: &TheoremFixtureSpec<'_>,
) -> Result<String, CargoRunFailure> {
    fixture_with(FIXTURE_LIB_RS, spec)?.cargo_kani_verify(&FixtureBudget::start(Instant::now()))
}

/// Builds the fixture crate and lists the generated proof harnesses.
///
/// # Errors
///
/// Returns the failure the child Cargo or Kani process reported, including a
/// timeout.
pub(crate) fn build_fixture_and_list_kani_harnesses(
    spec: &TheoremFixtureSpec<'_>,
) -> Result<String, CargoRunFailure> {
    fixture_with(FIXTURE_LIB_RS, spec)?.cargo_kani_list(&FixtureBudget::start(Instant::now()))
}

/// Tests for the generated manifest and the build-outcome mapping.
#[cfg(test)]
#[path = "fixture_crate_tests.rs"]
mod tests;
