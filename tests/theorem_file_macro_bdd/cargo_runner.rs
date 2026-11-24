//! Cargo command serialization helpers for theorem-file macro fixtures.
//!
//! This module is the process boundary for `theorem_file_macro_bdd.rs`.
//! `fixture_crate.rs` builds temporary crates, then delegates all Cargo
//! invocations here so fixture builds and `cargo kani list` runs share one
//! lock, target-directory policy, and error-reporting format.

use std::process::Command;
use std::sync::{Mutex, MutexGuard, PoisonError};

use camino::Utf8Path;
use test_helpers::hermetic_cargo;

#[derive(Clone, Copy)]
pub(crate) enum CargoSubcommand {
    Build,
    KaniList,
    /// Verifies every generated harness rather than only listing them.
    Kani,
}

impl CargoSubcommand {
    const fn args(self) -> &'static [&'static str] {
        match self {
            Self::Build => &["build", "--color", "never"],
            Self::KaniList => &["kani", "list"],
            Self::Kani => &["kani"],
        }
    }

    const fn label(self) -> &'static str {
        match self {
            Self::Build => "build",
            Self::KaniList => "kani list",
            Self::Kani => "kani",
        }
    }
}

/// Proof that `FIXTURE_CARGO_LOCK` is held by the current thread.
///
/// Pass a `CargoGuard<'_>` to fixture Cargo helpers to enforce at compile time
/// that no caller bypasses the serialization contract.
pub(crate) struct CargoGuard<'a> {
    _guard: std::sync::MutexGuard<'a, ()>,
}

impl CargoGuard<'_> {
    pub(crate) fn acquire() -> Self {
        Self {
            _guard: recover_mutex_guard(&FIXTURE_CARGO_LOCK),
        }
    }
}

/// Serializes fixture Cargo commands within a libtest process.
///
/// `cargo` writes lock files, registry caches, and incremental artefacts to
/// paths derived from the manifest directory. When multiple fixture crates run
/// `cargo build` concurrently they race on the shared `~/.cargo` registry
/// cache and on any workspace-level `Cargo.lock`, producing spurious build
/// failures even though every fixture builds into the shared warm target.
/// Nextest's `nested-cargo-builds` group serializes these tests across
/// processes; this mutex covers the libtest threads inside one process.
pub(crate) static FIXTURE_CARGO_LOCK: Mutex<()> = Mutex::new(());

/// Runs a Cargo subcommand in the fixture crate directory.
///
/// `CARGO_TARGET_DIR` is set to the target directory every fixture shares, so
/// third-party dependencies compile once per run; fixtures keep their own
/// artefacts apart through unique package names. The caller must supply a
/// [`CargoGuard`] proving that `FIXTURE_CARGO_LOCK` is held, because registry
/// cache access and workspace-level lock files are still shared across
/// invocations.
///
/// # Timeout
///
/// `Command::output()` blocks until the subprocess exits. No explicit timeout
/// is imposed: `cargo` is a first-party trusted tool, and introducing
/// cross-platform `wait_timeout` polling would add significant complexity
/// disproportionate to this test suite's scope. If a runaway `cargo` process
/// causes a stall in CI, the job-level timeout enforced by the CI runtime
/// (e.g. GitHub Actions' `timeout-minutes`) provides the outer bound.
pub(crate) fn cargo_run(
    manifest_dir: &Utf8Path,
    target_dir: &Utf8Path,
    subcommand: CargoSubcommand,
    guard: &CargoGuard<'_>,
) -> Result<(), String> {
    cargo_run_output(manifest_dir, target_dir, subcommand, guard).map(|_| ())
}

pub(crate) fn cargo_run_output(
    manifest_dir: &Utf8Path,
    target_dir: &Utf8Path,
    subcommand: CargoSubcommand,
    _guard: &CargoGuard<'_>,
) -> Result<String, String> {
    let output = hermetic_cargo(manifest_dir, target_dir)
        .args(subcommand.args())
        .output()
        .map_err(|error| error.to_string())?;
    command_result(subcommand, &output)
}

/// The development build standard: the parallel `rustc` frontend and, on
/// Linux, the `mold` linker, matching `.cargo/config.toml` and the Makefile.
const STANDARD_RUSTFLAGS: &str = if cfg!(target_os = "linux") {
    "-Zthreads=8 -Clink-arg=-fuse-ld=mold"
} else {
    "-Zthreads=8"
};

