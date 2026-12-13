//! Tests for recognising the shared build-directory lock notice.

use super::contains_build_directory_lock;

/// The full build-directory notice, as Cargo prints it, counts.
#[test]
fn the_build_directory_notice_counts() {
    assert!(
        contains_build_directory_lock(
            "    Blocking waiting for file lock on build directory \
             (/t/theoremc-fixture-builds/debug/.cargo-build-lock)",
        ),
        "the build-directory notice must count as contention evidence",
    );
}

/// A package-cache wait is a different lock and must be rejected.
#[test]
fn a_package_cache_notice_does_not_count() {
    assert!(
        !contains_build_directory_lock("    Blocking waiting for file lock on package cache"),
        "a package-cache wait must not be read as build-directory contention",
    );
}

/// The match is anchored on the full notice, not a prefix of the build path.
#[test]
fn an_unrelated_line_does_not_count() {
    assert!(
        !contains_build_directory_lock(
            "    Blocking waiting for file lock on build directoryless state"
        ),
        "only the exact build-directory notice is accepted",
    );
}
