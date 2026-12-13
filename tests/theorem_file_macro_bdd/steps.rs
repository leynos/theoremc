//! Step bindings and theorem fixtures for `theorem_file_macro_bdd`.
//!
//! The scenario declarations stay in the crate root; these bindings own the
//! fixture documents and the assertions each step makes. Keeping them apart
//! holds both files inside the 400-line limit.

use std::time::Instant;

use test_helpers::FixtureBudget;

use super::fixture_crate::{
    ConsumerCfgRegistration, FIXTURE_LIB_RS, TheoremFixtureSpec, run_fixture_build,
    run_fixture_build_denying_warnings, run_valid_fixture_build,
};
use super::referenced_type_fixtures::{
    EMPTY_TYPES_LIB_RS, ExpectedBuildFailure, MISSING_FORALL_TYPE_THEOREM,
    MOVED_ACTION_TYPE_LIB_RS, MOVED_ACTION_TYPE_THEOREM, REFERENCED_TYPES_LIB_RS,
    REFERENCED_TYPES_THEOREM,
};
use rstest_bdd_macros::{given, then};

use super::{
    INVALID_THEOREM, MISSING_KANI_EVIDENCE_THEOREM, PARTIAL_KANI_EVIDENCE_THEOREM,
    VALID_MULTI_THEOREM, VALID_SINGLE_THEOREM,
};

/// Establishes the fixture containing one valid theorem file.
#[given("a fixture crate with one valid theorem file")]
fn given_a_fixture_crate_with_one_valid_theorem_file() {}

/// Checks that the fixture builds without enabling any Kani items.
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
        &FixtureBudget::start(Instant::now()),
    )
    .map_err(|error| error.to_string())
}

/// Checks the strict consumer with warnings denied and `cfg(kani)` registered.
#[then("the fixture crate builds with warnings denied and cfg(kani) registered")]
fn then_the_fixture_crate_builds_with_warnings_denied_and_cfg_kani_registered() -> Result<(), String>
{
    build_strict_warning_consumer(ConsumerCfgRegistration::Registered)
}

/// Checks the strict consumer with warnings denied and `cfg(kani)` unregistered.
#[then("the fixture crate builds with warnings denied and cfg(kani) unregistered")]
fn then_the_fixture_crate_builds_with_warnings_denied_and_cfg_kani_unregistered()
-> Result<(), String> {
    build_strict_warning_consumer(ConsumerCfgRegistration::Unregistered)
}

/// Checks the harness listing, skipping the scenario when Kani is absent.
#[given("a fixture crate with one valid multi-document theorem file")]
fn given_a_fixture_crate_with_one_valid_multi_document_theorem_file() {}

/// Checks that every generated theorem entry builds without Kani.
#[then("the fixture crate builds all generated theorem entries without a Kani dependency")]
fn then_the_fixture_crate_builds_all_generated_theorem_entries_without_a_kani_dependency()
-> Result<(), String> {
    run_valid_fixture_build(&TheoremFixtureSpec {
        path: "theorems/multi.theorem",
        content: VALID_MULTI_THEOREM,
    })
}

/// Establishes the fixture containing one invalid theorem file.
#[given("a fixture crate with one invalid theorem file")]
fn given_a_fixture_crate_with_one_invalid_theorem_file() {}

/// Establishes the fixture whose theorem omits its Kani evidence.
#[given("a fixture crate with one theorem file missing Kani evidence")]
fn given_a_fixture_crate_with_one_theorem_file_missing_kani_evidence() {}

/// Establishes the fixture whose multi-document theorem omits one evidence block.
#[given("a fixture crate with a multi-document theorem file missing one Kani evidence block")]
fn given_a_fixture_crate_with_a_multi_document_theorem_file_missing_one_kani_evidence_block() {}

/// Establishes the fixture whose theorem entries declare types.
#[given("a fixture crate with declared theorem types")]
fn given_a_fixture_crate_with_declared_theorem_types() {}

/// Checks that referenced type probes build without Kani.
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
    .map_err(|error| error.to_string())
}

/// Establishes the fixture whose `Forall` type is missing.
#[given("a fixture crate with a missing Forall type")]
fn given_a_fixture_crate_with_a_missing_forall_type() {}

/// Checks the diagnostic for a missing `Forall` type.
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

/// Establishes the fixture whose `Actions` type moved.
#[given("a fixture crate with a moved Actions type")]
fn given_a_fixture_crate_with_a_moved_actions_type() {}

/// Checks the diagnostic for a moved `Actions` type.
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

/// Asserts the expected fixture build failure against its library target.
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
    let diagnostic = super::fixture_crate::completed_build_failure(build_error)?;
    for fragment in expected.expected_fragments {
        if !diagnostic.contains(fragment) {
            return Err(format!(
                "expected build failure to contain {fragment:?}, got:\n{diagnostic}"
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

/// Checks the actionable theorem diagnostic.
#[then("compiling the fixture crate fails with an actionable theorem diagnostic")]
fn then_compiling_the_fixture_crate_fails_with_an_actionable_theorem_diagnostic()
-> Result<(), String> {
    assert_failing_theorem_fixture(&INVALID_THEOREM_CASE)
}

/// Checks the diagnostic for missing Kani evidence.
#[then("compiling the fixture crate fails with a missing Kani evidence diagnostic")]
fn then_compiling_the_fixture_crate_fails_with_a_missing_kani_evidence_diagnostic()
-> Result<(), String> {
    assert_failing_theorem_fixture(&MISSING_KANI_CASE)
}

/// Checks the diagnostic for partial Kani evidence.
#[then("compiling the fixture crate fails with the partial Kani evidence diagnostic")]
fn then_compiling_the_fixture_crate_fails_with_the_partial_kani_evidence_diagnostic()
-> Result<(), String> {
    assert_failing_theorem_fixture(&PARTIAL_KANI_CASE)
}
