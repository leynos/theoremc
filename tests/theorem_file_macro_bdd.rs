//! Behavioural tests for real `theorem_file!` proc-macro expansion.

use rstest_bdd_macros::{given, scenario, then};
use theoremc::mangle::mangle_theorem_harness;

/// Cargo process helpers used by the fixture crate module and BDD steps.
#[path = "theorem_file_macro_bdd/cargo_runner.rs"]
mod cargo_runner;
/// Temporary crate builder that lets these BDD scenarios compile real macros.
#[path = "theorem_file_macro_bdd/fixture_crate.rs"]
mod fixture_crate;
/// Fixture inputs for referenced-type macro scenarios.
#[path = "theorem_file_macro_bdd/referenced_type_fixtures.rs"]
mod referenced_type_fixtures;

use cargo_runner::{CargoGuard, KaniOutcome};
use fixture_crate::{
    ConsumerCfgRegistration, FIXTURE_LIB_RS, TheoremFixtureSpec,
    build_fixture_and_list_kani_harnesses, build_fixture_and_verify_kani_harnesses,
    run_fixture_build, run_fixture_build_denying_warnings, run_valid_fixture_build,
};
use referenced_type_fixtures::{
    EMPTY_TYPES_LIB_RS, ExpectedBuildFailure, MISSING_FORALL_TYPE_THEOREM,
    MOVED_ACTION_TYPE_LIB_RS, MOVED_ACTION_TYPE_THEOREM, REFERENCED_TYPES_LIB_RS,
    REFERENCED_TYPES_THEOREM,
};

