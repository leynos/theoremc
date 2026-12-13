//! Kani-dependent BDD steps for `theorem_file_macro_bdd`.
//!
//! These steps run a real `cargo kani` build, so they carry the skip policy for
//! a host without a usable verifier: an unavailable Kani skips, a hung probe or
//! an overrun fails. They live apart from the compile-only steps because their
//! failure modes are theirs alone.

use std::time::Instant;

use rstest_bdd_macros::then;
use theoremc::mangle::mangle_theorem_harness;

use super::VALID_SINGLE_THEOREM;
use test_helpers::FixtureBudget;

use super::cargo_runner::{
    KaniAvailability, KaniOutcome, REQUIRE_KANI_VARIABLE, kani_is_available, run_kani_check,
};
use super::fixture_crate::{
    TheoremFixtureSpec, build_fixture_and_list_kani_harnesses,
    build_fixture_and_verify_kani_harnesses,
};

/// Two theorems in one file with different unwind bounds, so the verified crate
/// carries a multi-harness module and two distinct `unwind` literals.
pub(super) const KANI_VERIFY_THEOREM: &str = concat!(
    "Theorem: VerifyFirst\n",
    "About: First theorem verified by cargo kani\n",
    "Witness:\n",
    "  - cover: \"true\"\n",
    "    because: \"reachable\"\n",
    "Prove:\n",
    "  - assert: \"true\"\n",
    "    because: \"trivial\"\n",
    "Evidence:\n",
    "  kani:\n",
    "    unwind: 3\n",
    "    expect: SUCCESS\n",
    "---\n",
    "Theorem: VerifySecond\n",
    "About: Second theorem verified by cargo kani\n",
    "Witness:\n",
    "  - cover: \"true\"\n",
    "    because: \"reachable\"\n",
    "Prove:\n",
    "  - assert: \"true\"\n",
    "    because: \"trivial\"\n",
    "Evidence:\n",
    "  kani:\n",
    "    unwind: 1\n",
    "    expect: SUCCESS\n",
);

/// Checks that Kani lists exactly the one generated harness.
///
/// An unavailable Kani skips the scenario with the probe's reason on standard
/// error; a hung probe, or any failure after a successful probe, fails it.
#[then("cargo-kani lists the generated proof harness when installed")]
pub(super) fn then_kani_lists_the_generated_proof_harness() -> Result<(), String> {
    let output = match kani_outcome("listing", || {
        build_fixture_and_list_kani_harnesses(&TheoremFixtureSpec {
            path: "theorems/single.theorem",
            content: VALID_SINGLE_THEOREM,
        })
        .map_err(|error| error.to_string())
    })? {
        KaniOutcome::Ran(output) => output,
        KaniOutcome::Skipped(reason) => {
            announce_kani_skip(&reason, "listing");
            return Ok(());
        }
    };
    let expected_mangled_harness = mangle_theorem_harness("theorems/single.theorem", "SmokeMacro");
    let expected_harness_identifier = expected_mangled_harness.identifier();

    if !is_expected_single_harness_listing(&output, expected_harness_identifier) {
        return Err(format!(
            "expected Kani list output to contain exactly the SmokeMacro harness, got:\n{output}"
        ));
    }

    Ok(())
}

/// Checks that Kani verifies both generated harnesses and names each one.
///
/// A skip and a failure behave as for the listing step; a summary line alone is
/// not enough, because Kani also names every harness it checked.
#[then("cargo-kani verifies every generated proof harness")]
pub(super) fn then_kani_verifies_every_generated_proof_harness() -> Result<(), String> {
    let output = match kani_outcome("verification", || {
        build_fixture_and_verify_kani_harnesses(&TheoremFixtureSpec {
            path: "theorems/verify.theorem",
            content: KANI_VERIFY_THEOREM,
        })
        .map_err(|error| error.to_string())
    })? {
        KaniOutcome::Ran(output) => output,
        KaniOutcome::Skipped(reason) => {
            announce_kani_skip(&reason, "verification");
            return Ok(());
        }
    };

    // Two theorem documents, so two harnesses, each of which must verify. The
    // summary line is Kani's own; a rejected harness reports a failure count.
    // Kani also names each harness it checks, so the two generated identifiers
    // must appear, not just a count.
    let expected_harnesses = [
        mangle_theorem_harness("theorems/verify.theorem", "VerifyFirst"),
        mangle_theorem_harness("theorems/verify.theorem", "VerifySecond"),
    ];
    let summary = "Complete - 2 successfully verified harnesses, 0 failures, 2 total.";
    let names_both = expected_harnesses.iter().all(|harness| {
        output.lines().any(|line| {
            line.starts_with("Checking harness ") && line.contains(harness.identifier())
        })
    });
    if !output.contains(summary) || !names_both {
        return Err(format!(
            "expected Kani to verify both generated harnesses, got:\n{output}"
        ));
    }

    Ok(())
}

