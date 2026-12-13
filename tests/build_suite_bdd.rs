//! Behavioural tests for Cargo build suite generation.
//!
//! These tests prove that the generated theorem suite compiles correctly
//! for empty, single-file, and multi-file theorem trees.

use std::time::{Duration, Instant};

use camino::Utf8Path;
use rstest_bdd_macros::{given, scenario, then};
use test_helpers::{
    BARRIER_READY_FILE, BARRIER_RELEASE_FILE, FIXTURE_BUILD_BOUND, FixtureCrate, FixtureLock,
    PROCESS_ENVIRONMENT, PackageName, RunningBuild, SUITE_FIXTURE_LIB_RS, TRIVIAL_THEOREM,
    await_path, build_support_fixture, install_barrier, precompile_barrier, seeded_lock,
};

fn generated_suite_contents(fixture: &FixtureCrate) -> Result<String, String> {
    fixture.generated_suite_contents()
}

/// Builds `fixture` under the shared local deadline, reaping it if it overruns.
fn bounded_build(fixture: &FixtureCrate) -> Result<(), String> {
    fixture
        .spawn_cargo_build()?
        .wait_within(FIXTURE_BUILD_BOUND)
        .map(|_| ())
}

fn assert_sorted_suite_order(contents: &str) -> Result<(), String> {
    let a = contents
        .find("theorems/a.theorem")
        .ok_or_else(|| "generated suite missing theorems/a.theorem".to_owned())?;
    let m = contents
        .find("theorems/m.theorem")
        .ok_or_else(|| "generated suite missing theorems/m.theorem".to_owned())?;
    let z = contents
        .find("theorems/z.theorem")
        .ok_or_else(|| "generated suite missing theorems/z.theorem".to_owned())?;

    if a < m && m < z {
        Ok(())
    } else {
        Err(format!(
            "generated suite order was not sorted a, m, z:\n{contents}"
        ))
    }
}

/// Precondition stub; the empty crate scenario is created in the `then` step.
#[given("a crate without a theorems directory")]
fn given_a_crate_without_a_theorems_directory() {}

#[then("the crate compiles successfully with the generated suite")]
fn then_the_crate_compiles_successfully_with_the_generated_suite() -> Result<(), String> {
    let fixture = build_support_fixture(
        "build_suite_fixture",
        SUITE_FIXTURE_LIB_RS,
        &PROCESS_ENVIRONMENT,
    )?;
    // No theorems directory created - testing empty suite case
    bounded_build(&fixture)?;
    Ok(())
}

/// Precondition stub; the single theorem scenario is created in the `then` step.
#[given("a crate with one theorem file")]
fn given_a_crate_with_one_theorem_file() {}

#[then("the single theorem is included automatically and the crate compiles")]
fn then_the_single_theorem_is_included_automatically_and_the_crate_compiles() -> Result<(), String>
{
    let fixture = build_support_fixture(
        "build_suite_fixture",
        SUITE_FIXTURE_LIB_RS,
        &PROCESS_ENVIRONMENT,
    )?;
    fixture.write(Utf8Path::new("theorems/single.theorem"), TRIVIAL_THEOREM)?;

    bounded_build(&fixture)?;
    Ok(())
}

/// Precondition stub; the multi-theorem scenario is created in the `then` step.
#[given("a crate with multiple theorem files created in non-sorted order")]
fn given_a_crate_with_multiple_theorem_files_created_in_non_sorted_order() {}

#[then("all theorems compile in deterministic suite order")]
fn then_all_theorems_compile_in_deterministic_suite_order() -> Result<(), String> {
    let fixture = build_support_fixture(
        "build_suite_fixture",
        SUITE_FIXTURE_LIB_RS,
        &PROCESS_ENVIRONMENT,
    )?;
    // Create theorems in non-sorted order (z, a, m)
    fixture.write(Utf8Path::new("theorems/z.theorem"), TRIVIAL_THEOREM)?;
    fixture.write(Utf8Path::new("theorems/a.theorem"), TRIVIAL_THEOREM)?;
    fixture.write(Utf8Path::new("theorems/m.theorem"), TRIVIAL_THEOREM)?;

    bounded_build(&fixture)?;
    assert_sorted_suite_order(&generated_suite_contents(&fixture)?)?;
    Ok(())
}

