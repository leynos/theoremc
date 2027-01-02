//! Property checks for the public suite preparation boundary.

use std::collections::BTreeSet;

use camino::Utf8Path;
use cap_std::{ambient_authority, fs_utf8::Dir};
use proptest::prelude::*;

/// Persists counterexamples beside this crate's integration tests.
fn property_runner(cases: u32) -> proptest::test_runner::TestRunner {
    proptest::test_runner::TestRunner::new(ProptestConfig {
        cases,
        failure_persistence: Some(Box::new(
            proptest::test_runner::FileFailurePersistence::Direct(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/proptest-regressions/prepare_properties.txt"
            )),
        )),
        ..ProptestConfig::default()
    })
}

fn segments(path: &str) -> Vec<String> {
    path.split('/').map(str::to_owned).collect()
}

#[test]
fn named_paths_pin_segment_ordering() {
    let temp = tempfile::tempdir().expect("named ordering fixture operation succeeds");
    let path = Utf8Path::from_path(temp.path()).expect("ordering fixture path is UTF-8");
    let root = Dir::open_ambient_dir(path, ambient_authority())
        .expect("named ordering fixture operation succeeds");
    for theorem in [
        "theorems/a b.theorem",
        "theorems/a-b.theorem",
        "theorems/a/x.theorem",
    ] {
        if let Some(parent) = Utf8Path::new(theorem).parent() {
            root.create_dir_all(parent)
                .expect("named ordering fixture operation succeeds");
        }
        root.write(theorem, "document")
            .expect("named ordering fixture operation succeeds");
    }
    let prepared =
        theoremc_build::prepare_suite(&root).expect("named ordering fixture operation succeeds");
    let actual: Vec<_> = prepared.theorem_files().map(Utf8Path::as_str).collect();
    assert_eq!(
        actual,
        [
            "theorems/a/x.theorem",
            "theorems/a b.theorem",
            "theorems/a-b.theorem",
        ],
        "path ordering compares segments before later separators"
    );
}

/// Generate each theorem's name, nesting depth and creation priority together.
type Input = (String, u8, u8);

/// Build the directory tree in generated order and retain the independent model.
fn populate(root: &Dir, inputs: &[Input]) -> std::io::Result<BTreeSet<Vec<String>>> {
    let mut expected = BTreeSet::new();
    let mut order: Vec<_> = inputs.iter().enumerate().collect();
    order.sort_by_key(|(_, (_, _, priority))| *priority);
    for (index, (name, depth, _)) in order {
        let mut path = vec!["theorems".to_owned()];
        path.extend((0..*depth).map(|part| format!("dir{part}")));
        root.create_dir_all(path.join("/"))?;
        path.push(format!("file-{name}-{index}.theorem"));
        root.write(path.join("/"), "document")?;
        expected.insert(path);
    }
    Ok(expected)
}

/// Parse every emitted invocation independently of the production renderer.
fn parse_paths(source: &str) -> Result<Vec<Vec<String>>, TestCaseError> {
    let parsed = syn::parse_file(source).map_err(|error| TestCaseError::fail(error.to_string()))?;
    let mut paths = Vec::new();
    for item in parsed.items {
        let syn::Item::Macro(invocation) = item else {
            return Err(TestCaseError::fail("expected a theorem_file! invocation"));
        };
        prop_assert!(
            invocation.mac.path.is_ident("theorem_file"),
            "unexpected macro"
        );
        let literal = syn::parse2::<syn::LitStr>(invocation.mac.tokens)
            .map_err(|error| TestCaseError::fail(error.to_string()))?;
        paths.push(segments(&literal.value()));
    }
    Ok(paths)
}

