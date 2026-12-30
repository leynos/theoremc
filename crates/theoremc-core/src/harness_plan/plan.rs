//! The plan itself, its validator, and its structured errors.
//!
//! [`HarnessPlan::try_new`] is the only way to obtain a plan. It runs two
//! independent earliest-candidate scans over the operations in source order:
//!
//! 1. the verified scope kernel, which reports the least operation with a scope
//!    violation;
//! 2. an action-signature scan, which reports the least operation whose
//!    invocation contradicts an earlier invocation of the same action.
//!
//! A shared selector then chooses the lexicographic minimum
//! `(operation index, category rank)`, with scope ranked before action
//! consistency at the same operation. An action conflict at index 1 therefore
//! survives a scope error at index 2, while both categories at one operation
//! report scope first (decision D24). Neither scan carries a combined conflict
//! flag, and the verified kernel never learns about action signatures.
//!
//! Missing-witness validation runs only after both structural scans are clean. A
//! plan that both violates scope and lacks a witness therefore reports the scope
//! violation: structural well-formedness precedes evidence policy
//! (`INV-witness`, `L-witness`).

use crate::harness_plan::action::ResolvedAction;
use crate::harness_plan::evidence::EvidencePlan;
use crate::harness_plan::identity::{ObligationId, PlanProvenance, TheoremIdentity};
use crate::harness_plan::invocation_error::ArgumentPath;
use crate::harness_plan::kernel::{ScopeViolation, ScopeViolationKind, first_scope_violation};
use crate::harness_plan::names::BindingId;
use crate::harness_plan::operation::Operation;
use crate::harness_plan::operation_scan::OperationScan;

/// A validated, immutable harness plan.
///
/// A constructed plan satisfies every invariant this module documents, so a
/// renderer may rely on well-formedness without re-checking it (decision D6).
///
/// # Examples
///
/// ```
/// use theoremc_core::harness_plan::{
///     EvidencePlan, HarnessPlan, PlanProvenance, Rationale, TheoremIdentity, TheoremPath,
///     VacuityPolicy,
/// };
/// use theoremc_core::schema::TheoremName;
///
/// let plan = HarnessPlan::try_new(
///     TheoremIdentity::new(
///         TheoremPath::try_new("theorems/idempotence.theorem").expect("relative path"),
///         TheoremName::new("NormalizeIsIdempotent".to_owned()).expect("valid name"),
///     ),
///     PlanProvenance::new(0),
///     EvidencePlan::new(
///         VacuityPolicy::allow_vacuous(Rationale::try_new("no source witness").expect("text")),
///         None,
///     ),
///     Vec::new(),
/// )
/// .expect("an empty plan is vacuously well formed");
/// assert!(
///     plan.operations().is_empty(),
///     "a vacuity-allowing plan constructed with no operations must have an empty operations slice",
/// );
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HarnessPlan {
    /// The theorem the plan describes.
    theorem: TheoremIdentity,
    /// Where the plan came from.
    provenance: PlanProvenance,
    /// The plan's evidence policy.
    evidence: EvidencePlan,
    /// The operations, in source order.
    operations: Vec<Operation>,
}

impl HarnessPlan {
    /// Validates and stores a plan.
    ///
    /// # Errors
    ///
    /// Returns the deterministic first [`PlanError`]: the earlier of the first
    /// scope violation and the first inconsistent action signature, or
    /// [`PlanError::MissingWitness`] when both scans are clean and the policy
    /// requires a witness the plan does not contain.
    pub fn try_new(
        theorem: TheoremIdentity,
        provenance: PlanProvenance,
        evidence: EvidencePlan,
        operations: Vec<Operation>,
    ) -> Result<Self, PlanError> {
        let mut scan = OperationScan::default();
        for operation in &operations {
            scan.push(operation)
                .map_err(|_| PlanError::Unrepresentable)?;
        }
        check_structure(&scan)?;
        check_witness(&evidence, &operations)?;
        Ok(Self {
            theorem,
            provenance,
            evidence,
            operations,
        })
    }

    /// Returns the theorem this plan describes.
    #[must_use]
    pub const fn theorem(&self) -> &TheoremIdentity {
        &self.theorem
    }

    /// Returns where the plan came from.
    #[must_use]
    pub const fn provenance(&self) -> PlanProvenance {
        self.provenance
    }

    /// Returns the plan's evidence policy.
    #[must_use]
    pub const fn evidence(&self) -> &EvidencePlan {
        &self.evidence
    }

    /// Returns the operations, in source order.
    #[must_use]
    pub fn operations(&self) -> &[Operation] {
        &self.operations
    }
}

/// One structural candidate: an operation index and what went wrong there.
#[derive(Debug, Clone)]
enum Candidate {
    /// A scope violation reported by the kernel.
    Scope {
        /// The violating operation index.
        index: usize,
        /// The kernel's violation.
        violation: ScopeViolation,
    },
    /// An inconsistent action signature.
    Action {
        /// The operation index of the later invocation.
        index: usize,
        /// The action whose signature disagrees with an earlier one.
        action: ResolvedAction,
    },
}

