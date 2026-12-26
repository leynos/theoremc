//! Neutral Rust syntax validation shared by schema and harness planning.
//!
//! Both the theorem schema and the internal harness plan accept author-written
//! Rust fragments: expressions that become opaque predicates, and types that
//! declare symbolic values, action parameters and action results. The rules
//! for what counts as an acceptable fragment are the same for both layers, so
//! they live here rather than inside `schema`.
//!
//! This module is crate-private on purpose. `schema` keeps its public paths
//! (`schema::validate_identifier`, `schema::arg_value`, and the domain types),
//! while `harness_plan` may share these validators without taking a dependency
//! on the schema validator layer (ADR-0006 decision 3, `REQ-location`).

pub(crate) mod expr;
pub(crate) mod rust_type;
