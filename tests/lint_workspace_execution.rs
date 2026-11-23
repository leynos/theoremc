//! End-to-end proof that the lint stages cover a non-root workspace member.
//!
//! `tests/lint_gate_execution.rs` proves the recipes pass the right arguments,
//! but a stub cannot show that Cargo acts on them. This test writes a throwaway
//! workspace with a root package and one member, runs the same `cargo doc` and
//! `cargo clippy` invocations the recipes use, and checks that a clean
//! workspace passes while a finding in the member fails the stage.
//!
//! The workspace has no dependencies, so it builds offline in a few seconds and
//! does not depend on the state of the shared registry cache.

#![cfg(unix)]

use cap_std::ambient_authority;
use cap_std::fs::Dir;
use rstest::rstest;
use std::path::Path;
use std::process::{Command, Output};
use tempfile::TempDir;

/// The root manifest, which mirrors this repository's hybrid shape: `[workspace]`
/// and `[package]` in one file, so a bare `cargo` invocation would select the
/// root package alone.
///
/// Like the real manifest, it denies `clippy::missing_docs_in_private_items` in
/// the workspace table and opts the root package in. The member opts in through
/// its own manifest, so dropping that opt-in would leave the rule unenforced
/// there.
const ROOT_MANIFEST: &str = concat!(
    "[workspace]\n",
    "members = [\"member\"]\n",
    "resolver = \"2\"\n",
    "\n",
    "[workspace.lints.clippy]\n",
    "missing_docs_in_private_items = \"deny\"\n",
    "\n",
    "[package]\n",
    "name = \"lint-root\"\n",
    "version = \"0.1.0\"\n",
    "edition = \"2021\"\n",
    "\n",
    "[lints]\n",
    "workspace = true\n",
);

/// A root package with nothing to report.
///
/// It carries a documented private helper, so the clean case proves the rule is
/// active and satisfied rather than simply absent.
const ROOT_SOURCE: &str = concat!(
    "//! The synthetic root package.\n",
    "\n",
    "/// Returns the root package's answer.\n",
    "pub fn root() -> u8 { root_value() }\n",
    "\n",
    "/// Supplies the value the root package reports.\n",
    "fn root_value() -> u8 { 1 }\n",
);

/// The member manifest, which must opt into the workspace lint baseline.
const MEMBER_MANIFEST: &str = concat!(
    "[package]\n",
    "name = \"lint-member\"\n",
    "version = \"0.1.0\"\n",
    "edition = \"2021\"\n",
    "\n",
    "[lints]\n",
    "workspace = true\n",
);

/// A member with nothing to report.
///
/// Like the root source, it holds a documented private helper, so the clean
/// case would fail if the inherited rule demanded documentation that is
/// missing.
const MEMBER_SOURCE: &str = concat!(
    "//! The synthetic member package.\n",
    "\n",
    "/// Returns the member's answer.\n",
    "pub fn member() -> u8 { member_value() }\n",
    "\n",
    "/// Supplies the value the member reports.\n",
    "fn member_value() -> u8 { 2 }\n",
);

/// A member with a private function no caller reaches, which `dead_code` reports
/// and `-D warnings` turns into a failure.
///
/// The helper is documented, so `missing_docs_in_private_items` cannot be what
/// fails the stage and the case keeps testing the dead-code finding alone.
const MEMBER_WITH_DEAD_CODE: &str = concat!(
    "//! The synthetic member package.\n",
    "\n",
    "/// Returns the member's answer.\n",
    "pub fn member() -> u8 { 2 }\n",
    "\n",
    "/// Remains unreachable, so `dead_code` reports it.\n",
    "fn unreachable_helper() -> u8 { 3 }\n",
);

/// A member whose ordinary library target holds a used, undocumented private
/// function, which `missing_docs_in_private_items` reports.
///
/// The helper is called from the public function, so `dead_code` cannot be what
/// fails the stage; the only finding is the missing doc comment.
const MEMBER_WITH_UNDOCUMENTED_PRIVATE_ITEM: &str = concat!(
    "//! The synthetic member package.\n",
    "\n",
    "/// Returns the member's answer.\n",
    "pub fn member() -> u8 { undocumented_helper() }\n",
    "\n",
    "fn undocumented_helper() -> u8 { 2 }\n",
);

/// A member whose documentation links to an item that does not exist, which
/// `broken_intra_doc_links` reports.
const MEMBER_WITH_BROKEN_LINK: &str = concat!(
    "/// See [`absent_item`].\n",
    "pub fn member() -> u8 { 2 }\n",
);

/// One lint stage, as the Makefile invokes it.
struct Stage {
    /// The name used in failure messages.
    name: &'static str,
    /// The Cargo subcommand and its arguments.
    arguments: &'static [&'static str],
    /// The environment variable that denies warnings, when the stage uses one
    /// instead of a trailing `-D warnings`.
    warning_variable: Option<(&'static str, &'static str)>,
    /// The lint the stage must name when it reports a finding.
    lint: &'static str,
    /// The member-relative source path the finding must name.
    source_path: &'static str,
}

/// The rustdoc stage: `cargo doc --workspace --all-features --no-deps`.
static RUSTDOC_STAGE: Stage = Stage {
    name: "rustdoc",
    arguments: &["doc", "--workspace", "--all-features", "--no-deps"],
    warning_variable: Some(("RUSTDOCFLAGS", "-D warnings")),
    lint: "broken_intra_doc_links",
    source_path: "member/src/lib.rs",
};

