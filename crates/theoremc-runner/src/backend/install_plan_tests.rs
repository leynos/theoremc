//! Tests for install-plan and run-plan validation.

use std::time::Duration;

use camino::Utf8PathBuf;
use rstest::rstest;

use super::outcome::RunPlan;
use super::{
    DownloadLimits, HttpsUrl, InstallPlan, InstallStep, InvalidRequestReason, ReleaseArtefact,
    ReleaseSource, ReleaseSourcePolicy, Sha256Digest, validate_run_plan,
};
use crate::backend::MAX_DOWNLOAD_BYTES;
use crate::{CommandSpec, MAX_RETAINED_BYTES};

/// An absolute program on this platform.
#[cfg(not(windows))]
const ABSOLUTE_PROGRAM: &str = "/opt/fake/bin/fake";
#[cfg(windows)]
const ABSOLUTE_PROGRAM: &str = r"C:\opt\fake\bin\fake.exe";

/// A valid lowercase SHA-256 digest.
fn valid_digest() -> Sha256Digest {
    Sha256Digest::new("a".repeat(64))
}

/// The transfer bounds every download case uses.
fn limits() -> DownloadLimits {
    DownloadLimits::new(1024, Duration::from_secs(15), Duration::from_secs(300))
}

/// Build a download step from one source.
fn download(source: ReleaseSource) -> InstallStep {
    InstallStep::Download {
        artefact: ReleaseArtefact::new(source, valid_digest()),
        limits: limits(),
    }
}

/// Build a one-step plan.
fn plan(step: InstallStep) -> InstallPlan {
    InstallPlan::new(vec![step])
}

/// Return the invalid-request reason a plan produces, if any.
fn invalid_reason(result: &Result<(), super::BackendError>) -> Option<InvalidRequestReason> {
    match result {
        Err(super::BackendError::InvalidRequest { reason }) => Some(*reason),
        _ => None,
    }
}

/// An HTTPS source.
fn https() -> ReleaseSource {
    ReleaseSource::Https(HttpsUrl::new("https://example.invalid/release.zip"))
}

#[rstest]
#[case::https_is_accepted(https(), ReleaseSourcePolicy::https_only(), None)]
#[case::http_is_rejected(
    ReleaseSource::Https(HttpsUrl::new("http://example.invalid/release.zip")),
    ReleaseSourcePolicy::https_only(),
    Some(InvalidRequestReason::ReleaseSource)
)]
#[case::local_is_rejected_by_production(
    ReleaseSource::LocalArchive(Utf8PathBuf::from("/tmp/release.zip")),
    ReleaseSourcePolicy::https_only(),
    Some(InvalidRequestReason::ReleaseSource)
)]
#[case::local_is_accepted_for_tests(
    ReleaseSource::LocalArchive(Utf8PathBuf::from("/tmp/release.zip")),
    ReleaseSourcePolicy::allow_local_for_tests(),
    None
)]
fn download_sources_follow_the_policy(
    #[case] source: ReleaseSource,
    #[case] policy: ReleaseSourcePolicy,
    #[case] expected: Option<InvalidRequestReason>,
) {
    let result = plan(download(source)).validate(&policy);
    match expected {
        None => assert!(result.is_ok(), "the source must be accepted: {result:?}"),
        Some(reason) => assert!(
            matches!(result, Err(super::BackendError::InvalidRequest { reason: actual }) if actual == reason),
            "the source must be rejected with {reason:?}: {result:?}"
        ),
    }
}

#[test]
fn an_invalid_digest_is_rejected() {
    let step = InstallStep::Download {
        artefact: ReleaseArtefact::new(https(), Sha256Digest::new("00")),
        limits: limits(),
    };
    assert_eq!(
        invalid_reason(&plan(step).validate(&ReleaseSourcePolicy::https_only())),
        Some(InvalidRequestReason::Digest),
        "a non-SHA-256 digest must be rejected"
    );
}

