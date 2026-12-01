//! Names and opaque identifiers for workspace packages.
//!
//! Names are the canonical identifiers in diagnostics because Cargo
//! guarantees they are unique within a workspace. Identifiers are opaque: the
//! format is Cargo's business and changed in Cargo 1.77, so the types compare
//! by exact string equality and never parse the value.

use std::fmt;

/// A Cargo package name.
///
/// Names are the canonical identifiers in diagnostics because Cargo guarantees
/// they are unique within a workspace.
///
/// # Examples
///
/// ```
/// use cargo_theorem::workspace::PackageName;
///
/// let name = PackageName::new("foo_bar");
/// assert_eq!(name.as_str(), "foo_bar");
/// ```
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PackageName(String);

impl PackageName {
    /// Wrap a name that Cargo or the spec parser already validated.
    ///
    /// # Examples
    ///
    /// ```
    /// use cargo_theorem::workspace::PackageName;
    ///
    /// assert_eq!(PackageName::new("app").to_string(), "app");
    /// ```
    #[must_use]
    pub fn new(value: impl Into<String>) -> Self {
        Self(value.into())
    }

    /// Return the name as a string slice.
    ///
    /// # Examples
    ///
    /// ```
    /// use cargo_theorem::workspace::PackageName;
    ///
    /// assert_eq!(PackageName::new("app").as_str(), "app");
    /// ```
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for PackageName {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl From<&str> for PackageName {
    fn from(value: &str) -> Self {
        Self::new(value)
    }
}

impl From<String> for PackageName {
    fn from(value: String) -> Self {
        Self::new(value)
    }
}

impl AsRef<str> for PackageName {
    fn as_ref(&self) -> &str {
        self.as_str()
    }
}

/// An opaque Cargo package identifier.
///
/// The format is Cargo's business and changed in Cargo 1.77, so identifiers
/// are compared by exact string equality and never parsed.
///
/// # Examples
///
/// ```
/// use cargo_theorem::workspace::PackageId;
///
/// let id = PackageId::new("path+file:///tmp/ws/app#0.1.0");
/// assert_eq!(id.as_str(), "path+file:///tmp/ws/app#0.1.0");
/// ```
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PackageId(String);

impl PackageId {
    /// Wrap an identifier exactly as Cargo printed it.
    ///
    /// # Examples
    ///
    /// ```
    /// use cargo_theorem::workspace::PackageId;
    ///
    /// assert_eq!(
    ///     PackageId::new("path+file:///tmp/ws#app@0.1.0").to_string(),
    ///     "path+file:///tmp/ws#app@0.1.0"
    /// );
    /// ```
    #[must_use]
    pub fn new(value: impl Into<String>) -> Self {
        Self(value.into())
    }

    /// Return the identifier as a string slice.
    ///
    /// # Examples
    ///
    /// ```
    /// use cargo_theorem::workspace::PackageId;
    ///
    /// assert_eq!(PackageId::new("registry+https://example.invalid#a@1.0.0").as_str(),
    ///     "registry+https://example.invalid#a@1.0.0");
    /// ```
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for PackageId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl From<&str> for PackageId {
    fn from(value: &str) -> Self {
        Self::new(value)
    }
}

impl AsRef<str> for PackageId {
    fn as_ref(&self) -> &str {
        self.as_str()
    }
}
