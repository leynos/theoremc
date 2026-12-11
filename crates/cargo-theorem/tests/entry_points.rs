//! End-to-end checks for the Cargo and direct executable contracts.

use std::ffi::{OsStr, OsString};

use anyhow::{Result, ensure};
use cap_std::{ambient_authority, fs::Dir};
use rstest::rstest;
use serde_json::Value;

const BINARY: &str = env!("CARGO_BIN_EXE_cargo-theorem");

#[path = "entry_points/agent_context.rs"]
mod agent_context;
#[path = "entry_points/process.rs"]
mod process;
#[path = "entry_points/support.rs"]
mod support;
use agent_context::assert_success_json;
use process::{HostEnv, cargo_binary, isolated_command, isolated_path};
use support::{CargoSubcommandEnvironment, cargo_subcommand_environment};

#[rstest]
fn cargo_and_direct_invocations_emit_the_same_json_document(
    cargo_subcommand_environment: Result<CargoSubcommandEnvironment>,
) -> Result<()> {
    let environment = cargo_subcommand_environment?;
    let direct = isolated_command(
        &environment.host,
        OsStr::new(BINARY),
        environment.directory.path(),
        &environment.path,
    )
    .args(["theorem", "context", "--json"])
    .output()?;
    let cargo = cargo_binary(&environment.host)?;
    let via_cargo = isolated_command(
        &environment.host,
        cargo.as_os_str(),
        environment.directory.path(),
        &environment.path,
    )
    .args(["theorem", "context", "--json"])
    .output()?;

    assert_success_json(&direct)?;
    assert_success_json(&via_cargo)?;
    ensure!(direct.stdout == via_cargo.stdout, "invocation forms differ");
    ensure!(
        direct.stderr.is_empty(),
        "direct invocation wrote to stderr"
    );
    ensure!(
        via_cargo.stderr.is_empty(),
        "Cargo invocation wrote to stderr"
    );
    Ok(())
}

#[test]
fn context_ignores_malformed_automatic_project_configuration() -> Result<()> {
    let directory = tempfile::tempdir()?;
    let host = HostEnv::capture();
    let capability = Dir::open_ambient_dir(directory.path(), ambient_authority())?;
    capability.write("theoremc.toml", b"color = [\n")?;
    let path = isolated_path(&host, directory.path())?;
    let output = isolated_command(&host, OsStr::new(BINARY), directory.path(), &path)
        .args(["theorem", "context", "--json"])
        .output()?;

    ensure!(
        output.status.success(),
        "context must skip malformed automatic project configuration"
    );
    assert_success_json(&output)?;
    Ok(())
}

/// Assert that an unusable explicit selector fails despite a valid project file.
fn assert_explicit_selector_fails(
    host: &HostEnv,
    directory: &tempfile::TempDir,
    configure: impl FnOnce(&mut std::process::Command),
) -> Result<()> {
    let capability = Dir::open_ambient_dir(directory.path(), ambient_authority())?;
    capability.write("theoremc.toml", b"color = \"never\"\n")?;
    let path = isolated_path(host, directory.path())?;
    let mut command = isolated_command(host, OsStr::new(BINARY), directory.path(), &path);
    command.arg("theorem");
    configure(&mut command);
    command.args(["context", "--json"]);
    let output = command.output()?;

    ensure!(
        output.status.code() == Some(3),
        "an unusable explicit selector must exit 3 even when the project file loads"
    );
    ensure!(
        output.stdout.is_empty(),
        "configuration failures must not write stdout"
    );
    let diagnostic: Value = serde_json::from_slice(&output.stderr)?;
    ensure!(
        diagnostic.pointer("/error/class").and_then(Value::as_str) == Some("configuration"),
        "the failure must keep the configuration class"
    );
    Ok(())
}

#[test]
fn unusable_explicit_selectors_fail_despite_a_valid_project_file() -> Result<()> {
    let host = HostEnv::capture();
    let environment_directory = tempfile::tempdir()?;
    assert_explicit_selector_fails(&host, &environment_directory, |command| {
        command.env("THEOREMC_CONFIG_PATH", "missing.toml");
    })?;
    let option_directory = tempfile::tempdir()?;
    assert_explicit_selector_fails(&host, &option_directory, |command| {
        command.args(["--config", "missing.toml"]);
    })
}

