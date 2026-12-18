//! Core theorem parsing, validation, and deterministic naming for `theoremc`.
//!
//! This crate owns the shared logic consumed by the public facade crate and by
//! proc-macro expansion.

/// Mangled-identifier collision detection across loaded theorem documents.
pub mod collision;

/// Canonical action-name grammar and domain newtype.
pub mod canonical_action_name;

/// Action name mangling for deterministic, injective resolution.
pub mod mangle;

/// Path formatting helpers shared by compile-time tooling.
pub mod path_format;

/// Internal backend-neutral harness plan (unstable; not re-exported by the facade).
#[doc(hidden)]
pub mod harness_plan;

mod rust_syntax;

/// Schema types for `.theorem` document deserialization and validation.
pub mod schema;

mod theorem_file;

pub use theorem_file::{TheoremFileLoadError, load_theorem_file_from_manifest_dir};
