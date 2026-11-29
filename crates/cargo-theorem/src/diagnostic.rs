//! Stable diagnostic codes, application exit classes, and renderer-neutral
//! error documents.
//!
//! Every command failure is described by one [`DiagnosticCode`] whose
//! [`DiagnosticCode::class`] method is the single mapping table from code to
//! exit class. Later slices add codes for their own failures without touching
//! the mapping, so a code can never be paired with the wrong class. The
//! [`Diagnostic`] value carries the fields of the JSON envelope's `error`
//! object, but rendering that envelope belongs to the command protocol.
//!
//! The module is application-level on purpose: backend and run diagnostics
//! must not depend on a workspace-specific type.
//!
//! # Examples
//!
//! ```
//! use cargo_theorem::diagnostic::{Diagnostic, DiagnosticCode, ExitClass};
//!
//! let diagnostic = Diagnostic::new(
//!     DiagnosticCode::PackageUnknown,
//!     "no workspace member matches 'fop'",
//!     serde_json::Map::new(),
//! );
//!
//! assert_eq!(diagnostic.code.class(), ExitClass::Usage);
//! assert_eq!(diagnostic.code.class().code(), 2);
//! assert_eq!(diagnostic.code.as_str(), "package.unknown");
//! ```

use std::fmt;

use serde::ser::SerializeStruct;
use serde::{Serialize, Serializer};
use serde_json::{Map, Value};

/// Stable process exit classes from the CLI design.
///
/// The discriminant is the documented process exit code, so the enum itself is
/// the taxonomy. Serde renders the variant names in `snake_case`, matching
/// [`ExitClass::as_str`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum ExitClass {
    /// The command completed and every selected obligation held.
    Success,
    /// Arguments or a selected value were invalid.
    Usage,
    /// Configuration could not be discovered, merged, or validated.
    Configuration,
    /// Cargo project or theoremc integration state was unsuitable.
    ProjectState,
    /// A required proof backend was missing or did not match its pin.
    BackendUnavailable,
    /// Actual proof status differed from declared evidence policy.
    VerificationMismatch,
    /// A selected proof was unreachable, undetermined, or timed out.
    VerificationIncomplete,
    /// An external tool failed outside a parsed proof result.
    ExternalToolFailure,
    /// Execution succeeded but a requested delivery target failed.
    DeliveryFailure,
    /// The CLI violated an invariant or hit an unclassified failure.
    Internal,
}

impl ExitClass {
    /// Return the stable process exit code for this class.
    ///
    /// # Examples
    ///
    /// ```
    /// use cargo_theorem::diagnostic::ExitClass;
    ///
    /// assert_eq!(ExitClass::Usage.code(), 2);
    /// assert_eq!(ExitClass::Internal.code(), 10);
    /// ```
    #[must_use]
    pub const fn code(self) -> u8 {
        match self {
            Self::Success => 0,
            Self::Usage => 2,
            Self::Configuration => 3,
            Self::ProjectState => 4,
            Self::BackendUnavailable => 5,
            Self::VerificationMismatch => 6,
            Self::VerificationIncomplete => 7,
            Self::ExternalToolFailure => 8,
            Self::DeliveryFailure => 9,
            Self::Internal => 10,
        }
    }

    /// Return the stable machine-readable name for this class.
    ///
    /// # Examples
    ///
    /// ```
    /// use cargo_theorem::diagnostic::ExitClass;
    ///
    /// assert_eq!(ExitClass::ExternalToolFailure.as_str(), "external_tool_failure");
    /// ```
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Success => "success",
            Self::Usage => "usage",
            Self::Configuration => "configuration",
            Self::ProjectState => "project_state",
            Self::BackendUnavailable => "backend_unavailable",
            Self::VerificationMismatch => "verification_mismatch",
            Self::VerificationIncomplete => "verification_incomplete",
            Self::ExternalToolFailure => "external_tool_failure",
            Self::DeliveryFailure => "delivery_failure",
            Self::Internal => "internal",
        }
    }
}

