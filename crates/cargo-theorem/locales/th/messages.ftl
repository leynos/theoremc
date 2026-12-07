# Messages for `cargo theorem` in the `th` locale.
#
# Every key is derived from the command definitions; never rename one.
# Comments stay in English in every catalogue. Text in backticks and
# placeables such as { $argument } must survive unchanged.
# See docs/translators-guide.md before editing.

# Command summaries.
cargo-theorem-about = ตัวห่อหุ้มชั้นนอกที่เป็นไปตามแบบแผนของ Cargo สำหรับอาร์กิวเมนต์ของคำสั่งย่อยภายนอก
cargo-theorem-theorem-about = รากคำสั่งของ theoremc ที่ผสานรวมกับ Cargo
cargo-theorem-theorem-context-about = แสดงบริบทคำสั่งสำหรับเอเจนต์แบบกระชับและมีเวอร์ชันกำกับ

# Help for the options that every command accepts.
cargo-theorem-theorem-args-color-help = นโยบายสีที่ต้องการ: `auto`, `always` หรือ `never`
cargo-theorem-theorem-args-emoji-help = นโยบายอิโมจิที่ต้องการ: `auto`, `always` หรือ `never`
cargo-theorem-theorem-args-progress-help = การแสดงความคืบหน้าที่ต้องการ: `auto`, `always` หรือ `never`
cargo-theorem-theorem-args-accessibility-help = นโยบายการช่วยการเข้าถึงที่ต้องการ: `auto`, `on` หรือ `off`
cargo-theorem-theorem-args-width-help = ความกว้างเทอร์มินัลที่ต้องการ หากไม่ระบุจะใช้ค่าเริ่มต้นของตัวเรนเดอร์
cargo-theorem-theorem-args-locale-help = โลแคลที่ร้องขอสำหรับเอาต์พุตคำสั่งที่มนุษย์อ่านได้
cargo-theorem-theorem-args-config_path-help = เส้นทางการตั้งค่าที่ระบุอย่างชัดแจ้ง ซึ่งไม่ถูกรวมไว้ในการตั้งค่าแอปพลิเคชันที่ผสานแล้ว
cargo-theorem-theorem-args-quiet-help = ระงับเอาต์พุตที่มนุษย์อ่านได้ซึ่งไม่จำเป็น
cargo-theorem-theorem-args-verbose-help = เพิ่มรายละเอียดการวินิจฉัยในเอาต์พุตที่มนุษย์อ่านได้
cargo-theorem-theorem-args-no_input-help = ปิดใช้พรอมต์สำหรับคำสั่งที่รองรับการโต้ตอบ
cargo-theorem-theorem-args-plain-help = ปิดใช้องค์ประกอบตกแต่งในเอาต์พุตที่มนุษย์อ่านได้
cargo-theorem-theorem-args-no_pager-help = ปิดใช้การแบ่งหน้าเอาต์พุตที่มนุษย์อ่านได้
cargo-theorem-theorem-args-profile-help = เลือกโปรไฟล์การตั้งค่าที่มีชื่อ

# Help for the options of `cargo theorem context`.
cargo-theorem-theorem-context-args-json-help = แสดงเอกสารบริบทเอเจนต์ที่เครื่องอ่านได้

# Command-line parser errors. Every variable is an opaque string.
clap-error-missing-argument = ขาดอาร์กิวเมนต์ที่จำเป็น: { $argument }
clap-error-unknown-argument = อาร์กิวเมนต์ที่ไม่รู้จัก: { $argument }
clap-error-invalid-value = ค่าของ { $argument } ไม่ถูกต้อง: { $value }
clap-error-missing-subcommand = ขาดคำสั่งย่อย ตัวเลือกที่ใช้ได้: { $valid_subcommands }
