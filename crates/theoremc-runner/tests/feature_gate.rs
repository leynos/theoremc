//! Compile contracts for the `test-support` feature gate.
//!
//! A fixture crate is built twice through Cargo: once without the feature,
//! where `test_support` must be absent, and once with it, where the same code
//! must compile. This checks the public gate rather than the manifest text.

use std::{error::Error, io::ErrorKind, process::Command};

use camino::Utf8PathBuf;
use cap_std::{ambient_authority, fs::Dir};

/// The runner crate a fixture depends on.
fn crate_dir() -> Utf8PathBuf {
    Utf8PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

/// The fixture crate's root under the target's temporary directory.
fn fixture_dir() -> Utf8PathBuf {
    Utf8PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("feature_gate_fixture")
}

/// Escape a path for a TOML basic string.
fn toml_escape(path: &str) -> String {
    path.replace('\\', "\\\\").replace('"', "\\\"")
}

/// Write the fixture manifest with or without the feature.
fn write_manifest(root: &Dir, with_feature: bool) -> std::io::Result<()> {
    let features = if with_feature {
        ", features = [\"test-support\"]"
    } else {
        ""
    };
    let manifest = format!(
        "[package]\nname = \"feature_gate_fixture\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\n[workspace]\n\n[dependencies]\ntheoremc-runner = {{ path = \"{}\", default-features = false{features} }}\n",
        toml_escape(crate_dir().as_str())
    );
    root.write("Cargo.toml", manifest)
}

/// Write the fixture source that uses the gated API.
fn write_source(root: &Dir) -> std::io::Result<()> {
    root.write(
        "src/lib.rs",
        "pub fn gated() {\n    let _runner = theoremc_runner::test_support::ScriptedCommandRunner::new();\n}\n",
    )
}

/// Remove a stale lockfile, treating absence as success.
fn remove_lock(root: &Dir) -> std::io::Result<()> {
    match root.remove_file("Cargo.lock") {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error),
    }
}

/// Check the fixture and return whether it compiled and its diagnostics.
fn check_fixture(with_feature: bool) -> Result<(bool, String), Box<dyn Error>> {
    let tmp = Dir::open_ambient_dir(env!("CARGO_TARGET_TMPDIR"), ambient_authority())?;
    tmp.create_dir_all("feature_gate_fixture/src")?;
    let root = tmp.open_dir("feature_gate_fixture")?;
    write_manifest(&root, with_feature)?;
    write_source(&root)?;
    remove_lock(&root)?;
    let output = Command::new("cargo")
        .current_dir(fixture_dir())
        .args(["check", "--quiet"])
        .output()?;
    Ok((
        output.status.success(),
        String::from_utf8_lossy(&output.stderr).into_owned(),
    ))
}

#[test]
fn the_test_support_feature_gates_the_public_api() -> Result<(), Box<dyn Error>> {
    let (disabled_ok, disabled_log) = check_fixture(false)?;
    if disabled_ok {
        return Err(
            format!("the fixture must not compile without the feature: {disabled_log}").into(),
        );
    }
    if !disabled_log.contains("test_support") {
        return Err(format!("the failure must name the gated module: {disabled_log}").into());
    }

    let (enabled_ok, enabled_log) = check_fixture(true)?;
    if !enabled_ok {
        return Err(format!("the fixture must compile with the feature: {enabled_log}").into());
    }
    Ok(())
}

#[test]
fn fixture_paths_are_escaped_for_toml() {
    assert_eq!(
        toml_escape(r"C:\Users\fixture"),
        r"C:\\Users\\fixture",
        "backslashes must be doubled in a TOML basic string"
    );
    assert_eq!(
        toml_escape("a\"b"),
        "a\\\"b",
        "quotes must be escaped in a TOML basic string"
    );
}
