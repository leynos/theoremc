//! Unit tests for the Kani probe-and-run policy.
//!
//! The policy decides whether a failed probe skips or fails, and proves that no
//! failure after a successful probe can be downgraded to a skip. The probe
//! outcome is an argument, so the tests never run a compiler or mutate the
//! process environment.

use std::cell::Cell;
use std::ffi::OsStr;

use rstest::rstest;

use super::{KaniOutcome, classify_kani_run, run_kani_check};

/// The loader failure observed when Kani's toolchain cannot start.
const LOADER_ERROR: &str = "error while loading shared libraries: libLLVM.so";

/// The reason a failed availability probe reports.
const PROBE_FAILURE: &str = "the cargo kani --version probe failed";

/// Returns a failed probe carrying [`PROBE_FAILURE`].
fn failed_probe() -> Result<(), String> {
    Err(PROBE_FAILURE.to_owned())
}

/// Builds a run closure that records whether it was invoked.
///
/// Every failed-probe path must decide without starting a run, so the tests
/// assert the flag is still `false` afterwards. Recording the invocation is
/// stronger than relying on the outcome alone: a mutant that called the closure
/// and discarded its result would leave the outcome correct but the flag set,
/// and the assertion would fail.
fn recording_run(invoked: &Cell<bool>) -> impl FnOnce() -> Result<String, String> + '_ {
    move || {
        invoked.set(true);
        Err("the Kani run must not start when the availability probe fails".to_owned())
    }
}

/// Only the exact value `1` requires Kani.
///
/// This drives the whole gate the scenarios use, so it fails if the composition
/// bypasses [`super::kani_required_from`] or replaces it with an `is_some()`
/// rule. Every case uses a failed availability probe, so the run closure must
/// never execute.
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

    let outcome = run_kani_check("listing", failed_probe(), os_value, recording_run(&invoked));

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
            Ok(KaniOutcome::Skipped(PROBE_FAILURE.to_owned())),
            "THEOREMC_REQUIRE_KANI={value:?} should leave Kani optional"
        );
    }
}

/// An unavailable optional Kani skips the check, naming the probe's reason.
#[test]
fn a_missing_kani_toolchain_skips_the_check_when_kani_is_optional() {
    let invoked = Cell::new(false);

    let outcome = classify_kani_run("listing", failed_probe(), false, recording_run(&invoked))
        .expect("an unavailable optional tool should skip rather than fail");

    assert!(!invoked.get(), "a failed probe must not start the Kani run");
    assert_eq!(
        outcome,
        KaniOutcome::Skipped(PROBE_FAILURE.to_owned()),
        "a failed probe should report why the check was skipped"
    );
}

/// A required Kani turns the same unavailability into a failure, naming both
/// the requirement and the check.
#[test]
fn a_missing_kani_toolchain_fails_the_check_when_kani_is_required() {
    let invoked = Cell::new(false);

    let error = classify_kani_run("listing", failed_probe(), true, recording_run(&invoked))
        .expect_err("a required Kani must not skip when the probe fails");

    assert!(!invoked.get(), "a failed probe must not start the Kani run");
    assert!(
        error.contains("THEOREMC_REQUIRE_KANI=1") && error.contains("listing"),
        "the failure should name the requirement and the check, got: {error}"
    );
}

/// The probe's own reason reaches both the skip and the refusal, so neither
/// hides why Kani was judged unusable.
#[test]
fn a_probe_reason_reaches_the_skip_and_the_refusal() {
    let optional = classify_kani_run("listing", Err(LOADER_ERROR.to_owned()), false, || {
        Ok("unused".to_owned())
    })
    .expect("an unavailable optional tool should skip");

    assert_eq!(
        optional,
        KaniOutcome::Skipped(LOADER_ERROR.to_owned()),
        "the probe's own reason must reach the skip"
    );

    let required = classify_kani_run("listing", Err(LOADER_ERROR.to_owned()), true, || {
        Ok("unused".to_owned())
    })
    .expect_err("a required Kani must not skip when the probe fails");

    assert!(
        required.contains(LOADER_ERROR),
        "the refusal must carry the probe's reason, got: {required}"
    );
}

/// A successful probe reports the run output unchanged.
///
/// This is the only path that lets a scenario assert on Kani's real output, so
/// the classifier must neither trim it nor replace it with a summary.
#[test]
fn a_successful_probe_reports_the_run_output() {
    let outcome = classify_kani_run("listing", Ok(()), false, || Ok("harnesses".to_owned()))
        .expect("a successful run should report its output");

    assert_eq!(
        outcome,
        KaniOutcome::Ran("harnesses".to_owned()),
        "a successful probe and run must return KaniOutcome::Ran with the unchanged output",
    );
}

/// Every failure after a successful probe is reported, whatever it says.
///
/// The loader error is the case that previously passed as a skip, so it must
/// fail even when Kani is optional. The plain listing failure and the fixture
/// build failure sit on the same post-probe path and must reach the caller too.
#[rstest]
#[case::loader_error("listing", LOADER_ERROR)]
#[case::listing_failure("listing", "cargo kani list failed with status exit status: 1")]
#[case::run_failure("verification", "cargo kani failed with status exit status: 1")]
#[case::fixture_build_failure("listing", "could not compile fixture crate")]
fn a_failure_after_a_successful_probe_fails_the_check(#[case] check: &str, #[case] error: &str) {
    let failure = classify_kani_run(check, Ok(()), false, || Err(error.to_owned()))
        .expect_err("a failure after a successful probe must fail the check");

    assert_eq!(
        failure, error,
        "the {check} error should propagate unchanged"
    );
}
