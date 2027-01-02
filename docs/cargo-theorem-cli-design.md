# `cargo theorem` CLI design

Status: accepted. This document defines the target command-line interface and
its implementation boundaries. The implementation sequence lives in
[the roadmap](roadmap.md). Task-oriented usage guidance for the eventual
command surface lives in the
[`cargo theorem` user's guide](cargo-theorem-cli-users-guide.md), which
describes the same contract from the caller's side.

## 1. Decision summary

Theoremc will expose one Cargo-native application entry point:

```console
cargo theorem <command> [options]
```

The distributable package and executable will both be named `cargo-theorem`.
Cargo dispatches `cargo theorem <args>` as `cargo-theorem theorem <args>`;
direct invocation uses the same injected `theorem` token. Documentation and
diagnostics use `cargo theorem`.

`cargo theorem` subsumes three previously separate areas of planned or existing
functionality:

- the suite execution, reporting, stable identity, and replay work previously
  assigned to the proposed `theoremd` executable;
- project scaffolding and the installation, validation, and execution of
  theoremc's Cargo build-script integration; and
- proof-backend installation, pin verification, toolchain preparation, and
  low-level execution currently provided by `leynos/rust-prover-tools`.

The CLI uses `ortho_config` for configuration discovery and merging, generated
command documentation, recursive subcommand metadata, localization, and compact
agent context. Its direct runtime dependency `cargo-orthohelp` converts the
generated documentation metadata into the agent-context schema. Both v0.12.0
packages are application-only and require Rust 1.89.0. The command surface
follows the agent-native principles described by Trevin Chow and the stricter
reusable contract in OrthoConfig's agent-native CLI
design.[^agent-native][^ortho-agent-native]

The CLI is not a second theorem compiler. It is an application shell around
library-owned parsing, generation, execution, reporting, and project-mutation
services.

## 2. Product goals

`cargo theorem` must make the shortest safe path the ordinary path. A user or
agent should be able to initialize a package, create a theorem, verify project
integration, obtain the required prover, run the proof, inspect the result, and
produce CI artefacts without learning a collection of unrelated scripts.

The CLI has these goals:

1. Provide one discoverable entry point to every supported theoremc workflow.
2. Keep normal commands non-interactive and deterministic.
3. Make every data-returning command available as bounded, versioned JSON.
4. Treat project changes as previewable, atomic, and idempotent mutations.
5. Keep backend installation separate from proof execution and never install a
   tool implicitly during `check`, `build`, or `run`.
6. Preserve theoremc's compile-time connectedness instead of replacing it with
   one-shot generation.
7. Record every execution in a canonical run model that feeds human reports,
   CI formats, counterexample replay, and job inspection.
8. Absorb the durable behaviour of `rust-prover-tools` without preserving its
   Python implementation or its command vocabulary as a second public API.
9. Keep backend-specific details behind a stable capability interface while
   still exposing an explicit low-level escape hatch.
10. Generate enough command metadata for an agent to select and invoke commands
    without scraping prose help.

## 3. Non-goals

The first release does not:

- provide a hosted dashboard or remote execution service;
- invent a package manager independent of Cargo, Rustup, or backend release
  archives;
- edit theorem intent or synthesize proof logic from natural language;
- silently repair arbitrary Rust source when safe structural editing is not
  possible;
- translate one backend's proof language into another;
- guarantee that every future verifier can be installed by theoremc; or
- expose backend subprocess output as the stable public result schema.

MCP generation, remote workers, webhook delivery, and automatic theorem
suggestions may build on the same command metadata later, but they do not block
the local CLI.

## 4. Naming, packaging, and minimum Rust versions

### 4.1 Cargo external subcommand

A dedicated workspace package at `crates/cargo-theorem/` owns the
`cargo-theorem` binary. Cargo discovers that executable on `PATH` and exposes
it as `cargo theorem`. The entry point normalizes Cargo's external-subcommand
argument convention before parsing the application arguments.

The dedicated package keeps application-only dependencies out of the
consumer-facing `theoremc` facade. The root package remains a library facade
and build-integration owner rather than accumulating CLI rendering, process
control, Cargo metadata, and report-delivery dependencies. The placeholder
`src/main.rs` is removed when `cargo-theorem` lands so theoremc does not ship
an unrelated `theoremc` executable beside the Cargo subcommand.

### 4.2 Workspace minimum supported Rust version policy

`serde-saphyr` 2.0.0, `ortho_config` 0.12.0, and `cargo-orthohelp` 0.12.0 all
declare Rust 1.89.0. Every workspace package therefore declares Rust 1.89 as
its minimum supported Rust version (MSRV).
[ADR-0010](adrs/adr-0010-reusable-library-msrv-for-serde-saphyr-2-0.md) records
raising the reusable libraries from Rust 1.88;
[ADR-0009](adrs/adr-0009-orthoconfig-cli-configuration.md) continues to keep
the application's OrthoConfig dependencies outside the library packages.

Continuous integration tests the single contract:

```console
RUSTFLAGS="" cargo +1.89 check --workspace --all-targets --all-features --locked
```

### 4.3 Retirement of `theoremd`

`theoremd` has not shipped as a compatibility surface. The implementation must
therefore use `cargo theorem` from the outset rather than introducing a binary
that immediately needs deprecation. Existing design and roadmap references to
`theoremd` describe capabilities, not a retained executable name.

## 5. Architectural boundaries

The target architecture separates command contracts from domain side effects.
OrthoConfig models and derives the command/configuration spine. Theoremc owns
proof semantics and execution.

```mermaid
flowchart LR
    C["cargo theorem"] --> OC["OrthoConfig command and config spine"]
    C --> P["Project services"]
    C --> R["Runner services"]
    C --> O["Output adapters"]

    P --> CM["Cargo metadata and manifest editing"]
    P --> BI["Build-script integration"]
    P --> SC["Scaffolding"]

    R --> TC["theoremc-core"]
    R --> BP["Backend providers"]
    R --> JL["Run ledger"]

    BP --> K["Kani"]
    BP --> V["Verus"]
    BP --> F["Future backends"]

    O --> H["Human renderer"]
    O --> J["JSON protocol"]
    O --> CI["Markdown, HTML, JUnit, Cucumber"]
```

*Figure 1: Application, project, runner, backend, and output boundaries.*

The initial crate responsibilities are:

| Package           | Responsibility                                                                                                                           |
| ----------------- | ---------------------------------------------------------------------------------------------------------------------------------------- |
| `cargo-theorem`   | Cargo entry point, OrthoConfig types, dispatch, workspace and package selection, human and JSON application rendering, exit-code mapping |
| `theoremc-core`   | Theorem loading, validation, identifiers, aliases, backend-neutral intermediate representation, diagnostics                              |
| `theoremc-build`  | Reusable theorem discovery, suite rendering, build-script entry points, Cargo manifest and `build.rs` integration plans                  |
| `theoremc-runner` | Backend provider interface, bounded command execution abstraction, canonical run records, run ledger, replay orchestration               |
| `theoremc-report` | Markdown, HTML, JUnit XML, Cucumber JSON, and canonical JSON report rendering                                                            |
| `theoremc-macros` | Compile-time theorem expansion and generated backend harnesses                                                                           |

*Table 1: Initial package responsibilities and dependency boundaries.*

`theoremc-build` and `theoremc-report` may begin as feature-grouped modules
while their interfaces settle.
[ADR-0014](adrs/adr-0014-workspace-and-package-selection.md) creates
`theoremc-runner` as a crate when the first production process is introduced,
because backend providers that later live in library crates cannot depend on
`cargo-theorem`. All packages must respect these dependency directions. The CLI
must not become the only place where reusable execution or report logic exists.

Workspace and package selection is the recorded exception: it takes only
command-line inputs and every consumer is a CLI command, so it lives in
`cargo-theorem` as `pub mod workspace` rather than in a library crate. Build
scripts obtain their package from `CARGO_MANIFEST_DIR`. Move the module into a
library if a package other than `cargo-theorem` needs it.

The application depends inward on the libraries. Core libraries do not depend on
`cargo-theorem`, Clap, terminal rendering, or process-global configuration.
Project and artefact filesystem services use `camino`, `cap_std`, and
`cap_std::fs_utf8` rather than ambient `std::fs` operations.

## 6. OrthoConfig command and configuration spine

### 6.1 Required OrthoConfig capabilities

`cargo theorem` treats these OrthoConfig v0.12.0 capabilities as hard ship-time
dependencies:

- recursive whole-CLI metadata through `OrthoConfigSubcommandDocs`;
- selected-subcommand configuration merging through
  `SelectedSubcommandMerge`;
- the compact, independently versioned agent-context schema;
- generated and localizable human help;
- behaviour metadata for the agent-context foundation; and
- agent-native policy checks through `cargo orthohelp --check-agent-native`.

Version 0.12.0 returns a fallible result from the documentation-IR to
agent-context bridge. The application maps a bridge failure to its internal
exit class, while configuration loading keeps its configuration class.

Profiles, delivery targets, feedback stores, skill-manifest validation, and the
execution-ledger contract are soft dependencies in OrthoConfig's design. Until
the reusable contracts ship, theoremc may carry narrow adapters for those
surfaces. Each adapter must name the OrthoConfig roadmap item it shadows and be
replaced in the next theoremc release after the reusable contract becomes
available. Theoremc must not fork the agent-context or documentation schemas.

### 6.2 Type shape

The command tree is declared once with Clap and OrthoConfig derives. The exact
field list will evolve with implementation, but the structural pattern is:

```rust
#[derive(Debug, Parser)]
#[command(name = "cargo", bin_name = "cargo", version)]
pub struct CargoEntry {
    #[command(subcommand)]
    pub command: CargoSubcommand,
}

#[derive(Debug, Subcommand)]
pub enum CargoSubcommand {
    #[command(name = "theorem", version)]
    Theorem(CommandLine),
}

#[derive(Debug, Args)]
#[command(name = "theorem", version)]
pub struct CommandLine {
    #[command(flatten)]
    pub globals: GlobalArgs,
    #[command(subcommand)]
    pub command: Commands,
}

#[derive(
    Debug,
    Clone,
    Subcommand,
    ortho_config_macros::SelectedSubcommandMerge,
    ortho_config::OrthoConfigSubcommandDocs,
)]
pub enum Commands {
    Init(InitArgs),
    List(ListArgs),
    Get(GetArgs),
    Create(CreateArgs),
    Action(ActionCommand),
    Check(CheckArgs),
    BuildScript(BuildScriptCommand),
    Generate(GenerateArgs),
    Run(RunArgs),
    Replay(ReplayArgs),
    Report(ReportCommand),
    Backend(BackendCommand),
    Jobs(JobsCommand),
    Profile(ProfileCommand),
    Context(ContextArgs),
    Feedback(FeedbackArgs),
}

#[derive(Debug, Clone, Deserialize, Serialize, OrthoConfig)]
#[ortho_config(
    prefix = "THEOREMC",
    discovery(
        app_name = "theoremc",
        config_file_name = "theoremc.toml",
        dotfile_name = ".theoremc.toml",
        project_file_name = "theoremc.toml",
        config_cli_long = "config",
        config_cli_visible = true,
        automatic_mode = "stack_scopes",
        scope_order = ["system", "user", "project"],
    ),
    profiles,
)]
pub struct CargoTheoremConfig {
    // Global and selected-subcommand configuration.
}
```

The CLI uses OrthoConfig's localized parser and generated command metadata. A
hand-maintained second command schema is prohibited. The name-only
configuration namespace allowlist in §6.3 accepts names for deferred commands;
it contains no parser arguments, dispatch handlers, or behaviour metadata.

### 6.3 Discovery and precedence

The canonical project configuration file is `theoremc.toml` at the Cargo
workspace root. An explicit `--config <path>` suppresses discovery. User-level
configuration may provide renderer and installation-cache defaults, but project
proof policy must live in the project file or theorem evidence.

Resolved values follow this precedence, from lowest to highest:

```text
built-in defaults
< discovered configuration files
< selected profile
< THEOREMC_* environment variables
< command-line arguments
```

The selected subcommand receives only its relevant merged configuration.
Configuration for `backend install` must not leak into `run`. OrthoConfig
0.12.0 forbids `cmds` inside a profile body, so named profiles can override
global settings but cannot override command-specific settings. Global values
follow the full precedence order above; command-specific values follow defaults
< files < environment < explicit command-line values.

Discovery stacks system, user, and project scopes in that order, so each more
specific scope overrides the preceding one. On Unix and Redox, system files use
each `$XDG_CONFIG_DIRS` entry (default `/etc/xdg`) and user files use
`$XDG_CONFIG_HOME`, falling back to `$HOME/.config`; both look for
`theoremc/theoremc.toml`. User discovery also checks `~/.theoremc.toml`. On
other platforms OrthoConfig uses the home directory and native configuration
directory supplied by its `EnvSource`, where available. The project scope looks
for `theoremc.toml` at the Cargo workspace root. Cargo starts an external
subcommand in the caller's current directory and does not pass the workspace
root as an argument, so project commands resolve it with `cargo metadata` and
pass that root to OrthoConfig. An explicit `--manifest-path` selects the
manifest used for that resolution. The `context --json` command remains
standalone: without an explicit `--config` or `THEOREMC_CONFIG_PATH`, it skips
all automatic configuration-file discovery and emits metadata without reading
project or user configuration. An explicit selector still loads and validates
its required file.

An explicitly selected `--config <path>` or `THEOREMC_CONFIG_PATH` is
exclusive: the CLI selector wins if both are supplied, it suppresses automatic
discovery, and a missing, unreadable, or malformed file is a configuration
error. Missing files found during automatic discovery are optional. TOML is the
only accepted configuration-file format in this foundation. TOML `extends`
entries may layer parent files, with paths relative to the file that declares
them. Unknown configuration keys are errors.

OrthoConfig 0.12.0's selected-subcommand file helper discovers prefix-derived
dotfiles and does not accept the canonical project filename or an explicit
`--config` selector. The application resolves the authoritative file chain once
through OrthoConfig's configured discovery and source-injection APIs, then
passes only the selected `cmds.<name>` values through an application-owned
adapter implementing `SelectedSubcommandMerge`. This keeps global and
command-specific settings on the same file chain and prevents a second,
inconsistent file search.

Legacy `KANI`, `VERUS_*`, and `INPUT_*` variables from `rust-prover-tools` are
accepted only by the migration adapter and only for the corresponding backend
command. Human mode emits a deprecation diagnostic. JSON mode records the
legacy source in a non-localized `warnings` array without contaminating stdout
with prose.

### 6.4 Workspace and package selection

Commands that inspect or mutate a Cargo project accept these common selectors
after their subcommand:

- `--manifest-path <path>` selects a Cargo manifest;
- `--package <spec>` selects one workspace member and may be repeated;
- `--workspace` selects all eligible members; and
- `--exclude <spec>` excludes members from workspace selection and may be
  repeated. It requires `--workspace`.

The selectors are command-line inputs, not configuration values (§6.5). They
are flattened per project command rather than declared as Clap-global
arguments, because `context` must not accept them. Two argument structs serve
the two shapes:

- a workspace-capable selector struct for read-only and workspace-wide
  commands;
- a single-package selector struct for single-target mutation commands, whose
  help and agent context never advertise `--workspace`.

Both forms are long-option only; Cargo's `-p` short form is not adopted.

Selection uses the stable `cargo metadata` JSON protocol (format version 1)
through the `cargo_metadata` crate, invoked as
`cargo metadata --format-version=1 --no-deps --offline` with the caller's
current directory as the working directory. `--no-deps` keeps the call
read-only: it writes no `Cargo.lock` and starts no `rustc`. `--offline` states
that no network access is needed. The child receives `RUSTUP_AUTO_INSTALL=0` and
`CARGO_TERM_COLOR=never`, has a 30-second deadline, and retains at most 16 MiB
of stdout and 64 KiB of stderr. A relative `--manifest-path` is validated
against the start directory and must name a `Cargo.toml` file. Resolution runs
before project-scope configuration discovery, because the resulting workspace
root selects `theoremc.toml` (§6.3).

A package specification has one of four forms:

- `name`;
- `name@version`;
- `name:version`, where the version may be partial (`1`, `1.4`, or `1.4.3`)
  with optional pre-release and build metadata on a complete version; or
- a complete package ID exactly as `cargo metadata` prints it, recognized by
  containing `://`.

Matching is exact and considers workspace members only, with no case folding, no
`-`/`_` normalization, no prefix matching, and no matching of non-members. A
non-ID spec containing `*`, `?`, or `[` is rejected rather than expanded.
`name@version` is the documented stable fully-qualified form; package IDs are
opaque and their format changed in Cargo 1.77.

Selection rules:

- with no selector, the result is Cargo's `workspace_default_members`, so
  default selection follows the working directory or explicit manifest exactly
  as Cargo defines it;
- `--package` results are unioned, sorted by name, and deduplicated;
- `--workspace` selects every member; and
- `--exclude` removes members from a workspace selection.

Every spec that matches no member is an error, including an `--exclude` spec,
where Cargo only warns. An empty final selection is also an error. The
selectors are validated against all workspace members; a command that narrows
eligibility, such as to theoremc-enabled packages, applies its filter after
selection, so narrowing never turns a working exclude into an error.

Ambiguous or missing packages fail with a usage diagnostic that lists valid
package identifiers, bounded to 50 entries with an explicit total, plus at most
five suggestions ranked by normalized equality, then edit distance of at most
two, then name. The same bound and suggestion rule applies when several
unsupported selections prevent a single target.

| Condition                             | Diagnostic code             | Exit class        |
| ------------------------------------- | --------------------------- | ----------------- |
| Unknown package or exclude spec       | `package.unknown`           | Usage (2)         |
| Glob in a non-ID spec                 | `package.glob_unsupported`  | Usage (2)         |
| Malformed package spec                | `package.invalid_spec`      | Usage (2)         |
| Empty selection                       | `selection.empty`           | Usage (2)         |
| Several packages for a single target  | `selection.ambiguous`       | Usage (2)         |
| Explicit manifest path is missing     | `manifest.not_found`        | Usage (2)         |
| Explicit manifest is not `Cargo.toml` | `manifest.invalid_name`     | Usage (2)         |
| Cargo completed with a non-zero exit  | `workspace.metadata_failed` | Project state (4) |
| Cargo could not be started            | `cargo.unavailable`         | External tool (8) |
| Cargo was killed by a signal          | `cargo.terminated`          | External tool (8) |
| Cargo or its pipes exceeded the bound | `cargo.timed_out`           | External tool (8) |
| Retained stdout exceeded its limit    | `cargo.output_limit`        | External tool (8) |
| Metadata could not be translated      | `cargo.metadata_invalid`    | External tool (8) |
| Cargo is too old for default members  | `cargo.unsupported_version` | External tool (8) |

*Table: Workspace and package selection diagnostics.*

Mutation commands require one unambiguous target unless their contract
explicitly supports workspace-wide changes.
[ADR-0014](adrs/adr-0014-workspace-and-package-selection.md) records the full
contract, including the deliberate differences from Cargo and the minimum
rustup version for the no-download guarantee.

### 6.5 Configuration and command-line ownership

Persistent project policy, backend pins and executable settings, run limits,
installation-cache defaults, and renderer defaults are configuration values.
Secrets are not accepted as ordinary configuration fields. One-shot command
selection, theorem and package selectors, `--json`, `--deliver`, `--dry-run`,
`--force`, `--compile`, and explicit `--config` and `--profile` selectors are
CLI inputs. Where a setting appears on both surfaces, use
`cli_default_as_absent` for parser defaults so file and environment values can
override them.

Each command owns a `cmds.<command>` namespace. For example, `[cmds.run]`
contains run settings and `THEOREMC_CMDS__RUN__<FIELD>` supplies the matching
environment override. The selected-subcommand merge loads only that namespace,
so sibling settings do not leak. Namespace names must match a registered or
planned top-level command; unknown names are configuration errors. This allows
settings for planned handlers to be prepared without silently accepting
misspellings. The application adapter obtains the selected namespace from the
already-resolved configuration chain described in §6.3.

Named profiles are supported through OrthoConfig's `profiles` derive option.
`--profile <name>` and `THEOREMC_PROFILE` select `[profile.<name>]`, which
overlays global file settings and remains below environment variables and
explicit flags. In v0.12.0, profile bodies cannot contain `cmds` or `inherits`;
profiles therefore do not carry command-specific settings. The selector does
not conflict with the separate `profile` management subcommand.
Profile-management handlers remain a later roadmap item.

The parser boundary uses OrthoConfig's localized parsing entry points and an
application-owned localizer. The initial foundation keeps English Clap text as
its fallback. Translated catalogues for command summaries, option help, and
parser errors are kept under `crates/cargo-theorem/locales/` and validated by
tests, as the [translator's guide](translators-guide.md) describes; loading
them and locale negotiation remain a later slice, so the binary still renders
English. Machine-readable diagnostic codes and JSON fields remain
non-localized. Libraries receive an injected localizer and do not read process
locale variables.

### 6.6 Phase 4 foundation scope

The step 4.1 foundation owns the package, OrthoConfig-derived configuration,
selected-subcommand merge boundary, command metadata, Cargo entry shape, and
configuration error mapping. Its initial registered handler is
`context --json`. It does not implement backend execution, proof runs, project
mutations, or the full command list in §7. Operational commands are added as
their later roadmap slices land; the foundation must not advertise an
unimplemented handler as operational. Its generated agent context describes
only paths registered in the foundation command tree. Follow-on slices extend
that context from the same tree when they add operational handlers.

## 7. Public command surface

The target command tree is:

```text
cargo theorem init
cargo theorem list
cargo theorem get <theorem-id>
cargo theorem create <theorem-name>
cargo theorem action list
cargo theorem action get <action-name>
cargo theorem action create <action-name>
cargo theorem check
cargo theorem build-script install
cargo theorem build-script check
cargo theorem build-script run
cargo theorem build-script delete
cargo theorem generate
cargo theorem run
cargo theorem replay <run-id> [--id <theorem-id>]
cargo theorem report create <run-id>
cargo theorem backend list
cargo theorem backend get <backend>
cargo theorem backend install <backend>
cargo theorem backend check <backend>
cargo theorem backend sync
cargo theorem backend update <backend>
cargo theorem backend delete <backend>
cargo theorem backend run <backend>
cargo theorem jobs list
cargo theorem jobs get <job-id>
cargo theorem jobs cancel <job-id>
cargo theorem jobs prune
cargo theorem profile list
cargo theorem profile get <profile>
cargo theorem profile save <profile>
cargo theorem profile delete <profile>
cargo theorem context --json
cargo theorem feedback <text>
```

`init`, `check`, `generate`, `run`, `replay`, `install`, `sync`, and `cancel`
are domain verbs rather than CRUD synonyms. They are intentional vocabulary
exceptions and must appear as such in agent context. The primary theorem
resource uses the canonical top-level `list`, `get`, and `create` verbs so the
CLI does not stutter as `cargo theorem theorem list`.

### 7.1 Command capability matrix

| Command          | Effect                                                                      | JSON     | Bounded                                     | Mutation guard                                                 |
| ---------------- | --------------------------------------------------------------------------- | -------- | ------------------------------------------- | -------------------------------------------------------------- |
| `init`           | Add theoremc project integration                                            | Yes      | Not applicable                              | `--dry-run`; `--force` only for conflicts                      |
| `list`           | List theorem metadata                                                       | Yes      | `--limit`, `--cursor`                       | Read-only                                                      |
| `get`            | Read one theorem and its resolved metadata                                  | Yes      | One resource                                | Read-only                                                      |
| `create`         | Scaffold a theorem document                                                 | Yes      | One resource                                | `--dry-run`; refuses to overwrite without `--force`            |
| `action *`       | Inspect or scaffold action bindings                                         | Yes      | Lists are paginated                         | Mutations support `--dry-run`                                  |
| `check`          | Validate sources, aliases, integration, and configured backend availability | Yes      | Summary plus artefact paths                 | Read-only by default; `--compile` is effectful; never installs |
| `build-script *` | Manage or execute build integration                                         | Yes      | One package per mutation                    | Mutations support `--dry-run` and atomic writes                |
| `generate`       | Render suite, harness, or metadata output                                   | Yes      | Selected theorems only                      | Writes only through `--deliver`                                |
| `run`            | Execute selected theorem evidence                                           | Yes      | Filtered selection and bounded summaries    | Records a run; never installs                                  |
| `replay`         | Reproduce a stored counterexample                                           | Yes      | One run/theorem at a time                   | Creates a child run record                                     |
| `report create`  | Render a stored canonical run                                               | Yes      | One run, selected formats                   | Writes only through `--deliver`                                |
| `backend *`      | Inspect and manage prover tools                                             | Yes      | Backend list is paginated                   | Install/update/delete support `--dry-run`                      |
| `jobs *`         | Inspect durable run state                                                   | Yes      | `--limit`, `--cursor`; log excerpts bounded | Cancel/prune require explicit targets                          |
| `profile *`      | Manage named configuration overlays                                         | Yes      | Profile list is paginated                   | Save/delete support `--dry-run`; delete needs `--force`        |
| `context`        | Emit compact command context                                                | Required | Versioned compact schema                    | Read-only and project-independent                              |
| `feedback`       | Record CLI friction                                                         | Yes      | One record                                  | Local append; optional delivery is explicit                    |

*Table 2: Command effects, response bounds, and mutation guards.*

This is the planned public surface, not the foundation's initial registered
tree. The foundation exposes only commands with implemented handlers; agent
context must not advertise later roadmap commands before those handlers ship.

## 8. Global application contracts

### 8.1 Non-interactive operation

Commands do not prompt by default. Missing required values fail immediately and
name the required flags. A future human wizard may be exposed only through an
explicit `--interactive` flag and cannot be the sole route to any operation.

`--no-input` is accepted globally and makes the no-prompt contract explicit. It
is useful in generated examples and CI even though the default already avoids
prompts. Destructive confirmation bypass uses `--force`; synonyms such as
`--yes` and `--skip-confirmations` are not introduced.

### 8.2 Human and machine output

Data-returning commands support `--json`. In JSON mode:

- success writes exactly one JSON document to stdout and nothing to stderr;
- failure writes no stdout and exactly one JSON diagnostic document to stderr;
- `result` is present only for a successful command and contains command data;
- `error` is present only for a failed command and contains its diagnostic;
- `result` and `error` are mutually exclusive and absent from envelopes whose
  status is neither `success` nor `error`;
- progress, subprocess output, and tracing logs are captured rather than
  inherited;
- the result includes paths to full logs and artefacts instead of embedding
  unbounded output; and
- schema identifiers, diagnostic codes, exit classes, backend names, and status
  values are never localized.

`--json --deliver stdout` is invalid. It returns one usage-error JSON
diagnostic on stderr and does not deliver the report or generated source,
preserving stdout for exactly one JSON document. JSON callers must use a file
or another supported delivery target.

Human mode writes primary output to stdout and diagnostics or progress to
stderr. The global renderer options follow OrthoConfig's glossary:

```text
--color auto|always|never
--emoji auto|always|never
--progress auto|always|never
--accessibility auto|on|off
--plain
--no-pager
--width <columns>
--locale <locale>
--quiet
--verbose
```

A report's domain format is separate from the application protocol. For example,
`report create --format junit --json` returns a JSON command result whose
`artefacts` array identifies the JUnit file. It does not place XML beside JSON
on stdout.

### 8.3 JSON envelope

All application JSON documents use a versioned envelope. Command-specific data
lives under `result` for successful commands only. Failure diagnostics live
under `error` for failed commands only; the two fields are mutually exclusive.

```json
{
  "schema_version": "1",
  "kind": "cargo-theorem.run.result",
  "command": ["run"],
  "status": "success",
  "result": {
    "run_id": "01J6Y7ZKQ9Y8W13Q2H4ST8X9N7",
    "summary": {
      "selected": 12,
      "passed": 12,
      "failed": 0,
      "incomplete": 0
    },
    "artefacts": [
      {
        "kind": "canonical_run",
        "path": ".theoremc/runs/01J6Y7ZKQ9Y8W13Q2H4ST8X9N7/run.json"
      }
    ]
  }
}
```

The success example contains command data only in `result`; the failure example
contains its diagnostic only in `error`. An envelope never includes both.

Errors use the same versioning discipline and enumerate known choices when
applicable:

```json
{
  "schema_version": "1",
  "kind": "cargo-theorem.diagnostic",
  "command": ["backend", "get"],
  "status": "error",
  "error": {
    "code": "backend.unknown",
    "class": "usage",
    "message_fallback": "unknown backend 'versu'",
    "arguments": { "backend": "versu" },
    "valid_values": ["kani", "verus"]
  }
}
```

The application envelope and theorem run-record schema version independently.
Changing report fields must not force a command-protocol version bump unless
the application envelope itself changes incompatibly.

### 8.4 Exit-code taxonomy

The stable application exit codes are:

| Code | Class                     | Meaning                                                                                                 |
| ---- | ------------------------- | ------------------------------------------------------------------------------------------------------- |
| `0`  | `success`                 | The command completed and all selected evidence matched policy                                          |
| `2`  | `usage`                   | Arguments or a selected value were invalid                                                              |
| `3`  | `configuration`           | Configuration could not be discovered, merged, or validated                                             |
| `4`  | `project_state`           | Cargo package or theoremc integration state was unsuitable                                              |
| `5`  | `backend_unavailable`     | A required backend was missing or did not match its pin                                                 |
| `6`  | `verification_mismatch`   | Actual proof status differed from declared evidence policy                                              |
| `7`  | `verification_incomplete` | A selected proof was unreachable, undetermined, timed out, or cancelled without an accepted expectation |
| `8`  | `external_tool_failure`   | Cargo, Rustup, or a backend failed outside a parsed proof result                                        |
| `9`  | `delivery_failure`        | Execution succeeded but an explicitly requested delivery target failed                                  |
| `10` | `internal`                | The CLI violated an invariant or encountered an unclassified failure                                    |

*Table 3: Stable application exit classes and their process exit codes.*

Backend-native exit codes are recorded in run data and diagnostics. The
high-level CLI never leaks them as its own unstable taxonomy. The low-level
`backend run` command offers `--passthrough-exit-code` for migration scripts;
that flag disables the stable application exit-code promise and is marked as an
advanced compatibility option in agent context.

### 8.5 Bounded responses

Every list command defaults to 50 entries, accepts `--limit`, and returns an
opaque `next_cursor` when more data exists. The maximum accepted limit is 500.
Errors caused by an excessive limit state the maximum valid value.

Human summaries include at most ten failing theorem entries before pointing to
the canonical run artefact. JSON summaries contain bounded arrays and explicit
counts. Full backend logs are stored as artefacts and retrieved through a
specific `jobs get` request with an explicit byte limit.

### 8.6 Resource limits and retention

The following are hard default resource and retention limits. Configuration may
lower a limit, but may not raise one until a future compatibility decision
changes this contract:

- a run may select and persist at most 500 theorem outcomes;
- each backend process may retain at most 16 MiB of stdout and 16 MiB of
  stderr;
- a run may retain at most 256 MiB and 1,000 artefacts in total, and each
  generated report, replay artefact, or partial artefact is limited to 64 MiB;
- the run ledger retains at most 10,000 runs, 10 GiB, or 30 days, whichever is
  reached first;
- each feedback record is limited to 8 KiB, each feedback file is limited to
  1 MiB before rotation, and the complete rotated feedback set is limited to 64
  MiB or 64 files, whichever is reached first; and
- the backend cache defaults to 10 GiB and evicts non-active entries by LRU or
  age.

Bounded sinks stream backend stdout and stderr to files rather than buffering
them without a limit. Every truncated stream or artefact records `bytes_seen`,
`bytes_retained`, `limit_bytes`, and `truncated`. Parsers accept bounded,
framed input and return a stable limit or partial-result diagnostic when a
bound is reached. After preflight verifies the selection and retention limits,
theorem selection and outcomes are persisted incrementally; a failed later job
does not require retaining unbounded intermediate state. `jobs prune` uses
these same retention rules and never removes active runs or records still
needed by an idempotency reservation. Feedback append, rotation, and deletion
of rotated files all hold the feedback lock. Rotation deletes the oldest files
only after the aggregate 64 MiB/64-file cap would otherwise be exceeded; the
feedback cap is independent of the run-ledger cap.

## 9. Project initialization and scaffolding

### 9.1 `init`

`cargo theorem init` calculates and applies one project integration plan. The
plan may:

- create `theoremc.toml` when no project configuration exists;
- create `theorems/` and `.theoremc/` support directories;
- add `.theoremc/` runtime artefacts to `.gitignore`;
- add the theoremc runtime and build dependencies to the selected manifest;
- install the managed build-script call;
- create or connect `src/theorem_actions.rs`; and
- optionally add a small compiling example when `--example` is present.

The default is additive. Existing files are preserved unless theoremc can prove
that a managed fragment can be updated safely. `--dry-run` returns a structured
plan containing create, edit, unchanged, conflict, and manual-action entries.
`--force` authorizes only the specific conflicts named in that plan; it does
not turn arbitrary source rewriting into an accepted operation.

Applying the same plan twice must result in no content changes. All file writes
use a temporary sibling, flush, and atomic rename. Multi-file changes acquire a
workspace-local lock and retain a recovery journal until all renames complete.

### 9.2 Theorem scaffolding

`cargo theorem create <theorem-name>` creates one valid `.theorem` document.
The positional value is the theorem's name (`T`), not its canonical external
ID. It accepts `--about`, `--backend`, `--tag`, `--path`, and `--template`.
Without an explicit path, it derives `theorems/<normalized-name>.theorem`. The
canonical external ID is then `{normalized_path(P)}#<theorem-name>`, where `P`
is the created path; callers use that ID with `get` and stable-ID selectors.

An explicit `--path` is resolved relative to the selected workspace when it is
not absolute. Before any file is written, theoremc canonicalizes the workspace
root and the path (resolving existing symlinks), then verifies that the target
remains within the canonical workspace. The default `theorems/` path receives
the same containment check. External paths are not supported, so there is no
escape hatch from this guard.

The scaffold contains no invented business property. It includes explicit
placeholders represented as schema-valid documentary text and refuses to claim
that a proof exists. `--template example` may create a complete pedagogical
example, but ordinary creation does not generate assertions from the theorem
name.

`action create` can add a theorem-side signature declaration and a
deterministic re-export entry for an existing Rust function. Function-body
generation requires an explicit `--stub` mode and a complete parameter and
return signature. The default does not add `todo!()`, panic stubs, or lint
suppressions to consumer code.

### 9.3 Inspection commands

`list` returns stable theorem IDs, paths, tags, configured backends, and a
short status summary. `get` returns one theorem's parsed document, canonical
ID, aliases, generated harness names, referenced actions, and evidence policy.
Source text is omitted from JSON unless `--include-source` is explicit.

`action list` and `action get` expose canonical names, mangled exports,
declared signatures, source theorems, and binding-probe status. They do not
attempt Rust reflection beyond the compile-time contracts theoremc already owns.

## 10. Build-script integration

### 10.1 Managed call contract

The public build helper is one stable call:

```rust
theoremc::build::emit_suite_from_env_or_exit();
```

The helper owns Cargo environment reading, theorem discovery,
`cargo::rerun-if-changed` output, generated-suite writing, diagnostic
rendering, and process termination appropriate to a build script. Direct CLI
execution and tests use the fallible `theoremc_build::prepare_suite` API,
followed by `PreparedSuite::write_to` and `PreparedSuite::cargo_directives`.
The facade and adapter boundary is defined in
[ADR-0023](adrs/adr-0023-reusable-theoremc-build-library-and-stable-build-script-boundary.md).

The injector adds the call once inside `fn main`. It parses `build.rs` with
`syn` to prove that the file is valid Rust and uses source spans to insert the
statement without reformatting unrelated code. Cases it cannot locate or edit
safely become plan conflicts rather than guessed text substitutions.

The selected package manifest receives a compatible theoremc build dependency.
The mutation preserves existing dependency source information where possible.
Workspace dependencies are used when the workspace already centralizes them.

### 10.2 Commands

`build-script install` creates or updates the managed call and manifest entry.
It supports `--dry-run` and is idempotent.

`build-script check` verifies:

- the manifest contains a usable build dependency;
- exactly one managed call is reachable from `fn main`;
- the configured theorem root agrees with discovery;
- generated-suite inclusion exists in the target crate; and
- a normal Cargo build will observe theorem source changes.

`build-script run` calls the same fallible build service directly. By default
it uses a temporary output directory and returns the rendered suite as an
artefact. `--out-dir` is an advanced diagnostic option. This command never
impersonates Cargo by mutating the caller's environment globally.

`build-script delete` removes only theoremc-managed statements and
dependencies. It requires `--force`, supports `--dry-run`, and refuses removal
when another manifest entry or source reference still needs the dependency.

### 10.3 `check` and `generate`

Top-level `check` composes schema validation, alias validation,
action-signature checks, build-script checks, and non-installing backend pin
checks. The default command is read-only. `check --compile` is an explicit
effectful command boundary: Cargo may execute the package's arbitrary
`build.rs`, so its plan and agent context classify it separately from read-only
validation. Theoremc itself performs no network access or backend installation
in either mode. A project `build.rs` invoked by `check --compile` may
independently access the network or install tools; those effects are outside
theoremc's control and are reported as project build effects.

`generate` exposes deterministic internal artefacts for diagnosis and tooling:

```text
cargo theorem generate --kind suite
cargo theorem generate --kind harness --id path/to/file.theorem#TheoremName
cargo theorem generate --kind metadata
```

Generated output goes to stdout only in human/plain mode when it is the sole
payload. Machine callers use `--json` for metadata and `--deliver file:<path>`
for large generated source.

## 11. Theorem selection and execution

### 11.1 Selection

`run`, `generate`, and report-oriented inspection share one selection model:

- exact stable IDs through repeated `--id`;
- path globs through repeated `--path`;
- tags through `--tag` and `--exclude-tag`;
- package and workspace selectors;
- backend through `--backend auto|kani|verus|all`; and
- optional changed-file selection through `--changed-since <git-revision>`.

Selectors combine by intersection across categories and union within a repeated
category. The resolved selection is sorted by stable theorem ID. An empty
selection fails by default and explains the active filters; `--allow-empty`
turns it into a successful no-op for conditional CI jobs.

`--backend auto` runs each theorem's declared evidence backends. It never falls
back from one verifier to another. `--backend all` requests every configured
backend supported by the theorem and reports unsupported combinations
explicitly.

### 11.2 Run lifecycle

`cargo theorem run` performs these stages:

1. Resolve workspace, configuration, profile, and theorem selection.
2. Validate theorem sources and stable IDs.
3. Check required backend installations and pins without changing them.
4. Materialize an immutable execution plan and input digest.
5. Create a run directory and ledger record.
6. Execute backend jobs with bounded parallelism.
7. Parse backend-native results into canonical theorem outcomes.
8. Apply expected-status, witness, vacuity, and incomplete-result policy.
9. Persist the canonical run record before rendering summaries or delivery.
10. Return a stable application status and artefact references.

Runs wait by default. `--no-wait` starts a durable child process, returns the
job ID, and leaves all output in the run directory. `--wait` remains the
canonical positive flag in metadata and may be set explicitly by automation.
`--timeout`, `--jobs`, `--keep-going`, and `--fail-fast` control bounded
execution. `--keep-going` and `--fail-fast` are mutually exclusive.

An optional `--idempotency-key` prevents duplicate active submissions. The
input digest covers the execution plan and the protected provider state each
`ProtectedSecret` binds to. Because a protected value is never persisted, that
state contributes a stable, non-redeemable one-way fingerprint, or an explicit
provider-state version when the provider supplies one, and never the value, a
lookup key, or a capability. Reusing a key returns the existing job only when
the input digest and the protected provider state both match. When the provider
state behind a reference is rotatable and neither a fingerprint nor a version
can be derived, reuse is rejected rather than assumed. Reusing a key with
different inputs fails and reports both digests. `--force-new` creates a new
job while retaining the relationship to the prior run.

#### Concurrency and task ownership

The persistence boundaries are the profile store, workspace run ledger, per-run
directory, workspace feedback JSONL, and platform backend cache. The profile
lock covers atomic profile read-modify-write transactions. The workspace lock
covers mutation plans, idempotency reservations, the append-only run index,
pruning, and index compaction. A per-run lock covers that run's plan, record,
artefacts, and incremental outcome updates. The feedback lock covers
complete-line append, rotation, and rotated-file deletion; delivery occurs
outside that lock. The backend cache uses per-key and index locks for staging,
checksum verification, atomic publication, and eviction; readers use immutable
entries and an active-install lease prevents eviction while a tool is in use.
Cache admission reserves the complete expected entry size under the index lock
before staging starts. It may evict only unleased entries, and an installation
is rejected with a bounded resource diagnostic if the reservation cannot fit. A
caller may wait for active leases only up to the configured admission timeout;
the cache never exceeds its configured limit, including staged bytes.

A reservation is held from admission until it commits or is reclaimed, and
every outcome is recorded under the index lock. Publication revalidates the
reservation and converts it to the immutable entry in one step, so capacity
stays charged against the committed entry rather than being released and
reacquired. Denied admission records no reservation. A failed install, a
cancelled install, and a rejected or interrupted install all release the
reservation under the index lock, whether the failure is detected in-process or
by a later startup reconciliation. In-process cleanup covers the ordinary
failure and cancellation paths; startup reconciliation reclaims the residue
that a crash left behind, because a process that dies mid-install cannot run
its own cleanup. Every reservation carries a bounded expiry, refreshed only
while its owning install is provably alive. Startup reconciliation reclaims any
expired reservation whose owner is gone, so a failed or crashed installation
cannot retain capacity indefinitely.

The cache lock protocol has one internal order: index lock before per-key lock.
Staging and checksum verification hold only the per-key lock after admission
has recorded a reservation. Publication releases the per-key lock, acquires the
index lock, then reacquires the per-key lock, revalidates the reservation and
checksum, and atomically publishes the immutable entry. Eviction acquires the
index lock, then the affected per-key lock, and skips active leases and
unexpired reservations. No operation acquires the index lock while holding a
per-key lock; operations needing both release the first lock and reacquire in
the stated order. This protocol covers staging, checksum verification,
publication, and eviction without a lock cycle.

When an operation genuinely needs more than one lock, acquisition has one total
order—profile, workspace, run, feedback, then backend-cache—and code never
acquires locks in reverse. Single-store operations acquire only their store's
lock. Each acquisition has a bounded timeout and reports the current owner and
lock path on timeout; a stale owner is recoverable only through startup
reconciliation, not by silently breaking the lock.

Idempotency reservation and run creation are one atomic critical section. A
reservation starts as `reserved` and stores the key, input digest, and job ID
before any child process is spawned. It becomes `running` when ownership is
confirmed, then becomes `succeeded`, `failed`, `cancelled`, or `interrupted`
when the corresponding terminal run record is committed. A matching active
reservation returns that job; a matching terminal reservation returns its run
while that record is retained. A conflicting digest fails without starting
work. Reservation state is committed before the command returns, including for
`--no-wait`.

Successful, failed, cancelled, and crash-recovered reservations retain their
terminal run record until normal ledger retention permits pruning. Pruning
removes the terminal run record and its reservation together in one
workspace-locked transaction; it never removes a `reserved` or `running`
reservation. Startup reconciliation converts a reservation whose owner has
crashed to `interrupted` only when its process group cannot be adopted and has
been terminated and fenced, then applies the same terminal-retention rule.
Adopted work remains `running` with its reservation and leases. Live
reservations are protected while the 10,000-run, 10 GiB, and 30-day ledger
limits are enforced; if protected records leave no bounded capacity for a new
run, submission fails rather than exceeding a hard limit.

Every detached task owns its process group, temporary files, and run directory.
Cancellation records intent, stops theoremc-owned descendants, and waits a
bounded grace period before forcefully terminating that group. Shutdown stops
new submissions, waits for owned tasks up to the configured deadline, and then
cleans temporary files while retaining logs and the final run record. Startup
reconciliation first acquires the workspace and per-run locks and verifies
owner identity. If the current supervisor can prove ownership, it adopts the
recorded process group, transfers supervision and leases, and leaves the task
`running`. Otherwise, it fences the run's writer epoch, terminates the group,
and waits for every descendant to exit within the bounded grace period. The
reconciler closes the group's output channels and rejects writes bearing the
fenced epoch before marking the task `interrupted` and releasing its leases.
Thus an unadoptable orphaned backend cannot continue running or write to
retained artefacts. Completed outcomes remain immutable; after all writers have
stopped, bounded partial artefacts and diagnostics are retained. Each
theorem/backend outcome is persisted atomically, so a partial failure retains
completed outcomes and a bounded diagnostic for unfinished work.

### 11.3 Canonical run record

The run record absorbs the reporting model previously assigned to `theoremd`.
It includes:

- schema version, run ID, parent run, timestamps, and command provenance;
- Cargo workspace, package, source revision, dirty-state digest, and tool
  versions;
- selected theorem IDs and alias resolutions;
- theorem metadata, assumptions, steps, assertions, witnesses, and evidence;
- backend, harness, command arguments, native exit code, and bounded log
  previews, with sensitive argument values redacted;
- expected and actual statuses with policy decisions;
- counterexample and playback artefacts;
- stable diagnostic codes, arguments, English fallback text, and optional
  localized projections; and
- final summary, application exit class, and delivery outcomes.

The canonical record is deterministic apart from fields explicitly documented
as run identity or wall-clock data. Report renderers consume it and never parse
human terminal output.

`--backend-arg NAME=VALUE` accepts public values only. Provider schemas
classify known arguments, and undeclared or secret-typed arguments supplied
through this option are rejected rather than guessed. Providers declare
protected secret inputs separately; a configured secret provider or injected
execution context supplies a protected input reference, never secret bytes as a
CLI value.

Typed `BackendArgument` entries therefore distinguish `Public { name, value }`
from `ProtectedSecret { name, input_ref }`. Public entries may be placed in the
command's argument vector and persisted for reproducibility. A protected entry
is delivered only through an in-memory value, an OS-protected handle, or a
stdin-like channel that is not part of argv. `input_ref` is an opaque,
non-redeemable identifier used only to bind the request to that protected
channel. At persistence boundaries it is omitted or replaced by a redacted
surrogate; a run record must never contain a capability, token, handle, lookup
key, or other reference that could retrieve the protected secret. Secret bytes,
their serializations, and redeemable references are never placed in argv,
command metadata, provenance, tracing logs, run records, or test fixtures.

### 11.4 Reports and replay

`report create <run-id>` renders one or more of:

```text
json
markdown
html
junit
cucumber
```

Multiple `--format` values require `--deliver` to a directory or a filename
pattern. Machine-facing formats retain stable codes and English fallback text.
Localized strings are optional projections and do not replace invariant fields.

`replay <run-id>` selects a failed theorem and delegates to the owning
backend's replay capability. With one replayable failure, the selector is
implicit. When the source run has multiple replayable failures,
`--id <theorem-id>` is required; omitting it fails with a bounded list of valid
failed IDs. An ID that is not in that list is also a bounded usage diagnostic.
Kani concrete playback is the first implementation. The result is a child run
with links to the original counterexample, generated playback source, command
line, and logs. Replaying never rewrites application source unless a future
explicit `--apply` workflow is separately designed.

## 12. Proof backend management

### 12.1 Provider interface

Backends implement narrow, library-owned capability interfaces rather than
adding ad-hoc CLI branches. The delivered contract is
[ADR-0017](adrs/adr-0017-backend-provider-contract-and-bookend-capture.md):

```rust
pub trait BackendProvider: Send + Sync {
    fn descriptor(&self) -> &BackendDescriptor;
    fn lifecycle(&self) -> &dyn BackendLifecycle;
    fn execution(&self) -> Option<&dyn BackendExecution>;
    fn replay(&self) -> Option<&dyn BackendReplay>;
    fn capabilities(&self) -> CapabilitySet;
}

pub trait BackendLifecycle: Send + Sync {
    fn discover(&self, probe: &ProbeContext<'_>, request: &DiscoveryRequest)
        -> Result<Installation, BackendError>;
    fn resolve(&self, request: &VersionRequest) -> Result<ResolvedRelease, BackendError>;
    fn plan_install(&self, request: &InstallRequest<'_>) -> Result<InstallPlan, BackendError>;
    fn check(&self, probe: &ProbeContext<'_>, installation: &Installation)
        -> Result<HealthReport, BackendError>;
    fn plan_preparation(&self, request: &PreparationRequest<'_>)
        -> Result<InstallPlan, BackendError>;
}

pub trait BackendExecution: Send + Sync {
    fn plan_run(&self, planning: &PlanningContext<'_>, installation: &Installation,
                request: &BackendRunRequest) -> Result<RunPlan, BackendError>;
    fn parse_run(&self, request: &BackendRunRequest, output: &CommandOutput)
        -> Result<BackendRunResult, BackendError>;
}

pub trait BackendReplay: Send + Sync {
    fn plan_replay(&self, planning: &PlanningContext<'_>, installation: &Installation,
                   request: &ReplayRequest) -> Result<RunPlan, BackendError>;
    fn parse_replay(&self, request: &ReplayRequest, output: &CommandOutput)
        -> Result<ReplayResult, BackendError>;
}
```

The separation is normative: lifecycle concerns stay apart from execution and
replay. `PlanningContext` is pure data (an injected `EnvironmentSnapshot`, the
host target, the workspace root, and the `ReleaseSourcePolicy`), so planning
methods are functions of their inputs and never spawn. `ProbeContext` adds the
injected `CommandRunner` and an optional `CancellationSignal`, and only
discovery and health checks receive it. A probe carries the signal into the
runner request it builds, so an already-raised signal refuses the probe before
a process starts.

Descriptors declare `Install`, `Preparation`, `SuiteExecution`, and
`ProofFileExecution`; `Replay` is derived from `replay().is_some()`. A provider
must declare a run target exactly when it offers an execution object, replay
requires suite execution, and a declared `Replay` must have a replay object.
`validate_provider` enforces those relationships, and
`BackendProvider::capabilities` removes an unbacked `Replay` declaration, and
every planning method returns `BackendError::Unsupported` for a capability or
target it did not declare.

Providers plan commands as argument vectors with absolute UTF-8 programs and
UTF-8 arguments. `validate_run_plan` enforces that shape, the 16 MiB per-stream
retention ceiling, and a `Bookend` head no larger than its reported bound
before a plan reaches a runner. `InstallPlan::validate` enforces the
release-source policy (HTTPS downloads and Cargo crate sources under
production; local archives only for tests), a valid SHA-256 digest, positive
bounded download limits, and lexical containment of install paths. It does not
resolve symlinks; the install executor must enforce filesystem containment
against the staging root.

Run results use ADR-0007's terminal statuses (`Proved`, `Falsified`,
`Unreachable`, `Undetermined`, `Unsupported`, `ExecutionError`) with optional
reasons. `interpret_runner_failure` maps a deadline to `Undetermined` with
reason `TimedOut`, a stdout limit to `Undetermined` with reason
`OutputTruncated`, and every other runner failure to `BackendError::Command`.

Per-stream capture keeps a bounded prefix and suffix. `OverflowPolicy` has
`Fail`, `Truncate`, and `Bookend { head_bytes }`; one accounting kernel serves
all three, `StreamLimit::bookend` clamps to the ceiling, and
`StreamLimit::retention` clamps a malformed pair to the reported bound before
an account is built. `StreamLimit::backend_default` requests 4 MiB of head and
12 MiB of tail. The kernel is proved in `verus/capture_accounting.rs`.

A `CommandSpec` may declare protected inputs. A `CommandRequest` binds each
declaration to exactly one `ProtectedInputChannel` value and may carry a
`CancellationSignal`. Before any process is created, `CommandRequest::validate`
checks the cancellation signal, then the delivery modes, then the binding. The
binding kernel rejects duplicate declarations, missing values, and extra values
in that order and is proved in `verus/protected_binding.rs`; its success
contract is a bijection, with coverage of every supplied key. Protected values
have a redacted `Debug` and no `Display`, `Clone`, or serialization; they never
enter argv, the environment, renderings, error text, or logs. Only public names
reach recorded commands.

The production runner refuses a valid request that declares a protected input
with `CommandError::ProtectedDeliveryUnavailable` until roadmap 4.4.2 adds
stdin delivery. `UnsupportedDelivery` keeps its different meaning: the request
is invalid for every runner. Both runners therefore reject invalid requests
identically, and the test-support `ScriptedCommandRunner` records a valid
protected request instead of refusing it.

The `test-support` feature exports the scripted runner and a `FakeBackend` that
exercises every capability through injected ports. A runner-contract suite runs
against both runners, and a no-global-state fitness test keeps process
environment access, current-directory changes, process-global state, and direct
process construction out of the library.

Roadmap 4.4.2 amends this contract under ADR-0017: the runner clears the child
environment and requires absolute programs, and returns timeouts and
cancellations as `Termination` data with the native status. It also adds
process-group ownership, non-reaping supervision, a single-thread poll loop,
and stdin delivery of protected inputs. `interpret_runner_failure` is then
replaced by interpreting `Termination`; `parse_run` keeps its signature.

### 12.2 Configuration and lock file

Project intent lives in `theoremc.toml`:

```toml
[backends.kani]
version_file = "tools/kani-version"
setup = true

[backends.verus]
version_file = "tools/verus-version"
target = "x86-linux"
checksum_file = "tools/verus-checksums.txt"

[run]
backend = "auto"
wait = true
jobs = 2
```

The paths above are examples, not defaults. `backend update` resolves an
explicit version request and writes both project intent and `theoremc.lock`.
The lock file records resolved versions, release source, checksum, required
Rust toolchain, and provider schema version. It does not record
machine-specific installation paths.

Installations live in the platform cache directory by default and may be
redirected with configuration. A cache entry is content-addressed by backend,
version, target, and checksum. Project deletion never removes a shared cache
entry.

### 12.3 Backend commands

`backend list` returns registered providers and configured/installed state.
`backend get` returns one descriptor, pin, installation, capability, and health
record.

`backend install <backend>` installs the locked or explicitly requested
release. It never rewrites project pins unless `--update-lock` is explicit. It
supports `--dry-run`, `--offline`, `--force`, and an explicit installation root.

`backend check <backend>` compares the installed tool with the resolved lock
and runs provider-specific usability probes. It performs no installation.

`backend sync` checks every selected backend and installs only missing or
mismatched locked releases. Its JSON plan lists each no-op and mutation.
`--dry-run` is available and network access is explicit through `--offline` or
`--allow-network` policy.

`backend update <backend>` changes a project pin and lock entry. It does not
install unless `--install` is supplied. `backend delete <backend>` removes a
specific theoremc-managed cache entry and requires `--force`. Forced deletion
still acquires the backend-cache locks in the §11.2 order and still observes
active-install leases: while any process holds a lease on the target entry,
deletion is refused, or waits only up to the configured admission timeout and
then fails with the same bounded diagnostic as a timed-out admission. `--force`
never bypasses an active lease, so deletion cannot remove an entry that an
in-flight `backend run` or top-level `run` is currently using.

`backend run <backend>` is the low-level compatibility and diagnostics path. It
accepts a proof file or harness plus typed common options and repeated
`--backend-arg`. Ordinary theorem execution uses top-level `run` so evidence,
identity, policy, and reports remain connected.

### 12.4 Kani parity

The Kani provider absorbs these `rust-prover-tools` behaviours:

- read and validate a semantic-version pin;
- install the requested `kani-verifier` release through Cargo;
- run `cargo kani setup` when configured;
- query and parse the installed Kani version;
- compare installed and expected versions; and
- execute generated harnesses and concrete playback.

The migration mapping is:

```text
prover-tools kani install
    -> cargo theorem backend install kani

prover-tools kani check-version
    -> cargo theorem backend check kani
```

The legacy `--kani-command` override becomes a typed executable plus argument
vector in configuration. Shell parsing is not part of the new stable contract.

### 12.5 Verus parity

The Verus provider absorbs these `rust-prover-tools` behaviours:

- read version and checksum pins;
- select a supported release target;
- download with bounded timeouts;
- require checksum verification before extraction;
- normalize the extracted installation directory;
- discover a configured binary or managed installation;
- query Verus for its required Rust toolchain;
- install the missing toolchain through Rustup when explicitly allowed; and
- execute a proof file while preserving the backend-native status in run data.

The migration mapping is:

```text
prover-tools verus install
    -> cargo theorem backend install verus

prover-tools verus run --proof-file <path>
    -> cargo theorem backend run verus --proof-file <path>
```

Default tests use fake executables and local archives. Real release downloads,
real toolchain installation, and long proofs remain opt-in integration jobs.

### 12.6 Future backends

Stateright, Creusot, Prusti, and other tools may register providers after their
theoremc evidence and intermediate-representation contracts exist. Merely
implementing installation is insufficient. A backend becomes available to
`run --backend auto` only after it can lower theorem semantics and produce a
canonical result.

## 13. Jobs, artefacts, delivery, and feedback

### 13.1 Run ledger

Every run, including a foreground run, has a durable record under:

```text
.theoremc/runs/<run-id>/
```

The directory contains `run.json`, `plan.json`, bounded command metadata,
backend stdout/stderr logs, generated reports, and replay artefacts. A
workspace-local append-only index supports bounded job listing. The resource
limits in §8.6 apply to every run and process. Writes use a lock and atomic
replacement where the platform permits it; run pruning and index compaction
hold the workspace lock, while updates inside a run hold its per-run lock.

`jobs list` supports status, backend, theorem ID, time-range, and parent-run
filters. `jobs get` returns one run summary and optional bounded log excerpts.
`jobs cancel` records cancellation intent and terminates only a theoremc-owned
active process. `jobs prune` supports `--before`, `--status`, `--dry-run`, and
`--force`; it never deletes the newest record for an idempotency key without
naming that consequence in the plan.

### 13.2 Delivery

Commands that create artefacts accept:

```text
--deliver stdout
--deliver file:<path>
--deliver webhook:<url>
```

`--deliver stdout` is supported only in human/plain mode. Combining it with
`--json` is a usage error, because JSON mode reserves stdout for exactly one
JSON document; JSON callers must select `file:<path>` or another supported
non-stdout target.

The local implementation must ship before webhook delivery. `stdout` is a
validated stream with partial-write semantics: the artefact is fully validated
before the first byte is written, and an interrupted terminal or pipe write
leaves a truncated stream that cannot be rolled back. File delivery is atomic,
using a temporary sibling, a flush, and a rename; callers that require atomic
bytes use file delivery. Unknown schemes enumerate supported values. Webhook
delivery, when implemented, reports HTTP status, retryability, and whether the
local canonical artefact remains available.

Large reports never default to stdout in JSON mode. The JSON result points to
the delivered or local artefact.

### 13.3 Feedback

`feedback <text>` writes one local JSON Lines record containing CLI version,
command path, optional diagnostic code, timestamp, and user text. It excludes
proof contents, source paths, environment values, and logs unless the caller
attaches them explicitly. Optional upstream delivery requires configured
consent and reports local and remote outcomes separately.

## 14. Agent context and long-form workflows

`cargo theorem context --json` emits OrthoConfig's compact, versioned
agent-context document generated from the registered command tree. During the
foundation slice, that tree contains only the entry points implemented in that
slice. Later roadmap slices add their command paths and behaviour metadata to
the same generated context when their handlers are implemented. The context
includes:

- every currently registered command path and canonical/domain verb;
- required and optional inputs, types, defaults, enum values, and environment
  bindings supported by those commands;
- interaction, mutation, dry-run, force, idempotency, and network contracts
  declared for those commands;
- stdout, stderr, JSON, and exit-code contracts for those commands;
- pagination and bounded-response metadata where those commands define them;
- global configuration and profile support exposed by the foundation; and
- short invocation examples generated from the same command tree.

Context generation is read-only, does not require a theoremc project, and does
not probe the network or installed backends. Project-specific context and
backend capability metadata are deferred with project discovery and backend
handlers; they do not appear in the foundation context.

Long-form agent workflow material, including a future `SKILL.md`, is validated
against the compact context rather than becoming another hand-maintained
command schema.

## 15. Mapping to agent-native principles

| Principle                          | `cargo theorem` contract                                                                                                |
| ---------------------------------- | ----------------------------------------------------------------------------------------------------------------------- |
| Non-interactive by default         | No command requires prompts; `--no-input` makes the contract explicit; destructive bypass is `--force`                  |
| Structured, parseable output       | `--json` provides one versioned document; data uses stdout, diagnostics use stderr, subprocess streams become artefacts |
| Errors that teach                  | Invalid values include `valid_values`; ambiguous packages and selectors enumerate bounded choices                       |
| Safe retries and explicit mutation | Mutations support `--dry-run`; writes are atomic and idempotent; run submissions accept idempotency keys                |
| Bounded responses                  | List commands use `--limit` and `--cursor`; summaries and log previews have hard bounds                                 |
| Familiar vocabulary                | Primary resources use `list`, `get`, `create`, `delete`; domain exceptions are declared in agent context                |
| Layered introspection              | `--help`, `context --json`, and validated long-form workflow material share one metadata spine                          |
| Async-aware execution              | `run --no-wait` returns a durable job ID; `jobs` supports list, get, cancel, and prune                                  |
| Persistent profiles                | Named overlays merge between project files and environment variables; secrets are redacted from context                 |
| Two-way I/O                        | `--deliver` routes artefacts and `feedback` records friction through explicit, inspectable contracts                    |

*Table 4: Agent-native principles mapped to CLI contracts.*

## 16. Security and trust boundaries

Backend installation and execution cross a supply-chain boundary. The CLI must:

- require HTTPS release sources unless a test-only provider is injected;
- verify Verus and similar archive checksums before extraction;
- reject archive paths that escape the staging directory;
- use bounded download size, connection timeout, and total timeout;
- avoid shell interpolation and execute only argument vectors;
- accept public values only through `--backend-arg`; deliver provider-declared
  protected secrets through a non-argv channel and retain only redacted,
  non-redeemable names or surrogates in command metadata, provenance, logs, and
  run records;
- never serialize or log protected secret bytes, including in injected runner
  inputs or provenance;
- distinguish project-trusted configuration from command-line overrides;
- never execute a newly discovered project hook during `list`, `get`,
  `context`, or a dry run; and
- record executable path, resolved version, checksum where available, public
  backend arguments, and redacted, non-redeemable protected-input names or
  surrogates in provenance.

`build.rs` is executable project code. The injector edits it, but direct
`build-script run` executes only theoremc's reusable build service. Theoremc
performs no network access or backend installation for either check mode.
Top-level `check --compile` invokes Cargo and therefore may execute the
package's normal build script; that arbitrary project code may access the
network or install tools outside theoremc's control. Top-level `run` may also
invoke Cargo as part of execution and has the same project build-effect
boundary; it still never installs a backend implicitly. Plans and context must
state these boundaries.

## 17. Observability

Application and library operations emit structured `tracing` spans for project
resolution, plan construction, file mutation, backend discovery, installation,
execution, parsing, report rendering, and delivery. Human and JSON renderers
are subscribers to domain events and results, not the source of truth.

Metrics use low-cardinality labels such as command, backend, outcome class, and
installation result. The CLI must not use theorem IDs, paths, run IDs, raw
error text, or profile names as metric labels. Libraries do not install global
subscribers or recorders.

### 17.1 Metric registry

Emission follows the repository-wide `metrics` policy: counters for cumulative
events, gauges for values that rise and fall, and histograms for distributions.
Names are stable, prefixed `theoremc_`, and each is declared with a matching
`describe_counter!`, `describe_gauge!`, or `describe_histogram!`.

**Table:** Metric registry

| Metric                               | Kind      | Labels                 | Meaning                                              |
| ------------------------------------ | --------- | ---------------------- | ---------------------------------------------------- |
| `theoremc_command_total`             | counter   | `command`, `outcome`   | Completed invocations by terminal outcome            |
| `theoremc_command_duration_seconds`  | histogram | `command`, `outcome`   | End-to-end command latency                           |
| `theoremc_jobs_active`               | gauge     | `state`                | Runs currently queued, running, or awaiting delivery |
| `theoremc_job_retries_total`         | counter   | `backend`, `reason`    | Backend job retries by reason                        |
| `theoremc_lock_wait_seconds`         | histogram | `store`                | Time spent waiting for a persistence lock            |
| `theoremc_lock_timeouts_total`       | counter   | `store`, `owner_alive` | Acquisitions that reached the bounded timeout        |
| `theoremc_backend_cache_bytes`       | gauge     | `state`                | Cache bytes held as reserved, staged, or committed   |
| `theoremc_backend_cache_entries`     | gauge     | `state`                | Cache entries in the same three states               |
| `theoremc_backend_cache_total`       | counter   | `event`                | Cache decisions and admissions                       |
| `theoremc_output_truncated_total`    | counter   | `scope`                | Streams, artefacts, or records truncated at a bound  |
| `theoremc_recovery_total`            | counter   | `action`, `result`     | Startup-reconciliation decisions and outcomes        |
| `theoremc_delivery_total`            | counter   | `scheme`, `outcome`    | Delivery attempts by scheme and result               |
| `theoremc_delivery_duration_seconds` | histogram | `scheme`, `outcome`    | Delivery latency                                     |
| `theoremc_feedback_total`            | counter   | `outcome`, `mode`      | Feedback records accepted, written, or delivered     |

*Table 5: Stable metric names, kinds, label sets, and meanings.*

Label values are drawn from closed sets the CLI controls. `command`, `outcome`,
`store`, `state`, `event`, `scope`, `action`, `result`, `scheme`, `mode`,
`reason`, and `backend` are enumerations named by this design or by a provider
descriptor; none carries caller text. `theoremc_backend_cache_total` uses
`event` values `hit`, `miss`, `admission_denied`, `evicted`, `reclaimed`, and
`rejected`; `theoremc_recovery_total` uses `action` values `adopt`,
`terminate`, and `fence`, with `result` values `completed` and `failed`.

### 17.2 Structured events and correlation

Command submission, state transitions, retries, cancellation, crash recovery,
lock failure, cache decisions, resource truncation, and delivery each emit a
structured event carrying `command`, a `run_id` or `job_id` correlation,
`backend`, `attempt`, `elapsed`, `state`, and a categorized error. Events
exclude secrets, payloads, paths, theorem IDs, and raw error text, in line with
§16. Correlation identifiers are event fields and never metric labels.

Spans cover child-process execution, storage access, job handling, network
delivery, and asynchronous task boundaries, with bounded timing attributes for
the process, storage, queue, and delivery edges. A `Span::enter()` guard is
never held across `.await`; asynchronous work uses `Instrument::instrument`.

### 17.3 Verification and alerting

Tests assert that every registered metric is emitted with its documented kind
and label set, that each has a description, and that no unbounded value ever
reaches a label. Alerting acts on a sustained rise in `theoremc_command_total`
failures, `theoremc_jobs_active` queue growth, `theoremc_lock_timeouts_total`,
cache `admission_denied` and `reclaimed` events,
`theoremc_output_truncated_total` for artefact and stream scopes, and
`theoremc_recovery_total` interruptions.

## 18. Test and release strategy

The CLI requires these test layers:

- unit tests for pure selection, version, pin, checksum, output, exit-code, and
  plan logic;
- property tests for selector composition, cursor round-trips, path containment,
  idempotent mutation plans, and argument-vector preservation;
- `rstest-bdd` scenarios for public command workflows and policy decisions;
- snapshot tests for help, `context --json`, JSON envelopes, diagnostics, plans,
  and human summaries;
- fixture Cargo workspaces covering missing, empty, managed, and complex
  `build.rs` files;
- fake command-runner tests for Cargo, Rustup, Kani, and Verus without process
  globals or environment mutation;
- protected-input tests proving secret bytes and redeemable references never
  enter argv, serialization, logs, provenance, or persistence, and that public
  arguments remain intact;
- command-runner tests proving protected inputs bind exactly once through the
  injected channel and reject missing, extra, duplicate, and unsupported
  references before process creation;
- concurrency tests for simultaneous submissions, idempotency reservation
  success, failure, cancellation, and crash recovery, profile and feedback
  contention, cache admission with active leases, cache lock ordering, and lock
  timeout;
- resource overflow, stream and artefact truncation, run retention, the
  aggregate feedback byte/file cap and locked deletion during rotation, and
  bounded-parser tests;
- cancellation and shutdown tests for owned process trees, bounded grace
  periods, and temporary-file cleanup;
- crash-recovery tests for orphaned tasks and process-group adoption or
  termination, writer fencing, profile and feedback transactions, cache
  publication and lease release, idempotency reconciliation, and retained
  partial records; and
- partial-failure tests for atomic theorem/backend outcomes and bounded
  unfinished-work diagnostics;
- end-to-end tests invoking `cargo-theorem` through Cargo's external-subcommand
  convention;
- schema validation for canonical JSON, JUnit XML, and Cucumber JSON;
- migration parity tests derived from every `rust-prover-tools` public command;
  and
- opt-in network and real-prover jobs separated from the default gate.

A command does not become stable until its human help, agent context, JSON
success and error forms, exit class, dry-run behaviour where relevant, and
bounded-output contract have tests.

The release that claims `rust-prover-tools` replacement must run parity
fixtures for Kani installation/checking and Verus installation/execution on
every supported host. The Python tool remains available until that release
ships, then moves to maintenance-only status before archival.

## 19. Delivery sequence and dependency gates

Implementation proceeds through vertical slices rather than building the entire
command tree as empty scaffolding:

1. Establish the `cargo-theorem` crate, workspace MSRV CI, the OrthoConfig
   v0.12.0 configuration and profile spine, behaviour metadata, JSON protocol,
   and `context --json`.
2. Add Cargo workspace discovery plus read-only `list`, `get`, and `check`.
3. Add mutation plans, `init`, theorem/action scaffolding, and build-script
   install/check/run/delete.
4. Add backend provider contracts and Kani/Verus management parity.
5. Connect Kani theorem execution to the canonical run model and durable ledger.
6. Add reports, stable aliases, replay, and CI formats formerly assigned to
   `theoremd`.
7. Add profiles, delivery, feedback, and detached jobs using OrthoConfig's
   reusable contracts or explicitly tracked temporary adapters.
8. Retire `rust-prover-tools` only after cross-platform parity and migration
   documentation pass their release gates.

The roadmap records the atomic tasks and their exact dependencies.

## 20. Deferred extensions

These extensions are compatible with the design but do not block the first
stable CLI:

- remote execution providers and shared job ledgers;
- MCP server generation from agent context;
- automatic shell completion installation;
- signed backend lock files or provenance attestations;
- webhook delivery and upstream feedback endpoints;
- incremental execution based on semantic dependency graphs; and
- proof-result caching shared across workspaces.

[^agent-native]: Trevin Chow, ["10 Principles for Agent-Native
    CLIs"][agent-native], 1 May 2026.
[^ortho-agent-native]:
    [`leynos/ortho-config` agent-native CLI assistance
    design][ortho-agent-native]. The adopted dependency and localization
    boundary are recorded in [ADR-0009](adrs/adr-0009-orthoconfig-cli-configuration.md).

[agent-native]: https://trevinsays.com/p/10-principles-for-agent-native-clis
[ortho-agent-native]: https://github.com/leynos/ortho-config/blob/main/docs/agent-native-cli-design.md
