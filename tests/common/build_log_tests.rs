//! Tests for the build-log queries that guard reuse assertions.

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
