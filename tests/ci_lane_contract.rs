//! Contract tests for the CI test and coverage lanes.
//!
//! `make test` runs in the `build-test` job, while coverage measures in its
//! own job in the pull-request workflow and in the publisher. Each job
//! declares the same ceiling, both coverage steps carry the same cargo
//! watchdog, and the nextest bounds nest below that watchdog. The workflows
//! and the nextest profile are read as text, so a job-shape or timeout edit
//! that outgrows its tier fails here rather than only in a cancelled hosted
//! run.
//!
//! Selection parity between the two coverage steps is held separately by
//! `make test-workflow-contracts`; `ci_lane_support` holds the job split and
//! the four timeout tiers.

#[path = "ci_lane_support/mod.rs"]
mod ci_lane_support;

use ci_lane_support::{
    CEILING_MARGIN_SECONDS, CEILING_SECONDS, NESTED_BUILD_SECONDS, OUTSIDE_WINDOW_SECONDS,
    REQUIRED_CEILING_SECONDS, SUITE_SECONDS, WATCHDOG_SECONDS, ceiling_problems, duration_seconds,
    nested_build_seconds, nextest_pin_problems, separation_problems, tier_problem,
    timeout_tier_problems, watchdog_problems,
};
use proptest::prelude::*;
use rstest::rstest;

/// Turns a list of complaints into a test result.
fn none_of(problems: &[String]) -> Result<(), String> {
    if problems.is_empty() {
        Ok(())
    } else {
        Err(format!("{problems:#?}"))
    }
}

/// Every lane declares the ceiling the four-tier rule above it requires.
#[test]
fn each_lane_declares_the_job_ceiling() -> Result<(), String> {
    none_of(&ceiling_problems())
}

/// Both coverage steps size the cargo watchdog to the nextest budget.
#[test]
fn each_coverage_step_carries_the_watchdog() -> Result<(), String> {
    none_of(&watchdog_problems())
}

/// `make test` stays in `build-test`, so neither lane can consume the other's
/// allowance or hide its failure.
#[test]
fn coverage_stays_out_of_the_test_job() -> Result<(), String> {
    none_of(&separation_problems())
}

/// `build-test` installs the pinned nextest the coverage job no longer
/// provisions for it.
#[test]
fn build_test_installs_the_pinned_nextest() -> Result<(), String> {
    none_of(&nextest_pin_problems())
}

/// The nextest bounds nest below the watchdog and the ceiling above both.
#[test]
fn nextest_bounds_nest_below_the_watchdog_and_ceiling() -> Result<(), String> {
    none_of(&timeout_tier_problems())
}

/// A profile whose group table precedes the overrides.
const GROUP_BEFORE_OVERRIDES: &str = concat!(
    "[test-groups.nested-cargo-builds]\n",
    "max-threads = 1\n\n",
    "[[profile.default.overrides]]\n",
    "filter = 'binary_id(=theoremc-macros::expand)'\n",
    "test-group = \"nested-cargo-builds\"\n",
    "slow-timeout = { period = \"60s\", terminate-after = 120 }\n"
);

/// A profile whose group table follows the overrides.
const GROUP_AFTER_OVERRIDES: &str = concat!(
    "[[profile.default.overrides]]\n",
    "filter = 'binary_id(=theoremc-macros::expand)'\n",
    "test-group = \"nested-cargo-builds\"\n",
    "slow-timeout = { period = \"60s\", terminate-after = 120 }\n\n",
    "[test-groups.nested-cargo-builds]\n",
    "max-threads = 1\n"
);

/// A profile whose smaller resolution override precedes the compiler-work one.
const RESOLUTION_OVERRIDE_FIRST: &str = concat!(
    "[test-groups.nested-cargo-builds]\n",
    "max-threads = 1\n\n",
    "[[profile.default.overrides]]\n",
    "filter = 'binary(=workspace_resolution)'\n",
    "test-group = \"nested-cargo-builds\"\n",
    "slow-timeout = { period = \"10s\", terminate-after = 3 }\n\n",
    "[[profile.default.overrides]]\n",
    "filter = 'binary_id(=theoremc-macros::expand)'\n",
    "test-group = \"nested-cargo-builds\"\n",
    "slow-timeout = { period = \"60s\", terminate-after = 120 }\n"
);

/// The bound survives table reordering and selects the compiler-work override
/// by its fields rather than by its position.
#[rstest]
#[case(GROUP_BEFORE_OVERRIDES)]
#[case(GROUP_AFTER_OVERRIDES)]
#[case(RESOLUTION_OVERRIDE_FIRST)]
fn nested_build_bound_survives_table_reordering(#[case] nextest: &str) {
    assert_eq!(
        nested_build_seconds(nextest),
        Some(NESTED_BUILD_SECONDS),
        "nested_build_seconds did not read the compiler-work override"
    );
}

