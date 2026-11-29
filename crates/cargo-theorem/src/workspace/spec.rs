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

use semver::{Prerelease, Version};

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

/// A fully or partially specified semantic version.
///
/// A pre-release may only accompany a complete version, matching Cargo's
/// grammar. When no pre-release is given, a pre-release version still matches:
/// `1.2.3` denotes every `1.2.3` including its pre-releases.
///
/// # Examples
///
/// ```
/// use cargo_theorem::workspace::PackageSpec;
/// use semver::Version;
///
/// let spec = PackageSpec::parse("bar@1.4.3-rc.1").expect("valid");
/// assert!(spec.to_string().ends_with("1.4.3-rc.1"));
/// assert!(!spec.to_string().is_empty());
/// assert_eq!(Version::new(1, 4, 3).to_string(), "1.4.3");
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct PartialVersion {
    /// Major version component, always present.
    major: u64,
    /// Minor component, when the specification gave one.
    minor: Option<u64>,
    /// Patch component, when the specification gave one.
    patch: Option<u64>,
    /// Pre-release, only valid alongside a complete version.
    pre: Option<Prerelease>,
}

impl PartialVersion {
    /// Parse a partial version such as `1`, `1.4`, or `1.4.3-rc.1`.
    ///
    /// # Errors
    ///
    /// Returns a human-readable reason when a component is not a decimal
    /// number, when there are more than three components, when a pre-release
    /// lacks a patch component, or when the pre-release is not valid semver.
    ///
    /// # Examples
    ///
    /// ```
    /// use cargo_theorem::workspace::PartialVersion;
    ///
    /// assert_eq!(PartialVersion::parse("1.4").expect("valid").to_string(), "1.4");
    /// assert!(PartialVersion::parse("1.4.3.2").is_err());
    /// ```
    pub fn parse(text: &str) -> Result<Self, &'static str> {
        let (core, prerelease) = match text.split_once('-') {
            Some((core, pre)) => (core, Some(pre)),
            None => (text, None),
        };
        let parts = core.split('.').collect::<Vec<_>>();
        if parts.is_empty() || parts.len() > 3 {
            return Err("a version has at most three numeric components");
        }
        let mut numbers = parts.into_iter().map(parse_component);
        let major = numbers
            .next()
            .ok_or("a version needs a major component")??;
        let minor = numbers.next().transpose()?;
        let patch = numbers.next().transpose()?;
        let pre = match prerelease {
            Some(pre) => {
                if patch.is_none() {
                    return Err("a pre-release requires a complete version");
                }
                if pre.is_empty() {
                    return Err("the pre-release is empty");
                }
                Some(Prerelease::new(pre).map_err(|_| "the pre-release is not valid semver")?)
            }
            None => None,
        };
        Ok(Self {
            major,
            minor,
            patch,
            pre,
        })
    }

    /// Return whether this partial version denotes the given version.
    ///
    /// # Examples
    ///
    /// ```
    /// use cargo_theorem::workspace::PartialVersion;
    /// use semver::Version;
    ///
    /// let version = Version::parse("1.4.3").expect("valid semver");
    /// assert!(PartialVersion::parse("1").expect("valid").matches(&version));
    /// assert!(PartialVersion::parse("1.4").expect("valid").matches(&version));
    /// assert!(PartialVersion::parse("1.4.3").expect("valid").matches(&version));
    /// assert!(!PartialVersion::parse("1.5").expect("valid").matches(&version));
    /// ```
    #[must_use]
    pub fn matches(&self, version: &Version) -> bool {
        self.major == version.major
            && self.minor.is_none_or(|minor| minor == version.minor)
            && self.patch.is_none_or(|patch| patch == version.patch)
            && self.pre.as_ref().is_none_or(|pre| pre == &version.pre)
    }
}

impl fmt::Display for PartialVersion {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}", self.major)?;
        if let Some(minor) = self.minor {
            write!(formatter, ".{minor}")?;
        }
        if let Some(patch) = self.patch {
            write!(formatter, ".{patch}")?;
        }
        if let Some(pre) = &self.pre {
            write!(formatter, "-{pre}")?;
        }
        Ok(())
    }
}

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
fn parse_name(name: &str) -> Result<PackageName, &'static str> {
    let is_valid = !name.is_empty()
        && name.chars().all(|character| {
            character.is_ascii_alphanumeric() || character == '-' || character == '_'
        });
    if is_valid {
        return Ok(PackageName::new(name));
    }
    Err("a package name contains only letters, digits, '-' and '_'")
}

/// Parse one numeric version component.
fn parse_component(text: &str) -> Result<u64, &'static str> {
    if text.is_empty() || !text.chars().all(|character| character.is_ascii_digit()) {
        return Err("a version component is a decimal number");
    }
    text.parse::<u64>()
        .map_err(|_| "a version component is too large")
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
