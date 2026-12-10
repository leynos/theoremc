# Messages for `cargo theorem` in the `fa` locale.
#
# Every key is derived from the command definitions; never rename one.
# Comments stay in English in every catalogue. Text in backticks and
# placeables such as { $argument } must survive unchanged.
# See docs/translators-guide.md before editing.

# Command summaries.
cargo-theorem-about = پوشش بیرونی مطابق با قرارداد Cargo برای آرگومان‌های زیرفرمان‌های خارجی
cargo-theorem-theorem-about = ریشهٔ فرمان‌های theoremc، یکپارچه با Cargo
cargo-theorem-theorem-context-about = تولید بافت فرمان فشرده و نسخه‌دار برای عامل‌ها

# Help for the options that every command accepts.
cargo-theorem-theorem-args-color-help = سیاست رنگ ترجیحی: `auto`، `always` یا `never`
cargo-theorem-theorem-args-emoji-help = سیاست ایموجی ترجیحی: `auto`، `always` یا `never`
cargo-theorem-theorem-args-progress-help = نمایش پیشرفت ترجیحی: `auto`، `always` یا `never`
cargo-theorem-theorem-args-accessibility-help = سیاست دسترس‌پذیری ترجیحی: `auto`، `on` یا `off`
cargo-theorem-theorem-args-width-help = پهنای ترجیحی پایانه؛ در نبود مقدار، پیش‌فرض رندرکننده به کار می‌رود
cargo-theorem-theorem-args-locale-help = شناسهٔ زبان و منطقهٔ درخواستی برای خروجی انسان‌خوان فرمان‌ها
cargo-theorem-theorem-args-config_path-help = مسیر پیکربندی صریح که از تنظیمات ادغام‌شدهٔ برنامه بیرون نگه داشته می‌شود
cargo-theorem-theorem-args-quiet-help = پنهان‌کردن خروجی انسان‌خوان غیرضروری
cargo-theorem-theorem-args-verbose-help = افزایش جزئیات تشخیصی در خروجی انسان‌خوان
cargo-theorem-theorem-args-no_input-help = غیرفعال‌کردن درخواست‌های ورودی در فرمان‌هایی که از تعامل پشتیبانی می‌کنند
cargo-theorem-theorem-args-plain-help = غیرفعال‌کردن عناصر تزئینی خروجی انسان‌خوان
cargo-theorem-theorem-args-no_pager-help = غیرفعال‌کردن صفحه‌بندی خروجی انسان‌خوان
cargo-theorem-theorem-args-profile-help = انتخاب یک نمایهٔ پیکربندی نام‌دار

# Help for the options of `cargo theorem context`.
cargo-theorem-theorem-context-args-json-help = تولید سند بافت عامل به‌صورت خوانا برای ماشین

# Command-line parser errors. Every variable is an opaque string.
clap-error-missing-argument = آرگومان الزامی ارائه نشده است: { $argument }
clap-error-unknown-argument = آرگومان ناشناخته: { $argument }
clap-error-invalid-value = مقدار نامعتبر برای { $argument }: { $value }
clap-error-missing-subcommand = زیرفرمان وجود ندارد. گزینه‌های در دسترس: { $valid_subcommands }
