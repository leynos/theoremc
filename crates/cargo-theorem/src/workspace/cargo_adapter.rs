//! The only code that knows Cargo's command line.
//!
//! The adapter turns a [`ManifestAnchor`] into one bounded
//! `cargo metadata --format-version=1 --no-deps --offline` run, checks the
//! explicit manifest before spawning anything, and translates the retained
//! output into a [`WorkspaceSnapshot`]. It never parses `Cargo.toml`.
//!
//! The explicit-manifest check opens the manifest's parent directory with
//! ambient authority. That is deliberate: this module is the Cargo boundary,
//! and an explicit selector names a path the caller supplied rather than a
//! path discovered from project configuration. A missing path stays a usage
//! error; any other filesystem failure is preserved as an unreadable manifest.

use std::{
    ffi::{OsStr, OsString},
    time::Duration,
};

use camino::{Utf8Path, Utf8PathBuf};
use cap_std::{ambient_authority, fs_utf8::Dir};
use cargo_metadata::MetadataCommand;
use ortho_config::EnvSource;
use theoremc_runner::{
    CommandError, CommandRequest, CommandRunner, CommandSpec, ProcessExit, StreamLimit,
};

use super::error::{MetadataError, MetadataFailure};
use super::metadata::snapshot_from_metadata;
use super::metadata_load::MetadataLoad;
use super::model::ManifestAnchor;

/// Deadline for the metadata child.
const METADATA_DEADLINE: Duration = Duration::from_secs(30);
/// Retained stdout bound, with policy `Fail`.
const STDOUT_LIMIT_BYTES: usize = 16 * 1024 * 1024;
/// Retained stderr bound, with policy `Truncate`.
const STDERR_LIMIT_BYTES: usize = 64 * 1024;
/// Bytes of stderr kept for a failure diagnostic.
const STDERR_EXCERPT_BYTES: usize = 4 * 1024;

/// The Cargo executable to invoke.
///
/// Cargo sets `CARGO` for external subcommands, which bypasses the rustup
/// proxy and any toolchain download. Direct invocation falls back to `cargo`.
///
/// # Examples
///
/// ```
/// use cargo_theorem::workspace::CargoProgram;
/// use ortho_config::MapEnv;
///
/// let env = MapEnv::new().with_var("CARGO", "/toolchains/stable/bin/cargo");
/// assert_eq!(
///     CargoProgram::from_env(&env).as_os_str(),
///     std::ffi::OsStr::new("/toolchains/stable/bin/cargo")
/// );
/// assert_eq!(
///     CargoProgram::from_env(&MapEnv::new()).as_os_str(),
///     std::ffi::OsStr::new("cargo")
/// );
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct CargoProgram(OsString);

impl CargoProgram {
    /// Read `CARGO` from the injected environment, falling back to `cargo`.
    ///
    /// An empty value is treated as absent.
    ///
    /// # Examples
    ///
    /// ```
    /// use cargo_theorem::workspace::CargoProgram;
    /// use ortho_config::MapEnv;
    ///
    /// let env = MapEnv::new().with_var("CARGO", "");
    /// assert_eq!(CargoProgram::from_env(&env).as_os_str(), "cargo");
    /// ```
    #[must_use]
    pub fn from_env(env: &dyn EnvSource) -> Self {
        match env.get("CARGO") {
            Some(value) if !value.is_empty() => Self(value),
            _ => Self(OsString::from("cargo")),
        }
    }

    /// Return the program as an operating-system string.
    ///
    /// # Examples
    ///
    /// ```
    /// use cargo_theorem::workspace::CargoProgram;
    /// use ortho_config::MapEnv;
    ///
    /// let program = CargoProgram::from_env(&MapEnv::new());
    /// assert_eq!(program.as_os_str(), "cargo");
    /// ```
    #[must_use]
    pub fn as_os_str(&self) -> &OsStr {
        &self.0
    }
}

