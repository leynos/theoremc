# Theoremc design specification

Status: draft (design settled for `.theorem` syntax + Kani minimum viable
product (MVP)). Scope: Rust workspace toolchain, compile-time correlation, and
no inline Rust blocks in `.theorem`. Primary audience: Rust engineers who want
behaviour-driven development (BDD)-level legibility for formal checks. Decision
records:

- [Architectural decision record (ADR) 0001](
  adrs/adr-0001-theorem-symbol-stability-and-non-vacuity-policy.md)
- [Architectural decision record (ADR) 0002](
adrs/adr-0002-library-first-internationalization-and-localization-with-fluent.md
)
- [Architectural decision record (ADR) 0003](
  adrs/adr-0003-architectural-boundary-enforcement-for-schema-layers.md)

This specification incorporates several useful structural elements (repo layout
sketch, risk framing, and some diagrams) from the attached Blitzy exploration,
but it treats the most recent design conversation as the source of truth for
the semantics and the “no inline Rust blocks” rule.

______________________________________________________________________

## 0. Normative references (single source of truth)

This document provides architecture-level intent and implementation shape. To
reduce drift risk, normative definitions are centralized:

- `docs/theorem-file-specification.md` is normative for theorem schema, step
  semantics, argument shaping, and evidence fields.
- `docs/name-mangling-rules.md` is normative for action and harness mangling,
  collision checks, and external theorem ID rules.
- `docs/adrs/adr-0001-theorem-symbol-stability-and-non-vacuity-policy.md`
  records accepted rationale and trade-offs.
- `docs/adrs/adr-0002-library-first-internationalization-and-localization-with-fluent.md`
  is normative for localization architecture, diagnostic rendering boundaries,
  and Fluent backend policy.
- `docs/adrs/adr-0003-architectural-boundary-enforcement-for-schema-layers.md`
  is normative for schema layer boundaries and architecture enforcement policy.

- [RFC 0001](rfcs/rfc-0001-semantic-law-templates-over-composable-primaries.md)
  defines accepted schema version 2 laws; assertion-only descriptions below
  refer to the version 1 profile.
- [ADR-0011](adrs/adr-0011-vertical-slice-first-roadmap-sequencing.md) requires
  a working version 1 Kani vertical slice before laws and rich reporting.
- [ADR-0006](adrs/adr-0006-backend-neutral-harness-planning-boundary.md) owns
  the internal shared `HarnessPlan`: version 1 lowering and later semantic Law
  IR converge here before Kani rendering. Schema-to-Kani token emission is not
  the target architecture.
- [ADR-0007](adrs/adr-0007-verus-backend-preservation-invariants.md) preserves
  law meaning, primary identity, backend-indexed evidence, and explicit future
  Verus bindings.
- [ADR-0023](adrs/adr-0023-reusable-theoremc-build-library-and-stable-build-script-boundary.md)
  defines `theoremc-build` as the reusable boundary for theorem discovery,
  suite rendering, and Cargo integration. It leaves the `HarnessPlan` boundary
  in `theoremc-core` as specified by ADR-0006.

