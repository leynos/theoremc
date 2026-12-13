//! Tests for the rustflag policy a strict-warning fixture build uses.

use std::env::VarError;
use std::ffi::OsString;

use rstest::rstest;

/// Builds the argument list a caller would pass in.
fn flags(values: &[&str]) -> Vec<String> {
    values.iter().map(|value| (*value).to_owned()).collect()
}

/// Composing drops inherited lint overrides, keeps the standard flags, and
/// appends the warning denial.
///
/// A `--cap-lints` or `--allow` inherited from the host would otherwise
/// neutralize `-D warnings`, which is the whole point of the strict build.
#[rstest]
#[case::drops_cap_lints(&["--cap-lints", "warn"], &["-Zthreads=8", "-D", "warnings"])]
#[case::drops_joined_allow(&["--allow=unused"], &["-Zthreads=8", "-D", "warnings"])]
#[case::keeps_ordinary(&["-Copt-level=1"], &["-Zthreads=8", "-Copt-level=1", "-D", "warnings"])]
fn compose_rustflags_keeps_the_standard_and_drops_lint_overrides(
    #[case] inherited: &[&str],
    #[case] expected: &[&str],
) {
    assert_eq!(
        super::compose_rustflags("-Zthreads=8", &flags(inherited)),
        flags(expected),
        "composed flags for inherited {inherited:?}"
    );
}

/// Checks that an inherited argument containing spaces stays one argument, so a
/// linker option is not split.
#[test]
fn compose_rustflags_preserves_an_argument_containing_spaces() {
    let spaced = "-Clink-arg=-fuse-ld=my linker";
    let composed = super::compose_rustflags("-Zthreads=8", &flags(&[spaced]));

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
        super::inherited_rustflags_from(encoded, legacy),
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
    let encoded = super::inherited_rustflags_from(
        Err(VarError::NotUnicode(OsString::from("bad"))),
        Ok(String::new()),
    )
    .expect_err("a non-Unicode encoded value must fail");

    assert!(
        encoded.contains("CARGO_ENCODED_RUSTFLAGS"),
        "the error must name the encoded variable, got: {encoded}"
    );

    let legacy = super::inherited_rustflags_from(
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
    let error = super::reject_unfilterable_flags(&flags(&["--force-warn=unexpected_cfgs"]))
        .expect_err("a joined --force-warn must fail the strict build");
    assert!(
        error.contains("--force-warn"),
        "the error must name the option, got: {error}"
    );
}

/// Checks that a separated `--force-warn` cannot bypass the warning denial.
#[test]
fn a_separated_force_warn_is_rejected() {
    let error = super::reject_unfilterable_flags(&flags(&["--force-warn", "unexpected_cfgs"]))
        .expect_err("a separated --force-warn must fail the strict build");
    assert!(
        error.contains("--force-warn"),
        "the error must name the option, got: {error}"
    );
}

/// Checks that an inherited response file cannot hide a weakening flag.
#[test]
fn an_inherited_response_file_is_rejected() {
    let error = super::reject_unfilterable_flags(&flags(&["@/tmp/flags.rsp"]))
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
        super::reject_unfilterable_flags(&flags(&["-Zthreads=8", "--cfg=kani", "-Cdebuginfo=1"])),
        Ok(()),
        "flags without --force-warn must be accepted"
    );
}

/// The injectable reader sees the real precedence rules without an environment
/// mutation.
///
/// The closure stands in for `std::env::var`, so this test can prove that an
/// encoded value wins over the legacy one even when both are present, which is
/// Cargo's own rule.
#[test]
fn the_injected_reader_keeps_the_encoded_variable_authoritative() {
    let read = |variable: &str| match variable {
        "CARGO_ENCODED_RUSTFLAGS" => Ok("-Zthreads=8\u{1f}-Dwarnings".to_owned()),
        "RUSTFLAGS" => Ok("--cfg=kani".to_owned()),
        _ => Err(VarError::NotPresent),
    };

    let inherited =
        super::inherited_rustflags_with(read).expect("a readable pair of variables must compose");

    assert_eq!(
        inherited,
        flags(&["-Zthreads=8", "-Dwarnings"]),
        "an encoded value must hide the legacy variable",
    );
}