const VALID_SINGLE_THEOREM: &str = concat!(
    "Theorem: SmokeMacro\n",
    "About: Single theorem macro coverage\n",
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

const VALID_MULTI_THEOREM: &str = concat!(
    "Theorem: FirstMacroDoc\n",
    "About: First theorem macro coverage\n",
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
    "---\n",
    "Theorem: SecondMacroDoc\n",
    "About: Second theorem macro coverage\n",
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

/// Two theorems in one file with different unwind bounds, so the verified
/// crate carries a multi-harness module and two distinct `unwind` literals.
const KANI_VERIFY_THEOREM: &str = concat!(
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

const INVALID_THEOREM: &str = concat!(
    "Theorem: BrokenMacro\n",
    "About: \"\"\n",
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

const MISSING_KANI_EVIDENCE_THEOREM: &str = concat!(
    "Theorem: MissingKaniMacro\n",
    "About: Missing Kani evidence macro coverage\n",
    "Witness:\n",
    "  - cover: \"true\"\n",
    "    because: \"reachable\"\n",
    "Prove:\n",
    "  - assert: \"true\"\n",
    "    because: \"trivial\"\n",
    "Evidence:\n",
    "  verus: \"future backend\"\n",
);

const PARTIAL_KANI_EVIDENCE_THEOREM: &str = concat!(
    "Theorem: CompleteKaniMacro\n",
    "About: Complete Kani evidence macro coverage\n",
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
    "---\n",
    "Theorem: PartialKaniMacro\n",
    "About: Partial Kani evidence macro coverage\n",
    "Witness:\n",
    "  - cover: \"true\"\n",
    "    because: \"reachable\"\n",
    "Prove:\n",
    "  - assert: \"true\"\n",
    "    because: \"trivial\"\n",
    "Evidence:\n",
    "  verus: \"future backend\"\n",
);

#[given("a fixture crate with one valid theorem file")]
fn given_a_fixture_crate_with_one_valid_theorem_file() {}

#[then("the fixture crate builds without a Kani dependency")]
fn then_the_fixture_crate_builds_without_a_kani_dependency() -> Result<(), String> {
    run_valid_fixture_build(&TheoremFixtureSpec {
        path: "theorems/single.theorem",
        content: VALID_SINGLE_THEOREM,
    })
}

/// Builds one independent consumer with warnings denied.
///
/// Both strict-warning scenarios differ only in whether the consumer declares
/// `check-cfg` for `cfg(kani)`, so the fixture shape is stated once here.
fn build_strict_warning_consumer(registration: ConsumerCfgRegistration) -> Result<(), String> {
    run_fixture_build_denying_warnings(
        FIXTURE_LIB_RS,
        registration,
        &TheoremFixtureSpec {
            path: "theorems/single.theorem",
            content: VALID_SINGLE_THEOREM,
        },
    )
}

#[then("the fixture crate builds with warnings denied and cfg(kani) registered")]
fn then_the_fixture_crate_builds_with_warnings_denied_and_cfg_kani_registered() -> Result<(), String>
{
    build_strict_warning_consumer(ConsumerCfgRegistration::Registered)
}

#[then("the fixture crate builds with warnings denied and cfg(kani) unregistered")]
fn then_the_fixture_crate_builds_with_warnings_denied_and_cfg_kani_unregistered()
-> Result<(), String> {
    build_strict_warning_consumer(ConsumerCfgRegistration::Unregistered)
}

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
    cargo_runner::run_kani_check(
        check,
        cargo_runner::kani_is_installed(),
        require_kani.as_deref(),
        run,
    )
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

#[given("a fixture crate with one valid multi-document theorem file")]
fn given_a_fixture_crate_with_one_valid_multi_document_theorem_file() {}

#[then("the fixture crate builds all generated theorem entries without a Kani dependency")]
fn then_the_fixture_crate_builds_all_generated_theorem_entries_without_a_kani_dependency()
-> Result<(), String> {
    run_valid_fixture_build(&TheoremFixtureSpec {
        path: "theorems/multi.theorem",
        content: VALID_MULTI_THEOREM,
    })
}

#[given("a fixture crate with one invalid theorem file")]
fn given_a_fixture_crate_with_one_invalid_theorem_file() {}

#[given("a fixture crate with one theorem file missing Kani evidence")]
fn given_a_fixture_crate_with_one_theorem_file_missing_kani_evidence() {}

#[given("a fixture crate with a multi-document theorem file missing one Kani evidence block")]
fn given_a_fixture_crate_with_a_multi_document_theorem_file_missing_one_kani_evidence_block() {}

#[given("a fixture crate with declared theorem types")]
fn given_a_fixture_crate_with_declared_theorem_types() {}

#[then("the fixture crate builds referenced type probes without a Kani dependency")]
fn then_the_fixture_crate_builds_referenced_type_probes_without_a_kani_dependency()
-> Result<(), String> {
    run_fixture_build(
        REFERENCED_TYPES_LIB_RS,
        &TheoremFixtureSpec {
            path: "theorems/referenced-types.theorem",
            content: REFERENCED_TYPES_THEOREM,
        },
    )
}

#[given("a fixture crate with a missing Forall type")]
fn given_a_fixture_crate_with_a_missing_forall_type() {}

#[then("compiling the fixture crate fails with a missing Forall type diagnostic")]
fn then_compiling_the_fixture_crate_fails_with_a_missing_forall_type_diagnostic()
-> Result<(), String> {
    assert_fixture_build_fails_with_lib(&ExpectedBuildFailure {
        lib_rs: EMPTY_TYPES_LIB_RS,
        theorem_path: "theorems/missing-forall-type.theorem",
        theorem_content: MISSING_FORALL_TYPE_THEOREM,
        unexpected_success_msg: "theorem with missing Forall type unexpectedly compiled",
        expected_fragments: &[
            "cannot find type `MissingAccount` in the crate root",
            "MissingAccount",
        ],
    })
}

#[given("a fixture crate with a moved Actions type")]
fn given_a_fixture_crate_with_a_moved_actions_type() {}

#[then("compiling the fixture crate fails with a moved Actions type diagnostic")]
fn then_compiling_the_fixture_crate_fails_with_a_moved_actions_type_diagnostic()
-> Result<(), String> {
    assert_fixture_build_fails_with_lib(&ExpectedBuildFailure {
        lib_rs: MOVED_ACTION_TYPE_LIB_RS,
        theorem_path: "theorems/moved-action-type.theorem",
        theorem_content: MOVED_ACTION_TYPE_THEOREM,
        unexpected_success_msg: "theorem with moved Actions type unexpectedly compiled",
        expected_fragments: &["could not find `old` in the crate root", "old"],
    })
}

fn assert_fixture_build_fails_with_lib(expected: &ExpectedBuildFailure<'_>) -> Result<(), String> {
    let build_error = run_fixture_build(
        expected.lib_rs,
        &TheoremFixtureSpec {
            path: expected.theorem_path,
            content: expected.theorem_content,
        },
    )
    .err()
    .ok_or_else(|| expected.unexpected_success_msg.to_owned())?;
    for fragment in expected.expected_fragments {
        if !build_error.contains(fragment) {
            return Err(format!(
                "expected build failure to contain {fragment:?}, got:\n{build_error}"
            ));
        }
    }
    Ok(())
}

/// One theorem fixture whose compilation must fail, with the evidence that
/// proves the failure is the intended one.
struct FailingTheorem {
    /// Fixture-relative theorem path.
    path: &'static str,
    /// Theorem document contents.
    content: &'static str,
    /// Message reported when the build unexpectedly succeeds.
    message: &'static str,
    /// Fragments the build error must contain.
    fragments: &'static [&'static str],
}

/// A theorem document with an empty `About` field.
const INVALID_THEOREM_CASE: FailingTheorem = FailingTheorem {
    path: "theorems/invalid.theorem",
    content: INVALID_THEOREM,
    message: "invalid theorem fixture unexpectedly compiled",
    fragments: &["theorems/invalid.theorem", "About must be non-empty"],
};

/// A theorem document that declares no Kani evidence.
const MISSING_KANI_CASE: FailingTheorem = FailingTheorem {
    path: "theorems/missing-kani.theorem",
    content: MISSING_KANI_EVIDENCE_THEOREM,
    message: "theorem without Kani evidence unexpectedly compiled",
    fragments: &[
        "MissingKaniMacro",
        "does not declare required `Evidence.kani` configuration",
    ],
};

/// A multi-document theorem file whose second document lacks Kani evidence.
const PARTIAL_KANI_CASE: FailingTheorem = FailingTheorem {
    path: "theorems/partial-kani.theorem",
    content: PARTIAL_KANI_EVIDENCE_THEOREM,
    message: "multi-document theorem with partial Kani evidence unexpectedly compiled",
    fragments: &[
        "PartialKaniMacro",
        "does not declare required `Evidence.kani` configuration",
    ],
};

/// Asserts that compiling a fixture with `case` fails as that case expects.
fn assert_failing_theorem_fixture(case: &FailingTheorem) -> Result<(), String> {
    assert_fixture_build_fails_with_lib(&ExpectedBuildFailure {
        lib_rs: FIXTURE_LIB_RS,
        theorem_path: case.path,
        theorem_content: case.content,
        unexpected_success_msg: case.message,
        expected_fragments: case.fragments,
    })
}

#[then("compiling the fixture crate fails with an actionable theorem diagnostic")]
fn then_compiling_the_fixture_crate_fails_with_an_actionable_theorem_diagnostic()
-> Result<(), String> {
    assert_failing_theorem_fixture(&INVALID_THEOREM_CASE)
}

#[then("compiling the fixture crate fails with a missing Kani evidence diagnostic")]
fn then_compiling_the_fixture_crate_fails_with_a_missing_kani_evidence_diagnostic()
-> Result<(), String> {
    assert_failing_theorem_fixture(&MISSING_KANI_CASE)
}

#[then("compiling the fixture crate fails with the partial Kani evidence diagnostic")]
fn then_compiling_the_fixture_crate_fails_with_the_partial_kani_evidence_diagnostic()
-> Result<(), String> {
    assert_failing_theorem_fixture(&PARTIAL_KANI_CASE)
}

#[scenario(
    path = "tests/features/theorem_file_macro.feature",
    name = "A valid theorem file compiles without Kani installed"
)]
fn a_valid_theorem_file_compiles_without_kani_installed() {}

#[scenario(
    path = "tests/features/theorem_file_macro.feature",
    name = "A strict-warning consumer registering cfg(kani) compiles"
)]
fn a_strict_warning_consumer_registering_cfg_kani_compiles() {}

