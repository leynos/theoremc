# Align the workspace lint baseline with `leynos/netsuke` (issue #98)

This ExecPlan is a living document. Keep it current as work proceeds, and
record progress and lessons here rather than relying on working memory.

## Purpose

Issue #98 asks TheoremC to raise its `[workspace.lints.*]` tables to the current
`leynos/netsuke` baseline, treating Netsuke as the minimum and keeping any
stricter TheoremC rule. It also asks for the `unsafe` environment-mutation test
helper to be removed rather than exempted.

Two earlier pull requests landed most of the policy, and a third is open:

- #233 added the zero-finding rules: `missing_assert_message`,
  `unknown_lints`, `renamed_and_removed_lints`, the six rustdoc rules, and
  `unexpected_cfgs` with `check-cfg` for `cfg(kani)` and `cfg(dylint_lib)`.
- #234 added `disallowed_methods` with the environment table in `clippy.toml`,
  `unsafe_code = "forbid"`, and deleted the `EnvGuard`/`ENV_LOCK` helper in
  favour of an injected reader. Every remaining boundary read carries a narrow,
  reasoned `#[expect]`.
- #235 added `missing_docs_in_private_items` after documenting the private
  items it reports.
- PR #261 (open, green) proves the policy is live with
  `tests/lint_policy_execution.rs`.

A byte-level comparison against `leynos/netsuke@main` (retrieved 2026-11-23)
now shows no missing Clippy, Rust, or rustdoc rule. At the time of that
comparison TheoremC additionally denied `cognitive_complexity`; #282 later
moved that gate to Whitaker's macro-aware rule at the same threshold, so the
tables now match the baseline with no Clippy addition at all.

What remains is the work the earlier layers deliberately deferred:

1. The generated Kani gate still emits `#[expect(unexpected_cfgs)]`. With
   `cfg(kani)` now registered in the workspace, an expect that a consumer
   fulfils becomes an *unfulfilled expectation*; under `-D warnings` that is an
   error. Generated code must compile under configurations the macro cannot
   know, so it needs a scoped `allow` with a reason.
2. No test proves an ordinary consumer compiles under `-D warnings` with
   `cfg(kani)` registered and with it unregistered.
