# Messages for `cargo theorem` in the `cy` locale.
#
# Every key is derived from the command definitions; never rename one.
# Comments stay in English in every catalogue. Text in backticks and
# placeables such as { $argument } must survive unchanged.
# See docs/translators-guide.md before editing.

# Command summaries.
cargo-theorem-about = Amlapiwr allanol sy'n dilyn confensiwn Cargo ar gyfer ymresymiadau is-orchmynion allanol
cargo-theorem-theorem-about = Gwreiddyn gorchmynion theoremc, wedi'i integreiddio â Cargo
cargo-theorem-theorem-context-about = Allbynnu'r cyd-destun gorchmynion cryno, â fersiwn, ar gyfer asiantau

# Help for the options that every command accepts.
cargo-theorem-theorem-args-color-help = Y polisi lliw a ffefrir: `auto`, `always` neu `never`
cargo-theorem-theorem-args-emoji-help = Y polisi emoji a ffefrir: `auto`, `always` neu `never`
cargo-theorem-theorem-args-progress-help = Y dull dangos cynnydd a ffefrir: `auto`, `always` neu `never`
cargo-theorem-theorem-args-accessibility-help = Y polisi hygyrchedd a ffefrir: `auto`, `on` neu `off`
cargo-theorem-theorem-args-width-help = Lled y derfynell a ffefrir; os nad oes gwerth, defnyddir rhagosodiad y rendrwr
cargo-theorem-theorem-args-locale-help = Y locale y gofynnir amdano ar gyfer allbwn gorchmynion y gall pobl ei ddarllen
cargo-theorem-theorem-args-config_path-help = Llwybr ffurfweddu penodol, a gedwir allan o osodiadau cyfun y rhaglen
cargo-theorem-theorem-args-quiet-help = Atal allbwn nad yw'n hanfodol y gall pobl ei ddarllen
cargo-theorem-theorem-args-verbose-help = Cynyddu'r manylder diagnostig yn yr allbwn y gall pobl ei ddarllen
cargo-theorem-theorem-args-no_input-help = Analluogi anogwyr ar gyfer gorchmynion sy'n cefnogi rhyngweithio
cargo-theorem-theorem-args-plain-help = Analluogi elfennau addurniadol yn yr allbwn y gall pobl ei ddarllen
cargo-theorem-theorem-args-no_pager-help = Analluogi tudalennu'r allbwn y gall pobl ei ddarllen
cargo-theorem-theorem-args-profile-help = Dewis proffil ffurfweddu a enwir

# Help for the options of `cargo theorem context`.
cargo-theorem-theorem-context-args-json-help = Allbynnu'r ddogfen cyd-destun asiant y gall peiriant ei darllen

# Command-line parser errors. Every variable is an opaque string.
clap-error-missing-argument = Ymresymiad gofynnol ar goll: { $argument }
clap-error-unknown-argument = Ymresymiad anhysbys: { $argument }
clap-error-invalid-value = Gwerth annilys ar gyfer { $argument }: { $value }
clap-error-missing-subcommand = Is-orchymyn ar goll. Dewisiadau sydd ar gael: { $valid_subcommands }
