//! Minimum-level and precedence tests for the lint policy contract.
//!
//! These exercise the pure predicates with small synthetic tables. They live
//! apart from the manifest assertions so each file stays inside the 400-line
//! limit, and they cover the ways a declared denial can stop being one: a
//! weaker level, and a higher-priority group that contains the lint and
//! resolves to a weaker level.

use toml::{Table, Value};

use super::baseline::clippy_groups;
use super::policy::{LintNames, rules_not_denied, rules_outranked_by_a_group};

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

#[test]
fn the_last_entry_at_the_highest_priority_decides() {
    // Cargo keeps manifest order for equal priorities and rustc lets the last
    // applicable flag win. This also guards `toml`'s `preserve_order` feature:
    // without it the table would iterate alphabetically and both cases would
    // resolve the same way.
    let mut group_last = Table::new();
    let mut denial = Table::new();
    denial.insert("level".to_owned(), Value::String("deny".to_owned()));
    group_last.insert("result_large_err".to_owned(), Value::Table(denial.clone()));
    group_last.insert("all".to_owned(), Value::String("warn".to_owned()));

    let outranked = rules_outranked_by_a_group(
        &group_last,
        LintNames::new(&["result_large_err"]),
        clippy_groups,
    );

    assert_eq!(
        outranked,
        vec!["result_large_err = effective warn".to_owned()],
        "the later entry at the same priority must decide the level"
    );

    let mut individual_last = Table::new();
    individual_last.insert("all".to_owned(), Value::String("warn".to_owned()));
    individual_last.insert("result_large_err".to_owned(), Value::Table(denial));

    let upheld = rules_outranked_by_a_group(
        &individual_last,
        LintNames::new(&["result_large_err"]),
        clippy_groups,
    );

    assert!(
        upheld.is_empty(),
        "the individual entry last at the same priority must keep the denial"
    );
}
