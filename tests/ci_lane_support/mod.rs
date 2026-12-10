//! Readers for the CI test and coverage lane contract.
//!
//! The workflows and the nextest profile are read as text, following
//! `build_standard_support`, so the contract needs no YAML or TOML parser. A
//! job is a two-space key under `jobs:`; a step is a list item inside it.
//!
//! Selection parity between the two coverage steps is held separately by
//! `make test-workflow-contracts`; this module holds the job split and the
//! four timeout tiers.

/// A list of complaints about the CI lanes.
pub type Problems = Vec<String>;

/// The pull-request CI workflow.
pub const CI: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/.github/workflows/ci.yml"
));

/// The coverage publisher workflow.
pub const COVERAGE_MAIN: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/.github/workflows/coverage-main.yml"
));

/// The nextest profile that bounds every nextest run.
const NEXTEST: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/.config/nextest.toml"));

/// The ceiling every lane declares, in minutes.
const CEILING_MINUTES: u64 = 360;

/// The nextest suite bound, in seconds.
pub const SUITE_SECONDS: u64 = 270 * 60;

/// The serial nested-build group's per-test bound, in seconds.
pub const NESTED_BUILD_SECONDS: u64 = 120 * 60;

/// The cargo watchdog both coverage steps declare, in seconds.
pub const WATCHDOG_SECONDS: u64 = 19_800;

/// The work outside a watchdog window, from the estate's four-tier rule.
pub const OUTSIDE_WINDOW_SECONDS: u64 = 10 * 60;

/// The margin a ceiling must carry above the watchdog window, from that rule.
pub const CEILING_MARGIN_SECONDS: u64 = 15 * 60;

/// The ceiling converted to seconds.
pub const CEILING_SECONDS: u64 = CEILING_MINUTES * 60;

/// The smallest ceiling the four-tier rule permits, in seconds.
pub const REQUIRED_CEILING_SECONDS: u64 =
    WATCHDOG_SECONDS + OUTSIDE_WINDOW_SECONDS + CEILING_MARGIN_SECONDS;

/// The nextest version `build-test` installs.
///
/// The coverage action's `install_cargo_nextest.py` at the pinned action
/// revision carries the same version, so a bump must move both.
const NEXTEST_VERSION: &str = "0.9.145";

/// One line of a CI workflow.
struct Line<'a>(&'a str);

impl Line<'_> {
    /// Reports whether the line opens a job.
    ///
    /// A job is a key indented by exactly two spaces under `jobs:`. Steps are
    /// indented further, and values under `on:` are indented by four.
    fn is_job_header(&self) -> bool {
        self.0.starts_with("  ")
            && !self.0.starts_with("   ")
            && !self.0.trim_start().starts_with('#')
            && self.0.trim_end().ends_with(':')
    }

    /// Returns the number of leading spaces on the line.
    fn indent(&self) -> usize {
        self.0.len() - self.0.trim_start().len()
    }

    /// Reports whether the line opens a step: a `- ` list item.
    fn opens_step(&self) -> bool {
        self.0.trim_start().starts_with("- ")
    }
}

/// A CI workflow, viewed as text.
struct Workflow<'a>(&'a str);

impl<'a> Workflow<'a> {
    /// Returns the lines of the job named `name`, `None` when it is absent.
    fn job(&self, name: &str) -> Option<Vec<&'a str>> {
        let lines: Vec<&str> = self.0.lines().collect();
        let header = format!("  {name}:");
        let start = lines.iter().position(|line| *line == header)?;
        let end = lines
            .iter()
            .skip(start + 1)
            .position(|line| Line(line).is_job_header())
            .map_or(lines.len(), |offset| start + 1 + offset);
        Some(lines.get(start..end)?.to_vec())
    }
}

/// Returns the lines of the step holding the line at `at`.
///
/// The step runs from its own list item to the line before the next step, or
/// to the end of the job.
fn step_lines<'a>(lines: &[&'a str], at: usize) -> Vec<&'a str> {
    let here = Line(lines.get(at).copied().unwrap_or_default());
    let starts_the_step = |index: &usize| {
        lines.get(*index).is_some_and(|raw| {
            let line = Line(raw);
            line.opens_step() && (*index == at || line.indent() < here.indent())
        })
    };
    let start = (0..=at).rev().find(starts_the_step).unwrap_or(at);
    let step_indent = lines.get(start).map_or(0, |line| Line(line).indent());
    let ends_the_step = |index: &usize| {
        lines.get(*index).is_some_and(|raw| {
            let line = Line(raw);
            !line.0.trim().is_empty()
                && (line.indent() < step_indent
                    || (line.opens_step() && line.indent() <= step_indent))
        })
    };
    let end = (at + 1..lines.len())
        .find(ends_the_step)
        .unwrap_or(lines.len());
    lines.get(start..end).unwrap_or_default().to_vec()
}

