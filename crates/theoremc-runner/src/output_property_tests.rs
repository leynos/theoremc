//! Property tests for captured-stream retention facts.

use proptest::prelude::*;

use crate::CapturedStream;

proptest! {
    #[test]
    fn retention_facts_are_derived_from_the_bytes(
        bytes in proptest::collection::vec(any::<u8>(), 0..128),
        seen in 0u64..1_000,
        limit in 0u64..1_000,
    ) {
        let retained = u64::try_from(bytes.len()).expect("the length fits in u64");
        let stream = CapturedStream::new(bytes, seen, limit);

        prop_assert_eq!(stream.bytes_retained, retained);
        prop_assert_eq!(stream.truncated, seen > retained);
        prop_assert_eq!(stream.limit_bytes, limit);
        prop_assert_eq!(stream.bytes_seen, seen);
    }
}
