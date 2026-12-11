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
const PROCESS_COMMAND: &str = "process::Command";

/// One production source file.
struct Source<'a> {
    /// The file's path relative to `src`.
    path: &'a str,
    /// The file's text without comments.
    code: &'a str,
}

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
fn check_forbidden_tokens(source: &Source<'_>) {
    for token in FORBIDDEN {
        assert!(
            !source.code.contains(token),
            "{} must not contain {token}",
            source.path
        );
    }
}

/// Normalize an import or call so grouped braces and whitespace do not hide a
/// path.
fn normalized(code: &str) -> String {
    code.chars()
        .filter(|character| !character.is_whitespace() && *character != '{' && *character != '}')
        .collect()
}

/// Return the alias an import binds to the `process` module, if any.
fn process_alias(source: &Source<'_>) -> Option<String> {
    let normalized = normalized(source.code);
    let (_, rest) = normalized.split_once("processas")?;
    let alias: String = rest
        .chars()
        .take_while(|character| character.is_alphanumeric() || *character == '_')
        .collect();
    (!alias.is_empty()).then_some(alias)
}

/// Return whether an aliased process import constructs a command.
fn aliased_process_call(source: &Source<'_>) -> bool {
    let normalized = normalized(source.code);
    process_alias(source).is_some_and(|alias| normalized.contains(&format!("{alias}::Command")))
}

/// Return the process construction a file contains, unless it is the adapter.
fn process_violation(source: &Source<'_>) -> Option<&'static str> {
    if source.path == "system.rs" {
        return None;
    }
    let direct = normalized(source.code).contains(PROCESS_COMMAND);
    (direct || aliased_process_call(source)).then_some(PROCESS_COMMAND)
}

/// Return the forbidden adapter path provider code contains.
fn provider_boundary_violation(source: &Source<'_>) -> Option<&'static str> {
    if source.path.starts_with("backend/") || source.path.starts_with("test_support/") {
        let code = normalized(source.code);
        ["std::process", "process::", "crate::system"]
            .into_iter()
            .find(|forbidden| code.contains(forbidden))
    } else {
        None
    }
}

/// Assert that only the system adapter constructs a process.
fn check_process_construction(source: &Source<'_>) {
    assert!(
        process_violation(source).is_none(),
        "{} must not construct a process directly",
        source.path
    );
}

/// Assert that provider code does not reach the process or system adapter.
fn check_provider_boundary(source: &Source<'_>) {
    assert!(
        provider_boundary_violation(source).is_none(),
        "{} must not reach the process or system adapter",
        source.path
    );
}

/// Assert that provider code cannot reach process construction.
fn assert_process_rejected(source: &Source<'_>) {
    assert!(
        process_violation(source).is_some(),
        "a process access must be rejected: {}",
        source.code
    );
}

/// A provider source with one process access.
const fn process_source(code: &'static str) -> Source<'static> {
    Source {
        path: "backend/probe.rs",
        code,
    }
}

#[test]
fn grouped_process_imports_are_rejected() {
    assert_process_rejected(&process_source(
        "use std::{process::Command}; Command::new(\"probe\").output();",
    ));
}

#[test]
fn aliased_process_imports_are_rejected() {
    assert_process_rejected(&process_source(
        "use std::{process as proc}; proc::Command::new(\"probe\").output();",
    ));
}

#[test]
fn fully_qualified_process_calls_are_rejected() {
    assert_process_rejected(&process_source(
        "std::process::Command::new(\"probe\").output();",
    ));
}

#[test]
fn the_system_adapter_may_construct_a_process() {
    let source = Source {
        path: "system.rs",
        code: "std::process::Command::new(\"probe\");",
    };
    assert!(
        process_violation(&source).is_none(),
        "the system adapter owns process construction"
    );
}

#[test]
fn provider_code_may_not_import_the_process_module() {
    let backend = Source {
        path: "backend/probe.rs",
        code: "use std::process;",
    };
    assert!(
        provider_boundary_violation(&backend).is_some(),
        "provider code must not import the process module"
    );
    let support = Source {
        path: "test_support/probe.rs",
        code: "crate::system::run();",
    };
    assert!(
        provider_boundary_violation(&support).is_some(),
        "test support must not reach the system adapter"
    );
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
        let source = Source { path, code: &code };
        check_forbidden_tokens(&source);
        check_process_construction(&source);
        check_provider_boundary(&source);
    }
}
