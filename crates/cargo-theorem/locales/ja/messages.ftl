# Messages for `cargo theorem` in the `ja` locale.
#
# Every key is derived from the command definitions; never rename one.
# Comments stay in English in every catalogue. Text in backticks and
# placeables such as { $argument } must survive unchanged.
# See docs/translators-guide.md before editing.

# Command summaries.
cargo-theorem-about = 外部サブコマンドの引数に関する Cargo の規約に従う外側のラッパー
cargo-theorem-theorem-about = Cargo に統合された theoremc のコマンドルート
cargo-theorem-theorem-context-about = コンパクトでバージョン付きのエージェント向けコマンドコンテキストを出力します

# Help for the options that every command accepts.
cargo-theorem-theorem-args-color-help = 優先する色の方針: `auto`、`always`、または `never`
cargo-theorem-theorem-args-emoji-help = 優先する絵文字の方針: `auto`、`always`、または `never`
cargo-theorem-theorem-args-progress-help = 優先する進捗表示: `auto`、`always`、または `never`
cargo-theorem-theorem-args-accessibility-help = 優先するアクセシビリティの方針: `auto`、`on`、または `off`
cargo-theorem-theorem-args-width-help = 優先する端末の幅。指定がない場合はレンダラーの既定値を使用します
cargo-theorem-theorem-args-locale-help = 人間が読めるコマンド出力に要求するロケール
cargo-theorem-theorem-args-config_path-help = 明示的な設定パス。マージ後のアプリケーション設定には含まれません
cargo-theorem-theorem-args-quiet-help = 必須でない人間が読める出力を抑制します
cargo-theorem-theorem-args-verbose-help = 人間が読める出力の診断の詳細度を上げます
cargo-theorem-theorem-args-no_input-help = 対話に対応するコマンドのプロンプトを無効にします
cargo-theorem-theorem-args-plain-help = 人間が読める出力の装飾を無効にします
cargo-theorem-theorem-args-no_pager-help = 人間が読める出力のページングを無効にします
cargo-theorem-theorem-args-profile-help = 名前付きの設定プロファイルを選択します

# Help for the options of `cargo theorem context`.
cargo-theorem-theorem-context-args-json-help = 機械可読なエージェントコンテキスト文書を出力します

# Command-line parser errors. Every variable is an opaque string.
clap-error-missing-argument = 必須の引数がありません: { $argument }
clap-error-unknown-argument = 不明な引数です: { $argument }
clap-error-invalid-value = { $argument } の値が無効です: { $value }
clap-error-missing-subcommand = サブコマンドがありません。利用できる選択肢: { $valid_subcommands }
