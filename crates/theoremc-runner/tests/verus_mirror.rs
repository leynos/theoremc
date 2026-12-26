//! Tripwire between the production kernels and their Verus mirrors.
//!
//! A proof is worthless if it verifies a copy that has drifted from the code
//! that ships. Every kernel body is therefore marked in both files, and this
//! test requires the two copies to be equal after comments are removed,
//! whitespace is collapsed, and the mirror's proof-only lines are dropped.
//! `make verus` proves the mirror; this test ties the mirror to production.

use pretty_assertions::assert_eq;

/// One source file that carries marked kernel bodies.
#[derive(Clone, Copy)]
struct Source {
    /// The repository-relative path, for diagnostics.
    label: &'static str,
    /// The file's contents.
    text: &'static str,
}

const PRODUCTION_CAPTURE: Source = Source {
    label: "crates/theoremc-runner/src/capture.rs",
    text: include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/src/capture.rs")),
};

const MIRROR_CAPTURE: Source = Source {
    label: "verus/capture_accounting.rs",
    text: include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../verus/capture_accounting.rs"
    )),
};

const MIRROR_CAPTURE_TAIL: Source = Source {
    label: "verus/capture_accounting/tail.rs",
    text: include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../verus/capture_accounting/tail.rs"
    )),
};

const PRODUCTION_BINDING: Source = Source {
    label: "crates/theoremc-runner/src/binding_kernel.rs",
    text: include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/src/binding_kernel.rs"
    )),
};

const MIRROR_BINDING: Source = Source {
    label: "verus/protected_binding.rs",
    text: include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../verus/protected_binding.rs"
    )),
};

const MIRROR_BINDING_SCAN: Source = Source {
    label: "verus/protected_binding/scan.rs",
    text: include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../verus/protected_binding/scan.rs"
    )),
};

const PRODUCTION_SCOPE: Source = Source {
    label: "crates/theoremc-core/src/harness_plan/kernel.rs",
    text: include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../theoremc-core/src/harness_plan/kernel.rs"
    )),
};

const MIRROR_SCOPE: Source = Source {
    label: "verus/scope_kernel/exec.rs",
    text: include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../verus/scope_kernel/exec.rs"
    )),
};

/// Every mirrored kernel as `(marker name, production, mirror)`.
const KERNELS: [(&str, Source, Source); 21] = [
    ("capture_push", PRODUCTION_CAPTURE, MIRROR_CAPTURE),
    ("capture_push_byte", PRODUCTION_CAPTURE, MIRROR_CAPTURE),
    (
        "capture_copy_range",
        PRODUCTION_CAPTURE,
        MIRROR_CAPTURE_TAIL,
    ),
    (
        "capture_ordered_tail",
        PRODUCTION_CAPTURE,
        MIRROR_CAPTURE_TAIL,
    ),
    (
        "capture_next_tail_start",
        PRODUCTION_CAPTURE,
        MIRROR_CAPTURE,
    ),
    ("protected_key_at", PRODUCTION_BINDING, MIRROR_BINDING_SCAN),
    (
        "protected_position_of",
        PRODUCTION_BINDING,
        MIRROR_BINDING_SCAN,
    ),
    (
        "protected_find_key",
        PRODUCTION_BINDING,
        MIRROR_BINDING_SCAN,
    ),
    (
        "protected_contains_key",
        PRODUCTION_BINDING,
        MIRROR_BINDING_SCAN,
    ),
    (
        "protected_find_duplicate",
        PRODUCTION_BINDING,
        MIRROR_BINDING_SCAN,
    ),
    ("protected_bind_each", PRODUCTION_BINDING, MIRROR_BINDING),
    ("protected_find_extra", PRODUCTION_BINDING, MIRROR_BINDING),
    ("protected_bind_keys", PRODUCTION_BINDING, MIRROR_BINDING),
    ("scope_ordinal_at", PRODUCTION_SCOPE, MIRROR_SCOPE),
    ("scope_event_at", PRODUCTION_SCOPE, MIRROR_SCOPE),
    ("scope_use_at", PRODUCTION_SCOPE, MIRROR_SCOPE),
    ("scope_contains_ordinal", PRODUCTION_SCOPE, MIRROR_SCOPE),
    ("scope_first_undefined_use", PRODUCTION_SCOPE, MIRROR_SCOPE),
    ("scope_violation_kind", PRODUCTION_SCOPE, MIRROR_SCOPE),
    ("scope_definition_repeats", PRODUCTION_SCOPE, MIRROR_SCOPE),
    ("scope_first_violation", PRODUCTION_SCOPE, MIRROR_SCOPE),
];

