//! Checked source membership for in-host carried returns.
//!
//! Membership enables the return protocol, not a separate emitter. The
//! lowering still compares the pending frame identities at each edge.

use super::brackets::BracketSettlementControlView;
use super::{planner_error, CraneliftBackendError, RuntimeExpr, StaticOriginId, StaticTransitionPlan};
use crate::OrientedSubcontinuationPlanV1;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(in crate::cranelift_backend) struct CarriedRecursorKey {
    pub origin: StaticOriginId,
    pub frame: u64,
}

/// Why a carried-recursor candidate keeps the inline route.
///
/// The host route lowers a key's case bodies under one invocation-return
/// frame and returns the key's answer to its caller. Each reason names an
/// issued fact inside the key's case bodies that holds only when those bodies
/// are composed into the enclosing eliminators, as on the inline route.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(in crate::cranelift_backend) enum HostRouteInlineReason {
    /// A delivery whose head is `head` lies in the scrutinee of `clause`, a
    /// bracket return clause outside the key's case bodies. The carried
    /// activation holds no frame that settles the region.
    HostRouteNeedsOuterBracketClause { head: StaticOriginId, clause: StaticOriginId, region: u32 },
    /// A wrapped checked-IH transport reader at `reader` consumes a residual
    /// of the enclosing eliminator `source_continuation`, and its source
    /// answer reaches an origin other than the reader's destination body. On
    /// the host route that answer comes back through the invocation return as
    /// a plain value, not the residual the reader decodes.
    HostRouteNeedsOuterTransportOwner {
        reader: StaticOriginId,
        seat: StaticOriginId,
        source_continuation: StaticOriginId,
    },
    /// A continuation result edge whose producer Construct `construct` lies in
    /// the key's case bodies and whose producer result `result` lies outside
    /// them. Its detached-result seat must receive the planned constructor at
    /// `construct`; on the host route that constructor comes back through the
    /// invocation return as a plain carried value.
    HostRouteNeedsDetachedConstructor {
        construct: StaticOriginId,
        result: StaticOriginId,
    },
    /// A Tail producer-to-Ret member whose producer call `producer` lies in
    /// the key's case bodies and whose certificate entry `entry` lies outside
    /// them. Its forward edge replaces the entry's arrival only when both are
    /// lowered in one composed eliminator; on the host route the entry is
    /// lowered again after the key returns.
    HostRouteNeedsComposedForwardRet {
        producer: StaticOriginId,
        entry: StaticOriginId,
    },
}

