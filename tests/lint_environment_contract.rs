//! Contract tests for the workspace environment-boundary policy.
//!
//! Issue #101 adopts `leynos/netsuke`'s environment-injection rule: production
//! code reads the environment through an injected reader, and tests use a stub
//! environment rather than mutating process state. The rule has two halves, and
//! both are needed for it to bite. `clippy.toml` names the six process-
//! environment functions Clippy must refuse, with the advice a contributor
//! sees when they trip one. The workspace lint baseline must actually deny the
//! lint, or the configuration is inert.
//!
//! These tests read both files as text, so neither half can be removed without
//! a failure. `tests/lint_workspace_execution.rs` proves Clippy acts on the
//! configuration rather than merely holding it.

#[path = "lint_environment_contract/parser_proptest.rs"]
mod parser_proptest;

/// The Clippy configuration that carries the prohibited-method entries.
const CLIPPY: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/clippy.toml"));

/// The root manifest that must deny the lint and carry every member opt-in.
const MANIFEST: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/Cargo.toml"));

/// Every process-environment function the policy forbids, with its reason.
///
/// The list is the ticket's six entries verbatim. Keeping the path and reason
/// together means a test cannot check one against another entry's reason.
const FORBIDDEN: [(&str, &str); 6] = [
    ("std::env::var", "inject an environment reader"),
    ("std::env::var_os", "inject an environment reader"),
    ("std::env::vars", "inject an environment reader"),
    ("std::env::vars_os", "inject an environment reader"),
    ("std::env::set_var", "use a stub environment in tests"),
    ("std::env::remove_var", "use a stub environment in tests"),
];

/// One `disallowed-methods` entry, as the configuration spells it.
struct DisallowedMethod<'a> {
    /// The function path the entry names.
    path: &'a str,
    /// The advice shown in the diagnostic.
    reason: &'a str,
}

/// The `disallowed-methods` entries, parsed from `clippy.toml`.
fn disallowed_methods(configuration: &str) -> Vec<DisallowedMethod<'_>> {
    configuration
        .lines()
        .filter(|line| line.trim_start().starts_with("{ path ="))
        .filter_map(|line| {
            let path = quoted_value(line, "path =")?;
            let reason = quoted_value(line, "reason =")?;
            Some(DisallowedMethod { path, reason })
        })
        .collect()
}

/// Returns the value of `key "..."` within one line.
fn quoted_value<'a>(line: &'a str, key: &str) -> Option<&'a str> {
    let after_key = line.split_once(key)?.1.trim_start();
    let unquoted = after_key.strip_prefix('"')?;
    unquoted.split_once('"').map(|(value, _)| value)
}

/// Parses a manifest as TOML, so settings are compared by value.
///
/// The contract is about the configuration Cargo reads, not the spelling of
/// the source, so comments, spacing and inline-table forms all resolve to the
/// same result.
///
/// # Errors
///
/// Returns the reason when the document is not valid TOML.
fn parse_manifest(manifest: &str) -> Result<toml::Value, String> {
    manifest
        .parse::<toml::Value>()
        .map_err(|error| format!("parsing a manifest as TOML: {error}"))
}

/// Returns the Clippy table under `[workspace.lints.clippy]`.
///
/// # Errors
///
/// Returns the reason when the manifest is not TOML or the table is absent.
fn workspace_clippy(manifest: &str) -> Result<toml::Value, String> {
    let document = parse_manifest(manifest)?;
    document
        .get("workspace")
        .and_then(|workspace| workspace.get("lints"))
        .and_then(|lints| lints.get("clippy"))
        .cloned()
        .ok_or_else(|| "the root manifest declares no [workspace.lints.clippy] table".to_owned())
}

/// Returns the Rust table under `[workspace.lints.rust]`.
///
/// # Errors
///
/// Returns the reason when the manifest is not TOML or the table is absent.
fn workspace_rust(manifest: &str) -> Result<toml::Value, String> {
    let document = parse_manifest(manifest)?;
    document
        .get("workspace")
        .and_then(|workspace| workspace.get("lints"))
        .and_then(|lints| lints.get("rust"))
        .cloned()
        .ok_or_else(|| "the root manifest declares no [workspace.lints.rust] table".to_owned())
}

/// Returns the level declared for `lint` in a workspace lint table.
///
/// Cargo accepts a bare level string or a table carrying `level` and
/// `priority`; both reduce to the level that decides whether the rule denies.
fn lint_level(table: &toml::Value, lint: &str) -> Option<String> {
    let entry = table.get(lint)?;
    if let Some(level) = entry.as_str() {
        return Some(level.to_owned());
    }
    entry.get("level")?.as_str().map(str::to_owned)
}

/// The six Netsuke entries are present with the advice a contributor sees.
#[test]
fn clippy_forbids_every_process_environment_function() {
    let entries = disallowed_methods(CLIPPY);
    for (path, reason) in FORBIDDEN {
        let Some(entry) = entries.iter().find(|candidate| candidate.path == path) else {
            panic!("clippy.toml must disallow `{path}`; the entry is missing");
        };
        assert_eq!(
            entry.reason, reason,
            "the `{path}` entry must tell the contributor what to do instead; found `{}`",
            entry.reason
        );
    }
}

