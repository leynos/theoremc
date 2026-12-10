# Localization glossary

This document is the source of truth for theoremc terminology in every locale.
It records the preferred, allowed, and forbidden forms of each source term,
explains which terms resist translation and why, and sets out each locale's
register and term mappings so that translators and reviewers use one
vocabulary. Voice, tone, and writing mechanics belong to the
[localization style guide](localization-styleguide.md). The locale registry,
catalogue mechanics, fallback policy, and checks belong to the
[translator's guide](translators-guide.md).

## Schema

Each row of a terminology table is one term record, with four columns:

- `title`: the canonical source term or concept. A locale table uses the same
  title as the source table, so every mapping traces back to a source record.
- `preferred`: the form translators must use in the stated context.
- `allowed`: acceptable alternatives, separated by semicolons, with any
  limit on context given in brackets.
- `forbidden`: forms that must not be used for this concept, separated by
  semicolons.

An em dash (—) means the set is empty. It never means that a decision is
pending; pending decisions are listed in prose under
[open terminology decisions](#open-terminology-decisions) and in each locale's
review status.

Forbidden values are kept conservative. A value is listed only for an observed
misspelling, a variant that would break a literal interface, or a word that
collides with a different theoremc concept.

## Evidence and review status

A term in a table below rests on one of three kinds of evidence, and each
locale section says which:

- **Estate precedent.** The same concept is already rendered in
  [Netsuke's catalogues and glossary](https://github.com/leynos/netsuke/blob/95267a9aed2477717c9ef8bc941ea131744f50f3/docs/localization-glossary.md),
  which cover the same 35 locales. Shared command-line vocabulary, such as
  "subcommand", "argument", and "locale", follows that precedent so that the
  two tools read alike.
- **Reference style guide.** Address forms follow the
  [Microsoft localization style guides](https://learn.microsoft.com/en-us/globalization/reference/microsoft-style-guides),
  as summarized for each tag in Netsuke's glossary.
- **Draft.** The term was chosen while drafting theoremc's first catalogues
  and has no other support.

No locale in this glossary has been reviewed by a native speaker for theoremc.
The tables are the working vocabulary that the shipped catalogues use, and they
bind translators so that each catalogue stays consistent with itself. They are
not a claim of linguistic approval. A reviewer who corrects a term changes the
table and the catalogue together; the [maintenance](#maintenance) section
describes how.

## Source terminology (en-US)

The source catalogue is `crates/cargo-theorem/locales/en-US/messages.ftl`. It
uses United States spelling. Repository prose, including this document, uses
en-GB-oxendict spelling; the two are separate decisions.

### Product and ecosystem names

These names are invariant in every locale. They are never translated,
transliterated, or respelt. The surrounding sentence follows the target
language's grammar, and is phrased so that the name needs no ending or mutation
that would change its written form.

| title         | preferred       | allowed                                  | forbidden                            |
| ------------- | --------------- | ---------------------------------------- | ------------------------------------ |
| theoremc      | `theoremc`      | `Theoremc` (at the start of a sentence)  | `TheoremC`; `Theorem C`; `theorem-c` |
| cargo theorem | `cargo theorem` | `cargo-theorem` (executable and package) | `cargo theoremc`; `Cargo Theorem`    |
| theorem_file! | `theorem_file!` | —                                        | `theorem-file!`; `theorem file!`     |
| theoremc.toml | `theoremc.toml` | `.theoremc.toml` (the dotfile form)      | `Theoremc.toml`                      |
| Cargo         | `Cargo`         | `cargo` (the command)                    | —                                    |
| Rust          | `Rust`          | —                                        | —                                    |
| Kani          | `Kani`          | `cargo kani` (the command)               | `KANI`                               |
| Verus         | `Verus`         | —                                        | —                                    |
| OrthoConfig   | `OrthoConfig`   | `ortho_config` (the crate)               | `Ortho Config`                       |
| Fluent        | `Fluent`        | `Project Fluent`; `FTL`                  | —                                    |
| JSON          | `JSON`          | —                                        | `Json`; `json` (in prose)            |
| YAML          | `YAML`          | —                                        | `Yaml`; `yaml` (in prose)            |
| CLDR          | `CLDR`          | `Unicode CLDR`                           | —                                    |

_Table 1: Product and ecosystem names._

`TheoremC` is forbidden in catalogues because the repository's documentation
and source write the name in lower case, with a capital only at the start of a
sentence. `cargo theorem` is what the user types; `cargo-theorem` names the
executable and the package, and `cargo-theorem` is also the first segment of
every message key.

### Verification concepts

These terms carry distinct meanings in theoremc's model. The
[theorem file format](theorem-file-specification.md) and the
[design specification](theoremc-design.md) define them.

| title        | preferred      | allowed                                 | forbidden                                 |
| ------------ | -------------- | --------------------------------------- | ----------------------------------------- |
| theorem      | `theorem`      | `theorem document`                      | `test`; `spec`; `lemma`                   |
| theorem file | `theorem file` | `.theorem file`                         | `theorem script`; `proof file`            |
| proof        | `proof`        | —                                       | `test`; `check` (for a proof)             |
| prove        | `prove`        | —                                       | `test`; `validate`                        |
| backend      | `backend`      | `proof backend`; `verification backend` | `engine`; `prover` (for the backend role) |
| harness      | `harness`      | `proof harness`; `Kani harness`         | `test`; `wrapper`                         |
| assumption   | `assumption`   | —                                       | `assertion`                               |
| witness      | `witness`      | —                                       | `evidence`; `example`                     |
| evidence     | `evidence`     | —                                       | `witness`; `proof`                        |
| vacuous      | `vacuous`      | `vacuously true`; `non-vacuity`         | `empty`; `trivial`                        |
| action       | `action`       | —                                       | `step` (a step calls an action)           |

_Table 2: Verification terms._

Only `theorem` and `proof` appear in the per-locale tables below. The others
have no catalogue message yet; see
[open terminology decisions](#open-terminology-decisions).

### Command-line and configuration vocabulary

| title                 | preferred               | allowed                                   | forbidden                                 |
| --------------------- | ----------------------- | ----------------------------------------- | ----------------------------------------- |
| command               | `command`               | —                                         | `instruction`                             |
| subcommand            | `subcommand`            | `external subcommand` (Cargo's term)      | `sub-command`; `sub command`              |
| command root          | `command root`          | —                                         | `root command` (for the `theorem` entry)  |
| argument              | `argument`              | —                                         | `parameter` (in parser errors)            |
| option                | `option`                | `flag` (for a switch that takes no value) | `switch`                                  |
| wrapper               | `wrapper`               | `outer wrapper`                           | `harness`                                 |
| configuration file    | `configuration file`    | `config file`; `config path` (its path)   | `profile`; `settings file`                |
| configuration profile | `configuration profile` | `profile`; `named profile`                | `configuration file`; `preset`            |
| application settings  | `application settings`  | `merged application settings`             | `preferences`                             |
| locale                | `locale`                | `locale tag`; `BCP 47 tag`                | `language` (for the tag)                  |
| human-readable output | `human-readable output` | `human-renderer output`                   | `user output`; `pretty output`            |
| machine-readable      | `machine-readable`      | —                                         | `computer-readable`                       |
| renderer              | `renderer`              | `human renderer`                          | `printer`; `formatter`                    |
| paging                | `paging`                | `pager` (the program that pages)          | `pagination` (for numbered pages)         |
| prompt                | `prompt`                | —                                         | `question`; `dialogue`                    |
| accessibility         | `accessibility`         | `accessibility policy`                    | `a11y` (in messages)                      |
| agent                 | `agent`                 | `agent context`; `agent command context`  | `bot`; `assistant`; `user agent`          |
| diagnostic            | `diagnostic`            | `diagnostic detail`                       | `error message` (for all diagnostics)     |
| diagnostic code       | `diagnostic code`       | —                                         | `error code`; `error number`              |
| exit class            | `exit class`            | —                                         | `exit code` (the class is not the number) |
| `color`               | `color`                 | `--color` (the option, in every locale)   | `colour` (in `en-US`)                     |

_Table 3: Command-line and configuration terms._

### Localization concepts

| title            | preferred          | allowed                                          | forbidden          |
| ---------------- | ------------------ | ------------------------------------------------ | ------------------ |
| message key      | `message key`      | `key`; `message identifier`                      | —                  |
| placeable        | `placeable`        | `Fluent placeable`; `variable`                   | `placeholder text` |
| source catalogue | `source catalogue` | `en-US catalogue`                                | —                  |
| catalogue        | `catalogue`        | `message catalogue`; `catalog` (in `en-US` text) | `dictionary`       |
| fallback         | `fallback`         | `English fallback`                               | —                  |

_Table 4: Localization terms._

These terms appear in documentation, not in catalogue messages, so the locale
tables do not map them.

## Localizability notes

The terms below are the ones most likely to go wrong. Each locale section
applies these notes.

- **`theorem`, the concept, and `theorem`, the command.** The concept is a
  claim that a backend is asked to prove, written in a `.theorem` file. It
  translates with the locale's mathematical word. The command `theorem`, the
  product name `theoremc`, and the file extension are frozen. In several
  languages the everyday mathematical word also means "sentence", "clause", or
  "item"; where that reading would mislead in a tool that parses files, the
  locale prefers the unambiguous learned form.
- **`proof` versus `test`.** theoremc exists because a proof is not a test.
  Several languages use one everyday word for "proof", "test", and "evidence"
  (Welsh _prawf_, Spanish _prueba_, Italian _prova_). The locale picks the word
  that formal mathematics uses and forbids the ambiguous one where a clear
  alternative exists.
- **`proof` versus `evidence` versus `witness`.** These are three concepts
  in the theorem file format: a proof is what the backend establishes, evidence
  is the configuration that says which backend must establish it, and a witness
  shows that the assumptions can be satisfied. No catalogue message uses the
  last two yet.
- **`configuration file` versus `configuration profile`.** A profile is a
  named set of settings inside a configuration file. Several languages, and
  several vendor glossaries, use one word for both (Chinese 配置文件 and
  設定檔). Each locale keeps two distinct terms.
- **`locale`.** A locale is a tag such as `pt-BR`, not a language and not a
  place. Vendor glossaries differ widely, between a loan word and a phrase
  meaning "regional settings". Each locale follows the estate precedent.
- **`human-readable` and `machine-readable`.** The pair is contrastive and
  recurs in almost every option description. A locale renders both with the
  same construction, and repeats that construction exactly each time.
- **`agent`.** This is a software agent that reads the command's output,
  not a person, a commercial representative, or a browser's user agent. Some
  languages have a distinct recent term for a software agent (Chinese 智能体);
  others use the general word.
- **`renderer` and `human renderer`.** The renderer is the part of the
  program that formats output for people. "Human renderer" is compressed
  English for "the renderer of human-readable output". Translations expand the
  phrase instead of calquing it, and never suggest that a human is rendered.
- **`paging` and `pager`.** Paging is showing long output one screen at a
  time through a pager such as `less`. It is not numbering pages. Locales whose
  word for pagination means page numbering use a phrase.
- **`prompt`.** A request for input in an interactive command. It is not a
  shell prompt and not a prompt written for a language model.
- **`wrapper`.** The outer command that exists only so that Cargo can
  dispatch `cargo theorem`. Most locales keep the loan word or use their
  established software term.
- **`command root`.** The `theorem` entry under which every other command
  sits. It is not a root directory and not the superuser.
- **`color`.** The option is `--color` in every locale, because OrthoConfig
  and Cargo spell it that way. The prose word is the locale's own, including
  `colour` in `en-GB`.
- **`auto`, `always`, `never`, `on`, `off`.** Option values. They are frozen
  in every locale and stay in backticks.

## Open terminology decisions

These source terms have no approved rendering in any locale, because no
catalogue message uses them yet. They are listed here so that the first
translator to meet one raises it instead of improvising.

- `backend`, `harness`, `witness`, `evidence`, `assumption`, `vacuous`, and
  `action` from Table 2.
- `diagnostic code` and `exit class`, which name machine-readable values and
  may be better left untranslated beside their literal values.
- Status vocabulary for proof results, such as "proved", "failed", and
  "incomplete". The style guide requires that a translation keeps these
  distinct; the words themselves are undecided.

## Locale terminology

Each section below records one locale's register, its loan-word and script
conventions, its hazards, and a table mapping the difficult subset of the
source terms. `en-US` is the source and has no section. Names listed as
invariant in Table 1 stay invariant and are not repeated.

Every section ends with its review status. The right-to-left locales follow the
translator's guide's
[right-to-left section](translators-guide.md#8-right-to-left-locales), which
owns the direction rules; the sections here do not restate them.

### Arabic (`ar`)

**Register.** Arabic text is Modern Standard Arabic, never a regional dialect.
Standard Arabic has no formal and informal pronoun pair; the standard language
itself carries the formality. Command summaries and option help use the verbal
noun (_maṣdar_), as in `تعطيل` ("disabling") and `إخراج` ("emitting"), which
avoids both the imperative and any assumption about the reader's gender. Parser
errors are declarative statements.

**Loan words and script.** Product names, option values, and placeables stay in
Latin script inside the Arabic sentence. `JSON` and `Cargo` are never
transliterated. Technical nouns use the established Arabic terms where vendor
documentation has them, and the list separator between literals is `أو` ("or")
repeated, as Arabic style prefers, not a comma.

**Hazards.** `نظرية` is the everyday word people reach for, but it means
"theory"; a theorem is `مبرهنة`. A configuration profile must not collapse into
`ملف إعدادات`, which is the configuration file. Every value begins with an
Arabic word, so that the sentence states its own direction.

<!-- MD060 is disabled for this table only. The formatter (mdtablefix) and the
rule measure combining marks differently, so no padding satisfies both. -->
<!-- markdownlint-disable MD060 -->

| title                 | preferred               | allowed   | forbidden     |
| --------------------- | ----------------------- | --------- | ------------- |
| theorem               | مبرهنة                  | —         | نظرية         |
| proof                 | برهان                   | إثبات     | اختبار        |
| subcommand            | أمر فرعي                | —         | —             |
| argument              | مُعامل                   | —         | —             |
| locale                | الإعدادات الإقليمية       | —         | اللغة         |
| configuration profile | ملف تعريف إعدادات       | ملف تعريف | ملف إعدادات   |
| human-readable output | المخرجات المقروءة للبشر | —         | —             |
| machine-readable      | قابل للقراءة آليًا       | —         | —             |
| agent                 | وكيل                    | —         | —             |
| renderer              | عارض                    | —         | —             |
| paging                | تقسيم إلى صفحات         | —         | ترقيم الصفحات |
| prompt                | طلب إدخال               | —         | —             |
| accessibility         | إمكانية الوصول          | —         | —             |
| wrapper               | غلاف                     | —         | —             |

<!-- markdownlint-enable MD060 -->

_Table 5: Arabic terminology._

**Review status.** Draft; not reviewed by a native speaker. `subcommand`,
`argument`, and `locale` follow Netsuke's `ar` catalogue and glossary section,
and the address form follows the reference style guide as summarized there.
Every other row is a draft.

### Czech (`cs`)

**Register.** Czech addresses the reader, where it must, in the formal second
person plural (_vykání_). The catalogue rarely needs to: command summaries and
option help use the infinitive, as in `Vypsat` and `Zakázat`, and parser errors
are impersonal statements such as `Chybí povinný argument`.

**Loan words and script.** Czech declines nouns, so a sentence is phrased to
keep a frozen name in a position that needs no ending; where a case is
unavoidable, a generic noun carries it, as in `nástroje Cargo` ("of the Cargo
tool"). `emodži` is the nativized spelling. Option values stay in Latin script
and are joined with `nebo`.

**Hazards.** The mathematical word for a theorem is `věta`, which is also the
ordinary word for a sentence. In a tool that parses files, "invalid sentence"
is a plausible misreading, so the catalogue uses `teorém`. `národní prostředí`
is the established operating-system term for a locale, and is preferred to the
loan `lokále`.

| title                 | preferred                  | allowed                      | forbidden           |
| --------------------- | -------------------------- | ---------------------------- | ------------------- |
| theorem               | teorém                     | věta (in mathematical prose) | —                   |
| proof                 | důkaz                      | —                            | test                |
| subcommand            | podpříkaz                  | —                            | —                   |
| argument              | argument                   | —                            | —                   |
| locale                | národní prostředí          | —                            | jazyk               |
| configuration profile | konfigurační profil        | —                            | konfigurační soubor |
| human-readable output | výstup čitelný pro člověka | —                            | —                   |
| machine-readable      | strojově čitelný           | —                            | —                   |
| agent                 | agent                      | —                            | —                   |
| renderer              | vykreslovač                | —                            | —                   |
| paging                | stránkování                | —                            | —                   |
| prompt                | výzva                      | —                            | —                   |
| accessibility         | přístupnost                | —                            | —                   |
| wrapper               | obálka                     | —                            | —                   |

_Table 6: Czech terminology._

**Review status.** Draft; not reviewed by a native speaker. `subcommand`,
`argument`, and `locale` follow Netsuke's `cs` catalogue and glossary section,
and the address form follows the reference style guide as summarized there.
Every other row is a draft.

### Welsh (`cy`)

**Register.** Welsh addresses the reader as `chi`, never `ti`. Command
summaries and option help use the verb-noun, as in `Allbynnu` and `Analluogi`,
which needs no pronoun at all. Parser errors are impersonal statements such as
`Ymresymiad anhysbys`.

**Loan words and script.** `locale` is kept as an unmutated loan word,
following the Welsh bilingual-software standards that Netsuke's glossary cites.
Product names are never mutated; a sentence is phrased so that `theoremc` and
`Cargo` do not follow a word that triggers mutation of a common noun. `emoji`
is unchanged. Option values are joined with `neu`.

**Hazards.** `prawf` means both "proof" and "test". theoremc's whole purpose is
the difference, so a Welsh message about proving must make the sense
unmistakable from context, and a message about testing uses `profi` as a verb
only where no proof is meant. This is the most important open question for a
Welsh reviewer. `theorem` is the Welsh mathematical word as well as the frozen
command name; backticks mark the command.

| title                 | preferred                      | allowed | forbidden        |
| --------------------- | ------------------------------ | ------- | ---------------- |
| theorem               | theorem                        | —       | —                |
| proof                 | prawf                          | —       | —                |
| subcommand            | is-orchymyn                    | —       | —                |
| argument              | ymresymiad                     | —       | —                |
| locale                | locale                         | —       | —                |
| configuration profile | proffil ffurfweddu             | —       | ffeil ffurfweddu |
| human-readable output | allbwn y gall pobl ei ddarllen | —       | —                |
| machine-readable      | y gall peiriant ei ddarllen    | —       | —                |
| agent                 | asiant                         | —       | —                |
| renderer              | rendrwr                        | —       | —                |
| paging                | tudalennu                      | —       | —                |
| prompt                | anogwr                         | —       | —                |
| accessibility         | hygyrchedd                     | —       | —                |
| wrapper               | amlapiwr                       | —       | —                |

_Table 7: Welsh terminology._

**Review status.** Draft; not reviewed by a native speaker. `subcommand`,
`argument`, and `locale` follow Netsuke's `cy` catalogue and glossary section,
and the address form follows the reference style guide as summarized there.
Every other row is a draft.

### Danish (`da`)

**Register.** Danish addresses the reader as `du`; the formal `De` is obsolete
in software. Command summaries and option help use the imperative, as in
`Udskriv` and `Deaktivér`, and parser errors are impersonal statements.

**Loan words and script.** Danish developer prose keeps `output`, `prompt`,
`wrapper`, and `renderer` as loan words, and forms solid compounds with native
words, as in `kommandooutput` and `konfigurationsprofil`. A genitive `s`
attaches directly to a frozen name, as in `theoremcs` and `Cargos`, without an
apostrophe. Option values are joined with `eller`.

**Hazards.** The mathematical word `sætning` also means a sentence, so the
catalogue uses `teorem`. `landestandard` is the established term for a locale
and must not be replaced with `sprog` ("language").

| title                 | preferred                   | allowed | forbidden         |
| --------------------- | --------------------------- | ------- | ----------------- |
| theorem               | `teorem`                    | —       | sætning           |
| proof                 | bevis                       | —       | test              |
| subcommand            | underkommando               | —       | —                 |
| argument              | argument                    | —       | —                 |
| locale                | landestandard               | —       | sprog             |
| configuration profile | konfigurationsprofil        | —       | konfigurationsfil |
| human-readable output | menneskeligt læsbart output | —       | —                 |
| machine-readable      | maskinlæsbar                | —       | —                 |
| agent                 | agent                       | —       | —                 |
| renderer              | renderer                    | —       | —                 |
| paging                | sideinddeling               | —       | —                 |
| prompt                | prompt                      | —       | —                 |
| accessibility         | tilgængelighed              | —       | —                 |
| wrapper               | wrapper                     | —       | —                 |

_Table 8: Danish terminology._

**Review status.** Draft; not reviewed by a native speaker. `subcommand`,
`argument`, and `locale` follow Netsuke's `da` catalogue and glossary section,
and the address form follows the reference style guide as summarized there.
Every other row is a draft.

### German (`de`)

**Register.** German addresses the reader as `Sie`, never `du`. The catalogue
seldom needs either: command summaries and option help use the infinitive at
the end of the phrase, as in `… ausgeben` and `… deaktivieren`, and parser
errors are impersonal statements such as `Erforderliches Argument fehlt`.

**Loan words and script.** All nouns are capitalized, including loans:
`Wrapper`, `Renderer`, `Agent`, `Emoji`. Compounds joining a frozen name to a
German word take a hyphen, as in `Cargo-Konvention`. Option values are joined
with `oder`, and no comma precedes it.

**Hazards.** The mathematical word `Satz` also means a sentence and a set, so
the catalogue uses `Theorem`. `Gebietsschema` is the established term for a
locale; `Lokal` is a pub. `Barrierefreiheit` is the standard word for
accessibility, and `Zugänglichkeit` reads as mere reachability.

| title                 | preferred               | allowed | forbidden           |
| --------------------- | ----------------------- | ------- | ------------------- |
| theorem               | Theorem                 | —       | Satz                |
| proof                 | Beweis                  | —       | Test; Nachweis      |
| subcommand            | Unterbefehl             | —       | —                   |
| argument              | Argument                | —       | —                   |
| locale                | Gebietsschema           | —       | `Lokal`; `Sprache`  |
| configuration profile | Konfigurationsprofil    | Profil  | Konfigurationsdatei |
| human-readable output | menschenlesbare Ausgabe | —       | —                   |
| machine-readable      | maschinenlesbar         | —       | —                   |
| agent                 | Agent                   | —       | —                   |
| renderer              | Renderer                | —       | —                   |
| paging                | seitenweise Anzeige     | —       | Paginierung         |
| prompt                | Eingabeaufforderung     | —       | —                   |
| accessibility         | Barrierefreiheit        | —       | Zugänglichkeit      |
| wrapper               | Wrapper                 | —       | —                   |

_Table 9: German terminology._

**Review status.** Draft; not reviewed by a native speaker. `subcommand`,
`argument`, and `locale` follow Netsuke's `de` catalogue and glossary section,
and the address form follows the reference style guide as summarized there.
Every other row is a draft.

### Greek (`el`)

**Register.** Greek addresses the reader in the polite second person plural.
Command summaries and option help use the verbal noun, as in `Απενεργοποίηση`
and `Παραγωγή`, so no person is addressed, and parser errors are impersonal
statements.

**Loan words and script.** Product names, option values, and `emoji` stay in
Latin script. A frozen name takes the neuter article where one is needed, as in
`του Cargo`, and is never given a Greek ending. The Greek semicolon-like break
within a sentence is the raised dot (`·`), which the catalogue uses where the
source has a semicolon. Option values are joined with `ή`.

**Hazards.** `απόδειξη` means both a proof and a shop receipt; context makes
the sense clear, and no better word exists. `τοπικές ρυθμίσεις` ("regional
settings") is the established term for a locale. `πράκτορας` is the standard
word for a software agent as well as a human one.

| title                 | preferred                         | allowed | forbidden        |
| --------------------- | --------------------------------- | ------- | ---------------- |
| theorem               | θεώρημα                           | —       | —                |
| proof                 | απόδειξη                          | —       | δοκιμή           |
| subcommand            | υποεντολή                         | —       | —                |
| argument              | όρισμα                            | —       | —                |
| locale                | τοπικές ρυθμίσεις                 | —       | γλώσσα           |
| configuration profile | προφίλ ρυθμίσεων                  | —       | αρχείο ρυθμίσεων |
| human-readable output | έξοδος που διαβάζεται από άνθρωπο | —       | —                |
| machine-readable      | αναγνώσιμος από μηχανή            | —       | —                |
| agent                 | πράκτορας                         | —       | —                |
| renderer              | μηχανισμός απόδοσης               | —       | —                |
| paging                | σελιδοποίηση                      | —       | —                |
| prompt                | προτροπή                          | —       | —                |
| accessibility         | προσβασιμότητα                    | —       | —                |
| wrapper               | περίβλημα                         | —       | —                |

_Table 10: Greek terminology._

**Review status.** Draft; not reviewed by a native speaker. `subcommand`,
`argument`, and `locale` follow Netsuke's `el` catalogue and glossary section,
and the address form follows the reference style guide as summarized there.
Every other row is a draft.

### English, United Kingdom (`en-GB`)

**Register.** `en-GB` is a spelling variant of the source, not a translation.
Register, sentence shape, and punctuation are identical to `en-US`.

**Loan words and script.** The catalogue follows the repository's
en-GB-oxendict convention: `colour`, and "-ize" endings where a word has both
forms. It is identical to the English text compiled into the binary, and a test
keeps it so.

**Hazards.** The option remains `--color`, and its values remain `auto`,
`always`, and `never`. Only the prose word changes. The table lists the only
terms that differ from the source.

| title     | preferred | allowed | forbidden          |
| --------- | --------- | ------- | ------------------ |
| `color`   | colour    | —       | `color` (in prose) |
| catalogue | catalogue | —       | `catalog`          |

_Table 11: English, United Kingdom terminology._

**Review status.** Draft. The text is the help compiled into the binary, which
follows the repository's en-GB-oxendict rule; a test keeps the two identical.

### Spanish, Latin America (`es-419`)

**Register.** Latin American Spanish uses neutral, impersonal phrasing and
avoids both `tú` and `usted` wherever the sentence allows. Command summaries
and option help use the infinitive, as in `Emitir` and `Desactivar`, and parser
errors are impersonal statements such as `Falta un argumento obligatorio`.

**Loan words and script.** `emojis` takes a Spanish plural. Product names keep
their form and take `de` without contraction changes: `de Cargo`,
`de theoremc`. Option values are joined with `o`, which becomes `u` before
`off` because the next word begins with the same vowel sound.

**Hazards.** `prueba` means both a proof and a test, so the catalogue uses
`demostración`, the word formal mathematics uses. This locale differs from
`es-ES` in vocabulary, not grammar: `contenedor` for a wrapper, `ancho` for
width, and `configuración` where Spain prefers `ajustes`. Do not copy one
catalogue into the other.

| title                 | preferred                   | allowed | forbidden                |
| --------------------- | --------------------------- | ------- | ------------------------ |
| theorem               | teorema                     | —       | —                        |
| proof                 | demostración                | —       | prueba                   |
| subcommand            | subcomando                  | —       | —                        |
| argument              | argumento                   | —       | —                        |
| locale                | configuración regional      | —       | idioma                   |
| configuration profile | perfil de configuración     | —       | archivo de configuración |
| human-readable output | salida legible por personas | —       | —                        |
| machine-readable      | legible por máquinas        | —       | —                        |
| agent                 | agente                      | —       | —                        |
| renderer              | renderizador                | —       | —                        |
| paging                | paginación                  | —       | —                        |
| prompt                | solicitud de entrada        | —       | —                        |
| accessibility         | accesibilidad               | —       | —                        |
| wrapper               | contenedor                  | —       | envoltorio               |

_Table 12: Spanish, Latin America terminology._

**Review status.** Draft; not reviewed by a native speaker. `subcommand`,
`argument`, and `locale` follow Netsuke's `es-419` catalogue and glossary
section, and the address form follows the reference style guide as summarized
there. Every other row is a draft.

### Spanish, Spain (`es-ES`)

**Register.** Peninsular Spanish uses the formal, impersonal register of system
software: the reader is treated as `usted`, but the word itself is avoided.
Command summaries and option help use the infinitive, and parser errors are
impersonal statements such as `Falta el argumento requerido`.

**Loan words and script.** `emoji` is invariable here, where `es-419` writes
`emojis`. Product names keep their form. Option values are joined with `o`,
which becomes `u` before `off`.

**Hazards.** `prueba` means both a proof and a test, so the catalogue uses
`demostración`. This locale uses `envoltorio` for a wrapper, `anchura` for
width, and `ajustes` for application settings, where `es-419` uses `contenedor`,
`ancho`, and `configuración`.

| title                 | preferred                   | allowed | forbidden                |
| --------------------- | --------------------------- | ------- | ------------------------ |
| theorem               | teorema                     | —       | —                        |
| proof                 | demostración                | —       | prueba                   |
| subcommand            | subcomando                  | —       | —                        |
| argument              | argumento                   | —       | —                        |
| locale                | configuración regional      | —       | idioma                   |
| configuration profile | perfil de configuración     | —       | archivo de configuración |
| human-readable output | salida legible por personas | —       | —                        |
| machine-readable      | legible por máquinas        | —       | —                        |
| agent                 | agente                      | —       | —                        |
| renderer              | renderizador                | —       | —                        |
| paging                | paginación                  | —       | —                        |
| prompt                | solicitud de entrada        | —       | —                        |
| accessibility         | accesibilidad               | —       | —                        |
| wrapper               | envoltorio                  | —       | contenedor               |

_Table 13: Spanish, Spain terminology._

**Review status.** Draft; not reviewed by a native speaker. `subcommand`,
`argument`, and `locale` follow Netsuke's `es-ES` catalogue and glossary
section, and the address form follows the reference style guide as summarized
there. Every other row is a draft.

### Persian (`fa`)

**Register.** Persian addresses the reader as `شما`; `تو` never appears in
software. Command summaries and option help use the verbal noun with a light
verb, as in `غیرفعال‌کردن` and `تولید`, which addresses nobody, and parser
errors are declarative statements.

**Loan words and script.** Compound words are joined with the zero-width
non-joiner (U+200C), as in `انسان‌خوان`, and the ezafe after a final `ه` is
written with a hamza above, as in `ریشهٔ`. Both are spelling, not direction
controls. Product names and option values stay in Latin script, lists use the
Persian comma (`،`), and the values are joined with `یا`.

**Hazards.** `قضیه` is the mathematical word for a theorem and also means
"matter" or "case" in everyday speech; context settles it. A locale is rendered
as `شناسهٔ زبان و منطقه` ("language and region identifier"), following the
estate precedent, because no single established word exists. Every value begins
with a Persian word.

| title                 | preferred          | allowed | forbidden       |
| --------------------- | ------------------ | ------- | --------------- |
| theorem               | قضیه               | —       | نظریه           |
| proof                 | اثبات              | برهان   | آزمون           |
| subcommand            | زیرفرمان           | —       | —               |
| argument              | آرگومان            | —       | —               |
| locale                | شناسهٔ زبان و منطقه | —       | زبان            |
| configuration profile | نمایهٔ پیکربندی     | —       | پروندهٔ پیکربندی |
| human-readable output | خروجی انسان‌خوان    | —       | —               |
| machine-readable      | خوانا برای ماشین   | —       | —               |
| agent                 | عامل               | —       | —               |
| renderer              | رندرکننده          | —       | —               |
| paging                | صفحه‌بندی           | —       | —               |
| prompt                | درخواست ورودی      | —       | —               |
| accessibility         | دسترس‌پذیری         | —       | —               |
| wrapper               | پوشش               | —       | —               |

_Table 14: Persian terminology._

**Review status.** Draft; not reviewed by a native speaker. `subcommand`,
`argument`, and `locale` follow Netsuke's `fa` catalogue and glossary section,
and the address form follows the reference style guide as summarized there.
Every other row is a draft.

### Finnish (`fi`)

**Register.** Finnish avoids addressing the reader. Command summaries and
option help use the second person singular imperative, the ordinary form for a
command description, as in `Tulosta` and `Poista … käytöstä`, and parser errors
are plain statements such as `Alikomento puuttuu`.

**Loan words and script.** Finnish would normally attach a case ending to a
name, but the catalogue keeps every frozen name unchanged and joins it to a
native word with a hyphen (`Cargo-niminen työkalu`, `theoremc-komentojuuri`),
or introduces it with a postposition. The case ending belongs to the native
word, never to the name. Option values in backticks take no ending; the
sentence is arranged so that they need none. They are joined with `tai`.

**Hazards.** The mathematical word `lause` also means a sentence or clause, so
the catalogue uses `teoreema`. `lokaali` is the established loan for a locale.

| title                 | preferred             | allowed | forbidden      |
| --------------------- | --------------------- | ------- | -------------- |
| theorem               | teoreema              | —       | lause          |
| proof                 | todistus              | —       | testi          |
| subcommand            | alikomento            | —       | —              |
| argument              | argumentti            | —       | —              |
| locale                | lokaali               | —       | kieli          |
| configuration profile | asetusprofiili        | —       | asetustiedosto |
| human-readable output | ihmisluettava tuloste | —       | —              |
| machine-readable      | koneluettava          | —       | —              |
| agent                 | agentti               | —       | —              |
| renderer              | renderöijä            | —       | —              |
| paging                | sivutus               | —       | —              |
| prompt                | kehote                | —       | —              |
| accessibility         | saavutettavuus        | —       | —              |
| wrapper               | kääre                 | —       | —              |

_Table 15: Finnish terminology._

**Review status.** Draft; not reviewed by a native speaker. `subcommand`,
`argument`, and `locale` follow Netsuke's `fi` catalogue and glossary section,
and the address form follows the reference style guide as summarized there.
Every other row is a draft.

### French (`fr`)

**Register.** French addresses the reader as `vous`. Command summaries and
option help use the infinitive, as in `Émettre` and `Désactiver`, and parser
errors are impersonal statements such as `Argument inconnu`.

**Loan words and script.** A space precedes a colon and a semicolon, as French
typography requires; the catalogue uses an ordinary space there. Capital
letters keep their accents (`Émettre`). Product names are not preceded by an
article. Option values are joined with `ou`.

**Hazards.** `preuve` is the term of formal verification, and `démonstration`
the term of classroom mathematics; both are correct, and the catalogue uses
`preuve`. `paramètres régionaux` is the established term for a locale, and the
loan `locale` is avoided because it reads as an adjective. `moteur de rendu`
renders "renderer".

| title                 | preferred                   | allowed       | forbidden                |
| --------------------- | --------------------------- | ------------- | ------------------------ |
| theorem               | théorème                    | —             | —                        |
| proof                 | preuve                      | démonstration | test; épreuve            |
| subcommand            | sous-commande               | —             | —                        |
| argument              | argument                    | —             | —                        |
| locale                | paramètres régionaux        | —             | langue                   |
| configuration profile | profil de configuration     | —             | fichier de configuration |
| human-readable output | sortie lisible par l'humain | —             | —                        |
| machine-readable      | lisible par une machine     | —             | —                        |
| agent                 | agent                       | —             | —                        |
| renderer              | `moteur de rendu`           | —             | —                        |
| paging                | pagination                  | —             | —                        |
| prompt                | invite                      | —             | —                        |
| accessibility         | accessibilité               | —             | —                        |
| wrapper               | `enveloppe`                 | —             | —                        |

_Table 16: French terminology._

**Review status.** Draft; not reviewed by a native speaker. `subcommand`,
`argument`, and `locale` follow Netsuke's `fr` catalogue and glossary section,
and the address form follows the reference style guide as summarized there.
Every other row is a draft.

### Scottish Gaelic (`gd`)

**Register.** Scottish Gaelic addresses the reader as `thu`, not `sibh`, in the
moderately informal register that the Microsoft style guide prescribes for
Gaelic software. Command summaries and option help use the singular imperative,
as in `Cuir a-mach` and `Tagh`, and parser errors are plain statements such as
`Tha fo-àithne a dhìth`.

**Loan words and script.** Product names are never lenited or given a Gaelic
ending. `emoji` is unchanged. Compound terms follow the estate precedent:
`fo-àithne` for a subcommand, `às-chur` for output, and `sgeama ionadail` for a
locale. Option values are joined with `no`.

**Hazards.** Gaelic computing vocabulary is thin, and several terms here are
constructed from attested parts with no independent attestation: `reandaraiche`
(renderer), `àidseant` (agent), `duilleagachadh` (paging), `brosnachadh`
(prompt), and `pasgadh` (wrapper). `teòirim` has not been checked against Am
Faclair Beag, the dictionary the Microsoft guide names as its authority. A
Gaelic reviewer should treat every row marked draft as a question.

| title                 | preferred                | allowed | forbidden            |
| --------------------- | ------------------------ | ------- | -------------------- |
| theorem               | teòirim                  | —       | —                    |
| proof                 | dearbhadh                | —       | deuchainn            |
| subcommand            | `fo-àithne`              | —       | —                    |
| argument              | argamaid                 | —       | —                    |
| locale                | sgeama ionadail          | —       | cànan                |
| configuration profile | pròifil rèiteachaidh     | —       | faidhle rèiteachaidh |
| human-readable output | às-chur a leughas daoine | —       | —                    |
| machine-readable      | a leughas inneal         | —       | —                    |
| agent                 | àidseant                 | —       | —                    |
| renderer              | reandaraiche             | —       | —                    |
| paging                | duilleagachadh           | —       | —                    |
| prompt                | brosnachadh              | —       | —                    |
| accessibility         | so-ruigsinneachd         | —       | —                    |
| wrapper               | pasgadh                  | —       | —                    |

_Table 17: Scottish Gaelic terminology._

**Review status.** Draft; not reviewed by a native speaker. `subcommand`,
`argument`, and `locale` follow Netsuke's `gd` catalogue and glossary section,
and the address form follows the reference style guide as summarized there.
Every other row is a draft.

### Hebrew (`he`)

**Register.** Hebrew has no formal and informal pronoun pair; the hazard is
grammatical gender, because verbs and the second person inflect for the gender
of the person addressed. Command summaries and option help therefore use the
action noun (_shem pe'ula_), as in `השבתת` ("disabling") and `בחירת`
("choosing"), which addresses nobody. Parser errors are impersonal statements.

**Loan words and script.** Product names, option values, and `JSON` stay in
Latin script. A Hebrew prefix attaches to a Latin name with a hyphen, as in
`ב-Cargo`. `אמוג׳י` is written with a geresh. Option values are joined with
`או`.

**Hazards.** `משפט` is the mathematical word for a theorem and also means a
sentence and a trial. Mathematical usage is firm enough that the catalogue
keeps it, with `תאורמה` allowed where a sentence would otherwise be ambiguous.
`לוקאל` is the loan the estate precedent uses for a locale. Every value begins
with a Hebrew word.

| title                 | preferred          | allowed | forbidden  |
| --------------------- | ------------------ | ------- | ---------- |
| theorem               | משפט               | תאורמה  | —          |
| proof                 | הוכחה              | —       | בדיקה      |
| subcommand            | פקודת משנה         | —       | —          |
| argument              | ארגומנט            | —       | —          |
| locale                | לוקאל              | —       | שפה        |
| configuration profile | פרופיל תצורה       | —       | קובץ תצורה |
| human-readable output | פלט קריא לבני אדם  | —       | —          |
| machine-readable      | ניתן לקריאה במכונה | —       | —          |
| agent                 | סוכן               | —       | —          |
| renderer              | מנוע עיבוד         | —       | —          |
| paging                | דפדוף              | —       | —          |
| prompt                | בקשת קלט           | —       | —          |
| accessibility         | נגישות             | —       | —          |
| wrapper               | מעטפת              | —       | —          |

_Table 18: Hebrew terminology._

**Review status.** Draft; not reviewed by a native speaker. `subcommand`,
`argument`, and `locale` follow Netsuke's `he` catalogue and glossary section,
and the address form follows the reference style guide as summarized there.
Every other row is a draft.

### Hindi (`hi`)

**Register.** Hindi uses the formal `आप` register with its polite verb forms,
never `तुम` or `तू`. Command summaries and option help that describe an action
end in the polite imperative, such as `करें`; summaries that name a thing are
noun phrases. Parser errors are plain statements.

**Loan words and script.** Hindi technical writing mixes Sanskrit-derived terms
(`तर्क`, `निर्गम`, `विन्यास`) with transliterated loans (`एजेंट`, `प्रॉम्प्ट`, `टर्मिनल`,
`प्रोफ़ाइल`), and the catalogue follows the estate precedent for which is which.
Product names and option values stay in Latin script. Summaries and option help
carry no final danda, matching the source's missing full stop; the parser error
that has two sentences keeps its internal danda. Option values are joined with
`या`.

**Hazards.** `प्रमाण` means proof and also evidence; `उपपत्ति` is the narrower
mathematical word and is allowed. `तर्क` is the estate's word for a command-line
argument and also means reasoning; in a tool about proofs this collision is
real, and a Hindi reviewer should decide whether the loan `आर्ग्युमेंट` is clearer.

<!-- MD060 is disabled for this table only. The formatter (mdtablefix) and the
rule measure combining marks differently, so no padding satisfies both. -->
<!-- markdownlint-disable MD060 -->

| title                 | preferred        | allowed | forbidden   |
| --------------------- | ---------------- | ------- | ----------- |
| theorem               | प्रमेय             | —       | सिद्धांत      |
| proof                 | प्रमाण            | उपपत्ति  | परीक्षण      |
| subcommand            | उपआदेश            | —       | —           |
| argument              | तर्क              | —       | —           |
| locale                | लोकेल             | —       | भाषा        |
| configuration profile | विन्यास प्रोफ़ाइल   | —       | विन्यास फ़ाइल |
| human-readable output | मानव-पठनीय निर्गम | —       | —           |
| machine-readable      | मशीन-पठनीय       | —       | —           |
| agent                 | एजेंट              | —       | —           |
| renderer              | रेंडरर             | —       | —           |
| paging                | पेजिंग             | —       | —           |
| prompt                | प्रॉम्प्ट           | —       | —           |
| accessibility         | सुगम्यता           | —       | —           |
| wrapper               | रैपर              | —       | —           |

<!-- markdownlint-enable MD060 -->

_Table 19: Hindi terminology._

**Review status.** Draft; not reviewed by a native speaker. `subcommand`,
`argument`, and `locale` follow Netsuke's `hi` catalogue and glossary section,
and the address form follows the reference style guide as summarized there.
Every other row is a draft.

### Hungarian (`hu`)

**Register.** Hungarian technical writing is impersonal and, where it must
address the reader, uses the formal third person. Command summaries and option
help use the verbal noun at the end of the phrase, as in `… kiírása` and
`… letiltása`, and parser errors are impersonal statements such as
`Hiányzó alparancs`.

**Loan words and script.** Hungarian would normally attach a case ending to a
name, but the catalogue keeps every frozen name unchanged and uses a
postposition, a possessive phrase, or a hyphenated compound instead, as in
`Cargo számára`, `theoremc parancsgyökere`, and `Cargo-natív`. A reviewer may
prefer a more idiomatic construction. `emodzsi` is the nativized spelling. The
definite article varies (`a` or `az`) with the sound of the next word, so a
sentence never places an article directly before a placeable. Option values are
joined with `vagy`.

**Hazards.** `tétel` is the mathematical word for a theorem and also means an
item or entry; `teoréma` is allowed where that reading would mislead.
`területi beállítás` is the established term for a locale.

| title                 | preferred                     | allowed | forbidden         |
| --------------------- | ----------------------------- | ------- | ----------------- |
| theorem               | tétel                         | teoréma | —                 |
| proof                 | bizonyítás                    | —       | teszt; bizonyíték |
| subcommand            | alparancs                     | —       | —                 |
| argument              | argumentum                    | —       | —                 |
| locale                | területi beállítás            | —       | nyelv             |
| configuration profile | konfigurációs profil          | —       | beállításfájl     |
| human-readable output | ember által olvasható kimenet | —       | —                 |
| machine-readable      | géppel olvasható              | —       | —                 |
| agent                 | ügynök                        | —       | —                 |
| renderer              | megjelenítő                   | —       | —                 |
| paging                | lapozás                       | —       | —                 |
| prompt                | kérdés                        | —       | —                 |
| accessibility         | akadálymentesség              | —       | —                 |
| wrapper               | burkoló                       | —       | —                 |

_Table 20: Hungarian terminology._

**Review status.** Draft; not reviewed by a native speaker. `subcommand`,
`argument`, and `locale` follow Netsuke's `hu` catalogue and glossary section,
and the address form follows the reference style guide as summarized there.
Every other row is a draft.

### Indonesian (`id`)

**Register.** Indonesian addresses the reader as `Anda`, capitalized. The
catalogue seldom needs the pronoun: command summaries and option help open with
a base or `-kan` verb, as in `Hasilkan` and `Nonaktifkan`, and parser errors
are plain statements such as `Argumen tidak dikenal`.

**Loan words and script.** Indonesian borrows freely and respells loans to its
own orthography (`konfigurasi`, `profil`, `aksesibilitas`), while `prompt`,
`terminal`, and `emoji` are unchanged. The serial comma before `atau` is kept,
matching formal Indonesian punctuation.

**Hazards.** `lokal` for a locale follows the estate precedent, but it is also
the ordinary adjective "local"; a sentence must make the noun reading clear.
`bukti` means proof and evidence alike.

| title                 | preferred                     | allowed    | forbidden          |
| --------------------- | ----------------------------- | ---------- | ------------------ |
| theorem               | teorema                       | —          | teori              |
| proof                 | bukti                         | pembuktian | uji                |
| subcommand            | subperintah                   | —          | —                  |
| argument              | `argumen`                     | —          | —                  |
| locale                | `lokal`                       | —          | bahasa             |
| configuration profile | profil konfigurasi            | —          | berkas konfigurasi |
| human-readable output | keluaran yang terbaca manusia | —          | —                  |
| machine-readable      | terbaca mesin                 | —          | —                  |
| agent                 | agen                          | —          | —                  |
| renderer              | perender                      | —          | —                  |
| paging                | pembagian halaman             | —          | penomoran halaman  |
| prompt                | prompt                        | —          | —                  |
| accessibility         | aksesibilitas                 | —          | —                  |
| wrapper               | pembungkus                    | —          | —                  |

_Table 21: Indonesian terminology._

**Review status.** Draft; not reviewed by a native speaker. `subcommand`,
`argument`, and `locale` follow Netsuke's `id` catalogue and glossary section,
and the address form follows the reference style guide as summarized there.
Every other row is a draft.

### Italian (`it`)

**Register.** Italian technical writing avoids addressing the reader. Command
summaries and option help use the verb form shared by the informal imperative
and the third person, as in `Emetti` and `Disabilita`, following the estate
precedent, and parser errors are impersonal statements such as
`Argomento sconosciuto`.

**Loan words and script.** Italian developer prose keeps `output`, `input`,
`wrapper`, `renderer`, and `locale` as invariable loans. `emoji` is feminine
and invariable (`le emoji`). An article contracts before a vowel
(`dell'output`). Option values are joined with `o`.

**Hazards.** `prova` means both a proof and a test, so the catalogue uses
`dimostrazione`. `locale` as a noun is the established loan, though it is also
the ordinary adjective "local".

| title                 | preferred                      | allowed | forbidden              |
| --------------------- | ------------------------------ | ------- | ---------------------- |
| theorem               | teorema                        | —       | —                      |
| proof                 | dimostrazione                  | —       | prova                  |
| subcommand            | sottocomando                   | —       | —                      |
| argument              | argomento                      | —       | —                      |
| locale                | locale                         | —       | lingua                 |
| configuration profile | profilo di configurazione      | —       | file di configurazione |
| human-readable output | output leggibile dalle persone | —       | —                      |
| machine-readable      | leggibile da una macchina      | —       | —                      |
| agent                 | agente                         | —       | —                      |
| renderer              | renderer                       | —       | —                      |
| paging                | paginazione                    | —       | —                      |
| prompt                | richiesta di input             | —       | —                      |
| accessibility         | accessibilità                  | —       | —                      |
| wrapper               | wrapper                        | —       | —                      |

_Table 22: Italian terminology._

**Review status.** Draft; not reviewed by a native speaker. `subcommand`,
`argument`, and `locale` follow Netsuke's `it` catalogue and glossary section,
and the address form follows the reference style guide as summarized there.
Every other row is a draft.

### Japanese (`ja`)

**Register.** Japanese uses the polite _desu-masu_ style without humble or
exalted forms. A summary or help entry that describes an action ends in
`…します`; one that names a thing is a noun phrase. Parser errors end in
`…です` or `…ありません`.

**Loan words and script.** Established loans are written in katakana
(`サブコマンド`, `ロケール`, `エージェント`, `レンダラー`). Product names and
option values stay in Latin script, with a space between Latin and Japanese
text as the estate catalogues have it. The ideographic comma (`、`) separates
listed values. Summaries and option help carry no final `。`, matching the
source's missing full stop; where a help entry holds two sentences, the first
keeps its `。`.

**Hazards.** `定理` and `証明` are unambiguous. The difficulty is brevity:
`人間が読める出力` is repeated exactly in every entry that mentions
human-readable output, and must not be varied with `人間向け` or `可読`.

| title                 | preferred        | allowed | forbidden    |
| --------------------- | ---------------- | ------- | ------------ |
| theorem               | 定理             | —       | —            |
| proof                 | 証明             | —       | テスト; 検証 |
| subcommand            | サブコマンド     | —       | —            |
| argument              | 引数             | —       | —            |
| locale                | ロケール         | —       | 言語         |
| configuration profile | 設定プロファイル | —       | 設定ファイル |
| human-readable output | 人間が読める出力 | —       | —            |
| machine-readable      | 機械可読         | —       | —            |
| agent                 | エージェント     | —       | —            |
| renderer              | レンダラー       | —       | —            |
| paging                | ページング       | —       | —            |
| prompt                | プロンプト       | —       | —            |
| accessibility         | アクセシビリティ | —       | —            |
| wrapper               | ラッパー         | —       | —            |

_Table 23: Japanese terminology._

**Review status.** Draft; not reviewed by a native speaker. `subcommand`,
`argument`, and `locale` follow Netsuke's `ja` catalogue and glossary section,
and the address form follows the reference style guide as summarized there.
Every other row is a draft.

### Korean (`ko`)

**Register.** Korean uses the formal polite register (_hapnida_ style):
statements end in `-습니다` or `-ㅂ니다`. A summary or help entry that
describes an action ends that way; one that names a thing is a noun phrase. No
first or second person appears.

**Loan words and script.** Established loans are written in Hangul (`에이전트`,
`렌더러`, `프롬프트`, `로캘`). Product names and option values stay in Latin
script, and a particle attaches directly to a Latin name, as in `Cargo에`.
Because the right particle depends on whether the preceding word ends in a
consonant, a sentence never places a variable-form particle directly after a
placeable. Summaries and option help carry no final full stop.

**Hazards.** `정리` is the mathematical word for a theorem and a homonym of
"tidying up"; context settles it. `로캘` is the estate's spelling for a locale,
the one Microsoft uses, where `로케일` is also common.

| title                 | preferred                | allowed | forbidden    |
| --------------------- | ------------------------ | ------- | ------------ |
| theorem               | 정리                     | —       | —            |
| proof                 | 증명                     | —       | 테스트; 검증 |
| subcommand            | 하위 명령                | —       | —            |
| argument              | 인자                     | —       | —            |
| locale                | 로캘                     | —       | 언어         |
| configuration profile | 설정 프로필              | —       | 설정 파일    |
| human-readable output | 사람이 읽을 수 있는 출력 | —       | —            |
| machine-readable      | 기계가 읽을 수 있는      | —       | —            |
| agent                 | 에이전트                 | —       | —            |
| renderer              | 렌더러                   | —       | —            |
| paging                | 페이지 나누기            | —       | —            |
| prompt                | 프롬프트                 | —       | —            |
| accessibility         | 접근성                   | —       | —            |
| wrapper               | 래퍼                     | —       | —            |

_Table 24: Korean terminology._

**Review status.** Draft; not reviewed by a native speaker. `subcommand`,
`argument`, and `locale` follow Netsuke's `ko` catalogue and glossary section,
and the address form follows the reference style guide as summarized there.
Every other row is a draft.

### Norwegian Bokmål (`nb`)

**Register.** Bokmål addresses the reader as `du`; the formal `De` is obsolete.
Command summaries and option help use the imperative, as in `Skriv ut` and
`Slå av`, and parser errors are impersonal statements such as `Ukjent argument`.

**Loan words and script.** The catalogue uses moderate Bokmål forms. `wrapper`
and `renderer` are kept as loans; `utdata` and `inndata` are the native terms
for output and input. A genitive `s` attaches directly to a frozen name
(`theoremcs`, `Cargos`). Option values are joined with `eller`.

**Hazards.** `lokale` for a locale follows the estate precedent but is also the
ordinary noun for premises; a Bokmål reviewer may prefer `språkinnstilling`.
`ledetekst` is the established term for a prompt.

| title                 | preferred                           | allowed | forbidden         |
| --------------------- | ----------------------------------- | ------- | ----------------- |
| theorem               | `teorem`                            | —       | setning           |
| proof                 | bevis                               | —       | test              |
| subcommand            | underkommando                       | —       | —                 |
| argument              | argument                            | —       | —                 |
| locale                | `lokale`                            | —       | språk             |
| configuration profile | konfigurasjonsprofil                | —       | konfigurasjonsfil |
| human-readable output | `utdata som kan leses av mennesker` | —       | —                 |
| machine-readable      | maskinlesbar                        | —       | —                 |
| agent                 | agent                               | —       | —                 |
| renderer              | renderer                            | —       | —                 |
| paging                | sideinndeling                       | —       | —                 |
| prompt                | ledetekst                           | —       | —                 |
| accessibility         | tilgjengelighet                     | —       | —                 |
| wrapper               | wrapper                             | —       | —                 |

_Table 25: Norwegian Bokmål terminology._

**Review status.** Draft; not reviewed by a native speaker. `subcommand`,
`argument`, and `locale` follow Netsuke's `nb` catalogue and glossary section,
and the address form follows the reference style guide as summarized there.
Every other row is a draft.

### Dutch (`nl`)

**Register.** Dutch addresses the reader as `u` in technical text. Command
summaries and option help use the imperative, as in `Selecteer` and
`Schakel … uit`, and parser errors are impersonal statements such as
`Onbekend argument`.

**Loan words and script.** Dutch developer prose keeps `wrapper`, `renderer`,
`prompt`, `agent`, and `locale` as loans, and writes compounds solid
(`configuratieprofiel`, `opdrachtuitvoer`). A compound that joins a frozen name
to a Dutch word takes a hyphen (`Cargo-conventie`). Option values are joined
with `of`.

**Hazards.** `stelling` is the mathematical word for a theorem and also means a
proposition or a position; `theorema` is allowed where that would mislead.
`opdracht` is the estate's word for a command, where `commando` is also current.

| title                 | preferred                    | allowed  | forbidden           |
| --------------------- | ---------------------------- | -------- | ------------------- |
| theorem               | stelling                     | theorema | —                   |
| proof                 | bewijs                       | —        | test                |
| subcommand            | subopdracht                  | —        | —                   |
| argument              | argument                     | —        | —                   |
| locale                | locale                       | —        | taal                |
| configuration profile | configuratieprofiel          | —        | configuratiebestand |
| human-readable output | door mensen leesbare uitvoer | —        | —                   |
| machine-readable      | machineleesbaar              | —        | —                   |
| agent                 | agent                        | —        | —                   |
| renderer              | renderer                     | —        | —                   |
| paging                | paginering                   | —        | —                   |
| prompt                | prompt                       | —        | —                   |
| accessibility         | toegankelijkheid             | —        | —                   |
| wrapper               | wrapper                      | —        | —                   |

_Table 26: Dutch terminology._

**Review status.** Draft; not reviewed by a native speaker. `subcommand`,
`argument`, and `locale` follow Netsuke's `nl` catalogue and glossary section,
and the address form follows the reference style guide as summarized there.
Every other row is a draft.

### Polish (`pl`)

**Register.** Polish prefers impersonal constructions. Command summaries and
option help use the second person singular imperative, the ordinary form for a
command description, as in `Wypisz` and `Wyłącz`, and parser errors are
impersonal statements such as `Brak wymaganego argumentu`.

**Loan words and script.** Polish declines nouns, so a sentence keeps a frozen
name in a position that needs no ending (`z Cargo`, `poleceń theoremc`).
`emoji` is indeclinable. Option values are joined with `lub`.

**Hazards.** `dane wyjściowe` ("output data") is the established term for
output and is plural, so adjectives agree in the plural.
`ustawienia regionalne` is the established term for a locale; `lokalizacja`
means localization or a location and is not used.

| title                 | preferred                             | allowed | forbidden           |
| --------------------- | ------------------------------------- | ------- | ------------------- |
| theorem               | twierdzenie                           | —       | teoria              |
| proof                 | dowód                                 | —       | test                |
| subcommand            | podpolecenie                          | —       | —                   |
| argument              | argument                              | —       | —                   |
| locale                | ustawienia regionalne                 | —       | lokalizacja; język  |
| configuration profile | profil konfiguracji                   | —       | plik konfiguracyjny |
| human-readable output | dane wyjściowe czytelne dla człowieka | —       | —                   |
| machine-readable      | czytelny dla maszyn                   | —       | —                   |
| agent                 | agent                                 | —       | —                   |
| renderer              | moduł renderujący                     | —       | —                   |
| paging                | stronicowanie                         | —       | —                   |
| prompt                | monit                                 | —       | —                   |
| accessibility         | dostępność                            | —       | —                   |
| wrapper               | otoczka                               | —       | —                   |

_Table 27: Polish terminology._

**Review status.** Draft; not reviewed by a native speaker. `subcommand`,
`argument`, and `locale` follow Netsuke's `pl` catalogue and glossary section,
and the address form follows the reference style guide as summarized there.
Every other row is a draft.

### Portuguese, Brazil (`pt-BR`)

**Register.** Brazilian Portuguese addresses the reader as `você`, usually left
implicit. Command summaries and option help use the infinitive, as in `Emitir`
and `Desabilitar`, and parser errors are impersonal statements such as
`Argumento desconhecido`.

**Loan words and script.** Brazilian developer prose keeps `wrapper` and
`prompt` as loans. Product names take the masculine article (`do Cargo`,
`do theoremc`). Option values are joined with `ou`.

**Hazards.** `prova` is the term Brazilian formal-methods writing uses for a
proof, though it also means an exam; `demonstração` is allowed. This locale
differs from `pt-PT` in vocabulary and spelling: `arquivo` not `ficheiro`,
`aplicativo` not `aplicação`, `desabilitar` not `desativar`, `localidade` not
`definições regionais`, and `padrão` not `predefinição`.

| title                 | preferred                 | allowed      | forbidden               |
| --------------------- | ------------------------- | ------------ | ----------------------- |
| theorem               | teorema                   | —            | —                       |
| proof                 | prova                     | demonstração | teste                   |
| subcommand            | subcomando                | —            | —                       |
| argument              | argumento                 | —            | —                       |
| locale                | localidade                | —            | idioma                  |
| configuration profile | perfil de configuração    | —            | arquivo de configuração |
| human-readable output | saída legível por pessoas | —            | —                       |
| machine-readable      | legível por máquina       | —            | —                       |
| agent                 | agente                    | —            | —                       |
| renderer              | renderizador              | —            | —                       |
| paging                | paginação                 | —            | —                       |
| prompt                | prompt                    | —            | —                       |
| accessibility         | acessibilidade            | —            | —                       |
| wrapper               | wrapper                   | —            | —                       |

_Table 28: Portuguese, Brazil terminology._

**Review status.** Draft; not reviewed by a native speaker. `subcommand`,
`argument`, and `locale` follow Netsuke's `pt-BR` catalogue and glossary
section, and the address form follows the reference style guide as summarized
there. Every other row is a draft.

### Portuguese, Portugal (`pt-PT`)

**Register.** European Portuguese avoids `você`, which reads as blunt. Command
summaries and option help use the infinitive, as in `Emitir` and `Desativar`,
and parser errors are impersonal statements.

**Loan words and script.** Product names take the masculine article
(`do Cargo`). `wrapper` is kept as a loan; a prompt is `pedido de entrada`.
Option values are joined with `ou`.

**Hazards.** The catalogue uses `demonstração` for a proof, the term of
Portuguese mathematics, with `prova` allowed. This locale differs from `pt-BR`:
`ficheiro`, `aplicação`, `desativar`, `definições regionais`, and
`predefinição`. Do not copy one catalogue into the other.

| title                 | preferred                 | allowed | forbidden                |
| --------------------- | ------------------------- | ------- | ------------------------ |
| theorem               | teorema                   | —       | —                        |
| proof                 | demonstração              | prova   | teste                    |
| subcommand            | subcomando                | —       | —                        |
| argument              | argumento                 | —       | —                        |
| locale                | definições regionais      | —       | idioma                   |
| configuration profile | perfil de configuração    | —       | ficheiro de configuração |
| human-readable output | saída legível por pessoas | —       | —                        |
| machine-readable      | legível por máquinas      | —       | —                        |
| agent                 | agente                    | —       | —                        |
| renderer              | renderizador              | —       | —                        |
| paging                | paginação                 | —       | —                        |
| prompt                | pedido de entrada         | —       | —                        |
| accessibility         | acessibilidade            | —       | —                        |
| wrapper               | wrapper                   | —       | —                        |

_Table 29: Portuguese, Portugal terminology._

**Review status.** Draft; not reviewed by a native speaker. `subcommand`,
`argument`, and `locale` follow Netsuke's `pt-PT` catalogue and glossary
section, and the address form follows the reference style guide as summarized
there. Every other row is a draft.

### Romanian (`ro`)

**Register.** Romanian addresses the reader in the formal second person plural
(`dumneavoastră`). Command summaries and option help use the third person
singular present, which describes what the option does, as in `Emite` and
`Dezactivează`, following the estate precedent. Parser errors are impersonal
statements such as `Lipsește subcomanda`.

**Loan words and script.** Romanian is written with comma-below letters (`ș`,
`ț`), never the cedilla forms. `emoji` is invariable. Product names keep their
form and are not given the enclitic article; `rădăcina comenzilor theoremc`
avoids it. Option values are joined with `sau`.

**Hazards.** `configurație regională` renders a locale, because `localizare`
means localization. `motor de redare` renders "renderer". `demonstrație` is the
mathematical word for a proof; `dovadă` is evidence.

| title                 | preferred                             | allowed | forbidden               |
| --------------------- | ------------------------------------- | ------- | ----------------------- |
| theorem               | teoremă                               | —       | teorie                  |
| proof                 | demonstrație                          | —       | dovadă; test            |
| subcommand            | subcomandă                            | —       | —                       |
| argument              | argument                              | —       | —                       |
| locale                | configurație regională                | —       | localizare; limbă       |
| configuration profile | `profil de configurare`               | —       | `fișier de configurare` |
| human-readable output | ieșire care poate fi citită de oameni | —       | —                       |
| machine-readable      | care poate fi prelucrat automat       | —       | —                       |
| agent                 | agent                                 | —       | —                       |
| renderer              | motor de redare                       | —       | —                       |
| paging                | paginare                              | —       | —                       |
| prompt                | solicitare                            | —       | —                       |
| accessibility         | accesibilitate                        | —       | —                       |
| wrapper               | înveliș                               | —       | —                       |

_Table 30: Romanian terminology._

**Review status.** Draft; not reviewed by a native speaker. `subcommand`,
`argument`, and `locale` follow Netsuke's `ro` catalogue and glossary section,
and the address form follows the reference style guide as summarized there.
Every other row is a draft.

### Russian (`ru`)

**Register.** Russian addresses the reader as lower-case `вы`. Command
summaries and option help use the infinitive, as in `Вывести` and `Отключить`,
and parser errors are impersonal statements such as `Неизвестный аргумент`.

**Loan words and script.** Product names and option values stay in Latin script
and are not declined; a sentence keeps them where no ending is needed. The
catalogue writes `ё` where the word has it (`обёртка`, `объединённые`).
`эмодзи` is indeclinable. Option values are joined with `или`.

**Hazards.** `специальные возможности` is the established term for
accessibility in Russian software, where a literal `доступность` reads as
availability. `локаль` is the established loan for a locale. `доказательство`
means both proof and evidence; context settles it.

| title                 | preferred               | allowed | forbidden         |
| --------------------- | ----------------------- | ------- | ----------------- |
| theorem               | теорема                 | —       | теория            |
| proof                 | доказательство          | —       | тест; проверка    |
| subcommand            | подкоманда              | —       | —                 |
| argument              | аргумент                | —       | —                 |
| locale                | локаль                  | —       | язык              |
| configuration profile | профиль конфигурации    | —       | файл конфигурации |
| human-readable output | человекочитаемый вывод  | —       | —                 |
| machine-readable      | машиночитаемый          | —       | —                 |
| agent                 | агент                   | —       | —                 |
| renderer              | средство отрисовки      | —       | —                 |
| paging                | постраничный просмотр   | —       | —                 |
| prompt                | запрос                  | —       | —                 |
| accessibility         | специальные возможности | —       | доступность       |
| wrapper               | обёртка                 | —       | —                 |

_Table 31: Russian terminology._

**Review status.** Draft; not reviewed by a native speaker. `subcommand`,
`argument`, and `locale` follow Netsuke's `ru` catalogue and glossary section,
and the address form follows the reference style guide as summarized there.
Every other row is a draft.

### Swedish (`sv`)

**Register.** Swedish addresses the reader as `du`. Command summaries and
option help use the imperative, as in `Skriv ut` and `Inaktivera`, and parser
errors are impersonal statements such as `Okänt argument`.

**Loan words and script.** Swedish developer prose keeps `wrapper` and `policy`
as loans, and uses `utdata` and `indata` for output and input. A genitive `s`
attaches directly to a frozen name (`theoremcs`, `Cargos`). Option values are
joined with `eller`.

**Hazards.** The mathematical word `sats` also means a sentence and a kit, so
the catalogue uses `teorem`. `lokal` for a locale follows the estate precedent
but is also the ordinary word for premises.

| title                 | preferred                           | allowed | forbidden         |
| --------------------- | ----------------------------------- | ------- | ----------------- |
| theorem               | `teorem`                            | —       | sats              |
| proof                 | bevis                               | —       | test              |
| subcommand            | underkommando                       | —       | —                 |
| argument              | argument                            | —       | —                 |
| locale                | `lokal`                             | —       | språk             |
| configuration profile | konfigurationsprofil                | —       | konfigurationsfil |
| human-readable output | `utdata som kan läsas av människor` | —       | —                 |
| machine-readable      | maskinläsbar                        | —       | —                 |
| agent                 | agent                               | —       | —                 |
| renderer              | renderare                           | —       | —                 |
| paging                | sidvisning                          | —       | —                 |
| prompt                | fråga                               | —       | —                 |
| accessibility         | tillgänglighet                      | —       | —                 |
| wrapper               | wrapper                             | —       | —                 |

_Table 32: Swedish terminology._

**Review status.** Draft; not reviewed by a native speaker. `subcommand`,
`argument`, and `locale` follow Netsuke's `sv` catalogue and glossary section,
and the address form follows the reference style guide as summarized there.
Every other row is a draft.

### Thai (`th`)

**Register.** Thai addresses the reader as `คุณ`, but the catalogue omits the
pronoun and the polite particles, as written technical Thai does. Command
summaries and option help open with the verb, as in `แสดง` and `ปิดใช้`, and
parser errors are plain statements.

**Loan words and script.** Thai is written without spaces between words; a
space marks a break between clauses and separates Thai from Latin text. Thai
sentences take no full stop. Established loans are transliterated (`อาร์กิวเมนต์`,
`เอเจนต์`, `พรอมต์`, `โลแคล`), and product names and option values stay in Latin
script. Option values are joined with `หรือ`.

**Hazards.** `การช่วยการเข้าถึง` is the established term for accessibility as a
feature, where the bare `การเข้าถึง` means access. `ทฤษฎีบท` is a theorem; `ทฤษฎี`
is a theory.

<!-- MD060 is disabled for this table only. The formatter (mdtablefix) and the
rule measure combining marks differently, so no padding satisfies both. -->
<!-- markdownlint-disable MD060 -->

| title                 | preferred        | allowed | forbidden |
| --------------------- | ---------------- | ------- | --------- |
| theorem               | ทฤษฎีบท           | —       | ทฤษฎี      |
| proof                 | การพิสูจน์          | —       | การทดสอบ  |
| subcommand            | คำสั่งย่อย          | —       | —         |
| argument              | อาร์กิวเมนต์        | —       | —         |
| locale                | โลแคล            | —       | ภาษา      |
| configuration profile | โปรไฟล์การตั้งค่า    | —       | ไฟล์ตั้งค่า   |
| human-readable output | เอาต์พุตที่มนุษย์อ่านได้ | —       | —         |
| machine-readable      | เครื่องอ่านได้       | —       | —         |
| agent                 | เอเจนต์           | —       | —         |
| renderer              | ตัวเรนเดอร์        | —       | —         |
| paging                | การแบ่งหน้า        | —       | —         |
| prompt                | พรอมต์            | —       | —         |
| accessibility         | การช่วยการเข้าถึง   | —       | การเข้าถึง  |
| wrapper               | ตัวห่อหุ้ม           | —       | —         |

<!-- markdownlint-enable MD060 -->

_Table 33: Thai terminology._

**Review status.** Draft; not reviewed by a native speaker. `subcommand`,
`argument`, and `locale` follow Netsuke's `th` catalogue and glossary section,
and the address form follows the reference style guide as summarized there.
Every other row is a draft.

### Turkish (`tr`)

**Register.** Turkish addresses the reader as `siz`. Command summaries and
option help end in the bare verb stem, as in `üret` and `seç`, following the
estate precedent for option descriptions, and summaries that name a thing are
noun phrases. Parser errors are plain statements such as `Alt komut eksik`.

**Loan words and script.** Turkish attaches suffixes to names with an apostrophe
(`Cargo'nun`, `theoremc'nin`); the name before the apostrophe is unchanged.
Turkish casing distinguishes dotted and dotless `i`, so frozen text is never
re-cased. `emoji` is unchanged. Option values are joined with `veya`.

**Hazards.** `bağımsız değişken` is the estate's term for a command-line
argument, as Microsoft uses it; it also means an independent variable in
mathematics, which matters in a tool about proofs, and a Turkish reviewer
should weigh the loan `argüman`. `aracı` renders a software agent; `ajan`
suggests a spy.

| title                 | preferred                         | allowed | forbidden            |
| --------------------- | --------------------------------- | ------- | -------------------- |
| theorem               | `teorem`                          | —       | teori                |
| proof                 | kanıt                             | ispat   | test                 |
| subcommand            | alt komut                         | —       | —                    |
| argument              | bağımsız değişken                 | —       | —                    |
| locale                | yerel ayar                        | —       | dil                  |
| configuration profile | yapılandırma profili              | —       | yapılandırma dosyası |
| human-readable output | insan tarafından okunabilir çıktı | —       | —                    |
| machine-readable      | makinece okunabilir               | —       | —                    |
| agent                 | aracı                             | —       | ajan                 |
| renderer              | görüntüleyici                     | —       | —                    |
| paging                | sayfalama                         | —       | —                    |
| prompt                | istem                             | —       | —                    |
| accessibility         | erişilebilirlik                   | —       | —                    |
| wrapper               | sarmalayıcı                       | —       | —                    |

_Table 34: Turkish terminology._

**Review status.** Draft; not reviewed by a native speaker. `subcommand`,
`argument`, and `locale` follow Netsuke's `tr` catalogue and glossary section,
and the address form follows the reference style guide as summarized there.
Every other row is a draft.

### Ukrainian (`uk`)

**Register.** Ukrainian addresses the reader as lower-case `ви`. Command
summaries and option help use the infinitive, as in `Вивести` and `Вимкнути`,
and parser errors are impersonal statements such as `Невідомий аргумент`.

**Loan words and script.** The apostrophe in Ukrainian words is U+2019, as in
`об’єднаних`, following the estate catalogues. Product names and option values
stay in Latin script and are not declined. The preposition alternates between
`у` and `в` by sound (`у Cargo`). Option values are joined with `або`.

**Hazards.** `доведення` is a mathematical proof; `доказ` is a piece of
evidence, and is forbidden for a proof. Ukrainian is not Russian respelt:
`застосунок` not `додаток`, `вивід` not `вивод`, and `машиночитний` not a
calque of the Russian form.

| title                 | preferred                            | allowed | forbidden         |
| --------------------- | ------------------------------------ | ------- | ----------------- |
| theorem               | теорема                              | —       | теорія            |
| proof                 | доведення                            | —       | доказ; тест       |
| subcommand            | підкоманда                           | —       | —                 |
| argument              | аргумент                             | —       | —                 |
| locale                | локаль                               | —       | мова              |
| configuration profile | профіль конфігурації                 | —       | файл конфігурації |
| human-readable output | вивід, придатний для читання людиною | —       | —                 |
| machine-readable      | машиночитний                         | —       | —                 |
| agent                 | агент                                | —       | —                 |
| renderer              | засіб відтворення                    | —       | —                 |
| paging                | посторінковий перегляд               | —       | —                 |
| prompt                | запит                                | —       | —                 |
| accessibility         | доступність                          | —       | —                 |
| wrapper               | обгортка                             | —       | —                 |

_Table 35: Ukrainian terminology._

**Review status.** Draft; not reviewed by a native speaker. `subcommand`,
`argument`, and `locale` follow Netsuke's `uk` catalogue and glossary section,
and the address form follows the reference style guide as summarized there.
Every other row is a draft.

### Vietnamese (`vi`)

**Register.** Vietnamese addresses the reader as `bạn`, but the catalogue omits
the pronoun. Command summaries and option help open with the verb, as in `Xuất`
and `Tắt`, and parser errors are plain statements such as `Thiếu lệnh con`.

**Loan words and script.** Vietnamese technical writing translates most terms
with Sino-Vietnamese compounds (`định lý`, `cấu hình`, `trợ năng`) and keeps a
few loans (`terminal`). Product names and option values stay in Latin script
without tone marks. Option values are joined with `hoặc`.

**Hazards.** `tác tử` is the term for a software agent; `đại lý` is a sales
agent. `miền địa phương` for a locale follows the estate precedent.
`chứng minh` is both the noun and the verb for proving.

| title                 | preferred                    | allowed | forbidden    |
| --------------------- | ---------------------------- | ------- | ------------ |
| theorem               | định lý                      | —       | lý thuyết    |
| proof                 | chứng minh                   | —       | kiểm thử     |
| subcommand            | lệnh con                     | —       | —            |
| argument              | đối số                       | —       | —            |
| locale                | miền địa phương              | —       | ngôn ngữ     |
| configuration profile | hồ sơ cấu hình               | —       | tệp cấu hình |
| human-readable output | đầu ra mà con người đọc được | —       | —            |
| machine-readable      | máy đọc được                 | —       | —            |
| agent                 | tác tử                       | —       | đại lý       |
| renderer              | trình kết xuất               | —       | —            |
| paging                | phân trang                   | —       | —            |
| prompt                | lời nhắc                     | —       | —            |
| accessibility         | trợ năng                     | —       | —            |
| wrapper               | lớp bọc                      | —       | —            |

_Table 36: Vietnamese terminology._

**Review status.** Draft; not reviewed by a native speaker. `subcommand`,
`argument`, and `locale` follow Netsuke's `vi` catalogue and glossary section,
and the address form follows the reference style guide as summarized there.
Every other row is a draft.

### Chinese, Simplified (`zh-Hans`)

**Register.** Simplified Chinese follows mainland usage and addresses the
reader as `你`, though the catalogue omits the pronoun. Command summaries and
option help open with the verb, as in `输出` and `禁用`, and parser errors are
plain statements.

**Loan words and script.** Full-width punctuation is used (`：`, `；`, `、`),
and the enumeration comma separates listed values. A space separates Chinese
text from a Latin name or a literal, as the estate catalogues have it.
Summaries and option help carry no final `。`.

**Hazards.** Vendor glossaries render both "configuration file" and "profile" as
`配置文件`. theoremc keeps them apart: a configuration file is `配置文件` and
a configuration profile is `配置档案`. A software agent is `智能体`, the
current mainland term; `代理` is allowed but also means a proxy. This catalogue
is not `zh-Hant` in simplified characters; the two differ in vocabulary.

| title                 | preferred    | allowed | forbidden  |
| --------------------- | ------------ | ------- | ---------- |
| theorem               | 定理         | —       | 理论       |
| proof                 | 证明         | —       | 测试; 验证 |
| subcommand            | 子命令       | —       | —          |
| argument              | 参数         | —       | —          |
| locale                | 区域设置     | —       | 语言       |
| configuration profile | 配置档案     | —       | 配置文件   |
| human-readable output | 人类可读输出 | —       | —          |
| machine-readable      | 机器可读     | —       | —          |
| agent                 | 智能体       | 代理    | —          |
| renderer              | 渲染器       | —       | —          |
| paging                | 分页         | —       | —          |
| prompt                | 提示         | —       | —          |
| accessibility         | 无障碍       | —       | —          |
| wrapper               | 包装器       | —       | —          |

_Table 37: Chinese, Simplified terminology._

**Review status.** Draft; not reviewed by a native speaker. `subcommand`,
`argument`, and `locale` follow Netsuke's `zh-Hans` catalogue and glossary
section, and the address form follows the reference style guide as summarized
there. Every other row is a draft.

### Chinese, Traditional (`zh-Hant`)

**Register.** Traditional Chinese follows Taiwan's software register and
addresses the reader as `您`, though the catalogue omits the pronoun. Command
summaries and option help open with the verb, as in `輸出` and `停用`, and
parser errors are plain statements.

**Loan words and script.** Full-width punctuation is used, and a space
separates Chinese text from a Latin name or a literal. Vocabulary is Taiwan's,
not converted mainland usage: `引數` not `參數` for a command-line argument,
`設定` not `配置`, `終端機` not `終端`, `應用程式` not `應用程序`, `停用` not
`禁用`, and `預設` not `默認`.

**Hazards.** The estate uses `設定檔` for a configuration file, and Taiwan's
vendor glossaries use the same word for a profile. theoremc keeps them apart
with `設定描述檔` for a configuration profile; this is a draft that a Taiwan
reviewer should confirm. `轉譯器` renders "renderer". `上下文` is used for
"context", where vendor glossaries prefer `內容`, which reads as "content".

| title                 | preferred    | allowed | forbidden  |
| --------------------- | ------------ | ------- | ---------- |
| theorem               | 定理         | —       | 理論       |
| proof                 | 證明         | —       | 測試; 驗證 |
| subcommand            | 子命令       | —       | —          |
| argument              | 引數         | —       | 參數       |
| locale                | 地區設定     | —       | 語言       |
| configuration profile | 設定描述檔   | —       | 設定檔     |
| human-readable output | 人類可讀輸出 | —       | —          |
| machine-readable      | 機器可讀     | —       | —          |
| agent                 | 代理程式     | —       | —          |
| renderer              | 轉譯器       | —       | —          |
| paging                | 分頁         | —       | —          |
| prompt                | 提示         | —       | —          |
| accessibility         | 無障礙       | —       | —          |
| wrapper               | 包裝器       | —       | —          |

_Table 38: Chinese, Traditional terminology._

**Review status.** Draft; not reviewed by a native speaker. `subcommand`,
`argument`, and `locale` follow Netsuke's `zh-Hant` catalogue and glossary
section, and the address form follows the reference style guide as summarized
there. Every other row is a draft.

## Maintenance

A terminology change is a change to this document and to every catalogue that
uses the term, made in one commit.

1. State the proposed form, the locale, and the evidence: a reviewer's
   decision, a reference style guide, or usage in comparable software.
2. Change the locale's table. If the old form would now mislead, add it to
   `forbidden`; otherwise remove it.
3. Search that locale's catalogue for the old form and update each message.
   Inflected forms will not match a plain search, so read every message that
   concerns the concept.
4. Update the locale's review status when a native speaker has reviewed the
   section, naming the scope of the review.
5. Run the checks in the translator's guide's
   [validation section](translators-guide.md#10-validation-during-build-and-continuous-integration-ci).

A change to a source term in Tables 1 to 4 affects every locale. Record it in
the pull request, and check each locale table for a row with that title.

When a source message first uses a term listed under
[open terminology decisions](#open-terminology-decisions), move the term into
each locale table in the same change that adds the message, and mark each new
row as a draft in that locale's review status until it is reviewed.

Adding a locale adds a section here; the translator's guide's
[locale workflow](translators-guide.md#7-adding-or-updating-a-locale) gives the
steps.
