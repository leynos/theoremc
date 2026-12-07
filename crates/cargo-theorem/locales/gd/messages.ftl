# Messages for `cargo theorem` in the `gd` locale.
#
# Every key is derived from the command definitions; never rename one.
# Comments stay in English in every catalogue. Text in backticks and
# placeables such as { $argument } must survive unchanged.
# See docs/translators-guide.md before editing.

# Command summaries.
cargo-theorem-about = Pasgadh a-muigh a leanas gnàthas Cargo airson argamaidean fo-àitheantan air an taobh a-muigh
cargo-theorem-theorem-about = Freumh àitheantan theoremc, amalaichte le Cargo
cargo-theorem-theorem-context-about = Cuir a-mach co-theacsa nan àitheantan airson àidseantan, teann agus le tionndadh

# Help for the options that every command accepts.
cargo-theorem-theorem-args-color-help = Am poileasaidh dhathan as fheàrr leat: `auto`, `always` no `never`
cargo-theorem-theorem-args-emoji-help = Am poileasaidh emoji as fheàrr leat: `auto`, `always` no `never`
cargo-theorem-theorem-args-progress-help = An dòigh sealltainn adhartais as fheàrr leat: `auto`, `always` no `never`
cargo-theorem-theorem-args-accessibility-help = Am poileasaidh so-ruigsinneachd as fheàrr leat: `auto`, `on` no `off`
cargo-theorem-theorem-args-width-help = Leud an tèirmineil as fheàrr leat; mur eil luach ann, cleachdar bun-roghainn an reandaraiche
cargo-theorem-theorem-args-locale-help = An sgeama ionadail a chaidh iarraidh airson às-chur àitheantan a leughas daoine
cargo-theorem-theorem-args-config_path-help = Slighe rèiteachaidh shònraichte, air a cumail a-mach à roghainnean co-aonaichte na h-aplacaid
cargo-theorem-theorem-args-quiet-help = Mùch às-chur neo-riatanach a leughas daoine
cargo-theorem-theorem-args-verbose-help = Meudaich am mion-fhiosrachadh breithneachaidh san às-chur a leughas daoine
cargo-theorem-theorem-args-no_input-help = Cuir à comas brosnachaidhean airson àitheantan a chuireas taic ri eadar-ghnìomhachd
cargo-theorem-theorem-args-plain-help = Cuir à comas eileamaidean sgeadachaidh san às-chur a leughas daoine
cargo-theorem-theorem-args-no_pager-help = Cuir à comas duilleagachadh an às-chuir a leughas daoine
cargo-theorem-theorem-args-profile-help = Tagh pròifil rèiteachaidh ainmichte

# Help for the options of `cargo theorem context`.
cargo-theorem-theorem-context-args-json-help = Cuir a-mach sgrìobhainn co-theacsa an àidseant a leughas inneal

# Command-line parser errors. Every variable is an opaque string.
clap-error-missing-argument = Tha argamaid riatanach a dhìth: { $argument }
clap-error-unknown-argument = Argamaid neo-aithnichte: { $argument }
clap-error-invalid-value = Luach mì-dhligheach airson { $argument }: { $value }
clap-error-missing-subcommand = Tha fo-àithne a dhìth. Roghainnean rim faighinn: { $valid_subcommands }
