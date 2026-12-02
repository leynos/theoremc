# Issue 306: migrate the cargo theorem CLI from OrthoConfig v0.11.0 to v0.12.0

This ExecPlan (execution plan) is a living document. The sections `Constraints`,
`Tolerances`, `Risks`, `Progress`, `Surprises & discoveries`, `Decision log`,
`Outcomes & retrospective`, `Conformance basis`, and `Verification plan` must
be kept up to date as work proceeds.

Status: DELIVERED, awaiting merge

Branch: `issue-306-migrate-from-ortho-config-v0-11-0-to-v0-12-0`

Roadmap item: none. Dependency maintenance for the CLI configuration spine is
tracked by issue #306. Roadmap item 4.1.2 records the original v0.10.0 adoption
and remains a historical completion record.

## Purpose / big picture

The `cargo theorem` command-line application reads layered configuration
through OrthoConfig, a separate open-source library. The baseline repository
resolved OrthoConfig 0.11.0; issue #306 requires the published 0.12.0 release
so the application receives the release's corrected discovery,
environment-merging, and metadata behaviour instead of pinning an older graph.

The user-visible contract must not change. `cargo theorem context --json` must
still emit the same versioned agent-context document, the same global flags
must parse with the same precedence, and configuration failures must keep exit
class 3 while internal output failures keep exit class 10. What changes is the
behaviour of the configuration loader underneath that contract:

- a supplied non-empty `--config` path or `THEOREMC_CONFIG_PATH` value must
  resolve even when a valid automatic project file also exists;
- sibling nested environment variables such as
  `THEOREMC_CMDS__CONTEXT__LEVEL` and `THEOREMC_CMDS__RUN__LEVEL` deep-merge
  under one parent, while a parent set as both a scalar and an object is a
  configuration error;
- an explicit command-line value outranks file and environment values even
  when it equals the built-in default;
- an `extends` chain is bounded at 64 files; and
- the metadata bridge from OrthoConfig documentation IR to cargo-orthohelp's
  agent-context schema now returns a fallible result that the application must
  handle.

After the change, a maintainer can run the same commands and observe the same
document and exit classes, while the regression suite proves each 0.12.0
behaviour through the application's real derived loader.

## Constraints

- Preserve the configuration, CLI, localization, and generated-output
  contracts: no flag removals or renames, no schema-version changes, no change
  to exit classes for existing failures.
- Keep `ortho_config` and `cargo-orthohelp` in `crates/cargo-theorem` only.
  Do not add either dependency to the facade, `theoremc-core`,
  `theoremc-macros`, `theoremc-build-support`, or `theoremc-runner`.
- Keep OrthoConfig default features enabled (TOML and the JSON merge
  representation). Do not enable YAML, JSON5, or metrics features that the
  application does not use.
- Keep every workspace package on Rust 1.89 and the `nightly-2026-12-01`
  toolchain unless a test proves the release requires a change.
- Import the two pinned release documents byte-for-byte from
  `leynos/ortho-config` commit `00d273c3bf3fa0b8009195c67be354df907c4a41` and
  verify their SHA-256 values.
- Retain historical migration guides. Do not edit completed ExecPlans.
- Tests must inject `MapEnv` and file sources or isolate the real executable in
  a child process. Do not mutate the test process environment.
- Do not modify the Lody daemon or its configuration.
- Merge the pull request only after the repository gates and hosted checks
  reach equilibrium; releasing is out of scope.

## Tolerances (exception triggers)

- Files: stop and escalate if more than 40 non-ExecPlan files change. The
  initial 30-file estimate was raised before implementation because the v0.12.0
  users' guide adds five new relative-link targets, and each needs a local
  redirect in addition to the two imports, provenance record, ADR, live guide
  edits, manifests, CI, and code/test files.
- Code: stop and escalate if code changes exceed 350 net lines (production
  source, tests, and executable build or automation logic).
- Configuration: stop and escalate if manifest, lockfile, or CI configuration
  changes exceed 60 net lines.
- Documentation: stop and escalate if documentation changes excluding ExecPlan
  files exceed 2,500 net lines. The imported users' guide alone replaces 1,977
  lines with 3,402 lines, so the budget exists to admit required imports rather
  than to permit open-ended prose.
- Interface: stop and escalate if a public API beyond the new internal error
  variant is needed.
- Dependencies: stop and escalate if a dependency beyond `ortho_config`
  0.12.0, `cargo-orthohelp` 0.12.0, and their existing transitive graph is
  needed.
- Architecture: stop and escalate if the application-only configuration
  boundary, source precedence, profile rules, or generated agent-context schema
  must change.
- Iterations: stop and escalate after three failed attempts to make one
  regression pass for the intended reason.
- Ambiguity: stop and present options if a migration-guide section has more
  than one defensible interpretation that changes behaviour.

## Risks

- Risk: the agent-context document may change additively because 0.12.0 adds
  optional `output`, `profile_field`, `redaction`, and `available_names`
  fields. Severity: medium. Likelihood: medium. Mitigation: capture the
  baseline document, capture the migrated document, compare normalized JSON,
  and record any additive difference rather than silently accepting it.
- Risk: making the metadata bridge fallible could misclassify a generation
  failure as a configuration failure and change an exit class. Severity:
  medium. Likelihood: low. Mitigation: add a distinct error variant mapped to
  the internal class and test that mapping.
- Risk: `cargo-orthohelp` 0.12.0 must be installed for
  `make check-agent-native`; a stale 0.10.0 binary would check the wrong
  schema. Severity: high. Likelihood: medium. Mitigation: install the pinned
  0.12.0 binary locally and update the CI cache key and install command.
- Risk: a targeted lockfile update could select a transitive dependency that
  exceeds Rust 1.89. Severity: high. Likelihood: low. Mitigation: run
  `make msrv` on the locked graph and inspect `cargo tree`.
- Risk: the imported Markdown may violate repository formatting or spelling
  gates. Severity: medium. Likelihood: low. Mitigation: verify with
  `mdtablefix --check`, `make markdownlint`, and `make spelling` before
  committing, and preserve the imported bytes rather than rewriting them.
- Risk: CodeRabbit may be rate-limited during milestone reviews. Severity:
  low. Likelihood: medium. Mitigation: wait the instructed randomized cooldown
  and retry rather than skipping the review.

## Progress

- [x] (2026-12-02) Renamed the branch, pushed it over SSH, and set
  `origin/issue-306-migrate-from-ortho-config-v0-11-0-to-v0-12-0` as upstream.
