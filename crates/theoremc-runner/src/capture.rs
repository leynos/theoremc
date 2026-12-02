//! Bounded capture accounting shared by every overflow policy.
//!
//! One kernel serves all three policies. `Fail` keeps a prefix, `Truncate`
//! keeps a suffix, and `Bookend` keeps both ends, so a backend can retain the
//! compile errors at the start of a log and the verdict at its end without an
//! unbounded buffer. The tail is a lazily grown ring, because shifting a
//! multi-megabyte buffer on every chunk would be quadratic.
//!
//! `verus/capture_accounting.rs` mirrors the marked bodies and proves the
//! accounting relation documented by `docs/theoremc-design.md` §8.6;
//! `tests/verus_mirror.rs` keeps the two copies equal.

/// Advance the ring's oldest-slot index, wrapping to zero at the limit.
#[must_use]
const fn next_tail_start(start: usize, limit: usize) -> usize {
    // MIRROR-BEGIN capture_next_tail_start
    if start + 1 == limit { 0 } else { start + 1 }
    // MIRROR-END capture_next_tail_start
}

/// One stream's retained bytes, split between a prefix and a ring tail.
///
/// The retained content is `head` followed by the tail in arrival order. While
/// the ring is not full it grows by appending and `tail_start` stays zero; once
/// full, each new byte overwrites the oldest slot and `tail_start` advances.
pub(crate) struct CaptureAccount {
    /// Retained prefix.
    head: Vec<u8>,
    /// Maximum prefix bytes.
    head_limit: usize,
    /// Ring buffer of the bytes after the prefix.
    tail: Vec<u8>,
    /// Maximum tail bytes.
    tail_limit: usize,
    /// Index of the oldest tail byte once the ring is full.
    tail_start: usize,
    /// Total bytes pushed, saturating at [`u64::MAX`].
    seen: u64,
}

impl CaptureAccount {
    /// Start an empty account with the supplied head and tail bounds.
    pub(crate) const fn new(head_limit: usize, tail_limit: usize) -> Self {
        Self {
            head: Vec::new(),
            head_limit,
            tail: Vec::new(),
            tail_limit,
            tail_start: 0,
            seen: 0,
        }
    }

    /// Account for one chunk of stream bytes.
    ///
    /// The `seen` total saturates rather than wrapping, so a stream of more
    /// than [`u64::MAX`] bytes still reports a truthful accounting bound.
    pub(crate) fn push(&mut self, chunk: &[u8]) {
        // MIRROR-BEGIN capture_push
        let mut index = 0;
        while index < chunk.len() {
            if let Some(byte) = chunk.get(index) {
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
        // MIRROR-END capture_push
    }

    /// Account for one byte: fill the head, then grow or rotate the tail.
    fn push_byte(&mut self, byte: u8) {
        // MIRROR-BEGIN capture_push_byte
        if self.head.len() < self.head_limit {
            self.head.push(byte);
        } else if self.tail_limit > 0 {
            if self.tail.len() < self.tail_limit {
                self.tail.push(byte);
            } else if let Some(slot) = self.tail.get_mut(self.tail_start) {
                *slot = byte;
                self.tail_start = next_tail_start(self.tail_start, self.tail_limit);
            } else {
                // The ring invariant guarantees the oldest slot exists.
            }
        } else {
            // No tail capacity: the byte is counted but not retained.
        }
        // MIRROR-END capture_push_byte
    }

    /// Return how many bytes the stream has produced, saturating at
    /// [`u64::MAX`].
    #[must_use]
    pub(crate) const fn seen(&self) -> u64 {
        self.seen
    }

    /// Copy the tail bytes in `start..end` in arrival order.
    ///
    /// The caller passes `start <= end`, so the capacity subtraction cannot
    /// underflow.
    fn copy_range(&self, start: usize, end: usize) -> Vec<u8> {
        // MIRROR-BEGIN capture_copy_range
        let mut copied = Vec::with_capacity(end - start);
        let mut index = start;
        while index < end {
            if let Some(byte) = self.tail.get(index) {
                copied.push(*byte);
            }
            index += 1;
        }
        copied
        // MIRROR-END capture_copy_range
    }

    /// Return the retained tail in arrival order.
    ///
    /// The ring is copied in two phases, from the oldest byte to the end of the
    /// buffer and then from the start of the buffer to the oldest byte, so the
    /// result never depends on modular indexing.
    #[must_use]
    pub(crate) fn ordered_tail(&self) -> Vec<u8> {
        // MIRROR-BEGIN capture_ordered_tail
        let count = self.tail.len();
        let mut ordered = self.copy_range(self.tail_start, count);
        let mut prefix = self.copy_range(0, self.tail_start);
        ordered.append(&mut prefix);
        ordered
        // MIRROR-END capture_ordered_tail
    }

    /// Consume the account into its retained prefix and ordered tail.
    #[must_use]
    pub(crate) fn finish(self) -> (Vec<u8>, Vec<u8>) {
        let tail = self.ordered_tail();
        (self.head, tail)
    }
}

#[cfg(test)]
#[path = "capture_tests.rs"]
mod tests;