/// The configuration is not inert: the workspace denies the lint.
#[test]
fn the_workspace_denies_disallowed_methods() -> Result<(), String> {
    let clippy = workspace_clippy(MANIFEST)?;
    let level = lint_level(&clippy, "disallowed_methods");
    if level.as_deref() == Some("deny") {
        return Ok(());
    }
    Err(format!(
        "the workspace baseline must deny `clippy::disallowed_methods`, or `clippy.toml` \
         has no effect; found {level:?}"
    ))
}

/// The policy's premise holds: `unsafe_code` is forbidden workspace-wide.
///
/// The `set_var` and `remove_var` half of the policy relies on no helper
/// needing `unsafe` environment mutation, and a crate-wide exception would
/// silently reopen it.
#[test]
fn the_workspace_forbids_unsafe_code() -> Result<(), String> {
    let rust = workspace_rust(MANIFEST)?;
    let level = lint_level(&rust, "unsafe_code");
    if level.as_deref() == Some("forbid") {
        return Ok(());
    }
    Err(format!(
        "the workspace baseline must forbid `unsafe_code`, so the environment policy cannot be \
         reopened with an unsafe mutation helper; found {level:?}"
    ))
}

/// No package opts out of the workspace baseline.
///
/// The member list is read from the root manifest rather than hard-coded, so a
/// package added later is covered without editing this test. A package without
/// `[lints] workspace = true` would keep compiling, but `disallowed_methods`
/// would stop being denied there, leaving a policy hole shaped like it.
///
/// # Errors
///
/// Returns the reason when the root manifest cannot be read, its member list
/// cannot be parsed, or a member manifest cannot be opened.
#[test]
fn every_package_inherits_the_workspace_lints() -> Result<(), String> {
    let capability = cap_std::fs::Dir::open_ambient_dir(".", cap_std::ambient_authority())
        .map_err(|error| format!("opening the workspace root: {error}"))?;
    let members = workspace_members(MANIFEST)?;
    if members.is_empty() {
        return Err("the root manifest must declare at least one workspace member".to_owned());
    }

    let mut manifests = members
        .iter()
        .map(|member| (format!("{member}/Cargo.toml"), member.as_str()))
        .collect::<Vec<_>>();
    manifests.push(("Cargo.toml".to_owned(), "the root package"));

    for (path, label) in manifests {
        let manifest = capability
            .read_to_string(&path)
            .map_err(|error| format!("reading {path}: {error}"))?;
        let document = manifest
            .parse::<toml::Value>()
            .map_err(|error| format!("parsing {path} as TOML: {error}"))?;
        let inherits = document
            .get("lints")
            .and_then(|lints| lints.get("workspace"))
            .and_then(toml::Value::as_bool)
            .unwrap_or(false);
        if !inherits {
            return Err(format!(
                "{label} ({path}) must inherit the workspace lints with `[lints] workspace = \
                 true`, or it escapes the policy"
            ));
        }
    }
    Ok(())
}

/// Returns the workspace members declared in the root manifest.
///
/// The root manifest is a hybrid: `[workspace] members` lists the member
/// directories, and the same file declares the root package. Parsing the
/// document rather than scanning it keeps the member list correct across
/// comments, spacing and quoting.
///
/// # Errors
///
/// Returns the reason when the manifest is not TOML, the list is absent, or an
/// entry is not a string.
fn workspace_members(manifest: &str) -> Result<Vec<String>, String> {
    let document = parse_manifest(manifest)?;
    let members = document
        .get("workspace")
        .and_then(|workspace| workspace.get("members"))
        .and_then(toml::Value::as_array)
        .ok_or_else(|| "the root manifest declares no workspace members".to_owned())?;
    members
        .iter()
        .map(|member| {
            member
                .as_str()
                .map(str::to_owned)
                .ok_or_else(|| format!("workspace member {member} is not a string"))
        })
        .collect()
}

/// A manifest whose member list is unterminated is rejected.
#[test]
fn workspace_members_rejects_an_unterminated_list() {
    let manifest = "[workspace]\nmembers = [\n    \"crates/a\",\n";

    assert!(
        workspace_members(manifest).is_err(),
        "an unterminated member list must fail the parse rather than disappear"
    );
}

/// A quoted member name may contain `#`, which TOML keeps inside the string.
#[test]
fn workspace_members_keeps_a_quoted_hash_in_the_name() {
    let manifest = "[workspace]\nmembers = [\"crates/c#\", \"crates/d\"] # trailing\n";

    assert_eq!(
        workspace_members(manifest),
        Ok(vec!["crates/c#".to_owned(), "crates/d".to_owned()]),
        "a `#` inside quotes is part of the name, not the start of a comment"
    );
}

/// An entry the parser cannot read is an error, not a silent skip.
#[test]
fn workspace_members_rejects_unparsable_entries() {
    let manifest = "[workspace]\nmembers = [\n    crates/a,\n]\n";

    assert!(
        workspace_members(manifest).is_err(),
        "an unquoted member must fail the parse rather than disappear"
    );
}
