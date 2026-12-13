//! The rustflag policy for fixture builds that deny warnings.
//!
//! A strict-warning fixture must not inherit a flag that weakens `-D warnings`,
//! so the inherited arguments are filtered and the development build standard
//! is composed in explicitly. This lives apart from the runner so both modules
//! stay inside the file-size limit.

use std::env::VarError;

/// The development build standard: the parallel `rustc` frontend and, on
/// Linux, the `mold` linker, matching `.cargo/config.toml` and the Makefile.
pub(crate) const STANDARD_RUSTFLAGS: &str = if cfg!(target_os = "linux") {
    "-Zthreads=8 -Clink-arg=-fuse-ld=mold"
} else {
    "-Zthreads=8"
};

/// Composes the build standard, inherited arguments, and the denial as one
/// argument list.
///
/// Inherited arguments keep their boundaries: an encoded argument containing a
/// space stays a single argument, which a whitespace-joined variable could not
/// express. Any inherited lint cap is dropped, because a cap of `warn` would
/// turn the denial back into a warning and let a fixture pass that should fail.
pub(super) fn compose_rustflags(standard: &str, inherited: &[String]) -> Vec<String> {
    let mut composed: Vec<String> = standard.split_whitespace().map(str::to_owned).collect();
    composed.extend(without_lint_overrides(inherited));
    composed.push("-D".to_owned());
    composed.push("warnings".to_owned());
    composed
}

/// Drops inherited lint overrides that would weaken the strict build.
///
/// A `--cap-lints` cap or an `allow` flag survives the appended `-D warnings`,
/// so both are removed. The separated `--cap-lints warn`, `--allow lint` and
/// `-A lint` forms carry their value in the next argument; the joined
/// `--cap-lints=warn`, `--allow=lint` and `-Alint` forms carry it in the flag.
pub(super) fn without_lint_overrides(inherited: &[String]) -> Vec<String> {
    let mut kept = Vec::with_capacity(inherited.len());
    let mut skip_value = false;
    for flag in inherited {
        if skip_value {
            skip_value = false;
            continue;
        }
        if matches!(flag.as_str(), "--cap-lints" | "--allow" | "-A") {
            skip_value = true;
            continue;
        }
        if flag.starts_with("--cap-lints=") || flag.starts_with("--allow=") {
            continue;
        }
        if flag.starts_with("-A") && flag.len() > 2 {
            continue;
        }
        kept.push(flag.clone());
    }
    kept
}

/// Rejects inherited flags the filter cannot neutralize.
///
/// `--force-warn` cannot be overridden, including by the appended
/// `-D warnings`, and an `@file` response is expanded after this filter runs,
/// so either could let a warning pass the strict consumer build. Both are
/// rejected before the child Cargo process starts.
pub(super) fn reject_unfilterable_flags(inherited: &[String]) -> Result<(), String> {
    for flag in inherited {
        if flag == "--force-warn" || flag.starts_with("--force-warn=") {
            return Err(format!(
                "an inherited `--force-warn` would defeat the strict consumer build: {flag}"
            ));
        }
        if flag.starts_with('@') {
            return Err(format!(
                "an inherited response file could bypass the strict consumer build: {flag}"
            ));
        }
    }
    Ok(())
}

/// Resolves the inherited flags from the two environment reads.
///
/// Cargo treats `CARGO_ENCODED_RUSTFLAGS` as authoritative whenever it is
/// present, including when it is empty; only its absence falls back to the
/// space-separated legacy variable. `NotPresent` means unset, while
/// `NotUnicode` names the variable in an error, because silently dropping an
/// unreadable flag set would weaken the scenario it exists to strengthen.
pub(super) fn inherited_rustflags_from(
    encoded: Result<String, VarError>,
    legacy: Result<String, VarError>,
) -> Result<Vec<String>, String> {
    match encoded {
        Ok(flags) => Ok(split_encoded(&flags)),
        Err(VarError::NotPresent) => match legacy {
            Ok(flags) => Ok(flags.split_whitespace().map(str::to_owned).collect()),
            Err(VarError::NotPresent) => Ok(Vec::new()),
            Err(VarError::NotUnicode(_)) => Err(non_unicode("RUSTFLAGS")),
        },
        Err(VarError::NotUnicode(_)) => Err(non_unicode("CARGO_ENCODED_RUSTFLAGS")),
    }
}

/// Splits an encoded flag list on the unit separator.
pub(super) fn split_encoded(flags: &str) -> Vec<String> {
    flags
        .split('\u{1f}')
        .filter(|flag| !flag.is_empty())
        .map(str::to_owned)
        .collect()
}

/// Names an unreadable environment variable in an error.
pub(super) fn non_unicode(variable: &str) -> String {
    format!("{variable} is not valid Unicode")
}

/// Returns the inherited compiler arguments from the real environment.
///
/// This is the composition-root wrapper; the precedence and Unicode rules are
/// applied by [`inherited_rustflags_with`], which takes the reads as arguments.
///
/// # Errors
///
/// Returns an error naming the selected variable when its value is not valid
/// Unicode.
pub(super) fn inherited_rustflags() -> Result<Vec<String>, String> {
    inherited_rustflags_with(read_environment)
}

/// Reads one variable from the real process environment.
///
/// This is the composition root for the flag policy. Everything that decides
/// how a value is interpreted takes the value as an argument, so the policy can
/// be tested without mutating the process environment, which the workspace's
/// testing policy forbids.
#[expect(
    clippy::disallowed_methods,
    reason = "the fixture build must inherit the host Cargo invocation's rustflags, so it composes them exactly as the Makefile recipes do"
)]
fn read_environment(variable: &str) -> Result<String, VarError> {
    std::env::var(variable)
}

/// Returns the inherited compiler arguments, reading them through `read`.
///
/// Cargo prefers `CARGO_ENCODED_RUSTFLAGS` and separates its arguments with the
/// unit separator rather than whitespace, so an encoded value is read as
/// distinct arguments. When neither variable is set the inherited list is empty
/// rather than an error: most invocations run without one.
///
/// This is the injectable seam: production code calls [`inherited_rustflags`],
/// which supplies [`read_environment`], while a test can supply a closure over
/// a fixed map and prove the precedence rules without touching the process
/// environment.
///
/// # Errors
///
/// Returns an error naming the selected variable when its value is not valid
/// Unicode. A present `CARGO_ENCODED_RUSTFLAGS`, including an empty value,
/// hides `RUSTFLAGS` entirely, so only the selected read has to be Unicode.
pub(super) fn inherited_rustflags_with(
    read: impl Fn(&str) -> Result<String, VarError>,
) -> Result<Vec<String>, String> {
    inherited_rustflags_from(read("CARGO_ENCODED_RUSTFLAGS"), read("RUSTFLAGS"))
}

#[cfg(test)]
#[path = "rustflags_tests.rs"]
mod tests;