/// Stable machine-readable diagnostic codes introduced by workspace selection.
///
/// Codes are never localized and never reused for a different meaning. Later
/// slices add their own codes to this enum, which keeps the class mapping in
/// one exhaustive match.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[non_exhaustive]
pub enum DiagnosticCode {
    /// A package or exclude specification matched no workspace member.
    PackageUnknown,
    /// A non-ID package specification contained glob metacharacters.
    PackageGlobUnsupported,
    /// A package specification could not be parsed.
    PackageInvalidSpec,
    /// The final selection was empty.
    SelectionEmpty,
    /// A single-target command matched several packages.
    SelectionAmbiguous,
    /// An explicit manifest path does not exist or is not a file.
    ManifestNotFound,
    /// An explicit manifest path does not end in `Cargo.toml`.
    ManifestInvalidName,
    /// An explicit manifest exists but cannot be inspected.
    ManifestUnreadable,
    /// Cargo completed with a non-zero exit status.
    WorkspaceMetadataFailed,
    /// Cargo could not be started or its process could not be managed.
    CargoUnavailable,
    /// Cargo was killed by a signal.
    CargoTerminated,
    /// Cargo exceeded its deadline or left its pipes open past the grace.
    CargoTimedOut,
    /// Cargo's retained stdout exceeded the configured limit.
    CargoOutputLimit,
    /// Cargo's metadata document could not be translated.
    CargoMetadataInvalid,
    /// Cargo is too old to report workspace default members.
    CargoUnsupportedVersion,
}

impl DiagnosticCode {
    /// Return the stable dotted code used in JSON diagnostics.
    ///
    /// # Examples
    ///
    /// ```
    /// use cargo_theorem::diagnostic::DiagnosticCode;
    ///
    /// assert_eq!(DiagnosticCode::SelectionAmbiguous.as_str(), "selection.ambiguous");
    /// assert_eq!(
    ///     DiagnosticCode::WorkspaceMetadataFailed.as_str(),
    ///     "workspace.metadata_failed"
    /// );
    /// ```
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::PackageUnknown => "package.unknown",
            Self::PackageGlobUnsupported => "package.glob_unsupported",
            Self::PackageInvalidSpec => "package.invalid_spec",
            Self::SelectionEmpty => "selection.empty",
            Self::SelectionAmbiguous => "selection.ambiguous",
            Self::ManifestNotFound => "manifest.not_found",
            Self::ManifestInvalidName => "manifest.invalid_name",
            Self::ManifestUnreadable => "manifest.unreadable",
            Self::WorkspaceMetadataFailed => "workspace.metadata_failed",
            Self::CargoUnavailable => "cargo.unavailable",
            Self::CargoTerminated => "cargo.terminated",
            Self::CargoTimedOut => "cargo.timed_out",
            Self::CargoOutputLimit => "cargo.output_limit",
            Self::CargoMetadataInvalid => "cargo.metadata_invalid",
            Self::CargoUnsupportedVersion => "cargo.unsupported_version",
        }
    }

    /// Return the exit class that owns this code.
    ///
    /// # Examples
    ///
    /// ```
    /// use cargo_theorem::diagnostic::{DiagnosticCode, ExitClass};
    ///
    /// assert_eq!(
    ///     DiagnosticCode::PackageUnknown.class(),
    ///     ExitClass::Usage
    /// );
    /// assert_eq!(
    ///     DiagnosticCode::CargoTimedOut.class(),
    ///     ExitClass::ExternalToolFailure
    /// );
    /// ```
    #[must_use]
    pub const fn class(self) -> ExitClass {
        match self {
            Self::PackageUnknown
            | Self::PackageGlobUnsupported
            | Self::PackageInvalidSpec
            | Self::SelectionEmpty
            | Self::SelectionAmbiguous
            | Self::ManifestNotFound
            | Self::ManifestInvalidName => ExitClass::Usage,
            Self::ManifestUnreadable | Self::WorkspaceMetadataFailed => ExitClass::ProjectState,
            Self::CargoUnavailable
            | Self::CargoTerminated
            | Self::CargoTimedOut
            | Self::CargoOutputLimit
            | Self::CargoMetadataInvalid
            | Self::CargoUnsupportedVersion => ExitClass::ExternalToolFailure,
        }
    }
}

