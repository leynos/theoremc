//! Deterministic tests for the three fixture failure shapes.

use camino::Utf8Path;
use cap_std::{ambient_authority, fs_utf8::Dir};

use super::{FixtureIdentity, build_log, generated_suite_contents, spawn_redirected};

/// Describes a fixture rooted in `root` that builds into `target`, so the tests
/// can point the helpers at a scratch directory tree. These tests never reach a
/// real Cargo build, so the target doubles as the Cargo home.
fn identity(package_name: &str, root: &Utf8Path, target: &Utf8Path) -> FixtureIdentity {
    FixtureIdentity::new(package_name, root, target, target)
}

/// Returns the temporary directory's path as UTF-8, for joining fixture paths.
fn utf8_path(temp: &tempfile::TempDir) -> camino::Utf8PathBuf {
    Utf8Path::from_path(temp.path())
        .expect("a temporary directory path should be UTF-8")
        .to_path_buf()
}

/// A lookup with no build directory names the full path and the package.
#[test]
fn an_absent_build_directory_names_its_full_path() {
    let scratch = tempfile::tempdir().expect("create a scratch directory");
    let base = utf8_path(&scratch);
    let fixture = identity("fx_ab_1_0001", &base, &base);

    let error = generated_suite_contents(&fixture)
        .expect_err("a target with no build directory cannot yield a suite");

    let expected = base.join("debug/build");
    assert!(
        error.contains(&expected.to_string()),
        "the error must name the full build directory {expected}: {error}",
    );
    assert!(
        error.contains("fx_ab_1_0001"),
        "the error must name the fixture package: {error}",
    );
}

/// A build root with no suite names the package, target and every candidate.
#[test]
fn a_build_root_without_a_suite_names_the_package_target_and_candidates() {
    let scratch = tempfile::tempdir().expect("create a scratch directory");
    let base = utf8_path(&scratch);
    let dir =
        Dir::open_ambient_dir(&base, ambient_authority()).expect("open the scratch directory");
    dir.create_dir_all("debug/build/fx_ab_1_0001-0123abcd/out")
        .expect("create an empty build output directory");
    dir.create_dir_all("debug/build/fx_ab_1_0001/4567cdef/out")
        .expect("create an empty nested build output directory");
    let fixture = identity("fx_ab_1_0001", &base, &base);

    let error = generated_suite_contents(&fixture)
        .expect_err("build directories without a suite must be reported");

    for fragment in [
        "fx_ab_1_0001",
        "fx_ab_1_0001-0123abcd",
        "fx_ab_1_0001/4567cdef",
        base.as_str(),
    ] {
        assert!(
            error.contains(fragment),
            "the error must name {fragment}: {error}",
        );
    }
}

/// A successful build's log must carry what the redirected streams wrote.
///
/// The streams go to files, so `wait_with_output` would return nothing. This
/// pins that regression: a stubbed child writes both streams, and the returned
/// log must contain both.
#[cfg(unix)]
/// A successful build's log carries both redirected streams.
#[test]
fn a_completed_build_returns_the_output_it_redirected_to_files() {
    let scratch = tempfile::tempdir().expect("create a scratch directory");
    let base = utf8_path(&scratch);
    let fixture = identity("fx_ab_1_0001", &base, &base);
    let mut command = std::process::Command::new("sh");
    command.args(["-c", "printf 'out-text'; printf 'err-text' >&2"]);

    let log = spawn_redirected(&fixture, command)
        .expect("the stub command should start")
        .wait()
        .expect("the stub command should succeed and both logs should be readable");

    assert!(
        log.as_str().contains("out-text"),
        "the log must carry the redirected stdout, got:\n{}",
        log.as_str(),
    );
    assert!(
        log.as_str().contains("err-text"),
        "the log must carry the redirected stderr, got:\n{}",
        log.as_str(),
    );
}

