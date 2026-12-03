//! Tests for release URLs, digests, pins, and the injected source policy.

use camino::Utf8PathBuf;
use rstest::rstest;

use super::{
    ChecksumPins, HttpsUrl, ReleaseArtefact, ReleaseSource, ReleaseSourcePolicy, ResolvedRelease,
    Sha256Digest, VersionRequest,
};
use crate::backend::{BackendId, BackendVersion, CrateName, HostTarget, ToolchainName};

/// A valid lowercase SHA-256 digest.
fn valid_digest() -> Sha256Digest {
    Sha256Digest::new("a".repeat(64))
}

/// A digest in uppercase hexadecimal.
fn uppercase_digest() -> Sha256Digest {
    Sha256Digest::new("A".repeat(64))
}

/// A digest shorter than the required 64 characters.
fn short_digest() -> Sha256Digest {
    Sha256Digest::new("a".repeat(63))
}

/// A 64-character text with a non-hexadecimal character.
fn non_hex_digest() -> Sha256Digest {
    Sha256Digest::new("g".repeat(64))
}

/// An HTTPS release source.
fn https_source() -> ReleaseSource {
    ReleaseSource::Https(HttpsUrl::new("https://example.invalid/fake.zip"))
}

/// An HTTP release source.
fn http_source() -> ReleaseSource {
    ReleaseSource::Https(HttpsUrl::new("http://example.invalid/fake.zip"))
}

/// A local archive release source.
fn local_source() -> ReleaseSource {
    ReleaseSource::LocalArchive(Utf8PathBuf::from("/tmp/fake.zip"))
}

/// A Cargo crate release source.
fn cargo_source() -> ReleaseSource {
    ReleaseSource::CargoCrate {
        name: CrateName::new("fake"),
        version: BackendVersion::new("1.2.3"),
    }
}

#[rstest]
#[case::https("https://example.invalid/fake.zip", true)]
#[case::http("http://example.invalid/fake.zip", false)]
#[case::no_scheme("example.invalid/fake.zip", false)]
fn only_https_urls_are_https(#[case] text: &str, #[case] expected: bool) {
    let url = HttpsUrl::new(text);
    assert_eq!(url.as_str(), text, "as_str must return the wrapped text");
    assert_eq!(
        url.is_https(),
        expected,
        "the scheme verdict must follow the URL: {text}"
    );
}

#[rstest]
#[case::valid(valid_digest(), true)]
#[case::uppercase(uppercase_digest(), false)]
#[case::short(short_digest(), false)]
#[case::non_hex(non_hex_digest(), false)]
fn a_digest_is_valid_only_when_lowercase_hexadecimal(
    #[case] digest: Sha256Digest,
    #[case] expected: bool,
) {
    assert_eq!(
        digest.is_valid(),
        expected,
        "the digest verdict must match the text: {digest:?}"
    );
}

#[test]
fn a_digest_returns_its_text() {
    let digest = Sha256Digest::new("deadbeef");
    assert_eq!(digest.as_str(), "deadbeef", "as_str must return the text");
}

#[rstest]
#[case::https_is_accepted(https_source(), ReleaseSourcePolicy::https_only(), true)]
#[case::http_is_rejected(http_source(), ReleaseSourcePolicy::https_only(), false)]
#[case::local_is_rejected(local_source(), ReleaseSourcePolicy::https_only(), false)]
#[case::local_is_accepted_for_tests(
    local_source(),
    ReleaseSourcePolicy::allow_local_for_tests(),
    true
)]
#[case::cargo_is_accepted(cargo_source(), ReleaseSourcePolicy::https_only(), true)]
fn the_source_policy_decides_each_source(
    #[case] source: ReleaseSource,
    #[case] policy: ReleaseSourcePolicy,
    #[case] expected: bool,
) {
    assert_eq!(
        policy.accepts(&source),
        expected,
        "the policy verdict must match the source: {source:?}"
    );
}

#[test]
fn checksum_pins_store_one_digest_per_host() {
    let mut pins = ChecksumPins::new();
    let host = HostTarget::new("x86-linux");
    let digest = valid_digest();
    assert!(
        pins.get(&host).is_none(),
        "an empty pin set must hold no digest"
    );

    pins.insert(host.clone(), digest.clone());
    assert_eq!(
        pins.get(&host),
        Some(&digest),
        "the inserted digest must be readable"
    );
    assert!(
        pins.get(&HostTarget::new("arm64-macos")).is_none(),
        "an unpinned host must read as none"
    );
}

#[test]
fn a_version_request_carries_its_version_and_pins() {
    let mut checksums = ChecksumPins::new();
    checksums.insert(HostTarget::new("x86-linux"), valid_digest());
    let request = VersionRequest::new(BackendVersion::new("1.2.3"), checksums);
    assert_eq!(
        request.version.as_str(),
        "1.2.3",
        "the request must keep the exact version"
    );
    assert!(
        request
            .checksums
            .get(&HostTarget::new("x86-linux"))
            .is_some(),
        "the request must keep its checksum pins"
    );
}

#[test]
fn a_resolved_release_records_artefacts_and_a_toolchain() {
    let mut release = ResolvedRelease::new(BackendId::new("fake"), BackendVersion::new("1.2.3"));
    assert!(
        release.artefacts.is_empty(),
        "a new release must hold no artefact"
    );
    assert_eq!(
        release.required_toolchain, None,
        "a new release must require no toolchain"
    );

    let host = HostTarget::new("x86-linux");
    let artefact = ReleaseArtefact::new(https_source(), valid_digest());
    release.insert_artefact(host.clone(), artefact.clone());
    assert_eq!(
        release.artefacts.get(&host),
        Some(&artefact),
        "the inserted artefact must be readable"
    );

    let with_toolchain = release.with_required_toolchain(ToolchainName::new("rust-1.89"));
    assert_eq!(
        with_toolchain.required_toolchain,
        Some(ToolchainName::new("rust-1.89")),
        "with_required_toolchain must record the toolchain"
    );
}
