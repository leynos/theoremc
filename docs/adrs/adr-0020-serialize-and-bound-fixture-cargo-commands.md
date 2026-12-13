# Architectural decision record (ADR) 0020: Serialize and bound fixture cargo commands

## Status

Accepted. Every fixture `cargo` and `cargo kani` command holds a cross-process
advisory lock for its whole lifetime and runs under a deadline that fails the
test when it overruns. Amends ADR-0012.

## Date

2026-11-23

## Context and problem statement

Three integration suites build temporary fixture crates with a real
`cargo build`: `theorem_file_macro_bdd`, `build_suite_bdd` and
`build_discovery_bdd`. ADR-0012 gave them one warm target and put them in the
`nested-cargo-builds` nextest group, which runs one such test at a time.

That was not enough. Issue #197 recorded a `make test` run on a shared host in
which all nine `theorem_file_macro_bdd` scenarios were still running after 78
minutes and had to be killed by hand:

- nextest ran the nine scenarios as nine processes at once, each in its own
  process group, so each had its own copy of the suite's `static Mutex<()>`.
  The mutex serialized nothing, and the doc comment that claimed it protected
  "in-process test parallelism" described a guarantee the runner never provided.
- The nine builds between them had 145 compiler invocations in flight or queued
  at once. One fixture held Cargo's host-wide `~/.cargo/.package-cache` lock
  while it waited for compiler admission, and 62 other Cargo processes on the
  host queued behind it.
- A killed run skipped the fixtures' `TempDir` destructors. One host had
  accumulated 49 fixture directories totalling about 2 GB under `/tmp`.
- The suites had no timeout of their own. Their doc comment deferred to CI's job
  timeout, which a local gate does not have, so a stalled scenario held the
  host's resources indefinitely.

The nextest group is the right default and stays, but it is configuration: a
renamed binary or a lost override silently removes it, and it does not cover a
direct `cargo test --test theorem_file_macro_bdd` run such as `make kani` uses.

## Decision drivers

- The serialization must hold across processes, because nextest's unit of
  isolation is the process.
- A stalled fixture must fail the test that started it, with the command and the
  output, rather than wait for an outer timeout that names nothing.
- A warm run must not rebuild what the previous run built.
- A killed run must leave nothing outside the build directory.
- The guarantees must be cheap to check and hard to dismantle by accident.

## Decision

### Serialization

Every fixture command takes an advisory whole-file lock on
`<shared-target>/fixture-cargo.lock` before it starts and holds it until it
returns. The lock is polled non-blockingly with a bounded wait, and a timeout
names the lock path and the elapsed wait. It is `flock` on Unix, reached through
`rustix::fs::flock` on a capability-held file, because the repository's
`no_std_fs_operations` policy forbids `std::fs`. The standard library's
advisory lock is used on non-Unix hosts.

Two handles opened separately in one process conflict, because the lock belongs
to the open file description rather than to the process. That is what makes the
guarantee hold when nextest turns each test into a process. The operating
system releases the lock when the descriptor closes and when the process exits
for any reason, including a signal that skips destructors, so a killed run
cannot wedge later runs.

### Deadline and cleanup

Every fixture command runs under a deadline exported as
`DEFAULT_FIXTURE_COMMAND_TIMEOUT` (540 seconds) and overridable through
`THEOREMC_FIXTURE_COMMAND_TIMEOUT_SECS` for a slower host. The deadline sits
below the nextest group's own allowance so this code reports an overrun with
the command and its output before nextest terminates the test with nothing but
a timeout notice. The group's allowance is 7200 seconds. This work raised it
from 600 to 1200 seconds on measurement — a cold fixture build was still
running at 540 seconds while every compiler slot on the host was held by other
work, and the default deadline correctly failed it — and the integration onto
main keeps main's larger 7200-second figure, which was raised there for the
same contended-host reason. The default stays below 600 seconds so an ordinary
host reports the overrun itself; the larger allowance exists so a saturated
host can raise the deadline without nextest killing the test first.

Each stream's output is retained up to a fixed limit, applied inside the reader
thread before anything enters the channel, and the retained text is marked when
the limit cut it off. The channel is drained only after the child exits, so a
limit applied at drain time would leave the channel itself growing with the
child's total output, and a build that wrote without bound would exhaust the
host's memory before its deadline could fire. Bytes past the limit are still
read and discarded, because a child that blocked on a full pipe would look
exactly like the hang the deadline exists to end.

Per command is not enough, because the group's allowance is per test. Every
command is therefore also clamped to what remains of a 1140-second per-test
budget, which starts at the test's first fixture command. The clock is
thread-scoped: nextest gives each test its own process, and libtest gives each
test its own freshly spawned thread, so the thread is the test under both
runners this repository uses. A test whose commands would sum past the group's
allowance now fails with the fixture diagnostic instead of being killed by
nextest.

