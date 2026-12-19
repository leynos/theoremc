//! The flat binding-scope kernel.
//!
//! A plan's operations become a finite ordered sequence of [`ScopeEvent`]s.
//! Each event carries only what scope checking needs: an optional *defined*
//! binding ordinal, an ordered sequence of *used* binding ordinals, and an
//! identity ordinal. All three are ordinals interned by the operation adapter,
//! because the verified kernel works in integers and knows nothing of names or
//! obligations.
//!
//! The kernel reports the first scope violation in *operation* order, applying
//! a fixed precedence at one event: an undefined use (reported at its ordered
//! use position), then a duplicate definition, then a duplicate identity. Uses
//! are checked against the *strict prefix*, so an event never sees its own
//! definition and `let x = f(x)` is reported rather than silently accepted.
//! The precedence is part of the contract, not an implementation detail: a
//! diagnostic must name the same defect every time, and a reviewer must be able
//! to predict which one (`INV-scope`, `INV-unique-binding`,
//! `INV-unique-identity`).
//!
//! # What is proved, and where
//!
//! `verus/scope_kernel.rs` states the mathematical model over arbitrary finite
//! sequences and proves `L-prefix`, `L-sound`, `L-complete`, the strengthened
//! exact `L-first` (the reported kind is the local rule at the least index,
//! with the first undefined-use position, and the executable result equals
//! `scan(events@)`), and `L-renaming` (independent injective binding and
//! identity renamings preserve the scan result). The executable bodies live in
//! `verus/scope_kernel/exec.rs` between `MIRROR` markers. The checker in
//! `crates/theoremc-runner/tests/verus_mirror.rs` validates that every dropped
//! `// ghost` line is proof-only, then requires the remaining copies to equal
//! the marked bodies here after comments and whitespace are normalized. The
//! checker compares marked bodies only, not signatures, data definitions,
//! callers, or the operation adapter. The proof therefore applies to the code
//! that ships, within that stated mirror boundary.
//!
//! The ordinals are *ephemeral*: the adapter assigns them per validation run and
//! they never leave it. Structural identity and diagnostics keep the domain
//! values (decision D23).
//!
//! Every slice access goes through an accessor returning an `Option`. That is
//! the workspace rule for production code, and it also gives the proof exactly
//! one shape to reason about: each accessor states which element it returned.

/// One operation, reduced to what scope checking needs.
///
/// # Examples
///
/// ```
/// use theoremc_core::harness_plan::ScopeEvent;
///
/// let definition = ScopeEvent::new(Some(0), Vec::new(), 0);
/// assert_eq!(
///     definition.defined(),
///     Some(0),
///     "the event exposes its binding definition",
/// );
/// assert!(
///     definition.used().is_empty(),
///     "a definition-only event has no uses",
/// );
///
/// let use_of_zero = ScopeEvent::new(None, vec![0], 1);
/// assert_eq!(
///     use_of_zero.identity(),
///     1,
///     "the event exposes its identity",
/// );
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScopeEvent {
    /// The binding ordinal this event defines, when it defines one.
    defined: Option<u32>,
    /// The binding ordinals this event uses, in argument traversal order.
    used: Vec<u32>,
    /// The obligation identity ordinal this event introduces.
    identity: u32,
}

impl ScopeEvent {
    /// Builds one event from already-interned ordinals.
    #[must_use]
    pub const fn new(defined: Option<u32>, used: Vec<u32>, identity: u32) -> Self {
        Self {
            defined,
            used,
            identity,
        }
    }

    /// Returns the binding ordinal this event defines.
    #[must_use]
    pub const fn defined(&self) -> Option<u32> {
        self.defined
    }

    /// Returns the binding ordinals this event uses, in traversal order.
    #[must_use]
    pub fn used(&self) -> &[u32] {
        &self.used
    }

    /// Returns the obligation identity ordinal this event introduces.
    #[must_use]
    pub const fn identity(&self) -> u32 {
        self.identity
    }
}

/// Which scope rule an event broke.
///
/// # Examples
///
/// ```
/// use theoremc_core::harness_plan::ScopeViolationKind;
///
/// assert_ne!(
///     ScopeViolationKind::UndefinedUse { position: 0 },
///     ScopeViolationKind::UndefinedUse { position: 1 },
///     "a use position distinguishes two undefined uses",
/// );
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ScopeViolationKind {
    /// A use had no earlier definition.
    UndefinedUse {
        /// The zero-based position of the use in the event's ordered uses.
        position: usize,
    },
    /// The event defined a binding an earlier event already defined.
    DuplicateDefinition,
    /// The event's identity ordinal was already used.
    DuplicateIdentity,
}

impl ScopeViolationKind {
    /// Returns the rule's name in a diagnostic.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::UndefinedUse { .. } => "undefined binding",
            Self::DuplicateDefinition => "duplicate binding definition",
            Self::DuplicateIdentity => "duplicate obligation identity",
        }
    }
}

/// The first scope violation the kernel found.
///
/// # Examples
///
/// ```
/// use theoremc_core::harness_plan::{ScopeViolation, ScopeViolationKind};
///
/// let violation = ScopeViolation::new(2, ScopeViolationKind::DuplicateIdentity);
/// assert_eq!(violation.index(), 2, "the violation keeps its index");
/// assert_eq!(
///     violation.kind(),
///     ScopeViolationKind::DuplicateIdentity,
///     "the violation keeps its kind",
/// );
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ScopeViolation {
    /// The zero-based operation index of the violating event.
    index: usize,
    /// Which scope rule the event broke.
    kind: ScopeViolationKind,
}

impl ScopeViolation {
    /// Records a violation.
    #[must_use]
    pub const fn new(index: usize, kind: ScopeViolationKind) -> Self {
        Self { index, kind }
    }

