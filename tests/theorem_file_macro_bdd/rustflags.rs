//! Composition of the inherited `rustc` flags for a strict fixture build.
//!
//! A strict fixture build denies warnings by appending `-D warnings` to the
//! flags the host Cargo invocation inherited. Cargo does not let a child read
//! its configured `rustflags`, so the inherited value is composed here and
//! handed over as `CARGO_ENCODED_RUSTFLAGS`. Keeping this beside the runner —
//! rather than inside it — leaves the runner owning the process and this
//! module owning the flag algebra.

use std::env::VarError;

use test_helpers::Env;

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
pub(crate) fn compose_rustflags(standard: &str, inherited: &[String]) -> Vec<String> {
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
fn without_lint_overrides(inherited: &[String]) -> Vec<String> {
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
/// so either could let a warning pass the strict consumer build. A crate
/// attribute can suppress a lint at the crate root, where no command-line
/// denial reaches it: `-Zcrate-attr=allow(unexpected_cfgs)` injects exactly
/// such a suppression. All three are rejected before the child Cargo process
/// starts.
pub(crate) fn reject_unfilterable_flags(inherited: &[String]) -> Result<(), String> {
    let mut index = 0;
    while let Some(flag) = inherited.get(index) {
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
        if let Some(attribute) = injecting_crate_attribute(inherited, index)
            && attribute_mentions_a_lint_level(attribute)
        {
            return Err(format!(
                "an inherited crate attribute could suppress a lint the strict consumer build must detect: {attribute}"
            ));
        }
        index += 1;
    }
    Ok(())
}

/// Returns the crate attribute `inherited[index]` injects, if any.
///
/// `-Zcrate-attr` is spelled joined (`-Zcrate-attr=...`), separated
/// (`-Zcrate-attr value`) or split (`-Z crate-attr=...`). All three are read
/// here so none slips past a joined-only check.
fn injecting_crate_attribute(inherited: &[String], index: usize) -> Option<&str> {
    let flag = inherited.get(index)?;
    if let Some(joined) = flag.strip_prefix("-Zcrate-attr=") {
        return Some(joined);
    }
    if flag == "-Zcrate-attr" {
        return inherited.get(index + 1).map(String::as_str);
    }
    if flag == "-Z" {
        return inherited
            .get(index + 1)
            .and_then(|value| value.strip_prefix("crate-attr="));
    }
    None
}

/// Reports whether `attribute` sets a lint level.
///
/// An attribute such as `allow(unexpected_cfgs)` names its level first, so
/// looking for the four level words is enough; a boolean-only attribute such
/// as `feature(foo)` is not a suppression and passes.
fn attribute_mentions_a_lint_level(attribute: &str) -> bool {
    attribute
        .split(['=', '(', ',', ')'])
        .any(|word| matches!(word.trim(), "allow" | "warn" | "expect" | "deny" | "forbid"))
}

/// Resolves the inherited flags from the two environment reads.
///
/// Cargo treats `CARGO_ENCODED_RUSTFLAGS` as authoritative whenever it is
/// present, including when it is empty; only its absence falls back to the
/// space-separated legacy variable. `NotPresent` means unset, while
/// `NotUnicode` names the variable in an error, because silently dropping an
/// unreadable flag set would weaken the scenario it exists to strengthen.
pub(crate) fn inherited_rustflags_from(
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
fn split_encoded(flags: &str) -> Vec<String> {
    flags
        .split('\u{1f}')
        .filter(|flag| !flag.is_empty())
        .map(str::to_owned)
        .collect()
}

/// Names an unreadable environment variable in an error.
fn non_unicode(variable: &str) -> String {
    format!("{variable} is not valid Unicode")
}

/// Returns the inherited compiler arguments, preserving encoded boundaries.
///
/// The two variables are read through the injected environment, so a test can
/// supply its own values without mutating process state. Cargo prefers
/// `CARGO_ENCODED_RUSTFLAGS` and separates its arguments with the unit
/// separator rather than whitespace, so an encoded value is read as distinct
/// arguments. When neither variable is set the inherited list is empty rather
/// than an error: most invocations run without one.
///
/// # Errors
///
/// Returns an error naming the selected variable when its value is not valid
/// Unicode. A present `CARGO_ENCODED_RUSTFLAGS`, including an empty value,
/// hides `RUSTFLAGS` entirely, so only the selected read has to be Unicode.
pub(crate) fn inherited_rustflags(environment: &impl Env) -> Result<Vec<String>, String> {
    inherited_rustflags_from(
        environment.raw("CARGO_ENCODED_RUSTFLAGS"),
        environment.raw("RUSTFLAGS"),
    )
}

#[cfg(test)]
#[path = "rustflags_tests.rs"]
mod tests;
