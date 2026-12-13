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

/// A flag list in the space-separated form the build standard is written in.
///
/// Naming it keeps the flag algebra from being a soup of `&str` parameters: a
/// standard, an encoded value and an attribute are different things, and the
/// newtypes say which is which.
#[derive(Clone, Copy, Debug)]
pub(crate) struct StandardFlags<'a>(pub(crate) &'a str);

/// One `rustc` crate attribute, such as `allow(unexpected_cfgs)`.
#[derive(Clone, Copy, Debug)]
struct CrateAttribute<'a>(&'a str);

/// A `-Z` option's text after the `-Z` prefix, or a whole flag when there is
/// no prefix.
#[derive(Clone, Copy, Debug)]
struct OptionText<'a>(&'a str);

/// The value of `CARGO_ENCODED_RUSTFLAGS`, whose arguments are separated by the
/// unit separator rather than whitespace.
#[derive(Clone, Copy, Debug)]
struct EncodedFlags<'a>(&'a str);

/// An environment variable's name, as an error reports it.
#[derive(Clone, Copy, Debug)]
struct VariableName<'a>(&'a str);

/// The development build standard: the parallel `rustc` frontend and, on
/// Linux, the `mold` linker, matching `.cargo/config.toml` and the Makefile.
pub(crate) const STANDARD_RUSTFLAGS: StandardFlags<'static> =
    StandardFlags(if cfg!(target_os = "linux") {
        "-Zthreads=8 -Clink-arg=-fuse-ld=mold"
    } else {
        "-Zthreads=8"
    });

/// Composes the build standard, inherited arguments, and the denial as one
/// argument list.
///
/// Inherited arguments keep their boundaries: an encoded argument containing a
/// space stays a single argument, which a whitespace-joined variable could not
/// express. Any inherited lint cap is dropped, because a cap of `warn` would
/// turn the denial back into a warning and let a fixture pass that should fail.
pub(crate) fn compose_rustflags(standard: StandardFlags<'_>, inherited: &[String]) -> Vec<String> {
    let mut composed: Vec<String> = standard.0.split_whitespace().map(str::to_owned).collect();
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
                "an inherited crate attribute could suppress a lint the strict consumer build must detect: {}",
                attribute.0,
            ));
        }
        index += 1;
    }
    Ok(())
}

/// Returns the crate attribute `inherited[index]` injects, if any.
///
/// `-Zcrate-attr` is spelled joined (`-Zcrate-attr=...`), separated
/// (`-Zcrate-attr value`) or split (`-Z crate-attr=...`). Rustc normalizes `-`
/// and `_` in an option name, so `-Zcrate_attr=` is the same option.
///
/// Every form requires the `-Z` prefix, because a prefix-free argument can be
/// ordinary `--cfg` input: a bare `crate_attr` is a valid cfg value, and the
/// argument after it is not an injected attribute.
fn injecting_crate_attribute(inherited: &[String], index: usize) -> Option<CrateAttribute<'_>> {
    let flag = OptionText(inherited.get(index)?.as_str());
    if let Some(attribute) = flag
        .0
        .strip_prefix("-Z")
        .and_then(|option| crate_attribute_value(OptionText(option)))
    {
        return Some(CrateAttribute(attribute));
    }
    if flag
        .0
        .strip_prefix("-Z")
        .is_some_and(|option| is_crate_attribute_option(OptionText(option)))
    {
        return inherited.get(index + 1).map(|value| CrateAttribute(value));
    }
    if flag.0 == "-Z"
        && let Some(attribute) = inherited
            .get(index + 1)
            .and_then(|value| crate_attribute_value(OptionText(value)))
    {
        return Some(CrateAttribute(attribute));
    }
    None
}

/// Returns the value of a `crate-attr=...` option, if the name matches.
///
/// `option` is the text after any `-Z`, so the same check serves the joined and
/// split spellings. A `--cfg crate_attr=...` value has no `-Z` prefix and
/// reaches this function only through text that does, so it is not mistaken for
/// an injected attribute.
fn crate_attribute_value(option: OptionText<'_>) -> Option<&str> {
    let (name, value) = option.0.split_once('=')?;
    is_crate_attribute_option(OptionText(name)).then_some(value)
}

/// Reports whether `name` is the `crate-attr` option, with `_` read as `-`.
fn is_crate_attribute_option(name: OptionText<'_>) -> bool {
    name.0.replace('_', "-") == "crate-attr"
}

/// Reports whether `attribute` sets a lint level.
///
/// The original text is split into identifier words and every one is checked,
/// which is deliberately conservative: a level behind punctuation, inside a
/// comment, or nested in `cfg_attr(..., allow(...))` is still found, because
/// rustc tokenizes those forms into the same suppression. Comment stripping is
/// avoided on purpose — it would also strip a `//` inside a string literal and
/// hide an `allow` that follows it — so the trade-off is that an identifier
/// such as `allow_list` is rejected too. Over-rejecting a rare attribute is
/// safer than letting a suppression through. An attribute naming no level word,
/// such as `feature(foo)`, passes.
fn attribute_mentions_a_lint_level(attribute: CrateAttribute<'_>) -> bool {
    attribute
        .0
        .split(|character: char| !(character.is_alphanumeric() || character == '_'))
        .any(|word| matches!(word, "allow" | "warn" | "expect" | "deny" | "forbid"))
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
        Ok(flags) => Ok(split_encoded(EncodedFlags(&flags))),
        Err(VarError::NotPresent) => match legacy {
            Ok(flags) => Ok(flags.split_whitespace().map(str::to_owned).collect()),
            Err(VarError::NotPresent) => Ok(Vec::new()),
            Err(VarError::NotUnicode(_)) => Err(non_unicode(VariableName("RUSTFLAGS"))),
        },
        Err(VarError::NotUnicode(_)) => Err(non_unicode(VariableName("CARGO_ENCODED_RUSTFLAGS"))),
    }
}

/// Splits an encoded flag list on the unit separator.
fn split_encoded(flags: EncodedFlags<'_>) -> Vec<String> {
    flags
        .0
        .split('\u{1f}')
        .filter(|flag| !flag.is_empty())
        .map(str::to_owned)
        .collect()
}

/// Names an unreadable environment variable in an error.
fn non_unicode(variable: VariableName<'_>) -> String {
    format!("{} is not valid Unicode", variable.0)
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
