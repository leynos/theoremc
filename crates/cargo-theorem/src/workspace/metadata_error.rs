//! Failures while loading a workspace through `cargo metadata`.
//!
//! The variants carry small payloads; the only large one, a completed Cargo
//! failure with its stderr excerpt, is boxed.

use camino::Utf8PathBuf;
use serde_json::{Map, Value, json};

use crate::diagnostic::{Diagnostic, DiagnosticCode};

/// A Cargo run that completed with a non-zero exit status.
#[derive(Debug)]
#[non_exhaustive]
pub struct MetadataFailure {
    /// The exit code Cargo reported.
    pub exit_code: i32,
    /// The last four KiB of stderr, as lossy UTF-8.
    pub stderr_excerpt: String,
    /// Whether stderr was truncated before this excerpt was taken.
    pub stderr_truncated: bool,
    /// The explicit manifest, when the caller supplied one.
    pub manifest_path: Option<Utf8PathBuf>,
}

/// Failure while loading a workspace snapshot through `cargo metadata`.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum MetadataError {
    /// An explicit manifest path does not exist or is not a file.
    #[error("manifest path '{manifest_path}' does not identify a Cargo.toml file")]
    ManifestNotFound {
        /// The rejected manifest path.
        manifest_path: Utf8PathBuf,
    },
    /// An explicit manifest path does not end in `Cargo.toml`.
    #[error("manifest path '{manifest_path}' must be named Cargo.toml")]
    ManifestInvalidName {
        /// The rejected manifest path.
        manifest_path: Utf8PathBuf,
    },
    /// An explicit manifest exists but could not be inspected.
    #[error("manifest path '{manifest_path}' could not be inspected: {source}")]
    ManifestUnreadable {
        /// The manifest path that could not be inspected.
        manifest_path: Utf8PathBuf,
        /// The filesystem error that prevented inspection.
        #[source]
        source: std::io::Error,
    },
    /// Cargo completed with a non-zero exit status.
    #[error("cargo metadata failed with exit code {code}", code = .0.exit_code)]
    WorkspaceMetadataFailed(Box<MetadataFailure>),
    /// Cargo could not be started or its process could not be managed.
    #[error("could not run Cargo ('{program}'): {source}")]
    CargoUnavailable {
        /// The program invocation that failed.
        program: String,
        /// The underlying operating-system error.
        #[source]
        source: std::io::Error,
    },
    /// Cargo was started but the child could not be terminated or reaped.
    #[error("could not clean up 'cargo metadata': {source}")]
    CargoCleanupFailed {
        /// The program whose child could not be cleaned up.
        program: String,
        /// The operating-system error that prevented cleanup.
        #[source]
        source: std::io::Error,
    },
    /// Cargo was killed by a signal.
    #[error("cargo metadata was terminated by signal {signal}")]
    CargoTerminated {
        /// The terminating signal number.
        signal: i32,
    },
    /// Cargo exceeded its deadline or left its pipes open past the grace.
    #[error("cargo metadata did not finish within {deadline_ms} ms or left its output pipes open")]
    CargoTimedOut {
        /// The deadline applied to the child, in milliseconds.
        deadline_ms: u64,
    },
    /// Cargo's retained stdout exceeded the configured limit.
    #[error("cargo metadata exceeded the {limit_bytes}-byte stdout limit")]
    CargoOutputLimit {
        /// The stdout limit that was exceeded.
        limit_bytes: u64,
    },
    /// Cargo's metadata document could not be translated.
    #[error("cargo metadata produced an unusable document: {reason}")]
    CargoMetadataInvalid {
        /// Why the document was rejected.
        reason: String,
    },
    /// Cargo is too old to report workspace default members.
    #[error(
        "cargo metadata did not report workspace default members; Cargo 1.71 or later is required"
    )]
    CargoUnsupportedVersion,
}

impl MetadataError {
    /// Build the structured diagnostic for this failure.
    ///
    /// # Examples
    ///
    /// ```
    /// use cargo_theorem::workspace::MetadataError;
    /// use cargo_theorem::diagnostic::{DiagnosticCode, ExitClass};
    ///
    /// let error = MetadataError::CargoUnsupportedVersion;
    /// assert_eq!(error.diagnostic().code, DiagnosticCode::CargoUnsupportedVersion);
    /// assert_eq!(error.diagnostic().code.class(), ExitClass::ExternalToolFailure);
    /// ```
    #[must_use]
    pub fn diagnostic(&self) -> Diagnostic {
        let code = match self {
            Self::ManifestNotFound { .. } => DiagnosticCode::ManifestNotFound,
            Self::ManifestInvalidName { .. } => DiagnosticCode::ManifestInvalidName,
            Self::ManifestUnreadable { .. } => DiagnosticCode::ManifestUnreadable,
            Self::WorkspaceMetadataFailed(_) => DiagnosticCode::WorkspaceMetadataFailed,
            Self::CargoUnavailable { .. } | Self::CargoCleanupFailed { .. } => {
                DiagnosticCode::CargoUnavailable
            }
            Self::CargoTerminated { .. } => DiagnosticCode::CargoTerminated,
            Self::CargoTimedOut { .. } => DiagnosticCode::CargoTimedOut,
            Self::CargoOutputLimit { .. } => DiagnosticCode::CargoOutputLimit,
            Self::CargoMetadataInvalid { .. } => DiagnosticCode::CargoMetadataInvalid,
            Self::CargoUnsupportedVersion => DiagnosticCode::CargoUnsupportedVersion,
        };
        Diagnostic::new(code, self.to_string(), self.arguments())
    }

    /// Return the pinned structured arguments for this failure.
    fn arguments(&self) -> Map<String, Value> {
        let mut arguments = Map::new();
        match self {
            Self::ManifestNotFound { manifest_path }
            | Self::ManifestInvalidName { manifest_path }
            | Self::ManifestUnreadable { manifest_path, .. } => {
                arguments.insert("manifest_path".into(), json!(manifest_path));
            }
            Self::WorkspaceMetadataFailed(failure) => {
                arguments.insert("cargo_exit_code".into(), json!(failure.exit_code));
                arguments.insert("stderr_excerpt".into(), json!(failure.stderr_excerpt));
                arguments.insert("stderr_truncated".into(), json!(failure.stderr_truncated));
                if let Some(manifest_path) = &failure.manifest_path {
                    arguments.insert("manifest_path".into(), json!(manifest_path));
                }
            }
            Self::CargoTimedOut { deadline_ms } => {
                arguments.insert("deadline_ms".into(), json!(deadline_ms));
            }
            Self::CargoOutputLimit { limit_bytes } => {
                arguments.insert("limit_bytes".into(), json!(limit_bytes));
            }
            Self::CargoUnavailable { program, .. } | Self::CargoCleanupFailed { program, .. } => {
                arguments.insert("program".into(), json!(program));
            }
            Self::CargoTerminated { signal } => {
                arguments.insert("signal".into(), json!(signal));
            }
            Self::CargoMetadataInvalid { .. } | Self::CargoUnsupportedVersion => {}
        }
        arguments
    }
}
