//! Direct tests for the child-process host boundary.
//!
//! Each case builds a [`HostEnv`] from explicit values and checks the resulting
//! child command or error, so the fallback rules are exercised without reading
//! or changing the real process environment.

use std::{
    ffi::OsString,
    path::{Path, PathBuf},
};

use cap_std::{ambient_authority, fs::Dir};
use rstest::rstest;

use super::{HostEnv, binary_name, cargo_binary, isolated_command, isolated_path, rustup_home};

/// Reports mismatched values without panicking inside a fallible test.
fn require_equal<T: std::fmt::Debug + PartialEq + ?Sized>(
    actual: &T,
    expected: &T,
    context: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    if actual == expected {
        Ok(())
    } else {
        Err(
            std::io::Error::other(format!("{context}: expected {expected:?}, got {actual:?}"))
                .into(),
        )
    }
}

/// Converts a literal into the owned form the host description stores.
fn os(value: &str) -> OsString {
    OsString::from(value)
}

/// Builds a host description whose every field is set.
fn fully_populated_host() -> HostEnv {
    HostEnv::from_parts(
        Some(os("/host/bin")),
        Some(os("/explicit/rustup")),
        Some(os("/home/person")),
        Some(os("C:\\Users\\P")),
    )
}

/// Reports whether the command sets `name` to `value` in the child.
fn has_env(command: &std::process::Command, name: &str, value: &OsString) -> bool {
    let expected = std::ffi::OsStr::new(name);
    command
        .get_envs()
        .any(|(key, candidate)| key == expected && candidate == Some(value.as_os_str()))
}

/// Verifies the `RUSTUP_HOME` resolution order.
///
/// An explicit value wins; otherwise the home directory is turned into the
/// conventional `.rustup` path, with `USERPROFILE` as the Windows fallback.
/// Every case supplies its values directly, so no case reads the process
/// environment.
#[rstest]
#[case::explicit_value(
    Some(os("/explicit/rustup")),
    Some(os("/home/person")),
    Some(os("C:\\Users\\P")),
    Some(os("/explicit/rustup"))
)]
#[case::home_directory(
    None,
    Some(os("/home/person")),
    Some(os("C:\\Users\\P")),
    Some(PathBuf::from("/home/person").join(".rustup").into_os_string()),
)]
#[case::windows_profile(
    None,
    None,
    Some(os("C:\\Users\\P")),
    Some(PathBuf::from("C:\\Users\\P").join(".rustup").into_os_string()),
)]
#[case::nothing_set(None, None, None, None)]
fn rustup_home_follows_the_documented_fallback_order(
    #[case] rustup_home_value: Option<OsString>,
    #[case] home: Option<OsString>,
    #[case] user_profile: Option<OsString>,
    #[case] expected: Option<OsString>,
) {
    let host = HostEnv::from_parts(Some(os("/bin")), rustup_home_value, home, user_profile);

    assert_eq!(
        rustup_home(&host),
        expected,
        "the resolved RUSTUP_HOME must follow the documented fallback order"
    );
}

/// The child receives the isolated `PATH`, `HOME` and `RUSTUP_HOME` values.
#[test]
fn an_isolated_child_receives_only_the_values_it_is_given() -> Result<(), Box<dyn std::error::Error>>
{
    let host = fully_populated_host();
    let cwd = Path::new("/tmp/work");
    let path = OsString::from("/child/bin:/host/bin");

    let command = isolated_command(&host, "cargo-theorem", cwd, &path);

    require_equal(&has_env(&command, "PATH", &path), &true, "child PATH")?;
    require_equal(
        &has_env(&command, "HOME", &os("/tmp/work")),
        &true,
        "child HOME",
    )?;
    require_equal(
        &has_env(&command, "RUSTUP_HOME", &os("/explicit/rustup")),
        &true,
        "child RUSTUP_HOME",
    )?;
    Ok(())
}

/// The sentinel variable the outer child exports for the isolation check.
#[cfg(unix)]
const SENTINEL: &str = "THEOREMC_SENTINEL";

/// The shell script both children run to report the sentinel.
#[cfg(unix)]
fn sentinel_script() -> String {
    format!("printf %s \"${{{SENTINEL}:-absent}}\"")
}

