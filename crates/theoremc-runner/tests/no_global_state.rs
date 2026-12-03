//! Fitness test for the runner's no-process-global-state rule.
//!
//! The crate must not read or mutate the process environment, change the
//! current directory, or hold process-wide mutable state, and provider code
//! must not reach the process or system adapter directly. The test reads the
//! crate's `src` through `cap_std`, ignores the `*_tests.rs` modules, and
//! strips comments before matching.

use cap_std::{ambient_authority, fs::Dir};

mod support;

use support::fixture;

/// Tokens no production module may contain.
const FORBIDDEN: [&str; 6] = [
    "std::env",
    "set_current_dir",
    "static mut",
    "thread_local!",
    "OnceLock",
    "LazyLock",
];

/// Direct process construction outside the system adapter.
const PROCESS_COMMAND: &str = "std::process::Command";

/// Every Rust source under `src`, as `(relative path, text)`.
fn rust_sources(directory: &Dir, prefix: &str) -> Vec<(String, String)> {
    let mut sources = Vec::new();
    let entries = fixture(directory.entries(), "the source directory must be readable");
    for entry_result in entries {
        let entry = fixture(entry_result, "a directory entry must be readable");
        let file_name_os = entry.file_name();
        let file_name = file_name_os.to_string_lossy();
        let relative = format!("{prefix}{file_name}");
        let file_type = fixture(entry.file_type(), "the entry type must be readable");
        if file_type.is_dir() {
            let child = fixture(
                directory.open_dir(file_name.as_ref()),
                "a source subdirectory must open",
            );
            sources.extend(rust_sources(&child, &format!("{relative}/")));
        } else if file_name.ends_with(".rs") && !file_name.ends_with("_tests.rs") {
            let text = fixture(
                directory.read_to_string(file_name.as_ref()),
                "a source file must be readable",
            );
            sources.push((relative, text));
        }
    }
    sources
}

/// Remove line comments so documentation cannot trip a token check.
fn without_comments(text: &str) -> String {
    text.lines()
        .map(|line| line.split("//").next().unwrap_or_default())
        .collect::<Vec<_>>()
        .join("\n")
}

/// Assert that one file contains no forbidden token.
fn check_forbidden_tokens(path: &str, code: &str) {
    for token in FORBIDDEN {
        assert!(!code.contains(token), "{path} must not contain {token}");
    }
}

/// Assert that only the system adapter constructs a process.
fn check_process_construction(path: &str, code: &str) {
    if path != "system.rs" {
        assert!(
            !code.contains(PROCESS_COMMAND),
            "{path} must not construct a process directly"
        );
    }
}

/// Assert that provider code does not reach the process or system adapter.
fn check_provider_boundary(path: &str, code: &str) {
    if path.starts_with("backend/") || path.starts_with("test_support/") {
        for forbidden in ["std::process", "crate::system"] {
            assert!(!code.contains(forbidden), "{path} must not use {forbidden}");
        }
    }
}

#[test]
fn the_runner_holds_no_process_global_state() {
    let root = fixture(
        Dir::open_ambient_dir(env!("CARGO_MANIFEST_DIR"), ambient_authority()),
        "the crate directory must open",
    );
    let source_root = fixture(root.open_dir("src"), "the src directory must open");
    let sources = rust_sources(&source_root, "");
    assert!(
        !sources.is_empty(),
        "the fitness test must read some sources"
    );

    for (path, text) in &sources {
        let code = without_comments(text);
        check_forbidden_tokens(path, &code);
        check_process_construction(path, &code);
        check_provider_boundary(path, &code);
    }
}
