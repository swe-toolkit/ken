//! Static membership for value-returning carried recursor units.
//!
//! The installed planner declaration controls the route. Lowering checks
//! pending frame identities only to choose between a call and a header jump
//! for that declared target; it does not classify outline eligibility.

use super::{planner_capacity_error, planner_error, CraneliftBackendError, PredeclaredFunctionId, RuntimeExpr, StaticOriginId, StaticTransitionPlan};
use super::continuations::{
    continuation_owner_entry_sources, continuation_owner_source_root,
    walk_continuation_value_environment, ContinuationValueSourceAuthority,
};
use super::{owner_keyed::OwnerKeyedFamily, occurrence_authority, ContinuationEmissionOwner};
use crate::OrientedSubcontinuationPlanV1;
use std::collections::BTreeSet;

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(in crate::cranelift_backend) struct CarriedRecursorKey {
    pub origin: StaticOriginId,
    pub frame: u64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum CarriedRecursorIneligibility {
    OwnerKeyedFactNotIssuedForUnit {
        origin: StaticOriginId,
        family: OwnerKeyedFamily,
        owner: ContinuationEmissionOwner,
    },
}

impl StaticTransitionPlan<'_> {
    pub(in crate::cranelift_backend) fn install_host_carried_recursors(
        &mut self, oriented: Option<&OrientedSubcontinuationPlanV1>,
    ) -> Result<(), CraneliftBackendError> {
        if let Some(oriented) = oriented {
            self.host_carried_recursors = self.carried_recursor_candidates(oriented)?;
        }
        Ok(())
    }

    pub(in crate::cranelift_backend) fn is_host_carried_recursor(&self, key: CarriedRecursorKey) -> bool {
        self.host_carried_recursors.contains(&key)
    }

    pub(in crate::cranelift_backend) fn install_carried_recursors(
        &mut self,
        oriented: Option<&OrientedSubcontinuationPlanV1>,
    ) -> Result<(), CraneliftBackendError> {
        let Some(oriented) = oriented else { return Ok(()); };
        // Derive eligibility for the entire source population before issuing
        // ids; a new unit must not enter the census that authorizes it.
        let mut eligible = Vec::new();
        for key in self.carried_recursor_candidates(oriented)? {
            let reason = self.carried_recursor_ineligibility(key)?;
            #[cfg(feature = "checked-ih-realization-observation")]
            super::owner_keyed::observe::record(self, key, reason)?;
            if let Some(reason) = reason {
                self.ineligible_carried_recursors.insert(key, reason);
            } else {
                eligible.push(key);
            }
        }
        let mut next = self.emittable_units()?.iter().map(|unit| unit.function().0)
            .max().map_or(0, |id| u64::from(id) + 1);
        for key in eligible {
            let captures = u32::try_from(self.carried_recursor_lexical_environment(key)?.len())
                .map_err(|_| planner_capacity_error("carried recursor captures exhausted"))?;
            let function = PredeclaredFunctionId(u32::try_from(next)
                .map_err(|_| planner_capacity_error("carried recursor unit identity exhausted"))?);
            self.abi.add_carried_recursor(key, function, captures)?;
            next += 1;
        }
        Ok(())
    }

    fn carried_recursor_ineligibility(
        &self,
        key: CarriedRecursorKey,
    ) -> Result<Option<CarriedRecursorIneligibility>, CraneliftBackendError> {
        for origin in self.carried_recursor_origins(key)? {
            if let Some((family, owner)) = self.owner_keyed_facts_at(origin)?.next() {
                return Ok(Some(CarriedRecursorIneligibility::OwnerKeyedFactNotIssuedForUnit {
                    origin, family, owner,
                }));
            }
        }
        Ok(None)
    }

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

    pub(in crate::cranelift_backend) fn carried_recursor_is_ineligible(
        &self,
        key: CarriedRecursorKey,
    ) -> bool {
        self.ineligible_carried_recursors.contains_key(&key)
    }

    pub(in crate::cranelift_backend) fn carried_recursor_owns_scope(
        &self,
        key: CarriedRecursorKey,
        origin: StaticOriginId,
    ) -> Result<bool, CraneliftBackendError> {
        if key.origin == origin {
            return Ok(true);
        }
        for case in self.source_match_case_body_origins(key.origin)? {
            if self.source_origins_in_owner_subtree(case)?.contains(&origin) {
                return Ok(true);
            }
        }
        Ok(false)
    }

    pub(in crate::cranelift_backend) fn carried_recursor_source_owner(
        &self,
        key: CarriedRecursorKey,
    ) -> Result<PredeclaredFunctionId, CraneliftBackendError> {
        Ok(occurrence_authority(self, key.origin)?.owner)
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

    /// The raw lexical prefix, before a generated context's input suffix.
    /// Keep the per-binding authority: lexical length alone is not a runtime
    /// capture contract and cannot decide which bindings are compile-time.
    pub(super) fn carried_recursor_lexical_environment(
        &self,
        key: CarriedRecursorKey,
    ) -> Result<Vec<ContinuationValueSourceAuthority>, CraneliftBackendError> {
        let owner = occurrence_authority(self, key.origin)?.owner;
        let root = continuation_owner_source_root(self, owner)?;
        let entry = continuation_owner_entry_sources(self, owner)?
            .into_iter()
            .map(ContinuationValueSourceAuthority::source)
            .collect::<Vec<_>>();
        let (_, reached) = walk_continuation_value_environment(self, root, key.origin, &entry)?;
        reached.ok_or_else(|| planner_error("carried recursor source environment is unreachable"))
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
