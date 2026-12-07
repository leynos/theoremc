# Messages for `cargo theorem` in the `da` locale.
#
# Every key is derived from the command definitions; never rename one.
# Comments stay in English in every catalogue. Text in backticks and
# placeables such as { $argument } must survive unchanged.
# See docs/translators-guide.md before editing.

# Command summaries.
cargo-theorem-about = Ydre wrapper, der følger Cargos konvention for argumenter til eksterne underkommandoer
cargo-theorem-theorem-about = theoremcs Cargo-integrerede kommandorod
cargo-theorem-theorem-context-about = Udskriv den kompakte, versionerede kommandokontekst til agenter

# Help for the options that every command accepts.
cargo-theorem-theorem-args-color-help = Foretrukken farvepolitik: `auto`, `always` eller `never`
cargo-theorem-theorem-args-emoji-help = Foretrukken emojipolitik: `auto`, `always` eller `never`
cargo-theorem-theorem-args-progress-help = Foretrukken visning af fremdrift: `auto`, `always` eller `never`
cargo-theorem-theorem-args-accessibility-help = Foretrukken tilgængelighedspolitik: `auto`, `on` eller `off`
cargo-theorem-theorem-args-width-help = Foretrukken terminalbredde; uden en værdi bruges rendererens standard
cargo-theorem-theorem-args-locale-help = Ønsket landestandard for menneskeligt læsbart kommandooutput
cargo-theorem-theorem-args-config_path-help = Eksplicit konfigurationssti, som holdes uden for de flettede programindstillinger
cargo-theorem-theorem-args-quiet-help = Undertryk ikke-væsentligt menneskeligt læsbart output
cargo-theorem-theorem-args-verbose-help = Øg diagnosticeringsdetaljerne i menneskeligt læsbart output
cargo-theorem-theorem-args-no_input-help = Deaktivér prompter for kommandoer, der understøtter interaktion
cargo-theorem-theorem-args-plain-help = Deaktivér dekorative elementer i menneskeligt læsbart output
cargo-theorem-theorem-args-no_pager-help = Deaktivér sideinddeling af menneskeligt læsbart output
cargo-theorem-theorem-args-profile-help = Vælg en navngiven konfigurationsprofil

# Help for the options of `cargo theorem context`.
cargo-theorem-theorem-context-args-json-help = Udskriv det maskinlæsbare agentkontekstdokument

# Command-line parser errors. Every variable is an opaque string.
clap-error-missing-argument = Manglende påkrævet argument: { $argument }
clap-error-unknown-argument = Ukendt argument: { $argument }
clap-error-invalid-value = Ugyldig værdi til { $argument }: { $value }
clap-error-missing-subcommand = Manglende underkommando. Tilgængelige valg: { $valid_subcommands }