/// Return the text between one kernel's markers.
fn extract(source: &Source, name: &str) -> Option<String> {
    let begin = format!("// MIRROR-BEGIN {name}");
    let end = format!("// MIRROR-END {name}");
    let mut body = Vec::new();
    let mut inside = false;
    for line in source.text.lines() {
        if line.trim() == begin {
            inside = true;
        } else if line.trim() == end {
            return Some(body.join("\n"));
        } else if inside {
            body.push(line);
        }
    }
    None
}

mod mirror_support;

use mirror_support::normalized;

/// Every marked mirror body matches its production counterpart after normalization.
#[test]
fn every_mirrored_kernel_matches_its_production_body() {
    for (name, production_source, mirror_source) in KERNELS {
        let production = extract(&production_source, name)
            .unwrap_or_else(|| panic!("{} has no MIRROR-BEGIN {name}", production_source.label));
        let mirror = extract(&mirror_source, name)
            .unwrap_or_else(|| panic!("{} has no MIRROR-BEGIN {name}", mirror_source.label));
        assert!(
            !production.trim().is_empty(),
            "{} marks {name} with an empty body",
            production_source.label
        );
        let mirror_normalized = normalized(&mirror, true).unwrap_or_else(|error| {
            panic!(
                "{} ghost-line validation failed for {name}: {error}",
                mirror_source.label
            )
        });
        let production_normalized =
            normalized(&production, false).expect("production has no ghost validation");
        assert_eq!(
            mirror_normalized, production_normalized,
            "the Verus mirror of {name} has drifted from {}",
            production_source.label
        );
    }
}

/// A changed mirror token is detected by the normalizer.
#[test]
fn the_normalizer_detects_a_changed_token() {
    let base = "if self.head.len() < self.head_limit {";
    let changed = "if self.head.len() <= self.head_limit {";
    assert_ne!(
        normalized(base, false).expect("plain text normalizes"),
        normalized(changed, false).expect("plain text normalizes"),
        "a changed operator must not normalize away"
    );
    assert_eq!(
        normalized("  a  b\n", false).expect("plain text normalizes"),
        "a b",
        "whitespace differences must normalize away"
    );
    assert_eq!(
        normalized("a // trailing\n b", false).expect("plain text normalizes"),
        "a b",
        "line comments must be removed"
    );
}

/// Validated proof-only ghost lines are dropped from executable comparison.
#[test]
fn the_normalizer_drops_validated_ghost_lines() {
    assert_eq!(
        normalized("a\n // ghost proof only\n", true).expect("empty ghost line is accepted"),
        "a",
        "ghost lines must be dropped from the mirror side"
    );
    assert_eq!(
        normalized("a\n proof { assert(x); } // ghost\n", true)
            .expect("proof block ghost line is accepted"),
        "a",
        "proof blocks are proof-only ghost lines"
    );
    assert_eq!(
        normalized(
            "a\n invariant // ghost\n x < y, // ghost\n decreases n, // ghost\n",
            true
        )
        .expect("invariant clauses are accepted"),
        "a",
        "invariant and decreases clauses are proof-only"
    );
}

/// Executable text tagged ghost or hiding behind comments is rejected.
#[test]
fn the_normalizer_rejects_executable_ghost_lines() {
    assert!(
        normalized("let mut hidden = 0; // ghost\n", true).is_err(),
        "an executable statement tagged ghost must be rejected"
    );
    assert!(
        normalized("return Some(x); // ghost\n", true).is_err(),
        "a return tagged ghost must be rejected"
    );
    assert!(
        normalized(
            "proof { // ghost\n assert(true); // no marker\n } // ghost\n",
            true
        )
        .is_err(),
        "an unmarked line inside a proof block must be rejected"
    );
    assert!(
        normalized("proof { } return None; // ghost\n", true).is_err(),
        "a closed proof block followed by executable text must be rejected"
    );
    assert!(
        normalized(
            "proof { // ghost\n assert(true); // ghost\n} return None; // ghost\n",
            true
        )
        .is_err(),
        "executable text after a multiline proof block must be rejected"
    );
    assert!(
        normalized("assert(x); return None; // ghost\n", true).is_err(),
        "trailing executable text after an assert must be rejected"
    );
    assert!(
        normalized("let ghost previous = bound@; return None; // ghost\n", true).is_err(),
        "trailing executable text after a ghost let must be rejected"
    );
    assert!(
        normalized("invariant return None; // ghost\n", true).is_err(),
        "an invariant line with executable text must be rejected"
    );
    assert!(
        normalized(
            "proof { /* { */ } // ghost\nreturn None; /* } // ghost */\n",
            true
        )
        .is_err(),
        "block-comment delimiters must not hide executable text on ghost lines"
    );
}