#[scenario(
    path = "tests/features/build_suite.feature",
    name = "An empty crate still compiles with generated suite wiring"
)]
fn an_empty_crate_still_compiles_with_generated_suite_wiring() {}

#[scenario(
    path = "tests/features/build_suite.feature",
    name = "A single theorem file is included automatically"
)]
fn a_single_theorem_file_is_included_automatically() {}

#[scenario(
    path = "tests/features/build_suite.feature",
    name = "Multiple theorem files compile in deterministic suite order"
)]
fn multiple_theorem_files_compile_in_deterministic_suite_order() {}

/// Builds a fixture whose only theorem is `theorems/<name>.theorem`.
fn fixture_with_theorem(name: &str) -> Result<FixtureCrate, String> {
    let fixture = build_support_fixture(
        "build_suite_fixture",
        SUITE_FIXTURE_LIB_RS,
        &PROCESS_ENVIRONMENT,
    )?;
    fixture.write(
        Utf8Path::new(&format!("theorems/{name}.theorem")),
        TRIVIAL_THEOREM,
    )?;
    Ok(fixture)
}

/// Requires every fixture to build into the warm target, resolve from one
/// shared Cargo home outside its own directory, and start from the seeded
/// template lock.
fn require_shared_target_and_lock(fixtures: &[&FixtureCrate]) -> Result<(), String> {
    let Some(first) = fixtures.first() else {
        return Err("at least one fixture is required".to_owned());
    };
    let shared = first
        .target_dir()
        .as_str()
        .ends_with("theoremc-fixture-builds")
        && fixtures
            .iter()
            .all(|fixture| fixture.target_dir() == first.target_dir());
    if !shared {
        return Err(format!(
            "fixtures must share the warm target, got {:?}",
            fixtures
                .iter()
                .map(|fixture| fixture.target_dir().as_str())
                .collect::<Vec<_>>(),
        ));
    }
    for fixture in fixtures {
        if fixture.cargo_home() != first.cargo_home() {
            return Err(format!(
                "fixtures must resolve from one shared Cargo home, got {} and {}",
                first.cargo_home(),
                fixture.cargo_home()
            ));
        }
        if fixture.cargo_home().starts_with(fixture.manifest_dir()) {
            return Err(format!(
                "{} must not keep its Cargo home in its own temporary directory",
                fixture.package_name()
            ));
        }
        require_seeded_lock(fixture)?;
    }
    Ok(())
}

/// Requires `fixture` to start from the build-support template's lock, with
/// only the template's root entry renamed.
fn require_seeded_lock(fixture: &FixtureCrate) -> Result<(), String> {
    let lock = fixture.read_to_string(Utf8Path::new("Cargo.lock"))?;
    let expected = seeded_lock(
        FixtureLock::BuildSupport,
        PackageName(fixture.package_name()),
    )?;
    if lock != expected {
        return Err(format!(
            "{} must start from the build-support template lock with only its root renamed",
            fixture.package_name()
        ));
    }
    if lock.contains("name = \"build_support_fixture\"") {
        return Err("the template's own root name must not survive in a fixture lock".to_owned());
    }
    Ok(())
}

/// Requires `suite` to mention its own theorem and not the other fixture's.
fn require_only_own_theorem(suite: &str, own: &str, other: &str) -> Result<(), String> {
    if suite.contains(own) && !suite.contains(other) {
        Ok(())
    } else {
        Err(format!("the {own} suite read another fixture's:\n{suite}"))
    }
}

/// Fixtures that declare the same package name still keep their artefacts
/// apart in the shared target directory: each reads only its own suite.
#[test]
fn fixtures_sharing_a_target_read_only_their_own_generated_suite() -> Result<(), String> {
    let first = fixture_with_theorem("only_first")?;
    let second = fixture_with_theorem("only_second")?;
    require_shared_target_and_lock(&[&first, &second])?;

    bounded_build(&first)?;
    bounded_build(&second)?;

    require_only_own_theorem(
        &generated_suite_contents(&first)?,
        "only_first",
        "only_second",
    )?;
    require_only_own_theorem(
        &generated_suite_contents(&second)?,
        "only_second",
        "only_first",
    )
}

