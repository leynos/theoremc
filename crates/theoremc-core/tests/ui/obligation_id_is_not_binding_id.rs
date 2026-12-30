//! Compile-fail fixture: an obligation identity cannot stand in for a binding identifier.
use theoremc_core::harness_plan::{BindingId, ObligationId, PlanSection};

/// Fails because an obligation identity cannot satisfy the binding type.
fn main() {
    let _result: BindingId = ObligationId::root(PlanSection::Let, 0);
}
