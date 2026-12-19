//! Contract tests for the Verus on-ramp.
//!
//! `make verus` must verify the repository's kernels through the pinned
//! `rust-prover-tools` revision, never through a hand-rolled download or a
//! caller-supplied installer. The pins are read as data, the recipes are read
//! as text, and a dry run through the command-line-only seam proves the
//! recipes really invoke the tool the pins select.

use std::{
    io::Write,
    path::PathBuf,
    process::{Command, Output, Stdio},
};

use cap_std::{ambient_authority, fs::Dir};

const MAKEFILE: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/Makefile"));

/// The required CI lane that runs the proof when covered files change.
const CI_WORKFLOW: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/.github/workflows/ci.yml"
));

/// The path-filtered proof workflow for mirror-support coverage.
const VERUS_WORKFLOW: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/.github/workflows/verus.yml"
));

/// The archive target this host verifies.
const TARGET: &str = "x86-linux";

/// Commands the recipes must not run themselves.
const FORBIDDEN_COMMANDS: [&str; 4] = ["curl", "unzip", "sha256sum", "rustup toolchain install"];

/// The repository root, as the root package sees it.
fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

/// Read one tracked file through `cap_std`.
fn read(relative: &str) -> String {
    let root = Dir::open_ambient_dir(repo_root(), ambient_authority())
        .expect("the repository root must open");
    root.read_to_string(relative)
        .expect("the requested file must be readable")
}

/// Return the recipe lines of one Makefile target.
fn recipe(target: &str) -> String {
    let heading = format!("{target}:");
    let mut lines = MAKEFILE
        .lines()
        .skip_while(|line| !line.starts_with(&heading));
    lines.next().expect("the target must exist");
    let recipe: Vec<&str> = lines
        .take_while(|line| line.starts_with('\t') || line.is_empty())
        .filter(|line| line.starts_with('\t'))
        .collect();
    assert!(!recipe.is_empty(), "the {target} target must have a recipe");
    recipe.join("\n")
}

/// Run `make -n` for one target through the contract seam.
fn dry_run(target: &str, recorder: &str) -> Output {
    Command::new("make")
        .current_dir(repo_root())
        .args(["-n", target, "PROVER_TOOLS_CONTRACT_TEST=1"])
        .arg(format!("PROVER_TOOLS={recorder}"))
        .output()
        .expect("`make -n` must run")
}