/// Classify actual trees and check ordering, rendering and presence together.
#[test]
fn prepared_suite_matches_segment_order_oracle() {
    let counts = std::cell::RefCell::new([0usize; 4]);
    let input = (
        "[-a-zA-Z0-9._é中][-a-zA-Z0-9._ é中]{0,6}[-a-zA-Z0-9._é中]",
        0u8..3,
        any::<u8>(),
    );
    let strategy = prop_oneof![
        Just((false, Vec::new())),
        Just((true, Vec::new())),
        prop::collection::vec(input, 1..=12).prop_map(|files| (false, files)),
    ];
    property_runner(256)
        .run(&strategy, |(directories_only, files)| {
            let temp = tempfile::tempdir()?;
            let root_path = Utf8Path::from_path(temp.path())
                .ok_or_else(|| TestCaseError::fail("temporary root must be UTF-8"))?;
            let root = Dir::open_ambient_dir(root_path, ambient_authority())?;
            root.create_dir_all(if directories_only {
                "theorems/empty/nested"
            } else {
                "theorems"
            })?;
            let expected = populate(&root, &files)?;
            let prepared = theoremc_build::prepare_suite(&root)?;
            let actual = parse_paths(prepared.contents())?;
            prop_assert_eq!(
                prepared.has_theorems(),
                !expected.is_empty(),
                "presence matches discovery"
            );
            if expected.is_empty() {
                prop_assert_eq!(prepared.contents(), "\n", "empty suite is one newline");
            }
            prop_assert!(
                prepared
                    .rerun_paths()
                    .all(|path| !path.as_str().contains('\\')),
                "use forward slashes"
            );
            let [empty, dirs, populated, nested] = &mut *counts.borrow_mut();
            *empty += usize::from(expected.is_empty() && !directories_only);
            *dirs += usize::from(directories_only);
            *populated += usize::from(!expected.is_empty());
            *nested += usize::from(expected.iter().any(|path| path.len() > 2));
            prop_assert_eq!(
                actual,
                expected.into_iter().collect::<Vec<_>>(),
                "segment order differs"
            );
            Ok(())
        })
        .expect("generated preparation obeys the segment model");
    let classes = counts.into_inner();
    assert!(
        classes.iter().all(|count| *count > 0),
        "empty, directories-only, file and nested trees must occur: {classes:?}"
    );
    std::io::Write::write_fmt(
        &mut std::io::stderr().lock(),
        format_args!("empty, directories-only, file and nested trees: {classes:?}\n"),
    )
    .expect("write generated tree classification diagnostics");
}

/// Unix permits trailing spaces and line feeds in directory names.
/// Generated unusual directory names keep theorem presence and root coverage.
#[cfg(unix)]
#[test]
fn generated_unrepresentable_watches_are_visible() {
    let mut runner = property_runner(64);
    let unsafe_count = std::cell::Cell::new(0usize);
    runner
        .run(&(0u8..3), |kind| {
            let name = match kind {
                0 => "safe",
                1 => "trailing ",
                _ => "x\ncargo::rustc-cfg=injected",
            };
            let temp = tempfile::tempdir().map_err(|e| TestCaseError::fail(e.to_string()))?;
            let path = Utf8Path::from_path(temp.path())
                .ok_or_else(|| TestCaseError::fail("UTF-8 root"))?;
            let root = Dir::open_ambient_dir(path, ambient_authority())
                .map_err(|e| TestCaseError::fail(e.to_string()))?;
            let parent = format!("theorems/{name}");
            root.create_dir_all(&parent)
                .map_err(|e| TestCaseError::fail(e.to_string()))?;
            root.write(format!("{parent}/one.theorem"), "")
                .map_err(|e| TestCaseError::fail(e.to_string()))?;
            let prepared = theoremc_build::prepare_suite(&root)
                .map_err(|e| TestCaseError::fail(e.to_string()))?;
            prop_assert!(
                prepared.has_theorems(),
                "unusual directory still contributes a theorem"
            );
            let directives = prepared.cargo_directives();
            let lines: Vec<_> = directives.lines().collect();
            prop_assert!(
                lines.contains(&"cargo::rerun-if-changed=theorems"),
                "root watch covers omitted paths"
            );
            prop_assert!(
                lines
                    .iter()
                    .all(|line| !line.contains('\n') && !line.contains('\r')),
                "directives are single lines"
            );
            let warnings = lines
                .iter()
                .filter(|line| line.starts_with("cargo::warning=build.unwatched_path:"))
                .count();
            if kind != 0 {
                unsafe_count.set(unsafe_count.get() + 1);
                prop_assert!(warnings > 0, "unrepresentable watch warns");
            } else {
                prop_assert_eq!(warnings, 0, "ordinary paths have exact watches");
            }
            Ok(())
        })
        .expect("generated watch coverage obeys Cargo protocol");
    assert!(
        unsafe_count.get() > 0,
        "unsafe path cases must occur in the generated trees"
    );
}
