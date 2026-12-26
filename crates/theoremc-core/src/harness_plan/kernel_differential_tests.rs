//! Generated differential tests for the flat scope kernel.
//!
//! The exhaustive oracle in `kernel_oracle_tests.rs` is exact but tiny. These
//! properties reach longer interleavings over a wider key space: sequences of up
//! to twelve events, four binding keys, and six identity keys. The oracle used
//! here is written independently of the kernel -- it states well-formedness
//! directly and searches for the first violation itself -- so agreement is real
//! evidence rather than two copies of one algorithm.
//!
//! The generated cases draw an arbitrary sequence, a repaired well-formed one,
//! or a sequence whose first invalid event breaks competing rules, so accepted
//! sequences with uses are non-vacuous while all invalid shapes remain
//! reachable. `kernel_classification_tests.rs` runs the
//! deterministic 1,024-case differential check, compares every case with the
//! production kernel, and asserts minimum counts for each non-vacuity class.

use proptest::prelude::*;

use super::{ScopeEvent, ScopeViolationKind, first_scope_violation};

/// The binding ordinals the generator may use.
const BINDING_KEYS: std::ops::Range<u32> = 0..4;

/// The identity ordinals the generator may use.
const IDENTITY_KEYS: std::ops::Range<u32> = 0..6;

/// The fixed seed for the deterministic 1,024-case differential run.
pub(super) const SEED: u64 = 0x5A11_0511;

/// The number of generated differential cases.
pub(super) const CASES: u32 = 1_024;

/// One generated event, stated without the production representation.
#[derive(Debug, Clone)]
pub(super) struct GeneratedEvent {
    /// The defined binding, when there is one.
    pub(super) defined: Option<u32>,
    /// The ordered uses.
    pub(super) used: Vec<u32>,
    /// The identity ordinal.
    pub(super) identity: u32,
}

/// Generates one event with zero to three uses.
fn generated_event() -> impl Strategy<Value = GeneratedEvent> {
    (
        prop::option::of(BINDING_KEYS),
        prop::collection::vec(BINDING_KEYS, 0..=3),
        IDENTITY_KEYS,
    )
        .prop_map(|(defined, used, identity)| GeneratedEvent {
            defined,
            used,
            identity,
        })
}

/// Generates a whole sequence of up to twelve events without repair.
fn raw_sequence() -> impl Strategy<Value = Vec<GeneratedEvent>> {
    prop::collection::vec(generated_event(), 0..=12)
}

/// Repairs a raw sequence into a well-formed prefix over the same key space.
///
/// The repair keeps the identity ordinals unique by limiting the sequence to
/// six events, defines binding keys in order up to four, and maps every use to
/// a key defined by its strict prefix. The random branch still generates all
/// invalid shapes; this branch keeps accepted cases non-vacuous.
fn repaired_sequence(raw: &[GeneratedEvent]) -> Vec<GeneratedEvent> {
    let length = raw
        .len()
        .min(usize::try_from(IDENTITY_KEYS.end).expect("the identity range fits usize"));
    raw.iter()
        .take(length)
        .enumerate()
        .map(|(index, event)| {
            let binding_limit =
                usize::try_from(BINDING_KEYS.end).expect("the binding range fits usize");
            let defined_count = index.min(binding_limit);
            let defined = (index < binding_limit)
                .then(|| u32::try_from(index).expect("the bounded index fits u32"));
            let available = u32::try_from(defined_count).expect("the bounded count fits u32");
            let used = if available == 0 {
                Vec::new()
            } else {
                event
                    .used
                    .iter()
                    .map(|key| (*key).min(available - 1))
                    .collect()
            };
            GeneratedEvent {
                defined,
                used,
                identity: u32::try_from(index).expect("the bounded index fits u32"),
            }
        })
        .collect()
}

