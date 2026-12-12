//! Property tests for the lint precedence resolver.
//!
//! The example tests pin specific policies; these properties vary the group
//! names, levels, priorities and entry counts and check the invariants those
//! examples rely on. They live apart from `precedence.rs` so each file stays
//! inside the 400-line limit.

use std::collections::HashSet;

use proptest::prelude::*;
use toml::{Table, Value};

use super::baseline::clippy_groups;
use super::policy::{LintNames, rules_outranked_by_a_group};

/// Baseline Clippy lints with different group memberships.
const LINTS: [&str; 4] = [
    "dbg_macro",
    "must_use_candidate",
    "result_large_err",
    "cast_possible_truncation",
];

/// Clippy group names the generator can use.
const GROUPS: [&str; 6] = [
    "all",
    "pedantic",
    "perf",
    "restriction",
    "nursery",
    "suspicious",
];

/// The four levels a generated entry may declare.
const LEVELS: [&str; 4] = ["allow", "warn", "deny", "forbid"];

/// One generated lint table description.
#[derive(Clone, Debug)]
struct Case {
    /// The individual lint whose effective level is resolved.
    lint: &'static str,
    /// The level of the individual entry.
    level: &'static str,
    /// The individual entry's priority, or `None` for Cargo's default.
    priority: Option<i64>,
    /// Group entries, with the same priority spelling.
    groups: Vec<(&'static str, &'static str, Option<i64>)>,
}

/// Builds one manifest value for a level and optional priority.
fn entry(level: &str, priority: Option<i64>) -> Value {
    priority.map_or_else(
        || Value::String(level.to_owned()),
        |declared| {
            let mut table = Table::new();
            table.insert("level".to_owned(), Value::String(level.to_owned()));
            table.insert("priority".to_owned(), Value::Integer(declared));
            Value::Table(table)
        },
    )
}

/// Inserts the group entries, reversed when `reverse` is set.
fn insert_groups(table: &mut Table, groups: &[(&str, &str, Option<i64>)], reverse: bool) {
    if reverse {
        for (name, level, priority) in groups.iter().rev() {
            table.insert((*name).to_owned(), entry(level, *priority));
        }
    } else {
        for (name, level, priority) in groups {
            table.insert((*name).to_owned(), entry(level, *priority));
        }
    }
}

/// Builds the table, inserting the individual entry last when `reverse`.
fn build(case: &Case, reverse: bool) -> Table {
    let mut table = Table::new();
    if !reverse {
        table.insert(case.lint.to_owned(), entry(case.level, case.priority));
    }
    insert_groups(&mut table, &case.groups, reverse);
    if reverse {
        table.insert(case.lint.to_owned(), entry(case.level, case.priority));
    }
    table
}

/// Generates an individual lint, its entry, and zero to five groups.
fn case_strategy() -> impl Strategy<Value = Case> {
    let group = (
        prop::sample::select(&GROUPS[..]),
        prop::sample::select(&LEVELS[..]),
        prop::option::of(-5i64..=5),
    );
    (
        prop::sample::select(&LINTS[..]),
        prop::sample::select(&LEVELS[..]),
        prop::option::of(-5i64..=5),
        prop::collection::vec(group, 0..=5),
    )
        .prop_map(|(lint, level, priority, groups)| {
            // A TOML table cannot repeat a key, so collapse duplicates before
            // the two insertion orders can disagree about which value wins.
            let mut seen = HashSet::new();
            let deduped = groups
                .into_iter()
                .filter(|(name, _, _)| seen.insert(*name))
                .collect();
            Case {
                lint,
                level,
                priority,
                groups: deduped,
            }
        })
}

proptest! {
    /// A forbidden individual entry is never reported as weakened.
    #[test]
    fn a_forbidden_denial_is_never_reported(case in case_strategy()) {
        prop_assume!(case.level == "forbid");
        let table = build(&case, false);
        let reported = rules_outranked_by_a_group(
            &table,
            LintNames::new(&[case.lint]),
            clippy_groups,
        );
        prop_assert!(
            reported.is_empty(),
            "a forbid entry must survive every group: {:?}",
            reported
        );
    }

    /// Building the same case in the opposite order changes nothing.
    #[test]
    fn insertion_order_does_not_change_the_result(case in case_strategy()) {
        let forward = rules_outranked_by_a_group(
            &build(&case, false),
            LintNames::new(&[case.lint]),
            clippy_groups,
        );
        let reversed = rules_outranked_by_a_group(
            &build(&case, true),
            LintNames::new(&[case.lint]),
            clippy_groups,
        );
        prop_assert_eq!(
            forward,
            reversed,
            "insertion order changed the outcome for {:?}",
            case
        );
    }

    /// A reported denial is reported at a level weaker than `deny`.
    #[test]
    fn every_reported_lint_names_a_weaker_level(case in case_strategy()) {
        let reported = rules_outranked_by_a_group(
            &build(&case, false),
            LintNames::new(&[case.lint]),
            clippy_groups,
        );
        for report in reported {
            prop_assert!(
                report.contains("effective allow") || report.contains("effective warn"),
                "a report must name a weaker effective level: {report}"
            );
        }
    }
}
