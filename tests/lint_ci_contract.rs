//! Contract tests for the CI and Dylint sides of the workspace-wide lint gate.
//!
//! The workflow must install a pinned Whitaker and then run `make lint`, the
//! same aggregate target contributors run locally, in every job that runs it.
//! A lint job must not carry a bypass key or a variable that narrows the
//! scope, and the root `dylint.toml` must not exempt a whole crate without a
//! recorded reason. The tests read both files as text, so a gate cannot be
//! provisioned differently from the way it is documented or quietly widened.
//!
//! `tests/lint_makefile_contract.rs` holds the same contract for the recipes,
//! and `tests/lint_gate_execution.rs` proves the recipes really run.

const CI: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/.github/workflows/ci.yml"
));
const DYLINT: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/dylint.toml"));

/// The provisioning action CI must use for the Whitaker suite.
const WHITAKER_INSTALLER: &str = "leynos/shared-actions/.github/actions/install-whitaker@";

/// The workflow step that runs the aggregate lint target.
const LINT_COMMAND: &str = "run: make lint";

/// Variables that would redirect a lint stage away from the workspace.
///
/// CI must not set these at workflow, job, or step level, and must not pass
/// them to `make`, because each one narrows the scope `make lint` defines.
const COVERAGE_VARIABLES: [&str; 8] = [
    "LINT_PACKAGES",
    "LINT_TARGET_FLAGS",
    "CARGO_FLAGS",
    "CLIPPY_FLAGS",
    "RUSTDOC_TARGET_FLAGS",
    "RUST_FLAGS",
    "RUSTDOC_FLAGS",
    "WHITAKER",
];

/// One line of a CI workflow, with the shape predicates its readers need.
struct Line<'a>(&'a str);

impl Line<'_> {
    /// Reports whether the line opens a CI job.
    ///
    /// A job is a key indented by exactly two spaces under `jobs:`. Steps are
    /// indented further, so they never match.
    fn is_job_header(&self) -> bool {
        let trimmed = self.0.trim_start();
        self.0.starts_with("  ")
            && !self.0.starts_with("   ")
            && !trimmed.starts_with('#')
            && trimmed.ends_with(':')
    }

    /// Reports whether the line is a `uses:` step, as opposed to a comment that
    /// merely names an action.
    fn is_uses_step(&self) -> bool {
        self.0.trim_start().starts_with("uses:")
    }
}

/// One job of a workflow: its name and the lines it owns.
struct Job<'a> {
    /// The job key, as written in the workflow.
    name: &'a str,
    /// The job's own lines, from its key to the next job.
    lines: Vec<&'a str>,
}

/// Returns every job of a workflow, in file order.
///
/// Each job runs to the next job header, so a rule scoped to "the job that
/// runs `make lint`" covers every such job rather than the first one only.
fn jobs(workflow: &str) -> Vec<Job<'_>> {
    let lines: Vec<&str> = workflow.lines().collect();
    let starts: Vec<usize> = lines
        .iter()
        .enumerate()
        .filter(|(_, line)| Line(line).is_job_header())
        .map(|(index, _)| index)
        .collect();
    starts
        .iter()
        .enumerate()
        .filter_map(|(position, start)| {
            let end = starts.get(position + 1).copied().unwrap_or(lines.len());
            let header = lines.get(*start)?;
            Some(Job {
                name: header.trim().trim_end_matches(':'),
                lines: lines.get(*start..end)?.to_vec(),
            })
        })
        .collect()
}

/// Reports whether a `run:` line invokes the aggregate lint target.
///
/// The word is matched as a whole token, so `make -s lint` and `make clean
/// lint` count while `make lint-whitaker` does not.
fn mentions_lint(line: &str) -> bool {
    line.trim()
        .strip_prefix("run:")
        .is_some_and(|command| command.split_whitespace().any(|word| word == "lint"))
}

