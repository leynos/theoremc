//! The rustup no-download check for workspace resolution.
//!
//! The test forces an absent distributable toolchain through the rustup proxy
//! and points the distribution endpoint at a local listener, so an accidental
//! download attempt is observable without network access.

use std::time::{Duration, Instant};

use anyhow::{Context, Result, ensure};
use cargo_theorem::diagnostic::DiagnosticCode;
use cargo_theorem::workspace::{
    CargoMetadataSource, CargoProgram, ManifestAnchor, ResolutionInput, SelectionRequest,
    resolve_selection,
};
use ortho_config::MapEnv;
use theoremc_runner::{CommandRequest, CommandRunner, CommandSpec, SystemCommandRunner};

use super::root;
use crate::workspace_fixture::WorkspaceFixture;

/// Return whether rustup is present and honours the no-download variable.
fn rustup_supports_no_download() -> bool {
    let rustup =
        CommandSpec::new("rustup", ["--version"], ".").with_deadline(Duration::from_secs(10));
    let Ok(output) = SystemCommandRunner.run(&CommandRequest::new(&rustup)) else {
        tracing::warn!("skipping the rustup proxy test: rustup is unavailable");
        return false;
    };
    let text = String::from_utf8_lossy(&output.stdout.bytes).into_owned();
    let Some(version) = text
        .split(|character: char| character.is_whitespace() || character == '(')
        .find_map(|token| semver::Version::parse(token).ok())
    else {
        tracing::warn!("skipping the rustup proxy test: the rustup version is unreadable");
        return false;
    };
    if version < semver::Version::new(1, 28, 1) {
        tracing::warn!(
            version = %version,
            "skipping the rustup proxy test: rustup 1.28.1 or later is required"
        );
        return false;
    }
    true
}

/// Assert that the isolated distribution endpoint saw no request.
fn assert_no_distribution_request(listener: &std::net::TcpListener) -> Result<()> {
    match listener.accept() {
        Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => Ok(()),
        Ok(_) => anyhow::bail!("rustup made a distribution request despite RUSTUP_AUTO_INSTALL=0"),
        Err(accept_error) => {
            Err(accept_error).context("the distribution endpoint must be observable")
        }
    }
}

#[test]
fn an_uninstalled_pinned_toolchain_fails_fast() -> Result<()> {
    if !rustup_supports_no_download() {
        return Ok(());
    }
    let Some(proxy) = rustup_proxy() else {
        tracing::warn!("skipping the rustup proxy test: the proxy is not in the standard location");
        return Ok(());
    };
    let listener = std::net::TcpListener::bind("127.0.0.1:0")
        .context("an isolated distribution endpoint must bind")?;
    listener
        .set_nonblocking(true)
        .context("the distribution endpoint must be non-blocking")?;
    let port = listener
        .local_addr()
        .context("the distribution endpoint must have an address")?
        .port();
    let fixture = WorkspaceFixture::uninstalled_toolchain()?;
    let env = MapEnv::new().with_var("CARGO", proxy.as_os_str());
    let source = CargoMetadataSource::new(
        PinnedToolchainRunner {
            dist_server: format!("http://127.0.0.1:{port}"),
        },
        CargoProgram::from_env(&env),
    );
    let input = ResolutionInput::new(
        ManifestAnchor::Discover {
            start_dir: root(&fixture),
        },
        SelectionRequest::Default,
    );

    let started = Instant::now();
    let result = resolve_selection(&source, &input);
    let elapsed = started.elapsed();

    let error = result
        .err()
        .context("the pinned toolchain must not resolve")?;
    ensure!(
        error.diagnostic().code == DiagnosticCode::WorkspaceMetadataFailed,
        "unexpected diagnostic: {}",
        error.diagnostic().code.as_str()
    );
    ensure!(
        elapsed < Duration::from_secs(30),
        "the failure must classify quickly, took {elapsed:?}"
    );
    assert_no_distribution_request(&listener)
}

/// A runner that forces rustup to resolve an absent distributable toolchain.
///
/// `cargo nextest` exports `RUSTUP_TOOLCHAIN`, which otherwise takes precedence
/// over the fixture's `rust-toolchain.toml`. Setting it explicitly keeps the
/// no-download check deterministic under every test runner. The distribution
/// endpoint points at a local listener, so an accidental download attempt is
/// observable without network access.
struct PinnedToolchainRunner {
    /// The isolated `RUSTUP_DIST_SERVER` URL.
    dist_server: String,
}

impl CommandRunner for PinnedToolchainRunner {
    fn run(
        &self,
        request: &CommandRequest<'_>,
    ) -> std::result::Result<theoremc_runner::CommandOutput, theoremc_runner::CommandError> {
        let mut augmented = request.spec().clone();
        // Start from auto-install enabled so the adapter's later override is
        // the only thing that keeps rustup from dialling the endpoint.
        augmented.env.insert(
            0,
            (
                std::ffi::OsString::from("RUSTUP_AUTO_INSTALL"),
                std::ffi::OsString::from("1"),
            ),
        );
        augmented.env.push((
            std::ffi::OsString::from("RUSTUP_TOOLCHAIN"),
            std::ffi::OsString::from("nightly-2099-01-01"),
        ));
        augmented.env.push((
            std::ffi::OsString::from("RUSTUP_DIST_SERVER"),
            std::ffi::OsString::from(&self.dist_server),
        ));
        SystemCommandRunner.run(&CommandRequest::new(&augmented))
    }
}

/// Locate the rustup `cargo` proxy in the user's Cargo home.
///
/// The test binary's own `CARGO` is the real toolchain Cargo, which ignores a
/// `rust-toolchain.toml` override. Only the proxy consults it.
#[expect(
    clippy::disallowed_methods,
    reason = "the test must locate the ambient rustup proxy before spawning it; the value is copied into the child, which is the sanctioned subprocess boundary"
)]
fn rustup_proxy() -> Option<std::path::PathBuf> {
    let cargo_home = std::env::var_os("CARGO_HOME")
        .map(std::path::PathBuf::from)
        .or_else(|| {
            std::env::var_os("HOME").map(|home| std::path::PathBuf::from(home).join(".cargo"))
        })?;
    let candidate = cargo_home.join("bin").join("cargo");
    candidate.is_file().then_some(candidate)
}
