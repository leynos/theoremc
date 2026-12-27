//! Behavioural tests for real `theorem_file!` proc-macro expansion.

use rstest_bdd_macros::scenario;

/// Cargo process helpers used by the fixture crate module and BDD steps.
#[path = "theorem_file_macro_bdd/cargo_runner.rs"]
mod cargo_runner;
/// Temporary crate builder that lets these BDD scenarios compile real macros.
#[path = "theorem_file_macro_bdd/fixture_crate.rs"]
mod fixture_crate;
/// Fixture inputs for referenced-type macro scenarios.
#[path = "theorem_file_macro_bdd/referenced_type_fixtures.rs"]
mod referenced_type_fixtures;
/// Composition of the child build's inherited `rustc` flags.
#[path = "theorem_file_macro_bdd/rustflags.rs"]
mod rustflags;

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

/// Kani-dependent steps and their skip policy.
#[path = "theorem_file_macro_bdd/kani_steps.rs"]
mod kani_steps;
/// Step bindings that build and assert against real fixture crates.
#[path = "theorem_file_macro_bdd/steps.rs"]
mod steps;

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

/// Warms the fixture builds before the timed scenarios run.
///
/// `.config/nextest.toml` gives it priority in the fixture test group, so it
/// finishes before any scenario starts.
#[test]
fn nested_fixture_preparation() -> Result<(), String> {
    let fixture = fixture_crate::FixtureCrate::new(fixture_crate::FIXTURE_LIB_RS)?;
    fixture.prepare(&test_helpers::PROCESS_ENVIRONMENT)
}
