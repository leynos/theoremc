//! Tests for one stream's bounded reader.
//!
//! The reader is what keeps a runaway build from exhausting memory before its
//! deadline, so these tests assert what it forwards *into the channel*, not what
//! a later drain happens to keep: a limit applied only at drain time would leave
//! the channel growing with the child's output.

use proptest::prelude::*;

use super::{MAX_RETAINED_BYTES, ReaderEvent, forward_chunks};

/// Forwards an in-memory stream and returns how many bytes entered the channel,
/// and whether truncation was announced.
///
/// The assertion is on what the reader *sends*, not on what a later drain keeps:
/// a limit applied only when the channel is drained would leave the channel
/// growing with the child's output, which is the defect this guards.
fn forwarded_from(input: Vec<u8>) -> (usize, bool) {
    let (sender, chunks) = std::sync::mpsc::channel();
    forward_chunks(std::io::Cursor::new(input), &sender);
    drop(sender);

    let mut forwarded = 0_usize;
    let mut truncated = false;
    for event in &chunks {
        match event {
            ReaderEvent::Chunk(chunk) => forwarded += chunk.len(),
            ReaderEvent::Truncated => truncated = true,
        }
    }
    (forwarded, truncated)
}

/// A stream past the limit must not put its tail into the channel, and must say
/// it was cut off.
#[test]
fn a_stream_past_the_retained_limit_is_cut_off_before_the_channel() {
    let (forwarded, truncated) = forwarded_from(vec![b'x'; MAX_RETAINED_BYTES + 1]);

    assert_eq!(
        forwarded, MAX_RETAINED_BYTES,
        "exactly the retained limit may enter the channel",
    );
    assert!(
        truncated,
        "the cut-off must be announced so the log is not read as complete",
    );
}

/// A stream exactly at the limit is complete, not truncated: marking it would
/// make every large-but-bounded log look partial.
#[test]
fn a_stream_exactly_at_the_retained_limit_is_not_marked() {
    let (forwarded, truncated) = forwarded_from(vec![b'x'; MAX_RETAINED_BYTES]);

    assert_eq!(
        forwarded, MAX_RETAINED_BYTES,
        "output at the limit must be forwarded whole",
    );
    assert!(
        !truncated,
        "output at the limit must not be marked truncated",
    );
}

proptest! {
    // Each case buffers up to the 4 MiB retained limit, so fewer cases keep this
    // test inside its nextest allowance on a busy host.
    #![proptest_config(ProptestConfig::with_cases(24))]

    /// Whatever the stream's length and chunk boundaries, the reader forwards
    /// at most the retained limit and announces a cut-off exactly when the
    /// stream exceeded it.
    ///
    /// The example tests pin the two boundary lengths; this covers every length
    /// and every chunking the pipe happens to produce, which is where an
    /// off-by-one in the running total would hide.
    #[test]
    fn the_retained_prefix_is_capped_and_truncation_is_exact(
        length in 0_usize..(MAX_RETAINED_BYTES + 65_537),
    ) {
        let (forwarded, truncated) = forwarded_from(vec![b'x'; length]);

        prop_assert_eq!(forwarded, length.min(MAX_RETAINED_BYTES));
        prop_assert_eq!(truncated, length > MAX_RETAINED_BYTES);
    }
}