impl StaticTransitionPlan<'_> {
    /// Fix each candidate's route once, from facts already issued. Lowering
    /// reads only the resulting host-carried set.
    pub(in crate::cranelift_backend) fn install_host_carried_recursors(
        &mut self, oriented: Option<&OrientedSubcontinuationPlanV1>,
    ) -> Result<(), CraneliftBackendError> {
        let Some(oriented) = oriented else { return Ok(()) };
        let candidates = self.carried_recursor_candidates(oriented)?;
        if candidates.is_empty() {
            return Ok(());
        }
        let brackets = BracketSettlementControlView::from_plan(self)?;
        let mut host = BTreeSet::new();
        let mut inline = BTreeMap::new();
        for key in candidates {
            match self.host_route_inline_reason(key, &brackets)? {
                Some(reason) => { inline.insert(key, reason); }
                None => { host.insert(key); }
            }
        }
        self.host_carried_recursors = host;
        self.host_route_inline_reasons = inline;
        Ok(())
    }

    pub(in crate::cranelift_backend) fn is_host_carried_recursor(&self, key: CarriedRecursorKey) -> bool {
        self.host_carried_recursors.contains(&key)
    }

    /// Refuse before lowering when a host-carried key's case bodies hold a
    /// fact the host route cannot honour. This catches a route set that
    /// changed after the decision; it shares the comparands with the route
    /// authority, so it does not catch a comparand the authority misses.
    pub(in crate::cranelift_backend) fn validate_host_carried_routes(&self) -> Result<(), CraneliftBackendError> {
        if self.host_carried_recursors.is_empty() {
            return Ok(());
        }
        let brackets = BracketSettlementControlView::from_plan(self)?;
        for &key in &self.host_carried_recursors {
            if let Some(reason) = self.host_route_inline_reasons.get(&key) {
                return Err(planner_error(format!(
                    "HostCarriedRouteMismatch: key {key:?} is host-carried and kept inline by {reason:?}",
                )));
            }
            if let Some(reason) = self.host_route_inline_reason(key, &brackets)? {
                return Err(planner_error(format!(
                    "HostCarriedRouteMismatch: host-carried key {key:?} fails {reason:?}",
                )));
            }
        }
        Ok(())
    }

    /// The first fact in `key`'s case bodies that the host route cannot honour.
    fn host_route_inline_reason(
        &self,
        key: CarriedRecursorKey,
        brackets: &BracketSettlementControlView,
    ) -> Result<Option<HostRouteInlineReason>, CraneliftBackendError> {
        let mut body = BTreeSet::new();
        for root in self.source_match_case_body_origins(key.origin)? {
            body.extend(self.origin_subtree(root));
        }
        if let Some(reason) = self.host_route_bracket_obligation(key, &body, brackets)? {
            return Ok(Some(reason));
        }
        if let Some(reason) = self.host_route_transport_obligation(key, &body)? {
            return Ok(Some(reason));
        }
        if let Some(reason) = self.host_route_detached_result_obligation(&body)? {
            return Ok(Some(reason));
        }
        Ok(self.forward_ret_entry_outside(&body)?.map(|(producer, entry)| {
            HostRouteInlineReason::HostRouteNeedsComposedForwardRet { producer, entry }
        }))
    }

    /// A continuation result edge produced inside the case bodies and
    /// answered outside them. A checked-IH transport source is excluded: its
    /// detached seat takes the carried result as the transport payload.
    fn host_route_detached_result_obligation(
        &self,
        body: &BTreeSet<StaticOriginId>,
    ) -> Result<Option<HostRouteInlineReason>, CraneliftBackendError> {
        for edge in self.prefusion_continuation_result_edges()? {
            if !body.contains(&edge.producer_construct_origin)
                || body.contains(&edge.producer_result_origin)
                || self.checked_ih_environment_transport_source(&edge.identity).is_some()
            {
                continue;
            }
            return Ok(Some(HostRouteInlineReason::HostRouteNeedsDetachedConstructor {
                construct: edge.producer_construct_origin,
                result: edge.producer_result_origin,
            }));
        }
        Ok(None)
    }

    /// The plan image of `require_bracket_clause_on_stack` with the carried
    /// stack: the invocation-return frame plus the computational frames
    /// introduced inside the case bodies, and no active frame.
    fn host_route_bracket_obligation(
        &self,
        key: CarriedRecursorKey,
        body: &BTreeSet<StaticOriginId>,
        brackets: &BracketSettlementControlView,
    ) -> Result<Option<HostRouteInlineReason>, CraneliftBackendError> {
        if brackets.regions().next().is_none() {
            return Ok(None);
        }
        let heads = body.iter().copied()
            .filter(|origin| *origin != key.origin && self.is_computational_match(*origin))
            .collect::<Vec<_>>();
        let mut scrutinees = BTreeMap::new();
        for &head in &heads {
            scrutinees.insert(head, self.origin_subtree(self.child_static_origin(head, 0)?));
        }
        for &head in &heads {
            let frames = heads.iter().copied()
                .filter(|frame| *frame == head || scrutinees[frame].contains(&head))
                .collect::<Vec<_>>();
            for region in brackets.regions() {
                let Some(clause) = region.clause_origin() else { continue };
                if clause == key.origin || frames.contains(&clause)
                    || !region.clause_scrutinee_contains(head)
                {
                    continue;
                }
                let settled = frames.iter().any(|frame| region.clause_scrutinee_contains(*frame)
                    && brackets.regions().any(|nested| nested.clause_origin() == Some(*frame)));
                if !settled {
                    return Ok(Some(HostRouteInlineReason::HostRouteNeedsOuterBracketClause {
                        head, clause, region: region.id().ordinal(),
                    }));
                }
            }
        }
        Ok(None)
    }

    /// A wrapped transport reader in the case bodies whose source is an
    /// enclosing eliminator's continuation, answered at an origin other than
    /// the reader's destination body.
    fn host_route_transport_obligation(
        &self,
        key: CarriedRecursorKey,
        body: &BTreeSet<StaticOriginId>,
    ) -> Result<Option<HostRouteInlineReason>, CraneliftBackendError> {
        for transport in &self.checked_ih_environment_transports {
            let source_continuation = transport.source_continuation_origin();
            if source_continuation == key.origin
                || !body.contains(&transport.seat())
                || !body.contains(&transport.destination_construct_origin())
                || transport.source_result_origin() == transport.destination_body_origin()
                || !self.is_computational_match(source_continuation)
            {
                continue;
            }
            let wrapped = self.recursive_residual_for_specialization(transport.source_specialization())?
                .is_some_and(|disposition| disposition.wrapped());
            if !wrapped || !self.origin_subtree(self.child_static_origin(source_continuation, 0)?)
                .contains(&key.origin)
            {
                continue;
            }
            return Ok(Some(HostRouteInlineReason::HostRouteNeedsOuterTransportOwner {
                reader: transport.destination_construct_origin(),
                seat: transport.seat(),
                source_continuation,
            }));
        }
        Ok(None)
    }

    fn is_computational_match(&self, origin: StaticOriginId) -> bool {
        matches!(self.planned_occurrence_expr(origin), Ok(RuntimeExpr::ComputationalMatch { .. }))
    }

    /// Every origin reachable from `root` through semantic children, across
    /// function owners, as `occurrence_subtree_contains` walks it.
    fn origin_subtree(&self, root: StaticOriginId) -> BTreeSet<StaticOriginId> {
        let mut seen = BTreeSet::new();
        let mut pending = vec![root];
        while let Some(origin) = pending.pop() {
            if seen.insert(origin) {
                if let Ok(children) = self.semantic.child_origins(origin) {
                    pending.extend(children.iter().copied());
                }
            }
        }
        seen
    }

    fn carried_recursor_candidates(
        &self,
        oriented: &OrientedSubcontinuationPlanV1,
    ) -> Result<BTreeSet<CarriedRecursorKey>, CraneliftBackendError> {
        // Outlining moves the whole checked match, not just the same-frame
        // calls that motivated it. A mixed frame must still reach its existing
        // inline lifted-host seating check, even when a sibling IH is callable.
        let lifted_frames = oriented.computational_ih_slots.iter().filter_map(|slot| {
            match slot.target {
                crate::CheckedComputationalIHSlotTarget::SameFrame => None,
                crate::CheckedComputationalIHSlotTarget::LiftedHost { .. } => {
                    Some(slot.frame_template_id)
                }
            }
        }).collect::<BTreeSet<_>>();
        let mut candidates = BTreeSet::new();
        for occurrence in self.source_occurrences.iter().flatten() {
            let RuntimeExpr::CheckedSubcontinuationFrame { frame_id, body } = occurrence.expr else {
                continue;
            };
            let RuntimeExpr::ComputationalMatch { cases, .. } = body.as_ref() else {
                continue;
            };
            let origin = self.child_static_origin(occurrence.static_origin, 0)?;
            for case in cases {
                let RuntimeExpr::CheckedComputationalIHSlots { slot_template_ids, body, .. } = &case.body else {
                    continue;
                };
                if slot_template_ids.len() != case.ih_binder_count() {
                    return Err(planner_error("carried recursor method has a non-bijective IH slot run"));
                }
                // Only the same-frame IHs can re-enter this eliminator. The
                // lifted-host binders are innermost in the checked telescope;
                // retain their depth without treating their uses as candidates.
                let (same_frame_slots, lifted_slots) =
                    slot_template_ids.split_at(case.recursive_positions.len());
                let mut used = IhUses::default();
                collect_non_tail_ih_slots(body, same_frame_slots, lifted_slots.len(), false, false, &mut used)?;
                if used.recursive_scrutinee {
                    return Err(super::unsupported(
                        super::LoweringCause::Fragment,
                        "CarriedSelfResumption",
                        "a re-entry of this eliminator (a CheckedRecursiveInvocation or a same-frame IH slot call) \
                         is evaluated inside a match or if scrutinee of a carried-recursor method; \
                         carried lowering does not support that re-entry".to_string(),
                    ));
                }
                if !used.non_tail.is_empty() {
                    let mut distinct = BTreeSet::new();
                    for (&slot, &position) in same_frame_slots.iter().zip(&case.recursive_positions) {
                        let template = oriented.computational_ih_slot(slot).ok_or_else(|| {
                            planner_error("carried recursor method has no checked IH slot template")
                        })?;
                        if !distinct.insert(slot)
                            || template.frame_template_id != *frame_id
                            || template.constructor != case.constructor
                            || template.recursive_position != position as u64
                            || !matches!(template.target, crate::CheckedComputationalIHSlotTarget::SameFrame)
                        {
                            return Err(planner_error("carried recursor method has a stale checked slot binding"));
                        }
                    }
                    if !lifted_frames.contains(frame_id) {
                        candidates.insert(CarriedRecursorKey { origin, frame: *frame_id });
                    }
                }
            }
        }
        Ok(candidates)
    }

}

