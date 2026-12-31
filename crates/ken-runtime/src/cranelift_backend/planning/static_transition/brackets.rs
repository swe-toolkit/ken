//! Compiler-only, checked-marker bracket settlement authority.
//!
//! A region is a static body set; response contexts distinguish executions at
//! its marked settlement Vis. Host operation identities never discover regions.

use std::collections::{BTreeMap, BTreeSet};

use super::closure::CaseEmissionStatus;
use super::continuations::{ContinuationCallIdentity, ContinuationEmissionOwner};
use super::{planner_capacity_error, planner_error, CraneliftBackendError, StaticOriginId,
    StaticTransitionPlan};
use crate::cranelift_backend::surface::{LoweringCause, unsupported};
use crate::{CheckedBracketMarkRole, CheckedBracketRegionMarker,
    CheckedComputationalIHInvocationKind, NativeProcessSymbols, RuntimeDeclaration,
    RuntimeDeclarationKind, RuntimeExpr, RuntimeSymbol};

/// Which planning plane named a static region exit's owner.
#[cfg(feature = "px8-ds-test-support")]
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum RegionExitPlane {
    /// The positional return fold a region's settlement resumes through.
    ReturnFold,
    /// The Vis whose response returns a region's settlement.
    ReturnedVisSettlement,
}

/// Typed test-only evidence of one (static region exit, owner) pair. The exit
/// is the region's settlement Vis; the owner is the fold or the returning Vis
/// the named plane keyed it on.
#[cfg(feature = "px8-ds-test-support")]
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct RegionExitOwnerObservation {
    pub plane: RegionExitPlane,
    pub exit: u32,
    pub owner: u32,
}

#[cfg(feature = "px8-ds-test-support")]
thread_local! {
    static REGION_EXIT_OWNERS:
        std::cell::RefCell<Option<std::collections::BTreeSet<RegionExitOwnerObservation>>> =
        const { std::cell::RefCell::new(None) };
}

#[cfg(feature = "px8-ds-test-support")]
pub fn with_region_exit_owner_observations<T>(operation: impl FnOnce() -> T)
    -> (T, Vec<RegionExitOwnerObservation>)
{
    REGION_EXIT_OWNERS.with(|slot| {
        assert!(slot.borrow().is_none(), "region exit observations cannot nest");
        *slot.borrow_mut() = Some(std::collections::BTreeSet::new());
    });
    let result = operation();
    let observations = REGION_EXIT_OWNERS.with(|slot| slot.borrow_mut().take().unwrap());
    (result, observations.into_iter().collect())
}

#[cfg(feature = "px8-ds-test-support")]
pub(super) fn record_region_exit_owner(
    plane: RegionExitPlane, exit: StaticOriginId, owner: StaticOriginId,
) {
    REGION_EXIT_OWNERS.with(|slot| {
        if let Some(observed) = slot.borrow_mut().as_mut() {
            observed.insert(RegionExitOwnerObservation { plane, exit: exit.0, owner: owner.0 });
        }
    });
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) struct BracketRoles {
    ret: RuntimeSymbol,
    vis: RuntimeSymbol,
    in_l: RuntimeSymbol,
    result_err: RuntimeSymbol,
    result_ok: RuntimeSymbol,
    completed: RuntimeSymbol,
    would_block: RuntimeSymbol,
}

