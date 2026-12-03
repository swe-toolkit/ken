//! Occurrence-scoped classification of static closure formals. The declaration
//! seed names the binder run; nested closure bodies start a different scope.

use super::{
    AbiUnitDefinition, ContinuationEmissionOwner, PredeclaredFunctionId, StaticOriginId,
    StaticTransitionPlan,
    planner_capacity_error, planner_error,
};
use super::abi::AbiCaptureProvenance;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(in crate::cranelift_backend) struct ClosureArgumentSpecializationId(pub(super) u32);

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
struct StaticClosureKey {
    closure_origin: StaticOriginId,
}

#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
struct ClosureArgumentSpecializationKey {
    declaration_origin: StaticOriginId,
    arguments: Vec<(u32, StaticClosureKey)>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(in crate::cranelift_backend) struct StaticClosureArgument {
    pub(in crate::cranelift_backend) position: u32,
    pub(in crate::cranelift_backend) closure_origin: StaticOriginId,
    pub(in crate::cranelift_backend) body_origin: StaticOriginId,
    pub(in crate::cranelift_backend) arity: u32,
    pub(in crate::cranelift_backend) captures: u32,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(in crate::cranelift_backend) struct PlannedClosureArgumentSpecialization {
    pub(in crate::cranelift_backend) id: ClosureArgumentSpecializationId,
    pub(in crate::cranelift_backend) original_owner: PredeclaredFunctionId,
    pub(in crate::cranelift_backend) declaration_origin: StaticOriginId,
    pub(in crate::cranelift_backend) arguments: Vec<StaticClosureArgument>,
}

#[derive(Clone, Copy, Debug)]
pub(super) enum ClosureArgumentTarget {
    Interned(ClosureArgumentSpecializationId),
    SelfForward,
}

#[derive(Clone, Debug, Default)]
pub(super) struct ClosureArgumentPlan {
    pub(super) specializations: Vec<PlannedClosureArgumentSpecialization>,
    pub(super) static_declarations: BTreeSet<PredeclaredFunctionId>,
    pub(super) targets: BTreeMap<StaticOriginId, ClosureArgumentTarget>,
    unresolved: Option<(StaticOriginId, u32)>,
}
use crate::RuntimeExpr;
use crate::cranelift_backend::CraneliftBackendError;
use crate::cranelift_backend::surface::{LoweringCause, unsupported};

#[derive(Clone, Copy, Default)]
struct FormalUses {
    callee: bool,
    changed_self_argument: bool,
    captured: bool,
    other: bool,
}

#[derive(Clone, Copy)]
enum Use {
    Callee,
    SelfArgument(usize),
    Capture,
    Other,
}

fn classify_declaration(
    plan: &StaticTransitionPlan<'_>,
    declaration_origin: StaticOriginId,
    symbol: &str,
) -> Result<(Vec<u32>, BTreeSet<StaticOriginId>), CraneliftBackendError> {
    let arity = match plan.planned_occurrence_expr(declaration_origin)? {
        RuntimeExpr::Closure { params, .. } | RuntimeExpr::LexicalClosure { params, .. } => {
            params.len()
        }
        _ => return Err(planner_error("a callable declaration has no closure seed")),
    };
    let mut self_calls = BTreeSet::new();
    let mut uses = vec![FormalUses::default(); arity];
    let body = plan.semantic.child_origin(declaration_origin, 0)?;
    let mut work = vec![(body, 0, Use::Other)];
    while let Some((origin, depth, role)) = work.pop() {
        let expr = plan.planned_occurrence_expr(origin)?;
        let children = plan.semantic.child_origins(origin)?;
        match expr {
            RuntimeExpr::Var(index) => {
                if let Some(position) = formal_position(arity, depth, *index) {
                    let uses = &mut uses[position];
                    match role {
                        Use::Callee => uses.callee = true,
                        Use::Capture => uses.captured = true,
                        Use::SelfArgument(expected) if position == expected => {}
                        Use::SelfArgument(_) | Use::Other => uses.other = true,
                    }
                }
            }
            RuntimeExpr::Call { callee, args } => {
                let self_call = matches!(callee.as_ref(), RuntimeExpr::DeclarationRef { symbol: target } if target == symbol);
                if self_call {
                    self_calls.insert(plan.semantic.child_origin(origin, 0)?);
                    // Check the whole formal run, including missing arguments.
                    // Whether a position is a candidate is decided after the walk.
                    for (position, uses) in uses.iter_mut().enumerate() {
                        uses.changed_self_argument |= !matches!(
                            args.get(position),
                            Some(RuntimeExpr::Var(index))
                                if formal_position(arity, depth, *index) == Some(position)
                        );
                    }
                }
                for (edge, &child) in children.iter().enumerate() {
                    let role = if edge == 0 {
                        Use::Callee
                    } else if self_call {
                        Use::SelfArgument(edge - 1)
                    } else {
                        Use::Other
                    };
                    work.push((child, depth, role));
                }
            }
            RuntimeExpr::Let { .. } => {
                work.push((plan.semantic.child_origin(origin, 0)?, depth, Use::Other));
                work.push((
                    plan.semantic.child_origin(origin, 1)?,
                    deeper(depth, 1)?,
                    Use::Other,
                ));
            }
            RuntimeExpr::Match { cases, .. } => {
                work.push((plan.semantic.child_origin(origin, 0)?, depth, Use::Other));
                for (position, case) in cases.iter().enumerate() {
                    work.push((
                        plan.semantic.child_origin(origin, position + 1)?,
                        deeper(depth, case.binders)?,
                        Use::Other,
                    ));
                }
            }
            RuntimeExpr::ComputationalMatch { cases, .. } => {
                work.push((plan.semantic.child_origin(origin, 0)?, depth, Use::Other));
                for (position, case) in cases.iter().enumerate() {
                    work.push((
                        plan.semantic.child_origin(origin, position + 1)?,
                        deeper(
                            deeper(depth, case.argument_binders)?,
                            case.recursive_positions.len(),
                        )?,
                        Use::Other,
                    ));
                }
            }
            RuntimeExpr::Closure { .. } => {} // Symbolic captures are not lexical operands.
            RuntimeExpr::LexicalClosure { .. } => {
                // Child 0 is the body and does not see these formals. Each
                // capture is evaluated here, before the new scope begins.
                work.extend(
                    children
                        .iter()
                        .skip(1)
                        .map(|&child| (child, depth, Use::Capture)),
                );
            }
            RuntimeExpr::CheckedBracketFinalizer { .. }
            | RuntimeExpr::CheckedJoinSite { .. }
            | RuntimeExpr::CheckedSubcontinuationFrame { .. }
            | RuntimeExpr::CheckedRecursiveInvocation { .. }
            | RuntimeExpr::CheckedComputationalIHSlots { .. }
            | RuntimeExpr::CheckedComputationalIHInvocation { .. }
            | RuntimeExpr::Value(_)
            | RuntimeExpr::If { .. }
            | RuntimeExpr::PrimitiveCall { .. }
            | RuntimeExpr::Construct { .. }
            | RuntimeExpr::Record { .. }
            | RuntimeExpr::Project { .. }
            | RuntimeExpr::DeclarationRef { .. }
            | RuntimeExpr::ImportedDeclarationRef { .. }
            | RuntimeExpr::Effect { .. }
            | RuntimeExpr::Trap(_) => {
                work.extend(children.iter().map(|&child| (child, depth, Use::Other)));
            }
        }
    }
    Ok((classify_formals(symbol, uses)?, self_calls))
}

fn deeper(depth: usize, binders: usize) -> Result<usize, CraneliftBackendError> {
    depth
        .checked_add(binders)
        .ok_or_else(|| planner_capacity_error("closure argument binder depth exhausted"))
}

fn formal_position(arity: usize, depth: usize, index: u32) -> Option<usize> {
    let from_inner = (index as usize).checked_sub(depth)?;
    arity.checked_sub(1)?.checked_sub(from_inner)
}

fn classify_formals(
    symbol: &str,
    uses: Vec<FormalUses>,
) -> Result<Vec<u32>, CraneliftBackendError> {
    let mut admitted = Vec::new();
    for (p, uses) in uses.into_iter().enumerate() {
        if !uses.callee {
            continue;
        }
        // Classification depends on the entire use population, not the
        // traversal order. In particular a replacement can also capture p.
        if uses.changed_self_argument {
            return Err(unsupported(
                LoweringCause::Fragment,
                "ClosureArgument",
                format!("parameter {p} of {symbol} is not passed unchanged at a recursive call"),
            ));
        }
        if uses.captured {
            return Err(unsupported(
                LoweringCause::Fragment,
                "ClosureArgument",
                "a closure capturing a static closure argument is not admitted",
            ));
        }
        if !uses.other {
            admitted.push(u32::try_from(p).map_err(|_| {
                planner_capacity_error("closure argument parameter position exhausted")
            })?);
        }
    }
    Ok(admitted)
}

/// Resolve an unchanged formal or a concrete lexical site from the source
/// occurrence tree, not from a symbol lookup or a lowered value.
pub(super) fn plan_closure_arguments(
    plan: &StaticTransitionPlan<'_>,
) -> Result<ClosureArgumentPlan, CraneliftBackendError> {
    let mut result = ClosureArgumentPlan::default();
    let mut callable = BTreeMap::new();
    for descriptor in &plan.abi.descriptors {
        if let AbiUnitDefinition::CallableDeclaration {
            declaration_origin, ..
        } = descriptor.definition
        {
            callable.insert(declaration_origin, descriptor.function);
        }
    }
    let mut static_targets = BTreeMap::new();
    // Complete classification before resolving any concrete call: R1/R3
    // cannot be shadowed by an earlier R2 from a different caller.
    for (symbol, &declaration_origin) in &plan.declaration_occurrences {
        let Some(&owner) = callable.get(&declaration_origin) else {
            continue;
        };
        let (parameters, self_calls) = classify_declaration(plan, declaration_origin, symbol)?;
        if !parameters.is_empty() {
            static_targets.insert(
                symbol.as_str(),
                (declaration_origin, owner, parameters, self_calls),
            );
        }
    }
    if static_targets.is_empty() {
        return Ok(result);
    }

    let mut parents = vec![None; plan.source_occurrences.len()];
    for occurrence in plan.source_occurrences.iter().flatten() {
        let parent = occurrence.static_origin;
        for (position, &child) in plan.semantic.child_origins(parent)?.iter().enumerate() {
            let seat = parents
                .get_mut(child.0 as usize)
                .ok_or_else(|| planner_error("closure argument child has no source seat"))?;
            if seat.replace((parent, position)).is_some() {
                return Err(planner_error(
                    "closure argument child has two source parents",
                ));
            }
        }
    }
    let mut interner = BTreeMap::new();
    'references: for occurrence in plan.source_occurrences.iter().flatten() {
        let RuntimeExpr::DeclarationRef { symbol } = occurrence.expr else {
            continue;
        };
        let Some((declaration_origin, owner, parameters, self_calls)) =
            static_targets.get(symbol.as_str())
        else {
            continue;
        };
        let reference = occurrence.static_origin;
        let target = if self_calls.contains(&reference) {
            ClosureArgumentTarget::SelfForward
        } else {
            // Remember R2 rather than returning it: R4 must observe the
            // per-owner plans before it can take precedence over it.
            let mut unresolved = |position| {
                result.unresolved.get_or_insert((*declaration_origin, position));
            };
            let call = match parents[reference.0 as usize] {
                Some((parent, 0))
                    if matches!(
                        plan.planned_occurrence_expr(parent)?,
                        RuntimeExpr::Call { .. }
                    ) =>
                {
                    parent
                }
                _ => {
                    unresolved(parameters[0]);
                    continue;
                }
            };
            let operands = plan.semantic.child_origins(call)?;
            let mut arguments = Vec::with_capacity(parameters.len());
            for &position in parameters {
                let Some(&operand) = operands.get(1 + position as usize) else {
                    unresolved(position);
                    continue 'references;
                };
                let Some(closure_origin) = resolve_lexical_argument(plan, &parents, operand)?
                else {
                    unresolved(position);
                    continue 'references;
                };
                arguments.push((position, StaticClosureKey { closure_origin }));
            }
            let key = ClosureArgumentSpecializationKey {
                declaration_origin: *declaration_origin,
                arguments,
            };
            let id = if let Some(&id) = interner.get(&key) {
                id
            } else {
                let id = ClosureArgumentSpecializationId(
                    u32::try_from(result.specializations.len()).map_err(|_| {
                        planner_capacity_error("closure argument specialization identity exhausted")
                    })?,
                );
                let arguments = key
                    .arguments
                    .iter()
                    .map(|&(position, StaticClosureKey { closure_origin })| {
                        let RuntimeExpr::LexicalClosure {
                            params, captures, ..
                        } = plan.planned_occurrence_expr(closure_origin)?
                        else {
                            return Err(planner_error(
                                "closure argument key does not name a lexical closure",
                            ));
                        };
                        Ok(StaticClosureArgument {
                            position,
                            closure_origin,
                            body_origin: plan.semantic.child_origin(closure_origin, 0)?,
                            arity: u32::try_from(params.len()).map_err(|_| {
                                planner_capacity_error("closure argument arity exceeded")
                            })?,
                            captures: u32::try_from(captures.len()).map_err(|_| {
                                planner_capacity_error("closure argument captures exceeded")
                            })?,
                        })
                    })
                    .collect::<Result<Vec<_>, CraneliftBackendError>>()?;
                result.static_declarations.insert(*owner);
                result
                    .specializations
                    .push(PlannedClosureArgumentSpecialization {
                        id,
                        original_owner: *owner,
                        declaration_origin: *declaration_origin,
                        arguments,
                    });
                interner.insert(key, id);
                id
            };
            ClosureArgumentTarget::Interned(id)
        };
        result.targets.insert(reference, target);
    }
    // No concrete key means there is no emitting self-edge. Keep the raw
    // source graph intact for planning until the deferred refusal is issued.
    result.targets.retain(|reference, target| {
        !matches!(target, ClosureArgumentTarget::SelfForward)
            || static_targets.values().any(|(_, owner, _, self_calls)| {
                result.static_declarations.contains(owner) && self_calls.contains(reference)
            })
    });
    Ok(result)
}

fn resolve_lexical_argument(
    plan: &StaticTransitionPlan<'_>,
    parents: &[Option<(StaticOriginId, usize)>],
    operand: StaticOriginId,
) -> Result<Option<StaticOriginId>, CraneliftBackendError> {
    let mut index = match plan.planned_occurrence_expr(operand)? {
        RuntimeExpr::LexicalClosure { .. } => return Ok(Some(operand)),
        RuntimeExpr::Var(index) => *index as usize,
        _ => return Ok(None),
    };
    let mut origin = operand;
    while let Some((parent, position)) = parents[origin.0 as usize] {
        match plan.planned_occurrence_expr(parent)? {
            RuntimeExpr::Let { .. } if position == 1 => {
                if index == 0 {
                    let value = plan.semantic.child_origin(parent, 0)?;
                    return Ok(matches!(
                        plan.planned_occurrence_expr(value)?,
                        RuntimeExpr::LexicalClosure { .. }
                    )
                    .then_some(value));
                }
                index -= 1;
            }
            RuntimeExpr::Match { cases, .. } if position > 0 => {
                let Some(outer) = index.checked_sub(cases[position - 1].binders) else {
                    return Ok(None);
                };
                index = outer;
            }
            RuntimeExpr::ComputationalMatch { cases, .. } if position > 0 => {
                let case = &cases[position - 1];
                let binders = deeper(case.argument_binders, case.recursive_positions.len())?;
                let Some(outer) = index.checked_sub(binders) else {
                    return Ok(None);
                };
                index = outer;
            }
            RuntimeExpr::Closure { .. } | RuntimeExpr::LexicalClosure { .. } if position == 0 => {
                return Ok(None);
            }
            _ => {}
        }
        origin = parent;
    }
    Ok(None)
}

impl StaticTransitionPlan<'_> {
    /// The installed per-owner records are the boundary, not a list of IR
    /// shapes. The raw occurrence table itself remains source provenance.
    pub(in crate::cranelift_backend) fn validate_closure_argument_owners(
        &self,
    ) -> Result<(), CraneliftBackendError> {
        let excluded = &self.closure_arguments.static_declarations;
        if excluded.is_empty() {
            return Ok(());
        }
        let raw = |owner: ContinuationEmissionOwner| match owner {
            ContinuationEmissionOwner::Predeclared(id) => Some(id),
            ContinuationEmissionOwner::Specialization(_) | ContinuationEmissionOwner::Fusion(_) => None,
        };
        let continuations = self.continuation_specializations.iter().flat_map(|record| {
            [Some(record.key.producer_owner), Some(record.key.consumer_owner), raw(record.key.emission_owner)]
        }).chain(self.continuation_specialization_calls.iter().flat_map(|record| {
            [Some(record.token.producer_owner), raw(record.token.emission_owner)]
        })).chain(self.continuation_contexts.iter().map(|record| Some(record.raw_owner)));
        let fusion = self.static_continuation_fusions.installed_keys().iter()
            .flat_map(|record| [Some(record.producer_owner), Some(record.consumer_owner)]);
        let effects = self.host_effect_seats.iter()
            .flat_map(|record| [Some(record.producer_owner), Some(record.consumer_owner)]);
        let responses = self.static_response_continuations.iter().chain(self.bracket_rows.values())
            .flat_map(|record| [raw(record.base_owner()), Some(record.effect_source_owner()), Some(record.operation_source_owner())])
            .chain(self.handler_resumptions.iter().map(|record| raw(record.emission_owner)))
            .chain(self.relay_drive_pairs.keys().map(|(_, owner)| raw(*owner)))
            .chain(self.relay_routes.keys().map(|(_, owner, _)| raw(*owner)));
        let aggregates = self.aggregate_ownership.iter().flat_map(|record| {
            let emitter = match record.producer {
                super::aggregates::AggregateOccurrenceProducer::Source(_) => None,
                super::aggregates::AggregateOccurrenceProducer::SynthesizedUse { owner, .. } => raw(owner),
            };
            [record.owner, emitter]
        })
            .chain(self.recursive_residual_dispositions.iter().map(|record| raw(record.owner)))
            .chain(self.recursive_carrier_boxed_stores.iter().map(|record| raw(record.owner)))
            .chain(self.producer_alternative_sets.iter().map(|record| raw(record.emission_owner)))
            .chain(self.checked_ih_environment_transports.iter().flat_map(|record| {
                [raw(record.source_owner()), raw(record.destination_owner())]
            }))
            .chain(self.per_emitter_materializations.iter().map(|record| raw(record.owner)))
            .chain(self.unclassified_materializations.iter().map(|record| raw(record.owner)));
        let pending = self.selected_pending_calls.values().flat_map(|record| match record {
            super::selected_pending_calls::PendingCallAdmission::ValidatedResponseOwner(witness) =>
                Some(witness.closure_argument_owner_records()),
            super::selected_pending_calls::PendingCallAdmission::Refused(_)
            | super::selected_pending_calls::PendingCallAdmission::NotApplicable => None,
        }).flatten().map(raw);
        if let Some(owner) = continuations.chain(fusion).chain(effects).chain(responses)
            .chain(aggregates).chain(pending).flatten().find(|owner| excluded.contains(owner))
        {
            let origin = self.closure_arguments.specializations.iter()
                .find(|record| record.original_owner == owner)
                .ok_or_else(|| planner_error("excluded closure argument owner has no specialization"))?
                .declaration_origin;
            let symbol = self.closure_argument_diagnostic_symbol(origin)?;
            return Err(unsupported(LoweringCause::Fragment, "ClosureArgument", format!(
                "an occurrence in {symbol} has a plan owned per declaration, which a closure-argument specialization does not own"
            )));
        }
        Ok(())
    }

