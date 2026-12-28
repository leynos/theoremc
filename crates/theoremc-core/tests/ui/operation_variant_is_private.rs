//! Compile-fail fixture: the operation representation has no public variant constructor.
use theoremc_core::harness_plan::Operation;

/// Fails because the operation representation has no public variant constructor.
fn main() {
    let _operation = Operation::Symbolic;
}
