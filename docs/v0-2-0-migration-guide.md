# Migrating to 0.2.0

This guide covers what changes for someone who builds `theoremc` from a
checkout when upgrading from 0.1.x to 0.2.0.

## Build defaults

The repository's Cargo configuration now makes the parallel `rustc` frontend
(`-Zthreads=8`) the default for every build, and the `mold` linker the default
on Linux. The pinned nightly toolchain accepts `-Zthreads=8`; macOS and Windows
keep their platform linker.

- On Linux, install `mold` before building. A build without it fails at link
  time.
- The Makefile development targets (`make test`, `make lint`, `make typecheck`
  and the debug build) compose the standard flags onto any `RUSTFLAGS` already
  in the environment, so existing flags keep working.
- `make release` and the coverage build assign their own `RUSTFLAGS`, which
  displaces the configuration's flags, so a shipped artefact keeps the platform
  linker and a measurement does not depend on the fast flags.

## Building without the defaults

An assigned `RUSTFLAGS`, even an empty one, displaces every flag in
`.cargo/config.toml`. To use the platform linker and the stable frontend for a
single command, assign an empty value:

```bash
RUSTFLAGS="" cargo build --release
```

The Rust 1.89 validation path needs this form, because a stable toolchain
refuses `-Zthreads=8`:

```bash
RUSTFLAGS="" cargo +1.89 check --workspace --all-targets --all-features --locked
```

## Borrowed-string newtypes

0.2.0 adds `theoremc::schema::StrNewtype`, a public trait supplying `new` and
`as_str` for `&'a str`-backed newtypes. It is additive: no existing public type
changed shape, so an upgrading caller needs no code change.

It matters for a crate that defines its own borrowed-string wrapper. Such a
wrapper now derives its conversions instead of writing the pair out, and
callers must bring the trait into scope to reach the two methods:

```rust
use derive_more::{From, Into};
use theoremc::schema::StrNewtype;
use the_newtype::Newtype;

#[derive(Newtype, From, Into, Copy, Clone)]
struct Marker<'a>(&'a str);

let marker = Marker::new("witness");
```

Defining a wrapper this way requires `the-newtype` and `derive_more` as direct
dependencies of the defining crate, because Cargo does not re-export them. The
[trait bounds and wrapper recipe](developers-guide.md) and the
[wrapper API contract](users-guide.md) are documented in full.

Two consequences worth knowing before adopting it. `as_str` takes `&self`
rather than `self` by value, because Clippy's `wrong_self_convention` rejects a
by-value receiver on a trait method; `Copy` wrappers are unaffected. And the
methods are not `const`, so a wrapper that needs `const` construction or access
must keep an inherent `const fn` pair alongside the derive — a blanket trait
method cannot be `const`.

## Typed action names

0.2.0 makes canonical action names a domain type instead of a plain string:

- `TheoremDoc.actions` is keyed by `CanonicalActionName`, and every call site
  (`ActionCall.action`, `LetCall`, and `StepCall`) carries the newtype.
- `CanonicalActionName::new` validates the grammar
  `Segment ("." Segment)+`: ASCII-identifier segments that are not Rust
  reserved keywords. It returns `InvalidCanonicalActionName`, whose `reason()`
  exposes typed data such as `EmptySegment { position }` or
  `ReservedKeyword { position, segment }`.
- `TryFrom<&str>` and `TryFrom<String>` are the two conversion forms, and
  `as_str()` returns the validated spelling.

The mangle entry points take the newtype, so a caller holding an untrusted
string uses the checked alternatives:

| Checked entry point            | Use when                                                      |
| ------------------------------ | ------------------------------------------------------------- |
| `try_mangle_action_name(&str)` | you hold an untrusted string and need validation and mangling |
| `try_action_slug(&str)`        | you need only the escaped slug from an untrusted string       |

The unchecked `mangle_action_name` and `action_slug` cannot fail once they hold
a `CanonicalActionName`. `hash12` and `segment_escape` are unchanged.

### Collision APIs

The `theoremc::collision` APIs expose canonical names rather than strings:

- `referenced_actions` returns `Vec<&CanonicalActionName>`; it previously
  returned `Vec<&str>`.
- `ActionOccurrence::canonical` is a `&CanonicalActionName`; it previously was
  a `&str`.

Call `as_str()` on either value where a `&str` is still needed, for example
when comparing against untrusted text or looking up a string-keyed map.

## Schema deserialization boundary

The document and step domain types, including `TheoremDoc` and its subordinate
structures, no longer implement `Deserialize`. YAML spelling, aliases,
defaults, and unknown-key policy live in crate-private raw adapters, and the
loader converts those adapters into the public domain after validating action
names.

A caller that deserialized `TheoremDoc` or `ActionCall` directly should parse
through `load_theorem_docs` or `load_theorem_docs_with_source` (or
`load_theorem_file_from_manifest_dir` for a file). The raw adapters are not
part of the public API. `TheoremName` and `ForallVar` remain `Deserialize` so
identifier validation cannot be bypassed, and `TheoremValue` remains
`Deserialize` because its no-null rule is enforced by that implementation.

`Evidence` and `ActionSignature` are subordinate types and do not implement
`Deserialize` either. The loaders accept whole theorem documents, not
standalone YAML fragments, so a caller that previously deserialized one of
these values on its own wraps the fragment in a minimal valid document and
reads the result from the loaded document: `doc.evidence` for `Evidence` and
`doc.actions` for an `ActionSignature`. There is no supported standalone path
for either type.

## `cargo theorem` configuration

The `cargo-theorem` foundation now uses OrthoConfig 0.12.0. The configuration
file names, global flags, environment prefix, and generated agent-context
document are unchanged, but five resolution rules behave differently.

An explicit `--config` path or `THEOREMC_CONFIG_PATH` value must resolve even
when a valid automatic project file exists:

```bash
THEOREMC_CONFIG_PATH=missing.toml cargo theorem context --json
```

The command exits with class 3 and reports a configuration error instead of
falling back to `theoremc.toml`.

An explicit command-line value outranks files and the environment even when it
equals the built-in default. For example, a file setting `color = "never"` is
ignored when `--color auto` is supplied; omit the flag to let the lower layer
apply.

Setting a parent environment key as a scalar while also setting a child key is
now a configuration error. The `context` command loads configuration only when
a selector is supplied, so pass a valid file:

```bash
# theoremc.toml sets color = "auto".
THEOREMC_CMDS=scalar THEOREMC_CMDS__CONTEXT__LEVEL=6 \
  cargo theorem --config theoremc.toml context --json
```

The command exits with class 3 and reports:

```text
Failed to merge CLI with configuration: environment key `cmds` conflicts:
found object and string for key "CMDS" in `THEOREMC_` environment variable(s)
```

Remove both variables to recover; the following section explains why the child
key is also unsupported. A valid selector without either variable succeeds:

```bash
cargo theorem --config theoremc.toml context --json
```

A single `extends` chain may name at most 64 files, counting the file that
starts the chain. A longer chain fails with `ExtendsDepthExceeded` and a
message beginning `extends chain exceeds the maximum depth of 64 files:`.

No registered command accepts command settings yet. `context` defines only its
`--json` flag, so `cmds.context.*` keys are rejected as unknown.
