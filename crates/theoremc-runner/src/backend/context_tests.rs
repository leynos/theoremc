//! Tests for the injected environment snapshot and probe context.
//!
//! Nothing here reads or mutates the process environment: the snapshot is
//! always supplied explicitly, and the probe runner never starts a process.

use camino::{Utf8Path, Utf8PathBuf};

use super::{EnvironmentSnapshot, PlanningContext, ProbeContext};
use crate::backend::{HostTarget, ReleaseSourcePolicy};
use crate::{CancellationSignal, CommandError, CommandOutput, CommandRequest, CommandRunner};

/// The platform's PATH separator.
#[cfg(not(windows))]
const PATH_SEP: char = ':';
#[cfg(windows)]
const PATH_SEP: char = ';';

/// An absolute directory on this platform.
#[cfg(not(windows))]
const ABSOLUTE_DIR: &str = "/opt/fake/bin";
#[cfg(windows)]
const ABSOLUTE_DIR: &str = r"C:\opt\fake\bin";

/// A second absolute directory on this platform.
#[cfg(not(windows))]
const OTHER_ABSOLUTE_DIR: &str = "/usr/bin";
#[cfg(windows)]
const OTHER_ABSOLUTE_DIR: &str = r"C:\usr\bin";

/// An absolute program on this platform.
#[cfg(not(windows))]
const ABSOLUTE_PROGRAM: &str = "/opt/fake/bin/fake";
#[cfg(windows)]
const ABSOLUTE_PROGRAM: &str = r"C:\opt\fake\bin\fake.exe";

/// A PATH entry that preserves a parent-directory component.
#[cfg(not(windows))]
const PARENT_ENTRY: &str = "/opt/../usr/bin";
#[cfg(windows)]
const PARENT_ENTRY: &str = r"C:\opt\..\usr\bin";

/// Join PATH entries with this platform's separator.
fn path_value(entries: &[&str]) -> String {
    entries.join(&PATH_SEP.to_string())
}

/// A runner that refuses every request before a process is created.
struct NeverRuns;

impl CommandRunner for NeverRuns {
    fn run(&self, _request: &CommandRequest<'_>) -> Result<CommandOutput, CommandError> {
        Err(CommandError::CancelledBeforeStart)
    }
}

#[test]
fn an_environment_snapshot_reads_the_supplied_pairs() {
    let environment =
        EnvironmentSnapshot::from_pairs([("FAKE_HOME", "/opt/fake"), ("FAKE_MODE", "check")]);
    assert_eq!(
        environment.get("FAKE_HOME"),
        Some("/opt/fake"),
        "a supplied value must be readable"
    );
    assert_eq!(
        environment.get("FAKE_MODE"),
        Some("check"),
        "every supplied value must be readable"
    );
    assert_eq!(
        environment.get("MISSING"),
        None,
        "an absent value must read as none"
    );
}

#[test]
fn an_absolute_program_is_its_own_candidate() {
    let path = path_value(&[OTHER_ABSOLUTE_DIR]);
    let environment = EnvironmentSnapshot::from_pairs([("PATH", path.as_str())]);
    let candidates = environment.program_candidates(ABSOLUTE_PROGRAM);
    assert_eq!(
        candidates,
        vec![Utf8PathBuf::from(ABSOLUTE_PROGRAM)],
        "an absolute program must not be joined to a PATH entry"
    );
}

#[test]
fn each_path_entry_contributes_one_candidate() {
    let path = path_value(&["", OTHER_ABSOLUTE_DIR, "", ABSOLUTE_DIR, ""]);
    let environment = EnvironmentSnapshot::from_pairs([("PATH", path.as_str())]);
    let candidates = environment.program_candidates("fake");
    assert_eq!(
        candidates,
        vec![
            Utf8PathBuf::from(OTHER_ABSOLUTE_DIR).join("fake"),
            Utf8PathBuf::from(ABSOLUTE_DIR).join("fake"),
        ],
        "only non-empty PATH entries must contribute a candidate"
    );
}

#[test]
fn a_missing_path_yields_no_candidates() {
    let candidates = EnvironmentSnapshot::default().program_candidates("fake");
    assert!(
        candidates.is_empty(),
        "a bare program without PATH has no candidate"
    );
}

#[test]
fn parent_directory_entries_are_not_normalized() {
    let environment = EnvironmentSnapshot::from_pairs([("PATH", PARENT_ENTRY)]);
    let candidates = environment.program_candidates("fake");
    assert_eq!(
        candidates,
        vec![Utf8PathBuf::from(PARENT_ENTRY).join("fake")],
        "a candidate must preserve its literal PATH entry"
    );
}

#[test]
fn relative_path_entries_yield_no_candidates() {
    let path = path_value(&["bin", "./tools", OTHER_ABSOLUTE_DIR]);
    let environment = EnvironmentSnapshot::from_pairs([("PATH", path.as_str())]);
    let candidates = environment.program_candidates("fake");
    assert_eq!(
        candidates,
        vec![Utf8PathBuf::from(OTHER_ABSOLUTE_DIR).join("fake")],
        "only absolute PATH entries may name a program candidate"
    );
}

#[test]
fn a_probe_context_exposes_the_attached_cancellation_signal() {
    let environment = EnvironmentSnapshot::default();
    let sources = ReleaseSourcePolicy::https_only();
    let planning = PlanningContext::new(
        &environment,
        HostTarget::new("x86-linux"),
        Utf8Path::new("/workspace"),
        &sources,
    );
    let runner = NeverRuns;
    let probe = ProbeContext::new(&planning, &runner);
    assert!(
        probe.cancellation.is_none(),
        "a new probe context must carry no signal"
    );

    let signal = CancellationSignal::new();
    let with_signal = probe.with_cancellation(&signal);
    let attached = with_signal
        .cancellation
        .expect("with_cancellation must expose the caller's signal");
    attached.cancel();
    assert!(
        signal.is_cancelled(),
        "the attached signal must be the caller's signal"
    );
    assert!(
        probe.cancellation.is_none(),
        "with_cancellation must not mutate the original context"
    );
}
