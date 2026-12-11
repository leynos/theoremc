//! Records a fixture command's child so a later run can reap a survivor.
//!
//! A test killed by a signal cannot run its destructors: the `cargo` child it
//! started survives in its own process group, and the operating system releases
//! the file lock at the same moment. The child's process id and start time are
//! recorded beside the lock; the next fixture command, which already holds the
//! lock, kills a recorded child that is still alive before starting its own.
//!
//! The start time makes the kill safe: a process id can be reused, but not with
//! the same start time, so a record never redirects the kill to an unrelated
//! process. Only a child that leads its own process group is killed, because
//! that is the group the fixture runner created.
//!
//! On hosts without `/proc` there is nothing to inspect, so the record is still
//! written and removed but no survivor is reaped.

use camino::{Utf8Path, Utf8PathBuf};

/// The record's file name, beside the lock file.
const CHILD_RECORD_NAME: &str = "fixture-cargo.child";

/// How long a reap waits for a killed group to disappear.
#[cfg(unix)]
const REAP_GRACE: std::time::Duration = std::time::Duration::from_secs(5);

/// How often the reap checks whether the group has gone.
#[cfg(unix)]
const REAP_POLL: std::time::Duration = std::time::Duration::from_millis(25);

/// Returns the record path that belongs to the lock at `lock_path`.
pub(super) fn record_path(lock_path: &Utf8Path) -> Utf8PathBuf {
    lock_path.with_file_name(CHILD_RECORD_NAME)
}

/// Records the child `pid` as the fixture command now running.
///
/// Recording is best-effort: a host without `/proc` cannot verify a process's
/// identity, so it keeps no record rather than risking a kill by process id
/// alone. The supervisor still bounds a survivor's lifetime there; only the
/// earlier exclusion check is unavailable.
pub(super) fn record(record: &Utf8Path, pid: u32) {
    let Some(start_time) = start_time_of(pid) else {
        return;
    };
    let _write_result = write(record, &format!("{pid} {start_time}\n"));
}

/// Kills a recorded child that is still alive, then removes the record.
///
/// # Errors
///
/// Returns an error when the record cannot be read or removed.
pub(super) fn reap_stale(record: &Utf8Path) -> Result<(), String> {
    let Some(contents) = read(record)? else {
        return Ok(());
    };
    if let Some(pid) = live_recorded_child(&contents) {
        kill_group(pid)?;
        if !wait_gone(pid) {
            return Err(format!(
                "the recorded fixture child {pid} did not exit after the group kill; \
                 refusing to start another command beside it"
            ));
        }
    }
    clear(record)
}

/// Removes the record, reporting an unremovable one.
///
/// # Errors
///
/// Returns an error when the record exists and cannot be removed.
pub(super) fn clear(record: &Utf8Path) -> Result<(), String> {
    let Some(parent) = record.parent() else {
        return Ok(());
    };
    let Some(name) = record.file_name() else {
        return Ok(());
    };
    let dir = cap_std::fs::Dir::open_ambient_dir(parent, cap_std::ambient_authority())
        .map_err(|error| format!("could not open {parent} to clear the child record: {error}"))?;
    match dir.remove_file(name) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(format!(
            "could not remove the child record {record}: {error}"
        )),
    }
}

/// Returns the recorded process id when it still names the same live child.
///
/// A missing record, a malformed record, a gone process, a reused process id,
/// and a child that does not lead its own group all report `None`.
#[cfg(unix)]
fn live_recorded_child(contents: &str) -> Option<u32> {
    let mut fields = contents.split_whitespace();
    let pid = fields.next()?.parse::<u32>().ok()?;
    let recorded_start = fields.next()?.parse::<u64>().ok()?;
    let stat = process_stat(pid)?;
    let group = i32::try_from(pid).ok()?;
    (!stat.is_zombie() && stat.start_time == recorded_start && stat.pgrp == group).then_some(pid)
}

/// The parts of `/proc/<pid>/stat` this module relies on.
#[cfg(unix)]
struct ProcessStat {
    /// The process state (`state`, field 3); `Z` is a terminated process.
    state: char,
    /// The process group id (`pgrp`, field 5).
    pgrp: i32,
    /// The process start time in clock ticks since boot (field 22).
    start_time: u64,
}