/// Returns the coverage variable a line assigns, if any.
///
/// A comment is prose, so the check looks at the code before the first `#`.
fn assigns_coverage_variable(line: &str) -> Option<&'static str> {
    let code = line.split('#').next().unwrap_or_default();
    COVERAGE_VARIABLES
        .into_iter()
        .find(|name| code.contains(name))
}

/// Reports whether an installer reference pins a full commit SHA.
fn is_pinned_installer(line: &str) -> bool {
    if !Line(line).is_uses_step() {
        return false;
    }
    line.split(WHITAKER_INSTALLER)
        .nth(1)
        .and_then(|reference| reference.split_whitespace().next())
        .is_some_and(|sha| sha.len() == 40 && sha.chars().all(|c| c.is_ascii_hexdigit()))
}

/// Reports whether a line is a bypass key for the step or job that owns it.
fn is_bypass_key(line: &str) -> bool {
    let trimmed = line.trim();
    ["if:", "continue-on-error:"].iter().any(|key| {
        trimmed
            .strip_prefix(key)
            .is_some_and(|rest| rest.starts_with(' '))
    })
}

/// Returns the jobs that run the aggregate lint target.
fn lint_jobs<'a>(all: &'a [Job<'a>]) -> Vec<&'a Job<'a>> {
    all.iter()
        .filter(|job| job.lines.iter().any(|line| mentions_lint(line)))
        .collect()
}

/// Fails when the workflow assigns a variable that narrows the lint scope.
///
/// # Errors
///
/// Returns the offending variable.
fn reject_coverage_variable(workflow: &str) -> Result<(), String> {
    workflow
        .lines()
        .find_map(assigns_coverage_variable)
        .map_or(Ok(()), |name| {
            Err(format!(
                "CI must not assign `{name}`, which would narrow the lint gate"
            ))
        })
}

/// Fails unless one lint job installs, orders, and runs the gate correctly.
///
/// # Errors
///
/// Returns the first drift found in the job: an installer that is missing or
/// later than the lint step, a bypass key, or an inexact command.
fn verify_lint_job(job: &Job<'_>) -> Result<(), String> {
    let first_lint = job
        .lines
        .iter()
        .position(|line| mentions_lint(line))
        .unwrap_or(usize::MAX);
    let install = job.lines.iter().position(|line| is_pinned_installer(line));
    if install.is_none_or(|index| index > first_lint) {
        return Err(format!(
            "job `{}` must install a pinned Whitaker before its lint step",
            job.name
        ));
    }
    if job.lines.iter().any(|line| is_bypass_key(line)) {
        return Err(format!(
            "job `{}` must not make the lint gate conditional or non-fatal",
            job.name
        ));
    }
    if let Some(line) = job
        .lines
        .iter()
        .find(|line| mentions_lint(line) && line.trim() != LINT_COMMAND)
    {
        return Err(format!(
            "job `{}` must run exactly `{LINT_COMMAND}`; found `{line}`",
            job.name
        ));
    }
    Ok(())
}

/// Fails unless `workflow` wires the lint gate as the contract requires.
///
/// # Errors
///
/// Returns the first drift found: a scope override, a missing aggregate step,
/// or an unprotected lint job.
fn verify_workflow(workflow: &str) -> Result<(), String> {
    reject_coverage_variable(workflow)?;
    let all = jobs(workflow);
    if all.is_empty() {
        return Err("CI must define at least one job".to_owned());
    }
    let linting = lint_jobs(&all);
    if linting.is_empty() {
        return Err(format!(
            "CI must run `{LINT_COMMAND}`, the same aggregate target used locally"
        ));
    }
    for job in linting {
        verify_lint_job(job)?;
    }
    Ok(())
}

