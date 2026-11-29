//! Real-Cargo integration tests for workspace and package resolution.
//!
//! The tests build fixture workspaces in temporary directories and invoke the
//! real Cargo that built this test binary. They cover virtual and non-virtual
//! workspaces, explicit manifests, excluded members, ambiguous names,
//! read-only resolution, and the rustup no-download guarantee.

#[path = "common/workspace_fixture.rs"]
mod workspace_fixture;

#[path = "workspace_resolution/diagnostics.rs"]
mod diagnostics;

use anyhow::{Context, Result, ensure};
use camino::Utf8PathBuf;
use cargo_theorem::diagnostic::DiagnosticCode;
use cargo_theorem::workspace::{ManifestAnchor, PackageSpec, SelectionRequest};
use pretty_assertions::assert_eq;
use workspace_fixture::{WorkspaceFixture, discover_from, expect_failure, resolve, selected_names};

/// Parse specifications, failing the test on a grammar error.
fn specs(texts: &[&str]) -> Result<Vec<PackageSpec>> {
    texts
        .iter()
        .map(|text| PackageSpec::parse(text).map_err(|error| anyhow::anyhow!("{error}")))
        .collect()
}

/// Discover from the fixture root and select the supplied request.
fn select(
    fixture: &WorkspaceFixture,
    request: SelectionRequest,
) -> workspace_fixture::ResolveResult {
    resolve(
        ManifestAnchor::Discover {
            start_dir: fixture.root().to_path_buf(),
        },
        request,
    )
}

/// Return the fixture root as an owned path.
fn root(fixture: &WorkspaceFixture) -> Utf8PathBuf {
    fixture.root().to_path_buf()
}

#[test]
fn virtual_workspace_defaults_follow_default_members() -> Result<()> {
    let fixture = WorkspaceFixture::virtual_workspace()?;

    let resolved = discover_from(fixture.root()).map_err(|error| anyhow::anyhow!("{error}"))?;

    assert_eq!(
        selected_names(&resolved),
        ["app", "foo"],
        "unexpected selected packages"
    );
    assert_eq!(
        resolved.workspace_root(),
        fixture.root(),
        "unexpected workspace root"
    );
    Ok(())
}

#[test]
fn excluded_members_never_appear_in_a_workspace_selection() -> Result<()> {
    let fixture = WorkspaceFixture::virtual_workspace()?;
    let request = SelectionRequest::Workspace {
        exclude: specs(&["foo-bar", "app"])?,
    };

    let resolved = select(&fixture, request)?;

    assert_eq!(
        selected_names(&resolved),
        ["foo", "foo_bar"],
        "unexpected selected packages"
    );
    Ok(())
}

#[test]
fn a_member_and_a_non_member_sharing_a_name_select_the_member() -> Result<()> {
    let fixture = WorkspaceFixture::virtual_workspace()?;
    let vendor = fixture.read("vendor/foo/Cargo.toml")?;
    ensure!(
        vendor.contains("name = \"foo\"") && vendor.contains("version = \"0.2.0\""),
        "the non-member precondition must hold: {vendor}"
    );

    let resolved = select(&fixture, SelectionRequest::Packages(specs(&["foo"])?))?;

    assert_eq!(
        selected_names(&resolved),
        ["foo"],
        "unexpected selected packages"
    );
    let member = resolved
        .selection()
        .members()
        .first()
        .context("the selection is non-empty")?;
    assert_eq!(
        member.version(),
        &semver::Version::new(0, 1, 0),
        "the workspace member must win over the non-member"
    );
    Ok(())
}

#[test]
fn hyphen_and_underscore_names_are_distinct() -> Result<()> {
    let fixture = WorkspaceFixture::virtual_workspace()?;

    let underscore = select(&fixture, SelectionRequest::Packages(specs(&["foo_bar"])?))?;
    let hyphen = select(&fixture, SelectionRequest::Packages(specs(&["foo-bar"])?))?;

    assert_eq!(
        selected_names(&underscore),
        ["foo_bar"],
        "unexpected selected packages"
    );
    assert_eq!(
        selected_names(&hyphen),
        ["foo-bar"],
        "unexpected selected packages"
    );
    Ok(())
}