#[derive(Default)]
struct IhUses {
    non_tail: BTreeSet<u64>,
    /// A CheckedRecursiveInvocation or a same-frame IH slot call evaluated
    /// inside an If, Match or ComputationalMatch scrutinee of this method.
    /// Native re-entry there can fault or misroute under carried lowering,
    /// so the planner refuses the method.
    recursive_scrutinee: bool,
}

fn collect_non_tail_ih_slots(
    expr: &RuntimeExpr,
    slots: &[u64],
    nested_binders: usize,
    pending: bool,
    in_scrutinee: bool,
    used: &mut IhUses,
) -> Result<(), CraneliftBackendError> {
    // The recursive IHs are the innermost binders and their source slot run
    // is in recursive-position order; the environment uses de Bruijn order.
    let walk = |expr: &RuntimeExpr, added: usize, pending: bool, in_scrutinee: bool, used: &mut IhUses| {
        let depth = nested_binders.checked_add(added).ok_or_else(|| {
            planner_error("carried recursor binder depth overflow")
        })?;
        collect_non_tail_ih_slots(expr, slots, depth, pending, in_scrutinee, used)
    };
    let child = |expr: &RuntimeExpr, added: usize, pending: bool, used: &mut IhUses| {
        walk(expr, added, pending, in_scrutinee, used)
    };
    match expr {
        RuntimeExpr::CheckedBracketFinalizer { body, .. }
        | RuntimeExpr::CheckedJoinSite { body, .. }
        | RuntimeExpr::CheckedSubcontinuationFrame { body, .. }
        | RuntimeExpr::CheckedComputationalIHSlots { body, .. }
        | RuntimeExpr::CheckedComputationalIHInvocation { body, .. } => {
            child(body, 0, pending, used)?;
        }
        RuntimeExpr::CheckedRecursiveInvocation { body, .. } => {
            if in_scrutinee {
                used.recursive_scrutinee = true;
            }
            child(body, 0, pending, used)?;
        }
        RuntimeExpr::Call { callee, args } => {
            if let RuntimeExpr::Var(index) = callee.as_ref() {
                if let Some(slot) = (*index as usize)
                    .checked_sub(nested_binders)
                    .and_then(|index| slots.iter().rev().nth(index))
                {
                    if pending {
                        used.non_tail.insert(*slot);
                    }
                    // A same-frame IH slot call is a re-entry of this
                    // eliminator, the same property as a
                    // CheckedRecursiveInvocation. Lifted-host slots are not
                    // in `slots` and stay out of this key.
                    if in_scrutinee {
                        used.recursive_scrutinee = true;
                    }
                }
            }
            child(callee, 0, true, used)?;
            for arg in args {
                child(arg, 0, true, used)?;
            }
        }
        RuntimeExpr::Construct { args, .. } | RuntimeExpr::PrimitiveCall { args, .. } => {
            for arg in args {
                child(arg, 0, true, used)?;
            }
        }
        RuntimeExpr::Let { value, body } => {
            child(value, 0, true, used)?;
            child(body, 1, pending, used)?;
        }
        RuntimeExpr::If { scrutinee, then_expr, else_expr } => {
            walk(scrutinee, 0, true, true, used)?;
            child(then_expr, 0, pending, used)?;
            child(else_expr, 0, pending, used)?;
        }
        RuntimeExpr::Match { scrutinee, cases, .. } => {
            walk(scrutinee, 0, true, true, used)?;
            for case in cases {
                child(&case.body, case.binders, pending, used)?;
            }
        }
        RuntimeExpr::ComputationalMatch { scrutinee, cases, .. } => {
            walk(scrutinee, 0, true, true, used)?;
            for case in cases {
                let binders = case.argument_binders.checked_add(case.ih_binder_count())
                    .ok_or_else(|| planner_error("carried recursor method binder count overflow"))?;
                child(&case.body, binders, pending, used)?;
            }
        }
        RuntimeExpr::LexicalClosure { captures, .. } => {
            // Captures are evaluated here. The retained body is a different
            // invocation, not work on the caller's source continuation.
            for capture in captures {
                child(capture, 0, true, used)?;
            }
        }
        RuntimeExpr::Record { fields } => {
            for (_, value) in fields {
                child(value, 0, true, used)?;
            }
        }
        RuntimeExpr::Project { record, .. } => child(record, 0, true, used)?,
        RuntimeExpr::Effect { capability, args, .. } => {
            if let Some(capability) = capability {
                child(&capability.value, 0, true, used)?;
            }
            for arg in args {
                child(arg, 0, true, used)?;
            }
        }
        RuntimeExpr::Value(_) | RuntimeExpr::Var(_) | RuntimeExpr::Closure { .. }
        | RuntimeExpr::DeclarationRef { .. } | RuntimeExpr::ImportedDeclarationRef { .. }
        | RuntimeExpr::Trap(_) => {}
    }
    Ok(())
}
