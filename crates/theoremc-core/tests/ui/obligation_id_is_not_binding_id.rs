//! Compile-fail fixture: an obligation identity cannot stand in for a binding identifier.
use theoremc_core::harness_plan::{BindingId, ObligationId, PlanSection};

fn main() {
    let _result: BindingId = ObligationId::root(PlanSection::Let, 0);
}
