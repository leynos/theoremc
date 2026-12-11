//! Release sources, checksum pins, and the injected source policy.
//!
//! A resolved release names one artefact per host with its download source and
//! expected digest. The production policy accepts only HTTPS sources; the test
//! policy additionally accepts a local archive so a provider can be exercised
//! without a network.

use std::collections::BTreeMap;

use camino::Utf8PathBuf;

use super::identity::{BackendId, BackendVersion, CrateName, HostTarget, ToolchainName};

/// An HTTPS URL.
///
/// # Examples
///
/// ```
/// use theoremc_runner::backend::HttpsUrl;
///
/// let url = HttpsUrl::new("https://example.invalid/release.zip");
/// assert!(url.is_https());
/// ```
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct HttpsUrl(String);

impl HttpsUrl {
    /// Wrap a URL, without validating its scheme.
    #[must_use]
    pub fn new(url: impl Into<String>) -> Self {
        Self(url.into())
    }

    /// Return the URL's text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Return whether the URL uses HTTPS.
    #[must_use]
    pub fn is_https(&self) -> bool {
        self.0.starts_with("https://")
    }
}

/// A SHA-256 digest in lowercase hexadecimal.
///
/// # Examples
///
/// ```
/// use theoremc_runner::backend::Sha256Digest;
///
/// let digest = Sha256Digest::new("1cb9ec46bb68674a46697f1abb50b2471eda7bd91604cc5fca616821678acb16");
/// assert!(digest.is_valid());
/// ```
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Sha256Digest(String);

impl Sha256Digest {
    /// Wrap a digest, without validating it.
    #[must_use]
    pub fn new(digest: impl Into<String>) -> Self {
        Self(digest.into())
    }

    /// Return the digest's text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Return whether the text is 64 lowercase hexadecimal characters.
    #[must_use]
    pub fn is_valid(&self) -> bool {
        self.0.len() == 64
            && self
                .0
                .chars()
                .all(|character| character.is_ascii_hexdigit() && !character.is_ascii_uppercase())
    }
}

/// The digest pinned for each host.
///
/// # Examples
///
/// ```
/// use theoremc_runner::backend::{ChecksumPins, HostTarget, Sha256Digest};
///
/// let mut pins = ChecksumPins::new();
/// pins.insert(HostTarget::new("x86-linux"), Sha256Digest::new("00"));
/// assert!(pins.get(&HostTarget::new("x86-linux")).is_some());
/// ```
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ChecksumPins {
    /// The digest per host.
    digests: BTreeMap<HostTarget, Sha256Digest>,
}

impl ChecksumPins {
    /// Start with no pins.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            digests: BTreeMap::new(),
        }
    }

    /// Pin one host's digest.
    pub fn insert(&mut self, host: HostTarget, digest: Sha256Digest) {
        self.digests.insert(host, digest);
    }

    /// Return one host's digest.
    #[must_use]
    pub fn get(&self, host: &HostTarget) -> Option<&Sha256Digest> {
        self.digests.get(host)
    }
}

/// An exact release version and its host digests.
///
/// # Examples
///
/// ```
/// use theoremc_runner::backend::{BackendVersion, ChecksumPins, VersionRequest};
///
/// let request = VersionRequest::new(BackendVersion::new("1.2.3"), ChecksumPins::new());
/// assert_eq!(request.version.as_str(), "1.2.3");
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct VersionRequest {
    /// The exact version to resolve.
    pub version: BackendVersion,
    /// The digests the release must match.
    pub checksums: ChecksumPins,
}

impl VersionRequest {
    /// Build an exact-version request.
    #[must_use]
    pub const fn new(version: BackendVersion, checksums: ChecksumPins) -> Self {
        Self { version, checksums }
    }
}

/// Where a release artefact comes from.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum ReleaseSource {
    /// An HTTPS download.
    Https(HttpsUrl),
    /// A local archive, accepted only by the test policy.
    LocalArchive(Utf8PathBuf),
    /// A crate installed through Cargo.
    CargoCrate {
        /// The crate name.
        name: CrateName,
        /// The exact crate version.
        version: BackendVersion,
    },
}

