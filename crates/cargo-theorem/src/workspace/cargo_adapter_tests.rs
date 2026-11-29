//! Adapter tests with a recording fake runner.
//!
//! The fake records the exact [`CommandSpec`] the adapter builds and returns a
//! scripted outcome, so the argument-vector contract and every error mapping
//! are asserted without starting Cargo.

use std::{
    path::PathBuf,
    sync::{Arc, Mutex},
    time::Duration,
};

use camino::Utf8PathBuf;
use cap_std::{ambient_authority, fs_utf8::Dir};
use ortho_config::{EnvSource, MapEnv};
use pretty_assertions::assert_eq;
use rstest::rstest;
use theoremc_runner::{
    CapturedStream, CommandError, CommandOutput, CommandRunner, CommandSpec, OverflowPolicy,
    ProcessExit, StreamLimit,
};

use crate::diagnostic::DiagnosticCode;
use crate::workspace::cargo_adapter::{CargoMetadataSource, CargoProgram};
use crate::workspace::error::MetadataError;
use crate::workspace::model::{ManifestAnchor, WorkspaceSnapshot};

/// A virtual-workspace metadata document with four members.
const VIRTUAL: &str = include_str!("../../tests/data/metadata/virtual_workspace.json");
/// A document containing an invalid UTF-8 sequence.
const NON_UTF8: &[u8] = include_bytes!("../../tests/data/metadata/non_utf8.json");

/// What the fake runner does when invoked.
enum Script {
    /// Return this output.
    Output(CommandOutput),
    /// Return this failure.
    Fails(ScriptError),
}

/// Which runner failure the fake returns.
#[derive(Debug, Clone, Copy)]
enum ScriptError {
    /// The program could not start.
    Spawn,
    /// The deadline expired.
    TimedOut,
    /// Stdout crossed its limit.
    StdoutLimit,
    /// The pipes stayed open.
    StreamsHeldOpen,
    /// The operating system failed.
    Io,
}

impl Script {
    /// Produce this script's outcome.
    fn outcome(&self) -> Result<CommandOutput, CommandError> {
        match self {
            Self::Output(output) => Ok(output.clone()),
            Self::Fails(kind) => Err(match kind {
                ScriptError::Spawn => CommandError::Spawn {
                    program: PathBuf::from("/fake/cargo"),
                    source: std::io::Error::other("missing"),
                },
                ScriptError::TimedOut => CommandError::TimedOut {
                    deadline: Duration::from_secs(30),
                },
                ScriptError::StdoutLimit => CommandError::StdoutLimitExceeded { limit_bytes: 1024 },
                ScriptError::StreamsHeldOpen => CommandError::StreamsHeldOpen {
                    grace: Duration::from_secs(2),
                },
                ScriptError::Io => CommandError::Io {
                    source: std::io::Error::other("io failure"),
                },
            }),
        }
    }
}

/// A runner that records every specification and returns a scripted outcome.
struct RecordingRunner {
    /// Every specification the adapter built.
    recorded: Arc<Mutex<Vec<CommandSpec>>>,
    /// The scripted outcome.
    script: Script,
}

impl CommandRunner for RecordingRunner {
    fn run(&self, spec: &CommandSpec) -> Result<CommandOutput, CommandError> {
        self.recorded
            .lock()
            .expect("the recording lock must not be poisoned")
            .push(spec.clone());
        self.script.outcome()
    }
}

/// Build one captured output from its streams.
fn output(exit: ProcessExit, stdout: &[u8], stderr: &[u8]) -> CommandOutput {
    let stdout_limit = u64::try_from(16 * 1024 * 1024).expect("the limit fits in u64");
    let stderr_limit = u64::try_from(64 * 1024).expect("the limit fits in u64");
    CommandOutput::new(
        exit,
        CapturedStream::new(
            stdout.to_vec(),
            u64::try_from(stdout.len()).expect("the length fits in u64"),
            stdout_limit,
        ),
        CapturedStream::new(
            stderr.to_vec(),
            u64::try_from(stderr.len()).expect("the length fits in u64"),
            stderr_limit,
        ),
        Duration::from_millis(1),
    )
}

/// A successful metadata output.
fn metadata_output(document: &str) -> CommandOutput {
    output(ProcessExit::Code(0), document.as_bytes(), b"")
}

/// Run the adapter against the fake and return the result and recorded spec.
fn load_with(
    script: Script,
    anchor: &ManifestAnchor,
    env: &dyn EnvSource,
) -> (
    Result<WorkspaceSnapshot, MetadataError>,
    Option<CommandSpec>,
) {
    let recorded = Arc::new(Mutex::new(Vec::new()));
    let runner = RecordingRunner {
        recorded: Arc::clone(&recorded),
        script,
    };
    let source = CargoMetadataSource::new(runner, CargoProgram::from_env(env));
    let result = source.load(anchor);
    let spec = recorded
        .lock()
        .expect("the recording lock must not be poisoned")
        .first()
        .cloned();
    (result, spec)
}

