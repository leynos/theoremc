# Messages for `cargo theorem` in the `vi` locale.
#
# Every key is derived from the command definitions; never rename one.
# Comments stay in English in every catalogue. Text in backticks and
# placeables such as { $argument } must survive unchanged.
# See docs/translators-guide.md before editing.

# Command summaries.
cargo-theorem-about = Lớp bọc ngoài tuân theo quy ước của Cargo về đối số của lệnh con bên ngoài
cargo-theorem-theorem-about = Gốc lệnh của theoremc, tích hợp với Cargo
cargo-theorem-theorem-context-about = Xuất ngữ cảnh lệnh gọn nhẹ, có phiên bản dành cho tác tử

# Help for the options that every command accepts.
cargo-theorem-theorem-args-color-help = Chính sách màu ưu tiên: `auto`, `always` hoặc `never`
cargo-theorem-theorem-args-emoji-help = Chính sách biểu tượng cảm xúc ưu tiên: `auto`, `always` hoặc `never`
cargo-theorem-theorem-args-progress-help = Cách hiển thị tiến trình ưu tiên: `auto`, `always` hoặc `never`
cargo-theorem-theorem-args-accessibility-help = Chính sách trợ năng ưu tiên: `auto`, `on` hoặc `off`
cargo-theorem-theorem-args-width-help = Chiều rộng terminal ưu tiên; nếu không có giá trị thì dùng mặc định của trình kết xuất
cargo-theorem-theorem-args-locale-help = Miền địa phương được yêu cầu cho đầu ra lệnh mà con người đọc được
cargo-theorem-theorem-args-config_path-help = Đường dẫn cấu hình tường minh, được giữ ngoài phần cài đặt ứng dụng đã hợp nhất
cargo-theorem-theorem-args-quiet-help = Ẩn đầu ra không thiết yếu mà con người đọc được
cargo-theorem-theorem-args-verbose-help = Tăng mức chi tiết chẩn đoán trong đầu ra mà con người đọc được
cargo-theorem-theorem-args-no_input-help = Tắt lời nhắc đối với các lệnh hỗ trợ tương tác
cargo-theorem-theorem-args-plain-help = Tắt các thành phần trang trí trong đầu ra mà con người đọc được
cargo-theorem-theorem-args-no_pager-help = Tắt phân trang đối với đầu ra mà con người đọc được
cargo-theorem-theorem-args-profile-help = Chọn một hồ sơ cấu hình có tên

# Help for the options of `cargo theorem context`.
cargo-theorem-theorem-context-args-json-help = Xuất tài liệu ngữ cảnh tác tử mà máy đọc được

# Command-line parser errors. Every variable is an opaque string.
clap-error-missing-argument = Thiếu đối số bắt buộc: { $argument }
clap-error-unknown-argument = Đối số không xác định: { $argument }
clap-error-invalid-value = Giá trị không hợp lệ cho { $argument }: { $value }
clap-error-missing-subcommand = Thiếu lệnh con. Các lựa chọn sẵn có: { $valid_subcommands }
