# Messages for `cargo theorem` in the `cs` locale.
#
# Every key is derived from the command definitions; never rename one.
# Comments stay in English in every catalogue. Text in backticks and
# placeables such as { $argument } must survive unchanged.
# See docs/translators-guide.md before editing.

# Command summaries.
cargo-theorem-about = Vnější obálka odpovídající konvenci nástroje Cargo pro argumenty externích podpříkazů
cargo-theorem-theorem-about = Kořen příkazů theoremc integrovaný do nástroje Cargo
cargo-theorem-theorem-context-about = Vypsat kompaktní verzovaný kontext příkazů pro agenty

# Help for the options that every command accepts.
cargo-theorem-theorem-args-color-help = Preferovaná zásada barev: `auto`, `always` nebo `never`
cargo-theorem-theorem-args-emoji-help = Preferovaná zásada emodži: `auto`, `always` nebo `never`
cargo-theorem-theorem-args-progress-help = Preferované zobrazení průběhu: `auto`, `always` nebo `never`
cargo-theorem-theorem-args-accessibility-help = Preferovaná zásada přístupnosti: `auto`, `on` nebo `off`
cargo-theorem-theorem-args-width-help = Preferovaná šířka terminálu; není-li hodnota zadána, použije se výchozí hodnota vykreslovače
cargo-theorem-theorem-args-locale-help = Národní prostředí požadované pro výstup příkazů čitelný pro člověka
cargo-theorem-theorem-args-config_path-help = Explicitní cesta ke konfiguraci, která se nezahrnuje do sloučeného nastavení aplikace
cargo-theorem-theorem-args-quiet-help = Potlačit výstup čitelný pro člověka, který není nezbytný
cargo-theorem-theorem-args-verbose-help = Zvýšit podrobnost diagnostiky ve výstupu čitelném pro člověka
cargo-theorem-theorem-args-no_input-help = Zakázat výzvy u příkazů, které podporují interakci
cargo-theorem-theorem-args-plain-help = Zakázat dekorativní prvky výstupu čitelného pro člověka
cargo-theorem-theorem-args-no_pager-help = Zakázat stránkování výstupu čitelného pro člověka
cargo-theorem-theorem-args-profile-help = Vybrat pojmenovaný konfigurační profil

# Help for the options of `cargo theorem context`.
cargo-theorem-theorem-context-args-json-help = Vypsat strojově čitelný dokument s kontextem pro agenty

# Command-line parser errors. Every variable is an opaque string.
clap-error-missing-argument = Chybí povinný argument: { $argument }
clap-error-unknown-argument = Neznámý argument: { $argument }
clap-error-invalid-value = Neplatná hodnota argumentu { $argument }: { $value }
clap-error-missing-subcommand = Chybí podpříkaz. Dostupné možnosti: { $valid_subcommands }