impl From<&NativeProcessSymbols> for BracketRoles {
    fn from(symbols: &NativeProcessSymbols) -> Self {
        Self {
            ret: symbols.itree_ret.clone(), vis: symbols.itree_vis.clone(),
            in_l: symbols.coproduct_in_l.clone(), result_err: symbols.result_err.clone(),
            result_ok: symbols.result_ok.clone(),
            completed: symbols.px12_nonblocking_symbols[0].clone(),
            would_block: symbols.px12_nonblocking_symbols[1].clone(),
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(in crate::cranelift_backend) struct BracketSettlementId(u32);

impl BracketSettlementId {
    pub(in crate::cranelift_backend) fn ordinal(self) -> u32 { self.0 }

    fn next(size: usize) -> Result<Self, CraneliftBackendError> {
        Ok(Self(u32::try_from(size).map_err(|_| {
            planner_capacity_error("bracket settlement identity exhausted")
        })?))
    }
}

#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(in crate::cranelift_backend) enum BracketResponseContextKey {
    Inline {
        producer_call_origin: StaticOriginId,
        response_origin: StaticOriginId,
        vis_origin: StaticOriginId,
        operation_root_origin: StaticOriginId,
    },
    Continuation(super::ContinuationCallIdentity),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum BracketBodyExitClass {
    ReturnedValue,
    ReturnedBodyError,
    ControlledTrap,
}

#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(super) struct BracketRegionKey {
    owner: RuntimeSymbol,
    ok_resource_binder_path: Vec<usize>,
}

impl From<&CheckedBracketRegionMarker> for BracketRegionKey {
    fn from(marker: &CheckedBracketRegionMarker) -> Self {
        Self {
            owner: marker.owner.clone(),
            ok_resource_binder_path: marker.ok_resource_binder_path.clone(),
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(in crate::cranelift_backend) struct BracketSettlementRegion {
    pub(super) id: BracketSettlementId,
    pub(super) parent: Option<BracketSettlementId>,
    pub(super) key: BracketRegionKey,
    pub(super) context: BracketResponseContextKey,
    pub(super) acquire: StaticOriginId,
    pub(super) acquire_dispatch: StaticOriginId,
    pub(super) acquire_failure_resume: StaticOriginId,
    pub(super) body_entry: StaticOriginId,
    pub(super) body: BTreeSet<StaticOriginId>,
    pub(super) body_exit: StaticOriginId,
    pub(super) returned_classes: [BracketBodyExitClass; 2],
    pub(super) settlement: StaticOriginId,
    pub(super) outcome_merge: StaticOriginId,
    pub(super) resume: StaticOriginId,
    pub(super) controlled_trap_edges: Vec<StaticOriginId>,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(in crate::cranelift_backend) struct BracketSettlementPlan {
    pub(super) roles: Option<BracketRoles>,
    pub(super) regions: Vec<BracketSettlementRegion>,
}

/// The checked, closed settlement authority made available to emission. In
/// particular, a source origin is never enough to pick between two context
/// instances at the same S: `settlement_at` refuses that collapse.
#[derive(Clone, Debug, Default)]
pub(in crate::cranelift_backend) struct BracketSettlementControlView {
    regions: BTreeMap<BracketSettlementId, BracketSettlement>,
    by_settlement: BTreeMap<StaticOriginId, Vec<BracketSettlementId>>,
    clauses_inside: BTreeMap<StaticOriginId, BTreeSet<BracketSettlementId>>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(in crate::cranelift_backend) enum BracketSettlementMode {
    InPlace,
    Deferred,
}

#[derive(Clone, Debug)]
pub(in crate::cranelift_backend) struct BracketSettlement {
    id: BracketSettlementId,
    parent: Option<BracketSettlementId>,
    acquire_dispatch: StaticOriginId,
    settlement: StaticOriginId,
    clause_origin: Option<StaticOriginId>,
    clause_scrutinee: BTreeSet<StaticOriginId>,
    /// The part of `clause_scrutinee` whose answer is an operand there, so that
    /// it never reaches the return clause. See [`answer_places`].
    clause_operands: BTreeSet<StaticOriginId>,
    body_exit: StaticOriginId,
    outcome_merge: StaticOriginId,
    resume: StaticOriginId,
    mode: BracketSettlementMode,
    row: Option<super::responses::StaticResponseContinuation>,
    /// Where the row's K call is emitted, read once from the placement
    /// authority. The settlement gate compares against this alone.
    k_placement: Option<ContinuationEmissionOwner>,
    /// An owner-less root performs the release here but enters K through its
    /// existing generated context, rather than emitting the body a second time.
    k_transfer_claims: Option<Vec<super::continuations::ContinuationEnvironmentClaim>>,
    /// Every returned-exit owner at the nearest region, own or ancestor, that
    /// has any. Each one returns into this one settlement.
    response_owners: BTreeSet<super::responses::StaticResponseContinuationId>,
}

impl BracketSettlement {
    pub(in crate::cranelift_backend) fn id(&self) -> BracketSettlementId { self.id }
    pub(in crate::cranelift_backend) fn is_nested(&self) -> bool { self.parent.is_some() }
    pub(in crate::cranelift_backend) fn k_transfer_claims(&self)
        -> Option<&[super::continuations::ContinuationEnvironmentClaim]> {
        self.k_transfer_claims.as_deref()
    }
    pub(in crate::cranelift_backend) fn k_transfer_pair(&self)
        -> Option<(&ContinuationCallIdentity, super::continuations::ContinuationContextId)> {
        let row = self.row.as_ref()?;
        self.k_transfer_claims.as_ref()?;
        Some((row.k_identity(), row.k_context()))
    }
    pub(in crate::cranelift_backend) fn settlement(&self) -> StaticOriginId { self.settlement }
    pub(in crate::cranelift_backend) fn k_placement(&self) -> Option<ContinuationEmissionOwner> { self.k_placement }
    pub(in crate::cranelift_backend) fn clause_origin(&self) -> Option<StaticOriginId> { self.clause_origin }
    pub(in crate::cranelift_backend) fn clause_scrutinee_contains(&self, head: StaticOriginId) -> bool {
        self.clause_scrutinee.contains(&head)
    }
    /// Whether the answer of the code at `origin` is an operand in the clause's
    /// scrutinee and not an answer of the bracket's body.
    pub(in crate::cranelift_backend) fn clause_operand(&self, origin: StaticOriginId) -> bool {
        self.clause_operands.contains(&origin)
    }
    pub(in crate::cranelift_backend) fn body_exit(&self) -> StaticOriginId { self.body_exit }
    pub(in crate::cranelift_backend) fn outcome_merge(&self) -> StaticOriginId { self.outcome_merge }
    pub(in crate::cranelift_backend) fn resume(&self) -> StaticOriginId { self.resume }
    pub(in crate::cranelift_backend) fn mode(&self) -> BracketSettlementMode { self.mode }
    pub(in crate::cranelift_backend) fn row(&self) -> Option<&super::responses::StaticResponseContinuation> {
        self.row.as_ref()
    }
    pub(in crate::cranelift_backend) fn response_owners(&self)
        -> &BTreeSet<super::responses::StaticResponseContinuationId> { &self.response_owners }
}

/// The response owners that return into one region's settlement, at the nearest
/// region, own or ancestor, that has any, and the mode they give it.
fn region_settlement(
    plan: &StaticTransitionPlan<'_>,
    region: BracketSettlementId,
) -> Result<
    (BTreeSet<super::responses::StaticResponseContinuationId>, BracketSettlementMode),
    CraneliftBackendError,
> {
    let mut cursor = Some(region);
    let mut owners = BTreeSet::new();
    while let Some(id) = cursor {
        let current = plan.bracket_settlements.regions.iter()
            .find(|candidate| candidate.id == id)
            .ok_or_else(|| planner_error("a bracket ancestor has no region"))?;
        if owners.is_empty() {
            owners.extend(plan.pending_vis_settlements.bracket_exits.iter()
                .filter(|(_, exits)| exits.contains(&id))
                .map(|(owner, _)| *owner));
        }
        cursor = current.parent;
    }
    let mode = if owners.is_empty() {
        BracketSettlementMode::Deferred
    } else {
        BracketSettlementMode::InPlace
    };
    #[cfg(feature = "px8-ds-test-support")]
    let mode = if std::env::var_os("RT_RECUT_FORCE_DEFERRED").is_some() {
        BracketSettlementMode::Deferred
    } else {
        mode
    };
    Ok((owners, mode))
}

/// Whether a settled root enters its K through K's generated context. Every
/// other region with a row lowers the K body where it settles.
fn k_is_transferred(
    mode: BracketSettlementMode,
    parent: Option<BracketSettlementId>,
    placement: ContinuationEmissionOwner,
) -> bool {
    mode == BracketSettlementMode::Deferred
        && parent.is_none()
        && matches!(placement, ContinuationEmissionOwner::Predeclared(_)
            | ContinuationEmissionOwner::ClosureArgument(_))
}

impl StaticTransitionPlan<'_> {
    /// (owner in force, K body) of every bracket whose settlement lowers its K
    /// in place. The owner is the placement `settle_bracket_at_source` checks.
    pub(super) fn settled_in_place_bracket_ks(
        &self,
    ) -> Result<Vec<(ContinuationEmissionOwner, StaticOriginId)>, CraneliftBackendError> {
        let mut ks = Vec::new();
        for region in &self.bracket_settlements.regions {
            let Some(row) = self.bracket_rows.get(&region.id) else {
                continue;
            };
            let placement = self.k_emission_placement(row.k_identity())?;
            let (_, mode) = region_settlement(self, region.id)?;
            if !k_is_transferred(mode, region.parent, placement) {
                ks.push((placement, row.k_body_origin()));
            }
        }
        Ok(ks)
    }
}

impl BracketSettlementControlView {
    pub(in crate::cranelift_backend) fn from_plan(
        plan: &StaticTransitionPlan<'_>,
    ) -> Result<Self, CraneliftBackendError> {
        let mut view = Self::default();
        let parents = if plan.bracket_settlements.regions.is_empty() {
            ParentMap::new()
        } else {
            parents(plan)?
        };
        let mut bodies = if plan.bracket_settlements.regions.is_empty() {
            BTreeSet::new()
        } else {
            plan.emittable_units()?.into_iter()
                .map(|unit| unit.body_occurrence()).collect::<BTreeSet<_>>()
        };
        bodies.extend(plan.continuation_contexts.iter().map(|context| context.worker_body_origin));
        for region in &plan.bracket_settlements.regions {
            // A return clause is the ComputationalMatch whose case 0 is S. A
            // region whose S sits in a plain Match arm or a closure body
            // settles in line: it has no return clause and nothing to check.
            let clause_origin = match parents.get(&region.settlement) {
                Some(&(origin, 1)) if matches!(expr(plan, origin)?,
                    RuntimeExpr::ComputationalMatch { cases, .. } if !cases.is_empty()) => Some(origin),
                _ => None,
            };
            let mut clause_scrutinee = BTreeSet::new();
            let mut clause_operands = BTreeSet::new();
            if let Some(clause_origin) = clause_origin {
                (clause_scrutinee, clause_operands) =
                    answer_places(plan, child(plan, clause_origin, 0)?)?;
                // A fold in an operand that answers with an action is a bind that the
                // program keeps. Native code cannot build the steps after its first one,
                // so it owes the clause like any claim, and is refused without it.
                for origin in clause_operands.clone() {
                    if answers_with_an_action(plan, origin)? {
                        clause_operands.remove(&origin);
                    }
                }
                for &body in &bodies {
                    let mut cursor = Some(clause_origin);
                    while let Some(origin) = cursor {
                        if origin == body {
                            view.clauses_inside.entry(body).or_default().insert(region.id);
                            break;
                        }
                        cursor = parents.get(&origin).map(|(parent, _)| *parent);
                    }
                }
            }
            let (owners, mode) = region_settlement(plan, region.id)?;
            let row = plan.bracket_rows.get(&region.id).cloned();
            // Every checked continuation row settles at its own marked S.
            // Only a root with an Inline context and no row keeps the driver route.
            if mode == BracketSettlementMode::Deferred && region.parent.is_some()
                && !matches!((&region.context, &row),
                    (BracketResponseContextKey::Continuation(identity), Some(row))
                        if row.vis_origin() == region.settlement
                            && row.k_identity() == identity)
            {
                return Err(planner_error("nested region has no settlement row"));
            }
            match (&region.context, &row) {
                (BracketResponseContextKey::Continuation(identity), Some(row))
                    if row.vis_origin() == region.settlement && row.k_identity() == identity => {}
                (BracketResponseContextKey::Inline { .. }, None)
                    if mode == BracketSettlementMode::Deferred => {}
                _ => return Err(planner_error("bracket row disagrees with its checked region")),
            }
            let k_placement = row
                .as_ref()
                .map(|row| plan.k_emission_placement(row.k_identity()))
                .transpose()?;
            let k_transfer_claims = match (&row, k_placement) {
                (Some(row), Some(emitter)) if k_is_transferred(mode, region.parent, emitter) => {
                    let body = row.k_body_origin();
                    let contexts = plan.continuation_contexts()?;
                    let context = match emitter {
                        // A predeclared K body has exactly one generated context
                        // and no other emission.
                        ContinuationEmissionOwner::Predeclared(_) => {
                            let mut matching = contexts.iter().filter(|context|
                                context.worker_body_origin() == body);
                            let context = matching.next().ok_or_else(||
                                planner_error("a root bracket K has no generated context"))?;
                            if matching.next().is_some()
                                || !plan.template_only_worker_bodies()?.contains(&body)
                            {
                                return Err(planner_error("a root bracket K has no unique context emission"));
                            }
                            context
                        }
                        // A closure-argument K body is specialized once per
                        // instance, so uniqueness by body does not hold: select
                        // the row's own context by identity. The emitter's
                        // discharge verification (every call to this context in
                        // the emission instance is a recorded discharge) makes
                        // the transfer the single K entry.
                        _ => {
                            let mut matching = contexts.iter().filter(|context|
                                context.id() == row.k_context());
                            let context = matching.next().ok_or_else(||
                                planner_error("a root bracket K has no generated context"))?;
                            if matching.next().is_some() || context.worker_body_origin() != body {
                                return Err(planner_error("a root bracket K has no unique context emission"));
                            }
                            context
                        }
                    };
                    if context.id() != row.k_context()
                        || context.enclosing_specialization() != row.k_specialization()
                    {
                        return Err(planner_error("a root bracket K has no unique context emission"));
                    }
                    plan.continuation_context_parameter_members(row.k_context())?;
                    let units = &plan.continuation_specializations;
                    let unit = units.get(row.k_specialization().0 as usize)
                        .ok_or_else(|| planner_error("a bracket K has no selecting specialization"))?;
                    let frame = super::continuations::emitter_frame_for_owner(units, emitter)?;
                    let captures = context.captures()?;
                    if captures.len() != context.header().captures as usize {
                        return Err(planner_error("a bracket K has an incomplete Capture run"));
                    }
                    Some(captures.iter().map(|capture| {
                        super::per_emitter_availability::point_claim(
                            plan, unit, &capture.requested_source_slot(), region.settlement, &frame,
                        )?.map_err(|reason| planner_error(format!(
                            "a root bracket K capture {} is unavailable at S: {reason:?}",
                            capture.ordinal,
                        )))
                    }).collect::<Result<Vec<_>, _>>()?)
                }
                _ => None,
            };
            if view.regions.insert(region.id, BracketSettlement {
                id: region.id, parent: region.parent,
                acquire_dispatch: region.acquire_dispatch,
                settlement: region.settlement, clause_origin, clause_scrutinee, clause_operands,
                body_exit: region.body_exit, outcome_merge: region.outcome_merge,
                resume: region.resume, mode, row, k_placement, k_transfer_claims,
                response_owners: owners,
            }).is_some() {
                return Err(planner_error("two bracket regions share one identity"));
            }
            view.by_settlement.entry(region.settlement).or_default().push(region.id);
        }
        if view.regions.len() != plan.bracket_settlements.regions.len()
            || plan.bracket_rows.keys().any(|id| !view.regions.contains_key(id)) {
            return Err(planner_error("a marked row has no bracket region"));
        }
        Ok(view)
    }

    /// Every region, keyed by its own identity. Planning-private: a raw
    /// iteration crosses emission instances (step 7, Architect
    /// evt_5gv5rwp6m516m); lowering reads [`Self::regions_at`].
    pub(in crate::cranelift_backend::planning) fn regions(&self)
        -> impl Iterator<Item = &BracketSettlement> { self.regions.values() }

    /// One region by its identity. A `BracketSettlementId` names one instance,
    /// so this lookup is not raw-keyed and stays visible to lowering.
    pub(in crate::cranelift_backend) fn region(&self, id: BracketSettlementId)
        -> Option<&BracketSettlement> { self.regions.get(&id) }

    /// Every region's identity, for the per-lowering claim ledger, which opens
    /// one claim per region instance. Identity-keyed, never looked up by a
    /// source origin.
    pub(in crate::cranelift_backend) fn region_identities(&self)
        -> impl Iterator<Item = &BracketSettlement> { self.regions.values() }

    fn candidates<'v, I: IntoIterator<Item = &'v BracketSettlementId>>(&'v self, ids: Option<I>)
        -> Result<Vec<&'v BracketSettlement>, CraneliftBackendError> {
        ids.into_iter().flatten().map(|id| self.regions.get(id).ok_or_else(||
            planner_error("a bracket settlement identity has no validated region")))
            .collect()
    }

    /// The regions emission instance `placement` lowers: those placed at it
    /// and every inline (row-less) region.
    pub(in crate::cranelift_backend) fn regions_at(
        &self, placement: Option<ContinuationEmissionOwner>,
    ) -> impl Iterator<Item = &BracketSettlement> {
        self.regions.values().filter(move |region| {
            bracket_region_selected(region.row.is_some(), region.k_placement, placement)
        })
    }

    /// Regions whose return clause is contained in the exact body now lowered,
    /// as instance `placement` sees them (step-7 item 3, clause projection per
    /// Architect evt_40nc8pd20mt4h item 2): placed at it, or inline.
    pub(in crate::cranelift_backend) fn clauses_inside_at(
        &self, body: StaticOriginId, placement: Option<ContinuationEmissionOwner>,
    ) -> Result<Vec<&BracketSettlement>, CraneliftBackendError> {
        let candidates = self.candidates(self.clauses_inside.get(&body))?
            .into_iter()
            .map(|region| Ok((region,
                region.clause_origin().ok_or_else(||
                    planner_error("a region filed under clauses_inside has no return clause"))?,
                region.row.is_some(), region.k_placement)))
            .collect::<Result<Vec<_>, CraneliftBackendError>>()?;
        project_bracket_clauses(&candidates, placement)
    }

    /// Whether `origin` dispatches the acquire of a region that settles, by its
    /// own row, in the emission placed at `placement`. Both arms then hand over a
    /// finished result, so the code after the bracket needs no copy per arm.
    /// A region without a row is left out: its release is built as a `Vis` that
    /// the code after the bracket performs.
    pub(in crate::cranelift_backend) fn settles_acquire_dispatched_at(
        &self, origin: StaticOriginId, placement: Option<ContinuationEmissionOwner>,
    ) -> bool {
        self.regions.values().any(|region| {
            region.acquire_dispatch == origin
                && region.row.is_some()
                && region.k_placement == placement
        })
    }

    /// Where the regions settle whose acquire `origin` dispatches, each by its
    /// own row.
    pub(in crate::cranelift_backend) fn placements_of_acquire_dispatched_at(
        &self,
        origin: StaticOriginId,
    ) -> impl Iterator<Item = ContinuationEmissionOwner> + '_ {
        self.regions
            .values()
            .filter(move |region| region.acquire_dispatch == origin && region.row.is_some())
            .filter_map(|region| region.k_placement)
    }

    /// The settlement region instance `placement` lowers at `origin` (item 3).
    pub(in crate::cranelift_backend) fn settlement_for(
        &self, origin: StaticOriginId, placement: Option<ContinuationEmissionOwner>,
    ) -> Result<Option<&BracketSettlement>, CraneliftBackendError> {
        let candidates = self.candidates(self.by_settlement.get(&origin))?;
        project_bracket_settlement(
            &candidates.iter().map(|region| (*region, region.row.is_some(), region.k_placement))
                .collect::<Vec<_>>(),
            placement,
        )
    }
}

/// Whether instance `placement` sees a region (Architect step-7 item 3): a
/// placed region (one with a row) only at its own K placement; an inline
/// region (no row, keyed by raw source origins, `k_placement = None`) at
/// every placement, as `settlement_at` returned it before the projection.
fn bracket_region_selected(
    row_some: bool,
    k_placement: Option<ContinuationEmissionOwner>,
    placement: Option<ContinuationEmissionOwner>,
) -> bool {
    !row_some || k_placement == placement
}

/// The per-instance settlement projection, a pure function of the regions at
/// one origin and the lowering's placement (Architect step-7 item 3).
///
/// - no candidate: `Ok(None)`;
/// - exactly one placed-at-`placement` or inline region: that region;
/// - two or more selected: a planner error;
/// - an inline region coexisting with a placed one: a planner error at every
///   placement;
/// - none selected while placed regions exist: the placement refusal, never
///   `Ok(None)`.
pub(super) fn project_bracket_settlement<T: Copy>(
    candidates: &[(T, bool, Option<ContinuationEmissionOwner>)],
    placement: Option<ContinuationEmissionOwner>,
) -> Result<Option<T>, CraneliftBackendError> {
    if candidates.is_empty() {
        return Ok(None);
    }
    // An inline region coexisting with a placed one at one origin refuses for
    // every placement, not only at the placed region's own: the inline arm
    // would otherwise be selected silently wherever the placed one is not.
    if candidates.iter().any(|(_, row_some, _)| !*row_some)
        && candidates.iter().any(|(_, row_some, _)| *row_some)
    {
        return Err(planner_error("an inline bracket region shares its settlement origin with a placed region"));
    }
    let mut selected = candidates.iter()
        .filter(|(_, row_some, k_placement)| bracket_region_selected(*row_some, *k_placement, placement));
    match (selected.next(), selected.next()) {
        (Some(only), None) => Ok(Some(only.0)),
        (Some(_), Some(_)) => Err(planner_error("two bracket regions share origin and placement")),
        (None, _) => Err(planner_error(
            "a marked bracket settlement is lowered outside its K call's emission placement",
        )),
    }
}

/// The per-instance `clauses_inside` projection: every region placed at
/// `placement` or inline. Distinct return clauses in one body are lawful;
/// one return clause seen twice at one placement, or one return clause
/// with both an inline and a placed region, refuses.
pub(super) fn project_bracket_clauses<T: Copy, K: Copy + Ord>(
    candidates: &[(T, K, bool, Option<ContinuationEmissionOwner>)],
    placement: Option<ContinuationEmissionOwner>,
) -> Result<Vec<T>, CraneliftBackendError> {
    let mut kinds: BTreeMap<K, (bool, bool)> = BTreeMap::new();
    for &(_, clause, row_some, _) in candidates {
        let entry = kinds.entry(clause).or_default();
        if row_some { entry.1 = true } else { entry.0 = true }
    }
    if kinds.values().any(|&(inline, placed)| inline && placed) {
        return Err(planner_error(
            "an inline bracket region shares its return clause with a placed region"));
    }
    let mut seen = BTreeSet::new();
    let mut selected = Vec::new();
    for &(region, clause, row_some, k_placement) in candidates {
        if !bracket_region_selected(row_some, k_placement, placement) { continue; }
        if !seen.insert(clause) {
            return Err(planner_error(
                "two bracket regions of one return clause are visible at one placement"));
        }
        selected.push(region);
    }
    Ok(selected)
}

#[derive(Clone, Debug)]
pub(super) struct BracketStaticRegion {
    pub(super) key: BracketRegionKey,
    pub(super) acquire: StaticOriginId,
    /// The Match on the acquire's response: its failure arm returns, and its
    /// other arm reaches the settlement.
    pub(super) acquire_dispatch: StaticOriginId,
    pub(super) acquire_failure_resume: StaticOriginId,
    pub(super) body_entry: StaticOriginId,
    pub(super) body: BTreeSet<StaticOriginId>,
    pub(super) settlement: StaticOriginId,
    pub(super) outcome_merge: StaticOriginId,
    pub(super) resume: StaticOriginId,
    pub(super) crossed_settlements: BTreeSet<StaticOriginId>,
    pub(super) parent: Option<usize>,
}

#[derive(Default)]
struct MarkGroup {
    acquire: Vec<(StaticOriginId, CheckedBracketRegionMarker)>,
    finalizers: Vec<(StaticOriginId, CheckedBracketRegionMarker)>,
}

type ParentMap = BTreeMap<StaticOriginId, (StaticOriginId, usize)>;

fn parents(plan: &StaticTransitionPlan<'_>) -> Result<ParentMap, CraneliftBackendError> {
    let mut out = ParentMap::new();
    for node in plan.source_occurrences.iter().flatten() {
        for (position, child) in plan.semantic.child_origins(node.static_origin)?.iter().enumerate() {
            if out.insert(*child, (node.static_origin, position)).is_some() {
                return Err(planner_error("a bracket source child has two parents"));
            }
        }
    }
    Ok(out)
}

fn parent(parents: &ParentMap, origin: StaticOriginId, position: usize)
    -> Result<StaticOriginId, CraneliftBackendError>
{
    match parents.get(&origin) {
        Some((parent, actual)) if *actual == position => Ok(*parent),
        _ => Err(planner_error("a checked bracket anchor is not at its ruled child position")),
    }
}

fn expr<'a>(plan: &'a StaticTransitionPlan<'_>, origin: StaticOriginId)
    -> Result<&'a RuntimeExpr, CraneliftBackendError>
{
    plan.planned_occurrence_expr(origin)
}

fn child(plan: &StaticTransitionPlan<'_>, origin: StaticOriginId, position: usize)
    -> Result<StaticOriginId, CraneliftBackendError>
{
    plan.semantic.child_origin(origin, position)
}

/// Every origin below `root`, and those of them whose answer is an operand: a
/// part of a constructor, the value of a `let`, or what a plain match looks at. An
/// answer that is no operand goes where the answer of `root` goes. An origin
/// reached in both ways is no operand.
///
/// The body of a closure is no operand, whatever the closure is: it answers to
/// whoever calls it.
pub(in crate::cranelift_backend) fn answer_places(plan: &StaticTransitionPlan<'_>, root: StaticOriginId)
    -> Result<(BTreeSet<StaticOriginId>, BTreeSet<StaticOriginId>), CraneliftBackendError>
{
    let mut answers = BTreeSet::new();
    let mut operands = BTreeSet::new();
    let mut pending = vec![(root, false)];
    while let Some((origin, operand)) = pending.pop() {
        let reached = if operand { &mut operands } else { &mut answers };
        if !reached.insert(origin) {
            continue;
        }
        let occurrence = expr(plan, origin)?;
        for (position, &next) in plan.semantic.child_origins(origin)?.iter().enumerate() {
            pending.push((next, child_is_operand(occurrence, position, operand)));
        }
    }
    let below = answers.union(&operands).copied().collect();
    operands.retain(|origin| !answers.contains(origin));
    Ok((below, operands))
}

/// Whether child `position` of `parent` is an operand, when `parent` is one or
/// not as `operand` says. The forms that only pass `operand` on could count some of
/// their children as operands too; no program is known that needs it.
fn child_is_operand(parent: &RuntimeExpr, position: usize, operand: bool) -> bool {
    match parent {
        RuntimeExpr::Construct { .. } => true,
        // Child 0 is the scrutinee; the arms follow it.
        RuntimeExpr::Match { .. } => operand || position == 0,
        // Child 0 is the value; the body follows it.
        RuntimeExpr::Let { .. } => operand || position == 0,
        // Child 0 is the body; the captures follow it.
        RuntimeExpr::LexicalClosure { .. } | RuntimeExpr::Closure { .. } => operand && position != 0,
        RuntimeExpr::CheckedBracketFinalizer { .. }
        | RuntimeExpr::CheckedJoinSite { .. }
        | RuntimeExpr::CheckedSubcontinuationFrame { .. }
        | RuntimeExpr::CheckedRecursiveInvocation { .. }
        | RuntimeExpr::CheckedComputationalIHSlots { .. }
        | RuntimeExpr::CheckedComputationalIHInvocation { .. }
        | RuntimeExpr::ComputationalMatch { .. }
        | RuntimeExpr::If { .. }
        | RuntimeExpr::Call { .. }
        | RuntimeExpr::PrimitiveCall { .. }
        | RuntimeExpr::Record { .. }
        | RuntimeExpr::Project { .. }
        | RuntimeExpr::Effect { .. }
        | RuntimeExpr::Var(_)
        | RuntimeExpr::Value(_)
        | RuntimeExpr::Trap(_)
        | RuntimeExpr::DeclarationRef { .. }
        | RuntimeExpr::ImportedDeclarationRef { .. } => operand,
    }
}

/// Whether the fold at `origin`, if it is one over an action, answers with an action:
/// then its case of a step builds a step. A fold that performs an action runs the step
/// in that case.
pub(super) fn answers_with_an_action(plan: &StaticTransitionPlan<'_>, origin: StaticOriginId)
    -> Result<bool, CraneliftBackendError>
{
    let vis = &plan.process_symbols.itree_vis;
    let RuntimeExpr::ComputationalMatch { cases, .. } = expr(plan, origin)? else { return Ok(false) };
    let Some(index) = cases.iter().position(|case| case.constructor == *vis) else { return Ok(false) };
    for answer in plan.answers_of(child(plan, origin, index + 1)?)? {
        if matches!(expr(plan, answer)?, RuntimeExpr::Construct { constructor, .. } if constructor == vis) {
            return Ok(true);
        }
    }
    Ok(false)
}

fn is_construct(plan: &StaticTransitionPlan<'_>, origin: StaticOriginId,
    symbol: &RuntimeSymbol, arity: usize) -> Result<bool, CraneliftBackendError>
{
    Ok(matches!(expr(plan, origin)?, RuntimeExpr::Construct { constructor, args }
        if constructor == symbol && args.len() == arity))
}

fn lexical_body(plan: &StaticTransitionPlan<'_>, origin: StaticOriginId)
    -> Result<StaticOriginId, CraneliftBackendError>
{
    if !matches!(expr(plan, origin)?, RuntimeExpr::LexicalClosure { params, .. }
        if params.len() == 1) {
        return Err(planner_error("a checked bracket Vis has no one-parameter continuation"));
    }
    child(plan, origin, 0)
}

fn select_cases(plan: &StaticTransitionPlan<'_>, origin: StaticOriginId,
    first: &RuntimeSymbol, second: &RuntimeSymbol) -> Result<(usize, usize), CraneliftBackendError>
{
    let cases = match expr(plan, origin)? {
        RuntimeExpr::Match { cases, .. } => cases.iter().map(|c| &c.constructor).collect::<Vec<_>>(),
        RuntimeExpr::ComputationalMatch { cases, .. } =>
            cases.iter().map(|c| &c.constructor).collect::<Vec<_>>(),
        _ => return Err(planner_error("a checked bracket port is not a source Match")),
    };
    if cases.len() != 2 || first == second {
        return Err(planner_error("a checked bracket dispatch has no exact two checked cases"));
    }
    let a = cases.iter().position(|c| *c == first);
    let b = cases.iter().position(|c| *c == second);
    match (a, b) {
        (Some(a), Some(b)) if a != b => Ok((a, b)),
        _ => Err(planner_error("a checked bracket dispatch has no exact two checked cases")),
    }
}

fn forwarding_vis_arm(expr: &RuntimeExpr, vis: &RuntimeSymbol) -> bool {
    match expr {
        RuntimeExpr::CheckedComputationalIHSlots { body, .. }
        | RuntimeExpr::CheckedSubcontinuationFrame { body, .. } => forwarding_vis_arm(body, vis),
        RuntimeExpr::Construct { constructor, args } if constructor == vis && args.len() == 2 =>
            matches!(&args[0], RuntimeExpr::Var(1))
            && matches!(&args[1], RuntimeExpr::CheckedComputationalIHInvocation {
                    kind: CheckedComputationalIHInvocationKind::OrdinaryApplication, body, .. }
                if matches!(body.as_ref(), RuntimeExpr::Call { callee, args }
                    if args.is_empty() && matches!(callee.as_ref(), RuntimeExpr::Var(_)))),
        _ => false,
    }
}

fn forwarding_bind(plan: &StaticTransitionPlan<'_>, origin: StaticOriginId,
    roles: &BracketRoles) -> Result<usize, CraneliftBackendError>
{
    let RuntimeExpr::ComputationalMatch { cases, .. } = expr(plan, origin)? else {
        return Err(planner_error("body fold is not a forwarding bind"));
    };
    let (ret, vis) = select_cases(plan, origin, &roles.ret, &roles.vis)?;
    let vis_case = &cases[vis];
    if vis_case.argument_binders != 2 || vis_case.recursive_positions.as_slice() != [1] {
        return Err(planner_error("fold is not a forwarding bind"));
    }
    // A checked fold that changes the operation or continuation is lawful
    // input, but this walk cannot trace settlement through it. The datatype
    // shape checks above remain planner invariants.
    if !forwarding_vis_arm(&vis_case.body, &roles.vis) {
        return Err(unsupported(
            LoweringCause::Fragment,
            "BracketBodyFold",
            "a computational fold inside an acquired bracket body changes the operations it \
             forwards (for example an effect lift over a runtime-chosen operation tree); \
             native bracket settlement supports only a forwarding bind there",
        ));
    }
    Ok(ret)
}

fn marked_finalizer<'a>(plan: &'a StaticTransitionPlan<'_>,
    vis: StaticOriginId, roles: &BracketRoles)
    -> Result<Option<&'a CheckedBracketRegionMarker>, CraneliftBackendError>
{
    if !is_construct(plan, vis, &roles.vis, 2)? {
        return Ok(None);
    }
    let in_l = child(plan, vis, 0)?;
    if !is_construct(plan, in_l, &roles.in_l, 1)? {
        return Ok(None);
    }
    let mark = child(plan, in_l, 0)?;
    match expr(plan, mark)? {
        RuntimeExpr::CheckedBracketFinalizer { region, .. }
            if region.role == CheckedBracketMarkRole::Finalizer => Ok(Some(region)),
        _ => Ok(None),
    }
}

fn body_walk(plan: &StaticTransitionPlan<'_>, origin: StaticOriginId,
    roles: &BracketRoles, key: &BracketRegionKey, depth: usize,
    visited: &mut BTreeSet<StaticOriginId>, exits: &mut BTreeSet<StaticOriginId>,
    crossed: &mut BTreeSet<StaticOriginId>) -> Result<(), CraneliftBackendError>
{
    if !visited.insert(origin) { return Ok(()); }
    let node = expr(plan, origin)?;
    match node {
        RuntimeExpr::CheckedSubcontinuationFrame { .. }
        | RuntimeExpr::CheckedJoinSite { .. }
        | RuntimeExpr::CheckedComputationalIHSlots { .. } =>
            body_walk(plan, child(plan, origin, 0)?, roles, key, depth, visited, exits, crossed),
        RuntimeExpr::Let { .. } =>
            body_walk(plan, child(plan, origin, 1)?, roles, key, depth, visited, exits, crossed),
        RuntimeExpr::If { .. } => {
            body_walk(plan, child(plan, origin, 1)?, roles, key, depth, visited, exits, crossed)?;
            body_walk(plan, child(plan, origin, 2)?, roles, key, depth, visited, exits, crossed)
        }
        RuntimeExpr::Match { cases, .. } => {
            for (index, _) in cases.iter().enumerate() {
                let body = child(plan, origin, 1 + index)?;
                let statuses = plan.case_emissions.iter().filter(|row|
                    row.match_origin == origin && row.body_origin == body
                ).collect::<Vec<_>>();
                match statuses.as_slice() {
                    [row] if row.status == CaseEmissionStatus::Reachable =>
                        body_walk(plan, body, roles, key, depth, visited, exits, crossed)?,
                    [row] if row.status == CaseEmissionStatus::Eliminated => {},
                    _ => return Err(planner_error("a bracket Body case has no unique planned verdict")),
                }
            }
            Ok(())
        }
        RuntimeExpr::ComputationalMatch { .. } => {
            let ret = forwarding_bind(plan, origin, roles)?;
            body_walk(plan, child(plan, origin, 0)?, roles, key, depth + 1, visited, exits, crossed)?;
            body_walk(plan, child(plan, origin, 1 + ret)?, roles, key, depth, visited, exits, crossed)
        }
        RuntimeExpr::Construct { constructor, args } if constructor == &roles.vis => {
            if let Some(marker) = marked_finalizer(plan, origin, roles)? {
                if BracketRegionKey::from(marker) == *key {
                    if depth != 0 {
                        return Err(planner_error("bracket settlement lies inside a bind scrutinee"));
                    }
                    exits.insert(origin);
                    return Ok(());
                }
                crossed.insert(origin);
            }
            if args.len() != 2 {
                return Err(planner_error("body tail leaves the region unit"));
            }
            let k = child(plan, origin, 1)?;
            body_walk(plan, lexical_body(plan, k)?, roles, key, depth, visited, exits, crossed)
        }
        RuntimeExpr::Construct { constructor, args } if constructor == &roles.ret => {
            if depth == 0 || args.len() != 1 {
                return Err(planner_error("body bypasses settlement"));
            }
            Ok(())
        }
        RuntimeExpr::Trap(_) => Err(planner_error("body trap has no settlement edge")),
        RuntimeExpr::Call { .. } => match applied_tail(plan, origin)? {
            AppliedTail::Lexical(body) =>
                body_walk(plan, body, roles, key, depth, visited, exits, crossed),
            // A declared computation inside a bind scrutinee returns through
            // that bind exactly as a `Ret` does, and the bind forwards its Vis.
            AppliedTail::Declared if depth != 0 => Ok(()),
            AppliedTail::Declared => Err(planner_error("body bypasses settlement")),
        },
        _ => Err(planner_error("body tail leaves the region unit")),
    }
}

enum AppliedTail {
    Lexical(StaticOriginId),
    Declared,
}

/// Where a body-tail application transfers control. A `Call` chain whose
/// innermost callee is a `LexicalClosure`, each closure layer taking exactly
/// its application's argument count, continues in that closure's body. A
/// chain whose innermost callee is a planned declaration call target is an
/// opaque declared computation. A variable callee, a partial or
/// over-application, or anything else stays refused. Arguments are not
/// tails: a settlement hidden in one is left out of `exits` and refused by
/// the exits equality at the region close.
fn applied_tail(plan: &StaticTransitionPlan<'_>, origin: StaticOriginId)
    -> Result<AppliedTail, CraneliftBackendError>
{
    let mut arities = Vec::new();
    let mut at = origin;
    while let RuntimeExpr::Call { args, .. } = expr(plan, at)? {
        arities.push(args.len());
        at = child(plan, at, 0)?;
    }
    if matches!(expr(plan, at)?, RuntimeExpr::DeclarationRef { .. })
        && plan.declaration_call_target_class(at).is_some()
    {
        return Ok(AppliedTail::Declared);
    }
    for arity in arities.into_iter().rev() {
        match expr(plan, at)? {
            RuntimeExpr::LexicalClosure { params, .. } if params.len() == arity =>
                at = child(plan, at, 0)?,
            _ => return Err(planner_error("body tail leaves the region unit")),
        }
    }
    Ok(AppliedTail::Lexical(at))
}

fn source_marks(plan: &StaticTransitionPlan<'_>)
    -> Result<BTreeMap<BracketRegionKey, MarkGroup>, CraneliftBackendError>
{
    let mut groups = BTreeMap::<BracketRegionKey, MarkGroup>::new();
    for occurrence in plan.source_occurrences.iter().flatten() {
        let origin = occurrence.static_origin;
        let (marker, effect) = match occurrence.expr {
            RuntimeExpr::Effect { bracket_acquire: Some(mark), .. } => (mark.as_ref(), true),
            RuntimeExpr::CheckedBracketFinalizer { region, .. } => (region.as_ref(), false),
            _ => continue,
        };
        let key = BracketRegionKey::from(marker);
        let group = groups.entry(key).or_default();
        match (marker.role, effect) {
            (CheckedBracketMarkRole::Acquire, _) => group.acquire.push((origin, marker.clone())),
            (CheckedBracketMarkRole::Finalizer, false) =>
                group.finalizers.push((origin, marker.clone())),
            (CheckedBracketMarkRole::Finalizer, true) =>
                return Err(planner_error("a bracket Effect has a non-Acquire checked mark")),
        }
    }
    Ok(groups)
}

fn exact_mark_pair(group: &MarkGroup) -> Result<(
    &(StaticOriginId, CheckedBracketRegionMarker),
    &(StaticOriginId, CheckedBracketRegionMarker),
), CraneliftBackendError> {
    let [acquire] = group.acquire.as_slice() else {
        return Err(planner_error("a checked bracket region lacks one Acquire mark"));
    };
    let [finalizer] = group.finalizers.as_slice() else {
        return Err(planner_error(if group.finalizers.is_empty() {
            "an unowned marked settlement has no Finalizer"
        } else { "one region owns two settlement effects" }));
    };
    Ok((acquire, finalizer))
}

pub(super) fn build_bracket_static_regions(plan: &StaticTransitionPlan<'_>,
    roles: &BracketRoles) -> Result<Vec<BracketStaticRegion>, CraneliftBackendError>
{
    let parents = parents(plan)?;
    let mut regions = Vec::new();
    for (key, group) in source_marks(plan)? {
        let ((acquire_mark, acquire), (finalizer_mark, finalizer)) =
            exact_mark_pair(&group)?;
        if acquire.owner != finalizer.owner
            || acquire.acquire_vis_path != finalizer.acquire_vis_path
            || acquire.acquire_response_binder_path != finalizer.acquire_response_binder_path
            || acquire.finalizer_path != finalizer.finalizer_path
        {
            return Err(planner_error("dual bracket ownership disagrees on checked region ports"));
        }
        if !matches!(expr(plan, *finalizer_mark)?, RuntimeExpr::CheckedBracketFinalizer { body, .. }
            if matches!(body.as_ref(), RuntimeExpr::Construct { .. })) {
            return Err(planner_error("a Finalizer mark does not wrap its selected constructor"));
        }
        let in_l = parent(&parents, *finalizer_mark, 0)?;
        if !is_construct(plan, in_l, &roles.in_l, 1)? {
            return Err(planner_error("a Finalizer mark is not in checked InL"));
        }
        let settlement = parent(&parents, in_l, 0)?;
        if !is_construct(plan, settlement, &roles.vis, 2)? {
            return Err(planner_error("a Finalizer mark does not select checked Vis"));
        }
        let (a, mut k) = match expr(plan, *acquire_mark)? {
            RuntimeExpr::Effect { bracket_acquire: Some(_), .. } => {
                let a = parent(&parents, *acquire_mark, 0)?;
                if !matches!(expr(plan, a)?, RuntimeExpr::Let { .. }) {
                    return Err(planner_error("static Acquire is not the executing Let Effect"));
                }
                (a, child(plan, a, 1)?)
            }
            RuntimeExpr::CheckedBracketFinalizer { body, .. } if matches!(body.as_ref(),
                RuntimeExpr::Construct { .. }) => {
                let in_l = parent(&parents, *acquire_mark, 0)?;
                if !is_construct(plan, in_l, &roles.in_l, 1)? {
                    return Err(planner_error("generic Acquire is not under checked InL"));
                }
                let a = parent(&parents, in_l, 0)?;
                if !is_construct(plan, a, &roles.vis, 2)? {
                    return Err(planner_error("generic Acquire is not selected by checked Vis"));
                }
                let lexical = child(plan, a, 1)?;
                (a, lexical_body(plan, lexical)?)
            }
            _ => return Err(planner_error("an Acquire mark has no executing operation")),
        };
        let mut folds = Vec::new();
        loop {
            match expr(plan, k)? {
                RuntimeExpr::CheckedSubcontinuationFrame { .. }
                | RuntimeExpr::CheckedJoinSite { .. } => k = child(plan, k, 0)?,
                RuntimeExpr::ComputationalMatch { .. } => {
                    folds.push(k);
                    k = child(plan, k, 0)?;
                }
                _ => break,
            }
        }
        let f = return_fold(plan, &parents, roles, k)?;
        // Where the downward descent from the acquire continuation reaches a
        // fold, the tail up-walk must name the same one.
        if folds.last().is_some_and(|down| *down != f) {
            return Err(planner_error(
                "the positional return fold disagrees with the acquire continuation's fold chain",
            ));
        }
        let RuntimeExpr::Match { scrutinee, .. } = expr(plan, k)? else {
            return Err(planner_error("acquire response is not dispatched at its own continuation"));
        };
        if !matches!(scrutinee.as_ref(), RuntimeExpr::Var(0)) {
            return Err(planner_error("acquire response is not its own Var(0)"));
        }
        let (err, ok) = select_cases(plan, k, &roles.result_err, &roles.result_ok)?;
        let acquire_error = child(plan, k, 1 + err)?;
        if !is_construct(plan, acquire_error, &roles.ret, 1)? {
            return Err(planner_error("acquire failure does not return to Resume"));
        }
        let ok_entry = child(plan, k, 1 + ok)?;
        let nested = matches!(expr(plan, ok_entry)?, RuntimeExpr::Match { scrutinee, cases, .. }
            if matches!(scrutinee.as_ref(), RuntimeExpr::Var(0))
                && cases.iter().any(|case| case.constructor == roles.completed));
        let body_entry = if nested {
            // The checked Ok binder is Nonblocking (Resource K). Only Completed
            // delivers a resource; WouldBlock leaves through the same Ret/Resume
            // path as Err, without entering the acquired body or settling it.
            let (completed, would_block) =
                select_cases(plan, ok_entry, &roles.completed, &roles.would_block)?;
            let no_resource = child(plan, ok_entry, 1 + would_block)?;
            if !is_construct(plan, no_resource, &roles.ret, 1)? {
                return Err(planner_error("acquire WouldBlock does not return to Resume"));
            }
            child(plan, ok_entry, 1 + completed)?
        } else {
            ok_entry
        };
        // The delivering arm must be the positional ancestor of the authenticated Finalizer.
        let mut ancestor = settlement;
        let mut in_body = ancestor == body_entry;
        while let Some(&(p, _)) = parents.get(&ancestor) {
            ancestor = p;
            in_body |= ancestor == body_entry;
        }
        if !in_body {
            return Err(planner_error("a Finalizer is outside its acquire Ok body"));
        }
        // The positional F is the host response dispatch; E5's pure-forwarding
        // predicate applies only to folds actually reached from Body.
        let (ret, _) = select_cases(plan, f, &roles.ret, &roles.vis)?;
        let resume = child(plan, f, 1 + ret)?;
        let outcome_merge = child(plan, settlement, 1)?;
        lexical_body(plan, outcome_merge)?;
        let mut body = BTreeSet::new();
        let mut exits = BTreeSet::new();
        let mut crossed = BTreeSet::new();
        body_walk(plan, body_entry, roles, &key, 0, &mut body, &mut exits, &mut crossed)?;
        require_body_exits(&exits, settlement)?;
        #[cfg(feature = "px8-ds-test-support")]
        record_region_exit_owner(RegionExitPlane::ReturnFold, settlement, f);
        regions.push(BracketStaticRegion {
            key, acquire: a, acquire_dispatch: k, acquire_failure_resume: acquire_error, body_entry, body,
            settlement, outcome_merge, resume, crossed_settlements: crossed, parent: None,
        });
    }
    assign_parent_forest(&mut regions)?;
    Ok(regions)
}

// The positional return fold is the innermost ComputationalMatch whose
// scrutinee tail-contains the acquire's Result dispatch. The walk climbs only
// through tail positions: Match branches, frame and join bodies, closure
// bodies, Let bodies, Vis continuations, and the Ret case of an enclosing fold.
fn return_fold(plan: &StaticTransitionPlan<'_>, parents: &ParentMap, roles: &BracketRoles,
    dispatch: StaticOriginId) -> Result<StaticOriginId, CraneliftBackendError>
{
    let refuse = || planner_error("acquire dispatch has no positional return fold");
    let mut cur = dispatch;
    while let Some(&(p, pos)) = parents.get(&cur) {
        let tail = match expr(plan, p)? {
            RuntimeExpr::ComputationalMatch { .. } if pos == 0 => return Ok(p),
            RuntimeExpr::ComputationalMatch { .. } => {
                let (ret, _) = select_cases(plan, p, &roles.ret, &roles.vis)?;
                pos == 1 + ret
            }
            RuntimeExpr::CheckedSubcontinuationFrame { .. }
            | RuntimeExpr::CheckedJoinSite { .. }
            | RuntimeExpr::LexicalClosure { .. } => pos == 0,
            RuntimeExpr::Match { .. } => pos >= 1,
            RuntimeExpr::Let { .. } => pos == 1,
            _ => pos == 1 && is_construct(plan, p, &roles.vis, 2)?,
        };
        if !tail {
            return Err(refuse());
        }
        cur = p;
    }
    Err(refuse())
}

fn require_body_exits(
    exits: &BTreeSet<StaticOriginId>, settlement: StaticOriginId,
) -> Result<(), CraneliftBackendError> {
    if *exits != BTreeSet::from([settlement]) {
        return Err(planner_error("bracket Body exits do not equal its authenticated settlement marks"));
    }
    Ok(())
}

/// Source containment must form a unique acyclic parent relation. Keeping
/// this gate on the very region vector built from checked marks also lets the
/// negative controls vary one graph axis at a time without manufacturing IR.
fn assign_parent_forest(regions: &mut [BracketStaticRegion])
    -> Result<(), CraneliftBackendError>
{
    let mut owned = BTreeSet::new();
    for region in regions.iter() {
        if !owned.insert(region.settlement) {
            return Err(planner_error("dual bracket ownership of one settlement"));
        }
    }
    for child in 0..regions.len() {
        let candidates = (0..regions.len()).filter(|&p| p != child &&
            regions[p].body.contains(&regions[child].acquire)).collect::<Vec<_>>();
        for &p in &candidates {
            if !regions[p].body.contains(&regions[child].resume) {
                return Err(planner_error("child resume outside the parent body"));
            }
            if !regions[p].crossed_settlements.contains(&regions[child].settlement) {
                return Err(planner_error("crossing regions: child settlement was not crossed"));
            }
        }
        for &p in &candidates {
            for &other in &candidates {
                if p != other && !regions[p].body.is_subset(&regions[other].body)
                    && !regions[other].body.is_subset(&regions[p].body)
                {
                    return Err(planner_error("two parents have incomparable Body sets"));
                }
            }
        }
        let minimal = candidates.into_iter().filter(|&p| (0..regions.len())
            .filter(|&other| other != child && other != p &&
                regions[other].body.contains(&regions[child].acquire))
            .all(|other| regions[p].body.is_subset(&regions[other].body)))
            .collect::<Vec<_>>();
        if minimal.len() > 1 {
            return Err(planner_error("two parents share the minimal Body set"));
        }
        regions[child].parent = minimal.first().copied();
    }
    for p in 0..regions.len() {
        for c in 0..regions.len() {
            if p == c { continue; }
            if regions[p].body.iter().any(|id| regions[c].body.contains(id))
                && !regions[p].body.is_subset(&regions[c].body)
                && !regions[c].body.is_subset(&regions[p].body)
            {
                return Err(planner_error("crossing regions have overlapping Body sets"));
            }
            if regions[p].crossed_settlements.contains(&regions[c].settlement)
                != regions[p].body.contains(&regions[c].acquire)
            {
                return Err(planner_error("crossing regions disagree with child acquire containment"));
            }
        }
    }
    for start in 0..regions.len() {
        let mut seen = BTreeSet::new();
        let mut cursor = Some(start);
        while let Some(position) = cursor {
            if !seen.insert(position) { return Err(planner_error("bracket parent cycle")); }
            cursor = regions[position].parent;
        }
    }
    Ok(())
}

impl StaticTransitionPlan<'_> {
    /// Whether two bracket contexts belong to one declaration specialization.
    /// An inline context carries no emission owner and shares none.
    pub(super) fn bracket_contexts_share_scope(
        &self,
        left: &BracketResponseContextKey,
        right: &BracketResponseContextKey,
    ) -> Result<bool, CraneliftBackendError> {
        match (left, right) {
            (BracketResponseContextKey::Continuation(left), BracketResponseContextKey::Continuation(right)) =>
                self.shares_emission_scope(left.emission_owner(), right.emission_owner()),
            _ => Ok(false),
        }
    }
}

/// Expand source regions only by distinct keys on their own authenticated S.
/// Never select one key with `find_map` at a shared static settlement origin.
pub(super) fn bind_bracket_contexts(
    roles: BracketRoles,
    templates: &[BracketStaticRegion],
    raw: &BTreeMap<StaticOriginId, BTreeSet<BracketResponseContextKey>>,
    shares_scope: &dyn Fn(&BracketResponseContextKey, &BracketResponseContextKey)
        -> Result<bool, CraneliftBackendError>,
) -> Result<BracketSettlementPlan, CraneliftBackendError> {
    let settlement_owners = templates.iter().map(|r| r.settlement).collect::<BTreeSet<_>>();
    if raw.keys().any(|s| !settlement_owners.contains(s)) {
        return Err(planner_error("dual ownership: raw marked settlement has no static region"));
    }
    let mut ranges = Vec::new();
    let mut regions = Vec::new();
    for template in templates {
        let keys = raw.get(&template.settlement).ok_or_else(||
            planner_error("unowned marked settlement has no exact response context"))?;
        if keys.is_empty() {
            return Err(planner_error("unowned marked settlement has no exact response context"));
        }
        let mut ids = Vec::new();
        for key in keys {
            let id = BracketSettlementId::next(regions.len())?;
            ids.push(id);
            regions.push(BracketSettlementRegion {
                id, parent: None, key: template.key.clone(), context: key.clone(),
                acquire: template.acquire,
                acquire_dispatch: template.acquire_dispatch,
                acquire_failure_resume: template.acquire_failure_resume,
                body_entry: template.body_entry, body: template.body.clone(),
                body_exit: template.settlement,
                returned_classes: [BracketBodyExitClass::ReturnedValue,
                    BracketBodyExitClass::ReturnedBodyError],
                settlement: template.settlement, outcome_merge: template.outcome_merge,
                resume: template.resume,
                controlled_trap_edges: Vec::new(),
            });
        }
        ranges.push(ids);
    }
    for (child, template) in templates.iter().enumerate() {
        if let Some(parent) = template.parent {
            let (parents, children) = (&ranges[parent], &ranges[child]);
            let ambiguous = || planner_error(format!(
                "nested bracket instance parent has ambiguous response contexts: parent={parents:?} child={children:?}",
            ));
            let context = |id: BracketSettlementId| regions.iter().find(|region| region.id == id)
                .map(|region| &region.context)
                .ok_or_else(|| planner_error("nested bracket instance has no ID"));
            let mut pairs = Vec::with_capacity(children.len());
            if let ([p], [c]) = (parents.as_slice(), children.as_slice()) {
                pairs.push((*c, *p));
            } else {
                // Each declaration specialization has its own instance of both
                // regions. A child belongs to the one parent of its own scope.
                for &c in children {
                    let mut own = Vec::new();
                    for &p in parents {
                        if shares_scope(context(p)?, context(c)?)? {
                            own.push(p);
                        }
                    }
                    let [p] = own.as_slice() else { return Err(ambiguous()) };
                    pairs.push((c, *p));
                }
            }
            for (c, p) in pairs {
                regions.iter_mut().find(|region| region.id == c)
                    .ok_or_else(|| planner_error("nested bracket instance has no ID"))?
                    .parent = Some(p);
            }
        }
    }
    Ok(BracketSettlementPlan { roles: Some(roles), regions })
}

/// Walk the supplied runtime tree, not the occurrence table populated during
/// planning. This order is the semantic plane's child order; mismatches refuse
/// rather than borrowing the original table's cached expression at an origin.
pub(in crate::cranelift_backend) fn direct_children(expr: &RuntimeExpr) -> Vec<&RuntimeExpr> {
    match expr {
        RuntimeExpr::CheckedBracketFinalizer { body, .. }
        | RuntimeExpr::CheckedJoinSite { body, .. }
        | RuntimeExpr::CheckedSubcontinuationFrame { body, .. }
        | RuntimeExpr::CheckedRecursiveInvocation { body, .. }
        | RuntimeExpr::CheckedComputationalIHSlots { body, .. }
        | RuntimeExpr::CheckedComputationalIHInvocation { body, .. }
        | RuntimeExpr::Project { record: body, .. }
        | RuntimeExpr::Closure { body, .. } => vec![body.as_ref()],
        RuntimeExpr::LexicalClosure { body, captures, .. } =>
            std::iter::once(body.as_ref()).chain(captures.iter()).collect(),
        RuntimeExpr::Let { value, body } => vec![value.as_ref(), body.as_ref()],
        RuntimeExpr::If { scrutinee, then_expr, else_expr } =>
            vec![scrutinee.as_ref(), then_expr.as_ref(), else_expr.as_ref()],
        RuntimeExpr::Call { callee, args } =>
            std::iter::once(callee.as_ref()).chain(args.iter()).collect(),
        RuntimeExpr::Match { scrutinee, cases, .. } =>
            std::iter::once(scrutinee.as_ref()).chain(cases.iter().map(|case| &case.body)).collect(),
        RuntimeExpr::ComputationalMatch { scrutinee, cases, .. } =>
            std::iter::once(scrutinee.as_ref()).chain(cases.iter().map(|case| &case.body)).collect(),
        RuntimeExpr::PrimitiveCall { args, .. } | RuntimeExpr::Construct { args, .. } =>
            args.iter().collect(),
        RuntimeExpr::Record { fields } => fields.iter().map(|(_, value)| value).collect(),
        RuntimeExpr::Effect { capability, args, .. } => capability.iter()
            .map(|capability| capability.value.as_ref()).chain(args.iter()).collect(),
        RuntimeExpr::Value(_) | RuntimeExpr::Var(_) | RuntimeExpr::DeclarationRef { .. }
        | RuntimeExpr::ImportedDeclarationRef { .. } | RuntimeExpr::Trap(_) => Vec::new(),
    }
}

/// Re-derive the complete plane at plan close from direct RuntimeExpr trees
/// and the FINAL source-return graph. The first build reads the planner's
/// occurrence table; this pass replaces that table temporarily with one
/// walked from the caller's actual root and transparent declarations. The
/// inputs are independent, but the two passes share the region derivation
/// functions; this is not algorithmic independence. The original occurrence
/// table supplies only pointer-to-origin identity, never cached expressions
/// or edges. Source edges come from the direct tree; the original table and
/// semantic child arena are restored even on error.
pub(super) fn validate_direct_rebuild<'src>(
    plan: &mut StaticTransitionPlan<'src>,
    entry: &'src RuntimeExpr,
    declarations: &BTreeMap<&str, &'src RuntimeDeclaration>,
    symbols: &NativeProcessSymbols,
) -> Result<(), CraneliftBackendError> {
    // The empty plane must still be checked against the actual source, but a
    // program with no checked mark needs no new graph-coordinate refusal. The
    // direct tree's absent-marker result and the plane's empty region set must
    // agree; only marked programs require the full independent graph rebuild.
    let mut source = vec![entry];
    source.extend(declarations.values().filter_map(|declaration| match &declaration.kind {
        RuntimeDeclarationKind::Transparent { body } => Some(body),
        _ => None,
    }));
    let mut has_checked_mark = false;
    while let Some(expression) = source.pop() {
        has_checked_mark |= matches!(expression,
            RuntimeExpr::CheckedBracketFinalizer { .. }
            | RuntimeExpr::Effect { bracket_acquire: Some(_), .. });
        source.extend(direct_children(expression));
    }
    if !has_checked_mark && plan.bracket_settlements.regions.is_empty() {
        if plan.bracket_settlements.roles.as_ref() != Some(&BracketRoles::from(symbols)) {
            return Err(planner_error(
                "bracket settlement plane differs from direct RuntimeExpr rebuild",
            ));
        }
        return Ok(());
    }
    // The first pass gave each source expression an origin. Use that identity
    // association only: no cached expression content and no planned child edge
    // participates in locating a direct RuntimeExpr child. The source trees
    // own their expressions, so two distinct occurrences have distinct
    // addresses within this one plan-close invocation.
    let mut origin_by_ptr = BTreeMap::new();
    for (index, occurrence) in plan.source_occurrences.iter().enumerate() {
        let Some(occurrence) = occurrence else { continue };
        let origin = StaticOriginId(u32::try_from(index).map_err(|_| {
            planner_capacity_error("direct bracket rebuild source origin exhausted")
        })?);
        if occurrence.static_origin != origin {
            return Err(planner_error("direct bracket rebuild has a misfiled source origin"));
        }
        let pointer = std::ptr::from_ref(occurrence.expr).addr();
        if origin_by_ptr.insert(pointer, origin).is_some() {
            return Err(planner_error("direct bracket rebuild has one expression at two origins"));
        }
    }
    let origin_of = |expr: &RuntimeExpr| {
        origin_by_ptr.get(&std::ptr::from_ref(expr).addr()).copied().ok_or_else(|| {
            planner_error("direct bracket rebuild expression has no source origin")
        })
    };
    let mut direct = vec![None; plan.source_occurrences.len()];
    let root = origin_of(entry)?;
    if plan.root_occurrence != Some(root) {
        return Err(planner_error("direct bracket rebuild root origin differs"));
    }
    let mut pending = vec![(root, entry)];
    for (name, declaration) in declarations {
        if let RuntimeDeclarationKind::Transparent { body } = &declaration.kind {
            let origin = origin_of(body)?;
            if plan.declaration_occurrences.get(*name) != Some(&origin) {
                return Err(planner_error(
                    "direct bracket rebuild transparent declaration origin differs",
                ));
            }
            pending.push((origin, body));
        }
    }
    let mut direct_graph = BTreeMap::new();
    while let Some((origin, expression)) = pending.pop() {
        let slot = direct.get_mut(origin.0 as usize).ok_or_else(|| planner_error(
            "direct bracket rebuild names an origin outside the source table",
        ))?;
        if slot.replace(super::PlannedOccurrence { static_origin: origin, expr: expression }).is_some() {
            return Err(planner_error("direct bracket rebuild visits a source origin twice"));
        }
        let children = direct_children(expression);
        let child_origins = children.iter().map(|child| origin_of(child))
            .collect::<Result<Vec<_>, _>>()?;
        pending.extend(child_origins.iter().copied().zip(children));
        direct_graph.insert(origin, child_origins);
    }
    // Both the source occurrence population and every parent→child edge are
    // independently recovered. A same-arity substitution in the first graph
    // must refuse even if it happens to leave the bracket region list equal.
    if direct.iter().map(Option::is_some).ne(
        plan.source_occurrences.iter().map(Option::is_some),
    ) {
        return Err(planner_error("direct bracket rebuild source population differs"));
    }
    let direct_children = plan.semantic.direct_source_child_arena(&direct_graph)?;
    let previous = std::mem::replace(&mut plan.source_occurrences, direct);
    let previous_children = std::mem::replace(&mut plan.semantic.child_origins, direct_children);
    let rebuilt = (|| {
        let roles = BracketRoles::from(symbols);
        let templates = build_bracket_static_regions(plan, &roles)?;
        let marked = plan.marked_bracket_response_contexts(&templates)?;
        bind_bracket_contexts(roles, &templates, &marked,
            &|parent, child| plan.bracket_contexts_share_scope(parent, child))
    })();
    plan.semantic.child_origins = previous_children;
    plan.source_occurrences = previous;
    if rebuilt? != plan.bracket_settlements {
        return Err(planner_error(
            "bracket settlement plane differs from direct RuntimeExpr rebuild",
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    // Step 7, item 3 (Architect, step-7 AC-0 ruling): the per-instance bracket
    // projection as a pure function of (candidates, placement).
    // Promise class: durable invariant -- each row states one arm of the
    // projection table and stays green under any extension that keeps it.
    // MEASURED: the projection's selection and refusals on synthetic
    // candidates. CLAIMED: lowering reaches regions only through it
    // (`settlement_for`, `clauses_inside_at`, `regions_at`; the raw accessors
    // are planning-private). GAP: no example program on the three rows has an
    // inline region, so the inline arm is pinned only here.
    fn placement(n: u32) -> Option<ContinuationEmissionOwner> {
        Some(ContinuationEmissionOwner::Predeclared(super::super::units::PredeclaredFunctionId(n)))
    }

    #[test]
    fn bracket_projection_selects_the_region_placed_at_the_lowering_placement() {
        let candidates = [("p2", true, placement(2)), ("p3", true, placement(3))];
        assert_eq!(project_bracket_settlement(&candidates, placement(2)).unwrap(), Some("p2"));
        assert_eq!(project_bracket_settlement(&candidates, placement(3)).unwrap(), Some("p3"));
        assert_eq!(project_bracket_settlement::<&str>(&[], placement(2)).unwrap(), None);
    }

    #[test]
    fn bracket_projection_refuses_a_placed_region_at_another_placement() {
        let error = project_bracket_settlement(&[("p2", true, placement(2))], placement(3)).unwrap_err();
        assert!(error.to_string().contains("lowered outside its K call's emission placement"), "{error}");
    }

    #[test]
    fn bracket_projection_returns_an_inline_region_at_every_placement() {
        let candidates = [("inline", false, None)];
        for p in [None, placement(2), placement(3)] {
            assert_eq!(project_bracket_settlement(&candidates, p).unwrap(), Some("inline"));
        }
    }

    #[test]
    fn bracket_projection_refuses_an_inline_region_beside_a_placed_one() {
        let candidates = [("inline", false, None), ("p2", true, placement(2))];
        for p in [placement(2), placement(3), None] {
            let error = project_bracket_settlement(&candidates, p).unwrap_err();
            assert!(error.to_string().contains("shares its settlement origin with a placed region"), "{error}");
        }
    }

    #[test]
    fn bracket_projection_refuses_two_regions_at_one_origin_and_placement() {
        let candidates = [("a", true, placement(2)), ("b", true, placement(2))];
        let error = project_bracket_settlement(&candidates, placement(2)).unwrap_err();
        assert!(error.to_string().contains("two bracket regions share origin and placement"), "{error}");
    }

    #[test]
    fn bracket_clause_projection_keeps_placed_at_placement_and_inline() {
        let candidates = [("p2", 10, true, placement(2)), ("p3", 10, true, placement(3)), ("inline", 11, false, None)];
        assert_eq!(project_bracket_clauses(&candidates, placement(2)).unwrap(), vec!["p2", "inline"]);
        assert_eq!(project_bracket_clauses(&candidates, placement(4)).unwrap(), vec!["inline"]);
    }

    #[test]
    fn bracket_clause_projection_returns_distinct_clauses_placed_at_one_placement() {
        let candidates = [("a", 10, true, placement(2)), ("b", 11, true, placement(2))];
        assert_eq!(project_bracket_clauses(&candidates, placement(2)).unwrap(), vec!["a", "b"]);
    }

    #[test]
    fn bracket_clause_projection_refuses_one_clause_placed_twice_at_one_placement() {
        let candidates = [("a", 10, true, placement(2)), ("b", 10, true, placement(2))];
        let error = project_bracket_clauses(&candidates, placement(2)).unwrap_err();
        assert!(error.to_string().contains("two bracket regions of one return clause"), "{error}");
    }

    #[test]
    fn bracket_clause_projection_refuses_an_inline_and_placed_region_of_one_clause() {
        let candidates = [("inline", 10, false, None), ("p2", 10, true, placement(2))];
        for p in [placement(2), placement(3), None] {
            let error = project_bracket_clauses(&candidates, p).unwrap_err();
            assert!(error.to_string().contains("shares its return clause with a placed region"), "{error}");
        }
    }

    fn template(settlement: u32) -> BracketStaticRegion {
        BracketStaticRegion {
            key: BracketRegionKey { owner: "measured-bracket-owner".into(),
                ok_resource_binder_path: vec![0, 1] },
            acquire: StaticOriginId(1), acquire_dispatch: StaticOriginId(6),
            acquire_failure_resume: StaticOriginId(2),
            body_entry: StaticOriginId(3), body: BTreeSet::from([StaticOriginId(3)]),
            settlement: StaticOriginId(settlement), outcome_merge: StaticOriginId(4),
            resume: StaticOriginId(5), crossed_settlements: BTreeSet::new(), parent: None,
        }
    }

    fn roles() -> BracketRoles {
        BracketRoles {
            ret: "checked-Ret".into(), vis: "checked-Vis".into(),
            in_l: "checked-InL".into(), result_err: "checked-Err".into(),
            result_ok: "checked-Ok".into(), completed: "checked-Completed".into(),
            would_block: "checked-WouldBlock".into(),
        }
    }

    /// Promise class: durable invariant. A region without a row settles through
    /// the driver, which needs the code after the bracket, so its acquire
    /// dispatch must not be reported as one whose arms can join.
    #[test]
    fn a_region_without_a_row_does_not_join_at_its_acquire() {
        let id = BracketSettlementId(0);
        let dispatch = StaticOriginId(6);
        let mut view = BracketSettlementControlView::default();
        view.regions.insert(id, BracketSettlement {
            id, parent: None, acquire_dispatch: dispatch, settlement: StaticOriginId(1),
            clause_origin: None, clause_scrutinee: BTreeSet::new(), clause_operands: BTreeSet::new(),
            body_exit: StaticOriginId(1), outcome_merge: StaticOriginId(4),
            resume: StaticOriginId(5), mode: BracketSettlementMode::Deferred, row: None,
            k_placement: None, k_transfer_claims: None, response_owners: BTreeSet::new(),
        });
        assert_eq!(view.regions_at(None).count(), 1, "an inline region is visible at every placement");
        assert!(!view.settles_acquire_dispatched_at(dispatch, None));
    }

    fn assert_refusal<T: std::fmt::Debug>(
        result: Result<T, CraneliftBackendError>, reason: &str,
    ) {
        let error = result.expect_err(reason);
        let CraneliftBackendError::Backend(crate::BackendFailure::PlannerInvariant(actual)) = error
        else { panic!("wrong refusal class for {reason}: {error}") };
        assert_eq!(actual, reason);
    }

    /// Promise class: durable positional refusal. MEASURED: the inner fold's
    /// Ret case/Let body returns the enclosing scrutinee fold, while entering
    /// through its Vis case or Let value refuses at the same up-walk.
    /// CLAIMED: acquiring through a non-tail position cannot inherit the
    /// fold's return clause. THE GAP: full bracket finalizer/settlement
    /// execution is covered by the public native parity rows, not this walk.
    #[test]
    fn return_fold_refuses_vis_case_and_let_value_positions() {
        let symbols = NativeProcessSymbols::legacy_prelude();
        let inner = RuntimeExpr::ComputationalMatch {
            scrutinee: Box::new(RuntimeExpr::Value(crate::RuntimeValue::Bool(true))),
            cases: vec![
                crate::RuntimeComputationalMatchCase {
                    constructor: symbols.itree_ret.clone(),
                    argument_binders: 1,
                    recursive_positions: Vec::new(),
                    lifted_host_positions: Vec::new(),
                    body: RuntimeExpr::Let {
                        value: Box::new(RuntimeExpr::Value(crate::RuntimeValue::Bool(false))),
                        body: Box::new(RuntimeExpr::Value(crate::RuntimeValue::Bool(true))),
                    },
                },
                crate::RuntimeComputationalMatchCase {
                    constructor: symbols.itree_vis.clone(),
                    argument_binders: 2,
                    recursive_positions: vec![1],
                    lifted_host_positions: Vec::new(),
                    body: RuntimeExpr::Value(crate::RuntimeValue::Bool(false)),
                },
            ],
            default: crate::RuntimeTrap {
                code: crate::RuntimeTrapCode::ExplicitTrap,
                message: "unmatched return-fold constructor".into(),
            },
        };
        let source = RuntimeExpr::ComputationalMatch {
            scrutinee: Box::new(inner),
            cases: vec![
                crate::RuntimeComputationalMatchCase {
                    constructor: symbols.itree_ret.clone(),
                    argument_binders: 1,
                    recursive_positions: Vec::new(),
                    lifted_host_positions: Vec::new(),
                    body: RuntimeExpr::Value(crate::RuntimeValue::Bool(true)),
                },
                crate::RuntimeComputationalMatchCase {
                    constructor: symbols.itree_vis.clone(),
                    argument_binders: 2,
                    recursive_positions: vec![1],
                    lifted_host_positions: Vec::new(),
                    body: RuntimeExpr::Value(crate::RuntimeValue::Bool(false)),
                },
            ],
            default: crate::RuntimeTrap {
                code: crate::RuntimeTrapCode::ExplicitTrap,
                message: "unmatched enclosing fold constructor".into(),
            },
        };
        let plan = super::super::plan_static_transition_graph_with_symbols(
            &source,
            &BTreeMap::new(),
            &symbols,
            super::super::AbiRootIngress::Value,
            false,
        )
        .expect("the checked-shape fold has a planned source graph");
        let root = plan.root_occurrence.expect("enclosing fold origin");
        let inner = child(&plan, root, 0).expect("inner fold in scrutinee");
        let ret_let = child(&plan, inner, 1).expect("inner Ret case body");
        let ret_body = child(&plan, ret_let, 1).expect("Let body");
        let let_value = child(&plan, ret_let, 0).expect("Let value");
        let vis_body = child(&plan, inner, 2).expect("inner Vis case body");
        let parent_map = parents(&plan).expect("one exact parent per source child");
        let roles = BracketRoles::from(&symbols);
        assert_eq!(
            return_fold(&plan, &parent_map, &roles, ret_body)
                .expect("Ret case's Let body is a valid positional tail"),
            root,
        );
        for dispatch in [let_value, vis_body] {
            assert_refusal(
                return_fold(&plan, &parent_map, &roles, dispatch),
                "acquire dispatch has no positional return fold",
            );
        }
    }

    fn walk_test_body<'a>(
        body: &'a RuntimeExpr,
        declarations: &BTreeMap<&str, &'a RuntimeDeclaration>,
        depth: usize,
    ) -> Result<(BTreeSet<StaticOriginId>, BTreeSet<StaticOriginId>), CraneliftBackendError> {
        let symbols = NativeProcessSymbols::legacy_prelude();
        let plan = super::super::plan_static_transition_graph_with_symbols(
            body, declarations, &symbols, super::super::AbiRootIngress::Value, false,
        ).expect("the control has a planned source graph");
        let mut visited = BTreeSet::new();
        let mut exits = BTreeSet::new();
        let mut crossed = BTreeSet::new();
        body_walk(&plan, plan.root_occurrence.expect("the body has a source origin"),
            &BracketRoles::from(&symbols), &template(11).key, depth,
            &mut visited, &mut exits, &mut crossed)?;
        Ok((visited, exits))
    }

    fn marked(role: CheckedBracketMarkRole) -> CheckedBracketRegionMarker {
        CheckedBracketRegionMarker {
            owner: "measured-bracket-owner".into(), role, constructor_node_id: 1,
            acquire_vis_path: vec![0], acquire_response_binder_path: vec![1],
            ok_resource_binder_path: vec![0, 1], finalizer_path: vec![2],
        }
    }

    fn graph_region(acquire: u32, resume: u32, settlement: u32,
        body: &[u32], crossed: &[u32]) -> BracketStaticRegion {
        let mut region = template(settlement);
        region.acquire = StaticOriginId(acquire);
        region.resume = StaticOriginId(resume);
        region.body = body.iter().copied().map(StaticOriginId).collect();
        region.crossed_settlements = crossed.iter().copied().map(StaticOriginId).collect();
        region
    }

    /// Promise class: durable invariant. Duplicate ownership of the same
    /// settlement origin and an extra raw S are independently refused.
    #[test]
    fn dual_bracket_ownership_refuses_by_exact_origin() {
        let mut duplicates = [template(11), template(11)];
        assert_refusal(assign_parent_forest(&mut duplicates),
            "dual bracket ownership of one settlement");
        let raw = BTreeMap::from([(StaticOriginId(12), BTreeSet::new())]);
        assert_refusal(bind_bracket_contexts(roles(), &[template(11)], &raw, &|_, _| Ok(false)),
            "dual ownership: raw marked settlement has no static region");
    }

    /// Promise class: durable invariant. Each marked source region requires a
    /// Finalizer and its exact response context, rather than an inferred key.
    #[test]
    fn unowned_marked_settlement_refuses_without_finalizer_or_context() {
        let group = MarkGroup {
            acquire: vec![(StaticOriginId(1), marked(CheckedBracketMarkRole::Acquire))],
            finalizers: Vec::new(),
        };
        assert_refusal(exact_mark_pair(&group),
            "an unowned marked settlement has no Finalizer");
        assert_refusal(bind_bracket_contexts(roles(), &[template(11)], &BTreeMap::new(), &|_, _| Ok(false)),
            "unowned marked settlement has no exact response context");
    }

    /// Promise class: durable invariant. A second Finalizer at one authenticated
    /// region key must refuse even when both would reach the same source Vis.
    #[test]
    fn one_region_cannot_own_two_settlement_effects() {
        let finalizer = marked(CheckedBracketMarkRole::Finalizer);
        let group = MarkGroup {
            acquire: vec![(StaticOriginId(1), marked(CheckedBracketMarkRole::Acquire))],
            finalizers: vec![(StaticOriginId(11), finalizer.clone()),
                (StaticOriginId(12), finalizer)],
        };
        assert_refusal(exact_mark_pair(&group),
            "one region owns two settlement effects");
    }

    /// Promise class: durable invariant. A parent whose Body contains a child
    /// Acquire but not that child's settlement edge cannot form a scope exit.
    #[test]
    fn crossing_region_without_child_settlement_refuses() {
        let mut regions = [graph_region(1, 2, 11, &[21, 22], &[]),
            graph_region(21, 22, 12, &[30], &[])];
        assert_refusal(assign_parent_forest(&mut regions),
            "crossing regions: child settlement was not crossed");
    }

    /// Promise class: durable invariant. A cycle over two otherwise valid
    /// crossed-settlement edges must refuse at the cycle-specific gate.
    #[test]
    fn bracket_parent_cycle_refuses() {
        let mut regions = [graph_region(1, 2, 11, &[1, 2, 3, 4], &[12]),
            graph_region(3, 4, 12, &[1, 2, 3, 4], &[11])];
        assert_refusal(assign_parent_forest(&mut regions), "bracket parent cycle");
    }

    /// Promise class: durable invariant. Two enclosing Bodies neither nested
    /// in the other cannot both claim the same child's Acquire.
    #[test]
    fn two_incomparable_parents_refuse() {
        let mut regions = [graph_region(1, 2, 11, &[21, 22, 31], &[13]),
            graph_region(3, 4, 12, &[21, 22, 32], &[13]),
            graph_region(21, 22, 13, &[41], &[])];
        assert_refusal(assign_parent_forest(&mut regions),
            "two parents have incomparable Body sets");
    }

    /// Promise class: durable invariant. A child's Resume must be inside its
    /// parent's Body, even when its Acquire is inside and settlement is crossed.
    #[test]
    fn child_resume_outside_parent_body_refuses() {
        let mut regions = [graph_region(1, 2, 11, &[21], &[12]),
            graph_region(21, 22, 12, &[30], &[])];
        assert_refusal(assign_parent_forest(&mut regions),
            "child resume outside the parent body");
    }

    /// Promise class: durable invariant. A genuinely nested child with its
    /// resume in the parent Body and a crossed S has exactly that parent.
    #[test]
    fn nested_bracket_parent_is_selected_by_body_containment() {
        let mut regions = [graph_region(1, 2, 11, &[21, 22], &[12]),
            graph_region(21, 22, 12, &[30], &[])];
        assign_parent_forest(&mut regions).expect("one exact nested parent");
        assert_eq!(regions[0].parent, None);
        assert_eq!(regions[1].parent, Some(0));
    }

    /// Promise class: durable invariant. A returned Body trap with no outgoing
    /// S edge cannot masquerade as an ordinary Body exit in the bounded walk.
    #[test]
    fn body_trap_without_settlement_edge_refuses() {
        let symbols = NativeProcessSymbols::legacy_prelude();
        let root = RuntimeExpr::Trap(crate::RuntimeTrap {
            code: crate::RuntimeTrapCode::ExplicitTrap,
            message: "measured body trap".into(),
        });
        let plan = super::super::plan_static_transition_graph_with_symbols(
            &root, &BTreeMap::new(), &symbols, super::super::AbiRootIngress::Value, false,
        ).expect("the source Trap has a planned origin");
        let mut visited = BTreeSet::new();
        let mut exits = BTreeSet::new();
        let mut crossed = BTreeSet::new();
        assert_refusal(body_walk(&plan, plan.root_occurrence.unwrap(),
            &BracketRoles::from(&symbols), &template(11).key, 0,
            &mut visited, &mut exits, &mut crossed),
            "body trap has no settlement edge");
        assert_eq!(visited.len(), 1, "the refusal reached the exact Trap source");
        assert!(exits.is_empty());
    }

    /// Promise class: durable invariant. An unbound variable cannot become a
    /// body-tail transfer merely because it occurs in a Call callee position.
    #[test]
    fn body_tail_variable_callee_refuses() {
        let body = RuntimeExpr::Call {
            callee: Box::new(RuntimeExpr::Var(0)), args: Vec::new(),
        };
        let symbols = NativeProcessSymbols::legacy_prelude();
        let plan = super::super::plan_static_transition_graph_with_symbols(
            &body, &BTreeMap::new(), &symbols,
            super::super::AbiRootIngress::Value, false,
        ).expect("the variable Call has a source origin");
        let mut visited = BTreeSet::new();
        let mut exits = BTreeSet::new();
        let mut crossed = BTreeSet::new();
        assert_refusal(body_walk(&plan, plan.root_occurrence.unwrap(),
            &BracketRoles::from(&symbols), &template(11).key, 0,
            &mut visited, &mut exits, &mut crossed),
            "body tail leaves the region unit");
        assert_eq!(visited.len(), 1, "the Call reached the tail walk");
    }

    /// Promise class: durable invariant. A one-argument call cannot enter a
    /// closure requiring two arguments, even if its body would reach a return.
    #[test]
    fn body_tail_partial_lexical_application_refuses() {
        let body = RuntimeExpr::Call {
            callee: Box::new(RuntimeExpr::LexicalClosure {
                captures: Vec::new(), params: vec!["a".into(), "b".into()],
                body: Box::new(RuntimeExpr::Construct {
                    constructor: NativeProcessSymbols::legacy_prelude().itree_ret,
                    args: vec![RuntimeExpr::Var(0)],
                }),
            }),
            args: vec![RuntimeExpr::Var(0)],
        };
        let symbols = NativeProcessSymbols::legacy_prelude();
        let plan = super::super::plan_static_transition_graph_with_symbols(
            &body, &BTreeMap::new(), &symbols,
            super::super::AbiRootIngress::Value, false,
        ).expect("the partial Call has a source origin");
        let mut visited = BTreeSet::new();
        let mut exits = BTreeSet::new();
        let mut crossed = BTreeSet::new();
        assert_refusal(body_walk(&plan, plan.root_occurrence.unwrap(),
            &BracketRoles::from(&symbols), &template(11).key, 0,
            &mut visited, &mut exits, &mut crossed),
            "body tail leaves the region unit");
        assert_eq!(visited.len(), 1);
    }

    /// Promise class: durable invariant. A planned declaration call may end
    /// a forwarding bind scrutinee, but cannot bypass settlement at depth 0.
    #[test]
    fn declared_body_tail_needs_forwarding_bind_depth() {
        let declaration = RuntimeDeclaration {
            symbol: "decl:body-tail-control".into(),
            kind: RuntimeDeclarationKind::Transparent {
                body: RuntimeExpr::Value(crate::RuntimeValue::Bool(true)),
            },
            metadata: crate::RuntimeSymbolMetadata::empty(),
        };
        let body = RuntimeExpr::Call {
            callee: Box::new(RuntimeExpr::DeclarationRef {
                symbol: declaration.symbol.clone(),
            }),
            args: Vec::new(),
        };
        let declarations = BTreeMap::from([(declaration.symbol.as_str(), &declaration)]);
        let symbols = NativeProcessSymbols::legacy_prelude();
        let plan = super::super::plan_static_transition_graph_with_symbols(
            &body, &declarations, &symbols,
            super::super::AbiRootIngress::Value, false,
        ).expect("the declared target is planned");
        let origin = plan.root_occurrence.unwrap();
        assert!(matches!(applied_tail(&plan, origin), Ok(AppliedTail::Declared)),
            "the declared target must be planned, not inferred from its name");
        let mut visited = BTreeSet::new();
        let mut exits = BTreeSet::new();
        let mut crossed = BTreeSet::new();
        assert_refusal(body_walk(&plan, origin, &BracketRoles::from(&symbols),
            &template(11).key, 0, &mut visited, &mut exits, &mut crossed),
            "body bypasses settlement");
        assert!(walk_test_body(&body, &declarations, 1).is_ok(),
            "the same declared computation returns through the bind at depth 1");
    }

    fn staged_marked_tail(in_argument: bool)
        -> (BTreeSet<StaticOriginId>, BTreeSet<StaticOriginId>, StaticOriginId)
    {
        let symbols = NativeProcessSymbols::legacy_prelude();
        let settlement = || RuntimeExpr::Construct {
            constructor: symbols.itree_vis.clone(),
            args: vec![RuntimeExpr::Construct {
                constructor: symbols.coproduct_in_l.clone(),
                args: vec![RuntimeExpr::Value(crate::RuntimeValue::Bool(false))],
            }, RuntimeExpr::LexicalClosure {
                captures: Vec::new(), params: vec!["settled".into()],
                body: Box::new(RuntimeExpr::Construct {
                    constructor: symbols.itree_ret.clone(),
                    args: vec![RuntimeExpr::Var(0)],
                }),
            }],
        };
        let source = RuntimeExpr::Call {
            callee: Box::new(RuntimeExpr::LexicalClosure {
                captures: Vec::new(), params: vec!["body".into()],
                body: Box::new(if in_argument {
                    RuntimeExpr::Construct {
                        constructor: symbols.itree_ret.clone(),
                        args: vec![RuntimeExpr::Var(0)],
                    }
                } else { settlement() }),
            }),
            args: vec![if in_argument { settlement() } else {
                RuntimeExpr::Value(crate::RuntimeValue::Bool(true))
            }],
        };
        let mut plan = super::super::plan_static_transition_graph_with_symbols(
            &source, &BTreeMap::new(), &symbols,
            super::super::AbiRootIngress::Value, false,
        ).expect("the unmarked fixture has a source graph");
        let root = plan.root_occurrence.expect("the application has an origin");
        let s = if in_argument { child(&plan, root, 1) }
            else { child(&plan, child(&plan, root, 0).unwrap(), 0) }
            .expect("the Vis source is in the chosen position");
        let marker = child(&plan, child(&plan, s, 0).unwrap(), 0).unwrap();
        // Isolate body_walk after source planning. The pre-existing leaf is
        // replaced by a checked Finalizer only here, without changing any
        // graph edge. Full marker pairing is tested separately; this unit
        // varies solely whether the authenticated S sits in the body tail or
        // in an application argument.
        let finalizer = Box::leak(Box::new(RuntimeExpr::CheckedBracketFinalizer {
            region: Box::new(marked(CheckedBracketMarkRole::Finalizer)),
            body: Box::new(RuntimeExpr::Construct {
                constructor: symbols.itree_ret.clone(),
                args: vec![RuntimeExpr::Value(crate::RuntimeValue::Bool(true))],
            }),
        }));
        plan.source_occurrences[marker.0 as usize]
            .as_mut().expect("the marker slot is planned").expr = finalizer;
        let mut visited = BTreeSet::new();
        let mut exits = BTreeSet::new();
        let mut crossed = BTreeSet::new();
        body_walk(&plan, root, &BracketRoles::from(&symbols), &template(11).key,
            usize::from(in_argument), &mut visited, &mut exits, &mut crossed)
            .expect("the saturated lexical call transfers to its body");
        (visited, exits, s)
    }

    /// Promise class: durable invariant. A saturated lexical application
    /// transfers to its body and counts the one checked settlement at its Vis.
    #[test]
    fn saturated_lexical_body_tail_records_exact_settlement() {
        let (visited, exits, settlement) = staged_marked_tail(false);
        assert!(visited.contains(&settlement));
        assert_eq!(exits, BTreeSet::from([settlement]));
        require_body_exits(&exits, settlement).expect("the exit is the selected S");
    }

    /// Promise class: durable invariant. An application argument is not a
    /// body tail; hiding S there cannot satisfy the region's exit equality.
    #[test]
    fn settlement_hidden_in_application_argument_refuses_at_exit_equality() {
        let (visited, exits, settlement) = staged_marked_tail(true);
        assert!(!visited.contains(&settlement));
        assert!(exits.is_empty());
        assert_refusal(require_body_exits(&exits, settlement),
            "bracket Body exits do not equal its authenticated settlement marks");
    }

    /// Durable invariant: each exact source-return context over one marked S
    /// mints a separate plane instance; the source S alone is not an ID.
    #[test]
    fn two_context_keys_over_one_settlement_mint_distinct_instances() {
        let origin = StaticOriginId(11);
        let inline = |call| BracketResponseContextKey::Inline {
            producer_call_origin: StaticOriginId(call),
            response_origin: StaticOriginId(20), vis_origin: origin,
            operation_root_origin: StaticOriginId(21),
        };
        let first = inline(31);
        let second = inline(32);
        assert_ne!(first, second);
        let raw = BTreeMap::from([(origin, BTreeSet::from([first.clone(), second.clone()]))]);
        let plan = bind_bracket_contexts(roles(), &[template(origin.0)], &raw, &|_, _| Ok(false)).unwrap();
        assert_eq!(plan.regions.len(), 2);
        assert_eq!(plan.regions[0].settlement, origin);
        assert_eq!(plan.regions[1].settlement, origin);
        assert_ne!(plan.regions[0].id, plan.regions[1].id);
        assert_eq!(plan.regions.iter().map(|region| region.context.clone())
            .collect::<BTreeSet<_>>(), BTreeSet::from([first, second]));
    }
}
