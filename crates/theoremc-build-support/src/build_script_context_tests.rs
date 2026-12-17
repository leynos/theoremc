//! Context construction and lookup tests for Cargo build-script inputs.
//!
//! The reader is injected in every case, so the lookup order, short-circuiting
//! and error mapping are exercised without touching the process environment.

use std::{env, error::Error, io};

use rstest::rstest;

use super::test_support::{
    BuildScriptFixture, build_script_fixture, environment_variable, require_context_error,
    require_equal,
};
use super::{BuildScriptContext, BuildScriptError};

/// The stub reader supplies both Cargo paths, which land in the context.
#[rstest]
fn lookup_reads_both_cargo_variables_into_the_context(
    build_script_fixture: Result<BuildScriptFixture, Box<dyn Error>>,
) -> Result<(), Box<dyn Error>> {
    let fixture = build_script_fixture?;

    let context = fixture.context_from_lookup()?;

    require_equal(
        &context.manifest_dir(),
        &fixture.manifest_dir.as_path(),
        "looked-up manifest directory",
    )?;
    require_equal(
        &context.out_dir(),
        &fixture.out_dir.as_path(),
        "looked-up output directory",
    )?;
    Ok(())
}

/// The successful lookup asks for the manifest directory first, then the
/// output directory, so the two values cannot be swapped by a refactor that
/// still passes the individual value assertions.
#[rstest]
fn lookup_reads_the_manifest_before_the_output_directory(
    build_script_fixture: Result<BuildScriptFixture, Box<dyn Error>>,
) -> Result<(), Box<dyn Error>> {
    let fixture = build_script_fixture?;
    let mut asked = Vec::new();

    BuildScriptContext::from_lookup(|variable| {
        asked.push(variable);
        fixture.read_cargo_variable(variable)
    })?;

    require_equal(
        &asked,
        &vec!["CARGO_MANIFEST_DIR", "OUT_DIR"],
        "variables read by a successful lookup, in order",
    )?;
    Ok(())
}

/// A missing Cargo variable is reported with its name and cause.
#[rstest]
#[case::manifest_dir("CARGO_MANIFEST_DIR")]
#[case::output_dir("OUT_DIR")]
fn missing_cargo_environment_is_reported(
    build_script_fixture: Result<BuildScriptFixture, Box<dyn Error>>,
    #[case] missing_variable: &'static str,
) -> Result<(), Box<dyn Error>> {
    let fixture = build_script_fixture?;
    let error = require_context_error(
        BuildScriptContext::from_lookup(|variable| {
            if variable == missing_variable {
                Err(env::VarError::NotPresent)
            } else {
                fixture.read_cargo_variable(variable)
            }
        }),
        "a required Cargo variable that is absent should fail",
    )?;

    require_equal(
        environment_variable(&error, "missing Cargo variable")?,
        missing_variable,
        "missing Cargo variable identity",
    )?;
    Ok(())
}

/// A non-Unicode Cargo variable is reported with its name and cause.
#[rstest]
#[case::manifest_dir("CARGO_MANIFEST_DIR")]
#[case::output_dir("OUT_DIR")]
fn non_unicode_cargo_environment_is_reported(
    build_script_fixture: Result<BuildScriptFixture, Box<dyn Error>>,
    #[case] bad_variable: &'static str,
) -> Result<(), Box<dyn Error>> {
    let fixture = build_script_fixture?;
    let error = require_context_error(
        BuildScriptContext::from_lookup(|variable| {
            if variable == bad_variable {
                Err(env::VarError::NotUnicode("not utf-8".into()))
            } else {
                fixture.read_cargo_variable(variable)
            }
        }),
        "a non-Unicode Cargo variable should fail",
    )?;

    let BuildScriptError::Environment { variable, source } = error else {
        return Err(
            io::Error::other(format!("expected an environment error, got {error:?}")).into(),
        );
    };
    require_equal(
        &variable,
        &bad_variable,
        "non-Unicode Cargo variable identity",
    )?;
    require_equal(
        &matches!(source, env::VarError::NotUnicode(_)),
        &true,
        "non-Unicode lookup failure variant",
    )?;
    Ok(())
}

/// Records the variables the lookup closure is asked for, in order.
#[rstest]
fn lookup_stops_at_the_first_missing_variable(
    build_script_fixture: Result<BuildScriptFixture, Box<dyn Error>>,
) -> Result<(), Box<dyn Error>> {
    let fixture = build_script_fixture?;
    let mut asked = Vec::new();

    let error = require_context_error(
        BuildScriptContext::from_lookup(|variable| {
            asked.push(variable);
            if variable == "CARGO_MANIFEST_DIR" {
                Err(env::VarError::NotPresent)
            } else {
                fixture.read_cargo_variable(variable)
            }
        }),
        "an absent manifest directory should stop the lookup",
    )?;

    require_equal(
        environment_variable(&error, "short-circuited lookup")?,
        "CARGO_MANIFEST_DIR",
        "short-circuited lookup variable identity",
    )?;
    require_equal(
        &asked,
        &vec!["CARGO_MANIFEST_DIR"],
        "variables read before the first failure",
    )?;
    Ok(())
}
