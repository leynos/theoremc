//! Platform-independent tests for the stop report.
//!
//! The report is a pure function of its inputs, so it is tested on every
//! target; only the process-driving helpers are Unix-only.

use std::time::Duration;

use super::{Reap, describe_stop};

/// Every signal-and-reap combination is reported for what it is.
///
/// The reporting is pure (`describe_stop`), so this covers a delivered or
/// failed signal against an exited, still-running or unreadable child without
/// depending on whether a real process happens to survive `SIGKILL`.
#[test]
fn stop_reports_the_signal_and_reap_outcomes() {
    let cases = [
        (true, Reap::Exited, "killed and reaped", false),
        (
            false,
            Reap::Exited,
            "reaped without a delivered signal",
            true,
        ),
        (
            true,
            Reap::StillRunning,
            "not reaped within the grace period",
            false,
        ),
        (
            true,
            Reap::Failed,
            "could not read the child's status",
            false,
        ),
    ];

    for (signalled, reap, expected, signal_failure) in cases {
        let report = describe_stop(Duration::from_millis(10), signalled, reap);
        assert!(
            report.contains("still running after"),
            "the report must say the helper outlived its bound: {report}",
        );
        assert!(
            report.contains(expected),
            "the report must contain {expected:?}: {report}",
        );
        assert_eq!(
            report.contains("the signal was not delivered"),
            signal_failure,
            "the signal-failure note must appear only when the signal failed: {report}",
        );
        assert!(
            signalled || !report.contains("killed and reaped"),
            "the report must never claim a kill after a failed signal: {report}",
        );
    }
}
