//! Tripwire between the production kernels and their Verus mirrors.
//!
//! A proof is worthless if it verifies a copy that has drifted from the code
//! that ships. Every kernel body is therefore marked in both files, and this
//! test requires the two copies to be equal after comments are removed,
//! whitespace is collapsed, and the mirror's proof-only lines are dropped.
//! `make verus` proves the mirror; this test ties the mirror to production.

use pretty_assertions::assert_eq;

/// One source file that carries marked kernel bodies.
struct Source {
    /// The repository-relative path, for diagnostics.
    label: &'static str,
    /// The file's contents.
    text: &'static str,
}

/// One kernel, named by its marker suffix.
struct Kernel {
    /// The marker suffix, matching `MIRROR-BEGIN` and `MIRROR-END`.
    name: &'static str,
    /// The production file.
    production: Source,
    /// The Verus mirror.
    mirror: Source,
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
    label: "verus/scope_kernel.rs",
    text: include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../verus/scope_kernel.rs"
    )),
};

const KERNELS: [Kernel; 21] = [
    Kernel {
        name: "capture_push",
        production: PRODUCTION_CAPTURE,
        mirror: MIRROR_CAPTURE,
    },
    Kernel {
        name: "capture_push_byte",
        production: PRODUCTION_CAPTURE,
        mirror: MIRROR_CAPTURE,
    },
    Kernel {
        name: "capture_copy_range",
        production: PRODUCTION_CAPTURE,
        mirror: MIRROR_CAPTURE_TAIL,
    },
    Kernel {
        name: "capture_ordered_tail",
        production: PRODUCTION_CAPTURE,
        mirror: MIRROR_CAPTURE_TAIL,
    },
    Kernel {
        name: "capture_next_tail_start",
        production: PRODUCTION_CAPTURE,
        mirror: MIRROR_CAPTURE,
    },
    Kernel {
        name: "protected_key_at",
        production: PRODUCTION_BINDING,
        mirror: MIRROR_BINDING_SCAN,
    },
    Kernel {
        name: "protected_position_of",
        production: PRODUCTION_BINDING,
        mirror: MIRROR_BINDING_SCAN,
    },
    Kernel {
        name: "protected_find_key",
        production: PRODUCTION_BINDING,
        mirror: MIRROR_BINDING_SCAN,
    },
    Kernel {
        name: "protected_contains_key",
        production: PRODUCTION_BINDING,
        mirror: MIRROR_BINDING_SCAN,
    },
    Kernel {
        name: "protected_find_duplicate",
        production: PRODUCTION_BINDING,
        mirror: MIRROR_BINDING_SCAN,
    },
    Kernel {
        name: "protected_bind_each",
        production: PRODUCTION_BINDING,
        mirror: MIRROR_BINDING,
    },
    Kernel {
        name: "protected_find_extra",
        production: PRODUCTION_BINDING,
        mirror: MIRROR_BINDING,
    },
    Kernel {
        name: "protected_bind_keys",
        production: PRODUCTION_BINDING,
        mirror: MIRROR_BINDING,
    },
    Kernel {
        name: "scope_ordinal_at",
        production: PRODUCTION_SCOPE,
        mirror: MIRROR_SCOPE,
    },
    Kernel {
        name: "scope_event_at",
        production: PRODUCTION_SCOPE,
        mirror: MIRROR_SCOPE,
    },
    Kernel {
        name: "scope_use_at",
        production: PRODUCTION_SCOPE,
        mirror: MIRROR_SCOPE,
    },
    Kernel {
        name: "scope_contains_ordinal",
        production: PRODUCTION_SCOPE,
        mirror: MIRROR_SCOPE,
    },
    Kernel {
        name: "scope_first_undefined_use",
        production: PRODUCTION_SCOPE,
        mirror: MIRROR_SCOPE,
    },
    Kernel {
        name: "scope_violation_kind",
        production: PRODUCTION_SCOPE,
        mirror: MIRROR_SCOPE,
    },
    Kernel {
        name: "scope_definition_repeats",
        production: PRODUCTION_SCOPE,
        mirror: MIRROR_SCOPE,
    },
    Kernel {
        name: "scope_first_violation",
        production: PRODUCTION_SCOPE,
        mirror: MIRROR_SCOPE,
    },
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

/// Remove comments, drop optional proof-only lines, and collapse whitespace.
fn normalized(body: &str, drop_ghost_lines: bool) -> String {
    let mut tokens = Vec::new();
    for line in body.lines() {
        if drop_ghost_lines && line.contains("// ghost") {
            continue;
        }
        let code = line
            .find("//")
            .map_or(line, |at| line.get(..at).unwrap_or_default());
        tokens.extend(code.split_whitespace());
    }
    tokens.join(" ")
}

#[test]
fn every_mirrored_kernel_matches_its_production_body() {
    for kernel in &KERNELS {
        let production = extract(&kernel.production, kernel.name).unwrap_or_else(|| {
            panic!(
                "{} has no MIRROR-BEGIN {}",
                kernel.production.label, kernel.name
            )
        });
        let mirror = extract(&kernel.mirror, kernel.name).unwrap_or_else(|| {
            panic!(
                "{} has no MIRROR-BEGIN {}",
                kernel.mirror.label, kernel.name
            )
        });
        assert!(
            !production.trim().is_empty(),
            "{} marks {} with an empty body",
            kernel.production.label,
            kernel.name
        );
        assert_eq!(
            normalized(&mirror, true),
            normalized(&production, false),
            "the Verus mirror of {} has drifted from {}",
            kernel.name,
            kernel.production.label
        );
    }
}

#[test]
fn the_normalizer_detects_a_changed_token() {
    let base = "if self.head.len() < self.head_limit {";
    let changed = "if self.head.len() <= self.head_limit {";
    assert_ne!(
        normalized(base, false),
        normalized(changed, false),
        "a changed operator must not normalize away"
    );
    assert_eq!(
        normalized("  a  b\n", false),
        normalized("a b", false),
        "whitespace differences must normalize away"
    );
    assert_eq!(
        normalized("a // trailing\n b", false),
        "a b",
        "line comments must be removed"
    );
    assert_eq!(
        normalized("a\n // ghost proof only\n", true),
        "a",
        "ghost lines must be dropped from the mirror side"
    );
}
// weave: run 'weave explain crates/theoremc-runner/tests/verus_mirror.rs' for per-hunk detail, 'weave check' to verify your resolution