/// Runs a Cargo subcommand in the fixture crate with warnings denied.
///
/// The child process owns its flags, so this does not mutate the test
/// process. Assigning `RUSTFLAGS` makes Cargo ignore the `rustflags` in
/// `.cargo/config.toml`, so the development build standard is composed in
/// explicitly. Failing rather than guessing is deliberate: an inherited flag
/// set that this helper cannot read safely would silently weaken the very
/// check the scenario exists to perform.
pub(crate) fn cargo_run_denying_warnings(
    manifest_dir: &Utf8Path,
    target_dir: &Utf8Path,
    subcommand: CargoSubcommand,
    _guard: &CargoGuard<'_>,
) -> Result<(), String> {
    let rustflags = denying_warnings_rustflags()?;
    let output = hermetic_cargo(manifest_dir, target_dir)
        .args(subcommand.args())
        .env_remove("CARGO_ENCODED_RUSTFLAGS")
        .env("RUSTFLAGS", rustflags)
        .output()
        .map_err(|error| error.to_string())?;
    command_result(subcommand, &output).map(|_| ())
}

/// Composes the build standard, inherited arguments, and the denial.
///
/// Inherited arguments are preserved rather than replaced, mirroring
/// `${RUSTFLAGS:+$RUSTFLAGS }` in the Makefile, and blank entries add nothing.
/// Any inherited `--cap-lints` is dropped, because a cap of `warn` would turn
/// the denial back into a warning and let a fixture pass that should fail.
fn compose_rustflags(standard: &str, inherited: &[String]) -> String {
    let mut composed = vec![standard.to_owned()];
    composed.extend(
        inherited
            .iter()
            .map(|flag| flag.trim())
            .filter(|flag| !flag.is_empty())
            .filter(|flag| !flag.starts_with("--cap-lints"))
            .map(str::to_owned),
    );
    composed.push("-D warnings".to_owned());
    composed.join(" ")
}

/// Returns the child build's `RUSTFLAGS`.
///
/// Cargo prefers `CARGO_ENCODED_RUSTFLAGS` over `RUSTFLAGS` and splits it on
/// its own separator rather than on whitespace, so an encoded value is read as
/// distinct arguments; that keeps a linker path containing spaces intact.
/// Blank values in the legacy variable are dropped, which is what the Makefile
/// does when it appends its flags.
#[expect(
    clippy::disallowed_methods,
    reason = "the fixture build must inherit the host Cargo invocation's rustflags, so it composes them exactly as the Makefile recipes do"
)]
fn denying_warnings_rustflags() -> Result<String, String> {
    let encoded = std::env::var("CARGO_ENCODED_RUSTFLAGS").ok();
    let inherited = match encoded.as_deref() {
        Some(value) if !value.trim().is_empty() => value
            .split('\u{1f}')
            .filter(|flag| !flag.trim().is_empty())
            .map(str::to_owned)
            .collect::<Vec<_>>(),
        _ => {
            let legacy = std::env::var("RUSTFLAGS").map_err(|error| {
                format!("reading the inherited RUSTFLAGS for the strict build: {error}")
            })?;
            legacy
                .split_whitespace()
                .map(str::to_owned)
                .collect::<Vec<_>>()
        }
    };
    Ok(compose_rustflags(STANDARD_RUSTFLAGS, &inherited))
}

pub(crate) fn recover_mutex_guard(mutex: &Mutex<()>) -> MutexGuard<'_, ()> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Returns `true` if `cargo kani` is available in the current environment.
///
/// Probes by running `cargo kani --version`. When `cargo-kani` is not
/// installed, `cargo` exits with a non-zero status and emits
/// `error: no such command: 'kani'`; `Command::output()` itself still succeeds
/// because the `cargo` binary was found. The boolean is derived from the exit
/// status alone, so no stderr parsing is required.
pub(crate) fn kani_is_installed() -> bool {
    Command::new("cargo")
        .args(["kani", "--version"])
        .output()
        .is_ok_and(|o| o.status.success())
}

/// The name of the variable that makes a missing Kani a failure.
pub(crate) const REQUIRE_KANI_VARIABLE: &str = "THEOREMC_REQUIRE_KANI";

/// Maps the `THEOREMC_REQUIRE_KANI` value to the required-Kani policy.
///
/// Only the exact value `1` requires Kani. The comparison is deliberate: an
/// `is_some()` rule would turn any stray value, including `0` or `false`, into
/// a required run, and treating "unset" as the required state would make every
/// developer machine red.
pub(crate) fn kani_required_from(value: Option<&std::ffi::OsStr>) -> bool {
    value.is_some_and(|declared| declared == "1")
}

/// What the Kani scenarios should do with one probe-plus-run outcome.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum KaniOutcome {
    /// The probe and the run both succeeded; the run's output follows.
    Ran(String),
    /// Kani is unavailable, so the check may be skipped.
    Skipped(String),
}

