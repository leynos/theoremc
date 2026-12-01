//! Grammar and matching tests for package specifications.

use pretty_assertions::assert_eq;
use rstest::rstest;
use semver::Version;

use super::{PackageSpec, PartialVersion, SpecError};

#[rstest]
#[case::bare_name("app", "app")]
#[case::major_only("app@1", "app@1")]
#[case::major_minor("app@1.4", "app@1.4")]
#[case::complete("app@1.4.3", "app@1.4.3")]
#[case::prerelease("app@1.4.3-alpha.1", "app@1.4.3-alpha.1")]
#[case::build_metadata("app@1.2.3+build.5", "app@1.2.3+build.5")]
#[case::prerelease_and_build("app@1.4.3-alpha.1+build.5", "app@1.4.3-alpha.1+build.5")]
#[case::colon_form("app:1.4", "app@1.4")]
#[case::hyphenated("foo-bar@0.1.0", "foo-bar@0.1.0")]
#[case::underscored("foo_bar@0.1.0", "foo_bar@0.1.0")]
#[case::uppercase("OpenSSL", "OpenSSL")]
#[case::unicode_name("café", "café")]
#[case::unicode_combining_mark("cafe\u{0301}", "cafe\u{0301}")]
#[case::unicode_name_with_version("日本語@1.0.0", "日本語@1.0.0")]
#[case::version_id("path+file:///ws/app#0.1.0", "path+file:///ws/app#0.1.0")]
#[case::name_version_id("path+file:///ws#app@0.1.0", "path+file:///ws#app@0.1.0")]
#[case::bracket_in_id(
    "path+file:///ws/weird[1]#app@0.1.0",
    "path+file:///ws/weird[1]#app@0.1.0"
)]
fn accepted_specifications_round_trip_their_stable_form(#[case] text: &str, #[case] shown: &str) {
    let spec = PackageSpec::parse(text).expect("the specification must be accepted");

    assert_eq!(spec.to_string(), shown, "unexpected canonical form");
}

#[rstest]
#[case::empty("")]
#[case::missing_name("@1")]
#[case::missing_version("foo@")]
#[case::non_numeric_version("foo@x")]
#[case::too_many_components("foo@1.2.3.4")]
#[case::dot_in_name("foo.bar")]
#[case::slash_in_name("foo/bar")]
#[case::prerelease_without_patch("foo@1.4-alpha")]
#[case::empty_prerelease("foo@1.4.3-")]
#[case::both_separators("foo@1:2")]
#[case::leading_digit("1foo")]
#[case::build_without_patch("foo@1.2+build.5")]
#[case::empty_build("foo@1.2.3+")]
fn malformed_specifications_are_rejected(#[case] text: &str) {
    let error = PackageSpec::parse(text).expect_err("the specification must be rejected");

    assert!(
        matches!(error, SpecError::Invalid { .. } | SpecError::Empty),
        "unexpected error for {text:?}: {error:?}"
    );
}

#[rstest]
#[case::trailing_star("foo*")]
#[case::single_character("f?o")]
#[case::character_class("[f]oo")]
fn globs_are_rejected(#[case] text: &str) {
    let error = PackageSpec::parse(text).expect_err("globs must be rejected");

    assert!(
        matches!(error, SpecError::GlobUnsupported { .. }),
        "unexpected error for {text:?}: {error:?}"
    );
}

#[rstest]
#[case::major("1", Version::new(1, 4, 3), true)]
#[case::major_minor("1.4", Version::new(1, 4, 3), true)]
#[case::complete("1.4.3", Version::new(1, 4, 3), true)]
#[case::major_mismatch("2", Version::new(1, 4, 3), false)]
#[case::minor_mismatch("1.5", Version::new(1, 4, 3), false)]
#[case::patch_mismatch("1.4.4", Version::new(1, 4, 3), false)]
#[case::prerelease_matches("1.4.3-alpha.1", Version::parse("1.4.3-alpha.1").expect("valid"), true)]
#[case::prerelease_mismatch("1.4.3-alpha.2", Version::parse("1.4.3-alpha.1").expect("valid"), false)]
#[case::absent_prerelease_does_not_match(
    "1.4.3",
    Version::parse("1.4.3-alpha.1").expect("valid"),
    false
)]
#[case::build_matches("1.4.3+build.1", Version::parse("1.4.3+build.1").expect("valid"), true)]
#[case::build_mismatch("1.4.3+build.1", Version::parse("1.4.3+build.2").expect("valid"), false)]
#[case::absent_build_matches("1.4.3", Version::parse("1.4.3+build.2").expect("valid"), true)]
fn partial_versions_match_componentwise(
    #[case] partial: &str,
    #[case] version: Version,
    #[case] expected: bool,
) {
    let parsed = PartialVersion::parse(partial).expect("the partial version must be accepted");

    assert_eq!(
        parsed.matches(&version),
        expected,
        "unexpected match of {partial} against {version}"
    );
}
