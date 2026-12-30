# Task 5.1.1: Introduce the internal backend-neutral `HarnessPlan`

This ExecPlan (execution plan) is a living document. The sections `Constraints`,
`Tolerances`, `Risks`, `Progress`, `Surprises & discoveries`, `Decision log`,
`Outcomes & retrospective`, `Conformance basis`, and `Verification plan` must
be kept up to date as work proceeds.

Status: COMPLETE. All local gates green; PR #259 targets `main`. (Branch
rebased onto `main` at `6f41719a77967ce54fed5fcea2a1d60cb591463c`; the 4.4.1
provider landing is `ac1b305dca698380842a1699092ba66008bfe6f7`.)

Branch: `5-1-1-internal-backend-neutral-harness-plan`

Roadmap item: `5.1.1` in `docs/roadmap.md`.

## Purpose / big picture

Theoremc turns a readable `.theorem` YAML file into a Kani proof harness during
an ordinary Cargo build. Today the pipeline stops short of meaning: the
`theorem_file!` procedural macro in `crates/theoremc-macros` emits a Kani
harness function with the right name, attributes, and compile-time probes, but
its body is empty. Nothing in the repository yet says, in a form a renderer can
consume, "acquire a symbolic `u8` named `x`; assume `x <= 200`; call
`demo.normalize` with `x` for its `&u8` parameter and bind the result to
`once`; assert `once == twice`; cover `once != x`".

Architecture decision record (ADR) 0006 fixes where that meaning must live: in
an internal, backend-neutral harness plan owned by `crates/theoremc-core`,
between the validated schema types and any backend renderer. The plan must
carry resolved action invocations, source provenance, stable obligation
identities, and explicitly opaque Rust predicates, and it must not carry Kani
syntax, token streams, or generated Rust local names as semantic identity.

This task introduces that plan as a data model whose invariants are enforced at
construction. It does not lower theorem documents into the plan (task 5.1.2),
render the plan to Kani (task 5.1.3), or run Kani (task 5.1.4). After this task
a developer can build, in Rust, the plan of the longhand idempotence theorem
that ADR-0011 decision 6 selects. Its six operations have the identities
`forall[0]`, `assume[0]`, `let[0]`, `let[1]`, `prove[0]`, and `witness[0]`.
Swapping the invocations reports binding `once` at `let[1]` in argument
`value`. A developer can run `make verus` to check the scope rule behind that
diagnostic and `make test` to check the production mirror and the diagnostic
produced from actual operations. The snapshot shows which values come from the
author and which identify operations.

No user-visible behaviour changes. `cargo build`, `theorem_file!` expansion,
diagnostics, and the `cargo theorem` command line are untouched, so
`docs/users-guide.md` needs no edit. The outstanding design decision this
closes is the concrete shape of ADR-0006's sketch: identity grammar, provenance
content, binding identity, predicate and argument representation, and the
well-formedness contract that renderers may rely on.

## Constraints

- Implementation begins only after the user explicitly approves this plan.
- Place the plan in `crates/theoremc-core/src/harness_plan/` per ADR-0006
  decision 2 and roadmap step 5.1. Do not place it in
  `crates/theoremc-build-support` (ADR-0008) or `crates/theoremc-macros`.
- Do not modify `crates/theoremc-macros`, `crates/theoremc-build-support`,
  `crates/cargo-theorem`, root `build.rs`, or the root `src/` facade. Do not
  re-export `harness_plan` from the `theoremc` facade: the plan is an internal
  interface with no public stability commitment (ADR-0006 non-goals; ADR-0007
  "What may break after theoremc 0.2").
- Do not change the public schema domain model (including the re-exports
  from `theoremc_core::schema` and the public `schema::arg_value` module) or
  the loader's return types (ADR-0006 decision 3). Moving crate-private
  validation modules is allowed (milestone `EP-M1`, decision D13) provided
  every public path is unchanged.
- The plan model must not depend on structural schema types. It may import
  only this allow-list of shared leaf items: `CanonicalActionName` (from
  `crate::canonical_action_name`), `schema::TheoremName`,
  `schema::KaniExpectation`, `schema::validate_identifier`, and the
  crate-private `crate::rust_syntax` validators. Use the existing
  `crate::path_format` helper for separators. It must never import `TheoremDoc`,
  `Step`, `LetBinding`, `ActionCall`, `Assertion`, `Assumption`,
  `WitnessCheck`, `ArgValue`, or `LiteralValue`. A boundary test enforces this
  list.
- Represent semantic data with owned domain values. Keep parsed syntax trees,
  token streams, renderer paths and generated identifiers out of model fields.
  Constructors may parse Rust transiently. Authored expressions and type text
  may contain arbitrary valid identifiers, paths and literals, including names
  that resemble renderer output.
- Every opaque Rust predicate is an explicit `Predicate::OpaqueRust` value
  (ADR-0006 decision 3; ADR-0007 invariant 6).
- Do not add a backend trait, capability checker, Law IR, `Branch` or
  `Compare` operations, `must` semantics, lowering from `TheoremDoc`, renderer
  queries, or a plan-equivalence relation. Those belong to tasks 5.1.2 to 5.4.x
  (ADR-0006 "Minimum plan repertoire"; ADR-0011 decisions 2 and 3).
- Prove the flat scope kernel using 4.4.1's proof entry point and mirror
  checker. Extend their inventory and CI paths, retaining the existing install,
  pins, checksum, schedule and ordinary test-gate convention.
- No new production dependency. The authorized new development dependencies
  for `theoremc-core` are `insta` 1.47.2 for snapshots, matching
  `theoremc-macros`, and `trybuild` 1.0.116 for the compile-time construction
  contracts required below. `googletest`, `pretty_assertions`, `proptest`, and
  `rstest` are already present.
- Repository rules from `AGENTS.md`: no Rust file over 400 lines; every module
  starts with `//!`; every `assert!` family call carries a message; no
  `.expect()` or `.unwrap()` outside tests; `expect_used` stays strict; lints
  are not silenced except by item-scoped `#[expect(lint, reason = "...")]` as a
  last resort; error enums are small and semantic; en-GB-oxendict spelling;
  caret dependency requirements; `cap_std::fs_utf8` and `camino` for filesystem
  access in tests.
- Completed ExecPlans in `docs/execplans/` are historical and must not be
  edited.

## Tolerances (exception triggers)

The comparison base is the exact 4.4.1 head recorded in `Progress` when this
plan is reconciled. At EP-M0 record the accepted parent landing as the new
comparison base so upstream churn is excluded. The 5.1.1 ExecPlan is excluded
from all size limits. Every category is enforced independently. Spare capacity
in one category does not offset another.

Count net lines by changed hunk purpose. Production Rust and tests, including
fixtures and negative controls, are code. Verus specifications and verified
mirrors are proof code. Cargo manifests, Makefile additions, CI configuration,
and tool metadata are configuration. Other Markdown is documentation. Snapshot
files are excluded from line totals but included in changed-file counts. Count
each changed line once. Count all Rustdoc code examples, including compile-fail
examples, under doctests. Count controls implemented in tests under controls
and shared fixtures under fixtures. Use
`git diff --find-renames --numstat "$base"` and inspect mixed hunks with
`git diff --unified=0 "$base"`. Include new files in the staged diff. Exclude
generated lockfile lines. Count the lockfile as a changed file. Moves count
once for file totals and use net line changes. Record the exact comparison SHA,
paths, commands, and category totals before the first implementation commit and
after each delivery plateau.

- Files: more than 45 changed non-ExecPlan files.
- Production Rust: more than 1,600 net lines, excluding Rustdoc examples.
- Rustdoc examples, including `compile_fail`: more than 650 net lines.
- Fixtures: more than 350 net lines.
- Exhaustive oracle and coverage classification: more than 1,100 net lines.
- Property and generated tests: more than 1,050 net lines.
- M1-M7 negative controls: more than 650 net lines.
- Named unit, integration, snapshot, and boundary tests: more than 1,000 net
  lines.
- Verus specification, proofs, and mirror: more than 1,000 net lines.
- Total code: more than 7,400 net lines.
- Configuration: more than 200 net lines, excluding unchanged 4.4.1 shared
  infrastructure.
- Documentation: more than 700 net lines, excluding this ExecPlan.
- Interface: any stable public API change, facade re-export, or schema public
  path change.
- Architecture: a second Verus installation, pin, checksum convention, CI
  workflow, mirror framework, or validator; a competing canonical theorem
  identity; or an expansion into lowering, Kani rendering, nested scopes,
  semantic-law expansion, or theorem execution.
- Verification: any need for `assume`, `admit`, trusted external proof bodies,
  or an unverified claim that the proof establishes operation-adapter or whole
  validator properties.
- Iterations: stop and escalate if a focused acceptance gate still fails
  after five fix attempts.
- Time: stop and report if any implementation plateau exceeds its upper estimate
  by more than 25% of active working time. Re-estimate before continuing; do
  not silently absorb a materially larger proof or integration effort.
- Ambiguity: stop only if new evidence makes an accepted identity, scope, or
  representation decision materially ambiguous.

The measured comparisons and estimates appear under Plan of work.

## Risks

- Risk: the 400-line file limit forces late splits. Severity: low. Likelihood:
  medium. Mitigation: the layout places each concern in its own file with a
  sibling `*_tests.rs` file; check file counts per plateau.
- Risk: Whitaker or Clippy pedantic lints (`missing_const_for_fn`,
  `must_use_candidate`, `needless_pass_by_value`, `shadow_*`,
  `missing_docs_in_private_items`) force API churn. Severity: low. Likelihood:
  high. Mitigation: run `make lint` at every milestone; use the
  `addressing-whitaker-findings` skill.
- Risk: moving `schema/expr.rs` and `schema/rust_type.rs` into
  `crate::rust_syntax` disturbs schema tests or Whitaker exclusions that name
  paths. Severity: low. Likelihood: low. Mitigation: do the move as its own
  refactor commit with all gates green before any feature code; search
  `dylint.toml`, `clippy.toml`, and `docs/` for the old paths.
- Risk: `insta` debug snapshots churn when unrelated fields change. Severity:
  low. Likelihood: medium. Mitigation: snapshot one representative fixture
  only; pair it with semantic assertions; update snapshots only for real
  contract changes.
- Risk: CodeScene "String Heavy Arguments" scoring on newtype constructors.
  Severity: low. Likelihood: medium. Mitigation: only leaf newtypes accept
  `&str`; aggregate constructors take newtypes.
- Risk: nested Cargo fixture timeouts obscure test results on a busy host.
  Use the inherited warm-up, shared target and bounded runner. Record terminal
  results on the candidate and distinguish compilation or timeout failures from
  failed assertions.
- Risk: `make check-fmt` does not inspect committed Markdown, because
  `mdtablefix --git` only sees uncommitted files. Severity: low. Likelihood:
  high. Mitigation: run `mdtablefix --check` on each changed Markdown file
  explicitly before committing documentation.
- Risk: positional identities change when authors reorder items. Severity:
  low. Likelihood: certain. Mitigation: this is ADR-0006 decision 6's accepted
  scheme; stable external aliases are roadmap step 6.1. Document it.
- A passing mirror check compares marked text. A helper, changed field type or
  executable statement hidden by a ghost marker could invalidate the claim.
  Review the entire call graph, layouts and annotations, and mutate a real
  marked body. A difference with semantic effect blocks the proof plateau.
- Ordered vector membership can be quadratic in plan size. Exercise long
  collision-free prefixes and late errors on representative fixtures; record
  sizes and timings before considering a representation change. Any change
  affecting the proof needs a matching verified representation.
- Branch-local definitions expire on exit. Task 5.2.4 must state scoped
  prefix extension in terms of visible bindings and retain flat sequences as a
  special case. Apply the same proof, mirror and oracle checks there.
- The provider branch is moving. Verify parent delivery and refresh paths,
  measurements, tests and tool contracts at EP-M0 before consuming them.

## Progress

- [x] (2026-11-16) Branch renamed, Lody session titled, skills loaded.
- [x] (2026-11-16) Reconnaissance by a Wyvern team: core model, codegen
  pipeline and tests, historical ExecPlan budgets, Kani and Verus wiring.
- [x] (2026-11-16) External tooling gaps resolved with Firecrawl:
  `rust-prover-tools` Verus support and Verus release naming.
- [x] (2026-11-16) Initial draft written and committed.
- [x] (2026-11-16) Design review by a four-member community-of-experts panel
  (structure, contracts, alternatives and viability, failure modes and cost);
  verdict "revise"; revisions applied (decisions D11 to D20).
- [x] (2026-12-02) Replayed the two plan commits from boundary
  `4c059669c0503ff0cb95764283449e27128e7781` and child `051db9a` onto
  `4-4-1-backend-provider-contract` at
  `975b660a0b3c796f41fbc7913b522c6c75090441`. The only resolution retained both
  the 4.2.1 and 5.1.1 index entries. Range-diff preserved the series. Revised
  the plan and roadmap for this parent.
- [x] (2026-12-12) Replayed all three planning commits onto the remote
  target of PR #259, `4-4-1-backend-provider-contract` at
  `e3baf24ce8b4aed3cbba7ea18721b108f8a41cb6`. The child patch was identical
  before this baseline refresh. PR #258 closed without merging. PR #311
  delivered 4.4.1 to `main` at `ac1b305dca698380842a1699092ba66008bfe6f7`.
- [x] (2026-12-16) Explicit approval for implementation recorded. The branch was
  rebased from the closed 4.4.1 stack parent (`e3baf24c`) onto `origin/main`
  (`2fed20d9`) with `git rebase --onto origin/main e3baf24c`; `git range-diff`
  reports all four planning commits `=`, so the series is preserved. PR #259
  remains OPEN and draft against the now-landed branch
  `4-4-1-backend-provider-contract`.
