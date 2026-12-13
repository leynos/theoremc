//! Unit tests for the fixture Cargo runner.
//!
//! They cover the Kani probe-and-run policy, the bounded probe's three
//! outcomes, and the child build's flag composition, all of which decide
//! whether a scenario runs or skips.

use std::cell::Cell;
use std::env::VarError;
use std::ffi::{OsStr, OsString};
use std::path::PathBuf;
use std::time::Duration;

use cap_std::ambient_authority;
use cap_std::fs::PermissionsExt;
use rstest::rstest;

use super::{
    KaniAvailability, KaniOutcome, classify_kani_run, compose_rustflags, inherited_rustflags_from,
    probe_kani_within, reject_unfilterable_flags, run_kani_check,
};

/// The loader failure observed when Kani's toolchain cannot start.
const LOADER_ERROR: &str = "error while loading shared libraries: libLLVM.so";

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

    let outcome = run_kani_check(
        "listing",
        Err("the cargo kani --version probe failed".to_owned()),
        os_value,
        recording_run(&invoked),
    );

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

/// Checks that an unavailable Kani leaves the optional check skipped without
/// starting a run.
#[test]
fn a_missing_kani_toolchain_skips_the_check_when_kani_is_optional() {
    let invoked = Cell::new(false);

    let outcome = classify_kani_run(
        "listing",
        Err("the cargo kani --version probe failed".to_owned()),
        false,
        recording_run(&invoked),
    )
    .expect("an unavailable optional tool should skip rather than fail");

    assert!(!invoked.get(), "a failed probe must not start the Kani run");
    assert_eq!(
        outcome,
        KaniOutcome::Skipped("the cargo kani --version probe failed".to_owned()),
        "a failed probe should report why the check was skipped"
    );
}

/// Checks that an unavailable Kani fails the check when the environment requires
/// it, naming both the requirement and the check.
#[test]
fn a_missing_kani_toolchain_fails_the_check_when_kani_is_required() {
    let invoked = Cell::new(false);

    let error = classify_kani_run(
        "listing",
        Err("the cargo kani --version probe failed".to_owned()),
        true,
        recording_run(&invoked),
    )
    .expect_err("a required Kani must not skip when the probe fails");

    assert!(!invoked.get(), "a failed probe must not start the Kani run");
    assert!(
        error.contains("THEOREMC_REQUIRE_KANI=1") && error.contains("listing"),
        "the failure should name the requirement and the check, got: {error}"
    );
}

/// Checks that a successful probe returns the run output unchanged.
#[test]
fn a_successful_probe_reports_the_run_output() {
    let outcome = classify_kani_run("listing", Ok(()), false, || Ok("harnesses".to_owned()))
        .expect("a successful run should report its output");

    assert_eq!(
        outcome,
        KaniOutcome::Ran("harnesses".to_owned()),
        "a successful run must report KaniOutcome::Ran with the run output"
    );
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
    let failure = classify_kani_run(check, Ok(()), false, || Err(error.to_owned()))
        .expect_err("a failure after a successful probe must fail the check");

    assert_eq!(
        failure, error,
        "the {check} error should propagate unchanged"
    );
}

/// Composition keeps the standard and the denial and drops lint overrides.
///
/// Lint caps and allow flags survive the appended `-D warnings`, so every
/// spelling is dropped while ordinary inherited flags pass through.
#[rstest]
#[case::no_inherited(&[], &["-Zthreads=8", "-D", "warnings"])]
#[case::inherited(&["-Cdebuginfo=1"], &["-Zthreads=8", "-Cdebuginfo=1", "-D", "warnings"])]
#[case::joined_cap(
    &["--cap-lints=warn", "-Cdebuginfo=1"],
    &["-Zthreads=8", "-Cdebuginfo=1", "-D", "warnings"],
)]
#[case::separated_cap(
    &["--cap-lints", "warn", "-Cdebuginfo=1"],
    &["-Zthreads=8", "-Cdebuginfo=1", "-D", "warnings"],
)]
#[case::joined_short_allow(
    &["-Aunused_variables", "-Cdebuginfo=1"],
    &["-Zthreads=8", "-Cdebuginfo=1", "-D", "warnings"],
)]
#[case::separated_short_allow(
    &["-A", "unused_variables", "-Cdebuginfo=1"],
    &["-Zthreads=8", "-Cdebuginfo=1", "-D", "warnings"],
)]
#[case::joined_long_allow(
    &["--allow=unused_variables", "-Cdebuginfo=1"],
    &["-Zthreads=8", "-Cdebuginfo=1", "-D", "warnings"],
)]
#[case::separated_long_allow(
    &["--allow", "unused_variables", "-Cdebuginfo=1"],
    &["-Zthreads=8", "-Cdebuginfo=1", "-D", "warnings"],
)]
fn compose_rustflags_keeps_the_standard_and_drops_lint_overrides(
    #[case] inherited: &[&str],
    #[case] expected: &[&str],
) {
    assert_eq!(
        compose_rustflags("-Zthreads=8", &flags(inherited)),
        flags(expected),
        "composed flags for inherited {inherited:?}"
    );
}

