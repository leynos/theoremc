//! Tests for the flat scope kernel, including its fixed diagnostic precedence.

use rstest::rstest;

use super::{
    ScopeEvent, ScopeViolation, ScopeViolationKind, contains_ordinal, first_scope_violation,
};

/// Builds an event that defines `defined` and uses `used`.
fn event(defined: Option<u32>, used: &[u32], identity: u32) -> ScopeEvent {
    ScopeEvent::new(defined, used.to_vec(), identity)
}

/// `contains_ordinal` reports membership across present, absent, and empty
/// cases.
#[rstest]
#[case::first(&[3, 1, 4], 3, true)]
#[case::middle(&[3, 1, 4], 1, true)]
#[case::last(&[3, 1, 4], 4, true)]
#[case::absent(&[3, 1, 4], 2, false)]
#[case::empty(&[], 0, false)]
fn membership_is_linear_over_the_vector(
    #[case] keys: &[u32],
    #[case] key: u32,
    #[case] expected: bool,
) {
    assert_eq!(
        contains_ordinal(keys, key),
        expected,
        "membership of {key} in {keys:?} must be {expected}",
    );
}

/// An empty event sequence has no scope violation.
#[test]
fn an_empty_sequence_is_well_formed() {
    assert_eq!(
        first_scope_violation(&[]),
        None,
        "a plan with no operations has no scope violation",
    );
}

/// Uses are checked against the strict prefix and accepted when defined.
#[test]
fn a_use_of_an_earlier_definition_is_accepted() {
    let events = [
        event(Some(0), &[], 0),
        event(None, &[0], 1),
        event(Some(1), &[0], 2),
        event(None, &[0, 1], 3),
    ];

    assert_eq!(
        first_scope_violation(&events),
        None,
        "every use sees a definition in its strict prefix",
    );
}

/// One table row: why it is a violation, the sequence, and the expected result.
type ViolationCase = (&'static str, Vec<ScopeEvent>, Option<ScopeViolation>);

/// The single-violation cases, each stating the rule it exercises.
fn violation_cases() -> Vec<ViolationCase> {
    vec![
        (
            "an event never sees its own definition",
            vec![event(Some(0), &[0], 0)],
            Some(ScopeViolation::new(
                0,
                ScopeViolationKind::UndefinedUse { position: 0 },
            )),
        ),
        (
            "a later definition does not satisfy an earlier use",
            vec![event(None, &[0], 0), event(Some(0), &[], 1)],
            Some(ScopeViolation::new(
                0,
                ScopeViolationKind::UndefinedUse { position: 0 },
            )),
        ),
        (
            "the second definition of one binding is reported",
            vec![event(Some(0), &[], 0), event(Some(0), &[], 1)],
            Some(ScopeViolation::new(
                1,
                ScopeViolationKind::DuplicateDefinition,
            )),
        ),
        (
            "identities are checked even when an event defines nothing",
            vec![event(None, &[], 0), event(None, &[], 0)],
            Some(ScopeViolation::new(
                1,
                ScopeViolationKind::DuplicateIdentity,
            )),
        ),
        (
            "the first undefined use is reported, not a later one",
            vec![event(None, &[7, 8, 9], 0)],
            Some(ScopeViolation::new(
                0,
                ScopeViolationKind::UndefinedUse { position: 0 },
            )),
        ),
        (
            "a defined first use shifts the reported position",
            vec![event(Some(7), &[], 0), event(None, &[7, 8, 9], 1)],
            Some(ScopeViolation::new(
                1,
                ScopeViolationKind::UndefinedUse { position: 1 },
            )),
        ),
    ]
}

/// Each single-rule violation reports its index and kind.
#[test]
fn each_single_violation_case_reports_its_violation() {
    for (reason, events, expected) in violation_cases() {
        assert_eq!(
            first_scope_violation(&events),
            expected,
            "{reason}: the sequence {events:?} must report {expected:?}",
        );
    }
}

/// One event reports local rules in use, definition, identity order.
#[rstest]
#[case::undefined_before_duplicate_definition(
    event(Some(0), &[7], 0),
    ScopeViolationKind::UndefinedUse { position: 0 },
)]
#[case::duplicate_definition_before_duplicate_identity(
    event(Some(0), &[], 0),
    ScopeViolationKind::DuplicateDefinition,
)]
fn one_event_reports_scope_before_definition_before_identity(
    #[case] event: ScopeEvent,
    #[case] expected: ScopeViolationKind,
) {
    let events = [event_definition_only(Some(0), 0), event];

    assert_eq!(
        first_scope_violation(&events),
        Some(ScopeViolation::new(1, expected)),
        "the local order is uses, then definitions, then identities",
    );
}

/// Builds an event with a definition and no uses.
fn event_definition_only(defined: Option<u32>, identity: u32) -> ScopeEvent {
    ScopeEvent::new(defined, Vec::new(), identity)
}

/// An earlier undefined use outranks a later duplicate definition.
#[test]
fn the_earliest_operation_wins() {
    let events = [
        event(Some(0), &[], 0),
        event(None, &[1], 1),
        event(Some(0), &[], 2),
    ];

    assert_eq!(
        first_scope_violation(&events),
        Some(ScopeViolation::new(
            1,
            ScopeViolationKind::UndefinedUse { position: 0 },
        )),
        "a later duplicate definition does not displace an earlier undefined use",
    );
}

/// Each violation kind exposes its stable rule name.
#[test]
fn a_violation_kind_names_its_rule() {
    assert_eq!(
        ScopeViolationKind::UndefinedUse { position: 0 }.as_str(),
        "undefined binding",
        "the undefined-use rule has a stable name",
    );
    assert_eq!(
        ScopeViolationKind::DuplicateDefinition.as_str(),
        "duplicate binding definition",
        "the duplicate-definition rule has a stable name",
    );
    assert_eq!(
        ScopeViolationKind::DuplicateIdentity.as_str(),
        "duplicate obligation identity",
        "the duplicate-identity rule has a stable name",
    );
}

/// Length of the long collision-free prefix used for representation evidence.
const LONG_PREFIX: u32 = 2_048;

/// Builds a collision-free prefix of `LONG_PREFIX` events.
fn long_prefix() -> Vec<ScopeEvent> {
    (0..LONG_PREFIX)
        .map(|key| {
            let used = if key == 0 { Vec::new() } else { vec![key - 1] };
            ScopeEvent::new(Some(key), used, key)
        })
        .collect()
}

/// A late violation after a 2,048-event collision-free prefix is still reported.
#[rstest]
#[case::undefined_use(
    ScopeEvent::new(None, vec![LONG_PREFIX], LONG_PREFIX),
    ScopeViolationKind::UndefinedUse { position: 0 },
)]
#[case::duplicate_definition(
    ScopeEvent::new(Some(LONG_PREFIX - 1), Vec::new(), LONG_PREFIX),
    ScopeViolationKind::DuplicateDefinition,
)]
#[case::duplicate_identity(
    ScopeEvent::new(None, vec![LONG_PREFIX - 1], 0),
    ScopeViolationKind::DuplicateIdentity,
)]
fn a_long_collision_free_prefix_reports_a_late_violation(
    #[case] late: ScopeEvent,
    #[case] expected: ScopeViolationKind,
) {
    let mut events = long_prefix();
    events.push(late);
    assert_eq!(
        first_scope_violation(&events),
        Some(ScopeViolation::new(
            usize::try_from(LONG_PREFIX).expect("the long prefix fits usize"),
            expected,
        )),
        "a late violation after {LONG_PREFIX} collision-free events is still found",
    );
}
