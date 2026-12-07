# Messages for `cargo theorem` in the `zh-Hant` locale.
#
# Every key is derived from the command definitions; never rename one.
# Comments stay in English in every catalogue. Text in backticks and
# placeables such as { $argument } must survive unchanged.
# See docs/translators-guide.md before editing.

# Command summaries.
cargo-theorem-about = 遵循 Cargo 外部子命令引數慣例的外層包裝器
cargo-theorem-theorem-about = theoremc 的 Cargo 原生命令根
cargo-theorem-theorem-context-about = 輸出精簡且帶有版本的代理程式命令上下文

# Help for the options that every command accepts.
cargo-theorem-theorem-args-color-help = 偏好的色彩原則：`auto`、`always` 或 `never`
cargo-theorem-theorem-args-emoji-help = 偏好的表情符號原則：`auto`、`always` 或 `never`
cargo-theorem-theorem-args-progress-help = 偏好的進度顯示方式：`auto`、`always` 或 `never`
cargo-theorem-theorem-args-accessibility-help = 偏好的無障礙原則：`auto`、`on` 或 `off`
cargo-theorem-theorem-args-width-help = 偏好的終端機寬度；未指定時使用轉譯器的預設值
cargo-theorem-theorem-args-locale-help = 為人類可讀的命令輸出要求的地區設定
cargo-theorem-theorem-args-config_path-help = 明確指定的設定路徑，不納入合併後的應用程式設定
cargo-theorem-theorem-args-quiet-help = 隱藏非必要的人類可讀輸出
cargo-theorem-theorem-args-verbose-help = 提高人類可讀輸出中的診斷詳細程度
cargo-theorem-theorem-args-no_input-help = 對支援互動的命令停用提示
cargo-theorem-theorem-args-plain-help = 停用人類可讀輸出中的裝飾性內容
cargo-theorem-theorem-args-no_pager-help = 停用人類可讀輸出的分頁
cargo-theorem-theorem-args-profile-help = 選取具名的設定描述檔

# Help for the options of `cargo theorem context`.
cargo-theorem-theorem-context-args-json-help = 輸出機器可讀的代理程式上下文文件

# Command-line parser errors. Every variable is an opaque string.
clap-error-missing-argument = 缺少必要的引數：{ $argument }
clap-error-unknown-argument = 未知的引數：{ $argument }
clap-error-invalid-value = { $argument } 的值無效：{ $value }
clap-error-missing-subcommand = 缺少子命令。可用的選項：{ $valid_subcommands }