/// A `cargo metadata` loader over one injected command runner.
///
/// # Examples
///
/// ```
/// use cargo_theorem::workspace::{CargoMetadataSource, CargoProgram};
/// use ortho_config::MapEnv;
/// use theoremc_runner::{CommandError, CommandOutput, CommandRequest, CommandRunner, CommandSpec};
///
/// struct Unused;
/// impl CommandRunner for Unused {
///     fn run(&self, request: &CommandRequest<'_>) -> Result<CommandOutput, CommandError> {
///         Err(CommandError::TimedOut {
///             deadline: request.spec().deadline,
///         })
///     }
/// }
///
/// let source = CargoMetadataSource::new(Unused, CargoProgram::from_env(&MapEnv::new()));
/// assert_eq!(source.program().as_os_str(), "cargo");
/// ```
#[derive(Debug, Clone)]
#[non_exhaustive]
pub struct CargoMetadataSource<R> {
    /// The injected command runner.
    runner: R,
    /// The Cargo program to invoke.
    program: CargoProgram,
}

impl<R: CommandRunner> CargoMetadataSource<R> {
    /// Build a source from an injected runner and program.
    ///
    /// # Examples
    ///
    /// ```
    /// # use cargo_theorem::workspace::{CargoMetadataSource, CargoProgram};
    /// # use ortho_config::MapEnv;
    /// # use theoremc_runner::{CommandError, CommandOutput, CommandRequest, CommandRunner, CommandSpec};
    /// # struct Unused;
    /// # impl CommandRunner for Unused {
    /// #     fn run(&self, request: &CommandRequest<'_>) -> Result<CommandOutput, CommandError> {
    /// #         Err(CommandError::TimedOut {
    /// #             deadline: request.spec().deadline,
    /// #         })
    /// #     }
    /// # }
    /// let source = CargoMetadataSource::new(Unused, CargoProgram::from_env(&MapEnv::new()));
    /// assert_eq!(source.program().as_os_str(), "cargo");
    /// ```
    #[must_use]
    pub const fn new(runner: R, program: CargoProgram) -> Self {
        Self { runner, program }
    }

    /// Return the Cargo program this source invokes.
    ///
    /// # Examples
    ///
    /// ```
    /// # use cargo_theorem::workspace::{CargoMetadataSource, CargoProgram};
    /// # use ortho_config::MapEnv;
    /// # use theoremc_runner::{CommandError, CommandOutput, CommandRequest, CommandRunner, CommandSpec};
    /// # struct Unused;
    /// # impl CommandRunner for Unused {
    /// #     fn run(&self, request: &CommandRequest<'_>) -> Result<CommandOutput, CommandError> {
    /// #         Err(CommandError::TimedOut {
    /// #             deadline: request.spec().deadline,
    /// #         })
    /// #     }
    /// # }
    /// let source = CargoMetadataSource::new(Unused, CargoProgram::from_env(&MapEnv::new()));
    /// assert_eq!(source.program().as_os_str(), "cargo");
    /// ```
    #[must_use]
    pub const fn program(&self) -> &CargoProgram {
        &self.program
    }

