//! Backend-provider failures and their stable codes.
//!
//! A provider returns a semantic error for every fallible operation. The code
//! is the stable dotted string a JSON diagnostic carries; the text is a
//! human-readable fallback. Neither ever contains a protected value.

use thiserror::Error;

use super::descriptor::Capability;
use super::identity::HostTarget;
use crate::CommandError;

/// Why a provider could not find an installation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum NotInstalledReason {
    /// No candidate program exists.
    MissingProgram,
    /// The discovery probe failed.
    ProbeFailed,
}

/// Why a request is invalid before any effect.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum InvalidRequestReason {
    /// A planned program is not absolute.
    RelativeProgram,
    /// A planned program is not UTF-8.
    NonUtf8Program,
    /// A planned argument is not UTF-8.
    NonUtf8Argument,
    /// A planned stream limit exceeds the retention ceiling.
    LimitExceeded,
    /// A release source is not allowed by the policy.
    ReleaseSource,
    /// A checksum pin is not a SHA-256 digest.
    Digest,
    /// A download bound is zero or too large.
    DownloadLimits,
    /// An install path is absolute, empty, or escapes the staging root.
    InstallPath,
    /// A run target or argument is not declared by the provider.
    UnsupportedArgument,
}

/// Why a provider could not interpret a command's output.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum OutputReason {
    /// The output does not match the provider's protocol.
    Unrecognized,
    /// A requested target has no verdict.
    MissingVerdict,
}

/// A stable, dotted backend error code.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct BackendErrorCode(&'static str);

impl BackendErrorCode {
    /// Return the code's text.
    #[must_use]
    pub const fn as_str(&self) -> &'static str {
        self.0
    }
}

impl std::fmt::Display for BackendErrorCode {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(self.0)
    }
}

/// A backend-provider failure.
#[derive(Debug, Error)]
#[non_exhaustive]
pub enum BackendError {
    /// The provider does not offer the requested capability.
    #[error("the backend does not support {capability:?}")]
    Unsupported {
        /// The missing capability.
        capability: Capability,
    },
    /// No usable installation was found.
    #[error("the backend is not installed: {reason:?}")]
    NotInstalled {
        /// Why discovery failed.
        reason: NotInstalledReason,
    },
    /// The request is invalid for this provider.
    #[error("the backend request is invalid: {reason:?}")]
    InvalidRequest {
        /// The invalid part.
        reason: InvalidRequestReason,
    },
    /// The provider does not support this host.
    #[error("the backend does not support host {host}")]
    UnsupportedHost {
        /// The rejected host.
        host: HostTarget,
    },
    /// The command output could not be interpreted.
    #[error("the backend output is unexpected: {reason:?}")]
    UnexpectedOutput {
        /// The output defect.
        reason: OutputReason,
    },
    /// The command runner failed.
    #[error("the command runner failed: {0}")]
    Command(#[source] Box<CommandError>),
}

impl BackendError {
    /// Return the stable code a diagnostic carries.
    #[must_use]
    pub const fn code(&self) -> BackendErrorCode {
        match self {
            Self::Unsupported { .. } => BackendErrorCode("backend.unsupported"),
            Self::NotInstalled { .. } => BackendErrorCode("backend.not_installed"),
            Self::InvalidRequest { .. } => BackendErrorCode("backend.invalid_request"),
            Self::UnsupportedHost { .. } => BackendErrorCode("backend.unsupported_host"),
            Self::UnexpectedOutput { .. } => BackendErrorCode("backend.unexpected_output"),
            Self::Command(_) => BackendErrorCode("backend.command_failed"),
        }
    }
}

#[cfg(test)]
#[path = "error_tests.rs"]
mod tests;
