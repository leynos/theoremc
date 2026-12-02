//! Backend, host, release, and target identities.
//!
//! These newtypes keep names, versions, hosts, and targets from collapsing
//! into interchangeable strings at the provider boundary.

use std::fmt;

use camino::Utf8PathBuf;

/// Generate a string-backed identity type with the crate's shared surface.
macro_rules! string_identity {
    ($(#[$meta:meta])* $name:ident) => {
        $(#[$meta])*
        #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub struct $name(
            /// The identity's text.
            String,
        );

        impl $name {
            /// Build the identity from its text.
            #[must_use]
            pub fn new(value: impl Into<String>) -> Self {
                Self(value.into())
            }

            /// Return the identity's text.
            #[must_use]
            pub fn as_str(&self) -> &str {
                &self.0
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str(&self.0)
            }
        }

        impl From<&str> for $name {
            fn from(value: &str) -> Self {
                Self::new(value)
            }
        }

        impl AsRef<str> for $name {
            fn as_ref(&self) -> &str {
                self.as_str()
            }
        }
    };
}

string_identity! {
    /// Identifies a proof backend, for example `kani`.
    BackendId
}
string_identity! {
    /// A backend release version, as the backend reports it.
    BackendVersion
}
string_identity! {
    /// A host platform a provider or release supports.
    HostTarget
}
string_identity! {
    /// A Rust toolchain a backend requires.
    ToolchainName
}
string_identity! {
    /// One theorem-suite harness.
    HarnessName
}
string_identity! {
    /// The native target name a proof result refers to.
    NativeTarget
}
string_identity! {
    /// A public backend argument's name.
    ArgumentName
}
string_identity! {
    /// A Cargo crate name.
    CrateName
}

impl HostTarget {
    /// Return this build's host identifier.
    ///
    /// The value is derived from compile-time platform constants, not from the
    /// process environment, and matches the archive naming used by the
    /// prover-tools releases (`x86-linux`, `arm64-macos`, and so on).
    ///
    /// # Examples
    ///
    /// ```
    /// use theoremc_runner::backend::HostTarget;
    ///
    /// assert!(!HostTarget::current().as_str().is_empty());
    /// ```
    #[must_use]
    pub fn current() -> Self {
        let architecture = match std::env::consts::ARCH {
            "x86_64" => "x86",
            "aarch64" => "arm64",
            other => other,
        };
        Self::new(format!("{architecture}-{}", std::env::consts::OS))
    }
}

/// One discovered backend installation.
///
/// # Examples
///
/// ```
/// use theoremc_runner::backend::{BackendId, BackendVersion, Installation};
///
/// let installation = Installation::new(
///     BackendId::new("fake"),
///     BackendVersion::new("1.2.3"),
///     "/opt/fake",
///     "/opt/fake/bin/fake",
/// );
/// assert_eq!(installation.program.as_str(), "/opt/fake/bin/fake");
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Installation {
    /// The backend this installation belongs to.
    pub backend: BackendId,
    /// The installed release version.
    pub version: BackendVersion,
    /// The installation root.
    pub root: Utf8PathBuf,
    /// The discovered program.
    pub program: Utf8PathBuf,
    /// The Rust toolchain the backend reports, when it names one.
    pub toolchain: Option<ToolchainName>,
}

impl Installation {
    /// Build an installation with no reported toolchain.
    #[must_use]
    pub fn new(
        backend: BackendId,
        version: BackendVersion,
        root: impl Into<Utf8PathBuf>,
        program: impl Into<Utf8PathBuf>,
    ) -> Self {
        Self {
            backend,
            version,
            root: root.into(),
            program: program.into(),
            toolchain: None,
        }
    }

    /// Record the Rust toolchain the backend reported.
    #[must_use]
    pub fn with_toolchain(mut self, toolchain: ToolchainName) -> Self {
        self.toolchain = Some(toolchain);
        self
    }
}