/// The Clippy stage: `cargo clippy --workspace --all-targets --all-features -- -D
/// warnings`.
static CLIPPY_STAGE: Stage = Stage {
    name: "Clippy",
    arguments: &[
        "clippy",
        "--workspace",
        "--all-targets",
        "--all-features",
        "--",
        "-D",
        "warnings",
    ],
    warning_variable: None,
    lint: "dead_code",
    source_path: "member/src/lib.rs",
};

/// Writes a two-package workspace whose member holds `member_source`.
///
/// # Errors
///
/// Returns the reason when the temporary directory or a file cannot be created.
fn write_workspace(member_source: &str) -> Result<TempDir, String> {
    let directory =
        TempDir::new().map_err(|error| format!("creating a temporary directory: {error}"))?;
    let fs = Dir::open_ambient_dir(directory.path(), ambient_authority())
        .map_err(|error| format!("opening the temporary directory: {error}"))?;
    for (relative_path, contents) in [
        ("Cargo.toml", ROOT_MANIFEST),
        ("src/lib.rs", ROOT_SOURCE),
        ("member/Cargo.toml", MEMBER_MANIFEST),
        ("member/src/lib.rs", member_source),
    ] {
        write_file(&fs, relative_path, contents)?;
    }
    Ok(directory)
}

/// Writes `contents` to `relative_path`, creating parent directories first.
///
/// # Errors
///
/// Returns the reason when a directory or the file cannot be created.
fn write_file(fs: &Dir, relative_path: &str, contents: &str) -> Result<(), String> {
    if let Some(parent) = Path::new(relative_path).parent() {
        fs.create_dir_all(parent)
            .map_err(|error| format!("creating {}: {error}", parent.display()))?;
    }
    fs.write(relative_path, contents)
        .map_err(|error| format!("writing {relative_path}: {error}"))
}

/// Runs `stage` in `workspace`, with the workspace's own target directory and a
/// cleared `RUSTFLAGS` so the outer suite's flags cannot decide the result.
///
/// # Errors
///
/// Returns the reason when Cargo cannot be started.
fn run_stage(workspace: &Path, stage: &Stage) -> Result<Output, String> {
    let mut command = Command::new("cargo");
    command
        .args(stage.arguments)
        .current_dir(workspace)
        .env_remove("RUSTFLAGS")
        .env_remove("RUSTDOCFLAGS")
        .env("CARGO_TARGET_DIR", workspace.join("target"))
        .env("CARGO_NET_OFFLINE", "true");
    if let Some((name, value)) = stage.warning_variable {
        command.env(name, value);
    }
    command
        .output()
        .map_err(|error| format!("running the {} stage: {error}", stage.name))
}

/// Verifies that a workspace with no findings passes each stage.
#[rstest]
#[case::rustdoc(&RUSTDOC_STAGE)]
#[case::clippy(&CLIPPY_STAGE)]
fn a_clean_workspace_passes(#[case] stage: &Stage) -> Result<(), String> {
    let workspace = write_workspace(MEMBER_SOURCE)?;
    let output = run_stage(workspace.path(), stage)?;
    if !output.status.success() {
        return Err(format!(
            "the {} stage must pass a clean workspace; stderr was:\n{}",
            stage.name,
            String::from_utf8_lossy(&output.stderr)
        ));
    }
    Ok(())
}

/// Verifies that a finding in the non-root member fails the stage, naming the
/// lint and the member path.
///
/// This is the behaviour issue #99 was about: before `--workspace` reached the
/// stages, a finding in a member crate could not fail any gate. A non-zero exit
/// alone would also be produced by a workspace that fails to build, so the
/// diagnostic must name the lint and the member source the fixture broke.
#[rstest]
#[case::rustdoc(&RUSTDOC_STAGE, MEMBER_WITH_BROKEN_LINK)]
#[case::clippy(&CLIPPY_STAGE, MEMBER_WITH_DEAD_CODE)]
fn a_finding_in_a_member_crate_fails_the_stage(
    #[case] stage: &Stage,
    #[case] member_source: &str,
) -> Result<(), String> {
    let workspace = write_workspace(member_source)?;
    let output = run_stage(workspace.path(), stage)?;
    if output.status.success() {
        return Err(format!(
            "the {} stage must fail on a finding in the member crate, but it passed",
            stage.name
        ));
    }
    let stderr = String::from_utf8_lossy(&output.stderr);
    for fragment in [stage.lint, stage.source_path] {
        if !stderr.contains(fragment) {
            return Err(format!(
                "the {} stage must report {fragment:?} for a member finding; stderr was:\n{stderr}",
                stage.name
            ));
        }
    }
    Ok(())
}

/// Verifies that an undocumented private item in a member's library target is
/// reported by name, with its source location.
///
/// The synthetic root denies the lint in `[workspace.lints.clippy]` and both
/// packages opt in, so this is the end-to-end proof that the rule reaches a
/// non-root member's ordinary library target rather than only the root package.
/// The finding deliberately sits outside `#[cfg(test)]`, because Clippy returns
/// early from this lint for a crate built as a test harness; a test-only item
/// would not exercise the rule.
#[test]
fn an_undocumented_private_item_in_a_member_fails_clippy() -> Result<(), String> {
    let workspace = write_workspace(MEMBER_WITH_UNDOCUMENTED_PRIVATE_ITEM)?;
    let output = run_stage(workspace.path(), &CLIPPY_STAGE)?;
    if output.status.success() {
        return Err(
            "the Clippy stage must fail on an undocumented private item in a member library target, but it passed"
                .to_owned(),
        );
    }
    let stderr = String::from_utf8_lossy(&output.stderr);
    for fragment in ["missing_docs_in_private_items", "member/src/lib.rs"] {
        if !stderr.contains(fragment) {
            return Err(format!(
                "the Clippy failure must name `{fragment}`; stderr was:\n{stderr}"
            ));
        }
    }
    Ok(())
}
