# Task 4.1.4: versioned JSON application contracts for `cargo theorem`

This ExecPlan (execution plan) is a living document. The sections `Constraints`,
`Tolerances`, `Risks`, `Progress`, `Surprises & discoveries`, `Decision log`,
`Outcomes & retrospective`, `Conformance basis`, and `Verification plan` must
be kept up to date as work proceeds.

Status: DRAFT (design review applied; reconciled with `main` and with #258;
awaiting user approval)

Branch: `4-1-4-versioned-json-application-contracts`

Roadmap item: `4.1.4` in `docs/roadmap.md`.

## Purpose / big picture

`cargo theorem` is theoremc's Cargo subcommand. Roadmap tasks 4.1.1, 4.1.2,
4.1.3, 4.1.5, and 4.2.1 built its package, its OrthoConfig configuration spine,
its only registered command, `cargo theorem context --json`, and the
workspace-selection library that later commands use. Task 4.2.1 (#257) also
added two things this task builds on: the public `cargo_theorem::diagnostic`
module, which defines `ExitClass`, `DiagnosticCode`, and `Diagnostic` (the
fields of a JSON `error` object), and the `crates/theoremc-runner` package,
whose `SystemCommandRunner` is the only production site that starts a child
process. Every later command (list, get, check, run, backend management) will
print results for humans and for agents. Before those commands exist, the
application needs one fixed answer to four questions:

1. What does a machine-readable (`--json`) result or failure look like? This is
   the *JSON application envelope*: a versioned JSON object carrying
   `schema_version`, `kind`, `command`, `status`, and at most one of `result` or
   `error`. The `error` object is the existing `Diagnostic` serialization.
2. Which bytes go to standard output (stdout) and which to standard error
   (stderr)? These are the *stream invariants*. In JSON mode a success writes
   exactly one JSON document to stdout and nothing to stderr; a failure writes
   nothing to stdout and exactly one JSON diagnostic to stderr. Output from any
   child process must never appear beside that document.
3. Which process exit codes can a caller rely on? These are the *stable exit
   classes*, already enumerated by `ExitClass`: `0` success, `2` usage, `3`
   configuration, `4` project state, `5` backend unavailable, `6` verification
   mismatch, `7` verification incomplete, `8` external tool failure, `9`
   delivery failure, and `10` internal. This task makes the application honour
   them on every path.
4. How do the global human-output options (`--color`, `--emoji`, `--progress`,
   `--accessibility`, `--plain`, `--no-pager`, `--width`, `--locale`, `--quiet`,
   `--verbose`) behave? These are the *global renderer options*. Task 4.1.2
   already parses and merges them as strings; nothing yet validates them fully
   or makes them affect output.

This task delivers the application side of those contracts. Process creation
and output capture stay in `theoremc-runner`. Roadmap task 4.4.1 (#258) owns
bounded capture, its truncation semantics, its Verus proof, and the
specification of the real-child test that proves child output cannot leak
beside a JSON document; that test runs in the first change that wires a command
to the runner (decision `D16`).

Today, the observable behaviour is partial. `cargo theorem context --json`
writes the agent context to stdout. A configuration failure in JSON mode writes
a hand-built diagnostic (`write_json_diagnostic` in `cli_diagnostics.rs`) whose
`command` field is hard-coded to `["context"]` and whose codes are strings
outside `DiagnosticCode`. A failure to write a diagnostic exits with code `1`,
which is outside the taxonomy. Clap's help and parse errors ignore `--color`,
`NO_COLOR`, and `--width`. Nothing stops application code from starting a child
process outside the runner.

After this change a user or agent can observe the following. These examples
assume a built binary and an empty temporary working directory.

```console
$ cargo theorem context --json --config missing.toml; echo "exit=$?"
exit=3
```

Stdout is empty. Stderr holds exactly one line of JSON, shown here
pretty-printed:

```json
{
  "schema_version": "1",
  "kind": "cargo-theorem.diagnostic",
  "command": ["context"],
  "status": "error",
  "error": {
    "code": "configuration.not_found",
    "class": "configuration",
    "message_fallback": "configuration file 'missing.toml' was not found",
    "arguments": { "path": "missing.toml" },
    "valid_values": []
  }
}
```

```console
$ cargo theorem --color sometimes context --json; echo "exit=$?"
exit=2
```

Stderr holds one usage diagnostic whose `valid_values` field is
`["auto","always","never"]`. Running `NO_COLOR=1 cargo theorem --help` prints
help without ANSI escape sequences, while
`NO_COLOR=1 cargo theorem --color always --help` prints coloured help, because
an explicit command-line choice overrides the `NO_COLOR` convention.
`cargo theorem --help` ends with an "Exit status" section listing the ten exit
classes. The exact diagnostic codes and messages above are illustrative; the
implementation fixes them through snapshots.

The success document of `context --json` is preserved byte for byte: it is
still OrthoConfig's bare agent-context document (decision `D1`). Deliberate
changes are the diagnostic shapes and codes, exit code `1` becoming `10`, a bare
`cargo theorem` becoming a usage error (exit `2`), the rejection of invalid
`--width` and `--locale` values, and colour and width now applying to human
output.

This work closes the application side of roadmap task 4.1.4 and fixes the
contracts that tasks 4.2.3, 4.2.4, 4.4.1, 4.5.1, 6.2.2, and 8.3.2 build on.

## Constraints

- Do not begin implementation until the user explicitly approves this plan,
  including decisions `D1`, `D16`, `D18`, and `D19` and the roadmap edit in
  `EP-M5`.
- Keep every code change inside `crates/cargo-theorem/` and the repository
  spelling overlay. Documentation changes may touch `docs/`. Do not change
  `crates/theoremc-runner`, the reusable libraries (`theoremc-core`,
  `theoremc-macros`, `theoremc-build-support`, and the root `theoremc` facade),
  the workspace `clippy.toml`, `Makefile`, or CI workflows.
- Process creation and capture logic stay in `theoremc-runner`. Application
  code obtains child output only through
  `theoremc_runner::CommandRunner::run(&CommandSpec)`; it never builds a
  `std::process::Command`, and this task adds no runner caller.
- Do not implement any later command handler (`list`, `get`, `check`, `run`,
  `backend`, and so on). The registered command tree remains `context` only,
  and agent context must not advertise anything new (design §6.6).
- Reuse `cargo_theorem::diagnostic` (ADR-0014): extend `DiagnosticCode` and keep
  its single code-to-class table; do not introduce a parallel diagnostic or
  exit-class type.
- Preserve the `context --json` success document's shape and bytes.
- Do not fork or extend OrthoConfig's agent-context or documentation schemas
  (design §6.1).
- Machine-readable identifiers (schema versions, kinds, diagnostic codes, exit
  class names, status values, argument keys, valid values) are never localized
  (ADR-0002 decision 4; ADR-0009).
- Production code must not read the process environment except through the
  existing injected `ortho_config::EnvSource` seam created at the composition
  root (`process_sources()` in `crates/cargo-theorem/src/config/mod.rs`).
  Terminal detection is probed once in `run()` and injected; no in-process test
  calls `IsTerminal`. Tests must not mutate process environment; child
  processes may be configured with `Command::env_clear` and `Command::env`
  (AGENTS.md "Subprocess isolation is the sole exemption").
- No source file may exceed 400 lines. `src/diagnostic.rs` (366 lines),
  `tests/workspace_resolution_bdd.rs` (374), `src/config_tests.rs` (350),
  `tests/entry_points.rs` (330), `src/config/mod.rs` (310), `src/cli.rs` (299),
  and `src/cli_tests/runner.rs` (296) are near the limit; they are split before
  they grow (see `EP-M1` and `EP-M3`). Tests live in `*_tests.rs` files or
  `*_tests/` directories so production lines can be counted mechanically.
- The workspace denies `self_named_module_files`; new module directories use
  `mod.rs`.
- Every module begins with a `//!` comment. Every `assert!`-family call carries
  a diagnostic message. No `unwrap`, `expect` outside tests, `print!`, or
  `eprint!` (workspace lints).
- Lints are not silenced. Item-scoped `#[expect(..., reason = "...")]` is the
  only permitted suppression; each expectation on a not-yet-used contract item
  names the roadmap task that will use it (AGENTS.md).
- Dependencies: every needed dev-dependency (`insta`, `googletest`,
  `pretty_assertions`, `proptest`, `rstest`, `rstest-bdd`, `rstest-bdd-macros`)
  is already declared by `crates/cargo-theorem` on `main`. No new runtime
  dependency and no new Cargo feature (including clap's `wrap_help`) is
  authorized. `ortho_config::LanguageIdentifier` provides locale validation and
  `std::io::IsTerminal` provides terminal detection.
- Pre-release interfaces: `cargo-theorem` is unreleased and has no external
  consumers, so changing its diagnostic codes, exit code `1`, and crate APIs
  needs no compatibility layer.
- ADR numbering: ADR-0014 and ADR-0015 are merged (#257); #258 takes ADR-0016;
  this task takes ADR-0017 (lowest pull-request number wins). Do not publish
  the ADR file under any other number.
- Completed ExecPlans (for example the 4.1.2 and 4.2.1 plans) must not be
  edited.

## Tolerances (exception triggers)

Comparison base: the merge base with `origin/main` (commit `06b7648` when this
plan was last reconciled). This ExecPlan file is excluded from every count
below.

Counting commands, run from the repository root:

```bash
base=$(git merge-base origin/main HEAD)
# Code: all Rust and feature files in the application package.
git diff --numstat "$base" -- 'crates/cargo-theorem/**/*.rs' \
  'crates/cargo-theorem/**/*.feature'
# Production Rust only (tests live in *_tests.rs files or *_tests/ dirs).
git diff --numstat "$base" -- 'crates/cargo-theorem/src/**/*.rs' \
  ':!**/*_tests.rs' ':!**/*_tests/**'
# Configuration: the package manifest, its Clippy file, the spelling overlay.
git diff --numstat "$base" -- 'crates/cargo-theorem/Cargo.toml' \
  'crates/cargo-theorem/clippy.toml' typos.local.toml
# Documentation, excluding ExecPlans.
git diff --numstat "$base" -- 'docs/**/*.md' ':!docs/execplans/**'
# Snapshot files are counted by number only.
git diff --name-only "$base" -- '**/snapshots/*.snap' | wc -l
```

Limits are net lines (additions minus deletions) and are enforced per category;
spare capacity in one category never offsets another.

- Files: if more than 42 non-ExecPlan files change (excluding `Cargo.lock`,
  `typos.toml`, and `.snap` files), stop and escalate. Snapshot files: at most
  16.
- Code: if code changes exceed 2,700 net lines, stop and escalate. Within that,
  production Rust must not exceed 1,100 net lines.
- Configuration: if configuration changes exceed 90 net lines, stop and
  escalate. (A crate-local `clippy.toml` that mirrors the root file accounts
  for most of this budget; see decision `D5`.)
- Documentation: if documentation changes (excluding ExecPlans) exceed 800 net
  lines, stop and escalate.
- Interface: if `theoremc-runner` or a reusable library API must change, the
  registered command tree must grow, or the application must spawn a child
  itself, stop and escalate.
- Dependencies: if any runtime dependency, Cargo feature, or dev-dependency
  beyond those already declared is needed, stop and escalate.
- Architecture: if the stream invariant cannot be enforced without a
  process-global mechanism other than the panic hook installed in `main.rs`, or
  if `context --json` would need to change shape, stop and escalate.
- Iterations: if a milestone's gates still fail after five fix attempts, stop
  and escalate.
- Time: if a milestone takes more than one working day, stop and escalate.
- Ambiguity: if a prototype gate (typed policy enums, Clap help width, JSON
  intent reparse, crate-local Clippy configuration) fails and its recorded
  fallback changes observable behaviour, stop and present options.

Budget derivation. The survey found no comparable history of budget increases:
the 4.1.2 plan set no line budget, and plans 3-1-2 (700 net lines), 3-2-2
(600), 3-3-1 (500), and 3-3-2 (500) record no raises; 3-3-2 instead split a
test file after the fact to respect the 400-line rule. The design review
removed the process runner and Verus work, which cut the first draft's estimate
by about 1,000 lines and 13 files. Reconciling with `main` removes the planned
`ExitClass` and `Diagnostic` types (about 120 lines, now reused) and adds the
reusable transcript assertions (about 180 lines), the `ApplicationError`
diagnostic variant (about 40), and moving existing test spawn sites behind one
helper (about 60). The estimate is about 960 net lines of production Rust
(envelope 120, emission and panic guard 240, renderer policy and human
rendering 300, JSON-intent detection 60, new diagnostic codes 60, rewiring and
file splits about 180) and about 1,450 lines of tests (unit 800, transcript
helpers 180, end-to-end 220, behavioural 250). The code and production budgets
add roughly 12–15% contingency. Documentation covers ADR-0017 (about 170
lines), design-document updates (about 200), the users' guide (about 170), the
developers' guide (about 160), roadmap text, and index entries; 800 lines
leaves about 15% contingency. The file estimate is about 36.

## Risks

- Risk: the OrthoConfig derive may not accept enum-typed fields with
  `clap::ValueEnum` on `GlobalOptions`. Severity: medium. Likelihood: medium.
  Mitigation: `EP-M3` starts with a prototype that converts `color` only and
  runs the precedence tests; fallback decision `D6` keeps `Option<String>`
  fields and converts in `resolve()`.
- Risk: without clap's `wrap_help` feature, `Command::term_width` may not wrap
  help text. Severity: low. Likelihood: high. Mitigation: `--width` bounds
  cargo-theorem's own human prose; help wrapping is applied only if the
  prototype shows Clap honours it (decision `D9`). Tests pin the width
  explicitly rather than relying on Clap defaults.
- Risk: Clippy may not read a crate-local `clippy.toml`, or the mirror of the
  root file may drift. Severity: medium. Likelihood: low. Mitigation: `EP-M2`
  proves the fence with a seeded violation before committing it, and a contract
  test asserts the crate file contains every setting line of the root file;
  fallback is the source-scan fitness test (decision `D5`).
- Risk: snapshot churn from Clap or OrthoConfig upgrades (help layout, default
  styles, the agent-context version). Severity: low. Likelihood: medium.
  Mitigation: snapshot plain help only, pin `Command::styles`, assert coloured
  help by stripping escapes and comparing with the plain snapshot, and reduce
  the agent context to its kind, version, and command paths before snapshotting.
- Risk: the panic guard interacts with partially written streams or loses
  diagnostics. Severity: medium. Likelihood: low. Mitigation: counting writers
  live outside the guarded closure and panics flow through the same fallback
  kernel as write faults; the hook records the message and location for the
  guard to report (decision `D4`).
- Risk: the JSON-intent reparse with `ignore_errors(true)` may not recover the
  command path for every malformed input. Severity: low. Likelihood: medium.
  Mitigation: the token scan stays as the fallback, and Clap acts as the oracle
  in a property test (`JSON-INTENT-1`).
- Risk: the real-child evidence for the subprocess clause lands after this
  task, in roadmap 4.2.4 (or 4.2.3). Severity: medium. Likelihood: certain (by
  design). Mitigation: the spawn fence and emitter tests bound the application
  side now; the reusable emitter and transcript assertions (`D18`, `D19`) make
  the later test exercise this task's rendering path; the roadmap records the
  owner and keeps the evidence pending until it passes (`EP-M5`).
- Risk: #258 and this branch both edit the 4.1.4 and 4.2.4 roadmap entries and
  cross-reference each other's ADR. Severity: low. Likelihood: high.
  Mitigation: whichever pull request merges second reconciles the roadmap text
  against the merged wording; ADR numbers are fixed by the lowest-number rule.

## Progress

- [x] (2026-11-16 18:40Z) Renamed the branch, set its upstream to
  `origin/4-1-4-versioned-json-application-contracts`, and titled the Lody
  session.
- [x] (2026-11-16 19:10Z) Reconnaissance: a Wyvern team surveyed tests, docs,
  plan history, and the OrthoConfig 0.10.0 sources; external prior art checked.
- [x] (2026-11-16 19:40Z) Initial draft written and committed.
- [x] (2026-11-16 20:30Z) Community-of-experts design review (structure and
  alternatives; contracts; failure modes and cost; verification rigour)
  completed and applied. Verdict: proceed with conditions; the conditions are
  folded into this revision.
- [x] (2026-11-16 21:00Z) Draft PR #260 opened.
- [x] (2026-12-01) Rebased onto `main` (`06b7648`, after #257) and reconciled
  with #258 (4.4.1): adopted the merged `diagnostic` module and
  `theoremc-runner`, handed capture ownership and the real-child test to #258
  and roadmap 4.2.4, and took ADR-0017.
- [ ] Plan approved by the user.
- [ ] `EP-M1` envelope, diagnostic codes, and exit classes.
- [ ] `EP-M2` emission, stream discipline, reusable transcript assertions, and
  the spawn fence.
- [ ] `EP-M3` global renderer options.
- [ ] `EP-M4` behavioural suite and contract hardening.
- [ ] `EP-M5` documentation, roadmap, and delivery.

## Surprises & discoveries

- Observation: #257 (roadmap 4.2.1) merged a public `cargo_theorem::diagnostic`
  module with `ExitClass` (all ten classes, `code()`, `as_str()`),
  `DiagnosticCode` (a closed `#[non_exhaustive]` enum whose `class()` method is
  the single code-to-class table), and `Diagnostic` (`code`, `message_fallback`,
  `arguments`, `valid_values`, serialized with `class` derived from the code
  and both collections always present). It also merged `crates/theoremc-runner`
  with `CommandRunner`, `CommandSpec`, `CapturedStream`, `CommandOutput`, and
  `SystemCommandRunner`, and took ADR-0014 and ADR-0015. Evidence:
  `crates/cargo-theorem/src/diagnostic.rs`;
  `docs/adrs/adr-0014-workspace-and-package-selection.md` "Diagnostics and exit
  classes". Impact: this plan reuses those types instead of defining its own
  (`D14`, `D15`), and its ADR becomes ADR-0017.
- Observation: #258 (roadmap 4.4.1, draft) assigns itself bookend capture, the
  capture-accounting Verus proof, and the specification (`EP-H1`) of
  `crates/cargo-theorem/tests/subprocess_output_isolation.rs`, which must land
  and pass with roadmap 4.2.4 (or 4.2.3 if it lands first). On failure, the
  child's stderr may appear only as the decoded value of
  `error.arguments.stderr_excerpt` (#258 `D26`). Evidence: #258's ExecPlan
  `docs/execplans/4-4-1-backend-provider-contract.md`, decisions `D22` to `D30`
  and section `EP-H1`. Impact: decision `D16`; this task makes its emitter and
  transcript assertions reusable by that test (`D18`, `D19`).
- Observation: OrthoConfig 0.11.0 (now the workspace version) and
  cargo-orthohelp 0.11.0 still provide no envelope, exit-class,
  renderer-option, or terminal-detection types, and `output_modes` is still
  always empty. Evidence: registry source search of both 0.11.0 crates. Impact:
  these contracts remain application-owned.
- Observation: OrthoConfig's upstream agent-native design (§6.2 "Structured
  output") defines the same JSON-mode contract and names a planned
  `JsonModeContract` with `success_stdout` (`one_json_document`),
  `failure_stderr` (`one_json_diagnostic`), and `subprocess_output_policy`
  (`capture_preview_and_log`, `inherit_only_in_human_mode`, `forbidden`)
  choices. Evidence: `docs/agent-native-cli-design.md` on OrthoConfig's `main`
  branch. Impact: the local glossary is a shadowing adapter under design §6.1;
  ADR-0017 uses OrthoConfig's vocabulary so task 4.5.1 can map onto it.
- Observation: the agent-context document's `kind` is
  `cargo-theorem.agent_context` and its `schema_version` is OrthoConfig's
  `"1"`, a different schema from the application envelope's `"1"`. Impact:
  consumers must dispatch on `kind` before `schema_version` (decision `D1`).
- Observation: Clap's own `Error::stream()` sends only `DisplayHelp` and
  `DisplayVersion` to stdout; `DisplayHelpOnMissingArgumentOrSubcommand` goes
  to stderr with code 2. Impact: a bare `cargo theorem` is a usage error.
- Observation: `serde_json` in this workspace does not enable
  `preserve_order`, so `serde_json::Value` sorts object keys. Impact: key order
  is checked from raw bytes or snapshots, never from a parsed `Value`.
- Observation: two references named in the task request,
  `docs/rstest-bdd-users-guide.md` and `docs/ortho-config-users-guide.md`, do
  not exist in this repository. Impact: use `docs/ortho-config/users-guide.md`,
  the root `tests/*_bdd.rs` bindings, and
  `crates/cargo-theorem/tests/workspace_resolution_bdd.rs` as the working
  references.
- Observation: 13 `.output()` calls in
  `crates/cargo-theorem/tests/entry_points.rs` and one in
  `tests/entry_points/agent_context.rs` spawn the binary directly. Impact: the
  spawn fence needs them behind one helper carrying a single item-scoped
  expectation (`EP-M1`, `EP-M2`).

## Decision log

- D1. Decision: `cargo theorem context --json` keeps printing OrthoConfig's
  bare agent-context document on success, unchanged; it is not wrapped in the
  application envelope. Its failures use the application diagnostic envelope.
  Every JSON document cargo-theorem writes carries `schema_version` and `kind`;
  `status` exists only in application envelopes, and consumers dispatch on
  `kind` before reading `schema_version`. OrthoConfig owns the context schema
  version. Rationale: design §14 states that the command emits OrthoConfig's
  document; OrthoConfig's ADR-0007 makes `context --json` the canonical
  introspection command across OrthoConfig applications; an agent reads the
  context before it knows this application's envelope. The strongest
  alternative, wrapping the document under `result`, would satisfy design
  §8.3's "All application JSON documents use a versioned envelope" literally,
  but no current consumer needs it. Consequence: the success envelope's first
  end-to-end producer is the first data command (4.2.3 or 4.2.4). Design §8.3
  is amended to name this single exemption. Confirmed by the user's instruction
  of 2026-12-01 to preserve the existing document shape.
- D2. Decision: the envelope body is a Rust enum (`Outcome::Result(T)` or
  `Outcome::Error(Diagnostic)`) from which `status` is derived, so
  `result`/`error` exclusivity and status agreement hold by construction. The
  `status` vocabulary is open: version 1 defines `success` and `error`, later
  slices may add values (for example an accepted asynchronous job), and
  consumers treat an unknown status as "inspect the exit code". Rationale:
  invalid states are unrepresentable; design §8.2 already anticipates other
  statuses.
- D3. Decision: in JSON mode, the complete document is serialized to an
  in-memory buffer before any byte is written, then written with one
  `write_all` and one `flush`. Emission functions take `OutputStreams` by
  value, so a run emits at most once. If writing stdout fails after zero bytes
  were accepted, one `output.write_failed` diagnostic is attempted on stderr;
  if any byte was accepted, or `flush` fails after `write_all` succeeded,
  nothing further is written anywhere. Either way the exit class is `internal`
  (10). If the failure diagnostic itself cannot be written to stderr, the
  original class is kept, because the exit code is then the only signal. Human
  mode uses the same fallback kernel. A broken pipe (`EPIPE`) is treated like
  any other write fault; whether it should become a distinct, documented
  environmental outcome is open question `Q1`. Rationale: at most one stream
  ever carries bytes, even under partial writes.
- D4. Decision: process exit codes are drawn only from the ten classes for any
  run in which `main` returns normally, except under an explicit passthrough
  mode that a later slice declares in agent context (design §8.4's
  `backend run --passthrough-exit-code`); even then a JSON diagnostic keeps its
  stable `class`. Clap's codes are normalized: only `DisplayHelp` and
  `DisplayVersion` exit `0` on stdout; every other Clap outcome, including help
  on a missing subcommand, exits `2` on stderr. Diagnostic write failures map
  as in `D3` instead of `1`. A panic is caught by `std::panic::catch_unwind`
  (with `AssertUnwindSafe`) around dispatch; the counting writers live outside
  the guarded closure, so a panic after `k` bytes is routed through the same
  fallback kernel as a write fault. `main.rs` installs once a panic hook, a
  named and separately unit-tested function, that records the panic message and
  `file:line` in a slot without printing or locking stderr; the guard reports
  it as `application.panic` (human mode prints
  `internal error: <message> at <location>`; JSON mode places the location in
  `arguments.location`). `main.rs` carries
  `#[cfg(panic = "abort")] compile_error!(…)` so an aborting profile cannot
  silently bypass the guard. Abort, stack overflow, and panics in detached
  threads remain outside the guarantee and are documented. Rationale: design
  §8.4 promises a stable taxonomy; codes `1` and `101` are outside it.
- D5. Decision: a production spawn fence. A crate-local
  `crates/cargo-theorem/clippy.toml` mirrors the root `clippy.toml` and adds
  `std::process::Command::spawn`, `::output`, and `::status` to
  `disallowed-methods` with the reason "start children only through
  theoremc_runner::CommandRunner (ADR-0014, ADR-0016, ADR-0017)". The fence
  applies only to `cargo-theorem`; `SystemCommandRunner` in `theoremc-runner`
  remains the one production spawn site, so process creation and capture stay
  in the runner. The test helper that spawns the binary carries one item-scoped
  expectation under AGENTS.md's subprocess exemption. A contract test asserts
  that every setting line of the root file appears in the crate file. Prototype
  gate: before committing, a seeded `Command::new("true").status()` in
  production code must make `make lint` fail; if Clippy does not read the
  crate-local file, fall back to a source-scan fitness test covering
  `std::process` imports (including aliases), `Command`, `Stdio`, and
  `MetadataCommand::exec`, with a fixture of an aliased import that the scan
  must flag. Rationale: a compile-time fence resolves call paths, so the
  application cannot bypass the runner's capture by accident.
- D6. Decision: the renderer policy vocabulary (`ColorPolicy`, `EmojiPolicy`,
  `ProgressPolicy` with `auto|always|never`; `AccessibilityPolicy` with
  `auto|on|off`) lives in `render::policy`; `config` imports it, and `render`
  never depends on `config`. At the `GlobalOptions` field level these become
  enums with `clap::ValueEnum` if the OrthoConfig derive supports it, so Clap
  rejects invalid values with an enumerated usage error and file values fail
  deserialization. Fallback: keep `Option<String>` fields and convert in
  `GlobalOptions::resolve()`. Rationale: typed values remove string matching
  from rendering and let agent context enumerate choices.
- D7. Decision: effective colour for a stream is resolved in this order. JSON
  mode disables all decoration. An explicit `always` or `never` given on the
  command line or in `THEOREMC_COLOR` wins. A non-empty `NO_COLOR` disables
  colour. A value from any configuration file (system, user, or project)
  applies next. `--plain` disables colour. A non-empty `CLICOLOR_FORCE` other
  than `0` enables colour. `TERM=dumb` disables colour. Otherwise colour
  follows whether that stream (stdout or stderr, separately) is a terminal.
  Emoji and progress follow the same shape without the `NO_COLOR` and
  `CLICOLOR_FORCE` steps; `--accessibility on` and `--plain` disable emoji and
  animated progress unless explicitly `always`. `auto` accessibility is
  documented as "detected by the implementation; no detection is currently
  performed", which today behaves as `off`. Before configuration files are
  loaded (parse failures and help), only command-line values, injected
  environment, and terminal facts apply. Rationale: no-color.org lets user
  configuration and flags override `NO_COLOR`, and the CLICOLOR convention puts
  `NO_COLOR` above `CLICOLOR_FORCE`; ranking all files below `NO_COLOR` is the
  conservative reading, because OrthoConfig does not report which scope
  supplied a value and a committed project file must not override a
  contributor's `NO_COLOR`.
- D8. Decision: `--quiet` and `--verbose` on the same command line are a Clap
  usage error (`conflicts_with`). A command-line selection of either overrides
  both values from lower sources. If neither is on the command line and the
  merged lower sources set both, the result is a configuration error naming
  both keys. Quiet suppresses non-essential human output but never diagnostics
  or JSON documents. Verbose adds the error source chain and the panic location
  to human diagnostics. Neither changes JSON documents.
- D9. Decision: `--width` must lie in `20..=1000` columns; the diagnostic
  carries `arguments.min` and `arguments.max`, the range keys later reused by
  `--limit` (design §8.5). Width bounds cargo-theorem's own human prose and is
  passed to Clap help only if the `EP-M3` prototype shows Clap honours
  `term_width` without `wrap_help`.
- D10. Decision: `--locale` must parse as a Unicode language identifier through
  `ortho_config::LanguageIdentifier`. The value is recorded in the render
  policy and passed to the application localizer, which remains
  `NoOpLocalizer`. Machine fields of JSON documents are locale-invariant; while
  the localizer is `NoOpLocalizer`, whole documents are too.
- D11. Decision: no pager is launched in this slice. `--no-pager` is resolved
  and recorded, and the policy reports paging disabled. Rationale: a pager is a
  child process with an inherited terminal; it belongs with the first command
  that produces long human output, and it must go through the runner.
- D12. Decision: `--json` stays a per-command flag on data-returning commands
  and is command-line only (design §6.5). For parse failures, JSON intent is
  detected first by a best-effort reparse of the same Clap `Command` with
  `ignore_errors(true)`, which also yields the longest recognized command path
  for the envelope's `command` field (possibly `[]`). If the reparse cannot
  decide, a token scan applies: a literal `--json` before any `--` separator
  that the registered grammar does not consume as an option value, where the
  value-taking options are derived from the Clap tree
  (`get_action().takes_values()`), not from a hand-kept list. A `--json` placed
  before the subcommand counts as intent and yields a usage diagnostic. Help
  and version output are always human.
- D13. Decision: version 1 of the envelope has a written compatibility policy,
  recorded in ADR-0017 and design §8.3. Consumers ignore unknown fields,
  dispatch on `kind` before `schema_version`, never rely on key order (the
  fixed order exists for snapshot determinism), and treat the exit code as
  authoritative. Additive changes are new optional fields, new codes, kinds,
  and status values, and new optional argument keys. Breaking changes are
  removing, renaming, or retyping a field, changing a code's meaning, and
  changing the class-to-code mapping. A breaking change to a command's `result`
  schema gets a new `kind` (for example a `.v2` suffix), not an envelope bump.
  Reserved, not implemented, names: `warnings`, `message` and `message_locale`
  (8.3.2), `location` (8.1.1), `related` and `artefacts` inside `error`, and a
  top-level `job`. Pagination's `next_cursor` lives inside `result`.
  `arguments` and `valid_values` are always present, as `Diagnostic` already
  serializes them.
- D14. Decision: diagnostic codes extend the merged closed `DiagnosticCode`
  enum, keeping its `class()` method as the single code-to-class table
  (ADR-0014). New codes: `cli.usage`, `cli.invalid_value`,
  `cli.unknown_argument`, `cli.missing_argument`, `cli.argument_conflict`
  (usage); `configuration.invalid`, `configuration.not_found`,
  `configuration.invalid_value`, `configuration.conflicting_verbosity`
  (configuration); `output.write_failed`, `application.serialization`,
  `application.panic` (internal). Where the same problem can arise from the
  command line or from configuration, it gets one code per source (for example
  `cli.invalid_value` versus `configuration.invalid_value`), so each code still
  has exactly one class. The exact list is fixed by the snapshots. Rationale:
  the merged design already decided a closed, class-owning enum; a validated
  string newtype (proposed by the design review) would contradict ADR-0014
  without a consumer that needs it.
- D15. Decision: the envelope and emission types live in new crate-private
  modules (`protocol` and `emit`) beside the public `diagnostic` module. No
  production `Deserialize` is derived for envelopes; tests parse documents as
  `serde_json::Value` (or raw bytes for key order) and validate them with
  test-only code independent of the Rust types. `Envelope::success` carries an
  item-scoped
  `#[expect(dead_code, reason = "first producer: roadmap 4.2.4 or 4.2.3")]`
  until a data command uses it. Rationale: the first production caller is
  inside this crate, so nothing needs a wider surface.
- D16. Decision (user, 2026-12-01): follow #258's lead on child-process
  capture. #258 (roadmap 4.4.1) owns bounded capture, its truncation semantics
  (bookend capture and the `OverflowPolicy` retention rules), its Verus proof
  (the capture-accounting kernel mirrored from
  `crates/theoremc-runner/src/capture.rs`), and the specification of the
  application-facing no-leak test (`EP-H1`:
  `crates/cargo-theorem/tests/subprocess_output_isolation.rs`), which is
  committed and must pass in the integration pull request of roadmap 4.2.4, or
  4.2.3 if that lands first (#258 `D23`). The runner contract this task relies
  on is
  `theoremc_runner::CommandRunner::run(&CommandSpec) ->
  Result<CommandOutput, CommandError>`,
  with `SystemCommandRunner` as the only production spawn site and child
  stdout and stderr returned as `CapturedStream`s; it is recorded in ADR-0014
  and ADR-0015 (merged) and ADR-0016 (#258). Process creation and capture logic
  stay in the runner. This task delivers the application side: the emitter, the
  stream invariants for every byte the application writes, the spawn fence
  (`D5`), and reusable emitter and transcript assertions (`D18`, `D19`). It
  adds no Verus proof and no runner code. Every obligation remaining here is
  over a finite domain and is established exhaustively by ordinary tests.
- D17. Decision: `cargo theorem --help` gains an "Exit status" section
  generated from the existing `ExitClass` (an `ALL` array added beside it, tied
  to the enum by a wildcard-free `match`), listing each code, class, and
  meaning. Rationale: design §14 asks for exit-code contracts to be
  discoverable, and the agent-context schema has no field for them.
- D18. Decision: the emitter is the rendering path for every later command,
  including the first one that runs a child. `ApplicationError` gains a
  `Diagnostic(cargo_theorem::diagnostic::Diagnostic)` variant (with `From`
  conversions from the workspace error types, which already build
  `Diagnostic`s), and command handlers return
  `Result<CommandOutput, ApplicationError>`. `emit` renders a successful
  `CommandOutput` as a success envelope (or OrthoConfig's document for
  `context`) and an `ApplicationError` as one diagnostic envelope whose
  `arguments` pass through unchanged, so a runner failure's `stderr_excerpt`
  reaches the JSON exactly as #258's `D26` expects. The developers' guide names
  this as the one path a 4.2.x handler uses. Rationale: the user requires
  #258's integration test to exercise the same rendering path as this task's
  tests.
- D19. Decision: binary-level transcript assertions live in
  `crates/cargo-theorem/tests/common/transcript.rs`, included with
  `#[path = "common/transcript.rs"] mod transcript;` like the existing
  `tests/common/workspace_fixture.rs`. They provide: `Transcript` (exit code,
  raw stdout bytes, raw stderr bytes) built from `std::process::Output`;
  `single_json_document(bytes)` using `serde_json::StreamDeserializer` (one
  value, then only trailing whitespace);
  `assert_json_success(&transcript, kind)` and
  `assert_json_failure(&transcript, class)`, which check one document on the
  right stream, an empty other stream, the envelope rules of `ENV-1`, and
  agreement between `status`, `class`, and the exit code;
  `excise(document, pointer)` to remove one field's value (such as
  `/error/arguments/stderr_excerpt`) from both the parsed document and the raw
  bytes; and `assert_absent(transcript, marker)`. The isolated command builder
  moves from `tests/entry_points/process.rs` to
  `tests/common/isolated_command.rs`, carrying the single spawn-fence
  expectation. This task's own end-to-end tests use these helpers, so #258's
  `EP-H1` test reuses assertions that already pass. Rationale: shared
  assertions make the later real-child test check the same contract with the
  same code.

Open questions for approval:

- Q1. Should a broken pipe on stdout (for example `cargo theorem ... | head`)
  exit `10` like other write faults (the plan's default), or be documented as
  an expected environmental outcome that exits `10` silently in human mode?
- Q2. Resolved (2026-12-01): `D1` confirmed; the `context --json` document
  shape is preserved.
- Q3. Resolved (2026-12-01): `D16` follows #258. Capture, truncation, the
  proof, and the real-child no-leak test belong to #258 and roadmap 4.2.4 (or
  4.2.3); this task records that evidence as pending in the roadmap until the
  test passes.

## Outcomes & retrospective

Not started. Record outcomes, gate evidence, and lessons at each milestone.

## Context and orientation

The repository is a Cargo workspace. The root package `theoremc` is a library
facade; the reusable crates are `crates/theoremc-core`,
`crates/theoremc-macros`, `crates/theoremc-build-support`, and
`crates/theoremc-runner`. The application package `crates/cargo-theorem` owns
the `cargo-theorem` executable, which Cargo runs as `cargo theorem`. Cargo
passes the token `theorem` as the first argument, so direct invocation is
`cargo-theorem theorem <args>`.

Relevant files in `crates/cargo-theorem/src/` on `main` and their roles:

- `main.rs` calls `cargo_theorem::run(std::env::args_os())`.
- `lib.rs` declares `agent_context`, `cli`, `config`, `error` (private) and
  `diagnostic`, `workspace` (public), and re-exports `run`.
- `diagnostic.rs` (366 lines) defines `ExitClass`, `DiagnosticCode` (its
  `class()` is the code-to-class table), and `Diagnostic` with its serializer
  (`code`, `class`, `message_fallback`, `arguments`, `valid_values`).
- `cli.rs` (299 lines) declares the Clap types (`CargoEntry`, `CargoCommand`,
  `TheoremArgs`, `Commands`, `ContextArgs`), `run`, `run_with_io`,
  `run_with_sources_and_io` (the injected-source test seam taking
  `&mut dyn Write` for stdout and stderr), `execute`, `run_selected` (which
  writes the agent context straight to stdout), and the helpers that rebuild a
  configuration-only argument list.
- `cli_diagnostics.rs` (178 lines) renders Clap errors and application errors,
  scans argv for JSON intent (`parse_error_requests_json`, `takes_global_value`
  with a hand-kept option list), and hand-builds the JSON diagnostic with
  `serde_json::json!` (`write_json_diagnostic`, which hard-codes
  `"command": ["context"]` and uses string codes `cli.usage`,
  `configuration.invalid`, `application.internal`).
- `error.rs` (108 lines) defines `ApplicationError` (`Configuration`,
  `Serialization`, `Output`) and its exit-class mapping through `ExitClass`.
- `config/mod.rs` (310 lines) defines `ResolvedSettings`, `GlobalOptions`
  loading, `resolve()` with string policy validation, the `cmds` namespace
  validation, `process_sources()` (the environment composition root), and the
  selected-subcommand adapter `ResolvedCommand`. `context` skips the
  configuration merge unless `--config` or `THEOREMC_CONFIG_PATH` is given, so
  environment-sourced renderer errors are tested at the configuration layer.
- `config/global_options.rs` holds the `GlobalOptions` struct with the
  OrthoConfig derive; it is the only code that reads the process environment,
  under a documented `#[expect(clippy::disallowed_methods)]`.
- `agent_context.rs` builds the agent context from the Clap tree.
- `workspace/` (from 4.2.1) resolves package selections by running
  `cargo metadata` through `theoremc_runner::SystemCommandRunner`
  (`workspace/cargo_adapter.rs`), and maps failures to `Diagnostic`s
  (`workspace/error.rs`, `workspace/metadata_error.rs`), including the
  `stderr_excerpt` argument. No command calls it yet.

`crates/theoremc-runner` exposes `CommandRunner` (one method,
`run(&self, spec: &CommandSpec) -> Result<CommandOutput, CommandError>`),
`CommandSpec`, `StreamLimit`/`OverflowPolicy`, `CapturedStream`,
`CommandOutput`, `CommandError`, and `SystemCommandRunner`, which spawns with
null stdin and piped stdout and stderr. #258 extends this with bookend capture
and a proof; this task does not touch it.

Tests: `src/cli_tests.rs` and `src/cli_tests/runner.rs` drive
`run_with_sources_and_io` in-process with `ortho_config::MapEnv` sources and a
`FailingWriter`; `src/config_tests.rs` covers precedence;
`tests/entry_points.rs` (with
`tests/entry_points/{process,support, agent_context}.rs`) spawns the binary with
`env_clear()` and checks exit codes and streams;
`tests/workspace_resolution.rs` and `tests/workspace_resolution_bdd.rs` (with
`tests/features/`) cover 4.2.1 and share `tests/common/workspace_fixture.rs`
through `#[path]`.

Planned module map after this work (all under `crates/cargo-theorem/src/`):

- `diagnostic.rs` (existing, public): gains the new codes and `ExitClass::ALL`.
  If it would pass 400 lines, the code enum moves to `diagnostic/code.rs`.
- `protocol.rs` (new, crate-private, depends on `diagnostic`, `serde`, and
  `serde_json`): `SCHEMA_VERSION`, `Envelope<T>`, `Outcome<T>`, `Status`.
- `render/` (new, pure policy plus a human formatter, depends on `diagnostic`):
  `policy.rs`, `terminal.rs` (`TerminalFacts`), `human.rs`.
- `emit/` (new, the only module that writes to the output streams, depends on
  `protocol`, `diagnostic`, and `render`): `mod.rs` (`OutputStreams`,
  `CommandOutput`, emission functions), `counting.rs` (`CountingWriter`,
  `plan_fallback`), `panic_guard.rs`.
- `error.rs` gains the `Diagnostic` variant and maps every variant to a
  `Diagnostic`.
- `cli/` (split from `cli.rs` in `EP-M1`): `mod.rs` (Clap types and `run`),
  `dispatch.rs` (configuration resolution and handlers returning
  `CommandOutput`), `diagnostics.rs` (Clap error normalization),
  `json_intent.rs`.
- `config/renderer.rs` holds renderer validation.

Dependency direction: `diagnostic` ← `protocol` ← `emit` ← `cli`; `render`
depends on `diagnostic` only; `config` depends on `render::policy` for the
vocabulary only; nothing in `cargo-theorem` spawns a process.

Terms used in this plan:

- *Envelope*: the outer JSON object of every command result or diagnostic.
- *Kind*: a dotted, non-localized identifier naming the document type, such as
  `cargo-theorem.diagnostic`.
- *Exit class*: the named category of a process exit code, such as `usage`.
- *Render policy*: the effective, fully resolved set of human-output decisions
  (colour on or off per stream, emoji on or off, and so on) computed from
  options, environment, and terminal facts.
- *Fallback kernel*: the pure function `plan_fallback` that decides, from the
  number of bytes a stream accepted before a fault, whether a fallback
  diagnostic may still be written.
- *Spawn fence*: the Clippy `disallowed-methods` rule that makes starting a
  child process in `cargo-theorem` a lint error unless an item-scoped
  expectation documents a reviewed exception.
- *Transcript*: the exit code and the complete raw stdout and stderr bytes of
  one `cargo-theorem` process.
- *Real-child test*: #258's `EP-H1` test, in which a command runs a stub child
  through `SystemCommandRunner` behind this task's emitter.

Signposted documentation, all repository-relative:

- `docs/cargo-theorem-cli-design.md` §§5, 6.5, 6.6, 8.1-8.6, 12.1, 14, 15, 17,
  18 (the governing design).
- `docs/cargo-theorem-cli-users-guide.md` "JSON output and exit codes" (to be
  updated).
- `docs/adrs/adr-0002-library-first-internationalization-and-localization-with-fluent.md`
  decisions 1, 2, and 4; `docs/adrs/adr-0009-orthoconfig-cli-configuration.md`;
  `docs/adrs/adr-0014-workspace-and-package-selection.md` (diagnostics, exit
  classes, the runner);
  `docs/adrs/adr-0015-command-runner-cleanup-guarantee.md`.
- #258's ExecPlan `docs/execplans/4-4-1-backend-provider-contract.md` on branch
  `4-4-1-backend-provider-contract`: decisions `D22` to `D30` and section
  `EP-H1`; its ADR-0016 once published.
- `docs/developers-guide.md` §3.8 (the CLI package) and the environment
  injection section.
- `docs/ortho-config/users-guide.md` and
  `docs/ortho-config/cargo-orthohelp-design.md`.
- `docs/rust-testing-with-rstest-fixtures.md`,
  `docs/reliable-testing-in-rust-via-dependency-injection.md`,
  `docs/rust-doctest-dry-guide.md`,
  `docs/complexity-antipatterns-and-refactoring-strategies.md`, and
  `docs/documentation-style-guide.md`.
- `docs/theoremc-design.md` (DES) and `docs/theorem-file-specification.md`
  (TFS) are background only; this task changes neither theorem semantics nor
  file format.

Signposted skills: `execplans`, `rust-router`, `rust-errors`,
`rust-types-and-apis`, `domain-cli-and-daemons`, `rust-unit-testing`,
`proptest`, `rust-verification`, `hexagonal-architecture`, `codegraph-mcp` (use
`leta` or `rg` if the CodeGraph server is unavailable), `en-gb-oxendict-style`,
and `commit-message`.

External prior art consulted: the NO_COLOR convention (<https://no-color.org/>:
a non-empty `NO_COLOR` disables colour; user configuration and flags override
it); the CLICOLOR convention (<https://bixense.com/clicolors/>: `NO_COLOR`
overrides `CLICOLOR_FORCE`); OrthoConfig's agent-native CLI design §6.2 (JSON
mode contract and global option glossary); and Trevin Chow's "10 Principles for
Agent-Native CLIs" (stable exit taxonomy, enumerating errors).

## Conformance basis

Upstream artefacts, at `main` commit `06b7648`, plus #258's draft:

- `docs/roadmap.md` task 4.1.4 (`RM-4.1.4`): success requires snapshots for
  success and failure in human and JSON modes, and that subprocess output
  cannot leak beside a JSON document. Task 4.4.1 (`RM-4.4.1`, #258) owns the
  runner's capture and its proof; task 4.2.4 (`RM-4.2.4`) carries the
  real-child test.
- `docs/cargo-theorem-cli-design.md`:
  - `DES-CLI-8.2-STREAMS`: JSON-mode stream rules and the renderer option list.
  - `DES-CLI-8.3-ENVELOPE`: envelope fields, versioning, error shape.
  - `DES-CLI-8.4-EXIT`: the exit-class table.
  - `DES-CLI-6.6-SCOPE`: no unimplemented handler is advertised.
  - `DES-CLI-5-BOUNDARY`: application dependencies stay out of libraries; the
    command-execution abstraction belongs to the runner layer.
  - `DES-CLI-14-CONTEXT`: `context --json` emits OrthoConfig's document and
    should expose exit-code contracts.
  - `DES-CLI-18-TESTS`: snapshot, end-to-end, and behavioural layers.
- ADR-0002 decisions 2 and 4 (`ADR2-D2`, `ADR2-D4`); ADR-0009 (`ADR9`).
- ADR-0014 (`ADR14-DIAG`: one `DiagnosticCode` enum owns the code-to-class
  table; `ADR14-RUNNER`: `SystemCommandRunner` is the one production spawn
  site) and ADR-0015 (cleanup guarantee).
- #258 (`PR258-D23`, `PR258-D26`, `PR258-EP-H1`): ownership of the real-child
  test, the `stderr_excerpt` allowance, and the test specification; ADR-0016.
- `AGENTS.md`: environment injection, 400-line files, lint, test, and
  abstraction policy.
- No Terms of Reference document exists for this project; the roadmap and the
  design document serve as the requirement baseline.

Trace links:

- `RM-4.1.4` + `DES-CLI-8.3-ENVELOPE` + `ADR2-D2` + `ADR14-DIAG` -> `EP-M1` ->
  `ENV-1`, `CODE-1` tests and serialized-form snapshots.
- `DES-CLI-8.4-EXIT` + `DES-CLI-14-CONTEXT` -> `EP-M1`, `EP-M2` -> `EXIT-1`
  tests, the help "Exit status" snapshot, end-to-end exit assertions.
- `RM-4.1.4` + `DES-CLI-8.2-STREAMS` -> `EP-M2` -> `STREAM-1`,
  `JSON-INTENT-1`, `/dev/full` end-to-end test, transcript snapshots.
- `RM-4.1.4` (subprocess) + `DES-CLI-5-BOUNDARY` + `ADR14-RUNNER` -> `EP-M2` ->
  `STREAM-2` (fence) and `REUSE-1` (shared emitter and transcript assertions).
- `RM-4.1.4` (subprocess, real child) + `PR258-EP-H1` + `PR258-D26` ->
  `RM-4.2.4` -> `crates/cargo-theorem/tests/subprocess_output_isolation.rs`
  (pending; not evidence of this task until it passes).
- `DES-CLI-8.2-STREAMS` (renderer options) + `ADR2-D4` -> `EP-M3` ->
  `REND-1`, `CFG-1`, `LOC-1`, human snapshots.
- `RM-4.1.4` (snapshots) + `DES-CLI-18-TESTS` -> `EP-M1` to `EP-M4` ->
  end-to-end snapshot matrix and `rstest-bdd` scenarios.
- All of the above -> `EP-M5` -> ADR-0017, design, guides, roadmap.

Deviations to be recorded upstream, each approved with this plan:

- Decision `D1` narrows design §8.3's "All application JSON documents use a
  versioned envelope" by exempting the `context` success document.
- Decision `D16` splits `RM-4.1.4`'s subprocess clause: the application side is
  verified here; the real-child evidence is owned by #258's specification and
  roadmap 4.2.4, and stays pending in the roadmap until it passes.
- Decision `D7` ranks configuration-file colour values below `NO_COLOR`, a
  stricter reading than no-color.org's allowance for user configuration.

## Verification plan

This section lists each obligation, its method, and why the method can fail
when the implementation is wrong. Where Verus is warranted: nowhere in this
task. The only unbounded property in this area, capture accounting over
arbitrary chunk sequences, belongs to the runner and is proved by #258 (decision
`D16`). Every obligation remaining here ranges over a finite domain that
ordinary tests enumerate exhaustively, or is integration plumbing whose
evidence is the executable boundary. Kani is not used: there is no `unsafe`
code, no arithmetic beyond byte counting, and no bounded state machine larger
than the enumerations below.

### What this task verifies, and what the real-child test verifies

This task (#260) verifies, with evidence it produces itself:

- the envelope shape, the diagnostic codes, and the exit-class mapping
  (`ENV-1`, `CODE-1`, `EXIT-1`);
- that every byte the application writes goes through the emitter, which
  writes at most one JSON document to exactly one stream, under every
  write-fault and panic position (`STREAM-1`), including a real `/dev/full` run
  of the binary;
- that `cargo-theorem` production code cannot start a child process except
  through `theoremc-runner`, because the spawn fence fails `make lint` otherwise
  (`STREAM-2`);
- that renderer options are validated, resolved, and applied, and never alter
  a JSON document (`REND-1`, `CFG-1`, `LOC-1`);
- that a `Diagnostic` built by library code, including a runner failure's
  `stderr_excerpt` argument, renders through the same emitter unchanged, and
  that the shared transcript assertions accept correct transcripts and reject
  leaking ones (`REUSE-1`).

The real-child integration test (#258 `EP-H1`, landing with roadmap 4.2.4 or
4.2.3) verifies what this task cannot, because no command here runs a child:

- that a real child run through `SystemCommandRunner` behind a real command
  leaves exactly one JSON document on stdout and an empty stderr on success,
  and exactly one diagnostic on stderr and an empty stdout on failure;
- that the child's stdout and stderr markers appear only in the runner's
  captures, and in the transcript only as the decoded value of
  `error.arguments.stderr_excerpt` on failure (#258 `D26`);
- that a seeded fault giving the child the parent's stderr is caught.

Until that test passes, the roadmap records this evidence as pending and names
its owning task (`EP-M5`). This task's completion does not claim it.

### Invariants and lemmas

`ENV-1` envelope well-formedness. Every serialized envelope is a JSON object
whose keys appear in the order `schema_version`, `kind`, `command`, `status`,
then `result` or `error`; `schema_version` is `"1"`; `status` is `"success"`
when `result` is present and `"error"` when `error` is present; `result` and
`error` never both appear; `error` is the `Diagnostic` serialization with
`arguments` and `valid_values` always present; a diagnostic `kind` is
`cargo-theorem.diagnostic`; a success kind is
`cargo-theorem.<command path joined by ".">.result`.

- Method: construction by type (decision `D2`). A test-only validator written
  against `serde_json::Value` checks the field rules, and a test-only
  `serde::de::Visitor` over the raw bytes records key order (because `Value`
  sorts keys). A proptest generates envelopes whose outcome variant is chosen
  first (`prop_oneof![success, failure]`), with command paths from a small
  alphabet, arbitrary scalar argument values, and every `DiagnosticCode`, then
  serializes and validates. Named rstest rows pin one case per outcome so
  coverage never depends on generator luck. Two insta snapshots fix one success
  and one error serialization. The same validator is the core of the shared
  `assert_json_success` and `assert_json_failure` helpers (`D19`).
- Non-vacuity: the validator and key-order visitor are exercised by handwritten
  negative documents (both `result` and `error`; `status: "success"` with
  `error`; keys out of order; a missing `valid_values`), each of which must be
  rejected for the stated reason.
- Discharge: `cargo nextest run -p cargo-theorem envelope` passes.

`CODE-1` diagnostic codes. Every `DiagnosticCode` (old and new) matches
`^[a-z][a-z0-9_]*(\.[a-z][a-z0-9_]*)+$`, codes are unique, and each new code
maps to the class `D14` assigns.

- Method: an exhaustive loop over a `DiagnosticCode::ALL` array (tied to the
  enum by a wildcard-free `match`), plus rstest rows for each new code's class.
- Non-vacuity: a handwritten invalid code string is rejected by the grammar
  check used in the loop.

`EXIT-1` exit taxonomy. The map from `ExitClass` to process code is a bijection
onto `{0, 2, 3, 4, 5, 6, 7, 8, 9, 10}` with the design §8.4 names; an exit code
of `0` implies `status` `success` (or no JSON document, in human mode); `status`
`error` implies a non-zero exit code equal to the diagnostic's class code; for
every run in which `main` returns normally, no other code is returned.

- Method: exhaustive test over `ExitClass::ALL`; rstest rows mapping each Clap
  `ErrorKind` (including `DisplayHelpOnMissingArgumentOrSubcommand`) to its
  code and stream; the panic-guard tests below; and the shared transcript
  helpers, which check exit code against `status` and `class` in every
  end-to-end case.
- Non-vacuity: a negative row asserts that a stderr write failure on the
  failure path keeps the original class rather than `1`; the help snapshot
  shows all ten classes, so a dropped variant changes the snapshot.

`STREAM-1` emission. For each outcome (success, failure), each stdout fault
(none; fails before any byte; fails after `k >= 1` bytes; `write_all` succeeds
but `flush` fails), and each stderr fault (none; fails), in both JSON and human
mode, the bytes written satisfy: success without fault puts exactly one
document plus one newline on stdout and nothing on stderr (JSON mode); failure
without fault puts nothing on stdout and exactly one diagnostic plus one
newline on stderr; a fault after any accepted byte, or a flush fault, leads to
no further bytes on either stream and exit `10`; a fault before any byte leads
to exactly one `output.write_failed` diagnostic on stderr and exit `10`; a
stderr fault on the failure path keeps the original class. Hence stdout and
stderr are never both non-empty in JSON mode.

- Lemma `STREAM-L1`: `CountingWriter` reports exactly the bytes the inner
  writer accepted, including partial writes.
- Lemma `STREAM-L2`: the fallback decision depends only on whether the count
  is zero (`plan_fallback`).
- Method: an rstest table driving the real `emit` functions with scripted fake
  writers over the full product (2 outcomes × 4 stdout faults × 2 stderr faults
  × 2 modes = 32 cases), plus two panic rows: a handler that panics before
  writing and one that panics after `k` bytes reached stdout. A proptest feeds
  real envelopes through a writer that accepts a random number of bytes per
  call and faults at a random offset, choosing the fault class first so every
  class is generated. `STREAM-L1` has its own rstest rows (accept 0, 1, and `n`
  bytes per call).
- Non-vacuity: a handwritten bad transcript (bytes on both streams) is fed to
  the transcript checker and must be rejected; the zero-byte and partial rows
  differ in expected output, so swapping the branches of `plan_fallback` fails
  them.
- End-to-end evidence: on Linux, a test runs the binary with stdout redirected
  to `/dev/full` (`#[cfg(target_os = "linux")]`) and expects exit `10`, empty
  stdout, and one `output.write_failed` diagnostic on stderr.

`STREAM-2` no child spawned outside the runner. No production code in
`cargo-theorem` calls `std::process::Command::{spawn, output, status}`; any
future site needs a reviewed, item-scoped expectation whose reason names the
runner contract.

- Method: the spawn fence (decision `D5`), checked by `make lint` on every
  build, and a contract test that the crate-local `clippy.toml` contains every
  setting line of the root file.
- Non-vacuity: the `EP-M2` prototype records, in `Artefacts and notes`, the
  `make lint` failure produced by a seeded spawn in production code before the
  seed is removed. If the fallback source scan is used instead, its fixture
  with an aliased `use std::process as p;` must be flagged.
- Residual gap: whether a real child's output stays inside the runner's
  captures when a command emits JSON is the real-child test's obligation
  (pending, roadmap 4.2.4).

`REUSE-1` shared rendering path and assertions. A `Diagnostic` produced by
library code renders through `emit` with its `code`, `class`, and `arguments`
unchanged, and the shared transcript helpers accept every correct transcript
this task produces while rejecting leaking ones.

- Method: an in-process test builds the same failure #258's test expects (a
  `workspace.metadata_failed` diagnostic carrying a `stderr_excerpt` argument
  containing a marker, obtained through the existing workspace error mapping
  from a `CommandOutput` value constructed in the test, without spawning) and
  passes it through `ApplicationError::Diagnostic` and `emit`; it then applies
  `assert_json_failure` with `excise("/error/arguments/stderr_excerpt")` and
  `assert_absent(marker)` to the in-memory transcript. Every end-to-end test in
  this task uses `assert_json_success` or `assert_json_failure`.
- Non-vacuity: handwritten leaking transcripts (a marker on stdout beside a
  valid document; a marker in stderr outside the excised field; two documents
  on one stream; a valid document with a non-matching exit code) must each be
  rejected by the helpers.

`JSON-INTENT-1` JSON intent and command path for parse failures. The detector
reports JSON intent exactly when a `--json` token is meant as the flag, and
reports the longest recognized command path.

- Method: rstest rows for `context --json`, `--json context`,
  `--config --json context`, `--locale --json context`, `context -- --json`,
  `--config=--json context`, `context --json --color sometimes`, an unknown
  subcommand with `--json`, and no `--json`. A proptest builds argument vectors
  from a token alphabet (registered options, values, `--`, `--json`, subcommand
  names); whenever Clap parses the vector successfully, the detector's answer
  must equal Clap's parsed `json` flag and command path.
- Non-vacuity: the generator chooses whether `--json` is present, and as what,
  before building the vector, and named rows cover each placement.

`REND-1` render policy resolution. For every combination of mode (human, JSON),
command-line policy (`auto`, `always`, `never`, unset), `THEOREMC_COLOR` (unset,
`always`, `never`), file-sourced policy (unset, `always`, `never`), `--plain`
(unset, true), accessibility (`auto`, `on`, `off`), `NO_COLOR` (unset, empty,
non-empty), `CLICOLOR_FORCE` (unset, `0`, `1`), `TERM` (unset, `dumb`, `xterm`),
`stdout_is_terminal` and `stderr_is_terminal` (each true, false), the resolved
policy follows decision `D7`.

- Method: named rstest rows written as expected outputs, one per rule in `D7`
  and its boundaries (including `NO_COLOR=1` with `--color always`, expecting
  colour on; `NO_COLOR=1` with a file value `always`, expecting colour off;
  stdout a terminal with stderr not, expecting colour on stdout only); and
  partial properties enumerated over the whole product domain: JSON mode means
  everything off; an explicit command-line `never` means colour off; an
  explicit command-line `always` in human mode means colour on; `--plain`
  without explicit values means colour, emoji, and animated progress off;
  paging is always off.
- Non-vacuity: each property's antecedent is counted during enumeration and
  must hold for at least one case; each named row targets a distinct deciding
  rule, so reordering any two rules in `resolve` breaks at least one row.

`CFG-1` renderer value validation. Out-of-range widths, malformed locales,
unknown policy values, and verbosity conflicts are rejected with the right code
and class (`cli.*` and `usage` on the command line, `configuration.*` and
`configuration` from files or environment), with `valid_values` or `arguments`
(`min`, `max`, the offending key) naming the accepted set or range.

- Method: rstest tables over command-line, environment (`MapEnv`), and file
  sources, with width boundary rows `19`, `20`, `1000`, `1001`, a mixed-source
  verbosity row (`--quiet` on the command line with `verbose = true` in a file,
  expecting quiet and no error), and a same-source row (both in one file,
  expecting a configuration error).

`LOC-1` locale invariance of machine fields. For a fixed outcome, the JSON
machine fields are identical under any locale, and with `NoOpLocalizer` the
whole document is.

- Method: an in-process test injects a fake localizer that rewrites every
  message it is given, renders the same failure in JSON and human mode, and
  asserts that the JSON bytes equal those produced with `NoOpLocalizer` while
  the human rendering changed. An end-to-end check compares bytes with and
  without `--locale fr-FR`.
- Non-vacuity: the changed human rendering proves the localizer was invoked.

### Axioms (trusted external behaviour)

- `serde_json` serializes struct fields in declaration order and produces valid
  JSON; without `preserve_order`, `serde_json::Value` sorts keys;
  `StreamDeserializer` yields successive top-level values.
- `std::io::Write::write` returns the number of bytes accepted and
  `write_all` stops at the first error. A locked stdout is a `LineWriter`:
  bytes it accepts may sit in its buffer, but nothing is buffered unless at
  least one byte reached the descriptor, provided the buffer is empty before
  emission and each document ends in `\n`; the zero/non-zero decision is
  therefore sound.
- Rust ignores `SIGPIPE`, so a closed pipe yields `EPIPE` errors. Rust's
  runtime reopens closed descriptors 0 to 2 on `/dev/null`, and std treats
  `EBADF` on stdio as success, so `>&-` cannot be detected and ends in exit 0.
- Clap's `Error::kind()` and `Error::get(ContextKind::...)` expose the invalid
  argument, value, and valid values for value-validation errors, and
  `ignore_errors(true)` yields best-effort matches.
- `std::io::IsTerminal` reports whether a handle is a terminal.
- Cargo runs an external subcommand with the caller's stdio and passes the exit
  code through, but may itself print warnings on stderr first; stream-exact
  assertions therefore run the binary directly.
- Clippy reads `disallowed-methods` from the nearest `clippy.toml` above the
  crate's manifest directory (checked by the `EP-M2` prototype).
- `theoremc_runner::SystemCommandRunner` never gives a child the parent's
  stdout or stderr (ADR-0014, ADR-0015; proved and tested by #258). This task
  relies on it and does not re-verify it.

## Plan of work

Implementation proceeds through five milestones. Each ends with
`make check-fmt`, `make lint`, and `make test` passing (logs captured with
`tee` under `/tmp`, as in `Concrete steps`) and a commit. Each milestone works
outside in: its end-to-end transcript cases are written first as red tests,
then the unit-level red tests, then the green implementation, then a refactor
with the focused tests rerun. Assertions use `googletest`'s `expect_that!` with
`matches_pattern!` and `elements_are!` for diagnostics and `valid_values`,
`verify_that!` inside tests that return `Result`, and
`pretty_assertions::assert_eq!` for transcript and byte comparisons.

End-to-end transcripts are insta snapshots of the form
`exit: N\n--- stdout ---\n...\n--- stderr ---\n...`, produced by running the
binary directly through the shared isolated command builder, with the package
version filtered, and each is also checked with the shared
`assert_json_success` or `assert_json_failure` helper in JSON mode.

### EP-M1: envelope, diagnostic codes, and exit classes

Assigned: `RM-4.1.4`, `DES-CLI-8.3-ENVELOPE`, `DES-CLI-8.4-EXIT`,
`DES-CLI-14-CONTEXT`, `ADR2-D2`, `ADR2-D4`, `ADR14-DIAG`.

1. Refactor first (no behaviour change, existing tests green): split `cli.rs`
   into `cli/mod.rs`, `cli/dispatch.rs`, and `cli/diagnostics.rs` (the current
   `cli_diagnostics.rs`); move `cli_tests/runner.rs` cases that will grow into
   a second file; move the isolated command builder from
   `tests/entry_points/process.rs` to `tests/common/isolated_command.rs` and
   route every existing `.output()` call through one helper there. Commit.
2. Red: end-to-end transcripts `json_failure_configuration`
   (`theorem context --json --config missing.toml`) and `json_failure_usage`
   (`theorem --color sometimes context --json`), and the help snapshot with the
   "Exit status" section. Unit red tests: `protocol_tests.rs` (`ENV-1`),
   `diagnostic_code_tests.rs` (`CODE-1`), and new rows in `diagnostic_tests.rs`
   for `ExitClass::ALL`.
3. Green: add `protocol.rs` (`SCHEMA_VERSION`, `Envelope<T>` with a flattened
   `Outcome<T>`, `Status`); add the `D14` codes, `DiagnosticCode::ALL`, and
   `ExitClass::ALL` to `diagnostic.rs` (moving the code enum to
   `diagnostic/code.rs` if the file would pass 400 lines); add
   `ApplicationError::Diagnostic` and map every variant to a `Diagnostic`
   (`D18`); replace `write_json_diagnostic` with envelope serialization
   carrying the real command path; normalize Clap codes (`D4`); add the help
   "Exit status" section (`D17`); add the `dead_code` expectation on
   `Envelope::success` (`D15`).
4. Refactor and gate.

Acceptance: `ENV-1`, `CODE-1`, and the mapping half of `EXIT-1` discharged; the
two transcripts and the help snapshot accepted; existing end-to-end and
workspace tests pass with updated codes. End state: every JSON diagnostic uses
the merged `Diagnostic` inside the envelope. Recovery: revert the milestone
commits. Remaining gaps: emission discipline, panic guard, JSON intent, the
spawn fence, renderer.

### EP-M2: emission, stream discipline, reusable assertions, and the spawn fence

Assigned: `RM-4.1.4`, `DES-CLI-8.2-STREAMS`, `DES-CLI-8.4-EXIT`,
`DES-CLI-5-BOUNDARY`, `ADR14-RUNNER`, `PR258-D26`.

1. Red: `tests/common/transcript.rs` with its own negative-control tests
   (`tests/transcript_contract.rs`); the end-to-end `/dev/full` test (Linux) and
   `human_failure_usage` transcript (`theorem --color sometimes context`);
   `json_success_context` with the stdout document reduced to `kind`,
   `schema_version`, and command paths before snapshotting; unit tests
   `emit/emit_tests.rs`, `emit/counting_tests.rs`, `emit/panic_guard_tests.rs`,
   `emit/reuse_tests.rs` (`REUSE-1`), and `cli/json_intent_tests.rs`.
2. Green: add `emit/` with `OutputStreams` (owning the two writers, passed by
   value to emission functions), `CommandOutput` (an OrthoConfig document, an
   envelope, or human text), `CountingWriter`, `plan_fallback`, JSON and human
   emission (`D3`), and `panic_guard` (`D4`). Handlers in `cli/dispatch.rs`
   return `Result<CommandOutput, ApplicationError>`; only `emit` touches
   writers. `main.rs` installs the recording panic hook and carries the
   `cfg(panic = "abort")` guard. Replace `parse_error_requests_json` and
   `takes_global_value` with `cli/json_intent.rs` (`D12`; prototype the
   `ignore_errors(true)` reparse first and record the outcome). Convert every
   existing end-to-end JSON assertion to the shared helpers (`D19`).
3. Spawn fence (`D5`): prototype by adding `crates/cargo-theorem/clippy.toml`
   and a seeded spawn, confirm `make lint` fails, record the evidence, remove
   the seed; put the single item-scoped expectation on the shared spawn helper;
   add the mirror contract test (`tests/clippy_config_mirror.rs`). If the
   prototype fails, implement the fallback source scan instead and record why.
4. Refactor and gate.

Acceptance: `STREAM-1`, `STREAM-2`, `REUSE-1`, `JSON-INTENT-1`, and the panic
half of `EXIT-1` discharged. End state: every byte the application writes flows
through `emit`, panics and write faults map to the taxonomy, no child can be
spawned outside the runner without a reviewed exception, and the assertions
that PR #258's test needs exist and pass. Recovery: revert. Remaining gaps:
renderer options, behavioural suite, docs.

### EP-M3: global renderer options

Assigned: `DES-CLI-8.2-STREAMS` (renderer list), `ADR2-D4`, `ADR9`.

1. Prototype (keep or discard by the end of this step): convert
   `GlobalOptions::color` to `Option<ColorPolicy>` with `clap::ValueEnum` and
   serde `rename_all = "lowercase"`, then run `config_tests.rs` and the
   agent-context tests. If precedence holds and agent context still generates,
   keep typed enums for all four policies (`D6`); otherwise revert to strings
   and record the evidence. Also check whether Clap wraps help at
   `Command::term_width(n)` without `wrap_help` (`D9`).
2. Red: transcripts `json_failure_width` (`theorem --width 5 context --json`),
   `human_success_help` (plain, `TERM` unset, explicit width) and the coloured
   help check (`--color always --help` stripped of escapes equals the plain
   snapshot and contains `ESC[`); the `NO_COLOR` pair; unit tests
   `render/policy_tests.rs`, `render/human_tests.rs` (human-renderer snapshots
   of a `configuration` diagnostic with colour on, off, plain, and verbose —
   the human configuration failure is not reachable end to end, because
   `context` requires `--json` and help never loads configuration),
   `config/renderer_tests.rs`, and the `LOC-1` test.
3. Green: add `render/` (`policy.rs`, `terminal.rs`, `human.rs`); read
   `NO_COLOR`, `CLICOLOR_FORCE`, `TERM`, and `THEOREMC_COLOR` through the
   injected `EnvSource`; probe `TerminalFacts` in `run()` only. Add
   `config/renderer.rs` with width, locale, and verbosity validation (`D8` to
   `D10`), mapping command-line problems to `cli.*` codes (Clap `value_parser`
   range and `conflicts_with`) and file or environment problems to
   `configuration.*` codes. Render Clap help and errors with
   `StyledStr::ansi()` when colour is on and plain text when off, set
   `ColorChoice::Never` on the command so only the policy decides, and pin
   `Command::styles`.
4. Refactor and gate.

Acceptance: `REND-1`, `CFG-1`, and `LOC-1` discharged. End state: renderer
options are typed, validated, and applied. Recovery: revert; if a prototype
failed, only its fallback path remains. Remaining gaps: behavioural suite, docs.

### EP-M4: behavioural suite and contract hardening

Assigned: `RM-4.1.4` (snapshots), `DES-CLI-18-TESTS`.

Add `crates/cargo-theorem/tests/features/output_contract.feature` and
`crates/cargo-theorem/tests/output_contract_bdd.rs` (bound with
`#[scenario(path = "tests/features/output_contract.feature", name = ...)]`,
following `tests/workspace_resolution_bdd.rs`). Steps run the binary directly
through the shared isolated command builder and assert with the shared
transcript helpers; the environment step configures only the child
(`Command::env`).

```gherkin
Feature: cargo theorem output contracts
  Agents and humans rely on one versioned JSON document per invocation,
  stable exit classes, and renderer options that never corrupt JSON.

  Scenario Outline: JSON mode writes exactly one document to one stream
    Given an isolated working directory
    When I run cargo theorem with "<arguments>"
    Then the exit code is <code>
    And <stream> contains exactly one JSON document of kind "<kind>"
    And <other> is empty

    Examples:
      | arguments                             | code | stream | other  | kind                        |
      | context --json                        | 0    | stdout | stderr | cargo-theorem.agent_context |
      | --color sometimes context --json      | 2    | stderr | stdout | cargo-theorem.diagnostic    |
      | context --json --config missing.toml  | 3    | stderr | stdout | cargo-theorem.diagnostic    |
      | --width 5 context --json              | 2    | stderr | stdout | cargo-theorem.diagnostic    |
      | --locale not_a_locale! context --json | 2    | stderr | stdout | cargo-theorem.diagnostic    |
      | --quiet --verbose context --json      | 2    | stderr | stdout | cargo-theorem.diagnostic    |

  Scenario: An invalid choice enumerates the valid values
    Given an isolated working directory
    When I run cargo theorem with "--color sometimes context --json"
    Then the diagnostic lists the valid values "auto, always, never"

  Scenario Outline: NO_COLOR yields to an explicit colour choice
    Given an isolated working directory
    And the child environment sets "NO_COLOR" to "1"
    When I run cargo theorem with "<arguments>"
    Then stdout <presence> ANSI escape sequences

    Examples:
      | arguments             | presence    |
      | --help                | contains no |
      | --color always --help | contains    |

  Scenario: Renderer options never alter a JSON document
    Given an isolated working directory
    When I run cargo theorem with "--color always --emoji always --locale fr-FR context --json"
    Then stdout is byte-identical to the output of "context --json"

  Scenario: A closed output stream is an internal error with one diagnostic
    Given an isolated working directory
    And stdout is redirected to a full device
    When I run cargo theorem with "context --json"
    Then the exit code is 10
    And stderr contains exactly one JSON document of kind "cargo-theorem.diagnostic"
```

The last scenario is compiled only on Linux. By the end of this milestone the
end-to-end transcripts are `json_success_context`, `json_failure_usage`,
`json_failure_configuration`, `json_failure_width`, `human_success_help` (with
the "Exit status" section), and `human_failure_usage`. The locale and
coloured-help checks assert byte or stripped-text equality instead of adding
snapshots.

Acceptance: all scenarios pass, all snapshots reviewed and accepted, and the
three gates pass. End state: the application side of the roadmap success
criterion is demonstrated at the executable boundary. Recovery: revert.

### EP-M5: documentation, roadmap, and delivery

Assigned: every trace link.

- Write `docs/adrs/adr-0017-application-output-protocol-and-stream-ownership.md`
  recording decisions `D1` to `D5`, `D12` to `D19`: envelope shape, the
  compatibility policy, the context exemption and `kind` dispatch rule, the
  emission and panic policy, exit-code closure and its scope, the reuse of
  ADR-0014's diagnostic types, the spawn fence, and the ownership split with
  ADR-0016 (#258) for capture, truncation, proof, and the real-child test. Use
  OrthoConfig's `JsonModeContract` vocabulary (`one_json_document`,
  `one_json_diagnostic`, `capture_preview_and_log`) to describe the contract,
  and follow the ADR format in `docs/documentation-style-guide.md`. If #258 has
  not merged, reference ADR-0016 by number and #258's ExecPlan.
- Update `docs/cargo-theorem-cli-design.md`: §5 (the spawn fence; process
  creation and capture stay in `theoremc-runner`), §8.2 (decisions `D7` to
  `D12`, the pre-configuration limitation for parse errors and help, per-stream
  colour, and the split of evidence for the subprocess clause), §8.3 (context
  exemption, compatibility policy, reserved names, field order, trailing
  newline, `command` for parse failures, open `status` vocabulary), §8.4
  (closure scope, Clap normalization, panic and write-failure mapping,
  passthrough exception), and §14 (exit statuses published in help), each
  referencing ADR-0017.
- Update `docs/cargo-theorem-cli-users-guide.md`: mark the JSON and exit-code
  section as implemented, add a "Renderer options" section (values, `NO_COLOR`
  and `CLICOLOR_FORCE` precedence, width bounds, locale, quiet and verbose),
  document the `kind`-first dispatch rule and the diagnostic codes, and note
  that `--help --json` is human output.
- Update `docs/developers-guide.md` §3.8: the module map and dependency
  direction; the rule that every byte goes through `emit` and that a new
  handler returns `Result<CommandOutput, ApplicationError>` (`D18`); how to add
  a diagnostic code; the shared transcript helpers and how a new end-to-end
  test (including #258's real-child test) uses them (`D19`); the spawn fence,
  the crate-local `clippy.toml` mirror rule, and why children start only through
  `theoremc_runner::CommandRunner`.
- Update `docs/contents.md` (ADR-0017 and this ExecPlan).
- Roadmap (`docs/roadmap.md`), reconciled with #258's edits to the same
  entries by whichever pull request merges second:
  - Mark task 4.1.4 done for its application-side success criteria (snapshots
    for both modes; the emitter's stream invariants).
  - Under 4.1.4, add an unchecked line: "Pending acceptance evidence: the
    real-child proof that subprocess output cannot leak beside a JSON document,
    `crates/cargo-theorem/tests/subprocess_output_isolation.rs`, owned by task
    4.2.4 (or 4.2.3 if it lands first) and specified by the 4.4.1 ExecPlan
    (`EP-H1`). It counts as 4.1.4 evidence only once it passes." If #258 has
    already added its wording, keep #258's text and add only the pending
    status.
  - Do not tick or change 4.2.4 or 4.4.1.
- Run `make fmt`, `make markdownlint`, `make nixie`, `make spelling`, and the
  three code gates; commit; push; mark the PR ready only on instruction.

## Concrete steps

Run every command from the repository root. Gates run sequentially, each with
output captured:

```bash
branch=$(git branch --show-current)
make check-fmt 2>&1 | tee "/tmp/check-fmt-theoremc-${branch}.out"
make lint 2>&1 | tee "/tmp/lint-theoremc-${branch}.out"
make test 2>&1 | tee "/tmp/test-theoremc-${branch}.out"
```

Focused red/green runs during a milestone:

```bash
cargo nextest run -p cargo-theorem envelope 2>&1 | tee /tmp/m1-theoremc.out
cargo nextest run -p cargo-theorem --test output_contract_bdd 2>&1 \
  | tee /tmp/m4-theoremc.out
```

Snapshot workflow: run the focused test with `INSTA_UPDATE=no` to see the red
failure; rerun with `INSTA_UPDATE=always`, inspect every new `.snap` file in
`git diff`, and commit only reviewed snapshots.

Spawn-fence prototype (`EP-M2`): add a seeded spawn to a production function,
for example:

```rust
let _status = std::process::Command::new("true").status();
```

Then run `make lint` and expect a `clippy::disallowed_methods` error citing the
configured reason; remove the seed and rerun `make lint` to see it pass.

## Validation and acceptance

The work is accepted when all of the following hold on the final commit:

- `make check-fmt`, `make lint`, `make test`, `make markdownlint`,
  `make nixie`, `make spelling`, and `make check-agent-native` pass.
- The end-to-end transcripts cover success and failure in both modes, the human
  configuration failure is covered at the renderer boundary, and all
  behavioural scenarios pass.
- `cargo theorem context --json` output is unchanged on success, apart from
  agent-context changes caused by typed enum values, which must be reviewed and
  recorded.
- `cargo theorem --color sometimes context --json` exits `2` with empty stdout
  and one diagnostic on stderr listing the valid values.
- On Linux, `cargo-theorem theorem context --json > /dev/full` exits `10` with
  one `output.write_failed` diagnostic on stderr.
- A seeded spawn in `cargo-theorem` production code fails `make lint`
  (evidence recorded).
- `REUSE-1` passes, and the shared transcript helpers exist where #258's
  `EP-H1` specification expects to use them.
- Roadmap task 4.1.4 is marked done for the application side, with the
  real-child evidence recorded as pending and owned by 4.2.4 (or 4.2.3).

## Idempotence and recovery

Every step is a source edit followed by gates; rerunning a gate is safe. Each
milestone ends with a commit, so `git revert <sha>` or a reset to the previous
milestone commit restores a coherent state. Snapshot acceptance is repeatable
because snapshots are reviewed in `git diff` before committing. The spawn-fence
seed is never committed.

## Artefacts and notes

Gate logs live under `/tmp` with the names shown in `Concrete steps`. Record
short transcripts of the key acceptance commands here as milestones complete,
including the seeded-spawn lint failure.

## Interfaces and dependencies

Crate-internal surface added to `cargo-theorem` (the JSON documents are the
public contract; the public `diagnostic` module is extended, not replaced):

```rust
pub mod diagnostic {
    // Existing: ExitClass, DiagnosticCode, Diagnostic (ADR-0014).
    // Added: ExitClass::ALL, DiagnosticCode::ALL, and the D14 codes.
}
pub(crate) mod protocol {
    pub(crate) const SCHEMA_VERSION: &str = "1";
    pub(crate) struct Envelope<T> { /* schema_version, kind, command, outcome */ }
    pub(crate) enum Outcome<T> { Result(T), Error(crate::diagnostic::Diagnostic) }
}
pub(crate) mod emit {
    pub(crate) struct OutputStreams<'a> { /* stdout, stderr */ }
    pub(crate) enum CommandOutput { /* OrthoConfig document, envelope, human text */ }
}
// error.rs: ApplicationError::Diagnostic(crate::diagnostic::Diagnostic)
```

Other crate-internal interfaces: `emit::plan_fallback`, `emit::panic_guard`,
`render::RenderPolicy::resolve`, `render::TerminalFacts`, and
`cli::json_intent`.

Shared test support: `crates/cargo-theorem/tests/common/transcript.rs` and
`crates/cargo-theorem/tests/common/isolated_command.rs` (`D19`).

Runner contract relied on, not changed:

```rust
// crates/theoremc-runner (ADR-0014, ADR-0015, ADR-0016)
pub trait CommandRunner {
    fn run(&self, spec: &CommandSpec) -> Result<CommandOutput, CommandError>;
}
// SystemCommandRunner is the one production implementation and spawn site.
```

Dependencies: no new runtime dependencies, dev-dependencies, or features. New
configuration file: `crates/cargo-theorem/clippy.toml`.

## Revision notes

- 2026-11-16: initial draft from Wyvern reconnaissance and external prior art.
- 2026-11-16: applied the community-of-experts design review (verdict: proceed
  with conditions). Removed the process runner and Verus milestones, replacing
  them with a compile-time spawn fence; made the protocol types crate-private
  without production `Deserialize`; relaxed the status/exit coupling to one-way
  rules with an open status vocabulary; added the envelope compatibility policy
  and reserved names; corrected Clap normalization; hardened the panic guard;
  ranked configuration files below `NO_COLOR`; resolved verbosity by
  precedence; derived JSON-intent grammar from Clap; published exit statuses in
  help; rewrote `STREAM-1`, `REND-1`, and `LOC-1` to avoid vacuous oracles;
  added the `/dev/full` test; reduced the plan to five milestones; and
  recalibrated the tolerances.
- 2026-12-01: rebased onto `main` after #257 and reconciled with #258 at the
  user's direction. `D16` now records #258's ownership of bounded capture,
  truncation semantics, the Verus proof, and the application-facing no-leak test
  (`EP-H1`, landing with 4.2.4 or 4.2.3), citing the runner contract and
  ADR-0016; process creation and capture stay in `theoremc-runner`. `D14` and
  `D15` now reuse the merged `diagnostic` module instead of defining new code
  and exit-class types. Added `D18` (one rendering path, including runner
  failures with `stderr_excerpt`) and `D19` (shared transcript assertions), the
  `REUSE-1` obligation, and a section separating what this task verifies from
  what the real-child test verifies. `EP-M5` now marks 4.1.4 done for the
  application side and records the real-child evidence as pending, owned by
  4.2.4. The ADR became ADR-0017 (lowest pull-request number wins). Q2 and Q3
  are resolved; Q1 remains open. Tolerances were recalculated against `06b7648`.
