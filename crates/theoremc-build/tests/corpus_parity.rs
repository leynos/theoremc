//! Checks that each shared theorem tree matches its recorded service contract.
#![cfg(feature = "test-support")]

use cap_std::{ambient_authority, fs_utf8::Dir};
use theoremc_build::{
    prepare_suite,
    test_support::{CORPUS, materialize},
};

/// The prepared result matches the handwritten count and Cargo directive list.
#[test]
fn every_corpus_case_matches_its_expected_contract() {
    for case in CORPUS {
        let temp = tempfile::tempdir().expect("corpus setup or successful preparation succeeds");
        let root = Dir::open_ambient_dir(
            camino::Utf8Path::from_path(temp.path()).expect("UTF-8 temporary path"),
            ambient_authority(),
        )
        .expect("corpus setup or successful preparation succeeds");
        materialize(case, &root).expect("corpus setup or successful preparation succeeds");
        let result = prepare_suite(&root);
        if matches!(case.name, "theorem_root_is_file" | "symlinked_theorem") {
            let error = result.expect_err("a file at the theorem root must be rejected");
            let expected = if case.name == "symlinked_theorem" {
                "build.symlink_unsupported"
            } else {
                "build.theorem_root_not_directory"
            };
            assert_eq!(
                error.code().as_str(),
                expected,
                "{} has its stable classification",
                case.name
            );
            continue;
        }
        let prepared = result.expect("corpus setup or successful preparation succeeds");
        assert_eq!(
            prepared.theorem_files().count(),
            case.theorem_count,
            "{} has its recorded theorem count",
            case.name
        );
        assert_eq!(
            prepared.cargo_directives().lines().collect::<Vec<_>>(),
            case.directives,
            "{} has its recorded directive order",
            case.name
        );
        assert_eq!(
            prepared.has_theorems(),
            case.theorem_count != 0,
            "{} reports theorem presence from discovery",
            case.name
        );
        assert!(
            !prepared.contents().is_empty(),
            "{} emits a newline even for an empty suite",
            case.name
        );
        if case.theorem_count == 0 {
            assert_eq!(
                prepared.contents(),
                "\n",
                "{} renders the empty suite as one newline",
                case.name
            );
        }
    }
}
