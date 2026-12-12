//! Checked source membership for in-host carried returns.
//!
//! Membership enables the return protocol, not a separate emitter. The
//! lowering still compares the pending frame identities at each edge.

use super::{planner_error, CraneliftBackendError, RuntimeExpr, StaticOriginId, StaticTransitionPlan};
use crate::OrientedSubcontinuationPlanV1;
use std::collections::BTreeSet;

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(in crate::cranelift_backend) struct CarriedRecursorKey {
    pub origin: StaticOriginId,
    pub frame: u64,
}

impl StaticTransitionPlan<'_> {
    pub(in crate::cranelift_backend) fn install_host_carried_recursors(
        &mut self, oriented: Option<&OrientedSubcontinuationPlanV1>,
    ) -> Result<(), CraneliftBackendError> {
        if let Some(oriented) = oriented {
            let candidates = self.carried_recursor_candidates(oriented)?;
            #[cfg(feature = "checked-ih-realization-observation")]
            super::carried_bracket_observation::record(self, &candidates)?;
            self.host_carried_recursors = candidates;
        }
        Ok(())
    }

    pub(in crate::cranelift_backend) fn is_host_carried_recursor(&self, key: CarriedRecursorKey) -> bool {
        self.host_carried_recursors.contains(&key)
    }

    #[cfg(feature = "checked-ih-realization-observation")]
    pub(super) fn carried_recursor_origins(
        &self,
        key: CarriedRecursorKey,
    ) -> Result<BTreeSet<StaticOriginId>, CraneliftBackendError> {
        let mut origins = BTreeSet::from([key.origin]);
        for root in self.source_match_case_body_origins(key.origin)? {
            origins.extend(self.source_origins_in_owner_subtree(root)?);
        }
        Ok(origins)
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
                        "a recursive invocation (CheckedRecursiveInvocation) is evaluated inside a \
                         match or if scrutinee of a carried-recursor method; carried lowering does \
                         not support that re-entry".to_string(),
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
    /// A CheckedRecursiveInvocation evaluated anywhere inside an If, Match or
    /// ComputationalMatch scrutinee of this method body. Its native re-entry
    /// under carried lowering faults or misroutes (SCRUTINEE-PENDING build
    /// evidence, 16/16 F1/F2), so the planner refuses the method.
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
            if pending {
                if let RuntimeExpr::Var(index) = callee.as_ref() {
                    if let Some(slot) = (*index as usize)
                        .checked_sub(nested_binders)
                        .and_then(|index| slots.iter().rev().nth(index))
                    {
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