/// Which release sources a provider may plan.
///
/// # Examples
///
/// ```
/// use theoremc_runner::backend::{HttpsUrl, ReleaseSource, ReleaseSourcePolicy};
/// use camino::Utf8PathBuf;
///
/// let policy = ReleaseSourcePolicy::https_only();
/// assert!(policy.accepts(&ReleaseSource::Https(HttpsUrl::new("https://example.invalid"))));
/// assert!(!policy.accepts(&ReleaseSource::LocalArchive(Utf8PathBuf::from("/tmp/a.zip"))));
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct ReleaseSourcePolicy {
    /// Whether a local archive is acceptable.
    allow_local: bool,
}

impl ReleaseSourcePolicy {
    /// Accept HTTPS downloads and Cargo crate sources, rejecting local
    /// archives.
    ///
    /// A `CargoCrate` source is accepted because Cargo fetches the registry
    /// over HTTPS and enforces TLS itself; the policy still rejects a local
    /// archive, which bypasses transport security.
    #[must_use]
    pub const fn https_only() -> Self {
        Self { allow_local: false }
    }

    /// Accept HTTPS sources and local archives, for tests only.
    #[must_use]
    pub const fn allow_local_for_tests() -> Self {
        Self { allow_local: true }
    }

    /// Return whether the policy accepts a source.
    #[must_use]
    pub fn accepts(&self, source: &ReleaseSource) -> bool {
        match source {
            ReleaseSource::Https(url) => url.is_https(),
            ReleaseSource::LocalArchive(_) => self.allow_local,
            ReleaseSource::CargoCrate { .. } => true,
        }
    }
}

/// One host's release artefact.
///
/// # Examples
///
/// ```
/// use theoremc_runner::backend::{HttpsUrl, ReleaseArtefact, ReleaseSource, Sha256Digest};
///
/// let artefact = ReleaseArtefact::new(
///     ReleaseSource::Https(HttpsUrl::new("https://example.invalid/a.zip")),
///     Sha256Digest::new("00"),
/// );
/// assert_eq!(artefact.sha256.as_str(), "00");
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct ReleaseArtefact {
    /// Where the artefact comes from.
    pub source: ReleaseSource,
    /// The expected archive digest.
    pub sha256: Sha256Digest,
}

impl ReleaseArtefact {
    /// Build an artefact.
    #[must_use]
    pub const fn new(source: ReleaseSource, sha256: Sha256Digest) -> Self {
        Self { source, sha256 }
    }
}

/// A release resolved to one artefact per host.
///
/// # Examples
///
/// ```
/// use theoremc_runner::backend::{BackendId, BackendVersion, ResolvedRelease};
///
/// let release = ResolvedRelease::new(BackendId::new("fake"), BackendVersion::new("1.2.3"));
/// assert_eq!(release.backend.as_str(), "fake");
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct ResolvedRelease {
    /// The backend the release belongs to.
    pub backend: BackendId,
    /// The resolved version.
    pub version: BackendVersion,
    /// The artefact per host.
    pub artefacts: BTreeMap<HostTarget, ReleaseArtefact>,
    /// The Rust toolchain the release requires.
    pub required_toolchain: Option<ToolchainName>,
}

impl ResolvedRelease {
    /// Build a release with no artefacts or toolchain.
    #[must_use]
    pub const fn new(backend: BackendId, version: BackendVersion) -> Self {
        Self {
            backend,
            version,
            artefacts: BTreeMap::new(),
            required_toolchain: None,
        }
    }

    /// Add one host's artefact.
    pub fn insert_artefact(&mut self, host: HostTarget, artefact: ReleaseArtefact) {
        self.artefacts.insert(host, artefact);
    }

    /// Record the required Rust toolchain.
    #[must_use]
    pub fn with_required_toolchain(mut self, toolchain: ToolchainName) -> Self {
        self.required_toolchain = Some(toolchain);
        self
    }
}

#[cfg(test)]
#[path = "release_tests.rs"]
mod tests;