/// Runs one Kani check under the availability-probe policy.
///
/// The bounded probe reports three outcomes: available, unavailable with its
/// reason, or timed out. A timeout is a failure of the environment this run must
/// report, not a skip. Everything else goes through
/// [`run_kani_check`](super::cargo_runner::run_kani_check), which skips an
/// unavailable Kani unless `THEOREMC_REQUIRE_KANI=1` and propagates every
/// failure after a successful probe unchanged.
///
/// # Errors
///
/// Returns an error when the probe could not run at all, when it timed out, and
/// for every probe-and-run outcome the policy classifies as a failure.
fn kani_outcome<F>(check: &str, run: F) -> Result<KaniOutcome, String>
where
    F: FnOnce() -> Result<String, String>,
{
    kani_outcome_with(check, require_kani_override().as_deref(), run)
}

/// Runs one Kani check with an injected required-Kani value.
///
/// The probe still uses the real environment, because it asks whether the host
/// has a usable verifier; only the policy input is injected, so a test can prove
/// the skip/refuse split without starting a probe or mutating the environment.
///
/// # Errors
///
/// Returns the same errors as [`kani_outcome`].
fn kani_outcome_with<F>(
    check: &str,
    require_kani: Option<&std::ffi::OsStr>,
    run: F,
) -> Result<KaniOutcome, String>
where
    F: FnOnce() -> Result<String, String>,
{
    let budget = FixtureBudget::start(Instant::now());
    let probe = match kani_is_available(&budget)? {
        KaniAvailability::Available => Ok(()),
        KaniAvailability::Unavailable(reason) => Err(reason),
        KaniAvailability::TimedOut(deadline) => {
            return Err(format!(
                concat!(
                    "the cargo-kani availability probe for the Kani {check} check did ",
                    "not finish within {deadline:?}; a hung probe is a failure, not a skip",
                ),
                check = check,
                deadline = deadline,
            ));
        }
    };
    run_kani_check(check, probe, require_kani, run)
}

/// Reads the required-Kani override once, at this process boundary.
///
/// This is the composition root: [`kani_outcome_with`] takes the reader as an
/// argument, so the policy can be tested without mutating the process
/// environment. The CI proofs workflow and `make kani` export
/// `THEOREMC_REQUIRE_KANI` to the test process, so a scenario must read the
/// host's value here.
#[expect(
    clippy::disallowed_methods,
    reason = "the CI proofs workflow and `make kani` export THEOREMC_REQUIRE_KANI to the test process, so the scenario reads the host's value at this boundary"
)]
fn require_kani_override() -> Option<std::ffi::OsString> {
    read_require_kani(|variable| std::env::var_os(variable))
}

/// Reads the required-Kani variable through `read`.
///
/// The closure is the injectable seam: production code supplies
/// `std::env::var_os` from [`require_kani_override`], while a test can supply a
/// fixed map and prove the policy without touching the process environment.
fn read_require_kani(
    read: impl FnOnce(&str) -> Option<std::ffi::OsString>,
) -> Option<std::ffi::OsString> {
    read(REQUIRE_KANI_VARIABLE)
}

#[cfg(test)]
#[path = "kani_steps_tests.rs"]
mod tests;

/// Announces a skip for an unavailable Kani, which the classifier only permits
/// when the probe failed and Kani is optional.
#[expect(
    clippy::print_stderr,
    reason = "BDD skip diagnostics should remain non-fallible"
)]
fn announce_kani_skip(reason: &str, check: &str) {
    eprintln!("{reason}; skipping Kani harness {check} check");
}

/// Checks that the listing names exactly the expected harness.
fn is_expected_single_harness_listing(output: &str, expected_harness_identifier: &str) -> bool {
    output.contains("Standard Harnesses (#[kani::proof]):")
        && output.contains("No contracts or contract harnesses found.")
        && output.contains(expected_harness_identifier)
        && output.matches("theorem__").count() == 1
        && output.contains("| Total |")
        && output.contains("| 1")
}
