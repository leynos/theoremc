//! Composes the fallible service at Cargo's process boundary.
use crate::{context::BuildScriptContext, error::BuildScriptError, prepare_suite};
use cap_std::{ambient_authority, fs_utf8::Dir};
use std::io::{self, Write};
/// Outcome of rendering and flushing one Cargo response.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum RunStatus {
    /// A complete successful response reached the writer.
    Success,
    /// The service failed.
    Failure,
    /// Standard output could not be written or flushed.
    OutputFailure,
}
/// Writes one complete response after all filesystem operations finish.
pub(crate) fn run_build_script(
    context: Result<BuildScriptContext, BuildScriptError>,
    writer: &mut impl Write,
) -> RunStatus {
    let (block, status) = match context.and_then(|value| prepare(&value)) {
        Ok(lines) => (lines, RunStatus::Success),
        Err(error) => (
            format!(
                "{}\n",
                crate::directives::failure_line(error.code().as_str(), &error.to_string())
            ),
            RunStatus::Failure,
        ),
    };
    if writer
        .write_all(block.as_bytes())
        .and_then(|()| writer.flush())
        .is_err()
    {
        return RunStatus::OutputFailure;
    }
    status
}
/// Opens the two capabilities and completes all effects before formatting success.
fn prepare(context: &BuildScriptContext) -> Result<String, BuildScriptError> {
    let open = |path: &camino::Utf8Path| {
        Dir::open_ambient_dir(path, ambient_authority()).map_err(|source| {
            BuildScriptError::OpenDirectory {
                path: path.to_path_buf(),
                source,
            }
        })
    };
    let root = open(context.manifest_dir())?;
    let output = open(context.out_dir())?;
    let suite = prepare_suite(&root).map_err(BuildScriptError::Discovery)?;
    suite.write_to(&output).map_err(BuildScriptError::Suite)?;
    let directives = suite.cargo_directives();
    let mut block = directives.lines().collect::<Vec<_>>().join("\n");
    block.push('\n');
    Ok(block)
}
/// Generates the suite and emits Cargo directives, exiting with status 1 on failure.
///
/// # Examples
/// ```no_run
/// theoremc_build::emit_suite_from_env_or_exit();
/// ```
/// Emitting rerun directives disables Cargo's default package-wide watches.
pub fn emit_suite_from_env_or_exit() {
    match run_build_script(
        BuildScriptContext::from_cargo_env(),
        &mut io::stdout().lock(),
    ) {
        RunStatus::Success => (),
        RunStatus::Failure => std::process::exit(1),
        RunStatus::OutputFailure => {
            let _diagnostic = writeln!(
                io::stderr().lock(),
                "theoremc could not write Cargo directives"
            );
            std::process::exit(1);
        }
    }
}
#[cfg(test)]
#[path = "emit_tests.rs"]
mod tests;
