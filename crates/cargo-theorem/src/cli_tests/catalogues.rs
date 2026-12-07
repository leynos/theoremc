//! Contracts for the Fluent message catalogues shipped beside the CLI.
//!
//! The binary does not load these catalogues yet, so nothing but these tests
//! holds them to the command definitions. Each test loads the files from
//! `locales/` through the real `OrthoConfig` Fluent localizer.
//! `docs/translators-guide.md` explains what a failure of each test means.

#[path = "catalogue_support.rs"]
mod support;

use std::collections::{BTreeMap, BTreeSet};
use std::sync::OnceLock;

use anyhow::{Result, ensure};
use clap::CommandFactory;
use ortho_config::{LocalizationArgs, LocalizeCmd, Localizer};
use regex::Regex;
use rstest::{fixture, rstest};
use support::{
    CATALOGUE_BASE, Catalogue, compiled_text, load_catalogues, open_locales, shipped_tags,
};

use super::CargoEntry;

/// The locale whose catalogue defines the key set.
const SOURCE_TAG: &str = "en-US";

/// Every locale that must have a catalogue, in tag order.
///
/// This list is deliberately independent of the directories on disk: a test
/// that only read the directories back could not notice a locale added or
/// dropped by accident.
const EXPECTED_LOCALE_TAGS: &[&str] = &[
    "ar", "cs", "cy", "da", "de", "el", "en-GB", "en-US", "es-419", "es-ES", "fa", "fi", "fr",
    "gd", "he", "hi", "hu", "id", "it", "ja", "ko", "nb", "nl", "pl", "pt-BR", "pt-PT", "ro", "ru",
    "sv", "th", "tr", "uk", "vi", "zh-Hans", "zh-Hant",
];

/// Locales written in English, whose text may equal the source.
const ENGLISH_TAGS: &[&str] = &["en-GB", "en-US"];

/// Locales written right to left.
const RIGHT_TO_LEFT_TAGS: &[&str] = &["ar", "fa", "he"];

/// Parser errors the source catalogue translates, which no command defines.
const PARSER_ERROR_KEYS: &[&str] = &[
    "clap-error-invalid-value",
    "clap-error-missing-argument",
    "clap-error-missing-subcommand",
    "clap-error-unknown-argument",
];

/// Spellings by which the `en-US` catalogue differs from the compiled help.
///
/// The compiled help comes from Rust comments, which follow the repository's
/// en-GB-oxendict rule; the source catalogue uses United States spelling.
const OXFORD_TO_US_SPELLINGS: &[(&str, &str)] = &[("colour", "color")];

/// Bidirectional control characters, which no catalogue may contain.
const BIDI_CONTROLS: &[char] = &[
    '\u{061C}', '\u{200E}', '\u{200F}', '\u{202A}', '\u{202B}', '\u{202C}', '\u{202D}', '\u{202E}',
    '\u{2066}', '\u{2067}', '\u{2068}', '\u{2069}',
];

/// Every expected catalogue, parsed, by locale tag.
#[fixture]
fn catalogues() -> Result<BTreeMap<String, Catalogue>> {
    load_catalogues(EXPECTED_LOCALE_TAGS)
}

/// Fetch one catalogue from the fixture.
fn catalogue<'catalogues>(
    catalogues: &'catalogues BTreeMap<String, Catalogue>,
    tag: &str,
) -> Result<&'catalogues Catalogue> {
    catalogues
        .get(tag)
        .ok_or_else(|| anyhow::anyhow!("the {tag} catalogue is missing from the fixture"))
}

/// Whether `key` names a command summary or option help message.
fn is_help_key(key: &str) -> bool {
    key.starts_with(CATALOGUE_BASE)
}

/// Matches one Unicode `General_Category` Letter.
static LETTER: OnceLock<Option<Regex>> = OnceLock::new();

/// Whether `character` is a Unicode `General_Category` Letter.
fn is_letter(character: char) -> bool {
    LETTER
        .get_or_init(|| Regex::new(r"^\p{L}$").ok())
        .as_ref()
        .is_some_and(|pattern| pattern.is_match(&character.to_string()))
}

