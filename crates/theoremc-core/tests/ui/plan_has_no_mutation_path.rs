//! Compile-fail fixture: a `HarnessPlan` exposes no mutable operation collection.
use theoremc_core::harness_plan::{
    BindingId, EvidencePlan, HarnessPlan, Operation, PlanProvenance, Rationale, RustType,
    TheoremIdentity, TheoremPath, VacuityPolicy,
};
use theoremc_core::schema::TheoremName;

/// Fails because a plan exposes no mutable operation collection.
fn main() {
    let evidence = EvidencePlan::new(
        VacuityPolicy::allow_vacuous(Rationale::try_new("vacuous").expect("rationale")),
        None,
    );
    let plan = HarnessPlan::try_new(
        TheoremIdentity::new(
            TheoremPath::try_new("theorems/proof.theorem").expect("relative path"),
            TheoremName::new("Claim".to_owned()).expect("valid name"),
        ),
        PlanProvenance::new(0),
        evidence,
        vec![Operation::symbolic(
            0,
            BindingId::source("x").expect("binding"),
            RustType::try_new("u8").expect("type"),
        )],
    )
    .expect("a vacuous plan with one symbolic operation is well formed");
    let operation = Operation::symbolic(
        1,
        BindingId::source("y").expect("binding"),
        RustType::try_new("u8").expect("type"),
    );
    plan.operations().push(operation);
}