    /// Returns the violating operation index.
    #[must_use]
    pub const fn index(self) -> usize {
        self.index
    }

    /// Returns the broken rule.
    #[must_use]
    pub const fn kind(self) -> ScopeViolationKind {
        self.kind
    }
}

/// Returns the ordinal at one position, which the scans compare.
fn ordinal_at(keys: &[u32], index: usize) -> Option<u32> {
    // MIRROR-BEGIN scope_ordinal_at
    keys.get(index).copied()
    // MIRROR-END scope_ordinal_at
}

/// Returns the event at one position.
fn event_at(events: &[ScopeEvent], index: usize) -> Option<&ScopeEvent> {
    // MIRROR-BEGIN scope_event_at
    events.get(index)
    // MIRROR-END scope_event_at
}

/// Returns the use ordinal at one position within `event`.
fn use_at(event: &ScopeEvent, position: usize) -> Option<u32> {
    // MIRROR-BEGIN scope_use_at
    event.used.get(position).copied()
    // MIRROR-END scope_use_at
}

/// Reports whether `keys` contains `key`.
///
/// Linear membership in an ordered vector, deliberately: the proof and the
/// executable code share one comparison, so no hash function or custom
/// equality can hide a semantic difference between them.
///
/// # Examples
///
/// ```
/// use theoremc_core::harness_plan::contains_ordinal;
///
/// assert!(
///     contains_ordinal(&[3, 1, 4], 1),
///     "1 is present in the prefix",
/// );
/// assert!(
///     !contains_ordinal(&[3, 1, 4], 2),
///     "2 is absent from the prefix",
/// );
/// assert!(!contains_ordinal(&[], 0), "an empty prefix defines nothing");
/// ```
#[must_use]
pub fn contains_ordinal(keys: &[u32], key: u32) -> bool {
    // MIRROR-BEGIN scope_contains_ordinal
    let mut index = 0;
    while index < keys.len() {
        let candidate = ordinal_at(keys, index);
        if candidate == Some(key) {
            return true;
        }
        index += 1;
    }
    false
    // MIRROR-END scope_contains_ordinal
}

/// Returns the first undefined use of `event`, as its ordered position.
fn first_undefined_use(event: &ScopeEvent, prior: &[u32]) -> Option<usize> {
    // MIRROR-BEGIN scope_first_undefined_use
    let mut position = 0;
    while position < event.used.len() {
        let key = use_at(event, position)?;
        if !contains_ordinal(prior, key) {
            return Some(position);
        }
        position += 1;
    }
    None
    // MIRROR-END scope_first_undefined_use
}

/// Returns which scope rule `event` breaks against the prefix before it.
///
/// Splitting the checks out of the scan keeps each function's nesting shallow:
/// the scan contributes the loop, and this helper contributes the rules. The
/// order of the checks *is* the contract (uses, then definitions, then
/// identities), so it stays visible in one place.
fn violation_kind(
    event: &ScopeEvent,
    prior_bindings: &[u32],
    prior_identities: &[u32],
) -> Option<ScopeViolationKind> {
    // MIRROR-BEGIN scope_violation_kind
    if let Some(position) = first_undefined_use(event, prior_bindings) {
        return Some(ScopeViolationKind::UndefinedUse { position });
    }
    if definition_repeats(event, prior_bindings) {
        return Some(ScopeViolationKind::DuplicateDefinition);
    }
    if contains_ordinal(prior_identities, event.identity) {
        return Some(ScopeViolationKind::DuplicateIdentity);
    }
    None
    // MIRROR-END scope_violation_kind
}

/// Reports whether `event` defines a binding the prefix already defines.
fn definition_repeats(event: &ScopeEvent, prior_bindings: &[u32]) -> bool {
    // MIRROR-BEGIN scope_definition_repeats
    matches!(event.defined, Some(key) if contains_ordinal(prior_bindings, key))
    // MIRROR-END scope_definition_repeats
}

/// Returns the first scope violation in `events`, if any.
///
/// # Examples
///
/// ```
/// use theoremc_core::harness_plan::{
///     ScopeEvent, ScopeViolationKind, first_scope_violation,
/// };
///
/// let definition = ScopeEvent::new(Some(0), Vec::new(), 0);
/// let use_of_zero = ScopeEvent::new(None, vec![0], 1);
/// assert_eq!(
///     first_scope_violation(&[definition, use_of_zero]).map(|found| found.index()),
///     None,
///     "a use of an earlier definition is accepted",
/// );
///
/// let self_reference = ScopeEvent::new(Some(0), vec![0], 0);
/// let violation =
///     first_scope_violation(&[self_reference]).expect("a self-reference is a violation");
/// assert_eq!(violation.index(), 0, "the self-reference is reported at index zero");
/// assert_eq!(
///     violation.kind(),
///     ScopeViolationKind::UndefinedUse { position: 0 },
///     "the first use position is undefined",
/// );
/// ```
#[must_use]
pub fn first_scope_violation(events: &[ScopeEvent]) -> Option<ScopeViolation> {
    // MIRROR-BEGIN scope_first_violation
    let mut prior_bindings: Vec<u32> = Vec::new();
    let mut prior_identities: Vec<u32> = Vec::new();
    let mut index = 0;
    while index < events.len() {
        let event = event_at(events, index)?;
        if let Some(kind) = violation_kind(event, &prior_bindings, &prior_identities) {
            return Some(ScopeViolation { index, kind });
        }
        if let Some(key) = event.defined {
            prior_bindings.push(key);
        }
        prior_identities.push(event.identity);
        index += 1;
    }
    None
    // MIRROR-END scope_first_violation
}
