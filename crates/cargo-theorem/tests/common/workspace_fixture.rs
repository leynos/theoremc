//! Shared real-Cargo workspace fixtures for the resolution test binaries.
//!
//! Every fixture lives in a fresh temporary directory and declares
//! `[workspace]` at its root, so Cargo never walks up into the theoremc
//! checkout. All helpers return `Result`; assertions live in the tests.

use anyhow::{Context, Result, ensure};
use camino::{Utf8Path, Utf8PathBuf};
use cap_std::{ambient_authority, fs_utf8::Dir};
use cargo_theorem::workspace::{
    CargoMetadataSource, CargoProgram, ManifestAnchor, ResolutionInput, ResolvedSelection,
    SelectionRequest, resolve_selection,
};
use ortho_config::MapEnv;
use theoremc_runner::SystemCommandRunner;

/// A resolution result as the library returns it.
pub type ResolveResult =
    std::result::Result<ResolvedSelection, cargo_theorem::workspace::ResolutionError>;

/// The virtual workspace root from the `ExecPlan`.
const VIRTUAL_ROOT: &str = concat!(
    "[workspace]\n",
    "resolver = \"3\"\n",
    "members = [\"app\", \"foo\", \"foo_bar\", \"foo-bar\"]\n",
    "exclude = [\"vendor/foo\"]\n",
    "default-members = [\"app\", \"foo\"]\n",
);

/// An `app` package that depends on the excluded `vendor/foo`.
const APP_MANIFEST: &str = concat!(
    "[package]\n",
    "name = \"app\"\n",
    "version = \"0.1.0\"\n",
    "edition = \"2024\"\n",
    "\n",
    "[dependencies]\n",
    "foo = { path = \"../vendor/foo\" }\n",
);

/// A non-virtual root package whose only member is itself.
const ROOT_PACKAGE_MANIFEST: &str = concat!(
    "[workspace]\n",
    "resolver = \"3\"\n",
    "\n",
    "[package]\n",
    "name = \"root\"\n",
    "version = \"0.1.0\"\n",
    "edition = \"2024\"\n",
);

/// A rustup toolchain file pinning a channel that cannot exist.
const UNINSTALLED_TOOLCHAIN: &str = concat!(
    "[toolchain]\n",
    "channel = \"theoremc-test-nonexistent-toolchain\"\n",
);

/// One fixture workspace in a temporary directory.
pub struct WorkspaceFixture {
    /// Owns the temporary directory for the fixture's lifetime.
    #[expect(
        dead_code,
        reason = "the field is never read; it exists to keep the temporary directory alive"
    )]
    directory: tempfile::TempDir,
    /// UTF-8 form of the fixture root.
    root: Utf8PathBuf,
}

impl WorkspaceFixture {
    /// Create an empty fixture directory.
    pub fn empty() -> Result<Self> {
        let directory = tempfile::tempdir().context("a temporary directory must be created")?;
        let root = Utf8PathBuf::from_path_buf(directory.path().to_path_buf())
            .map_err(|path| anyhow::anyhow!("the fixture path is not UTF-8: {}", path.display()))?;
        Ok(Self { directory, root })
    }

    /// Build the virtual workspace from the `ExecPlan`.
    pub fn virtual_workspace() -> Result<Self> {
        let fixture = Self::empty()?;
        fixture.write("Cargo.toml", VIRTUAL_ROOT)?;
        fixture.write("app/Cargo.toml", APP_MANIFEST)?;
        fixture.write("app/src/lib.rs", "")?;
        for name in ["foo", "foo_bar", "foo-bar"] {
            fixture.write(&format!("{name}/Cargo.toml"), &manifest(name, "0.1.0"))?;
            fixture.write(&format!("{name}/src/lib.rs"), "")?;
        }
        fixture.write("vendor/foo/Cargo.toml", &manifest("foo", "0.2.0"))?;
        fixture.write("vendor/foo/src/lib.rs", "")?;
        Ok(fixture)
    }

    /// Build a workspace whose only member has a combining mark in its name.
    pub fn combining_name() -> Result<Self> {
        let fixture = Self::empty()?;
        fixture.write(
            "Cargo.toml",
            "[workspace]\nresolver = \"3\"\nmembers = [\"combining\"]\n",
        )?;
        let name = "cafe\u{0301}";
        fixture.write(
            "combining/Cargo.toml",
            &format!("[package]\nname = \"{name}\"\nversion = \"0.1.0\"\nedition = \"2024\"\n"),
        )?;
        fixture.write("combining/src/lib.rs", "")?;
        Ok(fixture)
    }

    /// Build a non-virtual root package whose only default member is itself.
    pub fn root_package() -> Result<Self> {
        let fixture = Self::empty()?;
        fixture.write("Cargo.toml", ROOT_PACKAGE_MANIFEST)?;
        fixture.write("src/lib.rs", "")?;
        Ok(fixture)
    }

    /// Build the virtual workspace with one malformed member manifest.
    pub fn malformed_member() -> Result<Self> {
        let fixture = Self::virtual_workspace()?;
        fixture.write("app/Cargo.toml", "[package\nname = \"app\"\n")?;
        Ok(fixture)
    }

