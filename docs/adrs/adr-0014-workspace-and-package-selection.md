# Architectural decision record (ADR) 0014: Workspace and package selection

## Status

Accepted. Resolve Cargo workspaces and package selectors through one
`cargo metadata` invocation behind the shared command runner, with exact
package-spec matching, fail-closed exclusions, and bounded usage diagnostics.

Amended by ADR-0015 (2026-11-29): the runner's reaping guarantee is qualified
by a bounded cleanup grace and a distinct cleanup failure.

Amended by ADR-0016 (2026-12-02): the runner gains `CommandRequest`,
protected-input declarations and validation, bookend capture, and the
backend-provider contract; the 4.2.1 adapter's call sites migrate in the same
change.

## Date

2026-11-29.

## Decision metadata

- Deciders: theoremc maintainers
- Technical story: roadmap 4.2.1, workspace and package resolution through the
  stable `cargo metadata` JSON protocol
- Supersedes: nothing. Amends the crate-boundary guidance in
  [the developers' guide](../developers-guide.md) §3.8 and the crate table in
  [the CLI design](../cargo-theorem-cli-design.md) §5 for workspace selection
  and process execution specifically.

## Context and problem statement

`cargo theorem` is a Cargo external subcommand. Cargo starts it in the caller's
current directory and passes neither the workspace root nor a package
selection. Every later project command needs that answer: `list`, `get`,
`check`, and `generate` inspect it; `init` and the scaffolding commands mutate
it; `run` executes inside it.

The phase 4 foundation resolves no project at all. Its only registered command
is `context --json`, and the application still uses `"."` as the project root in
`crates/cargo-theorem/src/cli.rs`. Configuration discovery cannot find
`theoremc.toml` at the workspace root until a resolution service supplies that
root.

The CLI design §6.4 fixes the selector surface but leaves these questions
implicit:

- what a package identifier is, and which Cargo package-ID forms theoremc
  accepts;
- which exit class an unknown or ambiguous package uses;
- what "eligible members" means, and whether eligibility is decided now;
- whether the selectors are Clap-global flags;
- how `cargo metadata` runs within bounded time and output;
- which Cargo behaviours theoremc keeps, and which it deliberately tightens.

The design also defers the package responsibility in Table 1: workspace
selection could live in the CLI package or in a library. The command runner
that design §12.1 sketches must be reachable from library-owned backend
providers, so its placement is constrained in a way that workspace selection's
is not.

## Decision drivers

- An agent-native CLI must fail closed: a silently ignored selector would let a
  later mutation widen beyond the caller's intent.
- Resolution must be read-only and free of network access, because it runs
  before any project-scope configuration is available.
- Diagnostic text must teach: unknown and ambiguous selections enumerate the
  valid package identifiers, within a bound.
- Every child process needs a deadline, bounded output, and guaranteed
  reaping, shared with the backend work that follows.
- Cargo owns workspace discovery, default-member selection, and package-ID
  formatting. Re-implementing any of them would drift.
- The workspace MSRV is Rust 1.89, and dependencies must respect it.

## Requirements

### Functional requirements

- Accept `--manifest-path <path>`, repeated `--package <spec>`,
  `--workspace`, and repeated `--exclude <spec>`.
- Read workspace members through `cargo metadata --format-version=1 --no-deps`.
- Resolve virtual workspaces, including their default members.
- Reject unknown and ambiguous packages with usage diagnostics that enumerate
  valid package identifiers.
- Keep excluded members out of every workspace selection.
- Anchor resolution on an explicit manifest independently of the current
  directory.
- Let single-target commands demand exactly one unambiguous package.
- Write no file in the inspected project and use no network.

### Technical requirements

- Create processes only through an injected command runner, with an argument
  vector and no shell.
- Bound the Cargo child with one deadline, bounded stdout and stderr, and
  guaranteed reaping.
- Read the process environment only through the injected
  `ortho_config::EnvSource` seam.
- Keep OrthoConfig, Clap, and `cargo_metadata` out of the facade and the
  reusable theorem crates.
- Emit `tracing` spans for project resolution and child-process execution,
  carrying no paths, specs, or raw stderr.

## Options considered

### Option A: `workspace` and the runner both in `cargo-theorem`

Rejected. The runner would be unreachable from backend providers that later
live in library crates, because a library cannot depend on `cargo-theorem`
under design §5. Roadmap 4.4.1 could not extend it.

### Option B: a `theoremc-project` crate for resolution and the runner

Rejected. It has no second consumer for resolution: every consumer is a CLI
command, build scripts obtain their package from `CARGO_MANIFEST_DIR`, and the
planned `theoremc-build` is a dependency of every later consumer.

### Option C: `workspace` in `cargo-theorem`, runner in `theoremc-runner`

Accepted. Design Table 1 already names `theoremc-runner` for the command
execution abstraction, and design §12.1 places the provider interface there.
The selection kernel takes only CLI inputs and feeds only CLI commands, so the
CLI package is its narrowest correct home.

### Option D: run `cargo pkgid` for each selector

Rejected. `cargo pkgid` resolves dependencies and may write `Cargo.lock`. It
also emits one package at a time, so a workspace selection would spawn
unbounded children.

## Decision outcome / proposed direction

### Placement

The selection kernel, the `cargo metadata` adapter, the selector argument
structs, and the resolution service live in the `cargo-theorem` package as
`pub mod workspace`. The diagnostic types live in `cargo_theorem::diagnostic`
so that later `backend.*` and `run.*` codes do not import a workspace-specific
type.

The bounded command runner lives in a new library crate,
`crates/theoremc-runner`, which owns `CommandRunner`, `SystemCommandRunner`,
and the process data types. It depends on neither Clap, OrthoConfig, nor
`cargo_metadata`.

Extraction trigger: move `workspace` into a library when a package other than
`cargo-theorem` needs it.

### Package specifications

A package specification has one of four forms:

- `name`;
- `name@version`;
- `name:version`, where the version may be partial: `1`, `1.4`, or `1.4.3`,
  with optional pre-release and build metadata on a complete version;
- a complete package ID exactly as `cargo metadata` prints it, recognized by
  containing `://`.

Names follow Cargo's grammar: they cannot start with an ASCII digit, the first
character is a Unicode XID start character or `_`, and later characters are
Unicode XID continuation characters or `-`. Matching is exact and considers
workspace members only. There is no case folding, no `-`/`_` normalization, no
prefix matching, and no matching of non-members. A specification without a
pre-release does not match a pre-release version, and a specification without
build metadata ignores the member's build metadata, matching Cargo's
`PartialVersion`. A non-ID spec containing `*`, `?`, or `[` is rejected as
`package.glob_unsupported`; ID specs are exempt because a path may contain `[`.
Names are the canonical identifiers in every output, because Cargo guarantees
they are unique within a workspace. `name@version` is the documented stable
fully-qualified form; package IDs are opaque and their format changed in Cargo
1.77.

Partial versions are parsed by a small in-crate parser built on `semver` rather
than `cargo-util-schemas::PackageIdSpec`, because version 0.14.3 of that crate
declares Rust 1.97, above the workspace MSRV, and would add `toml`, `url`, and
`jiff` for a grammar subset under 150 lines.

### Selection rules

- With no selector, the result is Cargo's `workspace_default_members`.
- `--package` may repeat. The result is the union of the matches, sorted by
  name and deduplicated.
- `--workspace` selects every member. In this task every member is eligible.
- `--exclude` requires `--workspace`, enforced by Clap `requires`.
- `--package` conflicts with `--workspace`, enforced by Clap
  `conflicts_with`.
- Every spec that matches no member is an error, including an `--exclude`
  spec, where Cargo only warns.
- An empty final selection is an error.
- Unmatched specs are reported in command-line order, bounded to 50 entries
  with a total count.

Eligibility is decided now for later commands, though nothing narrows it in
this task: a command that narrows eligibility applies the filter after
selection; `--package` and `--exclude` specs are always validated against all
members, so narrowing never turns a working exclude into an error; and an
explicit `--package` that names an ineligible member yields
`package.ineligible` in the narrowing command that introduces it.

### Argument structs

Two `clap::Args` structs are flattened into each project command. They are not
Clap-global arguments, because `context` must not accept them:

- `WorkspaceSelectorArgs`: `--manifest-path`, repeated `--package`,
  `--workspace`, and repeated `--exclude`. It serves read-only and
  workspace-capable commands.
- `SinglePackageArgs`: `--manifest-path` and at most one `--package`. It serves
  single-target mutation commands, so their help and agent context never
  advertise `--workspace`.

Both are long-option only. Cargo's `-p` short form is not added, because a
short flag would reserve `-p` across every future project command.

### Diagnostics and exit classes

One `DiagnosticCode` enum owns the code-to-class mapping. Its `class()` method
is the single mapping table:

| Class                 | Exit code | Diagnostic codes                                                                                                                                               |
| --------------------- | --------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Usage                 | 2         | `package.unknown`, `package.glob_unsupported`, `package.invalid_spec`, `selection.empty`, `selection.ambiguous`, `manifest.not_found`, `manifest.invalid_name` |
| Project state         | 4         | `manifest.unreadable`, `workspace.metadata_failed`                                                                                                             |
| External tool failure | 8         | `cargo.unavailable`, `cargo.terminated`, `cargo.timed_out`, `cargo.output_limit`, `cargo.metadata_invalid`, `cargo.unsupported_version`                        |

`manifest.unreadable` covers an explicit manifest that exists but cannot be
inspected, for example because a path component is not a directory or the
process lacks permission; the underlying filesystem error is preserved.
`workspace.metadata_failed` covers a Cargo run that completed with a non-zero
exit code, for example an invalid manifest, duplicate member names, no
`Cargo.toml` above the start directory, or an uninstalled pinned toolchain under
`RUSTUP_AUTO_INSTALL=0`. `cargo.terminated` means Cargo was killed by a signal.
`cargo.timed_out` also covers pipes held open past the grace period.
`cargo.unsupported_version` means `workspace_default_members` is absent.
Clap-level selector misuse remains `cli.usage`.

The pinned `arguments` keys are:

- `specs` and `flag` (`package` or `exclude`) for unmatched specs;
- `specs_total`;
- `valid_values_total` and `valid_values_truncated`;
- `suggestions`, at most five, ranked by normalized equality, then edit
  distance of at most two, then name;
- `cargo_exit_code` and `stderr_excerpt`, the last 4 KiB as lossy UTF-8 cut on
  a character boundary;
- `stderr_truncated`;
- `manifest_path`.

`valid_values` lists at most 50 member names in ascending order, matching the
default list limit in design §8.5.

### The `cargo metadata` invocation contract

- Program: the injected `CARGO` value, which Cargo sets for external
  subcommands, else `cargo`.
- Argument vector: `metadata --format-version=1 --no-deps --offline`, plus
  `--manifest-path <path>` when one is given explicitly.
- Working directory: the caller's start directory.
- Environment set on the child only: `RUSTUP_AUTO_INSTALL=0` and
  `CARGO_TERM_COLOR=never`.
- Deadline: 30 seconds.
- Stdout: at most 16 MiB with policy `Fail`, because truncated JSON is
  useless. Stderr: at most 64 KiB with policy `Truncate`, retaining the most
  recent bytes so a diagnostic keeps the end of Cargo's message.
- A relative `--manifest-path` is validated against the start directory and
  must name a file called `Cargo.toml`.

The limits are fixed constants in this task. Design §8.6 lets configuration
lower limits, but resolution runs before configuration discovery, so a
configurable deadline is deferred.

### Differences from Cargo

Theoremc deliberately differs from Cargo in these ways:

- An `--exclude` spec that matches no member is an error, not a warning.
- Globs in package specs are rejected rather than expanded.
- Excluded members are removed only from a workspace selection; Cargo's
  package-selection nuances for default members are reused, not re-derived.
- No other selection difference is intended.

### Minimum rustup version

Rustup 1.28.1 and later honour `RUSTUP_AUTO_INSTALL=0`. Earlier rustup versions
ignore the variable, so running `cargo-theorem theorem ...` directly, without
Cargo setting `CARGO`, could download a pinned but uninstalled toolchain
through the rustup proxy. The no-download guarantee therefore holds for rustup
1.28.1 or later. When Cargo dispatches the subcommand it sets `CARGO` to the
toolchain's real `cargo`, which bypasses the proxy.

### Telemetry

`theoremc_runner` emits a `process.run` span with the program file name, exit
code, elapsed milliseconds, stdout bytes, stderr truncation, and outcome.
`cargo_theorem::workspace` emits a `project.resolve` span with the anchor kind,
request kind, member and selection counts, and outcome. Spans carry no paths,
specs, or raw stderr, per design §17.2. Metrics are deferred to roadmap 4.5.4.

### Verification method

No Verus proof and no Kani harness is added. The kernel is a finite set
computation with exact string equality; it is checked by a bounded exhaustive
test against an independent bitmask oracle, named `rstest` tables, and
`proptest` properties. Cargo's default-member semantics, the read-only
behaviour of `cargo metadata`, and pipe and kill behaviour sit outside any
prover's reach and are checked against the real tool and real processes.

## Consequences

- Resolution performs one `cargo metadata` call per command invocation.
  `ResolvedSelection` keeps the snapshot, selection, workspace root, and stderr
  truncation facts so later command code does not re-run Cargo.
- `cargo_metadata` enables `serde_json`'s `unbounded_depth` feature through
  feature unification. Retained stdout is capped at 16 MiB before parsing,
  Cargo's TOML parser bounds nesting, and the input comes from local Cargo.
- Package IDs are opaque. Theoremc matches them by exact string equality and
  never parses their internals; only complete ID specs are accepted.
- `workspace_default_members` panics if dereferenced when Cargo did not emit
  the field. The adapter checks `is_available()` first and reports
  `cargo.unsupported_version` instead.
- Workspace selection does not move to a library unless a second consumer
  appears. Design §5 and developers' guide §3.8 are amended to record that
  exception and the `theoremc-runner` responsibility.
- The runner's surface is minimal and pre-1.0. Roadmap 4.4.1 extends the same
  trait with protected inputs, cancellation, and file-streamed sinks, and
  updates every caller in the same change; no compatibility layer is introduced.
- Reader threads that remain blocked after the pipe grace are detached and
  hold up to their stream limit in memory until the grandchild exits. This is
  acceptable only for one-shot commands; developers' guide §3.8 records the
  restriction, and roadmap 4.4.1 owns process-tree ownership.

## Trusted axioms

These upstream behaviours are trusted rather than verified locally:

- Cargo rejects a workspace whose members share a package name, so a bare name
  is never ambiguous among members.
- Cargo 1.71 and later emits `workspace_default_members`, computed with its own
  selection rules relative to the working directory or `--manifest-path`.
- `cargo metadata --no-deps` resolves no dependencies, writes no
  `Cargo.lock`, needs no network, and starts no `rustc`. The read-only
  integration test re-checks this axiom on every run.
- Within format version 1, Cargo only adds fields and enum values, and package
  IDs are opaque.
- Cargo sets `CARGO` for external subcommands.
- Rustup 1.28.1 and later honours `RUSTUP_AUTO_INSTALL=0`.
- `MetadataCommand::parse` deserializes format version 1 faithfully, and
  `WorkspaceDefaultMembers::is_available` reports whether the field was present.
- On Unix, a pipe's read end reaches end-of-file once every holder of the write
  end exits; killing the direct child does not close pipes that a grandchild
  holds.

## Amendments

- 2026-11-29: [ADR-0015](adr-0015-command-runner-cleanup-guarantee.md) qualifies
  the "guaranteed reaping" consequence and the runner contract. A child that
  cannot be signalled or reaped within the cleanup grace is reported as
  `CommandError::Cleanup`; the runner never waits without a bound.

## References

- [CLI design §5](../cargo-theorem-cli-design.md#5-architectural-boundaries)
- [CLI design §6.4](../cargo-theorem-cli-design.md#64-workspace-and-package-selection)
- [CLI design §8.3 to §8.6](../cargo-theorem-cli-design.md#83-json-envelope)
- [CLI design §12.1](../cargo-theorem-cli-design.md#121-provider-interface)
- [CLI design §17](../cargo-theorem-cli-design.md#17-observability)
- [Cargo book: `cargo metadata`](https://doc.rust-lang.org/cargo/commands/cargo-metadata.html)
- [Cargo book: Package ID specifications](https://doc.rust-lang.org/cargo/reference/pkgid-spec.html)
- [`cargo_metadata` 0.23.1 documentation](https://docs.rs/cargo_metadata/0.23.1/cargo_metadata/)
- [Rustup 1.28.1 release notes](https://github.com/rust-lang/rustup/releases/tag/1.28.1)
- [ExecPlan for task 4.2.1](../execplans/4-2-1-workspace-and-package-resolution.md)
