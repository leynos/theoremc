//! Property tests for bounded stream retention.
//!
//! A `Truncate` stream must keep exactly the final `limit` bytes (or the whole
//! stream when it fits), and a `Bookend` stream must keep the prefix and the
//! suffix with the accounting facts predicted by the capture specification.
//! The bookend run also tallies the boundary classes it covers, so a generator
//! that stopped reaching a boundary would fail rather than pass vacuously.

use std::{cell::RefCell, cmp::Ordering, io::Cursor, sync::atomic::AtomicBool};

use proptest::{
    prelude::*,
    test_runner::{Config as ProptestConfig, TestRunner},
};

use crate::StreamLimit;
use crate::capture::CaptureAccount;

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
        prop_assert!(
            !overflow.load(std::sync::atomic::Ordering::SeqCst),
            "a truncating stream must not signal overflow"
        );
    }
}

/// How many generated cases fell into each accounting boundary.
#[derive(Debug, Default)]
struct Boundaries {
    /// The stream fitted in the combined limit.
    below: usize,
    /// The stream exactly filled the combined limit.
    equal: usize,
    /// The stream exceeded the combined limit by one byte.
    one_over: usize,
    /// The stream exceeded the combined limit by more than one byte.
    far_over: usize,
}

/// One generated bookend case: chunks, then the head and tail limits.
type Case = (Vec<Vec<u8>>, usize, usize);

/// Classify one case and record which boundary it exercises.
fn record(total: usize, capacity: usize, boundaries: &RefCell<Boundaries>) {
    let mut tally = boundaries.borrow_mut();
    match total.cmp(&capacity) {
        Ordering::Less => tally.below += 1,
        Ordering::Equal => tally.equal += 1,
        Ordering::Greater if total == capacity + 1 => tally.one_over += 1,
        Ordering::Greater => tally.far_over += 1,
    }
}

/// Check one generated case against the capture specification.
fn check_case(case: Case, boundaries: &RefCell<Boundaries>) -> Result<(), TestCaseError> {
    let (chunks, head_bytes, tail_bytes) = case;
    let data: Vec<u8> = chunks.iter().flatten().copied().collect();
    let total = data.len();
    let capacity = head_bytes + tail_bytes;
    let limit = StreamLimit::bookend(head_bytes, tail_bytes);
    let overflow = AtomicBool::new(false);
    let stream =
        read_stream(Cursor::new(data.clone()), limit, &overflow).expect("a cursor cannot fail");

    let head_count = total.min(head_bytes);
    let tail_count = total.saturating_sub(head_bytes).min(tail_bytes);
    let expected_head = data.get(..head_count).expect("the head prefix is in range");
    let expected_tail = data
        .get(total - tail_count..)
        .expect("the tail suffix is in range");
    let mut expected = expected_head.to_vec();
    expected.extend_from_slice(expected_tail);

    prop_assert_eq!(
        stream.head(),
        expected_head,
        "the head must be the stream prefix"
    );
    prop_assert_eq!(
        stream.tail(),
        expected_tail,
        "the tail must be the stream suffix"
    );
    prop_assert_eq!(&stream.bytes, &expected, "the bytes must be head then tail");
    prop_assert_eq!(
        stream.head_bytes,
        u64::try_from(head_count).expect("fits"),
        "the split must name the prefix"
    );
    prop_assert_eq!(
        stream.bytes_seen,
        u64::try_from(total).expect("fits"),
        "every byte must be counted"
    );
    prop_assert_eq!(
        stream.bytes_retained,
        u64::try_from(expected.len()).expect("fits"),
        "retention must be reported"
    );
    prop_assert_eq!(
        stream.limit_bytes,
        u64::try_from(capacity).expect("fits"),
        "the combined limit must be reported"
    );
    prop_assert_eq!(
        stream.truncated,
        total > capacity,
        "truncation means exceeded"
    );
    prop_assert!(
        !overflow.load(std::sync::atomic::Ordering::SeqCst),
        "a bookend stream must not signal overflow"
    );

    record(total, capacity, boundaries);
    Ok(())
}

#[test]
fn bookend_accounting_matches_the_concatenated_stream() {
    let strategy = (
        proptest::collection::vec(proptest::collection::vec(any::<u8>(), 0..6), 0..7),
        0usize..7,
        0usize..7,
    );
    let config = ProptestConfig {
        cases: 512,
        max_shrink_iters: 64,
        ..ProptestConfig::default()
    };
    let mut runner = TestRunner::new(config);
    let boundaries = RefCell::new(Boundaries::default());

    runner
        .run(&strategy, |case| check_case(case, &boundaries))
        .expect("every generated bookend case must hold");

    let tally = boundaries.into_inner();
    assert!(
        tally.below > 0,
        "the run must exercise streams shorter than their limit"
    );
    assert!(
        tally.equal > 0,
        "the run must exercise streams exactly at their limit"
    );
    assert!(
        tally.one_over > 0,
        "the run must exercise streams one byte over their limit"
    );
    assert!(
        tally.far_over > 0,
        "the run must exercise streams far over their limit"
    );
}

/// The retained ends a concatenated stream must have.
fn expected_ends(data: &[u8], head_bytes: usize, tail_bytes: usize) -> (Vec<u8>, Vec<u8>) {
    let head_count = data.len().min(head_bytes);
    let tail_count = data.len().saturating_sub(head_bytes).min(tail_bytes);
    let head = data
        .get(..head_count)
        .expect("the head prefix is in range")
        .to_vec();
    let tail = data
        .get(data.len() - tail_count..)
        .expect("the tail suffix is in range")
        .to_vec();
    (head, tail)
}

#[test]
fn chunked_pushes_match_the_concatenated_stream() {
    // The reader flattens whatever its pipe hands it, so this property drives
    // the generated chunk sequence straight into `push`, where each call is a
    // distinct capture-account transition.
    let strategy = (
        proptest::collection::vec(proptest::collection::vec(any::<u8>(), 0..6), 0..7),
        0usize..7,
        0usize..7,
    );
    let config = ProptestConfig {
        cases: 512,
        max_shrink_iters: 64,
        ..ProptestConfig::default()
    };
    let mut runner = TestRunner::new(config);

    runner
        .run(&strategy, |(chunks, head_bytes, tail_bytes)| {
            let data: Vec<u8> = chunks.iter().flatten().copied().collect();
            let limit = StreamLimit::bookend(head_bytes, tail_bytes);
            let (head_limit, tail_limit) = limit.retention();
            let mut account = CaptureAccount::new(head_limit, tail_limit);
            for chunk in &chunks {
                account.push(chunk);
            }
            let seen = account.seen();
            let (head, tail) = account.finish();
            let (expected_head, expected_tail) = expected_ends(&data, head_limit, tail_limit);

            prop_assert_eq!(
                seen,
                u64::try_from(data.len()).expect("fits"),
                "each push must account for its whole chunk"
            );
            prop_assert_eq!(head, expected_head, "the head must be the stream prefix");
            prop_assert_eq!(tail, expected_tail, "the tail must be the stream suffix");
            Ok(())
        })
        .expect("every generated chunk sequence must hold");
}
