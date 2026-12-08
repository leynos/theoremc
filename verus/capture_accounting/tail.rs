//! Tail-copy helpers for the capture-accounting proof.
//!
//! `copy_range` and `ordered_tail` are the only readers of the ring, so they
//! live beside each other and keep the write path in the parent module.

use vstd::prelude::*;

verus! {

use super::{CaptureAccount, ring_order};

impl CaptureAccount {
    fn copy_range(&self, start: usize, end: usize) -> (copied: Vec<u8>)
        requires
            start <= end,
            (end as int) <= self.tail@.len(),
        ensures
            copied@ == self.tail@.subrange(start as int, end as int),
    {
        // MIRROR-BEGIN capture_copy_range
        let mut copied = Vec::with_capacity(end - start);
        let mut index = start;
        while index < end
            // ghost
            invariant // ghost
                start <= index <= end, // ghost
                (end as int) <= self.tail@.len(), // ghost
                copied@ == self.tail@.subrange(start as int, index as int), // ghost
            decreases end - index, // ghost
        {
            assert(index < self.tail@.len()); // ghost
            if let Some(byte) = self.tail.get(index) {
                assert(*byte == self.tail@[index as int]); // ghost
                assert(self.tail@.subrange(start as int, index as int + 1) == self.tail@.subrange(start as int, index as int).push(*byte)); // ghost
                copied.push(*byte);
            }
            index += 1;
        }
        copied
        // MIRROR-END capture_copy_range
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
        assert(self.tail@.len() == count); // ghost
        let mut ordered = self.copy_range(self.tail_start, count);
        let mut prefix = self.copy_range(0, self.tail_start);
        ordered.append(&mut prefix);
        assert(ordered@ == self.tail@.subrange(self.tail_start as int, count as int) + self.tail@.subrange(0, self.tail_start as int)); // ghost
        assert(ordered@ == ring_order(self.tail@, self.tail_start as int)); // ghost
        ordered
        // MIRROR-END capture_ordered_tail
    }
}

} // verus!
