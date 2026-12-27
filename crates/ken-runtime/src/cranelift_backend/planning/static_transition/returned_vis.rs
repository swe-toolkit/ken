//! Returned-Vis provenance and settlement for generated response owners.
//!
//! This analysis reads planned source occurrences and generated call edges. It
//! does not install a response row: every returned relay remains a numbered
//! member, while independent static successors retain their rows.
//! A constructor tag is not an occurrence identity, and a locally emitted Vis
//! is not necessarily a returned Vis.

use std::collections::{BTreeMap, BTreeSet};

use super::aggregates::computational_match_can_reenter;
use super::continuations::ContinuationContextId;
use super::occurrences::StaticOriginId;
use super::continuations::{ContinuationSpecializationId, StaticContinuationFusionId};
use super::continuations::{
    build_checked_binder_provenance, CheckedBinderProvenance, CheckedBinderResolution,
};
use super::responses::{CandidateRows, StaticResponseContinuation, StaticResponseContinuationId};
use super::units::{EmittableCallEdge, EmittableCallKind, EmittableUnit, PredeclaredFunctionId};
use super::effects::{represented_unavailable_lane, CRANELIFT_HOST_EFFECT_CONSUMERS_V1};
use super::{planner_capacity_error, planner_error, CraneliftBackendError, StaticTransitionPlan};
use crate::cranelift_backend::surface::{LoweringCause, UnsupportedLowering};
use crate::RuntimeExpr;

#[cfg(feature = "px8-ds-test-support")]
thread_local! {
    static FORCED_UNDERIVED_OWNER_VIS: std::cell::Cell<Option<u32>> =
        const { std::cell::Cell::new(None) };
}

/// Test-only: `returned_vis_protocol` fails for exactly one installed owner
/// Vis origin, at the protocol's single producer, so every reader sees what a
/// genuinely underivable owner produces. The program IR is unchanged.
#[cfg(feature = "px8-ds-test-support")]
pub fn with_forced_underived_owner<T>(owner_vis: u32, operation: impl FnOnce() -> T) -> T {
    FORCED_UNDERIVED_OWNER_VIS.with(|slot| {
        assert!(slot.get().is_none(), "forced Underived owners cannot nest");
        slot.set(Some(owner_vis));
    });
    let result = operation();
    FORCED_UNDERIVED_OWNER_VIS.with(|slot| slot.set(None));
    result
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(in crate::cranelift_backend) struct ReturnedVisMember {
    pub(in crate::cranelift_backend) origin: StaticOriginId,
    pub(in crate::cranelift_backend) successor: Option<StaticResponseContinuation>,
    pub(in crate::cranelift_backend) bracket: Option<super::brackets::BracketSettlementId>,
    pub(in crate::cranelift_backend) installed: bool,
    pub(in crate::cranelift_backend) relay: bool,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(in crate::cranelift_backend) struct ReturnedVisContext {
    pub(in crate::cranelift_backend) context: ContinuationContextId,
    pub(in crate::cranelift_backend) members: Vec<ReturnedVisMember>,
    /// Actual generated-call targets visited on this context's returned-result
    /// route. A raw unit that is not on the route cannot acquire a record tail.
    pub(in crate::cranelift_backend) returning_units: BTreeSet<PredeclaredFunctionId>,
}

/// Entry 17: one K context's unit-answer Call occurrences and the Ret identity
/// its K row names. Lowering wraps each such occurrence's answer as
/// `ITree::Ret answer` inside this context only.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(in crate::cranelift_backend) struct KContextUnitAnswerCalls {
    pub(in crate::cranelift_backend) context: ContinuationContextId,
    pub(in crate::cranelift_backend) enclosing: ContinuationSpecializationId,
    pub(in crate::cranelift_backend) k_ret_identity: super::semantic_ir::ConstructorIdentity,
    pub(in crate::cranelift_backend) calls: BTreeSet<StaticOriginId>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(in crate::cranelift_backend) struct ReturnedVisProtocol {
    pub(in crate::cranelift_backend) owner: StaticOriginId,
    pub(in crate::cranelift_backend) contexts: Vec<ReturnedVisContext>,
    /// Whether at least one returned member carries a relay operation.
    pub(in crate::cranelift_backend) excluded_by_relay: bool,
}

/// A checked, program-local pending-return domain. Each member uses the
/// existing response row or a planned relay origin as its identity. Zero is
/// never a Vis member. An unknown returned-result endpoint has no record.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(in crate::cranelift_backend) struct PendingVisRecordProtocol {
    pub(in crate::cranelift_backend) owners:
        BTreeMap<StaticResponseContinuationId, ReturnedVisProtocol>,
    /// Successor rows by returned-Vis origin and emission root: a per-S copy
    /// of one returned Vis is a distinct member, while every owner under one
    /// root shares its row.
    pub(in crate::cranelift_backend) members:
        BTreeMap<PendingVisMemberKey, StaticResponseContinuation>,
    /// Forwarded relay copies, keyed by construct origin and emitting owner.
    pub(in crate::cranelift_backend) relays: BTreeMap<PendingVisRelayKey, PendingVisRelay>,
    /// Relay copies whose reader knows the wrapped effect by its producer's
    /// member. Minting such a copy writes nothing: the record already holds the
    /// member's number and captures, and both resume the same row. The copy
    /// keeps its own number in `relays`, which is then never written.
    pub(in crate::cranelift_backend) kept_members: BTreeSet<PendingVisRelayKey>,
    /// Closed operation clauses of each relay-bearing response owner.
    pub(in crate::cranelift_backend) relay_arms:
        BTreeMap<StaticResponseContinuationId, Vec<super::responses::RelayHostResponseArm>>,
    /// Each function's maximum over only the owner protocols whose return
    /// paths pass through that exact generated function. Absent means no tail.
    pub(in crate::cranelift_backend) frames: BTreeMap<PendingVisFrameOwner, PendingVisFrameWidth>,
}

/// One emitted copy of a returned relay: the construct origin and generated
/// owner that mints it. Copies have independent resumes and discriminants.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(in crate::cranelift_backend) struct PendingVisRelayKey {
    pub(in crate::cranelift_backend) origin: StaticOriginId,
    pub(in crate::cranelift_backend) owner: super::ContinuationEmissionOwner,
}

/// The emission root part of a pending-Vis member's address.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(in crate::cranelift_backend) enum PendingVisMemberRoot {
    /// Predeclared and Fusion roots: one row per origin.
    Shared,
    ClosureArgument(super::closure_arguments::ClosureArgumentSpecializationId),
}

/// A pending-Vis member's address: its returned-Vis origin and the emission
/// root of the copy. Built only by
/// [`StaticTransitionPlan::pending_vis_member_key`], for the planner insert
/// and the lowering read alike.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(in crate::cranelift_backend) struct PendingVisMemberKey {
    pub(in crate::cranelift_backend) origin: StaticOriginId,
    pub(in crate::cranelift_backend) root: PendingVisMemberRoot,
}

/// A forwarded relay, numbered by its emitted copy rather than a response
/// row. A resolved row is only the relay's resume target.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(in crate::cranelift_backend) struct PendingVisRelay {
    pub(in crate::cranelift_backend) discriminant: u32,
    pub(in crate::cranelift_backend) resume: PendingVisRelayResume,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(in crate::cranelift_backend) enum PendingVisRelayResume {
    Row {
        seat: StaticOriginId,
        call_template_id: u64,
        row: StaticResponseContinuation,
    },
    Trap(String),
}

/// How one context that reads a relay copy knows the effect the copy wraps.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
enum ReturnedVisCopyReader {
    /// By its producer construct, a member with this successor row.
    Member(Option<StaticResponseContinuationId>),
    Relay,
    Neither,
}

/// The relay's carried operation and K environment, not the target's captures.
const RELAY_PAYLOAD_WORDS: u32 = 2;