#[test]
fn unknown_packages_enumerate_the_valid_identifiers() -> Result<()> {
    let fixture = WorkspaceFixture::virtual_workspace()?;

    let diagnostic = expect_failure(
        select(&fixture, SelectionRequest::Packages(specs(&["fop"])?)),
        DiagnosticCode::PackageUnknown,
    )?;

    assert_eq!(
        diagnostic.valid_values,
        ["app", "foo", "foo-bar", "foo_bar"],
        "the diagnostic must enumerate every member"
    );
    assert_eq!(
        diagnostic.arguments.get("suggestions"),
        Some(&serde_json::json!(["foo"])),
        "the diagnostic must suggest the close member"
    );
    assert_eq!(
        diagnostic.arguments.get("flag"),
        Some(&serde_json::json!("package")),
        "unexpected diagnostic argument"
    );
    Ok(())
}

#[test]
fn a_single_target_command_rejects_several_default_members() -> Result<()> {
    let fixture = WorkspaceFixture::virtual_workspace()?;
    let resolved = discover_from(fixture.root()).map_err(|error| anyhow::anyhow!("{error}"))?;

    let error = resolved
        .selection()
        .require_single()
        .expect_err("two default members are ambiguous");
    let diagnostic = error.diagnostic();

    assert_eq!(
        diagnostic.code,
        DiagnosticCode::SelectionAmbiguous,
        "unexpected diagnostic code"
    );
    assert_eq!(
        diagnostic.valid_values,
        ["app", "foo"],
        "unexpected valid values"
    );
    Ok(())
}

#[test]
fn resolution_leaves_the_project_unchanged() -> Result<()> {
    let fixture = WorkspaceFixture::virtual_workspace()?;
    let before = fixture.snapshot_tree()?;

    let resolved = select(&fixture, SelectionRequest::Workspace { exclude: vec![] })?;

    let after = fixture.snapshot_tree()?;
    assert_eq!(before, after, "resolution must not change the file tree");
    ensure!(
        !fixture.exists("Cargo.lock")?,
        "resolution must not create Cargo.lock"
    );
    ensure!(
        !fixture.exists("target")?,
        "resolution must not create target/"
    );
    assert_eq!(
        selected_names(&resolved),
        ["app", "foo", "foo-bar", "foo_bar"],
        "unexpected selected packages"
    );
    Ok(())
}

#[test]
fn a_non_virtual_root_defaults_to_the_root_package() -> Result<()> {
    let fixture = WorkspaceFixture::root_package()?;

    let resolved = discover_from(fixture.root()).map_err(|error| anyhow::anyhow!("{error}"))?;

    assert_eq!(
        selected_names(&resolved),
        ["root"],
        "unexpected selected packages"
    );
    Ok(())
}

#[test]
fn a_malformed_member_manifest_is_a_project_state_failure() -> Result<()> {
    let fixture = WorkspaceFixture::malformed_member()?;

    let diagnostic = expect_failure(
        discover_from(fixture.root()),
        DiagnosticCode::WorkspaceMetadataFailed,
    )?;

    let excerpt = diagnostic
        .arguments
        .get("stderr_excerpt")
        .and_then(serde_json::Value::as_str)
        .context("the failure must carry a stderr excerpt")?;
    ensure!(!excerpt.is_empty(), "the excerpt must not be empty");
    ensure!(
        diagnostic.arguments.contains_key("cargo_exit_code"),
        "the failure must carry Cargo's exit code"
    );
    Ok(())
}

#[test]
fn a_directory_without_a_manifest_is_a_project_state_failure() -> Result<()> {
    let fixture = WorkspaceFixture::empty()?;

    let diagnostic = expect_failure(
        discover_from(fixture.root()),
        DiagnosticCode::WorkspaceMetadataFailed,
    )?;

    ensure!(
        diagnostic.to_string().contains("workspace member")
            || diagnostic.arguments.contains_key("stderr_excerpt"),
        "the failure must describe Cargo's discovery error: {diagnostic}"
    );
    Ok(())
}

#[path = "workspace_resolution/anchors.rs"]
mod anchors;

#[path = "workspace_resolution/rustup.rs"]
mod rustup;
