//! Property tests for the workspace member-list parser.
//!
//! The generated lists exercise whitespace, comment text that contains `]`,
//! `"` and `,`, an unquoted entry, and a missing terminator, so the parser's
//! round-trip and fail-closed promises hold across the input space rather than
//! only in the named examples.

use proptest::prelude::*;

use super::workspace_members;

/// One generated member entry: its name, an optional trailing comment, and the
/// whitespace before it.
type Entry = (String, Option<String>, String);

/// Renders entries as a member list, optionally leaving it unterminated and
/// optionally omitting the final entry's comma.
///
/// Comments deliberately carry `]`, `"` and `,` so the parser must remove them
/// before it looks for the closing bracket. Member names never contain `#`:
/// the parser strips comments before splitting fields, so a quoted `#` is
/// rejected as unparsable rather than accepted, and generating one would test
/// a form the contract does not support.
fn render_member_list(entries: &[Entry], is_terminated: bool, has_trailing_comma: bool) -> String {
    let mut manifest = String::from("[workspace]\nmembers = [\n");
    let last = entries.len().saturating_sub(1);
    for (index, (name, comment, indent)) in entries.iter().enumerate() {
        manifest.push_str(indent);
        manifest.push('"');
        manifest.push_str(name);
        manifest.push('"');
        if index != last || has_trailing_comma {
            manifest.push(',');
        }
        if let Some(text) = comment {
            manifest.push_str(" # ");
            manifest.push_str(text);
        }
        manifest.push('\n');
    }
    if is_terminated {
        manifest.push_str("]\n");
    }
    manifest
}

/// Generates a bounded member list with comments, indentation and commas.
fn member_entries() -> impl Strategy<Value = Vec<Entry>> {
    proptest::collection::vec(
        (
            "[a-z0-9/_-]{1,12}",
            proptest::option::of("[\\]\\[\", #a-z0-9]{0,16}"),
            "[ \t]{0,6}",
        ),
        1..6,
    )
}

proptest! {
    /// The parser returns exactly the generated members, in order, whatever
    /// whitespace and bracket-bearing comments the list carries.
    #[test]
    fn generated_member_lists_round_trip(
        entries in member_entries(),
        has_trailing_comma in any::<bool>(),
    ) {
        let names: Vec<String> = entries
            .iter()
            .map(|(name, _, _)| name.clone())
            .collect();
        let manifest = render_member_list(&entries, true, has_trailing_comma);

        prop_assert_eq!(
            workspace_members(&manifest),
            Ok(names),
            "the parser must recover every generated member in order"
        );
    }

    /// An unquoted member is an error, whatever else the list contains.
    #[test]
    fn generated_member_lists_reject_unquoted_entries(entries in member_entries()) {
        let mut manifest = render_member_list(&entries, true, true);
        let first = entries
            .first()
            .expect("the generator emits at least one entry");
        let quoted = format!("\"{}\"", first.0);
        manifest = manifest.replacen(&quoted, &first.0, 1);

        prop_assert!(
            workspace_members(&manifest).is_err(),
            "an unquoted member must fail the parse; manifest was {manifest:?}"
        );
    }

    /// A list without its closing bracket is an error, not a partial success.
    #[test]
    fn generated_member_lists_reject_an_unterminated_list(entries in member_entries()) {
        let manifest = render_member_list(&entries, false, true);

        prop_assert!(
            workspace_members(&manifest).is_err(),
            "an unterminated member list must fail the parse; manifest was {manifest:?}"
        );
    }
}