/// Returns the active `excluded_paths` lines with no comment above them.
///
/// The configuration declares no exclusions today, so this only fires when the
/// policy grows an entry with no recorded reason.
fn unjustified_exclusions(document: &str) -> Vec<String> {
    let lines: Vec<&str> = document.lines().collect();
    lines
        .iter()
        .enumerate()
        .filter(|(index, line)| {
            let trimmed = line.trim();
            let is_entry = trimmed.starts_with("excluded_paths") || trimmed.starts_with('"');
            is_entry
                && !lines
                    .get(index.saturating_sub(1))
                    .is_some_and(|previous| previous.trim().starts_with('#'))
        })
        .map(|(_, line)| (*line).to_owned())
        .collect()
}

/// A workflow with a protected lint job, used as the accepted control.
const PROTECTED: &str = concat!(
    "jobs:\n",
    "  build-test:\n",
    "    steps:\n",
    "      - uses: leynos/shared-actions/.github/actions/install-whitaker@",
    "0123456789abcdef0123456789abcdef01234567\n",
    "      - run: make lint\n",
);

/// Verifies that the committed workflow satisfies the whole contract.
#[test]
fn ci_holds_the_lint_gate_contract() {
    if let Err(report) = verify_workflow(CI) {
        panic!("CI must hold the lint-gate contract: {report}");
    }
}

/// Verifies that every job running the aggregate is protected.
#[test]
fn a_second_unprotected_lint_job_is_rejected() {
    let workflow = format!("{PROTECTED}  second:\n    steps:\n      - run: make lint\n");
    assert!(
        verify_workflow(&workflow).is_err(),
        "a second job running make lint without an installer must be rejected"
    );
}

/// Verifies that a bypass key anywhere in a lint job is rejected.
#[test]
fn a_bypass_key_in_a_lint_job_is_rejected() {
    let workflow = PROTECTED.replace(
        "      - run: make lint",
        "      - run: make lint\n        continue-on-error: true",
    );
    assert!(
        verify_workflow(&workflow).is_err(),
        "a non-fatal lint step must be rejected"
    );
}

/// Verifies that an inexact aggregate command is rejected.
#[test]
fn an_inexact_lint_command_is_rejected() {
    let workflow = PROTECTED.replace("run: make lint", "run: make -s lint");
    assert!(
        verify_workflow(&workflow).is_err(),
        "an option-bearing aggregate must be rejected"
    );
}

/// Verifies that a scope override anywhere in the workflow is rejected.
#[test]
fn a_coverage_override_is_rejected() {
    let workflow = format!("env:\n  LINT_PACKAGES: --package theoremc\n{PROTECTED}");
    assert!(
        verify_workflow(&workflow).is_err(),
        "a workflow-level scope override must be rejected"
    );
}

/// Verifies that `dylint.toml` declares no whole-crate exclusion and that any
/// exclusion carries the reason the policy requires.
#[test]
fn the_dylint_configuration_exempts_no_whole_crate() {
    assert!(
        !DYLINT.trim().is_empty(),
        "dylint.toml must exist at the workspace root so the exclusion policy has a home"
    );
    let active: Vec<&str> = DYLINT
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .collect();
    assert!(
        active
            .iter()
            .all(|line| !line.starts_with("excluded_crates")),
        "dylint.toml must not exempt a whole crate; prefer `excluded_paths` with a recorded reason"
    );
    let offences = unjustified_exclusions(DYLINT);
    assert!(
        offences.is_empty(),
        "every excluded_paths entry needs a comment immediately above it; found {offences:?}"
    );
}

/// Verifies that an exclusion without an adjacent reason is rejected.
#[test]
fn an_unjustified_exclusion_is_rejected() {
    let unjustified = "excluded_paths = [\"crate::legacy_io\"]\n";
    assert!(
        !unjustified_exclusions(unjustified).is_empty(),
        "an exclusion without a preceding comment must be rejected"
    );
    let justified = "# The ambient probe cannot be capability-scoped.\nexcluded_paths = [\"crate::legacy_io\"]\n";
    assert!(
        unjustified_exclusions(justified).is_empty(),
        "a justified exclusion must be accepted"
    );
}
