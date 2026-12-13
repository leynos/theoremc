//! Tests for recognizing the shared build-directory lock notice.

use super::{contains_build_directory_lock, observe_build_lock};

/// The full build-directory notice, as Cargo prints it, counts.
#[test]
fn the_build_directory_notice_counts() {
    assert!(
        contains_build_directory_lock(concat!(
            "    Blocking waiting for file lock on build directory ",
            "(/t/theoremc-fixture-builds/debug/.cargo-build-lock)",
        )),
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

/// A lock notice for another target must not be read as this lock.
#[test]
fn another_lock_notice_does_not_count() {
    assert!(
        !contains_build_directory_lock("    Blocking waiting for file lock on build outputs"),
        "only the exact build-directory notice is accepted",
    );
}

/// A readable log without the notice answers `false` rather than erroring.
#[test]
fn a_readable_log_without_the_notice_is_false() {
    assert_eq!(
        observe_build_lock(Ok(b"Compiling fixture".to_vec())),
        Ok(false),
        "a readable log with no lock notice must answer false",
    );
}
