//! Relay-source pairs are an optimization; every returned relay still forwards.
use super::*;

#[derive(Clone, Debug)]
struct Source {
    vis: StaticOriginId,
    tail_edges: bool,
    redex_body: Option<StaticOriginId>,
}

// A source result must reach the scrutinized CM through *only* tail edges.
// The CM scrutinee itself is deliberately not a tail edge: its single Vis arm
// is separately checked by response_forwards_vis in source_for_relay.
fn tail_to(
    plan: &StaticTransitionPlan<'_>,
    parents: &ResponseParents,
    mut from: StaticOriginId,
    to: StaticOriginId,
) -> Result<bool, String> {
    let mut seen = BTreeSet::new();
    while from != to {
        if !seen.insert(from) {
            return Err(format!("parent cycle at {from:?}"));
        }
        let (parent, position) = *parents.get(&from)
            .ok_or_else(|| format!("no parent for {from:?} before {to:?}"))?;
        let expr = plan.planned_occurrence_expr(parent).map_err(|e| e.to_string())?;
        if response_tail_edge(expr, position).is_none() {
            return Ok(false);
        }
        from = parent;
    }
    Ok(true)
}

// Trace the operation binder of R back through its enclosing Vis-case CM,
// enumerate ALL result terminals of the scrutinee in its function owner, then
// recurse through Var-Vis feeders. An open terminal or missing parent is a
// false closure, never silently an empty source set.
fn source_for_relay(
    plan: &StaticTransitionPlan<'_>,
    parents: &ResponseParents,
    relay: StaticOriginId,
    root: StaticOriginId,
    seen: &mut BTreeSet<StaticOriginId>,
    omissions: &mut BTreeSet<StaticOriginId>,
) -> Result<Vec<Source>, String> {
    if !seen.insert(relay) {
        // Least fixpoint: another branch already contributed this relay.
        return Ok(Vec::new());
    }
    if seen.len() > plan.source_occurrences.len() {
        return Err("relay traversal exceeded occurrence population".to_owned());
    }
    let operation_origin = plan.child_static_origin(relay, 0).map_err(|e| e.to_string())?;
    let RuntimeExpr::Var(index) = plan.source_occurrence(operation_origin).map_err(|e| e.to_string())?
    else {
        return Err(format!("relay {relay:?} operation is not a Var"));
    };
    let mut cursor = relay;
    let mut crossed_binders = 0usize;
    let mut visited = BTreeSet::new();
    let (_match_origin, scrutinee) = loop {
        if cursor == root || !visited.insert(cursor) {
            return Err(format!("relay {relay:?} has no enclosing Vis-case CM before {root:?}"));
        }
        let (parent, position) = *parents.get(&cursor)
            .ok_or_else(|| format!("relay {relay:?} missing parent at {cursor:?}"))?;
        let expr = plan.planned_occurrence_expr(parent).map_err(|e| e.to_string())?;
        if let RuntimeExpr::ComputationalMatch { cases, .. } = expr {
            if position > 0 {
                let case = cases.get(position - 1)
                    .ok_or_else(|| format!("CM {parent:?} missing case {position}"))?;
                if case.constructor == plan.process_symbols.itree_vis {
                    let binder = response_vis_operation_binder(case)
                        .ok_or_else(|| format!("CM {parent:?} has no checked Vis operation binder"))?;
                    if usize::try_from(*index).ok().and_then(|i| i.checked_add(crossed_binders))
                        != usize::try_from(binder).ok()
                    {
                        return Err(format!("relay {relay:?} Var({index}) does not name CM {parent:?} op binder {binder} across {crossed_binders} binders"));
                    }
                    let body = plan.child_static_origin(parent, position).map_err(|e| e.to_string())?;
                    if !response_forwards_vis(plan, body, binder).map_err(|e| e.to_string())? {
                        return Err(format!("CM {parent:?} Vis arm is not pure operation forwarding"));
                    }
                    break (parent, plan.child_static_origin(parent, 0).map_err(|e| e.to_string())?);
                }
            }
        }
        let count = response_tail_edge(expr, position)
            .ok_or_else(|| format!("non-tail edge {parent:?}[{position}] between relay {relay:?} and CM"))?;
        crossed_binders = crossed_binders.checked_add(count)
            .ok_or_else(|| "operation binder depth overflow".to_owned())?;
        cursor = parent;
    };
    let sources = source_results_in_scope(plan, parents, relay, scrutinee, None,
        true, seen, &mut BTreeSet::new(), omissions)?;
    // Every result position of the scrutinee was classified (an unclassified
    // terminal, unknown Call, open operation or omitted position is an error
    // above), so an empty set means the scrutinee never yields a Vis: this
    // relay's arm is unreachable and contributes no source.
    Ok(sources)
}

