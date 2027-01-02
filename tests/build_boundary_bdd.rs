//! Real Cargo parity and adopter checks for the reusable build boundary.
use camino::Utf8Path;
use cap_std::{ambient_authority, fs_utf8::Dir};
use rstest_bdd_macros::{given, scenario, then, when};
use std::cell::RefCell;
use test_helpers::{
    FixtureCrate, FixtureLockTemplate, PROCESS_ENVIRONMENT, SUITE_FIXTURE_LIB_RS, TRIVIAL_THEOREM,
    build_fixture, checkout_root,
    test_support::{CORPUS, materialize},
    toml_path,
};

/// Includes generated calls through the real theorem macro.
const ADOPTER_LIB: &str = concat!(
    "//! Downstream theorem integration.\n",
    "#[cfg(theoremc_has_theorems)] use theoremc::theorem_file;\n",
    "include!(concat!(env!(\"OUT_DIR\"), \"/theorem_suite.rs\"));\n",
);

/// Creates the same dependency graph as the committed adopter lock.
fn adopter() -> Result<FixtureCrate, String> {
    let path = toml_path(&checkout_root());
    let manifest = format!(
        concat!(
            "[package]\nname=\"adopter\"\nversion=\"0.1.0\"\nedition=\"2024\"\n",
            "[workspace]\n[dependencies]\ntheoremc={{path={path}}}\n",
            "[build-dependencies]\ntheoremc={{path={path}}}\n"
        ),
        path = path
    );
    let fixture = FixtureCrate::new(
        &manifest,
        ADOPTER_LIB,
        FixtureLockTemplate::Adopter,
        &PROCESS_ENVIRONMENT,
    )?;
    fixture.write(
        Utf8Path::new("build.rs"),
        include_str!("fixtures/adopter_fixture/build.rs"),
    )?;
    Ok(fixture)
}

/// Decode only this package's build-script event, retaining malformed-event errors.
fn build_directory(message: &serde_json::Value, package: &str) -> Result<Option<String>, String> {
    if message.get("reason").and_then(serde_json::Value::as_str) != Some("build-script-executed") {
        return Ok(None);
    }
    let id = message
        .get("package_id")
        .and_then(serde_json::Value::as_str)
        .ok_or("missing package id")?;
    if !id.contains(&format!("#{package}@")) {
        return Ok(None);
    }
    message
        .get("out_dir")
        .and_then(serde_json::Value::as_str)
        .map(|path| Some(path.to_owned()))
        .ok_or_else(|| "missing OUT_DIR".to_owned())
}

/// Require exactly one build-script event belonging to the fixture.
fn invocation_directory(package: &str, messages: &str) -> Result<String, String> {
    let mut directories = Vec::new();
    for line in messages.lines().filter(|line| line.starts_with('{')) {
        let message: serde_json::Value =
            serde_json::from_str(line).map_err(|error| error.to_string())?;
        if let Some(directory) = build_directory(&message, package)? {
            directories.push(directory);
        }
    }
    let [directory] = directories.as_slice() else {
        return Err(format!(
            "expected one build-script invocation, got {directories:?}"
        ));
    };
    Ok(directory.clone())
}

/// Accept one stdout capture across the supported Cargo layouts.
fn captured_directives(parent: &Dir) -> Result<String, String> {
    let mut captures = Vec::new();
    for candidate in ["output", "run/stdout"] {
        match parent.read_to_string(candidate) {
            Ok(text) => captures.push(text),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => (),
            Err(error) => return Err(error.to_string()),
        }
    }
    let [capture] = captures.as_slice() else {
        return Err("expected exactly one captured build-script stdout".to_owned());
    };
    Ok(capture.clone())
}

