//! Minimum-level and precedence tests for the lint policy contract.
//!
//! These exercise the pure predicates with small synthetic tables. They live
//! apart from the manifest assertions so each file stays inside the 400-line
//! limit, and they cover the ways a declared denial can stop being one: a
//! weaker level, a higher-priority group that contains the lint and resolves
//! to a weaker level, and an equal-priority group that Cargo applies later by
//! its reverse-name order. They also pin that a `forbid` entry cannot be
//! weakened.

use toml::{Table, Value};

use super::baseline::{clippy_groups, rustdoc_groups};
use super::policy::{LintNames, rules_not_denied, rules_outranked_by_a_group};

/// Checks that the level floor accepts `forbid` and rejects `warn`, `allow`, and
/// a missing entry.
#[test]
fn the_minimum_predicate_accepts_stricter_and_rejects_weaker_levels() {
    // The baseline is a floor. A promotion to `forbid` must satisfy it, while a
    // downgrade to `warn` or `allow`, or a deleted entry, must not, or the
    // contract would block a policy increase or hide a decrease.
    let mut table = Table::new();
    for (name, level) in [
        ("denied", "deny"),
        ("forbidden", "forbid"),
        ("warned", "warn"),
        ("allowed", "allow"),
    ] {
        table.insert(name.to_owned(), Value::String(level.to_owned()));
    }
    // Cargo's table spelling must read the same as the bare string, or a rule
    // rewritten the long way would look deleted.
    for (name, level) in [("table_denied", "deny"), ("table_forbidden", "forbid")] {
        let mut entry = Table::new();
        entry.insert("level".to_owned(), Value::String(level.to_owned()));
        entry.insert("priority".to_owned(), Value::Integer(0));
        table.insert(name.to_owned(), Value::Table(entry));
    }
    let names = [
        "denied",
        "forbidden",
        "table_denied",
        "table_forbidden",
        "warned",
        "allowed",
        "absent",
    ];

    let offending = rules_not_denied(&table, LintNames::new(&names));

    assert_eq!(
        offending,
        vec![
            "warned = warn".to_owned(),
            "allowed = allow".to_owned(),
            "absent = <missing>".to_owned(),
        ],
        "only weaker or missing levels should be reported"
    );
}

/// Checks that a higher-priority weakening group overrides a lower individual
/// denial, including the implicit priority zero.
#[test]
fn the_precedence_check_rejects_a_denial_below_a_weaker_group() {
    // A group at priority -1 outranks an individual entry at a lower
    // priority, whatever that entry's level says, so `deny` at -2 is not a
    // denial in effect. The same entry at 0 wins, which is Cargo's default.
    let mut table = Table::new();
    let mut pedantic = Table::new();
    pedantic.insert("level".to_owned(), Value::String("warn".to_owned()));
    pedantic.insert("priority".to_owned(), Value::Integer(-1));
    table.insert("pedantic".to_owned(), Value::Table(pedantic));
    // These are pedantic lints, so the group really does contain them.
    for (name, priority) in [("must_use_candidate", -2), ("implicit_hasher", 0)] {
        let mut entry = Table::new();
        entry.insert("level".to_owned(), Value::String("deny".to_owned()));
        entry.insert("priority".to_owned(), Value::Integer(priority));
        table.insert(name.to_owned(), Value::Table(entry));
    }
    // A bare string entry has no priority key, so it is Cargo's default 0 and
    // outranks the -1 group.
    table.insert(
        "needless_pass_by_value".to_owned(),
        Value::String("deny".to_owned()),
    );

    let outranked = rules_outranked_by_a_group(
        &table,
        LintNames::new(&[
            "must_use_candidate",
            "implicit_hasher",
            "needless_pass_by_value",
            "absent",
        ]),
        clippy_groups,
    );

    assert_eq!(
        outranked,
        vec!["must_use_candidate = effective warn".to_owned()],
        "only the denial below the group's priority should be reported"
    );

    // Raise the group above Cargo's default and the same bare denial loses,
    // which proves the contract reads the implicit priority rather than
    // skipping entries that never spell one out.
    let mut raised = table.clone();
    let mut stronger = Table::new();
    stronger.insert("level".to_owned(), Value::String("warn".to_owned()));
    stronger.insert("priority".to_owned(), Value::Integer(1));
    raised.insert("pedantic".to_owned(), Value::Table(stronger));

    let default_outranked = rules_outranked_by_a_group(
        &raised,
        LintNames::new(&["needless_pass_by_value"]),
        clippy_groups,
    );

    assert_eq!(
        default_outranked,
        vec!["needless_pass_by_value = effective warn".to_owned()],
        "an implicit default priority must be compared with the group's"
    );
}