/// Runs both structural scans and reports the deterministic first error.
fn check_structure(scan: &OperationScan) -> Result<(), PlanError> {
    let scope = first_scope_violation(scan.events()).map(|violation| Candidate::Scope {
        index: violation.index(),
        violation,
    });
    let action = scan
        .first_inconsistent_action()
        .map(|(index, action)| Candidate::Action {
            index,
            action: action.clone(),
        });
    select(scan, scope, action)
}

/// Chooses the lexicographic minimum candidate, scope before action on a tie.
fn select(
    scan: &OperationScan,
    scope: Option<Candidate>,
    action: Option<Candidate>,
) -> Result<(), PlanError> {
    match (scope, action) {
        (None, None) => Ok(()),
        (Some(candidate), None) | (None, Some(candidate)) => Err(render(scan, candidate)),
        (Some(first), Some(second)) => {
            // Scope ranks before action consistency at the same operation, so a
            // tie keeps the scope candidate.
            if candidate_index(&first) <= candidate_index(&second) {
                Err(render(scan, first))
            } else {
                Err(render(scan, second))
            }
        }
    }
}

/// Returns a candidate's operation index.
const fn candidate_index(candidate: &Candidate) -> usize {
    match candidate {
        Candidate::Scope { index, .. } | Candidate::Action { index, .. } => *index,
    }
}

/// Renders a candidate into the plan's structured error.
///
/// The adapter recorded a domain value for every ordinal it interned, so a
/// missing one can only mean the adapter and the kernel disagree. That is
/// reported as [`PlanError::Unrepresentable`] rather than as a fabricated name:
/// a diagnostic must never invent the binding it blames.
fn render(scan: &OperationScan, candidate: Candidate) -> PlanError {
    let site = |index: usize| scan.identity_at(index).cloned().map(Box::new);
    match candidate {
        Candidate::Scope { index, violation } => match violation.kind() {
            ScopeViolationKind::UndefinedUse { position } => scan
                .use_binding(index, position)
                .map_or(PlanError::Unrepresentable, |binding| {
                    PlanError::UndefinedBinding {
                        binding,
                        site: site(index),
                        argument: scan.use_path(index, position).cloned(),
                    }
                }),
            ScopeViolationKind::DuplicateDefinition => {
                scan.defined_binding(index)
                    .map_or(PlanError::Unrepresentable, |binding| {
                        PlanError::DuplicateBinding {
                            binding,
                            site: site(index),
                        }
                    })
            }
            ScopeViolationKind::DuplicateIdentity => PlanError::DuplicateIdentity {
                id: site(index).map(|boxed| *boxed),
            },
        },
        Candidate::Action { index, action } => PlanError::InconsistentAction {
            action: action.name().clone(),
            site: site(index),
        },
    }
}

/// Checks that the plan can satisfy its own evidence policy.
fn check_witness(evidence: &EvidencePlan, operations: &[Operation]) -> Result<(), PlanError> {
    if !evidence.vacuity().requires_witness() {
        return Ok(());
    }
    let has_witness = operations
        .iter()
        .any(|operation| operation.view().is_source_witness());
    if has_witness {
        Ok(())
    } else {
        Err(PlanError::MissingWitness)
    }
}

/// The deterministic reason a plan was rejected.
///
/// Every variant carries structural context, never a source span: lowering has
/// no source text after loading, so a structural location is the only location
/// it can report (decision D18). Operation indices are zero-based; task 5.1.2
/// converts them to the schema's one-based wording.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum PlanError {
    /// A binding was used before any operation defined it.
    #[error("binding '{binding}' is used before it is defined")]
    UndefinedBinding {
        /// The binding that was used too early.
        binding: BindingId,
        /// The identity of the operation that used it.
        site: Option<Box<ObligationId>>,
        /// Where inside the invocation arguments the use appeared.
        argument: Option<ArgumentPath>,
    },
    /// An operation defined a binding an earlier operation already defined.
    #[error("binding '{binding}' is defined more than once")]
    DuplicateBinding {
        /// The binding that was defined twice.
        binding: BindingId,
        /// The identity of the second definition.
        site: Option<Box<ObligationId>>,
    },
    /// Two operations produced the same obligation identity.
    #[error("obligation identity is repeated")]
    DuplicateIdentity {
        /// The repeated identity, when the plan recorded one.
        id: Option<ObligationId>,
    },
    /// Two invocations of one action declared different signatures.
    #[error("action '{action}' is invoked with two different declared signatures")]
    InconsistentAction {
        /// The action whose signatures disagree.
        action: crate::canonical_action_name::CanonicalActionName,
        /// The identity of the later invocation.
        site: Option<Box<ObligationId>>,
    },
    /// The vacuity policy requires a source witness and the plan has none.
    #[error("the vacuity policy requires a witness, but the plan covers none")]
    MissingWitness,
    /// The plan is larger than the kernel's ordinal representation allows.
    #[error("the plan is too large to represent")]
    Unrepresentable,
}