- [x] (2026-12-02) Set the Lody session title and linked the session from
  issue #306.
- [x] (2026-12-02) Confirmed a clean baseline at
  `06b76489e784a7544bd2b23ddfb5df949bdaeb76`, equal to `origin/main`.
- [x] (2026-12-02) Verified the `v0.12.0` tag object
  `33317381aeab22b4639aa1733658b1c23e2baa2a` peels to
  `00d273c3bf3fa0b8009195c67be354df907c4a41`.
- [x] (2026-12-02) Downloaded the two pinned documents and matched the
  expected SHA-256 values.
- [x] (2026-12-02) Recorded the baseline gate inventory and captured the
  agent-context document on the unmodified tree.
- [x] (2026-12-02) Imported the two pinned documents and their relative-link
  redirects, added ADR-0016 and this plan, and committed them as `deab3bc`.
- [x] (2026-12-02) Recorded `EP-M1` acceptance evidence: `make check-fmt`
  (80 files unchanged), `make markdownlint` (80 files, 0 errors), `make nixie`,
  `make spelling`, `make check-adr-rfc-names` (17 records, 113 links), and
  `make test-workflow-contracts` all pass.
- [x] (2026-12-02) Updated the live guides, ADR-0009 amendment, and CI
  `cargo-orthohelp` pin in the working tree; their documentation gates pass.
- [x] (2026-12-02) Aligned the workspace and application manifests on
  OrthoConfig 0.12.0 and updated only the four OrthoConfig packages in
  `Cargo.lock` with targeted updates; `cargo tree` and
  `cargo metadata --locked` confirm 0.12.0 and the unchanged default features.
- [x] (2026-12-02) Passed the shared documentation IR directly to the now
  fallible bridge, added `ApplicationError::AgentContext` with the internal
  exit class, and mapped it in the JSON and human diagnostics.
- [x] (2026-12-02) Added five injected-source migration regressions and one
  child-process selector regression;
  `cargo nextest run -p cargo-theorem --all-targets --all-features` passes 237
  of 237 tests.
- [x] (2026-12-02) Captured the migrated agent-context document: it is
  byte-identical to the baseline, SHA-256
  `2a3e730cda45af19bd2c172e423244bf31521ca4b564841f5ab315926a03aeca`.
- [x] (2026-12-02) Recorded `EP-M3` evidence: all ten repository gates pass on
  `8952549` (see Outcomes), and draft pull request #307 is published with the
  migration evidence.
- [x] (2026-12-02) Obtained three local `coderabbit review --agent` passes and
  cleared every finding: four local documentation fixes, two import-contract
  dispositions, and two follow-up fixes. The hosted pre-merge warnings drove
  added property tests, an n+1 migration section, and this progress update. The
  first pass reviewed the cumulative diff `06b7648..bda11f0`, the confirmation
  pass reviewed `06b7648..2707d69`, and the final pass reviewed
  `06b7648..f6dc29a`. The final pass covers every commit, including the
  property, boundary, and refactor changes; the earlier passes covered the
  milestones that existed when they ran. Separate per-milestone reviews were
  not run because the CLI rate limit fell to 0 of 10 included reviews.
- [x] (2026-12-02) Closed the assessment follow-ups: the `--config` and
  `THEOREMC_CONFIG_PATH` fail-closed cases in
  `crates/cargo-theorem/tests/entry_points.rs`; the 64-file load and the
  over-limit rejection before parsing in
  `crates/cargo-theorem/src/config_migration_tests.rs`; and the Windows
  limitation and delivery reconciliation in this plan.
- [ ] Merge the pull request at equilibrium and verify the landed commit.

## Surprises & discoveries

- Observation: the codegraph MCP server did not connect in this session.
  Evidence: the connection timed out after 30 seconds. Impact: structural
  navigation used repository search and direct file reads; no migration
  decision depends on codegraph output.
- Observation: `cargo-orthohelp` 0.12.0 re-exports OrthoConfig's documentation
  IR types instead of mirroring them. Evidence:
  `cargo-orthohelp/src/schema/mod.rs` re-exports
  `ortho_config::docs::DocMetadata`. Impact: the application's JSON round-trip
  bridge can pass generated metadata directly, removing a failure path.
- Observation: `ProfilesDeclaration` omits empty `redaction` and
  `available_names` members, and `AgentCommand::output` is omitted when
  undeclared. Evidence: their serializers use `skip_serializing_if` or an
  explicit emptiness check. Impact: the generated agent-context document is
  expected to remain byte-identical for this command surface; the plan verifies
  that expectation rather than assumes it.
- Observation: the baseline `theoremc-macros::expand compile_errors` test
  passed under `cargo test --test expand` in 932.64s but exceeded its 600s
  nextest allowance while compiling trybuild fixtures. Evidence: the
  `test-nextest-gap` log records `TIMEOUT [600.054s]`. Impact: the timeout is
  shared compile-queue contention, not a code failure; the migrated tree is
  compared against the same allowance.
- Observation: the first local CodeRabbit review was rate-limited before it
  could start. Evidence: `coderabbit usage` reported `0 of 10` included reviews
  with full capacity in 59 minutes. Impact: the instructed randomized cooldown
  is being observed before the milestone review.
- Observation: documentation-only edits began during the baseline test retry.
  Evidence: the baseline report records the tree as dirty from 04:40, while
  `Cargo.toml`, `Cargo.lock`, member manifests, and the compiler logs stayed on
  OrthoConfig 0.11.0. Impact: Rust gate semantics stayed on the baseline; the
  documentation gates were re-run on the edited tree and pass.

## Decision log

- D1. Decision: keep `docs/ortho-config/users-guide.md` as the current-release
  guide and add `docs/ortho-config/v0-12-0-migration-guide.md`; retain the
  imported v0.10.0 migration guide and the v0.9.0 redirect. Rationale: this
  matches the established local convention, keeps the current users' guide at
  one stable path, and preserves the migration history a reader needs to
  upgrade from older releases. The v0.10.0 provenance record remains the
  historical hash record for the replaced bytes. Date/Author: 2026-12-02,
  implementing agent.
- D2. Decision: represent a metadata-bridge failure as a new
  `ApplicationError::AgentContext` variant holding `Arc<OrthoError>` and map it
  to the internal exit class (10). Rationale: the bridge produces generated
  machine-readable output rather than loading configuration, so the
  configuration class (3) would misdescribe the failure. `Arc` is the error
  carrier already used by `OrthoResult`, and it keeps the error small.
  Date/Author: 2026-12-02, implementing agent.