The accepted law and planning changes remain pending implementation in
[roadmap steps 5.1 to 5.4](roadmap.md#5-a-working-kani-proof-path-with-explicit-non-vacuity).
The current public schema and raw adapter still contain assertion-only proof
lists. The target contract is normative even where implementation is pending.

Sections 3 and 8 record the current Kani MVP: harness stubs, action and type
probes, and empty harness bodies. Treat these as the starting point for roadmap
step 5.1, not as completion of its real version 1 proof/counterexample gate;
semantic laws remain in step 5.4 after that gate.

Law-reference integration must reuse the existing action-signature comparison
and provenance contract from issue #51. Repeated declarations compare parameter
names in order and parsed Rust types, rather than raw text; conflicts retain
both declaring theorem identities and signature summaries. Extending referenced
actions to law primaries must preserve that first-declaration reference and
those diagnostics. This keeps the law frontend consistent with the established
ordinary action probes.

If wording differs between documents, the normative references above take
precedence.

______________________________________________________________________

## 1. Problem statement and product thesis

Modern agentic tooling and stronger static tooling (types, lints, docs) have
shown a pattern: practices that are too high-friction for teams become widely
adopted when tools absorb the cognitive and workflow cost.

Formal verification in Rust (Kani now; Verus/Stateright later) has historically
failed *adoption* not because it is useless, but because it creates artefacts
that are hard to read, hard to review, and hard to keep in sync with the code.

`theoremc` aims to turn proofs into first-class engineering artefacts with
behaviour-driven development (BDD)-like social ergonomics:

- a theorem is a human-readable claim,
- with explicit assumptions and boundedness,
- tied to typed Rust “actions” (step definitions),
- compiled into verification harnesses on every build,
- and reported in a form engineers can understand and scrutinize.

______________________________________________________________________

## 2. Non-negotiable constraints

1. **`.theorem` files are declarative and approachable.**
   They contain narrative text, variable declarations, assumptions, calls to
   named actions, and assertions-with-reasons.

2. **No inline Rust blocks inside `.theorem`.**
   Any non-trivial logic must live in `.rs` action code so it is linted,
   typechecked, refactorable, and reviewable.

3. **Per-build connectedness (rstest-bdd-style “always connected”).**
   `.theorem` ↔ actions ↔ generated harnesses must stay correlated through
   compilation (not a one-shot CLI scaffold).

4. **YAML parsing uses `serde-saphyr`.**
   `serde-saphyr` is a strongly typed YAML deserializer built on a pure-Rust
   YAML parser (“saphyr”), designed to be panic-free on malformed input and
   avoid unsafe code in the library layer.[^1]

______________________________________________________________________

## 3. High-level architecture

`theoremc` is currently a Cargo workspace composed of:

- a root facade package (`theoremc`) that re-exports public APIs and owns Cargo
  build-script integration,
- a reusable build-integration crate (`theoremc-build`) that owns theorem
  discovery and generated-suite writing,
- a core library (`theoremc-core`) containing schema loading, validation,
  diagnostics, name mangling, collision checks, and theorem-file IO,
- a proc-macro crate (`theoremc-macros`) that embeds theorem compilation into
  normal Rust builds, and
- a small shared test-support crate (`test-helpers`).

Kani harness-stub emission is implemented today inside `theoremc-macros`: the
crate emits the `#[cfg(kani)]` harness module, the `#[kani::proof]` and
`#[kani::unwind(n)]` attributes, and the compile-time action and type probes.
The generated harness bodies remain empty.

Planned components remain in this design as target architecture, not current
workspace members: non-Kani backend emitter crates, a reporter CLI (`theoremd`)
to run verification and produce human/CI reports, and optional enforcement lints
(`theoremc-dylint`) to discourage bypassing. Kani body/step emission —
symbolic bindings, assumptions, invocations, assertions, and witnesses — is
planned as well;
[ADR-0006](adrs/adr-0006-backend-neutral-harness-planning-boundary.md) fixes
the harness-planning seam it must land behind, and
[ADR-0011](adrs/adr-0011-vertical-slice-first-roadmap-sequencing.md) sequences
it.

The “compile-time theorem loader” pattern uses proc-macro expansion each build
to generate harness code. Kani harnesses are functions annotated with
`#[kani::proof]` (and optionally `#[kani::unwind(n)]`).[^2]

### 3.1 Pipeline diagram

The implemented build flow starts with `.theorem` sources and Rust action
modules, passes through Cargo discovery and macro expansion, parses and
validates YAML into core schema types, and emits gated Kani harness stubs,
action probes, and referenced-type probes. The diagram's action resolution,
backend-ready IR lowering, Kani body/step emission, and verification reporting
stages remain planned architecture.

```mermaid
flowchart TD
  subgraph Files["Input files"]
    T["theorems/*.theorem (YAML)"]
    A["src/**/actions.rs (Rust)"]
  end

  subgraph Cargo["Cargo build"]
    BS["build.rs (Cargo metadata adapter)"]
    SUP["theoremc-build (discovery + suite writing)"]
    META["cfg + rerun metadata"]
    INC["include!(OUT_DIR/theorem_suite.rs)"]
    PM["theorem_file!(...) proc macro"]
  end

  subgraph Core["theoremc-core"]
    P["Parse YAML via serde-saphyr"]
    V["Validate schema + expressions (syn)"]
    R["Resolve action paths + arg shaping (planned)"]
    IR["Backend-agnostic IR (planned)"]
  end

  subgraph Emit["Backend emission"]
    KS["Kani harness-stub emission (implemented in theoremc-macros)"]
    KB["Kani body/step emission (planned)"]
    V2["Verus emitter (future)"]
    S["Stateright emitter (future)"]
  end

  subgraph Gen["Generated Rust"]
    H["#[cfg(kani)] #[kani::proof] harness stubs"]
    P2["Action + type probes (implemented)"]
    MA["Marker attributes (planned)"]
  end

  subgraph Run["Verification"]
    CK["cargo kani ..."]
    REP["theoremd report (planned)"]
  end

  T --> SUP
  BS -->|emit_suite_from_env_or_exit| SUP
  SUP -->|emit directives| META
  SUP -->|generated suite| INC --> PM
  A --> PM
  PM --> P --> V
  V --> KS
  V --> P2
  V --> MA
  V --> R --> IR
  KS --> H
  IR --> KB --> H
  IR --> V2
  IR --> S
  H --> CK --> REP
```

(Adapted from the attached exploration’s architecture sketch, updated to match
the “no inline Rust blocks” rule and to use `serde-saphyr`.)

### 3.2 Schema layering boundary contract

The current schema subsystem (`crates/theoremc-core/src/schema`) follows a
layered architecture with hexagonal influences and an anti-corruption boundary
between YAML input and domain types.

Normative boundary rules live in
[ADR-0003 §1](adrs/adr-0003-architectural-boundary-enforcement-for-schema-layers.md#1-adopt-an-explicit-schema-layer-contract)
and
[ADR-0003 §2](adrs/adr-0003-architectural-boundary-enforcement-for-schema-layers.md#2-use-module-visibility-as-the-first-enforcement-layer).
This section is intentionally informative and maps current module placement.

Table 1: Current schema layer to module mapping (informative).

| Layer                       | Current primary modules                                                                                  |
| --------------------------- | -------------------------------------------------------------------------------------------------------- |
| Public API and domain model | `schema::types`, `schema::newtypes`, `schema::value`, `schema::arg_value`, `schema::identifier`          |
| Shared syntax rules         | `rust_syntax::expr`, `rust_syntax::rust_type` (crate-private, shared with `harness_plan`)                |
| Raw span adapter            | `schema::raw`                                                                                            |
| Raw-to-domain conversion    | `schema::raw::decode`, `schema::raw::raw_convert`, `schema::raw_action`, `schema::raw_evidence`          |
| Validator (domain rules)    | `schema::validate` (with private `validate_*` rule modules), `schema::validation_reason`, `schema::step` |
| Loader orchestration        | `schema::loader`, `schema::loader_decode_location`, `schema::loader_message`, `schema::str_newtype`      |
| Duplicate-key diagnostics   | `schema::loader::duplicate`                                                                              |
| Diagnostic infrastructure   | `schema::diagnostic`, `schema::error`                                                                    |

Parser-error anchoring is owned by the private `schema::loader_message` module.
It interprets `serde_saphyr` messages only at the loader boundary and is not a
shared diagnostic API. Other schema validation paths use typed
`ValidationReasonKind` values and raw source spans instead of parsing those
messages.

The public domain types are grouped by ownership in three private children of
`schema::types`: `types_signature.rs` owns action signatures and semantic type
comparison; `types_evidence.rs` owns evidence and Kani configuration shapes; and
`types_invocation.rs` owns decoded invocation shapes shared by `Let` bindings
and `Do` steps. `types.rs` retains theorem documents and conditions. The
`schema` facade re-exports these types through public paths such as
`theoremc_core::schema::ActionSignature`; `schema::types` itself remains
private, so consumers must use the facade. The split is preventive
modularization: the baseline schema files were below the 400-line limit.

______________________________________________________________________

## 4. The `.theorem` file format

### 4.1 Files and documents

- File extension: `.theorem` (UTF-8 text)
- A single `.theorem` file may contain **one or more YAML documents** separated
  by `---`. This is optional but useful for grouping related theorems.
  `serde-saphyr` explicitly supports deserializing multiple YAML documents from
  a string/slice.[^3]
- Each YAML document represents one theorem and must include `Theorem:`.

### 4.2 Settled syntax (source-of-truth)

This is the settled shape (the “hierarchical navigable small world (HNSW)/Kani
harnesses, no inline Rust blocks” form). It’s YAML-first, but supports typed
action calls and the `assert/because` pairing:

```yaml
Theorem: BidirectionalLinksCommitPath3Nodes
About:
  Commit-path reconciliation (including deferred scrubs) produces a bidirectional HNSW graph in a bounded 3-node configuration.
Tags: [hnsw, invariant, commit-path, kani]

Given:
  - max_connections = 1 so level-1 eviction can occur
  - Nodes: 0, 1, 2 all at level 1
  - Seed node 0’s level-1 neighbour list to capacity with node 2

Let:
  params:
    must:
      action: hnsw.params
      args: { max_connections: 1, max_level: 2 }
  max_connections:
    call:
      action: hnsw.max_connections
      args: { params: { ref: params } }
  graph:
    call:
      action: hnsw.graph_with_capacity
      args: { params: { ref: params }, capacity: 3 }

Do:
  - must:
      action: hnsw.insert_first
      args: { graph: { ref: graph }, node: 0, level: 1, sequence: 0 }

  - must:
      action: hnsw.attach_node
      args: { graph: { ref: graph }, node: 1, level: 1, sequence: 1 }

  - must:
      action: hnsw.attach_node
      args: { graph: { ref: graph }, node: 2, level: 1, sequence: 2 }

  - call:
      action: hnsw.add_bidirectional_edge
      args: { graph: { ref: graph }, origin: 0, target: 2, level: 1 }

  - must:
      action: hnsw.commit_apply
      args:
        graph: { ref: graph }
        max_connections: { ref: max_connections }
        new_node: { id: 1, level: 1 }
        updates:
          - node: 1
            level: 1
            candidates: [0]
            kept: [0]

Witness:
  - cover: "hnsw.edge_present(&graph, 0, 1, 1)"
    because: "the harness reaches the reconciliation path under symbolic input"

Prove:
  - assert: "hnsw.is_bidirectional(&graph)"
    because: "bidirectional invariant holds after commit-path reconciliation"

  - assert: "!hnsw.edge_present(&graph, 2, 0, 1)"
    because: "deferred scrub removes the orphaned forward edge"

Evidence:
  kani:
    unwind: 10
    expect: SUCCESS
```

Two important observations:

- The `.theorem` file can pass **structured YAML values** (like
  `new_node: { id: 1, level: 1 }`) into actions; the generator will synthesize
  Rust struct literals based on the action’s parameter types (details below).
  This keeps theorem files declarative while still allowing rich scenarios.
- Assertions (`assert:`) and assumptions (`Assume.expr`) are allowed to be
  single Rust expressions (as strings) and are validated syntactically using
  `syn` before codegen. No multi-line blocks.

### 4.3 Top-level sections and meaning

Each theorem document supports the following sections:

- `Theorem: <String>`
  Required. Must be unique within the crate (after name mangling for generated
  harnesses).

- `About: <String | YAML block string>`
  Required. Human-intent summary (mandatory to force legibility).

- `Tags: [..]`
  Optional. Used for reporting, CI filtering, ownership, and grouping.

- `Given: [<String>...]`
  Optional but recommended. Narrative context. Does not affect semantics.

- `Forall:`
  Optional. Symbolic variables to quantify. In Kani, these become `kani::any()`
  values.[^2] In future backends, these map to universal quantification (Verus)
  or state variable domains (Stateright).

- `Assume:`
  Optional list of constraints. Each item contains:

  - `expr: "<Rust boolean expr>"`
  - `because: "<human explanation>"` (required)

- `Let:`
  Optional. Named bindings evaluated once, in YAML order, before `Do:`. Think
  “fixtures / derived constants”.

- `Do:`
  Required (MVP; may be empty for pure property theorems, but practical suites
  should include at least one action or witness). This is a sequence of steps.

- `Prove:`
  Required. Assertions-with-reasons.

- `Witness:`
  Required unless `Evidence.kani.allow_vacuous: true`. Each witness is a
  cover-expression with a human explanation.

- `Evidence:`
  Required. Backend configuration (MVP: Kani). Stores bounds/limits and
  expected outcomes.

### 4.4 Step forms in `Let` and `Do`

A *step* is one of:

1. `call` — invoke an action
2. `must` — invoke an action and prove it cannot fail
3. `maybe` — symbolic branch containing nested steps

#### 4.4.1 `call`

```yaml
- call:
    action: hnsw.add_bidirectional_edge
    args: { graph: { ref: graph }, origin: 0, target: 2, level: 1 }
    as: some_binding   # optional in Do; implicit in Let
```

Semantics (Kani MVP):

- Evaluate arguments.
- Invoke the resolved action function.
- If `as:` is present, bind the return value to that name.

Validation rule (MVP): if an action returns `Result` or `Option`, a `call` step
must bind it with `as:` (otherwise potential failure is silently discarded).
Prefer `must` when the intent is “this cannot fail”.

#### 4.4.2 `must`

```yaml
- must:
    action: hnsw.attach_node
    args: { graph: { ref: graph }, node: 2, level: 1, sequence: 2 }
```

Semantics:

- It is a *proof obligation* that the action does not fail under the current
  assumptions.

Concretely:

- If the action returns `Result<T, E>`, then `must` expands to:

  - evaluate call,
  - `assert!(result.is_ok(), "...")`,
  - unwrap,
  - bind `T` if needed.
- If the action returns `Option<T>`, similarly:

  - `assert!(opt.is_some(), "...")`, then unwrap.
- If the action is infallible (returns `T` or `()`), `must` is allowed but adds
  no new obligation (it acts as documentary intent).

This aligns with Kani’s model: proof harnesses may use Rust assertions as the
properties to be verified, and failing assertions produce counterexamples.[^2]

#### 4.4.3 `maybe`

```yaml
- maybe:
    because: "optional baseline edge"
    do:
      - call:
          action: hnsw.add_bidirectional_edge
          args: { graph: { ref: graph }, origin: 0, target: 1, level: 0 }
```

Semantics:

- `maybe` introduces a fresh, unconstrained boolean choice.
- For Kani, this compiles to `let b: bool = kani::any(); if b { ... }`, and
  Kani explores both branches (subject to unwind bounds).[^2]

Important: `maybe` is not “random”; it is *symbolic branching*.

### 4.5 Assertion form (`Prove`)

Each proof obligation is:

```yaml
- assert: "<Rust boolean expr>"
  because: "<human explanation>"
```

Rules:

- `assert` must be a single Rust expression that typechecks to `bool`.
- `because` is required.
- The generator emits `assert!(<expr>, "<because>")`, and uses the message to
  make Kani output human-readable. Kani reports reachability/vacuity and check
  status for asserts; readable assertion descriptions materially improve
  review/debug experience.[^4]

### 4.6 Evidence section (MVP: Kani)

```yaml
Evidence:
  kani:
    unwind: 10
    expect: SUCCESS
    allow_vacuous: false
```

- `unwind`: required. Mapped to `#[kani::unwind(n)]`.[^2]
- `expect`: required. Used by reporting/CI: expected harness result (e.g.,
  `SUCCESS`, `FAILURE`, `UNREACHABLE`, `UNDETERMINED`). Kani documents statuses
  including `UNREACHABLE` as “property holds vacuously.”[^4]
- `allow_vacuous`: optional boolean, default `false`.
- `vacuity_because`: required when `allow_vacuous: true`.

In MVP, `UNREACHABLE` and `UNDETERMINED` are treated as failures by default
unless explicitly expected, because “green but vacuous/unknown” is a reliability
hazard.[^4]

### 4.7 Theorem schema internationalization scope

ADR-0002 explicitly keeps theorem schema keywords language-stable in this
release line. Canonical field names in `.theorem` files remain: `Theorem`,
`Given`, `Let`, `Do`, `Prove`, and `Evidence`.

This means theoremc localizes diagnostics and reports, not theorem syntax.
Keyword internationalization (for example, parser support for localized schema
keys) is deferred to a future ADR after demand and migration impact are
validated.

______________________________________________________________________

## 5. Rust actions (“step definitions” for proofs)

### 5.1 Design intent

Actions are where *behaviour* lives. They are ordinary Rust functions in `.rs`
files. This ensures:

- Clippy/rustfmt applies,
- the Rust typechecker enforces everything,
- IDE refactors work,
- reviews happen in real code, not embedded DSL snippets.

`.theorem` files remain a readable storyboard of the proof.

### 5.2 Action naming and resolution

The compiler must resolve `action: hnsw.attach_node` into a *real function
path* at compile time.

Key constraint: Rust procedural macros cannot query link-time registries (like
`inventory`) during macro expansion. Therefore, compile-time resolution must be
deterministic and compile-time-checkable *without scanning the compiled
program*.

**Resolution rule (MVP):**

- Each crate that uses theoremc defines a module `crate::theorem_actions` (name
  configurable later).
- The action name `foo.bar` maps to a function identifier in that module by a
  fixed, injective mangling rule:

```plaintext
action "hnsw.attach_node"
  -> function path
  "crate::theorem_actions::hnsw__attach_unode__h3f6b2a80c9d1"
```

The mangling algorithm follows `docs/name-mangling-rules.md`:

- Escape each segment by replacing `_` with `_u`.
- Join escaped segments with `__`.
- Append `__h{hash12(canonical_action_name)}`.

Build-time checks must fail on either duplicate canonical action names or
duplicate mangled identifiers.

- Authors may implement the function directly there or re-export it:

```rust
// src/theorem_actions.rs or src/theorem_actions/mod.rs
pub use crate::hnsw::actions::attach_node as hnsw__attach_unode__h3f6b2a80c9d1;
```

This keeps `.theorem` friendly while giving the compiler a direct, typed
binding point.

### 5.3 Optional attribute macro (documentation + reporting)

An additional attribute macro remains available:

```rust
#[theorem_action("hnsw.attach_node")]
pub fn attach_node(/*...*/) -> Result<(), AttachError> { /*...*/ }
```

Purposes:

- produce compile-time checks that the string name matches the mangled export,
- emit metadata for future reporting (`theoremd`),
- enable future tooling (docs, coverage, cross-ref navigation).

For metadata collection, `inventory` is appropriate: it provides typed
distributed plugin registration with no central list requirement.[^5] (This is
used for reporting and coverage, not for compile-time resolution.)

### 5.4 Action signature rules

Action signatures are specified by theorem documents, not inferred from Rust
action implementations. This follows
[ADR-0004](adrs/adr-0004-theorem-side-action-signatures.md): `theorem_file!`
must receive a stable expected signature before Rust type checking, and
procedural macros cannot query rustc for the resolved type of
`crate::theorem_actions::...` during expansion.

Each theorem document declares the expected signatures for referenced actions
in a top-level `Actions` mapping:

```yaml
Actions:
  hnsw.attach_node:
    params:
      graph: "&mut crate::hnsw::Graph"
      node: "crate::hnsw::NodeId"
    returns: "Result<(), crate::hnsw::AttachError>"
```

Rules:

- `params` is an insertion-ordered mapping from parameter identifier to Rust
  type. The map order is the generated function-pointer parameter order.
- Parameter identifiers must be unique and must be the keys used in `.theorem`
  `args: { ... }`.
- Parameter and return type strings must parse as `syn::Type`.
- `returns` defaults to `()` when omitted.
- Return types may be:

  - `()`
  - `T`
  - `Result<T, E>`
  - `Option<T>`

Anything more exotic is allowed in Rust but may not be supported for `must`
semantics in MVP.

### 5.5 Argument shaping rules (how YAML becomes Rust)

The generator constructs a Rust expression for each argument based on:

- the YAML value,
- and the *expected parameter type* from the theorem-side action signature
  declaration.

Supported YAML value forms:

- scalars: int/bool/string
- lists: `[ ... ]`
- maps: `{ key: value, ... }`

#### 5.5.1 Explicit variable references and string literals

To avoid accidental semantics changes over time:

- Plain YAML strings are always string literals.
- Variable references must use the explicit `{ ref: <Identifier> }` wrapper.
- String literals may optionally use `{ literal: <String> }`.

Examples:

```yaml
args:
  graph_ref: { ref: graph }
  label: { literal: "graph" }
```

This avoids the case where adding a new binding silently changes the meaning of
an existing argument string.

#### 5.5.2 Struct literal synthesis

If an action parameter expects a struct type `T` and YAML provides a map:

```yaml
new_node: { id: 1, level: 1 }
```

the generator emits:

```rust
T { id: 1, level: 1 }
```

Field names come from YAML keys. The Rust compiler enforces that `T` actually
has those fields.

Similarly, lists become `vec![...]` recursively.

This allows theorems to pass rich configuration data to actions without
requiring inline Rust code blocks.

For screen readers: this sequence diagram shows the argument-lowering flow from
the theorem author's YAML input, through schema decoding and recursive list/map
lowering, into generated Rust source, and finally to either a successful Rust
build or a compile-fail type error reported back to the theorem author.

```mermaid
sequenceDiagram
    actor TheoremAuthor
    participant TheoremcSchema
    participant ArgLoweringModule
    participant Codegen
    participant Rustc

    TheoremAuthor->>TheoremcSchema: Provide_YAML_theorem_file
    TheoremcSchema->>TheoremcSchema: decode_arg_value_to_ArgValue
    TheoremcSchema-->>Codegen: ActionCall_with_ArgValue_args

    Codegen->>ArgLoweringModule: lower_arg_to_expr(arg_value, expected_type, context)
    ArgLoweringModule->>ArgLoweringModule: recurse_lists_and_maps
    ArgLoweringModule-->>Codegen: Rust_expression_for_argument

    Codegen->>Codegen: assemble_action_call_struct_literals
    Codegen-->>Rustc: generated_Rust_source

    Rustc->>Rustc: compile_source
    alt types_match
        Rustc-->>TheoremAuthor: successful_build
    else type_mismatch
        Rustc-->>TheoremAuthor: compile_fail_error_message
    end
```

Figure: argument lowering and compile-time type-check feedback for
struct-literal synthesis and recursive list lowering.

#### 5.5.3 Borrowing and mutability

The generator adapts argument passing based on parameter type:

- parameter `&mut T`  → pass `&mut var`
- parameter `&T`      → pass `&var`
- parameter `T`       → pass `var` (move)

If a variable is ever passed as `&mut`, the generator declares it
`let mut var = ...;`.

If a theorem uses a variable after it is moved into a by-value parameter, that
is a normal Rust move error and is treated as a theorem authoring error
(surfaced at compile time). Auto-cloning is not applied.

______________________________________________________________________

## 6. Parsing and validation

### 6.1 YAML parsing with `serde-saphyr`

`theoremc-core` uses `serde-saphyr` 2.0.0 to deserialize theorem documents into
strongly typed Rust structs. That release declares Rust 1.89, which is also the
workspace MSRV;
[ADR-0010](adrs/adr-0010-reusable-library-msrv-for-serde-saphyr-2-0.md) records
the decision to raise the reusable libraries from Rust 1.88.

Motivation: `serde-saphyr` is designed to be panic-free on malformed input and
avoid unsafe code in the library layer, and it is built atop the `saphyr` YAML
parser ecosystem.[^1]

Implementation sketch (core library):

- `serde_saphyr::from_str::<TheoremDoc>(&yaml_text)` for single-doc files.[^3]
- For multi-doc `.theorem` files, use the crate’s multi-document APIs (or wrap
  its options API) and return `Vec<TheoremDoc>`.[^3]

### 6.2 Schema validation

Validation happens in three layers:

1. **Structural:** required fields exist (`Theorem`, `About`, `Prove`,
   `Evidence.kani.unwind` etc).
2. **Expression syntax:** `Assume.expr` and `Prove.assert` parse as `syn::Expr`
   (syntax only).
3. **Semantic:** step shapes make sense (`maybe` contains `do`, `call` on
   fallible action requires `as` or `must`, `because` required for
   assumptions/asserts).

### 6.3 Diagnostics

All diagnostics must be source-located and actionable.

`serde-saphyr` already focuses on good location information; its docs describe
error messages that include snippets and precise location information, even
across YAML anchors.[^3] The loader wraps parse and validation failures into
theoremc structured diagnostics (code plus source, line, column, and fallback
message), leaving renderer-specific formatting to downstream consumers.

### 6.4 Implementation decisions (Task 1.2.1)

The following decisions were taken during the implementation of
post-deserialization semantic validation (task 1.2.1 of the roadmap):

- Non-empty string validation uses `str::trim()`, which strips
  Unicode whitespace (characters satisfying `char::is_whitespace`). The spec
  says, "non-empty after trimming" without specifying the algorithm;
  `str::trim()` is the most defensive choice and aligns with Rust's standard
  library semantics.
- Validation logic was extracted into
  `crates/theoremc-core/src/schema/validate.rs` to keep the then-monolithic
  `crates/theoremc-core/src/schema/loader.rs` under the 400-line limit and to
  improve separation of concerns between deserialization and semantic
  validation. The current loader entry point is
  `crates/theoremc-core/src/schema/loader/mod.rs`; duplicate theorem-key checks
  are implemented in `crates/theoremc-core/src/schema/loader/duplicate.rs`.
- `unwind: 0` is rejected because the spec (`TFS-6` §6.2) says,
  "positive integer", meaning > 0. The `u32` serde type already rejects
  negatives.
- Error messages for indexed fields (assertions, assumptions,
  witnesses) use 1-based indices for human readability.

### 6.5 Implementation decisions (Task 1.2.2)

The following decisions were taken during the implementation of expression
syntax validation (task 1.2.2 of the roadmap):

- `syn` is added as a direct dependency with the `parsing`, `full`,
  `clone-impls`, and `printing` features (`default-features = false`). The
  `parsing` feature provides `syn::parse_str::<Expr>` and `full` provides all
  `Expr` variant types needed for the denylist check. Issue #84 later aligned
  every direct requirement on `syn 3.0.3`, the version required by
  `prettyplease 0.3.0`; see §6.5.1.
- A new `crates/theoremc-core/src/schema/expr.rs` module isolates expression
  parsing from structural validation in `validate.rs`, preserving the 400-line
  file limit and separation of concerns.
- A denylist approach rejects 14 `syn::Expr` variants that represent
  statement-like or block-like constructs: `Assign`, `Async`, `Block`, `Break`,
  `Const`, `Continue`, `ForLoop`, `Let`, `Loop`, `Return`, `TryBlock`, `Unsafe`,
  `While`, and `Yield`. This matches the spec requirement ("no statement
  blocks, no `let`, no `for`, etc.").
- `if` and `match` expressions are allowed because they are value-producing
  expressions in Rust, not statement blocks.
- Expression validation runs after non-blank field validation so that empty
  strings produce clear "must be non-empty" errors rather than confusing `syn`
  parse errors.

### 6.5.1 Implementation decisions (issue #84)

The following decisions were taken when aligning the workspace with `syn 3`
after `prettyplease` moved to `0.3.0`, which requires `syn 3.0.3`:

- The direct `syn` requirement moves from `2.0.117` to `3.0.3` in the root
  manifest, `crates/theoremc-core`, and `crates/theoremc-macros`, and
  `Cargo.lock` is regenerated. `prettyplease 0.3.0` reads a `syn 3::File`, so
  the previous `syn 2` requirement put two incompatible `syn::File` types in
  one dependency graph and the macro test failed with `E0308` at the
  `prettyplease::unparse` call site. Transitive dependents keep their own `syn`
  release — `derive_more-impl`, `thiserror-impl`, `rstest_macros`, and others
  build against `syn 2`, `the-newtype-macros` against `syn 1` — but each copy
  is internal to a proc macro that consumes and emits token streams, so no
  second `syn::File` reaches our call site. See the developers' guide, §3.5.2.
- `theoremc-macros` needs no source change. It uses `syn` opaquely: it parses
  with `syn::parse2` into a `syn::File` and hands the value to
  `prettyplease::unparse`. Once the manifest aligns on `syn 3`, the same code
  compiles and the `insta` golden snapshot stays byte-identical.
- In `crates/theoremc-core/src/schema/rust_type.rs`, `TypeBareFn` and
  `Type::BareFn` are renamed to `TypeFnPtr` and `Type::FnPtr`. The lifetime
  scan keeps its previous shape: a dispatcher adds any `for<..>` binder to the
  scope, then a signature helper scans the inputs and the return type.
- Function-input types are now read from the wrapping argument instead of
  directly. `TypeFnPtr::inputs` holds `NamedArg` rather than the `BareFnArg` of
  `syn 2`, and `ParenthesizedGenericArguments::inputs` holds `NamedArg` rather
  than the bare `Type` of `syn 2`. Both walks therefore read the argument's
  `ty` field. Tests cover a free lifetime in `fn(&'a crate::Account)` and
  `dyn Fn(&'a crate::Account)` so a dropped input walk cannot pass unnoticed.

### 6.5.2 Addendum (2026-12-18): `rust_syntax` module move

Task 5.1.1 moved `schema/expr.rs` and `schema/rust_type.rs`, together with
`rust_type_tests.rs` and `rust_type_property_tests.rs`, into the crate-private
`crate::rust_syntax` module. The paths in the historical decision record above
name their locations at the time of those decisions.

### 6.6 Implementation decisions (Step 1.1)

The following decisions were taken during the implementation of schema
deserialization (Step 1.1 of the roadmap):

- `deny_unknown_fields` cannot coexist with `#[serde(untagged)]` on the same
  enum container (`LetBinding`, `Step`). `deny_unknown_fields` is placed on
  inner structs (`ActionCall`, `MaybeBlock`) instead; the untagged enum's
  variant matching already rejects unknown shapes structurally.
- `serde-saphyr` does not provide a `Value` type. A project-specific
  `TheoremValue` enum is used (`Bool`, `Integer`, `Float`, `String`, `Sequence`,
  `Mapping`) with a handwritten `Deserialize` implementation. This enforces
  no-null at the type level and avoids an unnecessary `serde_json` dependency.
- `KaniExpectation` is modelled as a Rust enum with four variants (`Success`,
  `Failure`, `Unreachable`, `Undetermined`) and `#[serde(rename)]` attributes
  for the `UPPERCASE` string forms, catching invalid values at deserialization
  time.
- Schema types live in `crates/theoremc-core/src/schema/` (not `src/parser/`)
  because Step 1.1 is purely deserialization. A future parser component in the
  target architecture may encompass the full parsing and validation pipeline.
- The `ActionCall.as` field uses Rust field name `as_binding` with
  `#[serde(rename = "as", default)]`.
- `src/lib.rs` is added alongside `src/main.rs` so schema types are testable
  as a library. Cargo supports this layout natively for a single package with
  both `lib` and `bin` targets.
- `rstest-bdd` v0.5.0 was evaluated during Step 1.1 and initially deferred
  because concrete usage patterns were sparse. Task 1.2.4 later adopts
  `rstest-bdd` for vacuity-policy behavioural scenarios once project-local
  patterns were established.

### 6.7 Implementation decisions (Task 1.2.3)

The following decisions were taken during the implementation of `Step` and
`LetBinding` shape validation (task 1.2.3 of the roadmap):

- `LetBinding` variant restriction: the `LetBinding` enum has only `Call` and
  `Must` variants. Serde's `#[serde(untagged)]` deserialization rejects any
  YAML that does not match either variant shape. A `maybe:` block inside `Let`
  produces a serde deserialization error ("data did not match any variant").
  This is sufficient — no additional runtime validation is needed to enforce
  "Let allows only call or must". Improving the error message is a Step 1.3
  concern (diagnostics quality).
- Validation logic is extracted into `crates/theoremc-core/src/schema/step.rs`,
  following the `expr.rs` pattern from Task 1.2.2. The module provides
  `pub(crate)` functions returning `Result<(), String>`, allowing `validate.rs`
  to wrap errors with theorem-level context. This keeps `validate.rs` under the
  400-line limit.
- Error path context uses a "breadcrumb" string
  (e.g., `"Do step 2: maybe.do step 1"`) that builds up through recursion,
  giving users a clear trail to the problematic field.
- `validate_expressions` was consolidated from three single-purpose helpers
  into one function to reclaim line budget in `validate.rs`. The behaviour is
  identical.

### 6.7.1 Implementation decisions (Task 1.2.4)

The following decisions were taken during implementation of non-vacuity
defaults (task 1.2.4 of the roadmap):

- Vacuity policy enforcement stays in
  `crates/theoremc-core/src/schema/validate.rs` under two focused helpers:
  `validate_kani_vacuity` (override contract) and `validate_kani_witnesses`
  (default witness requirement).
- `allow_vacuous: false` and omitted `allow_vacuous` are treated identically.
  Both require at least one `Witness` entry.
- `allow_vacuous: true` is accepted only when `vacuity_because` is present and
  non-empty after trimming.
- Behavioural vacuity-policy coverage is implemented with `rstest-bdd` v0.5.0
  scenarios in `tests/schema_vacuity_bdd.rs` and
  `tests/features/schema_vacuity.feature`.

### 6.7.2 Implementation decisions (Step 1.3)

The following decisions were taken during implementation of structured
diagnostics and parser regression corpus work (Step 1.3 of the roadmap):

- The loader now supports an explicit source-aware entrypoint,
  `load_theorem_docs_with_source(source, input)`, while preserving
  `load_theorem_docs(input)` as a convenience wrapper using a deterministic
  synthetic source (`<inline>`). This keeps existing call sites stable while
  enabling source-path diagnostics for tooling and tests.
- Structured diagnostics are represented as machine-readable payloads
  (`SchemaDiagnostic`) with stable codes: `schema.parse_failure` and
  `schema.validation_failure`, plus source file, line, column, and
  deterministic fallback message text.
- YAML parser failures are wrapped directly with parser-provided location
  coordinates. The diagnostic message stores the first line of the parser error
  to keep snapshots deterministic and concise.
- Semantic validator failures continue to use `validate.rs` for rule logic, but
  are now enriched at the loader boundary using span-aware raw schema types for
  key fields (`About`, `Assume`, `Prove`, `Witness`, and Kani vacuity fields).
  Where a field-specific mapping is unavailable, diagnostics fall back to the
  theorem declaration location.
- Step 1.3 regression coverage adds:
  snapshot tests for representative parser/validator failures, a dedicated
  fixture-corpus test suite covering aliases, nested `maybe`, `must` shape, and
  witness policy scenarios, and behavioural tests with `rstest-bdd` v0.5.0 for
  source-located diagnostics behaviour.

### 6.7.3 Implementation decisions (Task 2.1.1)

The following decisions were taken during implementation of canonical
action-name validation (task 2.1.1 of the roadmap):

- Canonical action-name grammar is now enforced during schema validation for
  every `ActionCall.action` path (`Let`, `Do`, and nested `maybe.do`):
  `Segment ("." Segment)+`. This means at least one `.` is required, and empty
  segments are rejected.
- Segment-level checks reuse the existing identifier lexical predicates from
  `crates/theoremc-core/src/schema/identifier.rs`, ensuring theorem identifiers
  and action-name segments stay aligned on ASCII identifier and Rust keyword
  rules.
- A dedicated `crates/theoremc-core/src/schema/action_name.rs` module isolates
  canonical action-name checks from step-shape checks in
  `crates/theoremc-core/src/schema/step.rs`, keeping complexity low and
  preserving headroom under the 400-line limit.
- Behavioural coverage for this step uses `rstest-bdd` v0.5.0 with a dedicated
  feature file and scenarios for canonical happy path, malformed names, and
  reserved-keyword segments.

### 6.7.4 Implementation decisions (Task 2.1.2)

The following decisions were taken during implementation of action name
mangling (task 2.1.2 of the roadmap):

- Action mangling is placed in a new top-level `mangle` module
  (`crates/theoremc-core/src/mangle.rs`), separate from the `schema` module,
  because mangling is an action-resolution concern, not a schema concern (see
  the ADR-0003 boundary rules). The `schema` and `mangle` modules have no
  cross-dependency; callers wire them together.
- The `blake3` crate (version 1.8.3) is added as a regular dependency for
  `hash12` computation. blake3 is deterministic, platform-independent, and
  licensed under CC0/Apache-2.0.
- All mangling functions (`segment_escape`, `action_slug`, `hash12`,
  `mangle_action_name`) are infallible, assuming pre-validated input from
  `validate_canonical_action_name` (Task 2.1.1). This keeps the API clean and
  avoids redundant error paths.
- Building-block functions (`segment_escape`, `action_slug`, `hash12`) are
  public for reuse in Step 2.2 (harness naming) and by downstream consumers.
- Golden tests with hardcoded blake3 hash values guard against accidental
  algorithm or dependency changes.
- Behavioural coverage uses `rstest-bdd` v0.5.0 with scenarios for slug
  correctness, underscore injectivity, and resolution path structure.

### 6.7.5 Implementation decisions (Task 2.1.3)

The following decisions were taken during implementation of action name
collision detection (task 2.1.3 of the roadmap):

- Collision detection is placed in a new top-level `collision` module
  (`crates/theoremc-core/src/collision.rs`), separate from both `schema` and
  `mangle`. This preserves the ADR-0003 boundary: `schema` and `mangle` do not
  cross-depend. The `collision` module wires both together as a cross-cutting
  concern.
- The collision check detects **mangled-identifier collisions**: different
  canonical names that produce the same mangled Rust identifier. This is a
  defensive safety net since the mangling algorithm is injective by design.
  Multiple theorems referencing the same canonical action name is expected and
  accepted.
- `BTreeMap` and `BTreeSet` are used for all collision grouping to ensure
  deterministic iteration order and stable error messages.
- The collision check is called from the loader
  (`load_theorem_docs_with_source`) after per-document validation, before
  returning the parsed documents. This makes collision detection transparent to
  callers of `load_theorem_docs`.
- Within a single loaded file, the set of unique canonical names is inherently
  deduplicated. The infrastructure is structured for future cross-file
  collision detection when multi-file loading arrives (Step 3.x).

### 6.7.6 Implementation decisions (Task 2.3.1)

The following decisions were taken during implementation of argument value
decoding for plain YAML strings (task 2.3.1 of the roadmap):

- Two new domain types `ArgValue` and `LiteralValue` are placed in a dedicated
  `crates/theoremc-core/src/schema/arg_value.rs` module to keep
  `crates/theoremc-core/src/schema/types.rs` under the 400-line limit.
  `ArgValue` is re-exported from `theoremc::schema`.
- `ActionCall.args` is changed from `IndexMap<String, TheoremValue>` to
  `IndexMap<String, ArgValue>`. This is the correct semantic representation for
  action arguments at the domain level. `TheoremValue` remains available for
  `Evidence` configs and other raw YAML values.
- Decoding is performed in `RawTheoremDoc::to_theorem_doc()` rather than in a
  separate post-validation pass. The raw-to-public conversion is the natural
  boundary where YAML-level types become domain-level types, consistent with how
  `Spanned<String>` becomes `String` for other fields.
- Nine raw serde-compatible types (`RawActionCall`, `RawLetCall`, `RawLetMust`,
  `RawLetBinding`, `RawStepCall`, `RawStepMust`, `RawStepMaybe`,
  `RawMaybeBlock`, `RawStep`) were extracted into
  `crates/theoremc-core/src/schema/raw_action.rs` to keep the then-monolithic
  `crates/theoremc-core/src/schema/raw.rs` under the 400-line limit. The
  current raw module entry point is
  `crates/theoremc-core/src/schema/raw/mod.rs`, which converts the document via
  `RawTheoremDoc::to_theorem_doc()`. Its `Let` and `Do` collections are
  converted by `crates/theoremc-core/src/schema/raw/decode.rs`, while
  individual actions and steps are converted by
  `crates/theoremc-core/src/schema/raw_action.rs`. These types remain in
  `crates/theoremc-core/src/schema/raw_action.rs`; they mirror the public types
  but retain `TheoremValue` in `args` for serde compatibility.
- YAML maps that are not `{ ref: <name> }` are passed through as
  `ArgValue::RawMap(IndexMap<String, TheoremValue>)`, preserving forward
  compatibility for Task 2.3.2 (`{ literal: ... }` wrapper) and Task 2.3.3
  (struct-literal synthesis). Sequences are similarly passed through as
  `ArgValue::RawSequence(Vec<TheoremValue>)`.
- The `{ ref: <name> }` target is validated using the existing
  `is_valid_ascii_identifier_pattern` and `is_rust_reserved_keyword` functions
  from `crates/theoremc-core/src/schema/identifier.rs`, ensuring argument
  reference targets and theorem identifiers follow the same lexical rules.
- Decoding errors are routed through `SchemaError::ValidationFailed` with a
  descriptive reason string. A distinct error variant is not warranted at this
  stage and may need to change when Tasks 2.3.2 and 2.3.3 extend decoding.

### 6.7.7 Implementation decisions (Task 2.2.1)

The following decisions were taken during implementation of per-file module
naming (task 2.2.1 of the roadmap):

- Per-file module naming functions (`path_stem`, `path_mangle`,
  `mangle_module_path`, and the `MangledModule` struct) are added to the
  existing `mangle` module. This is the natural home for all mangling logic and
  avoids a new top-level module.
- `path_mangle` implements the five-step sanitization algorithm from
  `docs/name-mangling-rules.md` §1: replace path separators with `__`, replace
  non-identifier characters with `_`, collapse consecutive underscores,
  lowercase the result, and prefix `_` if the result starts with a digit.
- The underscore-collapse step intentionally reduces `a/b` (step 1: `a__b`)
  to `a_b` (step 3). This is by design — the `hash12(P)` suffix provides the
  real disambiguator for paths that sanitize to the same mangled stem.
- `hash12` receives the **original** path string, not the mangled stem. This
  ensures two paths that differ only in characters lost during sanitization
  (e.g., `my-file` vs `my_file`) produce different module names.
- Unit tests were extracted to `crates/theoremc-core/src/mangle_tests.rs` via
  `#[path = ...]` to keep `crates/theoremc-core/src/mangle.rs` under the
  400-line code-size rule.
- Behavioural coverage uses `rstest-bdd` v0.5.0 with scenarios for
  deterministic naming, separator normalization, and punctuation-collision
  disambiguation.

### 6.7.8 Implementation decisions (Task 2.2.2)

The following decisions were taken during implementation of deterministic
theorem harness naming and duplicate theorem-key rejection (task 2.2.2 of the
roadmap):

- Harness naming helpers are added as additive public API in `theoremc::mangle`
  via `theorem_key`, `theorem_slug`, `mangle_theorem_harness`, and the
  `MangledHarness` result type.
- To keep `crates/theoremc-core/src/mangle.rs` under the repository line-count
  limit, per-file module naming and theorem harness naming are split into
  focused sibling files `crates/theoremc-core/src/mangle_path.rs` and
  `crates/theoremc-core/src/mangle_harness.rs`, while
  `crates/theoremc-core/src/mangle.rs` remains the public API surface and
  re-export point.
- `theorem_slug` preserves identifiers already matching
  `^[a-z_][a-z0-9_]*$` exactly. Non-snake identifiers are converted with an
  explicit character-walk algorithm that handles acronym runs (`HNSWInvariant` →
  `hnsw_invariant`) and numeric boundaries (`HTTP2StreamID` →
  `http_2_stream_id`) without depending on a generic case-conversion crate.
- Duplicate theorem-key checking is implemented inside
  `load_theorem_docs_with_source`, after per-document conversion and validation
  but before returning the final document vector. This keeps the check close to
  the only current boundary that has both the caller-supplied `SourceId` and
  the spanned raw theorem identifiers.
- Duplicate theorem keys surface as a dedicated
  `SchemaError::DuplicateTheoremKey` variant carrying the exact theorem key, a
  structured list of deterministic collision diagnostics, and a
  `schema.validation_failure` diagnostic anchored to the duplicate theorem
  field.
- Behavioural coverage uses a dedicated `tests/harness_naming_bdd.rs` suite
  and `tests/features/harness_naming.feature` so harness naming and duplicate
  theorem-key rejection stay explicit rather than being folded into unrelated
  module-naming scenarios.

### 6.7.9 Implementation decisions (Task 2.3.2)

The following decisions were taken during implementation of the optional
`{ literal: "text" }` wrapper and sentinel key rejection (task 2.3.2 of the
roadmap):

- A new `NonStringLiteralValue` variant is added to `ArgDecodeError`, analogous
  to `NonStringRefTarget` but for `{ literal: <non-string> }` maps.
- The `is_ref_wrapper` private predicate is replaced with a unified
  `classify_sentinel` function that returns an `Option<SentinelKind>` enum,
  dispatching between `Ref` and `Literal` sentinel keys. This keeps the
  sentinel check extensible and eliminates the risk of inconsistent predicate
  behaviour.
- Empty strings are accepted in `{ literal: "" }` because empty strings are
  valid string literals. This differs from `{ ref: "" }`, which is rejected
  because an empty string is not a valid identifier.
- Multi-key maps containing `literal` or `ref` as one of their keys pass
  through as `ArgValue::RawMap` per TFS-5 section 5.3. Only single-key maps
  with exactly one recognized sentinel key are intercepted.
- The "reject ambiguous wrapper maps" acceptance criterion is satisfied by
  ensuring that `{ literal: <non-string> }` produces a deterministic error
  rather than silently passing through as a struct literal candidate.
  Single-key maps with unrecognized keys (e.g. `{ frobnicate: "value" }`) pass
  through as `ArgValue::RawMap` — these are struct-literal candidates per TFS-5
  §5.3, not ambiguous wrappers.

### 6.7.10 Implementation decisions (Task 2.3.3)

The following decisions were taken during implementation of struct literal
synthesis from YAML maps and recursive list lowering (task 2.3.3 of the
roadmap):

- A new internal `arg_lowering` module was added at the crate root (alongside
  `schema`, `mangle`, and `collision`) to house argument-expression lowering
  logic. This module is `#[doc(hidden)] pub` to support integration tests but
  is not part of the stable public API. The lowering layer operates outside the
  schema boundary per ADR-0003: it consumes decoded `ArgValue` instances and
  type information but does not participate in YAML deserialization or semantic
  validation.
- The lowering API is driven by explicit expected parameter types
  (`syn::Type`) rather than full action-signature discovery. This keeps Step
  2.3.3 bounded and reusable by Phase 3 proc-macro expansion and compile-time
  type probes without coupling this step to source scanning prematurely.
- Scalar literals (`LiteralValue`) are lowered to unsuffixed Rust literal
  tokens (`42` not `42i64`, `99.5` not `99.5f64`) using
  `proc_macro2::Literal::{i64,f64}_unsuffixed()` to produce clean,
  type-inferred expressions.
- References (`ArgValue::Reference`) are lowered to simple identifier path
  expressions by parsing the validated identifier string into `syn::Ident`.
- Sequences (`ArgValue::RawSequence`) are recursively lowered to `vec![...]`
  macro expressions. Each element is lowered via `lower_theorem_value`, which
  handles nested scalars, references, and sequences. Empty lists are supported (
  `vec![]`).
- Maps (`ArgValue::RawMap`) are lowered to struct literals using the type name
  extracted from `expected_type`. Field names must be valid Rust identifiers;
  field values are lowered recursively. No validation of field names or types
  is performed by the lowerer — unknown fields, missing fields, and type
  mismatches surface as Rust compilation errors per the roadmap acceptance
  criterion.
- Nested maps within composite values (maps within lists, or maps within map
  field values) are **not supported** in this implementation because field type
  information is unavailable without Phase 3 compile-time type probes. Attempts
  to lower nested maps return `LoweringError::UnsupportedType` with a clear
  error message directing users to use explicit let-bindings for nested struct
  construction. This limitation is documented and will be resolved when Phase 3
  adds field-type introspection.
- The `extract_type_path` helper currently supports only simple type paths
  (`MyStruct`, `module::Type`). Unsupported type shapes (references, tuples,
  generics without concrete paths) return deterministic
  `LoweringError::UnsupportedType` errors.
- Compile-fail contract testing was implemented via a repository-owned test
  harness in `tests/arg_lowering_compile_fail.rs`. This harness generates Rust
  snippets, invokes `rustc`, and asserts stable error substrings (e.g.,
  `"mismatched types"`, `"has no field named"`). Seven tests cover positive
  controls (valid code compiles) and negative cases (type mismatches surface as
  Rust errors).
- BDD behavioural tests were deferred to Phase 3 because end-to-end
  theorem-to-harness lowering requires proc-macro infrastructure not yet
  implemented. The current lowering module is internal and will be consumed by
  the Phase 3 `theorem_file!` macro.

### 6.7.11 Implementation decisions (issue #60)

The following decisions were taken when deduplicating `&str`-backed newtype
boilerplate across the schema and test-support wrappers:

- `newt-hype` was evaluated and rejected. Its `newtype!` macro expands to a
  type alias for a shared generic base struct, so the distinct wrapper types
  would collapse into one indistinguishable type, and its accessor is `inner`
  rather than the required `as_str`.
- `the-newtype` (`#[derive(Newtype)]`) is adopted instead. It records the
  private `Inner` type for each existing tuple struct without changing their
  shape, visibility, or documented behaviour.
- `derive_more` with only the `from` and `into` features supplies the
  `From<&'a str>` and `Into<&'a str>` conversions that make the wrappers
  ergonomic and that bound the shared trait.
- `schema::StrNewtype` is a documented public trait with exactly one blanket
  implementation over
  `Newtype<Inner = &'a str> + From<&'a str> + Into<&'a str> + Copy`. It supplies
  `new` and `as_str` for any wrapper that derives the three macros, so the
  boilerplate is written once.
- The `StrNewtype::as_str` receiver is `&self`, not `self` by value. Clippy's
  `wrong_self_convention` rejects by-value receivers on a trait method, and
  `Copy` wrappers are unaffected by the change.
- One wrapper, `YamlKey`, lives outside the public API in a crate-private
  module. It derives the same macros and uses the trait through an anonymous
  `use super::str_newtype::StrNewtype as _;`. Its `new` and `as_str` lose their
  `const fn` qualifier, which the type never needed: it is crate-private, and no
  `const` context, upstream or downstream, constructs one.
- The two test-support wrappers,
  `test_helpers::{FixtureName, ExpectedFragment}`, also lose their previous
  `pub const fn` qualifier. The loss is accepted deliberately rather than by
  omission. Making `new`/`as_str` callable in a `const` context again is
  currently impossible while keeping one shared implementation: a trait method
  cannot be `const`, and `const Trait` bounds for the blanket implementation
  are unstable. Restoring an inherent `const fn` pair beside the trait methods
  would reinstate exactly the duplicated pair this issue removes and would
  shadow the trait on ordinary calls, so it would satisfy the const requirement
  at the cost of the objective. The capability is also unused and unobservable
  within this workspace: no `const`, `static`, `const fn`, array-length, or
  const-generic context constructs or reads either wrapper, and `test-helpers`
  is a workspace-internal path dependency, not a published crate. Should such a
  context appear later, restore an inherent `const` pair on the affected
  wrapper alone — the same trade the three siblings below already make.
- Three further `&'a str` wrappers keep their handwritten pairs:
  `schema::loader_message::{FieldName, ErrorMessage}` and
  `schema::arg_value::ParamName`. Their `new`/`as_str` are `const fn`, and a
  blanket trait implementation cannot be `const`, so adopting the trait would
  remove const-callability rather than remove duplication. They are left as-is
  rather than trading a capability for a stylistic gain.
- `schema::loader_decode_location` gains a second wrapper, `YamlLine<'a>`, over
  a single line of the source document. The module previously threaded a bare
  `line: &str` through a dozen free functions and helpers (`indent_width`,
  `exits_scope`, `is_list_item`, `is_theorem_header`, `is_top_level_section`,
  `section_line`, `mapping_key_line`, `locate_argument_line`,
  `scan_binding_line`, `scan_do_step_line`, `update_step_scope`). Moving those
  predicates onto `YamlLine` methods replaces the free-function layer with one
  cohesive line vocabulary and keeps the module's string-argument ratio below
  the CodeScene advisory threshold it would otherwise cross.

### 6.7.12 Implementation decisions (code-base audit 2026-06)

The 2026-06 code-base audit revisited the schema and macro boundaries without
invalidating the historical decisions above. This addendum records the current
design; where it refines an earlier note, the earlier note remains as the
rationale for how the design arrived here.

- **Shared canonical-name boundary.** `canonical_action_name.rs` owns the
  canonical grammar, the typed failure reasons, and the `CanonicalActionName`
  newtype. Schema code validates action names once, during raw-to-domain
  conversion, and wraps the typed result into schema diagnostics. Mangle code
  accepts either `&CanonicalActionName` or a checked `try_*` string entry
  point. Neither layer re-parses a name the other has validated, and public
  domain objects (`TheoremDoc.actions`, `ActionCall.action`) carry the newtype
  rather than a `String`.
- **Single-key raw dispatch.** Section 6.6 records that
  `deny_unknown_fields` cannot sit on an untagged enum, so the original raw
  step and binding enums relied on `#[serde(untagged)]` variant matching. That
  mechanism buffers each variant through a `ContentDeserializer` and discards
  the nested `serde_saphyr` spans that structured diagnostics need. The current
  raw enums are therefore mappings with exactly one variant key, dispatched
  through `schema/raw_single_key.rs`. A missing key, an unknown key, and a
  second key are each rejected explicitly, and the `Spanned` action name keeps
  its source coordinates through `maybe.do` nesting.
- **Deserialization boundary.** The public schema types under
  `schema/types.rs` no longer implement `Deserialize`; raw mirrors own
  spelling, aliases, defaults, and unknown-key policy. This realizes the
  layering contract in section 3.2 rather than leaving serde attributes on the
  public API. `TheoremName` and `ForallVar` keep their `Deserialize`
  implementations so identifier validation cannot be bypassed.
- **Macro query and load boundary.** The query phase is split from token
  rendering (section 7.2.2). Within the query phase, filesystem loading is a
  single call at the expansion boundary; `plan_expansion` derives everything
  from explicit `TheoremDoc` values, so the plan can be built and tested
  without filesystem access.

The [developers' guide](developers-guide.md) states the same boundaries as
contributor practice, including the reuse policy for `raw_single_key`.

### 6.8 Localized diagnostics contract (ADR-0002)

Theoremc adopts a library-first localization boundary for diagnostics:

- Diagnostics are represented first as stable machine-readable data:
  diagnostic code, structured arguments, and source location.
- Every diagnostic also carries an English fallback string as the required
  baseline human message.
- Localization is applied only at display/reporting boundaries via an injected
  localizer interface; localized strings are not the source of truth.

Locale negotiation and process-level localization state belong to the consumer
application. Theoremc does not read locale environment variables and does not
mutate global or thread-local localization state.

The default backend for human-facing localization is Fluent:

- theoremc ships embedded Fluent resources for `en-US`,
- consumers may layer their own resources over theoremc defaults,
- formatter failures or missing keys fall back deterministically (consumer
  message → theoremc default message → English fallback string).

This preserves composability for library consumers while keeping deterministic,
inspectable diagnostics for tooling and CI.

### 6.9 Localization rendering sequence

Figure 1. Diagnostic capture, localization rendering, and report projection
flow under the ADR-0002 library-first localization model.

```mermaid
sequenceDiagram
  participant ConsumerApplication
  participant TheoremcCore
  participant LocalizerImpl
  participant Theoremd

  ConsumerApplication->>TheoremcCore: run_with_localizer(LocalizerImpl)
  TheoremcCore-->>TheoremcCore: detect_error()
  TheoremcCore-->>TheoremcCore: build Diagnostic
  TheoremcCore->>Theoremd: record(Diagnostic)
  Theoremd-->>Theoremd: store code+args+english_fallback

  TheoremcCore->>LocalizerImpl: render_code_args(code, arguments, english_fallback)
  LocalizerImpl-->>LocalizerImpl: lookup in consumer_then_theoremc_catalogs
  LocalizerImpl-->>TheoremcCore: localized_message_or_english_fallback

  TheoremcCore->>Theoremd: attach_localized_message(code, localized_message)
  Theoremd-->>ConsumerApplication: report with
  Theoremd-->>ConsumerApplication: machine_fields(code,arguments,english)
  Theoremd-->>ConsumerApplication: optional_localized_message
```

### 6.10 Diagnostic and localization class model

Figure 2. Class-level model for diagnostic payloads, localization contracts,
and future report-entry population in theoremc and `theoremd`.

```mermaid
classDiagram
  class Diagnostic {
    +DiagnosticCode code
    +Map~String,String~ arguments
    +SourceLocation location
    +String english_fallback
    +String to_english()
  }

  class DiagnosticCode {
    +String value
  }

  class SourceLocation {
    +String file
    +int line
    +int column
  }

  class Localizer {
    <<interface>>
    +String render_code_args(DiagnosticCode code, Map~String,String~ arguments, String english_fallback)
  }

  class FluentLocalizer {
    +FluentLoader consumer_loader
    +FluentLoader theoremc_loader
    +String render_code_args(DiagnosticCode code, Map~String,String~ arguments, String english_fallback)
    -String try_consumer(DiagnosticCode code, Map~String,String~ arguments)
    -String try_theoremc(DiagnosticCode code, Map~String,String~ arguments)
  }

  class TheoremdReportEntry {
    +DiagnosticCode code
    +Map~String,String~ arguments
    +String english_fallback
    +String~0..1~ localized_message
    +String status
  }

  class TheoremcCoreAPI {
    +Result run_with_localizer(Localizer localizer)
  }

  Diagnostic --> DiagnosticCode
  Diagnostic --> SourceLocation
  Diagnostic ..> Localizer : uses

  Localizer <|.. FluentLocalizer

  Diagnostic --> TheoremdReportEntry : populates
  TheoremdReportEntry --> DiagnosticCode

  TheoremcCoreAPI --> Diagnostic : emits
```

______________________________________________________________________

## 7. Build integration ("always connected")

### 7.1 Build-support crate and `build.rs`

To get “drop a file in `theorems/` and it participates”, the root build script
delegates discovery and generated-suite writing to the reusable
`theoremc-build` crate. Its fallible `prepare_suite` API discovers `.theorem`
files beneath a capability-scoped crate root and returns a `PreparedSuite`.
`PreparedSuite::write_to` takes an output-directory capability and atomically
writes `OUT_DIR/theorem_suite.rs`. The root adapter emits
`cargo::rustc-cfg=theoremc_has_theorems` when needed and
`cargo::rerun-if-changed=<path>` lines for the watched directories and theorem
files. It also registers `cargo::rustc-check-cfg=cfg(theoremc_has_theorems)`.
The generated suite is compiled through `include!()`.

Cargo documents that `cargo::rerun-if-changed=PATH` reruns the build script
when the file changes, and if the path is a directory Cargo scans it for
modifications.[^6] Per-file rerun lines are emitted with the root watch. A path
with a line break or trailing Unicode whitespace cannot be represented exactly,
so its individual watch is omitted and a warning is emitted. The theorem
remains in the suite and the root watch covers changes beneath `theorems`.

### 7.1.1 Current implementation and boundary

Tasks 3.1.1 and 3.1.2 introduced discovery, Cargo invalidation, and generated
suite writing. ADR-0023 records the reusable library and stable adopter
boundary, and supersedes ADR-0008. Importing source files with `#[path]`
coupled build-script compilation to file placement. This decision applies to
the existing build integration and does not establish a general extraction
policy.

Integration tests that build fixture crates around `theoremc-build` share one
warm target directory, with unique package names and a seeded lock;
[ADR-0012](adrs/adr-0012-shared-warm-target-for-fixture-crates.md) records that
decision.

`PreparedSuite` contains rendered source and ordered crate-relative theorem
paths sorted segment-wise by UTF-8 bytes. It exposes theorem presence, rerun
paths, and successful Cargo directives. Its writer takes exclusive ownership of
the output directory for the duration of an atomic replacement of the suite
file. The invalidation contract is:

- `build.rs` always emits `cargo::rerun-if-changed=theorems`, even when the
  directory is absent.
- when the directory exists, rerun paths include nested theorem directories
  plus every discovered `.theorem` file.
- an unrepresentable path (line break or trailing Unicode whitespace) remains
  in the suite, but its individual watch is omitted with a warning. The root
  watch still covers changes beneath `theorems`.
- only files ending in `.theorem` are returned as theorem inputs; sibling files
  such as `.txt` or `.yaml` are ignored by discovery.

On the current supported toolchain, watching the missing root `theorems`
directory is enough for Cargo to rerun the build script after the directory is
created later. That lets theoremc support the repository's current default
state, where no `theorems/` directory is committed yet.

Because Cargo treats watched directories as change roots, edits elsewhere under
the watched `theorems/` tree may still rerun the build script even when the
edited file is not itself a discovered theorem input. The semantic guarantee of
Task 3.1.1 is therefore about which files are discovered and emitted as theorem
inputs, while tolerating conservative reruns from the directory watch.

### 7.1.2 Implementation decisions (Task 4.3.1)

[ADR-0023](adrs/adr-0023-reusable-theoremc-build-library-and-stable-build-script-boundary.md)
records the reusable API and adopter boundary. The crate root and output
directory are supplied as capabilities. The caller owns the output directory
exclusively during `PreparedSuite::write_to`; the writer uses a temporary
sibling and atomic rename, then removes its reserved temporary entry on a
failed write (D10).

Cargo's rerun directives have no escaping syntax. A path containing a line
break or ending in Unicode whitespace remains in the suite, but its individual
watch is omitted and a warning is emitted (D5). The root watch preserves
invalidation beneath `theorems`. Symbolic links are rejected with
`build.symlink_unsupported` because following them needs a separate containment
policy (D8).

The generated path order is segment-wise, comparing each segment by UTF-8 bytes
(D12). Existing ASCII escapes remain, while control and bidirectional
formatting characters that rustc rejects in literals are emitted as Unicode
escapes (D11). These rules preserve deterministic valid Rust output across
platforms.

### 7.2 The `theorem_file!()` proc macro

For each `.theorem` file, the macro expands to:

- A private module named from the file stem (sanitized).

- A `const _: &str = include_str!(...)` inside that module. `include_str!`
  includes a file at compile time as `&'static str`.[^7] (This is “belt and
  braces”; build.rs already wires rebuilds, but `include_str!` also ensures the
  theorem content is a compile-time input.)

- A backend scaffold module (`kani`) inside that private module, gated behind
  `#[cfg(kani)]`.

- One generated Kani harness function per theorem document in the file. Step
  3.2.2 adds the Kani gating, proof attributes, and unwind metadata:

  - `#[cfg(kani)]`
  - `#[kani::proof]`
  - `#[kani::unwind(n)]` (from `Evidence.kani.unwind`)[^2]

Kani explicitly notes that naively writing `#[kani::proof]` in code will make a
normal `cargo build` fail unless it is gated (because the `kani` crate is not
present in non-Kani builds).[^8] Therefore, theoremc emits Kani-specific
attributes only inside `#[cfg(kani)]` generated items.

### 7.2.1 Implementation decisions (Task 3.2.1)

Task 3.2.1 keeps the generated suite contract from Task 3.1.2 unchanged:
`theoremc-build` writes one bare `theorem_file!("path/to/file.theorem");`
invocation per discovered theorem file. What changed is the meaning of that
callsite.

The repository now matches the intended architecture more closely:

- `crates/theoremc-core` owns shared schema loading, name mangling, and
  collision detection;
- `crates/theoremc-macros` owns the real `theorem_file!` proc macro; and
- the root `theoremc` package remains the public facade and build-integration
  owner.

For screen readers: this sequence diagram shows `build.rs` delegating theorem
discovery and suite writing to `theoremc-build`, then emitting Cargo directives
from `PreparedSuite`. Cargo subsequently invokes the `theorem_file!` proc macro
for each discovered theorem path, ending in either successful compilation or a
compile-time theorem error.
![Build-time theorem discovery sequence diagram](path/to/image)

```mermaid
sequenceDiagram
    actor Developer
    participant Cargo
    participant BuildRS as build_rs
    participant BuildSupport as theoremc_build
    participant Rustc as rustc_compiler
    participant RootLib as theoremc_root_lib
    participant ProcMacro as theoremc_macros_proc_macro
    participant Core as theoremc_core

    Developer->>Cargo: cargo build
    Cargo->>BuildRS: run build script
    BuildRS->>BuildSupport: emit_suite_from_env_or_exit
    BuildSupport->>BuildSupport: discover theorem inputs
    BuildSupport->>BuildSupport: write OUT_DIR/theorem_suite.rs
    BuildSupport->>Cargo: emit cfg and rerun metadata
    BuildSupport-->>BuildRS: return on success
    BuildRS-->>Cargo: build script finished

    Cargo->>Rustc: compile crate theoremc
    Rustc->>RootLib: compile src/lib.rs
    RootLib->>RootLib: include!(OUT_DIR/theorem_suite.rs)
    loop for_each_theorem_file_callsite
        Rustc->>ProcMacro: invoke theorem_file("P")
        ProcMacro->>Core: load_theorem_documents(P, manifest_dir)
        Core-->>ProcMacro: parsed_theorems
        ProcMacro->>Core: mangle_module_path(P)
        Core-->>ProcMacro: module_name
        ProcMacro->>Core: mangle_theorem_harness(P, theorem_id)
        Core-->>ProcMacro: harness_name
        ProcMacro-->>Rustc: expanded_tokens_per_file_module
    end
    Rustc-->>Developer: compilation_success_or_error
```

Figure 7. Build-time theorem discovery and per-file proc-macro expansion flow.

Task 3.2.1 made the macro expansion intentionally structural and lint-neutral.
For each theorem file it emitted:

- a private module named by `mangle_module_path`,
- `include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/", P))`,
- `pub(super) mod kani`,
- one deterministic `pub(crate)` harness stub per theorem document using
  `mangle_theorem_harness`, and
- a private const array that references those stubs so normal builds did not
  report them as dead code.

Invalid theorem files now fail compilation through the proc-macro expansion
path using the existing schema loader in `crates/theoremc-core/src/schema` and
its deterministic diagnostics. This keeps theorem parsing, validation, and
compile-time code generation on one shared contract rather than introducing a
second parser in the macro crate.

### 7.2.2 Implementation decisions (Task 3.2.2)

Task 3.2.2 keeps the generated suite and per-file module contracts unchanged.
The generated Kani backend module is now gated with `#[cfg(kani)]`, and each
generated harness stub carries:

- `#[kani::proof]`, and
- `#[kani::unwind(n)]`, where `n` is read from that theorem document's
  validated `Evidence.kani.unwind` value.

The generated harness bodies remain empty stubs in this step. Phase 5 still
owns symbolic input generation, assumptions, assertions, witnesses, and action
lowering.

The per-file module also carries a tightly scoped
`#[allow(unexpected_cfgs, reason = "...")]`. This is needed because `cfg(kani)`
is supplied by Kani rather than by Cargo feature configuration. A consumer that
does not register the cfg needs the diagnostic suppressed; a consumer that does
register it would leave an `expect` unfulfilled, which `-D warnings` turns into
an error. The macro cannot know which configuration it expands into, so only
`allow` is correct for both, and it is scoped to the generated module and names
one lint. The action and referenced-type probes are emitted inside that module,
so they share the scope; that is the narrowest boundary the current emission
supports. Two behavioural scenarios build independent consumers with
`RUSTFLAGS=-D warnings`, one registering `cfg(kani)` and one not, and both must
compile. In this workspace the repository's own `check-cfg` declares
`cfg(kani)` and `cfg(dylint_lib)`, so a new undeclared `cfg` still fails the
gate.

### 7.3 Binding probes

“Typecheck probes” are generated to make drift obvious. For every distinct
action referenced by `Let` or `Do`, `theorem_file!` reads the expected
signature from the document's `Actions` declaration, mangles the canonical
action name according to `docs/name-mangling-rules.md`, and emits an ordinary
Rust function-pointer coercion:

```rust
const _: fn(graph: &mut crate::hnsw::Graph, node: crate::hnsw::NodeId)
    -> Result<(), crate::hnsw::AttachError> =
    crate::theorem_actions::hnsw__attach_unode__h3f6b2a80c9d1;
```

Each probe is emitted as an anonymous `const _` item. The compiler still
type-checks the coercion, and the `_` name avoids `dead_code` lints without an
`#[allow]` attribute.

Missing action signature declarations fail as theorem schema diagnostics.
Missing exports and incompatible Rust action signatures fail as ordinary rustc
diagnostics against the generated probe. Placeholder probes such as
`fn(_) -> _` are forbidden because Rust infers those placeholders from the
current function item and therefore cannot detect signature drift.

Referenced-type probes are separate from action probes. For every distinct Rust
type mentioned by `Forall`, `Actions.params`, or `Actions.returns`,
`theorem_file!` emits one anonymous const block in the per-file module:

```rust
const _: () = {
    fn __theoremc_assert_referenced<T: ?Sized>() {}
    let _ = __theoremc_assert_referenced::<crate::account::Account>;
    let _ = __theoremc_assert_referenced::<crate::account::DepositCommand>;
};
```

The helper is declared once per theorem file and accepts `T: ?Sized`, so
reference-bearing and unsized-compatible type forms do not need separate probe
shapes. Types are deduplicated by the canonical token stream of `syn::Type`,
which treats insignificant whitespace differences such as `Vec<u8>` and
`Vec <u8>` as the same type. The probe resolves and type-checks the full
declared `syn::Type` expression, including nested generic arguments and
references, as Rust sees it in the theorem owner crate. It does not inspect
struct fields, decompose generic arguments for field-level checks, or
synthesize struct literals; Phase 5 harness emission owns those behaviours.

This ensures that renames, signature drift, or missing re-exports fail
compilation immediately, not “later when running theoremd”.

______________________________________________________________________

## 8. Kani backend (MVP)

Status: Kani harness-stub emission is implemented today inside
`theoremc-macros`. Kani body/step emission — symbolic bindings, assumptions,
invocations, assertions, and witnesses — remains planned. Only the harness
function skeleton in §8.1 is emitted today; the body/step semantics described
in the remaining subsections are the planned target.

For screen readers: this flowchart shows `theoremc-macros` consuming `.theorem`
sources and producing three outputs — Kani harness stubs, action and type
probes, and the planned Kani body/step emission. The planned body/step emission
populates the harness stubs, and the harness stubs feed Kani execution.

```mermaid
flowchart TD
  T[".theorem sources"] --> PM["theoremc-macros"]
  PM --> H["Kani harness stubs"]
  PM --> P["Action and type probes"]
  PM --> KB["Kani body/step emission (planned)"]
  KB --> H
  H --> CK["Kani execution"]
```

Figure: emission paths from `.theorem` sources through `theoremc-macros`.
Harness stubs and probes are implemented; body/step emission is planned and
fills in the harness bodies the stubs declare.

### 8.1 Harness generation strategy

Step 1 is partly realized today: `theoremc-macros` emits one parameterless
`pub(crate)` harness per theorem, carrying `#[kani::proof]` and
`#[kani::unwind(n)]`, with an empty body. Steps 2 to 6 are the planned Kani
body/step emission, including the `Prove` assertions of step 6.

For each theorem:

1. Create a parameterless proof harness function (the Kani unit of
   verification).[^2]
2. For `Forall` variables:

   - emit `let x: Ty = kani::any();` (symbolic input).[^2]
3. Emit all `Assume` expressions as `kani::assume(<expr>);`.
4. Emit `Let` bindings (in order).
5. Execute `Do` steps:

   - `call` → invoke action
   - `must` → invoke + assert success + unwrap
   - `maybe` → symbolic boolean guard around nested steps
6. Emit `Prove` assertions using `assert!(expr, because)`.

### 8.2 Must/maybe codegen rules (precise)

- `must` maps a fallible outcome into a proof obligation by asserting
  `Ok`/`Some` before unwrapping.
- `maybe` introduces a fresh boolean `kani::any::<bool>()` and branches; Kani
  explores both.[^9]

### 8.3 Vacuity and “unknown” results

Kani documents that `UNREACHABLE` means a check is unreachable and the property
holds vacuously, and it reports reachability for assertion macros.[^4]
Therefore, the planned reporting flow is:

- `theoremd` treats `UNREACHABLE` as failure unless explicitly expected,
- and requires nontriviality witnesses unless vacuity is explicitly justified.

### 8.4 Nontriviality witnesses (required by default)

To prevent “green but meaningless” harnesses:

- Theorem documents must include `Witness:` with at least one `cover` entry.
- `Witness` entries compile to `kani::cover!` markers.
- Vacuity may be accepted only when `Evidence.kani.allow_vacuous: true` and
  `Evidence.kani.vacuity_because` is present.

This is a direct response to the vacuity risk described above.[^4]

### 8.5 Concrete playback (debugging ergonomics)

Kani’s usage supports concrete playback generation (replaying counterexamples
as concrete tests), which turns a model-checker failure into a reproducible
unit test for humans.[^8] Planned `theoremd` reporting integrates this by
re-running failed harnesses with the relevant Kani flags and attaching the
produced playback to reports (MVP: `print`; later: `inplace` workflows).

### 8.6 Internal harness plan and its verified scope kernel

`theoremc_core::harness_plan` is an internal, backend-neutral model between
validated schema types and any backend renderer (ADR-0006). It is unstable, is
hidden from rendered documentation, and carries no semantic-versioning
commitment; the `theoremc` facade does not re-export it.

**Representation.** A plan is a `TheoremIdentity` (normalized relative
`TheoremPath` plus `TheoremName`), a `PlanProvenance` (zero-based YAML document
index), an `EvidencePlan` (vacuity policy plus backend-indexed Kani evidence),
and a finite ordered list of `Operation`s. An `ObligationId` is
`section[position]` with a zero-based position, and its section always agrees
with its operation's kind because the typed constructors derive both.
`TheoremPath` rejects absolute paths, Windows drive prefixes on every host, and
`..` segments, while preserving `./` components as the existing theorem-file
policy does; canonical removal of leading `./` remains roadmap 4.2.2.

Binding, parameter, and record-field names are distinct validated newtypes;
source binding names reject `_` and the reserved renderer prefix `__theoremc`.
`RustType` and `RustExpression` retain the author's trimmed source and
canonical token text, and compare by the canonical text. Every author-written
predicate is an explicit `Predicate::OpaqueRust`. Argument values are a
literal, a binding reference, or a list; struct-literal records appear only at
an argument root and only for a declared path type with no generic arguments,
after removing parentheses and at most one reference layer. Passing modes
unwrap parenthesized types as well as parser groups: `(&u8)` is a shared borrow
and `(&mut u8)` is a mutable borrow. `InvocationSite::Let` requires a result
binding at both `Operation::let_call` and `ResolvedInvocation::try_new`.

Plans exist only through `HarnessPlan::try_new`, which validates every
plan-level invariant: no use before its definition, no repeated binding, no
repeated obligation identity, one signature per canonical action name, and a
source witness when the vacuity policy requires one. The first error is chosen
deterministically: the earlier of the first scope violation and the first
inconsistent action signature, with scope before action at one operation, and
missing-witness checked only once both structural scans are clean.

The representation boundary is test-enforced in
`crates/theoremc-core/src/harness_plan/boundary_tests.rs`, which parses all
fifteen production module sources with `syn`. It checks every `use` tree,
alias, and path in types and expressions; resolves aliases through module and
block scopes; rejects crate-internal modules outside the shared allow-list
(`canonical_action_name`, `harness_plan`, `path_format`, `rust_syntax`,
`schema`), including glob imports from such modules and from the crate root and
relative `self`/`super` paths normalized against the source module; and
requires every crate-local field type, resolved to its module-qualified
identity, to be a locally declared type or an allow-listed leaf. Seed controls
exercise the same predicate that guards the production sources.

**Verified kernel.** `harness_plan::kernel` reduces operations to scope events
carrying interning ordinals, and reports the first violation in operation order.
`verus/scope_kernel.rs` (model, exact scan proofs, executable mirror, and
renaming proof modules) states the same scan over arbitrary finite sequences,
proves `L-prefix` (appending an event extends a well-formed prefix exactly when
it is admissible), `L-sound` and `L-complete` (the scan accepts exactly the
well-formed sequences), exact `L-first` (the reported violation is the least
one, its kind is the local rule with the first undefined-use position, and the
executable result equals `scan(events@)`), and `L-renaming` (independent
injective renamings of binding and identity domains preserve the scan result).
The marked production bodies are textually mirrored in
`verus/scope_kernel/exec.rs`, and
`crates/theoremc-runner/tests/verus_mirror.rs` fails the ordinary test gate
when the two drift, after validating that every dropped `// ghost` line is
proof-only. The mirror checker covers marked executable bodies only, not
signatures, data definitions, callers, or adapter semantics. The proof's
trusted assumptions are the pinned Verus/Z3 toolchain, the semantics of the
`vstd` sequence and integer operations it uses, and `syn`'s parsing; the
executable claim is scoped to representable indices and successful allocations.

The proof covers the flat scan only. Operation decoding, leaf validity,
action-signature consistency, and opaque-expression validity have separate
evidence: `rstest` tables for the adapter, an independent exhaustive oracle,
generated differential tests, and the validator's precedence tests. The
generated differential run compares 1,024 sampled sequences with the production
kernel and asserts minimum counts for every non-vacuity class. Rust
compilation, backend capability, and theorem execution are not established by
those tests and remain future validation for the later backend work. Nested
`maybe` scopes arrive in roadmap 5.2.3, and roadmap 5.2.4 must extend or
generalize this kernel with a scope stack.

______________________________________________________________________

## 9. Reporting (`theoremd`)

`theoremd` is a planned reporter CLI. It will run theorem suites and generate
artefacts:

- Human-friendly report (Markdown/HTML).
- CI formats (JUnit XML, Cucumber JSON) to integrate with existing “test
  dashboards”.

Report content per theorem:

- stable theorem ID (`normalized_path#Theorem`)
- name, about, tags, backend
- assumptions (with “because”)
- steps (Do/Let) with pass/fail and any “must failed” counterexample context
- prove assertions (each labelled by its “because”)
- witness coverage results
- evidence config (unwind, expected status)
- diagnostic code and structured arguments (machine-readable)
- English fallback message text
- optional localized message text (when a localizer is provided)
- result status: success/failure/unreachable/undetermined
- concrete playback artefact (on failure)

Theoremd also supports ID migration aliases via
`theorems/theorem-id-aliases.yaml`:

- old canonical ID → new canonical ID
- acyclic alias graph required
- each deprecated ID resolves to exactly one canonical ID

Machine-facing artefacts remain deterministic regardless of locale:

- compile-time diagnostics from proc macros and code generation are always
  emitted in deterministic English,
- CI outputs (for example JUnit XML, Cucumber JSON, and future JSON reports)
  always include stable diagnostic codes and structured fields,
- localized human text is an optional projection, not a required field for
  machine consumers.

______________________________________________________________________

## 10. Enforcement (guardrails, not the primary binding mechanism)

Enforcement is used to discourage bypass and to prevent architectural drift
inside the schema subsystem. The boundary policy is defined by ADR-0003.

### 10.1 Architectural boundary rules

The normative boundary rules are defined in
[ADR-0003 §1](adrs/adr-0003-architectural-boundary-enforcement-for-schema-layers.md#1-adopt-an-explicit-schema-layer-contract)
and
[ADR-0003 §2](adrs/adr-0003-architectural-boundary-enforcement-for-schema-layers.md#2-use-module-visibility-as-the-first-enforcement-layer).
This section focuses on enforcement tooling and rollout.

### 10.2 Enforcement stack and priority

| Tool                                     | Purpose                                                                     | Priority |
| ---------------------------------------- | --------------------------------------------------------------------------- | -------- |
| Module visibility and curated re-exports | Prevent accidental public exposure of internal adapter/diagnostic internals | High     |
| `cargo modules graph --acyclic --lib`    | Detect cycles in module dependencies                                        | High     |
| Clippy with wildcard-import deny         | Keep dependency edges explicit and reviewable                               | High     |
| Dylint custom lints                      | Catch forbidden layer-edge imports that visibility alone cannot express     | Medium   |
| `cargo-deny` policy checks               | Enforce architecture-sensitive dependency policy                            | Low      |

`theoremc-dylint` is a planned lint crate. It will provide lints using Dylint,
which runs Rust lints from dynamic libraries.[^10]

### 10.3 Minimal CI architecture gate

```shell
cargo modules graph --acyclic --lib
cargo clippy --workspace --all-targets --all-features -- \
  -D warnings -D clippy::wildcard_imports
# Optional in early rollout:
# cargo dylint theoremc_arch_lint --all -- -D warnings
```

Required external tools and expected versions are documented in
[ADR-0003 tooling prerequisites](adrs/adr-0003-architectural-boundary-enforcement-for-schema-layers.md#tooling-prerequisites-and-version-alignment).

Minimum viable product (MVP) Dylint rules:

- forbid `kani::assume` outside theoremc-generated harness modules,
- forbid `#[kani::proof]` harnesses that don’t carry a theoremc marker
  attribute, and
- flag schema layer edges that violate boundary rules (for example, domain
  types importing raw adapter modules),
- optionally flag direct use of “trust-introducing” constructs in future
  backends (Verus TCB guard).

______________________________________________________________________

## 11. Repository layout (workspace)

The canonical path map is maintained in
[repository layout](repository-layout.md). The current workspace contains the
root facade package, `crates/theoremc-build`, `crates/theoremc-core`,
`crates/theoremc-macros`, and `crates/test-helpers`. Planned components such as
non-Kani backend crates, `theoremd`, and `theoremc-dylint` are part of the
target architecture but are not current workspace members. Kani harness-stub
emission is implemented today inside `theoremc-macros`, which is a current
workspace member.

```plaintext
/
├── Cargo.toml
├── build.rs
├── src/
│   ├── lib.rs                 # public facade and generated-suite include
│   ├── main.rs                # placeholder binary entrypoint
│   └── arg_lowering.rs        # test-gated argument lowering prototype
├── crates/
│   ├── theoremc-build/
│   │   └── src/               # build-script preparation, discovery, suite writing
│   ├── test-helpers/
│   │   └── src/
│   │       └── lib.rs         # reusable integration-test helpers
│   ├── theoremc-core/
│   │   └── src/
│   │       ├── schema/        # serde-saphyr schema, validation, diagnostics
│   │       ├── mangle*.rs     # stable generated identifier rules
│   │       ├── collision.rs   # cross-document collision checks
│   │       └── theorem_file.rs # crate-relative theorem file loading
│   ├── theoremc-macros/
│   │   ├── src/               # theorem_file! proc macro implementation
│   │   └── tests/             # proc-macro compile fixtures
├── tests/
│   ├── features/              # rstest-bdd feature files
│   ├── fixtures/              # .theorem fixture corpus
│   └── common/                # shared integration-test support
└── docs/
    ├── contents.md
    ├── repository-layout.md
    ├── users-guide.md
    ├── developers-guide.md
    ├── theorem-file-specification.md
    └── theoremc-design.md
```

______________________________________________________________________

## 12. Risks and mitigations

This borrows the risk framing from the attached exploration but applies it to
the settled syntax and the “no inline Rust blocks” rule.

### 12.1 Vacuous success and over-constraint

Risk: a theorem “passes” because the harness never reaches the assertion (
`UNREACHABLE`) or constraints remove all interesting executions.

Mitigation:

- treat `UNREACHABLE` as failure by default, surfaced explicitly in reports,
  per Kani’s definition.[^4]
- support nontriviality witnesses (`cover`/`Witness`).
- encourage `maybe` branching and “sometimes” witnesses when Stateright is
  added later.

### 12.2 State-space explosion

Risk: naïve `maybe` usage on nested loops turns a proof into “CBMC melts your
laptop”.

Mitigation:

- require explicit `Evidence.kani.unwind` so bounds are visible.[^2]
- warn in docs when a theorem contains many `maybe` steps or nested heuristics.
- recommend action design that keeps search space tight (fixture builders,
  bounded domains).

### 12.3 Drift and bypass

Risk: engineers bypass theoremc and write raw Kani harnesses, fragmenting the
assurance story.

Mitigation:

- make theorem suites pleasant enough that bypassing is socially awkward,
- enforce with Dylint lints where desired.[^10]

### 12.4 YAML parser safety / weird YAML features

Risk: YAML anchors/aliases/merge keys create confusing specs or parser issues.

Mitigation:

- use `serde-saphyr`, which is built on the saphyr parser ecosystem and focuses
  on robust, panic-free deserialization without unsafe code in the library
  layer.[^1]
- define a strict schema; reject unknown keys; keep args shaping deterministic.
- optionally disable/limit YAML features via `serde-saphyr` options if the
  crate exposes them (implementation detail).

______________________________________________________________________

## 13. Future backends (brief)

The schema is intentionally constrained in its narrative and step structure.

- **Verus**: `Forall` maps naturally to quantification, `Assume` to
  preconditions, `Prove` to ensures/lemmas. `maybe` means “for all booleans”
  branching. The biggest design work is the proof-hint workflow and the TCB
  budget reporting.

- **Stateright**: `Do` steps become model actions; `Prove` maps to `always`
  properties; add an explicit `Sometimes:` or `Witness:` section for
  reachability checks.

- **Alloy**: `alloy2theorem` generates draft theorem docs from discovered
  invariants, but `.theorem` remains the source of truth.

______________________________________________________________________

## Appendix A: Data model sketch

```mermaid
erDiagram
  TheoremDoc ||--o{ VarDecl : "forall"
  TheoremDoc ||--o{ Assumption : "assume"
  TheoremDoc ||--o{ LetBinding : "let"
  TheoremDoc ||--o{ Step : "do"
  TheoremDoc ||--o{ Assertion : "prove"
  TheoremDoc ||--|| Evidence : "evidence"

  Step ||--o{ Step : "nested (maybe)"

  LetBinding {
    string name
    Step one_step
  }

  Step {
    enum kind  "call|must|maybe"
    string action
    map args
    string as
    string because
  }
```

______________________________________________________________________

## Appendix B: Why `serde-saphyr` (explicit)

`serde-saphyr` is explicitly positioned as a strongly typed YAML deserializer
built on a pure-Rust YAML parser, with goals including being panic-free on
malformed input and avoiding unsafe code in the library layer.[^1] That aligns
with theoremc’s threat model: theorems are build inputs and will be fed to CI;
they must not be able to crash the compiler toolchain via malicious YAML.

______________________________________________________________________

To push this specification one notch further into “ready for implementation”,
the next most valuable addition would be a complete, concrete YAML schema
reference (field-by-field) and the precise mangling rules for action names and
harness names. The remaining work is mostly engineering.

[^1]: <https://docs.rs/crate/serde-saphyr/latest?utm_source=chatgpt.com>
      "serde-saphyr 2.0.0"
[^2]: <https://model-checking.github.io/kani/reference/attributes.html?utm_source=chatgpt.com>
       "Attributes - The Kani Rust Verifier"
[^3]: <https://docs.rs/serde-saphyr?utm_source=chatgpt.com> "serde_saphyr -
      Rust"
[^4]: <https://model-checking.github.io/kani/verification-results.html?utm_source=chatgpt.com>
       "Verification results - The Kani Rust Verifier"
[^5]: <https://docs.rs/inventory> "<https://docs.rs/inventory>"
[^6]: <https://doc.rust-lang.org/cargo/reference/build-scripts.html>
      "<https://doc.rust-lang.org/cargo/reference/build-scripts.html>"
[^7]: <https://doc.rust-lang.org/std/macro.include_str.html?utm_source=chatgpt.com>
       "include_str in std"
[^8]: <https://model-checking.github.io/kani/usage.html?utm_source=chatgpt.com>
      "Using Kani - The Kani Rust Verifier"
[^9]: <https://arxiv.org/html/2510.01072v1?utm_source=chatgpt.com> "Lessons
      Learned So Far From Verifying the Rust Standard …"
[^10]: <https://github.com/trailofbits/dylint>
       "<https://github.com/trailofbits/dylint>"
