# User's guide

This guide covers the behaviour and application programming interface (API) of
the `theoremc` library from the perspective of a library consumer.

## Build integration

Add `theoremc` as both a dependency and a build dependency. No published
`theoremc` version exists yet, so the path below points to a local checkout.
Adjust it for the layout of the adopting crate and checkout.

```toml
[dependencies]
theoremc = { path = "../theoremc" }

[build-dependencies]
theoremc = { path = "../theoremc" }
```

Use the stable one-line build script:

```rust
fn main() { theoremc::build::emit_suite_from_env_or_exit(); }
```

The helper reads Cargo's `CARGO_MANIFEST_DIR` and `OUT_DIR`, discovers theorem
files, writes the generated suite, emits Cargo directives, and exits with
status 1 after reporting a classified error. Include the generated source
behind the declared cfg:

```rust
#[cfg(theoremc_has_theorems)]
use theoremc::theorem_file;

#[cfg(theoremc_has_theorems)]
include!(concat!(env!("OUT_DIR"), "/theorem_suite.rs"));
```

`theoremc::build::HAS_THEOREMS_CFG` names the cfg, and
`theoremc::build::SUITE_FILE_NAME` is the canonical generated filename,
`theorem_suite.rs`. `concat!` accepts literals rather than a constant, so the
include path spells out that filename. The empty-suite case needs no include
because the cfg is absent. Import `theorem_file` so each generated invocation
resolves in the including crate.

Discovery walks `theorems/` recursively, accepts only `.theorem` files, and
sorts crate-relative paths segment-wise by UTF-8 bytes. Symbolic links are
rejected (`build.symlink_unsupported`). A non-UTF-8 entry is rejected
(`build.non_utf8_entry`) because generated paths and Cargo directives are
UTF-8. A non-UTF-8 `OUT_DIR` is also unsupported: `cap_std::fs_utf8::Dir` is
the output capability type, and the adapter reports
`build.non_utf8_environment` when Cargo supplies that value without valid UTF-8.

A discovered theorem path with a line break or trailing Unicode whitespace is
retained in the suite, but its individual rerun directive is omitted and Cargo
receives a `build.unwatched_path` warning. The root `theorems/` watch covers
changes below it. Emitting any rerun directive disables Cargo's default
rerun-on-any-package-change behaviour, so builds must rely on the declared
watches.

Build failures use stable diagnostic codes: `build.missing_environment`,
`build.non_utf8_environment`, `build.open_directory`, `build.discovery_io`,
`build.theorem_root_not_directory`, `build.symlink_unsupported`,
`build.non_utf8_entry`, and `build.suite_write`. The codes are provisional
until roadmap task 8.1.2 defines their compatibility policy. Diagnostic prose
may change.

The repository does not need a pre-seeded `theorems/` directory. On the
supported toolchain, theoremc watches the root `theorems` path even when it is
absent, so creating the directory and adding the first theorem later still
causes the next build to rerun the build script.

Only files ending in `.theorem` are treated as theorem inputs. However, the root
`theorems/` directory is watched so Cargo can notice newly created theorem
trees. As a result, changes elsewhere under that watched directory may still
rerun the build script even though non-`.theorem` files are not parsed or fed
into later theorem compilation steps.

After discovery, theoremc compiles each discovered theorem file through the
public `theorem_file!` proc macro. Each invocation expands to a deterministic
private per-file module, includes the theorem source via
`include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/", P))`, and creates one
stable Kani proof harness stub per theorem document in that file.
`Evidence.kani` is required for every theorem compiled by `theorem_file!`;
omitting it fails macro expansion with `MissingKaniEvidence`. The generated
Kani module is compiled only when `cfg(kani)` is active, so ordinary
`cargo build` does not require Kani to be installed or available as a
dependency. Invalid theorem files therefore fail the Rust build during macro
expansion, using the same schema diagnostics returned by
`load_theorem_docs_with_source` or the macro-specific missing Kani evidence
diagnostic.

### Strict-warning consumers

The generated per-file module carries a scoped
`#[allow(unexpected_cfgs, reason = "...")]`, so consumers build cleanly whether
they register `cfg(kani)` or leave it unregistered. Both configurations compile
under `RUSTFLAGS=-D warnings`. Earlier expansions emitted `expect` instead,
which failed strict-warning builds that registered `cfg(kani)`. The
[design document](theoremc-design.md) records the rationale. No consumer change
is required.

## Theorem file loading

`theoremc-core` exposes `load_theorem_file_from_manifest_dir` as the shared
entry point for reading and validating a crate-relative `.theorem` file. The
`theorem_file!` proc-macro delegates to this function at compile time.

### Path validation rules

Theorem paths passed to `theorem_file!` must satisfy all of the following:

- The path must be relative (not starting with `/` or a Windows drive prefix
  such as `C:`).
- The path must not contain `..` components.
- The path is resolved relative to the consuming crate's `CARGO_MANIFEST_DIR`.

