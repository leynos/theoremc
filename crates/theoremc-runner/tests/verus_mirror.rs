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

/// One mirror line split into its code and ghost-marker state.
struct MirrorLine<'a> {
    /// The code before any line comment.
    code: &'a str,
    /// Whether the raw line carries a `// ghost` marker.
    has_ghost: bool,
}

impl<'a> MirrorLine<'a> {
    /// Splits a raw mirror line into code and ghost-marker state.
    fn new(raw: &'a str) -> Self {
        let has_ghost = raw.contains("// ghost");
        let code = raw
            .find("//")
            .map_or(raw, |at| raw.get(..at).unwrap_or_default());
        Self { code, has_ghost }
    }

    /// Returns the code with surrounding whitespace removed.
    fn trimmed(&self) -> &str {
        self.code.trim()
    }
}

/// Leading forms of proof-only lines that need no enclosing block.
const PROOF_PREFIXES: [&str; 5] = [
    "decreases ",
    "proof {",
    "assert(",
    "assert forall",
    "let ghost ",
];

/// Returns whether a mirror line's code is proof-only in the current context.
fn is_proof_context_line(line: &MirrorLine<'_>, in_proof: usize, in_invariant: bool) -> bool {
    let trimmed = line.trimmed();
    in_proof > 0
        || in_invariant
        || trimmed.is_empty()
        || trimmed == "invariant"
        || PROOF_PREFIXES
            .iter()
            .any(|prefix| trimmed.starts_with(prefix))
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
    fn validate(&self, offset: usize, line: &MirrorLine<'_>) -> Result<(), String> {
        let in_context = self.in_proof > 0 || self.in_invariant;
        match (line.has_ghost, in_context) {
            (false, true) => Err(unmarked_ghost_error(offset)),
            (false, false) => Ok(()),
            (true, _) if is_proof_context_line(line, self.in_proof, self.in_invariant) => Ok(()),
            (true, _) => Err(executable_ghost_error(offset, line)),
        }
    }

    /// Updates proof-block and invariant-clause state after one line.
    fn advance(&mut self, line: &MirrorLine<'_>) {
        self.advance_invariant(line);
        self.advance_proof_depth(line);
    }

    /// Tracks invariant and decreases clause boundaries.
    fn advance_invariant(&mut self, line: &MirrorLine<'_>) {
        let trimmed = line.trimmed();
        if trimmed == "invariant" {
            self.in_invariant = true;
        } else if self.in_invariant && trimmed.starts_with("decreases ") {
            self.in_invariant = false;
        }
    }

    /// Tracks brace depth once a proof block is open.
    fn advance_proof_depth(&mut self, line: &MirrorLine<'_>) {
        if self.in_proof == 0 && !line.trimmed().starts_with("proof {") {
            return;
        }
        let opens = line.code.chars().filter(|&c| c == '{').count();
        let closes = line.code.chars().filter(|&c| c == '}').count();
        self.in_proof = self.in_proof.saturating_add(opens).saturating_sub(closes);
    }

    /// Rejects a body that ends inside a proof or invariant context.
    fn finish(&self) -> Result<(), String> {
        if self.in_proof != 0 {
            return Err("unterminated proof block in mirror body".to_owned());
        }
        if self.in_invariant {
            return Err("unterminated invariant clause in mirror body".to_owned());
        }
        Ok(())
    }
}

/// Formats the error for an unmarked line inside a proof context.
fn unmarked_ghost_error(offset: usize) -> String {
    format!(
        "line {} is inside a proof or invariant context without a // ghost marker",
        offset + 1
    )
}

/// Formats the error for a ghost-tagged executable line.
fn executable_ghost_error(offset: usize, line: &MirrorLine<'_>) -> String {
    format!(
        "line {} is tagged // ghost but is not proof-only: {}",
        offset + 1,
        line.trimmed()
    )
}

/// Remove comments, drop validated proof-only ghost lines, and collapse
/// whitespace. Executable ghost lines and unmarked proof-context lines fail.
fn normalized(body: &str, drop_ghost_lines: bool) -> Result<String, String> {
    let mut tokens = Vec::new();
    let mut state = GhostState::default();
    for (offset, raw) in body.lines().enumerate() {
        let line = MirrorLine::new(raw);
        if drop_ghost_lines {
            state.validate(offset, &line)?;
            state.advance(&line);
        }
        if drop_ghost_lines && line.has_ghost {
            continue;
        }
        tokens.extend(line.code.split_whitespace());
    }
    if drop_ghost_lines {
        state.finish()?;
    }
    Ok(tokens.join(" "))
}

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
}