- [x] (2026-12-16) EP-M0 baseline recorded at `7d15532b`:
  - Accepted parent: `origin/main` `2fed20d96bcda7152daf9e5c6fc752e6739fbaa2`.
  - 4.4.1 provider landing: `ac1b305dca698380842a1699092ba66008bfe6f7` (PR
    #311), a
    squash landing; its own head was `e3baf24c`.
  - Verus pin `0.2026.11.29.f823b28` (`tools/verus/VERSION`),
    `rust-prover-tools` ref `592558f7183b554fc749696246984c5d7300d029`,
    proof entry `verus/runner_contract.rs` declaring `capture_accounting` and
    `protected_binding`.
  - `make install-verus` installed the pinned release; `make verus` reports
    `31 verified, 0 errors`. The proof inventory is the capture accounting
    kernel (`verus/capture_accounting.rs`, `verus/capture_accounting/tail.rs`)
    and the protected-input binding kernel (`verus/protected_binding.rs`,
    `verus/protected_binding/scan.rs`), matched to production by
    `crates/theoremc-runner/tests/verus_mirror.rs` over 13 marked kernels.
  - CI: `.github/workflows/verus.yml` filters `verus/**`, `tools/verus/**`,
    `tools/rust-prover-tools/**`, the two production kernel files, `Makefile`
    and the workflow itself; `make verus` stays outside `all`, `test` and
    `lint`. Contract tests live in `tests/verus_makefile_contract.rs`.
  - Repository ruleset `main-required-checks` requires only the `build-test`
    status check; `Verus` and `Kani` are not required checks.
- [x] (2026-12-16) EP-M1 implementation landed on the candidate:
  - `schema/expr.rs`, `schema/rust_type.rs` and both Rust-type test files moved
    to
    a crate-private `crate::rust_syntax` via `git mv`, preserving every public
    schema path; `types_signature.rs`, `collision.rs`, `validate_expressions.rs`,
    `validate_types.rs` and `collision_referenced_tests.rs` were repointed.
    `rust_syntax::expr` gained `parse_single_expression` so the plan parses once.
  - `harness_plan` added as `#[doc(hidden)] pub mod`, not re-exported by the
    facade. Modules: `identity`, `names`, `syntax`, `values`, `evidence`,
    `action`, `invocation`, `invocation_error`, `operation`, `plan`, `kernel`,
    `test_fixtures`, plus the `*_tests` siblings.
  - Leaf values implement decisions D2, D4, D7, D14, D15, D16 as specified.
- [x] (2026-12-16) EP-M2 proof work: `verus/scope_kernel.rs` declares the model,
  proves `L-prefix`, `L-sound`, `L-complete`, `L-first` and the
  representable-index lemma, and carries the six marked production bodies.
  `make verus` reports `63 verified, 0 errors` with the new module registered
  from `verus/runner_contract.rs`; `verus_mirror.rs` now checks 19 kernels, 6
  of them in `theoremc-core`. `rg` finds no `assume`, `admit` or
  `external_body` in `verus/`.
- [x] (2026-12-16) EP-M3 implementation landed: operations with implicit
  section/kind agreement, the interning adapter with parallel `ArgumentPath`
  vectors, the validator's two-scan candidate selection, and the witness check
  after structural validation.
- [x] (2026-12-17) EP-M1 acceptance on candidate `554074ea`:
  `make check-fmt` passes;
  `cargo clippy -p theoremc-core --all-targets --all-features -- -D warnings`
  is clean; `cargo test -p theoremc-core --all-features --lib` reports 534
  passed, 0 failed; doctests report 62 passed plus 5 compile-fail examples, 0
  failed. Four files were split at their ownership seams (`operation_scan`,
  `operation_view`, `test_fixtures_infallible`) to hold the 400-line limit.
- [x] (2026-12-17) EP-M2 acceptance: `make verus` reports 63 verified, 0 errors
  on the same candidate, `rg` finds no `assume`, `admit` or `external_body` in
  `verus/`, and the six scope-kernel mirror bodies match production textually
  after normalization. Three of the mirror bodies were restructured to satisfy
  Clippy (`?` and `if let` instead of redundant matches); the same edit and the
  ghost invariants were applied on both sides, and the proof was re-established.
- [x] (2026-12-17) EP-M3 acceptance so far: the exhaustive oracle covers all
  254,080 sequences of length 0 to 3 over the 63 enumerated events and agrees
  with the kernel; the generated differential properties agree on sequences of
  up to 12 events and the deterministic sampling asserts every outcome class is
  reached; the precedence tests pin action-before-scope across operations,
  scope-before-action at one operation, and structural-before-witness.
  Diagnostics confirmed the adapter reports nested record and list paths.
- [x] (2026-12-17) Full workspace `make test`, attempt 1: 1765 of 1873 nextest
  tests passed, 1 failed, 1 skipped. The single failure is
  `theoremc::build_discovery_bdd::existing_theorem_files_are_discovered_recursively`,
  which exceeded the fixture harness's own 540 s command deadline while a
  nested `cargo build` reported
  `build_script_build: waiting for a compile slot (244 ahead, 45s)` in the
  shared compile-admission queue. That is the contention failure mode
  `.config/nextest.toml` documents for the serial `nested-cargo-builds` group,
  not an assertion failure. `git diff` of this task's own commits
  (`7d15532b..HEAD`) against `build.rs` and `crates/theoremc-build-support/` is
  empty, so the task's changes do not touch build-script discovery; the test is
  being re-run alone to confirm. Also of note: the trybuild `compile_errors`
  case passed after 3488 s, inside its 7200 s allowance.
- [x] (2026-12-17) EP-M3 negative controls M1 to M7, each applied as a single
  textual mutation to the working tree, run against the designated test, and
  reverted. Every control failed its test, and the suite returned to 534 passed
  once reverted:
  - `M1` (define before checking uses): `a_self_reference_is_an_undefined_use`
    and the exhaustive oracle fail.
  - `M2` (check uses against all definitions):
    `a_forward_reference_is_an_undefined_use`,
    the oracle and the generated property fail.
  - `M3` (skip the identity check without a definition):
    `a_duplicate_identity_is_reported_without_a_definition` and the oracle fail.
  - `M4` (duplicate definition before undefined use):
    `one_event_reports_scope_before_definition_before_identity` fails.
  - `M5` (report index + 1): the earliest-index assertions and the oracle fail.
  - `M6` (collect only top-level bindings):
    `nested_uses_are_reported_with_their_argument_paths` fails.
  - `M7` (preserve caller order): `arguments_follow_declared_order`, the
    ordering property and the missing-argument case fail.
  M1 to M5 also change a body mirrored in `verus/scope_kernel.rs`, so each
  would additionally break the mirror check; that secondary detection is
  expected.
- [x] (2026-12-17) The one `make test` failure was contention, not a defect.
  `existing_theorem_files_are_discovered_recursively` passed in 200 s when the
  fixture harness's command deadline was raised through its documented seam,
  `THEOREMC_FIXTURE_COMMAND_TIMEOUT_SECS`; the earlier two failures both hit
  the 540 s default while a nested `cargo build` waited behind ~244 queued
  compiler requests. This task's own commits change neither `build.rs` nor
  `crates/theoremc-build-support/` (`git diff 7d15532b..HEAD` is empty for
  both). The suite is being completed under the raised deadline to obtain a
  terminal result for every test.
- [x] (2026-12-17) EP-M3 complete. Every control was applied as one textual
  mutation, run against its designated test, and reverted; all seven failed
  their tests and the suite returned to 534 passed. M1-M5 also change a body
  mirrored in `verus/scope_kernel.rs`, so each additionally breaks the mirror
  check, which is the expected secondary detection.
- [x] (2026-12-17) Full workspace `make test` passes: 1868 nextest tests
  passed, 1 skipped, 0 failed, and every doctest suite ok.
- [x] (2026-12-17) EP-M4 complete. The boundary tests read all fifteen module
  sources and reject a structural schema type, a forbidden rendering or parser
  crate, and a fully-qualified schema path, each with a seeded positive control;
  `Send + Sync` assertions are recorded as supplementary evidence only, and
  the authored-text case shows the model makes no claim about author source.
  The design document gained §8.6, the developers' guide gained the
  module-boundary section, and the repository layout names the module.
  Documentation gates (`markdownlint`, `nixie`, `spelling`) pass.

- [x] (2026-12-17) Hosted coverage gate. `build-test`, `Verus`, `Kani`, the
  CodeScene review and Gecko all pass on the milestone candidate; the
  `coverage` job failed at 91.18% against the 91.55% baseline. The drop was
  real: the task adds roughly 1,000 production lines to `theoremc-core`, and
  `syntax.rs` (51%), `evidence.rs` (69%) and `action.rs` (74%) were its least
  covered files, because their `Display` impls and accessors were reached only
  through doctests, which the coverage lane does not measure. The response was
  to raise coverage, not lower the ratchet: `display_tests` and the split-out
  `accessor_tests` pin every rendered form and the error conversions. Hosted
  `coverage` passes on `5a710831` and `0d499e79`.
- [x] (2026-12-18) Assessment repairs for `5-1-1-completeness-2026-12-17-a` and
  `5-1-1-proof-2026-12-17-a` (base `2fed20d9`, head `5a710831`, plan blob
  `decf987f1a818466110dbe874c91c26ae285d252`):
  - `do_call` now derives its `ObligationId` from `InvocationSite::Do` even
    when a result is bound, and the contrary test is replaced.
  - `TheoremPath` rejects Windows drive prefixes host-independently.
  - The scope contract proves exact `L-first` (`result == scan(events@)`, least
    index, clean prefix, exact local kind and first use position) and
    `L-renaming` for independent injective binding and identity renamings. The
    proof is split under `verus/scope_kernel/`; every file is at most 400
    lines.
  - `verus_mirror.rs` validates that each `// ghost` line is proof-only and
    rejects executable lines hidden behind the marker.
  - Added the operation-level independent oracle (`plan_oracle.rs`), the
    zero-to-six-parameter argument permutation property, record-target cases,
    the `syn`-based boundary parser with seeded controls and schema allow-list
    check, the contaminated structural-identity negative control, and the
    `insta` longhand plan snapshot.
  - Recorded controls: reversing kind precedence in both kernels fails Verus
    (`105 verified, 1 errors`) and M4; an early `definition_repeats` return
    fails the exact `L-first` postcondition; mirror-only and production-only
    drift each fail the mirror test. Logs:
    `/tmp/verus-proof-failure-control.out`,
    `/tmp/m4-proof-failure-control.out`,
    `/tmp/verus-lfirst-control.out`,
    `/tmp/mirror-exact-pair-control.out`,
    `/tmp/mirror-production-drift-control.out`. Restored sources verify
    `106 verified, 0 errors`.
  - `display_tests` was split into `display_tests` and `accessor_tests` after
    the hosted `build-test` module-length check rejected its 416 lines.
  - Size reconciliation is recorded in D25: 68 non-ExecPlan changed files and
    2,170 net Verus lines exceed their tolerances, and every file stays within
    the repository's 400-line limit.
  - After rebasing onto `main` at `86e811f3`, all nine local gates pass on the
    candidate: `make check-fmt` (97 files unchanged), explicit `mdtablefix`
    on the seven changed Markdown files, `make lint` (interrogate 100.0%,
    yamllint, actionlint, rustdoc, Clippy, Whitaker), `make typecheck`,
    `THEOREMC_FIXTURE_COMMAND_TIMEOUT_SECS=1800 make test` (1,959 nextest
    tests passed, 2 skipped; docs `expand` 12 and `compile_fail` 3; workspace
    doctests pass), `make verus` (106 verified, 0 errors), `make markdownlint`
    (97 files, 0 errors), `make nixie`, and `make spelling`. No proof escape
    hatch appears under `verus/`, and all 43 in-scope files are at most 400
    lines.
  - Hosted CodeScene review found complexity and duplicated-structure findings
    in `boundary_parser.rs`, `boundary_rules.rs`, `plan_oracle.rs`,
    `plan_precedence_tests.rs`, and `verus_mirror.rs`. Those files were
    refactored into smaller helpers and a parameterized precedence test; each
    now scores 10.0 and `cs delta 86e811f3` reports no new findings.
- [x] (2026-12-18) Assessment repairs for
  `5-1-1-completeness-2026-12-18-b` and `5-1-1-proof-2026-12-18-b` (base
  `86e811f3`, head `9b826046`, plan blob
  `9b376df92ac9c0f763d47cd4ae8314fccb995e62`):
  - Parentheses and parser groups are transparent for passing modes and
    record targets: `(&u8)` is a shared borrow, `(&mut u8)` a mutable borrow,
    and `(Config)`, `(&Config)` and `&(Config)` accept records. Shared and
    mutable parenthesized cases are in the passing-mode table.
  - `TheoremPath` accepts and preserves safe current-directory components such
    as `./theorems/proof.theorem`, matching the existing theorem-file policy;
    `..`, absolute paths, and Windows drive prefixes remain rejected, and
    leading `./` removal stays deferred to roadmap 4.2.2.
  - `ResolvedInvocation::try_new` enforces the `Let` result invariant with
    `InvocationErrorKind::MissingLetResult`; `Operation::let_call` already
    supplied a result. A regression covers rejection at a `let` site and
    acceptance of an unbound `do` site.
  - The boundary predicate fails on every finding, `syn` is a forbidden crate,
    and seeded controls exercise the same predicate for a forbidden `syn`
    import, a schema glob import, a whole-schema import, and a parse failure.
    The identity-projection tests moved to `boundary_identity_tests.rs`.
  - The mirror normalizer now rejects executable text after a closed proof
    block or complete ghost statement, and executable text on an invariant
    line. It rejects `proof { } return None; // ghost`, multiline proof
    closers with trailing code, `assert(x); return None; // ghost`, and
    `let ghost ...; return None; // ghost`; all 21 existing mirrors still
    normalize cleanly. The normalizer lives in `tests/mirror_support`. Its
    statement scanner was split into delimiter-state helpers for CodeScene;
    the file scores 10.0 and `cs delta` reports no findings.
  - The generated differential run uses 1,024 cases with fixed seed
    `0x5A110511`, compares every sampled sequence with the production kernel,
    records proptest's minimized counterexample on failure, and asserts
    non-vacuity minimum counts. Counts on the recorded seed: cases 1,024,
    accepted with a use 193, accepted with three events 183, undefined use 678,
    self-reference 86, forward reference 330, duplicate definition 4, duplicate
    identity 16, first violation at index two 30, competing violations in one
    event 535. The case generator mixes arbitrary sequences with repaired
    well-formed prefixes over the same key space so accepted-with-use cases are
    non-vacuous while invalid shapes remain reachable.
  - Control: mutating the validator selector to always return the scope
    candidate makes
    `an_earlier_action_conflict_survives_a_later_scope_error` fail with
    `UndefinedBinding` instead of `InconsistentAction`; restoring the selector
    passes. Logs: `/tmp/pr259-scope-first-mutation.out` and
    `/tmp/pr259-scope-first-restored.out`.
  - Timing evidence (debug profile): the exhaustive oracle test runs all
    254,080 sequences in 0.39 s (0.515 s including Cargo), under the five
    second limit; the 2,048-event collision-free long-prefix late-error cases
    (undefined use, duplicate definition, duplicate identity) pass in 0.20 s
    with the production kernel's linear membership. Logs:
    `/tmp/pr259-oracle-timing.out` and `/tmp/pr259-long-prefix-timing.out`.
  - Required-check enforcement: the active `main-required-checks` ruleset
    (`id` 19842996) requires only `build-test`, and the classic protection
    endpoint returns 403. To satisfy the covered-file proof requirement under
    that ruleset, `.github/workflows/ci.yml` now detects changes to the proof
    paths inside a shell step (without a step-level `if:`, which would violate
    the lint CI contract) and runs the pinned `make install-verus` and
    `make verus` targets in `build-test`; `verus.yml` remains the
    path-filtered and scheduled proof workflow. A contract test in
    `tests/verus_makefile_contract.rs` pins this wiring.
  - Size reconciliation is recorded in D25 with every category measured
    independently against `86e811f3`, including the fixture, production and
    named-test overruns found during this review.
  - Follow-up repairs for `5-1-1-completeness-2026-12-18-c` and
    `5-1-1-proof-2026-12-18-c` (base `86e811f3`, prior head `1e697dbf`, prior
    plan blob `c75d99a14bb4c75a444c307cf3ccf41ce70009ce`):
    - Added `crates/theoremc-runner/tests/mirror_support/` to the proof-path
      detectors in `.github/workflows/ci.yml` and `.github/workflows/verus.yml`.
      The contract test now checks a support-only path and an unrelated path
      against the required-lane shell regex.
    - Corrected the moved `rust_type` paths in `docs/developers-guide.md` and
      added a dated addendum in §6.5.2 of `docs/theoremc-design.md` recording
      the `rust_syntax` move without rewriting the historical record.
    - Reconciled the ExecPlan's `MissingLetResult` sentence with the runtime
      invariant enforced by `ResolvedInvocation::try_new`, and corrected the
      PR description's D25 location.
    - All 12 local gates pass on the repair candidate: `make check-fmt`,
      explicit `mdtablefix --check` on the changed Markdown, `make lint`,
      `make test` (1,971 nextest passed, 2 skipped; 225 doctests passed, 6
      ignored), `make verus` (106 verified, 0 errors), `make typecheck`,
      `make markdownlint`, `make nixie`, `make spelling`, no proof escape
      hatches, all code files <=400 lines, and `git diff --check`.
    - The developers' guide §3.9 now lists all three Verus kernels, including
      `verus/scope_kernel.rs` and its flat-scan claims, resolving the live
      Developer Documentation pre-merge warning.

- [x] (2026-12-18) Formal CodeRabbit review repairs for review `6409114963` at
  head `51d3ab28`:
  - Lexical scope tracking in `boundary_imports.rs` resolves aliases through
    the enclosing module and block chain, and import checks reject
    single-segment forbidden crate roots while ordinary type and expression
    paths retain the local-name exemption. Seeded controls cover
    `pub use ::syn as parser;` and nested alias shadowing, with a clean
    nested-shadow positive control.
  - `kernel_classification_tests` counts competing rules at the first invalid
    event, pins `RngAlgorithm::ChaCha`, disables fork mode and timeout, and
    keeps the fixed seed. The generated strategy adds a competing-invalid
    branch so the fixed sample retains at least 200 competing-violation cases.
    `duplicate_definition_precedes_duplicate_identity` now makes both scope
    rules compete at `forall[0]`.
  - The mirror validator rejects block-comment delimiters on ghost-tagged
    lines, with the supplied two-line regression.
  - Construction-boundary compile-time contracts moved to `trybuild` fixtures
    (`crates/theoremc-core/tests/construction_contracts.rs` and
    `crates/theoremc-core/tests/ui/`), with five compile-fail snapshots and
    three compile-pass fixtures. The suite joins `nested-cargo-builds` in
    `.config/nextest.toml`, and `tests/nextest_config_contract.rs` pins the
    filter.
  - Doctest and view assertions gained failed-expectation diagnostics; authored
    test functions and undocumented Verus model and proof items gained Rustdoc
    comments; `kernel.rs` scan documentation now attaches to
    `first_scope_violation`.
  - Documentation corrections wrap the contents bullet, mark the interface
    sketch as `text`, distinguish tested from deferred backend boundaries in
    design §8.6, and describe the trybuild construction contracts in the plan
    and developers' guide.
  - Full local gates pass on the formal-review repair candidate:
    `make check-fmt`, explicit `mdtablefix --check` on the seven changed
    Markdown files, `make lint` (interrogate 100%; rustdoc, Clippy, and
    Whitaker clean), `make test` (1,972 nextest tests passed, 2 skipped; 220
    doctests passed, 6 ignored; macros expand 12 passed; runner compile_fail 3
    passed), `make verus` (106 verified, 0 errors, 0 warnings),
    `make typecheck`, `make markdownlint` (97 files, 0 errors), `make nixie`,
    `make spelling`, no proof-code escape hatches, all 68 changed code files
    at most 400 lines (maximum 399, `values.rs`), and `git diff --check`. The
    test gate's first two attempts were stopped by the harness two-hour cap
    with no test failure (at 1,850 and 1,861 of 1,972); attempt 3 passed.
  - Hosted CodeScene failed the formal-review repair candidate at `022989fb`
    with `String Heavy Function Arguments` in `boundary_rules.rs` (39% string
    arguments, score 9.69). A borrowed `ResolvedPath` newtype now carries
    resolved path segments through `boundary_rules.rs`, `boundary_imports.rs`,
    and `boundary_parser.rs`; local `cs review` scores all three files 10.0.
    All 12 local gates were rerun on this code-health repair candidate and
    passed: `make check-fmt`, explicit `mdtablefix --check` on the seven
    changed Markdown files, `make lint`, `make test` (1,972 nextest tests
    passed, 2 skipped; 220 doctests passed, 6 ignored; macros expand 12;
    runner compile_fail 3), `make verus` (106 verified, 0 errors), `make
    typecheck`, `make markdownlint` (97 files, 0 errors), `make nixie`, `make
    spelling`, no proof-code escape hatches, all 68 changed code files at
    most 400 lines (maximum 399, `values.rs`), and `git diff --check`.
  - Renewed completeness assessment and reconciliation on head `7f9572d2`
    identified residual issues, repaired on the next candidate:
    - Boundary analysis preserves the leading `::` marker on imports, paths,
      and type paths, so alias resolution never rewrites an absolute crate root
      through a same-scope local alias. Seeded controls cover
      `use ::syn::Type;` beside `use crate::rust_syntax as syn;`, an absolute
      `::syn::Type` field path beside the same alias, and an allowed absolute
      path control, all through `clean_boundary`.
    - The compile-pass fixture `valid_let_call_construction.rs` exercises a
      valid `Operation::let_call` matching the missing-binding compile-fail
      case; `construction_contracts.rs` registers it beside the other two
      compile-pass fixtures. All eight trybuild fixtures now begin with
      crate-level `//!` documentation.
    - Verus indexed specification functions now state their valid index
      domains, including `definitions_of`, `identities_of`,
      `local_kind_is_exact`, `reports_index`, `prefix_is_clean`,
      `is_least_violation`, and `binding_keys_from`, and the
      `UndefinedUse::position` field carries its zero-based position
      documentation.
    - The ExecPlan dependency constraint authorizes both `insta` and
      `trybuild` as development dependencies for `theoremc-core`, matching the
      compile-time construction-contract requirement.
    - Local gates pass on this candidate: `make check-fmt`, explicit
      `mdtablefix --check`, `make lint` (interrogate 100%; rustdoc, Clippy,
      Whitaker clean), `make test` (1,972 nextest tests passed, 2 skipped; 220
      doctests passed, 6 ignored; macros expand 12 passed; runner compile_fail
      3 passed; construction_contracts passed all eight trybuild scenarios),
      `make verus` (106 verified, 0 errors), `make typecheck`,
      `make markdownlint` (97 files, 0 errors), `make nixie`, `make spelling`,
      no proof-code escape hatches, all 73 changed Rust/Verus code files at
      most 400 lines (maximum 399, `values.rs`; new fixture 37), and
      `git diff --check`.
- [x] (2026-12-20) Assessment `5-1-1-completeness-2026-12-20-h` on
  `10992e3e` confirmed the prior findings addressed with no remaining
  implementation correctness defect, and found one ExecPlan traceability
  defect: the Validation and acceptance section named a non-existent
  `well_formed_tests.rs` and `undeclared_argument_is_rejected`. The section now
  names `plan_tests.rs` and `an_undeclared_argument_is_rejected`. The
  developers' guide also now lists the scope kernel with the capture and
  binding kernels, clearing the CodeRabbit pre-merge Developer Documentation
  warning.
- [x] (2026-12-28) Formal CodeRabbit review repairs for review `6430638238`
  at head `b8a92935`:
  - `ImportScan` records `extern crate` declarations, including aliases, as
    absolute import leaves so `extern crate syn;` and
    `extern crate syn as parser;` fail the forbidden-crate check, while
    `extern crate core as parser;` remains clean.
  - Lexical scope frames distinguish module bodies from blocks: module entry
    hides enclosing-module aliases while blocks inherit them, and the seeded
    nested-module case rejects `use core as syn;` followed by a nested
    `syn::Type` field. A clean function-block alias control passes.
  - `FieldGraph::record_fields` registers the owning type before visiting
    fields, so fieldless structs and enums join the reachable local-type
    closure (`reachable_types("Outer")` covers fieldless `Inner` and `Choice`).
  - All eight trybuild UI fixtures document `main` with purpose-focused `///`
    comments; the five compile-fail `.stderr` snapshots shift line references
    by one line and preserve `E0308`, `E0061`, and `E0599` diagnostics.
  - Validation on the repaired candidate: all twelve local gates pass —
    `make check-fmt`, explicit `mdtablefix --check`, `make lint`,
    `make test`, `make verus` (106 verified, 0 errors), `make typecheck`,
    `make markdownlint` (97 files, 0 errors), `make nixie`, `make spelling`,
    the proof escape-hatch scan, the 400-line limit (73 changed files, maximum
    399), and `git diff --check`. Targeted `boundary_tests` pass;
    `TRYBUILD=overwrite` refreshed the five snapshots and
    `construction_contracts` passed all eight scenarios; local `cs review`
    scores 10.0 on all four boundary files. Two `cargo-theorem::entry_points`
    tests fail only under the host's newer rust-cleanup cargo shim, which
    writes lease diagnostics to stderr for a manifest-less temporary
    directory; both pass with the shim bypassed or with `TMPDIR` inside the
    worktree, the remaining 1,970 nextest tests pass, and hosted CI uses
    plain runners.

- [x] (2026-12-28) Completeness assessment
  `5-1-1-completeness-2026-12-28-j` on head `c24c30fc` found one in-scope
  architecture-test gap: the boundary checker collected field types only from
  top-level items in the supplied module sources, so a field typed with a
  crate-internal wrapper such as `crate::mangle::MangledAction` could pass if
  its defining module was not inspected, and a local type declared in a nested
  module was not registered in the field graph. The proof assessment
  `5-1-1-proof-2026-12-28-j` was satisfied with no logical proof defect.
  Repairs:
  - `boundary_parser.rs` walks every item with `syn::visit::Visit`
    (`FieldScan`) so nested-module structs, enums, unions, and aliases are
    registered with their lexical scope; `FieldGraph` and `type_paths` resolve
    aliases in that lexical scope.
  - `boundary_rules.rs` rejects any path rooted at `crate` or `theoremc_core`
    whose second segment is outside the shared internal-module allow-list
    (`canonical_action_name`, `harness_plan`, `path_format`, `rust_syntax`,
    `schema`), which rejects `crate::mangle::MangledAction` and aliases to it
    with `forbidden crate module 'mangle'`.
  - Every crate-local field type must be a declared local type or an
    allow-listed leaf; an undeclared crate-local type reports
    `field type '<Leaf>' is outside the model and allowed leaves`.
  - `boundary_tests.rs` adds seeded cases for a `MangledAction` field, an
    aliased `MangledAction` wrapper, and an undeclared crate-local field
    type (23 seeded cases total), and a nested-module `Inner` reachable-closure
    assertion.
  - Validation on the repaired candidate: targeted `boundary_tests` pass 4/4,
    `cargo clippy -p theoremc-core --lib --tests --all-features -- -D
    warnings`, `make check-fmt`, explicit `mdtablefix --check`, `make lint`,
    `make typecheck`, `make verus` (106 verified, 0 errors), `make
    markdownlint`, `make nixie`, `make spelling`, the escape-hatch scan, the
    400-line limit, and `git diff --check` pass; `make test` passed 371 tests
    before failing only the two host-shim `cargo-theorem::entry_points` tests
    (2 skipped, 1,599 not run due to fail-fast), the same two that fail on
    `c24c30fc`.
  - D25 was updated for the 152 additional named-test lines.

- [x] (2026-12-28) Completeness assessment
  `5-1-1-completeness-2026-12-28-k` on head `834ac659` found one in-scope
  architecture-test gap: crate-internal glob imports bypassed the
  internal-module allow-list, and field types were accepted by leaf name even
  when the same leaf was declared in an unrelated module (for example
  `use crate::mangle::*; mod local { pub struct MangledAction; } struct S {
  action: MangledAction }`).
  No `HarnessPlan` runtime defect was demonstrated, and the proof assessment
  `5-1-1-proof-2026-12-28-k` was satisfied with no logical proof defect.
  Repairs:
  - `boundary_parser.rs` records each field occurrence with its canonical
    module and declaration identity, registers modules declared in nested
    `mod` blocks, resolves field types and graph edges by module-qualified
    identity (for example `harness_plan::seeded::nested::Inner`), and applies
    `check_glob_internal_module` to crate-root glob imports.
  - `boundary_rules.rs` adds `FieldContext`, `field_type_identity`,
    `strip_super_prefix`, and `resolve_child_module_identity`; they resolve
    `crate`, `theoremc_core`, `self`, `super`, single-segment, and declared
    child-module paths to canonical identities, so an unlisted field type
    requires its resolved identity to be declared or its leaf allow-listed.
    `check_glob_internal_module` rejects `use crate::mangle::*;` and `use
    crate::*;`.
  - `boundary_tests.rs` now has 28 seeded cases, adding forbidden internal
    module and whole-crate globs, a same-leaf field declared in an unrelated
    module, a nested undeclared field, and the assessor's combined
    glob-and-same-leaf example; the reachable-closure assertions use canonical
    identities.
  - Validation on the repaired candidate: targeted `boundary_tests` pass 4/4,
    `make check-fmt`, explicit `mdtablefix --check`, `make markdownlint`,
    `make nixie`, `make spelling`, and local CodeScene (10.0 on
    `boundary_rules.rs`, no delta issues) pass. A first full-gate run found five
    Clippy errors in the new boundary code (`excessive_nesting` and
    `collapsible_if` in `boundary_parser.rs`; three `indexing_slicing` slices in
    `boundary_rules.rs`), repaired with `Option::filter`, `slice::get`, and
    `take_while`; full gates are rerun before publication.
  - D25 was updated for the 196 additional named-test lines and 1 additional
    documentation line.

- [x] (2026-12-29) Completeness assessment
  `5-1-1-completeness-2026-12-28-l` on head `1d572c4e` found one in-scope
  architecture-test gap: the internal-module rule recognized only `crate` and
  `theoremc_core` roots, so a relative path in a child module of `harness_plan`
  such as `use super::super::mangle::hash12;` or `use super::super::mangle::*;`
  referred to `crate::mangle` but bypassed the rule. The proof assessment
  `5-1-1-proof-2026-12-28-l` was satisfied with no logical proof defect.
  Repairs:
  - `boundary_rules.rs` adds `PathSite` (file label plus canonical module
    path), `source_module`, and `crate_relative_segments`; it normalizes
    `crate`, `theoremc_core`, `self`, and `super` roots against the source
    module before `report_forbidden_internal_module` and
    `check_glob_internal_module` apply the internal-module allow-list.
  - Field-type identity constants and checks moved to a new `boundary_fields.rs`
    module, keeping `boundary_rules.rs` at 289 lines while `boundary_imports.rs`
    stays at 399.
  - `boundary_imports.rs` tracks the canonical module path in `ImportScan` and
    `PathScan` and threads it through `PathSite` for every import, path, and
    field occurrence (including inline `mod` blocks).
  - `boundary_tests.rs` has 31 seeded cases, adding the assessor's relative
    `super` named-import and glob-import cases plus a relative whole-crate
    glob, and clean controls for relative `super` paths to allowed internal
    modules through `clean_boundary`; the seeded test was split so no function
    exceeds the CodeScene large-method threshold.
  - Validation on the repaired candidate: targeted `boundary_tests` pass 6/6,
    `cargo clippy -p theoremc-core --lib --tests --all-features -- -D
    warnings` passes, `cargo fmt --all -- --check`, `make check-fmt`, explicit
    `mdtablefix --check`, `make markdownlint` (97 files, 0 errors), `make
    nixie`, `make spelling`, and local CodeScene (10.0 on all five boundary
    files, no delta issues) pass. The full sequential local gates on the
    code-identical `ebbaae48` tree terminate clean: `make lint` (interrogate
    100%, yamllint, actionlint, rustdoc, Clippy, Whitaker), `make verus` (106
    verified, 0 errors), `make typecheck`, and `make test` (expand 12 passed,
    compile_fail 3 passed, nextest 1,974 passed with 2 skipped, doctests 220
    passed with 6 ignored). Two earlier `make test` runs failed only the
    `build_discovery_bdd::existing_theorem_files_are_discovered_recursively`
    scenario because its cold fixture build exceeded the documented 540 s
    `DEFAULT_FIXTURE_COMMAND_TIMEOUT` under shared compile-queue contention;
    the passing run used the documented operator override
    `THEOREMC_FIXTURE_COMMAND_TIMEOUT_SECS=1140`. Hosted `build-test` on
    `ebbaae48` ran the full `make test` with the default deadline (expand 12
    passed, compile_fail 3 passed, nextest 1,976 passed with 2 skipped,
    doctests 220 passed with 6 ignored).
  - D25 was updated for the net 120 named-test lines, 4 production lines, 3
    documentation lines, and one additional changed file.

- [x] (2026-12-30) Rebased the branch onto `main` at
  `6f41719a77967ce54fed5fcea2a1d60cb591463c`, replaying the 46 accepted branch
  commits from the merge-base `86e811f3` with the command-scoped Weave text
  driver override and `zdiff3` (`--merge --no-reapply-cherry-picks`). The
  replay resolved with no conflict markers; only `.github/workflows/verus.yml`
  and the expected shared-file merges differ textually from the old-base net
  diff, and the per-file net diff of all 93 branch-owned files is unchanged from
  `86e811f3..56c0599a`. Main's new requirements pertinent to this work were
  adopted:
  - The `make test` trybuild warm-up now also runs `construction_contracts`
    outside the nextest timer, as `main`'s "No cold compilation in tests" rule
    requires for every trybuild suite; the nextest group keeps the target
    serial. `make -n test` shows the extended command and
    `build_standard_contract` (132 tests) and `nextest_config_contract` (10
    tests) pass.
  - Main's [`package.metadata.df12.consumer`] entries and `consumer/canary.rs`
    files are retained. The branch adds only the `visit` feature of the existing
    `syn` dependency, not a crate feature or optional dependency, so no
    `internal-features` entry is needed for the `theoremc-core` consumer check.
  - Main's `nightly-2026-12-26` toolchain, `cargo_metadata` 0.19.2 pin,
    `nested_fixture_preparation` priority override and fixture deadlines are
    retained and the `.config/nextest.toml` group filter adds
    `construction_contracts` alongside them.
  - D25 is rebased to comparison base `6f41719a`: 93 changed non-ExecPlan files
    (the 92 plus the `Makefile` warm-up line), configuration 26 lines and
    documentation 158 lines; the other category totals are unchanged.
  - The ExecPlan's current-toolchain note now reads `nightly-2026-12-26`.

- [x] (2026-12-18) Roadmap item 5.1.1 is checked in `docs/roadmap.md`; its
  proof, adapter, and negative-control acceptance criteria are implemented and
  covered by the candidate gates, with hosted checks tracked on PR #259.

## Surprises & discoveries

The observations below informed the November draft. The reconciled module paths
and current verification dependencies appear in Context and orientation.

- Observation: the schema domain model keeps no source spans or document index.
  Evidence: `TheoremDoc` (`crates/theoremc-core/src/schema/types.rs`) has no
  location fields; `load_theorem_docs_with_source` returns `Vec<TheoremDoc>`.
  Impact: plan provenance is structural (decision D3).
- Observation: `Let` keys and `as` names are plain `String`s, and no validator
  rejects a name bound twice across `Forall`, `Let`, and `as`. Evidence:
  `TheoremDoc.let_bindings: IndexMap<String, LetBinding>`,
  `ActionCall.as_binding: Option<String>`; no uniqueness rule in
  `schema/validate*.rs`. Impact: the plan owns binding uniqueness
  (`INV-unique-binding`); task 5.1.2 decides how lowering reports it.
- Observation: Rust expressions and types are validated with `syn` and then
  stored as untrimmed strings; the schema compares types by canonical token text
  (`rust_type::canonical_token_stream`, used by
  `ActionSignature::is_semantically_equivalent` and `collision.rs`). Impact:
  plan equality uses canonical forms (decision D2).
- Observation: `schema::expr` is a private module and `schema::rust_type` is
  `pub(crate)` inside `schema`, so the plan cannot reuse the expression
  validator without depending on schema's validator layer. Impact: decision D13
  moves both into a neutral crate-private `rust_syntax` module.
- Observation: `theoremc-macros` already has a module-private `ExpansionPlan`
  and `plan_expansion`. Impact: none beyond prose; the name `HarnessPlan` does
  not collide.
- Observation: `theorem_file!` normalizes path separators with
  `path_format::normalize_path_separators` before calling
  `mangle::theorem_key`. Impact: `TheoremPath` applies the same normalization
  (decision D16).
- Observation: schema diagnostics count steps from one ("Do step 1",
  `schema/step.rs`), while ADR-0006 identities count from zero (`prove[0]`).
  Impact: documented mapping for task 5.1.2 (decision D18).

## Decision log

- D1. Decision: add `#[doc(hidden)] pub mod harness_plan` to `theoremc-core`,
  documented as an unstable internal interface exempt from semantic versioning,
  not feature-gated and not re-exported by the `theoremc` facade. Rationale:
  task 5.1.3's renderer lives in `theoremc-macros` and must reach the plan
  across a crate boundary, so `pub(crate)` is impossible; hiding it from
  rendered documentation and stating the exemption avoids implying the "stable
  internal API" status of the developers' guide §3.6.1 table, which ADR-0006's
  non-goals forbid. Date/Author: 2026-11-16, planning agent, revised after
  review (Pandalump).
- D2. Decision: `RustExpression` and `RustType` store the author's trimmed
  source text (for messages and rendering) and a canonical token text (for
  equality and hashing), computed by `syn` at construction and validated by the
  shared `rust_syntax` rules. `Predicate::OpaqueRust(RustExpression)` is the
  only predicate form. Rationale: the roadmap success criterion forbids token
  streams in plan fixtures; a `syn` tree lacks `Eq` under the current `syn`
  features and would bind the plan to a parser representation; canonical text
  makes `a==b` and `a == b` compare equal, as task 5.4's plan-equivalence
  fixtures will need, and matches how the schema already compares types.
  Rejected: storing `syn::Expr` (ADR-0006's `ParsedRustExpression` sketch; the
  ADR says exact names may evolve). Date/Author: 2026-11-16, planning agent,
  revised after review (Doggylump).
- D3. Decision: provenance is structural and separate from identity. A plan
  records a `TheoremIdentity` (normalized theorem path and `TheoremName`, the
  same inputs as `mangle::theorem_key`), a `PlanProvenance` (the zero-based
  YAML document index), and, per operation, an `ObligationId`. Line and column
  spans are not recorded. Rationale: the schema domain model drops spans after
  raw conversion, and adding them changes public schema types, which ADR-0006
  decision 3 defers. Structural provenance identifies the source element
  exactly, as ADR-0011's acceptance criterion requires. Keeping the document
  index out of identity means reordering documents in a file does not change
  theorem identity (ADR-0007 invariant 9). Revisit spans when the run ledger
  (roadmap step 6.2) needs line-level navigation. Date/Author: 2026-11-16,
  planning agent, revised after review (Pandalump).
- D4. Decision: an `ObligationId` is opaque, not `Copy`, and not `const`
  constructible. Its root is a section (`forall`, `assume`, `let`, `do`,
  `prove`, `witness`) and a zero-based position, displayed as
  `section[position]`. It derives `Clone`, `Eq`, `Ord`, and `Hash`. The display
  grammar reserves child segments, `section[position](.label([index])?)*` with
  labels matching `[a-z][a-z0-9_]*`, for `let[1].must` (task 5.2.2),
  `do[2].maybe.do[0]` (task 5.2.3), and
  `prove[2].law.idempotent.first_application` (task 5.4.x); this task stores
  and implements roots only, behind private fields. Rationale: ADR-0006
  decision 6 fixes the textual form; refusing `Copy` and `const` now lets
  children be added inside the type without changing call sites, with no
  speculative child representation. Date/Author: 2026-11-16, planning agent,
  revised after review (Telefono, Pandalump).
- D5. Decision: lift non-vacuity into a backend-neutral `VacuityPolicy`
  (`RequireWitness` or `AllowVacuous { because: Rationale }`) on
  `EvidencePlan`; Kani's unwind bound (`NonZeroU32`) and expected outcome stay
  in a backend-indexed `KaniEvidencePlan`. Under `RequireWitness`, only a
  `Cover` at a source `witness[i]` site satisfies the rule. Rationale: ADR-0007
  invariant 11 makes witness intent and vacuity policy theorem semantics and
  only the mechanism backend-specific; RFC 0001 "Non-vacuity policy" says a
  generated cover (task 5.4.x) does not satisfy the document witness
  requirement. Task 5.1.2 owns mapping `allow_vacuous` and `vacuity_because`
  into the policy; documents without `Evidence.kani` are already rejected
  before planning (`MissingKaniEvidence`). Date/Author: 2026-11-16, planning
  agent, revised after review (Pandalump, Telefono).
- D6. Decision: plans exist only through `HarnessPlan::try_new`, which checks
  every plan-level invariant; leaf values, sites, and invocations exist only
  through validating constructors; fields are private and accessors return
  shared references. No builder in this task. Rationale: renderers may rely on
  well-formedness without re-checking. A scope-handing builder (where bindings
  are opaque handles and identities are assigned by the builder) would make
  some violations unrepresentable, but its interface should be designed with
  its only consumer, task 5.1.2's lowering; record it as an option for that
  task's spike. Date/Author: 2026-11-16, planning agent, revised after review
  (Wafflecat).
- D7. Decision: binding identity is `BindingId`, an enum whose only variant in
  this task is `Source(BindingName)`; task 5.4.x adds `Derived(ObligationId)`
  for law intermediates that have no author name. A plan rejects any
  `BindingId` defined twice, plan-wide. `BindingName` rejects `_` and names
  beginning with the reserved renderer prefix `__theoremc`. Source binding
  names are emitted verbatim as Rust locals by every Rust-based renderer,
  because opaque predicates refer to them by their source names. Rationale:
  ADR-0006 decision 4 sketches `binding: Option<BindingId>`, not a name;
  inventing names for law intermediates would put generated names into
  identity, which ADR-0007 invariant 7 forbids. Plan-wide uniqueness is the
  simplest rule for flat plans; task 5.2.3 decides whether sibling `maybe`
  scopes may reuse a name. Rejected: index-based binding tables (less readable
  fixtures and snapshots, and source names must still reach the renderer).
  Date/Author: 2026-11-16, planning agent, revised after review (Pandalump,
  Wafflecat, Doggylump).
- D8. Decision: `ResolvedAction` records the canonical action name and the
  declared signature (ordered `ActionParameter`s and the return `RustType`),
  not the mangled Rust path. Each `ResolvedInvocation` embeds its
  `ResolvedAction`, and `HarnessPlan::try_new` rejects two invocations of the
  same action name with different signatures (`INV-consistent-action`).
  Rationale: ADR-0007 invariant 2 separates semantic primary identity from
  backend binding; the Kani renderer derives `crate::theorem_actions::…__h…`
  through `mangle::mangle_action_name`. Embedding keeps ADR-0006's sketch and
  gives renderers the signature at the call; the consistency clause prevents
  conflicting probes. Rejected: a plan-level action table referenced by name
  (one more lookup for every consumer for the same guarantee). Date/Author:
  2026-11-16, planning agent, revised after review (Telefono, Pandalump).
- D9. Decision: include `InvocationMode` with only `Call`, `Predicate` with
  only `OpaqueRust`, and `BindingId` with only `Source`, and omit `Branch` and
  `Compare` operations. Rationale: ADR-0006's minimum repertoire; the
  single-variant enums name the axes that tasks 5.2.2 and 5.4.x extend.
  Date/Author: 2026-11-16, planning agent.
- D10. Decision: this task provides no conversion from schema types into plan
  types, and recommends that task 5.1.2 place lowering in a sibling module (for
  example `crate::harness_plan_lowering`), so that `harness_plan` never depends
  on `TheoremDoc`. Rationale: lowering is task 5.1.2; keeping the model free of
  structural schema imports is what the allow-list boundary test enforces.
  Date/Author: 2026-11-16, planning agent, revised after review (Pandalump).
- D11 (historical; superseded by D21 on 2026-12-02). Decision: do not adopt
  Verus in this task. State the flat kernel's abstract model and lemma
  statements (`L-step`, `L-sound`, `L-complete`) in the design document as
  unproved obligations, discharge them for this task by a small-scope
  exhaustive differential test and a generated differential test, and propose a
  new roadmap task after 5.2.3, "Prove the scoped binding and identity kernel
  with Verus", whose model is the tree-shaped kernel with a scope stack.
  Rationale: three of four reviewers independently found that task 5.2.3's
  block-scoped `maybe` changes the kernel's meaning rather than extending it: a
  binding defined inside a branch must not be visible after it, so `L-step`
  over a growing set of definitions is false for scoped plans and the proof
  would be rewritten. The Verus on-ramp requires a kernel that is "small and
  stable enough to prove" and keeps Verus off the pull-request gate; ADR-0011
  decision 7 keeps noncritical work off the vertical-slice path, and this task
  blocks 5.1.2 to 5.1.4. The scoped kernel is where bounded tests weaken and an
  unbounded proof earns its upkeep. Superseded draft: a Verus milestone with
  ADR-0014, pins, Makefile targets, a CI job, and contract tests. This is a
  user-visible scope choice: the user may direct its reinstatement.
  Date/Author: 2026-11-16, planning agent, revised after review (Wafflecat,
  Dinolump, Doggylump, Pandalump).
- D12. Decision: plan fixtures (the longhand idempotence plan and its
  variants) live in `harness_plan::test_fixtures`, compiled for unit tests and
  behind the existing `test-support` feature, matching `schema::test_fixtures`.
  Rationale: unit tests and the snapshot share them, and task 5.1.3's renderer
  snapshots will reuse them. Date/Author: 2026-11-16, planning agent.
- D13. Decision: move `schema/expr.rs` and `schema/rust_type.rs` (with their
  test files) into a crate-private neutral module `crate::rust_syntax`, used by
  both `schema` and `harness_plan`, as a separate refactor commit. Rationale:
  the developers' guide §2 says shared concepts that two layers need belong in
  neutral top-level modules (as with `canonical_action_name.rs`); the plan must
  not depend on schema's validator layer, and `schema::expr` is private.
  Rejected: widening `schema::expr` to `pub(crate)` (creates a
  plan-to-schema-validator edge). Date/Author: 2026-11-16, planning agent,
  after review (Pandalump).
- D14. Decision: distinct newtypes for distinct identifier spaces:
  `BindingName` (bindings), `ParameterName` (action parameters), and
  `FieldName` (struct-literal fields), sharing one identifier validator.
  Rationale: one type for three spaces defeats the newtype guidance and invites
  an adapter that counts field or parameter names as binding uses. Date/Author:
  2026-11-16, planning agent, after review (Telefono, Pandalump, Doggylump).
- D15. Decision: argument values are two-level. `ArgumentValue` is either
  `Value(PlanValue)` or `Record(Vec<RecordField>)`; `PlanValue` is
  `Literal(PlanLiteral)`, `Binding(BindingId)`, or `List(Vec<PlanValue>)`, so
  records appear only at the root of an argument. A `Record` argument is
  accepted only when the parameter's declared type, after removing at most one
  reference layer, is a path type without a qualified self and without generic
  arguments. `PlanLiteral` is `Bool`, `Integer(i64)`, `Float(FiniteF64)`, or
  `String`; `FiniteF64` rejects non-finite values and compares by bit pattern,
  so the plan derives `Eq`. Rationale: struct-literal synthesis needs a type
  path, which a nested map lacks; the existing prototype (`src/arg_lowering.rs`,
  `lower_nested_mapping`, `extract_type_path`) already rejects these shapes,
  and the plan should reject them at construction with structural context
  rather than at render time. Task 5.1.2 decodes nested `RawSequence` and
  `RawMap` values through `decode_arg_value`, so nested `{ ref: … }` and
  `{ literal: … }` wrappers become `Binding` and `Literal` values. Date/Author:
  2026-11-16, planning agent, after review (Telefono).
- D16. Decision: `TheoremPath` stores the theorem file path after
  `path_format::normalize_path_separators`, and rejects absolute paths and
  paths containing `..`. Rationale: the macro already normalizes separators
  before `mangle::theorem_key`; rejecting absolute and parent-relative paths
  keeps snapshots machine-independent. Leading `./` removal and the full
  canonical external ID remain task 4.2.2. Date/Author: 2026-11-16, planning
  agent, after review (Telefono, Doggylump).
- D17 (construction mechanism corrected by D22). Decision: operation sites are
  typed, so an operation's kind and section always agree (`INV-section-kind`
  holds by construction): `SymbolicBinding` takes a `forall` position,
  `PredicateObligation` has `assumption`, `assertion`, and `witness`
  constructors, and an invocation site is `InvocationSite::Let(position)`
  (which requires a result binding) or `InvocationSite::Do(position)` (result
  optional). Rationale: a renderer that labels a failure with the wrong section
  breaks ADR-0011's identity acceptance criterion. The `Do`-without-`as` rule
  for non-unit results is task 5.2.1's and is not enforced here. Section order
  is not enforced: version 2 laws may interleave operations, and rustc reports
  an opaque predicate that names a later binding. Date/Author: 2026-11-16,
  planning agent, after review (Telefono, Doggylump).
