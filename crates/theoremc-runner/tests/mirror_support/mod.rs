//! Line normalization and proof-only ghost validation for the mirror checker.
//!
//! The mirror test drops `// ghost` lines before comparing a Verus mirror body
//! with its production kernel. Dropping a line is only safe when it holds
//! proof-only code, so this module validates each ghost line against a small
//! proof-context grammar: `proof` blocks, loop `invariant`/`decreases`
//! clauses, top-level `assert(...)` and `let ghost` statements, and blank
//! ghost lines. Executable text hidden on a ghost line is rejected.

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

    /// Reports whether a ghost-tagged line contains block-comment delimiters,
    /// which could hide executable text from the delimiter scan.
    fn has_block_comment(&self) -> bool {
        self.code.contains("/*") || self.code.contains("*/")
    }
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
    /// Rejects a line that is outside proof context or hides executable text,
    /// then advances the proof-context state for an accepted ghost line.
    fn consume(&mut self, offset: usize, line: &MirrorLine<'_>) -> Result<(), String> {
        let in_context = self.in_proof > 0 || self.in_invariant;
        if !line.has_ghost {
            return if in_context {
                Err(unmarked_ghost_error(offset))
            } else {
                Ok(())
            };
        }
        if line.has_block_comment() {
            return Err(executable_ghost_error(offset, line));
        }
        if self.in_proof > 0 {
            return self.consume_proof_line(offset, line);
        }
        if self.in_invariant {
            return self.consume_invariant_line(offset, line);
        }
        self.consume_top_level_line(offset, line)
    }

    /// Accepts a blank, `invariant`, `proof`, or complete ghost statement line.
    fn consume_top_level_line(
        &mut self,
        offset: usize,
        line: &MirrorLine<'_>,
    ) -> Result<(), String> {
        let code = line.trimmed();
        if code.is_empty() {
            return Ok(());
        }
        if code == "invariant" {
            self.in_invariant = true;
            return Ok(());
        }
        if code.starts_with("proof {") {
            return self.consume_proof_line(offset, line);
        }
        if starts_ghost_statement(code) && is_complete_statement(code) {
            return Ok(());
        }
        Err(executable_ghost_error(offset, line))
    }

    /// Tracks one line of a loop `invariant`/`decreases` clause.
    fn consume_invariant_line(
        &mut self,
        offset: usize,
        line: &MirrorLine<'_>,
    ) -> Result<(), String> {
        let code = line.trimmed();
        if code.starts_with("decreases ") {
            if contains_clause_breaker(code) {
                return Err(executable_ghost_error(offset, line));
            }
            self.in_invariant = false;
            return Ok(());
        }
        if contains_clause_breaker(code) {
            return Err(executable_ghost_error(offset, line));
        }
        Ok(())
    }

    /// Tracks proof-block braces and rejects trailing executable text after a
    /// proof block closes on the same line.
    fn consume_proof_line(&mut self, offset: usize, line: &MirrorLine<'_>) -> Result<(), String> {
        let code = line.trimmed();
        if self.in_proof == 0 && !code.starts_with("proof {") {
            return Err(executable_ghost_error(offset, line));
        }
        let mut depth = self.in_proof;
        for (index, character) in code.char_indices() {
            match character {
                '{' => depth += 1,
                '}' => {
                    depth = close_proof_brace(offset, line, depth)?;
                    let trailer = proof_trailer(code, index, depth);
                    ensure_proof_trailer(offset, line, trailer)?;
                }
                _ => {}
            }
        }
        self.in_proof = depth;
        Ok(())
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

/// Closes one proof-block brace and rejects an unmatched close.
fn close_proof_brace(offset: usize, line: &MirrorLine<'_>, depth: usize) -> Result<usize, String> {
    depth
        .checked_sub(1)
        .ok_or_else(|| executable_ghost_error(offset, line))
}

/// Returns the text after a proof block close that reaches depth zero.
fn proof_trailer(code: &str, index: usize, depth: usize) -> &str {
    if depth == 0 {
        code.get(index + 1..).unwrap_or_default().trim()
    } else {
        ""
    }
}

/// Rejects executable text after a proof block closes.
fn ensure_proof_trailer(offset: usize, line: &MirrorLine<'_>, trailer: &str) -> Result<(), String> {
    if trailer.is_empty() || trailer == ";" {
        Ok(())
    } else {
        Err(executable_ghost_error(offset, line))
    }
}

/// Reports whether `code` opens one of the top-level ghost statements.
fn starts_ghost_statement(code: &str) -> bool {
    code.starts_with("assert(") || code.starts_with("let ghost ")
}

/// Reports whether all delimiter depths are zero.
const fn at_top_level(parens: usize, brackets: usize, braces: usize) -> bool {
    parens == 0 && brackets == 0 && braces == 0
}

/// Reports whether invariant-clause text contains a statement or brace that
/// could close the clause and hide executable code.
fn contains_clause_breaker(code: &str) -> bool {
    code.contains(';') || code.contains('{') || code.contains('}')
}

/// Tracks delimiter depth while scanning one candidate ghost statement.
#[derive(Default)]
struct Delimiters {
    /// Open parenthesis depth.
    parens: usize,
    /// Open bracket depth.
    brackets: usize,
    /// Open brace depth.
    braces: usize,
}

impl Delimiters {
    /// Reports whether every delimiter has been closed.
    const fn is_zero(&self) -> bool {
        at_top_level(self.parens, self.brackets, self.braces)
    }

    /// Updates delimiter depth for `character`, returning false on an
    /// unmatched closing delimiter.
    const fn update(&mut self, character: char) -> bool {
        let Some((slot, opens)) = delimiter_kind(character) else {
            return true;
        };
        self.adjust(slot, opens)
    }

    /// Adjusts one delimiter depth slot.
    const fn adjust(&mut self, slot: u8, opens: bool) -> bool {
        let depth = match slot {
            0 => &mut self.parens,
            1 => &mut self.brackets,
            _ => &mut self.braces,
        };
        if opens {
            *depth += 1;
            true
        } else if *depth == 0 {
            false
        } else {
            *depth -= 1;
            true
        }
    }
}

/// Returns the kind slot and opening flag for a delimiter character.
const fn delimiter_kind(character: char) -> Option<(u8, bool)> {
    match character {
        '(' => Some((0, true)),
        ')' => Some((0, false)),
        '[' => Some((1, true)),
        ']' => Some((1, false)),
        '{' => Some((2, true)),
        '}' => Some((2, false)),
        _ => None,
    }
}

/// Reports whether the text after a statement terminator is only whitespace.
fn trailing_is_empty(code: &str, terminator: usize) -> bool {
    code.get(terminator.saturating_add(1)..)
        .is_some_and(|rest| rest.trim().is_empty())
}

/// Reports whether `code` is one complete statement ending at its only
/// top-level semicolon.
///
/// Parentheses, brackets, and braces protect nested semicolons; anything after
/// the first top-level semicolon other than whitespace is executable text and
/// fails the check.
fn is_complete_statement(code: &str) -> bool {
    let mut delimiters = Delimiters::default();
    let mut terminators = 0_usize;
    let mut terminator = 0_usize;
    for (index, character) in code.char_indices() {
        if !delimiters.update(character) {
            return false;
        }
        if character == ';' && delimiters.is_zero() {
            terminators += 1;
            terminator = index;
        }
    }
    delimiters.is_zero() && terminators == 1 && trailing_is_empty(code, terminator)
}

/// Formats the error for an unmarked line inside a proof context.
fn unmarked_ghost_error(offset: usize) -> String {
    format!(
        "line {} is inside a proof or invariant context without a // ghost marker",
        offset + 1
    )
}

/// Formats the error for a ghost-tagged line that is not proof-only.
fn executable_ghost_error(offset: usize, line: &MirrorLine<'_>) -> String {
    format!(
        "line {} is tagged // ghost but is not proof-only: {}",
        offset + 1,
        line.trimmed()
    )
}

/// Remove comments, drop validated proof-only ghost lines, and collapse
/// whitespace. Executable ghost lines and unmarked proof-context lines fail.
pub(crate) fn normalized(body: &str, drop_ghost_lines: bool) -> Result<String, String> {
    let mut tokens = Vec::new();
    let mut state = GhostState::default();
    for (offset, raw) in body.lines().enumerate() {
        let line = MirrorLine::new(raw);
        if drop_ghost_lines {
            state.consume(offset, &line)?;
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
