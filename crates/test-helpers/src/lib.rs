//! Shared helpers for integration and macro tests.

#[path = "../../../tests/common/mod.rs"]
mod integration;

pub use integration::{
    BARRIER_BUILD_SCRIPT, BARRIER_READY_FILE, BARRIER_RELEASE_FILE, BUILD_DISCOVERY_SOURCE,
    BUILD_SCRIPT_SOURCE, BUILD_SUITE_SOURCE, BuildLog, Env, ExpectedFragment, FIXTURE_BUILD_BOUND,
    FIXTURES_DIR, FixtureCrate, FixtureLock, FixtureName, LockPackage, LockText, MockEnv,
    PROCESS_ENVIRONMENT, PackageName, RunningBuild, SUITE_FIXTURE_LIB_RS, TRIVIAL_THEOREM,
    assert_diagnostic_failure, assert_fixture_error_contains, assert_fixture_fails,
    assert_fixture_loads, await_path, build_support_fixture, build_support_fixture_manifest,
    fixture_cargo_home, fixture_error_message, fixture_source_id, hermetic_cargo,
    hermetic_cargo_build, install_barrier, load_fixture, load_fixture_docs, load_fixture_text,
    lock_packages, precompile_barrier, seeded_lock, toml_section,
};
pub use theoremc_core::schema::StrNewtype;
