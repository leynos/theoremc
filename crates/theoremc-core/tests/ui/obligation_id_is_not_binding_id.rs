use theoremc_core::harness_plan::{BindingId, ObligationId, PlanSection};

fn main() {
    let _result: BindingId = ObligationId::root(PlanSection::Let, 0);
}
