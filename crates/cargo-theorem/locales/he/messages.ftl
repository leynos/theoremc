# Messages for `cargo theorem` in the `he` locale.
#
# Every key is derived from the command definitions; never rename one.
# Comments stay in English in every catalogue. Text in backticks and
# placeables such as { $argument } must survive unchanged.
# See docs/translators-guide.md before editing.

# Command summaries.
cargo-theorem-about = מעטפת חיצונית התואמת למוסכמה של Cargo לארגומנטים של פקודות משנה חיצוניות
cargo-theorem-theorem-about = שורש הפקודות של theoremc, המשולב ב-Cargo
cargo-theorem-theorem-context-about = פלט של הקשר הפקודות התמציתי ומנוהל הגרסאות עבור סוכנים

# Help for the options that every command accepts.
cargo-theorem-theorem-args-color-help = מדיניות הצבע המועדפת: `auto`, `always` או `never`
cargo-theorem-theorem-args-emoji-help = מדיניות האמוג׳י המועדפת: `auto`, `always` או `never`
cargo-theorem-theorem-args-progress-help = תצוגת ההתקדמות המועדפת: `auto`, `always` או `never`
cargo-theorem-theorem-args-accessibility-help = מדיניות הנגישות המועדפת: `auto`, `on` או `off`
cargo-theorem-theorem-args-width-help = רוחב המסוף המועדף; בהיעדר ערך ייעשה שימוש בברירת המחדל של מנוע העיבוד
cargo-theorem-theorem-args-locale-help = הלוקאל המבוקש עבור פלט פקודות הקריא לבני אדם
cargo-theorem-theorem-args-config_path-help = נתיב תצורה מפורש, שנשאר מחוץ להגדרות היישום הממוזגות
cargo-theorem-theorem-args-quiet-help = השתקת פלט קריא לבני אדם שאינו חיוני
cargo-theorem-theorem-args-verbose-help = הגדלת רמת הפירוט האבחוני בפלט הקריא לבני אדם
cargo-theorem-theorem-args-no_input-help = השבתת בקשות קלט בפקודות התומכות באינטראקציה
cargo-theorem-theorem-args-plain-help = השבתת רכיבים עיטוריים בפלט הקריא לבני אדם
cargo-theorem-theorem-args-no_pager-help = השבתת הדפדוף בפלט הקריא לבני אדם
cargo-theorem-theorem-args-profile-help = בחירת פרופיל תצורה בעל שם

# Help for the options of `cargo theorem context`.
cargo-theorem-theorem-context-args-json-help = פלט של מסמך הקשר הסוכנים הניתן לקריאה במכונה

# Command-line parser errors. Every variable is an opaque string.
clap-error-missing-argument = חסר ארגומנט נדרש: { $argument }
clap-error-unknown-argument = ארגומנט לא מוכר: { $argument }
clap-error-invalid-value = ערך לא תקין עבור { $argument }: { $value }
clap-error-missing-subcommand = חסרה פקודת משנה. האפשרויות הזמינות: { $valid_subcommands }
