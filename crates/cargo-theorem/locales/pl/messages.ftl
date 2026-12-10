# Messages for `cargo theorem` in the `pl` locale.
#
# Every key is derived from the command definitions; never rename one.
# Comments stay in English in every catalogue. Text in backticks and
# placeables such as { $argument } must survive unchanged.
# See docs/translators-guide.md before editing.

# Command summaries.
cargo-theorem-about = Zewnętrzna otoczka zgodna z konwencją Cargo dotyczącą argumentów zewnętrznych podpoleceń
cargo-theorem-theorem-about = Korzeń poleceń theoremc zintegrowany z Cargo
cargo-theorem-theorem-context-about = Wypisz zwarty, wersjonowany kontekst poleceń dla agentów

# Help for the options that every command accepts.
cargo-theorem-theorem-args-color-help = Preferowana zasada kolorów: `auto`, `always` lub `never`
cargo-theorem-theorem-args-emoji-help = Preferowana zasada emoji: `auto`, `always` lub `never`
cargo-theorem-theorem-args-progress-help = Preferowany sposób wyświetlania postępu: `auto`, `always` lub `never`
cargo-theorem-theorem-args-accessibility-help = Preferowana zasada dostępności: `auto`, `on` lub `off`
cargo-theorem-theorem-args-width-help = Preferowana szerokość terminala; przy braku wartości używana jest wartość domyślna modułu renderującego
cargo-theorem-theorem-args-locale-help = Ustawienia regionalne żądane dla danych wyjściowych poleceń czytelnych dla człowieka
cargo-theorem-theorem-args-config_path-help = Jawna ścieżka konfiguracji, nieuwzględniana w scalonych ustawieniach aplikacji
cargo-theorem-theorem-args-quiet-help = Pomiń dane wyjściowe czytelne dla człowieka, które nie są niezbędne
cargo-theorem-theorem-args-verbose-help = Zwiększ szczegółowość diagnostyki w danych wyjściowych czytelnych dla człowieka
cargo-theorem-theorem-args-no_input-help = Wyłącz monity w poleceniach obsługujących interakcję
cargo-theorem-theorem-args-plain-help = Wyłącz elementy dekoracyjne w danych wyjściowych czytelnych dla człowieka
cargo-theorem-theorem-args-no_pager-help = Wyłącz stronicowanie danych wyjściowych czytelnych dla człowieka
cargo-theorem-theorem-args-profile-help = Wybierz nazwany profil konfiguracji

# Help for the options of `cargo theorem context`.
cargo-theorem-theorem-context-args-json-help = Wypisz dokument kontekstu dla agentów czytelny dla maszyn

# Command-line parser errors. Every variable is an opaque string.
clap-error-missing-argument = Brak wymaganego argumentu: { $argument }
clap-error-unknown-argument = Nieznany argument: { $argument }
clap-error-invalid-value = Nieprawidłowa wartość argumentu { $argument }: { $value }
clap-error-missing-subcommand = Brak podpolecenia. Dostępne opcje: { $valid_subcommands }