    pub(super) fn validate_closure_argument_resolution(&self) -> Result<(), CraneliftBackendError> {
        if let Some((origin, p)) = self.closure_arguments.unresolved {
            let symbol = self.closure_argument_diagnostic_symbol(origin)?;
            return Err(unsupported(LoweringCause::Fragment, "ClosureArgument", format!(
                "the argument at parameter {p} of {symbol} is not a static lexical closure"
            )));
        }
        Ok(())
    }

    fn closure_argument_diagnostic_symbol(&self, origin: StaticOriginId) -> Result<&str, CraneliftBackendError> {
        self.declaration_occurrences.iter().find_map(|(symbol, candidate)| {
            (*candidate == origin).then_some(symbol.as_str())
        }).ok_or_else(|| planner_error("closure argument declaration has no diagnostic symbol"))
    }

    /// Outgoing raw-worker edges of this particular declaration emission.
    /// Match the defining lexical occurrence as well as the body; the generic
    /// callable and any generated continuation are not worker destinations.
    pub(in crate::cranelift_backend) fn closure_argument_worker_edges(
        &self,
        caller: PredeclaredFunctionId,
        id: ClosureArgumentSpecializationId,
    ) -> Result<Vec<(StaticOriginId, PredeclaredFunctionId)>, CraneliftBackendError> {
        let units = self.executable_units()?;
        if !units.iter().any(|unit| {
            unit.function() == caller && unit.definition() ==
                (AbiUnitDefinition::ClosureArgumentSpecialization { specialization: id })
        }) {
            return Err(planner_error("closure argument worker edge has no specialized caller"));
        }
        self.closure_argument_specialization(id)?.arguments.iter().map(|argument| {
            let mut workers = units.iter().filter(|unit| {
                unit.body_occurrence() == argument.body_origin
                    && matches!(unit.definition(), AbiUnitDefinition::ClosureBody {
                        defining_origin, provenance: AbiCaptureProvenance::Lexical,
                    } if defining_origin == argument.closure_origin)
            });
            let target = workers.next().ok_or_else(|| {
                planner_error("static closure argument has no executable lexical worker")
            })?;
            if workers.next().is_some() {
                return Err(planner_error("static closure argument has multiple lexical workers"));
            }
            Ok((argument.body_origin, target.function()))
        }).collect()
    }

    pub(in crate::cranelift_backend) fn closure_argument_specialization(
        &self,
        id: ClosureArgumentSpecializationId,
    ) -> Result<&PlannedClosureArgumentSpecialization, CraneliftBackendError> {
        self.closure_arguments
            .specializations
            .get(id.0 as usize)
            .filter(|record| record.id == id)
            .ok_or_else(|| planner_error("unknown closure argument specialization"))
    }
}
