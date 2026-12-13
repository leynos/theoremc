//! Shared test helpers for integration tests.

use derive_more::{From, Into};
use the_newtype::Newtype;
mod build_log;
mod build_support_fixture;
mod build_support_manifest;
mod command_run;
mod fixture_barrier;
mod fixture_build;
mod fixture_cleanup;
mod fixture_crate;
mod fixture_inspection;
mod fixture_isolation;
mod fixture_logs;
mod fixture_running_build;
mod hermetic_cargo;
mod io_context;
mod lock_file;
mod schema_fixtures;
mod suite_layout;

pub use build_log::{BuildLog, toml_section};
pub use build_support_fixture::{
    SUITE_FIXTURE_LIB_RS, build_support_fixture, build_support_fixture_manifest,
};
pub use fixture_barrier::{
    BARRIER_BUILD_SCRIPT, BARRIER_READY_FILE, BARRIER_RELEASE_FILE, await_path, install_barrier,
    precompile_barrier,
};
pub use fixture_build::FIXTURE_BUILD_BOUND;
pub use fixture_crate::{
    BUILD_DISCOVERY_SOURCE, BUILD_SCRIPT_SOURCE, BUILD_SUITE_SOURCE, FixtureCrate, TRIVIAL_THEOREM,
};
pub use fixture_isolation::{
    Env, FixtureLock, MockEnv, PROCESS_ENVIRONMENT, fixture_cargo_home, seeded_lock,
};
pub use fixture_running_build::RunningBuild;
pub use hermetic_cargo::{hermetic_cargo, hermetic_cargo_build};
pub use lock_file::{LockPackage, LockText, PackageName, lock_packages};
pub use schema_fixtures::{
    FIXTURES_DIR, assert_diagnostic_failure, assert_fixture_error_contains, assert_fixture_fails,
    assert_fixture_loads, fixture_error_message, fixture_source_id, load_fixture,
    load_fixture_docs, load_fixture_text,
};

/// Identifies a fixture file under `tests/fixtures/`.
///
/// The constructor and accessor come from
/// [`theoremc_core::schema::StrNewtype`]; the trait is
/// re-exported through `test_helpers` so integration binaries can import it
/// alongside this type.
///
/// These two methods were `pub const fn` before the trait existed. Routing
/// them through `StrNewtype` gives up `const`-callability, because a blanket
/// trait method cannot be `const` (trait `const fn` is unstable and `const
/// Trait` for the bound is unstable too). No `const`, `static`, `const fn`,
/// array-length, or const-generic context in this workspace constructs or
/// reads either wrapper, and `test-helpers` is a workspace-internal path
/// dependency rather than a published crate, so the capability is unused and
/// unobservable here. If that ever changes, restore an inherent `const` pair
/// on the affected wrapper — the precedent recorded for the const-capable
/// siblings in `docs/theoremc-design.md` §6.7.11 — rather than giving up the
/// deduplication for the other wrappers.
#[derive(Debug, Clone, Copy, Newtype, From, Into)]
pub struct FixtureName<'a>(&'a str);

/// Identifies an expected substring in fixture diagnostics or build logs.
///
/// Shares [`theoremc_core::schema::StrNewtype`] with [`FixtureName`] rather
/// than repeating the `new`/`as_str` pair, and gives up `const`-callability on
/// the same terms documented above.
#[derive(Debug, Clone, Copy, Newtype, From, Into)]
pub struct ExpectedFragment<'a>(&'a str);
