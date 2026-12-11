# Architectural decision record (ADR) 0017: Backend provider contract and bookend capture

## Status

Accepted. Defines the proof-backend provider contract and the
subprocess-output, protected-input, and request-validation additions to
`theoremc-runner`. It amends the runner contract in
[ADR-0014](adr-0014-workspace-and-package-selection.md) and the cleanup
guarantee in [ADR-0015](adr-0015-command-runner-cleanup-guarantee.md), and it
records the contract changes that roadmap 4.4.2 implements.

## Date

2026-12-02.

## Decision metadata

- Deciders: theoremc maintainers.
- Technical story: roadmap task 4.4.1 required one contract that every proof
  backend plugs into, built on the 4.2.1 runner without changing any behaviour
  that runner already guarantees.

## Context and problem statement

Roadmap task 4.2.1 (pull request [#257], merged as `5367a19`) delivered
`crates/theoremc-runner`: `CommandRunner`, `SystemCommandRunner`, `CommandSpec`,
`StreamLimit` with `Fail` and `Truncate`, `CapturedStream` with seen and
retained counts, `CommandOutput`, and the cleanup guarantee that ADR-0015
records. Three gaps remained:

- nothing described a proof backend, so later Kani and Verus work had no port
  to implement;
- a backend could retain the start or the end of a long log, but not both,
  although Kani prints compile errors first and its verdict last;
- commands had no way to declare protected inputs, and no shared validation
  could reject a bad declaration before a process was created.

Design §12.1 was explicitly illustrative. Roadmap 4.4.1 had to freeze the
contract, add the missing runner surface, introduce the repository's first
Verus proofs, and keep every 4.2.1 guarantee.

## Decision drivers

- One injected runner owns every process; providers never spawn.
- Protected values never enter argv, the environment, renderings, logs, or
  error text.
- Capture is bounded at both ends, with exact accounting and a 16 MiB ceiling.
- A provider describes its capabilities honestly and validates its own plans.
- Proofs are reserved for the security gate (binding) and the accounting
  kernel (capture); everything else uses tables, properties, and process tests.

## Options considered

### Option A: sans-I/O providers

Providers return probe steps such as `ProbeStep::Run(CommandSpec)` or
`Done(value)` and interpret the output separately, so every method is a pure
function and an orchestrator owns all I/O. This is the strongest shape for
testability and would let the orchestrator time, bound, and cancel every probe
uniformly. It diverges from the accepted design §12.1 shape, introduces a step
protocol into every method, and moves backend-specific interpretation out of
the provider. Rejected for 4.4.1; it remains the migration path if probing
grows.

### Option B: provider methods receive the runner directly

Rejected. Planning would become effectful, providers would choose when to
spawn, and the same plan could not be tested without a process boundary.

### Option C: two contexts

Accepted. `PlanningContext` is pure data: the environment snapshot, the host
target, the workspace root, and the release-source policy. `ProbeContext` adds
the injected runner and an optional cancellation signal and is passed only to
discovery and health checks.

## Decision outcome / proposed direction

### Provider contract

`theoremc-runner` owns `BackendProvider`, `BackendLifecycle`,
`BackendExecution`, and `BackendReplay`. Lifecycle concerns (discovery, release
resolution, installation planning, health, preparation) stay separate from
execution and replay. A descriptor declares `Install`, `Preparation`,
`SuiteExecution`, and `ProofFileExecution`; `Replay` is derived from
`replay().is_some()`. `validate_provider` rejects a declared run target without
an execution object, an execution object with no declared target, replay
without suite execution, and a declared `Replay` with no replay object.
`BackendProvider::capabilities` removes an unbacked `Replay` declaration, so
the reported set follows the objects rather than the descriptor alone.

Planning methods receive `PlanningContext` and return argument-vector plans.
`validate_run_plan` requires an absolute UTF-8 program, UTF-8 arguments, and
stream limits within `MAX_RETAINED_BYTES`. `InstallPlan::validate` enforces the
release-source policy (HTTPS downloads and Cargo crate sources under
production; local archives only for tests), a valid SHA-256 digest, bounded
downloads, and lexical containment of install paths. It does not resolve
symlinks; the install executor must enforce filesystem containment against the
staging root.

Outcomes use ADR-0007's six terminal statuses with optional reasons.
`interpret_runner_failure` projects a deadline to `Undetermined` with reason
`TimedOut`, a stdout limit to `Undetermined` with reason `OutputTruncated`, and
every other runner failure to `BackendError::Command`.

### Bookend capture

`OverflowPolicy::Bookend { head_bytes }` keeps a prefix and the most recent
bytes. One capture-accounting kernel serves `Fail`, `Truncate`, and `Bookend`;
`StreamLimit::bookend` clamps the pair to 16 MiB and
`StreamLimit::backend_default` requests 4 MiB of head and 12 MiB of tail.
`StreamLimit::retention` clamps a malformed pair to the reported `bytes`, and
`validate_command_spec` rejects such a pair, so retained bytes can never exceed
the advertised bound. `CapturedStream` records `head_bytes` and exposes
`head()` and `tail()`. `verus/capture_accounting.rs` proves the accounting
relation over unbounded chunk sequences, and `tests/verus_mirror.rs` fails when
a marked production body and its mirror drift.

### Protected inputs and request validation

A `CommandSpec` may declare `ProtectedInputDeclaration`s. A `CommandRequest`
binds each declaration to exactly one `ProtectedInputChannel` entry and may
carry a `CancellationSignal`. `CommandRequest::validate` rejects, in order, a
raised cancellation signal, an unsupported delivery mode, and a missing, extra,
or duplicate binding. The binding kernel is mirrored in
`verus/protected_binding.rs`, which proves an injective binding, full
supplied-key coverage on success, completeness, and genuine witnesses. Values
have a redacted `Debug`, no `Display`, no `Clone`, and no serialization; the
channel's `Debug` reports only its size.

`SystemCommandRunner` validates every request and refuses a valid request that
declares a protected input with `CommandError::ProtectedDeliveryUnavailable`
until roadmap 4.4.2 implements stdin delivery. This interim refusal is distinct
from `UnsupportedDelivery`, which means the request is invalid for every
runner, so both runners reject invalid requests identically.

### Test support

The `test-support` feature exports `ScriptedCommandRunner`, which applies the
same validation and records each command's specification and public protected
names, and `FakeBackend`, which exercises every capability through injected
ports. A runner-contract suite runs the same cases against both runners, and a
no-global-state fitness test reads the crate sources and forbids process
environment access, current-directory changes, process-global state, and direct
process construction outside `system.rs`.

### Approved changes for roadmap 4.4.2

ADR-0017 records two supersessions that roadmap 4.4.2 implements:

- clearing the child environment and requiring absolute programs, superseding
  the inherited-environment and bare-program-name guarantees; the 4.2.1
  `cargo metadata` adapter then supplies `PATH`, `HOME`, and Rustup variables
  from its injected environment;
- returning timeouts and cancellations as `Termination` data with the native
  status, superseding the timeout error, and updating `map_command_error` and
  `check_exit` in the adapter.

4.4.2 also owns process-group ownership, non-reaping supervision, a
single-thread poll loop, stdin delivery of protected inputs, and the fake-tool
executable, as recorded in the 4.4.1 ExecPlan.

## Consequences

- No user-visible command changes; backend commands arrive in roadmap 4.4.3.
- The contract is pre-1.0 and may change with every caller in one change.
- Every later provider must pass its planned commands through
  `validate_run_plan` and its install plans through `InstallPlan::validate`.
- The two kernels are the only proved code; a change to either requires the
  mirrored change and `make verus`.
- Until 4.4.2, a valid protected request cannot run: the production runner
  refuses it, which is intentional and visible in both runners' contract.

## Proof inventory

- `verus/capture_accounting.rs` proves the head, tail, ring-order, and
  saturation accounting for every overflow policy. Verus reports 14 verified
  items.
- `verus/protected_binding.rs` proves binding soundness, completeness, and
  fault witnesses, including the duplicate, missing, and extra witnesses. Verus
  reports 13 verified items for this module; the root reports 27 in total.
- The tripwire in `crates/theoremc-runner/tests/verus_mirror.rs` is in
  `make test`; `make verus` is outside `all`, `test`, and `lint` because it
  needs the pinned download.

## References

- [ExecPlan for roadmap 4.4.1](../execplans/4-4-1-backend-provider-contract.md)
- [Design specification](../cargo-theorem-cli-design.md) §§8.6, 11.3, 12.1, 16
- [ADR-0007](adr-0007-verus-backend-preservation-invariants.md)
- [ADR-0014](adr-0014-workspace-and-package-selection.md)
- [ADR-0015](adr-0015-command-runner-cleanup-guarantee.md)
- [Verus pins](../../tools/verus/README.md)

[#257]: https://github.com/leynos/theoremc/pull/257