/// One candidate set of the four timeout tiers, in seconds.
#[derive(Debug)]
struct Tiers {
    /// The serial nested-build group's per-test bound.
    nested: u64,
    /// The nextest suite bound.
    suite: u64,
    /// The cargo watchdog.
    watchdog: u64,
    /// The job ceiling.
    ceiling: u64,
}

/// The tier rule rejects budgets that do not nest, so the live values pass
/// because the rule is satisfied rather than because it accepts anything.
#[rstest]
#[case(
    Tiers {
        nested: NESTED_BUILD_SECONDS,
        suite: SUITE_SECONDS,
        watchdog: WATCHDOG_SECONDS,
        ceiling: CEILING_SECONDS,
    },
    true
)]
#[case(
    Tiers {
        nested: NESTED_BUILD_SECONDS,
        suite: NESTED_BUILD_SECONDS,
        watchdog: WATCHDOG_SECONDS,
        ceiling: CEILING_SECONDS,
    },
    false
)]
#[case(
    Tiers {
        nested: NESTED_BUILD_SECONDS,
        suite: SUITE_SECONDS,
        watchdog: SUITE_SECONDS,
        ceiling: CEILING_SECONDS,
    },
    false
)]
#[case(
    Tiers {
        nested: NESTED_BUILD_SECONDS,
        suite: SUITE_SECONDS,
        watchdog: WATCHDOG_SECONDS,
        ceiling: REQUIRED_CEILING_SECONDS,
    },
    false
)]
#[case(
    Tiers {
        nested: NESTED_BUILD_SECONDS,
        suite: SUITE_SECONDS,
        watchdog: WATCHDOG_SECONDS,
        ceiling: REQUIRED_CEILING_SECONDS + 1,
    },
    true
)]
#[case(
    Tiers {
        nested: 0,
        suite: 1,
        watchdog: u64::MAX,
        ceiling: u64::MAX,
    },
    false
)]
#[case(
    Tiers {
        nested: 0,
        suite: 1,
        watchdog: u64::MAX - 1_501,
        ceiling: u64::MAX,
    },
    true
)]
fn the_tier_rule_accepts_only_nested_budgets(#[case] tiers: Tiers, #[case] is_nested: bool) {
    let problem = tier_problem(tiers.nested, tiers.suite, tiers.watchdog, tiers.ceiling);
    assert_eq!(
        problem.is_none(),
        is_nested,
        "tier_problem({tiers:?}) returned {problem:?}"
    );
}

/// Duration parsing covers the units the profile uses and rejects the rest.
#[rstest]
#[case("270m", Some(16_200))]
#[case("60s", Some(60))]
#[case("45m", Some(2_700))]
#[case("2h", None)]
#[case("", None)]
fn durations_parse_only_seconds_and_minutes(#[case] text: &str, #[case] expected: Option<u64>) {
    assert_eq!(
        duration_seconds(text),
        expected,
        "duration_seconds({text:?})"
    );
}

proptest! {
    /// The tier rule accepts exactly the budget sets that nest.
    #[test]
    fn tier_problem_accepts_exactly_nested_budgets(
        nested in 0u64..=u64::MAX,
        suite in 0u64..=u64::MAX,
        watchdog in 0u64..=u64::MAX,
        ceiling in 0u64..=u64::MAX,
    ) {
        let required = watchdog
            .saturating_add(OUTSIDE_WINDOW_SECONDS)
            .saturating_add(CEILING_MARGIN_SECONDS);
        let is_nested = nested < suite && suite < watchdog && ceiling > required;
        prop_assert_eq!(
            tier_problem(nested, suite, watchdog, ceiling).is_none(),
            is_nested
        );
    }

    /// A generated amount parses in the unit it names, and overflow is absent.
    #[test]
    fn duration_parses_generated_amounts(amount in 0u64..=u64::MAX, unit in "[sm]") {
        let text = format!("{amount}{unit}");
        let expected = if unit == "s" { Some(amount) } else { amount.checked_mul(60) };
        prop_assert_eq!(duration_seconds(&text), expected);
    }

    /// Any other trailing unit is not a duration.
    #[test]
    fn duration_rejects_other_units(
        amount in 0u64..=u64::MAX,
        unit in any::<char>()
            .prop_filter("only s and m are units", |candidate| {
                *candidate != 's' && *candidate != 'm'
            }),
    ) {
        let text = format!("{amount}{unit}");
        prop_assert_eq!(duration_seconds(&text), None);
    }
}
