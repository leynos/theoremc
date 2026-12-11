//! Unit tests for deterministic theorem-file macro expansion.
//!
//! These tests exercise the private expansion pipeline in `lib.rs` directly,
//! using `tests_support.rs` for temporary theorem fixtures and golden token
//! rendering. The separate trybuild suite covers public compiler diagnostics;
//! this module concentrates on internal expansion shape, ordering, and
//! harness metadata before those tokens reach rustc.

use super::error::MacroExpansionError;
use super::expand_theorem_file_at;
use super::query::{generated_harnesses, manifest_dir_from_reader};
use super::tests_support::{
    TheoremFixture, TheoremSpec, assert_expansion_is_stable, assert_single_theorem_expansion,
    expand_fixture, expected_expansion_with_unwinds, make_single_theorem_fixture, redact_hashes,
    temp_fixture_dir, write_fixture,
};
use camino::Utf8Path;
use googletest::prelude::*;
use indexmap::IndexMap;
use proptest::prelude::{prop, prop_assert_eq, proptest};
use proptest::{prop_assert, prop_assume};
use theoremc_core::{
    mangle::mangle_theorem_harness,
    schema::{
        Assertion, Evidence, KaniEvidence, KaniExpectation, TheoremDoc, TheoremName, TheoremValue,
        WitnessCheck,
    },
};

#[test]
fn single_document_expansion_matches_expected_shape() -> Result<(), Box<dyn std::error::Error>> {
    assert_single_theorem_expansion(
        Utf8Path::new("theorems/single.theorem"),
        &TheoremSpec {
            name: "Smoke",
            about: "Macro smoke test",
        },
    )
}

#[test]
fn multi_document_expansion_preserves_document_order() -> Result<(), Box<dyn std::error::Error>> {
    let path = Utf8Path::new("theorems/multi.theorem");
    let theorem = concat!(
        "Theorem: FirstMacro\n",
        "About: First theorem\n",
        "Witness:\n",
        "  - cover: \"true\"\n",
        "    because: \"reachable\"\n",
        "Prove:\n",
        "  - assert: \"true\"\n",
        "    because: \"trivial\"\n",
        "Evidence:\n",
        "  kani:\n",
        "    unwind: 1\n",
        "    expect: SUCCESS\n",
        "---\n",
        "Theorem: SecondMacro\n",
        "About: Second theorem\n",
        "Witness:\n",
        "  - cover: \"true\"\n",
        "    because: \"reachable\"\n",
        "Prove:\n",
        "  - assert: \"true\"\n",
        "    because: \"trivial\"\n",
        "Evidence:\n",
        "  kani:\n",
        "    unwind: 3\n",
        "    expect: SUCCESS\n",
    );

    let actual = expand_fixture(path, &TheoremFixture(theorem.to_owned()))?;
    let expected = expected_expansion_with_unwinds(path, &["FirstMacro", "SecondMacro"], &[1, 3]);
    assert_that!(actual.as_str(), eq(expected.as_str()));
    Ok(())
}

#[test]
fn nested_path_expansion_uses_stable_module_mangling() -> Result<(), Box<dyn std::error::Error>> {
    assert_single_theorem_expansion(
        Utf8Path::new("theorems/Nested Path/HTTP-2.theorem"),
        &TheoremSpec {
            name: "HTTP2StreamID",
            about: "Path mangling coverage",
        },
    )
}

#[test]
fn expansion_is_stable_for_repeat_calls() -> Result<(), Box<dyn std::error::Error>> {
    let fixture = make_single_theorem_fixture(&TheoremSpec {
        name: "RepeatableMacro",
        about: "Repeatability test",
    });
    assert_expansion_is_stable(Utf8Path::new("theorems/repeat.theorem"), &fixture)
}

#[test]
fn manifest_dir_from_env_reports_missing_manifest_dir() {
    let error = manifest_dir_from_reader(|_| Err(std::env::VarError::NotPresent))
        .expect_err("missing CARGO_MANIFEST_DIR should return an error");

    assert!(
        matches!(error, MacroExpansionError::MissingManifestDir),
        "a missing variable should map to MissingManifestDir, got: {error:?}"
    );
}

/// Builds an `OsString` that holds bytes which are not valid Unicode.
///
/// `OsString::from` only ever produces Unicode payloads, so each platform's
/// byte-oriented constructor is used instead: an invalid UTF-8 byte on Unix
/// and an unpaired surrogate on Windows.
#[cfg(any(unix, windows))]
fn non_unicode_os_string() -> std::ffi::OsString {
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStringExt;
        std::ffi::OsString::from_vec(vec![b'x', 0x80])
    }
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStringExt;
        std::ffi::OsString::from_wide(&[0x0061, 0xD800])
    }
}