    /// Build the virtual workspace with an uninstallable pinned toolchain.
    pub fn uninstalled_toolchain() -> Result<Self> {
        let fixture = Self::virtual_workspace()?;
        fixture.write("rust-toolchain.toml", UNINSTALLED_TOOLCHAIN)?;
        Ok(fixture)
    }

    /// Return the fixture root.
    pub fn root(&self) -> &Utf8Path {
        &self.root
    }

    /// Write one file, creating its parent directories.
    pub fn write(&self, relative: &str, contents: &str) -> Result<()> {
        let directory = self.capability()?;
        if let Some(parent) = Utf8Path::new(relative)
            .parent()
            .filter(|parent| !parent.as_str().is_empty())
        {
            directory
                .create_dir_all(parent)
                .with_context(|| format!("could not create {parent}"))?;
        }
        directory
            .write(relative, contents)
            .with_context(|| format!("could not write {relative}"))
    }

    /// Read one file from the fixture.
    pub fn read(&self, relative: &str) -> Result<String> {
        let bytes = self
            .capability()?
            .read(relative)
            .with_context(|| format!("could not read {relative}"))?;
        String::from_utf8(bytes).context("the fixture file is not UTF-8")
    }

    /// Return every entry's relative path and bytes, sorted by path.
    ///
    /// Directories are recorded with empty bytes so that creating or removing
    /// one is visible to the comparison.
    pub fn snapshot_tree(&self) -> Result<Vec<(Utf8PathBuf, Vec<u8>)>> {
        let mut entries = Vec::new();
        collect(Utf8Path::new(""), &self.capability()?, &mut entries)?;
        entries.sort_by(|left, right| left.0.cmp(&right.0));
        Ok(entries)
    }

    /// Return whether a relative path exists in the fixture.
    pub fn exists(&self, relative: &str) -> Result<bool> {
        Ok(self.capability()?.exists(relative))
    }

    /// Open the fixture root as a capability.
    fn capability(&self) -> Result<Dir> {
        Dir::open_ambient_dir(&self.root, ambient_authority()).context("the fixture root must open")
    }
}

/// Build a minimal member manifest.
fn manifest(name: &str, version: &str) -> String {
    format!("[package]\nname = \"{name}\"\nversion = \"{version}\"\nedition = \"2024\"\n")
}

/// Recursively collect a directory tree.
fn collect(
    relative: &Utf8Path,
    directory: &Dir,
    entries: &mut Vec<(Utf8PathBuf, Vec<u8>)>,
) -> Result<()> {
    for entry in directory.entries().context("the directory must list")? {
        let directory_entry = entry.context("the directory entry must be readable")?;
        let name = directory_entry
            .file_name()
            .context("the entry name must be readable")?;
        let path = relative.join(&name);
        let file_type = directory_entry
            .file_type()
            .context("the entry type must be known")?;
        if file_type.is_dir() {
            entries.push((path.clone(), Vec::new()));
            collect(&path, &directory_entry.open_dir()?, entries)?;
        } else if file_type.is_file() {
            entries.push((path, directory.read(&name)?));
        }
    }
    Ok(())
}

/// Resolve with the Cargo that built this test binary.
pub fn resolve(anchor: ManifestAnchor, request: SelectionRequest) -> ResolveResult {
    resolve_input(&ResolutionInput::new(anchor, request))
}

/// Resolve one prepared input with the Cargo that built this test binary.
pub fn resolve_input(input: &ResolutionInput) -> ResolveResult {
    let env = MapEnv::new().with_var("CARGO", env!("CARGO"));
    let source = CargoMetadataSource::new(SystemCommandRunner, CargoProgram::from_env(&env));
    resolve_selection(&source, input)
}

/// Resolve from a directory with no selectors.
pub fn discover_from(start_dir: &Utf8Path) -> ResolveResult {
    resolve(
        ManifestAnchor::Discover {
            start_dir: start_dir.to_path_buf(),
        },
        SelectionRequest::Default,
    )
}

/// Return the selected member names.
pub fn selected_names(resolved: &ResolvedSelection) -> Vec<&str> {
    resolved
        .selection()
        .members()
        .iter()
        .map(|member| member.name().as_str())
        .collect()
}

/// Assert that a resolution failed with the expected diagnostic code.
pub fn expect_failure(
    result: ResolveResult,
    expected: cargo_theorem::diagnostic::DiagnosticCode,
) -> Result<cargo_theorem::diagnostic::Diagnostic> {
    let error = result.err().context("resolution must fail")?;
    let diagnostic = error.diagnostic();
    ensure!(
        diagnostic.code == expected,
        "expected {}, got {}: {diagnostic}",
        expected.as_str(),
        diagnostic.code.as_str()
    );
    Ok(diagnostic)
}

/// Return `target` as a path relative to `base`, both absolute.
pub fn relative_path(base: &Utf8Path, target: &Utf8Path) -> Utf8PathBuf {
    let base_parts = base.components().collect::<Vec<_>>();
    let target_parts = target.components().collect::<Vec<_>>();
    let common = base_parts
        .iter()
        .zip(&target_parts)
        .take_while(|(left, right)| left == right)
        .count();
    let mut relative = Utf8PathBuf::new();
    for _ in base_parts.iter().skip(common) {
        relative.push("..");
    }
    for component in target_parts.iter().skip(common) {
        relative.push(component.as_str());
    }
    relative
}
