//! Contract tests for the root `dylint.toml`.
//!
//! The Whitaker configuration must not exempt a whole crate, because that
//! abandons the policy for every module in it. Where an exclusion is genuinely
//! warranted, it takes `excluded_paths` and must carry a comment with text
//! immediately above the entry saying why. The file is read as text, so an
//! exemption cannot arrive unexplained or wider than declared.
//!
//! `tests/lint_ci_contract.rs` holds the workflow side of the same gate.

const DYLINT: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/dylint.toml"));

/// A Dylint configuration, viewed as text.
struct DylintConfig<'a>(&'a str);

impl DylintConfig<'_> {
    /// Returns the lines that are not comments or blank lines.
    fn active_lines(&self) -> Vec<&str> {
        self.0
            .lines()
            .map(str::trim)
            .filter(|line| !line.is_empty() && !line.starts_with('#'))
            .collect()
    }

    /// Reports whether the line above `index` is a comment carrying text.
    ///
    /// A bare `#` is a comment marker, not a reason, so it does not justify
    /// the entry beneath it.
    fn has_reason(&self, index: usize) -> bool {
        let lines: Vec<&str> = self.0.lines().collect();
        lines.get(index.saturating_sub(1)).is_some_and(|previous| {
            previous
                .trim()
                .strip_prefix('#')
                .is_some_and(|text| !text.trim().is_empty())
        })
    }

    /// Returns the active `excluded_paths` entries with no reason above them.
    ///
    /// Entries are the assignment itself and the quoted items inside its
    /// array, so a quoted string elsewhere in the file is not an exclusion.
    /// The configuration declares none today, so this only fires when the
    /// policy grows an entry with no recorded reason.
    fn unjustified_exclusions(&self) -> Vec<String> {
        let mut offences = Vec::new();
        let mut inside_array = false;
        for (index, line) in self.0.lines().enumerate() {
            let Some(entry) = Self::classify(line.trim(), &mut inside_array) else {
                continue;
            };
            if !self.has_reason(index) {
                offences.push(entry.to_owned());
            }
        }
        offences
    }

    /// Returns the entry a line contributes, if it is one.
    ///
    /// `inside_array` tracks whether the scan is between the brackets of a
    /// multi-line `excluded_paths` value, so a quoted list elsewhere in the
    /// file is not mistaken for exclusions.
    fn classify<'a>(trimmed: &'a str, inside_array: &mut bool) -> Option<&'a str> {
        if trimmed.is_empty() || trimmed.starts_with('#') {
            return None;
        }
        if *inside_array {
            *inside_array = !trimmed.starts_with(']');
            return trimmed.starts_with(['"', '\'']).then_some(trimmed);
        }
        if !trimmed.starts_with("excluded_paths") {
            return None;
        }
        *inside_array = trimmed.contains('[') && !trimmed.contains(']');
        Some(trimmed)
    }
}

/// Verifies that `dylint.toml` declares no whole-crate exclusion and that any
/// exclusion carries the reason the policy requires.
#[test]
fn the_dylint_configuration_exempts_no_whole_crate() {
    let configuration = DylintConfig(DYLINT);
    assert!(
        !DYLINT.trim().is_empty(),
        "dylint.toml must exist at the workspace root so the exclusion policy has a home"
    );
    assert!(
        configuration
            .active_lines()
            .iter()
            .all(|line| !line.trim().starts_with("excluded_crates")),
        "dylint.toml must not exempt a whole crate; prefer `excluded_paths` with a recorded reason"
    );
    let offences = configuration.unjustified_exclusions();
    assert!(
        offences.is_empty(),
        "every excluded_paths entry needs a comment immediately above it; found {offences:?}"
    );
}

/// Verifies that an exclusion without an adjacent reason is rejected.
#[test]
fn an_unjustified_exclusion_is_rejected() {
    let unjustified = "excluded_paths = [\"crate::legacy_io\"]\n";
    assert!(
        !DylintConfig(unjustified)
            .unjustified_exclusions()
            .is_empty(),
        "an exclusion without a preceding comment must be rejected"
    );
    let justified = "# The ambient probe cannot be capability-scoped.\nexcluded_paths = [\"crate::legacy_io\"]\n";
    assert!(
        DylintConfig(justified).unjustified_exclusions().is_empty(),
        "a justified exclusion must be accepted"
    );
    let single_quoted = concat!(
        "# Reason for the list.\n",
        "excluded_paths = [\n",
        "    # Reason for this entry.\n",
        "    'crate::legacy_io',\n",
        "]\n",
    );
    assert!(
        DylintConfig(single_quoted)
            .unjustified_exclusions()
            .is_empty(),
        "a justified single-quoted entry must be accepted"
    );
    let unjustified_single = concat!(
        "# Reason for the list.\n",
        "excluded_paths = [\n",
        "    'crate::legacy_io',\n",
        "]\n",
    );
    assert!(
        !DylintConfig(unjustified_single)
            .unjustified_exclusions()
            .is_empty(),
        "an unjustified single-quoted entry must be rejected"
    );
    let quoted_elsewhere = concat!(
        "[whitaker]\n",
        "excluded = [\n",
        "    \"crate::legacy_io\",\n",
        "]\n",
    );
    assert!(
        DylintConfig(quoted_elsewhere)
            .unjustified_exclusions()
            .is_empty(),
        "a quoted string outside excluded_paths is not an exclusion"
    );
    let bare = "#\nexcluded_paths = [\"crate::legacy_io\"]\n";
    assert!(
        !DylintConfig(bare).unjustified_exclusions().is_empty(),
        "a bare comment marker must not justify an exclusion"
    );
}
