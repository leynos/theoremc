//! Anchor and grammar tests for workspace resolution.
//!
//! These cover the explicit-manifest anchor, a relative start directory, a
//! member directory as the start, and a decomposed Unicode member name.

use anyhow::{Context, Result, ensure};
use camino::Utf8PathBuf;
use cargo_theorem::workspace::{ManifestAnchor, PackageSpec, SelectionRequest};
use pretty_assertions::assert_eq;

use super::{root, select, specs};
use crate::workspace_fixture::{
    WorkspaceFixture, discover_from, relative_path, resolve, selected_names,
};

#[test]
fn an_explicit_member_manifest_anchors_the_default_selection() -> Result<()> {
    let fixture = WorkspaceFixture::virtual_workspace()?;
    let unrelated = WorkspaceFixture::empty()?;
    let manifest = fixture.root().join("foo_bar/Cargo.toml");

    let resolved = resolve(
        ManifestAnchor::Explicit {
            start_dir: root(&unrelated),
            manifest_path: manifest,
        },
        SelectionRequest::Default,
    )
    .map_err(|error| anyhow::anyhow!("{error}"))?;

    assert_eq!(
        selected_names(&resolved),
        ["foo_bar"],
        "unexpected selected packages"
    );
    assert_eq!(
        resolved.workspace_root(),
        fixture.root(),
        "the workspace root must come from Cargo, not from the start directory"
    );
    Ok(())
}

#[test]
fn resolution_from_inside_a_member_selects_that_member() -> Result<()> {
    let fixture = WorkspaceFixture::virtual_workspace()?;

    let resolved = discover_from(&fixture.root().join("foo_bar"))
        .map_err(|error| anyhow::anyhow!("{error}"))?;

    assert_eq!(
        selected_names(&resolved),
        ["foo_bar"],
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
fn a_name_with_a_combining_mark_round_trips_through_specs() -> Result<()> {
    let fixture = WorkspaceFixture::combining_name()?;
    let name = "cafe\u{0301}";

    let by_name = select(&fixture, SelectionRequest::Packages(specs(&[name])?))?;
    assert_eq!(
        selected_names(&by_name),
        [name],
        "unexpected selected packages"
    );

    let versioned = format!("{name}@0.1.0");
    let by_version = select(&fixture, SelectionRequest::Packages(specs(&[&versioned])?))?;
    assert_eq!(
        selected_names(&by_version),
        [name],
        "unexpected selected packages"
    );

    let id = by_name
        .selection()
        .members()
        .first()
        .context("the selection is non-empty")?
        .id()
        .as_str()
        .to_owned();
    let by_id = select(
        &fixture,
        SelectionRequest::Packages(vec![
            PackageSpec::parse(&id).context("the Cargo identifier must parse")?,
        ]),
    )?;
    assert_eq!(
        selected_names(&by_id),
        [name],
        "unexpected selected packages"
    );
    Ok(())
}

#[test]
fn a_relative_start_directory_resolves_an_explicit_manifest() -> Result<()> {
    let fixture = WorkspaceFixture::virtual_workspace()?;
    let current = std::env::current_dir().context("the test process must have a directory")?;
    let current_utf8 = Utf8PathBuf::from_path_buf(current)
        .map_err(|path| anyhow::anyhow!("the test directory is not UTF-8: {}", path.display()))?;
    let start_dir = relative_path(&current_utf8, fixture.root());
    ensure!(
        !start_dir.is_absolute(),
        "the fixture must exercise a relative start directory: {start_dir}"
    );

    let resolved = resolve(
        ManifestAnchor::Explicit {
            start_dir,
            manifest_path: Utf8PathBuf::from("foo_bar/Cargo.toml"),
        },
        SelectionRequest::Default,
    )
    .map_err(|error| anyhow::anyhow!("{error}"))?;

    assert_eq!(
        selected_names(&resolved),
        ["foo_bar"],
        "unexpected selected packages"
    );
    assert_eq!(
        resolved.workspace_root(),
        fixture.root(),
        "unexpected workspace root"
    );
    Ok(())
}
