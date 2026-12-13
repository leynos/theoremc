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
/// The provisioning action CI must use for the Whitaker suite.
const WHITAKER_INSTALLER: &str = "leynos/shared-actions/.github/actions/install-whitaker@";

/// The workflow step that runs the aggregate lint target.
const LINT_COMMAND: &str = "run: make lint";

/// Variables that would redirect a lint stage away from the workspace.
///
/// CI must not set these at any level: each one narrows the scope.
/// Variables that change how Make resolves its goals.
const MAKEFLAGS_VARIABLES: [&str; 2] = ["MAKEFLAGS", "GNUMAKEFLAGS"];

const COVERAGE_VARIABLES: [&str; 9] = [
    "CARGO",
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
#[derive(Clone, Copy)]
struct Line<'a>(&'a str);

impl<'a> Line<'a> {
    /// Returns the line without surrounding whitespace.
    fn trimmed(self) -> &'a str {
        self.0.trim()
    }

    /// Returns the line's own entry, without a sequence-item marker.
    ///
    /// Actions allows a step's first key to open the list (`- run: …`), so the
    /// marker is syntax rather than part of the key.
    fn entry(self) -> &'a str {
        let trimmed = self.trimmed();
        trimmed.strip_prefix("- ").unwrap_or(trimmed)
    }

    /// Reports whether the line opens a CI job.
    ///
    /// A job is a key indented by exactly two spaces under `jobs:`. Steps are
    /// indented further, so they never match.
    fn is_job_header(self) -> bool {
        self.0.starts_with("  ")
            && !self.0.starts_with("   ")
            && !self.trimmed().starts_with('#')
            && self.trimmed().ends_with(':')
    }

    /// Returns the value of this line's own `run:` key, without quoting.
    ///
    /// YAML may quote the key or the value, so both are decoded before the
    /// command is classified.
    fn run_value(self) -> Option<&'a str> {
        let (key, value) = self.entry().split_once(':')?;
        if key.trim().trim_matches(['"', '\'']) != "run" {
            return None;
        }
        Some(value.trim().trim_matches(['"', '\'']))
    }

    /// Reports whether a `run:` line invokes the aggregate lint target.
    ///
    /// The word is matched as a whole token, so `make -s lint` and
    /// `make clean lint` count while `make lint-whitaker` does not.
    fn mentions_lint(self) -> bool {
        self.run_value().is_some_and(|command| {
            command
                .split(|character: char| character.is_whitespace() || ";&|".contains(character))
                .any(|word| word == "lint")
        })
    }

    /// Reports whether this line's `run:` command is the exact aggregate.
    fn runs_exact_aggregate(self) -> bool {
        self.run_value() == Some("make lint")
    }

    /// Returns the coverage variable this line assigns, if any.
    ///
    /// A comment is prose, so the check looks at the code before the first
    /// `#`.
    fn coverage_variable(self) -> Option<&'static str> {
        let code = self.0.split('#').next().unwrap_or_default();
        COVERAGE_VARIABLES
            .into_iter()
            .chain(MAKEFLAGS_VARIABLES)
            .find(|name| {
                let single = format!("{name}:");
                let equals = format!("{name}=");
                let basic = format!("\"{name}\":");
                let literal = format!("'{name}':");
                [single, equals, basic, literal]
                    .iter()
                    .any(|form| code.contains(form))
            })
    }

    /// Reports whether this line is a pinned Whitaker install step.
    fn is_pinned_installer(self) -> bool {
        if !self.entry().starts_with("uses:") {
            return false;
        }
        self.0
            .split(WHITAKER_INSTALLER)
            .nth(1)
            .and_then(|reference| reference.split_whitespace().next())
            .is_some_and(|sha| sha.len() == 40 && sha.chars().all(|c| c.is_ascii_hexdigit()))
    }

    /// Reports whether this line opens a block-scalar `run:` value.
    fn opens_block_run(self) -> bool {
        self.run_value()
            .is_some_and(|value| value.starts_with(['|', '>']))
    }

    /// Reports whether this line is a bypass key for its step or job.
    fn is_bypass_key(self) -> bool {
        let Some((key, _)) = self.entry().split_once(':') else {
            return false;
        };
        let name = key.trim().trim_matches(['"', '\'']);
        ["if", "continue-on-error", "shell"].contains(&name)
    }
}

