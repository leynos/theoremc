# 4.4.1 Define a backend provider contract and injected command runner

This ExecPlan (execution plan) is a living document. The sections `Constraints`,
`Tolerances`, `Risks`, `Progress`, `Surprises & discoveries`, `Decision log`,
`Outcomes & retrospective`, `Conformance basis`, and `Verification plan` must
be kept up to date as work proceeds.

Status: DRAFT (reconciled 2026-12-01 against `main` at `5367a19`; five
maintainer questions open; awaiting user approval)

Branch: `4-4-1-backend-provider-contract`

Roadmap item: `4.4.1` in `docs/roadmap.md`.

## Purpose / big picture

Theoremc will eventually install, check, and run proof backends (Kani today,
Verus next) through `cargo theorem backend ...` and `cargo theorem run`. Today
the repository has no code that talks to a proof backend: Kani is installed by
the Python tool `rust-prover-tools`, and the only subprocess code in the
workspace is a test-only deadline helper, `src/arg_lowering_rustc_deadline.rs`.

This task creates the seam every later backend task plugs into. It extends the
`crates/theoremc-runner` crate that roadmap task 4.2.1 introduces (pull request
[#257], which adds `CommandRunner`, `SystemCommandRunner`, `CommandSpec`,
`StreamLimit`, and `CapturedStream` for `cargo metadata`). After this task
lands, that crate also provides:

1. A *backend provider contract*: Rust traits through which a backend
   describes itself, discovers an installation, resolves a release, plans an
   installation and its post-install preparation, checks its health, plans a
   run as an argument vector, parses a run's output into per-target proof
   outcomes, and plans and parses a counterexample replay. A *provider* is the
   backend-specific implementation of those traits (for example, the Kani
   provider that roadmap task 4.4.4 will write).
2. A *command runner port*: one injected `CommandRunner` trait that is the only
   way provider-driven code starts a process. It owns timeouts, cancellation,
   bounded capture of standard output and standard error, and delivery of
   protected (secret) inputs through a channel that is never part of the
   argument vector. A shell command string cannot be expressed in its types.
3. Bounded "bookend" capture in the existing production adapter,
   `SystemCommandRunner`: separate stdout and stderr captures that each keep
   the start and the end of the stream with truncation metadata, through one
   proved capture-accounting kernel. Later milestones extend the same adapter
   with cancellation, a dedicated process group, and non-reaping supervision.
4. Test doubles behind a `test-support` feature: a `ScriptedCommandRunner`
   that records every command and replays scripted outcomes, a `FakeBackend`
   provider that exercises every capability through it, and a reusable fake
   executable whose behaviour is selected by its arguments.

A caller in a later task will write code like this:

```rust,ignore
let probe = ProbeContext::new(&planning, &runner).with_cancellation(&cancel);
let installation = provider.lifecycle().discover(&probe, &discovery_request)?;
let health = provider.lifecycle().check(&probe, &installation)?;
let execution = provider.execution().ok_or(BackendError::unsupported(...))?;
let plan = execution.plan_run(&planning, &installation, &run_request)?;
let output = runner.run(&CommandRequest::new(&plan.command).with_inputs(&channel))?;
let result = execution.parse_run(&run_request, &output)?;
```

Observable success: running
`cargo nextest run -p theoremc-runner --all-features` passes, including the
behavioural scenario "a fake provider exercises every capability without
process-global state", a runner-contract suite that both runners satisfy,
process-adapter tests that stop timed-out or cancelled process trees within a
documented bound, and tests showing that argument vectors arrive byte for byte
and secrets never appear in rendered or serialized output. `make verus`
verifies the two contractual kernels, and a test in the required gate fails if
either production kernel drifts from its verified mirror.

The subprocess-output contract carries one application-facing promise that this
plan owns but cannot exercise itself: roadmap 4.1.4's "subprocess output cannot
leak beside a JSON document". This plan adds no command-line caller of the
runner, so the regression test that proves that promise with a real child lands
in the integration pull request of the first command that runs a child behind
the JSON emitter, roadmap task 4.2.4 (`check`). `EP-H1` specifies that test,
and the roadmap records the handoff.

No user-visible command changes in this task. `cargo theorem` gains no new
subcommand (`backend` commands arrive in 4.4.3), so the users' guides need no
behavioural update; `EP-M6` records this explicitly.

## Reconciliation against the merged 4.2.1 runner

This section is authoritative where earlier sections disagree with it. It was
written on 2026-12-01 against these exact revisions:

- `main` at `5367a198fbb4ee45f9a7326bf71a1ed5c1816114`, the squash merge of
  [#257] (roadmap 4.2.1, final head `a8450eeb9a7e87800912b7a464a82e42e5045736`,
  merged 2026-12-01T14:09:20Z). This plan's branch is rebased onto it.
- [#260] (roadmap 4.1.4, draft) at `dd7a304ddb4436fe88a0799632b6cf0b0e173ff4`.
  Its plan predates the #257 merge (see `EP-H1`).
- `cargo_metadata` 0.23.1 (`Cargo.lock`), whose `Metadata::parse` is
  `serde_json::from_str` with no `deny_unknown_fields`.

### Requirement status on `main`

| Requirement               | Status on `main`          | Evidence                                                                                    | Remaining work                                                                                                                     |
| ------------------------- | ------------------------- | ------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------- |
| `REQ-argv-only`           | Satisfied                 | `CommandSpec` holds `program` and `argv: Vec<OsString>`; `system.rs` spawns without a shell | Providers build UTF-8 arguments (`EP-M3`)                                                                                          |
| `REQ-library-boundary`    | Satisfied                 | Runner depends on `thiserror`, `tracing`, `wait-timeout` only (ADR-0014 "Placement")        | Keep: `EP-M1` dependency fitness test                                                                                              |
| `REQ-native-status`       | Partial                   | `ProcessExit::{Code, Signal}`; `TimedOut` is an error that discards the status              | Timed-out and cancelled runs keep native status (roadmap 4.4.2, supersedes `G6`)                                                   |
| `REQ-bounded`             | Partial                   | `CapturedStream` records the four fields; `Fail` and `Truncate` only; no 16 MiB ceiling     | Bookend policy, ceiling, proved kernel (`EP-M1`)                                                                                   |
| `REQ-one-runner`          | Partial                   | One runner with a deadline and capture; no cancellation; no shared test double              | Cancellation (`EP-M2` types, roadmap 4.4.2 behaviour); shared doubles (`EP-M4`)                                                    |
| `REQ-owned-termination`   | Partial                   | Direct child killed and reaped within deadline + 2.5 s (ADR-0015); no process group         | Own process group, grace, non-reaping waits (roadmap 4.4.2)                                                                        |
| `REQ-protected`           | Missing                   | `CommandSpec` has no protected inputs; stdin is always null                                 | Binding and validation (`EP-M2`); stdin delivery in roadmap 4.4.2, with `SystemCommandRunner` refusing delivery until then (`D31`) |
| `REQ-no-global`           | Partial                   | Spec carries explicit env overrides, but the child inherits the parent environment          | Fake provider (`EP-M4`); environment policy is a maintainer question (Q2)                                                          |
| `REQ-capabilities`        | Missing                   | No provider traits                                                                          | `EP-M3`                                                                                                                            |
| `REQ-separation`          | Missing                   | No provider traits                                                                          | `EP-M3`                                                                                                                            |
| `REQ-capability-declared` | Missing                   | No descriptors                                                                              | `EP-M3`                                                                                                                            |
| `REQ-evidence-status`     | Missing                   | No outcome types                                                                            | `EP-M3`                                                                                                                            |
| `REQ-supply-chain`        | Missing                   | No install plans                                                                            | `EP-M3`                                                                                                                            |
| `REQ-json-isolation`      | Missing (structural only) | No command runs a child; #260's D5 plans a structural fence                                 | `EP-H1`, landing with 4.2.4; maintainer question Q1                                                                                |

*Table: Requirement status against `main` at `5367a19`.*

### Guarantees inherited from 4.2.1

Every intermediate milestone preserves these, unless an ADR-0016 amendment that
the maintainer has approved supersedes one explicitly. The plan proposes
supersessions only in roadmap 4.4.2, and each is listed there.

- `G1`: argument vector only; no shell (ADR-0014 technical requirements).
- `G2`: the child's stdin is null.
- `G3`: `CommandSpec::env` overrides are added to the inherited parent
  environment; nothing is cleared.
- `G4`: `Fail` retains the prefix and the run fails with
  `StdoutLimitExceeded` or `StderrLimitExceeded`, returning no output.
- `G5`: `Truncate` retains the most recent bytes and never fails.
- `G6`: a deadline expiry returns `CommandError::TimedOut` with no output.
- `G7`: the direct child is killed and reaped. A refused signal or failed
  reap is `CommandError::Cleanup`. `run` returns within the deadline plus the 2
  s pipe grace plus 1 s (ADR-0015).
- `G8`: pipes still held open 2 s after the child exits give
  `CommandError::StreamsHeldOpen`, and the reader threads are detached.
- `G9`: native exits are `ProcessExit::Code` or `ProcessExit::Signal`.
- `G10`: the `process.run` span records only bounded fields (program file
  name, exit code, elapsed time, stdout byte count, stderr truncation,
  outcome), never paths or command text.
- `G11`: `CommandSpec::new` defaults (16 MiB `Fail` stdout, 64 KiB `Truncate`
  stderr, 30 s deadline) and the `with_*` builder.
- `G12`: a bare program name, such as the adapter's `cargo` fallback, is
  resolved through the inherited `PATH`.
- `G13`: the trait is `CommandRunner::run(&CommandSpec)`. ADR-0014's
  Consequences already anticipate 4.4.1 changing this signature and updating
  every caller in the same change, so `EP-M2` does that without a supersession.

`EP-M1` is additive and preserves `G1` to `G13`. Under `Fail`, the kernel
retains up to the limit in the chunk that crosses it, where #257 dropped that
chunk. The difference is unobservable, because `G4` returns no output on
overflow.

### Callers that later milestones must migrate

These are all on `main`:

- `crates/cargo-theorem/src/workspace/cargo_adapter.rs`, through
  `CargoMetadataSource::load` (`runner.run(&spec)`), `map_command_error` (it
  matches every `CommandError` variant and has a `_` arm), `check_exit`, and
  `metadata_command`.
- `crates/cargo-theorem/src/workspace/mod.rs`, through `resolve_selection`
  and its doc example.
- The test doubles that implement `CommandRunner`:
  - `RecordingRunner` in
    `crates/cargo-theorem/src/workspace/cargo_adapter_tests.rs`;
  - `FixtureRunner` in `crates/cargo-theorem/src/workspace/span_tests.rs`;
  - `PinnedToolchainRunner` in
    `crates/cargo-theorem/tests/workspace_resolution/rustup.rs`;
  - `Never` in the doc example in `crates/theoremc-runner/src/lib.rs`;
  - the doc examples in `cargo_adapter.rs`.
- `crates/cargo-theorem/tests/common/workspace_fixture.rs`, which constructs
  `SystemCommandRunner`.
- Every construction goes through `CommandSpec::new`, `CommandOutput::new`, or
  `CapturedStream::new`, because the types are `#[non_exhaustive]`. Additive
  fields therefore migrate nobody; signature changes migrate all of the above.

### Interfaces and module layout, reconciled

- Keep #257's flat modules (`spec.rs`, `output.rs`, `error.rs`, `stream.rs`,
  `system.rs`) and add files beside them: `capture.rs` (`EP-M1`); `request.rs`,
  `protected.rs`, `binding_kernel.rs`, `cancel.rs` (`EP-M2`); `backend/`
  (`EP-M3`); `test_support/` and the fake-tool shim (`EP-M4`). roadmap 4.4.2
  restructures `system.rs` and `stream.rs` only when its changes would push a
  file past 400 lines, and keeps the `SystemCommandRunner` name.
- Keep `CommandSpec`'s field types (`PathBuf`, `OsString`) and builder.
  UTF-8 and absolute-path rules apply where providers construct specs
  (`EP-M3`), not to every runner caller.
- Keep `CommandError`'s variants. `EP-M2` adds `ProtectedInput`,
  `UnsupportedDelivery`, and `CancelledBeforeStart`. roadmap 4.4.2 replaces
  `TimedOut` only through the approved `G6` supersession.
- `CapturedStream` keeps its public fields. `EP-M1` adds `head_bytes`,
  `from_bookends`, `head()`, and `tail()`.
- The `process.run` span (`G10`) already exists. `D10` is reconciled below:
  new fields are added to that span only, and no metrics.

### Verification obligations, reconciled

- #257 has a `Truncate` property test and no `Fail` property test. `EP-M1`'s
  kernel proof and oracle tests now cover all three policies, and the existing
  `truncation_keeps_the_final_bytes` property stays as a regression check.
- ADR-0014 states "No Verus proof and no Kani harness is added". ADR-0016
  records that 4.4.1 introduces the first Verus proof, for the capture kernel.
- #257's fifteen `system_tests.rs` cases and three `span_tests.rs` cases are
  regression evidence for `G1` to `G10`. They stay green, unchanged, through
  `EP-M4`. roadmap 4.4.2 updates only the cases whose guarantee an approved
  supersession changes (for example, `a_deadline_kills_and_reaps_the_child`
  under `G6`).
- `rstest` is a dev-dependency of the runner, but #257 does not use it.
  Earlier sections' `rstest` tables remain the plan.

### JSON stream-isolation handoff, reconciled with #260 and the parser

- The program seam is the injected `CARGO` variable
  (`CargoProgram::from_env`). There is no stub `cargo` on `PATH`. The
  end-to-end test sets `CARGO` on the child `cargo-theorem` process's
  environment, which falls under the AGENTS.md subprocess exemption.
- The stub's stdout is valid metadata input: the `virtual_workspace.json`
  fixture, rewritten to a temporary workspace with real member manifests, and
  with the stdout marker placed inside its top-level `metadata` object (which
  `cargo_metadata` keeps as `workspace_metadata`, and which the snapshot
  translation drops). A bare marker outside the document would make
  `serde_json::from_str` reject the trailing bytes, so it is not used.
- On success the adapter discards stderr, apart from `stderr_bytes_seen` and
  `stderr_truncated`. The capture-side assertion is therefore made by the
  in-process companion test, and by the end-to-end test only as "absent from
  the transcript".
- On failure, the merged adapter copies the last 4 KiB of the child's stderr
  into the diagnostic's `arguments.stderr_excerpt` (`WorkspaceMetadataFailed`).
  A stderr marker therefore reaches the CLI's stderr inside the single JSON
  diagnostic. This conflicts with "markers stay out of the CLI transcript" and
  is maintainer question Q1.
- [#260]'s plan was written before #257 merged. It claims ADR-0014 (now
  ADR-0017, per `D24`), and it proposes `ExitClass`, `DiagnosticCode`, and
  `Diagnostic` types that `crates/cargo-theorem/src/diagnostic.rs` already
  provides on `main`. `EP-H1` therefore names envelope behaviour (fields,
  streams, exit classes), not #260's planned type names, and is re-checked when
  #260 rebases.

## Constraints

- Implementation begins only after the user explicitly approves this plan.
- Preserve the runner contract that 4.2.1 delivers (the runner sections of
  its ADR-0014 and its ADR-0015 cleanup guarantee): `Fail` keeps the prefix and
  fails the run on overflow, `Truncate` keeps the most recent bytes, and
  existing callers in `crates/cargo-theorem/src/workspace/` keep compiling.
  [#257] merged as `5367a19`; implementation branches start from `main`.
- The `crates/theoremc-runner` crate must not depend on `cargo-theorem`,
  Clap, `ortho_config`, `cargo-orthohelp`, terminal rendering, or any
  process-global configuration (cargo-theorem-cli-design.md §5; the
  `cargo theorem` application-boundary section, §3.8, of
  `docs/developers-guide.md`).
- No production code in `theoremc-runner` may read the process environment
  (already denied by `clippy.toml`), change or read the current directory, rely
  on `PATH` lookup by the operating system, or use `static` mutable state,
  `thread_local!`, global registries, or process-wide signal handlers.
  Environment values reach providers only as an injected `EnvironmentSnapshot`
  value.
- `std::process` may appear only in `crates/theoremc-runner/src/process/` and
  in the fake-tool sources; providers never start processes themselves.
- Providers construct UTF-8 argument vectors only. No API may accept a whole
  command line as one string, and production code never invokes `sh -c` or
  another shell. Tests may launch `/bin/sh` as an ordinary argv program only to
  set a signal disposition the fake tool cannot set without `unsafe` (see
  `D18`).
- Protected inputs never enter argv, the child environment, `Debug` output,
  `Display` output, serde serialization, error messages, or test snapshots
  (cargo-theorem-cli-design.md §§11.3, 16).
- Captured stdout and stderr are each bounded by at most 16 MiB retained bytes,
  configurable only downwards (cargo-theorem-cli-design.md §8.6).
- `unsafe_code` is forbidden workspace-wide, including in binary targets.
  Process-group signalling, non-reaping waits, polling, and non-blocking pipes
  use safe `rustix` APIs.
- The process adapter is Unix-only (`#[cfg(unix)]`), matching the Linux-only
  CI. If Windows support becomes a requirement, stop and escalate.
- Every file stays below 400 lines (AGENTS.md); Clippy thresholds from
  `clippy.toml` apply (`too-many-arguments-threshold = 4`,
  `too-many-lines-threshold = 70`, `cognitive-complexity-threshold = 9`).
- Every module starts with `//!`; every public item has `///` docs with an
  example where meaningful; lints are silenced only with item-scoped
  `#[expect(..., reason = ...)]`.
- Out of scope: `theoremc.toml` backend intent, `theoremc.lock`, the backend
  cache and its locks, `BackendRegistry` and `backend list`/`get` (all 4.4.3),
  executing install plans (4.4.3), Kani and Verus providers (4.4.4, 4.4.5), run
  records and the ledger (6.x), file-backed output sinks (6.x), tracing spans
  and metrics (4.5.4).
- Do not modify completed ExecPlans under `docs/execplans/`.
- Marking the 4.4.1 checkbox is a non-structural roadmap edit; structural
  roadmap edits would need `mapsplice` (`docs/developers-guide.md` §3.9).
- Verus files contain no `assume`, `admit`, `#[verifier::external_body]`, or
  other trusted bodies on proved items.

## Tolerances (exception triggers)

Comparison base: `origin/main` at `5367a198fbb4ee45f9a7326bf71a1ed5c1816114`
(the [#257] merge). Count from the repository root with:

```bash
git diff --numstat 5367a198fbb4ee45f9a7326bf71a1ed5c1816114 -- . \
  ':(exclude)docs/execplans/4-4-1-backend-provider-contract.md'
```

Whole-file classification; each file counts in exactly one category:

- Code: `*.rs` files (production, tests, fake tool, and Verus proofs), the
  `Makefile`, and test data under `crates/*/tests/`.
- Configuration: `Cargo.toml` files, `Cargo.lock`,
  `.github/workflows/*.yml`, `.config/nextest.toml`, `.gitignore`, and
  `tools/verus/VERSION` and `tools/verus/SHA256SUMS`.
- Documentation: `*.md` and `*.feature` files other than this ExecPlan.

Budgets are net lines (additions minus deletions). Each category is enforced
independently, and spare capacity in one never offsets another. The limits
apply per pull request and cumulatively.

| Scope                     | Files | Code  | Configuration | Documentation |
| ------------------------- | ----- | ----- | ------------- | ------------- |
| PR A (`EP-M0`, `EP-M1`)   | 22    | 1,800 | 120           | 180           |
| PR B (`EP-M2` to `EP-M4`) | 60    | 6,000 | 60            | 160           |
| PR C (`EP-M6`)            | 12    | 150   | 10            | 650           |
| Total                     | 90    | 7,950 | 190           | 950           |

*Table: Per-pull-request and cumulative tolerances, net lines against
`5367a19`.*

- Interface: the only public API changes are the `theoremc-runner` additions
  and migrations in `Reconciliation against the merged 4.2.1 runner` and
  `Interfaces and dependencies`, plus the `install-verus` and `verus` Make
  targets. Any other crate's public API change stops work, except the caller
  migrations listed in the reconciliation.
- Guarantees: changing any of `G1` to `G13` without an approved ADR-0016
  supersession stops work.
- Dependencies: only those in `Interfaces and dependencies`.
  - `tracing`, `tracing-subscriber` (dev), and `wait-timeout` are existing
    runner dependencies. roadmap 4.4.2 may remove `wait-timeout`.
  - Anything new beyond the listed additions stops work (for example
    `process-wrap`, `tokio`, `mockall`, `mockable`, `nix`, `signal-hook`).
- Verus: if a kernel proof still fails after five focused proof attempts, or
  appears to need an `assume`, stop and record the open verification condition.
  Apply the `D17` shape gate before counting.
- Iterations: if a focused test still fails after five fix attempts, stop.
- Time: if a milestone exceeds one working day of elapsed effort, stop.
- Ambiguity: if the delivered surface must diverge from this plan in a way
  that changes a method's inputs or outputs, stop and present options.

Budget survey and re-estimate. The work is incremental on [#257]'s crate:
spawning, reaping, deadlines, pipe draining, `Fail`/`Truncate` retention,
`ProcessExit`, and the span already exist (1,708 lines for the whole crate,
including tests).

The estimate is calibrated on the most comparable plan,
`docs/execplans/4-2-1-workspace-and-package-resolution.md`. It budgeted 3,400
net code lines (1,350 production, 1,650 tests) and delivered 9,663 against 65
files (limit 55); its `D20` records the breach. The causes were rustdoc
examples on every public item (about 1,000 lines), exhaustive oracles, property
and BDD tests (about 4,500 lines), fixtures and snapshots (about 1,800 lines),
and 400-line file splits. That gives a measured ratio of about 2.5 test lines
per production line, plus roughly 25 lines of rustdoc example per public item.
Applying both:

- `EP-M1`: about 300 production lines (`capture.rs`, the `spec.rs` and
  `output.rs` additions with doctests, a net-negative `stream.rs`), about 750
  test lines, about 350 Verus lines, and 30 Makefile lines; about 1,450 in
  total.
- `EP-M2`: about 650 production lines, about 900 test lines, about 300 Verus
  lines, and about 150 lines of caller migration; about 2,000 in total.
- `EP-M3`: about 1,400 production lines (many small public types with
  examples) and about 700 test lines; about 2,100 in total.
- `EP-M4`: about 700 lines of test support and about 900 test lines; about
  1,600 in total.
- `EP-M6`: documentation only, plus about 100 lines of code for doc-example
  updates.

That is about 7,250 code lines for 4.4.1. The limits carry about 10 %
contingency in total, and more for PR A, where proof plumbing is least
predictable. The supervision work (about 2,400 lines) moved to roadmap 4.4.2
(`D29`) and is budgeted by that task's plan.

The earlier figures in this plan (4,600, then 5,600) estimated a greenfield
crate without rustdoc-example or test-ratio calibration. Both underestimated,
and they are superseded. The maintainer answered the scale question by
splitting the work (`D29`).

## Risks

- Risk: the pinned `rust-prover-tools` commit (`tools/rust-prover-tools/REF`,
  `592558f7…`) or the shared `install-prover-tools` action may not support
  Verus installation from `tools/verus/SHA256SUMS`. Severity: medium.
  Likelihood: medium. Mitigation: `EP-M0` probes both; fallback is bumping the
  REF in a separate commit (authorized), otherwise `make install-verus` in CI;
  if neither works, stop.
- Risk: a backend leaves a descendant holding stdout or stderr open, or a
  descendant escapes the group with `setsid()`. Severity: high. Likelihood:
  medium (sccache and job-server children are common under Cargo). Mitigation:
  the supervision loop never blocks on a pipe; after the run bound it closes
  its pipe ends and returns what it captured (`D13`).
- Risk: process-group identifier reuse makes a late group signal hit an
  unrelated process group. Severity: high. Likelihood: low but catastrophic on
  a shared host. Mitigation: the leader is observed with a non-reaping `waitid`
  and reaped only after the last group signal (`D14`).
- Risk: the Verus mirror drifts from production. Severity: high. Likelihood:
  medium. Mitigation: production and mirror use the same data representation
  and textually identical marked bodies, checked by a test in `make test`
  (`D16`); the property and enumeration tests tie production to oracles
  transcribed from the Verus specifications.
- Risk: timing-based process tests flake on a loaded shared host, or leak
  fake-tool processes when a test times out. Severity: medium. Likelihood:
  medium. Mitigation: readiness files instead of sleeps, generous upper bounds
  only, start-time-aware liveness checks, a dedicated nextest group, and a hard
  lifetime plus parent-death check in every fake-tool sleeping mode.
- Risk: the trait surface guessed now does not fit Kani or Verus (ADR-0006
  §10 warns against freezing guessed traits). Severity: medium. Likelihood:
  medium. Mitigation: the fake provider models the documented Kani and Verus
  behaviours from `rust-prover-tools`, including Verus's probe-dependent
  toolchain preparation; the crate is pre-1.0 with no external consumers, so
  4.4.4 and 4.4.5 may change the traits together with every caller.
- Risk: the cargo-theorem process loses `SIGINT` delivery to the backend,
  because the child leads its own process group, and a crashed parent leaves
  the backend running. Severity: medium. Likelihood: medium. Mitigation: the
  contract states that the composition root (4.4.3) maps `SIGINT` and `SIGTERM`
  to `CancellationSignal`; parent-death signalling needs `unsafe` `pre_exec`
  and is a recorded residual risk for 6.x reconciliation.

## Progress

- [x] (2026-11-16) Branch renamed, Lody session titled, reconnaissance by four
  Wyvern scouts and one prior-art researcher completed.
- [x] (2026-11-16) Initial draft written and committed.
- [x] (2026-11-16) Expert panel review (three reviewers, six lenses) applied;
  verdict "proceed with conditions"; both blocking conditions resolved in this
  revision (`D16`, `D17`).
- [x] (2026-12-01) Found that
      [#257] (4.2.1) already
      introduces
  `theoremc-runner`; plan amended to extend it (`D21` to `D25`), ADR numbers
  coordinated (`D24`), and the 4.1.4 regression test handed off to 4.2.4 (`D23`,
  `EP-H1`).
- [x] (2026-12-01) `EP-M0` Verus probe: release `0.2026.11.29.f823b28`
  installed through the pinned `rust-prover-tools` with `make install-verus`; a
  probe proof using `Vec::get`, `Vec::get_mut`, and index assignment verified
  ("4 verified, 0 errors"). The `rustix` and action probes remain.
- [x] (2026-12-01) Rebased onto `main` at `5367a19` after [#257] merged
  (replay verified with `git range-diff`: three commits, identical patches).
  Reconciled requirements, guarantees `G1` to `G13`, caller migrations,
  interfaces, verification, budgets, and the `EP-H1` fixture. Q1 to Q5 are open.
- [x] (2026-12-01) Maintainer answers recorded (`D26` to `D30`). Roadmap 4.4.2
  was inserted for the supervision work and later 4.4 tasks renumbered. The
  plan's task references were shifted to match, except in historical revision
  notes.
- [ ] Plan approved by the user.
- [ ] `EP-M0` feasibility probes.
- [ ] `EP-M1` subprocess-output contract: bookend capture, its proof, and the
  real-child test (end of PR A).
- [ ] `EP-M2` protected inputs and request validation.
- [ ] `EP-H1` JSON stream-isolation regression test, committed with 4.2.4.
- [ ] `EP-M3` provider traits, contexts, and provider validation.
- [ ] `EP-M4` scripted runner, fake provider, runner-contract suite, and the
  success scenario (end of PR B; roadmap criterion met).
- [ ] `EP-M5` moved to roadmap 4.4.2 (`D29`).
- [ ] `EP-M6` documentation, ADR, and roadmap closure (end of PR C).

## Surprises & discoveries

- Observation: `AGENTS.md` mandates `mockable::Env`, but no workspace crate
  depends on `mockable`; the CLI uses `ortho_config`'s `EnvSource` and
  `MapEnv`, which `AGENTS.md` also accepts. Evidence: `Cargo.lock`;
  `crates/cargo-theorem/src/cli.rs` `ConfigurationSources`. Impact: the runner
  takes an immutable `EnvironmentSnapshot` value (`D4`).
- Observation: `rust-prover-tools` has no Kani concrete-playback code. Impact:
  replay planning and parsing are shaped from theoremc-design.md §8.5 and
  cargo-theorem-cli-design.md §11.4.
- Observation: two references named in the task brief do not exist under
  those paths: `docs/rstest-bdd-users-guide.md` (absent; rstest-bdd guidance
  lives in `docs/developers-guide.md` test conventions and the crate's own
  documentation) and `docs/ortho-config-users-guide.md` (the guide is
  `docs/ortho-config/users-guide.md`). `docs/developers-guide.md` also cites
  `rstest-bdd` v0.5.0 while the workspace pins 0.6.0. Impact: corrected
  references here; the version is fixed in `EP-M6`.
- Observation (2026-12-01): pull request
  [#257] (roadmap 4.2.1, open, ready for review) already adds
  `crates/theoremc-runner` with `CommandRunner`, `SystemCommandRunner` (reader
  threads, `wait-timeout`, one deadline, a pipe grace, and kill-and-reap
  cleanup), `CommandSpec` (`OsString` argv, `PathBuf` program and directory,
  environment overrides), `StreamLimit { bytes, policy: Fail | Truncate }`, and
  `CapturedStream` with `bytes_seen`, `bytes_retained`, `limit_bytes`, and
  `truncated`. It records the runner in its ADR-0014 and the cleanup guarantee
  in ADR-0015. Evidence:
  `git diff --stat origin/main...origin/4-2-1-workspace-and-package-resolution`.
  Impact: `D1` is superseded by `D21`; this plan extends that crate.
- Observation (2026-12-01): ADR-0014 is claimed by five open branches
  ([#257] workspace selection, [#260] JSON contracts, [#280], [#281], [#285]),
  and [#257] also claims ADR-0015. Impact: `D24`.
- Observation (design review): the fake tool cannot ignore `SIGTERM`, because
  setting a signal disposition needs `unsafe` or a forbidden dependency. Impact:
  `D18`.
- Observation (design review): `wait-timeout` 0.2.1, present only
  transitively through `rusty-fork`, reaps the child and installs a process-wide
  `SIGCHLD` handler through a `static mut`. Impact: rejected in `D13`.

## Decision log

- D1. Decision: create a new workspace crate `crates/theoremc-runner` rather
  than a module in `cargo-theorem` or `theoremc-core`. Rationale:
  cargo-theorem-cli-design.md §5 assigns "backend provider interface, command
  execution abstraction" to `theoremc-runner` and forbids the CLI being the
  only home of reusable execution logic; `theoremc-core` is consumed by the
  proc-macro and must stay free of process code. Rejected: a module in
  `cargo-theorem`, which would force extraction when `run` (6.2) needs the same
  types. The crate is published with its siblings (because `cargo-theorem` will
  depend on it) but documented as an unstable pre-1.0 API in ADR-0016.
  Date/Author: 2026-11-16, planning agent.
- D2. Decision: deliver the production `SystemCommandRunner` in this task, as
  the third of three stacked pull requests: PR A (`EP-M0` to `EP-M2`: crate,
  value types, kernels, Verus), PR B (`EP-M3`, `EP-M4`: traits, doubles,
  success scenario), PR C (roadmap 4.4.2, `EP-M6`: adapter, documentation,
  roadmap). Rationale: the roadmap says the injected runner owns timeouts,
  cancellation, and stream capture; proving those only against a fake would
  encode guesses that 4.4.4 and 4.4.5 then inherit. A single pull request of
  about 6,000 lines is too large to review, so the stack keeps each review
  focused. The roadmap checkbox is ticked only in PR C. Rejected: deferring the
  adapter to 4.4.4, which would mix provider porting with process-supervision
  debugging. Date/Author: 2026-11-16, planning agent; revised after design
  review. Amended 2026-12-01 (`D21`, `D22`): PR A is `EP-M0` and `EP-M1` (the
  capture slice), from `main` now that [#257] has merged; PR B is `EP-M2` to
  `EP-M4`; PR C is `EP-M6`. (`D29` moved the supervision work to roadmap 4.4.2,
  which opens its own pull request.)
- D3. Decision: two contexts. `PlanningContext` is pure data (environment
  snapshot, host target, workspace root, release-source policy) passed to every
  planning method. `ProbeContext` adds the injected runner, a cancellation
  signal, and small probe limits, and is passed only to `discover` and `check`.
  Planning and parsing methods are pure functions of their inputs. Rationale:
  under `D4` every command needs explicit environment, working directory, and
  absolute tools, so planners need data the first draft did not give them.
  Keeping the runner only in `ProbeContext` keeps everything but probing
  deterministic, while following §12.1's `discover(context)` shape. Rejected:
  fully sans-I/O providers returning probe steps to an orchestrator
  (`plan_probe() -> ProbeStep::{Run(CommandSpec), Done(T)}` plus
  `interpret(output)`), which would make every method pure and remove the
  scripted runner from the success test, at the cost of a step protocol that
  diverges from §12.1 and about 150 more lines; ADR-0016 records it as the
  strongest alternative and the migration path if probing grows. Date/Author:
  2026-11-16, planning agent; revised after design review.
- D4. Decision: inject the environment as an immutable `EnvironmentSnapshot`
  value and make every child environment explicit: the runner clears the
  inherited environment and applies exactly `CommandSpec::environment`.
  Programs and working directories are absolute UTF-8 paths. Tool lookup is a
  pure helper, `EnvironmentSnapshot::program_candidates(name)`, which yields
  absolute candidates from the snapshot's `PATH`; discovery probes candidates
  in order and treats spawn `NotFound` as "try the next". Discovered tool paths
  are stored in `Installation`, which planners then use. Rationale: the
  strongest reading of "without process-global state": neither providers nor
  children observe ambient environment, current directory, or operating-system
  `PATH` lookup. `rust-prover-tools` already curates Kani's child environment,
  so providers need this control. Rejected: Cuprum-style overlay environments,
  which make child behaviour depend on the caller's shell. Date/Author:
  2026-11-16, planning agent; revised after design review. Reconciled
  2026-12-01: supersedes `G3` and `G12`; it applies only from roadmap 4.4.2,
  and only if maintainer question Q2 approves it through ADR-0016. Until then,
  providers pass overrides through `CommandSpec::with_env` over the inherited
  environment.
- D5. Decision: any process that was started and observed returns
  `Ok(CommandOutput)`, whatever its exit; `CommandError` is reserved for
  failures that prevent a faithful observation (invalid request, binding
  rejection, cancellation before start, spawn failure, or a failure to signal
  or reap). Pipe errors after spawn are recorded on the affected
  `CapturedStream` instead. Rationale: Verus `--version` exits non-zero as
  useful data, and a timed-out proof must still yield partial output for
  `parse_run`. Native exit codes stay in data, never in the application's exit
  taxonomy (§8.4). Date/Author: 2026-11-16, planning agent. Reconciled
  2026-12-01: supersedes `G6`; it applies only from roadmap 4.4.2, and only if
  maintainer question Q3 approves it.
- D6. Decision: bookend capture with lazily grown buffers. Each stream retains
  the first `head_bytes` and last `tail_bytes` it produced, with
  `head_bytes + tail_bytes <= 16 MiB` (run default 4 MiB head and 12 MiB tail;
  probe default 64 KiB total), and records `bytes_seen`, `bytes_retained`,
  `limit_bytes`, and `truncated`. Capture stays in memory in this task; a
  file-backed sink seam is a 6.x addition to `CommandRequest`. Rationale: Kani
  prints its verdict last and compile errors first. §8.6's "bounded sinks
  stream … to files" applies when run directories exist (6.x); ADR-0016 records
  the reconciliation. Worst case is 32 MiB per running job. Date/Author:
  2026-11-16, planning agent; revised after design review.
- D7. Decision: protected inputs support one delivery mode, standard input,
  with at most one stdin-delivered input per command; any other mode is
  rejected as unsupported before process creation. Commands without a protected
  input get `Stdio::null()` as standard input. The channel is a map, so
  duplicate references are rejected when the channel is built. Rationale: §11.3
  allows "a stdin-like channel"; neither Kani nor Verus needs a secret today; a
  null stdin enforces §8.1 non-interactive operation and prevents a
  background-group child stopping on terminal input. Date/Author: 2026-11-16,
  planning agent; revised after design review.
- D8. Decision: Verus for the protected-input binding kernel and the bookend
  capture-accounting kernel only; exhaustive enumeration, property tests,
  parameterized tests, and process-level integration tests elsewhere. See
  `Formal verification decision`. Date/Author: 2026-11-16, planning agent.
- D9. Decision: handwritten test doubles exported behind `test-support`
  rather than `mockall` mocks; both runners call the same
  `CommandRequest::validate`, and one runner-contract suite runs against both.
  Rationale: 4.4.3 to 4.5.2 reuse these doubles from other crates; they must
  script failures and record calls; shared validation stops the fake from
  accepting requests the real runner rejects. Date/Author: 2026-11-16, planning
  agent; revised after design review.
- D10. Decision: no tracing spans or metrics in this task.
  Rationale: the metric registry and its tests are roadmap 4.5.4, and no
  application subscriber exists yet; unverified telemetry would violate
  AGENTS.md. The supervision loop is the single place to add the child-process
  span later. Date/Author: 2026-11-16, planning agent. Reconciled 2026-12-01:
  [#257] already emits the `process.run` span (`G10`). This plan adds fields to
  that span only where they are bounded and tested by the existing
  `span_tests.rs`, and still adds no metrics before 4.5.4.
- D11. Decision: ADR-0006 §10 does not block these traits.
  Rationale: §10 concerns harness renderers; the provider lifecycle traits are
  prescribed by the accepted design §12.1, and two real backends plus the fake
  demonstrate shared lifecycle behaviour. ADR-0016 records the distinction.
  Date/Author: 2026-11-16, planning agent.
- D12. Decision: capabilities are fine-grained and partly derived. A
  descriptor declares `Install`, `Preparation`, `SuiteExecution`, and
  `ProofFileExecution`; `Replay` is derived from `replay().is_some()`.
  `validate_provider` rejects a provider that declares a run target without
  `execution()`, provides `execution()` without a run target, or provides
  `replay()` without `SuiteExecution`. `descriptor()` lives on
  `BackendProvider`. `BackendRegistry` moves to 4.4.3, where `list` and `get`
  need it. Rationale: §12.1 distinguishes suite execution from raw proof-file
  execution, and §12.6 keeps a Verus provider that can only run proof files out
  of `run --backend auto`; deriving what can be derived removes a class of
  dishonest descriptors. Date/Author: 2026-11-16, planning agent (design
  review).
- D13. Decision: the process adapter supervises on the calling thread with one
  loop: pipes set non-blocking, `rustix::event::poll` with a timeout equal to
  the nearest deadline or a 25 ms cancellation tick, non-blocking reads and the
  protected stdin write inside the loop, and a non-reaping exit check each
  wake. When the run bound expires it closes its pipe ends and returns.
  Rationale: blocking reader or writer threads cannot be interrupted, so a
  descendant holding a pipe open would hang `run` or leak threads, buffers, and
  descriptors. Rejected: reader threads plus a 10 ms `try_wait` poll (the first
  draft); `wait-timeout` (reaps, global `SIGCHLD` handler); Linux `pidfd` (not
  portable to macOS and cannot signal a group in `rustix` 1.1.5, kept as a
  possible later refinement). Date/Author: 2026-11-16, planning agent (design
  review). Reconciled 2026-12-01: this replaces [#257]'s reader threads and
  `wait-timeout` loop in roadmap 4.4.2, under the `G7` and `G8` restatement
  listed there.
- D14. Decision: observe the leader's exit with
  `rustix::process::waitid(WaitId::Pid, EXITED | NOHANG | NOWAIT)`, send every
  group signal while the leader is still an unreaped zombie, reap with
  `Child::wait` last, treat `ESRCH` from a group signal as "already gone", and
  wrap the child in a guard that kills the group and reaps on every early
  return or unwind. Rationale: a reaped leader frees its process and group
  identifiers for reuse, so a later group signal could hit an unrelated process
  group. The adapter requires that nothing else in the process reaps children
  (no `waitpid(-1)` and no ignored `SIGCHLD`); this is `AXIOM-sole-reaper`.
  Date/Author: 2026-11-16, planning agent (design review).
- D15. Decision: `Termination` records how the run ended and the native status
  separately: a `StopCause` (`Completed`, `TimedOut`, `Cancelled`), the native
  `NativeStatus` (`Exited { code }` or `Signalled { signal }`), and an
  `Escalation` (`None`, `Graceful`, `Forced`). The cause is `Completed` exactly
  when the leader's exit was observed before the runner sent any signal;
  otherwise it is the deadline or cancellation that triggered the first signal.
  After `SIGTERM` the runner sends `SIGCONT` to the group so stopped members
  cannot consume the grace period. When the leader exits normally, the runner
  waits up to `drain` for both pipes to close; only if they stay open does it
  terminate the remaining group (`DrainOutcome`). Rationale: preserves native
  status (`INV-native-status`), removes the ambiguity of the first draft's
  `forced` flags, and does not kill daemons after a successful run unless they
  keep the pipes open. Date/Author: 2026-11-16, planning agent (design review).
- D16. Decision: proof-to-production bridge by textual mirror. Each production
  kernel body sits between `// MIRROR-BEGIN <name>` and `// MIRROR-END <name>`
  markers, and the Verus `exec fn` body sits between the same markers. A test
  in the required gate (`crates/theoremc-runner/tests/verus_mirror.rs`) asserts
  the two bodies are equal after normalizing whitespace and comments and
  dropping lines tagged `// ghost` (loop invariants, `proof` blocks, `assert`,
  `decreases`). Oracles in the property and enumeration tests are direct
  transcriptions of the Verus `spec fn`s. Rationale: a name-only check would
  let a kernel change ship while the path-filtered Verus job re-verifies a
  stale mirror. The three links are: mirror against specification (Verus),
  production against specification (oracle tests), and mirror equal to
  production (tripwire). Date/Author: 2026-11-16, planning agent (design review
  condition 1).
- D17. Decision: production kernels use exactly the representations the
  mirror verifies: `Vec<u8>` for the head, and a `Vec<u8>` ring buffer with
  explicit `start` and `len` for the tail; no `VecDeque`. Shape gate: if a
  proof would need a refinement lemma over a different production shape, change
  the production shape instead of adding a bridge. Rationale: removes the
  refinement gap between a `Seq`-level proof and a differently shaped runtime
  structure. Date/Author: 2026-11-16, planning agent (design review condition
  2).
- D18. Decision: the forced-kill path is tested through cancellation of a
  fake tool launched as
  `/bin/sh -c 'trap "" TERM; exec "$0" "$@"' <tool> <mode>`. POSIX keeps an
  ignored signal ignored across `execve`. This is the only shell use, and only
  in tests. Rationale: the fake tool cannot ignore `SIGTERM` without `unsafe`
  or a forbidden dependency. Date/Author: 2026-11-16, planning agent (design
  review).
- D19. Decision: the fake tool's logic lives in
  `theoremc_runner::test_support::fake_tool::run(args) -> ExitCode`; the crate's
  `[[bin]]` target is a three-line shim, and later crates that need a fake
  executable add their own shim. Rationale: `CARGO_BIN_EXE_*` is available only
  within one package, and 4.4.4 and 4.4.5 need fake executables in their own
  tests. Date/Author: 2026-11-16, planning agent (design review).
- D20. Decision: the Verus on-ramp follows the estate standard: pins and a
  README under `tools/verus/`, Make targets delegating through
  `$(PROVER_TOOLS)`, a separate `.github/workflows/verus.yml` (not
  `proofs.yml`, which also triggers Kani on any `crates/**` change), contract
  tests for pins and recipes, and `make verus` kept out of `make all`,
  `make test`, and `make lint`. `PROVER_TOOLS` changes from `?=` to an
  `override` locked to the pinned source, with a command-line-only contract seam
  (`PROVER_TOOLS_CONTRACT_TEST=1 PROVER_TOOLS=<fake>`), because it now drives
  two prover targets. Rationale: the Verus skill's project on-ramp and its
  catalogue of review failures (environment-overridable runner, unpinned
  source, shell wrappers). Date/Author: 2026-11-16, planning agent (design
  review).

- D21. Decision: supersede `D1`. Extend the `theoremc-runner` crate from
  [#257] instead of creating it. `SystemCommandRunner` is the production
  adapter throughout this plan. The `src/process/` layout and the
  `CommandRequest`-based signature below apply only where a later milestone
  changes that adapter, and each such change amends [#257]'s ADR-0015 rather
  than replacing it. Rationale: two crates with one name cannot coexist, and a
  second runner would break the single-runner rule (developers' guide §3.8).
  [#257] is further along and already has a production caller. Date/Author:
  2026-12-01, planning agent, at the user's direction.
- D22. Decision: the first implementation slice is the subprocess-output
  contract (`EP-M1`): `OverflowPolicy::Bookend { head_bytes }`;
  `StreamLimit::bookend(head, tail)`, clamped to `MAX_RETAINED_BYTES` (16 MiB);
  `StreamLimit::backend_default()` (4 MiB head, 12 MiB tail); a
  `CapturedStream::head_bytes` field with `head()`, `tail()`, and
  `from_bookends`; and one capture-accounting kernel used by all three
  policies, so the Verus proof covers `Fail` (head only), `Truncate` (tail
  only), and `Bookend`. The proof stays with the runner: `verus/` mirrors
  `crates/theoremc-runner/src/capture.rs`. Rationale: the capture contract is
  what later providers parse; it does not depend on cancellation or protected
  inputs; and routing every policy through one proved kernel retires the two
  unproved retention helpers in [#257]'s `stream.rs`. Date/Author: 2026-12-01,
  planning agent, at the user's direction.
- D23. Decision: this plan owns the application-facing regression test for
  roadmap 4.1.4's promise that subprocess output cannot leak beside a JSON
  document, and the test lands in the integration pull request of roadmap task
  4.2.4 (`check`), the first command that runs a child through the production
  runner behind the application's JSON emitter. If 4.2.3 (`list` and `get`)
  lands first, it carries the test instead. The roadmap records the handoff on
  4.2.4 and links the test from 4.1.4. Rationale: this plan adds no
  command-line caller (backend commands arrive in 4.4.3); [#257] wires
  `cargo metadata` into a library function but into no command (`Commands`
  still holds only `context`); and [#260] (4.1.4) delivers the JSON emitter
  without a child. 4.2.4 requires only 4.2.1, 4.1.4, and the completed 3.3.2,
  so it is the earliest task with both halves, whereas 4.2.3 also needs 4.2.2.
  A test written now against a synthetic command would prove the harness, not
  the application. Date/Author: 2026-12-01, planning agent, at the user's
  direction.
- D24. Decision: ADR numbers.
  [#257] keeps ADR-0014 (workspace and package selection, including the runner)
  and ADR-0015 (runner cleanup guarantee), which are already published on its
  branch and cross-referenced. [#260] (4.1.4) takes ADR-0017. This plan takes
  ADR-0016 (backend provider contract and bookend capture), which amends
  [#257]'s runner sections. Neither [#260] nor this branch publishes its ADR
  file until the allocation is acknowledged on [#260]. The other branches
  claiming ADR-0014 ([#280], [#281], [#285]) are outside this coordination and
  are reported to the user. Rule (maintainer): among open claimants, the lowest
  pull-request number wins the next free number. Under it, [#280], [#281], and
  [#285] would take ADR-0018, ADR-0019, and ADR-0020; they have not been
  notified. Rationale: ADR-0014 and ADR-0015 merged with [#257] (`5367a19`), so
  they are fixed; the maintainer assigned ADR-0016 to this plan on 2026-12-01,
  which reverses the first proposal (this plan on ADR-0017, [#260] on
  ADR-0016). Date/Author: 2026-12-01, planning agent, at the user's direction.
- D25. Decision: the supervision redesign (`D5`, `D13`, `D14`, `D15`, and
  cancellation) changes [#257]'s adapter behaviour: timeouts become data,
  reader threads give way to a poll loop, and the leader is reaped last. It
  therefore moves to roadmap 4.4.2 as an explicit amendment of ADR-0015, with
  [#257]'s `system_tests.rs` kept green or deliberately updated. Rationale: the
  capture slice must not silently change cleanup semantics that 4.2.1 has just
  stabilized. Date/Author: 2026-12-01, planning agent.

- D26. Decision (maintainer, Q1): option (a). In `EP-H1`, the stderr marker
  may appear in the failure transcript only as the decoded value of
  `error.arguments.stderr_excerpt` inside the single JSON diagnostic. The raw
  transcript, with that one field's value removed, must contain neither marker.
  The merged 4.2.1 excerpt behaviour is unchanged. Date/Author: 2026-12-01,
  maintainer.
- D27. Decision (maintainer, Q2): clearing the child environment and
  requiring absolute program paths (`D4`) is approved through ADR-0016,
  superseding `G3` and `G12`. The implementing task (roadmap 4.4.2, `D29`)
  migrates the 4.2.1 adapter to supply `PATH`, `HOME`, and Rustup variables
  from its injected environment. Date/Author: 2026-12-01, maintainer.
- D28. Decision (maintainer, Q3): returning timeouts and cancellations as
  data with native status (`D5`, `D15`) is approved, superseding `G6`. The
  implementing task (roadmap 4.4.2) migrates `map_command_error` and
  `check_exit` in `cargo_adapter.rs`. Date/Author: 2026-12-01, maintainer.
- D29. Decision (maintainer, Q4): split the supervision work out of 4.4.1. The
  former `EP-M5` (cancellation enforcement, process-group ownership,
  non-reaping waits, the poll loop, timeouts as data, environment isolation,
  and the fake tool's process modes) becomes roadmap task 4.4.2, "Own backend
  process trees in the command runner". It was inserted after 4.4.1 by the
  `mapsplice` insertion semantics: later 4.4 tasks were renumbered and
  `Requires` references rewritten, then verified against `mapsplice` output
  with whitespace ignored, because `mapsplice` reflows untouched lists.
  `backend run` (now 4.4.6) also requires 4.4.2. 4.4.1 now delivers `EP-M0` to
  `EP-M4`, `EP-H1`'s specification, and `EP-M6`, and needs no supersession of
  `G1` to `G13`. ADR-0016 still records the approved supersessions (`D27`,
  `D28`), so 4.4.2 implements an accepted decision. Date/Author: 2026-12-01,
  maintainer; planning agent applied it.
- D30. Decision (maintainer, Q5): this plan's owner re-checks `EP-H1` against
  [#260] once #260 rebases onto `main`, and updates the specification and the
  roadmap handoff if the emitter's envelope or streams change. Date/Author:
  2026-12-01, maintainer.

- D31. Decision: until roadmap 4.4.2 adds stdin delivery to the supervision
  loop, `SystemCommandRunner` validates every `CommandRequest` with the shared
  `CommandRequest::validate`. It then rejects any request that declares a
  protected input with `CommandError::UnsupportedDelivery`, before spawning.
  `ScriptedCommandRunner` accepts the same requests, so the fake provider can
  exercise protected-input planning. The runner-contract suite in `EP-M4` runs
  against both runners for every validation case; it asserts the same
  rejections, and that `SystemCommandRunner` refuses delivery while the
  scripted runner records it. Rationale: an adapter that silently drops a
  secret, or passes it some other way, would be worse than an explicit refusal,
  and the binding kernel and its proof do not depend on delivery. Date/Author:
  2026-12-01, planning agent (consequence of `D29`).

## Open questions for the maintainer

All five questions raised by the 2026-12-01 reconciliation were answered the
same day:

- Q1 (option (a)) is recorded in `D26`.
- Q2 (approved through ADR-0016) is recorded in `D27`.
- Q3 (approved) is recorded in `D28`.
- Q4 (split the supervision work into roadmap 4.4.2) is recorded in `D29`.
- Q5 (this plan's owner re-checks `EP-H1`) is recorded in `D30`.

No question is open. The remaining external dependency is [#260]'s rebase
(`D30`).

## Outcomes & retrospective

Not started. Complete at each milestone and at the end.

## Context and orientation

Inspected base revision: first `4c059669c0503ff0cb95764283449e27128e7781`;
reconciled against `5367a198fbb4ee45f9a7326bf71a1ed5c1816114` (see
`Reconciliation against the merged 4.2.1 runner`) (`origin/main`). Relocate any
symbol with `rg -n '<symbol>'`.

Workspace. The root `Cargo.toml` declares members `crates/test-helpers`,
`crates/theoremc-build-support`, `crates/cargo-theorem`,
`crates/theoremc-core`, and `crates/theoremc-macros`; edition 2024;
`rust-version = "1.89"`; strict `[workspace.lints]` (denies `unwrap_used`,
`expect_used`, `indexing_slicing`, `missing_docs`,
`missing_docs_in_private_items`, `cognitive_complexity`, `print_stdout`,
`print_stderr`, `allow_attributes`, `must_use_candidate`,
`missing_const_for_fn`; `unsafe_code = "forbid"`). `clippy.toml` disallows
`std::env::var`, `var_os`, `vars`, `vars_os`, `set_var`, `remove_var`, and
`set_current_dir`. The toolchain is `nightly-2026-11-16` with `-Zthreads=8` and
`mold`. The root `Cargo.toml` already gates BDD test targets with
`[[test]] ... required-features = ["test-support"]`, the pattern this plan
reuses.

`crates/cargo-theorem` is the only application package; its only command is
`context`, and `CONFIGURABLE_COMMAND_NAMES` in
`crates/cargo-theorem/src/config/mod.rs` reserves `backend` as a configuration
namespace only. This task does not edit `cargo-theorem`.

Runner from 4.2.1 (pull request [#257], merged into `main` as `5367a19`).
`crates/theoremc-runner/src/lib.rs` declares
`CommandRunner::run(&self, &CommandSpec) -> Result<CommandOutput, CommandError>`.
`src/spec.rs` holds `CommandSpec` (`program`, `argv`, `current_dir`, `env`,
`stdout`, `stderr`, `deadline`; defaults `StreamLimit::fail(16 MiB)` for stdout
and `StreamLimit::truncate(64 KiB)` for stderr), `StreamLimit`, and
`OverflowPolicy`. `src/stream.rs` drains each pipe on its own thread into a
`VecDeque` (`retain_prefix` for `Fail`, `retain_tail` for `Truncate`) and
returns `CapturedStream::new(bytes, bytes_seen, limit_bytes)`. `src/output.rs`
defines `CapturedStream` (public `bytes`, `bytes_seen`, `bytes_retained`,
`limit_bytes`, `truncated`), `ProcessExit`, and `CommandOutput`.
`src/system.rs` spawns with a null stdin, waits in 25 ms slices with
`wait-timeout`, applies a 2 s pipe grace, and reports `TimedOut`,
`StdoutLimitExceeded`, `StderrLimitExceeded`, `StreamsHeldOpen`, and `Cleanup`
errors; its tests in `src/system_tests.rs` use `/bin/sh` scripts as test
children. The only production caller is
`crates/cargo-theorem/src/workspace/cargo_adapter.rs` (`cargo metadata`),
reached from `workspace::resolve_selection`, which no command calls yet.

Existing process code on `main`. `src/arg_lowering_rustc_deadline.rs` provides
a test-only `run_within_deadline` that polls `Child::try_wait` every 25 ms and
kills the child on overrun. It has no cancellation, process group, or bounded
capture, and it reaps with `try_wait`. It is a reference, not a reuse
candidate. Every other `std::process::Command` use is in tests.

Dependencies already in `Cargo.lock`: `rustix` 1.1.5, `camino` 1.2.6, `cap-std`
4.0.3, `insta` 1.49.0, `googletest` 0.14.4, `pretty_assertions` 1.4.1,
`proptest` 1.12.0, `rstest` 0.28.0, `rstest-bdd` 0.6.0, `serde` 1.0.229,
`serde_json` 1.0.154, `tempfile` 3.27.0, `thiserror` 2.0.21, `cargo_metadata`
0.23.1. Since [#257], `theoremc-runner` depends directly on `tracing` 0.1.44 and
`wait-timeout` 0.2.1, with `tracing-subscriber` as a dev-dependency. Absent:
`mockable`, `mockall`, `nix`, `process-wrap`, `metrics`.

Verification infrastructure. Kani is installed through `make install-kani`
(`$(PROVER_TOOLS) kani install`) and exercised by `make kani` from
`.github/workflows/proofs.yml`; locally the Kani BDD test is known to fail
because of a shadow-loaded `librustc_driver`, so this plan does not rely on
Kani. No Verus proofs, pins, or targets exist. `tools/kani/VERSION` is `0.67.0`;
`tools/rust-prover-tools/REF` pins `592558f7183b554fc749696246984c5d7300d029`.
The newest stable Verus release on 2026-11-16 is `0.2026.11.02.8bf68ee`; its
`x86-linux` asset digest is
`f3a0119292df8855e4435da8130bee1873b0e6a60c306accf81a08ea687bba3c`. Makefile
contract tests already exist in `tests/lint_makefile_contract.rs`, which reads
the Makefile as text; the Verus contract test follows that style.

Prior art from `leynos/rust-prover-tools`, which the contract must host in
4.4.4 and 4.4.5:

- Kani: semantic-version pin; install with
  `cargo install --locked kani-verifier --version V`, then `cargo kani setup`;
  version check runs `<kani-command> --version` and takes the first `N.N.N`
  match from stdout and stderr; the legacy `--kani-command` string is replaced
  by a typed program plus argv (§12.4); proof execution curates
  `LD_LIBRARY_PATH`, `RUSTFLAGS`, `PATH`, and `RUSTUP_TOOLCHAIN`.
- Verus: version and `SHA256SUMS` pins; HTTPS download with a 2 GiB ceiling,
  15 s connection timeout, and 300 s overall deadline; checksum verified before
  extraction; directory normalization; `verus --version` may exit non-zero yet
  report `Toolchain: <name>`; a missing toolchain is installed with
  `rustup toolchain install` only when allowed; one proof file per invocation.
- Cuprum, its command library: typed argv-only programs, explicit execution
  context, its own process group when a timeout applies, `SIGTERM` then grace
  then `SIGKILL`, non-zero exit returned as data.

Terms used in this plan:

- *Port*: a trait owned by the library and implemented by the outside world.
  `CommandRunner` is a driven port.
- *Adapter*: a concrete port implementation, such as `SystemCommandRunner`.
- *Kernel*: a tiny, pure, dependency-free function whose contract is proved in
  Verus.
- *Mirror*: the Verus copy of a kernel, kept in `verus/`, because Verus
  compiles its own files and cannot import workspace crates.
- *Bookend capture*: retaining the first and last bytes of a stream that
  exceeds its limit.
- *Process group*: a POSIX set of processes signalled together; the runner
  makes each child the leader of a new group.
- *Run bound*: the longest time `run` may take:
  `timeout + grace + 2 × drain + 1 s`.

Signposts. Read before implementing: cargo-theorem-cli-design.md §§5, 8.1, 8.4,
8.6, 11.2 ("Concurrency and task ownership"), 11.3, 11.4, 12, 16, 17, 18;
`docs/developers-guide.md` §3.8 (the backend-integration paragraph) and its
test conventions; `docs/reliable-testing-in-rust-via-dependency-injection.md`;
`docs/rust-testing-with-rstest-fixtures.md`; `docs/rust-doctest-dry-guide.md`;
`docs/complexity-antipatterns-and-refactoring-strategies.md`; ADR-0006 §10,
ADR-0007 invariants 8 and 10, ADR-0011. `docs/theoremc-design.md` §8 (Kani) and
`docs/theorem-file-specification.md` give backend context but impose no direct
requirement; `docs/ortho-config/users-guide.md` matters only to the 4.4.3
composition root. Skills: `rust-router`, `hexagonal-architecture`,
`rust-types-and-apis`, `rust-errors`, `rust-async-and-concurrency`,
`rust-unit-testing`, `proptest`, `verus`, `rust-verification`, `nextest`,
`arch-decision-records`, `github-stacks`, `execplans`.

## Conformance basis

Upstream artefacts, inspected at `4c059669` and re-checked at `5367a19`, which
changed design §§5, 8.6, and 12.1 and added ADR-0014 and ADR-0015 (both
accepted) as further upstream inputs:

- `docs/roadmap.md` task 4.4.1 and step 4.4 (requires 4.1.2, complete).
- `docs/cargo-theorem-cli-design.md` (accepted) §§5, 8.1, 8.4, 8.6, 11.2,
  11.3, 11.4, 12, 16, 17, 18.
- `docs/developers-guide.md` §3.8.
- ADR-0006 §10; ADR-0007 invariants 8 and 10; ADR-0009; ADR-0010 (all
  accepted).
- `AGENTS.md` Rust, testing, environment-injection, architecture, and
  observability rules.

There is no separate Terms of Reference; step 4.4's idea statement plays that
role.

Requirements:

- `REQ-capabilities`: providers expose discovery, release resolution, install
  planning, health checks, argument-vector run planning, run-result parsing,
  and replay planning (roadmap 4.4.1; design §12.1).
- `REQ-separation`: lifecycle concerns stay separate from execution and replay
  (developers-guide §3.8; design §12.1).
- `REQ-argv-only`: commands are argument vectors; shell strings are
  inexpressible (roadmap 4.4.1; design §§12.1, 16).
- `REQ-one-runner`: one injected runner owns process creation, timeouts,
  cancellation, bounded capture, and test doubles (roadmap 4.4.1).
- `REQ-protected`: protected inputs bind exactly once; missing, extra,
  duplicate, and unsupported references are rejected before process creation;
  secrets never render or persist (design §§11.3, 12.1, 16, 18).
- `REQ-bounded`: each stream retains at most 16 MiB, lowerable only, and
  records the four accounting fields (design §8.6).
- `REQ-native-status`: native exit codes and signals are preserved as data
  (design §8.4).
- `REQ-owned-termination`: timeouts and cancellation stop the owned process
  group after a bounded grace period, within a stated overall budget (design
  §11.2; AGENTS.md).
- `REQ-no-global`: a fake provider exercises every capability without
  process-global state (roadmap 4.4.1 success criterion).
- `REQ-library-boundary`: no application dependencies in the runner crate
  (design §5; ADR-0009).
- `REQ-capability-declared`: descriptors declare capabilities, including the
  suite-versus-proof-file distinction (design §§12.1, 12.6; ADR-0007 inv. 8).
- `REQ-evidence-status`: parsed outcomes use ADR-0007's six terminal statuses
  with reasons, never a flattened verdict (ADR-0007 inv. 10).
- `REQ-json-isolation`: a command that runs a child and emits JSON writes
  exactly one JSON document to stdout and nothing to stderr on success, and
  exactly one JSON diagnostic to stderr and nothing to stdout on failure; the
  child's output reaches only the runner's captures (roadmap 4.1.4; design
  §8.2).
- `REQ-supply-chain`: release sources are HTTPS unless a test-only source is
  injected; downloads carry size and time bounds (design §16).

Gaps: `GAP-no-crate`, `GAP-no-port`, `GAP-no-verus`, and `GAP-illustrative-api`
(design §12.1 is explicitly illustrative).

Trace:

```plaintext
roadmap 4.4.1 -> REQ-capabilities, REQ-separation -> EP-M3, EP-M4 -> backend/*_tests.rs, backend_provider_contract_bdd
roadmap 4.4.1 -> REQ-argv-only -> satisfied on main (system_tests) -> EP-M3 provider arguments, 4.4.2 argv tests
roadmap 4.4.1 -> REQ-one-runner -> EP-M2 (request, cancel), EP-M4 (doubles), 4.4.2 -> runner_contract (both runners)
design 11.3,16,18 -> REQ-protected -> EP-M2, EP-M4, 4.4.2 -> verus/protected_binding.rs, runner_contract
design 8.6 -> REQ-bounded -> EP-M1 -> verus/capture_accounting.rs, capture_tests, tests/bookend_capture.rs
design 8.4 -> REQ-native-status -> partially on main (ProcessExit) -> 4.4.2 (G6 supersession, Q3) -> native_status tests
design 11.2 -> REQ-owned-termination -> partially on main (ADR-0015) -> 4.4.2 -> process-group timeout, cancel, drain tests
roadmap 4.4.1 success -> REQ-no-global -> EP-M4 (4.4.2 child environment per Q2) -> backend_provider_contract_bdd, no_global_state
design 5, ADR-0009 -> REQ-library-boundary -> satisfied on main -> EP-M1 dependency_boundary fitness test
design 12.1, 12.6 -> REQ-capability-declared -> EP-M3 -> provider_validation_tests
ADR-0007 inv. 10 -> REQ-evidence-status -> EP-M3, EP-M4 -> fake parse_run scenarios
design 16 -> REQ-supply-chain -> EP-M3 -> install_plan_tests
GAP-no-verus -> EP-M0, EP-M1 -> make verus, verus_makefile_contract, verus_mirror
roadmap 4.1.4 -> REQ-json-isolation -> EP-H1 (lands with 4.2.4; Q1, Q5) -> cargo-theorem/tests/subprocess_output_isolation.rs
GAP-illustrative-api -> EP-M6 -> design §12.1 rewrite, ADR-0016
```

## Verification plan

### Abstract model

The contract has three independently reasoned parts.

Protected-input binding. A command declares a finite sequence
`D = [d_0 … d_{n-1}]` of protected references, each with a public name and a
delivery mode. The channel supplies a finite sequence of distinct keys
`S = [s_0 … s_{m-1}]` (distinct by construction, because the channel is a map).
Keys are opaque and compared only for equality. `bind(D, S)` returns either a
mapping `p : 0..n -> 0..m` with `S[p(i)] = key(D[i])`, or a fault naming one
witness. Precondition: `S` has no duplicates (a type invariant of the channel).
Binding is otherwise total. Delivery-mode validation (only `Stdin`, at most
one) is a separate, finite check.

Capture accounting. A stream is a finite sequence of chunks `c_0 … c_{k-1}`
whose concatenation is `C`. Limits are natural numbers `h` (head) and `t`
(tail) with `h + t <= L_max = 16 MiB`. After consuming all chunks the account
holds `seen`, `head`, and `tail`:

```plaintext
seen      = min(|C|, u64::MAX)
truncated = |C| > h + t
retained  = C                                   if not truncated
          = C[0 .. h] ++ C[|C| - t .. |C|]        if truncated
bytes_retained = |retained|,  limit_bytes = h + t
```

Process supervision. The adapter is a state machine
`Running -> Terminating -> Killing -> Draining -> Reaping`, plus
`Running -> Draining` on a normal leader exit. Events are leader exit (observed
without reaping), deadline expiry, cancellation, grace expiry, drain expiry,
and pipe end-of-file. The pure decision function
`next_action(state, observations) -> Action` owns every transition; the
operating-system effects are tested end to end.

### Invariants and lemmas

- `INV-bind-exact` (REQ-protected): given distinct `S`, `bind` returns
  `Ok(p)` if and only if keys in `D` are pairwise distinct and
  `set(D) = set(S)`; when it returns `Ok(p)`, `p` is a bijection between `0..n`
  and `0..m` with `S[p(i)] = key(D[i])`.
- `INV-bind-witness` (REQ-protected): each fault carries a genuine witness:
  `DuplicateDeclared { first, second }` has `first < second` and equal keys in
  `D`; `Missing { index }` has `key(D[index])` absent from `S`;
  `Extra { index }` has `S[index]` absent from `D`. Faults are checked in that
  order, so the reported fault is deterministic.
- `INV-bind-before-spawn` (REQ-protected): when request validation fails
  (binding, delivery mode, limits, or cancellation already raised), no process
  is created.
- `INV-capture-accounting` (REQ-bounded): the capture specification holds
  after every prefix of chunks.
- `INV-limits-lower-only` (REQ-bounded): no `CaptureLimits` value exceeds
  16 MiB in total; `ExecutionLimits` requires a finite timeout and caps `grace`
  at 30 s and `drain` at 10 s.
- `INV-argv-preserved` (REQ-argv-only): the child observes exactly
  `[program, argv…]` byte for byte for any UTF-8 argument content, including
  whitespace, quotes, `$`, `;`, `*`, backslashes, and newlines.
- `INV-env-exact` (REQ-no-global): the child observes exactly
  `CommandSpec::environment` and the requested working directory, and a null
  standard input when no protected input is declared.
- `INV-secret-silent` (REQ-protected): for every protected value `v`, the
  bytes of `v` appear in none of the `Debug`, `Display`, or serde renderings or
  error text of any contract type, nor in the child's argv or environment;
  `CommandProvenance` records environment variable names only.
- `INV-native-status` (REQ-native-status): the native exit code or signal is
  reported verbatim in `Termination::status` for every stop cause.
- `INV-cause-precedence` (REQ-native-status): the stop cause is `Completed`
  exactly when the leader's exit was observed before the runner sent a signal.
- `INV-bounded-return` (REQ-owned-termination): `run` returns within the run
  bound for any child behaviour, including descendants that hold pipes open or
  leave the group, and within one cancellation tick plus `grace + drain + 1 s`
  after cancellation.
- `INV-group-reaped` (REQ-owned-termination): after `run` returns from a
  timeout, cancellation, or terminated drain, no live process remains in the
  owned group, and the leader has been reaped.
- `INV-no-stray-signal` (REQ-owned-termination): the runner never signals a
  process group whose leader it has already reaped.
- `INV-capability-honesty` (REQ-capability-declared): `validate_provider`
  accepts a provider only when declared run targets and `execution()` agree and
  replay implies suite execution; every planning method returns
  `BackendError::Unsupported` for an undeclared capability or run target.
- `INV-runner-parity` (REQ-one-runner): `ScriptedCommandRunner` and
  `SystemCommandRunner` reject exactly the same invalid requests with the same
  errors.
- `INV-isolation` (REQ-no-global): two independent contexts used concurrently
  produce the same results as when used sequentially.
- `INV-streams-separate` (REQ-bounded): through `SystemCommandRunner`, bytes
  a child writes to stdout appear only in `CommandOutput::stdout` and bytes it
  writes to stderr only in `CommandOutput::stderr`, each with its own
  `bytes_seen`, `bytes_retained`, `limit_bytes`, `truncated`, and head split.
- `INV-json-isolation` (REQ-json-isolation): the complete raw stdout and
  stderr of the command-line process, on success and on failure, have the
  shapes in `REQ-json-isolation`, and neither contains the child's markers.
- `INV-https-only` (REQ-supply-chain): an install plan containing a
  `LocalArchive` source fails validation against the production
  `ReleaseSourcePolicy`.

Lemmas (Verus; treat the decomposition as provisional):

- `L-bind-sound`: `bind(D, S) = Ok(p)` implies the bijection property.
- `L-bind-complete`: distinct `D` with `set(D) = set(S)` implies `Ok`.
- `L-bind-faults`: every `Err` satisfies `INV-bind-witness`.
- `L-capture-init`: the empty account meets the specification for the empty
  stream.
- `L-capture-step`: if the account meets the specification for
  `c_0 … c_{k-1}`, it meets it for `c_0 … c_k` after `push(c_k)`. With
  `L-capture-init`, induction yields `INV-capture-accounting`.

### Axioms (trusted, not verified here)

- `AXIOM-execve-argv`: on Unix, `std::process::Command` passes program and
  arguments to `execve` without shell interpretation (Rust standard library
  documentation). Exercised by `INV-argv-preserved` tests.
- `AXIOM-env-clear`: `Command::env_clear` then `envs` yields exactly the
  listed variables (std documentation). Exercised by `INV-env-exact` tests.
- `AXIOM-process-group`: `CommandExt::process_group(0)` makes the child a new
  group leader before `exec`; `rustix::process::kill_process_group` signals
  every member that has not left the group (POSIX `setpgid`, `kill(2)`).
- `AXIOM-pgid-pinned`: a process or group identifier is not reused while an
  unreaped zombie holds it (POSIX). Basis for `INV-no-stray-signal`.
- `AXIOM-sole-reaper`: nothing else in the process calls `waitpid(-1)` or sets
  `SIGCHLD` to `SIG_IGN`. Documented precondition of `SystemCommandRunner`.
- `AXIOM-group-containment`: Kani, Verus, Cargo, and Rustup descendants
  normally stay in the group; escape is tolerated by `D13` but not contained.
- `AXIOM-sigignore-exec`: an ignored signal stays ignored across `execve`
  (POSIX). Basis for `D18`.
- `AXIOM-sigpipe`: Rust binaries ignore `SIGPIPE`, so writing to a closed pipe
  returns `EPIPE` (Rust runtime documentation).
- `AXIOM-monotonic`: `std::time::Instant` is monotonic.
- `AXIOM-verus`: Verus and Z3 are sound for the proved fragment.

### Methods per obligation

- Obligation: `INV-bind-exact`, `INV-bind-witness` (`L-bind-*`).
  Method: Verus proof of the mirrored kernel; exhaustive enumeration of the
  production kernel against an oracle transcribed from the Verus `spec fn`s;
  named `rstest` cases for readability. Rationale: callers can build
  declaration lists and channels of any length, and the kernel is the security
  gate before spawning; Verus gives the unbounded guarantee, enumeration gives
  exhaustive coverage of small shapes. Domain: all finite `D` and distinct `S`
  (Verus); every `D` with `|D| <= 3` and every distinct `S` with `|S| <= 3`
  over a three-symbol alphabet (enumeration, about 1,600 pairs). Artefact:
  `verus/protected_binding.rs`;
  `crates/theoremc-runner/src/command/binding_kernel.rs` and
  `binding_kernel_tests.rs`. Evidence: `make verus` reports zero errors;
  `cargo nextest run -p theoremc-runner --all-features binding_kernel` passes.
  Non-vacuity: the enumeration counts outcome classes in local variables and
  asserts each class (`Ok`, `DuplicateDeclared`, `Missing`, `Extra`) occurs;
  Verus witness lemmas show each antecedent is inhabited (a two-element
  permutation and one input per fault); a seeded fault (dropping the
  duplicate-declared scan) must fail both `make verus` and the enumeration,
  then be reverted.
- Obligation: `INV-bind-before-spawn`, `INV-runner-parity`.
  Method: one `rstest` runner-contract suite parameterized over both runners.
  Domain: missing, extra, duplicate, unsupported-mode, two-stdin, limits above
  cap, and already-cancelled requests. Artefact:
  `crates/theoremc-runner/tests/runner_contract.rs`. Evidence: identical errors
  from both runners; for the process runner the fake tool's `touch-marker` mode
  leaves no marker. Non-vacuity: a valid request creates the marker.
- Obligation: `INV-capture-accounting` (`L-capture-*`).
  Method: Verus proof of the mirrored account; property test of the production
  account against an oracle transcribed from the specification; process-level
  flood tests. Domain: all chunk sequences and limits (Verus); generated chunk
  sequences with totals below, equal to, one above, and far above `h + t`, with
  small limits including `h = 0` and `t = 0` (proptest, 512 cases). Artefact:
  `verus/capture_accounting.rs`;
  `crates/theoremc-runner/src/command/capture_kernel.rs` and tests.
  Non-vacuity: a manual `TestRunner` loop classifies cases into local counters
  and asserts the equality and one-over boundaries both occur; a seeded
  off-by-one in tail eviction must fail both proof and property test.
- Obligation: `INV-limits-lower-only`.
  Method: `rstest` table at, below, and above each cap.
- Obligation: `INV-argv-preserved`, `INV-env-exact`.
  Method: property test spawning the fake tool's `echo-context` mode, which
  writes argv, environment, working directory, and whether stdin is null as
  NUL-separated records. Domain: up to eight UTF-8 arguments of up to 32 bytes
  from an alphabet weighted towards shell metacharacters and whitespace; 64
  cases with `max_shrink_iters = 64`. Non-vacuity: a named case with `"a b"`,
  `"$(touch x)"`, and `"; exit 1"` arrives intact and creates no `x`.
- Obligation: `INV-secret-silent`.
  Method: property test over random 16-byte secrets placed in declarations,
  channels, outputs, and errors, checking `Debug`, `Display`, and `serde_json`;
  `insta` snapshots of redacted renderings (see test strategy); process test
  that the secret reaches the child's stdin and nowhere else. Non-vacuity: a
  negative control renders an unredacted copy in the test module and shows the
  check fails.
- Obligation: `INV-native-status`, `INV-cause-precedence`.
  Method: `rstest` table running the fake tool with exit codes 0, 1, 2, and 101
  and self-signalling with `SIGTERM` and `SIGKILL`; timeout and cancellation
  cases assert the native status is carried.
- Obligation: supervision decisions.
  Method: exhaustive `rstest` table over the Cartesian product of state ×
  {leader exited, not} × {cancelled, not} × {before, at, after} for each
  relevant deadline × {pipes open, closed}; proptest that a later clock never
  un-expires a deadline. Rationale: the function is finite, so enumeration is
  exhaustive; Kani is not used (see the formal verification decision).
- Obligation: `INV-bounded-return`, `INV-group-reaped`, `INV-no-stray-signal`.
  Method: process integration tests: a cooperative sleeper (graceful timeout);
  the `D18` `SIGTERM`-ignoring sleeper cancelled after its readiness file
  appears (forced path); a leader that exits while a grandchild holds stdout
  open (drain path); a grandchild that leaves the group with `setsid` via the
  test-only shell wrapper (bounded return without containment). Evidence: `run`
  returns within its documented bound plus 5 s slack; a process counts as gone
  when `/proc/<pid>` is absent, is in state `Z`, or has a different start time
  than recorded; no non-zombie process in `/proc` carries the owned group
  identifier. Non-vacuity: each test first asserts the grandchild is alive.
- Obligation: `INV-capability-honesty`.
  Method: `rstest` cases with honest and dishonest providers defined in the
  test module, and a case per undeclared run target.
- Obligation: `INV-isolation`, `REQ-no-global`.
  Method: the BDD scenario running two fake providers with different
  environments on two threads, compared with sequential runs; a fitness test
  scanning `crates/theoremc-runner/src` (excluding `*_tests.rs` and comments)
  for `std::env`, `static mut`, `thread_local!`, `OnceLock`, `LazyLock`,
  `set_current_dir`, and `std::process` outside `src/process/` and the fake
  tool.
- Obligation: `INV-streams-separate`.
  Method: integration tests through `SystemCommandRunner` with a `/bin/sh` test
  child (the convention of [#257]'s `system_tests.rs`) that writes `OUT-HEAD`,
  filler, and `OUT-TAIL` to stdout and `ERR-HEAD`, filler, and `ERR-TAIL` to
  stderr, interleaved. Cases: both streams within their limits (each capture
  equals its stream byte for byte, `truncated` false); both over bookend limits
  (heads start with the head markers, tails end with the tail markers,
  `bytes_seen` exact, `bytes_retained = limit_bytes`, `truncated` true); stdout
  over and stderr within, and the reverse. Artefact:
  `crates/theoremc-runner/tests/bookend_capture.rs`. Non-vacuity: every case
  asserts each marker is absent from the other stream's capture; a seeded fault
  that swaps the two pipes must fail.
- Obligation: `INV-json-isolation` (handed off; see `EP-H1`).
  Method: end-to-end test of the `cargo-theorem` binary with a cleared
  environment and a real child run by the production `SystemCommandRunner`.
- Obligation: `INV-https-only`.
  Method: `rstest` table over plans with HTTPS, HTTP, and local sources under
  the production and test policies.

### Test strategy notes

Assertions use `googletest` matchers for structured values (`matches_pattern!`
for `Termination`, `BindingFault`, and `BackendError`; `elements_are!` for
recorded command lists) and `pretty_assertions::assert_eq` for whole
`CommandSpec` and `InstallPlan` comparisons. `insta` snapshots cover outputs
whose shape is a contract consumed later: `CommandProvenance` JSON, redacted
`Debug` of a spec with a protected declaration, `Display` of every
`CommandError` and `BackendError` variant, the fake provider's `InstallPlan`,
the success scenario's recorded command list, and `BackendDescriptor` JSON
(which `backend get` consumes in 4.4.3). Snapshots contain no paths from the
host: tests build specs under fixed absolute fixture paths such as `/opt/fake`.
Every assertion carries a diagnostic message. No end-to-end CLI test is added,
because no command-line behaviour changes; the process-level tests are the
end-to-end tests for the runner boundary.

### Formal verification decision

Verus is warranted for two kernels:

1. Protected-input binding is the security gate before a process starts: a
   wrong answer runs a command without its credential or binds a secret to the
   wrong declaration. Callers may build declaration lists and channels of any
   length, so the property is unbounded even though `D7` limits stdin delivery
   to one input.
2. Bookend capture accounting is the contract behind four persisted fields in
   design §8.6 and behind every parser's view of truncated output; it is an
   inductive property over unbounded chunk sequences.

Verus is not warranted for the supervision state machine (its risk lies in
operating-system behaviour, which a model proof would not discharge; the finite
decision function is enumerated exhaustively and the effects are tested end to
end), value-type validation (finite partitions), argv preservation (a platform
axiom tested end to end), or provider validation (finite). Kani is not used:
the repository runs Kani only for generated harnesses, the local Kani test
environment is known to be broken, and the interesting kernel cases need
unbounded lengths.

The bridge between proof and production is `D16` and `D17`. Tests continue to
own every observable behaviour; the proofs own only the two semantic
properties, and proof obligations that shaped the API (binding faults in
declaration order, the channel-as-map precondition, the bookend representation)
are recorded in design §12.1 and ADR-0016, not only in `verus/`.

### Suggested BDD features

Path:
`crates/theoremc-runner/tests/features/backend_provider_contract.feature`, run
by `crates/theoremc-runner/tests/backend_provider_contract_bdd.rs`
(`rstest-bdd` 0.6.0, `required-features = ["test-support"]`).

```gherkin
Feature: Backend provider contract
  Providers expose every backend capability through injected ports only.

  Background:
    Given a fake backend registered as "fake"
    And a scripted command runner
    And an injected environment with "FAKE_HOME" set to "/opt/fake"

  Scenario: A fake provider exercises every capability without process-global state
    When the caller exercises each capability in order
    Then each capability produces the expected outcome:
      | capability   | outcome                        | recorded command      |
      | discover     | installation at /opt/fake      | /opt/fake/bin/fake    |
      | resolve      | release 1.2.3                  |                       |
      | plan_install | download, extract, normalize   |                       |
      | check        | healthy                        | /opt/fake/bin/fake    |
      | prepare      | toolchain step                 |                       |
      | plan_run     | proof-file command             |                       |
      | parse_run    | one target proved              |                       |
      | plan_replay  | playback command               |                       |
      | parse_replay | playback artefact              |                       |
    And every recorded command uses an absolute program and the injected environment

  Scenario: Independent providers do not share state
    Given a second fake backend with "FAKE_HOME" set to "/srv/other"
    When both providers discover their installations concurrently
    Then each installation reports its own home directory

  Scenario: Discovery reports a missing installation
    Given the scripted runner cannot start the discovery probe
    When the caller discovers the installation
    Then discovery fails with error code "backend.not_installed"

  Scenario: A timed-out run is parsed as undetermined
    Given the scripted runner stops the run on timeout after partial output
    When the caller parses the run output
    Then the target outcome is "undetermined" with reason "timed_out"

  Scenario: A command with a missing protected input is rejected before any process is created
    Given a run plan that declares the protected input "token"
    And a protected input channel without "token"
    When the caller submits the command
    Then the runner rejects it with fault "missing" naming "token"
    And the scripted runner recorded no execution

  Scenario: Replay is unavailable for a provider without replay capability
    Given a fake backend registered as "no-replay" without replay capability
    When the caller asks for the replay capability
    Then no replay capability is available
    And the descriptor does not declare replay
```

Links: `REQ-no-global`, `REQ-capabilities`, `REQ-evidence-status`,
`REQ-protected`, `REQ-capability-declared`; milestone `EP-M4`.

## Plan of work

### `EP-M0` feasibility probes (prototype, scratch deleted afterwards)

Questions: can the pinned `rust-prover-tools` install and run Verus; does the
shared `install-prover-tools` action accept `tools: verus`; and do the needed
`rustix` APIs (`process::kill_process_group`, `process::waitid` with
`WaitIdOptions::NOWAIT`, `event::poll`, non-blocking pipe configuration) exist
in 1.1.5 with the features chosen, compile at Rust 1.89, and need no `unsafe`?

1. Create `tools/verus/VERSION` and `tools/verus/SHA256SUMS`, re-reading the
   digest from the GitHub releases API at implementation time and using the
   newest non-rolling release if a newer one exists. The values on 2026-11-16
   are:

   ```plaintext
   tools/verus/VERSION:
   0.2026.11.02.8bf68ee

   tools/verus/SHA256SUMS:
   f3a0119292df8855e4435da8130bee1873b0e6a60c306accf81a08ea687bba3c  verus-0.2026.11.02.8bf68ee-x86-linux.zip
   ```

2. Add `.verus/` to `.gitignore`, add the Make targets from `Concrete steps`,
   then install Verus and verify a trivial lemma kept under `/tmp`:

   ```bash
   make install-verus
   make verus VERUS_PROOF_FILE=/tmp/verus-probe/probe.rs
   ```

3. Read the `install-prover-tools` action at the commit pinned in
   `.github/workflows/proofs.yml` and record whether it supports Verus.
4. In a scratch crate under `/tmp`, exercise the four `rustix` APIs and run
   `cargo +1.89 check`.

Go: all succeed; keep the pins, ignore entry, and targets for `EP-M1`. No-go on
Verus: bump `tools/rust-prover-tools/REF` to a commit that supports
`verus install` and retry once, else stop. No-go on the action: the workflow
uses `make install-verus`. No-go on `rustix`: stop and escalate. Record
transcripts in `Artefacts and notes`.

### `EP-M1` subprocess-output contract: bookend capture and its proof

Assigned: `REQ-bounded`, `INV-capture-accounting`, `L-capture-*`,
`INV-streams-separate`, `INV-limits-lower-only` (bookend), `GAP-no-verus`,
`D22`. Pull request A, branched from `main` at `5367a19`.

1. Proof sketch first: write `verus/runner_contract.rs` (the root, with
   `mod` declarations) and `verus/capture_accounting.rs` containing the capture
   `spec fn`s and the `L-capture-init` and `L-capture-step` statements only; run
   `make verus` and record the open goals.
2. Red: add `crates/theoremc-runner/src/capture_tests.rs` (named `rstest`
   cases, plus a property test against an oracle transcribed from the `spec fn`
   that concatenates the chunks and slices head and tail, with a classification
   that requires the below, equal, one-over, and far-over boundaries to occur),
   bookend cases in `src/stream_property_tests.rs`, doctests for the new
   `StreamLimit` and `CapturedStream` items, and `tests/bookend_capture.rs` from
   `INV-streams-separate`. They fail to compile.
3. Green: add `src/capture.rs` with `CaptureAccount::{new, seen, push, finish}`
   and `ordered_tail` between `MIRROR` markers, using `Vec::get` and
   `Vec::get_mut` (which the `EP-M0` probe showed Verus accepts) and the `D17`
   ring representation. In `src/spec.rs` add
   `OverflowPolicy::Bookend { head_bytes }`, `MAX_RETAINED_BYTES`,
   `StreamLimit::bookend`, `StreamLimit::backend_default`, and a crate-private
   `retention()` that maps each policy to a head and tail size. In
   `src/output.rs` add `CapturedStream::head_bytes`, `from_bookends`, `head()`,
   and `tail()`; `new` keeps its meaning (everything is head). Replace
   `Retention`, `retain_prefix`, and `retain_tail` in `stream.rs` with the
   kernel, keeping the `Fail` overflow signal. `system.rs` is unchanged.
4. Mirror each marked body into `verus/capture_accounting.rs`, adding only
   `// ghost` lines, and discharge the lemmas. Apply the `D17` shape gate
   before counting proof attempts.
5. Add `crates/theoremc-runner/tests/verus_mirror.rs`, the root
   `tests/verus_makefile_contract.rs`, `tools/verus/VERSION`,
   `tools/verus/SHA256SUMS`, `tools/verus/README.md`, the `.verus/` ignore
   entry, the `install-verus` and `verus` targets with the locked `PROVER_TOOLS`
   (`D20`), and `.github/workflows/verus.yml`.
6. Run the seeded-fault controls (an off-by-one in the ring wrap, and swapped
   pipes) and revert them.

### `EP-M2` protected inputs and request validation

Assigned: `INV-bind-exact`, `INV-bind-witness`, `INV-limits-lower-only`,
`INV-secret-silent`, `L-bind-*`.

Extend [#257]'s `CommandSpec` with protected-input declarations (a name and a
delivery mode). Add `ProtectedInputChannel` (a map), `CommandRequest`
(`CommandRequest::new(&spec)` with `with_inputs` and `with_cancellation`), and
`CommandRequest::validate`. Add the binding kernel `binding_kernel::bind_keys`
between `MIRROR` markers, with `verus/protected_binding.rs`, the exhaustive
enumeration tests, the redaction property test, and the snapshots. Migrate
`CommandRunner::run` to take `&CommandRequest` and update every caller in the
same commit, including `crates/cargo-theorem/src/workspace/cargo_adapter.rs`
and its test doubles. Add no compatibility shim: the crate is pre-1.0 and
internal.

### `EP-M3` provider traits, contexts, and provider validation

Assigned: `REQ-capabilities`, `REQ-separation`, `REQ-capability-declared`,
`REQ-evidence-status`, `REQ-supply-chain`, `INV-capability-honesty`,
`INV-https-only`.

Create the `backend` module with the types and traits in
`Interfaces and dependencies`. Red: `src/backend/provider_validation_tests.rs`,
`install_plan_tests.rs`, and `outcome_tests.rs` with in-test providers. Green:
implement `validate_provider`, `InstallPlan::validate`, and the outcome types.

### `EP-M4` scripted runner, fake provider, contract suite, success scenario

Assigned: `REQ-no-global`, `REQ-one-runner` (doubles), `INV-isolation`,
`INV-runner-parity` (scripted half).

Create `src/test_support/` (`#[cfg(feature = "test-support")]`):
`ScriptedCommandRunner` (expected-command matchers with scripted
`Result<CommandOutput, CommandError>` replies; calls `CommandRequest::validate`
first; records each executed `CommandSpec`; `verify()` returns `Result` listing
unmatched or leftover expectations), `FakeBackend` (all capabilities; discovery
probes `<FAKE_HOME>/bin/fake --version`; preparation emits a toolchain step
when the health report says the toolchain is missing; `parse_run` maps
termination and a simple line protocol on stdout to `TargetOutcome`s; replay
plans and parses a playback command whose artefact is a file under the run
directory), and `FakeBackend::without_replay`.

Red: the feature file and `tests/backend_provider_contract_bdd.rs`,
`tests/runner_contract.rs` (both runners, for every validation case; `D31`), and
`tests/no_global_state.rs`. Green: implement the doubles. The roadmap success
criterion is met when the first scenario passes. Open stacked PR B.

### `EP-M5` supervision changes to `SystemCommandRunner` (moved to roadmap 4.4.2)

This milestone is out of scope for 4.4.1 (`D29`). It is kept here as the
carried-forward scope and the approved supersessions (`D27`, `D28`) for the
roadmap 4.4.2 ExecPlan, which should start from this text.

Assigned: `REQ-one-runner`, `REQ-owned-termination`, `REQ-protected` (delivery),
`REQ-bounded` (pumping), `INV-argv-preserved`, `INV-env-exact`,
`INV-native-status`, `INV-cause-precedence`, `INV-bounded-return`,
`INV-group-reaped`, `INV-no-stray-signal`, `INV-runner-parity` (process half).

Supersessions proposed in this milestone. Each needs an approved ADR-0016
amendment of ADR-0014 or ADR-0015 before its code lands, and each updates the
4.2.1 adapter and its tests in the same change:

- `G3` and `G12`, if maintainer question Q2 approves `D4`: the child
  environment is cleared, programs are absolute, and the 4.2.1 adapter supplies
  `PATH`, `HOME`, and Rustup variables from its injected environment.
- `G6`, if maintainer question Q3 approves `D5`: timeouts and cancellations
  return `Termination` data with native status. `map_command_error` and
  `check_exit` in `cargo_adapter.rs` move the `cargo.timed_out` mapping to the
  new shape.
- `G7` and `G8` are strengthened rather than weakened: the owned process
  group, `SIGTERM`, grace, then `SIGKILL`; non-reaping waits (`D14`); and the
  single-thread poll loop that abandons pipes at the run bound (`D13`). The run
  bound and the `StreamsHeldOpen` wording are restated in ADR-0016, and
  `wait-timeout` is removed.

Guarantees not listed here (`G1`, `G2`, `G4`, `G5`, `G9`, `G10`, `G11`, `G13`
as migrated in `EP-M2`) stay unchanged. #257's `system_tests.rs` cases stay
green, except those whose guarantee an approved supersession changes. Each such
case is updated in the same commit and named in the commit message.

Amend ADR-0015's guarantee (`D25`) and restructure [#257]'s `src/system.rs` and
`src/stream.rs` into `src/process/` (`#[cfg(unix)]`): `mod.rs`
(`SystemCommandRunner`, `impl CommandRunner`), `spawn.rs` (`env_clear`, `envs`,
`current_dir`, `process_group(0)`, piped stdout and stderr, piped or null
stdin; non-blocking pipe ends), `guard.rs` (owns `Child` and group identifier;
kills and reaps on drop), `supervise.rs` (the `D13` poll loop; reads 64 KiB
chunks into each `CaptureAccount`; writes the protected input; records pipe
errors on the stream), `decide.rs` (pure `next_action`), and `signal.rs`
(`kill_process_group` with `TERM`, `CONT`, and `KILL`, mapping `ESRCH` to
"gone"; `waitid` with `NOWAIT`). Add `src/test_support/fake_tool.rs` and the
`src/bin/fake_tool.rs` shim (`[[bin]] name = "theoremc-runner-fake-tool"`,
`required-features = ["test-support"]`) with modes `echo-context`,
`exit <code>`, `signal <name>`, `sleep <ms>`, `ready-then-sleep <file> <ms>`,
`flood <stream> <bytes>`, `spawn-lingering-grandchild <pid-file>`,
`read-stdin`, and `touch-marker <path>`. Every sleeping mode exits after at
most 30 s and when its parent process changes.

Red: `tests/process_runner.rs` with submodules under `tests/process_runner/`,
and the process half of `tests/runner_contract.rs`; declare both test targets
with `required-features = ["test-support"]`; add the `process-runner` nextest
group (`max-threads = 2`, filter
`binary(=process_runner) | binary(=runner_contract)`). Green: implement the
adapter. Refactor until every function is within the Clippy thresholds. Roadmap
4.4.2 opens its own pull request.

### `EP-H1` handoff: JSON stream-isolation regression test (lands with 4.2.4)

Assigned: `REQ-json-isolation`, `INV-json-isolation`, `D23`. This plan owns the
test, but it is committed in the integration pull request of roadmap 4.2.4 (or
4.2.3, if that lands first), because that is the first change in which a
command runs a child through the production runner behind the 4.1.4 JSON
emitter. It was reconciled against `main` at `5367a19` and [#260] at `dd7a304`.

Test file: `crates/cargo-theorem/tests/subprocess_output_isolation.rs`. It runs
the `cargo-theorem` binary (`CARGO_BIN_EXE_cargo-theorem`) with a cleared
environment, as `crates/cargo-theorem/tests/entry_points/process.rs` does. Only
the variables the command needs are set, plus `CARGO=<stub path>`. The adapter
reads `CARGO` through the injected environment (`CargoProgram::from_env`), so
the real `cargo metadata` call site runs the stub through `SystemCommandRunner`.

Fixture. A temporary workspace holds a real root `Cargo.toml` and one real
member manifest, so the pre-spawn manifest checks in `cargo_adapter.rs` pass.
The stub is a test-only `/bin/sh` script (the convention of
`crates/theoremc-runner/src/system_tests.rs`). On the success path it prints
`crates/cargo-theorem/tests/data/metadata/virtual_workspace.json`, rewritten at
test time:

- `workspace_root`, `target_directory`, and every `manifest_path` point at the
  temporary workspace;
- the top-level `"metadata": null` becomes
  `"metadata": {"theoremc_test_marker": "THEOREMC-CHILD-STDOUT-<nonce>"}`.

`cargo_metadata` 0.23.1 parses with `serde_json::from_str` and keeps that
object as `workspace_metadata`, which the snapshot translation ignores. The
document therefore stays valid parser input, and nothing follows it. Before
exiting, the stub writes `THEOREMC-CHILD-STDERR-<nonce>` to stderr. On the
failure path it writes both markers and exits 101. The nonce is generated per
test.

Assertions on the complete raw byte streams of the `cargo-theorem` process:

1. Success (`check` in JSON mode): exit code 0; stdout holds exactly one JSON
   document (a `serde_json::StreamDeserializer` yields one value, then end of
   input, with only trailing whitespace allowed), and it is the 4.1.4 success
   envelope (`schema_version`, `kind`, `command`, `status`, `result`); stderr
   is empty; neither marker occurs in stdout or stderr.
2. Failure: the `project_state` exit class (4) that `workspace.metadata_failed`
   maps to in `crates/cargo-theorem/src/diagnostic.rs`; stdout is empty; stderr
   holds exactly one JSON document, the 4.1.4 diagnostic envelope; the stdout
   marker occurs nowhere. The stderr marker is handled as maintainer question
   Q1 decides. The default is (a): it may appear only as the decoded value of
   `error.arguments.stderr_excerpt`, and the raw transcript with that one
   field's value removed contains neither marker.
3. Capture side: an in-process companion test in the same file drives
   `workspace::resolve_selection` with a `MapEnv` carrying `CARGO`, and with
   `SystemCommandRunner` wrapped in a recording runner that keeps each returned
   `CommandOutput`. It asserts that the stdout marker is only in
   `stdout.bytes`, the stderr marker only in `stderr.bytes`, and each
   `bytes_seen` equals the stub's output length.

Non-vacuity:

- A control in the same file runs the stub directly and asserts both markers
  appear on its own streams, so a silent stub cannot make the test pass.
- A seeded fault that gives the child the parent's stderr (`Stdio::inherit()`
  in a test-only runner wrapper) must fail assertion 1.

Dependencies on [#260]: the envelope field names, the single-document rule, and
the stream assignment come from #260's Purpose section. Its planned type names
are not used, because #260 must first reconcile with the merged `diagnostic.rs`
(maintainer question Q5).

Roadmap record (already in this plan's branch): 4.2.4 carries this test, and
4.1.4 points to it.

### `EP-M6` documentation, ADR, and roadmap closure

Assigned: `GAP-illustrative-api`.

1. Write
   `docs/adrs/adr-0014-backend-provider-contract-and-command-runner-port.md`
   recording `D2` to `D25` (with `D1` superseded by `D21`), the Verus decision,
   the sans-I/O alternative, the in-memory capture to file-sink path, the
   `SIGINT` responsibility of the composition root, the parent-death residual
   risk, and the crate's unstable pre-1.0 status.
2. Rewrite cargo-theorem-cli-design.md §12.1 to describe the delivered
   traits, contexts, `CommandRequest`, `Termination`, bookend capture, run
   bound, environment policy, protected-input binding semantics, and the proof
   obligations that shaped them, citing ADR-0016.
3. Update `docs/developers-guide.md` §3.8 with the `theoremc-runner`
   component architecture and reuse policy, the Verus proof inventory and
   mirror rule, `make install-verus` and `make verus`, the `process-runner`
   nextest group, and the fake-tool shim pattern; correct the `rstest-bdd`
   version.
4. Update `docs/repository-layout.md` (the runner's capture kernel, `verus/`,
   `tools/verus/`) and `docs/contents.md` (ADR-0016).
5. Leave `docs/users-guide.md` and `docs/cargo-theorem-cli-users-guide.md`
   unchanged, because no user-facing behaviour changes; record that in
   `Outcomes & retrospective`.
6. Tick roadmap 4.4.1 only after every acceptance item passes.

Stale-claim search, excluding completed ExecPlans:

```bash
rg -n 'illustrative rather than a frozen|CommandRunner|theoremc-runner' docs \
  --glob '!docs/execplans/*'
```

## Milestones and plateaus

- `EP-M0`: probe results recorded; pins, ignore entry, and targets kept, or
  the plan blocked. Recovery: delete scratch under `/tmp`. Compatibility: none.
- `EP-M1`: bookend capture delivered through the existing adapter and
  proved. Acceptance: the three gates, `make verus`, and [#257]'s runner and
  `cargo-theorem` tests unchanged and green. Recovery: revert the milestone
  commits. Compatibility: none (an additive variant and field on a
  `#[non_exhaustive]` enum and struct). End of PR A.
- `EP-M2`: binding kernel proved; requests validated; every runner caller
  migrated in the same change. Acceptance: the three gates plus `make verus`;
  the forbidden-construct search below prints nothing. Recovery: revert.
  Compatibility: none.
- `EP-H1`: committed with 4.2.4 (or 4.2.3); acceptance is that pull
  request's gates with the new test passing and its seeded fault rejected.
- `EP-M3`: traits, contexts, and validation tested with in-test providers.
  Acceptance: the three gates. Compatibility: none.
- `EP-M4`: roadmap success criterion met. Acceptance: the three gates and the
  BDD scenarios. Compatibility: none. End of PR B.
- `EP-M5`: not delivered by 4.4.1 (`D29`); see roadmap 4.4.2.
- `EP-M6`: documents reconciled; roadmap ticked. Acceptance: `make fmt`,
  `make markdownlint`, `make nixie`, `make spelling`, the three gates, and
  `make verus`. Compatibility: none. End of PR C.

At each boundary record: requirements satisfied, design still followed,
upstream assumptions valid, no unapproved interface or dependency, no trust
boundary or persisted-format change, and trace links current.

## Concrete steps

Working directory: the repository root. Use `set -o pipefail` and log each
gate; run gates sequentially, delegating full runs to the `scrutineer` agent:

```bash
set -o pipefail
BR=$(git branch --show-current)
make fmt 2>&1 | tee /tmp/fmt-theoremc-$BR.out
make check-fmt 2>&1 | tee /tmp/check-fmt-theoremc-$BR.out
make lint 2>&1 | tee /tmp/lint-theoremc-$BR.out
make test 2>&1 | tee /tmp/test-theoremc-$BR.out
make markdownlint 2>&1 | tee /tmp/markdownlint-theoremc-$BR.out
make nixie 2>&1 | tee /tmp/nixie-theoremc-$BR.out
make spelling 2>&1 | tee /tmp/spelling-theoremc-$BR.out
make verus 2>&1 | tee /tmp/verus-theoremc-$BR.out
```

`make verus` applies from `EP-M1`. Forbidden-construct search for proofs:

```bash
rg -n '\b(assume|admit)\s*\(|external_body' verus/
```

Focused commands:

```plaintext
Red:   cargo nextest run -p theoremc-runner --all-features <filter>  -> compile error or failing assertion
Green: cargo nextest run -p theoremc-runner --all-features <filter>  -> selected tests pass
Proof: make verus                                                    -> "verification results:: N verified, 0 errors"
```

Planned Makefile changes (recipes use tabs):

```makefile
override PROVER_TOOLS_SOURCE := git+https://github.com/leynos/rust-prover-tools@$(PROVER_TOOLS_REF)
ifeq ($(origin PROVER_TOOLS_CONTRACT_TEST),command line)
else
override PROVER_TOOLS := $(UV) tool run --python 3.14 --from $(PROVER_TOOLS_SOURCE) prover-tools
endif
VERUS_PROOF_FILE ?= verus/runner_contract.rs
VERUS_FLAGS ?=

install-verus: ## Install the pinned Verus release
	$(PROVER_TOOLS) verus install --repo-root .

verus: ## Verify the runner kernels with Verus
	$(PROVER_TOOLS) verus run --repo-root . --proof-file "$(VERUS_PROOF_FILE)" $(VERUS_FLAGS)
```

`make verus` stays out of `make all`, `make test`, and `make lint`, like
`make kani`. Stacked pull requests use the `github-stacks` skill. Commit after
each milestone, gated as above, using the repository's commit-message format
and attribution line.

## Validation and acceptance

- `cargo nextest run -p theoremc-runner --all-features` passes; the scenario
  "A fake provider exercises every capability without process-global state"
  fails before `EP-M4` and passes after.
- `make verus` reports every lemma verified with zero errors; the
  forbidden-construct search prints nothing; `verus_mirror` fails if a marked
  production body is edited without its mirror (checked once by a temporary
  edit, then reverted).
- Forced cancellation: the `SIGTERM`-ignoring fake tool, cancelled after its
  readiness file appears, with 2 s grace, yields `StopCause::Cancelled`,
  `Escalation::Forced`, and `NativeStatus::Signalled { signal: 9 }` within 10
  s; its grandchild is gone.
- Drain: a leader that exits 0 while a grandchild holds stdout open, with
  1 s drain, yields `StopCause::Completed`, `NativeStatus::Exited { code: 0 }`,
  and `DrainOutcome::DescendantsTerminated` within 6 s.
- Flood: `flood stdout 20000000` with run defaults yields
  `bytes_seen = 20000000`, `bytes_retained = 16777216`,
  `limit_bytes = 16777216`, `truncated = true`, and retained bytes equal to the
  first 4 MiB and last 12 MiB of the generated stream.
- Binding: a missing protected input yields
  `CommandError::ProtectedInput(BindingFault::Missing { name: "token" })` from
  both runners, and the marker file is absent.
- `make check-fmt`, `make lint`, `make test`, `make markdownlint`,
  `make nixie`, and `make spelling` pass.

Quality criteria: tests as above; verification obligations discharged as in
`Methods per obligation`; no Clippy, rustdoc, or Whitaker findings; no
performance target beyond the run bound; security review through the
`INV-secret-silent`, `INV-https-only`, and `INV-no-stray-signal` evidence.

## Idempotence and recovery

Each milestone is one or more commits that can be reverted alone; the stack can
be rebased with `gh stack`. `make install-verus` reuses an existing
installation. Process tests create files only under `tempfile` directories, and
fake tools exit on their own within 30 s. Seeded faults and the tripwire check
are temporary edits: revert them with `git restore <file>` and delete any
`proptest-regressions` file they create.

## Artefacts and notes

Reconnaissance (2026-11-16, revision `4c059669`): the Verus release query,
`Cargo.lock` survey, `rust-prover-tools` behaviour summary, and the expert
panel's findings are reflected above. Probe transcripts and red, green, and
seeded-fault evidence are added here during implementation.

## Interfaces and dependencies

Existing package `crates/theoremc-runner` (from [#257]; `D21`). The items below
are additions to it; where a signature below differs from [#257]'s (for example
`CommandRunner::run` taking `&CommandRequest` instead of `&CommandSpec`),
`EP-M2` migrates every caller in one change. Package facts: edition 2024,
`rust-version = "1.89"`, `[lints] workspace = true`,
`features = { test-support = [] }`, published with its siblings and documented
as unstable.

Dependencies (caret requirements):

- `thiserror` (workspace), `camino = "1.2.2"`, `serde` (workspace) for
  `CommandProvenance` and descriptor serialization.
- Unix-only `rustix` under `[target.'cfg(unix)'.dependencies]` as
  `rustix = { version = "1.1.5", features = ["process", "event", "pipe"] }`,
  adjusted to the exact feature set `EP-M0` confirms.
- Dev: `rstest = "0.28.0"`, `rstest-bdd = "0.6.0"`,
  `rstest-bdd-macros = "0.6.0"`, `googletest = "0.14.3"`,
  `pretty_assertions = "1.4.1"`, `proptest = "1.11.0"`, `insta = "1.47.2"`,
  `serde_json` (workspace), `tempfile = "3.27.0"`,
  `cap-std = { version = "4.0.2", features = ["fs_utf8"] }`.

Module layout (each file under 400 lines):

```plaintext
crates/theoremc-runner/src/
  lib.rs
  command/{mod, spec, environment, protected, binding_kernel, capture_kernel,
           limits, request, output, cancel, runner, error, provenance}.rs
  backend/{mod, identity, descriptor, context, request, release, install,
           health, outcome, lifecycle, execution, replay, provider, error}.rs
  process/{mod, spawn, guard, supervise, decide, signal}.rs
  test_support/{mod, scripted_runner, fake_backend, fake_tool}.rs
  bin/fake_tool.rs
```

Where a sketch below differs from `main` (for example, `CommandSpec` field
types, or `CapturedStream::tail` returning a slice on `main`'s extended type),
`Reconciliation against the merged 4.2.1 runner` governs. Signatures that must
exist at the end. Names and inputs are normative; private fields may grow if
recorded in `Decision log`.

```rust
pub trait CommandRunner: Send + Sync {
    fn run(&self, request: &CommandRequest<'_>) -> Result<CommandOutput, CommandError>;
}

/// Built with `CommandRequest::new(&spec)` and `with_inputs`, `with_limits`,
/// `with_cancellation`; later tasks add sink and spawn-observer setters.
pub struct CommandRequest<'a> { /* spec, inputs, limits, cancellation */ }
impl CommandRequest<'_> {
    pub fn validate(&self) -> Result<BoundRequest<'_>, CommandError>;
}

pub struct CommandSpec {
    program: ProgramPath,                       // absolute, UTF-8
    argv: Vec<PublicArgument>,                  // UTF-8, public only
    working_directory: Utf8PathBuf,             // absolute
    environment: CommandEnvironment,            // the child's whole environment
    protected_inputs: Vec<ProtectedInputDeclaration>, // name + DeliveryMode
}

pub struct Termination {
    pub cause: StopCause,         // Completed | TimedOut | Cancelled
    pub status: NativeStatus,     // Exited { code } | Signalled { signal }
    pub escalation: Escalation,   // None | Graceful | Forced
}

pub struct CommandOutput {
    pub termination: Termination,
    pub stdout: CapturedStream,
    pub stderr: CapturedStream,
    pub elapsed: Duration,
    pub delivery: DeliveryOutcome, // NotRequested | Written | Incomplete { kind } | Abandoned
    pub drain: DrainOutcome,       // Clean | DescendantsTerminated | PipesAbandoned
}

impl CapturedStream {
    pub fn bytes_seen(&self) -> u64;
    pub fn bytes_retained(&self) -> u64;
    pub fn limit_bytes(&self) -> u64;
    pub fn is_truncated(&self) -> bool;
    pub fn head(&self) -> &[u8];
    pub fn tail(&self) -> Vec<u8>;
    pub fn read_error(&self) -> Option<io::ErrorKind>;
}

pub trait BackendProvider: Send + Sync {
    fn descriptor(&self) -> &BackendDescriptor;
    fn lifecycle(&self) -> &dyn BackendLifecycle;
    fn execution(&self) -> Option<&dyn BackendExecution>;
    fn replay(&self) -> Option<&dyn BackendReplay>;
    fn capabilities(&self) -> CapabilitySet; // provided: declared + derived
}

pub trait BackendLifecycle: Send + Sync {
    fn discover(&self, probe: &ProbeContext<'_>, request: &DiscoveryRequest)
        -> Result<Installation, BackendError>;
    fn resolve(&self, request: &VersionRequest) -> Result<ResolvedRelease, BackendError>;
    fn plan_install(&self, request: &InstallRequest<'_>) -> Result<InstallPlan, BackendError>;
    fn check(&self, probe: &ProbeContext<'_>, installation: &Installation)
        -> Result<HealthReport, BackendError>;
    fn plan_preparation(&self, request: &PreparationRequest<'_>)
        -> Result<InstallPlan, BackendError>;
}

pub trait BackendExecution: Send + Sync {
    fn plan_run(&self, planning: &PlanningContext<'_>, installation: &Installation,
        request: &BackendRunRequest) -> Result<RunPlan, BackendError>;
    fn parse_run(&self, request: &BackendRunRequest, output: &CommandOutput)
        -> Result<BackendRunResult, BackendError>;
}

pub trait BackendReplay: Send + Sync {
    fn plan_replay(&self, planning: &PlanningContext<'_>, installation: &Installation,
        request: &ReplayRequest) -> Result<RunPlan, BackendError>;
    fn parse_replay(&self, request: &ReplayRequest, output: &CommandOutput)
        -> Result<ReplayResult, BackendError>;
}

pub fn validate_provider(provider: &dyn BackendProvider) -> Result<(), ProviderContractError>;
```

Supporting shapes (sketches; field names are normative, visibility is private
unless shown):

```rust
pub struct PlanningContext<'a> {
    environment: &'a EnvironmentSnapshot,
    host: HostTarget,
    workspace_root: &'a Utf8Path,
    sources: &'a ReleaseSourcePolicy,
}
// Holds &PlanningContext, &dyn CommandRunner, &CancellationSignal, and probe
// ExecutionLimits (default 30 s timeout, 64 KiB capture).
pub struct ProbeContext<'a> { /* ... */ }

// The typed Kani command override and Verus configured binary (§§12.4-12.5).
pub struct DiscoveryRequest {
    configured_program: Option<ProgramPath>,
    managed_root: Option<Utf8PathBuf>,
}

// Exact versions only; "latest" is a future ReleaseIndex port (4.4.3).
pub struct VersionRequest { version: BackendVersion, checksums: ChecksumPins }

pub struct ResolvedRelease {
    backend: BackendId,
    version: BackendVersion,
    artefacts: BTreeMap<HostTarget, ReleaseArtefact>,
    required_toolchain: Option<ToolchainName>,
}
pub struct ReleaseArtefact { source: ReleaseSource, sha256: Sha256Digest }
pub enum ReleaseSource {
    Https(HttpsUrl),
    LocalArchive(Utf8PathBuf),
    CargoCrate { name: CrateName, version: BackendVersion },
}

pub struct InstallRequest<'a> {
    release: &'a ResolvedRelease,
    planning: &'a PlanningContext<'a>,
    staging_root: &'a Utf8Path,
}
pub struct PreparationRequest<'a> {
    installation: &'a Installation,
    health: &'a HealthReport,
    planning: &'a PlanningContext<'a>,
    policy: PreparationPolicy,
}

// Step paths are relative to the staging root.
pub struct InstallPlan(Vec<InstallStep>);
impl InstallPlan {
    pub fn validate(&self, sources: &ReleaseSourcePolicy) -> Result<(), BackendError>;
}
pub enum InstallStep {
    Download { artefact: ReleaseArtefact, limits: DownloadLimits },
    Extract { archive: Utf8PathBuf, destination: Utf8PathBuf },
    Normalize { expected_root: Utf8PathBuf },
    Command(CommandSpec),
}
pub struct DownloadLimits { max_bytes: u64, connect_timeout: Duration, total_timeout: Duration }

pub struct HealthReport {
    probes: Vec<HealthProbe>,
    required_toolchain: Option<RequiredToolchain>, // { name, present }
    status: HealthStatus,
}

pub struct BackendRunRequest {
    target: RunTarget,
    arguments: Vec<BackendArgument>,
    limits: ExecutionLimits,
}
pub enum RunTarget { Suite { harnesses: Vec<HarnessName> }, ProofFile(Utf8PathBuf) }
pub enum BackendArgument {
    Public { name: ArgumentName, value: PublicArgument },
    ProtectedSecret { name: ProtectedInputName, input_ref: ProtectedInputRef },
}
pub struct RunPlan { command: CommandSpec, artefacts: Vec<ExpectedArtefact> }

pub struct BackendRunResult { outcomes: Vec<TargetOutcome>, partial: bool }
pub struct TargetOutcome {
    native_target: NativeTarget,
    status: ProofStatus,
    reason: Option<StatusReason>,
}
// ADR-0007 terminal statuses.
pub enum ProofStatus { Proved, Falsified, Unreachable, Undetermined, Unsupported, ExecutionError }
pub enum StatusReason { ResourceExhaustion, TimedOut, Cancelled, OutputTruncated }

// thiserror; large payloads boxed; closed reason enums; truncation is a
// partial result, never an error.
pub enum BackendError {
    Unsupported { capability: Capability },
    NotInstalled { reason: NotInstalledReason },
    InvalidRequest { reason: InvalidRequestReason },
    UnsupportedHost { host: HostTarget },
    Interrupted { cause: StopCause },
    UnexpectedOutput { reason: OutputReason },
    Command(Box<CommandError>),
}
impl BackendError {
    pub fn code(&self) -> BackendErrorCode; // stable dotted strings, e.g. backend.not_installed
}

// Faults carry the public ProtectedInputName, never the reference. Error text
// names programs by file name only, never argument or environment values.
pub enum CommandError {
    InvalidRequest { reason: InvalidRequestReason },
    ProtectedInput(BindingFault),
    UnsupportedDelivery { name: ProtectedInputName },
    CancelledBeforeStart,
    Spawn { kind: io::ErrorKind, raw_os_error: Option<i32> },
    Signal { kind: io::ErrorKind },
    Reap { kind: io::ErrorKind },
}
```

Reuse policy (copied into the developers' guide): `theoremc-runner` owns every
backend process start. Providers depend on the `backend` and `command` modules
and never import `process` or `std::process`. The composition root (the
`cargo-theorem` binary, from 4.4.3) builds `SystemCommandRunner`,
`EnvironmentSnapshot`, `ReleaseSourcePolicy::https_only()`, and the provider
set once, maps `SIGINT` and `SIGTERM` to the shared `CancellationSignal`, and
passes references down. Other crates use `test_support` doubles only from tests
and obtain fake executables through their own `fake_tool` shim. A second
process-spawning abstraction in production code anywhere in the workspace
violates this design.

## Revision note

- 2026-11-16: initial draft from reconnaissance.
- 2026-11-16: applied the expert panel review (structure and contracts,
  failure modes and cost, alternatives and viability). Main changes: planning
  and probe contexts; a preparation step and richer install steps; finer,
  partly derived capabilities with the registry deferred to 4.4.2; per-target
  outcomes using ADR-0007 statuses and replay parsing; a `Termination` that
  preserves native status; a single-thread, non-reaping supervision loop (`D13`,
  `D14`); the textual mirror tripwire and shared kernel representations (`D16`,
  `D17`, the review's two blocking conditions); the shared request validation
  and runner-contract suite; the Verus on-ramp (`D20`); UTF-8 arguments and
  name-only environment provenance; injected release-source policy; three
  stacked pull requests. Budgets rose before approval (code 4,600 to 5,600;
  configuration 250 to 300; documentation 900 to 1,050; files 70 to 90).
  Milestone order is unchanged except that the registry left `EP-M3`.
- 2026-12-01: amended at the user's direction after finding that
  [#257] (4.2.1) already introduces `theoremc-runner`. The plan now extends
  that crate (`D21`); makes the subprocess-output contract (bookend capture,
  its proof, and a real-child test through `SystemCommandRunner`) the first
  slice (`D22`, `EP-M1`); defers supervision changes to an explicit ADR-0015
  amendment (`D25`); hands the 4.1.4 JSON stream-isolation regression test to
  4.2.4's integration pull request with a full specification (`D23`, `EP-H1`);
  and renumbers this plan's ADR to ADR-0017, with [#260] on ADR-0016 (`D24`).
  `EP-M1` and `EP-M2` changed content; budgets are unchanged until they are
  re-estimated against [#257]'s merged crate.

- 2026-12-01: reconciled against `main` at `5367a19` (the [#257] merge) and
  [#260] at `dd7a304`, after rebasing onto `main`. The changes:
  - a requirement-status table and inherited guarantees `G1` to `G13`, which
    every milestone preserves unless an approved ADR-0016 supersession
    applies;
  - the exact caller-migration list;
  - an interface and module-layout reconciliation that keeps #257's types and
    flat modules;
  - re-estimated budgets calibrated on 4.2.1's measured overrun, now per pull
    request;
  - an `EP-H1` fixture that keeps the stub's stdout valid `cargo_metadata`
    input, using the injected `CARGO` seam;
  - `EP-M5` supersessions made explicit and gated;
  - the maintainer's ADR-0016 assignment recorded in `D24`;
  - maintainer questions Q1 to Q5.

  Milestone order is unchanged.

- 2026-12-01: recorded the maintainer's answers to Q1 to Q5 (`D26` to
  `D30`), the "lowest pull-request number wins" ADR allocation rule (`D24`),
  and the consequence for protected-input delivery (`D31`). The supervision
  work leaves 4.4.1 and becomes roadmap 4.4.2: it was inserted by `mapsplice`
  semantics, later 4.4 tasks were renumbered, and `backend run` (now 4.4.6)
  requires it. Task references in this plan's body were shifted to the new
  numbering. 4.4.1 no longer supersedes any inherited guarantee. Budgets fell
  to about 7,950 code lines, with PR C reduced to documentation.

[#257]: https://github.com/leynos/theoremc/pull/257
[#260]: https://github.com/leynos/theoremc/pull/260
[#280]: https://github.com/leynos/theoremc/pull/280
[#281]: https://github.com/leynos/theoremc/pull/281
[#285]: https://github.com/leynos/theoremc/pull/285
