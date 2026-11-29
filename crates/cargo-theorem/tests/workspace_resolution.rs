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

use std::time::{Duration, Instant};

use anyhow::{Context, Result, ensure};
use camino::Utf8PathBuf;
use cargo_theorem::diagnostic::DiagnosticCode;
use cargo_theorem::workspace::{
    CargoMetadataSource, CargoProgram, ManifestAnchor, PackageSpec, ResolutionInput,
    SelectionRequest, resolve_selection,
};
use ortho_config::MapEnv;
use pretty_assertions::assert_eq;
use theoremc_runner::{CommandRunner, CommandSpec, SystemCommandRunner};
use workspace_fixture::{
    WorkspaceFixture, discover_from, expect_failure, relative_path, resolve, selected_names,
};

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

    assert_eq!(selected_names(&resolved), ["app", "foo"]);
    assert_eq!(resolved.workspace_root(), fixture.root());
    Ok(())
}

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

    assert_eq!(selected_names(&resolved), ["foo_bar"]);
    assert_eq!(
        resolved.workspace_root(),
        fixture.root(),
        "the workspace root must come from Cargo, not from the start directory"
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

    assert_eq!(selected_names(&resolved), ["foo", "foo_bar"]);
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

    assert_eq!(selected_names(&resolved), ["foo"]);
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

    assert_eq!(selected_names(&underscore), ["foo_bar"]);
    assert_eq!(selected_names(&hyphen), ["foo-bar"]);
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
        Some(&serde_json::json!("package"))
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

    assert_eq!(diagnostic.code, DiagnosticCode::SelectionAmbiguous);
    assert_eq!(diagnostic.valid_values, ["app", "foo"]);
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
        ["app", "foo", "foo-bar", "foo_bar"]
    );
    Ok(())
}

#[test]
fn a_non_virtual_root_defaults_to_the_root_package() -> Result<()> {
    let fixture = WorkspaceFixture::root_package()?;

    let resolved = discover_from(fixture.root()).map_err(|error| anyhow::anyhow!("{error}"))?;

    assert_eq!(selected_names(&resolved), ["root"]);
    Ok(())
}

#[test]
fn resolution_from_inside_a_member_selects_that_member() -> Result<()> {
    let fixture = WorkspaceFixture::virtual_workspace()?;

    let resolved = discover_from(&fixture.root().join("foo_bar"))
        .map_err(|error| anyhow::anyhow!("{error}"))?;

    assert_eq!(selected_names(&resolved), ["foo_bar"]);
    assert_eq!(resolved.workspace_root(), fixture.root());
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

#[test]
fn an_uninstalled_pinned_toolchain_fails_fast() -> Result<()> {
    let rustup =
        CommandSpec::new("rustup", ["--version"], ".").with_deadline(Duration::from_secs(10));
    let Ok(output) = SystemCommandRunner.run(&rustup) else {
        tracing::warn!("skipping the rustup proxy test: rustup is unavailable");
        return Ok(());
    };
    let text = String::from_utf8_lossy(&output.stdout.bytes).into_owned();
    let Some(version) = text
        .split(|character: char| character.is_whitespace() || character == '(')
        .find_map(|token| semver::Version::parse(token).ok())
    else {
        tracing::warn!("skipping the rustup proxy test: the rustup version is unreadable");
        return Ok(());
    };
    if version < semver::Version::new(1, 28, 1) {
        tracing::warn!(
            version = %version,
            "skipping the rustup proxy test: rustup 1.28.1 or later is required"
        );
        return Ok(());
    }

    let Some(proxy) = rustup_proxy() else {
        tracing::warn!("skipping the rustup proxy test: the proxy is not in the standard location");
        return Ok(());
    };
    let fixture = WorkspaceFixture::uninstalled_toolchain()?;
    let env = MapEnv::new().with_var("CARGO", proxy.as_os_str());
    let source = CargoMetadataSource::new(PinnedToolchainRunner, CargoProgram::from_env(&env));
    let input = ResolutionInput::new(
        ManifestAnchor::Discover {
            start_dir: root(&fixture),
        },
        SelectionRequest::Default,
    );

    let started = Instant::now();
    let result = resolve_selection(&source, &input);
    let elapsed = started.elapsed();

    let error = result
        .err()
        .context("the pinned toolchain must not resolve")?;
    ensure!(
        error.diagnostic().code == DiagnosticCode::WorkspaceMetadataFailed,
        "unexpected diagnostic: {}",
        error.diagnostic().code.as_str()
    );
    ensure!(
        elapsed < Duration::from_secs(30),
        "the failure must classify quickly, took {elapsed:?}"
    );
    Ok(())
}

/// A runner that forces rustup to resolve a toolchain that cannot be installed.
///
/// `cargo nextest` exports `RUSTUP_TOOLCHAIN`, which otherwise takes precedence
/// over the fixture's `rust-toolchain.toml`. Setting it explicitly keeps the
/// no-download check deterministic under every test runner.
struct PinnedToolchainRunner;

impl CommandRunner for PinnedToolchainRunner {
    fn run(
        &self,
        spec: &CommandSpec,
    ) -> std::result::Result<theoremc_runner::CommandOutput, theoremc_runner::CommandError> {
        let mut augmented = spec.clone();
        augmented.env.push((
            std::ffi::OsString::from("RUSTUP_TOOLCHAIN"),
            std::ffi::OsString::from("theoremc-test-nonexistent-toolchain"),
        ));
        SystemCommandRunner.run(&augmented)
    }
}

/// Locate the rustup `cargo` proxy in the user's Cargo home.
///
/// The test binary's own `CARGO` is the real toolchain Cargo, which ignores a
/// `rust-toolchain.toml` override. Only the proxy consults it.
#[expect(
    clippy::disallowed_methods,
    reason = "the test must locate the ambient rustup proxy before spawning it; the value is copied into the child, which is the sanctioned subprocess boundary"
)]
fn rustup_proxy() -> Option<std::path::PathBuf> {
    let cargo_home = std::env::var_os("CARGO_HOME")
        .map(std::path::PathBuf::from)
        .or_else(|| {
            std::env::var_os("HOME").map(|home| std::path::PathBuf::from(home).join(".cargo"))
        })?;
    let candidate = cargo_home.join("bin").join("cargo");
    candidate.is_file().then_some(candidate)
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

    assert_eq!(selected_names(&resolved), ["foo_bar"]);
    assert_eq!(resolved.workspace_root(), fixture.root());
    Ok(())
}

#[test]
fn a_name_with_a_combining_mark_round_trips_through_specs() -> Result<()> {
    let fixture = WorkspaceFixture::combining_name()?;
    let name = "cafe\u{0301}";

    let by_name = select(&fixture, SelectionRequest::Packages(specs(&[name])?))?;
    assert_eq!(selected_names(&by_name), [name]);

    let versioned = format!("{name}@0.1.0");
    let by_version = select(&fixture, SelectionRequest::Packages(specs(&[&versioned])?))?;
    assert_eq!(selected_names(&by_version), [name]);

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
    assert_eq!(selected_names(&by_id), [name]);
    Ok(())
}