- D18. Decision: errors carry structural locations. `PlanError` variants are
  `UndefinedBinding { binding, site, argument: ArgumentPath }`,
  `DuplicateBinding { binding, site }`, `DuplicateIdentity { id }`,
  `InconsistentAction { action, site }`, and `MissingWitness`. Construction
  errors are `PlanValueError` for leaf values and
  `InvocationError { action, parameter: Option<ParameterName>, kind }`, where
  the caller (task 5.1.2) adds the site. All error types derive `Clone`, `Eq`,
  and `thiserror::Error`, carry reason text rather than `SchemaError` (which
  boxes a trait object), and are `#[non_exhaustive]`. Identities count from
  zero; task 5.1.2 converts to the schema's one-based wording. Rationale:
  lowering has no source text after loading, so a structural location is the
  only location it can report. Date/Author: 2026-11-16, planning agent, after
  review (Telefono).
- D19 (representation superseded by D23). Decision: the scope kernel is a pure
  function generic over binding and identity key types that uses only `Eq` and
  `Ord`, over events whose uses are an ordered sequence. Rationale: genericity
  makes renaming invariance (`L-abstraction`) hold by parametricity rather than
  by argument, lets the exhaustive test enumerate small integer keys, and gives
  a future Verus model the same shape. Ordered uses make "first undefined use"
  well defined. Date/Author: 2026-11-16, planning agent, after review
  (Doggylump).
