//! Property tests for suffix allocation and the atomic reservation.
//!
//! The suffix allocator and the reservation are an ordering invariant: however
//! the candidates, pre-existing markers and concurrent allocators interleave,
//! no two successful allocators may receive the same suffix and none may take
//! a name that was already reserved. These properties vary that input space;
//! `fixture_isolation_tests` keeps the deterministic examples and the real
//! thread race.

use std::collections::HashSet;

use camino::Utf8Path;

use super::super::super::fixture_isolation::{
    Claim, Reservations, Suffix, first_unused_suffix, unique_suffix,
};
use proptest::prelude::*;

/// A fresh scratch directory to use as the shared target.
fn scratch_target() -> (tempfile::TempDir, camino::Utf8PathBuf) {
    let temp = tempfile::tempdir().expect("temp dir");
    let root = Utf8Path::from_path(temp.path())
        .expect("temp dir path is UTF-8")
        .to_path_buf();
    (temp, root)
}

proptest! {
    /// Whatever stale names exist and however the clock and process ids
    /// repeat, the suffix chosen is never a stale one.
    #[test]
    fn a_stale_suffix_is_never_chosen_across_pid_reuse_and_clock_wrap(
        offered in proptest::collection::vec(0u16..40, 1..60),
        stale in proptest::collection::hash_set(0u16..40, 0..39),
    ) {
        let free = (0u16..40)
            .find(|candidate| !stale.contains(candidate))
            .expect("a free name");
        let mut sequence = offered
            .into_iter()
            .map(u32::from)
            .chain(std::iter::repeat(u32::from(free)));
        let taken: HashSet<Suffix> = stale
            .iter()
            .map(|value| Suffix::new(format!("s{value}")))
            .collect();

        let chosen = first_unused_suffix(
            || Suffix::new(format!("s{}", sequence.next().expect("an endless sequence"))),
            |candidate| {
                Ok(if taken.contains(candidate) { Claim::Taken } else { Claim::Reserved })
            },
        )
        .expect("the model scan cannot fail");

        prop_assert!(!taken.contains(&chosen), "{chosen} is stale");
    }
}

proptest! {
    /// Under any allocator count, pre-existing markers and offered sequences,
    /// each successful allocator gets a distinct, previously free suffix.
    ///
    /// The allocators run in one thread against a real reservation root, so the
    /// claim is the production atomic `create_dir`. The property is the one the
    /// thread race samples once per run: distinctness, no pre-existing name
    /// claimed, and termination for every offered sequence.
    #[test]
    fn reservation_allocators_stay_distinct_and_avoid_existing_markers(
        preexisting in proptest::collection::hash_set(0u8..24, 0..23),
        offered in proptest::collection::vec(proptest::collection::vec(0u8..24, 1..12), 2..=8),
    ) {
        let (_temp, root) = scratch_target();
        let reservations = Reservations::open_or_create(&root).expect("open the reservation root");
        for value in &preexisting {
            reservations
                .claim(&Suffix::new(format!("p{value}")))
                .expect("reserve a pre-existing marker");
        }
        let taken: HashSet<Suffix> = preexisting
            .iter()
            .map(|value| Suffix::new(format!("p{value}")))
            .collect();

        let mut allocated = Vec::with_capacity(offered.len());
        for sequence in offered {
            let mut candidates = sequence
                .into_iter()
                .map(|value| Suffix::new(format!("p{value}")))
                .chain(std::iter::repeat_with(|| Suffix::new(format!("spare-{}", unique_suffix()))));
            let chosen = first_unused_suffix(
                || candidates.next().expect("an endless candidate stream"),
                |candidate| reservations.claim(candidate),
            )
            .expect("every allocator must eventually reserve a name");
            prop_assert!(!taken.contains(&chosen), "{chosen} was already reserved");
            allocated.push(chosen);
        }

        let unique: HashSet<&Suffix> = allocated.iter().collect();
        prop_assert_eq!(
            unique.len(),
            allocated.len(),
            "allocated suffixes must be pairwise distinct",
        );
    }
}
