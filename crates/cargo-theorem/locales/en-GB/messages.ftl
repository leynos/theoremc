# Messages for `cargo theorem` in the `en-GB` locale.
#
# Every key is derived from the command definitions; never rename one.
# Comments stay in English in every catalogue. Text in backticks and
# placeables such as { $argument } must survive unchanged.
# See docs/translators-guide.md before editing.

# Command summaries.
cargo-theorem-about = Outer wrapper matching Cargo's external-subcommand argument convention
cargo-theorem-theorem-about = Theoremc's Cargo-native command root
cargo-theorem-theorem-context-about = Emit the compact, versioned agent command context

# Help for the options that every command accepts.
cargo-theorem-theorem-args-color-help = Preferred colour policy: `auto`, `always`, or `never`
cargo-theorem-theorem-args-emoji-help = Preferred emoji policy: `auto`, `always`, or `never`
cargo-theorem-theorem-args-progress-help = Preferred progress display: `auto`, `always`, or `never`
cargo-theorem-theorem-args-accessibility-help = Preferred accessibility policy: `auto`, `on`, or `off`
cargo-theorem-theorem-args-width-help = Preferred terminal width; absent values use the renderer default
cargo-theorem-theorem-args-locale-help = Locale requested for human-readable command output
cargo-theorem-theorem-args-config_path-help = Explicit config path, kept out of the merged application settings
cargo-theorem-theorem-args-quiet-help = Suppress non-essential human-readable output
cargo-theorem-theorem-args-verbose-help = Increase diagnostic detail for human-readable output
cargo-theorem-theorem-args-no_input-help = Disable prompts for commands that support interaction
cargo-theorem-theorem-args-plain-help = Disable decorative human-renderer output
cargo-theorem-theorem-args-no_pager-help = Disable paging for human-readable output
cargo-theorem-theorem-args-profile-help = Select a named configuration profile

# Help for the options of `cargo theorem context`.
cargo-theorem-theorem-context-args-json-help = Emit the machine-readable agent context document

# Command-line parser errors. Every variable is an opaque string.
clap-error-missing-argument = Missing required argument: { $argument }
clap-error-unknown-argument = Unknown argument: { $argument }
clap-error-invalid-value = Invalid value for { $argument }: { $value }
clap-error-missing-subcommand = Missing subcommand. Available options: { $valid_subcommands }
