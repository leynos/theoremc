# Messages for `cargo theorem` in the `uk` locale.
#
# Every key is derived from the command definitions; never rename one.
# Comments stay in English in every catalogue. Text in backticks and
# placeables such as { $argument } must survive unchanged.
# See docs/translators-guide.md before editing.

# Command summaries.
cargo-theorem-about = Зовнішня обгортка, що відповідає угоді Cargo щодо аргументів зовнішніх підкоманд
cargo-theorem-theorem-about = Корінь команд theoremc, вбудований у Cargo
cargo-theorem-theorem-context-about = Вивести компактний версійований контекст команд для агентів

# Help for the options that every command accepts.
cargo-theorem-theorem-args-color-help = Бажана політика кольору: `auto`, `always` або `never`
cargo-theorem-theorem-args-emoji-help = Бажана політика емодзі: `auto`, `always` або `never`
cargo-theorem-theorem-args-progress-help = Бажаний показ поступу: `auto`, `always` або `never`
cargo-theorem-theorem-args-accessibility-help = Бажана політика доступності: `auto`, `on` або `off`
cargo-theorem-theorem-args-width-help = Бажана ширина термінала; якщо значення не задано, використовується типове значення засобу відтворення
cargo-theorem-theorem-args-locale-help = Локаль, запитана для виводу команд, придатного для читання людиною
cargo-theorem-theorem-args-config_path-help = Явний шлях до конфігурації, який не входить до об’єднаних параметрів застосунку
cargo-theorem-theorem-args-quiet-help = Приглушити необов’язковий вивід, придатний для читання людиною
cargo-theorem-theorem-args-verbose-help = Підвищити докладність діагностики у виводі, придатному для читання людиною
cargo-theorem-theorem-args-no_input-help = Вимкнути запити в командах, що підтримують взаємодію
cargo-theorem-theorem-args-plain-help = Вимкнути декоративні елементи виводу, придатного для читання людиною
cargo-theorem-theorem-args-no_pager-help = Вимкнути посторінковий перегляд виводу, придатного для читання людиною
cargo-theorem-theorem-args-profile-help = Вибрати іменований профіль конфігурації

# Help for the options of `cargo theorem context`.
cargo-theorem-theorem-context-args-json-help = Вивести машиночитний документ контексту для агентів

# Command-line parser errors. Every variable is an opaque string.
clap-error-missing-argument = Відсутній обов’язковий аргумент: { $argument }
clap-error-unknown-argument = Невідомий аргумент: { $argument }
clap-error-invalid-value = Неприпустиме значення для { $argument }: { $value }
clap-error-missing-subcommand = Відсутня підкоманда. Доступні варіанти: { $valid_subcommands }
