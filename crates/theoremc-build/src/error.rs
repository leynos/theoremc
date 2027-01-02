//! Stable preparation and write errors for the reusable build service.

use std::{env, fmt, io};

use camino::Utf8PathBuf;
use thiserror::Error;

/// Errors encountered while inspecting theorem files and preparing a suite.
#[derive(Debug, Error)]
#[non_exhaustive]
pub enum PrepareError {
    /// A filesystem operation failed at a crate-relative path.
    #[error("could not {operation} \"{}\": {source}", path.as_str().escape_debug())]
    #[non_exhaustive]
    Io {
        /// The operation being attempted.
        operation: &'static str,
        /// The path, relative to the crate root.
        path: Utf8PathBuf,
        /// The underlying filesystem error.
        #[source]
        source: io::Error,
    },
    /// The theorem root exists but is not a directory.
    #[error("theorem root \"{}\" is not a directory", path.as_str().escape_debug())]
    #[non_exhaustive]
    TheoremRootNotDirectory {
        /// The crate-relative theorem root path.
        path: Utf8PathBuf,
    },
    /// A symbolic link appeared in the theorem tree.
    #[error("symbolic link \"{}\" is unsupported", path.as_str().escape_debug())]
    #[non_exhaustive]
    SymlinkUnsupported {
        /// The first crate-relative link path encountered.
        path: Utf8PathBuf,
    },
    /// A theorem-tree entry could not be represented as UTF-8.
    #[error("entry in \"{}\" is not valid UTF-8", parent.as_str().escape_debug())]
    #[non_exhaustive]
    NonUtf8Entry {
        /// The parent path whose entry name was not UTF-8.
        parent: Utf8PathBuf,
    },
}

impl PrepareError {
    /// Returns the stable diagnostic category associated with this failure.
    #[must_use]
    pub const fn code(&self) -> BuildDiagnosticCode {
        match self {
            Self::Io { .. } => BuildDiagnosticCode::DiscoveryIo,
            Self::TheoremRootNotDirectory { .. } => BuildDiagnosticCode::TheoremRootNotDirectory,
            Self::SymlinkUnsupported { .. } => BuildDiagnosticCode::SymlinkUnsupported,
            Self::NonUtf8Entry { .. } => BuildDiagnosticCode::NonUtf8Entry,
        }
    }
}

/// Errors encountered while writing a prepared theorem suite.
#[derive(Debug, Error)]
#[non_exhaustive]
pub enum WriteError {
    /// A filesystem operation failed while writing the generated suite.
    #[error("could not {operation} generated theorem suite: {source}")]
    #[non_exhaustive]
    Io {
        /// The operation being attempted.
        operation: &'static str,
        /// The underlying filesystem error.
        #[source]
        source: io::Error,
    },
}

impl WriteError {
    /// Returns the stable diagnostic category associated with this failure.
    #[must_use]
    pub const fn code(&self) -> BuildDiagnosticCode {
        match self {
            Self::Io { .. } => BuildDiagnosticCode::SuiteWrite,
        }
    }
}

/// Stable diagnostic categories emitted by the Cargo build adapter.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum BuildDiagnosticCode {
    /// Cargo did not provide a required environment variable.
    MissingEnvironment,
    /// A required Cargo environment value was not valid UTF-8.
    NonUtf8Environment,
    /// A Cargo-provided directory could not be opened.
    OpenDirectory,
    /// The theorem tree could not be inspected.
    DiscoveryIo,
    /// The theorem root exists but is not a directory.
    TheoremRootNotDirectory,
    /// A symbolic link was found in the theorem tree.
    SymlinkUnsupported,
    /// A directory entry name was not valid UTF-8.
    NonUtf8Entry,
    /// The generated suite could not be written.
    SuiteWrite,
    /// A theorem path could not be expressed as a Cargo directive.
    UnwatchedPath,
}

impl BuildDiagnosticCode {
    /// Returns the stable machine-readable spelling of this diagnostic code.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::MissingEnvironment => "build.missing_environment",
            Self::NonUtf8Environment => "build.non_utf8_environment",
            Self::OpenDirectory => "build.open_directory",
            Self::DiscoveryIo => "build.discovery_io",
            Self::TheoremRootNotDirectory => "build.theorem_root_not_directory",
            Self::SymlinkUnsupported => "build.symlink_unsupported",
            Self::NonUtf8Entry => "build.non_utf8_entry",
            Self::SuiteWrite => "build.suite_write",
            Self::UnwatchedPath => "build.unwatched_path",
        }
    }
}

impl fmt::Display for BuildDiagnosticCode {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

/// Errors from the private Cargo process and filesystem boundary.
#[derive(Debug, Error)]
pub(crate) enum BuildScriptError {
    /// Cargo omitted a required variable or supplied a non-Unicode value.
    #[error("{variable} is unavailable: {source}")]
    Environment {
        /// The Cargo variable that could not be read.
        variable: &'static str,
        /// The failure reported by the injected environment lookup.
        #[source]
        source: env::VarError,
    },
    /// A Cargo-provided project or output directory could not be opened.
    #[error("could not open Cargo directory \"{}\": {source}", path.as_str().escape_debug())]
    OpenDirectory {
        /// The path supplied by Cargo.
        path: Utf8PathBuf,
        /// The underlying filesystem failure.
        #[source]
        source: io::Error,
    },
    /// The theorem tree could not be inspected.
    #[error(transparent)]
    Discovery(#[from] PrepareError),
    /// The generated suite could not be written.
    #[error(transparent)]
    Suite(#[from] WriteError),
}

impl BuildScriptError {
    /// Returns the stable category used when reporting this build failure.
    pub(crate) const fn code(&self) -> BuildDiagnosticCode {
        match self {
            Self::Environment {
                source: env::VarError::NotPresent,
                ..
            } => BuildDiagnosticCode::MissingEnvironment,
            Self::Environment {
                source: env::VarError::NotUnicode(_),
                ..
            } => BuildDiagnosticCode::NonUtf8Environment,
            Self::OpenDirectory { .. } => BuildDiagnosticCode::OpenDirectory,
            Self::Discovery(error) => error.code(),
            Self::Suite(error) => error.code(),
        }
    }
}

#[cfg(test)]
#[path = "error_tests.rs"]
mod tests;