/// A build that cannot start names the command and the missing directory.
#[test]
fn a_build_that_cannot_start_names_the_command_and_the_missing_directory() {
    let scratch = tempfile::tempdir().expect("create a scratch directory");
    let base = utf8_path(&scratch);
    let absent_root = base.join("fixture-root-that-does-not-exist");
    let fixture = identity("fx_ab_1_0001", &absent_root, &base);

    let error = match build_log(&fixture) {
        Ok(log) => panic!(
            "a build in a missing root must fail, got log:\n{}",
            log.as_str()
        ),
        Err(error) => error,
    };

    assert!(
        error.contains(&absent_root.to_string()),
        "the error must name the working directory: {error}",
    );
    assert!(
        error.contains("running `cargo build -vv --color never --frozen`"),
        "the error must name the command: {error}",
    );
    assert!(
        error.contains("fx_ab_1_0001"),
        "the error must name the fixture package: {error}",
    );
}

/// A log that cannot be created names the fixture it belongs to.
///
/// The redirection happens before Cargo starts, so a missing target directory
/// fails here rather than in the child. Without the identity, the error names
/// only a path the caller may not recognize.
#[test]
fn an_uncreatable_build_log_names_the_fixture() {
    let scratch = tempfile::tempdir().expect("create a scratch directory");
    let base = utf8_path(&scratch);
    let absent_target = base.join("target-that-does-not-exist");
    let fixture = identity("fx_ab_1_0001", &base, &absent_target);
    let command = std::process::Command::new("cargo");

    let Err(error) = spawn_redirected(&fixture, command) else {
        panic!("a log under an absent target cannot be created");
    };

    assert!(
        error.contains("fx_ab_1_0001"),
        "the error must name the fixture package: {error}",
    );
    assert!(
        error.contains(&absent_target.to_string()),
        "the error must name the target it tried: {error}",
    );
}

/// The lock-wait predicate reports an unreadable stderr log, not `false`.
///
/// The predicate reads the child's redirected stderr, so a removed log must
/// fail the observation rather than look like a build that simply had not
/// contended for the lock.
#[cfg(unix)]
#[test]
fn an_unreadable_stderr_makes_the_lock_predicate_fail() {
    let scratch = tempfile::tempdir().expect("create a scratch directory");
    let base = utf8_path(&scratch);
    let fixture = identity("fx_ab_1_0001", &base, &base);
    let mut command = std::process::Command::new("sh");
    command.args(["-c", "printf 'building'"]);

    let build = spawn_redirected(&fixture, command).expect("the stub command should start");
    let dir = Dir::open_ambient_dir(&base, ambient_authority()).expect("open the scratch target");
    dir.remove_file("fx_ab_1_0001-build-stderr.log")
        .expect("remove the redirected stderr log");

    let error = build
        .is_waiting_for_build_lock()
        .expect_err("an unreadable stderr log must fail the observation");

    assert!(
        error.contains("fx_ab_1_0001-build-stderr.log"),
        "the error must name the log it could not read: {error}",
    );
}

/// Dropping an unwaited build kills and reaps its child.
///
/// A test that returns early must not leave a child holding the shared
/// build-directory lock. The stub writes a marker after a delay longer than the
/// test waits; if the drop had not killed it, the marker would appear.
#[cfg(unix)]
#[test]
fn dropping_an_unwaited_build_kills_its_child() {
    let scratch = tempfile::tempdir().expect("create a scratch directory");
    let base = utf8_path(&scratch);
    let marker = base.join("late-marker");
    let fixture = identity("fx_ab_1_0001", &base, &base);
    let mut command = std::process::Command::new("sh");
    command
        .args(["-c", "sleep 1; printf done > late-marker"])
        .current_dir(&base);

    let build = spawn_redirected(&fixture, command).expect("the stub command should start");
    drop(build);
    std::thread::sleep(std::time::Duration::from_millis(2_000));

    assert!(
        !marker.exists(),
        "the dropped build must not survive to write {marker}",
    );
}

