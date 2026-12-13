# Architectural decision record (ADR) 0012: Shared warm target for fixture crates

## Status

Accepted. Fixture crates that integration tests build with `cargo` share one
warm target directory and build offline.

Amended by [ADR 0019](adr-0019-fetch-once-then-build-fixtures-frozen.md)
(2026-11-23): the fixture no longer copies the workspace `Cargo.lock`; it seeds
a committed template lock from a dedicated Cargo home and builds `--frozen`.
The original decision text is preserved here as history; see
[Amendments](#amendments).

**Amended by ADR-0012 (2026-11-06), (2026-11-12), (2026-11-23) and
(2026-12-13).** Each date is a targeted correction that preserves the accepted
decision rather than replacing it. The corrections are listed under
[Amendments](#amendments); the 2026-12-13 entry adds the bounded fixture build.

## Date

2026-11-06

## Context and problem statement

Three integration suites (`build_discovery_bdd`, `build_suite_bdd` and
`theorem_file_macro_bdd`) build temporary fixture crates that depend on a copy
of the build-support crate. Each fixture built into a private temporary target,
so every test compiled the build-support dependencies from nothing: 120 to 290
seconds a test on a contended host, 818 tests in 420 seconds with the compiler
suites running together. The estate's nested-cargo rules (NC-004, NC-005) need
those tests to run one at a time with explicit timeouts, and with private cold
builds that serial group could not finish inside the job.

## Decision drivers

- Cold nested builds are what the nested-cargo rules exist to remove, so the
  answer is to make them warm, not to exempt the tests.
- The tests read the generated `theorem_suite.rs` back from the build
  directory, so a fixture must still be able to find its own output.
- A fixture must not wait on the network, and two fixtures must not resolve a
  crate to different versions, because a different version is a different unit
  and the shared target would rebuild it.

## Decision

- All fixture crates build into `theoremc-fixture-builds`, a directory inside
  the caller's `CARGO_TARGET_DIR` or the repository's `target`. Third-party
  dependencies compile once per run, and once per `cargo clean`.
- Each fixture's package is renamed to a short unique name,
  `fx_<pid>_<sequence>_<clock>`: the process id separates concurrent processes,
  the sequence number separates fixtures within one, and the clock separates
  runs that reuse a process id. The name is short because Kani derives a file
  name from the crate name. `generated_suite_contents` reads only directories
  named after that package.
- The workspace `Cargo.lock` is copied into each fixture, and the fixture's
  `cargo` runs with `CARGO_NET_OFFLINE=true`. `CARGO_BUILD_TARGET_DIR` and
  `CARGO_BUILD_BUILD_DIR` are removed from its environment so a caller cannot
  move its artefacts or share a lock.
- The tests that start a child compiler run in the `nested-cargo-builds`
  nextest group, one at a time, with explicit timeouts. The compile-fail unit
  test that starts `rustc` itself also carries its own deadline.

## Addendum (2026-11-06): how a name is kept unique

The decision above says the clock separates runs that reuse a process id. It
does not, on its own: sixteen clock bits wrap, so a reused process id could
meet its own earlier name. A fixture therefore also takes the first suffix for
which the shared target holds no `fx_<suffix>-*` build directory, and a scan
that cannot read the build directory fails the fixture instead of calling the
name free. The clock and sequence number make a clash unlikely; the directory
check makes it impossible.

## Addendum (2026-11-12): renumbering

This record was formerly filed as ADR 011 in
`docs/adr-011-shared-warm-target-for-fixture-crates.md`. The documentation
style guide now requires a four-digit, zero-padded serial that is unique among
the ADRs, in a canonical `adrs/adr-nnnn-title-slug.md` filename. The record now
carries serial 0012, and its serial is stable from this point.

References to "ADR 011" or "ADR-011" in earlier discussions describe this
decision. They are historical context only and do not name a current record.

## Addendum (2026-11-23): atomic reservation and pinned build layout

The 2026-11-06 addendum called a name clash impossible because the allocator
refused any suffix the shared target already held build directories for. That
scan is a check, not a reservation: two processes could both scan a free name
before either had written anything, and both would take it. The guarantee is
now an atomic one.

- Each allocated suffix is reserved by creating
  `<shared-target>/fixture-reservations/fx_<suffix>` with `create_dir`. A
  `create_dir` that fails with `AlreadyExists` loses the race and the allocator
  retries with the next candidate; any other error fails the fixture with the
  operation and path. The reservation, not the scan, is the authority for
  uniqueness. Markers are left behind after a fixture is dropped: they are
  inert in the same way as stale build directories, and `cargo clean` removes
  them.
- A directory that vanishes between a listing and a read of `debug/build` is
  treated as absent rather than as an error. That race is expected in a shared
  target; every other I/O error stays fail-closed, because a scan that cannot
  run must not report a name free.
- The child `cargo` is pinned to the layout the lookup expects. A plain
  `cargo build` receives `CARGO_BUILD_BUILD_DIR` equal to its
  `CARGO_TARGET_DIR`, so an inherited or configured `build.build-dir` cannot
  move build-script output away from `<target>/debug/build`. The pin is
  deliberately limited to builds: `cargo kani` keeps its own build directory
  under `<target>/kani`, and imposing an outer one makes it fail with a bare
  "No such file or directory". `CARGO_BUILD_TARGET` is removed alongside
  `CARGO_BUILD_TARGET_DIR`, so an exported build target cannot retarget the
  build. `hermetic_cargo` rejects a relative target directory rather than
  letting it mean something different in the child's working directory.
  Inherited `RUSTFLAGS` are deliberately left in place: the fixture must
  compile with the same flags as the gate that started it.
- Removing `CARGO_BUILD_TARGET` clears the environment override only. A
  `build.target` set in an ancestor or `CARGO_HOME` `config.toml` still
  applies, and it moves build-script output below
  `<target>/<triple>/debug/build`, which the lookup does not read. Cargo offers
  no supported way to unset a configured target from the command line, so this
  remains a known limitation: a host whose Cargo configuration sets
  `build.target` cannot run the fixture suites until that configuration is
  removed or the lookup learns the target layout.
- Cleaning the shared target while builds are active is unsupported.
  `cargo clean`, or any external removal of `theoremc-fixture-builds`, can
  delete a build directory a live fixture is reading. The helpers report the
  missing operation and path when that happens, but they do not lock the target
  against it.

## Addendum (2026-12-13): bounded fixture builds

A shared warm target means a fixture build can be blocked on the target's
build-directory lock by another build, so a wait that never returns would hang
the suite rather than fail it. Nextest bounds each test, but a direct
`cargo test` run does not, so the helpers carry their own deadline.

- Every blocking fixture build waits with `RunningBuild::wait_within` under
  `FIXTURE_BUILD_BOUND`, one hour, in `tests/common/fixture_build.rs`. The
  bound covers the barrier warm-up and the measured builds alike.
- A child that overruns is killed and reaped, and the failure reports the
  deadline and the fixture identity. A spawn failure and a completed failure
  keep their own labelled shapes. No path leaves a child holding the shared
  lock after the wait returns.
- The concurrency regression treats a build-directory lock notice as evidence
  only when the child's stderr matches Cargo's full "Blocking waiting for file
  lock on build directory" text; a package-cache wait is a different lock and
  is rejected. The developer's guide records the helpers that start and hold
  these builds.

## Amendments

- **2026-11-06, unique names.** The clock and sequence number alone could
  repeat after the clock wrapped; a fixture now also takes the first suffix no
  build directory holds.
- **2026-11-12, renumbering.** This record moved from serial 011 to 0012 and
  its serial is stable from that point.
- **2026-11-23, template locks and a dedicated home.** Amended by
  [ADR 0019](adr-0019-fetch-once-then-build-fixtures-frozen.md): the decision
  to copy the workspace `Cargo.lock` into each fixture is replaced — each
  fixture seeds a committed template lock with only its root entry renamed,
  resolves from a dedicated Cargo home, and runs `--frozen`. The original
  decision text above stays as history.
- **2026-11-23, atomic reservation and pinned build layout.** Suffix uniqueness
  is now an atomic `create_dir` reservation, not only a scan; a plain build pins
  `CARGO_BUILD_BUILD_DIR` so build-script output stays where the lookup reads
  it.
- **2026-12-13, bounded fixture builds.** Every blocking fixture build carries
  `FIXTURE_BUILD_BOUND`; an overrun is killed and reaped, and the concurrency
  regression requires the full build-directory lock notice.

## Addendum (2026-11-23): fetch once, then build frozen

The decision above made fixtures warm and offline, but left their `cargo` calls
taking the caller's `$CARGO_HOME/.package-cache` lock. Offline mode does not
avoid that lock: `--offline`, `--frozen` and `CARGO_NET_OFFLINE=true` all
acquire it exclusively. Three BDD suites (`build_discovery_bdd`,
`build_suite_bdd` and `theorem_file_macro_bdd`) therefore stalled behind any
other repository's `cargo` on a shared host, and in CI each run resolved the
crates.io index again. Issue #199 records the stall.

- **A dedicated Cargo home.** Fixture builds resolve from
  `THEOREMC_FIXTURE_CARGO_HOME` when it is set, and otherwise from
  `<repository>/target/theoremc-fixture-cargo-home`, canonicalized so a
  relative configuration cannot be resolved against a fixture's own working
  directory. The value is read through an injected `mockable::Env`: the test
  binary supplies `DefaultEnv` at its composition root and each home test
  supplies a `MockEnv`, so no test mutates process state. The resolver returns
  the home once, and every fixture Cargo run and the Kani probe take that
  resolved path, so an invocation cannot resolve a different home from the one
  the build used. `make fetch` populates that home and `make test` and
  `make kani` each export its path, so the fetch and the builds agree on one
  directory. The home has its own `.package-cache`, so a fixture build never
  contends for the caller's lock, and the caller's target stays warm. This is
  the only way to satisfy the contention criterion: no Cargo flag avoids the
  lock, so the lock has to be a different file.
- **`--frozen` on every fixture build.** A build or a `cargo build -vv` in the
  fixture suites passes `--frozen`, which implies `--locked` and `--offline`.
  `cargo kani` is deliberately left without it, because the Kani driver manages
  its own Cargo invocation; those calls keep `CARGO_NET_OFFLINE=true` and the
  seeded lock, and they run in the dedicated home too.
- **Committed template locks.** Each fixture dependency graph has a template
  project under `tests/fixtures/`: a manifest, an empty `src/lib.rs` and a
  `Cargo.lock` pruned from the workspace lock. A fixture seeds its lock from
  the template with the template's root entry renamed to the generated `fx_`
  name, so `--frozen` accepts it unchanged. `make fixture-locks` regenerates
  both locks offline, and `tests/fixture_lock_contract.rs` holds every
  template's registry packages to the root lock by name, version and source
  (concordat NC-001).
- **The caller's cargo bin stays on `PATH`.** `install-kani` puts the front
  end in `$CARGO_HOME/bin`, while a fixture run replaces `CARGO_HOME` with the
  fixture home and lets Cargo find an external subcommand in that home's `bin`
  and on `PATH` only. The Makefile therefore prepends `$(CARGO_HOME)/bin` when
  `CARGO_HOME` is set, so the Kani the installer placed is the Kani the probe
  and the run find.
- **`make fetch` before anything that builds a frozen fixture.** Both
  `make test` and `make kani` depend on it. The proofs workflow runs
  `make kani` and never ran a fetch of its own, so without the dependency its
  fixture build failed with a missing-package error naming `cap-std`. The
  target runs `cargo fetch --locked` for the workspace and, with
  `CARGO_HOME=$(FIXTURE_CARGO_HOME)`, once per fixture manifest. `ci.yml` and
  `coverage-main.yml` run it where they previously ran a bare `cargo fetch`. CI
  gains a step: the fixture home is not under `~/.cargo`, so the runner's cargo
  cache does not cover it and each CI run fetches it. That cost buys the
  removal of the index update and the lock wait on every run.

Trade-offs and limits:

- A package the fetch misses now fails fast with Cargo's offline diagnostic
  instead of resolving from the network. That is the intended behaviour: the
  failure names the crate, and the fix is the missing manifest in the fetch
  list.
- The dedicated home duplicates the registry cache: the fixture graphs need
  about 300 MB on a cold host. By default it lives under `target/`, so
  `cargo clean` removes it and the next run fetches it again. That automatic
  removal holds only while the home sits inside the target being cleaned: an
  exported `THEOREMC_FIXTURE_CARGO_HOME`, or a `CARGO_TARGET_DIR` pointing
  outside the checkout, leaves the home somewhere `cargo clean` does not reach,
  and it must then be removed or refetched by hand.
- The outer `cargo nextest run` and `cargo test --doc` still use the caller's
  `$CARGO_HOME`, so `make test` itself can still wait on the caller's package
  cache at start-up. Only the nested fixture builds are isolated. Coordinating
  the outer commands is not this change's scope.

### Verification (2026-12-11)

Measured on the shared development host, which was heavily contended throughout:
`build-limits-status` recorded hundreds of crates queued for a compile slot,
and unrelated repositories were building at the same time. Wall times below are
therefore queue-inclusive, and they are evidence of behaviour rather than a
like-for-like performance comparison.

- **Lock isolation, at the call site.** With `flock -x ~/.cargo/.package-cache`
  held for 75 s, `cargo update --workspace --offline` in the caller's home
  waited on the package cache and was still waiting when a 60 s `timeout`
  killed it (exit 124). The same command in the dedicated fixture home exited 0
  immediately, with no blocking message, and left the fixture lock
  byte-identical.
- **Lock isolation, through the suites.** Each of the three test binaries was
  run directly with `THEOREMC_FIXTURE_CARGO_HOME` pointing at the populated
  dedicated home while another process held the caller's package-cache lock
  exclusively for the start of the run. All three passed with no blocking
  message at all: `build_discovery_bdd` 3/3 in 186 s, `build_suite_bdd` 5/5 in
  983 s, and `theorem_file_macro_bdd` 26/26 in 1148 s, which is its thirteen
  BDD scenarios plus its own unit tests. A held caller lock is therefore
  invisible to the fixture builds.
- **Fail fast without the fetch.** With `THEOREMC_FIXTURE_CARGO_HOME` pointing
  at a fresh empty directory, all three binaries fail in seconds rather than
  waiting: `build_discovery_bdd` exit 101 in 1 s, `build_suite_bdd` exit 101 in
  under 1 s, and `theorem_file_macro_bdd` exit 101 in 2 s, each reporting
  `no matching package named` with the `offline mode (via --frozen)` note. The
  same path is covered in-process by
  `an_unfetched_fixture_fails_fast_with_the_offline_diagnostic`.
- **Empty ambient home.** The suites were also run with `CARGO_HOME` set to a
  fresh empty temporary directory and `THEOREMC_FIXTURE_CARGO_HOME` unset; they
  passed and the ambient directory was still empty afterwards, so the fixture
  builds neither read nor wrote it.
- **Suites.** All three pass with the dedicated home and committed templates:
  `build_discovery_bdd` 3/3, `build_suite_bdd` 5/5 (including the offline
  failure) and `theorem_file_macro_bdd` 13/13, the two Kani scenarios included.
- **`make fetch`.** A cold fetch into a new home took 9 m 51 s; a warm repeat
  took 2 m 57 s. The dedicated home holds about 295 MB.

`make test` on the rebased candidate (head `02f34e2`) ran 1549 nextest cases
with 1549 passed and none skipped in 6708.9 s, after a 1494 s `--no-run` warm
build and a 711 s trybuild pass, with the workspace doctests following. The
whole target therefore takes roughly two and a half hours on this host, almost
all of it compile-admission queue rather than the tests themselves.

A before-and-after whole-target comparison is not obtainable here: the queue
dominates both sides, and the queue depth varies by an order of magnitude
between runs. What is comparable is the mechanism, and it is measured above:
with the caller's lock held, the "before" command blocks indefinitely while
every fixture build through the dedicated home completes with no message.

### Limits

- **Configuration is not inherited.** The dedicated home starts empty, so it
  does not read the caller's `~/.cargo` configuration: registry mirrors,
  `[source]` replacement, `[net]` settings, and any credentials stored there
  are absent. On a host that needs an authenticated registry, give
  `CARGO_HOME=$(FIXTURE_CARGO_HOME)` the same `config.toml`, and use
  `CARGO_NET_*` or `CARGO_REGISTRIES_*` only for settings those variables
  model. Source replacement is the exception: Cargo offers no environment
  variable for `[source.crates-io].replace-with`, so a host with a blocked
  crates.io must copy that `config.toml` into the fixture home. The fixture
  builds themselves only need the fetched crates.
- **Only the nested calls are isolated.** The outer `cargo fetch`,
  `cargo test --no-run`, `cargo nextest run` and `cargo test --doc` still use
  the caller's home, so `make test` can wait on that lock at start-up. The
  issue's literal "`make test` does not block" therefore holds for the nested
  fixture builds, which is the scope the accepted plan set; coordinating the
  outer commands remains open under DF12-109.

## Consequences

- A run on a warm target takes seconds; the first run pays for the dependencies
  once. CI measured the test step at about a quarter to a third of its old
  duration.
- The shared directory persists between runs, so stale package directories
  accumulate until `cargo clean`. They are inert: no fixture reads a name it
  did not generate.
- A fixture that needs a private target must say so in its helper and here.