- D3. Decision: do not adopt the optional 0.12.0 capabilities (`output`
  metadata, per-field environment parsers, Fluent isolation control) in this
  migration. Rationale: declaring `output` would change the generated
  agent-context document, which the issue requires preserving; the application
  does not use custom environment parsers or Fluent catalogues. Their
  applicability is recorded, and adoption can be a separate decision.
  Date/Author: 2026-12-02, implementing agent.
- D4. Decision: retain the application-owned `SelectedSubcommandMerge`
  adapter and do not switch to typed subcommand loaders. Rationale: the adapter
  consumes the one authoritative file chain resolved by the global loader. The
  new `RequiredConfigSchema` bound applies to typed loaders, which the
  application does not call; `ContextArgs` derives `OrthoConfig`, so it already
  provides the schema. Date/Author: 2026-12-02, implementing agent.
- D5. Decision: merge the pull request through the PR-babysitting workflow once
  checks and reviews reach equilibrium, but do not publish a release.
  Rationale: issue #306 asks not to merge, while the session instruction
  explicitly requires the merge at equilibrium. The later, more specific
  instruction governs the merge; release publication remains out of scope.
  Date/Author: 2026-12-02, implementing agent.
- D6. Decision: raise the non-ExecPlan file tolerance from 30 to 40 before
  implementation. Rationale: the v0.12.0 users' guide adds five relative-link
  targets that each need a local redirect, plus the provenance record, ADR,
  live-guide edits, manifests, CI, and code/tests. The tolerance text records
  the original estimate and the reason for the revision. Date/Author:
  2026-12-02, implementing agent.
- D7. Decision: commit the live-guide, ADR-0009, and CI edits before the
  dependency bump. Rationale: the harness stop hook requires a clean tree
  between turns, and these edits already passed their documentation gates. The
  final branch diff and pull request are unchanged, and the dependency
  manifests remain on 0.11.0 until the next milestone. Date/Author: 2026-12-02,
  implementing agent.
- D8. Decision: record CodeRabbit review coverage as cumulative branch diffs
  rather than separate per-milestone reviews. Rationale: the CLI rate limit
  fell to 0 of 10 included reviews after the first attempt. A final full-scope
  pass reviewed `06b7648..f6dc29a`, covering every commit; the earlier passes
  covered the milestones that existed at the time. The reviewed heads are
  recorded in Progress. Date/Author: 2026-12-02, implementing agent.

## Outcomes & retrospective

Delivered. The workspace and the `cargo-theorem` application resolve
OrthoConfig 0.12.0, the imported v0.12.0 guidance is present with verified
provenance, and the application's configuration, CLI, localization, and
generated-output contracts are unchanged.

- Dependency: only the four OrthoConfig packages changed in `Cargo.lock`; 68
  unrelated dependencies are unchanged, the default features remain
  `serde_json` and `toml`, and the Rust 1.89 floor still passes.
- Contracts: the agent-context document is byte-identical to the 0.11.0
  baseline (SHA-256
  `2a3e730cda45af19bd2c172e423244bf31521ca4b564841f5ab315926a03aeca`), the CLI
  exit classes and streams are unchanged, and a supplied non-empty explicit
  selector now fails closed as the release documents.
- Behaviour: five injected-source regressions, five property tests, two
  boundary regressions, and one executable-level regression covering both
  selector forms cover the changed semantics; the focused suite passes 244 of
  244.
- Gates: nine of the ten gates pass directly on `dce211e`, and the `make test`
  recipe passes with only its nextest global timeout raised. `make check-fmt`,
  `make markdownlint` (80 files, 0 errors), `make nixie` (9 diagrams),
  `make spelling`, `make check-adr-rfc-names` (45 pytest cases, 17 records, 113
  links), `make test-workflow-contracts`, `make lint` (interrogate, yamllint,
  actionlint, rustdoc, Clippy, Whitaker; 229s), `make msrv` (Rust 1.89, 569s),
  and `make check-agent-native` (cargo-orthohelp 0.12.0, mode deny, 0 findings)
  all pass. `make test` was invoked twice and each run reached the repository's
  45-minute nextest global timeout under shared compile-queue contention with
  zero assertion failures (1,222 and 1,215 of 1,249 passing; the remainder were
  not run). The exact recipe then passed with only `--config-file` raising
  `global-timeout` to 120 minutes: `cargo fetch --locked` succeeded;
  `cargo test --no-run` compiled; the standalone `expand` test passed in
  912.7s; nextest passed 1,249 of 1,249 with 0 skipped in 3,057.9s; and
  doctests passed 130 with 7 ignored.
- Test inventory: the baseline listed 1,236 nextest tests; the migrated tree
  lists 1,249, the thirteen additions being five configuration regressions,
  five property tests, two boundary regressions, and one executable selector
  regression that covers both selector forms. The 7 ignored doctests are
  unchanged `ignore`-marked examples, no test carries `#[ignore]`, and both
  Kani scenarios ran under cargo-kani 0.67.0 and passed.
- Reviews: CodeScene reports no issues in the branch delta, and hosted CI is
  green on `dce211e` (`build-test` 10m18s, Kani 1m49s, CodeScene, Gecko
  Security). The first local `coderabbit review --agent` pass raised six minor
  documentation findings. The three local redirect pages now expose every
  fragment target the imported guide links to, and the explicit-selector
  wording now says a supplied selector must resolve. The two findings in the
  byte-for-byte imported guides are protected by the import contract and are
  absent from the confirmation pass. That pass raised two further findings: the
  `cmds.context.*` example was not runnable because `context` accepts no
  command settings, and the recovery steps were tied to one worktree. Both are
  fixed. The application itself exits non-zero for every configuration failure,
  and the imported hashes are unchanged. Hosted pre-merge checks raised three
  warnings: the n+1 migration guide, stale plan progress, and property
  coverage. The guide now has a `cargo theorem` configuration section linked
  from the users' guide and `docs/contents.md`, the progress section is
  current, and the property tests cover the generated range invariants. A final
  full-scope local pass reviewed `06b7648..f6dc29a` and raised five minor
  documentation findings: four are fixed here and in the 0.2.0 guide, and one
  is dispositioned against the byte-for-byte import contract.
