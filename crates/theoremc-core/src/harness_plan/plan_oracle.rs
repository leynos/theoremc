//! Independent operation-level oracle for plan validator tests.
//!
//! The oracle walks public operation views directly, without the operation
//! adapter, the scope kernel, intern tables, or the validator's candidate
//! selector. It states the expected first error so tests can compare two
//! independent readings of the same rules.

use indexmap::IndexMap;

use super::test_fixtures_infallible as test_fixtures;
use super::{
    ActionParameter, ArgumentValue, ArgumentValueView, BindingId, EvidencePlan, HarnessPlan,
    ObligationId, Operation, OperationView, ParameterName, PlanError, PlanLiteral, PlanSection,
    PlanValue, ResolvedAction, RustType,
};
use crate::canonical_action_name::CanonicalActionName;

/// The oracle's prediction for a plan.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum OracleError {
    /// A binding was used before an earlier definition.
    UndefinedBinding {
        /// The undefined binding.
        binding: BindingId,
        /// The operation that used it.
        site: ObligationId,
        /// The rendered path inside the arguments.
        argument: String,
    },
    /// A binding was defined twice.
    DuplicateBinding {
        /// The repeated binding.
        binding: BindingId,
        /// The second definition.
        site: ObligationId,
    },
    /// An obligation identity was repeated.
    DuplicateIdentity {
        /// The repeated identity.
        id: ObligationId,
    },
    /// Two invocations of one action disagreed on the signature.
    InconsistentAction {
        /// The conflicting action.
        action: CanonicalActionName,
        /// The later invocation.
        site: ObligationId,
    },
    /// The evidence policy required a witness that the plan lacks.
    MissingWitness,
    /// The size representation cannot hold the plan.
    Unrepresentable,
}

/// Builds a two-parameter action with distinct `first` and `second` names.
pub(super) fn pair_action(name: &str, first_type: &str, second_type: &str) -> ResolvedAction {
    ResolvedAction::try_new(
        CanonicalActionName::new(name).expect("a canonical action name"),
        vec![
            ActionParameter::new(
                ParameterName::try_new("first").expect("a parameter name"),
                RustType::try_new(first_type).expect("a valid type"),
            ),
            ActionParameter::new(
                ParameterName::try_new("second").expect("a parameter name"),
                RustType::try_new(second_type).expect("a valid type"),
            ),
        ],
        RustType::try_new("()").expect("the unit type"),
    )
    .expect("distinct parameter names")
}

/// Builds a two-argument map for [`pair_action`].
pub(super) fn pair_map(
    first: ArgumentValue,
    second: ArgumentValue,
) -> IndexMap<ParameterName, ArgumentValue> {
    IndexMap::from([
        (
            ParameterName::try_new("first").expect("a parameter name"),
            first,
        ),
        (
            ParameterName::try_new("second").expect("a parameter name"),
            second,
        ),
    ])
}

/// Builds a binding-reference argument.
pub(super) fn binding_arg(name: &str) -> ArgumentValue {
    ArgumentValue::value(PlanValue::Binding(
        BindingId::source(name).expect("a legal binding"),
    ))
}

/// Builds a scalar integer argument.
pub(super) fn literal_arg(value: i64) -> ArgumentValue {
    ArgumentValue::value(PlanValue::from(PlanLiteral::Integer(value)))
}

/// Collects binding uses from one argument with paths in traversal order.
fn collect_argument_uses(
    argument: &ArgumentValue,
    parameter: &ParameterName,
    uses: &mut Vec<(BindingId, String)>,
) {
    let path = parameter.to_string();
    match argument.view() {
        ArgumentValueView::Value(value) => collect_value_uses(value, &path, uses),
        ArgumentValueView::Record(fields) => {
            for field in fields {
                let field_path = format!("{path}.{}", field.name());
                collect_value_uses(field.value(), &field_path, uses);
            }
        }
    }
}

/// Collects binding uses from a plan value, recording record and list steps.
fn collect_value_uses(value: &PlanValue, path: &str, uses: &mut Vec<(BindingId, String)>) {
    match value {
        PlanValue::Literal(_) => {}
        PlanValue::Binding(binding) => uses.push((binding.clone(), path.to_owned())),
        PlanValue::List(elements) => {
            for (index, element) in elements.iter().enumerate() {
                collect_value_uses(element, &format!("{path}[{index}]"), uses);
            }
        }
    }
}