/// A discovered anchor over `/ws/app`.
fn discover() -> ManifestAnchor {
    ManifestAnchor::Discover {
        start_dir: Utf8PathBuf::from("/ws/app"),
    }
}

/// Return the recorded argv as strings.
fn argv(spec: &CommandSpec) -> Vec<String> {
    spec.argv
        .iter()
        .map(|argument| argument.to_string_lossy().into_owned())
        .collect()
}

#[test]
fn the_invocation_contract_matches_the_decision() {
    let (result, spec) = load_with(
        Script::Output(metadata_output(VIRTUAL)),
        &discover(),
        &MapEnv::new(),
    );
    result.expect("the fixture document is valid");
    let recorded = spec.expect("the adapter must run one command");

    assert_eq!(
        recorded.argv,
        ["metadata", "--format-version=1", "--no-deps", "--offline"].map(std::ffi::OsString::from)
    );
    assert_eq!(recorded.program, PathBuf::from("cargo"));
    assert_eq!(recorded.current_dir, PathBuf::from("/ws/app"));
    assert_eq!(
        recorded.env,
        [("RUSTUP_AUTO_INSTALL", "0"), ("CARGO_TERM_COLOR", "never")].map(|(key, value)| (
            std::ffi::OsString::from(key),
            std::ffi::OsString::from(value)
        ))
    );
    assert_eq!(recorded.stdout, StreamLimit::fail(16 * 1024 * 1024));
    assert_eq!(recorded.stdout.policy, OverflowPolicy::Fail);
    assert_eq!(recorded.stderr, StreamLimit::truncate(64 * 1024));
    assert_eq!(recorded.stderr.policy, OverflowPolicy::Truncate);
    assert_eq!(recorded.deadline, Duration::from_secs(30));
}

#[test]
fn the_injected_cargo_program_is_used() {
    let env = MapEnv::new().with_var("CARGO", "/toolchains/stable/bin/cargo");
    let (result, spec) = load_with(Script::Output(metadata_output(VIRTUAL)), &discover(), &env);
    result.expect("the fixture document is valid");

    assert_eq!(
        spec.expect("the adapter must run one command").program,
        PathBuf::from("/toolchains/stable/bin/cargo")
    );
}

#[test]
fn an_explicit_manifest_is_validated_and_passed() {
    let directory = tempfile::tempdir().expect("a temporary directory must be created");
    let start_dir = Utf8PathBuf::from_path_buf(directory.path().to_path_buf())
        .expect("the temporary path is UTF-8");
    let capability =
        Dir::open_ambient_dir(&start_dir, ambient_authority()).expect("the directory opens");
    capability
        .create_dir("member")
        .expect("the member directory must be created");
    capability
        .write("member/Cargo.toml", b"[package]\nname = \"member\"\n")
        .expect("the manifest must be written");
    let anchor = ManifestAnchor::Explicit {
        start_dir: start_dir.clone(),
        manifest_path: Utf8PathBuf::from("member/Cargo.toml"),
    };

    let (result, spec) = load_with(
        Script::Output(metadata_output(VIRTUAL)),
        &anchor,
        &MapEnv::new(),
    );
    result.expect("the fixture document is valid");
    let arguments = argv(&spec.expect("the adapter must run one command"));

    assert_eq!(
        arguments,
        [
            String::from("metadata"),
            String::from("--format-version=1"),
            String::from("--no-deps"),
            String::from("--offline"),
            String::from("--manifest-path"),
            start_dir.join("member/Cargo.toml").to_string(),
        ]
    );
}

#[test]
fn a_missing_manifest_is_reported_before_cargo_runs() {
    let directory = tempfile::tempdir().expect("a temporary directory must be created");
    let start_dir = Utf8PathBuf::from_path_buf(directory.path().to_path_buf())
        .expect("the temporary path is UTF-8");
    let anchor = ManifestAnchor::Explicit {
        start_dir,
        manifest_path: Utf8PathBuf::from("missing/Cargo.toml"),
    };

    let (result, spec) = load_with(
        Script::Output(metadata_output(VIRTUAL)),
        &anchor,
        &MapEnv::new(),
    );
    let error = result.expect_err("the manifest does not exist");

    assert!(
        matches!(error, MetadataError::ManifestNotFound { .. }),
        "unexpected error: {error:?}"
    );
    assert!(spec.is_none(), "a rejected manifest must not start Cargo");
}

