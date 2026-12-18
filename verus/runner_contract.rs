//! Verus entry point for the theoremc kernels.
//!
//! `make verus` verifies this root and every module it declares. Each module
//! mirrors a production kernel body between `MIRROR` markers, and the tripwire
//! in `crates/theoremc-runner/tests/verus_mirror.rs` fails when the two copies
//! drift. The proof obligations and their link to the design are recorded in
//! ADR-0017 and design §12.1 for the runner kernels, and in the 5.1.1 ExecPlan
//! and design §8.6 for the harness-plan scope kernel.

mod capture_accounting;
mod protected_binding;
mod scope_kernel;

fn main() {}