/// Checks that a group spelled as a bare string, or as a table without
/// `priority`, still outranks a lower denial.
#[test]
fn a_weaker_group_without_a_priority_still_outranks_a_lower_denial() {
    // Cargo reads a bare level string, and a table without `priority`, as
    // priority zero. A denial at -1 therefore loses to either spelling even
    // though neither names a priority, which the contract must detect.
    let mut priority_less = Table::new();
    priority_less.insert("level".to_owned(), Value::String("warn".to_owned()));
    for (label, entry, expected) in [
        ("bare string", Value::String("allow".to_owned()), "allow"),
        (
            "table without priority",
            Value::Table(priority_less),
            "warn",
        ),
    ] {
        let mut table = Table::new();
        table.insert("all".to_owned(), entry);
        let mut denial = Table::new();
        denial.insert("level".to_owned(), Value::String("deny".to_owned()));
        denial.insert("priority".to_owned(), Value::Integer(-1));
        table.insert("result_large_err".to_owned(), Value::Table(denial));

        let outranked = rules_outranked_by_a_group(
            &table,
            LintNames::new(&["result_large_err"]),
            clippy_groups,
        );

        assert_eq!(
            outranked,
            vec![format!("result_large_err = effective {expected}")],
            "a weaker group declared as {label} must outrank the lower denial"
        );
    }
}

/// Checks that a warning-level individual entry cannot re-level unrelated Rust
/// denials.
#[test]
fn an_individual_warning_lint_is_not_treated_as_a_group() {
    // `unexpected_cfgs` is one lint, not a group. Giving it a high priority
    // must not make unrelated Rust denials look outranked.
    let mut table = Table::new();
    let mut unexpected = Table::new();
    unexpected.insert("level".to_owned(), Value::String("warn".to_owned()));
    unexpected.insert("priority".to_owned(), Value::Integer(9));
    table.insert("unexpected_cfgs".to_owned(), Value::Table(unexpected));
    let mut denial = Table::new();
    denial.insert("level".to_owned(), Value::String("deny".to_owned()));
    table.insert("missing_docs".to_owned(), Value::Table(denial));

    let outranked =
        rules_outranked_by_a_group(&table, LintNames::new(&["missing_docs"]), |_| Vec::new());

    assert!(
        outranked.is_empty(),
        "an individual lint must not act as a group, got: {outranked:?}"
    );
}

/// Checks that group membership gates precedence, so `pedantic` cannot override
/// the `restriction` lint `dbg_macro`.
#[test]
fn a_weaker_group_does_not_outrank_a_lint_it_does_not_contain() {
    // `dbg_macro` is a restriction lint, so `pedantic` cannot override it
    // however the priorities compare. The same priorities around a pedantic
    // lint do override it, which proves membership is consulted rather than
    // priority alone.
    let mut table = Table::new();
    let mut pedantic = Table::new();
    pedantic.insert("level".to_owned(), Value::String("warn".to_owned()));
    pedantic.insert("priority".to_owned(), Value::Integer(-1));
    table.insert("pedantic".to_owned(), Value::Table(pedantic));
    for name in ["dbg_macro", "must_use_candidate"] {
        let mut entry = Table::new();
        entry.insert("level".to_owned(), Value::String("deny".to_owned()));
        entry.insert("priority".to_owned(), Value::Integer(-2));
        table.insert(name.to_owned(), Value::Table(entry));
    }

    let outranked = rules_outranked_by_a_group(
        &table,
        LintNames::new(&["dbg_macro", "must_use_candidate"]),
        clippy_groups,
    );

    assert_eq!(
        outranked,
        vec!["must_use_candidate = effective warn".to_owned()],
        "only a denial of a lint in the weaker group should be reported"
    );
}