The clamp caps the override as well, so a host that genuinely needs more than
1140 seconds for one test must raise the budget constant and the group's
`slow-timeout` together: no environment setting lifts the cap on its own. That
is deliberate. The budget must stay below the group allowance, or the fixture
code would never report the overrun before nextest terminated the test.

On Unix the child runs in its own process group, and a timeout kills the group
before reaping the direct child. Killing only `cargo` would leave the `rustc`
and `kani-compiler` work it started running, still holding the resources the
deadline exists to release. On non-Unix hosts only the direct child is killed;
the compiler work a `cargo` started can then run to completion on its own. That
is a documented limitation of the fallback, and this repository's gates run on
Unix.

The `cargo kani` availability probe is part of the same policy, with one
deliberate exception to the lock. It runs **without** the fixture lock, under
its own short deadline, and reports one of three outcomes: available;
unavailable with the reason; or timed out. Taking the lock would let an
unrelated fixture build's hold be reported as Kani being unavailable, which is
the wrong diagnosis for a probe that never reached the tool. The probe starts
the test's fixture budget, so its time is charged to the test rather than being
free. Unavailability skips the scenario unless `THEOREMC_REQUIRE_KANI=1`, and a
timeout is always a failure: a hung probe is a broken environment, not evidence
that Kani is absent.

### Placement

Fixture sources are created in `<shared-target>/sources`, not in `$TMPDIR`, so
`cargo clean` removes them with the artefacts they produced and an interrupted
run cannot leave them behind. Each fixture is still a `TempDir`, so the
ordinary exit path is unchanged. Each generated manifest carries an empty
`[workspace]` table: a fixture created inside the repository tree would
otherwise be treated as a candidate member of the repository workspace.

### Reuse and build inputs

This record originally had each fixture name the checkout's build-support crate
by path instead of copying it.
[ADR-0019](adr-0019-fetch-once-then-build-fixtures-frozen.md) landed after it
and keeps the copy, instead giving each fixture a *committed template lock* and
a dedicated Cargo home, and running every build `--frozen`. The two decisions
are compatible on the point that matters here: the shared warm target still
compiles third-party dependencies once, and the fixtures' own `fx_*` packages
still keep their artefacts apart by unique name. Where this record and ADR-0019
disagree on how a fixture obtains its dependencies, ADR-0019 is the later
decision and governs: fixtures copy build-support, seed a template lock, and
pass `--frozen` (which implies `--locked --offline`). What this record adds on
top is that those frozen builds run **one at a time across processes** under
the cross-process lock and a deadline, which is what ADR-0019's in-process
mutex could not provide.

The suites keep a real `cargo build`. `cargo check` runs build scripts and
would produce the generated suite, and it would report the compile diagnostics
the suite asserts, but the Kani scenarios need the artefacts a build produces,
and one command keeps the suite honest. The warm shared target, not a weaker
command, is what removes the cost that motivated the question.

### What reuse is demonstrated, and what is configuration

The in-run claim — that a second fixture build compiles nothing but its own
package — is demonstrated by `tests/build_suite_bdd.rs`, which parses the
`Compiling` lines of a `-vv` log and fails if a registry or checkout package
appears. The cross-run claim depends on the fixture target surviving between
runs: `cargo clean` removes it, and a different `CARGO_TARGET_DIR` gives a
different target. Both are deliberate — a cleaned target is a cold target — but
they mean the cross-run saving is a property of the target directory's
persistence, not a guarantee this record makes.

### The nextest group stays

The `nested-cargo-builds` group keeps `max-threads = 1` and covers the fixture
binaries. `tests/nextest_config_contract.rs` reads `.config/nextest.toml` and
fails if the group loses its limit, loses one of the exact binary filters,
allows less than the exported deadline, or if the run-level `global-timeout`
does not exceed the group allowance.

Serializing the suites has a consequence for the run budget: a suite whose
tests used to overlap now takes the sum of its tests' allowances. A contended
run of `theorem_file_macro_bdd` reached 2700 s with sixteen tests passed and
none failed, and the then-committed 45-minute `global-timeout` cancelled it.
The run allowance is 270 minutes on main, above the group's 7200 seconds, and
this record treats it as the same kind of bound as the per-test one: it
terminates a hang, it does not decide whether slow work is allowed to finish.

## Known limitations

Because a fixture command leads its own process group, a signal the test runner
sends to the *test's* process group does not reach it. Two mechanisms close
that gap without `unsafe` code.