    /// Load and translate the workspace for one anchor.
    ///
    /// # Errors
    ///
    /// Returns [`MetadataError`] for an invalid explicit manifest, a failed or
    /// timed-out Cargo run, or a document that cannot be translated.
    ///
    /// # Examples
    ///
    /// ```
    /// # use cargo_theorem::workspace::{CargoMetadataSource, CargoProgram, ManifestAnchor, MetadataError};
    /// # use camino::Utf8PathBuf;
    /// # use ortho_config::MapEnv;
    /// # use theoremc_runner::{CommandError, CommandOutput, CommandRequest, CommandRunner, CommandSpec};
    /// # struct Fails;
    /// # impl CommandRunner for Fails {
    /// #     fn run(&self, request: &CommandRequest<'_>) -> Result<CommandOutput, CommandError> {
    /// #         Err(CommandError::TimedOut {
    /// #             deadline: request.spec().deadline,
    /// #         })
    /// #     }
    /// # }
    /// let source = CargoMetadataSource::new(Fails, CargoProgram::from_env(&MapEnv::new()));
    /// let anchor = ManifestAnchor::Discover { start_dir: Utf8PathBuf::from(".") };
    /// assert!(matches!(
    ///     source.load(&anchor),
    ///     Err(MetadataError::CargoTimedOut { .. })
    /// ));
    /// ```
    pub fn load(&self, anchor: &ManifestAnchor) -> Result<MetadataLoad, MetadataError> {
        let manifest = validate_manifest(anchor)?;
        let spec = metadata_command(anchor, manifest.as_deref(), &self.program);
        let output = self
            .runner
            .run(&CommandRequest::new(&spec))
            .map_err(|error| self.map_command_error(error))?;
        check_exit(&output, manifest.as_deref())?;
        let document = std::str::from_utf8(&output.stdout.bytes).map_err(|_| {
            MetadataError::CargoMetadataInvalid {
                reason: String::from("the metadata document is not UTF-8"),
            }
        })?;
        let metadata = MetadataCommand::parse(document).map_err(|error| {
            MetadataError::CargoMetadataInvalid {
                reason: error.to_string(),
            }
        })?;
        let snapshot = snapshot_from_metadata(&metadata)?;
        Ok(MetadataLoad {
            snapshot,
            stderr_truncated: output.stderr.truncated,
            stderr_bytes_seen: output.stderr.bytes_seen,
        })
    }

    /// Map a runner failure to the diagnostic taxonomy.
    fn map_command_error(&self, error: CommandError) -> MetadataError {
        match error {
            CommandError::Spawn { program, source } => MetadataError::CargoUnavailable {
                program: program.to_string_lossy().into_owned(),
                source,
            },
            CommandError::TimedOut { .. } | CommandError::StreamsHeldOpen { .. } => {
                MetadataError::CargoTimedOut {
                    deadline_ms: duration_ms(METADATA_DEADLINE),
                }
            }
            CommandError::StdoutLimitExceeded { limit_bytes }
            | CommandError::StderrLimitExceeded { limit_bytes } => {
                MetadataError::CargoOutputLimit { limit_bytes }
            }
            CommandError::Cleanup { source } => MetadataError::CargoCleanupFailed {
                program: self.program.as_os_str().to_string_lossy().into_owned(),
                source,
            },
            CommandError::Io { source } => MetadataError::CargoUnavailable {
                program: self.program.as_os_str().to_string_lossy().into_owned(),
                source,
            },
            _ => MetadataError::CargoUnavailable {
                program: self.program.as_os_str().to_string_lossy().into_owned(),
                source: std::io::Error::other("unexpected command-runner failure"),
            },
        }
    }
}

/// Validate an explicit manifest and return its path relative to the start
/// directory's absolute form.
fn validate_manifest(anchor: &ManifestAnchor) -> Result<Option<Utf8PathBuf>, MetadataError> {
    let ManifestAnchor::Explicit {
        start_dir,
        manifest_path,
    } = anchor
    else {
        return Ok(None);
    };
    if manifest_path.file_name() != Some("Cargo.toml") {
        return Err(MetadataError::ManifestInvalidName {
            manifest_path: manifest_path.clone(),
        });
    }
    // Cargo resolves a relative `--manifest-path` against its working
    // directory, which is `start_dir`. Validate and pass an absolute path so
    // that a relative `start_dir` cannot be applied twice.
    let resolved = if manifest_path.is_absolute() {
        manifest_path.clone()
    } else {
        let absolute_start =
            std::path::absolute(start_dir).map_err(|source| MetadataError::ManifestUnreadable {
                manifest_path: start_dir.join(manifest_path),
                source,
            })?;
        Utf8PathBuf::from_path_buf(absolute_start.join(manifest_path)).map_err(|path| {
            MetadataError::ManifestUnreadable {
                manifest_path: Utf8PathBuf::from(path.to_string_lossy().into_owned()),
                source: std::io::Error::other("the manifest path is not UTF-8"),
            }
        })?
    };
    let Some(parent) = resolved.parent() else {
        return Err(MetadataError::ManifestNotFound {
            manifest_path: resolved,
        });
    };
    let directory = Dir::open_ambient_dir(parent, ambient_authority())
        .map_err(|source| manifest_io_error(&resolved, source))?;
    let metadata = directory
        .metadata("Cargo.toml")
        .map_err(|source| manifest_io_error(&resolved, source))?;
    if !metadata.is_file() {
        return Err(MetadataError::ManifestNotFound {
            manifest_path: resolved,
        });
    }
    Ok(Some(resolved))
}

