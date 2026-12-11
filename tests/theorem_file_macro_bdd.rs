//! Behavioural tests for real `theorem_file!` proc-macro expansion.

use rstest_bdd_macros::{given, scenario, then};

/// Cargo process helpers used by the fixture crate module and BDD steps.
#[path = "theorem_file_macro_bdd/cargo_runner.rs"]
mod cargo_runner;
/// Temporary crate builder that lets these BDD scenarios compile real macros.
#[path = "theorem_file_macro_bdd/fixture_crate.rs"]
mod fixture_crate;
/// Kani-dependent steps and their skip policy.
#[path = "theorem_file_macro_bdd/kani_steps.rs"]
mod kani_steps;
/// Fixture inputs for referenced-type macro scenarios.
#[path = "theorem_file_macro_bdd/referenced_type_fixtures.rs"]
mod referenced_type_fixtures;

use fixture_crate::{
    FIXTURE_LIB_RS, TheoremFixtureSpec, completed_build_failure, run_fixture_build,
    run_valid_fixture_build,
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
    .map_err(|error| error.to_string())
}

#[given("a fixture crate with a missing Forall type")]
fn given_a_fixture_crate_with_a_missing_forall_type() {}

/// The expected failure of the missing-Forall-type fixture.
const MISSING_FORALL_TYPE_FAILURE: ExpectedBuildFailure<'static> = ExpectedBuildFailure {
    lib_rs: EMPTY_TYPES_LIB_RS,
    theorem_path: "theorems/missing-forall-type.theorem",
    theorem_content: MISSING_FORALL_TYPE_THEOREM,
    unexpected_success_msg: "theorem with missing Forall type unexpectedly compiled",
    expected_fragments: &[
        "cannot find type `MissingAccount` in the crate root",
        "MissingAccount",
    ],
};

#[then("compiling the fixture crate fails with a missing Forall type diagnostic")]
fn then_compiling_the_fixture_crate_fails_with_a_missing_forall_type_diagnostic()
-> Result<(), String> {
    assert_fixture_build_fails_with_lib(&MISSING_FORALL_TYPE_FAILURE)
}

#[given("a fixture crate with a moved Actions type")]
fn given_a_fixture_crate_with_a_moved_actions_type() {}

/// The expected failure of the moved-Actions-type fixture.
const MOVED_ACTION_TYPE_FAILURE: ExpectedBuildFailure<'static> = ExpectedBuildFailure {
    lib_rs: MOVED_ACTION_TYPE_LIB_RS,
    theorem_path: "theorems/moved-action-type.theorem",
    theorem_content: MOVED_ACTION_TYPE_THEOREM,
    unexpected_success_msg: "theorem with moved Actions type unexpectedly compiled",
    expected_fragments: &["could not find `old` in the crate root", "old"],
};

#[then("compiling the fixture crate fails with a moved Actions type diagnostic")]
fn then_compiling_the_fixture_crate_fails_with_a_moved_actions_type_diagnostic()
-> Result<(), String> {
    assert_fixture_build_fails_with_lib(&MOVED_ACTION_TYPE_FAILURE)
}

fn assert_fixture_build_fails_with_lib(expected: &ExpectedBuildFailure<'_>) -> Result<(), String> {
    let failure = run_fixture_build(
        expected.lib_rs,
        &TheoremFixtureSpec {
            path: expected.theorem_path,
            content: expected.theorem_content,
        },
    )
    .err()
    .ok_or_else(|| expected.unexpected_success_msg.to_owned())?;
    let build_error = completed_build_failure(failure)?;
    for fragment in expected.expected_fragments {
        if !build_error.contains(fragment) {
            return Err(format!(
                "expected build failure to contain {fragment:?}, got:\n{build_error}"
            ));
        }
    }
    Ok(())
}

/// The expected failure of the actionable-theorem fixture.
const INVALID_THEOREM_FAILURE: ExpectedBuildFailure<'static> = ExpectedBuildFailure {
    lib_rs: FIXTURE_LIB_RS,
    theorem_path: "theorems/invalid.theorem",
    theorem_content: INVALID_THEOREM,
    unexpected_success_msg: "invalid theorem fixture unexpectedly compiled",
    expected_fragments: &["theorems/invalid.theorem", "About must be non-empty"],
};

#[then("compiling the fixture crate fails with an actionable theorem diagnostic")]
fn then_compiling_the_fixture_crate_fails_with_an_actionable_theorem_diagnostic()
-> Result<(), String> {
    assert_fixture_build_fails_with_lib(&INVALID_THEOREM_FAILURE)
}

/// The expected failure of the missing-Kani-evidence fixture.
const MISSING_KANI_EVIDENCE_FAILURE: ExpectedBuildFailure<'static> = ExpectedBuildFailure {
    lib_rs: FIXTURE_LIB_RS,
    theorem_path: "theorems/missing-kani.theorem",
    theorem_content: MISSING_KANI_EVIDENCE_THEOREM,
    unexpected_success_msg: "theorem without Kani evidence unexpectedly compiled",
    expected_fragments: &[
        "MissingKaniMacro",
        "does not declare required `Evidence.kani` configuration",
    ],
};

#[then("compiling the fixture crate fails with a missing Kani evidence diagnostic")]
fn then_compiling_the_fixture_crate_fails_with_a_missing_kani_evidence_diagnostic()
-> Result<(), String> {
    assert_fixture_build_fails_with_lib(&MISSING_KANI_EVIDENCE_FAILURE)
}

/// The expected failure of the partial-Kani-evidence fixture.
const PARTIAL_KANI_EVIDENCE_FAILURE: ExpectedBuildFailure<'static> = ExpectedBuildFailure {
    lib_rs: FIXTURE_LIB_RS,
    theorem_path: "theorems/partial-kani.theorem",
    theorem_content: PARTIAL_KANI_EVIDENCE_THEOREM,
    unexpected_success_msg: "multi-document theorem with partial Kani evidence unexpectedly compiled",
    expected_fragments: &[
        "PartialKaniMacro",
        "does not declare required `Evidence.kani` configuration",
    ],
};

#[then("compiling the fixture crate fails with the partial Kani evidence diagnostic")]
fn then_compiling_the_fixture_crate_fails_with_the_partial_kani_evidence_diagnostic()
-> Result<(), String> {
    assert_fixture_build_fails_with_lib(&PARTIAL_KANI_EVIDENCE_FAILURE)
}

#[scenario(
    path = "tests/features/theorem_file_macro.feature",
    name = "A valid theorem file compiles without Kani installed"
)]
fn a_valid_theorem_file_compiles_without_kani_installed() {}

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