/// A frozen build pointed at a Cargo home the fetch step never populated fails
/// at once, with Cargo's offline diagnostic, instead of waiting on a lock.
///
/// The fixture's own home is populated by `make fetch`, so a shared home would
/// hide the missing dependency behind the package-cache lock. Pointing the
/// build at an empty home is what makes the failure observable.
#[test]
fn an_unfetched_fixture_fails_fast_with_the_offline_diagnostic() -> Result<(), String> {
    let fixture = fixture_with_theorem("unfetched")?;
    let empty_dir = tempfile::tempdir().map_err(|error| error.to_string())?;
    let empty_home = Utf8Path::from_path(empty_dir.path())
        .ok_or_else(|| "temp dir path is not valid UTF-8".to_owned())?;

    let error = fixture
        .cargo_build_log_in(empty_home)
        .err()
        .ok_or_else(|| "a frozen build must not resolve from an empty Cargo home".to_owned())?;

    // Both fragments are Cargo's own: the resolution failure names the crate
    // the fetch step would have provided, and the note names offline mode.
    for fragment in ["no matching package named", "offline mode"] {
        if !error.contains(fragment) {
            return Err(format!(
                "expected the offline diagnostic to contain {fragment:?}, got:\n{error}"
            ));
        }
    }
    Ok(())
}

/// Requires the fixture's build script to reach its release barrier.
///
/// Readiness is written by the child, so once it is observed the build cannot
/// finish until the test releases it. That is stronger than polling process
/// state, where the child may exit immediately after any observation.
fn require_barrier_ready(builder: &FixtureCrate) -> Result<(), String> {
    await_path(
        builder,
        Utf8Path::new(BARRIER_READY_FILE),
        std::time::Duration::from_secs(120),
        std::time::Duration::from_millis(50),
    )
}

