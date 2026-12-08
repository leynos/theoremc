# 4.4.1 Define a backend provider contract and injected command runner

This ExecPlan (execution plan) is a living document. The sections `Constraints`,
`Tolerances`, `Risks`, `Progress`, `Surprises & discoveries`, `Decision log`,
`Outcomes & retrospective`, `Conformance basis`, and `Verification plan` must
be kept up to date as work proceeds.

Status: APPROVED (2026-12-02; approval-readiness pass complete; reconciled
against `main` at `5367a19`)

Branch: `4-4-1-backend-provider-contract`

Roadmap item: `4.4.1` in `docs/roadmap.md`.

## Purpose / big picture

Theoremc will install, check, and run proof backends (Kani today, Verus next)
through `cargo theorem backend ...` and `cargo theorem run`. Roadmap task 4.2.1
(pull request [#257], merged as `5367a19`) created `crates/theoremc-runner`:
one bounded command runner, `SystemCommandRunner`, which the `cargo metadata`
adapter already uses. Nothing yet describes a proof backend, and the runner
cannot yet carry protected inputs or retain both ends of a long backend log.

This task, 4.4.1, adds the contract that every later backend task plugs into,
on top of that runner, without changing any behaviour the runner already
guarantees. When it is complete:

1. Backend output capture is bounded at both ends. A new
   `OverflowPolicy::Bookend` keeps the first and last bytes of each stream,
   with separate stdout and stderr captures that record `bytes_seen`,
   `bytes_retained`, `limit_bytes`, `truncated`, and where the head ends. One
   capture-accounting kernel, proved with Verus, serves all three overflow
   policies.
2. Commands can declare protected (secret) inputs. A request binds each
   declaration to exactly one value in a protected-input channel, and rejects
   missing, extra, duplicate, or unsupported references before any process is
   created. The binding kernel is proved with Verus. The production runner
   still delivers nothing to a child: it refuses an otherwise valid request
   that declares a protected input, with a distinct error, until roadmap 4.4.2
   adds stdin delivery.
3. `CommandRunner::run` takes a `CommandRequest` (the spec, an optional
   protected-input channel, and an optional cancellation signal), and every
   existing caller is migrated in the same change, as ADR-0014 anticipated.
   Both runners refuse a request whose cancellation signal is already raised.
   Cancelling a running child is roadmap 4.4.2.
4. A backend provider contract: traits through which a backend describes its
   capabilities, discovers an installation, resolves a release, plans
   installation and post-install preparation, checks its health, plans runs and
   replays as argument vectors, and parses their output into per-target proof
   outcomes that use ADR-0007's statuses.
5. Test doubles behind a `test-support` feature: `ScriptedCommandRunner`, which
   applies the same request validation as the production runner, and
   `FakeBackend`, which exercises every capability through it without reading
   any process-global state.

A later caller (roadmap 4.4.3 onwards) will write:

```rust,ignore
let probe = ProbeContext::new(&planning, &runner);
let installation = provider.lifecycle().discover(&probe, &DiscoveryRequest::default())?;
let health = provider.lifecycle().check(&probe, &installation)?;
let execution = provider.execution().ok_or(BackendError::unsupported(Capability::ProofFileExecution))?;
let plan = execution.plan_run(&planning, &installation, &run_request)?;
validate_run_plan(&plan)?;
let result = match runner.run(&CommandRequest::new(&plan.command)) {
    Ok(output) => execution.parse_run(&run_request, &output)?,
    Err(error) => interpret_runner_failure(&run_request, &error)?,
};
```

Observable success for 4.4.1:

- `cargo nextest run -p theoremc-runner --all-features` passes. It includes the
  behavioural scenario "A fake provider exercises every capability without
  process-global state", the runner-contract suite run against both runners,
  and a real child, run through `SystemCommandRunner`, whose stdout and stderr
  markers come back in the right captures with exact truncation metadata.
- `make verus` verifies the capture-accounting and binding kernels with no
  `assume`, `admit`, or trusted body, and `verus_mirror` fails in `make test`
  if a production kernel drifts from its mirror.
- Every existing runner and `cargo-theorem` test from 4.2.1 passes unchanged,
  apart from the mechanical `CommandRequest` migration of test doubles, so
  guarantees `G1` to `G13` (see `Context and orientation`) hold.
- `make check-fmt`, `make lint`, `make test`, `make markdownlint`,
  `make nixie`, and `make spelling` pass.

No user-visible command changes. `cargo theorem` gains no subcommand (backend
commands arrive in 4.4.3), so the users' guides need no behavioural update.

The application-facing proof of roadmap 4.1.4's promise that subprocess output
cannot leak beside a JSON document needs a command that runs a child behind the
JSON emitter. No such command exists until roadmap 4.2.4. This plan therefore
specifies that regression test (`EP-H1`) and records the handoff in the
roadmap; its passing is 4.2.4's acceptance, not 4.4.1's.

## Scope

Delivered by 4.4.1, which also defines what completes it:

- `EP-M0`: feasibility probes for the Verus toolchain and the shared CI action.
- `EP-M1`: bookend capture, the capture-accounting kernel and its Verus proof,
  the Verus on-ramp, and the real-child stream test.
- `EP-M2`: protected-input declarations, the channel, the binding kernel and
  its Verus proof, cancellation signal type, `CommandRequest` and its
  validation, the interim refusal of delivery in `SystemCommandRunner`, and
  migration of every runner caller.
- `EP-M3`: the provider traits, contexts, descriptors, request and outcome
  types, `validate_provider`, `validate_run_plan`, `InstallPlan::validate`, and
  `interpret_runner_failure`.
- `EP-M4`: `ScriptedCommandRunner`, `FakeBackend`, the runner-contract suite
  over both runners, the argument-vector property test, the no-global-state
  fitness test, and the behavioural success scenario.
- `EP-M6`: ADR-0017, design §12.1, the developers' guide, the repository layout
  and contents, the `EP-H1` re-check against [#260], and the roadmap tick.

Carried forward to roadmap 4.4.2 (approved by the maintainer, specified in
`Carried forward to roadmap 4.4.2`, not acceptance criteria of 4.4.1):
process-group ownership, cancellation of running children, non-reaping
supervision, the single-thread poll loop, stdin delivery of protected inputs,
timeouts and cancellations as data, a cleared child environment with absolute
programs, the fake-tool executable, and removal of `wait-timeout`.

Handed off to roadmap 4.2.4: committing and passing the JSON stream-isolation
regression test specified in `EP-H1`.

Out of scope for every 4.4 task named above: `theoremc.toml` intent,
`theoremc.lock`, the backend cache, `BackendRegistry`, and `backend` commands
(4.4.3); Kani and Verus providers (4.4.4, 4.4.5); `backend run` (4.4.6); run
records and file-backed sinks (6.x); metrics (4.5.4).

## Constraints

- Implementation begins only after the user explicitly approves this plan.
- Guarantees `G1` to `G13` of the merged 4.2.1 runner hold at every commit of
  4.4.1. The only interface change to existing items is the
  `CommandRunner::run` signature migration (`G13`), with every caller updated
  in the same commit and no compatibility shim. ADR-0014 anticipated it.
- `crates/theoremc-runner` must not depend on `cargo-theorem`, Clap,
  `ortho_config`, `cargo-orthohelp`, or terminal rendering (design §5; ADR-0014
  "Placement").
- No code in `crates/theoremc-runner/src` reads or mutates the process
  environment, reads or changes the current directory, or holds `static mut`,
  `thread_local!`, `OnceLock`, or `LazyLock` state. Providers and fakes receive
  environment values only through an injected `EnvironmentSnapshot`. The child
  process still inherits its parent's environment (`G3`) until roadmap 4.4.2.
- `std::process::Command` is constructed only in
  `crates/theoremc-runner/src/system.rs` (true on `main`). Code under
  `src/backend/` and `src/test_support/` never names `std::process` or
  `crate::system`. `output.rs` keeps its existing use of
  `std::process::ExitStatus`.
- Commands are argument vectors. No new API accepts a whole command line as one
  string, and production code never invokes a shell. Tests may use `/bin/sh`
  scripts as test children, as [#257]'s `system_tests.rs` does.
- Protected values never appear in a command's argv or environment, in the
  `Debug` or `Display` rendering of any type this crate defines, in error text,
  in the `process.run` span, or in snapshots. The runner cannot stop a child
  from echoing an input it received into its own output; see
  `INV-secret-silent` and `AXIOM-child-echo`.
- Providers plan commands with absolute UTF-8 program paths and UTF-8
  arguments, and their limits do not exceed `MAX_RETAINED_BYTES` (`D32`). The
  runner itself keeps accepting bare program names and `OsString` arguments
  (`G12`, `G1`).
- `unsafe_code` stays forbidden. Platform support does not change: types and
  tests that are Unix-only on `main` stay Unix-only, and nothing becomes
  Unix-only.
- Every file stays below 400 lines; `clippy.toml` thresholds apply (four
  arguments, 70 lines, cognitive complexity 9). Every module starts with `//!`;
  every public item has `///` documentation with an example where meaningful;
  lints are silenced only with item-scoped `#[expect(..., reason = ...)]`.
- Verus files contain no `assume`, `admit`, or `#[verifier::external_body]` on
  proved items.
- Completed ExecPlans are not modified. Marking the 4.4.1 checkbox is a
  non-structural roadmap edit; structural roadmap edits use `mapsplice`
  semantics.
- The ADR for this task is ADR-0017 (renumbered on 2026-12-08 because the
  merged OrthoConfig migration took ADR-0016); [#260] must renumber to
  ADR-0018. See `D24` and `D44`.

## Tolerances (exception triggers)

Comparison base: `origin/main` at `5367a198fbb4ee45f9a7326bf71a1ed5c1816114`
(the [#257] merge). Count from the repository root with:

```bash
git diff --numstat 5367a198fbb4ee45f9a7326bf71a1ed5c1816114 -- . \
  ':(exclude)docs/execplans/4-4-1-backend-provider-contract.md'
```

Classify whole files (`D36`):

- Code: `*.rs` files (production, tests, `test_support`, and Verus mirrors),
  `*.feature` files, test data and `insta` snapshots, and the `Makefile`.
- Configuration: `Cargo.toml` files, `Cargo.lock`, `.github/workflows/*.yml`,
  `.config/nextest.toml`, `.gitignore`, `tools/verus/VERSION`, and
  `tools/verus/SHA256SUMS`.
- Documentation: `docs/**/*.md` except this ExecPlan, and
  `tools/verus/README.md`.

Limits are net lines (additions minus deletions), per category, per pull
request and cumulatively. Spare capacity in one category never offsets another.

| Scope                     | Files | Code  | Configuration | Documentation |
| ------------------------- | ----- | ----- | ------------- | ------------- |
| PR A (`EP-M0`, `EP-M1`)   | 22    | 1,800 | 110           | 120           |
| PR B (`EP-M2` to `EP-M4`) | 62    | 6,400 | 40            | 80            |
| PR C (`EP-M6`)            | 10    | 150   | 10            | 700           |
| Cumulative                | 94    | 8,350 | 160           | 900           |

*Table: Tolerances per pull request and in total, in net lines against
`5367a19`.*

Exception (authorized 2026-12-08, `D43`): the cumulative code and file limits
were exceeded. `Outcomes & retrospective` records the measured spend, its
breakdown, and the duplication, reuse, and scope reductions applied before the
exception was granted.

- Interface: only the additions and the `CommandRunner::run` migration in
  `Interfaces and dependencies`, plus the `install-verus` and `verus` Make
  targets. Changes to `cargo-theorem` are limited to the caller migrations
  listed in `Context and orientation`.
- Guarantees: any change to the behaviour that `G1` to `G13` describe stops
  work.
- Dependencies: only those in `Interfaces and dependencies` (`D34`). Anything
  else stops work, for example `rustix`, `serde`, `process-wrap`, `tokio`,
  `mockall`, `mockable`, `nix`, or `signal-hook`.
- Verus: if a kernel proof still fails after five focused attempts, or appears
  to need an `assume`, stop and record the open verification condition. Apply
  the `D17` shape gate first.
- Iterations: if a focused test still fails after five fix attempts, stop.
- Time: if a milestone exceeds one working day of elapsed effort, stop.
- Ambiguity: if the delivered surface must diverge from
  `Interfaces and dependencies` in a way that changes a method's inputs or
  outputs, stop and present options.

Estimate. The work is incremental on [#257]'s runner. Spawning, reaping, the
deadline, pipe draining, `Fail` and `Truncate` retention, `ProcessExit`, and the
`process.run` span already exist. The estimate is calibrated on
`docs/execplans/4-2-1-workspace-and-package-resolution.md`, which budgeted
3,400 net code lines and delivered 9,663 (its `D20`). That overrun came from
rustdoc examples on every public item (about 1,000 lines), exhaustive oracles,
property and behavioural tests (about 4,500 lines), and fixtures and snapshots
(about 1,800 lines). Measured ratios: about 2.5 test lines per production line,
plus about 25 lines of example per public item.

- `EP-M1`: production about 300 lines (`capture.rs`, additions to `spec.rs` and
  `output.rs` with doctests, and a net-negative `stream.rs`). Tests about 750
  (`capture_tests.rs`, bookend properties, `tests/bookend_capture.rs`,
  `verus_mirror.rs`, the root `verus_makefile_contract.rs`). Verus about 350.
  Makefile about 30. Total about 1,450 code lines; configuration about 80
  (`verus.yml` 70, pins, ignore entry); documentation about 100
  (`tools/verus/README.md` and the developers' guide proof section).
- `EP-M2`: production about 650, tests about 900, Verus about 300, migration of
  `cargo-theorem` callers and doubles about 150. Total about 2,000.
- `EP-M3`: production about 1,400 (many small public types with examples),
  tests about 700. Total about 2,100.
- `EP-M4`: test support about 700, tests about 800, feature file about 90,
  snapshots about 100. Total about 1,700.
- `EP-M6`: about 100 code lines of doc-example adjustments, about 650
  documentation lines (ADR-0016 about 300, design §12.1 about 150, developers'
  guide about 150, layout, contents, and roadmap about 50).

Total: about 7,250 code lines against a limit of 8,350, which leaves about 15 %
contingency. The higher contingency on PR A covers unpredictable proof
plumbing. This plan's earlier greenfield estimates (4,600, then 5,600, then
9,550 when it included the supervision work) are superseded; the supervision
work (about 2,400 lines) belongs to roadmap 4.4.2's own plan.

## Risks

- Risk: the shared `install-prover-tools` action may not install Verus.
  Severity: low. Likelihood: medium. Mitigation: `EP-M0` checks it. Otherwise
  `verus.yml` runs `make install-verus`, which `EP-M0` has already shown works
  locally with the pinned `rust-prover-tools` (`592558f7…`).
- Risk: the Verus mirror drifts from production. Severity: high. Likelihood:
  medium. Mitigation: the representations are shared (`D17`), the textual
  tripwire runs in `make test` (`D16`), and the oracle tests are transcribed
  from the `spec fn`s.
- Risk: the `CommandRunner::run` migration breaks a caller or doc example that
  was missed. Severity: medium. Likelihood: low. Mitigation:
  `Context and orientation` lists every caller and double on `main`.
  `make lint` (rustdoc) and `make test` (doctests) compile all of them, and the
  migration lands in one commit.
- Risk: the provider traits do not fit Kani or Verus in 4.4.4 and 4.4.5
  (ADR-0006 §10). Severity: medium. Likelihood: medium. Mitigation:
  `FakeBackend` models the documented `rust-prover-tools` behaviours, including
  Verus's probe-dependent toolchain preparation. The crate is pre-1.0 with no
  external consumers, so later tasks may change the traits together with every
  caller.
- Risk: a child echoes a protected input into its captured output once 4.4.2
  delivers secrets. Severity: medium. Likelihood: low for Kani and Verus.
  Mitigation: in 4.4.1 the production runner delivers nothing (`D31`).
  `AXIOM-child-echo` records that captures are untrusted, possibly sensitive
  data that the runner never logs, and 4.4.2 and later tasks own any redaction
  before persistence.
- Risk: real-child tests flake on a loaded shared host. Severity: low.
  Likelihood: low, because 4.4.1's child tests are short `/bin/sh` scripts with
  no timing assertions beyond [#257]'s existing ones.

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
  ("4 verified, 0 errors"). The action probe remains; the `rustix` probes moved
  to roadmap 4.4.2 (`D34`).
- [x] (2026-12-01) Rebased onto `main` at `5367a19` after [#257] merged
  (replay verified with `git range-diff`: three commits, identical patches).
  Reconciled requirements, guarantees `G1` to `G13`, caller migrations,
  interfaces, verification, budgets, and the `EP-H1` fixture. Q1 to Q5 were
  open then; all were answered the same day (`D26` to `D30`).
- [x] (2026-12-01) Maintainer answers recorded (`D26` to `D30`). Roadmap 4.4.2
  was inserted for the supervision work and later 4.4 tasks renumbered. The
  plan's task references were shifted to match, except in historical revision
  notes.
- [x] (2026-12-01) Approval-readiness pass. The plan was rewritten around
  4.4.1's actual deliverables. Historical decisions are annotated with their
  status, and supervision acceptance criteria are reassigned to roadmap 4.4.2.
  `D32` to `D36` were added.
- [x] (2026-12-01) Q6 and Q7 answered (`D37`, `D38`); roadmap 4.4.3 now requires
  4.4.2.
- [x] (2026-12-02) Plan approved by the user; implementation begins.
- [x] (2026-12-02) `EP-M0` feasibility probes. The shared
  `install-prover-tools` action, read at its pinned commit `bd052c6`, accepts
  `tools: verus` (and installs `z3` with it), so `verus.yml` uses the action
  and no local fallback is needed. The pinned release archive bundles its own
  `z3`, confirmed from the archive listing.
- [x] `EP-M1` subprocess-output contract: bookend capture, its proof, and the
  real-child test (end of PR A).
  - [x] (2026-12-02) Capture kernel, bookend limits, `CapturedStream`
    bookends, and the stream reader migrated to the kernel; unit, property,
    real-child, mirror, and dependency-boundary tests written and passing.
  - [x] (2026-12-02) `make install-verus` and `make verus` work; Verus reports
    "14 verified, 0 errors" for `verus/runner_contract.rs`.
  - [x] (2026-12-02) Pins, README, workflow, Makefile contract test, and the
    developers' guide Verus section added.
  - [x] (2026-12-02) Full commit gates at `dfc0686`: `make check-fmt`,
    `make lint`, `make markdownlint`, `make nixie`, `make spelling`, and
    `make verus` pass; the forbidden-construct search is empty. `make test`'s
    nextest run passed 1252 of 1253 executed tests and one known compile-heavy
    test (`theorem_file_macro_bdd::kani_lists_the_generated_proof_harness`)
    hit nextest's 600 s nested-cargo ceiling under compile-queue contention;
    the binary then passed 26 of 26 under the documented raised-ceiling
    re-run, and all workspace doctests pass. The timeout is environmental, not
    a candidate defect.
- [x] `EP-M2` protected inputs and request validation.
  - [x] (2026-12-02) `protected.rs`, `binding_kernel.rs`, `cancel.rs`, and
    `request.rs` added; `CommandSpec` carries declarations; `CommandError`
    gains the four variants; `CommandRunner::run` takes `&CommandRequest`.
  - [x] (2026-12-02) Every caller and double migrated: the `cargo metadata`
    adapter, `resolve_selection`'s doctests, the recording, fixture, and
    pinned-toolchain runners, and the runner's own system tests.
  - [x] (2026-12-02) `verus/protected_binding.rs` verifies 27 items with no
    `assume`, `admit`, or trusted body; the mirror tripwire covers all seven
    binding kernels. A seeded removal of the duplicate scan fails the
    enumeration, the named cases, and the tripwire.
  - [x] (2026-12-02) Focused validation: 54 runner tests, 231 `cargo-theorem`
    tests, 38 + 72 doctests, and workspace Clippy all pass.
- [ ] `EP-H1` JSON stream-isolation regression test, committed with 4.2.4.
- [x] `EP-M3` provider traits, contexts, and provider validation.
  - [x] (2026-12-02) `src/backend/` now holds the identity, descriptor,
    context, release, install, health, outcome, lifecycle, execution, replay,
    provider, validate, and error modules; every normative type and trait is
    exported from `theoremc_runner::backend`.
  - [x] (2026-12-02) `validate_provider`, `validate_run_plan`,
    `InstallPlan::validate`, and `interpret_runner_failure` are implemented.
    Install, run, and download validation rejects relative or non-UTF-8
    programs, non-UTF-8 arguments, unsafe install paths, disallowed release
    sources, invalid digests, and out-of-bounds download or stream limits.
  - [x] (2026-12-02) Focused validation: 92 runner tests and 66 runner
    doctests pass; workspace Clippy is clean.
- [x] `EP-M4` scripted runner, fake provider, runner-contract suite, and the
  success scenario (end of PR B; roadmap criterion met).
  - [x] (2026-12-02) `test_support` feature with `ScriptedCommandRunner`,
    `RecordedCommand`, `ScriptError`, `FakeBackend`, and
    `FakeBackend::without_replay`. The scripted runner applies the shared
    `CommandRequest::validate` and records only public protected names.
  - [x] (2026-12-02) `tests/runner_contract.rs` runs the same validation cases
    against both runners, plus the argument-vector property test and the named
    metacharacter case. `tests/no_global_state.rs` is the no-process-global-state
    fitness test. The feature file has six scenarios and all pass.
  - [x] (2026-12-02) Focused validation: 109 runner tests, 70 runner doctests,
    and runner Clippy pass.
- [x] (2026-12-03) Assessment repairs at head `ea9bd03` (completeness
  `4-4-1-completeness-267d9322`, proof `4-4-1-proof-267d9322`).
  - Bookend: `retention()` clamps a malformed `Bookend { head_bytes }` to the
    reported `bytes`, and `validate_command_spec` rejects such a pair. Cases
    cover the kernel, provider validation, and the `SystemCommandRunner`
    boundary.
  - `FakeBackend::plan_run` declares each `ProtectedSecret` as a stdin
    `ProtectedInputDeclaration`; discovery and health probes forward the
    context's cancellation signal; `program_candidates` returns only absolute
    paths.
  - Replay is derived exclusively from `replay()`: `CapabilitySet::remove`
    exists, `capabilities()` drops a declaration with no object, and
    `validate_provider` rejects a declared `Replay` without one
    (`MissingReplay`).
  - The binding proof's success contract is a bijection: `injective_binding`
    keeps the old clauses, and `bound_ok` adds supplied-key coverage, proved
    for `bind_keys`. A new property drives generated chunks through
    `CaptureAccount::push`.
  - Coverage: asymmetric bookend cases, redaction over scripted records and
    captured span fields, request, `InstallPlan`, and recorded-command
    snapshots, and splits that keep every file below 400 lines.
  - Seeded controls: a non-advancing ring start fails the capture unit and
    property tests; swapping the pipe readers fails all four real-child
    bookend tests. Logs: `/tmp/seeded-ring-wrap-4-4-1.out` and
    `/tmp/seeded-swapped-pipes-4-4-1.out`.
  - `EP-M6` handoff: roadmap 4.2.4 now states the `#260` re-check; that edit
    travels with PR C.
- [x] (2026-12-03) Second assessment round (completeness reply at `fba2da1`).
  - The protected request now runs under the recording subscriber and the test
    asserts that it emits no `process.run` span. The secrecy check is a shared
    helper exercised by both a random-byte property and a UTF-8 nonce property,
    and the string-form negative control uses the same containment predicate.
  - Every `BackendError` `Display` has an `insta` snapshot alongside the code
    and text table.
  - Every binding fault antecedent has a witness lemma
    (`lemma_fault_witnesses_are_inhabited`), and the completeness antecedent has
    `lemma_completeness_antecedent_is_inhabited` plus an exec witness showing
    `bind_keys` returns a bijection for distinct equal sets. `make verus`
    reports 31 verified, 0 errors.
  - The split `scripted_runner_contract` target declares
    `required-features = ["test-support"]`, repairing the hosted build that
    compiles every target without the feature.
  - Seeded Verus faults: a non-advancing ring start fails the
    `next_tail_start` postcondition; removing the duplicate return fails the
    `find_duplicate` assertion. Logs:
    `/tmp/seeded-verus-ring-wrap.out` and
    `/tmp/seeded-verus-duplicate-scan.out`.
  - The budget recount is 10,198 net code lines (PR B 8,818), 92
    configuration lines, and 394 documentation lines against 8,350, 160, and
    900; the code overrun is 1,848 lines (22.13 %).
- [x] (2026-12-08) Maintainer authorized the budget exception (`D43`). The
  plan records the spend breakdown and the duplication, reuse, and deferral
  measures; the completeness assessment's last open item is closed.
- [x] (2026-12-08) Rebased the whole stack onto `main` at `61db5ea` and resolved
  the two documentation conflicts from the OrthoConfig 0.12.0 migration. Because
  `main` merged that migration as ADR-0016, this plan's ADR was renumbered to
  ADR-0017 (`D44`); the ADR file, contents, design, developers' guide, roadmap,
  and the ADR-0014/0015 amendment notes were updated. `#260` must renumber to
  ADR-0018.
- [x] (2026-12-08) CodeRabbit formal review at `a3c39cb` (changes requested:
  18 inline findings and three pre-merge rows). Repairs: platform-aware PATH
  and program fixtures; independent download-bound and install-path cases; the
  Cargo-source exception documented in the HTTPS policy; a suite-level
  `Undetermined` outcome for unrestricted suites; the duplicate-insert
  retention check; diagnostic messages in doctests and tests; region-aware
  fake-output parsing with request-coverage checks; outcome target-identity
  assertions; a grouped-import process check with negative fixtures; lexical
  containment wording in the ADR and design; 4.2.4 test ownership and command;
  the stderr-excerpt exception; the separate forbidden-construct search in the
  Verus README; an inherited-`PROVER_TOOLS` override test; a platform-neutral
  span recorder; `//!` Verus module headers; trybuild compile-fail contracts for
  `ProtectedValue`; and fake preparation branch tests.
- [ ] `EP-M5` moved to roadmap 4.4.2 (`D29`).
- [x] (2026-12-02) PR A published: the branch's existing planning pull
  request #258 was adopted as the layer A pull request, retitled and given the
  implementation summary and Lody references. Layers B and C are stacked
  locally on it.
- [x] (2026-12-02) PR B gates at `36c6777`: `make check-fmt`, `make lint`,
  `make test` (1329 of 1329 nextest tests plus every workspace doctest),
  `make markdownlint`, `make nixie`, `make spelling`, and `make verus` (27
  verified, 0 errors) all pass, and the forbidden-construct scan is empty.
- [ ] `EP-M6` documentation, ADR, and roadmap closure (end of PR C).
  - [x] (2026-12-02) ADR-0016, design §12.1, the developers' guide §3.8, the
    contents and repository layout, the ADR-0014 and ADR-0015 amendment notes,
    and the roadmap tick are applied.
  - [x] (2026-12-02) Docs gates on PR C: `make check-fmt`, `make markdownlint`,
    `make nixie`, `make spelling`, and `make check-adr-rfc-names` (45 tests, 17
    records, 113 links) all pass; the stale-claim search finds only ADR-0014's
    historical consequence, which its ADR-0016 amendment note supersedes.
  - [x] (2026-12-03) Rebased onto the repaired PR B and recorded `D41` and
    `D42`: ADR-0016, design §12.1, and the developers' guide now state the
    bookend clamp and validation, the replay derivation and `MissingReplay`,
    the binding bijection, and the proof submodules. Roadmap 4.2.4 carries the
    `#260` re-check.
  - [ ] PR C publication.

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
- Observation (2026-12-02): `make test` on the contended shared host hit
  nextest's 600 s `nested-cargo-builds` ceiling for
  `theorem_file_macro_bdd::kani_lists_the_generated_proof_harness`; the test
  binary then passed 26 of 26 under the documented raised-ceiling re-run
  (`--config-file` with `terminate-after = 30`), and all workspace doctests
  passed. Impact: the gate failure is compile-queue contention, not a candidate
  defect; the raised re-run is recorded as the gate's evidence.
- Observation (2026-12-02): the capture proof needed a two-phase `ordered_tail`
  and a small `next_tail_start` helper so the ring's index arithmetic stays
  inside Clippy's nesting threshold and the Verus proof avoids modular
  arithmetic in the loop. Both helpers are mirrored kernels.
- Observation (2026-12-02): Verus 0.2026.11.29 supports mutable-reference
  postconditions only through `old(self)`/`final(self)`, and exec slice
  `get`/`copied` cannot be called from ghost code; the binding proof therefore
  compares keys through a mirrored `key_at` helper whose postcondition gives
  the value form.
- Observation (2026-12-02): Gherkin placeholders written inside quotes capture
  the quotes as part of the value, so the behavioural steps strip them before
  using a name, code, status, or reason. The fake backend also splits `PATH`
  manually instead of using `std::env::split_paths`, because the fitness test
  forbids any `std::env` token in the crate.
- Observation (2026-12-03): `StreamLimit` is `#[non_exhaustive]`, so an
  integration test outside the crate cannot build the malformed public-field
  pair the assessment described; the runner-boundary regression lives in
  `src/system_tests.rs`, where the literal is legal. The kernel regression also
  uses a literal because unit tests are inside the defining crate.
- Observation (2026-12-03): Verus verifies submodule files declared from a
  proof file (`verus/capture_accounting/tail.rs`,
  `verus/protected_binding/scan.rs`), which keeps every proof file below 400
  lines. The mirror tripwire gained one source constant per module and
  repointed the five moved kernels.
- Observation (2026-12-02): the binding proof is tractable only when split into
  small mirrored helpers (`key_at`, `find_key`, `contains_key`,
  `find_duplicate`, `bind_each`, `find_extra`) whose contracts carry the
  witnesses, and when the caller states the returned bound map through the
  ground predicate `bound_ok` rather than restating its quantified clauses.
  Restating the clauses left the solver unable to instantiate the helper's
  postcondition quantifier.

## Decision log

- D41. Decision: a malformed `Bookend` pair is both rejected at provider
  validation and clamped at the account boundary. Rationale: `StreamLimit`'s
  public fields mean an in-crate caller can build one despite
  `#[non_exhaustive]`; rejection alone would not protect a caller that skips
  validation, and clamping alone would let a plan advertise a bound it does not
  honour. Date/Author: 2026-12-03, implementation agent (assessment repair).
- D42. Decision: replay capability is derived from `replay()` only.
  Rationale: the descriptor is metadata; the object is the capability. A
  declared `Replay` without an object is a contract error (`MissingReplay`), and
  `capabilities()` removes the declaration. Date/Author: 2026-12-03,
  implementation agent (assessment repair).
- D43. Decision (maintainer): authorize the measured budget exception. The
  delivered stack measures 103 files and 10,198 net code lines against 94 and
  8,350, an overrun of 9 files and 1,848 lines (22.13 %); configuration is 92
  of 160 and documentation 394 of 900. Rationale: the overrun sits in the
  tests, test support, and proofs that the completeness and proof assessments
  required, and removing them to meet the estimate would weaken the delivered
  guarantees. The spend breakdown and the duplication, reuse, and deferral
  measures are recorded in `Outcomes & retrospective`. Date/Author: 2026-12-08,
  maintainer (recorded by the implementation agent). Status (2026-12-10): the
  review-required repairs and compile contracts raised the final measured spend
  to 113 files and 11,118 code lines against the current base; this
  authorization covers that count.
- D44. Decision: renumber this plan's ADR from 0016 to 0017. `main` merged the
  OrthoConfig 0.12.0 migration (`61db5ea`) with ADR-0016 on 2026-12-02, before
  this stack landed, and the lowest-open-PR rule from `D24` gives the remaining
  free number to the lowest claimant. This plan (PR #258) takes ADR-0017;
  [#260] must renumber to ADR-0018 when it rebases. Rationale: duplicate ADR
  numbers break the name checker and the documentation indexes; renaming ours
  is mechanical while `#260` is still a plan-only pull request. Date/Author:
  2026-12-08, implementation agent (recording the rebase consequence).
- D1. Decision: create a new workspace crate `crates/theoremc-runner` rather
  than a module in `cargo-theorem` or `theoremc-core`. Rationale:
  cargo-theorem-cli-design.md §5 assigns "backend provider interface, command
  execution abstraction" to `theoremc-runner` and forbids the CLI being the
  only home of reusable execution logic; `theoremc-core` is consumed by the
  proc-macro and must stay free of process code. Rejected: a module in
  `cargo-theorem`, which would force extraction when `run` (6.2) needs the same
  types. The crate is published with its siblings (because `cargo-theorem` will
  depend on it) but documented as an unstable pre-1.0 API in ADR-0016.
  Date/Author: 2026-11-16, planning agent. Status (2026-12-01): superseded by
  `D21`; the crate came from [#257].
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
  which opens its own pull request.) Status (2026-12-01): superseded in part by
  `D29`. 4.4.1 delivers no production supervision changes. Its PRs are A
  (`EP-M0`, `EP-M1`), B (`EP-M2` to `EP-M4`), and C (`EP-M6`).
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
  environment. Status (2026-12-01): in 4.4.1 this applies at the provider level
  only: providers read an injected `EnvironmentSnapshot` and plan absolute
  programs. Clearing the child environment is approved (`D27`) but implemented
  by roadmap 4.4.2, so `G3` and `G12` hold throughout 4.4.1.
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
  maintainer question Q3 approves it. Status (2026-12-01): approved as `D28`
  and implemented by roadmap 4.4.2. In 4.4.1, `G6` holds and `D33` gives the
  interim interpretation.
- D6. Decision: bookend capture with lazily grown buffers. Each stream retains
  the first `head_bytes` and last `tail_bytes` it produced, with
  `head_bytes + tail_bytes <= 16 MiB` (run default 4 MiB head and 12 MiB tail;
  probe default 64 KiB total), and records `bytes_seen`, `bytes_retained`,
  `limit_bytes`, and `truncated`. Capture stays in memory in this task; a
  file-backed sink seam is a 6.x addition to `CommandRequest`. Rationale: Kani
  prints its verdict last and compile errors first. §8.6's "bounded sinks
  stream … to files" applies when run directories exist (6.x); ADR-0016 records
  the reconciliation. Worst case is 32 MiB per running job. Date/Author:
  2026-11-16, planning agent; revised after design review. Status (2026-12-01):
  in effect in 4.4.1 (`EP-M1`). The ceiling applies to bookend limits and to
  provider-planned specs (`D32`), not to existing `Fail` and `Truncate` callers.
- D7. Decision: protected inputs support one delivery mode, standard input,
  with at most one stdin-delivered input per command; any other mode is
  rejected as unsupported before process creation. Commands without a protected
  input get `Stdio::null()` as standard input. The channel is a map, so
  duplicate references are rejected when the channel is built. Rationale: §11.3
  allows "a stdin-like channel"; neither Kani nor Verus needs a secret today; a
  null stdin enforces §8.1 non-interactive operation and prevents a
  background-group child stopping on terminal input. Date/Author: 2026-11-16,
  planning agent; revised after design review. Status (2026-12-01):
  declaration, binding, and validation are in 4.4.1 (`EP-M2`); stdin delivery
  moves to roadmap 4.4.2 (`D29`, `D31`). Until then `G2` (null stdin) holds.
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
  listed there. Status (2026-12-01): reassigned to roadmap 4.4.2 by `D29`;
  carried forward in `Carried forward to roadmap 4.4.2`.
- D14. Decision: observe the leader's exit with
  `rustix::process::waitid(WaitId::Pid, EXITED | NOHANG | NOWAIT)`, send every
  group signal while the leader is still an unreaped zombie, reap with
  `Child::wait` last, treat `ESRCH` from a group signal as "already gone", and
  wrap the child in a guard that kills the group and reaps on every early
  return or unwind. Rationale: a reaped leader frees its process and group
  identifiers for reuse, so a later group signal could hit an unrelated process
  group. The adapter requires that nothing else in the process reaps children
  (no `waitpid(-1)` and no ignored `SIGCHLD`); this is `AXIOM-sole-reaper`.
  Date/Author: 2026-11-16, planning agent (design review). Status (2026-12-01):
  reassigned to roadmap 4.4.2 by `D29`; carried forward.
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
  Status (2026-12-01): reassigned to roadmap 4.4.2 by `D29`; carried forward.
  4.4.1 keeps [#257]'s `ProcessExit` and `CommandError::TimedOut`.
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
  review). Status (2026-12-01): reassigned to roadmap 4.4.2 by `D29`; 4.4.1 has
  no forced-kill test.
- D19. Decision: the fake tool's logic lives in
  `theoremc_runner::test_support::fake_tool::run(args) -> ExitCode`; the crate's
  `[[bin]]` target is a three-line shim, and later crates that need a fake
  executable add their own shim. Rationale: `CARGO_BIN_EXE_*` is available only
  within one package, and 4.4.4 and 4.4.5 need fake executables in their own
  tests. Date/Author: 2026-11-16, planning agent (design review). Status
  (2026-12-01): reassigned to roadmap 4.4.2 by `D29`. 4.4.1's process tests use
  `/bin/sh` test children, as [#257]'s do.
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
  runner behind the application's JSON emitter. 4.2.3 (`list` and `get`) does
  not implement `check`, so it cannot carry the test. The roadmap records the
  handoff on 4.2.4 and links the test from 4.1.4. Rationale: this plan adds no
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
  Status (2026-12-08): superseded in part. `main` merged the OrthoConfig 0.12.0
  migration as ADR-0016, so this plan now holds ADR-0017 and [#260] must
  renumber to ADR-0018. The rest of the allocation rule stands.
- D25. Decision: the supervision redesign (`D5`, `D13`, `D14`, `D15`, and
  cancellation) changes [#257]'s adapter behaviour: timeouts become data,
  reader threads give way to a poll loop, and the leader is reaped last. It
  therefore moves to roadmap 4.4.2 as an explicit amendment of ADR-0015, with
  [#257]'s `system_tests.rs` kept green or deliberately updated. Rationale: the
  capture slice must not silently change cleanup semantics that 4.2.1 has just
  stabilized. Date/Author: 2026-12-01, planning agent. Status (2026-12-01):
  superseded by `D29`; the supervision work left 4.4.1 entirely.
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
  `G1` to `G13`. ADR-0017 still records the approved supersessions (`D27`,
  `D28`), so 4.4.2 implements an accepted decision. Date/Author: 2026-12-01,
  maintainer; planning agent applied it. Status (2026-12-10): the decision
  record was renumbered to ADR-0017 (`D44`), and the maintainer's merge
  authorization for 4.4.1 confirmed this allocation. `#260` recorded no
  acknowledgement of the new allocation and must renumber to ADR-0018 at its
  rebase.
- D30. Decision (maintainer, Q5): this plan's owner re-checks `EP-H1` against
  [#260] once [#260] rebases onto `main`, and updates the specification and the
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
- D32. Decision: the 16 MiB per-stream ceiling (`MAX_RETAINED_BYTES`) is
  enforced where 4.4.1 introduces new limits: `StreamLimit::bookend` clamps to
  it, and `validate_run_plan` rejects a provider-planned `CommandSpec` whose
  limits exceed it. `StreamLimit::fail` and `StreamLimit::truncate` and
  `CommandRequest::validate` do not enforce it. Rationale: rejecting oversized
  limits in the runner would add a new failure for existing callers and change
  `G11`; design §8.6 governs backend processes, and providers are the only
  source of backend specs. Date/Author: 2026-12-01, planning agent
  (approval-readiness pass).
- D33. Decision: until roadmap 4.4.2 makes timeouts data, a runner failure
  during a backend run is interpreted by one backend-neutral function,
  `interpret_runner_failure(&BackendRunRequest, &CommandError)`. It maps
  `TimedOut` to `Undetermined` with reason `TimedOut`, and
  `StdoutLimitExceeded` to `Undetermined` with reason `OutputTruncated`, for
  every requested target; any other error stays a `BackendError::Command`.
  `BackendExecution::parse_run` keeps its `&CommandOutput` signature.
  Rationale: providers never see an error that carries no output, and 4.4.2
  replaces the function with `Termination` data without changing `parse_run`.
  Date/Author: 2026-12-01, planning agent (approval-readiness pass).
- D34. Decision: 4.4.1 adds `camino` as a runner dependency, and `rstest-bdd`,
  `rstest-bdd-macros`, `googletest`, and `insta` as dev-dependencies. It does
  not add `rustix` or `serde`, nor `CommandProvenance`. Rationale: `rustix`
  serves only the supervision work (roadmap 4.4.2). Serialized provenance and
  descriptors have no 4.4.1 consumer (`backend get` is 4.4.3, run records are
  6.x), so the secrecy obligation is discharged against `Debug`, `Display`, and
  error text, the renderings 4.4.1 actually has. Date/Author: 2026-12-01,
  planning agent (approval-readiness pass).
- D35. Decision: a request that is valid, and declares a stdin-delivered
  protected input, fails in `SystemCommandRunner` with the distinct
  `CommandError::ProtectedDeliveryUnavailable { name }`, never with
  `UnsupportedDelivery`. Rationale: `UnsupportedDelivery` means "the request is
  invalid for every runner" and must behave identically in both runners
  (`INV-runner-parity`). The temporary adapter limitation is a different fact,
  and callers (and 4.4.2) must be able to tell them apart. Date/Author:
  2026-12-01, planning agent (approval-readiness pass).
- D36. Decision: budget classification follows the 4.2.1 plan, so its measured
  overrun stays a valid calibration. Code is `*.rs` (production, tests,
  `test_support`, Verus mirrors), `*.feature` files, test data and `insta`
  snapshots under `crates/*/tests/` or `src/snapshots/`, and the `Makefile`.
  Configuration is manifests, the lockfile, workflows, nextest configuration,
  `.gitignore`, and the Verus pin files. Documentation is `docs/**/*.md` except
  this plan, plus `tools/verus/README.md`. This supersedes this plan's earlier
  classification of feature files as documentation. Date/Author: 2026-12-01,
  planning agent (approval-readiness pass).

- D37. Decision (maintainer, Q6): roadmap 4.4.3 (backend intent, cache,
  `backend` commands, and the composition root) requires 4.4.2, and
  `backend run` (4.4.6) keeps its requirement on 4.4.2. Every command that
  installs or runs a backend therefore gets process-tree ownership,
  cancellation, and timeouts as data, and the composition root maps `SIGINT` and
  `SIGTERM` to a cancellation signal that the runner enforces. Date/Author:
  2026-12-01, maintainer.
- D38. Decision (maintainer, Q7): [#280], [#281], and [#285] are not
  notified. Their owners renumber their ADRs at merge time under the "lowest
  pull-request number wins" rule (`D24`). Date/Author: 2026-12-01, maintainer.
- D39. Decision: request validation checks cancellation, then delivery modes,
  then binding, exactly as the abstract model states. Because `DeliveryMode`
  has only `Stdin` and a command may declare at most one standard-input input,
  any request with two declarations is rejected as `UnsupportedDelivery` before
  the binding kernel runs. The kernel's duplicate witness is therefore
  unreachable through `CommandRequest::validate` in 4.4.1 and is covered by the
  kernel's exhaustive enumeration; the runner-contract suite's two-declaration
  case asserts the delivery fault. The public `CommandRequest::spec()` accessor
  was added so a `CommandRunner` implementation can read the deadline without
  exposing request fields. Date/Author: 2026-12-02, planning agent (consequence
  of the normative interface).

## Open questions for the maintainer

None. The budget exception was authorized on 2026-12-08 (`D43`). The
reconciliation questions Q1 to Q5 were answered on 2026-12-01 (`D26` to `D30`),
and the approval-readiness questions Q6 and Q7 the same day (`D37`, `D38`).

## Outcomes & retrospective

Completed 2026-12-03 across three stacked pull requests: PR A (bookend capture
and the Verus on-ramp), PR B (protected inputs, the provider contract, and the
test doubles), and PR C (documentation, ADR-0017, and the roadmap tick). The
budget exception below was authorized on 2026-12-08 (`D43`).

- The users' guides are deliberately left unchanged: 4.4.1 adds no
  user-visible behaviour, and backend commands arrive in roadmap 4.4.3.
- `EP-H1`'s `#260` re-check was performed on 2026-12-03 against `#260`'s head
  `74603e240c5b4d3ffe140ce24aadb3544402c4da`. Its plan still specifies the same
  envelope fields (`schema_version`, `kind`, `command`, `status`, and at most
  one of `result` or `error`), the same one-document stream invariants, and
  stable exit classes, so `EP-H1`'s test wording needs no change. `#260` is a
  plan-only pull request, still based on `06b7648`, and has not rebased onto
  `#257`; the re-check obligation remains with roadmap 4.2.4, whose bullet now
  states it.
- Hosted findings were cleared in-scope. CodeScene first failed on
  `CaptureAccount::ordered_tail` and eight provider-layer files; the structural
  refactors in the branch history bring every changed file to a 10.00 score.
  The coverage ratchet then failed at 88.95% against a 92.52% baseline; focused
  unit tests raised `theoremc-runner` from 85.92% to 94.49% line coverage and
  the workspace to 92.79% with the Kani scenarios skipped, as the hosted CI
  does.
- Budget: the integration pull request now carries the whole stack against
  `main` at `b945576`; PR A's original slice remains within its limits (21
  files, 1,380 code lines). The final whole-stack spend is 113 files and 11,118
  net code lines against 94 and 8,350, an overrun of 19 files and 2,768 lines
  (33.15 %); configuration (96 of 160) and documentation (401 of 900) remain
  within their limits. The authorized `D43` exception covers this spend; the
  review-required repairs and compile contracts raised the count from the
  10,198 measured when it was granted. An earlier record of 7,836 undercounted
  the stack.
- Cause: the same compression that 4.2.1 recorded in its `D20`. The estimate
  assumed 6,400 code lines for PR B, but every public item carries a rustdoc
  example, the proof mirrors are larger than estimated, and the assessment
  repairs added asymmetric real-child cases, redaction over records and span
  fields, nine snapshots, and the bijection proof. The extra files are the ADR,
  the two split proof sources, and the six error-display snapshots requested by
  the same assessment.
- Exception authorized: on 2026-12-08 the maintainer accepted the measured
  code and file overrun (`D43`). Removing proof or test coverage to meet the
  estimate was rejected because the same assessments require that coverage.
- Spend: of the final 11,118 net code lines, 3,468 are production, 1,587 test
  support, 2,547 unit tests, 2,265 integration, behavioural, and
  compile-fixture tests, 173 root contract tests, 979 Verus proofs, 65
  snapshots, 22 `Makefile` lines, and 12 caller-migration lines. Tests, their
  support, and snapshots therefore account for 6,637 lines (59.7 %), proofs for
  979 (8.8 %), and production for 3,468 (31.2 %). Every public item carries a
  rustdoc example, which the production share also includes. Configuration (96
  of 160) and documentation (401 of 900) stayed within their limits.
- Duplication reduction. One capture-accounting kernel serves `Fail`,
  `Truncate`, and `Bookend`; `next_tail_start`, `copy_range`, and
  `ordered_tail` removed repeated ring arithmetic. `position_of` is the single
  binding scan behind `find_key` and `contains_key`, and `key_at` is shared by
  every scan. One `CommandRequest::validate` serves both the production and
  scripted runners. The fake protocol parser is shared by run and replay, test
  fixtures are shared (`support::fixture`, `planning_context`), the two
  cancellation tests share `assert_raised_signal_stops`, and the byte and UTF-8
  secrecy properties share `leaks` and `assert_secret_absent`. The BDD
  scenarios, scripted-runner cases, and proof helpers were split into modules
  for the 400-line rule without copying code, and the mirror tripwire was
  repointed at the split sources. The final CodeScene pass reports 10.00 for
  every changed file.
- Reuse instead of NIH. The task extends [#257]'s `theoremc-runner` rather than
  creating a crate (`D21`) and reuses its `CommandSpec`, `CapturedStream`,
  `SystemCommandRunner`, `wait-timeout` handling, and validation seam. It uses
  the existing `proptest`, `rstest`, `rstest-bdd`, `insta`,
  `tracing-subscriber`, `cap_std`, and `cargo_metadata` rather than bespoke
  harnesses. No dependency outside `D34` was added: `mockall`, `mockable`,
  `nix`, `signal-hook`, and `rustix` remain unused, and no unsafe or
  signal-handling code was written. `EnvironmentSnapshot` reuses the injected
  environment shape instead of a new environment abstraction.
- Unnecessary addition avoided. Protected-input delivery is refused (`D31`)
  rather than half-implemented; process-tree supervision, running-child
  cancellation, and the JSON isolation test remain with roadmap 4.4.2 and
  `EP-H1` (`D29`). No CLI or user-visible surface changed, the users' guides
  are untouched, and no speculative trait, install executor, or network code
  was added.

## Context and orientation

Inspected revisions:

- `main` at `5367a198fbb4ee45f9a7326bf71a1ed5c1816114`, the squash merge of
  [#257] (roadmap 4.2.1, final head `a8450eeb9a7e87800912b7a464a82e42e5045736`).
- [#260] (roadmap 4.1.4, draft) at `dd7a304ddb4436fe88a0799632b6cf0b0e173ff4`.
  Its plan predates [#257]'s merge.
- `cargo_metadata` 0.23.1. This plan first inspected `4c059669` (2026-11-16),
  and was reconciled against `5367a19` on 2026-12-01.

Relocate any symbol with `rg -n '<symbol>'`.

### The merged runner

`crates/theoremc-runner` (dependencies `thiserror`, `tracing` 0.1.44,
`wait-timeout` 0.2.1; dev-dependencies `cap-std`, `pretty_assertions`,
`proptest`, `rstest` (unused), `tempfile`, `tracing-subscriber`) has flat
private modules re-exported from `src/lib.rs`:

- `spec.rs`:
  - `OverflowPolicy { Fail, Truncate }` (`#[non_exhaustive]`, `Copy`).
  - `StreamLimit { pub bytes, pub policy }` with `const fn fail` and
    `const fn truncate`.
  - `CommandSpec`, with public fields `program: PathBuf`, `argv: Vec<OsString>`,
    `current_dir: PathBuf`, `env: Vec<(OsString, OsString)>`, `stdout`,
    `stderr`, and `deadline`. It is built with
    `CommandSpec::new(program, argv, current_dir)`; the defaults are
    `StreamLimit::fail(16 MiB)`, `StreamLimit::truncate(64 KiB)`, and 30 s. The
    builders are `with_env` (which replaces the overrides), `with_stdout`,
    `with_stderr`, and `with_deadline`.
- `output.rs`:
  - `CapturedStream`, with public `bytes`, `bytes_seen`, `bytes_retained`,
    `limit_bytes`, and `truncated`,
    built by `CapturedStream::new(bytes, bytes_seen, limit_bytes)`.
  - `ProcessExit::{Code, Signal}`.
  - `CommandOutput { pub exit, pub stdout, pub stderr, pub elapsed }`, built by
    `CommandOutput::new`.
  - All of these are `#[non_exhaustive]`.
- `error.rs`: `CommandError` (`#[non_exhaustive]`), with the variants `Spawn`,
  `TimedOut`, `DeadlineUnrepresentable`, `StdoutLimitExceeded`,
  `StderrLimitExceeded`, `StreamsHeldOpen`, `Io`, and `Cleanup`, and
  `const fn outcome(&self) -> &'static str`.
- `stream.rs`: one reader thread per pipe (8 KiB reads), a `VecDeque` with
  `retain_prefix` (`Fail`) and `retain_tail` (`Truncate`), and an overflow
  flag. Reader joins are bounded by the pipe grace; a stuck reader is detached.
- `system.rs` (345 lines): `SystemCommandRunner`, the only production
  `Command::new` site. It spawns with a null stdin and piped stdout and stderr,
  adds `env` overrides to the inherited environment, polls `wait-timeout` in 25
  ms slices against the deadline, kills and reaps the direct child within a 500
  ms cleanup grace, applies a 2 s pipe grace, and records the `process.run`
  span.
- `lib.rs`:
  `pub trait CommandRunner`, whose one method is
  `fn run(&self, spec: &CommandSpec) -> Result<CommandOutput, CommandError>`.

Tests:

- `system_tests.rs`: 15 cases, `#![cfg(unix)]`, using `/bin/sh` scripts as test
  children.
- `span_tests.rs`: 3 cases.
- `output_property_tests.rs`: retention facts.
- `stream_property_tests.rs`: `Truncate` only.

No Verus, Kani, or `rstest` use exists in the crate.

### Inherited guarantees

ADR-0014 (runner sections) and ADR-0015 (cleanup guarantee) record these. 4.4.1
preserves every one at every commit.

- `G1`: argument vector only; no shell.
- `G2`: the child's stdin is null.
- `G3`: `CommandSpec::env` overrides are added to the inherited parent
  environment.
- `G4`: under `Fail`, overflow fails the run with `StdoutLimitExceeded` or
  `StderrLimitExceeded` and returns no output.
- `G5`: `Truncate` retains the most recent bytes and never fails.
- `G6`: deadline expiry returns `CommandError::TimedOut` with no output.
- `G7`: the direct child is killed and reaped. A refused signal or a failed
  reap is `CommandError::Cleanup`. `run` returns within the deadline plus 2 s
  plus 1 s.
- `G8`: pipes still open 2 s after the child exits give `StreamsHeldOpen`, and
  their reader threads are detached.
- `G9`: native exits are `ProcessExit::Code` or `ProcessExit::Signal`.
- `G10`: the `process.run` span records only bounded fields (program file name,
  exit code, elapsed time, stdout byte count, stderr truncation, outcome),
  never paths, command text, or captured bytes.
- `G11`: the `CommandSpec::new` defaults and the `with_*` builder.
- `G12`: a bare program name is resolved through the inherited `PATH` (the
  4.2.1 adapter's `cargo` fallback).
- `G13`: the trait signature `run(&CommandSpec)`. ADR-0014's Consequences
  anticipate 4.4.1 changing it and migrating every caller in one change, which
  `EP-M2` does; that migration is the only exception this plan makes to `G13`.

Under `Fail`, the capture kernel retains up to the limit within the chunk that
crosses it, whereas [#257] dropped that chunk. This is unobservable, because
`G4` returns no output.

### Callers that `EP-M2` migrates

- `crates/cargo-theorem/src/workspace/cargo_adapter.rs`:
  `CargoMetadataSource::load` (`runner.run(&spec)`), and the doc examples on
  the type and its methods. `map_command_error` matches every `CommandError`
  variant with a `_` arm, so the new variants need no change there.
- `crates/cargo-theorem/src/workspace/mod.rs`: `resolve_selection` and its doc
  example.
- The `CommandRunner` doubles:
  - `RecordingRunner` (`src/workspace/cargo_adapter_tests.rs`);
  - `FixtureRunner` (`src/workspace/span_tests.rs`);
  - `PinnedToolchainRunner` (`tests/workspace_resolution/rustup.rs`, which wraps
    `SystemCommandRunner` and edits the cloned spec's `env`);
  - the `Never` doc example in `crates/theoremc-runner/src/lib.rs`.
- `crates/cargo-theorem/tests/common/workspace_fixture.rs` constructs
  `SystemCommandRunner` and needs no change.

All construction goes through `CommandSpec::new`, `CommandOutput::new`, and
`CapturedStream::new`, because the types are `#[non_exhaustive]`. Additive
fields and variants therefore migrate nobody.

### Verification infrastructure

- Kani runs only for generated harnesses (`make kani`,
  `.github/workflows/proofs.yml`), and the local Kani test environment is known
  to be broken.
- No Verus exists on `main`. `EP-M0` showed on 2026-12-01 that
  `make install-verus` (through the pinned `rust-prover-tools`
  `592558f7183b554fc749696246984c5d7300d029`) installs Verus
  `0.2026.11.29.f823b28`. The x86-linux archive digest is
  `1cb9ec46bb68674a46697f1abb50b2471eda7bd91604cc5fca616821678acb16`. A probe
  proof using `Vec::get`, `Vec::get_mut`, and index assignment verified ("4
  verified, 0 errors"). The probe's pins and Make targets were not committed.
- `tests/lint_makefile_contract.rs` reads the Makefile as text, the pattern for
  the Verus Makefile contract test.
- `make verus` stays out of `all`, `test`, and `lint`.

### Prior art for the provider shapes

`leynos/rust-prover-tools` (Python) hosts what 4.4.4 and 4.4.5 port:

- Kani: a semantic-version pin;
  `cargo install --locked kani-verifier --version V` then `cargo kani setup`; a
  version check that takes the first `N.N.N` in stdout plus stderr; and a
  curated child environment for proof runs.
- Verus: version and `SHA256SUMS` pins; an HTTPS download with a 2 GiB ceiling,
  a 15 s connect timeout, and a 300 s total deadline; checksum before
  extraction; directory normalization. `verus --version` may exit non-zero yet
  still report `Toolchain: <name>`. `rustup toolchain install` runs only when
  allowed. There is one proof file per invocation.
- No Kani concrete-playback code exists there; replay is shaped from
  theoremc-design.md §8.5 and cargo-theorem-cli-design.md §11.4.

### Terms

- *Port*: a trait the library owns and adapters implement; `CommandRunner` is
  one.
- *Kernel*: a small, pure function whose contract Verus proves.
- *Mirror*: the Verus copy of a kernel in `verus/`, kept textually equal to
  production between `MIRROR` markers (`D16`).
- *Bookend capture*: keeping the first and last bytes of a stream that exceeds
  its limit.
- *Interim refusal*: `SystemCommandRunner` rejecting a valid protected-input
  request until 4.4.2 implements delivery (`D31`, `D35`).

### Signposts

Read these first:

- cargo-theorem-cli-design.md §§5, 8.4, 8.6, 11.3, 11.4, 12, 16, 17, and 18;
- ADR-0006 §10, ADR-0007 invariants 8 and 10, ADR-0014, and ADR-0015;
- `docs/developers-guide.md` §3.3 (test conventions) and §3.8 (application
  boundary and runner);
- `docs/reliable-testing-in-rust-via-dependency-injection.md`,
  `docs/rust-testing-with-rstest-fixtures.md`,
  `docs/rust-doctest-dry-guide.md`, and
  `docs/complexity-antipatterns-and-refactoring-strategies.md`.

`docs/theoremc-design.md` §8 gives backend context, and
`docs/ortho-config/users-guide.md` matters only to the 4.4.3 composition root.
The task brief named `docs/rstest-bdd-users-guide.md`, which does not exist;
rstest-bdd guidance is in the developers' guide and the crate documentation.

Skills: `rust-router`, `hexagonal-architecture`, `rust-types-and-apis`,
`rust-errors`, `rust-unit-testing`, `proptest`, `verus`, `rust-verification`,
`nextest`, `arch-decision-records`, `execplans`.

## Conformance basis

Upstream artefacts, inspected at `4c059669` and re-checked at `5367a19`:

- `docs/roadmap.md` 4.4.1 (requires 4.1.2, complete), and the renumbered step
  4.4. 4.4.2 is the supervision work; 4.4.3 covers intent, lock, cache, and
  commands; 4.4.4 is Kani; 4.4.5 is Verus; 4.4.6 is `backend run`.
- `docs/cargo-theorem-cli-design.md` (accepted) §§5, 8.4, 8.6, 11.3, 11.4, 12,
  16, and 18.
- ADR-0006 §10, ADR-0007 invariants 8 and 10, ADR-0009, ADR-0010, ADR-0014, and
  ADR-0015 (all accepted).
- `docs/developers-guide.md` §§3.3 and 3.8, and `AGENTS.md`.

There is no separate Terms of Reference document; step 4.4's idea statement
serves that purpose.

Requirements, with their status on `main` and the part 4.4.1 delivers:

| Requirement               | Status on `main` | Delivered by 4.4.1                                                                                | Carried to                         |
| ------------------------- | ---------------- | ------------------------------------------------------------------------------------------------- | ---------------------------------- |
| `REQ-capabilities`        | Missing          | Provider traits for every capability (`EP-M3`), exercised by the fake (`EP-M4`)                   | —                                  |
| `REQ-separation`          | Missing          | Lifecycle, execution, and replay traits (`EP-M3`)                                                 | —                                  |
| `REQ-argv-only`           | Satisfied (`G1`) | Provider UTF-8 argument types, and the argument-vector property test (`EP-M3`, `EP-M4`)           | —                                  |
| `REQ-one-runner`          | Partial          | `CommandRequest`, shared validation, cancellation-before-start, shared doubles (`EP-M2`, `EP-M4`) | Cancelling running children: 4.4.2 |
| `REQ-protected`           | Missing          | Declarations, channel, proved binding, rejection before spawn, interim refusal (`EP-M2`)          | stdin delivery: 4.4.2              |
| `REQ-bounded`             | Partial          | Bookend policy, ceiling for new limits, proved kernel, real-child test (`EP-M1`)                  | File-backed sinks: 6.x             |
| `REQ-native-status`       | Partial (`G9`)   | Preserved; `interpret_runner_failure` for timeouts (`D33`)                                        | Timeouts as data: 4.4.2            |
| `REQ-owned-termination`   | Partial (`G7`)   | Preserved unchanged                                                                               | Process groups: 4.4.2              |
| `REQ-no-global`           | Partial          | Providers and fakes read no process-global state (`EP-M4`)                                        | Child environment isolation: 4.4.2 |
| `REQ-library-boundary`    | Satisfied        | Dependency fitness test (`EP-M1`)                                                                 | —                                  |
| `REQ-capability-declared` | Missing          | Descriptors and `validate_provider` (`EP-M3`)                                                     | —                                  |
| `REQ-evidence-status`     | Missing          | ADR-0007 outcome statuses and reasons (`EP-M3`)                                                   | —                                  |
| `REQ-supply-chain`        | Missing          | HTTPS-only `InstallPlan::validate` and download limits as data (`EP-M3`)                          | Executing plans: 4.4.3             |
| `REQ-json-isolation`      | Missing          | Test specification and roadmap handoff (`EP-H1`)                                                  | Test lands with 4.2.4 (`D23`)      |

*Table: Requirements, their status on `main` at `5367a19`, and their 4.4.1
deliverables.*

The requirement statements:

- `REQ-capabilities`: providers expose discovery, release resolution, install
  planning, health checks, argument-vector run planning, result parsing, and
  replay planning (roadmap 4.4.1; design §12.1).
- `REQ-separation`: lifecycle concerns are kept separate from execution and
  replay (developers' guide §3.8).
- `REQ-argv-only`: commands are argument vectors, and shell strings are
  inexpressible (design §§12.1, 16).
- `REQ-one-runner`: one injected runner owns process creation, timeouts,
  cancellation, bounded capture, and test doubles (roadmap 4.4.1). 4.4.1
  delivers the injected request, cancellation-before-start, and the doubles.
  Cancelling a running child is roadmap 4.4.2.
- `REQ-protected`: protected inputs bind exactly once. Missing, extra,
  duplicate, and unsupported references are rejected before process creation.
  Secrets never enter argv, the environment, renderings, or error text (design
  §§11.3, 12.1, 16, 18).
- `REQ-bounded`: backend streams retain at most 16 MiB each and record the four
  accounting fields (design §8.6).
- `REQ-native-status`: native exit codes and signals are data, never the
  application's exit taxonomy (design §8.4).
- `REQ-owned-termination`: timeouts and cancellation stop the owned process
  tree within a stated budget (design §11.2). This is preserved in 4.4.1 and
  delivered in 4.4.2.
- `REQ-no-global`: a fake provider exercises every capability without
  process-global state (roadmap 4.4.1 success criterion).
- `REQ-library-boundary`: the runner has no application dependencies (design
  §5; ADR-0009; ADR-0014).
- `REQ-capability-declared`: descriptors declare capabilities, including suite
  versus proof-file execution (design §§12.1, 12.6; ADR-0007 invariant 8).
- `REQ-evidence-status`: outcomes use ADR-0007's six terminal statuses with
  reasons (ADR-0007 invariant 10).
- `REQ-supply-chain`: release sources are HTTPS unless a test-only source is
  injected, and downloads carry size and time bounds (design §16).
- `REQ-json-isolation`: a command that runs a child and emits JSON produces
  exactly one JSON document on stdout and nothing on stderr on success. On
  failure it produces exactly one JSON diagnostic on stderr and nothing on
  stdout. Child output reaches the runner's captures, and nowhere in the
  transcript except as the decoded value of the diagnostic's
  `error.arguments.stderr_excerpt` field on failure (roadmap 4.1.4; design §8.2;
  `D26`).

Gaps closed by 4.4.1: `GAP-no-port` (no provider contract or request type),
`GAP-no-verus` (no Verus pins, targets, or proofs), and `GAP-illustrative-api`
(design §12.1 is illustrative).

Trace:

```plaintext
roadmap 4.4.1 -> REQ-capabilities, REQ-separation -> EP-M3, EP-M4 -> provider_validation_tests, backend_provider_contract_bdd
roadmap 4.4.1 -> REQ-argv-only -> G1 on main; EP-M3 argument types; EP-M4 -> runner_contract::argv_round_trip
roadmap 4.4.1 -> REQ-one-runner -> EP-M2, EP-M4 -> request_tests, runner_contract (both runners)
design 11.3,16,18 -> REQ-protected -> EP-M2, EP-M4 -> verus/protected_binding.rs, binding_kernel_tests, runner_contract
design 8.6 -> REQ-bounded -> EP-M1 -> verus/capture_accounting.rs, capture_tests, tests/bookend_capture.rs
design 8.4 -> REQ-native-status -> G9 on main; EP-M3 (D33) -> outcome_tests::runner_failures
roadmap 4.4.1 success -> REQ-no-global -> EP-M4 -> backend_provider_contract_bdd, no_global_state
design 5, ADR-0014 -> REQ-library-boundary -> EP-M1 -> dependency_boundary
design 12.1, 12.6 -> REQ-capability-declared -> EP-M3 -> provider_validation_tests
ADR-0007 inv. 10 -> REQ-evidence-status -> EP-M3, EP-M4 -> outcome_tests, BDD parse scenarios
design 16 -> REQ-supply-chain -> EP-M3 -> install_plan_tests
ADR-0014, ADR-0015 -> G1..G13 -> every milestone -> system_tests, span_tests, cargo-theorem suites unchanged
GAP-no-verus -> EP-M0, EP-M1, EP-M2 -> make verus, verus_makefile_contract, verus_mirror
roadmap 4.1.4 -> REQ-json-isolation -> EP-H1 spec (4.4.1); test lands with 4.2.4 -> cargo-theorem/tests/subprocess_output_isolation.rs
GAP-illustrative-api -> EP-M6 -> design §12.1, ADR-0017
```

## Verification plan

### Abstract model

Capture accounting. A stream is a finite sequence of chunks `c_0 … c_{k-1}`,
whose concatenation is `C`. The limits are natural numbers `h` (head) and `t`
(tail). After consuming the chunks, the account holds `seen`, `head`, and
`tail`:

```plaintext
seen      = min(|C|, u64::MAX)
truncated = |C| > h + t
retained  = C                                   if not truncated
          = C[0 .. h] ++ C[|C| - t .. |C|]        if truncated
bytes_retained = |retained|,  limit_bytes = h + t
Fail = (h = limit, t = 0);  Truncate = (h = 0, t = limit);  Bookend = (h = head_bytes, t = limit - head_bytes)
```

Protected-input binding. A spec declares a finite sequence
`D = [d_0 … d_{n-1}]` of references, each with a public name and a delivery
mode. The channel supplies keys `S = [s_0 … s_{m-1}]`, which are distinct
because the channel is a map that rejects duplicate insertion. `bind(D, S)`
returns either a bijection `p` with `S[p(i)] = key(D[i])`, or a fault naming
one witness. The precondition, that `S` is distinct, is a type invariant of the
channel. Delivery-mode validation (only `Stdin`, at most one per command) is a
separate, finite check.

Request validation. `CommandRequest::validate` is the composition
`cancellation-not-raised ∧ delivery-modes-valid ∧ bind(D, S) = Ok`. It runs
before any process is created. Its result decides the request's fate in both
runners. A valid request with `n > 0` is then refused by `SystemCommandRunner`
(`D35`) and recorded by `ScriptedCommandRunner`.

### Invariants and lemmas

- `INV-capture-accounting` (`REQ-bounded`): the capture specification holds
  after every prefix of chunks, for every policy.
- `INV-streams-separate` (`REQ-bounded`): through `SystemCommandRunner`, bytes
  a child writes to stdout appear only in `CommandOutput::stdout`, and bytes it
  writes to stderr only in `CommandOutput::stderr`. Each stream has its own
  accounting fields and head split.
- `INV-ceiling` (`REQ-bounded`): `StreamLimit::bookend` never yields more than
  `MAX_RETAINED_BYTES`, and `validate_run_plan` rejects any provider-planned
  spec whose stdout or stderr limit exceeds it (`D32`).
- `INV-bind-exact` (`REQ-protected`): given distinct `S`, `bind` returns
  `Ok(p)` if and only if keys in `D` are pairwise distinct and
  `set(D) = set(S)`. In that case `p` is a bijection with `S[p(i)] = key(D[i])`.
- `INV-bind-witness` (`REQ-protected`): each kernel fault carries a genuine
  witness, and each public `BindingFault` is a faithful projection of it:
  - the kernel's `DuplicateDeclared { first, second }` has equal keys at
    positions `first < second` in `D`, and
    `BindingFault::DuplicateDeclared { name }` names declaration `second`;
  - the kernel's `Missing { index }` has `key(D[index])` absent from `S`, and
    `BindingFault::Missing { name }` names declaration `index`;
  - the kernel's `Extra { index }` has `S[index]` absent from `D`, and
    `BindingFault::Extra { position }` reports `index`.

  Faults are checked in that order. Public faults never carry a reference.
- `INV-validate-before-spawn` (`REQ-protected`, `REQ-one-runner`): if
  `validate` fails, no process is created and the runner returns that error.
- `INV-runner-parity` (`REQ-one-runner`): for every request,
  `ScriptedCommandRunner` and `SystemCommandRunner` return the identical error
  when `validate` fails. When `validate` succeeds, they diverge only as `D35`
  defines.
- `INV-delivery-refused` (`REQ-protected`): `SystemCommandRunner` returns
  `ProtectedDeliveryUnavailable { name }` for every valid request that declares
  a protected input, without creating a process.
- `INV-secret-silent` (`REQ-protected`): for every protected value `v`, the
  bytes of `v` appear in none of the `Debug` or `Display` renderings of any
  type this crate defines, error text, the `process.run` span, the scripted
  runner's records, or the argv and environment of any spec. This is a
  guarantee about what the runner and contract types emit. It cannot cover
  output that a child produces from an input it received (`AXIOM-child-echo`).
- `INV-argv-preserved` (`REQ-argv-only`): the child observes exactly the spec's
  argument vector, byte for byte, for UTF-8 arguments containing whitespace,
  quotes, `$`, `;`, `*`, backslashes, and newlines.
- `INV-guarantees` (all): `G1` to `G13` hold after every milestone.
- `INV-capability-honesty` (`REQ-capability-declared`): `validate_provider`
  accepts a provider only when its declared run targets and `execution()`
  agree, and when replay implies suite execution. Every planning method returns
  `BackendError::Unsupported` for an undeclared capability or run target.
- `INV-runner-failure-mapping` (`REQ-native-status`):
  `interpret_runner_failure` maps `TimedOut` and `StdoutLimitExceeded` to
  `Undetermined` outcomes for every requested target, with reasons `TimedOut`
  and `OutputTruncated`, and maps every other error to `BackendError::Command`
  (`D33`).
- `INV-https-only` (`REQ-supply-chain`): `InstallPlan::validate` rejects a
  `LocalArchive` or non-HTTPS source under the production `ReleaseSourcePolicy`.
- `INV-isolation` (`REQ-no-global`): two independent providers with different
  injected environments, run concurrently on separate threads, produce the same
  results as when run sequentially.
- `INV-json-isolation` (`REQ-json-isolation`, handed off): the raw transcript
  shapes of `REQ-json-isolation` hold. With the
  `error.arguments.stderr_excerpt` value removed from the failure diagnostic,
  neither child marker occurs in the transcript.

Lemmas proved in Verus (the decomposition is provisional):

- `L-capture-init`: the empty account meets the capture specification for the
  empty stream.
- `L-capture-step`: if the account meets the specification for `c_0 … c_{k-1}`,
  it meets it for `c_0 … c_k` after `push(c_k)`. With `L-capture-init`, this
  gives `INV-capture-accounting` by induction.
- `L-bind-sound`: if `bind(D, S) = Ok(p)`, then `p` has the bijection property.
- `L-bind-complete`: if `D` is distinct and `set(D) = set(S)`, then
  `bind(D, S)` returns `Ok`.
- `L-bind-faults`: every `Err` satisfies `INV-bind-witness`.

### Axioms (trusted, not verified here)

- `AXIOM-execve-argv`: on Unix, `std::process::Command` passes the program and
  arguments to `execve` without shell interpretation (Rust standard library).
  It is exercised by the `INV-argv-preserved` test.
- `AXIOM-env-overlay`: `Command::envs` adds variables to the inherited
  environment (std). This is the basis of `G3`.
- `AXIOM-pipe-separation`: a child's file descriptors 1 and 2 are distinct
  pipes under `Stdio::piped()` (std). This is the basis of
  `INV-streams-separate`, which is exercised end to end.
- `AXIOM-child-echo`: the runner cannot constrain what a child writes. A
  backend that echoes a protected input it received would place it in a
  capture. Captures are therefore untrusted, possibly sensitive data that the
  runner never logs (`G10`). No 4.4.1 production path delivers a protected input
  (`D31`). Roadmap 4.4.2 restates this axiom when it adds delivery, and later
  persistence tasks own redaction.
- `AXIOM-cargo-metadata-parse`: `cargo_metadata` 0.23.1 `Metadata::parse` uses
  `serde_json::from_str` without `deny_unknown_fields`, so a top-level
  `metadata` object is accepted as `workspace_metadata`, and trailing
  non-whitespace is rejected. This is the basis of the `EP-H1` fixture.
- `AXIOM-verus`: Verus and Z3 are sound for the proved fragment.

### Methods per obligation

- `INV-capture-accounting` (`L-capture-*`):
  - Method: a Verus proof of the mirrored kernel, plus a property test of the
    production kernel against an oracle transcribed from the `spec fn`
    (concatenate the chunks, then slice).
  - Domain: all chunk sequences and limits (Verus); generated sequences of up
    to six chunks of up to six bytes, with `h` and `t` in `0..6` (proptest, 512
    cases).
  - Artefacts: `verus/capture_accounting.rs`;
    `crates/theoremc-runner/src/capture.rs` and `capture_tests.rs`; bookend
    cases in `stream_property_tests.rs`.
  - Non-vacuity: the property test tallies the below, equal, one-over, and
    far-over boundaries in a local `RefCell` and requires all four to occur. A
    seeded off-by-one in the ring wrap must fail both the proof and the
    property test.
- `INV-streams-separate`:
  - Method: integration tests through `SystemCommandRunner` with `/bin/sh`
    children that write interleaved `OUT-HEAD`, filler, and `OUT-TAIL` to
    stdout, and `ERR-HEAD`, filler, and `ERR-TAIL` to stderr.
  - Cases: both streams within their bookend limits (byte-exact captures,
    `truncated` false); both over (heads start with the head markers, tails end
    with the tail markers, `bytes_seen` exact, `bytes_retained` equal to
    `limit_bytes`); and one stream over with the other within, both ways round.
  - Artefact: `crates/theoremc-runner/tests/bookend_capture.rs`.
  - Non-vacuity: every case asserts each marker is absent from the other
    capture. A seeded swap of the two pipes in a test-only wrapper must fail.
- `INV-ceiling`: an `rstest` table at, below, and above the ceiling for
  `bookend`, and `validate_run_plan` cases.
- `INV-bind-exact`, `INV-bind-witness` (`L-bind-*`):
  - Method: a Verus proof of the mirrored kernel, plus exhaustive enumeration
    of the production kernel against an oracle transcribed from the `spec fn`s.
  - Domain: every `D` with `|D| <= 3` and every distinct `S` with `|S| <= 3`,
    over a three-symbol alphabet.
  - Artefacts: `verus/protected_binding.rs`; `src/binding_kernel.rs` and
    `binding_kernel_tests.rs`.
  - Non-vacuity: the enumeration counts each outcome class (`Ok`,
    `DuplicateDeclared`, `Missing`, `Extra`) in local variables and requires
    each to occur. Verus witness lemmas inhabit each antecedent. A seeded
    removal of the duplicate scan must fail both.
- `INV-validate-before-spawn`, `INV-runner-parity`, `INV-delivery-refused`:
  - Method: one `rstest` runner-contract suite, parameterized over both runners.
  - Cases: missing, extra, duplicate, unsupported mode, two stdin declarations,
    an already-raised cancellation signal, a valid request with no protected
    input, and a valid request with one.
  - Artefact: `crates/theoremc-runner/tests/runner_contract.rs`
    (`required-features = ["test-support"]`).
  - Evidence: identical errors from both runners for the invalid cases. For the
    valid protected request, `ProtectedDeliveryUnavailable` from the production
    runner and a recorded execution in the scripted runner.
  - Non-vacuity: every case's spec runs `/bin/sh -c 'touch "$1"' sh <marker>`.
    For each rejected case the marker must be absent, and the valid unprotected
    case must create it.
- `INV-secret-silent`:
  - Method: a property test over random 16-byte secrets placed in channels,
    declarations, requests, errors, and scripted records, checking every
    `Debug` and `Display` rendering and the captured span fields (with
    `tracing-subscriber`, as `span_tests.rs` does). It is backed by `insta`
    snapshots of redacted renderings.
  - Non-vacuity: a negative control renders an unredacted copy in the test
    module and shows the check fails.
- `INV-argv-preserved`:
  - Method: a property test through `SystemCommandRunner` whose child is
    `/bin/sh -c 'printf "%s\0" "$@"' sh <args>`.
  - Domain: up to eight UTF-8 arguments of up to 32 bytes, weighted towards
    shell metacharacters and whitespace (64 cases, `max_shrink_iters = 64`).
  - Non-vacuity: a named case with `"$(touch x)"` and `"; exit 1"` arrives
    intact and creates no `x`.
- `INV-guarantees`: [#257]'s `system_tests.rs`, `span_tests.rs`, property tests,
  and the `cargo-theorem` workspace suites run unchanged after every milestone.
  The only edits allowed are the mechanical `CommandRequest` migration of test
  doubles in `EP-M2`, and that commit's message names every edited test.
- `INV-capability-honesty`: `rstest` cases with honest and dishonest providers
  defined in the test module, plus one case per undeclared run target.
- `INV-runner-failure-mapping`: an `rstest` table over every `CommandError`
  variant.
- `INV-https-only`: an `rstest` table over HTTPS, HTTP, and local sources under
  the production and test policies.
- `INV-isolation`, `REQ-no-global`:
  - The behavioural scenario "Independent providers do not share state".
  - A fitness test, `crates/theoremc-runner/tests/no_global_state.rs`. It reads
    the crate's `src` through `cap_std`, ignoring `*_tests.rs` files and
    comments, and fails on `std::env`, `set_current_dir`, `static mut`,
    `thread_local!`, `OnceLock`, and `LazyLock` anywhere. It also fails on
    `std::process::Command` outside `system.rs`, and on `std::process` or
    `crate::system` under `backend/` or `test_support/`. All of these pass on
    `main` today, so the test forbids nothing that 4.2.1 permits.
- `INV-json-isolation`: by `EP-H1`'s test, in 4.2.4's pull request.

### Test strategy notes

Assertions use `googletest` matchers for structured values (`matches_pattern!`
for `CommandError`, `BindingFault`, `BackendError`, and outcomes;
`elements_are!` for recorded command lists) and `pretty_assertions::assert_eq`
for whole specs and plans. Every assertion carries a diagnostic message.

`insta` snapshots cover:

- the `Display` of every new `CommandError` and every `BackendError` variant;
- the redacted `Debug` of a request with a protected declaration and channel;
- the fake provider's `InstallPlan`;
- the success scenario's recorded command list.

Snapshots use fixed fixture paths such as `/opt/fake`.

No CLI end-to-end test is added, because no command-line behaviour changes. The
real-child tests are the end-to-end tests for the runner boundary.

### Formal verification decision

Verus is warranted for two kernels:

- Protected-input binding is the security gate before a process starts.
  Declaration lists and channels have unbounded length, even though `D7` limits
  delivery to one stdin input per command.
- Bookend capture accounting underlies four persisted fields (design §8.6) and
  every parser's view of truncated output. It is an inductive property over
  unbounded chunk sequences.

Verus is not warranted for:

- request validation beyond binding, provider validation, or
  `interpret_runner_failure`, which are finite partitions covered by tables;
- argument-vector preservation, which is a platform axiom tested end to end.

Kani is not used: the repository runs Kani only for generated harnesses, and
the kernels' interesting cases need unbounded lengths. The bridge is `D16`
(textual mirror tripwire in `make test`) and `D17` (shared representations).
Tests own all observable behaviour, and the proof-shaped decisions (fault
order, the channel-as-map precondition, the ring representation) are recorded
in design §12.1 and ADR-0017.

### Behavioural feature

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
      | capability       | outcome                         | recorded command   |
      | discover         | installation at /opt/fake       | /opt/fake/bin/fake |
      | resolve          | release 1.2.3                   |                    |
      | plan_install     | download, extract, normalize    |                    |
      | check            | healthy, toolchain missing      | /opt/fake/bin/fake |
      | plan_preparation | toolchain step                  |                    |
      | plan_run         | proof-file command              |                    |
      | parse_run        | one target proved               |                    |
      | plan_replay      | playback command                |                    |
      | parse_replay     | playback artefact               |                    |
    And every recorded command uses an absolute program and the injected environment

  Scenario: Independent providers do not share state
    Given a second fake backend with "FAKE_HOME" set to "/srv/other"
    When both providers discover their installations concurrently
    Then each installation reports its own home directory

  Scenario: Discovery reports a missing installation
    Given the scripted runner cannot start the discovery probe
    When the caller discovers the installation
    Then discovery fails with error code "backend.not_installed"

  Scenario: A run that exceeds its deadline is reported as undetermined
    Given the scripted runner reports that the run exceeded its deadline
    When the caller interprets the runner failure
    Then every requested target is "undetermined" with reason "timed_out"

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
`REQ-native-status`, `REQ-protected`, `REQ-capability-declared`; milestone
`EP-M4`.

## Plan of work

Pull requests are opened from `main`, in order: PR A (`EP-M0`, `EP-M1`), PR B
(`EP-M2` to `EP-M4`, stacked on PR A with `gh stack`), and PR C (`EP-M6`,
stacked on PR B). Commit after each green step.

### `EP-M0` feasibility probes

Two questions:

1. Does the pinned `rust-prover-tools` install Verus here? This is already
   answered yes; see `Context and orientation`.
2. Does the shared `install-prover-tools` action, at the commit pinned in
   `.github/workflows/proofs.yml`, accept `tools: verus`?

Read the action's inputs to answer the second. If it does not, `verus.yml` runs
`make install-verus` instead. Record the result in `Artefacts and notes`.

Probes for process groups, non-reaping waits, polling, and non-blocking pipes
belong to roadmap 4.4.2 and are not run here.

### `EP-M1` subprocess-output contract: bookend capture and its proof

Assigned: `REQ-bounded`, `REQ-library-boundary`, `INV-capture-accounting`,
`INV-streams-separate`, `INV-ceiling` (bookend part), `L-capture-*`,
`GAP-no-verus`, `D22`.

1. Proof sketch first. Write `verus/runner_contract.rs` (the root, with `mod`
   declarations) and `verus/capture_accounting.rs`, containing the `spec fn`s
   and the statements of `L-capture-init` and `L-capture-step`, with empty or
   failing proof bodies. Run `make verus` and record the open goals.
2. Red. Add `src/capture_tests.rs`, bookend cases in
   `src/stream_property_tests.rs`, doctests for the new items,
   `tests/bookend_capture.rs`, and `tests/dependency_boundary.rs`. The last
   reads the crate manifest through `cap_std` and fails if it names
   `ortho_config`, `cargo-orthohelp`, `clap`, or `cargo-theorem`. Run
   `cargo nextest run -p theoremc-runner --all-features` and expect compile
   failures.
3. Green, in `crates/theoremc-runner`:
   - Add `src/capture.rs` with `CaptureAccount::{new, seen, push, finish}` and
     `ordered_tail`. Put the bodies between `MIRROR` markers, use `Vec::get` and
     `Vec::get_mut`, and use a `Vec<u8>` ring with an explicit write position.
   - In `src/spec.rs`, add `OverflowPolicy::Bookend { head_bytes }`,
     `MAX_RETAINED_BYTES`, `StreamLimit::bookend`,
     `StreamLimit::backend_default`, and the crate-private `retention()`.
   - In `src/output.rs`, add `CapturedStream::head_bytes`, `from_bookends`,
     `head()`, and `tail()`. `new` keeps its meaning: everything is head.
   - In `src/stream.rs`, replace `Retention`, `retain_prefix`, and
     `retain_tail` with the kernel, keeping the `Fail` overflow signal.
   - Do not change `system.rs`.
4. Mirror each marked body into `verus/capture_accounting.rs`, adding only
   `// ghost` lines, and discharge the lemmas. Apply the `D17` shape gate
   before counting proof attempts.
5. Add the on-ramp:
   - `tools/verus/VERSION` (`0.2026.11.29.f823b28`, or the newest non-rolling
     release at implementation time) and `tools/verus/SHA256SUMS`;
   - `tools/verus/README.md`;
   - the `.verus/` ignore entry;
   - the `install-verus` and `verus` targets, with `PROVER_TOOLS` locked to the
     pinned source and a command-line-only contract seam (`D20`). Confirm
     `make -n install-kani` still expands to the pinned source;
   - `crates/theoremc-runner/tests/verus_mirror.rs`;
   - the root `tests/verus_makefile_contract.rs`, which checks for non-empty
     pins, a checksum row that names the archive, recipes that delegate through
     `$(PROVER_TOOLS)` without `curl`, `unzip`, `sha256sum`, or
     `rustup toolchain install`, and a recorded dry run through the seam;
   - `.github/workflows/verus.yml`, triggered by pull requests that touch
     `verus/**`, `tools/verus/**`, `tools/rust-prover-tools/**`,
     `crates/theoremc-runner/src/capture.rs`,
     `crates/theoremc-runner/src/binding_kernel.rs`, or the workflow, and
     weekly.
6. Add the developers' guide's Verus section (the proof inventory, the mirror
   rule, and `make verus`).
7. Run the seeded-fault controls (a ring-wrap off-by-one, and swapped pipes in
   a test-only wrapper) and revert them.

### `EP-M2` protected inputs, cancellation signal, and request validation

Assigned: `REQ-protected`, `REQ-one-runner` (request and
cancellation-before-start), `INV-bind-exact`, `INV-bind-witness`,
`INV-validate-before-spawn`, `INV-delivery-refused`, `INV-secret-silent`,
`L-bind-*`, `G13` migration, `D31`, `D35`.

1. Proof sketch first: `verus/protected_binding.rs` with the binding `spec fn`s
   and the `L-bind-*` statements.
2. Red: `src/binding_kernel_tests.rs` (enumeration and named cases),
   `src/request_tests.rs` (validation order, cancellation-before-start, and the
   interim refusal), and `src/redaction_tests.rs` (the secrecy property, a
   negative control, and snapshots).
3. Green: add these flat modules to `crates/theoremc-runner/src`:
   - `protected.rs`: `ProtectedInputName`, `ProtectedInputRef`,
     `ProtectedValue` (with a redacted `Debug`, and no `Display`, `Clone`, or
     serialization), `DeliveryMode::Stdin`, `ProtectedInputDeclaration`, and
     `ProtectedInputChannel`, a `BTreeMap` whose `insert` rejects a duplicate
     reference;
   - `binding_kernel.rs`: `bind_keys` between `MIRROR` markers;
   - `cancel.rs`: `CancellationSignal` (`Clone`, an `Arc<AtomicBool>`, with
     `cancel()` and `is_cancelled()`);
   - `request.rs`: `CommandRequest` and `CommandRequest::validate`.
4. Also in green:
   - Extend `CommandSpec` with the `protected_inputs` field and
     `with_protected_input`.
   - Extend `CommandError` with `ProtectedInput(BindingFault)`,
     `UnsupportedDelivery { name }`, `ProtectedDeliveryUnavailable { name }`,
     and `CancelledBeforeStart`, each with an `outcome()` name.
   - Change `CommandRunner::run` to take `&CommandRequest<'_>`.
     `SystemCommandRunner` calls `validate` first, refuses a valid request that
     declares a protected input with `ProtectedDeliveryUnavailable`, and
     otherwise runs exactly as before.
5. In the same commit, migrate every caller and double listed in
   `Context and orientation` to `CommandRequest::new(&spec)`.
6. Mirror `bind_keys` into `verus/protected_binding.rs` and discharge the
   lemmas; run the seeded-fault control.
7. If `system.rs` would exceed 400 lines, extract its cleanup helpers into a
   flat sibling module (`system_cleanup.rs`) in a separate refactoring commit,
   with the existing tests unchanged.

### `EP-M3` provider traits, contexts, and validation

Assigned: `REQ-capabilities`, `REQ-separation`, `REQ-capability-declared`,
`REQ-evidence-status`, `REQ-supply-chain`, `REQ-argv-only` (provider types),
`INV-capability-honesty`, `INV-ceiling` (plan part),
`INV-runner-failure-mapping`, `INV-https-only`, `D33`.

Create `crates/theoremc-runner/src/backend/` with the types and traits in
`Interfaces and dependencies`. Red:

- `backend/provider_validation_tests.rs`;
- `backend/install_plan_tests.rs`;
- `backend/outcome_tests.rs`, including `runner_failures`;
- `backend/plan_validation_tests.rs`.

They use providers defined in the test modules. Green: implement
`validate_provider`, `validate_run_plan`, `InstallPlan::validate`,
`interpret_runner_failure`, and the value types.

### `EP-M4` doubles, fake provider, contract suite, and the success scenario

Assigned: `REQ-no-global`, `REQ-one-runner` (doubles), `INV-runner-parity`,
`INV-isolation`, `INV-argv-preserved`.

Create `src/test_support/` (`#[cfg(feature = "test-support")]`) with:

- `ScriptedCommandRunner`. It calls `CommandRequest::validate` first. It
  records each validated request's spec and the names of its bound protected
  inputs, never their values. It replies with a scripted
  `Result<CommandOutput, CommandError>` per expected command. `verify()` returns
  `Result`, listing unmatched or leftover expectations.
- `FakeBackend`, with every capability, built from an injected
  `EnvironmentSnapshot`:
  - discovery probes `<FAKE_HOME>/bin/fake --version` through the probe
    context's runner;
  - `check` reports a missing toolchain, and preparation then plans a toolchain
    step;
  - `parse_run` maps a simple line protocol on stdout to `TargetOutcome`s;
  - replay plans and parses a playback command with one expected artefact.
- `FakeBackend::without_replay`.

Red:

- the feature file and `tests/backend_provider_contract_bdd.rs`;
- `tests/runner_contract.rs` (both runners, plus `argv_round_trip`);
- `tests/no_global_state.rs`.

Declare the new test targets with `required-features = ["test-support"]`.
Green: implement the doubles. The roadmap success criterion is met when the
first scenario passes.

### `EP-H1` handoff: JSON stream-isolation regression test (lands with 4.2.4)

Assigned: `REQ-json-isolation`, `INV-json-isolation`, `D23`, `D26`, `D30`.

4.4.1 delivers this specification and the roadmap handoff, which are already on
this branch. The test is committed and must pass in the integration pull
request of roadmap 4.2.4, the first change in which a command runs a child
through the production runner behind the 4.1.4 JSON emitter. Run it with
`cargo test -p cargo-theorem --test subprocess_output_isolation`. Neither that
test nor [#260]'s implementation is a completion criterion of 4.4.1.

Test file: `crates/cargo-theorem/tests/subprocess_output_isolation.rs`. It runs
the `cargo-theorem` binary (`CARGO_BIN_EXE_cargo-theorem`) with a cleared
environment, as `crates/cargo-theorem/tests/entry_points/process.rs` does. It
sets only what the command needs, plus `CARGO=<stub path>`. The adapter reads
`CARGO` through the injected environment (`CargoProgram::from_env`), so the real
`cargo metadata` call site runs the stub through `SystemCommandRunner`.

Fixture: a temporary workspace with a real root manifest and one real member
manifest, so the adapter's pre-spawn checks pass. The stub is a test-only
`/bin/sh` script.

- On the success path it prints
  `crates/cargo-theorem/tests/data/metadata/virtual_workspace.json`, rewritten
  at test time:
  - `workspace_root`, `target_directory`, and every `manifest_path` point into
    the temporary workspace;
  - the top-level `"metadata": null` becomes
    `{"theoremc_test_marker": "THEOREMC-CHILD-STDOUT-<nonce>"}`.

  The document stays valid parser input, with nothing after it
  (`AXIOM-cargo-metadata-parse`). The stub then writes
  `THEOREMC-CHILD-STDERR-<nonce>` to stderr.
- On the failure path it writes both markers and exits 101.
- The nonce is generated per test.

Assertions on the complete raw byte streams of the `cargo-theorem` process:

1. Success, with `check` in JSON mode:
   - the exit code is 0;
   - stdout holds exactly one JSON document, the 4.1.4 success envelope. A
     `serde_json::StreamDeserializer` yields one value, then end of input, with
     only trailing whitespace allowed;
   - stderr is empty;
   - neither marker occurs in stdout or stderr.
2. Failure:
   - the exit code is the `project_state` class (4), to which
     `workspace.metadata_failed` maps in
     `crates/cargo-theorem/src/diagnostic.rs`;
   - stdout is empty;
   - stderr holds exactly one JSON document, the 4.1.4 diagnostic envelope;
   - the stderr marker appears only as (part of) the decoded value of
     `error.arguments.stderr_excerpt` (`D26`). After that field's value is
     removed from the parsed document and the stream, the transcript contains
     neither marker, and the stdout marker never occurs at all.
3. Capture side: an in-process companion test in the same file drives
   `workspace::resolve_selection` with a `MapEnv` carrying `CARGO`, and with
   `SystemCommandRunner` wrapped in a recording runner that keeps each
   `CommandOutput`. It asserts that the stdout marker is only in
   `stdout.bytes`, the stderr marker is only in `stderr.bytes`, and each
   `bytes_seen` equals the stub's output length.

Non-vacuity:

- a control runs the stub directly and sees both markers on its own streams;
- a seeded fault that gives the child the parent's stderr, in a test-only
  runner wrapper, must fail assertion 1.

Reconciliation with [#260] (`D30`): the test names envelope behaviour (the
fields `schema_version`, `kind`, `command`, `status`, and `result` or `error`;
one document per stream; the exit classes), not [#260]'s planned type names.
[#260]'s plan predates the [#257] merge and proposes types that `diagnostic.rs`
already provides. In `EP-M6`, this plan's owner re-checks this section against
[#260]'s then-current head. If [#260] has not rebased by then, the owner
records that in `Outcomes & retrospective`, and the re-check remains their
obligation, tracked by the 4.2.4 roadmap bullet. In neither case does it block
4.4.1.

### `EP-M6` documentation, ADR, and roadmap closure

Assigned: `GAP-illustrative-api`.

1. Write `docs/adrs/adr-0017-backend-provider-contract-and-bookend-capture.md`,
   following the style guide. It records:
   - the decisions in effect: `D3`, `D4` (provider level), `D6`, `D7`, `D8`,
     `D9`, `D11`, `D12`, `D16`, `D17`, `D20` to `D24`, and `D26` to `D38`;
   - the approved supersessions that roadmap 4.4.2 implements (`D27`: `G3` and
     `G12`; `D28`: `G6`);
   - the strongest rejected alternative (sans-I/O providers, from `D3`);
   - that 4.4.1 adds the repository's first Verus proofs, amending ADR-0014's
     "No Verus proof" statement.

   It amends ADR-0014 and ADR-0015. Add amendment notes to both, rather than
   rewriting them.
2. Rewrite cargo-theorem-cli-design.md §12.1 to describe the delivered
   contract, citing ADR-0017 and the proof-shaped decisions. Label what roadmap
   4.4.2 changes.
3. Update `docs/developers-guide.md` §3.8: the provider contract, its reuse
   policy (`Interfaces and dependencies`), the interim refusal, the
   test-support doubles, and the runner-contract suite. Correct the
   `rstest-bdd` version to 0.6.0.
4. Update `docs/repository-layout.md` (`verus/`, `tools/verus/`, and the
   runner's new modules) and `docs/contents.md` (ADR-0017).
5. Leave the users' guides unchanged, and record why in
   `Outcomes & retrospective`.
6. Re-check `EP-H1` against [#260] (`D30`).
7. Tick roadmap 4.4.1 only after every acceptance item passes.

Search for stale claims (excluding completed plans):

```bash
rg -n 'illustrative rather than a frozen|ProtectedInputChannel|4\.4\.1 extends' docs --glob '!docs/execplans/*'
```

## Milestones and plateaus

Each milestone ends with `make check-fmt`, `make lint`, and `make test`
passing, plus `make verus` from `EP-M1` onwards. `G1` to `G13` hold at every
milestone; the conformance check at each boundary confirms it, along with the
trace links and the absence of unapproved interfaces or dependencies.

- `EP-M0`:
  - Outcome: the action's Verus support is recorded.
  - Recovery: nothing to undo.
- `EP-M1`:
  - Outcome: bookend capture is delivered and proved; every [#257] test is
    unchanged and green.
  - Compatibility: none needed. The new variant and field are additive on
    `#[non_exhaustive]` types.
  - Ends PR A.
- `EP-M2`:
  - Outcome: binding is proved; requests are validated; every caller is
    migrated in one commit; the production runner refuses delivery.
  - Recovery: revert the milestone; PR A stays valid.
- `EP-M3`:
  - Outcome: the provider contract is tested with in-test providers.
- `EP-M4`:
  - Outcome: the roadmap success criterion is met, and the contract suite
    passes for both runners.
  - Ends PR B.
- `EP-H1`:
  - Outcome: the specification is complete in this plan and the roadmap.
  - Execution: in 4.2.4's pull request.
- `EP-M6`:
  - Outcome: the documents are reconciled and the roadmap is ticked. Its
    acceptance also includes `make fmt`, `make markdownlint`, `make nixie`, and
    `make spelling`.
  - Ends PR C.

## Concrete steps

Working directory: the repository root. Run the gates sequentially with
`set -o pipefail`, logging each one, and delegate full runs to the `scrutineer`
agent:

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
rg -n '\b(assume|admit)\s*\(|external_body' verus/   # must print nothing
```

Focused commands:

```plaintext
Red:   cargo nextest run -p theoremc-runner --all-features <filter>  -> compile error or failing assertion
Green: cargo nextest run -p theoremc-runner --all-features <filter>  -> selected tests pass
Proof: make verus                                                    -> "verification results:: N verified, 0 errors"
```

Planned Makefile changes (recipes use tabs):

```makefile
override PROVER_TOOLS_REF := $(strip $(shell awk '/^ref:/ { print $$2; exit }' tools/rust-prover-tools/REF))
ifeq ($(origin PROVER_TOOLS_CONTRACT_TEST)$(origin PROVER_TOOLS),command linecommand line)
else
override PROVER_TOOLS := $(UV) tool run --python 3.14 \
	--from git+https://github.com/leynos/rust-prover-tools@$(PROVER_TOOLS_REF) prover-tools
endif
VERUS_PROOF_FILE ?= verus/runner_contract.rs
VERUS_FLAGS ?=

install-verus: ## Install the pinned Verus release into .verus/
	$(PROVER_TOOLS) verus install --repo-root .

verus: ## Verify the runner kernels with Verus (requires install-verus)
	$(PROVER_TOOLS) verus run --repo-root . --proof-file "$(VERUS_PROOF_FILE)" $(VERUS_FLAGS)
```

## Validation and acceptance

4.4.1 is complete when all of the following hold. None of them requires roadmap
4.4.2, or the `EP-H1` test passing.

- `cargo nextest run -p theoremc-runner --all-features` passes. The scenario "A
  fake provider exercises every capability without process-global state" fails
  before `EP-M4` and passes after.
- `make verus` reports every lemma verified with zero errors, and the
  forbidden-construct search prints nothing. `verus_mirror` fails when a marked
  production body is edited without its mirror; check this once with a
  temporary edit, then revert it.
- A bookend test with a 16-byte head and a 16-byte tail, whose child writes
  4,096 bytes to each stream, reports `bytes_seen = 4096`,
  `bytes_retained = 32`, `limit_bytes = 32`, and `truncated = true` on both
  streams. Each `head()` starts with its stream's head marker, each `tail()`
  ends with its stream's tail marker, and no marker appears in the other
  stream's capture.
- A request missing a declared protected input returns
  `CommandError::ProtectedInput(BindingFault::Missing { name: "token" })` from
  both runners, and no marker file is created. A valid request declaring
  `token` returns `ProtectedDeliveryUnavailable { name: "token" }` from
  `SystemCommandRunner`, with no marker file, and is recorded by
  `ScriptedCommandRunner`.
- Every test that existed on `main` at `5367a19` passes, edited only by the
  recorded `CommandRequest` migration.
- `make check-fmt`, `make lint`, `make test`, `make markdownlint`,
  `make nixie`, and `make spelling` pass.
- `EP-H1`'s specification and the roadmap handoff are present and re-checked
  (`D30`).

## Idempotence and recovery

Each milestone is one or more commits that can be reverted alone. The stacked
pull requests are rebased with `gh stack rebase` after the boundary checks of
the `github-stacks` skill. `make install-verus` reuses an existing
installation. Process tests write only under `tempfile` directories. Seeded
faults and the tripwire check are temporary edits: revert them with
`git restore` and delete any `proptest-regressions` file they create.

## Artefacts and notes

- 2026-12-02, `EP-M1` gate evidence at `dfc0686`:
  - `make check-fmt`, `make lint`, `make markdownlint`, `make nixie`,
    `make spelling`, and `make verus` all exited 0; Verus reported "14
    verified, 0 errors".
  - The forbidden-construct search
    `rg -n '\b(assume|admit)\s*\(|external_body' verus/` exited 1 with no
    output.
  - The nextest run reported 1252 passed, 1 timed out (the Kani scenario
    above), and 3 not run. The raised-ceiling rerun of that binary reported 26
    passed, 0 failed, 0 skipped in 843 s; the workspace doctest run reported
    every package's doctests passing.
- 2026-12-02, `EP-M0` evidence:
  - The shared action at `bd052c68a4792e92c3272fb1b6ea3b594f3ab7f3` declares
    `inputs.tools` as a space-separated list from `kani`, `verus`, and `z3`,
    and its `verus` option also installs `z3`. `verus.yml` therefore installs
    through the action and needs no local duplicate.
  - The pinned `verus-0.2026.11.29.f823b28-x86-linux.zip` archive bundles
    `z3` beside the `verus` wrapper, so `make verus` needs no separate solver
    install locally. Its digest, `1cb9ec46…`, matches both the plan's earlier
    measurement and the release asset digest GitHub reports.
- 2026-12-01, `EP-M0` evidence:
  - `make install-verus` reported "Installed Verus 0.2026.11.29.f823b28".
  - The probe proof (`Vec::get`, `Vec::get_mut`, and index assignment, with
    `final(v)` postconditions) reported "verification results:: 4 verified, 0
    errors".
  - Verus requires `final(...)` rather than a bare mutable reference in
    postconditions.
- The prototype bookend-capture patch, written before the plan was approved and
  never committed, is kept outside the repository at
  `/tmp/4-4-1-bookend-capture-prototype.patch`. It may inform `EP-M1`, but it
  is not evidence.

## Interfaces and dependencies

### Normative for 4.4.1

Package `crates/theoremc-runner`, existing since [#257]. Unless named below,
its flat modules, public types, field types, and builders stay exactly as on
`main`.

Additions:

- `camino = "1.2.2"` as a dependency.
- Dev-dependencies: `rstest-bdd = "0.6.0"`, `rstest-bdd-macros = "0.6.0"`,
  `googletest = "0.14.3"`, and `insta = "1.47.2"`.
- The feature `test-support = []`.
- `[[test]]` entries with `required-features = ["test-support"]` for
  `runner_contract`, `backend_provider_contract_bdd`, and `no_global_state`.

No `rustix`, `serde`, or `[[bin]]` target (`D34`).

The final module layout (all flat, as `D21` requires):

```plaintext
crates/theoremc-runner/src/
  lib.rs, error.rs, output.rs, spec.rs, stream.rs, system.rs   (existing)
  capture.rs                                                    (EP-M1)
  protected.rs, binding_kernel.rs, cancel.rs, request.rs        (EP-M2)
  backend/{mod, identity, descriptor, context, release, install,
           health, outcome, lifecycle, execution, replay, provider,
           validate, error}.rs                                  (EP-M3)
  test_support/{mod, scripted_runner, fake_backend}.rs           (EP-M4)
verus/runner_contract.rs, verus/capture_accounting.rs, verus/protected_binding.rs
```

Runner additions (`EP-M1`, `EP-M2`):

```rust
pub const MAX_RETAINED_BYTES: usize = 16 * 1024 * 1024;

#[non_exhaustive]
pub enum OverflowPolicy { Fail, Truncate, Bookend { head_bytes: usize } }

impl StreamLimit {
    pub const fn bookend(head_bytes: usize, tail_bytes: usize) -> Self; // clamps head + tail to the ceiling
    pub const fn backend_default() -> Self;                             // 4 MiB head, 12 MiB tail
}

impl CapturedStream {                       // existing public fields kept; adds `pub head_bytes: u64`
    pub fn from_bookends(head: Vec<u8>, tail: Vec<u8>, bytes_seen: u64, limit_bytes: u64) -> Self;
    pub fn head(&self) -> &[u8];
    pub fn tail(&self) -> &[u8];
}

impl CommandSpec {                          // adds `pub protected_inputs: Vec<ProtectedInputDeclaration>`
    pub fn with_protected_input(self, declaration: ProtectedInputDeclaration) -> Self;
}

pub struct ProtectedInputDeclaration {
    pub name: ProtectedInputName,
    pub input_ref: ProtectedInputRef,
    pub delivery: DeliveryMode,
}
#[non_exhaustive] pub enum DeliveryMode { Stdin }
pub struct ProtectedInputChannel { /* BTreeMap<ProtectedInputRef, ProtectedValue> */ }
impl ProtectedInputChannel {
    pub fn insert(&mut self, input_ref: ProtectedInputRef, value: ProtectedValue) -> Result<(), ChannelError>;
}
pub struct ProtectedValue { /* bytes; redacted Debug; no Display, Clone, or Serialize */ }

#[derive(Clone)] pub struct CancellationSignal { /* Arc<AtomicBool> */ }
impl CancellationSignal { pub fn cancel(&self); pub fn is_cancelled(&self) -> bool; }

pub struct CommandRequest<'a> { /* spec, Option<&channel>, Option<&cancellation> */ }
impl<'a> CommandRequest<'a> {
    pub fn new(spec: &'a CommandSpec) -> Self;
    pub fn with_inputs(self, inputs: &'a ProtectedInputChannel) -> Self;
    pub fn with_cancellation(self, cancellation: &'a CancellationSignal) -> Self;
    pub fn validate(&self) -> Result<ValidatedRequest<'a>, CommandError>; // cancellation, modes, then binding
}

pub trait CommandRunner {
    fn run(&self, request: &CommandRequest<'_>) -> Result<CommandOutput, CommandError>;
}

// CommandError gains (existing variants unchanged):
//   ProtectedInput(BindingFault)                       -- invalid for every runner
//   UnsupportedDelivery { name: ProtectedInputName }   -- invalid for every runner
//   ProtectedDeliveryUnavailable { name: ProtectedInputName } -- SystemCommandRunner only, until 4.4.2 (D35)
//   CancelledBeforeStart                                -- invalid for every runner
#[non_exhaustive]
pub enum BindingFault {
    DuplicateDeclared { name: ProtectedInputName },
    Missing { name: ProtectedInputName },
    Extra { position: usize },
}
```

Provider contract (`EP-M3`, `src/backend/`):

```rust
pub trait BackendProvider: Send + Sync {
    fn descriptor(&self) -> &BackendDescriptor;
    fn lifecycle(&self) -> &dyn BackendLifecycle;
    fn execution(&self) -> Option<&dyn BackendExecution>;
    fn replay(&self) -> Option<&dyn BackendReplay>;
    fn capabilities(&self) -> CapabilitySet { /* declared plus Replay derived from replay() */ }
}

pub trait BackendLifecycle: Send + Sync {
    fn discover(&self, probe: &ProbeContext<'_>, request: &DiscoveryRequest) -> Result<Installation, BackendError>;
    fn resolve(&self, request: &VersionRequest) -> Result<ResolvedRelease, BackendError>;
    fn plan_install(&self, request: &InstallRequest<'_>) -> Result<InstallPlan, BackendError>;
    fn check(&self, probe: &ProbeContext<'_>, installation: &Installation) -> Result<HealthReport, BackendError>;
    fn plan_preparation(&self, request: &PreparationRequest<'_>) -> Result<InstallPlan, BackendError>;
}

pub trait BackendExecution: Send + Sync {
    fn plan_run(&self, planning: &PlanningContext<'_>, installation: &Installation, request: &BackendRunRequest)
        -> Result<RunPlan, BackendError>;
    fn parse_run(&self, request: &BackendRunRequest, output: &CommandOutput) -> Result<BackendRunResult, BackendError>;
}

pub trait BackendReplay: Send + Sync {
    fn plan_replay(&self, planning: &PlanningContext<'_>, installation: &Installation, request: &ReplayRequest)
        -> Result<RunPlan, BackendError>;
    fn parse_replay(&self, request: &ReplayRequest, output: &CommandOutput) -> Result<ReplayResult, BackendError>;
}

pub fn validate_provider(provider: &dyn BackendProvider) -> Result<(), ProviderContractError>;
pub fn validate_run_plan(plan: &RunPlan) -> Result<(), BackendError>; // absolute program, UTF-8 args, limits <= ceiling
pub fn interpret_runner_failure(request: &BackendRunRequest, error: &CommandError)
    -> Result<BackendRunResult, BackendError>;                         // D33; replaced by Termination data in 4.4.2

pub struct PlanningContext<'a> {
    environment: &'a EnvironmentSnapshot, host: HostTarget, workspace_root: &'a Utf8Path, sources: &'a ReleaseSourcePolicy,
}
pub struct ProbeContext<'a> { planning: &'a PlanningContext<'a>, runner: &'a dyn CommandRunner,
                              cancellation: Option<&'a CancellationSignal> }
pub struct EnvironmentSnapshot { /* BTreeMap<String, String>; program_candidates(name) -> Vec<Utf8PathBuf> */ }
pub struct DiscoveryRequest { configured_program: Option<Utf8PathBuf>, managed_root: Option<Utf8PathBuf> }
pub struct VersionRequest { version: BackendVersion, checksums: ChecksumPins }           // exact versions only
pub struct ResolvedRelease { backend: BackendId, version: BackendVersion,
                             artefacts: BTreeMap<HostTarget, ReleaseArtefact>,
                             required_toolchain: Option<ToolchainName> }
pub struct ReleaseArtefact { source: ReleaseSource, sha256: Sha256Digest }
pub enum ReleaseSource { Https(HttpsUrl), LocalArchive(Utf8PathBuf),
                         CargoCrate { name: CrateName, version: BackendVersion } }
pub struct InstallRequest<'a> { release: &'a ResolvedRelease, planning: &'a PlanningContext<'a>,
                                staging_root: &'a Utf8Path }
pub struct PreparationRequest<'a> { installation: &'a Installation, health: &'a HealthReport,
                                    planning: &'a PlanningContext<'a>, policy: PreparationPolicy }
pub struct InstallPlan(Vec<InstallStep>);   // validate(&ReleaseSourcePolicy); paths relative to the staging root
pub enum InstallStep { Download { artefact: ReleaseArtefact, limits: DownloadLimits },
                       Extract { archive: Utf8PathBuf, destination: Utf8PathBuf },
                       Normalize { expected_root: Utf8PathBuf }, Command(CommandSpec) }
pub struct DownloadLimits { max_bytes: u64, connect_timeout: Duration, total_timeout: Duration }
pub struct HealthReport { probes: Vec<HealthProbe>, required_toolchain: Option<RequiredToolchain>,
                          status: HealthStatus }
pub struct BackendRunRequest { target: RunTarget, arguments: Vec<BackendArgument> }
pub enum RunTarget { Suite { harnesses: Vec<HarnessName> }, ProofFile(Utf8PathBuf) }
pub enum BackendArgument { Public { name: ArgumentName, value: String },
                           ProtectedSecret { name: ProtectedInputName, input_ref: ProtectedInputRef } }
pub struct RunPlan { command: CommandSpec, artefacts: Vec<ExpectedArtefact> }
pub struct BackendRunResult { outcomes: Vec<TargetOutcome>, partial: bool }
pub struct TargetOutcome { native_target: NativeTarget, status: ProofStatus, reason: Option<StatusReason> }
pub enum ProofStatus { Proved, Falsified, Unreachable, Undetermined, Unsupported, ExecutionError } // ADR-0007
pub enum StatusReason { ResourceExhaustion, TimedOut, Cancelled, OutputTruncated }
pub enum Capability { Install, Preparation, SuiteExecution, ProofFileExecution, Replay }
pub enum BackendError { Unsupported { capability: Capability }, NotInstalled { reason: NotInstalledReason },
                        InvalidRequest { reason: InvalidRequestReason }, UnsupportedHost { host: HostTarget },
                        UnexpectedOutput { reason: OutputReason }, Command(Box<CommandError>) }
impl BackendError { pub fn code(&self) -> BackendErrorCode; } // stable dotted strings, e.g. "backend.not_installed"
```

These shapes are normative: names, inputs, outputs, and the variants listed.
Field visibility follows the crate's convention: `#[non_exhaustive]` with
public fields for data the runner returns, and private fields with constructors
for validated request types. Field lists may grow if the change is recorded in
the `Decision log`.

Test support (`EP-M4`, feature `test-support`): `ScriptedCommandRunner`
(`expect`, `run`, `recorded`, `verify`),
`FakeBackend::new(EnvironmentSnapshot)`, and
`FakeBackend::without_replay(EnvironmentSnapshot)`.

Reuse policy (copied into the developers' guide in `EP-M6`):

- `theoremc-runner` owns every backend process start, and `SystemCommandRunner`
  is the only production adapter.
- Providers depend on `backend` and the runner's request and output types. They
  never touch `std::process` or `crate::system`, and they pass every planned
  spec through `validate_run_plan`.
- The composition root (the `cargo-theorem` binary, from roadmap 4.4.3) builds
  the runner, `EnvironmentSnapshot`, `ReleaseSourcePolicy::https_only()`, and
  the providers once.
- Other crates use `test_support` only from tests.

### Anticipated roadmap 4.4.2 extensions (not delivered by 4.4.1)

These are recorded so that 4.4.2 can plan against them. No 4.4.1 test,
criterion, or interface depends on them.

- `CommandOutput` gains three fields, and `CommandError::TimedOut` is
  retired. `interpret_runner_failure` is replaced by interpreting
  `Termination`, and `parse_run` keeps its signature. The new fields are
  sketched below.

  ```rust,ignore
  termination: Termination {
      cause: StopCause,        // Completed | TimedOut | Cancelled
      status: NativeStatus,    // Exited { code } | Signalled { signal }
      escalation: Escalation,  // None | Graceful | Forced
  },
  delivery: DeliveryOutcome,   // NotRequested | Written | Incomplete { kind } | Abandoned
  drain: DrainOutcome,         // Clean | DescendantsTerminated | PipesAbandoned
  ```

- Per-request supervision limits with `grace` (up to 30 s) and `drain` (up to
  10 s), giving the run bound `deadline + grace + 2 × drain + 1 s`.
- `SystemCommandRunner` delivers a stdin protected input and stops returning
  `ProtectedDeliveryUnavailable`.
- `system.rs` and `stream.rs` are restructured around the single-thread poll
  loop, in flat modules or a `process/` submodule as that plan decides.
  `wait-timeout` is removed, and `rustix` is added.
- The fake-tool executable (`D18`, `D19`).

## Carried forward to roadmap 4.4.2

This section is the starting specification for roadmap 4.4.2's ExecPlan ("Own
backend process trees in the command runner"). It holds the scope, decisions,
and verification obligations this plan developed before `D29` split them out.
4.4.1 implements none of it.

Approved contract changes, recorded in ADR-0017, which 4.4.2 implements and
records as ADR-0017 amendments to ADR-0014 and ADR-0015:

- `D27`, superseding `G3` and `G12`: the runner clears the child environment
  and applies exactly the spec's environment. Programs must be absolute. The
  4.2.1 `cargo metadata` adapter must then supply `PATH`, `HOME`, and Rustup
  variables from its injected environment, and must resolve `cargo` to an
  absolute path, for example with `EnvironmentSnapshot::program_candidates`.
- `D28`, superseding `G6`: timeouts and cancellations return `Termination` data
  with the native status and partial captures. `map_command_error` and
  `check_exit` in `crates/cargo-theorem/src/workspace/cargo_adapter.rs` move the
  `cargo.timed_out` mapping to the new shape. [#257]'s
  `a_deadline_kills_and_reaps_the_child` and related tests are updated in the
  same commit.
- `G2` changes only for requests with a protected input, which get a piped
  stdin.
- `G7` and `G8` are strengthened, not weakened:
  - the owned process group: `SIGTERM`, `SIGCONT`, grace, then `SIGKILL`;
  - exit observed with a non-reaping
    `rustix::process::waitid(…, EXITED | NOHANG | NOWAIT)`;
  - every group signal sent while the leader is an unreaped zombie, with
    `ESRCH` treated as "gone";
  - the leader reaped last, with a guard that kills and reaps on early return;
  - a single-thread `rustix::event::poll` loop over non-blocking pipes, which
    abandons pipes at the run bound instead of detaching threads.

Decisions to carry: `D5`, `D13`, `D14`, `D15`, `D18`, and `D19`, with the
precedence rule that the cause is `Completed` exactly when the leader's exit
was observed before any signal. Also carry the drain policy: after a normal
exit, signal the group only if the pipes stay open past `drain`.

Invariants to discharge:

- `INV-env-exact`: the child sees exactly the spec's environment and working
  directory.
- `INV-native-status`: the native status is kept for every stop cause.
- `INV-cause-precedence`.
- `INV-bounded-return`: within the run bound, including when descendants hold
  pipes or call `setsid`.
- `INV-group-reaped`: no live group member after a timeout, a cancellation, or
  a terminated drain.
- `INV-no-stray-signal`: a reaped group is never signalled.
- `INV-delivery`: a stdin secret reaches the child and nothing else. Restate
  `AXIOM-child-echo`.

Method: process integration tests with the fake tool, using readiness files
instead of sleeps, liveness checks that treat a missing `/proc` entry, a
zombie, or a changed start time as gone, a nextest `process-runner` group with
`max-threads = 2`, and fake tools that exit within 30 s or when their parent
changes. Add an exhaustive `rstest` table for the pure `next_action` decision
function. The forced-kill path is tested through
`/bin/sh -c 'trap "" TERM; exec "$0" "$@"'`.

Axioms to carry:

- `AXIOM-process-group`;
- `AXIOM-pgid-pinned`: no identifier reuse while a zombie holds it;
- `AXIOM-sole-reaper`: nothing else calls `waitpid(-1)` or ignores `SIGCHLD`;
- `AXIOM-group-containment`;
- `AXIOM-sigignore-exec`;
- `AXIOM-sigpipe`;
- `AXIOM-env-clear`;
- `AXIOM-monotonic`.

Probes: the safety and availability at Rust 1.89 of `rustix` 1.1.5's
`process::kill_process_group`, `process::waitid` with `NOWAIT`, `event::poll`,
and non-blocking pipe configuration.

Ordering: roadmap 4.4.3 and 4.4.6 require 4.4.2 (`D37`), so 4.4.2 lands before
any command that installs or runs a backend. The composition root that maps
`SIGINT` and `SIGTERM` to the cancellation signal arrives in 4.4.3, after the
runner can enforce it.

Risks: process-group identifier reuse; descendants that hold pipes open or
escape the group; flaky timing tests on shared hosts; the loss of `SIGINT`
delivery to a child in its own process group, which makes the composition root
responsible for mapping `SIGINT` and `SIGTERM` to the cancellation signal; and
parent death, which needs `unsafe` `pre_exec` and stays a residual risk.

Budget guidance: about 2,400 net code lines (900 production, 300 fake tool,
1,200 tests), calibrated as in this plan's `Tolerances`.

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
  - an interface and module-layout reconciliation that keeps [#257]'s types and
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

- 2026-12-01: approval-readiness pass after `D26` to `D31`. The plan body was
  rewritten around 4.4.1's actual deliverables:
  - new `Scope` section;
  - purpose and success criteria restricted to `EP-M0` to `EP-M4`, the
    `EP-H1` specification, and `EP-M6`;
  - every supervision obligation (process groups, non-reaping waits,
    cancelling running children, stdin delivery, environment isolation,
    timeouts as data, and the fake tool) moved to
    `Carried forward to roadmap 4.4.2`;
  - interfaces split into the normative 4.4.1 surface over [#257]'s flat
    modules and labelled 4.4.2 extensions;
  - constraints and the fitness test corrected so that they permit `G1` to
    `G13`;
  - runner-contract parity and the interim refusal made precise (`D35`);
  - the secrecy guarantee scoped against child echo (`AXIOM-child-echo`);
  - `REQ-json-isolation` aligned with `D26`;
  - the `EP-H1` re-check made non-blocking;
  - the ADR file named
    `adr-0017-backend-provider-contract-and-bookend-capture.md`;
  - supervision probes and the `rustix` and `serde` dependencies dropped
    (`D34`);
  - budget classification aligned with 4.2.1 (`D36`) and budgets
    re-estimated at 8,350 code lines cumulative.

  The decision log, surprises, and earlier revision notes are preserved, with
  status annotations. `D32` to `D36` were added; Q6 and Q7 are new and do not
  block.
- 2026-12-01: recorded the maintainer's answers to Q6 (4.4.3 requires 4.4.2,
  and 4.4.6 keeps that requirement; `D37`) and Q7 (no notification for the
  other ADR claimants; `D38`), and updated the roadmap. No question remains
  open. Scope, interfaces, and budgets are unchanged.

[#257]: https://github.com/leynos/theoremc/pull/257
[#260]: https://github.com/leynos/theoremc/pull/260
[#280]: https://github.com/leynos/theoremc/pull/280
[#281]: https://github.com/leynos/theoremc/pull/281
[#285]: https://github.com/leynos/theoremc/pull/285
