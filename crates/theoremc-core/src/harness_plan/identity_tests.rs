//! Tests for plan identity, provenance, and path normalization.

use rstest::rstest;

use super::{ObligationId, PathError, PlanProvenance, PlanSection, TheoremIdentity, TheoremPath};
use crate::schema::TheoremName;

/// Relative theorem paths normalize separators while preserving safe components.
#[rstest]
#[case::relative("theorems/idempotence.theorem", "theorems/idempotence.theorem")]
#[case::windows(
    r"theorems\nested\idempotence.theorem",
    "theorems/nested/idempotence.theorem"
)]
#[case::bare_file("idempotence.theorem", "idempotence.theorem")]
#[case::current_dir("./theorems/proof.theorem", "./theorems/proof.theorem")]
#[case::inner_current_dir("theorems/./proof.theorem", "theorems/./proof.theorem")]
fn a_relative_path_is_normalized(#[case] input: &str, #[case] expected: &str) {
    let path = TheoremPath::try_new(input).expect("a relative path is accepted");
    assert_eq!(path.as_str(), expected, "separators normalize to '/'");
}

/// Absolute paths, drive prefixes, and parent traversal are refused.
#[rstest]
#[case::absolute("/etc/theoremc/proof.theorem")]
#[case::windows_drive_forward("C:/work/proof.theorem")]
#[case::windows_drive_backslash(r"C:\work\proof.theorem")]
#[case::windows_drive_relative("C:proof.theorem")]
#[case::leading_parent("../escape.theorem")]
#[case::inner_parent("theorems/../escape.theorem")]
fn an_unsafe_path_is_rejected(#[case] input: &str) {
    assert!(
        TheoremPath::try_new(input).is_err(),
        "'{input}' must be rejected: a plan names a file inside the package",
    );
}

/// An empty theorem path is rejected with `PathError::Empty`.
#[test]
fn an_empty_path_is_rejected() {
    assert_eq!(
        TheoremPath::try_new(""),
        Err(PathError::Empty),
        "an empty path names no file",
    );
}

/// Unsafe paths retain their typed rejection reason.
#[rstest]
#[case::absolute("/etc/proof.theorem", "Absolute")]
#[case::windows_drive("C:/proof.theorem", "Absolute")]
#[case::parent("../proof.theorem", "NotRelative")]
fn the_rejection_reason_is_typed(#[case] input: &str, #[case] expected: &str) {
    let error = TheoremPath::try_new(input).expect_err("the path is rejected");
    let rendered = format!("{error:?}");
    assert!(
        rendered.contains(expected),
        "the error must be {expected}, got {rendered}",
    );
}

/// `TheoremIdentity` retains its path and name and reproduces the mangler key.
#[test]
fn theorem_identity_keeps_path_name_and_key() {
    let identity = TheoremIdentity::new(
        TheoremPath::try_new("theorems/idempotence.theorem").expect("relative"),
        TheoremName::new("NormalizeIsIdempotent".to_owned()).expect("valid"),
    );

    assert_eq!(
        identity.path().as_str(),
        "theorems/idempotence.theorem",
        "the path is retained",
    );
    assert_eq!(
        identity.name().as_str(),
        "NormalizeIsIdempotent",
        "the name is retained",
    );
    assert_eq!(
        identity.key(),
        "theorems/idempotence.theorem#NormalizeIsIdempotent",
        "the key matches mangle::theorem_key for the same inputs",
    );
    assert_eq!(
        identity.to_string(),
        identity.key(),
        "the display form is the theorem key",
    );
}

/// Document index belongs to provenance, not theorem identity.
#[test]
fn document_index_is_provenance_not_identity() {
    let first = TheoremIdentity::new(
        TheoremPath::try_new("theorems/proof.theorem").expect("relative"),
        TheoremName::new("Claim".to_owned()).expect("valid"),
    );
    let second = TheoremIdentity::new(
        TheoremPath::try_new("theorems/proof.theorem").expect("relative"),
        TheoremName::new("Claim".to_owned()).expect("valid"),
    );

    assert_eq!(
        first, second,
        "identity does not include the document index"
    );
    assert_ne!(
        PlanProvenance::new(0),
        PlanProvenance::new(1),
        "provenance does distinguish documents",
    );
    assert_eq!(
        PlanProvenance::new(3).document_index(),
        3,
        "the index is retained exactly",
    );
}

/// Each plan section renders with its zero-based root position.
#[rstest]
#[case::forall(PlanSection::Forall, "forall[0]")]
#[case::assume(PlanSection::Assume, "assume[0]")]
#[case::prove(PlanSection::Prove, "prove[0]")]
#[case::witness(PlanSection::Witness, "witness[0]")]
fn every_root_section_displays_with_its_position(
    #[case] section: PlanSection,
    #[case] expected: &str,
) {
    assert_eq!(
        ObligationId::root(section, 0).to_string(),
        expected,
        "roots display as section[position]",
    );
}

/// Root obligation identities order by section and position.
#[test]
fn root_identities_distinguish_section_and_position() {
    let prove_zero = ObligationId::root(PlanSection::Prove, 0);
    let prove_one = ObligationId::root(PlanSection::Prove, 1);
    let assume_zero = ObligationId::root(PlanSection::Assume, 0);

    assert_ne!(
        prove_zero, prove_one,
        "distinct positions are distinct identities"
    );
    assert_ne!(
        prove_zero, assume_zero,
        "distinct sections are distinct identities"
    );
    assert_eq!(prove_one.position(), 1, "the position is retained");
    assert_eq!(
        prove_one.section(),
        PlanSection::Prove,
        "the section is retained"
    );
}
