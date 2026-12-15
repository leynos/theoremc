# Architectural decision record (ADR) 0021: Reserve fixture package suffixes atomically

## Status

Accepted (2026-12-13). A fixture's package-name suffix is claimed with an
atomic directory creation under the shared target, not chosen from a scan
alone. Amends ADR-0012 and depends on the command lock of
[ADR-0020](adr-0020-serialize-and-bound-fixture-cargo-commands.md).

## Date

2026-12-13

## Context and problem statement

[ADR-0012](adr-0012-shared-warm-target-for-fixture-crates.md) gives every
fixture crate one warm target directory and keeps their artefacts apart with a
short unique package name, `fx_<pid>_<sequence>_<clock>`. The clock's low bits
can repeat after it wraps, so the allocator then asked `first_unused_suffix` to
skip a name the shared target already held build directories for. That scan is
not atomic with the name's use: two processes can scan the same target at the
same moment, both observe a candidate as free, and both take it. They then
share build directories, and a test can read another fixture's generated
`theorem_suite.rs` — one of the artefact-sharing paths issue #143 describes.

[ADR-0020](adr-0020-serialize-and-bound-fixture-cargo-commands.md) serializes
fixture *commands* behind a cross-process lock, which closes the contention
between builds. It does not close this gap, because a fixture's suffix is
chosen in `FixtureCrate::new`, before any command runs and while no lock is
held.

## Decision drivers

- The claim must be atomic across processes, because nextest gives every test
  its own process and several fixtures can be live at once.
- The warm shared target must stay; a private per-fixture target rebuilds the
  whole dependency graph and is the cost ADR-0012 removed.
- A name left by an earlier process must still be skipped without leaving
  bookkeeping behind for it.
- The guarantee must be cheap to check and hard to dismantle by accident.

## Decision

Allocation claims the suffix before it is used. `Reservations` opens (creating
if needed) `<shared-target>/fixture-reservations` through a capability-scoped
`cap_std` handle and claims `fx_<suffix>` with `create_dir`. Directory creation
fails with `AlreadyExists` for every allocator but one, so the winner holds the
name and each loser asks `first_unused_suffix` for the next candidate. The
stale-build scan still runs first, so a name an earlier process left build
output for is skipped without a marker being written. A scan that fails is
still fail-closed: it cannot report a name as free.

Markers are directories rather than files because `create_dir` gives the same
atomic signal as `create_new` while matching the build-directory shape the
marker stands for, and it needs no extra dependency. Markers are inert after a
fixture is dropped and are removed by `cargo clean` with the rest of the target.

## Consequences

- Two processes that scan the same moment can no longer take one suffix, so
  they cannot share build directories or read each other's suite.
- The guarantee no longer depends on the clock being unlikely to repeat; a
  collision is now resolved rather than made improbable.
- A stale name from an earlier process leaves no marker, because the scan
  rejects it before the claim is attempted.
- The reservation directory accumulates one empty child per allocation until
  `cargo clean`; each is a few bytes and the target is already the build
  cache's cleanup unit.

## Alternatives considered

### A cross-process lifetime lock around allocation

Rejected. One process can hold two live fixtures, so a lock held for a
fixture's lifetime would deadlock against itself; ADR-0020's command lock
already covers the part of the work that must be serialized.

### A marker file created with `create_new`

Equivalent in atomicity, but it adds a file-type distinction the build
directory does not have, and a directory reads as the artefacts it stands for.

### Rely on the clock being unlikely to collide

Rejected. That is the baseline the scan was added to strengthen, and it is the
assumption issue #143 shows can fail under load.

## Amendments

None.

## Verification notes

`tests/common/fixture_reservation.rs` carries the reservation and its
regression tests: a pre-existing marker is skipped, six allocators racing on a
barrier receive six distinct suffixes, and a stale build directory is skipped
without leaving a marker.