/// Returns the coverage step's lines in a job, empty when the job has none.
fn coverage_step<'a>(job: &[&'a str]) -> Vec<&'a str> {
    let Some(at) = job.iter().position(|line| {
        !line.trim_start().starts_with('#') && line.contains("generate-coverage@")
    }) else {
        return Vec::new();
    };
    step_lines(job, at)
}

/// The separator a configuration syntax writes between a key and its value.
#[derive(Clone, Copy)]
enum Syntax {
    /// YAML's `key: value`.
    Yaml,
    /// TOML's `key = value`.
    Toml,
}

impl Syntax {
    /// Returns the separator between a key and its value.
    const fn separator(self) -> &'static str {
        match self {
            Self::Yaml => ":",
            Self::Toml => " = ",
        }
    }
}

/// Returns the value of a `key` entry in a block, with quotes trimmed.
fn entry<'a>(block: &[&'a str], key: &str, syntax: Syntax) -> Option<&'a str> {
    for line in block {
        let Some(rest) = line.trim().strip_prefix(key) else {
            continue;
        };
        let Some(found) = rest.strip_prefix(syntax.separator()) else {
            continue;
        };
        return Some(found.trim().trim_matches(['"', '\'']));
    }
    None
}

/// Parses a nextest duration such as `270m` or `60s` into seconds.
///
/// ```text
/// duration_seconds("270m") == Some(16_200)
/// duration_seconds("60s")  == Some(60)
/// duration_seconds("2h")   == None
/// ```
pub fn duration_seconds(text: &str) -> Option<u64> {
    let trimmed = text.trim().trim_matches(['"', '\'']);
    let mut chars = trimmed.chars();
    let unit = chars.next_back()?;
    let amount = chars.as_str().parse::<u64>().ok()?;
    match unit {
        's' => Some(amount),
        'm' => amount.checked_mul(60),
        _ => None,
    }
}

/// Returns the default profile's suite-wide bound, in seconds.
fn suite_seconds() -> Option<u64> {
    let lines: Vec<&str> = NEXTEST.lines().collect();
    entry(&lines, "global-timeout", Syntax::Toml).and_then(duration_seconds)
}

/// The filter marker that identifies the compiler-work override.
///
/// A second override joins the group with a smaller allowance, so the
/// `test-group` field alone does not identify this bound.
const COMPILER_WORK_MARKER: &str = "binary_id(=theoremc-macros::expand)";

/// Returns the serial nested-build group's per-test bound, in seconds.
///
/// The override is selected by its filter and group fields rather than by its
/// position, so the profile's table order does not change the result.
/// ```text
/// nested_build_seconds(GROUP_AFTER_OVERRIDES) == Some(7_200)
/// ```
pub fn nested_build_seconds(nextest: &str) -> Option<u64> {
    let lines: Vec<&str> = nextest.lines().collect();
    let mut starts = lines.iter().enumerate().filter_map(|(index, line)| {
        (line.trim() == "[[profile.default.overrides]]").then_some(index)
    });
    starts.find_map(|start| {
        let end = lines
            .iter()
            .skip(start + 1)
            .position(|line| line.trim_start().starts_with('['))
            .map_or(lines.len(), |offset| start + 1 + offset);
        let block = lines.get(start..end)?;
        let is_compiler_work = entry(block, "filter", Syntax::Toml)?.contains(COMPILER_WORK_MARKER)
            && entry(block, "test-group", Syntax::Toml)? == "nested-cargo-builds";
        if !is_compiler_work {
            return None;
        }
        slow_timeout_seconds(block)
    })
}

/// Returns a block's `slow-timeout` declaration in seconds.
fn slow_timeout_seconds(block: &[&str]) -> Option<u64> {
    let slow = *block
        .iter()
        .find(|line| line.trim_start().starts_with("slow-timeout"))?;
    let period = slow.split("period = ").nth(1)?.split(',').next()?.trim();
    let terminate = slow
        .split("terminate-after = ")
        .nth(1)?
        .trim()
        .trim_end_matches('}')
        .trim()
        .parse::<u64>()
        .ok()?;
    duration_seconds(period)?.checked_mul(terminate)
}

/// Returns the complaint when the four timeout tiers do not nest.
///
/// The tiers are the nested-build per-test bound, the nextest suite bound,
/// the cargo watchdog, and the job ceiling. The ceiling must also contain
/// the work outside the watchdog window and a margin, so a cancelled job
/// cannot discard the watchdog's own report.
/// ```text
/// tier_problem(7_200, 16_200, 19_800, 21_600) == None
/// tier_problem(7_200, 16_200, 16_200, 21_600) != None
/// ```
pub fn tier_problem(nested: u64, suite: u64, watchdog: u64, ceiling: u64) -> Option<String> {
    if nested >= suite {
        return Some(format!(
            "the nested-build bound ({nested} s) is not below the suite bound ({suite} s)"
        ));
    }
    if suite >= watchdog {
        return Some(format!(
            "the suite bound ({suite} s) is not below the cargo watchdog ({watchdog} s)"
        ));
    }
    let required = watchdog
        .saturating_add(OUTSIDE_WINDOW_SECONDS)
        .saturating_add(CEILING_MARGIN_SECONDS);
    if ceiling <= required {
        return Some(format!(
            "the job ceiling ({ceiling} s) is not above {required} s, the watchdog plus the \
             work outside it and a margin"
        ));
    }
    None
}