/// Read both artefacts from the invocation reported under the fixture target.
fn captured_output(fixture: &FixtureCrate, messages: &str) -> Result<(String, String), String> {
    let directory = invocation_directory(fixture.package_name(), messages)?;
    let path = Utf8Path::new(&directory);
    let relative = path
        .strip_prefix(fixture.target_dir())
        .map_err(|error| error.to_string())?;
    if relative
        .components()
        .any(|part| matches!(part, camino::Utf8Component::ParentDir))
    {
        return Err("OUT_DIR contains parent traversal".to_owned());
    }
    let target = Dir::open_ambient_dir(fixture.target_dir(), ambient_authority())
        .map_err(|error| error.to_string())?;
    let output = target
        .open_dir(relative)
        .map_err(|error| error.to_string())?;
    let suite = output
        .read_to_string("theorem_suite.rs")
        .map_err(|error| error.to_string())?;
    let parent = target
        .open_dir(relative.parent().ok_or("OUT_DIR parent")?)
        .map_err(|error| error.to_string())?;
    Ok((suite, captured_directives(&parent)?))
}

/// Scenario-owned inputs and process result, never shared across tests.
#[derive(Default)]
struct State {
    /// Owns the scenario directory until its final assertion completes.
    fixture: Option<FixtureCrate>,
    /// Identifies the shared handwritten corpus expectation.
    case: Option<String>,
    /// Captures the completed process without interpreting failure as success.
    output: Option<test_helpers::CommandOutput>,
}
/// Creates an isolated scenario state.
#[rstest::fixture]
fn state() -> RefCell<State> {
    RefCell::new(State::default())
}

/// Materialize the chosen corpus case before any command runs.
#[given("the shared build corpus case \"{case}\"")]
fn shared_case(state: &RefCell<State>, case: String) -> Result<(), String> {
    let entry = CORPUS
        .iter()
        .find(|entry| entry.name == case)
        .ok_or("unknown corpus case")?;
    let fixture = build_fixture("parity", SUITE_FIXTURE_LIB_RS, &PROCESS_ENVIRONMENT)?;
    let root = Dir::open_ambient_dir(fixture.manifest_dir(), ambient_authority())
        .map_err(|e| e.to_string())?;
    materialize(entry, &root).map_err(|e| e.to_string())?;
    *state.borrow_mut() = State {
        fixture: Some(fixture),
        case: Some(case),
        output: None,
    };
    Ok(())
}
/// Run the real build once and retain its complete result.
#[when("Cargo builds the case through the theoremc-build boundary")]
fn build(state: &RefCell<State>) -> Result<(), String> {
    let mut value = state.borrow_mut();
    value.output = Some(
        value
            .fixture
            .as_ref()
            .ok_or("missing fixture")?
            .cargo_build_json()?,
    );
    Ok(())
}
/// Use the same bounded command for the downstream package.
#[when("Cargo builds the adopter crate")]
fn build_adopter(state: &RefCell<State>) -> Result<(), String> {
    build(state)
}

