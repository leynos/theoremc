//! Verus entry point for the theoremc-runner kernels.
//!
//! `make verus` verifies this root and every module it declares. Each module
//! mirrors a production kernel body between `MIRROR` markers, and the tripwire
//! in `crates/theoremc-runner/tests/verus_mirror.rs` fails when the two copies
//! drift. The proof obligations and their link to the design are recorded in
//! ADR-0016 and design §12.1.

mod capture_accounting;
mod protected_binding;

fn main() {}