#[scenario(
    path = "tests/features/theorem_file_macro.feature",
    name = "A strict-warning consumer without a cfg(kani) registration compiles"
)]
fn a_strict_warning_consumer_without_cfg_kani_registration_compiles() {}

#[scenario(
    path = "tests/features/theorem_file_macro.feature",
    name = "A valid theorem file exposes a Kani proof harness when cargo-kani is installed"
)]
fn kani_lists_the_generated_proof_harness() {}

#[scenario(
    path = "tests/features/theorem_file_macro.feature",
    name = "A multi-document theorem file is verified by cargo-kani"
)]
fn kani_verifies_every_generated_harness() {}

#[scenario(
    path = "tests/features/theorem_file_macro.feature",
    name = "A multi-document theorem file compiles without Kani installed"
)]
fn a_multi_document_theorem_file_compiles_without_kani_installed() {}

#[scenario(
    path = "tests/features/theorem_file_macro.feature",
    name = "Referenced Forall and Actions types are checked during ordinary builds"
)]
fn referenced_forall_and_actions_types_are_checked_during_ordinary_builds() {}

#[scenario(
    path = "tests/features/theorem_file_macro.feature",
    name = "A missing Forall type fails ordinary compilation"
)]
fn a_missing_forall_type_fails_ordinary_compilation() {}

#[scenario(
    path = "tests/features/theorem_file_macro.feature",
    name = "A moved Actions type fails ordinary compilation"
)]
fn a_moved_actions_type_fails_ordinary_compilation() {}

#[scenario(
    path = "tests/features/theorem_file_macro.feature",
    name = "An invalid theorem file fails compilation during macro expansion"
)]
fn an_invalid_theorem_file_fails_compilation_during_macro_expansion() {}

#[scenario(
    path = "tests/features/theorem_file_macro.feature",
    name = "A theorem file without Kani evidence fails macro expansion"
)]
fn a_theorem_file_without_kani_evidence_fails_macro_expansion() {}

#[scenario(
    path = "tests/features/theorem_file_macro.feature",
    name = "A multi-document theorem file with partial Kani evidence fails macro expansion"
)]
fn a_multi_document_theorem_file_with_partial_kani_evidence_fails_macro_expansion() {}

#[test]
fn fixture_cargo_lock_acquires_without_poisoning() {
    let guard = CargoGuard::acquire();
    drop(guard);
}
