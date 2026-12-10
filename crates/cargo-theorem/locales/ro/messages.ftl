# Messages for `cargo theorem` in the `ro` locale.
#
# Every key is derived from the command definitions; never rename one.
# Comments stay in English in every catalogue. Text in backticks and
# placeables such as { $argument } must survive unchanged.
# See docs/translators-guide.md before editing.

# Command summaries.
cargo-theorem-about = Înveliș exterior conform convenției Cargo pentru argumentele subcomenzilor externe
cargo-theorem-theorem-about = Rădăcina comenzilor theoremc, integrată în Cargo
cargo-theorem-theorem-context-about = Emite contextul de comenzi pentru agenți, compact și versionat

# Help for the options that every command accepts.
cargo-theorem-theorem-args-color-help = Politica de culoare preferată: `auto`, `always` sau `never`
cargo-theorem-theorem-args-emoji-help = Politica pentru emoji preferată: `auto`, `always` sau `never`
cargo-theorem-theorem-args-progress-help = Afișarea preferată a progresului: `auto`, `always` sau `never`
cargo-theorem-theorem-args-accessibility-help = Politica de accesibilitate preferată: `auto`, `on` sau `off`
cargo-theorem-theorem-args-width-help = Lățimea preferată a terminalului; în lipsa unei valori se folosește valoarea implicită a motorului de redare
cargo-theorem-theorem-args-locale-help = Configurația regională solicitată pentru ieșirea comenzilor care poate fi citită de oameni
cargo-theorem-theorem-args-config_path-help = Cale de configurare explicită, păstrată în afara setărilor combinate ale aplicației
cargo-theorem-theorem-args-quiet-help = Suprimă ieșirea neesențială care poate fi citită de oameni
cargo-theorem-theorem-args-verbose-help = Mărește nivelul de detaliu al diagnosticului în ieșirea care poate fi citită de oameni
cargo-theorem-theorem-args-no_input-help = Dezactivează solicitările pentru comenzile care acceptă interacțiune
cargo-theorem-theorem-args-plain-help = Dezactivează elementele decorative din ieșirea care poate fi citită de oameni
cargo-theorem-theorem-args-no_pager-help = Dezactivează paginarea ieșirii care poate fi citită de oameni
cargo-theorem-theorem-args-profile-help = Selectează un profil de configurare denumit

# Help for the options of `cargo theorem context`.
cargo-theorem-theorem-context-args-json-help = Emite documentul de context pentru agenți, care poate fi prelucrat automat

# Command-line parser errors. Every variable is an opaque string.
clap-error-missing-argument = Lipsește un argument obligatoriu: { $argument }
clap-error-unknown-argument = Argument necunoscut: { $argument }
clap-error-invalid-value = Valoare nevalidă pentru { $argument }: { $value }
clap-error-missing-subcommand = Lipsește subcomanda. Opțiuni disponibile: { $valid_subcommands }
