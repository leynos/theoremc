//! Captures Cargo's manifest and output directories at the process boundary.
//!
//! The injected lookup keeps environment-dependent behaviour testable while
//! preserving one production site for process environment access.

use std::{env, error::Error};

use camino::{Utf8Path, Utf8PathBuf};

use crate::error::BuildScriptError;

/// The two Cargo-provided paths needed to prepare a generated theorem suite.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct BuildScriptContext {
    /// Manifest directory of the crate whose theorem tree is discovered.
    manifest_dir: Utf8PathBuf,
    /// Output directory Cargo expects the generated suite to be written into.
    out_dir: Utf8PathBuf,
}

impl BuildScriptContext {
    /// Carries explicit crate and output paths into build preparation.
    ///
    /// # Examples
    ///
    /// ```text
    /// use camino::Utf8PathBuf;
    /// let context = BuildScriptContext::new(
    ///     Utf8PathBuf::from("crate"),
    ///     Utf8PathBuf::from("target/out"),
    /// );
    /// assert_eq!(context.manifest_dir().as_str(), "crate", "manifest path is retained");
    /// ```
    #[must_use]
    pub(crate) const fn new(manifest_dir: Utf8PathBuf, out_dir: Utf8PathBuf) -> Self {
        Self {
            manifest_dir,
            out_dir,
        }
    }

    /// Returns the manifest directory used for theorem discovery.
    #[must_use]
    pub(crate) fn manifest_dir(&self) -> &Utf8Path {
        &self.manifest_dir
    }

    /// Returns the output directory used for the generated suite.
    #[must_use]
    pub(crate) fn out_dir(&self) -> &Utf8Path {
        &self.out_dir
    }

    /// Reads Cargo's two required paths at the build-script composition root.
    ///
    /// # Errors
    ///
    /// Returns a typed error naming the missing or non-Unicode variable.
    #[expect(
        clippy::disallowed_methods,
        reason = "Cargo provides the manifest and output paths only through the build-script environment"
    )]
    pub(crate) fn from_cargo_env() -> Result<Self, BuildScriptError> {
        Self::from_lookup(env::var)
    }

    /// Reads required variables in order through an injected environment lookup.
    ///
    /// A failed manifest lookup short-circuits before `OUT_DIR` is requested.
    pub(crate) fn from_lookup(
        mut read: impl FnMut(&'static str) -> Result<String, env::VarError>,
    ) -> Result<Self, BuildScriptError> {
        let manifest_dir = required_path("CARGO_MANIFEST_DIR", &mut read)?;
        let out_dir = required_path("OUT_DIR", &mut read)?;
        Ok(Self::new(manifest_dir, out_dir))
    }
}

/// Converts one required Cargo variable into a UTF-8 path.
fn required_path(
    variable: &'static str,
    read: &mut impl FnMut(&'static str) -> Result<String, env::VarError>,
) -> Result<Utf8PathBuf, BuildScriptError> {
    read(variable)
        .map(Utf8PathBuf::from)
        .map_err(|source| BuildScriptError::Environment { variable, source })
}

/// Compile-time assertion that context errors preserve standard error traits.
const _: fn() = || {
    /// Requires errors to remain transferable across application boundaries.
    const fn assert_error<T: Error + Send + Sync + 'static>() {}
    assert_error::<BuildScriptError>();
};
#[cfg(test)]
mod tests {
    //! Tests for injected Cargo environment reads and path retention.

    use std::env;

    use camino::Utf8PathBuf;
    use rstest::rstest;

    use super::BuildScriptContext;
    use crate::error::BuildScriptError;

    /// Supplies Cargo paths through a deterministic lookup closure.
    fn read_path(variable: &'static str) -> Result<String, env::VarError> {
        match variable {
            "CARGO_MANIFEST_DIR" => Ok("crate".to_owned()),
            "OUT_DIR" => Ok("target/out".to_owned()),
            _ => Err(env::VarError::NotPresent),
        }
    }

    #[test]
    fn explicit_context_retains_both_paths() {
        let context =
            BuildScriptContext::new(Utf8PathBuf::from("crate"), Utf8PathBuf::from("target/out"));

        assert_eq!(
            context.manifest_dir().as_str(),
            "crate",
            "manifest path is retained"
        );
        assert_eq!(
            context.out_dir().as_str(),
            "target/out",
            "output path is retained"
        );
    }

    #[test]
    fn lookup_reads_manifest_then_output() {
        let mut calls = Vec::new();
        let context = BuildScriptContext::from_lookup(|variable| {
            calls.push(variable);
            read_path(variable)
        })
        .expect("both supplied Cargo paths must form a context");

        assert_eq!(
            context.manifest_dir().as_str(),
            "crate",
            "manifest lookup maps to manifest path"
        );
        assert_eq!(
            context.out_dir().as_str(),
            "target/out",
            "output lookup maps to output path"
        );
        assert_eq!(
            calls,
            ["CARGO_MANIFEST_DIR", "OUT_DIR"],
            "lookup order follows Cargo's context fields"
        );
    }

    #[rstest]
    #[case::manifest("CARGO_MANIFEST_DIR")]
    #[case::out_dir("OUT_DIR")]
    fn lookup_reports_the_missing_variable(#[case] missing: &'static str) {
        let result = BuildScriptContext::from_lookup(|variable| {
            if variable == missing {
                Err(env::VarError::NotPresent)
            } else {
                read_path(variable)
            }
        });

        assert_eq!(
            result
                .err()
                .map(|error| match error {
                    BuildScriptError::Environment { variable, source } =>
                        (variable, source.to_string()),
                    other => ("unexpected", other.to_string()),
                })
                .map(|(variable, _)| variable),
            Some(missing),
            "the error names the environment variable that was absent",
        );
    }

    #[rstest]
    #[case::manifest("CARGO_MANIFEST_DIR")]
    #[case::out_dir("OUT_DIR")]
    fn lookup_reports_non_unicode_values(#[case] invalid: &'static str) {
        let result = BuildScriptContext::from_lookup(|variable| {
            if variable == invalid {
                Err(env::VarError::NotUnicode("invalid bytes".into()))
            } else {
                read_path(variable)
            }
        });

        assert!(
            matches!(
                result,
                Err(BuildScriptError::Environment { variable, source: env::VarError::NotUnicode(_) })
                    if variable == invalid
            ),
            "non-Unicode values retain their variable name and error kind"
        );
    }

    #[test]
    fn failed_manifest_lookup_does_not_read_output_directory() {
        let mut calls = Vec::new();
        let result = BuildScriptContext::from_lookup(|variable| {
            calls.push(variable);
            Err(env::VarError::NotPresent)
        });

        assert!(
            result.is_err(),
            "the absent manifest path fails context creation"
        );
        assert_eq!(
            calls,
            ["CARGO_MANIFEST_DIR"],
            "the first lookup failure short-circuits"
        );
    }
}
