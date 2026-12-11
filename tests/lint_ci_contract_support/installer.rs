//! The installer rules for the CI lint gate.
//!
//! Every job that runs `make lint` must install a pinned Whitaker earlier in
//! the same job. These helpers read the installer out of a job's steps and
//! hold it to that contract.

use super::WHITAKER_INSTALLER;
use super::environment::environment_keys;
use super::uses_reference;
use super::verifier::{LintStep, reject_coverage_override};
use super::workflow_contract_support::{Line, has_bypass_key, key_indent};

/// Fails unless an installer reference pins a full commit SHA.
///
/// # Errors
///
/// Returns the reference and pin when the pin is not 40 hexadecimal digits.
fn check_installer_pin(job: &str, reference: &str) -> Result<(), String> {
    let pin = reference
        .strip_prefix(WHITAKER_INSTALLER)
        .ok_or_else(|| format!("job `{job}` must install Whitaker through the shared action"))?;
    let sha = pin
        .split_whitespace()
        .next()
        .ok_or_else(|| format!("job `{job}` must pin the Whitaker action to a commit SHA"))?;
    let is_sha = sha.len() == 40 && sha.chars().all(|character| character.is_ascii_hexdigit());
    if is_sha {
        Ok(())
    } else {
        Err(format!(
            "the Whitaker action in job `{job}` must be pinned to a full commit SHA; found `{sha}`"
        ))
    }
}

/// Fails unless the installer before `lint` is pinned and unconditional.
///
/// # Errors
///
/// Returns the missing, out-of-order, unpinned, bypassed, or overridden
/// installer.
pub(super) fn verify_installer(
    job_steps: &[(usize, &[Line<'_>])],
    lint: &LintStep<'_, '_>,
) -> Result<(), String> {
    let name = lint.job;
    let (installer, indent) = find_installer(job_steps, lint.start).ok_or_else(|| {
        format!("job `{name}` must install a pinned Whitaker before its lint step")
    })?;
    if has_bypass_key(installer, indent) {
        return Err(format!(
            "the Whitaker install in job `{name}` must not be conditional or non-fatal"
        ));
    }
    let keys = environment_keys(installer, indent)
        .map_err(|error| format!("the Whitaker install in job `{name}`: {error}"))?;
    reject_coverage_override(&format!("the Whitaker install in job `{name}`"), &keys)?;
    check_installer_pin(name, uses_reference(installer, indent).unwrap_or_default())
}

/// Returns the Whitaker installer step that precedes `lint_start`.
fn find_installer<'a, 'b>(
    job_steps: &'a [(usize, &'a [Line<'b>])],
    lint_start: usize,
) -> Option<(&'a [Line<'b>], usize)> {
    job_steps
        .iter()
        .take_while(|(start, _)| *start < lint_start)
        .find_map(|(_, step)| {
            let indent = key_indent(step)?;
            uses_reference(step, indent)
                .is_some_and(|reference| reference.starts_with(WHITAKER_INSTALLER))
                .then_some((*step, indent))
        })
}
