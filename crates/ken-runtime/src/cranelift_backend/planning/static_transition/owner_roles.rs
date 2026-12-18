//! CAPACITY step 7b: the three owner roles a lowered body consults, as
//! separate types (Architect owner-role ruling).
//!
//! A bare `PredeclaredFunctionId` is function identity only, never an owner.
//! `ContinuationEmissionOwner` stays the emission-owner/instance role. The
//! three roles here cannot be confused at a seam: a source-iterated planner
//! table is keyed by `SourceBodyOwner`, so passing a `DefiningUnit` or a
//! `PhysicalOwner` there does not compile.
//!
//! Construction is closed: each tuple field is private to this module, and
//! each type has one named constructor.
//! - `SourceBodyOwner`: only `StaticTransitionPlan::source_body_owner`, the
//!   semantic owner of a stamped source origin.
//! - `DefiningUnit`: only `DefiningUnit::stamp`, visible to the planner alone,
//!   at the planner facts that name the unit whose records a body reads.
//! - `PhysicalOwner`: only `PhysicalOwner::placed`, called by the lowering's
//!   physical-body binding.

use super::continuations::ContinuationEmissionOwner;
use super::units::PredeclaredFunctionId;

/// The raw source function whose body contains a lowered source origin. The
/// key of every source-iterating planner fact.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(in crate::cranelift_backend) struct SourceBodyOwner(PredeclaredFunctionId);

impl SourceBodyOwner {
    /// Only `StaticTransitionPlan::source_body_owner` calls this.
    pub(super) fn of_semantic_owner(function: PredeclaredFunctionId) -> Self {
        Self(function)
    }

    /// Planner-side comparison against a record's stored owner.
    pub(super) fn function(self) -> PredeclaredFunctionId {
        self.0
    }

    #[cfg(test)]
    pub(in crate::cranelift_backend) fn for_test(function: PredeclaredFunctionId) -> Self {
        Self(function)
    }
}

/// The unit whose planner records a nested or body authority reads: the
/// defining identity the planner stamps on its unit facts and response rows.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(in crate::cranelift_backend) struct DefiningUnit(PredeclaredFunctionId);

impl DefiningUnit {
    /// The planner's stamp. Not visible to lowering.
    pub(in crate::cranelift_backend::planning) fn stamp(function: PredeclaredFunctionId) -> Self {
        Self(function)
    }

    /// Lowering unit-test harnesses that bind a defining unit by hand.
    #[cfg(test)]
    pub(in crate::cranelift_backend) fn for_test(function: PredeclaredFunctionId) -> Self {
        Self(function)
    }

    /// The defining unit's function identity, for comparison against planner
    /// facts that record a function and for call-target declaration. It is
    /// not an owner and cannot become a `SourceBodyOwner`.
    pub(in crate::cranelift_backend) fn function(self) -> PredeclaredFunctionId {
        self.0
    }
}

/// The emitted Function a body is physically placed in.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(in crate::cranelift_backend) struct PhysicalOwner(ContinuationEmissionOwner);

impl PhysicalOwner {
    /// Only `AmbientBodyAuthority::bind_body` calls this: a new Function body
    /// is the only boundary that installs physical placement.
    pub(in crate::cranelift_backend) fn placed(owner: ContinuationEmissionOwner) -> Self {
        Self(owner)
    }

    /// The emission owner of the placing Function, for comparison against
    /// planned placements.
    pub(in crate::cranelift_backend) fn emission_owner(self) -> ContinuationEmissionOwner {
        self.0
    }
}