/// The dry run's standard output, with the exit status checked.
fn dry_run_text(target: &str, recorder: &str) -> String {
    let output = dry_run(target, recorder);
    assert!(
        output.status.success(),
        "`make -n {target}` must succeed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).expect("make writes UTF-8")
}

/// Protects the pinned Verus release and archive digest.
#[test]
fn the_verus_pins_name_a_release_and_its_archive() {
    let raw_version = read("tools/verus/VERSION");
    let version = raw_version.trim();
    assert!(
        !version.is_empty(),
        "the Verus version pin must not be empty"
    );
    assert!(
        !version.contains(char::is_whitespace),
        "the Verus version pin must be one value, found {version:?}"
    );

    let checksums = read("tools/verus/SHA256SUMS");
    let archive = format!("verus-{version}-{TARGET}.zip");
    let row = checksums
        .lines()
        .map(|line| line.split_whitespace().collect::<Vec<_>>())
        .find(|fields| fields.len() >= 2 && fields.get(1) == Some(&archive.as_str()))
        .unwrap_or_else(|| panic!("SHA256SUMS has no row for {archive}"));
    let digest = row.first().expect("the row has a digest");
    assert_eq!(digest.len(), 64, "the digest must be 64 hex characters");
    assert!(
        digest.chars().all(|c| c.is_ascii_hexdigit()),
        "the digest must be hexadecimal, found {digest:?}"
    );
}

/// Protects the non-overridable Verus pin.
#[test]
fn the_verus_pins_are_not_overridable_from_the_environment() {
    assert!(
        MAKEFILE.contains("override PROVER_TOOLS :="),
        "PROVER_TOOLS must be an override pinned to the locked revision"
    );
    assert!(
        !MAKEFILE.contains("PROVER_TOOLS ?="),
        "PROVER_TOOLS must not fall back to an inherited environment value"
    );
}

/// Protects overriding an inherited prover-tools command.
#[test]
fn an_inherited_prover_tools_is_overridden() {
    let sentinel = "/tmp/theoremc-inherited-prover-tools";
    let output = Command::new("make")
        .current_dir(repo_root())
        .args(["-n", "verus"])
        .env("PROVER_TOOLS", sentinel)
        .env_remove("PROVER_TOOLS_CONTRACT_TEST")
        .output()
        .expect("`make -n` must run");
    assert!(
        output.status.success(),
        "`make -n verus` must succeed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let text = String::from_utf8(output.stdout).expect("make writes UTF-8");
    assert!(
        text.contains("rust-prover-tools@"),
        "an inherited PROVER_TOOLS must not replace the pinned installer: {text}"
    );
    assert!(
        !text.contains(sentinel),
        "an inherited PROVER_TOOLS must not select the command: {text}"
    );
}

/// Protects the required lane wiring that runs Verus for covered changes.
#[test]
fn the_required_ci_lane_runs_the_proof_for_covered_changes() {
    assert!(
        CI_WORKFLOW.contains("make install-verus") && CI_WORKFLOW.contains("make verus"),
        "the required build-test lane must install and run the pinned proof target"
    );
    assert!(
        CI_WORKFLOW.contains("BASE_SHA: ${{ github.event.pull_request.base.sha }}"),
        "the required lane must detect evidence from the pull-request base"
    );
    assert!(
        !CI_WORKFLOW.contains("if: steps.proof_changes"),
        "the required lane must not gate its steps with YAML conditionals"
    );
    for covered in [
        "verus/",
        "tools/verus/",
        "tools/rust-prover-tools/",
        "crates/theoremc-runner/src/capture\\.rs$",
        "crates/theoremc-runner/src/binding_kernel\\.rs$",
        "crates/theoremc-core/src/harness_plan/",
        "crates/theoremc-runner/tests/verus_mirror\\.rs$",
        "tests/verus_makefile_contract\\.rs$",
        "Makefile$",
    ] {
        assert!(
            CI_WORKFLOW.contains(covered),
            "the coverage detector must include {covered}"
        );
    }
}

/// Extracts the required build-test lane's covered-path shell regex.
fn proof_detector_pattern() -> &'static str {
    CI_WORKFLOW
        .lines()
        .find_map(|line| {
            let (_, tail) = line.split_once("grep -Eq '")?;
            tail.strip_suffix("'; then")
        })
        .expect("the required lane must expose its covered-path regex")
}

/// Reports whether `path` matches `pattern` with the same `grep -E` used by CI.
fn grep_path_matches(pattern: &str, path: &str) -> bool {
    let mut child = Command::new("grep")
        .args(["-Eq", pattern])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("grep must start");
    child
        .stdin
        .take()
        .expect("grep stdin must be piped")
        .write_all(path.as_bytes())
        .expect("the path must be written to grep");
    child.wait().expect("grep must finish").success()
}

/// Protects mirror-support coverage in both proof-path detectors.
#[test]
fn the_proof_detectors_cover_mirror_support_changes() {
    let pattern = proof_detector_pattern();
    assert!(
        grep_path_matches(
            pattern,
            "crates/theoremc-runner/tests/mirror_support/mod.rs"
        ),
        "the required lane must treat mirror-support changes as covered proof changes"
    );
    assert!(
        grep_path_matches(pattern, "crates/theoremc-runner/tests/verus_mirror.rs"),
        "the required lane must keep covering the mirror test itself"
    );
    assert!(
        !grep_path_matches(pattern, "docs/developers-guide.md"),
        "the required lane must not treat unrelated documentation as proof coverage"
    );
    assert!(
        VERUS_WORKFLOW.contains("- 'crates/theoremc-runner/tests/mirror_support/**'"),
        "the Verus workflow path filter must include mirror support"
    );
}

/// Protects the Makefile recipes that delegate to the pinned installer.
#[test]
fn the_verus_recipes_delegate_to_the_pinned_installer() {
    for target in ["install-verus", "verus"] {
        let recipe = recipe(target);
        assert!(
            recipe.contains("$(PROVER_TOOLS)"),
            "the {target} recipe must delegate through $(PROVER_TOOLS)"
        );
        for forbidden in FORBIDDEN_COMMANDS {
            assert!(
                !recipe.contains(forbidden),
                "the {target} recipe must not run {forbidden} itself"
            );
        }
    }
}

/// Protects the dry-run invocation contract for the pinned commands.
#[test]
fn the_contract_seam_records_the_expected_invocations() {
    let recorder = "/tmp/theoremc-prover-tools-recorder";

    let install = dry_run_text("install-verus", recorder);
    assert!(
        install.contains(&format!("{recorder} verus install --repo-root .")),
        "install-verus must invoke the pinned installer, got: {install}"
    );

    let verify = dry_run_text("verus", recorder);
    assert!(
        verify.contains(&format!(
            "{recorder} verus run --repo-root . --proof-file \"verus/runner_contract.rs\""
        )),
        "verus must invoke the pinned runner over the proof root, got: {verify}"
    );
}