/// Read generated source from the event-selected output directory.
#[then("the generated suite equals the direct API's suite byte for byte")]
fn suite_parity(state: &RefCell<State>) -> Result<(), String> {
    let value = state.borrow();
    let fixture = value.fixture.as_ref().ok_or("missing fixture")?;
    let root = Dir::open_ambient_dir(fixture.manifest_dir(), ambient_authority())
        .map_err(|e| e.to_string())?;
    let prepared = theoremc_build::prepare_suite(&root).map_err(|e| e.to_string())?;
    let case = CORPUS
        .iter()
        .find(|entry| Some(entry.name) == value.case.as_deref())
        .ok_or("missing case")?;
    let output = value.output.as_ref().ok_or("missing Cargo result")?;
    if !output.is_success() {
        return Err(output.combined());
    }
    let (suite, _) = captured_output(fixture, &output.stdout)?;
    if prepared.theorem_files().count() != case.theorem_count || suite != prepared.contents() {
        return Err("suite bytes or theorem count differ".to_owned());
    }
    Ok(())
}
/// Compare actual Cargo stdout with the independent service output.
#[then("the recorded build-script directives equal the direct API's directives")]
fn directive_parity(state: &RefCell<State>) -> Result<(), String> {
    let value = state.borrow();
    let fixture = value.fixture.as_ref().ok_or("missing fixture")?;
    let root = Dir::open_ambient_dir(fixture.manifest_dir(), ambient_authority())
        .map_err(|e| e.to_string())?;
    let prepared = theoremc_build::prepare_suite(&root).map_err(|e| e.to_string())?;
    let output = value.output.as_ref().ok_or("missing Cargo result")?;
    let (_, directives) = captured_output(fixture, &output.stdout)?;
    let expected = prepared
        .cargo_directives()
        .lines()
        .map(str::to_owned)
        .collect::<Vec<_>>()
        .join("\n")
        + "\n";
    if directives != expected {
        return Err(format!(
            "Cargo directives differ: {directives:?}, expected {expected:?}"
        ));
    }
    Ok(())
}
/// Create an adopter using only the public facade build script.
#[given("an adopter crate whose build script calls theoremc::build::emit_suite_from_env_or_exit")]
fn adopter_given(state: &RefCell<State>) -> Result<(), String> {
    state.borrow_mut().fixture = Some(adopter()?);
    Ok(())
}
/// Ensure the adopter must expand a real theorem invocation.
#[given("the crate has one theorem file")]
fn one_theorem(state: &RefCell<State>) -> Result<(), String> {
    state
        .borrow()
        .fixture
        .as_ref()
        .ok_or("missing adopter")?
        .write(Utf8Path::new("theorems/smoke.theorem"), TRIVIAL_THEOREM)
}
/// Successful rustc compilation proves that the generated suite was included.
#[then("the build succeeds and the theorem suite is compiled")]
fn adopter_compiles(state: &RefCell<State>) -> Result<(), String> {
    let value = state.borrow();
    let output = value.output.as_ref().ok_or("missing Cargo result")?;
    if !output.is_success() {
        return Err(output.combined());
    }
    let (suite, directives) = captured_output(
        value.fixture.as_ref().ok_or("missing fixture")?,
        &output.stdout,
    )?;
    if !suite.contains("smoke.theorem")
        || !directives
            .lines()
            .any(|line| line == "cargo::rustc-cfg=theoremc_has_theorems")
    {
        return Err("adopter must compile a nonempty generated suite".to_owned());
    }
    Ok(())
}
/// Require failure and absence of generated success output.
#[then("the build fails")]
fn build_fails(state: &RefCell<State>) -> Result<(), String> {
    let value = state.borrow();
    if value
        .output
        .as_ref()
        .ok_or("missing Cargo result")?
        .is_success()
    {
        return Err("invalid root build succeeded".to_owned());
    }
    if value
        .fixture
        .as_ref()
        .ok_or("missing fixture")?
        .find_generated_suite()?
        .is_some()
    {
        return Err("failure wrote a suite".to_owned());
    }
    Ok(())
}
/// Inspect Cargo rendered stderr rather than a verbose stdout echo.
#[then("the build log shows the diagnostic code \"{code}\"")]
fn root_failure(state: &RefCell<State>, code: String) -> Result<(), String> {
    let value = state.borrow();
    let output = value.output.as_ref().ok_or("missing Cargo result")?;
    if !output.stderr.contains(&format!(": {code}:")) {
        return Err(format!(
            "expected rendered Cargo diagnostic: {}",
            output.combined()
        ));
    }
    Ok(())
}
/// Run both shared corpus cases through Cargo.
#[scenario(
    path = "tests/features/build_boundary.feature",
    name = "The build script and direct generation agree"
)]
fn cargo_parity(state: RefCell<State>, case: String) {
    drop((state, case));
}
/// Compile one downstream theorem through the public entry point.
#[scenario(
    path = "tests/features/build_boundary.feature",
    name = "An adopter crate compiles theorems through the facade call"
)]
fn adopter_boundary(state: RefCell<State>) {
    drop(state);
}
/// Classify an invalid theorem root at the executable boundary.
#[scenario(
    path = "tests/features/build_boundary.feature",
    name = "A misconfigured theorem root fails with a stable diagnostic"
)]
fn classified_failure(state: RefCell<State>) {
    drop(state);
}

/// Warm the adopter graph before any timed scenario starts.
#[test]
fn nested_fixture_preparation() -> Result<(), String> {
    adopter()?.prepare_build()
}
