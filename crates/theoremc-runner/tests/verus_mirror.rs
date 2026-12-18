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
    label: "verus/scope_kernel/exec.rs",
    text: include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../verus/scope_kernel/exec.rs"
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

/// Returns whether a mirror line's code is proof-only in the current context.
fn is_proof_context_line(code: &str, in_proof: usize, in_invariant: bool) -> bool {
    let trimmed = code.trim();
    if in_proof > 0 || in_invariant {
        return true;
    }
    trimmed.is_empty()
        || trimmed == "invariant"
        || trimmed.starts_with("decreases ")
        || trimmed.starts_with("proof {")
        || trimmed.starts_with("assert(")
        || trimmed.starts_with("assert forall")
        || trimmed.starts_with("let ghost ")
}

/// Tracks proof-block depth and invariant-clause state across mirror lines.
#[derive(Default)]
struct GhostState {
    /// Open braces inside a proof block.
    in_proof: usize,
    /// Whether the current line is part of an invariant/decreases clause.
    in_invariant: bool,
}

impl GhostState {
    /// Rejects a mirror line whose ghost marker does not match its context.
    fn validate(&self, offset: usize, code: &str, has_ghost: bool) -> Result<(), String> {
        if !has_ghost {
            return if self.in_proof > 0 || self.in_invariant {
                Err(format!(
                    "line {} is inside a proof or invariant context without a // ghost marker",
                    offset + 1
                ))
            } else {
                Ok(())
            };
        }
        if is_proof_context_line(code, self.in_proof, self.in_invariant) {
            Ok(())
        } else {
            Err(format!(
                "line {} is tagged // ghost but is not proof-only: {}",
                offset + 1,
                code.trim()
            ))
        }
    }

    /// Updates proof-block and invariant-clause state after validating one line.
    fn advance(&mut self, trimmed: &str, code: &str) {
        if trimmed == "invariant" {
            self.in_invariant = true;
        } else if self.in_invariant && trimmed.starts_with("decreases ") {
            self.in_invariant = false;
        }
        if self.in_proof > 0 || trimmed.starts_with("proof {") {
            let opens = code.chars().filter(|&c| c == '{').count();
            let closes = code.chars().filter(|&c| c == '}').count();
            self.in_proof = self.in_proof.saturating_add(opens).saturating_sub(closes);
        }
    }
}

/// Remove comments, drop validated proof-only ghost lines, and collapse
/// whitespace. Executable ghost lines and unmarked proof-context lines fail.
fn normalized(body: &str, drop_ghost_lines: bool) -> Result<String, String> {
    let mut tokens = Vec::new();
    let mut state = GhostState::default();
    for (offset, line) in body.lines().enumerate() {
        let has_ghost = line.contains("// ghost");
        let code = line
            .find("//")
            .map_or(line, |at| line.get(..at).unwrap_or_default());
        if drop_ghost_lines {
            state.validate(offset, code, has_ghost)?;
            state.advance(code.trim(), code);
            if has_ghost {
                continue;
            }
        }
        tokens.extend(code.split_whitespace());
    }
    if drop_ghost_lines && state.in_proof != 0 {
        return Err("unterminated proof block in mirror body".to_owned());
    }
    if drop_ghost_lines && state.in_invariant {
        return Err("unterminated invariant clause in mirror body".to_owned());
    }
    Ok(tokens.join(" "))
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
        let mirror_normalized = normalized(&mirror, true).unwrap_or_else(|error| {
            panic!(
                "{} ghost-line validation failed for {}: {error}",
                kernel.mirror.label, kernel.name
            )
        });
        let production_normalized =
            normalized(&production, false).expect("production has no ghost validation");
        assert_eq!(
            mirror_normalized, production_normalized,
            "the Verus mirror of {} has drifted from {}",
            kernel.name, kernel.production.label
        );
    }
}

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
}
