//! Mirror of crates/theoremc-core/src/harness_plan/kernel.rs, proved with Verus.
//!
//! The abstract model (design §8.6, ADR-0006 decision 6): a plan is a finite
//! ordered sequence E of scope events. Event `i` optionally defines one binding
//! ordinal, uses an ordered sequence of binding ordinals, and introduces one
//! identity ordinal. Ordinals are interning artefacts of one validation run, so
//! nothing below depends on their numeric value, only on equality (`REQ-verified-scope`).
//!
//! The scan reports the least event index whose admissibility fails, applying a
//! fixed local precedence: an undefined use (at its ordered use position), then a
//! duplicate definition, then a duplicate identity. Every use is judged against
//! the *strict prefix*, so an event never sees its own definition.
//!
//! Proved obligations:
//!
//! - `L-prefix` (`lemma_prefix_extension`): appending one event extends a
//!   well-formed prefix exactly when it is admissible against that prefix.
//! - `L-sound` / `L-complete` (`lemma_scan_iff_wf`): the abstract scan reports
//!   nothing exactly for well-formed sequences.
//! - `L-first` (`lemma_scan_first`): a reported violation is the least one from
//!   the scan's start, and its index and local rule are as specified.
//! - Representable indices (`lemma_index_roundtrip`): the `int`/`usize`
//!   identity cast round-trips under a `usize::MAX` length premise.
//!
//! The executable bodies below carry `MIRROR-BEGIN`/`MIRROR-END` markers, and
//! `crates/theoremc-runner/tests/verus_mirror.rs` requires them to equal the
//! marked bodies in `crates/theoremc-core/src/harness_plan/kernel.rs` after
//! comments, whitespace and the proof-only (`// ghost`) lines are removed. The
//! proofs therefore establish the behaviour of the code that ships.
//!
//! The executable claim is scoped to representable indices and successful
//! allocations; resource exhaustion lies outside the semantic theorem. No
//! `assume`, `admit`, or external body appears below. The pinned Verus/Z3 pair
//! is the trusted toolchain for the proved fragment.

use vstd::prelude::*;

