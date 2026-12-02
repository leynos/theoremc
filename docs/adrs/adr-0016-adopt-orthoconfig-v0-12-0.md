# Architectural decision record (ADR) 0016: Adopt OrthoConfig v0.12.0

## Status

Accepted. Upgrade the `cargo theorem` configuration spine from the published
`ortho_config` 0.11.0 release to the published 0.12.0 release, keep the
application-only dependency boundary, and record the released client's new
failure and merging behaviour. This record amends the version-specific
statements in [ADR-0009](adr-0009-orthoconfig-cli-configuration.md) without
changing its configuration boundary, precedence, profile, or localization
decisions.

## Date

2026-12-02.

## Context and problem statement

ADR-0009 established OrthoConfig as the `cargo-theorem` application's
configuration spine and kept it out of the reusable theorem libraries. The
workspace adopted v0.10.0 under issue #200 and moved to v0.11.0 through
Dependabot pull requests #276 and #277. Issue #306 now requires the published
v0.12.0 release.

The v0.12.0 release is not a drop-in patch update. It changes these observable
behaviours:

- a non-empty explicit configuration selector is required even when an
  automatic candidate loads;
- nested environment siblings deep-merge, and a scalar parent that overlaps an
  object child is a configuration error;
- an explicit command-line value outranks lower layers even when it equals the
  built-in default;
- an `extends` chain is bounded at 64 files; and
- the metadata bridge from OrthoConfig documentation IR to agent context
  returns a fallible result.

The release keeps the Rust 1.89.0 floor and the default `serde_json` plus TOML
features. The application's contract is unchanged: the same commands, flags,
defaults, exit classes, and versioned agent-context schema must remain, and
`context --json` must not start loading implicit configuration.

## Decision metadata

- Deciders: theoremc maintainers
- Technical story: issue #306, migrating the CLI configuration spine to the
  published OrthoConfig 0.12.0 release

## Decision drivers

- Consume a published, reproducible release rather than a Git revision.
- Preserve the configuration, CLI, localization, and generated-output
  contracts.
- Keep OrthoConfig in the application package so reusable libraries remain
  configuration-free.
- Exercise the released loader's changed discovery and environment behaviour
  at the boundary the CLI actually uses.
- Keep the workspace on Rust 1.89 and the existing nightly pin.

## Requirements

### Functional requirements

- Resolve `ortho_config`, `ortho_config_macros`, `ortho_l10n`, and
  `cargo-orthohelp` at 0.12.0 in the maintained lockfile.
- Preserve `cargo theorem context --json` and its command-path contract.
- Preserve configuration exit class 3 and internal output exit class 10.
- Reject an invalid explicit selector even when an automatic project file
  exists.
- Merge sibling nested environment variables and reject scalar/object
  conflicts.
- Bound an `extends` chain at 64 files.

### Technical requirements

- Keep OrthoConfig and cargo-orthohelp out of every reusable library crate.
- Keep default features enabled.
- Handle the now-fallible metadata bridge without exposing `eyre` or changing
  the agent-context schema version.
- Install the matching 0.12.0 cargo-orthohelp binary for the policy gate in CI.

## Options considered

### Option A: remain on 0.11.0

Rejected. Issue #306 requires the published release, and the 0.11.0 graph
retains the selector fallback and nested-environment behaviour the release
corrects.

### Option B: pin a Git revision of the upstream repository

Rejected. The release is published and immutable on crates.io. A Git pin would
weaken reproducibility and bypass the published package's verification.

### Option C: adopt the published 0.12.0 release

Accepted. It satisfies the issue, keeps the declared MSRV, and confines the
code change to the application boundary.

_Table 1: Dependency source options._

## Decision outcome / proposed direction

1. Declare `ortho_config = "0.12.0"` in the workspace and
   `cargo-orthohelp = "0.12.0"` in `crates/cargo-theorem`, with default
   features. Update only the OrthoConfig packages in `Cargo.lock` and verify
   the resolved reverse dependency trees.
2. Keep the application-owned `SelectedSubcommandMerge` adapter. The new
   `RequiredConfigSchema` bound applies to typed subcommand loaders the
   application does not call; `ContextArgs` derives `OrthoConfig`, which
   already supplies that schema.
3. Treat the metadata bridge as fallible. A bridge failure becomes
   `ApplicationError::AgentContext`, holding the `Arc<OrthoError>` the bridge
   returns and mapping to the internal exit class. Configuration loading keeps
   its existing class-3 mapping.
4. Add regression coverage for fail-closed selectors, sibling environment
   merging, scalar/object conflicts, explicit values equal to defaults, and the
   64-file `extends` bound. Exercise the selector failure through the real
   executable as well as the injected library seam.
5. Defer optional 0.12.0 capabilities. Declaring `output` metadata would
   change the generated agent-context document; per-field environment parsers
   and Fluent isolation control have no current use. Each is assessed in the
   migration ExecPlan and can be adopted by a later decision.
6. Install cargo-orthohelp 0.12.0 in CI and update the cache key so a stale
   0.10.0 binary cannot check the wrong schema.
7. Keep Rust 1.89 and `nightly-2026-12-01`. The release declares the same
   floor, so no toolchain change is required.

## Goals and non-goals

- Goals:
  - run the released 0.12.0 loader in the application;
  - preserve every user-visible contract;
  - prove the changed loader semantics with regression tests; and
  - keep the dependency boundary unchanged.
- Non-goals:
  - adopting optional metadata capabilities;
  - changing the agent-context schema version;
  - changing the configuration file format, precedence order, or profile
    rules; and
  - publishing a release.

## Migration plan

1. Import the pinned v0.12.0 release documents and record their provenance.
2. Update the manifests and lockfile, adapt the bridge, and add the
   regressions.
3. Update the live guides, record this ADR, and pin the CI tool.
4. Run the deterministic gates, obtain review, and merge at equilibrium.

## Known risks and limitations

- The generated agent-context document may gain documented additive optional
  members. The migration compares the baseline and migrated documents rather
  than assuming byte equality.
- A bridge failure is not reproducible from the current metadata, so its
  error-class mapping is verified by a unit assertion on a constructed
  `OrthoError` rather than an end-to-end failure.
- Windows path-shape changes are platform-specific and are treated as an
  upstream axiom; repository CI runs on Linux and the application injects Unix
  absolute paths in tests.

## Outstanding decisions

None.

## Architectural rationale

The decision preserves the hexagonal boundary established by ADR-0009.
OrthoConfig remains an application adapter at the composition root; domain and
reusable library crates remain unaware of it. The only new application error
variant classifies a generated-output failure, which keeps the existing
diagnostic taxonomy honest rather than reusing the configuration class for a
different cause.
