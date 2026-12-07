# Messages for `cargo theorem` in the `sv` locale.
#
# Every key is derived from the command definitions; never rename one.
# Comments stay in English in every catalogue. Text in backticks and
# placeables such as { $argument } must survive unchanged.
# See docs/translators-guide.md before editing.

# Command summaries.
cargo-theorem-about = Yttre wrapper som följer Cargos konvention för argument till externa underkommandon
cargo-theorem-theorem-about = theoremcs Cargo-integrerade kommandorot
cargo-theorem-theorem-context-about = Skriv ut den kompakta, versionerade kommandokontexten för agenter

# Help for the options that every command accepts.
cargo-theorem-theorem-args-color-help = Önskad färgpolicy: `auto`, `always` eller `never`
cargo-theorem-theorem-args-emoji-help = Önskad emojipolicy: `auto`, `always` eller `never`
cargo-theorem-theorem-args-progress-help = Önskad förloppsvisning: `auto`, `always` eller `never`
cargo-theorem-theorem-args-accessibility-help = Önskad tillgänglighetspolicy: `auto`, `on` eller `off`
cargo-theorem-theorem-args-width-help = Önskad terminalbredd; utan värde används renderarens standardvärde
cargo-theorem-theorem-args-locale-help = Begärd lokal för kommandoutdata som kan läsas av människor
cargo-theorem-theorem-args-config_path-help = Explicit konfigurationssökväg, som hålls utanför de sammanslagna programinställningarna
cargo-theorem-theorem-args-quiet-help = Undertryck icke väsentlig utdata som kan läsas av människor
cargo-theorem-theorem-args-verbose-help = Öka diagnostikens detaljnivå i utdata som kan läsas av människor
cargo-theorem-theorem-args-no_input-help = Inaktivera frågor för kommandon som stöder interaktion
cargo-theorem-theorem-args-plain-help = Inaktivera dekorativa inslag i utdata som kan läsas av människor
cargo-theorem-theorem-args-no_pager-help = Inaktivera sidvisning av utdata som kan läsas av människor
cargo-theorem-theorem-args-profile-help = Välj en namngiven konfigurationsprofil

# Help for the options of `cargo theorem context`.
cargo-theorem-theorem-context-args-json-help = Skriv ut det maskinläsbara agentkontextdokumentet

# Command-line parser errors. Every variable is an opaque string.
clap-error-missing-argument = Obligatoriskt argument saknas: { $argument }
clap-error-unknown-argument = Okänt argument: { $argument }
clap-error-invalid-value = Ogiltigt värde för { $argument }: { $value }
clap-error-missing-subcommand = Underkommando saknas. Tillgängliga val: { $valid_subcommands }