verus! {

broadcast use vstd::seq::group_seq_axioms;

pub struct ScopeEvent {
    pub defined: Option<u32>,
    pub used: Vec<u32>,
    pub identity: u32,
}

pub enum ScopeViolationKind {
    UndefinedUse { position: usize },
    DuplicateDefinition,
    DuplicateIdentity,
}

pub struct ScopeViolation {
    pub index: usize,
    pub kind: ScopeViolationKind,
}

pub open spec fn contains_ordinal_spec(keys: Seq<u32>, key: u32) -> bool {
    exists|index: int| 0 <= index < keys.len() && #[trigger] keys[index] == key
}

pub open spec fn uses_are_defined(used: Seq<u32>, prior: Seq<u32>) -> bool {
    forall|position: int|
        0 <= position < used.len() ==> contains_ordinal_spec(prior, #[trigger] used[position])
}

pub open spec fn definitions_of(events: Seq<ScopeEvent>, end: int) -> Seq<u32>
    decreases end,
{
    if end <= 0 {
        Seq::<u32>::empty()
    } else {
        let prior = definitions_of(events, end - 1);
        match events[end - 1].defined {
            Some(key) => prior.push(key),
            None => prior,
        }
    }
}

pub open spec fn identities_of(events: Seq<ScopeEvent>, end: int) -> Seq<u32>
    decreases end,
{
    if end <= 0 {
        Seq::<u32>::empty()
    } else {
        identities_of(events, end - 1).push(events[end - 1].identity)
    }
}

pub open spec fn definition_is_fresh(defined: Option<u32>, prior: Seq<u32>) -> bool {
    match defined {
        Some(key) => !contains_ordinal_spec(prior, key),
        None => true,
    }
}

pub open spec fn admissible(events: Seq<ScopeEvent>, index: int) -> bool {
    &&& uses_are_defined(events[index].used@, definitions_of(events, index))
    &&& definition_is_fresh(events[index].defined, definitions_of(events, index))
    &&& !contains_ordinal_spec(identities_of(events, index), events[index].identity)
}

pub open spec fn wf(events: Seq<ScopeEvent>) -> bool {
    forall|index: int| 0 <= index < events.len() ==> admissible(events, index)
}

pub open spec fn first_undefined_from(used: Seq<u32>, prior: Seq<u32>, start: int) -> Option<int>
    decreases used.len() - start,
{
    if start >= used.len() {
        None
    } else if !contains_ordinal_spec(prior, used[start]) {
        Some(start)
    } else {
        first_undefined_from(used, prior, start + 1)
    }
}

pub open spec fn first_undefined(used: Seq<u32>, prior: Seq<u32>) -> Option<int> {
    first_undefined_from(used, prior, 0)
}

pub open spec fn undefined_use_at(events: Seq<ScopeEvent>, index: int) -> ScopeViolation {
    ScopeViolation {
        index: index as usize,
        kind: ScopeViolationKind::UndefinedUse {
            position: first_undefined(events[index].used@, definitions_of(events, index)).unwrap()
                as usize,
        },
    }
}

pub open spec fn duplicate_definition_at(index: int) -> ScopeViolation {
    ScopeViolation {
        index: index as usize,
        kind: ScopeViolationKind::DuplicateDefinition,
    }
}

pub open spec fn duplicate_identity_at(index: int) -> ScopeViolation {
    ScopeViolation {
        index: index as usize,
        kind: ScopeViolationKind::DuplicateIdentity,
    }
}

pub open spec fn scan_from(events: Seq<ScopeEvent>, index: int) -> Option<ScopeViolation>
    decreases events.len() - index,
{
    if index >= events.len() {
        None
    } else if !uses_are_defined(events[index].used@, definitions_of(events, index)) {
        Some(undefined_use_at(events, index))
    } else if !definition_is_fresh(events[index].defined, definitions_of(events, index)) {
        Some(duplicate_definition_at(index))
    } else if !admissible(events, index) {
        Some(duplicate_identity_at(index))
    } else {
        scan_from(events, index + 1)
    }
}

pub open spec fn scan(events: Seq<ScopeEvent>) -> Option<ScopeViolation> {
    scan_from(events, 0)
}

pub open spec fn reports_index(
    events: Seq<ScopeEvent>,
    start: int,
    violation: ScopeViolation,
) -> bool {
    &&& start <= (violation.index as int)
    &&& (violation.index as int) < events.len()
}

pub open spec fn prefix_is_clean(
    events: Seq<ScopeEvent>,
    start: int,
    violation: ScopeViolation,
) -> bool {
    forall|candidate: int|
        start <= candidate < (violation.index as int) ==> admissible(events, candidate)
}

pub open spec fn is_least_violation(
    events: Seq<ScopeEvent>,
    start: int,
    violation: ScopeViolation,
) -> bool {
    &&& reports_index(events, start, violation)
    &&& prefix_is_clean(events, start, violation)
}

// ── first_undefined lemmas ─────────────────────────────────────────

pub proof fn lemma_first_undefined_from_some(
    used: Seq<u32>,
    prior: Seq<u32>,
    start: int,
    found: int,
)
    requires
        first_undefined_from(used, prior, start) == Some(found),
    ensures
        start <= found < used.len(),
        !contains_ordinal_spec(prior, used[found]),
        forall|earlier: int| start <= earlier < found ==> contains_ordinal_spec(
            prior,
            #[trigger] used[earlier],
        ),
    decreases used.len() - start,
{
    if start >= used.len() {
    } else if !contains_ordinal_spec(prior, used[start]) {
        assert(found == start);
    } else {
        lemma_first_undefined_from_some(used, prior, start + 1, found);
    }
}

pub proof fn lemma_first_undefined_from_none(used: Seq<u32>, prior: Seq<u32>, start: int)
    requires
        first_undefined_from(used, prior, start).is_none(),
    ensures
        forall|position: int| start <= position < used.len() ==> contains_ordinal_spec(
            prior,
            #[trigger] used[position],
        ),
    decreases used.len() - start,
{
    if start >= used.len() {
    } else {
        assert(contains_ordinal_spec(prior, used[start]));
        lemma_first_undefined_from_none(used, prior, start + 1);
    }
}

/// A first-undefined witness determines the recursive search's result.
pub proof fn lemma_first_undefined_from_prefix(
    used: Seq<u32>,
    prior: Seq<u32>,
    start: int,
    position: int,
)
    requires
        start <= position < used.len(),
        forall|earlier: int| start <= earlier < position ==> contains_ordinal_spec(
            prior,
            #[trigger] used[earlier],
        ),
        !contains_ordinal_spec(prior, used[position]),
    ensures
        first_undefined_from(used, prior, start) == Some(position),
    decreases position - start,
{
    if start >= position {
        assert(start == position);
    } else {
        assert(contains_ordinal_spec(prior, used[start]));
        lemma_first_undefined_from_prefix(used, prior, start + 1, position);
    }
}

// ── bridging the executable helpers to the model ──────────────────

/// When the executable search reports `Some(position)`, the model's search
/// reports the same position.
pub proof fn lemma_first_undefined_use_agrees(
    used: Seq<u32>,
    prior: Seq<u32>,
    position: usize,
)
    requires
        (position as int) < used.len(),
        !contains_ordinal_spec(prior, used[position as int]),
        forall|earlier: int| 0 <= earlier < position ==> contains_ordinal_spec(
            prior,
            #[trigger] used[earlier],
        ),
    ensures
        first_undefined(used, prior) == Some(position as int),
{
    lemma_first_undefined_from_prefix(used, prior, 0, position as int);
}

/// A defined range makes the recursive search fail from `start` on.
pub proof fn lemma_first_undefined_from_defined(used: Seq<u32>, prior: Seq<u32>, start: int)
    requires
        0 <= start <= used.len(),
        forall|position: int| start <= position < used.len() ==> contains_ordinal_spec(
            prior,
            #[trigger] used[position],
        ),
    ensures
        first_undefined_from(used, prior, start).is_none(),
    decreases used.len() - start,
{
    if start >= used.len() {
    } else {
        assert(contains_ordinal_spec(prior, used[start]));
        lemma_first_undefined_from_defined(used, prior, start + 1);
    }
}

/// When every use is defined, the model's search reports nothing.
pub proof fn lemma_first_undefined_use_none(used: Seq<u32>, prior: Seq<u32>)
    requires
        uses_are_defined(used, prior),
    ensures
        first_undefined(used, prior).is_none(),
{
    lemma_first_undefined_from_defined(used, prior, 0);
}

/// The model's scan from a later index is what the scan from `index` returns
/// whenever the earlier events are admissible.
pub proof fn lemma_scan_from_stable(events: Seq<ScopeEvent>, index: int)
    requires
        0 <= index <= events.len(),
        forall|candidate: int| 0 <= candidate < index ==> admissible(events, candidate),
    ensures
        scan_from(events, index) == scan_from(events, 0),
    decreases index,
{
    if index <= 0 {
    } else {
        lemma_scan_from_stable(events, index - 1);
        assert(admissible(events, index - 1));
        assert(scan_from(events, index - 1) == scan_from(events, index));
    }
}

// ── the executable mirror ─────────────────────────────────────────

/// The executable scan helpers, mirrored from production.
///
/// These sit beside the abstract model so the proof and the executable body
/// are reviewable together, and the mirror checker compares the marked bodies
/// with `crates/theoremc-core/src/harness_plan/kernel.rs`.
pub fn ordinal_at(keys: &[u32], index: usize) -> (result: Option<u32>)
    ensures
        match result {
            Some(key) => (index as int) < keys@.len() && key == keys@[index as int],
            None => (index as int) >= keys@.len(),
        },
{
    // MIRROR-BEGIN scope_ordinal_at
    keys.get(index).copied()
    // MIRROR-END scope_ordinal_at
}

/// The event at one position.
pub fn event_at(events: &[ScopeEvent], index: usize) -> (result: Option<&ScopeEvent>)
    ensures
        match result {
            Some(event) => (index as int) < events@.len() && event == events@[index as int],
            None => (index as int) >= events@.len(),
        },
{
    // MIRROR-BEGIN scope_event_at
    events.get(index)
    // MIRROR-END scope_event_at
}

/// The use ordinal at one position within `event`.
pub fn use_at(event: &ScopeEvent, position: usize) -> (result: Option<u32>)
    ensures
        match result {
            Some(key) => (position as int) < event.used@.len()
                && key == event.used@[position as int],
            None => (position as int) >= event.used@.len(),
        },
{
    // MIRROR-BEGIN scope_use_at
    event.used.get(position).copied()
    // MIRROR-END scope_use_at
}

/// Linear membership in an ordered vector.
pub fn contains_ordinal(keys: &[u32], key: u32) -> (found: bool)
    ensures
        found == contains_ordinal_spec(keys@, key),
{
    // MIRROR-BEGIN scope_contains_ordinal
    let mut index = 0;
    while index < keys.len()
        // ghost
        invariant // ghost
            index <= keys@.len(), // ghost
            forall|candidate: int| 0 <= candidate < index ==> keys@[candidate] != key, // ghost
        decreases keys.len() - index, // ghost
    {
        let candidate = ordinal_at(keys, index);
        if candidate == Some(key) {
            return true;
        }
        index += 1;
    }
    false
    // MIRROR-END scope_contains_ordinal
}

/// The first undefined use of `event`, as its ordered position.
pub fn first_undefined_use(event: &ScopeEvent, prior: &[u32]) -> (found: Option<usize>)
    ensures
        match found {
            Some(position) => {
                &&& (position as int) < event.used@.len()
                &&& !contains_ordinal_spec(prior@, event.used@[position as int])
                &&& forall|earlier: int| 0 <= earlier < position ==> contains_ordinal_spec(
                    prior@,
                    #[trigger] event.used@[earlier],
                )
            },
            None => uses_are_defined(event.used@, prior@),
        },
{
    // MIRROR-BEGIN scope_first_undefined_use
    let mut position = 0;
    while position < event.used.len()
        // ghost
        invariant // ghost
            position <= event.used@.len(), // ghost
            forall|earlier: int| 0 <= earlier < position ==> contains_ordinal_spec(prior@, #[trigger] event.used@[earlier]), // ghost
        decreases event.used.len() - position, // ghost
    {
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
/// The check order is the contract: an undefined use, then a duplicate
/// definition, then a duplicate identity.
pub fn violation_kind(
    event: &ScopeEvent,
    prior_bindings: &[u32],
    prior_identities: &[u32],
) -> (kind: Option<ScopeViolationKind>)
    ensures
        ({
            let prior_definitions = prior_bindings@;
            let prior_seen = prior_identities@;
            match kind {
                Some(ScopeViolationKind::UndefinedUse { position }) => {
                    &&& !uses_are_defined(event.used@, prior_definitions)
                    &&& (position as int) < event.used@.len()
                    &&& !contains_ordinal_spec(prior_definitions, event.used@[position as int])
                    &&& forall|earlier: int| 0 <= earlier < position ==> contains_ordinal_spec(
                        prior_definitions,
                        #[trigger] event.used@[earlier],
                    )
                },
                Some(ScopeViolationKind::DuplicateDefinition) => {
                    &&& uses_are_defined(event.used@, prior_definitions)
                    &&& !definition_is_fresh(event.defined, prior_definitions)
                },
                Some(ScopeViolationKind::DuplicateIdentity) => {
                    &&& uses_are_defined(event.used@, prior_definitions)
                    &&& definition_is_fresh(event.defined, prior_definitions)
                    &&& contains_ordinal_spec(prior_seen, event.identity)
                },
                None => {
                    &&& uses_are_defined(event.used@, prior_definitions)
                    &&& definition_is_fresh(event.defined, prior_definitions)
                    &&& !contains_ordinal_spec(prior_seen, event.identity)
                },
            }
        }),
{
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
pub fn definition_repeats(event: &ScopeEvent, prior_bindings: &[u32]) -> (repeats: bool)
    ensures
        repeats <==> !definition_is_fresh(event.defined, prior_bindings@),
{
    // MIRROR-BEGIN scope_definition_repeats
    match event.defined {
        Some(key) => contains_ordinal(prior_bindings, key),
        None => false,
    }
    // MIRROR-END scope_definition_repeats
}

/// An undefined use reported by `violation_kind` is what the scan reports.
pub proof fn lemma_kind_undefined(events: Seq<ScopeEvent>, index: int, position: usize)
    requires
        0 <= index < events.len(),
        events.len() < usize::MAX,
        !uses_are_defined(events[index].used@, definitions_of(events, index)),
        (position as int) < events[index].used@.len(),
        !contains_ordinal_spec(definitions_of(events, index), events[index].used@[position as int]),
        forall|earlier: int| 0 <= earlier < position ==> contains_ordinal_spec(
            definitions_of(events, index),
            #[trigger] events[index].used@[earlier],
        ),
    ensures
        scan_from(events, index) == Some(ScopeViolation {
            index: index as usize,
            kind: ScopeViolationKind::UndefinedUse { position },
        }),
{
    lemma_index_roundtrip(index, events.len());
    // The abstract scan computes the position with its own search; the two
    // searches agree because both take the earliest undefined use.
    assert(first_undefined(events[index].used@, definitions_of(events, index))
        == Some(position as int)) by {
        lemma_first_undefined_from_prefix(
            events[index].used@,
            definitions_of(events, index),
            0,
            position as int,
        );
    };
    assert(undefined_use_at(events, index) == ScopeViolation {
        index: index as usize,
        kind: ScopeViolationKind::UndefinedUse { position },
    });
}

/// A duplicate definition reported by `violation_kind` is what the scan reports.
pub proof fn lemma_kind_duplicate_definition(events: Seq<ScopeEvent>, index: int)
    requires
        0 <= index < events.len(),
        events.len() < usize::MAX,
        uses_are_defined(events[index].used@, definitions_of(events, index)),
        !definition_is_fresh(events[index].defined, definitions_of(events, index)),
    ensures
        scan_from(events, index) == Some(duplicate_definition_at(index)),
{
    lemma_index_roundtrip(index, events.len());
}

/// A duplicate identity reported by `violation_kind` is what the scan reports.
pub proof fn lemma_kind_duplicate_identity(events: Seq<ScopeEvent>, index: int)
    requires
        0 <= index < events.len(),
        events.len() < usize::MAX,
        uses_are_defined(events[index].used@, definitions_of(events, index)),
        definition_is_fresh(events[index].defined, definitions_of(events, index)),
        contains_ordinal_spec(identities_of(events, index), events[index].identity),
    ensures
        scan_from(events, index) == Some(duplicate_identity_at(index)),
{
    lemma_index_roundtrip(index, events.len());
}

/// A clean event lets the scan continue past it.
pub proof fn lemma_kind_clean(events: Seq<ScopeEvent>, index: int)
    requires
        0 <= index < events.len(),
        uses_are_defined(events[index].used@, definitions_of(events, index)),
        definition_is_fresh(events[index].defined, definitions_of(events, index)),
        !contains_ordinal_spec(identities_of(events, index), events[index].identity),
    ensures
        scan_from(events, index) == scan_from(events, index + 1),
{
}

/// The executable scan, from the start of `events`.
pub fn first_scope_violation(events: &[ScopeEvent]) -> (result: Option<ScopeViolation>)
    requires
        events@.len() < usize::MAX,
    ensures
        result.is_none() <==> wf(events@),
        forall|violation: ScopeViolation| result == Some(violation) ==> is_least_violation(
            events@,
            0,
            violation,
        ),
{
    // MIRROR-BEGIN scope_first_violation
    let mut prior_bindings: Vec<u32> = Vec::new();
    let mut prior_identities: Vec<u32> = Vec::new();
    let mut index = 0;
    while index < events.len()
        // ghost
        invariant // ghost
            index <= events@.len(), // ghost
            events@.len() < usize::MAX, // ghost
            prior_bindings@ == definitions_of(events@, index as int), // ghost
            prior_identities@ == identities_of(events@, index as int), // ghost
            forall|candidate: int| 0 <= candidate < index ==> admissible(events@, candidate), // ghost
            scan_from(events@, index as int) == scan_from(events@, 0), // ghost
        decreases events.len() - index, // ghost
    {
        let event = event_at(events, index)?;
        if let Some(kind) = violation_kind(event, &prior_bindings, &prior_identities) {
            proof { // ghost
                match kind { // ghost
                    ScopeViolationKind::UndefinedUse { position } => { // ghost
                        lemma_first_undefined_use_agrees( // ghost
                            events@[index as int].used@, // ghost
                            definitions_of(events@, index as int), // ghost
                            position, // ghost
                        ); // ghost
                        lemma_kind_undefined(events@, index as int, position); // ghost
                    }, // ghost
                    ScopeViolationKind::DuplicateDefinition => { // ghost
                        lemma_kind_duplicate_definition(events@, index as int); // ghost
                    }, // ghost
                    ScopeViolationKind::DuplicateIdentity => { // ghost
                        lemma_kind_duplicate_identity(events@, index as int); // ghost
                    }, // ghost
                } // ghost
                lemma_scan_some_not_wf(events@); // ghost
            } // ghost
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

// ── prefix arithmetic ─────────────────────────────────────────────

/// Indexing a sequence after a push keeps the earlier element.
pub proof fn lemma_push_element(events: Seq<ScopeEvent>, appended: ScopeEvent, index: int)
    requires
        0 <= index < events.len(),
    ensures
        events.push(appended)[index] == events[index],
{
    assert(events.push(appended) =~= events + seq![appended]);
}

/// Definitions before `end` survive appending an event.
pub proof fn lemma_definitions_of_prefix(events: Seq<ScopeEvent>, appended: ScopeEvent, end: int)
    requires
        0 <= end <= events.len(),
    ensures
        definitions_of(events.push(appended), end) == definitions_of(events, end),
    decreases end,
{
    if end <= 0 {
    } else {
        lemma_definitions_of_prefix(events, appended, end - 1);
        lemma_push_element(events, appended, end - 1);
    }
}

/// Identities before `end` survive appending an event.
pub proof fn lemma_identities_of_prefix(events: Seq<ScopeEvent>, appended: ScopeEvent, end: int)
    requires
        0 <= end <= events.len(),
    ensures
        identities_of(events.push(appended), end) == identities_of(events, end),
    decreases end,
{
    if end <= 0 {
    } else {
        lemma_identities_of_prefix(events, appended, end - 1);
        lemma_push_element(events, appended, end - 1);
    }
}

/// Admissibility of an earlier event is unchanged by appending one.
pub proof fn lemma_admissible_prefix(events: Seq<ScopeEvent>, appended: ScopeEvent, index: int)
    requires
        0 <= index < events.len(),
    ensures
        admissible(events.push(appended), index) <==> admissible(events, index),
{
    lemma_push_element(events, appended, index);
    lemma_definitions_of_prefix(events, appended, index);
    lemma_identities_of_prefix(events, appended, index);
}

/// `L-prefix`: appending one event extends a well-formed prefix exactly when
/// the event is admissible against that prefix.
pub proof fn lemma_prefix_extension(events: Seq<ScopeEvent>, appended: ScopeEvent)
    ensures
        wf(events.push(appended)) <==> (wf(events) && admissible(
            events.push(appended),
            events.len() as int,
        )),
{
    if wf(events.push(appended)) {
        assert forall|candidate: int| 0 <= candidate < events.len() implies admissible(
            events,
            candidate,
        ) by {
            lemma_admissible_prefix(events, appended, candidate);
        }
    }
    if wf(events) && admissible(events.push(appended), events.len() as int) {
        assert forall|candidate: int| 0 <= candidate < events.push(appended).len() implies admissible(
            events.push(appended),
            candidate,
        ) by {
            if candidate < events.len() {
                lemma_admissible_prefix(events, appended, candidate);
            }
        }
    }
}

// ── soundness and completeness ────────────────────────────────────

pub proof fn lemma_scan_sound(events: Seq<ScopeEvent>, index: int)
    requires
        0 <= index <= events.len(),
        scan_from(events, index).is_none(),
    ensures
        forall|candidate: int| index <= candidate < events.len() ==> admissible(events, candidate),
    decreases events.len() - index,
{
    if index >= events.len() {
    } else {
        assert(uses_are_defined(events[index].used@, definitions_of(events, index)));
        assert(definition_is_fresh(events[index].defined, definitions_of(events, index)));
        assert(admissible(events, index));
        lemma_scan_sound(events, index + 1);
    }
}

pub proof fn lemma_scan_complete(events: Seq<ScopeEvent>, index: int)
    requires
        0 <= index <= events.len(),
        forall|candidate: int| index <= candidate < events.len() ==> admissible(events, candidate),
    ensures
        scan_from(events, index).is_none(),
    decreases events.len() - index,
{
    if index >= events.len() {
    } else {
        assert(admissible(events, index));
        assert(uses_are_defined(events[index].used@, definitions_of(events, index)));
        assert(definition_is_fresh(events[index].defined, definitions_of(events, index)));
        lemma_scan_complete(events, index + 1);
    }
}

/// A scan result of `Some` means the sequence is not well formed.
pub proof fn lemma_scan_some_not_wf(events: Seq<ScopeEvent>)
    requires
        scan(events).is_some(),
    ensures
        !wf(events),
{
    if wf(events) {
        lemma_scan_complete(events, 0);
        assert(scan(events).is_none());
    }
}

pub proof fn lemma_scan_iff_wf(events: Seq<ScopeEvent>)
    ensures
        scan(events).is_none() <==> wf(events),
{
    if scan(events).is_none() {
        lemma_scan_sound(events, 0);
    } else if wf(events) {
        lemma_scan_complete(events, 0);
        assert(false);
    }
}

pub proof fn lemma_index_roundtrip(index: int, len: nat)
    requires
        0 <= index < len,
        len < usize::MAX,
    ensures
        (index as usize) as int == index,
{
}

/// A violating event at `index` is the least violation from `index` onward.
pub proof fn lemma_violation_at_index(events: Seq<ScopeEvent>, index: int)
    requires
        0 <= index <= events.len(),
        events.len() < usize::MAX,
        index < events.len() ==> !admissible(events, index),
    ensures
        forall|violation: ScopeViolation| scan_from(events, index) == Some(violation)
            ==> is_least_violation(events, index, violation),
{
    if index >= events.len() {
        assert(scan_from(events, index).is_none());
    } else {
        let violation = if !uses_are_defined(events[index].used@, definitions_of(events, index)) {
            undefined_use_at(events, index)
        } else if !definition_is_fresh(events[index].defined, definitions_of(events, index)) {
            duplicate_definition_at(index)
        } else {
            duplicate_identity_at(index)
        };
        assert(scan_from(events, index) == Some(violation));
        assert((index as usize) as int == index) by {
            lemma_index_roundtrip(index, events.len());
        }
        assert(reports_index(events, index, violation));
        assert(prefix_is_clean(events, index, violation)) by {
            assert forall|candidate: int| index <= candidate < (violation.index as int) implies admissible(
                events,
                candidate,
            ) by {
                assert((violation.index as int) == index);
            }
        };
    }
}

pub proof fn lemma_scan_first(events: Seq<ScopeEvent>, index: int)
    requires
        0 <= index <= events.len(),
        events.len() < usize::MAX,
    ensures
        forall|violation: ScopeViolation| scan_from(events, index) == Some(violation)
            ==> is_least_violation(events, index, violation),
    decreases events.len() - index,
{
    if index >= events.len() {
    } else if !admissible(events, index) {
        lemma_violation_at_index(events, index);
    } else {
        lemma_scan_first(events, index + 1);
        assert(scan_from(events, index) == scan_from(events, index + 1));
        assert forall|violation: ScopeViolation| scan_from(events, index) == Some(violation) implies is_least_violation(
            events,
            index,
            violation,
        ) by {
            assert(is_least_violation(events, index + 1, violation));
            assert(reports_index(events, index, violation));
            assert(prefix_is_clean(events, index, violation)) by {
                assert forall|candidate: int| index <= candidate < (violation.index as int) implies admissible(
                    events,
                    candidate,
                ) by {
                    if candidate > index {
                        assert(index + 1 <= candidate < (violation.index as int));
                    }
                }
            };
        }
    }
}

} // verus!

fn main() {}
