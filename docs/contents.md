# Documentation contents

- [Documentation contents](contents.md) - Index of all documentation files
  in this directory.
- [Repository layout](repository-layout.md) - Guide to root responsibilities,
  workspace-crate boundaries including `theoremc-build`, tests, fixtures, and
  documentation ownership.

## User and contributor guides

- [User's guide](users-guide.md) - Guide for library consumers covering schema
  types, loading API, identifier rules, and value forms.
- [Developer's guide](developers-guide.md) - Maintainer-oriented manual
  covering the build system, internal architecture, contributor workflows, and
  extension points.
- [Documentation style guide](documentation-style-guide.md) - Authoring rules
  for spelling, formatting, Markdown structure, diagrams, and documentation
  consistency.
- [`cargo theorem` user's guide](cargo-theorem-cli-users-guide.md) -
  User guide for the implemented `context` foundation and planned CLI commands,
  covering configuration, installation, project work, backend management,
  execution, reports, JSON output, exit classes, and migration.
- [0.2.0 migration guide](v0-2-0-migration-guide.md) - What the new build
  defaults and `cargo theorem` configuration rules change for an existing
  checkout.
- [Localization style guide](localization-styleguide.md) - Voice, tone,
  register, and writing mechanics for user-facing text in every locale.
- [Localization glossary](localization-glossary.md) - Source terminology,
  localizability notes, and each locale's register and term mappings.
- [Translator's guide](translators-guide.md) - Catalogue layout, message
  keys, the locale registry, and the checks a translation must pass.
- [OrthoConfig v0.12.0 user's guide](ortho-config/users-guide.md) - Imported
  release guide for the configuration APIs used by `cargo-theorem`.
- [OrthoConfig v0.12.0 migration guide](ortho-config/v0-12-0-migration-guide.md)
  - Imported migration notes for the APIs changed in v0.12.0.
- [OrthoConfig v0.10.0 migration guide](ortho-config/v0-10-0-migration-guide.md)
  - Retained migration notes for the APIs added in v0.10.0.

## Architecture and design

- [Theoremc design specification](theoremc-design.md) - End-to-end
  architecture and design rationale for theoremc, including parser, code
  generation, backend, and reporting design.
- [Theorem file format](theorem-file-specification.md) - Schema and
  behavioural specification for `.theorem` documents and their compile-time
  semantics.
- [Name mangling rules](name-mangling-rules.md) - Normative mapping rules for
  theorem action names, generated Kani harness symbols, and external theorem
  identifiers.
- [Theoremc development roadmap](roadmap.md) - Phased implementation roadmap
  with traceable tasks derived from design, schema, mangling, and ADR
  requirements.
- [`cargo theorem` CLI design](cargo-theorem-cli-design.md) - Cargo-native,
  agent-readable entry point for project scaffolding, build integration,
  backend management, theorem execution, reporting, and migration from
  `rust-prover-tools`.

## Decision records

- [Architectural decision record (ADR) 0001: theorem symbol stability and
  non-vacuity
  policy](adrs/adr-0001-theorem-symbol-stability-and-non-vacuity-policy.md)
  - Decision record for injective symbol mangling, explicit reference
    semantics, non-vacuity requirements, and theorem ID migration.
- [Architectural decision record (ADR) 0002: library-first internationalization
  and localization with
  Fluent](adrs/adr-0002-library-first-internationalization-and-localization-with-fluent.md)
  - Decision record for Fluent-based, library-safe localization via injected
    localizers, structured diagnostic codes, and deterministic fallback policy.
- [Architectural decision record (ADR) 0003: architectural boundary
  enforcement for schema
  layers](adrs/adr-0003-architectural-boundary-enforcement-for-schema-layers.md)
  - Decision record for schema layering constraints, module boundary policy,
    and an incremental architecture-enforcement stack.
- [Architectural decision record (ADR) 0004: theorem-side action
  signatures](adrs/adr-0004-theorem-side-action-signatures.md)
  - Decision record for explicit theorem-side action signatures used by typed
    action probes and future argument shaping.
- [Architectural decision record (ADR) 0005: Rust build standard](adrs/adr-0005-adopt-the-rust-build-standard-for-development-builds.md)
  - Decision record for the repository-wide Rust build commands and warning
    policy used during development.
- [Architectural decision record (ADR) 0006: backend-neutral harness planning
  boundary](adrs/adr-0006-backend-neutral-harness-planning-boundary.md)
  - Decision record for the shared harness plan that supports the Kani
    vertical slice and later RFC 0001 law lowering without direct
    schema-to-Kani coupling.
- [Architectural decision record (ADR) 0007: Verus backend preservation
  invariants](adrs/adr-0007-verus-backend-preservation-invariants.md)
  - Decision record for keeping law meaning, primary identity, backend
    bindings, evidence, and Verus mode distinctions separate.
- [Architectural decision record (ADR) 0008: workspace build-support
  boundary](adrs/adr-0008-workspace-build-support-boundary.md)
  - Decision record for the narrow crate boundary around theorem discovery
    and generated-suite writing.
- [Architectural decision record (ADR) 0009: OrthoConfig CLI
  configuration](adrs/adr-0009-orthoconfig-cli-configuration.md)
  - Decision record for the application-only configuration boundary, source
    precedence, and profile support; its mixed-MSRV boundary is superseded by
    ADR-0010.
- [Architectural decision record (ADR) 0010: reusable-library MSRV for
  serde-saphyr 2.0](adrs/adr-0010-reusable-library-msrv-for-serde-saphyr-2-0.md)
  - Decision record for adopting serde-saphyr 2.0.0 and raising every
    workspace package to Rust 1.89.
- [Architectural decision record (ADR) 0011: vertical-slice-first roadmap
  sequencing](adrs/adr-0011-vertical-slice-first-roadmap-sequencing.md)
  - Decision record for making a real Kani proof and counterexample the next
    release gate, before semantic laws or rich reporting.
- [Architectural decision record (ADR) 0012: shared warm target for fixture
  crates](adrs/adr-0012-shared-warm-target-for-fixture-crates.md)
  - Decision record for sharing one warm target between fixture crates, their
    unique package names, the seeded lock and offline builds.
- [Architectural decision record (ADR) 0013: workspace-complete lint
  gate](adrs/adr-0013-workspace-complete-lint-gate.md)
  - Decision record for workspace-scoped rustdoc, Clippy, and Whitaker stages,
    the sequential `make lint` aggregate, and the exclusion-free `dylint.toml`.
- [Architectural decision record (ADR) 0014: workspace and package
  selection](adrs/adr-0014-workspace-and-package-selection.md)
  - Decision record for exact package-spec matching, fail-closed exclusions,
    bounded selection diagnostics, and the `theoremc-runner` command-runner
    crate.
- [Architectural decision record (ADR) 0015: command-runner cleanup
  guarantee](adrs/adr-0015-command-runner-cleanup-guarantee.md)
  - Decision record for the bounded cleanup grace and the distinct cleanup
    failure reported when a child cannot be signalled or reaped.
- [Architectural decision record (ADR) 0016: Adopt OrthoConfig
  v0.12.0](adrs/adr-0016-adopt-orthoconfig-v0-12-0.md)
  - Decision record for the 0.12.0 dependency upgrade, the fallible metadata
    bridge, and deferred optional capabilities.
- [Architectural decision record (ADR) 0017: backend provider contract and
  bookend
  capture](adrs/adr-0017-backend-provider-contract-and-bookend-capture.md)
  - Decision record for the provider traits and descriptor capabilities,
    bookend capture, protected-input binding and request validation, the two
    Verus kernels, and the approved roadmap 4.4.2 supersessions.
- [Architectural decision record (ADR) 0018: Netsuke lint baseline
  alignment](adrs/adr-0018-netsuke-lint-baseline-alignment.md)
  - Decision record for treating the `leynos/netsuke` tables as a minimum,
    recording each divergence, and scoping the generated Kani gate to an
    `allow`.
- [Architectural decision record (ADR) 0019: fetch once, then build fixtures
  frozen](adrs/adr-0019-fetch-once-then-build-fixtures-frozen.md)
  - Decision record for the dedicated fixture Cargo home, the committed
    template locks and `--frozen` fixture builds, amending ADR 0012.
- [Architectural decision record (ADR) 0020: serialize and bound fixture cargo
  commands](adrs/adr-0020-serialize-and-bound-fixture-cargo-commands.md)
  - Decision record for the cross-process fixture lock, the fixture command
    deadline, fixture sources under the shared target, and the amendment to
    ADR-0012.
- [Architectural decision record (ADR) 0021: reserve fixture package suffixes
  atomically](adrs/adr-0021-reserve-fixture-package-suffixes-atomically.md)
  - Decision record for claiming a fixture's package suffix with an atomic
    directory creation, complementing ADR-0020's command lock, and the
    amendment to ADR-0012.
- [Architectural decision record (ADR) 0022: environment seam
  boundaries](adrs/adr-0022-environment-seam-boundaries.md)
  - Decision record for capturing process-environment values once at named
    composition roots, injecting them into pure logic, and forbidding
    in-process mutation and ambient reads through Clippy.
- [Architectural decision record (ADR) 0023: reusable theoremc-build library
  and stable build-script
  boundary](adrs/adr-0023-reusable-theoremc-build-library-and-stable-build-script-boundary.md)
  - Decision record for the reusable build library, its capability-based
    discovery and rendering API, and the stable adopter build-script boundary.

## Requests for comments

- [Request for Comments (RFC) 0001: semantic law templates over composable
  primaries](rfcs/rfc-0001-semantic-law-templates-over-composable-primaries.md)
  - Accepted proposal for schema version 2 structured laws, composable
    primaries, semantic Law IR, and staged Kani lowering.
- [RFCs](rfcs/) - Accepted and proposed requests for comments that define
  substantial language and architecture changes before implementation.

## Reference material

- [Investigation: nested Cargo test
  delays](debugging/debugging-plan-2026-10-20-nested-cargo-timeout.md)
  - Falsification record for the shared-fixture-target and compile-admission
    hypotheses behind the nested-Cargo test delays.
- [Navigating code complexity: a guide for implementers and
  maintainers](complexity-antipatterns-and-refactoring-strategies.md)
  - Practical guide to complexity metrics, anti-patterns, and refactoring
    strategies for long-lived codebases.
- [Reliable testing in Rust via dependency
  injection](reliable-testing-in-rust-via-dependency-injection.md)
  - Patterns for testable Rust design using dependency injection to avoid
    global-state coupling.
- [Localizable Rust libraries with
  Fluent](localizable-rust-libraries-with-fluent.md)
  - Reference material for library-safe localization and Fluent integration.
- [A systematic guide to effective, ergonomic, and "don't repeat yourself"
  (DRY) doctests in Rust](rust-doctest-dry-guide.md)
  - Detailed reference for writing maintainable Rust doctests with minimal
    duplication.
- [Mastering test fixtures in Rust with
  `rstest`](rust-testing-with-rstest-fixtures.md)
  - Comprehensive reference for fixture design, parametrization, and best
    practices with `rstest`.
- [Scripting standards](scripting-standards.md) - Standards for project
  scripts, covering toolchain choices, structure, and operational expectations.
- [OrthoConfig v0.12.0 documentation
  provenance](ortho-config-v0-12-0-provenance.md)
  - Immutable source revision, imported-guide checksums, retained historical
    guides, and local redirects for the guides' unimported relative-link
    targets.
- [OrthoConfig v0.10.0 documentation
  provenance](ortho-config-v0-10-0-provenance.md)
  - Historical source revision and checksums for the v0.10.0 import.

## Execution plans

- [Execution plans](execplans/) - Living plans for roadmap tasks,
  audit findings, and accepted changes.
  - [Task 1.1.1: `TheoremDoc` and subordinate schema
    types](execplans/1-1-1-theorem-doc-and-subordinate-schema-types.md)
    - ExecPlan for strict theorem document deserialization.
  - [Task 1.2.1: Validate required fields and non-empty
    constraints](execplans/1-2-1-validate-required-fields-and-non-empty-constraints.md)
    - ExecPlan for post-deserialization semantic validation rules.
  - [Task 1.2.2: Parse expression fields as
    `syn::Expr`](execplans/1-2-2-parse-assume-prove-and-witness-expressions.md)
    - ExecPlan for expression syntax validation and statement block rejection.
  - [Task 1.2.3: Enforce `Step` and `LetBinding` shape
    rules](execplans/1-2-3-enforce-step-and-let-binding.md)
    - ExecPlan for step and let-binding structural validation.
  - [Task 1.2.4: Enforce non-vacuity
    defaults](execplans/1-2-4-enforce-non-vacuity-defaults.md)
    - ExecPlan for vacuity policy defaults and override validation.
  - [Task 1.3.1: Structured diagnostics for parser
    failures](execplans/1-3-1-structured-diagnostics-for-parser-failures.md)
    - ExecPlan for source-located diagnostics and parser regression fixtures.
  - [Task 2.1.1: Canonical action-name
    validation](execplans/2-1-1-canonical-action-name-validation.md)
    - ExecPlan for dot-separated action-name grammar and keyword validation.
  - [Task 2.1.2: Action mangling](execplans/2-1-2-action-mangling.md)
    - ExecPlan for deterministic canonical action-name mangling.
  - [Task 2.1.3: Reject duplicate action names](execplans/2-1-3-fail-compilation-on-duplicate-action-names.md)
    - ExecPlan for detecting duplicate action names at compile time.
  - [Task 2.2.1: Per-file naming with path mangle and hash12](execplans/2-2-1-per-file-naming-using-path-mangle-and-hash12.md)
    - ExecPlan for deterministic per-file module naming.
  - [Task 2.2.2: Deterministic harness naming](execplans/2-2-2-deterministic-harness-naming.md)
    - ExecPlan for stable generated Kani harness identifiers.
  - [Task 2.3.1: Argument decoding for plain YAML strings](execplans/2-3-1-argument-decoding-for-plain-yaml-strings.md)
    - ExecPlan for argument-decoding semantics.
  - [Task 2.3.2: Optional literal text wrapper](execplans/2-3-2-optional-literal-text-wrapper.md)
    - ExecPlan for explicit literal-wrapper decoding.
  - [Task 2.3.3: Struct literal synthesis from YAML maps](execplans/2-3-3-struct-literal-synthesis-from-yaml-maps.md)
    - ExecPlan for map-backed argument lowering.
  - [Task 3.1.1: Build-script theorem scanning](execplans/3-1-1-build-rs-scanning-of-theorems.md)
    - ExecPlan for theorem discovery in the Cargo build script.
  - [Task 3.1.2: Generate the `OUT_DIR` theorem suite](execplans/3-1-2-generate-out-dir-theorem-suite-rs.md)
    - ExecPlan for generated theorem-suite wiring.
  - [Task 3.2.1: Stable per-file macro expansions](execplans/3-2-1-stable-per-file-module-macro-expansions.md)
    - ExecPlan for per-file `theorem_file!` expansion.
  - [Task 3.2.2: Gate generated Kani harnesses](execplans/3-2-2-gate-generated-kani-harnesses.md)
    - ExecPlan for cfg-gated Kani proof-harness generation.
  - [Task 3.3.1: Emit typed action probes](execplans/3-3-1-emit-typed-action-probes.md)
    - ExecPlan for typed theorem action probes.
  - [Task 3.3.2: Emit referenced-type probes](execplans/3-3-2-referenced-type-probes-for-generated-struct-literal-synthesis.md)
    - ExecPlan for generated struct-literal synthesis type probes.
  - [Task 4.1.2: Adopt OrthoConfig v0.10.0](execplans/4-1-2-adopt-ortho-config-v0-10-0-for-the-cargo-theorem-cli.md)
    - Living plan for the CLI configuration foundation, validation, and draft PR.
  - [Issue 306: Migrate to OrthoConfig
    v0.12.0](execplans/issue-306-migrate-from-ortho-config-v0-11-0-to-v0-12-0.md)
    - Living plan for the configuration dependency migration and validation.
  - [Task 4.2.1: Workspace and package
    resolution](execplans/4-2-1-workspace-and-package-resolution.md)
    - Living plan for `cargo metadata`-backed selection, the bounded command
      runner, and their diagnostics.
  - [Task 5.1.1: Introduce the internal backend-neutral
    `HarnessPlan`](execplans/5-1-1-internal-backend-neutral-harness-plan.md)
    - Living plan for the harness-plan model, its well-formedness contract,
      and its verification strategy.
  - [Resolve the 2026-06-14 codebase
    audit](execplans/codebase-audit-2026-06-14.md)
    - ExecPlan for resolving audit findings across diagnostics, validation,
      tests, documentation, and dependency policy.
  - [Include provenance in action-signature conflict diagnostics](execplans/issue-51-include-provenance-in-macro-action-signature-conflict-diagnostics.md)
    - ExecPlan for adding theorem provenance to signature-conflict errors.
  - [Align the workspace lint baseline with `leynos/netsuke`](execplans/issue-98-align-the-workspace-lint-baseline-with-leynos-netsuke.md)
    - ExecPlan for the baseline comparison, divergences, generated Kani gate,
      and policy contract.
  - [Serialize and warm the fixture cargo builds behind the BDD
    suites](execplans/issue-197-theorem-file-macro-bdd-runs-nine-cold-fixture-builds-in-parallel-under-nextest-and-blocks-the-host.md)
    - ExecPlan for the fixture lock, the command deadline, source placement and
      the nextest contract for issue #197.
  - [Replace ambient process-environment access and mutation with injected
    seams](execplans/issue-101-replace-ambient-process-environment-access-and-mutation-with-injected-seams.md)
    - ExecPlan for the environment composition roots, the injected seams, and
      the Clippy prohibition.
