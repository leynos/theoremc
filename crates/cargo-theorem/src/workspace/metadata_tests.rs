//! Translation tests over recorded `cargo metadata` JSON documents.
//!
//! The documents under `tests/data/metadata/` were derived from real Cargo
//! output on a virtual workspace with four members, a path dependency, and
//! `default-members = ["app", "foo"]`. Each failure document changes exactly
//! one consistency property so the translator's rejection is attributable.

use cargo_metadata::MetadataCommand;
use pretty_assertions::assert_eq;

use super::snapshot_from_metadata;
use crate::workspace::error::MetadataError;
use crate::workspace::model::PackageName;

/// A virtual workspace using Cargo's pre-1.77 `#version` identifier shape.
const VIRTUAL: &str = include_str!("../../tests/data/metadata/virtual_workspace.json");
/// The same workspace using the `#name@version` identifier shape.
const NAME_VERSION_IDS: &str = include_str!("../../tests/data/metadata/name_version_ids.json");
/// A document that also lists a non-member package named `foo` at 0.2.0.
const NON_MEMBERS: &str = include_str!("../../tests/data/metadata/non_members.json");
/// A document without `workspace_default_members`.
const MISSING_DEFAULTS: &str = include_str!("../../tests/data/metadata/missing_defaults.json");
/// A document whose default member is not a member.
const DEFAULT_NOT_MEMBER: &str = include_str!("../../tests/data/metadata/default_not_member.json");
/// A document that omits a member's package record.
const MEMBER_WITHOUT_PACKAGE: &str =
    include_str!("../../tests/data/metadata/member_without_package.json");
/// A document with two members named `foo`.
const DUPLICATE_NAME: &str = include_str!("../../tests/data/metadata/duplicate_name.json");
/// A document with an unparsable version.
const INVALID_VERSION: &str = include_str!("../../tests/data/metadata/invalid_version.json");

/// Parse a recorded document the way the adapter does.
fn parse(document: &str) -> cargo_metadata::Metadata {
    MetadataCommand::parse(document).expect("the recorded document must parse")
}

/// Return the member names of a snapshot.
fn member_names(snapshot: &crate::workspace::model::WorkspaceSnapshot) -> Vec<&str> {
    snapshot
        .members()
        .iter()
        .map(|member| member.name().as_str())
        .collect()
}

#[test]
fn virtual_workspace_keeps_its_members_and_defaults() {
    let snapshot = snapshot_from_metadata(&parse(VIRTUAL)).expect("the document is consistent");

    assert_eq!(
        member_names(&snapshot),
        ["app", "foo", "foo-bar", "foo_bar"],
        "members must be name-sorted and complete"
    );
    assert_eq!(
        snapshot.default_members(),
        [PackageName::new("app"), PackageName::new("foo")],
        "Cargo's default members must be preserved"
    );
    assert_eq!(
        snapshot.root(),
        camino::Utf8Path::new("/fixture"),
        "the workspace root must be preserved"
    );
}

#[test]
fn name_version_identifier_shape_translates_the_same_workspace() {
    let snapshot =
        snapshot_from_metadata(&parse(NAME_VERSION_IDS)).expect("the document is consistent");

    assert_eq!(
        member_names(&snapshot),
        ["app", "foo", "foo-bar", "foo_bar"],
        "both identifier shapes must translate identically"
    );
}

#[test]
fn non_member_packages_are_dropped() {
    let snapshot = snapshot_from_metadata(&parse(NON_MEMBERS)).expect("the document is consistent");

    assert_eq!(
        member_names(&snapshot),
        ["app", "foo", "foo-bar", "foo_bar"],
        "only workspace members may appear"
    );
    assert!(
        snapshot
            .members()
            .iter()
            .all(|member| member.version().minor == 1),
        "the non-member foo 0.2.0 must never appear"
    );
}

#[test]
fn absent_default_members_report_an_unsupported_cargo() {
    let error = snapshot_from_metadata(&parse(MISSING_DEFAULTS))
        .expect_err("missing defaults must not panic or succeed");

    assert!(
        matches!(error, MetadataError::CargoUnsupportedVersion),
        "missing defaults must map to cargo.unsupported_version, got {error:?}"
    );
}

#[test]
fn a_default_that_is_not_a_member_is_rejected() {
    let error = snapshot_from_metadata(&parse(DEFAULT_NOT_MEMBER))
        .expect_err("an unknown default member must be rejected");

    assert!(
        matches!(error, MetadataError::CargoMetadataInvalid { .. }),
        "an unknown default must map to cargo.metadata_invalid, got {error:?}"
    );
}

#[test]
fn a_member_without_a_package_record_is_rejected() {
    let error = snapshot_from_metadata(&parse(MEMBER_WITHOUT_PACKAGE))
        .expect_err("a member without a package must be rejected");

    assert!(
        matches!(error, MetadataError::CargoMetadataInvalid { .. }),
        "a missing package record must map to cargo.metadata_invalid, got {error:?}"
    );
}

#[test]
fn duplicate_member_names_are_rejected() {
    let error = snapshot_from_metadata(&parse(DUPLICATE_NAME))
        .expect_err("duplicate names must be rejected");

    assert!(
        matches!(error, MetadataError::CargoMetadataInvalid { .. }),
        "duplicate names must map to cargo.metadata_invalid, got {error:?}"
    );
}

#[test]
fn an_unparsable_version_is_rejected_before_translation() {
    let error = MetadataCommand::parse(INVALID_VERSION)
        .expect_err("an unparsable version must fail deserialization");

    assert!(
        !error.to_string().is_empty(),
        "the deserialization error must describe the invalid version"
    );
}
