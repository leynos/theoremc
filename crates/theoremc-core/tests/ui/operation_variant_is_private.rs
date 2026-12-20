//! Compile-fail fixture: the operation representation has no public variant constructor.
use theoremc_core::harness_plan::Operation;

fn main() {
    let _operation = Operation::Symbolic;
}
