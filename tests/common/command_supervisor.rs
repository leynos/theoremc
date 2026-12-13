//! The POSIX supervisor that runs one fixture command past its test's lifetime.
//!
//! A fixture command leads its own process group, so a signal the test runner
//! sends to the *test's* group does not reach it. The supervisor started here
//! outlives the test: it polls a status file in one-second steps and, once the
//! command's deadline passes, kills the whole process group. It always ends by
//! that group kill, which also removes background descendants left by a command
//! that finished, so nothing the command started can keep the inherited lock.
//!
//! The supervisor inherits the fixture lock descriptor, so the lock stays held
//! until the supervisor and every descendant are gone; a later run blocks
//! instead of starting beside a survivor.
//!
//! The runner reads the command's own exit code from the status file, because
//! the supervisor always exits by signal.

#[cfg(target_os = "linux")]
use std::process::Command;

#[cfg(target_os = "linux")]
use std::time::Duration;

#[cfg(target_os = "linux")]
use camino::{Utf8Path, Utf8PathBuf};

#[cfg(target_os = "linux")]
use super::bounded_command::{CommandFailure, CommandOutput};

#[cfg(target_os = "linux")]
use super::fixture_command::FixtureOutcome;

/// How long beyond the command's own deadline the outer runner waits.
///
/// The supervisor ends the command at the deadline itself; this margin covers
/// the one-second polling step and lets the runner's own bound act only as a
/// backstop for a hung supervisor.
#[cfg(target_os = "linux")]
pub(super) const MARGIN: Duration = Duration::from_secs(30);

/// The name of the supervisor's status file, beside the lock file.
#[cfg(target_os = "linux")]
const STATUS_FILE_NAME: &str = "fixture-cargo.status";

/// The status the supervisor writes when its timer cannot run.
#[cfg(target_os = "linux")]
const SUPERVISOR_FAILURE: &str = "supervisor-failure";

/// A POSIX shell supervisor that enforces the deadline if this process dies.
///
/// The command runs in a subshell that writes its exit status to `status`, and
/// this shell samples `/proc/uptime` (monotonic, hundredths of a second) before
/// starting the command and then polls the status file in one-second steps,
/// comparing the elapsed time against the deadline, so a slow scheduler delays
/// a check but never extends the counted budget. It always ends by killing the
/// whole process group (`kill -KILL 0`): after a command that finished, that
/// removes any background descendant still holding the inherited lock, and
/// after an overrun it ends the command itself. The runner places the supervisor
/// at the head of its own group and reads the status file to recover the
/// command's own exit code. Whole seconds are used because POSIX `sleep` need
/// not support fractions, so the bound is the deadline rounded up to a whole
/// second plus at most one check step. A timer that cannot run writes a marker
/// and kills the group, which the runner reports as a supervisor failure
/// instead of an early kill.
#[cfg(target_os = "linux")]
const SUPERVISOR_SCRIPT: &str = concat!(
    "deadline=\"$1\"; status=\"$2\"; shift 2\n",
    "clock() {\n",
    "    read -r up rest < /proc/uptime || return 1\n",
    "    case \"$up\" in ''|*[!0-9.]*) return 1 ;; esac\n",
    "    value=$(awk -v u=\"$up\" 'BEGIN { printf \"%d\", u * 100 }') || return 1\n",
    "    case \"$value\" in ''|*[!0-9]*) return 1 ;; esac\n",
    "    printf '%s' \"$value\"\n",
    "}\n",
    "if ! : > \"$status\"; then exit 1; fi\n",
    "if ! started=$(clock); then\n",
    "    printf '%s' supervisor-failure > \"$status\"\n",
    "    kill -KILL 0\n",
    "fi\n",
    "( \"$@\"; code=$?\n",
    "  if finished=$(clock); then\n",
    "      printf '%s %s' \"$code\" \"$finished\" > \"$status\"\n",
    "  else\n",
    "      printf '%s' supervisor-failure > \"$status\"\n",
    "  fi ) &\n",
    "budget=$((deadline * 100))\n",
    "while [ ! -s \"$status\" ]; do\n",
    "    if ! now=$(clock); then\n",
    "        printf '%s' supervisor-failure > \"$status\"\n",
    "        kill -KILL 0\n",
    "    fi\n",
    "    if [ \"$((now - started))\" -ge \"$budget\" ]; then\n",
    "        kill -KILL 0\n",
    "    fi\n",
    "    if ! sleep 1; then\n",
    "        printf '%s' supervisor-failure > \"$status\"\n",
    "        kill -KILL 0\n",
    "    fi\n",
    "done\n",
    "read -r code finished rest < \"$status\"\n",
    "if [ -n \"$finished\" ] && [ \"$((finished - started))\" -gt \"$budget\" ]; then\n",
    "    printf '%s' overrun > \"$status\"\n",
    "fi\n",
    "kill -KILL 0\n",
);

/// Returns the status-file path that belongs to the lock at `lock_path`.
#[cfg(target_os = "linux")]
pub(super) fn status_path(lock_path: &Utf8Path) -> Utf8PathBuf {
    lock_path.with_file_name(STATUS_FILE_NAME)
}