/// Checks that an inherited argument containing spaces stays one argument, so a
/// linker option is not split.
#[test]
fn compose_rustflags_preserves_an_argument_containing_spaces() {
    let spaced = "-Clink-arg=-fuse-ld=my linker";
    let composed = compose_rustflags("-Zthreads=8", &flags(&[spaced]));

    assert!(
        composed.iter().any(|flag| flag == spaced),
        "an encoded argument with spaces must stay one argument: {composed:?}"
    );
}

/// Checks that the encoded variable masks legacy flags whenever it is present.
///
/// Cargo treats an empty `CARGO_ENCODED_RUSTFLAGS` as an explicit empty list,
/// so the legacy variable must not leak through; only an absent encoded
/// variable falls back to it.
#[rstest]
#[case::empty_encoded_masks_legacy(
    Ok(String::new()),
    Ok("--cfg=kani".to_owned()),
    &[]
)]
#[case::absent_encoded_uses_legacy(
    Err(VarError::NotPresent),
    Ok("--cfg=kani -Cdebuginfo=1".to_owned()),
    &["--cfg=kani", "-Cdebuginfo=1"]
)]
#[case::encoded_wins_when_present(
    Ok("-Zthreads=8\u{1f}-D\u{1f}warnings".to_owned()),
    Ok("--cfg=kani".to_owned()),
    &["-Zthreads=8", "-D", "warnings"]
)]
#[case::both_absent(Err(VarError::NotPresent), Err(VarError::NotPresent), &[])]
fn inherited_flags_prefer_the_encoded_variable(
    #[case] encoded: Result<String, VarError>,
    #[case] legacy: Result<String, VarError>,
    #[case] expected: &[&str],
) {
    assert_eq!(
        inherited_rustflags_from(encoded, legacy),
        Ok(flags(expected)),
        "the encoded variable must be authoritative whenever it is present"
    );
}

/// Checks that an unreadable flag variable fails and names itself.
///
/// A non-Unicode value is not the same as an absent one: silently dropping it
/// would let the strict consumer build run with fewer flags than the host
/// intended.
#[test]
fn an_unreadable_flag_variable_names_the_variable() {
    let encoded = inherited_rustflags_from(
        Err(VarError::NotUnicode(OsString::from("bad"))),
        Ok(String::new()),
    )
    .expect_err("a non-Unicode encoded value must fail");

    assert!(
        encoded.contains("CARGO_ENCODED_RUSTFLAGS"),
        "the error must name the encoded variable, got: {encoded}"
    );

    let legacy = inherited_rustflags_from(
        Err(VarError::NotPresent),
        Err(VarError::NotUnicode(OsString::from("bad"))),
    )
    .expect_err("a non-Unicode legacy value must fail");

    assert!(
        legacy.contains("RUSTFLAGS"),
        "the error must name the legacy variable, got: {legacy}"
    );
}

/// Checks that a joined `--force-warn` cannot bypass the warning denial.
#[test]
fn a_joined_force_warn_is_rejected() {
    let error = reject_unfilterable_flags(&flags(&["--force-warn=unexpected_cfgs"]))
        .expect_err("a joined --force-warn must fail the strict build");
    assert!(
        error.contains("--force-warn"),
        "the error must name the option, got: {error}"
    );
}

