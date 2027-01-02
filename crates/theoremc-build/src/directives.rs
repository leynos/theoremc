//! Pure rendering of Cargo build-script directives and safe diagnostics.

use camino::Utf8Path;

use crate::escape::{esc, representable, sanitize};

/// Ordered directive lines produced from one prepared theorem suite.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CargoDirectives {
    /// Lines are kept in emission order for stable Cargo behaviour.
    lines: Vec<String>,
}

impl CargoDirectives {
    /// Builds the success directives while preserving watch coverage warnings.
    pub(crate) fn new<'a>(
        has_theorems: bool,
        paths: impl IntoIterator<Item = &'a Utf8Path>,
    ) -> Self {
        let mut lines = vec![format!(
            "cargo::rustc-check-cfg=cfg({})",
            crate::HAS_THEOREMS_CFG
        )];
        if has_theorems {
            lines.push(format!("cargo::rustc-cfg={}", crate::HAS_THEOREMS_CFG));
        }
        for path in paths.into_iter().map(Utf8Path::as_str) {
            if representable(path) {
                lines.push(format!("cargo::rerun-if-changed={path}"));
            } else {
                lines.push(format!(
                    "cargo::warning={}: \"{}\"",
                    crate::BuildDiagnosticCode::UnwatchedPath,
                    esc(path)
                ));
            }
        }
        Self { lines }
    }

    /// Returns directives in the order they must be printed to Cargo.
    ///
    /// ```text
    /// directives.lines().next() // Some("cargo::rustc-check-cfg=cfg(theoremc_has_theorems)")
    /// ```
    pub fn lines(&self) -> impl Iterator<Item = &str> {
        self.lines.iter().map(String::as_str)
    }
}

/// Renders one failure directive with an escaped, single-line message.
pub(crate) fn failure_line(code: &str, message: &str) -> String {
    format!("cargo::error={code}: {}", sanitize(message))
}

#[cfg(test)]
mod tests {
    //! Tests that Cargo directive output stays ordered and line-safe.

    use camino::Utf8Path;

    use super::{CargoDirectives, failure_line};

    #[test]
    fn directives_warn_for_unrepresentable_path_without_injecting_lines() {
        let ordinary = Utf8Path::new("theorems/ok.theorem");
        let injected = Utf8Path::new("theorems/x\ncargo::rustc-cfg=injected");
        let directives = CargoDirectives::new(true, [ordinary, injected]);
        let lines: Vec<_> = directives.lines().collect();
        assert_eq!(
            lines,
            [
                "cargo::rustc-check-cfg=cfg(theoremc_has_theorems)",
                "cargo::rustc-cfg=theoremc_has_theorems",
                "cargo::rerun-if-changed=theorems/ok.theorem",
                r#"cargo::warning=build.unwatched_path: "theorems/x\ncargo::rustc-cfg=injected""#,
            ],
            "the unsafe path must produce one escaped warning and no injected cfg"
        );
    }

    #[test]
    fn failure_message_is_one_cargo_error_line() {
        let line = failure_line("build.discovery_io", "bad\npath\t ");
        assert_eq!(
            line, "cargo::error=build.discovery_io: bad\\u{A}path\\u{9}\\u{20}",
            "controls and trailing space are escaped"
        );
        assert!(
            !line.contains('\n'),
            "failure directive contains no raw line break"
        );
        assert!(
            !line.chars().last().is_some_and(char::is_whitespace),
            "failure directive does not end with whitespace"
        );
    }

    #[test]
    fn cfg_is_omitted_for_an_empty_suite() {
        let directives = CargoDirectives::new(false, [Utf8Path::new("theorems")]);
        let lines: Vec<_> = directives.lines().collect();
        assert_eq!(
            lines.len(),
            2,
            "empty suite still declares cfg and root watch"
        );
        assert!(
            !lines
                .iter()
                .any(|line| line.contains("rustc-cfg=theoremc_has_theorems")),
            "empty suite does not enable cfg"
        );
    }
    /// The empty success block is the stable minimal output family.
    #[test]
    fn empty_success_snapshot() {
        let directives = CargoDirectives::new(false, [Utf8Path::new("theorems")]);
        insta::assert_debug_snapshot!(directives.lines().collect::<Vec<_>>(), @r#"
 [
     "cargo::rustc-check-cfg=cfg(theoremc_has_theorems)",
     "cargo::rerun-if-changed=theorems",
 ]
 "#);
    }
    /// Normal theorems enable the cfg before watches.
    #[test]
    fn theorem_success_snapshot() {
        let directives = CargoDirectives::new(
            true,
            [
                Utf8Path::new("theorems"),
                Utf8Path::new("theorems/a.theorem"),
            ],
        );
        insta::assert_debug_snapshot!(directives.lines().collect::<Vec<_>>(), @r#"
 [
     "cargo::rustc-check-cfg=cfg(theoremc_has_theorems)",
     "cargo::rustc-cfg=theoremc_has_theorems",
     "cargo::rerun-if-changed=theorems",
     "cargo::rerun-if-changed=theorems/a.theorem",
 ]
 "#);
    }
    /// A skipped exact watch becomes one warning in place.
    #[test]
    fn warning_success_snapshot() {
        let directives = CargoDirectives::new(
            false,
            [
                Utf8Path::new("theorems"),
                Utf8Path::new("theorems/trailing "),
            ],
        );
        insta::assert_debug_snapshot!(directives.lines().collect::<Vec<_>>(), @r#"
 [
     "cargo::rustc-check-cfg=cfg(theoremc_has_theorems)",
     "cargo::rerun-if-changed=theorems",
     "cargo::warning=build.unwatched_path: \"theorems/trailing \"",
 ]
 "#);
    }
}
