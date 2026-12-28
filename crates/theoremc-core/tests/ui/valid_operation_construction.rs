//! Compile-pass fixture: constructing a symbolic operation and viewing its identity.
use theoremc_core::harness_plan::{
    BindingId, ObligationId, Operation, PlanSection, RustType,
};

/// Builds a symbolic operation and checks its derived obligation identity.
fn main() {
    let operation = Operation::symbolic(
        0,
        BindingId::source("x").expect("a legal binding name"),
        RustType::try_new("u8").expect("a Rust type"),
    );
    assert_eq!(
        operation.view().id(),
        &ObligationId::root(PlanSection::Forall, 0),
        "the constructor derives the identity from the operation kind",
    );
}
