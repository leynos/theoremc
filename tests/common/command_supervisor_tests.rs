//! Tests for the supervisor that outlives a cancelled test.
//!
//! The supervisor is what keeps a fixture command bounded and exclusive after
//! its test process dies, so these tests drive it directly: the bound with no
//! runner watching, a fast command, a background descendant, and the
//! status-file mapping the runner relies on.

#[cfg(target_os = "linux")]
use std::process::Command;

#[cfg(target_os = "linux")]
use std::time::Duration;

#[cfg(target_os = "linux")]
use cap_std::fs::PermissionsExt;

/// The supervisor enforces its bound without any runner watching it, and ends
/// the command's descendants as well as the command.
///
/// This is the cancelled-owner case: the shell supervisor outlives the process
/// that started it and kills the whole process group itself. The command starts
/// a background descendant that records its own pid and then waits on it, so the
/// group is non-empty when the deadline fires. An unsuccessful supervisor exit is
/// not accepted as proof of termination; the recorded descendant must itself be
/// observed to stop.
#[cfg(target_os = "linux")]
#[test]
fn the_supervisor_ends_a_command_that_outlives_its_bound() -> Result<(), String> {
    let temp = tempfile::tempdir().map_err(|error| error.to_string())?;
    let directory = camino::Utf8Path::from_path(temp.path())
        .ok_or_else(|| "the scratch path is not UTF-8".to_owned())?;
    let pid_file = directory.join("descendant.pid");
    let mut command = Command::new("sh");
    command.args([
        "-c",
        "sh -c 'echo $$ > \"$1\"; exec sleep 30' sh \"$1\" & wait",
        "sh",
        pid_file.as_str(),
    ]);
    let status = directory.join("fixture-cargo.status");
    let started = std::time::Instant::now();
    let supervised = super::supervise(&command, Duration::from_millis(200), &status);

    let outcome = super::super::run_within_deadline(supervised, Duration::from_secs(10));

    let output = outcome.map_err(|failure| failure.to_string())?;
    if output.is_success() {
        return Err("the supervisor must kill the overrunning command".to_owned());
    }
    if started.elapsed() >= Duration::from_secs(10) {
        return Err("the supervisor must end the command by its own bound".to_owned());
    }
    let descendant = Descendant::recorded_in(&pid_file)?;
    if !descendant.stops_within(Duration::from_secs(10)) {
        return Err(format!(
            "the descendant {} must be killed with the supervisor's group",
            descendant.0
        ));
    }
    Ok(())
}

/// A process the test started and must see stop.
///
/// Owning the id as a value keeps every probe's argument a `Descendant` rather
/// than a bare string, and holds the `kill -0`/`ps` logic in one place.
#[cfg(target_os = "linux")]
struct Descendant(String);

#[cfg(target_os = "linux")]
impl Descendant {
    /// Reads the id the command wrote to `path`.
    fn recorded_in(path: &camino::Utf8Path) -> Result<Self, String> {
        read_text(path).map(|text| Self(text.trim().to_owned()))
    }

    /// Returns whether the process is still live and not a zombie.
    ///
    /// A killed orphan is reaped by whatever inherits it, which can be a PID 1
    /// that never calls `wait`; such a process has stopped, so it counts as
    /// gone. The probe is the same distinction `bounded_command_tests` makes.
    fn is_alive(&self) -> bool {
        let exists = Command::new("kill")
            .args(["-0", &self.0])
            .stderr(std::process::Stdio::null())
            .status()
            .is_ok_and(|status| status.success());
        let zombie = Command::new("ps")
            .args(["-o", "stat=", "-p", &self.0])
            .stderr(std::process::Stdio::null())
            .output()
            .is_ok_and(|output| {
                String::from_utf8_lossy(&output.stdout)
                    .trim()
                    .starts_with('Z')
            });
        exists && !zombie
    }

    /// Polls until the process has stopped, for at most `budget`.
    ///
    /// The group kill is a signal, so a single immediate probe can still see the
    /// descendant alive even when the kill worked.
    fn stops_within(&self, budget: Duration) -> bool {
        let started = std::time::Instant::now();
        while started.elapsed() < budget {
            if !self.is_alive() {
                return true;
            }
            std::thread::sleep(Duration::from_millis(25));
        }
        !self.is_alive()
    }
}

/// A background descendant is killed with the supervisor's group.
///
/// The command writes its background child's pid and exits at once. The
/// supervisor ends its group after the command finishes, so the descendant
/// cannot keep the inherited lock or a compiler alive.
#[cfg(target_os = "linux")]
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

    let descendant = Descendant::recorded_in(&pid_file)?;
    if descendant.stops_within(Duration::from_secs(5)) {
        Ok(())
    } else {
        Err(format!(
            "the background descendant {} must be killed with the supervisor's group",
            descendant.0
        ))
    }
}

/// Writes `contents` to a status file in `directory` and returns its path.
#[cfg(target_os = "linux")]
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
#[cfg(target_os = "linux")]
fn read_text(path: &camino::Utf8Path) -> Result<String, String> {
    let (Some(parent), Some(name)) = (path.parent(), path.file_name()) else {
        return Err(format!("{path} is not a file path"));
    };
    let dir = cap_std::fs::Dir::open_ambient_dir(parent, cap_std::ambient_authority())
        .map_err(|error| error.to_string())?;
    dir.read_to_string(name).map_err(|error| error.to_string())
}

