//! Shared helpers for integration and macro tests.

#[path = "../../../tests/common/mod.rs"]
mod integration;

pub use integration::{
    BUILD_SCRIPT_SOURCE, BuildLog, CommandFailure, CommandOutput, DEFAULT_FIXTURE_COMMAND_TIMEOUT,
    DEFAULT_LOCK_WAIT, Env, ExpectedFragment, FIXTURE_PREPARATION_DEADLINE, FIXTURE_TIMEOUT_ENV,
    FIXTURES_DIR, FixtureBudget, FixtureCommandError, FixtureCrate, FixtureLock,
    FixtureLockTemplate, FixtureName, FixtureOutcome, LockPackage, LockText, MockEnv,
    PROCESS_ENVIRONMENT, PackageName, SUITE_FIXTURE_LIB_RS, TEST_FIXTURE_BUDGET, TRIVIAL_THEOREM,
    assert_diagnostic_failure, assert_fixture_error_contains, assert_fixture_fails,
    assert_fixture_loads, build_dependency, build_dependency_for, build_fixture,
    build_fixture_manifest, checkout_root, ensure_shared_target_dir,
    ensure_shared_target_sources_dir, fixture_cargo_home, fixture_command_timeout,
    fixture_error_message, fixture_source_id, hermetic_cargo, load_fixture, load_fixture_docs,
    load_fixture_text, lock_packages, run_fixture_command, run_fixture_command_in,
    run_fixture_command_within, run_within_deadline, seeded_lock, toml_path, toml_path_on_windows,
    toml_section,
};

pub use theoremc_core::schema::StrNewtype;

/// Shared build corpus used by direct and Cargo boundary tests.
pub use theoremc_build::test_support;