#[test]
fn a_manifest_with_the_wrong_name_is_rejected() {
    let directory = tempfile::tempdir().expect("a temporary directory must be created");
    let start_dir = Utf8PathBuf::from_path_buf(directory.path().to_path_buf())
        .expect("the temporary path is UTF-8");
    let anchor = ManifestAnchor::Explicit {
        start_dir,
        manifest_path: Utf8PathBuf::from("Other.toml"),
    };

    let (result, spec) = load_with(
        Script::Output(metadata_output(VIRTUAL)),
        &anchor,
        &MapEnv::new(),
    );
    let error = result.expect_err("the file name is wrong");

    assert!(
        matches!(error, MetadataError::ManifestInvalidName { .. }),
        "unexpected error: {error:?}"
    );
    assert!(spec.is_none(), "the manifest check must run first");
}

#[test]
fn non_utf8_stdout_is_metadata_invalid() {
    let (result, _) = load_with(
        Script::Output(output(ProcessExit::Code(0), NON_UTF8, b"")),
        &discover(),
        &MapEnv::new(),
    );
    let error = result.expect_err("the document is not UTF-8");

    assert!(
        matches!(
            error,
            MetadataError::CargoMetadataInvalid {
                reason: ref text
            } if text.contains("UTF-8")
        ),
        "unexpected error: {error:?}"
    );
}

#[test]
fn a_non_zero_exit_keeps_the_stderr_excerpt_and_exit_code() {
    let stderr = vec![b'e'; 5000];
    let (result, _) = load_with(
        Script::Output(output(ProcessExit::Code(101), b"", &stderr)),
        &discover(),
        &MapEnv::new(),
    );
    let error = result.expect_err("a non-zero exit is a project-state failure");

    let MetadataError::WorkspaceMetadataFailed(failure) = &error else {
        panic!("unexpected error: {error:?}");
    };
    assert_eq!(failure.exit_code, 101);
    assert_eq!(failure.stderr_excerpt.len(), 4096);
    assert!(!failure.stderr_truncated);
    let diagnostic = error.diagnostic();
    assert_eq!(diagnostic.code, DiagnosticCode::WorkspaceMetadataFailed);
    assert_eq!(
        diagnostic.arguments.get("cargo_exit_code"),
        Some(&serde_json::json!(101))
    );
}

#[test]
fn a_signalled_cargo_is_terminated() {
    let (result, _) = load_with(
        Script::Output(output(ProcessExit::Signal(9), b"", b"")),
        &discover(),
        &MapEnv::new(),
    );
    let error = result.expect_err("a signalled child has no result");

    assert!(
        matches!(error, MetadataError::CargoTerminated { signal: 9 }),
        "unexpected error: {error:?}"
    );
}

#[rstest]
#[case::spawn(ScriptError::Spawn, DiagnosticCode::CargoUnavailable)]
#[case::timed_out(ScriptError::TimedOut, DiagnosticCode::CargoTimedOut)]
#[case::stdout_limit(ScriptError::StdoutLimit, DiagnosticCode::CargoOutputLimit)]
#[case::streams_held_open(ScriptError::StreamsHeldOpen, DiagnosticCode::CargoTimedOut)]
#[case::io(ScriptError::Io, DiagnosticCode::CargoUnavailable)]
fn runner_failures_map_to_their_diagnostic_codes(
    #[case] script: ScriptError,
    #[case] expected: DiagnosticCode,
) {
    let (result, _) = load_with(Script::Fails(script), &discover(), &MapEnv::new());
    let error = result.expect_err("the scripted run fails");

    assert_eq!(
        error.diagnostic().code,
        expected,
        "unexpected mapping for {script:?}"
    );
}

#[test]
fn a_valid_document_becomes_the_workspace_snapshot() {
    let (result, _) = load_with(
        Script::Output(metadata_output(VIRTUAL)),
        &discover(),
        &MapEnv::new(),
    );
    let snapshot = result.expect("the fixture document is valid");

    assert_eq!(
        snapshot
            .members()
            .iter()
            .map(|member| member.name().as_str())
            .collect::<Vec<_>>(),
        ["app", "foo", "foo-bar", "foo_bar"]
    );
    assert_eq!(snapshot.root(), camino::Utf8Path::new("/fixture"));
}

#[test]
fn stderr_truncation_facts_are_kept_on_the_snapshot() {
    let mut output = metadata_output(VIRTUAL);
    output.stderr = CapturedStream::new(vec![b'x'; 64], 70_000, 64);
    assert!(output.stderr.truncated, "the fixture must be truncated");

    let (result, _) = load_with(Script::Output(output), &discover(), &MapEnv::new());
    let snapshot = result.expect("the fixture document is valid");

    assert!(snapshot.stderr_truncated());
    assert_eq!(snapshot.stderr_bytes_seen(), 70_000);
}
