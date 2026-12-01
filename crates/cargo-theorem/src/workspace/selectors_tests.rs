//! Parsing tests for the project-command selector arguments.
//!
//! The first test proves that an `OrthoConfig`-derived command can flatten the
//! selectors with `#[serde(skip)]`. The remaining tables cover the accepted
//! combinations, the Clap-level rejections, and the grammar check that runs
//! before Cargo is invoked.

use anyhow::{Result, ensure};
use camino::Utf8PathBuf;
use clap::{Args, Parser};
use ortho_config::OrthoConfig;
use pretty_assertions::assert_eq;
use rstest::rstest;
use serde::{Deserialize, Serialize};

use super::{SinglePackageArgs, WorkspaceSelectorArgs};
use crate::workspace::error::{SelectionError, SpecFlag};
use crate::workspace::model::ManifestAnchor;
use crate::workspace::{PackageSpec, SelectionRequest};

/// A test-only command that derives `OrthoConfig`.
///
/// `ortho_config` 0.10.0 refuses a `#[command(flatten)]` field whose type is a
/// non-`OrthoConfig` `clap::Args` struct, even with `#[serde(skip)]` and
/// `#[ortho_config(skip_cli)]`: the derive still requires `Serialize` for the
/// field. Later commands therefore merge the selectors through
/// `Args::augment_args`, which this module demonstrates.
#[derive(Debug, Args, Deserialize, Serialize, OrthoConfig)]
#[ortho_config(prefix = "THEOREMC_SELECTOR_TEST_")]
struct TestCommand {
    /// An ordinary command flag, so the command is not selector-only.
    #[arg(long, action = clap::ArgAction::SetTrue)]
    #[ortho_config(cli_default_as_absent)]
    verbose: Option<bool>,
}

/// A parser for the workspace-capable selectors.
#[derive(Debug, Parser)]
struct TestCli {
    /// The selectors under test.
    #[command(flatten)]
    selectors: WorkspaceSelectorArgs,
}

/// A parser for the single-package selectors.
#[derive(Debug, Parser)]
struct SingleCli {
    /// The selectors under test.
    #[command(flatten)]
    selectors: SinglePackageArgs,
}

#[test]
fn selectors_merge_through_augment_args_beside_an_ortho_config_command() -> Result<()> {
    use clap::FromArgMatches;

    let command =
        WorkspaceSelectorArgs::augment_args(TestCommand::augment_args(clap::Command::new("test")));
    let matches = command.try_get_matches_from(["test", "--package", "app", "--verbose"])?;
    let selectors = WorkspaceSelectorArgs::from_arg_matches(&matches)?;
    let parsed_command = TestCommand::from_arg_matches(&matches)?;

    ensure!(
        selectors.packages == ["app"],
        "the augmented parser must receive the selector values"
    );
    ensure!(
        parsed_command.verbose == Some(true),
        "the command's own flags must still parse"
    );
    Ok(())
}

#[rstest]
#[case::no_flags(&[], "default", false)]
#[case::repeated_packages(&["--package", "a", "--package", "b"], "packages", false)]
#[case::workspace_with_exclude(&["--workspace", "--exclude", "a"], "workspace", false)]
#[case::manifest_only(&["--manifest-path", "x/Cargo.toml"], "default", true)]
fn workspace_selectors_produce_the_expected_input(
    #[case] arguments: &[&str],
    #[case] expected: &str,
    #[case] explicit_manifest: bool,
) -> Result<()> {
    let mut argv = vec!["test"];
    argv.extend_from_slice(arguments);
    let cli = TestCli::try_parse_from(argv)?;

    let input = cli.selectors.into_input(Utf8PathBuf::from("."))?;

    match (expected, &input.request) {
        ("default", SelectionRequest::Default) => {}
        ("packages", SelectionRequest::Packages(specs)) => {
            ensure!(
                specs == &[PackageSpec::parse("a")?, PackageSpec::parse("b")?],
                "unexpected package specifications: {specs:?}"
            );
        }
        ("workspace", SelectionRequest::Workspace { exclude }) => {
            ensure!(
                exclude == &[PackageSpec::parse("a")?],
                "unexpected exclusions: {exclude:?}"
            );
        }
        (want, actual) => anyhow::bail!("expected {want}, got {actual:?}"),
    }
    if explicit_manifest {
        ensure!(
            matches!(input.anchor, ManifestAnchor::Explicit { .. }),
            "an explicit manifest must anchor resolution: {:?}",
            input.anchor
        );
    } else {
        ensure!(
            input.anchor
                == ManifestAnchor::Discover {
                    start_dir: Utf8PathBuf::from(".")
                },
            "without --manifest-path the anchor must discover"
        );
    }
    Ok(())
}

