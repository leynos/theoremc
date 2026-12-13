//! Contract tests for the root `dylint.toml`.
//!
//! The Whitaker configuration must not exempt a whole crate, because that
//! abandons the policy for every module in it. Where an exclusion is genuinely
//! warranted, it takes `excluded_paths` and must carry a comment with text
//! immediately above the entry saying why.
//!
//! The configuration is parsed with the same TOML crate the manifest contract
//! uses, so values are read by meaning rather than by spelling. Only the
//! justification check reads source lines, because a comment has no place in
//! the parsed document.
//!
//! `tests/lint_ci_contract.rs` holds the workflow side of the same gate.

use toml::Value as TomlValue;

/// The configuration under contract.
const DYLINT: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/dylint.toml"));

/// Parses a configuration document.
///
/// # Errors
///
/// Returns the reason when the document is not valid TOML.
fn parse_configuration(document: &str) -> Result<TomlValue, String> {
    document
        .parse::<TomlValue>()
        .map_err(|error| format!("parsing dylint.toml as TOML: {error}"))
}

/// Returns the configured `excluded_paths` entries.
fn exclusions(configuration: &TomlValue) -> Vec<String> {
    let table = configuration.get("no_std_fs_operations");
    let nested = table.and_then(|section| section.get("excluded_paths"));
    // A root key is read only when the Whitaker table is absent; a table that
    // simply has no exclusions must not fall through to an inactive root value.
    let root = if table.is_none() {
        configuration.get("excluded_paths")
    } else {
        None
    };
    nested
        .or(root)
        .and_then(TomlValue::as_array)
        .map(|entries| {
            entries
                .iter()
                .filter_map(TomlValue::as_str)
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default()
}

/// Reports whether `entry` has a comment carrying text on the line above it.
///
/// The entry is located by its quoted spelling, which is unambiguous because
/// each exclusion names one module. A bare `#` is a marker, not a reason.
fn is_justified(document: &str, entry: &str) -> bool {
    let lines: Vec<&str> = document.lines().collect();
    let quoted = format!("\"{entry}\"");
    let single = format!("'{entry}'");
    let Some(index) = lines
        .iter()
        .position(|line| line.contains(&quoted) || line.contains(&single))
    else {
        return false;
    };
    lines.get(index.saturating_sub(1)).is_some_and(|previous| {
        previous
            .trim()
            .strip_prefix('#')
            .is_some_and(|text| !text.trim().is_empty())
    })
}

/// Verifies that the configuration exempts no whole crate.
#[test]
fn the_dylint_configuration_exempts_no_whole_crate() -> Result<(), String> {
    let configuration = parse_configuration(DYLINT)?;
    if configuration.get("excluded_crates").is_some() {
        return Err(
            "dylint.toml must not exempt a whole crate; prefer `excluded_paths` with a recorded reason"
                .to_owned(),
        );
    }
    Ok(())
}

/// Verifies that every exclusion carries an adjacent reason.
#[test]
fn every_exclusion_is_justified() -> Result<(), String> {
    for entry in exclusions(&parse_configuration(DYLINT)?) {
        if !is_justified(DYLINT, &entry) {
            return Err(format!(
                "`excluded_paths` entry {entry:?} needs a comment with text immediately above it"
            ));
        }
    }
    Ok(())
}

/// Verifies that the justification rule rejects an unexplained entry.
#[test]
fn an_unjustified_exclusion_is_rejected() {
    let unjustified = "excluded_paths = [\n    \"crate::legacy_io\",\n]\n";
    assert!(
        !is_justified(unjustified, "crate::legacy_io"),
        "an entry with no comment above it must be rejected"
    );
    let bare = "#\nexcluded_paths = [\"crate::legacy_io\"]\n";
    assert!(
        !is_justified(bare, "crate::legacy_io"),
        "a bare comment marker must not justify an entry"
    );
    let justified = concat!(
        "excluded_paths = [\n",
        "    # The ambient probe cannot be capability-scoped.\n",
        "    \"crate::legacy_io\",\n",
        "]\n",
    );
    assert!(
        is_justified(justified, "crate::legacy_io"),
        "a comment with text must justify an entry"
    );
}

/// Verifies that exclusions are read from the Whitaker table.
#[test]
fn exclusions_are_read_from_the_whitaker_table() -> Result<(), String> {
    let configuration =
        parse_configuration("[no_std_fs_operations]\nexcluded_paths = [\"crate::legacy_io\"]\n")?;
    let found = exclusions(&configuration);
    if found != vec!["crate::legacy_io".to_owned()] {
        return Err(format!(
            "Whitaker reads excluded_paths beneath [no_std_fs_operations]; found {found:?}"
        ));
    }
    Ok(())
}

/// Verifies that a root key is ignored when the Whitaker table exists.
#[test]
fn the_root_key_is_ignored_when_the_table_exists() -> Result<(), String> {
    let configuration =
        parse_configuration("excluded_paths = [\"crate::root\"]\n[no_std_fs_operations]\n")?;
    let found = exclusions(&configuration);
    if !found.is_empty() {
        return Err(format!(
            "an inactive root exclusion must not be read when the table exists; found {found:?}"
        ));
    }
    Ok(())
}

/// Verifies that an escaped entry cannot be verified and so is rejected.
#[test]
fn an_escaped_entry_is_rejected() {
    let document = concat!(
        "excluded_paths = [\n",
        "    # The ambient probe cannot be capability-scoped.\n",
        "    \"crate::legacy_\\u0069o\",\n",
        "]\n",
    );
    assert!(
        !is_justified(document, "crate::legacy_io"),
        "an escaped spelling cannot be matched to its source, so it must fail closed"
    );
}

/// Verifies that a mention outside the array does not stand in for an entry.
#[test]
fn a_mention_outside_the_array_is_not_the_entry() {
    let document = concat!(
        "# The path crate::legacy_io is discussed here.\n",
        "[whitaker]\n",
        "note = \"crate::legacy_io\"\n",
        "excluded_paths = [\n",
        "    \"crate::legacy_io\",\n",
        "]\n",
    );
    assert!(
        !is_justified(document, "crate::legacy_io"),
        "the real entry has no reason above it, whatever else mentions the path"
    );
}

/// Verifies that exclusions are read from the parsed array.
#[test]
fn exclusions_are_read_by_value() -> Result<(), String> {
    let configuration = parse_configuration("excluded_paths = [\"crate::one\", 'crate::two']\n")?;
    let found = exclusions(&configuration);
    let expected = vec!["crate::one".to_owned(), "crate::two".to_owned()];
    if found != expected {
        return Err(format!(
            "both TOML string forms must be read as exclusions; found {found:?}"
        ));
    }
    let absent = parse_configuration("")?;
    if !exclusions(&absent).is_empty() {
        return Err("a configuration with no exclusions must yield none".to_owned());
    }
    Ok(())
}
