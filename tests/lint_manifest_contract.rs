//! Contract tests for the workspace lint baseline's manifest wiring.
//!
//! `clippy::missing_docs_in_private_items` is denied once, in the root
//! `[workspace.lints.clippy]` table, and reaches a package only when that
//! package's manifest opts in with `[lints] workspace = true`. These tests
//! read the root manifest and every member manifest that `cargo metadata`
//! reports, so a package that drops the opt-in, or a baseline entry that is
//! downgraded or removed, fails here instead of quietly leaving the gate.
//!
//! `tests/lint_workspace_execution.rs` proves the rule then reaches a non-root
//! member's ordinary library target, and `tests/lint_makefile_contract.rs`
//! proves the workspace-wide recipe that carries it still runs.

use camino::Utf8Path;
use cap_std::ambient_authority;
use cap_std::fs::Dir;
use rstest::rstest;
use serde_json::Value as JsonValue;
use std::process::Command;
use toml::Value as TomlValue;

/// The root manifest, which declares the workspace baseline.
const MANIFEST: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/Cargo.toml"));

/// The baseline entry these tests hold in place.
const LINT: &str = "missing_docs_in_private_items";

/// The semantic level the baseline must deny the entry at.
const DENIED: &str = "deny";

/// The hybrid root package, which must appear in the discovered set.
///
/// A `cargo metadata` call that silently omitted the root would leave the one
/// package no member manifest can vouch for untested.
const ROOT_PACKAGE: &str = "theoremc";

/// Parses one manifest so settings are compared by value.
///
/// The contract is about the configuration Cargo reads, not the spelling of
/// the source, so comments, spacing, and the inline-table form all resolve to
/// the same result.
///
/// # Errors
///
/// Returns the reason when the document is not valid TOML.
fn parse_manifest(document: &str) -> Result<TomlValue, String> {
    document
        .parse::<TomlValue>()
        .map_err(|error| format!("parsing a manifest as TOML: {error}"))
}

/// Returns the semantic level declared for `lint` in the workspace Clippy table.
///
/// Cargo accepts either a bare level string or a table carrying `level` and
/// `priority`; both reduce to the level that decides whether the rule denies.
fn workspace_lint_level(manifest: &TomlValue, lint: &str) -> Option<String> {
    let entry = manifest
        .get("workspace")?
        .get("lints")?
        .get("clippy")?
        .get(lint)?;
    lint_level(entry)
}

/// Extracts the level from a single lint entry.
///
/// A bare string is the level itself; a table supplies it under `level`, with
/// `priority` only ordering the entry against the others.
fn lint_level(entry: &TomlValue) -> Option<String> {
    match entry {
        TomlValue::String(level) => Some(level.clone()),
        TomlValue::Table(table) => table.get("level")?.as_str().map(str::to_owned),
        _ => None,
    }
}

/// Reports whether a manifest inherits the workspace lint tables.
///
/// Cargo requires the flag to be the boolean `true`; any other value, or an
/// absent `[lints]` table, leaves the package outside the workspace baseline.
fn inherits_workspace_lints(manifest: &TomlValue) -> bool {
    manifest
        .get("lints")
        .and_then(|lints| lints.get("workspace"))
        .and_then(TomlValue::as_bool)
        == Some(true)
}

/// One workspace package as `cargo metadata` reports it.
struct Package {
    /// The package name, used in failure messages.
    name: String,
    /// The absolute path of the package's manifest.
    manifest_path: String,
}

/// Returns every package in the workspace, including the hybrid root.
///
/// `cargo metadata --no-deps` resolves the member list from the repository
/// manifest, so the check follows the real workspace rather than a
/// hand-maintained copy. The call is offline and dependency-free, which keeps
/// it as cheap as the MSRV contract's equivalent.
///
/// # Errors
///
/// Returns the reason when `cargo metadata` cannot run, fails, reports no
/// packages, or emits an entry without a name or manifest path. The standard
/// error is included so a resolver or lockfile failure is visible.
fn workspace_packages() -> Result<Vec<Package>, String> {
    let output = Command::new("cargo")
        .args(["metadata", "--no-deps", "--format-version", "1"])
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .env("CARGO_NET_OFFLINE", "true")
        .output()
        .map_err(|error| format!("running cargo metadata: {error}"))?;
    if !output.status.success() {
        return Err(format!(
            "cargo metadata failed with {}: {}",
            output.status,
            String::from_utf8_lossy(&output.stderr)
        ));
    }
    let metadata: JsonValue = serde_json::from_slice(&output.stdout)
        .map_err(|error| format!("cargo metadata emitted invalid JSON: {error}"))?;
    let packages = metadata
        .get("packages")
        .and_then(JsonValue::as_array)
        .ok_or_else(|| "cargo metadata listed no packages".to_owned())?;
    packages.iter().map(package_entry).collect()
}

