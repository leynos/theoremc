//! Partial semantic versions for package specifications.
//!
//! A partial version follows Cargo's `PartialVersion`: one to three numeric
//! components with optional pre-release and build metadata on a complete
//! version. Matching follows Cargo: a specification without a pre-release does
//! not match a pre-release version, and absent build metadata ignores the
//! member's build metadata.

use std::fmt;

use semver::{BuildMetadata, Prerelease, Version};

/// A fully or partially specified semantic version.
///
/// A pre-release or build metadata may only accompany a complete version,
/// matching Cargo's grammar. A specification without a pre-release does not
/// match a pre-release version, and a specification without build metadata
/// ignores the member's build metadata. Both rules match Cargo's
/// `PartialVersion`.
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
    /// Build metadata, only valid alongside a complete version.
    build: Option<BuildMetadata>,
}

impl PartialVersion {
    /// Parse a partial version such as `1`, `1.4`, or `1.4.3-rc.1`.
    ///
    /// # Errors
    ///
    /// Returns a human-readable reason when a component is not a decimal
    /// number, when there are more than three components, when a pre-release
    /// or build metadata lacks a patch component, or when either is not valid
    /// semver.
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
        let (version_text, build_metadata) = split_build(text);
        let (core, prerelease) = split_prerelease(version_text);
        let (major, minor, patch) = parse_components(core)?;
        Ok(Self {
            major,
            minor,
            patch,
            pre: parse_prerelease(prerelease, patch)?,
            build: parse_build_metadata(build_metadata, patch)?,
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
        if !version.pre.is_empty() && self.pre.is_none() {
            return false;
        }
        self.major == version.major
            && self.minor.is_none_or(|minor| minor == version.minor)
            && self.patch.is_none_or(|patch| patch == version.patch)
            && self.pre.as_ref().is_none_or(|pre| pre == &version.pre)
            && self
                .build
                .as_ref()
                .is_none_or(|build| build == &version.build)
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
        if let Some(build) = &self.build {
            write!(formatter, "+{build}")?;
        }
        Ok(())
    }
}

/// Split build metadata from a version, if present.
fn split_build(text: &str) -> (&str, Option<&str>) {
    match text.split_once('+') {
        Some((core, build)) => (core, Some(build)),
        None => (text, None),
    }
}

/// Split a pre-release from the numeric core, if present.
fn split_prerelease(text: &str) -> (&str, Option<&str>) {
    match text.split_once('-') {
        Some((core, pre)) => (core, Some(pre)),
        None => (text, None),
    }
}

/// Parse the one to three numeric components of a version.
fn parse_components(core: &str) -> Result<(u64, Option<u64>, Option<u64>), &'static str> {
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
    Ok((major, minor, patch))
}

/// Messages for one optional metadata component.
struct MetadataRules {
    /// Rejection when the component lacks a complete version.
    missing_patch: &'static str,
    /// Rejection when the component is empty.
    empty: &'static str,
    /// Rejection when the component is not valid semver.
    invalid: &'static str,
}

/// The rules for a pre-release.
const PRERELEASE_RULES: MetadataRules = MetadataRules {
    missing_patch: "a pre-release requires a complete version",
    empty: "the pre-release is empty",
    invalid: "the pre-release is not valid semver",
};

/// The rules for build metadata.
const BUILD_RULES: MetadataRules = MetadataRules {
    missing_patch: "build metadata requires a complete version",
    empty: "the build metadata is empty",
    invalid: "the build metadata is not valid semver",
};

/// Parse optional pre-release text, which requires a complete version.
fn parse_prerelease(
    prerelease: Option<&str>,
    patch: Option<u64>,
) -> Result<Option<Prerelease>, &'static str> {
    parse_metadata(prerelease, patch, &PRERELEASE_RULES, |text| {
        Prerelease::new(text).map_err(|_| ())
    })
}

/// Parse optional build metadata, which requires a complete version.
fn parse_build_metadata(
    build: Option<&str>,
    patch: Option<u64>,
) -> Result<Option<BuildMetadata>, &'static str> {
    parse_metadata(build, patch, &BUILD_RULES, |text| {
        BuildMetadata::new(text).map_err(|_| ())
    })
}

/// Parse one optional metadata component under the supplied rules.
fn parse_metadata<T>(
    text: Option<&str>,
    patch: Option<u64>,
    rules: &MetadataRules,
    parse: impl Fn(&str) -> Result<T, ()>,
) -> Result<Option<T>, &'static str> {
    let Some(value) = text else {
        return Ok(None);
    };
    if patch.is_none() {
        return Err(rules.missing_patch);
    }
    if value.is_empty() {
        return Err(rules.empty);
    }
    Ok(Some(parse(value).map_err(|()| rules.invalid)?))
}

/// Parse one numeric version component./// Parse one numeric version component.
fn parse_component(text: &str) -> Result<u64, &'static str> {
    if text.is_empty() || !text.chars().all(|character| character.is_ascii_digit()) {
        return Err("a version component is a decimal number");
    }
    text.parse::<u64>()
        .map_err(|_| "a version component is too large")
}