- Size: 32 non-ExecPlan files, +189 net code lines, +2 net configuration
  lines, and +2,148 net documentation lines, all within the plan's tolerances.
- Delivery: issue #306 asks that merge and release be left to the maintainer.
  The session instruction explicitly directs the merge at equilibrium, so
  decision D5 applies the later, more specific instruction to the merge and
  keeps release publication out of scope.
- Limitations: Windows path anchoring is not exercised because the repository
  has no Windows CI target. This is an evidential limit, not a claim that the
  application is unsupported on Windows.

Lessons:

- The v0.12.0 metadata bridge returns `OrthoResult`, but `cargo-orthohelp`
  re-exports the documentation IR, so derive-produced metadata can be passed
  straight to the bridge without constructing new literals.
- The release adds optional metadata members, but the bridge omits empty ones;
  the generated document stayed byte-identical, so the contract check needed no
  normalization.
- A focused `cargo nextest` run does not exercise Clippy; the module-document
  `doc_markdown` finding appeared only in `make lint`. The full gate sequence
  remains mandatory before review.
- The 600-second `nested-cargo-builds` ceiling can be exceeded under shared
  compile-queue contention; the standalone `cargo test --test expand` result is
  the fallback evidence for that test, not a gate failure. In this run the
  aggregate finished the trybuild test in 191.9 seconds.
- Local `main` can lag `origin/main`. CodeScene and CodeRabbit must compare
  against the actual pull-request base commit, `06b7648`, or they review
  unrelated history.
- The application's own `overlay` treats JSON `null` as omission when it merges
  explicit CLI values. That is deliberate and distinct from the release's
  `null`-clears-a-vector rule, which does not apply because the application
  declares no append vectors.

Residual work: none. The optional 0.12.0 capabilities remain deferred under
decision D3, and release publication is out of scope.

## Context and orientation

The inspected base revision is `06b76489e784a7544bd2b23ddfb5df949bdaeb76`
(`Chore(deps): bump rust-toolchain (#305)`), equal to `origin/main` on
2026-12-02. The toolchain is `nightly-2026-12-01`; `cargo --version` reports
`1.102.0-nightly (39eba940b 2026-11-27)` and `rustc --version` reports
`1.102.0-nightly (75a3786af 2026-11-30)`. Every workspace package declares Rust
1.89.

OrthoConfig is an application-only dependency. The workspace manifest declares
`ortho_config = "0.11.0"` in `[workspace.dependencies]`, and
`crates/cargo-theorem/Cargo.toml` declares `cargo-orthohelp = "0.11.0"` plus
`ortho_config.workspace = true`. `Cargo.lock` resolves `ortho_config`,
`ortho_config_macros`, `ortho_l10n`, and `cargo-orthohelp` at 0.11.0. No other
workspace crate depends on OrthoConfig, and no fixture crate or tool vendored a
second copy.

The application boundary lives in `crates/cargo-theorem/src/`:

- `cli.rs` defines the Cargo wrapper, `TheoremArgs`, the `Commands` enum, and
  `ContextArgs`; it parses with OrthoConfig's localized parser and dispatches
  the selected command.
- `config/mod.rs` defines `GlobalOptions` loading, `ResolvedSettings`
  validation, the `SelectedSubcommandMerge` adapter, and the injected
  `process_sources` bundle.
- `config/global_options.rs` is the sole `OrthoConfig` derive in the crate. It
  configures `THEOREMC_` prefixes, discovery paths, scoped automatic discovery,
  profiles, and the `cmds` namespace map.
- `error.rs` maps OrthoConfig load/merge failures to exit class 3 and output
  failures to exit class 10.
- `agent_context.rs` builds the compact agent context from generated command
  metadata through `cargo_orthohelp::agent_context::bridge_ir_to_agent_context`.
- `cli_diagnostics.rs` renders human and JSON diagnostics for the process
  boundary.

Unit tests live beside the code (`config_tests.rs`, `cli_tests.rs`,
`cli_tests/runner.rs`, `error.rs` tests). End-to-end tests live in
`crates/cargo-theorem/tests/entry_points.rs` and its `entry_points/` modules;
they clear the child environment and run the real binary directly and through
Cargo. The suite uses `rstest`, `rstest-bdd`, `insta`, `proptest`, `trybuild`,
and `cargo-nextest`.

The canonical gates are `make check-fmt`, `make markdownlint`, `make nixie`,
`make spelling`, `make check-adr-rfc-names`, `make test-workflow-contracts`,
`make lint`, `make test`, `make msrv`, and `make check-agent-native`. The
baseline gate inventory recorded in `Artefacts and notes` distinguishes
pre-existing failures and skips from migration regressions.

The budget survey used the completed
`docs/execplans/4-1-2-adopt-ortho-config-v0-10-0-for-the-cargo-theorem-cli.md`
as historical evidence. That plan repeatedly grew because imported guides,
redirect pages, and review-driven test repairs were not in its first estimate;
its final record also shows that shared compiler-admission contention, not a
defect, dominated gate duration. This plan therefore budgets the imported
documents explicitly, budgets their redirects and provenance, and treats
compile-queue delays as normal. No other comparable dependency-migration plan
exists in this repository.

## Conformance basis

- Issue #306, "Migrate from ortho_config v0.11.0 to v0.12.0", inspected
  2026-12-02. Closed issues #117 and #200 supplied the earlier adoption
  criteria; #200 closed when the v0.10.0 application spine merged.
- Upstream release: annotated tag `v0.12.0`, tag object
  `33317381aeab22b4639aa1733658b1c23e2baa2a`, peeled commit
  `00d273c3bf3fa0b8009195c67be354df907c4a41` in `leynos/ortho-config`.
- Imported documents: `docs/users-guide.md` SHA-256
  `cf9bfb6f8d1b51a6153cca43d1c3b11d1ce9078a62e1163e7d889772bd5e7eaf` and
  `docs/v0-12-0-migration-guide.md` SHA-256
  `1df1d8a62835f0208af65ea88121fb4c6a8a2c174bfe1e8a679077a9d77447e1`.
- Accepted decisions: ADR-0009 (application-only configuration boundary,
  precedence, profiles, localization), amended by ADR-0016 (this migration);
  ADR-0010 (Rust 1.89 workspace floor); ADR-0002 (library-first localization).
- Governing instructions: `AGENTS.md`, `docs/documentation-style-guide.md`,
  `docs/developers-guide.md`, and `docs/repository-layout.md`.

