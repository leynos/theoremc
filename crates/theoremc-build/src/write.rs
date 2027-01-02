//! Atomic suite-file replacement under an explicitly supplied output directory.

use std::io::{self, Write};

use camino::Utf8Path;
use cap_std::fs_utf8::{Dir, OpenOptions};

use crate::WriteError;

/// Outcome of writing the generated theorem suite.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WriteOutcome {
    /// The output directory now contains the new suite bytes.
    Written,
    /// The existing suite already contained the requested bytes.
    Unchanged,
}

/// Temporary sibling used so the final rename is atomic within one directory.
const TEMPORARY_SUITE: &str = ".theorem_suite.rs.tmp";

/// Replaces the generated suite atomically when its bytes differ.
///
/// The caller owns the output directory exclusively for the duration of this
/// operation. The reserved temporary name is unlinked before exclusive
/// creation, allowing recovery after interruption. Unlinking never follows
/// symbolic links and refuses directories. New temporary bytes are cleaned up
/// if writing or replacement fails.
///
/// # Errors
///
/// Returns [`WriteError`] when removing a stale entry, creating, writing, or
/// renaming fails.
pub(crate) fn write(out_dir: &Dir, contents: &str) -> Result<WriteOutcome, WriteError> {
    write_with_rename(out_dir, contents, |directory, from, to| {
        directory.rename(from, directory, to)
    })
}

/// The rename seam makes a late filesystem failure deterministic in tests.
fn write_with_rename(
    out_dir: &Dir,
    contents: &str,
    rename: impl FnOnce(&Dir, &str, &Utf8Path) -> io::Result<()>,
) -> Result<WriteOutcome, WriteError> {
    let suite = Utf8Path::new(crate::SUITE_FILE_NAME);
    // An unreadable or truncated previous suite must not prevent recovery.
    if out_dir
        .read(suite)
        .is_ok_and(|bytes| bytes == contents.as_bytes())
    {
        return Ok(WriteOutcome::Unchanged);
    }

    match out_dir.remove_file(TEMPORARY_SUITE) {
        Ok(()) => (),
        Err(source) if source.kind() == io::ErrorKind::NotFound => (),
        Err(source) => return Err(write_error("remove stale temporary suite", source)),
    }

    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    let mut temporary = out_dir
        .open_with(TEMPORARY_SUITE, &options)
        .map_err(|source| write_error("create temporary suite", source))?;
    let write_result = temporary.write_all(contents.as_bytes());
    drop(temporary);
    if let Err(source) = write_result {
        let _cleanup = out_dir.remove_file(TEMPORARY_SUITE);
        return Err(write_error("write temporary suite", source));
    }

    if let Err(source) = rename(out_dir, TEMPORARY_SUITE, suite) {
        let _cleanup = out_dir.remove_file(TEMPORARY_SUITE);
        return Err(write_error("replace suite", source));
    }
    Ok(WriteOutcome::Written)
}

/// Attaches a stable operation label to a filesystem failure.
const fn write_error(operation: &'static str, source: io::Error) -> WriteError {
    WriteError::Io { operation, source }
}

#[cfg(test)]
mod tests {
    //! Tests for atomic replacement and byte-preserving suite writes.

    use std::time::{Duration, SystemTime};

    use cap_std::{ambient_authority, fs_utf8::Dir};
    use filetime::{FileTime, set_file_mtime};
    use rstest::rstest;

    use super::{WriteOutcome, write};
    use crate::{BuildDiagnosticCode, WriteError};

    /// Opens a temporary directory through the same capability used by production.
    fn output_dir() -> (tempfile::TempDir, Dir) {
        let temp = tempfile::tempdir().expect("temporary output directory must be created");
        let dir = Dir::open_ambient_dir(
            camino::Utf8Path::from_path(temp.path()).expect("UTF-8 temporary path"),
            ambient_authority(),
        )
        .expect("temporary output directory must open");
        (temp, dir)
    }

    #[test]
    fn absent_suite_is_written_with_the_requested_bytes() {
        let (_temp, dir) = output_dir();

        assert_eq!(
            dir.entries().expect("initial directory").count(),
            0,
            "output starts empty"
        );
        let outcome = write(&dir, "new suite\n").expect("suite write must succeed");

        assert_eq!(outcome, WriteOutcome::Written, "an absent suite is written");
        assert_eq!(
            dir.read("theorem_suite.rs")
                .expect("suite must be readable"),
            b"new suite\n",
            "the target contains the requested bytes"
        );
        let names: Vec<_> = dir
            .entries()
            .expect("final directory")
            .map(|entry| entry.expect("entry").file_name().expect("UTF-8 name"))
            .collect();
        assert_eq!(
            names,
            ["theorem_suite.rs"],
            "the suite is the only output entry"
        );
    }