/// A timed-out build's descendants are terminated, not merely Cargo.
///
/// The stub starts a grandchild that records its own pid at once, ignores
/// `SIGTERM` so only `SIGKILL` can stop it, and would write a marker after a
/// delay. The test first waits for the pid file, so the descendant has provably
/// started before the bound elapses; otherwise the marker's absence would be
/// vacuous. After the timeout it asserts the delayed marker never appears.
#[cfg(all(unix, target_os = "linux"))]
#[test]
fn a_timed_out_build_terminates_its_descendants() {
    let scratch = tempfile::tempdir().expect("create a scratch directory");
    let base = utf8_path(&scratch);
    let started = base.join("descendant-pid");
    let marker = base.join("descendant-marker");
    let fixture = identity("fx_ab_1_0001", &base, &base);
    let mut command = std::process::Command::new("sh");
    command
        .args([
            "-c",
            "(trap '' TERM; printf '%d' $$ > descendant-pid; \
             sleep 5; printf done > descendant-marker) & sleep 30",
        ])
        .current_dir(&base);

    let build = spawn_redirected(&fixture, command).expect("the stub command should start");
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
    while !started.exists() {
        assert!(
            std::time::Instant::now() < deadline,
            "the descendant never started, so the test cannot prove it was killed",
        );
        std::thread::sleep(std::time::Duration::from_millis(20));
    }

    let _error = match build.wait_within(std::time::Duration::from_millis(200)) {
        Ok(log) => panic!("the shell outlives the bound, got:\n{}", log.as_str()),
        Err(error) => error,
    };
    // The grandchild would write here five seconds after it started, if it lived.
    std::thread::sleep(std::time::Duration::from_millis(6_000));

    assert!(
        !marker.exists(),
        "a descendant that ignores SIGTERM must still be killed before writing {marker}",
    );
}

/// A completed build whose stdout log has vanished keeps its status, identity
/// and the surviving stderr.
///
/// Removing one redirected file after the spawn leaves the child writing to an
/// unlinked handle, so the build succeeds and only that read fails. The error
/// must report the status, the command, the fixture and the stderr text rather
/// than discarding everything because one stream is missing.
#[cfg(unix)]
#[test]
fn an_unreadable_log_keeps_the_completed_status_and_surviving_stream() {
    let scratch = tempfile::tempdir().expect("create a scratch directory");
    let base = utf8_path(&scratch);
    let fixture = identity("fx_ab_1_0001", &base, &base);
    let mut command = std::process::Command::new("sh");
    command.args(["-c", "printf 'out-text'; printf 'err-text' >&2"]);

    let build = spawn_redirected(&fixture, command).expect("the stub command should start");
    let dir = Dir::open_ambient_dir(&base, ambient_authority()).expect("open the scratch target");
    dir.remove_file("fx_ab_1_0001-build-stdout.log")
        .expect("remove the redirected stdout log");

    let Err(error) = build.wait_within(std::time::Duration::from_secs(60)) else {
        panic!("a removed log cannot be read back");
    };

    assert!(
        error.contains("finished with status"),
        "the error must keep the completed status: {error}",
    );
    assert!(
        error.contains("running `cargo`") || error.contains("`sh"),
        "the error must name the command: {error}",
    );
    assert!(
        error.contains("fx_ab_1_0001"),
        "the error must name the fixture: {error}",
    );
    assert!(
        error.contains("err-text"),
        "the surviving stderr must still be reported: {error}",
    );
    assert!(
        error.contains("unreadable logs"),
        "the error must say which log could not be read: {error}",
    );
}

/// An overrunning build is killed, reaped and reported, not left running.
///
/// The stub sleeps far longer than the bound, so the bounded wait must reach its
/// timeout branch and return the kill-and-report diagnostic naming the deadline
/// and the fixture. A wait that returned early, or that hung instead of
/// failing, would not produce that error.
#[cfg(unix)]
#[test]
fn a_build_that_overruns_its_deadline_is_killed_and_reported() {
    let scratch = tempfile::tempdir().expect("create a scratch directory");
    let base = utf8_path(&scratch);
    let fixture = identity("fx_ab_1_0001", &base, &base);
    let mut command = std::process::Command::new("sh");
    command.args(["-c", "exec sleep 120"]);

    let build = spawn_redirected(&fixture, command).expect("the stub command should start");
    let error = match build.wait_within(std::time::Duration::from_millis(200)) {
        Ok(log) => panic!(
            "an overrunning child must fail the wait, got:\n{}",
            log.as_str()
        ),
        Err(error) => error,
    };

    assert!(
        error.contains("did not finish within"),
        "the error must name the deadline it missed: {error}",
    );
    assert!(
        error.contains("fx_ab_1_0001"),
        "the error must name the fixture: {error}",
    );
}