Traced requirements and gaps:

```plaintext
REQ-VERSION -> EP-M2 -> Cargo.toml + Cargo.lock resolve 0.12.0
REQ-DOCS -> EP-M1 -> imported hashes and provenance record
REQ-CONTRACT -> EP-M2 -> unchanged CLI tests, agent-context comparison
REQ-SELECTOR -> EP-M2 -> invalid_explicit_selector_fails_* tests
REQ-ENV -> EP-M2 -> nested_environment_siblings/conflict tests
REQ-EXTENDS -> EP-M2 -> extends_chain_beyond_the_limit_is_rejected
REQ-BRIDGE -> EP-M2 -> ApplicationError::AgentContext exit-class test
REQ-GATES -> EP-M3 -> baseline versus migrated gate inventory
```

### Migration-guide applicability

Each section of the imported v0.12.0 migration guide is dispositioned below.
"Applies" means repository code or tests exercise the changed behaviour; "No"
records why the section is inert for this application.

| Guide section                          | Applies       | Disposition and evidence                                                                                                                                                                                                                                                                                                                                                                                              |
| -------------------------------------- | ------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Update dependencies                    | Yes           | The workspace and application manifests require 0.12.0, the lockfile was updated with targeted Cargo updates only, and the default `serde_json` and `toml` features are unchanged. The installed `cargo-orthohelp` is 0.12.0 for the agent-native gate.                                                                                                                                                               |
| Check nested environment keys          | Yes           | `THEOREMC_CMDS__CONTEXT__LEVEL` and `THEOREMC_CMDS__RUN__LEVEL` merge as siblings under `cmds`; a scalar `THEOREMC_CMDS` with a child key reports a conflict. Both are covered in `config_migration_tests.rs`.                                                                                                                                                                                                        |
| Review CLI and key precedence          | Yes           | An explicit `--color auto` equal to the configured default now wins over the file value, covered by a regression. The application keeps `Option` CLI fields so omission still defers to lower layers. It has no Serde aliases, renamed root fields, or append vectors; its own overlay deliberately treats JSON `null` as omission when merging CLI values, unchanged.                                                |
| Handle missing required values         | No            | The application never matches `OrthoError::MissingRequiredValues` or asserts its message; it formats `OrthoError` generically. `ContextArgs::json` is a required Clap flag, not a derived-loader requirement. `NoOpLocalizer` supplies Clap diagnostics, so the localized fallback change is inert.                                                                                                                   |
| Update subcommand bounds               | No            | The application calls no typed `load_and_merge_subcommand_for*` helper and no `SubcmdConfigMerge` method; it implements `SelectedSubcommandMerge` itself. `ContextArgs` derives `OrthoConfig`, so it already provides `RequiredConfigSchema`.                                                                                                                                                                         |
| Check explicit configuration selectors | Yes           | A supplied non-empty explicit selector fails closed despite a valid automatic candidate. The unit test uses a valid project file with a missing `THEOREMC_CONFIG_PATH`; the executable test asserts exit 3, empty stdout, and the configuration class.                                                                                                                                                                |
| Review Windows path shapes             | Not exercised | The repository has no Windows CI target, and the migration is exercised only on Linux. This is an evidential limitation, not a claim that the application is unsupported on Windows. The application pins no working directory and supplies no Windows path shapes; its injected `MapEnv` sources use the ambient current directory, and no Windows path assertions exist. Upstream tests cover the anchoring change. |
| Check very deep `extends` chains       | Yes           | A 65-file chain is rejected with the documented `maximum depth of 64 files` message. No maintained configuration chain approaches the limit.                                                                                                                                                                                                                                                                          |
| Correct nested `cli(...)` keys         | No            | The application declares no nested `cli(...)` attributes; every option uses a plain `#[arg(...)]`.                                                                                                                                                                                                                                                                                                                    |
| Common errors: `ExtendsDepthExceeded`  | Yes           | The 65-file regression asserts the documented message prefix, so the error contract is checked as well as the limit.                                                                                                                                                                                                                                                                                                  |
| Update metadata construction           | No            | The application consumes derive-produced `DocMetadata` through `OrthoConfigDocs` and never builds `DocMetadata`, `FieldMetadata`, `ProfilesDeclaration`, or `AgentCommand` literals, so the added optional fields need no population.                                                                                                                                                                                 |
| Update roff helper calls               | No            | The application calls no roff escaping helper directly.                                                                                                                                                                                                                                                                                                                                                               |
| Review generated documentation         | Yes           | The agent-context document is regenerated and byte-identical to the 0.11.0 baseline; documentation IR stays at 2.0 and agent context at 1. The application ships no man-page snapshots, root-type metadata, localized summaries, or Fluent catalogues.                                                                                                                                                                |
| Adopt new capabilities                 | No            | Optional per-field environment parsers, structured-output declaration, profile-field redaction, skill-manifest validation, the Cargo subcommand template guidance, and Fluent isolation control are not adopted. Declaring `output` would alter the agent-context document the issue requires preserving; the application has no custom parsers or Fluent. Recorded as decision D3.                                   |

## Verification plan

### Abstract model

The application loads one global settings value from an ordered stack:
application defaults, discovered files, the selected profile, `THEOREMC_*`
environment values, and explicit command-line values. A selected subcommand
then overlays only its `cmds.<command>` object. The generated agent context is
a pure function of the declared command metadata and the selected package name.
The verification model treats the locked OrthoConfig 0.12.0 loader as an
external oracle whose documented contract is an axiom; repository-owned
behaviour is the composition of that loader with the application's derive,
adapter, validation, and error mapping.

### Invariants and lemmas

- `INV-PRECEDENCE`: for every setting, a value supplied by a higher layer wins
  over a lower layer, and absence in the highest layer does not create a value.
  `L-CLI-DEFAULT`: an explicit CLI value equal to the built-in default still
  counts as supplied and wins.
- `INV-SELECTOR`: a supplied non-empty explicit selector either loads exactly
  the named file or fails; it never falls back to an automatic candidate.
- `INV-ENV-SIBLINGS`: two nested environment variables with a shared parent
  coexist in the merged namespace, and a scalar parent overlapping an object
  child is rejected.
- `INV-EXTENDS`: an `extends` chain of at most 64 files loads; a longer chain
  fails with the depth diagnostic before reading the file that would exceed the
  bound.