/// Classifies one availability probe and the Kani run that follows it.
///
/// The probe and the run have different meanings, and so do their failures. A
/// failed availability probe — a missing `cargo-kani`, a launch failure, or a
/// non-zero `--version` exit — means Kani is unavailable: a skip when the suite
/// runs without `require_kani`, and a failure when it is required.
///
/// Everything after a successful probe is a failure, whatever the error says.
/// A toolchain that answers `cargo kani --version` is installed, so a run that
/// then cannot load a shared library or produce output is a broken installation
/// rather than an absent optional tool. Downgrading such a failure to a skip is
/// the silent pass that the required-Kani jobs exist to prevent, so
/// [`KaniOutcome::Skipped`] is only ever produced for a failed probe.
///
/// # Errors
///
/// Returns the run's error unchanged when the probe succeeded, and the
/// required-Kani refusal when the probe failed under `require_kani`.
pub(crate) fn classify_kani_run<F>(
    check: &str,
    is_installed: bool,
    require_kani: bool,
    run: F,
) -> Result<KaniOutcome, String>
where
    F: FnOnce() -> Result<String, String>,
{
    if !is_installed {
        let reason = "the cargo kani --version probe failed";
        return if require_kani {
            Err(format!(
                "THEOREMC_REQUIRE_KANI=1 forbids skipping the Kani {check} check: {reason}"
            ))
        } else {
            Ok(KaniOutcome::Skipped(reason.to_owned()))
        };
    }

    run().map(KaniOutcome::Ran)
}

/// Runs one Kani check exactly as the BDD scenarios do.
///
/// This is the whole gate the scenarios execute: it reads the availability
/// probe and the raw `THEOREMC_REQUIRE_KANI` value, maps that value through
/// [`kani_required_from`], and classifies the outcome. Taking both inputs as
/// arguments means a test can drive the composition the scenarios rely on,
/// without mutating the process environment, and would fail if the mapping
/// were bypassed or replaced by an `is_some()` rule.
///
/// # Errors
///
/// Returns the required-Kani refusal when the probe failed and Kani is
/// required, and the run's error unchanged when the probe succeeded.
pub(crate) fn run_kani_check<F>(
    check: &str,
    is_installed: bool,
    require_kani: Option<&std::ffi::OsStr>,
    run: F,
) -> Result<KaniOutcome, String>
where
    F: FnOnce() -> Result<String, String>,
{
    classify_kani_run(check, is_installed, kani_required_from(require_kani), run)
}

fn command_result(
    subcommand: CargoSubcommand,
    output: &std::process::Output,
) -> Result<String, String> {
    if output.status.success() {
        return Ok(format!(
            "{}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr),
        ));
    }

    Err(format!(
        "cargo {} failed with status {}\nstdout:\n{}\nstderr:\n{}",
        subcommand.label(),
        output.status,
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr),
    ))
}

// refused_by: both_added_divergent · collision: none (no common ancestor text)
#[cfg(test)]
mod tests {
    //! Unit tests for the Kani probe-and-run policy.

    use std::cell::Cell;
    use std::ffi::OsStr;

    use rstest::rstest;

    use super::{KaniOutcome, classify_kani_run, compose_rustflags, run_kani_check};

    /// The loader failure observed when Kani's toolchain cannot start.
    const LOADER_ERROR: &str = "error while loading shared libraries: libLLVM.so";

    /// Builds the argument list a caller would pass in.
    fn flags(values: &[&str]) -> Vec<String> {
        values.iter().map(|value| (*value).to_owned()).collect()
    }
    /// Builds the argument list a caller would pass in.
    fn flags(values: &[&str]) -> Vec<String> {
        values.iter().map(|value| (*value).to_owned()).collect()
    }

