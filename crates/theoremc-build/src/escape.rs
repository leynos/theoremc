//! Safe rendering of paths and diagnostics for generated Rust and Cargo text.

use std::fmt::Write as _;

/// Escapes one path as the body of a Rust string literal.
///
/// Control and bidirectional formatting characters cannot remain raw in Rust
/// source because they can change source meaning or violate rustc's literal
/// lint.
pub(crate) fn esc(value: &str) -> String {
    let mut output = String::new();
    for character in value.chars() {
        match character {
            '\\' => output.push_str("\\\\"),
            '"' => output.push_str("\\\""),
            '\n' => output.push_str("\\n"),
            '\r' => output.push_str("\\r"),
            '\t' => output.push_str("\\t"),
            c if c.is_ascii_control() => {
                let _formatted = write!(output, "\\x{:02X}", u32::from(c));
            }
            c if c.is_control() || is_bidi_format(c) => {
                let _formatted = write!(output, "\\u{{{:X}}}", u32::from(c));
            }
            c => output.push(c),
        }
    }
    output
}

/// Escapes controls and trailing whitespace so diagnostics stay on one line.
pub(crate) fn sanitize(value: &str) -> String {
    let mut output = String::new();
    let trailing_start = value.trim_end_matches(char::is_whitespace).len();
    for (index, c) in value.char_indices() {
        if c.is_control() || index >= trailing_start {
            let _formatted = write!(output, "\\u{{{:X}}}", u32::from(c));
        } else {
            output.push(c);
        }
    }
    output
}

/// Tests whether Cargo can represent the path in one exact rerun directive.
pub(crate) fn representable(path: &str) -> bool {
    !path
        .chars()
        .any(|character| matches!(character, '\n' | '\r'))
        && !path.chars().last().is_some_and(char::is_whitespace)
}

/// Returns whether a character has the Unicode bidirectional formatting role.
const fn is_bidi_format(character: char) -> bool {
    matches!(character as u32, 0x202A..=0x202E | 0x2066..=0x2069)
}

#[cfg(test)]
mod tests {
    //! Exhaustive Unicode checks for Rust literal and directive message escaping.

    use super::{esc, representable, sanitize};

    #[test]
    fn rust_literal_escape_round_trips_every_unicode_scalar() {
        let mut block = String::new();
        let mut blocks = 0;
        let mut count = 0;
        for codepoint in 0..=0x10_FFFF {
            if let Some(character) = char::from_u32(codepoint) {
                block.push(character);
                count += 1;
            }
            if count == 4096 {
                assert_literal_round_trip(&block);
                block.clear();
                count = 0;
                blocks += 1;
            }
        }
        if !block.is_empty() {
            assert_literal_round_trip(&block);
            blocks += 1;
        }
        assert_eq!(blocks, 272, "the complete scalar domain uses 272 blocks");
    }

    /// Parses and evaluates an escaped literal independently with `syn`.
    fn assert_literal_round_trip(input: &str) {
        let escaped = esc(input);
        assert!(
            !escaped.chars().any(is_bidi),
            "escaped Rust literal must contain no raw bidi format characters"
        );
        let literal: syn::LitStr = syn::parse_str(&format!("\"{escaped}\""))
            .expect("escaped output must parse as a Rust string literal");
        assert_eq!(
            literal.value(),
            input,
            "escaped Rust literal must preserve every Unicode scalar"
        );
    }

    /// Identifies the bidi controls whose raw appearance can reorder source text.
    fn is_bidi(character: char) -> bool {
        matches!(character as u32, 0x202A..=0x202E | 0x2066..=0x2069)
    }

    #[test]
    fn named_ascii_escapes_remain_stable() {
        assert_eq!(
            esc("\\\"\n\r\t\0\x1f"),
            "\\\\\\\"\\n\\r\\t\\x00\\x1F",
            "ASCII spellings are stable"
        );
    }

    #[test]
    fn directives_reject_line_break_and_trailing_unicode_space() {
        for scalar in 0..=0x10_FFFF {
            let Some(character) = char::from_u32(scalar) else {
                continue;
            };
            let value = format!("theorems/d{character}");
            let expected = !matches!(character, '\n' | '\r') && !character.is_whitespace();
            assert_eq!(
                representable(&value),
                expected,
                "representability classification is exact"
            );

            for message in [format!("m{character}"), format!("m{character} ")] {
                let escaped = sanitize(&message);
                assert!(
                    !escaped.contains('\n'),
                    "sanitized output must not contain line feed"
                );
                assert!(
                    !escaped.contains('\r'),
                    "sanitized output must not contain carriage return"
                );
                assert!(
                    !escaped.chars().last().is_some_and(char::is_whitespace),
                    "sanitized output must not end in whitespace"
                );
            }
        }
    }
}
