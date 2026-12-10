# Messages for `cargo theorem` in the `nl` locale.
#
# Every key is derived from the command definitions; never rename one.
# Comments stay in English in every catalogue. Text in backticks and
# placeables such as { $argument } must survive unchanged.
# See docs/translators-guide.md before editing.

# Command summaries.
cargo-theorem-about = Buitenste wrapper volgens de Cargo-conventie voor argumenten van externe subopdrachten
cargo-theorem-theorem-about = Cargo-eigen opdrachtbasis van theoremc
cargo-theorem-theorem-context-about = Geef de compacte, van een versie voorziene opdrachtcontext voor agents

# Help for the options that every command accepts.
cargo-theorem-theorem-args-color-help = Voorkeursbeleid voor kleur: `auto`, `always` of `never`
cargo-theorem-theorem-args-emoji-help = Voorkeursbeleid voor emoji: `auto`, `always` of `never`
cargo-theorem-theorem-args-progress-help = Voorkeursweergave van voortgang: `auto`, `always` of `never`
cargo-theorem-theorem-args-accessibility-help = Voorkeursbeleid voor toegankelijkheid: `auto`, `on` of `off`
cargo-theorem-theorem-args-width-help = Voorkeursbreedte van de terminal; zonder waarde geldt de standaardwaarde van de renderer
cargo-theorem-theorem-args-locale-help = Gevraagde locale voor door mensen leesbare opdrachtuitvoer
cargo-theorem-theorem-args-config_path-help = Expliciet configuratiepad, buiten de samengevoegde toepassingsinstellingen gehouden
cargo-theorem-theorem-args-quiet-help = Onderdruk niet-essentiële, door mensen leesbare uitvoer
cargo-theorem-theorem-args-verbose-help = Verhoog het diagnostische detailniveau van door mensen leesbare uitvoer
cargo-theorem-theorem-args-no_input-help = Schakel prompts uit voor opdrachten die interactie ondersteunen
cargo-theorem-theorem-args-plain-help = Schakel decoratieve elementen in door mensen leesbare uitvoer uit
cargo-theorem-theorem-args-no_pager-help = Schakel paginering van door mensen leesbare uitvoer uit
cargo-theorem-theorem-args-profile-help = Selecteer een benoemd configuratieprofiel

# Help for the options of `cargo theorem context`.
cargo-theorem-theorem-context-args-json-help = Geef het machineleesbare agentcontextdocument

# Command-line parser errors. Every variable is an opaque string.
clap-error-missing-argument = Verplicht argument ontbreekt: { $argument }
clap-error-unknown-argument = Onbekend argument: { $argument }
clap-error-invalid-value = Ongeldige waarde voor { $argument }: { $value }
clap-error-missing-subcommand = Subopdracht ontbreekt. Beschikbare opties: { $valid_subcommands }
