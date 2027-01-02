# Architectural decision record (ADR) 0023: Reusable theoremc-build library and stable build-script boundary

## Status

Accepted (2027-01-02). Extract discovery and suite rendering into the reusable
`theoremc-build` library and expose a stable build-script entry point through
`theoremc::build`.

## Date

2027-01-02

## Context and problem statement

Roadmap tasks 4.3.4 and 4.3.5 need reusable build discovery and suite
rendering. The root build script also needs to provide this service to
adopters. The existing `theoremc-build-support` crate was workspace internal,
adopters had no stable API, and fixtures copied selected support source files.

The crate boundary from
[ADR-0008](adr-0008-workspace-build-support-boundary.md) remains useful, but
its package name, API, adapter location, and no-downstream-contract statement
are replaced by this decision. This task remains outside the Kani vertical
slice in [ADR-0011](adr-0011-vertical-slice-first-roadmap-sequencing.md). It
does not establish a general policy to extract build support.

## Decision drivers

- Provide one fallible service to library consumers and future CLI commands.
- Give adopters a stable build-script entry point with one `theoremc`
  build-dependency, and keep filesystem authority explicit in the library.
- Share one fixture corpus and compile the real crate in tests.
- Preserve suite bytes and ordering except for approved path and control
  character handling.

## Decision

Rename `crates/theoremc-build-support` to `crates/theoremc-build`, package
`theoremc-build`, library `theoremc_build`. It is the reusable build
integration library. The root build script depends on it. It remains separate
from `theoremc-core`, `theoremc-macros`, and `cargo-theorem` in its normal and
test-support dependency graphs.

`prepare_suite` accepts a capability-scoped crate root and discovers the
`theorems` directory. Its `PreparedSuite::write_to` method accepts the output
directory. Callers can obtain Cargo directives without launching a process.
`theoremc-build` also provides the stable `emit_suite_from_env_or_exit()`
adapter. The root crate re-exports the same function as
`theoremc::build::emit_suite_from_env_or_exit()`, which adopters call from
their build scripts. Later CLI tasks call the fallible service directly. They
add no command in this task.

`BuildScriptContext::from_cargo_env` remains the only annotated process
environment read for this boundary and obtains `CARGO_MANIFEST_DIR` and
`OUT_DIR` once. The adapter opens those directories with ambient authority,
then uses the capability-based API. This preserves the composition root in
[ADR-0022](adr-0022-environment-seam-boundaries.md), which is amended only to
record the new crate path.

### Cargo directive and failure contracts

A rerun path containing a line feed or carriage return, or ending in a Unicode
whitespace character, cannot be represented exactly in Cargo's line-oriented
directive format. Keep the theorem in the suite and in `rerun_paths()`, omit
its individual rerun directive, and emit one
`cargo::warning=build.unwatched_path: <escaped path>` directive. The root
`theorems` watch still covers changes beneath that directory. A later
`cargo theorem build-script check` must account for the fact that emitting any
`rerun-if-changed` directive disables Cargo's default rerun on any package file
change.

Build failures emit one sanitized `cargo::error=<code>: <message>` line, flush
standard output, and exit with status 1. Codes match `^build\.[a-z_]+$` and are
the diagnostic contract. Messages are descriptive. Paths and control characters
are escaped to prevent additional directive lines.

Reject symbolic links at or below `theorems` with `build.symlink_unsupported`
and the crate-relative link path. Following links would require an additional
containment policy.

### Suite representation and errors

Crate-relative paths use `/` separators. Ordering compares path segments in
sequence, with each segment compared by UTF-8 bytes. Existing ASCII escaping is
retained. Non-ASCII control characters and bidirectional formatting characters
U+202A–U+202E and U+2066–U+2069 are escaped as `\u{...}` so generated Rust
source passes rustc's lint.

Writing compares previous suite bytes and atomically renames a temporary
sibling into place. A failed write removes the temporary file best-effort.
Errors distinguish discovery (`PrepareError`), suite writing (`WriteError`),
and the private environment and directory-opening boundary
(`BuildScriptError`). Each provides a stable diagnostic code through
`BuildDiagnosticCode`. Codes remain provisional until roadmap task 8.1.2
defines their long-term compatibility policy.

The theorem root stays fixed at `theorems`. A future configurable root will use
a new additive API taking an options value.

## Fixture and reuse policy

Fixtures use the actual workspace crate through a path dependency. They do not
copy implementation sources. The shared corpus and its `materialize` operation
live behind the crate's `test-support` feature and are re-exported by
`crates/test-helpers`. The owning crate defines corpus cases, while tests and
future command implementations consume them without a dependency cycle. Fixture
templates and their committed locks track each distinct dependency graph and
are warmed before timed fixture tests.

## Alternatives considered

### Keep the old crate beside a new crate

Rejected because it splits one responsibility and leaves callers with two build
integration packages.

### Put the service in the root facade

Rejected because the root `build.rs` cannot use its own package as a build
dependency.

### Add a `build` feature or require adopters to depend on `theoremc-build`

Rejected because the feature makes the promised facade function conditional.
Directly depending on `theoremc-build` saves little: `theoremc-macros` already
compiles `theoremc-core` for the host, which supplies the capability and error
dependencies.

### Store fixture cases as data files

Rejected because this requires a parser dependency and cannot represent
symbolic links or a file where a directory is expected.

### Reject paths that cannot form an exact rerun directive

Rejected because Cargo directives have no escaping syntax, while the root
directory watch already detects changes under `theorems`. Omitting the
individual watch and warning preserves suite output without losing invalidation.

## Consequences

- Adopters use one stable facade build dependency and do not copy adapter
  code.
- Build discovery, rendering, directives, and errors can be exercised through
  a fallible library API without invoking Cargo.
- Capability access and the existing environment composition root remain
  visible boundaries.
- Fixtures exercise the real crate and one shared corpus, at the cost of
  maintaining a lock template for each dependency graph.
- Emitting rerun directives changes Cargo's package-wide default invalidation
  behaviour. Future build-script commands must state their watch coverage.
- The crate rename is atomic. No crates.io package or existing project user
  depends on the old name.
