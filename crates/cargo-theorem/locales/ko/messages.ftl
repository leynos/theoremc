# Messages for `cargo theorem` in the `ko` locale.
#
# Every key is derived from the command definitions; never rename one.
# Comments stay in English in every catalogue. Text in backticks and
# placeables such as { $argument } must survive unchanged.
# See docs/translators-guide.md before editing.

# Command summaries.
cargo-theorem-about = 외부 하위 명령의 인자에 대한 Cargo 규약을 따르는 바깥쪽 래퍼
cargo-theorem-theorem-about = Cargo에 통합된 theoremc의 명령 루트
cargo-theorem-theorem-context-about = 간결하고 버전이 지정된 에이전트용 명령 컨텍스트를 출력합니다

# Help for the options that every command accepts.
cargo-theorem-theorem-args-color-help = 선호하는 색상 정책: `auto`, `always` 또는 `never`
cargo-theorem-theorem-args-emoji-help = 선호하는 이모지 정책: `auto`, `always` 또는 `never`
cargo-theorem-theorem-args-progress-help = 선호하는 진행 상황 표시: `auto`, `always` 또는 `never`
cargo-theorem-theorem-args-accessibility-help = 선호하는 접근성 정책: `auto`, `on` 또는 `off`
cargo-theorem-theorem-args-width-help = 선호하는 터미널 너비입니다. 값이 없으면 렌더러의 기본값을 사용합니다
cargo-theorem-theorem-args-locale-help = 사람이 읽을 수 있는 명령 출력에 요청하는 로캘
cargo-theorem-theorem-args-config_path-help = 병합된 애플리케이션 설정에 포함되지 않는 명시적 설정 경로
cargo-theorem-theorem-args-quiet-help = 필수적이지 않은, 사람이 읽을 수 있는 출력을 표시하지 않습니다
cargo-theorem-theorem-args-verbose-help = 사람이 읽을 수 있는 출력의 진단 세부 정보를 늘립니다
cargo-theorem-theorem-args-no_input-help = 상호 작용을 지원하는 명령의 프롬프트를 사용하지 않습니다
cargo-theorem-theorem-args-plain-help = 사람이 읽을 수 있는 출력의 장식 요소를 사용하지 않습니다
cargo-theorem-theorem-args-no_pager-help = 사람이 읽을 수 있는 출력의 페이지 나누기를 사용하지 않습니다
cargo-theorem-theorem-args-profile-help = 이름이 지정된 설정 프로필을 선택합니다

# Help for the options of `cargo theorem context`.
cargo-theorem-theorem-context-args-json-help = 기계가 읽을 수 있는 에이전트 컨텍스트 문서를 출력합니다

# Command-line parser errors. Every variable is an opaque string.
clap-error-missing-argument = 필수 인자가 없습니다: { $argument }
clap-error-unknown-argument = 알 수 없는 인자입니다: { $argument }
clap-error-invalid-value = { $argument }의 값이 잘못되었습니다: { $value }
clap-error-missing-subcommand = 하위 명령이 없습니다. 사용할 수 있는 값: { $valid_subcommands }