<<<<<<< ours — function `manifest_dir_from_env_reports_a_non_unicode_manifest_dir` (S+F, confidence: low)
#[cfg(any(unix, windows))]
#[test]
fn manifest_dir_from_env_reports_a_non_unicode_manifest_dir() {
    // A non-UTF-8 value is a distinct `VarError` variant, and the production
    // seam must treat it exactly like an absent variable rather than panic or
    // invent a path.
    let payload = non_unicode_os_string();
    assert!(
        payload.to_str().is_none(),
        "the fixture payload must not be valid Unicode"
    );
    let error = manifest_dir_from_reader(|_| Err(std::env::VarError::NotUnicode(payload)))
        .expect_err("a non-UTF-8 CARGO_MANIFEST_DIR should return an error");

    assert!(
        matches!(error, MacroExpansionError::MissingManifestDir),
        "a non-UTF-8 value should map to MissingManifestDir, got: {error:?}"
=======
/// A non-Unicode value is still a failed lookup, and the caller cannot act on
/// it differently from an absent variable.
#[test]
fn manifest_dir_from_env_reports_a_non_unicode_manifest_dir() {
    let error = manifest_dir_from_reader(|_| {
        Err(std::env::VarError::NotUnicode(std::ffi::OsString::from(
            "not utf-8",
        )))
    })
    .expect_err("a non-Unicode CARGO_MANIFEST_DIR should return an error");

    assert!(
        matches!(error, MacroExpansionError::MissingManifestDir),
        "any lookup failure must map to MissingManifestDir, got {error:?}"
>>>>>>> theirs — function `manifest_dir_from_env_reports_a_non_unicode_manifest_dir` (S+F, confidence: low) · weave: run 'weave explain crates/theoremc-macros/src/tests.rs' for per-hunk detail, 'weave check' to verify your resolution
    );
}

#[test]
fn manifest_dir_from_env_supports_expansion_from_valid_manifest_dir() {
    // This test asserts rather than returning `Result`, because
    // `panic_in_result_fn` is denied and an assertion is the clearer failure
    // here. `allow-expect-in-tests` covers the fallible setup calls.
    let path = Utf8Path::new("theorems/env.theorem");
    let fixture = make_single_theorem_fixture(&TheoremSpec {
        name: "EnvMacro",
        about: "Environment manifest directory coverage",
    });
    let (_temp_dir, fixture_dir) = temp_fixture_dir().expect("a temporary fixture directory");
    write_fixture(&fixture_dir, path, &fixture).expect("writing the expansion fixture");

    let manifest_dir = manifest_dir_from_reader(|_| Ok(fixture_dir.as_str().to_owned()))
        .expect("the injected reader should resolve the manifest directory");
    assert_eq!(
        manifest_dir, fixture_dir,
        "the reader should return the injected manifest directory unchanged"
    );
    let path_literal = syn::LitStr::new(path.as_str(), proc_macro2::Span::call_site());

    // Expanding proves the returned path is usable while the fixture owner
    // stays alive; a path compared after the `TempDir` dropped would not.
    expand_theorem_file_at(&manifest_dir, &path_literal)
        .expect("expanding the fixture theorem from the returned directory");
}

#[test]
fn expansion_snapshot_matches_golden_output() -> Result<(), Box<dyn std::error::Error>> {
    let fixture = make_single_theorem_fixture(&TheoremSpec {
        name: "SnapshotTheorem",
        about: "Snapshot coverage",
    });
    let path = Utf8Path::new("theorems/snapshot.theorem");
    let (_temp_dir, fixture_dir) = temp_fixture_dir()?;
    write_fixture(&fixture_dir, path, &fixture)?;
    let path_literal = syn::LitStr::new(path.as_str(), proc_macro2::Span::call_site());
    let tokens = expand_theorem_file_at(&fixture_dir, &path_literal)?;
    // Format via `prettyplease` to produce a readable, structured snapshot.
    let file: syn::File = syn::parse2(tokens)?;
    let formatted = prettyplease::unparse(&file);
    // Redact non-deterministic hash suffixes; preserve structural whitespace.
    insta::assert_snapshot!("expansion_golden", redact_hashes(&formatted));
    Ok(())
}

#[test]
fn generated_harnesses_reports_missing_kani_evidence() {
    let doc = TheoremDoc {
        schema: None,
        theorem: TheoremName::new("NoKaniEvidence".to_owned()).expect("valid theorem name"),
        about: "Missing Kani evidence coverage".to_owned(),
        tags: Vec::new(),
        given: Vec::new(),
        forall: IndexMap::new(),
        actions: IndexMap::new(),
        assume: Vec::new(),
        witness: vec![WitnessCheck {
            cover: "true".to_owned(),
            because: "reachable".to_owned(),
        }],
        let_bindings: IndexMap::new(),
        do_steps: Vec::new(),
        prove: vec![Assertion {
            assert_expr: "true".to_owned(),
            because: "trivial".to_owned(),
        }],
        evidence: Evidence {
            kani: None,
            verus: Some(TheoremValue::String("future backend".to_owned())),
            stateright: None,
        },
    };

    let error = generated_harnesses("theorems/no-kani.theorem", &[doc])
        .err()
        .expect("missing Kani evidence should fail harness generation");

    assert!(matches!(
        error,
        MacroExpansionError::MissingKaniEvidence { theorem }
            if theorem == "NoKaniEvidence"
    ));
}

fn theorem_doc_with_unwind(name: String, unwind: u32) -> TheoremDoc {
    TheoremDoc {
        schema: None,
        theorem: TheoremName::new(name).expect("generated theorem name should be valid"),
        about: "Generated theorem".to_owned(),
        tags: Vec::new(),
        given: Vec::new(),
        forall: IndexMap::new(),
        actions: IndexMap::new(),
        assume: Vec::new(),
        witness: vec![WitnessCheck {
            cover: "true".to_owned(),
            because: "reachable".to_owned(),
        }],
        let_bindings: IndexMap::new(),
        do_steps: Vec::new(),
        prove: vec![Assertion {
            assert_expr: "true".to_owned(),
            because: "trivial".to_owned(),
        }],
        evidence: Evidence {
            kani: Some(KaniEvidence {
                unwind,
                expect: KaniExpectation::Success,
                allow_vacuous: false,
                vacuity_because: None,
            }),
            verus: None,
            stateright: None,
        },
    }
}

proptest! {
    #[test]
    fn generated_harnesses_preserve_count_order_and_unwinds(
        unwinds in prop::collection::vec(1_u32..=u32::MAX, 1..8),
    ) {
        let theorem_path = "theorems/generated.theorem";
        let docs = unwinds
            .iter()
            .enumerate()
            .map(|(index, unwind)| theorem_doc_with_unwind(format!("Generated{index}"), *unwind))
            .collect::<Vec<_>>();

        let harnesses = generated_harnesses(theorem_path, &docs)
            .expect("generated theorem documents should produce harnesses");

        prop_assert_eq!(harnesses.len(), docs.len());
        for ((harness, doc), unwind) in harnesses.iter().zip(&docs).zip(&unwinds) {
            let expected_ident = mangle_theorem_harness(theorem_path, doc.theorem.as_str())
                .identifier()
                .to_owned();
            let actual_unwind = harness
                .unwind_literal
                .base10_parse::<u32>()
                .expect("generated unwind literal should parse as u32");

            prop_assert_eq!(harness.ident.to_string(), expected_ident);
            prop_assert_eq!(actual_unwind, *unwind);
        }
    }
}

proptest! {
    #[test]
    fn mangle_theorem_harness_is_deterministic(
        path in "theorems/[a-zA-Z0-9_/]{1,32}\\.theorem",
        name in "[A-Z][a-zA-Z0-9]{1,31}",
    ) {
        let first = mangle_theorem_harness(&path, &name);
        let second = mangle_theorem_harness(&path, &name);
        prop_assert_eq!(
            first.identifier(),
            second.identifier(),
            "mangle_theorem_harness must return identical identifiers for identical inputs"
        );
    }
}

proptest! {
    #[test]
    fn generated_harnesses_fails_when_any_doc_lacks_kani_evidence(
        has_kani in prop::collection::vec(prop::bool::ANY, 1..8),
    ) {
        prop_assume!(!has_kani.iter().all(|&b| b));

        let theorem_path = "theorems/mixed.theorem";
        let docs: Vec<TheoremDoc> = has_kani
            .iter()
            .enumerate()
            .map(|(index, &present)| {
                let name = format!("Mixed{index}");
                if present {
                    theorem_doc_with_unwind(name, 1)
                } else {
                    TheoremDoc {
                        schema: None,
                        theorem: TheoremName::new(name).expect("valid theorem name"),
                        about: "Missing kani".to_owned(),
                        tags: Vec::new(),
                        given: Vec::new(),
                        forall: IndexMap::new(),
                        actions: IndexMap::new(),
                        assume: Vec::new(),
                        witness: vec![WitnessCheck {
                            cover: "true".to_owned(),
                            because: "reachable".to_owned(),
                        }],
                        let_bindings: IndexMap::new(),
                        do_steps: Vec::new(),
                        prove: vec![Assertion {
                            assert_expr: "true".to_owned(),
                            because: "trivial".to_owned(),
                        }],
                        evidence: Evidence {
                            kani: None,
                            verus: None,
                            stateright: None,
                        },
                    }
                }
            })
            .collect();
        let missing_names: Vec<String> = has_kani
            .iter()
            .enumerate()
            .filter(|(_, present)| !**present)
            .map(|(index, _)| format!("Mixed{index}"))
            .collect();

        let error = generated_harnesses(theorem_path, &docs)
            .err()
            .expect("at least one missing-kani doc must cause failure");

        let MacroExpansionError::MissingKaniEvidence { theorem } = error else {
            panic!("expected MissingKaniEvidence, got {error:?}");
        };
        prop_assert!(
            missing_names.contains(&theorem),
            "error named {theorem:?}, expected one of {missing_names:?}"
        );
    }
}