/// One renderer-neutral application diagnostic.
///
/// The JSON form is the `error` object of the application envelope: `code`,
/// `class`, `message_fallback`, `arguments`, and `valid_values`. The human
/// form is [`Display`](fmt::Display), which appends bounded valid values and
/// any suggestions carried in `arguments`.
///
/// # Examples
///
/// ```
/// use cargo_theorem::diagnostic::{Diagnostic, DiagnosticCode};
/// use serde_json::{Map, json};
///
/// let mut arguments = Map::new();
/// arguments.insert("specs".into(), json!(["fop"]));
/// let diagnostic = Diagnostic::new(
///     DiagnosticCode::PackageUnknown,
///     "package specification 'fop' did not match any workspace member",
///     arguments,
/// )
/// .with_valid_values(vec!["app".into(), "foo".into()]);
///
/// assert_eq!(
///     diagnostic.to_string(),
///     "package specification 'fop' did not match any workspace member; \
///      valid values: app, foo"
/// );
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Diagnostic {
    /// Stable diagnostic code.
    pub code: DiagnosticCode,
    /// English fallback text used when no localized message exists.
    pub message_fallback: String,
    /// Pinned structured arguments for the code.
    pub arguments: Map<String, Value>,
    /// Bounded enumerated choices, in the code's documented order.
    pub valid_values: Vec<String>,
}

impl Diagnostic {
    /// Build a diagnostic with empty enumerated values.
    ///
    /// # Examples
    ///
    /// ```
    /// use cargo_theorem::diagnostic::{Diagnostic, DiagnosticCode};
    /// use serde_json::Map;
    ///
    /// let diagnostic = Diagnostic::new(
    ///     DiagnosticCode::SelectionEmpty,
    ///     "the package selection is empty",
    ///     Map::new(),
    /// );
    /// assert!(diagnostic.valid_values.is_empty());
    /// ```
    #[must_use]
    pub fn new(
        code: DiagnosticCode,
        message_fallback: impl Into<String>,
        arguments: Map<String, Value>,
    ) -> Self {
        Self {
            code,
            message_fallback: message_fallback.into(),
            arguments,
            valid_values: Vec::new(),
        }
    }

    /// Attach the bounded enumerated values for this diagnostic.
    ///
    /// # Examples
    ///
    /// ```
    /// use cargo_theorem::diagnostic::{Diagnostic, DiagnosticCode};
    /// use serde_json::Map;
    ///
    /// let diagnostic = Diagnostic::new(DiagnosticCode::SelectionEmpty, "empty", Map::new())
    ///     .with_valid_values(vec![String::from("app")]);
    /// assert_eq!(diagnostic.valid_values, ["app"]);
    /// ```
    #[must_use]
    pub fn with_valid_values(mut self, valid_values: Vec<String>) -> Self {
        self.valid_values = valid_values;
        self
    }

    /// Return the suggestions carried in the pinned `suggestions` argument.
    fn suggestions(&self) -> Vec<&str> {
        self.arguments
            .get("suggestions")
            .and_then(Value::as_array)
            .map(|values| values.iter().filter_map(Value::as_str).collect())
            .unwrap_or_default()
    }
}

impl fmt::Display for Diagnostic {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.message_fallback)?;
        if !self.valid_values.is_empty() {
            write!(
                formatter,
                "; valid values: {}",
                self.valid_values.join(", ")
            )?;
        }
        let suggestions = self.suggestions();
        if !suggestions.is_empty() {
            write!(formatter, "; did you mean {}?", suggestions.join(", "))?;
        }
        Ok(())
    }
}

impl Serialize for Diagnostic {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let mut state = serializer.serialize_struct("Diagnostic", 5)?;
        state.serialize_field("code", self.code.as_str())?;
        state.serialize_field("class", self.code.class().as_str())?;
        state.serialize_field("message_fallback", &self.message_fallback)?;
        state.serialize_field("arguments", &self.arguments)?;
        state.serialize_field("valid_values", &self.valid_values)?;
        state.end()
    }
}

#[cfg(test)]
#[path = "diagnostic_tests.rs"]
mod tests;