/// Classify a filesystem failure while inspecting an explicit manifest.
///
/// A missing path is a usage error; any other failure is an operational
/// problem that must not be reported as a bad selector.
fn manifest_io_error(manifest_path: &Utf8Path, source: std::io::Error) -> MetadataError {
    if source.kind() == std::io::ErrorKind::NotFound {
        return MetadataError::ManifestNotFound {
            manifest_path: manifest_path.to_path_buf(),
        };
    }
    MetadataError::ManifestUnreadable {
        manifest_path: manifest_path.to_path_buf(),
        source,
    }
}

/// Build the bounded `cargo metadata` invocation.
fn metadata_command(
    anchor: &ManifestAnchor,
    manifest: Option<&Utf8Path>,
    program: &CargoProgram,
) -> CommandSpec {
    let mut argv = ["metadata", "--format-version=1", "--no-deps", "--offline"]
        .into_iter()
        .map(OsString::from)
        .collect::<Vec<_>>();
    if let Some(path) = manifest {
        argv.push(OsString::from("--manifest-path"));
        argv.push(path.as_os_str().to_os_string());
    }
    CommandSpec::new(program.as_os_str(), argv, anchor.start_dir().as_std_path())
        .with_env([("RUSTUP_AUTO_INSTALL", "0"), ("CARGO_TERM_COLOR", "never")])
        .with_stdout(StreamLimit::fail(STDOUT_LIMIT_BYTES))
        .with_stderr(StreamLimit::truncate(STDERR_LIMIT_BYTES))
        .with_deadline(METADATA_DEADLINE)
}

/// Reject a non-zero or signalled Cargo run.
fn check_exit(
    output: &theoremc_runner::CommandOutput,
    manifest: Option<&Utf8Path>,
) -> Result<(), MetadataError> {
    match output.exit {
        ProcessExit::Signal(signal) => Err(MetadataError::CargoTerminated { signal }),
        ProcessExit::Code(0) => Ok(()),
        ProcessExit::Code(exit_code) => Err(MetadataError::WorkspaceMetadataFailed(Box::new(
            MetadataFailure {
                exit_code,
                stderr_excerpt: stderr_excerpt(&output.stderr.bytes),
                stderr_truncated: output.stderr.truncated,
                manifest_path: manifest.map(Utf8Path::to_path_buf),
            },
        ))),
        // `ProcessExit` is non-exhaustive. An unknown status cannot occur for
        // a child this platform created, so it is treated as an unavailable
        // tool rather than guessed into an exit code.
        _ => Err(MetadataError::CargoUnavailable {
            program: String::from("cargo"),
            source: std::io::Error::other("the child reported an unknown exit status"),
        }),
    }
}

/// Return the last four KiB of stderr as lossy UTF-8.
fn stderr_excerpt(bytes: &[u8]) -> String {
    let start = bytes.len().saturating_sub(STDERR_EXCERPT_BYTES);
    String::from_utf8_lossy(bytes.get(start..).unwrap_or_default()).into_owned()
}

/// Convert a duration to whole milliseconds for diagnostics.
fn duration_ms(duration: Duration) -> u64 {
    u64::try_from(duration.as_millis()).unwrap_or(u64::MAX)
}
#[cfg(test)]
#[path = "cargo_adapter_tests.rs"]
mod tests;