/// Returns one package's name and manifest path from metadata.
///
/// # Errors
///
/// Returns the reason when the entry has no name or manifest path.
fn package_entry(package: &JsonValue) -> Result<Package, String> {
    let name = package
        .get("name")
        .and_then(JsonValue::as_str)
        .ok_or_else(|| "a package in cargo metadata has no name".to_owned())?
        .to_owned();
    let manifest_path = package
        .get("manifest_path")
        .and_then(JsonValue::as_str)
        .ok_or_else(|| format!("package {name} has no manifest path"))?
        .to_owned();
    Ok(Package {
        name,
        manifest_path,
    })
}

/// Reads a manifest through its parent directory.
///
/// Opening the parent as a capability rather than reading an absolute path
/// keeps the read confined to the directory the metadata call reported.
///
/// # Errors
///
/// Returns the reason when the path has no parent or file name, or when the
/// directory or file cannot be opened.
fn read_manifest(manifest_path: &str) -> Result<String, String> {
    let manifest = Utf8Path::new(manifest_path);
    let parent = manifest
        .parent()
        .ok_or_else(|| format!("{manifest} has no parent directory"))?;
    let file_name = manifest
        .file_name()
        .ok_or_else(|| format!("{manifest} has no file name"))?;
    let directory = Dir::open_ambient_dir(parent, ambient_authority())
        .map_err(|error| format!("opening {parent}: {error}"))?;
    directory
        .read_to_string(file_name)
        .map_err(|error| format!("reading {manifest}: {error}"))
}

/// Verifies that a lint level is read by value, not by TOML spelling.
#[rstest]
#[case::plain("missing_docs_in_private_items = \"deny\"", Some("deny"))]
#[case::with_comment(
    "missing_docs_in_private_items = \"deny\" # documentation policy",
    Some("deny")
)]
#[case::inline_table(
    "missing_docs_in_private_items = { level = \"deny\", priority = 0 }",
    Some("deny")
)]
#[case::forbidden("missing_docs_in_private_items = \"forbid\"", Some("forbid"))]
#[case::downgraded("missing_docs_in_private_items = \"warn\"", Some("warn"))]
#[case::unrelated_entry("missing_docs = \"deny\"", None)]
fn workspace_lint_level_is_read_by_semantics(
    #[case] table: &str,
    #[case] expected: Option<&str>,
) -> Result<(), String> {
    let manifest = parse_manifest(&format!("[workspace.lints.clippy]\n{table}\n"))?;
    let level = workspace_lint_level(&manifest, LINT);
    if level.as_deref() != expected {
        return Err(format!(
            "expected {expected:?} for `{table}`, found {level:?}"
        ));
    }
    Ok(())
}

/// Verifies that the inheritance flag is read as a TOML Boolean.
#[rstest]
#[case::plain("[lints]\nworkspace = true\n", true)]
#[case::without_spaces("[lints]\nworkspace=true\n", true)]
#[case::with_comment("[lints]\nworkspace = true # shared policy\n", true)]
#[case::disabled("[lints]\nworkspace = false\n", false)]
#[case::absent("[package]\nname = \"x\"\n", false)]
fn inherits_workspace_lints_is_read_as_a_boolean(
    #[case] manifest: &str,
    #[case] expected: bool,
) -> Result<(), String> {
    let parsed = parse_manifest(manifest)?;
    let actual = inherits_workspace_lints(&parsed);
    if actual != expected {
        return Err(format!(
            "expected {expected} for {manifest:?}, found {actual}"
        ));
    }
    Ok(())
}

/// Reports whether `level` meets the private-documentation floor.
///
/// `deny` and `forbid` both satisfy it. `forbid` is the stronger level, and
/// the policy is a minimum, so promoting the rule must not fail the contract.
fn meets_documentation_floor(level: Option<&str>) -> bool {
    matches!(level, Some("deny" | "forbid"))
}