/// Checks that a separated `--force-warn` cannot bypass the warning denial.
#[test]
fn a_separated_force_warn_is_rejected() {
    let error = reject_unfilterable_flags(&flags(&["--force-warn", "unexpected_cfgs"]))
        .expect_err("a separated --force-warn must fail the strict build");
    assert!(
        error.contains("--force-warn"),
        "the error must name the option, got: {error}"
    );
}

/// Checks that an inherited response file cannot hide a weakening flag.
#[test]
fn an_inherited_response_file_is_rejected() {
    let error = reject_unfilterable_flags(&flags(&["@/tmp/flags.rsp"]))
        .expect_err("an inherited response file must fail the strict build");
    assert!(
        error.contains("response file"),
        "the error must name the response file, got: {error}"
    );
}

/// Checks that ordinary inherited flags pass the bypass check unchanged.
#[test]
fn ordinary_inherited_flags_pass_the_bypass_check() {
    assert_eq!(
        reject_unfilterable_flags(&flags(&["-Zthreads=8", "--cfg=kani", "-Cdebuginfo=1"])),
        Ok(()),
        "flags without --force-warn must be accepted"
    );
}

/// A stub `sh` script named `name`, on `PATH`, for the probe tests.
///
/// The probe spawns `program kani --version`, so the stub answers the probe
/// without a compiler. The directory is returned to keep the stub alive.
#[cfg(unix)]
fn stub_program(name: &str, body: &str) -> (tempfile::TempDir, std::path::PathBuf) {
    let temp = tempfile::tempdir().expect("create a scratch directory");
    let dir = cap_std::fs::Dir::open_ambient_dir(temp.path(), ambient_authority())
        .expect("open the directory");
    dir.write(name, format!("#!/bin/sh\n{body}\n"))
        .expect("write the stub");
    dir.set_permissions(name, cap_std::fs::Permissions::from_mode(0o755))
        .expect("make the stub executable");
    let path = temp.path().join(name);
    (temp, path)
}

#[cfg(unix)]
#[test]
fn a_probe_that_succeeds_reports_kani_as_available() {
    let (_temp, program) = stub_program("cargo-ok", "exit 0");

    let outcome = probe_kani_within(&program, Duration::from_secs(10));

    assert!(
        matches!(outcome, Ok(KaniAvailability::Available)),
        "a successful probe must report availability, got {outcome:?}",
    );
}

#[cfg(unix)]
#[test]
fn a_probe_that_fails_carries_the_reason_from_stderr() -> Result<(), String> {
    let (_temp, program) = stub_program(
        "cargo-missing",
        "echo \"error: no such command: 'kani'\" >&2; exit 101",
    );

    let outcome = probe_kani_within(&program, Duration::from_secs(10));

    let Ok(KaniAvailability::Unavailable(reason)) = outcome else {
        return Err(format!(
            "a failing probe must report unavailability, got {outcome:?}"
        ));
    };
    if !reason.contains("no such command") {
        return Err(format!(
            "the reason must come from the probe's stderr, got: {reason}"
        ));
    }
    Ok(())
}

#[test]
fn a_probe_that_cannot_start_is_an_error_not_a_skip() {
    let missing = PathBuf::from("/nonexistent/cargo-for-the-kani-probe");

    let outcome = probe_kani_within(&missing, Duration::from_secs(10));

    assert!(
        outcome.is_err(),
        "a probe that cannot start must fail the test, got {outcome:?}",
    );
}

#[cfg(unix)]
#[test]
fn a_probe_that_outlives_its_deadline_reports_a_timeout() {
    let (_temp, program) = stub_program("cargo-hung", "exec sleep 30");
    let started = std::time::Instant::now();

    let outcome = probe_kani_within(&program, Duration::from_millis(300));

    assert!(
        matches!(outcome, Ok(KaniAvailability::TimedOut(_))),
        "a hung probe must be distinguishable from a missing one, got {outcome:?}",
    );
    assert!(
        started.elapsed() < Duration::from_secs(20),
        "the probe must return at its deadline",
    );
}
