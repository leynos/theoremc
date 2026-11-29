//! Tests for the stable diagnostic-code taxonomy and rendering.

use pretty_assertions::assert_eq;
use rstest::rstest;
use serde_json::{Map, Value, json};

use super::{Diagnostic, DiagnosticCode, ExitClass};

/// Every code with its documented text and exit class.
const CODES: &[(DiagnosticCode, &str, ExitClass)] = &[
    (
        DiagnosticCode::PackageUnknown,
        "package.unknown",
        ExitClass::Usage,
    ),
    (
        DiagnosticCode::PackageGlobUnsupported,
        "package.glob_unsupported",
        ExitClass::Usage,
    ),
    (
        DiagnosticCode::PackageInvalidSpec,
        "package.invalid_spec",
        ExitClass::Usage,
    ),
    (
        DiagnosticCode::SelectionEmpty,
        "selection.empty",
        ExitClass::Usage,
    ),
    (
        DiagnosticCode::SelectionAmbiguous,
        "selection.ambiguous",
        ExitClass::Usage,
    ),
    (
        DiagnosticCode::ManifestNotFound,
        "manifest.not_found",
        ExitClass::Usage,
    ),
    (
        DiagnosticCode::ManifestInvalidName,
        "manifest.invalid_name",
        ExitClass::Usage,
    ),
    (
        DiagnosticCode::WorkspaceMetadataFailed,
        "workspace.metadata_failed",
        ExitClass::ProjectState,
    ),
    (
        DiagnosticCode::CargoUnavailable,
        "cargo.unavailable",
        ExitClass::ExternalToolFailure,
    ),
    (
        DiagnosticCode::CargoTerminated,
        "cargo.terminated",
        ExitClass::ExternalToolFailure,
    ),
    (
        DiagnosticCode::CargoTimedOut,
        "cargo.timed_out",
        ExitClass::ExternalToolFailure,
    ),
    (
        DiagnosticCode::CargoOutputLimit,
        "cargo.output_limit",
        ExitClass::ExternalToolFailure,
    ),
    (
        DiagnosticCode::CargoMetadataInvalid,
        "cargo.metadata_invalid",
        ExitClass::ExternalToolFailure,
    ),
    (
        DiagnosticCode::CargoUnsupportedVersion,
        "cargo.unsupported_version",
        ExitClass::ExternalToolFailure,
    ),
];

#[test]
fn every_code_has_its_documented_text_and_class() {
    for (code, text, class) in CODES {
        assert_eq!(code.as_str(), *text, "unexpected text for {code:?}");
        assert_eq!(code.class(), *class, "unexpected class for {code:?}");
    }
    assert_eq!(
        CODES.len(),
        14,
        "the table must cover every diagnostic code"
    );
}

#[rstest]
#[case::success(ExitClass::Success, 0, "success")]
#[case::usage(ExitClass::Usage, 2, "usage")]
#[case::configuration(ExitClass::Configuration, 3, "configuration")]
#[case::project_state(ExitClass::ProjectState, 4, "project_state")]
#[case::backend_unavailable(ExitClass::BackendUnavailable, 5, "backend_unavailable")]
#[case::verification_mismatch(ExitClass::VerificationMismatch, 6, "verification_mismatch")]
#[case::verification_incomplete(ExitClass::VerificationIncomplete, 7, "verification_incomplete")]
#[case::external_tool_failure(ExitClass::ExternalToolFailure, 8, "external_tool_failure")]
#[case::delivery_failure(ExitClass::DeliveryFailure, 9, "delivery_failure")]
#[case::internal(ExitClass::Internal, 10, "internal")]
fn exit_classes_match_the_design_taxonomy(
    #[case] class: ExitClass,
    #[case] code: u8,
    #[case] text: &str,
) {
    assert_eq!(class.code(), code, "unexpected exit code for {class:?}");
    assert_eq!(class.as_str(), text, "unexpected text for {class:?}");
}

#[test]
fn exit_class_serde_form_agrees_with_its_text() {
    let rendered =
        serde_json::to_value(ExitClass::ExternalToolFailure).expect("an exit class must serialize");
    assert_eq!(
        rendered,
        Value::from("external_tool_failure"),
        "the serde form must match as_str()"
    );
}

#[test]
fn diagnostic_serializes_the_envelope_error_shape() {
    let mut arguments = Map::new();
    arguments.insert("specs".into(), json!(["fop"]));
    let diagnostic = Diagnostic::new(
        DiagnosticCode::PackageUnknown,
        "package specification 'fop' did not match any workspace member",
        arguments,
    )
    .with_valid_values(vec![String::from("app"), String::from("foo")]);

    let rendered = serde_json::to_value(&diagnostic).expect("a diagnostic must serialize");

    assert_eq!(
        rendered,
        json!({
            "code": "package.unknown",
            "class": "usage",
            "message_fallback": "package specification 'fop' did not match any workspace member",
            "arguments": { "specs": ["fop"] },
            "valid_values": ["app", "foo"],
        }),
        "the diagnostic must carry every envelope error field"
    );
}

#[test]
fn display_appends_bounded_valid_values_and_suggestions() {
    let mut arguments = Map::new();
    arguments.insert("suggestions".into(), json!(["foo"]));
    let diagnostic = Diagnostic::new(
        DiagnosticCode::PackageUnknown,
        "package specification 'fop' did not match any workspace member",
        arguments,
    )
    .with_valid_values(vec![String::from("app"), String::from("foo")]);

    assert_eq!(
        diagnostic.to_string(),
        "package specification 'fop' did not match any workspace member; \
         valid values: app, foo; did you mean foo?"
    );
}

#[test]
fn display_without_enumerations_is_the_fallback_message() {
    let diagnostic = Diagnostic::new(DiagnosticCode::SelectionEmpty, "empty", Map::new());

    assert_eq!(diagnostic.to_string(), "empty");
}
