//! Reading and creating the files a fixture build redirects its streams to.
//!
//! The streams go to files rather than pipes so a build that blocks cannot
//! fill a pipe nobody drains, and so the log survives the wait for a failed
//! readiness check. Every operation routes its error through the shared
//! operation-and-path formatter, and a log that cannot be read is recorded
//! rather than presented as an empty one.

use camino::Utf8Path;
use cap_std::{ambient_authority, fs_utf8::Dir};

use super::io_context::path_error;

/// Reads one build log, recording the failure instead of hiding it.
pub(super) fn read_log_or_record(path: &Utf8Path, unreadable: &mut Vec<String>) -> Vec<u8> {
    read_log(path).unwrap_or_else(|error| {
        unreadable.push(error);
        Vec::new()
    })
}

/// Opens the directory holding `path` and returns it with the file name.
///
/// Log operations differ only in whether they create or read that file, so the
/// path splitting and directory opening live here once.
///
/// # Errors
///
/// Returns the path and the underlying error when the parent cannot be opened,
/// or the path when it has no parent or no file name.
fn open_log_parent(path: &Utf8Path) -> Result<(Dir, String), String> {
    let parent = path
        .parent()
        .ok_or_else(|| format!("the build log {path} has no parent directory"))?;
    let name = path
        .file_name()
        .ok_or_else(|| format!("the build log {path} has no file name"))?;
    let dir = Dir::open_ambient_dir(parent, ambient_authority())
        .map_err(|error| path_error("opening the build log directory", parent, &error))?;
    Ok((dir, name.to_owned()))
}

/// Reads a build log written by the redirected child streams.
///
/// # Errors
///
/// Returns the operation, the path and the underlying error when the log cannot
/// be read, so a normal completion never reports an empty log as if the build
/// had produced no output.
pub(super) fn read_log(path: &Utf8Path) -> Result<Vec<u8>, String> {
    let (dir, name) = open_log_parent(path)?;
    dir.read(name)
        .map_err(|error| path_error("reading the build log", path, &error))
}

/// Creates the file a build stream is redirected to, or reports the failure.
///
/// # Errors
///
/// Returns the operation, the path and the underlying error when the file
/// cannot be created. The caller converts the handle for `Stdio`, so this
/// module never names `std::fs` directly.
pub(super) fn create_log(path: &Utf8Path) -> Result<cap_std::fs_utf8::File, String> {
    let (dir, name) = open_log_parent(path)?;
    dir.create(name)
        .map_err(|error| path_error("creating the build log", path, &error))
}
