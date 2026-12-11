//! Unit tests for the fixture Cargo runner.
//!
//! They cover the Kani probe-and-run policy, the child build's flag
//! composition, and the build-directory policy of each subcommand, all of
//! which decide whether a scenario runs or skips.

use std::cell::Cell;
use std::env::VarError;
use std::ffi::{OsStr, OsString};

use camino::Utf8PathBuf;
use rstest::rstest;

use super::{
    CargoSubcommand, KaniOutcome, classify_kani_run, compose_rustflags, inherited_rustflags_from,
    prepared_command, reject_unfilterable_flags, run_kani_check,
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

/// Checks that an unavailable Kani leaves the optional check skipped without
/// starting a run.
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

/// Checks that an unavailable Kani fails the check when the environment requires
/// it, naming both the requirement and the check.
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

/// Checks that a successful probe returns the run output unchanged.
#[test]
fn a_successful_probe_reports_the_run_output() {
    let outcome = classify_kani_run("listing", true, false, || Ok("harnesses".to_owned()))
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
    let failure = classify_kani_run(check, true, false, || Err(error.to_owned()))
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

/// An absolute fixture root inside the platform's temporary directory.
///
/// The runner rejects a target that is not absolute, and a literal `/fixture`
/// is not absolute on Windows because it has no drive prefix. Deriving the
/// root from the platform's temporary directory keeps these cases portable.
fn fixture_root() -> Utf8PathBuf {
    let root = std::env::temp_dir();
    Utf8PathBuf::from_path_buf(root).expect("the temporary directory path is valid UTF-8")
}

/// What a prepared command records for one environment variable.
///
/// `std::process::Command` distinguishes three cases and the tests must too:
/// leaving a variable untouched lets the parent's value leak into the child,
/// which is exactly what the fixture exists to prevent.
#[derive(Debug, PartialEq, Eq)]
enum EnvState {
    /// The command neither sets nor removes the variable.
    Untouched,
    /// The command removes the variable from the child environment.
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

/// The build-directory policy a subcommand must select.
#[derive(Debug, Clone, Copy)]
enum BuildDirExpectation {
    /// Pin the build directory to the target the caller supplied.
    PinnedToTarget,
    /// Remove the variable so the subcommand owns its build directory.
    Removed,
}

/// A plain build pins the build directory; the Kani subcommands never do.
#[rstest]
#[case::build(CargoSubcommand::Build, BuildDirExpectation::PinnedToTarget)]
#[case::kani_list(CargoSubcommand::KaniList, BuildDirExpectation::Removed)]
#[case::kani(CargoSubcommand::Kani, BuildDirExpectation::Removed)]
fn prepared_commands_pin_the_build_directory_only_for_a_plain_build(
    #[case] subcommand: CargoSubcommand,
    #[case] expectation: BuildDirExpectation,
) {
    let manifest = fixture_root();
    let target = manifest.join("target");

    let command = prepared_command(subcommand, &manifest, &target)
        .expect("an absolute fixture target is accepted");

    let expected = match expectation {
        BuildDirExpectation::PinnedToTarget => EnvState::Exported(target.to_string()),
        BuildDirExpectation::Removed => EnvState::Removed,
    };
    assert_eq!(
        environment(&command, "CARGO_BUILD_BUILD_DIR"),
        expected,
        "{} must choose the right build-directory policy",
        subcommand.label(),
    );
}