Every command runs under a POSIX `sh` supervisor. The command runs in a
subshell that writes its exit status and completion time to a file beside the
lock. The supervisor compares `/proc/uptime`, which is monotonic and reported
to hundredths of a second, against the deadline in one-second steps and, once
the deadline passes without a status, kills the whole process group with
`kill -KILL 0`. Counting the clock rather than the steps means a slow scheduler
delays a check but cannot extend the budget, and the hundredths are compared
strictly, so a command that ends a fraction of a second late is an overrun. A
completion after the deadline is rewritten as an overrun, and a completion
whose timestamp cannot be read is a supervisor failure, so a delayed check or
an unusable clock never turns an overrun into a completion. Whole-second
`sleep` steps are used because POSIX `sleep` need not support fractions. The
runner places the supervisor at the head of the group, so the signal reaches
the command too. The supervisor outlives the test that started it, so a
survivor is ended even when no runner is alive and no later command runs. While
the runner is alive, its own bound (the deadline plus 30 seconds) is only a
backstop for a hung supervisor.

The supervisor is Linux-only, because `/proc/uptime` is the only source
available to a shell whose monotonicity is guaranteed rather than an
implementation detail of `ps` or `date`. On other hosts the harness runs the
command directly: the inherited lock still keeps a survivor exclusive, but that
survivor has no deadline of its own. The repository's gates and CI run on
Linux, where the full guarantee holds.

The lock descriptor is opened without `O_CLOEXEC`, so every child inherits it.
The supervisor therefore keeps the lock held until it and the command it
watched have exited, even when the test process was killed the moment after the
spawn. A later run blocks on the lock instead of starting beside the survivor,
and the operating system releases the lock when the last holder is gone. On a
host where the supervisor is unavailable, the harness runs the command
directly; the descriptor is still inherited, so the lock keeps covering a
survivor for as long as any child holds it, but there is no deadline for that
survivor. The repository's gates run on Unix.

The remaining limits are the margin and the lock wait. A survivor can live for
its deadline plus 30 seconds after its owner dies, and a later command whose
own deadline is shorter reports a lock timeout naming the path and the elapsed
wait rather than waiting indefinitely. A parent-death signal would close the
gap at the instant of cancellation; `PR_SET_PDEATHSIG` is set from a `pre_exec`
closure, which is `unsafe`, and the workspace forbids `unsafe`. Leaving the
child in the test's process group would let cancellation reach it but would
give up the timeout cleanup the deadline exists for: killing only `cargo` leaves
`rustc` and `kani-compiler` running. The trade-off is recorded here so a
future change can revisit it with the cost in view.

## Consequences

- A fixture build starts only when every other fixture command has finished, so
  the suite's wall time is the sum of its builds rather than their maximum. On
  a warm target each build is a few seconds; the serial order is what makes the
  shared target safe to use at all.
- A second run on a warm workspace reuses the shared target and recompiles only
  the `fx_*` packages.
- A killed run leaves fixture sources under the target, where `cargo clean`
  removes them, and never in `$TMPDIR`.
- A stalled command fails its own test within 540 seconds, naming the command
  and showing its output.
- Fixture packages are still renamed uniquely (`fx_<pid>_<sequence>_<clock>`),
  because the shared target would otherwise let two fixtures read each other's
  generated suite.
- A developer can raise the deadline for a slow host without editing code.
- The per-test budget is an explicit value passed from the test boundary, so a
  test's total fixture time is visible at its call sites rather than held in
  process-global state.
- The four small pure relations that decide safety — the retention cap,
  `toml_path`, `parse_duration` and the deadline clamp — carry property tests
  over arbitrary inputs, alongside the example tests that state each contract.

## Alternatives considered

### Keep the in-process mutex and rely on the nextest group

Rejected. The mutex never serialized anything under nextest; keeping it would
preserve a comment that states a false guarantee. The group alone does not cover
`make kani`'s direct `cargo test` run.

### Per-fixture private target directories

Rejected. That is the ADR-0012 baseline: it rebuilds the whole dependency graph
for every fixture, which is what made the suite slow enough that the fan-out
mattered.

### `cargo check` instead of `cargo build`

Rejected for the reasons above: the Kani scenarios need built artefacts, and
one command keeps the suite's meaning uniform.

### `--locked` fixtures

Superseded by ADR-0019. This record rejected `--locked` because the fixture
manifest differs from the workspace's, so a copied workspace lock could not
describe it. ADR-0019 resolves that by giving each fixture its own committed
template lock and running `--frozen`, which implies `--locked`. The lock is now
a template per dependency graph rather than a copy of the workspace lock, so
`--frozen` is correct.

## Amendments

None. This record amends ADR-0012 and is not itself amended.

## Verification notes

- The non-Linux Unix fallback is compiled under `-D warnings` for
  `x86_64-unknown-freebsd` but is not executed by this repository's gates or by
  the hosted checks, which run on Linux. An operator on a non-Linux Unix host
  is the only place that branch runs.
- The supervisor's clock is `/proc/uptime`, which is Linux-only; it is read in
  whole-second steps and compared in hundredths.
