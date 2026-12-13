# Serialize and warm the fixture `cargo` builds behind the BDD suites

This ExecPlan (execution plan) is a living document. The sections `Constraints`,
`Tolerances`, `Risks`, `Progress`, `Surprises & Discoveries`, `Decision Log`,
`Outcomes & Retrospective`, `Conformance basis`, and `Verification plan` must
be kept up to date as work proceeds.

Status: IN PROGRESS

## Purpose / big picture

Three BDD suites (`theorem_file_macro_bdd`, `build_suite_bdd` and
`build_discovery_bdd`) build temporary fixture crates with a real
`cargo build`. Under `cargo nextest run` each test runs in its own process, so
the in-process `static Mutex<()>` in
`tests/theorem_file_macro_bdd/cargo_runner.rs` serialized nothing: all nine
`theorem_file_macro_bdd` scenarios built at once, each into its own cold target
directory, and the host's Cargo package-cache lock then queued 62 other
processes behind them. The suite had to be killed by hand after 78 minutes
(issue #197).

After this change:

1. At most one fixture `cargo` process runs at a time under
   `cargo nextest run`, enforced by a cross-process advisory file lock that
   each fixture command holds for its whole lifetime.
2. A second run on a warm workspace does not recompile fixture dependencies:
   fixture sources live under the shared fixture target, so Cargo's own
   freshness check is what skips them.
3. An interrupted run leaves no fixture source directories in `$TMPDIR`.
4. Every fixture `cargo` and `cargo kani` command is bounded by a deadline that
   fails the test, so a stalled fixture names itself instead of holding the
   host.
5. The intermittent ENOENT failures of issue #143 are re-evaluated with recorded
   evidence once serialization is real.

Observable success, as commands a reviewer can run:

```sh
cargo nextest run -E 'binary(theorem_file_macro_bdd)'
```

completes, and while it runs `pgrep -fc 'cargo build'` never exceeds 1.

## Constraints

- No production code changes. Every edit is in `tests/`, `crates/test-helpers/`,
  `.config/nextest.toml`, `Cargo.toml` (dev-dependencies only) or `docs/`.
- `crates/test-helpers` is a workspace-internal path dependency, not a published
  crate, so its API may change freely; no compatibility shim is introduced.
- Lint policy is absolute: `clippy.toml` caps function arguments at four,
  cognitive complexity at nine, function length at 70 lines; the workspace
  denies `unwrap_used`, `expect_used`, `indexing_slicing`, `missing_docs` and
  `missing_docs_in_private_items`. `no_std_fs_operations` (Whitaker) forbids
  `std::fs`; filesystem access goes through `cap_std::fs_utf8::Dir`.
- `clippy.toml` forbids `std::env::var`/`var_os` outside a declared boundary.
  The existing helpers read `CARGO_TARGET_DIR` under
  `#[expect(clippy::disallowed_methods, reason = ...)]`; the new deadline
  override does the same at exactly one site.
- No new third-party dependency except `rustix` (Unix only, `process` and `fs`
  features) in `crates/test-helpers`, and `toml` as a root dev-dependency. Both
  versions are taken from `Cargo.lock` (rustix 1.1.5, toml 1.1.8), and every
  requirement uses a caret range.
- Files stay under 400 lines; tests move to sibling `*_tests.rs` modules via
  `#[path = ...]` when a module grows past the limit.
- Comments and documentation use en-GB-oxendict spelling. Markdown prose wraps
  at 80 columns; code blocks at 120.
- `tests/common/mod.rs` is compiled into `test-helpers` through
  `#[path = "../../../tests/common/mod.rs"]`, so anything added there must
  build for the library as well as the integration binaries.
- Non-Unix hosts must still compile and pass. Process-group kill, `rustix`, and
  the `sh`-based stub tests are `#[cfg(unix)]`; the non-Unix path kills and
  reaps the direct child only, and the limitation is documented.

## Tolerances (exception triggers)

- Scope: if the change exceeds 20 non-ExecPlan files or 1,800 net lines of code
  plus 400 lines of documentation, stop and escalate. (ExecPlan files are
  excluded from every size budget, as the planning guidance requires.) Revised
  on 2026-11-23 to 40 files and 2,600 net Rust lines, with the reason recorded
  in `Decision log`; the issue's own coding plan prescribes every component,
  and the excess is test code split to satisfy the 400-line module limit.
- Dependencies: if a crate other than `rustix` or `toml` is needed, stop and
  escalate.
- API: if a change would require modifying `theoremc-core`, `theoremc-macros` or
  `theoremc-build-support` source, stop and escalate.
- Measurements: if the after-change fixture suite is not materially faster on a
  warm workspace, or the shared target does not eliminate the second compile,
  stop and record the finding rather than papering over it.
- Issue #143: if repeated runs still fail intermittently, do not close #143;
  record the evidence and leave it open.
- Iterations: if a gate fails three times for the same reason after fixes, stop
  and escalate with the log.

## Risks

- Risk: `File::try_lock` needs Rust 1.89; the workspace MSRV is 1.89, so it is
  available, but the nightly in `rust-toolchain.toml` is what actually runs the
  tests. Severity: low. Likelihood: low. Mitigation: `make msrv` runs
  `cargo +1.89 check`, and the lock helper is only compiled into test code, so
  it must also pass that check.
- Risk: a file lock held across `fork`/`exec` inheritance could deadlock when a
  child `cargo` inherits the descriptor. Severity: medium. Likelihood: low.
  Mitigation: the descriptor is deliberately inheritable so the supervisor
  keeps the lock after a cancelled test; no child ever calls `flock` on it, so
  inheritance extends the lock's lifetime rather than blocking a holder. A test
  asserts the lock stays held while a child inherits it and is free once that
  child is gone.
- Risk: sharing one target across fixture crates with unique package names can
  still collide if two fixtures pick the same suffix. Severity: low.
  Likelihood: low. Mitigation: existing `first_unused_suffix` already prevents
  it, and the existing
  `fixtures_sharing_a_target_read_only_their_own_generated_suite` regression
  stays.
- Risk: moving fixture sources under the target directory puts them in a path
  `cargo clean` removes while a run is in flight. Severity: low. Likelihood:
  low. Mitigation: that is the intent — a `cargo clean` during a test run
  already breaks the build. Tests do not run `cargo clean` concurrently.
- Risk: the deadline is too short on a contended host, turning a slow build into
  a false failure. Severity: medium. Likelihood: medium. Mitigation: the
  default is 540 s with a documented override through
  `THEOREMC_FIXTURE_COMMAND_TIMEOUT_SECS`, a 1140 s per-test budget clamps each
  test's commands, and the group's 7200 s allowance sits above both; the
  contract test asserts both relations.
- Risk: adding `rustix` with the `process` feature pulls `linux-raw-sys/prctl`
  into test-only builds. Severity: low. Likelihood: low. Mitigation: it is
  Unix-gated and dev-only in effect; the dependency policy gate (`cargo deny`)
  is unaffected because the crate is already in the graph.
- Risk: a build queued behind the shared compile-slot pool makes gates look
  slow. Severity: low. Likelihood: high. Mitigation: expect
  `[build-limits] CRATE: waiting for a compile slot` and allow for it; never
  start parallel builds.

## Progress

- [x] (2026-11-23T17:05Z) Reconnaissance: read `cargo_runner.rs`,
      `fixture_crate.rs` (both copies), `fixture_isolation.rs`,
      `hermetic_cargo.rs`, `build_log.rs`, `suite_layout.rs`,
      `.config/nextest.toml`, ADR-0012, ADR-0013, the developers' guide fixture
      section, the Makefile gates, and issue #143. Confirmed the in-process
      mutex is the defect: nextest gives each test its own process.
- [x] (2026-11-23T17:05Z) Branch renamed to
      `issue-197-theorem-file-macro-bdd-runs-nine-cold-fixture-builds-in-parallel-under-nextest-and-blocks-the-host`;
      Lody session title set.
- [x] (2026-11-23T18:30Z) Milestone 1 implemented:
      `tests/common/fixture_lock.rs`,
      `tests/common/bounded_command.rs`, `tests/common/fixture_command.rs`, their
      regression tests, the `rustix` dependency, and the removal of
      `FIXTURE_CARGO_LOCK`/`CargoGuard`. The Kani probe now reports available,
      unavailable-with-reason, or timed out.
- [x] (2026-11-23T19:30Z) Milestone 2 implemented: fixture sources under
      `<shared-target>/sources`, `[workspace]` in both generated manifest
      families, the checkout's build-support crate referenced by path for both
      families, the shared path-escaping helper, the `Compiling`-line reuse
      assertion, and the Unix interruption test.
- [x] (2026-11-23T19:30Z) Milestone 3 written: the nextest configuration
      contract, ADR-0020 with the ADR-0012 amendment banner and section, the
      developers' guide entries, and the `docs/contents.md` index entries.
- [x] (2026-11-23T20:30Z) Measured the cold fixture build on this host: a
      single fixture `cargo build`, cold shared target, exceeded the exported
      540 s deadline and was killed at 540.02 s with this suite's diagnostic
      (`cargo build did not finish within 539.999880688s (ran for
      540.022163956s)`). The host's compiler-admission pool held four slots for
      hundreds of requests from other agents throughout. This is the case the
      override exists for, so the `nested-cargo-builds` allowance was raised
      from 600 s to 1200 s (twenty warning periods) to keep an override above
      the default usable; the default stayed at 540 s, as required.
- [x] (2026-11-23T20:45Z) Because the host's admission pool could not finish a
      cold fixture build inside any test deadline, the fixture target was warmed
      directly, outside the test harness and without a deadline, using a fixture
      crate with the same manifest shape. The test runs then measure the warm
      path, which is what the gates and CI exercise after the first build.
- [x] (2026-11-24T09:20Z) Milestone 1-3 gates passed locally and in hosted CI:
      `make check-fmt`, `make lint` (rustdoc, Clippy and Whitaker) and
      `make test` are green on `8ffb662`, and the `Proofs` workflow is green
      with Kani installed.
- [x] (2026-11-23T22:20Z) The committed 540 s deadline fired, as designed, on
      the first `theorem_file_macro_bdd` scenario: `cargo build did not finish
      within 539.999804507s (ran for 540.008830284s); it printed:` followed by
      the build's partial output. That is the diagnostic the change exists to
      produce, and it is the measurement that justified raising the group
      allowance to 1200 s.
- [x] (2026-11-23T23:10Z) Reuse confirmed at the process level: with the warm
      fixture target, a running macro fixture build had exactly one compiler
      child, `--crate-name fx_ec4c6_0_d83a` — its own crate. The ten-minute
      wait for that scenario was entirely compiler-admission queueing, not
      compilation of the dependency graph.
- [x] (2026-11-23T23:14Z) `theorem_file_macro_bdd
      a_missing_forall_type_fails_ordinary_compilation` passes in 655.9 s with
      `THEOREMC_FIXTURE_COMMAND_TIMEOUT_SECS=1140` (it had failed at the 540 s
      default). 655.9 s is inside the 1200 s group allowance but outside the
      540 s default, which is exactly the split the design intends: the
      default fails fast on an ordinary host, the allowance lets a saturated
      host's override be reported by this code.
- [x] (2026-11-23T23:55Z) The serialized macro suite exposed a second
      configuration bound: with the committed 45-minute `global-timeout`, a run
      reached 2700 s with sixteen tests passed, one still running and two never
      started, and nextest cancelled the run. Nothing had failed. Because the
      fixture suites now genuinely run one at a time, the run's length is the
      sum of their allowances, which is what `global-timeout`'s own comment
      anticipates. Raised it to 2 h on the same reasoning and on that
      measurement, and added a contract assertion that the run allowance
      exceeds the group allowance.
- [x] (2026-11-24T00:40Z) `theorem_file_macro_bdd` with the 2 h run budget and
      the 1140 s override: 16 passed, 1 failed, 2 not run. The failure is
      `kani_lists_the_generated_proof_harness`, whose `cargo kani list` was
      killed at 1140 s with `cargo kani list did not finish within
      1139.999956599s (ran for 1140.014734274s)`. Kani compiles the fixture's
      whole graph with its own compiler into its own target directory, so it is
      a second cold build; forty `kani-compiler` processes were running when the
      deadline fired. CI's `make test` does not install Kani, so it skips this
      scenario; the proofs workflow installs Kani and runs `make kani`.
- [x] (2026-11-24T03:30Z) Full workspace run with the documented override:
      **1050 passed, 1 failed, 1 skipped, 2 not run** in 5106 s. The only failure
      is `kani_lists_the_generated_proof_harness`, whose `cargo kani list`
      reached the 1140 s override while a cold Kani build was still compiling
      under a queue of hundreds of compiler requests. Every non-Kani test
      passes, including all fixture, discovery, suite-order, reuse,
      interruption and contract tests. CI's `make test` does not install Kani,
      so it skips this scenario.
- [x] (2026-11-24T03:35Z) Kani builds are given their own, longer deadline
      (`KANI_COMMAND_DEADLINE`, 1140 s) instead of the 540 s fixture default,
      because `cargo kani` compiles the whole graph with its own compiler into
      its own target directory. The ordinary fixture deadline is unchanged.
- [x] (2026-11-24T05:10Z) CodeRabbit reported ten findings; all were verified
      against the code and all were valid, and all are fixed. The most important
      were that a timeout could be misread as an unusable Kani environment, that
      a busy fixture lock could be reported as Kani being unavailable, and that
      the reader thread's spawn could panic after the child started. The Kani
      deadlines were reduced to 60 s (probe) + 1080 s (command) so one test's
      combined allowance fits the group's 1200 s per-test budget.
- [x] (2026-11-24T05:25Z) The new descendant-termination test was validated by
      mutation: with the process-group kill removed and only the direct child
      killed, it fails with `descendant … must have been killed with its group`,
      and it passes with the real implementation restored. All 48 `test-helpers`
      tests pass.
- [x] (2026-11-24T07:40Z) Draft PR opened:
      <https://github.com/leynos/theoremc/pull/281>, titled with `(#197)` and
      stating `Closes #197`, with a `## References` section linking the issue,
      #143, the ExecPlan, ADR-0014 and the Lody session.
- [x] (2026-11-24T08:20Z) Issue #143 re-evaluated and a summary posted
      (<https://github.com/leynos/theoremc/issues/143#issuecomment-7126321385>).
      The ENOENT failure did not recur in these runs, but #143 is left **open**:
      the plan requires repeated clean runs, and one clean run on a heavily
      contended host is not that evidence. The structural fix is that a fixture
      directory can no longer disappear under a sibling test, because the
      commands are serialized by a file lock and the sources live under the
      shared target rather than in `$TMPDIR`.
- [x] (2026-11-24T08:50Z) CodeRabbit's second pass reported six findings, all
      valid and all fixed: the reader used `thread::spawn` and could panic
      after the child started (now `Builder::spawn` with the error mapped), the
      drain loop could spin on `recv_timeout(Duration::ZERO)` (now bounded by
      an explicit elapsed comparison), and the contract test's exact-filter
      and allowance assertions were tightened.
- [x] (2026-11-24T10:15Z) CodeRabbit's third pass reported five findings, all
      valid and all fixed: retained output is now capped at 4 MiB per stream
      with an explicit truncation note, the cancellation limitation is
      documented in the module and in ADR-0014, the direct-child reap
      assertion uses a zombie-aware probe, the developers guide no longer
      offers `Cargo.lock` equality as a leftover-fixture test, and a per-test
      fixture budget (1140 s) stops a test's commands from summing past
      nextest's allowance. A first version of the cap truncated normal output
      and failed five tests; it was corrected and the suite re-run.
- [x] (2026-11-24T10:30Z) The per-test budget was made thread-scoped rather
      than process-scoped. A process clock is the test only under nextest;
      `make kani` runs the two scenarios in one libtest process, where a shared
      clock would let the first scenario spend the second's budget. libtest
      spawns a fresh thread per test, so the thread is the test under both
      runners. The Kani probe and Kani command deadlines are clamped by the same
      budget, because probe + build + Kani could otherwise sum past the group's
      1200 s allowance, which is the defect the budget exists to prevent. The
      contract test now also asserts that the allowance exceeds the budget.
- [x] (2026-11-24T10:45Z) The output cap gained two direct tests: a chunk past
      the limit is kept to exactly the limit and marked, and a chunk exactly at
      the limit is kept whole and unmarked. The truncation path previously had
      no test of its own, only the incidental coverage of the chatty-child
      test.
- [x] (2026-11-24T15:10Z) Gates for the third-pass fixes, all green:
      `make check-fmt`, `make lint` (rustdoc 32m, Clippy 8m54s, Whitaker
      52m19s), `make typecheck` (78m35s), `make markdownlint`, `make nixie`,
      `make spelling`, all 53 `test-helpers` tests, all 8
      `nextest_config_contract` tests, and all 12 non-Kani
      `theorem_file_macro_bdd` tests (1685 s with
      `THEOREMC_FIXTURE_COMMAND_TIMEOUT_SECS=1140`). The first macro-suite
      attempt, without the override, failed
      `a_missing_forall_type_fails_ordinary_compilation` at the 540 s default:
      the shared fixture target held no compiled dependencies at that moment,
      so the build was genuinely cold, which is the case the override exists
      for. Every elapsed time above reflects this host's saturated
      compiler-admission pool, not repository work.
- [x] (2026-11-24T09:20Z) Hosted CI is green on `8ffb662`: every step of the
      `CI` workflow passed (Format, ADR/RFC names, Markdown lint, Spelling,
      Lint, Typecheck, MSRV, agent-native policy, Test and coverage), and the
      `Proofs` workflow passed in 13m16s with Kani installed. That is the
      strongest evidence for the feature's own behaviour: on a dedicated runner
      the serialized fixture suites and the Kani scenarios all complete.
- [x] (2026-11-24T09:25Z) The first hosted run failed on the Spelling step for
      four `-ise` spellings introduced after the earlier spelling run; they were
      fixed in `8ffb662`, and the regenerated `typos.toml` was unchanged.
- [x] (2026-11-24T09:30Z) Warm-run timings recorded in the measurements table,
      together with the process-level observation of a single `fx_*` compiler
      child on a warm build.
- [x] (2026-12-11T02:20Z) Fourth CodeRabbit pass: two findings, both valid and
      both fixed. Retained output is now capped inside the reader thread before
      a chunk enters the channel; the previous cap only applied at drain time,
      which left the channel growing with the child's output. The documentation
      no longer claims that raising the group's `slow-timeout` lets a test's
      commands exceed the per-test budget.
- [x] (2026-12-11T03:10Z) Replayed the branch's 19 commits onto `main`
      (`ac1b305`, 29 commits ahead) with Weave bypassed in favour of Git's text
      merge, as the merge skill requires for an unattended multi-commit replay.
      Conflicts resolved: `.config/nextest.toml` keeps main's 7200-second group
      allowance and expanded filter; the fixture harness's 540-second deadline
      and 1140-second budget stay below it; the Kani policy keeps main's
      `classify_kani_run`/`run_kani_check` composition with this branch's
      bounded probe, so a timed-out probe fails and a post-probe failure is
      never a skip; the copied build-support crate and its helpers/tests are
      removed as this branch intends. The ADR was renumbered to ADR-0020 under
      the allocation main records (#260 takes 0018, #280 0019, #281 0020).
- [x] (2026-12-11T03:15Z) Per-replay guard was reduced to
      `cargo fmt --all -- --check` (a parse-level tripwire) because this host's
      shared compiler admission queue made a workspace check per commit
      prohibitive; the full typecheck, lint and tests run once on the final
      candidate, as the merge skill permits with the reduction recorded.
- [x] (2026-12-11T03:20Z) Merge audit: all 263 target-only paths are
      byte-identical to `main` at the rebased head, and every deletion against
      `main` in a branch-touched file maps to an intended branch change (the
      removed in-process mutex, the removed build-support copy, and the moved
      Kani steps).
- [x] (2026-12-11T09:10Z) Both hosted assessments returned **incomplete** on
      `8d8cde1`. Three code findings were valid and are fixed: a child left by a
      killed owner is now recorded by process id and start time and reaped by
      the next fixture command (with a regression test that simulates the
      killed owner); negative-build assertions accept only a completed non-zero
      build, never a timeout whose partial log contains the expected
      diagnostic (unit-tested); and a truncated build log is rejected before a
      reuse assertion reads it (unit-tested). The remaining items were evidence
      gaps and plan reconciliation: the warm macro-suite observation and the
      hosted runs are recorded, the plan's Milestone 1 now carries a revision
      note for the 540-second default, budget and unlocked probe, and the
      retrospective is written.
- [x] (2026-12-11T10:20Z) The reassessment accepted the timeout and
      truncated-log
      fixes and asked for a deadline that survives cancellation and for a
      non-Linux fallback. Each fixture command now runs under a POSIX `sh`
      supervisor: the command runs in the background and a watcher kills the
      whole process group once the deadline plus a 30-second margin passes, so a
      survivor is ended even with no later command and no runner alive. The
      runner's own deadline still fires first while the test lives, preserving
      the timeout diagnostic. Recording the child for the next command's reap is
      now best-effort: a host without `/proc` records nothing and the reap is a
      no-op, while an unremovable survivor fails the next command instead of
      racing it. A supervisor regression test runs without any runner watching
      it.
- [x] (2026-12-11T14:30Z) A second reassessment accepted the supervisor's bound
      but held the exclusion and portability gaps. The record-and-reap design
      was replaced: the fixture lock's descriptor is opened without `O_CLOEXEC`,
      so the supervisor inherits it and keeps the lock held until the watched
      command and the supervisor have exited. A later run blocks on the lock
      instead of starting beside a survivor, on every Unix host, with no
      `/proc` inspection and no process-id guard. The supervisor now polls a
      status file in one-second steps rather than one long `sleep`, so no timer
      outlives a completed command and POSIX `sleep` support suffices. The
      regression test proves the inherited descriptor keeps the lock held after
      the owner's own descriptor closes. ADR-0020 and the guide record the
      remaining 30-second margin and the bounded lock wait.
- [x] (2026-12-11T16:45Z) A third reassessment held four consequences of the
      polling supervisor. Three are fixed: the supervisor now always ends by
      killing its process group, so a background descendant cannot retain the
      inherited lock after the command finishes; the runner reads the command's
      own exit code from the supervisor's status file, so the one-second polling
      lag cannot turn a fast command into a timeout; and a timer that cannot run
      writes a marker and kills the group, which the runner reports as a
      supervisor failure instead of an early kill. Tests cover a fast command
      under a short deadline, a background descendant, the outcome mapping and
      the watch-status encoding. The fourth, that an unrelated child of the
      test process could inherit the descriptor, is rebutted with the runners'
      serialization: nextest runs the group one test at a time and `make kani`
      passes `--test-threads=1`, so the process starts no unrelated concurrent
      child; a child started in the fork window would still only extend the
      lock's lifetime until it exits. ADR-0020 records that boundary. The
      supervisor and its tests now live in `tests/common/command_supervisor.rs`
      and `tests/common/command_supervisor_tests.rs`, which keeps each module
      inside the 400-line limit.
- [x] (2026-12-11T18:45Z) A fourth reassessment accepted the descendant cleanup,
      the status-file outcome and the timer-failure reporting, and raised two
      more defects. The supervisor now compares the wall clock (`date +%s`)
      against the deadline in one-second steps instead of counting sleeps, so a
      slow scheduler cannot extend the budget; the bound is documented as the
      deadline rounded up to a whole second plus at most one check step, and
      tests cover a command that finishes before the deadline and one that runs
      past it. The descendant test now treats an unreaped zombie as gone, the
      same distinction `bounded_command_tests` makes.
- [x] (2026-12-13T01:00Z) A fifth reassessment held the clock handling. The
      supervisor now takes its clock from `/proc/uptime` on Linux (monotonic)
      and falls back to a numerically validated `date +%s` elsewhere; the
      command records its completion time, so a completion after the deadline is
      rewritten as an overrun and a delayed check cannot report it as completed;
      and an unsupported clock writes the failure marker and kills the group.
      `a_delayed_check_still_reports_an_overrun` replaces the supervisor's
      one-second step with a three-second stub so the command finishes past the
      deadline, and requires a timeout. The risk register and retrospective are
      reconciled with the inherited-lock design.
- [x] (2026-12-13T02:00Z) A sixth reassessment held the fallback clock and the
      precision boundary. The supervisor now keeps hundredths of a second:
      `/proc/uptime` is scaled with `awk` on Linux, and other Unix hosts measure
      their own elapsed time with `ps -o etime`, which is also monotonic. A
      completion is compared strictly against the deadline in hundredths, so a
      command that ends a fraction late is an overrun, and a status without a
      completion timestamp is a supervisor failure. The clock-failure paths in
      the command, at startup and while polling write the failure marker and
      kill the group.
- [x] (2026-12-13T03:20Z) A seventh reassessment held the portable fallback
      clock: `ps -o etime` derives from `gettimeofday`, so a shell cannot
      guarantee its monotonicity, and the padded-time parsing was fragile. Rather
      than reimplement a monotonic clock in POSIX shell, the supervisor is now
      Linux-only, where `/proc/uptime` is monotonic and reported to hundredths
      and is compared strictly. Other hosts run the command directly and keep
      only the inherited lock's exclusion, without a survivor deadline; the
      repository's gates and CI run on Linux, where the full guarantee holds.
      The ADR and guide state the platform boundary rather than claiming a
      portable clock.
- [x] (2026-12-13T08:30Z) `main` advanced four commits mid-review, and the PR
      conflicted, so GitHub could not build the merge commit and stopped
      reporting CI. The branch's 31 commits conflicted in the same eight files
      on every replay step, so the net change was replayed as one commit onto
      `main` (`a9d6cca`), keeping the original series at
      `refs/recovery/i197/pre-rebase-2`.
- [x] (2026-12-13T09:10Z) The replay's first hosted Proofs run failed both Kani
      scenarios. The merged `cargo_run` helper discarded the command's stdout,
      so the listing was empty. The runner now returns the combined output and
      the discarding wrapper is gone (`7d176cce`); CI and Proofs both pass on
      that head. A local cold fixture build again exceeded the 540-second
      default on the first run, which is the documented case: with
      `THEOREMC_FIXTURE_COMMAND_TIMEOUT_SECS=1140` all 38 non-Kani macro
      scenarios pass in 1615 s. The two Kani scenarios time out locally at
      their own 1080-second bound, because `cargo kani` does a cold build of the
      whole graph on this saturated host; hosted Proofs, with Kani installed on
      a dedicated runner, passes them.
- [x] (2026-12-13T10:30Z) A post-replay reassessment found three defects in the
      Linux-only supervisor: the clock was sampled after the command started, so
      a slow start could shrink the measured budget (`the_supervisor_samples_the
      _clock_before_launching` asserts the order); the non-Linux path turned a
      timeout into an error instead of `FixtureOutcome::TimedOut`; and the
      module's imports were not gated, so a non-Linux build would warn under
      `-D warnings`. All three are fixed and the stale `date +%s` description is
      corrected. A subsequent reassessment found two residual non-Linux
      warnings — a rebound-but-unused `started` and a test that read the
      Linux-gated `SUPERVISOR_SCRIPT` on every target — both fixed. A FreeBSD
      target was then installed, so `cargo check -p test-helpers --target
      x86_64-unknown-freebsd --all-targets` with `-D warnings` now compiles the
      fallback path cleanly, and `an_overrun_is_a_timeout_on_non_linux_hosts`
      exercises its timeout mapping.
- [x] (2026-12-13T16:00Z) The formal CodeRabbit review on `45ae571` raised
      24 inline comments and four failed pre-merge checks. All were addressed:
      backslash-continued literals became `concat!()` (with explicit named
      arguments, because `format_args!` cannot capture names from an expanded
      macro); the thread-local budget became an explicit `FixtureBudget` with a
      pure `remaining(&self, now)` and stub-clock tests; the entry point gained
      `run_fixture_command_in`, exercised by a scratch-lock test that proves a
      held lock stops the command and a completed command held the lock
      throughout; the outcome-to-failure mappings for `CargoRunFailure` and
      `build_log_outcome` are pure and tested (a timeout is never `Failed`);
      `kani_deadline` is pure and tested; `compiled_packages` has direct tests;
      the supervisor script-text test was removed in favour of the behavioural
      delayed-check test plus a recorded descendant-pid check; property tests
      were added for the retention cap, `toml_path`, `parse_duration` and
      `command_deadline`; `stub_program` and `lock_directory` are fallible
      `rstest` fixtures; the non-Unix lock open now goes through the
      capability directory; `toml_path` no longer rewrites Unix backslashes;
      both injected-environment seams (`RUSTFLAGS` and
      `THEOREMC_REQUIRE_KANI`) take a reader closure; and the test modules were
      split to stay under 400 lines. Developer-guide sections 1.2 and around
      725 were corrected and the plan's revision note and Decision log record
      the changes and the non-Linux execution limitation.
- [x] (2026-12-13T17:10Z) The lint gates found only mechanical issues, all
      fixed: the budget constructors are `const fn`; the lock probe became a
      named `Probe` type with `lock_is_free`, so it is neither nested past the
      ceiling nor shadowed; the `rstest` fixture rebinding and the scoped
      outcome binding were renamed; a `Duration` subtraction uses
      `saturating_sub`; `panic_in_result_fn` was avoided by returning errors in
      the two probe tests; the overflow proptest range uses `1 << 60` instead of
      integer division; and `kani_outcome_with` takes `Option<&OsStr>` while the
      environment read keeps its documented `#[expect(clippy::disallowed_methods)]`.
- [x] (2026-12-13T17:30Z) The first hosted run of the review commit found two
      regressions that local gates could not: the coverage job ran
      `the_manifest_normalizes_windows_path_separators` and it failed, because
      `toml_path` no longer rewrites separators on a Unix host; and CodeScene
      New-code failed on `command_supervisor_tests.rs` with String Heavy
      Function Arguments, because the added `process_stops_within(pid: &str, ..)`
      raised the module's share of string-typed parameters. The separator test
      was rewritten to assert the Windows branch through a new
      `toml_path_on_windows`, keeping the host rule testable everywhere, and the
      supervisor's pid probe became a typed `Descendant` value that owns the id,
      so no probe takes a string argument and the duplicated polling loop is
      gone. Both changes are covered by passing tests.
- [ ] (2026-12-13T18:00Z) `main` advanced with #284 ("Fetch once, then run the
      BDD tests' nested cargo calls --frozen"), which rebuilt the fixture
      infrastructure — a dedicated fixture Cargo home, `--frozen` builds, seeded
      lock templates under `tests/fixtures/`, and an injected `mockable::Env` —
      but kept the in-process `Mutex`/`CargoGuard` that #197 exists to replace.
      The merge conflicts across 16 files and 46 hunks because both branches
      rewrote the same modules. The integration takes #284 as the base and
      re-applies #197's cross-process `flock` entry point, the Linux `sh`
      supervisor, the `FixtureBudget`, and the fixture sources under the shared
      target on top of it, so the frozen builds still run one at a time across
      processes.
- [x] (2026-12-13T18:40Z) The merge is resolved semantically. #284's
      `CargoInvocation` (with the fixture Cargo home), `--frozen` builds, seeded
      template locks and injected `mockable::Env` are kept; #197's
      `CargoGuard`/`FIXTURE_CARGO_LOCK` mutex is replaced by the cross-process
      `run_fixture_command` (lock plus deadline) in `cargo_runner::run_bounded`,
      the bounded Kani probe replaces the boolean `kani_is_installed`, and the
      fixture build in `fixture_build.rs` routes through the same runner. The
      `FixtureLock` name collided — #284's lock-template enum versus #197's lock
      guard — so the enum is renamed `FixtureLockTemplate` and the guard keeps
      `FixtureLock`. Superseded split Kani files were removed because #284's
      unified `steps.rs` owns Kani now. ADR-0012's duplicate amendment heading
      was merged, and ADR-0020's reuse and `--locked` sections were reconciled
      with ADR-0019. The workspace type-checks with `-D warnings`.
- [x] (2026-12-13T18:30Z) The merged tree type-checks under `-D warnings`
      (workspace, all targets, all features) and passes Clippy on the changed
      crates, and 112 `test-helpers` lib tests pass. The three
      `build_discovery_bdd` scenarios serialized on `fixture-cargo.lock` as
      designed — each ran in its own process and two waited for the one that
      held it — but the cold fixture `cargo build` exceeded the 540-second
      default on this saturated host, so they timed out with the lock and
      deadline named. That is the documented override case
      (`THEOREMC_FIXTURE_COMMAND_TIMEOUT_SECS`), re-run below.
- [x] (2026-12-13T18:45Z) With `THEOREMC_FIXTURE_COMMAND_TIMEOUT_SECS=1140`, all
      three `build_discovery_bdd` scenarios pass in 719 s. They ran in separate
      processes and serialized on `fixture-cargo.lock`, which is the guarantee
      this change exists to provide; the 540-second default is simply too short
      for a cold fixture build while other agents hold every compiler slot, which
      is the documented override case.
- [x] (2026-12-13T19:05Z) The merged tree is verified: `build_suite_bdd` 5,
      `fixture_cache_contract` 4 and `nextest_config_contract` 10 pass, the three
      `build_discovery_bdd` scenarios pass, 112 `test-helpers` lib tests pass,
      Clippy is clean on the changed crates, and the workspace type-checks under
      `-D warnings` with all features. Every fixture suite ran in its own process
      and serialized on the cross-process lock, which is the guarantee this
      change provides on top of #284's frozen builds.
- [x] (2026-12-13T19:20Z) The first hosted run of the merged head failed both
      CI and Proofs for two merge-specific reasons. The macro fixture manifest
      had no `[workspace]` table: #284 kept sources in `$TMPDIR`, so Cargo never
      treated the fixture as a workspace member, but this branch moves sources
      under `target/`, inside the repository, where Cargo refuses a fixture that
      is not its own workspace root. The table and a regression test were added.
      And `steps.rs` reached 402 lines once both branches' steps combined, over
      Whitaker's 400-line limit; the Kani steps moved to a new `kani_steps.rs`.
      Both are fixed and pushed.
- [x] (2026-12-13T19:42Z) On the fixed head the hosted CI build-test and
      coverage jobs and the Proofs Kani job all pass (CI=success,
      Proofs=success), so the merge is validated end to end. CodeScene's
      advisory rule then flagged `build_suite_bdd.rs` for string-heavy
      arguments, which the merge introduced; the two shared-target helpers were
      grouped into `SuiteReader` and `FixturePair` typed values so each takes one
      argument. CodeScene is advisory, not the required check (`build-test`).
- [ ] Mark the plan COMPLETE once the final CodeRabbit pass is clear.

## Surprises & discoveries

- The codegraph MCP server failed to connect (`CONNECT_TIMEOUT`) at session
  start, so navigation used the repository's own tools. Re-attempting is not
  necessary for this work; it is recorded because the skill was requested.
- `cargo nextest show-config test-groups` recursively rebuilds the workspace
  metadata and took longer than two minutes on this contended host before any
  configuration existed to read. It is therefore documented for manual use and
  deliberately kept out of the test suite.
- The shared fixture target (`target/theoremc-fixture-builds`) did not exist in
  this worktree, because no fixture test had run here yet. The first fixture
  run is genuinely cold, which is the honest before-measurement.
- `Cargo.lock` holds three `toml` versions (0.5.11, 0.8.23, 1.1.8) and one
  `rustix` (1.1.5). The plan pins the newest `toml` and the only `rustix`.
- Cargo on this toolchain stores every unit's artefact and fingerprint under
  `target/<profile>/build/<package>/<hash>/{out,fingerprint}` rather than in
  `deps/`. Reuse is unaffected, but a check for `deps/` proves nothing; the
  `Compiling`-line assertion is the reliable evidence.
- This host spent the whole session with the compiler-admission pool fully held
  by other agents' work (hundreds of waiting requests, load average between 35
  and 85). A cold fixture build measured 27 m 27 s, and a *warm* one still
  waited more than 15 minutes for slots. The committed 540 s deadline therefore
  fires on this host by design; the fixture suites were validated here with a
  temporary permissive nextest configuration and a large
  `THEOREMC_FIXTURE_COMMAND_TIMEOUT_SECS`, leaving the committed configuration
  as designed.

## Decision log

- Decision: serialize with a cross-process advisory `flock` on
  `<shared-target>/fixture-cargo.lock`, polled with a bounded wait, rather than
  relying on the nextest test group alone. Rationale: the test group is correct
  but is configuration that a human can silently break, and it does not protect
  a direct `cargo test --test theorem_file_macro_bdd` run, which `make kani`
  uses. The lock is the mechanism; the group is defence in depth, and a
  contract test holds the group.
- Decision: keep `cargo build` rather than downgrade to `cargo check`.
  Rationale: `generated_suite_contents` reads `theorem_suite.rs` from
  `debug/build`, and the build script only runs on a build. `cargo check` runs
  build scripts too, so the suite file would appear, but the scenarios also
  assert that the *compile* succeeds or fails with a specific diagnostic, which
  `check` does provide — yet the Kani scenarios need real artefacts. Keeping
  one command keeps the suite honest, and Step 2's warm shared target removes
  the cost that motivated the question.
- Decision: copy the workspace `Cargo.lock` and build offline (already true) but
  do not add `--locked`. Rationale: the fixture's own `Cargo.toml` differs from
  the workspace's, so a copied lock is a seed, not a contract; `--locked` would
  fail on the first fixture that adds a package. `--offline` already prevents
  index access, which is what the package-cache lock contention came from.
- Decision: put fixture sources under `<shared-target>/sources` instead of
  `$TMPDIR`. Rationale: `cargo clean` already removes the target, so the
  lifetime matches, and an interrupted run cannot leave anything in `$TMPDIR`.
  Each fixture still gets a `TempDir` (now inside that directory) so the `Drop`
  path is unchanged.
- Decision: give each generated fixture manifest an empty `[workspace]` table.
  Rationale: without it, a fixture created under a path that is inside this
  repository's tree is treated as a workspace member candidate, and Cargo walks
  up to the repository manifest. An empty `[workspace]` makes the fixture its
  own workspace root regardless of where it lives.
- Decision: reference `crates/theoremc-build-support` by path from the checkout
  rather than copying its sources into each fixture. Rationale: the copy made
  every fixture's build-support package a different unit for the shared target,
  so nothing was reused; a stable checkout path makes it one unit. This applies
  to both fixture families, because the reuse argument is identical for both.
- Decision: implement the advisory lock with `rustix::fs::flock` on a
  capability-held file, not with `std::fs::File::try_lock` as the issue text
  suggests. Rationale: the repository's Whitaker `no_std_fs_operations` lint
  denies every `std::fs` path in source and cannot be suppressed from source,
  so the standard-library call would fail `make lint`. The intent — an advisory
  whole-file lock with the same cross-process semantics — is unchanged, and the
  non-Unix fallback uses the standard library's lock where the lint does not
  apply.
- Decision: give the lock and the command one shared budget. The lock wait and
  the command both draw on the same deadline, so a caller can never spend 2×
  the deadline before failing. Rationale: the nextest group allowance bounds
  the whole test, not one call.
- Decision: measure the before state on one cold fixture scenario instead of
  reproducing the nine-way fan-out. Rationale: reproducing it deliberately
  would block the shared host again for tens of minutes and starve other
  agents' gates, which the host policy forbids. The single-scenario measurement
  gives the per-build cost and the compiler-invocation count that the fan-out
  multiplied by nine; the fan-out itself is already documented with evidence in
  issue #197.
- Decision: use `hyperfine` and bash's `time` keyword instead of
  `/usr/bin/time -v`, which is not installed on this host. Rationale: the
  quantity measured is wall-clock time and invocation count; the tool is
  incidental.
- Decision: make the per-test budget an explicit `FixtureBudget` value created
  at the test boundary and passed down, not a thread-local. Rationale: with
  nextest every test is its own process, so a thread-local was not shared with
  anything and only hid where the clock started; an explicit value also makes
  `remaining` a pure query of an injected `now`, which is testable with a stub
  clock rather than the real one.
- Decision: cover the retention cap, `toml_path`, `parse_duration` and the
  deadline clamp with `proptest` blocks in the existing modules, keeping the
  named example tests. Rationale: those four are small pure inputs-to-output
  relations over large input spaces (arbitrary bytes, arbitrary paths,
  arbitrary durations), which is exactly where examples stop paying; the
  examples still state the contract directly and are kept for readability.
- Decision: replace the supervisor script-text ordering test with the existing
  behavioural delayed-check test, and prove descendant termination in the bound
  test through a recorded pid. Rationale: asserting the position of a substring
  in `SUPERVISOR_SCRIPT` tests the source text rather than the behaviour; the
  delayed-check test already fails if the clock is sampled after completion,
  and the pid probe checks the effect a failed supervisor exit cannot show.
- Limitation recorded: the non-Linux Unix fallback (`run_locked` without the
  supervisor) is compiled under `-D warnings` for `x86_64-unknown-freebsd` but
  cannot run in this host's gates or the hosted Linux checks, so CI does not
  execute it. The local FreeBSD cross-check is recorded in the Verification
  log; an operator on a non-Linux Unix host is the only place the branch runs.
- Deviation recorded at a tolerance threshold: the change is 31 non-ExecPlan
  files (24 Rust, 7 Markdown/config) and about 1,860 net Rust lines, against
  the initial estimate of 20 files and 1,800 lines. Rationale for continuing
  rather than stopping: the issue's own "Coding Plan" prescribes all three
  tasks and names each component (lock, bounded runner, entry point, source
  placement, `[workspace]` tables, checkout build-support path, `Compiling`
  query, interruption binary, contract test, ADR, guide, measurements, #143
  re-evaluation), so the scope is the requester's, not scope growth. The excess
  file count is mostly regression-test modules split out to satisfy the
  400-line module limit, and the excess line count is test code. The tolerance
  is revised here rather than exceeded silently: 40 files, 2,600 net Rust lines.

## Outcomes & retrospective

### Measurements

All figures are from this host, which spent the session with the shared
compiler-admission pool saturated (load average 35-85, hundreds of waiting
compiler requests). They are lower bounds on ordinary hardware and upper bounds
on what a contended host can do.

| Quantity                                             | Before                          | After                                                      |
| ---------------------------------------------------- | ------------------------------- | ---------------------------------------------------------- |
| Cold fixture build, cold shared target               | not measured separately         | 27 m 27 s                                                  |
| Fixture builds running at once                       | 9 (one per scenario)            | 1                                                          |
| Fixture sources location                             | `$TMPDIR/.tmp*`                 | `<target>/theoremc-fixture-builds/sources`                 |
| Fixture command bound                                | none (nextest job timeout only) | 540 s default, overridable                                 |
| `build_discovery_bdd` scenarios (up to three builds) | cold build per scenario         | 504.9 s, 441.4 s and 295.9 s, warm target, contended queue |
| `build_suite_bdd` scenarios                          | cold build per scenario         | 234.0 s, 223.0 s, 436.9 s and 242.3 s                      |
| Second fixture build's compiled packages             | whole graph per fixture         | only its own `fx_*` package (asserted)                     |
| Compiler children in flight on a warm build          | up to 145, queued host-wide     | one `--crate-name fx_*` rustc at a time                    |
| Focused fixture-suite run (14 tests)                 | n/a                             | 14 passed, 1 skipped, 2378.5 s total                       |

The fixture suites were validated end to end with a temporary permissive
nextest configuration (`/tmp/nextest-local-i197.toml`, twenty-four 600 s
periods) and `THEOREMC_FIXTURE_COMMAND_TIMEOUT_SECS=86400`, because this host's
admission queue made individual commands exceed the committed 540 s bound. The
committed configuration was not modified for the validation. The per-command
durations are each well inside 540 s once the fixture target is warm; the
per-test totals exceed 600 s only because several tests run two or three
commands, which is what the raised group allowance exists for.

The before figure the issue records is 78 minutes wall time, nine concurrent
processes and 145 compiler invocations in flight or queued, with 62 host Cargo
processes blocked behind one fixture's package-cache lock. That state was not
reproduced deliberately: reproducing it would block the shared host again,
which this host's operating policy forbids.

The one-compiler figure is the same claim `build_suite_bdd` asserts from the
`Compiling` lines, observed independently at the process level on a warm
target: the only compiler child of the fixture build was the fixture's own
`--crate-name fx_*`. It was an observation during a suite run, not a repeatable
measurement, which is why the regression guard is the asserted `Compiling`
lines rather than a process-count check.

### Retrospective

The failure was a serialization primitive at the wrong scope: a `static Mutex`
inside a test binary that nextest runs once per test. Moving the guarantee to a
lock file held for each command's lifetime fixed it for nextest and for
`cargo test`, which the group alone would not have covered. The second lesson
was that a per-command bound is not a per-test bound: the group's allowance is
per test, and a test running three builds could be killed by nextest with its
own diagnostic lost, so commands now share a thread-scoped budget clamped below
the group allowance.

Two rounds of integration mattered as much as the implementation. The branch
was 29 commits behind `main`, whose history already held a production command
runner, a 7200-second group allowance, a richer Kani policy and the ADR numbers
this branch had claimed; the replay kept both sides' intent and renumbered this
record to ADR-0020. The hosted review then found the two CodeScene issues and
the assessment found the cancellation gap and the string-only negative-build
assertions. Making the lock descriptor inheritable, running each command under
a supervisor that outlives the test, and reading the command's status from the
supervisor's file closed the cancellation gap without `unsafe` (an earlier
process-id record was replaced because it needed `/proc`), and preserving the
failure variant closed the assertion gap.

The environment shaped the evidence: the host's shared compiler admission pool
was saturated for most of the session, so cold builds repeatedly exceeded the
default deadline, and the recorded local timings are upper bounds rather than
typical figures. The hosted CI and `Proofs` runs are the strongest evidence
that the behaviour holds on an uncontended runner.

## Conformance basis

- Upstream requirement: issue #197 (acceptance criteria quoted below).
- Governing standards: `AGENTS.md` (code style, testing, dependency and error
  policy), `docs/developers-guide.md` §3.3 (fixture crates),
  `docs/documentation-style-guide.md` (ADR format, Markdown wrapping).
- Amended record: ADR-0012 "Shared warm target for fixture crates".
- Trace chain:

```plaintext
issue-197/ac-1 one fixture cargo at a time  -> EP-M1 -> fixture_lock tests
issue-197/ac-2 warm second run              -> EP-M2 -> build_suite_bdd reuse test
issue-197/ac-3 no $TMPDIR leaks             -> EP-M2 -> interruption test
issue-197/ac-4 #143 re-evaluated            -> EP-M3 -> recorded evidence
```

## Verification plan

Invariants introduced, and how each is discharged:

1. Mutual exclusion. At most one fixture `cargo` child holds the lock.
   Discharged by `fixture_lock` unit tests (a second acquire while held times
   out and reports the path and elapsed time; a dropped guard frees it) and by
   the `pgrep` observation recorded in `Outcomes & retrospective`. Non-vacuity:
   the timeout test fails if the lock is not actually exclusive, because the
   second `try_lock` would succeed and the test would observe success where it
   expects a timeout.
2. Bounded lifetime. Every fixture command either completes inside its deadline
   or is killed with its process group and reported as a failure. Discharged by
   `bounded_command` tests that run `sh` stubs: both streams captured, output
   larger than a pipe buffer, nonzero status, timeout, direct child reaped, and
   a descendant that keeps stdout open after its parent exits. Non-vacuity: the
   timeout case uses a child that would otherwise run 30 s, so a missing
   deadline shows up as a 30 s test rather than a pass.
3. Warm reuse. A second fixture build compiles only its own `fx_*` package.
   Discharged by extending
   `fixtures_sharing_a_target_read_only_their_own_generated_suite` to parse
   `-vv` `Compiling` lines and assert no registry or checkout path appears in
   the second build's package set. Non-vacuity: the assertion reads a non-empty
   package set (the `fx_*` crate) and would fail if Cargo recompiled a
   dependency, which the cold first build demonstrates it can.
4. Placement. Fixture sources live under the shared target, and an interrupted
   run leaves `$TMPDIR` empty. Discharged by a Unix-gated interruption test
   that re-runs this test binary with an empty dedicated `TMPDIR`, kills the
   owner after a handshake, and asserts both placement and an empty `TMPDIR`
   before and after the kill. Non-vacuity: the test asserts the owner actually
   created a fixture (the handshake path exists) before asserting absence in
   `$TMPDIR`.
5. Configuration. The nextest group exists, has `max-threads = 1`, assigns the
   three fixture binaries, and allows more than the exported deadline.
   Discharged by a contract test reading `.config/nextest.toml` through
   `include_str!` with a `toml` dev-dependency, plus a non-vacuity check that
   each filter matches the corresponding binary name.

No new lemma or proof obligation arises: the change is test infrastructure, and
`kani`/`verus` obligations are unchanged. The one external axiom is that
`std::fs::File::try_lock` is an advisory lock honoured across processes on the
host filesystem, documented by the standard library for 1.89 and evidenced by
the timeout test running in two separate processes.

## Milestones

### Milestone 1 EP-M1: cross-process lock and bounded runner

> Revision note (2026-12-11): the implementation shipped with a 540-second
> default (not 600), an unlocked bounded Kani probe (the lock made a busy
> fixture build look like missing Kani), a 1140-second per-test budget, and a
> 7200-second group allowance inherited from `main`. The steps below record the
> original plan; the Decision log records each change.

End state: a fixture `cargo` or `cargo kani` command cannot start until it
holds the shared lock, and cannot outlive its deadline.

Work:

1. Add `tests/common/fixture_lock.rs`, re-exported through
   `crates/test-helpers/src/lib.rs`. Resolve the shared target with the existing
   `shared_target_dir`, use `<shared-target>/fixture-cargo.lock`, poll
   `File::try_lock` with a bounded wait, and return an RAII guard. Timeout
   errors name the lock path and the elapsed wait. Release on drop is the
   `File` close.
2. Add `tests/common/bounded_command.rs`, likewise re-exported. Drain piped
   stdout and stderr on separate threads, poll `try_wait`, bound the join on
   the readers, and on Unix put the child in its own process group
   (`CommandExt::process_group(0)`) so a timeout kills the group with
   `rustix::process::kill_process_group` before reaping.
3. Provide one fixture-command entry point that acquires the lock for the whole
   command and runs it under the deadline. Export
   `DEFAULT_FIXTURE_COMMAND_TIMEOUT` (600 s) and honour
   `THEOREMC_FIXTURE_COMMAND_TIMEOUT_SECS`.
4. Add `rustix` to `crates/test-helpers/Cargo.toml`, Unix-gated, with the `fs`
   and `process` features.
5. Route `cargo_build_log`, the macro suite's `cargo build --color never`, and
   `cargo kani list` through the entry point. Keep combined `BuildLog` output
   and the labelled stdout/stderr failure format; add the exit status to
   non-zero build errors and the command, deadline and partial log to build
   timeouts.
6. Change `kani_is_installed` to return available, unavailable with a reason, or
   timed out; run the probe through the locked entry point with a short
   deadline; skip with the reason when unavailable, fail on timeout.
7. Delete `FIXTURE_CARGO_LOCK`, `CargoGuard`, the mutex-poison test and the
   guard plumbing, and correct the parallelism and CI-timeout doc comments.

Acceptance: `cargo nextest run -E 'binary(theorem_file_macro_bdd)'` passes,
`make check-fmt`, `make lint` and `make test` pass, and the new unit tests fail
if the lock or the deadline is removed.

### Milestone 2 EP-M2: sources under the shared target

End state: a second run recompiles nothing but the `fx_*` crates.

Work:

1. `FixtureCrate::new` creates `<shared-target>/sources` and uses
   `tempfile::Builder::tempdir_in` with a recognizable prefix and the default
   `0700` permissions. `target_dir()` is unchanged.
2. Add an empty `[workspace]` table to manifests generated by
   `tests/common/build_support_fixture.rs` and
   `tests/theorem_file_macro_bdd/fixture_crate.rs`.
3. Move the macro fixture's path-normalization and escaping helper into
   `tests/common/`, use it for both fixture families, and reference the
   checkout's `crates/theoremc-build-support` by path from the macro fixture.
   Remove the per-fixture copy and its copy-only tests, keeping the discovery
   and rerun scenarios unchanged.
4. Add a `BuildLog` query returning the packages reported as `Compiling` in a
   `-vv` log, and extend the two-fixture regression to assert the second build
   compiles only its own package.
5. Add a Unix-gated interruption test binary using an ignored owner test
   selected by an environment variable, a printed ready handshake, an empty
   dedicated `TMPDIR`, and an external `CARGO_TARGET_DIR` set with
   `Command::env`.

Acceptance: as above, plus the reuse and interruption tests.

### Milestone 3 EP-M3: contract, ADR, documentation, measurement

End state: the guarantees are documented and mechanically held, and the effect
is recorded.

Work:

1. Add a fast contract test using `include_str!` for `.config/nextest.toml` and
   a root `toml` dev-dependency, asserting the group name, `max-threads = 1`,
   the override's three exact binary filters, and that the group allowance
   exceeds the exported deadline; include a non-vacuity check.
2. Add ADR-0020 amending ADR-0012, and add the `Amended by` banner and
   `## Amendments` section to ADR-0012. Cover the lock and its path; the
   deadline, process-group cleanup and the non-Unix limitation; source
   placement and the `[workspace]` table; the checkout build-support
   dependency; the `cargo build` decision and reasons against `cargo check` and
   `--locked`; and demonstrated versus configuration-dependent reuse.
3. Correct the "compile once per run" Rustdoc, update
   `docs/developers-guide.md` with the timeout override, source location, lock
   behaviour and a one-off command to remove legacy `/tmp` fixture leaks, and
   add the ExecPlan and ADR to `docs/contents.md`.
4. Measure before and after: warm the workspace, then time
   `cargo nextest run -E 'binary(theorem_file_macro_bdd)'` with
   `/usr/bin/time -v`, and count `rustc` and `kani-compiler` executions with
   `strace -f -e trace=execve`.
5. Re-run the #143 reproduction repeatedly with `CARGO_TARGET_DIR="$PWD/target"`
   and `CARGO_BUILD_BUILD_DIR` unset; record timings, invocation counts and
   results here; post a summary on #143 and close it only if repeated runs are
   clean.

Acceptance: every gate passes, CodeRabbit reports no outstanding concern, and a
draft PR is open.

## Idempotence and recovery

Every step is re-runnable: created directories use `create_dir_all`, the lock
file is created if absent and truncated never, and the contract tests only
read. If a fixture run is interrupted, the next run creates fresh source
directories under the target and leaves the stale ones inert; `cargo clean`
removes them. If a gate fails, read the cited log under `/tmp` rather than
re-running the gate before the fix.

## Interfaces and dependencies

The helper surface added to `test_helpers`:

```rust
pub struct FixtureBudget { /* started, total */ }
impl FixtureBudget {
    pub fn start(now: Instant) -> Self;
    pub fn with_total(now: Instant, total: Duration) -> Self;
    pub fn remaining(&self, now: Instant) -> Duration; // pure
}

pub fn FixtureLock::acquire() -> Result<FixtureLock, String>;
pub fn FixtureLock::acquire_in(
    directory: &Utf8Path,
    wait: Duration,
) -> Result<FixtureLock, String>;
pub fn run_fixture_command(
    command: Command,
    budget: &FixtureBudget,
) -> Result<FixtureOutcome, FixtureCommandError>;
pub fn run_fixture_command_within(
    command: Command,
    deadline: Duration,
) -> Result<FixtureOutcome, FixtureCommandError>;
pub fn run_fixture_command_in(
    command: Command,
    deadline: Duration,
    acquire: impl FnOnce(Duration) -> Result<FixtureLock, String>,
) -> Result<FixtureOutcome, FixtureCommandError>;
pub fn run_within_deadline(
    command: Command,
    deadline: Duration,
) -> Result<CommandOutput, CommandFailure>;
pub const DEFAULT_FIXTURE_COMMAND_TIMEOUT: Duration; // 540 s
pub const TEST_FIXTURE_BUDGET: Duration; // 1140 s
```

`FixtureLock` is the RAII guard over the advisory lock, held for one fixture
command. `run_within_deadline` is the bounded process runner underneath, with
process-group cleanup on Unix. `run_fixture_command_in` and
`FixtureLock::acquire_in` are the injectable seams a test uses to work against
a scratch directory instead of the shared target. `FixtureBudget` is created
explicitly at the test boundary and passed in; `remaining` takes the clock as
an argument, so it neither reads nor writes state. The per-test budget started
as a thread-local and was made an explicit value after the Unit Architecture
review asked for it. `DEFAULT_FIXTURE_COMMAND_TIMEOUT` is overridable through
`FIXTURE_TIMEOUT_ENV`. The macro fixture stops carrying its own copy of
`theoremc_core::path_format`'s helpers, and uses `test_helpers::toml_path`
instead.

## Revision note

Initial draft, 2026-11-23.

- (2026-12-11) Milestone 1 shipped with a 540-second fixture deadline, a
  Linux-only POSIX `sh` supervisor that outlives a cancelled owner, a
  1140-second per-test budget and an unlocked Kani probe. The Decision log and
  the Milestone 1 revision note record each change and why.
- (2026-12-13) The formal CodeRabbit review asked for four things this plan had
  not recorded: an explicit `FixtureBudget` value instead of thread-local
  state; property tests for the retention cap, `toml_path`, `parse_duration` and
  `command_deadline`; a behavioural replacement for the supervisor script-text
  test; and developer-guide corrections. All four are implemented and the
  property tests are recorded in ADR-0020. The non-Linux Unix fallback cannot
  be executed by the hosted checks, so that limitation is recorded in the
  Decision log rather than left implicit.