3. The three tables carry no divergence comments, which the acceptance
   criteria require ("any deliberate divergence is documented next to the
   relevant setting").
4. No semantic contract test pins the minimum rule set, so a future deletion
   would only be caught by a behavioural test that covers some rules.
5. ADR-0013 still says the alignment "remains separate work", and no record
   states the baseline, its retrieval date, the divergences, or the generated
   Kani gate decision.

## Outcome

- All three root tables equal or exceed the Netsuke baseline, with each
  divergence explained by a comment beside the setting it affects.
- `unsafe_code = "forbid"` holds with no crate-wide exception, and the deleted
  guard helper is not mentioned anywhere as if it still existed.
- The generated Kani module compiles under `-D warnings` whether or not the
  invoking crate registers `cfg(kani)`, proved by two independent consumer
  builds in the BDD suite.
- `tests/lint_policy_contract.rs` parses the manifest and `clippy.toml`
  semantically and fails if a baseline rule is removed or downgraded.
- A new ADR records the baseline, its retrieval date, adopted rules,
  divergences, boundary expectations, and the generated-gate decision;
  ADR-0013, the developers' guide, and the design document are current.

## Scope

In scope: the root `Cargo.toml` lint tables, `clippy.toml` comments, the proc
macro's generated Kani gate and its golden tokens, the macro BDD fixtures and
steps, a new manifest contract test, and documentation.

Out of scope: adding `cfg(verus)` (no Verus cfg exists; ADR-0007 keeps the
backend planned), adding a `shell_quote` disallowed method (no such
dependency), and any change to the lint *levels* already adopted.

## Constraints

- Do not weaken a lint entry to make a gate pass. A finding is fixed at source
  or resolved with a narrow, reasoned `#[expect]`.
- No blanket `allow` attributes. The one `allow` this plan introduces is the
  generated Kani gate, which is emitted into consumer crates where no
  expectation can be fulfilled reliably.
- Every `assert!`/`assert_eq!` carries a diagnostic message with a reason.
- Code files stay under 400 lines, per AGENTS.md; Markdown records such as this
  plan are outside that limit. Markdown prose wraps at 80 columns and code
  blocks at 120.
- The canonical gates are `make check-fmt`, `make lint`, `make test`,
  `make msrv`, `make markdownlint`, `make nixie`, `make spelling`, and
  `make typecheck`.

## Relevant documents

- `docs/adrs/adr-0013-workspace-complete-lint-gate.md`
- `docs/adrs/adr-0007-verus-backend-preservation-invariants.md`
- `docs/developers-guide.md` (lint policy and environment-injection passages)
- `docs/theoremc-design.md` (§7.2, generated cfg boundary)
- `docs/documentation-style-guide.md`

## Milestones

### Milestone 1: make the generated Kani gate configuration-independent

Acceptance:

- `crates/theoremc-macros/src/render.rs` emits a reasoned, module-scoped
  `allow(unexpected_cfgs)` in place of the `expect`.
- `crates/theoremc-macros/src/tests_support.rs` and the golden snapshot match.
- `cargo test -p theoremc-macros` passes, including trybuild.
- Clippy's `allow_attributes` does not fire on the generated output under
  `make lint`.

Acceptance commands: `cargo nextest run -p theoremc-macros`, `make lint`.

### Milestone 2: prove strict-warning consumers on both cfg configurations

Acceptance:

- The fixture manifest builder can emit `[lints.rust] unexpected_cfgs` with
  `check-cfg = ["cfg(kani)"]`.
- The Cargo runner can build a fixture with `RUSTFLAGS=-D warnings`, preserving
  status and diagnostics on failure.
- Two new BDD scenarios build independent consumers, one registering `cfg(kani)`
  and one not. Both pass. The existing Kani scenarios are unchanged.

Acceptance commands: `cargo nextest run --test theorem_file_macro_bdd`.

### Milestone 3: document the policy and lock it with a contract test

Acceptance:

- Each divergence carries a comment beside the setting in `Cargo.toml` and
  `clippy.toml`.
- `tests/lint_policy_contract.rs` parses the manifest and `clippy.toml` and
  asserts the baseline rule set, `unsafe_code = "forbid"`, parsed `check-cfg`
  elements, workspace inheritance for every package, and the seven `std::env`
  disallowed methods with reasons.
- `docs/adrs/adr-0018-netsuke-lint-baseline-alignment.md` records the
  decision; ADR-0013's "remains separate work" sentence now points at it.
- The developers' guide and design document describe the current policy.

Acceptance commands: the full gate list above.

## Progress log

- 2026-11-23: Oriented. Read the issue, the CodeRabbit plan, and the current
  tree. Confirmed by direct comparison with `leynos/netsuke@main` that no
  baseline rule is missing; `cognitive_complexity` was then the only extra.
  Confirmed `unsafe` code is gone and the guard helper deleted by #234.
  Remaining work is the generated gate, the consumer proof, divergence
  comments, the contract test, and documentation.
- 2026-11-23: Milestone 1 done in source. `render.rs` emits a reasoned,
  module-scoped `allow(unexpected_cfgs)`; the macro doc example, the expected
  tokens in `tests_support.rs`, and the golden snapshot agree. Added a fast
  unit test in `render_tests.rs` that fails if the gate reverts to `expect`, so
  the regression does not depend solely on the slow consumer builds.
- 2026-11-23: Milestone 2 done in source. `ConsumerCfgRegistration` selects
  whether a fixture consumer declares `check-cfg = ["cfg(kani)"]`;
  `cargo_run_denying_warnings` sets `RUSTFLAGS=-D warnings` on the child and
  clears `CARGO_ENCODED_RUSTFLAGS`, which Cargo would otherwise prefer. Two
  feature scenarios and their step bindings build independent consumers in both
  configurations. Unit tests cover the manifest builder in each mode.
- 2026-12-12: Milestone 3 complete. Divergence comments are in `Cargo.toml`
  and `clippy.toml`; `tests/lint_policy_contract.rs` and its support modules
  pin the baseline, the effective-level precedence and the property invariants;
  ADR-0018 records the baseline; ADR-0013, `docs/contents.md`, the developers'
  guide and the design document are updated. The rebase onto `17c19a6` and the
  review-round repairs are recorded below. Two gates remain unverified: the
  whole-suite `make test` run on this host (the hosted `build-test` job passes)
  and the literal `cargo modules graph --acyclic` command (not applicable as
  written; see the acyclicity section).
- Lesson: `make check-fmt` runs `mdtablefix` over tracked Markdown, and
  `make fmt` regenerates `typos.toml`. Run both before committing documentation.

## Findings recorded during implementation

- The design document already described the `allow`-based gate while the
  generator still emitted `expect`, so the code was the drift, not the prose.
- The defect was reproduced outside the suite with `rustc` directly, using
  `--check-cfg=cfg(docsrs,test)` to match what Cargo always passes (without any
  `--check-cfg`, `unexpected_cfgs` stays dormant and `expect` looks fine):

  | generator | `cfg(kani)` registered              | unregistered |
  | --------- | ----------------------------------- | ------------ |
  | `expect`  | fails: unfulfilled lint expectation | passes       |
  | `allow`   | passes                              | passes       |

  This is why the paired BDD builds matter: a single build in one configuration
  would have missed the failure entirely.
- `panic_in_result_fn` is denied, and no existing `Result`-returning function in
  the workspace contains an assertion. The contract test therefore keeps its
  helpers assertion-free and puts every assertion in a test body, using
  `.expect` there, which `allow-expect-in-tests` permits.
- `tests/lint_policy_contract.rs` starts `cargo metadata`, so it joins the
  `nested-cargo-builds` group in `.config/nextest.toml` alongside the other
  compiler-spawning tests.
- Clippy's `allow_attributes` check skips attributes with
  `span.from_expansion()` or `is_from_proc_macro`, so the generated `allow` is
  exempt from the restriction that bans handwritten `allow` attributes. The
  fallback that would have required every consumer to register `cfg(kani)` is
  therefore unnecessary.
- Residual risk: no theorem files exist in this workspace, so the generated
  module is never compiled under the workspace lint tables and
  `missing_docs_in_private_items` cannot see it. Should a future `theorems/`
  directory expose a finding there, the fix belongs in `render.rs`, as the plan
  states, rather than at each call site.
- `tests/theorem_file_macro_bdd.rs` was already 482 lines on `main`, above the
  400-line ceiling, and this branch's bindings took it further. It is now
  split: the step bindings and their assertion types live in
  `theorem_file_macro_bdd/steps.rs` (389 lines) and the root keeps the scenario
  declarations and shared theorem documents (224 lines). `cargo_runner.rs`
  (369) and `cargo_runner_tests.rs` (309) are likewise inside the limit, as are
  the contract test (256), its precedence module (354), its property module
  (173), its policy reader (289) and its baseline table (190).
- The contract test first used `toml = "1.1"`, but the rebase onto `main` at
  `17c19a6` brought `tests/lint_manifest_contract.rs`, which parses documents
  through `toml::Value`'s `FromStr`. toml 1.x removed that document parse, so
  the dependency stays on the upstream pin, `toml = "0.8.23"`. The contract
  models Cargo's priority and name ordering itself, so it needs no
  `preserve_order` feature. The toml 0.8.23 tree declares Rust 1.85, inside the
  repository's 1.89 floor.

## Gate results

- `cargo fmt --all -- --check`: pass.
- `make markdownlint`: pass (after `markdownlint-cli2 --fix` corrected a table
  style in this plan).
- `mdtablefix --check --git --include-untracked ...`: pass.
- `make spelling`: pass (after "handwritten" replaced the hyphenated form).
- `make check-adr-rfc-names`: pass; 15 records and 101 local links checked.
- `cargo nextest run -p theoremc-macros`: 51 of 52 passed on the first run; the
  trybuild case hit nextest's 600 s allowance under host compile-queue
  contention and was re-run directly. No assertion failure occurred.
- Full `make lint`, `make test`, and `make msrv`: delegated to `scrutineer`
  once the targeted checks finished, because the shared compiler pool was
  saturated by other agents (hundreds of queued crates, waits over 150 s).

### Gate run on the pre-rebase head `56eb35a`

The branch was later rebased onto `17c19a6`, after `main` gained the
private-item documentation change (#278), so the commit SHAs quoted for earlier
rounds no longer resolve from the branch tip. At the rebased head both
lint-contract suites pass: 12 tests from upstream's `lint_manifest_contract`
and 15 from `lint_policy_contract`, and Clippy is clean on both targets.

| Gate                                    | Result                               |
| --------------------------------------- | ------------------------------------ |
| `make check-fmt`                        | pass                                 |
| `make lint` (rustdoc, Clippy, Whitaker) | pass                                 |
| `make msrv`                             | pass                                 |
| `make typecheck`                        | pass                                 |
| `make markdownlint`                     | pass                                 |
| `make nixie`                            | pass                                 |
| `make spelling`                         | pass                                 |
| `make check-adr-rfc-names`              | pass                                 |
| wildcard-import Clippy                  | pass                                 |
| `make test`                             | see below                            |
| `cargo modules graph --acyclic`         | not applicable as written; see below |

At that pre-rebase head, hosted `build-test`, `coverage`, Kani, CodeScene and
Gecko all passed. The wildcard-import Clippy run
(`-D clippy::wildcard_imports`) and `make nixie` were repeated there.

The baseline was re-checked again on 2026-12-11, when Netsuke `main` stood at
`deec7977`. The Clippy and rustdoc tables are unchanged from the original
comparison, and the Rust table adds only `cfg(netsuke_runtime)`, a
Netsuke-specific cfg that TheoremC does not register; the omission is recorded
beside the setting in `Cargo.toml` and in ADR-0018.

#### Acyclicity gate investigation

`cargo-modules` is not part of the provisioned toolchain. It was installed with
`cargo binstall cargo-modules` (0.28.0) to run the approved gate. Version
0.28.0 renames the old `graph` subcommand to `dependencies`, so the literal
command no longer exists.

`cargo modules dependencies --acyclic` does not yield a usable pass/fail gate
for this workspace:

- The full item graph reports
  `theoremc_macros::error::MacroExpansionError` and its inherent method
  `to_compile_error(&self)` as a cycle. The method's `&self` reference creates
  the return edge to the type that owns it. The tool's own README demonstrates
  the same owns/self-reference pattern on its own source, and the display
  filters (`--no-fns`, `--no-types`, `--no-owns`) do not affect the check.
- Restricting the graph to modules leaves only `uses` edges between parents and
  their child modules, which are mutual by construction in Rust: the parent
  declares the child and the child refers back through `super::`. A module-only
  cycle check reports such parent/child pairs for `theoremc-build-support`,
  `theoremc-core` and `theoremc-runner`, so no crate with submodules can pass.
- With `--all-features`, the tool panics inside `ra_ap_hir` 0.0.358 for
  `theoremc-build-support`, `theoremc-core` and `theoremc-runner`. The flat
  root package `theoremc` and `test-helpers` are trivially acyclic, and
  `theoremc-macros` passes the module-only check.

The approved gate is therefore recorded as not applicable as written rather
than as a pass.

Two alternative checks were run instead, and both are acyclic. Their
equivalence to the approved gate is not established. The workspace crate
dependency graph from `cargo metadata` has no cycle, whether only normal and
build dependencies are followed or dev-dependencies are included too. The
module-reference graph from `cargo modules dependencies` excludes item
relationships (functions, types, traits and externs) and sets aside each
parent/child pair; with those exclusions it has no cycle in any crate. The
crates with submodules (`theoremc-build-support`, `theoremc-core`,
`theoremc-macros` and `theoremc-runner`) reported only such pairs, and the flat
crates are trivially acyclic.

Three findings were fixed rather than suppressed: `clippy::doc_markdown` wanted
the project name in backticks; `format!(concat!(..))` cannot capture a variable
implicitly, so the fixture builder passes `lint_table` by name; and the
spelling gate rejects the hyphenated form of "handwritten".

`make test` is the one gate without a green **local** whole-suite run. The
hosted `build-test` job runs the same suite and passed at the pre-rebase heads.
The local run aborts on
`theoremc::build_discovery_bdd::existing_theorem_files_are_discovered_recursively`
exceeding nextest's 600 s allowance, in three separate attempts, with no
assertion failure and 997 tests passing before the abort. Run directly through
libtest, which has no per-test deadline, that test passes:
`test result: ok. 1 passed ... finished in 539.54s`. The cause is host
contention — the fixture under test builds a crate, and the shared compiler
pool was carrying several hundred queued crates throughout the session.

Because the whole-suite run never reached the new tests, they were run
directly, and all pass:

- `tests/lint_policy_contract.rs`: 8 passed.
- `theorem_file_macro_bdd` strict-warning scenarios: 2 passed, including the
  consumer that registers `cfg(kani)`, which is the case the old `expect` gate
  failed.

Conclusion: every gate that the host could run to completion passes, the one
abort is environmental and reproducible on unmodified code, and the tests that
prove this change pass when run individually.

## Rebase and review-round repairs (2026-12-11)

The branch was rebased onto `origin/main` at `ac1b305`, 24 commits ahead of the
last review. Conflicts were resolved in three places:

- `.config/nextest.toml`: upstream rewrote the nested-build allowance; its text
  was kept and `binary(=lint_policy_contract)` added to the filter.
- `docs/contents.md`: upstream had allocated ADR-0014 to workspace and package
  selection (with 0015-0017 following), so this branch's ADR was renumbered to
  ADR-0018 and every reference updated: the index, ADR-0013, the developers'
  guide, this plan, and the contract test's include path.
- `tests/theorem_file_macro_bdd/cargo_runner.rs`: upstream added a Kani
  probe-and-run test module while this branch added flag-composition tests. One
  module now holds both.

CodeScene's local delta then reported three successive findings, each fixed
rather than suppressed:

1. Duplication between the two strict-warning step functions: one helper now
   states the fixture shape and each step names its registration.
2. String-heavy arguments in the harness module (75% against a 39% threshold):
   the two string pairs became `KaniSkip` and `ListingExpectation`, and the
   four-argument assertion wrapper was replaced by direct
   `ExpectedBuildFailure` construction.
3. Duplication of that construction across three diagnostic steps: each case is
   now a named `FailingTheorem` constant feeding one helper.

The module's code health rose to 10.00 with no outstanding finding. Because
those repairs took `cargo_runner.rs` past the 400-line limit, its test module
moved to `cargo_runner_tests.rs` behind a `#[path]` attribute.

A later review round found that the precedence contract compared every denial
with every weaker Clippy group, although Cargo applies a group only to the
lints it contains. `baseline.rs` now records each denial's Clippy 1.89 category,
`clippy_groups` derives the groups that contain it, and the check consults
membership: `pedantic` at priority -1 can override a pedantic denial at -2 but
cannot touch `dbg_macro`, a `restriction` lint. Regression cases cover both
sides, and every baseline denial must have a modelled group so a missing entry
cannot silently weaken the check.

A further round showed that ignoring stronger overlapping groups is also wrong.
Cargo sorts entries by ascending priority and, within one priority, by reverse
lint name, then rustc lets the last applicable flag win unless the lint is
forbidden. The check therefore resolves each lint's effective level from its
own entry and every group that contains it, rather than from weakening groups
alone: `all` at -3 and `perf` at -2 can both contain `result_large_err`, and the
`perf` denial at -2 keeps a -4 individual denial effective. Minimal probes
confirmed the rule, including that `clippy::all` is applied last at equal
priority and that a `forbid` entry survives a later weaker group. No parser
feature is needed because Cargo's name sort, not manifest order, decides. The
inherited `tests/lint_manifest_contract.rs` now also accepts `forbid` as a
stronger level, so promoting `missing_docs_in_private_items` is not rejected.

The precedence tests moved to `lint_policy_contract_support/precedence.rs` to
keep the contract test below 400 lines.

CodeRabbit's formal review requested changes on eight findings. Six required
work: the rustdoc table now models `rustdoc::all` through `rustdoc_groups`; the
encoded-flag reader treats a present but empty `CARGO_ENCODED_RUSTFLAGS` as
authoritative, as Cargo does; and the authored tests and step bindings across
the macro harness carry the Rustdoc comments AGENTS.md requires. The acyclicity
section now calls the substitute checks alternative evidence and states that
their equivalence to the approved gate is not established. The other two
findings were already fixed by the documentation commit.

A later pre-merge review raised four checks. The developers' guide now
documents the fixture consumer API, `cargo_run_denying_warnings` and the
lint-contract support modules. ADR-0013 keeps its original Consequences bullet
and gains a dated addendum for ADR-0018. The PR description cites ADR-0018 and
no longer links the companion behavioural-test work, which stays open. A
property module covers precedence order-independence, `forbid` preservation and
the reported levels. The inherited-flag reader is now fallible: a non-Unicode
value in the selected variable names itself and fails the scenario instead of
weakening it. The contract suite passes 20 of 20 and the runner unit module 23
of 23.

CodeRabbit's refreshed review found one further integrity gap: an inherited
`--force-warn` cannot be overridden by the appended `-D warnings`, so it could
let a warning pass the strict consumer build. `cargo_run_denying_warnings` now
rejects both the joined and separated spellings before Cargo starts, with
regression cases for each form.

The next review round showed that an inherited `allow` flag also survives the
appended `-D warnings`, so the strict runner now drops `-A`, `--allow` and
their joined spellings alongside the lint caps, with table cases for each. The
users' guide gained a short strict-warning consumer subsection in the
`theorem_file!` and Kani harness sections; no migration is required, and no
maintained locale copy of that guide exists.

A further review round extended the same guard to inherited `@file` response
arguments, which rustc expands after the filter runs, so a cap or allow inside
one would bypass the strict flags. The runner rejects them before Cargo starts,
with a regression case, and the guide records the rejection.