/// Every installed response owner's settlement route, built once from the
/// final plan. No owner is absent; no consumer reads it through a `_` arm.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(in crate::cranelift_backend) enum ResponseOwnerSettlement {
    /// A member of the pending-Vis record protocol, including forwarded relays.
    Protocol,
    /// The K route returns no Vis member, so a Ret-only body is exact.
    RetOnly,
    /// The K route returns a Vis the record protocol cannot settle.
    Excluded { reason: ExcludedSettlement },
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(in crate::cranelift_backend) enum ExcludedSettlement {
    /// The census errored while deriving a returned member (its text).
    Underived(String),
}

/// Why a returned-Vis protocol was not derived. `Unavailable` is a typed
/// verdict on the program and ends planning unchanged; every other failure
/// is an `Underived` owner, as before.
#[derive(Clone, Debug)]
pub(in crate::cranelift_backend) enum ReturnedVisRefusal {
    Unavailable(CraneliftBackendError),
    Underived(CraneliftBackendError),
}

impl From<CraneliftBackendError> for ReturnedVisRefusal {
    fn from(error: CraneliftBackendError) -> Self {
        Self::Underived(error)
    }
}

impl ReturnedVisRefusal {
    pub(in crate::cranelift_backend) fn into_error(self) -> CraneliftBackendError {
        match self {
            Self::Unavailable(error) | Self::Underived(error) => error,
        }
    }
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(in crate::cranelift_backend) struct PendingVisSettlements {
    pub(in crate::cranelift_backend) protocol: Option<PendingVisRecordProtocol>,
    pub(in crate::cranelift_backend) owners:
        BTreeMap<StaticResponseContinuationId, ResponseOwnerSettlement>,
    /// Returned T1 settlement exits beside each owner's ordinary settlement.
    pub(in crate::cranelift_backend) bracket_exits:
        BTreeMap<StaticResponseContinuationId, BTreeSet<super::brackets::BracketSettlementId>>,
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(in crate::cranelift_backend) enum PendingVisFrameOwner {
    Unit(PredeclaredFunctionId),
    Context(ContinuationContextId),
    ResponseOwner(StaticResponseContinuationId),
    Continuation(ContinuationSpecializationId),
    Fusion(StaticContinuationFusionId),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(in crate::cranelift_backend) struct PendingVisFrameWidth {
    pub(in crate::cranelift_backend) captures: u32,
    pub(in crate::cranelift_backend) continuation_inputs: u32,
}

/// The tail of a caller-owned activation frame. Its shape is projected once
/// from the closed successor population, never from a constructor tag or an
/// emitter-local count. The caller allocates it; the callee writes it before
/// returning and the caller copies it into its own frame before its next call.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(in crate::cranelift_backend) struct PendingVisFrameRegion {
    pub(in crate::cranelift_backend) discriminant: i32,
    pub(in crate::cranelift_backend) captures: i32,
    pub(in crate::cranelift_backend) continuation_inputs: i32,
    pub(in crate::cranelift_backend) frame_bytes: u32,
}

impl PendingVisRecordProtocol {
    pub(in crate::cranelift_backend) fn frame_region(
        &self,
        frame: PendingVisFrameOwner,
        base_bytes: u32,
    ) -> Result<Option<PendingVisFrameRegion>, CraneliftBackendError> {
        let Some(width) = self.frames.get(&frame) else {
            return Ok(None);
        };
        let bytes = |words: u32| -> Result<u32, CraneliftBackendError> {
            words.checked_mul(8).ok_or_else(|| planner_capacity_error("pending-Vis frame word count exhausted"))
        };
        let captures = base_bytes.checked_add(bytes(1)?)
            .ok_or_else(|| planner_capacity_error("pending-Vis discriminant offset exhausted"))?;
        let continuation_inputs = captures.checked_add(bytes(width.captures)?)
            .ok_or_else(|| planner_capacity_error("pending-Vis capture offset exhausted"))?;
        let frame_bytes = continuation_inputs.checked_add(bytes(width.continuation_inputs)?)
            .ok_or_else(|| planner_capacity_error("pending-Vis frame size exhausted"))?;
        let addressable = |offset: u32| i32::try_from(offset)
            .map_err(|_| planner_capacity_error("pending-Vis frame offset exceeds addressable range"));
        Ok(Some(PendingVisFrameRegion {
            discriminant: addressable(base_bytes)?,
            captures: addressable(captures)?,
            continuation_inputs: addressable(continuation_inputs)?,
            frame_bytes,
        }))
    }
}

/// The refusal of a result that is not followed to the Vis it may hold.
fn unlisted_result(expr: &RuntimeExpr) -> CraneliftBackendError {
    let form = match expr {
        RuntimeExpr::Var(_) => "a variable",
        RuntimeExpr::Project { .. } => "a field",
        RuntimeExpr::Effect { .. } => "the answer of an operation",
        _ => "a value",
    };
    CraneliftBackendError::Unsupported(UnsupportedLowering {
        construct: "HostIO continuation",
        reason: format!(
            "the continuation returns {form} that may hold a computation; native code cannot \
             list the steps in it"
        ),
        cause: LoweringCause::Fragment,
    })
}

impl StaticTransitionPlan<'_> {
    /// Determine one emitting owner's relay resume from static planes fixed
    /// before settlement. The oriented plane confirms, but never rewrites it.
    #[allow(dead_code)] // One-shot entry point; settlement passes share their cell.
    pub(in crate::cranelift_backend) fn relay_resume_verdict(
        &self,
        relay: StaticOriginId,
        owner: super::ContinuationEmissionOwner,
    ) -> Result<PendingVisRelayResume, CraneliftBackendError> {
        self.relay_resume_verdict_with(relay, owner, &CandidateRows::new())
    }

    fn relay_resume_verdict_with(
        &self,
        relay: StaticOriginId,
        owner: super::ContinuationEmissionOwner,
        candidate_rows: &CandidateRows,
    ) -> Result<PendingVisRelayResume, CraneliftBackendError> {
        let k = self.child_static_origin(relay, 1)?;
        let issuing = self.relay_emission_owners(relay)?;
        if self.recursive_residual_dispositions.iter().any(|entry| {
            matches!(entry.child,
                super::aggregates::RecursiveResidualChildKind::CheckedIhForce { child, .. }
                    if child == k && !issuing.contains(&entry.owner))
        }) {
            return Err(planner_error(
                "a relay continuation is forced in an owner that does not mint the relay",
            ));
        }
        let seats = self.recursive_residual_dispositions.iter().filter_map(|entry| {
            match entry.child {
                super::aggregates::RecursiveResidualChildKind::CheckedIhForce {
                    child, seat, call_template_id,
                } if child == k && entry.owner == owner => Some((seat, call_template_id)),
                _ => None,
            }
        }).collect::<Vec<_>>();
        if seats.is_empty() {
            return Ok(PendingVisRelayResume::Trap(
                "relay continuation has no checked IH-force seat".to_owned(),
            ));
        }
        let rows = self.candidate_rows(candidate_rows)?;
        let mut resolved = Vec::new();
        for (seat, call_template_id) in seats {
            // Each declaration specialization issues its own row at a shared
            // seat; the relay resumes the one of the scope that mints it.
            let mut at_seat = Vec::new();
            for row in rows.iter().filter(|row| row.k_closure_origin() == seat) {
                if self.shares_emission_scope(owner, row.base_owner())? {
                    at_seat.push(row);
                }
            }
            match at_seat.as_slice() {
                [] => resolved.push(None),
                [row] => resolved.push(Some((seat, call_template_id, (*row).clone()))),
                _ => return Err(planner_error("relay IH seat has ambiguous response rows")),
            }
        }
        match resolved.first().cloned().flatten() {
            None if resolved.iter().all(Option::is_none) => Ok(PendingVisRelayResume::Trap(
                "no response row at the IH seat".to_owned(),
            )),
            Some((seat, call_template_id, row)) if resolved.iter().all(|other| {
                other.as_ref().is_some_and(|(other_seat, other_call, other_row)| {
                    *other_seat == seat && *other_call == call_template_id
                        && other_row.id() == row.id()
                })
            }) => Ok(PendingVisRelayResume::Row { seat, call_template_id, row }),
            _ => Err(planner_error("one relay member resumes two closed continuations")),
        }
    }

    /// Classify every installed response owner, retaining every returned relay
    /// as a protocol member even when a source-fusion pair was planned.
    pub(in crate::cranelift_backend) fn build_pending_vis_settlements(
        &self,
    ) -> Result<PendingVisSettlements, CraneliftBackendError> {
        self.build_pending_vis_settlements_with(&CandidateRows::new())
    }

    pub(super) fn build_pending_vis_settlements_with(
        &self,
        candidate_rows: &CandidateRows,
    ) -> Result<PendingVisSettlements, CraneliftBackendError> {
        let mut settlements = BTreeMap::new();
        let mut bracket_exits = BTreeMap::new();
        let mut owners = BTreeMap::new();
        let mut members: BTreeMap<PendingVisMemberKey, StaticResponseContinuation> = BTreeMap::new();
        let mut relays = BTreeMap::new();
        let mut relay_arms = BTreeMap::new();
        let mut frames: BTreeMap<PendingVisFrameOwner, PendingVisFrameWidth> = BTreeMap::new();
        for owner in &self.static_response_continuations {
            let protocol = match self.returned_vis_protocol_with(owner, candidate_rows) {
                Ok(protocol) => protocol,
                Err(ReturnedVisRefusal::Unavailable(error)) => return Err(error),
                Err(ReturnedVisRefusal::Underived(error)) => {
                    settlements.insert(owner.id(), ResponseOwnerSettlement::Excluded {
                        reason: ExcludedSettlement::Underived(error.to_string()),
                    });
                    continue;
                }
            };
            let mut protocol = protocol;
            let exits = protocol.contexts.iter().flat_map(|context| &context.members)
                .filter_map(|member| member.bracket)
                .collect::<BTreeSet<_>>();
            if !exits.is_empty() {
                for context in &mut protocol.contexts {
                    context.members.retain(|member| member.bracket.is_none());
                }
                bracket_exits.insert(owner.id(), exits);
            }
            if protocol.contexts.iter().all(|ctx| ctx.members.is_empty()) {
                settlements.insert(owner.id(), ResponseOwnerSettlement::RetOnly);
                continue;
            }
            let mut width = PendingVisFrameWidth {
                captures: 0,
                continuation_inputs: 0,
            };
            for member in protocol.contexts.iter().flat_map(|context| &context.members) {
                if member.relay {
                    let emitters = self.relay_emission_owners(member.origin)?;
                    if emitters.is_empty() {
                        return Err(planner_error("a returned relay has no emitting owner"));
                    }
                    for emitter in emitters {
                        let key = PendingVisRelayKey { origin: member.origin, owner: emitter };
                        let resume = self.relay_resume_verdict_with(member.origin, emitter, candidate_rows)?;
                        if let Some(previous) = relays.insert(key, resume.clone()) {
                            if previous != resume {
                                return Err(planner_error(
                                    "one relay member resumes two closed continuations",
                                ));
                            }
                        }
                    }
                    width.captures = width.captures.max(RELAY_PAYLOAD_WORDS);
                    continue;
                }
                let row = member.successor.as_ref().ok_or_else(|| {
                    planner_error("a pending-Vis member has no exact successor response row")
                })?;
                if row.id().ordinal() == u32::MAX {
                    return Err(planner_capacity_error("pending-Vis discriminant exhausted"));
                }
                width.captures = width.captures.max(u32::try_from(row.captures().len())
                    .map_err(|_| planner_capacity_error("pending-Vis capture run exhausted"))?);
                width.continuation_inputs = width.continuation_inputs.max(
                    u32::try_from(row.continuation_inputs().len())
                        .map_err(|_| planner_capacity_error("pending-Vis continuation input run exhausted"))?
                );
                let key = self.pending_vis_member_key(member.origin, Some(row.base_owner()))?;
                if let Some(previous) = members.insert(key, row.clone()) {
                    if previous.id() != row.id() {
                        return Err(planner_error("a pending-Vis occurrence has conflicting response-row identities"));
                    }
                }
            }
            if protocol.contexts.iter().flat_map(|context| &context.members)
                .any(|member| member.relay)
            {
                let mut effects = protocol.contexts.iter()
                    .flat_map(|context| &context.members)
                    .filter(|member| !member.relay)
                    .filter_map(|member| member.successor.as_ref().map(|row| row.effect_origin()))
                    .collect::<BTreeSet<_>>();
                // The initial owner is itself a checked Effect of the same
                // handler leaf, even when every returned member is a relay.
                effects.insert(owner.effect_origin());
                relay_arms.insert(owner.id(), self.relay_host_response_arms(&effects)?);
            }
            // The owner calls its K contexts. Source-result Call edges mark
            // exact raw units; detached continuation grafts need their own
            // continuation frame to carry a member minted below the worker
            // back to the owner. At this construction phase fusion is not yet
            // installed, so this pre-fusion population deliberately marks a
            // superset. It never selects or emits a response member.
            let member_origins = protocol.contexts.iter()
                .flat_map(|context| &context.members)
                .map(|member| member.origin)
                .collect::<BTreeSet<_>>();
            let mut graft_frames = self.prefusion_continuation_result_edges()?
                .into_iter()
                .filter(|edge| member_origins.contains(&edge.producer_construct_origin))
                .map(|edge| PendingVisFrameOwner::Continuation(edge.identity.target()))
                .collect::<BTreeSet<_>>();
            // A relay can be minted in an emitted specialization body even
            // when no prefusion result edge points at its construct. The
            // producer, not its eventual response row, needs the record tail.
            let origins = super::UnitEmissionOrigins::of(self)?;
            for relay in protocol.contexts.iter().flat_map(|context| &context.members)
                .filter(|member| member.relay)
            {
                for owner in super::emission_owners_containing(self, &origins, relay.origin)? {
                    graft_frames.insert(match owner {
                        super::ContinuationEmissionOwner::Predeclared(unit) =>
                            PendingVisFrameOwner::Unit(unit),
                        super::ContinuationEmissionOwner::Specialization(unit) =>
                            PendingVisFrameOwner::Continuation(unit),
                        super::ContinuationEmissionOwner::Fusion(unit) =>
                            PendingVisFrameOwner::Fusion(unit),
                        // The unit is defined and called under its own
                        // function, which is the frame's key at both ends.
                        super::ContinuationEmissionOwner::ClosureArgument(id) =>
                            PendingVisFrameOwner::Unit(self.closure_argument_function(id)?),
                    });
                }
            }
            let chain = std::iter::once(PendingVisFrameOwner::ResponseOwner(owner.id()))
                .chain(protocol.contexts.iter().map(|context|
                    PendingVisFrameOwner::Context(context.context)))
                .chain(protocol.contexts.iter().flat_map(|context|
                    context.returning_units.iter().copied().map(PendingVisFrameOwner::Unit)))
                .chain(graft_frames);
            for frame in chain {
                let entry = frames.entry(frame).or_insert(width);
                entry.captures = entry.captures.max(width.captures);
                entry.continuation_inputs = entry.continuation_inputs.max(width.continuation_inputs);
            }
            settlements.insert(owner.id(), ResponseOwnerSettlement::Protocol);
            owners.insert(owner.id(), protocol);
        }
        // Rows occupy ordinal + 1. Relays follow all rows in (origin, owner) order.
        let exhausted = || planner_capacity_error("pending-Vis discriminant exhausted");
        let mut next = match members.values().map(|row| row.id().ordinal()).max() {
            Some(ordinal) => ordinal.checked_add(2).ok_or_else(exhausted)?,
            None => 1,
        };
        let mut numbered = BTreeMap::new();
        for (key, resume) in relays {
            numbered.insert(key, PendingVisRelay { discriminant: next, resume });
            next = next.checked_add(1).ok_or_else(exhausted)?;
        }
        let kept_members = self.kept_returned_vis_members(&owners, &numbered)?;
        Ok(PendingVisSettlements {
            protocol: (!owners.is_empty()).then_some(PendingVisRecordProtocol {
                owners,
                members,
                relays: numbered,
                kept_members,
                relay_arms,
                frames,
            }),
            owners: settlements,
            bracket_exits,
        })
    }

    /// The relay copies that keep the member they wrap.
    ///
    /// A continuation unit that a generated context emits wraps the effect its
    /// producer construct returned. The contexts of that specialization read
    /// the copy, and each lists either the bare producer or the relay. The
    /// record holds one number, so all of them must agree. A copy that any
    /// other owner emits is listed as a relay by the walk that passes its bind.
    fn kept_returned_vis_members(
        &self,
        owners: &BTreeMap<StaticResponseContinuationId, ReturnedVisProtocol>,
        relays: &BTreeMap<PendingVisRelayKey, PendingVisRelay>,
    ) -> Result<BTreeSet<PendingVisRelayKey>, CraneliftBackendError> {
        let mut kept = BTreeSet::new();
        if relays.is_empty() {
            return Ok(kept);
        }
        let units = self.continuation_units()?;
        let enclosing = self
            .continuation_contexts()?
            .iter()
            .map(|context| (context.id(), context.enclosing_specialization()))
            .collect::<BTreeMap<_, _>>();
        for (key, relay) in relays {
            let super::ContinuationEmissionOwner::Specialization(minting) = key.owner else {
                continue;
            };
            let unit = units.iter().find(|unit| unit.id() == minting).ok_or_else(|| {
                planner_error("a relay copy's minting specialization was never interned")
            })?;
            let super::ContinuationEmissionOwner::Specialization(emitter) = unit.emission_owner()
            else {
                continue;
            };
            let producer = unit.producer_construct_origin();
            let mut verdicts = BTreeSet::new();
            for context in owners.values().flat_map(|owner| &owner.contexts)
                .filter(|context| enclosing.get(&context.context) == Some(&emitter))
            {
                let bare = context.members.iter()
                    .find(|member| member.origin == producer && !member.relay);
                let wrapped = context.members.iter()
                    .any(|member| member.origin == key.origin && member.relay);
                verdicts.insert(match (bare, wrapped) {
                    (Some(member), false) => ReturnedVisCopyReader::Member(
                        member.successor.as_ref().map(StaticResponseContinuation::id),
                    ),
                    (None, true) => ReturnedVisCopyReader::Relay,
                    (None, false) => ReturnedVisCopyReader::Neither,
                    (Some(_), true) => return Err(planner_error(
                        "one returned Vis copy is read under two member numbers",
                    )),
                });
            }
            if verdicts.len() > 1 {
                return Err(planner_error(
                    "one returned Vis copy is read under two member numbers",
                ));
            }
            match verdicts.first() {
                Some(ReturnedVisCopyReader::Member(member)) => {
                    let resumed = match &relay.resume {
                        PendingVisRelayResume::Row { row, .. } => Some(row.id()),
                        PendingVisRelayResume::Trap(_) => None,
                    };
                    if member.is_none() || resumed != *member {
                        return Err(planner_error(
                            "a kept returned-Vis member resumes another row than its relay copy",
                        ));
                    }
                    kept.insert(*key);
                }
                Some(ReturnedVisCopyReader::Relay | ReturnedVisCopyReader::Neither) | None => {}
            }
        }
        Ok(kept)
    }

    /// The only permitted case exclusion: the *same* planned-result traversal
    /// proves the scrutinee's COMPLETE terminal inventory to be constructors.
    /// Unknown results keep all cases live rather than inventing deadness.
    fn returned_vis_scrutinee_constructors(
        &self,
        origin: StaticOriginId,
    ) -> Result<Option<BTreeSet<String>>, CraneliftBackendError> {
        let mut constructors = BTreeSet::new();
        for result in self.source_result_origins_in_owner_subtree(origin)? {
            match self.source_occurrence(result)? {
                RuntimeExpr::Construct { constructor, .. } => {
                    constructors.insert(constructor.as_str().to_owned());
                }
                RuntimeExpr::Call { .. }
                | RuntimeExpr::Value(_)
                | RuntimeExpr::Var(_)
                | RuntimeExpr::Effect { .. }
                | RuntimeExpr::Project { .. }
                | RuntimeExpr::PrimitiveCall { .. }
                | RuntimeExpr::DeclarationRef { .. }
                | RuntimeExpr::ImportedDeclarationRef { .. }
                | RuntimeExpr::Closure { .. }
                | RuntimeExpr::LexicalClosure { .. }
                | RuntimeExpr::Record { .. } => return Ok(None),
                RuntimeExpr::Trap(_) => {}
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
            }
        }
        Ok((!constructors.is_empty()).then_some(constructors))
    }

    /// Case selection shared by the returned-Vis and unit-answer walks.
    fn returned_vis_reachable_cases(
        &self,
        origin: StaticOriginId,
        cases: &[crate::RuntimeComputationalMatchCase],
        continuation_origins: &mut Option<BTreeSet<StaticOriginId>>,
    ) -> Result<Vec<usize>, CraneliftBackendError> {
        let scrutinee = self.child_static_origin(origin, 0)?;
        let possible = self.returned_vis_scrutinee_constructors(scrutinee)?;
        let initially_reachable = cases.iter().map(|case| possible
            .as_ref().is_none_or(|names| names.contains(case.constructor.as_str())))
            .collect::<Vec<_>>();
        let reentry = computational_match_can_reenter(
            self, origin, cases, &initially_reachable, continuation_origins,
        )?;
        Ok(initially_reachable.into_iter().enumerate()
            .filter_map(|(index, reachable)| (reachable || reentry).then_some(index))
            .collect())
    }

    /// A monotone walk of terminal source occurrences and forwarded generated
    /// results. Vis origins are minted at their actual Construct occurrence,
    /// never recovered from a merged ResultWord or its constructor tag.
    ///
    /// `unit_answer` marks an occurrence inside a unit whose call the emitter
    /// wraps in `Ret` (`k_context_own_unit_calls`). What such a unit returns is
    /// its own answer, so every form is accepted there. In the context's own code
    /// a variable or a field may hold a computation with a Vis not listed here.
    fn returned_vis_in_context(
        &self,
        body: StaticOriginId,
        units: &[EmittableUnit<'_>],
        edges: &[EmittableCallEdge],
        binders: &BTreeMap<StaticOriginId, CheckedBinderResolution>,
    ) -> Result<(BTreeSet<StaticOriginId>, BTreeSet<PredeclaredFunctionId>), CraneliftBackendError>
    {
        let wrapped = self.k_context_own_unit_calls(body, edges, binders)?;
        let mut pending = vec![(body, false)];
        let mut seen = BTreeSet::new();
        let mut returned = BTreeSet::new();
        let mut returning_units = BTreeSet::new();
        let mut continuation_origins = None;
        while let Some((origin, unit_answer)) = pending.pop() {
            if !seen.insert((origin, unit_answer)) {
                continue;
            }
            let child = |position| self.child_static_origin(origin, position);
            let expr = self.source_occurrence(origin)?;
            match expr {
                RuntimeExpr::CheckedBracketFinalizer { .. }
                | RuntimeExpr::CheckedJoinSite { .. }
                | RuntimeExpr::CheckedSubcontinuationFrame { .. }
                | RuntimeExpr::CheckedRecursiveInvocation { .. }
                | RuntimeExpr::CheckedComputationalIHSlots { .. } => pending.push((child(0)?, unit_answer)),
                RuntimeExpr::CheckedComputationalIHInvocation { .. } => {
                    // A computational IH is a recursor value in the
                    // invocation's environment, not an emitted call: lowering
                    // evaluates it inside the owning unit, so no call edge
                    // names it. Its complete application returns what the
                    // eliminator that bound it returns on the recursive child,
                    // whose constructor is unknown here, so every case of that
                    // eliminator is walked; `seen` closes the recursion. A
                    // callee that does not resolve to an IH by checked binder
                    // provenance takes the ordinary Call path, which refuses
                    // without an edge.
                    let call = child(0)?;
                    let binding = match self.source_occurrence(call)? {
                        RuntimeExpr::Call { .. } => binders
                            .get(&self.child_static_origin(call, 0)?)
                            .and_then(|resolution| match resolution.provenance {
                                CheckedBinderProvenance::InductionHypothesis(binding) => {
                                    Some(binding)
                                }
                                _ => None,
                            }),
                        _ => None,
                    };
                    let Some(binding) = binding else {
                        pending.push((call, unit_answer));
                        continue;
                    };
                    let frame = binding.frame_origin();
                    let RuntimeExpr::ComputationalMatch { cases, .. } =
                        self.source_occurrence(frame)?
                    else {
                        return Err(planner_error(format!(
                            "returned-Vis IH invocation at {origin:?} names a non-computational eliminator",
                        )));
                    };
                    for index in 0..cases.len() {
                        pending.push((self.child_static_origin(frame, 1 + index)?, unit_answer));
                    }
                }
                RuntimeExpr::Let { .. } => pending.push((child(1)?, unit_answer)),
                RuntimeExpr::If { .. } => {
                    pending.push((child(1)?, unit_answer));
                    pending.push((child(2)?, unit_answer));
                }
                RuntimeExpr::Match { cases, .. } => {
                    for index in 0..cases.len() {
                        pending.push((child(1 + index)?, unit_answer));
                    }
                }
                RuntimeExpr::ComputationalMatch { cases, .. } => {
                    for index in self.returned_vis_reachable_cases(
                        origin, cases, &mut continuation_origins,
                    )? {
                        pending.push((child(1 + index)?, unit_answer));
                    }
                }
                RuntimeExpr::Construct { constructor, .. }
                    if constructor == &self.process_symbols.itree_vis =>
                {
                    returned.insert(origin);
                }
                RuntimeExpr::Call { .. } => {
                    let callee = child(0)?;
                    // A direct lexical-closure call is keyed on its BODY
                    // occurrence by the emitted StaticBody edge, not on the
                    // enclosing closure-expression occurrence. A declaration
                    // call is keyed on its DeclarationRef occurrence instead.
                    let call_site = match self.source_occurrence(callee)? {
                        RuntimeExpr::Closure { .. } | RuntimeExpr::LexicalClosure { .. } => {
                            self.child_static_origin(callee, 0)?
                        }
                        _ => callee,
                    };
                    let targets = edges
                        .iter()
                        .filter(|edge| {
                            edge.call_site_origin() == call_site
                                && (edge.callee_origin() == call_site
                                    || edge.kind() == EmittableCallKind::Declaration)
                        })
                        .map(|edge| edge.callee())
                        .collect::<BTreeSet<_>>();
                    // A call of an admitted static closure formal has no call
                    // edge of its own. Its endpoints are the argument workers
                    // the formal is bound to in each specialization. Observed by
                    // `line_service_native_build_refuses_closure_argument_owned_plan`
                    // through the relay-promotion walk: without this fallback it
                    // refuses at the call of `next` at close_live (origin 590);
                    // without the curried arm, at `next live pending` (4090).
                    let targets = match targets.is_empty() {
                        true => match self.static_formal_call_targets(callee)? {
                            Some(targets) => targets,
                            None => self.static_formal_curried_call_targets(callee)?.unwrap_or_default(),
                        },
                        false => targets,
                    };
                    if targets.is_empty() {
                        return Err(planner_error(format!(
                            "returned-Vis generated Call at {origin:?} has an unknown endpoint",
                        )));
                    }
                    for target in targets {
                        returning_units.insert(target);
                        let body = units.iter().find(|unit| unit.function() == target)
                            .ok_or_else(|| planner_error(format!(
                                "returned-Vis Call at {origin:?} has no generated target {target:?}",
                            )))?.body_occurrence();
                        pending.push((body, unit_answer || wrapped.contains(&origin)));
                    }
                }
                RuntimeExpr::Construct { .. } | RuntimeExpr::Trap(_) => {}
                RuntimeExpr::Value(_)
                | RuntimeExpr::Var(_)
                | RuntimeExpr::Effect { .. }
                | RuntimeExpr::PrimitiveCall { .. }
                | RuntimeExpr::Record { .. }
                | RuntimeExpr::Project { .. }
                | RuntimeExpr::Closure { .. }
                | RuntimeExpr::LexicalClosure { .. }
                | RuntimeExpr::DeclarationRef { .. }
                | RuntimeExpr::ImportedDeclarationRef { .. } => {
                    // The answer of a unit whose call the emitter wraps in `Ret`
                    // is no `Vis` of this context: the elaborator lets only a
                    // unit that performs its computation end a continuation
                    // (`refuse_host_call_as_data`).
                    if !unit_answer {
                        return Err(unlisted_result(expr));
                    }
                }
            }
        }
        Ok((returned, returning_units))
    }

    /// Entry 17 (Architect evt_2m88vn1w3d9na): the unit/K protocol boundary,
    /// stated as a plan fact. A predeclared unit publishes its direct-style
    /// answer, while a K context's result seat publishes an ITree carrier. For
    /// every planned context that a response owner enters as a K context, this
    /// returns the Call occurrences in the context's OWN result walk whose
    /// checked call edge is a `Declaration` edge into a unit. An owner enters
    /// its installed row's K and then the K of every returned Vis it resumes;
    /// a successor row need not be installed, so both populations are read.
    /// The walk never descends into a unit body: a Call found inside a unit
    /// body is that unit's own answer, not this context's result.
    ///
    /// The Ret identity is the one the K row names (`row.k_ret_identity()`);
    /// rows that share a K context and disagree on it are a planner failure.
    pub(in crate::cranelift_backend) fn k_context_unit_answer_calls(
        &self,
    ) -> Result<Vec<KContextUnitAnswerCalls>, CraneliftBackendError> {
        let contexts = self.continuation_contexts()?;
        let edges = self.emittable_call_edges()?;
        let binders = build_checked_binder_provenance(self)?;
        let mut resumed = Vec::new();
        if let Some(protocol) = &self.pending_vis_settlements.protocol {
            resumed.extend(protocol.members.values());
            for relay in protocol.relays.values() {
                match &relay.resume {
                    PendingVisRelayResume::Row { row, .. } => resumed.push(row),
                    PendingVisRelayResume::Trap(_) => {}
                }
            }
        }
        let mut answers = Vec::new();
        for context in &contexts {
            let identities = self
                .static_response_continuations
                .iter()
                .chain(resumed.iter().copied())
                .filter(|row| row.k_context() == context.id())
                .map(|row| row.k_ret_identity())
                .collect::<Vec<_>>();
            let Some(k_ret_identity) = identities.first().copied() else {
                continue;
            };
            if identities.iter().any(|identity| *identity != k_ret_identity) {
                return Err(planner_error(format!(
                    "K context {:?} is named by response rows with distinct Ret identities",
                    context.id(),
                )));
            }
            let calls = self.k_context_own_unit_calls(
                context.worker_body_origin(),
                &edges,
                &binders,
            )?;
            if calls.is_empty() {
                continue;
            }
            answers.push(KContextUnitAnswerCalls {
                context: context.id(),
                enclosing: context.enclosing_specialization(),
                k_ret_identity,
                calls,
            });
        }
        Ok(answers)
    }

    /// The context's own result walk: the same result positions
    /// `returned_vis_in_context` follows, stopping at every Call. A Call whose
    /// checked edge is a `Declaration` into a unit is recorded; any other
    /// result occurrence is not a unit answer and is left as it is.
    fn k_context_own_unit_calls(
        &self,
        body: StaticOriginId,
        edges: &[EmittableCallEdge],
        binders: &BTreeMap<StaticOriginId, CheckedBinderResolution>,
    ) -> Result<BTreeSet<StaticOriginId>, CraneliftBackendError> {
        let mut pending = vec![body];
        let mut seen = BTreeSet::new();
        let mut calls = BTreeSet::new();
        let mut continuation_origins = None;
        while let Some(origin) = pending.pop() {
            if !seen.insert(origin) {
                continue;
            }
            let child = |position| self.child_static_origin(origin, position);
            match self.source_occurrence(origin)? {
                RuntimeExpr::CheckedBracketFinalizer { .. }
                | RuntimeExpr::CheckedJoinSite { .. }
                | RuntimeExpr::CheckedSubcontinuationFrame { .. }
                | RuntimeExpr::CheckedRecursiveInvocation { .. }
                | RuntimeExpr::CheckedComputationalIHSlots { .. } => pending.push(child(0)?),
                RuntimeExpr::CheckedComputationalIHInvocation { .. } => {
                    let call = child(0)?;
                    let binding = match self.source_occurrence(call)? {
                        RuntimeExpr::Call { .. } => binders
                            .get(&self.child_static_origin(call, 0)?)
                            .and_then(|resolution| match resolution.provenance {
                                CheckedBinderProvenance::InductionHypothesis(binding) => {
                                    Some(binding)
                                }
                                _ => None,
                            }),
                        _ => None,
                    };
                    let Some(binding) = binding else {
                        pending.push(call);
                        continue;
                    };
                    let frame = binding.frame_origin();
                    if let RuntimeExpr::ComputationalMatch { cases, .. } =
                        self.source_occurrence(frame)?
                    {
                        for index in 0..cases.len() {
                            pending.push(self.child_static_origin(frame, 1 + index)?);
                        }
                    }
                }
                RuntimeExpr::Let { .. } => pending.push(child(1)?),
                RuntimeExpr::If { .. } => {
                    pending.push(child(1)?);
                    pending.push(child(2)?);
                }
                RuntimeExpr::Match { cases, .. } => {
                    for index in 0..cases.len() {
                        pending.push(child(1 + index)?);
                    }
                }
                RuntimeExpr::ComputationalMatch { cases, .. } => {
                    for index in self.returned_vis_reachable_cases(
                        origin, cases, &mut continuation_origins,
                    )? {
                        pending.push(child(1 + index)?);
                    }
                }
                RuntimeExpr::Call { .. } => {
                    let callee = child(0)?;
                    let declared = edges.iter().any(|edge| {
                        edge.call_site_origin() == callee
                            && edge.kind() == EmittableCallKind::Declaration
                    });
                    if declared {
                        calls.insert(origin);
                    }
                }
                RuntimeExpr::Construct { .. }
                | RuntimeExpr::Trap(_)
                | RuntimeExpr::Value(_)
                | RuntimeExpr::Var(_)
                | RuntimeExpr::Effect { .. }
                | RuntimeExpr::PrimitiveCall { .. }
                | RuntimeExpr::Record { .. }
                | RuntimeExpr::Project { .. }
                | RuntimeExpr::Closure { .. }
                | RuntimeExpr::LexicalClosure { .. }
                | RuntimeExpr::DeclarationRef { .. }
                | RuntimeExpr::ImportedDeclarationRef { .. } => {}
            }
        }
        Ok(calls)
    }

    /// A returned Vis with no ordinary successor row is the plane's T1 edge
    /// (BodyExit -> Settlement) iff exactly one bracket instance settles at
    /// it and the returning owner is that instance's acquire or lies in its
    /// Body. Anything else stays underived; no ordinary row is consulted.
    ///
    /// The instances are those of the reading response owner's record
    /// identity: a region issued under a continuation call is the owner's only
    /// when the two share an emission root. An inline region carries no
    /// emission owner and is one record per settlement origin.
    fn returned_bracket_settlement(
        &self,
        reading: &StaticResponseContinuation,
        from: StaticOriginId,
        origin: StaticOriginId,
    ) -> Result<Option<super::brackets::BracketSettlementId>, CraneliftBackendError> {
        let mut matching = Vec::new();
        for region in &self.bracket_settlements.regions {
            if region.settlement != origin {
                continue;
            }
            if let super::brackets::BracketResponseContextKey::Continuation(identity) = &region.context {
                if !self.shares_emission_root(reading.base_owner(), identity.emission_owner())? {
                    continue;
                }
            }
            matching.push(region);
        }
        let mut instances = matching.into_iter();
        let Some(region) = instances.next() else { return Ok(None) };
        if instances.next().is_some() {
            return Err(planner_error(format!(
                "returned Vis {origin:?} names two bracket settlement instances",
            )));
        }
        if from != region.acquire && !region.body.contains(&from) {
            return Err(planner_error(format!(
                "returned bracket settlement {origin:?} is reached from outside its region",
            )));
        }
        #[cfg(feature = "px8-ds-test-support")]
        super::brackets::record_region_exit_owner(
            super::brackets::RegionExitPlane::ReturnedVisSettlement, origin, from,
        );
        Ok(Some(region.id))
    }

    /// Resolve a response owner's complete returned-Vis K-context fixpoint.
    /// Relay and derived successors remain members of the same protocol;
    /// derived successors keep their existing response-row identities.
    /// The address of a pending-Vis member copy emitted under `owner`: its
    /// origin and emission root. With no defining owner the address is the
    /// shared one, as for every Predeclared and Fusion root.
    pub(in crate::cranelift_backend) fn pending_vis_member_key(
        &self,
        origin: StaticOriginId,
        owner: Option<super::ContinuationEmissionOwner>,
    ) -> Result<PendingVisMemberKey, CraneliftBackendError> {
        let root = match owner {
            Some(owner) => match self.continuation_emission_root(owner)? {
                super::ContinuationEmissionOwner::ClosureArgument(id) => PendingVisMemberRoot::ClosureArgument(id),
                _ => PendingVisMemberRoot::Shared,
            },
            None => PendingVisMemberRoot::Shared,
        };
        Ok(PendingVisMemberKey { origin, root })
    }

    pub(in crate::cranelift_backend) fn returned_vis_protocol(
        &self,
        owner: &StaticResponseContinuation,
    ) -> Result<ReturnedVisProtocol, ReturnedVisRefusal> {
        self.returned_vis_protocol_with(owner, &CandidateRows::new())
    }

    /// The protocol is resolved for one installed owner row, named by its
    /// identity: every per-S copy shares the owner's Vis origin, so the
    /// origin alone would resolve each copy's protocol from another copy.
    pub(super) fn returned_vis_protocol_with(
        &self,
        owner: &StaticResponseContinuation,
        candidate_rows: &CandidateRows,
    ) -> Result<ReturnedVisProtocol, ReturnedVisRefusal> {
        let owner_vis = owner.vis_origin();
        let owner = self
            .static_response_continuations
            .iter()
            .find(|row| row.id() == owner.id() && row.vis_origin() == owner_vis)
            .ok_or_else(|| planner_error("returned-Vis protocol names no installed owner row"))?;
        #[cfg(feature = "px8-ds-test-support")]
        if FORCED_UNDERIVED_OWNER_VIS.with(std::cell::Cell::get) == Some(owner_vis.0) {
            return Err(planner_error(
                "test-forced underivable returned-Vis protocol",
            ).into());
        }
        let candidate_rows = self.candidate_rows(candidate_rows)?;
        let contexts = self.continuation_contexts()?;
        let units = self.emittable_units()?;
        let edges = self.emittable_call_edges()?;
        let binders = build_checked_binder_provenance(self)?;
        // Each pending context carries the Vis whose response continuation
        // it is: that Vis, not the protocol's root owner, returns a member.
        let mut pending = vec![(owner.k_context(), owner.vis_origin())];
        let mut seen = BTreeSet::new();
        let mut results = Vec::new();
        let mut excluded_by_relay = false;
        while let Some((context_id, returning)) = pending.pop() {
            if !seen.insert(context_id) {
                continue;
            }
            let context = contexts
                .iter()
                .find(|context| context.id() == context_id)
                .ok_or_else(|| {
                    planner_error("returned-Vis successor has no generated K context")
                })?;
            let (origins, returning_units) = self.returned_vis_in_context(
                context.worker_body_origin(),
                &units,
                &edges,
                &binders,
            )?;
            let mut members = Vec::new();
            for origin in origins {
                let RuntimeExpr::Construct { args, .. } = self.source_occurrence(origin)? else {
                    return Err(planner_error("returned-Vis origin is not a constructor").into());
                };
                if args.len() != 2 {
                    return Err(planner_error(
                        "returned-Vis construct does not have two fields",
                    ).into());
                }
                let operation = self.child_static_origin(origin, 0)?;
                let relay = matches!(self.source_occurrence(operation)?, RuntimeExpr::Var(_));
                if relay {
                    excluded_by_relay = true;
                }
                // Response rows are issued once per emission root: the
                // member's row is the copy of the owner's own record identity.
                let mut installed = false;
                for row in &self.static_response_continuations {
                    if row.vis_origin() == origin
                        && self.shares_emission_root(owner.base_owner(), row.base_owner())?
                    {
                        installed = true;
                        break;
                    }
                }
                let mut matches = Vec::new();
                for row in candidate_rows.iter() {
                    if row.vis_origin() == origin
                        && self.shares_emission_root(owner.base_owner(), row.base_owner())?
                    {
                        matches.push(row);
                    }
                }
                if matches.len() > 1 {
                    return Err(planner_error(
                        "returned Vis has ambiguous successor response rows",
                    ).into());
                }
                let successor = matches.first().map(|row| (*row).clone());
                let bracket = if relay || successor.is_some() { None } else {
                    self.returned_bracket_settlement(owner, returning, origin)?
                };
                if !relay && bracket.is_none() {
                    if !matches!(
                        self.source_occurrence(operation)?,
                        RuntimeExpr::Construct { .. }
                    ) {
                        return Err(planner_error(format!(
                            "returned Vis {origin:?} has no static operation constructor",
                        )).into());
                    }
                    let row = successor.as_ref().ok_or_else(|| {
                        planner_error(format!(
                            "returned Vis {origin:?} has no derivable successor response row",
                        ))
                    })?;
                    let RuntimeExpr::Effect { family, operation, .. } =
                        self.source_occurrence(row.effect_origin())?
                    else {
                        return Err(planner_error(format!(
                            "returned Vis {origin:?} successor row names no host effect",
                        )).into());
                    };
                    if *operation != row.operation() {
                        return Err(planner_error(format!(
                            "returned Vis {origin:?} successor row disagrees with its effect",
                        )).into());
                    }
                    // A represented operation with no native emitter has no
                    // seat by construction: refuse it by the typed lowering
                    // cause, keyed on its checked identity.
                    if !CRANELIFT_HOST_EFFECT_CONSUMERS_V1.contains(operation) {
                        return Err(ReturnedVisRefusal::Unavailable(represented_unavailable_lane(family, *operation)));
                    }
                    if !self.has_complete_host_effect_seat_plan(row) {
                        return Err(planner_error(format!(
                            "returned Vis {origin:?} has no planned host effect seat",
                        )).into());
                    }
                    pending.push((row.k_context(), row.vis_origin()));
                }
                members.push(ReturnedVisMember {
                    origin,
                    successor,
                    bracket,
                    installed,
                    relay,
                });
            }
            results.push(ReturnedVisContext {
                context: context_id,
                members,
                returning_units,
            });
        }
        results.sort_by_key(|context| context.context);
        Ok(ReturnedVisProtocol {
            owner: owner_vis,
            contexts: results,
            excluded_by_relay,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cranelift_backend::planning::{
        plan_static_transition_graph_with_symbols, AbiRootIngress,
    };
    use crate::{
        CheckedComputationalIHBinderMorphism, CheckedComputationalIHInvocationKind,
        NativeProcessSymbols, RuntimeComputationalMatchCase, RuntimeTrap, RuntimeTrapCode,
        RuntimeValue,
    };
    use std::collections::BTreeMap;

    /// Promise class: normative compatibility vector for the N0002 capacity
    /// family. Each reachable arithmetic guard sees its immediate predecessor,
    /// limit, first excess, empty input, and a farther excess. Every frame is
    /// present. At the four u32 arithmetic ceilings, an input that passes that
    /// guard may still fail a later addition or the i32 addressability ceiling;
    /// labels explain that ordering without pinning unstable error prose.
    #[test]
    fn pending_vis_frame_region_reports_capacity_at_each_width_guard() {
        let frame = PendingVisFrameOwner::Unit(PredeclaredFunctionId::for_test(0));
        let region = |base_bytes, captures, continuation_inputs| {
            let protocol = PendingVisRecordProtocol {
                owners: BTreeMap::new(),
                members: BTreeMap::new(),
                relays: BTreeMap::new(),
                kept_members: BTreeSet::new(),
                relay_arms: BTreeMap::new(),
                frames: BTreeMap::from([(
                    frame,
                    PendingVisFrameWidth {
                        captures,
                        continuation_inputs,
                    },
                )]),
            };
            protocol.frame_region(frame, base_bytes)
        };
        let fits = |label, base_bytes, captures, continuation_inputs| {
            assert!(
                region(base_bytes, captures, continuation_inputs)
                    .unwrap_or_else(|error| panic!("{label} must fit: {error:?}"))
                    .is_some(),
                "{label}: the frame must exist"
            );
        };
        let refuses_at = |label, base_bytes, captures, continuation_inputs, guard: &str| {
            let error = region(base_bytes, captures, continuation_inputs)
                .expect_err("the planned width must refuse");
            assert_eq!(error.code().as_str(), "N0002", "{label}, expected {guard}: {error:?}");
            let CraneliftBackendError::Unsupported(error) = error else {
                panic!("{label}: capacity must retain the Unsupported carrier");
            };
            assert_eq!(
                error.cause,
                crate::cranelift_backend::surface::LoweringCause::Capacity,
                "{label}: the carrier's cause must be capacity"
            );
            // The guard label above names the arithmetic expectation, not an
            // assertion about unstable refusal text. An individual cause
            // revert establishes which site's first-excess case is reached.
        };

        fits("empty frame", 0, 0, 0);
        let max_words = u32::MAX / 8;
        // The first neighbor below the checked-multiply ceiling fits the
        // whole frame; the ceiling itself passes multiplication but exceeds
        // the later frame-size addition.
        fits("word limit - 1", 0, 0, max_words - 1);
        refuses_at("word limit", 0, 0, max_words,
            "pending-Vis frame size exhausted");
        refuses_at("word limit + 1", 0, 0, max_words + 1,
            "pending-Vis frame word count exhausted");
        refuses_at("word oversized", 0, 0, u32::MAX,
            "pending-Vis frame word count exhausted");

        let max_discriminant_base = u32::MAX - 8;
        refuses_at("discriminant limit - 1", max_discriminant_base - 1, 0, 0,
            "pending-Vis frame offset exceeds addressable range");
        refuses_at("discriminant limit", max_discriminant_base, 0, 0,
            "pending-Vis frame offset exceeds addressable range");
        refuses_at("discriminant limit + 1", max_discriminant_base + 1, 0, 0,
            "pending-Vis discriminant offset exhausted");
        refuses_at("discriminant oversized", u32::MAX, 0, 0,
            "pending-Vis discriminant offset exhausted");

        fits("two captured words", 0, 2, 0);
        let max_capture_base = u32::MAX - 8 - 2 * 8;
        refuses_at("capture limit - 1", max_capture_base - 1, 2, 0,
            "pending-Vis frame offset exceeds addressable range");
        refuses_at("capture limit", max_capture_base, 2, 0,
            "pending-Vis frame offset exceeds addressable range");
        refuses_at("capture limit + 1", max_capture_base + 1, 2, 0,
            "pending-Vis capture offset exhausted");
        refuses_at("capture oversized", max_capture_base + 8, 2, 0,
            "pending-Vis capture offset exhausted");

        fits("empty continuation run", 0, 1, 0);
        let max_continuation_words = (u32::MAX - 16) / 8;
        fits("frame size limit - 1", 0, 1, max_continuation_words - 1);
        fits("frame size limit", 0, 1, max_continuation_words);
        refuses_at("frame size limit + 1", 0, 1, max_continuation_words + 1,
            "pending-Vis frame size exhausted");
        refuses_at("frame size oversized", 0, 1, max_words,
            "pending-Vis frame size exhausted");

        let max_addressable_base = (i32::MAX as u32) - 8;
        fits("addressable limit - 1", max_addressable_base - 1, 0, 0);
        fits("addressable limit", max_addressable_base, 0, 0);
        refuses_at("addressable limit + 1", max_addressable_base + 1, 0, 0,
            "pending-Vis frame offset exceeds addressable range");
        refuses_at("addressable oversized", (i32::MAX as u32) + 1, 0, 0,
            "pending-Vis frame offset exceeds addressable range");
    }

    fn with_returned_vis_ih_fixture(
        callee_index: u32,
        check: impl FnOnce(&StaticTransitionPlan<'_>),
    ) {
        let mut symbols = NativeProcessSymbols::legacy_prelude();
        symbols.itree_vis = "ctor:fixture::ITree::Vis".to_string();
        let zero = "ctor:fixture::Nat::Zero";
        let suc = "ctor:fixture::Nat::Suc";
        let entry = RuntimeExpr::ComputationalMatch {
            scrutinee: Box::new(RuntimeExpr::Construct {
                constructor: suc.into(),
                args: vec![RuntimeExpr::Construct {
                    constructor: zero.into(),
                    args: vec![],
                }],
            }),
            cases: vec![
                RuntimeComputationalMatchCase {
                    constructor: zero.into(),
                    argument_binders: 0,
                    recursive_positions: vec![],
                    lifted_host_positions: Vec::new(),
                    body: RuntimeExpr::Construct {
                        constructor: symbols.itree_vis.clone(),
                        args: vec![
                            RuntimeExpr::Construct {
                                constructor: "ctor:fixture::Op::Request".into(),
                                args: vec![],
                            },
                            RuntimeExpr::Value(RuntimeValue::Unknown),
                        ],
                    },
                },
                RuntimeComputationalMatchCase {
                    constructor: suc.into(),
                    argument_binders: 1,
                    recursive_positions: vec![0],
                    lifted_host_positions: Vec::new(),
                    body: RuntimeExpr::Let {
                        // Put an IH-resolved Var in the plan outside the result
                        // path, without changing the scalar bound for the call.
                        value: Box::new(RuntimeExpr::Let {
                            value: Box::new(RuntimeExpr::Var(0)),
                            body: Box::new(RuntimeExpr::Value(RuntimeValue::Int(0.into()))),
                        }),
                        body: Box::new(RuntimeExpr::CheckedComputationalIHInvocation {
                            call_template_id: 0,
                            checked_occurrence_path: vec![],
                            kind: CheckedComputationalIHInvocationKind::OrdinaryApplication,
                            binder_morphism: CheckedComputationalIHBinderMorphism {
                                method_argument_count: 1,
                                method_ih_count: 1,
                                source_start: 1,
                                source_binder_index: 1,
                                runtime_binder_index: 1,
                            },
                            body: Box::new(RuntimeExpr::Call {
                                callee: Box::new(RuntimeExpr::Var(callee_index)),
                                args: vec![],
                            }),
                        }),
                    },
                },
            ],
            default: RuntimeTrap {
                code: RuntimeTrapCode::PatternMatchFailure,
                message: "unexpected constructor".into(),
            },
        };
        let plan = plan_static_transition_graph_with_symbols(
            &entry,
            &BTreeMap::new(),
            &symbols,
            AbiRootIngress::Value,
            true,
        )
        .expect("computational-match fixture plans");
        check(&plan);
    }

    // Durable invariant: a complete IH's result comes from a recursive child,
    // not from repeating the case selection on the original scrutinee.
    #[test]
    fn returned_vis_from_an_ih_includes_the_originally_unselected_base_case() {
        with_returned_vis_ih_fixture(1, |plan| {
            let root = plan.root_static_origin().expect("match origin");
            let vis = plan.child_static_origin(root, 1).expect("base case origin");
            let units = plan.emittable_units().expect("units");
            let edges = plan.emittable_call_edges().expect("edges");
            let binders = build_checked_binder_provenance(plan).expect("binder provenance");
            let (returned, returning_units) = plan
                .returned_vis_in_context(root, &units, &edges, &binders)
                .expect("the checked IH returns the base case's Vis");
            assert_eq!(returned, BTreeSet::from([vis]));
            assert!(
                returning_units.is_empty(),
                "an IH is not an emitted unit call"
            );
        });
    }

    // Durable invariant: only provenance at the callee's origin can select an
    // IH endpoint, even when another occurrence in the plan resolves to an IH.
    #[test]
    fn returned_vis_refuses_an_edgeless_non_ih_under_the_invocation_wrapper() {
        with_returned_vis_ih_fixture(0, |plan| {
            let root = plan.root_static_origin().expect("match origin");
            let recursive_case = plan.child_static_origin(root, 2).expect("recursive case");
            let scalar_value = plan
                .child_static_origin(recursive_case, 0)
                .expect("scalar-producing let");
            let unrelated_ih = plan
                .child_static_origin(scalar_value, 0)
                .expect("unrelated IH read");
            let invocation = plan
                .child_static_origin(recursive_case, 1)
                .expect("invocation");
            let call = plan
                .child_static_origin(invocation, 0)
                .expect("wrapped call");
            let callee = plan.child_static_origin(call, 0).expect("callee");
            let units = plan.emittable_units().expect("units");
            let edges = plan.emittable_call_edges().expect("edges");
            let binders = build_checked_binder_provenance(plan).expect("binder provenance");
            assert!(matches!(
                binders[&callee].provenance,
                CheckedBinderProvenance::Ordinary
            ));
            assert_ne!(callee, unrelated_ih);
            assert!(matches!(
                binders[&unrelated_ih].provenance,
                CheckedBinderProvenance::InductionHypothesis(binding)
                    if binding.frame_origin() == root && binding.recursive_position() == 0
            ));
            let error = plan
                .returned_vis_in_context(root, &units, &edges, &binders)
                .expect_err("the ordinary binder must not acquire an IH endpoint");
            assert!(
                error.to_string().contains(&format!(
                    "returned-Vis generated Call at {call:?} has an unknown endpoint"
                )),
                "unexpected refusal: {error}"
            );
        });
    }

    /// Promise class: durable invariant. The outer result is a generated
    /// call, not a Vis site. Its callee's returned construct is the only Vis
    /// source. Omitting forwarded call edges must make this pin red; omitting
    /// the edge from the plan altogether must refuse an unknown endpoint.
    #[test]
    fn returned_vis_from_generated_call_is_the_callees_occurrence() {
        let vis = RuntimeExpr::Construct {
            constructor: "ctor:fixture::ITree::Vis".to_string(),
            args: vec![
                RuntimeExpr::Construct {
                    constructor: "ctor:fixture::Op::Request".to_string(),
                    args: vec![],
                },
                RuntimeExpr::Value(RuntimeValue::Unknown),
            ],
        };
        let entry = RuntimeExpr::Call {
            callee: Box::new(RuntimeExpr::LexicalClosure {
                captures: vec![],
                params: vec![],
                body: Box::new(vis),
            }),
            args: vec![],
        };
        let mut symbols = NativeProcessSymbols::legacy_prelude();
        symbols.itree_vis = "ctor:fixture::ITree::Vis".to_string();
        let plan = plan_static_transition_graph_with_symbols(
            &entry,
            &BTreeMap::new(),
            &symbols,
            AbiRootIngress::Value,
            true,
        )
        .expect("closed generated-call fixture plans");
        let units = plan.emittable_units().expect("generated unit population");
        let edges = plan
            .emittable_call_edges()
            .expect("generated call-edge population");
        let root = plan.root_static_origin().expect("call occurrence");
        let callee_body = units
            .iter()
            .find(|unit| unit.body_occurrence() != root)
            .expect("the callee has a distinct source body")
            .body_occurrence();
        let observed = plan
            .returned_vis_in_context(
                root,
                &units,
                &edges,
                &build_checked_binder_provenance(&plan).expect("binder provenance"),
            )
            .expect("the generated result is forwarded");
        assert_eq!(observed.0, BTreeSet::from([callee_body]));
        assert_eq!(
            observed.1.len(),
            1,
            "the returned unit call is on the chain"
        );
        assert!(plan
            .returned_vis_in_context(
                root,
                &units,
                &[],
                &build_checked_binder_provenance(&plan).expect("binder provenance")
            )
            .expect_err("a missing generated edge must refuse")
            .to_string()
            .contains("unknown endpoint"));
    }
}
