# Messages for `cargo theorem` in the `zh-Hans` locale.
#
# Every key is derived from the command definitions; never rename one.
# Comments stay in English in every catalogue. Text in backticks and
# placeables such as { $argument } must survive unchanged.
# See docs/translators-guide.md before editing.

# Command summaries.
cargo-theorem-about = 遵循 Cargo 外部子命令参数约定的外层包装器
cargo-theorem-theorem-about = theoremc 的 Cargo 原生命令根
cargo-theorem-theorem-context-about = 输出紧凑且带版本的智能体命令上下文

# Help for the options that every command accepts.
cargo-theorem-theorem-args-color-help = 首选颜色策略：`auto`、`always` 或 `never`
cargo-theorem-theorem-args-emoji-help = 首选表情符号策略：`auto`、`always` 或 `never`
cargo-theorem-theorem-args-progress-help = 首选进度显示方式：`auto`、`always` 或 `never`
cargo-theorem-theorem-args-accessibility-help = 首选无障碍策略：`auto`、`on` 或 `off`
cargo-theorem-theorem-args-width-help = 首选终端宽度；未指定时使用渲染器的默认值
cargo-theorem-theorem-args-locale-help = 为人类可读的命令输出请求的区域设置
cargo-theorem-theorem-args-config_path-help = 显式配置路径，不纳入合并后的应用程序设置
cargo-theorem-theorem-args-quiet-help = 隐藏非必要的人类可读输出
cargo-theorem-theorem-args-verbose-help = 提高人类可读输出中的诊断详细程度
cargo-theorem-theorem-args-no_input-help = 对支持交互的命令禁用提示
cargo-theorem-theorem-args-plain-help = 禁用人类可读输出中的装饰性内容
cargo-theorem-theorem-args-no_pager-help = 禁用人类可读输出的分页
cargo-theorem-theorem-args-profile-help = 选择一个具名的配置档案

# Help for the options of `cargo theorem context`.
cargo-theorem-theorem-context-args-json-help = 输出机器可读的智能体上下文文档

# Command-line parser errors. Every variable is an opaque string.
clap-error-missing-argument = 缺少必需的参数：{ $argument }
clap-error-unknown-argument = 未知参数：{ $argument }
clap-error-invalid-value = { $argument } 的取值无效：{ $value }
clap-error-missing-subcommand = 缺少子命令。可用选项：{ $valid_subcommands }
