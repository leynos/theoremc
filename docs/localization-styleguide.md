# Localization style guide

This guide defines the house style for theoremc's user-facing text and explains
how that style carries into every locale. It is written for translators,
reviewers, and maintainers who write source messages. It covers the text of
`cargo theorem`: command summaries, option help, and command-line parser
errors. It will cover diagnostics, progress, and reports when those gain
catalogue entries.

Two companion documents own the rest. The
[localization glossary](localization-glossary.md) owns terminology and each
locale's register. The [translator's guide](translators-guide.md) owns the
catalogue mechanics, the locale registry, the fallback policy, and the checks.
This guide links to them instead of repeating them.

The guide separates voice from tone. Voice is the product's constant character;
tone changes with the kind of message.[^1] A translator keeps the voice fixed
and adapts the tone to what readers of the target language expect from a
developer tool.

## Voice

theoremc's voice is clear, calm, capable, and respectful. A message helps a
person, a script, or an agent understand what happened and what to do next.

- Messages state facts. They do not blame the reader, dramatize a failure,
  pad a sentence, or claim more than the source claims.
- Messages are exact about verification. theoremc reports what a backend
  proved, failed to prove, or did not finish. A translation never turns "not
  proved" into "false", or "passed" into "correct".
- The product does not joke in help or diagnostics, and it does not use
  marketing language anywhere.

The voice does not vary by locale. A translation that reads as bossy, jokey,
apologetic, or ceremonial has changed the product, not only the language.

## Tone by content type

