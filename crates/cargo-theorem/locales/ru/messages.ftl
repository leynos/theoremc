# Messages for `cargo theorem` in the `ru` locale.
#
# Every key is derived from the command definitions; never rename one.
# Comments stay in English in every catalogue. Text in backticks and
# placeables such as { $argument } must survive unchanged.
# See docs/translators-guide.md before editing.

# Command summaries.
cargo-theorem-about = Внешняя обёртка, следующая соглашению Cargo об аргументах внешних подкоманд
cargo-theorem-theorem-about = Корень команд theoremc, встроенный в Cargo
cargo-theorem-theorem-context-about = Вывести компактный версионированный контекст команд для агентов

# Help for the options that every command accepts.
cargo-theorem-theorem-args-color-help = Предпочитаемая политика цвета: `auto`, `always` или `never`
cargo-theorem-theorem-args-emoji-help = Предпочитаемая политика эмодзи: `auto`, `always` или `never`
cargo-theorem-theorem-args-progress-help = Предпочитаемое отображение хода выполнения: `auto`, `always` или `never`
cargo-theorem-theorem-args-accessibility-help = Предпочитаемая политика специальных возможностей: `auto`, `on` или `off`
cargo-theorem-theorem-args-width-help = Предпочитаемая ширина терминала; если значение не задано, используется значение по умолчанию средства отрисовки
cargo-theorem-theorem-args-locale-help = Локаль, запрошенная для человекочитаемого вывода команд
cargo-theorem-theorem-args-config_path-help = Явный путь к конфигурации, не включаемый в объединённые параметры приложения
cargo-theorem-theorem-args-quiet-help = Подавить необязательный человекочитаемый вывод
cargo-theorem-theorem-args-verbose-help = Повысить подробность диагностики в человекочитаемом выводе
cargo-theorem-theorem-args-no_input-help = Отключить запросы в командах, поддерживающих взаимодействие
cargo-theorem-theorem-args-plain-help = Отключить декоративные элементы человекочитаемого вывода
cargo-theorem-theorem-args-no_pager-help = Отключить постраничный просмотр человекочитаемого вывода
cargo-theorem-theorem-args-profile-help = Выбрать именованный профиль конфигурации

# Help for the options of `cargo theorem context`.
cargo-theorem-theorem-context-args-json-help = Вывести машиночитаемый документ контекста для агентов

# Command-line parser errors. Every variable is an opaque string.
clap-error-missing-argument = Отсутствует обязательный аргумент: { $argument }
clap-error-unknown-argument = Неизвестный аргумент: { $argument }
clap-error-invalid-value = Недопустимое значение для { $argument }: { $value }
clap-error-missing-subcommand = Отсутствует подкоманда. Доступные варианты: { $valid_subcommands }
