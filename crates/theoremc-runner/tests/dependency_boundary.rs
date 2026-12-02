//! Fitness test for the runner's library boundary.
//!
//! Backend providers live in library crates that depend on the runner, so the
//! runner must not depend on the application's configuration or command-line
//! stack, and `cargo-theorem` must never become its dependency. The manifest is
//! read through `cap_std` because the check must not follow a symlink out of
//! the crate, and every forbidden name is listed explicitly so a rename cannot
//! silently pass.

use cap_std::{ambient_authority, fs::Dir};

/// Names that must not appear in the runner's manifest.
const FORBIDDEN: [&str; 4] = ["ortho_config", "cargo-orthohelp", "clap", "cargo-theorem"];

#[test]
fn the_runner_manifest_has_no_application_dependencies() {
    let crate_dir = Dir::open_ambient_dir(env!("CARGO_MANIFEST_DIR"), ambient_authority())
        .expect("the runner crate directory must open");
    let manifest = crate_dir
        .read_to_string("Cargo.toml")
        .expect("the runner manifest must be readable");

    for forbidden in FORBIDDEN {
        assert!(
            !manifest.contains(forbidden),
            "the runner manifest must not name {forbidden}"
        );
    }
}
