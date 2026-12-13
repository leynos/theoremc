//! Unit tests for the child build's inherited-flag composition.
//!
//! An inherited flag set can weaken or bypass the warning denial, so the
//! composition is covered independently of the process it feeds.

use std::env::VarError;
use std::ffi::OsString;

use rstest::rstest;

use test_helpers::MockEnv;

use super::{
    StandardFlags, compose_rustflags, inherited_rustflags, inherited_rustflags_from,
    reject_unfilterable_flags,
};

/// Builds the argument list a caller would pass in.
fn flags(values: &[&str]) -> Vec<String> {
    values.iter().map(|value| (*value).to_owned()).collect()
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
        compose_rustflags(StandardFlags("-Zthreads=8"), &flags(inherited)),
        flags(expected),
        "composed flags for inherited {inherited:?}"
    );
}

/// Checks that an inherited argument containing spaces stays one argument, so a
/// linker option is not split.
#[test]
fn compose_rustflags_preserves_an_argument_containing_spaces() {
    let spaced = "-Clink-arg=-fuse-ld=my linker";
    let composed = compose_rustflags(StandardFlags("-Zthreads=8"), &flags(&[spaced]));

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

/// Checks that filtering cannot create a suppression the raw list hid.
///
/// `-Z`, `-Awarnings`, `crate-attr=allow(...)` is harmless raw: the `-A`
/// sits between `-Z` and the attribute, so neither is read as a crate
/// attribute. Filtering drops the `-A`, leaving `-Z crate-attr=allow(...)`,
/// which injects the suppression; the composed list must be checked too.
#[test]
fn filtering_cannot_create_a_suppression() {
    let inherited = flags(&["-Z", "-Awarnings", "crate-attr=allow(unexpected_cfgs)"]);

    assert_eq!(
        reject_unfilterable_flags(&inherited),
        Ok(()),
        "the raw list has the -A between -Z and the attribute"
    );

    let composed = compose_rustflags(StandardFlags("-Zthreads=8"), &inherited);

    assert!(
        reject_unfilterable_flags(&composed).is_err(),
        "the filtered list must be rejected once the -A is gone: {composed:?}"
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

/// Checks that an injected lint-suppressing crate attribute is rejected in
/// every spelling, including behind a comment.
///
/// A crate attribute is passed to rustc verbatim, so a comment does not change
/// what it reads, and `-Zcrate-attr` takes its value joined, separated or split
/// across a bare `-Z`. A check that only looked at the joined form, or only the
/// first token, would let one of these through.
#[rstest]
#[case::joined(&["-Zcrate-attr=allow(unexpected_cfgs)"], "crate attribute")]
#[case::separated(
    &["-Zcrate-attr", "allow(unexpected_cfgs)"],
    "allow(unexpected_cfgs)"
)]
#[case::split_after_z(&["-Z", "crate-attr=allow(unexpected_cfgs)"], "crate attribute")]
#[case::commented(
    &["-Zcrate-attr=// note\n#[allow(unexpected_cfgs)]"],
    "crate attribute"
)]
#[case::underscore_joined(&["-Zcrate_attr=allow(unexpected_cfgs)"], "crate attribute")]
#[case::separated_hyphen(&["-Zcrate-attr", "allow(unexpected_cfgs)"], "crate attribute")]
#[case::separated_underscore(
    &["-Zcrate_attr", "allow(unexpected_cfgs)"],
    "crate attribute"
)]
#[case::underscore_split(&["-Z", "crate_attr=allow(unexpected_cfgs)"], "crate attribute")]
#[case::behind_a_string_literal(
    &["-Zcrate-attr=cfg_attr(all(), doc = \"https://example.invalid\", allow(unexpected_cfgs))"],
    "crate attribute"
)]
fn a_lint_suppressing_crate_attribute_is_rejected(
    #[case] inherited: &[&str],
    #[case] expected: &str,
) {
    let error = reject_unfilterable_flags(&flags(inherited))
        .expect_err("an injected suppression must fail the strict build");
    assert!(
        error.contains(expected),
        "the error must name the injected attribute, got: {error}"
    );
}

/// Checks that a crate attribute which sets no lint level is allowed.
///
/// Rejecting every crate attribute would break an inherited `feature(...)`,
/// which cannot hide a warning.
#[test]
fn a_crate_attribute_without_a_lint_level_is_accepted() {
    assert_eq!(
        reject_unfilterable_flags(&flags(&["-Zcrate-attr=feature(nightly)"])),
        Ok(()),
        "a crate attribute that sets no lint level must be accepted"
    );
}

/// Checks that the inherited flags are read through the injected environment.
///
/// A test cannot set the process's flag variables safely, so the values come
/// from `MockEnv`; a reader that still consulted the process would return the
/// empty list and fail the assertion.
#[test]
fn the_inherited_flags_are_read_through_the_environment() {
    let mut environment = MockEnv::new();
    environment
        .expect_raw()
        .withf(|key| key == "CARGO_ENCODED_RUSTFLAGS")
        .returning(|_| Ok("-Zthreads=8\u{1f}-D".to_owned()));
    environment
        .expect_raw()
        .withf(|key| key == "RUSTFLAGS")
        .returning(|_| Err(VarError::NotPresent));

    assert_eq!(
        inherited_rustflags(&environment),
        Ok(flags(&["-Zthreads=8", "-D"])),
        "the encoded value must come from the injected environment"
    );
}

/// Checks that a `--cfg` value is not mistaken for an injected attribute.
///
/// A conditional-compilation key may name anything, including text that looks
/// like the crate attribute; only a `-Z` option injects one, so a plain value
/// must pass the bypass check — both a `key=value` pair and a bare key whose
/// next argument happens to be a lint flag.
#[rstest]
#[case::cfg_key_value(&["--cfg", "crate_attr=allow(unexpected_cfgs)"])]
#[case::cfg_bare_key_before_a_denial(&["--cfg", "crate_attr", "--deny=unused_variables"])]
fn a_cfg_value_resembling_a_crate_attribute_is_accepted(#[case] inherited: &[&str]) {
    assert_eq!(
        reject_unfilterable_flags(&flags(inherited)),
        Ok(()),
        "a cfg value with no -Z prefix must be accepted"
    );
}