/// Verifies that the documentation floor accepts stronger levels only.
#[rstest]
#[case::deny(Some("deny"), true)]
#[case::forbid(Some("forbid"), true)]
#[case::warn(Some("warn"), false)]
#[case::allow(Some("allow"), false)]
#[case::missing(None, false)]
fn the_documentation_floor_accepts_stronger_levels(
    #[case] level: Option<&str>,
    #[case] expected: bool,
) {
    assert_eq!(
        meets_documentation_floor(level),
        expected,
        "deny and forbid must pass; warn, allow and a missing entry must not"
    );
}

/// Verifies that the workspace baseline denies private-item documentation.
#[test]
fn the_workspace_baseline_denies_missing_docs_in_private_items() -> Result<(), String> {
    let manifest = parse_manifest(MANIFEST)?;
    let level = workspace_lint_level(&manifest, LINT);
    if !meets_documentation_floor(level.as_deref()) {
        return Err(format!(
            "`[workspace.lints.clippy]` must set `{LINT}` to at least `{DENIED}`, so a private item without a doc comment fails the lint gate; found {level:?}"
        ));
    }
    Ok(())
}

/// Verifies that every workspace package inherits the shared lint baseline.
///
/// Cargo applies `[workspace.lints]` only to a package whose manifest opts in,
/// so a missing `[lints] workspace = true` leaves that package outside the
/// private-documentation rule even though the root table still denies it. The
/// hybrid root is checked like every member.
#[test]
fn every_workspace_package_opts_into_the_workspace_lints() -> Result<(), String> {
    let packages = workspace_packages()?;
    if packages.is_empty() {
        return Err("cargo metadata must report at least one workspace package".to_owned());
    }
    if !packages.iter().any(|package| package.name == ROOT_PACKAGE) {
        return Err(format!(
            "cargo metadata must include the hybrid root package `{ROOT_PACKAGE}`"
        ));
    }
    for package in packages {
        let source = read_manifest(&package.manifest_path)?;
        let manifest = parse_manifest(&source)?;
        if !inherits_workspace_lints(&manifest) {
            return Err(format!(
                "{} must inherit the workspace lint baseline with `[lints] workspace = true`; found {:?}",
                package.name,
                manifest.get("lints")
            ));
        }
    }
    Ok(())
}

/// The lint tables a package may not define for itself.
///
/// Defining one replaces the workspace policy for that package, so the
/// baseline would stop applying even though the manifest still opts in.
const LOCAL_LINT_TABLES: [&str; 3] = ["clippy", "rust", "rustdoc"];

/// Verifies that no package replaces the workspace lint policy.
#[test]
fn no_package_replaces_the_workspace_lint_policy() -> Result<(), String> {
    for package in workspace_packages()? {
        let source = read_manifest(&package.manifest_path)?;
        let manifest = parse_manifest(&source)?;
        let Some(lints) = manifest.get("lints") else {
            continue;
        };
        for table in LOCAL_LINT_TABLES {
            if lints.get(table).is_some() {
                return Err(format!(
                    "{} must inherit the workspace lints, not define `[lints.{table}]`",
                    package.name
                ));
            }
        }
    }
    Ok(())
}

/// Verifies that every crate directory is a workspace package.
///
/// A directory under `crates/` that no `members` entry names is compiled by no
/// gate and linted by none, so the omission has to fail here.
#[test]
fn every_crate_directory_is_a_workspace_package() -> Result<(), String> {
    let packages = workspace_packages()?;
    let root = Dir::open_ambient_dir(env!("CARGO_MANIFEST_DIR"), ambient_authority())
        .map_err(|error| format!("opening the repository root: {error}"))?;
    let entries = root
        .read_dir("crates")
        .map_err(|error| format!("listing crates: {error}"))?;
    for entry in entries {
        let item = entry.map_err(|error| format!("reading a crates entry: {error}"))?;
        let name = item.file_name().to_string_lossy().into_owned();
        let is_directory = item
            .file_type()
            .map_err(|error| format!("reading the type of crates/{name}: {error}"))?
            .is_dir();
        if !is_directory {
            continue;
        }
        let marker = format!("/crates/{name}/Cargo.toml");
        if !packages
            .iter()
            .any(|package| package.manifest_path.ends_with(&marker))
        {
            return Err(format!(
                "crates/{name} is not a workspace member, so no gate reaches it"
            ));
        }
    }
    Ok(())
}
