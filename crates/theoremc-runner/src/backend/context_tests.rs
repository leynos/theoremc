//! Tests for the injected environment snapshot and probe context.
//!
//! Nothing here reads or mutates the process environment: the snapshot is
//! always supplied explicitly, and the probe runner never starts a process.

use camino::{Utf8Path, Utf8PathBuf};

use super::{EnvironmentSnapshot, PlanningContext, ProbeContext};
use crate::backend::{HostTarget, ReleaseSourcePolicy};
use crate::{CancellationSignal, CommandError, CommandOutput, CommandRequest, CommandRunner};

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
    let environment = EnvironmentSnapshot::from_pairs([("PATH", "/usr/bin:/bin")]);
    let candidates = environment.program_candidates("/opt/fake/bin/fake");
    assert_eq!(
        candidates,
        vec![Utf8PathBuf::from("/opt/fake/bin/fake")],
        "an absolute program must not be joined to a PATH entry"
    );
}

#[test]
fn each_path_entry_contributes_one_candidate() {
    let environment = EnvironmentSnapshot::from_pairs([("PATH", ":/usr/bin::/opt/fake/bin:")]);
    let candidates = environment.program_candidates("fake");
    assert_eq!(
        candidates,
        vec![
            Utf8PathBuf::from("/usr/bin/fake"),
            Utf8PathBuf::from("/opt/fake/bin/fake"),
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
    let environment = EnvironmentSnapshot::from_pairs([("PATH", "/opt/../usr/bin")]);
    let candidates = environment.program_candidates("fake");
    assert_eq!(
        candidates,
        vec![Utf8PathBuf::from("/opt/../usr/bin/fake")],
        "a candidate must preserve its literal PATH entry"
    );
}

#[test]
fn relative_path_entries_yield_no_candidates() {
    let environment = EnvironmentSnapshot::from_pairs([("PATH", "bin:./tools:/usr/bin")]);
    let candidates = environment.program_candidates("fake");
    assert_eq!(
        candidates,
        vec![Utf8PathBuf::from("/usr/bin/fake")],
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