/// Reports what one child process sees for the sentinel.
#[cfg(unix)]
fn sentinel_seen_by(
    command: &mut std::process::Command,
    script: &str,
) -> Result<String, Box<dyn std::error::Error>> {
    let output = command.args(["-c", script]).output()?;
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

/// Helper run only by `an_isolated_child_cannot_read_the_outer_sentinel`.
///
/// It proves the sentinel is present in this process by having a plain child
/// inherit it, then proves the isolated child does not. It is ignored so a
/// normal run never executes it.
#[cfg(unix)]
#[test]
#[ignore = "spawned by the isolation test, which supplies the sentinel"]
fn sentinel_isolation_probe() -> Result<(), Box<dyn std::error::Error>> {
    let host = HostEnv::from_parts(None, None, None, None);
    let cwd = std::env::current_dir()?;
    let path = OsString::from("/bin:/usr/bin");
    let script = sentinel_script();

    let inherited = sentinel_seen_by(&mut std::process::Command::new("/bin/sh"), &script)?;
    require_equal(
        &inherited,
        &"leaked".to_owned(),
        "the control child must inherit the sentinel",
    )?;

    let isolated = sentinel_seen_by(
        &mut isolated_command(&host, "/bin/sh", &cwd, &path),
        &script,
    )?;
    require_equal(
        &isolated,
        &"absent".to_owned(),
        "the isolated child must not inherit the outer sentinel",
    )
}

/// A child started through `isolated_command` cannot read a variable that the
/// process constructing it exported.
///
/// The outer child inherits the sentinel and runs this same test binary with
/// only the ignored probe selected, so the parent test process never carries
/// the sentinel and never mutates its own environment.
#[cfg(unix)]
#[test]
fn an_isolated_child_cannot_read_the_outer_sentinel() -> Result<(), Box<dyn std::error::Error>> {
    let exe = std::env::current_exe()?;
    let output = std::process::Command::new(exe)
        .env(SENTINEL, "leaked")
        .args([
            "--ignored",
            "--exact",
            "process::tests::sentinel_isolation_probe",
            "--test-threads=1",
        ])
        .output()?;
    let stdout = String::from_utf8_lossy(&output.stdout);
    require_equal(
        &output.status.success(),
        &true,
        &format!("the isolation probe must pass; output was:\n{stdout}"),
    )?;
    require_equal(
        &stdout.contains("1 passed"),
        &true,
        "the probe must actually run; no test matched means nothing was proved",
    )
}

/// The isolated search path starts with the bin directory, then the host
/// entries in order.
#[test]
fn isolated_path_puts_the_bin_directory_first() -> Result<(), Box<dyn std::error::Error>> {
    let host = HostEnv::from_parts(Some(os("/host/bin")), None, None, None);
    let bin_dir = Path::new("/child/bin");

    let path = isolated_path(&host, bin_dir)?;

    let mut entries = std::env::split_paths(&path);
    require_equal(
        &entries.next(),
        &Some(PathBuf::from(bin_dir)),
        "first search-path entry",
    )?;
    require_equal(
        &entries.next(),
        &Some(PathBuf::from("/host/bin")),
        "inherited search-path entry",
    )?;
    Ok(())
}

/// With no host PATH, the isolated search path holds only the bin directory.
#[test]
fn isolated_path_without_a_host_path_keeps_only_the_bin_directory()
-> Result<(), Box<dyn std::error::Error>> {
    let host = HostEnv::from_parts(None, None, None, None);

    let path = isolated_path(&host, Path::new("/child/bin"))?;

    require_equal(
        &std::env::split_paths(&path).collect::<Vec<_>>(),
        &vec![PathBuf::from("/child/bin")],
        "search path with no host value",
    )?;
    Ok(())
}

/// A missing PATH is the documented error, not an empty success.
#[test]
fn cargo_binary_is_absent_without_a_search_path() {
    let host = HostEnv::from_parts(None, None, None, None);

    let error = cargo_binary(&host).expect_err("an absent PATH must fail the lookup");

    assert!(
        error.to_string().contains("PATH is unavailable"),
        "error must say PATH is unavailable, got {error}"
    );
}

/// The first search-path directory holding the Cargo executable wins.
#[test]
fn cargo_binary_is_found_in_the_first_directory_that_holds_one()
-> Result<(), Box<dyn std::error::Error>> {
    let temp = tempfile::tempdir()?;
    let empty = temp.path().join("empty");
    let with_cargo = temp.path().join("with-cargo");
    let capability = Dir::open_ambient_dir(temp.path(), ambient_authority())?;
    capability.create_dir_all("empty")?;
    capability.create_dir_all("with-cargo")?;
    let executable = binary_name("cargo");
    let executable_name = executable.to_string_lossy();
    capability.write(format!("with-cargo/{executable_name}"), b"#!/bin/sh\n")?;
    let host = HostEnv::from_parts(
        Some(std::env::join_paths([&empty, &with_cargo])?),
        None,
        None,
        None,
    );

    let found = cargo_binary(&host)?;

    require_equal(
        &found,
        &with_cargo.join(executable_name.as_ref()),
        "Cargo executable selected from the search path",
    )?;
    Ok(())
}

/// A search path without the executable reports that Cargo was not found.
#[test]
fn cargo_binary_reports_an_absent_executable() -> Result<(), Box<dyn std::error::Error>> {
    let temp = tempfile::tempdir()?;
    let host = HostEnv::from_parts(Some(std::env::join_paths([temp.path()])?), None, None, None);

    let error = cargo_binary(&host).expect_err("an empty search path must fail the lookup");

    let message = error.to_string();
    if message.contains("Cargo executable was not found") {
        Ok(())
    } else {
        Err(
            std::io::Error::other(format!("error must say Cargo was not found, got {message}"))
                .into(),
        )
    }
}
