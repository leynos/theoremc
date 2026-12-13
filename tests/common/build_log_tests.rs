//! Tests for the build-log queries that guard reuse assertions.
//!
//! A reuse assertion is only as good as the log it reads, so these tests cover
//! both halves: a truncated log must be refused, and the `Compiling` query must
//! report every package Cargo named, in log order, without deduplicating.

use super::super::command_reader::TRUNCATION_NOTE;
use super::BuildLog;

/// A truncated log would hide a later `Compiling` line, so reuse cannot be
/// proven from it.
#[test]
fn a_truncated_log_cannot_prove_reuse() {
    let log = BuildLog(format!("Compiling fx_1_0\n{TRUNCATION_NOTE}"));

    assert!(
        log.require_complete().is_err(),
        "a truncated log must be rejected, not read as a complete one",
    );
}

/// An untruncated log, even a large one, remains valid evidence.
#[test]
fn a_complete_log_proves_reuse() -> Result<(), String> {
    let log = BuildLog("Compiling fx_1_0\n".to_owned());

    log.require_complete()
}

/// The compiled-package query reports each name in log order.
///
/// A warm shared target prints one `Compiling` line per unit it actually
/// built, so the order says what was built when — which is what a reuse
/// assertion compares against.
#[test]
fn compiled_packages_are_reported_in_log_order() {
    let log = BuildLog(
        concat!(
            "   Compiling fx_a v0.1.0\n",
            "   Compiling theoremc-build-support v0.1.0\n",
            "   Compiling fx_b v0.1.0\n",
        )
        .to_owned(),
    );

    assert_eq!(
        log.compiled_packages(),
        vec![
            "fx_a".to_owned(),
            "theoremc-build-support".to_owned(),
            "fx_b".to_owned(),
        ],
        "every Compiling line must be reported, in log order",
    );
}

/// A repeated package is reported twice.
///
/// Cargo builds more than one unit of a package when its build script and its
/// library both compile; collapsing the repetition would hide a second build
/// that a reuse assertion is meant to notice.
#[test]
fn a_repeated_package_is_reported_each_time() {
    let log =
        BuildLog(concat!("   Compiling fx_1 v0.1.0\n", "   Compiling fx_1 v0.1.0\n",).to_owned());

    assert_eq!(
        log.compiled_packages(),
        vec!["fx_1".to_owned(), "fx_1".to_owned()],
        "each Compiling line must be reported, repetitions included",
    );
}

/// A foreign package name is reported as written, so the caller can reject it.
///
/// The shared target is reused by every fixture, so a name that belongs to
/// another fixture or a third-party dependency is exactly what the reuse
/// assertion must be able to see.
#[test]
fn a_foreign_package_name_is_reported_verbatim() {
    let log = BuildLog(
        concat!(
            "   Compiling serde v1.0.0\n",
            "   Compiling fx_other v0.1.0\n",
            "   Compiling theoremc-core v0.1.0\n",
        )
        .to_owned(),
    );

    let foreign: Vec<String> = log
        .compiled_packages()
        .into_iter()
        .filter(|name| name != "fx_own")
        .collect();

    assert_eq!(
        foreign,
        vec![
            "serde".to_owned(),
            "fx_other".to_owned(),
            "theoremc-core".to_owned(),
        ],
        "a foreign package must survive the query, so it can be rejected",
    );
}