/// Wraps `command` in the POSIX supervisor.
#[cfg(target_os = "linux")]
pub(super) fn supervise(command: &Command, deadline: Duration, status: &Utf8Path) -> Command {
    let mut wrapped = Command::new("sh");
    wrapped
        .arg("-c")
        .arg(SUPERVISOR_SCRIPT)
        .arg("sh")
        .arg(whole_seconds(deadline))
        .arg(status)
        .arg(command.get_program())
        .args(command.get_args());
    for (key, variable) in command.get_envs() {
        match variable {
            Some(setting) => {
                wrapped.env(key, setting);
            }
            None => {
                wrapped.env_remove(key);
            }
        }
    }
    if let Some(directory) = command.get_current_dir() {
        wrapped.current_dir(directory);
    }
    wrapped
}

/// Rounds `deadline` up to whole seconds, which POSIX `sleep` must support.
#[cfg(target_os = "linux")]
fn whole_seconds(deadline: Duration) -> String {
    let rounded = deadline
        .as_secs()
        .saturating_add(u64::from(deadline.subsec_nanos() > 0));
    rounded.to_string()
}

/// Turns the supervisor's exit and the recorded status into a fixture outcome.
///
/// The supervisor always dies by its own group kill, so its exit status says
/// nothing about the command. The status file does: a recorded code means the
/// command finished, and no status means it was still running when the deadline
/// passed or when an outer bound killed the supervisor.
///
/// # Errors
///
/// Returns an error when the command could not be started, and when the
/// supervisor reported that its timer could not run.
#[cfg(target_os = "linux")]
pub(super) fn outcome(
    result: Result<CommandOutput, CommandFailure>,
    status: &Utf8Path,
    deadline: Duration,
    elapsed: Duration,
) -> Result<FixtureOutcome, String> {
    use std::os::unix::process::ExitStatusExt;

    let recorded = read_status(status);
    clear_status(status);
    match result {
        Ok(output) => match recorded {
            Some(CommandStatus::SupervisorFailed) => Err(concat!(
                "the fixture supervisor could not run its one-second timer; ",
                "no deadline was enforced",
            )
            .to_owned()),
            Some(CommandStatus::Exited(code)) => Ok(FixtureOutcome::Completed(CommandOutput {
                status: std::process::ExitStatus::from_raw(raw_status(code)),
                stdout: output.stdout,
                stderr: output.stderr,
            })),
            Some(CommandStatus::Overrun) | None => Ok(FixtureOutcome::TimedOut {
                deadline,
                elapsed,
                output: format!("stdout:\n{}\nstderr:\n{}", output.stdout, output.stderr),
            }),
        },
        Err(CommandFailure::Timeout { output, .. }) => Ok(FixtureOutcome::TimedOut {
            deadline,
            elapsed,
            output,
        }),
        Err(failure @ CommandFailure::Spawn(_)) => Err(failure.to_string()),
    }
}

/// What the supervisor recorded for the command.
#[cfg(target_os = "linux")]
#[derive(Clone, Copy)]
enum CommandStatus {
    /// The command finished with this exit code.
    Exited(i32),
    /// The command finished, but after its deadline.
    Overrun,
    /// The supervisor's timer could not run, so no deadline was enforced.
    SupervisorFailed,
}

/// Reads the status the supervisor recorded, if it recorded one.
#[cfg(target_os = "linux")]
fn read_status(path: &Utf8Path) -> Option<CommandStatus> {
    let (Some(parent), Some(name)) = (path.parent(), path.file_name()) else {
        return None;
    };
    let directory =
        cap_std::fs::Dir::open_ambient_dir(parent, cap_std::ambient_authority()).ok()?;
    let contents = directory.read_to_string(name).ok()?;
    let mut fields = contents.split_whitespace();
    match fields.next()? {
        "overrun" => Some(CommandStatus::Overrun),
        SUPERVISOR_FAILURE => Some(CommandStatus::SupervisorFailed),
        token => match (token.parse(), fields.next()) {
            (Ok(exited), Some(_finished)) => Some(CommandStatus::Exited(exited)),
            _ => Some(CommandStatus::SupervisorFailed),
        },
    }
}

/// Removes a status file the supervisor could not remove itself.
#[cfg(target_os = "linux")]
fn clear_status(path: &Utf8Path) {
    let (Some(parent), Some(name)) = (path.parent(), path.file_name()) else {
        return;
    };
    if let Ok(directory) = cap_std::fs::Dir::open_ambient_dir(parent, cap_std::ambient_authority())
    {
        let _removed = directory.remove_file(name);
    }
}

/// Encodes a shell exit code as the wait status `ExitStatus::from_raw` expects.
///
/// A shell reports a signal death as 128 plus the signal number.
#[cfg(target_os = "linux")]
pub(super) const fn raw_status(code: i32) -> i32 {
    if code > 128 {
        (code - 128) & 0x7f
    } else {
        (code & 0xff) << 8
    }
}

#[cfg(test)]
#[path = "command_supervisor_tests.rs"]
mod tests;