- `INV-CONTEXT`: `context --json` emits a schema-version-1 agent-context
  document whose command paths are exactly `cargo-theorem`,
  `cargo-theorem theorem`, and `cargo-theorem theorem context`, and whose
  normalized form is unchanged from the baseline apart from documented additive
  optional fields.
- `INV-EXIT`: configuration failures exit 3 with a configuration diagnostic;
  bridge, serialization, and output failures exit 10 with an internal
  diagnostic.
- `INV-BOUNDARY`: no reusable library crate gains an OrthoConfig dependency.

### Axioms (trusted, not verified here)

- `AXIOM-UPSTREAM`: the published 0.12.0 crates implement the behaviour stated
  in the imported users' guide and migration guide. Evidence: the documents are
  imported from the release commit and the crates are the published artefacts.
- `AXIOM-CARGO`: the resolver selects versions compatible with the declared
  Rust 1.89 floor under `resolver = "3"`.
- `AXIOM-COMPILER`: the pinned nightly and the stable 1.89 toolchain accept the
  workspace sources and locked dependencies.

No repository-owned interface depends on an unverified third-party internal;
tests exercise the real locked loader rather than a fake.

### Methods per obligation

- Obligation `INV-PRECEDENCE` / `L-CLI-DEFAULT`.
  Method: named and parameterized `rstest` cases with injected `MapEnv` and
  temporary files. Rationale: the finite precedence table is exactly
  enumerable. Domain: defaults, file, profile, environment, explicit CLI,
  including a CLI value equal to the built-in default. Artefact:
  `crates/cargo-theorem/src/config_tests.rs` and the migration test module.
  Evidence: `cargo nextest run -p cargo-theorem --lib` passes; the explicit
  equals-default case fails if CLI presence is inferred by value comparison.
  Non-vacuity: the case supplies conflicting file and CLI values and asserts
  the CLI value; the lower layer is present and different.
- Obligation `INV-SELECTOR`.
  Method: named unit test with an injected working directory containing a valid
  `theoremc.toml`, plus a child-process test through the real binary.
  Rationale: discovery is an integration boundary; both the library seam and
  the executable must be covered. Domain: missing explicit selector with valid
  automatic candidate; malformed explicit file. Artefact: migration test module
  and `crates/cargo-theorem/tests/entry_points.rs`. Evidence: each test fails
  against a loader that falls back after a failed selector and passes with
  0.12.0. Non-vacuity: the automatic candidate is asserted to be loadable in
  the same fixture before the selector is added.
- Obligation `INV-ENV-SIBLINGS`.
  Method: named tests with `MapEnv`. Rationale: the sibling merge and the
  scalar/object conflict are two finite cases. Domain: two sibling leaves under
  `cmds`; scalar parent plus object child. Artefact: migration test module.
  Evidence: sibling test reports both values; conflict test reports a
  diagnostic containing `conflicts`. Non-vacuity: each sibling asserts its own
  distinct value; removing either variable changes an assertion.
- Obligation `INV-EXTENDS`.
  Method: generated chains across the limit plus fixed boundary cases.
  Rationale: the boundary is exact and cheap to construct. Domain: chains of 1
  to 64 files that load and 65 to 80 files that fail; a fixed 64-file chain
  loads, a 65-file chain fails, and a 65th file that is unparsable proves the
  depth check wins before that file is parsed; the checksum-matched upstream
  0.12.0 loader checks the limit before reading, so the file is not read
  either. Artefact: migration test module. Evidence: the proptest cases, the
  named boundary tests, and the upstream loader inspection. Non-vacuity: the
  same helper builds loadable chains, the failing chains are longer than the
  documented limit, and the malformed-file case would report a parse error if
  the loader parsed it first.
- Obligation `INV-CONTEXT`.
  Method: semantic agent-context assertions already in the unit and end-to-end
  suites, plus a baseline-versus-migrated normalized JSON comparison.
  Rationale: byte for byte equality is not required by the schema contract, but
  every semantic assertion and the comparison are. Domain: the real command
  surface. Artefact: `agent_context.rs` tests, `entry_points/agent_context.rs`,
  and the captured documents. Evidence: command paths match and the normalized
  diff is empty or contains only documented additive optional members.
  Non-vacuity: the comparison is against the baseline binary captured before
  the dependency change, not against the migrated binary itself.
- Obligation `INV-EXIT`.
  Method: unit assertion on `ApplicationError::exit_code` plus existing
  process-boundary tests. Rationale: one mapping table and one new variant.
  Domain: configuration, agent-context, serialization, and output failures.
  Artefact: `error.rs` tests and `cli_tests/runner.rs`. Evidence: exit codes 3
  and 10 as asserted. Non-vacuity: the new variant carries a real
  `OrthoError::Validation`; a mapping that returned 3 would fail.
- Obligation `INV-BOUNDARY`.
  Method: manifest inspection in the dependency review. Rationale: compiler
  enforcement plus a targeted grep is proportionate. Domain: workspace
  manifests. Artefact: `cargo tree -i ortho_config` output in the pull request.
  Evidence: only `cargo-theorem` (and `cargo-orthohelp`) appear. Non-vacuity:
  the tree query would list any other reverse dependency.

### Formal verification decision

No model checking or deductive proof is warranted. The change composes
third-party loader behaviour with a small application adapter; the finite
precedence and diagnostic cases are covered by examples, and the only
repository-owned algebra is an error-to-exit-class mapping. Recording that
conclusion here satisfies the obligation without acquiring artificial proof
work.

### Suggested BDD features

Not proposed. The existing BDD suites cover theorem-file and workspace
behaviour; the configuration migration is exercised by `rstest` tables and
process-boundary examples whose inputs and outputs are simpler to read as Rust
tests. Adding a feature file would duplicate those cases without changing the
acceptance evidence.

## Plan of work

Work proceeds in four coherent plateaus. `EP-M1` imports the release
documentation and proves the documentation-only gates. `EP-M2` aligns the
dependency graph, adapts the code, and adds the migration regressions. `EP-M3`
updates the live guides, records ADR-0016, and pins the CI tool. `EP-M4` runs
the final gates, obtains CodeRabbit review, pushes, opens the draft pull
request, and merges at equilibrium.

### `EP-M1` documentation import

Copy the two pinned documents into the established destinations, verify their
SHA-256 values, add the missing relative-link redirects, update the existing
redirects to the pinned commit, and add the v0.12.0 provenance record. Update
`docs/contents.md` and `docs/repository-layout.md` for the new documents and
this ExecPlan. Run the documentation gates.

