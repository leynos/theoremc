//! Contract checks for stable build diagnostics and printable errors.

use std::{env, io};

use camino::Utf8PathBuf;

use super::{BuildDiagnosticCode as Code, BuildScriptError, PrepareError, WriteError};

/// The public errors stay usable across thread and library boundaries.
fn assert_error_traits<T: Send + Sync + 'static>() {}

#[test]
fn public_error_types_are_send_sync_and_static() {
    assert_error_traits::<PrepareError>();
    assert_error_traits::<WriteError>();
    assert_error_traits::<Code>();
}

#[test]
fn each_diagnostic_code_has_its_stable_spelling() {
    let codes = [
        (Code::MissingEnvironment, "build.missing_environment"),
        (Code::NonUtf8Environment, "build.non_utf8_environment"),
        (Code::OpenDirectory, "build.open_directory"),
        (Code::DiscoveryIo, "build.discovery_io"),
        (
            Code::TheoremRootNotDirectory,
            "build.theorem_root_not_directory",
        ),
        (Code::SymlinkUnsupported, "build.symlink_unsupported"),
        (Code::NonUtf8Entry, "build.non_utf8_entry"),
        (Code::SuiteWrite, "build.suite_write"),
        (Code::UnwatchedPath, "build.unwatched_path"),
    ];
    let rendered: Vec<_> = codes
        .iter()
        .map(|(code, _)| {
            if *code == Code::UnwatchedPath {
                format!(
                    "cargo::warning={}: {}",
                    code,
                    crate::escape::sanitize("synthetic\nerror ")
                )
            } else {
                crate::directives::failure_line(code.as_str(), "synthetic\nerror ")
            }
        })
        .collect();
    insta::assert_debug_snapshot!("failure_codes", rendered);
    for (code, spelling) in codes {
        assert_eq!(code.as_str(), spelling, "diagnostic identifiers are API");
        assert_eq!(
            code.to_string(),
            spelling,
            "display uses the stable identifier"
        );
    }
}

#[test]
fn preparation_and_write_errors_map_to_their_contract_codes() {
    let cases = [
        (
            PrepareError::Io {
                operation: "read",
                path: Utf8PathBuf::from("theorems/a.theorem"),
                source: io::Error::other("failed"),
            },
            Code::DiscoveryIo,
        ),
        (
            PrepareError::TheoremRootNotDirectory {
                path: Utf8PathBuf::from("theorems"),
            },
            Code::TheoremRootNotDirectory,
        ),
        (
            PrepareError::SymlinkUnsupported {
                path: Utf8PathBuf::from("theorems/link.theorem"),
            },
            Code::SymlinkUnsupported,
        ),
        (
            PrepareError::NonUtf8Entry {
                parent: Utf8PathBuf::from("theorems"),
            },
            Code::NonUtf8Entry,
        ),
    ];
    for (error, code) in cases {
        assert_eq!(error.code(), code, "preparation error maps to its code");
    }
    let write = WriteError::Io {
        operation: "write",
        source: io::Error::other("failed"),
    };
    assert_eq!(
        write.code(),
        Code::SuiteWrite,
        "write errors use suite-write code"
    );
}

#[test]
fn build_boundary_maps_missing_and_non_unicode_environment_values() {
    let missing = BuildScriptError::Environment {
        variable: "OUT_DIR",
        source: env::VarError::NotPresent,
    };
    assert_eq!(
        missing.code(),
        Code::MissingEnvironment,
        "missing variable has its code"
    );
    let non_unicode = BuildScriptError::Environment {
        variable: "OUT_DIR",
        source: env::VarError::NotUnicode(std::ffi::OsString::from("bad")),
    };
    assert_eq!(
        non_unicode.code(),
        Code::NonUtf8Environment,
        "invalid Unicode has its code"
    );
}

#[test]
fn path_control_characters_are_escaped_in_error_display() {
    let error = PrepareError::SymlinkUnsupported {
        path: Utf8PathBuf::from("theorems/bad\nname.theorem"),
    };
    assert_eq!(
        error.to_string(),
        "symbolic link \"theorems/bad\\nname.theorem\" is unsupported",
        "diagnostic paths stay on one line and visibly retain controls"
    );
    assert!(
        !error.to_string().contains('\n'),
        "rendered error is one line"
    );
}
/// Adding a code requires an explicit test classification.
#[test]
fn diagnostic_table_is_exhaustive() {
    fn ordinal(code: Code) -> usize {
        match code {
            Code::MissingEnvironment => 0,
            Code::NonUtf8Environment => 1,
            Code::OpenDirectory => 2,
            Code::DiscoveryIo => 3,
            Code::TheoremRootNotDirectory => 4,
            Code::SymlinkUnsupported => 5,
            Code::NonUtf8Entry => 6,
            Code::SuiteWrite => 7,
            Code::UnwatchedPath => 8,
        }
    }
    assert_eq!(
        ordinal(Code::UnwatchedPath),
        8,
        "every diagnostic variant has a classification"
    );
}