/// Builds a sequence whose first invalid event breaks all three local rules.
///
/// The first event is an admissible definition; the second repeats its
/// definition and identity while using a key absent from that strict prefix.
/// The remaining raw events keep sequence lengths varied without affecting
/// which event and rule the oracle reports first.
fn competing_sequence(raw: &[GeneratedEvent]) -> Vec<GeneratedEvent> {
    let defined_key = raw
        .first()
        .and_then(|event| event.defined)
        .unwrap_or_default();
    let identity = raw.first().map_or(0, |event| event.identity);
    let undefined_key = u32::from(defined_key == 0);
    let prefix = GeneratedEvent {
        defined: Some(defined_key),
        used: Vec::new(),
        identity,
    };
    let competing = GeneratedEvent {
        defined: Some(defined_key),
        used: vec![undefined_key],
        identity,
    };
    let mut sequence = vec![prefix, competing];
    sequence.extend(raw.iter().skip(2).cloned());
    sequence
}

/// Generates an unconstrained, repaired, or competing-invalid sequence.
pub(super) fn generated_sequence() -> impl Strategy<Value = Vec<GeneratedEvent>> {
    prop_oneof![
        3 => raw_sequence(),
        1 => raw_sequence().prop_map(|raw| repaired_sequence(&raw)),
        2 => raw_sequence().prop_map(|raw| competing_sequence(&raw)),
    ]
}

/// The oracle's verdict for one sequence.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Oracle {
    /// The sequence is well formed.
    Clean,
    /// An event used a binding its prefix does not define.
    UndefinedUse {
        /// The violating event.
        index: usize,
        /// The first undefined use position.
        position: usize,
    },
    /// An event redefined a binding an earlier event defined.
    DuplicateDefinition {
        /// The violating event.
        index: usize,
    },
    /// An event reused an identity.
    DuplicateIdentity {
        /// The violating event.
        index: usize,
    },
}

impl Oracle {
    /// Returns the violating event index, if any.
    pub(super) const fn index(self) -> Option<usize> {
        match self {
            Self::Clean => None,
            Self::UndefinedUse { index, .. }
            | Self::DuplicateDefinition { index }
            | Self::DuplicateIdentity { index } => Some(index),
        }
    }
}

/// States the expected verdict directly, searching the strict prefix each time.
pub(super) fn oracle(sequence: &[GeneratedEvent]) -> Oracle {
    for (index, event) in sequence.iter().enumerate() {
        let defined: Vec<u32> = sequence
            .iter()
            .take(index)
            .filter_map(|earlier| earlier.defined)
            .collect();
        if let Some(position) = event.used.iter().position(|used| !defined.contains(used)) {
            return Oracle::UndefinedUse { index, position };
        }
        if event.defined.is_some_and(|key| defined.contains(&key)) {
            return Oracle::DuplicateDefinition { index };
        }
        let identities: Vec<u32> = sequence
            .iter()
            .take(index)
            .map(|earlier| earlier.identity)
            .collect();
        if identities.contains(&event.identity) {
            return Oracle::DuplicateIdentity { index };
        }
    }
    Oracle::Clean
}

/// Converts a generated sequence into production events.
pub(super) fn to_events(sequence: &[GeneratedEvent]) -> Vec<ScopeEvent> {
    sequence
        .iter()
        .map(|event| ScopeEvent::new(event.defined, event.used.clone(), event.identity))
        .collect()
}

/// Converts the kernel's verdict into the oracle's vocabulary.
pub(super) fn observed(sequence: &[ScopeEvent]) -> Oracle {
    first_scope_violation(sequence).map_or(Oracle::Clean, |violation| match violation.kind() {
        ScopeViolationKind::UndefinedUse { position } => Oracle::UndefinedUse {
            index: violation.index(),
            position,
        },
        ScopeViolationKind::DuplicateDefinition => Oracle::DuplicateDefinition {
            index: violation.index(),
        },
        ScopeViolationKind::DuplicateIdentity => Oracle::DuplicateIdentity {
            index: violation.index(),
        },
    })
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(1_024))]

    /// The kernel agrees with the independent oracle on every generated
    /// sequence, including the reported index and use position.
    #[test]
    fn the_kernel_agrees_with_the_oracle(sequence in generated_sequence()) {
        let events = to_events(&sequence);
        prop_assert_eq!(observed(&events), oracle(&sequence));
    }

    /// A sequence the kernel accepts is exactly one the oracle accepts.
    #[test]
    fn acceptance_agrees(sequence in generated_sequence()) {
        let events = to_events(&sequence);
        prop_assert_eq!(
            first_scope_violation(&events).is_none(),
            oracle(&sequence) == Oracle::Clean,
        );
    }
}
