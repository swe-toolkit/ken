//! Aggregate allocation events, ownership records, and the planner-side
//! aggregate lifecycle -- the synthesized-tree recipe, the lifetime-meet
//! derivation, and the closed ownership population.
//!
//! `RT-PLANNER-AGGREGATES-SPLIT` `D1` -- this module owns the aggregates
//! domain moved from the parent (`AggregateOccurrenceId`,
//! `AggregateOccurrenceProducer`, the shape/role/path/step/node vocabulary,
//! and `PlannedAggregateOwnership` + its read-only view). `StaticTransitionPlan`
//! stays in the parent; the impl block here reads ancestor-private root state
//! under the standing child-module pattern (item 4's `units.rs` precedent).
//!
//! The lowering-owned half (`AggregateAllocationEvent`,
//! `AggregateAllocationLedger`, `AggregateRelationClosure`) is a DIFFERENT
//! thing entirely and stays in `lowering/mod.rs` for item 15 -- see the D0
//! ledger's boundary proposal in
//! `docs/program/issues/RT-PLANNER-AGGREGATES-SPLIT.md`.

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};
#[cfg(feature = "px8-ds-test-support")]
use std::cell::{Cell, RefCell};

use super::continuations::{
    build_checked_binder_provenance, CheckedBinderProvenance, CheckedBinderResolution,
    CheckedCaseBinderLayout, CheckedCaseBinderRole, CheckedIhBinding,
    ContinuationOrdinaryEnvelopeRole, ContinuationWorkerCaptureSource,
    continuation_owner_entry_sources, continuation_owner_source_root, continuation_result_origins,
    forward_match_scrutinee,
    probe_nearest_exact_alias, walk_continuation_value_environment,
    ContinuationValueSourceAuthority, ExactAliasProbe,
};
use super::call_view::CallView;
use super::{
    UnitEmissionOrigins, inline_synthesized_seat_emission_owners, occurrence_authority,
    occurrence_subtree_contains,
    planner_capacity_error, planner_error, AbiCaptureProvenance, AbiUnitDefinition,
    BoundaryReferentOwner, ContinuationCallIdentity, ContinuationEmissionOwner,
    ContinuationEnvironmentClaim, ContinuationFrameIdentity, ContinuationSourceCoordinate,
    ContinuationSpecializationId, CraneliftBackendError, DeclarationCallTargetClass,
    EmittableCallKind, FieldIdentity,
    JoinResultRepresentation, PlannedOccurrenceChildAuthority, PlannedReferentLifetime,
    PredeclaredFunctionId, ProducerAlternativeSet, ProducerResultResolution, StaticOriginId,
    StaticTransitionPlan, SynthesizedConstructorRole,
    SynthesizedFixedConstructorRole,
};
use super::closure::{derive_case_producer_fact, CaseProducerSet};
use super::joins_traps::JoinScalarSpill;
use super::occurrences::lifetime_by_cells;
use super::responses::DeferredResponseSubCase;
use crate::boundary_value::{BoundaryClass, BoundaryTag};
use crate::cranelift_backend::surface::{unsupported, LoweringCause};
use crate::RuntimeExpr;

/// **`RT-DECL-CLOSURE-PORT` `D7` — the opaque identity of one aggregate
/// emission occurrence.**
///
/// Issued by the planner and only by the planner. The field is private to this
/// module, so lowering **cannot construct one** — it can only receive an
/// identity from an accessor that already interned it. That is the mechanical
/// form of "lowering does not construct identities"; a doc comment saying so
/// would be advisory, and this is not.
///
/// ## Why an identity rather than the emission origin
///
/// A `Lowered::Constructor` template outlives the occurrence that produced it.
/// Lowering builds the template at the `Construct` occurrence and may transfer
/// it into the carrier much later, at a `Let`, `Match`, `Call` or `Effect`
/// origin reached through nested producer traversal. The identity the emitter
/// needs is the **producer's**, and by then the emission origin is a different
/// occurrence entirely.
///
/// That is not a hypothesis: the sibling `synthesized_identity` field on the
/// template exists for exactly this reason and says so in its own comment —
/// *"the caller occurrence is not the constructor occurrence and therefore
/// cannot lawfully re-query its atom."* The allocation lane is the second fact
/// with that property, and it travels the same way.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
#[repr(transparent)]
pub(in crate::cranelift_backend) struct AggregateOccurrenceId(
    pub(in crate::cranelift_backend::planning::static_transition) u32,
);

impl AggregateOccurrenceId {
    #[cfg(any(test, feature = "checked-ih-realization-observation"))]
    pub(in crate::cranelift_backend) const fn observation_ordinal(self) -> u32 {
        self.0
    }
}
/// Which producer an aggregate occurrence record is about.
///
/// The two arms are the two ways an aggregate comes to exist, and they are
/// named by different authorities on purpose. A source aggregate is named by
/// its own occurrence in the program. A synthesized one has no occurrence to be
/// named by, so it is named by the closed compiler role that builds it — never
/// by the origin it happens to be emitted at, which belongs to whatever
/// expression the emission was reached through.
#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(in crate::cranelift_backend) enum AggregateOccurrenceProducer {
    /// A `Construct`/`Record` written in the program.
    Source(StaticOriginId),
    /// One exact compiler-synthesized producer USE.
    ///
    /// A role is a schema, not an identity, and neither is a role at a seat.
    /// Two uses of `PrivateTransferCount` at two seats are two occurrences even
    /// though their schema is one; two uses of `ResourceKind` at ONE seat --
    /// `ResourceKindMismatch` fields 0 and 1 -- are likewise two occurrences,
    /// and no seat-and-role key can separate them. The path is what does.
    SynthesizedUse {
        /// The exact `D5a` emission owner, `Predeclared` or `Specialization`.
        ///
        /// It is in the KEY, not merely on the record. One seat's body may be
        /// lowered under a predeclared unit and again inside a generated
        /// specialization context; those are different emissions and their
        /// records must not alias. Deriving this from the seat's provenance
        /// owner would collapse exactly the distinction `D5a` exists to keep.
        owner: ContinuationEmissionOwner,
        /// The source occurrence that anchors this synthesized use. Host-result
        /// trees use their `Effect`; a unit-boundary environment uses the exact
        /// source constructor that owns the closure-valued field.
        seat: StaticOriginId,
        /// Where in the seat's synthesized tree this use sits.
        ///
        /// ⛔ Not an ordinal. An ordinal would count emissions in lowering's
        /// control flow, which the planner does not execute; a path is measured
        /// structure that both sides state independently and can be checked
        /// against each other at construction.
        path: SynthesizedAggregatePath,
        /// The closed compiler role that builds this use.
        role: SynthesizedAggregateRole,
    },
}
/// The closed compiler role that builds one synthesized aggregate.
///
/// Constructor roles retain the semantic plane's existing constructor
/// identity. The environment arm names the record introduced when a
/// closure-valued source-constructor field is carried as a generated-unit call
/// input; it has no constructor identity because its shape is
/// [`PlannedAggregateShape::Record`].
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(in crate::cranelift_backend) enum SynthesizedAggregateRole {
    /// The full semantic constructor-role sum, fixed and `IOError`. Every
    /// `IOError` alternative is a real allocation with its own path, so this
    /// cannot be narrowed to the fixed half.
    Constructor(SynthesizedConstructorRole),
    /// The captured-environment Record introduced at a generated-unit input.
    UnitBoundaryEnvironment,
    /// **`RT-CHECKED-IH-CAPTURED-ENV-SCHEMA` tier 2 -- the checked-IH's
    /// CAPTURED environment.**
    ///
    /// A SIBLING of [`Self::UnitBoundaryEnvironment`], not a widening of it.
    /// That role is the capture-FREE unit-boundary case, and its sole
    /// production consumer gates on `captures.is_empty()` before emitting an
    /// empty-fields Record -- so a captured environment pushed through the same
    /// role would meet a consumer that both tests emptiness and builds no
    /// fields. The two populations share the owner/escape DERIVATION and
    /// nothing else.
    CheckedIhCapturedEnvironment,
    /// The positional captured environment of a statically known lexical
    /// closure crossing an exact generated-unit result or bind-continuation
    /// edge. The runtime aggregate carries captures only; code identity remains
    /// in the compiler-issued descriptor and never becomes a carrier tag.
    BoundaryClosureEnvironment,
    /// A defunctionalized recursive-position residual: forwarded child,
    /// worker Parameter tail, then the complete context Capture run.
    RecursivePositionResidual,
    /// The labelled carrier of one closure-argument flow member under one
    /// emission owner: `[Label, Child]`, where Child is the member's paired
    /// boundary closure environment record. Issued only for flows of two or
    /// more members; a one-member flow carries the paired record itself.
    ClosureArgumentFlow,
    /// Entry 17: the `ITree::Ret` a K context wraps around one predeclared
    /// unit's direct-style answer at one unit-answer Call occurrence.
    KContextUnitAnswerRet,
}

/// One parent-field disposition shared by the producer and both consumers.
/// The exact emitting owner matters: the same source body can be emitted in
/// different generated contexts with different capture runs.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(in crate::cranelift_backend) struct RecursiveResidualDisposition {
    pub(in crate::cranelift_backend) child: RecursiveResidualChildKind,
    pub(in crate::cranelift_backend) owner: ContinuationEmissionOwner,
    pub(in crate::cranelift_backend) parent: StaticOriginId,
    pub(in crate::cranelift_backend) position: u32,
    pub(in crate::cranelift_backend) constructor: super::ConstructorIdentity,
    pub(in crate::cranelift_backend) context: super::ContinuationContextId,
    pub(in crate::cranelift_backend) specialization: ContinuationSpecializationId,
    /// None for a single specialization at this gate; otherwise its ordinal
    /// in the exact planner-sorted candidate set.
    pub(in crate::cranelift_backend) label: Option<u32>,
    pub(in crate::cranelift_backend) worker_body_origin: StaticOriginId,
    pub(in crate::cranelift_backend) worker_captures: u32,
    pub(in crate::cranelift_backend) context_captures: u32,
    pub(in crate::cranelift_backend) missing_context_ordinals: Vec<u32>,
    pub(in crate::cranelift_backend) record: Option<AggregateOccurrenceId>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(in crate::cranelift_backend) enum RecursiveResidualChildKind {
    LexicalClosure,
    CheckedIhForce { child: StaticOriginId, seat: StaticOriginId, call_template_id: u64 },
}

impl RecursiveResidualDisposition {
    pub(in crate::cranelift_backend) fn wrapped(&self) -> bool {
        self.worker_captures != 0 || !self.missing_context_ordinals.is_empty()
    }

    pub(in crate::cranelift_backend) fn field_count(&self) -> usize {
        1 + usize::from(self.label.is_some())
            + self.worker_captures as usize + self.context_captures as usize
    }
}

/// A field is addressed by its planner-issued role, never by a borrowed
/// physical environment index or a count inferred from the received word.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(in crate::cranelift_backend) enum RecursiveCarrierRole {
    Child,
    Label,
    WorkerCapture { seat: StaticOriginId, ordinal: u32 },
    ContinuationInput { ordinal: u32 },
}

/// One issued slot has one R representation; members differ only in how
/// their writer supplies its Child to that representation.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(in crate::cranelift_backend) enum RecursiveCarrierMemberSchema {
    Residual,
    Boxed,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(in crate::cranelift_backend) struct RecursiveCarrierVariant {
    pub(in crate::cranelift_backend) specialization: ContinuationSpecializationId,
    pub(in crate::cranelift_backend) schema: RecursiveCarrierMemberSchema,
    pub(in crate::cranelift_backend) label: Option<u32>,
    pub(in crate::cranelift_backend) record: AggregateOccurrenceId,
    pub(in crate::cranelift_backend) roles: Vec<RecursiveCarrierRole>,
    /// The Child constructor's declared arity, independent of this Record's roles.
    pub(in crate::cranelift_backend) child_arity: u32,
}

/// An exact ConstructEmission site whose unwrapped Child needs a K→R box.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(in crate::cranelift_backend) struct RecursiveCarrierBoxedStore {
    pub(in crate::cranelift_backend) owner: ContinuationEmissionOwner,
    pub(in crate::cranelift_backend) parent: StaticOriginId,
    pub(in crate::cranelift_backend) position: u32,
    pub(in crate::cranelift_backend) constructor: super::ConstructorIdentity,
    pub(in crate::cranelift_backend) specialization: ContinuationSpecializationId,
    pub(in crate::cranelift_backend) label: u32,
    pub(in crate::cranelift_backend) record: Option<AggregateOccurrenceId>,
}

/// Exactly one declared writer is selected at a source constructor field.
pub(in crate::cranelift_backend) enum RecursiveCarrierStore<'plan> {
    Residual(&'plan RecursiveResidualDisposition),
    Boxed(&'plan RecursiveCarrierBoxedStore),
}

impl RecursiveCarrierVariant {
    pub(in crate::cranelift_backend) fn role_index(
        &self, role: RecursiveCarrierRole,
    ) -> Result<usize, CraneliftBackendError> {
        let mut matches = self.roles.iter().enumerate().filter(|(_, item)| **item == role);
        let index = matches.next().map(|(index, _)| index)
            .ok_or_else(|| planner_error("recursive carrier variant has no requested role"))?;
        if matches.next().is_some() {
            return Err(planner_error("recursive carrier variant duplicates a field role"));
        }
        Ok(index)
    }
}

/// Each actual construct store records the issued Child occurrence and its
/// aggregate identity. A transport call's routed answer is not a slot store.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(in crate::cranelift_backend) enum RecursiveCarrierChild {
    ConstructChild { origin: StaticOriginId, record: AggregateOccurrenceId },
    CheckedIhForceChild { origin: StaticOriginId, record: AggregateOccurrenceId },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(in crate::cranelift_backend) enum RecursiveCarrierStoreKind {
    ConstructEmission,
    CheckedIhForce,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(in crate::cranelift_backend) struct RecursiveCarrierEdge {
    pub(in crate::cranelift_backend) specialization: ContinuationSpecializationId,
    pub(in crate::cranelift_backend) kind: RecursiveCarrierStoreKind,
    pub(in crate::cranelift_backend) origin: StaticOriginId,
    pub(in crate::cranelift_backend) owner: ContinuationEmissionOwner,
    pub(in crate::cranelift_backend) child: RecursiveCarrierChild,
}

/// One closed flow set and one sum schema per recursive constructor slot.
/// The label is omitted exactly when the flow has one member. Only the
/// recorded edges may insert a Child into this slot's R representation.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(in crate::cranelift_backend) struct RecursiveCarrierSlot {
    pub(in crate::cranelift_backend) eliminator: StaticOriginId,
    pub(in crate::cranelift_backend) constructor: super::ConstructorIdentity,
    pub(in crate::cranelift_backend) position: u32,
    pub(in crate::cranelift_backend) flow: Vec<ContinuationSpecializationId>,
    pub(in crate::cranelift_backend) variants: Vec<RecursiveCarrierVariant>,
    pub(in crate::cranelift_backend) edges: Vec<RecursiveCarrierEdge>,
}

impl RecursiveCarrierSlot {
    pub(in crate::cranelift_backend) fn variant(
        &self, specialization: ContinuationSpecializationId,
    ) -> Result<&RecursiveCarrierVariant, CraneliftBackendError> {
        if !self.flow.contains(&specialization) {
            return Err(planner_error("recursive carrier member is outside the slot flow"));
        }
        let mut matching = self.variants.iter().filter(|variant| variant.specialization == specialization);
        let variant = matching.next().ok_or_else(|| planner_error(
            "recursive carrier slot has an unissued member variant",
        ))?;
        if matching.next().is_some() {
            return Err(planner_error("recursive carrier slot duplicates a member variant"));
        }
        Ok(variant)
    }

    pub(in crate::cranelift_backend) fn edge(
        &self, specialization: ContinuationSpecializationId,
        kind: RecursiveCarrierStoreKind,
        origin: StaticOriginId,
        owner: ContinuationEmissionOwner,
    ) -> Result<&RecursiveCarrierEdge, CraneliftBackendError> {
        self.variant(specialization)?;
        let mut matching = self.edges.iter().filter(|edge| edge.specialization == specialization
            && edge.kind == kind && edge.origin == origin && edge.owner == owner);
        let edge = matching.next().ok_or_else(|| planner_error(
            "recursive carrier writer has no issued coercion edge",
        ))?;
        if matching.next().is_some() {
            return Err(planner_error("recursive carrier writer has two coercion edges"));
        }
        Ok(edge)
    }
}

/// Compile-time identity and positional environment schema for one lexical
/// closure that may cross a generated-unit boundary.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(in crate::cranelift_backend) struct BoundaryClosureEnvironment {
    owner: ContinuationEmissionOwner,
    seat: StaticOriginId,
    body_origin: StaticOriginId,
    params: Vec<String>,
    /// The capture words of the closure value the seat constructs under the
    /// owner ([`StaticTransitionPlan::closure_capture_words`]).
    capture_words: Vec<super::continuations::ClosureCaptureWord>,
    /// The capturing-closure worker whose ABI `capture_words` is, derived
    /// with them ([`StaticTransitionPlan::closure_capture_words_and_worker`]).
    /// A closure reconstructed from this environment names it as its code.
    /// `None` for every closure without a static capture run.
    worker: Option<super::closure_arguments::ClosureArgumentSpecializationId>,
    record: AggregateOccurrenceId,
}

impl BoundaryClosureEnvironment {
    pub(in crate::cranelift_backend) fn owner(&self) -> ContinuationEmissionOwner {
        self.owner
    }

    pub(in crate::cranelift_backend) fn seat(&self) -> StaticOriginId {
        self.seat
    }

    pub(in crate::cranelift_backend) fn body_origin(&self) -> StaticOriginId {
        self.body_origin
    }

    pub(in crate::cranelift_backend) fn params(&self) -> &[String] {
        &self.params
    }

    pub(in crate::cranelift_backend) fn capture_words(&self) -> &[super::continuations::ClosureCaptureWord] {
        &self.capture_words
    }

    pub(in crate::cranelift_backend) fn worker(
        &self,
    ) -> Option<super::closure_arguments::ClosureArgumentSpecializationId> {
        self.worker
    }

    pub(in crate::cranelift_backend) fn record(&self) -> AggregateOccurrenceId {
        self.record
    }
}

/// One issued placement decision per causal K-call identity. Transport
/// membership is independent of owner equality: the source worker and the
/// destination unit, not the call's original emitter, decide whether a
/// checked-IH environment crosses a unit boundary.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(in crate::cranelift_backend) enum KCallPlacement {
    /// Emitted by its planner emission owner; no environment transport.
    InPlace { emitter: ContinuationEmissionOwner },
    /// The environment is transported into `destination_unit`'s worker body.
    /// `destination` may equal the identity's emission owner: this is still a
    /// real transport when the destination unit differs from the source unit.
    Transported {
        destination: ContinuationEmissionOwner,
        destination_unit: ContinuationSpecializationId,
    },
}

impl KCallPlacement {
    fn emission_owner(self) -> ContinuationEmissionOwner {
        match self {
            Self::InPlace { emitter } => emitter,
            Self::Transported { destination, .. } => destination,
        }
    }
}

/// One authorized transport of a force-materialized checked-IH environment.
///
/// This is not another aggregate emission record. `source_owner + seat` names
/// the sole materialization; `destination_owner + destination_construct_origin
/// + recursive_position` names the exact crossing where the continuation call
/// result substitutes for the raw closure. Both endpoints are planner facts,
/// so lowering neither borrows by owner nor searches by seat.
#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(in crate::cranelift_backend) struct CheckedIhEnvironmentTransport {
    source_owner: ContinuationEmissionOwner,
    source_specialization: ContinuationSpecializationId,
    source_call_identity: ContinuationCallIdentity,
    seat: StaticOriginId,
    source_result_origin: StaticOriginId,
    source_worker_body_origin: StaticOriginId,
    source_continuation_origin: StaticOriginId,
    source_recursive_position: u32,
    destination_owner: ContinuationEmissionOwner,
    destination_body_origin: StaticOriginId,
    destination_construct_origin: StaticOriginId,
    recursive_position: u32,
    source_record: AggregateOccurrenceId,
    source_lifetime: PlannedReferentLifetime,
    destination_lifetime: PlannedReferentLifetime,
    continuation_input_morphism: Vec<(
        u32,
        ContinuationSourceCoordinate,
        StaticOriginId,
        CheckedIhTransportInputDestination,
    )>,
}

pub(in crate::cranelift_backend) enum CheckedIhTransportResolution<'p> {
    Single(&'p CheckedIhEnvironmentTransport),
    /// One exact transport per issued member, in the set's label order.
    Alternatives {
        set: &'p ProducerAlternativeSet,
        members: Vec<&'p CheckedIhEnvironmentTransport>,
    },
}

/// Construction authority for a required consumer paired with the exact
/// emitted call whose Result is its before-value. The generated-entry quotient
/// remains unchanged; this discriminator is carried beside it.
mod required_consumer_destination {
    use super::super::continuations::{
        checked_frame_for_consumer,
    };
    use super::*;

    #[derive(Clone, Debug, Eq, PartialEq)]
    pub(in crate::cranelift_backend) struct RequiredConsumerDestination {
        defining_transport: CheckedIhEnvironmentTransport,
        consumer_occurrence: (StaticOriginId, Option<u64>, ContinuationEmissionOwner),
    }

    #[derive(Clone, Debug, Eq, PartialEq)]
    pub(in crate::cranelift_backend) struct RequiredConsumerCall {
        destination: RequiredConsumerDestination,
    }

    pub(in crate::cranelift_backend::planning::static_transition) fn
    pair_detached_required_consumer(
        plan: &StaticTransitionPlan<'_>,
        transport: &CheckedIhEnvironmentTransport,
        frames: &[super::super::responses::DetachedPostCallFrame],
    ) -> Result<RequiredConsumerCall, CraneliftBackendError> {
        #[cfg(feature = "px8-ds-test-support")]
        let transport = required_consumer_defining_transport(plan, transport)?;
        let consumer = frames.iter().find(|frame| frame.computational_match).ok_or_else(|| {
            planner_error(
                "an exact detached required consumer has no computational occurrence",
            )
        })?;
        let consumer_occurrence = (
            consumer.origin,
            checked_frame_for_consumer(plan, consumer.origin)?,
            consumer.placement,
        );
        let destination = RequiredConsumerDestination {
            defining_transport: transport.clone(),
            consumer_occurrence,
        };
        Ok(RequiredConsumerCall { destination })
    }

    impl RequiredConsumerCall {
        pub(in crate::cranelift_backend) fn destination(
            &self,
        ) -> &RequiredConsumerDestination {
            &self.destination
        }
    }

    impl RequiredConsumerDestination {
        pub(in crate::cranelift_backend) fn defining_transport(
            &self,
        ) -> &CheckedIhEnvironmentTransport {
            &self.defining_transport
        }

        pub(in crate::cranelift_backend) fn defining_call_identity(
            &self,
        ) -> &ContinuationCallIdentity {
            self.defining_transport.source_call_identity()
        }

        pub(in crate::cranelift_backend) fn defining_owner(
            &self,
        ) -> ContinuationEmissionOwner {
            self.defining_transport.destination_owner
        }

        pub(in crate::cranelift_backend) fn defining_body_origin(&self) -> StaticOriginId {
            self.defining_transport.destination_body_origin
        }

        pub(in crate::cranelift_backend) fn defining_result_origin(&self) -> StaticOriginId {
            self.defining_transport.source_result_origin
        }

        pub(in crate::cranelift_backend) fn consumer_occurrence(
            &self,
        ) -> (StaticOriginId, Option<u64>, ContinuationEmissionOwner) {
            self.consumer_occurrence
        }
    }
}

pub(super) use required_consumer_destination::pair_detached_required_consumer;
pub(in crate::cranelift_backend) use required_consumer_destination::{
    RequiredConsumerCall, RequiredConsumerDestination,
};

/// Which destination environment one transported continuation input indexes.
/// The domain tag is part of the morphism; the same integer in these two
/// frames is not the same coordinate.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(in crate::cranelift_backend) enum CheckedIhTransportInputDestination {
    LexicalEnvironment(u32),
    EntryFrame(u32),
}

/// The environment whose indices a checked-IH transport input names.
/// A context and exact call coordinate are required for application seats;
/// neither a source construct nor a certificate's entry can stand in for one.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(in crate::cranelift_backend) enum CheckedIhTransportConsumerSeat {
    Assembly(StaticOriginId),
    Application {
        context: super::ContinuationContextId,
        coordinate: CheckedIhGeneratedEntryCallCoordinate,
    },
}

impl CheckedIhTransportConsumerSeat {
    pub(in crate::cranelift_backend) fn application(
        context: super::ContinuationContextId,
        invocation_origin: StaticOriginId,
        call_origin: StaticOriginId,
        callee_origin: StaticOriginId,
    ) -> Self {
        Self::Application {
            context,
            coordinate: CheckedIhGeneratedEntryCallCoordinate {
                invocation_origin, call_origin, callee_origin,
            },
        }
    }
}

/// The post-access, source-specific application-seat projection. Stage 1
/// remains on the transport; this stage cannot be consulted by per-emitter
/// availability before total generated-entry admissions exist.
pub(in crate::cranelift_backend) type CheckedIhTransportApplicationInputs = BTreeMap<
    (ContinuationCallIdentity, super::ContinuationContextId, CheckedIhGeneratedEntryCallCoordinate,
     u32, ContinuationSourceCoordinate),
    CheckedIhTransportInputDestination,
>;

/// Which runtime environment owns an immediate checked-IH K binding.
///
/// Only `ImmediateInvocationEnvironment` is derivable in production. The other
/// closed arms exist under test support so compile-preserving mutations can
/// prove that the domain tag, source-slot substitution, and final-residual
/// substitution are independently rejected rather than accepted by integer
/// coincidence.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(in crate::cranelift_backend) enum CheckedIhKAvailabilityDomain {
    ImmediateInvocationEnvironment,
    #[cfg(feature = "px8-ds-test-support")]
    ForeignRuntimeEnvironment,
    #[cfg(feature = "px8-ds-test-support")]
    SourceRecursiveSlot,
    #[cfg(feature = "px8-ds-test-support")]
    FinalRecursorResidual,
}

/// The exact immediate runtime coordinate at which one governed descendant
/// invocation reads inherited continuation capability K.
///
/// Consumer and environment identity travel with the number. This is neither a
/// semantic [`CheckedIhBinding`] nor any existing source/transport locator.
#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(in crate::cranelift_backend) struct CheckedIhImmediateKBindingLocator {
    invocation_origin: StaticOriginId,
    callee_origin: StaticOriginId,
    environment_domain: CheckedIhKAvailabilityDomain,
    environment_index: u32,
}

#[allow(dead_code)]
impl CheckedIhImmediateKBindingLocator {
    pub(in crate::cranelift_backend) fn invocation_origin(&self) -> StaticOriginId {
        self.invocation_origin
    }

    pub(in crate::cranelift_backend) fn callee_origin(&self) -> StaticOriginId {
        self.callee_origin
    }

    pub(in crate::cranelift_backend) fn environment_domain(
        &self,
    ) -> CheckedIhKAvailabilityDomain {
        self.environment_domain
    }

    pub(in crate::cranelift_backend) fn environment_index(&self) -> u32 {
        self.environment_index
    }
}

/// The forward proof that one already-issued captured continuation capability
/// remains in scope at one recursively exposed checked invocation.
///
/// Every field is an existing occurrence, frame, binder, or call fact. The
/// record carries no dynamic result identity: in particular, the transport's
/// earlier source result is not an input to this proof.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(in crate::cranelift_backend) struct CheckedIhSelfResumptionStep {
    construct_origin: StaticOriginId,
    active_frame_origin: StaticOriginId,
    recursive_child_origin: StaticOriginId,
    selected_alternative: u32,
    selected_case_body_origin: StaticOriginId,
    invocation_origin: StaticOriginId,
    call_origin: StaticOriginId,
    callee_origin: StaticOriginId,
    callee_binding: CheckedIhBinding,
    /// The closed locator population for this step. Production derives one;
    /// retaining the population lets validation reject absence or ambiguity
    /// rather than making either state unrepresentable to mutation controls.
    immediate_k_locators: Vec<CheckedIhImmediateKBindingLocator>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(in crate::cranelift_backend) struct CheckedIhCapabilityInheritance {
    destination_owner: ContinuationEmissionOwner,
    destination_body_origin: StaticOriginId,
    self_resumption_steps: Vec<CheckedIhSelfResumptionStep>,
}

/// The ordinary Ret/capture destination of the fresh result conditionally
/// produced by applying an inherited continuation capability.
///
/// This is intentionally a sibling of [`CheckedIhCapabilityInheritance`], not
/// its tail. It names no transport source result and states no value equality.
/// The Ret binder is one; its consumers are a population. Every boundary
/// closure in the Ret case body that captures and reads the ordinary
/// constructor child is a member, and none is selected over another.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(in crate::cranelift_backend) struct CheckedIhFreshResultDestination {
    active_frame_origin: StaticOriginId,
    ret_case_body_origin: StaticOriginId,
    constructor_child: CheckedBinderProvenance,
    /// Non-empty, strictly ordered by (closure_origin, capture_ordinal).
    captures: Vec<CheckedIhFreshResultCapture>,
}

/// One boundary closure that captures and reads the fresh result's ordinary
/// constructor child.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(in crate::cranelift_backend) struct CheckedIhFreshResultCapture {
    closure_environment_record: AggregateOccurrenceId,
    closure_origin: StaticOriginId,
    closure_body_origin: StaticOriginId,
    closure_parameter_count: u32,
    capture_ordinal: u32,
    capture_occurrence: StaticOriginId,
    body_capture_reads: Vec<StaticOriginId>,
}

/// The final self-resumption arrival at one generated entry. This identity owns
/// the sanitized P/G/N access coordinate and immediate-K locator. It is
/// deliberately distinct from the producer source of a Tail result route.
#[derive(Clone, Debug, Eq, PartialEq)]
struct CheckedIhGeneratedEntryArrival {
    invocation_origin: StaticOriginId,
    call_origin: StaticOriginId,
    callee_origin: StaticOriginId,
    binding: CheckedIhBinding,
    immediate_k_locator: CheckedIhImmediateKBindingLocator,
}

/// The governed K-application coordinate and immediate K locator at the source
/// of one fresh-result route. Keeping them in one value makes source
/// composition structural rather than an agreement between sibling fields.
#[derive(Clone, Debug, Eq, PartialEq)]
struct CheckedIhFreshResultSource {
    invocation_origin: StaticOriginId,
    call_origin: StaticOriginId,
    callee_origin: StaticOriginId,
    binding: CheckedIhBinding,
    immediate_k_locator: CheckedIhImmediateKBindingLocator,
}

/// How the exact governed producer result reaches the selected Ret body's
/// logical input binder.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum CheckedIhFreshResultRetInputDelivery {
    ProducerResultDirect,
    /// Test-only substitution of an independent carried word for the exact
    /// producer result. It must be rejected before publication.
    #[cfg(feature = "px8-ds-test-support")]
    IndependentCarriedWord,
}

/// Direction of the statically certified dynamic value-flow edge.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum CheckedIhFreshResultDirection {
    Forward,
    /// Test-only reversal with identical endpoints.
    #[cfg(feature = "px8-ds-test-support")]
    SinkToSource,
}

/// One planner-owned, directed route from a governed K application to the
/// exact ordinary Ret/capture destination. It contains no result value, source
/// call identity, emission-local block/value number, or runtime carrier.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(in crate::cranelift_backend) enum CheckedIhFreshResultRoute {
    /// The accepted body-refined governed invocation-return relation.
    DirectInvocationReturn {
        source: CheckedIhFreshResultSource,
        destination: CheckedIhFreshResultDestination,
    },
    /// The governed producer result moves directly and forward to the exact
    /// shared Ret input. This is compiler authority only: D2 names the edge but
    /// does not emit or consume it.
    TailProducerToRet {
        source: CheckedIhFreshResultSource,
        selected_case_body_origin: StaticOriginId,
        active_frame_origin: StaticOriginId,
        direction: CheckedIhFreshResultDirection,
        ret_case_body_origin: StaticOriginId,
        ret_input_binder: CheckedBinderProvenance,
        ret_input_delivery: CheckedIhFreshResultRetInputDelivery,
        /// D3-RECUT (b2/R3, Case-B): the ordinal, within the producer worker's
        /// captured-environment carrier, of the continuation's bound result
        /// parameter (the `outcome` the k-Match consumes). This is the Tail-route
        /// analogue of one Direct destination member's
        /// [`CheckedIhFreshResultCapture::capture_ordinal`]: recorded here at route
        /// construction by identity (the unique worker capture whose binder
        /// provenance is the continuation closure's parameter), so the composed-
        /// return closeout reads the outcome carrier field by descriptor rather
        /// than by a numeric formula. A compile-time planning fact only; no runtime
        /// value is stored.
        fresh_result_capture_ordinal: u32,
    },
}

/// Move-only planner proof that one already-selected transport member agrees
/// with the exact generated-entry projection and the governed Tail-to-Ret plan.
/// It contains compiler identities only; no value, block, ABI slot, or runtime
/// carrier can be stored here.
pub(in crate::cranelift_backend) struct CheckedIhForwardRetPlanProof {
    source_call_identity: ContinuationCallIdentity,
    entry_invocation_origin: StaticOriginId,
    entry_call_origin: StaticOriginId,
    entry_callee_origin: StaticOriginId,
    entry_binding: CheckedIhBinding,
    entry_immediate_k_locator: CheckedIhImmediateKBindingLocator,
    invocation_origin: StaticOriginId,
    call_origin: StaticOriginId,
    callee_origin: StaticOriginId,
    binding: CheckedIhBinding,
    selected_case_body_origin: StaticOriginId,
    active_frame_origin: StaticOriginId,
    direction: CheckedIhFreshResultDirection,
    ret_case_body_origin: StaticOriginId,
    ret_input_field_position: u32,
    delivery: CheckedIhFreshResultRetInputDelivery,
    /// D3-RECUT (b2/R3, Case-B): the Tail producer worker's captured-environment
    /// carrier ordinal of the continuation's bound result (`outcome`), carried
    /// from the route's `fresh_result_capture_ordinal` so the composed-return
    /// closeout reads the outcome by descriptor rather than by a numeric formula.
    fresh_result_capture_ordinal: u32,
}

/// One planner-only continuation-inheritance projection of an existing
/// checked-IH environment transport.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(in crate::cranelift_backend) struct CheckedIhContinuationInheritance {
    transport: CheckedIhEnvironmentTransport,
    capability: CheckedIhCapabilityInheritance,
    fresh_result_destination: CheckedIhFreshResultDestination,
}

/// The exact generated-function entry at which one or more source-specific
/// continuation inheritances converge.
///
/// This is the quotient key. Source-call identity is deliberately absent: it
/// is a class member, not a discriminator available at generated entry.
#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(super) struct CheckedIhGeneratedEntryCoordinate {
    context: super::ContinuationContextId,
    enclosing_specialization: ContinuationSpecializationId,
    worker_body_origin: StaticOriginId,
    binding: CheckedIhBinding,
    invocation_origin: StaticOriginId,
    call_origin: StaticOriginId,
    callee_origin: StaticOriginId,
}

/// Only the route authority shared at generated entry. A Direct source is the
/// common arrival; a Tail source belongs to the selected transport member.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(in crate::cranelift_backend) enum CheckedIhGeneratedEntryRoute {
    DirectInvocationReturn {
        source: CheckedIhFreshResultSource,
        destination: CheckedIhFreshResultDestination,
    },
    TailProducerToRet,
}

#[cfg(feature = "px8-ds-test-support")]
impl CheckedIhGeneratedEntryRoute {
    fn destination_mut(&mut self) -> Option<&mut CheckedIhFreshResultDestination> {
        match self {
            Self::DirectInvocationReturn { destination, .. } => Some(destination),
            Self::TailProducerToRet => None,
        }
    }
}

/// One producer's Tail plan, selected by its source-call identity only after
/// the transport has been chosen. It is never published in the access map.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(in crate::cranelift_backend) struct CheckedIhTailProducerRoute {
    source: CheckedIhFreshResultSource,
    selected_case_body_origin: StaticOriginId,
    active_frame_origin: StaticOriginId,
    direction: CheckedIhFreshResultDirection,
    ret_case_body_origin: StaticOriginId,
    ret_input_binder: CheckedBinderProvenance,
    ret_input_delivery: CheckedIhFreshResultRetInputDelivery,
    fresh_result_capture_ordinal: u32,
}

fn split_fresh_result_route(
    route: CheckedIhFreshResultRoute,
) -> (CheckedIhGeneratedEntryRoute, Option<CheckedIhTailProducerRoute>) {
    match route {
        CheckedIhFreshResultRoute::DirectInvocationReturn { source, destination } => (
            CheckedIhGeneratedEntryRoute::DirectInvocationReturn { source, destination },
            None,
        ),
        CheckedIhFreshResultRoute::TailProducerToRet {
            source,
            selected_case_body_origin,
            active_frame_origin,
            direction,
            ret_case_body_origin,
            ret_input_binder,
            ret_input_delivery,
            fresh_result_capture_ordinal,
        } => (
            CheckedIhGeneratedEntryRoute::TailProducerToRet,
            Some(CheckedIhTailProducerRoute {
                source,
                selected_case_body_origin,
                active_frame_origin,
                direction,
                ret_case_body_origin,
                ret_input_binder,
                ret_input_delivery,
                fresh_result_capture_ordinal,
            }),
        ),
    }
}

/// The typed authority common to every source-specific member of one
/// generated-entry quotient class. No source-specific Tail plan, transport, or
/// derivation ancestry lives here: equality disagreement is a planner error.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(in crate::cranelift_backend) struct CheckedIhGeneratedEntryProjection {
    destination_owner: ContinuationEmissionOwner,
    destination_body_origin: StaticOriginId,
    arrival: CheckedIhGeneratedEntryArrival,
    pub(in crate::cranelift_backend) route: CheckedIhGeneratedEntryRoute,
    /// Test-support coordinates for the still-emitted pre-D3
    /// header/fallback path. This is observation metadata only, absent from
    /// production and from every lowering authority type.
    #[cfg(feature = "px8-ds-test-support")]
    pre_d3_emission_observation: Option<CheckedIhPreD3EmissionObservationCoordinate>,
}

#[cfg(feature = "px8-ds-test-support")]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct CheckedIhPreD3EmissionObservationCoordinate {
    invocation_origin: StaticOriginId,
    call_origin: StaticOriginId,
    callee_origin: StaticOriginId,
    active_frame_origin: StaticOriginId,
    ret_case_body_origin: StaticOriginId,
}

/// Planner-only proof that all source-specific inheritances reaching one exact
/// generated entry agree on the consumer authority lowering needs there.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) struct CheckedIhGeneratedEntryConfluence {
    members: BTreeMap<ContinuationCallIdentity, Option<CheckedIhTailProducerRoute>>,
    retarget_caller: ContinuationCallIdentity,
    projection: CheckedIhGeneratedEntryProjection,
}

/// Capsule-independent coordinate of one checked-IH call that can arrive at
/// source-call dispatch in an access-bearing generated function.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(in crate::cranelift_backend) struct CheckedIhGeneratedEntryCallCoordinate {
    invocation_origin: StaticOriginId,
    call_origin: StaticOriginId,
    callee_origin: StaticOriginId,
}

impl StaticTransitionPlan<'_> {
    pub(super) fn checked_ih_entry_owners_at(
        &self, origin: StaticOriginId,
    ) -> BTreeSet<ContinuationEmissionOwner> {
        let mut owners = BTreeSet::new();
        // Confluence, inheritance and application-input rows are consumed
        // through these closed admissions at the generated entry. Count the
        // actual placement rather than the transport's lexical source.
        for access in self.checked_ih_generated_entry_accesses.values() {
            for (coordinate, admission) in &access.admissions {
                if [coordinate.invocation_origin, coordinate.call_origin, coordinate.callee_origin].contains(&origin) {
                    owners.insert(match admission {
                        CheckedIhGeneratedEntryAdmission::Governed(projection) => projection.destination_owner,
                        CheckedIhGeneratedEntryAdmission::NonGoverned => ContinuationEmissionOwner::Specialization(access.enclosing_specialization),
                    });
                }
            }
        }
        owners
    }
}

impl CheckedIhGeneratedEntryCallCoordinate {
    pub(in crate::cranelift_backend) fn invocation_origin(self) -> StaticOriginId {
        self.invocation_origin
    }
}

/// The total, planner-derived classification of one call-coordinate member.
/// `NonGoverned` is positive membership in the closed `P \\ G` relation; it is
/// never synthesized from lookup absence or a fallback arm.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(in crate::cranelift_backend) enum CheckedIhGeneratedEntryAdmission {
    Governed(CheckedIhGeneratedEntryProjection),
    NonGoverned,
}

/// Sanitized compile-time authority installed in exactly one generated
/// function. The source-specific certificate members and graph caller are
/// intentionally unrepresentable here.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(in crate::cranelift_backend) struct CheckedIhGeneratedEntryAccess {
    context: super::ContinuationContextId,
    enclosing_specialization: ContinuationSpecializationId,
    worker_body_origin: StaticOriginId,
    admissions: BTreeMap<
        CheckedIhGeneratedEntryCallCoordinate,
        CheckedIhGeneratedEntryAdmission,
    >,
}

#[cfg(feature = "px8-ds-test-support")]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum CheckedIhPublishedProjectionControlLayer {
    Direct,
    Tail,
}

#[cfg(feature = "px8-ds-test-support")]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct CheckedIhPublishedProjectionControlApplication {
    context: super::ContinuationContextId,
    coordinate: CheckedIhGeneratedEntryCallCoordinate,
    mutation: CheckedIhGeneratedEntryConfluenceMutation,
    layer: CheckedIhPublishedProjectionControlLayer,
}

#[cfg(feature = "px8-ds-test-support")]
thread_local! {
    static CHECKED_IH_PUBLISHED_PROJECTION_CONTROL_APPLICATIONS:
        RefCell<Vec<CheckedIhPublishedProjectionControlApplication>> =
            const { RefCell::new(Vec::new()) };
}

impl CheckedIhGeneratedEntryAccess {
    pub(in crate::cranelift_backend) fn context(&self) -> super::ContinuationContextId {
        self.context
    }

    pub(in crate::cranelift_backend) fn enclosing_specialization(
        &self,
    ) -> ContinuationSpecializationId {
        self.enclosing_specialization
    }

    pub(in crate::cranelift_backend) fn worker_body_origin(&self) -> StaticOriginId {
        self.worker_body_origin
    }

    /// Test-only consumer mutation after planner validation and before any
    /// generated-function `Var` forwarding. It changes only the published
    /// sanitized projection; call keys and admission variants remain exact.
    ///
    /// The semantic route selector is load-bearing. Direct controls must reach
    /// the terminal generated-entry consumer without corrupting a Tail
    /// certificate, while Tail controls must be caught by the retained D2
    /// access/confluence equality. Dense coordinates and map order choose
    /// neither population.
    #[cfg(feature = "px8-ds-test-support")]
    fn mutate_published_governed_projection_layer_for_control(
        &mut self,
        mutation: CheckedIhGeneratedEntryConfluenceMutation,
        layer: CheckedIhPublishedProjectionControlLayer,
    ) {
        let context = self.context;
        for (coordinate, admission) in &mut self.admissions {
            let CheckedIhGeneratedEntryAdmission::Governed(projection) = admission else {
                continue;
            };
            let projection_layer = match projection.route() {
                CheckedIhGeneratedEntryRoute::DirectInvocationReturn { .. } => {
                    CheckedIhPublishedProjectionControlLayer::Direct
                }
                CheckedIhGeneratedEntryRoute::TailProducerToRet => {
                    CheckedIhPublishedProjectionControlLayer::Tail
                }
            };
            if projection_layer != layer {
                continue;
            }
            let before = projection.clone();
            if mutation == CheckedIhGeneratedEntryConfluenceMutation::LocatorIndex {
                projection.arrival.immediate_k_locator.environment_index = u32::MAX;
            } else {
                mutate_checked_ih_generated_entry_projection(projection, mutation);
            }
            if *projection == before {
                continue;
            }
            CHECKED_IH_PUBLISHED_PROJECTION_CONTROL_APPLICATIONS.with(|applications| {
                applications
                    .borrow_mut()
                    .push(CheckedIhPublishedProjectionControlApplication {
                        context,
                        coordinate: *coordinate,
                        mutation,
                        layer,
                    });
            });
        }
    }

    #[cfg(feature = "px8-ds-test-support")]
    pub(in crate::cranelift_backend) fn mutate_published_direct_projection_for_control(
        &mut self,
        mutation: CheckedIhGeneratedEntryConfluenceMutation,
    ) {
        self.mutate_published_governed_projection_layer_for_control(
            mutation,
            CheckedIhPublishedProjectionControlLayer::Direct,
        );
    }

    #[cfg(feature = "px8-ds-test-support")]
    pub(in crate::cranelift_backend) fn mutate_published_tail_projection_for_control(
        &mut self,
        mutation: CheckedIhGeneratedEntryConfluenceMutation,
    ) {
        self.mutate_published_governed_projection_layer_for_control(
            mutation,
            CheckedIhPublishedProjectionControlLayer::Tail,
        );
    }

    #[cfg(feature = "px8-ds-test-support")]
    pub(in crate::cranelift_backend) fn reset_published_projection_control_observations() {
        CHECKED_IH_PUBLISHED_PROJECTION_CONTROL_APPLICATIONS
            .with(|applications| applications.borrow_mut().clear());
    }

    #[cfg(feature = "px8-ds-test-support")]
    fn record_published_projection_control_reach(
        &self,
        invocation_origin: StaticOriginId,
        call_origin: StaticOriginId,
        callee_origin: StaticOriginId,
        layer: CheckedIhPublishedProjectionControlLayer,
        observation: &str,
    ) {
        let coordinate = CheckedIhGeneratedEntryCallCoordinate {
            invocation_origin,
            call_origin,
            callee_origin,
        };
        CHECKED_IH_PUBLISHED_PROJECTION_CONTROL_APPLICATIONS.with(|applications| {
            let applications = applications.borrow();
            let Some(application) = applications.iter().find(|application| {
                application.context == self.context
                    && application.coordinate == coordinate
                    && application.layer == layer
            }) else {
                return;
            };
            let direct_applied = applications.iter().any(|application| {
                application.layer == CheckedIhPublishedProjectionControlLayer::Direct
            });
            let tail_applied = applications.iter().any(|application| {
                application.layer == CheckedIhPublishedProjectionControlLayer::Tail
            });
            eprintln!(
                "RT_CHECKED_IH_PUBLISHED_PROJECTION_CONTROL_{observation} \
                 layer={layer:?} mutation={:?} direct_applied={direct_applied} \
                 tail_applied={tail_applied}",
                application.mutation,
            );
        });
    }

    #[cfg(feature = "px8-ds-test-support")]
    pub(in crate::cranelift_backend) fn record_direct_projection_control_validation(
        &self,
        invocation_origin: StaticOriginId,
        call_origin: StaticOriginId,
        callee_origin: StaticOriginId,
    ) {
        self.record_published_projection_control_reach(
            invocation_origin,
            call_origin,
            callee_origin,
            CheckedIhPublishedProjectionControlLayer::Direct,
            "VALIDATION",
        );
    }

    #[cfg(feature = "px8-ds-test-support")]
    fn record_selected_tail_projection_control(
        &self,
        invocation_origin: StaticOriginId,
        call_origin: StaticOriginId,
        callee_origin: StaticOriginId,
    ) {
        self.record_published_projection_control_reach(
            invocation_origin,
            call_origin,
            callee_origin,
            CheckedIhPublishedProjectionControlLayer::Tail,
            "SELECTED",
        );
    }

    /// The sole generated-entry lookup. The map is total over the closed
    /// planner-derived call population, so absence is always a planner error.
    pub(in crate::cranelift_backend) fn admission_for(
        &self,
        invocation_origin: StaticOriginId,
        call_origin: StaticOriginId,
        callee_origin: StaticOriginId,
    ) -> Option<&CheckedIhGeneratedEntryAdmission> {
        let key = CheckedIhGeneratedEntryCallCoordinate {
            invocation_origin,
            call_origin,
            callee_origin,
        };
        #[cfg(feature = "px8-ds-test-support")]
        let operation_count = match checked_ih_generated_entry_arrival_mutation() {
            CheckedIhGeneratedEntryArrivalMutation::DuplicateLookup => 2,
            CheckedIhGeneratedEntryArrivalMutation::SkipLookup => 0,
            _ => 1,
        };
        #[cfg(not(feature = "px8-ds-test-support"))]
        let operation_count = 1;

        let mut selected = None;
        for _ in 0..operation_count {
            let current = self.admissions.get(&key);
            #[cfg(feature = "px8-ds-test-support")]
            if let Some(admission) = current {
                record_checked_ih_generated_entry_admission_outcome(
                    self,
                    key,
                    matches!(admission, CheckedIhGeneratedEntryAdmission::Governed(_)),
                );
            }
            selected = current;
        }
        selected
    }

    /// Side-effect-free lookup of the governed projection for one generated-entry
    /// coordinate. Unlike [`Self::admission_for`], this records NO admission-outcome
    /// observation (it must not perturb `admission_outcome_count`), so it is safe to
    /// call from the forward-Ret closeout's test-support reach recording. Returns
    /// `None` for an absent key or a NonGoverned admission. D3-RECUT (b2 inc1 fix).
    #[cfg(feature = "px8-ds-test-support")]
    pub(in crate::cranelift_backend) fn governed_projection_for(
        &self,
        invocation_origin: StaticOriginId,
        call_origin: StaticOriginId,
        callee_origin: StaticOriginId,
    ) -> Option<&CheckedIhGeneratedEntryProjection> {
        let key = CheckedIhGeneratedEntryCallCoordinate {
            invocation_origin,
            call_origin,
            callee_origin,
        };
        match self.admissions.get(&key) {
            Some(CheckedIhGeneratedEntryAdmission::Governed(projection)) => Some(projection),
            _ => None,
        }
    }
}

impl CheckedIhGeneratedEntryProjection {
    pub(in crate::cranelift_backend) fn destination_owner(
        &self,
    ) -> ContinuationEmissionOwner {
        self.destination_owner
    }

    pub(in crate::cranelift_backend) fn destination_body_origin(&self) -> StaticOriginId {
        self.destination_body_origin
    }

    pub(in crate::cranelift_backend) fn binding(&self) -> CheckedIhBinding {
        self.arrival.binding
    }

    pub(in crate::cranelift_backend) fn immediate_k_locator(
        &self,
    ) -> &CheckedIhImmediateKBindingLocator {
        &self.arrival.immediate_k_locator
    }

    pub(in crate::cranelift_backend) fn matches_governed_arrival(
        &self,
        invocation_origin: StaticOriginId,
        call_origin: StaticOriginId,
        callee_origin: StaticOriginId,
    ) -> bool {
        (
            self.arrival.invocation_origin,
            self.arrival.call_origin,
            self.arrival.callee_origin,
        ) == (invocation_origin, call_origin, callee_origin)
    }

    /// Whether the Direct route's governed application source is exactly the
    /// generated-entry arrival validated by lowering. Tail intentionally
    /// answers false because its producer source is an earlier application.
    pub(in crate::cranelift_backend) fn direct_source_matches_governed_arrival(&self) -> bool {
        match &self.route {
            CheckedIhGeneratedEntryRoute::DirectInvocationReturn { source, .. } => {
                source.invocation_origin == self.arrival.invocation_origin
                    && source.call_origin == self.arrival.call_origin
                    && source.callee_origin == self.arrival.callee_origin
                    && source.binding == self.arrival.binding
                    && source.immediate_k_locator == self.arrival.immediate_k_locator
            }
            CheckedIhGeneratedEntryRoute::TailProducerToRet => false,
        }
    }

    pub(in crate::cranelift_backend) fn route(&self) -> &CheckedIhGeneratedEntryRoute {
        &self.route
    }

    pub(in crate::cranelift_backend) fn fresh_result_destination(
        &self,
    ) -> Option<&CheckedIhFreshResultDestination> {
        match &self.route {
            CheckedIhGeneratedEntryRoute::DirectInvocationReturn { destination, .. } => {
                Some(destination)
            }
            CheckedIhGeneratedEntryRoute::TailProducerToRet => None,
        }
    }

    #[cfg(feature = "px8-ds-test-support")]
    pub(in crate::cranelift_backend) fn pre_d3_emission_observation(
        &self,
    ) -> Option<(
        StaticOriginId,
        StaticOriginId,
        StaticOriginId,
        StaticOriginId,
        StaticOriginId,
    )> {
        self.pre_d3_emission_observation.map(|coordinate| {
            (
                coordinate.invocation_origin,
                coordinate.call_origin,
                coordinate.callee_origin,
                coordinate.active_frame_origin,
                coordinate.ret_case_body_origin,
            )
        })
    }
}

impl CheckedIhFreshResultRoute {
    fn source(&self) -> &CheckedIhFreshResultSource {
        match self {
            Self::DirectInvocationReturn { source, .. }
            | Self::TailProducerToRet { source, .. } => source,
        }
    }

    #[cfg(feature = "px8-ds-test-support")]
    fn source_mut(&mut self) -> &mut CheckedIhFreshResultSource {
        match self {
            Self::DirectInvocationReturn { source, .. }
            | Self::TailProducerToRet { source, .. } => source,
        }
    }

    fn destination(&self) -> Option<&CheckedIhFreshResultDestination> {
        match self {
            Self::DirectInvocationReturn { destination, .. } => Some(destination),
            Self::TailProducerToRet { .. } => None,
        }
    }

    #[cfg(feature = "px8-ds-test-support")]
    fn destination_mut(&mut self) -> Option<&mut CheckedIhFreshResultDestination> {
        match self {
            Self::DirectInvocationReturn { destination, .. } => Some(destination),
            Self::TailProducerToRet { .. } => None,
        }
    }
}

impl CheckedIhForwardRetPlanProof {
    pub(in crate::cranelift_backend) fn source_call_identity(&self) -> &ContinuationCallIdentity {
        &self.source_call_identity
    }

    pub(in crate::cranelift_backend) fn active_frame_origin(&self) -> StaticOriginId {
        self.active_frame_origin
    }

    pub(in crate::cranelift_backend) fn ret_case_body_origin(&self) -> StaticOriginId {
        self.ret_case_body_origin
    }

    pub(in crate::cranelift_backend) fn ret_input_field_position(&self) -> u32 {
        self.ret_input_field_position
    }

    /// The Tail producer worker's captured-environment carrier ordinal of the
    /// continuation's bound result (`outcome`). D3-RECUT (b2/R3): the closeout
    /// projects this carrier field as the k-Match's Parameter-0.
    pub(in crate::cranelift_backend) fn fresh_result_capture_ordinal(&self) -> u32 {
        self.fresh_result_capture_ordinal
    }

    /// The governed certificate E's generated-entry arrival coordinate (the
    /// selected projection's `arrival`; see the `entry_*: arrival.*` population
    /// in `checked_ih_forward_ret_plan_proof`). D3-RECUT (b2 inc1 fix): the
    /// forward-SSA-edge closeout consumed at a non-governed current call records
    /// E's capsule reach on this coordinate — the same key the displaced
    /// downstream governed arrival used. Test-support observation only.
    #[cfg(feature = "px8-ds-test-support")]
    pub(in crate::cranelift_backend) fn entry_binding(&self) -> CheckedIhBinding {
        self.entry_binding
    }

    #[cfg(feature = "px8-ds-test-support")]
    pub(in crate::cranelift_backend) fn entry_invocation_origin(&self) -> StaticOriginId {
        self.entry_invocation_origin
    }

    #[cfg(feature = "px8-ds-test-support")]
    pub(in crate::cranelift_backend) fn entry_call_origin(&self) -> StaticOriginId {
        self.entry_call_origin
    }

    #[cfg(feature = "px8-ds-test-support")]
    pub(in crate::cranelift_backend) fn entry_callee_origin(&self) -> StaticOriginId {
        self.entry_callee_origin
    }
}

/// Read-only split view returned by the exact continuation-inheritance
/// accessor. The two proofs cannot be mistaken for one transitive result edge.
pub(in crate::cranelift_backend) struct CheckedIhContinuationInheritanceView<'plan> {
    transport: &'plan CheckedIhEnvironmentTransport,
    capability: &'plan CheckedIhCapabilityInheritance,
    fresh_result_destination: &'plan CheckedIhFreshResultDestination,
}

impl CheckedIhContinuationInheritanceView<'_> {
    pub(in crate::cranelift_backend) fn transport(&self) -> &CheckedIhEnvironmentTransport {
        self.transport
    }

    pub(in crate::cranelift_backend) fn capability(&self) -> &CheckedIhCapabilityInheritance {
        self.capability
    }

    pub(in crate::cranelift_backend) fn fresh_result_destination(
        &self,
    ) -> &CheckedIhFreshResultDestination {
        self.fresh_result_destination
    }
}

impl CheckedIhCapabilityInheritance {
    pub(in crate::cranelift_backend) fn destination_owner(&self) -> ContinuationEmissionOwner {
        self.destination_owner
    }

    pub(in crate::cranelift_backend) fn destination_body_origin(&self) -> StaticOriginId {
        self.destination_body_origin
    }

    pub(in crate::cranelift_backend) fn active_frame_origin(&self) -> StaticOriginId {
        self.self_resumption_steps
            .last()
            .expect("a validated inheritance has at least one self-resumption step")
            .callee_binding
            .frame_origin
    }

    pub(in crate::cranelift_backend) fn recursive_position(&self) -> u32 {
        self.self_resumption_steps
            .last()
            .expect("a validated inheritance has at least one self-resumption step")
            .callee_binding
            .recursive_position
    }

    pub(in crate::cranelift_backend) fn immediate_k_locator(
        &self,
    ) -> Option<&CheckedIhImmediateKBindingLocator> {
        let final_step = self.self_resumption_steps.last()?;
        let [locator] = final_step.immediate_k_locators.as_slice() else {
            return None;
        };
        Some(locator)
    }
}

impl CheckedIhEnvironmentTransport {
    pub(in crate::cranelift_backend) fn source_owner(&self) -> ContinuationEmissionOwner {
        self.source_owner
    }

    pub(in crate::cranelift_backend) fn source_specialization(
        &self,
    ) -> ContinuationSpecializationId {
        self.source_specialization
    }

    pub(in crate::cranelift_backend) fn source_call_identity(&self) -> &ContinuationCallIdentity {
        &self.source_call_identity
    }

    pub(in crate::cranelift_backend) fn seat(&self) -> StaticOriginId {
        self.seat
    }

    pub(in crate::cranelift_backend) fn source_record(&self) -> AggregateOccurrenceId {
        self.source_record
    }

    pub(in crate::cranelift_backend) fn destination_owner(&self) -> ContinuationEmissionOwner {
        self.destination_owner
    }

    pub(in crate::cranelift_backend) fn destination_construct_origin(&self) -> StaticOriginId {
        self.destination_construct_origin
    }

    pub(in crate::cranelift_backend) fn recursive_position(&self) -> u32 {
        self.recursive_position
    }

    fn assembly_continuation_input_index(
        &self,
        ordinal: u32,
        coordinate: ContinuationSourceCoordinate,
        seat: StaticOriginId,
    ) -> Option<CheckedIhTransportInputDestination> {
        self.continuation_input_morphism.iter().find_map(
            |(held_ordinal, held_coordinate, held_seat, destination)| {
                (*held_ordinal == ordinal && *held_coordinate == coordinate
                    && *held_seat == seat).then_some(*destination)
            },
        )
    }

    pub(in crate::cranelift_backend) fn continuation_input_count(&self) -> usize {
        self.continuation_input_morphism.len()
    }

    pub(in crate::cranelift_backend) fn destination_body_origin(&self) -> StaticOriginId {
        self.destination_body_origin
    }

    /// The eliminator whose continuation the source specialization runs.
    pub(in crate::cranelift_backend) fn source_continuation_origin(&self) -> StaticOriginId {
        self.source_continuation_origin
    }

    /// The origin that receives the source call's answer.
    pub(in crate::cranelift_backend) fn source_result_origin(&self) -> StaticOriginId {
        self.source_result_origin
    }
}
impl StaticTransitionPlan<'_> {
    pub(in crate::cranelift_backend) fn continuation_input_index(
        &self,
        transport: &CheckedIhEnvironmentTransport,
        ordinal: u32,
        coordinate: ContinuationSourceCoordinate,
        seat: CheckedIhTransportConsumerSeat,
    ) -> Option<CheckedIhTransportInputDestination> {
        match seat {
            CheckedIhTransportConsumerSeat::Assembly(origin) => transport
                .assembly_continuation_input_index(ordinal, coordinate, origin),
            CheckedIhTransportConsumerSeat::Application { context, coordinate: call } => self
                .checked_ih_transport_application_inputs
                .get(&(transport.source_call_identity.clone(), context, call, ordinal, coordinate))
                .copied(),
        }
    }
}

/// Which aggregate shape one producer occurrence builds.
///
/// ⛔ Deliberately its own two-member enum rather than a reuse of
/// [`crate::boundary_value::BoundaryClass`]. That type is the *node* class and
/// admits five ground shapes; the population here is exactly the shapes that
/// **have children to take a lifetime meet over**, and spelling it as its own
/// type is what makes a `Bytes` occurrence a type error here instead of a
/// record nothing ever consumes.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(in crate::cranelift_backend) enum PlannedAggregateShape {
    Constructor,
    Record,
}
/// A read-only view of one planned aggregate ownership record.
///
/// ⭐ Every accessor answers from the ONE record the occurrence names. Nothing
/// here searches, and nothing takes a coordinate — a consumer that could pass a
/// coordinate could pass the wrong one, which is the defect this projection
/// exists to make unspellable.
pub(in crate::cranelift_backend) struct PlannedAggregateView<'plan> {
    record: &'plan PlannedAggregateOwnership,
}
impl<'plan> PlannedAggregateView<'plan> {
    pub(in crate::cranelift_backend) fn id(&self) -> AggregateOccurrenceId {
        self.record.id
    }

    pub(in crate::cranelift_backend) fn producer(&self) -> &'plan AggregateOccurrenceProducer {
        &self.record.producer
    }

    /// The producer's own source occurrence, for a source aggregate.
    ///
    /// `None` for a compiler-synthesized use, which has no occurrence in the
    /// program — an absence, not a coordinate to fall back on.
    pub(in crate::cranelift_backend) fn producer_origin(&self) -> Option<StaticOriginId> {
        match &self.record.producer {
            AggregateOccurrenceProducer::Source(origin) => Some(*origin),
            AggregateOccurrenceProducer::SynthesizedUse { .. } => None,
        }
    }

    pub(in crate::cranelift_backend) fn owner(&self) -> Option<PredeclaredFunctionId> {
        self.record.owner
    }

    pub(in crate::cranelift_backend) fn shape(&self) -> PlannedAggregateShape {
        self.record.shape
    }

    /// The ruled allocation lane. ⛔ Read here, never re-derived from the value.
    pub(in crate::cranelift_backend) fn allocation(&self) -> PlannedAggregateAllocation {
        self.record.allocation
    }

    pub(in crate::cranelift_backend) fn meet(&self) -> PlannedReferentLifetime {
        self.record.meet
    }

    /// The ordered children, with each one's position, source occurrence,
    /// lifetime and possible referent owners.
    pub(in crate::cranelift_backend) fn children(&self) -> &'plan [PlannedAggregateChild] {
        &self.record.children
    }

    /// The closed positional child recipe for a compiler-synthesized
    /// aggregate. Source aggregates have no such recipe.
    pub(in crate::cranelift_backend) fn declared_children(
        &self,
    ) -> Option<&[SynthesizedAggregateNode]> {
        self.record.declared_children.as_deref()
    }
}
/// Test-only, closure-free observation of one issued continuation-inheritance
/// projection. Numeric origins are reports only; production selection never
/// consumes this type.
#[cfg(feature = "px8-ds-test-support")]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CheckedIhContinuationInheritanceObservation {
    pub source_specialization: u32,
    pub source_call_identity: String,
    pub source_result_origin: u32,
    pub destination_specialization: u32,
    pub destination_body_origin: u32,
    pub active_frame_lineage: Vec<u32>,
    pub destination_construct_origin: u32,
    pub recursive_child_origin: u32,
    pub selected_case_body_origin: u32,
    pub active_frame_origin: u32,
    pub recursive_position: u32,
    pub invocation_origin: u32,
    pub call_origin: u32,
    pub callee_origin: u32,
    pub immediate_k_locator_count: usize,
    pub immediate_k_locator_invocation_origin: u32,
    pub immediate_k_locator_callee_origin: u32,
    pub immediate_k_locator_domain: String,
    pub immediate_k_environment_index: u32,
    pub immediate_k_preceding_environment_provenance: Option<String>,
    pub immediate_k_lineage_environment_indices: Vec<u32>,
    pub ret_case_body_origin: u32,
    pub closure_origin: u32,
    pub capture_ordinal: u32,
    pub capture_occurrence: u32,
    pub closure_body_origin: u32,
    pub body_capture_reads: Vec<u32>,
    pub closure_parameter_count: usize,
    pub fresh_result_capture_count: usize,
    pub fresh_result_captures: Vec<(u32, u32)>,
    pub fresh_result_constructor_child: String,
    pub fresh_destination_mentions_source_result: bool,
    pub ordinary_non_governed_exclusion_count: usize,
    pub descriptor_only_exclusion_count: usize,
}

#[cfg(feature = "px8-ds-test-support")]
thread_local! {
    static CONTINUATION_INHERITANCE_OBSERVATION_ACTIVE: Cell<bool> = const { Cell::new(false) };
    static CONTINUATION_INHERITANCE_OBSERVATIONS:
        RefCell<Vec<CheckedIhContinuationInheritanceObservation>> = const { RefCell::new(Vec::new()) };
    static CONTINUATION_INHERITANCE_DESCRIPTOR_ONLY_EXCLUSIONS: Cell<usize> = const { Cell::new(0) };
    static GENERATED_ENTRY_OBSERVATION_ACTIVE: Cell<bool> = const { Cell::new(false) };
    static GENERATED_ENTRY_OBSERVATIONS:
        RefCell<Vec<CheckedIhGeneratedEntryObservation>> = const { RefCell::new(Vec::new()) };
    static GENERATED_ENTRY_ADMISSION_OBSERVATIONS:
        RefCell<Vec<CheckedIhGeneratedEntryAdmissionObservation>> =
            const { RefCell::new(Vec::new()) };
    static GENERATED_ENTRY_ARRIVAL_MUTATION:
        Cell<CheckedIhGeneratedEntryArrivalMutation> =
            const { Cell::new(CheckedIhGeneratedEntryArrivalMutation::Exact) };
    static GENERATED_ENTRY_ADMISSION_MUTATION:
        Cell<CheckedIhGeneratedEntryAdmissionMutation> =
            const { Cell::new(CheckedIhGeneratedEntryAdmissionMutation::Exact) };
    static RETAINED_RESULT_CLOSURE_PROOF_MUTATION:
        Cell<RetainedResultClosureProofMutation> =
            const { Cell::new(RetainedResultClosureProofMutation::Exact) };
    static RETAINED_RESULT_CLOSURE_PROOF_MUTATION_APPLIED: Cell<usize> = const { Cell::new(0) };
}

/// Closure-free report of one planner certificate class and its downstream
/// installation/reach state. Numeric origins are reports only.
#[cfg(feature = "px8-ds-test-support")]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CheckedIhGeneratedEntryObservation {
    pub context: u32,
    pub enclosing_specialization: u32,
    pub worker_body_origin: u32,
    pub binding_frame_origin: u32,
    pub binding_recursive_position: u32,
    pub invocation_origin: u32,
    pub call_origin: u32,
    pub callee_origin: u32,
    pub members: Vec<String>,
    pub retarget_caller: String,
    pub destination_owner: String,
    pub destination_body_origin: u32,
    pub locator_invocation_origin: u32,
    pub locator_callee_origin: u32,
    pub locator_domain: String,
    pub locator_index: u32,
    pub fresh_result_route: String,
    pub forward_ret_coordinates: Vec<ComposedReturnForwardRetCoordinateObservation>,
    pub installed: bool,
    pub reached_count: usize,
    pub reached_exact_capsule: bool,
    pub reached_carried_residual: bool,
}

/// Closure-free report of the complete total-admission population. The
/// planner-derived binding remains observation-only for `NonGoverned` rows and
/// never enters the sanitized lowering object.
#[cfg(feature = "px8-ds-test-support")]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CheckedIhGeneratedEntryAdmissionObservation {
    pub context: u32,
    pub enclosing_specialization: u32,
    pub worker_body_origin: u32,
    pub binding_frame_origin: u32,
    pub binding_recursive_position: u32,
    /// Whether the position above holds a container and the call asks for the
    /// result of the child in it.
    pub binding_lifted: bool,
    pub invocation_origin: u32,
    pub call_origin: u32,
    pub callee_origin: u32,
    pub governed: bool,
    pub installed: bool,
    pub installation_count: usize,
    pub raw_arrival_count: usize,
    pub admission_outcome_count: usize,
    pub governed_validation_count: usize,
    pub ordinary_continuation_count: usize,
}

/// Operation-side mutations for the per-arrival equality. Each moves the real
/// lookup, full validation, or sealed continuation while leaving the four
/// independently incremented observation counters unchanged.
#[cfg(feature = "px8-ds-test-support")]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CheckedIhGeneratedEntryArrivalMutation {
    Exact,
    DuplicateLookup,
    SkipLookup,
    DuplicateGovernedValidation,
    SkipGovernedValidation,
    GovernedThroughNonGoverned,
    NonGovernedThroughGoverned,
}

/// Population-side mutations for both variants of the closed P/G/N admission
/// partition. Each perturbs the real map before its unchanged set laws run.
#[cfg(feature = "px8-ds-test-support")]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CheckedIhGeneratedEntryAdmissionMutation {
    Exact,
    DropGoverned,
    DropNonGoverned,
    DuplicateGoverned,
    DuplicateNonGoverned,
    GovernedToNonGoverned,
    NonGovernedToGoverned,
    GovernedProjectedCollision,
    NonGovernedProjectedCollision,
}

/// Mutations for the retained result-closure proof and its final consumer.
///
/// Proof-tuple arms change the already-derived typed population before the
/// unchanged exactness validator consumes it. Alternatives are taken only from
/// real planner rows: all other issued owners, bodies, constructor fields,
/// generated targets, or captured lexical occurrences. The downstream arm
/// removes the exact real static-body call edge after production and before its
/// unchanged count detector. The suppression arm skips the caller's exact
/// authorization consumer while leaving the result-derived environment record
/// and both weaker M4 arms present. No numeric identity is synthesized.
#[cfg(feature = "px8-ds-test-support")]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RetainedResultClosureProofMutation {
    Exact,
    DropTypedOccurrence,
    DuplicateTypedOccurrence,
    SubstituteEveryOtherOwner,
    SubstituteEveryOtherBody,
    SubstituteEveryOtherField,
    SubstituteEveryOtherTarget,
    PermuteCaptureOrder,
    WidenToEveryOtherCapturedClosure,
    DropExactStaticBodyCallEdge,
    SuppressResultAuthorizationArm,
}

#[cfg(feature = "px8-ds-test-support")]
pub fn with_retained_result_closure_proof_mutation<T>(
    mutation: RetainedResultClosureProofMutation,
    f: impl FnOnce() -> T,
) -> T {
    struct Restore;
    impl Drop for Restore {
        fn drop(&mut self) {
            RETAINED_RESULT_CLOSURE_PROOF_MUTATION
                .with(|active| active.set(RetainedResultClosureProofMutation::Exact));
        }
    }

    RETAINED_RESULT_CLOSURE_PROOF_MUTATION.with(|active| active.set(mutation));
    RETAINED_RESULT_CLOSURE_PROOF_MUTATION_APPLIED.with(|count| count.set(0));
    let _restore = Restore;
    f()
}

#[cfg(feature = "px8-ds-test-support")]
pub fn retained_result_closure_proof_mutation_is_exact() -> bool {
    RETAINED_RESULT_CLOSURE_PROOF_MUTATION.with(Cell::get)
        == RetainedResultClosureProofMutation::Exact
}

#[cfg(feature = "px8-ds-test-support")]
pub fn retained_result_closure_proof_mutation_applied() -> usize {
    RETAINED_RESULT_CLOSURE_PROOF_MUTATION_APPLIED.with(Cell::get)
}

/// Population-side mutations for the generated-entry quotient and its exact
/// typed projection. Each variant perturbs a governed member before the
/// unchanged certificate checks consume it.
#[cfg(feature = "px8-ds-test-support")]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CheckedIhGeneratedEntryConfluenceMutation {
    Exact,
    ContextOnlyKey,
    SourceIdentityInKey,
    ProjectionInKey,
    EntryFromRouteSource,
    DestinationOwner,
    DestinationBody,
    BindingFrame,
    BindingPosition,
    LocatorInvocation,
    LocatorCallee,
    LocatorDomain,
    LocatorIndex,
    FreshActiveFrame,
    FreshRetBody,
    FreshConstructorRole,
    FreshConstructorCoordinate,
    FreshClosureRecord,
    FreshClosureOrigin,
    FreshClosureBody,
    FreshClosureParameterCount,
    FreshCaptureOrdinal,
    FreshCaptureOccurrence,
    FreshBodyReadMembership,
    RouteRemoval,
    RouteDuplication,
    RouteCrossVariant,
    RouteWrongActiveFrame,
    RouteWrongSelectedCase,
    RouteWrongDirectEdge,
    RouteWrongRetInputBody,
    RouteWrongRetInputBinder,
    RouteWrongGovernedKey,
    RouteWrongDelivery,
    RouteReversed,
    RouteDisagreement,
    TailMemberSource,
    TailMemberRetBody,
    TailMemberCaptureOrdinal,
    RemoveFirstMember,
    DuplicateFirstMember,
    FilterCollidingMember,
    PermuteInheritanceOrder,
    PermuteContextInterningOrder,
}

/// Compile-preserving mutations at the post-selection D2 authority join.
/// Every non-suppression arm changes one operand after generated-entry
/// validation and exact transport selection, so its refusal cannot be borrowed
/// from an upstream planner gate.
///
/// `SubstituteForwardEdgeWord` is the one D3 live-edge control: it fires at the
/// governed Tail closeout emission, after the authority has formed correctly,
/// and carries an independent non-result word on the forward SSA edge instead of
/// the call's exact Trap-checked runtime Result. It is the AC-CAUSAL-PAIR
/// discriminator that separates result identity from producer existence and
/// binding -- the edge and the sink are unchanged; only the word delivered to the
/// shared Ret block is wrong, so a fixture that greens under it would not depend
/// on the exact result reaching the exit.
#[cfg(feature = "px8-ds-test-support")]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ComposedReturnForwardRetAuthorityMutation {
    Exact,
    SuppressForInertness,
    RemoveTailAuthorityAt(usize),
    DuplicateTailAuthorityAt(usize),
    WrongMember,
    ProjectionDisagreement,
    WrongSource,
    ProducerSourceFromEntry,
    WrongSink,
    SubstituteForwardEdgeWord,
}

/// Complete compiler-only coordinate shared by one planned Tail route and its
/// post-selection forward-Ret authority. This is observation data only.
#[cfg(feature = "px8-ds-test-support")]
#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct ComposedReturnForwardRetCoordinateObservation {
    pub source_call_identity: String,
    pub entry_invocation_origin: String,
    pub entry_call_origin: String,
    pub entry_callee_origin: String,
    pub entry_binding: String,
    pub entry_immediate_k_locator: String,
    pub invocation_origin: String,
    pub call_origin: String,
    pub callee_origin: String,
    pub binding: String,
    pub selected_case_body_origin: String,
    pub active_frame_origin: String,
    pub ret_case_body_origin: String,
    pub ret_input_binder: String,
    pub direction: String,
    pub delivery: String,
}

/// One successfully formed compiler-only D2 Tail producer-to-Ret authority.
#[cfg(feature = "px8-ds-test-support")]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ComposedReturnForwardRetAuthorityObservation {
    pub coordinate: ComposedReturnForwardRetCoordinateObservation,
    pub return_body_block: String,
}

/// One actual consumer-call observation pairing current C with selected I and,
/// when authority forms, the independently derived certificate coordinates E/S.
#[cfg(feature = "px8-ds-test-support")]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ComposedReturnForwardRetRoleWitnessObservation {
    pub current_invocation_origin: String,
    pub current_call_origin: String,
    pub current_callee_origin: String,
    pub current_admission: String,
    pub selected_source_call_identity: String,
    pub outcome: String,
    pub formed_coordinate: Option<ComposedReturnForwardRetCoordinateObservation>,
}

/// One per-route observation of the (A) collapsibility discriminator's OWN
/// determination (inc2 (b) pin, Architect evt_1qf2wn2sfbq7x / runtime-qa
/// evt_6vhnvcxpp1fx1). Recorded directly from
/// `checked_ih_forward_edge_route_collapsible`, INDEPENDENT of the
/// `tail_worker_body_is_ret_kmatch` short-circuit that hides the effect tail
/// behaviorally, so the preventive guard's classification is pinned even though
/// it flips no arm on today's programs. The discriminating pair a test asserts is
/// a collapsible route AND a non-collapsible route classified oppositely.
#[cfg(feature = "px8-ds-test-support")]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ComposedReturnForwardEdgeCollapsibilityObservation {
    pub active_frame_origin: String,
    pub collapsible: bool,
    /// Purity determinations for every exact recursive-unit body candidate behind
    /// this route. A singleton is required for collapse; retaining the divergent
    /// population here pins the HS5 effect-tail body even though multiplicity
    /// already makes that route non-collapsible.
    pub candidate_body_purities: Vec<bool>,
}

#[cfg(feature = "px8-ds-test-support")]
thread_local! {
    static GENERATED_ENTRY_CONFLUENCE_MUTATION:
        Cell<CheckedIhGeneratedEntryConfluenceMutation> =
            const { Cell::new(CheckedIhGeneratedEntryConfluenceMutation::Exact) };
    static FORWARD_RET_AUTHORITY_MUTATION:
        Cell<ComposedReturnForwardRetAuthorityMutation> =
            const { Cell::new(ComposedReturnForwardRetAuthorityMutation::Exact) };
    static FORWARD_RET_AUTHORITY_OBSERVATIONS:
        RefCell<Vec<ComposedReturnForwardRetAuthorityObservation>> =
            const { RefCell::new(Vec::new()) };
    static FORWARD_RET_AUTHORITY_APPLICATIONS: Cell<usize> = const { Cell::new(0) };
    static FORWARD_RET_AUTHORITY_POPULATION_SOURCES:
        RefCell<Vec<ContinuationCallIdentity>> = const { RefCell::new(Vec::new()) };
    static FORWARD_RET_ROLE_WITNESS_ACTIVE: Cell<bool> = const { Cell::new(false) };
    static FORWARD_RET_ROLE_WITNESS_OBSERVATIONS:
        RefCell<Vec<ComposedReturnForwardRetRoleWitnessObservation>> =
            const { RefCell::new(Vec::new()) };
    static FORWARD_EDGE_COLLAPSIBILITY_ACTIVE: Cell<bool> = const { Cell::new(false) };
    static FORWARD_EDGE_COLLAPSIBILITY_OBSERVATIONS:
        RefCell<Vec<ComposedReturnForwardEdgeCollapsibilityObservation>> =
            const { RefCell::new(Vec::new()) };
}

#[cfg(feature = "px8-ds-test-support")]
pub fn with_checked_ih_generated_entry_confluence_mutation<T>(
    mutation: CheckedIhGeneratedEntryConfluenceMutation,
    f: impl FnOnce() -> T,
) -> T {
    struct Restore;
    impl Drop for Restore {
        fn drop(&mut self) {
            GENERATED_ENTRY_CONFLUENCE_MUTATION.with(|active| {
                active.set(CheckedIhGeneratedEntryConfluenceMutation::Exact)
            });
        }
    }
    GENERATED_ENTRY_CONFLUENCE_MUTATION.with(|active| active.set(mutation));
    let _restore = Restore;
    f()
}

#[cfg(feature = "px8-ds-test-support")]
pub fn checked_ih_generated_entry_confluence_mutation_is_exact() -> bool {
    GENERATED_ENTRY_CONFLUENCE_MUTATION.with(Cell::get)
        == CheckedIhGeneratedEntryConfluenceMutation::Exact
}

#[cfg(feature = "px8-ds-test-support")]
pub fn with_composed_return_forward_ret_authority_mutation<T>(
    mutation: ComposedReturnForwardRetAuthorityMutation,
    f: impl FnOnce() -> T,
) -> (T, Vec<ComposedReturnForwardRetAuthorityObservation>, usize) {
    struct Restore;
    impl Drop for Restore {
        fn drop(&mut self) {
            FORWARD_RET_AUTHORITY_MUTATION
                .with(|active| active.set(ComposedReturnForwardRetAuthorityMutation::Exact));
            FORWARD_RET_AUTHORITY_OBSERVATIONS
                .with(|observations| observations.borrow_mut().clear());
            FORWARD_RET_AUTHORITY_APPLICATIONS.with(|count| count.set(0));
            FORWARD_RET_AUTHORITY_POPULATION_SOURCES.with(|sources| sources.borrow_mut().clear());
        }
    }

    FORWARD_RET_AUTHORITY_MUTATION.with(|active| active.set(mutation));
    FORWARD_RET_AUTHORITY_OBSERVATIONS.with(|observations| observations.borrow_mut().clear());
    FORWARD_RET_AUTHORITY_APPLICATIONS.with(|count| count.set(0));
    FORWARD_RET_AUTHORITY_POPULATION_SOURCES.with(|sources| sources.borrow_mut().clear());
    let restore = Restore;
    let result = f();
    let observations = FORWARD_RET_AUTHORITY_OBSERVATIONS
        .with(|observations| std::mem::take(&mut *observations.borrow_mut()));
    let applications = FORWARD_RET_AUTHORITY_APPLICATIONS.with(|count| count.replace(0));
    drop(restore);
    (result, observations, applications)
}

#[cfg(feature = "px8-ds-test-support")]
pub fn with_composed_return_forward_ret_role_witnesses<T>(
    f: impl FnOnce() -> T,
) -> (T, Vec<ComposedReturnForwardRetRoleWitnessObservation>) {
    struct Restore;
    impl Drop for Restore {
        fn drop(&mut self) {
            FORWARD_RET_ROLE_WITNESS_ACTIVE.with(|active| active.set(false));
            FORWARD_RET_ROLE_WITNESS_OBSERVATIONS
                .with(|observations| observations.borrow_mut().clear());
        }
    }

    FORWARD_RET_ROLE_WITNESS_OBSERVATIONS.with(|observations| observations.borrow_mut().clear());
    FORWARD_RET_ROLE_WITNESS_ACTIVE.with(|active| active.set(true));
    let restore = Restore;
    let result = f();
    let observations = FORWARD_RET_ROLE_WITNESS_OBSERVATIONS
        .with(|observations| std::mem::take(&mut *observations.borrow_mut()));
    drop(restore);
    (result, observations)
}

#[cfg(feature = "px8-ds-test-support")]
pub fn composed_return_forward_ret_authority_mutation_is_exact() -> bool {
    FORWARD_RET_AUTHORITY_MUTATION.with(Cell::get)
        == ComposedReturnForwardRetAuthorityMutation::Exact
        && FORWARD_RET_AUTHORITY_OBSERVATIONS.with(|observations| observations.borrow().is_empty())
        && FORWARD_RET_AUTHORITY_APPLICATIONS.with(Cell::get) == 0
        && FORWARD_RET_AUTHORITY_POPULATION_SOURCES.with(|sources| sources.borrow().is_empty())
}

#[cfg(feature = "px8-ds-test-support")]
pub(in crate::cranelift_backend) fn composed_return_forward_ret_authority_mutation(
) -> ComposedReturnForwardRetAuthorityMutation {
    FORWARD_RET_AUTHORITY_MUTATION.with(Cell::get)
}

#[cfg(feature = "px8-ds-test-support")]
pub(in crate::cranelift_backend) fn take_composed_return_forward_ret_population_mutation(
    target: usize,
    source: &ContinuationCallIdentity,
) -> bool {
    FORWARD_RET_AUTHORITY_POPULATION_SOURCES.with(|sources| {
        let mut sources = sources.borrow_mut();
        let index = match sources.iter().position(|candidate| candidate == source) {
            Some(index) => index,
            None => {
                let index = sources.len();
                sources.push(source.clone());
                index
            }
        };
        index == target
    })
}

#[cfg(feature = "px8-ds-test-support")]
pub(in crate::cranelift_backend) fn record_composed_return_forward_ret_authority_application() {
    FORWARD_RET_AUTHORITY_APPLICATIONS.with(|count| {
        count.set(
            count
                .get()
                .checked_add(1)
                .expect("forward Ret authority application count exhausted"),
        );
    });
}

#[cfg(feature = "px8-ds-test-support")]
fn composed_return_forward_ret_coordinate_observation(
    proof: &CheckedIhForwardRetPlanProof,
) -> ComposedReturnForwardRetCoordinateObservation {
    ComposedReturnForwardRetCoordinateObservation {
        source_call_identity: format!("{:?}", proof.source_call_identity),
        entry_invocation_origin: format!("{:?}", proof.entry_invocation_origin),
        entry_call_origin: format!("{:?}", proof.entry_call_origin),
        entry_callee_origin: format!("{:?}", proof.entry_callee_origin),
        entry_binding: format!("{:?}", proof.entry_binding),
        entry_immediate_k_locator: format!("{:?}", proof.entry_immediate_k_locator),
        invocation_origin: format!("{:?}", proof.invocation_origin),
        call_origin: format!("{:?}", proof.call_origin),
        callee_origin: format!("{:?}", proof.callee_origin),
        binding: format!("{:?}", proof.binding),
        selected_case_body_origin: format!("{:?}", proof.selected_case_body_origin),
        active_frame_origin: format!("{:?}", proof.active_frame_origin),
        ret_case_body_origin: format!("{:?}", proof.ret_case_body_origin),
        ret_input_binder: format!(
            "ConstructorChild {{ frame_origin: {:?}, field_position: {} }}",
            proof.active_frame_origin, proof.ret_input_field_position
        ),
        direction: format!("{:?}", proof.direction),
        delivery: format!("{:?}", proof.delivery),
    }
}

#[cfg(feature = "px8-ds-test-support")]
pub(in crate::cranelift_backend) fn record_composed_return_forward_ret_authority(
    proof: &CheckedIhForwardRetPlanProof,
    return_body_block: String,
) {
    FORWARD_RET_AUTHORITY_OBSERVATIONS.with(|observations| {
        observations
            .borrow_mut()
            .push(ComposedReturnForwardRetAuthorityObservation {
                coordinate: composed_return_forward_ret_coordinate_observation(proof),
                return_body_block,
            });
    });
}

#[cfg(feature = "px8-ds-test-support")]
pub(in crate::cranelift_backend) fn record_composed_return_forward_ret_role_witness(
    current_invocation_origin: StaticOriginId,
    current_call_origin: StaticOriginId,
    current_callee_origin: StaticOriginId,
    current_admission: &'static str,
    selected_source_call_identity: &ContinuationCallIdentity,
    outcome: &'static str,
    proof: Option<&CheckedIhForwardRetPlanProof>,
) {
    if !FORWARD_RET_ROLE_WITNESS_ACTIVE.with(Cell::get) {
        return;
    }
    FORWARD_RET_ROLE_WITNESS_OBSERVATIONS.with(|observations| {
        observations
            .borrow_mut()
            .push(ComposedReturnForwardRetRoleWitnessObservation {
                current_invocation_origin: format!("{current_invocation_origin:?}"),
                current_call_origin: format!("{current_call_origin:?}"),
                current_callee_origin: format!("{current_callee_origin:?}"),
                current_admission: current_admission.to_owned(),
                selected_source_call_identity: format!("{selected_source_call_identity:?}"),
                outcome: outcome.to_owned(),
                formed_coordinate: proof.map(composed_return_forward_ret_coordinate_observation),
            });
    });
}

/// Collect the (A) collapsibility discriminator's per-route determinations made
/// while `f` runs (inc2 (b) pin). Mirrors
/// [`with_composed_return_forward_ret_role_witnesses`].
#[cfg(feature = "px8-ds-test-support")]
pub fn with_composed_return_forward_edge_collapsibility_observations<T>(
    f: impl FnOnce() -> T,
) -> (T, Vec<ComposedReturnForwardEdgeCollapsibilityObservation>) {
    struct Restore;
    impl Drop for Restore {
        fn drop(&mut self) {
            FORWARD_EDGE_COLLAPSIBILITY_ACTIVE.with(|active| active.set(false));
            FORWARD_EDGE_COLLAPSIBILITY_OBSERVATIONS
                .with(|observations| observations.borrow_mut().clear());
        }
    }

    FORWARD_EDGE_COLLAPSIBILITY_OBSERVATIONS
        .with(|observations| observations.borrow_mut().clear());
    FORWARD_EDGE_COLLAPSIBILITY_ACTIVE.with(|active| active.set(true));
    let restore = Restore;
    let result = f();
    let observations = FORWARD_EDGE_COLLAPSIBILITY_OBSERVATIONS
        .with(|observations| std::mem::take(&mut *observations.borrow_mut()));
    drop(restore);
    (result, observations)
}

/// Record one route's collapsibility determination (inc2 (b) pin). No-op unless
/// [`with_composed_return_forward_edge_collapsibility_observations`] is active.
#[cfg(feature = "px8-ds-test-support")]
pub(in crate::cranelift_backend) fn record_composed_return_forward_edge_collapsibility(
    active_frame_origin: StaticOriginId,
    collapsible: bool,
    candidate_body_purities: Vec<bool>,
) {
    if !FORWARD_EDGE_COLLAPSIBILITY_ACTIVE.with(Cell::get) {
        return;
    }
    FORWARD_EDGE_COLLAPSIBILITY_OBSERVATIONS.with(|observations| {
        observations
            .borrow_mut()
            .push(ComposedReturnForwardEdgeCollapsibilityObservation {
                active_frame_origin: format!("{active_frame_origin:?}"),
                collapsible,
                candidate_body_purities,
            });
    });
}

#[cfg(feature = "px8-ds-test-support")]
pub fn with_checked_ih_generated_entry_arrival_mutation<T>(
    mutation: CheckedIhGeneratedEntryArrivalMutation,
    f: impl FnOnce() -> T,
) -> T {
    struct Restore;
    impl Drop for Restore {
        fn drop(&mut self) {
            GENERATED_ENTRY_ARRIVAL_MUTATION
                .with(|active| active.set(CheckedIhGeneratedEntryArrivalMutation::Exact));
        }
    }
    GENERATED_ENTRY_ARRIVAL_MUTATION.with(|active| active.set(mutation));
    let _restore = Restore;
    f()
}

#[cfg(feature = "px8-ds-test-support")]
pub fn checked_ih_generated_entry_arrival_mutation_is_exact() -> bool {
    checked_ih_generated_entry_arrival_mutation()
        == CheckedIhGeneratedEntryArrivalMutation::Exact
}

#[cfg(feature = "px8-ds-test-support")]
pub(in crate::cranelift_backend) fn checked_ih_generated_entry_arrival_mutation(
) -> CheckedIhGeneratedEntryArrivalMutation {
    GENERATED_ENTRY_ARRIVAL_MUTATION.with(Cell::get)
}

#[cfg(feature = "px8-ds-test-support")]
pub fn with_checked_ih_generated_entry_admission_mutation<T>(
    mutation: CheckedIhGeneratedEntryAdmissionMutation,
    f: impl FnOnce() -> T,
) -> T {
    struct Restore;
    impl Drop for Restore {
        fn drop(&mut self) {
            GENERATED_ENTRY_ADMISSION_MUTATION
                .with(|active| active.set(CheckedIhGeneratedEntryAdmissionMutation::Exact));
        }
    }
    GENERATED_ENTRY_ADMISSION_MUTATION.with(|active| active.set(mutation));
    let _restore = Restore;
    f()
}

#[cfg(feature = "px8-ds-test-support")]
pub fn checked_ih_generated_entry_admission_mutation_is_exact() -> bool {
    GENERATED_ENTRY_ADMISSION_MUTATION.with(Cell::get)
        == CheckedIhGeneratedEntryAdmissionMutation::Exact
}

#[cfg(feature = "px8-ds-test-support")]
fn checked_ih_generated_entry_admission_mutation() -> CheckedIhGeneratedEntryAdmissionMutation {
    GENERATED_ENTRY_ADMISSION_MUTATION.with(Cell::get)
}

#[cfg(feature = "px8-ds-test-support")]
pub(super) fn checked_ih_generated_entry_context_permutation_is_active() -> bool {
    GENERATED_ENTRY_CONFLUENCE_MUTATION.with(Cell::get)
        == CheckedIhGeneratedEntryConfluenceMutation::PermuteContextInterningOrder
}

#[cfg(feature = "px8-ds-test-support")]
pub fn with_checked_ih_generated_entry_observations<T>(
    f: impl FnOnce() -> T,
) -> (T, Vec<CheckedIhGeneratedEntryObservation>) {
    GENERATED_ENTRY_OBSERVATIONS.with(|observations| observations.borrow_mut().clear());
    GENERATED_ENTRY_OBSERVATION_ACTIVE.with(|active| active.set(true));
    let result = f();
    GENERATED_ENTRY_OBSERVATION_ACTIVE.with(|active| active.set(false));
    let observations = GENERATED_ENTRY_OBSERVATIONS
        .with(|observations| std::mem::take(&mut *observations.borrow_mut()));
    (result, observations)
}

#[cfg(feature = "px8-ds-test-support")]
pub fn with_checked_ih_generated_entry_admission_observations<T>(
    f: impl FnOnce() -> T,
) -> (T, Vec<CheckedIhGeneratedEntryAdmissionObservation>) {
    GENERATED_ENTRY_ADMISSION_OBSERVATIONS
        .with(|observations| observations.borrow_mut().clear());
    GENERATED_ENTRY_OBSERVATION_ACTIVE.with(|active| active.set(true));
    let result = f();
    GENERATED_ENTRY_OBSERVATION_ACTIVE.with(|active| active.set(false));
    let observations = GENERATED_ENTRY_ADMISSION_OBSERVATIONS
        .with(|observations| std::mem::take(&mut *observations.borrow_mut()));
    (result, observations)
}

#[cfg(feature = "px8-ds-test-support")]
pub(super) fn record_checked_ih_generated_entry_confluences(
    confluences: &BTreeMap<
        CheckedIhGeneratedEntryCoordinate,
        CheckedIhGeneratedEntryConfluence,
    >,
) {
    // A planted fault that lowering takes for a refusal begins again with a new plan, and
    // the proofs counted for it are those of the last one.
    FORWARD_RET_AUTHORITY_OBSERVATIONS.with(|observations| observations.borrow_mut().clear());
    FORWARD_RET_AUTHORITY_APPLICATIONS.with(|count| count.set(0));
    FORWARD_RET_AUTHORITY_POPULATION_SOURCES.with(|sources| sources.borrow_mut().clear());
    if !GENERATED_ENTRY_OBSERVATION_ACTIVE.with(Cell::get) {
        return;
    }
    GENERATED_ENTRY_OBSERVATIONS.with(|observations| {
        let mut observations = observations.borrow_mut();
        // The rows are of the last plan, as those of the admissions are.
        observations.clear();
        for (coordinate, confluence) in confluences {
            observations.push(CheckedIhGeneratedEntryObservation {
                context: coordinate.context.0,
                enclosing_specialization: coordinate.enclosing_specialization.0,
                worker_body_origin: coordinate.worker_body_origin.0,
                binding_frame_origin: coordinate.binding.frame_origin.0,
                binding_recursive_position: coordinate.binding.recursive_position,
                invocation_origin: coordinate.invocation_origin.0,
                call_origin: coordinate.call_origin.0,
                callee_origin: coordinate.callee_origin.0,
                members: confluence.members.keys().map(|member| format!("{member:?}")).collect(),
                retarget_caller: format!("{:?}", confluence.retarget_caller),
                destination_owner: format!("{:?}", confluence.projection.destination_owner),
                destination_body_origin: confluence.projection.destination_body_origin.0,
                locator_invocation_origin: confluence
                    .projection
                    .arrival
                    .immediate_k_locator
                    .invocation_origin
                    .0,
                locator_callee_origin: confluence
                    .projection
                    .arrival
                    .immediate_k_locator
                    .callee_origin
                    .0,
                locator_domain: format!(
                    "{:?}",
                    confluence
                        .projection
                        .arrival
                        .immediate_k_locator
                        .environment_domain
                ),
                locator_index: confluence
                    .projection
                    .arrival
                    .immediate_k_locator
                    .environment_index,
                fresh_result_route: format!("{:?}", confluence.projection.route),
                forward_ret_coordinates: match &confluence.projection.route {
                    CheckedIhGeneratedEntryRoute::DirectInvocationReturn { .. } => Vec::new(),
                    CheckedIhGeneratedEntryRoute::TailProducerToRet => confluence
                        .members
                        .iter()
                        .map(|(member, tail)| {
                            let tail = tail.as_ref().expect("Tail class has one plan per member");
                            ComposedReturnForwardRetCoordinateObservation {
                                source_call_identity: format!("{member:?}"),
                                entry_invocation_origin: format!("{:?}", confluence.projection.arrival.invocation_origin),
                                entry_call_origin: format!("{:?}", confluence.projection.arrival.call_origin),
                                entry_callee_origin: format!("{:?}", confluence.projection.arrival.callee_origin),
                                entry_binding: format!("{:?}", confluence.projection.arrival.binding),
                                entry_immediate_k_locator: format!("{:?}", confluence.projection.arrival.immediate_k_locator),
                                invocation_origin: format!("{:?}", tail.source.invocation_origin),
                                call_origin: format!("{:?}", tail.source.call_origin),
                                callee_origin: format!("{:?}", tail.source.callee_origin),
                                binding: format!("{:?}", tail.source.binding),
                                selected_case_body_origin: format!("{:?}", tail.selected_case_body_origin),
                                active_frame_origin: format!("{:?}", tail.active_frame_origin),
                                ret_case_body_origin: format!("{:?}", tail.ret_case_body_origin),
                                ret_input_binder: format!("{:?}", tail.ret_input_binder),
                                direction: format!("{:?}", tail.direction),
                                delivery: format!("{:?}", tail.ret_input_delivery),
                            }
                        })
                        .collect(),
                },
                installed: false,
                reached_count: 0,
                reached_exact_capsule: false,
                reached_carried_residual: false,
            });
        }
    });
}

#[cfg(feature = "px8-ds-test-support")]
pub(in crate::cranelift_backend) fn record_checked_ih_generated_entry_installed(
    access: &CheckedIhGeneratedEntryAccess,
) {
    if !GENERATED_ENTRY_OBSERVATION_ACTIVE.with(Cell::get) {
        return;
    }
    GENERATED_ENTRY_ADMISSION_OBSERVATIONS.with(|observations| {
        let mut observations = observations.borrow_mut();
        for (key, admission) in &access.admissions {
            let mut matches = observations
                .iter_mut()
                .filter(|observation| {
                    observation.context == access.context.0
                        && observation.enclosing_specialization
                            == access.enclosing_specialization.0
                        && observation.worker_body_origin == access.worker_body_origin.0
                        && observation.invocation_origin == key.invocation_origin.0
                        && observation.call_origin == key.call_origin.0
                        && observation.callee_origin == key.callee_origin.0
                        && observation.governed
                            == matches!(
                                admission,
                                CheckedIhGeneratedEntryAdmission::Governed(_)
                            )
                })
                .collect::<Vec<_>>();
            if matches.len() != 1 {
                panic!("one total admission key must match one planner population row");
            }
            let observation = matches.pop().expect("length checked above");
            observation.installed = true;
            observation.installation_count = observation
                .installation_count
                .checked_add(1)
                .expect("admission installation count exhausted");
            observation.raw_arrival_count = 0;
            observation.admission_outcome_count = 0;
            observation.governed_validation_count = 0;
            observation.ordinary_continuation_count = 0;
        }
    });
    GENERATED_ENTRY_OBSERVATIONS.with(|observations| {
        let mut observations = observations.borrow_mut();
        for (key, admission) in &access.admissions {
            let CheckedIhGeneratedEntryAdmission::Governed(projection) = admission else {
                continue;
            };
            let mut matches = observations
                .iter_mut()
                .filter(|observation| {
                    observation.context == access.context.0
                        && observation.enclosing_specialization == access.enclosing_specialization.0
                        && observation.worker_body_origin == access.worker_body_origin.0
                        && observation.binding_frame_origin == projection.binding().frame_origin.0
                        && observation.binding_recursive_position
                            == projection.binding().recursive_position
                        && observation.invocation_origin == key.invocation_origin.0
                        && observation.call_origin == key.call_origin.0
                        && observation.callee_origin == key.callee_origin.0
                })
                .collect::<Vec<_>>();
            if matches.len() != 1 {
                panic!("one sanitized generated-entry key must match one certificate observation");
            }
            let observation = matches.pop().expect("length checked above");
            if observation.destination_body_origin != projection.destination_body_origin.0 {
                panic!("installed generated-entry projection changed its destination body");
            }
            observation.installed = true;
            observation.reached_count = 0;
        }
    });
}

#[cfg(feature = "px8-ds-test-support")]
pub(in crate::cranelift_backend) fn record_checked_ih_generated_entry_reached(
    access: &CheckedIhGeneratedEntryAccess,
    binding: CheckedIhBinding,
    invocation_origin: StaticOriginId,
    call_origin: StaticOriginId,
    callee_origin: StaticOriginId,
    projection: &CheckedIhGeneratedEntryProjection,
) {
    if !GENERATED_ENTRY_OBSERVATION_ACTIVE.with(Cell::get) {
        return;
    }
    GENERATED_ENTRY_OBSERVATIONS.with(|observations| {
        let mut observations = observations.borrow_mut();
        let mut matches = observations
            .iter_mut()
            .filter(|observation| {
                observation.context == access.context.0
                    && observation.enclosing_specialization == access.enclosing_specialization.0
                    && observation.worker_body_origin == access.worker_body_origin.0
                    && observation.binding_frame_origin == binding.frame_origin.0
                    && observation.binding_recursive_position == binding.recursive_position
                    && observation.invocation_origin == invocation_origin.0
                    && observation.call_origin == call_origin.0
                    && observation.callee_origin == callee_origin.0
            })
            .collect::<Vec<_>>();
        if matches.len() != 1 {
            panic!("one reached generated-entry key must match one certificate observation");
        }
        let observation = matches.pop().expect("length checked above");
        if observation.destination_body_origin != projection.destination_body_origin.0 {
            panic!("reached generated-entry projection changed its destination body");
        }
        observation.reached_count = observation
            .reached_count
            .checked_add(1)
            .expect("generated-entry validation count exhausted");
        observation.reached_exact_capsule = true;
        observation.reached_carried_residual = true;
    });
}

#[cfg(feature = "px8-ds-test-support")]
fn with_checked_ih_generated_entry_admission_observation(
    access: &CheckedIhGeneratedEntryAccess,
    key: CheckedIhGeneratedEntryCallCoordinate,
    governed: Option<bool>,
    f: impl FnOnce(&mut CheckedIhGeneratedEntryAdmissionObservation),
) {
    if !GENERATED_ENTRY_OBSERVATION_ACTIVE.with(Cell::get) {
        return;
    }
    GENERATED_ENTRY_ADMISSION_OBSERVATIONS.with(|observations| {
        let mut observations = observations.borrow_mut();
        let mut matches = observations
            .iter_mut()
            .filter(|observation| {
                observation.context == access.context.0
                    && observation.enclosing_specialization
                        == access.enclosing_specialization.0
                    && observation.worker_body_origin == access.worker_body_origin.0
                    && observation.invocation_origin == key.invocation_origin.0
                    && observation.call_origin == key.call_origin.0
                    && observation.callee_origin == key.callee_origin.0
                    && governed.map_or(true, |governed| observation.governed == governed)
            })
            .collect::<Vec<_>>();
        if matches.len() != 1 {
            panic!("one arrival operation must match one closed admission row");
        }
        f(matches.pop().expect("length checked above"));
    });
}

#[cfg(feature = "px8-ds-test-support")]
pub(in crate::cranelift_backend) fn record_checked_ih_generated_entry_raw_arrival(
    access: &CheckedIhGeneratedEntryAccess,
    invocation_origin: StaticOriginId,
    call_origin: StaticOriginId,
    callee_origin: StaticOriginId,
) {
    let key = CheckedIhGeneratedEntryCallCoordinate {
        invocation_origin,
        call_origin,
        callee_origin,
    };
    with_checked_ih_generated_entry_admission_observation(access, key, None, |observation| {
        observation.raw_arrival_count = observation
            .raw_arrival_count
            .checked_add(1)
            .expect("raw generated-entry arrival count exhausted");
    });
}

#[cfg(feature = "px8-ds-test-support")]
fn record_checked_ih_generated_entry_admission_outcome(
    access: &CheckedIhGeneratedEntryAccess,
    key: CheckedIhGeneratedEntryCallCoordinate,
    governed: bool,
) {
    with_checked_ih_generated_entry_admission_observation(access, key, Some(governed), |observation| {
        observation.admission_outcome_count = observation
            .admission_outcome_count
            .checked_add(1)
            .expect("generated-entry admission outcome count exhausted");
    });
}

#[cfg(feature = "px8-ds-test-support")]
pub(in crate::cranelift_backend) fn record_checked_ih_generated_entry_governed_validation(
    access: &CheckedIhGeneratedEntryAccess,
    invocation_origin: StaticOriginId,
    call_origin: StaticOriginId,
    callee_origin: StaticOriginId,
) {
    with_checked_ih_generated_entry_admission_observation(
        access,
        CheckedIhGeneratedEntryCallCoordinate {
            invocation_origin,
            call_origin,
            callee_origin,
        },
        Some(true),
        |observation| {
            observation.governed_validation_count = observation
                .governed_validation_count
                .checked_add(1)
                .expect("governed generated-entry validation count exhausted");
        },
    );
}

/// The forward edge's SEALED downstream-observation obligation (Architect HS3
/// structural closure, evt_18x2n8yta31xz / evt_16b5brxhg4stm). The read
/// `Ret{Match}` closeout's `Complete(RecursiveBackedge)` turns a non-empty,
/// observation-bearing continuation into a tail; base recorded these
/// current-call-seam observations for the elided continuation's governed
/// generated-entry `E` by CONTINUING past it (every-Tail-form-and-continue).
/// The forward edge assumes `E`'s COMPLETE seam-observation obligation: this
/// enum is the closed set, and [`discharge_forward_edge_sealed_observations`]
/// discharges every member by a TOTAL match with NO catch-all. A new member
/// without a discharge arm is a non-exhaustive compile error, so a future
/// displaced counter (HS4) is a build failure AT THE EDGE, not a hard-stop.
/// Do NOT add a wildcard arm and do NOT maintain a member roster by hand -- the
/// `first`/`next` walk is the enumeration.
///
/// All members are (a)-HOIST keyed on `E`'s GOVERNED coordinate (measurement
/// evt_ptge7pk5r4qg: each is a seam-arrival event with no flowing-state function
/// to reconstruct and no convergence point on the call_tail path). The edge is
/// `E`'s genuine new reach point (the closeout resolves `E`'s sink and jumps
/// `E`'s `return_body`), so this records REAL reaches/arrivals at their new site.
/// Test-support observation only (`px8-ds-test-support`): zero production/TCB.
#[cfg(feature = "px8-ds-test-support")]
#[derive(Clone, Copy)]
enum ForwardEdgeSealedObservation {
    CertificateReach,
    RawArrival,
    AdmissionOutcome,
    GovernedValidation,
}

#[cfg(feature = "px8-ds-test-support")]
impl ForwardEdgeSealedObservation {
    /// The first sealed member; `first`/`next` enumerate the set with no
    /// hand-maintained roster. Both are total matches with no catch-all, so a new
    /// member reds the build until it joins the walk AND gets a discharge arm.
    fn first() -> Self {
        Self::CertificateReach
    }

    fn next(self) -> Option<Self> {
        match self {
            Self::CertificateReach => Some(Self::RawArrival),
            Self::RawArrival => Some(Self::AdmissionOutcome),
            Self::AdmissionOutcome => Some(Self::GovernedValidation),
            Self::GovernedValidation => None,
        }
    }
}

/// Discharge the forward edge's complete sealed observation obligation for the
/// governed certificate `E` it reaches, keyed on `E`'s governed coordinate. Each
/// member is recorded EXACTLY ONCE: under the short-circuit the seam recorders
/// (4162/4265/...) never fire for `E`, so the edge is the sole recorder
/// (measurement evt_ptge7pk5r4qg). See [`ForwardEdgeSealedObservation`] for the
/// structural-completeness contract.
#[cfg(feature = "px8-ds-test-support")]
pub(in crate::cranelift_backend) fn discharge_forward_edge_sealed_observations(
    access: &CheckedIhGeneratedEntryAccess,
    binding: CheckedIhBinding,
    invocation_origin: StaticOriginId,
    call_origin: StaticOriginId,
    callee_origin: StaticOriginId,
    projection: &CheckedIhGeneratedEntryProjection,
) {
    let key = CheckedIhGeneratedEntryCallCoordinate {
        invocation_origin,
        call_origin,
        callee_origin,
    };
    let mut member = Some(ForwardEdgeSealedObservation::first());
    while let Some(obligation) = member {
        // TOTAL match, NO catch-all: a new sealed member is a compile error here
        // until it is given a discharge -- the structural closure over the
        // shared predicate (HS4 = build failure, not a 4th hard-stop).
        match obligation {
            ForwardEdgeSealedObservation::CertificateReach => {
                record_checked_ih_generated_entry_reached(
                    access,
                    binding,
                    invocation_origin,
                    call_origin,
                    callee_origin,
                    projection,
                );
            }
            ForwardEdgeSealedObservation::RawArrival => {
                record_checked_ih_generated_entry_raw_arrival(
                    access,
                    invocation_origin,
                    call_origin,
                    callee_origin,
                );
            }
            ForwardEdgeSealedObservation::AdmissionOutcome => {
                record_checked_ih_generated_entry_admission_outcome(access, key, true);
            }
            ForwardEdgeSealedObservation::GovernedValidation => {
                record_checked_ih_generated_entry_governed_validation(
                    access,
                    invocation_origin,
                    call_origin,
                    callee_origin,
                );
            }
        }
        member = obligation.next();
    }
}

#[cfg(feature = "px8-ds-test-support")]
pub(in crate::cranelift_backend) fn record_checked_ih_generated_entry_ordinary_continuation(
    access: &CheckedIhGeneratedEntryAccess,
    invocation_origin: StaticOriginId,
    call_origin: StaticOriginId,
    callee_origin: StaticOriginId,
    governed: bool,
) {
    with_checked_ih_generated_entry_admission_observation(
        access,
        CheckedIhGeneratedEntryCallCoordinate {
            invocation_origin,
            call_origin,
            callee_origin,
        },
        Some(governed),
        |observation| {
            observation.ordinary_continuation_count = observation
                .ordinary_continuation_count
                .checked_add(1)
                .expect("ordinary generated-entry continuation count exhausted");
        },
    );
}

/// Run one compile observation window. The predecessor remains behaviorally
/// inert; this only exposes planner records to governed cross-crate controls.
#[cfg(feature = "px8-ds-test-support")]
pub fn with_checked_ih_continuation_inheritance_observations<T>(
    f: impl FnOnce() -> T,
) -> (T, Vec<CheckedIhContinuationInheritanceObservation>) {
    CONTINUATION_INHERITANCE_OBSERVATIONS.with(|observations| observations.borrow_mut().clear());
    CONTINUATION_INHERITANCE_DESCRIPTOR_ONLY_EXCLUSIONS.with(|count| count.set(0));
    CONTINUATION_INHERITANCE_OBSERVATION_ACTIVE.with(|active| active.set(true));
    let result = f();
    CONTINUATION_INHERITANCE_OBSERVATION_ACTIVE.with(|active| active.set(false));
    let observations = CONTINUATION_INHERITANCE_OBSERVATIONS
        .with(|observations| std::mem::take(&mut *observations.borrow_mut()));
    (result, observations)
}

#[cfg(feature = "px8-ds-test-support")]
pub(super) fn record_checked_ih_continuation_inheritances(
    plan: &StaticTransitionPlan<'_>,
    inheritances: &[CheckedIhContinuationInheritance],
) {
    if !CONTINUATION_INHERITANCE_OBSERVATION_ACTIVE.with(Cell::get) {
        return;
    }
    let mut ordinary_non_governed = BTreeSet::new();
    let calls = plan
        .continuation_calls()
        .expect("validated plan exposes continuation calls");
    let binder_resolutions = build_checked_binder_provenance(plan)
        .expect("validated plan exposes its forward binder resolutions");
    for inheritance in inheritances {
        let final_step = inheritance
            .capability
            .self_resumption_steps
            .last()
            .expect("validated continuation inheritance has a final step");
        for call in &calls {
            if call.emission_owner() != inheritance.capability.destination_owner
                || (call.continuation_origin() == final_step.callee_binding.frame_origin
                    && call.recursive_position() == final_step.callee_binding.recursive_position)
            {
                continue;
            }
            let excluded = plan
                .checked_ih_continuation_inheritance_for_invocation(
                    &inheritance.transport.source_call_identity,
                    inheritance.capability.destination_owner,
                    None,
                    call.continuation_origin(),
                    call.recursive_position(),
                )
                .expect("validated exclusion accessor query");
            if excluded.is_none() {
                ordinary_non_governed.insert((
                    format!("{:?}", inheritance.transport.source_call_identity),
                    call.continuation_origin(),
                    call.recursive_position(),
                ));
            }
        }
    }
    let ordinary_non_governed_exclusion_count = ordinary_non_governed.len();
    let descriptor_only_exclusion_count =
        CONTINUATION_INHERITANCE_DESCRIPTOR_ONLY_EXCLUSIONS.with(Cell::get);
    CONTINUATION_INHERITANCE_OBSERVATIONS.with(|observations| {
        let mut observations = observations.borrow_mut();
        for inheritance in inheritances {
            let destination_specialization = match inheritance.capability.destination_owner {
                ContinuationEmissionOwner::Specialization(id) => id.0,
                ContinuationEmissionOwner::Predeclared(_)
                | ContinuationEmissionOwner::Fusion(_)
                | ContinuationEmissionOwner::ClosureArgument(_) => continue,
            };
            let source_result_origin = inheritance.transport.source_result_origin.0;
            let destination = &inheritance.fresh_result_destination;
            let final_step = inheritance
                .capability
                .self_resumption_steps
                .last()
                .expect("validated continuation inheritance has a final step");
            let final_locator = inheritance
                .capability
                .immediate_k_locator()
                .expect("validated continuation inheritance has exactly one final K locator");
            let immediate_k_lineage_environment_indices = inheritance
                .capability
                .self_resumption_steps
                .iter()
                .map(|step| {
                    let [locator] = step.immediate_k_locators.as_slice() else {
                        panic!("validated continuation inheritance step has exactly one K locator");
                    };
                    locator.environment_index
                })
                .collect();
            let first_capture = destination
                .captures
                .first()
                .expect("validated fresh-result destination has at least one capture");
            let mut destination_origins = vec![
                destination.active_frame_origin.0,
                destination.ret_case_body_origin.0,
            ];
            for capture in &destination.captures {
                destination_origins.extend([
                    capture.closure_origin.0,
                    capture.closure_body_origin.0,
                    capture.capture_occurrence.0,
                ]);
                destination_origins
                    .extend(capture.body_capture_reads.iter().map(|origin| origin.0));
            }
            observations.push(CheckedIhContinuationInheritanceObservation {
                source_specialization: inheritance.transport.source_specialization.0,
                source_call_identity: format!("{:?}", inheritance.transport.source_call_identity),
                source_result_origin,
                destination_specialization,
                destination_body_origin: inheritance.capability.destination_body_origin.0,
                active_frame_lineage: inheritance
                    .capability
                    .self_resumption_steps
                    .iter()
                    .map(|step| step.active_frame_origin.0)
                    .collect(),
                destination_construct_origin: final_step.construct_origin.0,
                recursive_child_origin: final_step.recursive_child_origin.0,
                selected_case_body_origin: final_step.selected_case_body_origin.0,
                active_frame_origin: final_step.callee_binding.frame_origin.0,
                recursive_position: final_step.callee_binding.recursive_position,
                invocation_origin: final_step.invocation_origin.0,
                call_origin: final_step.call_origin.0,
                callee_origin: final_step.callee_origin.0,
                immediate_k_locator_count: final_step.immediate_k_locators.len(),
                immediate_k_locator_invocation_origin: final_locator.invocation_origin.0,
                immediate_k_locator_callee_origin: final_locator.callee_origin.0,
                immediate_k_locator_domain: format!("{:?}", final_locator.environment_domain),
                immediate_k_environment_index: final_locator.environment_index,
                immediate_k_preceding_environment_provenance: binder_resolutions
                    .get(&final_step.callee_origin)
                    .and_then(|resolution| resolution.preceding_environment_provenance)
                    .map(|provenance| format!("{provenance:?}")),
                immediate_k_lineage_environment_indices,
                ret_case_body_origin: destination.ret_case_body_origin.0,
                closure_origin: first_capture.closure_origin.0,
                capture_ordinal: first_capture.capture_ordinal,
                capture_occurrence: first_capture.capture_occurrence.0,
                closure_body_origin: first_capture.closure_body_origin.0,
                body_capture_reads: first_capture
                    .body_capture_reads
                    .iter()
                    .map(|origin| origin.0)
                    .collect(),
                closure_parameter_count: first_capture.closure_parameter_count as usize,
                fresh_result_capture_count: destination.captures.len(),
                fresh_result_captures: destination
                    .captures
                    .iter()
                    .map(|capture| (capture.closure_origin.0, capture.capture_ordinal))
                    .collect(),
                fresh_result_constructor_child: format!("{:?}", destination.constructor_child),
                fresh_destination_mentions_source_result: destination_origins
                    .contains(&source_result_origin),
                ordinary_non_governed_exclusion_count,
                descriptor_only_exclusion_count,
            });
        }
    });
}

/// Compile-preserving mutations for the continuation-inheritance validator.
#[cfg(feature = "px8-ds-test-support")]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CheckedIhContinuationInheritanceMutation {
    Exact,
    RemoveInheritedCapability,
    DuplicateInheritedCapability,
    SwapInheritedEndpoints,
    BreakSelfResumptionStep,
    RemoveImmediateKLocator,
    DuplicateImmediateKLocator,
    SubstituteWrongKLocatorDomain,
    SubstituteWrongKLocatorConsumer,
    SubstituteWrongKLocatorIndex,
    SubstituteSourceRecursiveSlotLocator,
    SubstituteFinalRecursorResidualLocator,
    /// Clone a real validated plan, insert a `Let` binder on its governed
    /// occurrence path, and rerun the unchanged forward derivation/validator.
    InsertInterveningBinder,
    ReclassifyRetChildAsIh,
    SubstituteDescriptorOnlyAuthority,
    SubstituteEarlierResult,
    /// Perturb a non-first capture member's environment-only field, which
    /// disjointness does not read.
    SubstituteLaterCaptureParameterCount,
    SwapReadWriteEndpoints,
    /// Test-only inertness baseline: omit this otherwise validated planner-only
    /// projection so emitted artifacts can be compared byte-for-byte.
    SuppressForInertness,
}

#[cfg(feature = "px8-ds-test-support")]
thread_local! {
    static CONTINUATION_INHERITANCE_MUTATION:
        Cell<CheckedIhContinuationInheritanceMutation> =
            const { Cell::new(CheckedIhContinuationInheritanceMutation::Exact) };
    static CAPTURED_CONTINUATION_INHERITANCE_ENDPOINT:
        RefCell<Option<ContinuationCallIdentity>> = const { RefCell::new(None) };
}

/// Scope one validator mutation and restore exact production behavior even if
/// the compile under test unwinds.
#[cfg(feature = "px8-ds-test-support")]
pub fn with_checked_ih_continuation_inheritance_mutation<T>(
    mutation: CheckedIhContinuationInheritanceMutation,
    f: impl FnOnce() -> T,
) -> T {
    struct Restore;
    impl Drop for Restore {
        fn drop(&mut self) {
            CONTINUATION_INHERITANCE_MUTATION
                .with(|active| active.set(CheckedIhContinuationInheritanceMutation::Exact));
            CAPTURED_CONTINUATION_INHERITANCE_ENDPOINT
                .with(|endpoint| endpoint.borrow_mut().take());
        }
    }
    CONTINUATION_INHERITANCE_MUTATION.with(|active| active.set(mutation));
    CAPTURED_CONTINUATION_INHERITANCE_ENDPOINT.with(|endpoint| endpoint.borrow_mut().take());
    let _restore = Restore;
    f()
}

#[cfg(feature = "px8-ds-test-support")]
pub fn checked_ih_continuation_inheritance_mutation_is_exact() -> bool {
    CONTINUATION_INHERITANCE_MUTATION.with(Cell::get)
        == CheckedIhContinuationInheritanceMutation::Exact
        && CAPTURED_CONTINUATION_INHERITANCE_ENDPOINT.with(|endpoint| endpoint.borrow().is_none())
}

#[cfg(feature = "px8-ds-test-support")]
pub(super) fn checked_ih_intervening_binder_population_control_is_active() -> bool {
    CONTINUATION_INHERITANCE_MUTATION.with(Cell::get)
        == CheckedIhContinuationInheritanceMutation::InsertInterveningBinder
}

#[cfg(feature = "px8-ds-test-support")]
fn replace_scratch_occurrence_expr<'src>(
    plan: &mut StaticTransitionPlan<'src>,
    origin: StaticOriginId,
    replacement: RuntimeExpr,
) -> Result<(), CraneliftBackendError> {
    let occurrence = plan
        .source_occurrences
        .get_mut(origin.0 as usize)
        .and_then(Option::as_mut)
        .ok_or_else(|| planner_error("intervening-binder control names no source occurrence"))?;
    if occurrence.static_origin != origin {
        return Err(planner_error(
            "intervening-binder control occurrence disagrees with its table position",
        ));
    }
    occurrence.expr = Box::leak(Box::new(replacement));
    Ok(())
}

/// Clone one validated real plan, insert a `Let` binder into the occurrence
/// population on its exact deepest governed path, capture-shift that exact
/// callee `Var`, then run the unchanged production inheritance derivation and
/// validator. The scratch plan never reaches lowering.
#[cfg(feature = "px8-ds-test-support")]
pub(super) fn run_checked_ih_intervening_binder_population_control(
    plan: &StaticTransitionPlan<'_>,
) -> Result<(), CraneliftBackendError> {
    if !checked_ih_intervening_binder_population_control_is_active() {
        return Ok(());
    }

    let mut candidates = Vec::new();
    for inheritance in &plan.checked_ih_continuation_inheritances {
        let Some(final_step) = inheritance.capability.self_resumption_steps.last() else {
            continue;
        };
        let [locator] = final_step.immediate_k_locators.as_slice() else {
            continue;
        };
        candidates.push((
            inheritance.capability.self_resumption_steps.len(),
            inheritance.transport.source_call_identity.clone(),
            inheritance.capability.destination_owner,
            inheritance.capability.destination_body_origin,
            final_step.callee_binding,
            final_step.selected_case_body_origin,
            final_step.callee_origin,
            locator.environment_index,
        ));
    }
    let Some(max_depth) = candidates.iter().map(|candidate| candidate.0).max() else {
        return Err(planner_error(
            "the intervening-binder control found no governed K arrival",
        ));
    };
    let deepest = candidates
        .into_iter()
        .filter(|candidate| candidate.0 == max_depth)
        .collect::<Vec<_>>();

    for (
        _,
        source_call_identity,
        destination_owner,
        destination_body_origin,
        callee_binding,
        insertion_origin,
        callee_origin,
        locator_index,
    ) in deepest
    {
        let mut scratch = plan.clone();
        let body_origin = scratch.semantic.child_origin(insertion_origin, 0)?;
        let value_origin = scratch
            .source_occurrences
            .iter()
            .flatten()
            .find_map(|occurrence| {
                matches!(occurrence.expr, RuntimeExpr::Value(_))
                    .then_some(occurrence.static_origin)
            })
            .ok_or_else(|| planner_error("the binder-bearing plan fixture has no closed value"))?;
        let value_expr = scratch.planned_occurrence_expr(value_origin)?.clone();
        let body_expr = scratch.planned_occurrence_expr(body_origin)?.clone();
        replace_scratch_occurrence_expr(
            &mut scratch,
            insertion_origin,
            RuntimeExpr::Let {
                value: Box::new(value_expr),
                body: Box::new(body_expr),
            },
        )?;

        let child_start = u32::try_from(scratch.semantic.child_origins.len())
            .map_err(|_| planner_capacity_error("intervening-binder child range exhausted"))?;
        scratch.semantic.child_origins.push(value_origin);
        scratch.semantic.child_origins.push(body_origin);
        let record = scratch
            .semantic
            .records
            .iter_mut()
            .find(|record| record.origin == insertion_origin)
            .ok_or_else(|| planner_error("the binder insertion origin has no semantic record"))?;
        record.child_origins = super::semantic_ir::DenseRange {
            start: child_start,
            len: 2,
        };

        let mut callee_expr = scratch.planned_occurrence_expr(callee_origin)?.clone();
        let RuntimeExpr::Var(index) = &mut callee_expr else {
            return Err(planner_error(
                "the governed self-resumption callee is not the exact Var resolved by the binder walk",
            ));
        };
        if *index != locator_index {
            return Err(planner_error(
                "the governed self-resumption callee Var disagrees with its immediate K locator",
            ));
        }
        *index = index
            .checked_add(1)
            .ok_or_else(|| planner_capacity_error("capture-shifted callee index exhausted"))?;
        replace_scratch_occurrence_expr(&mut scratch, callee_origin, callee_expr)?;

        let mutated = build_checked_ih_continuation_inheritances(&scratch)?;
        scratch.checked_ih_continuation_inheritances = mutated;
        validate_checked_ih_continuation_inheritances(
            &scratch,
            &scratch.checked_ih_continuation_inheritances,
        )?;
        let targets = scratch
            .checked_ih_continuation_inheritances
            .iter()
            .enumerate()
            .filter_map(|(index, inheritance)| {
                let final_step = inheritance.capability.self_resumption_steps.last()?;
                (&inheritance.transport.source_call_identity == &source_call_identity
                    && inheritance.capability.destination_owner == destination_owner
                    && inheritance.capability.destination_body_origin == destination_body_origin
                    && final_step.callee_binding == callee_binding)
                    .then_some(index)
            })
            .collect::<Vec<_>>();
        let [target] = targets.as_slice() else {
            return Err(planner_error(
                "the binder-bearing plan fixture does not retain one exact governed identity",
            ));
        };
        record_checked_ih_continuation_inheritances(
            &scratch,
            std::slice::from_ref(&scratch.checked_ih_continuation_inheritances[*target]),
        );
    }
    Ok(())
}

#[cfg(feature = "px8-ds-test-support")]
pub(super) fn apply_checked_ih_continuation_inheritance_mutation(
    inheritances: &mut Vec<CheckedIhContinuationInheritance>,
) {
    use CheckedIhContinuationInheritanceMutation as Mutation;
    match CONTINUATION_INHERITANCE_MUTATION.with(Cell::get) {
        Mutation::Exact | Mutation::InsertInterveningBinder => {}
        Mutation::RemoveInheritedCapability => {
            inheritances.pop();
        }
        Mutation::DuplicateInheritedCapability => {
            if let Some(inheritance) = inheritances.last().cloned() {
                inheritances.push(inheritance);
            }
        }
        Mutation::SwapInheritedEndpoints => {
            if inheritances.len() >= 2 {
                let split = inheritances.len() - 1;
                let (left, right) = inheritances.split_at_mut(split);
                std::mem::swap(
                    &mut left[split - 1].transport.source_call_identity,
                    &mut right[0].transport.source_call_identity,
                );
            }
        }
        Mutation::BreakSelfResumptionStep => {
            if let Some(inheritance) = inheritances
                .iter_mut()
                .rev()
                .find(|inheritance| inheritance.capability.self_resumption_steps.len() >= 2)
            {
                let first = inheritance.capability.self_resumption_steps[0].recursive_child_origin;
                inheritance.capability.self_resumption_steps[1].recursive_child_origin = first;
            }
        }
        Mutation::RemoveImmediateKLocator => {
            if let Some(step) = inheritances
                .last_mut()
                .and_then(|inheritance| inheritance.capability.self_resumption_steps.last_mut())
            {
                step.immediate_k_locators.clear();
            }
        }
        Mutation::DuplicateImmediateKLocator => {
            if let Some(step) = inheritances
                .last_mut()
                .and_then(|inheritance| inheritance.capability.self_resumption_steps.last_mut())
            {
                if let Some(locator) = step.immediate_k_locators.last().cloned() {
                    step.immediate_k_locators.push(locator);
                }
            }
        }
        Mutation::SubstituteWrongKLocatorDomain => {
            if let Some(locator) = inheritances
                .last_mut()
                .and_then(|inheritance| inheritance.capability.self_resumption_steps.last_mut())
                .and_then(|step| step.immediate_k_locators.last_mut())
            {
                locator.environment_domain =
                    CheckedIhKAvailabilityDomain::ForeignRuntimeEnvironment;
            }
        }
        Mutation::SubstituteWrongKLocatorConsumer => {
            if let Some(step) = inheritances
                .last_mut()
                .and_then(|inheritance| inheritance.capability.self_resumption_steps.last_mut())
            {
                if let Some(locator) = step.immediate_k_locators.last_mut() {
                    locator.invocation_origin = step.call_origin;
                    locator.callee_origin = step.call_origin;
                }
            }
        }
        Mutation::SubstituteWrongKLocatorIndex => {
            if let Some(locator) = inheritances
                .last_mut()
                .and_then(|inheritance| inheritance.capability.self_resumption_steps.last_mut())
                .and_then(|step| step.immediate_k_locators.last_mut())
            {
                locator.environment_index = locator.environment_index.wrapping_add(1);
            }
        }
        Mutation::SubstituteSourceRecursiveSlotLocator => {
            if let Some(inheritance) = inheritances.last_mut() {
                let source_slot = inheritance.transport.source_recursive_position;
                if let Some(locator) = inheritance
                    .capability
                    .self_resumption_steps
                    .last_mut()
                    .and_then(|step| step.immediate_k_locators.last_mut())
                {
                    locator.environment_domain = CheckedIhKAvailabilityDomain::SourceRecursiveSlot;
                    locator.environment_index = source_slot;
                }
            }
        }
        Mutation::SubstituteFinalRecursorResidualLocator => {
            if let Some(locator) = inheritances
                .last_mut()
                .and_then(|inheritance| inheritance.capability.self_resumption_steps.last_mut())
                .and_then(|step| step.immediate_k_locators.last_mut())
            {
                locator.environment_domain = CheckedIhKAvailabilityDomain::FinalRecursorResidual;
                locator.environment_index = 0;
            }
        }
        Mutation::ReclassifyRetChildAsIh => {
            if let Some(inheritance) = inheritances.last_mut() {
                let binding = inheritance
                    .capability
                    .self_resumption_steps
                    .last()
                    .expect("mutation requires one inherited step")
                    .callee_binding;
                inheritance.fresh_result_destination.constructor_child =
                    CheckedBinderProvenance::InductionHypothesis(binding);
            }
        }
        Mutation::SubstituteDescriptorOnlyAuthority => {
            if let Some(inheritance) = inheritances.last_mut() {
                inheritance.fresh_result_destination.constructor_child =
                    CheckedBinderProvenance::Ordinary;
            }
        }
        Mutation::SubstituteEarlierResult => {
            let index = inheritances
                .iter()
                .rposition(|inheritance| inheritance.fresh_result_destination.captures.len() > 1)
                .or_else(|| inheritances.len().checked_sub(1));
            if let Some(inheritance) = index.map(|index| &mut inheritances[index]) {
                let source_result_origin = inheritance.transport.source_result_origin;
                if let Some(capture) = inheritance.fresh_result_destination.captures.last_mut() {
                    capture.capture_occurrence = source_result_origin;
                }
            }
        }
        Mutation::SubstituteLaterCaptureParameterCount => {
            let index = inheritances
                .iter()
                .rposition(|inheritance| inheritance.fresh_result_destination.captures.len() > 1)
                .or_else(|| inheritances.len().checked_sub(1));
            if let Some(inheritance) = index.map(|index| &mut inheritances[index]) {
                if let Some(capture) = inheritance.fresh_result_destination.captures.last_mut() {
                    capture.closure_parameter_count = capture.closure_parameter_count.wrapping_add(1);
                }
            }
        }
        Mutation::SwapReadWriteEndpoints => {
            if let Some(inheritance) = inheritances.last_mut() {
                CAPTURED_CONTINUATION_INHERITANCE_ENDPOINT.with(|captured| {
                    let mut captured = captured.borrow_mut();
                    if let Some(read_endpoint) = captured.as_ref() {
                        inheritance.transport.source_call_identity = read_endpoint.clone();
                    } else {
                        *captured = Some(inheritance.transport.source_call_identity.clone());
                    }
                });
            }
        }
        Mutation::SuppressForInertness => inheritances.clear(),
    }
}

/// The allocation lane the ruled lifetime meet selects for one aggregate.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(in crate::cranelift_backend) enum PlannedAggregateAllocation {
    /// Every child's possible-owner set excludes the invocation arena.
    PersistentGround,
    /// At least one child has an invocation-owned alternative, so the
    /// aggregate's own lifetime is the invocation.
    InvocationAggregate,
}
/// One child of an aggregate producer, with the exact facts the meet is taken
/// over.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(in crate::cranelift_backend) struct PlannedAggregateChild {
    pub(in crate::cranelift_backend) position: u32,
    /// The child's own source occurrence.
    ///
    /// `None` for a child of a compiler-synthesized aggregate, which has no
    /// occurrence in the program. Recorded as an absence rather than filled
    /// with the parent's origin -- the aliasing that made a synthesized
    /// subtree indistinguishable from the expression it was emitted under.
    pub(in crate::cranelift_backend) origin: Option<StaticOriginId>,
    /// **`RT-DECL-CLOSURE-PORT` `D7` — the ordered field identity a RECORD
    /// producer plans at this position.**
    ///
    /// ⭐ Issued here, at the producer, and read nowhere else. A record's field
    /// names are a producer fact in exactly the way its ownership record is, so
    /// they travel with the template rather than being re-resolved at whatever
    /// coordinate the record is finally transferred at.
    ///
    /// ⛔ `None` for a constructor child and for a synthesized child — an
    /// absence, never a name to fall back on. A consumer comparing a record's
    /// carried identity against `None` must refuse rather than skip: two
    /// absences agreeing is the shape that let a grafted schema pass.
    pub(in crate::cranelift_backend) field_identity: Option<FieldIdentity>,
    pub(in crate::cranelift_backend) lifetime: PlannedReferentLifetime,
    /// The **possible** referent owners of this child, never a determination.
    ///
    /// ⚠ Read the emptiness rule before the membership rule: a child whose set
    /// is empty is not a child that owns nothing, it is a child whose
    /// representation the planner could not derive, and the builder refuses it
    /// rather than letting an empty set satisfy "contains no invocation owner"
    /// vacuously.
    pub(in crate::cranelift_backend) owners: Vec<BoundaryReferentOwner>,
}
/// **`RT-DECL-CLOSURE-PORT` `D7` — one exact ownership record per aggregate
/// producer occurrence.**
///
/// ⭐ **The lifetime of an aggregate is a MEET over its children, and no
/// per-value shape can compute it.** `Construct` and `Record` are persistable
/// shapes, so the value-shape disposition reaches for a persistent lane for
/// every one of them. That is right exactly when every child outlives the
/// parent, and it is the dangling edge otherwise — which is why the tag may not
/// be chosen at the allocation site from the value in hand.
///
/// ⛔ The consumer reads `allocation` and nothing else. It may not re-derive the
/// meet, inspect a runtime tag, or search lifetimes in lowering.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(in crate::cranelift_backend) struct PlannedAggregateOwnership {
    /// The opaque identity lowering carries on the template and hands back at
    /// emission. Dense, and equal to this record's index in the population.
    pub(in crate::cranelift_backend) id: AggregateOccurrenceId,
    /// Which producer this record is about, and the population's sort key.
    pub(in crate::cranelift_backend) producer: AggregateOccurrenceProducer,
    /// The function unit that emits a source producer.
    ///
    /// `None` for a synthesized role, which has no source occurrence and
    /// therefore no function owner. Spelled as an absence rather than a
    /// borrowed owner so nothing can read a synthesized record as if it were
    /// owned by whichever unit happened to emit it.
    pub(in crate::cranelift_backend) owner: Option<PredeclaredFunctionId>,
    pub(in crate::cranelift_backend) shape: PlannedAggregateShape,
    /// The tree's own child model for a synthesized use, handed to the emitter
    /// so it can check that each operand it holds is the KIND the meet was
    /// taken over.
    ///
    /// `None` for a source producer, whose children are occurrences in the
    /// program rather than nodes in a tree.
    pub(in crate::cranelift_backend) declared_children:
        Option<Cow<'static, [SynthesizedAggregateNode]>>,
    pub(in crate::cranelift_backend) children: Vec<PlannedAggregateChild>,
    /// The meet itself, retained beside the lane it selects so a reader can
    /// see the derivation rather than only its verdict.
    pub(in crate::cranelift_backend) meet: PlannedReferentLifetime,
    pub(in crate::cranelift_backend) allocation: PlannedAggregateAllocation,
}
/// The **possible** referent owners of one aggregate child.
///
/// Two authorities bound this set and the answer is their intersection:
///
/// - **Lifetime** ([`lifetime_referent_affinity`]) — how long the referent may
///   live. `ActivationOwned` admits the invocation arena; `Persistent` does not.
/// - **Representation** ([`JoinResultRepresentation`]) — whether there is a
///   referent to own at all. A child emitted as a `NativeScalarPair` stores its
///   scalar's closed immediate: `NoReferent` for a spill-free `Bool`,
///   `{NoReferent, PersistentStore}` otherwise. A source Match may instead use
///   the process-composed CarrierWord interface; its possible referents remain
///   bounded by the child's lifetime.
///
/// Reading only the first is what makes every call-shaped child look
/// arena-owned. `derive_occurrence_lifetime` answers `ActivationOwned` for
/// every `Call`, `Effect` and `PrimitiveCall` unconditionally — not because
/// their results are arena-owned, but because it does not look through them.
/// That is a sound floor on the LIFETIME axis and says nothing about the
/// REFERENT axis, and treating it as if it did forces an aggregate over two
/// integer-returning calls into the invocation lane. Such an aggregate is then
/// refused at the process root, which cannot accept an arena-owned answer — so
/// the over-approximation does not merely cost a lane, it rejects a program
/// that is sound and that ran before the lane existed.
///
/// This is a narrowing of "possible", not a relaxation of the escape rule. A
/// child with no referent cannot dangle, so it cannot be the reason a parent
/// must die with the invocation. Where the representation is unknown the
/// lifetime answer stands unnarrowed, which is the conservative direction.
pub(in crate::cranelift_backend::planning::static_transition) fn aggregate_child_referent_owners(
    plan: &StaticTransitionPlan<'_>,
    child: &PlannedOccurrenceChildAuthority,
) -> Result<Vec<BoundaryReferentOwner>, CraneliftBackendError> {
    let by_lifetime = lifetime_referent_affinity(child.lifetime);
    let planned = plan
        .join_results
        .get(child.origin.0 as usize)
        .and_then(|slot| slot.as_ref())
        .map(|result| (result.representation, result.scalar_spill));
    match planned {
        // A scalar pair has no node while it is a pair, but the field stores the
        // scalar's closed immediate, and every scalar except Bool has a
        // persistent spill arm. Never the arena, so the parent's lane is unchanged.
        Some((JoinResultRepresentation::NativeScalarPair, spill))
            if !plan.join_may_take_process_carrier(child.origin)? =>
        {
            Ok(match spill {
                JoinScalarSpill::SpillFree => vec![BoundaryReferentOwner::NoReferent],
                JoinScalarSpill::MaySpill => vec![
                    BoundaryReferentOwner::NoReferent,
                    BoundaryReferentOwner::PersistentStore,
                ],
            })
        }
        Some((JoinResultRepresentation::NativeScalarPair, _))
        | Some((JoinResultRepresentation::CarrierWord, _))
        | None => Ok(by_lifetime),
    }
}
/// Which compiler-built tree one synthesized aggregate path is rooted at.
///
/// A host operation synthesizes two independent values — the `error` arm and
/// the `ok` arm — and they are separate trees, not two halves of one. Rooting a
/// path at one of them is what keeps `FsWriteAt`'s `PrivateTransferCount`
/// (which lives under `ok`, inside `Wrote`) distinct from `FsReadAt`'s
/// error-side machinery, without either arm having to know the other's shape.
/// The unit-boundary root instead names the environment record at one exact
/// source-constructor field.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(in crate::cranelift_backend) enum SynthesizedAggregateRoot {
    HostResultError,
    HostResultOk,
    /// The environment record nested at one field of a source constructor
    /// whose closed result reaches a generated-unit call input.
    UnitBoundaryEnvironment,
    CheckedIhCapturedEnvironment,
    /// A positional captured environment crossing in place of a lexical
    /// closure whose body is selected statically.
    BoundaryClosureEnvironment,
    RecursivePositionResidual,
    /// A closure-argument flow carrier, rooted at its member seat.
    ClosureArgumentFlow,
    PrimitiveResult,
    /// Entry 17: rooted at one K context's unit-answer Call occurrence.
    KContextUnitAnswerRet,
}
/// One step from a synthesized aggregate to one of its ordered children.
///
/// ⛔ The two constructors are deliberately different steps rather than one
/// integer. A fixed constructor's field 0 and a dynamic constructor's
/// alternative 0 are positions in different structures — one is a child that is
/// always present, the other is a child that exists only when the discriminator
/// selects it. Collapsing them to a bare index would let a path name a node it
/// does not reach and still compare equal to the one that does.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(in crate::cranelift_backend::planning::static_transition) enum SynthesizedAggregateStep {
    /// The ordered field of a fixed constructor, by position.
    Field(u32),
    /// One alternative of a dynamic constructor, by its ordered position in the
    /// closed alternative list.
    ///
    /// The position, not the ABI discriminator tag. For `ResourceKind`, both
    /// sides use the position in the host's ordered catalog population; the
    /// emitter separately compares the generated wire tag at that position.
    Alternative(u32),
}
/// The exact position of one synthesized aggregate in its compiler-built tree.
///
/// ⭐ **This is the fact a role alone cannot supply.** Six of the measured
/// construction sites build a repeated role at one seat: `ResourceKind` appears
/// under `ResourceReleaseFailed` field 0 and `ResourceKindMismatch` fields 0
/// and 1, and the `IOError` alternative set appears under `ResourceHostIo`
/// field 0, `ResourceReleaseFailed` field 2 and `FileError` field 2. A
/// role-keyed record cannot tell those apart, so one row would have to serve
/// three allocations.
///
/// ⛔ The separator is **where the node sits**, never an issued ordinal. An
/// ordinal would have to count emissions in lowering's control flow, which the
/// planner does not execute and therefore cannot compute; the path is measured
/// structure and both sides can state it independently.
#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(in crate::cranelift_backend) struct SynthesizedAggregatePath {
    pub(in crate::cranelift_backend::planning::static_transition) root: SynthesizedAggregateRoot,
    pub(in crate::cranelift_backend::planning::static_transition)
        steps: Vec<SynthesizedAggregateStep>,
}
impl SynthesizedAggregatePath {
    /// The empty path at one of a host result's two arms.
    pub(in crate::cranelift_backend) fn root(root: SynthesizedAggregateRoot) -> Self {
        Self {
            root,
            steps: Vec::new(),
        }
    }

    pub(in crate::cranelift_backend) fn root_kind(&self) -> SynthesizedAggregateRoot {
        self.root
    }

    /// This path extended by one ordered field of a fixed constructor.
    pub(in crate::cranelift_backend) fn field(&self, position: u32) -> Self {
        self.extend(SynthesizedAggregateStep::Field(position))
    }

    /// This path extended by one alternative of a dynamic constructor.
    pub(in crate::cranelift_backend) fn alternative(&self, position: u32) -> Self {
        self.extend(SynthesizedAggregateStep::Alternative(position))
    }

    fn extend(&self, step: SynthesizedAggregateStep) -> Self {
        let mut steps = self.steps.clone();
        steps.push(step);
        Self {
            root: self.root,
            steps,
        }
    }
}
/// One node of a host operation's closed synthesized aggregate tree.
///
/// ⭐ **The tree is the recipe.** The previous spelling was a flat per-role
/// child list plus a flat per-operation use list, and the two together could
/// not state *where* a use sits — which is exactly the fact that separates the
/// six repeated-role sites above.
///
/// ## Acyclicity is a compile-time property here, not a runtime colouring
///
/// The children are `&'static` slices built from `const` items, and a `const`
/// that transitively references itself is an evaluation cycle rustc rejects. So
/// the walk over this tree terminates because the tree is finite, and there is
/// no back-edge check to get wrong. The previous role-graph spelling needed a
/// visiting/done colouring precisely because a role could name itself; a value
/// tree cannot.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(in crate::cranelift_backend) enum SynthesizedAggregateNode {
    /// A fixed constructor with ordered children, built through
    /// `Lowered::Constructor`.
    Fixed {
        role: SynthesizedFixedConstructorRole,
        children: &'static [SynthesizedAggregateNode],
    },
    /// A dynamic constructor: exactly one alternative is selected at runtime.
    Dynamic(SynthesizedDynamicSet),
    /// A scalar, named by the **exact** closed immediate disposition the
    /// emitter must produce for it.
    ///
    /// `spill` is the whole reason this is not one class. A
    /// `RepresentedImmediate` does NOT mean "no boundary node": when a runtime
    /// magnitude test finds the payload too wide for the immediate field, a
    /// `spill: Some(_)` value becomes a handle of that class, which is a
    /// persistent-store referent. So
    ///
    /// - `spill: None` (`Bool`) is exactly `{NoReferent}`;
    /// - `spill: Some(_)` (`Int`, `BoundedNat`, `StructuralNat`,
    ///   `ProcessExitStatus`) is `{NoReferent, PersistentStore}`.
    ///
    /// These are the disposition authority's own two fields, not a second tag
    /// table. Recording only the broad `RepresentedImmediate` family, or
    /// widening every scalar to the larger set, is a safe LANE answer and a
    /// false statement about the child -- and a record's owner sets are its
    /// stated evidence, not merely a means to a verdict.
    Scalar {
        tag: BoundaryTag,
        spill: Option<BoundaryClass>,
    },
    /// A value the **Effect seat itself** supplies, named by the ordered
    /// position of the operand it comes from.
    ///
    /// ⭐ **Site-dependence is not non-reachability.** `OptionSome` wraps the
    /// seat's path operand and `PrivateBufferSpan` carries the seat's buffer
    /// `ResourceToken`; both are real allocations that production emits. What
    /// is unavailable for them is a *role-invariant* meet — not a meet. The
    /// evidence is exact and it is already in the plan: the operand is a child
    /// occurrence of this very seat, with its own lifetime and join
    /// representation.
    ///
    /// ⛔ So this is resolved against the seat, never defaulted and never
    /// pruned. Omitting the node from `P` because no role-invariant answer
    /// exists is not the fail-closed direction once production can emit the
    /// allocation — it leaves a real allocation with no record. If the seat's
    /// operand evidence cannot be derived, **planning fails**.
    ///
    /// The index is into the seat's `args`, before the capability offset that
    /// `RuntimeExpr::Effect` applies to its semantic children.
    SiteOperand(u32),
    /// A host-reply-generated referent copied into the persistent store.
    ///
    /// This is a governed child, unlike `Absent`, and its source is the reply,
    /// unlike `SiteOperand`. It is also not a scalar: its exact referent-owner
    /// set is the singleton `{PersistentStore}` because the response span is
    /// copied before the parent is published.
    ///
    /// `bytes_decode`'s `Ok` child and `bytes_slice`'s `Some` child have the same
    /// owner for the same reason: each is a fresh persistent claim, filled before
    /// its parent is allocated.
    HostResponseReferent { class: BoundaryClass },
    /// A resource token the reply itself mints, as a constructor's child.
    ///
    /// It borrows from the invocation, like every other resource token. It is
    /// not a [`Self::SiteOperand`]: no effect seat supplies it.
    ReplyMintedResource,
    /// The capability at the directory whose resource token the reply mints, as a
    /// constructor's child beside that token. It is the token with one bit set.
    ReplyMintedCapability,
    /// A previously allocated value linked by a generated response loop.
    ///
    /// ABI-A3's provisional whole-directory decoder allocates one `List::Cons`
    /// per decoded entry. Each tail is either the next Cons from the same
    /// allocation site or the response's Nil node. Both are persistent-store
    /// constructor handles, so the owner set is exact without pretending the
    /// loop accumulator came from an effect operand or directly from the host.
    RepeatedAggregateLink { class: BoundaryClass },
    /// **A carried continuation-envelope worker-capture word, by position.**
    ///
    /// The child at position `i` is the `i`-th `WorkerCapture` operand of the
    /// unit's ruled ordered-worker envelope -- the ci<->oi run. This is the
    /// checked-IH captured environment's child model.
    ///
    /// ⛔ **THIS IS DELIBERATELY NOT [`Self::SiteOperand`], AND THE TWO MUST
    /// NEVER SHARE A RESOLUTION PATH.** `SiteOperand` resolves against an
    /// EFFECT SEAT's claimed operand vector (`ClaimedEffectSeats`, keyed
    /// `EffectSeatSlot::Argument(i)`). A captured environment has no effect
    /// seat: its operands are the continuation envelope's carried capture
    /// words, reached by a different path entirely. Resolving this kind through
    /// the effect-seat arm would force a second operand source into
    /// `reconcile_declared_children` and weaken the path-identity check every
    /// host-result aggregate depends on -- which is the reuse that was measured
    /// and refused before this kind existed.
    ///
    /// ⛔ Its arity is PER UNIT while the slice is `&'static`, which works only
    /// because the content at position `i` is fully determined by `i`: the
    /// planner slices a const run to the unit's capture arity. That is sound
    /// exactly as long as an arity ABOVE the const run's length REFUSES.
    /// Silently truncating would hand the emitter a child model shorter than
    /// the record it governs, and every count downstream would agree with
    /// itself while describing fewer captures than exist.
    WorkerCaptureOperand(u32),
    /// An entry input carried by a relay-resumable checked-IH closure.
    CheckedIhEntryInput {
        ordinal: u32,
        coordinate: ContinuationSourceCoordinate,
    },
    /// This arm of the host result synthesizes no aggregate at all.
    ///
    /// `FsReadFile`'s `ResponseBytes` or `FsOpen`'s `ResourceToken`.
    /// Distinct from [`Self::SiteOperand`] on
    /// purpose: that one is a child whose evidence the seat supplies, this one
    /// is a position where the tree governs nothing because no aggregate is
    /// built. Collapsing them would let "no allocation here" and "an allocation
    /// whose child comes from the site" share an arm.
    Absent,
}
/// The closed alternative set of one dynamic constructor.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(in crate::cranelift_backend) enum SynthesizedDynamicSet {
    /// The `IOError` alternative set, whose population is the process symbol
    /// inventory rather than a list this module can spell.
    ///
    /// Named rather than enumerated because its arity is
    /// `NativeProcessSymbols::io_errors.len()` and its roles are minted by
    /// [`StaticTransitionPlan::synthesized_io_error_roles`]. Its alternatives
    /// carry at most one `Int` payload, on the last alternative only.
    IoErrors,
    /// An alternative list this module states, indexed by position.
    Alternatives(&'static [SynthesizedAggregateNode]),
}
impl SynthesizedAggregateNode {
    /// A `BoundedNat` scalar, as the reply-validation lowering produces it.
    pub(in crate::cranelift_backend::planning::static_transition) const fn bounded_nat() -> Self {
        Self::Scalar {
            tag: BoundaryTag::ImmediateBoundedNat,
            spill: Some(BoundaryClass::Int),
        }
    }

    /// A `Bool` scalar: an immediate with no spill, exactly `{NoReferent}`.
    pub(in crate::cranelift_backend::planning::static_transition) const fn bool() -> Self {
        Self::Scalar {
            tag: BoundaryTag::ImmediateBool,
            spill: None,
        }
    }

    /// A native `Int` scalar.
    pub(in crate::cranelift_backend) const fn native_int() -> Self {
        Self::Scalar {
            tag: BoundaryTag::ImmediateInt,
            spill: Some(BoundaryClass::Int),
        }
    }

    /// A fixed constructor with no children.
    pub(in crate::cranelift_backend::planning::static_transition) const fn nullary(role: SynthesizedFixedConstructorRole) -> Self {
        Self::Fixed {
            role,
            children: &[],
        }
    }
}
/// **`RT-DECL-CLOSURE-PORT` `D7` — the closed synthesized aggregate tree of one
/// host operation, both arms.**
///
/// ## It was MEASURED, not transcribed
///
/// This structure lives in `lower_process_host_effect` as roughly four hundred
/// lines of imperative code interleaved with `builder.ins()` calls. It was
/// derived by instrumenting every `synthesized_constructor` and
/// `synthesized_dynamic_alternative` call to print the KINDS of its own
/// children, running the suite **single-threaded**, and reading the edges off
/// the log.
///
/// The single-threaded run is not incidental: `--nocapture` output from
/// concurrent tests interleaves, and a parallel run manufactured a phantom in
/// which one seat built its error tree twice. That phantom would have forced a
/// planner-issued repetition ordinal into the key — an ordinal the planner
/// cannot compute, because it depends on lowering's control flow.
///
/// ## Two things the measurement found that a transcription would have smoothed
///
/// - `OptionSome -> [Bytes]` and `PrivateBufferSpan -> [ResourceToken, …]` are
///   genuine **site-dependent leaves**. A `ResourceToken` is a handle, not a
///   scalar, so neither can take a role-invariant child model.
/// - `Wrote -> [Bool]` occurs exactly once in the whole suite, in the `c2_ac4`
///   fixture, and disagrees with every production construction of `Wrote`. It
///   is recorded here as the fixture's disagreement, not the tree's.
///
/// ## The eager `IOError` template is ABANDONED for the resource-surface ops
///
/// `lower_process_host_effect` builds one `IOError` dynamic constructor before
/// it knows which branch it is in. The file operations use it as `FileError`
/// field 2 and the console operations use it as the whole error; the six
/// resource-surface operations build their **own** `surface_io_error` and never
/// reference it. So the trees below do not contain it at those roots — an
/// abandoned template is not a semantic use, and giving it a path would plan a
/// record for an allocation that never happens.
pub(in crate::cranelift_backend::planning::static_transition) fn host_effect_recipe_tree(operation: ken_host::HostOpV1) -> SynthesizedHostResultTree {
    use ken_host::HostOpV1 as Op;
    use SynthesizedAggregateNode as N;
    use SynthesizedFixedConstructorRole as R;

    const NAT2: &[SynthesizedAggregateNode] = &[N::bounded_nat(), N::bounded_nat()];
    const INT2: &[SynthesizedAggregateNode] = &[N::native_int(), N::native_int()];

    /// `PrivateTransferCount(BoundedNat, BoundedNat)`.
    const TRANSFER_COUNT: SynthesizedAggregateNode = N::Fixed {
        role: R::PrivateTransferCount,
        children: NAT2,
    };
    /// `ResourceTraceIdentity(Int, Int)`.
    const TRACE_IDENTITY: SynthesizedAggregateNode = N::Fixed {
        role: R::ResourceTraceIdentity,
        children: INT2,
    };
    /// The closed `ResourceKind` set, at wire tags this module does not spell —
    /// reached by POSITION, per [`SynthesizedAggregateStep`].
    const RESOURCE_KIND_ALTERNATIVES: [SynthesizedAggregateNode; ken_host::RESOURCE_KIND_COUNT_V1] = {
        use super::semantic_ir::{RESOURCE_KIND_POPULATION, resource_kind_role};
        let mut alternatives = [N::Absent; ken_host::RESOURCE_KIND_COUNT_V1];
        let mut position = 0;
        while position < alternatives.len() {
            alternatives[position] = N::nullary(resource_kind_role(RESOURCE_KIND_POPULATION[position].0));
            position += 1;
        }
        alternatives
    };
    const RESOURCE_KIND: SynthesizedAggregateNode =
        N::Dynamic(SynthesizedDynamicSet::Alternatives(&RESOURCE_KIND_ALTERNATIVES));
    const IO_ERRORS: SynthesizedAggregateNode = N::Dynamic(SynthesizedDynamicSet::IoErrors);

    /// The twelve-alternative resource surface, in the emitter's own order.
    const RESOURCE_SURFACE: SynthesizedAggregateNode =
        N::Dynamic(SynthesizedDynamicSet::Alternatives(&[
            N::Fixed {
                role: R::ResourceHostIo,
                children: &[IO_ERRORS],
            },
            N::nullary(R::ResourceClosed),
            N::nullary(R::ResourceMalformed),
            N::Fixed {
                role: R::ResourceRightNotHeld,
                children: INT2,
            },
            N::Fixed {
                role: R::ResourceReleaseFailed,
                children: &[RESOURCE_KIND, TRACE_IDENTITY, IO_ERRORS],
            },
            N::Fixed {
                role: R::ResourceKindMismatch,
                children: &[RESOURCE_KIND, RESOURCE_KIND],
            },
            N::nullary(R::ResourceBufferLimit),
            N::nullary(R::ResourceAllocationFailed),
            N::nullary(R::ResourceInvalidOffset),
            N::nullary(R::ResourceInvalidBounds),
            N::nullary(R::ResourceNoProgress),
            N::nullary(R::ResourceMappingLimit),
        ]));

    /// `Option::Some(<the site's path operand>)`.
    ///
    /// Its child is site-bound, which bounds the ROLE-INVARIANT meet and not
    /// the meet: this node and every parent of it gets an exact seat-bound
    /// record, derived from the seat's own operand authority.
    const SOME_SITE_PATH: SynthesizedAggregateNode = N::Fixed {
        role: R::OptionSome,
        // The seat's operand 0 — the path the caller passed.
        children: &[N::SiteOperand(0)],
    };
    const SOME_SECOND_SITE_PATH: SynthesizedAggregateNode = N::Fixed {
        role: R::OptionSome,
        // The first operand is the flag of a directory removal, or the text of a
        // symbolic link; the path is the second.
        children: &[N::SiteOperand(1)],
    };
    /// `FileError(FileOperation*, Option::Some(<site path>), IOError)`.
    const READ_FILE_ERROR_CHILDREN: &[SynthesizedAggregateNode] = &[
        N::nullary(R::FileOperationRead),
        SOME_SITE_PATH,
        IO_ERRORS,
    ];
    const WRITE_FILE_ERROR_CHILDREN: &[SynthesizedAggregateNode] = &[
        N::nullary(R::FileOperationWrite),
        SOME_SITE_PATH,
        IO_ERRORS,
    ];
    const APPEND_FILE_ERROR_CHILDREN: &[SynthesizedAggregateNode] = &[
        N::nullary(R::FileOperationAppend),
        SOME_SITE_PATH,
        IO_ERRORS,
    ];
    const METADATA_ERROR_CHILDREN: &[SynthesizedAggregateNode] = &[
        N::nullary(R::FileOperationMetadata),
        SOME_SITE_PATH,
        IO_ERRORS,
    ];
    const RENAME_ERROR_CHILDREN: &[SynthesizedAggregateNode] = &[
        N::nullary(R::FileOperationRename),
        SOME_SITE_PATH,
        IO_ERRORS,
    ];
    const READ_DIRECTORY_ERROR_CHILDREN: &[SynthesizedAggregateNode] = &[
        N::nullary(R::FileOperationReadDirectory),
        SOME_SITE_PATH,
        IO_ERRORS,
    ];
    const CREATE_DIRECTORY_ERROR_CHILDREN: &[SynthesizedAggregateNode] = &[
        N::nullary(R::FileOperationCreateDirectory),
        SOME_SITE_PATH,
        IO_ERRORS,
    ];
    const REMOVE_FILE_ERROR_CHILDREN: &[SynthesizedAggregateNode] = &[
        N::nullary(R::FileOperationRemoveFile),
        SOME_SITE_PATH,
        IO_ERRORS,
    ];
    const REMOVE_DIRECTORY_ERROR_CHILDREN: &[SynthesizedAggregateNode] = &[
        N::nullary(R::FileOperationRemoveDirectory),
        SOME_SECOND_SITE_PATH,
        IO_ERRORS,
    ];
    const CHANGE_MODE_ERROR_CHILDREN: &[SynthesizedAggregateNode] = &[
        N::nullary(R::FileOperationChangeMode),
        SOME_SITE_PATH,
        IO_ERRORS,
    ];
    const READ_LINK_ERROR_CHILDREN: &[SynthesizedAggregateNode] = &[
        N::nullary(R::FileOperationReadLink),
        SOME_SITE_PATH,
        IO_ERRORS,
    ];
    const CREATE_SYMBOLIC_LINK_ERROR_CHILDREN: &[SynthesizedAggregateNode] = &[
        N::nullary(R::FileOperationCreateSymbolicLink),
        SOME_SECOND_SITE_PATH,
        IO_ERRORS,
    ];
    const SET_TIMES_ERROR_CHILDREN: &[SynthesizedAggregateNode] = &[
        N::nullary(R::FileOperationSetTimes),
        SOME_SITE_PATH,
        IO_ERRORS,
    ];
    const CHANGE_OWNER_ERROR_CHILDREN: &[SynthesizedAggregateNode] = &[
        N::nullary(R::FileOperationChangeOwner),
        SOME_SITE_PATH,
        IO_ERRORS,
    ];
    const CREATE_HARD_LINK_ERROR_CHILDREN: &[SynthesizedAggregateNode] = &[
        N::nullary(R::FileOperationCreateHardLink),
        SOME_SITE_PATH,
        IO_ERRORS,
    ];
    const READ_FILE_ERROR: SynthesizedAggregateNode = N::Fixed {
        role: R::FileError,
        children: READ_FILE_ERROR_CHILDREN,
    };
    const WRITE_FILE_ERROR: SynthesizedAggregateNode = N::Fixed {
        role: R::FileError,
        children: WRITE_FILE_ERROR_CHILDREN,
    };
    const APPEND_FILE_ERROR: SynthesizedAggregateNode = N::Fixed {
        role: R::FileError,
        children: APPEND_FILE_ERROR_CHILDREN,
    };
    const METADATA_ERROR: SynthesizedAggregateNode = N::Fixed {
        role: R::FileError,
        children: METADATA_ERROR_CHILDREN,
    };
    const RENAME_ERROR: SynthesizedAggregateNode = N::Fixed {
        role: R::FileError,
        children: RENAME_ERROR_CHILDREN,
    };
    const READ_DIRECTORY_ERROR: SynthesizedAggregateNode = N::Fixed {
        role: R::FileError,
        children: READ_DIRECTORY_ERROR_CHILDREN,
    };
    const CREATE_DIRECTORY_ERROR: SynthesizedAggregateNode = N::Fixed {
        role: R::FileError,
        children: CREATE_DIRECTORY_ERROR_CHILDREN,
    };
    const REMOVE_FILE_ERROR: SynthesizedAggregateNode = N::Fixed {
        role: R::FileError,
        children: REMOVE_FILE_ERROR_CHILDREN,
    };
    const REMOVE_DIRECTORY_ERROR: SynthesizedAggregateNode = N::Fixed {
        role: R::FileError,
        children: REMOVE_DIRECTORY_ERROR_CHILDREN,
    };
    const CHANGE_MODE_ERROR: SynthesizedAggregateNode = N::Fixed {
        role: R::FileError,
        children: CHANGE_MODE_ERROR_CHILDREN,
    };
    const READ_LINK_ERROR: SynthesizedAggregateNode = N::Fixed {
        role: R::FileError,
        children: READ_LINK_ERROR_CHILDREN,
    };
    const CREATE_SYMBOLIC_LINK_ERROR: SynthesizedAggregateNode = N::Fixed {
        role: R::FileError,
        children: CREATE_SYMBOLIC_LINK_ERROR_CHILDREN,
    };
    const SET_TIMES_ERROR: SynthesizedAggregateNode = N::Fixed {
        role: R::FileError,
        children: SET_TIMES_ERROR_CHILDREN,
    };
    const CHANGE_OWNER_ERROR: SynthesizedAggregateNode = N::Fixed {
        role: R::FileError,
        children: CHANGE_OWNER_ERROR_CHILDREN,
    };
    const CREATE_HARD_LINK_ERROR: SynthesizedAggregateNode = N::Fixed {
        role: R::FileError,
        children: CREATE_HARD_LINK_ERROR_CHILDREN,
    };

    /// The `FsReadAt` success value: `ReadEof` or `ReadSome(span, transferred)`.
    const READ_PROGRESS: SynthesizedAggregateNode =
        N::Dynamic(SynthesizedDynamicSet::Alternatives(&[
            N::nullary(R::ReadEof),
            N::Fixed {
                role: R::ReadSome,
                children: &[
                    // `PrivateBufferSpan(ResourceToken, Int, BoundedNat)` — the
                    // token is the site's buffer operand, so this whole node is
                    // site-dependent.
                    N::Fixed {
                        role: R::PrivateBufferSpan,
                        // The seat's operand 2 — the buffer `ResourceToken`
                        // this span is bound to (`PX8-SPAN-PROV`).
                        children: &[N::SiteOperand(2), N::native_int(), N::bounded_nat()],
                    },
                    TRANSFER_COUNT,
                ],
            },
        ]));
    /// The `BufferThaw` success value: the span of what was copied. The host answers
    /// `Unit`, and the span is that of the request it admitted.
    const THAWED_SPAN: SynthesizedAggregateNode = N::Fixed {
        role: R::PrivateBufferSpan,
        children: &[N::SiteOperand(0), N::native_int(), N::bounded_nat()],
    };
    const WROTE: SynthesizedAggregateNode = N::Fixed {
        role: R::Wrote,
        children: &[TRANSFER_COUNT],
    };
    /// The direct Clock response: `MkInstant <host signed nanoseconds>`.
    const INSTANT: SynthesizedAggregateNode = N::Fixed {
        role: R::MkInstant,
        children: &[N::native_int()],
    };
    const MONOTONIC_INSTANT: SynthesizedAggregateNode = N::Fixed {
        role: R::MkMonotonicInstant,
        children: &[N::native_int()],
    };
    const CONSOLE_READ_RESULT: SynthesizedAggregateNode =
        N::Dynamic(SynthesizedDynamicSet::Alternatives(&[
            N::Fixed {
                role: R::ReadChunk,
                children: &[N::HostResponseReferent {
                    class: BoundaryClass::Bytes,
                }],
            },
            N::nullary(R::ReadResultEof),
        ]));
    const FILE_KIND: SynthesizedAggregateNode =
        N::Dynamic(SynthesizedDynamicSet::Alternatives(&[
            N::nullary(R::FileKindFile),
            N::nullary(R::FileKindDirectory),
            N::nullary(R::FileKindSymlink),
            N::nullary(R::FileKindOther),
            N::nullary(R::FileKindFifo),
            N::nullary(R::FileKindSocket),
            N::nullary(R::FileKindBlockDevice),
            N::nullary(R::FileKindCharDevice),
        ]));
    const OPTIONAL_INT: SynthesizedAggregateNode =
        N::Dynamic(SynthesizedDynamicSet::Alternatives(&[
            N::nullary(R::OptionNone),
            N::Fixed {
                role: R::OptionSome,
                children: &[N::native_int()],
            },
        ]));
    const OPTIONAL_INSTANT: SynthesizedAggregateNode =
        N::Dynamic(SynthesizedDynamicSet::Alternatives(&[
            N::nullary(R::OptionNone),
            N::Fixed {
                role: R::OptionSome,
                children: &[INSTANT],
            },
        ]));
    const FILE_METADATA: SynthesizedAggregateNode = N::Fixed {
        role: R::FileMetadata,
        children: &[
            N::native_int(),
            FILE_KIND,
            OPTIONAL_INT,
            OPTIONAL_INT,
            N::native_int(),
            N::native_int(),
            OPTIONAL_INT,
            OPTIONAL_INSTANT,
            OPTIONAL_INSTANT,
            OPTIONAL_INSTANT,
            OPTIONAL_INSTANT,
            OPTIONAL_INT,
            OPTIONAL_INT,
            OPTIONAL_INT,
            N::native_int(),
            OPTIONAL_INT,
            OPTIONAL_INT,
        ],
    };
    const DIRECTORY_ENTRY: SynthesizedAggregateNode = N::Fixed {
        role: R::DirEntry,
        children: &[
            N::HostResponseReferent {
                class: BoundaryClass::Bytes,
            },
            FILE_KIND,
        ],
    };
    const DIRECTORY_LIST: SynthesizedAggregateNode =
        N::Dynamic(SynthesizedDynamicSet::Alternatives(&[
            N::nullary(R::ListNil),
            N::Fixed {
                role: R::ListCons,
                children: &[
                    DIRECTORY_ENTRY,
                    N::RepeatedAggregateLink {
                        class: BoundaryClass::Constructor,
                    },
                ],
            },
        ]));
    const DIRECTORY_PROGRESS: SynthesizedAggregateNode =
        N::Dynamic(SynthesizedDynamicSet::Alternatives(&[
            N::Fixed { role: R::DirectoryEntries, children: &[DIRECTORY_LIST] },
            N::nullary(R::DirectoryEnd),
        ]));
    const UNIT: SynthesizedAggregateNode = N::nullary(R::Unit);
    /// `ResourceStreamRead` and `FsReadNext` success: the `FsReadAt` shape, with
    /// the span bound to the seat's operand 1 (their buffer token).
    const STREAM_READ_PROGRESS: SynthesizedAggregateNode =
        N::Dynamic(SynthesizedDynamicSet::Alternatives(&[
            N::nullary(R::ReadEof),
            N::Fixed {
                role: R::ReadSome,
                children: &[
                    N::Fixed {
                        role: R::PrivateBufferSpan,
                        children: &[N::SiteOperand(1), N::native_int(), N::bounded_nat()],
                    },
                    TRANSFER_COUNT,
                ],
            },
        ]));
    /// `ProcessWait` success: `Exited(Int)` or `Signaled(Int)`.
    const CHILD_EXIT: SynthesizedAggregateNode =
        N::Dynamic(SynthesizedDynamicSet::Alternatives(&[
            N::Fixed {
                role: R::ChildExitExited,
                children: &[N::native_int()],
            },
            N::Fixed {
                role: R::ChildExitSignaled,
                children: &[N::native_int()],
            },
        ]));

    const SOCKET_BYTES: SynthesizedAggregateNode = N::HostResponseReferent {
        class: BoundaryClass::Bytes,
    };
    const SOCKET_ADDRESS: SynthesizedAggregateNode =
        N::Dynamic(SynthesizedDynamicSet::Alternatives(&[
            N::Fixed {
                role: R::SocketAddressIPv4,
                children: &[SOCKET_BYTES, N::native_int()],
            },
            N::Fixed {
                role: R::SocketAddressIPv6,
                children: &[SOCKET_BYTES, N::native_int()],
            },
            N::Fixed {
                role: R::SocketAddressUnix,
                children: &[SOCKET_BYTES],
            },
        ]));

    const DATAGRAM_FIT: SynthesizedAggregateNode =
        N::Dynamic(SynthesizedDynamicSet::Alternatives(&[
            N::nullary(R::DatagramWhole),
            N::nullary(R::DatagramTruncated),
        ]));
    const ADDRESS_LIST: SynthesizedAggregateNode =
        N::Dynamic(SynthesizedDynamicSet::Alternatives(&[
            N::nullary(R::ListNil),
            N::Fixed {
                role: R::ListCons,
                children: &[
                    SOCKET_ADDRESS,
                    N::RepeatedAggregateLink {
                        class: BoundaryClass::Constructor,
                    },
                ],
            },
        ]));
    const READINESS_INTEREST: SynthesizedAggregateNode =
        N::Dynamic(SynthesizedDynamicSet::Alternatives(&[
            N::nullary(R::ReadinessInterestReadable),
            N::nullary(R::ReadinessInterestWritable),
            N::nullary(R::ReadinessInterestPeerClosed),
            N::nullary(R::ReadinessInterestChildExited),
        ]));
    const READINESS_EVENT: SynthesizedAggregateNode =
        N::Dynamic(SynthesizedDynamicSet::Alternatives(&[
            N::Fixed { role: R::ReadinessMemberReady, children: &[N::native_int(), READINESS_INTEREST] },
            N::Fixed { role: R::ReadinessMemberReleased, children: &[N::native_int()] },
        ]));
    const READINESS_EVENTS: SynthesizedAggregateNode =
        N::Dynamic(SynthesizedDynamicSet::Alternatives(&[
            N::nullary(R::ListNil),
            N::Fixed { role: R::ListCons, children: &[
                READINESS_EVENT,
                N::RepeatedAggregateLink { class: BoundaryClass::Constructor },
            ] },
        ]));
    const READINESS_OUTCOME: SynthesizedAggregateNode =
        N::Dynamic(SynthesizedDynamicSet::Alternatives(&[
            N::Fixed { role: R::ReadinessReady, children: &[READINESS_EVENT, READINESS_EVENTS] },
            N::nullary(R::ReadinessExpired),
        ]));
    const OPTIONAL_SOCKET_ADDRESS: SynthesizedAggregateNode =
        N::Dynamic(SynthesizedDynamicSet::Alternatives(&[
            N::nullary(R::OptionNone),
            N::Fixed { role: R::OptionSome, children: &[SOCKET_ADDRESS] },
        ]));
    const DATAGRAM_RECEIPT: SynthesizedAggregateNode =
        N::Dynamic(SynthesizedDynamicSet::Alternatives(&[
            N::Fixed { role: R::DatagramEmpty, children: &[OPTIONAL_SOCKET_ADDRESS] },
            N::Fixed {
                role: R::DatagramReceived,
                children: &[
                    N::Fixed {
                        role: R::PrivateBufferSpan,
                        children: &[N::SiteOperand(1), N::native_int(), N::bounded_nat()],
                    },
                    TRANSFER_COUNT,
                    DATAGRAM_FIT,
                    OPTIONAL_SOCKET_ADDRESS,
                ],
            },
        ]));

    const SIGNAL: SynthesizedAggregateNode = N::Dynamic(SynthesizedDynamicSet::Alternatives(&[
        N::nullary(R::SignalHangup),
        N::nullary(R::SignalInterrupt),
        N::nullary(R::SignalUser1),
        N::nullary(R::SignalUser2),
        N::nullary(R::SignalTerminate),
    ]));
    const NONBLOCKING_SIGNAL: SynthesizedAggregateNode = N::Dynamic(SynthesizedDynamicSet::Alternatives(&[
        N::Fixed { role: R::NonblockingCompleted, children: &[SIGNAL] },
        N::nullary(R::NonblockingWouldBlock),
    ]));

    const NONBLOCKING_UNIT: SynthesizedAggregateNode = N::Dynamic(SynthesizedDynamicSet::Alternatives(&[
        N::Fixed { role: R::NonblockingCompleted, children: &[UNIT] },
        N::nullary(R::NonblockingWouldBlock),
    ]));
    const NONBLOCKING_U64: SynthesizedAggregateNode = N::Dynamic(SynthesizedDynamicSet::Alternatives(&[
        N::Fixed { role: R::NonblockingCompleted, children: &[N::native_int()] },
        N::nullary(R::NonblockingWouldBlock),
    ]));
    const NONBLOCKING_RESOURCE: SynthesizedAggregateNode = N::Dynamic(SynthesizedDynamicSet::Alternatives(&[
        N::Fixed { role: R::NonblockingCompleted, children: &[N::ReplyMintedResource] },
        N::nullary(R::NonblockingWouldBlock),
    ]));
    const NONBLOCKING_READ_PROGRESS: SynthesizedAggregateNode = N::Dynamic(SynthesizedDynamicSet::Alternatives(&[
        N::Fixed { role: R::NonblockingCompleted, children: &[STREAM_READ_PROGRESS] },
        N::nullary(R::NonblockingWouldBlock),
    ]));
    const NONBLOCKING_WROTE: SynthesizedAggregateNode = N::Dynamic(SynthesizedDynamicSet::Alternatives(&[
        N::Fixed { role: R::NonblockingCompleted, children: &[WROTE] },
        N::nullary(R::NonblockingWouldBlock),
    ]));
    const NONBLOCKING_DATAGRAM_RECEIPT: SynthesizedAggregateNode = N::Dynamic(SynthesizedDynamicSet::Alternatives(&[
        N::Fixed { role: R::NonblockingCompleted, children: &[DATAGRAM_RECEIPT] },
        N::nullary(R::NonblockingWouldBlock),
    ]));

    /// The answers of spec 38 §1.17.
    const REPLY_TEXT: SynthesizedAggregateNode = N::HostResponseReferent {
        class: BoundaryClass::Bytes,
    };
    const SYSTEM_NAMES: SynthesizedAggregateNode = N::Fixed {
        role: R::SystemNames,
        children: &[REPLY_TEXT, REPLY_TEXT, REPLY_TEXT, REPLY_TEXT, REPLY_TEXT],
    };
    const SYSTEM_PROCESSORS: SynthesizedAggregateNode = N::Fixed {
        role: R::SystemProcessors,
        children: INT2,
    };
    const GROUP_LIST: SynthesizedAggregateNode =
        N::Dynamic(SynthesizedDynamicSet::Alternatives(&[
            N::nullary(R::ListNil),
            N::Fixed {
                role: R::ListCons,
                children: &[
                    N::native_int(),
                    N::RepeatedAggregateLink { class: BoundaryClass::Constructor },
                ],
            },
        ]));
    const PROCESS_IDENTITY: SynthesizedAggregateNode = N::Fixed {
        role: R::ProcessIdentity,
        children: &[
            N::native_int(),
            N::native_int(),
            N::native_int(),
            N::native_int(),
            GROUP_LIST,
        ],
    };

    const OPTIONAL_USER: SynthesizedAggregateNode =
        N::Dynamic(SynthesizedDynamicSet::Alternatives(&[
            N::nullary(R::OptionNone),
            N::Fixed {
                role: R::OptionSome,
                children: &[N::Fixed {
                    role: R::UserAccount,
                    children: &[REPLY_TEXT, N::native_int(), N::native_int()],
                }],
            },
        ]));
    const OPTIONAL_GROUP: SynthesizedAggregateNode =
        N::Dynamic(SynthesizedDynamicSet::Alternatives(&[
            N::nullary(R::OptionNone),
            N::Fixed {
                role: R::OptionSome,
                children: &[N::Fixed {
                    role: R::GroupAccount,
                    children: &[REPLY_TEXT, N::native_int()],
                }],
            },
        ]));
    const OPTIONAL_GROUP_LIST: SynthesizedAggregateNode =
        N::Dynamic(SynthesizedDynamicSet::Alternatives(&[
            N::nullary(R::OptionNone),
            N::Fixed { role: R::OptionSome, children: &[GROUP_LIST] },
        ]));

    /// The answer of the directory bracket (spec 38 §1.14.3).
    const DIRECTORY_GRANT: SynthesizedAggregateNode = N::Fixed {
        role: R::PrivateDirectoryGrant,
        children: &[N::ReplyMintedResource, N::ReplyMintedCapability],
    };

    let (error, ok) = match operation {
        // Returns a `Bool` before any synthesized producer runs, so neither arm
        // exists. Not a gap: the early return is above the synthesis entirely.
        Op::ConsoleIsTerminal => (N::Absent, N::Absent),
        Op::ConsoleRead => (IO_ERRORS, CONSOLE_READ_RESULT),
        Op::ConsoleWrite | Op::ConsoleFlush => (IO_ERRORS, UNIT),
        Op::ClockWallNow => (N::Absent, INSTANT),
        Op::ClockMonotonicNow => (N::Absent, MONOTONIC_INSTANT),
        Op::ClockSleepUntil => (N::Absent, UNIT),
        Op::EntropyRandomBytes | Op::FsOpenStandardStream => (IO_ERRORS, N::Absent),
        Op::SystemNames => (IO_ERRORS, SYSTEM_NAMES),
        Op::SystemProcessors => (IO_ERRORS, SYSTEM_PROCESSORS),
        Op::SystemIdentity => (IO_ERRORS, PROCESS_IDENTITY),
        Op::SystemUser => (IO_ERRORS, OPTIONAL_USER),
        Op::SystemGroup => (IO_ERRORS, OPTIONAL_GROUP),
        Op::SystemUserGroups => (IO_ERRORS, OPTIONAL_GROUP_LIST),
        Op::SystemNiceness => (IO_ERRORS, N::native_int()),
        Op::FsReadFile => (READ_FILE_ERROR, N::Absent),
        Op::FsOpen => (READ_FILE_ERROR, N::Absent),
        // ⚠ The `ok` arm here is the emitter's `else` branch, which is `Unit`.
        // The flat use table this tree replaces derived these two rows from the
        // operation match and MISSED that branch, so it planned no `Unit`
        // record for them. The tree states all arms from the same match the
        // emitter uses, so an arm cannot be dropped by inattention.
        Op::FsWriteFile => (WRITE_FILE_ERROR, UNIT),
        Op::FsAppendFile => (APPEND_FILE_ERROR, UNIT),
        Op::FsMetadata => (METADATA_ERROR, FILE_METADATA),
        Op::FsReadLink => (READ_LINK_ERROR, N::Absent),
        Op::FsOpenDirectory => (READ_DIRECTORY_ERROR, N::Absent),
        Op::FsEnterDirectory => (READ_DIRECTORY_ERROR, DIRECTORY_GRANT),
        Op::FsReadDirectoryBatch => (RESOURCE_SURFACE, DIRECTORY_PROGRESS),
        Op::FsCreateDirectory => (CREATE_DIRECTORY_ERROR, UNIT),
        Op::FsRemoveFile => (REMOVE_FILE_ERROR, UNIT),
        Op::FsRemoveDirectory => (REMOVE_DIRECTORY_ERROR, UNIT),
        Op::FsRename => (RENAME_ERROR, UNIT),
        Op::FsCreateSymbolicLink => (CREATE_SYMBOLIC_LINK_ERROR, UNIT),
        Op::FsCreateHardLink => (CREATE_HARD_LINK_ERROR, UNIT),
        Op::FsSetTimes => (SET_TIMES_ERROR, UNIT),
        Op::FsChangeOwner => (CHANGE_OWNER_ERROR, UNIT),
        Op::FsChangeMode => (CHANGE_MODE_ERROR, UNIT),
        Op::BufferAllocate | Op::BufferFreeze | Op::MappingAllocate | Op::MappingReadView
        | Op::MappingAcquireFile => {
            (RESOURCE_SURFACE, N::Absent)
        }
        Op::MappingWriteView | Op::FsSetLength | Op::FsSync => (RESOURCE_SURFACE, UNIT),
        Op::FsHandleMetadata => (RESOURCE_SURFACE, FILE_METADATA),
        Op::ResourceRelease => (RESOURCE_SURFACE, UNIT),
        Op::FsReadAt => (RESOURCE_SURFACE, READ_PROGRESS),
        Op::FsWriteAt => (RESOURCE_SURFACE, WROTE),
        Op::ProcessPlanOpen | Op::ProcessSpawn | Op::ProcessTakePipe => {
            (RESOURCE_SURFACE, N::Absent)
        }
        Op::ProcessPlanPush | Op::ProcessSignal | Op::ProcessChangeNiceness => {
            (RESOURCE_SURFACE, UNIT)
        }
        Op::ProcessWait => (RESOURCE_SURFACE, CHILD_EXIT),
        Op::FsReadNext | Op::ResourceStreamRead | Op::NetReceive => {
            (RESOURCE_SURFACE, STREAM_READ_PROGRESS)
        }
        Op::FsWriteNext | Op::ResourceStreamWrite | Op::NetSend => (RESOURCE_SURFACE, WROTE),
        Op::NetListen | Op::NetConnect | Op::NetAccept => (RESOURCE_SURFACE, N::Absent),
        Op::NetShutdown => (RESOURCE_SURFACE, UNIT),
        Op::NetLocalAddress | Op::NetDatagramLocalAddress => (RESOURCE_SURFACE, SOCKET_ADDRESS),
        Op::NetListenReusable => (RESOURCE_SURFACE, N::Absent),
        Op::NetStreamOptionSet => (RESOURCE_SURFACE, UNIT),
        Op::NetStreamOptionGet => (RESOURCE_SURFACE, N::bool()),
        Op::NetDatagramBind => (RESOURCE_SURFACE, N::Absent),
        Op::NetDatagramSendTo => (RESOURCE_SURFACE, UNIT),
        Op::NetDatagramReceiveFrom => (RESOURCE_SURFACE, DATAGRAM_RECEIPT),
        Op::ResolveName => (RESOURCE_SURFACE, ADDRESS_LIST),
        Op::ReadinessOpen | Op::SignalClaimOpen | Op::EventCounterOpen | Op::MonotonicTimerOpen => (RESOURCE_SURFACE, N::Absent),
        Op::SignalClaimTake => (RESOURCE_SURFACE, NONBLOCKING_SIGNAL),
        Op::EventCounterAdd => (RESOURCE_SURFACE, NONBLOCKING_UNIT),
        Op::EventCounterTake | Op::MonotonicTimerTake => (RESOURCE_SURFACE, NONBLOCKING_U64),
        Op::MonotonicTimerArm | Op::MonotonicTimerDisarm => (RESOURCE_SURFACE, UNIT),
        Op::ReadinessRegister | Op::ReadinessDeregister | Op::ReadinessRearm => {
            (RESOURCE_SURFACE, UNIT)
        }
        Op::BufferThaw => (RESOURCE_SURFACE, THAWED_SPAN),
        Op::ReadinessWait => (RESOURCE_SURFACE, READINESS_OUTCOME),
        Op::NetAcceptNonblocking => (RESOURCE_SURFACE, NONBLOCKING_RESOURCE),
        Op::NetReceiveNonblocking => (RESOURCE_SURFACE, NONBLOCKING_READ_PROGRESS),
        Op::NetSendNonblocking => (RESOURCE_SURFACE, NONBLOCKING_WROTE),
        Op::NetDatagramSendToNonblocking => (RESOURCE_SURFACE, NONBLOCKING_UNIT),
        Op::NetDatagramReceiveFromNonblocking => (RESOURCE_SURFACE, NONBLOCKING_DATAGRAM_RECEIPT),
    };
    SynthesizedHostResultTree { error, ok }
}

/// Whether the operation answers a truth value itself. Every other answer is a `Result`
/// or a structure. A scalar answer that is missing here costs a word and is not wrong.
pub(in crate::cranelift_backend::planning::static_transition) fn host_answers_a_scalar(
    operation: ken_host::HostOpV1,
) -> bool {
    operation == ken_host::HostOpV1::ConsoleIsTerminal
}

/// Closed recipe for a synthesized result of a registry primitive.
pub(super) fn primitive_result_recipe(expr: &RuntimeExpr) -> Option<SynthesizedAggregateNode> {
    use SynthesizedAggregateNode as N;
    use SynthesizedFixedConstructorRole as R;
    const SCALAR_LIST: SynthesizedAggregateNode =
        N::Dynamic(SynthesizedDynamicSet::Alternatives(&[
            N::nullary(R::ListNil),
            N::Fixed {
                role: R::ListCons,
                children: &[
                    N::native_int(),
                    N::RepeatedAggregateLink { class: BoundaryClass::Constructor },
                ],
            },
        ]));
    // `bytes_decode`: Err InvalidUtf8, or Ok of the decoded String.
    const DECODED: SynthesizedAggregateNode =
        N::Dynamic(SynthesizedDynamicSet::Alternatives(&[
            N::Fixed { role: R::ResultErr, children: &[N::nullary(R::Utf8Invalid)] },
            N::Fixed {
                role: R::ResultOk,
                children: &[N::HostResponseReferent { class: BoundaryClass::String }],
            },
        ]));
    // `bytes_slice`: None, or Some of the octets it copied.
    const SLICED: SynthesizedAggregateNode =
        N::Dynamic(SynthesizedDynamicSet::Alternatives(&[
            N::nullary(R::OptionNone),
            N::Fixed {
                role: R::OptionSome,
                children: &[N::HostResponseReferent { class: BoundaryClass::Bytes }],
            },
        ]));
    let RuntimeExpr::PrimitiveCall { primitive, .. } = expr else {
        return None;
    };
    match primitive.symbol.as_str() {
        // A Char is carried as its scalar, so both lists are lists of Int.
        "bytes_to_list" | "string_to_list_char" => Some(SCALAR_LIST),
        "bytes_decode" => Some(DECODED),
        "bytes_slice" => Some(SLICED),
        _ => None,
    }
}

/// The two synthesized aggregate trees of one host operation.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(in crate::cranelift_backend::planning::static_transition) struct SynthesizedHostResultTree {
    pub(in crate::cranelift_backend::planning::static_transition) error: SynthesizedAggregateNode,
    pub(in crate::cranelift_backend::planning::static_transition) ok: SynthesizedAggregateNode,
}
impl SynthesizedHostResultTree {
    pub(in crate::cranelift_backend::planning::static_transition) fn node(&self, root: SynthesizedAggregateRoot) -> SynthesizedAggregateNode {
        match root {
            SynthesizedAggregateRoot::HostResultError => self.error,
            SynthesizedAggregateRoot::HostResultOk => self.ok,
            // Environment records are derived from source call-input results,
            // not from a host operation's synthesized tree. Returning the
            // absent node keeps the host-tree resolver fail-closed if the two
            // domains are ever accidentally mixed.
            SynthesizedAggregateRoot::UnitBoundaryEnvironment
            | SynthesizedAggregateRoot::CheckedIhCapturedEnvironment
            | SynthesizedAggregateRoot::BoundaryClosureEnvironment
            | SynthesizedAggregateRoot::RecursivePositionResidual
            | SynthesizedAggregateRoot::ClosureArgumentFlow
            | SynthesizedAggregateRoot::PrimitiveResult
            | SynthesizedAggregateRoot::KContextUnitAnswerRet => {
                SynthesizedAggregateNode::Absent
            }
        }
    }
}
/// Collect the site-bound operand ordinals named anywhere under one
/// compiler-synthesized result node.
///
/// This walks the same closed recipe that plans aggregate children. It is not
/// a second operation table: adding or removing a `SiteOperand` in the recipe
/// changes both the planned child relation and this population together.
pub(in crate::cranelift_backend::planning::static_transition) fn collect_site_operand_ordinals(node: SynthesizedAggregateNode, ordinals: &mut BTreeSet<u32>) {
    match node {
        SynthesizedAggregateNode::Fixed { children, .. } => {
            for child in children {
                collect_site_operand_ordinals(*child, ordinals);
            }
        }
        SynthesizedAggregateNode::Dynamic(SynthesizedDynamicSet::Alternatives(alternatives)) => {
            for alternative in alternatives {
                collect_site_operand_ordinals(*alternative, ordinals);
            }
        }
        // The closed IOError alternatives contain only scalar payloads. They
        // cannot introduce a site operand behind this dynamic node.
        // ⛔ A capture word is NOT a site operand, and this arm states that
        // rather than inheriting it. The two name different operand vectors --
        // an effect seat's `args` versus the continuation envelope's ruled
        // WorkerCapture run -- so a capture contributes no ordinal to a
        // population that indexes the seat's arguments. Folding it in here
        // would claim the seat supplies an argument it does not have.
        SynthesizedAggregateNode::WorkerCaptureOperand(_)
        | SynthesizedAggregateNode::CheckedIhEntryInput { .. }
        | SynthesizedAggregateNode::HostResponseReferent { .. }
        | SynthesizedAggregateNode::ReplyMintedResource
        | SynthesizedAggregateNode::ReplyMintedCapability
        | SynthesizedAggregateNode::RepeatedAggregateLink { .. }
        | SynthesizedAggregateNode::Dynamic(SynthesizedDynamicSet::IoErrors)
        | SynthesizedAggregateNode::Scalar { .. }
        | SynthesizedAggregateNode::Absent => {}
        SynthesizedAggregateNode::SiteOperand(index) => {
            ordinals.insert(index);
        }
    }
}
/// What a path walk arrived at.
///
/// The `IOError` alternatives are not nodes in the static tree — they are
/// minted from the process symbol inventory — so a walk that reaches one
/// reports its position rather than a node it cannot produce.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum SynthesizedTreeResolution {
    Node(SynthesizedAggregateNode),
    IoErrorAlternative(u32),
}
/// One semantic use the flattening found: a node, and where it sits.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(in crate::cranelift_backend::planning::static_transition) struct FlattenedSynthesizedUse {
    pub(in crate::cranelift_backend::planning::static_transition) path: SynthesizedAggregatePath,
    pub(in crate::cranelift_backend::planning::static_transition) role: SynthesizedConstructorRole,
    pub(in crate::cranelift_backend::planning::static_transition)
        children: &'static [SynthesizedAggregateNode],
}
/// Flatten one operation's trees to every **allocation-reachable** use.
///
/// ⭐ **A dynamic SET is not an allocation; every selected ALTERNATIVE is.**
/// That is the boundary, ruled by the Architect after an earlier spelling drew
/// it at "a `Fixed` node that is not itself a dynamic alternative". That
/// predicate was wrong in a specific way worth recording: it was about *which
/// authority supplies the lane today* (`emit_carrier_dynamic_constructor` read
/// the value-shape disposition) rather than about *what allocates*. An
/// alternative calls `emit_carrier_alloc` exactly as a fixed constructor does —
/// dynamic allocations are measured live — so reconciling one against the tree
/// without interning an occurrence proves only that lowering named the expected
/// schema. It supplies no lifetime record, cannot enter `R`, and cannot satisfy
/// "every event has exactly one record".
///
/// The traversal is therefore total over constructor-valued nodes:
///
/// ```text
/// Fixed(role, children):
///   intern (owner, seat, path, Fixed(role)) with its ordered child model
///   recurse into every aggregate-valued child at path.Field(position)
///
/// Dynamic(Alternatives(alts)):
///   visit each alternative at path.Alternative(index)
///
/// Dynamic(IoErrors):
///   intern each planner-issued role at path.Alternative(index),
///   keyed IoError(role), with that role's exact children
/// ```
///
/// ⛔ Nothing is pruned for want of a role-invariant meet. A node whose child
/// comes from the emission site gets an exact **site-bound** record derived
/// from the seat's own operand authority, or planning fails.
pub(in crate::cranelift_backend::planning::static_transition) fn flatten_allocation_reachable_uses(
    plan: &StaticTransitionPlan<'_>,
    operation: ken_host::HostOpV1,
) -> Vec<FlattenedSynthesizedUse> {
    let tree = host_effect_recipe_tree(operation);
    let io_errors = plan.semantic.synthesized_io_error_roles().len();
    let mut uses = Vec::new();
    for root in [
        SynthesizedAggregateRoot::HostResultError,
        SynthesizedAggregateRoot::HostResultOk,
    ] {
        collect_reachable_uses(
            tree.node(root),
            &SynthesizedAggregatePath::root(root),
            io_errors,
            plan,
            &mut uses,
        );
    }
    uses
}
/// The ordered children of one `IOError` alternative.
///
/// The set is nullary but for its **last** alternative, which carries the
/// decoded payload as a native `Int`. That is the emitter's own shape in
/// `synthesized_io_error_alternatives`, restated here so the record's child
/// model is the one the allocation actually has.
fn io_error_alternative_children(
    index: usize,
    count: usize,
) -> &'static [SynthesizedAggregateNode] {
    const PAYLOAD: &[SynthesizedAggregateNode] = &[SynthesizedAggregateNode::native_int()];
    if count > 0 && index + 1 == count {
        PAYLOAD
    } else {
        &[]
    }
}
/// The flattening's walk. Terminates because the tree is a finite `&'static`
/// value; see [`SynthesizedAggregateNode`] on why it cannot be cyclic.
fn collect_reachable_uses(
    node: SynthesizedAggregateNode,
    path: &SynthesizedAggregatePath,
    io_errors: usize,
    plan: &StaticTransitionPlan<'_>,
    uses: &mut Vec<FlattenedSynthesizedUse>,
) {
    match node {
        SynthesizedAggregateNode::Fixed { role, children } => {
            uses.push(FlattenedSynthesizedUse {
                path: path.clone(),
                role: SynthesizedConstructorRole::Fixed(role),
                children,
            });
            for (position, child) in children.iter().enumerate() {
                collect_reachable_uses(
                    *child,
                    &path.field(position as u32),
                    io_errors,
                    plan,
                    uses,
                );
            }
        }
        // The set is not an allocation. Each alternative is, and each is
        // visited at its own ordered position -- which is what separates the
        // three `ResourceKind` uses and the repeated `IOError` sets.
        SynthesizedAggregateNode::Dynamic(SynthesizedDynamicSet::Alternatives(alternatives)) => {
            for (position, alternative) in alternatives.iter().enumerate() {
                collect_reachable_uses(
                    *alternative,
                    &path.alternative(position as u32),
                    io_errors,
                    plan,
                    uses,
                );
            }
        }
        // The closed `IOError` inventory supplies both the alternative token
        // and the role. The ABI tag remains non-authoritative: the path step is
        // the ordered position, as everywhere else.
        SynthesizedAggregateNode::Dynamic(SynthesizedDynamicSet::IoErrors) => {
            for (position, role) in plan
                .semantic
                .synthesized_io_error_roles()
                .iter()
                .enumerate()
            {
                uses.push(FlattenedSynthesizedUse {
                    path: path.alternative(position as u32),
                    role: SynthesizedConstructorRole::IoError(*role),
                    children: io_error_alternative_children(position, io_errors),
                });
            }
        }
        SynthesizedAggregateNode::Scalar { .. }
        | SynthesizedAggregateNode::SiteOperand(_)
        | SynthesizedAggregateNode::HostResponseReferent { .. }
        | SynthesizedAggregateNode::ReplyMintedResource
        | SynthesizedAggregateNode::ReplyMintedCapability
        | SynthesizedAggregateNode::RepeatedAggregateLink { .. }
        // A capture word is a leaf and, more to the point, is never reachable
        // from a host-effect recipe at all: this walk starts at
        // `host_effect_recipe_tree(operation)`, and no recipe names a capture.
        // The checked-IH child model is built by the issuance site from the
        // unit's own ci<->oi run, not flattened out of an operation tree.
        | SynthesizedAggregateNode::WorkerCaptureOperand(_)
        | SynthesizedAggregateNode::CheckedIhEntryInput { .. }
        | SynthesizedAggregateNode::Absent => {}
    }
}
/// The possible referent owners of one tree node, at one exact effect seat.
///
/// ⚠ Exactness matters here independently of the verdict. These sets are the
/// record's stated evidence, and a set that is merely *sufficient* to reach the
/// right lane is still a false statement about what the child can be.
///
/// ⛔ **There is no "not derivable" answer.** A node whose child comes from the
/// emission site is resolved against that site — the operand is a child
/// occurrence of this very seat, and its lifetime and join representation are
/// already planned. If that evidence cannot be read, planning FAILS. Returning
/// an absence here is what previously pruned four real constructors out of `P`,
/// leaving allocations production emits with no record at all.
pub(in crate::cranelift_backend::planning::static_transition) fn node_referent_owners(
    plan: &StaticTransitionPlan<'_>,
    seat: StaticOriginId,
    node: SynthesizedAggregateNode,
) -> Result<Vec<BoundaryReferentOwner>, CraneliftBackendError> {
    match node {
        // A scalar is NOT `NoReferent` alone. `Int`, `BoundedNat`,
        // `StructuralNat` and `ProcessExitStatus` each have a declared
        // persistent SPILL arm, so a scalar child may be a persistent-store
        // referent. It can never be arena-owned, which is why the lane verdict
        // is the same either way -- and why recording `{NoReferent}` was a
        // false statement that happened not to cost anything yet.
        SynthesizedAggregateNode::Scalar { spill: None, .. } => {
            Ok(vec![BoundaryReferentOwner::NoReferent])
        }
        SynthesizedAggregateNode::Scalar { spill: Some(_), .. } => Ok(vec![
            BoundaryReferentOwner::NoReferent,
            BoundaryReferentOwner::PersistentStore,
        ]),
        SynthesizedAggregateNode::ReplyMintedResource
        | SynthesizedAggregateNode::ReplyMintedCapability => {
            Ok(vec![BoundaryTag::InvocationBorrowed.referent_owner()])
        }
        SynthesizedAggregateNode::HostResponseReferent { .. }
        | SynthesizedAggregateNode::RepeatedAggregateLink { .. } => {
            Ok(vec![BoundaryReferentOwner::PersistentStore])
        }
        // A nested fixed constructor IS a referent, and its owner is
        // determined -- it is the lane its own children select. It is never
        // `NoReferent`, and listing alternatives it cannot take would describe
        // a different node than the one being allocated.
        SynthesizedAggregateNode::Fixed { children, .. } => {
            Ok(vec![fixed_node_selected_owner(plan, seat, children)?])
        }
        // ⭐ A dynamic child is the UNION of its alternatives' selected owners.
        //
        // ⛔ Not `None`, and not a flat `{PersistentStore}` read off the lane
        // `emit_carrier_dynamic_constructor` happens to take. The value at this
        // position is whichever alternative the discriminator selects, so the
        // parent must survive every one of them: a single invocation-capable
        // alternative makes the parent invocation-owned. Answering persistent
        // because the *set* is shaped persistently would allocate the parent
        // over a child that can be shorter-lived than it.
        SynthesizedAggregateNode::Dynamic(set) => {
            let mut owners = BTreeSet::new();
            for alternative in dynamic_alternative_nodes(plan, set) {
                owners.insert(fixed_node_selected_owner_of(plan, seat, alternative)?);
            }
            if owners.is_empty() {
                return Err(planner_error(
                    "a dynamic aggregate child has no alternatives, so its owner set is empty \
                     and would satisfy the escape test vacuously",
                ));
            }
            Ok(owners.into_iter().collect())
        }
        // The seat's own operand. Its evidence is the child occurrence's
        // lifetime narrowed by its join representation -- the same two
        // authorities a source aggregate's children are read through, applied
        // to the exact operand this node names.
        SynthesizedAggregateNode::SiteOperand(index) => {
            site_operand_referent_owners(plan, seat, index)
        }
        // ⛔ A capture word's owners are NOT derivable from this node, so this
        // REFUSES rather than guessing. `SiteOperand` above can answer because
        // the seat's own child occurrence carries the evidence; a capture's
        // evidence is its capture occurrence in the ruled ci<->oi run, which
        // this shape node does not name and this function is not given. The
        // checked-IH issuance derives each child's owners from that occurrence's
        // authority directly. Reaching here means something walked a captured
        // environment down the host-recipe owner path, where the answer would be
        // an invention.
        SynthesizedAggregateNode::WorkerCaptureOperand(_)
        | SynthesizedAggregateNode::CheckedIhEntryInput { .. } => Err(planner_error(
            "a worker-capture operand's referent owners come from its capture occurrence, \
             not from the shape node, so they cannot be derived on the host-recipe path",
        )),
        // ⛔ Never a child. `Absent` marks a host-result arm that builds no
        // aggregate; reaching it as a child means the tree claims an allocation
        // has a child at a position where nothing is built.
        SynthesizedAggregateNode::Absent => Err(planner_error(
            "a synthesized aggregate child is marked absent, so the tree describes an \
             allocation whose operand is not built",
        )),
    }
}
/// The possible owners of the operand one [`SynthesizedAggregateNode::SiteOperand`]
/// names, read from the seat's own child occurrence.
///
/// The index is into the Effect's `args`; its semantic child position is offset
/// by the capability operand, exactly as `lower_process_host_effect` offsets it
/// when it lowers the same operand.
fn site_operand_referent_owners(
    plan: &StaticTransitionPlan<'_>,
    seat: StaticOriginId,
    index: u32,
) -> Result<Vec<BoundaryReferentOwner>, CraneliftBackendError> {
    let occurrence = plan
        .source_occurrences
        .get(seat.0 as usize)
        .and_then(|slot| slot.as_ref())
        .ok_or_else(|| planner_error("synthesized aggregate seat is not an occurrence"))?;
    let RuntimeExpr::Effect { capability, .. } = occurrence.expr else {
        return Err(planner_error(
            "a site-bound synthesized aggregate child names a seat that is not a host effect",
        ));
    };
    let position = usize::from(capability.is_some())
        .checked_add(index as usize)
        .ok_or_else(|| planner_capacity_error("site operand position overflows"))?;
    let authority = occurrence_authority(plan, seat)?;
    let child = authority.children.get(position).ok_or_else(|| {
        planner_error(
            "a site-bound synthesized aggregate child names an operand the seat does not have",
        )
    })?;
    let owners = aggregate_child_referent_owners(plan, child)?;
    if owners.is_empty() {
        return Err(planner_error(
            "a site-bound synthesized aggregate child has no derivable referent owner",
        ));
    }
    Ok(owners)
}
/// The alternative nodes of a dynamic set, as owner derivation must see them.
fn dynamic_alternative_nodes(
    plan: &StaticTransitionPlan<'_>,
    set: SynthesizedDynamicSet,
) -> Vec<SynthesizedAggregateNode> {
    match set {
        SynthesizedDynamicSet::Alternatives(alternatives) => alternatives.to_vec(),
        // Every `IOError` alternative is nullary but the last, which carries an
        // `Int`. Both shapes are enumerated rather than collapsed to the widest,
        // so the union is over the alternatives that actually exist.
        SynthesizedDynamicSet::IoErrors => {
            let count = plan.semantic.synthesized_io_error_roles().len();
            (0..count)
                .map(|index| SynthesizedAggregateNode::Fixed {
                    // The role names an alternative for shape purposes only;
                    // owner derivation never keys on it, only on the children.
                    role: SynthesizedFixedConstructorRole::ResourceHostIo,
                    children: io_error_alternative_children(index, count),
                })
                .collect()
        }
    }
}
/// The exact owner one fixed node's allocation takes, given its children.
///
/// `Wrote` is persistent **because** `PrivateTransferCount` is, which is
/// persistent because neither of its scalar children can be arena-owned. The
/// chain is computed rather than asserted per role, so a verdict cannot
/// disagree with the tree it is supposed to follow.
pub(in crate::cranelift_backend::planning::static_transition) fn fixed_node_selected_owner(
    plan: &StaticTransitionPlan<'_>,
    seat: StaticOriginId,
    children: &'static [SynthesizedAggregateNode],
) -> Result<BoundaryReferentOwner, CraneliftBackendError> {
    let mut escapes = false;
    for child in children {
        if node_referent_owners(plan, seat, *child)?
            .contains(&BoundaryReferentOwner::InvocationArena)
        {
            escapes = true;
        }
    }
    Ok(if escapes {
        BoundaryReferentOwner::InvocationArena
    } else {
        BoundaryReferentOwner::PersistentStore
    })
}
/// [`fixed_node_selected_owner`] for a node rather than a child list.
fn fixed_node_selected_owner_of(
    plan: &StaticTransitionPlan<'_>,
    seat: StaticOriginId,
    node: SynthesizedAggregateNode,
) -> Result<BoundaryReferentOwner, CraneliftBackendError> {
    match node {
        SynthesizedAggregateNode::Fixed { children, .. } => {
            fixed_node_selected_owner(plan, seat, children)
        }
        // None of the leaf/source kinds allocates a constructor alternative.
        // Naming each kind keeps this closed when the node vocabulary grows.
        SynthesizedAggregateNode::Dynamic(_)
        | SynthesizedAggregateNode::Scalar { .. }
        | SynthesizedAggregateNode::SiteOperand(_)
        | SynthesizedAggregateNode::HostResponseReferent { .. }
        | SynthesizedAggregateNode::ReplyMintedResource
        | SynthesizedAggregateNode::ReplyMintedCapability
        | SynthesizedAggregateNode::RepeatedAggregateLink { .. }
        | SynthesizedAggregateNode::WorkerCaptureOperand(_)
        | SynthesizedAggregateNode::CheckedIhEntryInput { .. }
        | SynthesizedAggregateNode::Absent => Err(planner_error(
            "a dynamic aggregate alternative is not a constructor, so it \
             allocates nothing",
        )),
    }
}
/// Source-constructor fields whose empty lexical environment is carried into a
/// generated-unit call.
///
/// The key is derived from source structure on both sides: the direct lexical
/// callee fixes the generated-unit boundary, the call argument fixes the result
/// root, and the closed producer analysis fixes each concrete constructor field.
/// No lowering-order ordinal participates.
/// **`RT-CHECKED-IH-CAPTURED-ENV-SCHEMA` tier 2 -- the schema's DOMAIN, stated
/// as its coordinate source rather than as a proxy for it.**
///
/// Membership in the checked-IH captured-env schema IS the existence of the
/// tier-1 ci<->oi coordinate run. This returns that run when it exists and
/// `None` when it does not, so the issuance below admits exactly the units the
/// coordinates admit -- membership equals coordinate-existence by
/// construction, not by a separate filter that could drift from it.
///
/// Two earlier framings of this domain were both wrong the same way, and both
/// cost a hard stop: first "the UnitBoundaryEnvironment population", then
/// "units with captures". Each named a PROXY. A unit may carry captures and
/// still have no ruled ordered-worker envelope -- the continuation can declare
/// fewer ordinary parameters than the worker has captures -- and then no
/// complete run exists, because the run IS the envelope's nonrecursive
/// prefix. Such a unit is OUTSIDE this schema by construction, exactly as it is
/// invisible to tier 1, which also derives its run from that envelope. "Has
/// captures" over-approximates the domain, and that over-approximation was the
/// whole defect.
///
/// `Err` is reserved for a capture that IS in the run but cannot be sourced --
/// a seed capture. That is a refusal, not an absence, and it must not be
/// confused with being out of domain.
impl StaticTransitionPlan<'_> {
    /// The one checked-IH record a fixture plans, for tests that must drive the
    /// lowering-side reconcile arm with real planner coordinates.
    #[cfg(test)]
    pub(in crate::cranelift_backend) fn checked_ih_record_for_test(
        &self,
    ) -> Option<(ContinuationEmissionOwner, StaticOriginId, Vec<StaticOriginId>)> {
        self.aggregate_ownership.iter().find_map(|record| {
            let AggregateOccurrenceProducer::SynthesizedUse {
                owner,
                seat,
                role: SynthesizedAggregateRole::CheckedIhCapturedEnvironment,
                ..
            } = record.producer
            else {
                return None;
            };
            Some((
                owner,
                seat,
                record
                    .children
                    .iter()
                    .filter_map(|child| child.origin)
                    .collect(),
            ))
        })
    }

    /// The exact planned aggregate record for a checked-IH captured
    /// environment.
    ///
    /// The full key is the emission owner plus the closure occurrence that
    /// serves as this population's seat. Absence is a refusal: a functional IH
    /// with no issued environment record has no admitted value to carry.
    pub(in crate::cranelift_backend) fn checked_ih_captured_environment_record(
        &self,
        owner: ContinuationEmissionOwner,
        seat: StaticOriginId,
    ) -> Result<&PlannedAggregateOwnership, CraneliftBackendError> {
        let path = SynthesizedAggregatePath::root(
            SynthesizedAggregateRoot::CheckedIhCapturedEnvironment,
        );
        self.synthesized_aggregate_record(
            owner,
            seat,
            &path,
            SynthesizedAggregateRole::CheckedIhCapturedEnvironment,
        )
        .map_err(|_| {
            let available = self
                .aggregate_ownership
                .iter()
                .filter_map(|record| match &record.producer {
                    AggregateOccurrenceProducer::SynthesizedUse {
                        owner,
                        seat,
                        role: SynthesizedAggregateRole::CheckedIhCapturedEnvironment,
                        ..
                    } => Some((*owner, *seat)),
                    AggregateOccurrenceProducer::Source(_)
                    | AggregateOccurrenceProducer::SynthesizedUse { .. } => None,
                })
                .collect::<Vec<_>>();
            planner_error(format!(
                "no checked-IH captured-environment record exists for owner {owner:?} and \
                 closure seat {seat:?}; available checked-IH records are {available:?}"
            ))
        })
    }

    /// Resolve the compile-time code identity and positional captured
    /// environment for one exact lexical-closure occurrence.
    ///
    /// Absence preserves the ordinary refusal. A present descriptor joins the
    /// source occurrence with the independently issued ownership record before
    /// lowering can replace the closure crossing by an environment crossing.
    pub(in crate::cranelift_backend) fn boundary_closure_environment(
        &self,
        owner: ContinuationEmissionOwner,
        seat: StaticOriginId,
    ) -> Result<Option<BoundaryClosureEnvironment>, CraneliftBackendError> {
        let mut records = self.aggregate_ownership.with_producer(
            &AggregateOccurrenceProducer::SynthesizedUse {
                owner,
                seat,
                path: SynthesizedAggregatePath::root(
                    SynthesizedAggregateRoot::BoundaryClosureEnvironment,
                ),
                role: SynthesizedAggregateRole::BoundaryClosureEnvironment,
            },
        );
        let Some(record) = records.next() else {
            return Ok(None);
        };
        if records.next().is_some() {
            return Err(planner_error(
                "two boundary closure environments name one emission owner and source seat",
            ));
        }
        let RuntimeExpr::LexicalClosure {
            captures, params, ..
        } = self.planned_occurrence_expr(seat)?
        else {
            return Err(planner_error(
                "a boundary closure environment record names a non-lexical-closure source seat",
            ));
        };
        let _ = captures;
        let body_origin = self.semantic.child_origin(seat, 0)?;
        let (worker, capture_words) = self.closure_capture_words_and_worker(owner, seat)?;
        if record.shape != PlannedAggregateShape::Constructor
            || record.children.len() != capture_words.len()
            || record
                .children
                .iter()
                .zip(&capture_words)
                .enumerate()
                .any(|(ordinal, (child, word))| {
                    child.position as usize != ordinal
                        || match word {
                            super::continuations::ClosureCaptureWord::Occurrence(origin) => {
                                child.origin != Some(*origin)
                            }
                            super::continuations::ClosureCaptureWord::StaticArgumentRun { .. } => {
                                child.origin.is_some()
                            }
                        }
                })
        {
            return Err(planner_error(
                "a boundary closure environment record disagrees with its source capture run",
            ));
        }
        Ok(Some(BoundaryClosureEnvironment {
            owner,
            seat,
            body_origin,
            params: params.clone(),
            capture_words,
            worker,
            record: record.id,
        }))
    }

    /// [`CallView::boundary_closure_crossing_environment`] for one question alone.
    pub(in crate::cranelift_backend) fn boundary_closure_crossing_environment(
        &self,
        owner: ContinuationEmissionOwner,
        seat: StaticOriginId,
    ) -> Result<Option<BoundaryClosureEnvironment>, CraneliftBackendError> {
        CallView::for_one_question(self).boundary_closure_crossing_environment(owner, seat)
    }
}

impl CallView<'_, '_> {
    /// Resolve an environment descriptor only under one of M4's exact crossing
    /// proofs.
    ///
    /// The original arm is unchanged: the exact owner returns a value graph
    /// structurally containing this closure occurrence. The bind-continuation
    /// arm proves an exact recursive response field. The retained-result arm
    /// consumes an already-issued continuation result edge whose emission owner,
    /// result constructor, recursive field, closure occurrence, body, and
    /// capture run all agree with this descriptor. Everything else remains on
    /// the ordinary closure refusal route.
    fn boundary_closure_crossing_environment(
        &self,
        owner: ContinuationEmissionOwner,
        seat: StaticOriginId,
    ) -> Result<Option<BoundaryClosureEnvironment>, CraneliftBackendError> {
        let plan = self.plan();
        let RuntimeExpr::LexicalClosure { captures, .. } =
            plan.planned_occurrence_expr(seat)?
        else {
            return Ok(None);
        };
        // Capture words: only the literal's emptiness is read here, and a
        // capturing worker's literal has at least its static slot.
        // M4's checked continuations carry a real positional environment. A
        // capture-free source closure remains in the generic refusal population
        // guarded by `a_closure_stored_as_constructor_data_cannot_cross_a_unit_boundary`.
        if captures.is_empty() {
            return Ok(None);
        }
        // An emission replaced by closure-argument specializations owns no
        // crossing environment of its own: the specializations own it. This is
        // the owner validator's refusal for a family read before the validator
        // runs. It is applied after the result-proof arm, which raises the
        // continuation side's own refusal for a proof the replaced owner still
        // emits; every other read of a replaced owner refuses here.
        let replaced_owner = match plan.continuation_emission_root(owner)? {
            ContinuationEmissionOwner::Predeclared(id) => {
                let refusal = plan.excluded_closure_argument_owner(id)?;
                #[cfg(feature = "px8-ds-test-support")]
                if refusal.is_some() {
                    super::closure_arguments::record_boundary_environment_owner_refusal(owner, id, seat);
                }
                refusal
            }
            ContinuationEmissionOwner::Fusion(_) | ContinuationEmissionOwner::ClosureArgument(_) => None,
            ContinuationEmissionOwner::Specialization(_) => {
                return Err(planner_error("a continuation emission root is a generated context"));
            }
        };
        let environment = plan.boundary_closure_environment(owner, seat)?;
        // Independent result-edge and bind-response arms. A result proof which
        // names this exact environment is fail-closed: disagreement in any
        // joined relation is an error, never permission to try the weaker arms.
        let environment = match (replaced_owner, environment) {
            (Some(refusal), environment) => {
                let proof = match environment.as_ref() {
                    Some(environment) => boundary_continuation_result_proof_for_environment(plan, environment)?,
                    None => None,
                };
                if let (Some(environment), Some(proof)) = (environment.as_ref(), proof.as_ref()) {
                    boundary_continuation_result_authorization(self, environment, Some(proof))?;
                }
                #[cfg(feature = "px8-ds-test-support")]
                super::closure_arguments::record_closure_argument_owner_refusal(
                    super::closure_arguments::ClosureArgumentOwnerFamily::RecursiveResidualDispositions,
                );
                return Err(refusal);
            }
            (None, environment) => environment,
        };
        if let Some(environment) = environment.as_ref() {
            let result_proof =
                boundary_continuation_result_proof_for_environment(plan, environment)?;
            #[cfg(feature = "px8-ds-test-support")]
            let suppress_result_authorization =
                RETAINED_RESULT_CLOSURE_PROOF_MUTATION.with(Cell::get)
                    == RetainedResultClosureProofMutation::SuppressResultAuthorizationArm;
            #[cfg(not(feature = "px8-ds-test-support"))]
            let suppress_result_authorization = false;
            if suppress_result_authorization {
                #[cfg(feature = "px8-ds-test-support")]
                RETAINED_RESULT_CLOSURE_PROOF_MUTATION_APPLIED.with(|count| count.set(1));
            } else {
                match boundary_continuation_result_authorization(
                    self,
                    environment,
                    result_proof.as_ref(),
                )? {
                    BoundaryContinuationResultAuthorization::Authorized => {
                        return Ok(Some(environment.clone()));
                    }
                    BoundaryContinuationResultAuthorization::NotApplicable => {}
                }
            }
            // A continuation-result proof claims this environment exclusively.
            // If its exact authorization consumer is absent, neither weaker M4
            // arm may borrow the result-derived record.
            if result_proof.is_some() {
                return Ok(None);
            }
            if boundary_bind_continuation_is_authorized(self, environment)? {
                return Ok(Some(environment.clone()));
            }
        }
        // Original result-value-containment arm, preserved as its own complete
        // authorization proof.
        if boundary_closure_owner_returns_seat(plan, owner, seat)? {
            return Ok(environment);
        }
        Ok(None)
    }
}

impl StaticTransitionPlan<'_> {
    /// Resolve the descriptor behind one planner-issued positional environment
    /// identity. The record itself supplies owner and seat; no body lookup or
    /// same-shaped search is accepted from lowering.
    pub(in crate::cranelift_backend) fn boundary_closure_environment_by_record(
        &self,
        record: AggregateOccurrenceId,
    ) -> Result<BoundaryClosureEnvironment, CraneliftBackendError> {
        let record_view = self.aggregate_record_view(record)?;
        let AggregateOccurrenceProducer::SynthesizedUse {
            owner,
            seat,
            path,
            role: SynthesizedAggregateRole::BoundaryClosureEnvironment,
        } = record_view.producer()
        else {
            return Err(planner_error(
                "a boundary closure capsule names an aggregate record from another role",
            ));
        };
        if path.root != SynthesizedAggregateRoot::BoundaryClosureEnvironment
            || !path.steps.is_empty()
        {
            return Err(planner_error(
                "a boundary closure capsule names a non-root environment path",
            ));
        }
        let environment = self
            .boundary_closure_environment(*owner, *seat)?
            .ok_or_else(|| {
                planner_error(
                    "a boundary closure capsule's environment record has no descriptor",
                )
            })?;
        if environment.record != record {
            return Err(planner_error(
                "a boundary closure capsule resolved a different environment record",
            ));
        }
        Ok(environment)
    }

    /// Resolve a positional environment only when its exact record also proves
    /// the bind-continuation authorization arm.
    ///
    /// This is consumed at the ordinary one-way carrier producer, where a bind
    /// response crosses outside the generated-unit result route. Returning
    /// `None` preserves the generic closure refusal; there is no record-only or
    /// body-only fallback.
    pub(in crate::cranelift_backend) fn boundary_bind_continuation_environment_by_record(
        &self,
        record: AggregateOccurrenceId,
    ) -> Result<Option<BoundaryClosureEnvironment>, CraneliftBackendError> {
        let environment = self.boundary_closure_environment_by_record(record)?;
        if boundary_bind_continuation_is_authorized(&CallView::for_one_question(self), &environment)? {
            Ok(Some(environment))
        } else {
            Ok(None)
        }
    }

    /// Resolve a direct predeclared unit result's boundary closure descriptor.
    /// The owner comes from the seat's function membership, never from the
    /// caller or from a body-identity search.
    pub(in crate::cranelift_backend) fn predeclared_boundary_closure_environment(
        &self,
        seat: StaticOriginId,
    ) -> Result<Option<BoundaryClosureEnvironment>, CraneliftBackendError> {
        let Some(owner) = self.semantic.function_owner(seat)? else {
            return Ok(None);
        };
        self.boundary_closure_environment(ContinuationEmissionOwner::Predeclared(owner), seat)
    }

    /// The boundary closure environment of the closure value a direct call
    /// to `callee` returns from the closure literal at `seat`, keyed by the
    /// emission owner the callee is lowered under
    /// ([`StaticTransitionPlan::abi_unit_emission_owner`]), which is the
    /// owner its emitter keys the same environment by. A closure-argument
    /// unit emits under `ClosureArgument(S)`, where a capturing worker's
    /// environment holds its static runs and names its worker; reading the
    /// body's predeclared owner instead would decode another emission's
    /// environment. Every other call keeps the predeclared owner.
    pub(in crate::cranelift_backend) fn callee_boundary_closure_environment(
        &self,
        callee: Option<PredeclaredFunctionId>,
        seat: StaticOriginId,
    ) -> Result<Option<BoundaryClosureEnvironment>, CraneliftBackendError> {
        if let Some(callee) = callee {
            if let Some(descriptor) = self
                .abi
                .closure_argument_descriptors
                .iter()
                .find(|descriptor| descriptor.function == callee)
            {
                let owner = self.abi_unit_emission_owner(&descriptor.definition, callee)?;
                return self.boundary_closure_environment(owner, seat);
            }
        }
        self.predeclared_boundary_closure_environment(seat)
    }

    /// Resolve one exact two-endpoint checked-IH environment transport.
    ///
    /// The destination tuple is the crossing lowering holds; the source
    /// specialization is the opaque continuation-call identity's target. No
    /// seat-only search is expressible through this accessor. `None` means the
    /// claimed continuation result is ordinary and the existing path remains.
    pub(in crate::cranelift_backend) fn checked_ih_environment_transport(
        &self,
        destination_owner: ContinuationEmissionOwner,
        destination_construct_origin: StaticOriginId,
        recursive_position: u32,
        source_specialization: ContinuationSpecializationId,
    ) -> Result<Option<&CheckedIhEnvironmentTransport>, CraneliftBackendError> {
        let source_owner = ContinuationEmissionOwner::Specialization(source_specialization);
        let mut matched = self
            .checked_ih_environment_transports
            .iter()
            .filter(|transport| {
                transport.source_owner == source_owner
                    && transport.source_specialization == source_specialization
                    && transport.source_call_identity.target() == source_specialization
                    && transport.destination_owner == destination_owner
                    && transport.destination_construct_origin == destination_construct_origin
                    && transport.recursive_position == recursive_position
            });
        let Some(transport) = matched.next() else {
            return Ok(None);
        };
        if matched.next().is_some() {
            return Err(planner_error(
                "two checked-IH environment transports name one source and destination edge",
            ));
        }
        let source_record = self
            .aggregate_ownership
            .get(transport.source_record.0 as usize)
            .ok_or_else(|| {
                planner_error("a checked-IH transport names an unknown source record")
            })?;
        if !matches!(
            source_record.producer,
            AggregateOccurrenceProducer::SynthesizedUse {
                owner,
                seat,
                role: SynthesizedAggregateRole::CheckedIhCapturedEnvironment,
                ..
            } if owner == transport.source_owner && seat == transport.seat
        ) || source_record.meet != transport.source_lifetime
            || transport.source_lifetime > transport.destination_lifetime
        {
            return Err(planner_error(
                "a checked-IH transport no longer agrees with its force record or lifetime dominance proof",
            ));
        }
        if !checked_ih_escape_subtree_contains(
            self,
            transport.destination_body_origin,
            transport.source_result_origin,
        )? || !checked_ih_escape_subtree_contains(
            self,
            transport.destination_body_origin,
            transport.destination_construct_origin,
        )? {
            return Err(planner_error(
                "a checked-IH transport destination no longer contains both the source result and crossing constructor",
            ));
        }
        Ok(Some(transport))
    }

    pub(in crate::cranelift_backend) fn checked_ih_environment_transport_source_identities(
        &self,
    ) -> BTreeSet<ContinuationCallIdentity> {
        self.checked_ih_environment_transports
            .iter()
            .map(|transport| transport.source_call_identity.clone())
            .collect()
    }

    /// The one owner whose generated code emits this K call. A checked-IH
    /// environment transport relocates the call into its destination owner;
    /// every other call is emitted by the owner that planned it. A placement
    /// consumer reads this and never `emission_owner()` alone.
    pub(in crate::cranelift_backend) fn k_emission_placement(
        &self,
        identity: &ContinuationCallIdentity,
    ) -> Result<ContinuationEmissionOwner, CraneliftBackendError> {
        Ok(self.k_call_placement(identity)?.emission_owner())
    }

    pub(in crate::cranelift_backend) fn k_call_placement(
        &self,
        identity: &ContinuationCallIdentity,
    ) -> Result<KCallPlacement, CraneliftBackendError> {
        self.k_call_placements.get(identity).copied().ok_or_else(||
            planner_error("a causal K call has no recorded emission placement"))
    }

    /// Whether `identity`'s recorded placement is a transport into a unit
    /// `emitter` is, or is emitted from inside of. The placed copy binds and
    /// emits the call although another function planned it. `false` before the
    /// placements are recorded.
    pub(in crate::cranelift_backend::planning::static_transition) fn k_call_is_placed_under(
        &self,
        identity: &ContinuationCallIdentity,
        emitter: Option<ContinuationEmissionOwner>,
    ) -> Result<bool, CraneliftBackendError> {
        match (self.k_call_placements.get(identity), emitter) {
            (
                Some(KCallPlacement::Transported {
                    destination_unit, ..
                }),
                Some(emitter),
            ) => self.continuation_emission_chain_contains(
                emitter,
                ContinuationEmissionOwner::Specialization(*destination_unit),
            ),
            _ => Ok(false),
        }
    }

    pub(in crate::cranelift_backend) fn checked_ih_environment_transport_source(
        &self,
        identity: &ContinuationCallIdentity,
    ) -> Option<&CheckedIhEnvironmentTransport> {
        self.checked_ih_environment_transports
            .iter()
            .find(|transport| &transport.source_call_identity == identity)
    }

    /// Resolve an invocation through its exact source set before a reader
    /// dispatches on the label. A partial or foreign set is not authority.
    pub(in crate::cranelift_backend) fn resolve_checked_ih_environment_transports_for_invocation(
        &self,
        destination_owner: ContinuationEmissionOwner,
        worker_body_origin: Option<StaticOriginId>,
        continuation_origin: StaticOriginId,
        recursive_position: u32,
    ) -> Result<Option<CheckedIhTransportResolution<'_>>, CraneliftBackendError> {
        let matched = self.checked_ih_environment_transports.iter().filter(|transport| {
            transport.destination_owner == destination_owner
                && worker_body_origin
                    .is_none_or(|body| transport.source_worker_body_origin == body)
                && transport.source_continuation_origin == continuation_origin
                && transport.source_recursive_position == recursive_position
        }).collect::<Vec<_>>();
        match matched.as_slice() {
            [] => Ok(None),
            [transport] => {
                // With no body to refine by, a lone match that belongs to an
                // issued set is a partial set: the slot label may name another
                // member.
                if worker_body_origin.is_none()
                    && self
                        .producer_alternative_set_of(&transport.source_call_identity)?
                        .is_some()
                {
                    return Err(planner_error(
                        "an unrefined checked-IH invocation reaches one member of an issued producer alternative set",
                    ));
                }
                Ok(Some(CheckedIhTransportResolution::Single(transport)))
            }
            _ => {
                let identities = matched.iter()
                    .map(|transport| &transport.source_call_identity)
                    .collect::<Vec<_>>();
                let ProducerResultResolution::Alternatives(set) =
                    self.resolve_producer_alternative_members(&identities)? else {
                    return Err(planner_error(
                        "one checked-IH invocation resolves more than one authorized environment transport",
                    ));
                };
                let members = set.members.iter().map(|member| {
                    let mut hits = matched.iter()
                        .filter(|transport| &transport.source_call_identity == member);
                    match (hits.next(), hits.next()) {
                        (Some(transport), None) => Ok(*transport),
                        _ => Err(planner_error(
                            "an alternative member has no exact checked-IH environment transport",
                        )),
                    }
                }).collect::<Result<Vec<_>, _>>()?;
                if members.iter().zip(&set.members).any(|(transport, member)| {
                    transport.destination_construct_origin != member.producer_construct_origin()
                }) {
                    return Err(planner_error(
                        "an alternative member's destination construct differs from its issued source construct",
                    ));
                }
                let bodies = members.iter()
                    .map(|transport| transport.source_worker_body_origin)
                    .collect::<BTreeSet<_>>();
                if bodies.len() != members.len() {
                    return Err(planner_error(
                        "two alternative members share one checked-IH worker body",
                    ));
                }
                Ok(Some(CheckedIhTransportResolution::Alternatives { set, members }))
            }
        }
    }

    /// Give the plan's one checked-IH transport another reader and body.
    #[cfg(test)]
    pub(in crate::cranelift_backend) fn retarget_checked_ih_transport_for_test(
        &mut self,
        reader: ContinuationEmissionOwner,
        body: StaticOriginId,
    ) {
        let [transport] = self.checked_ih_environment_transports.as_mut_slice() else {
            panic!("the plan has one checked-IH transport")
        };
        transport.destination_owner = reader;
        transport.source_worker_body_origin = body;
    }

    /// Make the residual that `context` decodes a member of no planned slot.
    #[cfg(test)]
    pub(in crate::cranelift_backend) fn move_bound_residual_off_its_slot_for_test(
        &mut self,
        context: super::ContinuationContextId,
    ) {
        let mut moved = 0;
        for entry in &mut self.recursive_residual_dispositions {
            if entry.context == context {
                entry.specialization = ContinuationSpecializationId(u32::MAX);
                moved += 1;
            }
        }
        assert_eq!(moved, 1, "one residual is bound to {context:?}");
    }

    /// Ask the unrefined question of each issued set's transports, exactly and
    /// with one transport changed. This runs only inside the test-support
    /// observation window, and it restores the transports before it returns.
    #[cfg(feature = "px8-ds-test-support")]
    pub(in crate::cranelift_backend::planning::static_transition) fn record_checked_ih_transport_reader_negatives(
        &mut self,
    ) {
        use super::alternatives as readers;
        if !readers::producer_alternative_reader_negatives_active() {
            return;
        }
        let exact = self.checked_ih_environment_transports.clone();
        for set in self.producer_alternative_sets.clone() {
            let Some(index) = exact
                .iter()
                .position(|transport| set.members.contains(&transport.source_call_identity))
            else {
                continue;
            };
            let probe = exact[index].clone();
            let resolve = |plan: &Self| {
                plan.resolve_checked_ih_environment_transports_for_invocation(
                    probe.destination_owner,
                    None,
                    probe.source_continuation_origin,
                    probe.source_recursive_position,
                )
                .map(|resolution| match resolution {
                    Some(CheckedIhTransportResolution::Alternatives { members, .. }) => members
                        .into_iter()
                        .map(|transport| transport.source_call_identity.clone())
                        .collect::<Vec<_>>(),
                    Some(CheckedIhTransportResolution::Single(transport)) => {
                        vec![transport.source_call_identity.clone()]
                    }
                    None => Vec::new(),
                })
                .map_err(|error| error.to_string())
            };
            let exact_resolves_every_member =
                resolve(self).is_ok_and(|found| found == set.members);
            self.checked_ih_environment_transports.remove(index);
            let dropped_transport_refusal = resolve(self).err();
            self.checked_ih_environment_transports = exact.clone();
            self.checked_ih_environment_transports[index].source_call_identity =
                set.foreign_test_member();
            let foreign_transport_refusal = resolve(self).err();
            self.checked_ih_environment_transports = exact.clone();
            readers::record_checked_ih_transport_reader_negative(
                &set,
                readers::CheckedIhTransportReaderNegativeObservation {
                    exact_resolves_every_member,
                    dropped_transport_refusal,
                    foreign_transport_refusal,
                },
            );
        }
    }

    /// Resolve an invocation whose exact worker body is known. An invocation
    /// without one may reach a whole issued alternative set, so it reads
    /// [`Self::resolve_checked_ih_environment_transports_for_invocation`].
    pub(in crate::cranelift_backend) fn checked_ih_environment_transport_for_invocation(
        &self,
        destination_owner: ContinuationEmissionOwner,
        worker_body_origin: StaticOriginId,
        continuation_origin: StaticOriginId,
        recursive_position: u32,
    ) -> Result<Option<&CheckedIhEnvironmentTransport>, CraneliftBackendError> {
        let mut matched = self
            .checked_ih_environment_transports
            .iter()
            .filter(|transport| {
                transport.destination_owner == destination_owner
                    && transport.source_worker_body_origin == worker_body_origin
                    && transport.source_continuation_origin == continuation_origin
                    && transport.source_recursive_position == recursive_position
            });
        let Some(transport) = matched.next() else {
            return Ok(None);
        };
        if matched.next().is_some() {
            return Err(planner_error(
                "one checked-IH invocation resolves more than one authorized environment transport",
            ));
        }
        Ok(Some(transport))
    }

    /// Resolve one existing captured continuation capability at one exact
    /// descendant checked invocation.
    ///
    /// The source call identity and the full descendant coordinate are the
    /// key. `worker_body_origin` may refine that coordinate, but its absence
    /// never authorizes a candidate or first match: ambiguity still refuses.
    pub(in crate::cranelift_backend) fn checked_ih_continuation_inheritance_for_invocation(
        &self,
        source_call_identity: &ContinuationCallIdentity,
        destination_owner: ContinuationEmissionOwner,
        worker_body_origin: Option<StaticOriginId>,
        continuation_origin: StaticOriginId,
        recursive_position: u32,
    ) -> Result<Option<CheckedIhContinuationInheritanceView<'_>>, CraneliftBackendError> {
        let mut matched = self
            .checked_ih_continuation_inheritances
            .iter()
            .filter(|inheritance| {
                &inheritance.transport.source_call_identity == source_call_identity
                    && inheritance.capability.destination_owner == destination_owner
                    && worker_body_origin
                        .is_none_or(|body| inheritance.capability.destination_body_origin == body)
                    && inheritance
                        .capability
                        .self_resumption_steps
                        .last()
                        .is_some_and(|step| {
                            step.callee_binding
                                == (CheckedIhBinding {
                                    frame_origin: continuation_origin,
                                    recursive_position,
                                })
                        })
            });
        let Some(inheritance) = matched.next() else {
            return Ok(None);
        };
        if matched.next().is_some() {
            return Err(planner_error(
                "one transport/call identity and descendant invocation coordinate resolve more than one continuation inheritance",
            ));
        }
        Ok(Some(CheckedIhContinuationInheritanceView {
            transport: &inheritance.transport,
            capability: &inheritance.capability,
            fresh_result_destination: &inheritance.fresh_result_destination,
        }))
    }

    pub(in crate::cranelift_backend) fn checked_ih_environment_transport_at(
        &self,
        destination_owner: ContinuationEmissionOwner,
        destination_construct_origin: StaticOriginId,
    ) -> Result<Option<&CheckedIhEnvironmentTransport>, CraneliftBackendError> {
        let mut matched = self
            .checked_ih_environment_transports
            .iter()
            .filter(|transport| {
                transport.destination_owner == destination_owner
                    && transport.destination_construct_origin == destination_construct_origin
            });
        let Some(transport) = matched.next() else {
            return Ok(None);
        };
        if matched.next().is_some() {
            return Err(planner_error(
                "one terminal checked-IH crossing has more than one authorized transport; one result cannot substitute two environments",
            ));
        }
        // A rest that is not built takes no environment.
        if self.field_is_unbuilt(
            destination_construct_origin,
            transport.recursive_position() as usize,
        ) {
            return Ok(None);
        }
        Ok(Some(transport))
    }

    pub(in crate::cranelift_backend) fn checked_ih_environment_transports_owned_by(
        &self,
        destination_owner: ContinuationEmissionOwner,
    ) -> Vec<&CheckedIhEnvironmentTransport> {
        self.checked_ih_environment_transports
            .iter()
            .filter(|transport| transport.destination_owner == destination_owner)
            .collect()
    }

    /// The capture occurrence the ruled run places at `ordinal`, for one
    /// checked-IH captured-environment record.
    ///
    /// ⛔ This is the THIRD party in the reconcile cross-check, and that is the
    /// whole reason it exists. The declared child model says "position i is
    /// capture word i" -- a compile-time positional contract carrying no
    /// occurrence. The emitter states which occurrence it actually put there.
    /// This resolves what the PLAN's ci<->oi run says belongs there. Comparing
    /// the emitter's answer against this one is an actual-versus-declared
    /// check between two independent sources; deriving the expectation from
    /// the emitter's own operand instead would make the comparison free.
    ///
    /// Fails closed: an unknown (owner, seat) or a position the run does not
    /// carry is a refusal, never a default.
    pub(in crate::cranelift_backend) fn checked_ih_capture_origin(
        &self,
        owner: ContinuationEmissionOwner,
        seat: StaticOriginId,
        ordinal: u32,
    ) -> Result<StaticOriginId, CraneliftBackendError> {
        let record = self
            .aggregate_ownership
            .iter()
            .find(|record| {
                matches!(
                    record.producer,
                    AggregateOccurrenceProducer::SynthesizedUse {
                        owner: record_owner,
                        seat: record_seat,
                        role: SynthesizedAggregateRole::CheckedIhCapturedEnvironment,
                        ..
                    } if record_owner == owner && record_seat == seat
                )
            })
            .ok_or_else(|| {
                planner_error(
                    "no checked-IH captured-environment record is planned for this owner and \
                     seat, so a capture operand cannot be reconciled against its ruled run",
                )
            })?;
        let capture_count = record.declared_children.as_deref()
            .ok_or_else(|| planner_error("a checked-IH environment has no declared children"))?
            .iter().take_while(|node| matches!(node, SynthesizedAggregateNode::WorkerCaptureOperand(_)))
            .count();
        if ordinal as usize >= capture_count {
            return Err(planner_error("a checked-IH capture ordinal names an entry input, not a worker capture"));
        }
        let child = record
            .children
            .iter()
            .find(|child| child.position == ordinal)
            .ok_or_else(|| {
                planner_error(format!(
                    "the checked-IH captured environment's ruled run has no capture at \
                     position {ordinal}"
                ))
            })?;
        child.origin.ok_or_else(|| {
            planner_error(
                "a checked-IH capture child carries no source occurrence, so there is nothing \
                 to reconcile the emitter's operand against",
            )
        })
    }

    /// The planned run coordinate `(argument, word, slot)` of a checked-IH
    /// capture that is a static argument run word, read from the ruled run the
    /// record was issued from. Fails closed on an unknown (owner, seat), on a
    /// position holding an occurrence child, and on zero or several issuing
    /// runs.
    pub(in crate::cranelift_backend) fn checked_ih_capture_run_coordinate(
        &self,
        owner: ContinuationEmissionOwner,
        seat: StaticOriginId,
        ordinal: u32,
    ) -> Result<(u32, u32, u32, StaticOriginId), CraneliftBackendError> {
        let record = self.checked_ih_captured_environment_record(owner, seat)?;
        let child = record
            .children
            .iter()
            .find(|child| child.position == ordinal)
            .ok_or_else(|| planner_error(format!(
                "the checked-IH captured environment's ruled run has no capture at position {ordinal}"
            )))?;
        if child.origin.is_some() {
            return Err(planner_error(
                "a checked-IH capture with a source occurrence was reconciled as a static argument run word",
            ));
        }
        let emissions = checked_ih_force_emissions(self)?;
        let mut runs = emissions
            .iter()
            .filter(|(key, (_, owners))| key.seat == seat && owners.contains(&owner))
            .map(|(_, (run, _))| run);
        let (Some(run), None) = (runs.next(), runs.next()) else {
            return Err(planner_error(
                "a checked-IH run word's owner and seat are not forced by exactly one ruled run",
            ));
        };
        match run.get(ordinal as usize) {
            Some((
                planned,
                super::continuations::ClosureCaptureWord::StaticArgumentRun { argument, word, slot, .. },
            )) if *planned == ordinal => {
                // The occurrence the run word's static capture stands at: the
                // seat's literal capture `slot`, at child position `1 + slot`.
                // This is the occurrence the splice names (core.rs
                // `SplicedCaptureWord::Run { origin: capture.static_origin }`
                // over `child_occurrence(parent, 1 + position)`) and the one
                // `closure_capture_slots` reads (`child(argument.position)`).
                let position = slot.checked_add(1).ok_or_else(|| planner_capacity_error(
                    "a checked-IH run word's capture slot exhausts the child position space",
                ))?;
                let transfer_origin = occurrence_authority(self, seat)?
                    .children
                    .iter()
                    .find(|child| child.position == position)
                    .map(|child| child.origin)
                    .ok_or_else(|| planner_error(
                        "a checked-IH run word's static capture slot has no occurrence authority",
                    ))?;
                Ok((*argument, *word, *slot, transfer_origin))
            }
            _ => Err(planner_error(
                "the ruled run holds no static argument run word at this checked-IH position",
            )),
        }
    }

    /// Compare the call assembler's independently projected WorkerCapture
    /// suffix with the force-materialized environment record in their common
    /// `(ordinal, source occurrence)` frame.
    ///
    /// `Ok(false)` is an ordinary continuation outside this population. Once a
    /// record exists, any short, long, moved or reordered suffix refuses.
    pub(in crate::cranelift_backend) fn validate_checked_ih_capture_suffix(
        &self,
        owner: ContinuationEmissionOwner,
        seat: StaticOriginId,
        suffix: &[(u32, StaticOriginId)],
    ) -> Result<bool, CraneliftBackendError> {
        let Some(record) = self.aggregate_ownership.iter().find(|record| {
            matches!(
                record.producer,
                AggregateOccurrenceProducer::SynthesizedUse {
                    owner: record_owner,
                    seat: record_seat,
                    role: SynthesizedAggregateRole::CheckedIhCapturedEnvironment,
                    ..
                } if record_owner == owner && record_seat == seat
            )
        }) else {
            return Ok(false);
        };
        let capture_count = record.declared_children.as_deref()
            .ok_or_else(|| planner_error("a checked-IH environment has no declared children"))?
            .iter().take_while(|node| matches!(node, SynthesizedAggregateNode::WorkerCaptureOperand(_)))
            .count();
        let planned = record
            .children
            .iter().take(capture_count)
            .map(|child| match child.origin {
                Some(origin) => Ok((child.position, origin)),
                // A static argument run word has no occurrence of its own; it
                // stands at its static capture's, and refuses if the ruled run
                // holds no such word at this position.
                None => self.checked_ih_capture_run_coordinate(owner, seat, child.position)
                    .map(|(_, _, _, origin)| (child.position, origin)),
            })
            .collect::<Result<Vec<_>, _>>()?;
        if planned != suffix {
            return Err(planner_error(format!(
                "the checked-IH environment fields are {planned:?}, but the continuation call's independently assembled WorkerCapture suffix is {suffix:?}"
            )));
        }
        Ok(true)
    }
}

/// The declared positional child model for one unit's capture arity.
///
/// The content at position `i` is fully determined by `i` (`position i names
/// capture word i`), so every unit takes the prefix its arity names of one
/// process-wide run. The run grows by doubling when a unit needs a longer
/// prefix. A run once handed out is never freed or mutated, so every
/// `&'static` prefix already issued stays valid and keeps its content.
///
/// The function never returns a prefix shorter than `arity`: a child model
/// describing fewer captures than the record holds would let every count
/// downstream agree with itself while describing the wrong aggregate. The only
/// arity it refuses is one the `u32` ordinal of `WorkerCaptureOperand` cannot
/// name.
fn positional_capture_declared_children(
    arity: usize,
) -> Result<&'static [SynthesizedAggregateNode], CraneliftBackendError> {
    static RUN: std::sync::Mutex<&'static [SynthesizedAggregateNode]> =
        std::sync::Mutex::new(&[] as &[SynthesizedAggregateNode]);
    if u32::try_from(arity).is_err() {
        return Err(planner_capacity_error(format!(
            "a captured environment has {arity} captures, more than the u32 \
             ordinal space of its positional child model can name"
        )));
    }
    let mut run = RUN
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if run.len() < arity {
        let length = arity
            .max(run.len().saturating_mul(2))
            .max(64)
            .min(u32::MAX as usize);
        let grown = (0..length)
            .map(|position| SynthesizedAggregateNode::WorkerCaptureOperand(position as u32))
            .collect::<Vec<_>>();
        *run = Box::leak(grown.into_boxed_slice());
    }
    // Copy the `&'static` slice out of the guard; indexing through the guard
    // would tie the prefix's lifetime to the lock.
    let issued: &'static [SynthesizedAggregateNode] = *run;
    Ok(&issued[..arity])
}

/// Match the verdict row's entry coordinates against this exact force owner.
/// The returned ordinals index only this owner's Capture-slot run.
fn checked_ih_relay_input_ordinals(
    required: &[(u32, ContinuationSourceCoordinate, u32)],
    available: &[(u32, ContinuationSourceCoordinate)],
) -> Result<Vec<u32>, CraneliftBackendError> {
    required.iter().map(|(_, coordinate, _)| {
        available.iter().find(|(_, held)| held == coordinate)
            .map(|(ordinal, _)| *ordinal)
            .ok_or_else(|| planner_error(
                "a relay-resumable checked-IH environment cannot hold its continuation's entry input in this owner",
            ))
    }).collect()
}

/// The worker a checked-IH force edge binds: its closure seat AND, under a
/// closure-argument root, the capturing specialization whose ABI the run is
/// in (Architect `evt_3rwkmfmzfp62t`). The seat alone is the source worker's
/// key, which a capturing worker shares while its capture ABI differs.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(super) struct CheckedIhWorkerKey {
    pub(super) seat: StaticOriginId,
    pub(super) capturing: Option<super::closure_arguments::ClosureArgumentSpecializationId>,
}

fn checked_ih_coordinate_run(
    plan: &StaticTransitionPlan<'_>,
    unit: &super::continuations::ContinuationUnitView<'_>,
) -> Result<Option<(CheckedIhWorkerKey, Vec<(u32, super::continuations::ClosureCaptureWord)>)>, CraneliftBackendError> {
    let _ = plan;
    // ⛔ `Ok(None)` on this line is EXACTLY ONE condition -- the ruled envelope
    // has no nonrecursive prefix -- and the ENVELOPE AUTHORITY decides it, not a
    // predicate re-derived here. Such a unit has no capture-to-ordinary-parameter
    // correspondence, hence no run, hence no record it could have; it is out of
    // the domain, not skipped.
    //
    // ⛔ What stood here was `let Ok(envelope) = unit.ordinary_envelope() else {
    // return Ok(None) }`, which turned EVERY envelope failure into
    // non-membership -- a malformed envelope on a unit that IS in the domain
    // silently issued nothing. That is fail-open, in exactly the direction this
    // slice exists to close, and it was introduced while implementing the fix
    // FOR fail-open. An armed `EnvelopeDefect::SelectionOutOfRange` produced
    // zero records instead of a refusal.
    let Some(envelope) = unit.ruled_ordinary_envelope()? else {
        return Ok(None);
    };
    let mut closure_origin: Option<StaticOriginId> = None;
    let mut run = Vec::new();
    for role in &envelope {
        let ContinuationOrdinaryEnvelopeRole::WorkerCapture {
            ordinal,
            closure_origin: origin,
            source,
            ..
        } = role
        else {
            continue;
        };
        let word = match source {
            ContinuationWorkerCaptureSource::Lexical(sourced) => super::continuations::ClosureCaptureWord::Occurrence(*sourced),
            ContinuationWorkerCaptureSource::StaticArgumentRun { argument, word, slot } => {
                super::continuations::ClosureCaptureWord::StaticArgumentRun {
                    argument: *argument,
                    word: *word,
                    slot: *slot,
                    source: unit.worker_captures().get(*ordinal as usize)
                        .filter(|capture| capture.ordinal() == *ordinal)
                        .and_then(|capture| capture.run_source())
                        .cloned()
                        .ok_or_else(|| planner_error("a static argument run word has no issued source"))?,
                }
            }
            ContinuationWorkerCaptureSource::Seed => return Err(planner_error(
                "checked-IH captured environment: a capture in the ruled run has no source \
                 occurrence, so its field identity cannot be admitted from the plan",
            )),
        };
        // ⛔ A LAST-WRITE-WINS ASSIGNMENT IS SAFE HERE, AND THE REASON IS
        // UPSTREAM, NOT LOCAL. Every capture in a ruled run carries the same
        // `closure_origin` because `exact_continuation_ordinary_parameters`
        // (`continuations.rs`, the "continuation worker captures are not one
        // exact ordered envelope" refusal) compares EVERY capture's
        // `closure_origin` against the worker's before this run can exist. A
        // disagreeing run is refused there and never reaches this loop.
        //
        // ⛔ A guard was added here for that disagreement and then removed: it
        // was unreachable through the natural producer, so it pinned nothing
        // and read as though this function established a property it merely
        // inherits. Do not re-add it without a production witness that reaches
        // it without going through that validator first -- if you find one, the
        // fix belongs upstream, where the invariant is stated.
        closure_origin = Some(*origin);
        run.push((*ordinal, word));
    }
    // The positional record model states child `i` at ordinal `i`.
    if run.iter().enumerate().any(|(index, (ordinal, _))| *ordinal as usize != index) {
        return Err(planner_error(
            "a checked-IH capture run is not ordinal-dense in its worker's ABI",
        ));
    }
    // ⛔ No worker captures means no run, hence no membership -- and that is
    // ALL this says. It is NOT a claim that such a unit is served by
    // `UnitBoundaryEnvironment`: that producer additionally requires the
    // concrete `Call` -> empty-capture `LexicalClosure` shape
    // (`unit_boundary_environment_fields` below), which most capture-free units
    // do not have. The two populations are disjoint from this one for different
    // reasons, and conflating them would let "not ours" be read as "theirs".
    match closure_origin {
        Some(origin) if !run.is_empty() => Ok(Some((
            CheckedIhWorkerKey { seat: origin, capturing: unit.worker_capturing_specialization() },
            run,
        ))),
        _ => Ok(None),
    }
}

/// The canonical capture run and every exact context that forces its worker.
///
/// A continuation specialization `u` emits its selected case body under
/// `Specialization(u.id())`, and that body binds and may force exactly
/// `u.worker_closure_origin()`. This is the real force edge. It differs from
/// [`inline_synthesized_seat_emission_owners`] is the authority for aggregates
/// emitted inline at their own seat; this environment is emitted at the force
/// seam instead.
///
/// Runs are canonical per closure seat. If two specialization edges select the
/// same closure, their environment records clone that one run; a disagreement
/// refuses rather than letting the owner key hide two definitions of the
/// captured environment.
fn checked_ih_force_emissions(
    plan: &StaticTransitionPlan<'_>,
) -> Result<
    BTreeMap<
        CheckedIhWorkerKey,
        (
            Vec<(u32, super::continuations::ClosureCaptureWord)>,
            BTreeSet<ContinuationEmissionOwner>,
        ),
    >,
    CraneliftBackendError,
> {
    let mut emissions = BTreeMap::new();
    for unit in plan.continuation_units()? {
        let Some((key, run)) = checked_ih_coordinate_run(plan, &unit)? else {
            continue;
        };
        let (canonical, owners) = emissions
            .entry(key)
            .or_insert_with(|| (run.clone(), BTreeSet::new()));
        if *canonical != run {
            return Err(planner_error(
                "two force edges for one checked-IH worker closure disagree on its canonical \
                 capture run",
            ));
        }
        owners.insert(ContinuationEmissionOwner::Specialization(unit.id()));
    }
    Ok(emissions)
}

fn unit_boundary_environment_fields(
    plan: &StaticTransitionPlan<'_>,
) -> Result<BTreeSet<(StaticOriginId, u32)>, CraneliftBackendError> {
    let mut fields = BTreeSet::new();
    for occurrence in plan.source_occurrences.iter().flatten() {
        let RuntimeExpr::Call { args, .. } = occurrence.expr else {
            continue;
        };
        let callee = plan
            .semantic
            .child_origin(occurrence.static_origin, 0)?;
        if !matches!(
            plan.planned_occurrence_expr(callee)?,
            RuntimeExpr::LexicalClosure { .. }
        ) {
            continue;
        }
        for argument_position in 0..args.len() {
            let argument = plan
                .semantic
                .child_origin(occurrence.static_origin, 1 + argument_position)?;
            let mut match_scrutinees = BTreeMap::new();
            let fact = derive_case_producer_fact(
                plan,
                argument,
                &[],
                &mut match_scrutinees,
            )?;
            let CaseProducerSet::Closed(_) = fact.producers else {
                continue;
            };
            for (_, origins) in fact.producer_origins {
                for producer in origins {
                    let RuntimeExpr::Construct { args, .. } =
                        plan.planned_occurrence_expr(producer)?
                    else {
                        return Err(planner_error(
                            "closed constructor-result authority names a \
                             non-Construct producer",
                        ));
                    };
                    for (position, field) in args.iter().enumerate() {
                        if matches!(
                            field,
                            RuntimeExpr::LexicalClosure { captures, .. }
                                if captures.is_empty()
                        ) {
                            fields.insert((
                                producer,
                                u32::try_from(position).map_err(|_| {
                                    planner_capacity_error(
                                        "unit-boundary environment field exceeds the \
                                         position space",
                                    )
                                })?,
                            ));
                        }
                    }
                }
            }
        }
    }
    Ok(fields)
}
#[cfg(feature = "px8-ds-test-support")]
#[derive(Clone, Debug)]
pub struct RecursiveResidualDispositionCensus {
    pub contexts: Vec<(usize, usize, usize)>,
    pub parent_sites: usize,
    pub checked_s: BTreeSet<(u64, u32)>,
}

#[cfg(feature = "px8-ds-test-support")]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RecursiveResidualDispositionMutation {
    Exact,
    SuppressW5,
    WorkerCardinalityPlusOne,
    ContextCardinalityPlusOne,
}

#[cfg(feature = "px8-ds-test-support")]
std::thread_local! {
    static RECURSIVE_RESIDUAL_DISPOSITION_CENSUS: RefCell<Vec<RecursiveResidualDispositionCensus>> =
        const { RefCell::new(Vec::new()) };
    static RECURSIVE_RESIDUAL_DISPOSITION_MUTATION: Cell<RecursiveResidualDispositionMutation> =
        const { Cell::new(RecursiveResidualDispositionMutation::Exact) };
    static RECURSIVE_RESIDUAL_DISPOSITION_MUTATION_APPLIED: Cell<usize> =
        const { Cell::new(0) };
}

#[cfg(feature = "px8-ds-test-support")]
pub fn with_recursive_residual_disposition_mutation<T>(
    mutation: RecursiveResidualDispositionMutation,
    body: impl FnOnce() -> T,
) -> (T, usize) {
    let old = RECURSIVE_RESIDUAL_DISPOSITION_MUTATION.with(|cell| cell.replace(mutation));
    RECURSIVE_RESIDUAL_DISPOSITION_MUTATION_APPLIED.with(|cell| cell.set(0));
    let result = body();
    let applied = RECURSIVE_RESIDUAL_DISPOSITION_MUTATION_APPLIED.with(Cell::get);
    RECURSIVE_RESIDUAL_DISPOSITION_MUTATION.with(|cell| cell.set(old));
    (result, applied)
}

#[cfg(feature = "px8-ds-test-support")]
pub fn with_recursive_residual_disposition_census<T>(
    body: impl FnOnce() -> T,
) -> (T, Vec<RecursiveResidualDispositionCensus>) {
    RECURSIVE_RESIDUAL_DISPOSITION_CENSUS.with(|cell| cell.borrow_mut().clear());
    let result = body();
    let rows = RECURSIVE_RESIDUAL_DISPOSITION_CENSUS.with(|cell| std::mem::take(&mut *cell.borrow_mut()));
    (result, rows)
}

/// Issue one defunctionalized recursive-position field contract per generated
/// context at its enclosing specialization's recorded creation site. The
/// specialization key names the source constructor, selected recursive field
/// and immediate emission owner; no result-constructor scan can name them.
pub(in crate::cranelift_backend::planning::static_transition) fn build_recursive_residual_dispositions(
    plan: &StaticTransitionPlan<'_>,
) -> Result<Vec<RecursiveResidualDisposition>, CraneliftBackendError> {
    let units = plan.continuation_units()?;
    let mut dispositions = Vec::new();
    #[cfg(feature = "px8-ds-test-support")]
    let mut measured_contexts = Vec::new();
    for context in plan.continuation_contexts()? {
        let unit = units.iter().find(|unit| unit.id() == context.enclosing_specialization())
            .ok_or_else(|| planner_error("recursive residual context has no enclosing specialization"))?;
        let owner = unit.emission_owner();
        let parent = unit.producer_construct_origin();
        let position = unit.recursive_position();
        let RuntimeExpr::Construct { args, .. } = plan.planned_occurrence_expr(parent)? else {
            return Err(planner_error("a residual specialization's creation site is not a Construct"));
        };
        if args.get(position as usize).is_none() {
            return Err(planner_error("a residual specialization names a missing recursive field"));
        }
        let worker_captures = u32::try_from(unit.worker_capture_count()).map_err(|_| {
            planner_capacity_error("recursive residual worker capture run exceeds the ABI")
        })?;
        #[cfg(feature = "px8-ds-test-support")]
        let mutation = RECURSIVE_RESIDUAL_DISPOSITION_MUTATION.with(Cell::get);
        #[cfg(feature = "px8-ds-test-support")]
        if worker_captures == 5 && mutation == RecursiveResidualDispositionMutation::SuppressW5 {
            RECURSIVE_RESIDUAL_DISPOSITION_MUTATION_APPLIED.with(|cell| cell.set(cell.get() + 1));
            continue;
        }
        #[cfg(feature = "px8-ds-test-support")]
        let worker_captures = if worker_captures == 5
            && mutation == RecursiveResidualDispositionMutation::WorkerCardinalityPlusOne
        {
            RECURSIVE_RESIDUAL_DISPOSITION_MUTATION_APPLIED.with(|cell| cell.set(cell.get() + 1));
            worker_captures + 1
        } else { worker_captures };
        let context_captures = context.captures()?;
        if context_captures.len() != context.header().captures as usize
            || unit.worker_declared_arity().checked_add(worker_captures)
                != Some(context.header().parameters)
        {
            return Err(planner_error("recursive residual context's two capture runs disagree with its declared frame"));
        }
        let missing_context_ordinals = context_captures.iter().enumerate()
            .filter_map(|(ordinal, capture)| capture.availability.context_capture.is_none().then_some(ordinal as u32))
            .collect::<Vec<_>>();
        #[cfg(feature = "px8-ds-test-support")]
        measured_contexts.push((worker_captures as usize, context_captures.len(), missing_context_ordinals.len()));
        if dispositions.iter().any(|prior: &RecursiveResidualDisposition| {
            prior.owner == owner && prior.parent == parent && prior.position == position
        }) {
            return Err(planner_error("two residual contexts claim one specialization creation field and emission owner"));
        }
        let constructor = plan.constructor_symbol_identity(parent)?;
        let candidates = plan.recursive_residual_candidates(
            unit.continuation_origin(), constructor, position,
        )?;
        let candidate_ordinal = candidates.iter().position(|candidate| *candidate == unit.id())
            .ok_or_else(|| planner_error("a residual issuer is absent from its own gate candidate set"))?;
        let label = (candidates.len() > 1).then(|| u32::try_from(candidate_ordinal)
            .map_err(|_| planner_capacity_error("recursive residual label exceeds the ABI")))
            .transpose()?;
        let context_captures = context.header().captures;
        #[cfg(feature = "px8-ds-test-support")]
        let context_captures = if mutation
            == RecursiveResidualDispositionMutation::ContextCardinalityPlusOne
        {
            RECURSIVE_RESIDUAL_DISPOSITION_MUTATION_APPLIED.with(|cell| cell.set(cell.get() + 1));
            context_captures.checked_add(1).ok_or_else(|| {
                planner_capacity_error("context cardinality mutation exceeds the ABI")
            })?
        } else { context_captures };
        dispositions.push(RecursiveResidualDisposition {
            child: RecursiveResidualChildKind::LexicalClosure,
            owner, parent, position, constructor,
            context: context.id(), specialization: unit.id(), label,
            worker_body_origin: context.worker_body_origin(),
            worker_captures, context_captures,
            missing_context_ordinals, record: None,
        });
    }
    // The source Construct walk precedes ownership. Only the selected case
    // body of a specialization is emitted under that specialization. An IH
    // application there has a separate, planner-issued force environment;
    // its source expression and binder identify its exact slot before any
    // Cranelift value exists. The oriented template is checked at installation.
    let binder_facts = super::continuations::build_checked_binder_provenance(plan)?;
    for unit in &units {
        let body = plan.semantic.child_origin(
            unit.continuation_origin(), 1 + unit.producer_alternative() as usize,
        )?;
        let constructor = plan.constructor_symbol_identity(unit.producer_construct_origin())?;
        let position = unit.recursive_position();
        for occurrence in plan.source_occurrences.iter().flatten() {
            let RuntimeExpr::Construct { args, .. } = occurrence.expr else { continue; };
            let parent = occurrence.static_origin;
            if args.get(position as usize).is_none()
                || plan.constructor_symbol_identity(parent)? != constructor
                || !super::occurrences::occurrence_subtree_contains(plan, body, parent)?
            {
                continue;
            }
            let child = plan.child_static_origin(parent, position as usize)?;
            let RuntimeExpr::CheckedComputationalIHInvocation {
                call_template_id, kind, body: application, ..
            } = plan.planned_occurrence_expr(child)? else { continue; };
            let callee = plan.semantic.child_origin(
                plan.semantic.child_origin(child, 0)?, 0,
            )?;
            let Some(super::continuations::CheckedBinderProvenance::InductionHypothesis(binding)) =
                binder_facts.get(&callee).map(|resolution| resolution.provenance)
            else { continue; };
            if binding.frame_origin() != unit.continuation_origin()
                || binding.recursive_position() != position
            {
                continue;
            }
            let RuntimeExpr::Call { callee: application_callee, args: application_args } =
                application.as_ref() else {
                    return Err(planner_error("a slot-shaped checked-IH child does not contain a call"));
                };
            if *kind != crate::CheckedComputationalIHInvocationKind::OrdinaryApplication
                || !matches!(application_callee.as_ref(), RuntimeExpr::Var(_))
                || !application_args.is_empty()
                || unit.worker_declared_arity() != 1
            {
                return Err(planner_error(format!(
                    "checked-IH child {child:?} at {parent:?} is not a functional slot store",
                )));
            }
            let base = dispositions.iter().find(|entry|
                entry.specialization == unit.id()
                    && entry.child == RecursiveResidualChildKind::LexicalClosure)
                .ok_or_else(|| planner_error("a checked-IH slot store has no original specialization schema"))?;
            let mut disposition = base.clone();
            disposition.child = RecursiveResidualChildKind::CheckedIhForce {
                child, seat: unit.worker_closure_origin(), call_template_id: *call_template_id,
            };
            disposition.owner = ContinuationEmissionOwner::Specialization(unit.id());
            disposition.parent = parent;
            disposition.record = None;
            if dispositions.iter().any(|entry| entry.owner == disposition.owner
                && entry.parent == parent && entry.position == position)
            {
                return Err(planner_error("two recursive residual sites claim one source constructor field"));
            }
            dispositions.push(disposition);
        }
    }
    dispositions.sort_by_key(|entry| (entry.owner, entry.parent, entry.position));
    #[cfg(feature = "px8-ds-test-support")]
    {
        let mut checked_s = BTreeSet::new();
        for entry in &dispositions {
            if entry.wrapped() {
                checked_s.insert((entry.constructor.tag_abi_word()?, entry.position));
            }
        }
        RECURSIVE_RESIDUAL_DISPOSITION_CENSUS.with(|cell| cell.borrow_mut().push(
            RecursiveResidualDispositionCensus {
                contexts: measured_contexts,
                parent_sites: dispositions.len(),
                checked_s,
            }
        ));
    }
    Ok(dispositions)
}

/// Issue ConstructEmission box sites before ownership. The same call tokens
/// mint the ConstructEmission points of the later per-emitter census; transport
/// destinations are not writers. The final point rewalk checks their equality.
pub(in crate::cranelift_backend::planning::static_transition) fn build_recursive_carrier_boxed_stores(
    plan: &StaticTransitionPlan<'_>,
) -> Result<Vec<RecursiveCarrierBoxedStore>, CraneliftBackendError> {
    let units = plan.continuation_units()?;
    let mut stores = Vec::new();
    let mut seen = BTreeSet::new();
    for call in &plan.continuation_specialization_calls {
        let token = &call.token;
        let unit = units.iter().find(|unit| unit.id() == token.target)
            .ok_or_else(|| planner_error("a boxed carrier call has no interned specialization"))?;
        let parent = token.producer_construct_origin;
        let position = unit.recursive_position();
        let constructor = plan.constructor_symbol_identity(parent)?;
        let candidates = plan.recursive_residual_candidates(
            unit.continuation_origin(), constructor, position,
        )?;
        if !candidates.contains(&unit.id())
            || !candidates.iter().any(|candidate| plan.recursive_residual_dispositions
                .iter().any(|entry| entry.specialization == *candidate
                    && entry.child == RecursiveResidualChildKind::LexicalClosure && entry.wrapped()))
            || plan.recursive_residual_for_specialization(unit.id())?
                .is_some_and(RecursiveResidualDisposition::wrapped)
        {
            continue;
        }
        if candidates.len() < 2 {
            return Err(planner_error("a boxed recursive carrier has no label"));
        }
        let label = u32::try_from(candidates.iter().position(|candidate| *candidate == unit.id())
            .ok_or_else(|| planner_error("a boxed recursive carrier is outside its slot flow"))?)
            .map_err(|_| planner_capacity_error("recursive carrier box label exhausted"))?;
        let key = (token.target, token.emission_owner, parent, position);
        if !seen.insert(key) { continue; }
        stores.push(RecursiveCarrierBoxedStore {
            owner: token.emission_owner, parent, position, constructor,
            specialization: token.target, label, record: None,
        });
    }
    Ok(stores)
}

/// The ordinary Child and an immediate label make a two-field governed Record.
fn recursive_carrier_boxed_children(
    plan: &StaticTransitionPlan<'_>, store: &RecursiveCarrierBoxedStore,
) -> Result<Vec<PlannedAggregateChild>, CraneliftBackendError> {
    let parent = occurrence_authority(plan, store.parent)?;
    let original = parent.children.iter().find(|child| child.position == store.position)
        .ok_or_else(|| planner_error("boxed carrier source parent has no recursive field"))?;
    let owners = aggregate_child_referent_owners(plan, original)?;
    if owners.is_empty() {
        return Err(planner_error("boxed carrier Child has no referent owner"));
    }
    Ok(vec![
        PlannedAggregateChild {
            position: 0, origin: Some(original.origin), field_identity: None,
            lifetime: original.lifetime, owners,
        },
        PlannedAggregateChild {
            position: 1, origin: None, field_identity: None,
            lifetime: PlannedReferentLifetime::Persistent,
            owners: lifetime_referent_affinity(PlannedReferentLifetime::Persistent),
        },
    ])
}

/// Derive the *actual residual's* children before choosing the enclosing
/// constructor lane. Field zero is the already-carried child; no closure
/// template or independently allocated HostResult supplies these fields.
fn recursive_residual_children(
    plan: &StaticTransitionPlan<'_>,
    disposition: &RecursiveResidualDisposition,
) -> Result<Vec<PlannedAggregateChild>, CraneliftBackendError> {
    let parent = occurrence_authority(plan, disposition.parent)?;
    let original = parent.children.iter().find(|child| child.position == disposition.position)
        .ok_or_else(|| planner_error("recursive residual source parent has no recursive field"))?;
    let original_owners = aggregate_child_referent_owners(plan, original)?;
    let mut children = vec![PlannedAggregateChild {
        position: 0, origin: Some(original.origin), field_identity: None,
        lifetime: original.lifetime, owners: original_owners,
    }];
    if disposition.label.is_some() {
        children.push(PlannedAggregateChild {
            position: 1, origin: None, field_identity: None,
            lifetime: PlannedReferentLifetime::Persistent,
            owners: lifetime_referent_affinity(PlannedReferentLifetime::Persistent),
        });
    }
    let capture_start = 1 + u32::from(disposition.label.is_some());
    let context = plan.continuation_contexts()?.into_iter()
        .find(|context| context.id() == disposition.context)
        .ok_or_else(|| planner_error("recursive residual context was not issued"))?;
    let unit = plan.continuation_units()?.into_iter()
        .find(|unit| unit.id() == context.enclosing_specialization())
        .ok_or_else(|| planner_error("recursive residual context has no selected worker"))?;
    if unit.worker_capture_count() != disposition.worker_captures as usize {
        return Err(planner_error("recursive residual worker run changed since issuance"));
    }
    for (ordinal, capture) in unit.worker_captures().iter().enumerate() {
        if capture.ordinal() as usize != ordinal {
            return Err(planner_error("recursive residual worker captures are not in ordinal order"));
        }
        let (source, owners, lifetime) = match capture.source() {
            ContinuationWorkerCaptureSource::Lexical(source) => {
                let authority = occurrence_authority(plan, source)?;
                // The child position is the capture's place in the source
                // closure's literal list, which a retained word of a
                // closure-argument worker's ABI keeps apart from its ordinal.
                let position = capture.source_capture()
                    .ok_or_else(|| planner_error("a lexical worker capture has no source capture position"))?;
                let child = PlannedOccurrenceChildAuthority {
                    origin: source, position,
                    owner: authority.owner, lifetime: capture.lifetime(),
                };
                (Some(source), aggregate_child_referent_owners(plan, &child)?, capture.lifetime())
            }
            ContinuationWorkerCaptureSource::Seed => {
                (None, lifetime_referent_affinity(capture.lifetime()), capture.lifetime())
            }
            // A static argument's run word is no child of the source closure:
            // its owners are its issued source's affinity.
            ContinuationWorkerCaptureSource::StaticArgumentRun { .. } => {
                let run = capture.run_source()
                    .ok_or_else(|| planner_error("a static argument run word has no issued source"))?;
                if run.referent_affinity.is_empty() {
                    return Err(planner_error(
                        "a static argument run word has no derived referent owners",
                    ));
                }
                let owners = run.referent_affinity.clone();
                let lifetime = if owners.contains(&BoundaryReferentOwner::InvocationArena) {
                    PlannedReferentLifetime::ActivationOwned
                } else {
                    PlannedReferentLifetime::Persistent
                };
                (None, owners, lifetime)
            }
        };
        children.push(PlannedAggregateChild {
            position: capture_start + capture.ordinal(), origin: source, field_identity: None,
            lifetime, owners,
        });
    }
    let captures = context.captures()?;
    if captures.len() != disposition.context_captures as usize {
        return Err(planner_error("recursive residual Capture run changed since issuance"));
    }
    for (index, capture) in captures.iter().enumerate() {
        if capture.ordinal as usize != index {
            return Err(planner_error("recursive residual Capture run is not in ordinal order"));
        }
        let owners = capture.referent_affinity.clone();
        if owners.is_empty() {
            return Err(planner_error("recursive residual Capture has no referent owner"));
        }
        let lifetime = if owners.contains(&BoundaryReferentOwner::InvocationArena) {
            PlannedReferentLifetime::ActivationOwned
        } else {
            PlannedReferentLifetime::Persistent
        };
        children.push(PlannedAggregateChild {
            position: u32::try_from(capture_start as usize + disposition.worker_captures as usize + index)
                .map_err(|_| planner_capacity_error("recursive residual field exceeds the position space"))?,
            origin: None, field_identity: None, lifetime, owners,
        });
    }
    if children.iter().any(|child| child.owners.is_empty()) {
        return Err(planner_error("recursive residual field has no derivable referent owner"));
    }
    Ok(children)
}

/// The wrapped residual dispositions both aggregate ownership folds meet at
/// one source field `(parent, position)`.
///
/// A source aggregate occurrence has one ownership record, while its wrapped
/// residuals are issued once per emission root. The fold over them is lawful
/// only while every root agrees on the field's lifetime: grouped by emission
/// root, each group answers whether any residual child is arena-owned. Roots
/// that disagree with a closure-argument root among them are a per-S lifetime
/// fact this record cannot hold, so the meet refuses by name instead of
/// widening one copy's lane to another's. Plans without a closure-argument
/// root fold exactly as before.
fn wrapped_residual_dispositions_at<'p>(
    plan: &'p StaticTransitionPlan<'_>,
    parent: StaticOriginId,
    position: u32,
) -> Result<Vec<&'p RecursiveResidualDisposition>, CraneliftBackendError> {
    let dispositions = plan.recursive_residual_dispositions.iter().filter(|entry| {
        entry.wrapped() && entry.parent == parent && entry.position == position
    }).collect::<Vec<_>>();
    let mut closure_argument_owner = None;
    for entry in &dispositions {
        if let ContinuationEmissionOwner::ClosureArgument(_) = plan.continuation_emission_root(entry.owner)? {
            closure_argument_owner.get_or_insert(entry.owner);
        }
    }
    // Without a closure-argument root the guard reads nothing more, so it
    // adds no error arm to the plans that fold exactly as before.
    let Some(owner) = closure_argument_owner else { return Ok(dispositions) };
    // One verdict per exact emitting owner (Architect evt_1xjke9za39d5p): two
    // owners under one root are compared, never OR-folded into one verdict.
    let mut owner_verdicts = Vec::with_capacity(dispositions.len());
    for entry in &dispositions {
        let arena = recursive_residual_children(plan, entry)?.iter().any(|field| {
            field.owners.contains(&BoundaryReferentOwner::InvocationArena)
        });
        owner_verdicts.push((entry.owner, arena));
    }
    #[cfg(feature = "px8-ds-test-support")]
    if let Some(opposite) = super::closure_arguments::aggregate_ownership_meet_root_companion() {
        // The guard control: every owner that is not its own emission root
        // gains a companion verdict owned by that root, the opposite answer
        // or the same one. The pair is two exact owners under one root.
        for index in 0..owner_verdicts.len() {
            let (exact, arena) = owner_verdicts[index];
            let root = plan.continuation_emission_root(exact)?;
            if root != exact {
                owner_verdicts.push((root, if opposite { !arena } else { arena }));
            }
        }
    }
    let mut verdicts: BTreeMap<ContinuationEmissionOwner, bool> = BTreeMap::new();
    for (exact, arena) in &owner_verdicts {
        *verdicts.entry(*exact).or_insert(false) |= *arena;
    }
    let mut answers = verdicts.values();
    if let Some(first) = answers.next() {
        if answers.any(|answer| answer != first) {
            #[cfg(feature = "px8-ds-test-support")]
            super::closure_arguments::record_aggregate_ownership_meet_refusal(
                owner_verdicts.iter().map(|(exact, arena)| {
                    Ok((format!("{exact:?}"), format!("{:?}", plan.continuation_emission_root(*exact)?), *arena))
                }).collect::<Result<Vec<_>, CraneliftBackendError>>()?,
            );
            plan.refuse_closure_argument_rooted(
                owner,
                super::closure_arguments::ClosureArgumentOwnerFamily::AggregateOwnershipMeet,
            )?;
        }
    }
    Ok(dispositions)
}

/// Propagate a synthesized residual's shorter possible owner through source
/// aggregate children. The walk follows value-bearing constructor/record
/// fields, not a runtime store after the enclosing parent has been allocated.
fn source_child_residual_owner(
    plan: &StaticTransitionPlan<'_>,
    origin: StaticOriginId,
    visiting: &mut BTreeSet<StaticOriginId>,
) -> Result<bool, CraneliftBackendError> {
    if !visiting.insert(origin) {
        return Err(planner_error("cyclic source aggregate ownership ancestry"));
    }
    let result = match plan.planned_occurrence_expr(origin)? {
        RuntimeExpr::Construct { .. } | RuntimeExpr::Record { .. } => {
            let authority = occurrence_authority(plan, origin)?;
            let mut invocation = false;
            for child in &authority.children {
                let dispositions = wrapped_residual_dispositions_at(plan, origin, child.position)?;
                let boxes = plan.recursive_carrier_boxed_stores.iter().filter(|store| {
                    store.parent == origin && store.position == child.position
                }).collect::<Vec<_>>();
                if dispositions.is_empty() && boxes.is_empty()
                    && matches!(plan.planned_occurrence_expr(child.origin)?,
                        RuntimeExpr::Construct { .. } | RuntimeExpr::Record { .. })
                {
                    invocation |= source_child_residual_owner(plan, child.origin, visiting)?;
                }
                for entry in dispositions {
                    invocation |= recursive_residual_children(plan, entry)?.iter().any(|field| {
                        field.owners.contains(&BoundaryReferentOwner::InvocationArena)
                    });
                }
                for boxed in boxes {
                    invocation |= recursive_carrier_boxed_children(plan, boxed)?.iter().any(|field| {
                        field.owners.contains(&BoundaryReferentOwner::InvocationArena)
                    });
                }
            }
            invocation
        }
        _ => false,
    };
    visiting.remove(&origin);
    Ok(result)
}

/// Derive one ownership record for every aggregate producer occurrence.
///
/// ⛔ **The population is every `Construct`/`Record` source occurrence, not the
/// ones some reached trace visited.** A lane chosen from the branch this
/// execution happened to take is exactly the row-driven discovery the frame
/// forbids.
///
/// The synthesized population below adds records for compiler-built trees; it
/// does not remove any source producer from this population.
pub(in crate::cranelift_backend::planning::static_transition) fn build_aggregate_ownership_plan(
    plan: &StaticTransitionPlan<'_>,
) -> Result<Vec<PlannedAggregateOwnership>, CraneliftBackendError> {
    let origins = UnitEmissionOrigins::of(plan)?;
    let mut records = Vec::new();
    for occurrence in plan.source_occurrences.iter().flatten() {
        let shape = match occurrence.expr {
            RuntimeExpr::Construct { .. } => PlannedAggregateShape::Constructor,
            RuntimeExpr::Record { .. } => PlannedAggregateShape::Record,
            _ => continue,
        };
        let origin = occurrence.static_origin;
        let authority = occurrence_authority(plan, origin)?;
        let mut children = Vec::with_capacity(authority.children.len());
        for child in &authority.children {
            let mut owners = aggregate_child_referent_owners(plan, child)?;
            if plan.recursive_residual_dispositions.iter().any(RecursiveResidualDisposition::wrapped)
                && source_child_residual_owner(plan, child.origin, &mut BTreeSet::new())?
            {
                owners = vec![BoundaryReferentOwner::InvocationArena];
            }
            if owners.is_empty() {
                return Err(planner_error(
                    "aggregate producer child has no derivable referent owner",
                ));
            }
            // The residual is the value in this field, not the original
            // projected child. Its meet must reach the parent *before* either
            // aggregate is allocated; a store_field error comes too late.
            for disposition in wrapped_residual_dispositions_at(plan, origin, child.position)? {
                let residual_children = recursive_residual_children(plan, disposition)?;
                if residual_children.iter().any(|field| field.owners.contains(&BoundaryReferentOwner::InvocationArena)) {
                    owners = vec![BoundaryReferentOwner::InvocationArena];
                } else if !owners.contains(&BoundaryReferentOwner::InvocationArena) {
                    owners = vec![BoundaryReferentOwner::PersistentStore];
                }
            }
            for store in plan.recursive_carrier_boxed_stores.iter().filter(|store| {
                store.parent == origin && store.position == child.position
            }) {
                let boxed_children = recursive_carrier_boxed_children(plan, store)?;
                if boxed_children.iter().any(|field| field.owners.contains(&BoundaryReferentOwner::InvocationArena)) {
                    owners = vec![BoundaryReferentOwner::InvocationArena];
                } else if !owners.contains(&BoundaryReferentOwner::InvocationArena) {
                    owners = vec![BoundaryReferentOwner::PersistentStore];
                }
            }
            // ⭐ The RECORD half of the producer schema, issued once beside the
            // ownership record it belongs to. ⛔ Gated on the shape rather than
            // attempted-and-recovered: a `Construct` occurrence has no field
            // names at all, so asking for one and swallowing the failure would
            // make "this producer plans no name here" and "the lookup did not
            // work" the same answer.
            let field_identity = match shape {
                PlannedAggregateShape::Record => Some(
                    plan.record_field_identity(origin, child.position as usize)?,
                ),
                PlannedAggregateShape::Constructor => None,
            };
            children.push(PlannedAggregateChild {
                position: child.position,
                origin: Some(child.origin),
                field_identity,
                lifetime: child.lifetime,
                owners,
            });
        }
        // ⭐ The ruled meet, stated once. "Any invocation-owned ALTERNATIVE"
        // is membership in the possible set, not a proof that the child *is*
        // invocation-owned — an aggregate is only persistable when no child
        // could be shorter-lived than it.
        let escapes = children
            .iter()
            .any(|child| child.owners.contains(&BoundaryReferentOwner::InvocationArena));
        let (meet, allocation) = if escapes {
            (
                PlannedReferentLifetime::ActivationOwned,
                PlannedAggregateAllocation::InvocationAggregate,
            )
        } else {
            (
                PlannedReferentLifetime::Persistent,
                PlannedAggregateAllocation::PersistentGround,
            )
        };
        records.push(PlannedAggregateOwnership {
            // Renumbered below. The identity is the record's index in the
            // sorted population, so it cannot be assigned before the order is
            // final.
            id: AggregateOccurrenceId(0),
            producer: AggregateOccurrenceProducer::Source(origin),
            owner: Some(
                plan.semantic
                    .function_owner(origin)?
                    .ok_or_else(|| planner_error("aggregate producer has no function owner"))?,
            ),
            shape,
            declared_children: None,
            children,
            meet,
            allocation,
        });
    }

    // The synthesized half: ONE record per exact allocation-reachable use in
    // a host or primitive result recipe, keyed by WHERE that use sits.
    // Each seat contributes its allocation-reachable uses per emission owner.
    for occurrence in plan.source_occurrences.iter().flatten() {
        let uses = if let RuntimeExpr::Effect { operation, .. } = occurrence.expr {
            flatten_allocation_reachable_uses(plan, *operation)
        } else if let Some(node) = primitive_result_recipe(occurrence.expr) {
            let mut uses = Vec::new();
            collect_reachable_uses(
                node,
                &SynthesizedAggregatePath::root(SynthesizedAggregateRoot::PrimitiveResult),
                plan.semantic.synthesized_io_error_roles().len(),
                plan,
                &mut uses,
            );
            uses
        } else {
            continue;
        };
        let seat = occurrence.static_origin;
        for owner in inline_synthesized_seat_emission_owners(plan, &origins, seat)? {
            for semantic_use in &uses {
                let mut children = Vec::with_capacity(semantic_use.children.len());
                for (position, child) in semantic_use.children.iter().enumerate() {
                    // ⛔ No pruning. A child the emission site supplies is
                    // resolved AGAINST that site; a child that cannot be
                    // resolved fails planning. Skipping the use here is what
                    // left four real constructors -- `OptionSome`, `FileError`,
                    // `PrivateBufferSpan`, `ReadSome` -- allocating with no
                    // record.
                    let owners = node_referent_owners(plan, seat, *child)?;
                    children.push(PlannedAggregateChild {
                        position: u32::try_from(position).map_err(|_| {
                            planner_capacity_error(
                                "synthesized aggregate arity exceeds the position space",
                            )
                        })?,
                        // A synthesized child has no source occurrence of its own.
                        origin: None,
                        // Every synthesized aggregate this population reaches is
                        // a constructor node, so there is no field name to plan.
                        field_identity: None,
                        lifetime: if owners.contains(&BoundaryReferentOwner::InvocationArena) {
                            PlannedReferentLifetime::ActivationOwned
                        } else {
                            PlannedReferentLifetime::Persistent
                        },
                        owners,
                    });
                }
                let escapes = children
                    .iter()
                    .any(|child| child.owners.contains(&BoundaryReferentOwner::InvocationArena));
                let (meet, allocation) = if escapes {
                    (
                        PlannedReferentLifetime::ActivationOwned,
                        PlannedAggregateAllocation::InvocationAggregate,
                    )
                } else {
                    (
                        PlannedReferentLifetime::Persistent,
                        PlannedAggregateAllocation::PersistentGround,
                    )
                };
                records.push(PlannedAggregateOwnership {
                    id: AggregateOccurrenceId(0),
                    producer: AggregateOccurrenceProducer::SynthesizedUse {
                        owner,
                        seat,
                        path: semantic_use.path.clone(),
                        role: SynthesizedAggregateRole::Constructor(
                            semantic_use.role,
                        ),
                    },
                    // Provenance only, kept for readers. The emission owner that
                    // confers authority is in the key above.
                    owner: plan.semantic.function_owner(seat)?,
                    shape: PlannedAggregateShape::Constructor,
                    declared_children: Some(Cow::Borrowed(semantic_use.children)),
                    children,
                    meet,
                    allocation,
                });
            }
        }
    }
    // The unit-boundary environment half. Each record is rooted in one exact
    // source producer and field selected by the closed call-input result
    // analysis above. Empty captures are the bounded first population: the
    // record has no fields, so no compiler-created field-name authority is
    // needed or inferred.
    for (seat, position) in unit_boundary_environment_fields(plan)? {
        for owner in inline_synthesized_seat_emission_owners(plan, &origins, seat)? {
            records.push(PlannedAggregateOwnership {
                id: AggregateOccurrenceId(0),
                producer: AggregateOccurrenceProducer::SynthesizedUse {
                    owner,
                    seat,
                    path: SynthesizedAggregatePath::root(
                        SynthesizedAggregateRoot::UnitBoundaryEnvironment,
                    )
                    .field(position),
                    role: SynthesizedAggregateRole::UnitBoundaryEnvironment,
                },
                owner: plan.semantic.function_owner(seat)?,
                shape: PlannedAggregateShape::Record,
                declared_children: Some(Cow::Borrowed(&[])),
                children: Vec::new(),
                meet: PlannedReferentLifetime::Persistent,
                allocation: PlannedAggregateAllocation::PersistentGround,
            });
        }
    }
    // The generated-unit boundary closure half. One positional environment
    // record per exact lexical-closure occurrence and emission owner. Issuing
    // the record does not authorize a crossing: lowering consumes it only when
    // that same occurrence is the statically described result or child at a
    // generated-unit edge, and the ordinary Closure refusal remains the
    // fail-closed answer everywhere else.
    let continuation_result_proofs = boundary_continuation_result_proofs(plan)?;
    for occurrence in plan.source_occurrences.iter().flatten() {
        let RuntimeExpr::LexicalClosure { captures, .. } = occurrence.expr else {
            continue;
        };
        let seat = occurrence.static_origin;
        let _ = captures;
        let mut owners = inline_synthesized_seat_emission_owners(plan, &origins, seat)?;
        owners.extend(
            continuation_result_proofs
                .iter()
                .filter(|proof| proof.seat == seat)
                .map(|proof| proof.owner),
        );
        owners.sort();
        owners.dedup();
        // The record's children are the capture words of the closure value
        // the seat constructs under each owner: a capturing worker's ABI under
        // a closure-argument root, the literal's captures otherwise.
        for owner in owners {
            let words = plan.closure_capture_words(owner, seat)?;
            let declared = positional_capture_declared_children(words.len())?;
            let mut children = Vec::with_capacity(words.len());
            for (ordinal, word) in words.iter().enumerate() {
                let ordinal = u32::try_from(ordinal).map_err(|_| {
                    planner_capacity_error(
                        "a boundary closure capture ordinal exceeds the position space",
                    )
                })?;
                let (origin, owners) = match word {
                    super::continuations::ClosureCaptureWord::Occurrence(sourced) => {
                        let authority = occurrence_authority(plan, *sourced)?;
                        let child_authority = PlannedOccurrenceChildAuthority {
                            origin: *sourced,
                            position: ordinal,
                            owner: authority.owner,
                            lifetime: authority.lifetime,
                        };
                        (Some(*sourced), aggregate_child_referent_owners(plan, &child_authority)?)
                    }
                    super::continuations::ClosureCaptureWord::StaticArgumentRun { source, .. } => {
                        if source.referent_affinity.is_empty() {
                            return Err(planner_error(
                                "a static argument run word has no derived referent owners",
                            ));
                        }
                        (None, source.referent_affinity.clone())
                    }
                };
                children.push(PlannedAggregateChild {
                    position: ordinal,
                    origin,
                    field_identity: None,
                    lifetime: if owners.contains(&BoundaryReferentOwner::InvocationArena) {
                        PlannedReferentLifetime::ActivationOwned
                    } else {
                        PlannedReferentLifetime::Persistent
                    },
                    owners,
                });
            }
            let escapes = children
                .iter()
                .any(|child| child.owners.contains(&BoundaryReferentOwner::InvocationArena));
            let (meet, allocation) = if escapes {
                (
                    PlannedReferentLifetime::ActivationOwned,
                    PlannedAggregateAllocation::InvocationAggregate,
                )
            } else {
                (
                    PlannedReferentLifetime::Persistent,
                    PlannedAggregateAllocation::PersistentGround,
                )
            };
            records.push(PlannedAggregateOwnership {
                id: AggregateOccurrenceId(0),
                producer: AggregateOccurrenceProducer::SynthesizedUse {
                    owner,
                    seat,
                    path: SynthesizedAggregatePath::root(
                        SynthesizedAggregateRoot::BoundaryClosureEnvironment,
                    ),
                    role: SynthesizedAggregateRole::BoundaryClosureEnvironment,
                },
                owner: plan.semantic.function_owner(seat)?,
                shape: PlannedAggregateShape::Constructor,
                declared_children: Some(Cow::Borrowed(declared)),
                children,
                meet,
                allocation,
            });
        }
    }
    // The closure-argument flow carriers (Architect `evt_33f3z0fvm7xtb`
    // point 2). One private Record `[Label, Child]` per lexical member and
    // emission owner. Every flow has at least two members (the flow planner
    // refuses fewer), so every carrier is wrapped. Child is the member's
    // paired environment record, issued above and left unchanged; the
    // carrier inherits its lifetime, so the meet is fixed before any
    // allocation reads it.
    for members in plan.closure_argument_flows().values() {
        for &member in members {
            if !matches!(plan.planned_occurrence_expr(member)?, RuntimeExpr::LexicalClosure { .. }) {
                continue;
            }
            for owner in inline_synthesized_seat_emission_owners(plan, &origins, member)? {
                let Some(environment) = records.iter().find(|record| {
                    matches!(
                        &record.producer,
                        AggregateOccurrenceProducer::SynthesizedUse {
                            owner: record_owner,
                            seat,
                            path,
                            role: SynthesizedAggregateRole::BoundaryClosureEnvironment,
                        } if *record_owner == owner
                            && *seat == member
                            && path.root == SynthesizedAggregateRoot::BoundaryClosureEnvironment
                            && path.steps.is_empty()
                    )
                }) else {
                    // The pairing gate refuses the missing record by name.
                    continue;
                };
                let child_lifetime = environment.meet;
                let (meet, allocation) = match child_lifetime {
                    PlannedReferentLifetime::ActivationOwned => (
                        PlannedReferentLifetime::ActivationOwned,
                        PlannedAggregateAllocation::InvocationAggregate,
                    ),
                    PlannedReferentLifetime::Persistent => (
                        PlannedReferentLifetime::Persistent,
                        PlannedAggregateAllocation::PersistentGround,
                    ),
                };
                let children = vec![
                    PlannedAggregateChild {
                        position: 0,
                        origin: None,
                        field_identity: None,
                        lifetime: PlannedReferentLifetime::Persistent,
                        owners: lifetime_referent_affinity(PlannedReferentLifetime::Persistent),
                    },
                    PlannedAggregateChild {
                        position: 1,
                        origin: None,
                        field_identity: None,
                        lifetime: child_lifetime,
                        owners: lifetime_referent_affinity(child_lifetime),
                    },
                ];
                records.push(PlannedAggregateOwnership {
                    id: AggregateOccurrenceId(0),
                    producer: AggregateOccurrenceProducer::SynthesizedUse {
                        owner,
                        seat: member,
                        path: SynthesizedAggregatePath::root(
                            SynthesizedAggregateRoot::ClosureArgumentFlow,
                        ),
                        role: SynthesizedAggregateRole::ClosureArgumentFlow,
                    },
                    owner: plan.semantic.function_owner(member)?,
                    shape: PlannedAggregateShape::Record,
                    declared_children: Some(Cow::Borrowed(positional_capture_declared_children(2)?)),
                    children,
                    meet,
                    allocation,
                });
            }
        }
    }
    // Entry 17: one `ITree::Ret` record per K context unit-answer Call
    // occurrence, keyed on the context's emission owner (its enclosing
    // specialization). Its one child is the unit's answer, whose lifetime and
    // referent owners come from the Call occurrence's own authority.
    let mut unit_answer_keys = BTreeSet::new();
    for answer in plan.k_context_unit_answer_calls()? {
        let owner = ContinuationEmissionOwner::Specialization(answer.enclosing);
        for &seat in &answer.calls {
            if !unit_answer_keys.insert((owner, seat)) {
                continue;
            }
            let authority = occurrence_authority(plan, seat)?;
            let child_authority = PlannedOccurrenceChildAuthority {
                origin: seat,
                position: 0,
                owner: authority.owner,
                lifetime: authority.lifetime,
            };
            let owners = aggregate_child_referent_owners(plan, &child_authority)?;
            let escapes = owners.contains(&BoundaryReferentOwner::InvocationArena);
            let children = vec![PlannedAggregateChild {
                position: 0,
                origin: Some(seat),
                field_identity: None,
                lifetime: if escapes {
                    PlannedReferentLifetime::ActivationOwned
                } else {
                    PlannedReferentLifetime::Persistent
                },
                owners,
            }];
            let (meet, allocation) = if escapes {
                (PlannedReferentLifetime::ActivationOwned, PlannedAggregateAllocation::InvocationAggregate)
            } else {
                (PlannedReferentLifetime::Persistent, PlannedAggregateAllocation::PersistentGround)
            };
            records.push(PlannedAggregateOwnership {
                id: AggregateOccurrenceId(0),
                producer: AggregateOccurrenceProducer::SynthesizedUse {
                    owner,
                    seat,
                    path: SynthesizedAggregatePath::root(
                        SynthesizedAggregateRoot::KContextUnitAnswerRet,
                    ),
                    role: SynthesizedAggregateRole::KContextUnitAnswerRet,
                },
                owner: plan.semantic.function_owner(seat)?,
                shape: PlannedAggregateShape::Constructor,
                declared_children: Some(Cow::Borrowed(positional_capture_declared_children(1)?)),
                children,
                meet,
                allocation,
            });
        }
    }
    // **`RT-CHECKED-IH-CAPTURED-ENV-SCHEMA` tier 2 -- issue for exactly the
    // units the coordinates admit.**
    //
    // Every property is admitted from its authority: the run and its source
    // occurrences from the planner's own `WorkerCapture` roles, each child's
    // lifetime from the occurrence-authority plane, and `meet`/`allocation`
    // from the SAME escape derivation the constructor branch above uses.
    // Nothing is assigned a lifetime here -- a hard-coded answer, even the
    // right one, is the defect this slice exists to remove, and the empty
    // children of the sibling population are why its hard-coded `Persistent`
    // agreed with a derivation run over no evidence.
    let mut homed_relays = BTreeSet::new();
    for (key, (run, force_owners)) in checked_ih_force_emissions(plan)? {
        let seat = key.seat;
        // Refuse an arity the positional model cannot state, BEFORE building
        // anything that would have to agree with it.
        let declared = positional_capture_declared_children(run.len())?;
        let mut children = Vec::with_capacity(run.len());
        for (ordinal, word) in &run {
            let (origin, owners) = match word {
                super::continuations::ClosureCaptureWord::Occurrence(sourced) => {
                    let authority = occurrence_authority(plan, *sourced)?;
                    let child_authority = PlannedOccurrenceChildAuthority {
                        origin: *sourced,
                        position: *ordinal,
                        owner: authority.owner,
                        lifetime: authority.lifetime,
                    };
                    (Some(*sourced), aggregate_child_referent_owners(plan, &child_authority)?)
                }
                // A run word has no source occurrence in the worker's
                // closure; its owners are its issued source's affinity.
                super::continuations::ClosureCaptureWord::StaticArgumentRun { source, .. } => {
                    if source.referent_affinity.is_empty() {
                        return Err(planner_error(
                            "a static argument run word has no derived referent owners",
                        ));
                    }
                    (None, source.referent_affinity.clone())
                }
            };
            children.push(PlannedAggregateChild {
                position: *ordinal,
                origin,
                field_identity: None,
                lifetime: if owners.contains(&BoundaryReferentOwner::InvocationArena) {
                    PlannedReferentLifetime::ActivationOwned
                } else {
                    PlannedReferentLifetime::Persistent
                },
                owners,
            });
        }
        // A resolved relay resumes outside the constructing activation. Its
        // continuation record must therefore own every entry input the K body
        // reads, in addition to the worker captures. The response row supplies
        // their coordinate order, not their values. A relay names the owner that
        // forces its environment, so each force owner reads its own relay only:
        // two capturing workers at one seat resume with different inputs.
        let relays_at_seat = plan.pending_vis_settlements.protocol.as_ref()
            .into_iter()
            .flat_map(|protocol| protocol.relays.iter())
            .filter_map(|(relay, record)| match &record.resume {
                super::PendingVisRelayResume::Row { seat: target, row, .. }
                    if *target == seat => Some((*relay, row)),
                _ => None,
            })
            .collect::<Vec<_>>();
        for owner in force_owners {
            let mut owner_children = children.clone();
            let mut owner_declared = Cow::Borrowed(declared);
            let mut relay_inputs: Option<&[(u32, ContinuationSourceCoordinate, u32)]> = None;
            for (relay, row) in relays_at_seat.iter().filter(|(relay, _)| relay.owner == owner) {
                if row.k_capturing_worker() != key.capturing {
                    return Err(plan.capturing_worker_refusal(
                        owner,
                        super::closure_arguments::ClosureArgumentOwnerFamily::CheckedIhEnvironmentTransports,
                    ));
                }
                homed_relays.insert(*relay);
                if relay_inputs.is_some_and(|inputs| inputs != row.continuation_inputs()) {
                    plan.refuse_closure_argument_rooted(
                        owner,
                        super::closure_arguments::ClosureArgumentOwnerFamily::CheckedIhEnvironmentTransports,
                    )?;
                    return Err(planner_error(
                        "two relay continuations at one checked-IH seat disagree on their entry inputs",
                    ));
                }
                relay_inputs = Some(row.continuation_inputs());
            }
            if let Some(inputs) = relay_inputs {
                let ContinuationEmissionOwner::Specialization(id) = owner else {
                    return Err(planner_error(
                        "a relay-resumable checked-IH environment cannot hold its continuation's entry input in this owner",
                    ));
                };
                let unit = plan.continuation_units()?.into_iter().find(|unit| unit.id() == id)
                    .ok_or_else(|| planner_error(
                        "a relay-resumable checked-IH environment cannot hold its continuation's entry input in this owner",
                    ))?;
                let available = unit.continuation_inputs()?;
                if available.iter().enumerate().any(|(index, input)| input.ordinal as usize != index) {
                    return Err(planner_error("checked-IH force owner entry inputs are not dense by ordinal"));
                }
                let coordinates = available.iter().map(|input| (input.ordinal, input.coordinate))
                    .collect::<Vec<_>>();
                let matched = checked_ih_relay_input_ordinals(inputs, &coordinates)?;
                let mut declared = declared.to_vec();
                for ((_, coordinate, _), ordinal) in inputs.iter().zip(matched) {
                    let entry = &available[ordinal as usize];
                    if entry.referent_affinity.is_empty() {
                        return Err(planner_error(
                            "a relay-resumable checked-IH entry input has no derived referent owners",
                        ));
                    }
                    declared.push(SynthesizedAggregateNode::CheckedIhEntryInput {
                        ordinal: entry.ordinal,
                        coordinate: *coordinate,
                    });
                    let owners = entry.referent_affinity.clone();
                    owner_children.push(PlannedAggregateChild {
                        position: u32::try_from(owner_children.len()).map_err(|_| {
                            planner_capacity_error("checked-IH environment entry position exceeds the position space")
                        })?,
                        origin: None,
                        field_identity: None,
                        lifetime: if owners.contains(&BoundaryReferentOwner::InvocationArena) {
                            PlannedReferentLifetime::ActivationOwned
                        } else {
                            PlannedReferentLifetime::Persistent
                        },
                        owners,
                    });
                }
                owner_declared = Cow::Owned(declared);
            }
            let escapes = owner_children.iter().any(|child| {
                child.owners.contains(&BoundaryReferentOwner::InvocationArena)
            });
            let (meet, allocation) = if escapes {
                (PlannedReferentLifetime::ActivationOwned, PlannedAggregateAllocation::InvocationAggregate)
            } else {
                (PlannedReferentLifetime::Persistent, PlannedAggregateAllocation::PersistentGround)
            };
            records.push(PlannedAggregateOwnership {
                id: AggregateOccurrenceId(0),
                producer: AggregateOccurrenceProducer::SynthesizedUse {
                    owner,
                    seat,
                    path: SynthesizedAggregatePath::root(
                        SynthesizedAggregateRoot::CheckedIhCapturedEnvironment,
                    ),
                    role: SynthesizedAggregateRole::CheckedIhCapturedEnvironment,
                },
                owner: plan.semantic.function_owner(seat)?,
                // ⛔ Constructor, not Record, and the ROLE stays
                // `CheckedIhCapturedEnvironment` -- role is not shape. The
                // shape selects the POSITIONAL downstream path
                // (`Lowered::Constructor`, `record_fields: None`), under which
                // the field-identity preflight does not run and
                // `field_identity: None` is legitimate rather than merely
                // tolerated. A captured environment IS positionally identified:
                // the ci<->oi ordinal is the identity, and M6 consumes it as an
                // ordered projection, not by field name. Keeping the distinct
                // role is what preserves the separation from every other
                // synthesized use.
                shape: PlannedAggregateShape::Constructor,
                declared_children: Some(owner_declared),
                children: owner_children,
                meet,
                allocation,
            });
        }
    }
    // A relay whose owner forces no environment at its seat would resume from a
    // record without its entry inputs, and stop at run time.
    for (relay, record) in plan.pending_vis_settlements.protocol.as_ref()
        .into_iter()
        .flat_map(|protocol| protocol.relays.iter())
    {
        let super::PendingVisRelayResume::Row { row, .. } = &record.resume else { continue };
        if row.continuation_inputs().is_empty() || homed_relays.contains(relay) {
            continue;
        }
        plan.refuse_closure_argument_rooted(
            relay.owner,
            super::closure_arguments::ClosureArgumentOwnerFamily::CheckedIhEnvironmentTransports,
        )?;
        return Err(planner_error(
            "a relay resumes a checked-IH environment that its own owner does not force",
        ));
    }
    // One governed private Record per wrapped parent field and emission owner.
    // The source parent's meet above already includes this record's possible
    // owner, so allocation cannot discover a shorter-lived field after it.
    for disposition in plan.recursive_residual_dispositions.iter().filter(|entry| entry.wrapped()) {
        let children = recursive_residual_children(plan, disposition)?;
        let escapes = children.iter().any(|field| field.owners.contains(&BoundaryReferentOwner::InvocationArena));
        let (meet, allocation) = if escapes {
            (PlannedReferentLifetime::ActivationOwned, PlannedAggregateAllocation::InvocationAggregate)
        } else {
            (PlannedReferentLifetime::Persistent, PlannedAggregateAllocation::PersistentGround)
        };
        let declared_children = positional_capture_declared_children(disposition.field_count())?;
        records.push(PlannedAggregateOwnership {
            id: AggregateOccurrenceId(0),
            producer: AggregateOccurrenceProducer::SynthesizedUse {
                owner: disposition.owner,
                seat: disposition.parent,
                path: SynthesizedAggregatePath::root(SynthesizedAggregateRoot::RecursivePositionResidual)
                    .field(disposition.position),
                role: SynthesizedAggregateRole::RecursivePositionResidual,
            },
            owner: plan.semantic.function_owner(disposition.parent)?,
            shape: PlannedAggregateShape::Record,
            declared_children: Some(Cow::Borrowed(declared_children)),
            children, meet, allocation,
        });
    }
    for store in &plan.recursive_carrier_boxed_stores {
        let children = recursive_carrier_boxed_children(plan, store)?;
        let escapes = children.iter().any(|field| field.owners.contains(&BoundaryReferentOwner::InvocationArena));
        let (meet, allocation) = if escapes {
            (PlannedReferentLifetime::ActivationOwned, PlannedAggregateAllocation::InvocationAggregate)
        } else {
            (PlannedReferentLifetime::Persistent, PlannedAggregateAllocation::PersistentGround)
        };
        records.push(PlannedAggregateOwnership {
            id: AggregateOccurrenceId(0),
            producer: AggregateOccurrenceProducer::SynthesizedUse {
                owner: store.owner,
                seat: store.parent,
                path: SynthesizedAggregatePath::root(SynthesizedAggregateRoot::RecursivePositionResidual)
                    .field(store.position),
                role: SynthesizedAggregateRole::RecursivePositionResidual,
            },
            owner: plan.semantic.function_owner(store.parent)?,
            shape: PlannedAggregateShape::Record,
            declared_children: Some(Cow::Borrowed(positional_capture_declared_children(2)?)),
            children, meet, allocation,
        });
    }
    records.sort_by(|left, right| left.producer.cmp(&right.producer));
    for (index, record) in records.iter_mut().enumerate() {
        record.id = AggregateOccurrenceId(u32::try_from(index).map_err(|_| {
            planner_capacity_error("the aggregate occurrence population exceeds the identity space")
        })?);
    }
    Ok(records)
}

/// An initial scrutinee fact excludes cases only on first entry. Re-entry
/// through a reachable recursive case or a planned continuation supplies a
/// different scrutinee. So does a lifted recursive result in a reachable case:
/// it enters an enclosing match again, and the cases do not say which one, so
/// every match around it counts. Keep the initial value fact itself unchanged.
pub(super) fn computational_match_can_reenter(
    plan: &StaticTransitionPlan<'_>,
    origin: StaticOriginId,
    cases: &[crate::RuntimeComputationalMatchCase],
    initially_reachable: &[bool],
    continuation_origins: &mut Option<BTreeSet<StaticOriginId>>,
) -> Result<bool, CraneliftBackendError> {
    if initially_reachable.iter().all(|reachable| *reachable) {
        return Ok(false);
    }
    if cases.iter().zip(initially_reachable).any(|(case, reachable)| {
        *reachable && (!case.recursive_positions.is_empty() || holds_lifted_slot(&case.body))
    }) {
        return Ok(true);
    }
    if continuation_origins.is_none() {
        *continuation_origins = Some(plan.continuation_calls()?.iter()
            .map(|call| call.continuation_origin()).collect());
    }
    Ok(continuation_origins.as_ref().is_some_and(|origins| origins.contains(&origin)))
}

/// Whether a match in `body` has a case with a lifted recursive result.
fn holds_lifted_slot(body: &RuntimeExpr) -> bool {
    let mut pending = vec![body];
    while let Some(expr) = pending.pop() {
        if let RuntimeExpr::ComputationalMatch { cases, .. } = expr {
            if cases.iter().any(|case| !case.lifted_host_positions.is_empty()) {
                return true;
            }
        }
        pending.extend(super::brackets::direct_children(expr));
    }
    false
}

/// Whether an occurrence is reachable from one emitted body without entering
/// a nested closure or an ordinary Match arm the closed producer analysis
/// eliminated.
fn checked_ih_escape_subtree_contains(
    plan: &StaticTransitionPlan<'_>,
    root: StaticOriginId,
    needle: StaticOriginId,
) -> Result<bool, CraneliftBackendError> {
    EscapeSubtree::of(root).contains(plan, needle)
}

/// The walk behind [`checked_ih_escape_subtree_contains`], kept between questions
/// about one root. Each question goes on where the one before it stopped, so all
/// of them together read the children of an occurrence once.
struct EscapeSubtree {
    seen: BTreeSet<StaticOriginId>,
    pending: Vec<StaticOriginId>,
    /// The occurrence that ended the last question. Its children are still to be
    /// read: a walk that finds what it looks for does not look below it.
    unread: Option<StaticOriginId>,
    continuation_origins: Option<BTreeSet<StaticOriginId>>,
}

impl EscapeSubtree {
    fn of(root: StaticOriginId) -> Self {
        Self {
            seen: BTreeSet::new(),
            pending: vec![root],
            unread: None,
            continuation_origins: None,
        }
    }

    fn contains(
        &mut self,
        plan: &StaticTransitionPlan<'_>,
        needle: StaticOriginId,
    ) -> Result<bool, CraneliftBackendError> {
        if self.seen.contains(&needle) {
            return Ok(true);
        }
        loop {
            if let Some(origin) = self.unread {
                self.read_children(plan, origin)?;
                self.unread = None;
            }
            let Some(origin) = self.pending.pop() else {
                return Ok(false);
            };
            if self.seen.insert(origin) {
                self.unread = Some(origin);
                if origin == needle {
                    return Ok(true);
                }
            }
        }
    }

    fn read_children(
        &mut self,
        plan: &StaticTransitionPlan<'_>,
        origin: StaticOriginId,
    ) -> Result<(), CraneliftBackendError> {
        #[cfg(test)]
        super::closure::search_step();
        match plan.planned_occurrence_expr(origin)? {
            RuntimeExpr::Closure { .. } | RuntimeExpr::LexicalClosure { .. } => {}
            RuntimeExpr::Match { cases, .. } => {
                self.pending.push(plan.semantic.child_origin(origin, 0)?);
                for ordinal in 0..cases.len() {
                    match plan.planned_case_emission(origin, ordinal)?.map(|record| record.status) {
                        Some(super::CaseEmissionStatus::Reachable) => self.pending
                            .push(plan.semantic.child_origin(origin, 1 + ordinal)?),
                        Some(super::CaseEmissionStatus::Eliminated) => {}
                        None => {
                            return Err(planner_error(
                                "an ordinary Match in the checked-IH escape certificate has no case-emission verdict",
                            ));
                        }
                    }
                }
            }
            RuntimeExpr::ComputationalMatch { cases, .. } => {
                let scrutinee = plan.semantic.child_origin(origin, 0)?;
                self.pending.push(scrutinee);
                let mut match_scrutinees = BTreeMap::new();
                let fact = derive_case_producer_fact(
                    plan,
                    scrutinee,
                    &[],
                    &mut match_scrutinees,
                )?;
                let mut initially_reachable = Vec::with_capacity(cases.len());
                for ordinal in 0..cases.len() {
                    initially_reachable.push(match &fact.producers {
                        CaseProducerSet::Open => true,
                        CaseProducerSet::Closed(producers) => producers.contains(
                            &plan.case_constructor_identity(origin, ordinal)?,
                        ),
                    });
                }
                let reentry = computational_match_can_reenter(
                    plan, origin, cases, &initially_reachable, &mut self.continuation_origins,
                )?;
                for (ordinal, reachable) in initially_reachable.into_iter().enumerate() {
                    if reachable || reentry {
                        self.pending.push(plan.semantic.child_origin(origin, 1 + ordinal)?);
                    }
                }
            }
            _ => {
                if let Ok(children) = plan.semantic.child_origins(origin) {
                    self.pending.extend(children.iter().copied());
                }
            }
        }
        Ok(())
    }
}

/// Derive the exact checked-IH environment transports from the closed
/// continuation-unit occurrence graph.
///
/// A source unit supplies the sole force materialization at
/// `Specialization(source.id())`. A destination exists only when another
/// specialization's worker body contains both that source unit's result and its
/// producer constructor: the result can reach the constructor's recursive
/// position in that emitted body. The two containment checks are the existing
/// closed producer/escape certificate; neither lowering phase nor a reached
/// value participates.
/// Compute transport-source call identities before residual issuance. Only the
/// continuation/source plane decides membership; ownership records are checked
/// separately by the post-ownership transport builder.
/// A checked-IH source whose only apparent crossing is into the owner that
/// already emits the call. Such a crossing cannot mint a relocation, but its
/// result still escapes into that owner's worker and cannot acquire a response
/// owner merely because the transport source was correctly omitted. This is
/// the seed of the escaped-caller closure. A self transport outside that
/// closure is deferred separately, under the same sub-case, by
/// `static_response_phase_b_split_over`.
pub(super) fn checked_ih_self_emitter_source(
    plan: &StaticTransitionPlan<'_>,
    identity: &ContinuationCallIdentity,
) -> Result<bool, CraneliftBackendError> {
    let units = plan.continuation_units()?;
    let source = units.iter().find(|unit| unit.id() == identity.target())
        .ok_or_else(|| planner_error("a response demand has no checked-IH source unit"))?;
    if checked_ih_coordinate_run(plan, source)?.is_none() {
        return Ok(false);
    }
    let parent = source.producer_construct_origin();
    let result = source.producer_result_origin();
    for destination in &units {
        if destination.id() != source.id()
            && identity.emission_owner()
                == ContinuationEmissionOwner::Specialization(destination.id())
            && checked_ih_escape_subtree_contains(plan, destination.worker_body_origin(), parent)?
            && checked_ih_escape_subtree_contains(plan, destination.worker_body_origin(), result)?
        {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Issue each planned K call's physical emission owner once, before any
/// response or ownership plane reads a relocation. A crossing is decided by
/// closed unit-root escape geometry; aggregate ownership can only validate it.
pub(in crate::cranelift_backend::planning::static_transition) fn build_k_call_placement_plan(
    plan: &StaticTransitionPlan<'_>,
) -> Result<BTreeMap<ContinuationCallIdentity, KCallPlacement>, CraneliftBackendError> {
    let units = plan.continuation_units()?;
    let mut placements = plan.continuation_calls()?.into_iter()
        .map(|call| {
            let identity = call.identity();
            (identity.clone(), KCallPlacement::InPlace { emitter: identity.emission_owner() })
        })
        .collect::<BTreeMap<_, _>>();
    if placements.len() != plan.continuation_specialization_calls.len() {
        return Err(planner_error("two causal K calls share one placement identity"));
    }
    let mut subtrees = BTreeMap::new();
    for source in &units {
        if checked_ih_coordinate_run(plan, source)?.is_none() {
            continue;
        }
        let parent = source.producer_construct_origin();
        let identity = plan.continuation_call_binding_for(
            Some(source.emission_owner()), parent, source.continuation_origin(), source.producer_alternative(),
            source.recursive_position(),
        )?.ok_or_else(|| planner_error(
            "a checked-IH transport source has no causal call identity for its own producer edge",
        ))?;
        if identity.target() != source.id() || !placements.contains_key(&identity) {
            return Err(planner_error(
                "a checked-IH source has no matching recorded causal K call",
            ));
        }
        let mut destination = None;
        // Every per-S copy of a destination shares the origins the containment
        // geometry reads, so for a closure-argument-rooted source geometry only
        // says that a transport exists. The copy is the one that emitted this
        // source, by planner identity: its emission-chain ancestor, or, for a
        // source a capturing worker emits, the unit that runs that worker's
        // body (Architect evt_1px780zs3hvq1, 1).
        let closure_argument_rooted = matches!(
            plan.continuation_emission_root(source.emission_owner())?,
            ContinuationEmissionOwner::ClosureArgument(_)
        );
        let mut geometric_hits = 0usize;
        let mut lineage_hits = 0usize;
        for candidate in &units {
            if candidate.id() == source.id() {
                continue;
            }
            let body = candidate.worker_body_origin();
            let subtree = subtrees.entry(body).or_insert_with(|| EscapeSubtree::of(body));
            if subtree.contains(plan, parent)?
                && subtree.contains(plan, source.producer_result_origin())?
            {
                if closure_argument_rooted {
                    geometric_hits += 1;
                    if !plan.continuation_emission_chain_contains(
                        source.emission_owner(),
                        ContinuationEmissionOwner::Specialization(candidate.id()),
                    )? && plan
                        .copied_emitting_worker(source.emission_owner(), candidate.id())?
                        .is_none()
                    {
                        continue;
                    }
                    lineage_hits += 1;
                    destination = Some(KCallPlacement::Transported {
                        destination: ContinuationEmissionOwner::Specialization(candidate.id()),
                        destination_unit: candidate.id(),
                    });
                    continue;
                }
                // K-call placement is not re-issued per closure-argument
                // specialization: every per-S copy shares the source origins
                // this geometry reads, so a transport whose source or
                // destination is ClosureArgument-rooted refuses by name.
                plan.refuse_closure_argument_rooted(
                    source.emission_owner(),
                    super::closure_arguments::ClosureArgumentOwnerFamily::CheckedIhEnvironmentTransports,
                )?;
                plan.refuse_closure_argument_rooted(
                    candidate.emission_owner(),
                    super::closure_arguments::ClosureArgumentOwnerFamily::CheckedIhEnvironmentTransports,
                )?;
                let decision = KCallPlacement::Transported {
                    destination: ContinuationEmissionOwner::Specialization(candidate.id()),
                    destination_unit: candidate.id(),
                };
                if destination.replace(decision).is_some() {
                    return Err(planner_error(
                        "one K call is transported into two destination units; it has no single emission placement",
                    ));
                }
            }
        }
        // A closure-argument-rooted source whose geometric destinations hold
        // no copy of its emitter, or several, has no placement within its
        // lineage, and refuses by name.
        if closure_argument_rooted && geometric_hits > 0 && lineage_hits != 1 {
            plan.refuse_closure_argument_rooted(
                source.emission_owner(),
                super::closure_arguments::ClosureArgumentOwnerFamily::CheckedIhEnvironmentTransports,
            )?;
        }
        if let Some(decision @ KCallPlacement::Transported { destination_unit, .. }) = destination {
            if destination_unit == source.id() {
                return Err(planner_error(
                    "a K-call transport targets its own source worker",
                ));
            }
            placements.insert(identity, decision);
        }
    }
    Ok(placements)
}

pub(in crate::cranelift_backend::planning::static_transition) fn derive_checked_ih_transport_source_population(
    plan: &StaticTransitionPlan<'_>,
) -> Result<BTreeSet<ContinuationCallIdentity>, CraneliftBackendError> {
    Ok(plan.k_call_placements.iter()
        .filter(|(_, placement)| matches!(placement, KCallPlacement::Transported { .. }))
        .map(|(identity, _)| identity.clone())
        .collect())
}

pub(in crate::cranelift_backend::planning::static_transition) fn build_checked_ih_environment_transports(
    plan: &StaticTransitionPlan<'_>,
) -> Result<Vec<CheckedIhEnvironmentTransport>, CraneliftBackendError> {
    let units = plan.continuation_units()?;
    let mut transports = Vec::new();
    let mut subtrees = BTreeMap::new();
    for source in &units {
        let Some((key, _)) = checked_ih_coordinate_run(plan, source)? else {
            continue;
        };
        let seat = key.seat;
        let source_owner = ContinuationEmissionOwner::Specialization(source.id());
        let source_record = plan
            .aggregate_ownership
            .iter()
            .find(|record| {
                matches!(
                    record.producer,
                    AggregateOccurrenceProducer::SynthesizedUse {
                        owner,
                        seat: record_seat,
                        role: SynthesizedAggregateRole::CheckedIhCapturedEnvironment,
                        ..
                    } if owner == source_owner && record_seat == seat
                )
            })
            .ok_or_else(|| {
                planner_error("a checked-IH transport source has no force-owner environment record")
            })?;
        let parent = source.producer_construct_origin();
        let source_call_identity = plan
            .continuation_call_binding_for(
                Some(source.emission_owner()),
                parent,
                source.continuation_origin(),
                source.producer_alternative(),
                source.recursive_position(),
            )?
            .ok_or_else(|| {
                planner_error(
                    "a checked-IH transport source has no causal call identity for its own producer edge",
                )
            })?;
        if source_call_identity.target() != source.id() {
            return Err(planner_error(
                "a checked-IH transport's causal identity targets a different specialization than its force materialization",
            ));
        }
        let parent_record = plan
            .aggregate_ownership
            .iter()
            .find(|record| {
                record.producer == AggregateOccurrenceProducer::Source(parent)
                    && record.shape == PlannedAggregateShape::Constructor
            })
            .ok_or_else(|| {
                planner_error(
                    "a checked-IH transport source has no producer-constructor ownership record",
                )
            })?;
        let recursive_position = source.recursive_position();
        let parent_child = parent_record
            .children
            .iter()
            .find(|child| child.position == recursive_position)
            .ok_or_else(|| {
                planner_error(
                    "a checked-IH transport's recursive position is absent from its producer constructor",
                )
            })?;
        if parent_child.origin != Some(seat) {
            return Err(planner_error(
                "a checked-IH transport's stable closure seat is not the source constructor child at its recursive position",
            ));
        }
        if source_record.meet > parent_record.meet {
            return Err(planner_error(
                "a force-materialized checked-IH environment is shorter-lived than the producer crossing it must replace",
            ));
        }

        let (recorded_destination, destination_unit) =
            match plan.k_call_placement(&source_call_identity)? {
                KCallPlacement::InPlace { .. } => continue,
                KCallPlacement::Transported { destination, destination_unit } => {
                    (destination, destination_unit)
                }
            };
        let destination = units.iter().find(|unit| unit.id() == destination_unit)
            .ok_or_else(|| planner_error("a recorded K-call destination has no continuation unit"))?;
        if destination.id() == source.id()
            || recorded_destination != ContinuationEmissionOwner::Specialization(destination.id())
        {
            return Err(planner_error(
                "a recorded K-call transport names its source unit or the wrong destination owner",
            ));
        }
        for destination in std::iter::once(destination) {
            let body = destination.worker_body_origin();
            // Ownership validates the recorded destination; it does not
            // search other units or choose a new owner here.
            let subtree = subtrees.entry(body).or_insert_with(|| EscapeSubtree::of(body));
            if !subtree.contains(plan, parent)?
                || !subtree.contains(plan, source.producer_result_origin())?
            {
                return Err(planner_error(
                    "a recorded K-call destination lacks its checked escape geometry",
                ));
            }
            let destination_owner = recorded_destination;
            if plan.aggregate_ownership.iter().any(|record| {
                matches!(
                    record.producer,
                    AggregateOccurrenceProducer::SynthesizedUse {
                        owner,
                        seat: record_seat,
                        role: SynthesizedAggregateRole::CheckedIhCapturedEnvironment,
                        ..
                    } if owner == destination_owner && record_seat == seat
                )
            }) {
                return Err(planner_error(
                    "a checked-IH transport destination also owns an environment record for the transported seat; transport must not become a second emission",
                ));
            }
            // The scope context of a closure-argument-rooted source's root;
            // `None` for any other root.
            let source_scope_context = match plan.continuation_emission_root(source.emission_owner())? {
                ContinuationEmissionOwner::ClosureArgument(root) => {
                    Some(plan.closure_argument_specialization(root)?.scope_context())
                }
                _ => None,
            };
            // The capturing worker whose body the destination runs, when that
            // worker is this source's emitter.
            let copied_worker = plan.copied_emitting_worker(source.emission_owner(), destination.id())?;
            let mut continuation_input_morphism = Vec::new();
            let mut seen_indices = BTreeSet::new();
            for (position, input) in source.continuation_inputs()?.into_iter().enumerate() {
                if u32::try_from(position).ok() != Some(input.ordinal) {
                    return Err(planner_error(
                        "a checked-IH transport source's continuation inputs are not in ordinal order",
                    ));
                }
                let destination = match input.availability.direct_emission {
                    Some(ContinuationEnvironmentClaim::CurrentLexical {
                        emission_owner,
                        producer_result_origin,
                        emission_origin,
                        lexical_environment_origin,
                        nearest_alias_index,
                    }) => {
                        if ContinuationEmissionOwner::Predeclared(emission_owner)
                            != source.emission_owner()
                            || producer_result_origin != source.producer_result_origin()
                            || emission_origin != parent
                            || lexical_environment_origin != body
                        {
                            return Err(planner_error(
                                "a checked-IH transport input's current-lexical claim names different source or destination endpoints than the transport edge",
                            ));
                        }
                        CheckedIhTransportInputDestination::LexicalEnvironment(nearest_alias_index)
                    }
                    // A closure-argument-rooted source's own lexical claim: its
                    // specialization is the source root's scope context, or the
                    // worker whose body the destination runs, and the
                    // destination is the copy placed within the source's
                    // lineage. It maps into the destination's lexical
                    // environment as the current-lexical claim does.
                    Some(ContinuationEnvironmentClaim::ClosureArgumentLexical {
                        specialization,
                        producer_result_origin,
                        emission_origin,
                        lexical_environment_origin,
                        nearest_alias_index,
                    }) if source_scope_context == Some(specialization)
                        || copied_worker == Some(specialization) =>
                    {
                        if producer_result_origin != source.producer_result_origin()
                            || emission_origin != parent
                            || lexical_environment_origin != body
                        {
                            return Err(planner_error(
                                "a checked-IH transport input's closure-argument lexical claim names different source or destination endpoints than the transport edge",
                            ));
                        }
                        CheckedIhTransportInputDestination::LexicalEnvironment(nearest_alias_index)
                    }
                    // A static run word in the emitting worker's own frame,
                    // which the destination holds at the same position.
                    Some(ContinuationEnvironmentClaim::EntryFrame {
                        frame: ContinuationFrameIdentity::ClosureArgument(specialization),
                        declared_slot,
                    }) if copied_worker == Some(specialization) => {
                        #[cfg(feature = "px8-ds-test-support")]
                        let declared_slot = super::closure_arguments::mutated_transport_entry_slot(declared_slot);
                        CheckedIhTransportInputDestination::EntryFrame(plan.copied_worker_run_slot(
                            specialization, destination.id(), input.coordinate, declared_slot,
                        )?)
                    }
                    // Any other closure-argument claim is not owned by this
                    // transport; it refuses by name.
                    Some(ContinuationEnvironmentClaim::ClosureArgumentLexical { specialization, .. })
                    | Some(ContinuationEnvironmentClaim::EntryFrame {
                        frame: ContinuationFrameIdentity::ClosureArgument(specialization),
                        ..
                    }) => {
                        return Err(plan.closure_argument_unowned_family_refusal(
                            specialization,
                            super::closure_arguments::ClosureArgumentOwnerFamily::CheckedIhEnvironmentTransports,
                        ));
                    }
                    Some(ContinuationEnvironmentClaim::EntryFrame {
                        frame:
                            ContinuationFrameIdentity::GeneratedContext {
                                specialization,
                                worker_body_origin,
                                ..
                            },
                        declared_slot,
                    }) => {
                        if specialization != destination.id() || worker_body_origin != body {
                            return Err(planner_error(
                                "a checked-IH transport input's entry-frame claim names a different generated destination than the transport edge",
                            ));
                        }
                        CheckedIhTransportInputDestination::EntryFrame(declared_slot)
                    }
                    Some(ContinuationEnvironmentClaim::EntryFrame {
                        frame: ContinuationFrameIdentity::Predeclared(_),
                        ..
                    })
                    | None => {
                        return Err(planner_error(format!(
                            "checked-IH transport source {:?} to destination {:?} input {} at {:?} has no morphism into destination body {body:?}; availability is {:?}",
                            source.id(),
                            destination.id(),
                            input.ordinal,
                            input.coordinate,
                            input.availability,
                        )));
                    }
                };
                if !seen_indices.insert(destination) {
                    return Err(planner_error(
                        "two checked-IH transport inputs map to one destination environment coordinate",
                    ));
                }
                continuation_input_morphism.push((
                    input.ordinal, input.coordinate, parent, destination,
                ));
            }
            transports.push(CheckedIhEnvironmentTransport {
                source_owner,
                source_specialization: source.id(),
                source_call_identity: source_call_identity.clone(),
                seat,
                source_result_origin: source.producer_result_origin(),
                source_worker_body_origin: source.worker_body_origin(),
                source_continuation_origin: source.continuation_origin(),
                source_recursive_position: source.recursive_position(),
                destination_owner,
                destination_body_origin: body,
                destination_construct_origin: parent,
                recursive_position,
                source_record: source_record.id,
                source_lifetime: source_record.meet,
                destination_lifetime: parent_record.meet,
                continuation_input_morphism,
            });
        }
    }
    transports.sort();
    if transports.windows(2).any(|pair| pair[0] == pair[1]) {
        return Err(planner_error(
            "the checked-IH transport derivation issued one two-endpoint edge twice",
        ));
    }
    Ok(transports)
}

pub(in crate::cranelift_backend::planning::static_transition) fn validate_checked_ih_environment_transports(
    plan: &StaticTransitionPlan<'_>,
    transports: &[CheckedIhEnvironmentTransport],
) -> Result<(), CraneliftBackendError> {
    if transports != build_checked_ih_environment_transports(plan)? {
        return Err(planner_error(
            "checked-IH environment transports are not the exact closed escape derivation",
        ));
    }
    Ok(())
}

fn derive_active_resume_lineage(
    plan: &StaticTransitionPlan<'_>,
    origin: StaticOriginId,
    target: StaticOriginId,
    active_lineage: &[StaticOriginId],
    found: &mut Vec<Vec<StaticOriginId>>,
) -> Result<(), CraneliftBackendError> {
    if origin == target {
        found.push(active_lineage.to_vec());
        return Ok(());
    }
    let expr = plan.planned_occurrence_expr(origin)?;
    let children = plan.semantic.child_origins(origin)?.to_vec();
    if let RuntimeExpr::ComputationalMatch { cases, .. } = expr {
        let scrutinee = children
            .first()
            .copied()
            .ok_or_else(|| planner_error("a computational frame has no forward scrutinee child"))?;
        let mut nested = active_lineage.to_vec();
        nested.push(origin);
        derive_active_resume_lineage(plan, scrutinee, target, &nested, found)?;
        if children.len() != cases.len() + 1 {
            return Err(planner_error(
                "a computational frame's forward child run disagrees with its cases",
            ));
        }
        for body in children.iter().skip(1).copied() {
            // The frame itself has been consumed before its selected body runs.
            // A terminal value from that body resumes the already-active outer
            // lineage, not the frame whose case is being evaluated.
            derive_active_resume_lineage(plan, body, target, active_lineage, found)?;
        }
    } else {
        for child in children {
            derive_active_resume_lineage(plan, child, target, active_lineage, found)?;
        }
    }
    Ok(())
}

fn exact_zero_argument_self_resumption(
    plan: &StaticTransitionPlan<'_>,
    case_body: StaticOriginId,
    binding: CheckedIhBinding,
    binder_provenance: &BTreeMap<StaticOriginId, CheckedBinderResolution>,
) -> Result<
    Option<(
        StaticOriginId,
        StaticOriginId,
        StaticOriginId,
        CheckedIhImmediateKBindingLocator,
    )>,
    CraneliftBackendError,
> {
    let mut pending = vec![case_body];
    let mut found = Vec::new();
    while let Some(origin) = pending.pop() {
        if matches!(
            plan.planned_occurrence_expr(origin)?,
            RuntimeExpr::CheckedComputationalIHInvocation { .. }
        ) {
            let call_origin = plan.semantic.child_origin(origin, 0)?;
            if let RuntimeExpr::Call { args, .. } = plan.planned_occurrence_expr(call_origin)? {
                if args.is_empty() {
                    let callee_origin = plan.semantic.child_origin(call_origin, 0)?;
                    if let Some(resolution) = binder_provenance.get(&callee_origin).copied() {
                        if resolution.provenance
                            == CheckedBinderProvenance::InductionHypothesis(binding)
                        {
                            found.push((
                                origin,
                                call_origin,
                                callee_origin,
                                CheckedIhImmediateKBindingLocator {
                                    invocation_origin: origin,
                                    callee_origin,
                                    environment_domain:
                                        CheckedIhKAvailabilityDomain::ImmediateInvocationEnvironment,
                                    environment_index: resolution.immediate_environment_index,
                                },
                            ));
                        }
                    }
                }
            }
        }
        pending.extend(plan.semantic.child_origins(origin)?.iter().rev().copied());
    }
    match found.as_slice() {
        [] => Ok(None),
        [one] => Ok(Some(one.clone())),
        _ => Err(planner_error(
            "one checked recursive case exposes the same zero-argument self-resumption more than once",
        )),
    }
}

fn next_self_resumption_construct(
    plan: &StaticTransitionPlan<'_>,
    case_body: StaticOriginId,
    invocation_origin: StaticOriginId,
    next_active_frame: StaticOriginId,
    recursive_position: usize,
) -> Result<Option<StaticOriginId>, CraneliftBackendError> {
    let RuntimeExpr::ComputationalMatch { cases, .. } =
        plan.planned_occurrence_expr(next_active_frame)?
    else {
        return Err(planner_error(
            "a continuation-inheritance outer frame is not computational",
        ));
    };
    let mut found = Vec::new();
    let mut pending = vec![case_body];
    while let Some(origin) = pending.pop() {
        if let RuntimeExpr::Construct { args, .. } = plan.planned_occurrence_expr(origin)? {
            if args.get(recursive_position).is_some()
                && plan.semantic.child_origin(origin, recursive_position)? == invocation_origin
            {
                let constructor = plan.constructor_symbol_identity(origin)?;
                let selects_recursive_case =
                    cases
                        .iter()
                        .enumerate()
                        .try_fold(false, |selected, (alternative, case)| {
                            Ok::<_, CraneliftBackendError>(
                                selected
                                    || (case.recursive_positions.contains(&recursive_position)
                                        && plan.case_constructor_identity(
                                            next_active_frame,
                                            alternative,
                                        )? == constructor),
                            )
                        })?;
                if selects_recursive_case {
                    found.push(origin);
                }
            }
        }
        pending.extend(plan.semantic.child_origins(origin)?.iter().rev().copied());
    }
    match found.as_slice() {
        [] => Ok(None),
        [origin] => Ok(Some(*origin)),
        _ => Err(planner_error(
            "one self-resumption invocation feeds more than one constructor for the next active frame",
        )),
    }
}

fn fresh_result_destination(
    plan: &StaticTransitionPlan<'_>,
    active_frame: StaticOriginId,
    binder_provenance: &BTreeMap<StaticOriginId, CheckedBinderResolution>,
) -> Result<Option<CheckedIhFreshResultDestination>, CraneliftBackendError> {
    let RuntimeExpr::ComputationalMatch { cases, .. } =
        plan.planned_occurrence_expr(active_frame)?
    else {
        return Err(planner_error(
            "a continuation-inheritance active frame is not computational",
        ));
    };
    let mut found = Vec::new();
    for (alternative, case) in cases.iter().enumerate() {
        // A recursive case binds induction hypotheses, not the ordinary fresh
        // result accepted by Ret. We do not identify Ret by spelling or tag;
        // the exact ordinary ConstructorChild -> lexical capture proof below is
        // what distinguishes the destination.
        if !case.recursive_positions.is_empty() {
            continue;
        }
        let layout = CheckedCaseBinderLayout::for_case(case)?;
        let case_body = plan.semantic.child_origin(active_frame, 1 + alternative)?;
        let mut pending = vec![case_body];
        while let Some(origin) = pending.pop() {
            if matches!(
                plan.planned_occurrence_expr(origin)?,
                RuntimeExpr::LexicalClosure { .. }
            ) {
                if let Some(environment) = plan.predeclared_boundary_closure_environment(origin)? {
                    if environment.params().len() != 1 {
                        return Err(planner_error(
                            "a fresh-result destination closure is not the distinct one-parameter ordinary operation",
                        ));
                    }
                    // A predeclared environment's words are its literal's
                    // occurrences; a run word has no binder to inherit.
                    for (capture_ordinal, capture_occurrence) in
                        environment.capture_words().iter().enumerate().filter_map(|(ordinal, word)| match word {
                            super::continuations::ClosureCaptureWord::Occurrence(origin) => Some((ordinal, *origin)),
                            super::continuations::ClosureCaptureWord::StaticArgumentRun { .. } => None,
                        })
                    {
                        let Some(
                            provenance @ CheckedBinderProvenance::ConstructorChild {
                                frame_origin,
                                field_position,
                            },
                        ) = binder_provenance
                            .get(&capture_occurrence)
                            .map(|resolution| resolution.provenance)
                        else {
                            continue;
                        };
                        if frame_origin != active_frame {
                            continue;
                        }
                        let binder_index = layout
                            .induction_hypotheses
                            .len()
                            .checked_add(field_position as usize)
                            .ok_or_else(|| {
                                planner_capacity_error(
                                    "fresh-result constructor-child binder index exhausted",
                                )
                            })?;
                        if layout.role_at(binder_index)
                            != (CheckedCaseBinderRole::ConstructorChild { field_position })
                        {
                            return Err(planner_error(
                                "a fresh-result capture's binder is not the exact ordinary ConstructorChild issued by the case layout",
                            ));
                        }
                        let capture_ordinal = u32::try_from(capture_ordinal).map_err(|_| {
                            planner_capacity_error("fresh-result lexical capture ordinal exhausted")
                        })?;
                        let mut body_capture_reads = binder_provenance
                            .iter()
                            .filter_map(|(read_origin, held)| {
                                (held.provenance
                                    == CheckedBinderProvenance::LexicalClosureCapture {
                                        closure_origin: origin,
                                        capture_ordinal,
                                        source_origin: capture_occurrence,
                                    })
                                .then_some(*read_origin)
                            })
                            .collect::<Vec<_>>();
                        body_capture_reads.sort_unstable();
                        if body_capture_reads.is_empty() {
                            // A descriptor whose captured constructor child is
                            // never read is the positive descriptor-only
                            // exclusion, not a destination candidate.
                            #[cfg(feature = "px8-ds-test-support")]
                            if CONTINUATION_INHERITANCE_OBSERVATION_ACTIVE.with(Cell::get) {
                                CONTINUATION_INHERITANCE_DESCRIPTOR_ONLY_EXCLUSIONS
                                    .with(|count| count.set(count.get() + 1));
                            }
                            continue;
                        }
                        found.push((
                            case_body,
                            provenance,
                            CheckedIhFreshResultCapture {
                                closure_environment_record: environment.record(),
                                closure_origin: environment.seat(),
                                closure_body_origin: environment.body_origin(),
                                closure_parameter_count: u32::try_from(environment.params().len())
                                    .map_err(|_| {
                                        planner_capacity_error(
                                            "fresh-result closure parameter count exhausted",
                                        )
                                    })?,
                                capture_ordinal,
                                capture_occurrence,
                                body_capture_reads,
                            },
                        ));
                    }
                }
            }
            pending.extend(plan.semantic.child_origins(origin)?.iter().rev().copied());
        }
    }
    let Some(&(ret_case_body_origin, constructor_child, _)) = found.first() else {
        return Ok(None);
    };
    let mut captures = Vec::with_capacity(found.len());
    for (case_body, provenance, capture) in found {
        if case_body != ret_case_body_origin {
            return Err(planner_error(
                "one inherited continuation invocation has ordinary fresh-result captures in more than one non-recursive case",
            ));
        }
        if provenance != constructor_child {
            return Err(planner_error(
                "one inherited continuation invocation's fresh-result captures read more than one ordinary constructor child",
            ));
        }
        captures.push(capture);
    }
    captures.sort_by_key(|capture| (capture.closure_origin, capture.capture_ordinal));
    Ok(Some(CheckedIhFreshResultDestination {
        active_frame_origin: active_frame,
        ret_case_body_origin,
        constructor_child,
        captures,
    }))
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(in crate::cranelift_backend) enum StrictRetSinkStatus {
    Ready,
    PendingTopology,
    PendingCheckedControl,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(in crate::cranelift_backend) struct StrictRetSinkAssessment {
    pub ret_case_index: usize,
    pub ret_case_body_origin: StaticOriginId,
    pub ret_input_binder: CheckedBinderProvenance,
    pub status: StrictRetSinkStatus,
}

/// A logical unary Ret input forms its Tail descriptor irrespective of whether
/// lowering can install a strict sink. Only Ready authorizes the forward edge.
fn strict_ret_sink_assessment(
    plan: &StaticTransitionPlan<'_>,
    active_frame: StaticOriginId,
) -> Result<Option<StrictRetSinkAssessment>, CraneliftBackendError> {
    let RuntimeExpr::ComputationalMatch { cases, .. } =
        plan.planned_occurrence_expr(active_frame)?
    else {
        return Err(planner_error(
            "a forward Ret producer frame is not computational",
        ));
    };
    let mut sinks = Vec::new();
    for (alternative, case) in cases.iter().enumerate() {
        if !case.recursive_positions.is_empty()
            || case.argument_binders != 1
            || case.constructor != plan.process_symbols.itree_ret
        {
            continue;
        }
        let layout = CheckedCaseBinderLayout::for_case(case)?;
        if layout.role_at(0) != (CheckedCaseBinderRole::ConstructorChild { field_position: 0 }) {
            return Err(planner_error(
                "a forward Ret producer case does not bind ConstructorChild field zero",
            ));
        }
        sinks.push((alternative, case));
    }
    let (ret_case_index, return_case) = match sinks.as_slice() {
        [] => return Ok(None),
        [sink] => *sink,
        _ => return Err(planner_error(
            "one forward Ret producer frame has more than one strict Ret sink",
        )),
    };
    let exact_visible = cases.len() == 2
        && cases
            .iter()
            .filter(|case| case.constructor == plan.process_symbols.itree_vis)
            .count() == 1;
    let status = if !exact_visible {
        StrictRetSinkStatus::PendingTopology
    } else {
        // These are the same four marker populations previously checked by
        // the carried lowering sink filter. Collection failure is not Ready.
        let mut frames = BTreeMap::new();
        let no_frames = super::super::collect_checked_subcontinuation_frames(
            &return_case.body, &mut frames,
        ).is_ok() && frames.is_empty();
        let mut markers = super::super::CheckedOrientedMarkerSets::default();
        let no_oriented_markers = super::super::collect_checked_oriented_markers(
            &return_case.body, &mut markers, "<source-case>", &mut Vec::new(),
        ).is_ok()
            && markers.recursive_calls.is_empty()
            && markers.computational_ih_slots.is_empty()
            && markers.computational_ih_calls.is_empty();
        if no_frames && no_oriented_markers {
            StrictRetSinkStatus::Ready
        } else {
            StrictRetSinkStatus::PendingCheckedControl
        }
    };
    Ok(Some(StrictRetSinkAssessment {
        ret_case_index,
        ret_case_body_origin: plan.semantic.child_origin(active_frame, 1 + ret_case_index)?,
        ret_input_binder: CheckedBinderProvenance::ConstructorChild {
            frame_origin: active_frame,
            field_position: 0,
        },
        status,
    }))
}

impl StaticTransitionPlan<'_> {
    /// The first Tail producer-to-Ret member whose producer call lies in
    /// `body` and whose governed certificate entry lies outside it, unless a
    /// bracket settlement owns the member. Returns `(producer, entry)`.
    ///
    /// The forward edge such a member forms replaces the entry's own arrival.
    /// That replacement holds only while the producer and the entry are
    /// lowered in one composed eliminator.
    pub(in crate::cranelift_backend) fn forward_ret_entry_outside(
        &self,
        body: &std::collections::BTreeSet<StaticOriginId>,
    ) -> Result<Option<(StaticOriginId, StaticOriginId)>, CraneliftBackendError> {
        for (coordinate, confluence) in &self.checked_ih_generated_entry_confluences {
            if !matches!(confluence.projection.route(), CheckedIhGeneratedEntryRoute::TailProducerToRet)
                || body.contains(&coordinate.invocation_origin)
            {
                continue;
            }
            for (identity, tail) in &confluence.members {
                let Some(tail) = tail else { continue };
                if !body.contains(&tail.source.invocation_origin)
                    || self.bracket_settlement_owning_continuation(identity)?.is_some()
                {
                    continue;
                }
                return Ok(Some((tail.source.invocation_origin, coordinate.invocation_origin)));
            }
        }
        Ok(None)
    }

    pub(in crate::cranelift_backend) fn strict_ret_sink_assessment(
        &self,
        active_frame: StaticOriginId,
    ) -> Result<Option<StrictRetSinkAssessment>, CraneliftBackendError> {
        strict_ret_sink_assessment(self, active_frame)
    }
}

pub(in crate::cranelift_backend) fn plane_has_pending_checked_control_ret_sink(
    plan: &StaticTransitionPlan<'_>,
) -> Result<bool, CraneliftBackendError> {
    for occurrence in plan.source_occurrences.iter().flatten() {
        if !matches!(occurrence.expr, RuntimeExpr::ComputationalMatch { .. }) {
            continue;
        }
        if strict_ret_sink_assessment(plan, occurrence.static_origin)?
            .is_some_and(|assessment| assessment.status == StrictRetSinkStatus::PendingCheckedControl)
        {
            return Ok(true);
        }
    }
    Ok(false)
}

fn checked_ih_strict_ret_sink(
    plan: &StaticTransitionPlan<'_>,
    active_frame: StaticOriginId,
) -> Result<Option<(StaticOriginId, CheckedBinderProvenance)>, CraneliftBackendError> {
    Ok(strict_ret_sink_assessment(plan, active_frame)?
        .map(|assessment| (assessment.ret_case_body_origin, assessment.ret_input_binder)))
}

fn validate_fresh_result_disjointness(
    transport: &CheckedIhEnvironmentTransport,
    destination: &CheckedIhFreshResultDestination,
) -> Result<(), CraneliftBackendError> {
    let earlier_result = transport.source_result_origin;
    let mut destination_origins = vec![
        destination.active_frame_origin,
        destination.ret_case_body_origin,
    ];
    for capture in &destination.captures {
        destination_origins.extend([
            capture.closure_origin,
            capture.closure_body_origin,
            capture.capture_occurrence,
        ]);
        destination_origins.extend(capture.body_capture_reads.iter().copied());
    }
    if destination_origins.contains(&earlier_result) {
        return Err(planner_error(
            "an earlier transport source result was substituted into the fresh-result destination",
        ));
    }
    Ok(())
}

fn derive_checked_ih_continuation_inheritance(
    plan: &StaticTransitionPlan<'_>,
    transport: &CheckedIhEnvironmentTransport,
    binder_provenance: &BTreeMap<StaticOriginId, CheckedBinderResolution>,
) -> Result<Option<CheckedIhContinuationInheritance>, CraneliftBackendError> {
    let ContinuationEmissionOwner::Specialization(destination_specialization) =
        transport.destination_owner
    else {
        return Ok(None);
    };
    let destination_unit = plan
        .continuation_units()?
        .into_iter()
        .find(|unit| unit.id() == destination_specialization)
        .ok_or_else(|| {
            planner_error(
                "a checked-IH transport destination owner has no continuation specialization",
            )
        })?;
    if destination_unit.worker_body_origin() != transport.destination_body_origin {
        return Err(planner_error(
            "a checked-IH transport destination body disagrees with its specialization owner",
        ));
    }

    let seed = [destination_unit.continuation_origin()];
    let mut lineages = Vec::new();
    derive_active_resume_lineage(
        plan,
        transport.destination_body_origin,
        transport.destination_construct_origin,
        &seed,
        &mut lineages,
    )?;
    let [initial_active_lineage] = lineages.as_slice() else {
        if lineages.is_empty() {
            return Ok(None);
        }
        return Err(planner_error(
            "one transport destination construct has more than one forward active-frame lineage",
        ));
    };
    let recursive_position = usize::try_from(transport.recursive_position)
        .map_err(|_| planner_capacity_error("checked-IH transport recursive position exhausted"))?;
    let mut active_lineage = initial_active_lineage.clone();
    let mut construct_origin = transport.destination_construct_origin;
    let mut steps = Vec::new();
    let bound = plan
        .source_occurrences
        .len()
        .checked_add(1)
        .ok_or_else(|| planner_capacity_error("checked-IH inheritance depth exhausted"))?;

    while steps.len() < bound {
        let Some(active_frame) = active_lineage.last().copied() else {
            return Ok(None);
        };
        let RuntimeExpr::Construct { args, .. } = plan.planned_occurrence_expr(construct_origin)?
        else {
            return Err(planner_error(
                "a checked-IH inheritance step does not begin at a constructor",
            ));
        };
        if args.get(recursive_position).is_none() {
            return Err(planner_error(
                "a checked-IH inheritance step has no declared recursive child",
            ));
        }
        let recursive_child_origin = plan
            .semantic
            .child_origin(construct_origin, recursive_position)?;
        if steps.is_empty() && recursive_child_origin != transport.seat {
            return Err(planner_error(
                "a checked-IH transport destination field no longer contains its exact captured continuation seat",
            ));
        }

        let RuntimeExpr::ComputationalMatch { cases, .. } =
            plan.planned_occurrence_expr(active_frame)?
        else {
            return Err(planner_error(
                "a checked-IH inheritance step resumes a non-computational active frame",
            ));
        };
        let constructor = plan.constructor_symbol_identity(construct_origin)?;
        let mut selected = Vec::new();
        for (alternative, case) in cases.iter().enumerate() {
            if plan.case_constructor_identity(active_frame, alternative)? == constructor
                && case.recursive_positions.contains(&recursive_position)
            {
                selected.push((alternative, case));
            }
        }
        let [(alternative, _selected_case)] = selected.as_slice() else {
            if selected.is_empty() {
                return Ok(None);
            }
            return Err(planner_error(
                "one inherited constructor selects more than one recursive active-frame case",
            ));
        };
        let selected_case_body_origin =
            plan.semantic.child_origin(active_frame, 1 + alternative)?;
        let binding = CheckedIhBinding {
            frame_origin: active_frame,
            recursive_position: transport.recursive_position,
        };
        let Some((invocation_origin, call_origin, callee_origin, immediate_k_locator)) =
            exact_zero_argument_self_resumption(
                plan,
                selected_case_body_origin,
                binding,
                binder_provenance,
            )?
        else {
            return Ok(None);
        };
        steps.push(CheckedIhSelfResumptionStep {
            construct_origin,
            active_frame_origin: active_frame,
            recursive_child_origin,
            selected_alternative: u32::try_from(*alternative).map_err(|_| {
                planner_capacity_error("checked-IH selected alternative exhausted")
            })?,
            selected_case_body_origin,
            invocation_origin,
            call_origin,
            callee_origin,
            callee_binding: binding,
            immediate_k_locators: vec![immediate_k_locator],
        });

        if let Some(fresh_result_destination) =
            fresh_result_destination(plan, active_frame, binder_provenance)?
        {
            validate_fresh_result_disjointness(transport, &fresh_result_destination)?;
            return Ok(Some(CheckedIhContinuationInheritance {
                transport: transport.clone(),
                capability: CheckedIhCapabilityInheritance {
                    destination_owner: transport.destination_owner,
                    destination_body_origin: transport.destination_body_origin,
                    self_resumption_steps: steps,
                },
                fresh_result_destination,
            }));
        }

        active_lineage.pop();
        let Some(next_active_frame) = active_lineage.last().copied() else {
            return Ok(None);
        };
        let Some(next_construct) = next_self_resumption_construct(
            plan,
            selected_case_body_origin,
            invocation_origin,
            next_active_frame,
            recursive_position,
        )?
        else {
            return Ok(None);
        };
        construct_origin = next_construct;
    }
    Err(planner_error(
        "checked-IH continuation inheritance exceeded the finite source-occurrence depth bound",
    ))
}

pub(in crate::cranelift_backend::planning::static_transition) fn build_checked_ih_continuation_inheritances(
    plan: &StaticTransitionPlan<'_>,
) -> Result<Vec<CheckedIhContinuationInheritance>, CraneliftBackendError> {
    let binder_provenance = build_checked_binder_provenance(plan)?;
    let mut inheritances = Vec::new();
    for transport in &plan.checked_ih_environment_transports {
        if let Some(inheritance) =
            derive_checked_ih_continuation_inheritance(plan, transport, &binder_provenance)?
        {
            inheritances.push(inheritance);
        }
    }
    let mut keys = BTreeSet::new();
    for inheritance in &inheritances {
        let final_step = inheritance
            .capability
            .self_resumption_steps
            .last()
            .ok_or_else(|| {
                planner_error("an inherited continuation capability has no self-resumption step")
            })?;
        let [_final_locator] = final_step.immediate_k_locators.as_slice() else {
            return Err(planner_error(
                "one inherited continuation step does not have exactly one immediate K locator",
            ));
        };
        let key = (
            inheritance.transport.source_call_identity.clone(),
            inheritance.capability.destination_owner,
            inheritance.capability.destination_body_origin,
            final_step.callee_binding,
        );
        if !keys.insert(key) {
            return Err(planner_error(
                "one inherited continuation capability was issued twice for the same descendant invocation",
            ));
        }
    }
    Ok(inheritances)
}

pub(in crate::cranelift_backend::planning::static_transition) fn validate_checked_ih_continuation_inheritances(
    plan: &StaticTransitionPlan<'_>,
    inheritances: &[CheckedIhContinuationInheritance],
) -> Result<(), CraneliftBackendError> {
    #[cfg(feature = "px8-ds-test-support")]
    if inheritances.is_empty()
        && CONTINUATION_INHERITANCE_MUTATION.with(Cell::get)
            == CheckedIhContinuationInheritanceMutation::SuppressForInertness
    {
        return Ok(());
    }
    let binder_provenance = build_checked_binder_provenance(plan)?;
    let mut keys = BTreeSet::new();
    for inheritance in inheritances {
        let mut locator_keys = BTreeSet::new();
        if !plan
            .checked_ih_environment_transports
            .contains(&inheritance.transport)
        {
            return Err(planner_error(
                "a continuation-inheritance projection does not reference one exact existing transport endpoint",
            ));
        }
        validate_fresh_result_disjointness(
            &inheritance.transport,
            &inheritance.fresh_result_destination,
        )?;
        let [first_step, ..] = inheritance.capability.self_resumption_steps.as_slice() else {
            return Err(planner_error(
                "an inherited continuation capability has no self-resumption step",
            ));
        };
        if first_step.construct_origin != inheritance.transport.destination_construct_origin
            || first_step.recursive_child_origin != inheritance.transport.seat
        {
            return Err(planner_error(
                "the first continuation-inheritance step is not the transport's exact destination field",
            ));
        }
        for pair in inheritance.capability.self_resumption_steps.windows(2) {
            if pair[1].recursive_child_origin != pair[0].invocation_origin {
                return Err(planner_error(
                    "one continuation-inheritance self-resumption step is disconnected from its predecessor invocation",
                ));
            }
        }
        for step in &inheritance.capability.self_resumption_steps {
            if step.active_frame_origin != step.callee_binding.frame_origin
                || step.callee_binding.recursive_position
                    != inheritance.transport.recursive_position
            {
                return Err(planner_error(
                    "one continuation-inheritance step disagrees with its exact checked invocation binding",
                ));
            }
            let [locator] = step.immediate_k_locators.as_slice() else {
                return Err(planner_error(
                    "one inherited continuation step does not have exactly one immediate K locator",
                ));
            };
            if locator.environment_domain
                != CheckedIhKAvailabilityDomain::ImmediateInvocationEnvironment
            {
                return Err(planner_error(
                    "an immediate K locator names the wrong runtime environment domain",
                ));
            }
            if locator.invocation_origin != step.invocation_origin
                || locator.callee_origin != step.callee_origin
            {
                return Err(planner_error(
                    "an immediate K locator names a different descendant invocation or callee",
                ));
            }
            let Some((derived_invocation, derived_call, derived_callee, derived_locator)) =
                exact_zero_argument_self_resumption(
                    plan,
                    step.selected_case_body_origin,
                    step.callee_binding,
                    &binder_provenance,
                )?
            else {
                return Err(planner_error(
                    "an inherited continuation step has no forward-derived immediate K locator",
                ));
            };
            if (step.invocation_origin, step.call_origin, step.callee_origin)
                != (derived_invocation, derived_call, derived_callee)
                || locator != &derived_locator
            {
                return Err(planner_error(
                    "an immediate K locator does not equal its forward binder re-derivation",
                ));
            }
            if !locator_keys.insert(locator.clone()) {
                return Err(planner_error(
                    "one immediate K locator was issued more than once",
                ));
            }
        }
        let Some(final_step) = inheritance.capability.self_resumption_steps.last() else {
            return Err(planner_error(
                "an inherited continuation capability has no self-resumption step",
            ));
        };
        let [final_locator] = final_step.immediate_k_locators.as_slice() else {
            return Err(planner_error(
                "one inherited continuation step does not have exactly one immediate K locator",
            ));
        };
        if inheritance.capability.immediate_k_locator() != Some(final_locator) {
            return Err(planner_error(
                "the final inherited capability view does not expose its exact immediate K locator",
            ));
        }
        let key = (
            inheritance.transport.source_call_identity.clone(),
            inheritance.capability.destination_owner,
            inheritance.capability.destination_body_origin,
            final_step.callee_binding,
        );
        if !keys.insert(key) {
            return Err(planner_error(
                "one inherited continuation capability was issued twice for the same descendant invocation",
            ));
        }
        let last_frame = final_step.active_frame_origin;
        if last_frame != final_step.callee_binding.frame_origin
            || inheritance.fresh_result_destination.active_frame_origin != last_frame
        {
            return Err(planner_error(
                "the inherited capability and fresh-result destination expose different active frames",
            ));
        }
        for worker_body_origin in [None, Some(inheritance.capability.destination_body_origin)] {
            let view = plan
                .checked_ih_continuation_inheritance_for_invocation(
                    &inheritance.transport.source_call_identity,
                    inheritance.capability.destination_owner,
                    worker_body_origin,
                    final_step.callee_binding.frame_origin,
                    final_step.callee_binding.recursive_position,
                )?
                .ok_or_else(|| {
                    planner_error(
                        "an issued continuation inheritance is absent from its own exact accessor",
                    )
                })?;
            if view.transport() != &inheritance.transport
                || view.capability() != &inheritance.capability
                || view.fresh_result_destination() != &inheritance.fresh_result_destination
            {
                return Err(planner_error(
                    "the continuation-inheritance accessor returned a different split proof",
                ));
            }
        }
        let captures = &inheritance.fresh_result_destination.captures;
        if captures.is_empty()
            || !captures.windows(2).all(|pair| {
                (pair[0].closure_origin, pair[0].capture_ordinal)
                    < (pair[1].closure_origin, pair[1].capture_ordinal)
            })
        {
            return Err(planner_error(
                "a fresh-result destination's capture population is empty or not canonically ordered",
            ));
        }
        for capture in captures {
            let destination_environment =
                plan.boundary_closure_environment_by_record(capture.closure_environment_record)?;
            let destination_capture = destination_environment
                .capture_words()
                .get(capture.capture_ordinal as usize)
                .and_then(|word| match word {
                    super::continuations::ClosureCaptureWord::Occurrence(origin) => Some(*origin),
                    super::continuations::ClosureCaptureWord::StaticArgumentRun { .. } => None,
                });
            if destination_environment.seat() != capture.closure_origin
                || destination_environment.body_origin() != capture.closure_body_origin
                || u32::try_from(destination_environment.params().len()).ok()
                    != Some(capture.closure_parameter_count)
                || destination_capture != Some(capture.capture_occurrence)
            {
                return Err(planner_error(
                    "the fresh-result destination does not reference its exact existing boundary-closure environment record",
                ));
            }
        }
        match inheritance.fresh_result_destination.constructor_child {
            CheckedBinderProvenance::ConstructorChild { frame_origin, .. }
                if frame_origin == last_frame => {}
            CheckedBinderProvenance::InductionHypothesis(_) => {
                return Err(planner_error(
                    "the ordinary Ret constructor child was reclassified as an induction hypothesis",
                ));
            }
            CheckedBinderProvenance::ConstructorChild { .. }
            | CheckedBinderProvenance::LexicalClosureParameter { .. }
            | CheckedBinderProvenance::LexicalClosureCapture { .. }
            | CheckedBinderProvenance::LiftedInductionHypothesis { .. }
            | CheckedBinderProvenance::Ordinary => {
                return Err(planner_error(
                    "a descriptor-only closure was substituted for the proven ordinary Ret ConstructorChild destination",
                ));
            }
        }
    }
    if inheritances != build_checked_ih_continuation_inheritances(plan)? {
        return Err(planner_error(
            "checked-IH continuation inheritances are not the exact closed forward derivation",
        ));
    }
    Ok(())
}

fn generated_entry_retarget_caller(
    plan: &StaticTransitionPlan<'_>,
    enclosing: ContinuationSpecializationId,
) -> Result<ContinuationCallIdentity, CraneliftBackendError> {
    let mut found = None;
    for call in plan.continuation_calls()? {
        if call.target() != enclosing {
            continue;
        }
        let identity = plan
            .continuation_call_binding_for(
                Some(call.emission_owner()),
                call.producer_construct_origin(),
                call.continuation_origin(),
                call.producer_alternative(),
                call.recursive_position(),
            )?
            .ok_or_else(|| {
                planner_error(
                    "a generated-entry retarget caller is absent from its own exact planner \
                     selector",
                )
            })?;
        if identity.target() != enclosing {
            return Err(planner_error(
                "a generated-entry retarget caller reopens to a different specialization",
            ));
        }
        if found.replace(identity).is_some() {
            return Err(planner_error(
                "one generated-entry specialization has more than one retarget-seat incoming call",
            ));
        }
    }
    found.ok_or_else(|| {
        planner_error("a generated-entry specialization has no retarget-seat incoming call")
    })
}

/// The declared recursive-unit body that lowering carries on this governed
/// invocation segment.
///
/// This reads the closed typed continuation-unit population. It does not walk a
/// source body or recover an identity from a numeric origin: the exact producer
/// construct, recursive child, active frame, selected alternative, and recursive
/// position are the same planner facts that created the unit. A specialization
/// discovered later inside this worker body belongs to its own producer
/// construct and must not be compared as a second body of this invocation. The
/// one shared response-interpreter body remains the handler that calls these
/// exact, per-node typed K bodies; the K bodies themselves are not erased.
fn checked_ih_invocation_recursive_unit_bodies(
    plan: &StaticTransitionPlan<'_>,
    final_step: &CheckedIhSelfResumptionStep,
) -> Result<Vec<StaticOriginId>, CraneliftBackendError> {
    if final_step.active_frame_origin != final_step.callee_binding.frame_origin {
        return Err(planner_error(
            "a governed invocation's selected frame disagrees with its checked-IH binding",
        ));
    }
    let alternative = usize::try_from(final_step.selected_alternative).map_err(|_| {
        planner_capacity_error("checked-IH selected alternative exceeds host indexing")
    })?;
    let RuntimeExpr::ComputationalMatch { cases, .. } =
        plan.planned_occurrence_expr(final_step.active_frame_origin)?
    else {
        return Err(planner_error(
            "a governed invocation's declared recursive unit belongs to a non-computational frame",
        ));
    };
    let case = cases.get(alternative).ok_or_else(|| {
        planner_error(
            "a governed invocation's selected alternative is outside its computational frame",
        )
    })?;
    let recursive_position = usize::try_from(final_step.callee_binding.recursive_position)
        .map_err(|_| {
            planner_capacity_error("checked-IH recursive position exceeds host indexing")
        })?;
    if !case.recursive_positions.contains(&recursive_position)
        || plan.semantic.child_origin(
            final_step.active_frame_origin,
            1usize.checked_add(alternative).ok_or_else(|| {
                planner_capacity_error("checked-IH selected case position exhausted")
            })?,
        )? != final_step.selected_case_body_origin
    {
        return Err(planner_error(
            "a governed invocation's selected case body/recursive position is not its typed frame edge",
        ));
    }

    let mut declared = Vec::new();
    for unit in plan.continuation_units()? {
        if unit.producer_construct_origin() != final_step.construct_origin
            || unit.worker_closure_origin() != final_step.recursive_child_origin
            || unit.continuation_origin() != final_step.active_frame_origin
            || unit.producer_alternative() != final_step.selected_alternative
            || unit.recursive_position() != final_step.callee_binding.recursive_position
        {
            continue;
        }
        let body = unit.worker_body_origin();
        if !declared.contains(&body) {
            declared.push(body);
        }
    }
    Ok(declared)
}

fn checked_ih_invocation_recursive_unit_body(
    plan: &StaticTransitionPlan<'_>,
    final_step: &CheckedIhSelfResumptionStep,
) -> Result<Option<StaticOriginId>, CraneliftBackendError> {
    let declared = checked_ih_invocation_recursive_unit_bodies(plan, final_step)?;
    match declared.as_slice() {
        [] => Ok(None),
        [body] => Ok(Some(*body)),
        [expected, body, ..] => Err(planner_error(format!(
            "one governed invocation's typed continuation units disagree on their declared recursive body: {expected:?} versus {body:?}",
        ))),
    }
}

#[cfg(feature = "px8-ds-test-support")]
fn checked_ih_neighboring_direct_body(
    plan: &StaticTransitionPlan<'_>,
    inheritance: &CheckedIhContinuationInheritance,
    final_step: &CheckedIhSelfResumptionStep,
    exact_body: StaticOriginId,
) -> Option<StaticOriginId> {
    let mut neighbors = BTreeSet::new();
    for candidate in &plan.checked_ih_continuation_inheritances {
        let Some(candidate_step) = candidate.capability.self_resumption_steps.last() else {
            continue;
        };
        if candidate.capability.destination_owner == inheritance.capability.destination_owner
            && candidate.capability.destination_body_origin
                == inheritance.capability.destination_body_origin
            && candidate_step.invocation_origin == final_step.invocation_origin
            && candidate_step.call_origin == final_step.call_origin
            && candidate_step.callee_origin == final_step.callee_origin
            && candidate_step.callee_binding == final_step.callee_binding
            && candidate.transport.source_worker_body_origin != exact_body
        {
            neighbors.insert(candidate.transport.source_worker_body_origin);
        }
    }
    // The first one will do if it has no transport at this call's own frame and
    // position. If it has one, the route is accepted and the row turns red.
    neighbors.first().copied()
}

#[cfg(feature = "px8-ds-test-support")]
fn checked_ih_neighboring_ret_input_body(
    plan: &StaticTransitionPlan<'_>,
    inheritance: &CheckedIhContinuationInheritance,
) -> Result<Option<StaticOriginId>, CraneliftBackendError> {
    let mut neighbors = BTreeSet::new();
    for candidate in &plan.checked_ih_continuation_inheritances {
        if candidate.capability.destination_owner == inheritance.capability.destination_owner
            && candidate.fresh_result_destination.ret_case_body_origin
                != inheritance.fresh_result_destination.ret_case_body_origin
        {
            neighbors.insert(candidate.fresh_result_destination.ret_case_body_origin);
        }
    }
    match neighbors.len() {
        0 => Ok(None),
        1 => Ok(neighbors.first().copied()),
        _ => Err(planner_error(
            "the fresh-result route control has more than one neighboring ordinary Ret-input body",
        )),
    }
}

#[cfg(feature = "px8-ds-test-support")]
fn checked_ih_neighboring_route_source(
    plan: &StaticTransitionPlan<'_>,
    inheritance: &CheckedIhContinuationInheritance,
    exact: &CheckedIhFreshResultSource,
) -> Result<Option<CheckedIhFreshResultSource>, CraneliftBackendError> {
    let mut neighbors = BTreeSet::new();
    for candidate in &plan.checked_ih_continuation_inheritances {
        if candidate.capability.destination_owner != inheritance.capability.destination_owner
            || candidate.capability.destination_body_origin
                != inheritance.capability.destination_body_origin
        {
            continue;
        }
        let Some(step) = candidate.capability.self_resumption_steps.last() else {
            continue;
        };
        let [locator] = step.immediate_k_locators.as_slice() else {
            continue;
        };
        let key = (step.invocation_origin, step.call_origin, step.callee_origin);
        if key
            != (
                exact.invocation_origin,
                exact.call_origin,
                exact.callee_origin,
            )
        {
            neighbors.insert((key, step.callee_binding, locator.clone()));
        }
    }
    match neighbors.len() {
        0 => Ok(None),
        1 => {
            let ((invocation_origin, call_origin, callee_origin), binding, immediate_k_locator) =
                neighbors
                    .into_iter()
                    .next()
                    .expect("one neighboring route source");
            Ok(Some(CheckedIhFreshResultSource {
                invocation_origin,
                call_origin,
                callee_origin,
                binding,
                immediate_k_locator,
            }))
        }
        _ => Err(planner_error(
            "the fresh-result route control has more than one neighboring governed source",
        )),
    }
}

fn checked_ih_fresh_result_source(
    plan: &StaticTransitionPlan<'_>,
    step: &CheckedIhSelfResumptionStep,
) -> Result<
    (
        CheckedIhFreshResultSource,
        crate::CheckedComputationalIHInvocationKind,
    ),
    CraneliftBackendError,
> {
    let RuntimeExpr::CheckedComputationalIHInvocation { kind, .. } =
        plan.planned_occurrence_expr(step.invocation_origin)?
    else {
        return Err(planner_error(
            "a fresh-result route source is not a checked computational-IH invocation",
        ));
    };
    let [immediate_k_locator] = step.immediate_k_locators.as_slice() else {
        return Err(planner_error(
            "a fresh-result route source has no unique immediate K locator",
        ));
    };
    let source = CheckedIhFreshResultSource {
        invocation_origin: step.invocation_origin,
        call_origin: step.call_origin,
        callee_origin: step.callee_origin,
        binding: step.callee_binding,
        immediate_k_locator: immediate_k_locator.clone(),
    };
    let invocation_body = plan.semantic.child_origin(step.invocation_origin, 0)?;
    if invocation_body != step.call_origin {
        return Err(planner_error(
            "a fresh-result route invocation does not contain its exact governed call",
        ));
    }
    let RuntimeExpr::Call { args, .. } = plan.planned_occurrence_expr(step.call_origin)? else {
        return Err(planner_error(
            "a fresh-result route governed call is not a source Call",
        ));
    };
    if !args.is_empty() || plan.semantic.child_origin(step.call_origin, 0)? != step.callee_origin {
        return Err(planner_error(
            "a fresh-result route governed call disagrees with its exact zero-argument callee edge",
        ));
    }
    Ok((source, *kind))
}

fn checked_ih_generated_entry_arrival(
    plan: &StaticTransitionPlan<'_>,
    step: &CheckedIhSelfResumptionStep,
) -> Result<CheckedIhGeneratedEntryArrival, CraneliftBackendError> {
    let RuntimeExpr::CheckedComputationalIHInvocation { .. } =
        plan.planned_occurrence_expr(step.invocation_origin)?
    else {
        return Err(planner_error(
            "a generated-entry arrival is not a checked computational-IH invocation",
        ));
    };
    let [immediate_k_locator] = step.immediate_k_locators.as_slice() else {
        return Err(planner_error(
            "a generated-entry arrival has no unique immediate K locator",
        ));
    };
    if plan.semantic.child_origin(step.invocation_origin, 0)? != step.call_origin {
        return Err(planner_error(
            "a generated-entry arrival does not contain its exact governed call",
        ));
    }
    let RuntimeExpr::Call { args, .. } = plan.planned_occurrence_expr(step.call_origin)? else {
        return Err(planner_error(
            "a generated-entry arrival governed call is not a source Call",
        ));
    };
    if !args.is_empty() || plan.semantic.child_origin(step.call_origin, 0)? != step.callee_origin {
        return Err(planner_error(
            "a generated-entry arrival disagrees with its exact zero-argument callee edge",
        ));
    }
    Ok(CheckedIhGeneratedEntryArrival {
        invocation_origin: step.invocation_origin,
        call_origin: step.call_origin,
        callee_origin: step.callee_origin,
        binding: step.callee_binding,
        immediate_k_locator: immediate_k_locator.clone(),
    })
}

/// D3-RECUT (b2/R3, Case-B): the ordinal, within the Tail producer worker's
/// captured-environment carrier, of the continuation's bound result parameter
/// (the `outcome` the k-Match consumes).
///
/// This is the Tail-route analogue of one Direct destination member's
/// [`CheckedIhFreshResultCapture::capture_ordinal`]. The Direct destination
/// records a fresh-result-to-capture-ordinal mapping for each member; the Tail
/// route did not, and that asymmetry is the whole gap the composed-return
/// closeout hit (Architect ruling `evt_6s66s11vtf2m1`). We resolve it here, at the
/// route site where the facts are live, by SOURCE IDENTITY -- never a numeric
/// formula (recursive_position + 1, method_argument_count, and selected_index all
/// coincide by accident on the current fixtures and are each unrelated to the
/// carrier ordinal).
///
/// The identity: the worker captures the continuation closure's result parameter
/// as one of its captures; that capture's binder provenance is
/// [`CheckedBinderProvenance::LexicalClosureParameter`] at parameter ordinal 0
/// (the single-parameter continuation, the same 1-parameter shape the Direct
/// destination requires). We reverse-match that provenance against the worker's
/// captured-environment record (`checked_ih_capture_origin`) and return the N whose
/// capture is that parameter. The uniqueness of that capture is required rather
/// than assumed: more than one continuation-parameter capture makes the fresh
/// result ambiguous, and zero means the Tail producer has no continuation-argument
/// capture -- both are refused rather than guessed.
fn tail_fresh_result_capture_ordinal(
    plan: &StaticTransitionPlan<'_>,
    inheritance: &CheckedIhContinuationInheritance,
) -> Result<u32, CraneliftBackendError> {
    let binder_provenance = build_checked_binder_provenance(plan)?;
    let owner = inheritance.transport.source_owner;
    let seat = inheritance.transport.seat;
    let mut found: Option<u32> = None;
    let mut ordinal = 0u32;
    loop {
        let origin = match plan.checked_ih_capture_origin(owner, seat, ordinal) {
            Ok(origin) => origin,
            Err(_) => break,
        };
        if let Some(CheckedBinderProvenance::LexicalClosureParameter {
            parameter_ordinal: 0,
            ..
        }) = binder_provenance.get(&origin).map(|resolution| resolution.provenance)
        {
            if found.is_some() {
                return Err(planner_error(
                    "a Tail producer-to-Ret route captures more than one continuation result \
                     parameter, so its fresh-result carrier ordinal is ambiguous",
                ));
            }
            found = Some(ordinal);
        }
        ordinal = ordinal.checked_add(1).ok_or_else(|| {
            planner_capacity_error("Tail producer capture ordinal exhausted")
        })?;
    }
    found.ok_or_else(|| {
        planner_error(
            "a Tail producer-to-Ret route has no continuation result-parameter capture from which \
             to derive its fresh-result carrier ordinal",
        )
    })
}

fn checked_ih_fresh_result_route(
    plan: &StaticTransitionPlan<'_>,
    inheritance: &CheckedIhContinuationInheritance,
    final_step: &CheckedIhSelfResumptionStep,
) -> Result<CheckedIhFreshResultRoute, CraneliftBackendError> {
    let (source, invocation_kind) = checked_ih_fresh_result_source(plan, final_step)?;

    let invocation_recursive_unit_body =
        checked_ih_invocation_recursive_unit_body(plan, final_step)?;
    #[cfg(feature = "px8-ds-test-support")]
    let direct_neighbor_body = {
        use CheckedIhGeneratedEntryConfluenceMutation as Mutation;
        let current_transport_is_direct = invocation_recursive_unit_body.is_some_and(|body| {
            inheritance.transport.source_worker_body_origin == body
                && inheritance.transport.source_continuation_origin
                    == final_step.callee_binding.frame_origin
                && inheritance.transport.source_recursive_position
                    == final_step.callee_binding.recursive_position
                && inheritance.transport.destination_owner
                    == inheritance.capability.destination_owner
        });
        if GENERATED_ENTRY_CONFLUENCE_MUTATION.with(Cell::get) == Mutation::RouteWrongDirectEdge
            && current_transport_is_direct
        {
            checked_ih_neighboring_direct_body(
                plan,
                inheritance,
                final_step,
                invocation_recursive_unit_body.expect("the exact Direct relation has one body"),
            )
        } else {
            None
        }
    };
    #[cfg(feature = "px8-ds-test-support")]
    let direct_query_body = direct_neighbor_body.or(invocation_recursive_unit_body);
    #[cfg(not(feature = "px8-ds-test-support"))]
    let direct_query_body = invocation_recursive_unit_body;

    // The same body-refined predicate lowering consumes at the direct return
    // edge. No body in the typed unit population means the same unrefined
    // `None` query lowering makes; a declared body is never dropped here. An
    // unrefined query may match every member of one issued alternative set.
    // Only whether a transport exists is read here, so no member is chosen.
    let direct_transport = plan.resolve_checked_ih_environment_transports_for_invocation(
        inheritance.capability.destination_owner,
        direct_query_body,
        final_step.callee_binding.frame_origin,
        final_step.callee_binding.recursive_position,
    )?;
    #[cfg(feature = "px8-ds-test-support")]
    let direct_control_requires_direct_arm = direct_neighbor_body.is_some();
    #[cfg(not(feature = "px8-ds-test-support"))]
    let direct_control_requires_direct_arm = false;
    let (exact, tail_step, tail_invocation_kind, tail_destination) = if direct_transport.is_some()
        || direct_control_requires_direct_arm
    {
        (
            CheckedIhFreshResultRoute::DirectInvocationReturn {
                source,
                destination: inheritance.fresh_result_destination.clone(),
            },
            None,
            None,
            None,
        )
    } else {
        let producer_active_frame = inheritance
            .transport
            .source_call_identity
            .token
            .worker
            .parent_origin;
        let mut producer_steps = inheritance
            .capability
            .self_resumption_steps
            .iter()
            .filter(|step| step.active_frame_origin == producer_active_frame);
        let producer_step = producer_steps.next().ok_or_else(|| {
            planner_error(
                "a Tail producer-to-Ret route has no inherited step for its producer frame",
            )
        })?;
        if producer_steps.next().is_some() {
            return Err(planner_error(
                "a Tail producer-to-Ret route has more than one inherited step for its producer frame",
            ));
        }
        let (tail_source, tail_kind) = checked_ih_fresh_result_source(plan, producer_step)?;
        if !checked_ih_escape_subtree_contains(
            plan,
            producer_step.selected_case_body_origin,
            producer_step.invocation_origin,
        )? {
            return Err(planner_error(
                "a Tail producer-to-Ret route source is disconnected from its selected producer case",
            ));
        }
        let producer_sink = checked_ih_strict_ret_sink(plan, producer_active_frame)?
            .ok_or_else(|| {
                planner_error(
                    "a Tail producer-to-Ret route has no exact strict Ret sink in its producer frame",
                )
            })?;
        if inheritance.transport.source_result_origin == producer_active_frame
            || inheritance.transport.source_result_origin == producer_sink.0
        {
            return Err(planner_error(
                "an earlier transport result was substituted for the forward Ret sink identity",
            ));
        }
        let fresh_result_capture_ordinal = tail_fresh_result_capture_ordinal(plan, inheritance)?;
        (
            CheckedIhFreshResultRoute::TailProducerToRet {
                source: tail_source,
                selected_case_body_origin: producer_step.selected_case_body_origin,
                active_frame_origin: producer_active_frame,
                direction: CheckedIhFreshResultDirection::Forward,
                ret_case_body_origin: producer_sink.0,
                ret_input_binder: producer_sink.1,
                ret_input_delivery: CheckedIhFreshResultRetInputDelivery::ProducerResultDirect,
                fresh_result_capture_ordinal,
            },
            Some(producer_step),
            Some(tail_kind),
            Some(producer_sink),
        )
    };

    #[allow(unused_mut)]
    let mut candidates = vec![exact];
    #[cfg(feature = "px8-ds-test-support")]
    {
        use CheckedIhGeneratedEntryConfluenceMutation as Mutation;
        let mutation = GENERATED_ENTRY_CONFLUENCE_MUTATION.with(Cell::get);
        match mutation {
            Mutation::RouteRemoval => candidates.clear(),
            Mutation::RouteDuplication => candidates.push(candidates[0].clone()),
            Mutation::RouteCrossVariant => {
                if let Some(CheckedIhFreshResultRoute::DirectInvocationReturn {
                    source,
                    destination,
                    ..
                }) = candidates.first().cloned()
                {
                    candidates[0] = CheckedIhFreshResultRoute::TailProducerToRet {
                        source,
                        selected_case_body_origin: final_step.selected_case_body_origin,
                        active_frame_origin: final_step.callee_binding.frame_origin,
                        direction: CheckedIhFreshResultDirection::Forward,
                        ret_case_body_origin: destination.ret_case_body_origin,
                        ret_input_binder: destination.constructor_child,
                        ret_input_delivery:
                            CheckedIhFreshResultRetInputDelivery::ProducerResultDirect,
                        // Cross-variant control: carry the Direct destination's
                        // ordinal so the synthesized Tail route is well-formed.
                        fresh_result_capture_ordinal: destination
                            .captures
                            .first()
                            .expect("validated fresh-result destination has at least one capture")
                            .capture_ordinal,
                    };
                }
            }
            Mutation::RouteWrongActiveFrame => {
                if let Some(CheckedIhFreshResultRoute::TailProducerToRet {
                    active_frame_origin,
                    ret_case_body_origin,
                    ..
                }) = candidates.first_mut()
                {
                    *active_frame_origin = *ret_case_body_origin;
                }
            }
            Mutation::RouteWrongSelectedCase => {
                if let Some(CheckedIhFreshResultRoute::TailProducerToRet {
                    selected_case_body_origin,
                    ret_case_body_origin,
                    ..
                }) = candidates.first_mut()
                {
                    *selected_case_body_origin = *ret_case_body_origin;
                }
            }
            Mutation::RouteWrongDirectEdge => {
                // Population-side above: replace the invocation's exact body
                // selector with a different validated transport-source body.
            }
            Mutation::RouteWrongRetInputBody => {
                if let Some(CheckedIhFreshResultRoute::TailProducerToRet {
                    ret_case_body_origin,
                    ..
                }) = candidates.first_mut()
                {
                    if let Some(neighbor) =
                        checked_ih_neighboring_ret_input_body(plan, inheritance)?
                    {
                        *ret_case_body_origin = neighbor;
                    }
                }
            }
            Mutation::RouteWrongRetInputBinder => {
                if let Some(CheckedIhFreshResultRoute::TailProducerToRet {
                    ret_input_binder, ..
                }) = candidates.first_mut()
                {
                    *ret_input_binder =
                        CheckedBinderProvenance::InductionHypothesis(final_step.callee_binding);
                }
            }
            Mutation::RouteWrongGovernedKey => {
                if let Some(route) = candidates.first_mut() {
                    let exact_source = route.source().clone();
                    if let Some(neighbor) =
                        checked_ih_neighboring_route_source(plan, inheritance, &exact_source)?
                    {
                        *route.source_mut() = neighbor;
                    }
                }
            }
            Mutation::RouteWrongDelivery => {
                if let Some(CheckedIhFreshResultRoute::TailProducerToRet {
                    ret_input_delivery,
                    ..
                }) = candidates.first_mut()
                {
                    *ret_input_delivery =
                        CheckedIhFreshResultRetInputDelivery::IndependentCarriedWord;
                }
            }
            Mutation::RouteReversed => {
                if let Some(CheckedIhFreshResultRoute::TailProducerToRet { direction, .. }) =
                    candidates.first_mut()
                {
                    *direction = CheckedIhFreshResultDirection::SinkToSource;
                }
            }
            _ => {}
        }
    }
    let route = match candidates.as_slice() {
        [] => {
            return Err(planner_error(
                "the governed fresh-result route population is absent",
            ))
        }
        [route] => route.clone(),
        _ => {
            return Err(planner_error(
                "the governed fresh-result route population is ambiguous",
            ))
        }
    };

    let (expected_step, expected_invocation_kind) =
        if direct_transport.is_some() || direct_control_requires_direct_arm {
            (final_step, invocation_kind)
        } else {
            (
                tail_step.ok_or_else(|| {
                    planner_error(
                        "the Tail producer-to-Ret route has no exact producer self-resumption step",
                    )
                })?,
                tail_invocation_kind.ok_or_else(|| {
                    planner_error("the Tail producer-to-Ret route has no producer invocation kind")
                })?,
            )
        };
    let [expected_locator] = expected_step.immediate_k_locators.as_slice() else {
        return Err(planner_error(
            "the fresh-result route expected step has no unique immediate K locator",
        ));
    };
    let route_source = route.source();
    if (
        route_source.invocation_origin,
        route_source.call_origin,
        route_source.callee_origin,
    ) != (
        expected_step.invocation_origin,
        expected_step.call_origin,
        expected_step.callee_origin,
    ) {
        return Err(planner_error(
            "the fresh-result route does not name its governed call key",
        ));
    }
    if route_source.binding != expected_step.callee_binding {
        return Err(planner_error(
            "the fresh-result route source does not compose with the exact governed IH binding",
        ));
    }
    if route_source.immediate_k_locator != *expected_locator {
        return Err(planner_error(
            "the fresh-result route source does not compose with the exact immediate K locator",
        ));
    }
    match &route {
        CheckedIhFreshResultRoute::DirectInvocationReturn { destination, .. } => {
            if destination != &inheritance.fresh_result_destination {
                return Err(planner_error(
                    "the direct fresh-result route sink does not compose with the exact Ret/capture destination",
                ));
            }
            if direct_transport.is_none() {
                return Err(planner_error(
                    "the direct fresh-result route's declared recursive-unit body has no exact typed invocation transport",
                ));
            }
        }
        CheckedIhFreshResultRoute::TailProducerToRet {
            selected_case_body_origin,
            active_frame_origin,
            direction,
            ret_case_body_origin,
            ret_input_binder,
            ret_input_delivery,
            ..
        } => {
            if direct_transport.is_some() {
                return Err(planner_error(
                    "the fresh-result route variant contradicts its exact direct-transport partition",
                ));
            }
            if !matches!(
                expected_invocation_kind,
                crate::CheckedComputationalIHInvocationKind::OrdinaryApplication
                    | crate::CheckedComputationalIHInvocationKind::CheckedHostComputationTail
            ) {
                return Err(planner_error(
                    "the Tail producer-to-Ret route source is not a checked zero-argument K application",
                ));
            }
            if *selected_case_body_origin != expected_step.selected_case_body_origin
                || !checked_ih_escape_subtree_contains(
                    plan,
                    *selected_case_body_origin,
                    route_source.invocation_origin,
                )?
            {
                return Err(planner_error(
                    "the Tail producer-to-Ret route source is disconnected from its selected recursive case",
                ));
            }
            if *active_frame_origin != expected_step.callee_binding.frame_origin
                || !matches!(
                    plan.planned_occurrence_expr(*active_frame_origin)?,
                    RuntimeExpr::ComputationalMatch { .. }
                )
            {
                return Err(planner_error(
                    "the Tail producer-to-Ret route active frame is not the exact governed frame",
                ));
            }
            #[cfg(feature = "px8-ds-test-support")]
            if *direction == CheckedIhFreshResultDirection::SinkToSource {
                return Err(planner_error(
                    "the Tail producer-to-Ret route reverses the governed source and Ret-input sink",
                ));
            }
            if *direction != CheckedIhFreshResultDirection::Forward {
                return Err(planner_error(
                    "the Tail producer-to-Ret route is not directed from producer result to Ret input",
                ));
            }
            let expected_sink = tail_destination.as_ref().ok_or_else(|| {
                planner_error(
                    "the Tail producer-to-Ret route has no producer-frame Ret destination",
                )
            })?;
            if *ret_case_body_origin != expected_sink.0 {
                return Err(planner_error(
                    "the Tail producer-to-Ret route does not name the exact Ret-input body",
                ));
            }
            if *ret_input_binder != expected_sink.1 {
                return Err(planner_error(
                    "the Tail producer-to-Ret route does not name the exact logical Ret-input binder",
                ));
            }
            if *ret_input_delivery != CheckedIhFreshResultRetInputDelivery::ProducerResultDirect {
                return Err(planner_error(
                    "the Tail producer-to-Ret route does not deliver the selected producer result directly",
                ));
            }
            let CheckedBinderProvenance::ConstructorChild {
                frame_origin,
                field_position: 0,
            } = ret_input_binder
            else {
                return Err(planner_error(
                    "the Tail producer-to-Ret route sink is not field zero of its exact logical Ret binder",
                ));
            };
            if *frame_origin != *active_frame_origin {
                return Err(planner_error(
                    "the Tail producer-to-Ret route sink binder belongs to a different active frame",
                ));
            }
            let RuntimeExpr::ComputationalMatch { cases, .. } =
                plan.planned_occurrence_expr(*active_frame_origin)?
            else {
                unreachable!("the exact active-frame check matched above")
            };
            let mut matching_ret_inputs = 0usize;
            for (alternative, case) in cases.iter().enumerate() {
                if case.recursive_positions.is_empty()
                    && case.argument_binders == 1
                    && plan
                        .semantic
                        .child_origin(*active_frame_origin, 1 + alternative)?
                        == *ret_case_body_origin
                    && CheckedCaseBinderLayout::for_case(case)?.role_at(0)
                        == (CheckedCaseBinderRole::ConstructorChild { field_position: 0 })
                {
                    matching_ret_inputs = matching_ret_inputs.checked_add(1).ok_or_else(|| {
                        planner_capacity_error(
                            "Tail producer-to-Ret route Ret-input count exhausted",
                        )
                    })?;
                }
            }
            if matching_ret_inputs != 1 {
                return Err(planner_error(
                    "the Tail producer-to-Ret route sink is not one exact ordinary one-input Ret body",
                ));
            }
        }
    }
    Ok(route)
}

fn checked_ih_generated_entry_row(
    plan: &StaticTransitionPlan<'_>,
    inheritance: &CheckedIhContinuationInheritance,
) -> Result<
    Option<(
        CheckedIhGeneratedEntryCoordinate,
        ContinuationCallIdentity,
        ContinuationCallIdentity,
        CheckedIhGeneratedEntryProjection,
        Option<CheckedIhTailProducerRoute>,
    )>,
    CraneliftBackendError,
> {
    let ContinuationEmissionOwner::Specialization(enclosing_specialization) =
        inheritance.capability.destination_owner
    else {
        return Ok(None);
    };
    let worker_body_origin = inheritance.capability.destination_body_origin;
    let Some(context) = plan
        .continuation_context_for(enclosing_specialization, worker_body_origin)?
    else {
        return Ok(None);
    };
    let final_step = inheritance
        .capability
        .self_resumption_steps
        .last()
        .ok_or_else(|| planner_error("a generated-entry inheritance has no final step"))?;
    if !occurrence_subtree_contains(plan, worker_body_origin, final_step.invocation_origin)? {
        // The capability may continue across this transport while its governed
        // call remains outside the generated context's emitted body. Such an
        // inheritance has no generated-entry admission seat: publishing one
        // would create a governed key absent from the context's closed call
        // population. The capability and transport remain validated by their
        // own complete derivations; only the nonexistent entry access is absent.
        return Ok(None);
    }
    // A' (Architect C, evt_40dme966hce0a): use the passed CANONICAL inheritance
    // directly. The former re-lookup via checked_ih_continuation_inheritance_for_
    // invocation read the stored, MUTABLE field and broke under SuppressForInertness
    // (which empties it). build_checked_ih_generated_entry_confluences now passes the
    // canonical derivation (build_checked_ih_continuation_inheritances(plan)), and
    // validate_checked_ih_continuation_inheritances asserts stored == canonical, so
    // the reopened view was byte-identical to `inheritance`; the `final_step` from
    // `inheritance.capability` above is the same value the view would have yielded.
    let fresh_result_route = checked_ih_fresh_result_route(plan, inheritance, final_step)?;
    let mut arrival = checked_ih_generated_entry_arrival(plan, final_step)?;
    #[cfg(feature = "px8-ds-test-support")]
    if GENERATED_ENTRY_CONFLUENCE_MUTATION.with(Cell::get)
        == CheckedIhGeneratedEntryConfluenceMutation::EntryFromRouteSource
    {
        let route_source = fresh_result_route.source();
        arrival = CheckedIhGeneratedEntryArrival {
            invocation_origin: route_source.invocation_origin,
            call_origin: route_source.call_origin,
            callee_origin: route_source.callee_origin,
            binding: route_source.binding,
            immediate_k_locator: route_source.immediate_k_locator.clone(),
        };
    }
    let coordinate = CheckedIhGeneratedEntryCoordinate {
        context: context.id(),
        enclosing_specialization,
        worker_body_origin,
        binding: arrival.binding,
        invocation_origin: arrival.invocation_origin,
        call_origin: arrival.call_origin,
        callee_origin: arrival.callee_origin,
    };
    #[cfg(feature = "px8-ds-test-support")]
    let pre_d3_emission_observation = matches!(
        fresh_result_route,
        CheckedIhFreshResultRoute::TailProducerToRet { .. }
    )
    .then_some(CheckedIhPreD3EmissionObservationCoordinate {
        invocation_origin: final_step.invocation_origin,
        call_origin: final_step.call_origin,
        callee_origin: final_step.callee_origin,
        active_frame_origin: final_step.active_frame_origin,
        ret_case_body_origin: inheritance.fresh_result_destination.ret_case_body_origin,
    });
    let (route, tail) = split_fresh_result_route(fresh_result_route);
    let projection = CheckedIhGeneratedEntryProjection {
        destination_owner: inheritance.capability.destination_owner,
        destination_body_origin: inheritance.capability.destination_body_origin,
        arrival,
        route,
        #[cfg(feature = "px8-ds-test-support")]
        pre_d3_emission_observation,
    };
    let retarget_caller = generated_entry_retarget_caller(plan, enclosing_specialization)?;
    Ok(Some((
        coordinate,
        inheritance.transport.source_call_identity.clone(),
        retarget_caller,
        projection,
        tail,
    )))
}

#[cfg(feature = "px8-ds-test-support")]
fn mutate_checked_ih_generated_entry_projection(
    projection: &mut CheckedIhGeneratedEntryProjection,
    mutation: CheckedIhGeneratedEntryConfluenceMutation,
) {
    use CheckedIhGeneratedEntryConfluenceMutation as Mutation;
    let shifted = |origin: StaticOriginId| StaticOriginId(origin.0.wrapping_add(1));
    match mutation {
        Mutation::DestinationOwner => {
            projection.destination_owner = match projection.destination_owner {
                ContinuationEmissionOwner::Specialization(id) => {
                    ContinuationEmissionOwner::Predeclared(PredeclaredFunctionId(id.0))
                }
                ContinuationEmissionOwner::Predeclared(id) => {
                    ContinuationEmissionOwner::Specialization(ContinuationSpecializationId(id.0))
                }
                ContinuationEmissionOwner::Fusion(_)
                | ContinuationEmissionOwner::ClosureArgument(_) => return,
            };
        }
        Mutation::DestinationBody => {
            projection.destination_body_origin = shifted(projection.destination_body_origin)
        }
        Mutation::BindingFrame => {
            let binding = &mut projection.arrival.binding;
            binding.frame_origin = shifted(binding.frame_origin)
        }
        Mutation::BindingPosition => {
            let binding = &mut projection.arrival.binding;
            binding.recursive_position = binding.recursive_position.wrapping_add(1)
        }
        Mutation::LocatorInvocation => {
            let locator = &mut projection.arrival.immediate_k_locator;
            locator.invocation_origin = shifted(locator.invocation_origin)
        }
        Mutation::LocatorCallee => {
            let locator = &mut projection.arrival.immediate_k_locator;
            locator.callee_origin = shifted(locator.callee_origin)
        }
        Mutation::LocatorDomain => {
            projection.arrival.immediate_k_locator.environment_domain =
                CheckedIhKAvailabilityDomain::ForeignRuntimeEnvironment
        }
        Mutation::LocatorIndex => {
            let locator = &mut projection.arrival.immediate_k_locator;
            locator.environment_index = locator.environment_index.wrapping_add(1)
        }
        Mutation::FreshActiveFrame => {
            let Some(destination) = projection.route.destination_mut() else {
                return;
            };
            destination.active_frame_origin = shifted(destination.active_frame_origin)
        }
        Mutation::FreshRetBody => {
            let Some(destination) = projection.route.destination_mut() else {
                return;
            };
            destination.ret_case_body_origin = shifted(destination.ret_case_body_origin)
        }
        Mutation::FreshConstructorRole => {
            let Some(destination) = projection.route.destination_mut() else {
                return;
            };
            destination.constructor_child = CheckedBinderProvenance::Ordinary
        }
        Mutation::FreshConstructorCoordinate => {
            let Some(destination) = projection.route.destination_mut() else {
                return;
            };
            if let CheckedBinderProvenance::ConstructorChild {
                frame_origin,
                field_position,
            } = &mut destination.constructor_child
            {
                *frame_origin = shifted(*frame_origin);
                *field_position = field_position.wrapping_add(1);
            }
        }
        Mutation::FreshClosureRecord => {
            let Some(capture) = projection
                .route
                .destination_mut()
                .and_then(|destination| destination.captures.last_mut())
            else {
                return;
            };
            capture.closure_environment_record =
                AggregateOccurrenceId(capture.closure_environment_record.0.wrapping_add(1))
        }
        Mutation::FreshClosureOrigin => {
            let Some(capture) = projection
                .route
                .destination_mut()
                .and_then(|destination| destination.captures.last_mut())
            else {
                return;
            };
            capture.closure_origin = shifted(capture.closure_origin)
        }
        Mutation::FreshClosureBody => {
            let Some(capture) = projection
                .route
                .destination_mut()
                .and_then(|destination| destination.captures.last_mut())
            else {
                return;
            };
            capture.closure_body_origin = shifted(capture.closure_body_origin)
        }
        Mutation::FreshClosureParameterCount => {
            let Some(capture) = projection
                .route
                .destination_mut()
                .and_then(|destination| destination.captures.last_mut())
            else {
                return;
            };
            capture.closure_parameter_count = capture.closure_parameter_count.wrapping_add(1)
        }
        Mutation::FreshCaptureOrdinal => {
            let Some(capture) = projection
                .route
                .destination_mut()
                .and_then(|destination| destination.captures.last_mut())
            else {
                return;
            };
            capture.capture_ordinal = capture.capture_ordinal.wrapping_add(1)
        }
        Mutation::FreshCaptureOccurrence => {
            let Some(capture) = projection
                .route
                .destination_mut()
                .and_then(|destination| destination.captures.last_mut())
            else {
                return;
            };
            capture.capture_occurrence = shifted(capture.capture_occurrence)
        }
        Mutation::FreshBodyReadMembership => {
            let Some(capture) = projection
                .route
                .destination_mut()
                .and_then(|destination| destination.captures.last_mut())
            else {
                return;
            };
            if capture.body_capture_reads.pop().is_none() {
                capture.body_capture_reads.push(StaticOriginId(0));
            }
        }
        Mutation::Exact
        | Mutation::ContextOnlyKey
        | Mutation::SourceIdentityInKey
        | Mutation::ProjectionInKey
        | Mutation::EntryFromRouteSource
        | Mutation::RouteRemoval
        | Mutation::RouteDuplication
        | Mutation::RouteCrossVariant
        | Mutation::RouteWrongActiveFrame
        | Mutation::RouteWrongSelectedCase
        | Mutation::RouteWrongDirectEdge
        | Mutation::RouteWrongRetInputBody
        | Mutation::RouteWrongRetInputBinder
        | Mutation::RouteWrongGovernedKey
        | Mutation::RouteWrongDelivery
        | Mutation::RouteReversed
        | Mutation::RouteDisagreement
        | Mutation::TailMemberSource
        | Mutation::TailMemberRetBody
        | Mutation::TailMemberCaptureOrdinal
        | Mutation::RemoveFirstMember
        | Mutation::DuplicateFirstMember
        | Mutation::FilterCollidingMember
        | Mutation::PermuteInheritanceOrder
        | Mutation::PermuteContextInterningOrder => {}
    }
}

pub(in crate::cranelift_backend::planning::static_transition) fn build_checked_ih_generated_entry_confluences(
    plan: &StaticTransitionPlan<'_>,
) -> Result<
    BTreeMap<CheckedIhGeneratedEntryCoordinate, CheckedIhGeneratedEntryConfluence>,
    CraneliftBackendError,
> {
    let mut confluences: BTreeMap<
        CheckedIhGeneratedEntryCoordinate,
        CheckedIhGeneratedEntryConfluence,
    > = BTreeMap::new();
    let mut caller_by_context = BTreeMap::new();
    // RT-COMPOSED-RETURN-FORWARD-RET-EDGE byte-inertness layering fix (Architect C,
    // evt_70qj45jjt8sqm). Derive the confluence population from the CANONICAL,
    // inert continuation-inheritance derivation (build_checked_ih_continuation_
    // inheritances(plan), a pure function of the inert plan -- transports/ABI/IR,
    // NOT the stored, mutable `plan.checked_ih_continuation_inheritances` field).
    // The closure-equality validation (validate_checked_ih_continuation_inheritances)
    // asserts the stored field EQUALS this canonical derivation, so in production the
    // confluences are byte-identical either way; the stored field is thereby demoted
    // to a planning-time well-formedness ASSERTION that feeds NO codegen-read state.
    // Sourcing from the stored field made the whole confluence -> access ->
    // forward-Ret decision transitively certificate-derived: SuppressForInertness
    // clears the stored field (validation vacuous-passes on empty) but NOT the
    // canonical derivation, so the forward edge stayed byte-inert only if we read the
    // canonical here. Ill-formedness mutations still reject at validation, which runs
    // BEFORE this construction, so they never reach here.
    let canonical_inheritances = build_checked_ih_continuation_inheritances(plan)?;
    #[allow(unused_mut)]
    let mut inheritance_order = canonical_inheritances.iter().collect::<Vec<_>>();
    #[cfg(feature = "px8-ds-test-support")]
    if GENERATED_ENTRY_CONFLUENCE_MUTATION.with(Cell::get)
        == CheckedIhGeneratedEntryConfluenceMutation::PermuteInheritanceOrder
    {
        inheritance_order.reverse();
    }
    #[cfg(feature = "px8-ds-test-support")]
    let mut first_coordinate_by_context: BTreeMap<
        super::ContinuationContextId,
        CheckedIhGeneratedEntryCoordinate,
    > = BTreeMap::new();
    for inheritance in inheritance_order {
        #[allow(unused_mut)]
        let Some((mut coordinate, mut member, retarget_caller, mut projection, tail)) =
            checked_ih_generated_entry_row(plan, inheritance)?
        else {
            continue;
        };
        if matches!(&projection.route, CheckedIhGeneratedEntryRoute::TailProducerToRet)
            != tail.is_some()
        {
            return Err(planner_error(
                "a generated-entry member Tail plan disagrees with its class route kind",
            ));
        }
        #[allow(unused_mut)]
        let mut tail = tail;
        #[cfg(feature = "px8-ds-test-support")]
        {
            use CheckedIhGeneratedEntryConfluenceMutation as Mutation;
            let mutation = GENERATED_ENTRY_CONFLUENCE_MUTATION.with(Cell::get);
            if let Some(ref mut member_plan) = tail {
                match mutation {
                    Mutation::TailMemberSource => {
                        member_plan.source.invocation_origin.0 =
                            member_plan.source.invocation_origin.0.wrapping_add(1);
                    }
                    Mutation::TailMemberRetBody => {
                        member_plan.ret_case_body_origin.0 =
                            member_plan.ret_case_body_origin.0.wrapping_add(1);
                    }
                    Mutation::TailMemberCaptureOrdinal => {
                        member_plan.fresh_result_capture_ordinal =
                            member_plan.fresh_result_capture_ordinal.wrapping_add(1);
                    }
                    _ => {}
                }
            }
            if mutation == Mutation::ContextOnlyKey {
                match first_coordinate_by_context.get(&coordinate.context) {
                    Some(first) => coordinate = first.clone(),
                    None => {
                        first_coordinate_by_context
                            .insert(coordinate.context, coordinate.clone());
                    }
                }
            }
            let collides = confluences.contains_key(&coordinate);
            if collides {
                match mutation {
                    Mutation::SourceIdentityInKey => {
                        coordinate.call_origin =
                            StaticOriginId(coordinate.call_origin.0.wrapping_add(1));
                    }
                    Mutation::ProjectionInKey => {
                        projection.destination_body_origin = StaticOriginId(
                            projection.destination_body_origin.0.wrapping_add(1),
                        );
                        coordinate.call_origin =
                            StaticOriginId(coordinate.call_origin.0.wrapping_add(1));
                    }
                    Mutation::DuplicateFirstMember => {
                        member = confluences
                            .get(&coordinate)
                            .and_then(|class| class.members.keys().next())
                            .expect("a colliding class has one prior member")
                            .clone();
                    }
                    Mutation::FilterCollidingMember => continue,
                    Mutation::RouteDisagreement => {
                        // The colliding write fixture is Direct. A difference
                        // in Tail sources is lawful, but Direct-vs-Tail kind at
                        // one generated entry cannot be selected.
                        projection.route = match projection.route {
                            CheckedIhGeneratedEntryRoute::DirectInvocationReturn { .. } => {
                                CheckedIhGeneratedEntryRoute::TailProducerToRet
                            }
                            CheckedIhGeneratedEntryRoute::TailProducerToRet => {
                                CheckedIhGeneratedEntryRoute::DirectInvocationReturn {
                                    source: CheckedIhFreshResultSource {
                                        invocation_origin: projection.arrival.invocation_origin,
                                        call_origin: projection.arrival.call_origin,
                                        callee_origin: projection.arrival.callee_origin,
                                        binding: projection.arrival.binding,
                                        immediate_k_locator: projection.arrival.immediate_k_locator.clone(),
                                    },
                                    destination: inheritance.fresh_result_destination.clone(),
                                }
                            }
                        };
                    }
                    _ => mutate_checked_ih_generated_entry_projection(
                        &mut projection,
                        mutation,
                    ),
                }
            }
        }
        if let Some(existing) = caller_by_context.insert(coordinate.context, retarget_caller.clone())
        {
            if existing != retarget_caller {
                return Err(planner_error(
                    "two generated-entry classes for one context name different retarget callers",
                ));
            }
        }
        match confluences.get_mut(&coordinate) {
            Some(confluence) => {
                if confluence.projection != projection {
                    return Err(planner_error(
                        "source-specific inheritances at one generated entry disagree on their typed consumer projection, including the fresh-result route",
                    ));
                }
                if confluence.retarget_caller != retarget_caller {
                    return Err(planner_error(
                        "source-specific inheritances at one generated entry disagree on the audited retarget caller",
                    ));
                }
                if confluence.members.insert(member, tail).is_some() {
                    return Err(planner_error(
                        "one source-call identity was inserted twice into one generated-entry class",
                    ));
                }
            }
            None => {
                confluences.insert(
                    coordinate,
                    CheckedIhGeneratedEntryConfluence {
                        members: BTreeMap::from([(member, tail)]),
                        retarget_caller,
                        projection,
                    },
                );
            }
        }
    }
    #[cfg(feature = "px8-ds-test-support")]
    if GENERATED_ENTRY_CONFLUENCE_MUTATION.with(Cell::get)
        == CheckedIhGeneratedEntryConfluenceMutation::RemoveFirstMember
    {
        if let Some(class) = confluences
            .values_mut()
            .find(|class| class.members.len() > 1)
        {
            let member = class
                .members
                .keys()
                .next()
                .expect("a nonempty class has a first member")
                .clone();
            class.members.remove(&member);
        }
    }
    Ok(confluences)
}

/// Publish application-seat input indices only after total generated-entry
/// admissions have classified the complete checked-IH call population.
/// A NonGoverned admission is an index seat, never route authority: its
/// selected transport remains the independent force-site decision.
impl StaticTransitionPlan<'_> {
    pub(in crate::cranelift_backend) fn derive_checked_ih_transport_input_at(
        &self,
        transport: &CheckedIhEnvironmentTransport,
        ordinal: u32,
        coordinate: ContinuationSourceCoordinate,
        application_origin: StaticOriginId,
    ) -> Result<u32, CraneliftBackendError> {
        let units = self.continuation_units()?;
        let source = units.iter().find(|unit| unit.id() == transport.source_specialization)
            .ok_or_else(|| planner_error("a transport application has no source unit"))?;
        let input = source.continuation_inputs()?.into_iter()
            .find(|input| input.ordinal == ordinal && input.coordinate == coordinate)
            .ok_or_else(|| planner_error("a transport application has no declared input"))?;
        let owner = occurrence_authority(self, application_origin)?.owner;
        let root = continuation_owner_source_root(self, owner)?;
        let entry = continuation_owner_entry_sources(self, owner)?.into_iter()
            .map(ContinuationValueSourceAuthority::source).collect::<Vec<_>>();
        let (_, reached) = walk_continuation_value_environment(
            self, root, application_origin, &entry,
        )?;
        let reached = reached.ok_or_else(|| planner_error(
            "a transport application occurrence is outside its source-authority walk",
        ))?;
        match probe_nearest_exact_alias(&input.requested_source_slot(), &reached)? {
            ExactAliasProbe::Found(index) => Ok(index),
            other => Err(planner_error(format!(
                "a transport application at {application_origin:?} has no exact input binding: {other:?}",
            ))),
        }
    }
}

pub(in crate::cranelift_backend::planning::static_transition) fn publish_checked_ih_transport_application_inputs(
    plan: &StaticTransitionPlan<'_>,
) -> Result<CheckedIhTransportApplicationInputs, CraneliftBackendError> {
    let resolutions = build_checked_binder_provenance(plan)?;
    let units = plan.continuation_units()?;
    let mut result = CheckedIhTransportApplicationInputs::new();
    for access in plan.checked_ih_generated_entry_accesses.values() {
        let population = checked_ih_generated_entry_call_population(
            plan, access.worker_body_origin, &resolutions,
        )?;
        if population.keys().copied().collect::<BTreeSet<_>>()
            != access.admissions.keys().copied().collect::<BTreeSet<_>>()
        {
            return Err(planner_error("application-seat admissions disagree with the closed checked-IH call population"));
        }
        for (seat, admission) in &access.admissions {
            let CheckedIhCallee::Direct(binding) = population.get(seat).ok_or_else(|| planner_error(
                "an admitted application seat has no checked-IH binder provenance",
            ))? else { continue };
            for transport in &plan.checked_ih_environment_transports {
                if transport.destination_owner != ContinuationEmissionOwner::Specialization(access.enclosing_specialization)
                    || transport.destination_body_origin != access.worker_body_origin
                    || (binding.frame_origin, binding.recursive_position)
                        != (transport.source_continuation_origin, transport.source_recursive_position)
                {
                    continue;
                }
                if let CheckedIhGeneratedEntryAdmission::Governed(_) = admission {
                    let governed_member = plan.checked_ih_generated_entry_confluences.iter().any(
                        |(key, class)| key.context == access.context
                            && key.invocation_origin == seat.invocation_origin
                            && key.call_origin == seat.call_origin
                            && key.callee_origin == seat.callee_origin
                            && class.members.contains_key(&transport.source_call_identity),
                    );
                    if !governed_member {
                        return Err(planner_error(
                            "a governed application seat links to a transport outside its confluence",
                        ));
                    }
                }
                let source = units.iter().find(|unit| unit.id() == transport.source_specialization)
                    .ok_or_else(|| planner_error("an application-seat transport has no source unit"))?;
                if transport.destination_construct_origin != source.producer_construct_origin() {
                    return Err(planner_error("the assembler's producer construct differs from per-emitter's destination construct"));
                }
                let mut seen_destinations = BTreeSet::new();
                for input in source.continuation_inputs()? {
                    let stage_one = transport.assembly_continuation_input_index(
                        input.ordinal, input.coordinate, transport.destination_construct_origin,
                    ).ok_or_else(|| planner_error(
                        "an application-seat transport is missing a declared assembly input",
                    ))?;
                    let destination = match stage_one {
                        CheckedIhTransportInputDestination::LexicalEnvironment(_) =>
                            CheckedIhTransportInputDestination::LexicalEnvironment(
                                plan.derive_checked_ih_transport_input_at(
                                    transport, input.ordinal, input.coordinate,
                                    seat.invocation_origin,
                                )?,
                            ),
                        CheckedIhTransportInputDestination::EntryFrame(slot) =>
                            CheckedIhTransportInputDestination::EntryFrame(slot),
                    };
                    if !seen_destinations.insert(destination) {
                        return Err(planner_error("two inputs of one application seat resolve to one environment index"));
                    }
                    let key = (transport.source_call_identity.clone(), access.context,
                        *seat, input.ordinal, input.coordinate);
                    if result.insert(key, destination).is_some() {
                        return Err(planner_error("an application-seat transport input was issued twice"));
                    }
                }
            }
        }
    }
    Ok(result)
}

pub(in crate::cranelift_backend::planning::static_transition) fn validate_checked_ih_transport_application_inputs(
    plan: &StaticTransitionPlan<'_>,
    published: &CheckedIhTransportApplicationInputs,
) -> Result<(), CraneliftBackendError> {
    if &publish_checked_ih_transport_application_inputs(plan)? != published {
        return Err(planner_error("application-seat transport inputs differ from the complete admitted binding derivation"));
    }
    Ok(())
}

/// The recursive result that one call of the population asks for. Only a direct
/// one can be the source of a transport.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum CheckedIhCallee {
    Direct(CheckedIhBinding),
    Lifted {
        frame_origin: StaticOriginId,
        source_position: u32,
    },
}

fn checked_ih_generated_entry_call_population(
    plan: &StaticTransitionPlan<'_>,
    worker_body_origin: StaticOriginId,
    binder_resolutions: &BTreeMap<StaticOriginId, CheckedBinderResolution>,
) -> Result<
    BTreeMap<CheckedIhGeneratedEntryCallCoordinate, CheckedIhCallee>,
    CraneliftBackendError,
> {
    let mut pending = vec![worker_body_origin];
    let mut visited = BTreeSet::new();
    let mut population = BTreeMap::new();
    while let Some(origin) = pending.pop() {
        if !visited.insert(origin) {
            continue;
        }
        if matches!(
            plan.planned_occurrence_expr(origin)?,
            RuntimeExpr::CheckedComputationalIHInvocation { .. }
        ) {
            let call_origin = plan.semantic.child_origin(origin, 0)?;
            let RuntimeExpr::Call { .. } = plan.planned_occurrence_expr(call_origin)? else {
                return Err(planner_error(
                    "a checked-IH call-population row does not wrap one exact call",
                ));
            };
            let callee_origin = plan.semantic.child_origin(call_origin, 0)?;
            let RuntimeExpr::Var(index) = plan.planned_occurrence_expr(callee_origin)? else {
                return Err(planner_error(
                    "a checked-IH call-population row has no exact Var callee",
                ));
            };
            let resolution = binder_resolutions.get(&callee_origin).ok_or_else(|| {
                planner_error(
                    "a checked-IH call-population Var has no forward binder resolution",
                )
            })?;
            let callee = match resolution.provenance {
                CheckedBinderProvenance::InductionHypothesis(binding) => {
                    CheckedIhCallee::Direct(binding)
                }
                CheckedBinderProvenance::LiftedInductionHypothesis {
                    frame_origin,
                    source_position,
                } => CheckedIhCallee::Lifted {
                    frame_origin,
                    source_position,
                },
                CheckedBinderProvenance::ConstructorChild { .. }
                | CheckedBinderProvenance::LexicalClosureParameter { .. }
                | CheckedBinderProvenance::LexicalClosureCapture { .. }
                | CheckedBinderProvenance::Ordinary => {
                    return Err(planner_error(
                        "a checked-IH call-population Var is not a typed induction-hypothesis binding",
                    ));
                }
            };
            if resolution.immediate_environment_index != *index {
                return Err(planner_error(
                    "a checked-IH call-population Var disagrees with its immediate binder index",
                ));
            }
            let key = CheckedIhGeneratedEntryCallCoordinate {
                invocation_origin: origin,
                call_origin,
                callee_origin,
            };
            if population.insert(key, callee).is_some() {
                return Err(planner_error(
                    "one checked-IH call-population key was derived more than once",
                ));
            }
        }
        pending.extend(plan.semantic.child_origins(origin)?.iter().rev().copied());
    }
    Ok(population)
}

pub(in crate::cranelift_backend::planning::static_transition) fn build_checked_ih_generated_entry_accesses(
    plan: &StaticTransitionPlan<'_>,
    confluences: &BTreeMap<
        CheckedIhGeneratedEntryCoordinate,
        CheckedIhGeneratedEntryConfluence,
    >,
) -> Result<
    BTreeMap<super::ContinuationContextId, CheckedIhGeneratedEntryAccess>,
    CraneliftBackendError,
> {
    let binder_resolutions = build_checked_binder_provenance(plan)?;
    let context_ids = confluences
        .keys()
        .map(|coordinate| coordinate.context)
        .collect::<BTreeSet<_>>();
    let contexts = plan.continuation_contexts()?;
    let mut accesses = BTreeMap::new();
    for context_id in context_ids {
        let context = contexts
            .iter()
            .find(|context| context.id() == context_id)
            .ok_or_else(|| planner_error("a generated-entry class names no exact context"))?;
        let population = checked_ih_generated_entry_call_population(
            plan,
            context.worker_body_origin(),
            &binder_resolutions,
        )?;
        let population_keys = population.keys().copied().collect::<BTreeSet<_>>();

        let mut governed = BTreeMap::new();
        #[cfg(feature = "px8-ds-test-support")]
        let mut first_governed_key = None;
        for (coordinate, confluence) in confluences {
            if coordinate.context != context_id {
                continue;
            }
            if coordinate.enclosing_specialization != context.enclosing_specialization()
                || coordinate.worker_body_origin != context.worker_body_origin()
            {
                return Err(planner_error(
                    "a generated-entry class disagrees with its exact context identity",
                ));
            }
            let key = CheckedIhGeneratedEntryCallCoordinate {
                invocation_origin: coordinate.invocation_origin,
                call_origin: coordinate.call_origin,
                callee_origin: coordinate.callee_origin,
            };
            #[cfg(feature = "px8-ds-test-support")]
            let key = if checked_ih_generated_entry_admission_mutation()
                == CheckedIhGeneratedEntryAdmissionMutation::GovernedProjectedCollision
            {
                match first_governed_key {
                    Some(first) => first,
                    None => {
                        first_governed_key = Some(key);
                        key
                    }
                }
            } else {
                key
            };
            if let Some(existing) = governed.insert(key, confluence.projection.clone()) {
                if existing != confluence.projection {
                    return Err(planner_error(
                        "two governed coordinates project one call key to different typed projections",
                    ));
                }
            }
        }
        let governed_keys = governed.keys().copied().collect::<BTreeSet<_>>();
        if !governed_keys.is_subset(&population_keys) {
            return Err(planner_error(
                "governed generated-entry call keys are not a subset of the closed call population",
            ));
        }
        if governed_keys
            .iter()
            .any(|key| matches!(population[key], CheckedIhCallee::Lifted { .. }))
        {
            return Err(planner_error(
                "a governed generated-entry call asks for the result of a child inside a container",
            ));
        }
        let non_governed_keys = population_keys
            .difference(&governed_keys)
            .copied()
            .collect::<BTreeSet<_>>();

        let mut admissions = BTreeMap::new();
        for (key, projection) in governed {
            if admissions
                .insert(key, CheckedIhGeneratedEntryAdmission::Governed(projection))
                .is_some()
            {
                return Err(planner_error(
                    "one governed generated-entry admission key was inserted twice",
                ));
            }
        }
        #[cfg(feature = "px8-ds-test-support")]
        let mut first_non_governed_key = None;
        for key in &non_governed_keys {
            #[cfg(feature = "px8-ds-test-support")]
            let key = if checked_ih_generated_entry_admission_mutation()
                == CheckedIhGeneratedEntryAdmissionMutation::NonGovernedProjectedCollision
            {
                match first_non_governed_key {
                    Some(first) => first,
                    None => {
                        first_non_governed_key = Some(*key);
                        *key
                    }
                }
            } else {
                *key
            };
            #[cfg(not(feature = "px8-ds-test-support"))]
            let key = *key;
            if admissions
                .insert(key, CheckedIhGeneratedEntryAdmission::NonGoverned)
                .is_some()
            {
                return Err(planner_error(
                    "one NonGoverned generated-entry admission key was inserted twice or overlapped Governed",
                ));
            }
        }

        #[cfg(feature = "px8-ds-test-support")]
        match checked_ih_generated_entry_admission_mutation() {
            CheckedIhGeneratedEntryAdmissionMutation::DropGoverned => {
                if let Some(key) = governed_keys.first() {
                    admissions.remove(key);
                }
            }
            CheckedIhGeneratedEntryAdmissionMutation::DropNonGoverned => {
                if let Some(key) = non_governed_keys.first() {
                    admissions.remove(key);
                }
            }
            CheckedIhGeneratedEntryAdmissionMutation::DuplicateGoverned => {
                if let Some(key) = governed_keys.first() {
                    let admission = admissions
                        .get(key)
                        .expect("the governed admission was inserted above")
                        .clone();
                    if admissions.insert(*key, admission).is_some() {
                        return Err(planner_error(
                            "one Governed generated-entry admission key was inserted twice",
                        ));
                    }
                }
            }
            CheckedIhGeneratedEntryAdmissionMutation::DuplicateNonGoverned => {
                if let Some(key) = non_governed_keys.first() {
                    if admissions
                        .insert(*key, CheckedIhGeneratedEntryAdmission::NonGoverned)
                        .is_some()
                    {
                        return Err(planner_error(
                            "one NonGoverned generated-entry admission key was inserted twice",
                        ));
                    }
                }
            }
            CheckedIhGeneratedEntryAdmissionMutation::GovernedToNonGoverned => {
                if let Some(key) = governed_keys.first() {
                    admissions.insert(*key, CheckedIhGeneratedEntryAdmission::NonGoverned);
                }
            }
            CheckedIhGeneratedEntryAdmissionMutation::NonGovernedToGoverned => {
                if let (Some(non_governed), Some(projection)) = (
                    non_governed_keys.first(),
                    admissions.values().find_map(|admission| match admission {
                        CheckedIhGeneratedEntryAdmission::Governed(projection) => {
                            Some(projection.clone())
                        }
                        CheckedIhGeneratedEntryAdmission::NonGoverned => None,
                    }),
                ) {
                    admissions.insert(
                        *non_governed,
                        CheckedIhGeneratedEntryAdmission::Governed(projection),
                    );
                }
            }
            CheckedIhGeneratedEntryAdmissionMutation::Exact
            | CheckedIhGeneratedEntryAdmissionMutation::GovernedProjectedCollision
            | CheckedIhGeneratedEntryAdmissionMutation::NonGovernedProjectedCollision => {}
        }

        let admission_keys = admissions.keys().copied().collect::<BTreeSet<_>>();
        let admitted_governed = admissions
            .iter()
            .filter_map(|(key, admission)| {
                matches!(admission, CheckedIhGeneratedEntryAdmission::Governed(_))
                    .then_some(*key)
            })
            .collect::<BTreeSet<_>>();
        let admitted_non_governed = admissions
            .iter()
            .filter_map(|(key, admission)| {
                matches!(admission, CheckedIhGeneratedEntryAdmission::NonGoverned)
                    .then_some(*key)
            })
            .collect::<BTreeSet<_>>();
        if admission_keys != population_keys {
            return Err(planner_error(
                "total generated-entry admission keys are not equal to the closed call population",
            ));
        }
        if admitted_governed != governed_keys {
            return Err(planner_error(
                "governed generated-entry admission keys are not equal to the projected governed set",
            ));
        }
        if admitted_non_governed != non_governed_keys {
            return Err(planner_error(
                "non-governed generated-entry admission keys are not equal to the explicit P-minus-G set",
            ));
        }
        if !admitted_governed.is_disjoint(&admitted_non_governed) {
            return Err(planner_error(
                "governed and non-governed generated-entry admissions are not disjoint",
            ));
        }
        accesses.insert(
            context_id,
            CheckedIhGeneratedEntryAccess {
                context: context_id,
                enclosing_specialization: context.enclosing_specialization(),
                worker_body_origin: context.worker_body_origin(),
                admissions,
            },
        );
    }
    Ok(accesses)
}

pub(in crate::cranelift_backend::planning::static_transition) fn validate_checked_ih_generated_entry_accesses(
    plan: &StaticTransitionPlan<'_>,
    confluences: &BTreeMap<
        CheckedIhGeneratedEntryCoordinate,
        CheckedIhGeneratedEntryConfluence,
    >,
    accesses: &BTreeMap<super::ContinuationContextId, CheckedIhGeneratedEntryAccess>,
) -> Result<(), CraneliftBackendError> {
    if accesses != &build_checked_ih_generated_entry_accesses(plan, confluences)? {
        return Err(planner_error(
            "checked-IH generated-entry admissions are not the exact closed P/G/N derivation",
        ));
    }
    Ok(())
}

#[cfg(feature = "px8-ds-test-support")]
pub(super) fn record_checked_ih_generated_entry_admissions(
    plan: &StaticTransitionPlan<'_>,
    accesses: &BTreeMap<super::ContinuationContextId, CheckedIhGeneratedEntryAccess>,
) -> Result<(), CraneliftBackendError> {
    if !GENERATED_ENTRY_OBSERVATION_ACTIVE.with(Cell::get) {
        return Ok(());
    }
    let binder_resolutions = build_checked_binder_provenance(plan)?;
    let mut rows = Vec::new();
    for access in accesses.values() {
        let population = checked_ih_generated_entry_call_population(
            plan,
            access.worker_body_origin,
            &binder_resolutions,
        )?;
        for (key, callee) in population {
            let (binding_frame_origin, binding_position, binding_lifted) = match callee {
                CheckedIhCallee::Direct(binding) => {
                    (binding.frame_origin, binding.recursive_position, false)
                }
                CheckedIhCallee::Lifted {
                    frame_origin,
                    source_position,
                } => (frame_origin, source_position, true),
            };
            let admission = access.admissions.get(&key).ok_or_else(|| {
                planner_error("an observed admission population row is absent after validation")
            })?;
            rows.push(CheckedIhGeneratedEntryAdmissionObservation {
                context: access.context.0,
                enclosing_specialization: access.enclosing_specialization.0,
                worker_body_origin: access.worker_body_origin.0,
                binding_frame_origin: binding_frame_origin.0,
                binding_recursive_position: binding_position,
                binding_lifted,
                invocation_origin: key.invocation_origin.0,
                call_origin: key.call_origin.0,
                callee_origin: key.callee_origin.0,
                governed: matches!(admission, CheckedIhGeneratedEntryAdmission::Governed(_)),
                installed: false,
                installation_count: 0,
                raw_arrival_count: 0,
                admission_outcome_count: 0,
                governed_validation_count: 0,
                ordinary_continuation_count: 0,
            });
        }
    }
    rows.sort_by_key(|row| {
        (
            row.context,
            row.invocation_origin,
            row.call_origin,
            row.callee_origin,
        )
    });
    GENERATED_ENTRY_ADMISSION_OBSERVATIONS.with(|observations| {
        *observations.borrow_mut() = rows;
    });
    Ok(())
}

pub(in crate::cranelift_backend::planning::static_transition) fn validate_checked_ih_generated_entry_confluences(
    plan: &StaticTransitionPlan<'_>,
    confluences: &BTreeMap<
        CheckedIhGeneratedEntryCoordinate,
        CheckedIhGeneratedEntryConfluence,
    >,
) -> Result<(), CraneliftBackendError> {
    let rebuilt = build_checked_ih_generated_entry_confluences(plan)?;
    if confluences != &rebuilt {
        return Err(planner_error(
            "checked-IH generated-entry confluences are not the exact closed planner derivation",
        ));
    }

    // A' (Architect C, evt_40dme966hce0a): derive the governed-pair cross-check from
    // the CANONICAL inert inheritance derivation, NOT the stored, mutable field.
    // The confluences are already built from the canonical derivation (build_checked_
    // ih_generated_entry_confluences), so this keeps validate_confluences internally
    // consistent under SuppressForInertness (which empties the stored field but not
    // the canonical). The stored field's own well-formedness (stored == canonical) is
    // asserted separately by validate_checked_ih_continuation_inheritances, keeping
    // that validator the SOLE reader of the stored field.
    let mut governed_pairs = BTreeSet::new();
    for inheritance in &build_checked_ih_continuation_inheritances(plan)? {
        if let Some((coordinate, member, _, _, _)) =
            checked_ih_generated_entry_row(plan, inheritance)?
        {
            governed_pairs.insert((coordinate, member));
        }
    }
    let certificate_pairs = confluences
        .iter()
        .flat_map(|(coordinate, confluence)| {
            confluence
                .members
                .keys()
                .cloned()
                .map(|member| (coordinate.clone(), member))
        })
        .collect::<BTreeSet<_>>();
    if governed_pairs != certificate_pairs {
        return Err(planner_error(
            "governed generated-entry rows and certificate members are not equal as sets",
        ));
    }

    let certificate_keys = confluences.keys().cloned().collect::<BTreeSet<_>>();
    let accesses = build_checked_ih_generated_entry_accesses(plan, confluences)?;
    let mut installed_keys = BTreeSet::new();
    for access in accesses.values() {
        for (key, admission) in &access.admissions {
            let CheckedIhGeneratedEntryAdmission::Governed(projection) = admission else {
                continue;
            };
            installed_keys.insert(CheckedIhGeneratedEntryCoordinate {
                context: access.context,
                enclosing_specialization: access.enclosing_specialization,
                worker_body_origin: access.worker_body_origin,
                binding: projection.binding(),
                invocation_origin: key.invocation_origin,
                call_origin: key.call_origin,
                callee_origin: key.callee_origin,
            });
        }
    }
    if certificate_keys != installed_keys {
        return Err(planner_error(
            "certificate and sanitized context-installed generated-entry keys are not equal as sets",
        ));
    }
    Ok(())
}

impl StaticTransitionPlan<'_> {
    pub(in crate::cranelift_backend) fn checked_ih_generated_entry_access_for_context(
        &self,
        context: super::ContinuationContextId,
        enclosing_specialization: ContinuationSpecializationId,
        worker_body_origin: StaticOriginId,
    ) -> Result<Option<CheckedIhGeneratedEntryAccess>, CraneliftBackendError> {
        let exact_context = self
            .continuation_contexts()?
            .into_iter()
            .find(|candidate| candidate.id() == context)
            .ok_or_else(|| planner_error("a generated-entry access names no emitted context"))?;
        if exact_context.enclosing_specialization() != enclosing_specialization
            || exact_context.worker_body_origin() != worker_body_origin
        {
            return Err(planner_error(
                "a generated-entry access request disagrees with its context identity",
            ));
        }
        let access = self.checked_ih_generated_entry_accesses.get(&context).cloned();
        if let Some(access) = &access {
            if access.context != context
                || access.enclosing_specialization != enclosing_specialization
                || access.worker_body_origin != worker_body_origin
            {
                return Err(planner_error(
                    "a stored generated-entry access disagrees with its requested context identity",
                ));
            }
        }
        Ok(access)
    }

    /// (A) preventive collapsibility guard (inc2, Architect evt_1z9x00y6ydjtf /
    /// evt_3cjmm6j2gbtxb). Whether a formed Tail producer-to-Ret forward-Ret edge
    /// for `transport` is forward-edge-collapsible: the producer result reaches
    /// the strict-Ret sink through PURE VALUE-NARROWING alone, with NO intervening
    /// pending control.
    ///
    /// POSITIVE determination only, FAIL-SAFE to base: returns `true` ONLY when
    /// the producer step's self-resumption invocation resolves to exactly one
    /// recursive continuation unit whose body is pure narrowing -- no `Effect`
    /// (Vis), no further checked-IH / same-SCC recursive invocation, and no
    /// subcontinuation / join marker (an outward resume). Any ambiguity -- the
    /// invocation resolves to divergent units (the "units disagree" `Err` = a
    /// pending recursor), to no typed unit (`None`), a body carrying intervening
    /// control, or no canonical inheritance for the producer frame -- returns
    /// `false` so the consumption seat falls to the base source-machine path. Base
    /// is always parity-correct; the forward edge is the optimization that must be
    /// proven safe, so we miss an optimization rather than mis-collapse.
    ///
    /// This is a CONSUMPTION-side scoping predicate: it does NOT gate authority
    /// formation (`planned == formed == base` stays invariant, evt_h0vgd11g5xfb).
    /// The Tail authority still forms; the seat ANDs this with
    /// `tail_worker_body_is_ret_kmatch` to choose the lowering arm. The write's
    /// outer read-then-write effect tail is non-collapsible here (its producer
    /// invocation resumes into a divergent recursor); it already takes base via
    /// the worker-body gate, and this guard keeps the edge off any future effect
    /// tail whose worker body happens to be `Ret{Match}`.
    pub(in crate::cranelift_backend) fn checked_ih_forward_edge_route_collapsible(
        &self,
        transport: &CheckedIhEnvironmentTransport,
    ) -> Result<bool, CraneliftBackendError> {
        let bodies = self.checked_ih_forward_edge_route_candidate_bodies(transport)?;
        let [body] = bodies.as_slice() else {
            // No body or divergent bodies are both unresolved pending control.
            return Ok(false);
        };
        self.checked_ih_body_is_pure_narrowing(*body)
    }

    /// The exact recursive-unit body population behind one forward-edge route.
    ///
    /// The route guard requires a singleton; test support also inspects every
    /// divergent candidate so an effectful body cannot hide behind the
    /// singleton check that already rejects the route. Every input comes from the
    /// canonical, inert inheritance derivation. Missing/ambiguous producer steps
    /// and structurally invalid invocation coordinates fail closed to no bodies.
    fn checked_ih_forward_edge_route_candidate_bodies(
        &self,
        transport: &CheckedIhEnvironmentTransport,
    ) -> Result<Vec<StaticOriginId>, CraneliftBackendError> {
        let producer_active_frame = transport
            .source_call_identity()
            .token
            .worker
            .parent_origin;
        // Read the producer self-resumption step from the CANONICAL continuation
        // inheritances DERIVED from the inert plan -- never the stored, suppressible
        // `checked_ih_continuation_inheritances` field (whose sole reader is
        // `validate_checked_ih_continuation_inheritances`). This guard's result gates
        // a codegen arm at the consumption seams, so it must be a pure function of the
        // inert plan: sourcing it from the stored certificate would re-introduce the
        // inc1 C byte-inertness LAYERING defect (Architect evt_70qj45jjt8sqm /
        // evt_1ftjw17axfm9q) -- SuppressForInertness clears the stored field, which
        // would flip the collapse arm and diverge the final-codegen hash. This mirrors
        // the plan-proof's canonical re-source; validate asserts stored == canonical, so
        // the determination is unchanged for every real route on the normal path.
        for inheritance in &build_checked_ih_continuation_inheritances(self)? {
            if inheritance.transport != *transport {
                continue;
            }
            let mut producer_steps = inheritance
                .capability
                .self_resumption_steps
                .iter()
                .filter(|step| step.active_frame_origin == producer_active_frame);
            let Some(producer_step) = producer_steps.next() else {
                continue;
            };
            if producer_steps.next().is_some() {
                return Ok(Vec::new());
            }
            return Ok(
                checked_ih_invocation_recursive_unit_bodies(self, producer_step)
                    .unwrap_or_default(),
            );
        }
        Ok(Vec::new())
    }

    #[cfg(feature = "px8-ds-test-support")]
    pub(in crate::cranelift_backend) fn checked_ih_forward_edge_route_body_purities(
        &self,
        transport: &CheckedIhEnvironmentTransport,
    ) -> Result<Vec<bool>, CraneliftBackendError> {
        self.checked_ih_forward_edge_route_candidate_bodies(transport)?
            .into_iter()
            .map(|body| self.checked_ih_body_is_pure_narrowing(body))
            .collect()
    }

    /// Whether every executed occurrence reachable from one emitted body is pure
    /// value narrowing with no intervening pending control.
    ///
    /// The proof is fail-closed at calls. Positional children prove argument and
    /// lexical-capture purity, while the callee must resolve to one exact local
    /// `StaticBody` body (an inline closure or a typed declaration-call target),
    /// which is then traversed too. A dynamic/imported/unresolved callee is not a
    /// purity fact and therefore rejects. Merely constructing a closure does not
    /// execute its body, so non-callee closure bodies stay outside the walk.
    ///
    /// Besides the five compiler control markers, a constructed `ITree::Vis` is
    /// suspended effect control. HS5 demonstrated this exact erasure boundary: a
    /// value-returning call can expose a body that returns `Vis`, so checking only
    /// for `RuntimeExpr::Effect` is incomplete. A conservative full walk does not
    /// skip eliminated Match arms; control in a dead arm still rejects.
    fn checked_ih_body_is_pure_narrowing(
        &self,
        root: StaticOriginId,
    ) -> Result<bool, CraneliftBackendError> {
        let mut seen = BTreeSet::new();
        let mut pending = vec![root];
        while let Some(origin) = pending.pop() {
            if !seen.insert(origin) {
                continue;
            }
            match self.planned_occurrence_expr(origin)? {
                RuntimeExpr::Effect { .. }
                | RuntimeExpr::CheckedComputationalIHInvocation { .. }
                | RuntimeExpr::CheckedRecursiveInvocation { .. }
                | RuntimeExpr::CheckedSubcontinuationFrame { .. }
                | RuntimeExpr::CheckedJoinSite { .. } => return Ok(false),
                RuntimeExpr::Construct { constructor, .. }
                    if constructor == &self.process_symbols.itree_vis =>
                {
                    return Ok(false);
                }
                RuntimeExpr::Closure { .. } => {}
                RuntimeExpr::LexicalClosure { captures, .. } => {
                    // Capture words: a purity walk over the literal's source
                    // expressions, which reads no constructed value's ABI.
                    let children = self.semantic.child_origins(origin)?;
                    if children.len() != 1usize.saturating_add(captures.len()) {
                        return Ok(false);
                    }
                    // Child zero is the dormant body. Captures are evaluated now.
                    pending.extend(children.iter().skip(1).copied());
                }
                RuntimeExpr::Call { args, .. } => {
                    let children = self.semantic.child_origins(origin)?;
                    if children.len() != 1usize.saturating_add(args.len()) {
                        return Ok(false);
                    }
                    let callee = children[0];
                    pending.extend(children.iter().skip(1).copied());
                    let body = match self.planned_occurrence_expr(callee)? {
                        RuntimeExpr::Closure { .. } => {
                            let closure_children = self.semantic.child_origins(callee)?;
                            let [body] = closure_children else {
                                return Ok(false);
                            };
                            *body
                        }
                        RuntimeExpr::LexicalClosure { captures, .. } => {
                            let closure_children = self.semantic.child_origins(callee)?;
                            if closure_children.len() != 1usize.saturating_add(captures.len()) {
                                return Ok(false);
                            }
                            pending.extend(closure_children.iter().skip(1).copied());
                            closure_children[0]
                        }
                        RuntimeExpr::DeclarationRef { symbol } => {
                            let Some(declaration) =
                                self.declaration_occurrence_origin(symbol.as_str())
                            else {
                                return Ok(false);
                            };
                            match self.declaration_call_target_class(callee) {
                                Some(DeclarationCallTargetClass::SchedulingEntry) => declaration,
                                Some(DeclarationCallTargetClass::CallableDeclaration) => {
                                    let declaration_children =
                                        self.semantic.child_origins(declaration)?;
                                    match self.planned_occurrence_expr(declaration)? {
                                        RuntimeExpr::Closure { .. }
                                            if declaration_children.len() == 1 =>
                                        {
                                            declaration_children[0]
                                        }
                                        RuntimeExpr::LexicalClosure { captures, .. }
                                            if declaration_children.len()
                                                == 1usize.saturating_add(captures.len()) =>
                                        {
                                            pending.extend(
                                                declaration_children.iter().skip(1).copied(),
                                            );
                                            declaration_children[0]
                                        }
                                        _ => return Ok(false),
                                    }
                                }
                                None => return Ok(false),
                            }
                        }
                        _ => return Ok(false),
                    };
                    pending.push(body);
                }
                _ => {
                    pending.extend(self.semantic.child_origins(origin)?.iter().copied());
                }
            }
        }
        Ok(true)
    }

    /// Form the D2 move-only Tail producer-to-Ret proof after one exact
    /// transport has been selected and before lowering emits its call.
    pub(in crate::cranelift_backend) fn checked_ih_forward_ret_plan_proof(
        &self,
        access: &CheckedIhGeneratedEntryAccess,
        transport: &CheckedIhEnvironmentTransport,
    ) -> Result<Option<CheckedIhForwardRetPlanProof>, CraneliftBackendError> {
        if access.context
            != self
                .continuation_context_for(
                    access.enclosing_specialization,
                    access.worker_body_origin,
                )?
                .ok_or_else(|| {
                    planner_error("the forward Ret access has no exact generated context")
                })?
                .id()
        {
            return Err(planner_error(
                "the forward Ret access coordinate disagrees with its generated context",
            ));
        }
        // The forward-Ret DECISION and every proof value are derived PURELY from
        // inert structure (checked_ih_generated_entry_confluences + access.admissions
        // + transport) below. The continuation-inheritance CERTIFICATE is NOT read
        // here: it is a planning-time well-formedness assertion
        // (validate_checked_ih_continuation_inheritances, including the closure
        // equality `inheritances == build_checked_ih_continuation_inheritances(plan)`)
        // that gates NEITHER this codegen decision NOR any emitted artifact. Reading
        // it here was the RT-COMPOSED-RETURN-FORWARD-RET-EDGE byte-inertness LAYERING
        // defect (Architect C ruling, evt_70qj45jjt8sqm): clearing it
        // (SuppressForInertness) flipped Formed -> None -> base path, changing emitted
        // bytes while the IR (core_semantic_hash) was unchanged. The inert values are
        // provably equal to the former certificate-derived ones (both ==
        // confluence.projection, licensed by the closure-equality validation), which
        // the re-pointed px8 authority controls below PROVE by still rejecting.

        // R3 SHAPE GATE LIVES AT CONSUMPTION, not here (Architect ruling A,
        // evt_h0vgd11g5xfb, the faithful realization of evt_39rn7empzmgym). The
        // PLAN -- the set of real Tail routes -- is a property of the source
        // program and must be STABLE across increments: an effect-performing
        // continuation genuinely IS a Tail producer-to-Ret route, so its
        // authority MUST form here (keeping `planned == formed == base`; the
        // role-witness and population invariants depend on it). What legitimately
        // varies per increment is CONSUMPTION -- how each formed Tail authority is
        // lowered. The forward-Ret closeout (`tail_worker_body_is_ret_kmatch`,
        // core.rs) claims ONLY a pure `Ret{Match}` body; an effect body flows
        // through the existing machinery (the base `call_tail -> Continue` path),
        // exactly as base did for every Tail, and inc2's (a) closeout later flips
        // that consumption arm. Do NOT re-narrow formation here.

        let classes = self
            .checked_ih_generated_entry_confluences
            .iter()
            .filter(|(coordinate, class)| {
                coordinate.context == access.context
                    && coordinate.enclosing_specialization == access.enclosing_specialization
                    && coordinate.worker_body_origin == access.worker_body_origin
                    && class.members.contains_key(transport.source_call_identity())
            })
            .collect::<Vec<_>>();
        let (coordinate, confluence) = match classes.as_slice() {
            // Inert gate: this transport is not a member of any Tail forward-Ret
            // confluence class in the current function => not a forward-Ret route.
            [] => return Ok(None),
            [class] => *class,
            _ => {
                return Err(planner_error(
                    "the selected transport belongs to more than one generated-entry class in the current function",
                ))
            }
        };
        let key = CheckedIhGeneratedEntryCallCoordinate {
            invocation_origin: coordinate.invocation_origin,
            call_origin: coordinate.call_origin,
            callee_origin: coordinate.callee_origin,
        };
        let selected_projection = match access.admissions.get(&key) {
            Some(CheckedIhGeneratedEntryAdmission::Governed(projection)) => projection,
            // Inert gate: a non-governed or absent admission is not a governed Tail
            // forward-Ret route => None (the forward edge is governed-only).
            Some(CheckedIhGeneratedEntryAdmission::NonGoverned) | None => return Ok(None),
        };
        #[cfg(feature = "px8-ds-test-support")]
        access.record_selected_tail_projection_control(
            coordinate.invocation_origin,
            coordinate.call_origin,
            coordinate.callee_origin,
        );
        if selected_projection != &confluence.projection {
            return Err(planner_error(
                "the retained forward Ret confluence projection disagrees with the published access projection",
            ));
        }
        let arrival = &selected_projection.arrival;
        if (
            arrival.binding,
            arrival.invocation_origin,
            arrival.call_origin,
            arrival.callee_origin,
        ) != (
            coordinate.binding,
            coordinate.invocation_origin,
            coordinate.call_origin,
            coordinate.callee_origin,
        ) {
            return Err(planner_error(
                "the forward Ret access coordinate disagrees with its final generated-entry arrival",
            ));
        }

        if !matches!(selected_projection.route(), CheckedIhGeneratedEntryRoute::TailProducerToRet) {
            // A Direct access projection is not a forward-Ret route.
            return Ok(None);
        }
        // The selected transport names the source member. Tail details never
        // enter the generated-entry access; the map is keyed by this identity.
        let tail = confluence
            .members
            .get(transport.source_call_identity())
            .and_then(Option::as_ref)
            .ok_or_else(|| planner_error("a selected Tail transport has no member Tail plan"))?;
        // Independently rederive the transport's route from the inert canonical
        // inheritance, not the stored member plan or the mutable certificate.
        let inheritances = build_checked_ih_continuation_inheritances(self)?;
        let mut own = inheritances.iter().filter(|inheritance| inheritance.transport == *transport);
        let inheritance = own.next().ok_or_else(|| {
            planner_error("a selected Tail transport has no canonical inheritance")
        })?;
        if own.next().is_some() {
            return Err(planner_error("one selected Tail transport has more than one canonical inheritance"));
        }
        let final_step = inheritance.capability.self_resumption_steps.last().ok_or_else(|| {
            planner_error("a selected Tail transport's canonical inheritance has no final step")
        })?;
        let (_, derived_tail) = split_fresh_result_route(
            checked_ih_fresh_result_route(self, inheritance, final_step)?
        );
        if derived_tail.as_ref() != Some(tail) {
            return Err(planner_error("a member's Tail plan disagrees with its transport's own derivation"));
        }
        let CheckedIhTailProducerRoute {
            source,
            selected_case_body_origin,
            active_frame_origin,
            direction,
            ret_case_body_origin,
            ret_input_binder,
            ret_input_delivery,
            fresh_result_capture_ordinal,
        } = tail;
        #[cfg(feature = "px8-ds-test-support")]
        record_composed_return_forward_ret_authority_application();
        #[cfg(feature = "px8-ds-test-support")]
        let compared_producer_source = if composed_return_forward_ret_authority_mutation()
            == ComposedReturnForwardRetAuthorityMutation::ProducerSourceFromEntry
        {
            CheckedIhFreshResultSource {
                invocation_origin: arrival.invocation_origin,
                call_origin: arrival.call_origin,
                callee_origin: arrival.callee_origin,
                binding: arrival.binding,
                immediate_k_locator: arrival.immediate_k_locator.clone(),
            }
        } else {
            source.clone()
        };
        #[cfg(not(feature = "px8-ds-test-support"))]
        let compared_producer_source = source.clone();
        // Re-pointed to the INERT selected_projection `source` (== the former
        // certificate-derived expected_producer_source via confluence.projection).
        // The ProducerSourceFromEntry px8 control still rejects against this inert
        // value, proving inert-equals-certificate on this axis (Architect C ruling).
        if &compared_producer_source != source {
            return Err(planner_error(
                "the Tail producer source disagrees with the selected member's planner-derived producer step",
            ));
        }
        if *direction != CheckedIhFreshResultDirection::Forward
            || *ret_input_delivery != CheckedIhFreshResultRetInputDelivery::ProducerResultDirect
        {
            return Err(planner_error(
                "the forward Ret authority received a non-forward or non-producer-direct plan",
            ));
        }
        let CheckedBinderProvenance::ConstructorChild {
            frame_origin,
            field_position: 0,
        } = ret_input_binder
        else {
            return Err(planner_error(
                "the forward Ret authority plan does not name ConstructorChild field zero",
            ));
        };
        if frame_origin != active_frame_origin {
            return Err(planner_error(
                "the forward Ret authority plan's Ret binder belongs to another active frame",
            ));
        }

        let access_projection = selected_projection;

        #[cfg(feature = "px8-ds-test-support")]
        let compared_projection = if composed_return_forward_ret_authority_mutation()
            == ComposedReturnForwardRetAuthorityMutation::ProjectionDisagreement
        {
            self.checked_ih_generated_entry_confluences
                .values()
                .map(|class| &class.projection)
                .find(|projection| {
                    projection.destination_owner != access_projection.destination_owner
                        || projection.destination_body_origin
                            != access_projection.destination_body_origin
                        || projection.route != access_projection.route
                })
                .cloned()
                .ok_or_else(|| {
                    planner_error(
                        "the projection-disagreement control found no neighboring real projection",
                    )
                })?
        } else {
            selected_projection.clone()
        };
        #[cfg(not(feature = "px8-ds-test-support"))]
        let compared_projection = selected_projection.clone();
        if &compared_projection != access_projection {
            return Err(planner_error(
                "the selected forward Ret projection disagrees with its exact access-coordinate projection",
            ));
        }

        #[cfg(feature = "px8-ds-test-support")]
        let claimed_source = if composed_return_forward_ret_authority_mutation()
            == ComposedReturnForwardRetAuthorityMutation::WrongSource
        {
            self.checked_ih_generated_entry_confluences
                .values()
                .flat_map(|class| class.members.keys())
                .find(|member| *member != transport.source_call_identity())
                .cloned()
                .ok_or_else(|| {
                    planner_error("the wrong-source control found no neighboring source")
                })?
        } else {
            transport.source_call_identity().clone()
        };
        #[cfg(not(feature = "px8-ds-test-support"))]
        let claimed_source = transport.source_call_identity().clone();
        if &claimed_source != transport.source_call_identity() {
            return Err(planner_error(
                "the forward Ret proof source is not the selected transport's own source-call identity",
            ));
        }

        #[cfg(feature = "px8-ds-test-support")]
        let member = if composed_return_forward_ret_authority_mutation()
            == ComposedReturnForwardRetAuthorityMutation::WrongMember
        {
            self.checked_ih_generated_entry_confluences
                .values()
                .flat_map(|class| class.members.keys())
                .find(|member| !confluence.members.contains_key(*member))
                .cloned()
                .ok_or_else(|| {
                    planner_error("the wrong-member control found no neighboring member")
                })?
        } else {
            transport.source_call_identity().clone()
        };
        #[cfg(not(feature = "px8-ds-test-support"))]
        let member = transport.source_call_identity().clone();
        if !confluence.members.contains_key(&member) {
            return Err(planner_error(
                "the selected transport's source-call identity is not a member of the exact forward Ret confluence class",
            ));
        }
        if transport.destination_owner() != selected_projection.destination_owner()
            || transport.source_specialization() != transport.source_call_identity().target()
        {
            return Err(planner_error(
                "the selected forward Ret transport disagrees with its source or destination authority",
            ));
        }

        Ok(Some(CheckedIhForwardRetPlanProof {
            source_call_identity: transport.source_call_identity().clone(),
            entry_invocation_origin: arrival.invocation_origin,
            entry_call_origin: arrival.call_origin,
            entry_callee_origin: arrival.callee_origin,
            entry_binding: arrival.binding,
            entry_immediate_k_locator: arrival.immediate_k_locator.clone(),
            invocation_origin: source.invocation_origin,
            call_origin: source.call_origin,
            callee_origin: source.callee_origin,
            binding: source.binding,
            selected_case_body_origin: *selected_case_body_origin,
            active_frame_origin: *active_frame_origin,
            direction: *direction,
            ret_case_body_origin: *ret_case_body_origin,
            ret_input_field_position: 0,
            delivery: *ret_input_delivery,
            fresh_result_capture_ordinal: *fresh_result_capture_ordinal,
        }))
    }
}

/// One already-issued continuation result edge projected onto the exact lexical
/// closure field whose positional environment may replace the raw closure.
///
/// This is an ephemeral read-only join over the existing continuation call,
/// specialization, source-occurrence, and ABI planes. It is not stored in the
/// plan and cannot create authority absent from those relations.
#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
struct BoundaryContinuationResultProof {
    owner: ContinuationEmissionOwner,
    producer_result_origin: StaticOriginId,
    producer_construct_origin: StaticOriginId,
    recursive_position: u32,
    seat: StaticOriginId,
    body_origin: StaticOriginId,
    params: Vec<String>,
    capture_words: Vec<super::continuations::ClosureCaptureWord>,
    source_owner: PredeclaredFunctionId,
    target: ContinuationSpecializationId,
}

fn validate_boundary_continuation_result_proof_population(
    expected: &[BoundaryContinuationResultProof],
    actual: &[BoundaryContinuationResultProof],
) -> Result<(), CraneliftBackendError> {
    let mut seen = BTreeSet::new();
    for proof in actual {
        if !seen.insert(proof) {
            return Err(planner_error(
                "the retained result-closure proof population duplicates an exact typed occurrence",
            ));
        }
        if expected.contains(proof) {
            continue;
        }
        if expected.iter().any(|typed| {
            BoundaryContinuationResultProof {
                owner: proof.owner,
                ..typed.clone()
            } == *proof
        }) {
            return Err(planner_error(
                "a retained result-closure proof changes the exact emission owner",
            ));
        }
        if expected.iter().any(|typed| {
            BoundaryContinuationResultProof {
                body_origin: proof.body_origin,
                ..typed.clone()
            } == *proof
        }) {
            return Err(planner_error(
                "a retained result-closure proof changes the exact closure body",
            ));
        }
        if expected.iter().any(|typed| {
            BoundaryContinuationResultProof {
                recursive_position: proof.recursive_position,
                ..typed.clone()
            } == *proof
        }) {
            return Err(planner_error(
                "a retained result-closure proof changes the exact result constructor field",
            ));
        }
        if expected.iter().any(|typed| {
            BoundaryContinuationResultProof {
                target: proof.target,
                ..typed.clone()
            } == *proof
        }) {
            return Err(planner_error(
                "a retained result-closure proof changes the exact generated continuation target",
            ));
        }
        if expected.iter().any(|typed| {
            BoundaryContinuationResultProof {
                capture_words: proof.capture_words.clone(),
                ..typed.clone()
            } == *proof
        }) {
            return Err(planner_error(
                "a retained result-closure proof changes the exact positional capture run",
            ));
        }
        return Err(planner_error(
            "the retained result-closure proof population widens beyond an exact typed occurrence",
        ));
    }
    if expected.iter().any(|proof| !actual.contains(proof)) {
        return Err(planner_error(
            "the retained result-closure proof population omits an exact typed occurrence",
        ));
    }
    Ok(())
}

#[cfg(feature = "px8-ds-test-support")]
fn mutate_boundary_continuation_result_proof_population(
    plan: &StaticTransitionPlan<'_>,
    proofs: &mut Vec<BoundaryContinuationResultProof>,
) -> Result<(), CraneliftBackendError> {
    let mutation = RETAINED_RESULT_CLOSURE_PROOF_MUTATION.with(Cell::get);
    if mutation == RetainedResultClosureProofMutation::Exact {
        return Ok(());
    }
    if proofs.is_empty() {
        return Err(planner_error(
            "the retained result-closure control found no typed occurrence to mutate",
        ));
    }
    for proof in proofs.iter() {
        eprintln!(
            "retained-result-closure-control mutation={mutation:?} owner={:?} result={:?} construct={:?} field={} seat={:?} body={:?} captures={:?} target={:?}",
            proof.owner,
            proof.producer_result_origin,
            proof.producer_construct_origin,
            proof.recursive_position,
            proof.seat,
            proof.body_origin,
            proof.capture_words,
            proof.target,
        );
    }

    let originals = proofs.clone();
    let mut applied = 0usize;
    match mutation {
        RetainedResultClosureProofMutation::Exact => unreachable!(),
        RetainedResultClosureProofMutation::DropTypedOccurrence => {
            applied = proofs.len();
            proofs.clear();
        }
        RetainedResultClosureProofMutation::DuplicateTypedOccurrence => {
            applied = originals.len();
            proofs.extend(originals);
        }
        RetainedResultClosureProofMutation::SubstituteEveryOtherOwner => {
            let owners = plan
                .continuation_calls()?
                .into_iter()
                .map(|call| call.emission_owner())
                .collect::<BTreeSet<_>>();
            proofs.clear();
            for proof in &originals {
                for owner in owners.iter().copied().filter(|owner| *owner != proof.owner) {
                    let mut substituted = proof.clone();
                    substituted.owner = owner;
                    proofs.push(substituted);
                    applied += 1;
                }
            }
        }
        RetainedResultClosureProofMutation::SubstituteEveryOtherBody => {
            let bodies = plan
                .emittable_units()?
                .into_iter()
                .filter_map(|unit| {
                    matches!(
                        unit.definition(),
                        AbiUnitDefinition::ClosureBody {
                            provenance: AbiCaptureProvenance::Lexical,
                            ..
                        }
                    )
                    .then_some(unit.body_occurrence())
                })
                .collect::<BTreeSet<_>>();
            proofs.clear();
            for proof in &originals {
                for body in bodies
                    .iter()
                    .copied()
                    .filter(|body| *body != proof.body_origin)
                {
                    let mut substituted = proof.clone();
                    substituted.body_origin = body;
                    proofs.push(substituted);
                    applied += 1;
                }
            }
        }
        RetainedResultClosureProofMutation::SubstituteEveryOtherField => {
            proofs.clear();
            for proof in &originals {
                for (position, _) in plan
                    .semantic
                    .child_origins(proof.producer_construct_origin)?
                    .iter()
                    .enumerate()
                    .filter(|(position, _)| *position != proof.recursive_position as usize)
                {
                    let mut substituted = proof.clone();
                    substituted.recursive_position = position as u32;
                    proofs.push(substituted);
                    applied += 1;
                }
            }
        }
        RetainedResultClosureProofMutation::SubstituteEveryOtherTarget => {
            let targets = plan
                .continuation_units()?
                .into_iter()
                .map(|unit| unit.id())
                .collect::<BTreeSet<_>>();
            proofs.clear();
            for proof in &originals {
                for target in targets
                    .iter()
                    .copied()
                    .filter(|target| *target != proof.target)
                {
                    let mut substituted = proof.clone();
                    substituted.target = target;
                    proofs.push(substituted);
                    applied += 1;
                }
            }
        }
        RetainedResultClosureProofMutation::PermuteCaptureOrder => {
            for proof in proofs
                .iter_mut()
                .filter(|proof| proof.capture_words.len() > 1)
            {
                proof.capture_words.rotate_left(1);
                applied += 1;
            }
        }
        RetainedResultClosureProofMutation::WidenToEveryOtherCapturedClosure => {
            let mut neighbors = Vec::new();
            for occurrence in plan.source_occurrences.iter().flatten() {
                let RuntimeExpr::LexicalClosure {
                    captures, params, ..
                } = occurrence.expr
                else {
                    continue;
                };
                if captures.is_empty()
                    || originals
                        .iter()
                        .any(|proof| proof.seat == occurrence.static_origin)
                {
                    continue;
                }
                let Some(source_owner) = plan.semantic.function_owner(occurrence.static_origin)?
                else {
                    continue;
                };
                let body_origin = plan.semantic.child_origin(occurrence.static_origin, 0)?;
                // Capture words: a test-only widening to the literal's own
                // occurrences, which the proof validator must refuse.
                let capture_origins = (0..captures.len())
                    .map(|ordinal| {
                        plan.semantic
                            .child_origin(occurrence.static_origin, 1 + ordinal)
                    })
                    .collect::<Result<Vec<_>, _>>()?
                    .into_iter()
                    .map(super::continuations::ClosureCaptureWord::Occurrence)
                    .collect::<Vec<_>>();
                neighbors.push((
                    occurrence.static_origin,
                    body_origin,
                    params.clone(),
                    capture_origins,
                    source_owner,
                ));
            }
            for proof in &originals {
                for (seat, body_origin, params, capture_origins, source_owner) in &neighbors {
                    let mut widened = proof.clone();
                    widened.seat = *seat;
                    widened.body_origin = *body_origin;
                    widened.params = params.clone();
                    widened.capture_words = capture_origins.clone();
                    widened.source_owner = *source_owner;
                    proofs.push(widened);
                    applied += 1;
                }
            }
        }
        RetainedResultClosureProofMutation::DropExactStaticBodyCallEdge
        | RetainedResultClosureProofMutation::SuppressResultAuthorizationArm => return Ok(()),
    }
    if applied == 0 {
        return Err(planner_error(
            "the retained result-closure control found no real neighboring row for its mutation",
        ));
    }
    RETAINED_RESULT_CLOSURE_PROOF_MUTATION_APPLIED.with(|count| count.set(applied));
    Ok(())
}

/// Project every lexical-closure member of the planner's already-issued
/// continuation result-edge relation.
///
/// Each coordinate is checked against an independent plane before publication:
/// result/construct/field/target from the causal edge, closure/body/captures from
/// the target specialization, and positional source origins from the semantic
/// tree. A disagreement refuses; it is never treated as non-membership.
fn boundary_continuation_result_proofs(
    plan: &StaticTransitionPlan<'_>,
) -> Result<Vec<BoundaryContinuationResultProof>, CraneliftBackendError> {
    let units = plan.continuation_units()?;
    let owners = plan
        .continuation_calls()?
        .into_iter()
        .map(|call| call.emission_owner())
        .collect::<BTreeSet<_>>();
    let mut proofs = Vec::new();
    for owner in owners {
        for edge in plan.continuation_result_edges_owned_by(owner)? {
            if edge.identity.emission_owner() != owner {
                return Err(planner_error(
                    "a continuation result edge disagrees with the emission owner that projected it",
                ));
            }
            let unit = units
                .iter()
                .find(|unit| unit.id() == edge.identity.target())
                .ok_or_else(|| {
                    planner_error(
                        "a continuation result edge targets no planned specialization",
                    )
                })?;
            if unit.emission_owner() != owner
                || unit.producer_owner() != edge.identity.producer_owner()
                || unit.producer_result_origin() != edge.producer_result_origin
                || unit.producer_construct_origin() != edge.producer_construct_origin
                || unit.recursive_position() != edge.recursive_position
            {
                return Err(planner_error(
                    "a continuation result edge disagrees with its target specialization tuple",
                ));
            }
            let seat = unit.worker_closure_origin();
            let RuntimeExpr::LexicalClosure {
                captures, params, ..
            } = plan.planned_occurrence_expr(seat)?
            else {
                // Seed closures are a different representation population. This
                // projection does not reinterpret them as positional lexical
                // environments.
                continue;
            };
            if captures.is_empty() {
                // M4 deliberately leaves capture-free closures on the ordinary
                // refusal route; no environment needs to cross for them.
                continue;
            }
            let body_origin = plan.semantic.child_origin(seat, 0)?;
            // The capture words of the closure value the seat constructs
            // under the edge's owner: a capturing worker's ABI under a
            // closure-argument root, the literal's captures otherwise.
            let capture_words = plan.closure_capture_words(owner, seat)?;
            let source_owner = plan.semantic.function_owner(seat)?.ok_or_else(|| {
                planner_error(
                    "a continuation result closure has no predeclared source owner",
                )
            })?;
            if unit.worker_body_origin() != body_origin
                || unit.worker_declared_arity() as usize != params.len()
                || unit.worker_capture_count() != capture_words.len()
                || unit.producer_owner() != source_owner
                || plan.semantic.child_origin(
                    edge.producer_construct_origin,
                    edge.recursive_position as usize,
                )? != seat
            {
                return Err(planner_error(
                    "a continuation result edge disagrees with its lexical closure occurrence",
                ));
            }
            let worker_captures = unit
                .ordinary_envelope()?
                .into_iter()
                .filter_map(|role| match role {
                    ContinuationOrdinaryEnvelopeRole::WorkerCapture {
                        ordinal,
                        owner,
                        closure_origin,
                        source,
                        ..
                    } => Some((ordinal, owner, closure_origin, source)),
                    ContinuationOrdinaryEnvelopeRole::NonrecursiveConstructorField { .. } => None,
                })
                .collect::<Vec<_>>();
            let provenance = unit.worker_captures();
            if worker_captures.len() != capture_words.len()
                || worker_captures.iter().enumerate().any(
                    |(position, (ordinal, capture_owner, closure_origin, source))| {
                        *ordinal as usize != position
                            || *capture_owner != source_owner
                            || *closure_origin != seat
                            || match &capture_words[position] {
                                super::continuations::ClosureCaptureWord::Occurrence(origin) => {
                                    *source != ContinuationWorkerCaptureSource::Lexical(*origin)
                                }
                                super::continuations::ClosureCaptureWord::StaticArgumentRun { source: run, .. } => {
                                    !matches!(source, ContinuationWorkerCaptureSource::StaticArgumentRun { .. })
                                        || provenance.get(position).and_then(|capture| capture.run_source())
                                            != Some(run)
                                }
                            }
                    },
                )
            {
                return Err(planner_error(
                    "a continuation result edge's worker captures are not the exact positional closure environment",
                ));
            }
            proofs.push(BoundaryContinuationResultProof {
                owner,
                producer_result_origin: edge.producer_result_origin,
                producer_construct_origin: edge.producer_construct_origin,
                recursive_position: edge.recursive_position,
                seat,
                body_origin,
                params: params.clone(),
                capture_words,
                source_owner,
                target: edge.identity.target(),
            });
        }
    }
    proofs.sort_by_key(|proof| {
        (
            proof.owner,
            proof.producer_result_origin,
            proof.producer_construct_origin,
            proof.recursive_position,
            proof.seat,
            proof.target,
        )
    });
    let expected = proofs.clone();
    #[cfg(feature = "px8-ds-test-support")]
    mutate_boundary_continuation_result_proof_population(plan, &mut proofs)?;
    validate_boundary_continuation_result_proof_population(&expected, &proofs)?;
    Ok(proofs)
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum BoundaryContinuationResultAuthorization {
    NotApplicable,
    Authorized,
}

/// Select the one typed continuation-result proof which claims an environment.
///
/// This classification is separate from authorization so a result-derived
/// environment remains exclusive even if its exact authorization consumer is
/// absent. It stores no authority and grants no crossing by itself.
fn boundary_continuation_result_proof_for_environment(
    plan: &StaticTransitionPlan<'_>,
    environment: &BoundaryClosureEnvironment,
) -> Result<Option<BoundaryContinuationResultProof>, CraneliftBackendError> {
    let matches = boundary_continuation_result_proofs(plan)?
        .into_iter()
        .filter(|proof| proof.owner == environment.owner() && proof.seat == environment.seat())
        .collect::<Vec<_>>();
    let [proof] = matches.as_slice() else {
        if matches.len() > 1 {
            return Err(planner_error(
                "two continuation result edges authorize one boundary closure environment",
            ));
        }
        return Ok(None);
    };
    Ok(Some(proof.clone()))
}

/// Prove that one positional environment is the exact recursive field of one
/// already-issued continuation result edge.
///
/// Absence of a proof for this owner and seat is ordinary non-applicability.
/// Once such a proof exists, every remaining join is part of that proof and
/// disagrees by refusal rather than falling through to a weaker M4 arm.
fn boundary_continuation_result_authorization(
    view: &CallView<'_, '_>,
    environment: &BoundaryClosureEnvironment,
    proof: Option<&BoundaryContinuationResultProof>,
) -> Result<BoundaryContinuationResultAuthorization, CraneliftBackendError> {
    let plan = view.plan();
    let Some(proof) = proof else {
        return Ok(BoundaryContinuationResultAuthorization::NotApplicable);
    };
    // A source emission replaced by closure-argument specializations owns a
    // proof only through one of them. The proof's emission root names that
    // specialization S; the static-body edge is then S's own, from the
    // replacement of the proof's source owner in S's declaration
    // specialization, to S's worker for the seat when it has one. A proof
    // still emitted under the replaced owner has no specialization owner.
    let closure_argument_edge = match plan.continuation_emission_root(proof.owner)? {
        ContinuationEmissionOwner::ClosureArgument(id) => {
            let context = plan.closure_argument_specialization(id)?.scope_context();
            let mut callers = Vec::new();
            for candidate in plan.closure_argument_replacements(proof.source_owner) {
                if plan.closure_argument_specialization(candidate)?.scope_context() == context {
                    callers.push(candidate);
                }
            }
            let [caller] = callers.as_slice() else {
                #[cfg(feature = "px8-ds-test-support")]
                super::closure_arguments::record_closure_argument_owner_refusal(
                    super::closure_arguments::ClosureArgumentOwnerFamily::ProofAuthorization,
                );
                return Err(plan.excluded_closure_argument_owner(proof.source_owner)?.ok_or_else(|| {
                    planner_error(
                        "a closure-argument result proof's source owner has no replacement",
                    )
                })?);
            };
            let worker = plan.closure_arguments.workers.get(&(context, proof.seat)).copied();
            Some((
                plan.closure_argument_function(*caller)?,
                worker.map(|worker| plan.closure_argument_function(worker)).transpose()?,
            ))
        }
        ContinuationEmissionOwner::Predeclared(_) | ContinuationEmissionOwner::Fusion(_) => {
            if let Some(refusal) = plan.excluded_closure_argument_owner(proof.source_owner)? {
                #[cfg(feature = "px8-ds-test-support")]
                super::closure_arguments::record_closure_argument_owner_refusal(
                    super::closure_arguments::ClosureArgumentOwnerFamily::ProofAuthorization,
                );
                return Err(refusal);
            }
            None
        }
        ContinuationEmissionOwner::Specialization(_) => {
            return Err(planner_error("a continuation emission root is a generated context"));
        }
    };
    if proof.body_origin != environment.body_origin()
        || proof.params != environment.params()
        || proof.capture_words != environment.capture_words()
    {
        return Err(planner_error(
            "a retained result-closure proof disagrees with its exact environment descriptor",
        ));
    }

    let RuntimeExpr::Construct { args, .. } =
        plan.planned_occurrence_expr(proof.producer_construct_origin)?
    else {
        return Err(planner_error(
            "a retained result-closure proof names a non-constructor result occurrence",
        ));
    };
    if args.get(proof.recursive_position as usize).is_none() {
        return Err(planner_error(
            "a retained result-closure proof names no result constructor field",
        ));
    }
    let mut parent_records = plan.aggregate_ownership.iter().filter(|record| {
        record.producer == AggregateOccurrenceProducer::Source(proof.producer_construct_origin)
    });
    let Some(parent_record) = parent_records.next() else {
        return Err(planner_error(
            "a retained result-closure proof has no exact parent aggregate record",
        ));
    };
    if parent_records.next().is_some()
        || parent_record.shape != PlannedAggregateShape::Constructor
        || parent_record.owner != Some(proof.source_owner)
        || parent_record.children.len() != args.len()
    {
        return Err(planner_error(
            "a retained result-closure proof disagrees with its exact parent aggregate record",
        ));
    }
    let paired_fields = parent_record
        .children
        .iter()
        .filter(|child| {
            child.position == proof.recursive_position && child.origin == Some(proof.seat)
        })
        .collect::<Vec<_>>();
    let [paired_field] = paired_fields.as_slice() else {
        return Err(planner_error(
            "a retained result-closure proof has no unique paired constructor field",
        ));
    };
    let Some(environment_record) = plan
        .aggregate_ownership
        .get(environment.record().0 as usize)
    else {
        return Err(planner_error(
            "a retained result-closure proof names no environment aggregate record",
        ));
    };
    if environment_record.meet > paired_field.lifetime {
        return Err(planner_error(
            "a retained result-closure environment outlives its exact constructor field",
        ));
    }

    // The result edge selects the generated continuation target. The closure
    // environment independently retains exactly one lexical static-body unit
    // and one raw-owner call edge, so neither endpoint can be recovered from the
    // other or from the closure refusal.
    let target_units = view
        .units()?
        .iter()
        .filter(|unit| {
            matches!(
                unit.definition(),
                AbiUnitDefinition::ClosureBody {
                    defining_origin,
                    provenance: AbiCaptureProvenance::Lexical,
                } if defining_origin == proof.seat
            )
        })
        .collect::<Vec<_>>();
    let [target_unit] = target_units.as_slice() else {
        return Err(planner_error(
            "a retained result-closure proof has no unique lexical static-body target",
        ));
    };
    if target_unit.body_occurrence() != proof.body_origin {
        return Err(planner_error(
            "a retained result-closure proof disagrees with its lexical static-body target",
        ));
    }
    let call_edges = view.edges()?;
    #[cfg(feature = "px8-ds-test-support")]
    let mut reduced = None;
    #[cfg(feature = "px8-ds-test-support")]
    if RETAINED_RESULT_CLOSURE_PROOF_MUTATION.with(Cell::get)
        == RetainedResultClosureProofMutation::DropExactStaticBodyCallEdge
    {
        let left = reduced.insert(call_edges.to_vec());
        left.retain(|edge| {
            !(edge.kind() == EmittableCallKind::StaticBody
                && edge.caller() == proof.source_owner
                && edge.callee() == target_unit.function()
                && edge.callee_origin() == target_unit.entry_origin()
                && edge.call_site_origin() == proof.body_origin)
        });
        let applied = call_edges.len() - left.len();
        RETAINED_RESULT_CLOSURE_PROOF_MUTATION_APPLIED.with(|count| count.set(applied));
        if applied == 0 {
            return Err(planner_error(
                "the retained result-closure target control found no exact static-body call edge",
            ));
        }
    }
    #[cfg(feature = "px8-ds-test-support")]
    let call_edges = reduced.as_deref().unwrap_or(call_edges);
    let (caller, callee) = match closure_argument_edge {
        Some((caller, worker)) => (caller, worker.unwrap_or(target_unit.function())),
        None => (proof.source_owner, target_unit.function()),
    };
    if call_edges
        .iter()
        .filter(|edge| {
            edge.kind() == EmittableCallKind::StaticBody
                && edge.caller() == caller
                && edge.callee() == callee
                && edge.callee_origin() == target_unit.entry_origin()
                && edge.call_site_origin() == proof.body_origin
        })
        .count()
        != 1
    {
        return Err(planner_error(
            "a retained result-closure proof has no unique exact static-body call edge",
        ));
    }
    Ok(BoundaryContinuationResultAuthorization::Authorized)
}

/// One static target admitted at a bind-resume site.
///
/// `environment_record = None` is intentionally expressible for the exactness
/// validator's non-paired control. Production derives `Some` only from an exact
/// owner-and-seat environment descriptor; it never fills a missing pairing.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct BoundaryBindTargetProof {
    body_origin: StaticOriginId,
    environment_record: Option<AggregateOccurrenceId>,
}

impl StaticTransitionPlan<'_> {
    /// Step 1 gate of a closure-argument flow (Architect `evt_69vapvc2d85ah`).
    /// Every `LexicalClosure` member of every flow pairs with exactly one
    /// boundary-closure environment record under each of its emission owners,
    /// by the law of [`boundary_bind_targets_are_exact`]: one lexical
    /// closure-body unit for the member seat, whose body is the descriptor's.
    /// No record is filled in, and no record serves two members.
    pub(super) fn validate_closure_argument_flow_records(&self) -> Result<(), CraneliftBackendError> {
        let unpaired = || {
            planner_error("a closure-argument flow member has no exactly paired environment record")
        };
        if self.closure_argument_flows().is_empty() {
            return Ok(());
        }
        // A `DeclarationRef` member is in class, but native lowering has no
        // select arm for it yet. Refuse before any flow word is written.
        for members in self.closure_argument_flows().values() {
            for &member in members {
                if matches!(self.planned_occurrence_expr(member)?, RuntimeExpr::DeclarationRef { .. }) {
                    return Err(crate::cranelift_backend::surface::unsupported(
                        crate::cranelift_backend::surface::LoweringCause::Fragment,
                        "ClosureArgument",
                        "a closure-argument flow declaration-reference member has no native select arm",
                    ));
                }
            }
        }
        let emitted_units = self.emittable_units()?;
        let origins = UnitEmissionOrigins::of(self)?;
        let mut records = BTreeSet::new();
        for (&(declaration, _), members) in self.closure_argument_flows() {
            for &member in members {
                if !matches!(
                    self.planned_occurrence_expr(member)?,
                    RuntimeExpr::LexicalClosure { .. }
                ) {
                    continue;
                }
                let owners = inline_synthesized_seat_emission_owners(self, &origins, member)?;
                if owners.is_empty() {
                    return Err(unpaired());
                }
                // Test-support mutation (AC-3): drop the pairing of every
                // chained member, the members defined inside the flow's own
                // declaration.
                #[cfg(feature = "px8-ds-test-support")]
                let dropped = std::env::var_os("KEN_SPENT_FLOW_DROP_CHAINED_PAIRING").is_some()
                    && self.semantic.function_owner(member)?
                        == self.semantic.function_owner(declaration)?;
                #[cfg(not(feature = "px8-ds-test-support"))]
                let dropped = false;
                let _ = declaration;
                for owner in owners {
                    let environment = self
                        .boundary_closure_environment(owner, member)?
                        .filter(|_| !dropped)
                        .ok_or_else(unpaired)?;
                    let targets = emitted_units
                        .iter()
                        .filter(|unit| {
                            matches!(
                                unit.definition(),
                                AbiUnitDefinition::ClosureBody {
                                    defining_origin,
                                    provenance: AbiCaptureProvenance::Lexical,
                                } if defining_origin == member
                            )
                        })
                        .map(|unit| BoundaryBindTargetProof {
                            body_origin: unit.body_occurrence(),
                            environment_record: Some(environment.record()),
                        })
                        .collect::<Vec<_>>();
                    if !boundary_bind_targets_are_exact(&targets, environment.body_origin()) {
                        return Err(unpaired());
                    }
                    if !records.insert(environment.record()) {
                        return Err(planner_error(
                            "a closure-argument flow environment record serves two members",
                        ));
                    }
                    // Point 2's one planner check: the carrier issued for
                    // (member, owner) names exactly this paired record as its
                    // Child, carries its (member, worker) arm as its label (none
                    // under a replaced declaration), and
                    // has a wrapper exactly when the flow has two members.
                    let carriers = self
                        .closure_argument_flow_carriers
                        .iter()
                        .filter(|carrier| carrier.member == member && carrier.owner == owner)
                        .collect::<Vec<_>>();
                    let [carrier] = carriers.as_slice() else {
                        return Err(planner_error(
                            "a closure-argument flow member has no exactly one carrier per owner",
                        ));
                    };
                    let label = self.closure_argument_flow_label(
                        (carrier.declaration, carrier.position),
                        member,
                        owner,
                        environment.worker(),
                    )?;
                    if carrier.child != environment.record() || carrier.label != label {
                        return Err(planner_error(
                            "a closure-argument flow carrier is not its member's paired environment record and ordinal",
                        ));
                    }
                }
            }
        }
        if self.closure_argument_flow_carriers.iter().any(|carrier| {
            !matches!(self.planned_occurrence_expr(carrier.member), Ok(RuntimeExpr::LexicalClosure { .. }))
        }) {
            return Err(planner_error("a closure-argument flow carrier names a non-lexical member"));
        }
        Ok(())
    }

    /// The issued carrier of one lexical flow member under one emission owner.
    pub(in crate::cranelift_backend) fn closure_argument_flow_carrier(
        &self,
        owner: ContinuationEmissionOwner,
        member: StaticOriginId,
    ) -> Result<&ClosureArgumentFlowCarrier, CraneliftBackendError> {
        let mut carriers = self
            .closure_argument_flow_carriers
            .iter()
            .filter(|carrier| carrier.member == member && carrier.owner == owner);
        match (carriers.next(), carriers.next()) {
            (Some(carrier), None) => Ok(carrier),
            _ => Err(crate::cranelift_backend::surface::unsupported(
                crate::cranelift_backend::surface::LoweringCause::PlannerInvariant,
                "ClosureArgument",
                "a closure-argument flow member has no exactly paired environment record",
            )),
        }
    }

    /// Every issued carrier of one select arm, across owners.
    pub(in crate::cranelift_backend) fn closure_argument_flow_arm_carriers(
        &self,
        declaration: StaticOriginId,
        position: u32,
        label: u32,
    ) -> Vec<&ClosureArgumentFlowCarrier> {
        self.closure_argument_flow_carriers
            .iter()
            .filter(|carrier| {
                (carrier.declaration, carrier.position) == (declaration, position)
                    && carrier.label == Some(label)
            })
            .collect()
    }
}

/// One closure-argument flow member's carrier under one emission owner
/// (Architect `evt_33f3z0fvm7xtb` point 2). Fields are addressed by role, never
/// by a borrowed physical index: `[Label, Child]`. A flow has at least two
/// members (a one-member flow is structurally unreachable: the changed self
/// argument and the external call each contribute a distinct occurrence, and
/// the flow planner refuses fewer), so there is no unwrapped carrier.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(in crate::cranelift_backend) struct ClosureArgumentFlowCarrier {
    pub(in crate::cranelift_backend) declaration: StaticOriginId,
    pub(in crate::cranelift_backend) position: u32,
    pub(in crate::cranelift_backend) member: StaticOriginId,
    pub(in crate::cranelift_backend) owner: ContinuationEmissionOwner,
    /// The ordinal of the carrier's (member, worker) pair among the flow's
    /// select arms, or `None` when its emission root is a replaced declaration.
    pub(in crate::cranelift_backend) label: Option<u32>,
    /// The issued wrapper record.
    pub(in crate::cranelift_backend) record: AggregateOccurrenceId,
    /// The member's paired boundary closure environment record.
    pub(in crate::cranelift_backend) child: AggregateOccurrenceId,
}

/// A planner-issued role of a closure-argument flow carrier.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(in crate::cranelift_backend) enum ClosureArgumentFlowRole {
    Label,
    Child,
}

impl ClosureArgumentFlowCarrier {
    pub(in crate::cranelift_backend) fn roles(&self) -> &'static [ClosureArgumentFlowRole] {
        &[ClosureArgumentFlowRole::Label, ClosureArgumentFlowRole::Child]
    }

    pub(in crate::cranelift_backend) fn role_index(
        &self,
        role: ClosureArgumentFlowRole,
    ) -> Result<usize, CraneliftBackendError> {
        self.roles().iter().position(|candidate| *candidate == role).ok_or_else(|| {
            planner_error("a closure-argument flow carrier has no such role")
        })
    }
}

/// Issue the carrier population from the final ownership plan. Child is read
/// from the issued environment record of the carrier's own (owner, seat); the
/// pairing gate compares it against the independently resolved descriptor.
pub(super) fn issue_closure_argument_flow_carriers(
    plan: &StaticTransitionPlan<'_>,
) -> Result<Vec<ClosureArgumentFlowCarrier>, CraneliftBackendError> {
    let mut carriers = Vec::new();
    if plan.closure_argument_flows().is_empty() {
        return Ok(carriers);
    }
    let origins = UnitEmissionOrigins::of(plan)?;
    for (&(declaration, position), members) in plan.closure_argument_flows() {
        for &member in members {
            if !matches!(plan.planned_occurrence_expr(member)?, RuntimeExpr::LexicalClosure { .. }) {
                continue;
            }
            for owner in inline_synthesized_seat_emission_owners(plan, &origins, member)? {
                let find = |root: SynthesizedAggregateRoot, role: SynthesizedAggregateRole| {
                    plan.aggregate_ownership.iter().find(|record| {
                        matches!(
                            &record.producer,
                            AggregateOccurrenceProducer::SynthesizedUse {
                                owner: record_owner, seat, path, role: record_role,
                            } if *record_owner == owner
                                && *seat == member
                                && path.root == root
                                && path.steps.is_empty()
                                && *record_role == role
                        )
                    }).map(|record| record.id)
                };
                let Some(child) = find(
                    SynthesizedAggregateRoot::BoundaryClosureEnvironment,
                    SynthesizedAggregateRole::BoundaryClosureEnvironment,
                ) else {
                    // The pairing gate refuses the missing record by name.
                    continue;
                };
                let record = find(
                    SynthesizedAggregateRoot::ClosureArgumentFlow,
                    SynthesizedAggregateRole::ClosureArgumentFlow,
                )
                .ok_or_else(|| {
                    planner_error("a closure-argument flow carrier has no issued record")
                })?;
                let worker = plan.boundary_closure_environment_by_record(child)?.worker();
                carriers.push(ClosureArgumentFlowCarrier {
                    declaration,
                    position,
                    member,
                    owner,
                    label: plan.closure_argument_flow_label((declaration, position), member, owner, worker)?,
                    record,
                    child,
                });
            }
        }
    }
    #[cfg(feature = "px8-ds-test-support")]
    if std::env::var_os("KEN_SPENT_FLOW_CARRIER_CHILD_SWAP").is_some() {
        // Test-support mutation: exchange the Child records of the first two
        // carriers. The pairing gate must refuse it by name.
        if carriers.len() >= 2 {
            let first = carriers[0].child;
            carriers[0].child = carriers[1].child;
            carriers[1].child = first;
        }
    }
    Ok(carriers)
}

/// The closed authorization law for a capture-only bind continuation.
///
/// A singleton body is what permits code identity to remain compile-time. A
/// present environment record is what pairs the response with the captures of
/// its own dynamic closure instance. Either missing fact keeps the generic
/// closure refusal live.
fn boundary_bind_targets_are_exact(
    targets: &[BoundaryBindTargetProof],
    expected_body: StaticOriginId,
) -> bool {
    matches!(
        targets,
        [BoundaryBindTargetProof {
            body_origin,
            environment_record: Some(_),
        }] if *body_origin == expected_body
    )
}

/// Prove the second M4 crossing arm for one exact bind-continuation edge.
///
/// The resume site is the constructor field which directly contains `seat`.
/// Its constructor must be consumed as a recursive position by a planned
/// computational eliminator. The static-body plane must then contain exactly
/// one lexical unit and one call edge for the closure body. Finally the source
/// aggregate's exact field must point at this closure occurrence and the
/// owner-specific positional environment record must fit that field's lifetime.
/// Together those facts state both `Targets(resume) = {body}` and that every
/// dynamic construction places its own environment word in the response field.
fn boundary_bind_continuation_is_authorized(
    view: &CallView<'_, '_>,
    environment: &BoundaryClosureEnvironment,
) -> Result<bool, CraneliftBackendError> {
    let plan = view.plan();
    let seat = environment.seat();
    let mut parents = Vec::new();
    for occurrence in plan.source_occurrences.iter().flatten() {
        for (position, child) in plan
            .semantic
            .child_origins(occurrence.static_origin)?
            .iter()
            .copied()
            .enumerate()
        {
            if child == seat {
                parents.push((occurrence.static_origin, position));
            }
        }
    }
    let [(resume_site, position)] = parents.as_slice() else {
        return Ok(false);
    };
    let RuntimeExpr::Construct { args, .. } = plan.planned_occurrence_expr(*resume_site)? else {
        return Ok(false);
    };
    if args.get(*position).is_none() {
        return Ok(false);
    }

    // The field is a bind/resume position only when the planner's computational
    // case metadata declares this constructor position recursive. This is a
    // structural identity join, never an `ITree::Vis` spelling check.
    let resume_constructor = plan.constructor_symbol_identity(*resume_site)?;
    let mut recursive_position_declared = false;
    for occurrence in plan.source_occurrences.iter().flatten() {
        let RuntimeExpr::ComputationalMatch { cases, .. } = occurrence.expr else {
            continue;
        };
        for (case_index, case) in cases.iter().enumerate() {
            if case.recursive_positions.contains(position)
                && plan.case_constructor_identity(occurrence.static_origin, case_index)?
                    == resume_constructor
            {
                recursive_position_declared = true;
            }
        }
    }
    if !recursive_position_declared {
        return Ok(false);
    }

    // The per-response pairing is derived independently from the source
    // constructor record and the environment record. It is not filled merely
    // because the expected body is known.
    let mut parent_records = plan.aggregate_ownership.iter().filter(|record| {
        record.producer == AggregateOccurrenceProducer::Source(*resume_site)
    });
    let Some(parent_record) = parent_records.next() else {
        return Ok(false);
    };
    if parent_records.next().is_some()
        || parent_record.shape != PlannedAggregateShape::Constructor
        || parent_record.children.len() != args.len()
    {
        return Ok(false);
    }
    let mut paired_fields = parent_record
        .children
        .iter()
        .filter(|child| child.position as usize == *position && child.origin == Some(seat));
    let Some(paired_field) = paired_fields.next() else {
        return Ok(false);
    };
    if paired_fields.next().is_some() {
        return Ok(false);
    }
    let Some(environment_record) = plan.aggregate_ownership.get(environment.record().0 as usize)
    else {
        return Ok(false);
    };
    let response_is_paired = matches!(
        &environment_record.producer,
        AggregateOccurrenceProducer::SynthesizedUse {
            owner,
            seat: record_seat,
            role: SynthesizedAggregateRole::BoundaryClosureEnvironment,
            ..
        } if *owner == environment.owner() && *record_seat == seat
    ) && environment_record.meet <= paired_field.lifetime;

    // Targets come from the ABI's independently issued closure-body units for
    // the defining occurrence. The environment descriptor supplies only the
    // expected body used to validate that set; it does not populate the set.
    let emitted_units = view.units()?;
    let target_units = emitted_units
        .iter()
        .copied()
        .filter(|unit| {
            matches!(
                unit.definition(),
                AbiUnitDefinition::ClosureBody {
                    defining_origin,
                    provenance: AbiCaptureProvenance::Lexical,
                } if defining_origin == seat
            )
        })
        .collect::<Vec<_>>();
    let targets = target_units
        .iter()
        .map(|unit| BoundaryBindTargetProof {
            body_origin: unit.body_occurrence(),
            environment_record: response_is_paired.then_some(environment.record()),
        })
        .collect::<Vec<_>>();
    if !boundary_bind_targets_are_exact(&targets, environment.body_origin()) {
        return Ok(false);
    }
    let target_unit = target_units[0];
    if emitted_units
        .iter()
        .filter(|unit| unit.body_occurrence() == environment.body_origin())
        .count()
        != 1
    {
        return Ok(false);
    }
    let call_edges = view.edges()?;
    if call_edges
        .iter()
        .filter(|edge| {
            edge.kind() == EmittableCallKind::StaticBody
                && edge.callee() == target_unit.function()
                && edge.callee_origin() == target_unit.entry_origin()
        })
        .count()
        != 1
    {
        return Ok(false);
    }

    // Both values are emitted in the same owner. Otherwise a source occurrence
    // could borrow another specialization's environment record.
    let origins = UnitEmissionOrigins::of(plan)?;
    if !inline_synthesized_seat_emission_owners(plan, &origins, seat)?
        .contains(&environment.owner())
        || !inline_synthesized_seat_emission_owners(plan, &origins, *resume_site)?
            .contains(&environment.owner())
    {
        return Ok(false);
    }
    Ok(true)
}

/// Every record names a DISTINCT producer.
///
/// This is the non-aliasing law of the occurrence domain, and it is production
/// code rather than a test because it is what makes an identity an identity: if
/// two records shared a producer, one seat's record could authorize another
/// seat's allocation and the lane chosen for one node would govern a different
/// one. Two uses of a role at two seats must be two occurrences; two records for
/// ONE use is the same failure seen from the other side.
/// Whether one lexical closure occurrence is structurally contained in a
/// value returned by the exact emitted owner.
///
/// This is the authorization boundary for `BoundaryClosureEnvironment` records.
/// It follows result flow through control wrappers, from a variable to the `let`
/// that binds it, and descends only through value-container fields. A closure
/// merely present in an emitted body is not a boundary value and receives no
/// record.
fn boundary_result_value_contains_closure(
    plan: &StaticTransitionPlan<'_>,
    root: StaticOriginId,
    closure: StaticOriginId,
) -> Result<bool, CraneliftBackendError> {
    // With each occurrence, what the binders since the root stand for, the
    // innermost last: the value of a `let`, or nothing for a field of a match.
    let mut pending = vec![(root, Vec::<Option<StaticOriginId>>::new())];
    let mut seen = BTreeSet::new();
    while let Some((origin, bound)) = pending.pop() {
        if !seen.insert(origin) {
            continue;
        }
        let expr = plan.planned_occurrence_expr(origin)?;
        let child = |position| plan.semantic.child_origin(origin, position);
        match expr {
            RuntimeExpr::CheckedBracketFinalizer { .. }
            | RuntimeExpr::CheckedJoinSite { .. }
            | RuntimeExpr::CheckedSubcontinuationFrame { .. }
            | RuntimeExpr::CheckedRecursiveInvocation { .. }
            | RuntimeExpr::CheckedComputationalIHSlots { .. }
            | RuntimeExpr::CheckedComputationalIHInvocation { .. } => {
                pending.push((child(0)?, bound));
            }
            RuntimeExpr::Let { .. } => {
                let mut inside = bound;
                inside.push(Some(child(0)?));
                pending.push((child(1)?, inside));
            }
            RuntimeExpr::Var(index) => {
                let at = bound.len().checked_sub(1 + *index as usize);
                if let Some((at, value)) = at.and_then(|at| Some((at, bound[at]?))) {
                    pending.push((value, bound[..at].to_vec()));
                }
            }
            RuntimeExpr::If { .. } => {
                pending.push((child(1)?, bound.clone()));
                pending.push((child(2)?, bound));
            }
            RuntimeExpr::Match { cases, .. } => {
                for (ordinal, case) in cases.iter().enumerate() {
                    let mut inside = bound.clone();
                    inside.resize(bound.len() + case.binders, None);
                    pending.push((child(1 + ordinal)?, inside));
                }
            }
            RuntimeExpr::ComputationalMatch { cases, .. } => {
                for (ordinal, case) in cases.iter().enumerate() {
                    let binders = case.argument_binders + case.ih_binder_count();
                    let mut inside = bound.clone();
                    inside.resize(bound.len() + binders, None);
                    pending.push((child(1 + ordinal)?, inside));
                }
            }
            RuntimeExpr::Construct { args, .. } => {
                for ordinal in 0..args.len() {
                    pending.push((child(ordinal)?, bound.clone()));
                }
            }
            RuntimeExpr::Record { fields } => {
                for ordinal in 0..fields.len() {
                    pending.push((child(ordinal)?, bound.clone()));
                }
            }
            RuntimeExpr::LexicalClosure { captures, .. } => {
                if origin == closure {
                    return Ok(true);
                }
                // Capture words: a containment search over source occurrences,
                // which reads no constructed value's ABI.
                // The body is code, not a value field. Captures begin at child 1.
                for ordinal in 0..captures.len() {
                    pending.push((child(1 + ordinal)?, bound.clone()));
                }
            }
            RuntimeExpr::Value(_)
            | RuntimeExpr::PrimitiveCall { .. }
            | RuntimeExpr::Project { .. }
            | RuntimeExpr::Closure { .. }
            | RuntimeExpr::DeclarationRef { .. }
            | RuntimeExpr::ImportedDeclarationRef { .. }
            | RuntimeExpr::Call { .. }
            | RuntimeExpr::Effect { .. }
            | RuntimeExpr::Trap(_) => {}
        }
    }
    Ok(false)
}

/// Does this exact emitted owner return a value graph containing `closure`?
///
/// The candidate owner population is independently derived by
/// `inline_synthesized_seat_emission_owners`; this second predicate narrows it
/// from body containment to boundary-result containment.
fn boundary_closure_owner_returns_seat(
    plan: &StaticTransitionPlan<'_>,
    owner: ContinuationEmissionOwner,
    closure: StaticOriginId,
) -> Result<bool, CraneliftBackendError> {
    let mut body_roots = Vec::new();
    match owner {
        ContinuationEmissionOwner::Predeclared(function) => {
            body_roots.extend(
                plan.emittable_units()?
                    .into_iter()
                    .filter(|unit| unit.function() == function)
                    .map(|unit| unit.body_occurrence()),
            );
        }
        ContinuationEmissionOwner::Specialization(specialization) => {
            body_roots.extend(
                plan.continuation_units()?
                    .into_iter()
                    .filter(|unit| unit.id() == specialization)
                    .map(|unit| unit.worker_body_origin()),
            );
        }
        ContinuationEmissionOwner::Fusion(_) => {
            // The inline-owner derivation does not issue Fusion candidates.
            // Keep this explicit so widening that producer is a reviewed choice.
            return Ok(false);
        }
        // A closure-argument specialization's body is its own unit; the
        // replaced source owner's unit is never read for it.
        ContinuationEmissionOwner::ClosureArgument(specialization) => {
            let function = plan.closure_argument_function(specialization)?;
            body_roots.extend(
                plan.emittable_units()?
                    .into_iter()
                    .filter(|unit| unit.function() == function)
                    .map(|unit| unit.body_occurrence()),
            );
        }
    }
    for body in body_roots {
        for result in plan.source_result_origins_in_owner_subtree(body)? {
            if boundary_result_value_contains_closure(plan, result, closure)? {
                return Ok(true);
            }
        }
    }
    Ok(false)
}

pub(in crate::cranelift_backend::planning::static_transition) fn validate_aggregate_producers_are_unique(
    records: &[PlannedAggregateOwnership],
) -> Result<(), CraneliftBackendError> {
    let mut seen = BTreeSet::new();
    for record in records {
        if !seen.insert(record.producer.clone()) {
            return Err(planner_error(
                "two aggregate ownership records name the same producer, so an occurrence \
                 identity is not unique",
            ));
        }
    }
    Ok(())
}
/// A persistent cell may not hold a cell that the table puts in the arena of
/// the invocation. The other checks compare a record with its own children's
/// owners; this one asks the table about the cells a child can evaluate to.
///
/// A child that may live only as long as the activation is left to the owners:
/// where they exclude the arena, its representation is why, not its lifetime.
fn validate_persistent_cells_hold_no_arena_cell(
    plan: &StaticTransitionPlan<'_>,
    records: &[PlannedAggregateOwnership],
) -> Result<(), CraneliftBackendError> {
    let planned = records
        .iter()
        .filter_map(|record| match record.producer {
            AggregateOccurrenceProducer::Source(origin) => Some((origin, record.allocation)),
            AggregateOccurrenceProducer::SynthesizedUse { .. } => None,
        })
        .collect::<BTreeMap<_, _>>();
    let lifetime_of = |cell| match planned.get(&cell) {
        Some(PlannedAggregateAllocation::PersistentGround) => {
            Ok(PlannedReferentLifetime::Persistent)
        }
        Some(PlannedAggregateAllocation::InvocationAggregate) => {
            Ok(PlannedReferentLifetime::ActivationOwned)
        }
        None => Err(planner_error("a written cell has no ownership record")),
    };
    for (parent, _) in planned
        .iter()
        .filter(|(_, allocation)| **allocation == PlannedAggregateAllocation::PersistentGround)
    {
        for child in &occurrence_authority(plan, *parent)?.children {
            if child.lifetime == PlannedReferentLifetime::Persistent
                && lifetime_by_cells(plan, child.origin, &[], &lifetime_of)?
                    != PlannedReferentLifetime::Persistent
            {
                return Err(planner_error(format!(
                    "the persistent cell {parent:?} holds in field {} a cell planned in the \
                     arena of the invocation: {:?}",
                    child.position, child.origin,
                )));
            }
        }
    }
    Ok(())
}
pub(in crate::cranelift_backend::planning::static_transition) fn validate_aggregate_ownership_plan(
    plan: &StaticTransitionPlan<'_>,
    records: &[PlannedAggregateOwnership],
) -> Result<(), CraneliftBackendError> {
    if records != build_aggregate_ownership_plan(plan)? {
        return Err(planner_error(
            "aggregate ownership is not the exact closed lifetime-meet derivation",
        ));
    }
    validate_aggregate_producers_are_unique(records)?;
    // ⛔ A second, independent check on the same records, because the
    // re-derivation above only proves the builder agrees with itself. This one
    // states the PROPERTY: the persistent lane is issued only where no child
    // has an invocation-owned alternative.
    // The identity is only opaque to its consumers if it is exact here: a
    // record whose id is not its own index would resolve to a *different*
    // record's lane, which is the one failure this domain has to be incapable
    // of. Stated as its own law rather than left to the rebuild comparison
    // above, which would agree with a builder that numbered every record zero.
    for (index, record) in records.iter().enumerate() {
        if record.id.0 as usize != index {
            return Err(planner_error(
                "aggregate occurrence identities are not the dense index of their own population",
            ));
        }
    }
    for record in records {
        let escapes = record
            .children
            .iter()
            .any(|child| child.owners.contains(&BoundaryReferentOwner::InvocationArena));
        let expected = if escapes {
            PlannedAggregateAllocation::InvocationAggregate
        } else {
            PlannedAggregateAllocation::PersistentGround
        };
        if record.allocation != expected {
            return Err(planner_error(
                "aggregate allocation lane disagrees with its own children's owner sets",
            ));
        }
    }
    validate_persistent_cells_hold_no_arena_cell(plan, records)
}
pub(in crate::cranelift_backend::planning::static_transition) fn lifetime_referent_affinity(
    lifetime: PlannedReferentLifetime,
) -> Vec<BoundaryReferentOwner> {
    match lifetime {
        PlannedReferentLifetime::Persistent => vec![
            BoundaryReferentOwner::NoReferent,
            BoundaryReferentOwner::PersistentStore,
        ],
        PlannedReferentLifetime::ActivationOwned => vec![
            BoundaryReferentOwner::NoReferent,
            BoundaryReferentOwner::PersistentStore,
            BoundaryReferentOwner::InvocationArena,
        ],
    }
}

impl<'src> StaticTransitionPlan<'src> {
    /// **`D7` — the ruled allocation lane for one aggregate producer.**
    ///
    /// ⛔ **Absence is a loud failure, never a default.** An aggregate the
    /// planner never issued a record for is one whose lifetime meet was never
    /// taken, and answering `PersistentGround` for it would reinstate exactly
    /// the unproven persistent lane this record exists to replace — silently,
    /// and only for the occurrences the population happened to miss.
    ///
    /// ⚠ The `shape` argument is a cross-check, not a lookup key. The caller
    /// knows which aggregate it is emitting; if that disagrees with the record
    /// at this origin, one of the two is reading the wrong occurrence and the
    /// lane is meaningless either way.
    pub(in crate::cranelift_backend::planning::static_transition) fn aggregate_allocation(
        &self,
        origin: StaticOriginId,
        shape: PlannedAggregateShape,
    ) -> Result<PlannedAggregateAllocation, CraneliftBackendError> {
        let record = self
            .aggregate_ownership
            .iter()
            .find(|record| record.producer == AggregateOccurrenceProducer::Source(origin))
            .ok_or_else(|| planner_error(format!(
                "aggregate producer {origin:?} ({shape:?}) has no planned ownership record"
            )))?;
        if record.shape != shape {
            return Err(planner_error(
                "aggregate producer disagrees with its planned ownership shape",
            ));
        }
        Ok(record.allocation)
    }
    /// The occurrence identity of one **source** aggregate producer.
    ///
    /// This is the only way lowering obtains an identity for a source
    /// `Construct`/`Record`, and it is asked at the producer occurrence — where
    /// the answer is well defined — not at the emission site, where it is not.
    ///
    /// Absence is a loud failure for the same reason the lane's absence is: an
    /// occurrence the planner never interned is one whose meet was never taken.
    /// CAPACITY step 7, item 3(a): the lowering read of a Source record. The
    /// record's raw owner is provenance; it is compared with the body raw
    /// owner of the Function being lowered. Synthesized records are keyed on
    /// their emission owner ([`Self::synthesized_aggregate_occurrence`]).
    pub(in crate::cranelift_backend) fn source_aggregate_occurrence_in_body(
        &self,
        body_raw_owner: super::owner_roles::SourceBodyOwner,
        origin: StaticOriginId,
        shape: PlannedAggregateShape,
    ) -> Result<AggregateOccurrenceId, CraneliftBackendError> {
        let id = self.source_aggregate_occurrence(origin, shape)?;
        let record = self.aggregate_ownership.get(id.0 as usize).ok_or_else(|| {
            planner_error("aggregate occurrence identity is outside this plan's population")
        })?;
        Self::check_raw_owner_record("aggregate_ownership", origin, record.owner, body_raw_owner)?;
        Ok(id)
    }

    /// CAPACITY step 7f (B), value plane: the occurrence identity of a source
    /// aggregate read where lowering holds a VALUE, not an occurrence. No
    /// owner check, by design: a Source record's owner is
    /// `semantic.function_owner(producer)`, the same function of the same
    /// origin as `source_body_owner`, so any stamp derived for that origin
    /// can only equal it. The one non-tautological comparand was the ambient
    /// body owner, which B removed. A held value's authority is the producer
    /// occurrence it carries.
    pub(in crate::cranelift_backend) fn source_aggregate_occurrence_of_value(
        &self,
        origin: StaticOriginId,
        shape: PlannedAggregateShape,
    ) -> Result<AggregateOccurrenceId, CraneliftBackendError> {
        self.source_aggregate_occurrence(origin, shape)
    }

    pub(in crate::cranelift_backend::planning) fn source_aggregate_occurrence(
        &self,
        origin: StaticOriginId,
        shape: PlannedAggregateShape,
    ) -> Result<AggregateOccurrenceId, CraneliftBackendError> {
        let record = self
            .aggregate_ownership
            .iter()
            .find(|record| record.producer == AggregateOccurrenceProducer::Source(origin))
            .ok_or_else(|| planner_error(format!(
                "aggregate producer {origin:?} ({shape:?}) has no planned ownership record"
            )))?;
        if record.shape != shape {
            return Err(planner_error(
                "aggregate producer disagrees with its planned ownership shape",
            ));
        }
        Ok(record.id)
    }
    /// The occurrence identity of one **compiler-synthesized** aggregate use.
    ///
    /// ⛔ The key is `owner + seat + path + full role`, never the role alone. A
    /// synthesized aggregate has no occurrence in the program to be keyed by,
    /// and a role repeats within one seat's tree — `ResourceKind` three times —
    /// so the path is what separates the uses.
    ///
    /// Every allocation-reachable use has a record, site-bound ones included.
    /// Absence here is a loud failure, not the ordinary answer for a role whose
    /// children come from the emission site.
    pub(in crate::cranelift_backend) fn synthesized_aggregate_occurrence(
        &self,
        owner: ContinuationEmissionOwner,
        seat: StaticOriginId,
        path: &SynthesizedAggregatePath,
        role: SynthesizedConstructorRole,
    ) -> Result<AggregateOccurrenceId, CraneliftBackendError> {
        self.synthesized_aggregate_record(
            owner,
            seat,
            path,
            SynthesizedAggregateRole::Constructor(role),
        )
        .map(|record| record.id)
    }
    /// The occurrence of the empty environment record nested in one exact
    /// source-constructor field that the closed result analysis routes to a
    /// generated-unit call input.
    ///
    /// Absence is ordinary for every other closure-valued field. The full key
    /// remains owner + producer seat + structural field path + compiler role;
    /// no lowering-order ordinal is accepted by this interface.
    pub(in crate::cranelift_backend) fn unit_boundary_environment_occurrence(
        &self,
        owner: ContinuationEmissionOwner,
        seat: StaticOriginId,
        position: u32,
    ) -> Option<AggregateOccurrenceId> {
        let path = SynthesizedAggregatePath::root(
            SynthesizedAggregateRoot::UnitBoundaryEnvironment,
        )
        .field(position);
        self.aggregate_ownership
            .with_producer(&AggregateOccurrenceProducer::SynthesizedUse {
                owner,
                seat,
                path,
                role: SynthesizedAggregateRole::UnitBoundaryEnvironment,
            })
            .next()
            .map(|record| record.id)
    }
    /// Entry 17: the planned `ITree::Ret` record for one K context
    /// unit-answer Call occurrence under its emission owner.
    pub(in crate::cranelift_backend) fn k_context_unit_answer_ret_occurrence(
        &self,
        owner: ContinuationEmissionOwner,
        seat: StaticOriginId,
    ) -> Result<AggregateOccurrenceId, CraneliftBackendError> {
        self.synthesized_aggregate_record(
            owner,
            seat,
            &SynthesizedAggregatePath::root(SynthesizedAggregateRoot::KContextUnitAnswerRet),
            SynthesizedAggregateRole::KContextUnitAnswerRet,
        )
        .map(|record| record.id)
    }
    /// The record of one synthesized use, found by the full four-part key.
    ///
    /// ⛔ The path is part of the LOOKUP, not a field checked afterwards. A
    /// lookup that matched on owner/seat/role and then verified the path would
    /// find the first of three `ResourceKind` uses and reject the other two;
    /// matching on all four finds each one's own record.
    pub(in crate::cranelift_backend::planning::static_transition) fn synthesized_aggregate_record(
        &self,
        owner: ContinuationEmissionOwner,
        seat: StaticOriginId,
        path: &SynthesizedAggregatePath,
        role: SynthesizedAggregateRole,
    ) -> Result<&PlannedAggregateOwnership, CraneliftBackendError> {
        self.aggregate_ownership
            .with_producer(&AggregateOccurrenceProducer::SynthesizedUse {
                owner,
                seat,
                path: path.clone(),
                role,
            })
            .next()
            .ok_or_else(|| {
                planner_error(format!(
                    "synthesized aggregate use has no planned ownership record for owner \
                     {owner:?}, seat {seat:?}, path {path:?}, and role {role:?}"
                ))
            })
    }
    /// The declared child model of one modelled synthesized role.
    ///
    /// The recipe and the lowering code that builds these aggregates are two
    /// statements of one shape. Handing the emitter the model -- rather than
    /// only its length -- is what lets it check that each operand it actually
    /// holds is the KIND the recipe assumed when it took the meet.
    ///
    /// Arity alone is not sufficient and was not claimed to be: a recipe that
    /// says `Immediate` where the emitter passes a referent-bearing child has
    /// the right count and the wrong lane, and the aggregate is allocated
    /// persistent over an operand that can be arena-owned.
    /// The tree node one path names at one effect seat, whether or not it is
    /// allocation-reachable.
    ///
    /// ⭐ This is what lets a **dynamic alternative** be reconciled against the
    /// tree. An alternative HAS its own path-keyed ownership record and takes
    /// its allocation lane from it, exactly as a fixed constructor does; what
    /// it does not have is a parent's declared child model to be reached
    /// through, because a dynamic set's members are not ordered fields of a
    /// constructor. So its ordered fields are read from the tree here, and an
    /// emitter that put `ResourceTraceIdentity` at `ResourceReleaseFailed`
    /// field 2 instead of field 1 would otherwise pass unchallenged while
    /// carrying the wrong occurrence.
    ///
    /// A path that names no node, or names one that is not a fixed
    /// constructor, is a loud failure: the emitter and the tree disagree about
    /// the shape of the thing being built.
    pub(in crate::cranelift_backend) fn synthesized_tree_node(
        &self,
        seat: StaticOriginId,
        path: &SynthesizedAggregatePath,
    ) -> Result<(SynthesizedConstructorRole, &'static [SynthesizedAggregateNode]),
        CraneliftBackendError>
    {
        let operation = self.host_effect_operation(seat)?;
        let roles = self.semantic.synthesized_io_error_roles();
        let root = host_effect_recipe_tree(operation).node(path.root);
        match Self::synthesized_tree_walk(root, path)? {
            SynthesizedTreeResolution::Node(SynthesizedAggregateNode::Fixed {
                role,
                children,
            }) => Ok((SynthesizedConstructorRole::Fixed(role), children)),
            SynthesizedTreeResolution::IoErrorAlternative(position) => {
                let role = roles.get(position as usize).copied().ok_or_else(|| {
                    planner_error(
                        "synthesized aggregate path names an IOError alternative the closed \
                         inventory does not have",
                    )
                })?;
                Ok((
                    SynthesizedConstructorRole::IoError(role),
                    io_error_alternative_children(position as usize, roles.len()),
                ))
            }
            SynthesizedTreeResolution::Node(
                SynthesizedAggregateNode::Dynamic(_)
                | SynthesizedAggregateNode::Scalar { .. }
                | SynthesizedAggregateNode::SiteOperand(_)
                | SynthesizedAggregateNode::HostResponseReferent { .. }
                | SynthesizedAggregateNode::ReplyMintedResource
                | SynthesizedAggregateNode::ReplyMintedCapability
                | SynthesizedAggregateNode::RepeatedAggregateLink { .. }
                | SynthesizedAggregateNode::WorkerCaptureOperand(_)
                | SynthesizedAggregateNode::CheckedIhEntryInput { .. }
                | SynthesizedAggregateNode::Absent,
            ) => Err(planner_error(
                "synthesized aggregate path does not name a constructor node",
            )),
        }
    }
    /// Walk one path from an operation's tree root to the node it names.
    ///
    /// Split out from [`Self::synthesized_tree_node`] because two callers need
    /// different things at the end of the same walk: one wants the constructor
    /// at the path, the other wants the alternative POPULATION at it. Sharing
    /// the walk is what keeps the step-kind law stated once.
    fn synthesized_tree_walk(
        mut node: SynthesizedAggregateNode,
        path: &SynthesizedAggregatePath,
    ) -> Result<SynthesizedTreeResolution, CraneliftBackendError> {
        for (depth, step) in path.steps.iter().enumerate() {
            // The `IOError` set's alternatives are minted by the planner, so
            // they are resolved from the inventory rather than from a static
            // child list. This is a terminal step: an `IOError` alternative is
            // nullary or carries one scalar, and neither is a node a further
            // step can enter.
            if let SynthesizedAggregateNode::Dynamic(SynthesizedDynamicSet::IoErrors) = node {
                let SynthesizedAggregateStep::Alternative(position) = step else {
                    return Err(planner_error(
                        "synthesized aggregate path takes a field step into the IOError set",
                    ));
                };
                if depth + 1 != path.steps.len() {
                    return Err(planner_error(
                        "synthesized aggregate path continues past an IOError alternative, \
                         which has no constructor-valued child",
                    ));
                }
                return Ok(SynthesizedTreeResolution::IoErrorAlternative(*position));
            }
            node = match (node, step) {
                (
                    SynthesizedAggregateNode::Fixed { children, .. },
                    SynthesizedAggregateStep::Field(position),
                ) => *children.get(*position as usize).ok_or_else(|| {
                    planner_error("synthesized aggregate path names a field the tree does not have")
                })?,
                (
                    SynthesizedAggregateNode::Dynamic(SynthesizedDynamicSet::Alternatives(
                        alternatives,
                    )),
                    SynthesizedAggregateStep::Alternative(position),
                ) => *alternatives.get(*position as usize).ok_or_else(|| {
                    planner_error(
                        "synthesized aggregate path names an alternative the tree does not have",
                    )
                })?,
                // A field step into a dynamic set, an alternative step into a
                // fixed constructor, or any step into a leaf is not a path this
                // tree has. Every node kind is named so a new kind cannot enter
                // through this refusal wildcard without being classified.
                (
                    SynthesizedAggregateNode::Fixed { .. },
                    SynthesizedAggregateStep::Alternative(_),
                )
                | (
                    SynthesizedAggregateNode::Dynamic(
                        SynthesizedDynamicSet::Alternatives(_),
                    ),
                    SynthesizedAggregateStep::Field(_),
                )
                | (
                    SynthesizedAggregateNode::Dynamic(
                        SynthesizedDynamicSet::IoErrors,
                    ),
                    _,
                )
                | (SynthesizedAggregateNode::Scalar { .. }, _)
                | (SynthesizedAggregateNode::SiteOperand(_), _)
                | (SynthesizedAggregateNode::HostResponseReferent { .. }, _)
                | (SynthesizedAggregateNode::ReplyMintedResource, _)
                | (SynthesizedAggregateNode::ReplyMintedCapability, _)
                | (SynthesizedAggregateNode::RepeatedAggregateLink { .. }, _)
                | (SynthesizedAggregateNode::WorkerCaptureOperand(_), _)
                | (SynthesizedAggregateNode::CheckedIhEntryInput { .. }, _)
                | (SynthesizedAggregateNode::Absent, _) => {
                    return Err(planner_error(
                        "synthesized aggregate path takes a step the node it is at cannot take",
                    ));
                }
            };
        }
        Ok(SynthesizedTreeResolution::Node(node))
    }
    /// **A DIFFERENT live effect seat running the SAME host operation.**
    ///
    /// ⭐ Same operation means the same synthesized recipe tree, so the sibling
    /// shares this seat's roles, paths and shapes exactly. That is what makes
    /// an A/B out of it: the only coordinate that differs between the two is
    /// which occurrence in the program is being lowered, and every other input
    /// to the record lookup is identical by construction.
    ///
    /// ⛔ Never an invalid or non-`Effect` origin. A refusal driven by one of
    /// those would be a refusal about seat VALIDITY, which is a different and
    /// much weaker claim than the one the discriminator makes.
    #[cfg(test)]
    pub(in crate::cranelift_backend) fn sibling_effect_seat(
        &self,
        seat: StaticOriginId,
    ) -> Option<StaticOriginId> {
        let operation = match self.source_occurrence(seat) {
            Ok(RuntimeExpr::Effect { operation, .. }) => operation.clone(),
            _ => return None,
        };
        let mut stack = vec![self.root_static_origin().ok()?];
        let mut seen = 0usize;
        while let Some(origin) = stack.pop() {
            seen += 1;
            if seen > 4096 {
                return None;
            }
            if origin != seat
                && matches!(
                    self.source_occurrence(origin),
                    Ok(RuntimeExpr::Effect { operation: other, .. }) if *other == operation
                )
            {
                return Some(origin);
            }
            let mut position = 0;
            while let Ok(child) = self.child_static_origin(origin, position) {
                stack.push(child);
                position += 1;
            }
        }
        None
    }
    /// **`RT-DECL-CLOSURE-PORT` `D7` — a READ-ONLY projection of one planned
    /// aggregate ownership record, reached by its opaque occurrence identity.**
    ///
    /// ⭐ The key is the occurrence, never a coordinate. That is the whole
    /// point: a consumer that holds a template holds its producer's identity,
    /// and this turns that identity into the planner's own facts without the
    /// consumer knowing where the producer sat or being able to search for it.
    ///
    /// ⛔ Read-only, and deliberately not a `&PlannedAggregateOwnership`. The
    /// record is the planner's; handing out a reference to it would let a
    /// consumer pattern-match its way to facts this projection has not chosen
    /// to publish, and a later field would silently become emitter-visible.
    /// Resolve record identities only after the last ownership refresh. The
    /// disposition is thereafter immutable to both the producer and readers.
    /// Close every wrapped recursive slot over interning, then attach exactly
    /// the per-emitter writers recorded for its members. Plain slots retain
    /// their existing representation and never acquire a coercion edge.
    pub(in crate::cranelift_backend::planning::static_transition) fn build_recursive_carrier_slots(
        &self,
    ) -> Result<Vec<RecursiveCarrierSlot>, CraneliftBackendError> {
        let units = self.continuation_units()?;
        let view = CallView::of(self);
        let contexts = self.continuation_contexts()?;
        let mut slots: Vec<RecursiveCarrierSlot> = Vec::new();
        for unit in &units {
            let Some(disposition) = self.recursive_residual_for_specialization(unit.id())? else {
                continue;
            };
            if !disposition.wrapped() {
                continue;
            }
            let constructor = self.constructor_symbol_identity(unit.producer_construct_origin())?;
            let eliminator = unit.continuation_origin();
            let position = unit.recursive_position();
            let slot_index = if let Some(index) = slots.iter().position(|slot| slot.eliminator == eliminator
                && slot.constructor == constructor && slot.position == position) {
                index
            } else {
                let flow = self.recursive_residual_candidates(eliminator, constructor, position)?;
                if flow.is_empty() {
                    return Err(planner_error("a wrapped recursive slot has no closed flow"));
                }
                slots.push(RecursiveCarrierSlot {
                    eliminator, constructor, position, flow,
                    variants: Vec::new(), edges: Vec::new(),
                });
                slots.len() - 1
            };
            let slot = &mut slots[slot_index];
            let expected_label = if slot.flow.len() == 1 {
                None
            } else {
                Some(u32::try_from(slot.flow.iter().position(|id| *id == unit.id())
                    .ok_or_else(|| planner_error("wrapped member is outside its closed slot"))?)
                    .map_err(|_| planner_capacity_error("recursive carrier label exhausted"))?)
            };
            if disposition.label != expected_label
                || disposition.constructor != constructor
                || disposition.position != position
                || disposition.worker_captures as usize != unit.worker_capture_count()
            {
                return Err(planner_error("recursive carrier variant disagrees with its interned member"));
            }
            let record = disposition.record.ok_or_else(|| planner_error(
                "recursive carrier variant has no governed Record allocation",
            ))?;
            let context = contexts.iter().find(|context| context.id() == disposition.context)
                .ok_or_else(|| planner_error("recursive carrier variant has no issued context"))?;
            let captures = context.captures()?;
            if captures.len() != disposition.context_captures as usize {
                return Err(planner_error("recursive carrier context run has the wrong arity"));
            }
            let mut roles = vec![RecursiveCarrierRole::Child];
            if expected_label.is_some() { roles.push(RecursiveCarrierRole::Label); }
            for ordinal in 0..disposition.worker_captures {
                roles.push(RecursiveCarrierRole::WorkerCapture {
                    seat: unit.worker_closure_origin(), ordinal,
                });
            }
            for (ordinal, capture) in captures.iter().enumerate() {
                if capture.ordinal as usize != ordinal {
                    return Err(planner_error("recursive carrier context roles are not ordinal-complete"));
                }
                roles.push(RecursiveCarrierRole::ContinuationInput { ordinal: capture.ordinal });
            }
            if roles.len() != disposition.field_count()
                || slot.variants.iter().any(|variant| variant.specialization == unit.id())
            {
                return Err(planner_error("recursive carrier has an invalid or repeated member schema"));
            }
            slot.variants.push(RecursiveCarrierVariant {
                specialization: unit.id(), schema: RecursiveCarrierMemberSchema::Residual,
                label: expected_label, record, roles,
                child_arity: disposition.worker_captures,
            });
        }
        // Once any member wraps, the slot declares R for every member.
        // The unwrapped writer boxes its ordinary constructor Child under the
        // same flow ordinal; no transport point can issue this variant.
        for slot in &mut slots {
            for (index, specialization) in slot.flow.iter().copied().enumerate() {
                if slot.variants.iter().any(|variant| variant.specialization == specialization) {
                    continue;
                }
                let expected_label = u32::try_from(index)
                    .map_err(|_| planner_capacity_error("recursive carrier box label exhausted"))?;
                if slot.flow.len() < 2 {
                    return Err(planner_error("a boxed recursive carrier has no label"));
                }
                let stores = self.recursive_carrier_boxed_stores.iter().filter(|store|
                    store.specialization == specialization && store.constructor == slot.constructor
                        && store.position == slot.position).collect::<Vec<_>>();
                if stores.is_empty() {
                    return Err(planner_error("a boxed recursive carrier member has no construct store"));
                }
                let mut issued = None;
                for store in stores {
                    if store.label != expected_label {
                        return Err(planner_error("boxed recursive carrier label disagrees with its slot flow"));
                    }
                    let record = store.record.ok_or_else(|| planner_error(
                        "boxed recursive carrier has no governed Record allocation",
                    ))?;
                    let child = self.child_static_origin(store.parent, store.position as usize)?;
                    let environment = view.boundary_closure_crossing_environment(store.owner, child)?
                        .ok_or_else(|| planner_error("boxed recursive carrier Child has no governed lexical environment"))?;
                    let child_record = self.aggregate_record_view(environment.record())?;
                    if child_record.shape() != PlannedAggregateShape::Constructor {
                        return Err(planner_error("boxed recursive carrier Child is not Constructor-class"));
                    }
                    let child_arity = u32::try_from(child_record.declared_children()
                        .ok_or_else(|| planner_error("boxed recursive carrier Child has no declared arity"))?.len())
                        .map_err(|_| planner_capacity_error("boxed recursive carrier Child arity exhausted"))?;
                    if environment.capture_words().len() != child_arity as usize {
                        return Err(planner_error("boxed recursive carrier Child capture run changed since issuance"));
                    }
                    match issued {
                        None => issued = Some((record, child_arity)),
                        Some((prior_record, prior_arity)) if prior_record == record && prior_arity == child_arity => {}
                        Some(_) => return Err(planner_error("boxed recursive carrier stores disagree on record or Child arity")),
                    }
                    if slot.edges.iter().any(|edge| edge.specialization == specialization
                        && edge.kind == RecursiveCarrierStoreKind::ConstructEmission
                        && edge.origin == store.parent && edge.owner == store.owner) {
                        return Err(planner_error("recursive carrier duplicates an issued boxed writer edge"));
                    }
                    slot.edges.push(RecursiveCarrierEdge {
                        specialization, kind: RecursiveCarrierStoreKind::ConstructEmission,
                        origin: store.parent, owner: store.owner,
                        child: RecursiveCarrierChild::ConstructChild {
                            origin: child, record: environment.record(),
                        },
                    });
                }
                let (record, child_arity) = issued.expect("boxed stores were checked nonempty");
                slot.variants.push(RecursiveCarrierVariant {
                    specialization, schema: RecursiveCarrierMemberSchema::Boxed,
                    label: Some(expected_label), record,
                    roles: vec![RecursiveCarrierRole::Child, RecursiveCarrierRole::Label],
                    child_arity,
                });
            }
        }
        // The disposition issuer enumerated source Construct occurrences,
        // including checked-IH force sites which are not per-emitter
        // ConstructEmission points. Reconcile both source identity and the
        // child's independent minting record after ownership is installed.
        for disposition in self.recursive_residual_dispositions.iter().filter(|entry| entry.wrapped()) {
            let Some(slot) = slots.iter_mut().find(|slot|
                slot.flow.contains(&disposition.specialization)) else { continue; };
            let variant = slot.variant(disposition.specialization)?;
            if variant.schema != RecursiveCarrierMemberSchema::Residual
                || disposition.position != slot.position || disposition.constructor != slot.constructor {
                return Err(planner_error("recursive carrier writer has a foreign slot shape"));
            }
            self.source_aggregate_occurrence(disposition.parent, PlannedAggregateShape::Constructor)?;
            let origin = self.child_static_origin(disposition.parent, disposition.position as usize)?;
            let (kind, child) = match disposition.child {
                RecursiveResidualChildKind::LexicalClosure => {
                    let environment = view.boundary_closure_crossing_environment(
                        disposition.owner, origin,
                    )?.ok_or_else(|| planner_error(
                        "a construct carrier Child has no governed lexical environment",
                    ))?;
                    let record = self.aggregate_record_view(environment.record())?;
                    if record.shape() != PlannedAggregateShape::Constructor
                        || record.declared_children().map(|children| children.len())
                            != Some(variant.roles.iter().filter(|role|
                                matches!(role, RecursiveCarrierRole::WorkerCapture { .. })).count()) {
                        return Err(planner_error("a construct carrier Child has no declared capture schema"));
                    }
                    (RecursiveCarrierStoreKind::ConstructEmission,
                        RecursiveCarrierChild::ConstructChild { origin, record: environment.record() })
                }
                RecursiveResidualChildKind::CheckedIhForce { child, seat, .. } => {
                    if child != origin {
                        return Err(planner_error("checked-IH force Child has a foreign source"));
                    }
                    let unit = units.iter().find(|unit| unit.id() == disposition.specialization)
                        .ok_or_else(|| planner_error("checked-IH force Child has no specialization"))?;
                    if unit.worker_closure_origin() != seat {
                        return Err(planner_error("checked-IH force Child worker seat disagrees with its slot variant"));
                    }
                    if disposition.owner != ContinuationEmissionOwner::Specialization(disposition.specialization) {
                        return Err(planner_error("checked-IH force Child has a foreign owner"));
                    }
                    let record = self.checked_ih_captured_environment_record(disposition.owner, seat)?;
                    let declared = record.declared_children.as_deref()
                        .ok_or_else(|| planner_error("checked-IH force Child has no declared model"))?;
                    let capture_count = declared.iter().take_while(|node| {
                        matches!(node, SynthesizedAggregateNode::WorkerCaptureOperand(_))
                    }).count();
                    if record.shape != PlannedAggregateShape::Constructor
                        || record.children.len() != declared.len()
                        || capture_count != unit.worker_capture_count() {
                        return Err(planner_error("checked-IH force Child differs from its worker or record"));
                    }
                    let roles = variant.roles.iter().filter_map(|role| match role {
                        RecursiveCarrierRole::WorkerCapture { seat, ordinal } => Some((*seat, *ordinal)),
                        _ => None,
                    }).collect::<Vec<_>>();
                    if roles.len() != capture_count
                        || roles.iter().zip(record.children.iter().take(capture_count)).enumerate().any(|(index, ((role_seat, ordinal), child))| {
                            // Each word is read from the worker's own
                            // provenance: a retained word names its source
                            // occurrence, a run word its issued source.
                            let expected = unit.worker_captures().get(index);
                            let agrees = match expected.map(|capture| (capture.source(), capture.run_source())) {
                                Some((ContinuationWorkerCaptureSource::Lexical(source), _)) => {
                                    child.origin == Some(source)
                                }
                                Some((ContinuationWorkerCaptureSource::StaticArgumentRun { .. }, Some(run))) => {
                                    child.origin.is_none() && child.owners == run.referent_affinity
                                }
                                _ => false,
                            };
                            *role_seat != seat || *ordinal as usize != index
                                || child.position as usize != index
                                || !agrees
                        }) {
                        return Err(planner_error("checked-IH force Child capture roles disagree with its minting record"));
                    }
                    (RecursiveCarrierStoreKind::CheckedIhForce,
                        RecursiveCarrierChild::CheckedIhForceChild { origin, record: record.id })
                }
            };
            if slot.edges.iter().any(|edge| edge.specialization == disposition.specialization
                && edge.kind == kind && edge.origin == disposition.parent
                && edge.owner == disposition.owner) {
                return Err(planner_error("recursive carrier duplicates an issued writer edge"));
            }
            slot.edges.push(RecursiveCarrierEdge {
                specialization: disposition.specialization, kind,
                origin: disposition.parent, owner: disposition.owner, child,
            });
        }
        // Independently re-walk the source Construct population. Dispositions
        // and edges above are one derivation; a dropped IH-force classifier
        // must not remove the very site that proves its edge was required.
        // The selected case scope and checked binder, not a class or a
        // coincident constructor tag, determine which source stores belong.
        let binder_facts = super::continuations::build_checked_binder_provenance(self)?;
        for slot in &slots {
            for point in self.per_emitter_materializations.iter().filter(|point|
                point.kind == super::MaterializationKind::ConstructEmission
                    && point.recursive_position == slot.position
                    && slot.flow.contains(&point.specialization)
            ) {
                if self.constructor_symbol_identity(point.emission_origin)? != slot.constructor {
                    continue;
                }
                let count = slot.edges.iter().filter(|edge|
                    edge.specialization == point.specialization
                        && edge.owner == point.owner
                        && edge.origin == point.emission_origin
                        && edge.kind == RecursiveCarrierStoreKind::ConstructEmission
                ).count();
                if count != 1 {
                    return Err(planner_error(format!(
                        "recursive carrier source constructor ({:?}, {:?}, {}) has {count} issued slot-store edges",
                        point.owner, point.emission_origin, slot.position,
                    )));
                }
            }
            for unit in units.iter().filter(|unit| slot.flow.contains(&unit.id())) {
                let body = self.semantic.child_origin(
                    unit.continuation_origin(), 1 + unit.producer_alternative() as usize,
                )?;
                for occurrence in self.source_occurrences.iter().flatten() {
                    let RuntimeExpr::Construct { args, .. } = occurrence.expr else { continue; };
                    let parent = occurrence.static_origin;
                    if args.get(slot.position as usize).is_none()
                        || self.constructor_symbol_identity(parent)? != slot.constructor
                        || !super::occurrences::occurrence_subtree_contains(self, body, parent)? {
                        continue;
                    }
                    let child = self.child_static_origin(parent, slot.position as usize)?;
                    if !matches!(self.planned_occurrence_expr(child)?,
                        RuntimeExpr::CheckedComputationalIHInvocation { .. }) {
                        continue;
                    }
                    let callee = self.semantic.child_origin(
                        self.semantic.child_origin(child, 0)?, 0,
                    )?;
                    let Some(super::continuations::CheckedBinderProvenance::InductionHypothesis(binding)) =
                        binder_facts.get(&callee).map(|resolution| resolution.provenance)
                    else { continue; };
                    if binding.frame_origin() != slot.eliminator
                        || binding.recursive_position() != slot.position {
                        continue;
                    }
                    if slot.variant(unit.id())?.schema == RecursiveCarrierMemberSchema::Boxed {
                        return Err(planner_error("a boxed recursive carrier member has a checked-IH force store"));
                    }
                    let owner = ContinuationEmissionOwner::Specialization(unit.id());
                    let edges = slot.edges.iter().filter(|edge|
                        edge.specialization == unit.id()
                            && edge.owner == owner && edge.origin == parent
                            && edge.kind == RecursiveCarrierStoreKind::CheckedIhForce
                            && matches!(edge.child,
                                RecursiveCarrierChild::CheckedIhForceChild { origin, .. }
                                    if origin == child)
                    ).count();
                    if edges != 1 {
                        return Err(planner_error(format!(
                            "checked-IH child {child:?} at ({owner:?}, {parent:?}, {}) has {edges} issued slot-store edges",
                            slot.position,
                        )));
                    }
                    let records = self.aggregate_ownership.iter().filter(|record|
                        record.producer == AggregateOccurrenceProducer::Source(parent)
                            && record.shape == PlannedAggregateShape::Constructor
                    ).count();
                    if records != 1 {
                        return Err(planner_error(format!(
                            "checked-IH child {child:?} at {parent:?} has {records} Source Constructor ownership records",
                        )));
                    }
                }
            }
            if slot.variants.len() != slot.flow.len()
                || slot.variants.iter().any(|variant| !slot.edges.iter().any(|edge|
                    edge.specialization == variant.specialization
                        && edge.kind == RecursiveCarrierStoreKind::ConstructEmission)) {
                return Err(planner_error("recursive carrier slot has an unissued member or construct edge"));
            }
        }
        #[cfg(any(test, feature = "px8-ds-test-support"))]
        if let Some(path) = std::env::var_os("KEN_RT_CARRIER_CENSUS_LOG") {
            use std::io::Write;
            let mixed = slots.iter().filter(|slot|
                slot.variants.iter().any(|variant| variant.schema == RecursiveCarrierMemberSchema::Boxed)
                    && slot.variants.iter().any(|variant| variant.schema == RecursiveCarrierMemberSchema::Residual)
            ).count();
            let boxed_stores = slots.iter().map(|slot| slot.edges.iter().filter(|edge|
                edge.kind == RecursiveCarrierStoreKind::ConstructEmission
                    && slot.variant(edge.specialization).is_ok_and(|variant|
                        variant.schema == RecursiveCarrierMemberSchema::Boxed)
            ).count()).sum::<usize>();
            let boxed_force = slots.iter().map(|slot| slot.edges.iter().filter(|edge|
                edge.kind == RecursiveCarrierStoreKind::CheckedIhForce
                    && slot.variant(edge.specialization).is_ok_and(|variant|
                        variant.schema == RecursiveCarrierMemberSchema::Boxed)
            ).count()).sum::<usize>();
            writeln!(
                std::fs::OpenOptions::new().create(true).append(true).open(path)
                    .expect("carrier census log is writable"),
                "{} slots={} mixed={} boxed_stores={} boxed_force={}",
                std::thread::current().name().unwrap_or("unnamed"), slots.len(), mixed,
                boxed_stores, boxed_force,
            ).expect("carrier census row is written");
        }
        self.refuse_stored_step_at_wrapped_slot(&slots)?;
        Ok(slots)
    }

    /// The fold of a wrapped slot reads the rest of every step in the wrapped
    /// form. A step without a continuation unit is stored in the plain form: a
    /// performed one has a Deferred row, a stored one is in `plain_stored_steps`. So
    /// if the program has such a step, no source of the fold may be a value that
    /// is not followed to its construction: it could be that step. A fold in the
    /// flow rebuilds the steps of its own scrutinee, so that is a source too.
    fn refuse_stored_step_at_wrapped_slot(
        &self,
        slots: &[RecursiveCarrierSlot],
    ) -> Result<(), CraneliftBackendError> {
        if self.plain_stored_steps.is_empty()
            && !self.static_response_deferred.iter().any(|row| {
                row.sub_case() == DeferredResponseSubCase::NoContinuationUnit
            })
        {
            return Ok(());
        }
        let units = self.continuation_units()?;
        for slot in slots {
            let mut roots = vec![forward_match_scrutinee(self, slot.eliminator)?];
            roots.extend(units.iter()
                .filter(|unit| unit.continuation_origin() == slot.eliminator)
                .map(|unit| unit.producer_result_origin()));
            let mut seen = BTreeSet::new();
            while let Some(root) = roots.pop() {
                for origin in continuation_result_origins(self, root)? {
                    if !seen.insert(origin) {
                        continue;
                    }
                    match self.planned_occurrence_expr(origin)? {
                        RuntimeExpr::ComputationalMatch { cases, .. }
                            if cases.iter().any(|case|
                                case.constructor == self.process_symbols.itree_vis) =>
                        {
                            roots.push(forward_match_scrutinee(self, origin)?);
                        }
                        // The walk went on into the results of these.
                        RuntimeExpr::CheckedBracketFinalizer { .. }
                        | RuntimeExpr::CheckedJoinSite { .. }
                        | RuntimeExpr::CheckedSubcontinuationFrame { .. }
                        | RuntimeExpr::CheckedRecursiveInvocation { .. }
                        | RuntimeExpr::CheckedComputationalIHSlots { .. }
                        | RuntimeExpr::CheckedComputationalIHInvocation { .. }
                        | RuntimeExpr::Let { .. }
                        | RuntimeExpr::If { .. }
                        | RuntimeExpr::Match { .. }
                        | RuntimeExpr::ComputationalMatch { .. } => {}
                        // A function that returns a computation as data is
                        // refused before this (`refuse_host_call_as_data`).
                        RuntimeExpr::Construct { .. }
                        | RuntimeExpr::Call { .. }
                        | RuntimeExpr::Trap(_) => {}
                        RuntimeExpr::Var(_)
                        | RuntimeExpr::Project { .. }
                        | RuntimeExpr::Value(_)
                        | RuntimeExpr::PrimitiveCall { .. }
                        | RuntimeExpr::Record { .. }
                        | RuntimeExpr::Closure { .. }
                        | RuntimeExpr::LexicalClosure { .. }
                        | RuntimeExpr::DeclarationRef { .. }
                        | RuntimeExpr::ImportedDeclarationRef { .. }
                        | RuntimeExpr::Effect { .. } => {
                            return Err(unsupported(
                                LoweringCause::Fragment,
                                "HostIO computation",
                                "a step taken out of a data value is performed before code that \
                                 needs local values; native code cannot continue such a step. \
                                 Choose between the computations directly instead of storing them",
                            ));
                        }
                    }
                }
            }
        }
        Ok(())
    }

    /// Static-plane IH-force members for the oriented post-plan installation.
    /// The template is deliberately not consulted while issuing this source
    /// site: the oriented plane is not yet present then.
    pub(in crate::cranelift_backend) fn recursive_ih_force_slot_members(
        &self,
    ) -> impl Iterator<Item = (StaticOriginId, StaticOriginId, u64)> + '_ {
        self.recursive_residual_dispositions.iter().filter_map(|entry| match entry.child {
            RecursiveResidualChildKind::CheckedIhForce { child, seat, call_template_id }
                if entry.wrapped() => Some((child, seat, call_template_id)),
            _ => None,
        })
    }

    pub(in crate::cranelift_backend) fn recursive_ih_force_site_seat(
        &self,
        owner: ContinuationEmissionOwner,
        child: StaticOriginId,
    ) -> Option<StaticOriginId> {
        self.recursive_residual_dispositions.iter().find_map(|entry| {
            if entry.owner != owner { return None; }
            match entry.child {
                RecursiveResidualChildKind::CheckedIhForce { child: site, seat, .. }
                    if site == child => Some(seat),
                _ => None,
            }
        })
    }

    /// An independently derived obligation for a source-identity constructor
    /// store. Synthesized/positional-environment allocations have no source
    /// Construct identity and cannot enter this predicate. A transport answer
    /// is a substitution for construction, not a destination field store.
    pub(in crate::cranelift_backend) fn slot_store_obligation(
        &self,
        owner: Option<ContinuationEmissionOwner>,
        occurrence: AggregateOccurrenceId,
        constructor: super::ConstructorIdentity,
        position: u32,
    ) -> Result<Option<RecursiveCarrierStore<'_>>, CraneliftBackendError> {
        let record = self.aggregate_record_view(occurrence)?;
        if record.shape() != PlannedAggregateShape::Constructor {
            return Err(planner_error("a constructor slot store has a non-constructor record"));
        }
        let Some(origin) = record.producer_origin() else { return Ok(None); };
        if self.source_aggregate_occurrence(origin, PlannedAggregateShape::Constructor)? != occurrence
            || self.constructor_symbol_identity(origin)? != constructor {
            return Err(planner_error("a source constructor slot store changed its planned identity"));
        }
        // A rest that is not built is no child, so there is nothing to store in its slot.
        if self.field_is_unbuilt(origin, position as usize) {
            return Ok(None);
        }
        let Some(owner) = owner else { return Ok(None); };
        let units = self.continuation_units()?;
        let mut expected = None;
        for slot in &self.recursive_carrier_slots {
            if slot.constructor != constructor || slot.position != position { continue; }
            // The materialization's specialization, not its enclosing
            // emission owner's specialization, owns the R/K decision. A
            // source constructor can be emitted inside another unit's body.
            let mut member = None;
            let mut saw_construct_point = false;
            for point in self.per_emitter_materializations.iter().filter(|point|
                point.owner == owner && point.emission_origin == origin
                    && point.recursive_position == position
                    && point.kind == super::MaterializationKind::ConstructEmission
                    && slot.flow.contains(&point.specialization)
            ) {
                saw_construct_point = true;
                if member.replace(point.specialization).is_some() {
                    return Err(planner_error("one source constructor field matches two recursive carrier members"));
                }
            }
            // Checked-IH force is a source child, not a ConstructEmission
            // materialization point. Its selected unit supplies the same
            // per-specialization decision and its child establishes the site.
            if !saw_construct_point {
                if let ContinuationEmissionOwner::Specialization(id) = owner {
                    if let Some(unit) = units.iter().find(|unit| unit.id() == id)
                        .filter(|unit| slot.flow.contains(&id)
                            && unit.continuation_origin() == slot.eliminator)
                    {
                        let body = self.semantic.child_origin(unit.continuation_origin(),
                            1 + unit.producer_alternative() as usize)?;
                        let child = self.child_static_origin(origin, position as usize)?;
                        if matches!(self.planned_occurrence_expr(child)?,
                            RuntimeExpr::CheckedComputationalIHInvocation { .. })
                            && super::occurrences::occurrence_subtree_contains(self, body, origin)?
                        {
                            if slot.variant(id)?.schema == RecursiveCarrierMemberSchema::Boxed {
                                return Err(planner_error("a boxed recursive carrier member has a checked-IH force store"));
                            }
                            member = Some(id);
                        }
                    }
                }
            }
            if let Some(id) = member {
                if expected.replace((slot, id)).is_some() {
                    return Err(planner_error("one source constructor field matches two recursive slots"));
                }
            }
        }
        let Some((slot, specialization)) = expected else { return Ok(None); };
        let variant = slot.variant(specialization)?;
        let store = match variant.schema {
            RecursiveCarrierMemberSchema::Residual => {
                let disposition = self.recursive_residual_for_store(owner, origin, position)
                    .filter(|entry| entry.wrapped() && entry.specialization == specialization)
                    .ok_or_else(|| planner_error(format!(
                        "source constructor slot store ({owner:?}, {origin:?}, {position}) has no issued residual",
                    )))?;
                let kind = match disposition.child {
                    RecursiveResidualChildKind::LexicalClosure => RecursiveCarrierStoreKind::ConstructEmission,
                    RecursiveResidualChildKind::CheckedIhForce { .. } => RecursiveCarrierStoreKind::CheckedIhForce,
                };
                slot.edge(specialization, kind, origin, owner)?;
                if disposition.constructor != constructor || disposition.position != position
                    || disposition.record.is_none() {
                    return Err(planner_error("source constructor slot store changed its issued disposition"));
                }
                RecursiveCarrierStore::Residual(disposition)
            }
            RecursiveCarrierMemberSchema::Boxed => {
                let mut matching = self.recursive_carrier_boxed_stores.iter().filter(|store|
                    store.owner == owner && store.parent == origin && store.position == position
                        && store.constructor == constructor && store.specialization == specialization);
                let boxed = matching.next().ok_or_else(|| planner_error(
                    "source constructor slot store has no issued boxed store",
                ))?;
                if matching.next().is_some() || boxed.record != Some(variant.record)
                    || variant.label != Some(boxed.label) {
                    return Err(planner_error("source constructor slot store disagrees with its boxed variant"));
                }
                slot.edge(specialization, RecursiveCarrierStoreKind::ConstructEmission, origin, owner)?;
                RecursiveCarrierStore::Boxed(boxed)
            }
        };
        Ok(Some(store))
    }

    pub(in crate::cranelift_backend) fn recursive_carrier_slots(
        &self,
    ) -> &[RecursiveCarrierSlot] {
        &self.recursive_carrier_slots
    }

    pub(in crate::cranelift_backend) fn recursive_carrier_slot(
        &self, eliminator: StaticOriginId, constructor: super::ConstructorIdentity, position: u32,
    ) -> Result<Option<&RecursiveCarrierSlot>, CraneliftBackendError> {
        let mut matching = self.recursive_carrier_slots.iter().filter(|slot|
            slot.eliminator == eliminator && slot.constructor == constructor && slot.position == position);
        let slot = matching.next();
        if matching.next().is_some() {
            return Err(planner_error("one recursive carrier slot was issued twice"));
        }
        Ok(slot)
    }

    pub(in crate::cranelift_backend) fn recursive_carrier_for_specialization(
        &self, specialization: ContinuationSpecializationId,
    ) -> Result<Option<&RecursiveCarrierSlot>, CraneliftBackendError> {
        let mut matching = self.recursive_carrier_slots.iter().filter(|slot| slot.flow.contains(&specialization));
        let slot = matching.next();
        if matching.next().is_some() {
            return Err(planner_error("one specialization belongs to two recursive carrier slots"));
        }
        Ok(slot)
    }

    pub(in crate::cranelift_backend::planning::static_transition) fn install_recursive_residual_record_identities(
        &mut self,
    ) -> Result<(), CraneliftBackendError> {
        let mut issued = BTreeMap::new();
        for record in self.aggregate_ownership.iter() {
            if let AggregateOccurrenceProducer::SynthesizedUse {
                owner, seat, path, role: SynthesizedAggregateRole::RecursivePositionResidual,
            } = &record.producer {
                if record.shape != PlannedAggregateShape::Record {
                    return Err(planner_error("recursive residual record has a non-Record shape"));
                }
                if issued.insert((*owner, *seat, path.clone()), record.id).is_some() {
                    return Err(planner_error("duplicate recursive residual record identity"));
                }
            }
        }
        for entry in &mut self.recursive_residual_dispositions {
            if !entry.wrapped() { continue; }
            let path = SynthesizedAggregatePath::root(SynthesizedAggregateRoot::RecursivePositionResidual)
                .field(entry.position);
            entry.record = Some(*issued.get(&(entry.owner, entry.parent, path)).ok_or_else(|| {
                planner_error("wrapped recursive residual has no governed ownership record")
            })?);
        }
        for store in &mut self.recursive_carrier_boxed_stores {
            let path = SynthesizedAggregatePath::root(SynthesizedAggregateRoot::RecursivePositionResidual)
                .field(store.position);
            store.record = Some(*issued.get(&(store.owner, store.parent, path)).ok_or_else(|| {
                planner_error("boxed recursive carrier store has no governed ownership record")
            })?);
        }
        Ok(())
    }

    /// The closed gate population is minted by specialization interning,
    /// independently of whether a member has an issued residual disposition.
    /// Keeping unissued members here lets the gate refuse a mixed set rather
    /// than silently narrowing the domain to whichever members happen to wrap.
    pub(in crate::cranelift_backend) fn recursive_residual_candidates(
        &self,
        eliminator: StaticOriginId,
        constructor: super::ConstructorIdentity,
        position: u32,
    ) -> Result<Vec<ContinuationSpecializationId>, CraneliftBackendError> {
        let mut candidates = Vec::new();
        for unit in self.continuation_units()? {
            if unit.continuation_origin() == eliminator
                && unit.recursive_position() == position
                && self.constructor_symbol_identity(unit.producer_construct_origin())?
                    == constructor
            {
                candidates.push(unit.id());
            }
        }
        candidates.sort();
        if candidates.windows(2).any(|pair| pair[0] == pair[1]) {
            return Err(planner_error("one recursive-residual gate candidate was interned twice"));
        }
        Ok(candidates)
    }

    pub(in crate::cranelift_backend) fn recursive_residual_for_specialization(
        &self,
        specialization: ContinuationSpecializationId,
    ) -> Result<Option<&RecursiveResidualDisposition>, CraneliftBackendError> {
        let mut matching = self.recursive_residual_dispositions.iter().filter(|entry| {
            entry.specialization == specialization
                && entry.child == RecursiveResidualChildKind::LexicalClosure
        });
        let first = matching.next();
        if matching.next().is_some() {
            return Err(planner_error("one continuation specialization has two residual dispositions"));
        }
        Ok(first)
    }

    pub(in crate::cranelift_backend::planning) fn recursive_residual_for_store(
        &self,
        owner: ContinuationEmissionOwner,
        parent: StaticOriginId,
        position: u32,
    ) -> Option<&RecursiveResidualDisposition> {
        self.recursive_residual_dispositions.iter().find(|entry| {
            entry.owner == owner && entry.parent == parent && entry.position == position
        })
    }

    /// All stores of one bound generated context must agree on their schema.
    /// A reader holds that bound context, not the producing Construct's static
    /// origin: the word itself selects which of those constructions occurred.
    pub(in crate::cranelift_backend) fn recursive_residual_for_context(
        &self,
        context: super::ContinuationContextId,
        constructor: super::ConstructorIdentity,
        position: u32,
    ) -> Result<Option<&RecursiveResidualDisposition>, CraneliftBackendError> {
        let mut matching = self.recursive_residual_dispositions.iter().filter(|entry| {
            entry.context == context && entry.constructor == constructor && entry.position == position
                && entry.child == RecursiveResidualChildKind::LexicalClosure
        });
        let Some(first) = matching.next() else { return Ok(None) };
        if matching.any(|entry| entry.worker_captures != first.worker_captures
            || entry.context_captures != first.context_captures
            || entry.missing_context_ordinals != first.missing_context_ordinals
            || entry.wrapped() != first.wrapped()) {
            return Err(planner_error("a bound context has incompatible recursive residual schemas"));
        }
        Ok(Some(first))
    }

    pub(in crate::cranelift_backend) fn recursive_residual_for_bound_context(
        &self,
        context: super::ContinuationContextId,
    ) -> Result<Option<&RecursiveResidualDisposition>, CraneliftBackendError> {
        let mut matching = self.recursive_residual_dispositions.iter().filter(|entry|
            entry.context == context && entry.child == RecursiveResidualChildKind::LexicalClosure);
        let Some(first) = matching.next() else { return Ok(None) };
        if matching.any(|entry| entry.position != first.position
            || entry.worker_captures != first.worker_captures
            || entry.context_captures != first.context_captures
            || entry.missing_context_ordinals != first.missing_context_ordinals
            || entry.wrapped() != first.wrapped()) {
            return Err(planner_error("a bound context has incompatible recursive residual schemas"));
        }
        Ok(Some(first))
    }

    /// CAPACITY step 7, item 5: `recursive_residual_dispositions` is written
    /// per continuation context (owner, context, specialization), so it is
    /// multi-valued at a source key, and these two readers have no instance
    /// of their own to select by: the worker-body reader runs in the lexical
    /// body, the binder reader at an eliminator that may sit in another
    /// function. The view therefore admits only a key at which every
    /// instance's record agrees on `wrapped()`; an instance-dependent answer
    /// refuses rather than letting one instance read another's.
    fn recursive_residual_uniform_wrapped(
        &self,
        key: impl std::fmt::Debug,
        matches: impl Fn(&RecursiveResidualDisposition) -> bool,
    ) -> Result<bool, CraneliftBackendError> {
        let verdicts = self.recursive_residual_dispositions.iter()
            .filter(|entry| matches(entry))
            .map(|entry| (entry.wrapped(), entry.owner))
            .collect::<Vec<_>>();
        let wrapped = verdicts.iter().any(|(wrapped, _)| *wrapped);
        if wrapped && verdicts.iter().any(|(wrapped, _)| !*wrapped) {
            return Err(planner_error(format!(
                "CAPACITY item 5 stop: recursive_residual_dispositions at {key:?} differ per instance: {verdicts:?}"
            )));
        }
        Ok(wrapped)
    }

    pub(in crate::cranelift_backend) fn recursive_residual_for_worker_body(
        &self,
        worker_body: StaticOriginId,
    ) -> Result<bool, CraneliftBackendError> {
        self.recursive_residual_uniform_wrapped(("worker body", worker_body),
            |entry| entry.worker_body_origin == worker_body)
    }

    pub(in crate::cranelift_backend) fn recursive_residual_binder_affected(
        &self,
        constructor: super::ConstructorIdentity,
        position: usize,
    ) -> Result<bool, CraneliftBackendError> {
        self.recursive_residual_uniform_wrapped(("binder", &constructor, position),
            |entry| entry.constructor == constructor && entry.position as usize == position)
    }

    pub(in crate::cranelift_backend) fn aggregate_record_view(
        &self,
        id: AggregateOccurrenceId,
    ) -> Result<PlannedAggregateView<'_>, CraneliftBackendError> {
        let record = self.aggregate_ownership.get(id.0 as usize).ok_or_else(|| {
            planner_error("aggregate occurrence identity is outside this plan's population")
        })?;
        // ⚠ The identity indexes the arena, so the record found must AGREE
        // that it is the one asked for. A record whose own `id` differs would
        // mean the arena's order and its contents had diverged, which nothing
        // downstream could see.
        if record.id != id {
            return Err(planner_error(
                "planned aggregate record disagrees with the identity it was found by",
            ));
        }
        Ok(PlannedAggregateView { record })
    }
    /// The closed planner population `P`, for the whole-pass relation closeout.
    pub(in crate::cranelift_backend) fn aggregate_ownership_records(
        &self,
    ) -> &[PlannedAggregateOwnership] {
        &self.aggregate_ownership
    }
    /// **The planner's closed, ordered alternative population at one path.**
    ///
    /// ⭐ This exists so the emitter can be checked for **equality** rather than
    /// for prefix agreement. Iterating the emitter's own alternative vector and
    /// resolving each position proves only that the alternatives it *did* build
    /// are the right ones; a vector missing its last alternative — or empty —
    /// agrees with every prefix of the planned population and passes. A planner
    /// tree with two `ResourceKind` alternatives then accepts an emitter
    /// carrying only alternative 0, and the missing allocation is invisible
    /// everywhere.
    ///
    /// ⛔ **Not "invisible until a later closeout" — the earlier text said
    /// that, and it was wrong.** The whole-pass close states `image(R) ⊆ P`,
    /// not equality, because `P` authorizes rather than obliges and an unused
    /// record is lawful. So the ledger cannot distinguish a truncated emitter
    /// from a record this compilation simply had no body for, and the exact
    /// cardinality can never be deferred to it.
    ///
    /// ⛔ So the count comes from HERE and never from the emitter.
    ///
    /// The path must name a dynamic node; anything else is a shape
    /// disagreement rather than a population one and is refused as such.
    pub(in crate::cranelift_backend) fn synthesized_dynamic_alternatives(
        &self,
        seat: StaticOriginId,
        path: &SynthesizedAggregatePath,
    ) -> Result<Vec<SynthesizedConstructorRole>, CraneliftBackendError> {
        self.synthesized_alternative_population(seat, path)?
            .ok_or_else(|| {
                planner_error("synthesized aggregate path does not name a dynamic alternative set")
            })
    }
    /// **The alternative population at a path, with ABSENCE typed apart from
    /// FAILURE.**
    ///
    /// ⭐ `Ok(None)` means the path **lawfully resolved** to a node that is not
    /// a dynamic set — a constructor, a scalar, a site operand, or an absent
    /// arm. `Err` means the question could not be answered at all: the seat is
    /// not a recognized effect or primitive seat, the walk left the tree, an `IOError`
    /// position is outside the closed inventory, or the population is
    /// malformed.
    ///
    /// ⛔ **Those are not the same answer and a caller may not merge them.** A
    /// root reconciliation that wrote `.ok()` here turned every one of those
    /// failures into "the planner plans no set at this root", so a non-dynamic
    /// emitted root then matched the absent case and was accepted. That is a
    /// missing-authority default in a function whose whole contract is that
    /// neither direction may be defaulted — and no shape or truncation mutation
    /// can find it, because both of those keep the lookup working.
    fn synthesized_alternative_population(
        &self,
        seat: StaticOriginId,
        path: &SynthesizedAggregatePath,
    ) -> Result<Option<Vec<SynthesizedConstructorRole>>, CraneliftBackendError> {
        let occurrence = self.source_occurrences.get(seat.0 as usize)
            .and_then(Option::as_ref)
            .ok_or_else(|| planner_error("synthesized aggregate seat is not an occurrence"))?;
        let root = match occurrence.expr {
            RuntimeExpr::Effect { operation, .. } => host_effect_recipe_tree(*operation).node(path.root),
            expr if path.root == SynthesizedAggregateRoot::PrimitiveResult => {
                primitive_result_recipe(expr).ok_or_else(|| {
                    planner_error("synthesized aggregate seat has no primitive result recipe")
                })?
            }
            _ => return Err(planner_error("synthesized aggregate seat is not a host effect")),
        };
        match Self::synthesized_tree_walk(root, path)? {
            SynthesizedTreeResolution::Node(node) => match node {
                SynthesizedAggregateNode::Dynamic(SynthesizedDynamicSet::Alternatives(
                    alternatives,
                )) => alternatives
                    .iter()
                    .map(|alternative| match alternative {
                        SynthesizedAggregateNode::Fixed { role, .. } => {
                            Ok(SynthesizedConstructorRole::Fixed(*role))
                        }
                        // A malformed population is a failure, not an absence.
                        // Every non-constructor node is named so a new kind
                        // cannot be absorbed by a wildcard here.
                        SynthesizedAggregateNode::Dynamic(_)
                        | SynthesizedAggregateNode::Scalar { .. }
                        | SynthesizedAggregateNode::SiteOperand(_)
                        | SynthesizedAggregateNode::HostResponseReferent { .. }
                        | SynthesizedAggregateNode::ReplyMintedResource
                        | SynthesizedAggregateNode::ReplyMintedCapability
                        | SynthesizedAggregateNode::RepeatedAggregateLink { .. }
                        | SynthesizedAggregateNode::WorkerCaptureOperand(_)
                        | SynthesizedAggregateNode::CheckedIhEntryInput { .. }
                        | SynthesizedAggregateNode::Absent => Err(planner_error(
                            "a dynamic aggregate alternative is not a constructor, so it \
                             allocates nothing",
                        )),
                    })
                    .collect::<Result<Vec<_>, _>>()
                    .map(Some),
                SynthesizedAggregateNode::Dynamic(SynthesizedDynamicSet::IoErrors) => Ok(Some(
                    self.semantic
                        .synthesized_io_error_roles()
                        .iter()
                        .map(|role| SynthesizedConstructorRole::IoError(*role))
                        .collect(),
                )),
                // ⭐ A LAWFUL non-set. The path resolved; the node it named
                // simply is not a dynamic set. This is the only absence, and it
                // is the one a caller may act on.
                SynthesizedAggregateNode::Fixed { .. }
                | SynthesizedAggregateNode::Scalar { .. }
                | SynthesizedAggregateNode::SiteOperand(_)
                | SynthesizedAggregateNode::HostResponseReferent { .. }
                | SynthesizedAggregateNode::ReplyMintedResource
                | SynthesizedAggregateNode::ReplyMintedCapability
                | SynthesizedAggregateNode::RepeatedAggregateLink { .. }
                // A capture word is a leaf, never a dynamic alternative set.
                | SynthesizedAggregateNode::WorkerCaptureOperand(_)
                | SynthesizedAggregateNode::CheckedIhEntryInput { .. }
                | SynthesizedAggregateNode::Absent => Ok(None),
            },
            // An alternative is a member of a set, not a set. A path that names
            // one where a set was asked for is a disagreement about the shape
            // of the tree, not a lawful absence.
            SynthesizedTreeResolution::IoErrorAlternative(_) => Err(planner_error(
                "synthesized aggregate path names an IOError alternative, not a set",
            )),
        }
    }
    /// [`Self::synthesized_alternative_population`] at a host-result ROOT.
    ///
    /// Named separately because the two callers want different things from the
    /// same answer: a dynamic CHILD is declared dynamic by its parent's child
    /// model, so `Ok(None)` there is a tree inconsistency and
    /// `synthesized_dynamic_alternatives` turns it into an error. A ROOT has
    /// nothing above it declaring its kind, so `Ok(None)` is the ordinary
    /// answer for the arms that build a constructor or nothing at all.
    pub(in crate::cranelift_backend) fn synthesized_root_alternative_population(
        &self,
        seat: StaticOriginId,
        path: &SynthesizedAggregatePath,
    ) -> Result<Option<Vec<SynthesizedConstructorRole>>, CraneliftBackendError> {
        self.synthesized_alternative_population(seat, path)
    }
    pub(in crate::cranelift_backend) fn synthesized_aggregate_children(
        &self,
        owner: ContinuationEmissionOwner,
        seat: StaticOriginId,
        path: &SynthesizedAggregatePath,
        role: SynthesizedConstructorRole,
    ) -> Result<&[SynthesizedAggregateNode], CraneliftBackendError> {
        self.synthesized_aggregate_record(
            owner,
            seat,
            path,
            SynthesizedAggregateRole::Constructor(role),
        )?
            .declared_children.as_deref()
            .ok_or_else(|| {
                planner_error("synthesized aggregate use has a record but no child model")
            })
    }
    /// The ruled allocation lane of an already-interned aggregate occurrence.
    ///
    /// The identity carries the answer from the producer to the emitter across
    /// a traversal that loses the origin. There is deliberately no fallible
    /// lookup by emission origin here: an identity this plan issued always
    /// resolves, and an identity it did not issue cannot be constructed.
    pub(in crate::cranelift_backend) fn aggregate_allocation_at(
        &self,
        occurrence: AggregateOccurrenceId,
        shape: PlannedAggregateShape,
    ) -> Result<PlannedAggregateAllocation, CraneliftBackendError> {
        let record = self
            .aggregate_ownership
            .get(occurrence.0 as usize)
            .ok_or_else(|| {
                planner_error("aggregate occurrence identity is outside this plan's population")
            })?;
        if record.shape != shape {
            return Err(planner_error(
                "aggregate producer disagrees with its planned ownership shape",
            ));
        }
        Ok(record.allocation)
    }
}


#[cfg(test)]
mod tests {
    use super::super::*;
    use super::super::closure::SEARCH_STEPS;
    use super::{checked_ih_escape_subtree_contains, EscapeSubtree};
    use super::super::tests::{trap, unit};
    use crate::RuntimeValue;

    /// RT-NATIVE-PLANNER-VISITS-EACH-EDGE-ONCE AC-3. Durable invariant: the questions
    /// about one body read the children of each occurrence at most once.
    ///
    /// MEASURED: occurrences read while a chain of bindings is asked for each of its
    /// own occurrences, in both orders, and for one it does not hold. CLAIMED: the
    /// work grows with the body and not with the body times the questions, and every
    /// answer is that of a walk of its own. THE GAP: a chain without a match.
    #[test]
    fn the_questions_about_one_body_read_each_occurrence_once() {
        let steps = [40_usize, 80].map(|size| {
            let mut body = RuntimeExpr::Var(0);
            for _ in 0..size {
                body = RuntimeExpr::Let { value: Box::new(unit()), body: Box::new(body) };
            }
            let expr = RuntimeExpr::Let { value: Box::new(unit()), body: Box::new(body) };
            let plan = plan_static_transition_graph(&expr, &BTreeMap::new()).expect("it plans");
            let outside = plan.root_occurrence.unwrap();
            let root = plan.semantic.child_origin(outside, 1).unwrap();
            let mut held = Vec::new();
            let mut at = root;
            for _ in 0..size {
                held.push(at);
                held.push(plan.semantic.child_origin(at, 0).unwrap());
                at = plan.semantic.child_origin(at, 1).unwrap();
            }
            held.push(at);
            [false, true].map(|backwards| {
                let mut asked = held.clone();
                if backwards {
                    asked.reverse();
                }
                // The occurrence that ends a question is not read below.
                SEARCH_STEPS.with(|steps| steps.set(0));
                assert!(checked_ih_escape_subtree_contains(&plan, root, root).unwrap());
                assert_eq!(SEARCH_STEPS.with(|steps| steps.get()), 0);
                SEARCH_STEPS.with(|steps| steps.set(0));
                let mut subtree = EscapeSubtree::of(root);
                for origin in &asked {
                    assert!(subtree.contains(&plan, *origin).unwrap(), "{origin:?}");
                }
                assert!(!subtree.contains(&plan, outside).unwrap());
                let steps = SEARCH_STEPS.with(|steps| steps.get());
                assert_eq!(steps, held.len());
                for origin in asked {
                    assert!(checked_ih_escape_subtree_contains(&plan, root, origin).unwrap());
                }
                assert!(!checked_ih_escape_subtree_contains(&plan, root, outside).unwrap());
                steps
            })
        });
        assert!(steps[1][0] <= 3 * steps[0][0], "{steps:?}");
    }

    /// Promise class: durable invariant. MEASURED: the population of one match whose
    /// `Direct` case recurses into its first field, and whose `Held` case has a container
    /// there. CLAIMED: the planner never takes one call for the other, so no transport
    /// reaches the second. THE GAP: the refusal of a governed call of the second kind has
    /// no row; no program is known to reach it.
    #[test]
    fn a_result_for_a_child_in_a_container_is_not_the_direct_one_at_its_position() {
        let ask = |call_template_id| RuntimeExpr::CheckedComputationalIHInvocation {
            call_template_id,
            checked_occurrence_path: vec![call_template_id],
            kind: crate::CheckedComputationalIHInvocationKind::OrdinaryApplication,
            binder_morphism: crate::CheckedComputationalIHBinderMorphism {
                method_argument_count: 1,
                method_ih_count: 1,
                source_start: 0,
                source_binder_index: 0,
                runtime_binder_index: 0,
            },
            body: Box::new(RuntimeExpr::Call {
                callee: Box::new(RuntimeExpr::Var(0)),
                args: Vec::new(),
            }),
        };
        let fold = RuntimeExpr::ComputationalMatch {
            scrutinee: Box::new(RuntimeExpr::Construct {
                constructor: "ctor:fixture::Tree::Direct".to_string(),
                args: vec![unit()],
            }),
            cases: vec![
                crate::RuntimeComputationalMatchCase {
                    constructor: "ctor:fixture::Tree::Direct".to_string(),
                    argument_binders: 1,
                    recursive_positions: vec![0],
                    lifted_host_positions: Vec::new(),
                    body: ask(0),
                },
                crate::RuntimeComputationalMatchCase {
                    constructor: "ctor:fixture::Tree::Held".to_string(),
                    argument_binders: 1,
                    recursive_positions: Vec::new(),
                    lifted_host_positions: vec![crate::RuntimeLiftedHostPosition {
                        source_position: 0,
                        child_path: Vec::new(),
                        owner: "decl:fixture::fold".to_string(),
                        host_match_ordinal: 0,
                    }],
                    body: ask(1),
                },
            ],
            default: trap("tree fold default"),
        };
        let plan = plan_static_transition_graph(&fold, &BTreeMap::new()).expect("fixture plan");
        let root = plan.root_occurrence.expect("fold origin");
        let resolutions = super::build_checked_binder_provenance(&plan).expect("binder walk");
        let population =
            super::checked_ih_generated_entry_call_population(&plan, root, &resolutions)
                .expect("both calls are recursive results");
        let callee_of = |case: usize| {
            let asked = plan.semantic.child_origin(root, 1 + case).expect("case body");
            population
                .iter()
                .find(|(key, _)| key.invocation_origin == asked)
                .map(|(_, callee)| *callee)
        };
        let direct = super::CheckedIhCallee::Direct(super::CheckedIhBinding {
            frame_origin: root,
            recursive_position: 0,
        });
        let held = super::CheckedIhCallee::Lifted {
            frame_origin: root,
            source_position: 0,
        };
        assert_eq!((callee_of(0), callee_of(1)), (Some(direct), Some(held)));
        assert_eq!(population.len(), 2);
    }

    /// Promise class: durable invariant. The row orders coordinates; the
    /// building owner's input ordinals may be in a different order. A missing
    /// coordinate refuses rather than borrowing another owner's frame input.
    #[test]
    fn relay_checked_ih_entry_inputs_match_owner_coordinates_or_refuse() {
        use super::super::continuations::ContinuationInputSource;
        let entry = |position| ContinuationSourceCoordinate::EntryAbi {
            source_owner: PredeclaredFunctionId(0),
            source_abi_position: position,
            source: ContinuationInputSource::Parameter,
        };
        let a = entry(7);
        let b = entry(8);
        let required = [(0, a, 2), (1, b, 3)];
        assert_eq!(super::checked_ih_relay_input_ordinals(
            &required, &[(0, b), (1, a)],
        ).expect("both inputs are in this owner"), vec![1, 0]);
        let error = super::checked_ih_relay_input_ordinals(
            &required, &[(0, a)],
        ).expect_err("the second coordinate has no owner input");
        assert!(format!("{error:?}").contains(
            "a relay-resumable checked-IH environment cannot hold its continuation's entry input in this owner"
        ));
    }

    /// Promise class: durable invariant. MEASURED: every operation in
    /// `CRANELIFT_HOST_EFFECT_CONSUMERS_V1` has a non-Absent error root in
    /// `host_effect_recipe_tree`, except operations with no synthesized error
    /// reply: the scalar or instant reads and the Unit sleep. Sleep refuses
    /// an invalid deadline through the trap path, not a reply recipe.
    /// CLAIMED: a consumer admitted without its
    /// error recipe is caught here, not at native build as a seat with no
    /// planned record. THE GAP: the ok root's shape is not checked against the
    /// host reply.
    #[test]
    fn admitted_host_effect_error_recipes_match_the_exception_inventory() {
        use ken_host::HostOpV1 as Op;
        const NO_ERROR_RECIPE: [Op; 4] = [
            Op::ConsoleIsTerminal,
            Op::ClockWallNow,
            Op::ClockMonotonicNow,
            Op::ClockSleepUntil,
        ];
        for operation in super::super::effects::CRANELIFT_HOST_EFFECT_CONSUMERS_V1 {
            let tree = super::host_effect_recipe_tree(operation);
            assert_eq!(
                matches!(tree.error, SynthesizedAggregateNode::Absent),
                NO_ERROR_RECIPE.contains(&operation),
                "{operation:?}: error recipe presence disagrees with the allowed inventory",
            );
        }
    }

    /// Promise class: durable invariant.
    ///
    /// MEASURED: two plans share the same outer zero-argument `Call` and exact
    /// lexical `StaticBody` edge; only the called body's terminal constructor
    /// differs (`ITree::Ret` versus suspended `ITree::Vis`). The purity walk
    /// accepts the first and rejects the second.
    /// CLAIMED: a value-returning call is pure narrowing only when its exact
    /// statically resolved callee body is pure; a pending effect cannot hide
    /// behind the call's child-origin boundary.
    /// THE GAP: the positive arm prevents a blanket Call rejection from passing,
    /// while the negative arm is reachable only by following the callee's
    /// `StaticBody` body and then recognizing `Vis` as suspended control.
    #[test]
    fn checked_ih_purity_follows_static_callee_body_and_rejects_suspended_vis() {
        let classify = |constructor: &str| {
            let expr = Box::leak(Box::new(RuntimeExpr::Call {
                callee: Box::new(RuntimeExpr::LexicalClosure {
                    captures: Vec::new(),
                    params: Vec::new(),
                    body: Box::new(RuntimeExpr::Construct {
                        constructor: constructor.to_owned(),
                        args: Vec::new(),
                    }),
                }),
                args: Vec::new(),
            }));
            let mut symbols = crate::NativeProcessSymbols::legacy_prelude();
            symbols.itree_ret = "ctor:fixture::ITree::Ret".to_owned();
            symbols.itree_vis = "ctor:fixture::ITree::Vis".to_owned();
            let plan = plan_static_transition_graph_with_symbols(
                expr,
                &BTreeMap::new(),
                &symbols,
                AbiRootIngress::Value,
                false,
            )
            .expect("plans");
            let root = plan.root_occurrence.expect("the Call has a root occurrence");
            plan.checked_ih_body_is_pure_narrowing(root)
                .expect("the purity walk resolves the exact static body")
        };

        assert!(
            classify("ctor:fixture::ITree::Ret"),
            "a value-returning Call with a pure static body must remain admissible"
        );
        assert!(
            !classify("ctor:fixture::ITree::Vis"),
            "a suspended Vis reachable only through the Call's static body must reject"
        );
    }

    /// A seat-bearing fixture and its first emission owner.
    ///
    /// Every `D7` row below needs a real `Effect` occurrence, because the
    /// corrected population resolves site-bound children against the seat's own
    /// operand authority. A hand-built key cannot stand in for that.
    pub(super) fn d7_seat_fixture(
        operation: ken_host::HostOpV1,
        args: Vec<RuntimeExpr>,
    ) -> (StaticTransitionPlan<'static>, StaticOriginId, ContinuationEmissionOwner) {
        let expr = Box::leak(Box::new(RuntimeExpr::Effect {
            bracket_acquire: None,
            family: "FS".to_string(),
            operation,
            capability: None,
            args,
        }));
        let plan = plan_static_transition_graph(expr, &BTreeMap::new()).expect("plans");
        let seat = plan
            .source_occurrences
            .iter()
            .flatten()
            .find(|occurrence| matches!(occurrence.expr, RuntimeExpr::Effect { .. }))
            .expect("the fixture has an effect seat")
            .static_origin;
        let origins = UnitEmissionOrigins::of(&plan).expect("the units' origins read");
        let owner = *inline_synthesized_seat_emission_owners(&plan, &origins, seat)
            .expect("the seat has emission owners")
            .first()
            .expect("a seat is emitted by at least its own predeclared unit");
        (plan, seat, owner)
    }
    /// Three `Int` operands — enough for `FsReadAt`'s buffer at position 2.
    pub(super) fn d7_three_operands() -> Vec<RuntimeExpr> {
        (1..=3)
            .map(|value| RuntimeExpr::Value(RuntimeValue::Int(value.into())))
            .collect()
    }
    /// `D7` — a scalar node's owner set is derived from its EXACT disposition.
    ///
    /// MEASURED: a `spill: None` scalar yields exactly `{NoReferent}`; a
    /// `spill: Some(_)` scalar yields `{NoReferent, PersistentStore}`; and
    /// every scalar in the production tree agrees with the disposition its own
    /// `Lowered` variant declares.
    ///
    /// CLAIMED: the recorded owner set is the child's exact evidence, read off
    /// the spill field of the sole disposition authority — not a family-wide
    /// answer that happens to reach the right lane.
    ///
    /// THE GAP: neither set contains `InvocationArena`, so **this distinction
    /// changes no lane verdict today**. It is asserted because the sets are the
    /// record's stated evidence and a merely-sufficient set is a false one.
    #[test]
    fn a_scalar_nodes_owner_set_comes_from_its_exact_spill_disposition() {
        let (plan, seat, _) = d7_seat_fixture(ken_host::HostOpV1::FsWriteAt, d7_three_operands());

        let spill_free = SynthesizedAggregateNode::Scalar {
            tag: BoundaryTag::ImmediateBool,
            spill: None,
        };
        assert_eq!(
            node_referent_owners(&plan, seat, spill_free).expect("a spill-free scalar resolves"),
            vec![BoundaryReferentOwner::NoReferent],
            "a `Bool` never becomes a node at any magnitude, so `PersistentStore` \
             is not among its possible owners"
        );

        for spilling in [
            SynthesizedAggregateNode::native_int(),
            SynthesizedAggregateNode::bounded_nat(),
        ] {
            assert_eq!(
                node_referent_owners(&plan, seat, spilling)
                    .expect("a spill-capable scalar resolves"),
                vec![
                    BoundaryReferentOwner::NoReferent,
                    BoundaryReferentOwner::PersistentStore,
                ],
                "a wide {spilling:?} spills to a handle of its spill class, which \
                 is a persistent-store referent"
            );
        }

        // The two sets must actually differ, or the row is vacuous and would
        // pass against the single family-wide answer it exists to reject.
        assert_ne!(
            node_referent_owners(&plan, seat, spill_free).expect("resolves"),
            node_referent_owners(&plan, seat, SynthesizedAggregateNode::native_int())
                .expect("resolves"),
            "spill presence must change the recorded owner set, or recording the \
             disposition bought nothing over the broad immediate family"
        );

        // Every scalar the production tree declares must name a disposition an
        // emitter variant actually produces. This is the anti-drift half: the
        // tree is a second statement of a shape the disposition authority owns.
        for operation in measured_tree_operations() {
            for node in every_tree_node(operation) {
                if let SynthesizedAggregateNode::Scalar { tag, spill } = node {
                    assert!(
                        matches!(
                            (tag, spill),
                            (BoundaryTag::ImmediateBoundedNat, Some(BoundaryClass::Int))
                                | (BoundaryTag::ImmediateInt, Some(BoundaryClass::Int))
                        ),
                        "{operation:?} declares a scalar {tag:?}/{spill:?} that no \
                         emitter variant produces"
                    );
                }
            }
        }
    }
    /// ABI-A1 ConsoleRead: a reply-generated child has one exact owner.
    ///
    /// It agrees with the existing root `ResponseBytes` representation's
    /// persistent-ground tag while remaining a governed child in the recipe.
    /// The negative comparison against a spilling scalar proves the singleton
    /// is not the broader set returned by the pre-existing scalar arm.
    #[test]
    fn a_host_response_referent_has_exactly_persistent_store_owner() {
        let response = SynthesizedAggregateNode::HostResponseReferent {
            class: BoundaryClass::Bytes,
        };
        let (plan, seat, owner) = d7_seat_fixture(
            ken_host::HostOpV1::ConsoleRead,
            vec![
                RuntimeExpr::Construct {
                    constructor: "ctor:prelude::Stream::Stdin".to_string(),
                    args: Vec::new(),
                },
                RuntimeExpr::Value(RuntimeValue::Int(2.into())),
            ],
        );
        let chunk_path = SynthesizedAggregatePath::root(
            SynthesizedAggregateRoot::HostResultOk,
        )
        .alternative(0);
        let record = plan
            .synthesized_aggregate_record(
                owner,
                seat,
                &chunk_path,
                SynthesizedAggregateRole::Constructor(
                    SynthesizedConstructorRole::Fixed(
                        SynthesizedFixedConstructorRole::ReadChunk,
                    ),
                ),
            )
            .expect("ConsoleRead Chunk has a governed ownership record");
        assert_eq!(record.declared_children.as_deref(), Some(&[response][..]));
        assert_eq!(
            record.children[0].owners,
            vec![BoundaryReferentOwner::PersistentStore]
        );

        let owners = node_referent_owners(&plan, seat, response)
            .expect("a response-generated referent resolves");
        assert_eq!(owners, vec![BoundaryReferentOwner::PersistentStore]);
        assert_eq!(
            BoundaryTag::PersistentGround.referent_owner(),
            BoundaryReferentOwner::PersistentStore,
            "the governed child and the existing root ResponseBytes lane must agree"
        );
        assert_ne!(
            owners,
            node_referent_owners(&plan, seat, SynthesizedAggregateNode::native_int())
                .expect("the scalar control resolves"),
            "a response referent must not inherit Scalar's NoReferent alternative"
        );
    }

    /// **A site-bound child is RESOLVED against the seat, never pruned.**
    ///
    /// MEASURED: at a real `FsReadFile` seat, `OptionSome` — whose only child
    /// is the seat's path operand — has a record, and so does `FileError`,
    /// which contains it. At `FsReadAt`, `PrivateBufferSpan` and `ReadSome`
    /// have records. The owner set recorded for the site-bound child equals the
    /// one the seat's own operand occurrence yields.
    ///
    /// CLAIMED: site-dependence bounds the *role-invariant* meet, not the meet.
    /// Every one of these is a real allocation production emits, so each gets
    /// an exact site-bound record.
    ///
    /// THE GAP — this is the correction's whole subject, so it is worth saying
    /// plainly what the previous spelling did. It pruned these four
    /// constructors from `P` on the grounds that no role-invariant answer
    /// existed. That is not the fail-closed direction: it left four
    /// allocations that production emits with **no record at all**, which reads
    /// as "refuses at allocation" and was in fact "allocates with the unproven
    /// persistent lane, via the value-shape disposition".
    #[test]
    fn a_site_bound_child_is_resolved_against_the_seat_not_pruned() {
        use SynthesizedAggregateRoot::{HostResultError as ERR, HostResultOk as OK};
        use SynthesizedConstructorRole::Fixed;
        use SynthesizedFixedConstructorRole as R;

        // `OptionSome` and its parent `FileError`, at a file-operation seat.
        let (plan, seat, owner) = d7_seat_fixture(
            ken_host::HostOpV1::FsReadFile,
            vec![RuntimeExpr::Value(RuntimeValue::Int(1.into()))],
        );
        let err = SynthesizedAggregatePath::root(ERR);
        for (path, role) in [
            (err.clone(), R::FileError),
            (err.field(0), R::FileOperationRead),
            (err.field(1), R::OptionSome),
        ] {
            plan.synthesized_aggregate_occurrence(owner, seat, &path, Fixed(role))
                .unwrap_or_else(|error| {
                    panic!("{role:?} at {path:?} must have a record, not be pruned: {error:?}")
                });
        }

        // The site-bound child's recorded owners ARE the seat's operand's.
        let record = plan
            .synthesized_aggregate_record(
                owner,
                seat,
                &err.field(1),
                SynthesizedAggregateRole::Constructor(Fixed(R::OptionSome)),
            )
            .expect("`OptionSome` has a record");
        let authority = occurrence_authority(&plan, seat).expect("the seat has an authority");
        let operand = authority
            .children
            .first()
            .expect("the seat has its path operand");
        assert_eq!(
            record.children[0].owners,
            aggregate_child_referent_owners(&plan, operand).expect("the operand resolves"),
            "the site-bound child's evidence must BE the seat operand's, not a \
             conservative stand-in for it"
        );

        // `PrivateBufferSpan` and `ReadSome`, at a positioned-read seat.
        let (plan, seat, owner) =
            d7_seat_fixture(ken_host::HostOpV1::FsReadAt, d7_three_operands());
        let ok = SynthesizedAggregatePath::root(OK);
        for (path, role) in [
            (ok.alternative(1), R::ReadSome),
            (ok.alternative(1).field(0), R::PrivateBufferSpan),
            (ok.alternative(1).field(1), R::PrivateTransferCount),
            (ok.alternative(0), R::ReadEof),
        ] {
            plan.synthesized_aggregate_occurrence(owner, seat, &path, Fixed(role))
                .unwrap_or_else(|error| {
                    panic!("{role:?} at {path:?} must have a record: {error:?}")
                });
        }
    }
    /// **An `Absent` node is never a child.**
    ///
    /// MEASURED: deriving owners for `Absent` in a child position is a planner
    /// refusal, while the derivable node in the same position resolves.
    ///
    /// CLAIMED: `Absent` marks a host-result arm that builds no aggregate, and
    /// it is a distinct arm from `SiteOperand` precisely so "nothing is built
    /// here" cannot be read as "a child the site supplies".
    ///
    /// THE GAP: this drives the derivation directly; that the production tree
    /// puts `Absent` only at roots is the tree's own shape.
    #[test]
    fn an_absent_node_is_never_a_child() {
        let (plan, seat, _) = d7_seat_fixture(ken_host::HostOpV1::FsWriteAt, d7_three_operands());
        assert!(
            node_referent_owners(&plan, seat, SynthesizedAggregateNode::Absent).is_err(),
            "an absent child means the tree claims an allocation whose operand \
             is not built"
        );
        // The positive control: the same position with a real node resolves,
        // so the refusal above is not "children never resolve".
        assert!(
            node_referent_owners(&plan, seat, SynthesizedAggregateNode::native_int()).is_ok(),
            "a scalar in the same position must resolve, or the refusal is vacuous"
        );
    }
    /// **A dynamic child's owners are the UNION of its alternatives'.**
    ///
    /// MEASURED: a two-alternative set whose members are both persistent yields
    /// `{PersistentStore}`. The SAME set with one arena-capable alternative
    /// yields a set containing `InvocationArena`, and a parent holding it is
    /// `InvocationAggregate` rather than `PersistentGround`.
    ///
    /// CLAIMED: the value at a dynamic position is whichever alternative the
    /// discriminator selects, so the parent must survive every one of them —
    /// one invocation-capable alternative makes the parent invocation-owned.
    ///
    /// THE GAP: the arena-capable alternative is reached through a seat operand
    /// that is a closure, because **no alternative in the production tree is
    /// arena-capable today**. So this proves the UNION rule and the lane it
    /// selects, not that any production parent takes the invocation lane
    /// through a dynamic child. Without the escaping half the row would pass
    /// equally for the flat `{PersistentStore}` answer it replaced, which is
    /// why both halves are asserted against the same set shape.
    #[test]
    fn a_dynamic_childs_owners_are_the_union_of_its_alternatives() {
        use SynthesizedAggregateNode as N;
        use SynthesizedFixedConstructorRole as R;

        // Operand 0 is a closure, which `derive_occurrence_lifetime` answers
        // `ActivationOwned` for -- so `SiteOperand(0)` at this seat is the
        // arena-capable leaf the production tree does not have.
        let (plan, seat, _) = d7_seat_fixture(
            ken_host::HostOpV1::FsWriteAt,
            vec![
                RuntimeExpr::LexicalClosure {
                    captures: Vec::new(),
                    params: vec!["x".to_string()],
                    body: Box::new(unit()),
                },
                RuntimeExpr::Value(RuntimeValue::Int(2.into())),
                RuntimeExpr::Value(RuntimeValue::Int(3.into())),
            ],
        );
        assert!(
            node_referent_owners(&plan, seat, N::SiteOperand(0))
                .expect("the closure operand resolves")
                .contains(&BoundaryReferentOwner::InvocationArena),
            "the fixture's operand 0 must be arena-capable, or the escaping half              below is not testing anything"
        );

        // Both alternatives persistent.
        const PERSISTENT: &[SynthesizedAggregateNode] = &[
            N::nullary(R::ReadEof),
            N::Fixed {
                role: R::PrivateTransferCount,
                children: &[N::bounded_nat(), N::bounded_nat()],
            },
        ];
        assert_eq!(
            node_referent_owners(
                &plan,
                seat,
                N::Dynamic(SynthesizedDynamicSet::Alternatives(PERSISTENT))
            )
            .expect("an all-persistent set resolves"),
            vec![BoundaryReferentOwner::PersistentStore],
            "no alternative can be arena-owned, so the union is persistent"
        );

        // The SAME shape with one arena-capable alternative.
        const ESCAPING: &[SynthesizedAggregateNode] = &[
            N::nullary(R::ReadEof),
            N::Fixed {
                role: R::PrivateTransferCount,
                children: &[N::SiteOperand(0)],
            },
        ];
        let union = node_referent_owners(
            &plan,
            seat,
            N::Dynamic(SynthesizedDynamicSet::Alternatives(ESCAPING)),
        )
        .expect("a set with an escaping alternative resolves");
        assert!(
            union.contains(&BoundaryReferentOwner::InvocationArena),
            "one arena-capable alternative must reach the union, got {union:?}"
        );

        // And it must change the PARENT's lane, not merely its owner set.
        const PARENT_PERSISTENT: &[SynthesizedAggregateNode] =
            &[N::Dynamic(SynthesizedDynamicSet::Alternatives(PERSISTENT))];
        const PARENT_ESCAPING: &[SynthesizedAggregateNode] =
            &[N::Dynamic(SynthesizedDynamicSet::Alternatives(ESCAPING))];
        assert_eq!(
            fixed_node_selected_owner(&plan, seat, PARENT_PERSISTENT)
                .expect("the persistent parent resolves"),
            BoundaryReferentOwner::PersistentStore
        );
        assert_eq!(
            fixed_node_selected_owner(&plan, seat, PARENT_ESCAPING)
                .expect("the escaping parent resolves"),
            BoundaryReferentOwner::InvocationArena,
            "a parent whose dynamic child has ONE invocation-capable alternative              must take the invocation lane; answering persistent because the set              is shaped persistently would allocate it over a child that can be              shorter-lived than it"
        );

        // An empty alternative list is a refusal, not a vacuous persistent
        // answer -- an empty owner set satisfies the escape test trivially.
        assert!(
            node_referent_owners(
                &plan,
                seat,
                N::Dynamic(SynthesizedDynamicSet::Alternatives(&[]))
            )
            .is_err(),
            "an alternative-less dynamic child must refuse rather than resolve              persistent by having nothing to check"
        );
    }
    /// **`D7` — the flattening reproduces the MEASURED tree, alternatives
    /// included.**
    ///
    /// MEASURED: instrumenting every `synthesized_constructor` and
    /// `synthesized_dynamic_alternative` call with the kinds of its own
    /// children, single-threaded, produced the edge set restated below. The
    /// corrected flattening interns every constructor-valued node: fixed nodes,
    /// every dynamic alternative at its ordered position, and every
    /// planner-issued `IOError` role.
    ///
    /// CLAIMED: the tree in `host_effect_recipe_tree` is the structure the
    /// emitter actually builds, the paths it flattens to are the positions
    /// those uses occupy, and `P` now covers every allocation.
    ///
    /// THE GAP: this pins the flattening against **the measurement**, not
    /// against the emitter. What keeps the emitter honest is the
    /// per-construction reconciliation. `FsWriteFile` and `FsChangeMode` have
    /// no fixture, so their rows are derived from the emitter's own operation
    /// match rather than observed, and are marked below.
    #[test]
    fn the_flattening_reproduces_the_measured_tree() {
        use ken_host::HostOpV1 as Op;
        use SynthesizedAggregateRoot::{HostResultError as ERR, HostResultOk as OK};
        use SynthesizedConstructorRole::Fixed;
        use SynthesizedFixedConstructorRole as R;

        let (plan, _, _) = d7_seat_fixture(Op::FsWriteAt, d7_three_operands());
        let io_errors = plan.semantic.synthesized_io_error_roles().len();
        assert!(
            io_errors > 1,
            "the closed IOError inventory must be non-trivial, or the alternative \
             rows below are vacuous"
        );

        let path = |root, steps: &[SynthesizedAggregateStep]| SynthesizedAggregatePath {
            root,
            steps: steps.to_vec(),
        };
        let field = SynthesizedAggregateStep::Field;
        let alt = SynthesizedAggregateStep::Alternative;

        // The twelve resource-surface alternatives, in the emitter's order.
        let surface: Vec<(SynthesizedAggregatePath, SynthesizedConstructorRole)> = [
            R::ResourceHostIo,
            R::ResourceClosed,
            R::ResourceMalformed,
            R::ResourceRightNotHeld,
            R::ResourceReleaseFailed,
            R::ResourceKindMismatch,
            R::ResourceBufferLimit,
            R::ResourceAllocationFailed,
            R::ResourceInvalidOffset,
            R::ResourceInvalidBounds,
            R::ResourceNoProgress,
            R::ResourceMappingLimit,
        ]
        .into_iter()
        .enumerate()
        .map(|(index, role)| (path(ERR, &[alt(index as u32)]), Fixed(role)))
        .chain(
            // `ResourceKind` at its THREE distinct parent paths, each with every
            // `ResourceKind` alternative. These are the repeated-role sites.
            [
                (4_u32, 0_u32),
                (5, 0),
                (5, 1),
            ]
            .into_iter()
            .flat_map(|(alternative, position)| {
                [
                    R::ResourceKindFsHandle,
                    R::ResourceKindBuffer,
                    R::ResourceKindMapping,
                    R::ResourceKindSpawnPlan,
                    R::ResourceKindChildProcess,
                    R::ResourceKindPipeRead,
                    R::ResourceKindPipeWrite,
                    R::ResourceKindSocketListener,
                    R::ResourceKindSocketStream,
                    R::ResourceKindSocketDatagram,
                    R::ResourceKindReadinessSet,
                    R::ResourceKindEventCounter,
                    R::ResourceKindMonotonicTimer,
                    R::ResourceKindSignalClaim,
                ]
                    .into_iter()
                    .enumerate()
                    .map(move |(index, role)| {
                        (
                            path(
                                ERR,
                                &[alt(alternative), field(position), alt(index as u32)],
                            ),
                            Fixed(role),
                        )
                    })
            }),
        )
        .chain(std::iter::once((
            path(ERR, &[alt(4), field(1)]),
            Fixed(R::ResourceTraceIdentity),
        )))
        .collect();

        // The two `IOError` sets the resource surface reaches.
        let surface_io: Vec<(SynthesizedAggregatePath, SynthesizedConstructorRole)> =
            [(0_u32, 0_u32), (4, 2)]
                .into_iter()
                .flat_map(|(alternative, position)| {
                    plan.semantic
                        .synthesized_io_error_roles()
                        .iter()
                        .enumerate()
                        .map(move |(index, role)| {
                            (
                                path(
                                    ERR,
                                    &[alt(alternative), field(position), alt(index as u32)],
                                ),
                                SynthesizedConstructorRole::IoError(*role),
                            )
                        })
                })
                .collect();

        let file_error = |operation: R| -> Vec<(SynthesizedAggregatePath, SynthesizedConstructorRole)> {
            let mut rows = vec![
                (path(ERR, &[]), Fixed(R::FileError)),
                (path(ERR, &[field(0)]), Fixed(operation)),
                (path(ERR, &[field(1)]), Fixed(R::OptionSome)),
            ];
            rows.extend(
                plan.semantic
                    .synthesized_io_error_roles()
                    .iter()
                    .enumerate()
                    .map(|(index, role)| {
                        (
                            path(ERR, &[field(2), alt(index as u32)]),
                            SynthesizedConstructorRole::IoError(*role),
                        )
                    }),
            );
            rows
        };
        let console_error = || -> Vec<(SynthesizedAggregatePath, SynthesizedConstructorRole)> {
            plan.semantic
                .synthesized_io_error_roles()
                .iter()
                .enumerate()
                .map(|(index, role)| {
                    (
                        path(ERR, &[alt(index as u32)]),
                        SynthesizedConstructorRole::IoError(*role),
                    )
                })
                .collect()
        };
        let unit = || vec![(path(OK, &[]), Fixed(R::Unit))];

        let metadata = || {
            let mut roles = Vec::from([
                (path(OK, &[]), Fixed(R::FileMetadata)),
                (path(OK, &[field(1), alt(0)]), Fixed(R::FileKindFile)),
                (path(OK, &[field(1), alt(1)]), Fixed(R::FileKindDirectory)),
                (path(OK, &[field(1), alt(2)]), Fixed(R::FileKindSymlink)),
                (path(OK, &[field(1), alt(3)]), Fixed(R::FileKindOther)),
                (path(OK, &[field(1), alt(4)]), Fixed(R::FileKindFifo)),
                (path(OK, &[field(1), alt(5)]), Fixed(R::FileKindSocket)),
                (path(OK, &[field(1), alt(6)]), Fixed(R::FileKindBlockDevice)),
                (path(OK, &[field(1), alt(7)]), Fixed(R::FileKindCharDevice)),
            ]);
            for slot in [2, 3, 6, 7, 8, 9, 10, 11, 12, 13, 15, 16] {
                roles.push((path(OK, &[field(slot), alt(0)]), Fixed(R::OptionNone)));
                roles.push((path(OK, &[field(slot), alt(1)]), Fixed(R::OptionSome)));
                if (7..=10).contains(&slot) {
                    roles.push((
                        path(OK, &[field(slot), alt(1), field(0)]),
                        Fixed(R::MkInstant),
                    ));
                }
            }
            roles
        };
        let expected: Vec<(Op, Vec<(SynthesizedAggregatePath, SynthesizedConstructorRole)>)> = vec![
            // Returns a `Bool` above the synthesis entirely.
            (Op::ConsoleIsTerminal, vec![]),
            (
                Op::ConsoleRead,
                console_error()
                    .into_iter()
                    .chain([
                        (path(OK, &[alt(0)]), Fixed(R::ReadChunk)),
                        (path(OK, &[alt(1)]), Fixed(R::ReadResultEof)),
                    ])
                    .collect(),
            ),
            (
                Op::ConsoleWrite,
                console_error().into_iter().chain(unit()).collect(),
            ),
            (
                Op::ConsoleFlush,
                console_error().into_iter().chain(unit()).collect(),
            ),
            (
                Op::ClockWallNow,
                vec![(path(OK, &[]), Fixed(R::MkInstant))],
            ),
            (Op::FsReadFile, file_error(R::FileOperationRead)),
            (Op::FsOpen, file_error(R::FileOperationRead)),
            (Op::FsOpenStandardStream, console_error()),
            (Op::FsReadLink, file_error(R::FileOperationReadLink)),
            (
                Op::FsCreateSymbolicLink,
                file_error(R::FileOperationCreateSymbolicLink)
                    .into_iter()
                    .chain(unit())
                    .collect(),
            ),
            (
                Op::FsCreateHardLink,
                file_error(R::FileOperationCreateHardLink)
                    .into_iter()
                    .chain(unit())
                    .collect(),
            ),
            (
                Op::FsSetTimes,
                file_error(R::FileOperationSetTimes)
                    .into_iter()
                    .chain(unit())
                    .collect(),
            ),
            (
                Op::FsChangeOwner,
                file_error(R::FileOperationChangeOwner)
                    .into_iter()
                    .chain(unit())
                    .collect(),
            ),
            (
                Op::FsEnterDirectory,
                file_error(R::FileOperationReadDirectory)
                    .into_iter()
                    .chain([(path(OK, &[]), Fixed(R::PrivateDirectoryGrant))])
                    .collect(),
            ),
            // The `Unit` row is the emitter's `else` branch, which the flat
            // use table this tree replaced had missed.
            (
                Op::FsWriteFile,
                file_error(R::FileOperationWrite)
                    .into_iter()
                    .chain(unit())
                    .collect(),
            ),
            (
                Op::FsAppendFile,
                file_error(R::FileOperationAppend)
                    .into_iter()
                    .chain(unit())
                    .collect(),
            ),
            (
                Op::FsMetadata,
                file_error(R::FileOperationMetadata)
                    .into_iter()
                    .chain(metadata())
                    .collect(),
            ),
            (
                Op::FsRename,
                file_error(R::FileOperationRename)
                    .into_iter()
                    .chain(unit())
                    .collect(),
            ),
            (
                Op::FsChangeMode,
                file_error(R::FileOperationChangeMode)
                    .into_iter()
                    .chain(unit())
                    .collect(),
            ),
            (
                Op::BufferAllocate,
                surface.iter().cloned().chain(surface_io.clone()).collect(),
            ),
            (
                Op::BufferFreeze,
                surface.iter().cloned().chain(surface_io.clone()).collect(),
            ),
            (
                Op::FsHandleMetadata,
                surface
                    .iter()
                    .cloned()
                    .chain(surface_io.clone())
                    .chain(metadata())
                    .collect(),
            ),
            (
                Op::ResourceRelease,
                surface
                    .iter()
                    .cloned()
                    .chain(surface_io.clone())
                    .chain(unit())
                    .collect(),
            ),
            (
                Op::FsReadAt,
                surface
                    .iter()
                    .cloned()
                    .chain(surface_io.clone())
                    .chain([
                        (path(OK, &[alt(0)]), Fixed(R::ReadEof)),
                        (path(OK, &[alt(1)]), Fixed(R::ReadSome)),
                        (path(OK, &[alt(1), field(0)]), Fixed(R::PrivateBufferSpan)),
                        (
                            path(OK, &[alt(1), field(1)]),
                            Fixed(R::PrivateTransferCount),
                        ),
                    ])
                    .collect(),
            ),
            (
                Op::FsWriteAt,
                surface
                    .iter()
                    .cloned()
                    .chain(surface_io.clone())
                    .chain([
                        (path(OK, &[]), Fixed(R::Wrote)),
                        (path(OK, &[field(0)]), Fixed(R::PrivateTransferCount)),
                    ])
                    .collect(),
            ),
        ];

        for (operation, rows) in &expected {
            let flattened = flatten_allocation_reachable_uses(&plan, *operation)
                .into_iter()
                .map(|semantic_use| (semantic_use.path, semantic_use.role))
                .collect::<BTreeSet<_>>();
            let wanted = rows.iter().cloned().collect::<BTreeSet<_>>();
            assert_eq!(
                flattened, wanted,
                "{operation:?}'s allocation-reachable population disagrees with \
                 the measured tree"
            );
        }
    }
    /// **A repeated role at ONE seat gets DISTINCT REAL RECORDS.**
    ///
    /// MEASURED: at one `FsWriteAt` seat, `ResourceKindFsHandle` has three
    /// records — under `ResourceReleaseFailed` field 0 and `ResourceKindMismatch`
    /// fields 0 and 1 — with three distinct occurrence identities. The `IOError`
    /// set likewise has two reachable positions on that tree, each with a full
    /// set of per-role records.
    ///
    /// CLAIMED: `(owner, seat, path, role)` is injective where
    /// `(owner, seat, role)` is not, and the separation now produces **records**
    /// rather than only distinguishable keys.
    ///
    /// THE GAP: the previous spelling of this row asserted only that the six
    /// sites had distinct *paths*, and said so — because under the fixed-only
    /// population none of them had a record. That is exactly what the Architect
    /// rejected. This row now reads the real population.
    #[test]
    fn a_repeated_role_at_one_seat_gets_distinct_real_records() {
        use SynthesizedAggregateRoot::HostResultError as ERR;
        use SynthesizedConstructorRole::Fixed;
        use SynthesizedFixedConstructorRole as R;

        let (plan, seat, owner) =
            d7_seat_fixture(ken_host::HostOpV1::FsWriteAt, d7_three_operands());
        let err = SynthesizedAggregatePath::root(ERR);

        // The three `ResourceKind` parent paths, each interning its own two
        // alternatives.
        let kind_parents = [
            err.alternative(4).field(0),
            err.alternative(5).field(0),
            err.alternative(5).field(1),
        ];
        let mut identities = BTreeSet::new();
        for parent in &kind_parents {
            for (position, role) in
                [R::ResourceKindFsHandle, R::ResourceKindBuffer].iter().enumerate()
            {
                let occurrence = plan
                    .synthesized_aggregate_occurrence(
                        owner,
                        seat,
                        &parent.alternative(position as u32),
                        Fixed(*role),
                    )
                    .unwrap_or_else(|error| {
                        panic!("{role:?} under {parent:?} must have a REAL record: {error:?}")
                    });
                assert!(
                    identities.insert(occurrence),
                    "{role:?} under {parent:?} reused an identity, so one record \
                     is authorizing two allocations"
                );
            }
        }
        assert_eq!(
            identities.len(),
            6,
            "three parent paths x two alternatives is six non-aliasing records"
        );

        // Each reachable `IOError` set produces path-keyed `IoError(role)`
        // records, and the two sets do not share one.
        let roles = plan.semantic.synthesized_io_error_roles().to_vec();
        let mut io_identities = BTreeSet::new();
        for parent in [err.alternative(0).field(0), err.alternative(4).field(2)] {
            for (position, role) in roles.iter().enumerate() {
                let occurrence = plan
                    .synthesized_aggregate_occurrence(
                        owner,
                        seat,
                        &parent.alternative(position as u32),
                        SynthesizedConstructorRole::IoError(*role),
                    )
                    .unwrap_or_else(|error| {
                        panic!("IOError {position} under {parent:?} must have a record: {error:?}")
                    });
                assert!(
                    io_identities.insert(occurrence),
                    "IOError {position} under {parent:?} reused an identity"
                );
            }
        }
        assert_eq!(
            io_identities.len(),
            roles.len() * 2,
            "two reachable IOError sets x the closed inventory is that many records"
        );
    }
    /// **A path is not an index: the STEP KINDS carry information.**
    ///
    /// MEASURED: taking a `Field` step where the tree has a dynamic set, or an
    /// `Alternative` step where it has a fixed constructor, is refused — even
    /// when the position is in range. Collapsing, dropping or swapping a step
    /// resolves to a different node or to nothing. A path continuing past an
    /// `IOError` alternative is refused.
    ///
    /// CLAIMED: `SynthesizedAggregatePath` names at most one node, and the
    /// mutations a hand-written path in `core.rs` could plausibly contain are
    /// each caught rather than silently landing on a neighbour.
    ///
    /// THE GAP: this drives the resolver directly. That the *emitter's* paths
    /// are right is a different claim, held by the construction-time
    /// reconciliation.
    #[test]
    fn a_path_step_kind_is_load_bearing_not_an_index() {
        use SynthesizedAggregateRoot::{HostResultError as ERR, HostResultOk as OK};
        use SynthesizedConstructorRole::Fixed;
        use SynthesizedFixedConstructorRole as R;

        let (plan, seat, _) = d7_seat_fixture(ken_host::HostOpV1::FsWriteAt, d7_three_operands());
        let err = SynthesizedAggregatePath::root(ERR);
        let ok = SynthesizedAggregatePath::root(OK);

        // The truth: `ResourceTraceIdentity` at alternative 4, field 1.
        assert_eq!(
            plan.synthesized_tree_node(seat, &err.alternative(4).field(1))
                .expect("the measured path resolves")
                .0,
            Fixed(R::ResourceTraceIdentity)
        );

        // COLLAPSE — the same two positions with the alternative step dropped.
        // Field 4 of a dynamic set is not a step that set can take.
        plan.synthesized_tree_node(seat, &err.field(4).field(1))
            .expect_err("a field step into a dynamic set must refuse");

        // REMOVE — one step short lands on the alternative itself, which is a
        // constructor, so this resolves to a DIFFERENT role rather than
        // failing. That is exactly why the role is compared too.
        assert_eq!(
            plan.synthesized_tree_node(seat, &err.alternative(4))
                .expect("the alternative itself is a node")
                .0,
            Fixed(R::ResourceReleaseFailed),
            "a dropped step must not silently keep the same role"
        );

        // SWAP — the two step kinds exchanged.
        plan.synthesized_tree_node(seat, &err.field(4).alternative(1))
            .expect_err("an alternative step into a constructor must refuse");

        // A sibling FIELD is a different node: field 0 of that alternative is
        // the `ResourceKind` dynamic set, which is not a constructor itself.
        plan.synthesized_tree_node(seat, &err.alternative(4).field(0))
            .expect_err("a dynamic set is not a constructor node");

        // UNPLANNED — a position past the end of the alternative list.
        plan.synthesized_tree_node(
            seat,
            &err.alternative(
                u32::try_from(
                    plan.synthesized_dynamic_alternatives(seat, &err)
                        .expect("the error root is the resource surface")
                        .len(),
                )
                .expect("the inventory fits"),
            ),
        )
        .expect_err("a position past the closed resource-error inventory must refuse");

        // An `IOError` alternative is terminal: nothing below it is a
        // constructor, so a path continuing past one names no node.
        let io = err.alternative(0).field(0);
        plan.synthesized_tree_node(seat, &io.alternative(0))
            .expect("an IOError alternative is a node");
        plan.synthesized_tree_node(seat, &io.alternative(0).field(0))
            .expect_err("a path may not continue past an IOError alternative");
        plan.synthesized_tree_node(
            seat,
            &io.alternative(u32::try_from(plan.semantic.synthesized_io_error_roles().len())
                .expect("the inventory fits")),
        )
        .expect_err("a position past the closed IOError inventory must refuse");

        // The two ROOTS are not interchangeable.
        assert_eq!(
            plan.synthesized_tree_node(seat, &ok)
                .expect("the ok root of `FsWriteAt` is `Wrote`")
                .0,
            Fixed(R::Wrote)
        );
        assert_ne!(
            plan.synthesized_tree_node(seat, &ok).map(|node| node.0).ok(),
            plan.synthesized_tree_node(seat, &err).map(|node| node.0).ok(),
            "the two arms must not resolve to the same node"
        );
    }
    /// **The ABANDONED eager `IOError` template contributes neither `P` nor an
    /// allocation — because it is no longer built.**
    ///
    /// MEASURED: no operation's tree names an `IOError` set at the bare error
    /// root except the console operations, whose whole error value IS that set.
    /// For the six resource-surface operations, `P` contains no record at the
    /// error root, and `lower_process_host_effect` constructs the generic
    /// template only inside the two branches that use it.
    ///
    /// CLAIMED: the template contributes no record and no event, and does so by
    /// **not existing** rather than by being planned and proven unreachable.
    ///
    /// THE GAP: this is a statement about the tree and about `P`. That the
    /// emitter no longer builds it eagerly is a source fact the reconciliation
    /// enforces indirectly — an eagerly-built template would have to be given
    /// some path, and the resource operations' trees have no `IOError` node at
    /// the root to give it.
    #[test]
    fn an_abandoned_eager_template_contributes_neither_records_nor_allocation() {
        use ken_host::HostOpV1 as Op;
        use SynthesizedAggregateNode as N;
        use SynthesizedAggregateRoot::HostResultError as ERR;

        let (plan, _, _) = d7_seat_fixture(Op::FsWriteAt, d7_three_operands());
        for operation in [
            Op::FsHandleMetadata,
            Op::ResourceRelease,
            Op::BufferAllocate,
            Op::BufferFreeze,
            Op::FsReadAt,
            Op::FsWriteAt,
        ] {
            let root = host_effect_recipe_tree(operation).node(ERR);
            assert!(
                !matches!(root, N::Dynamic(SynthesizedDynamicSet::IoErrors)),
                "{operation:?} builds its own surface error, so the eager \
                 template is abandoned and must not be at its error root"
            );
            assert!(
                flatten_allocation_reachable_uses(&plan, operation)
                    .iter()
                    .all(|semantic_use| {
                        semantic_use.path != SynthesizedAggregatePath::root(ERR)
                    }),
                "{operation:?} plans a record at the error root, which is the \
                 abandoned template's position"
            );
        }

        // The positive control: the operations that DO use the generic template
        // have it exactly where the measurement put it. Without this, the rows
        // above would pass for an implementation that never emits an `IOError`
        // set at all.
        assert!(
            matches!(
                host_effect_recipe_tree(Op::ConsoleWrite).node(ERR),
                N::Dynamic(SynthesizedDynamicSet::IoErrors)
            ),
            "`ConsoleWrite`'s whole error value IS the generic template"
        );
        let file_children = match host_effect_recipe_tree(Op::FsReadFile).node(ERR) {
            N::Fixed { children, .. } => children,
            other => panic!("`FsReadFile`'s error root is `FileError`, got {other:?}"),
        };
        assert!(
            matches!(
                file_children[2],
                N::Dynamic(SynthesizedDynamicSet::IoErrors)
            ),
            "`FileError` field 2 IS the generic template"
        );
    }
    /// **A record's lookup key includes its PATH, not only its role.**
    ///
    /// MEASURED: at a real `FsWriteAt` seat, `ResourceKindFsHandle` resolves at
    /// `error.alternative(4).field(0).alternative(0)` and refuses at every
    /// other path — with the owner, seat and role held identical. The
    /// population now genuinely COLLIDES on `(owner, seat, role)`: that role
    /// has three records at one seat.
    ///
    /// CLAIMED: `synthesized_aggregate_record` matches on all four key parts,
    /// so a path-keyed population cannot silently degrade to a role-keyed one.
    ///
    /// THE GAP — worth recording because it changed under the correction. Under
    /// the earlier fixed-only population this row had to be driven by a
    /// hand-built key, because no two records shared `(owner, seat, role)` and
    /// dropping the path from the lookup left the suite green. With every
    /// alternative interned, the collision is real and the production
    /// population itself discriminates.
    #[test]
    fn a_records_lookup_key_includes_its_path_not_only_its_role() {
        use SynthesizedAggregateRoot::{HostResultError as ERR, HostResultOk as OK};
        use SynthesizedConstructorRole::Fixed;
        use SynthesizedFixedConstructorRole as R;

        let (plan, seat, owner) =
            d7_seat_fixture(ken_host::HostOpV1::FsWriteAt, d7_three_operands());
        let err = SynthesizedAggregatePath::root(ERR);

        // The real collision: one role, one seat, three records.
        let colliding = [
            err.alternative(4).field(0).alternative(0),
            err.alternative(5).field(0).alternative(0),
            err.alternative(5).field(1).alternative(0),
        ];
        let resolved = colliding
            .iter()
            .map(|path| {
                plan.synthesized_aggregate_occurrence(
                    owner,
                    seat,
                    path,
                    Fixed(R::ResourceKindFsHandle),
                )
                .expect("each of the three uses has its own record")
            })
            .collect::<BTreeSet<_>>();
        assert_eq!(
            resolved.len(),
            3,
            "one role at one seat resolves to three DIFFERENT occurrences, which \
             is only possible if the path is in the key"
        );

        // And paths that name no node refuse rather than falling back.
        for wrong in [
            err.alternative(4).field(0).alternative(7),
            err.clone(),
            SynthesizedAggregatePath::root(OK),
        ] {
            assert!(
                plan.synthesized_aggregate_occurrence(
                    owner,
                    seat,
                    &wrong,
                    Fixed(R::ResourceKindFsHandle)
                )
                .is_err(),
                "{wrong:?} must not resolve; owner, seat and role are identical, \
                 so only the path can refuse it"
            );
        }

        // The role is still part of the key too: the right path with the wrong
        // role refuses. Without this, the rows above would pass for a lookup
        // that matched on the path alone.
        assert!(
            plan.synthesized_aggregate_occurrence(owner, seat, &colliding[0], Fixed(R::Wrote))
                .is_err(),
            "the right path with the wrong role must refuse"
        );
    }
    /// **The PLANNER owns the alternative population, count included.**
    ///
    /// MEASURED: at a real `FsWriteAt` seat the resource surface reports twelve
    /// ordered roles, `ResourceKind` reports its two, and a reachable `IOError`
    /// set reports the whole closed inventory. A path that names a constructor,
    /// an `IOError` alternative, or nothing at all is refused rather than
    /// answering an empty population.
    ///
    /// CLAIMED: an emitter's alternative vector can be compared for EQUALITY
    /// against this, so a truncated set is caught at construction.
    ///
    /// THE GAP — this is the correction's subject, so it is worth stating what
    /// the previous spelling did. It iterated the emitter's own vector and
    /// resolved each position, which rejects an EXTRA alternative (its path
    /// does not exist) but accepts a MISSING final one, because a prefix agrees
    /// with every position it has. The empty vector agreed with everything.
    ///
    /// ⛔ The gap statement that stood here added that a whole-pass
    /// `image(R) = P` closeout *"would eventually surface the unused records"*.
    /// It would not, and there is no such closeout: `P` is an authorization
    /// population, the whole-pass close states `image(R) ⊆ P`, and a planned
    /// record no event related is lawful. A truncated emitter and a lawfully
    /// unused record are the same shape at the ledger, so this boundary has to
    /// establish the equality itself rather than borrow it from a later pass.
    ///
    /// ⚠ The refusal on an empty population is what makes the count usable: a
    /// zero-length expectation would make the emitter's own emptiness agree.
    #[test]
    fn the_planner_owns_the_ordered_alternative_population() {
        use SynthesizedAggregateRoot::{HostResultError as ERR, HostResultOk as OK};
        use SynthesizedConstructorRole::Fixed;
        use SynthesizedFixedConstructorRole as R;

        let (plan, seat, _) = d7_seat_fixture(ken_host::HostOpV1::FsWriteAt, d7_three_operands());
        let err = SynthesizedAggregatePath::root(ERR);

        assert_eq!(
            plan.synthesized_dynamic_alternatives(seat, &err)
                .expect("the error root is the resource surface"),
            vec![
                Fixed(R::ResourceHostIo),
                Fixed(R::ResourceClosed),
                Fixed(R::ResourceMalformed),
                Fixed(R::ResourceRightNotHeld),
                Fixed(R::ResourceReleaseFailed),
                Fixed(R::ResourceKindMismatch),
                Fixed(R::ResourceBufferLimit),
                Fixed(R::ResourceAllocationFailed),
                Fixed(R::ResourceInvalidOffset),
                Fixed(R::ResourceInvalidBounds),
                Fixed(R::ResourceNoProgress),
                Fixed(R::ResourceMappingLimit),
            ],
            "the surface population is ordered and closed, and its COUNT is the \
             planner's rather than whatever the emitter built"
        );

        assert_eq!(
            plan.synthesized_dynamic_alternatives(seat, &err.alternative(4).field(0))
                .expect("`ResourceReleaseFailed` field 0 is the `ResourceKind` set"),
            vec![
                Fixed(R::ResourceKindFsHandle),
                Fixed(R::ResourceKindBuffer),
                Fixed(R::ResourceKindMapping),
                Fixed(R::ResourceKindSpawnPlan),
                Fixed(R::ResourceKindChildProcess),
                Fixed(R::ResourceKindPipeRead),
                Fixed(R::ResourceKindPipeWrite),
                Fixed(R::ResourceKindSocketListener),
                Fixed(R::ResourceKindSocketStream),
                Fixed(R::ResourceKindSocketDatagram),
                Fixed(R::ResourceKindReadinessSet),
                Fixed(R::ResourceKindEventCounter),
                Fixed(R::ResourceKindMonotonicTimer),
                Fixed(R::ResourceKindSignalClaim),
            ],
        );

        let roles = plan.semantic.synthesized_io_error_roles().to_vec();
        assert!(roles.len() > 1, "the closed inventory must be non-trivial");
        assert_eq!(
            plan.synthesized_dynamic_alternatives(seat, &err.alternative(0).field(0))
                .expect("`ResourceHostIo` field 0 is a reachable IOError set"),
            roles
                .iter()
                .map(|role| SynthesizedConstructorRole::IoError(*role))
                .collect::<Vec<_>>(),
            "a reachable IOError set reports its whole closed inventory"
        );

        // ⛔ Every non-set path REFUSES rather than reporting an empty
        // population. An empty expectation would make an emitter's own
        // emptiness agree, which is the failure this row exists to exclude.
        for wrong in [
            err.alternative(4),                          // a constructor
            err.alternative(4).field(1),                 // a constructor
            err.alternative(0).field(0).alternative(0),  // an IOError ALTERNATIVE
            err.alternative(12),                         // no node at all
            SynthesizedAggregatePath::root(OK),          // `Wrote`, a constructor
        ] {
            assert!(
                plan.synthesized_dynamic_alternatives(seat, &wrong).is_err(),
                "{wrong:?} does not name an alternative set and must refuse, not \
                 report an empty population"
            );
        }
    }
    /// **A lawful non-dynamic root and a FAILED lookup are different answers.**
    ///
    /// MEASURED: at a real `FsWriteAt` seat the error root reports a population
    /// and the `ok` root — `Wrote`, a constructor — reports `Ok(None)`. At an
    /// `FsReadFile` seat the `ok` root is `Absent` and also reports `Ok(None)`.
    /// A seat that is not an `Effect` occurrence, and a path that leaves the
    /// tree or names an `IOError` position outside the closed inventory, each
    /// report `Err`.
    ///
    /// CLAIMED: absence is typed apart from failure, so a caller cannot act on
    /// "the planner plans no set here" when what actually happened is that the
    /// question could not be answered.
    ///
    /// THE GAP — and it is the reason this row exists. The root reconciliation
    /// wrote `.ok()` on this query, which merged every failure into absence: a
    /// non-dynamic emitted root then matched the absent case and was accepted,
    /// a missing-authority default inside a function whose stated contract is
    /// that neither direction may be defaulted. **No shape or truncation
    /// mutation can find that**, because both keep the lookup working — which
    /// is why the five root mutations were all green against it. The
    /// distinguishing evidence is exactly the two halves below, and the
    /// positive half matters as much as the negative: without it, the
    /// correction would be satisfied by making every non-dynamic root fail.
    #[test]
    fn a_lawful_non_dynamic_root_is_not_a_failed_lookup() {
        use SynthesizedAggregateRoot::{HostResultError as ERR, HostResultOk as OK};

        let (plan, seat, _) = d7_seat_fixture(ken_host::HostOpV1::FsWriteAt, d7_three_operands());
        let err = SynthesizedAggregatePath::root(ERR);
        let ok = SynthesizedAggregatePath::root(OK);

        // Dynamic root: a nonempty population. Its exact ordered inventory is
        // pinned by `the_planner_owns_the_ordered_alternative_population`.
        assert!(
            !plan
                .synthesized_root_alternative_population(seat, &err)
                .expect("the error root resolves")
                .expect("the error root is the resource surface")
                .is_empty()
        );

        // ⭐ LAWFULLY non-dynamic: `Wrote` is a constructor, so the answer is a
        // resolved absence rather than a failure.
        assert_eq!(
            plan.synthesized_root_alternative_population(seat, &ok)
                .expect("the ok root resolves lawfully"),
            None,
            "a constructor root is a resolved non-set, not a failed lookup"
        );

        // The same for an arm that builds no aggregate at all.
        let (absent_plan, absent_seat, _) = d7_seat_fixture(
            ken_host::HostOpV1::FsReadFile,
            vec![RuntimeExpr::Value(RuntimeValue::Int(1.into()))],
        );
        assert_eq!(
            absent_plan
                .synthesized_root_alternative_population(
                    absent_seat,
                    &SynthesizedAggregatePath::root(OK)
                )
                .expect("an absent ok arm resolves lawfully"),
            None,
            "`FsReadFile`'s `ok` builds no aggregate, which is still a RESOLVED \
             answer"
        );

        // ⛔ And every way the question can fail to be answerable stays `Err`.
        let non_effect = plan
            .source_occurrences
            .iter()
            .flatten()
            .find(|occurrence| !matches!(occurrence.expr, RuntimeExpr::Effect { .. }))
            .expect("the fixture has a non-effect occurrence")
            .static_origin;
        assert!(
            plan.synthesized_root_alternative_population(non_effect, &err)
                .is_err(),
            "a seat that is not a host effect cannot answer, and must not read \
             as a root with no planned set"
        );
        assert!(
            plan.synthesized_root_alternative_population(
                StaticOriginId(u32::MAX),
                &err
            )
            .is_err(),
            "an origin outside the occurrence population must fail, not resolve \
             to an absence"
        );
        assert!(
            plan.synthesized_root_alternative_population(seat, &err.alternative(12))
                .is_err(),
            "a path that leaves the tree must fail, not resolve to an absence"
        );
        let inventory = plan.semantic.synthesized_io_error_roles().len();
        assert!(
            plan.synthesized_root_alternative_population(
                seat,
                &err.alternative(0).field(0).alternative(
                    u32::try_from(inventory).expect("the inventory fits")
                )
            )
            .is_err(),
            "an IOError position outside the closed inventory must fail, not \
             resolve to an absence"
        );
    }
    #[test]
    fn substrate_same_shape_aggregates_keep_distinct_lifetimes() {
        let wrapper = |child| RuntimeExpr::Construct {
            constructor: "ctor:fixture::Substrate::Wrapper".to_string(),
            args: vec![child],
        };
        let expr = RuntimeExpr::Record {
            fields: vec![
                ("persistent".to_string(), wrapper(unit())),
                (
                    "activation".to_string(),
                    wrapper(RuntimeExpr::LexicalClosure {
                        captures: Vec::new(),
                        params: vec!["x".to_string()],
                        body: Box::new(unit()),
                    }),
                ),
            ],
        };
        let plan = plan_static_transition_graph(&expr, &BTreeMap::new()).expect("plans");
        let wrappers = plan
            .occurrence_authorities
            .iter()
            .filter(|record| {
                matches!(
                    plan.planned_occurrence_expr(record.origin),
                    Ok(RuntimeExpr::Construct { constructor, .. })
                        if constructor == "ctor:fixture::Substrate::Wrapper"
                )
            })
            .collect::<Vec<_>>();
        assert_eq!(wrappers.len(), 2);
        assert_ne!(wrappers[0].origin, wrappers[1].origin);
        assert_eq!(
            plan.constructor_symbol_identity(wrappers[0].origin)
                .unwrap(),
            plan.constructor_symbol_identity(wrappers[1].origin)
                .unwrap()
        );
        assert_eq!(
            wrappers
                .iter()
                .map(|record| record.lifetime)
                .collect::<BTreeSet<_>>(),
            BTreeSet::from([
                PlannedReferentLifetime::Persistent,
                PlannedReferentLifetime::ActivationOwned,
            ])
        );
    }













    /// A host-result constructor emitted from a specialization's selected body
    /// receives the exact owner the consumer binds while lowering that body.
    ///
    /// Promise class: durable invariant. The fixture is discriminating because
    /// no generated continuation context contains the effect seat: the retired
    /// context-containment proxy omits the specialization owner while the real
    /// lowered-unit body contains it.
    #[test]
    fn non_inline_host_effect_records_equal_their_actual_emission_owner_set() {
        let expression = super::super::tests::contspec_parameter_match(RuntimeExpr::Effect {
            bracket_acquire: None,
            family: "FS".to_string(),
            operation: ken_host::HostOpV1::FsReadFile,
            capability: None,
            args: vec![unit()],
        });
        let plan = plan_static_transition_graph(&expression, &BTreeMap::new())
            .expect("the host-effect specialization fixture plans");
        let seat = plan
            .source_occurrences
            .iter()
            .flatten()
            .find(|occurrence| matches!(occurrence.expr, RuntimeExpr::Effect { .. }))
            .expect("the fixture has one effect seat")
            .static_origin;
        let units = plan.continuation_units().expect("the plan exposes its units");
        assert_eq!(
            units.len(),
            1,
            "the fixture must have one exact specialization owner"
        );
        let specialization = ContinuationEmissionOwner::Specialization(units[0].id());
        let selected_body = plan
            .semantic
            .child_origin(
                units[0].continuation_origin(),
                1 + units[0].producer_alternative() as usize,
            )
            .expect("the selected case body has a planned origin");
        assert!(
            super::super::occurrence_subtree_contains(&plan, selected_body, seat)
                .expect("the selected body subtree is valid"),
            "positive control: the body lowered under the specialization must contain the seat"
        );
        assert!(
            plan.continuation_contexts.iter().all(|context| {
                context.enclosing_specialization != units[0].id()
                    || !super::super::occurrence_subtree_contains(
                        &plan,
                        context.worker_body_origin,
                        seat,
                    )
                    .expect("the context subtree is valid")
            }),
            "negative discriminator: the context-containment proxy must omit this real emission"
        );

        let path = SynthesizedAggregatePath::root(
            SynthesizedAggregateRoot::HostResultError,
        )
        .field(0);
        let actual = plan
            .aggregate_ownership
            .iter()
            .filter_map(|record| match &record.producer {
                AggregateOccurrenceProducer::SynthesizedUse {
                    owner,
                    seat: record_seat,
                    path: record_path,
                    role: SynthesizedAggregateRole::Constructor(
                        SynthesizedConstructorRole::Fixed(
                            SynthesizedFixedConstructorRole::FileOperationRead,
                        ),
                    ),
                } if *record_seat == seat && record_path == &path => Some(*owner),
                AggregateOccurrenceProducer::Source(_)
                | AggregateOccurrenceProducer::SynthesizedUse { .. } => None,
            })
            .collect::<BTreeSet<_>>();
        let predeclared = ContinuationEmissionOwner::Predeclared(
            plan.semantic
                .function_owner(seat)
                .expect("the seat owner resolves")
                .expect("the seat belongs to a predeclared unit"),
        );
        assert_eq!(
            actual,
            BTreeSet::from([predeclared, specialization]),
            "the FileOperationRead record owners must equal the ordinary and specialization \
             bodies that actually emit this seat"
        );
    }

    /// Unit-boundary environments are inline at their source-constructor seat.
    /// Therefore the same selected-body authority used for host-result
    /// constructors is both necessary and sufficient for this sibling role.
    ///
    /// Promise class: durable invariant. Placing the producer inside a selected
    /// specialization body exercises the owner axis that a root-only UBE
    /// fixture cannot distinguish.
    #[test]
    fn unit_boundary_environment_uses_the_same_inline_emission_authority() {
        let body = RuntimeExpr::Call {
            callee: Box::new(RuntimeExpr::LexicalClosure {
                captures: Vec::new(),
                params: vec!["value".to_string()],
                body: Box::new(RuntimeExpr::Var(0)),
            }),
            args: vec![RuntimeExpr::Construct {
                constructor: "ctor:fixture::Environment::Wrap".to_string(),
                args: vec![RuntimeExpr::LexicalClosure {
                    captures: Vec::new(),
                    params: vec!["unit".to_string()],
                    body: Box::new(unit()),
                }],
            }],
        };
        let expression = super::super::tests::contspec_parameter_match(body);
        let plan = plan_static_transition_graph(&expression, &BTreeMap::new())
            .expect("the UBE specialization fixture plans");
        let producer = plan
            .source_occurrences
            .iter()
            .flatten()
            .find_map(|occurrence| match occurrence.expr {
                RuntimeExpr::Construct { args, .. }
                    if matches!(args.as_slice(), [RuntimeExpr::LexicalClosure { .. }]) =>
                {
                    Some(occurrence.static_origin)
                }
                _ => None,
            })
            .expect("the fixture has one UBE producer seat");
        let units = plan.continuation_units().expect("the plan exposes its units");
        assert_eq!(units.len(), 1, "the fixture has one specialization");
        let specialization = ContinuationEmissionOwner::Specialization(units[0].id());
        let path = SynthesizedAggregatePath::root(
            SynthesizedAggregateRoot::UnitBoundaryEnvironment,
        )
        .field(0);
        let actual = plan
            .aggregate_ownership
            .iter()
            .filter_map(|record| match &record.producer {
                AggregateOccurrenceProducer::SynthesizedUse {
                    owner,
                    seat,
                    path: record_path,
                    role: SynthesizedAggregateRole::UnitBoundaryEnvironment,
                } if *seat == producer && record_path == &path => Some(*owner),
                AggregateOccurrenceProducer::Source(_)
                | AggregateOccurrenceProducer::SynthesizedUse { .. } => None,
            })
            .collect::<BTreeSet<_>>();
        let predeclared = ContinuationEmissionOwner::Predeclared(
            plan.semantic
                .function_owner(producer)
                .expect("the producer owner resolves")
                .expect("the producer belongs to a predeclared unit"),
        );
        assert_eq!(
            actual,
            BTreeSet::from([predeclared, specialization]),
            "the UBE record owners must equal the bodies that lower its source producer inline"
        );
    }

    /// Every operation whose tree this module states.
    pub(super) fn measured_tree_operations() -> Vec<ken_host::HostOpV1> {
        use ken_host::HostOpV1 as Op;
        vec![
            Op::ConsoleIsTerminal,
            Op::ConsoleRead,
            Op::ConsoleWrite,
            Op::ConsoleFlush,
            Op::ClockWallNow,
            Op::FsReadFile,
            Op::FsOpen,
            Op::FsOpenStandardStream,
            Op::FsWriteFile,
            Op::FsAppendFile,
            Op::FsMetadata,
            Op::FsReadLink,
            Op::FsOpenDirectory,
            Op::FsReadDirectoryBatch,
            Op::FsCreateDirectory,
            Op::FsRemoveFile,
            Op::FsRemoveDirectory,
            Op::FsRename,
            Op::FsChangeMode,
            Op::FsCreateSymbolicLink,
            Op::FsCreateHardLink,
            Op::FsSetTimes,
            Op::FsChangeOwner,
            Op::FsEnterDirectory,
            Op::BufferAllocate,
            Op::BufferFreeze,
            Op::FsHandleMetadata,
            Op::ResourceRelease,
            Op::FsReadAt,
            Op::FsWriteAt,
        ]
    }

    /// Every node in both of an operation's trees, in no particular order.
    pub(super) fn every_tree_node(operation: ken_host::HostOpV1) -> Vec<SynthesizedAggregateNode> {
        let tree = host_effect_recipe_tree(operation);
        let mut nodes = Vec::new();
        for root in [
            SynthesizedAggregateRoot::HostResultError,
            SynthesizedAggregateRoot::HostResultOk,
        ] {
            walk_tree_with_paths(
                tree.node(root),
                &SynthesizedAggregatePath::root(root),
                &mut |node, _| nodes.push(node),
            );
        }
        nodes
    }

    /// Visit every node of a tree with the path that reaches it.
    pub(super) fn walk_tree_with_paths(
        node: SynthesizedAggregateNode,
        path: &SynthesizedAggregatePath,
        visit: &mut dyn FnMut(SynthesizedAggregateNode, &SynthesizedAggregatePath),
    ) {
        visit(node, path);
        match node {
            SynthesizedAggregateNode::Fixed { children, .. } => {
                for (position, child) in children.iter().enumerate() {
                    walk_tree_with_paths(*child, &path.field(position as u32), visit);
                }
            }
            SynthesizedAggregateNode::Dynamic(SynthesizedDynamicSet::Alternatives(
                alternatives,
            )) => {
                for (position, alternative) in alternatives.iter().enumerate() {
                    walk_tree_with_paths(
                        *alternative,
                        &path.alternative(position as u32),
                        visit,
                    );
                }
            }
            SynthesizedAggregateNode::Dynamic(SynthesizedDynamicSet::IoErrors)
            | SynthesizedAggregateNode::Scalar { .. }
            | SynthesizedAggregateNode::SiteOperand(_)
            | SynthesizedAggregateNode::HostResponseReferent { .. }
            | SynthesizedAggregateNode::ReplyMintedResource
            | SynthesizedAggregateNode::ReplyMintedCapability
            | SynthesizedAggregateNode::RepeatedAggregateLink { .. }
            // A leaf, and never in a host-effect recipe tree, which is what
            // this walker is pointed at.
            | SynthesizedAggregateNode::WorkerCaptureOperand(_)
            | SynthesizedAggregateNode::CheckedIhEntryInput { .. }
            | SynthesizedAggregateNode::Absent => {}
        }
    }
}

#[cfg(test)]
mod checked_ih_captured_env_schema {
    use super::super::continuations::{set_envelope_defect, EnvelopeDefect};
    use super::super::tests::{substrate_constructor, unit};
    use super::*;
    use crate::cranelift_backend::planning::static_transition::plan_static_transition_graph;
    use crate::RuntimeValue;
    use std::collections::{BTreeMap, BTreeSet};

    fn checked_ih_records<'plan>(
        plan: &'plan StaticTransitionPlan<'_>,
    ) -> Vec<&'plan PlannedAggregateOwnership> {
        plan.aggregate_ownership
            .iter()
            .filter(|record| {
                matches!(
                    record.producer,
                    AggregateOccurrenceProducer::SynthesizedUse {
                        role: SynthesizedAggregateRole::CheckedIhCapturedEnvironment,
                        ..
                    }
                )
            })
            .collect()
    }

    fn record_key(
        record: &PlannedAggregateOwnership,
    ) -> (ContinuationEmissionOwner, StaticOriginId) {
        match record.producer {
            AggregateOccurrenceProducer::SynthesizedUse { owner, seat, .. } => (owner, seat),
            _ => unreachable!("checked_ih_records filters on SynthesizedUse"),
        }
    }

    fn record_seat(record: &PlannedAggregateOwnership) -> StaticOriginId {
        record_key(record).1
    }

    /// The retired context-subtree proxy, retained only as the negative oracle
    /// proving the force relation does not accidentally collapse back onto it.
    fn legacy_context_containment_owners(
        plan: &StaticTransitionPlan<'_>,
        seat: StaticOriginId,
    ) -> BTreeSet<ContinuationEmissionOwner> {
        let mut owners = BTreeSet::new();
        if let Some(predeclared) = plan
            .semantic
            .function_owner(seat)
            .expect("the seat owner resolves")
        {
            owners.insert(ContinuationEmissionOwner::Predeclared(predeclared));
        }
        for context in &plan.continuation_contexts {
            if super::super::occurrence_subtree_contains(
                plan,
                context.worker_body_origin,
                seat,
            )
            .expect("the context subtree is valid")
            {
                owners.insert(ContinuationEmissionOwner::Specialization(
                    context.enclosing_specialization,
                ));
            }
        }
        owners
    }

    /// The ruled force-edge population, derived directly from continuation
    /// units rather than through `checked_ih_force_emissions`.
    fn authoritative_force_edges(
        plan: &StaticTransitionPlan<'_>,
    ) -> BTreeSet<(ContinuationEmissionOwner, StaticOriginId)> {
        let mut edges = BTreeSet::new();
        for unit in plan.continuation_units().expect("the plan exposes its units") {
            let Some(envelope) = unit
                .ruled_ordinary_envelope()
                .expect("no fixture here has a malformed envelope")
            else {
                continue;
            };
            let seats = envelope
                .iter()
                .filter_map(|role| match role {
                    ContinuationOrdinaryEnvelopeRole::WorkerCapture {
                        closure_origin,
                        source: ContinuationWorkerCaptureSource::Lexical(_),
                        ..
                    } => Some(*closure_origin),
                    ContinuationOrdinaryEnvelopeRole::NonrecursiveConstructorField { .. }
                    | ContinuationOrdinaryEnvelopeRole::WorkerCapture {
                        source: ContinuationWorkerCaptureSource::Seed
                            | ContinuationWorkerCaptureSource::StaticArgumentRun { .. },
                        ..
                    } => None,
                })
                .collect::<BTreeSet<_>>();
            if let Some(seat) = seats.iter().next().filter(|_| seats.len() == 1) {
                edges.insert((
                    ContinuationEmissionOwner::Specialization(unit.id()),
                    *seat,
                ));
            }
        }
        edges
    }

    /// **The ORACLE: the planner's own `WorkerCapture` roles, read directly.**
    ///
    /// ⛔ This deliberately does NOT call `checked_ih_coordinate_run`. That
    /// function and the issuance loop are the SUBJECTS here; comparing a record
    /// to the predicate that produced it is circular and stays green under any
    /// change they make together. The authority is the ruled ordered-worker
    /// envelope, so this reads the roles and rebuilds what the record is
    /// supposed to say from them.
    fn authoritative_runs(
        plan: &StaticTransitionPlan<'_>,
    ) -> BTreeMap<StaticOriginId, Vec<(u32, StaticOriginId)>> {
        let mut runs = BTreeMap::new();
        for unit in plan.continuation_units().expect("the plan exposes its units") {
            let Some(envelope) = unit
                .ruled_ordinary_envelope()
                .expect("no fixture here has a malformed envelope")
            else {
                continue;
            };
            let mut seat = None;
            let mut run = Vec::new();
            for role in &envelope {
                let ContinuationOrdinaryEnvelopeRole::WorkerCapture {
                    ordinal,
                    closure_origin,
                    source,
                    ..
                } = role
                else {
                    continue;
                };
                let ContinuationWorkerCaptureSource::Lexical(sourced) = source else {
                    continue;
                };
                seat = Some(*closure_origin);
                run.push((*ordinal, *sourced));
            }
            if let Some(seat) = seat {
                if !run.is_empty() {
                    runs.insert(seat, run);
                }
            }
        }
        runs
    }

    fn plan_of(expr: RuntimeExpr) -> StaticTransitionPlan<'static> {
        let expr = Box::leak(Box::new(expr));
        plan_static_transition_graph(expr, &BTreeMap::new()).expect("the fixture plans")
    }

    /// **The half of the option-(c) control that this instrument can honestly
    /// carry: plan construction still succeeds.**
    ///
    /// The fixture contains a unit that has worker captures and no ruled
    /// ordered-worker envelope. Propagating that precondition failure (option
    /// (a)) fails plan construction for a program that is compile-valid, so this
    /// `expect` is what reds under (a).
    ///
    /// LIMIT, stated rather than implied: the out-of-domain unit is NOT
    /// observable through `continuation_units()` on the FINISHED plan, so a test
    /// cannot assert "this seat received no record" about it from here. The
    /// anti-(b) evidence is carried by the set-equality test below, not by this
    /// fixture. A control that cannot see the case it names is worth less than
    /// saying so.
    #[test]
    fn a_program_with_an_envelope_less_captured_unit_still_plans() {
        let plan = plan_of(
            super::super::continuations::tests::contspec_multiple_worker_captures_fixture(),
        );
        for record in checked_ih_records(&plan) {
            assert!(
                !record.children.is_empty(),
                "a checked-IH record is issued only for a unit with a coordinate run, so it \
                 can never carry an empty child run"
            );
        }
    }

    /// Membership EQUALS coordinate-existence, as SETS of seats.
    ///
    /// ⛔ This asserted `issued.len() == expected` and was green while a seat
    /// was substituted for a different one -- a cardinality check cannot see a
    /// swap, only a count change. Set equality names both directions at once:
    /// an admitted unit with no run appears in `issued` and not `expected`, and
    /// a dropped in-domain unit appears in `expected` and not `issued`.
    #[test]
    fn the_issued_seats_are_exactly_the_seats_with_a_coordinate_run() {
        for fixture in [
            super::super::continuations::tests::contspec_multiple_worker_captures_fixture(),
            super::super::continuations::tests::contspec_activation_owned_worker_captures_fixture(
            ),
            super::super::continuations::tests::contspec_capture_free_worker_fixture(),
        ] {
            let plan = plan_of(fixture);
            let expected: BTreeSet<StaticOriginId> =
                authoritative_runs(&plan).keys().copied().collect();
            let issued: BTreeSet<StaticOriginId> = checked_ih_records(&plan)
                .iter()
                .map(|record| record_seat(record))
                .collect();
            assert_eq!(
                issued, expected,
                "the issued seats must be exactly the seats the authoritative envelope roles \
                 admit -- as a set, not as a count"
            );
        }
    }

    /// The record's ordered `(position, origin)` run equals the authoritative
    /// role sequence, pairs kept together.
    ///
    /// ⛔ The gap this closes: nothing pinned the ci<->oi ASSOCIATION. Reversing
    /// the source column alone left every count, every ordinal and every
    /// membership check satisfied, because each was true of a projection of the
    /// run rather than of the run. Comparing the ordered pair vector refutes a
    /// permutation of either column independently, a drop, and a duplicate.
    #[test]
    fn each_records_ordered_run_matches_the_authoritative_roles() {
        for fixture in [
            super::super::continuations::tests::contspec_multiple_worker_captures_fixture(),
            super::super::continuations::tests::contspec_activation_owned_worker_captures_fixture(
            ),
            super::super::tests::contspec_nested_fixture(),
        ] {
            let plan = plan_of(fixture);
            let runs = authoritative_runs(&plan);
            let records = checked_ih_records(&plan);
            assert!(
                !records.is_empty(),
                "this fixture must issue at least one record or the comparison below is vacuous"
            );
            for record in records {
                let seat = record_seat(record);
                let expected = runs
                    .get(&seat)
                    .expect("every issued seat has an authoritative run");
                let actual: Vec<(u32, StaticOriginId)> = record
                    .children
                    .iter()
                    .map(|child| {
                        (
                            child.position,
                            child
                                .origin
                                .expect("every checked-IH child names its source occurrence"),
                        )
                    })
                    .collect();
                assert_eq!(
                    actual, *expected,
                    "seat {seat:?}: the record's ordered (position, origin) run must equal the \
                     ruled envelope's WorkerCapture sequence"
                );
            }
        }
    }

    /// The producer key is the exact FORCE edge, not the containment proxy.
    ///
    /// The nested fixture supplies the discriminating pair: at least one
    /// generated context contains another worker closure but does not force
    /// that closure. The force pair receives a record; the containment-only
    /// pair must not. Set equality also proves no real force edge was omitted.
    #[test]
    fn records_are_keyed_by_exact_force_edges_not_containment() {
        let plan = plan_of(super::super::tests::contspec_nested_fixture());
        let forced = authoritative_force_edges(&plan);
        let actual = checked_ih_records(&plan)
            .into_iter()
            .map(record_key)
            .collect::<BTreeSet<_>>();
        assert!(!forced.is_empty(), "the fixture must carry real force edges");
        assert_eq!(actual, forced, "record keys must equal the force edges");

        let mut containment_only = BTreeSet::new();
        for (_, seat) in &forced {
            for owner in legacy_context_containment_owners(&plan, *seat) {
                if !forced.contains(&(owner, *seat)) {
                    containment_only.insert((owner, *seat));
                }
            }
        }
        assert!(
            !containment_only.is_empty(),
            "the fixture must contain a worker seat under an owner that does not force it, or \
             force and containment are degenerate and the negative arm proves nothing"
        );
        assert!(
            actual.is_disjoint(&containment_only),
            "a contained-but-not-forced owner must not receive checked-env authority"
        );
    }

    /// A force owner cannot borrow the canonical run of another worker seat.
    #[test]
    fn capture_origin_rejects_a_force_owner_paired_with_the_wrong_seat() {
        let plan = plan_of(super::super::tests::contspec_nested_fixture());
        let edges = authoritative_force_edges(&plan).into_iter().collect::<Vec<_>>();
        let (owner, seat) = *edges.first().expect("the fixture has a force edge");
        let wrong_seat = edges
            .iter()
            .map(|(_, seat)| *seat)
            .find(|candidate| *candidate != seat)
            .expect("the fixture has a second, distinct forced worker seat");
        let refusal = plan
            .checked_ih_capture_origin(owner, wrong_seat, 0)
            .expect_err("a force owner has authority only for the exact worker seat it forces");
        assert!(
            format!("{refusal:?}").contains(
                "no checked-IH captured-environment record is planned for this owner and seat"
            ),
            "the wrong owner-seat pair must reach the exact authority refusal: {refusal:?}"
        );
    }

    /// The escaping arm, on a run that carries BOTH lifetimes at once.
    ///
    /// ⛔ Every earlier control ran on a fixture whose captures were `unit()`,
    /// so every child was `Persistent` and the record was `PersistentGround`.
    /// A hard-coded `Persistent` would have passed all of them. This fixture
    /// alternates `Effect` (activation-owned) and `unit()` captures, so a
    /// constant in EITHER direction reds: the record must say two different
    /// things about two of its own children.
    #[test]
    fn a_mixed_run_carries_the_per_capture_lifetime_and_the_escaping_meet() {
        let plan = plan_of(
            super::super::continuations::tests::contspec_activation_owned_worker_captures_fixture(),
        );
        let records = checked_ih_records(&plan);
        assert_eq!(records.len(), 1, "the fixture has one checked-IH seat");
        let record = records[0];
        assert_eq!(
            record.children.len(),
            9,
            "the fixture declares nine captures"
        );
        for (position, child) in record.children.iter().enumerate() {
            // Independent oracle: the FIXTURE decides which captures are
            // effects, and the occurrence plane rules `Effect` activation-owned
            // and `unit()` persistent. Neither half is read back from the code
            // under test.
            let expected = if position % 2 == 0 {
                PlannedReferentLifetime::ActivationOwned
            } else {
                PlannedReferentLifetime::Persistent
            };
            assert_eq!(
                child.lifetime, expected,
                "capture {position} of the mixed run"
            );
        }
        assert_eq!(
            record.meet,
            PlannedReferentLifetime::ActivationOwned,
            "a run with an escaping member meets at the escaping lifetime"
        );
        assert_eq!(
            record.allocation,
            PlannedAggregateAllocation::InvocationAggregate,
            "an escaping meet allocates in the invocation arena"
        );
    }

    /// The real `UnitBoundaryEnvironment` producer shape: a `Call` whose
    /// argument carries an empty-capture `LexicalClosure`.
    fn unit_boundary_environment_fixture() -> RuntimeExpr {
        RuntimeExpr::Call {
            callee: Box::new(RuntimeExpr::LexicalClosure {
                captures: Vec::new(),
                params: vec!["value".to_string()],
                body: Box::new(RuntimeExpr::Var(0)),
            }),
            args: vec![RuntimeExpr::Construct {
                constructor: "ctor:fixture::Environment::Wrap".to_string(),
                args: vec![RuntimeExpr::LexicalClosure {
                    captures: Vec::new(),
                    params: vec!["unit".to_string()],
                    body: Box::new(RuntimeExpr::Construct {
                        constructor: "ctor:fixture::Environment::Leaf".to_string(),
                        args: Vec::new(),
                    }),
                }],
            }],
        }
    }

    fn unit_boundary_environment_records(plan: &StaticTransitionPlan<'_>) -> usize {
        plan.aggregate_ownership
            .iter()
            .filter(|record| {
                matches!(
                    record.producer,
                    AggregateOccurrenceProducer::SynthesizedUse {
                        role: SynthesizedAggregateRole::UnitBoundaryEnvironment,
                        ..
                    }
                )
            })
            .count()
    }

    /// **The negative half of the frame's discriminating pair: a program
    /// `UnitBoundaryEnvironment` ACTUALLY SERVES receives no checked-IH
    /// record.**
    ///
    /// ⛔ THE POSITIVE CONTROL IS ASSERTED FIRST, AND IT IS THE WHOLE POINT.
    /// What stood here used a merely capture-free contspec fixture and checked
    /// only that it built continuation units and got no checked-IH record. That
    /// fixture is not in the UBE population at all -- requiring a UBE record on
    /// it reds `0` against `1` -- so the absence it measured was about a program
    /// NEITHER producer serves, and the pair was half-open: it proved
    /// checked-IH fires for the nine-capture family, and never that it declines
    /// where UBE already answers. "No worker captures" is not UBE membership;
    /// UBE additionally requires this `Call` -> empty-capture `LexicalClosure`
    /// shape.
    #[test]
    fn a_unit_boundary_environment_program_receives_no_checked_ih_record() {
        let plan = plan_of(unit_boundary_environment_fixture());
        assert!(
            unit_boundary_environment_records(&plan) > 0,
            "positive control: this fixture must be one UnitBoundaryEnvironment actually \
             serves, or the checked-IH absence below is about a program neither producer \
             claims and discriminates nothing"
        );
        assert!(
            checked_ih_records(&plan).is_empty(),
            "a program UnitBoundaryEnvironment serves has no capture coordinate run, so the \
             checked-IH schema must decline it"
        );
    }

    /// A capture-free continuation unit also receives no record -- a DIFFERENT
    /// out-of-domain population from the UBE one above, and deliberately not
    /// described as that one.
    #[test]
    fn a_capture_free_continuation_unit_receives_no_checked_ih_record() {
        let plan =
            plan_of(super::super::continuations::tests::contspec_capture_free_worker_fixture());
        assert!(
            !plan
                .continuation_units()
                .expect("the plan exposes its units")
                .is_empty(),
            "the negative is vacuous unless this fixture actually builds continuation units"
        );
        assert!(
            checked_ih_records(&plan).is_empty(),
            "a capture-free unit has no coordinate run, so it receives no checked-IH record"
        );
    }

    /// **AC-SCHEMA: the record now DECLARES its positional child model.**
    ///
    /// `declared_children` is the static shape tree and says only "position i
    /// is capture word i" -- it carries no occurrence, which is what keeps it
    /// an independent authority from `children`, the per-unit occurrence
    /// carrier. The reconcile arm cross-checks one against the other; derive
    /// either from the other and that check goes vacuous.
    ///
    /// The shape is `Constructor`, not `Record`, while the ROLE stays
    /// `CheckedIhCapturedEnvironment`: shape selects the positional
    /// (`record_fields: None`) downstream path on which `field_identity: None`
    /// is legitimate, and the distinct role preserves the separation from every
    /// other synthesized use.
    #[test]
    fn the_record_declares_a_positional_child_model_for_its_arity() {
        let plan = plan_of(
            super::super::continuations::tests::contspec_activation_owned_worker_captures_fixture(),
        );
        let records = checked_ih_records(&plan);
        assert_eq!(records.len(), 1, "the fixture has one checked-IH seat");
        let record = records[0];

        assert_eq!(
            record.shape,
            PlannedAggregateShape::Constructor,
            "the captured environment takes the POSITIONAL downstream path"
        );
        let declared = record
            .declared_children.as_deref()
            .expect("a checked-IH record declares its child model");
        assert_eq!(
            declared.len(),
            record.children.len(),
            "the declared model must cover the ruled run exactly -- a shorter one would \
             describe fewer captures than the record carries"
        );
        let expected: Vec<SynthesizedAggregateNode> = (0..record.children.len() as u32)
            .map(SynthesizedAggregateNode::WorkerCaptureOperand)
            .collect();
        assert_eq!(
            declared, expected,
            "position i must declare capture word i, in order"
        );
        for child in &record.children {
            assert!(
                child.field_identity.is_none(),
                "identity is positional here; a field name would be invented"
            );
        }
    }

    /// Each served arity gets its exact positional model, and a prefix
    /// already issued remains valid after growth. Unnameable arities refuse.
    #[test]
    fn the_positional_run_serves_every_ordinal_arity_and_never_truncates() {
        let short = positional_capture_declared_children(3).expect("arity 3 is expressible");
        for arity in [0usize, 2, 64, 65, 79, 1000] {
            let run = positional_capture_declared_children(arity)
                .expect("an arity in the u32 ordinal space is expressible");
            assert_eq!(
                run.len(),
                arity,
                "the run is exactly the arity, never shorter"
            );
            assert!(run.iter().enumerate().all(|(position, node)| {
                *node == SynthesizedAggregateNode::WorkerCaptureOperand(position as u32)
            }));
        }
        assert_eq!(
            short,
            &[0u32, 1, 2].map(SynthesizedAggregateNode::WorkerCaptureOperand)[..],
            "a prefix issued before the run grew keeps its content"
        );
        #[cfg(target_pointer_width = "64")]
        assert!(
            positional_capture_declared_children(u32::MAX as usize + 1).is_err(),
            "an arity the u32 ordinal cannot name refuses rather than truncating"
        );
    }

    /// A `Seed`-sourced capture is REFUSED, not admitted and not skipped.
    ///
    /// ⛔ The run derivation errors when a capture in the ruled run has no
    /// source occurrence, and nothing exercised that arm: changing the refusal
    /// to a `continue` left the whole module green. `Closure` (symbol captures)
    /// rather than `LexicalClosure` reaches it through the natural producer.
    #[test]
    fn a_seed_sourced_capture_is_refused_rather_than_admitted() {
        let expr = Box::leak(Box::new(
            super::super::continuations::tests::contspec_seed_capture_worker_fixture(),
        ));
        let refusal = match plan_static_transition_graph(expr, &BTreeMap::new()) {
            Ok(_) => panic!(
                "a seed-sourced capture has no source occurrence, so planning must refuse \
                 rather than admit or silently skip it"
            ),
            Err(refusal) => refusal,
        };
        let rendered = format!("{refusal:?}");
        assert!(
            rendered.contains("has no source occurrence"),
            "the refusal must be the checked-IH capture-source one, not an unrelated \
             planner failure that happens to also fail: got {rendered}"
        );
    }

    /// Promise class: durable invariant. A checked-IH transport names both
    /// endpoints and references the sole force-owner record; the destination
    /// remains record-free.
    #[test]
    fn transport_edges_reference_one_force_record_and_issue_no_destination_record() {
        let plan = plan_of(super::super::tests::contspec_nested_fixture());
        let transports = &plan.checked_ih_environment_transports;
        assert!(
            !transports.is_empty(),
            "the nested fixture must contain an escaping checked-IH transport"
        );
        for transport in transports {
            let source = plan
                .aggregate_ownership
                .get(transport.source_record.0 as usize)
                .expect("the transport source record exists");
            assert!(matches!(
                source.producer,
                AggregateOccurrenceProducer::SynthesizedUse {
                    owner,
                    seat,
                    role: SynthesizedAggregateRole::CheckedIhCapturedEnvironment,
                    ..
                } if owner == transport.source_owner && seat == transport.seat
            ));
            assert!(
                source.meet <= transport.destination_lifetime,
                "the materialized environment must outlive its destination"
            );
            assert!(
                plan.aggregate_ownership.iter().all(|record| !matches!(
                    record.producer,
                    AggregateOccurrenceProducer::SynthesizedUse {
                        owner,
                        seat,
                        role: SynthesizedAggregateRole::CheckedIhCapturedEnvironment,
                        ..
                    } if owner == transport.destination_owner && seat == transport.seat
                )),
                "the transport edge, not a second destination record, authorizes the crossing"
            );
        }
    }

    /// Promise class: durable invariant. Transport selection uses the complete
    /// source/destination tuple; changing the source specialization cannot fall
    /// back to the same closure seat.
    #[test]
    fn transport_lookup_is_exact_and_has_no_seat_fallback() {
        let plan = plan_of(super::super::tests::contspec_nested_fixture());
        let transport = plan
            .checked_ih_environment_transports
            .first()
            .expect("the nested fixture has a transport");
        assert_eq!(
            plan.checked_ih_environment_transport(
                transport.destination_owner,
                transport.destination_construct_origin,
                transport.recursive_position,
                transport.source_specialization,
            )
            .expect("the exact transport lookup is valid"),
            Some(transport),
        );
        assert_eq!(
            plan.checked_ih_environment_transport(
                transport.destination_owner,
                transport.destination_construct_origin,
                transport.recursive_position,
                match transport.destination_owner {
                    ContinuationEmissionOwner::Specialization(id) => id,
                    ContinuationEmissionOwner::Predeclared(_)
                    | ContinuationEmissionOwner::ClosureArgument(_)
                    | ContinuationEmissionOwner::Fusion(_) => {
                        unreachable!("transport destinations are specializations")
                    }
                },
            )
            .expect("the wrong-source lookup is still a valid question"),
            None,
            "the destination and seat cannot authorize a transport from another source"
        );
    }

    /// Promise class: durable invariant. One plan may contain a transport
    /// destination and a transport-free producer at the same time. Selection
    /// is therefore per `(owner, producer origin)`, never plan-wide.
    #[test]
    fn transport_lookup_is_per_producer_inside_a_mixed_plan() {
        let plan = plan_of(super::super::tests::contspec_nested_fixture());
        let transport = plan
            .checked_ih_environment_transports
            .first()
            .expect("the nested fixture has a transport");
        let transport_free = plan
            .root_static_origin()
            .expect("the mixed fixture has a root producer");
        assert_ne!(
            transport_free, transport.destination_construct_origin,
            "the negative producer must be distinct from the transport destination"
        );
        assert_eq!(
            plan.checked_ih_environment_transport_at(
                transport.destination_owner,
                transport.destination_construct_origin,
            )
            .expect("the destination query is valid"),
            Some(transport),
        );
        assert_eq!(
            plan.checked_ih_environment_transport_at(
                transport.destination_owner,
                transport_free,
            )
            .expect("the transport-free producer query is valid"),
            None,
            "a plan-wide transport presence must not reroute another producer"
        );
    }

    /// Promise class: durable invariant. The environment record and call
    /// assembler state their ordered WorkerCapture run independently and meet
    /// only in the `(ordinal, source occurrence)` frame.
    #[test]
    fn transport_field_order_and_input_morphism_are_fail_closed() {
        let field_plan = plan_of(
            super::super::continuations::tests::contspec_activation_owned_worker_captures_fixture(),
        );
        let record = checked_ih_records(&field_plan)
            .into_iter()
            .find(|record| record.children.len() > 1)
            .expect("the field-order fixture has a multi-field checked-IH record");
        let (field_owner, field_seat) = record_key(record);
        let exact = record
            .children
            .iter()
            .map(|child| {
                (
                    child.position,
                    child.origin.expect("a checked-IH field names its source"),
                )
            })
            .collect::<Vec<_>>();
        assert!(
            field_plan.validate_checked_ih_capture_suffix(field_owner, field_seat, &exact)
            .expect("the exact suffix validates")
        );
        let mut reordered = exact.clone();
        reordered.reverse();
        assert!(
            field_plan.validate_checked_ih_capture_suffix(field_owner, field_seat, &reordered)
            .is_err(),
            "reordering the independently assembled call suffix must refuse"
        );

        let plan = plan_of(super::super::tests::contspec_nested_fixture());
        let transport = plan
            .checked_ih_environment_transports
            .iter()
            .find(|transport| transport.continuation_input_count() > 0)
            .expect("the nested fixture has a transport with continuation inputs");
        let source = plan
            .continuation_units()
            .expect("the plan exposes its units")
            .into_iter()
            .find(|unit| unit.id() == transport.source_specialization)
            .expect("the transport source unit exists");
        let inputs = source
            .continuation_inputs()
            .expect("the source inputs project");
        assert_eq!(inputs.len(), transport.continuation_input_count());
        for input in &inputs {
            assert!(
                plan.continuation_input_index(
                    transport, input.ordinal, input.coordinate,
                    CheckedIhTransportConsumerSeat::Assembly(source.producer_construct_origin()),
                ).is_some(),
                "every declared source input must have one destination coordinate"
            );
        }
        let first = &inputs[0];
        assert!(
            plan.continuation_input_index(
                transport, first.ordinal.wrapping_add(1), first.coordinate,
                CheckedIhTransportConsumerSeat::Assembly(source.producer_construct_origin()),
            ).is_none(),
            "a moved ordinal must not resolve by coordinate alone"
        );
    }

    /// Promise class: durable invariant.
    ///
    /// MEASURED: the production exactness predicate accepts one paired body and
    /// rejects a second body or a missing pairing independently.
    /// CLAIMED: capture-only bind dispatch cannot admit a non-singleton or
    /// unpaired resume target.
    /// THE GAP: this pure law must be reached by real planner facts; the
    /// companion direct/multi fixture below supplies that production control.
    #[test]
    fn bind_target_exactness_rejects_multi_target_and_unpaired() {
        let body = StaticOriginId(10);
        let record = AggregateOccurrenceId(3);
        assert!(boundary_bind_targets_are_exact(
            &[BoundaryBindTargetProof {
                body_origin: body,
                environment_record: Some(record),
            }],
            body,
        ));
        assert!(
            !boundary_bind_targets_are_exact(
                &[
                    BoundaryBindTargetProof {
                        body_origin: body,
                        environment_record: Some(record),
                    },
                    BoundaryBindTargetProof {
                        body_origin: StaticOriginId(11),
                        environment_record: Some(AggregateOccurrenceId(4)),
                    },
                ],
                body,
            ),
            "two statically possible bodies must not acquire capture-only dispatch"
        );
        assert!(
            !boundary_bind_targets_are_exact(
                &[BoundaryBindTargetProof {
                    body_origin: body,
                    environment_record: None,
                }],
                body,
            ),
            "a singleton body without its dynamic-instance environment pairing must refuse"
        );
    }

    fn bind_continuation_fixture_with_case_body(
        field: RuntimeExpr,
        case_body: RuntimeExpr,
    ) -> RuntimeExpr {
        let constructor = "ctor:fixture::Bind::Resume".to_string();
        RuntimeExpr::CheckedSubcontinuationFrame {
            frame_id: 91,
            body: Box::new(RuntimeExpr::ComputationalMatch {
                scrutinee: Box::new(RuntimeExpr::Construct {
                    constructor: constructor.clone(),
                    args: vec![unit(), field],
                }),
                cases: vec![crate::RuntimeComputationalMatchCase {
                    constructor,
                    argument_binders: 2,
                    recursive_positions: vec![1],
                    lifted_host_positions: Vec::new(),
                    body: case_body,
                }],
                default: crate::RuntimeTrap {
                    code: crate::RuntimeTrapCode::PatternMatchFailure,
                    message: "bind continuation fixture did not select its case".to_string(),
                },
            }),
        }
    }

    fn bind_continuation_fixture(field: RuntimeExpr) -> RuntimeExpr {
        bind_continuation_fixture_with_case_body(field, RuntimeExpr::Var(0))
    }

    fn captured_bind_closure_with_captures(result: i64, captures: Vec<RuntimeExpr>) -> RuntimeExpr {
        RuntimeExpr::LexicalClosure {
            captures,
            params: vec!["response".to_string()],
            body: Box::new(RuntimeExpr::Value(RuntimeValue::Int(result.into()))),
        }
    }

    fn captured_bind_closure(result: i64) -> RuntimeExpr {
        captured_bind_closure_with_captures(
            result,
            vec![RuntimeExpr::Value(RuntimeValue::Int(result.into()))],
        )
    }

    fn direct_bind_coordinates(
        plan: &StaticTransitionPlan<'_>,
    ) -> (
        StaticOriginId,
        StaticOriginId,
        usize,
        ContinuationEmissionOwner,
        BoundaryClosureEnvironment,
    ) {
        let mut direct = Vec::new();
        for occurrence in plan.source_occurrences.iter().flatten() {
            if !matches!(occurrence.expr, RuntimeExpr::Construct { .. }) {
                continue;
            }
            for (position, child) in plan
                .semantic
                .child_origins(occurrence.static_origin)
                .expect("the fixture's constructor children resolve")
                .iter()
                .copied()
                .enumerate()
            {
                if matches!(
                    plan.planned_occurrence_expr(child)
                        .expect("the fixture child resolves"),
                    RuntimeExpr::LexicalClosure { .. }
                ) {
                    direct.push((child, occurrence.static_origin, position));
                }
            }
        }
        let [(seat, resume_site, position)] = direct.as_slice() else {
            panic!("the fixture must have exactly one direct lexical-closure response field");
        };
        let owner = ContinuationEmissionOwner::Predeclared(
            plan.semantic
                .function_owner(*seat)
                .expect("the closure owner resolves")
                .expect("the closure belongs to a predeclared unit"),
        );
        let environment = plan
            .boundary_closure_environment(owner, *seat)
            .expect("the direct environment query is valid")
            .expect("the direct closure has an owner-specific environment record");
        (*seat, *resume_site, *position, owner, environment)
    }

    fn assert_direct_bind_is_authorized(
        plan: &StaticTransitionPlan<'_>,
        owner: ContinuationEmissionOwner,
        seat: StaticOriginId,
        environment: &BoundaryClosureEnvironment,
    ) {
        assert!(
            !boundary_closure_owner_returns_seat(plan, owner, seat)
                .expect("result containment is a valid query"),
            "the positive fixture must reach the new bind arm, not the older result arm"
        );
        assert_eq!(
            plan.boundary_bind_continuation_environment_by_record(environment.record())
                .expect("the bind proof is valid"),
            Some(environment.clone()),
            "the exact recursive field must prove its singleton target and pairing"
        );
    }

    /// Promise class: durable invariant.
    ///
    /// MEASURED: a real planned direct recursive response field resolves the
    /// bind record through the production accessor, while result containment is
    /// independently false.
    /// CLAIMED: the new bind authorization arm is production-reaching rather
    /// than an alias for the preserved result-containment arm.
    /// THE GAP: the negative target and pairing decisions are separate arms;
    /// the three production-corruption controls below reach each one directly.
    #[test]
    fn bind_continuation_authorization_is_reaching_and_not_generic() {
        let direct = Box::leak(Box::new(bind_continuation_fixture(captured_bind_closure(
            1,
        ))));
        let direct_plan = plan_static_transition_graph(direct, &BTreeMap::new())
            .expect("the direct bind-continuation fixture plans");
        let (seat, _, _, owner, environment) = direct_bind_coordinates(&direct_plan);
        assert_direct_bind_is_authorized(&direct_plan, owner, seat, &environment);
    }

    /// Promise class: durable invariant.
    ///
    /// MEASURED: the production bind accessor receives an actual `Construct`
    /// response, an intact owner/pairing proof, and two distinct ABI
    /// `ClosureBody` targets for that response seat, then returns `None`.
    /// CLAIMED: a capture-only bind response cannot select among multiple
    /// compile-time code identities.
    /// THE GAP: the second target is injected into the ABI population after a
    /// valid plan is built; it is a corruption witness, not source syntax that
    /// an earlier parent-shape guard can reject.
    #[test]
    fn bind_continuation_production_rejects_multiple_static_targets() {
        let source = Box::leak(Box::new(bind_continuation_fixture_with_case_body(
            captured_bind_closure(1),
            captured_bind_closure(2),
        )));
        let mut plan = plan_static_transition_graph(source, &BTreeMap::new())
            .expect("the two-body bind-continuation fixture plans");
        let (seat, resume_site, position, owner, environment) = direct_bind_coordinates(&plan);
        assert_direct_bind_is_authorized(&plan, owner, seat, &environment);
        assert!(matches!(
            plan.planned_occurrence_expr(resume_site)
                .expect("the resume site resolves"),
            RuntimeExpr::Construct { .. }
        ));
        let response_record = plan
            .aggregate_ownership
            .iter()
            .find(|record| record.producer == AggregateOccurrenceProducer::Source(resume_site))
            .expect("the response constructor retains its ownership record");
        assert!(response_record
            .children
            .iter()
            .any(|child| { child.position as usize == position && child.origin == Some(seat) }));

        let mut competing = plan
            .abi
            .descriptors
            .iter()
            .copied()
            .find(|descriptor| {
                matches!(
                    descriptor.definition,
                    AbiUnitDefinition::ClosureBody {
                        defining_origin,
                        provenance: AbiCaptureProvenance::Lexical,
                    } if defining_origin != seat
                )
            })
            .expect("the case body supplies a distinct real closure unit");
        competing.definition = AbiUnitDefinition::ClosureBody {
            defining_origin: seat,
            provenance: AbiCaptureProvenance::Lexical,
        };
        plan.abi.descriptors.push(competing);

        let target_bodies = plan
            .emittable_units()
            .expect("the corrupted ABI population still projects")
            .into_iter()
            .filter_map(|unit| {
                matches!(
                    unit.definition(),
                    AbiUnitDefinition::ClosureBody {
                        defining_origin,
                        provenance: AbiCaptureProvenance::Lexical,
                    } if defining_origin == seat
                )
                .then_some(unit.body_occurrence())
            })
            .collect::<BTreeSet<_>>();
        assert_eq!(
            target_bodies.len(),
            2,
            "the negative population must reach target derivation with two distinct bodies"
        );
        assert_eq!(
            plan.boundary_bind_continuation_environment_by_record(environment.record())
                .expect("the multi-target production query is valid"),
            None,
            "two static closure-body targets must restore the generic refusal"
        );
    }

    /// Promise class: durable invariant.
    ///
    /// MEASURED: an otherwise valid direct response retains its resolvable
    /// environment descriptor and source record, but the record's exact field
    /// origin names a different real child and production authorization returns
    /// `None`.
    /// CLAIMED: position equality cannot substitute for exact response-instance
    /// origin pairing.
    /// THE GAP: removing `child.origin == Some(seat)` must admit this unchanged
    /// population; the mutation proof is recorded in the candidate handoff.
    #[test]
    fn bind_continuation_production_rejects_response_field_origin_mismatch() {
        let source = Box::leak(Box::new(bind_continuation_fixture(captured_bind_closure(
            1,
        ))));
        let mut plan = plan_static_transition_graph(source, &BTreeMap::new())
            .expect("the direct bind-continuation fixture plans");
        let (seat, resume_site, position, owner, environment) = direct_bind_coordinates(&plan);
        assert_direct_bind_is_authorized(&plan, owner, seat, &environment);
        let other_child = plan
            .semantic
            .child_origin(resume_site, 0)
            .expect("the response has a distinct real non-closure child");
        assert_ne!(other_child, seat);
        plan.aggregate_ownership.edit_for_test(|records| {
            let response_record = records
                .iter_mut()
                .find(|record| record.producer == AggregateOccurrenceProducer::Source(resume_site))
                .expect("the response constructor retains its ownership record");
            let paired_field = response_record
                .children
                .iter_mut()
                .find(|child| child.position as usize == position)
                .expect("the response record retains the recursive field");
            paired_field.origin = Some(other_child);
        });

        assert_eq!(
            plan.boundary_closure_environment_by_record(environment.record())
                .expect("the environment descriptor remains resolvable"),
            environment
        );
        assert_eq!(
            plan.boundary_bind_continuation_environment_by_record(environment.record())
                .expect("the mismatched-origin production query is valid"),
            None,
            "a response field naming another instance must restore the generic refusal"
        );
    }

    /// Promise class: durable invariant.
    ///
    /// MEASURED: a direct response retains its exact field origin and resolvable
    /// environment record, but the response field's lifetime authority is
    /// narrowed so it no longer admits the activation-owned environment.
    /// CLAIMED: a response cannot carry an environment whose planned lifetime
    /// is shorter than the field requires.
    /// THE GAP: removing the production lifetime comparison must admit this
    /// unchanged population; the mutation proof is recorded in the handoff.
    #[test]
    fn bind_continuation_production_rejects_response_lifetime_mismatch() {
        let activation_capture = RuntimeExpr::LexicalClosure {
            captures: Vec::new(),
            params: vec!["captured".to_string()],
            body: Box::new(RuntimeExpr::Var(0)),
        };
        let source = Box::leak(Box::new(bind_continuation_fixture(
            captured_bind_closure_with_captures(1, vec![activation_capture]),
        )));
        let mut plan = plan_static_transition_graph(source, &BTreeMap::new())
            .expect("the activation-capturing bind fixture plans");
        let (seat, resume_site, position, owner, environment) = direct_bind_coordinates(&plan);
        assert_direct_bind_is_authorized(&plan, owner, seat, &environment);
        let environment_record = plan
            .aggregate_ownership
            .get(environment.record().0 as usize)
            .expect("the environment record remains present");
        assert_eq!(
            environment_record.meet,
            PlannedReferentLifetime::ActivationOwned,
            "the fixture must make the environment lifetime genuinely activation-owned"
        );
        plan.aggregate_ownership.edit_for_test(|records| {
            let response_record = records
                .iter_mut()
                .find(|record| record.producer == AggregateOccurrenceProducer::Source(resume_site))
                .expect("the response constructor retains its ownership record");
            let paired_field = response_record
                .children
                .iter_mut()
                .find(|child| child.position as usize == position && child.origin == Some(seat))
                .expect("the response record retains the exact recursive field");
            assert_eq!(
                paired_field.lifetime,
                PlannedReferentLifetime::ActivationOwned
            );
            paired_field.lifetime = PlannedReferentLifetime::Persistent;
        });

        assert_eq!(
            plan.boundary_closure_environment_by_record(environment.record())
                .expect("the environment descriptor remains resolvable"),
            environment
        );
        assert_eq!(
            plan.boundary_bind_continuation_environment_by_record(environment.record())
                .expect("the mismatched-lifetime production query is valid"),
            None,
            "a response field that cannot carry the environment must restore the refusal"
        );
    }

    /// Promise class: durable invariant.
    ///
    /// MEASURED: on a planned population with several synthesized uses, the
    /// exact key of each one resolves to that very record, and a key no record
    /// carries refuses or returns `None` as the accessor's contract says.
    /// CLAIMED: the producer index selects what a scan for the full key would.
    /// THE GAP: the unit-boundary accessor is exercised by its own fixture in
    /// `occurrences`; this one plans no such record.
    #[test]
    fn every_synthesized_record_is_found_by_its_exact_producer() {
        let source = Box::leak(Box::new(bind_continuation_fixture_with_case_body(
            captured_bind_closure(1),
            captured_bind_closure(2),
        )));
        let plan = plan_static_transition_graph(source, &BTreeMap::new())
            .expect("the two-closure bind-continuation fixture plans");
        let mut synthesized = 0;
        for record in plan.aggregate_ownership.iter() {
            let AggregateOccurrenceProducer::SynthesizedUse {
                owner,
                seat,
                path,
                role,
            } = &record.producer
            else {
                continue;
            };
            synthesized += 1;
            let found = plan
                .synthesized_aggregate_record(*owner, *seat, path, *role)
                .expect("a planned synthesized use resolves by its own key");
            assert!(std::ptr::eq(found, record));

            let absent = path.field(u32::MAX);
            let refusal = plan
                .synthesized_aggregate_record(*owner, *seat, &absent, *role)
                .expect_err("a path no record carries must refuse");
            assert!(
                format!("{refusal:?}")
                    .contains("synthesized aggregate use has no planned ownership record"),
                "the lookup must own the refusal: {refusal:?}"
            );
        }
        assert!(
            synthesized >= 2,
            "one synthesized record cannot tell an exact lookup from any lookup"
        );

        let (seat, resume_site, _, owner, environment) = direct_bind_coordinates(&plan);
        assert_eq!(
            plan.boundary_closure_environment(owner, seat)
                .expect("the environment query is valid"),
            Some(environment)
        );
        assert_eq!(
            plan.boundary_closure_environment(owner, resume_site)
                .expect("a seat without an environment is a valid query"),
            None
        );
    }

    /// Promise class: durable invariant.
    ///
    /// MEASURED: after a test edit duplicates and then removes the environment
    /// record, the production accessor reports the duplicate and then absence.
    /// CLAIMED: an edited population is never read through the index of the
    /// population it replaced, and the index does not hide a repeated producer.
    /// THE GAP: production has no edit; it only installs a whole new table.
    #[test]
    fn an_edited_ownership_population_is_looked_up_as_edited() {
        let source = Box::leak(Box::new(bind_continuation_fixture(captured_bind_closure(
            1,
        ))));
        let mut plan = plan_static_transition_graph(source, &BTreeMap::new())
            .expect("the direct bind-continuation fixture plans");
        let (seat, _, _, owner, environment) = direct_bind_coordinates(&plan);
        let producer = plan.aggregate_ownership[environment.record().0 as usize]
            .producer
            .clone();

        plan.aggregate_ownership.edit_for_test(|records| {
            let duplicate = records[environment.record().0 as usize].clone();
            records.push(duplicate);
        });
        let refusal = plan
            .boundary_closure_environment(owner, seat)
            .expect_err("a repeated environment producer must refuse");
        assert!(
            format!("{refusal:?}").contains(
                "two boundary closure environments name one emission owner and source seat"
            ),
            "the accessor must own the refusal: {refusal:?}"
        );

        plan.aggregate_ownership
            .edit_for_test(|records| records.retain(|record| record.producer != producer));
        assert_eq!(
            plan.boundary_closure_environment(owner, seat)
                .expect("a removed environment is an ordinary absence"),
            None
        );
    }

    /// `Outer (match Choice Left { Choice kept ↦ Inner field })`, planned, with
    /// where the ownership plan puts `Outer` and `Inner` in its table.
    fn a_cell_built_in_a_case(field: RuntimeExpr) -> (StaticTransitionPlan<'static>, usize, usize) {
        let cell = |name: &str, field| RuntimeExpr::Construct {
            constructor: format!("ctor:fixture::Rebuilt::{name}"),
            args: vec![field],
        };
        let source = Box::leak(Box::new(cell(
            "Outer",
            RuntimeExpr::Match {
                scrutinee: Box::new(cell("Choice", substrate_constructor("Left"))),
                cases: vec![crate::RuntimeMatchCase {
                    constructor: "ctor:fixture::Rebuilt::Choice".to_string(),
                    binders: 1,
                    body: cell("Inner", field),
                }],
                default: crate::RuntimeTrap {
                    code: crate::RuntimeTrapCode::PatternMatchFailure,
                    message: "rebuilt cell fixture".to_string(),
                },
                borrowed_lane: ken_runtime_support::BorrowedLaneAdmission::ByCaseFamily,
            },
        )));
        let plan = plan_static_transition_graph(source, &BTreeMap::new())
            .expect("the rebuilt cell fixture plans");
        let at = |name: &str| {
            let is_named = |record: &PlannedAggregateOwnership| {
                let AggregateOccurrenceProducer::Source(origin) = record.producer else {
                    return false;
                };
                matches!(
                    plan.planned_occurrence_expr(origin),
                    Ok(RuntimeExpr::Construct { constructor, .. }) if constructor.ends_with(name)
                )
            };
            plan.aggregate_ownership.iter().position(is_named).expect("the cell has a record")
        };
        let (outer, inner) = (at("::Outer"), at("::Inner"));
        (plan, outer, inner)
    }

    /// Promise class: durable invariant.
    ///
    /// MEASURED: `Inner` holds the binder of the case around it, whose value is
    /// a constant. Both cells are planned in the arena of the invocation.
    /// CLAIMED: a written cell has one lifetime, its own record's, so the cell
    /// around it is never planned to live longer.
    /// THE GAP: one shape of one binder; `rt_native_rebuilt_value_after_a_bracket`
    /// runs whole programs.
    #[test]
    fn a_cell_that_holds_a_binder_and_the_cell_around_it_share_a_region() {
        let (plan, outer, inner) = a_cell_built_in_a_case(RuntimeExpr::Var(0));
        for index in [outer, inner] {
            assert_eq!(
                plan.aggregate_ownership[index].allocation,
                PlannedAggregateAllocation::InvocationAggregate
            );
        }
    }

    /// Promise class: durable invariant.
    ///
    /// MEASURED: a persistent `Outer` whose field is a match that answers the
    /// persistent `Inner` is accepted. With only the record of `Inner` moved to
    /// the arena, the same table is refused, and the refusal names the field.
    /// CLAIMED: a plan that puts an arena cell into a persistent one is refused
    /// by the build and not found by the running program.
    /// THE GAP: the check shares its walk with the lifetimes, so it does not see
    /// a mistake of that walk itself. It is called here directly, because the
    /// rebuild comparison refuses an edited table first.
    #[test]
    fn a_persistent_cell_around_an_arena_cell_is_refused() {
        let (plan, outer, inner) = a_cell_built_in_a_case(substrate_constructor("Right"));
        let mut records = plan.aggregate_ownership.to_vec();
        for index in [outer, inner] {
            assert_eq!(
                records[index].allocation,
                PlannedAggregateAllocation::PersistentGround
            );
        }
        validate_persistent_cells_hold_no_arena_cell(&plan, &records)
            .expect("a persistent cell may hold a persistent cell");

        records[inner].allocation = PlannedAggregateAllocation::InvocationAggregate;
        let refusal = format!(
            "{:?}",
            validate_persistent_cells_hold_no_arena_cell(&plan, &records)
                .expect_err("a persistent cell may not hold an arena cell")
        );
        assert!(
            refusal.contains("holds in field 0 a cell planned in the arena of the invocation"),
            "{refusal}"
        );
    }

    /// **A MALFORMED ENVELOPE MUST REFUSE, NOT READ AS A NON-MEMBER.**
    ///
    /// ⛔ This is the control for the fail-open defect introduced while
    /// implementing the fix for fail-open. The issuance site matched
    /// `let Ok(envelope) = unit.ordinary_envelope() else { return Ok(None) }`,
    /// which turned EVERY envelope failure into "not in this domain". With the
    /// defect armed, planning silently produced zero records and every other
    /// test here stayed green, because each one asks about records that exist.
    /// Only a test that arms an integrity fault and demands a REFUSAL can see
    /// it.
    #[test]
    fn an_integrity_defect_in_the_envelope_refuses_rather_than_dropping_the_unit() {
        let expr = Box::leak(Box::new(
            super::super::continuations::tests::contspec_activation_owned_worker_captures_fixture(),
        ));
        let baseline = plan_static_transition_graph(expr, &BTreeMap::new())
            .expect("the fixture plans when the envelope is exact");
        assert!(
            !checked_ih_records(&baseline).is_empty(),
            "the armed run below is only meaningful because the unarmed one issues records"
        );

        set_envelope_defect(EnvelopeDefect::SelectionOutOfRange);
        let armed = plan_static_transition_graph(expr, &BTreeMap::new());
        set_envelope_defect(EnvelopeDefect::Exact);

        assert!(
            armed.is_err(),
            "an envelope integrity defect must fail plan construction; swallowing it and \
             issuing no record is the fail-open shape this slice exists to close"
        );
    }
}


pub(in crate::cranelift_backend::planning::static_transition) fn checked_ih_post_call_consumer_frames(
    plan: &StaticTransitionPlan<'_>,
    transport: &CheckedIhEnvironmentTransport,
) -> Result<Option<Vec<StaticOriginId>>, CraneliftBackendError> {
    let source_identity = transport.source_call_identity();
    let source_unit = plan
        .continuation_units()?
        .into_iter()
        .find(|unit| unit.id() == source_identity.target())
        .ok_or_else(|| {
            planner_error("a mismatched checked-IH transport's target has no continuation unit")
        })?;
    let consumer_frame = source_unit.continuation_origin();
    if source_unit
        .consuming_occurrence()
        .is_some_and(|occurrence| occurrence.eliminator_origin() != consumer_frame)
    {
        return Err(planner_error(
            "a checked-IH target's exact consuming occurrence disagrees with its continuation origin",
        ));
    }
    let own = plan
        .checked_ih_continuation_inheritances
        .iter()
        .filter(|inheritance| inheritance.transport == *transport)
        .collect::<Vec<_>>();
    match own.as_slice() {
        [inheritance] => {
            let final_step = inheritance
                .capability
                .self_resumption_steps
                .last()
                .ok_or_else(|| {
                    planner_error(
                        "a checked-IH transport's canonical inheritance has no final step",
                    )
                })?;
            return Ok(
                match checked_ih_fresh_result_route(plan, inheritance, final_step)? {
                    CheckedIhFreshResultRoute::TailProducerToRet {
                        active_frame_origin,
                        ..
                    } => {
                        if active_frame_origin != consumer_frame {
                            return Err(planner_error(
                            "a checked-IH Tail route disagrees with its exact source consumer frame",
                        ));
                        }
                        Some(vec![consumer_frame])
                    }
                    CheckedIhFreshResultRoute::DirectInvocationReturn { .. } => None,
                },
            );
        }
        [] => {}
        _ => {
            return Err(planner_error(
                "one checked-IH transport has more than one canonical inheritance",
            ))
        }
    }

    let binder_provenance = build_checked_binder_provenance(plan)?;
    let identity = &transport.source_call_identity;
    let worker = &identity.token.worker;
    let mut matching = BTreeSet::new();
    for inheritance in &plan.checked_ih_continuation_inheritances {
        let destination = &inheritance.fresh_result_destination;
        if destination.ret_case_body_origin != identity.token.producer_construct_origin {
            continue;
        }
        for member in &destination.captures {
            if member.closure_origin != worker.closure_origin
                || member.closure_body_origin != worker.body_origin
                || member.closure_parameter_count != worker.declared_arity
            {
                continue;
            }
            // `capture_ordinal` is the source closure's capture position, which
            // a capturing worker's ABI keeps as `source_capture`.
            let Some(capture) = worker.captures.iter()
                .find(|capture| capture.source_capture == Some(member.capture_ordinal)) else {
                continue;
            };
            if capture.owner != identity.token.producer_owner
                || capture.closure_origin != member.closure_origin
                || capture.source
                    != ContinuationWorkerCaptureSource::Lexical(member.capture_occurrence)
                || !member.body_capture_reads.iter().all(|origin| {
                    binder_provenance.get(origin).is_some_and(|resolution| {
                        resolution.provenance
                            == CheckedBinderProvenance::LexicalClosureCapture {
                                closure_origin: member.closure_origin,
                                capture_ordinal: member.capture_ordinal,
                                source_origin: member.capture_occurrence,
                            }
                    })
                })
            {
                continue;
            }
            matching.insert(destination.active_frame_origin);
        }
    }
    let mut frames = matching.into_iter();
    match (frames.next(), frames.next()) {
        (None, _) => Ok(None),
        (Some(frame), None) => Ok(Some(vec![frame])),
        (Some(_), Some(_)) => Err(planner_error(
            "one checked-IH transport has more than one exact fresh-result predecessor",
        )),
    }
}

/// Exact-call selection report for the discriminator carried alongside the
/// unchanged generated-entry quotient.
#[cfg(feature = "px8-ds-test-support")]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RequiredConsumerCallObservation {
    pub context: u32,
    pub worker_body_origin: u32,
    pub transport_call_count: usize,
    pub candidate_targets: Vec<u32>,
    pub candidate_result_origins: Vec<u32>,
    pub selected_target: u32,
    pub selected_result_origin: u32,
}

/// Production-side mutation proving that the exact defining transport selects
/// the required-consumer relation rather than decorating an already-made choice.
#[cfg(feature = "px8-ds-test-support")]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RequiredConsumerCallMutation {
    Exact,
    SubstituteDefiningTransport {
        defining_body_origin: u32,
        selected_target: u32,
        substitute_target: u32,
    },
}

#[cfg(feature = "px8-ds-test-support")]
thread_local! {
    static REQUIRED_CONSUMER_CALL_MUTATION: Cell<RequiredConsumerCallMutation> =
        const { Cell::new(RequiredConsumerCallMutation::Exact) };
    static REQUIRED_CONSUMER_CALL_MUTATION_APPLICATIONS: Cell<usize> = const { Cell::new(0) };
    static REQUIRED_CONSUMER_CALL_OBSERVATION_ACTIVE: Cell<bool> = const { Cell::new(false) };
    static REQUIRED_CONSUMER_CALL_OBSERVATIONS:
        RefCell<Vec<RequiredConsumerCallObservation>> = const { RefCell::new(Vec::new()) };
}

#[cfg(feature = "px8-ds-test-support")]
/// Test-support harness with NO CALLER ON THIS TREE.
///
/// Its consumer at the port source is a `ken-cli` test that is not present here
/// or on `main` -- so this is ported machinery awaiting a driver, not an unused
/// item. It is deliberately NOT re-exported to `ken_runtime::`: lifting its
/// visibility would make `dead_code` exempt it from analysis, which removes the
/// warning without removing the condition, and that silence is indistinguishable
/// from having acquired a caller. The `never used` diagnostic on this function is
/// CORRECT and is the only live record that the driver is missing.
pub fn with_required_consumer_call_observations<T>(
    f: impl FnOnce() -> T,
) -> (T, Vec<RequiredConsumerCallObservation>) {
    struct ResetOnDrop;
    impl Drop for ResetOnDrop {
        fn drop(&mut self) {
            REQUIRED_CONSUMER_CALL_OBSERVATION_ACTIVE.with(|active| active.set(false));
        }
    }
    REQUIRED_CONSUMER_CALL_OBSERVATIONS.with(|rows| rows.borrow_mut().clear());
    REQUIRED_CONSUMER_CALL_OBSERVATION_ACTIVE.with(|active| active.set(true));
    let restore = ResetOnDrop;
    let result = f();
    let rows = REQUIRED_CONSUMER_CALL_OBSERVATIONS
        .with(|rows| std::mem::take(&mut *rows.borrow_mut()));
    drop(restore);
    (result, rows)
}

#[cfg(feature = "px8-ds-test-support")]
/// Test-support harness with NO CALLER ON THIS TREE.
///
/// Its consumer at the port source is a `ken-cli` test that is not present here
/// or on `main` -- so this is ported machinery awaiting a driver, not an unused
/// item. It is deliberately NOT re-exported to `ken_runtime::`: lifting its
/// visibility would make `dead_code` exempt it from analysis, which removes the
/// warning without removing the condition, and that silence is indistinguishable
/// from having acquired a caller. The `never used` diagnostic on this function is
/// CORRECT and is the only live record that the driver is missing.
pub fn with_required_consumer_call_mutation<T>(
    mutation: RequiredConsumerCallMutation,
    f: impl FnOnce() -> T,
) -> (T, usize) {
    struct ResetOnDrop;
    impl Drop for ResetOnDrop {
        fn drop(&mut self) {
            REQUIRED_CONSUMER_CALL_MUTATION
                .with(|active| active.set(RequiredConsumerCallMutation::Exact));
        }
    }
    REQUIRED_CONSUMER_CALL_MUTATION.with(|active| active.set(mutation));
    REQUIRED_CONSUMER_CALL_MUTATION_APPLICATIONS.with(|count| count.set(0));
    let restore = ResetOnDrop;
    let result = f();
    let applications = REQUIRED_CONSUMER_CALL_MUTATION_APPLICATIONS.with(Cell::get);
    drop(restore);
    (result, applications)
}

#[cfg(feature = "px8-ds-test-support")]
fn required_consumer_defining_transport<'plan>(
    plan: &'plan StaticTransitionPlan<'_>,
    selected: &'plan CheckedIhEnvironmentTransport,
) -> Result<&'plan CheckedIhEnvironmentTransport, CraneliftBackendError> {
    let RequiredConsumerCallMutation::SubstituteDefiningTransport {
        defining_body_origin,
        selected_target,
        substitute_target,
    } = REQUIRED_CONSUMER_CALL_MUTATION.with(Cell::get)
    else {
        return Ok(selected);
    };
    if selected.destination_body_origin.observation_ordinal() != defining_body_origin
        || selected.source_call_identity.target().observation_ordinal() != selected_target
    {
        return Ok(selected);
    }
    let mut substitutes = plan.checked_ih_environment_transports.iter().filter(|candidate| {
        candidate.destination_owner == selected.destination_owner
            && candidate.destination_body_origin == selected.destination_body_origin
            && candidate.source_call_identity.target().observation_ordinal() == substitute_target
    });
    let Some(substitute) = substitutes.next() else {
        return Err(planner_error(
            "the required-consumer defining-call mutation has no exact substitute transport",
        ));
    };
    if substitutes.next().is_some() {
        return Err(planner_error(
            "the required-consumer defining-call mutation has an ambiguous substitute transport",
        ));
    }
    REQUIRED_CONSUMER_CALL_MUTATION_APPLICATIONS
        .with(|count| count.set(count.get().saturating_add(1)));
    Ok(substitute)
}

#[cfg(feature = "px8-ds-test-support")]
fn record_required_consumer_call_selection(
    context: super::ContinuationContextId,
    worker_body_origin: StaticOriginId,
    transports: &[&CheckedIhEnvironmentTransport],
    selected: &CheckedIhEnvironmentTransport,
) {
    if !REQUIRED_CONSUMER_CALL_OBSERVATION_ACTIVE.with(Cell::get) {
        return;
    }
    REQUIRED_CONSUMER_CALL_OBSERVATIONS.with(|rows| {
        rows.borrow_mut().push(RequiredConsumerCallObservation {
            context: context.0,
            worker_body_origin: worker_body_origin.0,
            transport_call_count: transports.len(),
            candidate_targets: transports
                .iter()
                .map(|transport| transport.source_call_identity.target().0)
                .collect(),
            candidate_result_origins: transports
                .iter()
                .map(|transport| transport.source_result_origin.0)
                .collect(),
            selected_target: selected.source_call_identity.target().0,
            selected_result_origin: selected.source_result_origin.0,
        });
    });
}