#[rstest]
fn cargo_and_direct_help_expose_the_same_command_tree(
    cargo_subcommand_environment: Result<CargoSubcommandEnvironment>,
) -> Result<()> {
    let environment = cargo_subcommand_environment?;
    let help = isolated_command(
        &environment.host,
        OsStr::new(BINARY),
        environment.directory.path(),
        &environment.path,
    )
    .args(["theorem", "--help"])
    .output()?;
    ensure!(help.status.success(), "help must exit successfully");
    let help_stdout = String::from_utf8_lossy(&help.stdout);
    ensure!(
        help_stdout.contains("Usage: cargo theorem"),
        "help must use stdout"
    );
    ensure!(help.stderr.is_empty(), "help must not use stderr");
    let cargo_executable = cargo_binary(&environment.host)?;
    let cargo_help = isolated_command(
        &environment.host,
        cargo_executable.as_os_str(),
        environment.directory.path(),
        &environment.path,
    )
    .args(["theorem", "--help"])
    .output()?;
    ensure!(
        cargo_help.status.success(),
        "Cargo help must exit successfully"
    );
    ensure!(
        cargo_help.stdout == help.stdout,
        "Cargo and direct help must expose the same command tree"
    );
    ensure!(
        cargo_help.stderr.is_empty(),
        "Cargo help must not use stderr"
    );
    Ok(())
}

#[test]
fn help_and_json_configuration_failures_use_the_documented_streams() -> Result<()> {
    let directory = tempfile::tempdir()?;
    let host = HostEnv::capture();
    let path = isolated_path(&host, directory.path())?;
    let json_help = isolated_command(&host, OsStr::new(BINARY), directory.path(), &path)
        .args(["theorem", "context", "--json", "--help"])
        .output()?;
    ensure!(
        json_help.status.success(),
        "JSON-mode help must remain a successful display request"
    );
    ensure!(
        String::from_utf8_lossy(&json_help.stdout).contains("Usage: cargo theorem context"),
        "JSON-mode help must retain Clap's human-readable output"
    );
    ensure!(
        json_help.stderr.is_empty(),
        "JSON-mode help must use stdout"
    );
    let version = isolated_command(&host, OsStr::new(BINARY), directory.path(), &path)
        .args(["theorem", "--version"])
        .output()?;
    ensure!(version.status.success(), "version must exit successfully");
    ensure!(
        version.stdout.starts_with(b"cargo-theorem "),
        "version must use the executable name"
    );
    ensure!(version.stderr.is_empty(), "version must not use stderr");

    let missing = directory.path().join("missing.toml");
    let invalid = isolated_command(&host, OsStr::new(BINARY), directory.path(), &path)
        .args([
            OsString::from("theorem"),
            OsString::from("--config"),
            missing.as_os_str().to_os_string(),
            OsString::from("context"),
            OsString::from("--json"),
        ])
        .output()?;
    ensure!(
        invalid.status.code() == Some(3),
        "config failure must use exit 3"
    );
    ensure!(
        invalid.stdout.is_empty(),
        "JSON failure must not use stdout"
    );
    let diagnostic: Value = serde_json::from_slice(&invalid.stderr)?;
    ensure!(
        diagnostic.get("status").and_then(Value::as_str) == Some("error"),
        "JSON failure must be marked as an error"
    );
    ensure!(
        diagnostic
            .get("error")
            .and_then(|error| error.get("class"))
            .and_then(Value::as_str)
            == Some("configuration"),
        "JSON failure must identify the configuration error class"
    );
    Ok(())
}

#[test]
fn command_parse_failure_keeps_usage_status_and_stderr() -> Result<()> {
    let directory = tempfile::tempdir()?;
    let host = HostEnv::capture();
    let path = isolated_path(&host, directory.path())?;
    let output = isolated_command(&host, OsStr::new(BINARY), directory.path(), &path)
        .args(["theorem", "unknown"])
        .output()?;
    ensure!(
        output.status.code() == Some(2),
        "parse failure must use exit 2"
    );
    ensure!(
        output.stdout.is_empty(),
        "parse failure must not use stdout"
    );
    ensure!(
        output.stderr.starts_with(b"error:"),
        "parse failure must use stderr"
    );

    let json = isolated_command(&host, OsStr::new(BINARY), directory.path(), &path)
        .args(["theorem", "context", "--json", "--unknown"])
        .output()?;
    ensure!(
        json.status.code() == Some(2),
        "JSON parse failure must keep exit 2"
    );
    ensure!(
        json.stdout.is_empty(),
        "JSON parse failure must not use stdout"
    );
    let diagnostic: Value = serde_json::from_slice(&json.stderr)?;
    ensure!(
        diagnostic.get("command") == Some(&serde_json::json!(["context"])),
        "JSON parse failure must identify the context command"
    );
    ensure!(
        diagnostic
            .get("error")
            .and_then(|error| error.get("code"))
            .and_then(Value::as_str)
            == Some("cli.usage"),
        "JSON parse failure must use the stable usage code"
    );
    ensure!(
        diagnostic
            .get("error")
            .and_then(|error| error.get("class"))
            .and_then(Value::as_str)
            == Some("usage"),
        "JSON parse failure must identify the usage class"
    );

    Ok(())
}

