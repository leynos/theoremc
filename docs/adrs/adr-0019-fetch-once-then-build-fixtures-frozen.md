# Architectural decision record (ADR) 0019: Fetch once, then build fixtures frozen

## Status

Accepted (2026-11-23). Fixture crates resolve from a dedicated Cargo home that
`make fetch` populates, seed a committed template lock, and build `--frozen`,
so a nested `cargo` never updates the crates.io index or waits on the caller's
package-cache lock.

Amends [ADR 0012](adr-0012-shared-warm-target-for-fixture-crates.md): the
fixture no longer copies the workspace `Cargo.lock`.

## Date

2026-11-23

## Context and problem statement

ADR 0012 made fixture builds warm and offline, but left their `cargo` calls
taking the caller's `$CARGO_HOME/.package-cache` lock. Offline mode does not
avoid that lock: `--offline`, `--frozen` and `CARGO_NET_OFFLINE=true` all
acquire it exclusively. Three BDD suites (`build_discovery_bdd`,
`build_suite_bdd` and `theorem_file_macro_bdd`) therefore stalled behind any
other repository's `cargo` on a shared host, and in CI each run resolved the
crates.io index again. Issue #199 records the stall.

## Decision

- **A dedicated Cargo home.** Fixture builds resolve from
  `THEOREMC_FIXTURE_CARGO_HOME` when it is set, and otherwise from
  `<repository>/target/theoremc-fixture-cargo-home`, canonicalized so a
  relative configuration cannot be resolved against a fixture's own working
  directory. It has its own `.package-cache`, so a fixture build never contends
  for the caller's lock. No Cargo flag avoids the lock, so the lock has to be a
  different file. The value is read through an injected `mockable::Env`: the
  test binaries pass `DefaultEnv` at their composition root and each home test
  passes a `MockEnv`. The home is resolved once at each boundary that owns it,
  and every fixture Cargo run and the Kani probe take that resolved path.
- **`--frozen` on every fixture build.** A build passes `--frozen`, which
  implies `--locked` and `--offline`. `cargo kani` is deliberately left without
  it, because the Kani driver manages its own Cargo invocation; those calls keep
  `CARGO_NET_OFFLINE=true` and the seeded lock.
- **Committed template locks.** Each fixture dependency graph has a template
  project under `tests/fixtures/`: a manifest, an empty `src/lib.rs` and a
  `Cargo.lock` pruned from the workspace lock. A fixture seeds its lock from
  the template with the template's root entry renamed to the generated `fx_`
  name, so `--frozen` accepts it unchanged. `make fixture-locks` regenerates
  both locks offline, and `tests/fixture_lock_contract.rs` holds every
  template's registry packages to the root lock by name, version and source
  (concordat NC-001).
- **`make fetch` before anything that builds a frozen fixture.** Both
  `make test` and `make kani` depend on it. It runs `cargo fetch --locked` for
  the workspace and, with `CARGO_HOME=$(FIXTURE_CARGO_HOME)`, once per fixture
  manifest; `make fetch` derives `FIXTURE_CARGO_HOME` from
  `THEOREMC_FIXTURE_CARGO_HOME` when the host exports it. `ci.yml` and
  `coverage-main.yml` run it where they previously ran a bare `cargo fetch`.

## Consequences

- A package the fetch misses fails fast with Cargo's offline diagnostic
  instead of resolving from the network. The failure names the crate.
- The dedicated home duplicates the registry cache: the fixture graphs need
  about 300 MB on a cold host. By default it lives under `target/`, so
  `cargo clean` removes it and the next run fetches it again; that holds only
  while the home is inside the cleaned target.
- The outer `cargo nextest run` and `cargo test --doc` still use the caller's
  `$CARGO_HOME`, so `make test` itself can still wait on the caller's package
  cache at start-up. Only the nested fixture builds are isolated.
- `install-kani` puts the front end in the caller's `$CARGO_HOME/bin`, while a
  fixture run replaces `CARGO_HOME`. The Makefile keeps `$(CARGO_HOME)/bin` and
  `$HOME/.cargo/bin` on `PATH`, so the Kani the installer placed is the Kani
  the probe and the run find.

## Related documents

- [ADR 0012](adr-0012-shared-warm-target-for-fixture-crates.md), the shared
  warm target this decision amends.
- [Developer's guide](../developers-guide.md), which documents the fetch and
  lock-maintenance steps.
