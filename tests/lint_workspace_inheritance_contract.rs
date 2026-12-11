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

/// Returns the quoted entries of the workspace `members` array.
///
/// The array is matched within the `[workspace]` section, so a path that
/// appears only in `exclude`, or in another table, is not counted as a member.
fn workspace_members(manifest: &str) -> Vec<String> {
    let Some(workspace) = test_helpers::toml_section(manifest, "workspace") else {
        return Vec::new();
    };
    let mut members = Vec::new();
    let mut collecting = false;
    for line in workspace.lines() {
        let trimmed = line.trim();
        if !collecting {
            if !trimmed.starts_with("members") {
                continue;
            }
            collecting = true;
        }
        if !trimmed.starts_with('#') {
            members.extend(quoted_items(trimmed));
        }
        if trimmed.contains(']') {
            collecting = false;
        }
    }
    members
}

/// Returns the quoted strings of a TOML fragment, in order.
fn quoted_items(text: &str) -> Vec<String> {
    text.split(['"', '\''])
        .skip(1)
        .step_by(2)
        .map(str::to_owned)
        .collect()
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
    let members = workspace_members(root_manifest);
    let root = Dir::open_ambient_dir(ROOT, ambient_authority()).expect("the root must be readable");
    for name in crate_directories().unwrap_or_else(|error| panic!("{error}")) {
        let path = format!("crates/{name}");
        assert!(
            members.iter().any(|member| member == &path),
            "{path} must be listed in [workspace] members, or no gate reaches it; found {members:?}"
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

/// Verifies the root-manifest rules against synthetic manifests.
///
/// The committed manifest is populated, so only these cases can show that a
/// missing opt-in, a missing table, or an empty table is rejected.
#[test]
fn the_root_manifest_rules_reject_incomplete_manifests() {
    let populated = concat!(
        "[workspace]\nmembers = [\"crates/one\"]\n",
        "[workspace.lints.clippy]\npedantic = \"warn\"\n",
        "[workspace.lints.rust]\nmissing_docs = \"deny\"\n",
        "[workspace.lints.rustdoc]\nbare_urls = \"deny\"\n",
        "[lints]\nworkspace = true\n",
    );
    assert!(
        verify_root_manifest(populated).is_ok(),
        "a populated root manifest must be accepted"
    );

    let missing_opt_in = "[workspace]\nmembers = [\"crates/one\"]\n";
    assert!(
        verify_root_manifest(missing_opt_in).is_err(),
        "a root without the opt-in must be rejected"
    );

    let missing_table = concat!(
        "[workspace]\nmembers = [\"crates/one\"]\n",
        "[workspace.lints.rust]\nmissing_docs = \"deny\"\n",
        "[workspace.lints.rustdoc]\nbare_urls = \"deny\"\n",
        "[lints]\nworkspace = true\n",
    );
    assert!(
        verify_root_manifest(missing_table).is_err(),
        "a root without a Clippy table must be rejected"
    );

    let empty_table = concat!(
        "[workspace]\nmembers = [\"crates/one\"]\n",
        "[workspace.lints.clippy]\n# nothing yet\n",
        "[workspace.lints.rust]\nmissing_docs = \"deny\"\n",
        "[workspace.lints.rustdoc]\nbare_urls = \"deny\"\n",
        "[lints]\nworkspace = true\n",
    );
    assert!(
        verify_root_manifest(empty_table).is_err(),
        "a comment-only lint table must be rejected"
    );
}

/// Verifies that a commented member entry is not counted.
#[test]
fn a_commented_member_is_ignored() {
    let manifest = concat!(
        "[workspace]\n",
        "members = [\n",
        "    \"crates/listed\",\n",
        "    # \"crates/commented\",\n",
        "]\n",
    );
    assert_eq!(
        workspace_members(manifest),
        vec!["crates/listed".to_owned()],
        "a commented path must not register a crate"
    );
}

/// Verifies that a path kept only in `exclude` is not counted as a member.
#[test]
fn a_path_in_exclude_is_not_a_member() {
    let manifest = concat!(
        "[workspace]\n",
        "members = [\"crates/listed\"]\n",
        "exclude = [\"crates/skipped\"]\n",
        "[workspace.lints.clippy]\npedantic = \"warn\"\n",
        "[workspace.lints.rust]\nmissing_docs = \"deny\"\n",
        "[workspace.lints.rustdoc]\nbare_urls = \"deny\"\n",
        "[lints]\nworkspace = true\n",
    );
    let members = workspace_members(manifest);
    assert_eq!(
        members,
        vec!["crates/listed".to_owned()],
        "only the members array may register a crate"
    );
    assert!(
        !members.iter().any(|member| member == "crates/skipped"),
        "a path in `exclude` must not register a crate"
    );
}
