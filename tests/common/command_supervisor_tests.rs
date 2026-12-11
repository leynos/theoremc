//! Tests for the supervisor that outlives a cancelled test.
//!
//! The supervisor is what keeps a fixture command bounded and exclusive after
//! its test process dies, so these tests drive it directly: the bound with no
//! runner watching, a fast command, a background descendant, and the
//! status-file mapping the runner relies on.

use std::process::Command;
use std::time::Duration;

/// The supervisor enforces its bound without any runner watching it.
///
/// This is the cancelled-owner case: the shell supervisor outlives the process
/// that started it and kills the whole process group itself. The margin is
/// shortened so the test does not wait for the production one.
#[cfg(unix)]
#[test]
fn the_supervisor_ends_a_command_that_outlives_its_bound() -> Result<(), String> {
    let mut command = Command::new("sh");
    command.args(["-c", "exec sleep 30"]);
    let temp = tempfile::tempdir().map_err(|error| error.to_string())?;
    let status = camino::Utf8Path::from_path(temp.path())
        .ok_or_else(|| "the scratch path is not UTF-8".to_owned())?
        .join("fixture-cargo.status");
    let started = std::time::Instant::now();
    let supervised = super::supervise(&command, Duration::from_millis(100), &status);

    let outcome = super::super::run_within_deadline(supervised, Duration::from_secs(10));

    let output = outcome.map_err(|failure| failure.to_string())?;
    if output.is_success() {
        return Err("the supervisor must kill the overrunning command".to_owned());
    }
    if started.elapsed() >= Duration::from_secs(10) {
        return Err("the supervisor must end the command by its own bound".to_owned());
    }
    Ok(())
}

/// A background descendant is killed with the supervisor's group.
///
/// The command writes its background child's pid and exits at once. The
/// supervisor ends its group after the command finishes, so the descendant
/// cannot keep the inherited lock or a compiler alive.
#[cfg(unix)]
#[test]
fn a_background_descendant_is_killed_after_the_command_completes() -> Result<(), String> {
    let temp = tempfile::tempdir().map_err(|error| error.to_string())?;
    let directory = camino::Utf8Path::from_path(temp.path())
        .ok_or_else(|| "the scratch path is not UTF-8".to_owned())?;
    let pid_file = directory.join("descendant.pid");
    let lock =
        super::super::fixture_lock::FixtureLock::acquire_in(directory, Duration::from_secs(5))?;
    let mut command = Command::new("sh");
    command.args([
        "-c",
        "sleep 30 & echo $! > \"$1\"; exit 0",
        "sh",
        pid_file.as_str(),
    ]);

    let outcome =
        super::super::fixture_command::run_locked(&lock, command, Duration::from_secs(10))?;
    let super::super::fixture_command::FixtureOutcome::Completed(output) = outcome else {
        return Err("the command must complete".to_owned());
    };
    if !output.is_success() {
        return Err(format!("the command must succeed, got {}", output.status));
    }

    let pid = read_text(&pid_file)?.trim().to_owned();
    let started = std::time::Instant::now();
    while started.elapsed() < Duration::from_secs(5) {
        let alive = Command::new("kill")
            .args(["-0", &pid])
            .stderr(std::process::Stdio::null())
            .status()
            .is_ok_and(|status| status.success());
        if !alive {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(25));
    }
    Err(format!(
        "the background descendant {pid} must be killed with the supervisor's group"
    ))
}

/// Writes `contents` to a status file in `directory` and returns its path.
#[cfg(unix)]
fn write_status_file(
    directory: &camino::Utf8Path,
    contents: &str,
) -> Result<camino::Utf8PathBuf, String> {
    let dir = cap_std::fs::Dir::open_ambient_dir(directory, cap_std::ambient_authority())
        .map_err(|error| error.to_string())?;
    dir.write("supervisor.status", contents)
        .map_err(|error| error.to_string())?;
    Ok(directory.join("supervisor.status"))
}

/// Reads a UTF-8 file through the capability API.
#[cfg(unix)]
fn read_text(path: &camino::Utf8Path) -> Result<String, String> {
    let (Some(parent), Some(name)) = (path.parent(), path.file_name()) else {
        return Err(format!("{path} is not a file path"));
    };
    let dir = cap_std::fs::Dir::open_ambient_dir(parent, cap_std::ambient_authority())
        .map_err(|error| error.to_string())?;
    dir.read_to_string(name).map_err(|error| error.to_string())
}

/// The supervisor's recorded status decides the outcome.
#[cfg(unix)]
#[test]
fn the_supervisor_status_decides_the_outcome() -> Result<(), String> {
    use std::os::unix::process::ExitStatusExt;

    let temp = tempfile::tempdir().map_err(|error| error.to_string())?;
    let directory = camino::Utf8Path::from_path(temp.path())
        .ok_or_else(|| "the scratch path is not UTF-8".to_owned())?;
    let deadline = Duration::from_secs(5);
    let elapsed = Duration::from_secs(1);
    let output = || super::super::bounded_command::CommandOutput {
        status: std::process::ExitStatus::from_raw(9),
        stdout: "out".to_owned(),
        stderr: "err".to_owned(),
    };

    let exited = write_status_file(directory, "0\n")?;
    let outcome = super::outcome(Ok(output()), &exited, deadline, elapsed)?;
    let super::super::fixture_command::FixtureOutcome::Completed(completed) = outcome else {
        return Err("a recorded status must complete the command".to_owned());
    };
    if !completed.is_success() || completed.stdout != "out" {
        return Err("the recorded status must be used".to_owned());
    }

    let empty = write_status_file(directory, "")?;
    let timed_out = super::outcome(Ok(output()), &empty, deadline, elapsed)?;
    if !matches!(
        timed_out,
        super::super::fixture_command::FixtureOutcome::TimedOut { .. }
    ) {
        return Err("no recorded status means the command was killed".to_owned());
    }

    let broken = write_status_file(directory, "supervisor-failure")?;
    let failed = super::outcome(Ok(output()), &broken, deadline, elapsed);
    if failed.is_ok() {
        return Err("a broken timer must be reported as an error".to_owned());
    }
    Ok(())
}

/// Shell exit codes map onto wait statuses, including signal deaths.
#[cfg(unix)]
#[test]
fn shell_exit_codes_map_onto_wait_statuses() {
    assert_eq!(super::raw_status(0), 0, "success is a zero wait status");
    assert_eq!(
        super::raw_status(3),
        3 << 8,
        "a normal exit code is shifted"
    );
    assert_eq!(super::raw_status(137), 9, "128 plus 9 is signal 9");
}