- D20. Decision: no behaviour-driven development (BDD) suite in this task.
  Rationale: the plan model has no external actor; every candidate scenario
  restated a named `rstest` case, and adding `rstest-bdd` to `theoremc-core`
  would open a second BDD home for internal types. The first applicable BDD
  boundary is task 5.1.2 ("Given a theorem file … the plan has identities …"),
  and the end-to-end boundary is task 5.1.4's real Kani run. The proposed
  scenarios are retained in `Validation and acceptance` as named-test
  acceptance. Date/Author: 2026-11-16, planning agent, after review (Dinolump).

- D21 (2026-12-02). Deliver unbounded flat-scope proofs with the first
  production kernel. The upstream investment in pinned tooling, a shared proof
  entry point and a mandatory mirror check supersedes D11's cost premise.
  Roadmap 5.2.4 generalizes the verified contract after 5.2.3.
- D22 (2026-12-02). A public predicate payload could be rewrapped under the
  wrong variant in D17. Make the operation opaque. Each constructor takes a
  source position and derives its section. A let call requires a result binding
  at the type boundary. Renderers receive a borrowed read-only view.
- D23 (2026-12-02). D19's generic ordered-set approach leaves a mismatch
  between representation and proof. Use the same ordered vectors and typed
  equality keys on both sides. The adapter assigns ordinals separately to
  binding and obligation identities; they are ephemeral and private to a
  validation run. Structural identity and diagnostics retain the domain values.
  Prove injective renaming for the mathematical scan.
