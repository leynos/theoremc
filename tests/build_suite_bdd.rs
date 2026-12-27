//! Behavioural tests for Cargo build suite generation.
//!
//! These tests prove that the generated theorem suite compiles correctly
//! for empty, single-file, and multi-file theorem trees.

use camino::Utf8Path;
use rstest_bdd_macros::{given, scenario, then};
use test_helpers::{
    FixtureCrate, FixtureLockTemplate, PROCESS_ENVIRONMENT, PackageName, SUITE_FIXTURE_LIB_RS,
    TRIVIAL_THEOREM, build_support_fixture, seeded_lock,
};

fn generated_suite_contents(fixture: &FixtureCrate) -> Result<String, String> {
    fixture.generated_suite_contents()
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
    fixture.cargo_build()?;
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

    fixture.cargo_build()?;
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

    fixture.cargo_build()?;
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

/// Requires both fixtures to build into the warm target.
fn require_shared_target([first, second]: [&FixtureCrate; 2]) -> Result<(), String> {
    let shared = first.target_dir() == second.target_dir()
        && first
            .target_dir()
            .as_str()
            .ends_with("theoremc-fixture-builds");
    if shared {
        Ok(())
    } else {
        Err(format!(
            "fixtures must share the warm target, got {} and {}",
            first.target_dir(),
            second.target_dir()
        ))
    }
}

/// Requires both fixtures to resolve from one Cargo home, outside their own
/// temporary directories.
fn require_shared_cargo_home(fixtures: [&FixtureCrate; 2]) -> Result<(), String> {
    let [first, second] = fixtures;
    if first.cargo_home() != second.cargo_home() {
        return Err(format!(
            "fixtures must resolve from one shared Cargo home, got {} and {}",
            first.cargo_home(),
            second.cargo_home()
        ));
    }
    // A home inside the fixture's own temporary directory would be cold for
    // every fixture, which is the cost this home exists to avoid.
    fixtures
        .into_iter()
        .find(|fixture| fixture.cargo_home().starts_with(fixture.manifest_dir()))
        .map_or(Ok(()), |fixture| {
            Err(format!(
                "{} must not keep its Cargo home in its own temporary directory",
                fixture.package_name()
            ))
        })
}

/// Requires `fixture` to start from the build-support template's lock, with
/// only the template's root entry renamed.
fn require_seeded_lock(fixture: &FixtureCrate) -> Result<(), String> {
    let lock = fixture.read_to_string(Utf8Path::new("Cargo.lock"))?;
    let expected = seeded_lock(
        FixtureLockTemplate::BuildSupport,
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
fn require_only_own_theorem(reader: SuiteReader<'_>) -> Result<(), String> {
    if reader.suite.contains(reader.own) && !reader.suite.contains(reader.other) {
        Ok(())
    } else {
        Err(format!(
            "the {} suite read another fixture's:\n{}",
            reader.own, reader.suite
        ))
    }
}

/// The suite under test and the two fixture names it is checked against.
///
/// Grouping the three strings keeps each helper taking one typed value rather
/// than several interchangeable `&str` parameters, so a caller cannot pass the
/// suite where a name belongs.
#[derive(Clone, Copy)]
struct SuiteReader<'a> {
    /// The generated suite to inspect.
    suite: &'a str,
    /// The fixture whose theorems the suite should contain.
    own: &'a str,
    /// The other fixture's name, which must be absent.
    other: &'a str,
}

/// The two fixture names a shared-target check compares.
#[derive(Clone, Copy)]
struct FixturePair<'a> {
    /// The fixture whose artefacts are being checked.
    own: &'a str,
    /// The other fixture sharing the target.
    other: &'a str,
}

/// Requires the second build to have compiled nothing but its own package.
///
/// A warm shared target reports `Compiling` only for the units it had to build.
/// The fixture's dependencies — the registry crates and the checkout's
/// build-support crate — must already be fresh, so the only package named is the
/// fixture's own `fx_` crate. A registry package in this list means the shared
/// target was not reused; a different `fx_` package means two fixtures shared a
/// name.
fn require_only_own_package(
    log: &test_helpers::BuildLog,
    names: FixturePair<'_>,
) -> Result<(), String> {
    let FixturePair { own, other } = names;
    log.require_complete()?;
    let compiled = log.compiled_packages();
    if compiled.is_empty() {
        return Err(format!(
            "the build log reports no `Compiling` line, so reuse is unproven:\n{}",
            log.as_str()
        ));
    }
    let foreign: Vec<&str> = compiled
        .iter()
        .map(String::as_str)
        .filter(|name| *name != own)
        .collect();
    if foreign.is_empty() {
        return Ok(());
    }
    Err(format!(
        concat!(
            "the second fixture build recompiled {foreign:?}; it may report only {own} ",
            "(the other fixture is {other}), got:\n{}",
        ),
        log.as_str(),
        foreign = foreign,
        own = own,
        other = other,
    ))
}

/// Fixtures that declare the same package name still keep their artefacts
/// apart in the shared target directory: each reads only its own suite, and the
/// second build compiles only its own package.
#[test]
fn fixtures_sharing_a_target_read_only_their_own_generated_suite() -> Result<(), String> {
    let first = fixture_with_theorem("only_first")?;
    let second = fixture_with_theorem("only_second")?;
    let fixtures = [&first, &second];
    require_shared_target(fixtures)?;
    require_shared_cargo_home(fixtures)?;
    for fixture in fixtures {
        require_seeded_lock(fixture)?;
    }

    first.cargo_build_log()?;
    let second_log = second.cargo_build_log()?;
    require_only_own_package(
        &second_log,
        FixturePair {
            own: second.package_name(),
            other: first.package_name(),
        },
    )?;

    require_only_own_theorem(SuiteReader {
        suite: &generated_suite_contents(&first)?,
        own: "only_first",
        other: "only_second",
    })?;
    require_only_own_theorem(SuiteReader {
        suite: &generated_suite_contents(&second)?,
        own: "only_second",
        other: "only_first",
    })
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

/// Warms the build-support fixture graph before the timed tests run.
///
/// The `build_discovery_bdd`, `build_suite_bdd`, fixture cache and fixture
/// cache suites all build that graph into the shared fixture target.
/// `.config/nextest.toml` gives it priority in the fixture test group, so it
/// finishes before any of them starts.
#[test]
fn nested_fixture_preparation() -> Result<(), String> {
    build_support_fixture(
        "build_suite_preparation",
        SUITE_FIXTURE_LIB_RS,
        &PROCESS_ENVIRONMENT,
    )?
    .prepare_build()
}