/// Independently compares two resolved action signatures by canonical text.
fn signatures_agree(left: &ResolvedAction, right: &ResolvedAction) -> bool {
    left.name() == right.name()
        && left.returns().canonical() == right.returns().canonical()
        && left.parameters().len() == right.parameters().len()
        && left.parameters().iter().zip(right.parameters()).all(
            |(left_parameter, right_parameter)| {
                left_parameter.name() == right_parameter.name()
                    && left_parameter.declared().canonical()
                        == right_parameter.declared().canonical()
            },
        )
}

/// Predicts the validator's outcome by scanning operations directly.
pub(super) fn oracle(operations: &[Operation], requires_witness: bool) -> Result<(), OracleError> {
    let mut definitions: Vec<BindingId> = Vec::new();
    let mut identities: Vec<ObligationId> = Vec::new();
    let mut seen_actions: Vec<ResolvedAction> = Vec::new();
    for operation in operations {
        let view = operation.view();
        let id = view.id().clone();
        let mut uses = Vec::new();
        let mut definition = None;
        let mut action_conflict = None;
        match view {
            OperationView::Symbolic { binding, .. } => definition = Some(binding.clone()),
            OperationView::Assume { .. }
            | OperationView::Assert { .. }
            | OperationView::Cover { .. } => {}
            OperationView::Invoke { invocation, .. } => {
                definition = invocation.result().cloned();
                for argument in invocation.arguments() {
                    collect_argument_uses(argument.value(), argument.parameter().name(), &mut uses);
                }
                let action = invocation.action();
                if seen_actions
                    .iter()
                    .find(|previous| previous.name() == action.name())
                    .is_some_and(|previous| !signatures_agree(previous, action))
                {
                    action_conflict = Some(action.name().clone());
                }
                seen_actions.push(action.clone());
            }
        }
        if let Some((binding, argument)) = uses
            .iter()
            .find(|(binding, _)| !definitions.contains(binding))
        {
            return Err(OracleError::UndefinedBinding {
                binding: binding.clone(),
                site: id,
                argument: argument.clone(),
            });
        }
        if let Some(binding) = &definition
            && definitions.contains(binding)
        {
            return Err(OracleError::DuplicateBinding {
                binding: binding.clone(),
                site: id,
            });
        }
        if identities.contains(&id) {
            return Err(OracleError::DuplicateIdentity { id });
        }
        if let Some(action) = action_conflict {
            return Err(OracleError::InconsistentAction { action, site: id });
        }
        if let Some(binding) = definition {
            definitions.push(binding);
        }
        identities.push(id);
    }
    let has_source_witness = operations.iter().any(|operation| match operation.view() {
        OperationView::Cover { id, .. } => id.section() == PlanSection::Witness,
        _ => false,
    });
    if requires_witness && !has_source_witness {
        return Err(OracleError::MissingWitness);
    }
    Ok(())
}

/// Unwraps the operation site carried by a structural plan error.
fn required_site(site: Option<Box<ObligationId>>) -> ObligationId {
    *site.expect("a structural error always carries an operation site")
}

/// Converts a validator error into the oracle's vocabulary.
fn actual_error(error: PlanError) -> OracleError {
    match error {
        PlanError::UndefinedBinding {
            binding,
            site,
            argument,
        } => OracleError::UndefinedBinding {
            binding,
            site: required_site(site),
            argument: argument
                .expect("a scope error from the adapter always carries an argument path")
                .to_string(),
        },
        PlanError::DuplicateBinding { binding, site } => OracleError::DuplicateBinding {
            binding,
            site: required_site(site),
        },
        PlanError::DuplicateIdentity { id } => OracleError::DuplicateIdentity {
            id: id.expect("a duplicate identity error carries the identity"),
        },
        PlanError::InconsistentAction { action, site } => OracleError::InconsistentAction {
            action,
            site: required_site(site),
        },
        PlanError::MissingWitness => OracleError::MissingWitness,
        PlanError::Unrepresentable => OracleError::Unrepresentable,
    }
}

/// Runs the validator and oracle and requires them to agree.
pub(super) fn compare_outcome(
    evidence: EvidencePlan,
    operations: Vec<Operation>,
) -> Result<(), OracleError> {
    let requires_witness = evidence.vacuity().requires_witness();
    let predicted = oracle(&operations, requires_witness);
    let actual = HarnessPlan::try_new(
        test_fixtures::theorem_identity(),
        test_fixtures::provenance(),
        evidence,
        operations,
    )
    .map(|_| ())
    .map_err(actual_error);
    require_agreement(&predicted, &actual);
    predicted
}

/// Asserts that the independent oracle agrees with the validator.
fn require_agreement(predicted: &Result<(), OracleError>, actual: &Result<(), OracleError>) {
    assert_eq!(
        predicted, actual,
        "the independent operation oracle must agree with the validator"
    );
}
