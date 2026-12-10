# Messages for `cargo theorem` in the `nb` locale.
#
# Every key is derived from the command definitions; never rename one.
# Comments stay in English in every catalogue. Text in backticks and
# placeables such as { $argument } must survive unchanged.
# See docs/translators-guide.md before editing.

# Command summaries.
cargo-theorem-about = Ytre wrapper som følger Cargos konvensjon for argumenter til eksterne underkommandoer
cargo-theorem-theorem-about = theoremcs Cargo-integrerte kommandorot
cargo-theorem-theorem-context-about = Skriv ut den kompakte, versjonerte kommandokonteksten for agenter

# Help for the options that every command accepts.
cargo-theorem-theorem-args-color-help = Foretrukket fargeregel: `auto`, `always` eller `never`
cargo-theorem-theorem-args-emoji-help = Foretrukket emojiregel: `auto`, `always` eller `never`
cargo-theorem-theorem-args-progress-help = Foretrukket visning av framdrift: `auto`, `always` eller `never`
cargo-theorem-theorem-args-accessibility-help = Foretrukket tilgjengelighetsregel: `auto`, `on` eller `off`
cargo-theorem-theorem-args-width-help = Foretrukket terminalbredde; uten verdi brukes standardverdien til rendereren
cargo-theorem-theorem-args-locale-help = Ønsket lokale for kommandoutdata som kan leses av mennesker
cargo-theorem-theorem-args-config_path-help = Eksplisitt konfigurasjonssti, holdt utenfor de sammenslåtte programinnstillingene
cargo-theorem-theorem-args-quiet-help = Undertrykk uvesentlige utdata som kan leses av mennesker
cargo-theorem-theorem-args-verbose-help = Øk detaljnivået for diagnostikk i utdata som kan leses av mennesker
cargo-theorem-theorem-args-no_input-help = Slå av ledetekster for kommandoer som støtter interaksjon
cargo-theorem-theorem-args-plain-help = Slå av dekorative elementer i utdata som kan leses av mennesker
cargo-theorem-theorem-args-no_pager-help = Slå av sideinndeling av utdata som kan leses av mennesker
cargo-theorem-theorem-args-profile-help = Velg en navngitt konfigurasjonsprofil

# Help for the options of `cargo theorem context`.
cargo-theorem-theorem-context-args-json-help = Skriv ut det maskinlesbare agentkontekstdokumentet

# Command-line parser errors. Every variable is an opaque string.
clap-error-missing-argument = Mangler påkrevd argument: { $argument }
clap-error-unknown-argument = Ukjent argument: { $argument }
clap-error-invalid-value = Ugyldig verdi for { $argument }: { $value }
clap-error-missing-subcommand = Mangler underkommando. Tilgjengelige valg: { $valid_subcommands }
