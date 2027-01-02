//! Preparation and failure-variant tests for Cargo build-script output.
//!
//! Every case supplies its inputs explicitly through the shared fixture, so
//! nothing here reads or mutates the process environment.

use std::{error::Error, io};

use rstest::rstest;

use super::test_support::{
    BuildScriptFixture, build_script_fixture, require_build_error, require_equal,
};
use super::{BuildScriptContext, BuildScriptError, prepare_build_script};

#[rstest]
fn preparation_generates_an_empty_suite_and_root_watch_path(
    build_script_fixture: Result<BuildScriptFixture, Box<dyn Error>>,
) -> Result<(), Box<dyn Error>> {
    let fixture = build_script_fixture?;

    let output = fixture.prepare()?;

    require_equal(
        &output.has_theorems(),
        &false,
        "empty suite theorem presence",
    )?;
    require_equal(
        &output
            .rerun_paths()
            .map(|path| path.as_str())
            .collect::<Vec<_>>(),
        &vec!["theorems"],
        "empty suite rerun paths",
    )?;
    require_equal(
        fixture.dir.read_to_string("out/theorem_suite.rs")?.as_str(),
        "\n",
        "empty suite bytes",
    )?;
    Ok(())
}

#[rstest]
fn preparation_generates_theorem_suite_and_rerun_paths(
    build_script_fixture: Result<BuildScriptFixture, Box<dyn Error>>,
) -> Result<(), Box<dyn Error>> {
    let fixture = build_script_fixture?;
    fixture.dir.create_dir_all("theorems/nested")?;
    fixture
        .dir
        .write("theorems/nested/example.theorem", "fixture")?;

    let output = fixture.prepare()?;

    require_equal(
        &output.has_theorems(),
        &true,
        "populated suite theorem presence",
    )?;
    require_equal(
        &output
            .rerun_paths()
            .map(|path| path.as_str())
            .collect::<Vec<_>>(),
        &vec![
            "theorems",
            "theorems/nested",
            "theorems/nested/example.theorem",
        ],
        "populated suite rerun paths in discovery order",
    )?;
    require_equal(
        fixture.dir.read_to_string("out/theorem_suite.rs")?.as_str(),
        "theorem_file!(\"theorems/nested/example.theorem\");\n",
        "populated suite bytes",
    )?;
    Ok(())
}

#[rstest]
fn explicit_context_selects_unrelated_directories(
    build_script_fixture: Result<BuildScriptFixture, Box<dyn Error>>,
) -> Result<(), Box<dyn Error>> {
    let fixture = build_script_fixture?;
    // Prepare the first fixture first, so its suite file exists and the final
    // assertion can show that preparing the second fixture left it alone.
    fixture.prepare()?;
    let other = BuildScriptFixture::new()?;
    other.dir.create_dir_all("theorems")?;
    other.dir.write("theorems/other.theorem", "fixture")?;

    let output = prepare_build_script(&other.context())?;

    require_equal(
        &output
            .rerun_paths()
            .map(|path| path.as_str())
            .collect::<Vec<_>>(),
        &vec!["theorems", "theorems/other.theorem"],
        "second fixture rerun paths",
    )?;
    require_equal(
        fixture.dir.read_to_string("out/theorem_suite.rs")?.as_str(),
        "\n",
        "first fixture suite must stay untouched",
    )?;
    Ok(())
}

/// Filesystem failures whose diagnostics must identify the preparation stage.
#[derive(Debug, Clone, Copy)]
enum PreparationFailure {
    /// Opening the nonexistent manifest directory must fail during discovery.
    MissingManifestDirectory,
    /// A directory at the generated suite path must prevent writing the suite.
    SuitePathIsDirectory,
}

#[rstest]
#[case::missing_manifest_directory(PreparationFailure::MissingManifestDirectory)]
#[case::suite_path_is_directory(PreparationFailure::SuitePathIsDirectory)]
fn preparation_preserves_filesystem_error_variants(
    build_script_fixture: Result<BuildScriptFixture, Box<dyn Error>>,
    #[case] failure: PreparationFailure,
) -> Result<(), Box<dyn Error>> {
    let fixture = build_script_fixture?;
    let (context, detail) = match failure {
        PreparationFailure::MissingManifestDirectory => (
            BuildScriptContext::new(
                fixture.manifest_dir.join("missing"),
                fixture.out_dir.clone(),
            ),
            "discovery",
        ),
        PreparationFailure::SuitePathIsDirectory => {
            fixture.dir.create_dir_all("out/theorem_suite.rs")?;
            (fixture.context(), "suite")
        }
    };
    let error = require_build_error(
        prepare_build_script(&context),
        "preparation should preserve the filesystem failure",
    )?;

    match (failure, error) {
        (PreparationFailure::MissingManifestDirectory, BuildScriptError::Discovery(_))
        | (PreparationFailure::SuitePathIsDirectory, BuildScriptError::Suite(_)) => Ok(()),
        (_, unexpected) => Err(io::Error::other(format!(
            "expected a {detail} error for {failure:?}, got {unexpected:?}"
        ))
        .into()),
    }
}

#[rstest]
fn missing_output_directory_is_reported_with_its_path(
    build_script_fixture: Result<BuildScriptFixture, Box<dyn Error>>,
) -> Result<(), Box<dyn Error>> {
    let fixture = build_script_fixture?;
    let missing_out_dir = fixture.manifest_dir.join("missing-out");
    let context = BuildScriptContext::new(fixture.manifest_dir.clone(), missing_out_dir.clone());

    let error = require_build_error(
        prepare_build_script(&context),
        "a missing output directory should fail to open",
    )?;

    let BuildScriptError::OpenOutputDirectory { path, .. } = error else {
        return Err(
            io::Error::other(format!("expected an output-directory error, got {error:?}")).into(),
        );
    };
    require_equal(&path, &missing_out_dir, "missing output directory path")?;
    Ok(())
}