#[cfg(unix)]
impl ProcessStat {
    /// Returns whether the process has terminated and awaits a reaper.
    ///
    /// A killed orphan is reaped by whatever inherits it, which in a container
    /// can be a PID 1 that never calls `wait`. A zombie has already stopped, so
    /// the reap is complete for this purpose.
    const fn is_zombie(&self) -> bool {
        self.state == 'Z'
    }
}

/// Reads the `pgrp` and start time of `pid`, if the process exists.
#[cfg(unix)]
fn process_stat(pid: u32) -> Option<ProcessStat> {
    let proc_dir =
        cap_std::fs::Dir::open_ambient_dir("/proc", cap_std::ambient_authority()).ok()?;
    let text = proc_dir.read_to_string(format!("{pid}/stat")).ok()?;
    // The command name is parenthesized and may itself contain spaces or
    // parentheses, so the fields start after the last ')'.
    let (_, rest) = text.rsplit_once(')')?;
    let fields: Vec<&str> = rest.split_whitespace().collect();
    Some(ProcessStat {
        state: fields.first()?.chars().next()?,
        pgrp: fields.get(2)?.parse().ok()?,
        start_time: fields.get(19)?.parse().ok()?,
    })
}

/// Returns the process start time on hosts with `/proc`.
#[cfg(unix)]
fn start_time_of(pid: u32) -> Option<u64> {
    process_stat(pid).map(|stat| stat.start_time)
}

/// Records a placeholder start time on hosts without `/proc`.
///
/// The record is still written and cleared, but nothing inspects a survivor
/// there, so the value is never compared.
#[cfg(not(unix))]
fn start_time_of(_pid: u32) -> Option<u64> {
    Some(0)
}

/// Reports no live recorded child on hosts without `/proc`.
#[cfg(not(unix))]
fn live_recorded_child(_contents: &str) -> Option<u32> {
    None
}

/// Kills the process group led by `pid`, treating an absent group as success.
///
/// # Errors
///
/// Returns an error when the operating system refuses the signal for any reason
/// other than the group already being gone.
#[cfg(unix)]
fn kill_group(pid: u32) -> Result<(), String> {
    let Some(raw) = i32::try_from(pid)
        .ok()
        .and_then(rustix::process::Pid::from_raw)
    else {
        return Ok(());
    };
    match rustix::process::kill_process_group(raw, rustix::process::Signal::KILL) {
        Ok(()) | Err(rustix::io::Errno::SRCH) => Ok(()),
        Err(error) => Err(format!(
            "could not kill the fixture child group {pid}: {error}"
        )),
    }
}

/// Reports no process groups on hosts without them.
#[cfg(not(unix))]
fn kill_group(_pid: u32) -> Result<(), String> {
    Ok(())
}

/// Waits, bounded, for the killed group to disappear.
#[cfg(unix)]
fn wait_gone(pid: u32) -> bool {
    let started = std::time::Instant::now();
    while started.elapsed() < REAP_GRACE {
        if process_stat(pid).is_none_or(|stat| stat.is_zombie()) {
            return true;
        }
        std::thread::sleep(REAP_POLL);
    }
    false
}

/// Nothing to wait for on hosts without process groups.
#[cfg(not(unix))]
fn wait_gone(_pid: u32) -> bool {
    true
}

/// Writes `contents` to `path`.
fn write(path: &Utf8Path, contents: &str) -> Result<(), String> {
    let (Some(parent), Some(name)) = (path.parent(), path.file_name()) else {
        return Err(format!("{path} is not a record file path"));
    };
    let dir = cap_std::fs::Dir::open_ambient_dir(parent, cap_std::ambient_authority())
        .map_err(|error| format!("could not open {parent} for the child record: {error}"))?;
    dir.write(name, contents)
        .map_err(|error| format!("could not write the child record {path}: {error}"))
}

/// Reads `path`, reporting absence as `None`.
fn read(path: &Utf8Path) -> Result<Option<String>, String> {
    let (Some(parent), Some(name)) = (path.parent(), path.file_name()) else {
        return Err(format!("{path} is not a record file path"));
    };
    let dir = cap_std::fs::Dir::open_ambient_dir(parent, cap_std::ambient_authority())
        .map_err(|error| format!("could not open {parent} for the child record: {error}"))?;
    match dir.read_to_string(name) {
        Ok(contents) => Ok(Some(contents)),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(format!("could not read the child record {path}: {error}")),
    }
}
