//! Snapshot tests for workspace-selection diagnostics.
//!
//! The JSON form is the envelope's `error` object, so these snapshots pin the
//! field names, the bounded enumerations, and the pinned argument keys that
//! the JSON renderer will adopt unchanged.

use anyhow::{Context, Result};
use cargo_theorem::diagnostic::Diagnostic;
use cargo_theorem::workspace::{
    PackageId, PackageName, PackageSpec, SelectionRequest, WorkspaceMember, WorkspaceSnapshot,
    select,
};
use insta::{assert_json_snapshot, assert_snapshot};
use pretty_assertions::assert_eq;

/// Build a member with a deterministic identifier.
fn member(name: &str) -> WorkspaceMember {
    WorkspaceMember::new(
        PackageName::new(name),
        semver::Version::new(0, 1, 0),
        PackageId::new(name),
        camino::Utf8PathBuf::from(format!("{name}/Cargo.toml")),
    )
}

/// Build the virtual workspace snapshot from the `ExecPlan`.
fn virtual_snapshot() -> Result<WorkspaceSnapshot> {
    WorkspaceSnapshot::new(
        camino::Utf8PathBuf::from("/fixture"),
        vec![
            member("app"),
            member("foo"),
            member("foo-bar"),
            member("foo_bar"),
        ],
        &[PackageId::new("app"), PackageId::new("foo")],
    )
    .context("the fixture snapshot must be consistent")
}

/// Parse one specification.
fn spec(text: &str) -> Result<PackageSpec> {
    PackageSpec::parse(text).context("the fixture specification must parse")
}

/// Build the unknown-package diagnostic.
fn unknown_diagnostic() -> Result<Diagnostic> {
    let error = select(
        &virtual_snapshot()?,
        &SelectionRequest::Packages(vec![spec("fop")?]),
    )
    .err()
    .context("fop is unknown")?;
    Ok(error.diagnostic())
}

/// Build the ambiguous-selection diagnostic.
fn ambiguous_diagnostic() -> Result<Diagnostic> {
    let selection = select(&virtual_snapshot()?, &SelectionRequest::Default)
        .context("the default members exist")?;
    let error = selection
        .require_single()
        .err()
        .context("two default members are ambiguous")?;
    Ok(error.diagnostic())
}

/// Build the empty-selection diagnostic.
fn empty_diagnostic() -> Result<Diagnostic> {
    let exclude = ["app", "foo", "foo-bar", "foo_bar"]
        .into_iter()
        .map(spec)
        .collect::<Result<Vec<_>>>()?;
    let error = select(
        &virtual_snapshot()?,
        &SelectionRequest::Workspace { exclude },
    )
    .err()
    .context("nothing remains")?;
    Ok(error.diagnostic())
}

/// Build a truncated diagnostic over 120 members.
fn truncated_diagnostic() -> Result<Diagnostic> {
    let members = (0..120)
        .map(|index| member(&format!("pkg{index:03}")))
        .collect::<Vec<_>>();
    let defaults = members
        .iter()
        .map(|member| member.id().clone())
        .collect::<Vec<_>>();
    let snapshot =
        WorkspaceSnapshot::new(camino::Utf8PathBuf::from("/fixture"), members, &defaults)
            .context("the numbered snapshot must be consistent")?;
    let error = select(&snapshot, &SelectionRequest::Packages(vec![spec("nope")?]))
        .err()
        .context("nope is unknown")?;
    Ok(error.diagnostic())
}

#[test]
fn unknown_package_json_is_stable() -> Result<()> {
    let diagnostic = unknown_diagnostic()?;
    assert_json_snapshot!(diagnostic);
    Ok(())
}

#[test]
fn unknown_package_display_is_stable() -> Result<()> {
    let rendered = unknown_diagnostic()?.to_string();
    assert_snapshot!(rendered);
    Ok(())
}

#[test]
fn ambiguous_selection_json_is_stable() -> Result<()> {
    let diagnostic = ambiguous_diagnostic()?;
    assert_json_snapshot!(diagnostic);
    Ok(())
}

#[test]
fn ambiguous_selection_display_is_stable() -> Result<()> {
    let rendered = ambiguous_diagnostic()?.to_string();
    assert_snapshot!(rendered);
    Ok(())
}

#[test]
fn empty_selection_json_is_stable() -> Result<()> {
    let diagnostic = empty_diagnostic()?;
    assert_json_snapshot!(diagnostic);
    Ok(())
}

#[test]
fn empty_selection_display_is_stable() -> Result<()> {
    let rendered = empty_diagnostic()?.to_string();
    assert_snapshot!(rendered);
    Ok(())
}

#[test]
fn truncated_diagnostic_json_is_stable() -> Result<()> {
    let diagnostic = truncated_diagnostic()?;
    assert_json_snapshot!(diagnostic);
    Ok(())
}

#[test]
fn truncated_diagnostic_keeps_the_documented_bounds() -> Result<()> {
    let diagnostic = truncated_diagnostic()?;

    assert_eq!(
        diagnostic.valid_values.len(),
        50,
        "the enumerated values must be bounded"
    );
    assert_eq!(
        diagnostic.arguments.get("valid_values_total"),
        Some(&serde_json::json!(120)),
        "unexpected valid values"
    );
    assert_eq!(
        diagnostic.arguments.get("valid_values_truncated"),
        Some(&serde_json::json!(true)),
        "unexpected valid values"
    );
    Ok(())
}
