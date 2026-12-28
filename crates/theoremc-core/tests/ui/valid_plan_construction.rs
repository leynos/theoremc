//! Compile-pass fixture: assembling a valid vacuous plan with one symbolic operation.
use theoremc_core::harness_plan::{
    BindingId, EvidencePlan, HarnessPlan, Operation, PlanProvenance, Rationale, RustType,
    TheoremIdentity, TheoremPath, VacuityPolicy,
};
use theoremc_core::schema::TheoremName;

/// Builds a valid vacuity-allowing plan through the public constructor.
fn main() {
    let evidence = EvidencePlan::new(
        VacuityPolicy::allow_vacuous(
            Rationale::try_new("the symbolic setup is satisfiable").expect("a rationale"),
        ),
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
            BindingId::source("x").expect("a legal binding name"),
            RustType::try_new("u8").expect("a Rust type"),
        )],
    )
    .expect("a vacuous plan with one symbolic operation is well formed");
    assert_eq!(
        plan.operations().len(),
        1,
        "the valid plan keeps its single symbolic operation",
    );
}