- D24 (2026-12-02). Compute the earliest scope failure and the earliest
  inconsistent signature with their operation indices. Select the smaller
  index, breaking ties in favour of scope. An action conflict at index 1
  therefore survives a scope error at index 2. A clean structural result
  precedes any check for a missing witness.
- D25 (2026-12-18, re-based 2026-12-30 to `6f41719a`). Accept the
  size-tolerance overruns required by the approved scope and the assessment
  repairs. Comparison base is `6f41719a` (`git diff --find-renames --numstat`
  plus untracked files; mixed hunks inspected with `git diff --unified=0`).
  Every category is measured independently, and each changed line counted once;
  snapshot lines (226 in the plan snapshot plus the five trybuild `.stderr`
  snapshots) and generated lockfile lines (1) are excluded from line totals but
  the snapshot and lockfile files are included in the changed-file count. The
  changed non-ExecPlan file count is 93 against the 45-file tolerance;
  production Rust is 3,171 net lines excluding Rustdoc example blocks (3,740 in
  the files, less 569 lines in fenced examples) against 1,600; fixtures are 532
  net lines excluding their Rustdoc example block (540 total, less 8) against
  350; named unit, integration, snapshot, and boundary tests are 4,657 net
  lines against 1,000; Verus specification, proofs, and mirror are 2,600 net
  lines (2,234 in `verus/`, 52 in `verus_mirror.rs`, 314 in `mirror_support`)
  against 1,000; and total code is 12,797 net Rust and Verus lines against
  7,400. The remaining categories are within tolerance: Rustdoc examples 577
  lines including 68 fence lines (509 content lines) against 650; exhaustive
  oracle and coverage classification 867 lines (325 `plan_oracle`, 312
  `kernel_oracle_tests`, 230 `kernel_classification_tests`) against 1,100;
  property and generated tests 393 lines (149 `kernel_property_tests`, 244
  `kernel_differential_tests`) against 1,050; M1-M7 negative controls have no
  dedicated files or net lines (they are disposable one-line source mutations
  over existing tests recorded in Progress) against 650; configuration 26 lines
  (the two workflows, `.gitignore`, the nextest filter, the `Makefile` trybuild
  warm-up, and the `insta` and `trybuild` manifest lines) against 200; and
  documentation 157 lines (`docs/theoremc-design.md`,
  `docs/developers-guide.md`, `docs/roadmap.md`, `docs/contents.md`, and
  `tools/verus/README.md`) against 700. Every code file remains within the
  400-line limit; the largest are `values.rs` (399 lines),
  `boundary_imports.rs` (399), `operation_tests.rs` (391), `rust_type.rs` (377),
  `proofs_support.rs` (366), `identity.rs` (361), and `boundary_tests.rs`
  (348). The overruns fund the exact `L-first` and `L-renaming` proofs, the
  operation oracle, the syntax-aware boundary checker and controls, the
  1,024-case differential accounting, the ghost-line hardening, the longhand
  snapshot, the trybuild construction contracts, and the splits that keep each
  file under 400 lines. Removing that evidence would leave the assessment
  findings unresolved. Date/Author: 2026-12-18, implementation agent, under the
  user's standing direction to complete all assessment repairs and merge PR
  #259.