The macro normalizes backslash separators (`\`) to forward slashes (`/`) before
loading the theorem file and deriving generated module or harness names.

Paths that violate any rule cause a compile-time error at the macro call site.

### Error variants

`TheoremFileLoadError` is the error type returned by
`load_theorem_file_from_manifest_dir`. Its variants are:

| Variant              | When raised                                                |
| -------------------- | ---------------------------------------------------------- |
| `OpenManifestDir`    | The manifest directory cannot be opened                    |
| `InvalidTheoremPath` | The path is absolute, contains `..`, or has a drive prefix |
| `ReadTheoremFile`    | The theorem file cannot be read                            |
| `EmptyTheoremFile`   | The file contains no YAML theorem documents                |
| `InvalidTheoremFile` | Schema parsing or validation fails                         |

### Example

```rust
use camino::Utf8Path;
use theoremc_core::load_theorem_file_from_manifest_dir;

let manifest_dir = Utf8Path::new(env!("CARGO_MANIFEST_DIR"));
let docs = load_theorem_file_from_manifest_dir(
    manifest_dir,
    Utf8Path::new("tests/fixtures/my_theorem.theorem"),
)
.expect("theorem file should be valid");
assert!(!docs.is_empty());
```

## Theorem document schema

A `.theorem` file is a UTF-8 text file containing one or more YAML (YAML Ain't
Markup Language) documents. Multiple documents within a single file are
separated by `---`. Each document describes one theorem.

### Loading theorem documents

Use `theoremc::schema::load_theorem_docs` to parse a `.theorem` file's contents
into a vector of `TheoremDoc` structs:

```rust
use theoremc::schema::load_theorem_docs;

let yaml = std::fs::read_to_string("theorems/my_theorem.theorem")?;
let docs = load_theorem_docs(&yaml)?;
```

The function:

- Deserializes one or more YAML documents from the input string.
- Rejects unknown keys (any key not defined in the schema causes an error).
- Validates theorem identifiers and `Forall` keys against the identifier
  rules (see below).
- Validates `Forall` and `Actions` type strings as Rust types, rejecting free
  named lifetimes such as `&'a T`.
- Enforces non-empty constraints on string fields (see below).
- Returns `Err(SchemaError)` with an actionable message on failure.

When a concrete source path is available (for example, a fixture path or
project file path), prefer `load_theorem_docs_with_source` so diagnostics
include that source identifier:

```rust
use theoremc::schema::{SourceId, load_theorem_docs_with_source};

let source = "theorems/my_theorem.theorem";
let yaml = std::fs::read_to_string(source)?;
let docs = load_theorem_docs_with_source(&SourceId::new(source), &yaml)?;
```

#### Deserialization boundary

The document and step domain types in `theoremc::schema` — `TheoremDoc` and its
subordinate structures — do not implement `Deserialize`. The two loader
functions above are the deserialization boundary: they decode YAML into
crate-private raw shapes, validate action names, and convert into the public
domain types. Code that holds or passes domain values obtains them from the
loader rather than deserializing into them directly. Construct an action name
with `CanonicalActionName::new`, as described under
[subordinate types](#subordinate-types). `TheoremName`, `ForallVar`, and
`TheoremValue` are the deliberate exceptions and still implement `Deserialize`:
the first two so identifier validation cannot be bypassed, and `TheoremValue`
because its no-null rule is enforced by that implementation.

### Top-level fields

Every theorem document is a YAML mapping with the following fields. Keys use
`TitleCase` canonically, but lowercase aliases are also accepted (e.g.,
`Theorem` or `theorem`).

| Field      | Type                               | Required                                   | Default             | Notes                                                                                                                                                               |
| ---------- | ---------------------------------- | ------------------------------------------ | ------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `Schema`   | integer                            | no                                         | `None` when omitted | Forwards compatibility; omitted values are represented as `None`, and the loader preserves the distinction between omitted and explicitly declared `Schema` values. |
| `Theorem`  | string                             | **yes**                                    | —                   | Must be a valid identifier (see below).                                                                                                                             |
| `About`    | string                             | **yes**                                    | —                   | Human-readable description of intent. Must be non-empty after trimming.                                                                                             |
| `Tags`     | list of strings                    | no                                         | `[]`                | Metadata for filtering and reporting.                                                                                                                               |
| `Given`    | list of strings                    | no                                         | `[]`                | Narrative context (no codegen impact).                                                                                                                              |
| `Forall`   | map (identifier → type)            | no                                         | `{}`                | Symbolic quantified variables.                                                                                                                                      |
| `Assume`   | list of `Assumption`               | no                                         | `[]`                | Constraints on symbolic inputs.                                                                                                                                     |
| `Witness`  | list of `WitnessCheck`             | no                                         | `[]`                | Non-vacuity witnesses.                                                                                                                                              |
| `Let`      | map (identifier → `LetBinding`)    | no                                         | `{}`                | Named fixtures.                                                                                                                                                     |
| `Do`       | list of `Step`                     | no                                         | `[]`                | Theorem step sequence.                                                                                                                                              |
| `Actions`  | map (canonical action → signature) | required when `Let`/`Do` reference actions | `{}`                | Maps canonical action names to Rust signatures used by `Let`/`Do` probes. See [Declaring action signatures](#declaring-action-signatures).                          |
| `Prove`    | list of `Assertion`                | **yes**                                    | —                   | Proof obligations.                                                                                                                                                  |
| `Evidence` | `Evidence`                         | **yes**                                    | —                   | Backend configuration.                                                                                                                                              |

`Schema` is optional. When it is omitted, `TheoremDoc::schema` is `None` and
stays unspecified in the Rust model: the loader does not store a default of
`1`. Omission selects the version 1 compatibility profile when the document is
interpreted, so `None` and `Some(1)` mean the same thing semantically while
remaining distinguishable in the parsed document.

### Accepted schema evolution (pending implementation)

The table above describes the current assertion-only API. Accepted
[RFC 0001](rfcs/rfc-0001-semantic-law-templates-over-composable-primaries.md)
fixes omitted `Schema` as version 1 permanently and adds explicit `Schema: 2`
for mixed opaque assertions and structured laws. Merely setting `Schema: 2`
does not enable law support in the current implementation.

[Roadmap step 5.4](roadmap.md#54-integrate-rfc-0001-semantic-laws-through-the-proven-kani-path)
tracks version validation, law parsing, and Kani lowering after the working
version 1 proof path. The planned public `prove` field becomes
`Vec<ProofObligation>` rather than `Vec<Assertion>` at a documented breaking
release boundary. Existing version 1 files require no migration. The
[theorem-file specification](theorem-file-specification.md#310-prove-required)
defines the accepted target contract and links to law examples.

### Identifier rules

Theorem names and `Forall` map keys must satisfy:

- Match the ASCII pattern `^[A-Za-z_][A-Za-z0-9_]*$`.
- Must **not** be a Rust reserved keyword (`fn`, `let`, `match`, `type`,
  `self`, `Self`, `async`, `yield`, etc.).

Invalid identifiers produce an `InvalidIdentifier` error with a message
explaining why the identifier was rejected.

### Non-empty constraints

All string fields that carry semantic content must be non-empty after trimming
(leading and trailing whitespace removed using Unicode-aware `str::trim()`).
The loader rejects documents where any of the following fields are empty or
contain only whitespace:

- `About`
- `Assumption.expr` and `Assumption.because`
- `Assertion.assert` and `Assertion.because`
- `WitnessCheck.cover` and `WitnessCheck.because`
- `KaniEvidence.vacuity_because` (when present)

The loader also enforces these structural constraints:

- The `Prove` section requires at least one assertion.
- `Evidence.kani.unwind` accepts only positive integers (> 0).
- At least one `Witness` entry is required when `allow_vacuous` is omitted or
  explicitly `false`.
- `allow_vacuous: true` is accepted only with a non-empty
  `vacuity_because` rationale.

### Expression syntax validation

The expression fields `Assumption.expr`, `Assertion.assert`, and
`WitnessCheck.cover` must contain syntactically valid Rust expressions. The
loader parses each expression using `syn::Expr` and rejects any expression that
is not a single, value-producing form.

Accepted forms include comparisons, function and method calls, boolean
literals, identifiers, arithmetic, `if` expressions, `match` expressions,
closures, field access, and other standard Rust expressions:

```yaml
Assume:
  - expr: "amount <= (u64::MAX - balance)"
    because: prevent overflow
Prove:
  - assert: "result.is_valid()"
    because: account invariants hold
Witness:
  - cover: "if x > 0 { x } else { 1 }"
    because: positive branch is exercised
```

Rejected forms include statement blocks, loops (`for`, `while`, `loop`), `let`
bindings, `unsafe`/`async`/`const` blocks, assignments, and flow-control
statements (`return`, `break`, `continue`):

```yaml
# These will be rejected:
Assume:
  - expr: "{ let x = 1; x > 0 }"    # block expression
  - expr: "for i in 0..10 { }"       # for loop
  - expr: "x = 5"                    # assignment
```

### Step and Let binding validation

The loader validates the structural constraints of `Let` bindings and `Do`
steps:

- Every `ActionCall.action` field (in both `Let` bindings and `Do` steps) must
  follow canonical action-name grammar: `Segment ("." Segment)+` (at least one
  `.` separator). A blank action name fails this check and is reported as
  `invalid canonical action name '': must contain at least two dot-separated
  segments`.
- Each canonical action-name segment must match
  `^[A-Za-z_][A-Za-z0-9_]*$` and must not be a Rust reserved keyword.
- Every `MaybeBlock.because` field must be non-empty after trimming.
- Every `MaybeBlock.do` list must contain at least one step (an empty `maybe`
  block is meaningless).
- Validation recurses into nested `maybe` blocks. A `maybe` containing another
  `maybe` with a blank `because` is caught with a full path context (e.g.,
  `"Do step 2: maybe.do step 1: maybe.because must be non-empty"`).
- `Let` bindings accept only `call` or `must` variants. A `maybe` block inside
  `Let` is rejected at the deserialization level.

### Subordinate types

**Assumption**: a constraint on symbolic inputs. Both `expr` and `because` are
required and must be non-empty after trimming.

```yaml
Assume:
  - expr: "amount <= u64::MAX"
    because: "prevent overflow"
```

**Assertion**: a proof obligation. Both `assert` and `because` are required and
must be non-empty after trimming.

```yaml
Prove:
  - assert: "balance == expected"
    because: "deposit adds to balance"
```

**WitnessCheck**: a non-vacuity witness. Both `cover` and `because` are
required and must be non-empty after trimming.

```yaml
Witness:
  - cover: "amount == 50"
    because: "mid-range deposit is exercised"
```

**LetBinding**: a named value binding. Must be one of `call` or `must`.

```yaml
Let:
  params:
    must:
      action: account.params
      args: { max_balance: 1000 }
  result:
    call:
      action: account.deposit
      args: { account: { ref: a }, amount: { ref: amount } }
```

**Step**: an element of the `Do` sequence. Must be one of `call`, `must`, or
`maybe`.

```yaml
Do:
  - call:
      action: account.deposit
      args: { account: { ref: a }, amount: 100 }
  - must:
      action: account.validate
      args: { account: { ref: result } }
  - maybe:
      because: "optional second deposit"
      do:
        - call:
            action: account.deposit
            args: { account: { ref: result }, amount: 10 }
```

**ActionCall**: an invocation of a theorem action.

- `action` (required): dot-separated action name (e.g., `account.deposit`).
- `action` must use canonical grammar (`Segment ("." Segment)+`), where each
  segment is an ASCII identifier and not a Rust reserved keyword.
- In the Rust model this field is a `CanonicalActionName`, not a `String`, and
  `TheoremDoc::actions` is keyed by `CanonicalActionName` too. The loader
  validates once during decoding, so consumers compare or read `as_str()`
  instead of re-parsing. Construct a value with `CanonicalActionName::new`,
  which returns `InvalidCanonicalActionName` on malformed input.
- `args` (required): mapping of parameter name to value.
- `as` (optional): binding name for the return value.

**Evidence**: backend configuration. Currently, supports `kani`, with `verus`
and `stateright` as placeholders. The `Evidence` section is required for every
theorem document, and `theorem_file!` requires an `Evidence.kani` entry so it
can generate the Kani proof harness. Omitting `Evidence.kani` causes macro
expansion to fail with `MissingKaniEvidence`.

```yaml
Evidence:
  kani:
    unwind: 10
    expect: SUCCESS
```

**KaniEvidence** fields:

- `unwind` (required): positive integer, must be > 0 (loop unwinding bound).
- `expect` (required): one of `SUCCESS`, `FAILURE`, `UNREACHABLE`, or
  `UNDETERMINED`.
- `allow_vacuous` (optional, default `false`): whether vacuous success is
  permitted. When omitted, behaviour is identical to `allow_vacuous: false`.
- `vacuity_because` (required when `allow_vacuous` is `true`): human-readable
  justification. Must be non-empty after trimming.

### Value forms in arguments

After YAML deserialization, each action argument value is decoded into an
`ArgValue` that distinguishes literals from variable references. This encoding
ensures that plain YAML strings are unconditionally treated as string literals
and variable references require the explicit `{ ref: <name> }` wrapper.

**Decoded argument types (`ArgValue`):**

- `ArgValue::Literal(LiteralValue::Bool(b))` — a YAML boolean (`true`/`false`).
- `ArgValue::Literal(LiteralValue::Integer(n))` — a YAML integer.
- `ArgValue::Literal(LiteralValue::Float(f))` — a YAML float.
- `ArgValue::Literal(LiteralValue::String(s))` — a plain YAML string. Plain
  strings are **always** string literals, regardless of whether a `Let` binding
  with the same name exists in the same theorem.
- `ArgValue::Reference(name)` — an explicit variable reference via
  `{ ref: <name> }`. The `name` must be a valid ASCII identifier
  (`^[A-Za-z_][A-Za-z0-9_]*$`) and must not be a Rust reserved keyword.
- `ArgValue::RawSequence(values)` — a YAML sequence. During proof harness
  generation (Phase 3), sequences are recursively lowered to `vec![...]` macro
  expressions. Nested sequences, scalars, and references are supported.
- `ArgValue::RawMap(map)` — any YAML map that is not a single-key sentinel
  wrapper. During proof harness generation (Phase 3), maps are lowered to
  struct literals using the expected parameter type name. Field values are
  lowered recursively. Multi-key maps are never treated as wrappers, even when
  one of their keys is `ref` or `literal`.

**Semantic stability invariant:** adding a new `Let` binding can never silently
change the meaning of an existing argument that was previously a plain string.
A plain string `"x"` always decodes as `ArgValue::Literal(String("x"))`, even
if a binding named `x` exists. To reference a binding, use `{ ref: x }`.

**Examples:**

```yaml
args:
  name: "hello"              # → ArgValue::Literal(String("hello"))
  count: 42                  # → ArgValue::Literal(Integer(42))
  enabled: true              # → ArgValue::Literal(Bool(true))
  graph_ref: { ref: graph }  # → ArgValue::Reference("graph")
  label: { literal: "graph" }  # → ArgValue::Literal(String("graph"))
  opts: { timeout: 30 }     # → ArgValue::RawMap (future: struct literal)
```

**Invalid reference targets** produce actionable error messages:

- `{ ref: "" }` — "ref value must not be empty"
- `{ ref: fn }` — "ref value 'fn' is a Rust reserved keyword"
- `{ ref: 123bad }` — "ref value '123bad' is not a valid identifier"
- `{ ref: 42 }` — "ref value must be a string identifier, not an integer"

**Explicit literal wrappers** produce string literals when the value is a
string. Non-string values are rejected:

- `{ literal: "graph" }` —
  `ArgValue::Literal(LiteralValue::String("graph"))`.
- `{ literal: "" }` — `ArgValue::Literal(LiteralValue::String(""))` (empty
  string is valid).
- `{ literal: 42 }` — "literal value must be a string, not an integer".
- `{ literal: true }` — "literal value must be a string, not a boolean".

**Lowering limitations** (current implementation):

- **Nested maps** within composite values (maps inside lists, or maps as field
  values within other maps) are not yet supported because field type
  information requires Phase 3 compile-time type probes. Attempts to lower
  nested maps produce a clear error directing users to use explicit
  let-bindings for nested struct construction. Top-level map arguments and
  lists of scalars/references are fully supported.
- **Type shape restrictions**: Only simple type paths (`MyStruct`,
  `module::Type`) are supported as expected parameter types. Generic types,
  references, and tuple types require explicit handling and may produce
  unsupported type errors during lowering.

**Supported YAML value forms** (summary):

- YAML booleans → Rust boolean literals (`true`, `false`).
- YAML integers → Rust unsuffixed integer literals (`42`, not `42i64`).
- YAML floats → Rust unsuffixed float literals (`99.5`, not `99.5f64`).
- YAML strings → Rust string literals (`"hello"`). Plain strings are always
  literals.
- YAML lists → `vec![...]` macro expressions (lowered recursively during Phase
  3 harness generation). Nested lists, scalars, and references are supported.
  Empty lists are allowed (`vec![]`).
- YAML maps → Rust struct literals (lowered during Phase 3 harness generation
  using the expected parameter type name). Field values are lowered
  recursively. Unknown fields, missing fields, and type mismatches surface as
  Rust compilation errors, not theoremc validation errors.
- Single-key sentinel wrappers: `{ ref: name }` → `ArgValue::Reference`,
  `{ literal: "text" }` → `ArgValue::Literal`. All other YAML maps (including
  multi-key maps such as `{ literal: "x", other: 1 }`) pass through as
  `ArgValue::RawMap` for struct-literal lowering.

### Error handling

`load_theorem_docs` and `load_theorem_docs_with_source` return
`Result<Vec<TheoremDoc>, SchemaError>`, where `SchemaError` has six variants:

- `Deserialize { message, diagnostic }` — YAML parsing or schema mismatch
  error.
- `InvalidIdentifier { identifier, reason }` — identifier validation failure.
- `InvalidActionName { action, reason }` — action name grammar or keyword
  validation failure.
- `ValidationFailed { theorem, reason, diagnostic, source }` — structural
  constraint violation (e.g., empty `Prove` section or no Evidence backend), or
  a raw-to-public decode failure with its original source error preserved.
- `MangledIdentifierCollision { message }` — two or more different canonical
  action names produce the same mangled Rust identifier.
- `DuplicateTheoremKey { theorem_key, collisions, diagnostic }` — two theorem
  documents loaded from the same source produce the same literal theorem key
  `{P}#{T}`, with structured collision diagnostics for each duplicate key.

For parse failures, validation failures, and duplicate theorem-key failures,
`diagnostic` includes structured location metadata when available:

- stable code (`schema.parse_failure` or `schema.validation_failure`),
- source identifier,
- line and column,
- deterministic fallback message.

Use `SchemaError::diagnostic()` to access this payload for custom rendering,
snapshot assertions, or editor integration. For duplicate theorem-key errors,
callers can also inspect
`SchemaError::DuplicateTheoremKey { theorem_key, collisions, diagnostic }`
directly to enumerate every colliding theorem key in stable order.

All variants produce actionable error messages suitable for display to theorem
authors.

### Minimal example

```yaml
Theorem: DepositInvariant
About: Depositing into an account preserves the balance invariant.
Forall:
  amount: u64
Assume:
  - expr: "amount <= u64::MAX - balance"
    because: "prevent overflow"
Witness:
  - cover: "amount == 50"
    because: "mid-range deposit is exercised"
Prove:
  - assert: "new_balance == balance + amount"
    because: "deposit adds exactly the deposited amount"
Evidence:
  kani:
    unwind: 10
    expect: SUCCESS
```

### Shared `&str` wrapper API

Theoremc uses thin `&'a str` wrappers internally, and exposes the constructor
and accessor they share as `theoremc::schema::StrNewtype`:

- `StrNewtype::new` wraps a `&str` in the wrapper type.
- `StrNewtype::as_str` borrows the wrapped slice back out.

The trait has a single blanket implementation over any wrapper whose inner type
is `&'a str`, so a newtype gains both methods by deriving its conversions
rather than writing them out:

```rust
use derive_more::{From, Into};
use theoremc::schema::StrNewtype;
use the_newtype::Newtype;

#[derive(Newtype, From, Into, Copy, Clone)]
struct Marker<'a>(&'a str);

let marker = Marker::new("witness");
assert_eq!(marker.as_str(), "witness");
```

Defining a wrapper this way requires `the-newtype` and `derive_more` as direct
dependencies of the defining crate; Cargo does not re-export them. Both methods
keep the names used before the trait existed, so existing callers only need to
import `StrNewtype` where the methods are called. The
[developer's guide](developers-guide.md) documents the trait bounds that make
the blanket implementation apply and how wrappers are added inside this
workspace.

## Declaring action signatures

Theorem files that reference actions in `Let` or `Do` must declare the expected
Rust signature for each referenced action in a top-level `Actions` mapping. The
theorem document is the source of truth for this contract; the macro checks it
against the Rust export during compilation.

```yaml
Actions:
  account.deposit:
    params:
      account: "&mut crate::account::Account"
      amount: u64
    returns: "Result<(), crate::account::DepositError>"
```

Each `Actions` key is the canonical action name used by `Let` and `Do`.
Parameter order is the order written in `params`, and `returns` defaults to
`()`. Parameter and return values are Rust type strings.

During `theorem_file!` expansion, theoremc mangles the canonical action name
and emits a compile-time probe of this form:

```rust
const _: fn(&mut crate::account::Account, u64) -> Result<(), crate::account::DepositError> =
    crate::theorem_actions::account__deposit__h05158894bfb4;
```

If the `crate::theorem_actions` export is missing, renamed, or has a different
signature, the theorem owner crate fails to compile.

A theorem file may hold several documents, and more than one of them may
declare the same action. Repeated declarations are expected and need not be
identical character for character, but they must describe the same Rust
signature. The first declaration in document order is the reference; a later
declaration that is not semantically equivalent is rejected. The diagnostic
names the action, both declaring theorems, and both signatures:

```text
error: referenced action `account.deposit` has conflicting Actions signatures:
theorem `FirstConflict` declares `fn(account: u64) -> bool`, but theorem
`SecondConflict` declares `fn(account: u32) -> bool`
 --> src/lib.rs:3:1
```

Equivalence requires the same parameter names in the same order as well as
equivalent types, so a declaration that renames or reorders a parameter
conflicts even when the parameter and return types are unchanged. Types are
compared by their parsed tokens, so insignificant whitespace such as `Vec<u8>`
versus `Vec < u8>` does not cause a conflict. Parenthesized types are not
normalized: `(u64)` and `u64` parse to different tokens and are reported as
conflicting, so write the grouped and ungrouped forms consistently.

The macro also emits referenced-type probes for every distinct type named by
`Forall`, `Actions.params`, and `Actions.returns`. These probes are ordinary
Rust items outside the Kani-only module, so missing or moved type paths fail in
normal `cargo build`:

```yaml
Forall:
  account: crate::account::Account
Actions:
  account.deposit:
    params:
      command: crate::account::DepositCommand
    returns: crate::account::DepositOutcome
```

If `crate::account::DepositCommand` is renamed or moved, compilation fails
while expanding `theorem_file!`. Referenced-type probes only check that Rust
can resolve the declared type path. Typed action probes separately check that
the mangled `crate::theorem_actions::*` function exists and has the declared
signature.

## Action name mangling

The `theoremc::mangle` module provides deterministic, injective transformation
of canonical action names into Rust identifiers. Each canonical action name
(e.g., `account.deposit`) is mangled into a unique identifier that resolves
into the `crate::theorem_actions` module.

### Mangling a canonical action name

Use `mangle_action_name` to transform a value that has already been validated
as a canonical action name:

```rust
use theoremc::mangle::{CanonicalActionName, mangle_action_name};

let name = CanonicalActionName::new("account.deposit")
    .expect("valid canonical action name");
let mangled = mangle_action_name(&name);
assert_eq!(mangled.slug(), "account__deposit");
assert_eq!(mangled.hash(), "05158894bfb4");
assert_eq!(mangled.identifier(), "account__deposit__h05158894bfb4");
assert_eq!(
    mangled.path(),
    "crate::theorem_actions::account__deposit__h05158894bfb4",
);
```

`mangle_action_name` takes `&CanonicalActionName`, so the grammar is checked
once when the value is constructed and is never re-validated during mangling.
When the input is still an untrusted string, use `try_mangle_action_name`; it
validates and returns `InvalidCanonicalActionName` on failure:

```rust
use theoremc::mangle::try_mangle_action_name;

let mangled = try_mangle_action_name("account.deposit")
    .expect("valid canonical action name");
assert_eq!(mangled.identifier(), "account__deposit__h05158894bfb4");
```

### Mangling algorithm

The algorithm follows `docs/name-mangling-rules.md`:

1. **Segment escape**: replace each `_` in a segment with `_u`. ASCII letters
   and digits are unchanged.
2. **Action slug**: split the canonical name on `.`, escape each segment, and
   join the escaped segments with `__`.
3. **Hash suffix**: compute `blake3(canonical_name.as_bytes())` and take the
   first 12 lowercase hex characters.
4. **Mangled identifier**: `{slug}__h{hash12}`.
5. **Resolution path**: `crate::theorem_actions::{identifier}`.

### Building-block functions

The individual building blocks are also public for reuse:

- `action_slug(&CanonicalActionName)` — produces the escaped slug.
- `try_action_slug(&str)` — validates a string first, then produces the slug.
- `hash12(&str)` — computes the 12-character blake3 hash prefix.

Per-segment escaping stays private to the module; `action_slug` exposes the
same behaviour over a whole canonical name.

### Injectivity guarantee

The escaping rule ensures that different canonical action names always produce
different mangled identifiers. For example, `a.b_c` (slug: `a__b_uc`) and
`a_b.c` (slug: `a_ub__c`) produce distinct slugs because `_` is escaped to `_u`
while segment boundaries use `__`.

## Mangled-identifier collision detection

The `theoremc::collision` module provides build-time collision detection for
mangled action-name identifiers across loaded theorem documents. The check runs
automatically as part of `load_theorem_docs` and
`load_theorem_docs_with_source`.

### What is checked

The check detects **mangled-identifier collisions**: two or more different
canonical action names that produce the same mangled Rust identifier. This is a
defensive safety net; the mangling algorithm is injective by design, so a
collision should never occur with well-formed input.

Multiple theorems referencing the same canonical action name is expected and
accepted — only distinct canonical names that collide after mangling trigger an
error.

When a collision is detected, the loader returns
`Err(SchemaError::MangledIdentifierCollision { message })` with a
human-readable report listing all colliding canonical names per mangled
identifier.

### Calling the check directly

The collision check can also be called independently:

```rust
use theoremc::collision::check_action_collisions;
use theoremc::schema::load_theorem_docs;

let docs = load_theorem_docs(yaml)?;
// The check already ran inside load_theorem_docs, but it can be
// re-run after combining documents from multiple files:
check_action_collisions(&docs)?;
```

### Typed action names in collision APIs

The collision APIs expose canonical action names as domain values:

- `referenced_actions(&[TheoremDoc])` returns
  `Vec<&CanonicalActionName>` in first-seen order.
- `ActionOccurrence::canonical` is a `&CanonicalActionName`.

Call `as_str()` on either value where a string slice is needed, for example for
display, for comparison against untrusted text, or as a key in a string-keyed
map.

## Per-file module naming

The `theoremc::mangle` module provides per-file module naming for `.theorem`
file paths. Each path is transformed into a deterministic, collision-resistant
Rust module name of the form:

```plaintext
__theoremc__file__{path_mangle(path_stem(P))}__{hash12(P)}
```

### Path mangling functions

- `path_stem(path) -> PathStem` — removes a trailing `.theorem` extension if
  present; otherwise returns `path` unchanged.
- `path_mangle(&PathStem)` — sanitizes a path stem into a Rust-identifier-safe
  fragment using the five-step algorithm from `docs/name-mangling-rules.md` §1:
  1. Replace `/` and `\` with `__`.
  2. Replace any character not in `[A-Za-z0-9_]` with `_`.
  3. Collapse consecutive `_` to a single `_`.
  4. Lowercase the result.
  5. If the result starts with a digit, prefix `_`.
- `hash12(path)` — computes the first 12 lowercase hex characters of the blake3
  digest of the **original** path string (not the mangled stem).

### Composite entry point

`mangle_module_path(path)` combines the building blocks and returns a
`MangledModule` struct with accessors:

```rust
use theoremc::mangle::mangle_module_path;

let m = mangle_module_path("theorems/bidirectional.theorem");
assert_eq!(m.stem(), "theorems/bidirectional");
assert_eq!(m.mangled_stem(), "theorems_bidirectional");
assert_eq!(m.hash(), "1fc14bdf614f");
assert_eq!(
    m.module_name(),
    "__theoremc__file__theorems_bidirectional__1fc14bdf614f",
);
```

### Collision resistance

Paths that differ only in characters lost during sanitization (e.g.,
`theorems/my-file.theorem` and `theorems/my_file.theorem`) produce the same
mangled stem but different module names because `hash12` operates on the
original path string. The 12-character blake3 hash suffix provides the real
disambiguator.

## Theorem harness naming

The `theoremc::mangle` module also provides deterministic theorem harness
naming for Kani proof functions. Each theorem document maps to a harness
identifier of the form:

```plaintext
theorem__{theorem_slug(T)}__h{hash12(P#T)}
```

Generated Kani proof harnesses live under the generated per-file module's
`kani` submodule. That submodule is gated with `#[cfg(kani)]`; ordinary Rust
builds still parse and validate theorem files, but they do not compile Kani
attributes or require the Kani crate. Kani-targeted builds can discover these
harnesses with their short harness identifiers or full module-qualified paths.

The generated module carries the scoped `allow(unexpected_cfgs)` described in
[Strict-warning consumers](#strict-warning-consumers), so a Kani-targeted build
compiles under `-D warnings` with or without an explicit `cfg(kani)`
registration.

Each generated harness currently has an empty body and carries:

- `#[kani::proof]`
- `#[kani::unwind(n)]`, where `n` comes from `Evidence.kani.unwind`

Final theorem step semantics, including symbolic inputs, assumptions,
assertions, witnesses, and action calls, are implemented in later roadmap steps.

Where:

- `P` is the literal theorem file path string supplied by the caller.
- `T` is the theorem identifier from the `Theorem` field.
- `theorem_key(P, T)` is the exact string `{P}#{T}`.
- `theorem_slug(T)` preserves identifiers already matching
  `^[a-z_][a-z0-9_]*$` and otherwise converts CamelCase deterministically,
  including acronym and digit boundaries.

### Harness naming helpers

- `theorem_key(path, theorem)` — returns the exact theorem key `{P}#{T}`.
- `theorem_slug(theorem)` — returns the deterministic harness slug.
- `mangle_theorem_harness(path, theorem)` — returns a `MangledHarness` with
  `theorem()`, `slug()`, `theorem_key()`, `hash()`, and `identifier()`
  accessors.

```rust
use theoremc::mangle::{hash12, mangle_theorem_harness, theorem_key, theorem_slug};

assert_eq!(
    theorem_key(
        "theorems/bidirectional.theorem",
        "BidirectionalLinksCommitPath3Nodes",
    ),
    "theorems/bidirectional.theorem#BidirectionalLinksCommitPath3Nodes",
);
assert_eq!(
    theorem_slug("BidirectionalLinksCommitPath3Nodes"),
    "bidirectional_links_commit_path_3_nodes",
);

let harness = mangle_theorem_harness(
    "theorems/bidirectional.theorem",
    "BidirectionalLinksCommitPath3Nodes",
);
assert_eq!(
    harness.identifier(),
    format!(
        "theorem__bidirectional_links_commit_path_3_nodes__h{}",
        hash12(&theorem_key(
            "theorems/bidirectional.theorem",
            "BidirectionalLinksCommitPath3Nodes",
        )),
    ),
);
```

### Duplicate theorem-key rejection

`load_theorem_docs_with_source` now rejects duplicate theorem keys before code
generation. In the current loader boundary this means a multi-document
`.theorem` source cannot declare the same `Theorem` identifier twice, because
both documents would produce the same literal theorem key `{source}#{Theorem}`.

The loader returns `SchemaError::DuplicateTheoremKey` with:

- the exact colliding theorem key,
- structured collision diagnostics naming every duplicate theorem-key
  occurrence in deterministic order, and
- a structured diagnostic pointing at the duplicate theorem field.

## Building from source

The repository's Cargo defaults and the Makefile development targets
(`make test`, `make lint`, `make typecheck` and the debug build) use the
parallel `rustc` frontend (`-Zthreads=8`) and, on Linux, the `mold` linker. On
Linux, install `mold` before building, because the configuration names it and a
build without it fails at link time. A release build (`make release`) and the
coverage build use neither: they assign their own `RUSTFLAGS`, which displaces
the configuration's flags, so a shipped artefact keeps the platform linker. To
build with the platform linker directly, assign an empty `RUSTFLAGS`:

```bash
RUSTFLAGS="" cargo build --release
```

The decision is recorded in
[ADR-0005](adrs/adr-0005-adopt-the-rust-build-standard-for-development-builds.md).
The contract tests that guard these defaults run `make -n`, so a direct
`cargo test` needs GNU make on the `PATH`. The tests fail when `make` is
missing instead of skipping, so a missing tool cannot read as a pass.

See the [0.2.0 migration guide](v0-2-0-migration-guide.md) for what the new
build defaults change for an existing checkout.
