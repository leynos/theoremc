//! Regression tests for the cross-process fixture lock.
//!
//! The lock exists because `nextest` runs every test in its own process, so an
//! in-process mutex serializes nothing. These tests therefore assert the
//! property that matters across processes: a second holder cannot take the lock
//! while the first holds it, and the second holder's failure names the lock and
//! how long it waited.
//!
//! Every test takes its scratch directory from the fallible [`lock_directory`]
//! fixture, so a host that cannot create one reports that and skips the test
//! rather than panicking inside setup.

use std::time::Duration;

use camino::Utf8Path;
use cap_std::{ambient_authority, fs_utf8::Dir};
use rstest::{fixture, rstest};

use super::{FixtureLock, LOCK_FILE_NAME};

/// A scratch directory that holds one test's lock file.
struct LockDirectory {
    /// Kept alive so the directory outlives the test's lock handles.
    _temp: tempfile::TempDir,
    /// The directory path, for the lock API and its diagnostics.
    path: camino::Utf8PathBuf,
}

/// Creates a scratch directory to hold a lock file.
#[fixture]
fn lock_directory() -> Result<LockDirectory, String> {
    let temp = tempfile::tempdir().map_err(|error| error.to_string())?;
    let path = camino::Utf8PathBuf::from_path_buf(temp.path().to_path_buf())
        .map_err(|path| format!("the scratch directory {} is not UTF-8", path.display()))?;
    Ok(LockDirectory { _temp: temp, path })
}

/// A second handle cannot take a lock the first still holds.
///
/// This is the guarantee the whole change rests on: two fixture processes must
/// not run their Cargo commands at once.
#[rstest]
fn a_second_handle_cannot_take_a_held_lock(
    lock_directory: Result<LockDirectory, String>,
) -> Result<(), String> {
    let directory = lock_directory?;
    let _held = FixtureLock::acquire_in(&directory.path, Duration::from_secs(5))?;

    let second = FixtureLock::acquire_in(&directory.path, Duration::from_millis(150));

    let error = second.err().ok_or("a held lock must not be taken twice")?;
    if !error.contains(LOCK_FILE_NAME) {
        return Err(format!("the timeout must name the lock file, got: {error}"));
    }
    Ok(())
}

/// A timed-out acquisition reports how long it waited, so an operator can tell
/// a busy lock from a broken one.
#[rstest]
fn the_timeout_error_reports_how_long_it_waited(
    lock_directory: Result<LockDirectory, String>,
) -> Result<(), String> {
    let directory = lock_directory?;
    let _held = FixtureLock::acquire_in(&directory.path, Duration::from_secs(5))?;

    let started = std::time::Instant::now();
    let error = FixtureLock::acquire_in(&directory.path, Duration::from_millis(120))
        .err()
        .ok_or("a held lock must time out")?;
    let waited = started.elapsed();

    if waited < Duration::from_millis(120) {
        return Err(format!(
            "the wait must last at least the requested bound, waited {waited:?}"
        ));
    }
    if !error.contains("timed out after") {
        return Err(format!(
            "the error must report the elapsed wait, got: {error}"
        ));
    }
    Ok(())
}

/// Dropping the guard releases the lock, so the next fixture command can run.
#[rstest]
fn dropping_the_guard_releases_the_lock(
    lock_directory: Result<LockDirectory, String>,
) -> Result<(), String> {
    let directory = lock_directory?;
    let held = FixtureLock::acquire_in(&directory.path, Duration::from_secs(5))?;
    drop(held);

    FixtureLock::acquire_in(&directory.path, Duration::from_millis(500))
        .map(|_lock| ())
        .map_err(|error| format!("a dropped guard must free the lock, got: {error}"))
}

/// The lock file is created inside the directory whose contents the fixture
/// commands race over, rather than in an unrelated location.
#[rstest]
fn the_lock_is_created_inside_the_given_directory(
    lock_directory: Result<LockDirectory, String>,
) -> Result<(), String> {
    let directory = lock_directory?;
    let lock = FixtureLock::acquire_in(&directory.path, Duration::from_secs(5))?;

    let expected = directory.path.join(LOCK_FILE_NAME);
    if lock.path() != expected {
        return Err(format!(
            "the lock must live in {}, got {}",
            expected,
            lock.path()
        ));
    }
    let dir = Dir::open_ambient_dir(&directory.path, ambient_authority())
        .map_err(|error| error.to_string())?;
    if dir.symlink_metadata(LOCK_FILE_NAME).is_err() {
        return Err("the lock file must exist on disk".to_owned());
    }
    Ok(())
}

/// A missing target directory is an error, not a lock silently taken
/// somewhere else.
#[rstest]
fn a_directory_that_cannot_be_opened_is_an_error_not_a_silent_success(
    lock_directory: Result<LockDirectory, String>,
) -> Result<(), String> {
    let directory = lock_directory?;
    let missing = directory.path.join("absent");

    let outcome = FixtureLock::acquire_in(&missing, Duration::from_millis(50));

    if outcome.is_ok() {
        return Err("a missing target directory must be reported".to_owned());
    }
    Ok(())
}

/// Two handles opened in one process conflict, which is what makes the guarantee
/// hold when each test is a separate process rather than a separate thread.
#[rstest]
fn two_handles_in_one_process_still_conflict(
    lock_directory: Result<LockDirectory, String>,
) -> Result<(), String> {
    let directory = lock_directory?;
    let first = FixtureLock::acquire_in(&directory.path, Duration::from_secs(5))?;

    let second = FixtureLock::acquire_in(&directory.path, Duration::from_millis(100));

    if second.is_ok() {
        return Err("the lock belongs to the file description, not the process".to_owned());
    }
    drop(first);
    FixtureLock::acquire_in(&directory.path, Duration::from_millis(500))
        .map(|_lock| ())
        .map_err(|error| format!("the lock must be free again once both handles are gone: {error}"))
}

/// A path that is a file rather than a directory cannot hold a lock file.
#[rstest]
fn a_lock_directory_that_is_a_file_is_reported(
    lock_directory: Result<LockDirectory, String>,
) -> Result<(), String> {
    let directory = lock_directory?;
    let path: &Utf8Path = &directory.path;
    let dir =
        Dir::open_ambient_dir(path, ambient_authority()).map_err(|error| error.to_string())?;
    dir.write("not-a-directory", "contents")
        .map_err(|error| error.to_string())?;

    let outcome = FixtureLock::acquire_in(&path.join("not-a-directory"), Duration::from_millis(50));

    if outcome.is_ok() {
        return Err("a file is not a lock directory".to_owned());
    }
    Ok(())
}