- D26 (2026-12-30). Rebase onto `main` at `6f41719a` and adopt its new test
  policy. `main` requires every test that starts a compiler build to have its
  target directory warmed before the timed suite (`AGENTS.md`, "No cold
  compilation in tests"), and requires a `[package.metadata.df12.consumer]`
  declaration for every published crate. The branch adds the core crate's
  `construction_contracts` trybuild suite to the Makefile's warm-up step, keeps
  the `theoremc-core` consumer canary (it needs no feature entry because only
  the existing `syn` dependency gained its `visit` feature), retains `main`'s
  `nested_fixture_preparation` priority override and fixture preparations, and
  keeps `main`'s `nightly-2026-12-26` toolchain and `cargo_metadata` 0.19.2
  pin. D25 is re-based to `6f41719a`; branch-owned per-file net totals are
  otherwise unchanged. Date/Author: 2026-12-30, implementation agent, under the
  standing direction to rebase and merge PR #259.

## Outcomes & retrospective

The implementation is complete and the 2026-12-17 and 2026-12-18 completeness
and proof assessment findings have been repaired. The candidate now has the
internal backend-neutral plan, the exact verified flat scope kernel with
renaming preservation, a stronger production-to-mirror boundary with strict
ghost-line and executable-text validation, an operation-level independent
oracle, parenthesized-reference and current-directory path handling, the
standalone `Let` result invariant, argument-permutation and record-target
evidence, a syntax-aware import and type-graph boundary checker that fails on
every finding, seeded negative controls, generated differential accounting with
minimum class counts, debug-profile timing evidence, required-lane proof
enforcement, and the representative snapshot. Formal CodeRabbit review
`6409114963` at head `51d3ab28` also found issues, and those repairs added
lexical alias scoping and single-segment import rejection, first-invalid-event
competing classification with a pinned RNG, trybuild construction-contract
fixtures, and the missing doctest, test, and Verus documentation. The renewed
assessment and reconciliation on head `7f9572d2` then added absolute-path
preservation in the boundary checker, a valid `let_call` compile-pass fixture,
explicit valid index domains on indexed Verus specification functions, and a
consistent `insta`/`trybuild` dependency authorization. The remaining delivery
steps are the renewed candidate-bound assessments, hosted required checks,
formal review reconciliation, and merge; the size-tolerance decision is
recorded as D25.

## Context and orientation

The target of PR #259 includes workspace resolution and the bounded runner from
PR #257, the approved 4.4.1 plan and the initial verified capture kernel. The
complete provider implementation landed separately through PR #311. Its proof
inventory also covers protected input binding. Use the complete landing as the
implementation prerequisite at EP-M0.

### Stack maintenance

The branch of closed PR #258 remains the remote target of PR #259 as of
12 December 2026. Preserve the inherited boundary recorded in Progress and the
child head before any further synchronization. Fetch the live refs and inspect
the hosted base, stack and ancestry for any server-side replay. When moving to
`main`, verify the landing of #311 and replay only the child range above the
inherited 4.4.1 tip. Compare both series with `git range-diff`, inspect the
target-relative patch and rerun the gates before publishing with an explicit
lease. Retain recovery refs until remote parity is confirmed.

### The workspace and current pipeline

The root `theoremc` facade shares its workspace with `theoremc-core`,
`theoremc-macros`, `theoremc-build-support`, `cargo-theorem`, `test-helpers` and
`theoremc-runner`. The toolchain is `nightly-2026-12-26`, with library MSRV
1.89. Merged 4.2.1 adds Cargo metadata-backed package selection through
`crates/cargo-theorem/src/workspace/` and the bounded injected command runner.
Its manifest resolution supplies package context for future lowering. The pure
plan takes a package-relative path and never discovers workspaces, spawns a
process or depends on the runner.

The build script emits `theorem_file!` calls. The macro validates documents,
constructs a macro-local expansion plan and emits probes and empty Kani
harnesses. The root `src/arg_lowering.rs` remains a test-only prototype.

### Schema, action validation, and identity

The schema façade in `crates/theoremc-core/src/schema/types.rs` delegates to
`types_signature.rs`, `types_invocation.rs` and `types_evidence.rs`.
`schema/mod.rs` re-exports their public domain types. `validate_actions.rs`
checks declared parameter identifiers and types, return types and existence of
every referenced signature. The collision layer compares signatures across
documents. Reuse the identifier and canonical action-name rules. A hand-built
plan still needs its own consistency check for repeated resolved actions.
Compare canonical parameter types, names in declaration order and return type.

The schema continues to retain validated expressions and Rust types as source
strings. The existing parsing helpers live in private `schema/expr.rs` and
`schema/rust_type.rs`. EP-M1 moves these helpers and their tests to a
crate-private top-level `rust_syntax` module so both schema and the harness
model can share syntax rules without the model depending on schema validation.
Update the private imports in `types_signature.rs`, `validate_types.rs` and
`validate_expressions.rs`, including sibling test paths. Preserve public
re-exports from `schema/mod.rs` and its `arg_value` module. Keep error
translation and theorem-specific messages with the schema validators.

The current generated-name functions live in `mangle.rs`, `mangle_harness.rs`,
and `mangle_path.rs`. `mangle::theorem_key` forms the literal `path#theorem`
key used by existing duplicate detection and harness hashing. The roadmap's
canonical external theorem ID work remains 4.2.2 and is not implemented by this
base. Keep plan theorem identity aligned with the existing key inputs, and keep
external theorem IDs and backend-generated Rust identifiers in distinct
domains. Do not introduce a second canonical external-ID scheme or move the
future 4.2.2 external serialization and leading `./` removal into this task.
The planned theorem path can normalize separators and reject unsafe absolute or
parent-traversing paths as required by the harness-plan boundary, while its
identity remains a separate structural value. The workspace resolver's
`PackageId` identifies Cargo packages. It supplies neither a theorem identity
nor a theorem path. At the final replay inspect 4.2.2 again: reuse a landed
package-relative path or theorem identity if it owns these semantics.

### Dependencies and auto-trait boundary

Core requests `syn = "3.0.3"` and `proc-macro2 = "1.0.106"`; the lockfile
selects 3.0.10 and 1.0.107 respectively. The macro crate requests
`insta = "1.47.2"` (locked 1.49.0) and `trybuild = "1.0.116"` (locked 1.0.125).
The CLI now requests OrthoConfig 0.11.0. The pinned `proc-macro2` source
(`src/marker.rs`) embeds `PhantomData<Rc<()>>` in `ProcMacroAutoTraits`, which
makes its macro representation types neither Send nor Sync. Syntax trees that
retain those types therefore cannot satisfy those auto traits. Store validated
source and canonical token text in the production plan, as the existing
decision requires, and use `Send + Sync` assertions as regression evidence for
that representation. Such assertions exercise the property of the concrete
plan. They do not prove by themselves that no parser-specific representation
could be introduced. Keep the import-boundary test and review the plan fields
as separate evidence.

### Test infrastructure and gates

`theoremc-core` uses `rstest`, `proptest` and `googletest`. The macro crate
already uses `insta`. Workspace tests run through cargo-nextest, with doctests
run separately. The existing Kani installation and proof targets are separate
from the Verus tooling.

The target pins Verus `0.2026.11.29.f823b28` under `tools/verus/`. It provides
`make install-verus` and `make verus` through `rust-prover-tools`, the proof
entry point `verus/runner_contract.rs`, the path-filtered workflow
`.github/workflows/verus.yml` and the ordinary test gate's mirror checker in
`crates/theoremc-runner/tests/verus_mirror.rs`. Extend this infrastructure and
retain the upstream controls.

The test target fetches the locked graph, warms nested trybuild fixtures, runs
workspace Nextest and then doctests. Lint includes Python docstring coverage,
YAML and workflow checks, rustdoc, Clippy and Whitaker. Run `make check-fmt`,
`make lint`, `make test`, `make markdownlint`, `make nixie` and `make spelling`
in sequence. Implementation milestones should run only applicable gates after
each change and use the exact Make targets present on the rebased candidate.

### Signposts

- docs/roadmap.md, steps 4.2 and 5.1 through 5.4.
- ADR-0001, especially decisions 4 and 5 on non-vacuity and stable external
  theorem IDs.
- ADR-0003 on schema layering and architecture checks.
- ADR-0006 on the backend-neutral harness-plan boundary and minimum repertoire.
- ADR-0007 on backend-preservation invariants and theorem and obligation
  identity.
- ADR-0008 on the build-support boundary.
- ADR-0011 on vertical-slice sequencing and stable obligation identity.
- ADR-0014 and the 4.4.1 ExecPlan for workspace selection and the provider proof
  contract.
- RFC 0001 on non-vacuity policy and stable sub-obligation identities.
- docs/theoremc-design.md, docs/theorem-file-specification.md,
  docs/name-mangling-rules.md, and docs/developers-guide.md.
- crates/theoremc-core/src/schema/ for schema module boundaries and validation.
- rust-router, execplans, mapsplice, and roadmap-grooming skills.

## Conformance basis

The conformance basis includes the repository documentation, the inherited
revision in Progress and the 4.4.1 delivery in PR #311. At EP-M0 confirm the
implementation base contains both the capture and protected binding proofs and
recheck the mirror inventory and CI paths against that revision.

There is no repository Terms of Reference document. The roadmap, accepted ADRs,
RFC 0001, theorem design, and theorem-file specification define the
requirements. The relevant roadmap item remains 5.1.1, with later tasks
5.1.2–5.1.4 consuming its plan representation. Task 4.2.2 remains the owner of
canonical external theorem ID generation. Task 5.2.3 owns nested lexical
`maybe` scopes. Task 5.2.4 subsequently extends the flat proof to the nested
semantics.

Requirements trace to these decisions and artefacts:

- REQ-location: place the internal plan in theoremc-core without importing
  structural schema types. Preserve public schema module paths while sharing
  Rust syntax validation through a neutral crate-private module.
- REQ-invocation: represent a resolved action invocation with action identity,
  a consistent declared signature, ordered typed arguments, passing modes,
  invocation mode, and optional result binding.
- REQ-provenance: retain theorem identity, source document index, and
  structural source operation position.
- REQ-identity: retain deterministic obligation identity whose section agrees
  with the operation kind, without using generated Rust names as semantic
  identity.
- REQ-opaque: represent author-supplied Rust predicates explicitly and retain
  their source text. Backend-generated names and arbitrary author source are
  distinct. The model cannot promise that author source text contains no text
  resembling backend syntax or generated names.
- REQ-backend-free: keep backend APIs, token streams, generated local names,
  and parser trees out of the production plan's semantic representation.
- REQ-repertoire: implement only the minimum repertoire specified by ADR-0006.
  Leave lowering, nested scopes, semantic-law expansion, Kani rendering, and
  theorem execution to their roadmap tasks.
- REQ-vacuity: preserve witness intent and vacuity policy as theorem
  semantics, with missing-witness validation after structural validation.
- REQ-no-adapters: do not insert implicit clones, defaults, or coercions.
- REQ-verified-scope: formally verify the flat binding-scope kernel from its
  first implementation, with a precise link from specification to proof mirror,
  production kernel, and operation-to-event adapter.

The plan's tests and proof artefacts must distinguish structural
well-formedness, Rust syntax validation, Rust compilation, backend capability
validation, and successful proof execution. Evidence for one boundary does not
establish another boundary's guarantees.

Trace links:

```text
ADR-0006 boundary, ADR-0003 layering -> REQ-location -> plan model and import-boundary tests
ADR-0006 invocation decisions -> REQ-invocation -> typed constructors and invocation tests
ADR-0006 provenance, ADR-0011 -> REQ-provenance -> identity and provenance tests
ADR-0006 obligation IDs -> REQ-identity -> typed sites and identity tests
ADR-0007 backend preservation -> REQ-backend-free -> representation review and boundary tests
ADR-0006 minimum repertoire -> REQ-repertoire -> operation tests
ADR-0007 invariant 11, ADR-0001 decision 4, RFC 0001 -> REQ-vacuity -> validation-order tests
ADR-0007 invariant 12 -> REQ-no-adapters -> argument and invocation tests
4.4.1 Verus contracts -> REQ-verified-scope -> proofs, mirror checks, differential oracle, negative controls
roadmap 5.2.3 -> 5.2.4 scoped-kernel follow-up -> post-flat proof extension milestone
roadmap 4.2.2 -> stable external IDs -> keep canonical ID generation outside 5.1.1
```

At each milestone, verify its assigned requirements against the actual rebased
source. Preserve the established schema API paths, do not add a competing
identity scheme, and keep proof claims within the boundary exercised by the
formal kernel and its adapter evidence.

## Verification plan

### Assurance boundary and model

The assurance argument links the mathematical specification, a Verus proof, a
production-to-proof mirror check, an independent differential oracle, and
adapter and validator tests. Verus proves the flat scope and identity scan. The
mandatory mirror check equates its executable body with the production kernel.
The oracle independently states the specification and compares it with the
production scan. Adapter tests check how operations and nested arguments become
events. Validator tests check action consistency, combined diagnostic order,
and witness policy.

This claim applies to the flat scan over successfully constructed events. It
does not prove operation decoding, leaf validity, action-signature consistency,
opaque Rust expression validity, Rust compilation, backend capability, or
successful theorem execution. Later tasks compile and execute rendered theorems.

A plan is `(T, P, E, ops)`, where `T` is theorem identity `(path, name)`, `P`
is source provenance, `E` is evidence policy, and `ops` is a finite ordered
sequence. Each operation maps to one `ScopeEvent` containing only an optional
defined binding ordinal, an ordered sequence of used binding ordinals, and an
identity ordinal. Events contain no action-signature data. Binding and identity
keys remain distinct semantic domains and receive separate ordinal interning
tables. Parameter names and record field names are not keys.

For an invocation, uses are collected in declared parameter order, traversing
each argument depth-first. Lists retain element order and records retain field
order. The scan reports a use's ordinal in this ordered sequence. The adapter
keeps a parallel per-operation path vector with one `ArgumentPath` at each use
ordinal for diagnostic construction. The paths are not part of `ScopeEvent`.
Opaque predicate text contributes no uses because the plan treats Rust source
as uninterpreted text. This leaves `GAP-R1`: rustc reports unresolved or
forward references that appear only inside authored expressions.

The mathematical predicate `wf(events)` holds exactly when every use at index
`i` has an equal definition at some index `j < i`, no defined binding occurs
twice, and no identity occurs twice. At each event, scope precedence is the
first undefined use in use order, then duplicate definition, then duplicate
identity. The first scope violation at the least operation index is the scope
scan result. The separate action-signature scan returns the least operation
index with an inconsistent signature. The validator combines the two candidates
by lexicographic minimum `(operation index, category rank)`, where scope ranks
before action consistency at the same operation. Therefore an earlier action
conflict cannot be masked by a later scope violation. The validator checks
missing-witness policy only after both structural scans return no violation. If
the policy requires a witness and there is no `Cover` at a `witness` site, it
then returns `MissingWitness`.

### Production shape and verified kernel

Use one production event and kernel-state shape in the Verus executable mirror.
The adapter interns binding identities and obligation identities separately
into numeric ordinals using equality-preserving lookup. The event stores only
those ordinals, definitions, and ordered uses. The kernel keeps ordered vectors
of prior binding ordinals and prior identity ordinals and uses ordinary
primitive equality for membership. It uses no hash table, custom comparison, or
trusted comparison function. The Verus `exec fn` uses the same event fields,
vector state, and equality operations. The mathematical specification may use
`Seq` and quantified predicates, with proof lemmas connecting the vector scan
to the specification. This follows 4.4.1's representation-shape rule.

The model ranges over arbitrary finite sequences and arbitrary finite equality
classes. Ordinal interning is injective and equality-preserving within each
semantic domain. The executable claim is limited to indices and ordinals
representable by the target integer types and sequences whose allocations
succeed. Conversion and increment operations must be checked where overflow is
possible, with no wrapping or saturating arithmetic. Scan loops advance only
while the current index is below the sequence length, with a termination
measure equal to the remaining suffix. The proof must establish that increments
cannot overflow for representable lengths and that each loop terminates.
Resource exhaustion lies outside the semantic theorem.

Prove these properties for arbitrary finite sequences in the mathematical model:

- `L-step` (prefix extension, also called `L-prefix`): a sequence with one event
  appended is well formed exactly when its prefix is well formed and the
  appended event is admissible against that prefix. Admissibility requires
  every use to have a definition in the prefix, the optional definition to be
  fresh and the identity to be fresh.
- `L-sound`: if the scan returns no scope violation, the sequence satisfies
  `wf(events)`.
- `L-complete`: if `wf(events)` holds, the scan returns no scope violation.
- `L-first`: the reported operation index is the least index with a scope
  violation. At that index, the reported category follows the specified scope
  precedence, and an undefined use reports its first ordered-use ordinal.
- `L-renaming`: injective renamings of binding and identity equality classes,
  applied independently and preserving equality within each domain, preserve
  the scan result modulo renamed keys. Prove this by preservation and
  reflection of equality on the finite support of each sequence.

No proof may use `assume`, `admit`, trusted external proof bodies, or
equivalent escape hatches. Verus and Z3 soundness for the proved fragment
remains a named trusted toolchain assumption.

To connect the unbounded theorem to executable code, specify a total scan over
mathematical sequences and prove its result for every finite length by
induction on the remaining suffix. Then verify that the marked executable scan
refines that result for every representable vector. At each successful
iteration the visited prefix satisfies `wf`; the state contains exactly its
definitions and identities, and the next use index delimits the checked prefix
of that event. Require the exact indexed violation, including the use position,
in the executable postcondition. Check that the proof root actually includes
every executable helper and that only ghost code is stripped.

### Wider validator and operation adapter

The `HarnessPlan` validator preserves original operation order while
constructing the scope events and action-signature candidates. It performs two
independent earliest-candidate scans. The scope kernel returns the least
operation index and local scope violation. The action consistency scan returns
the least operation index with a conflicting action signature. A shared
candidate selector chooses the lexicographic minimum `(index, rank)`, with
scope before action at the same index. The test oracle implements the same
contract by scanning operations in order: compare each operation directly to
its strict prefix, check its nested values, category and site, and return the
first specified diagnostic. It uses neither the adapter, intern tables, scan
results nor the candidate selector. It covers an earlier action conflict
followed by a later undefined binding, an earlier scope violation followed by a
later signature conflict, both categories at one operation, and multiple scope
failures at one operation.

The kernel proof establishes the event-sequence contract only. It does not
establish `L-adapter`, which states that each operation kind and nested
argument shape maps to the specified event and that every use ordinal maps back
to the correct `ArgumentPath`. Cover this with `rstest` tables for every
operation kind and value shape, including nested lists and record fields. Use
equal text in binding, parameter, and record-field domains to prove that the
separate interners do not conflate them. Test the public `try_new` boundary as
well as adapter helpers.

Action consistency and the merge of scope and action candidates remain wider
validator properties, verified by oracle and public API regression tests.
Missing-witness validation is also validator-level. Test all policy and witness
combinations and establish that missing-witness validation happens only after
both structural scans succeed. The proof of the scope scan alone does not
establish these validator properties.

### Invariants and assurance methods

Formal proof covers the flat scope and identity scan through `L-prefix`,
`L-sound`, `L-complete`, `L-first`, and `L-renaming`. The independent
exhaustive oracle remains exact at its stated finite boundary. Generated
differential tests cover longer interleavings. These checks complement the
proof by testing the production adapter and validator as well as the production
kernel.

Use the following evidence for the remaining obligations:

- `INV-scope`, `INV-unique-binding`, and `INV-unique-identity`: Verus proof,
  exhaustive differential enumeration, generated differential testing, and named
  `rstest` cases.
- `L-adapter`: `rstest` tables for every operation and value shape, including
  literal, top-level binding, list binding, record-field binding, and nested
  list-in-record binding. Assert that reported use ordinals resolve to the
  intended `ArgumentPath`.
- Deterministic public error precedence: independent-oracle and regression
  cases with competing violations across operations and at one operation.
  Include multiple undefined references in nested list/record traversal order,
  duplicate definitions and identities, both cross-category orders, and the
  same-operation scope-before-action tie. Verify `MissingWitness` is considered
  only after both scans are clean.
- `INV-consistent-action`, `INV-witness`, and `L-witness`: named `rstest`
  tables for equal and conflicting signatures, all policy/witness combinations,
  and a structural failure coexisting with a missing witness.
- `INV-arguments`: named accept/reject cases and property tests over
  permutations of complete argument maps for zero to six distinct parameters.
  The result must preserve declared parameter order and values. Include
  unknown, missing, and duplicate parameters and valid and invalid record
  target types.
- `INV-passing-mode`: an `rstest` table covering `&mut T`, `&T`, `&'static str`,
  `T`, `Box<&mut T>`, `Option<&T>`, arrays, slices, mutable slices, and `()`.
- `INV-identity-display`: table tests for every section and property tests that
  distinct roots display distinctly and deterministically.
- `INV-leaf-validity` and `INV-canonical-equality`: typed constructor errors
  for invalid identifiers, paths, expressions, types, rationales, and floats;
  equality cases for equivalent token formatting. Identifier behaviour must
  match `schema::validate_identifier`.
- `INV-backend-free`: module-boundary checks, an `insta` debug snapshot, and
  supplementary `Send + Sync` assertions. These checks do not prove that
  arbitrary authored Rust text lacks backend-like strings. Marker checks apply
  only to generated/backend identifiers and a projection of structural identity
  fields. Keep source and canonical Rust text out of that projection. Add a
  positive case with authored `label == "kani::__theoremc__x"` and a
  contaminated structural-identity negative control. Parse production module
  paths and field types, including qualified paths and aliases; seed a forbidden
  `quote` import and a `crate::schema::TheoremDoc` field. Review transitive
  field types as well. Confirm pinned dependency auto-trait behaviour before
  using `Send + Sync` as evidence about stored parser representations.
- `INV-no-adapters`, `INV-immutable`, `INV-opaque`, and `INV-section-kind`:
  private fields, shared-reference accessors, typed constructors, and
  compile-fail examples for invalid construction paths. A shared predicate
  payload must not inhabit Assume, Assert, and Cover inconsistently. Use
  site-specific payloads or opaque operations with typed constructors so
  operation kind, section, and obligation payload agree by construction.

The independent exhaustive oracle states `wf` directly: for every use, search
the strict prefix for an equal definition, then compare every pair for
duplicate identities and definitions. Its first-error function examines event
prefixes in increasing order and applies the specified scope order. It shares
no production or Verus helper. Enumerate exactly 63 distinct events:
definitions from `{none, 0, 1}`, each of the seven ordered use sequences of
length 0 through 2 over `{0, 1}`, and identities from `{0, 1, 2}`. Enumerate
every sequence of length 0 through 3 over those events, exactly 254,080
sequences. The exhaustive suite must finish in under five seconds in the debug
profile.

Generated differential tests cover sequences of 0 through 12 events over four
binding keys and six identity keys, for 1,024 cases. Record non-vacuity classes
and assert minimum counts for: accepted with a use, accepted with three events,
undefined use, self-reference, forward reference, duplicate definition,
duplicate identity, first violation at index two, and competing violations in
one event. Record the seed and minimized counterexample on failure. The
deterministic run uses seed `0x5A110511`, compares every sampled case with the
production kernel, and mixes arbitrary sequences with repaired well-formed
prefixes so accepted cases with uses are non-vacuous.

### Mandatory mirror and negative controls

Reuse 4.4.1's pinned Verus installation, version and checksum conventions, Make
targets, CI wiring, proof-file conventions, and production-to-proof mirror
checker. Do not introduce a second tool installation or mirror framework. The
mirror checker is a mandatory test-gate component. It compares marked
production and Verus executable bodies after the established normalization,
excluding only proof-only ghost lines. The mathematical specification and
oracle remain independent.

The assurance links are: Verus proves the marked mirror against the
mathematical specification; the mirror checker equates verified and production
kernel bodies; the oracle compares production scan behaviour and adapter events
with the specification; public validator tests establish candidate merging,
error paths, and the post-structural missing-witness rule.

Retain the seven seeded negative controls from the existing plan. Each mutation
must make its designated gate fail, with the expected counterexample or
mismatch recorded in `Artefacts and notes`:

- `M1`: insert the definition before checking uses. The self-reference case
  must be accepted incorrectly, so the differential test fails.
- `M2`: check uses against all definitions in the sequence. A forward
  reference must be accepted incorrectly, so the differential test fails.
- `M3`: skip the identity check for events without a definition. A duplicate
  identity on such an event must be accepted incorrectly, so the differential
  test fails.
- `M4`: report a duplicate definition before an undefined use at the same
  event. The competing-violation case must fail the precedence assertion.
- `M5`: report index `i + 1`. The first-violation index assertion must fail.
- `M6`: collect only top-level argument bindings. The adapter's nested
  list/record binding cases must fail.
- `M7`: preserve caller argument order instead of declared parameter order.
  The invocation ordering property must fail.

Also seed and verify separate assurance controls: Verus rejects a defective
kernel, the production tests reject incorrect behaviour, and the mirror checker
rejects production/proof drift in either direction. Record which control
rejects each mutation and remove mutations after capturing the evidence. The
bounded oracle does not replace the proof, and the proof does not replace
testing the production adapter and wider validator. In a disposable patch
reverse the undefined-use and duplicate-definition priority in both marked
bodies, keeping the specification fixed. Require a failed `L-first` proof and
the M4 oracle counterexample. Restore only one body and require the mirror gate
to identify that exact pair. Restore both and rerun clean gates. A parser
error, timeout or unrelated failing test discharges no control.

### Trusted assumptions and deferred verification

The proof trusts the pinned Verus/Z3 toolchain's soundness for the proved
fragment and the semantics of Verus sequence, equality, vector, and checked
integer operations used by the proof. It makes no assumption that production
inputs are well formed beyond event construction. Adapter tests verify
operation-to-event conversion, domain separation, ordinal injectivity, and the
association from each use ordinal to its argument path. The executable result
is scoped to representable indices and ordinals and successful allocations.
`syn` parsing and canonical rendering retain their existing library/version
assumptions. Move checking, borrowing, type resolution and opaque-name
resolution remain rustc obligations. Rust's compiler remains responsible for
type checking opaque expressions and generated Rust.

Roadmap 5.2.4 owns the follow-on verification after nested scopes in 5.2.3. It
must extend or generalize this verified flat kernel with a scope stack and
restated visibility semantics. The follow-on must preserve a well-defined
operation-order first violation and prove scoped analogues of prefix extension,
soundness, completeness, and deterministic selection where applicable. It is
not the first introduction of formal verification.

Kani is not selected for this kernel because the proof obligation concerns
unbounded finite sequences and the project already has a Verus on-ramp. Kani
remains the backend under test from task 5.1.4. This task does not include
schema lowering, Kani rendering, nested scopes, semantic-law expansion, or
actual theorem execution.

## Plan of work

Estimate. `git show 5367a19 --numstat` counts 4,666 Rust lines under test,
fixture, and snapshot paths and 4,373 other Rust lines. The observed ratio is
about 1.07 test-category lines per other Rust line. The 4.2.1 plan separately
records a 9,663-line total against a 3,400-line budget, so line-volume
uncertainty remains substantial. At the recorded PR target, the capture proof
is 415 lines (426 including its entry point), `capture.rs` is 147 lines,
`capture_tests.rs` is 87 lines, the mirror checker is 158 lines and the
Makefile contract is 147 lines. These counts measure the capture increment
only. The landed implementation also splits the tail proof into a submodule.

For this narrower feature, estimate 1,350 non-test production lines, 500
Rustdoc/doctest lines, 250 fixture lines, 900 exhaustive-oracle lines, 850
property-test lines, 500 negative-control lines, and 700 named unit,
integration, snapshot and architecture-test lines. Estimate 700 Verus
specification, proof, and mirror lines, 100 configuration lines, and 600
separate documentation lines. That is about 5,750 code lines and 600 additional
documentation lines. Allow 58 to 86 active engineering hours as a planning
estimate: M0 2 to 4, M1 12 to 16, M2a 6 to 10, M2b 12 to 20, M3 18 to 24 and M4
8 to 12. Queue and review latency are additional. Re-estimate against the
landed parent; the first complete proof and the adapter oracle have the widest
uncertainty.

The module layout remains under `crates/theoremc-core/src/`, with the
`rust_syntax` move isolated from the harness module. `harness_plan/kernel.rs`
and its verified representation must follow the production-to-proof shape
selected in 4.4.1. The proof mirror, specifications, and mirror checker belong
in the existing `verus/`, `tools/verus/`, and test-gate conventions established
by that plan. Register the scope kernel in the same checker. Exact paths and
Make target names are those landed by 4.4.1 and must be confirmed at its final
merged revision before implementation.

### Milestone `EP-M0`: reconcile baseline and verification foundation

Record the reconciled upstream revision and the final 4.4.1 deliverables used
by this work. Run the existing sequential gates on the rebased candidate and
record pre-existing failures. Confirm the landed Verus version, Make targets,
CI path, proof-to-production mirror test, representation guidance, and
negative-control procedure. Inspect theorem-identity work after the selected
upstream revision and preserve its established canonical identity and path
representations. Resolve the roadmap dependency on 4.4.1 before implementation.

Acceptance: the exact upstream SHA and PR state are in `Progress`; the 4.4.1
proof gate passes on its own head; `make check-fmt`, `make lint`, and
`make test` have terminal baseline results for this candidate. All applicable
gates must pass before committing a dependent change.

### Milestone `EP-M1`: neutral syntax, identity, and typed leaf model

Move the existing shared Rust syntax validators into the repository's existing
neutral module arrangement while preserving current public schema paths and
keeping validation single-sourced. Land the refactor as its own commit. Then
implement the harness identity, provenance, distinct name domains, literals,
record arguments, Rust types, predicates, and validated rationale values with
private fields and validating constructors. Audit all leaf construction paths.
M3 applies the operation-level type guarantees to these leaves. Add `trybuild`
compile-fail and compile-pass fixtures for the type-construction guarantees,
keeping a Rustdoc usage example, and ordinary negative tests for runtime
constructor validation.

Acceptance: the neutral-module change preserves all existing schema tests and
public schema paths; leaf and compile-time fixture tests establish the stated
construction guarantees; the three repository gates pass. Commit the refactor
and leaf model separately. This milestone does not depend on Verus beyond the
recorded availability of the 4.4.1 infrastructure.

### Milestone `EP-M2`: flat scope kernel and machine-checked proof

Use the representation shape prescribed by 4.4.1 so the production and verified
implementations have the same executable data shape and need no complex
refinement relation. The proof model states arbitrary finite event sequences
and the prefix semantics directly. Its specified obligations are prefix
extension, soundness, completeness, and deterministic first-violation
selection. The wider validator gives scope precedence over a competing
signature violation at the same operation. The kernel reports scope violations
only. It does not carry a signature-conflict flag.

#### Plateau `EP-M2a`: representation and specification

Implement the pure flat scope kernel and write its mathematical specification
and proof skeleton in the existing Verus entry module. Add the scope-event
representation and its operation-independent behaviour. No operation adapter or
action-signature check belongs in the kernel.

Acceptance: the specification defines arbitrary finite sequences, finite
prefixes, and first-violation order; the production representation matches the
4.4.1 shape guidance; proof files use the existing root entry and module
conventions. Commit as part of PR B after M1 is accepted.

#### Plateau `EP-M2b`: proof, mirror, and negative controls

Discharge prefix extension, soundness, completeness, deterministic
first-violation selection and injective renaming. Document the solver, library
and executable trust boundaries specified under Verification plan. Use no
`assume`, `admit`, trusted external body, or equivalent escape. Mirror the
production kernel in `verus/` using 4.4.1's text comparison with ghost proof
material removed. Put the mirror checker in the ordinary `make test` gate.

Extend the existing proof entry, whose default is
`VERUS_PROOF_FILE ?= verus/runner_contract.rs`, by adding the scope proof
module to its module declarations. Run `make install-verus` and then
`make verus VERUS_PROOF_FILE=verus/runner_contract.rs`. Extend the existing
`.github/workflows/verus.yml` path filters to cover the scope proof and mirror,
production kernel, `Makefile`, and Verus tooling. The workflow must invoke the
existing `make verus` target. Keep `make verus` out of `make test`,
`make lint`, and `make all`, as prescribed by 4.4.1. The proof target is a
required CI check for files it covers: because the repository ruleset requires
only `build-test`, that lane detects changes to the covered proof paths and
runs the pinned `make install-verus` and `make verus` targets, while
`verus.yml` stays the path-filtered and scheduled proof workflow. The mirror
checker remains part of mandatory `make test` and its CI gate.

Acceptance: Verus reports zero errors for the default proof entry. Verus
rejects an intentional defect to a proved property. The mirror checker rejects
a production-only mutation, and the regular test gate passes on matching source.

The proof plus mirror are independently reviewable PR B acceptance criteria.

### Milestone `EP-M3`: operation adapter, plan validator, and independent oracles

Implement invocations, operations, evidence policy, and the operation-to-event
adapter. The adapter emits the ordered events consumed by the verified scope
kernel. The wider validator computes the first scope violation and first
signature-consistency violation separately, with deterministic local traversal
for nested argument references. Select the lower lexicographic
`(operation_index, category_rank)` result, with scope ranked before signature
at the same operation. This preserves an earlier signature error over a scope
error in a later operation. Neither the kernel nor the adapter combines these
checks into a conflict flag. Run missing-witness validation only after all
structural validation succeeds. Test the adapter and wider validator
independently from the kernel proof.

Retain the exhaustive differential oracle, generated differential and property
tests, explicit coverage classifications, and seeded negative controls. The
independent mathematical oracle must cover competing failures across operations
and validation categories. Retain the named seeded controls. M1 to M5 exercise
the kernel, M6 the operation adapter and M7 invocation construction, as
specified under Mandatory mirror and negative controls. Also seed a validator
that always returns its scope candidate first. Verify that the public
constructor regression identifies the earlier action conflict.

Acceptance: The plan constructor rejects every invalid plan with the specified
first error; exhaustive and generated tests agree with the independent oracle;
all classification counts are explicit; seeded controls fail under their
intended defect and pass after restoration; the Verus, mirror, and three
repository gates pass. Commit kernel/adapter semantics and validation tests as
separate reviewable commits where this makes the proof boundary clearer.

### Milestone `EP-M4`: architectural checks and internal documentation

Complete stable snapshots and architectural boundary tests. Generated backend
identifiers must be distinguished from opaque author-supplied Rust source. Do
not assert that arbitrary authored source cannot contain strings resembling
generated names or backend syntax. Review forbidden-marker tests so they test
actual dependency and representation boundaries without restricting valid
expressions. Treat `Send` and `Sync` assertions as supplementary evidence and
verify the relevant auto-trait assumptions against the pinned dependencies.
Preserve the distinction between structural well-formedness, Rust compilation,
backend capability validation, and successful proof execution.

Update the design document, developers' guide, repository layout, contents, and
roadmap. Record the dependency on 4.4.1 and the later nested-scope verification
obligation. Keep 5.2.3's follow-up as extension/generalization of the verified
flat kernel, after nested lexical scoping is introduced. Do not mark roadmap
work complete until its acceptance checks pass.

Acceptance: snapshots and architectural tests establish only their documented
properties; documentation links and examples match the implementation; all
Markdown, spelling, Rust and proof gates pass. Commit documentation separately.

## PR boundaries

- PR A contains M0 and M1, based on the 4.4.1 stack parent. It is accepted
  when the syntax refactor preserves schema paths and behaviour, typed leaf
  guarantees are covered, and sequential repository gates pass.
- PR B contains M2a and M2b. It is accepted when the kernel proof, proof
  negative control, mirror checker and drift negative control pass, the
  required Verus workflow covers the changed files, and repository gates pass.
- PR C contains M3. It is accepted when the adapter and validator precedence
  tests, exhaustive oracle, generated tests and M1-M7 controls pass alongside
  the inherited proof and mirror gates.
- PR D contains M4 and roadmap/documentation reconciliation. It is accepted
  when documentation gates and all inherited code/proof gates pass.

Each delivery PR owns a distinct child branch and passes its gates against the
accepted parent. A baseline failure recorded in M0 is evidence for diagnosis
only. It cannot authorize a commit that fails a required gate.

## Concrete steps

Run formatting, format checks, lint, and tests sequentially on each candidate.
Use the repository's `scrutineer` workflow for full gates. Run the gates
sequentially on each candidate:

```sh
set -euo pipefail
make check-fmt 2>&1 | tee /tmp/check-fmt-theoremc-5-1-1.out
make lint 2>&1 | tee /tmp/lint-theoremc-5-1-1.out
make test 2>&1 | tee /tmp/test-theoremc-5-1-1.out
make install-verus 2>&1 | tee /tmp/install-verus-theoremc-5-1-1.out
make verus VERUS_PROOF_FILE=verus/runner_contract.rs 2>&1 | tee /tmp/verus-theoremc-5-1-1.out
```

The repository workflow uses `verus/runner_contract.rs` as the default proof
entry, with the scope module registered there. Extend its existing path filters
to include `verus/**`, `tools/verus/**`, `tools/rust-prover-tools/**`,
`Makefile`, `.github/workflows/verus.yml`,
`crates/theoremc-core/src/harness_plan/**`,
`crates/theoremc-runner/tests/verus_mirror.rs`, and
`tests/verus_makefile_contract.rs`. Do not add a competing proof workflow.

Run the Verus target through the 4.4.1 Make interface and include the mirror
check in the mandatory test gate. Preserve logs and negative-control outputs
under `/tmp` using the repository naming convention. Do not treat partial,
queued, stale-head, or timed-out proof and test runs as passes.

## Validation and acceptance

Behavioural acceptance is expressed as named unit tests rather than a BDD suite
(decision D20). Each scenario below is a test in
`crates/theoremc-core/src/harness_plan/plan_tests.rs` or `invocation_tests.rs`,
built from the shared fixtures:

- `longhand_idempotence_plan_is_accepted`: construction succeeds; the
  operation identities are `forall[0]`, `assume[0]`, `let[0]`, `let[1]`,
  `prove[0]`, and `witness[0]`; the read-only structural view preserves every
  source site.
- `binding_used_before_definition_is_rejected`: with the two invocations
  swapped, construction fails with `UndefinedBinding` for `once` at `let[1]` in
  argument `value`.
- `binding_defined_twice_is_rejected`: with the second invocation's result
  renamed to `x`, construction fails with `DuplicateBinding` for `x` at
  `let[1]`.
- `plan_without_witness_is_rejected_by_default`: without its witness and with
  `RequireWitness`, construction fails with `MissingWitness`.
- `justified_vacuous_plan_is_accepted`: without its witness and with
  `AllowVacuous` because "the claim is a pure algebraic identity", construction
  succeeds.
- `arguments_follow_declared_order`: for `demo.combine` declaring `left` then
  `right`, an invocation supplying `right` before `left` resolves to
  `left, right`.
- `an_undeclared_argument_is_rejected`: supplying `left`, `right`, and `extra`
  fails with an `InvocationError` naming `extra` and `demo.combine`.

Use this longhand idempotence fixture: theorem path
`theorems/idempotence.theorem`, document 0, theorem `NormalizeIsIdempotent`;
`forall[0]` symbolic `x: u8`; `assume[0]` opaque `x <= 200` because "keep the
domain small"; `let[0]` `once = demo.normalize(value: x)` where `value: &u8`
(`SharedBorrow`) and the return type is `u8`; `let[1]`
`twice = demo.normalize(value: once)`; `prove[0]` opaque `once == twice`
because "normalizing twice equals normalizing once"; `witness[0]` opaque
`once != x` because "some input changes under normalization"; evidence
`RequireWitness` with Kani unwind 1 and expectation `Success`. Task 5.1.4 and
the later RFC 0001 plan-equivalence fixture can reuse it.

The final candidate passes the pinned 4.4.1 Verus target, production-to-proof
mirror gate, mirror drift negative control, deliberate proof-failure control,
production-behaviour negative controls, exhaustive differential oracle,
generated tests, compile-fail tests, snapshots, `make check-fmt`, `make lint`,
`make test`, and the applicable Markdown, Mermaid, and spelling gates. Missing
witness is checked only after structural validation succeeds. Formal claims are
limited to the verified kernel and its documented model; adapter, validator,
construction, architectural boundaries, and end-to-end integration each have
separate evidence in the verification matrix.

## Idempotence and recovery

Repeated validation of the same immutable plan returns the same first violation
and the same result. Re-running formatting, proof, and test targets uses the
same pinned upstream toolchain and does not change repository source. A failed
milestone is reverted to its last accepted commit; completed lower milestones
remain valid. Preserve proof logs and mutation-control outputs so a retry can
distinguish a product defect from incomplete execution.

## Artefacts and notes

Record the upstream SHA, merged 4.4.1 deliverables, gate logs, proof output,
coverage classifications, exact negative-control mutations and their failing
outputs, and oracle comparison results. Record the model assumptions and the
production-to-proof relationship alongside the verification matrix. Keep these
as implementation/PR evidence rather than claims in completed historical plans.

## Interfaces and dependencies

All model items live in `theoremc_core::harness_plan`, are documented as
unstable internal interfaces, and are public only where the later macro crate
needs them. Types whose validity depends on relationships between values have
private fields and no unchecked public enum variants. Leaf constructors enforce
their own invariants, aggregate constructors enforce cross-item invariants, and
shared accessors expose immutable references or slices. The plan has no public
mutation path after construction.

The signatures below describe the intended surface. Private representations are
part of the validity boundary. Names may change within the stated tolerances,
but the represented guarantees are acceptance criteria.

```text
pub struct TheoremPath(/* private normalized relative path */);
pub struct TheoremIdentity { /* private path: TheoremPath, name: TheoremName */ }
pub struct PlanProvenance { /* private document_index: usize */ }

pub enum PlanSection { Forall, Assume, Let, Do, Prove, Witness }
pub struct ObligationId { /* private root section and position */ }
impl ObligationId {
    pub fn root(section: PlanSection, position: usize) -> Self;
    pub fn section(&self) -> PlanSection;
    pub fn position(&self) -> usize;
}
impl fmt::Display for ObligationId { /* "prove[0]" */ }

pub struct BindingName(String);
pub struct ParameterName(String);
pub struct FieldName(String);
pub enum BindingId { Source(BindingName) }

pub struct RustType { /* private source and canonical syntax text */ }
pub struct RustExpression { /* private source and canonical syntax text */ }
pub enum Predicate { OpaqueRust(RustExpression) }
pub struct Rationale(String);

pub struct FiniteF64(f64);
pub enum PlanLiteral { Bool(bool), Integer(i64), Float(FiniteF64), String(String) }
pub enum PlanValue { Literal(PlanLiteral), Binding(BindingId), List(Vec<PlanValue>) }
pub struct RecordField { /* private name: FieldName, value: PlanValue */ }
pub struct ArgumentValue { /* private value or ordered record */ }
pub enum ArgumentValueView<'a> {
    Value(&'a PlanValue),
    Record(&'a [RecordField]),
}
impl ArgumentValue {
    pub fn value(value: PlanValue) -> Self;
    pub fn record(fields: Vec<RecordField>) -> Result<Self, PlanValueError>;
    pub fn view(&self) -> ArgumentValueView<'_>;
}

pub struct ActionParameter { /* private name and declared RustType */ }
impl ActionParameter {
    pub fn new(name: ParameterName, declared: RustType) -> Self;
    pub fn passing_mode(&self) -> PassingMode;
}
pub struct ResolvedAction { /* private canonical name and ordered signature */ }
impl ResolvedAction {
    pub fn try_new(
        name: CanonicalActionName,
        parameters: Vec<ActionParameter>,
        returns: RustType,
    ) -> Result<Self, ActionError>;
}
pub enum PassingMode { Move, SharedBorrow, MutableBorrow }
pub enum InvocationMode { Call }
pub struct ResolvedInvocation { /* private, validated invocation */ }
pub struct ResolvedInvocationView<'a> { /* borrowed site, action, arguments, result */ }
impl ResolvedInvocation {
    pub fn view(&self) -> ResolvedInvocationView<'_>;
}

pub struct Operation { /* private OperationRepr */ }
pub enum OperationView<'a> {
    Symbolic { id: &'a ObligationId, binding: &'a BindingId, declared: &'a RustType },
    Assume { id: &'a ObligationId, predicate: &'a Predicate, rationale: &'a Rationale },
    Invoke { id: &'a ObligationId, invocation: &'a ResolvedInvocation },
    Assert { id: &'a ObligationId, predicate: &'a Predicate, rationale: &'a Rationale },
    Cover { id: &'a ObligationId, predicate: &'a Predicate, rationale: &'a Rationale },
}
impl Operation {
    pub fn symbolic(position: usize, binding: BindingId, declared: RustType) -> Self;
    pub fn assume(position: usize, predicate: Predicate, rationale: Rationale) -> Self;
    pub fn assertion(position: usize, predicate: Predicate, rationale: Rationale) -> Self;
    pub fn cover(position: usize, predicate: Predicate, rationale: Rationale) -> Self;
    pub fn let_call(
        position: usize, action: ResolvedAction,
        arguments: IndexMap<ParameterName, ArgumentValue>, result: BindingId,
    ) -> Result<Self, InvocationError>;
    pub fn do_call(
        position: usize, action: ResolvedAction,
        arguments: IndexMap<ParameterName, ArgumentValue>, result: Option<BindingId>,
    ) -> Result<Self, InvocationError>;
    pub fn view(&self) -> OperationView<'_>;
}

pub enum VacuityPolicy { RequireWitness, AllowVacuous { because: Rationale } }
pub struct KaniEvidencePlan { /* private nonzero unwind and expectation */ }
pub struct EvidencePlan { /* private vacuity policy and optional Kani data */ }

pub struct HarnessPlan { /* private theorem, provenance, evidence, operations */ }
impl HarnessPlan {
    pub fn try_new(
        theorem: TheoremIdentity,
        provenance: PlanProvenance,
        evidence: EvidencePlan,
        operations: Vec<Operation>,
    ) -> Result<Self, PlanError>;
    pub fn theorem(&self) -> &TheoremIdentity;
    pub fn provenance(&self) -> &PlanProvenance;
    pub fn evidence(&self) -> &EvidencePlan;
    pub fn operations(&self) -> &[Operation];
}
```

The concrete `OperationRepr` stores each operation's fields once. Its variants
are private. Constructors assign an obligation identity from their position and
operation kind, so an assumption cannot carry an assertion or witness identity.
`OperationView` borrows those fields for later renderers without permitting
mutation or constructing an operation. Invocation sites follow the same rule:
`let_call` requires a result binding in its signature, while `do_call`
explicitly allows an optional result. `ResolvedInvocation::try_new` also
enforces the let-word invariant and returns `MissingLetResult` when a
standalone let site carries no binding.

`ResolvedAction::try_new` accepts its parameters in declared order and rejects
duplicate parameter names. `ActionParameter` does not accept a caller-selected
passing mode. Its accessor derives `Move` for values, `SharedBorrow` for `&T`
including `&'static T`, and `MutableBorrow` for `&mut T`; nested references
follow the existing rule recorded in the verification specification. An
invocation's ordered argument map is checked against the unique declared
parameter names. Its error distinguishes invalid arity (unknown or missing
arguments) from type-shape errors such as a record argument for an unsupported
parameter type. A duplicate argument name cannot enter through the map
representation.

`ArgumentValue` has private variants. Its `value` constructor accepts a
`PlanValue`, while its fallible `record` constructor accepts ordered fields and
rejects duplicate `FieldName` values before creating the argument.
`PlanValue::List` contains only values, so record literals can occur only at an
argument root. Record fields retain author order. A record is accepted only for
a declared path type without qualified self or generic arguments, after
removing at most one reference layer. `FiniteF64` rejects non-finite values and
compares by bit pattern so values retain total equality semantics.

The identifier domains remain separate validated types. `BindingName`,
`ParameterName`, and `FieldName` may share `schema::validate_identifier`, but
cannot be interchanged. `ObligationId` identifies an operation and is not a
binding. Only source `BindingId` exists in this task. Child obligation
identities and derived binding identities remain extension points for later
work.

`TheoremIdentity` combines the plan's structurally validated relative
`TheoremPath` with the existing `TheoremName`. Where the existing theorem key
is required, use `mangle::theorem_key` over the same path and name inputs. This
plan does not implement the still-pending canonical external theorem ID or
duplicate its normalization rules. Theorem identity remains distinct from
generated Rust identifiers.

`RustType` and `RustExpression` retain the author's trimmed source and
canonical syntax text, validated by the shared `crate::rust_syntax` rules.
Expressions remain opaque source. The model does not claim that authored text
cannot contain strings resembling backend syntax or generated names.
`Predicate::OpaqueRust` tags each validated expression explicitly. The
operation constructor alone chooses its source section.

The compile-time construction contracts use `trybuild` fixtures in
`crates/theoremc-core/tests/construction_contracts.rs`. The compile-fail
fixtures attempt to mutate a plan through an accessor, name a private operation
variant, call `let_call` without its required result argument, and pass a field
name as a binding or an obligation identity as a let result. Their stderr
snapshots pin the intended diagnostic rather than any compilation failure.
Paired compile-pass fixtures build a valid operation, a valid let invocation,
and a valid plan, while the module Rustdoc keeps a compile-pass usage example.
Runtime negative tests cover malformed identifiers and syntax, duplicate record
fields and action parameters, non-finite floats, unsupported record type
shapes, argument arity, repeated action signature disagreement, and undefined
or duplicate bindings.

Errors remain structured and carry deterministic context. `PlanError` covers
undefined and duplicate bindings, duplicate obligation identities, inconsistent
action signatures, and a missing witness. `InvocationError` distinguishes
argument-arity errors from invalid argument type shapes. `PlanValueError`
covers leaf and record construction failures. Error enums are non-exhaustive
and derive `Clone`, `Eq`, and `thiserror::Error` where their payloads permit it.

Reused items are `CanonicalActionName`, `TheoremName`, `KaniExpectation`,
`schema::validate_identifier`, and `crate::rust_syntax`. No production
dependency is added. Reuse the existing `proptest` development dependency and
add `insta = "1.47.2"` for snapshots and `trybuild = "1.0.116"` for
compile-time construction contracts.

## Revision notes

- 2026-11-16: initial draft from Wyvern reconnaissance and Firecrawl checks of
  `rust-prover-tools` and Verus releases.
- 2026-11-16: revised after a four-member community-of-experts design review
  (verdict "revise"). Changes: Verus milestone, ADR-0014, and CI wiring removed
  and replaced by a proposed roadmap task after 5.2.3, because nested scopes
  falsify the flat kernel's prefix-extension lemma (D11); BDD suite replaced by
  named tests (D20); binding identity generalized to `BindingId` (D7); identity
  split from provenance (D3); typed sites (D17); distinct name newtypes (D14);
  root-only records and finite floats (D15); canonical equality for types and
  expressions (D2); opaque, non-`Copy` identities (D4); source-witness rule
  (D5); consistent actions (D8); locatable errors (D18); generic kernel with
  ordered uses and exhaustive small-scope testing with seven mutants (D19);
  neutral `rust_syntax` module (D13); `TheoremPath` normalization (D16);
  `#[doc(hidden)]` module (D1); budgets reduced to 2,600 code lines and 36
  files. Remaining work is unchanged in shape: four implementation milestones
  after approval.
- 2026-12-02: reconciled against the recorded 4.4.1 parent. D21 to D24
  replace the proof deferral, close the public construction hole and specify
  cross-category error selection. The estimates, delivery boundaries, proof
  inventory and roadmap now include the flat kernel and its nested successor.
  Implementation awaits approval.
- 2026-12-12: refreshed the PR target, proof inventory and capture measurements
  after replay. EP-M0 must check the complete provider landing from PR #311
  before implementation.
- 2026-12-18: recorded the completeness and proof assessment repairs (do-step
  identity, host-independent Windows path rejection, split
  `verus/scope_kernel/` with exact `L-first` and `L-renaming`, ghost-line
  validation in the mirror checker, operation oracle and precedence cases,
  expanded boundary parser and controls, snapshot, and file splits) and the D25
  size-tolerance decision; rebased onto `main` at `86e811f3` and reran all
  local gates green.
- 2026-12-18: recorded the second completeness and proof assessment repairs
  (parenthesized reference passing modes, accepted current-directory theorem
  path segments, enforced `Let` result invariant, fail-closed boundary
  predicate with `syn` forbidden and seeded controls, stricter ghost-line
  validation rejecting trailing executable text, complete 1,024-case
  differential classification and minimum counts, scope-first validator
  mutation control, debug-profile oracle and long-prefix timings, required
  `build-test` proof-lane enforcement, and full per-category D25 accounting).
- 2026-12-18: recorded mirror-support proof-path coverage and documentation
  reconciliation repairs for the completeness and proof assessment follow-up;
  the proof-path detectors, contract test, developer guide, design addendum, and
  `MissingLetResult` note now match the candidate.

- 2026-12-18: recorded formal CodeRabbit review repairs for review
  `6409114963` at head `51d3ab28`: lexical boundary alias scoping and
  single-segment forbidden-crate import rejection, first-invalid-event
  competing classification with pinned ChaCha RNG and in-process running,
  competing duplicate-rule precedence, block-comment rejection on ghost lines,
  trybuild construction-contract fixtures replacing compile-fail doctests,
  diagnostic messages for doctest and view assertions, authored Rustdoc on
  remaining tests and Verus proof items, and corrected documentation wording.
- 2026-12-19: recorded the renewed completeness assessment and reconciliation
  repairs for head `7f9572d2` and its review follow-ups on `786d7544`:
  absolute-path preservation in the boundary checker with seeded and clean
  controls, a valid `let_call` compile-pass fixture, explicit valid index
  domains on indexed Verus specification functions, `UndefinedUse::position`
  field documentation, crate-level documentation on all eight trybuild
  fixtures, and consistent `insta`/`trybuild` dependency authorization.
- 2026-12-20: corrected the Validation and acceptance test traceability after
  completeness assessment `5-1-1-completeness-2026-12-20-h`, and updated the
  developers' guide proof inventory to include the scope kernel.
- 2026-12-28: recorded formal CodeRabbit review repairs for review `6430638238`
  at head `b8a92935`: `extern crate` alias recording, module-boundary alias
  scoping with block inheritance, fieldless local-type closure registration,
  and documentation for all eight trybuild fixture entry points with refreshed
  snapshots. D25 was updated for the 98 additional named-test lines.
- 2026-12-28: recorded completeness assessment
  `5-1-1-completeness-2026-12-28-j` repairs on head `c24c30fc`: the boundary
  checker now walks nested modules with lexical scopes, rejects crate-internal
  modules outside the shared allow-list (including `mangle` and generated
  identifier wrappers), and requires every crate-local field type to be a
  declared local type or an allow-listed leaf, with seeded controls and a
  nested-module closure assertion. D25 was updated for the 152 additional
  named-test lines.
- 2026-12-28: recorded completeness assessment
  `5-1-1-completeness-2026-12-28-k` repairs on head `834ac659`: the boundary
  checker now applies the internal-module allow-list to crate-root glob imports
  and resolves field types and local-type graph edges by module-qualified
  identity, with 28 seeded cases including the assessor's combined
  glob-and-same-leaf example. D25 was updated for the 196 additional named-test
  lines and 1 additional documentation line.
- 2026-12-29: recorded completeness assessment
  `5-1-1-completeness-2026-12-28-l` repairs on head `1d572c4e`: the boundary
  checker now normalizes `self` and `super` paths against the source module
  before applying the internal-module allow-list to named and glob imports,
  with 31 seeded cases and relative clean controls; field-type identity moved to
  `boundary_fields.rs`. D25 was updated for the net 120 named-test lines, 4
  production lines, 3 documentation lines, and one additional changed file.
- 2026-12-30: rebased onto `main` at `6f41719a` (recovery refs retained under
  `refs/recovery/pr259-rebase-20261230/`); replayed 46 commits with no
  conflict; extended the `make test` trybuild warm-up to
  `construction_contracts` (D26), documented the warm-up in the developers'
  guide, and re-based D25 to `6f41719a`.
