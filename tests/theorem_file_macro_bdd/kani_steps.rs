//! Kani-dependent BDD steps for `theorem_file_macro_bdd`.
//!
//! These steps run a real `cargo kani` build, so they carry the skip policy for
//! a host without a usable verifier: an unavailable Kani skips, a hung probe or
//! an overrun fails. They live apart from the compile-only steps so that each
//! module stays within the file-size limit and the Kani failure modes stay
//! together.

use rstest_bdd_macros::then;
use test_helpers::{FixtureBudget, PROCESS_ENVIRONMENT, fixture_cargo_home};
use theoremc::mangle::mangle_theorem_harness;

use super::KANI_VERIFY_THEOREM;
use super::VALID_SINGLE_THEOREM;
use super::cargo_runner;
use super::cargo_runner::KaniOutcome;
use super::fixture_crate::{
    TheoremFixtureSpec, build_fixture_and_list_kani_harnesses,
    build_fixture_and_verify_kani_harnesses,
};

/// Checks the harness listing, skipping the scenario when Kani is absent.
#[then("cargo-kani lists the generated proof harness when installed")]
fn then_kani_lists_the_generated_proof_harness() -> Result<(), String> {
    // A failed availability probe skips the check; a probe that succeeded and
    // then could not list harnesses is a failure the caller must report.
    let output = match kani_outcome("listing", || {
        build_fixture_and_list_kani_harnesses(&TheoremFixtureSpec {
            path: "theorems/single.theorem",
            content: VALID_SINGLE_THEOREM,
        })
    })? {
        KaniOutcome::Ran(output) => output,
        KaniOutcome::Skipped(reason) => {
            announce_kani_skip(KaniSkip {
                reason: &reason,
                check: "listing",
            });
            return Ok(());
        }
    };
    let expected_mangled_harness = mangle_theorem_harness("theorems/single.theorem", "SmokeMacro");
    let expected_harness_identifier = expected_mangled_harness.identifier();

    if !is_expected_single_harness_listing(ListingExpectation {
        output: &output,
        expected_harness_identifier,
    }) {
        return Err(format!(
            "expected Kani list output to contain exactly the SmokeMacro harness, got:\n{output}"
        ));
    }

    Ok(())
}

/// Runs one Kani check under the availability-probe policy.
///
/// `check` names the operation in the required-Kani diagnostic. The run closure
/// only executes once the probe has succeeded, so its failures reach the caller
/// unchanged. The host's `THEOREMC_REQUIRE_KANI` value is read here, at the
/// process boundary; `cargo_runner::run_kani_check` owns everything after it.
#[expect(
    clippy::disallowed_methods,
    reason = "the CI proofs workflow and `make kani` export THEOREMC_REQUIRE_KANI to the test process, so the scenario reads the host's value at this boundary"
)]
fn kani_outcome<F>(check: &str, run: F) -> Result<KaniOutcome, String>
where
    F: FnOnce() -> Result<String, String>,
{
    let require_kani = std::env::var_os(cargo_runner::REQUIRE_KANI_VARIABLE);
    let cargo_home = fixture_cargo_home(&PROCESS_ENVIRONMENT)?;
    let budget = FixtureBudget::start(std::time::Instant::now());
    let probe = match cargo_runner::kani_is_available(&cargo_home, &budget)? {
        cargo_runner::KaniAvailability::Available => Ok(()),
        cargo_runner::KaniAvailability::Unavailable(reason) => Err(reason),
        cargo_runner::KaniAvailability::TimedOut(deadline) => {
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
    cargo_runner::run_kani_check(check, probe, require_kani.as_deref(), run)
}

/// A Kani check that was skipped, and why.
#[derive(Clone, Copy)]
struct KaniSkip<'a> {
    /// Why the check could not run.
    reason: &'a str,
    /// Which check was skipped.
    check: &'a str,
}

/// Announces a skip for an unavailable Kani, which the classifier only permits
/// when the probe failed and Kani is optional.
#[expect(
    clippy::print_stderr,
    reason = "BDD skip diagnostics should remain non-fallible"
)]
fn announce_kani_skip(skip: KaniSkip<'_>) {
    eprintln!(
        "{}; skipping Kani harness {} check",
        skip.reason, skip.check
    );
}

/// Checks that Kani verifies every generated proof harness.
#[then("cargo-kani verifies every generated proof harness")]
fn then_kani_verifies_every_generated_proof_harness() -> Result<(), String> {
    let output = match kani_outcome("verification", || {
        build_fixture_and_verify_kani_harnesses(&TheoremFixtureSpec {
            path: "theorems/verify.theorem",
            content: KANI_VERIFY_THEOREM,
        })
    })? {
        KaniOutcome::Ran(output) => output,
        KaniOutcome::Skipped(reason) => {
            announce_kani_skip(KaniSkip {
                reason: &reason,
                check: "verification",
            });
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

/// A Kani listing and the single harness identifier it must name.
#[derive(Clone, Copy)]
struct ListingExpectation<'a> {
    /// The listing output to inspect.
    output: &'a str,
    /// The mangled harness identifier the listing must contain.
    expected_harness_identifier: &'a str,
}

/// Reports whether the listing names exactly the expected harness.
fn is_expected_single_harness_listing(listing: ListingExpectation<'_>) -> bool {
    listing
        .output
        .contains("Standard Harnesses (#[kani::proof]):")
        && listing
            .output
            .contains("No contracts or contract harnesses found.")
        && listing.output.contains(listing.expected_harness_identifier)
        && listing.output.matches("theorem__").count() == 1
        && listing.output.contains("| Total |")
        && listing.output.contains("| 1")
}
