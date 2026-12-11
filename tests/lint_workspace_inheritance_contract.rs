//! Contract test for workspace-wide lint inheritance.
//!
//! `make lint` only reaches a crate that Cargo knows about, and the shared lint
//! policy only binds a crate that opts into it. Two omissions are therefore
//! invisible to every other gate: a new crate directory that nobody lists in
//! `[workspace] members`, and a member that keeps its own lint table instead of
//! inheriting `[workspace.lints]`.
//!
//! The manifests are read as text, following `test_helpers::toml_section`
//! rather than adding a TOML parser dependency. Temporary fixture manifests
//! are written into scratch directories by the fixture helpers and never
//! appear under `crates/`, so the directory scan cannot see them.

use cap_std::ambient_authority;
use cap_std::fs_utf8::Dir;

/// The repository root, as the manifest directory.
const ROOT: &str = env!("CARGO_MANIFEST_DIR");

/// The lint tables a member must inherit rather than define for itself.
const LOCAL_LINT_TABLES: [&str; 3] = ["lints.clippy", "lints.rust", "lints.rustdoc"];

/// The root lint tables that must carry at least one rule.
const WORKSPACE_LINT_TABLES: [&str; 3] = [
    "workspace.lints.clippy",
    "workspace.lints.rust",
    "workspace.lints.rustdoc",
];

/// Returns the body of a table header, without comments or blank lines.
fn table_body(manifest: &str, table: &str) -> Option<String> {
    let body = test_helpers::toml_section(manifest, table)?;
    let code: Vec<&str> = body
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .collect();
    Some(code.join("\n"))
}

/// Reports whether a manifest names a table header.
fn declares(manifest: &str, table: &str) -> bool {
    let header = format!("[{table}]");
    manifest.lines().any(|line| line.trim() == header)
}

/// Fails unless a manifest opts into the workspace lints.
///
/// # Errors
///
/// Returns the missing opt-in.
fn verify_opt_in(path: &str, manifest: &str) -> Result<(), String> {
    let body = table_body(manifest, "lints").unwrap_or_default();
    if body == "workspace = true" {
        Ok(())
    } else {
        Err(format!(
            "{path} must declare `[lints]` with `workspace = true` so the workspace policy applies"
        ))
    }
}

/// Fails unless the root manifest opts into and populates its lint tables.
///
/// # Errors
///
/// Returns the first missing opt-in or empty table.
fn verify_root_manifest(manifest: &str) -> Result<(), String> {
    verify_opt_in("the root Cargo.toml", manifest)?;
    for table in WORKSPACE_LINT_TABLES {
        let body = table_body(manifest, table)
            .ok_or_else(|| format!("the root Cargo.toml must declare [{table}]"))?;
        if body.is_empty() {
            return Err(format!("[{table}] must carry at least one rule"));
        }
    }
    Ok(())
}

/// Fails unless a member manifest inherits the workspace lint policy.
///
/// # Errors
///
/// Returns the first local lint table, or the missing opt-in.
fn verify_member_manifest(path: &str, manifest: &str) -> Result<(), String> {
    for table in LOCAL_LINT_TABLES {
        if declares(manifest, table) {
            return Err(format!(
                "{path} must inherit lint rules from the workspace, not define [{table}]"
            ));
        }
    }
    verify_opt_in(path, manifest)
}

/// Returns the package directories under `crates`.
///
/// # Errors
///
/// Returns the reason when `crates` cannot be listed.
fn crate_directories() -> Result<Vec<String>, String> {
    let root = Dir::open_ambient_dir(ROOT, ambient_authority())
        .map_err(|error| format!("opening {ROOT}: {error}"))?;
    let entries = root
        .read_dir("crates")
        .map_err(|error| format!("listing crates: {error}"))?;
    let mut names = Vec::new();
    for entry in entries {
        let item = entry.map_err(|error| format!("reading a crates entry: {error}"))?;
        let name = item
            .file_name()
            .map_err(|error| format!("reading a crates entry name: {error}"))?;
        if item
            .file_type()
            .map_err(|error| format!("reading the type of crates/{name}: {error}"))?
            .is_dir()
        {
            names.push(name);
        }
    }
    names.sort();
    Ok(names)
}

/// Verifies the whole inheritance contract over the committed manifests.
#[test]
fn every_workspace_package_inherits_the_lint_policy() {
    let root_manifest = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/Cargo.toml"));
    if let Err(report) = verify_root_manifest(root_manifest) {
        panic!("the root manifest must hold the lint inheritance contract: {report}");
    }
    let workspace = test_helpers::toml_section(root_manifest, "workspace")
        .expect("the root Cargo.toml must declare [workspace]");
    let root = Dir::open_ambient_dir(ROOT, ambient_authority()).expect("the root must be readable");
    for name in crate_directories().unwrap_or_else(|error| panic!("{error}")) {
        let path = format!("crates/{name}");
        assert!(
            workspace.contains(&format!("\"{path}\"")),
            "{path} must be listed in [workspace] members, or no gate reaches it"
        );
        let manifest = root
            .read_to_string(format!("{path}/Cargo.toml"))
            .unwrap_or_else(|error| panic!("reading {path}/Cargo.toml: {error}"));
        if let Err(report) = verify_member_manifest(&path, &manifest) {
            panic!("{path} must inherit the workspace lint policy: {report}");
        }
    }
}

/// Verifies that a member defining its own lint table is rejected.
#[test]
fn a_local_lint_table_is_rejected() {
    let manifest = "[package]\nname = \"member\"\n\n[lints]\nworkspace = true\n\n[lints.clippy]\npedantic = \"warn\"\n";
    let report = verify_member_manifest("crates/member/Cargo.toml", manifest)
        .expect_err("a local [lints.clippy] table must be rejected");
    assert!(
        report.contains("lints.clippy"),
        "the report must name the offending table; found {report:?}"
    );
}

/// Verifies that a member without the opt-in is rejected.
#[test]
fn a_missing_opt_in_is_rejected() {
    let manifest = "[package]\nname = \"member\"\n";
    let report = verify_member_manifest("crates/member/Cargo.toml", manifest)
        .expect_err("a member without `[lints] workspace = true` must be rejected");
    assert!(
        report.contains("workspace = true"),
        "the report must name the missing opt-in; found {report:?}"
    );
}

/// Verifies that an inheriting member is accepted.
#[test]
fn an_inheriting_member_is_accepted() {
    let manifest = "[package]\nname = \"member\"\n\n[lints]\nworkspace = true\n";
    if let Err(report) = verify_member_manifest("crates/member/Cargo.toml", manifest) {
        panic!("a member that inherits every table must be accepted: {report}");
    }
}