The source catalogue holds three kinds of content today. The key shapes are
explained in the translator's guide's
[message key conventions](translators-guide.md#4-message-key-conventions).

- **Command summaries** (keys ending `-about`, such as
  `cargo-theorem-theorem-context-about`): a neutral description of what the
  command is or does. The source uses either a noun phrase ("Theoremc's
  Cargo-native command root") or a verb phrase ("Emit the compact, versioned
  agent command context"). Use the form the locale's glossary section
  prescribes for descriptions, and use it for every summary.
- **Option help** (keys ending `-help`, such as
  `cargo-theorem-theorem-args-quiet-help`): one line saying what the option
  selects or changes. Clap sets these in a column beside the option name, so
  each stays a single short sentence or phrase.
- **Parser errors** (keys beginning `clap-error-`): direct and specific. The
  condition comes first, then the value the user supplied. The four source
  messages share one pattern, a short statement, a colon, and the value.
  Translate the pattern once and keep the four parallel.

These content types have no catalogue entries yet. Their tone is recorded so
that source authors write them consistently; translators have nothing to
translate until keys exist.

- **Diagnostics**: the condition, then the relevant path, package, or value,
  then a correction only when the program can name a safe one.
- **Progress and status**: short, parallel labels, because they render in
  aligned, narrow output.
- **Reports**: plain descriptive prose around values that the machine-readable
  report also carries.

Identify the content type before translating, and reuse the pattern already
established for that family.

## Formality and register

The base register is professional plain language of moderate formality: short
sentences, direct statements, no slang, no idiom, and no ceremony.

Register does not translate word for word. Each locale renders the same
professional distance by its own conventions.[^2]

- Use the register that developer tools use in the target locale, not a
  literal rendering of English formality.
- Where a language distinguishes formal and informal address, use the form
  recorded in that locale's glossary section. One locale has one form.
- Where a language offers a choice between an imperative, an infinitive, a
  verbal noun, and a polite sentence ending for descriptions, the glossary
  section records the choice. Do not mix them within a family.
- Prefer constructions that do not assign a gender to the reader. Where
  grammar forces a gender, use the locale's accepted neutral or generic
  convention. Do not invent a form.
- In languages with honorific systems, use the standard polite register of
  technical documentation, without humble or exalted forms.

## Usage rules

Do:

- Keep each message concise, concrete, and useful at the point of action.
- Translate explanatory prose naturally, preserving its meaning and the
  order of its information.
- Follow the [glossary](localization-glossary.md) for product names,
  technical terms, and each locale's term mappings.
- Keep the distinctions the product makes, such as a theorem and a proof, a
  backend and a harness, a configuration file and a configuration profile, and
  output for people and output for machines.
- Keep a message family parallel. A pattern that repeats in the source, such
  as "Preferred … policy", repeats in the translation.

Do not:

- Translate, transliterate, or respace anything the reader types or a
  program reads. The next section lists these.
- Add, remove, or rename a placeable.
- Turn a specific statement into a vague one, or add a prompt, warning,
  remedy, or guarantee that the source does not contain.
- Replace a precise term with a near-synonym where theoremc separates the
  concepts.
- Add humour, idiom, or a culturally specific metaphor.
- Lengthen or shorten the meaning to suit the rhythm of the target language.
  Fidelity to the content outranks elegance.

### Frozen text

The following stay exactly as the source has them, in every script:

- Option values in backticks: `auto`, `always`, `never`, `on`, and `off`. The
  user types these, and `POLICY_VALUES` and `ACCESSIBILITY_POLICY_VALUES` in
  `crates/cargo-theorem/src/config/mod.rs` compare them as written.
- Option names such as `--locale`, command names such as `theorem` and
  `context`, and file names such as `theoremc.toml`, when a message mentions
  them.
- Placeables, including the dollar sign, the name, and the braces:
  `{ $argument }`.
- The product and ecosystem names the glossary lists as invariant.
- Message keys.

A word is frozen because of what it is in that message, not because of how it
is spelled. "Theorem" is ordinary prose and translates; `theorem`, the command,
does not. The backticks in the source mark the difference, and they stay in the
translation.

## Grammar and mechanics across locales

- **Word order and agreement.** A placeable moves to wherever the target
  language's syntax needs it. Its name and braces are literal.
- **Grammar around placeables.** A substituted value is an option name or
  user input. Do not assume its gender, number, case, or pronunciation; phrase
  the sentence so that none matters. The glossary gives guidance for locales
  with case endings or particles.
- **Sentence shape.** The source puts one statement in each message. Keep
  that shape even where the target language tolerates longer sentences.
- **Terminal punctuation.** Command summaries and option help end without a
  full stop, because Clap derives them from source comments and removes it.
  Translations follow suit, including in scripts whose sentences normally end
  with a mark of their own. Parser errors keep the punctuation of their source.
- **Other punctuation.** Apply the locale's rules for quotation marks,
  spacing, and list separators, for example the space before a colon in French,
  or full-width punctuation in Chinese and Japanese. Punctuation inside
  backticks and placeables does not change.
- **Lists of values.** The source writes "`auto`, `always`, or `never`". Use
  the locale's own conjunction and list punctuation between the literals.
- **Text length.** A translation may be longer than its source.[^3] Option
  help shares a line with the option name, so prefer the shorter of two equally
  accurate renderings.
- **Capitalization.** Follow the target language, not English. Frozen text
  keeps its exact case in every locale, including locales such as Turkish whose
  casing rules treat `i` and `I` differently.
- **Numbers, dates, and units.** No message contains one today. When one
  does, the translator's guide will state whether the program or the catalogue
  formats it.
- **Plurals.** No message has a plural form today. The translator's guide's
  [plural section](translators-guide.md#6-plural-forms) states what must be
  established first.
- **Scripts and transliteration.** Write a loan word in the script that the
  locale's technical writing normally uses. Never transliterate frozen text.

## Locale integrity

- The source catalogue is `crates/cargo-theorem/locales/en-US/messages.ftl`.
  The translator's guide's
  [registry section](translators-guide.md#2-the-locale-registry) is the
  authority for which locales exist.
- Regional and script variants are separate locales because their
  vocabulary, spelling, or register differ. Do not copy `es-ES` into `es-419`,
  `pt-PT` into `pt-BR`, or `zh-Hans` into `zh-Hant`, and do not convert one to
  the other mechanically.
- `en-GB` differs from `en-US` in spelling only. It follows the repository's
  en-GB-oxendict convention: "colour", and "-ize" endings.
- The source text has two forms. The comments in the Rust command definitions
  become the English text compiled into the binary, and they follow the
  repository's en-GB-oxendict rule for comments. The `en-US` catalogue carries
  the same sentences in United States spelling; it becomes an output route once
  runtime loading is implemented, and a test already keeps it in step with the
  compiled text.
- Right-to-left text follows the translator's guide's
  [right-to-left section](translators-guide.md#8-right-to-left-locales). Do not
  add direction marks on the strength of this guide.

## Machine-readable output

`cargo theorem` writes JSON for scripts and agents. The
[`cargo theorem` CLI design](cargo-theorem-cli-design.md) fixes the boundary:
schema identifiers, diagnostic codes, exit classes, backend names, and status
values are never localized. A translation therefore never changes:

- a JSON field name, the structure of a document, or an enumerated value;
- a diagnostic code such as `package.unknown`, or an exit class such as
  `usage`;
- a structured argument of a diagnostic;
- an option name, a command name, or an exit status.

The design allows localized strings as optional projections beside these
invariant fields. When such a field exists, its prose follows every rule in
this guide, and the fields beside it stay untouched. The `message_fallback`
field is English by definition and is not a translation target.

## Quality checklist

Before submitting a locale, confirm each point.

1. The meaning of every message matches its source, with nothing added and
   nothing lost.
2. Terminology matches the glossary, including the locale's own section.
3. One address form and one description form are used throughout.
4. Each message family is parallel.
5. Every placeable and every literal in backticks survives unchanged.
6. Punctuation, quotation marks, and spacing follow the locale, outside
   frozen text.
7. Summaries and option help end without a full stop.
8. Option help is as short as accuracy allows.
9. No humour, idiom, metaphor, or invented advice has crept in.
10. The technical gates in the translator's guide's
    [checklist](translators-guide.md#9-quality-checklist) pass.

When a source message is ambiguous, read the code that defines it, which the
key identifies, and raise the question in review. Do not guess, and do not
widen the meaning to cover both readings.

[^1]: The split between voice and tone is common localization practice; see
    [Mailchimp's content style guide](https://styleguide.mailchimp.com/voice-and-tone/).

[^2]: The
    [Microsoft localization style guides](https://learn.microsoft.com/en-us/globalization/reference/microsoft-style-guides)
    document software register per language. This project uses them as its
    reference corpus; the glossary records each locale's choice and any
    departure.

[^3]: See the World Wide Web Consortium's guidance on
    [text size in translation](https://www.w3.org/International/articles/article-text-size).
