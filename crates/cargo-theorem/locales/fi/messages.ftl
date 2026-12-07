# Messages for `cargo theorem` in the `fi` locale.
#
# Every key is derived from the command definitions; never rename one.
# Comments stay in English in every catalogue. Text in backticks and
# placeables such as { $argument } must survive unchanged.
# See docs/translators-guide.md before editing.

# Command summaries.
cargo-theorem-about = Ulompi kääre, joka noudattaa Cargo-nimisen työkalun käytäntöä ulkoisten alikomentojen argumenteille
cargo-theorem-theorem-about = theoremc-komentojuuri, joka on tarkoitettu Cargo-työkalulle
cargo-theorem-theorem-context-about = Tulosta tiivis, versioitu komentokonteksti agenteille

# Help for the options that every command accepts.
cargo-theorem-theorem-args-color-help = Ensisijainen värikäytäntö: `auto`, `always` tai `never`
cargo-theorem-theorem-args-emoji-help = Ensisijainen emojikäytäntö: `auto`, `always` tai `never`
cargo-theorem-theorem-args-progress-help = Ensisijainen edistymisen näyttötapa: `auto`, `always` tai `never`
cargo-theorem-theorem-args-accessibility-help = Ensisijainen saavutettavuuskäytäntö: `auto`, `on` tai `off`
cargo-theorem-theorem-args-width-help = Ensisijainen päätteen leveys; arvon puuttuessa käytetään renderöijän oletusta
cargo-theorem-theorem-args-locale-help = Pyydetty lokaali ihmisluettavalle komentotulosteelle
cargo-theorem-theorem-args-config_path-help = Eksplisiittinen asetuspolku, joka jätetään yhdistettyjen sovellusasetusten ulkopuolelle
cargo-theorem-theorem-args-quiet-help = Piilota ihmisluettava tuloste, joka ei ole välttämätöntä
cargo-theorem-theorem-args-verbose-help = Lisää diagnostiikan yksityiskohtaisuutta ihmisluettavassa tulosteessa
cargo-theorem-theorem-args-no_input-help = Poista kehotteet käytöstä komennoissa, jotka tukevat vuorovaikutusta
cargo-theorem-theorem-args-plain-help = Poista koristeelliset elementit käytöstä ihmisluettavassa tulosteessa
cargo-theorem-theorem-args-no_pager-help = Poista ihmisluettavan tulosteen sivutus käytöstä
cargo-theorem-theorem-args-profile-help = Valitse nimetty asetusprofiili

# Help for the options of `cargo theorem context`.
cargo-theorem-theorem-context-args-json-help = Tulosta koneluettava agenttikontekstiasiakirja

# Command-line parser errors. Every variable is an opaque string.
clap-error-missing-argument = Pakollinen argumentti puuttuu: { $argument }
clap-error-unknown-argument = Tuntematon argumentti: { $argument }
clap-error-invalid-value = Virheellinen arvo argumentille { $argument }: { $value }
clap-error-missing-subcommand = Alikomento puuttuu. Käytettävissä olevat vaihtoehdot: { $valid_subcommands }
