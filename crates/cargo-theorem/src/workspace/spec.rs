//! The package-specification grammar.
//!
//! A specification is what a caller types to name a package. It may be a bare
//! name, a name with a full or partial version, or a complete Cargo package
//! identifier. Matching is exact: there is no case folding, no `-`/`_`
//! normalization, no prefix matching, and no matching of non-members.
//!
//! # Examples
//!
//! ```
//! use cargo_theorem::workspace::PackageSpec;
//!
//! let spec = PackageSpec::parse("foo@1.4").expect("the spec is valid");
//! assert_eq!(spec.to_string(), "foo@1.4");
//! ```

use std::fmt;

use unicode_ident::{is_xid_continue, is_xid_start};

use super::model::{PackageId, PackageName, WorkspaceMember};

/// A parsed package specification.
///
/// The variants mirror the accepted forms. A complete package identifier is
/// kept opaque: it is compared by exact string equality and never parsed.
///
/// # Examples
///
/// ```
/// use cargo_theorem::workspace::PackageSpec;
///
/// assert_eq!(PackageSpec::parse("app").expect("valid").to_string(), "app");
/// assert_eq!(
///     PackageSpec::parse("path+file:///ws/app#0.1.0")
///         .expect("valid")
///         .to_string(),
///     "path+file:///ws/app#0.1.0"
/// );
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum PackageSpec {
    /// A bare package name.
    Name(PackageName),
    /// A package name with a full or partial version.
    NameVersion(PackageName, PartialVersion),
    /// A complete opaque package identifier.
    Id(PackageId),
}

impl PackageSpec {
    /// Parse one specification.
    ///
    /// # Errors
    ///
    /// Returns [`SpecError::Empty`] for an empty specification,
    /// [`SpecError::GlobUnsupported`] when a non-ID specification contains
    /// `*`, `?`, or `[`, and [`SpecError::Invalid`] when the name or version
    /// grammar does not match.
    ///
    /// # Examples
    ///
    /// ```
    /// use cargo_theorem::workspace::PackageSpec;
    ///
    /// assert!(PackageSpec::parse("foo:1.4.3").is_ok());
    /// assert!(PackageSpec::parse("foo*").is_err());
    /// ```
    pub fn parse(text: &str) -> Result<Self, SpecError> {
        if text.is_empty() {
            return Err(SpecError::Empty);
        }
        if text.contains("://") {
            return Ok(Self::Id(PackageId::new(text)));
        }
        if text.contains(['*', '?', '[']) {
            return Err(SpecError::GlobUnsupported {
                spec: String::from(text),
            });
        }
        if let Some((name, version)) = split_qualified(text) {
            let parsed_name = parse_name(name).map_err(|reason| SpecError::Invalid {
                spec: String::from(text),
                reason,
            })?;
            let parsed_version =
                PartialVersion::parse(version).map_err(|reason| SpecError::Invalid {
                    spec: String::from(text),
                    reason,
                })?;
            return Ok(Self::NameVersion(parsed_name, parsed_version));
        }
        parse_name(text)
            .map(Self::Name)
            .map_err(|reason| SpecError::Invalid {
                spec: String::from(text),
                reason,
            })
    }

    /// Return whether this specification denotes the given member.
    ///
    /// # Examples
    ///
    /// ```
    /// use cargo_theorem::workspace::{PackageId, PackageName, PackageSpec, WorkspaceMember};
    /// use camino::Utf8PathBuf;
    /// use semver::Version;
    ///
    /// let member = WorkspaceMember::new(
    ///     PackageName::new("foo"),
    ///     Version::new(0, 1, 0),
    ///     PackageId::new("foo-id"),
    ///     Utf8PathBuf::from("/ws/foo/Cargo.toml"),
    /// );
    /// assert!(PackageSpec::parse("foo").expect("valid").matches(&member));
    /// assert!(PackageSpec::parse("foo@0").expect("valid").matches(&member));
    /// assert!(!PackageSpec::parse("foo@1").expect("valid").matches(&member));
    /// assert!(!PackageSpec::parse("foo_bar").expect("valid").matches(&member));
    /// ```
    #[must_use]
    pub fn matches(&self, member: &WorkspaceMember) -> bool {
        match self {
            Self::Name(name) => member.name() == name,
            Self::NameVersion(name, version) => {
                member.name() == name && version.matches(member.version())
            }
            Self::Id(id) => member.id() == id,
        }
    }
}

impl fmt::Display for PackageSpec {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Name(name) => write!(formatter, "{name}"),
            Self::NameVersion(name, version) => write!(formatter, "{name}@{version}"),
            Self::Id(id) => write!(formatter, "{id}"),
        }
    }
}

pub use super::partial_version::PartialVersion;

/// A specification could not be parsed.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum SpecError {
    /// The specification was empty.
    #[error("a package specification cannot be empty")]
    Empty,
    /// The specification contained glob metacharacters.
    #[error("package specifications do not support glob patterns: '{spec}'")]
    GlobUnsupported {
        /// The rejected specification, exactly as typed.
        spec: String,
    },
    /// The specification did not match the name or version grammar.
    #[error("'{spec}' is not a valid package specification: {reason}")]
    Invalid {
        /// The rejected specification, exactly as typed.
        spec: String,
        /// Why the grammar rejected it.
        reason: &'static str,
    },
}

/// Split a qualified specification into its name and partial version.
///
/// Cargo's stable form uses `@`, and its historical form uses `:`. A
/// specification containing neither is a bare name.
fn split_qualified(text: &str) -> Option<(&str, &str)> {
    text.split_once('@').or_else(|| text.split_once(':'))
}

/// Validate a package name and wrap it.
///
/// This is Cargo's rule: the name cannot start with an ASCII digit, its first
/// character must be a Unicode XID start character or `_`, and the remaining
/// characters must be Unicode XID continuation characters or `-`.
fn parse_name(name: &str) -> Result<PackageName, &'static str> {
    let mut characters = name.chars();
    let Some(first) = characters.next() else {
        return Err("a package name cannot be empty");
    };
    if first.is_ascii_digit() {
        return Err("a package name cannot start with a digit");
    }
    if !(is_xid_start(first) || first == '_') {
        return Err("a package name must start with a Unicode XID start character or '_'");
    }
    if characters.all(|character| is_xid_continue(character) || character == '-') {
        return Ok(PackageName::new(name));
    }
    Err(
        "a package name contains a character that is not a Unicode XID continuation character or '-'",
    )
}

#[cfg(test)]
#[path = "spec_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "spec_property_tests.rs"]
mod property_tests;

/// The command-line flag a specification came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum SpecFlag {
    /// The specification came from `--package`.
    Package,
    /// The specification came from `--exclude`.
    Exclude,
}

impl SpecFlag {
    /// Return the flag's long name without `--`.
    ///
    /// # Examples
    ///
    /// ```
    /// use cargo_theorem::workspace::SpecFlag;
    ///
    /// assert_eq!(SpecFlag::Package.as_str(), "package");
    /// assert_eq!(SpecFlag::Exclude.as_str(), "exclude");
    /// ```
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Package => "package",
            Self::Exclude => "exclude",
        }
    }
}
