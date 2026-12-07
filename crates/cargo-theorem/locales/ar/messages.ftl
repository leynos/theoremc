# Messages for `cargo theorem` in the `ar` locale.
#
# Every key is derived from the command definitions; never rename one.
# Comments stay in English in every catalogue. Text in backticks and
# placeables such as { $argument } must survive unchanged.
# See docs/translators-guide.md before editing.

# Command summaries.
cargo-theorem-about = غلاف خارجي يتبع اصطلاح Cargo لمُعاملات الأوامر الفرعية الخارجية
cargo-theorem-theorem-about = جذر أوامر theoremc المتكامل مع Cargo
cargo-theorem-theorem-context-about = إخراج سياق الأوامر الموجز والمرقّم بإصدار للوكلاء

# Help for the options that every command accepts.
cargo-theorem-theorem-args-color-help = سياسة الألوان المفضّلة: `auto` أو `always` أو `never`
cargo-theorem-theorem-args-emoji-help = سياسة الرموز التعبيرية المفضّلة: `auto` أو `always` أو `never`
cargo-theorem-theorem-args-progress-help = طريقة عرض التقدّم المفضّلة: `auto` أو `always` أو `never`
cargo-theorem-theorem-args-accessibility-help = سياسة إمكانية الوصول المفضّلة: `auto` أو `on` أو `off`
cargo-theorem-theorem-args-width-help = عرض الطرفية المفضّل؛ عند غياب القيمة يُستخدم الإعداد الافتراضي للعارض
cargo-theorem-theorem-args-locale-help = الإعدادات الإقليمية المطلوبة لمخرجات الأوامر المقروءة للبشر
cargo-theorem-theorem-args-config_path-help = مسار إعدادات صريح، يُستبعد من إعدادات التطبيق المدمجة
cargo-theorem-theorem-args-quiet-help = كتم المخرجات المقروءة للبشر غير الأساسية
cargo-theorem-theorem-args-verbose-help = زيادة تفاصيل التشخيص في المخرجات المقروءة للبشر
cargo-theorem-theorem-args-no_input-help = تعطيل طلبات الإدخال في الأوامر التي تدعم التفاعل
cargo-theorem-theorem-args-plain-help = تعطيل العناصر الزخرفية في المخرجات المقروءة للبشر
cargo-theorem-theorem-args-no_pager-help = تعطيل تقسيم المخرجات المقروءة للبشر إلى صفحات
cargo-theorem-theorem-args-profile-help = اختيار ملف تعريف إعدادات مسمّى

# Help for the options of `cargo theorem context`.
cargo-theorem-theorem-context-args-json-help = إخراج مستند سياق الوكلاء القابل للقراءة آليًا

# Command-line parser errors. Every variable is an opaque string.
clap-error-missing-argument = مُعامل مطلوب مفقود: { $argument }
clap-error-unknown-argument = مُعامل غير معروف: { $argument }
clap-error-invalid-value = قيمة غير صالحة للمُعامل { $argument }: { $value }
clap-error-missing-subcommand = الأمر الفرعي مفقود. الخيارات المتاحة: { $valid_subcommands }
