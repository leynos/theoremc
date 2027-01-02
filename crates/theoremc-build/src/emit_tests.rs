//! Tests output ordering and fallible Cargo composition without ambient mutation.
use super::*;
use crate::BuildDiagnosticCode;
use camino::Utf8PathBuf;
use rstest::rstest;
/// Retain the temporary directory alongside its capability and Cargo paths.
type Fixture = (tempfile::TempDir, Dir, BuildScriptContext);

/// Context and capability share one temporary root.
#[rstest::fixture]
fn sandbox() -> Fixture {
    let temp = tempfile::tempdir().expect("temporary root");
    let path = Utf8PathBuf::from_path_buf(temp.path().to_path_buf()).expect("UTF-8 root");
    let root = Dir::open_ambient_dir(&path, ambient_authority()).expect("root capability");
    root.create_dir("out").expect("output directory");
    let context = BuildScriptContext::new(path.clone(), path.join("out"));
    (temp, root, context)
}
#[rstest]
#[case(false)]
#[case(true)]
fn late_failure_emits_only_error(sandbox: Fixture, #[case] root_file: bool) {
    let (_temp, root, context) = sandbox;
    if root_file {
        root.write("theorems", "").expect("file root");
    } else {
        root.create_dir("out/theorem_suite.rs")
            .expect("blocked destination");
    }
    let mut bytes = Vec::new();
    assert_eq!(
        run_build_script(Ok(context), &mut bytes),
        RunStatus::Failure,
        "invalid tree or output fails"
    );
    let output = String::from_utf8(bytes).expect("UTF-8 output");
    assert_eq!(
        output.lines().count(),
        1,
        "failure has exactly one directive: {output}"
    );
    assert!(
        output.starts_with("cargo::error=build."),
        "classified failure: {output}"
    );
}
#[rstest]
fn success_emits_expected_root_watch(sandbox: Fixture) {
    let (_temp, _root, context) = sandbox;
    let mut bytes = Vec::new();
    assert_eq!(
        run_build_script(Ok(context), &mut bytes),
        RunStatus::Success,
        "empty crate succeeds"
    );
    assert_eq!(
        String::from_utf8(bytes).expect("UTF-8"),
        "cargo::rustc-check-cfg=cfg(theoremc_has_theorems)\ncargo::rerun-if-changed=theorems\n",
        "empty success block"
    );
}
#[test]
fn missing_environment_is_one_error() {
    let mut bytes = Vec::new();
    let context = BuildScriptContext::from_lookup(|_| Err(std::env::VarError::NotPresent));
    assert_eq!(
        run_build_script(context, &mut bytes),
        RunStatus::Failure,
        "missing environment fails"
    );
    assert!(
        String::from_utf8(bytes)
            .expect("UTF-8")
            .starts_with(&format!(
                "cargo::error={}",
                BuildDiagnosticCode::MissingEnvironment
            )),
        "missing environment code"
    );
}
/// Writer failures are distinct from a service failure for stderr fallback.
#[rstest]
fn failing_writer_returns_output_failure(sandbox: Fixture) {
    struct Broken;
    impl Write for Broken {
        fn write(&mut self, _: &[u8]) -> io::Result<usize> {
            Err(io::Error::other("broken"))
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }
    let (_temp, _root, context) = sandbox;
    assert_eq!(
        run_build_script(Ok(context), &mut Broken),
        RunStatus::OutputFailure,
        "broken stdout has its own outcome"
    );
}
/// Every materialized corpus case composes the direct service into the boundary.
#[cfg(feature = "test-support")]
#[test]
fn corpus_matches_the_boundary() {
    for case in crate::test_support::CORPUS {
        let (_temp, root, context) = sandbox::default();
        crate::test_support::materialize(case, &root).expect("materialize corpus");
        let mut bytes = Vec::new();
        let status = run_build_script(Ok(context), &mut bytes);
        let output = String::from_utf8(bytes).expect("UTF-8 block");
        if case.directives.is_empty() {
            assert_eq!(status, RunStatus::Failure, "invalid case {}", case.name);
            assert_eq!(output.lines().count(), 1, "failure block {}", case.name);
        } else {
            assert_eq!(status, RunStatus::Success, "successful case {}", case.name);
            assert_eq!(
                output.lines().collect::<Vec<_>>(),
                case.directives,
                "boundary corpus {}",
                case.name
            );
        }
    }
}
/// Flush is part of the output contract even when all bytes were accepted.
#[rstest]
fn failing_flush_returns_output_failure(sandbox: Fixture) {
    struct NoFlush(Vec<u8>);
    impl Write for NoFlush {
        fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
            self.0.extend_from_slice(bytes);
            Ok(bytes.len())
        }
        fn flush(&mut self) -> io::Result<()> {
            Err(io::Error::other("flush failed"))
        }
    }
    let (_temp, _root, context) = sandbox;
    let mut writer = NoFlush(Vec::new());
    assert_eq!(
        run_build_script(Ok(context), &mut writer),
        RunStatus::OutputFailure,
        "flush failure is propagated"
    );
    assert!(
        !writer.0.is_empty(),
        "failure occurs after output bytes were accepted"
    );
}
/// Opening the output capability fails before any successful directives escape.
#[rstest]
fn inaccessible_output_has_one_classified_error(sandbox: Fixture) {
    let (_temp, root, context) = sandbox;
    root.remove_dir("out").expect("remove output precondition");
    let mut bytes = Vec::new();
    assert_eq!(
        run_build_script(Ok(context), &mut bytes),
        RunStatus::Failure,
        "missing output fails"
    );
    let block = String::from_utf8(bytes).expect("UTF-8 response");
    assert_eq!(block.lines().count(), 1, "one error line");
    assert!(
        block.starts_with("cargo::error=build.open_directory:"),
        "opening error is classified: {block}"
    );
}
/// The complete response is handed to the sink once and flushed once.
#[rstest]
fn success_uses_one_write_and_flush(sandbox: Fixture) {
    #[derive(Default)]
    struct Recorded {
        writes: usize,
        flushes: usize,
        bytes: Vec<u8>,
    }
    impl Write for Recorded {
        fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
            self.writes += 1;
            self.bytes.extend_from_slice(bytes);
            Ok(bytes.len())
        }
        fn flush(&mut self) -> io::Result<()> {
            self.flushes += 1;
            Ok(())
        }
    }
    let (_temp, _root, context) = sandbox;
    let mut sink = Recorded::default();
    assert_eq!(
        run_build_script(Ok(context), &mut sink),
        RunStatus::Success,
        "successful response"
    );
    assert_eq!(
        (sink.writes, sink.flushes),
        (1, 1),
        "the complete block is written and flushed once"
    );
}
/// Non-Unicode Cargo paths are classified by the runner before any I/O.
#[cfg(unix)]
#[test]
fn non_utf8_environment_is_one_error() {
    use std::os::unix::ffi::OsStringExt;
    let mut bytes = Vec::new();
    let context = BuildScriptContext::from_lookup(|_| {
        Err(std::env::VarError::NotUnicode(
            std::ffi::OsString::from_vec(vec![0xff]),
        ))
    });
    assert_eq!(
        run_build_script(context, &mut bytes),
        RunStatus::Failure,
        "non-Unicode paths fail the runner"
    );
    let block = String::from_utf8(bytes).expect("UTF-8 response");
    assert_eq!(block.lines().count(), 1, "one classified error line");
    assert!(
        block.starts_with("cargo::error=build.non_utf8_environment:"),
        "non-Unicode environment code: {block}"
    );
}
