//! Tests for the flat scope kernel, including its fixed diagnostic precedence.

use rstest::rstest;

use super::{
    ScopeEvent, ScopeViolation, ScopeViolationKind, contains_ordinal, first_scope_violation,
};

/// Builds an event that defines `defined` and uses `used`.
fn event(defined: Option<u32>, used: &[u32], identity: u32) -> ScopeEvent {
    ScopeEvent::new(defined, used.to_vec(), identity)
}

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

#[test]
fn an_empty_sequence_is_well_formed() {
    assert_eq!(
        first_scope_violation(&[]),
        None,
        "a plan with no operations has no scope violation",
    );
}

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

#[test]
fn a_self_reference_is_an_undefined_use() {
    let events = [event(Some(0), &[0], 0)];

    assert_eq!(
        first_scope_violation(&events),
        Some(ScopeViolation::new(
            0,
            ScopeViolationKind::UndefinedUse { position: 0 },
        )),
        "an event never sees its own definition",
    );
}

#[test]
fn a_forward_reference_is_an_undefined_use() {
    let events = [event(None, &[0], 0), event(Some(0), &[], 1)];

    assert_eq!(
        first_scope_violation(&events),
        Some(ScopeViolation::new(
            0,
            ScopeViolationKind::UndefinedUse { position: 0 },
        )),
        "a later definition does not satisfy an earlier use",
    );
}

#[test]
fn a_duplicate_definition_is_reported_at_its_use_free_event() {
    let events = [event(Some(0), &[], 0), event(Some(0), &[], 1)];

    assert_eq!(
        first_scope_violation(&events),
        Some(ScopeViolation::new(
            1,
            ScopeViolationKind::DuplicateDefinition
        )),
        "the second definition of one binding is reported",
    );
}

#[test]
fn a_duplicate_identity_is_reported_without_a_definition() {
    let events = [event(None, &[], 0), event(None, &[], 0)];

    assert_eq!(
        first_scope_violation(&events),
        Some(ScopeViolation::new(
            1,
            ScopeViolationKind::DuplicateIdentity
        )),
        "identities are checked even when an event defines nothing",
    );
}

#[test]
fn the_earliest_undefined_use_position_is_reported() {
    let events = [event(None, &[7, 8, 9], 0)];

    assert_eq!(
        first_scope_violation(&events),
        Some(ScopeViolation::new(
            0,
            ScopeViolationKind::UndefinedUse { position: 0 },
        )),
        "the first undefined use is reported, not a later one",
    );
}

#[test]
fn the_earliest_defined_use_advances_the_reported_position() {
    let events = [event(Some(7), &[], 0), event(None, &[7, 8, 9], 1)];

    assert_eq!(
        first_scope_violation(&events),
        Some(ScopeViolation::new(
            1,
            ScopeViolationKind::UndefinedUse { position: 1 },
        )),
        "a defined first use shifts the reported position",
    );
}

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
