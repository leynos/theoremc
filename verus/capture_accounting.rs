// Mirror of crates/theoremc-runner/src/capture.rs, proved with Verus.
//
// The abstract model (docs/theoremc-design.md §8.6): a stream is a finite
// sequence C of bytes; the head limit is h and the tail limit is t. After
// consuming C the account holds the first min(|C|, h) bytes as the head and
// the final min(max(|C| - h, 0), t) bytes as the tail, in arrival order.
// `bytes_seen` saturates at u64::MAX. The ring representation is shared with
// production (ADR-0016, D17): the tail is a growable vector plus the index of
// its oldest byte once full.

use vstd::prelude::*;

verus! {

/// The smaller of two natural numbers.
pub open spec fn min_nat(left: nat, right: nat) -> nat {
    if left < right { left } else { right }
}

/// How many prefix bytes an account with `head_limit` retains from `seen`.
pub open spec fn head_len(seen: nat, head_limit: nat) -> nat {
    min_nat(seen, head_limit)
}

/// How many suffix bytes an account with both limits retains from `seen`.
pub open spec fn tail_len(seen: nat, head_limit: nat, tail_limit: nat) -> nat {
    if seen <= head_limit {
        0
    } else {
        min_nat((seen - head_limit) as nat, tail_limit)
    }
}

/// Whether a stream of `seen` bytes exceeds the combined retention.
pub open spec fn is_truncated(seen: nat, head_limit: nat, tail_limit: nat) -> bool {
    seen > head_limit + tail_limit
}

/// The retained prefix of a consumed stream.
pub open spec fn expected_head(consumed: Seq<u8>, head_limit: nat) -> Seq<u8> {
    consumed.subrange(0, head_len(consumed.len(), head_limit) as int)
}

/// The retained suffix of a consumed stream, in arrival order.
pub open spec fn expected_tail(
    consumed: Seq<u8>,
    head_limit: nat,
    tail_limit: nat,
) -> Seq<u8> {
    let take = tail_len(consumed.len(), head_limit, tail_limit);
    consumed.subrange((consumed.len() - take) as int, consumed.len() as int)
}

/// The logical order of a ring: the bytes from `start` onward, then the rest.
pub open spec fn ring_order(ring: Seq<u8>, start: int) -> Seq<u8> {
    if ring.len() == 0 || start == 0 {
        ring
    } else {
        ring.subrange(start, ring.len() as int) + ring.subrange(0, start)
    }
}

/// The saturated byte count of a consumed stream.
pub open spec fn sat_seen(consumed_len: nat) -> nat {
    if consumed_len > u64::MAX as nat {
        u64::MAX as nat
    } else {
        consumed_len
    }
}

/// The mirror's account: production's fields plus the consumed stream.
pub struct CaptureAccount {
    /// Retained prefix.
    pub head: Vec<u8>,
    /// Maximum prefix bytes.
    pub head_limit: usize,
    /// Ring buffer of the bytes after the prefix.
    pub tail: Vec<u8>,
    /// Maximum tail bytes.
    pub tail_limit: usize,
    /// Index of the oldest tail byte once the ring is full.
    pub tail_start: usize,
    /// Total bytes pushed, saturating at u64::MAX.
    pub seen: u64,
    /// Ghost: every byte consumed so far, in arrival order.
    pub consumed: Ghost<Seq<u8>>,
}

/// The accounting invariant: retained content and ring structure.
pub open spec fn account_ok(account: CaptureAccount) -> bool {
    &&& account.head@.len() == head_len(account.consumed@.len(), account.head_limit as nat)
    &&& account.tail@.len() == tail_len(
        account.consumed@.len(),
        account.head_limit as nat,
        account.tail_limit as nat,
    )
    &&& account.head@ == expected_head(account.consumed@, account.head_limit as nat)
    &&& ring_order(account.tail@, account.tail_start as int) == expected_tail(
        account.consumed@,
        account.head_limit as nat,
        account.tail_limit as nat,
    )
    &&& (account.tail@.len() < account.tail_limit ==> account.tail_start == 0)
    &&& (account.tail@.len() == 0 ==> account.tail_start == 0)
    &&& (account.tail_limit == 0 ==> account.tail@.len() == 0)
    &&& (0 < account.tail_limit ==> account.tail_start < account.tail_limit)
    &&& (account.tail@.len() == 0 || account.tail_start < account.tail@.len())
}

/// The `seen` field matches the saturated length of the consumed stream.
pub open spec fn seen_ok(account: CaptureAccount) -> bool {
    account.seen as nat == sat_seen(account.consumed@.len())
}

proof fn lemma_head_prefix_push(consumed: Seq<u8>, head_limit: nat, byte: u8)
    requires
        consumed.len() < head_limit,
    ensures
        expected_head(consumed.push(byte), head_limit) == consumed.push(byte),
{
}

proof fn lemma_head_stays_push(consumed: Seq<u8>, head_limit: nat, byte: u8)
    requires
        consumed.len() >= head_limit,
    ensures
        expected_head(consumed.push(byte), head_limit) == expected_head(consumed, head_limit),
{
}

proof fn lemma_tail_stays_push(consumed: Seq<u8>, head_limit: nat, tail_limit: nat, byte: u8)
    requires
        consumed.len() < head_limit,
    ensures
        expected_tail(consumed.push(byte), head_limit, tail_limit) == expected_tail(
            consumed,
            head_limit,
            tail_limit,
        ),
{
}

proof fn lemma_tail_grows_push(consumed: Seq<u8>, head_limit: nat, tail_limit: nat, byte: u8)
    requires
        head_limit <= consumed.len(),
        consumed.len() - head_limit < tail_limit,
    ensures
        expected_tail(consumed.push(byte), head_limit, tail_limit) == expected_tail(
            consumed,
            head_limit,
            tail_limit,
        ).push(byte),
{
    let old_tail = expected_tail(consumed, head_limit, tail_limit);
    let new_tail = expected_tail(consumed.push(byte), head_limit, tail_limit);
    assert(old_tail == consumed.subrange(head_limit as int, consumed.len() as int));
    assert(new_tail == consumed.push(byte).subrange(head_limit as int, consumed.len() as int + 1));
    assert(consumed.push(byte).subrange(head_limit as int, consumed.len() as int + 1) == consumed.subrange(
        head_limit as int,
        consumed.len() as int,
    ).push(byte));
}

proof fn lemma_tail_rotates_push(consumed: Seq<u8>, head_limit: nat, tail_limit: nat, byte: u8)
    requires
        0 < tail_limit,
        head_limit + tail_limit <= consumed.len(),
    ensures
        expected_tail(consumed.push(byte), head_limit, tail_limit) == expected_tail(
            consumed,
            head_limit,
            tail_limit,
        ).skip(1).push(byte),
{
    let old_tail = expected_tail(consumed, head_limit, tail_limit);
    let new_tail = expected_tail(consumed.push(byte), head_limit, tail_limit);
    let start = (consumed.len() - tail_limit) as int;
    assert(old_tail == consumed.subrange(start, consumed.len() as int));
    assert(new_tail == consumed.push(byte).subrange(start + 1, consumed.len() as int + 1));
    assert(consumed.push(byte).subrange(start + 1, consumed.len() as int + 1) == consumed.subrange(
        start + 1,
        consumed.len() as int,
    ).push(byte));
    assert(old_tail.skip(1) == consumed.subrange(start + 1, consumed.len() as int));
}

proof fn lemma_ring_rotate(ring: Seq<u8>, start: int, byte: u8)
    requires
        0 < ring.len(),
        0 <= start < ring.len(),
    ensures
        ring_order(
            ring.update(start, byte),
            if start + 1 == ring.len() {
                0
            } else {
                start + 1
            },
        ) == ring_order(ring, start).skip(1).push(byte),
{
    let after = ring.update(start, byte);
    if start + 1 == ring.len() {
        assert(after == ring.subrange(0, start).push(byte));
        assert(ring_order(ring, start) == ring.subrange(start, ring.len() as int) + ring.subrange(0, start));
        assert(ring_order(ring, start).skip(1) == ring.subrange(0, start));
    } else {
        assert(after.subrange(start + 1, ring.len() as int) == ring.subrange(
            start + 1,
            ring.len() as int,
        ));
        assert(after.subrange(0, start + 1) == ring.subrange(0, start).push(byte));
        assert(ring_order(after, start + 1) == ring.subrange(start + 1, ring.len() as int) + ring.subrange(0, start).push(byte));
        let old_order = ring_order(ring, start);
        assert(old_order == ring.subrange(start, ring.len() as int) + ring.subrange(0, start));
        assert(old_order.skip(1) == ring.subrange(start + 1, ring.len() as int) + ring.subrange(0, start));
    }
}

/// Advance the ring's oldest-slot index, wrapping to zero at the limit.
fn next_tail_start(start: usize, limit: usize) -> (next: usize)
    requires
        0 < limit,
        start < limit,
    ensures
        next < limit,
        next == (if start + 1 == limit {
            0
        } else {
            start + 1
        }),
{
    // MIRROR-BEGIN capture_next_tail_start
    if start + 1 == limit {
        0
    } else {
        start + 1
    }
    // MIRROR-END capture_next_tail_start
}

impl CaptureAccount {
    /// Start an empty account with the supplied head and tail bounds.
    pub fn new(head_limit: usize, tail_limit: usize) -> (account: Self)
        ensures
            account_ok(account),
            seen_ok(account),
            account.consumed@.len() == 0,
    {
        let account = Self {
            head: Vec::new(),
            head_limit,
            tail: Vec::new(),
            tail_limit,
            tail_start: 0,
            seen: 0,
            consumed: Ghost(Seq::empty()),
        };
        assert(account.head@ == Seq::<u8>::empty()); // ghost
        assert(account.tail@ == Seq::<u8>::empty()); // ghost
        assert(account.consumed@ == Seq::<u8>::empty()); // ghost
        assert(account.consumed@.len() == 0); // ghost
        assert(head_len(0, head_limit as nat) == 0); // ghost
        assert(tail_len(0, head_limit as nat, tail_limit as nat) == 0); // ghost
        assert(expected_head(Seq::<u8>::empty(), head_limit as nat) == Seq::<u8>::empty()); // ghost
        assert(expected_tail(Seq::<u8>::empty(), head_limit as nat, tail_limit as nat) == Seq::<u8>::empty()); // ghost
        assert(ring_order(Seq::<u8>::empty(), 0) == Seq::<u8>::empty()); // ghost
        account
    }

    /// Account for one byte: fill the head, then grow or rotate the tail.
    fn push_byte(&mut self, byte: u8)
        requires
            account_ok(*old(self)),
        ensures
            account_ok(*final(self)),
            final(self).consumed@ == old(self).consumed@.push(byte),
            final(self).head_limit == old(self).head_limit,
            final(self).tail_limit == old(self).tail_limit,
            final(self).seen == old(self).seen,
    {
        // MIRROR-BEGIN capture_push_byte
        if self.head.len() < self.head_limit {
            self.head.push(byte);
            proof { lemma_head_prefix_push(old(self).consumed@, old(self).head_limit as nat, byte); } // ghost
            proof { lemma_tail_stays_push(old(self).consumed@, old(self).head_limit as nat, old(self).tail_limit as nat, byte); } // ghost
            assert(self.head@ == expected_head(old(self).consumed@.push(byte), self.head_limit as nat)); // ghost
            assert(self.tail@ == old(self).tail@); // ghost
            assert(ring_order(self.tail@, self.tail_start as int) == expected_tail(old(self).consumed@.push(byte), self.head_limit as nat, self.tail_limit as nat)); // ghost
        } else if self.tail_limit > 0 {
            proof { lemma_head_stays_push(old(self).consumed@, old(self).head_limit as nat, byte); } // ghost
            assert(self.head@ == expected_head(old(self).consumed@.push(byte), self.head_limit as nat)); // ghost
            if self.tail.len() < self.tail_limit {
                self.tail.push(byte);
                proof { lemma_tail_grows_push(old(self).consumed@, old(self).head_limit as nat, old(self).tail_limit as nat, byte); } // ghost
                assert(ring_order(self.tail@, 0) == expected_tail(old(self).consumed@.push(byte), self.head_limit as nat, self.tail_limit as nat)); // ghost
            } else if let Some(slot) = self.tail.get_mut(self.tail_start) {
                *slot = byte;
                self.tail_start = next_tail_start(self.tail_start, self.tail_limit);
                proof { lemma_tail_rotates_push(old(self).consumed@, old(self).head_limit as nat, old(self).tail_limit as nat, byte); } // ghost
                proof { lemma_ring_rotate(old(self).tail@, old(self).tail_start as int, byte); } // ghost
                assert(ring_order(self.tail@, self.tail_start as int) == expected_tail(old(self).consumed@.push(byte), self.head_limit as nat, self.tail_limit as nat)); // ghost
            } else {
                // The ring invariant guarantees the oldest slot exists.
                assert(false); // ghost
            }
        } else {
            // No tail capacity: the byte is counted but not retained.
            proof { lemma_head_stays_push(old(self).consumed@, old(self).head_limit as nat, byte); } // ghost
            assert(self.head@ == expected_head(old(self).consumed@.push(byte), self.head_limit as nat)); // ghost
            assert(ring_order(self.tail@, self.tail_start as int) == expected_tail(old(self).consumed@.push(byte), self.head_limit as nat, self.tail_limit as nat)); // ghost
        }
        // MIRROR-END capture_push_byte
        proof { *self.consumed = self.consumed@.push(byte); } // ghost
    }

    /// Account for one chunk of stream bytes.
    fn push(&mut self, chunk: &[u8])
        requires
            account_ok(*old(self)),
            seen_ok(*old(self)),
        ensures
            account_ok(*final(self)),
            seen_ok(*final(self)),
            final(self).consumed@ == old(self).consumed@ + chunk@,
            final(self).head_limit == old(self).head_limit,
            final(self).tail_limit == old(self).tail_limit,
    {
        // MIRROR-BEGIN capture_push
        let mut index = 0;
        while index < chunk.len()
            // ghost
            invariant // ghost
                index <= chunk@.len(), // ghost
                account_ok(*self), // ghost
                self.consumed@ == old(self).consumed@ + chunk@.subrange(0, index as int), // ghost
                self.seen == old(self).seen, // ghost
                self.head_limit == old(self).head_limit, // ghost
                self.tail_limit == old(self).tail_limit, // ghost
            decreases chunk.len() - index, // ghost
        {
            assert(chunk@.len() == chunk.len()); // ghost
            assert(index < chunk@.len()); // ghost
            if let Some(byte) = chunk.get(index) {
                assert(chunk@.subrange(0, index as int + 1) == chunk@.subrange(0, index as int).push(*byte)); // ghost
                self.push_byte(*byte);
            }
            index += 1;
        }
        let extra = chunk.len() as u64;
        self.seen = if self.seen > u64::MAX - extra {
            u64::MAX
        } else {
            self.seen + extra
        };
        assert(index == chunk.len()); // ghost
        assert(index as int == chunk@.len()); // ghost
        assert(chunk@.subrange(0, chunk@.len() as int) == chunk@); // ghost
        assert(self.consumed@ == old(self).consumed@ + chunk@); // ghost
        assert(self.seen as nat == sat_seen(self.consumed@.len())); // ghost
        // MIRROR-END capture_push
    }

    /// Return the retained tail in arrival order.
    fn ordered_tail(&self) -> (ordered: Vec<u8>)
        requires
            self.tail_start <= self.tail@.len(),
        ensures
            ordered@ == ring_order(self.tail@, self.tail_start as int),
    {
        // MIRROR-BEGIN capture_ordered_tail
        let count = self.tail.len();
        let mut ordered = Vec::with_capacity(count);
        let mut index = self.tail_start;
        assert(self.tail@.len() == count); // ghost
        assert(index <= count); // ghost
        assert(ordered@ == self.tail@.subrange(self.tail_start as int, index as int)); // ghost
        while index < count
            // ghost
            invariant // ghost
                index <= count, // ghost
                self.tail_start <= index, // ghost
                count == self.tail.len(), // ghost
                ordered@ == self.tail@.subrange(self.tail_start as int, index as int), // ghost
            decreases count - index, // ghost
        {
            assert(index < self.tail@.len()); // ghost
            if let Some(byte) = self.tail.get(index) {
                assert(*byte == self.tail@[index as int]); // ghost
                assert(self.tail@.subrange(self.tail_start as int, index as int + 1) == self.tail@.subrange(self.tail_start as int, index as int).push(*byte)); // ghost
                ordered.push(*byte);
            }
            index += 1;
        }
        index = 0;
        assert(ordered@ == self.tail@.subrange(self.tail_start as int, count as int) + self.tail@.subrange(0, 0)); // ghost
        while index < self.tail_start
            // ghost
            invariant // ghost
                index <= self.tail_start, // ghost
                self.tail_start <= self.tail@.len(), // ghost
                count == self.tail.len(), // ghost
                ordered@ == self.tail@.subrange(self.tail_start as int, count as int) + self.tail@.subrange(0, index as int), // ghost
            decreases self.tail_start - index, // ghost
        {
            assert(index < self.tail@.len()); // ghost
            if let Some(byte) = self.tail.get(index) {
                assert(*byte == self.tail@[index as int]); // ghost
                assert(self.tail@.subrange(0, index as int + 1) == self.tail@.subrange(0, index as int).push(*byte)); // ghost
                ordered.push(*byte);
            }
            index += 1;
        }
        assert(ordered@ == ring_order(self.tail@, self.tail_start as int)); // ghost
        ordered
        // MIRROR-END capture_ordered_tail
    }
} // impl CaptureAccount

} // verus!