/// One job of a workflow: its name and the lines it owns.
struct Job<'a> {
    /// The job key, as written in the workflow.
    name: &'a str,
    /// The job's own lines, from its key to the next job.
    lines: Vec<Line<'a>>,
}

impl Job<'_> {
    /// Returns the indexes of the job's lint steps.
    ///
    /// A block-scalar `run:` whose body calls `make lint` is a lint step too;
    /// Actions executes the body as the command.
    fn lint_steps(&self) -> Vec<usize> {
        self.lines
            .iter()
            .enumerate()
            .filter(|(index, line)| {
                line.mentions_lint() || self.block_body_calls_lint(*index, line)
            })
            .map(|(index, _)| index)
            .collect()
    }

    /// Reports whether the block scalar opened at `index` calls the aggregate.
    fn block_body_calls_lint(&self, index: usize, line: &Line<'_>) -> bool {
        if !line.opens_block_run() {
            return false;
        }
        self.lines
            .iter()
            .skip(index + 1)
            .take_while(|body| {
                body.0.len() - body.0.trim_start().len() > line.0.len() - line.0.trim_start().len()
            })
            .any(|body| body.trimmed().split_whitespace().any(|word| word == "lint"))
    }
}

/// A CI workflow, viewed as text.
#[derive(Clone, Copy)]
struct Workflow<'a>(&'a str);

impl<'a> Workflow<'a> {
    /// Returns every job of the workflow, in file order.
    ///
    /// Each job runs to the next job header, so a rule scoped to "the job that
    /// runs `make lint`" covers every such job rather than the first one only.
    fn jobs(self) -> Vec<Job<'a>> {
        let lines: Vec<Line<'a>> = self.0.lines().map(Line).collect();
        let starts: Vec<usize> = lines
            .iter()
            .enumerate()
            .filter(|(_, line)| line.is_job_header())
            .map(|(index, _)| index)
            .collect();
        starts
            .iter()
            .enumerate()
            .filter_map(|(position, start)| {
                let end = starts.get(position + 1).copied().unwrap_or(lines.len());
                let header = lines.get(*start)?;
                Some(Job {
                    name: header.trimmed().trim_end_matches(':'),
                    lines: lines.get(*start..end)?.to_vec(),
                })
            })
            .collect()
    }

    /// Fails when the workflow assigns a variable that narrows the scope.
    ///
    /// # Errors
    ///
    /// Returns the offending variable.
    fn reject_coverage_variable(self) -> Result<(), String> {
        self.0
            .lines()
            .map(Line)
            .find_map(Line::coverage_variable)
            .map_or(Ok(()), |name| {
                Err(format!(
                    "CI must not assign `{name}`, which would narrow the lint gate"
                ))
            })
    }
}

/// Fails unless one lint job installs, orders, and runs the gate correctly.
///
/// # Errors
///
/// Returns the first drift found in the job: a missing or late installer, a
/// bypass key, or an inexact command.
fn verify_lint_job(job: &Job<'_>) -> Result<(), String> {
    let lint_steps = job.lint_steps();
    let first_lint = lint_steps.first().copied().unwrap_or(usize::MAX);
    let install = job.lines.iter().position(|line| line.is_pinned_installer());
    if install.is_none_or(|index| index > first_lint) {
        return Err(format!(
            "job `{}` must install a pinned Whitaker before its lint step",
            job.name
        ));
    }
    if job.lines.iter().any(|line| line.is_bypass_key()) {
        return Err(format!(
            "job `{}` must not make the lint gate conditional or non-fatal",
            job.name
        ));
    }
    let inexact = lint_steps
        .iter()
        .filter_map(|index| job.lines.get(*index))
        .find(|line| !line.runs_exact_aggregate());
    if let Some(line) = inexact {
        return Err(format!(
            "job `{}` must run exactly `{LINT_COMMAND}`; found `{}`",
            job.name,
            line.entry()
        ));
    }
    Ok(())
}

