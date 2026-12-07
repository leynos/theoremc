# Messages for `cargo theorem` in the `hu` locale.
#
# Every key is derived from the command definitions; never rename one.
# Comments stay in English in every catalogue. Text in backticks and
# placeables such as { $argument } must survive unchanged.
# See docs/translators-guide.md before editing.

# Command summaries.
cargo-theorem-about = Külső burkoló, amely a Cargo külső alparancsok argumentumaira vonatkozó konvencióját követi
cargo-theorem-theorem-about = A theoremc Cargo számára biztosított parancsgyökere
cargo-theorem-theorem-context-about = A tömör, verziózott ügynöki parancskontextus kiírása

# Help for the options that every command accepts.
cargo-theorem-theorem-args-color-help = Előnyben részesített színszabály: `auto`, `always` vagy `never`
cargo-theorem-theorem-args-emoji-help = Előnyben részesített emodzsiszabály: `auto`, `always` vagy `never`
cargo-theorem-theorem-args-progress-help = Előnyben részesített folyamatjelzés: `auto`, `always` vagy `never`
cargo-theorem-theorem-args-accessibility-help = Előnyben részesített akadálymentességi szabály: `auto`, `on` vagy `off`
cargo-theorem-theorem-args-width-help = Előnyben részesített terminálszélesség; érték hiányában a megjelenítő alapértelmezése érvényes
cargo-theorem-theorem-args-locale-help = Az ember által olvasható parancskimenethez kért területi beállítás
cargo-theorem-theorem-args-config_path-help = Explicit konfigurációs elérési út, amely kimarad az egyesített alkalmazásbeállításokból
cargo-theorem-theorem-args-quiet-help = A nem lényeges, ember által olvasható kimenet elrejtése
cargo-theorem-theorem-args-verbose-help = A diagnosztika részletességének növelése az ember által olvasható kimenetben
cargo-theorem-theorem-args-no_input-help = A kérdések letiltása az interakciót támogató parancsoknál
cargo-theorem-theorem-args-plain-help = A díszítőelemek letiltása az ember által olvasható kimenetben
cargo-theorem-theorem-args-no_pager-help = Az ember által olvasható kimenet lapozásának letiltása
cargo-theorem-theorem-args-profile-help = Elnevezett konfigurációs profil kiválasztása

# Help for the options of `cargo theorem context`.
cargo-theorem-theorem-context-args-json-help = A géppel olvasható ügynökkontextus-dokumentum kiírása

# Command-line parser errors. Every variable is an opaque string.
clap-error-missing-argument = Hiányzó kötelező argumentum: { $argument }
clap-error-unknown-argument = Ismeretlen argumentum: { $argument }
clap-error-invalid-value = Érvénytelen érték ehhez: { $argument }: { $value }
clap-error-missing-subcommand = Hiányzó alparancs. Elérhető lehetőségek: { $valid_subcommands }
