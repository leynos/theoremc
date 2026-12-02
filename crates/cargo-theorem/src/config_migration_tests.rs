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
use proptest::prelude::*;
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

/// Write a chain of `files` files whose last file sets a valid setting.
fn write_chain(directory: &tempfile::TempDir, files: usize) -> Result<()> {
    for index in 0..files {
        let contents = if index + 1 == files {
            String::from("color = \"always\"\n")
        } else {
            format!("extends = \"{}.toml\"\n", index + 1)
        };
        write_file(directory, &format!("{index}.toml"), &contents)?;
    }
    Ok(())
}

/// Load a generated `extends` chain and return the loader's outcome.
fn load_chain(files: usize) -> Result<OrthoResult<ProfileLoadOutcome<GlobalOptions>>> {
    let directory = tempfile::tempdir()?;
    write_chain(&directory, files)?;
    let path = directory.path().join("0.toml");
    let environment = MapEnv::new().with_var("THEOREMC_CONFIG_PATH", path.as_path());
    Ok(load(&["cargo-theorem"], environment))
}

/// Assert that a chain of `files` files loads.
fn assert_chain_loads(files: usize) -> Result<()> {
    match load_chain(files)? {
        Ok(_) => Ok(()),
        Err(error) => anyhow::bail!("a chain of {files} files must load: {error}"),
    }
}

/// Assert that a chain of `files` files fails with the depth diagnostic.
fn assert_chain_fails(files: usize) -> Result<()> {
    match load_chain(files)? {
        Err(error) => ensure!(
            error.to_string().contains("maximum depth of 64 files"),
            "unexpected diagnostic for {files} files: {error}"
        ),
        Ok(_) => anyhow::bail!("a chain of {files} files must fail"),
    }
    Ok(())
}

/// Assert that every generated sibling key survives the environment merge.
fn assert_siblings_merge(values: &BTreeMap<String, u64>) -> Result<()> {
    let directory = tempfile::tempdir()?;
    let mut environment = MapEnv::new().with_current_dir(directory.path());
    for (key, value) in values {
        environment = environment.with_var(
            format!("THEOREMC_CMDS__{}__LEVEL", key.to_uppercase()),
            value.to_string(),
        );
    }
    let loaded = load(&["cargo-theorem"], environment)?;
    let namespaces = &loaded.config().cmds;
    for (key, value) in values {
        let merged = namespaces
            .get(key)
            .and_then(|entry| entry.get("level"))
            .and_then(Value::as_u64);
        ensure!(
            merged == Some(*value),
            "sibling {key} must keep {value}: {namespaces:?}"
        );
    }
    Ok(())
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(16))]

    /// Any `extends` chain within the documented limit loads.
    #[test]
    fn generated_chains_within_the_limit_load(files in 1usize..=64) {
        if let Err(error) = assert_chain_loads(files) {
            prop_assert!(false, "chain property failed: {error}");
        }
    }

    /// Any `extends` chain above the limit fails with the depth diagnostic.
    #[test]
    fn generated_chains_beyond_the_limit_fail(files in 65usize..=80) {
        if let Err(error) = assert_chain_fails(files) {
            prop_assert!(false, "chain property failed: {error}");
        }
    }

    /// Distinct sibling keys under one parent all survive the merge.
    #[test]
    fn generated_sibling_keys_merge_under_one_parent(
        values in proptest::collection::btree_map("[a-z]{1,6}", 0u64..1_000, 1..6)
    ) {
        if let Err(error) = assert_siblings_merge(&values) {
            prop_assert!(false, "sibling property failed: {error}");
        }
    }

    /// Any object child conflicts with a scalar parent.
    #[test]
    fn generated_scalar_parents_conflict_with_object_children(key in "[a-z]{1,8}") {
        let directory = match tempfile::tempdir() {
            Ok(directory) => directory,
            Err(error) => return Err(TestCaseError::fail(format!("temp dir: {error}"))),
        };
        let environment = MapEnv::new()
            .with_current_dir(directory.path())
            .with_var("THEOREMC_CMDS", "scalar")
            .with_var(format!("THEOREMC_CMDS__{}__LEVEL", key.to_uppercase()), "6");
        match load(&["cargo-theorem"], environment) {
            Err(error) => prop_assert!(
                error.to_string().contains("conflicts"),
                "the diagnostic must name the conflict for {key}: {error}"
            ),
            Ok(_) => {
                return Err(TestCaseError::fail(format!(
                    "a scalar parent with child {key} must fail"
                )));
            }
        }
    }

    /// Any non-empty missing selector fails without falling back.
    #[test]
    fn generated_missing_selectors_never_fall_back(name in "[a-z0-9]{1,12}") {
        let directory = match tempfile::tempdir() {
            Ok(directory) => directory,
            Err(error) => return Err(TestCaseError::fail(format!("temp dir: {error}"))),
        };
        if let Err(error) = write_file(&directory, "theoremc.toml", "color = \"never\"\n") {
            return Err(TestCaseError::fail(format!("fixture: {error}")));
        }
        let automatic = match load(
            &["cargo-theorem"],
            MapEnv::new().with_current_dir(directory.path()),
        ) {
            Ok(loaded) => loaded,
            Err(error) => {
                return Err(TestCaseError::fail(format!("automatic load: {error}")));
            }
        };
        match automatic.config().resolve() {
            Ok(settings) => prop_assert_eq!(
                settings.color.as_str(),
                "never",
                "the automatic project file must load in this fixture"
            ),
            Err(error) => {
                return Err(TestCaseError::fail(format!("automatic resolve: {error}")));
            }
        }
        let selector = format!("missing-{name}.toml");
        let environment = MapEnv::new()
            .with_current_dir(directory.path())
            .with_var("THEOREMC_CONFIG_PATH", selector.as_str());
        if load(&["cargo-theorem"], environment).is_ok() {
            prop_assert!(false, "missing selector {selector} must not fall back");
        }
    }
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
    let context = namespaces
        .get("context")
        .and_then(|value| value.get("level"))
        .and_then(Value::as_u64);
    ensure!(
        context == Some(6),
        "context sibling must keep its environment value: {namespaces:?}"
    );
    let run = namespaces
        .get("run")
        .and_then(|value| value.get("level"))
        .and_then(Value::as_u64);
    ensure!(
        run == Some(9),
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

/// A chain of exactly 64 files is within the limit and must load.
#[test]
fn extends_chain_of_exactly_sixty_four_files_loads() -> Result<()> {
    assert_chain_loads(64)
}

/// The depth check must reject the chain before reading the last file.
#[test]
fn extends_chain_does_not_read_the_file_beyond_the_limit() -> Result<()> {
    let directory = tempfile::tempdir()?;
    for index in 0..64 {
        let next = index + 1;
        write_file(
            &directory,
            &format!("{index}.toml"),
            &format!("extends = \"{next}.toml\"\n"),
        )?;
    }
    // The 65th file is deliberately malformed, so a loader that parsed it
    // before applying the depth check would report a parse error instead.
    write_file(&directory, "64.toml", "color = [\n")?;
    let path = directory.path().join("0.toml");
    let environment = MapEnv::new().with_var("THEOREMC_CONFIG_PATH", path.as_path());
    let Err(error) = load(&["cargo-theorem"], environment) else {
        anyhow::bail!("a 65-file chain must fail");
    };
    ensure!(
        error.to_string().contains("maximum depth of 64 files"),
        "the depth check must win before the last file is parsed: {error}"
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
