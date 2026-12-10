# Messages for `cargo theorem` in the `it` locale.
#
# Every key is derived from the command definitions; never rename one.
# Comments stay in English in every catalogue. Text in backticks and
# placeables such as { $argument } must survive unchanged.
# See docs/translators-guide.md before editing.

# Command summaries.
cargo-theorem-about = Wrapper esterno conforme alla convenzione di Cargo per gli argomenti dei sottocomandi esterni
cargo-theorem-theorem-about = Radice dei comandi di theoremc, nativa di Cargo
cargo-theorem-theorem-context-about = Emetti il contesto dei comandi per agenti, compatto e versionato

# Help for the options that every command accepts.
cargo-theorem-theorem-args-color-help = Criterio preferito per il colore: `auto`, `always` o `never`
cargo-theorem-theorem-args-emoji-help = Criterio preferito per le emoji: `auto`, `always` o `never`
cargo-theorem-theorem-args-progress-help = Visualizzazione preferita dell'avanzamento: `auto`, `always` o `never`
cargo-theorem-theorem-args-accessibility-help = Criterio preferito per l'accessibilità: `auto`, `on` o `off`
cargo-theorem-theorem-args-width-help = Larghezza preferita del terminale; in assenza di un valore si usa quello predefinito del renderer
cargo-theorem-theorem-args-locale-help = Locale richiesto per l'output dei comandi leggibile dalle persone
cargo-theorem-theorem-args-config_path-help = Percorso di configurazione esplicito, escluso dalle impostazioni unificate dell'applicazione
cargo-theorem-theorem-args-quiet-help = Sopprimi l'output leggibile dalle persone non essenziale
cargo-theorem-theorem-args-verbose-help = Aumenta il dettaglio diagnostico dell'output leggibile dalle persone
cargo-theorem-theorem-args-no_input-help = Disabilita le richieste di input per i comandi che supportano l'interazione
cargo-theorem-theorem-args-plain-help = Disabilita gli elementi decorativi dell'output leggibile dalle persone
cargo-theorem-theorem-args-no_pager-help = Disabilita la paginazione dell'output leggibile dalle persone
cargo-theorem-theorem-args-profile-help = Seleziona un profilo di configurazione con nome

# Help for the options of `cargo theorem context`.
cargo-theorem-theorem-context-args-json-help = Emetti il documento di contesto per agenti leggibile da una macchina

# Command-line parser errors. Every variable is an opaque string.
clap-error-missing-argument = Argomento obbligatorio mancante: { $argument }
clap-error-unknown-argument = Argomento sconosciuto: { $argument }
clap-error-invalid-value = Valore non valido per { $argument }: { $value }
clap-error-missing-subcommand = Sottocomando mancante. Opzioni disponibili: { $valid_subcommands }