/// Waits until `build` reports Cargo's shared build-directory lock wait.
///
/// The message proves the second invocation reached the lock the first holds;
/// without it, the two builds might merely have run one after the other.
fn require_lock_wait(build: &RunningBuild) -> Result<(), String> {
    let deadline = Instant::now() + Duration::from_secs(300);
    while Instant::now() < deadline {
        if build.is_waiting_for_build_lock()? {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    Err("the second build never reported the shared build-directory lock wait, so contention was not established".to_owned())
}

/// Two nested Cargo invocations share the warm target's build-directory lock.
///
/// The first build is held inside its build script by the child-controlled
/// barrier, which keeps the lock. The second is started afterwards and must
/// report the lock wait before the first is released, so the test proves
/// contention rather than assuming it. Both waits are bounded, and each fixture
/// must still read only its own suite.
#[test]
fn concurrent_fixture_builds_share_the_target_without_crossing_suites() -> Result<(), String> {
    let first = build_support_fixture(
        "concurrent_first_fixture",
        SUITE_FIXTURE_LIB_RS,
        &PROCESS_ENVIRONMENT,
    )?;
    install_barrier(&first)?;
    first.write(
        Utf8Path::new("theorems/concurrent_first.theorem"),
        TRIVIAL_THEOREM,
    )?;
    let second = fixture_with_theorem("concurrent_second")?;
    // A third fixture is built and read first; its root is dropped while both
    // measured builds are active, so this test also exercises sibling clean-up.
    let sibling = fixture_with_theorem("concurrent_dropped")?;
    require_shared_target_and_lock(&[&first, &second, &sibling])?;
    bounded_build(&sibling)?;
    require_only_own_theorem(
        &generated_suite_contents(&sibling)?,
        "concurrent_dropped",
        "concurrent_second",
    )?;

    precompile_barrier(&first, FIXTURE_BUILD_BOUND)?;
    // The warm build left the crate fresh; touch a rerun-if-changed input so the
    // measured build runs the barrier script again.
    first.write_with_advanced_mtime(
        Utf8Path::new("theorems/concurrent_first.theorem"),
        TRIVIAL_THEOREM,
    )?;

    let first_build = first.spawn_cargo_build()?;
    // A build that dies before reaching its barrier must report its own command,
    // fixture and captured output, not a bare "never reached it" timeout.
    if let Err(reason) = await_path(
        &first,
        Utf8Path::new(BARRIER_READY_FILE),
        Duration::from_secs(120),
        Duration::from_millis(50),
    ) {
        return Err(first_build.abort(&reason));
    }
    let second_build = second.spawn_cargo_build()?;
    if let Err(reason) = require_lock_wait(&second_build) {
        let first_reason = first_build.abort("released after the contention check failed");
        return Err(second_build.abort(&format!("{reason}; {first_reason}")));
    }
    // Both measured builds are now active: the first holds the lock inside its
    // script, and the second waits for it. Removing the sibling's root here is
    // the clean-up-during-a-build half of the regression.
    drop(sibling);
    first.write(Utf8Path::new(BARRIER_RELEASE_FILE), "release")?;

    first_build.wait_within(FIXTURE_BUILD_BOUND)?;
    second_build.wait_within(FIXTURE_BUILD_BOUND)?;
    require_only_own_theorem(
        &generated_suite_contents(&first)?,
        "concurrent_first",
        "concurrent_second",
    )?;
    require_only_own_theorem(
        &generated_suite_contents(&second)?,
        "concurrent_second",
        "concurrent_first",
    )
}

/// A sibling build and clean-up must not disturb another fixture's suite.
///
/// This is the real-Cargo shape reported in issue #143: two nested builds share
/// the warm target's build-directory lock, and one fixture's source root
/// disappears while the other build is still running. The atomic suffix
/// reservation and the per-fixture temporary root must keep both suites intact.
#[test]
fn a_sibling_build_and_clean_up_do_not_disturb_another_fixtures_suite() -> Result<(), String> {
    // Warm the shared target once before the measured pair, so the test measures
    // isolation rather than the first compilation of the shared dependencies.
    let warmup = fixture_with_theorem("sibling_warmup")?;
    bounded_build(&warmup)?;
    drop(warmup);

    let sibling = fixture_with_theorem("sibling_dropped")?;

    // The builder's build script signals readiness and then blocks. Dropping the
    // sibling after that signal means the clean-up provably runs while the build
    // is in progress, not merely observed to be so.
    let builder = build_support_fixture(
        "build_suite_fixture",
        SUITE_FIXTURE_LIB_RS,
        &PROCESS_ENVIRONMENT,
    )?;
    install_barrier(&builder)?;
    builder.write(
        Utf8Path::new("theorems/sibling_kept.theorem"),
        TRIVIAL_THEOREM,
    )?;
    // Check the copied lock before any build, because Cargo rewrites a fixture's
    // lock while resolving it.
    require_shared_target_and_lock(&[&builder, &sibling])?;

    // Compile the barrier script before measuring readiness, so the deadline
    // bounds the barrier wait rather than the compiler.
    precompile_barrier(&builder, FIXTURE_BUILD_BOUND)?;
    // The warm build left the crate fresh; touch a rerun-if-changed input so the
    // measured build runs the barrier script again.
    builder.write_with_advanced_mtime(
        Utf8Path::new("theorems/sibling_kept.theorem"),
        TRIVIAL_THEOREM,
    )?;

    bounded_build(&sibling)?;
    require_only_own_theorem(
        &generated_suite_contents(&sibling)?,
        "sibling_dropped",
        "sibling_kept",
    )?;

    let builder_build = builder.spawn_cargo_build()?;
    if let Err(reason) = require_barrier_ready(&builder) {
        return Err(builder_build.abort(&reason));
    }
    drop(sibling);
    builder.write(Utf8Path::new(BARRIER_RELEASE_FILE), "release")?;
    builder_build.wait_within(FIXTURE_BUILD_BOUND)?;
    require_only_own_theorem(
        &generated_suite_contents(&builder)?,
        "sibling_kept",
        "sibling_dropped",
    )
}
