//! Unit tests for the capture-accounting kernel.
//!
//! The cases pin each policy's retained bytes and accounting facts, and drive
//! the tail ring through several wraps so an off-by-one in the write position
//! cannot hide behind a single-chunk test.

use rstest::rstest;

use crate::StreamLimit;

use super::CaptureAccount;

/// Build the account one limit implies.
fn account_for(limit: StreamLimit) -> CaptureAccount {
    let (head_limit, tail_limit) = limit.retention();
    CaptureAccount::new(head_limit, tail_limit)
}

/// The retained ends one case expects.
struct Ends {
    /// The expected prefix.
    head: Vec<u8>,
    /// The expected ordered tail.
    tail: Vec<u8>,
}

#[rstest]
#[case::fail_keeps_the_prefix(StreamLimit::fail(4), vec![b"abcdef".to_vec()], Ends { head: b"abcd".to_vec(), tail: Vec::new() }, 6)]
#[case::truncate_keeps_the_suffix(StreamLimit::truncate(4), vec![b"abcdef".to_vec()], Ends { head: Vec::new(), tail: b"cdef".to_vec() }, 6)]
#[case::bookend_keeps_both_ends(StreamLimit::bookend(2, 2), vec![b"abcdef".to_vec()], Ends { head: b"ab".to_vec(), tail: b"ef".to_vec() }, 6)]
#[case::bookend_keeps_a_short_stream_whole(StreamLimit::bookend(4, 4), vec![b"abc".to_vec()], Ends { head: b"abc".to_vec(), tail: Vec::new() }, 3)]
#[case::bookend_at_capacity_keeps_the_stream_whole(StreamLimit::bookend(4, 4), vec![b"abcdefgh".to_vec()], Ends { head: b"abcd".to_vec(), tail: b"efgh".to_vec() }, 8)]
#[case::bookend_one_over_capacity_drops_one_byte(StreamLimit::bookend(4, 4), vec![b"abcdefghi".to_vec()], Ends { head: b"abcd".to_vec(), tail: b"fghi".to_vec() }, 9)]
#[case::bookend_without_a_tail_is_fail_shaped(StreamLimit::bookend(4, 0), vec![b"abcdef".to_vec()], Ends { head: b"abcd".to_vec(), tail: Vec::new() }, 6)]
#[case::bookend_without_a_head_is_truncate_shaped(StreamLimit::bookend(0, 4), vec![b"abcdef".to_vec()], Ends { head: Vec::new(), tail: b"cdef".to_vec() }, 6)]
fn policies_retain_exactly_the_expected_bytes(
    #[case] limit: StreamLimit,
    #[case] chunks: Vec<Vec<u8>>,
    #[case] ends: Ends,
    #[case] expected_seen: u64,
) {
    let mut account = account_for(limit);
    for chunk in &chunks {
        account.push(chunk);
    }

    assert_eq!(
        account.seen(),
        expected_seen,
        "the account must count every produced byte"
    );
    let (head, tail) = account.finish();
    assert_eq!(head, ends.head, "the retained head must match");
    assert_eq!(tail, ends.tail, "the ordered tail must match");
}

#[test]
fn the_tail_ring_reports_arrival_order_across_wraps() {
    // A three-byte tail fed one byte at a time wraps several times; the oldest
    // byte is always the one three positions behind the newest.
    let mut account = account_for(StreamLimit::bookend(2, 3));
    for byte in b"abcdefg" {
        account.push(&[*byte]);
    }

    let (head, tail) = account.finish();
    assert_eq!(head, b"ab", "the head must keep the first two bytes");
    assert_eq!(
        tail, b"efg",
        "the tail must keep the final three bytes in order"
    );
}

#[test]
fn a_malformed_bookend_pair_cannot_exceed_the_reported_bound() {
    // `StreamLimit`'s fields are public, so a hostile caller can pair a small
    // reported bound with a head larger than the whole budget. The account
    // must still retain no more than the reported bound.
    let limit = StreamLimit {
        bytes: 2,
        policy: crate::OverflowPolicy::Bookend {
            head_bytes: 20_000_000,
        },
    };
    let mut account = account_for(limit);
    account.push(b"abcdef");

    assert_eq!(
        account.seen(),
        6,
        "the account still counts every produced byte"
    );
    let (head, tail) = account.finish();
    assert_eq!(
        head, b"ab",
        "the head must be clamped to the reported bound"
    );
    assert!(tail.is_empty(), "a clamped pair leaves no room for a tail");
}

#[test]
fn a_zero_capacity_account_discards_every_byte() {
    let mut account = account_for(StreamLimit::bookend(0, 0));
    account.push(b"abcdef");

    assert_eq!(
        account.seen(),
        6,
        "the account still counts discarded bytes"
    );
    let (head, tail) = account.finish();
    assert!(head.is_empty(), "a zero-capacity account retains no prefix");
    assert!(tail.is_empty(), "a zero-capacity account retains no suffix");
}
