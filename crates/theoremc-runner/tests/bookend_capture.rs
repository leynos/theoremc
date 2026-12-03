//! Real-child tests for bookend capture through [`SystemCommandRunner`].
//!
//! The capture kernel is proved and property-tested in isolation; these cases
//! exercise the boundary a provider actually sees: a real child writes to both
//! pipes, and each capture must contain its own stream's head and tail with no
//! marker from the other stream.
//!
//! [`SystemCommandRunner`]: theoremc_runner::SystemCommandRunner

#![cfg(unix)]

use std::time::Duration;

use theoremc_runner::{
    CommandRequest, CommandRunner, CommandSpec, StreamLimit, SystemCommandRunner,
};

/// Build a `/bin/sh` spec with a bound generous enough for a loaded host.
fn shell(script: &str) -> CommandSpec {
    CommandSpec::new("/bin/sh", ["-c", script], "/tmp").with_deadline(Duration::from_secs(10))
}

/// A script that writes exactly 4,096 bytes to each stream for a 16-byte
/// bookend: eight marker bytes, 4,080 filler bytes, then an eight-byte marker.
const OVER_LONG: &str = concat!(
    "printf 'OUT-HEAD'; yes out | head -c 4080; printf 'OUT-TAIL'; ",
    "printf 'ERR-HEAD' >&2; yes err | head -c 4080 >&2; printf 'ERR-TAIL' >&2",
);

#[test]
fn bookend_capture_keeps_both_ends_of_an_over_long_stream() {
    let spec = shell(OVER_LONG)
        .with_stdout(StreamLimit::bookend(16, 16))
        .with_stderr(StreamLimit::bookend(16, 16));

    let output = SystemCommandRunner
        .run(&CommandRequest::new(&spec))
        .expect("the marker script must succeed");

    for (stream, head_marker, tail_marker) in [
        (
            &output.stdout,
            b"OUT-HEAD".as_slice(),
            b"OUT-TAIL".as_slice(),
        ),
        (
            &output.stderr,
            b"ERR-HEAD".as_slice(),
            b"ERR-TAIL".as_slice(),
        ),
    ] {
        assert_eq!(stream.bytes_seen, 4096, "the child writes 4,096 bytes");
        assert_eq!(stream.bytes_retained, 32, "a bookend retains both ends");
        assert_eq!(stream.limit_bytes, 32, "the combined limit is the bound");
        assert!(stream.truncated, "a 4,096-byte stream exceeds 32 bytes");
        assert_eq!(
            stream.head().len(),
            16,
            "the retained head must fill its share"
        );
        assert_eq!(
            stream.tail().len(),
            16,
            "the retained tail must fill its share"
        );
        assert!(
            stream.head().starts_with(head_marker),
            "the head must start with its stream's head marker"
        );
        assert!(
            stream.tail().ends_with(tail_marker),
            "the tail must end with its stream's tail marker"
        );
    }

    assert!(
        !output
            .stdout
            .bytes
            .windows(4)
            .any(|window| window == b"ERR-"),
        "stdout must contain no stderr marker"
    );
    assert!(
        !output
            .stderr
            .bytes
            .windows(4)
            .any(|window| window == b"OUT-"),
        "stderr must contain no stdout marker"
    );
}

#[test]
fn bookend_capture_keeps_a_stream_that_fits_whole() {
    let spec = shell("printf 'OUT'; printf 'ERR' >&2")
        .with_stdout(StreamLimit::bookend(16, 16))
        .with_stderr(StreamLimit::bookend(16, 16));

    let output = SystemCommandRunner
        .run(&CommandRequest::new(&spec))
        .expect("the short script must succeed");

    assert_eq!(output.stdout.bytes_seen, 3, "stdout produced three bytes");
    assert_eq!(output.stdout.bytes, b"OUT", "stdout is retained whole");
    assert_eq!(
        output.stdout.head(),
        b"OUT",
        "a short stream is entirely head"
    );
    assert!(
        output.stdout.tail().is_empty(),
        "a short stream has no tail"
    );
    assert!(!output.stdout.truncated, "a short stream is not truncated");
    assert_eq!(output.stderr.bytes, b"ERR", "stderr is retained whole");
    assert!(!output.stderr.truncated, "a short stderr is not truncated");
}

#[test]
fn an_over_long_stdout_keeps_its_ends_while_stderr_fits_whole() {
    let spec = shell(concat!(
        "printf 'OUT-HEAD'; yes out | head -c 4080; printf 'OUT-TAIL'; ",
        "printf 'ERR-SHORT' >&2",
    ))
    .with_stdout(StreamLimit::bookend(16, 16))
    .with_stderr(StreamLimit::bookend(16, 16));

    let output = SystemCommandRunner
        .run(&CommandRequest::new(&spec))
        .expect("the asymmetric script must succeed");

    assert_eq!(
        output.stdout.bytes_seen, 4096,
        "stdout is the stream that overflows"
    );
    assert!(output.stdout.truncated, "stdout must be truncated");
    assert_eq!(output.stdout.bytes_retained, 32, "stdout keeps both ends");
    assert!(
        output.stdout.head().starts_with(b"OUT-HEAD"),
        "stdout keeps its head marker"
    );
    assert!(
        output.stdout.tail().ends_with(b"OUT-TAIL"),
        "stdout keeps its tail marker"
    );
    assert_eq!(
        output.stderr.bytes, b"ERR-SHORT",
        "a short stderr is retained whole"
    );
    assert_eq!(
        output.stderr.bytes_seen, 9,
        "a short stderr counts only its bytes"
    );
    assert!(!output.stderr.truncated, "a short stderr is not truncated");
    assert!(
        output.stderr.tail().is_empty(),
        "a short stderr is entirely head"
    );
}

#[test]
fn an_over_long_stderr_keeps_its_ends_while_stdout_fits_whole() {
    let spec = shell(concat!(
        "printf 'OUT-SHORT'; ",
        "printf 'ERR-HEAD' >&2; yes err | head -c 4080 >&2; printf 'ERR-TAIL' >&2",
    ))
    .with_stdout(StreamLimit::bookend(16, 16))
    .with_stderr(StreamLimit::bookend(16, 16));

    let output = SystemCommandRunner
        .run(&CommandRequest::new(&spec))
        .expect("the asymmetric script must succeed");

    assert_eq!(
        output.stderr.bytes_seen, 4096,
        "stderr is the stream that overflows"
    );
    assert!(output.stderr.truncated, "stderr must be truncated");
    assert_eq!(output.stderr.bytes_retained, 32, "stderr keeps both ends");
    assert!(
        output.stderr.head().starts_with(b"ERR-HEAD"),
        "stderr keeps its head marker"
    );
    assert!(
        output.stderr.tail().ends_with(b"ERR-TAIL"),
        "stderr keeps its tail marker"
    );
    assert_eq!(
        output.stdout.bytes, b"OUT-SHORT",
        "a short stdout is retained whole"
    );
    assert_eq!(
        output.stdout.bytes_seen, 9,
        "a short stdout counts only its bytes"
    );
    assert!(!output.stdout.truncated, "a short stdout is not truncated");
    assert!(
        output.stdout.tail().is_empty(),
        "a short stdout is entirely head"
    );
}