#[rstest]
#[case::exclude_requires_workspace(&["--exclude", "a"])]
#[case::package_conflicts_with_workspace(&["--package", "a", "--workspace"])]
fn invalid_workspace_combinations_are_usage_errors(#[case] arguments: &[&str]) {
    let mut argv = vec!["test"];
    argv.extend_from_slice(arguments);

    let error = TestCli::try_parse_from(argv).expect_err("the combination must be rejected");

    assert_eq!(
        error.exit_code(),
        2,
        "Clap usage errors must keep exit class 2"
    );
}

#[test]
fn an_explicit_manifest_anchors_resolution() -> Result<()> {
    let cli = TestCli::try_parse_from(["test", "--manifest-path", "x/Cargo.toml"])?;

    let input = cli.selectors.into_input(Utf8PathBuf::from("/start"))?;

    ensure!(
        input.anchor
            == ManifestAnchor::Explicit {
                start_dir: Utf8PathBuf::from("/start"),
                manifest_path: Utf8PathBuf::from("x/Cargo.toml"),
            },
        "the explicit manifest must be preserved: {:?}",
        input.anchor
    );
    Ok(())
}

#[test]
fn a_glob_package_is_rejected_before_cargo_runs() -> Result<()> {
    let cli = TestCli::try_parse_from(["test", "--package", "f*"])?;

    let error = cli
        .selectors
        .into_input(Utf8PathBuf::from("."))
        .expect_err("globs must be rejected");

    ensure!(
        matches!(error, SelectionError::Spec(_)),
        "unexpected error: {error:?}"
    );
    let diagnostic = error.diagnostic();
    ensure!(
        diagnostic.code == crate::diagnostic::DiagnosticCode::PackageGlobUnsupported,
        "unexpected diagnostic code: {}",
        diagnostic.code.as_str()
    );
    Ok(())
}

#[test]
fn single_package_selectors_accept_one_package() -> Result<()> {
    let cli = SingleCli::try_parse_from(["test", "--package", "app"])?;

    let input = cli.selectors.into_input(Utf8PathBuf::from("."))?;

    ensure!(
        matches!(&input.request, SelectionRequest::Packages(specs) if specs.len() == 1),
        "unexpected request: {:?}",
        input.request
    );
    Ok(())
}

#[test]
fn single_package_selectors_reject_two_packages() {
    let error = SingleCli::try_parse_from(["test", "--package", "a", "--package", "b"])
        .expect_err("a single-target command accepts one package");

    assert_eq!(error.exit_code(), 2, "the misuse must be a usage error");
}

#[test]
fn exclude_flag_metadata_names_the_expected_options() -> Result<()> {
    let error = TestCli::try_parse_from(["test", "--exclude", "a"])
        .expect_err("--exclude requires --workspace");

    let rendered = error.to_string();
    ensure!(
        rendered.contains("--workspace"),
        "the diagnostic must name --workspace: {rendered}"
    );
    ensure!(
        !rendered.contains("--package"),
        "the diagnostic must not invent unrelated options: {rendered}"
    );
    let unknown = SpecFlag::Package;
    ensure!(
        unknown.as_str() == "package",
        "the flag text must be stable"
    );
    Ok(())
}
