//! Evidence policy: non-vacuity and backend-indexed configuration.
//!
//! Two kinds of evidence live here, and the split matters.
//!
//! [`VacuityPolicy`] is theorem *semantics*: either the theorem must exhibit an
//! execution that reaches its witness, or the author explicitly allowed vacuous
//! success and said why. Every backend must honour it, though each uses its own
//! mechanism. Under [`VacuityPolicy::RequireWitness`], only a `cover` operation
//! at a source `witness[i]` site satisfies the rule; a backend-generated
//! reachability check does not silently replace the author's witness (ADR-0007
//! invariant 11; RFC 0001 "Non-vacuity policy"; decision D5).
//!
//! [`KaniEvidencePlan`] is *backend configuration*: Kani's unwind bound and the
//! outcome the harness is expected to produce. It is indexed by backend so that
//! a future Verus plan adds its own evidence rather than reinterpreting this
//! one (ADR-0007 invariant 10).

use std::num::NonZeroU32;

use crate::harness_plan::syntax::Rationale;
use crate::schema::KaniExpectation;

/// Whether a plan may succeed without reaching its witness.
///
/// # Examples
///
/// ```
/// use theoremc_core::harness_plan::{Rationale, VacuityPolicy};
///
/// assert!(
///     VacuityPolicy::RequireWitness.requires_witness(),
///     "the require-witness policy requires a witness",
/// );
///
/// let allowed = VacuityPolicy::allow_vacuous(
///     Rationale::try_new("the claim is a pure algebraic identity").expect("non-empty"),
/// );
/// assert!(
///     !allowed.requires_witness(),
///     "an allowed-vacuous policy does not require a witness",
/// );
/// assert_eq!(
///     allowed.reason().map(ToString::to_string),
///     Some("the claim is a pure algebraic identity".to_owned()),
///     "the vacuity rationale is retained as text",
/// );
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum VacuityPolicy {
    /// The plan must cover at least one source witness.
    RequireWitness,
    /// Vacuous success is acceptable, for the recorded reason.
    AllowVacuous {
        /// The author's justification.
        because: Rationale,
    },
}

impl VacuityPolicy {
    /// Allows vacuous success for a recorded reason.
    #[must_use]
    pub const fn allow_vacuous(because: Rationale) -> Self {
        Self::AllowVacuous { because }
    }

    /// Reports whether the plan must contain a source witness.
    #[must_use]
    pub const fn requires_witness(&self) -> bool {
        matches!(self, Self::RequireWitness)
    }

    /// Returns the recorded justification, when vacuity was allowed.
    #[must_use]
    pub const fn reason(&self) -> Option<&Rationale> {
        match self {
            Self::RequireWitness => None,
            Self::AllowVacuous { because } => Some(because),
        }
    }
}

/// Kani-specific evidence configuration.
///
/// # Examples
///
/// ```
/// use theoremc_core::harness_plan::KaniEvidencePlan;
/// use theoremc_core::schema::KaniExpectation;
/// use std::num::NonZeroU32;
///
/// let unwind = NonZeroU32::new(1).expect("one is non-zero");
/// let kani = KaniEvidencePlan::new(unwind, KaniExpectation::Success);
/// assert_eq!(kani.unwind().get(), 1, "the unwind bound round-trips");
/// assert_eq!(
///     kani.expectation(),
///     KaniExpectation::Success,
///     "the expectation round-trips",
/// );
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KaniEvidencePlan {
    /// The loop-unwinding bound the harness is generated with.
    unwind: NonZeroU32,
    /// The verification outcome the harness is expected to produce.
    expectation: KaniExpectation,
}

impl KaniEvidencePlan {
    /// Records Kani's bound and expected outcome.
    #[must_use]
    pub const fn new(unwind: NonZeroU32, expectation: KaniExpectation) -> Self {
        Self {
            unwind,
            expectation,
        }
    }

    /// Returns the unwinding bound.
    #[must_use]
    pub const fn unwind(self) -> NonZeroU32 {
        self.unwind
    }

    /// Returns the expected verification outcome.
    #[must_use]
    pub const fn expectation(self) -> KaniExpectation {
        self.expectation
    }
}

/// The plan's evidence: its vacuity policy and any backend configuration.
///
/// # Examples
///
/// ```
/// use theoremc_core::harness_plan::{EvidencePlan, KaniEvidencePlan, VacuityPolicy};
/// use theoremc_core::schema::KaniExpectation;
/// use std::num::NonZeroU32;
///
/// let evidence = EvidencePlan::new(
///     VacuityPolicy::RequireWitness,
///     Some(KaniEvidencePlan::new(
///         NonZeroU32::new(1).expect("non-zero"),
///         KaniExpectation::Success,
///     )),
/// );
/// assert!(
///     evidence.vacuity().requires_witness(),
///     "the evidence keeps the require-witness policy",
/// );
/// assert!(
///     evidence.kani().is_some(),
///     "the evidence keeps its Kani configuration",
/// );
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EvidencePlan {
    /// Whether vacuous success is acceptable.
    vacuity: VacuityPolicy,
    /// Kani's configuration, when Kani is the backend.
    kani: Option<KaniEvidencePlan>,
}

impl EvidencePlan {
    /// Records a vacuity policy and optional Kani configuration.
    #[must_use]
    pub const fn new(vacuity: VacuityPolicy, kani: Option<KaniEvidencePlan>) -> Self {
        Self { vacuity, kani }
    }

    /// Returns the vacuity policy.
    #[must_use]
    pub const fn vacuity(&self) -> &VacuityPolicy {
        &self.vacuity
    }

    /// Returns Kani's configuration, when present.
    #[must_use]
    pub const fn kani(&self) -> Option<KaniEvidencePlan> {
        self.kani
    }
}