    #[test]
    fn identical_suite_is_unchanged_and_keeps_its_modification_time() {
        let (temp, dir) = output_dir();
        dir.write("theorem_suite.rs", b"same\n")
            .expect("fixture suite must be created");
        let timestamp = FileTime::from_system_time(SystemTime::now() - Duration::from_secs(60));
        set_file_mtime(temp.path().join("theorem_suite.rs"), timestamp)
            .expect("fixture timestamp must be set");

        let outcome = write(&dir, "same\n").expect("identical suite write must succeed");

        assert_eq!(
            outcome,
            WriteOutcome::Unchanged,
            "identical bytes are preserved"
        );
        assert_eq!(
            dir.metadata("theorem_suite.rs")
                .expect("suite metadata must be readable")
                .modified()
                .expect("suite timestamp must be readable"),
            cap_std::time::SystemTime::from_std(SystemTime::from(timestamp)),
            "an unchanged suite keeps its modification time"
        );
    }

    #[rstest]
    #[case::different_contents(b"old\n".as_slice(), "new\n")]
    #[case::invalid_utf8(&[0xff, 0x00][..], "new\n")]
    fn changed_or_unreadable_suite_is_replaced(#[case] previous: &[u8], #[case] next: &str) {
        let (_temp, dir) = output_dir();
        dir.write("theorem_suite.rs", previous)
            .expect("fixture suite must be created");

        let outcome = write(&dir, next).expect("changed suite must be replaced");

        assert_eq!(
            outcome,
            WriteOutcome::Written,
            "different bytes are written"
        );
        assert_eq!(
            dir.read("theorem_suite.rs")
                .expect("suite must be readable"),
            next.as_bytes(),
            "the new suite replaces old or invalid UTF-8 bytes"
        );
    }

    #[test]
    fn directory_at_target_returns_suite_write_error_and_cleans_temporary_file() {
        let (_temp, dir) = output_dir();
        dir.create_dir("theorem_suite.rs")
            .expect("target directory fixture must be created");

        let result = write(&dir, "new\n");

        assert!(
            matches!(&result, Err(WriteError::Io { .. })),
            "a directory target must return a write error"
        );
        let error = result.expect_err("directory target must reject atomic rename");
        assert_eq!(
            error.code(),
            BuildDiagnosticCode::SuiteWrite,
            "write failures use the stable suite-write code"
        );
        assert!(
            dir.metadata(".theorem_suite.rs.tmp").is_err(),
            "failed rename removes the temporary sibling"
        );
    }

    #[test]
    fn stale_temporary_sibling_is_recovered() {
        let (_temp, dir) = output_dir();
        dir.write("theorem_suite.rs", b"previous")
            .expect("previous suite");
        dir.write(".theorem_suite.rs.tmp", b"interrupted bytes")
            .expect("stale temporary file");
        assert_eq!(
            write(&dir, "new").expect("retry recovers"),
            WriteOutcome::Written,
            "stale file permits changed retry"
        );
        assert_eq!(
            dir.read("theorem_suite.rs").expect("new suite"),
            b"new",
            "retry installs complete bytes"
        );
        assert!(
            dir.symlink_metadata(".theorem_suite.rs.tmp").is_err(),
            "retry consumes reserved temporary entry"
        );
    }
    #[cfg(unix)]
    #[test]
    fn linked_temporary_sibling_is_unlinked_without_truncating_target() {
        let (_temp, dir) = output_dir();
        dir.write("protected", b"retained").expect("linked target");
        dir.symlink("protected", ".theorem_suite.rs.tmp")
            .expect("temporary link");
        write(&dir, "new").expect("linked stale entry is removed");
        assert_eq!(
            dir.read("protected").expect("protected target"),
            b"retained",
            "temporary cleanup never follows its target"
        );
        assert_eq!(
            dir.read("theorem_suite.rs").expect("new suite"),
            b"new",
            "new suite installed"
        );
    }
    #[test]
    fn temporary_directory_is_preserved_and_refused() {
        let (_temp, dir) = output_dir();
        dir.create_dir(".theorem_suite.rs.tmp")
            .expect("reserved directory");
        assert!(
            write(&dir, "new").is_err(),
            "reserved directory is an explicit failure"
        );
        assert!(
            dir.symlink_metadata(".theorem_suite.rs.tmp")
                .expect("preserved directory")
                .is_dir(),
            "directory is left intact"
        );
    }

    /// Failure after temporary bytes were written preserves the previous suite.
    #[test]
    fn injected_rename_failure_preserves_previous_suite() {
        let (_temp, dir) = output_dir();
        dir.write("theorem_suite.rs", b"previous")
            .expect("previous suite");
        let result = super::write_with_rename(&dir, "new", |root, from, _to| {
            assert_eq!(
                root.read(from).expect("temporary bytes"),
                b"new",
                "the failure happens after temporary write"
            );
            Err(std::io::Error::new(
                std::io::ErrorKind::PermissionDenied,
                "injected rename refusal",
            ))
        });
        assert!(result.is_err(), "rename refusal propagates");
        assert_eq!(
            dir.read("theorem_suite.rs").expect("previous suite"),
            b"previous",
            "failed replacement preserves previous bytes"
        );
        assert!(
            dir.symlink_metadata(".theorem_suite.rs.tmp").is_err(),
            "temporary file is cleaned after rename refusal"
        );
    }
}
