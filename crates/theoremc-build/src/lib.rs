//! Capability-based theorem discovery, suite generation and Cargo integration.
mod context;
mod directives;
mod discovery;
mod emit;
mod error;
mod escape;
mod path;
mod suite;
mod write;
pub use directives::CargoDirectives;
pub use emit::emit_suite_from_env_or_exit;
pub use error::{BuildDiagnosticCode, PrepareError, WriteError};
pub use suite::{PreparedSuite, prepare_suite};
pub use write::WriteOutcome;
/// Fixed crate-relative theorem directory.
pub const THEOREM_ROOT: &str = "theorems";
/// Generated Rust source filename.
pub const SUITE_FILE_NAME: &str = "theorem_suite.rs";
/// Cargo cfg enabled when a suite contains theorems.
pub const HAS_THEOREMS_CFG: &str = "theoremc_has_theorems";
#[cfg(test)]
mod classification_tests;
#[cfg(feature = "test-support")]
pub mod test_support;
