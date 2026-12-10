# Messages for `cargo theorem` in the `tr` locale.
#
# Every key is derived from the command definitions; never rename one.
# Comments stay in English in every catalogue. Text in backticks and
# placeables such as { $argument } must survive unchanged.
# See docs/translators-guide.md before editing.

# Command summaries.
cargo-theorem-about = Cargo'nun harici alt komut bağımsız değişkenleri kuralına uyan dış sarmalayıcı
cargo-theorem-theorem-about = theoremc'nin Cargo ile bütünleşik komut kökü
cargo-theorem-theorem-context-about = Aracılar için derli toplu, sürümlü komut bağlamını üret

# Help for the options that every command accepts.
cargo-theorem-theorem-args-color-help = Tercih edilen renk ilkesi: `auto`, `always` veya `never`
cargo-theorem-theorem-args-emoji-help = Tercih edilen emoji ilkesi: `auto`, `always` veya `never`
cargo-theorem-theorem-args-progress-help = Tercih edilen ilerleme gösterimi: `auto`, `always` veya `never`
cargo-theorem-theorem-args-accessibility-help = Tercih edilen erişilebilirlik ilkesi: `auto`, `on` veya `off`
cargo-theorem-theorem-args-width-help = Tercih edilen terminal genişliği; değer verilmezse görüntüleyicinin varsayılanı kullanılır
cargo-theorem-theorem-args-locale-help = İnsan tarafından okunabilir komut çıktısı için istenen yerel ayar
cargo-theorem-theorem-args-config_path-help = Birleştirilmiş uygulama ayarlarının dışında tutulan açık yapılandırma yolu
cargo-theorem-theorem-args-quiet-help = Zorunlu olmayan, insan tarafından okunabilir çıktıyı gizle
cargo-theorem-theorem-args-verbose-help = İnsan tarafından okunabilir çıktıda tanılama ayrıntısını artır
cargo-theorem-theorem-args-no_input-help = Etkileşimi destekleyen komutlarda istemleri devre dışı bırak
cargo-theorem-theorem-args-plain-help = İnsan tarafından okunabilir çıktıdaki süsleme öğelerini devre dışı bırak
cargo-theorem-theorem-args-no_pager-help = İnsan tarafından okunabilir çıktının sayfalanmasını devre dışı bırak
cargo-theorem-theorem-args-profile-help = Adlandırılmış bir yapılandırma profili seç

# Help for the options of `cargo theorem context`.
cargo-theorem-theorem-context-args-json-help = Makinece okunabilir aracı bağlamı belgesini üret

# Command-line parser errors. Every variable is an opaque string.
clap-error-missing-argument = Zorunlu bağımsız değişken eksik: { $argument }
clap-error-unknown-argument = Bilinmeyen bağımsız değişken: { $argument }
clap-error-invalid-value = { $argument } için geçersiz değer: { $value }
clap-error-missing-subcommand = Alt komut eksik. Kullanılabilir seçenekler: { $valid_subcommands }
