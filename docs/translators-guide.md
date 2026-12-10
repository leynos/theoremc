# Translator's guide

This guide explains how theoremc's user-facing messages are stored, how a
translator adds or updates a locale, and which checks a catalogue must pass. It
owns the locale registry, the catalogue mechanics, and the fallback policy.
Voice, tone, and writing mechanics belong to the
[localization style guide](localization-styleguide.md); terminology and
per-locale register belong to the
[localization glossary](localization-glossary.md). Read both before translating.

Statements in this guide are one of three kinds, and each is labelled where the
distinction matters:

- **Observed behaviour** is what the code and tests do today.
- **Approved policy** is a rule this repository enforces or has accepted.
- **Open decision** is something not yet decided; nothing in the catalogues
  may depend on it.

## 1. Introduction

theoremc uses [Project Fluent](https://projectfluent.org/) for localization.
The command-line interface (CLI), `cargo theorem`, reaches Fluent through
OrthoConfig's `ortho_l10n` runtime, which the `ortho_config` crate re-exports.
The libraries follow a different contract: under
[ADR 0002](adrs/adr-0002-library-first-internationalization-and-localization-with-fluent.md)
they receive an injected localizer and never negotiate a locale themselves.

`en-US` is the source locale. Its catalogue defines the key set that every
other catalogue must match.

### What is localized today

Observed behaviour, at the revision that introduced this guide:

- The catalogues cover the command descriptions and option help of
  `cargo theorem`, and four command-line parser errors.
- `cargo theorem` does not load them yet. `run_with_sources_and_io` in
  `crates/cargo-theorem/src/cli.rs` builds a `NoOpLocalizer`, so every user
  sees the English text compiled into the binary, whatever locale is requested.
- The `--locale` option, the `THEOREMC_LOCALE` environment variable, and the
  `locale` configuration key are parsed and merged into `ResolvedSettings` in
  `crates/cargo-theorem/src/config/mod.rs`, but no code reads the merged value
  to choose a catalogue.
- Tests load every catalogue through the real Fluent runtime, so the
  catalogues are known to parse, to match the source keys, and to resolve
  through the same identifiers the command-line parser looks up.

The catalogues are therefore prepared ahead of the runtime wiring. The
[`cargo theorem` CLI design](cargo-theorem-cli-design.md) records translated
catalogues and locale negotiation as a later slice, and [roadmap](roadmap.md)
step 8 owns localized diagnostics for the libraries.

### What is not localized

- Application diagnostics. A `Diagnostic` in
  `crates/cargo-theorem/src/diagnostic.rs` carries a stable code, structured
  arguments, and an English `message_fallback`. No Fluent identifier is
  assigned to a diagnostic code yet, so the catalogues hold no diagnostic text.
- Library errors from `theoremc-core`, which are English `Display` strings.
- Compile-time diagnostics from the `theorem_file!` macro. ADR 0002 keeps
  these English and deterministic by decision.
- Clap's own headings and automatic entries, such as `Usage:`, `Options:`,
  and the descriptions of `--help` and `--version`. The OrthoConfig localizer
  does not look these up.
- Value names such as `<WHEN>` and `<PATH>`. The localizer looks up a
  `value_name` identifier for each option that takes a value, but the source
  catalogue deliberately defines none, so usage lines keep one spelling in
  every locale.
- Long descriptions, usage overrides, version text, and after-help text. The
  localizer looks up identifiers ending `-long_about`, `-long_help`, `-usage`,
  `-version`, `-long_version`, `-after_help`, and `-after_long_help`. The
  commands define no such text, so the source catalogue defines no such keys.
- Machine-readable output. See the style guide's
  [machine-readable output](localization-styleguide.md#machine-readable-output)
  section.

### Shipped locales

| Script family | Tags                                                                                                                                                        |
| ------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Latin         | `cs`, `cy`, `da`, `de`, `en-GB`, `en-US`, `es-419`, `es-ES`, `fi`, `fr`, `gd`, `hu`, `id`, `it`, `nb`, `nl`, `pl`, `pt-BR`, `pt-PT`, `ro`, `sv`, `tr`, `vi` |
| Cyrillic      | `ru`, `uk`                                                                                                                                                  |
| Greek         | `el`                                                                                                                                                        |
| Right-to-left | `ar`, `fa`, `he`                                                                                                                                            |
| Indic         | `hi`                                                                                                                                                        |
| Thai          | `th`                                                                                                                                                        |
| CJK           | `ja`, `ko`, `zh-Hans`, `zh-Hant`                                                                                                                            |

_Table 1: Locales with a catalogue in the repository, by script family._

"Shipped" here means that a catalogue exists and passes the catalogue tests. It
does not mean that a native speaker has reviewed the text. The glossary records
the review status of each locale.

## 2. The locale registry

Observed behaviour: the registry is the set of directories under
`crates/cargo-theorem/locales/`. Each directory is named with a Best Current
Practice 47 (BCP 47) tag and holds one `messages.ftl` file.

One place names the list independently, on purpose. `EXPECTED_LOCALE_TAGS` in
`crates/cargo-theorem/src/cli_tests/catalogues.rs` is a test oracle: a test
that only read the directories back could never notice a locale added or
dropped by accident. The `shipped_locale_directories_match_the_expected_tags`
test fails when the two disagree.

Adding a locale means creating its directory and adding its tag to
`EXPECTED_LOCALE_TAGS`, in tag order. No other list exists. Do not add one
without recording it here.

### Fallback policy

Open decision. No locale negotiation exists, so no fallback policy is
implemented, and this guide does not invent one. Three questions must be
answered when the runtime is wired:

- How a requested tag with no catalogue of its own resolves. Several
  languages ship two catalogues (`en`, `es`, `pt`, and `zh`), so "the only
  catalogue for the language" is not a sufficient rule. `es-419` is not a
  synonym for `es-ES`, `pt-BR` is not a synonym for `pt-PT`, and `zh-Hans` is
  not a synonym for `zh-Hant`.
- What renders when a catalogue lacks a message. The catalogue tests keep
  every catalogue complete, so this matters only for a locale mid-update.
- Whether the locale is resolved once or twice. Help and usage errors render
  before configuration files are read, so a `locale` key in `theoremc.toml`
  cannot affect them.

One layer of fallback is observed today, inside OrthoConfig. When a localizer
returns no text for an identifier, the command keeps the English text compiled
into the binary. That is what every user sees while `NoOpLocalizer` is in place.

## 3. File structure

```plaintext
crates/cargo-theorem/locales/
├── ar/
│   └── messages.ftl
├── cs/
│   └── messages.ftl
├── …
└── zh-Hant/
    └── messages.ftl
```

Each locale has a single `messages.ftl` file holding every message. Translators
edit these files directly; nothing generates them and nothing is generated from
them.

The directory layout is the one `cargo orthohelp` discovers, so the same files
can feed generated documentation without being moved.

### Fluent Translation List (FTL) format

```ftl
# Comment explaining the message context.
cargo-theorem-theorem-args-quiet-help = Suppress non-essential human-readable output

# A message with a variable.
clap-error-unknown-argument = Unknown argument: { $argument }
```

- An identifier, an equals sign, and a value make a message.
- A line starting with `#` is a comment. Comments stay in English in every
  catalogue, so a reviewer can compare any two catalogues section by section.
- `{ $argument }` is a placeable holding a variable. See section 5.
- The catalogues use no attributes, terms, or select expressions today. They
  are valid Fluent and may be introduced when a message needs them.

## 4. Message key conventions

Translators never choose or rename a key. Every key is derived by code.

| Family          | Shape                                 | Example                                 | Purpose                            |
| --------------- | ------------------------------------- | --------------------------------------- | ---------------------------------- |
| Command summary | `<command path>-about`                | `cargo-theorem-theorem-context-about`   | One-line description of a command  |
| Option help     | `<command path>-args-<argument>-help` | `cargo-theorem-theorem-args-quiet-help` | Description of one option          |
| Parser error    | `clap-error-<kind>`                   | `clap-error-unknown-argument`           | First line of a command-line error |

_Table 2: Message key families in the source catalogue._

The command path starts at the base `cargo-theorem`, which `cli.rs` passes to
`LocalizeCmd::with_base`, and adds one segment per subcommand. `ortho_l10n`'s
`message_id_for` lower-cases each segment and joins them with hyphens.

`<argument>` is the argument's identifier in the Rust source, not the option
the user types. The option `--no-input` therefore has the key segment
`no_input`, and `--config` has `config_path`.

The `source_catalogue_covers_every_stock_help_message` test walks the real
command tree and fails when the source catalogue lacks a key for a command or
option, or holds a key that no command or option would look up.

## 5. Variable usage

Only the parser errors take variables.

| Message                         | Variables             | Meaning                                       |
| ------------------------------- | --------------------- | --------------------------------------------- |
| `clap-error-missing-argument`   | `$argument`           | The argument that was required                |
| `clap-error-unknown-argument`   | `$argument`           | The argument as the user typed it             |
| `clap-error-invalid-value`      | `$argument`, `$value` | The argument and the rejected value           |
| `clap-error-missing-subcommand` | `$valid_subcommands`  | The available subcommands, joined with commas |

_Table 3: Variables in the source catalogue._

Observed behaviour: OrthoConfig passes every one of these as a string. They are
option names, user input, and command names, so they are opaque: the program
formats them, and a translation never changes them. `$valid_subcommands`
arrives already joined with a comma and a space, whatever the locale.

A translation may move a placeable anywhere in the sentence. It must use
exactly the set of variables its source message uses. The
`every_catalogue_matches_the_source_keys_and_variables` test compares the sets
by parsing each message, so a dropped `{ $value }` or a stray `{ $name }` fails.

## 6. Plural forms

No message in the catalogue counts anything, so no catalogue uses a plural
select expression.

Before the first plural message is added, three things must be established, and
none is established today:

- That the call site passes a number. Every variable currently reaching the
  localizer is a string, and Fluent selects a plural category only for a
  numeric value. A string falls through to the default variant.
- Which categories each locale needs. `Cargo.lock` pins the plural engine,
  `intl_pluralrules`, at version 7.0.2; its categories can lag the current
  [Common Locale Data Repository (CLDR) plural rules](https://cldr.unicode.org/index/cldr-spec/plural-rules).
- A test that renders representative values, including zero, in every locale.

Do not copy a category list from another project into this guide or into a
catalogue.

## 7. Adding or updating a locale

### Adding a locale

Run every command from the repository root.

1. Read the [style guide](localization-styleguide.md) and the source
   terminology in the [glossary](localization-glossary.md).
2. Create the catalogue from the source. The copy is a scaffold, not a
   translation, and a test rejects a catalogue that still carries the English
   values.

   ```sh
   mkdir -p crates/cargo-theorem/locales/is
   cp crates/cargo-theorem/locales/en-US/messages.ftl crates/cargo-theorem/locales/is/messages.ftl
   ```

3. Translate each value. Keep every key, every comment, every placeable, and
   every literal in backticks.
4. Add the tag to `EXPECTED_LOCALE_TAGS` in
   `crates/cargo-theorem/src/cli_tests/catalogues.rs`, in tag order. If the
   locale is written right to left, add it to `RIGHT_TO_LEFT_TAGS` there and
   add a matching script arm to `in_locale_script_range` in
   `crates/cargo-theorem/src/cli_tests/catalogue_scripts.rs`; without the arm
   the right-to-left test rejects every value. If it is an English variant
   other than `en-GB`, also add it to `ENGLISH_TAGS` and add a case to
   `english_catalogues_agree_with_the_compiled_help` for its spelling
   convention; otherwise a valid English catalogue fails the copy check.
5. Unless the locale is `en-GB`, add the catalogue's exact path to the
   `[files] exclude` list in `typos.local.toml`, so `make spelling` does not
   scan its translated text as English.
6. Add a section for the locale to the glossary: register notes, loan-word
   notes, hazards, and the terminology table. State its review status.
7. Add the tag to Table 1 in this guide.
8. Run the gates in section 10.

A tag need not introduce a new language. It may be a region or script variant
of a language that already has a catalogue; record in the glossary how the two
differ.

### Updating a locale

When the source catalogue gains, loses, or rewords a message, change every
catalogue in the same commit. The key-parity test catches a key or variable
change, but it cannot detect a reworded value, so rewording also needs a manual
review of every translation. When a command summary or option help is reworded,
reword the matching Rust comment in the command definitions in the same commit,
so the compiled help and the English catalogues stay aligned;
`english_catalogues_agree_with_the_compiled_help` fails otherwise. Parser-error
messages have no command comment and need no such change. When a glossary term
changes, search the locale's catalogue for the old form and update each use;
the glossary's maintenance section describes the approval.

Do not register a locale twice, and do not edit `en-US` to make a translation
easier.

## 8. Right-to-left locales

Arabic (`ar`), Persian (`fa`), and Hebrew (`he`) are written right to left.
Three separate mechanisms are involved, and only the first two are settled.

- **Interpolation isolation.** Observed behaviour: Fluent wraps each
  interpolated value in U+2068 FIRST STRONG ISOLATE and U+2069 POP DIRECTIONAL
  ISOLATE unless the localizer is built with `with_use_isolating(false)`. A
  translator never types these characters.
- **Catalogue content.** Approved policy, enforced by the
  `right_to_left_catalogues_state_their_direction_in_text` test: every value in
  a right-to-left catalogue begins with a letter of that script, and no
  catalogue in any locale contains a bidirectional control character (U+061C,
  U+200E, U+200F, U+202A to U+202E, or U+2066 to U+2069). A value that would
  start with a Latin name, a backtick, or a placeable is reworded so that a
  word of the target language comes first.
- **Paragraph direction in the terminal.** Open decision. Clap lays help out
  in indented columns and theoremc has no renderer policy for right-to-left
  paragraphs. Whether the first-letter rule is sufficient, or a direction mark
  is needed, must be settled by rendering real output once the runtime is
  wired. Until then, do not add direction marks.

These rules concern terminal text only. They say nothing about HTML or any
other channel.

## 9. Quality checklist

Technical checks, all of which a test enforces:

- [ ] Every key in `en-US/messages.ftl` is present, and no other key is.
- [ ] Every message uses the same variables as its source.
- [ ] Every literal in backticks in a source value appears unchanged.
- [ ] A translated catalogue shares no help or summary value with the source.
- [ ] A right-to-left catalogue follows section 8.
- [ ] The tag is in `EXPECTED_LOCALE_TAGS`.

Linguistic checks, which no test can perform:

- [ ] Terminology follows the locale's glossary section.
- [ ] One address form is used throughout.
- [ ] The style guide's
      [quality checklist](localization-styleguide.md#quality-checklist) passes.
- [ ] The glossary states who reviewed the locale, or that nobody has.

A passing test suite does not show that a translation reads naturally, and a
fluent translation does not show that the software preserves its variables.
Both reviews are needed.

## 10. Validation during build and Continuous Integration (CI)

Observed behaviour: nothing validates a catalogue at compile time, and no
catalogue is embedded in the binary. Validation is a set of unit tests in the
`cargo-theorem` crate, which `make test` runs locally and in CI.

```sh
make check-fmt
make lint
make test
make markdownlint
make spelling
```

`make spelling` scans the `en-GB` catalogue with the en-GB-oxendict dictionary.
The other catalogues are excluded by explicit paths in `typos.local.toml`,
because foreign text and the source's United States spelling would otherwise be
corrected as English; the catalogue tests still check all 35 locales. The
glossary quotes translated terms and non-Oxford examples as backticked
literals, and Markdown-only patterns mask those exact literals. Add a narrow
pattern for any other foreign word; never edit the generated `typos.toml`.

Known gaps, none of which is repaired by this guide:

- No check that the binary can load a catalogue at run time, because it does
  not load one.
- No check of rendered help layout in any locale.
- No check that an identifier or option value inside prose is left
  untranslated, beyond the backtick rule.

## 11. Testing translations

The catalogue contracts live in
`crates/cargo-theorem/src/cli_tests/catalogues.rs`; the script classifier and
its property tests live in
`crates/cargo-theorem/src/cli_tests/catalogue_scripts.rs`.

| Test                                                     | What a failure means                                                |
| -------------------------------------------------------- | ------------------------------------------------------------------- |
| `shipped_locale_directories_match_the_expected_tags`     | A locale directory was added or removed without updating the oracle |
| `every_catalogue_loads_through_the_fluent_localizer`     | A catalogue is not valid Fluent, or its tag is not a valid locale   |
| `every_catalogue_matches_the_source_keys_and_variables`  | A key is missing or extra, or a message uses different variables    |
| `source_catalogue_covers_every_stock_help_message`       | The source catalogue and the command definitions have drifted apart |
| `english_catalogues_agree_with_the_compiled_help`        | An English catalogue no longer says what the compiled help says     |
| `translations_preserve_backtick_literals`                | A literal such as `auto` was translated, respaced, or dropped       |
| `translated_catalogues_are_not_copies_of_the_source`     | A catalogue still carries English values                            |
| `right_to_left_catalogues_state_their_direction_in_text` | A value breaks the rules in section 8                               |
| `localized_command_uses_catalogue_text`                  | The identifiers in a catalogue are not the ones the parser looks up |
| `parser_errors_interpolate_their_arguments`              | A parser error lost a variable when rendered                        |

_Table 4: Catalogue tests and the meaning of a failure._

Run them alone while translating:

```sh
cargo nextest run -p cargo-theorem catalogues
```

No test exercises `cargo theorem --locale <tag> --help`, because that command
does not yet change language.

## 12. Resources

- [Project Fluent](https://projectfluent.org/) and its
  [syntax guide](https://projectfluent.org/fluent/guide/).
- [Fluent selectors](https://projectfluent.org/fluent/guide/selectors.html),
  for the difference between string and numeric selectors.
- [Unicode isolation in Fluent](https://github.com/projectfluent/fluent.js/wiki/Unicode-Isolation).
- [CLDR plural rules](https://cldr.unicode.org/index/cldr-spec/plural-rules).
- [OrthoConfig user's guide](ortho-config/users-guide.md#localize-help-and-parse-failures-together),
  for the localizer the CLI uses.
- [ADR 0002](adrs/adr-0002-library-first-internationalization-and-localization-with-fluent.md),
  for the library localization contract.
- [Microsoft localization style guides](https://learn.microsoft.com/en-us/globalization/reference/microsoft-style-guides),
  the reference corpus for per-locale register.
- [Netsuke's translator guide](https://github.com/leynos/netsuke/blob/95267a9aed2477717c9ef8bc941ea131744f50f3/docs/translators-guide.md),
  the worked example this document set follows. Its registry, fallback rules,
  and direction marks describe Netsuke, not theoremc.
