//! Non-vacuous policy test for the repository spelling overlay.
//!
//! The test runs the real pinned builder against two temporary, tracked
//! fixtures. The first exercises every pattern in `typos.local.toml`, so a
//! pattern that stops matching makes the fixture fail. The second adds
//! misspellings next to masked literals and in ordinary prose, to prove the
//! masks stay narrow.
//!
//! The fixture prose lives under `tests/fixtures/spelling/` and is excluded
//! from the repository gate, because it must contain the spellings the gate
//! rejects. The exclusion does not reach the temporary repository, which holds
//! the same prose at its root, so the patterns are still exercised.
//!
//! The pinned builder's bundled offline snapshot masks every inline code span,
//! which the live shared authority no longer does. The fixture overlay
//! withdraws that one shared pattern so the backticked literals are genuinely
//! checked against this repository's patterns, as `make spelling` checks them.
//!
//! The test runs the same pinned command as `make spelling`, so it needs `uv`
//! and the builder package. `make spelling` fetches the package into the
//! repo-local uv cache on first use and later runs are offline; CI runs the
//! spelling gate before the test suite, so the package is already cached
//! there.

use cap_std::ambient_authority;
use cap_std::fs::Dir;
use std::ffi::OsString;
use std::path::Path;
use std::process::{Command, Output};

/// Natural prose that exercises every pattern in `typos.local.toml`.
///
/// It lives in a data file so the misspellings stay in readable prose instead
/// of escaped Rust literals, and so the repository gate can exclude the
/// fixture directory without losing coverage of this test's own source.
const FIXTURE_PROSE: &str = include_str!("fixtures/spelling/prose.txt");

/// Misspellings added to the passing fixture.
///
/// One sits inside backticks, two next to a masked literal or identifier, and
/// two in ordinary prose. A blanket inline-code mask would hide the first; a
/// mask that grew wide enough to cover its line would hide the others.
const INTRODUCED_TYPOS: &str = include_str!("fixtures/spelling/introduced-typo.txt");

/// Withdraws the bundled snapshot's blanket inline-code mask in the fixture.
///
/// The live shared authority checks inline code, so the overlay's backticked
/// patterns are exercised by `make spelling`. The bundled snapshot still masks
/// every inline code span, which would hide those patterns from this test.
const FIXTURE_REMOVE: &str = r"remove = ['`[^`\n]+`']";

/// Returns the package root, which holds the Makefile and the pinned builder.
fn repository_root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
}

/// Runs one git command in a fixture and fails on a non-zero status.
fn run_git(directory: &Path, arguments: &[&str]) -> Result<(), String> {
    let output = Command::new("git")
        .arg("-c")
        .arg("user.name=Spelling Policy")
        .arg("-c")
        .arg("user.email=spelling@example.invalid")
        .arg("-c")
        .arg("commit.gpgsign=false")
        .args(arguments)
        .current_dir(directory)
        .output()
        .map_err(|error| format!("run git: {error}"))?;
    if output.status.success() {
        return Ok(());
    }
    Err(format!(
        "git {arguments:?} failed\nstdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr),
    ))
}

/// Creates a committed fixture repository with the overlay and some prose.
fn stage_fixture(prose: &str) -> Result<tempfile::TempDir, String> {
    let directory = tempfile::tempdir().map_err(|error| format!("temp dir: {error}"))?;
    let repository = Dir::open_ambient_dir(repository_root(), ambient_authority())
        .map_err(|error| format!("open repository: {error}"))?;
    let fixture = Dir::open_ambient_dir(directory.path(), ambient_authority())
        .map_err(|error| format!("open temp dir: {error}"))?;
    let overlay = repository
        .read_to_string("typos.local.toml")
        .map_err(|error| format!("read overlay: {error}"))?;
    let fixture_overlay = overlay.replacen("[files]", &format!("{FIXTURE_REMOVE}\n\n[files]"), 1);
    if fixture_overlay == overlay {
        return Err("typos.local.toml must define a [files] table".to_owned());
    }
    fixture
        .write("typos.local.toml", fixture_overlay)
        .map_err(|error| format!("write overlay: {error}"))?;
    fixture
        .write("prose.md", prose)
        .map_err(|error| format!("write prose: {error}"))?;
    run_git(directory.path(), &["init"])?;
    run_git(directory.path(), &["add", "-A"])?;
    run_git(directory.path(), &["commit", "-m", "fixture"])?;
    Ok(directory)
}

/// Runs the spelling gate against one fixture repository.
fn run_gate(fixture: &Path) -> Result<Output, String> {
    let mut repository = OsString::from("SPELLING_REPOSITORY=");
    repository.push(fixture);
    Command::new("make")
        .arg("--no-print-directory")
        .arg("-f")
        .arg(repository_root().join("Makefile"))
        .arg("spelling")
        .arg(repository)
        .current_dir(repository_root())
        .env("TYPOS_CONFIG_BUILDER_OFFLINE", "true")
        .output()
        .map_err(|error| format!("run make: {error}"))
}

/// Renders a gate failure with both streams for the test assertion.
fn gate_failure(output: &Output) -> String {
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    format!("the gate rejected the passing fixture\nstdout:\n{stdout}\nstderr:\n{stderr}")
}

/// Renders both gate streams so a failing fixture can be searched.
fn gate_output(output: &Output) -> String {
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    format!("{stdout}{stderr}")
}

#[test]
fn overlay_patterns_pass_and_introduced_typos_fail() -> Result<(), String> {
    let passing = stage_fixture(FIXTURE_PROSE)?;
    let output = run_gate(passing.path())?;
    if !output.status.success() {
        return Err(gate_failure(&output));
    }

    let failing_prose = format!("{FIXTURE_PROSE}{INTRODUCED_TYPOS}");
    let failing = stage_fixture(&failing_prose)?;
    let failing_output = run_gate(failing.path())?;
    if failing_output.status.success() {
        return Err("the gate accepted a fixture containing a misspelling".to_owned());
    }
    let rendered = gate_output(&failing_output);
    if !rendered.contains("should be") {
        return Err(format!(
            "the gate rejected the fixture without a correction hint:\n{rendered}"
        ));
    }
    for expected in ["the", "sentence", "policy", "definitely", "receive"] {
        let hint = format!("should be `{expected}`");
        if !rendered.contains(hint.as_str()) {
            return Err(format!(
                "the gate did not report the {expected} correction, so a mask is too broad:\n{rendered}"
            ));
        }
    }
    Ok(())
}
