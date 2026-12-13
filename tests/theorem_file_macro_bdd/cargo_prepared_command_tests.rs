//! Tests for the build-directory policy each Cargo subcommand receives.
//!
//! A plain build must pin the build directory so build-script output lands
//! where the fixture looks, while `cargo kani` owns its own and must not
//! inherit one. The distinction is what makes a Kani run succeed.

use std::ffi::OsStr;

use camino::Utf8PathBuf;
use rstest::rstest;

use super::{CargoInvocation, CargoSubcommand, run_cargo};

/// An absolute fixture root inside the platform's temporary directory.
///
/// The runner rejects a target that is not absolute, and a literal `/fixture`
/// is not absolute on Windows because it has no drive prefix. Deriving the
/// root from the platform's temporary directory keeps these cases portable.
fn fixture_root() -> Utf8PathBuf {
    let root = std::env::temp_dir();
    Utf8PathBuf::from_path_buf(root).expect("the temporary directory path is valid UTF-8")
}

/// What a prepared command records for one environment variable.
///
/// `std::process::Command` distinguishes three cases and the tests must too:
/// leaving a variable untouched lets the parent's value leak into the child,
/// which is exactly what the fixture exists to prevent.
#[derive(Debug, PartialEq, Eq)]
enum EnvState {
    /// The command neither sets nor removes the variable, so the child
    /// inherits the caller's value.
    Untouched,
    /// The command removes the variable from the child environment.
    Removed,
    /// The variable is exported with this value.
    Exported(String),
}

/// What a prepared command records for `name`, distinguishing "removed" from
/// "never mentioned".
///
/// `Command::get_envs` yields nothing for a variable the command neither sets
/// nor removes, so a caller that only checks for an exported value would treat
/// inheritance as a removal. This maps the two cases to distinct variants.
fn environment(command: &std::process::Command, name: &str) -> EnvState {
    let Some((_, recorded)) = command.get_envs().find(|(key, _)| *key == OsStr::new(name)) else {
        return EnvState::Untouched;
    };
    recorded.map_or(EnvState::Removed, |exported| {
        EnvState::Exported(exported.to_string_lossy().into_owned())
    })
}

/// The build-directory policy a subcommand must select.
#[derive(Debug, Clone, Copy)]
enum BuildDirExpectation {
    /// Pin the build directory to the target the caller supplied.
    PinnedToTarget,
    /// Remove the variable so the subcommand owns its build directory.
    Removed,
}

/// A plain build pins the build directory; the Kani subcommands never do.
#[rstest]
#[case::build(CargoSubcommand::Build, BuildDirExpectation::PinnedToTarget)]
#[case::kani_list(CargoSubcommand::KaniList, BuildDirExpectation::Removed)]
#[case::kani(CargoSubcommand::Kani, BuildDirExpectation::Removed)]
fn prepared_commands_pin_the_build_directory_only_for_a_plain_build(
    #[case] subcommand: CargoSubcommand,
    #[case] expectation: BuildDirExpectation,
) {
    let manifest = fixture_root();
    let target = manifest.join("target");
    let invocation = CargoInvocation {
        manifest_dir: &manifest,
        target_dir: &target,
        cargo_home: &manifest,
        subcommand,
    };

    let command = run_cargo(&invocation);

    let expected = match expectation {
        BuildDirExpectation::PinnedToTarget => EnvState::Exported(target.to_string()),
        BuildDirExpectation::Removed => EnvState::Removed,
    };
    assert_eq!(
        environment(&command, "CARGO_BUILD_BUILD_DIR"),
        expected,
        "{} must choose the right build-directory policy",
        subcommand.label(),
    );
}
