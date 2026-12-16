//! Tests for resolved action signatures and their derived passing modes.

use rstest::rstest;

use super::{ActionError, ActionParameter, ParameterName, PassingMode, ResolvedAction, RustType};
use crate::canonical_action_name::CanonicalActionName;

/// Builds a one-parameter action with the given declared type.
fn action_with(declared: &str) -> ResolvedAction {
    ResolvedAction::try_new(
        CanonicalActionName::new("demo.call").expect("canonical"),
        vec![ActionParameter::new(
            ParameterName::try_new("value").expect("parameter"),
            RustType::try_new(declared).expect("a parsed type"),
        )],
        RustType::try_new("()").expect("unit"),
    )
    .expect("distinct parameters")
}
