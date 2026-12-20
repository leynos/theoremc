//! Compile-fail fixture: a field name cannot stand in for a binding identifier.
use theoremc_core::harness_plan::{BindingId, FieldName};

fn main() {
    let _binding: BindingId = FieldName::try_new("id").expect("a field name");
}