/// Checks that a stronger group denial outranks a lower individual denial, so
/// the lint stays denied.
#[test]
fn a_stronger_group_keeps_a_denial_it_contains_effective() {
    // `all` and `perf` both contain `result_large_err`. The higher-priority
    // `perf` denial wins over the lower individual denial, so the lint stays
    // denied even though a weaker group sits between them.
    let mut table = Table::new();
    for (name, level, priority) in [
        ("all", "warn", -3),
        ("perf", "deny", -2),
        ("result_large_err", "deny", -4),
    ] {
        let mut entry = Table::new();
        entry.insert("level".to_owned(), Value::String(level.to_owned()));
        entry.insert("priority".to_owned(), Value::Integer(priority));
        table.insert(name.to_owned(), Value::Table(entry));
    }

    let outranked =
        rules_outranked_by_a_group(&table, LintNames::new(&["result_large_err"]), clippy_groups);

    assert!(
        outranked.is_empty(),
        "a stronger group denial keeps the lint denied, got: {outranked:?}"
    );
}

/// Checks Cargo's reverse-name tie order, independent of table insertion order.
#[test]
fn equal_priorities_are_ordered_by_reverse_name() {
    // Cargo sorts equal priorities by reverse lint name, so `all` is applied
    // after `result_large_err` and its warning is effective. The table's
    // insertion order must not change the answer.
    let mut denial = Table::new();
    denial.insert("level".to_owned(), Value::String("deny".to_owned()));
    for group_first in [true, false] {
        let mut table = Table::new();
        if group_first {
            table.insert("all".to_owned(), Value::String("warn".to_owned()));
            table.insert("result_large_err".to_owned(), Value::Table(denial.clone()));
        } else {
            table.insert("result_large_err".to_owned(), Value::Table(denial.clone()));
            table.insert("all".to_owned(), Value::String("warn".to_owned()));
        }

        let outranked = rules_outranked_by_a_group(
            &table,
            LintNames::new(&["result_large_err"]),
            clippy_groups,
        );

        assert_eq!(
            outranked,
            vec!["result_large_err = effective warn".to_owned()],
            "the alphabetically smaller name must be applied last (group_first={group_first})"
        );
    }
}

/// Checks that a `forbid` entry survives a later weaker group, matching rustc.
/// Checks that `rustdoc::all` is modelled, so an allowance above a denial is
/// caught, while an individual denial above a lower-priority group survives.
#[test]
fn a_rustdoc_all_group_is_compared_by_priority() {
    let mut table = Table::new();
    let mut all = Table::new();
    all.insert("level".to_owned(), Value::String("allow".to_owned()));
    all.insert("priority".to_owned(), Value::Integer(1));
    table.insert("all".to_owned(), Value::Table(all));
    table.insert(
        "broken_intra_doc_links".to_owned(),
        Value::String("deny".to_owned()),
    );

    let outranked = rules_outranked_by_a_group(
        &table,
        LintNames::new(&["broken_intra_doc_links"]),
        rustdoc_groups,
    );

    assert_eq!(
        outranked,
        vec!["broken_intra_doc_links = effective allow".to_owned()],
        "a higher-priority rustdoc::all allowance must be reported"
    );

    let mut lower_group = Table::new();
    let mut lower_all = Table::new();
    lower_all.insert("level".to_owned(), Value::String("warn".to_owned()));
    lower_all.insert("priority".to_owned(), Value::Integer(-1));
    lower_group.insert("all".to_owned(), Value::Table(lower_all));
    lower_group.insert(
        "broken_intra_doc_links".to_owned(),
        Value::String("deny".to_owned()),
    );

    let upheld = rules_outranked_by_a_group(
        &lower_group,
        LintNames::new(&["broken_intra_doc_links"]),
        rustdoc_groups,
    );

    assert!(
        upheld.is_empty(),
        "an individual denial above a lower-priority group must survive, got: {upheld:?}"
    );
}

#[test]
fn forbid_is_not_weakened_by_a_later_group() {
    // rustc keeps a forbidden lint forbidden even when a weaker flag is
    // applied later, so the contract must not report that policy as a
    // downgrade.
    let mut table = Table::new();
    let mut forbidden = Table::new();
    forbidden.insert("level".to_owned(), Value::String("forbid".to_owned()));
    forbidden.insert("priority".to_owned(), Value::Integer(-4));
    table.insert("result_large_err".to_owned(), Value::Table(forbidden));
    let mut group = Table::new();
    group.insert("level".to_owned(), Value::String("warn".to_owned()));
    group.insert("priority".to_owned(), Value::Integer(-3));
    table.insert("all".to_owned(), Value::Table(group));

    let outranked =
        rules_outranked_by_a_group(&table, LintNames::new(&["result_large_err"]), clippy_groups);

    assert!(
        outranked.is_empty(),
        "a forbidden lint must not be reported as weakened, got: {outranked:?}"
    );
}
