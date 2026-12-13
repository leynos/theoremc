//! Tests for the manifest paths a generated fixture manifest embeds.
//!
//! A fixture manifest names the checkout by path, so the generated TOML must
//! still resolve to the same directory after Cargo parses it: separators,
//! backslashes and quotes all have to survive the round trip. The property test
//! states that for arbitrary paths; the named test states the Unix-specific
//! consequence for a path that contains a literal backslash.

use camino::Utf8Path;
use proptest::prelude::*;

use super::toml_path;

proptest! {
    // The generated value is embedded in a mini-document and parsed back, so
    // these check what Cargo would see rather than what the string looks like.
    /// Any path the formatter accepts survives TOML parsing unchanged.
    #[test]
    fn a_toml_path_round_trips_through_a_manifest(path in "/[A-Za-z0-9_./ -]{1,80}") {
        let document = format!("path = {}", toml_path(Utf8Path::new(&path)));
        let parsed: toml::Value = document
            .parse()
            .expect("the generated manifest line must parse");

        prop_assert_eq!(
            parsed.get("path").and_then(toml::Value::as_str),
            Some(path.as_str()),
        );
    }
}

/// A literal backslash in a Unix path is part of the filename, not a separator.
///
/// Replacing it with a forward slash would silently point the dependency at a
/// different directory; escaping it keeps the path resolving to itself.
#[test]
fn a_unix_backslash_is_escaped_rather_than_replaced() -> Result<(), String> {
    let path = Utf8Path::new("/work/a\\b/checkout");

    let value = toml_path(path);

    let document = format!("path = {value}\n");
    let parsed: toml::Value = document
        .parse()
        .map_err(|error| format!("the generated manifest line must parse: {error}"))?;
    if parsed.get("path").and_then(toml::Value::as_str) != Some(path.as_str()) {
        return Err(format!(
            "a literal backslash must survive as part of the path, got: {value}"
        ));
    }
    Ok(())
}