/// The wrapper token is required, so its absence must be rejected as usage.
#[test]
fn direct_invocation_without_the_theorem_token_is_a_usage_failure() -> Result<()> {
    let directory = tempfile::tempdir()?;
    let host = HostEnv::capture();
    let path = isolated_path(&host, directory.path())?;
    let output = isolated_command(&host, OsStr::new(BINARY), directory.path(), &path)
        .args(["context", "--json"])
        .output()?;
    ensure!(
        output.status.code() == Some(2),
        "a missing external-subcommand token must use exit 2"
    );
    ensure!(
        output.stdout.is_empty(),
        "a missing external-subcommand token must not use stdout"
    );
    let diagnostic = String::from_utf8_lossy(&output.stderr);
    ensure!(
        diagnostic.starts_with("error:"),
        "a missing external-subcommand token must print a usage diagnostic: {diagnostic}"
    );
    ensure!(
        diagnostic.contains("unrecognized subcommand 'context'"),
        "the usage diagnostic must name the rejected token: {diagnostic}"
    );
    Ok(())
}

/// Checks that a missing option value does not swallow the next flag.
///
/// `--color` is given without a value and followed by `--json`. The parser
/// must report the missing value as a usage failure on standard error, keep
/// exit code 2, and leave standard output empty so the JSON flag is not
/// mistaken for the colour value.
#[test]
fn missing_global_value_preserves_a_following_json_flag() -> Result<()> {
    let directory = tempfile::tempdir()?;
    let host = HostEnv::capture();
    let path = isolated_path(&host, directory.path())?;
    let missing_colour_value = isolated_command(&host, OsStr::new(BINARY), directory.path(), &path)
        .args(["theorem", "context", "--color", "--json"])
        .output()?;
    ensure!(
        missing_colour_value.status.code() == Some(2),
        "missing option value must keep exit 2"
    );
    ensure!(
        missing_colour_value.stdout.is_empty(),
        "JSON parse failure must not use stdout"
    );
    let missing_colour_diagnostic: Value = serde_json::from_slice(&missing_colour_value.stderr)?;
    ensure!(
        missing_colour_diagnostic
            .get("error")
            .and_then(|error| error.get("code"))
            .and_then(Value::as_str)
            == Some("cli.usage"),
        "a following JSON flag must select a JSON usage diagnostic"
    );
    Ok(())
}

#[test]
fn malformed_configuration_has_a_distinct_configuration_exit_class() -> Result<()> {
    let directory = tempfile::tempdir()?;
    let host = HostEnv::capture();
    let capability = Dir::open_ambient_dir(directory.path(), ambient_authority())?;
    capability.write("broken.toml", b"color = [\n")?;
    let path = isolated_path(&host, directory.path())?;
    let output = isolated_command(&host, OsStr::new(BINARY), directory.path(), &path)
        .args([
            OsString::from("theorem"),
            OsString::from("--config"),
            directory.path().join("broken.toml").into_os_string(),
            OsString::from("context"),
            OsString::from("--json"),
        ])
        .output()?;
    ensure!(
        output.status.code() == Some(3),
        "malformed config must use exit 3"
    );
    ensure!(
        output.stdout.is_empty(),
        "config failure must not use stdout"
    );
    let diagnostic: Value = serde_json::from_slice(&output.stderr)?;
    ensure!(
        diagnostic
            .get("error")
            .and_then(|error| error.get("class"))
            .and_then(Value::as_str)
            == Some("configuration"),
        "malformed config must report the configuration error class"
    );
    Ok(())
}
