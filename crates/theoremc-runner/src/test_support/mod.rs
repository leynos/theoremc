//! Test doubles for provider and runner behaviour.
//!
//! The doubles are feature-gated behind `test-support`. Later backend tasks
//! reuse them from other crates, so they live here rather than in a test
//! module: the scripted runner is also a `CommandRunner`, which a `#[cfg(test)]`
//! item cannot be.

mod fake_backend;
mod fake_protocol;
mod scripted_runner;

pub use fake_backend::{DEFAULT_FAKE_HOME, FAKE_HOME, FAKE_VERSION, FakeBackend};
pub use scripted_runner::{RecordedCommand, ScriptError, ScriptedCommandRunner};