// Only a direct curried application of one-parameter lexical closures is a
// known redex. An arbitrary/generated Call has no source-result provenance.
fn curried_redex_body(
    plan: &StaticTransitionPlan<'_>,
    call: StaticOriginId,
) -> Result<Option<StaticOriginId>, String> {
    let mut depth = 0usize;
    let mut head = call;
    while let RuntimeExpr::Call { .. } = plan.source_occurrence(head).map_err(|e| e.to_string())? {
        depth += 1;
        head = plan.child_static_origin(head, 0).map_err(|e| e.to_string())?;
    }
    if !matches!(plan.source_occurrence(head).map_err(|e| e.to_string())?, RuntimeExpr::LexicalClosure { .. }) {
        return Ok(None);
    }
    let mut body = head;
    for _ in 0..depth {
        match plan.source_occurrence(body).map_err(|e| e.to_string())? {
            RuntimeExpr::LexicalClosure { params, .. } if params.len() == 1 => {
                body = plan.child_static_origin(body, 0).map_err(|e| e.to_string())?;
            }
            _ => return Err(format!("curried closure call {call:?} arity disagrees at {body:?}")),
        }
    }
    Ok(Some(body))
}

fn source_results_in_scope(
    plan: &StaticTransitionPlan<'_>,
    parents: &ResponseParents,
    relay: StaticOriginId,
    scope: StaticOriginId,
    redex_body: Option<StaticOriginId>,
    inherited_tail: bool,
    seen_relays: &mut BTreeSet<StaticOriginId>,
    seen_calls: &mut BTreeSet<StaticOriginId>,
    omissions: &mut BTreeSet<StaticOriginId>,
) -> Result<Vec<Source>, String> {
    let (terminal_origins, omitted) = plan.source_result_origins_with_omissions(scope)
        .map_err(|e| e.to_string())?;
    omissions.extend(&omitted);
    if let Some(position) = omitted.first() {
        return Err(format!("source scope {scope:?} result position {position:?} leaves its function owner"));
    }
    let mut sources = Vec::new();
    for origin in terminal_origins {
        let expr = plan.source_occurrence(origin).map_err(|e| e.to_string())?;
        match expr {
            RuntimeExpr::Call { .. } => {
                if !seen_calls.insert(origin) {
                    return Err(format!("curried source Call repeats at {origin:?}"));
                }
                let body = curried_redex_body(plan, origin)?
                    .ok_or_else(|| format!("generated or unknown Call terminal {origin:?}"))?;
                let _call_side_tail = inherited_tail && tail_to(plan, parents, origin, scope)?;
                // The redex is a bounded source scope, not a generated call
                // edge. But crossing its Call is not itself a response_tail_edge;
                // condition (c) is false for a source found inside that body.
                sources.extend(source_results_in_scope(plan, parents, relay, body,
                    Some(body), false, seen_relays, seen_calls, omissions)?);
            }
            RuntimeExpr::Construct { constructor, args }
                if constructor == &plan.process_symbols.itree_vis && args.len() == 2 =>
            {
                let path_tail = inherited_tail && tail_to(plan, parents, origin, scope)?;
                let operation = plan.child_static_origin(origin, 0).map_err(|e| e.to_string())?;
                let operation = plan.source_occurrence(operation).map_err(|e| e.to_string())?;
                match peel_checked_bracket_operation(operation) {
                    RuntimeExpr::Construct { .. } => sources.push(Source {
                        vis: origin, tail_edges: path_tail, redex_body,
                    }),
                    RuntimeExpr::Var(_) => {
                        let upstream = source_for_relay(plan, parents, origin, scope, seen_relays, omissions)?;
                        for mut source in upstream {
                            source.tail_edges &= path_tail;
                            sources.push(source);
                        }
                    }
                    other => return Err(format!("source {origin:?} operation open: {:?}",
                        std::mem::discriminant(other))),
                }
            }
            RuntimeExpr::Construct { constructor, .. }
                if constructor == &plan.process_symbols.itree_ret => {}
            RuntimeExpr::Trap(_) => {}
            RuntimeExpr::Effect { .. } | RuntimeExpr::Var(_)
            | RuntimeExpr::Value(_) | RuntimeExpr::PrimitiveCall { .. }
            | RuntimeExpr::Record { .. } | RuntimeExpr::Project { .. }
            | RuntimeExpr::Closure { .. } | RuntimeExpr::LexicalClosure { .. }
            | RuntimeExpr::DeclarationRef { .. } | RuntimeExpr::ImportedDeclarationRef { .. }
            | RuntimeExpr::Construct { .. } => {
                return Err(format!("unclassified source terminal {origin:?}: {:?}",
                    std::mem::discriminant(expr)));
            }
            // The result inventory also includes the wrappers it visited.
            RuntimeExpr::CheckedBracketFinalizer { .. }
            | RuntimeExpr::CheckedJoinSite { .. }
            | RuntimeExpr::CheckedSubcontinuationFrame { .. }
            | RuntimeExpr::CheckedRecursiveInvocation { .. }
            | RuntimeExpr::CheckedComputationalIHSlots { .. }
            | RuntimeExpr::CheckedComputationalIHInvocation { .. }
            | RuntimeExpr::Let { .. } | RuntimeExpr::If { .. }
            | RuntimeExpr::Match { .. } | RuntimeExpr::ComputationalMatch { .. } => {}
        }
    }
    Ok(sources)
}

