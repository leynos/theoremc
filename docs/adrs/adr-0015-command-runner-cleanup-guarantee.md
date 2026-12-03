# Architectural decision record (ADR) 0015: Command-runner cleanup guarantee

## Status

Accepted. Qualify the command runner's reaping guarantee with a bounded cleanup
grace and a distinct cleanup failure. It amends the runner contract in
[ADR-0014](adr-0014-workspace-and-package-selection.md).

Amended by ADR-0016 (2026-12-02): the runner's request type, capture policy,
and protected-input validation change; the cleanup guarantee itself is
unchanged. ADR-0016 also records the approved timeout-as-data and
child-environment changes that roadmap 4.4.2 implements.

## Date

2026-11-29.

## Decision metadata

- Deciders: theoremc maintainers
- Technical story: the hosted review of roadmap task 4.2.1 found that the
  runner could wait past its deadline after a failed signal, and that it could
  not tell a caller when a child was left unreaped.

## Context and problem statement

ADR-0014 introduced `theoremc-runner` with one deadline, bounded standard
output and error, and a promise that every child is reaped, or killed and then
reaped. The first implementation:

- waited without a bound after a successful signal;
- ignored a failed signal before a blocking wait; and
- returned an undifferentiated `Io` error when it could not clean up.

An operating system can refuse `SIGKILL` (for example with `EPERM`), and a
process in uninterruptible sleep cannot be reaped within any bound. A runner
that waits for such a child can outlive its own deadline, and one that hides
the failure tells the caller that a result is trustworthy when a process may
still be running.

## Decision drivers

- A run must return within a stated bound even when cleanup misbehaves.
- A caller must be able to distinguish a cleanup failure from an ordinary I/O
  failure.
- The contract must be honest about what the operating system can refuse.
- Failure injection for kernel-level signal and wait failures belongs to the
  process-boundary work in roadmap task 4.4.1.

## Options considered

### Option A: keep the unconditional reaping promise

Rejected. It cannot hold when the operating system refuses a signal or a reap,
so it would be a promise the implementation cannot keep.

### Option B: wait indefinitely after signalling

Rejected. It lets a pathological child defeat the run's deadline.

### Option C: bounded cleanup with a distinct cleanup failure

Accepted. Signal the child, wait at most a short cleanup grace, observe an
already-exited child with `try_wait`, and report a distinct
`CommandError::Cleanup` when termination or reaping fails.

## Decision outcome / proposed direction

1. A run keeps one deadline. After the child exits, the readers share a
   two-second pipe grace.
2. On overflow or deadline, the runner signals the child and waits at most
   500 milliseconds for it to exit. A refused signal is observed with
   `try_wait`; no path performs an unbounded wait.
3. A failure to terminate or reap produces `CommandError::Cleanup`, whose
   message names termination or reaping and whose source is the operating
   system error. It is distinct from `CommandError::Io`, which covers other
   process-management failures.
4. The guarantee is: every child is reaped, or killed and then reaped, or a
   cleanup failure is reported. The runner never returns a result while hiding
   that a child may still be running.
5. The combined bound is the deadline plus the pipe grace plus one second.
   The 500-millisecond cleanup grace is taken from that one-second allowance,
   leaving at least 500 milliseconds for scheduling and reaping.
6. `theoremc-runner` is the only place that implements this policy; the
   `cargo metadata` adapter maps `Cleanup` to `cargo.unavailable`.

## Consequences

- Callers must handle `CommandError::Cleanup`, which is part of the
  non-exhaustive error enum, so existing matches already require a wildcard.
- ADR-0014's "guaranteed reaping" wording is qualified by this decision.
- The signal and wait syscalls remain uninjectable in this slice. The
  reporting decision is unit-tested, and an already-exited child is reaped in a
  failure-path test. Roadmap task 4.4.1 owns the seam for injecting syscall
  failures and process-tree ownership.
- A child that ignores `SIGKILL` or cannot be reaped within 500 milliseconds
  is reported, not silently abandoned.

## References

- [ADR-0014](adr-0014-workspace-and-package-selection.md)
- [CLI design §12.1](../cargo-theorem-cli-design.md#121-provider-interface)
- [`std::process::Child::kill`](https://doc.rust-lang.org/std/process/struct.Child.html#method.kill)
- [`wait-timeout` 0.2.1](https://docs.rs/wait-timeout/0.2.1/wait_timeout/)