### `EP-M2` dependency and code migration

Change the two manifest declarations, update the lockfile with targeted
`cargo update --precise 0.12.0` calls, and verify the resolved reverse
dependency trees. Simplify `agent_context.rs` to pass the shared documentation
IR directly to the now-fallible bridge, add the `AgentContext` application
error, and update the diagnostic mapping. Add the migration test module and the
subprocess selector test. Run the focused tests, then the full gate set.

### `EP-M3` documentation and delivery closure

Update `docs/developers-guide.md`, `docs/cargo-theorem-cli-users-guide.md`, and
`docs/cargo-theorem-cli-design.md` to the 0.12.0 behaviour. Add ADR-0016 and
amend ADR-0009's status. Update `docs/contents.md` and
`docs/repository-layout.md` for the ADR. Bump the `cargo-orthohelp` version in
`.github/workflows/ci.yml`. Run the documentation gates and
`make check-agent-native` with the 0.12.0 binary.

### `EP-M4` review and delivery

Run the complete deterministic gate sequence sequentially, obtain
`coderabbit review --agent` for each milestone diff, resolve findings, push
over SSH, open the draft pull request, and shepherd it through hosted checks
and review to equilibrium before merging.

## Milestones and plateaus

- `EP-M1` and end state: the repository contains the pinned release documents,
  redirects, provenance, and this plan, and the documentation gates pass.
  Requirements and gaps: `REQ-DOCS`. Acceptance evidence: SHA-256 matches and
  `make check-fmt`, `make markdownlint`, `make nixie`, `make spelling`, and
  `make check-adr-rfc-names` pass. Conformance check: imported bytes unchanged;
  redirects point at the pinned commit; no source or manifest change. Recovery:
  restore from Git and re-copy the pinned files. Remaining gaps: dependency and
  code migration. Compatibility: none required.
- `EP-M2` and end state: the locked graph is 0.12.0, the application compiles,
  and the migration regressions pass while the existing contract tests still
  pass. Requirements and gaps: `REQ-VERSION`, `REQ-CONTRACT`, `REQ-SELECTOR`,
  `REQ-ENV`, `REQ-EXTENDS`, `REQ-BRIDGE`. Acceptance evidence: focused tests
  and the full sequential gates. Conformance check: application-only dependency
  boundary intact; no public API beyond the error variant; no schema-version
  change. Recovery: revert the manifest and lockfile commit and reapply the
  code change. Remaining gaps: live documentation and CI pin. Compatibility:
  the agent-context wire schema stays at version 1 and additive optional
  members are documented.
- `EP-M3` and end state: live guides, ADR, provenance, and CI all describe and
  install 0.12.0, and the documentation plus policy gates pass. Requirements
  and gaps: `REQ-GATES`, `REQ-DOCS`. Acceptance evidence: gates and the policy
  check. Conformance check: ADR-0009's original decision preserved; ADR-0016
  records the migration; no stale 0.10.0/0.11.0 claim remains in a live guide
  except deliberate history. Recovery: revert the documentation commit.
  Remaining gaps: review and merge.
- `EP-M4` and end state: the draft pull request exists with evidence, reviews
  are clear, hosted checks pass, and the pull request merges. Requirements and
  gaps: all. Acceptance evidence: PR checks and merge commit. Conformance
  check: no release publication. Recovery: leave the PR open and report the
  blocking check. Remaining gaps: none.

## Concrete steps

Run every command from the repository checkout root.

Documentation import:

```plaintext
upstream=$(mktemp -d)
git clone --quiet https://github.com/leynos/ortho-config.git "$upstream"
git -C "$upstream" checkout --quiet \
  00d273c3bf3fa0b8009195c67be354df907c4a41
git -C "$upstream" show \
  00d273c3bf3fa0b8009195c67be354df907c4a41:docs/users-guide.md \
  > docs/ortho-config/users-guide.md
git -C "$upstream" show \
  00d273c3bf3fa0b8009195c67be354df907c4a41:docs/v0-12-0-migration-guide.md \
  > docs/ortho-config/v0-12-0-migration-guide.md
sha256sum docs/ortho-config/users-guide.md \
  docs/ortho-config/v0-12-0-migration-guide.md
```

Dependency update:

```plaintext
cargo update -p ortho_config --precise 0.12.0
cargo update -p cargo-orthohelp --precise 0.12.0
cargo tree -i ortho_config
cargo tree -i cargo-orthohelp
cargo tree -e features -i ortho_config
```

Focused migration tests:

```plaintext
cargo nextest run -p cargo-theorem --lib
cargo nextest run -p cargo-theorem --test entry_points
```

Gate sequence, run sequentially with `tee` and `pipefail`:

```plaintext
make check-fmt
make markdownlint
make nixie
make spelling
make check-adr-rfc-names
make test-workflow-contracts
make lint
make test
make msrv
cargo install cargo-orthohelp --version 0.12.0 --locked
make check-agent-native
```

Known baseline skips and failures are recorded in `Artefacts and notes` and are
not counted as migration regressions. A gate that waits in the shared compile
queue is left to queue; `build-limits-status` is used to confirm health rather
than to work around admission.

## Validation and acceptance

Acceptance is behavioural:

- `cargo theorem context --json` exits 0, writes no stderr, and emits a JSON
  document whose command paths are exactly the Cargo wrapper, `theorem`, and
  `context`; the normalized document matches the baseline unless a documented
  additive optional member appears.
- `cargo theorem --config <missing> context --json` exits 3 even when a valid
  `theoremc.toml` exists in the working directory, writes no stdout, and emits
  a configuration diagnostic.
- A file setting `color = "never"` with an explicit `--color auto` resolves to
  `auto`, proving an explicit value equal to the built-in default wins.
- Sibling `THEOREMC_CMDS__CONTEXT__LEVEL` and `THEOREMC_CMDS__RUN__LEVEL`
  values both survive; setting `THEOREMC_CMDS` as a scalar alongside a child
  key fails with a conflict diagnostic.
- A 65-file `extends` chain fails with `maximum depth of 64 files`.
- `ApplicationError::AgentContext` maps to exit class 10.
- `make check-fmt`, `make markdownlint`, `make nixie`, `make spelling`,
  `make check-adr-rfc-names`, `make test-workflow-contracts`, `make lint`,
  `make test`, `make msrv`, and `make check-agent-native` pass on the migrated
  tree, apart from documented baseline skips.
