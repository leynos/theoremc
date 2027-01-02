# Repository layout

This document maps the current theoremc repository structure and identifies the
owning component for code, tests, and documentation. Architecture rationale
lives in [the design document](theoremc-design.md); contributor workflows live
in the [developer's guide](developers-guide.md).

## Top-level files

**Table:** Repository root responsibilities

| Path                  | Responsibility                                                                        |
| --------------------- | ------------------------------------------------------------------------------------- |
| `Cargo.toml`          | Workspace membership, root package metadata, feature flags, and workspace lint policy |
| `Cargo.lock`          | Locked dependency graph for reproducible workspace builds                             |
| `Makefile`            | Canonical local quality gates and formatting commands                                 |
| `verus/`              | Verus proof roots and the production kernels they mirror                              |
| `tools/verus/`        | Pinned Verus release and archive digests                                              |
| `build.rs`            | Root build-script adapter calling `theoremc-build` to emit cfg and rerun directives   |
| `src/lib.rs`          | Public facade that re-exports `theoremc-core` and `theoremc-macros` APIs              |
| `src/arg_lowering.rs` | Test-gated prototype for future argument-expression lowering                          |

## Workspace crates

**Table:** Workspace crate responsibilities

| Path                      | Responsibility                                                                                                                                                                   |
| ------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `crates/cargo-theorem/`   | Cargo CLI entry point, application configuration, command metadata, workspace and package selection, application diagnostics, and the Fluent message catalogues under `locales/` |
| `crates/theoremc-runner/` | Bounded command execution and the backend-provider contract: `CommandRunner`, `CommandRequest`, bookend capture, protected inputs, and the provider traits                       |
| `crates/theoremc-build/`  | Reusable capability-based theorem discovery, suite generation, Cargo directives, and build-script adapter                                                                        |
| `crates/theoremc-core/`   | Schema loading, validation, diagnostics, name mangling, collision checks, theorem-file IO, and the internal `harness_plan` model                                                 |
| `crates/theoremc-macros/` | `theorem_file!` proc-macro expansion, generated Kani harnesses, and typed action probes                                                                                          |
| `crates/test-helpers/`    | Shared test support crate for integration tests that need reusable helpers                                                                                                       |

The root `theoremc` package remains the consumer-facing library facade and
re-exports `theoremc::build::emit_suite_from_env_or_exit` for adopter build
scripts. Its own `build.rs` calls the same function from the `theoremc-build`
package. That crate owns capability-based discovery, suite rendering and
writing, Cargo directives, and the environment adapter. Callers of
`PreparedSuite::write_to` own the output directory exclusively for the call;
the writer replaces only `theorem_suite.rs` and its reserved temporary sibling.
The `cargo-theorem` package owns the CLI and is the only package that depends
on OrthoConfig. The root package should not duplicate core schema or macro
expansion logic owned by workspace crates.

## Tests and fixtures

**Table:** Test layout

| Path                            | Responsibility                                                                                                  |
| ------------------------------- | --------------------------------------------------------------------------------------------------------------- |
| `tests/*.rs`                    | Integration and behaviour-driven development (BDD) test entrypoints                                             |
| `tests/features/*.feature`      | `rstest-bdd` feature specifications                                                                             |
| `tests/fixtures/*.theorem`      | Valid and invalid theorem documents used by schema and macro tests                                              |
| `tests/common/`                 | Shared integration-test support for fixture crates, schema loading, and assertions                              |
| `crates/theoremc-runner/tests/` | Runner-contract suite, backend-provider BDD feature, no-global-state fitness test, and real-child capture tests |
| `crates/*/src/*_tests.rs`       | Unit tests colocated with the crate that owns the implementation                                                |
| `crates/theoremc-macros/tests/` | Proc-macro compile-pass and compile-fail fixtures                                                               |

## Documentation

**Table:** Documentation entrypoints

| Path                                                                           | Responsibility                                                           |
| ------------------------------------------------------------------------------ | ------------------------------------------------------------------------ |
| `docs/contents.md`                                                             | Index of repository documentation                                        |
| `docs/users-guide.md`                                                          | User-facing API and theorem-file behaviour guide                         |
| `docs/developers-guide.md`                                                     | Maintainer workflows, quality gates, and internal conventions            |
| `docs/theorem-file-specification.md`                                           | Normative `.theorem` schema and semantics reference                      |
| `docs/theoremc-design.md`                                                      | Architecture, design rationale, and current versus planned system shape  |
| `docs/cargo-theorem-cli-design.md`                                             | `cargo theorem` CLI contract, boundaries, and implementation sequence    |
| `docs/cargo-theorem-cli-users-guide.md`                                        | User guide for the implemented `context` foundation and planned commands |
| `docs/translators-guide.md`                                                    | Catalogue layout, message keys, locale registry, and translation checks  |
| `docs/localization-styleguide.md`                                              | Voice, tone, register, and writing mechanics for localized text          |
| `docs/localization-glossary.md`                                                | Source terminology and per-locale register and term mappings             |
| `docs/adrs/adr-0009-orthoconfig-cli-configuration.md`                          | Application-only OrthoConfig configuration boundary                      |
| `docs/adrs/adr-0010-reusable-library-msrv-for-serde-saphyr-2-0.md`             | Workspace-wide Rust 1.89 MSRV decision for serde-saphyr 2.0              |
| `docs/adrs/adr-0016-adopt-orthoconfig-v0-12-0.md`                              | OrthoConfig v0.12.0 migration decision                                   |
| `docs/adrs/adr-0022-environment-seam-boundaries.md`                            | Environment composition roots, injected seams, and the Clippy ban        |
| `docs/ortho-config/`                                                           | Imported OrthoConfig guides and local redirects to pinned upstream docs  |
| `docs/ortho-config/users-guide.md`                                             | Imported OrthoConfig v0.12.0 users' guide                                |
| `docs/ortho-config/v0-12-0-migration-guide.md`                                 | Imported v0.12.0 migration reference                                     |
| `docs/ortho-config/v0-10-0-migration-guide.md`                                 | Retained v0.10.0 migration reference                                     |
| `docs/ortho-config-v0-12-0-provenance.md`                                      | Immutable source commit, checksums, and retained-guide record            |
| `docs/ortho-config-v0-10-0-provenance.md`                                      | Historical v0.10.0 source commit and imported-file checksums             |
| `docs/ortho-config/adrs/`                                                      | Redirect to the pinned OrthoConfig external-subcommand ADR               |
| `docs/examples/hello_world/`                                                   | Redirect to the pinned OrthoConfig Hello World example                   |
| `docs/ortho_l10n/`                                                             | Redirect to the pinned OrthoConfig localization crate README             |
| `docs/execplans/4-1-2-adopt-ortho-config-v0-10-0-for-the-cargo-theorem-cli.md` | Living implementation and validation plan                                |
| `docs/execplans/issue-306-migrate-from-ortho-config-v0-11-0-to-v0-12-0.md`     | Living plan for the v0.12.0 dependency migration                         |
| `docs/adrs/`                                                                   | Architecture Decision Records (ADRs)                                     |
| `docs/rfcs/`                                                                   | Language and architecture Requests for Comments (RFCs)                   |
| `docs/execplans/`                                                              | Living implementation plans and milestone records                        |

An RFC defines a substantial proposed or accepted language and architecture
change. An ADR records the decision and constraints that govern implementation.
An ExecPlan translates accepted decisions into executable milestones.

Update this file and `docs/contents.md` when a directory gains a new durable
responsibility or when documentation moves.