fn source_shape(plan: &StaticTransitionPlan<'_>, vis: StaticOriginId) -> Result<bool, String> {
    let expr = plan.source_occurrence(vis).map_err(|e| e.to_string())?;
    let RuntimeExpr::Construct { constructor, args } = expr else { return Ok(false) };
    if constructor != &plan.process_symbols.itree_vis || args.len() != 2 {
        return Ok(false);
    }
    let RuntimeExpr::Construct { args: outer, .. } = &args[0] else { return Ok(false) };
    let [operation] = outer.as_slice() else { return Ok(false); };
    if !matches!(peel_checked_bracket_operation(operation), RuntimeExpr::Construct { .. }) {
        return Ok(false);
    }
    Ok(matches!(&args[1], RuntimeExpr::LexicalClosure { params, .. } if params.len() == 1))
}

/// Relay admission (a): exactly one candidate row in the owner's scope, with a
/// complete native seat plan. A failed admission does not mint a pair, and
/// inside a specialization a source with rows but not that one is refused.
fn source_seat_row<'r>(
    plan: &StaticTransitionPlan<'_>,
    candidates: &'r [StaticResponseContinuation],
    source: StaticOriginId,
    owner: ContinuationEmissionOwner,
) -> Result<Option<&'r StaticResponseContinuation>, CraneliftBackendError> {
    let mut rows = Vec::new();
    let mut any = false;
    for row in candidates.iter().filter(|row| row.vis_origin() == source) {
        any = true;
        if plan.shares_emission_scope(row.base_owner(), owner)? {
            rows.push(row);
        }
    }
    let [row] = rows.as_slice() else {
        if any {
            plan.refuse_closure_argument_rooted(
                owner, super::super::closure_arguments::ClosureArgumentOwnerFamily::RelayRoutes)?;
        }
        return Ok(None);
    };
    Ok(plan.has_complete_host_effect_seat_plan(row).then_some(*row))
}

// One source has one consumer. Exclude the union of the owners under which
// the bounded and admitted Deferred lowering arms can drive this source.
fn deferred_drive_settles(
    plan: &StaticTransitionPlan<'_>,
    vis: StaticOriginId,
    owner: ContinuationEmissionOwner,
) -> Result<bool, CraneliftBackendError> {
    let Some(row) = plan.deferred_response_at_vis(vis, owner)? else {
        return Ok(false);
    };
    Ok(
        plan.bounded_deferred_response_handler_owner(&row)? == Some(owner)
            || plan.admitted_deferred_handler_owner(&row)? == Some(owner),
    )
}

/// Build the admission key from the same closed relay-source traversal used
/// by classification. A failed/open traversal installs no speculative pair;
/// the refusal below reports the reason rather than inventing a route.
pub(super) fn build_drive_pairs(
    plan: &StaticTransitionPlan<'_>,
    candidate_rows: &CandidateRows,
) -> Result<BTreeMap<(StaticOriginId, ContinuationEmissionOwner), RelayDrivePair>, CraneliftBackendError> {
    let mut pairs = BTreeMap::new();
    let view = CallView::of(plan);
    let protocols = plan.static_response_continuations.iter()
        .filter_map(|owner| view.returned_vis_protocol(owner, candidate_rows).ok()
            .filter(|protocol| protocol.excluded_by_relay)
            .map(|protocol| (owner, protocol)))
        .collect::<Vec<_>>();
    if protocols.is_empty() { return Ok(pairs); }
    let Ok(parents) = response_parents(plan) else { return Ok(pairs); };
    let Ok(candidates) = plan.candidate_rows(candidate_rows) else { return Ok(pairs); };
    let Ok(contexts) = plan.continuation_contexts() else { return Ok(pairs); };
    for (owner, protocol) in protocols {
        for context in &protocol.contexts {
            let Some(root) = contexts.iter().find(|row| row.id() == context.context)
                .map(|row| row.worker_body_origin()) else { continue; };
            for member in &context.members {
                if !member.relay { continue; }
                let Ok(sources) = source_for_relay(plan, &parents, member.origin, root,
                    &mut BTreeSet::new(), &mut BTreeSet::new()) else { continue; };
                for source in sources {
                    if !source.tail_edges || !source_shape(plan, source.vis).unwrap_or(false) {
                        continue;
                    }
                    let owner_key = owner.base_owner();
                    let Some(row) = source_seat_row(plan, candidates, source.vis, owner_key)? else {
                        continue;
                    };
                    if deferred_drive_settles(plan, source.vis, owner_key)? {
                        continue;
                    }
                    let pair = RelayDrivePair {
                        source: source.vis,
                        owner: owner_key,
                        minting_row: owner.id(),
                        operation_root_origin: plan.child_static_origin(source.vis, 0)?,
                        effect_origin: row.effect_origin(),
                        operation: row.operation(),
                    };
                    if let Some(previous) = pairs.insert((source.vis, owner_key), pair) {
                        if previous.minting_row != pair.minting_row {
                            return Err(planner_error("relay pair minted by two owners"));
                        }
                        if previous != pair {
                            return Err(planner_error("a relay source/owner pair has conflicting effect seats"));
                        }
                    }
                }
            }
        }
    }
    Ok(pairs)
}