/// The supervisor's recorded status decides the outcome.
#[cfg(target_os = "linux")]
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

    let exited = write_status_file(directory, "0 100\n")?;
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

    let missing_time = write_status_file(directory, "0\n")?;
    let untimed = super::outcome(Ok(output()), &missing_time, deadline, elapsed);
    if untimed.is_ok() {
        return Err(
            "a completed status without a timestamp must be a supervisor failure".to_owned(),
        );
    }

    let broken = write_status_file(directory, "supervisor-failure")?;
    let broken_timer = super::outcome(Ok(output()), &broken, deadline, elapsed);
    if broken_timer.is_ok() {
        return Err("a broken timer must be reported as an error".to_owned());
    }
    Ok(())
}

/// Shell exit codes map onto wait statuses, including signal deaths.
#[cfg(target_os = "linux")]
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

/// Runs `command` under the fixture entry point on a scratch lock.
///
/// Returns the outcome and how long the run took, so a test can check both the
/// classification and that the supervisor ended near its bound.
#[cfg(target_os = "linux")]
fn run_command(
    command: Command,
    deadline: Duration,
) -> Result<(super::super::fixture_command::FixtureOutcome, Duration), String> {
    let temp = tempfile::tempdir().map_err(|error| error.to_string())?;
    let directory = camino::Utf8Path::from_path(temp.path())
        .ok_or_else(|| "the scratch path is not UTF-8".to_owned())?;
    let lock =
        super::super::fixture_lock::FixtureLock::acquire_in(directory, Duration::from_secs(5))?;
    let started = std::time::Instant::now();
    let outcome = super::super::fixture_command::run_locked(&lock, command, deadline)?;
    Ok((outcome, started.elapsed()))
}

/// Runs `script` through the entry point on a scratch lock.
#[cfg(target_os = "linux")]
fn run_script(
    script: &str,
    deadline: Duration,
) -> Result<(super::super::fixture_command::FixtureOutcome, Duration), String> {
    let mut command = Command::new("sh");
    command.args(["-c", script]);
    run_command(command, deadline)
}

/// Writes an executable stub named `name` in `<directory>/bin`.
#[cfg(target_os = "linux")]
fn write_stub(directory: &camino::Utf8Path, name: &str, body: &str) -> Result<(), String> {
    let dir = cap_std::fs::Dir::open_ambient_dir(directory, cap_std::ambient_authority())
        .map_err(|error| error.to_string())?;
    dir.create_dir("bin").map_err(|error| error.to_string())?;
    dir.write(format!("bin/{name}"), body)
        .map_err(|error| error.to_string())?;
    let bin =
        cap_std::fs::Dir::open_ambient_dir(directory.join("bin"), cap_std::ambient_authority())
            .map_err(|error| error.to_string())?;
    bin.set_permissions(name, cap_std::fs::Permissions::from_mode(0o755))
        .map_err(|error| error.to_string())
}

/// A command that finishes before the deadline is completed.
#[cfg(target_os = "linux")]
#[test]
fn a_command_that_finishes_before_the_deadline_completes() -> Result<(), String> {
    let (outcome, _elapsed) = run_script("sleep 1", Duration::from_secs(3))?;

    let super::super::fixture_command::FixtureOutcome::Completed(output) = outcome else {
        return Err("a command inside its deadline must complete".to_owned());
    };
    if !output.is_success() {
        return Err(format!("the command must succeed, got {}", output.status));
    }
    Ok(())
}

/// A command that runs past the deadline is killed by the supervisor.
#[cfg(target_os = "linux")]
#[test]
fn a_command_that_runs_past_the_deadline_times_out() -> Result<(), String> {
    let (outcome, elapsed) = run_script("exec sleep 30", Duration::from_secs(1))?;

    if !matches!(
        outcome,
        super::super::fixture_command::FixtureOutcome::TimedOut { .. }
    ) {
        return Err("a command past its deadline must be killed".to_owned());
    }
    if elapsed >= Duration::from_secs(10) {
        return Err("the supervisor must end the command near its bound".to_owned());
    }
    Ok(())
}

/// A delayed check cannot turn an overrun into a completion.
///
/// A three-second `sleep` stub replaces the supervisor's one-second step, so the
/// command finishes while the supervisor is sleeping past the deadline. This is
/// also the behavioural guard for when the supervisor samples its clock: the
/// recorded completion time is compared with a sample taken *before* the command
/// started, so a completion after the deadline is an overrun. A sample taken at
/// or after completion would make the difference zero and report success.
#[cfg(target_os = "linux")]
#[test]
fn a_delayed_check_still_reports_an_overrun() -> Result<(), String> {
    let temp = tempfile::tempdir().map_err(|error| error.to_string())?;
    let directory = camino::Utf8Path::from_path(temp.path())
        .ok_or_else(|| "the scratch path is not UTF-8".to_owned())?;
    write_stub(directory, "sleep", "#!/bin/sh\nexec /bin/sleep 3\n")?;
    let path = format!("{}:/usr/bin:/bin", directory.join("bin"));
    let mut command = Command::new("sh");
    command.args(["-c", "/bin/sleep 2"]).env("PATH", path);

    let (outcome, elapsed) = run_command(command, Duration::from_secs(1))?;

    if !matches!(
        outcome,
        super::super::fixture_command::FixtureOutcome::TimedOut { .. }
    ) {
        return Err("a completion after the deadline must be reported as an overrun".to_owned());
    }
    if elapsed >= Duration::from_secs(15) {
        return Err("the supervisor must end the command near its bound".to_owned());
    }
    Ok(())
}
