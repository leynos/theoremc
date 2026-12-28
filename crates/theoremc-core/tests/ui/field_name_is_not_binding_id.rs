//! Compile-fail fixture: a field name cannot stand in for a binding identifier.
use theoremc_core::harness_plan::{BindingId, FieldName};

/// Fails because a field name cannot satisfy the binding identifier type.
fn main() {
    let _binding: BindingId = FieldName::try_new("id").expect("a field name");
}