    /// Builds a run closure that records whether it was invoked.
    ///
    /// Every failed-probe path must decide without starting a run, so the
    /// tests assert the flag is still `false` afterwards. Recording the
    /// invocation is stronger than relying on the outcome alone: a mutant that
    /// called the closure and discarded its result would leave the outcome
    /// correct but the flag set, and the assertion would fail.
    fn recording_run(invoked: &Cell<bool>) -> impl FnOnce() -> Result<String, String> + '_ {
        move || {
            invoked.set(true);
            Err("the Kani run must not start when the availability probe fails".to_owned())
        }
    }

    /// Only the exact value `1` requires Kani.
    ///
    /// This drives the whole gate the scenarios use, so it fails if the
    /// composition bypasses [`kani_required_from`] or replaces it with an
    /// `is_some()` rule. Every case uses a failed availability probe, so the
    /// run closure must never execute.
    #[rstest]
    #[case::unset(None, false)]
    #[case::one(Some("1"), true)]
    #[case::zero(Some("0"), false)]
    #[case::empty(Some(""), false)]
    #[case::true_word(Some("true"), false)]
    #[case::leading_zero(Some("01"), false)]
    fn only_the_exact_value_one_makes_the_failed_probe_fatal(
        #[case] value: Option<&str>,
        #[case] expected_failure: bool,
    ) {
        let os_value = value.map(OsStr::new);
        let invoked = Cell::new(false);

        let outcome = run_kani_check("listing", false, os_value, recording_run(&invoked));

        assert!(
            !invoked.get(),
            "a failed probe must not start the Kani run (THEOREMC_REQUIRE_KANI={value:?})"
        );
        if expected_failure {
            let error = outcome.expect_err("THEOREMC_REQUIRE_KANI=1 must fail a failed probe");
            assert!(
                error.contains("THEOREMC_REQUIRE_KANI=1"),
                "the failure should name the requirement, got: {error}"
            );
        } else {
            assert_eq!(
                outcome,
                Ok(KaniOutcome::Skipped(
                    "the cargo kani --version probe failed".to_owned()
                )),
                "THEOREMC_REQUIRE_KANI={value:?} should leave Kani optional"
            );
        }
    }

    #[test]
    fn a_missing_kani_toolchain_skips_the_check_when_kani_is_optional() {
        let invoked = Cell::new(false);

        let outcome = classify_kani_run("listing", false, false, recording_run(&invoked))
            .expect("an unavailable optional tool should skip rather than fail");

        assert!(!invoked.get(), "a failed probe must not start the Kani run");
        assert_eq!(
            outcome,
            KaniOutcome::Skipped("the cargo kani --version probe failed".to_owned()),
            "a failed probe should report why the check was skipped"
        );
    }

    #[test]
    fn a_missing_kani_toolchain_fails_the_check_when_kani_is_required() {
        let invoked = Cell::new(false);

        let error = classify_kani_run("listing", false, true, recording_run(&invoked))
            .expect_err("a required Kani must not skip when the probe fails");

        assert!(!invoked.get(), "a failed probe must not start the Kani run");
        assert!(
            error.contains("THEOREMC_REQUIRE_KANI=1") && error.contains("listing"),
            "the failure should name the requirement and the check, got: {error}"
        );
    }

    #[test]
    fn a_successful_probe_reports_the_run_output() {
        let outcome = classify_kani_run("listing", true, false, || Ok("harnesses".to_owned()))
            .expect("a successful run should report its output");

        assert_eq!(outcome, KaniOutcome::Ran("harnesses".to_owned()));
    }

    /// Every failure after a successful probe is reported, whatever it says.
    ///
    /// The loader error is the case that previously passed as a skip, so it
    /// must fail even when Kani is optional. The plain listing failure and the
    /// fixture build failure sit on the same post-probe path and must reach
    /// the caller too.
    #[rstest]
    #[case::loader_error("listing", LOADER_ERROR)]
    #[case::listing_failure("listing", "cargo kani list failed with status exit status: 1")]
    #[case::run_failure("verification", "cargo kani failed with status exit status: 1")]
    #[case::fixture_build_failure("listing", "could not compile fixture crate")]
    fn a_failure_after_a_successful_probe_fails_the_check(
        #[case] check: &str,
        #[case] error: &str,
    ) {
        let failure = classify_kani_run(check, true, false, || Err(error.to_owned()))
            .expect_err("a failure after a successful probe must fail the check");

        assert_eq!(
            failure, error,
            "the {check} error should propagate unchanged"
        );
    }

    #[test]
    fn compose_rustflags_without_inherited_flags_keeps_the_standard() {
        let composed = compose_rustflags("-Zthreads=8", &[]);

        assert_eq!(
            composed, "-Zthreads=8 -D warnings",
            "the standard and the denial should both be present"
        );
    }

    #[test]
    fn compose_rustflags_places_inherited_flags_before_the_denial() {
        let composed = compose_rustflags("-Zthreads=8", &flags(&["-Cdebuginfo=1"]));

        assert_eq!(
            composed, "-Zthreads=8 -Cdebuginfo=1 -D warnings",
            "inherited flags should sit between the standard and the denial"
        );
    }

    #[test]
    fn compose_rustflags_drops_a_weakening_lint_cap() {
        let composed = compose_rustflags(
            "-Zthreads=8",
            &flags(&["--cap-lints=warn", "-Cdebuginfo=1"]),
        );

        assert_eq!(
            composed, "-Zthreads=8 -Cdebuginfo=1 -D warnings",
            "an inherited cap must not survive to soften the denial"
        );
    }

    #[test]
    fn compose_rustflags_ignores_a_blank_inherited_argument() {
        let composed = compose_rustflags("-Zthreads=8", &flags(&["   "]));

        assert_eq!(
            composed, "-Zthreads=8 -D warnings",
            "a blank argument should not leave a stray space"
        );
    }
}