- `cargo tree -i ortho_config` lists only `cargo-theorem` and
  `cargo-orthohelp`; reusable libraries remain configuration-free.

Quality criteria:

- Tests: every existing and new test passes; new tests fail for the intended
  reason against the prior behaviour.
- Verification: every `INV-*` obligation has its stated evidence.
- Lint and typecheck: Clippy, rustdoc, Whitaker, and the Rust 1.89 check pass.
- Security: no secret values enter configuration diagnostics or generated
  output; the migration adds no new trust boundary.
- Performance: no benchmark applies; the change removes one serialization
  round trip from agent-context generation.

## Idempotence and recovery

The documentation copy is idempotent and hash-verified.
`cargo update --precise` is idempotent at 0.12.0. Gates may be re-run at any
time; they do not modify tracked sources. If a gate fails, read the cited log
rather than re-running first. If the lockfile update selects an incompatible
transitive version, re-run the targeted update and inspect `cargo tree`; do not
hand-edit `Cargo.lock`. If a milestone is abandoned, revert its commits with
`git revert` or reset the branch to the remote head and reapply from this plan.

## Artefacts and notes

Baseline evidence captured before any change:

```plaintext
Base revision: 06b76489e784a7544bd2b23ddfb5df949bdaeb76
cargo: 1.102.0-nightly (39eba940b 2026-11-27)
rustc: 1.102.0-nightly (75a3786af 2026-11-30)
toolchain: nightly-2026-12-01-x86_64-unknown-linux-gnu
cargo-orthohelp installed: 0.10.0
```

Baseline gate inventory captured on the unmodified tree:

```plaintext
make check-fmt              pass: cargo fmt clean; mdtablefix 73 files unchanged
make markdownlint           pass: 73 files, 0 errors
make nixie                  pass: all diagrams validated
make spelling               pass: typos.toml refreshed, no findings
make check-adr-rfc-names    pass: 45 pytest cases; 16 records, 106 links
make test-workflow-contracts pass
make lint                   pass: rustdoc, Clippy, and Whitaker reported no findings
make test                   nextest: `cargo nextest list` reports 1,236 tests
                            across 42 binaries; the union of killed and filtered
                            runs observed 1,235 passing with zero failures, both
                            Kani scenarios passing, and no `#[ignore]` tests.
                            `theoremc-macros::expand compile_errors` passed
                            under `cargo test --test expand` in 932.64s but timed
                            out at its 600s nextest allowance while compiling
                            trybuild fixtures under shared compile-queue
                            contention; doctests: 130 passed, 0 failed, 7
                            ignored in 337s
make msrv                   pass: Rust 1.89 workspace check, 20m55s under load
make check-agent-native     pass: mode deny, 0 warn, 0 deny with the host
                            cargo-orthohelp 0.10.0
```

Baseline agent-context document: 2,985 bytes, SHA-256
`2a3e730cda45af19bd2c172e423244bf31521ca4b564841f5ab315926a03aeca`, captured
from `target/debug/cargo-theorem theorem context --json` in a cleared
environment before any change. The normalized SHA-256 is
`1109ba842a9ed11dc11d198d4c4803f3b9d3f9559ea0d3e7213bb18701620e54`; the
migrated document is compared against it in `EP-M2`.

## Interfaces and dependencies

The only new interface is internal:

```rust
/// Failure while resolving configuration or emitting application output.
pub enum ApplicationError {
    /// Configuration could not be discovered, parsed, or validated.
    Configuration(#[from] Arc<ortho_config::OrthoError>),
    /// Generated command metadata could not be bridged into agent context.
    AgentContext(Arc<ortho_config::OrthoError>),
    /// Generated machine-readable output could not be encoded.
    Serialization(#[from] serde_json::Error),
    /// The selected output stream rejected a write.
    Output(#[from] io::Error),
}
```

`ApplicationError::AgentContext` is constructed at the application boundary in
`crates/cargo-theorem/src/agent_context.rs` and mapped to the internal class in
`crates/cargo-theorem/src/error.rs`. It is exported because the existing enum
is public, but no external consumer is promised; the crate is pre-1.0 and
application-only.

Authorized dependencies: `ortho_config` 0.12.0 (workspace, default features) and
`cargo-orthohelp` 0.12.0 (application package, default features). No new
crate, feature, or runtime dependency is authorized. `cargo-orthohelp` remains
a runtime dependency because `agent_context.rs` calls its library API, and the
`cargo orthohelp` executable remains a CI policy tool installed separately.

## Revision note

- 2026-12-02: Initial draft based on reconnaissance at
  `06b76489e784a7544bd2b23ddfb5df949bdaeb76`, the pinned v0.12.0 documentation,
  and the published crate metadata.
- 2026-12-02: Added the migration-guide applicability record, recorded the
  `EP-M3` gate evidence and outcomes, and noted the CodeRabbit rate-limit retry
  and the local `main` base hazard.
- 2026-12-02: Recorded the completed CodeRabbit review and its dispositions,
  fixed the local redirect fragment targets and the explicit-selector wording,
  and stated the precise Windows applicability boundary.
- 2026-12-02: Recorded the confirmation review, corrected the `cmds.context.*`
  example against the actual command surface, and made the documentation-import
  recovery steps portable.
- 2026-12-02: Closed the assessment follow-ups with property tests, the
  `--config` executable case, the 64-file boundary and the over-limit rejection
  before parsing, and addressed the hosted pre-merge warnings with the n+1
  migration section and current progress. Added the delivery reconciliation,
  the Windows evidential limitation, and the test refactor that clears the
  CodeScene duplication and string-argument findings.
- 2026-12-02: Aligned the plan status and follow-up checklist with the completed
  work and documented the `cargo-orthohelp` 0.12.0 install step for
  `make check-agent-native` in the developers' guide.
- 2026-12-02: Recorded the exact test recipe passing with only the nextest
  global timeout raised under shared compile-queue contention: 1,249 nextest
  passes, the standalone `expand` test, and 130 doctests.
- 2026-12-02: Recorded the final full-scope review, corrected the review
  coverage claim, the baseline-version wording, and the extends-boundary
  verification record, and fixed the n+1 conflict example with its exact
  diagnostic and recovery steps.
- 2026-12-02: Corrected the extends-boundary evidence to distinguish rejection
  before parsing from the upstream loader's rejection before reading.
