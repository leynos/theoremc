//! Script classification for the right-to-left catalogue contracts.
//!
//! A value must open with a letter of its own script, which is stricter than
//! asking whether the character is alphabetic: the Alphabetic property also
//! accepts combining marks such as U+064E ARABIC FATHA. These helpers answer
//! that question, and the unit and property tests below pin their behaviour.
//! `catalogues.rs` applies them to the shipped messages.

use std::sync::OnceLock;

use proptest::prelude::*;
use regex::Regex;
use rstest::rstest;

/// Matches one Unicode `General_Category` Letter.
static LETTER: OnceLock<Regex> = OnceLock::new();

/// Whether `character` is a Unicode `General_Category` Letter.
fn is_letter(character: char) -> bool {
    LETTER
        .get_or_init(|| Regex::new(r"^\p{L}$").expect("the Letter pattern must compile"))
        .is_match(&character.to_string())
}

/// Whether `character` is in a script range used by `tag`.
fn in_locale_script_range(tag: &str, character: char) -> bool {
    match tag {
        "ar" | "fa" => matches!(
            character,
            '\u{0600}'..='\u{06FF}'
                | '\u{0750}'..='\u{077F}'
                | '\u{08A0}'..='\u{08FF}'
                | '\u{FB50}'..='\u{FDFF}'
                | '\u{FE70}'..='\u{FEFF}'
        ),
        "he" => matches!(character, '\u{0590}'..='\u{05FF}' | '\u{FB1D}'..='\u{FB4F}'),
        _ => false,
    }
}

/// Whether `character` is a letter of the script used by `tag`.
pub(super) fn is_letter_of_locale_script(tag: &str, character: char) -> bool {
    is_letter(character) && in_locale_script_range(tag, character)
}

/// Matches one Unicode `General_Category` Mark.
static MARK: OnceLock<Regex> = OnceLock::new();

/// Whether `character` is a Unicode `General_Category` Mark.
fn is_mark(character: char) -> bool {
    MARK.get_or_init(|| Regex::new(r"^\p{M}$").expect("the Mark pattern must compile"))
        .is_match(&character.to_string())
}

/// A strategy selecting a character in a script range used by `tag`.
fn locale_script_character(tag: &str) -> BoxedStrategy<char> {
    let ranges: &[(char, char)] = match tag {
        "ar" | "fa" => &[
            ('\u{0600}', '\u{06FF}'),
            ('\u{0750}', '\u{077F}'),
            ('\u{08A0}', '\u{08FF}'),
            ('\u{FB50}', '\u{FDFF}'),
            ('\u{FE70}', '\u{FEFF}'),
        ],
        "he" => &[('\u{0590}', '\u{05FF}'), ('\u{FB1D}', '\u{FB4F}')],
        _ => &[],
    };
    proptest::sample::select(ranges.to_vec())
        .prop_flat_map(|(start, end)| proptest::char::range(start, end))
        .boxed()
}

#[rstest]
#[case::arabic_extended_a("ar", '\u{08BB}', true)]
#[case::persian_extended_a("fa", '\u{08BB}', true)]
#[case::arabic_fatha("ar", '\u{064E}', false)]
#[case::arabic_mark("fa", '\u{08D4}', false)]
#[case::arabic_curly_fatha("ar", '\u{08E4}', false)]
#[case::persian_curly_fatha("fa", '\u{08E4}', false)]
#[case::latin_letter_in_arabic("ar", 'a', false)]
#[case::hebrew_point("he", '\u{05B0}', false)]
#[case::arabic_letter("ar", 'س', true)]
#[case::hebrew_letter("he", 'א', true)]
fn locale_script_uses_general_category_letter(
    #[case] tag: &str,
    #[case] character: char,
    #[case] expected: bool,
) {
    assert_eq!(
        is_letter_of_locale_script(tag, character),
        expected,
        "{tag} U+{:04X} letter classification",
        u32::from(character)
    );
}

proptest! {
    #[test]
    fn combining_marks_are_never_accepted(character in any::<char>()) {
        if is_mark(character) {
            for tag in ["ar", "fa", "he"] {
                prop_assert!(
                    !is_letter_of_locale_script(tag, character),
                    "{} accepted combining mark U+{:04X}",
                    tag,
                    u32::from(character)
                );
            }
        }
    }

    #[test]
    fn script_range_characters_follow_the_letter_category(
        character in prop_oneof![
            locale_script_character("ar"),
            locale_script_character("fa"),
            locale_script_character("he"),
        ]
    ) {
        for tag in ["ar", "fa", "he"] {
            if in_locale_script_range(tag, character) {
                prop_assert_eq!(
                    is_letter_of_locale_script(tag, character),
                    is_letter(character),
                    "{} U+{:04X}",
                    tag,
                    u32::from(character)
                );
            }
        }
    }
}
