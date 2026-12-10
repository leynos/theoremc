# Messages for `cargo theorem` in the `id` locale.
#
# Every key is derived from the command definitions; never rename one.
# Comments stay in English in every catalogue. Text in backticks and
# placeables such as { $argument } must survive unchanged.
# See docs/translators-guide.md before editing.

# Command summaries.
cargo-theorem-about = Pembungkus luar yang mengikuti konvensi Cargo untuk argumen subperintah eksternal
cargo-theorem-theorem-about = Akar perintah theoremc yang terintegrasi dengan Cargo
cargo-theorem-theorem-context-about = Hasilkan konteks perintah agen yang ringkas dan berversi

# Help for the options that every command accepts.
cargo-theorem-theorem-args-color-help = Kebijakan warna yang diinginkan: `auto`, `always`, atau `never`
cargo-theorem-theorem-args-emoji-help = Kebijakan emoji yang diinginkan: `auto`, `always`, atau `never`
cargo-theorem-theorem-args-progress-help = Tampilan kemajuan yang diinginkan: `auto`, `always`, atau `never`
cargo-theorem-theorem-args-accessibility-help = Kebijakan aksesibilitas yang diinginkan: `auto`, `on`, atau `off`
cargo-theorem-theorem-args-width-help = Lebar terminal yang diinginkan; jika tidak ada nilai, bawaan perender digunakan
cargo-theorem-theorem-args-locale-help = Lokal yang diminta untuk keluaran perintah yang terbaca manusia
cargo-theorem-theorem-args-config_path-help = Jalur konfigurasi eksplisit, tidak disertakan dalam pengaturan aplikasi gabungan
cargo-theorem-theorem-args-quiet-help = Sembunyikan keluaran terbaca manusia yang tidak penting
cargo-theorem-theorem-args-verbose-help = Tingkatkan detail diagnostik pada keluaran yang terbaca manusia
cargo-theorem-theorem-args-no_input-help = Nonaktifkan prompt untuk perintah yang mendukung interaksi
cargo-theorem-theorem-args-plain-help = Nonaktifkan elemen dekoratif pada keluaran yang terbaca manusia
cargo-theorem-theorem-args-no_pager-help = Nonaktifkan pembagian halaman untuk keluaran yang terbaca manusia
cargo-theorem-theorem-args-profile-help = Pilih profil konfigurasi bernama

# Help for the options of `cargo theorem context`.
cargo-theorem-theorem-context-args-json-help = Hasilkan dokumen konteks agen yang terbaca mesin

# Command-line parser errors. Every variable is an opaque string.
clap-error-missing-argument = Argumen wajib tidak ada: { $argument }
clap-error-unknown-argument = Argumen tidak dikenal: { $argument }
clap-error-invalid-value = Nilai tidak sah untuk { $argument }: { $value }
clap-error-missing-subcommand = Subperintah tidak ada. Pilihan yang tersedia: { $valid_subcommands }
