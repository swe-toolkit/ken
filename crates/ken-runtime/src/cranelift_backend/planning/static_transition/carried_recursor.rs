//! Checked source membership for in-host carried returns.
//!
//! Membership enables the return protocol, not a separate emitter. The
//! lowering still compares the pending frame identities at each edge.

use super::brackets::BracketSettlementControlView;
use super::closure_arguments::reads_capture;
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
    /// introduced inside the case bodies, and no active frame. A key whose
    /// answer is an operand owes the clause nothing, except at a head whose
    /// answer is none, as in a closure in its case bodies.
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
                    || (region.clause_operand(key.origin) && region.clause_operand(head))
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
        // A lifted slot runs its host match again from inside a case of the
        // host, so the host must be able to return there.
        let lifted_hosts = oriented.computational_ih_slots.iter().filter_map(|slot| {
            match slot.target {
                crate::CheckedComputationalIHSlotTarget::SameFrame => None,
                crate::CheckedComputationalIHSlotTarget::LiftedHost { .. } => {
                    Some(slot.frame_templates.iter().copied())
                }
            }
        }).flatten().collect::<BTreeSet<_>>();
        let mut candidates = BTreeSet::new();
        for occurrence in self.source_occurrences.iter().flatten() {
            let RuntimeExpr::CheckedSubcontinuationFrame { frame_id, body } = occurrence.expr else {
                continue;
            };
            let RuntimeExpr::ComputationalMatch { cases, .. } = body.as_ref() else {
                continue;
            };
            let origin = self.child_static_origin(occurrence.static_origin, 0)?;
            if lifted_hosts.contains(frame_id) {
                candidates.insert(CarriedRecursorKey { origin, frame: *frame_id });
            }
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
                if used.closure_captured_scrutinee {
                    return Err(super::unsupported(
                        super::LoweringCause::Fragment,
                        "CarriedSelfResumption",
                        "a closure that captures a same-frame IH slot is reached inside a match or if \
                         scrutinee of a carried-recursor method; carried lowering covers a direct \
                         re-entry there, not one through a captured closure".to_string(),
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
                    candidates.insert(CarriedRecursorKey { origin, frame: *frame_id });
                }
            }
        }
        Ok(candidates)
    }

}

#[derive(Default)]
struct IhUses {
    non_tail: BTreeSet<u64>,
    /// A closure capturing a same-frame IH slot, reached inside an If, Match
    /// or ComputationalMatch scrutinee of this method (as a literal, or as a
    /// let-bound local). A direct re-entry there (a CheckedRecursiveInvocation
    /// or a same-frame IH slot call) is lowered through the carried resume
    /// protocol; a re-entry through the closure's retained body is not, so the
    /// planner refuses the method.
    closure_captured_scrutinee: bool,
    /// Binder levels (depth at which the binder was introduced, counted like
    /// `nested_binders`) of let-bound locals whose value is a closure that
    /// captures a same-frame IH slot, directly or through another such local.
    closure_levels: BTreeSet<usize>,
}

/// Whether `var` at binder depth `depth` names a same-frame IH slot.
fn names_same_frame_slot(var: u32, depth: usize, slots: &[u64]) -> bool {
    (var as usize)
        .checked_sub(depth)
        .is_some_and(|index| index < slots.len())
}

/// Whether `var` at binder depth `depth` names a let-bound slot-capturing
/// closure.
fn names_capturing_local(var: u32, depth: usize, used: &IhUses) -> bool {
    depth
        .checked_sub(1)
        .and_then(|top| top.checked_sub(var as usize))
        .is_some_and(|level| used.closure_levels.contains(&level))
}

