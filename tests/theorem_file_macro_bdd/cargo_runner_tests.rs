//! Unit tests for the macro runner's command preparation and Kani policy.

//! Unit tests for the Kani probe-and-run policy.

use std::cell::Cell;
use std::ffi::OsStr;

use rstest::rstest;

use super::{CargoSubcommand, KaniOutcome, classify_kani_run, prepared_command, run_kani_check};

/// The loader failure observed when Kani's toolchain cannot start.
const LOADER_ERROR: &str = "error while loading shared libraries: libLLVM.so";

/// What a prepared command records for one environment variable.
#[derive(Debug, PartialEq, Eq)]
enum EnvState {
    /// The variable is removed from the child environment.
    Removed,
    /// The command neither sets nor removes the variable, so the child
    /// inherits the caller's value.
    Untouched,
    /// The variable is exported with this value.
    Exported(String),
}

fn environment(command: &std::process::Command, name: &str) -> EnvState {
    let Some((_, recorded)) = command.get_envs().find(|(key, _)| *key == OsStr::new(name)) else {
        return EnvState::Untouched;
    };
    recorded.map_or(EnvState::Removed, |exported| {
        EnvState::Exported(exported.to_string_lossy().into_owned())
    })
}

/// A plain build pins the build directory; the Kani subcommands never do.
#[rstest]
#[case::build(CargoSubcommand::Build, EnvState::Exported("/fixture/target".to_owned()))]
#[case::kani_list(CargoSubcommand::KaniList, EnvState::Removed)]
#[case::kani(CargoSubcommand::Kani, EnvState::Removed)]
fn prepared_commands_pin_the_build_directory_only_for_a_plain_build(
    #[case] subcommand: CargoSubcommand,
    #[case] expected: EnvState,
) {
    let manifest = camino::Utf8Path::new("/fixture");
    let target = camino::Utf8Path::new("/fixture/target");

    let command = prepared_command(subcommand, manifest, target)
        .expect("an absolute fixture target is accepted");

    assert_eq!(
        environment(&command, "CARGO_BUILD_BUILD_DIR"),
        expected,
        "{} must choose the right build-directory policy",
        subcommand.label(),
    );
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
fn a_failure_after_a_successful_probe_fails_the_check(#[case] check: &str, #[case] error: &str) {
    let failure = classify_kani_run(check, true, false, || Err(error.to_owned()))
        .expect_err("a failure after a successful probe must fail the check");

    assert_eq!(
        failure, error,
        "the {check} error should propagate unchanged"
    );
}