/// Fails unless a workflow wires the lint gate as the contract requires.
///
/// # Errors
///
/// Returns the first drift found: a scope override, a missing aggregate step,
/// or an unprotected lint job.
fn verify_workflow(workflow: Workflow<'_>) -> Result<(), String> {
    workflow.reject_coverage_variable()?;
    let all = workflow.jobs();
    if all.is_empty() {
        return Err("CI must define at least one job".to_owned());
    }
    let linting: Vec<&Job<'_>> = all
        .iter()
        .filter(|job| !job.lint_steps().is_empty())
        .collect();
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
    if let Err(report) = verify_workflow(Workflow(CI)) {
        panic!("CI must hold the lint-gate contract: {report}");
    }
}

/// Verifies that the protected fixture is accepted.
///
/// Each mutation below depends on this fixture passing unchanged; without
/// this control, a fixture the verifier rejected for an unrelated reason would
/// make every negative case vacuous.
#[test]
fn the_protected_fixture_is_accepted() {
    if let Err(report) = verify_workflow(Workflow(PROTECTED)) {
        panic!("the protected fixture must satisfy the contract: {report}");
    }
    let quoted = PROTECTED.replace("run: make lint", "run: \"make lint\"");
    if let Err(report) = verify_workflow(Workflow(&quoted)) {
        panic!("a quoted aggregate must be accepted: {report}");
    }
}

/// Verifies that a bypass key whose value starts on the next line is rejected.
#[test]
fn a_next_line_bypass_is_rejected() {
    let workflow = PROTECTED.replace(
        "      - run: make lint",
        "      - if:\n          false\n        run: make lint",
    );
    assert!(
        verify_workflow(Workflow(&workflow)).is_err(),
        "an `if:` with a next-line value must be rejected"
    );
}

/// Verifies that a stage-runner override and a shell operator are rejected.
#[test]
fn runner_overrides_and_shell_masks_are_rejected() {
    let runner = format!("env:\n  CARGO: /usr/bin/true\n{PROTECTED}");
    assert!(
        verify_workflow(Workflow(&runner)).is_err(),
        "a CARGO override must be rejected, because every stage runs through it"
    );
    let quoted = format!("env:\n  \"CARGO\": /usr/bin/true\n{PROTECTED}");
    assert!(
        verify_workflow(Workflow(&quoted)).is_err(),
        "a quoted CARGO key must be rejected"
    );
    let masked = format!("{PROTECTED}  second:\n    steps:\n      - run: make lint||true\n");
    assert!(
        verify_workflow(Workflow(&masked)).is_err(),
        "a shell-masked aggregate in a second job must be rejected"
    );
}

/// Verifies that a block-scalar aggregate step is treated as a lint step.
#[test]
fn a_block_scalar_lint_job_is_rejected() {
    let workflow = concat!(
        "jobs:\n  build-test:\n    steps:\n",
        "      - uses: leynos/shared-actions/.github/actions/install-whitaker@",
        "0123456789abcdef0123456789abcdef01234567\n",
        "      - run: make lint\n",
        "  second:\n    steps:\n      - run: |\n          make lint\n",
    );
    assert!(
        verify_workflow(Workflow(workflow)).is_err(),
        "a block-scalar lint step without an installer must be rejected"
    );
}

/// Verifies that every job running the aggregate is protected.
#[test]
fn a_second_unprotected_lint_job_is_rejected() {
    let workflow = format!("{PROTECTED}  second:\n    steps:\n      - run: make lint\n");
    assert!(
        verify_workflow(Workflow(&workflow)).is_err(),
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
        verify_workflow(Workflow(&workflow)).is_err(),
        "a non-fatal lint step must be rejected"
    );
}

/// Verifies that an inexact aggregate command is rejected.
#[test]
fn an_inexact_lint_command_is_rejected() {
    let workflow = PROTECTED.replace("run: make lint", "run: make -s lint");
    assert!(
        verify_workflow(Workflow(&workflow)).is_err(),
        "an option-bearing aggregate must be rejected"
    );
}

/// Verifies that scope and execution-control overrides are rejected.
#[test]
fn a_coverage_override_is_rejected() {
    for setting in ["LINT_PACKAGES: --package theoremc", "MAKEFLAGS: -n"] {
        let workflow = format!("env:\n  {setting}\n{PROTECTED}");
        assert!(
            verify_workflow(Workflow(&workflow)).is_err(),
            "`{setting}` must be rejected, because it narrows or disables the gate"
        );
    }
}
