//! Regressions for the `OrthoConfig` v0.12.0 configuration contract.
//!
//! Each case runs through the application's derived loader with injected
//! sources, so it exercises the locked release at the boundary the CLI uses.
//! The migration guide from v0.11.0 to v0.12.0 names the selector,
//! environment, and `extends` changes; the explicit-equals-default case
//! completes the precedence checks.

use std::{collections::BTreeMap, sync::Arc};

use anyhow::{Result, ensure};
use cap_std::{ambient_authority, fs::Dir};
use ortho_config::{MapEnv, OrthoResult, ProfileLoadOutcome};
use serde_json::Value;

use crate::config::GlobalOptions;

/// Write `contents` to `name` in the temporary directory.
fn write_file(directory: &tempfile::TempDir, name: &str, contents: &str) -> Result<()> {
    let capability = Dir::open_ambient_dir(directory.path(), ambient_authority())?;
    capability.write(name, contents.as_bytes())?;
    Ok(())
}

/// Load global options with one injected environment backing both layers.
fn load(arguments: &[&str], environment: MapEnv) -> OrthoResult<ProfileLoadOutcome<GlobalOptions>> {
    let source = Arc::new(environment);
    GlobalOptions::load_with_sources(arguments.to_vec(), source.clone(), source)
}

/// Return the `level` value under one command namespace.
fn level_of(namespaces: &BTreeMap<String, Value>, name: &str) -> Option<u64> {
    namespaces
        .get(name)
        .and_then(|value| value.get("level"))
        .and_then(Value::as_u64)
}

/// Sibling nested environment variables must deep-merge under one parent.
#[test]
fn nested_environment_siblings_merge_under_one_namespace() -> Result<()> {
    let directory = tempfile::tempdir()?;
    write_file(&directory, "settings.toml", "[cmds.context]\nlevel = 4\n")?;
    let path = directory.path().join("settings.toml");
    let environment = MapEnv::new()
        .with_var("THEOREMC_CONFIG_PATH", path.as_path())
        .with_var("THEOREMC_CMDS__CONTEXT__LEVEL", "6")
        .with_var("THEOREMC_CMDS__RUN__LEVEL", "9");
    let loaded = load(&["cargo-theorem"], environment)?;
    let namespaces = &loaded.config().cmds;
    ensure!(
        level_of(namespaces, "context") == Some(6),
        "context sibling must keep its environment value: {namespaces:?}"
    );
    ensure!(
        level_of(namespaces, "run") == Some(9),
        "run sibling must coexist with the context sibling: {namespaces:?}"
    );
    Ok(())
}

/// A scalar parent and an object child must be a configuration error.
#[test]
fn scalar_parent_and_object_child_conflict() -> Result<()> {
    let directory = tempfile::tempdir()?;
    let environment = MapEnv::new()
        .with_current_dir(directory.path())
        .with_var("THEOREMC_CMDS", "scalar")
        .with_var("THEOREMC_CMDS__CONTEXT__LEVEL", "6");
    let Err(error) = load(&["cargo-theorem"], environment) else {
        anyhow::bail!("a scalar parent with an object child must fail");
    };
    ensure!(
        error.to_string().contains("conflicts"),
        "the diagnostic must name the conflicting key: {error}"
    );
    Ok(())
}

/// An invalid explicit selector must fail even when a project file loads.
#[test]
fn invalid_explicit_selector_fails_despite_a_valid_project_file() -> Result<()> {
    let directory = tempfile::tempdir()?;
    write_file(&directory, "theoremc.toml", "color = \"never\"\n")?;
    let discovered = load(
        &["cargo-theorem"],
        MapEnv::new().with_current_dir(directory.path()),
    )?;
    ensure!(
        discovered.config().resolve()?.color == "never",
        "the automatic project file must be loadable in this fixture"
    );
    let selector = MapEnv::new()
        .with_current_dir(directory.path())
        .with_var("THEOREMC_CONFIG_PATH", "missing.toml");
    let Err(error) = load(&["cargo-theorem"], selector) else {
        anyhow::bail!("an unusable explicit selector must not fall back");
    };
    ensure!(
        !error.to_string().is_empty(),
        "the selector failure must carry a diagnostic"
    );
    Ok(())
}

/// An `extends` chain longer than 64 files must be rejected.
#[test]
fn extends_chain_beyond_the_limit_is_rejected() -> Result<()> {
    let directory = tempfile::tempdir()?;
    let file_count = 65;
    for index in 0..file_count {
        let contents = if index + 1 == file_count {
            String::from("color = \"always\"\n")
        } else {
            format!("extends = \"{}.toml\"\n", index + 1)
        };
        write_file(&directory, &format!("{index}.toml"), &contents)?;
    }
    let path = directory.path().join("0.toml");
    let environment = MapEnv::new().with_var("THEOREMC_CONFIG_PATH", path.as_path());
    let Err(error) = load(&["cargo-theorem"], environment) else {
        anyhow::bail!("an over-depth extends chain must fail");
    };
    ensure!(
        error.to_string().contains("maximum depth of 64 files"),
        "unexpected extends depth diagnostic: {error}"
    );
    Ok(())
}

/// An explicit CLI value equal to the built-in default must outrank a file.
#[test]
fn explicit_cli_value_equal_to_the_default_wins_over_a_file() -> Result<()> {
    let directory = tempfile::tempdir()?;
    write_file(&directory, "settings.toml", "color = \"never\"\n")?;
    let path = directory.path().join("settings.toml");
    let path_text = path
        .to_str()
        .ok_or_else(|| anyhow::anyhow!("config path is not UTF-8"))?;
    let loaded = load(
        &["cargo-theorem", "--config", path_text, "--color", "auto"],
        MapEnv::new(),
    )?;
    ensure!(
        loaded.config().resolve()?.color == "auto",
        "an explicit default value must outrank the file value"
    );
    Ok(())
}