#[rstest]
#[case::zero_bytes(
    DownloadLimits::new(0, Duration::from_secs(15), Duration::from_secs(300)),
    Some(InvalidRequestReason::DownloadLimits)
)]
#[case::over_the_ceiling(
    DownloadLimits::new(
        MAX_DOWNLOAD_BYTES + 1,
        Duration::from_secs(15),
        Duration::from_secs(300)
    ),
    Some(InvalidRequestReason::DownloadLimits)
)]
#[case::zero_connect_timeout(
    DownloadLimits::new(1024, Duration::ZERO, Duration::from_secs(300)),
    Some(InvalidRequestReason::DownloadLimits)
)]
#[case::zero_total_timeout(
    DownloadLimits::new(1024, Duration::from_secs(15), Duration::ZERO),
    Some(InvalidRequestReason::DownloadLimits)
)]
#[case::at_the_ceiling(
    DownloadLimits::new(MAX_DOWNLOAD_BYTES, Duration::from_secs(15), Duration::from_secs(300)),
    None
)]
fn every_download_bound_is_checked_independently(
    #[case] limits: DownloadLimits,
    #[case] expected: Option<InvalidRequestReason>,
) {
    let step = InstallStep::Download {
        artefact: ReleaseArtefact::new(https(), valid_digest()),
        limits,
    };
    assert_eq!(
        invalid_reason(&plan(step).validate(&ReleaseSourcePolicy::https_only())),
        expected,
        "each download bound must be checked on its own"
    );
}

#[rstest]
#[case::parent_directory("..")]
#[case::absolute("/tmp")]
#[case::nested_parent("a/../b")]
fn unsafe_install_paths_are_rejected(#[case] path: &str) {
    let step = InstallStep::Extract {
        archive: Utf8PathBuf::from(path),
        destination: Utf8PathBuf::from("staging"),
    };
    assert_eq!(
        invalid_reason(&plan(step).validate(&ReleaseSourcePolicy::https_only())),
        Some(InvalidRequestReason::InstallPath),
        "path {path:?} must be rejected"
    );
}

#[rstest]
#[case::extract_archive(InstallStep::Extract {
    archive: Utf8PathBuf::from(".."),
    destination: Utf8PathBuf::from("staging"),
})]
#[case::extract_destination(InstallStep::Extract {
    archive: Utf8PathBuf::from("archive.zip"),
    destination: Utf8PathBuf::from("/tmp"),
})]
#[case::normalize_root(InstallStep::Normalize {
    expected_root: Utf8PathBuf::from("a/../b"),
})]
fn every_install_path_is_validated(#[case] step: InstallStep) {
    assert_eq!(
        invalid_reason(&plan(step).validate(&ReleaseSourcePolicy::https_only())),
        Some(InvalidRequestReason::InstallPath),
        "each install path must stay inside the staging root"
    );
}

#[test]
fn a_relative_planned_program_is_rejected() {
    let spec = CommandSpec::new("fake", Vec::<String>::new(), "/tmp");
    assert_eq!(
        invalid_reason(
            &plan(InstallStep::Command(spec)).validate(&ReleaseSourcePolicy::https_only())
        ),
        Some(InvalidRequestReason::RelativeProgram),
        "a planned program must be absolute"
    );
}

#[test]
fn a_run_plan_with_bookend_limits_passes() {
    let spec = CommandSpec::new(ABSOLUTE_PROGRAM, ["prove"], "/tmp")
        .with_stdout(crate::StreamLimit::backend_default())
        .with_stderr(crate::StreamLimit::backend_default());
    assert!(
        validate_run_plan(&RunPlan::new(spec)).is_ok(),
        "absolute UTF-8 commands within the ceiling must pass"
    );
}

#[test]
fn a_run_plan_over_the_ceiling_is_rejected() {
    let spec = CommandSpec::new(ABSOLUTE_PROGRAM, ["prove"], "/tmp")
        .with_stdout(crate::StreamLimit::fail(MAX_RETAINED_BYTES + 1));
    assert_eq!(
        invalid_reason(&validate_run_plan(&RunPlan::new(spec))),
        Some(InvalidRequestReason::LimitExceeded),
        "a stream limit above the ceiling must be rejected"
    );
}