/// Returns the complaints about the three lane ceilings.
pub fn ceiling_problems() -> Problems {
    let mut problems = Problems::new();
    for (file, text, name) in [
        ("ci.yml", CI, "build-test"),
        ("ci.yml", CI, "coverage"),
        ("coverage-main.yml", COVERAGE_MAIN, "coverage-upload"),
    ] {
        let Some(job) = Workflow(text).job(name) else {
            problems.push(format!("{file}: no `{name}` job"));
            continue;
        };
        let declared =
            entry(&job, "timeout-minutes", Syntax::Yaml).and_then(|raw| raw.parse::<u64>().ok());
        if declared != Some(CEILING_MINUTES) {
            problems.push(format!(
                "{file}:{name}: timeout-minutes is {declared:?}, not {CEILING_MINUTES}"
            ));
        }
    }
    problems
}

/// Returns the complaints about the watchdog each coverage step declares.
pub fn watchdog_problems() -> Problems {
    let mut problems = Problems::new();
    for (file, text, name) in [
        ("ci.yml", CI, "coverage"),
        ("coverage-main.yml", COVERAGE_MAIN, "coverage-upload"),
    ] {
        let Some(job) = Workflow(text).job(name) else {
            problems.push(format!("{file}: no `{name}` job"));
            continue;
        };
        let step = coverage_step(&job);
        if step.is_empty() {
            problems.push(format!("{file}:{name}: no generate-coverage step"));
            continue;
        }
        let declared = entry(&step, "cargo-wait-timeout", Syntax::Yaml)
            .and_then(|raw| raw.parse::<u64>().ok());
        if declared != Some(WATCHDOG_SECONDS) {
            problems.push(format!(
                "{file}:{name}: cargo-wait-timeout is {declared:?}, not {WATCHDOG_SECONDS}"
            ));
        }
    }
    problems
}

/// Returns the complaints about the test and coverage lanes sharing one job.
pub fn separation_problems() -> Problems {
    let workflow = Workflow(CI);
    let mut problems = Problems::new();
    let Some(build_test) = workflow.job("build-test") else {
        return vec!["ci.yml: no `build-test` job".to_owned()];
    };
    let Some(coverage) = workflow.job("coverage") else {
        return vec!["ci.yml: no `coverage` job".to_owned()];
    };
    if !build_test
        .iter()
        .any(|line| line.trim() == "run: make test")
    {
        problems.push("ci.yml: build-test does not run `make test`".to_owned());
    }
    if coverage.iter().any(|line| line.trim() == "run: make test") {
        problems
            .push("ci.yml: coverage runs `make test`, so the lanes are not independent".to_owned());
    }
    if build_test
        .iter()
        .any(|line| !line.trim_start().starts_with('#') && line.contains("generate-coverage@"))
    {
        problems.push("ci.yml: build-test still measures coverage".to_owned());
    }
    problems
}

/// Returns the complaints about the nextest version `build-test` installs.
pub fn nextest_pin_problems() -> Problems {
    let Some(build_test) = Workflow(CI).job("build-test") else {
        return vec!["ci.yml: no `build-test` job".to_owned()];
    };
    let install = format!("run: cargo install cargo-nextest --version {NEXTEST_VERSION} --locked");
    if build_test.iter().any(|line| line.trim() == install) {
        Vec::new()
    } else {
        vec![format!("ci.yml: build-test does not run `{install}`")]
    }
}

/// Returns the complaints about the nextest bounds and their tiers.
pub fn timeout_tier_problems() -> Problems {
    let mut problems = Problems::new();
    let Some(suite) = suite_seconds() else {
        return vec!["nextest.toml: no parseable default global-timeout".to_owned()];
    };
    let Some(nested) = nested_build_seconds(NEXTEST) else {
        return vec!["nextest.toml: no parseable nested-build slow-timeout".to_owned()];
    };
    if suite != SUITE_SECONDS {
        problems.push(format!(
            "nextest.toml: the suite bound is {suite} s, not {SUITE_SECONDS} s"
        ));
    }
    if nested != NESTED_BUILD_SECONDS {
        problems.push(format!(
            "nextest.toml: the nested-build bound is {nested} s, not {NESTED_BUILD_SECONDS} s"
        ));
    }
    if let Some(problem) = tier_problem(nested, suite, WATCHDOG_SECONDS, CEILING_SECONDS) {
        problems.push(format!("nextest.toml: {problem}"));
    }
    problems
}
