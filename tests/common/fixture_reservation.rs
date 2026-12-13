//! Atomic cross-process reservation of fixture package-name suffixes.
//!
//! ADR-0020 serializes fixture *commands* behind `fixture-cargo.lock`, but a
//! fixture's suffix is allocated in `FixtureCrate::new`, before any command
//! runs and while no lock is held. Two processes can therefore scan the shared
//! target at the same moment, both see a candidate as free, and both take it;
//! they then share build directories and a test can read another fixture's
//! generated suite. Scanning alone cannot close that gap, because the scan and
//! the use are not atomic.
//!
//! A reservation makes the claim itself atomic: `create_dir` fails with
//! `AlreadyExists` for every allocator but one, and the loser simply asks for
//! the next candidate.

use camino::{Utf8Path, Utf8PathBuf};
use cap_std::{ambient_authority, fs_utf8::Dir};

use super::io_context::path_error;

/// Names the reservation root inside a shared target directory.
const RESERVATIONS: &str = "fixture-reservations";

/// The marker directories every allocated fixture suffix owns.
///
/// Markers are directories rather than files because `create_dir` fails with
/// `AlreadyExists` instead of silently succeeding, which is what makes a claim
/// atomic across processes. The marker stands for the build directories the
/// suffix will produce, so a directory matches their shape. `cargo clean`
/// removes markers with the rest of the target.
pub(super) struct Reservations {
    /// The shared target the markers live in, used in error context.
    target_dir: Utf8PathBuf,
    /// Capability-scoped handle to the marker root.
    root: Dir,
}

impl Reservations {
    /// Opens (creating if needed) the marker root inside `target_dir`.
    ///
    /// # Errors
    ///
    /// Returns an error when the root cannot be created or opened.
    pub(super) fn open_or_create(target_dir: &Utf8Path) -> Result<Self, String> {
        let root_path = target_dir.join(RESERVATIONS);
        Dir::create_ambient_dir_all(&root_path, ambient_authority())
            .map_err(|error| path_error("creating", &root_path, &error))?;
        let root = Dir::open_ambient_dir(&root_path, ambient_authority())
            .map_err(|error| path_error("opening", &root_path, &error))?;
        Ok(Self {
            target_dir: target_dir.to_path_buf(),
            root,
        })
    }

    /// Claims `suffix` for the fixture, or reports that another holder has it.
    ///
    /// The stale-build scan runs first so a name left by an earlier process is
    /// skipped without leaving a marker, and the marker then settles any race
    /// between allocators that both scanned before either had written anything.
    ///
    /// # Errors
    ///
    /// Returns an error when the scan fails, or when a marker cannot be created
    /// for any reason other than already existing.
    pub(super) fn claim(&self, suffix: &str) -> Result<bool, String> {
        if super::fixture_isolation::suffix_is_taken(&self.target_dir, suffix)? {
            return Ok(false);
        }
        let marker = format!("fx_{suffix}");
        match self.root.create_dir(&marker) {
            Ok(()) => Ok(true),
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => Ok(false),
            Err(error) => Err(path_error(
                "reserving",
                &self.target_dir.join(RESERVATIONS).join(&marker),
                &error,
            )),
        }
    }
}

#[cfg(test)]
#[path = "fixture_reservation_tests.rs"]
mod tests;