/// Whether `expr` is a closure literal that reads a same-frame IH slot or a
/// slot-capturing local which it captures. A closure captures all that is in
/// scope, so its captures alone do not say so.
fn captures_same_frame_slot(expr: &RuntimeExpr, depth: usize, slots: &[u64], used: &IhUses) -> bool {
    let RuntimeExpr::LexicalClosure { captures, .. } = expr else {
        return false;
    };
    captures.iter().enumerate().any(|(position, capture)| {
        let slot = match capture {
            RuntimeExpr::Var(index) => {
                names_same_frame_slot(*index, depth, slots) || names_capturing_local(*index, depth, used)
            }
            other => captures_same_frame_slot(other, depth, slots, used),
        };
        slot && reads_capture(expr, position)
    })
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
            let capturing = captures_same_frame_slot(value, nested_binders, slots, used)
                || matches!(value.as_ref(), RuntimeExpr::Var(index)
                    if names_capturing_local(*index, nested_binders, used));
            let fresh = capturing && used.closure_levels.insert(nested_binders);
            let result = child(body, 1, pending, used);
            if fresh {
                used.closure_levels.remove(&nested_binders);
            }
            result?;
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
            if in_scrutinee && captures_same_frame_slot(expr, nested_binders, slots, used) {
                used.closure_captured_scrutinee = true;
            }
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
        RuntimeExpr::Var(index) => {
            if in_scrutinee && names_capturing_local(*index, nested_binders, used) {
                used.closure_captured_scrutinee = true;
            }
        }
        RuntimeExpr::Value(_) | RuntimeExpr::Closure { .. }
        | RuntimeExpr::DeclarationRef { .. } | RuntimeExpr::ImportedDeclarationRef { .. }
        | RuntimeExpr::Trap(_) => {}
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    //! The closure-captured path of the carried scrutinee re-entry key.
    //! A let-bound lambda, a lambda passed to a higher-order helper, and an
    //! applied lambda that each call a same-frame IH inside a scrutinee all
    //! erase to a direct IH slot call (measured at
    //! LANG-NATIVE-CARRIED-RECURSIVE-SCRUTINEE-LOWERING). A lambda passed to a
    //! recursive helper there does reach the walker: it captures the slot, but
    //! reads the result from a `let` around it, so it is not keyed. No Ken
    //! source is known whose closure reads the slot, so the walker is pinned
    //! on constructed `RuntimeExpr`s.

    use super::*;

    /// A closure over the variable `capture`, which reads it.
    fn closure_over(capture: u32) -> RuntimeExpr {
        closure_with(capture, RuntimeExpr::Var(1))
    }

    /// A closure over the variable `capture`: variable 1 of `body`, after its parameter.
    fn closure_with(capture: u32, body: RuntimeExpr) -> RuntimeExpr {
        RuntimeExpr::LexicalClosure {
            captures: vec![RuntimeExpr::Var(capture)],
            params: vec!["x".to_owned()],
            body: Box::new(body),
        }
    }

    fn call(callee: RuntimeExpr) -> RuntimeExpr {
        RuntimeExpr::Call { callee: Box::new(callee), args: Vec::new() }
    }

    fn branch_on(scrutinee: RuntimeExpr) -> RuntimeExpr {
        RuntimeExpr::If {
            scrutinee: Box::new(scrutinee),
            then_expr: Box::new(RuntimeExpr::Var(0)),
            else_expr: Box::new(RuntimeExpr::Var(0)),
        }
    }

    /// Walk `body` as a method whose one same-frame IH slot is the innermost
    /// binder, with `lifted` lifted-host binders inside it.
    fn walk(body: &RuntimeExpr, lifted: usize) -> IhUses {
        let mut used = IhUses::default();
        collect_non_tail_ih_slots(body, &[7], lifted, false, false, &mut used)
            .expect("walker accepts the constructed method body");
        used
    }

    #[test]
    fn let_bound_slot_capturing_closure_called_in_a_scrutinee_is_keyed() {
        let body = RuntimeExpr::Let {
            value: Box::new(closure_over(0)),
            body: Box::new(branch_on(call(RuntimeExpr::Var(0)))),
        };
        assert!(walk(&body, 0).closure_captured_scrutinee);
    }

    #[test]
    fn literal_slot_capturing_closure_in_a_scrutinee_is_keyed() {
        assert!(walk(&branch_on(call(closure_over(0))), 0).closure_captured_scrutinee);
    }

    /// The body reads its parameter only. A fold's arm makes such a closure when it passes a
    /// function to a recursive one and the result is read outside that function.
    #[test]
    fn a_closure_that_does_not_read_its_captured_slot_is_not_keyed() {
        let unread = closure_with(0, RuntimeExpr::Var(0));
        assert!(!walk(&branch_on(call(unread.clone())), 0).closure_captured_scrutinee);
        let bound = RuntimeExpr::Let {
            value: Box::new(unread),
            body: Box::new(branch_on(call(RuntimeExpr::Var(0)))),
        };
        assert!(!walk(&bound, 0).closure_captured_scrutinee);
    }

    #[test]
    fn local_aliasing_a_slot_capturing_closure_is_keyed() {
        let body = RuntimeExpr::Let {
            value: Box::new(closure_over(0)),
            body: Box::new(RuntimeExpr::Let {
                value: Box::new(RuntimeExpr::Var(0)),
                body: Box::new(branch_on(call(RuntimeExpr::Var(0)))),
            }),
        };
        assert!(walk(&body, 0).closure_captured_scrutinee);
    }

    #[test]
    fn direct_slot_call_in_a_scrutinee_is_covered_not_keyed() {
        let used = walk(&branch_on(call(RuntimeExpr::Var(0))), 0);
        assert!(!used.closure_captured_scrutinee);
        assert!(used.non_tail.contains(&7));
    }

    #[test]
    fn slot_capturing_closure_called_outside_a_scrutinee_is_not_keyed() {
        let body = RuntimeExpr::Let {
            value: Box::new(closure_over(0)),
            body: Box::new(call(RuntimeExpr::Var(0))),
        };
        assert!(!walk(&body, 0).closure_captured_scrutinee);
    }

    #[test]
    fn closure_over_a_lifted_host_binder_is_not_keyed() {
        // With one lifted-host binder innermost, Var(0) names it, not the
        // same-frame slot, so it stays out of the key.
        let body = RuntimeExpr::Let {
            value: Box::new(closure_over(0)),
            body: Box::new(branch_on(call(RuntimeExpr::Var(0)))),
        };
        assert!(!walk(&body, 1).closure_captured_scrutinee);
    }
}
