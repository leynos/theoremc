# Developer's guide

**Status:** living document **Audience:** maintainers and contributors to the
theoremc crate

## Problem statement

This guide exists to help contributors understand theoremc's internal
architecture and maintain its design constraints. The crate follows layered
boundaries and capability-oriented patterns to keep test generation predictable
and maintainable. Without clear architectural guidance, incremental changes can
erode these boundaries and make the codebase harder to reason about.

## Key architecture decision records (ADRs)

- [ADR-0001: Theorem symbol stability and non-vacuity
  policy](adrs/adr-0001-theorem-symbol-stability-and-non-vacuity-policy.md) —
  governs theorem naming and vacuity defaults
- [ADR-0002: Library-first internationalization and localization with
  Fluent](
  adrs/adr-0002-library-first-internationalization-and-localization-with-fluent.md
  ) — establishes internationalization (i18n) strategy
- [ADR-0003: Architectural boundary enforcement](
  adrs/adr-0003-architectural-boundary-enforcement-for-schema-layers.md) —
  enforces layered schema boundaries and anti-corruption constraints
- [ADR-0008: Workspace build-support
  boundary](adrs/adr-0008-workspace-build-support-boundary.md) — assigns
  discovery and generated-suite writing to the internal build-support crate

## Scope

This guide covers the build system, internal architecture, contributor
workflows, and extension points for the theoremc crate. For user-facing
behaviour and public API documentation, see the [user's guide](users-guide.md).
For high-level design rationale, see the
[design specification](theoremc-design.md). For file and directory ownership,
see the [repository layout](repository-layout.md). Normative references listed
in the design specification take precedence if wording diverges.

## 1. Build system overview

### 1.1 Build dependencies

The root-level `build.rs` script runs during `cargo build`. Its only direct
build dependency is the workspace-internal `theoremc-build-support` crate,
declared under `[build-dependencies]` in the root `Cargo.toml`:

**Table:** Build dependencies

| Crate                    | Purpose                                               |
| ------------------------ | ----------------------------------------------------- |
| `theoremc-build-support` | Discovery, suite generation, and Cargo rerun metadata |

The support crate owns its build implementation dependencies: `camino`,
`cap-std`, and `thiserror` are in its `[dependencies]`; `rstest` and `tempfile`
are test-only `[dev-dependencies]`. Some of these crates also appear in the
root package's `[dev-dependencies]` for root tests; that does not make them
direct dependencies of `build.rs`. Cargo compiles the support crate and its
normal dependencies for the host toolchain, not the target.

### 1.2 Build script entrypoint (`build.rs`)

The minimal build-script entrypoint calls
`theoremc_build_support::BuildScriptContext::from_cargo_env()` and then
`theoremc_build_support::prepare_build_script(&context)`. The context holds the
two paths Cargo supplies; capturing them first is what keeps the rest of the
crate free of environment reads, as
[ADR-0022](adrs/adr-0022-environment-seam-boundaries.md) requires. Preparation
then:

1. delegates to `theoremc_build_support::discover_theorem_inputs()` with the
   context's manifest directory,
2. writes `<out_dir>/theorem_suite.rs` via
   `theoremc_build_support::write_theorem_suite()`, containing
   `theorem_file!("path/to/file.theorem");` invocations for each discovered
   theorem,
3. returns `BuildScriptOutput` with theorem presence and ordered rerun paths.

`from_cargo_env` is the crate's single process-environment read. It reads
`CARGO_MANIFEST_DIR` before `OUT_DIR` and stops at the first failure, so an
error names the variable that actually failed. Tests build a context from
temporary directories with `BuildScriptContext::new`, or through the private
`from_lookup` with a stub reader; none of them changes the process environment.

The root `build.rs` adapter registers the theorem cfg with
`cargo::rustc-check-cfg`, emits `cargo::rustc-cfg=theoremc_has_theorems` when
the support output contains theorems, and prints `cargo::rerun-if-changed=`
lines from the returned paths.

Discovery and suite generation belong to the workspace-internal
`theoremc-build-support` crate. `build.rs` uses this crate as a build
dependency, and direct unit tests live with it. Root behavioural tests name it
by path from their generated fixture manifests and do not copy it, so they
exercise the same Cargo crate boundary as the production build script and the
shared fixture target compiles the crate once (see
[ADR-0020](adrs/adr-0020-serialize-and-bound-fixture-cargo-commands.md)). Do
not share build-support source via `#[path]`: build support may move internally
without coupling the build script, the root library, and tests to file
placement.

### 1.3 Build-support discovery module (`crates/theoremc-build-support/src/discovery.rs`)

The `BuildDiscovery` struct returned by `discover_theorem_inputs()` carries two
ordered vectors:

- `theorem_files` — crate-relative `.theorem` file paths, sorted
  lexicographically and normalized to forward slashes.
- `watched_directories` — directories emitted as
  `cargo::rerun-if-changed` targets, including the root `theorems` directory
  and any nested subdirectories containing theorem files.

The build-support crate exposes this API only for workspace build integration.
It is not re-exported from the public `theoremc` library surface, so downstream
consumers must not depend on it.

#### Error handling

`BuildDiscoveryError` is a workspace-internal, `thiserror`-derived error enum
with two variants:

- `Io` — wraps a `std::io::Error` together with a human-readable
  operation label and the path that failed.
- `TheoremRootNotDirectory` — the `theorems` path exists but is not a
  directory.

An absent `theorems/` directory is not an error; it returns a root-only watch
set so Cargo can detect when the directory is created later.

#### Suite generation (Task 3.1.2)

Task 3.1.1 (see
[`execplans/3-1-1-build-rs-scanning-of-theorems.md`](execplans/3-1-1-build-rs-scanning-of-theorems.md))
introduced discovery and Cargo invalidation; Task 3.1.2 added generated-suite
writing. ADR-0008 records the current ownership boundary: the
`theoremc-build-support` crate performs discovery and writes
`OUT_DIR/theorem_suite.rs` with `theorem_file!("...")` invocations. The root
`build.rs` adapter emits the cfg and rerun metadata from the returned
`BuildScriptOutput`. The hidden `__theoremc_generated_suite` module in
`src/lib.rs` imports the real `theorem_file!` proc macro before including the
generated suite. Task 3.2.1 keeps the generated callsites unchanged while the
per-file expansion logic belongs to `crates/theoremc-macros`.

## 2. Module architecture

The crate follows the layer boundaries enforced by Architecture Decision Record
(ADR)
[ADR-0003](adrs/adr-0003-architectural-boundary-enforcement-for-schema-layers.md):

**Table:** Module layers and responsibilities

| Layer         | Crate                    | Modules                                                | Responsibility                                                                       |
| ------------- | ------------------------ | ------------------------------------------------------ | ------------------------------------------------------------------------------------ |
| Domain        | `theoremc-core`          | `canonical_action_name.rs`                             | Shared canonical action-name grammar and newtype                                     |
| Schema        | `theoremc-core`          | `schema/loader/`, `schema/raw/`, `schema/validate*.rs` | YAML loading, span-aware conversion, duplicate-key diagnostics, and validation       |
| Mangle        | `theoremc-core`          | `mangle*.rs`                                           | Deterministic identifier generation                                                  |
| Cross-cutting | `theoremc-core`          | `collision.rs`                                         | Collision detection across schema and mangle                                         |
| Proc-macro    | `theoremc-macros`        | `lib.rs`, `query.rs`, `render.rs`, `error.rs`          | Macro entry points, semantic query phase, token rendering, and expansion diagnostics |
| Lowering      | `theoremc`               | `arg_lowering.rs`                                      | Test-gated prototype for converting semantic values to Rust token trees              |
| Build         | `theoremc-build-support` | `discovery.rs`, `suite.rs`; root `build.rs`            | Theorem file discovery, suite generation, and Cargo change tracking                  |

The schema loader entry point is `schema/loader/mod.rs`. It coordinates YAML
deserialization, duplicate-key checking, raw-to-domain conversion, semantic
validation, and action-collision checks. Its `duplicate` child is private, and
`check_duplicate_theorem_keys` is `pub(super)`, so the loader can call it while
modules outside the loader subtree cannot. The loader declares its sibling test
files with `#[path = "../loader_tests.rs"]`,
`#[path = "../loader_action_tests.rs"]`,
`#[path = "../loader_diagnostic_tests.rs"]`, and
`#[path = "../loader_duplicate_tests.rs"]`.

The raw span adapter is defined in `schema/raw/mod.rs`, which privately declares
`schema/raw/decode.rs` and re-exports `RawDocDecodeError` as `pub(crate)`.
`decode.rs` holds only that error enum and its location, parameter, and binding
accessors. The `pub(super)` conversion helpers perform raw-to-domain conversion
for `Actions`, `Let` bindings, and `Do` steps from `schema/raw/raw_convert.rs`,
consuming the raw mirror types in `schema/raw_action.rs` and
`schema/raw_evidence.rs`. Raw span-location tests stay in the sibling
`schema/raw_location_tests.rs` file.

The raw step and binding enums in `schema/raw_action.rs` are mappings with
exactly one variant key. They dispatch on that key through
`schema/raw_single_key.rs` rather than deriving `#[serde(untagged)]`, because
serde buffers untagged variants through a `ContentDeserializer`, which discards
every `serde_saphyr` span nested inside the variant. Keeping the dispatch means
the `Spanned` action names survive into the conversion diagnostics. The
`raw_single_key` machinery is crate-private and scoped to the raw adapters: a
new raw shape that is a single-key mapping should reuse it, but nothing outside
the raw adapters should depend on it.

Rust-type lifetime unit tests live in `rust_syntax/rust_type_tests.rs`.
Property tests remain in `rust_syntax/rust_type_property_tests.rs`, which
`rust_syntax/rust_type.rs` registers through its `property_tests` module.

The schema layer must not import from `mangle`, and vice versa. Shared domain
concepts that both layers need belong in neutral top-level modules. For
canonical action names, `canonical_action_name.rs` owns the grammar, typed
failure reasons, and `CanonicalActionName` newtype. Schema code wraps that
typed result into schema diagnostics, and mangle code accepts either
`&CanonicalActionName` or checked `try_*` string APIs. Do not add another
string parser in either layer.

Public schema domain objects must carry canonical action names as
`CanonicalActionName`, not `String`. Raw YAML adapters may deserialize action
names as strings or `serde_saphyr::Spanned<String>` so diagnostics can retain
source locations, but raw-to-domain conversion is the boundary where those
strings are validated. Validation, collision detection, and macro query code
should treat `TheoremDoc.actions` and `ActionCall.action` as already canonical;
use `CanonicalActionName::as_str()` only when rendering messages, generated
identifiers, or user-facing text.

Public schema domain types under `schema/types.rs` carry no serde derives.
Spelling, aliases, defaults, and unknown-key policy belong to the raw adapter in
`schema/raw/mod.rs`, `schema/raw_action.rs`, and `schema/raw_evidence.rs`,
which mirrors each domain type and converts into it explicitly. When adding a
YAML-visible field, extend the raw mirror and the conversion helper rather than
deriving serde traits on the public type; that keeps the domain API independent
of the YAML implementation as ADR-003 requires. The identifier newtypes remain
the one deliberate exception: `TheoremName` and `ForallVar` implement
`Deserialize` through a shared `impl_identifier_deserialize!` macro so
validation happens during decoding and cannot be bypassed.

Schema internals follow the same ownership boundaries. `raw.rs`,
`raw_action.rs`, and `raw_evidence.rs` own YAML aliases, defaults applied while
parsing raw input, source locations, and conversion from raw input. Private
`types_*.rs` modules own public data shapes and their model-local helpers,
re-exported through `types.rs` and the `schema` facade. Private `validate_*.rs`
modules hold validation concerns behind `validate_theorem_doc`, while that
function owns validation order. `validation_reason.rs` models semantic failures;
`loader.rs` and raw modules own diagnostics. `rust_syntax::rust_type` remains
the shared Rust-type parser; it is crate-private because both `schema` and
`harness_plan` consume it. This split is preventive modularization: put new
responsibilities in focused private modules instead of growing `arg_value.rs`,
`loader.rs`, or `raw.rs`.

### Harness-planning boundary

The internal plan model is implemented in
`crates/theoremc-core/src/harness_plan/` as an unstable, `#[doc(hidden)]`
module that the `theoremc` facade does not re-export. Read it through
`docs/theoremc-design.md` §8.6, which records the representation, the
well-formedness contract, and the verified flat scope kernel. The module layout
is: `identity`, `names`, `syntax`, `values`, `evidence`, and `invocation` for
leaf values; `operation` for operations and the operation-to-scope-event
adapter; `plan` for the validator; and `kernel` for the flat binding-scope scan
that `verus/scope_kernel.rs` (model, executable mirror, and proof modules)
mirrors and proves. The boundary tests in `harness_plan/boundary_tests.rs`
parse the module's production sources with `syn`, inspect imports, aliases, and
field types transitively by resolved module-qualified identity (including types
declared in nested modules), and fail on every finding, including forbidden
glob or whole-module imports, crate-internal glob imports outside the shared
internal-module allow-list (such as `crate::mangle::*`,
`super::super::mangle::*`, or `crate::*`), crate paths outside that allow-list
(including relative `self` and `super` paths normalized against the source
module), crate-local field types that are neither declared locally nor
allow-listed leaves, and parse failures.
`harness_plan/boundary_identity_tests.rs` holds the marker-projection tests,
and both call the same production predicate used for seeded negative controls.

[ADR-0011](adrs/adr-0011-vertical-slice-first-roadmap-sequencing.md) makes a
real version 1 Kani proof and counterexample the next release gate. Step 5.1
introduces the internal `HarnessPlan` in `theoremc-core`; the Kani renderer
remains in `theoremc-macros`, as specified by
[ADR-0006](adrs/adr-0006-backend-neutral-harness-planning-boundary.md). Schema
decoding, semantic validation, planning, and token rendering retain separate
ownership. All calls, `must` operations, and later law primaries share resolved
invocations. The plan retains source provenance and stable obligation identity
without Kani syntax, tokens, or generated local names as identity. Opaque Rust
predicates are explicitly backend-constrained.

Step 5.4 then adds versioned raw proof-obligation adapters, dedicated domain
law types, semantic validation, Law IR, and lowering into that same plan.
[ADR-0007](adrs/adr-0007-verus-backend-preservation-invariants.md) governs
backend capability checking, evidence distinctions, and additive future Verus
bindings. The current assertion-only domain and raw lists remain unchanged
until that step; the public API break requires release and migration
documentation. See
[RFC 0001](rfcs/rfc-0001-semantic-law-templates-over-composable-primaries.md#implementation-sequence)
and the
[roadmap](roadmap.md#5-a-working-kani-proof-path-with-explicit-non-vacuity) for
implementation acceptance criteria.

### 2.1 Schema validation diagnostics

Semantic validators must return typed validation failures rather than rendered
diagnostics. `schema::validate` owns the semantic rule check and returns a
`ValidationFailure` whose optional `ValidationReasonKind` identifies the field
or collection entry that failed; the human-readable reason is carried alongside
it. `IndexedValidationField` distinguishes a repeated section's primary value
field (`assert`, `expr`, or `cover`) from its `because` field. The loader
renders the public diagnostic from that typed failure at its boundary.

The raw schema adapter owns source-location mapping.
`RawTheoremDoc::location_for_validation_reason` maps a `ValidationReasonKind`
to the best available `serde_saphyr` span and falls back to the theorem-name
span when a semantic rule has no precise field location. Do not locate
diagnostics by parsing the public reason string; wording is for users and
snapshots, while reason kinds are the stable machine contract between
validation and loading.

When adding a validation rule:

1. add or reuse the smallest `ValidationReasonKind` variant that identifies the
   field or aggregate responsible for the failure,
2. describe the semantic rule in the failure's reason text,
3. map the reason kind in
   `RawTheoremDoc::location_for_validation_reason()`, and
4. add `rstest` coverage for the mapping plus behavioural or snapshot coverage
   when the rendered diagnostic is externally observable.

### 2.2 Action probe generation

Compile-time action probes are generated by `theoremc-macros` from validated
`Actions` declarations in `TheoremDoc`. The macro must not infer signatures from
`crate::theorem_actions`, because doing so would accept drift rather than
detect it. The implementation uses
`theoremc_core::collision::referenced_actions` to walk action references in the
same order as collision detection, then uses
`theoremc_core::mangle::mangle_action_name` to resolve each canonical action to
its Rust export. This path receives validated `CanonicalActionName` values from
the schema domain model; string inputs must use checked `try_*` APIs before
reaching identifier-sensitive code.

Keep these conventions when extending probe generation:

- action signature parsing belongs at schema loading time where possible, so
  invalid theorem-side contracts remain schema diagnostics;
- generated Rust probes should fail only for owner-crate issues such as missing
  exports, inaccessible exports, or signature drift;
- duplicate declarations for the same referenced action in one macro expansion
  must have the same parameter names in order and equivalent parsed types;
  preserve the first declaration as the reference and retain both declaring
  theorem identities and signature summaries in conflict diagnostics;
- probe emission is ordinary non-Kani Rust so drift fails during normal
  compilation, not only under `cargo kani`.

Referenced-type probes use the same layering.
`theoremc_core::collision::referenced_types` walks each theorem document in
deterministic first-seen order, visiting `Forall` first, then `Actions.params`,
then `Actions.returns`, with canonical-token-stream deduplication.
`rust_syntax::rust_type::{parse, canonical_token_stream, parse_with_free_named_lifetime}`
owns Rust type parsing and comparison so schema validation, action signature
equivalence, and macro probe generation do not drift apart.
`parse_with_free_named_lifetime` parses once and performs the schema-validation
lifetime analysis for free named lifetime parameters. The macro query phase in
`query.rs` still uses `syn::parse_str` directly for probe emission rather than
routing through the shared parser; `render.rs` performs no parsing of its own.

Macro tests should keep the layers distinct:

- unit tests in `crates/theoremc-macros` assert the emitted token shape and
  deduplication behaviour;
- trybuild-style compile checks cover generated Rust diagnostics where stable;
- fixture-crate BDD tests in `tests/theorem_file_macro_bdd.rs` assert the
  theorem-author workflow using stable rustc fragments.

### 2.3 Build system API

The support crate exposes this API across a Cargo crate boundary to the root
build script and fixture crates:

```rust
pub fn prepare_build_script(
    context: &BuildScriptContext,
) -> Result<BuildScriptOutput, BuildScriptError>;

pub struct BuildScriptContext {
    // fields are private
}

impl BuildScriptContext {
    pub const fn new(manifest_dir: Utf8PathBuf, out_dir: Utf8PathBuf) -> Self;
    pub fn manifest_dir(&self) -> &Utf8Path;
    pub fn out_dir(&self) -> &Utf8Path;
    pub fn from_cargo_env() -> Result<Self, BuildScriptError>;
}

pub fn discover_theorem_inputs(
    manifest_dir: &Utf8Path,
) -> Result<BuildDiscovery, BuildDiscoveryError>;

pub fn write_theorem_suite(
    out_dir: &Utf8Dir,
    discovery: &BuildDiscovery,
) -> Result<(), BuildSuiteError>;
```

`from_cargo_env` is the only environment read in the support crate: it captures
`CARGO_MANIFEST_DIR` and `OUT_DIR` once, and every later step takes the
resulting `BuildScriptContext`. A test builds a context directly with `new`, or
through `from_lookup` with a stub reader.

These items are `pub` in `theoremc-build-support` because callers are in
separate crates. `BuildScriptOutput` also exposes `has_theorems()` and
`rerun_paths()` accessors; its fields remain private. The public visibility
does not make the support crate part of the public `theoremc` library API.

`BuildDiscovery` keeps its fields private and provides iterators over
`&Utf8Path`:

- `theorem_files()` — discovered `.theorem` files in sorted order.
- `watched_directories()` — directories emitted for Cargo invalidation.
- `rerun_paths()` — watched directories followed by theorem files, in the
  exact order emitted by `build.rs`.

These public items support workspace build integration, the support crate's own
unit tests, and fixture crates that verify the same boundary. They are not a
downstream dependency contract. Do not include support source with `#[path]` or
depend directly on private implementation details such as
`render_theorem_suite`.

## 3. Contributor workflows

### 3.1 Rust toolchain policy

The workspace minimum supported Rust version (MSRV) is Rust 1.89, declared via
the root `Cargo.toml` `rust-version` field and repeated in each workspace
package. This floor is required by `serde-saphyr` 2.0.0 and `ortho_config`
0.12.0; it also permits the use of let chains in conditionals. The decision to
raise the reusable libraries from Rust 1.88 is recorded in
[ADR-0010](adrs/adr-0010-reusable-library-msrv-for-serde-saphyr-2-0.md).

The workspace sets `resolver = "3"` so Cargo prefers dependency versions
compatible with the declared MSRV. That is what keeps the dev-only
`cargo-platform` on 0.3.2 instead of 0.3.3, which needs Rust 1.91, so the MSRV
check can cover every target, including tests.

`make msrv` runs
`RUSTFLAGS="" cargo +1.89 check --workspace --all-targets --all-features
--locked`.
The empty `RUSTFLAGS` displaces the nightly-only `-Zthreads=8` flag and the
mold linker from the repository's Cargo configuration, which a stable toolchain
refuses before it checks any package. The test suite still runs once, in
`make test`.

### 3.2 Quality gates

Before committing any change, run the following gates. Use the Makefile targets
where available, and run the direct Cargo invocations for specialized checks:

**Table:** Quality gates and their commands

| Gate                 | Command                                                                                            | What it checks                                                               |
| -------------------- | -------------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------- |
| Formatting           | `make check-fmt`                                                                                   | Checks Rust and Markdown table formatting                                    |
| Linting              | `make lint`                                                                                        | interrogate (Python), then rustdoc, Clippy and Whitaker over the workspace   |
| Type checking        | `make typecheck`                                                                                   | `cargo check --workspace --all-targets --all-features`                       |
| Acyclicity           | `cargo modules graph --acyclic --lib`                                                              | Checks for cycles in module dependencies                                     |
| Wildcard imports     | `cargo clippy --workspace --all-targets --all-features -- -D warnings -D clippy::wildcard_imports` | Flags wildcard imports to keep dependency edges explicit                     |
| Architecture linting | planned: `theoremc_arch_lint` (see the roadmap)                                                    | Will flag schema layer boundary and other architecture rule violations       |
| Tests                | `make test`                                                                                        | nextest test binaries plus Cargo doctests                                    |
| Markdown lint        | `make markdownlint`                                                                                | markdownlint-cli2 on all `.md` files                                         |
| Mermaid diagrams     | `make nixie`                                                                                       | Validates Mermaid blocks in Markdown                                         |
| Spelling             | `make spelling`                                                                                    | Regenerates `typos.toml`, then checks spelling and shared phrase corrections |
| ADR/RFC names        | `make check-adr-rfc-names`                                                                         | Checks canonical filenames, unique serials, titles, and local record links   |
| Formatting fix       | `make fmt`                                                                                         | `cargo fmt --all`, then mdtablefix and markdownlint-cli2 `--fix`             |

When documentation changes are in scope, `make fmt`, `make markdownlint`, and
`make nixie` must also pass.

The style guide's tested-example loader is upstream tooling guidance and is not
a current Theoremc gate. The `make spelling` gate runs Typos and the shared
phrase corrections. The migration-guide naming rule applies to releases that
change observable behaviour; the existing project migration guide follows that
convention.

#### ADR/RFC documentation checker

`make check-adr-rfc-names` enforces the record naming contract in
`docs/documentation-style-guide.md`. It runs the `tools/` pytest suite and then
the checker command, both under a uv-managed Python 3.13 interpreter, and needs
only `uv` on `PATH`.

The checker is split along a port-and-adapter boundary:

- `tools/adr_rfc_ports.py` defines the `RecordReader` port and the domain
  values that cross it: `RecordFile` and `MarkdownDocument` carry repository
  relative paths and text, and `LinkFacts` carries the two containment answers
  the rules cannot derive themselves. The module imports no filesystem path
  type, and its public interfaces carry NumPy-style attribute, parameter, and
  return sections.
- `tools/adr_rfc_names.py` holds the pure rules: filename and heading patterns,
  slug generation, Markdown destination extraction, and the validations. The
  module imports no filesystem path type and touches no files; fitness tests in
  `tools/test_check_adr_rfc_names.py` enforce both.
- `tools/adr_rfc_repository.py` implements that port as `PathRecordReader` and
  owns Markdown discovery, file reads, root resolution, and link containment,
  including symlink and encoded-path handling. It resolves the repository root
  strictly, once, in its constructor, so discovery, reads, and containment
  compare against the same real path, and a missing root or symlink loop
  becomes a read error rather than a silently unresolved path. It rejects a
  record directory reached through a symbolic link, because the Markdown scan
  does not follow symlinked directories, and accepting one would let record and
  link validation inspect different files. Record discovery matches the
  Markdown extension case-insensitively, so a `.MD` record reaches the
  canonical filename check instead of being skipped.
- `tools/check_adr_rfc_names.py` is the composition root. It builds the adapter
  inside its guarded region, so a root that cannot resolve becomes a
  `DocumentationCheck.read_error` before any discovery runs, and returns a
  value whose `read_error` field reports an unreadable file instead of raising.

The rules report canonical filenames, unique serials, heading serials, title
slugs, and local ADR/RFC links that escape the repository or are missing. A
malformed local destination becomes an error diagnostic rather than a
traceback. Because the adapter answers containment, a test double can supply
`LinkFacts` without a filesystem.

`make lint` is the aggregate entry point, locally and in CI. It first runs
`make interrogate`, which needs `uv` and fails when any Python definition under
`tools` lacks a docstring (add new Python directories to
`INTERROGATE_TARGETS`), and it lints the committed YAML and workflows through
`yamllint` and `actionlint`. It then runs three stages in order — rustdoc,
Clippy, then Whitaker — and recurses through `$(MAKE)` for each, so the stages
stay sequential even under `make -j`, and a failing stage stops the aggregate
with its own exit status. All three cover the whole workspace: `LINT_PACKAGES`
defaults to `--workspace`, `CARGO_FLAGS` adds `--all-targets --all-features`,
and the rustdoc stage adds `--all-features --no-deps`. The scope is named once
because Cargo selects only the root package when no package flag is given,
which is how the gates used to under-check. The stages do not carry identical
scope: `cargo doc` rejects `--all-targets`, so rustdoc covers packages and
documentation targets only, and `--all-features` enables every feature together
rather than building each feature combination in turn.

Six tests hold this shape. `tests/lint_makefile_contract.rs` reads the recipes
as text, `tests/lint_ci_contract.rs` reads the workflow, and
`tests/lint_dylint_contract.rs` reads `dylint.toml`.
`tests/lint_gate_execution.rs` runs the recipes against stub executables to
prove each stage runs in order and propagates its failure.
`tests/lint_workspace_execution.rs` writes a two-package workspace and runs the
real `cargo doc` and `cargo clippy` invocations, so a finding in the non-root
member is shown to fail the stage rather than merely being passed the right
arguments, including an undocumented private item caught by the inherited
`missing_docs_in_private_items` rule. `tests/lint_manifest_contract.rs` reads
the root `[workspace.lints.clippy]` table and every manifest that
`cargo metadata` reports, so a package that stops opting in, or a baseline
entry that is downgraded, fails before the gate can silently narrow.
`tests/lint_manifest_contract.rs` holds the inheritance rule below, alongside
the baseline level.

#### Adding a crate to the workspace

Every crate directory must be listed in the root `[workspace] members` array,
and every member manifest must declare:

```toml
[lints]
workspace = true
```

Two omissions are invisible to every other gate. A crate directory that no
`members` entry names is compiled by no gate and linted by none, and a member
that keeps its own `[lints.clippy]`, `[lints.rust]`, or `[lints.rustdoc]` table
replaces the shared policy with whatever it happens to declare.
`tests/lint_manifest_contract.rs` enforces the opt-in in every package
`cargo metadata` reports, rejects a package that defines its own
`[lints.clippy]`, `[lints.rust]`, or `[lints.rustdoc]` table, and fails for a
`crates/*` directory that is not a workspace package. Put all lint
configuration in the root `Cargo.toml`; a rule that one package must not follow
is a `#[expect(…, reason = "…")]` at the site, not a local table.

The `[workspace.lints]` tables adopt the `leynos/netsuke` baseline as a minimum
and keep any stricter TheoremC rule. The alignment landed in layers: the
zero-finding rules first, then environment injection with `disallowed_methods`
and `unsafe_code = "forbid"`, then `missing_docs_in_private_items` once every
private item was documented. The tables now carry the baseline's 45 Clippy
denials, `unknown_lints`, `renamed_and_removed_lints`, `missing_docs`, and the
full rustdoc set (`broken_intra_doc_links`, `private_intra_doc_links`,
`bare_urls`, `invalid_html_tags`, `invalid_codeblock_attributes`,
`unescaped_backticks`). `unexpected_cfgs` stays at `warn` with `check-cfg`
declarations for `cfg(kani)` and `cfg(dylint_lib)`, so Kani harnesses and
Dylint libraries are declared once instead of carrying per-site expectations;
the gates supply `-D warnings`, so an undeclared `cfg` still fails them.

`clippy::missing_docs_in_private_items` extends the documentation contract from
the public API to every private item the lint reports: modules, functions,
types, named fields, variants, statics, macros, and inherent methods. It was
the last baseline rule to arrive, because it waited on documenting the private
implementation surface, concentrated in `crates/theoremc-core` and
`crates/theoremc-macros`. Those comments state purpose, invariants, ownership,
source-location behaviour, error semantics, or generated-code constraints; a
comment that only paraphrases an item's name adds nothing the name did not
already say. The rule is denied in the root `[workspace.lints.clippy]` table,
and every package opts in with `[lints] workspace = true`.
`tests/lint_manifest_contract.rs` fails if either half of that wiring goes
missing, and `tests/lint_workspace_execution.rs` proves an undocumented private
item in a non-root member's ordinary library target fails the real Clippy
invocation. The lint does not check items compiled only into test harnesses,
because Clippy skips it when the crate is built with `--test`.

Write the comment on the authored item; Clippy already skips items it can
attribute to a proc macro. If a residual diagnostic survives that rule, use an
item-scoped `#[expect(clippy::missing_docs_in_private_items, reason = "...")]`
whose reason names the macro and the concrete limitation. Never use `#[allow]`:
an expectation becomes unfulfilled, and warns, once the limitation disappears,
so the exemption removes itself instead of rotting.

Where a rule is adopted but tuned differently, record the reason beside the
setting: Clippy's `cognitive_complexity` is not enabled, because it scores
after macro expansion and so counts branching a macro generated. Whitaker's
experimental `macro_aware_cognitive_complexity` gates complexity at 9,
CodeScene's ceiling, and `dylint.toml` opts in with
`[whitaker] experimental = ["macro_aware_cognitive_complexity"]`. Fix a finding
by extracting named helpers, never by raising the threshold. `clippy.toml` also
records why `shell_quote::QuoteRefExt::quoted` and
`std::io::IsTerminal::is_terminal` are not disallowed, and the manifest records
why `cfg(verus)` is not registered and why `cfg(theoremc_has_theorems)` stays
with each package's `build.rs`. ADR-0018 records the Netsuke baseline, its
retrieval date, and these decisions.

`tests/lint_environment_contract.rs` is the environment policy's own contract
test: it scans `clippy.toml` as text for the six process-environment
`disallowed-methods` entries and their reasons, parses the root manifest as
TOML to check the workspace denials and every member's lint inheritance, and
carries a property test for the member-list parser. Its companion
`tests/lint_workspace_execution.rs` runs real Clippy over throwaway workspaces:
one case proves a direct `std::env::var` fails with the configured reason and a
reasoned `#[expect]` passes, and the rest prove the lint and rustdoc stages act
on a finding in a non-root member.

`tests/lint_policy_contract.rs` pins the policy semantically. It parses the
manifest and `clippy.toml`, then asserts every baseline rule, level, and
priority; `unsafe_code = "forbid"`; the parsed `check-cfg` elements; the seven
`std::env` disallowed methods with reasons; and that `cargo metadata --no-deps`
reports every workspace package opting into the workspace lints. Deleting or
downgrading a rule fails the test even when no source file violates it, which
is the window a behavioural test cannot close.

Environment access follows the same policy. Production code reads the
environment through an injected reader rather than mutating or querying the
process directly, so a test passes a stub value or error instead of changing
global state. The only sanctioned reads are the boundary seams in the macro,
build script, and test harnesses that must inherit Cargo's or the host's
values, and the `OrthoConfig` derive on `GlobalOptions` in
`crates/cargo-theorem`, whose expansion reads the process environment. Clippy
reports that read at the derive, which an item-level expectation on the struct
does not reach, so the struct alone sits in `config/global_options.rs` and
`config/mod.rs` declares that module under the expectation; the helper the
struct uses stays outside it, and a direct read added anywhere else in `config`
stays denied. Callers that need isolation inject sources through
`GlobalOptions::load_with_sources`. Each carries
`#[expect(clippy::disallowed_methods, reason = "...")]`. Handwritten code never
uses `allow`; the one `allow` in the repository is emitted by the proc macro,
where an expectation cannot be relied on. `unsafe_code = "forbid"` is set
workspace-wide, so no expectation can re-open it.

`theorem_file!` emits its generated per-file module with a reasoned
`#[allow(unexpected_cfgs)]`, because the invoking crate may or may not register
`cfg(kani)` and the macro cannot tell. An `expect` would be left unfulfilled by
a crate that registers the `cfg`, and `-D warnings` would reject the build. The
attribute is scoped to that one module and suppresses only `unexpected_cfgs`;
the action and referenced-type probes are generated inside the same module, so
they share the scope. Two BDD scenarios prove an independent consumer compiles
with `RUSTFLAGS=-D warnings` both with and without a `cfg(kani)` registration;
see the design document's generated-cfg passage.

[ADR-0022](adrs/adr-0022-environment-seam-boundaries.md) records the seam
shapes, and it is the place to change them. The rule is that the smallest seam
carrying the input wins: an explicit value for one variable and one caller; a
narrow closure for one variable and one caller where the value must be resolved
lazily; `mockable::Env` and the CLI's existing `MapEnv` sources for a growing
shared group; and `Command::env_clear` plus explicit `Command::env` values for
a child process. The approved roots are `BuildScriptContext::from_cargo_env`,
`manifest_dir_from_env`, `HostEnv::capture`, `cargo_executable` in trybuild
staging, `ambient_target_base`, `env_override` in the fixture-command helpers,
the interruption fixture's owner read, `kani_outcome`, `rustup_proxy`, and the
`GlobalOptions` derive. Adding a boundary is an ADR-level change.

The build-script seam is the worked example. `BuildScriptContext` in
`crates/theoremc-build-support/src/build_script.rs` holds the manifest and
output directories, `from_cargo_env` is the one annotated read, and
`prepare_build_script` takes the context and never reads the process. A test
builds a context from temporary directories, or through `from_lookup` with a
stub reader, and asserts the lookup order and the error mapping directly.

Two test-side notes follow from the same rule. A test that starts a child
process configures that child: it never writes the parent's variables or its
current directory. And a test that must arrange an environment-derived input
passes a stub reader or an explicit value, so the suite needs no environment
mutex and no serialized group.

`HostEnv::capture` in `crates/cargo-theorem/tests/entry_points/process.rs` is
the worked example of the child-process half. It captures `PATH`, `RUSTUP_HOME`,
`HOME` and `USERPROFILE` once at the test's composition root, and every child
command is then built with `env_clear` plus explicit values from that capture.
The capture is the only ambient read; the helpers below it take their inputs as
values and are testable from constructed ones, though some still touch the
filesystem when they run a child process.

`make lint-whitaker` runs the Whitaker Dylint suite through the `whitaker`
wrapper. Install it with `whitaker-installer` so that `whitaker` is on `PATH`,
and never call `cargo dylint` directly. The recipe sets
`DYLINT_RUSTFLAGS="-D warnings"` so findings fail the gate, and assigns an empty
`RUSTFLAGS`, because Whitaker runs under the toolchain its installer manages
and takes none of the development standard (no `-Zthreads=8`, no `mold`, no
Cranelift). CI installs Whitaker through the shared `install-whitaker` action,
pinned to a revision concordat QG-002 approves; that pin fixes the installer,
while the lint suite itself follows Whitaker's rolling release. The root
`dylint.toml` carries no exclusions, because the suite is clean over every
package, target, and feature set. If a finding ever proves irreducible, add the
narrowest key that works — `excluded_paths`, never `excluded_crates` — and
record the reason in a comment carrying text immediately above the entry;
`tests/lint_dylint_contract.rs` rejects an active `excluded_paths` entry with
no such reason, and rejects `excluded_crates` outright, so a whole-crate
exemption has no route at all. `no_std_fs_operations` cannot be suppressed in
source, so a `dylint.toml` key is its only escape hatch. Whitaker does not
replace the custom `theoremc_arch_lint` architecture rules, which are still
planned.

`make test` is intentionally nextest-backed for test binaries, followed by a
Cargo doctest pass for Rustdoc examples. It runs
`cargo nextest run --workspace --all-targets --all-features`, then
`cargo test --workspace --all-features --doc`. Override `NEXTEST_FLAGS` only
with options supported by cargo-nextest, and use `DOCTEST_FLAGS` for doctest
scope.

CI runs `make check-fmt`, the markdownlint-cli2 action, `make spelling`,
`make lint`, `make typecheck`, and `make test` in the `build-test` job, and
measures coverage in a separate `coverage` job. The jobs run independently, so
each nextest run has its own 360-minute job limit; both install the same pinned
`cargo-nextest`, which `make test` needs and the coverage action would
otherwise provide. `tests/ci_lane_contract.rs` holds the job split, the pinned
`cargo-nextest` version, and the nested timeout tiers.

Capture long command output through `tee` with `set -o pipefail` to avoid
losing truncated results:

```sh
set -o pipefail; make lint | tee /tmp/make-lint.log
```

#### The spelling gate

`make spelling` runs the pinned `typos-config-builder gate`, which regenerates
the tracked `typos.toml` from the live shared en-GB-oxendict dictionary on the
`main` branch of `leynos/agent-helper-scripts`, merges the repository's
`typos.local.toml`, and then runs Typos and the shared phrase corrections.
Because the dictionary is live, `typos.toml` changes whenever shared policy
changes; CI runs the gate rather than a drift check, and the regenerated file
is committed. `typos.local.toml` holds narrow repository-specific exceptions
only: exact or full-line patterns for identifiers and terms the policy cannot
correct, never bare accepted words. Its file exclusions name, by path, every
catalogue outside the English spelling scan (every locale except `en-GB`) and
the spelling policy's own fixture data, whose purpose is to contain rejected
spellings; the builder rejects broad exclusions. The catalogue tests still load
and check every locale, and Markdown-only patterns mask the exact backticked
translated terms and non-Oxford examples quoted in the localization glossary,
leaving the surrounding prose checked. Never edit `typos.toml` by hand.

The target needs `uv`, taken from the `UV` make variable (`UV ?= uv`), so a
contributor without `uv` on `PATH` can run `make UV=/path/to/uv spelling`. `uv`
provisions the pinned Python 3.14 interpreter, so no separate Python
installation is needed. The whole invocation lives in `SPELLING_COMMAND`, so
the recipe and its overrides stay in one place:

- `SPELLING_BUILDER` (default
  `git+https://github.com/leynos/typos-config-builder.git`) and
  `SPELLING_BUILDER_REF` (default `v0.1.3`) select the builder revision.
- `SPELLING_REPOSITORY` (default `.`) is the repository the gate inspects.
- `SPELLING_SCOPE` (default `all`) is the file scope the gate checks.

`make spelling SPELLING_REPOSITORY=/path/to/checkout` therefore checks another
working tree without editing the recipe. The same command exports
`UV_CACHE_DIR=.uv-cache` and `UV_TOOL_DIR=.uv-tools`, so the gate's uv cache
and installed tools stay inside the repository; both directories are
git-ignored. The builder inspects git-tracked files only: stage a new document
before running the gate because an unstaged file is invisible to it locally
while CI checks it once committed.

Two integration tests guard the wiring and the overlay.
`spelling_gate_contract` reads the Makefile and CI workflow to check the pinned
command, its defaults, the recipe, and the ordering after Markdown lint.
`spelling_command_contract` runs the recipe against a stub `uv` and needs no
network. `spelling_policy` runs the real pinned builder against temporary
tracked fixtures: one exercises every `typos.local.toml` pattern and must pass,
and one adds misspellings beside masked literals and in ordinary prose and must
fail. The live authority checks inline code, but the bundled offline snapshot
masks every inline code span, so the fixture overlay withdraws that one shared
pattern and the backticked patterns are exercised. The fixture prose lives under
`tests/fixtures/spelling/`, which the overlay excludes from the repository
gate because it must contain the spellings the gate rejects; the copy staged in
the temporary repository is not excluded, so the patterns are still exercised.
The test sets `TYPOS_CONFIG_BUILDER_OFFLINE`, so the dictionary comes from the
builder's bundled snapshot. The builder package itself is fetched from the
pinned tag on first use, so the first run needs network or a warm uv cache;
`make spelling` warms the same cache, and CI runs the gate before the test
suite.

### 3.3 Test conventions

- Use `rstest` fixtures for shared setup.
- Replace duplicated tests with `#[rstest(...)]` parameterized cases.
- Behavioural tests use `rstest-bdd` 0.6.0. The root package keeps `.feature`
  files under `tests/features/`; the `cargo-theorem` application package keeps
  them under `crates/cargo-theorem/tests/features/` beside its bindings. Step
  patterns use `{placeholder}` or `{placeholder:type}` syntax rather than
  regular-expression groups, and step functions take scenario state through an
  `rstest` fixture named in the signature.
- Add `insta` snapshot tests when requirements depend on output-format
  consistency across multiple variants.
- Use `googletest` assertions when matcher-style checks make intent clearer,
  especially for collection length, substring, and predicate assertions.
- Use `pretty_assertions` for equality checks where a diff is more useful than
  a boolean failure, such as full documents, generated output, and ordered
  vectors.
- Use `proptest` for invariants over a generated input space, such as path,
  name, or mangling rules. Keep generated cases focused on the invariant and
  retain example-based tests for named edge cases.
- Keep shared property strategies under a `#[cfg(test)]` test-support module
  owned by the domain module whose invariants they generate. Only unit tests
  within that crate may reuse them; they are not production helpers or an
  integration-test API.
- Keep integration fixture helpers in `tests/common/mod.rs`. The common module
  owns fixture loading, fixture source identifiers, successful fixture loading
  assertions, and error-fragment assertions. BDD step functions should return
  `Result` and delegate those reusable concerns to `tests/common` instead of
  panicking locally.
- The `cargo-theorem` package uses a crate-local variant of that layout:
  `crates/cargo-theorem/tests/common/<concern>.rs` files are included with
  `#[path = "common/<concern>.rs"] mod <concern>;` from each test binary that
  needs them. A file shared by two binaries must compile cleanly in both; when
  one binary legitimately uses only part of it, scope an
  `#[expect(dead_code, reason = "...")]` to that `mod` item rather than
  allowing the lint for the file.
- Every fixture manifest declares an empty `[workspace]` table, and its root
  lives under `<shared-target>/sources`, so Cargo never walks up into the
  theoremc checkout. The real-Cargo resolution fixtures live in
  `crates/cargo-theorem/tests/common/workspace_fixture.rs`; their binaries are
  in the `nested-cargo-builds` group with
  `slow-timeout = { period = "10s", terminate-after = 3 }`.
- Test files use `#[cfg(test)] #[path = "..._tests.rs"] mod tests;` to
  keep implementation files under 400 lines.
- Cargo build-script rerun tests must use explicit fixture mtime helpers such
  as `FixtureCrate::write_with_advanced_mtime()` after an initial build rather
  than sleeping for a filesystem timestamp tick.
- Fixture crates that tests build with `cargo` share one warm target directory,
  `theoremc-fixture-builds` inside `$CARGO_TARGET_DIR` (or the repository's
  `target`), so third-party dependencies compile once per run instead of once
  per fixture. The choice is
  `ensure_fixture_target_dir(ambient_target_base().as_deref())` in
  `tests/common/fixture_isolation.rs`: `ambient_target_base` is the one
  annotated read of `CARGO_TARGET_DIR`. The selector is split by effect:
  `fixture_target_path` is the pure query that appends the directory name, and
  `ensure_fixture_target_dir` is the command that creates and canonicalizes it.
  A test exercises either half from an explicit base rather than by exporting
  the variable. Each fixture's package gets a short unique name (`fx_` and a
  run-and-sequence suffix; short because Kani derives a file name from the
  crate name), which keeps its build artefacts apart in that directory;
  `generated_suite_contents` reads only the directories named after the fixture.
  `CARGO_BUILD_TARGET_DIR` and `CARGO_BUILD_BUILD_DIR` are removed from a
  fixture's environment so a caller cannot move the artefacts or share a lock.
  A fixture that needs a private target must say so here and in its helper.
- The fixtures' dependency graphs are compiled before any timed fixture test
  starts. The `nested_fixture_preparation` test in `build_suite_bdd` (the
  build-support graph) and in `theorem_file_macro_bdd` (the macro graph, plain
  and with warnings denied) builds them under `FIXTURE_PREPARATION_DEADLINE`.
  `.config/nextest.toml` gives both priority in the `nested-cargo-builds`
  group, which admits one test at a time, so `make test` and the coverage lane
  warm the target under their own flags. A fixture with a new dependency graph
  needs a preparation of its own. The `cargo kani` build directory is not
  warmed. This holds only for a nextest run that selects the preparations too.
  A filtered run, or plain `cargo test`, may compile cold inside the test. Run
  both preparations first, under the same `RUSTFLAGS` as the run that follows:

  ```sh
  cargo test --workspace --all-features --test build_suite_bdd \
    --test theorem_file_macro_bdd -- --exact nested_fixture_preparation
  ```

- Fixtures that must compile the generated suite pass `SUITE_FIXTURE_LIB_RS`
  (re-exported by `test-helpers`) as their library source. It includes
  `OUT_DIR/theorem_suite.rs`, which compiles the suite and resolves every
  theorem path it names, so a suite pointing at a missing theorem fails the
  fixture build. Its `theorem_file!` stub expands to `include_str!`, so the
  real procedural macro never runs and theorem documents are not validated. A
  fixture that only reads the generated file keeps a minimal library.
- `FixtureCrate::path_exists` and `FixtureCrate::find_generated_suite` report
  absence as `Ok(false)` or `Ok(None)` and return an error for every other
  inspection failure, including `NotADirectory`. Use them instead of testing
  `is_err()`: an unreadable fixture must not pass as an unbuilt one. The suite
  lookup also fails when a matching `build/` entry is a file rather than a
  directory, because that is a malformed build layout, not an absent suite.
- Fixture *sources* are created under `theoremc-fixture-builds/sources`, not in
  `$TMPDIR`, so `cargo clean` removes them and an interrupted run leaves
  nothing behind. Generated manifests carry an empty `[workspace]` table,
  because a fixture created inside the repository tree would otherwise be a
  candidate member of the repository workspace, and they name
  `crates/theoremc-build-support` by path rather than copying it, so the shared
  target compiles that crate once. See
  [ADR-0020](adrs/adr-0020-serialize-and-bound-fixture-cargo-commands.md).
- Suffix allocation is atomic. The lock above covers fixture *commands*, but a
  fixture's suffix is chosen in `FixtureCrate::new` before any command runs, so
  two processes can scan the shared target at once and both see a candidate as
  free. `fixture_reservation::Reservations` claims the suffix with a
  `create_dir` marker under `<shared-target>/fixture-reservations`, which fails
  `AlreadyExists` for every allocator but one. Do not reintroduce a scan-only
  check: scanning cannot make the claim and the use atomic.
- Fixture diagnostics name what was attempted. A `run_within_deadline` spawn
  failure names the command, its arguments and its working directory, because a
  bare `ENOENT` cannot. A suite lookup that finds nothing reports the package,
  the fixture root, the shared target and every candidate suite path
  (`fixture_crate::suite_not_found_message`, backed by
  `fixture_inspection::candidate_suite_paths`). Keep these messages intact when
  editing a fixture helper: they are the difference between a diagnosable CI
  failure and the bare `os error 2` of issue #143.
- Every fixture `cargo` and `cargo kani` command goes through
  `test_helpers::run_fixture_command`. It holds
  `<shared-target>/fixture-cargo.lock` — a cross-process advisory lock — for
  the command's whole lifetime and applies a deadline. The lock is a file
  rather than a mutex because nextest runs every test in its own process, so an
  in-process mutex would serialize nothing. A lock timeout names the lock path
  and the elapsed wait; a command timeout fails the test with the command and
  the output it produced. On Unix the child runs in its own process group and a
  timeout kills the group before reaping the child; on other hosts only the
  direct child is killed. On Linux each command also runs under a POSIX `sh`
  supervisor that polls a status file in one-second steps against
  `/proc/uptime` (monotonic, hundredths of a second) and kills the process
  group once the deadline passes, so a survivor is ended even when the test
  process that started it has been cancelled; the runner's own bound (the
  deadline plus 30 seconds) is only a backstop for a hung supervisor. A
  completion recorded after the deadline, even fractionally, is reported as an
  overrun, and a status without a readable timestamp is a supervisor failure.
  The supervisor is Linux-only; elsewhere the command runs directly and only
  the inherited lock covers a survivor. The supervisor kills its whole process
  group when the command finishes, so a background descendant cannot retain the
  lock, and the runner reads the command's exit code from the supervisor's
  status file. The lock descriptor is opened without `O_CLOEXEC`, so the
  supervisor inherits it and keeps the lock held until it and the command it
  watched have exited: a later run blocks on the lock rather than starting
  beside a survivor. The runners in use never start unrelated children
  concurrently (nextest runs one test at a time in the `nested-cargo-builds`
  group, and `make kani` passes `--test-threads=1`). A negative-build assertion
  accepts only a completed non-zero build, never a timeout whose partial output
  happens to contain the expected diagnostic.
- The fixture deadline is `DEFAULT_FIXTURE_COMMAND_TIMEOUT` (540 seconds).
  Override it for a slower host without editing code:

  ```sh
  THEOREMC_FIXTURE_COMMAND_TIMEOUT_SECS=900 cargo nextest run -E 'binary(theorem_file_macro_bdd)'
  ```

  An override above 1140 seconds has no effect on its own: the per-test budget
  is a code constant (`TEST_FIXTURE_BUDGET`, 1140 seconds) that clamps every
  command, so raising the group's `slow-timeout` alone does not relax it. To
  let one test's fixture commands run longer than that, raise
  `TEST_FIXTURE_BUDGET` in `tests/common/fixture_command.rs` and the group's
  `slow-timeout` in `.config/nextest.toml` together. The `nested-cargo-builds`
  group allows 7200 seconds **per test**, not per command, so
  `run_fixture_command` also clamps each command to what remains of the
  1140-second per-test fixture budget. A test that runs several commands
  therefore still fails from inside the fixture code, with the command and its
  output, before nextest terminates the test. The budget is thread-scoped
  because that is the scope of a test under both runners in use: nextest gives
  each test a process, and libtest — which `make kani` invokes directly — gives
  each test a freshly spawned thread. The Kani scenarios use fixed deadlines
  rather than the build override — 60 seconds for the availability probe and
  1080 seconds for the Kani command — and clamp them to the same budget. The
  contract test in `tests/nextest_config_contract.rs` fails if the group allows
  less than the exported default, less than the per-test budget, or if the run
  allowance does not exceed the group's. A cold fixture build — the dependency
  graph compiled once into a target that was just removed — was measured at
  more than the 540-second default while other processes held every compiler
  slot, so raise the deadline on a saturated host rather than treating the
  failure as a fixture defect.
- The Kani scenarios run the availability probe under its own 60-second
  deadline and treat its failure as a skip signal, not a claim that Kani is
  absent: a missing `cargo kani`, a launch failure such as an SDK
  shared-library error, or any non-zero exit. A probe that outlives its
  deadline is instead a failure, because a hung probe is a broken environment.
  The skip is permitted only when `THEOREMC_REQUIRE_KANI` is not exactly `1`:
  `make kani` and the proofs workflow set it to `1`, and then the same
  condition fails the test. Once the probe succeeds, every later failure is an
  error, including a loader error or a fixture build failure, so a broken
  installation cannot pass as an optional skip.
  `cargo_runner::classify_kani_run` and `run_kani_check` hold that policy and
  are unit tested with injected probe and run results.
- Fixture builds resolve from a dedicated Cargo home, not the caller's. The
  path comes from `THEOREMC_FIXTURE_CARGO_HOME` when it is set, which is how
  `make fetch` and `make test` pass the one they populated, and otherwise falls
  back to `<repository>/target/theoremc-fixture-cargo-home`. The helper
  canonicalizes the path, so a relative `THEOREMC_FIXTURE_CARGO_HOME` still
  yields the absolute value a fixture build needs: Cargo resolves a relative
  `CARGO_HOME` against the child's own directory, which is the fixture's
  temporary directory. The separation is not cosmetic: offline Cargo still takes
  `$CARGO_HOME/.package-cache` exclusively, so three nested builds sharing a
  home stall behind any other `cargo` on the machine, which is what issue #199
  recorded. One home for all fixtures keeps that lock private without giving
  each fixture a cold cache. It sits inside `target/` by default, so
  `make clean` removes it and the next run fetches it again; that holds only
  while the home is inside the cleaned target, so an exported
  `THEOREMC_FIXTURE_CARGO_HOME` or an external `CARGO_TARGET_DIR` leaves it to
  be removed by hand. The value is read through the injected `mockable::Env`
  seam: the test binaries pass `DefaultEnv`, the home tests pass `MockEnv`, and
  `FixtureCrate` and the Kani step resolve the path once and hand it to each
  Cargo run, so nothing below the boundary reads the process environment.
  Because a fixture run replaces `CARGO_HOME`, Cargo finds an external
  subcommand only in that home's `bin` and on `PATH`; the Makefile keeps
  `$(CARGO_HOME)/bin` on `PATH` so the Kani `install-kani` placed is the one
  `make kani` finds.
- Fixture builds run `--frozen`, so their dependency graph must be complete
  before the tests start. `make fetch` is a prerequisite of `make test` and runs
  `cargo fetch --locked` for the workspace and, with
  `CARGO_HOME=$(FIXTURE_CARGO_HOME)`, once per committed fixture manifest.
  Anything the fetch misses then fails at once with Cargo's offline diagnostic,
  naming the crate; the fix is to add the missing manifest to
  `FIXTURE_MANIFESTS` in the Makefile, not to drop `--frozen`.
- Prefer `make test` over a bare `cargo nextest run … -E 'binary(=…)'` for
  these suites. The Makefile fetches the fixture home and exports its path to
  the test process, so the two always agree. A bare invocation exports nothing,
  and the fixtures then fall back to `<repository>/target/…`; that is the same
  directory only when `make fetch` ran with `CURDIR` at the repository root,
  which is the normal case. For a direct suite invocation whose fixture builds
  report `no matching package named`, export `THEOREMC_FIXTURE_CARGO_HOME` with
  the path `make fetch` populated.
- Each fixture dependency graph has a committed template under
  `tests/fixtures/`, holding a manifest, an empty `src/lib.rs` and a
  `Cargo.lock`. Nothing builds a template; the lock is what a fixture seeds
  from, with the template's root entry renamed to the fixture's generated `fx_`
  name and nothing else changed. `tests/fixture_lock_contract.rs` holds every
  template to concordat NC-001: each registry package must appear in the root
  `Cargo.lock` at the same name, version and source. Regenerate a lock with
  `make fixture-locks` after changing a template manifest, the build-support
  crate or a workspace dependency, and commit the result. A new fixture
  dependency graph needs a template, its `FIXTURE_MANIFESTS` entry, a
  `FixtureLock` variant, and a `--frozen` build.
- A suffix is claimed atomically by creating
  `<shared-target>/fixture-reservations/fx_<suffix>` with `create_dir`, so two
  processes racing for the same name cannot both win, on top of the scan that
  skips a name a stale build directory still holds. Markers persist after a
  fixture is dropped and are removed by `cargo clean`.
- Fixture failures must say what was attempted, and triage must read the
  reported cause rather than infer it from the failure stage.
  `tests/common/io_context.rs` formats filesystem failures as
  `<operation> <path>: <io error>`; `bounded_command.rs` reports a child that
  never started with the command, its arguments and its working directory, and
  a child that ran and failed with the exit status and separately labelled
  streams. A generated-suite lookup that finds nothing reports the package, the
  fixture root, the shared target and every candidate path it tried
  (`fixture_crate::suite_not_found_message`, backed by
  `fixture_inspection::candidate_suite_paths`). That lookup has more than one
  cause, so do not read it as proof of any single one: the build may have
  written its output elsewhere, `debug/build` may be unreadable, or the build
  may have produced no suite at all. Distinguish them from the operation and
  error the lookup reports, not from the fact that it failed.
- Every fixture `cargo` and `cargo kani` command goes through
  `test_helpers::run_fixture_command`, which holds the cross-process lock and
  applies `DEFAULT_FIXTURE_COMMAND_TIMEOUT` (540 s, overridable through
  `THEOREMC_FIXTURE_COMMAND_TIMEOUT_SECS` and clamped by the 1140-second
  per-test budget). ADR-0020 and the fixture-command section below record the
  detail. `hermetic_cargo` (`tests/common/hermetic_cargo.rs`) prepares a
  fixture's Cargo command from the manifest directory, the shared target and
  the Cargo home. A plain build additionally sets `CARGO_BUILD_BUILD_DIR` to
  the shared target so build-script output stays where the lookup reads it: the
  crate-internal `hermetic_cargo_build` wrapper does this, and the
  `theorem_file_macro_bdd` runner sets the same variable on its own
  `cargo build` command. It must never be set for `cargo kani`, which keeps its
  own build directory under `<target>/kani` and fails if one is imposed.
- Fixture sources are not placed in `$TMPDIR`: `FixtureCrate::new` creates each
  fixture with `tempdir_in` under the shared target's `sources` directory
  (`ensure_shared_target_sources_dir`), so `cargo clean` removes them. Exporting
  `TMPDIR` therefore does not relocate a fixture root; a reproduction that
  needs a different fixture location must change `CARGO_TARGET_DIR` (and thus
  the shared target), or the sources directory, instead. `TMPDIR` still governs
  unrelated temporary files a test creates with `tempfile`, so set it only when
  reproducing a failure in one of those.
- A local gate that exempts a test by name is a local expedient, never a
  repository policy. Do not mirror such an exemption into
  `.config/nextest.toml`, the `Makefile` or `.github/workflows/`: CI must keep
  running every test, including the four fixture tests named in issue #143
  (`multiple_theorem_files_compile_in_deterministic_suite_order`,
  `existing_theorem_files_are_discovered_recursively`,
  `non_theorem_files_do_not_participate_in_discovery` and
  `a_valid_theorem_file_exposes_a_kani_proof_harness`).
- Tests that start a child `cargo` or `rustc` (the fixture suites, the core and
  macros crates' trybuild suites, and the `rustc` compile-fail unit test) run
  in the `nested-cargo-builds` nextest group (`.config/nextest.toml`), one at a
  time, with an explicit `slow-timeout` and a `global-timeout` for the run. Add
  a new test of that kind to the group's filter. The group is defence in depth
  beside the lock, not a substitute for it: it does not cover a direct
  `cargo test --test theorem_file_macro_bdd` run, which `make kani` uses.
- `make test` warms the workspace's trybuild projects before nextest runs: it
  compiles and runs `expand`, `compile_fail`, and `construction_contracts`
  outside the timer, so nextest does not pay for a cold trybuild build. Add a
  new trybuild suite to that warm-up step and to the nested-build group.
- To inspect the resolved group membership by hand, run
  `cargo nextest show-config test-groups`. It rebuilds the workspace metadata,
  so it is not run from a test.
- A host that ran the suites before this change may still hold fixture crates in
  `/tmp` from runs that were killed before the `TempDir` destructor ran. This
  command lists **candidates**, not directories known to be safe to remove:

  ```sh
  find /tmp -maxdepth 1 -type d -name '.tmp*' -exec test -d '{}/theorems' ';' -print
  ```

  Before removing anything, stop every test run that could be using those
  paths, and confirm each candidate. A theoremc fixture's `Cargo.toml` names a
  package beginning `fx_` (the fixture renames its package for the shared
  target) and its `build.rs` calls
  `theoremc_build_support::prepare_build_script`. Do not use `Cargo.lock`
  equality as part of the test: the copied lock is only a seed, and a fixture's
  lock can differ from the workspace's after a build. Another application's
  temporary directory can satisfy the listing without being a fixture.
- The macros crate's trybuild suite stages its `.theorem` fixtures into the
  project trybuild generates. Both trybuild and the staging step resolve the
  target directory from `cargo metadata`'s `target_directory`, so the two agree
  without either reading `CARGO_TARGET_DIR`; staging then copies each fixture to
  `<target>/tests/trybuild/theoremc-macros/tests/expand/`. A new fixture
  document is added to `STAGED_FIXTURES` in
  `crates/theoremc-macros/tests/expand.rs` as well as to the fixture directory,
  or the expanded macro will not find it.
- Integration tests under `tests/` are separate crates and inherit
  package lint policy. Note that `expect_used = "deny"` fires in integration
  tests but not in `#[cfg(test)]` modules.

#### Theorem-file fixture consumers

`tests/theorem_file_macro_bdd/fixture_crate.rs` builds temporary consumers for
the generated Kani gate. `FixtureCrate::new` creates the default consumer,
which does not register `cfg(kani)`. `FixtureCrate::new_for_consumer` takes a
`ConsumerCfgRegistration`: `Registered` declares `check-cfg` for `cfg(kani)`
and proves the generated `allow(unexpected_cfgs)` stays silent when the `cfg`
is expected; `Unregistered` proves the same gate still suppresses the warning
when it is unexpected.

Consumer builds with warnings denied go through
`cargo_runner::cargo_run_denying_warnings`, which replaces the old `cargo_run`.
It composes the development build standard, the inherited flags, and the final
`-D warnings` as one encoded argument list. Inherited `--cap-lints` entries and
`allow` flags (`-A`, `--allow` and their joined spellings) are dropped, because
either would survive the denial; inherited `--force-warn` entries, which cannot
be overridden, and `@file` response arguments, which are expanded after the
filter, fail the build before Cargo starts. The reader treats
`CARGO_ENCODED_RUSTFLAGS` as authoritative whenever it is present, including an
empty value, and falls back to the space-separated `RUSTFLAGS` only when it is
absent; a non-Unicode value in the selected variable is an error naming it, so
an unreadable flag set fails the scenario instead of weakening it.

#### Lint-policy contract support

`tests/lint_policy_contract_support/` holds the manifest reader and data used by
`tests/lint_policy_contract.rs`. `baseline.rs` records the Netsuke baseline,
the Clippy 1.89 category of every denial, and the group-membership resolvers;
`policy.rs` parses `Cargo.toml` and `clippy.toml` and resolves effective lint
levels; `precedence.rs` holds the named precedence cases; and
`precedence_proptest.rs` holds the generated order-independence and
`forbid`-preservation properties. The `toml` dev-dependency (upstream's 0.8.23)
parses those documents, so changing the policy tables does not require editing
a text fixture.

`reference_provenance.rs` is a test-local child module of
`reference_selection.rs`; its `pub(super)` `Provenance::assert_reported` helper
is available only to the parent test module. It expands a fixture expected to
fail, compares all five expected values for exact equality with the typed
`MacroExpansionError::ConflictingActionSignature` fields, and checks each value
as a substring in the rendered message. It returns the whole rendered message
so reference-selection cases can compare diagnostics across fixtures.

### 3.4 File size limits

No single code file may exceed 400 lines. When a module and its tests grow
beyond this limit, extract tests into a sibling `*_tests.rs` file using the
`#[path = ...]` attribute.

### 3.5 Dependency requirements

Use Cargo's default caret-compatible version requirements for third-party
crates, but spell the lower bound as an explicit patch version such as
`1.11.0`, not a broad major-only or minor-only floor such as `1` or `0.2`. When
tightening a manifest requirement to match this policy, prefer the version
already resolved in `Cargo.lock` and avoid `cargo update` unless Cargo requires
the lockfile to change.

There is no `[workspace.dependencies]` table. Each manifest declares its own
pinned version, and shared third-party crates repeat the same version string
across the manifests that need them.

#### 3.5.1 `&str`-backed newtype wrappers

Thin `&'a str` wrappers such as `FixtureName`, `ExpectedFragment`, and
`YamlKey` derive `the_newtype::Newtype` plus `derive_more`'s `From` and `Into`
rather than repeating a `new`/`as_str` pair. The shared `schema::StrNewtype`
trait carries one blanket implementation over
`Newtype<Inner = &'a str> + From<&'a str> + Into<&'a str> + Copy`, so a new
wrapper needs three derives and nothing else:

```rust
#[derive(Debug, Clone, Copy, Newtype, From, Into)]
pub struct MyWrapper<'a>(&'a str);
```

Bring `StrNewtype` into scope wherever `new` or `as_str` is called. Because
`the-newtype-macros` resolves the trait path through `proc-macro-crate`, any
crate that derives `Newtype` must also depend on `the-newtype` directly; a
transitive dependency is not enough.

`newt-hype` is not suitable for these wrappers. Its `newtype!` macro emits a
type alias for a shared generic base struct, which collapses distinct wrappers
into one type and exposes `inner` instead of `as_str`.

Wrappers over other borrowed text work the same way. `YamlLine` in
`schema::loader_decode_location` wraps one line of the source document and
carries the line classifiers (indentation, section headers, mapping keys) as
methods. Where a module threads the same `&str` parameter through many helpers,
prefer a wrapper whose methods answer the questions the module keeps asking;
this both names the domain concept and keeps the module's string-argument ratio
low enough for the CodeScene advisory gate.

#### 3.5.2 `syn` version alignment

Every direct `syn` requirement in the workspace is pinned to the same version,
currently `3.0.3`, and the pinned `prettyplease` is the release built against
it, currently `0.3.0`. The two move together: `prettyplease` is not a
`syn`-generic library, so `prettyplease::unparse` accepts only the `syn::File`
of the `syn` release it was compiled against. A workspace that satisfies the
preprocessor with one major and the printer with another produces two distinct
`syn::File` types and fails at the call site with
`error[E0308]: mismatched types` and the note "there are multiple different
versions of crate `syn` in the dependency graph". Bumping one without the other
is therefore never a patch-level change.

Alignment is a per-crate property, not a workspace-wide one. Transitive
dependents still pull their own `syn` onto the graph, and that is expected:
`derive_more-impl`, `thiserror-impl`, `rstest_macros`, `googletest_macro`,
`rust-embed-impl`, `displaydoc`, and `tracing-attributes` all build against
`syn 2`, while `the-newtype-macros` builds against `syn 1`. Those copies are
internal to each proc macro, and their duplicate `syn::File` types never meet
ours, because a proc macro consumes and emits token streams rather than sharing
an AST with its caller. Only a direct `syn` requirement that meets
`prettyplease::unparse` in the same crate has to agree with the pinned
`prettyplease`.

When changing the pinned versions, edit every direct requirement together,
regenerate `Cargo.lock`, and rebuild. `cargo tree -i syn@<major>` reports which
crates still resolve a `syn` major other than the pinned one, and confirms that
the survivors are transitive; `cargo tree -i syn` alone is ambiguous while more
than one major is present. The `theoremc-macros` `insta` golden snapshot
catches an accidental change in printed output across the upgrade.

### 3.6 Extending the build system

To add new build-time discovery or generation:

1. Add the logic to `crates/theoremc-build-support` (or a new sibling module)
   and keep it testable without spawning Cargo.
2. Expose the narrow internal API from `theoremc-build-support` and wire it
   into `build.rs` as a normal build dependency.
3. Add direct unit tests covering edge cases (missing directories,
   permission errors, deterministic ordering).
4. Add behavioural tests in `tests/` using temporary fixture crates when
   the feature interacts with Cargo's build-script protocol.
5. Update `docs/theoremc-design.md` §7 and this guide.

The current implementation keeps discovery and suite writing in
`crates/theoremc-build-support`; the root `build.rs` adapter emits cfg and
rerun metadata from `BuildScriptOutput`. Task 3.2.1 keeps the generated
`theorem_file!("...")` callsite unchanged, while the hidden
`__theoremc_generated_suite` module in `src/lib.rs` imports the real proc macro
re-exported by the root facade.

The live workspace split is:

- `crates/theoremc-core` for shared schema, mangling, and collision logic,
- `crates/theoremc-build-support` for build-time discovery and suite generation,
- `crates/theoremc-macros` for proc-macro expansion, and
- the root `theoremc` crate for the public API plus build integration.

#### 3.6.1 `theoremc-core` and proc-macro boundary

The following items are exported from `theoremc-core` and form the stable
internal interface between the core library and the proc-macro crate:

**Table:** `theoremc-core` stable internal API

| Symbol                                | Kind   | Purpose                                                                                                                                                            |
| ------------------------------------- | ------ | ------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| `load_theorem_file_from_manifest_dir` | `fn`   | Opens a crate-relative `.theorem` file via `cap_std`, validates it through the shared schema loader, and returns one `TheoremDoc` per YAML document                |
| `TheoremFileLoadError`                | `enum` | Typed error covering all failure modes: `OpenManifestDir`, `InvalidTheoremPath`, `ReadTheoremFile`, `EmptyTheoremFile`, `InvalidTheoremFile`                       |
| `collision::referenced_types`         | `fn`   | Returns distinct Rust type strings referenced by `Forall`, `Actions.params`, and `Actions.returns` in deterministic first-seen order, with canonical deduplication |

The proc-macro crate exposes the companion expansion boundary:

**Table:** `theoremc-macros` stable internal API

| Symbol          | Kind         | Purpose                                                    |
| --------------- | ------------ | ---------------------------------------------------------- |
| `theorem_file!` | `proc macro` | Expands validated theorem documents into generated modules |

`theorem_file!` must fail macro expansion with the diagnostic rendered from the
shared loader error when the path is invalid, the file cannot be read, the file
is empty, or schema validation fails. It must call
`load_theorem_file_from_manifest_dir` for IO, path validation, and schema
diagnostics rather than re-implementing those behaviours locally.

If a theorem document omits `Evidence.kani`, the macro fails expansion with
`MissingKaniEvidence` for that theorem rather than generating a harness stub.
The generated Kani module remains behind `#[cfg(kani)]`, and each harness gets
its `#[kani::proof]` and `#[kani::unwind(n)]` attributes from the validated
Kani evidence for that theorem document.

The mutual invariant is that `TheoremFileLoadError` variants are the canonical
error types at the macro/runtime boundary. The proc macro may render those
errors into compile diagnostics, but it must not introduce a parallel taxonomy
for theorem-file loading failures.

When theorem expansion behaviour changes, prefer testing it in two layers:

1. direct proc-macro unit tests in `crates/theoremc-macros`, and
2. fixture-crate behavioural tests in `tests/theorem_file_macro_bdd.rs`.

#### Checking the generated harnesses with Kani

`theorem_file!` emits `#[kani::proof]` harnesses under `cfg(kani)`. Today each
harness body is empty, because step lowering is not implemented, so what Kani
checks is that the emission is valid Kani input: the module compiles under
Kani's toolchain, every harness is discovered, and each carries an accepted
`#[kani::unwind(N)]`. Two scenarios in `tests/theorem_file_macro_bdd.rs` cover
this: `kani_lists_the_generated_proof_harness` runs `cargo kani list` over a
one-theorem file, and `kani_verifies_every_generated_harness` runs `cargo kani`
over a two-theorem file with unwind bounds 3 and 1 and requires
`2 successfully verified harnesses, 0 failures`.

Both scenarios skip when `cargo-kani` is absent, so a developer without Kani
still gets a green `make test`. With `THEOREMC_REQUIRE_KANI=1` they fail
instead of skipping. `make kani` sets that variable and runs exactly these
scenarios by name (and fails if either did not run), and
`.github/workflows/proofs.yml` runs `make kani` on pull requests that touch the
generator and weekly. `make install-kani` installs the Kani release in
`tools/kani/VERSION` through the `rust-prover-tools` revision in
`tools/rust-prover-tools/REF`; CI uses the shared `install-prover-tools` action
instead.

No negative fixture is checked yet: with empty bodies no harness can fail. When
step lowering lands, add a theorem whose assertion is false and whose `expect`
is `FAILURE`, run it through Kani, and require the failure.

### 3.7 CodeScene coverage publication

Main owns CodeScene. `.github/workflows/coverage-main.yml` is the one
publisher: on each push to `main` it measures coverage, writes the ratchet
baseline, and uploads the report. Pull requests measure coverage in `ci.yml`
and ratchet it against that baseline, but never contact CodeScene. The shared
uploader verifies the `cs-coverage` archive against a committed digest, so the
artefact is pinned. What cannot be pinned is the CodeScene API the tool calls,
and the tool refuses to run when that API's answers change shape. Moving the
call to `main` keeps such a change off every pull request's critical path.

- The pull-request lane sets `with-ratchet: "true"` and
  `publish-artefact: "false"`, and holds no CodeScene step, client, host, or
  credential. The rule covers every workflow a pull request can start,
  including local reusable workflows those workflows call. A local composite
  action runs in its caller's job, but the contract reads workflow files only,
  so any step running one in either closure is reported rather than read as
  compliant.
- The publisher's check step runs one exact command,
  `echo "available=${{ secrets.CS_ACCESS_TOKEN != '' }}" >> "$GITHUB_OUTPUT"`,
  and carries nothing but a name and an id. The upload step runs only when that
  output is `true` and the ref is `refs/heads/main`, and passes the secret
  straight to the uploader's `access-token` input. No `env` block holds the
  token, because the uploader is a composite action that hands its step's `env`
  to the nested steps it runs.
- The publisher's concurrency group is
  `${{ github.workflow }}-${{ github.ref }}`, never cancelled. Runs for `main`
  never overlap, and a newer trigger replaces an older pending run rather than
  queueing behind it. GitHub does not promise to start runs in trigger order,
  so this does not guarantee commit order. A manual re-run of an older run
  keeps its SHA and its run id: it republishes that commit's coverage to
  CodeScene, but replaces no ratchet baseline unless the original run saved
  none.
- No workflow names the retired installer digest, `installer-checksum` or
  `CODESCENE_CLI_SHA256`.
- Merges made by the Dependabot automerge workflow with `GITHUB_TOKEN` fire no
  push, so they reach the publisher only through a later push or a dispatch.
- A dispatch that replaces a pending push uploads the same or a newer commit.
  generate-coverage saves the baseline only on a push, so the baseline can lag
  by more than one commit until a later push saves it.

`make test-workflow-contracts` holds this shape over the repository's own
workflows by running `cv005-contracts check`, the shared contract library in
`leynos/shared-actions` (`packages/cv005-contracts`), from a full commit named
by `CV005_CONTRACTS_REF` in the Makefile; CI runs it in a "Check the CV-005
contracts" step after setting up uv. A fix to the rules is therefore a pin
bump. The target needs `uv`, which fetches the Python 3.13 the library runs
under. The repository's parameters are in `.github/cv005.toml`: its
`repository` name and the `[selection]` the baseline measures, which the
publisher's generator must carry and every pull-request lane must match. The
library's own suite proves each rule refuses the shape it exists to refuse, so
this repository keeps no copy of the readers or the refusal cases. Workflows
are read strictly: a duplicate key, or a workflow declaring both a quoted and
an unquoted `on` key, is refused rather than silently resolved, and a reading
failure exits 2 rather than passing.

### 3.8 `cargo theorem` application boundary

The [`cargo theorem` CLI foundation](cargo-theorem-cli-design.md) adds a
dedicated `crates/cargo-theorem/` application package. Its initial registered
command is `context --json`; later roadmap slices add operational commands. The
package owns the Cargo external-subcommand entry point, OrthoConfig command and
configuration types, dispatch, application rendering, and exit-code mapping.
Reusable theorem, project, execution, and report services remain in library
packages rather than moving into the CLI, with one recorded exception:
workspace and package selection lives in `cargo-theorem` because every consumer
is a CLI command and build scripts obtain their package from
`CARGO_MANIFEST_DIR`
([ADR-0014](adrs/adr-0014-workspace-and-package-selection.md)). Move that
module into a library if a package other than `cargo-theorem` needs it.

The `cargo-theorem` package uses `ortho_config` and `cargo-orthohelp` 0.12.0.
The CLI's `agent_context.rs` passes the shared documentation IR directly to
cargo-orthohelp's `bridge_ir_to_agent_context`; the bridge is fallible, and a
failure is reported as an internal exit-class-10 error rather than a
configuration error. [ADR-0016](adrs/adr-0016-adopt-orthoconfig-v0-12-0.md)
records the upgrade. Keep both dependencies in the application package. The
facade, `theoremc-core`, `theoremc-macros`, and build-support crates remain
configuration-free and do not depend on application configuration, but every
package now declares the same Rust 1.89 MSRV. CI and local validation run one
workspace check:

```console
RUSTFLAGS="" cargo +1.89 check --workspace --all-targets --all-features --locked
```

The empty `RUSTFLAGS` matters: repository Cargo configuration carries the
nightly-only `-Zthreads=8`, which stable Rust refuses before checking a
package. An assigned `RUSTFLAGS` displaces the configuration's flags, so the
empty assignment allows the stable checks to run without the nightly-only
setting.

`make check-agent-native` runs `cargo orthohelp` over the package, so install
the tool at the dependency version:

```console
cargo install cargo-orthohelp --version 0.12.0 --locked
```

CI installs and caches the same version.

Configuration, CLI parsing, and process error handling belong to
`crates/cargo-theorem`. Its OrthoConfig-derived types resolve files, profiles,
environment, and selected command settings before handing validated values to
application services. The application resolves the file chain once because
OrthoConfig 0.12.0's selected-subcommand helper cannot consume the canonical
`theoremc.toml` filename or explicit `--config` path. An application-owned
`SelectedSubcommandMerge` adapter passes only the selected `cmds.<name>` values
from that resolved chain. Tests inject `MapEnv` and explicit file sources
rather than changing the test process environment. The `cargo-theorem` entry
point uses a single `theorem` subcommand wrapper so Cargo dispatch and direct
`cargo-theorem theorem ...` invocation share one parser. Do not add OrthoConfig
or `ortho_l10n` to the facade or reusable theorem crates.

Version 0.12.0 requires a supplied non-empty explicit selector to resolve even
when an automatic candidate also loads, deep-merges sibling nested environment
variables, rejects a scalar parent that overlaps an object child, preserves
explicit command-line values equal to the built-in default, and bounds an
`extends` chain at 64 files. The migration tests in
`crates/cargo-theorem/src/config_migration_tests.rs` and the entry-point
subprocess suite exercise those behaviours through the derived loader.

`crates/theoremc-runner/` owns the command-execution abstraction and the
backend-provider contract that design §12.1 describes. It is the only
production process-creation path in the workspace: every child is built from an
argument vector, with one deadline, bounded stdout and stderr retention, and
reaping. A child that cannot be signalled or reaped within the cleanup grace
produces `CommandError::Cleanup`, distinct from other process-management
failures; [ADR-0015](adrs/adr-0015-command-runner-cleanup-guarantee.md) records
the guarantee and its qualification. Pipe readers that remain blocked after the
shared two-second grace are detached and hold at most their stream limit until
the holder exits; that is acceptable only for the one-shot commands this slice
runs. [ADR-0017](adrs/adr-0017-backend-provider-contract-and-bookend-capture.md)
records the provider contract, bookend capture, and protected-input binding
that roadmap 4.4.1 adds to the same runner; do not add a second runner or a
compatibility layer.

A request is a `CommandRequest`: a `CommandSpec`, an optional
`ProtectedInputChannel`, and an optional `CancellationSignal`.
`CommandRequest::validate` runs before any process is created and rejects, in
order, a raised cancellation signal, a second standard-input declaration, and a
missing, extra, or duplicate binding. Both `SystemCommandRunner` and the
test-support `ScriptedCommandRunner` call it. Until roadmap 4.4.2 adds stdin
delivery, the production runner refuses a valid request that declares a
protected input with `ProtectedDeliveryUnavailable`; `UnsupportedDelivery`
means the request is invalid for every runner.

Providers implement `BackendProvider` and its lifecycle, execution, and replay
traits, depending only on `backend` and the runner's request and output types.
They never touch `std::process` or `crate::system`, plan commands with absolute
UTF-8 programs, and pass every run plan through `validate_run_plan` and every
install plan through `InstallPlan::validate`. The composition root (roadmap
4.4.3) builds the runner, the environment snapshot, the HTTPS-only release
policy, and the providers once. Other crates use the `test-support` doubles
from tests only.

The `test-support` feature exports `ScriptedCommandRunner`, which records each
validated command and the public names of its protected inputs, and
`FakeBackend`, which exercises every capability without reading process-global
state. The runner-contract suite in `tests/runner_contract.rs` runs the same
cases against both runners, and `tests/no_global_state.rs` is the fitness test
for the no-process-global-state rule. Bookend capture keeps the first and last
bytes of an over-long stream under the 16 MiB ceiling. The capture, binding,
and scope kernels are the repository's Verus proofs; §3.9 records the kernel
list, the mirror rule, and `make verus`. Clap, OrthoConfig, and
`cargo_metadata` must never appear in this crate.

The application's `workspace` module turns the common project-command selectors
into one ordered, bounded selection. It runs exactly one
`cargo metadata --format-version=1 --no-deps --offline` per command invocation
through the injected runner, never parses `Cargo.toml` for membership, and
never runs `cargo pkgid`. Resolution depends only on the selectors, the injected
`CARGO` value, and the caller's start directory, so it runs before
project-scope configuration discovery; the resulting workspace root is what
locates `theoremc.toml`. Later commands reuse the module only through
`resolve_selection`, `PackageSelection::require_single`, and the two selector
argument structs, and call `resolve_selection` once per invocation. The
`diagnostic` module is application-level, not workspace-specific, so future
`backend.*` and `run.*` codes share one code-to-exit-class table.

Backend integration uses narrow ports. Backend lifecycle concerns (discovery,
resolution, installation, and health checks) must remain separate from backend
execution and replay concerns. A shared command-runner abstraction owns
argument-vector process creation, timeout and cancellation handling, output
capture, and test doubles; providers supply backend-specific plans and parsers.
Public backend arguments remain ordinary argument-vector values. Secret inputs
must not be accepted through CLI input or placed in process argv: providers
declare them separately and supply them through an injected protected channel.
Only redacted references to those inputs may be displayed, logged, or persisted.

Build integration belongs to the reusable `theoremc-build` boundary. It owns
theorem discovery, suite rendering, and the planned Cargo manifest and
`build.rs` integration services. The injector may update a project, while
`build-script run` calls the reusable service directly. Commands that invoke
Cargo, such as `check --compile` and `run`, execute the package's normal
`build.rs`; their plans and context must make that side effect explicit.

The CLI's caller-facing contract is documented separately from its design. The
[`cargo theorem` user's guide](cargo-theorem-cli-users-guide.md) is the
task-oriented guide for installation, project initialization, theorem creation,
checking, backend management, execution, reports, JSON output, exit classes,
and migration from `rust-prover-tools`. It states its proposed status until the
commands it describes ship. The design document remains the normative source,
and the guide defers to it on any conflict.

Observability follows the workspace-wide `metrics` and `tracing` policy. The
CLI design fixes the metric names, kinds, and label sets, and requires a
matching `describe_*` declaration for each. Metric labels are drawn only from
closed enumerations the CLI or a provider descriptor controls; run IDs, paths,
theorem IDs, and raw error text are event fields, never labels. Libraries emit
instrumentation but never install global subscribers or recorders.

#### Message catalogues

`crates/cargo-theorem/locales/<tag>/messages.ftl` holds one Fluent catalogue
per locale. The binary does not load them yet: `cli.rs` still builds a
`NoOpLocalizer`, and locale negotiation is a later slice. The catalogues are
held to the command definitions by the tests in
`crates/cargo-theorem/src/cli_tests/catalogues.rs`, which load each file
through OrthoConfig's `FluentLocalizer`.

Those tests make the catalogues part of every change to command help:

- Adding, removing, or renaming a command or option changes the derived
  message keys. Add or remove the key in every catalogue in the same commit.
- Rewording a doc comment that Clap turns into help changes the compiled
  English text. Update `en-GB` to match it exactly, update `en-US` to match it
  in United States spelling, and revise every translation.
- A spelling that differs between the two English catalogues must be listed
  in `OXFORD_TO_US_SPELLINGS` in the test module.

The [translator's guide](translators-guide.md) owns the catalogue mechanics and
explains each test. The [localization glossary](localization-glossary.md) owns
terminology, and the [localization style guide](localization-styleguide.md)
owns voice and writing mechanics.

The catalogue tests use three test-only dev-dependencies: `fluent-bundle`
0.16.0 and `fluent-syntax` 0.12.0, which parse each catalogue and check the
bundle in `cli_tests/catalogue_support.rs`, and `regex` 1.13.1, which
classifies script letters in `cli_tests/catalogue_scripts.rs`. They are
dev-dependencies only and never part of the binary.

The test helpers in `cli_tests/catalogue_support.rs` and
`cli_tests/catalogue_scripts.rs` are private to those tests; they are not a
loader for production code, which must build its localizer at the composition
root when the runtime is wired. `is_letter_of_locale_script` in
`catalogue_scripts.rs` is private to the catalogue tests. A new right-to-left
locale needs a matching script arm there;
[section 7 of the translator's guide](translators-guide.md#7-adding-or-updating-a-locale)
lists the full steps.

### 3.9 Formal verification with Verus

Three kernels are proved with Verus:

- `verus/capture_accounting.rs` proves the bookend capture accounting that
  design §8.6 describes. Every overflow policy (`Fail`, `Truncate`, and
  `Bookend`) runs through one kernel: a retained prefix, a lazily grown ring
  tail, and a saturating `bytes_seen` total.
- `verus/protected_binding.rs` proves the protected-input binding kernel that
  design §§11.3 and 16 require: every declaration binds exactly once, every
  supplied key is covered on success, and a missing, extra, or duplicate
  reference is rejected before any process starts.
- `verus/scope_kernel.rs` and its submodules prove the harness plan's flat
  binding-scope kernel described in design §8.6: the scan over arbitrary finite
  sequences accepts exactly the well-formed sequences and reports the exact
  first violation, including its local kind and first undefined-use position.
  The proof also preserves the scan result under independent injective binding
  and identity renamings.

Run `make verus` to verify the proof root `verus/runner_contract.rs`. It is
deliberately outside `make all`, `make test`, and `make lint`, because it needs
the pinned Verus download installed by `make install-verus`. The ordinary test
gate instead runs `crates/theoremc-runner/tests/verus_mirror.rs`, which fails
when a marked production body and its Verus mirror differ after comments are
removed, whitespace is collapsed, and validated proof-only `// ghost` lines are
dropped. The normalizer rejects executable statements tagged `// ghost`, any
unmarked line inside a proof block or invariant clause, and executable text
after a closed proof block, ghost assertion, ghost binding, or invariant line.

The mirror rule: put a production kernel body between `// MIRROR-BEGIN <name>`
and `// MIRROR-END <name>`, use the same markers around the Verus `exec fn`
body, and tag every proof-only line in the mirror with `// ghost`. A proof may
declare submodules (`verus/capture_accounting/tail.rs`,
`verus/protected_binding/scan.rs`, and `verus/scope_kernel/`) to keep each file
below 400 lines; the tripwire names the source file that holds each marked
kernel. The checker covers marked executable bodies only, not signatures, data
definitions, callers, or adapter semantics. Verus files contain no `assume`,
`admit`, or `#[verifier::external_body]`. The pins and their archive digest
live in [`tools/verus/`](../tools/verus/README.md), and
`.github/workflows/verus.yml` runs the proofs in CI. Because the branch ruleset
requires only `build-test`, that required lane also detects changes to covered
proof paths and runs the pinned `make install-verus` and `make verus` targets,
so a PR touching them cannot merge without a passing proof.

Kani remains reserved for generated harnesses (`make kani`); the kernels'
proofs need unbounded reasoning over chunk sequences and declaration lists,
which a bounded model check cannot give.

### 3.10 Roadmap and ExecPlan conventions

[`docs/roadmap.md`](roadmap.md) uses the roadmap grammar that `mapsplice`
edits. Phases are `## N.` headings, each opening with a falsifiable `Idea:`;
steps are `### N.M.` headings that state the question the workstream answers;
and tasks are `- [ ] N.M.K.` checklist items. Content before the first phase,
such as the sources and sequencing rules, is preamble. No unnumbered heading
may follow the first phase.

Each task records its dependencies in one nested bullet that begins with
`Requires`, listing task anchors (`4.2.1`) or step anchors (`4.2`) separated by
commas. Do not use ranges such as `4.1.1-4.1.3` or prose such as "phase 4",
because `mapsplice` neither expands ranges nor resolves prose. Design citations
follow on a `See` bullet with `§` section references, and observable acceptance
criteria on a `Success:` bullet. Keep the word `Requires` out of other bullets
so that only dependency clauses are rewritten.

Make structural edits with `mapsplice insert`, `replace`, `delete`, or `append`
rather than by hand, so dependent `Requires` anchors are renumbered and
dangling dependencies fail closed. Preview to standard output, review the diff,
then apply with `--in-place`.

Name the ExecPlan for a roadmap task `docs/execplans/N-M-K-<slug>.md` and title
it `Task N.M.K: <summary>`. When a restructure renumbers a task with a live
ExecPlan, rename the file, retitle it, and update its index entry in
[`docs/contents.md`](contents.md). Completed ExecPlans keep their historical
bodies; only the filename and title follow the roadmap.

## 4. Filesystem and path conventions

The crate uses `cap_std` and `camino` in place of `std::fs` and `std::path` for
capability-oriented filesystem access and reliable UTF-8 path handling. New
filesystem code should follow this convention.

Discovered theorem paths are normalized to forward-slash crate-relative form
(`theorems/nested/example.theorem`) regardless of host platform separator. This
normalization is important because downstream name mangling rules assume stable
path identity.

String-level path formatting that feeds proc-macro expansion or fixture Cargo
manifests belongs in `theoremc_core::path_format`. Use
`normalize_path_separators` instead of open-coded `replace('\\', "/")`, and use
`toml_basic_string_value` when writing a normalized path into a TOML basic
string. `test_helpers::toml_path` rewrites separators only on a Windows host:
on Unix a backslash is an ordinary filename character, so replacing it there
would point a fixture dependency at a different directory.
`toml_path_on_windows` exposes the Windows rule so it can be tested on any
host. Keep filesystem validation in `theorem_file.rs` behind the named path
violation classifier so tests can assert the rejected path class rather than a
single opaque invalid-path boolean.

## 5. Lint and error handling policy

- Clippy warnings are denied (`-D warnings`).
- `missing_docs = "deny"` requires doc comments on all public items.
- `expect_used` and `unwrap_used` are denied in production code.
- Prefer `thiserror`-derived error enums for any condition callers might
  inspect. Use `eyre::Report` only at the application boundary.
- Lint suppressions must be tightly scoped and include a reason string.

## The build standard

Development, test, lint, and typecheck builds use the parallel `rustc` frontend
(`-Zthreads=8`) and, on Linux, the `mold` linker (`-Clink-arg=-fuse-ld=mold`).
These are defaults in `.cargo/config.toml`, which Cargo discovers on its own,
so a bare `cargo build` gets them. `mold` ships for Linux only, so the linker
flag lives in a Linux-only table and macOS and Windows keep their platform
linker. Cargo selects one `rustflags` source rather than merging them, so every
source repeats the same flags apart from the linker.

An assigned `RUSTFLAGS` replaces the configuration's flags, so the Makefile
recipes that set it compose the standard's flags onto any inherited value (CI's
`setup-rust` exports one). Two builds are deliberately excluded: coverage
assigns `RUSTFLAGS` without the fast flags, because a measurement should not
depend on them, and the release recipe and workflow keep the platform linker,
because they assign `RUSTFLAGS` (even an empty value displaces the
configuration). Cargo has no per-profile `rustflags`, so a direct
`cargo build --release` takes the configuration's flags unless `RUSTFLAGS` is
assigned too.

On Linux, install `mold` before building: the configuration names it, so a
build without it fails at link time. CI installs it through `setup-rust`'s
`install-mold` input. `tests/build_standard_contract.rs` holds the standard. It
reads the configuration sources, the commands `make -n` prints for each
development target on a Linux host and a macOS host (each keeping the caller's
own `RUSTFLAGS`) and for the release target (the coverage exclusion is checked
in the workflow steps) on a Linux host, and the `setup-rust` steps of the CI
workflows (each must pass `install-mold`), so a flag lost through a recipe or
workflow edit fails there. The decision is recorded in
[ADR-0005](adrs/adr-0005-adopt-the-rust-build-standard-for-development-builds.md).
The contract runs `make -n`, so a direct `cargo test` command requires GNU
make to be available on the `PATH`. It fails when `make` is missing instead of
skipping, so a missing tool cannot read as a pass.

### Cranelift

Exception: Cranelift is not the development-profile backend. The estate adopts
it only where the full suite passes under the backend in CI's environment; a
green run on one host is evidence, not adoption. The suite has not been shown
to pass under it: measured on 2026-10-02, on the pin then in use
(`nightly-2026-01-30`) and on one host, four tests fail under LLVM there as
well and one more under Cranelift, so that run is not comparable to CI.
Re-measure the whole suite under both backends at the recorded review date
below, rather than at every toolchain bump.

The poisoned-mutex test for `recover_mutex_guard` in
`tests/theorem_file_macro_bdd/cargo_runner.rs` was removed: it exercised only
the one-line `unwrap_or_else(PoisonError::into_inner)` recovery and needed
unwinding (`catch_unwind`). The rustup Cranelift component does not support
that: measured in another repository on `nightly-2026-11-10`, `catch_unwind`
failed to catch and a panic on a spawned thread aborted with "failed to
initiate panic, error 5". This repository confirmed it independently on
2026-11-17, on a later pin; the measurement is recorded below. This claim is
about that component build, not about Cranelift in general. No test in the
repository now calls `catch_unwind` directly. The one `#[should_panic]` test,
`duplicate_step_names_are_rejected` in `tests/spelling_gate_contract.rs`,
remains, and it relies on the test harness's own panic handling. The one helper
thread, in `src/arg_lowering_rustc_deadline.rs`, returns a `Result` rather than
panicking, so the current suite is not expected to abort.

Recorded state: on 2026-11-17, on the pin then in use (`nightly-2026-11-16`)
with the `rustc-codegen-cranelift-preview` component installed, a probe crate
with no dependencies was built and run under `-Zcodegen-backend=cranelift` with
`[unstable] codegen-backend = true`. A plain unit test passed, and so did a
`#[should_panic]` test, so the backend does compile and run code.
`std::panic::catch_unwind` around a panic in a closure did not catch it: the
panic escaped and failed the calling test, and around a panicking function item
it behaved the same. Joining a spawned thread that panicked aborted the whole
test process with `fatal runtime error: failed to initiate panic, error 5`
(SIGABRT, with no test summary printed). The same probe passed every case under
the LLVM backend on that toolchain, so the difference is the backend, not the
probe. Adoption is therefore blocked by the component's panic runtime, not only
by individual test failures: a suite cannot rely on `catch_unwind` or on a
panicking helper thread under it. The pin advances by automated dependency pull
requests, almost daily, so this is a snapshot of the pin at that date rather
than a claim about the current one. The review stays deferred to 1 April 2027,
when the whole suite is re-measured under both backends. The decision is
machine-checked by `tests/build_standard_support/cranelift.rs`, which pins
`SELECTED: bool = false`.

### Development build footprint

The development profile sets `incremental = false` and `debug = 0` in
`Cargo.toml`, so a dev build keeps no incremental state or debug information.
To debug, set `CARGO_PROFILE_DEV_DEBUG=true`; to rebuild incrementally, set
`CARGO_INCREMENTAL=1`. `.cargo/config.toml` also sets
`[unstable] embed-metadata = false`, the native Cargo key for nightlies from
2026-07-31.

## Consumer check

`[package.metadata.df12.consumer]` in `Cargo.toml` declares how the crate is
checked as a new dependant would use it: built from its packaged archive, at
`rust-version`, with freshly resolved dependencies. `consumer/canary.rs` is the
program the check builds and runs. It must use the public API and need no
network, credential or fixture.

The check is the `fresh-consumer` action in `leynos/shared-actions`; its README
describes every key. When a feature is added that enables an optional
dependency, or that holds `dependency/feature`, name it in the default set, in
a feature set or in `internal-features` with a reason.

CI runs the check in `.github/workflows/fresh-consumer.yml`, on every pull
request that changes more than documentation, and weekly, because a
dependency's release can break a consumer with no change here. A failed weekly
run raises an issue. The check is not required for merging.

`cargo-theorem` uses `cargo_metadata` 0.19. Version 0.22 and later depend on
`cargo-platform` 0.3, whose newest releases need a later Rust than 1.89, so a
fresh resolution fails. Dependabot ignores those versions. Lift the ignore when
the declared `rust-version` allows.

## YAML lint

`make lint` runs `make yamllint` and `make actionlint` as prerequisites.
`make yamllint` runs `yamllint --strict` over every tracked `.yml` and `.yaml`
file, reading `.yamllint.yml`, which extends the estate base
`.yamllint-estate.yml` (a verbatim copy of the concordat canon; do not edit
it). The base ignores Helm chart templates (`**/charts/**/templates/`), so a
tracked file there is passed to yamllint but not checked, and a local `ignore`
in `.yamllint.yml` replaces that entry rather than adding to it. Run it from
the repository root, because yamllint resolves `extends` against the current
directory. `make actionlint` checks the GitHub Actions workflows, accepting the
runner labels in `.github/actionlint.yaml`, and runs ShellCheck over their
`run:` scripts when it is on `PATH`.

Install the tools locally at the versions CI uses:
`uv tool install yamllint==1.38.0`, and the `actionlint` 1.7.12 and
`shellcheck` 0.11.0 release binaries (a package manager's builds can differ and
change what the lint reports). CI installs the same pinned versions with the
`install-yaml-lint` action of `leynos/shared-actions` before it runs
`make lint`. The `YAMLLINT` and `ACTIONLINT` variables name the commands when
they are not on `PATH`.

## Running uv through the helper

Every `uv` call in the Makefile goes through `scripts/uv_gate.py`, a copy of
the helper in
[shared-actions](https://github.com/leynos/shared-actions/tree/main/uv_gate),
with one exception, which does not use the helper: the spelling baseline
requires typos-config-builder at a release tag to be called directly. The
helper cleans the environment, uses the global uv cache, runs offline first,
and goes online at most once, only when uv proves a cache entry, a managed
Python or a Git source is missing. The copy is vendored byte for byte and is
never edited in place: the concordat `uv-gate-baseline` rule audits its digest,
so the repository's file-length and scripting-stack conventions do not apply to
it. This repository has no Python project, so there is no environment to
prepare. A caller's `UV=/path/to/uv` is honoured by putting that uv's directory
on `PATH`, so the executable must be named `uv`. A Git-sourced tool that is not
cached yet needs uv 0.11.28 or newer; with an older uv, running the tool once
with `uvx` warms the cache.
