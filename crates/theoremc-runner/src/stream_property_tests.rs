//! Property tests for bounded stream retention.
//!
//! A `Truncate` stream must keep exactly the final `limit` bytes (or the whole
//! stream when it fits), never signal `Fail` overflow, and report the true
//! number of bytes seen.

use std::io::Cursor;
use std::sync::atomic::{AtomicBool, Ordering};

use proptest::prelude::*;

use crate::StreamLimit;

use super::read_stream;

proptest! {
    #[test]
    fn truncation_keeps_the_final_bytes(
        data in proptest::collection::vec(any::<u8>(), 0..2048),
        limit in 0usize..64,
    ) {
        let overflow = AtomicBool::new(false);
        let stream = read_stream(
            Cursor::new(data.clone()),
            StreamLimit::truncate(limit),
            &overflow,
        )
        .expect("reading a cursor cannot fail");

        prop_assert_eq!(stream.bytes.len(), data.len().min(limit));
        prop_assert!(data.ends_with(&stream.bytes), "the retained bytes must be the tail");
        prop_assert_eq!(
            stream.bytes_seen,
            u64::try_from(data.len()).expect("the length fits in u64")
        );
        prop_assert_eq!(stream.truncated, data.len() > limit);
        prop_assert!(!overflow.load(Ordering::SeqCst));
    }
}
