//! Command-line selector arguments for project commands.
//!
//! The selectors are flattened into each project command. They are never
//! declared Clap-global, because `context` must not accept them. Two structs
//! serve the two shapes: a workspace-capable set for read-only and
//! workspace-wide commands, and a single-package set for single-target
//! mutation commands whose help must not advertise `--workspace`.

use camino::Utf8PathBuf;
use clap::Args;

use super::error::SelectionError;
use super::model::ManifestAnchor;
use super::spec::PackageSpec;
use super::{ResolutionInput, SelectionRequest};

/// Selectors for read-only and workspace-capable project commands.
///
/// `--package` conflicts with `--workspace`, and `--exclude` requires
/// `--workspace`; Clap enforces both, so they render as the existing
/// `cli.usage` diagnostic. `--exclude` is only read when `--workspace` is
/// selected, which Clap guarantees for any value produced by parsing.
///
/// # Examples
///
/// ```
/// use cargo_theorem::workspace::WorkspaceSelectorArgs;
/// use clap::Parser;
///
/// #[derive(Debug, Parser)]
/// struct TestCli {
///     #[command(flatten)]
///     selectors: WorkspaceSelectorArgs,
/// }
///
/// let cli = TestCli::try_parse_from(["test", "--package", "app"]).expect("valid selectors");
/// assert_eq!(cli.selectors.packages, ["app"]);
/// ```
#[derive(Debug, Clone, Default, Args)]
#[non_exhaustive]
pub struct WorkspaceSelectorArgs {
    /// Use this Cargo manifest instead of discovering one.
    #[arg(long, value_name = "PATH")]
    pub manifest_path: Option<Utf8PathBuf>,
    /// Select one workspace member; may be repeated.
    #[arg(long = "package", value_name = "SPEC", conflicts_with = "workspace")]
    pub packages: Vec<String>,
    /// Select every workspace member.
    #[arg(long)]
    pub workspace: bool,
    /// Remove a member from a workspace selection; may be repeated.
    #[arg(long, value_name = "SPEC", requires = "workspace")]
    pub exclude: Vec<String>,
}

impl WorkspaceSelectorArgs {
    /// Turn parsed selectors into one resolution input.
    ///
    /// # Errors
    ///
    /// Returns [`SelectionError::Spec`] when a package or exclude
    /// specification is malformed or contains glob metacharacters. Malformed
    /// specifications are rejected before Cargo runs.
    ///
    /// # Examples
    ///
    /// ```
    /// use cargo_theorem::workspace::{SelectionRequest, WorkspaceSelectorArgs};
    /// use camino::Utf8PathBuf;
    ///
    /// let mut selectors = WorkspaceSelectorArgs::default();
    /// selectors.packages = vec![String::from("app")];
    /// let input = selectors
    ///     .into_input(Utf8PathBuf::from("."))
    ///     .expect("the selector is valid");
    /// assert!(matches!(input.request, SelectionRequest::Packages(_)));
    /// ```
    pub fn into_input(self, start_dir: Utf8PathBuf) -> Result<ResolutionInput, SelectionError> {
        let anchor = match self.manifest_path {
            Some(manifest_path) => ManifestAnchor::Explicit {
                start_dir,
                manifest_path,
            },
            None => ManifestAnchor::Discover { start_dir },
        };
        let request = if self.workspace {
            SelectionRequest::Workspace {
                exclude: parse_specs(&self.exclude)?,
            }
        } else if self.packages.is_empty() {
            SelectionRequest::Default
        } else {
            SelectionRequest::Packages(parse_specs(&self.packages)?)
        };
        Ok(ResolutionInput { anchor, request })
    }
}

/// Selectors for a single-target mutation command.
///
/// `--package` may appear at most once, so the command either mutates the one
/// named package or the one Cargo would select by default.
///
/// # Examples
///
/// ```
/// use cargo_theorem::workspace::SinglePackageArgs;
/// use clap::Parser;
///
/// #[derive(Debug, Parser)]
/// struct TestCli {
///     #[command(flatten)]
///     selectors: SinglePackageArgs,
/// }
///
/// let cli = TestCli::try_parse_from(["test", "--package", "app"]).expect("valid selectors");
/// assert_eq!(cli.selectors.package.as_deref(), Some("app"));
/// ```
#[derive(Debug, Clone, Default, Args)]
#[non_exhaustive]
pub struct SinglePackageArgs {
    /// Use this Cargo manifest instead of discovering one.
    #[arg(long, value_name = "PATH")]
    pub manifest_path: Option<Utf8PathBuf>,
    /// Select one workspace member.
    #[arg(long = "package", value_name = "SPEC")]
    pub package: Option<String>,
}

impl SinglePackageArgs {
    /// Turn parsed selectors into one resolution input.
    ///
    /// # Errors
    ///
    /// Returns [`SelectionError::Spec`] when the package specification is
    /// malformed or contains glob metacharacters.
    ///
    /// # Examples
    ///
    /// ```
    /// use cargo_theorem::workspace::{SelectionRequest, SinglePackageArgs};
    /// use camino::Utf8PathBuf;
    ///
    /// let mut selectors = SinglePackageArgs::default();
    /// selectors.package = Some(String::from("app"));
    /// let input = selectors
    ///     .into_input(Utf8PathBuf::from("."))
    ///     .expect("the selector is valid");
    /// assert!(matches!(input.request, SelectionRequest::Packages(_)));
    /// ```
    pub fn into_input(self, start_dir: Utf8PathBuf) -> Result<ResolutionInput, SelectionError> {
        let anchor = match self.manifest_path {
            Some(manifest_path) => ManifestAnchor::Explicit {
                start_dir,
                manifest_path,
            },
            None => ManifestAnchor::Discover { start_dir },
        };
        let request = match self.package {
            Some(package) => SelectionRequest::Packages(vec![PackageSpec::parse(&package)?]),
            None => SelectionRequest::Default,
        };
        Ok(ResolutionInput { anchor, request })
    }
}

/// Parse every specification, failing on the first malformed one.
fn parse_specs(texts: &[String]) -> Result<Vec<PackageSpec>, SelectionError> {
    texts
        .iter()
        .map(|text| PackageSpec::parse(text).map_err(SelectionError::from))
        .collect()
}

#[cfg(test)]
#[path = "selectors_tests.rs"]
mod tests;
