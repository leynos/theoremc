//! Regression tests for the atomic fixture suffix reservation.
//!
//! The properties here hold under concurrency, so they are exercised with real
//! threads racing on a barrier rather than by reasoning about the scan alone:
//! a scan-only allocator would pass a single-threaded test and still hand one
//! suffix to two processes.

use std::collections::HashSet;
use std::sync::{Arc, Barrier};

use camino::Utf8Path;
use rstest::{fixture, rstest};

use super::super::fixture_isolation::{first_unused_suffix, suffix_is_taken, unique_suffix};
use super::Reservations;

/// A scratch target directory and its owner, shared by the reservation tests.
///
/// The `TempDir` is returned with the path so each test keeps it alive for its
/// whole body; dropping it removes the scratch tree the markers live in.
#[fixture]
fn scratch_target() -> (tempfile::TempDir, camino::Utf8PathBuf) {
    let temp = tempfile::tempdir().expect("create a scratch target");
    let root = Utf8Path::from_path(temp.path())
        .expect("the scratch target path is UTF-8")
        .to_path_buf();
    (temp, root)
}

/// Runs `count` allocators that all offer `offered` first, starting together.
///
/// Each worker claims through the real reservation and then falls back to
/// unique spares, so it terminates even when every name it offered was taken.
fn race_allocators(target: &Utf8Path, count: usize, offered: &[String]) -> Vec<String> {
    let gate = Arc::new(Barrier::new(count));
    // Spawn every worker before joining any. Joining inside the spawn iterator
    // would block on the first worker's barrier wait before its peers exist.
    let handles: Vec<_> = (0..count)
        .map(|_| {
            let thread_gate = Arc::clone(&gate);
            let thread_target = target.to_path_buf();
            let thread_offered = offered.to_vec();
            std::thread::spawn(move || {
                // Reach the barrier before any fallible setup: a worker that
                // panicked earlier would never arrive and the others would block.
                thread_gate.wait();
                let reservations = Reservations::open_or_create(&thread_target)
                    .expect("open the reservation root");
                let mut candidates =
                    thread_offered.into_iter().chain(std::iter::repeat_with(|| {
                        format!("spare-{}", unique_suffix())
                    }));
                first_unused_suffix(
                    || candidates.next().expect("an endless candidate stream"),
                    |candidate| reservations.claim(candidate).map(|claimed| !claimed),
                )
                .expect("every allocator must eventually reserve a name")
            })
        })
        .collect();
    handles
        .into_iter()
        .map(|worker| worker.join().expect("the allocator thread must not panic"))
        .collect()
}

/// A suffix another allocator already claimed is skipped.
#[rstest]
fn a_pre_existing_reservation_marker_is_skipped(
    scratch_target: (tempfile::TempDir, camino::Utf8PathBuf),
) {
    let (_temp, root) = scratch_target;
    let reservations = Reservations::open_or_create(&root).expect("open the reservation root");
    assert!(
        reservations.claim("already").expect("claim the first name"),
        "the first claim of a free suffix must succeed",
    );

    let mut offered = ["already", "fresh"].into_iter().map(str::to_owned);
    let chosen = first_unused_suffix(
        || offered.next().expect("a candidate is offered"),
        |candidate| reservations.claim(candidate).map(|claimed| !claimed),
    );

    assert_eq!(
        chosen.as_deref(),
        Ok("fresh"),
        "a suffix another allocator holds must be skipped",
    );
}

/// Allocators racing on the same names receive distinct suffixes.
///
/// A non-atomic check would hand one name to several workers, because each can
/// scan before any of them writes. The barrier makes that overlap likely.
#[rstest]
fn competing_allocators_never_receive_the_same_suffix(
    scratch_target: (tempfile::TempDir, camino::Utf8PathBuf),
) {
    let (_temp, root) = scratch_target;
    let contested: Vec<String> = (0..8).map(|index| format!("contested{index}")).collect();

    let reserved: HashSet<String> = race_allocators(&root, 6, &contested).into_iter().collect();

    assert_eq!(
        reserved.len(),
        6,
        "six racing allocators must reserve six distinct suffixes, got {reserved:?}",
    );
}

/// A stale build directory makes its suffix taken without a marker existing.
///
/// The scan runs before the claim, so an earlier process's build output is
/// skipped and no marker is left behind for it.
#[rstest]
fn a_stale_build_directory_is_skipped_before_a_marker_is_written(
    scratch_target: (tempfile::TempDir, camino::Utf8PathBuf),
) {
    let (_temp, root) = scratch_target;
    let build = root.join("debug/build");
    cap_std::fs_utf8::Dir::create_ambient_dir_all(&build, cap_std::ambient_authority())
        .expect("create the build directory");
    cap_std::fs_utf8::Dir::create_ambient_dir_all(
        build.join("fx_stale-0123456789abcdef"),
        cap_std::ambient_authority(),
    )
    .expect("create a stale build directory");

    let reservations = Reservations::open_or_create(&root).expect("open the reservation root");
    assert!(
        !reservations.claim("stale").expect("scan the stale name"),
        "a suffix with existing build output must not be claimed",
    );
    assert!(
        suffix_is_taken(&root, "stale").expect("rescan the stale name"),
        "the stale build directory must still make the suffix taken",
    );
    assert!(
        !root.join("fixture-reservations/fx_stale").exists(),
        "a skipped stale name must not leave a reservation marker",
    );
}
