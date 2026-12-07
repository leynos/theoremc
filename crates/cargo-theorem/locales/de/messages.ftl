# Messages for `cargo theorem` in the `de` locale.
#
# Every key is derived from the command definitions; never rename one.
# Comments stay in English in every catalogue. Text in backticks and
# placeables such as { $argument } must survive unchanged.
# See docs/translators-guide.md before editing.

# Command summaries.
cargo-theorem-about = Äußerer Wrapper gemäß der Cargo-Konvention für Argumente externer Unterbefehle
cargo-theorem-theorem-about = Cargo-nativer Befehlsstamm von theoremc
cargo-theorem-theorem-context-about = Den kompakten, versionierten Befehlskontext für Agenten ausgeben

# Help for the options that every command accepts.
cargo-theorem-theorem-args-color-help = Bevorzugte Farbrichtlinie: `auto`, `always` oder `never`
cargo-theorem-theorem-args-emoji-help = Bevorzugte Emoji-Richtlinie: `auto`, `always` oder `never`
cargo-theorem-theorem-args-progress-help = Bevorzugte Fortschrittsanzeige: `auto`, `always` oder `never`
cargo-theorem-theorem-args-accessibility-help = Bevorzugte Richtlinie für Barrierefreiheit: `auto`, `on` oder `off`
cargo-theorem-theorem-args-width-help = Bevorzugte Terminalbreite; ohne Angabe gilt der Standardwert des Renderers
cargo-theorem-theorem-args-locale-help = Gewünschtes Gebietsschema für die menschenlesbare Befehlsausgabe
cargo-theorem-theorem-args-config_path-help = Expliziter Pfad zur Konfigurationsdatei; wird nicht in die zusammengeführten Anwendungseinstellungen übernommen
cargo-theorem-theorem-args-quiet-help = Nicht wesentliche menschenlesbare Ausgabe unterdrücken
cargo-theorem-theorem-args-verbose-help = Diagnosedetails der menschenlesbaren Ausgabe erhöhen
cargo-theorem-theorem-args-no_input-help = Eingabeaufforderungen bei Befehlen deaktivieren, die Interaktion unterstützen
cargo-theorem-theorem-args-plain-help = Dekorative Elemente der menschenlesbaren Ausgabe deaktivieren
cargo-theorem-theorem-args-no_pager-help = Seitenweise Anzeige der menschenlesbaren Ausgabe deaktivieren
cargo-theorem-theorem-args-profile-help = Ein benanntes Konfigurationsprofil auswählen

# Help for the options of `cargo theorem context`.
cargo-theorem-theorem-context-args-json-help = Das maschinenlesbare Agentenkontext-Dokument ausgeben

# Command-line parser errors. Every variable is an opaque string.
clap-error-missing-argument = Erforderliches Argument fehlt: { $argument }
clap-error-unknown-argument = Unbekanntes Argument: { $argument }
clap-error-invalid-value = Ungültiger Wert für { $argument }: { $value }
clap-error-missing-subcommand = Unterbefehl fehlt. Verfügbare Optionen: { $valid_subcommands }