/// Whether `character` is a letter of the script used by `tag`.
fn is_letter_of_locale_script(tag: &str, character: char) -> bool {
    if !is_letter(character) {
        return false;
    }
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

/// Whether a message opens with a letter of the script used by `tag`.
fn opens_with_letter_of_locale_script(tag: &str, shape: &support::MessageShape) -> bool {
    shape.opens_with_text
        && shape
            .text
            .chars()
            .next()
            .is_some_and(|character| is_letter_of_locale_script(tag, character))
}

#[test]
fn shipped_locale_directories_match_the_expected_tags() -> Result<()> {
    let shipped = shipped_tags(&open_locales()?)?;
    let expected = EXPECTED_LOCALE_TAGS
        .iter()
        .map(|tag| (*tag).to_owned())
        .collect::<BTreeSet<_>>();
    ensure!(
        shipped == expected,
        "locale directories differ from EXPECTED_LOCALE_TAGS: {shipped:?} vs {expected:?}"
    );
    Ok(())
}

#[rstest]
fn every_catalogue_loads_through_the_fluent_localizer(
    catalogues: Result<BTreeMap<String, Catalogue>>,
) -> Result<()> {
    for (tag, loaded) in &catalogues? {
        ensure!(
            !loaded.messages.is_empty(),
            "the {tag} catalogue defines no messages"
        );
        for key in loaded.messages.keys().filter(|key| is_help_key(key)) {
            ensure!(
                loaded.localizer.lookup(key, None).is_some(),
                "the {tag} localizer cannot resolve {key}"
            );
        }
    }
    Ok(())
}

#[rstest]
fn every_catalogue_matches_the_source_keys_and_variables(
    catalogues: Result<BTreeMap<String, Catalogue>>,
) -> Result<()> {
    let loaded = catalogues?;
    let source = catalogue(&loaded, SOURCE_TAG)?;
    for (tag, translated) in &loaded {
        let source_keys = source.messages.keys().collect::<Vec<_>>();
        let translated_keys = translated.messages.keys().collect::<Vec<_>>();
        ensure!(
            source_keys == translated_keys,
            "the {tag} keys differ from {SOURCE_TAG}: {translated_keys:?} vs {source_keys:?}"
        );
        for (key, shape) in &translated.messages {
            let expected = source.messages.get(key).map(|message| &message.variables);
            ensure!(
                expected == Some(&shape.variables),
                "{tag} {key} interpolates {:?}, but {SOURCE_TAG} has {expected:?}",
                shape.variables
            );
        }
    }
    Ok(())
}

#[rstest]
fn source_catalogue_covers_every_stock_help_message(
    catalogues: Result<BTreeMap<String, Catalogue>>,
) -> Result<()> {
    let loaded = catalogues?;
    let source = catalogue(&loaded, SOURCE_TAG)?;
    let catalogue_keys = source.messages.keys().cloned().collect::<BTreeSet<_>>();
    let expected_keys = compiled_text(&CargoEntry::command())
        .into_keys()
        .chain(PARSER_ERROR_KEYS.iter().map(|key| (*key).to_owned()))
        .collect::<BTreeSet<_>>();
    ensure!(
        catalogue_keys == expected_keys,
        "the {SOURCE_TAG} keys differ from the command definitions: missing {:?}, orphaned {:?}",
        expected_keys
            .difference(&catalogue_keys)
            .collect::<Vec<_>>(),
        catalogue_keys
            .difference(&expected_keys)
            .collect::<Vec<_>>()
    );
    Ok(())
}

#[rstest]
#[case::united_kingdom("en-GB", &[])]
#[case::united_states("en-US", OXFORD_TO_US_SPELLINGS)]
fn english_catalogues_agree_with_the_compiled_help(
    catalogues: Result<BTreeMap<String, Catalogue>>,
    #[case] tag: &str,
    #[case] spellings: &[(&str, &str)],
) -> Result<()> {
    let loaded = catalogues?;
    let english = catalogue(&loaded, tag)?;
    for (key, compiled) in compiled_text(&CargoEntry::command()) {
        let expected = spellings.iter().fold(compiled, |text, (oxford, american)| {
            text.replace(oxford, american)
        });
        let actual = english.messages.get(&key).map(|shape| shape.text.as_str());
        ensure!(
            actual == Some(expected.as_str()),
            "{tag} {key} is {actual:?}, but the compiled help says {expected:?}"
        );
    }
    Ok(())
}

#[rstest]
fn translations_preserve_backtick_literals(
    catalogues: Result<BTreeMap<String, Catalogue>>,
) -> Result<()> {
    let loaded = catalogues?;
    let source = catalogue(&loaded, SOURCE_TAG)?;
    for (tag, translated) in &loaded {
        for (key, shape) in &source.messages {
            let expected = shape.backtick_literals();
            let actual = translated
                .messages
                .get(key)
                .map(support::MessageShape::backtick_literals);
            ensure!(
                actual.as_ref() == Some(&expected),
                "{tag} {key} has the literals {actual:?}, but {SOURCE_TAG} has {expected:?}"
            );
        }
    }
    Ok(())
}

#[rstest]
fn translated_catalogues_are_not_copies_of_the_source(
    catalogues: Result<BTreeMap<String, Catalogue>>,
) -> Result<()> {
    let loaded = catalogues?;
    let source = catalogue(&loaded, SOURCE_TAG)?;
    let translated_tags = loaded
        .keys()
        .filter(|tag| !ENGLISH_TAGS.contains(&tag.as_str()));
    for tag in translated_tags {
        let translated = catalogue(&loaded, tag)?;
        for (key, shape) in source.messages.iter().filter(|(key, _)| is_help_key(key)) {
            ensure!(
                translated.messages.get(key) != Some(shape),
                "{tag} {key} still carries the {SOURCE_TAG} text"
            );
        }
    }
    Ok(())
}

#[rstest]
fn right_to_left_catalogues_state_their_direction_in_text(
    catalogues: Result<BTreeMap<String, Catalogue>>,
) -> Result<()> {
    let loaded = catalogues?;
    for (tag, any_locale) in &loaded {
        ensure!(
            !any_locale.raw.contains(BIDI_CONTROLS),
            "the {tag} catalogue contains a bidirectional control character"
        );
    }
    for tag in RIGHT_TO_LEFT_TAGS {
        for (key, shape) in &catalogue(&loaded, tag)?.messages {
            let opens_right_to_left = opens_with_letter_of_locale_script(tag, shape);
            ensure!(
                opens_right_to_left,
                "{tag} {key} must begin with a letter of its own script"
            );
        }
    }
    Ok(())
}

#[rstest]
#[case::arabic_extended_a("ar", '\u{08BB}', true)]
#[case::persian_extended_a("fa", '\u{08BB}', true)]
#[case::arabic_fatha("ar", '\u{064E}', false)]
#[case::arabic_mark("fa", '\u{08D4}', false)]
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

#[test]
fn right_to_left_check_rejects_a_leading_combining_mark() {
    let shape = support::MessageShape {
        text: "\u{064E}سياسة".to_owned(),
        opens_with_text: true,
        ..support::MessageShape::default()
    };
    assert!(
        !opens_with_letter_of_locale_script("ar", &shape),
        "an Arabic value must not open with a combining mark"
    );
}

#[rstest]
#[case::right_to_left("ar")]
#[case::celtic("cy")]
#[case::han("zh-Hant")]
fn localized_command_uses_catalogue_text(
    catalogues: Result<BTreeMap<String, Catalogue>>,
    #[case] tag: &str,
) -> Result<()> {
    let loaded = catalogues?;
    let translated = catalogue(&loaded, tag)?;
    let command = CargoEntry::command()
        .with_base(CATALOGUE_BASE)
        .localize(&translated.localizer);
    let rendered = compiled_text(&command);
    ensure!(
        !rendered.is_empty(),
        "the command tree carries no help text"
    );
    for (key, text) in rendered {
        let expected = translated
            .messages
            .get(&key)
            .map(|shape| shape.text.as_str());
        ensure!(
            expected == Some(text.as_str()),
            "{tag} {key} rendered {text:?}, but the catalogue says {expected:?}"
        );
    }
    Ok(())
}

#[rstest]
fn parser_errors_interpolate_their_arguments(
    catalogues: Result<BTreeMap<String, Catalogue>>,
) -> Result<()> {
    let values = [
        ("argument", "--bogus"),
        ("value", "seven"),
        ("valid_subcommands", "context"),
    ];
    let arguments = values
        .iter()
        .map(|(name, value)| (*name, (*value).into()))
        .collect::<LocalizationArgs<'_>>();
    for (tag, loaded) in &catalogues? {
        for key in PARSER_ERROR_KEYS {
            let rendered = loaded.localizer.lookup(key, Some(&arguments));
            let shape = loaded.messages.get(*key);
            let is_complete = rendered.as_ref().zip(shape).is_some_and(|(text, message)| {
                values
                    .iter()
                    .filter(|(name, _)| message.variables.contains(*name))
                    .all(|(_, value)| text.contains(value))
            });
            ensure!(
                is_complete,
                "{tag} {key} rendered {rendered:?} without its arguments"
            );
        }
    }
    Ok(())
}
