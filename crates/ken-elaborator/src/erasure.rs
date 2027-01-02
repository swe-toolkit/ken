//! Erasure boundary from `CheckedCorePackage v0` to Ken runtime IR.
//!
//! This module consumes only the checked-core package artifact. Source identity
//! may remain in the package envelope for diagnostics and provenance, but it is
//! never an input to runtime meaning here.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use ken_runtime::*;
use num_bigint::BigInt;

use crate::checked_core::{
    self, consume_checked_core_package_for_target, validate_checked_core_package,
    CheckedCoreBodyTerm, CheckedCoreBodyViewError, CheckedCoreBodyViewSelection,
    CheckedCoreLevelView, CheckedCorePackage, CheckedCorePackageError, ClassInstanceKind,
    ClassInstanceMetadata, DataMetadata, EffectBoundary, EffectsForeignMetadata,
    LowerabilityStatus, PartialityMetadata, PrimitiveMetadata, RecordSigmaMetadata,
    RecursionMetadata, StableSymbol,
};
use crate::compiler_driver::NormalizedBracketRegion;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ErasureError {
    InvalidPackage(CheckedCorePackageError),
    ProofErasureBoundaryWitness(ProofErasureBoundaryWitnessError),
    ExpressionLowering {
        symbol: StableSymbol,
        lane: &'static str,
        reason: String,
    },
    UnsupportedErasure {
        symbol: StableSymbol,
        reason: String,
    },
    MissingRuntimeMetadata {
        symbol: StableSymbol,
        section: &'static str,
    },
    /// `RT-DYNAMIC-ARM-SCALAR-MERGE` `D1b-role-b` — the checked role record is
    /// present but malformed, or a role disagrees with the package's own
    /// symbols / data metadata. ⛔ Absence of the record is NOT this error.
    InvalidRuntimeRoleAuthority {
        role: &'static str,
        reason: String,
    },
}

impl fmt::Display for ErasureError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ErasureError::InvalidPackage(err) => err.fmt(f),
            ErasureError::ProofErasureBoundaryWitness(err) => err.fmt(f),
            ErasureError::ExpressionLowering {
                symbol,
                lane,
                reason,
            } => write!(
                f,
                "unsupported checked-core expression lowering for {symbol} [{lane}]: {reason}"
            ),
            ErasureError::UnsupportedErasure { symbol, reason } => {
                write!(f, "unsupported erasure for {symbol}: {reason}")
            }
            ErasureError::MissingRuntimeMetadata { symbol, section } => {
                write!(f, "{symbol} is missing runtime metadata section {section}")
            }
            ErasureError::InvalidRuntimeRoleAuthority { role, reason } => write!(
                f,
                "checked runtime role authority is invalid for {role}: {reason}"
            ),
        }
    }
}

impl std::error::Error for ErasureError {}

impl From<CheckedCorePackageError> for ErasureError {
    fn from(value: CheckedCorePackageError) -> Self {
        ErasureError::InvalidPackage(value)
    }
}

impl From<ProofErasureBoundaryWitnessError> for ErasureError {
    fn from(value: ProofErasureBoundaryWitnessError) -> Self {
        ErasureError::ProofErasureBoundaryWitness(value)
    }
}

pub fn erase_checked_core_package_for_target<'a>(
    package: &CheckedCorePackage,
    target_closure: impl IntoIterator<Item = &'a StableSymbol>,
) -> Result<RuntimeProgram, ErasureError> {
    let targets: Vec<StableSymbol> = target_closure.into_iter().cloned().collect();
    erase_checked_package_with_host_root(package, targets, None, None, None)
}

fn erase_checked_package_with_host_root(
    package: &CheckedCorePackage,
    mut targets: Vec<StableSymbol>,
    planned_root: Option<&StableSymbol>,
    host_root: Option<(&StableSymbol, &CheckedHostSpineV1)>,
    mut native_plans: Option<&mut NativeLoweringPlanCollector>,
) -> Result<RuntimeProgram, ErasureError> {
    #[cfg(test)]
    let checks = checked_core::TraversalChecks::start("erasure");
    // Erasure only reads the package, so this one check covers every body that
    // the lowering below reads from it.
    let validated = checked_core::validated_checked_core_package(package)?;
    // `D1b-role-c1` — integrity before the role record is trusted as authority.
    validate_semantic_integrity(package)?;
    let requested_targets = targets.clone();
    let mut prelowered = BTreeMap::new();
    if let Some((root, spine)) = host_root {
        if let Some(plans) = native_plans.as_deref_mut() {
            plans.host_answer_family = Some(spine.host_io.clone());
            plans.host_thunk_spine = Some(host_thunk_convention(validated, &requested_targets, root, spine)?);
        }
        // Classify using the same lowering without an authority, then discard
        // the trial's plans before lowering any caller for real.
        let mut trial = native_plans.as_deref().cloned();
        let (_, trial_executable, performing) =
            lower_host_closure(validated, &requested_targets, root, spine, trial.as_mut())?;
        if let Some(plans) = native_plans.as_deref_mut() {
            plans.performed_members = Some(PerformedMemberAuthority {
                members: performing.clone(),
                ret: spine.ret.clone(),
            });
        }
        let (lowered, executable, lowered_performing) = lower_host_closure(
            validated,
            &requested_targets,
            root,
            spine,
            native_plans.as_deref_mut(),
        )?;
        if executable != trial_executable || lowered_performing != performing {
            return Err(expression_lowering_error(
                root,
                "performed_member_classification_drift",
                "direct-style lowering changed which admitted recursive members are \
                 reached or perform",
            ));
        }
        let ret = spine.ret.to_string();
        let performing = performing
            .iter()
            .map(ToString::to_string)
            .collect::<BTreeSet<_>>();
        prelowered = lowered;
        for (owner, kind) in prelowered.iter_mut() {
            if let RuntimeDeclarationKind::Transparent { body } = kind {
                refuse_performed_call_scrutinees(owner, body, &performing, &ret)?;
            }
        }
        if let Some(plans) = native_plans.as_deref_mut() {
            for (lifted, declaration) in plans.lifted_thunks.iter_mut() {
                if let RuntimeDeclarationKind::Transparent { body } = &mut declaration.kind {
                    refuse_performed_call_scrutinees(lifted, body, &performing, &ret)?;
                }
            }
        }
        targets = executable.into_iter().collect();
    } else if let Some(root) = planned_root {
        let plans = native_plans.as_deref_mut().ok_or_else(|| {
            expression_lowering_error(
                root,
                "checked_native_plan_missing",
                "a planned ordinary target has no compiler-owned plan collector",
            )
        })?;
        let root_declaration = lower_symbol_with_plans(validated, &targets, root, plans)?;
        let mut executable = BTreeSet::from([root.clone()]);
        let mut queue = runtime_declaration_refs_in_kind(&root_declaration.kind)
            .into_iter()
            .filter_map(|reference| {
                targets
                    .iter()
                    .find(|symbol| symbol.to_string() == reference)
                    .cloned()
            })
            .collect::<Vec<_>>();
        prelowered.insert(root.clone(), root_declaration.kind);
        while let Some(symbol) = queue.pop() {
            if !executable.insert(symbol.clone()) {
                continue;
            }
            let declaration = lower_symbol_with_plans(validated, &targets, &symbol, plans)?;
            queue.extend(
                runtime_declaration_refs_in_kind(&declaration.kind)
                    .into_iter()
                    .filter_map(|reference| {
                        targets
                            .iter()
                            .find(|candidate| candidate.to_string() == reference)
                            .cloned()
                    }),
            );
            prelowered.insert(symbol, declaration.kind);
        }
        targets = executable.into_iter().collect();
    }
    #[cfg(test)]
    drop(checks);
    consume_checked_core_package_for_target(package, targets.iter())?;
    reject_reachable_unsupported(package, &targets)?;

    let semantic = &package.artifact.semantic;
    let mut metadata = RuntimeMetadata {
        obligations: symbol_bytes_map(&semantic.obligations),
        obligation_metadata: obligation_metadata_map(&semantic.obligation_metadata),
        assumptions: symbol_bytes_map(&semantic.assumptions),
        assumption_trust_metadata: assumption_trust_metadata_map(
            &semantic.assumption_trust_metadata,
        ),
        trusted_base_delta: symbol_bytes_map(&semantic.trusted_base_delta),
        dependency_semantic_hashes: semantic
            .dependency_semantic_hashes
            .iter()
            .map(|(symbol, hash)| (symbol.to_string(), hash.clone()))
            .collect(),
        lowerability: lowerability_map(&semantic.lowerability),
        unsupported: symbol_bytes_map(&semantic.unsupported),
        runtime_declaration_targets: targets.iter().map(ToString::to_string).collect(),
        checked_core: checked_core_metadata_with_roles(semantic)?,
        runtime_checks: runtime_checks_for_targets(package, &targets),
        capabilities: capabilities_for_targets(package, &targets),
        effects: effects_for_targets(package, &targets),
        // The driver knows the libraries and the saved names.
        library_functions: BTreeMap::new(),
        constructor_digests: None,
    };

    let mut declarations = Vec::new();
    for target in &targets {
        if let Some(kind) = prelowered.remove(target) {
            declarations.push(RuntimeDeclaration {
                symbol: target.to_string(),
                kind,
                metadata: metadata_for_symbol(package, target),
            });
        } else if let Some(plans) = native_plans.as_deref_mut() {
            declarations.push(lower_symbol_with_plans(validated, &targets, target, plans)?);
        } else {
            declarations.push(lower_symbol(validated, &targets, target)?);
        }
    }
    if let Some(plans) = native_plans.as_deref_mut() {
        for (lifted, declaration) in std::mem::take(&mut plans.lifted_thunks) {
            admit_lifted_thunk_declaration(
                &mut declarations,
                &mut metadata.lowerability,
                &lifted,
                declaration,
            )?;
        }
    }

    Ok(RuntimeProgram {
        package_identity: package.header.package_identity.to_string(),
        core_semantic_hash: package.core_semantic_hash,
        artifact_hash: package.artifact_hash,
        erased_core: ErasedExecutableCore {
            symbols: semantic
                .symbols
                .iter()
                .map(ToString::to_string)
                .collect::<BTreeSet<_>>(),
            metadata,
        },
        declarations,
        examples: nc5_seed_examples(),
    })
}

/// The member lowered as a host computation, and [`answer_may_perform`] for it.
fn lower_checked_host_declaration(
    validated: checked_core::ValidatedCheckedCorePackage<'_>,
    target_closure: &[StableSymbol],
    symbol: &StableSymbol,
    spine: &CheckedHostSpineV1,
    native_plans: Option<&mut NativeLoweringPlanCollector>,
) -> Result<(RuntimeDeclaration, bool), ErasureError> {
    let package = validated.package();
    let semantic = &package.artifact.semantic;
    let reachable_declarations = checked_host_body_view_symbols(semantic, target_closure);
    let selection = CheckedCoreBodyViewSelection {
        package_identity: package.header.package_identity.clone(),
        package_core_semantic_hash: package.core_semantic_hash,
        package_artifact_hash: package.artifact_hash,
        target_symbol: symbol.clone(),
        reachable_declarations,
        external_symbols: external_declaration_symbols(semantic),
        dependency_semantic_hashes: semantic.dependency_semantic_hashes.clone(),
    };
    let declarations = checked_host_declaration_closure(validated, &selection, symbol)?;
    let declaration = declarations.get(symbol).ok_or_else(|| {
        expression_lowering_error(
            symbol,
            "missing_expression_body_view",
            "body view did not return the recursive checked HostIO declaration",
        )
    })?;
    let mut parameter_count = 0usize;
    let mut body = &declaration.body;
    while let CheckedCoreBodyTerm::Lambda { body: inner, .. } = body {
        parameter_count += 1;
        body = inner;
    }
    if parameter_count == 0 {
        return Err(expression_lowering_error(
            symbol,
            "recursive_host_abi_shape",
            "recursive checked HostIO declaration must be a function",
        ));
    }
    let mut native_plans = native_plans;
    if let Some(joins) = native_plans
        .as_deref_mut()
        .and_then(|plans| plans.joins.as_mut())
    {
        joins.record_invocation_return(
            symbol,
            &declaration.checked_type,
            parameter_count,
            semantic,
        )?;
    }
    let convention = native_plans
        .as_deref()
        .and_then(|plans| plans.host_thunk_spine.clone());
    let thunk_mode = convention.is_some();
    if let Some(convention) = &convention {
        refuse_thunk_formal_escapes(semantic, symbol, &declarations, convention)?;
    }
    if native_plans.as_deref().is_some_and(|plans| plans.performed_members.is_some()) {
        refuse_kept_host_formals(semantic, symbol, &declarations, spine)?;
    }
    let mut stack = vec![symbol.clone()];
    let body = lower_checked_host_computation(
        body,
        &declarations,
        semantic,
        &mut stack,
        symbol,
        parameter_count,
        spine,
        None,
        &[1],
        native_plans,
        None,
    )
    .map_err(|error| match error {
        // A member with a thunk formal cannot fall back to pure lowering:
        // its callers pass zero-param closures that only a host body forces.
        ErasureError::ExpressionLowering { lane, reason, .. }
            if thunk_mode
                && lane == "unrecognized_checked_host_computation"
                && thunk_host_formals(semantic, symbol, declaration, &spine.host_io)
                    .is_ok_and(|thunks| !thunks.is_empty()) =>
        {
            expression_lowering_error(
                symbol,
                "host_thunk_formal_escape",
                format!(
                    "{symbol} has a thunk-convention HostIO formal but its body is not lowered as                      a host computation: {reason}"
                ),
            )
        }
        error => error,
    })?;
    let may_perform =
        answer_may_perform(semantic, symbol, &declaration.checked_type, parameter_count, spine)?;
    let lowered = RuntimeDeclaration {
        symbol: symbol.to_string(),
        kind: RuntimeDeclarationKind::Transparent {
            body: RuntimeExpr::Closure {
                captures: Vec::new(),
                params: (0..parameter_count)
                    .map(|index| format!("arg{index}"))
                    .collect(),
                body: Box::new(body),
            },
        },
        metadata: metadata_for_symbol(package, symbol),
    };
    Ok((lowered, may_perform))
}

fn checked_host_declaration_closure(
    validated: checked_core::ValidatedCheckedCorePackage<'_>,
    selection: &CheckedCoreBodyViewSelection,
    root: &StableSymbol,
) -> Result<BTreeMap<StableSymbol, checked_core::CheckedCoreDeclarationBodyView>, ErasureError> {
    let semantic = &validated.package().artifact.semantic;
    let mut declarations = BTreeMap::new();
    let mut queue = vec![root.clone()];
    while let Some(symbol) = queue.pop() {
        if declarations.contains_key(&symbol) {
            continue;
        }
        // Only the actual executable body closure, not metadata-only package
        // declarations, requires a plan. Inspecting an older valid package
        // without one remains legal; lowering such a body never does.
        if !semantic.omega_erasure_plans.contains_key(&symbol) {
            return Err(ErasureError::UnsupportedErasure {
                symbol,
                reason: "missing kernel-classified Ω erasure plan".into(),
            });
        }
        let mut declaration_selection = selection.clone();
        declaration_selection.target_symbol = symbol.clone();
        let mut declaration = checked_core::validated_declaration_body_view(
            validated,
            &declaration_selection,
            &symbol,
        )
        .map_err(|error| expression_view_error(root, error))?;
        checked_core::project_lifted_ih_uses(&mut declaration.body, semantic)
            .map_err(|error| match_classification_error(&symbol, error))?;
        let mut references = BTreeSet::new();
        collect_checked_body_declaration_refs(&declaration.body, &mut references);
        queue.extend(references.into_iter().filter(|reference| {
            semantic.declarations.contains_key(reference)
                && selection.reachable_declarations.contains(reference)
        }));
        declarations.insert(symbol, declaration);
    }
    Ok(declarations)
}

pub(crate) fn collect_checked_body_declaration_refs(
    term: &CheckedCoreBodyTerm,
    output: &mut BTreeSet<StableSymbol>,
) {
    let result = try_walk_checked_body(term, 0, &mut |term, _| {
        match term {
            CheckedCoreBodyTerm::DirectDeclarationCall { symbol, .. }
            | CheckedCoreBodyTerm::RecursiveDeclarationCall(
                checked_core::CheckedCoreRecursiveCallView { symbol, .. },
            ) => {
                output.insert(symbol.clone());
            }
            _ => {}
        }
        Ok::<(), std::convert::Infallible>(())
    });
    match result {
        Ok(()) => (),
        Err(never) => match never {},
    }
}

// Checked application identity, before runtime binder erasure or remapping.
fn variable_application(
    mut term: &CheckedCoreBodyTerm,
) -> Option<(usize, Vec<&CheckedCoreBodyTerm>)> {
    let mut args = Vec::new();
    while let CheckedCoreBodyTerm::Application { function, argument } = term {
        args.push(argument.as_ref());
        term = function;
    }
    match term {
        CheckedCoreBodyTerm::Variable { de_bruijn_index, .. } if !args.is_empty() => {
            args.reverse();
            Some((*de_bruijn_index, args))
        }
        _ => None,
    }
}

fn checked_host_formals(
    declaration: &checked_core::CheckedCoreDeclarationBodyView,
) -> Result<(Vec<Option<Vec<u8>>>, &CheckedCoreBodyTerm), ErasureError> {
    let mut erased = Vec::new();
    let mut body = &declaration.body;
    while let CheckedCoreBodyTerm::Lambda { erased_parameter, body: inner, .. } = body {
        erased.push(*erased_parameter);
        body = inner;
    }
    // The normalized Lambda domain has already unfolded HostIO to ITree.
    // Recover the exact compiler-owned HostIO identity from the checked
    // signature, not from an arbitrary ITree head or a source spelling.
    let domains = checked_core::checked_pi_domains(&declaration.checked_type, erased.len())
        .map_err(|reason| expression_lowering_error(&declaration.symbol, "host_answer_member_type", reason))?;
    let formals = erased.into_iter().enumerate().map(|(position, erased)| {
        (!erased).then(|| domains.get(position).cloned()).flatten()
    }).collect();
    Ok((formals, body))
}

fn host_answer_formal(
    semantic: &checked_core::CheckedCoreSemanticInputs,
    owner: &StableSymbol,
    formals: &[Option<Vec<u8>>],
    depth: usize,
    index: usize,
    arity: usize,
    host_io: &StableSymbol,
) -> Result<Option<usize>, ErasureError> {
    let Some(position) = depth.checked_sub(1).and_then(|last| last.checked_sub(index)) else {
        return Ok(None);
    };
    let Some(Some(ty)) = formals.get(position) else { return Ok(None) };
    let type_error = |reason: String| expression_lowering_error(owner, "host_answer_member_type", reason);
    let Some(result) = checked_core::checked_pi_codomain_through_aliases(semantic, ty, arity, host_io)
        .map_err(type_error)?
    else {
        return Ok(None);
    };
    let head = checked_core::checked_type_head_symbol(&result).map_err(type_error)?;
    Ok((head.as_ref() == Some(host_io)).then_some(position))
}

fn refuse_uncertified_host_argument(
    root: &StableSymbol,
    member: &StableSymbol,
    position: usize,
) -> ErasureError {
    expression_lowering_error(
        root,
        "host_answer_member_not_performed",
        format!("{member} requires a host-lowered closure at formal parameter {}", position + 1),
    )
}

fn direct_called_formals(
    semantic: &checked_core::CheckedCoreSemanticInputs,
    member: &StableSymbol,
    declaration: &checked_core::CheckedCoreDeclarationBodyView,
    host_io: &StableSymbol,
) -> Result<BTreeMap<usize, usize>, ErasureError> {
    let (formals, body) = checked_host_formals(declaration)?;
    let mut required = BTreeMap::new();
    try_walk_checked_body(body, formals.len(), &mut |term, depth| {
        if let Some((index, args)) = variable_application(term) {
            let arity = args.len();
            if let Some(position) =
                host_answer_formal(semantic, member, &formals, depth, index, arity, host_io)?
            {
                if required.insert(position, arity).is_some_and(|prior| prior != arity) {
                    return Err(refuse_uncertified_host_argument(member, member, position));
                }
            }
        }
        Ok(())
    })?;
    Ok(required)
}

/// Every formal of `member` whose answer is read as performed, with the number
/// of arguments it is applied to: the formals `member` calls, and those it
/// passes straight on to a formal another member calls. One set governs every
/// call of `member`, from outside and from its own group, so inside the body
/// each of these formals holds a certified closure.
fn demanded_host_formals(
    semantic: &checked_core::CheckedCoreSemanticInputs,
    member: &StableSymbol,
    declarations: &BTreeMap<StableSymbol, checked_core::CheckedCoreDeclarationBodyView>,
    host_io: &StableSymbol,
) -> Result<BTreeMap<usize, usize>, ErasureError> {
    let Some(declaration) = declarations.get(member) else { return Ok(BTreeMap::new()) };
    let mut demanded = BTreeMap::new();
    for position in 0..checked_host_formals(declaration)?.0.len() {
        let mut seen = BTreeSet::from([(member.clone(), position)]);
        let mut pending = vec![(member.clone(), position)];
        while let Some((symbol, formal)) = pending.pop() {
            let Some(declaration) = declarations.get(&symbol) else { continue };
            let called = direct_called_formals(semantic, &symbol, declaration, host_io)?;
            if let Some(&arity) = called.get(&formal) {
                if demanded.insert(position, arity).is_some_and(|prior| prior != arity) {
                    return Err(refuse_uncertified_host_argument(member, member, position));
                }
            }
            let (formals, body) = checked_host_formals(declaration)?;
            try_walk_checked_body(body, formals.len(), &mut |term, depth| {
                let (callee, arguments) = if let Some((view, arguments)) = recursive_application_spine(term) {
                    (&view.symbol, arguments)
                } else if let Some((callee, _, arguments)) = direct_application_spine(term) {
                    (callee, arguments)
                } else {
                    return Ok::<(), ErasureError>(());
                };
                for (index, argument) in arguments.into_iter().enumerate() {
                    if named_formal(argument, depth) == Some(formal)
                        && seen.insert((callee.clone(), index))
                    {
                        pending.push((callee.clone(), index));
                    }
                }
                Ok(())
            })?;
        }
    }
    Ok(demanded)
}

/// Whether `term` applies a formal of `owner`, an admitted recursive member,
/// to all the arguments its type takes before `HostIO`. Such a formal is
/// performed at the call and answers with its payload, as a performing member
/// does. `depth` counts the binders between the owner's formals and `term`.
fn host_formal_application(
    term: &CheckedCoreBodyTerm,
    owner: &StableSymbol,
    declarations: &BTreeMap<StableSymbol, checked_core::CheckedCoreDeclarationBodyView>,
    semantic: &checked_core::CheckedCoreSemanticInputs,
    depth: usize,
    host_io: &StableSymbol,
) -> Result<bool, ErasureError> {
    let (Some((index, arguments)), Some(declaration)) =
        (variable_application(term), declarations.get(owner)) else { return Ok(false) };
    if !emitted_member(semantic, owner) {
        return Ok(false);
    }
    let (formals, _) = checked_host_formals(declaration)?;
    Ok(host_answer_formal(semantic, owner, &formals, depth, index, arguments.len(), host_io)?.is_some())
}

/// A call that performs may be lowered only where its answer is read as the
/// payload: by the host lowerer, or as the first half of a performed bind.
/// Lowered as data it would run where it is built, and its payload would be
/// read as a tree, or not at all. `nested` also looks inside `term`, for a term
/// whose parts are not lowered with plans. The classification trial has no
/// performing authority and is not checked; the lowering after it always is.
///
/// `ends_continuation` says that `term` ends the continuation of a host
/// operation. A named member's call there runs when the continuation does, and
/// the fold over the operation reads its answer as the payload. So it is lawful
/// for a member that performs, and refused for one that returns the computation
/// as data. A formal's call has no such reading and stays refused.
#[allow(clippy::too_many_arguments)]
fn refuse_host_call_as_data(
    term: &CheckedCoreBodyTerm,
    nested: bool,
    ends_continuation: bool,
    owner: &StableSymbol,
    declarations: &BTreeMap<StableSymbol, checked_core::CheckedCoreDeclarationBodyView>,
    semantic: &checked_core::CheckedCoreSemanticInputs,
    root: &StableSymbol,
    context_depth: usize,
    branch_remap: Option<&BranchBinderRemap>,
    path: &[u64],
    native_plans: &NativeLoweringPlanCollector,
) -> Result<(), ErasureError> {
    let (Some(authority), Some(host_io)) =
        (&native_plans.performed_members, &native_plans.host_answer_family)
    else {
        return Ok(());
    };
    let Some(depth) =
        context_depth.checked_sub(branch_remap.map_or(0, |remap| remap.host_formal_base))
    else {
        return Err(expression_lowering_error(
            root,
            "host_answer_member_type",
            "missing lexical context for HostIO member",
        ));
    };
    let mut check = |term: &CheckedCoreBodyTerm, depth: usize| {
        let performs = host_formal_application(term, owner, declarations, semantic, depth, host_io)?
            || match declaration_application(term) {
                Some((symbol, arity))
                    if !ends_continuation && authority.members.contains(symbol) =>
                {
                    answers_host_io(
                        symbol, arity, declarations, semantic, root, host_io, Some(&authority.ret),
                    )?
                }
                _ => false,
            };
        if performs {
            return Err(expression_lowering_error(
                root,
                "host_computation_as_data",
                format!(
                    "the call at checked path {path:?} performs a HostIO computation where it is \
                     built; native code cannot keep the computation as data"
                ),
            ));
        }
        // `term` ends a host operation's continuation, so its type is a
        // computation, whatever the declared answer type shows. The fold over the
        // operation reads the answer as the payload, which only a member that
        // performs gives.
        if ends_continuation {
            if let Some((symbol, _)) = declaration_application(term) {
                if emitted_member(semantic, symbol) && !authority.members.contains(symbol) {
                    return Err(unperformed_host_answer(root, symbol));
                }
            }
        }
        Ok(())
    };
    if nested {
        try_walk_checked_body(term, depth, &mut check)
    } else {
        check(term, depth)
    }
}

/// Lower data that needs no plans: a term with no form of its own in
/// [`lower_body_term_with_plans`], or an operation selected at run time, which
/// is a variable or an injection of one. `native_plans` only says which calls
/// perform.
#[allow(clippy::too_many_arguments)]
fn lower_data_without_plans(
    term: &CheckedCoreBodyTerm,
    declarations: &BTreeMap<StableSymbol, checked_core::CheckedCoreDeclarationBodyView>,
    semantic: &checked_core::CheckedCoreSemanticInputs,
    stack: &mut Vec<StableSymbol>,
    root: &StableSymbol,
    context_depth: usize,
    branch_remap: Option<&BranchBinderRemap>,
    path: &[u64],
    native_plans: Option<&NativeLoweringPlanCollector>,
) -> Result<RuntimeExpr, ErasureError> {
    if let Some(plans) = native_plans {
        let owner = stack.last().expect("expression lowering stack always has an owner");
        refuse_host_call_as_data(
            term, true, false, owner, declarations, semantic, root, context_depth, branch_remap,
            path, plans,
        )?;
    }
    lower_body_term_inner(term, declarations, semantic, stack, root, context_depth, branch_remap)
}

/// Lower one operand of a static host operation, its capability included.
/// `index` is its place among the operation's runtime operands. An operand is
/// data, so it may hold no computation that performs; it may hold a fold, so
/// it is lowered with the plans.
#[allow(clippy::too_many_arguments)]
fn lower_host_operand(
    term: &CheckedCoreBodyTerm,
    index: usize,
    declarations: &BTreeMap<StableSymbol, checked_core::CheckedCoreDeclarationBodyView>,
    semantic: &checked_core::CheckedCoreSemanticInputs,
    stack: &mut Vec<StableSymbol>,
    root: &StableSymbol,
    context_depth: usize,
    branch_remap: Option<&BranchBinderRemap>,
    path: &[u64],
    native_plans: Option<&mut NativeLoweringPlanCollector>,
    parent_oriented_frame: Option<u64>,
) -> Result<RuntimeExpr, ErasureError> {
    let Some(native_plans) = native_plans else {
        return lower_body_term_inner(
            term, declarations, semantic, stack, root, context_depth, branch_remap,
        );
    };
    let owner = stack.last().expect("expression lowering stack always has an owner");
    refuse_host_call_as_data(
        term, true, false, owner, declarations, semantic, root, context_depth, branch_remap, path,
        native_plans,
    )?;
    let mut operand_path = path.to_vec();
    operand_path.extend([2, index as u64]);
    lower_body_term_with_plans(
        term, declarations, semantic, stack, root, context_depth, branch_remap, &operand_path,
        native_plans, parent_oriented_frame,
    )
}

/// The declaration `term` applies, with the number of arguments.
fn declaration_application(term: &CheckedCoreBodyTerm) -> Option<(&StableSymbol, usize)> {
    if let Some((call, args)) = recursive_application_spine(term) {
        Some((&call.symbol, args.len()))
    } else {
        direct_application_spine(term).map(|(symbol, _, args)| (symbol, args.len()))
    }
}

/// Whether `symbol` applied to `arity` arguments has a `HostIO` type. The
/// codomain's head is resolved through transparent aliases by checked
/// identity, keeping HostIO itself, so a member typed through a `const` alias
/// is found too. The head is judged by [`is_host_io_type`].
fn answers_host_io(
    symbol: &StableSymbol,
    arity: usize,
    declarations: &BTreeMap<StableSymbol, checked_core::CheckedCoreDeclarationBodyView>,
    semantic: &checked_core::CheckedCoreSemanticInputs,
    root: &StableSymbol,
    host_io: &StableSymbol,
    ret: Option<&StableSymbol>,
) -> Result<bool, ErasureError> {
    let Some(declaration) = declarations.get(symbol) else { return Ok(false) };
    let type_error = |reason| expression_lowering_error(root, "host_answer_member_type", reason);
    let Some(answer) = checked_core::checked_pi_codomain_through_aliases(
        semantic, &declaration.checked_type, arity, host_io,
    )
    .map_err(type_error)?
    else {
        return Ok(false);
    };
    is_host_io_type(&answer, semantic, root, host_io, ret)
}

/// Whether a checked type's head is `HostIO`, by checked identity and through
/// transparent aliases. With `ret`, a constructor of the tree family `HostIO`
/// unfolds to, that family counts too: a tree over one host effect is performed
/// as well. An undecided or variable head declines: a computation reaches such a
/// type only through a function, and [`refuse_performing_function`] checks the
/// function where it is passed.
fn is_host_io_type(
    checked_type: &[u8],
    semantic: &checked_core::CheckedCoreSemanticInputs,
    root: &StableSymbol,
    host_io: &StableSymbol,
    ret: Option<&StableSymbol>,
) -> Result<bool, ErasureError> {
    let head = checked_core::checked_type_whnf_head(semantic, checked_type, host_io)
        .map_err(|reason| expression_lowering_error(root, "host_answer_member_type", reason))?;
    Ok(matches!(head, Some(checked_core::CheckedTypeWhnfHead::Symbol(head))
        if is_computation_head(&head, host_io, ret)))
}

/// Whether the head of a checked type is `HostIO` or, with `ret`, the tree family that
/// `HostIO` unfolds to.
fn is_computation_head(
    head: &StableSymbol,
    host_io: &StableSymbol,
    ret: Option<&StableSymbol>,
) -> bool {
    head == host_io
        || ret
            .and_then(|ret| ret.components.split_last())
            .is_some_and(|(_, tree)| tree == head.components)
}

/// Whether a call of `symbol` with the arguments that its body binds may perform: its answer
/// is a computation, or the type does not say. The host lowering also accepts a body that
/// ends in calls of other members, and such a member may answer a plain value.
///
/// The answer is read as `record_invocation_return` reads it: a pair is no computation, and
/// a pair with a proof is stored as its first part, which may be one.
fn answer_may_perform(
    semantic: &checked_core::CheckedCoreSemanticInputs,
    symbol: &StableSymbol,
    checked_type: &[u8],
    binders: usize,
    spine: &CheckedHostSpineV1,
) -> Result<bool, ErasureError> {
    let type_error =
        |reason: String| expression_lowering_error(symbol, "host_answer_member_type", reason);
    let Some(answer) = checked_core::checked_pi_codomain_through_aliases(
        semantic,
        checked_type,
        binders,
        &spine.host_io,
    )
    .map_err(type_error)?
    else {
        return Ok(true);
    };
    let answer = match checked_core::checked_stored_answer(semantic, answer.clone())
        .map_err(type_error)?
    {
        Some(checked_core::StoredAnswer::Of(stored)) => stored,
        Some(checked_core::StoredAnswer::Pair) => return Ok(false),
        None => answer,
    };
    let head = checked_core::checked_type_whnf_head(semantic, &answer, &spine.host_io)
        .map_err(type_error)?;
    Ok(match head {
        Some(checked_core::CheckedTypeWhnfHead::Symbol(head)) => {
            is_computation_head(&head, &spine.host_io, Some(&spine.ret))
        }
        Some(checked_core::CheckedTypeWhnfHead::Variable)
        | Some(checked_core::CheckedTypeWhnfHead::NonScalar)
        | Some(checked_core::CheckedTypeWhnfHead::Undecided)
        | None => true,
    })
}

/// The formal a bare checked Variable names, `depth` binders inside its owner.
/// A Variable bound inside the body gives a position past the last formal.
fn named_formal(term: &CheckedCoreBodyTerm, depth: usize) -> Option<usize> {
    let CheckedCoreBodyTerm::Variable { de_bruijn_index, .. } = term else { return None };
    depth.checked_sub(1)?.checked_sub(*de_bruijn_index)
}

/// Whether `argument`, in the body of `owner`, is one of the owner's own
/// demanded formals at this arity. It was certified when `owner` was called.
fn passes_certified_formal(
    argument: &CheckedCoreBodyTerm,
    arity: usize,
    owner: &StableSymbol,
    declarations: &BTreeMap<StableSymbol, checked_core::CheckedCoreDeclarationBodyView>,
    semantic: &checked_core::CheckedCoreSemanticInputs,
    context_depth: usize,
    branch_remap: Option<&BranchBinderRemap>,
    host_io: &StableSymbol,
) -> Result<bool, ErasureError> {
    let Some(position) = context_depth
        .checked_sub(branch_remap.map_or(0, |remap| remap.host_formal_base))
        .and_then(|depth| named_formal(argument, depth)) else { return Ok(false) };
    Ok(demanded_host_formals(semantic, owner, declarations, host_io)?.get(&position) == Some(&arity))
}

fn member_host_arguments(
    semantic: &checked_core::CheckedCoreSemanticInputs,
    member: &StableSymbol,
    declarations: &BTreeMap<StableSymbol, checked_core::CheckedCoreDeclarationBodyView>,
    host_io: Option<&StableSymbol>,
) -> Result<BTreeMap<usize, usize>, ErasureError> {
    match host_io {
        Some(host_io) => demanded_host_formals(semantic, member, declarations, host_io),
        None => Ok(BTreeMap::new()),
    }
}

/// Arity-0 HostIO formals of an admitted recursive member, from its checked
/// signature only. The same set governs every call site and every force site.
fn thunk_host_formals(
    semantic: &checked_core::CheckedCoreSemanticInputs,
    member: &StableSymbol,
    declaration: &checked_core::CheckedCoreDeclarationBodyView,
    host_io: &StableSymbol,
) -> Result<BTreeSet<usize>, ErasureError> {
    if !emitted_member(semantic, member) {
        return Ok(BTreeSet::new());
    }
    let (formals, _) = checked_host_formals(declaration)?;
    let type_error = |reason: String| expression_lowering_error(member, "host_answer_member_type", reason);
    let mut out = BTreeSet::new();
    for (position, ty) in formals.iter().enumerate() {
        let Some(ty) = ty else { continue };
        let Some(result) = checked_core::checked_pi_codomain_through_aliases(semantic, ty, 0, host_io)
            .map_err(type_error)?
        else {
            continue;
        };
        if checked_core::checked_type_head_symbol(&result).map_err(type_error)?.as_ref() == Some(host_io) {
            out.insert(position);
        }
    }
    Ok(out)
}

/// The thunk-convention formal of `owner` that a bare checked Variable names,
/// resolved by depth and `host_formal_base` as `host_answer_formal` resolves
/// a variable head. Any other term, or a variable bound inside the body,
/// names none.
fn owner_thunk_formal(
    term: &CheckedCoreBodyTerm,
    owner: &StableSymbol,
    declarations: &BTreeMap<StableSymbol, checked_core::CheckedCoreDeclarationBodyView>,
    semantic: &checked_core::CheckedCoreSemanticInputs,
    context_depth: usize,
    branch_remap: Option<&BranchBinderRemap>,
    host_io: &StableSymbol,
) -> Result<Option<usize>, ErasureError> {
    let CheckedCoreBodyTerm::Variable { de_bruijn_index, .. } = term else {
        return Ok(None);
    };
    let Some(declaration) = declarations.get(owner) else {
        return Ok(None);
    };
    let Some(depth) = context_depth.checked_sub(branch_remap.map_or(0, |remap| remap.host_formal_base))
    else {
        return Ok(None);
    };
    let Some(position) = depth.checked_sub(1).and_then(|last| last.checked_sub(*de_bruijn_index)) else {
        return Ok(None);
    };
    Ok(thunk_host_formals(semantic, owner, declaration, host_io)?
        .contains(&position)
        .then_some(position))
}

/// Lower the argument at a thunk-convention position of `callee`: a bare
/// pass-through of the caller's own convention formal, or a fresh zero-param
/// closure that captures the caller's frame and calls the lifted declaration
/// holding the argument, lowered as a host computation in its own segment
/// (R6). `None` when the position is not a convention position or no HostIO
/// root is being lowered. The body does not run at the call, so it is never
/// certified as an eager call and never memoized.
#[allow(clippy::too_many_arguments)]
fn lower_thunk_argument(
    callee: &StableSymbol,
    position: usize,
    argument: &CheckedCoreBodyTerm,
    declarations: &BTreeMap<StableSymbol, checked_core::CheckedCoreDeclarationBodyView>,
    semantic: &checked_core::CheckedCoreSemanticInputs,
    stack: &mut Vec<StableSymbol>,
    root: &StableSymbol,
    context_depth: usize,
    branch_remap: Option<&BranchBinderRemap>,
    path: &[u64],
    native_plans: &mut NativeLoweringPlanCollector,
) -> Result<Option<RuntimeExpr>, ErasureError> {
    let Some(HostThunkConvention { spine, live }) = native_plans.host_thunk_spine.clone() else {
        return Ok(None);
    };
    let Some(declaration) = declarations.get(callee) else {
        return Ok(None);
    };
    if !thunk_host_formals(semantic, callee, declaration, &spine.host_io)?.contains(&position) {
        return Ok(None);
    }
    if !live.contains(&(callee.clone(), position)) {
        // Never forced on any path: the interpreter never runs it, so no
        // closure is built and its body is not lowered. The placeholder is
        // the inert immediate no computation reads; an empty record is a
        // source aggregate, which the carrier refuses without a producer.
        return Ok(Some(erased_constructor_field()));
    }
    let owner = stack
        .last()
        .expect("expression lowering stack always has an owner")
        .clone();
    if owner_thunk_formal(argument, &owner, declarations, semantic, context_depth, branch_remap, &spine.host_io)?
        .is_some()
    {
        return lower_body_term_inner(argument, declarations, semantic, stack, root, context_depth, branch_remap)
            .map(Some);
    }
    // A fresh thunk body runs as its own activation, so it is lowered as its
    // own declaration: its plan frames open a DistinguishedRoot segment under
    // the lifted symbol instead of filing under the caller's declaration.
    let references = enclosing_computational_ih_references(argument, branch_remap);
    if let Some((relative, slot_template_id)) = references.first() {
        return Err(expression_lowering_error(
            root,
            "host_thunk_body_enclosing_ih",
            format!(
                "the fresh thunk at checked path {path:?} for {callee} formal parameter {} reads \
                 the computational IH slot template {slot_template_id} of an enclosing frame at \
                 relative path {relative:?} ({} such reference(s)); a lifted thunk body cannot \
                 reach a frame of the declaration that builds it",
                position + 1,
                references.len()
            ),
        ));
    }
    let lifted = lifted_thunk_symbol(&owner, path);
    let runtime_depth = branch_remap
        .map(|remap| remap.runtime_depth(context_depth))
        .unwrap_or(context_depth);
    let enclosing = native_plans.lift_declaration.replace(lifted.clone());
    let left_out_ret = native_plans.left_out_ret;
    let lowered = lower_checked_host_computation(
        argument,
        declarations,
        semantic,
        stack,
        root,
        context_depth,
        &spine,
        branch_remap,
        path,
        Some(&mut *native_plans),
        // The lifted body opens its own segment.
        None,
    );
    native_plans.lift_declaration = enclosing;
    native_plans.left_out_ret = left_out_ret;
    let body = match lowered {
        Ok(body) => body,
        Err(ErasureError::ExpressionLowering { lane, reason, .. })
            if lane == "unrecognized_checked_host_computation" =>
        {
            return Err(expression_lowering_error(
                root,
                "host_thunk_argument_unlowered",
                format!(
                    "the argument at checked path {path:?} for {callee} formal parameter {} is \
                     neither a pass-through of a thunk formal nor a host computation: {reason}",
                    position + 1
                ),
            ));
        }
        Err(error) => return Err(error),
    };
    // The body reads the caller's frame only through the lift's parameters,
    // its Var(i) being the caller's Var(i). A deeper read would see the caller's
    // frame on the evaluator and run out of range on Cranelift.
    if let Some(index) = runtime_free_var_at_or_above(&body, runtime_depth as u32, 0) {
        return Err(expression_lowering_error(
            root,
            "host_thunk_lift_free_variable",
            format!(
                "the lifted thunk {lifted} at checked path {path:?} reads free variable {index}, \
                 at or above its {runtime_depth} lifted parameters"
            ),
        ));
    }
    // A declaration unit binds its parameters in reverse (the last argument
    // is Var(0), as for every erased declaration call), so the frame is
    // passed outermost-first: the lift's Var(i) is then the caller's Var(i).
    // The closure's captures are not reversed, so its Var(i) is capture i.
    let captures = (0..runtime_depth)
        .map(|index| RuntimeExpr::Var(index as u32))
        .collect::<Vec<_>>();
    let arguments = captures.iter().rev().cloned().collect::<Vec<_>>();
    native_plans.lifted_thunks.push((
        lifted.clone(),
        RuntimeDeclaration {
            symbol: lifted.to_string(),
            kind: RuntimeDeclarationKind::Transparent {
                body: RuntimeExpr::Closure {
                    captures: Vec::new(),
                    params: (0..runtime_depth).map(|index| format!("cap{index}")).collect(),
                    body: Box::new(body),
                },
            },
            // Written by `admit_lifted_thunk_declaration`, the one writer of
            // both lowerability planes.
            metadata: RuntimeSymbolMetadata::empty(),
        },
    ));
    Ok(Some(RuntimeExpr::LexicalClosure {
        captures,
        params: Vec::new(),
        body: Box::new(RuntimeExpr::Call {
            callee: Box::new(RuntimeExpr::DeclarationRef {
                symbol: lifted.to_string(),
            }),
            args: arguments,
        }),
    }))
}

/// The symbol of the declaration lifted from the fresh thunk at checked
/// `path` of `owner`: the owner's last component suffixed `#thunk<path>`.
/// No source declaration can spell it, since `#` is not an identifier
/// character; a collision from any other name source refuses at admission.
fn lifted_thunk_symbol(owner: &StableSymbol, path: &[u64]) -> StableSymbol {
    let mut components = owner.components.clone();
    let suffix = path.iter().map(u64::to_string).collect::<Vec<_>>().join(".");
    match components.last_mut() {
        Some(last) => last.push_str(&format!("#thunk{suffix}")),
        None => components.push(format!("#thunk{suffix}")),
    }
    StableSymbol::new(owner.namespace, components)
}

/// Admit one lifted thunk body as a program declaration. One status value is
/// written to both lowerability planes the backends read -- the declaration's
/// own entry (native admission) and the package map (the evaluator's
/// `DeclarationRef` preflight) -- so the two cannot disagree. A symbol already
/// present in either refuses instead of overwriting.
fn admit_lifted_thunk_declaration(
    declarations: &mut Vec<RuntimeDeclaration>,
    lowerability: &mut BTreeMap<String, RuntimeLowerabilityStatus>,
    lifted: &StableSymbol,
    mut declaration: RuntimeDeclaration,
) -> Result<(), ErasureError> {
    if declarations.iter().any(|existing| existing.symbol == declaration.symbol)
        || lowerability.contains_key(&declaration.symbol)
    {
        return Err(expression_lowering_error(
            lifted,
            "lifted_thunk_symbol_collision",
            format!("lifted thunk symbol {} is already a program declaration", declaration.symbol),
        ));
    }
    let status = RuntimeLowerabilityStatus::Supported;
    declaration.metadata.lowerability = Some(status.clone());
    lowerability.insert(declaration.symbol.clone(), status);
    declarations.push(declaration);
    Ok(())
}

/// Every Variable of `term` that resolves, through `remap`, to a
/// computational IH slot of an enclosing frame: its relative checked path and
/// slot template. Binders inside `term` are skipped by depth. The resolution
/// is `BranchBinderRemap::computational_ih_slot`, the classifier the lowering
/// uses for an IH call head.
fn enclosing_computational_ih_references(
    term: &CheckedCoreBodyTerm,
    remap: Option<&BranchBinderRemap>,
) -> Vec<(Vec<u64>, u64)> {
    fn walk(
        term: &CheckedCoreBodyTerm,
        remap: &BranchBinderRemap,
        inner: usize,
        path: &mut Vec<u64>,
        out: &mut Vec<(Vec<u64>, u64)>,
    ) {
        use CheckedCoreBodyTerm as T;
        let mut visit = |child: &CheckedCoreBodyTerm, step: [u64; 2], inner: usize, out: &mut Vec<_>| {
            path.extend(step);
            walk(child, remap, inner, path, out);
            path.truncate(path.len() - 2);
        };
        match term {
            T::Variable { de_bruijn_index, .. } | T::ChildResult { de_bruijn_index, .. } => {
                if let Some(slot) = de_bruijn_index
                    .checked_sub(inner)
                    .and_then(|index| remap.computational_ih_slot(index, child_of_result(term)))
                {
                    out.push((path.clone(), slot));
                }
            }
            T::Lambda { body, .. } => visit(body, [7, 0], inner + 1, out),
            T::Application { function, argument } => {
                visit(function, [9, 0], inner, out);
                visit(argument, [9, 1], inner, out);
            }
            T::Let { value, body, .. } => {
                visit(value, [17, 0], inner, out);
                visit(body, [18, 0], inner + 1, out);
            }
            T::Match(view) => {
                visit(&view.scrutinee, [0, 0], inner, out);
                for (index, branch) in view.branches.iter().enumerate() {
                    visit(&branch.method, [1, index as u64], inner, out);
                }
            }
            T::PrimitiveApplication(view) => {
                for (index, argument) in view.arguments.iter().enumerate() {
                    visit(argument, [8, index as u64], inner, out);
                }
            }
            T::StructuralPair { first, second } => {
                visit(first, [12, 0], inner, out);
                visit(second, [12, 1], inner, out);
            }
            T::StructuralFirstProjection(base) | T::StructuralSecondProjection(base) => {
                visit(base, [13, 0], inner, out)
            }
            T::RecordSigmaProjection(view) => visit(&view.base, [13, 1], inner, out),
            T::RecordSigmaConstruction(view) => {
                for (index, field) in view.fields.iter().enumerate() {
                    if let checked_core::CheckedCoreRecordSigmaFieldValue::Runtime { value, .. } = field {
                        visit(value, [15, index as u64], inner, out);
                    }
                }
            }
            T::DictionaryConstruction(view) => {
                for (index, field) in view.fields.iter().enumerate() {
                    if let checked_core::CheckedCoreDictionaryFieldValue::Runtime { value, .. } = field {
                        visit(value, [16, index as u64], inner, out);
                    }
                }
            }
            // No runtime subterm: erased or type-level bytes, symbols, levels.
            T::IntegerLiteral { .. }
            | T::DirectDeclarationCall { .. }
            | T::RecursiveDeclarationCall(_)
            | T::ImportedDeclarationCall(_)
            | T::PrimitiveLiteral(_)
            | T::ConstructorReference(_)
            | T::ErasedConstructorArgument { .. }
            | T::CarriedTypeArgument { .. }
            | T::ErasedOmegaSubterm
            | T::Unreachable => {}
        }
    }
    let mut out = Vec::new();
    if let Some(remap) = remap {
        walk(term, remap, 0, &mut Vec::new(), &mut out);
    }
    out
}

/// The first free variable of `expr` (under `cutoff` local binders) whose
/// index is at or above `limit`. Binder structure follows
/// `shift_runtime_vars`.
fn runtime_free_var_at_or_above(expr: &RuntimeExpr, limit: u32, cutoff: u32) -> Option<u32> {
    let under = |child: &RuntimeExpr, binders: u32| runtime_free_var_at_or_above(child, limit, cutoff + binders);
    match expr {
        RuntimeExpr::Var(index) => index
            .checked_sub(cutoff)
            .filter(|free| *free >= limit),
        RuntimeExpr::Value(_)
        | RuntimeExpr::DeclarationRef { .. }
        | RuntimeExpr::ImportedDeclarationRef { .. }
        | RuntimeExpr::Trap(_) => None,
        RuntimeExpr::CheckedBracketFinalizer { body, .. }
        | RuntimeExpr::CheckedJoinSite { body, .. }
        | RuntimeExpr::CheckedSubcontinuationFrame { body, .. }
        | RuntimeExpr::CheckedRecursiveInvocation { body, .. }
        | RuntimeExpr::CheckedComputationalIHSlots { body, .. }
        | RuntimeExpr::CheckedComputationalIHInvocation { body, .. } => under(body, 0),
        RuntimeExpr::Let { value, body } => under(value, 0).or_else(|| under(body, 1)),
        RuntimeExpr::If {
            scrutinee,
            then_expr,
            else_expr,
        } => under(scrutinee, 0)
            .or_else(|| under(then_expr, 0))
            .or_else(|| under(else_expr, 0)),
        RuntimeExpr::PrimitiveCall { args, .. } | RuntimeExpr::Construct { args, .. } => {
            args.iter().find_map(|arg| under(arg, 0))
        }
        RuntimeExpr::Match { scrutinee, cases, .. } => under(scrutinee, 0)
            .or_else(|| cases.iter().find_map(|case| under(&case.body, case.binders as u32))),
        RuntimeExpr::ComputationalMatch { scrutinee, cases, .. } => {
            under(scrutinee, 0).or_else(|| {
                cases.iter().find_map(|case| {
                    under(
                        &case.body,
                        (case.argument_binders + case.ih_binder_count()) as u32,
                    )
                })
            })
        }
        RuntimeExpr::Record { fields } => fields.iter().find_map(|(_, value)| under(value, 0)),
        RuntimeExpr::Project { record, .. } => under(record, 0),
        // A seed-capture closure's body sees only its own parameters.
        RuntimeExpr::Closure { params, body, .. } => under(body, params.len() as u32),
        RuntimeExpr::LexicalClosure {
            captures,
            params,
            body,
        } => captures
            .iter()
            .find_map(|capture| under(capture, 0))
            .or_else(|| under(body, (params.len() + captures.len()) as u32)),
        RuntimeExpr::Call { callee, args } => {
            under(callee, 0).or_else(|| args.iter().find_map(|arg| under(arg, 0)))
        }
        RuntimeExpr::Effect { capability, args, .. } => capability
            .as_ref()
            .and_then(|capability| under(&capability.value, 0))
            .or_else(|| args.iter().find_map(|arg| under(arg, 0))),
    }
}

/// One recorded use of a thunk formal `formal` of the walked member.
#[derive(Clone, Debug, PartialEq, Eq)]
enum ThunkUse {
    /// An R2 force site.
    Force,
    /// The bare formal as the argument at `callee`'s convention `position`.
    PassThrough { callee: StableSymbol, position: usize },
}

#[derive(Clone, Debug)]
struct ThunkOccurrence {
    formal: usize,
    path: Vec<u64>,
    kind: ThunkUse,
}

/// The argument a self call supplies at one of the member's own convention
/// positions: `unchanged` when it is that same formal, bare.
#[derive(Clone, Debug)]
struct ThunkSelfArgument {
    position: usize,
    unchanged: bool,
    path: Vec<u64>,
}

#[derive(Default)]
struct ThunkFormalUses {
    occurrences: Vec<ThunkOccurrence>,
    self_arguments: Vec<ThunkSelfArgument>,
}

/// R3: walk an admitted recursive member's checked body once. Every
/// occurrence of one of its thunk formals must be a force (a host-computation
/// result, or the bare scrutinee of a performed bind), a pass-through at a
/// convention position of an admitted member, or inside a nested host
/// closure's body under the same rule. Anything else would let a zero-param
/// closure reach a place that reads it as a tree, so it refuses
/// `host_thunk_formal_escape`. The forces and pass-throughs are returned for
/// the liveness fixpoint and the admission check.
fn thunk_formal_uses(
    semantic: &checked_core::CheckedCoreSemanticInputs,
    member: &StableSymbol,
    declarations: &BTreeMap<StableSymbol, checked_core::CheckedCoreDeclarationBodyView>,
    spine: &CheckedHostSpineV1,
) -> Result<ThunkFormalUses, ErasureError> {
    let Some(declaration) = declarations.get(member) else {
        return Ok(ThunkFormalUses::default());
    };
    let thunks = thunk_host_formals(semantic, member, declaration, &spine.host_io)?;
    if thunks.is_empty() {
        return Ok(ThunkFormalUses::default());
    }
    let (formals, body) = checked_host_formals(declaration)?;
    let type_error = |reason: String| expression_lowering_error(member, "host_answer_member_type", reason);
    let answers_host = match checked_core::checked_pi_codomain_through_aliases(
        semantic,
        &declaration.checked_type,
        formals.len(),
        &spine.host_io,
    )
    .map_err(type_error)?
    {
        Some(answer) => checked_core::checked_type_head_symbol(&answer).map_err(type_error)?.as_ref()
            == Some(&spine.host_io),
        None => false,
    };
    let start = if answers_host { ThunkPosition::Host } else { ThunkPosition::Pure };
    let walk = ThunkEscapeWalk {
        semantic,
        member,
        declarations,
        spine,
        thunks: &thunks,
        formal_count: formals.len(),
        uses: std::cell::RefCell::new(ThunkFormalUses::default()),
    };
    let mut path = Vec::new();
    walk.term(body, formals.len(), start, &mut path)?;
    Ok(walk.uses.into_inner())
}

/// Live thunk positions: the least fixpoint in which `(M, i)` is live when
/// M's body forces formal i, or passes it unchanged to a live `(N, j)` (N may
/// be M). A dead position is never run on any path, so its argument lowers to
/// an inert placeholder and no closure is built for it. A member whose walk
/// refuses contributes nothing here; its own lowering reports the refusal.
fn live_thunk_positions(
    semantic: &checked_core::CheckedCoreSemanticInputs,
    declarations: &BTreeMap<StableSymbol, checked_core::CheckedCoreDeclarationBodyView>,
    spine: &CheckedHostSpineV1,
) -> BTreeSet<(StableSymbol, usize)> {
    let mut live = BTreeSet::new();
    let mut pass_edges = Vec::new();
    for member in declarations.keys() {
        let Ok(uses) = thunk_formal_uses(semantic, member, declarations, spine) else {
            continue;
        };
        for occurrence in uses.occurrences {
            let from = (member.clone(), occurrence.formal);
            match occurrence.kind {
                ThunkUse::Force => {
                    live.insert(from);
                }
                ThunkUse::PassThrough { callee, position } => pass_edges.push((from, (callee, position))),
            }
        }
    }
    loop {
        let before = live.len();
        for (from, to) in &pass_edges {
            if live.contains(to) {
                live.insert(from.clone());
            }
        }
        if live.len() == before {
            break;
        }
    }
    live
}

/// R3 before lowering a member: refuse escapes, then mirror the native
/// planner's static closure admission for live positions, fail closed. A
/// live thunk formal may only be forced, passed unchanged at its own position
/// of a self call, or captured into a fresh thunk body under the same rule.
fn refuse_thunk_formal_escapes(
    semantic: &checked_core::CheckedCoreSemanticInputs,
    member: &StableSymbol,
    declarations: &BTreeMap<StableSymbol, checked_core::CheckedCoreDeclarationBodyView>,
    convention: &HostThunkConvention,
) -> Result<(), ErasureError> {
    let uses = thunk_formal_uses(semantic, member, declarations, &convention.spine)?;
    let unadmitted = |path: &[u64], what: &str| {
        expression_lowering_error(
            member,
            "host_thunk_formal_unadmitted",
            format!("a live thunk formal of {member} at checked path {path:?} {what}"),
        )
    };
    for occurrence in &uses.occurrences {
        if !convention.live.contains(&(member.clone(), occurrence.formal)) {
            continue;
        }
        if let ThunkUse::PassThrough { callee, position } = &occurrence.kind {
            let own = callee == member && *position == occurrence.formal;
            if !own && convention.live.contains(&(callee.clone(), *position)) {
                return Err(unadmitted(
                    &occurrence.path,
                    &format!("is passed to the live position {} of {callee}", position + 1),
                ));
            }
        }
    }
    for argument in &uses.self_arguments {
        if !argument.unchanged && convention.live.contains(&(member.clone(), argument.position)) {
            return Err(unadmitted(
                &argument.path,
                &format!("position {} is not passed unchanged at a self call", argument.position + 1),
            ));
        }
    }
    Ok(())
}

/// Decode the root's executable declaration closure once and compute the live
/// thunk positions of the admitted members in it.
fn host_thunk_convention(
    validated: checked_core::ValidatedCheckedCorePackage<'_>,
    target_closure: &[StableSymbol],
    root: &StableSymbol,
    spine: &CheckedHostSpineV1,
) -> Result<HostThunkConvention, ErasureError> {
    let package = validated.package();
    let semantic = &package.artifact.semantic;
    let selection = CheckedCoreBodyViewSelection {
        package_identity: package.header.package_identity.clone(),
        package_core_semantic_hash: package.core_semantic_hash,
        package_artifact_hash: package.artifact_hash,
        target_symbol: root.clone(),
        reachable_declarations: checked_host_body_view_symbols(semantic, target_closure),
        external_symbols: external_declaration_symbols(semantic),
        dependency_semantic_hashes: semantic.dependency_semantic_hashes.clone(),
    };
    let declarations = checked_host_declaration_closure(validated, &selection, root)?;
    Ok(HostThunkConvention {
        spine: spine.clone(),
        live: live_thunk_positions(semantic, &declarations, spine),
    })
}

/// The thunk convention for one HostIO root: its spine and the live thunk
/// positions of the admitted members it reaches.
#[derive(Clone)]
struct HostThunkConvention {
    spine: CheckedHostSpineV1,
    live: BTreeSet<(StableSymbol, usize)>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ThunkPosition {
    /// The term's value is a host computation that the lowerer runs.
    Host,
    /// The term's value is data: a field, operand, scrutinee or pure answer.
    Pure,
}

struct ThunkEscapeWalk<'a> {
    semantic: &'a checked_core::CheckedCoreSemanticInputs,
    member: &'a StableSymbol,
    declarations: &'a BTreeMap<StableSymbol, checked_core::CheckedCoreDeclarationBodyView>,
    spine: &'a CheckedHostSpineV1,
    thunks: &'a BTreeSet<usize>,
    formal_count: usize,
    uses: std::cell::RefCell<ThunkFormalUses>,
}

impl ThunkEscapeWalk<'_> {
    fn thunk_formal(&self, term: &CheckedCoreBodyTerm, depth: usize) -> Option<usize> {
        let CheckedCoreBodyTerm::Variable { de_bruijn_index, .. } = term else {
            return None;
        };
        depth
            .checked_sub(1)
            .and_then(|last| last.checked_sub(*de_bruijn_index))
            .filter(|position| *position < self.formal_count && self.thunks.contains(position))
    }

    fn record(&self, formal: usize, path: &[u64], kind: ThunkUse) {
        self.uses.borrow_mut().occurrences.push(ThunkOccurrence {
            formal,
            path: path.to_vec(),
            kind,
        });
    }

    fn escape(&self, path: &[u64]) -> ErasureError {
        expression_lowering_error(
            self.member,
            "host_thunk_formal_escape",
            format!(
                "a thunk-convention HostIO formal of {} occurs at checked path {path:?} outside a \
                 force, a pass-through or a nested host closure",
                self.member
            ),
        )
    }

    fn child(
        &self,
        term: &CheckedCoreBodyTerm,
        depth: usize,
        position: ThunkPosition,
        path: &mut Vec<u64>,
        step: [u64; 2],
    ) -> Result<(), ErasureError> {
        path.extend(step);
        let result = self.term(term, depth, position, path);
        path.truncate(path.len() - 2);
        result
    }

    /// A lambda whose body is a host computation: peel its binders.
    fn host_lambda(
        &self,
        term: &CheckedCoreBodyTerm,
        depth: usize,
        path: &mut Vec<u64>,
        step: [u64; 2],
    ) -> Result<(), ErasureError> {
        let mut body = term;
        let mut inner = depth;
        while let CheckedCoreBodyTerm::Lambda { body: next, .. } = body {
            body = next;
            inner += 1;
        }
        let position = if inner > depth { ThunkPosition::Host } else { ThunkPosition::Pure };
        self.child(body, inner, position, path, step)
    }

    fn term(
        &self,
        term: &CheckedCoreBodyTerm,
        depth: usize,
        position: ThunkPosition,
        path: &mut Vec<u64>,
    ) -> Result<(), ErasureError> {
        use CheckedCoreBodyTerm as T;
        if let Some(formal) = self.thunk_formal(term, depth) {
            return match position {
                ThunkPosition::Host => {
                    self.record(formal, path, ThunkUse::Force);
                    Ok(())
                }
                ThunkPosition::Pure => Err(self.escape(path)),
            };
        }
        match term {
            T::Variable { .. }
            | T::ChildResult { .. }
            | T::IntegerLiteral { .. }
            | T::DirectDeclarationCall { .. }
            | T::RecursiveDeclarationCall(_)
            | T::ImportedDeclarationCall(_)
            | T::PrimitiveLiteral(_)
            | T::ConstructorReference(_)
            | T::ErasedConstructorArgument { .. }
            | T::CarriedTypeArgument { .. }
            | T::ErasedOmegaSubterm
            | T::Unreachable => Ok(()),
            T::Lambda { body, .. } => self.child(body, depth + 1, ThunkPosition::Pure, path, [7, 0]),
            T::Application { .. } => self.application(term, depth, path),
            T::Let { value, body, .. } => {
                self.child(value, depth, ThunkPosition::Pure, path, [17, 0])?;
                self.child(body, depth + 1, position, path, [18, 0])
            }
            T::Match(view) => {
                let computational = match_uses_computational_recursive_hypothesis(view, self.member)?;
                let forced_bind = (computational
                    && view.computational_recursive_hypotheses
                    && checked_bind_ret_case(view, &self.spine.ret).is_some())
                .then(|| self.thunk_formal(&view.scrutinee, depth))
                .flatten();
                match forced_bind {
                    Some(formal) => {
                        path.extend([0, 0]);
                        self.record(formal, path, ThunkUse::Force);
                        path.truncate(path.len() - 2);
                    }
                    None => self.child(&view.scrutinee, depth, ThunkPosition::Pure, path, [0, 0])?,
                }
                for (index, branch) in view.branches.iter().enumerate() {
                    let mut body = &branch.method;
                    let mut inner = depth;
                    while let T::Lambda { body: next, .. } = body {
                        body = next;
                        inner += 1;
                    }
                    self.child(body, inner, position, path, [1, index as u64])?;
                }
                Ok(())
            }
            T::PrimitiveApplication(view) => {
                for (index, argument) in view.arguments.iter().enumerate() {
                    self.child(argument, depth, ThunkPosition::Pure, path, [8, index as u64])?;
                }
                Ok(())
            }
            T::StructuralPair { first, second } => {
                self.child(first, depth, ThunkPosition::Pure, path, [12, 0])?;
                self.child(second, depth, ThunkPosition::Pure, path, [12, 1])
            }
            T::StructuralFirstProjection(base) | T::StructuralSecondProjection(base) => {
                self.child(base, depth, ThunkPosition::Pure, path, [13, 0])
            }
            T::RecordSigmaProjection(view) => self.child(&view.base, depth, ThunkPosition::Pure, path, [13, 1]),
            T::RecordSigmaConstruction(view) => {
                for (index, field) in view.fields.iter().enumerate() {
                    if let checked_core::CheckedCoreRecordSigmaFieldValue::Runtime { value, .. } = field {
                        self.child(value, depth, ThunkPosition::Pure, path, [15, index as u64])?;
                    }
                }
                Ok(())
            }
            T::DictionaryConstruction(view) => {
                for (index, field) in view.fields.iter().enumerate() {
                    if let checked_core::CheckedCoreDictionaryFieldValue::Runtime { value, .. } = field {
                        self.child(value, depth, ThunkPosition::Pure, path, [16, index as u64])?;
                    }
                }
                Ok(())
            }
        }
    }

    /// Arguments of an application. A convention position of an admitted
    /// member takes a pass-through or a fresh host computation; a Vis
    /// continuation and a lambda at an arity-1+ host formal are host closures;
    /// every other operand is data.
    fn application(
        &self,
        term: &CheckedCoreBodyTerm,
        depth: usize,
        path: &mut Vec<u64>,
    ) -> Result<(), ErasureError> {
        let mut arguments = Vec::new();
        let mut head = term;
        while let CheckedCoreBodyTerm::Application { function, argument } = head {
            arguments.push(argument.as_ref());
            head = function.as_ref();
        }
        arguments.reverse();
        let callee = match head {
            CheckedCoreBodyTerm::RecursiveDeclarationCall(view) => Some(&view.symbol),
            CheckedCoreBodyTerm::DirectDeclarationCall { symbol, .. }
                if emitted_member(self.semantic, symbol) =>
            {
                Some(symbol)
            }
            _ => None,
        };
        let (thunk_positions, host_positions) = match callee.and_then(|symbol| {
            self.declarations.get(symbol).map(|declaration| (symbol, declaration))
        }) {
            Some((symbol, declaration)) => (
                thunk_host_formals(self.semantic, symbol, declaration, &self.spine.host_io)?,
                direct_called_formals(self.semantic, symbol, declaration, &self.spine.host_io)?,
            ),
            None => (BTreeSet::new(), BTreeMap::new()),
        };
        let vis_continuation = matches!(
            head,
            CheckedCoreBodyTerm::ConstructorReference(constructor) if constructor.symbol == self.spine.vis
        )
        .then(|| arguments.len().saturating_sub(1));
        self.child(head, depth, ThunkPosition::Pure, path, [9, u64::MAX])?;
        let self_call = callee == Some(self.member);
        for (index, argument) in arguments.into_iter().enumerate() {
            let step = [11, index as u64];
            if thunk_positions.contains(&index) {
                let passed = self.thunk_formal(argument, depth);
                path.extend(step);
                if self_call {
                    self.uses.borrow_mut().self_arguments.push(ThunkSelfArgument {
                        position: index,
                        unchanged: passed == Some(index),
                        path: path.clone(),
                    });
                }
                if let Some(formal) = passed {
                    let callee = callee.expect("convention positions belong to a callee").clone();
                    self.record(formal, path, ThunkUse::PassThrough { callee, position: index });
                    path.truncate(path.len() - 2);
                    continue;
                }
                path.truncate(path.len() - 2);
                self.child(argument, depth, ThunkPosition::Host, path, step)?;
            } else if (Some(index) == vis_continuation || host_positions.contains_key(&index))
                && matches!(argument, CheckedCoreBodyTerm::Lambda { .. })
            {
                self.host_lambda(argument, depth, path, step)?;
            } else {
                self.child(argument, depth, ThunkPosition::Pure, path, step)?;
            }
        }
        Ok(())
    }
}

/// Refuse a body of `owner` that keeps one of its performing formals as data.
///
/// [`demanded_host_formals`] says which formals of `owner` hold a performing
/// closure. It fixes both what a caller passes and how the body calls the
/// formal, so such a formal may only be performed with exactly its number of
/// arguments, or passed on bare to a formal that is performed in the same way.
/// Both may also stand in a lambda that is itself performed: the argument for a
/// performed formal, a thunk argument, or the continuation of a `Vis`.
/// Anywhere else native code would run the effect where the value is only
/// built. [`ThunkEscapeWalk`] is the same rule for formals without arguments.
///
/// This judges the body, before any of it is lowered: a lowered formal is only
/// a variable, and nothing in it shows that it performs.
fn refuse_kept_host_formals(
    semantic: &checked_core::CheckedCoreSemanticInputs,
    owner: &StableSymbol,
    declarations: &BTreeMap<StableSymbol, checked_core::CheckedCoreDeclarationBodyView>,
    spine: &CheckedHostSpineV1,
) -> Result<(), ErasureError> {
    let performed = demanded_host_formals(semantic, owner, declarations, &spine.host_io)?;
    let Some(declaration) = declarations.get(owner).filter(|_| !performed.is_empty()) else {
        return Ok(());
    };
    let (formals, body) = checked_host_formals(declaration)?;
    let walk = KeptHostFormalWalk {
        semantic,
        owner,
        declarations,
        spine,
        performed: &performed,
        callees: std::cell::RefCell::new(BTreeMap::new()),
    };
    walk.term(body, formals.len(), HostFormalPlace { kept: false, binders: 0 }, &mut Vec::new())
}

/// Where a term of the body stands.
#[derive(Clone, Copy)]
struct HostFormalPlace {
    /// The term's value is kept as data. Nothing inside it is performed.
    kept: bool,
    /// Leading lambdas of the term that are applied where it stands: the
    /// binders of a match arm, or the parameters of a performed closure.
    binders: usize,
}

struct KeptHostFormalWalk<'a> {
    semantic: &'a checked_core::CheckedCoreSemanticInputs,
    owner: &'a StableSymbol,
    declarations: &'a BTreeMap<StableSymbol, checked_core::CheckedCoreDeclarationBodyView>,
    spine: &'a CheckedHostSpineV1,
    /// The owner's performed formals, each with its number of arguments.
    performed: &'a BTreeMap<usize, usize>,
    callees: std::cell::RefCell<BTreeMap<StableSymbol, CalleeHostFormals>>,
}

/// What a callee does with its formals: those it performs, each with its number
/// of arguments, and its thunk formals.
#[derive(Clone, Default)]
struct CalleeHostFormals {
    performed: BTreeMap<usize, usize>,
    thunks: BTreeSet<usize>,
}

impl KeptHostFormalWalk<'_> {
    /// The number of arguments of the performed formal that `term` names.
    fn formal(&self, term: &CheckedCoreBodyTerm, depth: usize) -> Option<usize> {
        named_formal(term, depth).and_then(|position| self.performed.get(&position).copied())
    }

    fn callee(&self, head: &CheckedCoreBodyTerm) -> Result<CalleeHostFormals, ErasureError> {
        let symbol = match head {
            CheckedCoreBodyTerm::RecursiveDeclarationCall(view) => &view.symbol,
            CheckedCoreBodyTerm::DirectDeclarationCall { symbol, .. } => symbol,
            _ => return Ok(CalleeHostFormals::default()),
        };
        if let Some(known) = self.callees.borrow().get(symbol) {
            return Ok(known.clone());
        }
        let host_io = &self.spine.host_io;
        let formals = CalleeHostFormals {
            performed: demanded_host_formals(self.semantic, symbol, self.declarations, host_io)?,
            thunks: match self.declarations.get(symbol) {
                Some(declaration) => thunk_host_formals(self.semantic, symbol, declaration, host_io)?,
                None => BTreeSet::new(),
            },
        };
        self.callees.borrow_mut().insert(symbol.clone(), formals.clone());
        Ok(formals)
    }

    fn child(
        &self,
        term: &CheckedCoreBodyTerm,
        depth: usize,
        place: HostFormalPlace,
        path: &mut Vec<u64>,
        step: [u64; 2],
    ) -> Result<(), ErasureError> {
        path.extend(step);
        let result = self.term(term, depth, place, path);
        path.truncate(path.len() - 2);
        result
    }

    fn term(
        &self,
        term: &CheckedCoreBodyTerm,
        depth: usize,
        place: HostFormalPlace,
        path: &mut Vec<u64>,
    ) -> Result<(), ErasureError> {
        use CheckedCoreBodyTerm as T;
        let kept = HostFormalPlace { kept: true, binders: 0 };
        let here = HostFormalPlace { kept: place.kept, binders: 0 };
        match term {
            T::Variable { .. } | T::ChildResult { .. } | T::Application { .. } => self.application(term, depth, place, path),
            T::IntegerLiteral { .. }
            | T::DirectDeclarationCall { .. }
            | T::RecursiveDeclarationCall(_)
            | T::ImportedDeclarationCall(_)
            | T::PrimitiveLiteral(_)
            | T::ConstructorReference(_)
            | T::ErasedConstructorArgument { .. }
            | T::CarriedTypeArgument { .. }
            | T::ErasedOmegaSubterm
            | T::Unreachable => Ok(()),
            T::Lambda { body, .. } => {
                let inner = match place.binders.checked_sub(1) {
                    Some(binders) => HostFormalPlace { kept: place.kept, binders },
                    None => kept,
                };
                self.child(body, depth + 1, inner, path, [7, 0])
            }
            T::Let { value, body, .. } => {
                self.child(value, depth, kept, path, [17, 0])?;
                self.child(body, depth + 1, place, path, [18, 0])
            }
            T::Match(view) => {
                self.child(&view.scrutinee, depth, here, path, [0, 0])?;
                for (index, branch) in view.branches.iter().enumerate() {
                    // A method that stops at a nested pattern leaves its later
                    // fields to the methods of that match.
                    let binders = place.binders
                        + branch.constructor.argument_count
                        + branch.constructor.ih_binder_count()
                        + usize::from(view.convoy_erased_proof_binder);
                    let arm = HostFormalPlace { kept: place.kept, binders };
                    self.child(&branch.method, depth, arm, path, [1, index as u64])?;
                }
                Ok(())
            }
            T::PrimitiveApplication(view) => {
                for (index, argument) in view.arguments.iter().enumerate() {
                    self.child(argument, depth, kept, path, [8, index as u64])?;
                }
                Ok(())
            }
            T::StructuralPair { first, second } => {
                self.child(first, depth, kept, path, [12, 0])?;
                self.child(second, depth, kept, path, [12, 1])
            }
            T::StructuralFirstProjection(base) | T::StructuralSecondProjection(base) => {
                self.child(base, depth, kept, path, [13, 0])
            }
            T::RecordSigmaProjection(view) => self.child(&view.base, depth, kept, path, [13, 1]),
            T::RecordSigmaConstruction(view) => {
                for (index, field) in view.fields.iter().enumerate() {
                    if let checked_core::CheckedCoreRecordSigmaFieldValue::Runtime { value, .. } = field {
                        self.child(value, depth, kept, path, [15, index as u64])?;
                    }
                }
                Ok(())
            }
            T::DictionaryConstruction(view) => {
                for (index, field) in view.fields.iter().enumerate() {
                    if let checked_core::CheckedCoreDictionaryFieldValue::Runtime { value, .. } = field {
                        self.child(value, depth, kept, path, [16, index as u64])?;
                    }
                }
                Ok(())
            }
        }
    }

    /// A variable, or an application with its arguments.
    fn application(
        &self,
        term: &CheckedCoreBodyTerm,
        depth: usize,
        place: HostFormalPlace,
        path: &mut Vec<u64>,
    ) -> Result<(), ErasureError> {
        let mut arguments = Vec::new();
        let mut head = term;
        while let CheckedCoreBodyTerm::Application { function, argument } = head {
            arguments.push(argument.as_ref());
            head = function.as_ref();
        }
        arguments.reverse();
        if let Some(arity) = self.formal(head, depth) {
            if place.kept || arguments.len() != arity {
                return Err(expression_lowering_error(
                    self.owner,
                    "host_computation_as_data",
                    format!(
                        "a function parameter of {} performs a HostIO computation, but it is kept \
                         as data at checked path {path:?}; native code cannot keep the computation \
                         as data",
                        self.owner
                    ),
                ));
            }
        } else if !matches!(head, CheckedCoreBodyTerm::Variable { .. } | CheckedCoreBodyTerm::ChildResult { .. }) {
            let here = HostFormalPlace { kept: place.kept, binders: 0 };
            self.child(head, depth, here, path, [9, u64::MAX])?;
        }
        let callee = self.callee(head)?;
        let continuation = matches!(
            head,
            CheckedCoreBodyTerm::ConstructorReference(constructor) if constructor.symbol == self.spine.vis
        )
        .then(|| arguments.len().saturating_sub(1));
        for (index, argument) in arguments.into_iter().enumerate() {
            let performed = callee.performed.get(&index).copied();
            if !place.kept && performed.is_some() && self.formal(argument, depth) == performed {
                continue;
            }
            let is_lambda = matches!(argument, CheckedCoreBodyTerm::Lambda { .. });
            let argument_place = if let Some(arity) = performed {
                HostFormalPlace { kept: place.kept, binders: if is_lambda { arity } else { 0 } }
            } else if callee.thunks.contains(&index) {
                HostFormalPlace { kept: place.kept, binders: 0 }
            } else if continuation == Some(index) && is_lambda {
                HostFormalPlace { kept: place.kept, binders: 1 }
            } else {
                HostFormalPlace { kept: true, binders: 0 }
            };
            self.child(argument, depth, argument_place, path, [11, index as u64])?;
        }
        Ok(())
    }
}

fn try_walk_checked_body<E>(
    term: &CheckedCoreBodyTerm,
    depth: usize,
    visit: &mut impl FnMut(&CheckedCoreBodyTerm, usize) -> Result<(), E>,
) -> Result<(), E> {
    visit(term, depth)?;
    use CheckedCoreBodyTerm as T;
    match term {
        T::Lambda { body, .. } => try_walk_checked_body(body, depth + 1, visit)?,
        T::Application { function, argument } => {
            try_walk_checked_body(function, depth, visit)?;
            try_walk_checked_body(argument, depth, visit)?;
        }
        T::Let { value, body, .. } => {
            try_walk_checked_body(value, depth, visit)?;
            try_walk_checked_body(body, depth + 1, visit)?;
        }
        T::Match(view) => {
            try_walk_checked_body(&view.scrutinee, depth, visit)?;
            for branch in &view.branches {
                try_walk_checked_body(&branch.method, depth, visit)?;
            }
        }
        T::PrimitiveApplication(view) => {
            for argument in &view.arguments {
                try_walk_checked_body(argument, depth, visit)?;
            }
        }
        T::StructuralPair { first, second } => {
            try_walk_checked_body(first, depth, visit)?;
            try_walk_checked_body(second, depth, visit)?;
        }
        T::StructuralFirstProjection(base) | T::StructuralSecondProjection(base) => {
            try_walk_checked_body(base, depth, visit)?;
        }
        T::RecordSigmaProjection(view) => try_walk_checked_body(&view.base, depth, visit)?,
        T::RecordSigmaConstruction(view) => {
            for field in &view.fields {
                if let checked_core::CheckedCoreRecordSigmaFieldValue::Runtime { value, .. } = field {
                    try_walk_checked_body(value, depth, visit)?;
                }
            }
        }
        T::DictionaryConstruction(view) => {
            for field in &view.fields {
                if let checked_core::CheckedCoreDictionaryFieldValue::Runtime { value, .. } = field {
                    try_walk_checked_body(value, depth, visit)?;
                }
            }
        }
        T::Variable { .. } | T::ChildResult { .. } | T::IntegerLiteral { .. } | T::DirectDeclarationCall { .. }
        | T::RecursiveDeclarationCall(_) | T::ImportedDeclarationCall(_) | T::PrimitiveLiteral(_)
        | T::ConstructorReference(_) | T::ErasedConstructorArgument { .. }
        | T::CarriedTypeArgument { .. } | T::ErasedOmegaSubterm | T::Unreachable => {}
    }
    Ok(())
}

/// Whether `symbol` is a declaration with one emission of its own, which its
/// callers call: an admitted recursive function, or a kept one that does not
/// recur.
fn emitted_member(
    semantic: &checked_core::CheckedCoreSemanticInputs,
    symbol: &StableSymbol,
) -> bool {
    semantic.recursion_metadata.values().any(|metadata| {
        matches!(
            metadata.admission,
            checked_core::RecursionAdmission::NonRecursive
                | checked_core::RecursionAdmission::AcceptedStructural
                | checked_core::RecursionAdmission::AcceptedSizeChange
        ) && metadata.group_members.contains(symbol)
    })
}

/// Whether `symbol` is a function that does not recur and is compiled once
/// (`omega_erasure::kept_functions`).
fn kept_function(
    semantic: &checked_core::CheckedCoreSemanticInputs,
    symbol: &StableSymbol,
) -> bool {
    semantic.recursion_metadata.values().any(|metadata| {
        metadata.admission == checked_core::RecursionAdmission::NonRecursive
            && metadata.group_members.contains(symbol)
    })
}

/// Whether a [`kept_function`] answers a host computation, by its checked type.
fn kept_procedure(
    semantic: &checked_core::CheckedCoreSemanticInputs,
    symbol: &StableSymbol,
    spine: &CheckedHostSpineV1,
) -> Result<bool, ErasureError> {
    let type_error = |reason| expression_lowering_error(symbol, "host_answer_member_type", reason);
    let Some(mut answer) =
        checked_core::delivered_transparent_type(semantic, symbol).map_err(type_error)?
    else {
        return Ok(false);
    };
    while let Some(codomain) =
        checked_core::checked_pi_codomain_through_aliases(semantic, &answer, 1, &spine.host_io)
            .map_err(type_error)?
    {
        answer = codomain;
    }
    is_host_io_type(&answer, semantic, symbol, &spine.host_io, Some(&spine.ret))
}

/// A full-arity direct call to an emitted recursive member, in a computational
/// match's scrutinee or as a checked HostIO computation's answer, is lowered
/// as a call to that one emission, never as an inlined first unfolding: a
/// performing member returns its payload, so inlining its body would run a
/// pure tree beside its performing emission, and a `Vis` in that unfolding
/// would become data with no static response owner. Performing calls are
/// consumed in direct style before match planning; pure members keep this
/// single emitted call form. Any other shape returns `None`, leaving the
/// caller's existing lowering or refusal in place.
fn lower_emitted_member_call(
    term: &CheckedCoreBodyTerm,
    declarations: &BTreeMap<StableSymbol, checked_core::CheckedCoreDeclarationBodyView>,
    semantic: &checked_core::CheckedCoreSemanticInputs,
    stack: &mut Vec<StableSymbol>,
    root: &StableSymbol,
    context_depth: usize,
    branch_remap: Option<&BranchBinderRemap>,
    path: &[u64],
    native_plans: &mut NativeLoweringPlanCollector,
    parent_oriented_frame: Option<u64>,
    spine: Option<&CheckedHostSpineV1>,
) -> Result<Option<RuntimeExpr>, ErasureError> {
    let Some((symbol, level_args, arguments)) = direct_application_spine(term) else {
        return Ok(None);
    };
    if !emitted_member(semantic, symbol) {
        return Ok(None);
    }
    let Some(declaration) = declarations.get(symbol) else {
        return Ok(None);
    };
    reject_level_args(root, level_args)?;
    let mut body = &declaration.body;
    let mut erased_parameters = Vec::new();
    while erased_parameters.len() < arguments.len() {
        let CheckedCoreBodyTerm::Lambda {
            body: inner,
            erased_parameter,
            ..
        } = body
        else {
            break;
        };
        erased_parameters.push(*erased_parameter);
        body = inner;
    }
    if erased_parameters.len() != arguments.len() {
        return Ok(None);
    }
    let required = member_host_arguments(
        semantic,
        symbol,
        declarations,
        native_plans.host_answer_family.as_ref(),
    )?;
    let mut args = Vec::with_capacity(arguments.len());
    for (index, (argument, erased)) in arguments.iter().zip(&erased_parameters).enumerate() {
        if *erased {
            if !matches!(*argument, CheckedCoreBodyTerm::ErasedOmegaSubterm) {
                return Err(expression_lowering_error(
                    root,
                    "erased_argument_not_omega",
                    "erased binder has an executable argument",
                ));
            }
            continue;
        }
        let mut child_path = path.to_vec();
        child_path.extend([11, index as u64]);
        if let Some(thunk) = lower_thunk_argument(
            symbol, index, argument, declarations, semantic, stack, root, context_depth,
            branch_remap, &child_path, native_plans,
        )? {
            refuse_performing_argument(
                root, &thunk, &child_path, native_plans.performed_members.as_ref(),
            )?;
            args.push(thunk);
            continue;
        }
        let arity = required.get(&index).copied();
        // Without a spine the call's answer is read as data, so nothing is
        // certified, whatever the argument is.
        let passed_on = match (arity, spine) {
            (Some(arity), Some(spine)) => {
                let owner = stack.last().expect("expression lowering stack always has an owner");
                passes_certified_formal(
                    argument, arity, owner, declarations, semantic, context_depth, branch_remap,
                    &spine.host_io,
                )?
            }
            _ => false,
        };
        let (argument, certified) = match spine {
            Some(spine)
                if matches!(argument, CheckedCoreBodyTerm::Lambda { .. })
                    || (arity.is_some() && recursive_application_spine(argument).is_some()) =>
            {
                lower_host_member_argument(
                    argument, arity, declarations, semantic, stack, root, context_depth,
                    spine, branch_remap, &child_path, Some(&mut *native_plans), parent_oriented_frame,
                )?
            }
            _ => (lower_body_term_with_plans(
                argument, declarations, semantic, stack, root, context_depth, branch_remap,
                &child_path, native_plans, parent_oriented_frame,
            )?, false),
        };
        if arity.is_some() && !certified && !passed_on {
            return Err(refuse_uncertified_host_argument(root, symbol, index));
        }
        refuse_performing_argument(
            root, &argument, &child_path, native_plans.performed_members.as_ref(),
        )?;
        if arity.is_none() {
            refuse_performing_function(
                root, &argument, &child_path, native_plans.performed_members.as_ref(),
            )?;
        }
        args.push(argument);
    }
    Ok(Some(emitted_member_call(symbol, declaration, args)))
}

/// The call of a definition that is compiled once. One without parameters is a value, and a
/// reference to it computes that.
fn emitted_member_call(
    symbol: &StableSymbol,
    declaration: &checked_core::CheckedCoreDeclarationBodyView,
    args: Vec<RuntimeExpr>,
) -> RuntimeExpr {
    let callee = RuntimeExpr::DeclarationRef {
        symbol: symbol.to_string(),
    };
    if !matches!(declaration.body, CheckedCoreBodyTerm::Lambda { .. }) {
        return callee;
    }
    RuntimeExpr::Call {
        callee: Box::new(callee),
        args,
    }
}

/// A discarded case may not contain work consuming another per-owner plan
/// ordinal. Admit only the checked Vis re-emission shape, fail closed otherwise.
fn performed_bind_discards_only_reemission(term: &CheckedCoreBodyTerm) -> bool {
    match term {
        CheckedCoreBodyTerm::Lambda { body, .. } => performed_bind_discards_only_reemission(body),
        CheckedCoreBodyTerm::Application { function, argument } => {
            performed_bind_discards_only_reemission(function)
                && performed_bind_discards_only_reemission(argument)
        }
        CheckedCoreBodyTerm::Variable { .. }
        | CheckedCoreBodyTerm::ChildResult { .. }
        | CheckedCoreBodyTerm::ConstructorReference(_)
        | CheckedCoreBodyTerm::ErasedConstructorArgument { .. }
        | CheckedCoreBodyTerm::CarriedTypeArgument { .. }
        | CheckedCoreBodyTerm::ErasedOmegaSubterm => true,
        _ => false,
    }
}

/// Identify a bind whose other arms do no work beyond checked re-emission.
fn checked_bind_ret_case(view: &checked_core::CheckedCoreMatchView, ret: &StableSymbol) -> Option<usize> {
    let mut found = None;
    for (index, branch) in view.branches.iter().enumerate() {
        if &branch.constructor.symbol == ret {
            if branch.constructor.argument_count != 1
                || !branch.constructor.recursive_positions.is_empty()
                || found.replace(index).is_some()
            {
                return None;
            }
        } else if !performed_bind_discards_only_reemission(&branch.method) {
            return None;
        }
    }
    found
}

/// Which lowerer consults rule two. The classification is shared; the
/// owner-recursion-under-a-data-split refusal is a host-lowerer limit
/// (px10 V-MATCH2 / V-MATCH-MIXED), not part of the classification.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RuleTwoRoute {
    Body,
    Host,
}

/// See [`PerformedScrutinee::plain_ending`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PlainEnding {
    Answer,
    Operation,
    Neither,
}

/// Read-only routing for a value bind's HostIO scrutinee. This does not
/// allocate plan ordinals or borrow a mutable lowering collector.
struct PerformedScrutinee<'a> {
    declarations: &'a BTreeMap<StableSymbol, checked_core::CheckedCoreDeclarationBodyView>,
    semantic: &'a checked_core::CheckedCoreSemanticInputs,
    plans: &'a NativeLoweringPlanCollector,
    spine: &'a CheckedHostSpineV1,
    owner: &'a StableSymbol,
    root: &'a StableSymbol,
    route: RuleTwoRoute,
    /// The bind's own scrutinee when it is a bare thunk formal of the owner:
    /// an R2 force site, a performing call in both passes.
    thunk_scrutinee: Option<&'a CheckedCoreBodyTerm>,
}

impl PerformedScrutinee<'_> {
    fn performing_call(&self, term: &CheckedCoreBodyTerm, depth: usize) -> Result<bool, ErasureError> {
        if self.thunk_scrutinee.is_some_and(|scrutinee| std::ptr::eq(scrutinee, term))
            || host_formal_application(
                term, self.owner, self.declarations, self.semantic, depth, &self.spine.host_io,
            )?
        {
            return Ok(true);
        }
        let Some((symbol, arity)) = declaration_application(term) else { return Ok(false) };
        if let Some(authority) = &self.plans.performed_members {
            return Ok(authority.members.contains(symbol));
        }
        // The discovery pass has not emitted the member yet. Route only a
        // checked HostIO call to an admitted member; the real pass must use
        // the discovered performing authority, never this provisional shape.
        if !emitted_member(self.semantic, symbol) {
            return Ok(false);
        }
        // The answer type classifies in this trial exactly as the real pass's
        // authority does.
        answers_host_io(
            symbol, arity, self.declarations, self.semantic, self.root, &self.spine.host_io, None,
        )
    }

    /// Rule two for a choice in which an arm opens a bracket. As data, the bind
    /// hands its next step on without calling it. If two arms perform, the planner
    /// finds no owner for the answer. If an arm is itself a bind, lowering finds no
    /// body for the step behind it. An arm that stops at a nested pattern counts as
    /// one that performs, and as no bind: a program with one may build as data. The
    /// place is needed for a right answer. No such fold stands in the continuation of a
    /// stored step: the planner's `derive_performed_steps` rests on that.
    fn performs_bracket_choice(
        &self,
        bind: &checked_core::CheckedCoreMatchView,
        depth: usize,
    ) -> Result<bool, ErasureError> {
        if self.plans.in_stored_continuation
            || self.plans.ends_in_a_release(self.owner, &bind.scrutinee, self.spine)
        {
            return Ok(false);
        }
        // Binds over the choice belong to the computation that is performed.
        let mut choice = bind.scrutinee.as_ref();
        while let CheckedCoreBodyTerm::Match(inner) = choice {
            if inner.family_symbol != bind.family_symbol {
                break;
            }
            choice = &inner.scrutinee;
        }
        let CheckedCoreBodyTerm::Match(view) = choice else { return Ok(false) };
        if view.branches.len() >= 2
            && (self.performing_leaves(choice)? >= 2 || self.has_bind_leaf(choice, bind)?)
        {
            return Ok(true);
        }
        // A match that takes a record apart has one arm, and the choice stands below it. As
        // data such a program may build, also beside a stored action of the same form, so
        // it stays data. Only a call that performs at the end of an arm is never data.
        Ok(self.reaches_bracket_node(choice) && self.ends_in_a_call(choice, depth)?)
    }

    /// Whether a leaf of a data split is a bind itself, as `bind` is. A leaf is read
    /// through its `let`s.
    fn has_bind_leaf(
        &self,
        term: &CheckedCoreBodyTerm,
        bind: &checked_core::CheckedCoreMatchView,
    ) -> Result<bool, ErasureError> {
        match term {
            CheckedCoreBodyTerm::Let { body, .. } => self.has_bind_leaf(body, bind),
            CheckedCoreBodyTerm::Match(view) => {
                if match_uses_computational_recursive_hypothesis(view, self.root)? {
                    return Ok(view.family_symbol == bind.family_symbol
                        && checked_bind_ret_case(view, &self.spine.ret).is_some());
                }
                for branch in &view.branches {
                    if let Some(arm) = self.branch_body(view, branch)? {
                        if self.has_bind_leaf(arm, bind)? {
                            return Ok(true);
                        }
                    }
                }
                Ok(false)
            }
            _ => Ok(false),
        }
    }

    /// The leaves of a data split that are not a pure answer. An arm that stops
    /// at a nested pattern counts as one.
    fn performing_leaves(&self, term: &CheckedCoreBodyTerm) -> Result<usize, ErasureError> {
        if let CheckedCoreBodyTerm::Match(view) = term {
            if !match_uses_computational_recursive_hypothesis(view, self.root)? {
                let mut leaves = 0;
                for branch in &view.branches {
                    leaves += match self.branch_body(view, branch)? {
                        Some(body) => self.performing_leaves(body)?,
                        None => 1,
                    };
                }
                return Ok(leaves);
            }
        }
        Ok(usize::from(!self.pure_ret(term)))
    }

    fn bracket_node(&self, constructor: &checked_core::CheckedCoreConstructorView) -> bool {
        constructor.checked_node_id.is_some_and(|id| {
            let key = (self.owner.clone(), id);
            self.plans.pending_brackets.contains_key(&key) || self.plans.consumed_brackets.contains_key(&key)
        })
    }

    fn static_vis_operation<'a>(&self, term: &'a CheckedCoreBodyTerm) -> Option<DecodedCheckedHostOperation<'a>> {
        let (constructor, args) = constructor_application_spine(term)?;
        if constructor.symbol != self.spine.vis || args.len() < 2 {
            return None;
        }
        let entry = host_operation_entry(&args, self.spine, self.root).ok()?;
        decode_checked_host_operation(args[args.len() - 2], &entry, self.spine, self.root).ok()
    }

    /// True when a planned bracket node of this owner occurs anywhere in
    /// `term`, as a Constructor or as a static Vis operation, including Let
    /// values and every Match branch, not only at the head.
    fn reaches_bracket_node(&self, term: &CheckedCoreBodyTerm) -> bool {
        use checked_core::{CheckedCoreDictionaryFieldValue, CheckedCoreRecordSigmaFieldValue};
        if self.static_vis_operation(term).is_some_and(|op| self.bracket_node(op.constructor)) {
            return true;
        }
        match term {
            CheckedCoreBodyTerm::ConstructorReference(ctor) => self.bracket_node(ctor),
            CheckedCoreBodyTerm::Lambda { body, .. } => self.reaches_bracket_node(body),
            CheckedCoreBodyTerm::Application { function, argument } => {
                self.reaches_bracket_node(function) || self.reaches_bracket_node(argument)
            }
            CheckedCoreBodyTerm::Let { value, body, .. } => {
                self.reaches_bracket_node(value) || self.reaches_bracket_node(body)
            }
            CheckedCoreBodyTerm::Match(view) => {
                self.reaches_bracket_node(&view.scrutinee)
                    || view.branches.iter().any(|branch| self.reaches_bracket_node(&branch.method))
            }
            CheckedCoreBodyTerm::PrimitiveApplication(app) => {
                app.arguments.iter().any(|argument| self.reaches_bracket_node(argument))
            }
            CheckedCoreBodyTerm::StructuralPair { first, second } => {
                self.reaches_bracket_node(first) || self.reaches_bracket_node(second)
            }
            CheckedCoreBodyTerm::StructuralFirstProjection(inner)
            | CheckedCoreBodyTerm::StructuralSecondProjection(inner) => self.reaches_bracket_node(inner),
            CheckedCoreBodyTerm::RecordSigmaConstruction(view) => view.fields.iter().any(|field| match field {
                CheckedCoreRecordSigmaFieldValue::Runtime { value, .. } => self.reaches_bracket_node(value),
                CheckedCoreRecordSigmaFieldValue::Erased { .. } => false,
            }),
            CheckedCoreBodyTerm::RecordSigmaProjection(view) => self.reaches_bracket_node(&view.base),
            CheckedCoreBodyTerm::DictionaryConstruction(view) => view.fields.iter().any(|field| match field {
                CheckedCoreDictionaryFieldValue::Runtime { value, .. } => self.reaches_bracket_node(value),
                CheckedCoreDictionaryFieldValue::Erased { .. } => false,
            }),
            CheckedCoreBodyTerm::Variable { .. }
            | CheckedCoreBodyTerm::ChildResult { .. }
            | CheckedCoreBodyTerm::IntegerLiteral { .. }
            | CheckedCoreBodyTerm::DirectDeclarationCall { .. }
            | CheckedCoreBodyTerm::RecursiveDeclarationCall(_)
            | CheckedCoreBodyTerm::ImportedDeclarationCall(_)
            | CheckedCoreBodyTerm::PrimitiveLiteral(_)
            | CheckedCoreBodyTerm::ErasedConstructorArgument { .. }
            | CheckedCoreBodyTerm::CarriedTypeArgument { .. }
            | CheckedCoreBodyTerm::ErasedOmegaSubterm
            | CheckedCoreBodyTerm::Unreachable => false,
        }
    }

    fn pure_ret(&self, term: &CheckedCoreBodyTerm) -> bool {
        constructor_application_spine(term).is_some_and(|(ctor, args)| {
            ctor.symbol == self.spine.ret && args.len() == ctor.family_parameter_count + ctor.argument_count
        })
    }

    /// How the arm of a match that is performed ends: in a pure answer, in a plain
    /// host operation, which is one that opens no bracket, or in neither. The arm
    /// is read through its `let`s, which run before what they scope (`42 §2`).
    fn plain_ending(&self, arm: &CheckedCoreBodyTerm) -> PlainEnding {
        let mut leaf = arm;
        while let CheckedCoreBodyTerm::Let { body, .. } = leaf {
            leaf = body;
        }
        if self.pure_ret(leaf) {
            PlainEnding::Answer
        } else if self
            .static_vis_operation(leaf)
            .is_some_and(|op| !self.bracket_node(op.constructor))
        {
            PlainEnding::Operation
        } else {
            PlainEnding::Neither
        }
    }

    fn branch_body<'a>(
        &self,
        view: &checked_core::CheckedCoreMatchView,
        branch: &'a checked_core::CheckedCoreMatchBranchView,
    ) -> Result<Option<&'a CheckedCoreBodyTerm>, ErasureError> {
        let ctor = &branch.constructor;
        let full = ctor.argument_count + ctor.ih_binder_count();
        let peeled = peel_match_branch_method(&branch.method, full, self.root, &ctor.symbol);
        // Only a branch this peel refuses can be a nested split; every branch it
        // accepts keeps its D0 reading.
        if peeled.is_err()
            && !view.convoy_erased_proof_binder
            && checked_core::method_stops_at_nested_split(&branch.method, ctor)
        {
            return Ok(None);
        }
        let body = peeled?;
        peel_convoy_proof_method(body, view.convoy_erased_proof_binder, self.root, &ctor.symbol).map(|(body, _)| Some(body))
    }

    /// Whether an arm that [`Self::direct`] reads is, at its end, a call that performs.
    /// As data such an arm is refused, whereas a bind over such a call is performed
    /// where it stands.
    fn ends_in_a_call(&self, term: &CheckedCoreBodyTerm, depth: usize) -> Result<bool, ErasureError> {
        match term {
            CheckedCoreBodyTerm::Let { body, .. } => self.ends_in_a_call(body, depth + 1),
            CheckedCoreBodyTerm::Match(view) => {
                // Only the Ret arm of a bind is its end.
                let bind = match_uses_computational_recursive_hypothesis(view, self.root)?;
                let ret = checked_bind_ret_case(view, &self.spine.ret);
                for (index, branch) in view.branches.iter().enumerate() {
                    if bind && ret != Some(index) {
                        continue;
                    }
                    if let Some(arm) = self.branch_body(view, branch)? {
                        if self.ends_in_a_call(arm, depth + arm_binders(view, branch))? {
                            return Ok(true);
                        }
                    }
                }
                Ok(false)
            }
            _ => self.performing_call(term, depth),
        }
    }

    /// D0 classification. `performed` is set by a performing-member call leaf
    /// on an accepted path, and by a static Vis arm of a data split. An arm is
    /// read through its `let`s.
    /// On the host route a bind's Ret arm may have a [`Self::plain_ending`] too,
    /// and is never a witness by it. That route lowers only what is performed.
    /// The body route decides whether a bind is performed at all, and must not take one
    /// by such an ending alone: the host route may then refuse a bind inside it, whose
    /// calls would run where they are built. [`performed_split_bind_ret`] therefore asks
    /// for the host route's reading of the whole scrutinee, and for an arm that ends in a
    /// call.
    /// `depth` counts the binders between the owner's formals and `term`.
    /// `under_split` is true beneath an arm of a non-computational Match.
    fn direct(
        &self,
        term: &CheckedCoreBodyTerm,
        depth: usize,
        under_split: bool,
        performed: &mut bool,
    ) -> Result<bool, ErasureError> {
        match term {
            CheckedCoreBodyTerm::Let { body, .. } => self.direct(body, depth + 1, under_split, performed),
            CheckedCoreBodyTerm::Match(view) => {
                let computational = match_uses_computational_recursive_hypothesis(view, self.root)?;
                let inside = |branch: &checked_core::CheckedCoreMatchBranchView| {
                    depth + arm_binders(view, branch)
                };
                if computational {
                    let Some(ret) = checked_bind_ret_case(view, &self.spine.ret) else { return Ok(false) };
                    let Some(arm) = self.branch_body(view, &view.branches[ret])? else { return Ok(false) };
                    if !self.direct(&view.scrutinee, depth, under_split, performed)? {
                        return Ok(false);
                    }
                    let ends_plainly = self.route == RuleTwoRoute::Host
                        && self.plain_ending(arm) != PlainEnding::Neither;
                    Ok(ends_plainly
                        || self.direct(arm, inside(&view.branches[ret]), under_split, performed)?)
                } else {
                    if view.branches.is_empty() {
                        return Ok(false);
                    }
                    for branch in &view.branches {
                        // An arm that stops at a nested pattern is not a direct arm.
                        let Some(arm) = self.branch_body(view, branch)? else { return Ok(false) };
                        // A static non-bracket Vis arm is a host computation;
                        // rule two lowers the whole split once and joins the
                        // following frame after it, so no arm copies it.
                        let ending = self.plain_ending(arm);
                        *performed |= ending == PlainEnding::Operation;
                        if ending == PlainEnding::Neither
                            && !self.direct(arm, inside(branch), true, performed)?
                        {
                            return Ok(false);
                        }
                    }
                    Ok(true)
                }
            }
            _ => {
                // px10 V-MATCH2 / V-MATCH-MIXED: on the host route the owner
                // group's own recursive invocation beneath a data split stays
                // outside rule two. The body route lowers it (landed rows).
                if self.route == RuleTwoRoute::Host
                    && under_split
                    && recursive_application_spine(term).is_some()
                {
                    return Ok(false);
                }
                let call = self.performing_call(term, depth)?;
                *performed |= call;
                Ok(call)
            }
        }
    }
}

/// The binders between a match and the body of its arm.
fn arm_binders(
    view: &checked_core::CheckedCoreMatchView,
    branch: &checked_core::CheckedCoreMatchBranchView,
) -> usize {
    branch.constructor.argument_count
        + branch.constructor.ih_binder_count()
        + usize::from(view.convoy_erased_proof_binder)
}

/// Rule two: a computational bind whose scrutinee is a direct-style host
/// computation (D0 classifier) with a checked Ret case. If a planned bracket
/// node lies inside it, [`PerformedScrutinee::performs_bracket_choice`] decides
/// instead. Both lowerers consult it; `route` carries only the host lowerer's
/// owner-recursion-under-split refusal.
#[allow(clippy::too_many_arguments)]
fn performed_split_bind_ret(
    view: &checked_core::CheckedCoreMatchView,
    computational: bool,
    declarations: &BTreeMap<StableSymbol, checked_core::CheckedCoreDeclarationBodyView>,
    semantic: &checked_core::CheckedCoreSemanticInputs,
    plans: &NativeLoweringPlanCollector,
    spine: &CheckedHostSpineV1,
    owner: &StableSymbol,
    root: &StableSymbol,
    route: RuleTwoRoute,
    thunk_scrutinee: bool,
    context_depth: usize,
    branch_remap: Option<&BranchBinderRemap>,
    path: &[u64],
) -> Result<Option<usize>, ErasureError> {
    if !computational
        || !view.computational_recursive_hypotheses
        || plans
            .splits_left_as_data
            .contains(&plans.planned_place(owner, path))
    {
        return Ok(None);
    }
    let Some(ret) = checked_bind_ret_case(view, &spine.ret) else {
        return Ok(None);
    };
    let scrutinee = PerformedScrutinee {
        declarations,
        semantic,
        plans,
        spine,
        owner,
        root,
        route,
        thunk_scrutinee: thunk_scrutinee.then_some(view.scrutinee.as_ref()),
    };
    let depth = context_depth
        .checked_sub(branch_remap.map_or(0, |remap| remap.host_formal_base))
        .ok_or_else(|| expression_lowering_error(root, "host_answer_member_type", "missing lexical context for HostIO member"))?;
    if scrutinee.reaches_bracket_node(&view.scrutinee) {
        return Ok(scrutinee.performs_bracket_choice(view, depth)?.then_some(ret));
    }
    let mut performed = false;
    if scrutinee.direct(&view.scrutinee, depth, false, &mut performed)? && performed {
        return Ok(Some(ret));
    }
    // An arm of the choice may be a bind that ends in a pure answer or in a plain
    // operation. The host route performs such a bind, so the body route does too, if
    // that route accepts everything inside it. An arm that is a performing call is
    // refused as data, so no program that is built as data changes.
    let host = PerformedScrutinee { route: RuleTwoRoute::Host, ..scrutinee };
    let mut performed = false;
    Ok((route == RuleTwoRoute::Body
        && host.direct(&view.scrutinee, depth, false, &mut performed)?
        && host.ends_in_a_call(&view.scrutinee, depth)?)
    .then_some(ret))
}

/// Bind a performed member's bare payload through the checked Ret case without
/// planning the erased tree match or its discarded Vis re-emission cases.
#[allow(clippy::too_many_arguments)]
fn performed_bind_call(
    view: &checked_core::CheckedCoreMatchView,
    computational: bool,
    declarations: &BTreeMap<StableSymbol, checked_core::CheckedCoreDeclarationBodyView>,
    semantic: &checked_core::CheckedCoreSemanticInputs,
    stack: &mut Vec<StableSymbol>,
    root: &StableSymbol,
    context_depth: usize,
    branch_remap: Option<&BranchBinderRemap>,
    scrutinee_path: &[u64],
    native_plans: &mut NativeLoweringPlanCollector,
    parent_oriented_frame: Option<u64>,
    spine: Option<&CheckedHostSpineV1>,
) -> Result<Option<(RuntimeExpr, usize)>, ErasureError> {
    if !computational || !view.computational_recursive_hypotheses {
        return Ok(None);
    }
    let Some(authority) = native_plans.performed_members.clone() else {
        return Ok(None);
    };
    let recursive = recursive_application_spine(&view.scrutinee)
        .is_some_and(|(call, _)| authority.members.contains(&call.symbol));
    if !recursive {
        let Some((symbol, _, _)) = direct_application_spine(&view.scrutinee) else {
            return Ok(None);
        };
        if !authority.members.contains(symbol) {
            return Ok(None);
        }
    }
    let owner = stack
        .last()
        .expect("expression lowering stack always has an owner")
        .clone();
    let mut ret_branch = None;
    for (index, branch) in view.branches.iter().enumerate() {
        if branch.constructor.symbol == authority.ret {
            if branch.constructor.argument_count != 1
                || !branch.constructor.recursive_positions.is_empty()
                || ret_branch.replace(index).is_some()
            {
                return Err(expression_lowering_error(
                    root,
                    "performed_bind_ret_case",
                    "a performed call's bind needs exactly one one-argument checked Ret case",
                ));
            }
        } else if !performed_bind_discards_only_reemission(&branch.method) {
            return Err(expression_lowering_error(
                root,
                "performed_bind_discarded_branch",
                format!(
                    "the {} case of a performed call's bind is not a pure re-emission",
                    branch.constructor.symbol
                ),
            ));
        }
    }
    let Some(ret_branch) = ret_branch else {
        return Err(expression_lowering_error(
            root,
            "performed_call_scrutinee_without_ret_case",
            "a performed call is a computational match's scrutinee, but the match \
             has no one-argument case for the checked Ret constructor",
        ));
    };
    native_plans.retire_performed_bind_match(&owner, view)?;
    let call = lower_performed_call(
        &view.scrutinee,
        recursive,
        declarations,
        semantic,
        stack,
        root,
        context_depth,
        branch_remap,
        scrutinee_path,
        native_plans,
        parent_oriented_frame,
        spine,
    )?;
    Ok(Some((call, ret_branch)))
}

/// Lower `term`, a full call of a member that performs, where it is performed. Its value is the
/// payload. `recursive` says that it is a checked recursive invocation.
#[allow(clippy::too_many_arguments)]
fn lower_performed_call(
    term: &CheckedCoreBodyTerm,
    recursive: bool,
    declarations: &BTreeMap<StableSymbol, checked_core::CheckedCoreDeclarationBodyView>,
    semantic: &checked_core::CheckedCoreSemanticInputs,
    stack: &mut Vec<StableSymbol>,
    root: &StableSymbol,
    context_depth: usize,
    branch_remap: Option<&BranchBinderRemap>,
    path: &[u64],
    native_plans: &mut NativeLoweringPlanCollector,
    parent_oriented_frame: Option<u64>,
    spine: Option<&CheckedHostSpineV1>,
) -> Result<RuntimeExpr, ErasureError> {
    if let (true, Some(spine)) = (recursive, spine) {
        // The host route keeps the checked invocation wrapper and its marker,
        // and lowers a closure the callee calls as a performing closure.
        return lower_checked_host_computation(
            term,
            declarations,
            semantic,
            stack,
            root,
            context_depth,
            spine,
            branch_remap,
            path,
            Some(native_plans),
            parent_oriented_frame,
        );
    }
    if recursive {
        return lower_body_term_with_plans(
            term,
            declarations,
            semantic,
            stack,
            root,
            context_depth,
            branch_remap,
            path,
            native_plans,
            parent_oriented_frame,
        );
    }
    lower_emitted_member_call(
        term,
        declarations,
        semantic,
        stack,
        root,
        context_depth,
        branch_remap,
        path,
        native_plans,
        parent_oriented_frame,
        spine,
    )?
    .ok_or_else(|| {
        expression_lowering_error(
            root,
            "performed_bind_call_shape",
            "a performing member scrutinee is not one full-arity emitted call",
        )
    })
}

/// A call that performs, at the end of a computation that is performed here but read as a
/// tree, as the ending of a bracket inside another one is. The reader gets the `Ret` of the
/// payload, as from a bind over the call. `None` if `term` is no full call of a named member
/// that performs: the call of a formal stays refused.
#[allow(clippy::too_many_arguments)]
fn performed_call_as_ret(
    term: &CheckedCoreBodyTerm,
    declarations: &BTreeMap<StableSymbol, checked_core::CheckedCoreDeclarationBodyView>,
    semantic: &checked_core::CheckedCoreSemanticInputs,
    stack: &mut Vec<StableSymbol>,
    root: &StableSymbol,
    context_depth: usize,
    branch_remap: Option<&BranchBinderRemap>,
    path: &[u64],
    native_plans: &mut NativeLoweringPlanCollector,
    parent_oriented_frame: Option<u64>,
) -> Result<Option<RuntimeExpr>, ErasureError> {
    let (Some(authority), Some(host_io), Some((symbol, arity))) = (
        &native_plans.performed_members,
        &native_plans.host_answer_family,
        declaration_application(term),
    ) else {
        return Ok(None);
    };
    if !authority.members.contains(symbol)
        || !answers_host_io(
            symbol,
            arity,
            declarations,
            semantic,
            root,
            host_io,
            Some(&authority.ret),
        )?
    {
        return Ok(None);
    }
    let ret = authority.ret.to_string();
    let spine = native_plans.host_scrutinee_spine.clone();
    let call = lower_performed_call(
        term,
        recursive_application_spine(term).is_some(),
        declarations,
        semantic,
        stack,
        root,
        context_depth,
        branch_remap,
        path,
        native_plans,
        parent_oriented_frame,
        spine.as_ref(),
    )?;
    Ok(Some(RuntimeExpr::Let {
        value: Box::new(call),
        body: Box::new(RuntimeExpr::Construct {
            constructor: ret,
            args: vec![RuntimeExpr::Var(0)],
        }),
    }))
}

/// Follow a scrutinee's result positions through checked metadata wrappers,
/// Let bodies, If arms and Match case bodies. The six checked wrappers preserve
/// the executable body (recursive_application_spine supplies the recursive
/// invocation wrapper); Let values, scrutinees, Project, Closure and the other
/// forms do not themselves supply the scrutinee's result. Keep the residual
/// match exhaustive so a new RuntimeExpr form must be classified here.
fn is_performed_call_scrutinee(expression: &RuntimeExpr, performing: &BTreeSet<String>) -> bool {
    match expression {
        RuntimeExpr::CheckedBracketFinalizer { body, .. }
        | RuntimeExpr::CheckedJoinSite { body, .. }
        | RuntimeExpr::CheckedSubcontinuationFrame { body, .. }
        | RuntimeExpr::CheckedRecursiveInvocation { body, .. }
        | RuntimeExpr::CheckedComputationalIHSlots { body, .. }
        | RuntimeExpr::CheckedComputationalIHInvocation { body, .. } => {
            is_performed_call_scrutinee(body, performing)
        }
        RuntimeExpr::Call { callee, .. } => matches!(
            callee.as_ref(),
            RuntimeExpr::DeclarationRef { symbol } if performing.contains(symbol)
        ),
        RuntimeExpr::Let { body, .. } => is_performed_call_scrutinee(body, performing),
        RuntimeExpr::If {
            then_expr,
            else_expr,
            ..
        } => {
            is_performed_call_scrutinee(then_expr, performing)
                || is_performed_call_scrutinee(else_expr, performing)
        }
        RuntimeExpr::Match { cases, .. } => cases
            .iter()
            .any(|case| is_performed_call_scrutinee(&case.body, performing)),
        RuntimeExpr::ComputationalMatch { cases, .. } => cases
            .iter()
            .any(|case| is_performed_call_scrutinee(&case.body, performing)),
        RuntimeExpr::Value(_)
        | RuntimeExpr::Var(_)
        | RuntimeExpr::PrimitiveCall { .. }
        | RuntimeExpr::Construct { .. }
        | RuntimeExpr::Record { .. }
        | RuntimeExpr::Project { .. }
        | RuntimeExpr::Closure { .. }
        | RuntimeExpr::LexicalClosure { .. }
        | RuntimeExpr::DeclarationRef { .. }
        | RuntimeExpr::ImportedDeclarationRef { .. }
        | RuntimeExpr::Effect { .. }
        | RuntimeExpr::Trap(_) => false,
    }
}

/// Whether evaluating `expression` runs a host effect before any closure is
/// invoked: an `Effect`, a call of a performing member's emission, or a host
/// computational-IH invocation. A closure body runs only when it is invoked,
/// so it is not visited unless the expression applies it; a lexical
/// closure's captures are. Keep the match exhaustive so a new RuntimeExpr form
/// must be classified here.
fn runtime_expression_performs(expression: &RuntimeExpr, performing: &BTreeSet<String>) -> bool {
    runtime_expression_performs_applied(expression, 0, performing)
}

/// Whether evaluating `expression` and then applying its result `applied`
/// times performs. Pure lowering emits an admitted member's first unfolding as
/// closures applied in place, so an applied closure's body is evaluated here.
/// A pending application is inherited by every operand that can supply a
/// node's value (a projected field, a let-bound or matched value, a capture or
/// an argument reached through a binder), so no flow form can carry an applied
/// closure past this check. Only a closure that nothing applies is skipped.
fn runtime_expression_performs_applied(
    expression: &RuntimeExpr,
    applied: usize,
    performing: &BTreeSet<String>,
) -> bool {
    fn any(items: &[RuntimeExpr], applied: usize, performing: &BTreeSet<String>) -> bool {
        items
            .iter()
            .any(|item| runtime_expression_performs_applied(item, applied, performing))
    }
    match expression {
        RuntimeExpr::Effect { .. } => true,
        RuntimeExpr::CheckedComputationalIHInvocation { kind, body, .. } => {
            !matches!(
                kind,
                ken_runtime::CheckedComputationalIHInvocationKind::OrdinaryApplication
            ) || runtime_expression_performs_applied(body, applied, performing)
        }
        RuntimeExpr::Call { callee, args } => {
            matches!(
                callee.as_ref(),
                RuntimeExpr::DeclarationRef { symbol } if performing.contains(symbol)
            ) || runtime_expression_performs_applied(callee, applied + 1, performing)
                || any(args, applied, performing)
        }
        RuntimeExpr::CheckedBracketFinalizer { body, .. }
        | RuntimeExpr::CheckedJoinSite { body, .. }
        | RuntimeExpr::CheckedSubcontinuationFrame { body, .. }
        | RuntimeExpr::CheckedRecursiveInvocation { body, .. }
        | RuntimeExpr::CheckedComputationalIHSlots { body, .. } => {
            runtime_expression_performs_applied(body, applied, performing)
        }
        RuntimeExpr::Let { value, body } => {
            runtime_expression_performs_applied(value, applied, performing)
                || runtime_expression_performs_applied(body, applied, performing)
        }
        RuntimeExpr::If { scrutinee, then_expr, else_expr } => {
            runtime_expression_performs_applied(scrutinee, 0, performing)
                || runtime_expression_performs_applied(then_expr, applied, performing)
                || runtime_expression_performs_applied(else_expr, applied, performing)
        }
        RuntimeExpr::Match { scrutinee, cases, .. } => {
            runtime_expression_performs_applied(scrutinee, applied, performing)
                || cases.iter().any(|case| {
                    runtime_expression_performs_applied(&case.body, applied, performing)
                })
        }
        RuntimeExpr::ComputationalMatch { scrutinee, cases, .. } => {
            runtime_expression_performs_applied(scrutinee, applied, performing)
                || cases.iter().any(|case| {
                    runtime_expression_performs_applied(&case.body, applied, performing)
                })
        }
        RuntimeExpr::PrimitiveCall { args, .. } | RuntimeExpr::Construct { args, .. } => {
            any(args, applied, performing)
        }
        RuntimeExpr::Record { fields } => fields
            .iter()
            .any(|(_, value)| runtime_expression_performs_applied(value, applied, performing)),
        RuntimeExpr::Project { record, .. } => {
            runtime_expression_performs_applied(record, applied, performing)
        }
        RuntimeExpr::LexicalClosure { captures, body, .. } => {
            any(captures, applied.saturating_sub(1), performing)
                || applied > 0 && runtime_expression_performs_applied(body, applied - 1, performing)
        }
        RuntimeExpr::Closure { body, .. } => {
            applied > 0 && runtime_expression_performs_applied(body, applied - 1, performing)
        }
        RuntimeExpr::Value(_)
        | RuntimeExpr::Var(_)
        | RuntimeExpr::DeclarationRef { .. }
        | RuntimeExpr::ImportedDeclarationRef { .. }
        | RuntimeExpr::Trap(_) => false,
    }
}

/// A HostIO computation in an argument position would run when the call is
/// made, but the interpreter runs it only where the callee uses it: never,
/// once, or many times. Refuse an argument whose evaluation performs. The
/// classification trial has no performing authority and is not checked; the
/// lowering that follows it always is.
fn refuse_performing_argument(
    root: &StableSymbol,
    argument: &RuntimeExpr,
    path: &[u64],
    authority: Option<&PerformedMemberAuthority>,
) -> Result<(), ErasureError> {
    let Some(authority) = authority else {
        return Ok(());
    };
    let performing = authority
        .members
        .iter()
        .map(ToString::to_string)
        .collect::<BTreeSet<_>>();
    if runtime_expression_performs(argument, &performing) {
        return Err(expression_lowering_error(
            root,
            "host_computation_argument",
            format!(
                "the call argument at checked path {path:?} performs a HostIO computation \
                 when the call is made; native code cannot defer it to where the callee uses it"
            ),
        ));
    }
    Ok(())
}

/// A function that performs when it is applied may be passed only to a formal
/// whose answer the callee reads as performed. Any other callee keeps the
/// answer as data: natively the effect would run where the function is applied,
/// and its payload would be read as the computation. The formal's type may not
/// show this (`Int → a`, with `HostIO` for `a`), so the function is judged by
/// what it does. A formal of the caller is only a variable here;
/// [`refuse_kept_host_formals`] judges those.
fn refuse_performing_function(
    root: &StableSymbol,
    argument: &RuntimeExpr,
    path: &[u64],
    authority: Option<&PerformedMemberAuthority>,
) -> Result<(), ErasureError> {
    /// More applications than any function takes, so that every closure the
    /// argument can answer with is looked into.
    const EVERY_APPLICATION: usize = usize::MAX / 2;
    let Some(authority) = authority else {
        return Ok(());
    };
    let performing = authority
        .members
        .iter()
        .map(ToString::to_string)
        .collect::<BTreeSet<_>>();
    if runtime_expression_performs_applied(argument, EVERY_APPLICATION, &performing) {
        return Err(expression_lowering_error(
            root,
            "host_computation_as_data",
            format!(
                "the function passed at checked path {path:?} performs a HostIO computation, but \
                 the callee keeps its answer as data; native code cannot keep the computation as \
                 data"
            ),
        ));
    }
    Ok(())
}

/// A performed call left in a computational-match scrutinee indicates that
/// direct-style lowering missed it; never patch a plan after it was collected.
fn refuse_performed_call_scrutinees(
    owner: &StableSymbol,
    expression: &mut RuntimeExpr,
    performing: &BTreeSet<String>,
    ret: &str,
) -> Result<(), ErasureError> {
    if let RuntimeExpr::ComputationalMatch {
        scrutinee, cases, ..
    } = expression
    {
        let performed = is_performed_call_scrutinee(scrutinee, performing);
        if performed {
            return Err(expression_lowering_error(
                owner,
                "performed_call_scrutinee_not_direct",
                "a performed call is a computational match's scrutinee that B1a \
                 direct-style lowering did not consume",
            ));
        }
    }

    match expression {
        RuntimeExpr::CheckedBracketFinalizer { body, .. }
        | RuntimeExpr::CheckedJoinSite { body, .. }
        | RuntimeExpr::CheckedSubcontinuationFrame { body, .. }
        | RuntimeExpr::CheckedRecursiveInvocation { body, .. }
        | RuntimeExpr::CheckedComputationalIHSlots { body, .. }
        | RuntimeExpr::CheckedComputationalIHInvocation { body, .. }
        | RuntimeExpr::Project { record: body, .. }
        | RuntimeExpr::Closure { body, .. } => {
            refuse_performed_call_scrutinees(owner, body, performing, ret)
        }
        RuntimeExpr::LexicalClosure { captures, body, .. } => {
            for capture in captures {
                refuse_performed_call_scrutinees(owner, capture, performing, ret)?;
            }
            refuse_performed_call_scrutinees(owner, body, performing, ret)
        }
        RuntimeExpr::Let { value, body } => {
            refuse_performed_call_scrutinees(owner, value, performing, ret)?;
            refuse_performed_call_scrutinees(owner, body, performing, ret)
        }
        RuntimeExpr::If {
            scrutinee,
            then_expr,
            else_expr,
        } => {
            refuse_performed_call_scrutinees(owner, scrutinee, performing, ret)?;
            refuse_performed_call_scrutinees(owner, then_expr, performing, ret)?;
            refuse_performed_call_scrutinees(owner, else_expr, performing, ret)
        }
        RuntimeExpr::PrimitiveCall { args, .. } | RuntimeExpr::Construct { args, .. } => {
            for argument in args {
                refuse_performed_call_scrutinees(owner, argument, performing, ret)?;
            }
            Ok(())
        }
        RuntimeExpr::Match {
            scrutinee, cases, ..
        } => {
            refuse_performed_call_scrutinees(owner, scrutinee, performing, ret)?;
            for case in cases {
                refuse_performed_call_scrutinees(owner, &mut case.body, performing, ret)?;
            }
            Ok(())
        }
        RuntimeExpr::ComputationalMatch {
            scrutinee, cases, ..
        } => {
            refuse_performed_call_scrutinees(owner, scrutinee, performing, ret)?;
            for case in cases {
                refuse_performed_call_scrutinees(owner, &mut case.body, performing, ret)?;
            }
            Ok(())
        }
        RuntimeExpr::Record { fields } => {
            for (_, field) in fields {
                refuse_performed_call_scrutinees(owner, field, performing, ret)?;
            }
            Ok(())
        }
        RuntimeExpr::Call { callee, args } => {
            refuse_performed_call_scrutinees(owner, callee, performing, ret)?;
            for argument in args {
                refuse_performed_call_scrutinees(owner, argument, performing, ret)?;
            }
            Ok(())
        }
        RuntimeExpr::Effect {
            capability, args, ..
        } => {
            if let Some(capability) = capability {
                refuse_performed_call_scrutinees(owner, &mut capability.value, performing, ret)?;
            }
            for argument in args {
                refuse_performed_call_scrutinees(owner, argument, performing, ret)?;
            }
            Ok(())
        }
        RuntimeExpr::Value(_)
        | RuntimeExpr::Var(_)
        | RuntimeExpr::DeclarationRef { .. }
        | RuntimeExpr::ImportedDeclarationRef { .. }
        | RuntimeExpr::Trap(_) => Ok(()),
    }
}

/// Lower the host root and the admitted recursive members it reaches, in the
/// order its references queue them. The performing set is the classification.
fn lower_host_closure(
    validated: checked_core::ValidatedCheckedCorePackage<'_>,
    requested_targets: &[StableSymbol],
    root: &StableSymbol,
    spine: &CheckedHostSpineV1,
    mut native_plans: Option<&mut NativeLoweringPlanCollector>,
) -> Result<
    (
        BTreeMap<StableSymbol, RuntimeDeclarationKind>,
        BTreeSet<StableSymbol>,
        BTreeSet<StableSymbol>,
    ),
    ErasureError,
> {
    let package = validated.package();
    let root_kind = lower_checked_host_root(
        validated,
        requested_targets,
        root,
        spine,
        native_plans.as_deref_mut(),
    )?;
    let admitted_refs = |kind: &RuntimeDeclarationKind| {
        runtime_declaration_refs_in_kind(kind)
            .into_iter()
            .filter_map(|reference| {
                requested_targets
                    .iter()
                    .find(|symbol| {
                        symbol.to_string() == reference
                            && emitted_member(&package.artifact.semantic, symbol)
                    })
                    .cloned()
            })
            .collect::<Vec<_>>()
    };
    // A lifted thunk body is a declaration of its own, so the calls its
    // thunk makes are reached through it rather than through its builder.
    let lifted_refs = |plans: Option<&NativeLoweringPlanCollector>, from: usize| {
        plans
            .map(|plans| {
                plans.lifted_thunks[from..]
                    .iter()
                    .flat_map(|(_, lifted)| admitted_refs(&lifted.kind))
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default()
    };
    let lifted_count = |plans: Option<&NativeLoweringPlanCollector>| {
        plans.map_or(0, |plans| plans.lifted_thunks.len())
    };
    let mut executable = BTreeSet::from([root.clone()]);
    let mut queue = admitted_refs(&root_kind);
    queue.extend(lifted_refs(native_plans.as_deref(), 0));
    let mut lifted_seen = lifted_count(native_plans.as_deref());
    let mut lowered = BTreeMap::from([(root.clone(), root_kind)]);
    let mut performing = BTreeSet::new();
    while let Some(symbol) = queue.pop() {
        if !executable.insert(symbol.clone()) {
            continue;
        }
        let lower_pure = |plans: Option<&mut NativeLoweringPlanCollector>| match plans {
            Some(plans) if plans.owner_has_computational_ih(&symbol) => {
                lower_symbol_with_plans(validated, requested_targets, &symbol, plans)
            }
            _ => lower_symbol(validated, requested_targets, &symbol),
        };
        // The host-member attempt runs against a trial copy of the plans: a
        // pure member is rejected only after its matches have consumed slot
        // templates and match ordinals, so the attempt commits on success and
        // the fallback lowers the member against the untouched plans.
        //
        // The attempt accepts a body that ends in a call of another member, whatever
        // that member answers. So the member's own answer decides whether it performs. A
        // function that does not recur is attempted only if its type says that it answers a
        // computation, as a kept procedure does.
        let mut trial = native_plans.as_deref().cloned();
        let semantic = &package.artifact.semantic;
        let attempted =
            !kept_function(semantic, &symbol) || kept_procedure(semantic, &symbol, spine)?;
        let attempt = attempted.then(|| {
            lower_checked_host_declaration(
                validated,
                requested_targets,
                &symbol,
                spine,
                trial.as_mut(),
            )
        });
        let declaration = match attempt {
            None => lower_pure(native_plans.as_deref_mut())?,
            Some(Ok((declaration, may_perform))) => {
                if let (Some(plans), Some(trial)) = (native_plans.as_deref_mut(), trial) {
                    *plans = trial;
                }
                if may_perform {
                    performing.insert(symbol.clone());
                }
                declaration
            }
            Some(Err(error))
                if matches!(
                    &error,
                    ErasureError::ExpressionLowering { lane, .. }
                        if *lane == "unrecognized_checked_host_computation"
                ) =>
            {
                // The attempt has already run `refuse_kept_host_formals` on
                // this body: the lane matched above is raised only while the
                // body is lowered, after that check.
                lower_pure(native_plans.as_deref_mut())?
            }
            Some(Err(error)) => return Err(error),
        };
        queue.extend(admitted_refs(&declaration.kind));
        queue.extend(lifted_refs(native_plans.as_deref(), lifted_seen));
        lifted_seen = lifted_count(native_plans.as_deref());
        lowered.insert(symbol, declaration.kind);
    }
    Ok((lowered, executable, performing))
}

fn runtime_declaration_refs_in_kind(kind: &RuntimeDeclarationKind) -> Vec<String> {
    let mut symbols = BTreeSet::new();
    if let RuntimeDeclarationKind::Transparent { body } = kind {
        collect_runtime_declaration_refs(body, &mut symbols);
    }
    symbols.into_iter().collect()
}

fn collect_runtime_declaration_refs(expr: &RuntimeExpr, output: &mut BTreeSet<String>) {
    match expr {
        RuntimeExpr::CheckedBracketFinalizer { body, .. }
        | RuntimeExpr::CheckedJoinSite { body, .. }
        | RuntimeExpr::CheckedSubcontinuationFrame { body, .. }
        | RuntimeExpr::CheckedRecursiveInvocation { body, .. }
        | RuntimeExpr::CheckedComputationalIHSlots { body, .. }
        | RuntimeExpr::CheckedComputationalIHInvocation { body, .. } => {
            collect_runtime_declaration_refs(body, output)
        }
        RuntimeExpr::DeclarationRef { symbol } => {
            output.insert(symbol.clone());
        }
        RuntimeExpr::PrimitiveCall { args, .. } | RuntimeExpr::Construct { args, .. } => {
            for arg in args {
                collect_runtime_declaration_refs(arg, output);
            }
        }
        RuntimeExpr::Let { value, body } => {
            collect_runtime_declaration_refs(value, output);
            collect_runtime_declaration_refs(body, output);
        }
        RuntimeExpr::If {
            scrutinee,
            then_expr,
            else_expr,
        } => {
            collect_runtime_declaration_refs(scrutinee, output);
            collect_runtime_declaration_refs(then_expr, output);
            collect_runtime_declaration_refs(else_expr, output);
        }
        RuntimeExpr::Match {
            scrutinee, cases, ..
        } => {
            collect_runtime_declaration_refs(scrutinee, output);
            for case in cases {
                collect_runtime_declaration_refs(&case.body, output);
            }
        }
        RuntimeExpr::ComputationalMatch {
            scrutinee, cases, ..
        } => {
            collect_runtime_declaration_refs(scrutinee, output);
            for case in cases {
                collect_runtime_declaration_refs(&case.body, output);
            }
        }
        RuntimeExpr::Record { fields } => {
            for (_, value) in fields {
                collect_runtime_declaration_refs(value, output);
            }
        }
        RuntimeExpr::Project { record, .. } => collect_runtime_declaration_refs(record, output),
        RuntimeExpr::Closure { body, .. } | RuntimeExpr::LexicalClosure { body, .. } => {
            collect_runtime_declaration_refs(body, output);
        }
        RuntimeExpr::Call { callee, args } => {
            collect_runtime_declaration_refs(callee, output);
            for arg in args {
                collect_runtime_declaration_refs(arg, output);
            }
        }
        RuntimeExpr::Effect {
            capability, args, ..
        } => {
            if let Some(capability) = capability {
                collect_runtime_declaration_refs(&capability.value, output);
            }
            for arg in args {
                collect_runtime_declaration_refs(arg, output);
            }
        }
        RuntimeExpr::Value(_)
        | RuntimeExpr::Var(_)
        | RuntimeExpr::ImportedDeclarationRef { .. }
        | RuntimeExpr::Trap(_) => {}
    }
}

/// Elaborator-private identities for the checked Program-I HostIO spine.
///
/// Values are resolved from the same live environment and stable-symbol table
/// as the entrypoint plan.  No source spelling is accepted at this boundary.
#[derive(Clone, Debug)]
#[cfg_attr(test, derive(PartialEq, Eq))]
pub(crate) struct CheckedHostSpineV1 {
    pub host_io: StableSymbol,
    pub ret: StableSymbol,
    pub vis: StableSymbol,
    pub in_l: StableSymbol,
    pub in_r: StableSymbol,
    pub fs_family: StableSymbol,
    pub console_family: StableSymbol,
    pub clock_family: StableSymbol,
    pub entropy_family: StableSymbol,
    pub capability: StableSymbol,
    pub result_err: StableSymbol,
    pub result_ok: StableSymbol,
    pub option_some: StableSymbol,
    pub option_none: StableSymbol,
    pub file_error: StableSymbol,
    pub file_operation_read: StableSymbol,
    pub file_operation_write: StableSymbol,
    pub file_operation_change_mode: StableSymbol,
    pub io_errors: Vec<StableSymbol>,
    pub resource_host_io: StableSymbol,
    pub resource_closed: StableSymbol,
    pub resource_malformed: StableSymbol,
    pub resource_right_not_held: StableSymbol,
    pub resource_release_failed: StableSymbol,
    pub resource_kind_mismatch: StableSymbol,
    pub resource_buffer_limit: StableSymbol,
    pub resource_allocation_failed: StableSymbol,
    pub resource_invalid_offset: StableSymbol,
    pub resource_invalid_bounds: StableSymbol,
    pub resource_no_progress: StableSymbol,
    pub resource_trace_identity: StableSymbol,
    pub nat_zero: StableSymbol,
    pub nat_suc: StableSymbol,
    pub private_buffer_span: StableSymbol,
    pub private_transfer_count: StableSymbol,
    pub read_some: StableSymbol,
    pub read_eof: StableSymbol,
    pub wrote: StableSymbol,
    pub mk_instant: StableSymbol,
    pub mk_monotonic_instant: StableSymbol,
    pub mk_deadline: StableSymbol,
    pub read_chunk: StableSymbol,
    pub read_result_eof: StableSymbol,
    pub unit: StableSymbol,
    pub bool_false: StableSymbol,
    pub bool_true: StableSymbol,
    /// Appended to the positional role record by ABI-A2 so every established
    /// field retains its index.
    pub file_operation_append: StableSymbol,
    pub file_operation_metadata: StableSymbol,
    pub file_metadata: StableSymbol,
    pub file_kind_file: StableSymbol,
    pub file_kind_directory: StableSymbol,
    pub file_kind_symlink: StableSymbol,
    pub file_kind_other: StableSymbol,
    pub file_kind_fifo: StableSymbol,
    pub file_kind_socket: StableSymbol,
    pub file_kind_block_device: StableSymbol,
    pub file_kind_char_device: StableSymbol,
    pub file_operation_rename: StableSymbol,
    /// ABI-A3 directory roles append without moving established indices.
    pub file_operation_read_directory: StableSymbol,
    pub file_operation_create_directory: StableSymbol,
    pub file_operation_remove_file: StableSymbol,
    pub file_operation_remove_directory: StableSymbol,
    pub dir_entry: StableSymbol,
    pub directory_entries: StableSymbol,
    pub directory_end: StableSymbol,
    /// ABI-S6 D4 appends without moving established positional roles.
    pub resource_mapping_limit: StableSymbol,
    /// ABI-S6 D5a appends the now-native Mapping kind role.
    /// PX10 checked resource kinds and typed wait constructors.
    pub px10_exit_symbols: [StableSymbol; 2],
    pub px11_address_symbols: [StableSymbol; 3],
    pub px11_datagram_symbols: [StableSymbol; 4],
    pub px12_readiness_symbols: [StableSymbol; 11],
    pub px12_nonblocking_symbols: [StableSymbol; 2],
    pub px12_signal_symbols: [StableSymbol; 5],
    /// The error `bytes_decode` returns.
    pub utf8_invalid: StableSymbol,
    pub file_operation_read_link: StableSymbol,
    /// The answers of the first three `System` operations (spec 38 §1.17).
    pub system_names: StableSymbol,
    pub system_processors: StableSymbol,
    pub process_identity: StableSymbol,
    pub file_operation_create_symbolic_link: StableSymbol,
    pub file_operation_create_hard_link: StableSymbol,
    pub file_operation_set_times: StableSymbol,
    pub file_operation_change_owner: StableSymbol,
    pub user_account: StableSymbol,
    pub group_account: StableSymbol,
    /// The answer of the directory bracket (spec 38 §1.14.3).
    pub private_directory_grant: StableSymbol,
    pub resource_kind_symbols: [StableSymbol; ken_host::RESOURCE_KIND_COUNT_V1],
    /// Checked constructor for the parent write end of child stdin. Both take
    /// constructors share ProcessTakePipe but have different source arities.
    pub process_take_pipe_write_constructor: StableSymbol,
    /// The checked constructor identity, independent of its host-op mapping.
    pub bracket_finalizer_constructor: Option<StableSymbol>,
    pub operations: BTreeMap<StableSymbol, ken_host::HostOpV1>,
}

/// `RT-DYNAMIC-ARM-SCALAR-MERGE` `D1b-role` — the COMPLETE checked-runtime role
/// record for one package, versioned and hash-covered.
///
/// **Why this exists.** Runtime assigns special meaning to a fixed set of
/// constructor identities (`NativeProcessSymbols`). On the process-starter path
/// that population is assembled from two sources — the host spine and the
/// native entrypoint plan — so a generic package emission, which builds no
/// plan, materialized no role table at all and Runtime silently fell back to
/// `legacy_prelude()`. That fallback spells `ctor:prelude::Nat::{Zero,Suc}`,
/// which does not match a package-qualified `Nat`, so its Peano fold never
/// engaged.
///
/// ⛔ **Both halves are required.** A spine-only record reproduces the same
/// defect at the first entry-plan role, which is why the six plan-sourced roles
/// are resolved here through the same stable-symbol table rather than read from
/// the starter-only plan. The plan is neither consulted nor persisted.
///
/// Every value is resolved from the live environment through the exact
/// `stable_symbols_for_env` table. No source spelling, suffix, package-name
/// reconstruction, or structural inference is accepted at this boundary.
#[derive(Clone, Debug)]
pub(crate) struct CheckedRuntimeSymbolsV1 {
    /// The host-spine half: Bool, Nat, Unit, Result/Option, file and resource
    /// roles.
    pub spine: CheckedHostSpineV1,
    /// The six roles the starter path takes from the entrypoint plan, resolved
    /// here through the stable-symbol table so a generic package carries them.
    pub process_input: StableSymbol,
    pub list_nil: StableSymbol,
    pub list_cons: StableSymbol,
    pub prod: StableSymbol,
    pub exit_success: StableSymbol,
    pub exit_failure: StableSymbol,
}

/// `RT-DYNAMIC-ARM-SCALAR-MERGE` `D1b-role-c1` — the pre-source trusted-base
/// roster, as emitted.
///
/// This is the **provenance** record. It answers one question that no amount of
/// inspection of a finished package can otherwise answer: *was this target
/// already trusted before the package's own source was elaborated?* The roster
/// is captured at the end of prelude registration and projected through the
/// package's own stable-symbol table, so a postulate the source introduces is
/// necessarily absent from it — whatever identity, namespace, or spelling the
/// source gives that postulate.
#[derive(Clone, Debug)]
pub(crate) struct CheckedNativeTrustedBaseV1 {
    pub targets: std::collections::BTreeSet<StableSymbol>,
}

#[derive(Clone)]
pub(crate) struct CheckedJoinAnswerSymbols {
    pub int: StableSymbol,
    pub bool_: StableSymbol,
    pub structural_nat: StableSymbol,
    pub exit_code: StableSymbol,
}

/// Kernel-typed authority for one complete same-SCC recursive application.
/// Produced before erasure; consumed exactly once when lowering the matching
/// maximal checked application spine.
#[derive(Clone)]
pub(crate) struct CheckedRecursiveInvocationSeed {
    pub call_template_id: u64,
    pub owner: StableSymbol,
    /// The recursive `const` head's id in the owner's checked body preorder;
    /// erasure finds this seed by the same id on the decoded call view.
    pub checked_node_id: u32,
    pub callee: StableSymbol,
    pub level_instantiation: Vec<Vec<u8>>,
    pub recursion_group: StableSymbol,
    pub scc_index: u64,
    pub admission: u8,
    pub arity: usize,
    /// Outer to inner: which fresh eta binders have no runtime operand.
    pub eta_erased_parameters: Vec<bool>,
    pub local_telescope: Vec<ken_runtime::CheckedAnswerInterfaceV1>,
    pub result_endpoint: RecursiveResultEndpoint,
}

/// A recursive call's checked result, as the shared callee endpoint sees it.
/// The bytes are reachable only through `OwnerRelative`, so a consumer cannot
/// read an endpoint without handling the call-local case.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum RecursiveResultEndpoint {
    /// Result normalized, absence-checked, and shifted by -k onto the owner's
    /// parameter telescope (k = |call_context| - owner_parameter_depth).
    OwnerRelative(ken_runtime::CheckedAnswerInterfaceV1),
    /// The normalized result mentions one of the k call-local binders.
    CallLocal,
}

struct RecursiveInvocationOccurrence {
    call_template_id: u64,
    path: Vec<u64>,
    eta_erased_parameters: Vec<bool>,
}

impl RecursiveInvocationOccurrence {
    fn lower(self, callee: RuntimeExpr, args: Vec<RuntimeExpr>, runtime_depth: usize) -> RuntimeExpr {
        let runtime_arity = self
            .eta_erased_parameters
            .iter()
            .filter(|&&erased| !erased)
            .count();
        let args = if runtime_arity == 0 {
            args
        } else {
            args.into_iter()
                .map(|arg| shift_runtime_vars(arg, runtime_arity as u32, 0))
                .chain((0..runtime_arity).rev().map(|index| RuntimeExpr::Var(index as u32)))
                .collect()
        };
        let mut body = RuntimeExpr::CheckedRecursiveInvocation {
            call_template_id: self.call_template_id,
            checked_occurrence_path: self.path,
            body: Box::new(RuntimeExpr::Call {
                callee: Box::new(callee),
                args,
            }),
        };
        // Ordinary lambdas bind one parameter at a time. Build inside-out so
        // each wrapper captures the surrounding variables and outer parameters.
        let mut depth = runtime_depth + runtime_arity;
        for erased in self.eta_erased_parameters.into_iter().rev() {
            depth -= usize::from(!erased);
            body = RuntimeExpr::LexicalClosure {
                captures: (0..depth).map(|index| RuntimeExpr::Var(index as u32)).collect(),
                params: if erased {
                    Vec::new()
                } else {
                    vec!["arg0".to_string()]
                },
                body: Box::new(body),
            };
        }
        body
    }
}

#[derive(Clone, Debug)]
pub(crate) struct CheckedComputationalIHSlotSeed {
    pub slot_template_id: u64,
    pub owner: StableSymbol,
    /// The match's place in the checked count, which the plan states. Erasure
    /// does not look it up: the count and the lowering differ in order.
    pub match_ordinal: u64,
    /// The match's id in the owner's checked body preorder; erasure finds this
    /// seed by the same id on the decoded match.
    pub checked_node_id: u32,
    pub branch_ordinal: usize,
    pub constructor: StableSymbol,
    pub recursive_position: usize,
    pub method_binder_ordinal: usize,
    /// Which child of a pair the slot is for, among those that share the binder.
    pub child: usize,
    pub target: ken_runtime::CheckedComputationalIHSlotTarget,
    pub local_telescope: Vec<ken_runtime::CheckedAnswerInterfaceV1>,
    pub ih_interface: ken_runtime::CheckedAnswerInterfaceV1,
}

/// Slot seeds by owner, checked match node, branch, method binder and child.
type ComputationalIHSlotSeeds =
    BTreeMap<(StableSymbol, u32, usize, usize, usize), CheckedComputationalIHSlotSeed>;

fn match_node_id(
    owner: &StableSymbol,
    view: &checked_core::CheckedCoreMatchView,
    lane: &'static str,
) -> Result<u32, ErasureError> {
    view.checked_node_id.ok_or_else(|| {
        expression_lowering_error(owner, lane, "a computational match has no checked node id")
    })
}

/// The slots that each fold of `body` finds, by the fold's checked node, when the folds
/// ask from the first on or from the last on. An error if a slot is left over.
#[cfg(test)]
pub(crate) fn slots_found_by_matches(
    owner: &StableSymbol,
    body: &CheckedCoreBodyTerm,
    seeds: Vec<CheckedComputationalIHSlotSeed>,
    last_first: bool,
) -> Result<BTreeMap<u32, BTreeSet<u64>>, ErasureError> {
    let mut folds = Vec::new();
    try_walk_checked_body(body, 0, &mut |term, _| {
        if let CheckedCoreBodyTerm::Match(view) = term {
            if match_uses_computational_recursive_hypothesis(view, owner)? {
                folds.push(view.clone());
            }
        }
        Ok::<_, ErasureError>(())
    })?;
    if last_first {
        folds.reverse();
    }
    let mut plans = NativeLoweringPlanCollector::new(None, Vec::new(), seeds, Vec::new());
    let mut found = BTreeMap::new();
    for (index, view) in (0..).zip(&folds) {
        let slots = plans.consume_computational_ih_slots(owner, view, &[index], index)?;
        let node = match_node_id(owner, view, "checked_computational_ih_slot_missing")?;
        let slots: BTreeSet<_> = slots.into_iter().flatten().map(|(slot, _)| slot).collect();
        if !slots.is_empty() {
            found.insert(node, slots);
        }
    }
    plans.validate_total_computational_ih_seed_consumption()?;
    Ok(found)
}

#[derive(Clone)]
pub(crate) struct CheckedComputationalIHCallSeed {
    pub call_template_id: u64,
    pub owner: StableSymbol,
    pub slot_template_id: u64,
    /// The IH variable head's id in the owner's checked body preorder;
    /// erasure finds this seed by the same id on the decoded variable.
    pub checked_node_id: u32,
    pub arity: usize,
    pub local_telescope: Vec<ken_runtime::CheckedAnswerInterfaceV1>,
    pub result_interface: ken_runtime::CheckedAnswerInterfaceV1,
}

#[derive(Clone)]
struct NativeJoinPlanCollector {
    answer_symbols: CheckedJoinAnswerSymbols,
    next_site_id: u64,
    sites: Vec<ken_runtime::NativeJoinPlanSiteV1>,
}

#[derive(Clone)]
struct PendingBracketMark {
    region: NormalizedBracketRegion,
    role: ken_runtime::CheckedBracketMarkRole,
    constructor: StableSymbol,
    finalizer_path: Vec<usize>,
}

#[derive(Clone)]
struct BoundBracketMark {
    marker: ken_runtime::CheckedBracketRegionMarker,
    constructor: StableSymbol,
}

/// The single pre-lowering classification of emitted recursive members.
#[derive(Clone)]
struct PerformedMemberAuthority {
    members: BTreeSet<StableSymbol>,
    ret: StableSymbol,
}

/// A declaration as the plan names it, and a checked path in it.
type PlannedPlace = (String, Vec<u64>);

#[derive(Clone)]
struct NativeLoweringPlanCollector {
    performed_members: Option<PerformedMemberAuthority>,
    /// Set for the one term lowered next, when it ends the continuation of a
    /// host operation lowered as data. See [`refuse_host_call_as_data`].
    ends_host_continuation: bool,
    /// Set for the one term lowered next, when it is a computation that is
    /// performed where it stands: the scrutinee of a bind that is itself
    /// performed there, and the continuation of a host operation, which runs
    /// when the operation is performed. Let bodies, match arms and a bind's Ret
    /// case hand it on. Only at such a place may the body route perform a bind.
    /// Anywhere else a bind is a value that the program may keep, drop or use
    /// twice.
    performed_here: bool,
    /// While the continuation of a host operation stored as data is lowered. A
    /// region performed there runs outside the step that its own steps answer to.
    in_stored_continuation: bool,
    /// Whether the computation lowered so far answers somewhere with the value of
    /// a `Ret` whose constructor was left out. That is right for a body that
    /// performs. An argument is a value and has to keep the constructor, so
    /// [`lower_host_member_argument`] asks this for each argument on its own.
    left_out_ret: bool,
    /// The binds that rule two performed. The value of such a bind lies below its
    /// path in one direction and its Ret arm in another.
    performed_splits: BTreeSet<PlannedPlace>,
    /// The binds that rule two leaves as data although it could perform them. See
    /// [`Self::performed_split_around_roots`].
    splits_left_as_data: BTreeSet<PlannedPlace>,
    host_scrutinee_spine: Option<CheckedHostSpineV1>,
    host_answer_family: Option<StableSymbol>,
    /// The host spine while a HostIO root is lowered. Arity-0 HostIO formals
    /// of admitted recursive members take the thunk convention only then.
    host_thunk_spine: Option<HostThunkConvention>,
    /// While a fresh thunk body is lowered: the lifted declaration that
    /// physically holds it. Plan rows emitted for that body name it, while
    /// every checked lookup stays keyed on the member whose checked body the
    /// thunk is.
    lift_declaration: Option<StableSymbol>,
    /// Lifted thunk bodies in lowering order, admitted to the program's
    /// declarations after assembly by `admit_lifted_thunk_declaration`.
    lifted_thunks: Vec<(StableSymbol, RuntimeDeclaration)>,
    joins: Option<NativeJoinPlanCollector>,
    oriented: OrientedSubcontinuationPlanCollector,
    bracket_constructor: Option<StableSymbol>,
    pending_brackets: BTreeMap<(StableSymbol, u32), PendingBracketMark>,
    consumed_brackets: BTreeMap<(StableSymbol, u32), BoundBracketMark>,
    /// Finalizer key -> its region's Acquire key, both by checked identity
    /// `(owner, checked Constructor node id)`. Written once by
    /// `with_bracket_regions` and never changed by consumption, unlike
    /// `pending_brackets`, so a reroute gate that reads it decides the same
    /// way in both erasure passes and at any point in a pass.
    bracket_acquire_of: BTreeMap<(StableSymbol, u32), (StableSymbol, u32)>,
    recursive_invocations: BTreeMap<(StableSymbol, u32), CheckedRecursiveInvocationSeed>,
    consumed_recursive_invocations: BTreeSet<u64>,
    pending_recursive_calls: Vec<(CheckedRecursiveInvocationSeed, Vec<u64>, Option<u64>)>,
    computational_ih_slots: ComputationalIHSlotSeeds,
    computational_ih_calls: BTreeMap<(StableSymbol, u32), CheckedComputationalIHCallSeed>,
    consumed_computational_ih_slots: BTreeSet<u64>,
    consumed_computational_ih_calls: BTreeSet<u64>,
    pending_computational_ih_slots: Vec<(CheckedComputationalIHSlotSeed, Vec<u64>, u64)>,
    pending_computational_ih_calls: Vec<(
        CheckedComputationalIHCallSeed,
        Vec<u64>,
        Option<u64>,
        ComputationalIHConsumptionRoute,
    )>,
}

/// **`D7` checkpoint `1b` -- the CLOSED set of erasure routes that can consume
/// a checked computational IH application, and the SOLE authority for how many
/// operands each of them injects.**
///
/// ⭐⭐ **Two distinct lawful coordinates meet here, and collapsing them into
/// one number is the defect `1b` removes.**
///
/// | coordinate | what it counts | who owns it |
/// |---|---|---|
/// | source occurrence arity | the operands the checked application actually wrote | the checked seed, `CheckedComputationalIHCallSeed::arity` |
/// | complete emitted arity | the operands the emitted `RuntimeExpr::Call` carries | the consuming route |
///
/// The two differ exactly when a route **appends** an operand the source never
/// wrote. Precisely one route does: the Host-`Vis` continuation, which pushes
/// the host result as `RuntimeExpr::Var(0)`.
///
/// ⛔ **The delta is not a number a caller may supply.** An unconstrained
/// `usize` parameter is the same defect facing the other way: it happens to be
/// `1` on the measured path and nothing makes it wrong anywhere else. The delta
/// is a *property of the route*, so the route is what travels, and adding a
/// fourth route is a compile error in [`Self::injected_operands`] rather than a
/// silent zero.
///
/// ⛔ **The seed's own `arity` may NOT absorb the injected operand.** A nullary
/// force reaches the non-injecting routes too, where the source count and the
/// head's Pi telescope legitimately differ; moving the correction into the
/// producer therefore shifts applications that inject nothing. Measured: it
/// takes the five `fs_*` parity rows off their exact framed base refusal and
/// onto a stale-binding error.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ComputationalIHConsumptionRoute {
    /// `lower_body_term_with_plans` -- an ordinary erased application, which
    /// emits exactly the operands the source wrote.
    OrdinaryApplication,
    /// The head of `lower_checked_host_computation` -- a checked IH application
    /// standing as the whole host computation. It completes no `Vis`
    /// continuation, so it injects nothing either.
    CheckedHostComputationTail,
    /// The `Vis` continuation in `lower_checked_host_computation` -- the one
    /// route that appends the host result.
    CheckedHostVisContinuation,
}

impl ComputationalIHConsumptionRoute {
    /// The closed Runtime-IR shape consumed by native lowering's static
    /// checked-IH dispatcher.
    fn runtime_kind(self) -> ken_runtime::CheckedComputationalIHInvocationKind {
        match self {
            Self::OrdinaryApplication => {
                ken_runtime::CheckedComputationalIHInvocationKind::OrdinaryApplication
            }
            Self::CheckedHostComputationTail => {
                ken_runtime::CheckedComputationalIHInvocationKind::CheckedHostComputationTail
            }
            Self::CheckedHostVisContinuation => {
                ken_runtime::CheckedComputationalIHInvocationKind::CheckedHostVisContinuation
            }
        }
    }

    /// How many operands this route APPENDS that the source application never
    /// wrote.
    ///
    /// ⭐ The three arms are spelled separately rather than folded into one
    /// `0 => ..` pattern: each route's answer is its own decision, and a future
    /// injecting route must be able to change exactly one of them.
    fn injected_operands(self) -> u64 {
        // The `cfg(test)` mutation below corrupts ONLY the number the template
        // is built from. The Host-`Vis` emitter still appends exactly one
        // `Var(0)`, so under either mutation the template and the emitted call
        // disagree -- which is the condition the Runtime marker gate exists to
        // refuse, and the condition the controls drive it with.
        #[cfg(test)]
        if matches!(self, Self::CheckedHostVisContinuation) {
            match HOST_VIS_INJECTION_MUTATION.with(std::cell::Cell::get) {
                HostVisInjectionMutation::None => {}
                HostVisInjectionMutation::OmitInjectedResult => return 0,
                HostVisInjectionMutation::DoubleCountInjectedResult => return 2,
            }
        }
        match self {
            Self::OrdinaryApplication => 0,
            Self::CheckedHostComputationTail => 0,
            Self::CheckedHostVisContinuation => 1,
        }
    }
}

/// The COMPLETE emitted application's operand count: the source occurrence's
/// own binding count plus exactly what its consuming route injects.
///
/// ⛔ Both steps are checked. No target Ken builds for has a `usize` wider than
/// `u64`, but the conversion is exactly where that assumption would live, so it
/// is stated rather than left implicit; and the addition cannot wrap into a
/// small arity that the marker gate would then happily accept.
fn complete_emitted_arity(
    source_arity: usize,
    route: ComputationalIHConsumptionRoute,
) -> Option<u64> {
    u64::try_from(source_arity)
        .ok()?
        .checked_add(route.injected_operands())
}

/// **`cfg(test)`-only corruption of the Host-`Vis` route's injected-operand
/// count.** Its whole purpose is to make the template disagree with the
/// application the same route emits, so that the disagreement can be driven
/// into the real Runtime marker gate rather than asserted arithmetically here.
#[cfg(test)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum HostVisInjectionMutation {
    None,
    OmitInjectedResult,
    DoubleCountInjectedResult,
}

#[cfg(test)]
thread_local! {
    static HOST_VIS_INJECTION_MUTATION: std::cell::Cell<HostVisInjectionMutation> =
        const { std::cell::Cell::new(HostVisInjectionMutation::None) };
}

/// Run `body` with the Host-`Vis` injected-operand count mutated, then clear it.
///
/// ⛔ There is deliberately no restore-on-unwind guard. A panic inside the scope
/// means the fixture itself failed, and the test binary is going down with it;
/// catching the unwind here would only let a broken fixture look tidy. Rust runs
/// each test in its own thread, and the cell is thread-local, so a panicking row
/// cannot leak the mutation into a sibling row.
#[cfg(test)]
fn with_host_vis_injection_mutation<R>(
    mutation: HostVisInjectionMutation,
    body: impl FnOnce() -> R,
) -> R {
    HOST_VIS_INJECTION_MUTATION.with(|cell| cell.set(mutation));
    let result = body();
    HOST_VIS_INJECTION_MUTATION.with(|cell| cell.set(HostVisInjectionMutation::None));
    result
}

impl NativeLoweringPlanCollector {
    /// The physical declaration that holds code lowered for `owner` now: the
    /// lifted thunk declaration while a fresh thunk body is lowered, else
    /// `owner` itself.
    fn plan_declaration(&self, owner: &StableSymbol) -> StableSymbol {
        self.lift_declaration.clone().unwrap_or_else(|| owner.clone())
    }
}

impl NativeLoweringPlanCollector {
    fn new(
        answer_symbols: Option<CheckedJoinAnswerSymbols>,
        recursive_invocations: Vec<CheckedRecursiveInvocationSeed>,
        computational_ih_slots: Vec<CheckedComputationalIHSlotSeed>,
        computational_ih_calls: Vec<CheckedComputationalIHCallSeed>,
    ) -> Self {
        let recursive_invocations = recursive_invocations
            .into_iter()
            .map(|seed| ((seed.owner.clone(), seed.checked_node_id), seed))
            .collect();
        let computational_ih_slots = computational_ih_slots
            .into_iter()
            .map(|seed| {
                (
                    (
                        seed.owner.clone(),
                        seed.checked_node_id,
                        seed.branch_ordinal,
                        seed.method_binder_ordinal,
                        seed.child,
                    ),
                    seed,
                )
            })
            .collect();
        let computational_ih_calls = computational_ih_calls
            .into_iter()
            .map(|seed| ((seed.owner.clone(), seed.checked_node_id), seed))
            .collect();
        Self {
            performed_members: None,
            ends_host_continuation: false,
            performed_here: false,
            in_stored_continuation: false,
            left_out_ret: false,
            performed_splits: BTreeSet::new(),
            splits_left_as_data: BTreeSet::new(),
            host_scrutinee_spine: None,
            host_answer_family: None,
            host_thunk_spine: None,
            lift_declaration: None,
            lifted_thunks: Vec::new(),
            joins: answer_symbols.map(NativeJoinPlanCollector::new),
            oriented: OrientedSubcontinuationPlanCollector::default(),
            bracket_constructor: None,
            pending_brackets: BTreeMap::new(),
            consumed_brackets: BTreeMap::new(),
            bracket_acquire_of: BTreeMap::new(),
            recursive_invocations,
            consumed_recursive_invocations: BTreeSet::new(),
            pending_recursive_calls: Vec::new(),
            computational_ih_slots,
            computational_ih_calls,
            consumed_computational_ih_slots: BTreeSet::new(),
            consumed_computational_ih_calls: BTreeSet::new(),
            pending_computational_ih_slots: Vec::new(),
            pending_computational_ih_calls: Vec::new(),
        }
    }

    fn with_bracket_regions(
        mut self,
        constructor: StableSymbol,
        regions: Vec<NormalizedBracketRegion>,
    ) -> Result<Self, ErasureError> {
        self.bracket_constructor = Some(constructor.clone());
        let mut region_keys = BTreeSet::new();
        for region in regions {
            if region.finalizer_paths.is_empty()
                || region.finalizer_constructor_node_ids.len() != region.finalizer_paths.len()
            {
                return Err(expression_lowering_error(
                    &region.owner,
                    "checked_bracket_region_finalizer_count",
                    "bracket region has no static finalizer Constructor",
                ));
            }
            if !region_keys.insert((region.owner.clone(), region.ok_resource_binder_path.clone())) {
                return Err(expression_lowering_error(
                    &region.owner,
                    "checked_bracket_region_duplicate_source",
                    "two bracket regions name the same Ok binder",
                ));
            }
            let acquire = PendingBracketMark {
                region: region.clone(),
                role: ken_runtime::CheckedBracketMarkRole::Acquire,
                constructor: region.acquire_constructor.clone(),
                finalizer_path: region.finalizer_paths[0].clone(),
            };
            let key = (region.owner.clone(), region.acquire_constructor_node_id);
            let acquire_key = key.clone();
            if self.pending_brackets.insert(key, acquire).is_some() {
                return Err(expression_lowering_error(
                    &region.owner,
                    "checked_bracket_acquire_duplicate",
                    "two bracket regions name the same checked acquire Constructor node",
                ));
            }
            for (node_id, path) in region
                .finalizer_constructor_node_ids
                .iter()
                .copied()
                .zip(&region.finalizer_paths)
            {
                let key = (region.owner.clone(), node_id);
                self.bracket_acquire_of.insert(key.clone(), acquire_key.clone());
                let finalizer = PendingBracketMark {
                    region: region.clone(),
                    role: ken_runtime::CheckedBracketMarkRole::Finalizer,
                    constructor: constructor.clone(),
                    finalizer_path: path.clone(),
                };
                if self.pending_brackets.insert(key, finalizer).is_some() {
                    return Err(expression_lowering_error(
                        &region.owner,
                        "checked_bracket_region_duplicate_source",
                        "two bracket marks name the same checked Constructor node",
                    ));
                }
            }
        }
        Ok(self)
    }

    /// True iff `term` holds a registered Finalizer for `owner` whose
    /// region's Acquire node is not also in `term`: lowering it in
    /// direct style would split that region, sending its release to the
    /// static Effect route while its acquire stays outside.
    fn splits_region(
        &self,
        owner: &StableSymbol,
        term: &CheckedCoreBodyTerm,
    ) -> bool {
        if self.bracket_acquire_of.is_empty() {
            return false;
        }
        let mut nodes = BTreeSet::new();
        checked_subterm_any(term, &mut |subterm| {
            if let CheckedCoreBodyTerm::ConstructorReference(constructor) = subterm {
                if let Some(node_id) = constructor.checked_node_id {
                    nodes.insert((owner.clone(), node_id));
                }
            }
            false
        });
        nodes.iter().any(|node| {
            self.bracket_acquire_of
                .get(node)
                .is_some_and(|acquire| !nodes.contains(acquire))
        })
    }

    /// True iff lowering the host computation `term` in direct style reaches
    /// a registered Finalizer: the static Effect route refuses one. Follows
    /// the places that lowering goes on to: a `let`'s body, a `Vis`'s
    /// continuation and a match's arms. A match's own scrutinee chooses its
    /// route itself and is not followed, except in a left-nested bind, which
    /// lowers it in direct style.
    fn ends_in_a_release(
        &self,
        owner: &StableSymbol,
        term: &CheckedCoreBodyTerm,
        spine: &CheckedHostSpineV1,
    ) -> bool {
        match term {
            CheckedCoreBodyTerm::Lambda { body, .. } | CheckedCoreBodyTerm::Let { body, .. } => {
                self.ends_in_a_release(owner, body, spine)
            }
            CheckedCoreBodyTerm::Match(view) => {
                view.branches
                    .iter()
                    .any(|branch| self.ends_in_a_release(owner, &branch.method, spine))
                    || direct_left_nested_bind_ret(view, owner, spine, self).is_some()
                        && self.ends_in_a_release(owner, &view.scrutinee, spine)
            }
            _ => {
                let Some((constructor, args)) = constructor_application_spine(term) else {
                    return false;
                };
                let (true, [.., operation, continuation]) =
                    (constructor.symbol == spine.vis, args.as_slice())
                else {
                    return false;
                };
                checked_subterm_any(operation, &mut |subterm| {
                    matches!(subterm, CheckedCoreBodyTerm::ConstructorReference(constructor)
                        if constructor.checked_node_id.is_some_and(|node_id| {
                            self.bracket_acquire_of.contains_key(&(owner.clone(), node_id))
                        }))
                }) || self.ends_in_a_release(owner, continuation, spine)
            }
        }
    }

    fn consume_bracket_constructor(
        &mut self,
        owner: &StableSymbol,
        constructor: &checked_core::CheckedCoreConstructorView,
    ) -> Result<Option<ken_runtime::CheckedBracketRegionMarker>, ErasureError> {
        let Some(node_id) = constructor.checked_node_id else {
            if self.bracket_constructor.as_ref() == Some(&constructor.symbol) {
                return Err(expression_lowering_error(
                    owner,
                    "checked_bracket_marker_missing_node_id",
                    "private bracket Constructor has no checked preorder node id",
                ));
            }
            return Ok(None);
        };
        let key = (owner.clone(), node_id);
        if let Some(bound) = self.consumed_brackets.get(&key) {
            let lane = match bound.marker.role {
                ken_runtime::CheckedBracketMarkRole::Acquire => "checked_bracket_acquire_duplicate",
                ken_runtime::CheckedBracketMarkRole::Finalizer => "checked_bracket_marker_duplicate",
            };
            return Err(expression_lowering_error(
                owner,
                lane,
                format!("checked bracket Constructor node {node_id} was lowered twice"),
            ));
        }
        if let Some(pending) = self.pending_brackets.get(&key) {
            if constructor.symbol != pending.constructor {
                let lane = match pending.role {
                    ken_runtime::CheckedBracketMarkRole::Acquire => {
                        "checked_bracket_acquire_wrong_constructor"
                    }
                    ken_runtime::CheckedBracketMarkRole::Finalizer => {
                        "checked_bracket_marker_wrong_constructor"
                    }
                };
                return Err(expression_lowering_error(
                    owner,
                    lane,
                    format!("checked bracket node {node_id} has a different checked constructor"),
                ));
            }
            let pending = self.pending_brackets.remove(&key).expect("key was checked");
            let marker = ken_runtime::CheckedBracketRegionMarker {
                owner: owner.to_string(),
                role: pending.role,
                constructor_node_id: node_id,
                acquire_vis_path: pending.region.acquire_vis_path,
                acquire_response_binder_path: pending.region.acquire_response_binder_path,
                ok_resource_binder_path: pending.region.ok_resource_binder_path,
                finalizer_path: pending.finalizer_path,
            };
            self.consumed_brackets.insert(
                key,
                BoundBracketMark { marker: marker.clone(), constructor: pending.constructor },
            );
            return Ok(Some(marker));
        }
        if self.bracket_constructor.as_ref() == Some(&constructor.symbol) {
            return Err(expression_lowering_error(
                owner,
                "checked_bracket_marker_without_region",
                format!("private bracket Constructor node {node_id} has no checked region"),
            ));
        }
        Ok(None)
    }

    fn validate_bracket_regions_bound(&self, root: &StableSymbol) -> Result<(), ErasureError> {
        if let Some(((owner, node_id), _)) = self.pending_brackets.iter().find(|(_, pending)| {
            pending.role == ken_runtime::CheckedBracketMarkRole::Acquire
        }) {
            return Err(expression_lowering_error(
                root,
                "checked_bracket_acquire_without_marker",
                format!("region {owner} at acquire Constructor node {node_id} has no Runtime mark"),
            ));
        }
        if let Some(((owner, node_id), _)) = self.pending_brackets.iter().next() {
            return Err(expression_lowering_error(
                root,
                "checked_bracket_region_without_marker",
                format!("region {owner} at finalizer Constructor node {node_id} has no Runtime marker"),
            ));
        }
        Ok(())
    }

    fn finish(
        self,
    ) -> Result<
        (
            ken_runtime::NativeJoinPlanV1,
            ken_runtime::OrientedSubcontinuationPlanV1,
        ),
        ErasureError,
    > {
        Ok((
            self.joins.map_or_else(
                || NativeJoinPlanV1 {
                    representation_rule_version: NativeJoinPlanV1::REPRESENTATION_RULE_VERSION,
                    sites: Vec::new(),
                },
                NativeJoinPlanCollector::finish,
            ),
            self.oriented.finish(
                self.recursive_invocations,
                self.consumed_recursive_invocations,
                self.pending_recursive_calls,
                self.computational_ih_slots,
                self.computational_ih_calls,
                self.consumed_computational_ih_slots,
                self.consumed_computational_ih_calls,
                self.pending_computational_ih_slots,
                self.pending_computational_ih_calls,
            )?,
        ))
    }

    fn planned_place(&self, owner: &StableSymbol, path: &[u64]) -> PlannedPlace {
        (self.plan_declaration(owner).to_string(), path.to_vec())
    }

    /// An invocation of a recursively called declaration may not run two root
    /// oriented matches: `finish` refuses two that are not in different branches
    /// of one match. If a performed bind around both stays data, its own match is
    /// the one root above them. For each such pair this looks at the nearest one,
    /// which may have a root in its value and one in its Ret arm, or both in one
    /// of these; the outermost of all is the answer.
    fn performed_split_around_roots(&self) -> Option<PlannedPlace> {
        let called = self
            .pending_recursive_calls
            .iter()
            .map(|(seed, _, _)| seed.callee.to_string())
            .collect::<BTreeSet<_>>();
        let mut found: Option<PlannedPlace> = None;
        for callee in called {
            let roots = self
                .oriented
                .frames
                .iter()
                .filter(|frame| {
                    frame.declaration == callee
                        && frame.control_witness
                            == ken_runtime::OrientedControlWitnessV1::DistinguishedRoot
                })
                .map(|frame| &frame.checked_occurrence_path)
                .collect::<Vec<_>>();
            for (index, first) in roots.iter().enumerate() {
                for second in &roots[index + 1..] {
                    if self.oriented.in_different_branches(&callee, first, second) {
                        continue;
                    }
                    let nearest = (0..=shared_beginning(first, second))
                        .rev()
                        .map(|length| (callee.clone(), first[..length].to_vec()))
                        .find(|place| self.performed_splits.contains(place));
                    if let Some(place) = nearest {
                        let outer = |(_, path): &PlannedPlace| place.1.len() < path.len();
                        if found.as_ref().is_none_or(outer) {
                            found = Some(place);
                        }
                    }
                }
            }
        }
        found
    }

    fn owner_has_computational_ih(&self, owner: &StableSymbol) -> bool {
        self.computational_ih_slots
            .values()
            .any(|slot| slot.owner == *owner)
            || self
                .computational_ih_calls
                .values()
                .any(|call| call.owner == *owner)
    }

    fn validate_total_computational_ih_seed_consumption(&self) -> Result<(), ErasureError> {
        if self.computational_ih_slots.len() != self.consumed_computational_ih_slots.len() {
            let seed = self
                .computational_ih_slots
                .values()
                .find(|seed| {
                    !self
                        .consumed_computational_ih_slots
                        .contains(&seed.slot_template_id)
                })
                .or_else(|| self.computational_ih_slots.values().next())
                .expect("a slot-count mismatch has at least one supplied slot");
            return Err(expression_lowering_error(
                &seed.owner,
                "checked_computational_ih_slot_unconsumed",
                "not every supplied computational IH slot template was consumed exactly once",
            ));
        }
        if self.computational_ih_calls.len() != self.consumed_computational_ih_calls.len() {
            let seed = self
                .computational_ih_calls
                .values()
                .find(|seed| {
                    !self
                        .consumed_computational_ih_calls
                        .contains(&seed.call_template_id)
                })
                .or_else(|| self.computational_ih_calls.values().next())
                .expect("a call-count mismatch has at least one supplied call");
            return Err(expression_lowering_error(
                &seed.owner,
                "checked_computational_ih_call_unconsumed",
                "not every supplied computational IH call template was consumed exactly once",
            ));
        }
        Ok(())
    }

    /// How many eta binders the checked recursive application at `view` is
    /// short of saturation, erased binders included.
    fn recursive_invocation_eta_arity(
        &self,
        owner: &StableSymbol,
        view: &checked_core::CheckedCoreRecursiveCallView,
    ) -> Option<usize> {
        let node_id = view.checked_node_id?;
        self.recursive_invocations
            .get(&(owner.clone(), node_id))
            .map(|seed| seed.eta_erased_parameters.len())
    }

    fn consume_recursive_invocation(
        &mut self,
        owner: &StableSymbol,
        view: &checked_core::CheckedCoreRecursiveCallView,
        arity: usize,
        occurrence_path: &[u64],
        parent_frame: Option<u64>,
    ) -> Result<RecursiveInvocationOccurrence, ErasureError> {
        // Bind by the call's checked node, never by lowering order: erasure's
        // arms and routes visit application operands in different orders.
        let missing = |node: Option<u32>| {
            expression_lowering_error(
                owner,
                "checked_recursive_invocation_missing",
                format!(
                    "complete recursive application at checked node {node:?} of {owner:?} has no checked template"
                ),
            )
        };
        let node_id = view.checked_node_id.ok_or_else(|| missing(None))?;
        let seed = self
            .recursive_invocations
            .get(&(owner.clone(), node_id))
            .cloned()
            .ok_or_else(|| missing(Some(node_id)))?;
        if seed.callee != view.symbol
            || seed.recursion_group != view.group_symbol
            || seed.scc_index != view.scc_index as u64
            || seed.arity.checked_sub(seed.eta_erased_parameters.len()) != Some(arity)
        {
            return Err(expression_lowering_error(
                owner,
                "checked_recursive_invocation_mismatch",
                "recursive application template callee/group/SCC/arity binding is stale",
            ));
        }
        if !self
            .consumed_recursive_invocations
            .insert(seed.call_template_id)
        {
            return Err(expression_lowering_error(
                owner,
                "checked_recursive_invocation_duplicate",
                "recursive application template was consumed more than once",
            ));
        }
        let mut path = occurrence_path.to_vec();
        // The marker lives inside the synthetic lambdas, not at the partial
        // application occurrence itself. Use ordinary lambda body paths.
        path.resize(path.len() + seed.eta_erased_parameters.len(), 14);
        // The template names the declaration that physically holds the
        // marker; the checked lookup above stays keyed on the member.
        let mut pending = seed.clone();
        pending.owner = self.plan_declaration(owner);
        self.pending_recursive_calls
            .push((pending, path.clone(), parent_frame));
        Ok(RecursiveInvocationOccurrence {
            call_template_id: seed.call_template_id,
            path,
            eta_erased_parameters: seed.eta_erased_parameters,
        })
    }

    /// A direct-style bind emits no match. Retire that match's checked seeds.
    fn retire_performed_bind_match(
        &mut self,
        owner: &StableSymbol,
        view: &checked_core::CheckedCoreMatchView,
    ) -> Result<(), ErasureError> {
        let checked_node_id = match_node_id(owner, view, "performed_bind_slot_missing")?;
        let mut retired = BTreeSet::new();
        for (branch_ordinal, branch) in view.branches.iter().enumerate() {
            for (method_binder_ordinal, recursive_position) in branch
                .constructor
                .recursive_positions
                .iter()
                .copied()
                .enumerate()
            {
                let key = (
                    owner.clone(),
                    checked_node_id,
                    branch_ordinal,
                    method_binder_ordinal,
                    0,
                );
                let seed = self.computational_ih_slots.remove(&key).ok_or_else(|| {
                    expression_lowering_error(
                        owner,
                        "performed_bind_slot_missing",
                        format!("direct-style bind binder {key:?} has no checked slot template"),
                    )
                })?;
                if seed.constructor != branch.constructor.symbol
                    || seed.recursive_position != recursive_position
                    || seed.target != ken_runtime::CheckedComputationalIHSlotTarget::SameFrame
                {
                    return Err(expression_lowering_error(
                        owner,
                        "performed_bind_slot_mismatch",
                        "direct-style bind slot constructor/recursive-position binding is stale",
                    ));
                }
                retired.insert(seed.slot_template_id);
            }
        }
        self.computational_ih_calls
            .retain(|_, seed| !retired.contains(&seed.slot_template_id));
        Ok(())
    }

    fn consume_computational_ih_slots(
        &mut self,
        owner: &StableSymbol,
        view: &checked_core::CheckedCoreMatchView,
        occurrence_path: &[u64],
        frame_id: u64,
    ) -> Result<Vec<Vec<(u64, Vec<u64>)>>, ErasureError> {
        let checked_node_id = match_node_id(owner, view, "checked_computational_ih_slot_missing")?;
        let mut result = Vec::with_capacity(view.branches.len());
        for branch_ordinal in 0..view.branches.len() {
            let runtime_constructor = view.runtime_constructor(branch_ordinal);
            let mut branch_slots = Vec::with_capacity(runtime_constructor.recursive_positions.len());
            for (method_binder_ordinal, child, recursive_position, target) in
                view.computational_slots(branch_ordinal, owner)
            {
                let key = (
                    owner.clone(),
                    checked_node_id,
                    branch_ordinal,
                    method_binder_ordinal,
                    child,
                );
                let seed = self.computational_ih_slots.get(&key).cloned().ok_or_else(|| {
                    let candidates = self
                        .computational_ih_slots
                        .values()
                        .filter(|seed| seed.owner == *owner)
                        .map(|seed| (seed.checked_node_id, seed.branch_ordinal, seed.method_binder_ordinal, seed.constructor.to_string(), seed.recursive_position))
                        .collect::<Vec<_>>();
                    expression_lowering_error(
                        owner,
                        "checked_computational_ih_slot_missing",
                        format!("computational IH binder {key:?} has no checked slot template; candidates={candidates:?}"),
                    )
                })?;
                if seed.constructor != runtime_constructor.symbol
                    || seed.recursive_position != recursive_position
                    || seed.target != target
                {
                    return Err(expression_lowering_error(
                        owner,
                        "checked_computational_ih_slot_mismatch",
                        format!(
                            "computational IH slot constructor/recursive-position binding is stale: checked {} position {}, erased {} position {}",
                            seed.constructor,
                            seed.recursive_position,
                            runtime_constructor.symbol,
                            recursive_position,
                        ),
                    ));
                }
                if !self
                    .consumed_computational_ih_slots
                    .insert(seed.slot_template_id)
                {
                    return Err(expression_lowering_error(
                        owner,
                        "checked_computational_ih_slot_duplicate",
                        "computational IH slot template was consumed more than once",
                    ));
                }
                let mut path = occurrence_path.to_vec();
                path.extend([21, branch_ordinal as u64, method_binder_ordinal as u64]);
                if child != 0 {
                    path.push(child as u64);
                }
                let mut pending = seed.clone();
                pending.owner = self.plan_declaration(owner);
                // A lifted-host target names the frame's physical declaration
                // too, so its host frame is found among the lift's frames.
                if let ken_runtime::CheckedComputationalIHSlotTarget::LiftedHost { owner: host, .. } =
                    &mut pending.target
                {
                    *host = pending.owner.to_string();
                }
                self.pending_computational_ih_slots
                    .push((pending, path.clone(), frame_id));
                branch_slots.push((seed.slot_template_id, path));
            }
            result.push(branch_slots);
        }
        Ok(result)
    }

    /// **`D7` checkpoint `1b` — bind this occurrence at its SOURCE arity, and
    /// record the ROUTE that will complete its emitted application.**
    ///
    /// ⭐ `arity` is the source application's own argument count, and it is what
    /// binds this occurrence to its seed -- that binding stays exactly as it
    /// was, because it is how a stale or mis-ordered seed is caught. `route` is
    /// the separate, closed authority for the operands the emitter appends; see
    /// [`ComputationalIHConsumptionRoute`] for why the delta travels as a route
    /// rather than as a number.
    #[allow(clippy::too_many_arguments)]
    fn consume_computational_ih_call(
        &mut self,
        owner: &StableSymbol,
        slot_template_id: u64,
        checked_node_id: Option<u32>,
        arity: usize,
        route: ComputationalIHConsumptionRoute,
        occurrence_path: &[u64],
        parent_frame: Option<u64>,
    ) -> Result<u64, ErasureError> {
        // Bind by the IH head's checked node, never by lowering order: the
        // generic application arm lowers operands before the function.
        let missing = |node: Option<u32>| {
            expression_lowering_error(
                owner,
                "checked_computational_ih_call_missing",
                format!(
                    "complete computational IH application at checked node {node:?} of {owner:?} has no checked template"
                ),
            )
        };
        let node_id = checked_node_id.ok_or_else(|| missing(None))?;
        let seed = self
            .computational_ih_calls
            .get(&(owner.clone(), node_id))
            .cloned()
            .ok_or_else(|| missing(Some(node_id)))?;
        if seed.slot_template_id != slot_template_id || seed.arity != arity {
            return Err(expression_lowering_error(
                owner,
                "checked_computational_ih_call_mismatch",
                "computational IH call slot/arity binding is stale",
            ));
        }
        if !self
            .consumed_computational_ih_calls
            .insert(seed.call_template_id)
        {
            return Err(expression_lowering_error(
                owner,
                "checked_computational_ih_call_duplicate",
                "computational IH call template was consumed more than once",
            ));
        }
        // The checked conversion and addition are performed HERE, where a
        // refusal is a real diagnostic rather than a panic in the finisher.
        // `finish` re-derives the same value from the same closed route, so its
        // own expect is unreachable by construction.
        if complete_emitted_arity(arity, route).is_none() {
            return Err(expression_lowering_error(
                owner,
                "checked_computational_ih_call_arity_overflow",
                "complete emitted computational IH application arity does not fit runtime IR",
            ));
        }
        let mut pending = seed.clone();
        pending.owner = self.plan_declaration(owner);
        self.pending_computational_ih_calls.push((
            pending,
            occurrence_path.to_vec(),
            parent_frame,
            route,
        ));
        Ok(seed.call_template_id)
    }
}

impl NativeJoinPlanCollector {
    fn new(answer_symbols: CheckedJoinAnswerSymbols) -> Self {
        Self {
            answer_symbols,
            next_site_id: 0,
            sites: Vec::new(),
        }
    }

    fn finish(self) -> ken_runtime::NativeJoinPlanV1 {
        ken_runtime::NativeJoinPlanV1 {
            representation_rule_version: ken_runtime::NativeJoinPlanV1::REPRESENTATION_RULE_VERSION,
            sites: self.sites,
        }
    }

    fn record_root_exit_answer(&mut self, root: &StableSymbol, checked_type: &[u8]) {
        let site_id = self.next_site_id;
        self.next_site_id = self
            .next_site_id
            .checked_add(1)
            .expect("compiler-private join site identity exhausted");
        let path = vec![0];
        let type_fp = ken_runtime::fnv1a_64(checked_type);
        self.sites.push(ken_runtime::NativeJoinPlanSiteV1 {
            site_id,
            declaration: root.to_string(),
            checked_occurrence_path: path.clone(),
            checked_result_type_fingerprint: type_fp,
            occurrence_binding_fingerprint:
                ken_runtime::compiler_private_join_occurrence_binding_fingerprint(
                    site_id,
                    &root.to_string(),
                    &path,
                    type_fp,
                ),
            runtime_frame_fingerprint: ken_runtime::NATIVE_JOIN_INVOCATION_RETURN_FRAME_V1,
            answer_kind: ken_runtime::NativeJoinAnswerKindV1::ExitCode,
        });
    }

    /// The checked answer kind of a type head: the one mapping every join
    /// site producer reads, so the match and invocation-return producers
    /// cannot drift. `None` for a head that has no scalar answer kind.
    fn answer_kind_for_head(&self, head: &StableSymbol) -> Option<ken_runtime::NativeJoinAnswerKindV1> {
        if *head == self.answer_symbols.int {
            Some(ken_runtime::NativeJoinAnswerKindV1::Int)
        } else if *head == self.answer_symbols.bool_ {
            Some(ken_runtime::NativeJoinAnswerKindV1::Bool)
        } else if *head == self.answer_symbols.structural_nat {
            Some(ken_runtime::NativeJoinAnswerKindV1::StructuralNat)
        } else if *head == self.answer_symbols.exit_code {
            Some(ken_runtime::NativeJoinAnswerKindV1::ExitCode)
        } else {
            None
        }
    }

    /// A non-root callable's checked answer: one InvocationReturn site at
    /// [0] keyed by the callable's own symbol, carrying its codomain head's
    /// kind. Minted only for Int, Bool and StructuralNat heads. ExitCode is
    /// never minted here, so the distinguished root's ExitCode site stays the
    /// unique root authority; every other decided head mints nothing and the
    /// callable keeps riding the root site as an opaque word. A head the
    /// answer-head reducer does not decide is refused, never left to ride it.
    fn record_invocation_return(
        &mut self,
        owner: &StableSymbol,
        checked_type: &[u8],
        binders: usize,
        semantic: &checked_core::CheckedCoreSemanticInputs,
    ) -> Result<(), ErasureError> {
        let type_error = |reason: String| {
            expression_lowering_error(owner, "native_join_plan_invocation_return", reason)
        };
        let spelled =
            checked_core::checked_pi_codomain(checked_type, binders).map_err(type_error)?;
        // `keep` is ExitCode, a `data` former, so it never stops an unfolding;
        // it names the root authority's head, which this producer never mints.
        let Some(answer) = checked_core::checked_pi_codomain_through_aliases(
            semantic,
            checked_type,
            binders,
            &self.answer_symbols.exit_code,
        )
        .map_err(type_error)?
        else {
            if spelled.is_some() {
                // The spelled type has all `binders` Pis, so the helper's None
                // can only be its own fail-closed refusal of an alias cycle.
                return Err(expression_lowering_error(
                    owner,
                    "native_join_plan_answer_alias_depth",
                    "callable codomain has a transparent alias cycle; its answer kind is unresolved",
                ));
            }
            return Ok(());
        };
        let answer = match checked_core::checked_stored_answer(semantic, answer.clone())
            .map_err(type_error)?
        {
            Some(checked_core::StoredAnswer::Of(stored)) => stored,
            // No scalar: it rides the root site like a constructor.
            Some(checked_core::StoredAnswer::Pair) => return Ok(()),
            // The reducer below refuses it.
            None => answer,
        };
        let head = match checked_core::checked_type_whnf_head(
            semantic,
            &answer,
            &self.answer_symbols.exit_code,
        )
        .map_err(type_error)?
        {
            Some(checked_core::CheckedTypeWhnfHead::Symbol(symbol)) => symbol,
            // A codomain variable's answer is a property of each call, not of the
            // declaration; this producer keys one site per declaration.
            // A known non-scalar head (Pi, sort, unapplied lambda) mints nothing
            // and rides the root site as an opaque word.
            Some(checked_core::CheckedTypeWhnfHead::Variable)
            | Some(checked_core::CheckedTypeWhnfHead::NonScalar) => return Ok(()),
            // An undecided head (a stuck match, or a form the reducer does not
            // reduce) may be scalar; riding the root site would trap at exit.
            Some(checked_core::CheckedTypeWhnfHead::Undecided) => {
                return Err(expression_lowering_error(
                    owner,
                    "native_join_plan_answer_undecided",
                    "callable codomain head is not decided by the answer-head reducer (for example a stuck match); its answer kind is unresolved",
                ));
            }
            None => {
                return Err(expression_lowering_error(
                    owner,
                    "native_join_plan_answer_alias_depth",
                    "callable codomain has a transparent alias cycle; its answer kind is unresolved",
                ));
            }
        };
        let answer_kind = match self.answer_kind_for_head(&head) {
            Some(ken_runtime::NativeJoinAnswerKindV1::ExitCode) | None => return Ok(()),
            Some(kind) => kind,
        };
        let site_id = self.next_site_id;
        self.next_site_id = self
            .next_site_id
            .checked_add(1)
            .expect("compiler-private join site identity exhausted");
        let path = vec![0];
        let type_fp = ken_runtime::fnv1a_64(&answer);
        self.sites.push(ken_runtime::NativeJoinPlanSiteV1 {
            site_id,
            declaration: owner.to_string(),
            checked_occurrence_path: path.clone(),
            checked_result_type_fingerprint: type_fp,
            occurrence_binding_fingerprint:
                ken_runtime::compiler_private_join_occurrence_binding_fingerprint(
                    site_id,
                    &owner.to_string(),
                    &path,
                    type_fp,
                ),
            runtime_frame_fingerprint: ken_runtime::NATIVE_JOIN_INVOCATION_RETURN_FRAME_V1,
            answer_kind,
        });
        Ok(())
    }

    fn record_match(
        &mut self,
        owner: &StableSymbol,
        path: &[u64],
        view: &checked_core::CheckedCoreMatchView,
        runtime: &RuntimeExpr,
        semantic: &checked_core::CheckedCoreSemanticInputs,
    ) -> Result<Option<u64>, ErasureError> {
        let data = semantic.data_metadata.get(&view.family_symbol).ok_or_else(|| {
            expression_lowering_error(owner, "native_join_plan_motive", "missing match family metadata")
        })?;
        let Some(result_type) = checked_core::checked_constant_motive_result_type(&view.motive, data.index_count + 1)
            .map_err(|reason| {
                expression_lowering_error(owner, "native_join_plan_motive", reason)
            })?
        else {
            return Ok(None);
        };
        let Some(head) =
            checked_core::checked_type_head_symbol(&result_type).map_err(|reason| {
                expression_lowering_error(owner, "native_join_plan_result_type", reason)
            })?
        else {
            return Ok(None);
        };
        let Some(answer_kind) = self.answer_kind_for_head(&head) else {
            return Ok(None);
        };
        let runtime_frame_fingerprint = match runtime {
            RuntimeExpr::Match { cases, default, .. } => {
                ken_runtime::compiler_private_ordinary_match_frame_fingerprint(cases, default)
            }
            RuntimeExpr::ComputationalMatch { cases, default, .. } => {
                ken_runtime::compiler_private_computational_match_frame_fingerprint(cases, default)
            }
            _ => unreachable!("checked Match lowers to one Runtime Match form"),
        };
        let site_id = self.next_site_id;
        self.next_site_id = self
            .next_site_id
            .checked_add(1)
            .expect("compiler-private join site identity exhausted");
        let type_fp = ken_runtime::fnv1a_64(&result_type);
        self.sites.push(ken_runtime::NativeJoinPlanSiteV1 {
            site_id,
            declaration: owner.to_string(),
            checked_occurrence_path: path.to_vec(),
            checked_result_type_fingerprint: type_fp,
            occurrence_binding_fingerprint:
                ken_runtime::compiler_private_join_occurrence_binding_fingerprint(
                    site_id,
                    &owner.to_string(),
                    path,
                    type_fp,
                ),
            runtime_frame_fingerprint,
            answer_kind,
        });
        Ok(Some(site_id))
    }
}

#[derive(Clone, Default)]
struct OrientedSubcontinuationPlanCollector {
    next_frame_id: u64,
    next_semantic_position: u64,
    segment_by_frame: BTreeMap<u64, u64>,
    input_by_frame: BTreeMap<u64, ken_runtime::CheckedAnswerInterfaceV1>,
    frames: Vec<ken_runtime::OrientedSubcontinuationFramePlanV1>,
    /// `LANG-RECURSIVE-CALLEE-MULTI-ROOT-SEGMENT` — the checked path of every
    /// `Match` the plan walk lowers, computational or not, keyed by its plan
    /// declaration. A recursive callee may open more than one root segment
    /// only when every pair of roots diverges at the branches of one of these.
    case_split_paths: BTreeSet<(String, Vec<u64>)>,
}

struct PendingOrientedFrame {
    frame_id: u64,
    host_match_ordinal: Option<u64>,
    segment_site_id: u64,
    declaration: String,
    checked_occurrence_path: Vec<u64>,
    input_interface: ken_runtime::CheckedAnswerInterfaceV1,
    output_interface: ken_runtime::CheckedAnswerInterfaceV1,
    control_witness: ken_runtime::OrientedControlWitnessV1,
}

/// How many steps two checked paths have in common at their beginning.
fn shared_beginning(a: &[u64], b: &[u64]) -> usize {
    a.iter().zip(b).take_while(|(x, y)| x == y).count()
}

impl OrientedSubcontinuationPlanCollector {
    /// Whether two places of `declaration` lie in different branches of one checked
    /// `match`: what the paths share ends at that match's branch edge
    /// (`path ++ [1, branch]`), and both go on past it.
    fn in_different_branches(&self, declaration: &str, a: &[u64], b: &[u64]) -> bool {
        let shared = shared_beginning(a, b);
        shared >= 1
            && shared < a.len()
            && shared < b.len()
            && a[shared - 1] == 1
            && self
                .case_split_paths
                .contains(&(declaration.to_string(), a[..shared - 1].to_vec()))
    }

    fn begin_match(
        &mut self,
        owner: &StableSymbol,
        path: &[u64],
        parent_frame: Option<u64>,
        view: &checked_core::CheckedCoreMatchView,
    ) -> Result<Option<PendingOrientedFrame>, ErasureError> {
        if !view.computational_recursive_hypotheses {
            return Ok(None);
        }
        let frame_id = self.next_frame_id;
        self.next_frame_id = self
            .next_frame_id
            .checked_add(1)
            .expect("compiler-private oriented frame identity exhausted");
        let segment_site_id = parent_frame
            .and_then(|parent| self.segment_by_frame.get(&parent).copied())
            .unwrap_or(frame_id);
        self.segment_by_frame.insert(frame_id, segment_site_id);
        let input_interface = canonical_checked_answer_interface(
            &view.family_symbol,
            &view.level_args,
            view.parameters.iter().chain(view.indices.iter()),
        );
        let output_interface = parent_frame
            .and_then(|parent| self.input_by_frame.get(&parent).cloned())
            .unwrap_or_else(|| canonical_checked_motive_interface(&view.motive));
        self.input_by_frame
            .insert(frame_id, input_interface.clone());
        Ok(Some(PendingOrientedFrame {
            frame_id,
            host_match_ordinal: view.lifted_host_match_ordinal,
            segment_site_id,
            declaration: owner.to_string(),
            checked_occurrence_path: path.to_vec(),
            input_interface,
            output_interface,
            control_witness: parent_frame.map_or(
                ken_runtime::OrientedControlWitnessV1::DistinguishedRoot,
                ken_runtime::OrientedControlWitnessV1::ParentFrame,
            ),
        }))
    }

    fn finish_match(
        &mut self,
        pending: PendingOrientedFrame,
        runtime: &RuntimeExpr,
    ) -> Result<u64, ErasureError> {
        let runtime_frame_fingerprint = match runtime {
            RuntimeExpr::ComputationalMatch { cases, default, .. } => {
                ken_runtime::compiler_private_computational_match_frame_fingerprint(cases, default)
            }
            _ => unreachable!("oriented frame is emitted only for a computational Match"),
        };
        let semantic_position = self.next_semantic_position;
        self.next_semantic_position = self
            .next_semantic_position
            .checked_add(1)
            .expect("compiler-private semantic frame position exhausted");
        let mut frame = ken_runtime::OrientedSubcontinuationFramePlanV1 {
            frame_id: pending.frame_id,
            segment_site_id: pending.segment_site_id,
            declaration: pending.declaration,
            checked_occurrence_path: pending.checked_occurrence_path,
            semantic_position,
            host_match_ordinal: pending.host_match_ordinal,
            input_interface: pending.input_interface,
            output_interface: pending.output_interface,
            runtime_frame_fingerprint,
            occurrence_binding_fingerprint: 0,
            control_witness: pending.control_witness,
        };
        frame.occurrence_binding_fingerprint =
            ken_runtime::compiler_private_oriented_occurrence_binding_fingerprint(&frame);
        self.frames.push(frame);
        Ok(pending.frame_id)
    }

    fn finish(
        mut self,
        _recursive_invocations: BTreeMap<(StableSymbol, u32), CheckedRecursiveInvocationSeed>,
        consumed_recursive_invocations: BTreeSet<u64>,
        pending_recursive_calls: Vec<(CheckedRecursiveInvocationSeed, Vec<u64>, Option<u64>)>,
        computational_ih_slot_seeds: ComputationalIHSlotSeeds,
        computational_ih_call_seeds: BTreeMap<(StableSymbol, u32), CheckedComputationalIHCallSeed>,
        consumed_computational_ih_slots: BTreeSet<u64>,
        consumed_computational_ih_calls: BTreeSet<u64>,
        pending_computational_ih_slots: Vec<(CheckedComputationalIHSlotSeed, Vec<u64>, u64)>,
        pending_computational_ih_calls: Vec<(
            CheckedComputationalIHCallSeed,
            Vec<u64>,
            Option<u64>,
            ComputationalIHConsumptionRoute,
        )>,
    ) -> Result<ken_runtime::OrientedSubcontinuationPlanV1, ErasureError> {
        assert_eq!(
            pending_recursive_calls.len(),
            consumed_recursive_invocations.len(),
            "emitted recursive invocation templates close exactly over Runtime markers"
        );
        assert_eq!(
            pending_computational_ih_slots.len(),
            consumed_computational_ih_slots.len(),
            "emitted computational IH slot templates close exactly over Runtime case markers"
        );
        assert_eq!(
            computational_ih_slot_seeds.len(),
            consumed_computational_ih_slots.len(),
            "every supplied computational IH slot template is consumed exactly once"
        );
        assert_eq!(
            pending_computational_ih_calls.len(),
            consumed_computational_ih_calls.len(),
            "emitted computational IH call templates close exactly over Runtime call markers"
        );
        assert_eq!(
            computational_ih_call_seeds.len(),
            consumed_computational_ih_calls.len(),
            "every supplied computational IH call template is consumed exactly once"
        );
        let mut recursive_calls = Vec::with_capacity(pending_recursive_calls.len());
        // Each callee root frame is static code shared by every call to that
        // callee, so its endpoint is bound once and never rewritten per call.
        let mut bound_callee_endpoints =
            BTreeMap::<u64, ken_runtime::CheckedAnswerInterfaceV1>::new();
        for (seed, occurrence_path, parent_frame) in pending_recursive_calls {
            // `LANG-RECURSIVE-CALLEE-MULTI-ROOT-SEGMENT` (Architect AC-0). The
            // callee's frames, grouped by segment: each segment is one checked
            // alternative, its frames ascending by `semantic_position` so the
            // root is last, and the alternatives ascending by their root.
            let callee = seed.callee.to_string();
            let mut by_segment: BTreeMap<u64, Vec<u64>> = BTreeMap::new();
            for frame in self
                .frames
                .iter()
                .filter(|frame| frame.declaration == callee)
            {
                by_segment
                    .entry(frame.segment_site_id)
                    .or_default()
                    .push(frame.frame_id);
            }
            if by_segment.is_empty() {
                // The checked recursive-call census is intentionally broader
                // than oriented lowering. Preserve the established bare
                // recursive IR when the callee owns no oriented frame; only
                // calls that can instantiate a segment receive a plan row and
                // Runtime marker.
                continue;
            }
            let result_interface = match &seed.result_endpoint {
                RecursiveResultEndpoint::OwnerRelative(interface) => interface.clone(),
                RecursiveResultEndpoint::CallLocal => {
                    return Err(expression_lowering_error(
                        &seed.callee,
                        "checked_oriented_marker_location",
                        "recursive call result depends on a call-local binder",
                    ));
                }
            };
            let position = |id: &u64| {
                self.frames
                    .iter()
                    .find(|frame| frame.frame_id == *id)
                    .expect("callee frame exists")
                    .semantic_position
            };
            let mut alternatives = by_segment.into_iter().collect::<Vec<(u64, Vec<u64>)>>();
            for (_, frames) in &mut alternatives {
                frames.sort_by_key(position);
            }
            alternatives
                .sort_by_key(|(_, frames)| position(frames.last().expect("segment nonempty")));
            if alternatives.len() > 1 {
                // More than one root is admitted only when every pair of roots
                // sits in different branches of one checked `match`.
                // `performed_split_around_roots` asks the same question before.
                let roots = alternatives
                    .iter()
                    .map(|(_, frames)| {
                        let root = *frames.last().expect("segment nonempty");
                        &self
                            .frames
                            .iter()
                            .find(|frame| frame.frame_id == root)
                            .expect("callee root frame exists")
                            .checked_occurrence_path
                    })
                    .collect::<Vec<_>>();
                for (index, first) in roots.iter().enumerate() {
                    for second in &roots[index + 1..] {
                        if !self.in_different_branches(&callee, first, second) {
                            return Err(expression_lowering_error(
                                &seed.callee,
                                "oriented_segment_split",
                                format!(
                                    "recursive call template {} at checked path {:?} targets {} \
                                     whose root oriented segments are not separated by one \
                                     checked case split",
                                    seed.call_template_id, occurrence_path, seed.callee
                                ),
                            ));
                        }
                    }
                }
            }

            // The kernel-inferred fully-applied result is the endpoint
            // authority for the reusable callee template.  The first call to
            // a callee binds each alternative's root endpoint before sealing
            // occurrence fingerprints; every later call must agree with it.
            for (_, frames) in &alternatives {
                let root_id = *frames.last().expect("segment nonempty");
                match bound_callee_endpoints.get(&root_id) {
                    Some(bound) if *bound != result_interface => {
                        return Err(expression_lowering_error(
                            &seed.callee,
                            "checked_oriented_marker_location",
                            "recursive call templates disagree on the callee endpoint",
                        ));
                    }
                    Some(_) => {}
                    None => {
                        bound_callee_endpoints.insert(root_id, result_interface.clone());
                        let root = self
                            .frames
                            .iter_mut()
                            .find(|frame| frame.frame_id == root_id)
                            .expect("callee root frame exists");
                        root.output_interface = result_interface.clone();
                        root.occurrence_binding_fingerprint =
                            ken_runtime::compiler_private_oriented_occurrence_binding_fingerprint(
                                root,
                            );
                    }
                }
            }
            let callee_segments = alternatives
                .into_iter()
                .map(
                    |(segment_site_id, frame_templates)| ken_runtime::CheckedCalleeSegmentV1 {
                        segment_site_id,
                        frame_templates,
                    },
                )
                .collect::<Vec<_>>();

            let caller_interface = parent_frame
                .and_then(|id| self.frames.iter().find(|frame| frame.frame_id == id))
                .map(|frame| frame.input_interface.clone())
                .unwrap_or_else(|| result_interface.clone());
            let mut call = ken_runtime::CheckedRecursiveInvocationTemplateV1 {
                call_template_id: seed.call_template_id,
                declaration: seed.owner.to_string(),
                checked_occurrence_path: occurrence_path,
                callee: seed.callee.to_string(),
                level_instantiation: seed.level_instantiation,
                recursion_group: seed.recursion_group.to_string(),
                scc_index: seed.scc_index,
                admission: seed.admission,
                arity: seed.arity as u64,
                local_telescope: seed.local_telescope,
                result_interface,
                callee_segments,
                caller_interface,
                runtime_marker_locations: Vec::new(),
                occurrence_binding_fingerprint: 0,
            };
            // For the currently supported non-dependent native subset, the
            // checked call result is exactly the caller continuation input.
            call.caller_interface = call.result_interface.clone();
            call.occurrence_binding_fingerprint =
                ken_runtime::compiler_private_recursive_call_binding_fingerprint(&call);
            recursive_calls.push(call);
        }
        let mut computational_ih_slots = Vec::with_capacity(pending_computational_ih_slots.len());
        for (seed, occurrence_path, frame_id) in pending_computational_ih_slots {
            let frame = self
                .frames
                .iter()
                .find(|frame| frame.frame_id == frame_id)
                .expect("computational IH slot frame exists");
            let callee = match &seed.target {
                ken_runtime::CheckedComputationalIHSlotTarget::SameFrame => frame,
                ken_runtime::CheckedComputationalIHSlotTarget::LiftedHost { owner, host_match_ordinal, .. } => {
                    ken_runtime::compiler_private_lifted_host_frame(&self.frames, frame_id, owner, *host_match_ordinal)
                        .unwrap_or(frame) // Plan validation rejects an unresolved lexical target.
                }
            };
            let mut slot = ken_runtime::CheckedComputationalIHSlotTemplateV1 {
                slot_template_id: seed.slot_template_id,
                declaration: seed.owner.to_string(),
                checked_match_ordinal: seed.match_ordinal,
                checked_occurrence_path: occurrence_path,
                frame_template_id: frame_id,
                constructor: seed.constructor.to_string(),
                recursive_position: seed.recursive_position as u64,
                method_binder_ordinal: seed.method_binder_ordinal as u64,
                target: seed.target,
                local_telescope: seed.local_telescope,
                ih_interface: seed.ih_interface,
                segment_site_id: frame.segment_site_id,
                frame_templates: vec![callee.frame_id],
                input_interface: callee.input_interface.clone(),
                output_interface: callee.output_interface.clone(),
                runtime_marker_locations: Vec::new(),
                occurrence_binding_fingerprint: 0,
            };
            slot.occurrence_binding_fingerprint =
                ken_runtime::compiler_private_computational_ih_slot_binding_fingerprint(&slot);
            computational_ih_slots.push(slot);
        }
        let mut computational_ih_calls = Vec::with_capacity(pending_computational_ih_calls.len());
        for (seed, occurrence_path, parent_frame, route) in pending_computational_ih_calls {
            let slot = computational_ih_slots
                .iter()
                .find(|slot| slot.slot_template_id == seed.slot_template_id)
                .expect("computational IH call slot exists");
            // The callee sequence is the reusable slot template only.  The
            // enclosing checked frame is the caller endpoint; including that
            // parent in the callee sequence would let one IH invocation claim
            // a continuation owned by a later, distinct marker.
            let callee_frame_templates = slot.frame_templates.clone();
            if parent_frame.is_some() && parent_frame != Some(slot.frame_template_id) {
                return Err(expression_lowering_error(
                    &seed.owner,
                    "checked_computational_ih_outside_its_frame",
                    "a recursive result is used inside another match that has recursive results \
                     of its own, or as its scrutinee; native code does not support this yet",
                ));
            }
            // This is the exact checked frame enclosing the IH call occurrence.
            // Its own control witness describes that frame's static parent, a
            // different edge which must not be substituted for this dynamic
            // call-to-open-scope binding.
            let parent_frame_template_id = parent_frame;
            let parent = parent_frame_template_id
                .and_then(|id| self.frames.iter().find(|frame| frame.frame_id == id));
            let caller_interface = seed.result_interface.clone();
            let mut call = ken_runtime::CheckedComputationalIHCallTemplateV1 {
                call_template_id: seed.call_template_id,
                declaration: seed.owner.to_string(),
                checked_occurrence_path: occurrence_path,
                slot_template_id: seed.slot_template_id,
                // ⭐ **THE `1b` CORRECTION.** The template names the COMPLETE
                // erased Runtime application -- the checked arguments plus
                // exactly what the emitting route injects -- so the marker's
                // entry and its static-worker consumption compare a complete
                // `Call`'s argument count against an arity describing the same
                // application. ⛔ The marker law itself is untouched: both still
                // compare a complete count against an immutable arity.
                arity: complete_emitted_arity(seed.arity, route).expect(
                    "consume_computational_ih_call already refused an unrepresentable \
                     complete emitted arity",
                ),
                local_telescope: seed.local_telescope,
                result_interface: seed.result_interface.clone(),
                callee_segment_site_id: slot.segment_site_id,
                callee_frame_templates,
                // `RT-LEXICAL-R3-FUSION-EMITTER` `DP` — EMPTY, and deliberately
                // so. Composition-time membership is a claim that this
                // invocation's segment gains a frame when a fusion splice
                // builds it, and nothing in the erasure walk establishes that
                // relation: the walk sees static nesting, which is a different
                // relation and is not evidence for this one.
                //
                // Empty is the fail-closed value. A composed segment that then
                // presents an extra layer is REFUSED for exact coverage, so a
                // real program reaches a refusal rather than a silent
                // acceptance until the checked source can author this.
                composed_frame_templates: Vec::new(),
                parent_frame_template_id,
                parent_segment_site_id: parent.map(|frame| frame.segment_site_id),
                caller_interface,
                runtime_marker_locations: Vec::new(),
                occurrence_binding_fingerprint: 0,
            };
            call.occurrence_binding_fingerprint =
                ken_runtime::compiler_private_computational_ih_call_binding_fingerprint(&call);
            computational_ih_calls.push(call);
        }
        // The decoder may visit erasure-adjusted method applications in a
        // different order than the typed collector. Emit templates in their
        // source-derived identity order; occurrence paths stay attached to
        // their ids and the wire order is independent of decoder traversal.
        computational_ih_calls.sort_by_key(|call| call.call_template_id);
        Ok(ken_runtime::OrientedSubcontinuationPlanV1 {
            representation_rule_version:
                ken_runtime::OrientedSubcontinuationPlanV1::REPRESENTATION_RULE_VERSION,
            frames: self.frames,
            recursive_calls,
            computational_ih_slots,
            computational_ih_calls,
        })
    }
}

fn canonical_checked_answer_interface<'a>(
    head: &StableSymbol,
    levels: &[CheckedCoreLevelView],
    arguments: impl IntoIterator<Item = &'a Vec<u8>>,
) -> ken_runtime::CheckedAnswerInterfaceV1 {
    fn put_u64(out: &mut Vec<u8>, value: u64) {
        out.extend_from_slice(&value.to_be_bytes());
    }
    fn put_bytes(out: &mut Vec<u8>, bytes: &[u8]) {
        put_u64(out, bytes.len() as u64);
        out.extend_from_slice(bytes);
    }
    fn put_level(out: &mut Vec<u8>, level: &CheckedCoreLevelView) {
        match level {
            CheckedCoreLevelView::Zero => out.push(0),
            CheckedCoreLevelView::Suc(inner) => {
                out.push(1);
                put_level(out, inner);
            }
            CheckedCoreLevelView::Max(left, right) => {
                out.push(2);
                put_level(out, left);
                put_level(out, right);
            }
            CheckedCoreLevelView::Var(index) => {
                out.push(3);
                put_u64(out, *index);
            }
        }
    }

    let mut canonical = ken_runtime::CHECKED_ANSWER_INTERFACE_V1_HEADER.to_vec();
    put_bytes(&mut canonical, head.to_string().as_bytes());
    put_u64(&mut canonical, levels.len() as u64);
    for level in levels {
        put_level(&mut canonical, level);
    }
    let arguments = arguments.into_iter().collect::<Vec<_>>();
    put_u64(&mut canonical, arguments.len() as u64);
    for argument in arguments {
        put_bytes(&mut canonical, argument);
    }
    ken_runtime::CheckedAnswerInterfaceV1::new(canonical)
        .expect("canonical answer interface carries its fixed header")
}

fn canonical_checked_motive_interface(motive: &[u8]) -> ken_runtime::CheckedAnswerInterfaceV1 {
    let mut canonical = ken_runtime::CHECKED_ANSWER_INTERFACE_V1_HEADER.to_vec();
    canonical.extend_from_slice(b"motive\0");
    canonical.extend_from_slice(&(motive.len() as u64).to_be_bytes());
    canonical.extend_from_slice(motive);
    ken_runtime::CheckedAnswerInterfaceV1::new(canonical)
        .expect("compiler-private checked motive descriptor has its canonical header")
}

/// Deforest an identity-checked HostIO tree while erasing the selected target.
/// The tree does not survive into the artifact: every `Vis op k` becomes an
/// ordinary response-producing `Effect`, immediately bound by `Let` to the
/// recursively lowered continuation.
pub(crate) fn erase_checked_host_package_for_target<'a>(
    package: &CheckedCorePackage,
    target_closure: impl IntoIterator<Item = &'a StableSymbol>,
    root: &StableSymbol,
    spine: &CheckedHostSpineV1,
) -> Result<RuntimeProgram, ErasureError> {
    let targets: Vec<StableSymbol> = target_closure.into_iter().cloned().collect();
    erase_checked_package_with_host_root(package, targets, None, Some((root, spine)), None)
}

pub(crate) fn erase_checked_package_for_target_with_oriented_plan<'a>(
    package: &CheckedCorePackage,
    target_closure: impl IntoIterator<Item = &'a StableSymbol>,
    root: &StableSymbol,
    recursive_invocations: Vec<CheckedRecursiveInvocationSeed>,
    computational_ih_slots: Vec<CheckedComputationalIHSlotSeed>,
    computational_ih_calls: Vec<CheckedComputationalIHCallSeed>,
) -> Result<(RuntimeProgram, OrientedSubcontinuationPlanV1), ErasureError> {
    let targets: Vec<StableSymbol> = target_closure.into_iter().cloned().collect();
    if !targets.contains(root) {
        return Err(ErasureError::MissingRuntimeMetadata {
            symbol: root.clone(),
            section: "planned target closure root",
        });
    }
    let has_computational_ih =
        !computational_ih_slots.is_empty() || !computational_ih_calls.is_empty();
    let mut collector = NativeLoweringPlanCollector::new(
        None,
        recursive_invocations,
        computational_ih_slots,
        computational_ih_calls,
    );
    let mut program = erase_checked_package_with_host_root(
        package,
        targets,
        has_computational_ih.then_some(root),
        None,
        Some(&mut collector),
    )?;
    collector.validate_total_computational_ih_seed_consumption()?;
    let (_empty_join_plan, mut oriented_plan) = collector.finish()?;
    let retained_recursive_calls = oriented_plan
        .recursive_calls
        .iter()
        .map(|call| call.call_template_id)
        .collect::<BTreeSet<_>>();
    for declaration in &mut program.declarations {
        if let RuntimeDeclarationKind::Transparent { body } = &mut declaration.kind {
            remove_unplanned_recursive_invocation_markers(body, &retained_recursive_calls);
        }
    }
    for example in &mut program.examples {
        remove_unplanned_recursive_invocation_markers(&mut example.ir, &retained_recursive_calls);
    }
    bind_oriented_runtime_marker_locations(root, &program, &mut oriented_plan)?;
    Ok((program, oriented_plan))
}

pub(crate) fn erase_checked_host_package_for_target_with_join_plan<'a>(
    package: &CheckedCorePackage,
    target_closure: impl IntoIterator<Item = &'a StableSymbol>,
    root: &StableSymbol,
    spine: &CheckedHostSpineV1,
    answer_symbols: CheckedJoinAnswerSymbols,
    recursive_invocations: Vec<CheckedRecursiveInvocationSeed>,
    computational_ih_slots: Vec<CheckedComputationalIHSlotSeed>,
    computational_ih_calls: Vec<CheckedComputationalIHCallSeed>,
    bracket_regions: Vec<NormalizedBracketRegion>,
) -> Result<
    (
        RuntimeProgram,
        ken_runtime::NativeJoinPlanV1,
        ken_runtime::OrientedSubcontinuationPlanV1,
    ),
    ErasureError,
> {
    let targets: Vec<StableSymbol> = target_closure.into_iter().cloned().collect();
    let bracket_constructor = spine.bracket_finalizer_constructor.clone().ok_or_else(|| {
        expression_lowering_error(
            root,
            "checked_bracket_constructor_missing",
            "checked bracket constructor identity is absent",
        )
    })?;
    let mut seeds = NativeLoweringPlanCollector::new(
        Some(answer_symbols),
        recursive_invocations,
        computational_ih_slots,
        computational_ih_calls,
    )
    .with_bracket_regions(bracket_constructor.clone(), bracket_regions)?;
    // Each round but the last leaves one more bind as data, so this ends. A
    // program without two such roots takes one round.
    let (mut program, collector) = loop {
        let mut collector = seeds.clone();
        let program = erase_checked_package_with_host_root(
            package,
            targets.clone(),
            None,
            Some((root, spine)),
            Some(&mut collector),
        )?;
        match collector.performed_split_around_roots() {
            Some(place) => seeds.splits_left_as_data.insert(place),
            None => break (program, collector),
        };
    };
    collector.validate_total_computational_ih_seed_consumption()?;
    collector.validate_bracket_regions_bound(root)?;
    let expected_brackets = collector.consumed_brackets.clone();
    let (join_plan, mut oriented_plan) = collector.finish()?;
    let retained_recursive_calls = oriented_plan
        .recursive_calls
        .iter()
        .map(|call| call.call_template_id)
        .collect::<BTreeSet<_>>();
    for declaration in &mut program.declarations {
        if let RuntimeDeclarationKind::Transparent { body } = &mut declaration.kind {
            remove_unplanned_recursive_invocation_markers(body, &retained_recursive_calls);
        }
    }
    for example in &mut program.examples {
        remove_unplanned_recursive_invocation_markers(&mut example.ir, &retained_recursive_calls);
    }
    bind_oriented_runtime_marker_locations(root, &program, &mut oriented_plan)?;
    bind_bracket_runtime_marker_locations(
        root,
        &program,
        &expected_brackets,
        &bracket_constructor,
        &spine.operations,
    )?;
    Ok((program, join_plan, oriented_plan))
}

fn remove_unplanned_recursive_invocation_markers(
    expression: &mut RuntimeExpr,
    retained: &BTreeSet<u64>,
) {
    loop {
        let remove = matches!(
            expression,
            RuntimeExpr::CheckedRecursiveInvocation {
                call_template_id,
                ..
            } if !retained.contains(call_template_id)
        );
        if !remove {
            break;
        }
        let RuntimeExpr::CheckedRecursiveInvocation { body, .. } =
            std::mem::replace(expression, RuntimeExpr::Value(RuntimeValue::Unknown))
        else {
            unreachable!("removal predicate selects one recursive marker")
        };
        *expression = *body;
    }

    match expression {
        RuntimeExpr::CheckedBracketFinalizer { body, .. }
        | RuntimeExpr::CheckedJoinSite { body, .. }
        | RuntimeExpr::CheckedSubcontinuationFrame { body, .. }
        | RuntimeExpr::CheckedRecursiveInvocation { body, .. }
        | RuntimeExpr::CheckedComputationalIHSlots { body, .. }
        | RuntimeExpr::CheckedComputationalIHInvocation { body, .. }
        | RuntimeExpr::Project { record: body, .. }
        | RuntimeExpr::Closure { body, .. } => {
            remove_unplanned_recursive_invocation_markers(body, retained)
        }
        RuntimeExpr::LexicalClosure { captures, body, .. } => {
            for capture in captures {
                remove_unplanned_recursive_invocation_markers(capture, retained);
            }
            remove_unplanned_recursive_invocation_markers(body, retained);
        }
        RuntimeExpr::Let { value, body } => {
            remove_unplanned_recursive_invocation_markers(value, retained);
            remove_unplanned_recursive_invocation_markers(body, retained);
        }
        RuntimeExpr::If {
            scrutinee,
            then_expr,
            else_expr,
        } => {
            remove_unplanned_recursive_invocation_markers(scrutinee, retained);
            remove_unplanned_recursive_invocation_markers(then_expr, retained);
            remove_unplanned_recursive_invocation_markers(else_expr, retained);
        }
        RuntimeExpr::PrimitiveCall { args, .. } | RuntimeExpr::Construct { args, .. } => {
            for argument in args {
                remove_unplanned_recursive_invocation_markers(argument, retained);
            }
        }
        RuntimeExpr::Match {
            scrutinee, cases, ..
        } => {
            remove_unplanned_recursive_invocation_markers(scrutinee, retained);
            for case in cases {
                remove_unplanned_recursive_invocation_markers(&mut case.body, retained);
            }
        }
        RuntimeExpr::ComputationalMatch {
            scrutinee, cases, ..
        } => {
            remove_unplanned_recursive_invocation_markers(scrutinee, retained);
            for case in cases {
                remove_unplanned_recursive_invocation_markers(&mut case.body, retained);
            }
        }
        RuntimeExpr::Record { fields } => {
            for (_, field) in fields {
                remove_unplanned_recursive_invocation_markers(field, retained);
            }
        }
        RuntimeExpr::Call { callee, args } => {
            remove_unplanned_recursive_invocation_markers(callee, retained);
            for argument in args {
                remove_unplanned_recursive_invocation_markers(argument, retained);
            }
        }
        RuntimeExpr::Effect {
            capability, args, ..
        } => {
            if let Some(capability) = capability {
                remove_unplanned_recursive_invocation_markers(&mut capability.value, retained);
            }
            for argument in args {
                remove_unplanned_recursive_invocation_markers(argument, retained);
            }
        }
        RuntimeExpr::Value(_)
        | RuntimeExpr::Var(_)
        | RuntimeExpr::DeclarationRef { .. }
        | RuntimeExpr::ImportedDeclarationRef { .. }
        | RuntimeExpr::Trap(_) => {}
    }
}

enum BracketRuntimeSubject {
    Construct(String),
    StaticEffect { family: String, operation: ken_host::HostOpV1 },
    Other,
}

#[derive(Default)]
struct OrientedRuntimeMarkerLocations {
    brackets: BTreeMap<
        (String, u32),
        Vec<(
            ken_runtime::CheckedBracketRegionMarker,
            CheckedRuntimeMarkerLocationV1,
            BracketRuntimeSubject,
        )>,
    >,
    constructors: Vec<String>,
    recursive_calls: BTreeMap<(u64, Vec<u64>), Vec<CheckedRuntimeMarkerLocationV1>>,
    computational_ih_slots: BTreeMap<(u64, Vec<u64>), Vec<CheckedRuntimeMarkerLocationV1>>,
    computational_ih_calls: BTreeMap<(u64, Vec<u64>), Vec<CheckedRuntimeMarkerLocationV1>>,
}

fn bind_oriented_runtime_marker_locations(
    root: &StableSymbol,
    program: &RuntimeProgram,
    plan: &mut OrientedSubcontinuationPlanV1,
) -> Result<(), ErasureError> {
    let mut locations = OrientedRuntimeMarkerLocations::default();
    for declaration in &program.declarations {
        let RuntimeDeclarationKind::Transparent { body } = &declaration.kind else {
            continue;
        };
        collect_oriented_runtime_marker_locations(
            body,
            &declaration.symbol,
            &mut Vec::new(),
            &mut locations,
        )?;
    }

    for call in &mut plan.recursive_calls {
        call.runtime_marker_locations = locations
            .recursive_calls
            .remove(&(call.call_template_id, call.checked_occurrence_path.clone()))
            .ok_or_else(|| {
                expression_lowering_error(
                    root,
                    "checked_oriented_marker_location",
                    format!(
                        "recursive-call template {} has no exact Runtime occurrence",
                        call.call_template_id
                    ),
                )
            })?;
        call.runtime_marker_locations.sort();
        call.occurrence_binding_fingerprint =
            compiler_private_recursive_call_binding_fingerprint(call);
    }
    for slot in &mut plan.computational_ih_slots {
        slot.runtime_marker_locations = locations
            .computational_ih_slots
            .remove(&(slot.slot_template_id, slot.checked_occurrence_path.clone()))
            .ok_or_else(|| {
                expression_lowering_error(
                    root,
                    "checked_oriented_marker_location",
                    format!(
                        "computational-IH slot template {} has no exact Runtime occurrence",
                        slot.slot_template_id
                    ),
                )
            })?;
        slot.runtime_marker_locations.sort();
        slot.occurrence_binding_fingerprint =
            compiler_private_computational_ih_slot_binding_fingerprint(slot);
    }
    for call in &mut plan.computational_ih_calls {
        call.runtime_marker_locations = locations
            .computational_ih_calls
            .remove(&(call.call_template_id, call.checked_occurrence_path.clone()))
            .ok_or_else(|| {
                expression_lowering_error(
                    root,
                    "checked_oriented_marker_location",
                    format!(
                        "computational-IH call template {} has no exact Runtime occurrence",
                        call.call_template_id
                    ),
                )
            })?;
        call.runtime_marker_locations.sort();
        call.occurrence_binding_fingerprint =
            compiler_private_computational_ih_call_binding_fingerprint(call);
    }
    if !locations.recursive_calls.is_empty()
        || !locations.computational_ih_slots.is_empty()
        || !locations.computational_ih_calls.is_empty()
    {
        return Err(expression_lowering_error(
            root,
            "checked_oriented_marker_location",
            "Runtime IR contains an oriented marker with no exact checked template",
        ));
    }
    plan.validate().map_err(|reason| {
        expression_lowering_error(root, "checked_oriented_marker_location", reason)
    })
}

fn bind_bracket_runtime_marker_locations(
    root: &StableSymbol,
    program: &RuntimeProgram,
    expected: &BTreeMap<(StableSymbol, u32), BoundBracketMark>,
    private_constructor: &StableSymbol,
    checked_operations: &BTreeMap<StableSymbol, ken_host::HostOpV1>,
) -> Result<(), ErasureError> {
    let mut locations = OrientedRuntimeMarkerLocations::default();
    let private_constructor = private_constructor.to_string();
    for declaration in &program.declarations {
        let RuntimeDeclarationKind::Transparent { body } = &declaration.kind else {
            continue;
        };
        collect_oriented_runtime_marker_locations(
            body,
            &declaration.symbol,
            &mut Vec::new(),
            &mut locations,
        )?;
    }
    let mut region_counts: BTreeMap<(StableSymbol, Vec<usize>), (usize, usize)> = BTreeMap::new();
    for ((owner, node_id), bound) in expected
        .iter()
        .filter(|(_, bound)| bound.marker.role == ken_runtime::CheckedBracketMarkRole::Acquire)
        .chain(expected.iter().filter(|(_, bound)| {
            bound.marker.role == ken_runtime::CheckedBracketMarkRole::Finalizer
        }))
    {
        let region_key = (owner.clone(), bound.marker.ok_resource_binder_path.clone());
        let counts = region_counts.entry(region_key).or_default();
        let (missing, duplicate, wrong, mismatch) = match bound.marker.role {
            ken_runtime::CheckedBracketMarkRole::Acquire => {
                counts.0 += 1;
                (
                    "checked_bracket_acquire_without_marker",
                    "checked_bracket_acquire_duplicate",
                    "checked_bracket_acquire_wrong_constructor",
                    "checked_bracket_acquire_mismatch",
                )
            }
            ken_runtime::CheckedBracketMarkRole::Finalizer => {
                counts.1 += 1;
                (
                    "checked_bracket_region_without_marker",
                    "checked_bracket_marker_duplicate",
                    "checked_bracket_marker_wrong_constructor",
                    "checked_bracket_marker_mismatch",
                )
            }
        };
        let key = (owner.to_string(), *node_id);
        let found = locations.brackets.remove(&key).ok_or_else(|| {
            expression_lowering_error(
                root,
                missing,
                format!("bound region {owner} at node {node_id} has no Runtime marker"),
            )
        })?;
        if found.len() != 1 {
            return Err(expression_lowering_error(
                root,
                duplicate,
                format!("bound region {owner} at node {node_id} has {} Runtime markers", found.len()),
            ));
        }
        let subject_matches = match (&found[0].2, bound.marker.role) {
            (BracketRuntimeSubject::Construct(actual), _) => {
                actual == &bound.constructor.to_string()
            }
            (BracketRuntimeSubject::StaticEffect { family, operation },
             ken_runtime::CheckedBracketMarkRole::Acquire) => {
                let mut family_components = bound.constructor.components.clone();
                let _ = family_components.pop();
                let expected_family = StableSymbol::new(
                    checked_core::SymbolNamespace::Declaration,
                    family_components,
                );
                *family == expected_family.to_string()
                    && checked_operations.get(&bound.constructor) == Some(operation)
            }
            (BracketRuntimeSubject::Other, _)
            | (BracketRuntimeSubject::StaticEffect { .. },
               ken_runtime::CheckedBracketMarkRole::Finalizer) => false,
        };
        if !subject_matches {
            return Err(expression_lowering_error(
                root,
                wrong,
                format!(
                    "Runtime marker for {owner} at node {node_id} does not identify its checked operation"
                ),
            ));
        }
        if found[0].0 != bound.marker {
            return Err(expression_lowering_error(
                root,
                mismatch,
                format!("Runtime marker for {owner} at node {node_id} differs from its checked region"),
            ));
        }
    }
    for ((owner, binder), (acquires, finalizers)) in region_counts {
        if acquires != 1 || finalizers == 0 {
            return Err(expression_lowering_error(
                root,
                "checked_bracket_region_mark_count",
                format!(
                    "region {owner} at Ok binder {binder:?} has {acquires} acquire and {finalizers} finalizer marks"
                ),
            ));
        }
    }
    if let Some((_, extra)) = locations.brackets.iter().find(|(_, extras)| {
        extras[0].0.role == ken_runtime::CheckedBracketMarkRole::Acquire
    }).or_else(|| locations.brackets.iter().next()) {
        let lane = match extra[0].0.role {
            ken_runtime::CheckedBracketMarkRole::Acquire => "checked_bracket_acquire_without_region",
            ken_runtime::CheckedBracketMarkRole::Finalizer => "checked_bracket_marker_without_region",
        };
        return Err(expression_lowering_error(
            root,
            lane,
            "Runtime IR contains a bracket mark with no checked region",
        ));
    }
    let private_count = locations
        .constructors
        .iter()
        .filter(|constructor| *constructor == &private_constructor)
        .count();
    let finalizer_count = expected.values().filter(|bound| {
        bound.marker.role == ken_runtime::CheckedBracketMarkRole::Finalizer
    }).count();
    if private_count != finalizer_count {
        return Err(expression_lowering_error(
            root,
            "checked_bracket_marker_without_region",
            format!(
                "{private_count} private Constructs exist for {finalizer_count} bound finalizer marks",
            ),
        ));
    }
    Ok(())
}

fn collect_oriented_runtime_marker_locations(
    expression: &RuntimeExpr,
    declaration: &str,
    runtime_path: &mut Vec<u64>,
    locations: &mut OrientedRuntimeMarkerLocations,
) -> Result<(), ErasureError> {
    let location = || CheckedRuntimeMarkerLocationV1 {
        declaration: declaration.to_string(),
        runtime_path: runtime_path.clone(),
    };
    match expression {
        RuntimeExpr::CheckedBracketFinalizer { region, body } => {
            let subject = match body.as_ref() {
                RuntimeExpr::Construct { constructor, .. } => {
                    BracketRuntimeSubject::Construct(constructor.clone())
                }
                _ => BracketRuntimeSubject::Other,
            };
            locations
                .brackets
                .entry((region.owner.clone(), region.constructor_node_id))
                .or_default()
                .push(((**region).clone(), location(), subject));
            collect_oriented_runtime_marker_child(body, declaration, runtime_path, locations, 0)
        }
        RuntimeExpr::CheckedRecursiveInvocation {
            call_template_id,
            checked_occurrence_path,
            body,
        } => {
            locations
                .recursive_calls
                .entry((*call_template_id, checked_occurrence_path.clone()))
                .or_default()
                .push(location());
            collect_oriented_runtime_marker_child(body, declaration, runtime_path, locations, 0)
        }
        RuntimeExpr::CheckedComputationalIHSlots {
            slot_template_ids,
            checked_occurrence_paths,
            body,
        } => {
            assert_eq!(
                slot_template_ids.len(),
                checked_occurrence_paths.len(),
                "erasure emits one checked occurrence path per computational IH slot marker"
            );
            for (slot_template_id, checked_occurrence_path) in
                slot_template_ids.iter().zip(checked_occurrence_paths)
            {
                locations
                    .computational_ih_slots
                    .entry((*slot_template_id, checked_occurrence_path.clone()))
                    .or_default()
                    .push(location());
            }
            collect_oriented_runtime_marker_child(body, declaration, runtime_path, locations, 0)
        }
        RuntimeExpr::CheckedComputationalIHInvocation {
            call_template_id,
            checked_occurrence_path,
            body,
            ..
        } => {
            locations
                .computational_ih_calls
                .entry((*call_template_id, checked_occurrence_path.clone()))
                .or_default()
                .push(location());
            collect_oriented_runtime_marker_child(body, declaration, runtime_path, locations, 0)
        }
        RuntimeExpr::CheckedJoinSite { body, .. }
        | RuntimeExpr::CheckedSubcontinuationFrame { body, .. } => {
            collect_oriented_runtime_marker_child(body, declaration, runtime_path, locations, 0)
        }
        RuntimeExpr::Project { record, .. } => {
            collect_oriented_runtime_marker_child(record, declaration, runtime_path, locations, 1)
        }
        RuntimeExpr::Closure { body, .. } => {
            collect_oriented_runtime_marker_child(body, declaration, runtime_path, locations, 2)
        }
        RuntimeExpr::LexicalClosure { captures, body, .. } => {
            for (index, capture) in captures.iter().enumerate() {
                collect_oriented_runtime_marker_child(
                    capture,
                    declaration,
                    runtime_path,
                    locations,
                    10 + index as u64,
                )?;
            }
            collect_oriented_runtime_marker_child(body, declaration, runtime_path, locations, 3)
        }
        RuntimeExpr::Let { value, body } => {
            collect_oriented_runtime_marker_child(value, declaration, runtime_path, locations, 0)?;
            collect_oriented_runtime_marker_child(body, declaration, runtime_path, locations, 1)
        }
        RuntimeExpr::If {
            scrutinee,
            then_expr,
            else_expr,
        } => {
            collect_oriented_runtime_marker_child(
                scrutinee,
                declaration,
                runtime_path,
                locations,
                0,
            )?;
            collect_oriented_runtime_marker_child(
                then_expr,
                declaration,
                runtime_path,
                locations,
                1,
            )?;
            collect_oriented_runtime_marker_child(
                else_expr,
                declaration,
                runtime_path,
                locations,
                2,
            )
        }
        RuntimeExpr::PrimitiveCall { args, .. } | RuntimeExpr::Construct { args, .. } => {
            if let RuntimeExpr::Construct { constructor, .. } = expression {
                locations.constructors.push(constructor.clone());
            }
            for (index, argument) in args.iter().enumerate() {
                collect_oriented_runtime_marker_child(
                    argument,
                    declaration,
                    runtime_path,
                    locations,
                    index as u64,
                )?;
            }
            Ok(())
        }
        RuntimeExpr::Match {
            scrutinee, cases, ..
        } => {
            collect_oriented_runtime_marker_child(
                scrutinee,
                declaration,
                runtime_path,
                locations,
                0,
            )?;
            for (index, case) in cases.iter().enumerate() {
                collect_oriented_runtime_marker_child(
                    &case.body,
                    declaration,
                    runtime_path,
                    locations,
                    1 + index as u64,
                )?;
            }
            Ok(())
        }
        RuntimeExpr::ComputationalMatch {
            scrutinee, cases, ..
        } => {
            collect_oriented_runtime_marker_child(
                scrutinee,
                declaration,
                runtime_path,
                locations,
                0,
            )?;
            for (index, case) in cases.iter().enumerate() {
                collect_oriented_runtime_marker_child(
                    &case.body,
                    declaration,
                    runtime_path,
                    locations,
                    1 + index as u64,
                )?;
            }
            Ok(())
        }
        RuntimeExpr::Record { fields } => {
            for (index, (_, value)) in fields.iter().enumerate() {
                collect_oriented_runtime_marker_child(
                    value,
                    declaration,
                    runtime_path,
                    locations,
                    index as u64,
                )?;
            }
            Ok(())
        }
        RuntimeExpr::Call { callee, args } => {
            collect_oriented_runtime_marker_child(callee, declaration, runtime_path, locations, 0)?;
            for (index, argument) in args.iter().enumerate() {
                collect_oriented_runtime_marker_child(
                    argument,
                    declaration,
                    runtime_path,
                    locations,
                    1 + index as u64,
                )?;
            }
            Ok(())
        }
        RuntimeExpr::Effect {
            family, operation, capability, args, bracket_acquire,
        } => {
            if let Some(region) = bracket_acquire {
                locations.brackets
                    .entry((region.owner.clone(), region.constructor_node_id))
                    .or_default()
                    .push(((**region).clone(), location(), BracketRuntimeSubject::StaticEffect {
                        family: family.clone(), operation: *operation,
                    }));
            }
            if let Some(capability) = capability {
                collect_oriented_runtime_marker_child(
                    &capability.value,
                    declaration,
                    runtime_path,
                    locations,
                    0,
                )?;
            }
            for (index, argument) in args.iter().enumerate() {
                collect_oriented_runtime_marker_child(
                    argument,
                    declaration,
                    runtime_path,
                    locations,
                    1 + index as u64,
                )?;
            }
            Ok(())
        }
        RuntimeExpr::Value(_)
        | RuntimeExpr::Var(_)
        | RuntimeExpr::DeclarationRef { .. }
        | RuntimeExpr::ImportedDeclarationRef { .. }
        | RuntimeExpr::Trap(_) => Ok(()),
    }
}

fn collect_oriented_runtime_marker_child(
    expression: &RuntimeExpr,
    declaration: &str,
    runtime_path: &mut Vec<u64>,
    locations: &mut OrientedRuntimeMarkerLocations,
    edge: u64,
) -> Result<(), ErasureError> {
    runtime_path.push(edge);
    let result =
        collect_oriented_runtime_marker_locations(expression, declaration, runtime_path, locations);
    runtime_path.pop();
    result
}

fn lower_checked_host_root(
    validated: checked_core::ValidatedCheckedCorePackage<'_>,
    target_closure: &[StableSymbol],
    root: &StableSymbol,
    spine: &CheckedHostSpineV1,
    mut native_plans: Option<&mut NativeLoweringPlanCollector>,
) -> Result<RuntimeDeclarationKind, ErasureError> {
    let package = validated.package();
    let semantic = &package.artifact.semantic;
    // Decode exactly the finite executable declaration closure. Recursive
    // edges remain declaration references; they are never unfolded while the
    // checked HostIO tree is deforested.
    let reachable_declarations = checked_host_body_view_symbols(semantic, target_closure);
    let selection = CheckedCoreBodyViewSelection {
        package_identity: package.header.package_identity.clone(),
        package_core_semantic_hash: package.core_semantic_hash,
        package_artifact_hash: package.artifact_hash,
        target_symbol: root.clone(),
        reachable_declarations,
        external_symbols: external_declaration_symbols(semantic),
        dependency_semantic_hashes: semantic.dependency_semantic_hashes.clone(),
    };
    let declarations = checked_host_declaration_closure(validated, &selection, root)?;
    let declaration = declarations.get(root).ok_or_else(|| {
        expression_lowering_error(
            root,
            "missing_expression_body_view",
            "body view did not return the checked host root",
        )
    })?;
    let CheckedCoreBodyTerm::Lambda { body, .. } = &declaration.body else {
        return Err(expression_lowering_error(
            root,
            "host_root_abi_shape",
            "checked host root must accept ProcessInput",
        ));
    };
    let CheckedCoreBodyTerm::Lambda { body, .. } = body.as_ref() else {
        return Err(expression_lowering_error(
            root,
            "host_root_abi_shape",
            "checked host root must accept ProgramCaps",
        ));
    };
    if let Some(joins) = native_plans
        .as_deref_mut()
        .and_then(|plans| plans.joins.as_mut())
    {
        joins.record_root_exit_answer(root, &declaration.checked_type);
    }
    let mut stack = vec![root.clone()];
    let lowered = lower_checked_host_computation(
        body,
        &declarations,
        semantic,
        &mut stack,
        root,
        2,
        spine,
        None,
        &[1],
        native_plans,
        None,
    )?;
    Ok(RuntimeDeclarationKind::Transparent {
        body: RuntimeExpr::Closure {
            captures: Vec::new(),
            params: vec!["process_input".to_string(), "program_caps".to_string()],
            body: Box::new(lowered),
        },
    })
}

/// Lower a runtime value that appears inside the checked HostIO producer.
///
/// HostIO-valued callback lambdas are part of the same checked continuation
/// boundary as their caller.  Descend through those lambdas with a transactional
/// copy of the native plans; a genuinely pure lambda falls back to ordinary
/// erasure without leaking partially collected metadata.
#[allow(clippy::too_many_arguments)]
fn lower_checked_host_value(
    term: &CheckedCoreBodyTerm,
    declarations: &BTreeMap<StableSymbol, checked_core::CheckedCoreDeclarationBodyView>,
    semantic: &checked_core::CheckedCoreSemanticInputs,
    stack: &mut Vec<StableSymbol>,
    root: &StableSymbol,
    context_depth: usize,
    spine: &CheckedHostSpineV1,
    branch_remap: Option<&BranchBinderRemap>,
    path: &[u64],
    native_plans: Option<&mut NativeLoweringPlanCollector>,
    parent_oriented_frame: Option<u64>,
) -> Result<RuntimeExpr, ErasureError> {
    lower_host_member_argument(
        term, None, declarations, semantic, stack, root, context_depth, spine,
        branch_remap, path, native_plans, parent_oriented_frame,
    ).map(|(value, _)| value)
}

#[allow(clippy::too_many_arguments)]
fn lower_host_member_argument(
    term: &CheckedCoreBodyTerm,
    required_arity: Option<usize>,
    declarations: &BTreeMap<StableSymbol, checked_core::CheckedCoreDeclarationBodyView>,
    semantic: &checked_core::CheckedCoreSemanticInputs,
    stack: &mut Vec<StableSymbol>,
    root: &StableSymbol,
    context_depth: usize,
    spine: &CheckedHostSpineV1,
    branch_remap: Option<&BranchBinderRemap>,
    path: &[u64],
    native_plans: Option<&mut NativeLoweringPlanCollector>,
    parent_oriented_frame: Option<u64>,
) -> Result<(RuntimeExpr, bool), ErasureError> {
    if let Some(native_plans) = native_plans {
        if let Some(arity) = required_arity.filter(|arity| *arity > 1) {
            let mut candidate = term;
            let mut remap = branch_remap.cloned().unwrap_or_default();
            let mut binders = Vec::with_capacity(arity);
            for offset in 0..arity {
                let CheckedCoreBodyTerm::Lambda { body, erased_parameter, .. } = candidate else {
                    break;
                };
                binders.push((remap.runtime_depth(context_depth + offset), *erased_parameter));
                remap = remap.enter_binding(*erased_parameter);
                candidate = body;
            }
            if binders.len() == arity {
                let mut trial = native_plans.clone();
                match lower_checked_host_computation(
                    candidate, declarations, semantic, stack, root, context_depth + arity,
                    spine, Some(&remap), path, Some(&mut trial), parent_oriented_frame,
                ) {
                    Ok(mut body) => {
                        for (depth, erased) in binders.into_iter().rev() {
                            body = RuntimeExpr::LexicalClosure {
                                captures: (0..depth).map(|i| RuntimeExpr::Var(i as u32)).collect(),
                                params: if erased { Vec::new() } else { vec!["arg0".to_string()] },
                                body: Box::new(body),
                            };
                        }
                        trial.left_out_ret = native_plans.left_out_ret;
                        *native_plans = trial;
                        return Ok((body, true));
                    }
                    Err(ErasureError::ExpressionLowering { lane, .. })
                        if lane == "unrecognized_checked_host_computation" => {}
                    Err(error) => return Err(error),
                }
            }
        }
        let mut trial_plans = native_plans.clone();
        trial_plans.left_out_ret = false;
        let (candidate, candidate_depth, entered_remap, is_lambda) =
            if let CheckedCoreBodyTerm::Lambda {
                body,
                erased_parameter,
                ..
            } = term
            {
                (
                    body.as_ref(),
                    context_depth + 1,
                    Some(
                        branch_remap
                            .cloned()
                            .unwrap_or_default()
                            .enter_binding(*erased_parameter),
                    ),
                    true,
                )
            } else {
                (term, context_depth, branch_remap.cloned(), false)
            };
        match lower_checked_host_computation(
            candidate,
            declarations,
            semantic,
            stack,
            root,
            candidate_depth,
            spine,
            entered_remap.as_ref(),
            path,
            Some(&mut trial_plans),
            parent_oriented_frame,
        ) {
            Ok(body) => {
                if !is_lambda && answers_finished_action(&body, &trial_plans) {
                    return lower_body_term_with_plans(
                        term,
                        declarations,
                        semantic,
                        stack,
                        root,
                        context_depth,
                        branch_remap,
                        path,
                        native_plans,
                        parent_oriented_frame,
                    )
                    .map(|value| (value, false));
                }
                trial_plans.left_out_ret = native_plans.left_out_ret;
                *native_plans = trial_plans;
                if is_lambda {
                    let runtime_depth = branch_remap
                        .map(|remap| remap.runtime_depth(context_depth))
                        .unwrap_or(context_depth);
                    Ok((RuntimeExpr::LexicalClosure {
                        captures: (0..runtime_depth)
                            .map(|index| RuntimeExpr::Var(index as u32))
                            .collect(),
                        params: vec!["arg0".to_string()],
                        body: Box::new(body),
                    }, required_arity == Some(1)))
                } else {
                    // A partial recursive application lowers to one closure per
                    // eta binder of its seed, around the saturated call. That is
                    // the certified shape when the binders are the formal's arity.
                    let saturates = match (required_arity, recursive_application_spine(term)) {
                        (Some(arity), Some((view, _))) => {
                            let owner = stack.last()
                                .expect("expression lowering stack always has an owner");
                            native_plans.recursive_invocation_eta_arity(owner, view) == Some(arity)
                        }
                        _ => false,
                    };
                    Ok((body, saturates))
                }
            }
            Err(ErasureError::ExpressionLowering { lane, .. })
                if lane == "unrecognized_checked_host_computation" =>
            {
                lower_body_term_with_plans(
                    term,
                    declarations,
                    semantic,
                    stack,
                    root,
                    context_depth,
                    branch_remap,
                    path,
                    native_plans,
                    parent_oriented_frame,
                ).map(|value| (value, false))
            }
            Err(error) => Err(error),
        }
    } else {
        lower_body_term_inner(
            term,
            declarations,
            semantic,
            stack,
            root,
            context_depth,
            branch_remap,
        ).map(|value| (value, false))
    }
}

/// Whether an argument, lowered as a computation that is performed here, lost the
/// `Ret` of an action that is only finished. Its callee gets a value and looks for
/// that constructor, so such an argument is lowered as data instead. One that
/// performs stays as it is: the caller refuses it by name.
fn answers_finished_action(body: &RuntimeExpr, plans: &NativeLoweringPlanCollector) -> bool {
    plans.left_out_ret
        && plans.performed_members.as_ref().is_some_and(|authority| {
            let performing = authority
                .members
                .iter()
                .map(ToString::to_string)
                .collect::<BTreeSet<_>>();
            !runtime_expression_performs(body, &performing)
        })
}

/// Ordinary checked-value erasure with the native answer plan threaded through
/// every expression form that can contain a computational eliminator.  This is
/// the pre-erasure closure needed by HostIO-valued callbacks: generic erasure
/// remains unchanged for non-native packages.
#[allow(clippy::too_many_arguments)]
fn lower_body_term_with_plans(
    term: &CheckedCoreBodyTerm,
    declarations: &BTreeMap<StableSymbol, checked_core::CheckedCoreDeclarationBodyView>,
    semantic: &checked_core::CheckedCoreSemanticInputs,
    stack: &mut Vec<StableSymbol>,
    root: &StableSymbol,
    context_depth: usize,
    branch_remap: Option<&BranchBinderRemap>,
    path: &[u64],
    native_plans: &mut NativeLoweringPlanCollector,
    parent_oriented_frame: Option<u64>,
) -> Result<RuntimeExpr, ErasureError> {
    let owner = stack
        .last()
        .expect("expression lowering stack always has an owner")
        .clone();
    let ends_continuation = std::mem::take(&mut native_plans.ends_host_continuation);
    let performed_here = std::mem::take(&mut native_plans.performed_here);
    if performed_here && !ends_continuation {
        let call = performed_call_as_ret(
            term,
            declarations,
            semantic,
            stack,
            root,
            context_depth,
            branch_remap,
            path,
            native_plans,
            parent_oriented_frame,
        )?;
        if let Some(call) = call {
            return Ok(call);
        }
    }
    refuse_host_call_as_data(
        term, false, ends_continuation, &owner, declarations, semantic, root, context_depth,
        branch_remap, path, native_plans,
    )?;
    if let Some((slot_template_id, ih_node_id, arguments)) =
        computational_ih_application_spine(term, branch_remap)
    {
        let call_template_id = native_plans.consume_computational_ih_call(
            &owner,
            slot_template_id,
            ih_node_id,
            arguments.len(),
            ComputationalIHConsumptionRoute::OrdinaryApplication,
            path,
            parent_oriented_frame,
        )?;
        let (de_bruijn_index, child) = result_occurrence(term_application_head(term));
        let binder_morphism = checked_computational_ih_binder_morphism(
            root,
            branch_remap,
            slot_template_id,
            de_bruijn_index,
            child,
        )?;
        let runtime_index = branch_remap
            .and_then(|remap| remap.runtime_index_of_child(de_bruijn_index, child))
            .ok_or_else(|| {
                expression_lowering_error(
                    root,
                    "checked_computational_ih_runtime_binding",
                    "checked computational IH has no runtime binder",
                )
            })?;
        let callee = RuntimeExpr::Var(u32::try_from(runtime_index).map_err(|_| {
            expression_lowering_error(
                root,
                "variable_index_overflow",
                "computational IH runtime index does not fit runtime IR",
            )
        })?);
        let mut args = Vec::with_capacity(arguments.len());
        for (index, argument) in arguments.into_iter().enumerate() {
            let mut child_path = path.to_vec();
            child_path.extend([9, index as u64]);
            args.push(lower_body_term_with_plans(
                argument,
                declarations,
                semantic,
                stack,
                root,
                context_depth,
                branch_remap,
                &child_path,
                native_plans,
                parent_oriented_frame,
            )?);
        }
        let body = RuntimeExpr::Call {
            callee: Box::new(callee),
            args,
        };
        return Ok(RuntimeExpr::CheckedComputationalIHInvocation {
            call_template_id,
            checked_occurrence_path: path.to_vec(),
            kind: ComputationalIHConsumptionRoute::OrdinaryApplication.runtime_kind(),
            binder_morphism,
            body: Box::new(body),
        });
    }
    if let Some((view, arguments)) = recursive_application_spine(term) {
        if let Some(host_io) = native_plans.host_answer_family.clone() {
            for (position, arity) in
                demanded_host_formals(semantic, &view.symbol, declarations, &host_io)?
            {
                // This route certifies nothing itself.
                let certified = match arguments.get(position) {
                    Some(argument) => passes_certified_formal(
                        argument, arity, &owner, declarations, semantic, context_depth,
                        branch_remap, &host_io,
                    )?,
                    None => false,
                };
                if !certified {
                    return Err(refuse_uncertified_host_argument(root, &view.symbol, position));
                }
            }
        }
        let occurrence = native_plans.consume_recursive_invocation(
            &owner,
            view,
            arguments.len(),
            path,
            parent_oriented_frame,
        )?;
        let callee = lower_recursive_declaration_call(view, declarations, root)?;
        let arguments = recursive_runtime_arguments(view, arguments, declarations, root)?;
        let mut args = Vec::with_capacity(arguments.len());
        for (index, argument) in arguments {
            let mut child_path = occurrence.path.clone();
            child_path.extend([10, index as u64]);
            if let Some(thunk) = lower_thunk_argument(
                &view.symbol, index, argument, declarations, semantic, stack, root, context_depth,
                branch_remap, &child_path, native_plans,
            )? {
                args.push(thunk);
                continue;
            }
            args.push(lower_body_term_with_plans(
                argument,
                declarations,
                semantic,
                stack,
                root,
                context_depth,
                branch_remap,
                &child_path,
                native_plans,
                parent_oriented_frame,
            )?);
        }
        let runtime_depth = branch_remap
            .map(|remap| remap.runtime_depth(context_depth))
            .unwrap_or(context_depth);
        return Ok(occurrence.lower(callee, args, runtime_depth));
    }
    if let Some((symbol, level_args, arguments)) = direct_application_spine(term) {
        if let Some((&position, _)) = member_host_arguments(
            semantic, symbol, declarations, native_plans.host_answer_family.as_ref(),
        )?.first_key_value() {
            return Err(refuse_uncertified_host_argument(root, symbol, position));
        }
        reject_level_args(root, level_args)?;
        if let Some(declaration) = declarations.get(symbol) {
            let mut body = &declaration.body;
            let mut erased_parameters = Vec::new();
            while erased_parameters.len() < arguments.len() {
                let CheckedCoreBodyTerm::Lambda {
                    body: inner,
                    erased_parameter,
                    ..
                } = body
                else {
                    break;
                };
                erased_parameters.push(*erased_parameter);
                body = inner;
            }
            // Recursion admission belongs to the callee, independently of
            // whether it owns an IH template or this walk carries plans. A
            // template-owning callee also keeps its separate emission so its
            // affine Runtime markers do not move into the caller.
            let recursive_callee = emitted_member(semantic, symbol);
            if erased_parameters.len() == arguments.len()
                && (recursive_callee || native_plans.owner_has_computational_ih(symbol))
            {
                let mut args = Vec::with_capacity(arguments.len());
                for (index, (argument, erased)) in
                    arguments.iter().zip(&erased_parameters).enumerate()
                {
                    if *erased {
                        if !matches!(*argument, CheckedCoreBodyTerm::ErasedOmegaSubterm) {
                            return Err(expression_lowering_error(
                                root,
                                "erased_argument_not_omega",
                                "erased binder has an executable argument",
                            ));
                        }
                        continue;
                    }
                    let mut child_path = path.to_vec();
                    child_path.extend([11, index as u64]);
                    if let Some(thunk) = lower_thunk_argument(
                        symbol, index, argument, declarations, semantic, stack, root, context_depth,
                        branch_remap, &child_path, native_plans,
                    )? {
                        args.push(thunk);
                        continue;
                    }
                    args.push(lower_body_term_with_plans(
                        argument,
                        declarations,
                        semantic,
                        stack,
                        root,
                        context_depth,
                        branch_remap,
                        &child_path,
                        native_plans,
                        parent_oriented_frame,
                    )?);
                }
                return Ok(emitted_member_call(symbol, declaration, args));
            }
            if erased_parameters.len() == arguments.len() {
                if stack.contains(symbol) {
                    return Err(expression_lowering_error(
                        root,
                        "direct_call_cycle",
                        format!("direct declaration call cycle from {owner} reaches {symbol}"),
                    ));
                }
                let mut values = Vec::with_capacity(arguments.len());
                for (index, (argument, erased)) in
                    arguments.iter().zip(&erased_parameters).enumerate()
                {
                    if *erased {
                        if !matches!(*argument, CheckedCoreBodyTerm::ErasedOmegaSubterm) {
                            return Err(expression_lowering_error(
                                root,
                                "erased_argument_not_omega",
                                "erased binder has an executable argument",
                            ));
                        }
                        continue;
                    }
                    let mut child_path = path.to_vec();
                    child_path.extend([11, index as u64]);
                    values.push(lower_body_term_with_plans(
                        argument,
                        declarations,
                        semantic,
                        stack,
                        root,
                        context_depth,
                        branch_remap,
                        &child_path,
                        native_plans,
                        parent_oriented_frame,
                    )?);
                }
                let mut inner_remap = branch_remap.cloned().unwrap_or_default();
                for erased in &erased_parameters {
                    inner_remap = inner_remap.enter_binding(*erased);
                }
                stack.push(symbol.clone());
                let mut child_path = path.to_vec();
                child_path.extend([12, ken_runtime::fnv1a_64(symbol.to_string().as_bytes())]);
                native_plans.ends_host_continuation = ends_continuation;
                native_plans.performed_here = performed_here;
                let lowered = lower_body_term_with_plans(
                    body,
                    declarations,
                    semantic,
                    stack,
                    root,
                    context_depth + erased_parameters.len(),
                    Some(&inner_remap),
                    &child_path,
                    native_plans,
                    parent_oriented_frame,
                );
                stack.pop();
                let mut lowered = lowered?;
                for (index, value) in values.into_iter().enumerate().rev() {
                    lowered = RuntimeExpr::Let {
                        value: Box::new(shift_runtime_vars(value, index as u32, 0)),
                        body: Box::new(lowered),
                    };
                }
                return Ok(lowered);
            }
        }
    }
    if let Some((constructor, arguments)) = constructor_application_spine(term) {
        reject_level_args_for_family(
            root,
            &constructor.level_args,
            semantic,
            &constructor.family_symbol,
        )?;
        require_expression_supported(
            root,
            &constructor.family_symbol,
            &constructor.family_lowerability,
            "data_lowerability_blocked",
        )?;
        require_expression_supported(
            root,
            &constructor.symbol,
            &constructor.constructor_lowerability,
            "constructor_lowerability_blocked",
        )?;
        let expected = constructor.family_parameter_count + constructor.argument_count;
        if arguments.len() != expected {
            return Err(expression_lowering_error(
                root,
                "constructor_arity_mismatch",
                format!(
                    "constructor {} expects {} family parameters plus {} runtime arguments, got {}",
                    constructor.symbol,
                    constructor.family_parameter_count,
                    constructor.argument_count,
                    arguments.len()
                ),
            ));
        }
        let runtime_arguments = &arguments[constructor.family_parameter_count..];
        let mut args = Vec::with_capacity(runtime_arguments.len());
        for (index, argument) in runtime_arguments.iter().enumerate() {
            if matches!(**argument, CheckedCoreBodyTerm::ErasedOmegaSubterm) {
                args.push(erased_constructor_field());
                continue;
            }
            let mut child_path = path.to_vec();
            child_path.extend([13, index as u64]);
            native_plans.ends_host_continuation = index + 1 == runtime_arguments.len()
                && matches!(**argument, CheckedCoreBodyTerm::Lambda { .. })
                && native_plans
                    .host_scrutinee_spine
                    .as_ref()
                    .is_some_and(|spine| spine.vis == constructor.symbol);
            native_plans.performed_here = native_plans.ends_host_continuation;
            let stored = native_plans.in_stored_continuation;
            native_plans.in_stored_continuation |= native_plans.ends_host_continuation;
            let lowered = lower_body_term_with_plans(
                argument,
                declarations,
                semantic,
                stack,
                root,
                context_depth,
                branch_remap,
                &child_path,
                native_plans,
                parent_oriented_frame,
            );
            native_plans.in_stored_continuation = stored;
            args.push(lowered?);
        }
        let constructed = RuntimeExpr::Construct {
            constructor: constructor.symbol.to_string(),
            args,
        };
        let marker = native_plans.consume_bracket_constructor(&owner, constructor)?;
        return Ok(match marker {
            Some(region) => RuntimeExpr::CheckedBracketFinalizer {
                region: Box::new(region),
                body: Box::new(constructed),
            },
            None => constructed,
        });
    }

    match term {
        CheckedCoreBodyTerm::Lambda {
            body,
            erased_parameter,
            ..
        } => {
            let runtime_depth = branch_remap
                .map(|remap| remap.runtime_depth(context_depth))
                .unwrap_or(context_depth);
            let mut child_path = path.to_vec();
            child_path.push(14);
            let inner_remap = branch_remap
                .cloned()
                .unwrap_or_default()
                .enter_binding(*erased_parameter);
            native_plans.ends_host_continuation = ends_continuation;
            native_plans.performed_here = performed_here;
            Ok(RuntimeExpr::LexicalClosure {
                captures: (0..runtime_depth)
                    .map(|index| RuntimeExpr::Var(index as u32))
                    .collect(),
                params: if *erased_parameter {
                    Vec::new()
                } else {
                    vec!["arg0".to_string()]
                },
                body: Box::new(lower_body_term_with_plans(
                    body,
                    declarations,
                    semantic,
                    stack,
                    root,
                    context_depth + 1,
                    Some(&inner_remap),
                    &child_path,
                    native_plans,
                    parent_oriented_frame,
                )?),
            })
        }
        CheckedCoreBodyTerm::Application { function, argument } => {
            let mut function_path = path.to_vec();
            function_path.push(15);
            if matches!(function.as_ref(), CheckedCoreBodyTerm::Match(view) if view.convoy_erased_proof_binder)
                && matches!(argument.as_ref(), CheckedCoreBodyTerm::ErasedOmegaSubterm)
            {
                // The match already selects the branch with its classified
                // proof binder removed. A zero-argument call would try to
                // apply its resulting value as a closure.
                native_plans.performed_here = performed_here;
                return lower_body_term_with_plans(
                    function,
                    declarations,
                    semantic,
                    stack,
                    root,
                    context_depth,
                    branch_remap,
                    &function_path,
                    native_plans,
                    parent_oriented_frame,
                );
            }
            let mut argument_path = path.to_vec();
            argument_path.push(16);
            let args = if matches!(argument.as_ref(), CheckedCoreBodyTerm::ErasedOmegaSubterm) {
                Vec::new()
            } else {
                vec![lower_body_term_with_plans(
                    argument,
                    declarations,
                    semantic,
                    stack,
                    root,
                    context_depth,
                    branch_remap,
                    &argument_path,
                    native_plans,
                    parent_oriented_frame,
                )?]
            };
            Ok(apply_runtime_callee(
                lower_body_term_with_plans(
                    function,
                    declarations,
                    semantic,
                    stack,
                    root,
                    context_depth,
                    branch_remap,
                    &function_path,
                    native_plans,
                    parent_oriented_frame,
                )?,
                args,
            ))
        }
        CheckedCoreBodyTerm::Let {
            value,
            body,
            erased_value,
            ..
        } => {
            let mut value_path = path.to_vec();
            value_path.push(17);
            let mut body_path = path.to_vec();
            body_path.push(18);
            let remap = branch_remap.cloned().unwrap_or_default();
            let of_name = remap.enter_name(value);
            let is_name = of_name.is_some();
            let inner_remap = of_name.unwrap_or_else(|| remap.enter_binding(*erased_value));
            native_plans.ends_host_continuation = ends_continuation;
            native_plans.performed_here = performed_here;
            let lowered_body = lower_body_term_with_plans(
                body,
                declarations,
                semantic,
                stack,
                root,
                context_depth + 1,
                Some(&inner_remap),
                &body_path,
                native_plans,
                parent_oriented_frame,
            )?;
            if *erased_value {
                if !matches!(value.as_ref(), CheckedCoreBodyTerm::ErasedOmegaSubterm) {
                    return Err(expression_lowering_error(
                        root,
                        "erased_let_value_not_omega",
                        "Ω let binder has an executable value",
                    ));
                }
                Ok(lowered_body)
            } else if is_name {
                Ok(lowered_body)
            } else {
                Ok(RuntimeExpr::Let {
                    value: Box::new(lower_body_term_with_plans(
                        value,
                        declarations,
                        semantic,
                        stack,
                        root,
                        context_depth,
                        branch_remap,
                        &value_path,
                        native_plans,
                        parent_oriented_frame,
                    )?),
                    body: Box::new(lowered_body),
                })
            }
        }
        CheckedCoreBodyTerm::Match(view) => {
            reject_level_args_for_family(root, &view.level_args, semantic, &view.family_symbol)?;
            let computational = match_uses_computational_recursive_hypothesis(view, root)?;
            let mut direct_path = path.to_vec();
            direct_path.push(19);
            let host_spine = native_plans.host_scrutinee_spine.clone();
            // A bind that is not performed here is data. Its scrutinee may not
            // be a call that performs: the call would run where it is built.
            if computational && !performed_here {
                refuse_host_call_as_data(
                    &view.scrutinee, false, false, &owner, declarations, semantic, root,
                    context_depth, branch_remap, &direct_path, native_plans,
                )?;
            }
            let rule_one = if performed_here {
                performed_bind_call(
                    view,
                    computational,
                    declarations,
                    semantic,
                    stack,
                    root,
                    context_depth,
                    branch_remap,
                    &direct_path,
                    native_plans,
                    parent_oriented_frame,
                    host_spine.as_ref(),
                )?
            } else {
                None
            };
            let rule_two = match (performed_here && rule_one.is_none(), host_spine.as_ref()) {
                (true, Some(spine)) => performed_split_bind_ret(
                    view,
                    computational,
                    declarations,
                    semantic,
                    native_plans,
                    spine,
                    &owner,
                    root,
                    RuleTwoRoute::Body,
                    false,
                    context_depth,
                    branch_remap,
                    path,
                )?
                .map(|ret| (spine, ret)),
                _ => None,
            };
            let direct = if let Some((spine, ret)) = rule_two {
                let place = native_plans.planned_place(&owner, path);
                native_plans.performed_splits.insert(place);
                native_plans.retire_performed_bind_match(&owner, view)?;
                let value = lower_checked_host_computation(
                    &view.scrutinee, declarations, semantic, stack, root, context_depth,
                    spine, branch_remap, &direct_path, Some(native_plans), parent_oriented_frame,
                )?;
                Some((value, ret))
            } else {
                rule_one
            };
            if let Some((call, ret_branch)) = direct {
                let branch = &view.branches[ret_branch];
                let method =
                    peel_match_branch_method(&branch.method, 1, root, &branch.constructor.symbol)?;
                let (method, convoy_binders) = peel_convoy_proof_method(
                    method,
                    view.convoy_erased_proof_binder,
                    root,
                    &branch.constructor.symbol,
                )?;
                let mut remap = branch_remap.cloned().unwrap_or_default().enter_match(
                    1,
                    0,
                    computational,
                    Vec::new(),
                );
                if convoy_binders != 0 {
                    remap = remap.enter_binding(true);
                }
                let mut branch_path = path.to_vec();
                branch_path.extend([20, ret_branch as u64]);
                if convoy_binders != 0 {
                    branch_path.push(14);
                }
                native_plans.ends_host_continuation = ends_continuation;
                native_plans.performed_here = performed_here;
                let body = lower_body_term_with_plans(
                    method,
                    declarations,
                    semantic,
                    stack,
                    root,
                    context_depth + 1 + convoy_binders,
                    Some(&remap),
                    &branch_path,
                    native_plans,
                    parent_oriented_frame,
                )?;
                return Ok(RuntimeExpr::Let {
                    value: Box::new(call),
                    body: Box::new(body),
                });
            }
            let case_owner = native_plans.plan_declaration(&owner).to_string();
            native_plans
                .oriented
                .case_split_paths
                .insert((case_owner, path.to_vec()));
            let pending = if computational {
                let plan_owner = native_plans.plan_declaration(&owner);
                native_plans
                    .oriented
                    .begin_match(&plan_owner, path, parent_oriented_frame, view)?
            } else {
                None
            };
            let nested_parent = pending
                .as_ref()
                .map(|pending| pending.frame_id)
                .or(parent_oriented_frame);
            let branch_slot_templates = if let Some(pending) = pending.as_ref() {
                native_plans.consume_computational_ih_slots(&owner, view, path, pending.frame_id)?
            } else {
                vec![Vec::new(); view.branches.len()]
            };
            let mut scrutinee_path = path.to_vec();
            scrutinee_path.push(19);
            let classifying_spine = if native_plans.performed_members.is_none() {
                native_plans.host_scrutinee_spine.clone()
            } else {
                None
            };
            let emitted_call = if computational {
                lower_emitted_member_call(
                    &view.scrutinee,
                    declarations,
                    semantic,
                    stack,
                    root,
                    context_depth,
                    branch_remap,
                    &scrutinee_path,
                    native_plans,
                    nested_parent,
                    classifying_spine.as_ref(),
                )?
            } else {
                None
            };
            let scrutinee = Box::new(match emitted_call {
                Some(call) => call,
                None => {
                    // A bind that is performed here performs its scrutinee.
                    native_plans.performed_here = performed_here
                        && computational
                        && host_spine
                            .as_ref()
                            .is_some_and(|spine| checked_bind_ret_case(view, &spine.ret).is_some());
                    lower_body_term_with_plans(
                        &view.scrutinee,
                        declarations,
                        semantic,
                        stack,
                        root,
                        context_depth,
                        branch_remap,
                        &scrutinee_path,
                        native_plans,
                        nested_parent,
                    )?
                }
            });
            let mut cases = Vec::with_capacity(view.branches.len());
            for (branch_index, branch) in view.branches.iter().enumerate() {
                let constructor = view.runtime_constructor(branch_index);
                reject_level_args_for_family(
                    root,
                    &constructor.level_args,
                    semantic,
                    &constructor.family_symbol,
                )?;
                require_expression_supported(
                    root,
                    &constructor.family_symbol,
                    &constructor.family_lowerability,
                    "data_lowerability_blocked",
                )?;
                require_expression_supported(
                    root,
                    &constructor.symbol,
                    &constructor.constructor_lowerability,
                    "constructor_lowerability_blocked",
                )?;
                let slot_markers = branch_slot_templates[branch_index].clone();
                let slot_templates = slot_markers
                    .iter()
                    .map(|(slot_template_id, _)| *slot_template_id)
                    .collect::<Vec<_>>();
                let checked_occurrence_paths = slot_markers
                    .into_iter()
                    .map(|(_, path)| path)
                    .collect::<Vec<_>>();
                let (method, source_binders, mut remap) = enter_match_branch_with_lifted_positions(
                    &branch.method,
                    &branch.constructor,
                    constructor,
                    view.lifted_host_positions(branch_index),
                    computational,
                    slot_templates.clone(),
                    view.convoy_erased_proof_binder,
                    branch_remap,
                    root,
                )?;
                let (method, convoy_binders) = peel_convoy_proof_method(
                    method,
                    view.convoy_erased_proof_binder,
                    root,
                    &constructor.symbol,
                )?;
                if convoy_binders != 0 {
                    remap = remap.enter_binding(true);
                }
                let mut branch_path = path.to_vec();
                branch_path.extend([20, branch_index as u64]);
                if convoy_binders != 0 {
                    branch_path.push(14);
                }
                native_plans.ends_host_continuation = ends_continuation;
                native_plans.performed_here = performed_here;
                let body = lower_body_term_with_plans(
                    method,
                    declarations,
                    semantic,
                    stack,
                    root,
                    context_depth + source_binders + convoy_binders,
                    Some(&remap),
                    &branch_path,
                    native_plans,
                    nested_parent,
                )?;
                let body = if slot_templates.is_empty() {
                    body
                } else {
                    RuntimeExpr::CheckedComputationalIHSlots {
                        slot_template_ids: slot_templates,
                        checked_occurrence_paths,
                        body: Box::new(body),
                    }
                };
                let plan_owner = native_plans.plan_declaration(&owner);
                cases.push((constructor, runtime_lifted_host_positions(view, branch_index, &plan_owner), body));
            }
            let default = RuntimeTrap {
                code: RuntimeTrapCode::PatternMatchFailure,
                message: format!("no runtime match case selected for {}", view.family_symbol),
            };
            let runtime = if computational {
                RuntimeExpr::ComputationalMatch {
                    scrutinee,
                    cases: cases
                        .into_iter()
                        .map(|(constructor, lifted_host_positions, body)| RuntimeComputationalMatchCase {
                            constructor: constructor.symbol.to_string(),
                            argument_binders: constructor.argument_count,
                            recursive_positions: constructor.recursive_positions.clone(),
                            lifted_host_positions,
                            body,
                        })
                        .collect(),
                    default,
                }
            } else {
                RuntimeExpr::Match {
                    scrutinee,
                    cases: cases
                        .into_iter()
                        .map(|(constructor, _, body)| RuntimeMatchCase {
                            constructor: constructor.symbol.to_string(),
                            binders: constructor.argument_count,
                            body,
                        })
                        .collect(),
                    default,
                    borrowed_lane: checked_match_borrowed_lane(view, semantic, &owner)?,
                }
            };
            let join_site = native_plans
                .joins
                .as_mut()
                .map(|joins| joins.record_match(&owner, path, view, &runtime, semantic))
                .transpose()?
                .flatten();
            let runtime = if let Some(pending) = pending {
                let frame_id = native_plans.oriented.finish_match(pending, &runtime)?;
                RuntimeExpr::CheckedSubcontinuationFrame {
                    frame_id,
                    body: Box::new(runtime),
                }
            } else {
                runtime
            };
            Ok(
                join_site.map_or(runtime.clone(), |site_id| RuntimeExpr::CheckedJoinSite {
                    site_id,
                    body: Box::new(runtime),
                }),
            )
        }
        // A fold may stand in an argument, so each is lowered with the plans.
        CheckedCoreBodyTerm::PrimitiveApplication(view) => {
            refuse_host_call_as_data(
                term, true, false, &owner, declarations, semantic, root, context_depth,
                branch_remap, path, native_plans,
            )?;
            require_primitive_operation(root, view)?;
            let mut args = Vec::with_capacity(view.arguments.len());
            for (index, argument) in view.arguments.iter().enumerate() {
                let mut child_path = path.to_vec();
                child_path.extend([14, index as u64]);
                args.push(lower_body_term_with_plans(
                    argument,
                    declarations,
                    semantic,
                    stack,
                    root,
                    context_depth,
                    branch_remap,
                    &child_path,
                    native_plans,
                    parent_oriented_frame,
                )?);
            }
            Ok(RuntimeExpr::PrimitiveCall {
                primitive: runtime_primitive_from_view(root, &view.primitive),
                args,
            })
        }
        // So may one in a part of a pair or a record, or in what a projection reads.
        CheckedCoreBodyTerm::StructuralPair { .. }
        | CheckedCoreBodyTerm::StructuralFirstProjection(_)
        | CheckedCoreBodyTerm::StructuralSecondProjection(_)
        | CheckedCoreBodyTerm::RecordSigmaConstruction(_)
        | CheckedCoreBodyTerm::RecordSigmaProjection(_)
        | CheckedCoreBodyTerm::DictionaryConstruction(_) => {
            refuse_host_call_as_data(
                term, true, false, &owner, declarations, semantic, root, context_depth,
                branch_remap, path, native_plans,
            )?;
            lower_product(term, root, &mut |child, index| {
                let mut child_path = path.to_vec();
                child_path.extend([22, index]);
                lower_body_term_with_plans(
                    child,
                    declarations,
                    semantic,
                    stack,
                    root,
                    context_depth,
                    branch_remap,
                    &child_path,
                    native_plans,
                    parent_oriented_frame,
                )
            })
        }
        // Leaves: none has a subterm that could hold a fold.
        CheckedCoreBodyTerm::Variable { .. }
        | CheckedCoreBodyTerm::ChildResult { .. }
        | CheckedCoreBodyTerm::IntegerLiteral { .. }
        | CheckedCoreBodyTerm::DirectDeclarationCall { .. }
        | CheckedCoreBodyTerm::RecursiveDeclarationCall(_)
        | CheckedCoreBodyTerm::ImportedDeclarationCall(_)
        | CheckedCoreBodyTerm::PrimitiveLiteral(_)
        | CheckedCoreBodyTerm::ConstructorReference(_)
        | CheckedCoreBodyTerm::ErasedConstructorArgument { .. }
        | CheckedCoreBodyTerm::CarriedTypeArgument { .. }
        | CheckedCoreBodyTerm::ErasedOmegaSubterm
        | CheckedCoreBodyTerm::Unreachable => lower_data_without_plans(
            term,
            declarations,
            semantic,
            stack,
            root,
            context_depth,
            branch_remap,
            path,
            Some(&*native_plans),
        ),
    }
}

fn lower_unreachable(owner: &StableSymbol) -> RuntimeExpr {
    RuntimeExpr::Trap(RuntimeTrap {
        code: RuntimeTrapCode::PatternMatchFailure,
        message: format!("impossible branch in {owner}"),
    })
}

/// A non-performing member's HostIO result is a tree, not the payload
/// expected by the answer route. Value-returning members keep their call.
fn refuse_unperformed_host_answer(
    root: &StableSymbol,
    callee: &StableSymbol,
    arity: usize,
    declarations: &BTreeMap<StableSymbol, checked_core::CheckedCoreDeclarationBodyView>,
    spine: &CheckedHostSpineV1,
    authority: Option<&PerformedMemberAuthority>,
) -> Result<(), ErasureError> {
    let Some(authority) = authority else {
        return Ok(());
    };
    if authority.members.contains(callee) {
        return Ok(());
    }
    let Some(declaration) = declarations.get(callee) else {
        return Ok(());
    };
    let type_error =
        |reason: String| expression_lowering_error(root, "host_answer_member_type", reason);
    let head = match checked_core::checked_pi_codomain(&declaration.checked_type, arity)
        .map_err(type_error)?
    {
        Some(answer) => checked_core::checked_type_head_symbol(&answer).map_err(type_error)?,
        None => None,
    };
    if head.as_ref() == Some(&spine.host_io) {
        return Err(unperformed_host_answer(root, callee));
    }
    Ok(())
}

fn unperformed_host_answer(root: &StableSymbol, callee: &StableSymbol) -> ErasureError {
    expression_lowering_error(
        root,
        "host_answer_member_not_performed",
        format!(
            "{callee} answers a HostIO computation, but its native emission is not \
             direct-style; it returns the computation as data, which this call would \
             read as its answer"
        ),
    )
}

/// The Ret branch of a left-nested host bind `bind (bind m k) f` whose
/// discarded Vis branch is exactly `λop. λcont. λih. Vis .. op ih`: it
/// re-emits its own operation (de Bruijn index 2) and recursive hypothesis
/// (index 0) and nothing else. Keyed on checked shape and `spine` only, so
/// the classification and performed passes decide alike. Any other shape is
/// `None` and keeps its current route.
fn left_nested_bind_ret_branch(
    view: &checked_core::CheckedCoreMatchView,
    spine: &CheckedHostSpineV1,
) -> Option<usize> {
    if view.branches.len() != 2 {
        return None;
    }
    let mut ret = None;
    for (index, branch) in view.branches.iter().enumerate() {
        if branch.constructor.symbol == spine.ret {
            if branch.constructor.argument_count != 1
                || !branch.constructor.recursive_positions.is_empty()
            {
                return None;
            }
            ret = Some(index);
        } else if branch.constructor.symbol == spine.vis {
            let mut body: &CheckedCoreBodyTerm = &branch.method;
            for _ in 0..3 {
                let CheckedCoreBodyTerm::Lambda { body: inner, .. } = body else {
                    return None;
                };
                body = inner;
            }
            let (constructor, args) = constructor_application_spine(body)?;
            if constructor.symbol != spine.vis
                || args.len() < 2
                || !matches!(args[args.len() - 2], CheckedCoreBodyTerm::Variable { de_bruijn_index: 2, .. })
                || !matches!(args[args.len() - 1], CheckedCoreBodyTerm::Variable { de_bruijn_index: 0, .. })
            {
                return None;
            }
        } else {
            return None;
        }
    }
    ret
}

/// The Ret branch of a bind whose scrutinee is itself a bind and is lowered in
/// direct style, inside its region. `lower_checked_host_match` takes this route,
/// and `ends_in_a_release` follows it.
fn direct_left_nested_bind_ret(
    view: &checked_core::CheckedCoreMatchView,
    owner: &StableSymbol,
    spine: &CheckedHostSpineV1,
    plans: &NativeLoweringPlanCollector,
) -> Option<usize> {
    let CheckedCoreBodyTerm::Match(inner) = &*view.scrutinee else { return None };
    if inner.family_symbol != view.family_symbol {
        return None;
    }
    left_nested_bind_ret_branch(view, spine)
        .filter(|_| !plans.splits_region(owner, &view.scrutinee))
}

fn lower_checked_host_computation(
    term: &CheckedCoreBodyTerm,
    declarations: &BTreeMap<StableSymbol, checked_core::CheckedCoreDeclarationBodyView>,
    semantic: &checked_core::CheckedCoreSemanticInputs,
    stack: &mut Vec<StableSymbol>,
    root: &StableSymbol,
    context_depth: usize,
    spine: &CheckedHostSpineV1,
    branch_remap: Option<&BranchBinderRemap>,
    path: &[u64],
    mut native_plans: Option<&mut NativeLoweringPlanCollector>,
    parent_oriented_frame: Option<u64>,
) -> Result<RuntimeExpr, ErasureError> {
    let owner = stack
        .last()
        .expect("expression lowering stack always has an owner")
        .clone();
    if matches!(term, CheckedCoreBodyTerm::Unreachable) {
        return Ok(lower_unreachable(&owner));
    }
    // A `let` for a proof is no `let` at run time.
    if let CheckedCoreBodyTerm::Let {
        value,
        body,
        erased_value: true,
        ..
    } = term
    {
        if !matches!(value.as_ref(), CheckedCoreBodyTerm::ErasedOmegaSubterm) {
            return Err(expression_lowering_error(
                root,
                "erased_let_value_not_omega",
                "Ω let binder has an executable value",
            ));
        }
        let mut body_path = path.to_vec();
        body_path.push(18);
        let inner = branch_remap
            .cloned()
            .unwrap_or_default()
            .enter_binding(true);
        return lower_checked_host_computation(
            body,
            declarations,
            semantic,
            stack,
            root,
            context_depth + 1,
            spine,
            Some(&inner),
            &body_path,
            native_plans,
            parent_oriented_frame,
        );
    }
    // Normalization keeps a `let` only for a computation that can fault
    // (`42 §2`), and the decoder writes one for an argument of a match: run it here,
    // before the host computation it scopes. Binding a HostIO value does not perform it,
    // but lowering one here would.
    if let CheckedCoreBodyTerm::Let {
        value_type,
        value,
        body,
        erased_value: false,
    } = term
    {
        if native_plans.as_deref().is_some_and(|plans| plans.performed_members.is_some())
            && is_host_io_type(value_type, semantic, root, &spine.host_io, Some(&spine.ret))?
        {
            return Err(expression_lowering_error(
                root,
                "host_computation_as_data",
                format!(
                    "the `let` at checked path {path:?} binds a HostIO computation; native code \
                     would perform it there and cannot keep it as data"
                ),
            ));
        }
        let mut value_path = path.to_vec();
        value_path.push(17);
        let mut body_path = path.to_vec();
        body_path.push(18);
        let remap = branch_remap.cloned().unwrap_or_default();
        let of_name = remap.enter_name(value);
        let value = match of_name {
            Some(_) => None,
            None => Some(Box::new(lower_checked_host_value(
                value,
                declarations,
                semantic,
                stack,
                root,
                context_depth,
                spine,
                branch_remap,
                &value_path,
                native_plans.as_deref_mut(),
                parent_oriented_frame,
            )?)),
        };
        let inner = of_name.unwrap_or_else(|| remap.enter_binding(false));
        let body = lower_checked_host_computation(
            body,
            declarations,
            semantic,
            stack,
            root,
            context_depth + 1,
            spine,
            Some(&inner),
            &body_path,
            native_plans,
            parent_oriented_frame,
        )?;
        return Ok(match value {
            Some(value) => RuntimeExpr::Let {
                value,
                body: Box::new(body),
            },
            None => body,
        });
    }
    // R2 force site: a bare thunk formal of the owner in host-computation
    // position runs its closure here, again at every force.
    if native_plans
        .as_deref()
        .is_some_and(|plans| plans.host_thunk_spine.is_some())
        && owner_thunk_formal(term, &owner, declarations, semantic, context_depth, branch_remap, &spine.host_io)?
            .is_some()
    {
        let closure = lower_body_term_inner(term, declarations, semantic, stack, root, context_depth, branch_remap)?;
        return Ok(RuntimeExpr::Call {
            callee: Box::new(closure),
            args: Vec::new(),
        });
    }
    if let Some((slot_template_id, ih_node_id, arguments)) =
        computational_ih_application_spine(term, branch_remap)
    {
        let plans = native_plans.as_deref_mut().ok_or_else(|| {
            expression_lowering_error(
                root,
                "checked_computational_ih_plan_missing",
                "computational IH application reached native lowering without checked metadata",
            )
        })?;
        let call_template_id = plans.consume_computational_ih_call(
            &owner,
            slot_template_id,
            ih_node_id,
            arguments.len(),
            ComputationalIHConsumptionRoute::CheckedHostComputationTail,
            path,
            parent_oriented_frame,
        )?;
        let (de_bruijn_index, child) = result_occurrence(term_application_head(term));
        let binder_morphism = checked_computational_ih_binder_morphism(
            root,
            branch_remap,
            slot_template_id,
            de_bruijn_index,
            child,
        )?;
        let runtime_index = branch_remap
            .and_then(|remap| remap.runtime_index_of_child(de_bruijn_index, child))
            .ok_or_else(|| {
                expression_lowering_error(
                    root,
                    "checked_computational_ih_runtime_binding",
                    "checked computational IH has no runtime binder",
                )
            })?;
        let authority = plans.performed_members.clone();
        let mut args = Vec::with_capacity(arguments.len());
        for (argument_index, argument) in arguments.into_iter().enumerate() {
            let mut argument_path = path.to_vec();
            argument_path.extend([3, argument_index as u64]);
            let argument = lower_checked_host_value(
                argument,
                declarations,
                semantic,
                stack,
                root,
                context_depth,
                spine,
                branch_remap,
                &argument_path,
                Some(&mut *plans),
                parent_oriented_frame,
            )?;
            refuse_performing_argument(root, &argument, &argument_path, authority.as_ref())?;
            refuse_performing_function(root, &argument, &argument_path, authority.as_ref())?;
            args.push(argument);
        }
        let callee = RuntimeExpr::Var(u32::try_from(runtime_index).map_err(|_| {
            expression_lowering_error(
                root,
                "variable_index_overflow",
                "computational IH runtime index does not fit runtime IR",
            )
        })?);
        let body = RuntimeExpr::Call {
            callee: Box::new(callee),
            args,
        };
        return Ok(RuntimeExpr::CheckedComputationalIHInvocation {
            call_template_id,
            checked_occurrence_path: path.to_vec(),
            kind: ComputationalIHConsumptionRoute::CheckedHostComputationTail.runtime_kind(),
            binder_morphism,
            body: Box::new(body),
        });
    }
    if let CheckedCoreBodyTerm::Match(view) = term {
        return lower_checked_host_match(
            view,
            declarations,
            semantic,
            stack,
            root,
            context_depth,
            spine,
            branch_remap,
            path,
            native_plans,
            parent_oriented_frame,
            &[],
        );
    }
    if let Some((symbol, level_args, arguments)) = direct_application_spine(term) {
        reject_level_args(root, level_args)?;
        if let Some(declaration) = declarations.get(symbol) {
            let mut declaration_body = &declaration.body;
            let mut erased_parameters = Vec::new();
            while erased_parameters.len() < arguments.len() {
                let CheckedCoreBodyTerm::Lambda {
                    body,
                    erased_parameter,
                    ..
                } = declaration_body
                else {
                    break;
                };
                erased_parameters.push(*erased_parameter);
                declaration_body = body;
            }
            if erased_parameters.len() == arguments.len()
                && !stack.contains(symbol)
                && !emitted_member(semantic, symbol)
            {
                let required =
                    member_host_arguments(semantic, symbol, declarations, Some(&spine.host_io))?;
                let authority = native_plans.as_deref().and_then(|plans| plans.performed_members.clone());
                let mut values = Vec::new();
                for (argument_index, (argument, erased)) in
                    arguments.iter().zip(&erased_parameters).enumerate()
                {
                    if *erased {
                        if !matches!(*argument, CheckedCoreBodyTerm::ErasedOmegaSubterm) {
                            return Err(expression_lowering_error(
                                root,
                                "erased_argument_not_omega",
                                "erased binder has an executable argument",
                            ));
                        }
                        continue;
                    }
                    let mut argument_path = path.to_vec();
                    argument_path.extend([4, argument_index as u64]);
                    let arity = required.get(&argument_index).copied();
                    let (argument, certified) = lower_host_member_argument(
                        argument,
                        arity,
                        declarations,
                        semantic,
                        stack,
                        root,
                        context_depth,
                        spine,
                        branch_remap,
                        &argument_path,
                        native_plans.as_deref_mut(),
                        parent_oriented_frame,
                    )?;
                    if arity.is_some() && !certified {
                        return Err(refuse_uncertified_host_argument(root, symbol, argument_index));
                    }
                    refuse_performing_argument(root, &argument, &argument_path, authority.as_ref())?;
                    if arity.is_none() {
                        refuse_performing_function(root, &argument, &argument_path, authority.as_ref())?;
                    }
                    values.push(argument);
                }
                let mut inner_remap = branch_remap.cloned().unwrap_or_default();
                for erased in &erased_parameters {
                    inner_remap = inner_remap.enter_binding(*erased);
                }
                inner_remap.host_formal_base = context_depth;
                if native_plans.as_deref().is_some_and(|plans| plans.performed_members.is_some()) {
                    refuse_kept_host_formals(semantic, symbol, declarations, spine)?;
                }
                stack.push(symbol.clone());
                let lowered = lower_checked_host_computation(
                    declaration_body,
                    declarations,
                    semantic,
                    stack,
                    root,
                    context_depth + erased_parameters.len(),
                    spine,
                    Some(&inner_remap),
                    &{
                        let mut p = path.to_vec();
                        p.extend([2, ken_runtime::fnv1a_64(symbol.to_string().as_bytes())]);
                        p
                    },
                    native_plans.as_deref_mut(),
                    parent_oriented_frame,
                );
                stack.pop();
                let mut lowered = lowered?;
                for (index, value) in values.into_iter().enumerate().rev() {
                    lowered = RuntimeExpr::Let {
                        value: Box::new(shift_runtime_vars(value, index as u32, 0)),
                        body: Box::new(lowered),
                    };
                }
                return Ok(lowered);
            }
        }
        if emitted_member(semantic, symbol) {
            if let Some(plans) = native_plans.as_deref_mut() {
                if let Some(call) = lower_emitted_member_call(
                    term,
                    declarations,
                    semantic,
                    stack,
                    root,
                    context_depth,
                    branch_remap,
                    path,
                    plans,
                    parent_oriented_frame,
                    Some(spine),
                )? {
                    refuse_unperformed_host_answer(
                        root,
                        symbol,
                        arguments.len(),
                        declarations,
                        spine,
                        plans.performed_members.as_ref(),
                    )?;
                    return Ok(call);
                }
            }
            return if let Some(plans) = native_plans.as_deref_mut() {
                lower_body_term_with_plans(
                    term,
                    declarations,
                    semantic,
                    stack,
                    root,
                    context_depth,
                    branch_remap,
                    path,
                    plans,
                    parent_oriented_frame,
                )
            } else {
                lower_body_term_inner(
                    term,
                    declarations,
                    semantic,
                    stack,
                    root,
                    context_depth,
                    branch_remap,
                )
            };
        }
    }
    if let Some((constructor, args)) = constructor_application_spine(term) {
        if constructor.symbol == spine.ret {
            let value_index = args.len().checked_sub(1).ok_or_else(|| {
                expression_lowering_error(root, "host_ret_arity", "Ret is missing its value")
            })?;
            let value = args[value_index];
            // A checked HostIO return payload is still an ordinary runtime value.
            // It can contain a computational match after normalization, so keep
            // the native plan collector attached while lowering it.
            let mut value_path = path.to_vec();
            value_path.extend([4, value_index as u64]);
            if native_plans.as_deref().is_some_and(|plans| plans.performed_members.is_some()) {
                // The parameter before the value is the answer's checked type.
                let answer_type = match value_index.checked_sub(1).map(|index| args[index]) {
                    Some(
                        CheckedCoreBodyTerm::ErasedConstructorArgument { term }
                        | CheckedCoreBodyTerm::CarriedTypeArgument { term },
                    ) => term,
                    _ => {
                        return Err(expression_lowering_error(
                            root,
                            "host_ret_arity",
                            "Ret is missing its answer's type",
                        ))
                    }
                };
                if is_host_io_type(answer_type, semantic, root, &spine.host_io, Some(&spine.ret))? {
                    return Err(expression_lowering_error(
                        root,
                        "host_computation_as_data",
                        format!(
                            "the answer at checked path {value_path:?} is a HostIO computation; \
                             native code would perform it there and cannot keep it as data"
                        ),
                    ));
                }
            }
            let value = lower_checked_host_value(
                value,
                declarations,
                semantic,
                stack,
                root,
                context_depth,
                spine,
                branch_remap,
                &value_path,
                native_plans.as_deref_mut(),
                parent_oriented_frame,
            )?;
            if let Some(plans) = native_plans {
                plans.left_out_ret = true;
            }
            return Ok(value);
        }
        if constructor.symbol == spine.vis {
            if args.len() < 2 {
                return Err(expression_lowering_error(
                    root,
                    "host_vis_arity",
                    "Vis is missing its operation or continuation",
                ));
            }
            let operation_term = args[args.len() - 2];
            let continuation = args[args.len() - 1];
            let entry = host_operation_entry(&args, spine, root)?;
            // The operands go first: the plan counts the matches of a body in
            // source order, and an operand stands before the continuation.
            let operation = match select_checked_host_operation(operation_term, &entry, spine, root, true)? {
                CheckedHostOperationSelection::Static(decoded) => {
                    let runtime_args = &decoded.args[decoded.constructor.family_parameter_count..];
                    let (capability, semantic_args) =
                        if decoded.operation.takes_capability_operand() {
                            let (cap, rest) = runtime_args.split_first().ok_or_else(|| {
                                expression_lowering_error(
                                    root,
                                    "host_capability_shape",
                                    "FS operation is missing its live capability operand",
                                )
                            })?;
                            let value = lower_host_operand(
                                cap,
                                0,
                                declarations,
                                semantic,
                                stack,
                                root,
                                context_depth,
                                branch_remap,
                                path,
                                native_plans.as_deref_mut(),
                                parent_oriented_frame,
                            )?;
                            (
                                Some(RuntimeCapabilityUse {
                                    identity: spine.capability.to_string(),
                                    value: Box::new(value),
                                }),
                                rest,
                            )
                        } else {
                            (None, runtime_args)
                        };
                    // Both checked release constructors are indexed by resource kind
                    // in the checked family, but that index is type-level protocol evidence,
                    // not a second runtime operand.  The canonical host operation still
                    // receives exactly the opaque resource token it has always used.
                    let semantic_args = if decoded.operation == ken_host::HostOpV1::ResourceRelease {
                        semantic_args.get(1..).ok_or_else(|| {
                            expression_lowering_error(
                                root,
                                "resource_release_shape",
                                "ResourceRelease is missing its indexed resource operand",
                            )
                        })?
                    } else {
                        semantic_args
                    };
                    let first_operand = runtime_args.len() - semantic_args.len();
                    let args = semantic_args
                        .iter()
                        .enumerate()
                        .map(|(index, argument)| {
                            lower_host_operand(
                                argument,
                                first_operand + index,
                                declarations,
                                semantic,
                                stack,
                                root,
                                context_depth,
                                branch_remap,
                                path,
                                native_plans.as_deref_mut(),
                                parent_oriented_frame,
                            )
                        })
                        .collect::<Result<Vec<_>, _>>()?;
                    let args = normalize_take_stdin_args(&decoded.constructor.symbol, spine, args);
                    LoweredHostOperation::Static { decoded, capability, args }
                }
                CheckedHostOperationSelection::RuntimeSelected => {
                    LoweredHostOperation::RuntimeSelected(lower_data_without_plans(
                        operation_term,
                        declarations,
                        semantic,
                        stack,
                        root,
                        context_depth,
                        branch_remap,
                        path,
                        native_plans.as_deref(),
                    )?)
                }
            };
            let continuation_body = if let CheckedCoreBodyTerm::Lambda { body, .. } = continuation {
                lower_checked_host_computation(
                    body,
                    declarations,
                    semantic,
                    stack,
                    root,
                    context_depth + 1,
                    spine,
                    branch_remap
                        .map(|remap| remap.enter_binding(false))
                        .as_ref(),
                    &{
                        let mut p = path.to_vec();
                        p.push(3);
                        p
                    },
                    native_plans.as_deref_mut(),
                    parent_oriented_frame,
                )?
            } else if let Some((slot_template_id, ih_node_id, arguments)) =
                computational_ih_application_spine(continuation, branch_remap)
            {
                let plans = native_plans.as_deref_mut().ok_or_else(|| {
                    expression_lowering_error(
                        root,
                        "checked_computational_ih_plan_missing",
                        "computational IH continuation reached native lowering without checked metadata",
                    )
                })?;
                let mut continuation_path = path.to_vec();
                continuation_path.push(3);
                // ⭐ The Host-`Vis` route appends the host result below, so the
                // application it emits is one operand longer than the one the
                // source wrote. ⛔ The seed binding still uses the source count;
                // the extra operand travels as the ROUTE, never as a number.
                let call_template_id = plans.consume_computational_ih_call(
                    &owner,
                    slot_template_id,
                    ih_node_id,
                    arguments.len(),
                    ComputationalIHConsumptionRoute::CheckedHostVisContinuation,
                    &continuation_path,
                    parent_oriented_frame,
                )?;
                let (de_bruijn_index, child) = result_occurrence(term_application_head(continuation));
                let binder_morphism = checked_computational_ih_binder_morphism(
                    root,
                    branch_remap,
                    slot_template_id,
                    de_bruijn_index,
                    child,
                )?;
                let runtime_index = branch_remap
                    .and_then(|remap| remap.runtime_index_of_child(de_bruijn_index, child))
                    .ok_or_else(|| {
                        expression_lowering_error(
                            root,
                            "checked_computational_ih_runtime_binding",
                            "checked computational IH continuation has no runtime binder",
                        )
                    })?;
                let callee = shift_runtime_vars(
                    RuntimeExpr::Var(u32::try_from(runtime_index).map_err(|_| {
                        expression_lowering_error(
                            root,
                            "variable_index_overflow",
                            "computational IH runtime index does not fit runtime IR",
                        )
                    })?),
                    1,
                    0,
                );
                let mut args = Vec::with_capacity(arguments.len() + 1);
                for (argument_index, argument) in arguments.into_iter().enumerate() {
                    let mut argument_path = continuation_path.clone();
                    argument_path.extend([3, argument_index as u64]);
                    args.push(shift_runtime_vars(
                        lower_checked_host_value(
                            argument,
                            declarations,
                            semantic,
                            stack,
                            root,
                            context_depth,
                            spine,
                            branch_remap,
                            &argument_path,
                            Some(&mut *plans),
                            parent_oriented_frame,
                        )?,
                        1,
                        0,
                    ));
                }
                // **The injected host result** -- the one operand
                // [`ComputationalIHConsumptionRoute::CheckedHostVisContinuation`]
                // declares, and the reason this route's template arity exceeds
                // its source binding count by exactly one.
                //
                // ⛔ **No local assertion is written here on purpose.** A check
                // that the emitted length equals `arguments.len() + 1` would
                // compare this route's arithmetic against itself, and would go
                // on passing if the template were built from a different number
                // entirely. The independent oracle is the Runtime marker gate,
                // which compares this `Call`'s length against the arity in the
                // plan -- a value produced by the other side of the seam, and
                // one that refuses before a function is defined.
                args.push(RuntimeExpr::Var(0));
                RuntimeExpr::CheckedComputationalIHInvocation {
                    call_template_id,
                    checked_occurrence_path: continuation_path,
                    kind: ComputationalIHConsumptionRoute::CheckedHostVisContinuation
                        .runtime_kind(),
                    binder_morphism: binder_morphism.shifted_runtime(1, 0).ok_or_else(|| {
                        expression_lowering_error(
                            root,
                            "variable_index_overflow",
                            "computational IH runtime binder shift overflows",
                        )
                    })?,
                    body: Box::new(RuntimeExpr::Call {
                        callee: Box::new(callee),
                        args,
                    }),
                }
            } else {
                let callee = lower_body_term_inner(
                    continuation,
                    declarations,
                    semantic,
                    stack,
                    root,
                    context_depth,
                    branch_remap,
                )?;
                apply_runtime_callee(shift_runtime_vars(callee, 1, 0), vec![RuntimeExpr::Var(0)])
            };
            let (decoded, capability, args) = match operation {
                LoweredHostOperation::Static { decoded, capability, args } => {
                    (decoded, capability, args)
                }
                LoweredHostOperation::RuntimeSelected(operation) => {
                    return lower_runtime_selected_host_operation(
                        operation,
                        continuation_body,
                        semantic,
                        spine,
                        root,
                        &entry,
                    );
                }
            };
            // The static HostIO route executes an Effect, not the checked
            // operation Construct. Bind its checked node once on that Effect;
            // the generic Construct route uses the same pending map.
            #[cfg(test)]
            let skip_static_acquire = OMIT_STATIC_ACQUIRE_MARK.with(std::cell::Cell::get);
            #[cfg(not(test))]
            let skip_static_acquire = false;
            let bracket_acquire = if skip_static_acquire {
                None
            } else {
                native_plans
                    .as_deref_mut()
                    .map(|plans| plans.consume_bracket_constructor(&owner, decoded.constructor))
                    .transpose()?
                    .flatten()
                    .map(Box::new)
            };
            if let Some(mark) = &bracket_acquire {
                if mark.role != ken_runtime::CheckedBracketMarkRole::Acquire {
                    return Err(expression_lowering_error(
                        root,
                        "checked_bracket_marker_wrong_route",
                        "a finalizer checked node reached the static acquire Effect",
                    ));
                }
            }
            return Ok(RuntimeExpr::Let {
                value: Box::new(RuntimeExpr::Effect {
                    family: decoded.constructor.family_symbol.to_string(),
                    operation: decoded.operation,
                    capability,
                    args,
                    bracket_acquire,
                }),
                body: Box::new(continuation_body),
            });
        }
    }
    if let Some((view, arguments)) = recursive_application_spine(term) {
        let occurrence = native_plans
            .as_deref_mut()
            .map(|plans| {
                plans.consume_recursive_invocation(
                    &owner,
                    view,
                    arguments.len(),
                    path,
                    parent_oriented_frame,
                )
            })
            .transpose()?;
        let callee = lower_recursive_declaration_call(view, declarations, root)?;
        let authority = native_plans.as_deref().and_then(|plans| plans.performed_members.clone());
        let demanded = if native_plans.is_some() {
            demanded_host_formals(semantic, &view.symbol, declarations, &spine.host_io)?
        } else {
            BTreeMap::new()
        };
        let args = recursive_runtime_arguments(view, arguments, declarations, root)?
            .into_iter()
            .map(|(argument_index, argument)| {
                let mut argument_path = occurrence
                    .as_ref()
                    .map_or_else(|| path.to_vec(), |call| call.path.clone());
                argument_path.extend([5, argument_index as u64]);
                if let Some(plans) = native_plans.as_deref_mut() {
                    if let Some(thunk) = lower_thunk_argument(
                        &view.symbol, argument_index, argument, declarations, semantic, stack, root,
                        context_depth, branch_remap, &argument_path, plans,
                    )? {
                        refuse_performing_argument(root, &thunk, &argument_path, authority.as_ref())?;
                        return Ok(thunk);
                    }
                }
                // The callee reads this formal's answer as performed. A closure
                // lowered as data would lose its effects.
                let arity = demanded.get(&argument_index).copied();
                let passed_on = match arity {
                    Some(arity) => passes_certified_formal(
                        argument, arity, &owner, declarations, semantic, context_depth,
                        branch_remap, &spine.host_io,
                    )?,
                    None => false,
                };
                let (argument, certified) = lower_host_member_argument(
                    argument,
                    arity,
                    declarations,
                    semantic,
                    stack,
                    root,
                    context_depth,
                    spine,
                    branch_remap,
                    &argument_path,
                    native_plans.as_deref_mut(),
                    parent_oriented_frame,
                )?;
                if arity.is_some() && !certified && !passed_on {
                    return Err(refuse_uncertified_host_argument(root, &view.symbol, argument_index));
                }
                refuse_performing_argument(root, &argument, &argument_path, authority.as_ref())?;
                if arity.is_none() {
                    refuse_performing_function(root, &argument, &argument_path, authority.as_ref())?;
                }
                Ok(argument)
            })
            .collect::<Result<Vec<_>, ErasureError>>()?;
        return Ok(match occurrence {
            Some(occurrence) => {
                let runtime_depth = branch_remap
                    .map(|remap| remap.runtime_depth(context_depth))
                    .unwrap_or(context_depth);
                occurrence.lower(callee, args, runtime_depth)
            }
            None => RuntimeExpr::Call {
                callee: Box::new(callee),
                args,
            },
        });
    }
    if native_plans.is_some() {
        if let (Some((index, arguments)), Some(declaration)) =
            (variable_application(term), declarations.get(&owner))
        {
            let (formals, _) = checked_host_formals(declaration)?;
            let Some(depth) = context_depth.checked_sub(branch_remap.map_or(0, |remap| remap.host_formal_base)) else {
                return Err(expression_lowering_error(root, "host_answer_member_type", "missing lexical context for HostIO member"));
            };
            if host_answer_formal(semantic, &owner, &formals, depth, index, arguments.len(), &spine.host_io)?
                .is_some()
            {
                let mut callee = lower_body_term_inner(
                    term_application_head(term), declarations, semantic, stack, root,
                    context_depth, branch_remap,
                )?;
                let authority = native_plans.as_deref().and_then(|plans| plans.performed_members.clone());
                for (index, argument) in arguments.into_iter().enumerate() {
                    let mut argument_path = path.to_vec();
                    argument_path.extend([6, index as u64]);
                    let argument = lower_checked_host_value(
                        argument, declarations, semantic, stack, root, context_depth, spine,
                        branch_remap, &argument_path, native_plans.as_deref_mut(), parent_oriented_frame,
                    )?;
                    refuse_performing_argument(root, &argument, &argument_path, authority.as_ref())?;
                    refuse_performing_function(root, &argument, &argument_path, authority.as_ref())?;
                    callee = apply_runtime_callee(callee, vec![argument]);
                }
                return Ok(callee);
            }
        }
    }
    let what = if matches!(term, CheckedCoreBodyTerm::Variable { .. }) {
        "the continuation returns a variable that may hold a computation; native code cannot \
         list the steps in it"
    } else {
        "normalized HostIO body is neither identity-checked Ret nor Vis"
    };
    Err(expression_lowering_error(root, "unrecognized_checked_host_computation", what))
}

/// The Ret branch of an outer bind that must run inside its scrutinee's Ret
/// arm: `bind (bind m k1) k2` where `m` holds a region's Finalizer but not its
/// Acquire. Keyed on checked shape and region identity only, so both erasure
/// passes decide alike. Two kinds of step are excluded, because a release would
/// take the static Effect route: a `k1` or `k2` that holds a release without
/// its Acquire, and one that ends in a whole bracket no bind consumes.
fn split_left_nested_bind_ret(
    view: &checked_core::CheckedCoreMatchView,
    computational: bool,
    owner: &StableSymbol,
    spine: &CheckedHostSpineV1,
    plans: Option<&NativeLoweringPlanCollector>,
    root: &StableSymbol,
) -> Result<Option<usize>, ErasureError> {
    let (true, Some(plans), CheckedCoreBodyTerm::Match(inner)) =
        (computational, plans, &*view.scrutinee)
    else {
        return Ok(None);
    };
    if inner.family_symbol != view.family_symbol
        || !match_uses_computational_recursive_hypothesis(inner, root)?
    {
        return Ok(None);
    }
    let (Some(outer_ret), Some(inner_ret)) = (
        left_nested_bind_ret_branch(view, spine),
        left_nested_bind_ret_branch(inner, spine),
    ) else {
        return Ok(None);
    };
    let runs_in_direct_style = |step: &CheckedCoreBodyTerm| {
        !plans.splits_region(owner, step) && !plans.ends_in_a_release(owner, step, spine)
    };
    Ok((plans.splits_region(owner, &inner.scrutinee)
        && runs_in_direct_style(&inner.branches[inner_ret].method)
        && runs_in_direct_style(&view.branches[outer_ret].method))
        .then_some(outer_ret))
}

/// The outer bind of a left-nested pair `bind (bind m k1) k2`, to be run after
/// the Ret arm of the inner one. Its Ret method keeps the occurrence path and
/// the binders of the place it was checked in.
#[derive(Clone, Copy)]
struct AfterRet<'a> {
    view: &'a checked_core::CheckedCoreMatchView,
    ret_branch: usize,
    path: &'a [u64],
    context_depth: usize,
    branch_remap: Option<&'a BranchBinderRemap>,
}

/// These routes consume the match whole and have no Ret arm to continue in.
fn refuse_dropped_after_ret(
    root: &StableSymbol,
    after: &[AfterRet<'_>],
) -> Result<(), ErasureError> {
    if after.is_empty() {
        return Ok(());
    }
    Err(expression_lowering_error(
        root,
        "left_nested_bind_continuation_dropped",
        "the outer step of a left-nested bind reached a route that does not run it",
    ))
}

/// Lowers a match in host-computation position. `after` holds the outer binds
/// that continue from this match's Ret arm, the outermost first; it is empty
/// unless this match is the scrutinee of a left-nested bind.
#[allow(clippy::too_many_arguments)]
fn lower_checked_host_match(
    view: &checked_core::CheckedCoreMatchView,
    declarations: &BTreeMap<StableSymbol, checked_core::CheckedCoreDeclarationBodyView>,
    semantic: &checked_core::CheckedCoreSemanticInputs,
    stack: &mut Vec<StableSymbol>,
    root: &StableSymbol,
    context_depth: usize,
    spine: &CheckedHostSpineV1,
    branch_remap: Option<&BranchBinderRemap>,
    path: &[u64],
    mut native_plans: Option<&mut NativeLoweringPlanCollector>,
    parent_oriented_frame: Option<u64>,
    after: &[AfterRet<'_>],
) -> Result<RuntimeExpr, ErasureError> {
    let owner = stack
        .last()
        .expect("expression lowering stack always has an owner")
        .clone();
    reject_level_args_for_family(root, &view.level_args, semantic, &view.family_symbol)?;
    let computational = match_uses_computational_recursive_hypothesis(view, root)?;
    // Left-nested bind: lower the inner bind in direct style, so its bare
    // recursive hypothesis takes the checked host Vis-continuation route
    // instead of escaping as data, then bind the Ret payload. Only a
    // scrutinee that is a match on the outer view's own family (checked
    // identity) is a bind of a bind; a data case-split whose arms are host
    // computations keeps main's selected-pending-call route. A scrutinee
    // that holds a region's Finalizer but not its Acquire is excluded here:
    // in direct style that release would reach the static Effect route
    // outside its acquire. A whole region in the scrutinee reroutes; its
    // Acquire then takes the static acquire route.
    let left_nested_ret = match native_plans.as_deref() {
        Some(plans) if computational => direct_left_nested_bind_ret(view, &owner, spine, plans),
        _ => None,
    };
    // A scrutinee that splits a region stays on the data route, which cannot
    // resume the outer bind when the inner step returns without an effect. By
    // associativity, `bind (bind m k1) k2` is `bind m (λx. bind (k1 x) k2)`:
    // lower the inner match alone and run `k2` at the end of its Ret arm. The
    // release stays in `m`, so it still precedes both steps.
    if let (Some(ret_branch), CheckedCoreBodyTerm::Match(inner), Some(plans)) = (
        split_left_nested_bind_ret(view, computational, &owner, spine, native_plans.as_deref(), root)?,
        &*view.scrutinee,
        native_plans.as_deref_mut(),
    ) {
        // This bind emits no match, so nothing uses its slots.
        plans.retire_performed_bind_match(&owner, view)?;
        let mut scrutinee_path = path.to_vec();
        scrutinee_path.push(0);
        let mut after = after.to_vec();
        after.push(AfterRet { view, ret_branch, path, context_depth, branch_remap });
        return lower_checked_host_match(
            inner,
            declarations,
            semantic,
            stack,
            root,
            context_depth,
            spine,
            branch_remap,
            &scrutinee_path,
            native_plans,
            parent_oriented_frame,
            &after,
        );
    }
    if let (Some(ret_branch), Some(plans)) = (left_nested_ret, native_plans.as_deref_mut()) {
        refuse_dropped_after_ret(root, after)?;
        // This bind emits no match, so nothing uses its slots.
        plans.retire_performed_bind_match(&owner, view)?;
        let mut scrutinee_path = path.to_vec();
        scrutinee_path.push(0);
        let call = lower_checked_host_computation(
            &view.scrutinee,
            declarations,
            semantic,
            stack,
            root,
            context_depth,
            spine,
            branch_remap,
            &scrutinee_path,
            native_plans.as_deref_mut(),
            parent_oriented_frame,
        )?;
        let branch = &view.branches[ret_branch];
        let method =
            peel_match_branch_method(&branch.method, 1, root, &branch.constructor.symbol)?;
        let remap =
            branch_remap.cloned().unwrap_or_default().enter_match(1, 0, computational, Vec::new());
        let mut body_path = path.to_vec();
        body_path.extend([1, ret_branch as u64]);
        let body = lower_checked_host_computation(
            method,
            declarations,
            semantic,
            stack,
            root,
            context_depth + 1,
            spine,
            Some(&remap),
            &body_path,
            native_plans.as_deref_mut(),
            parent_oriented_frame,
        )?;
        return Ok(RuntimeExpr::Let { value: Box::new(call), body: Box::new(body) });
    }
    if let Some(plans) = native_plans.as_deref_mut() {
        let mut scrutinee_path = path.to_vec();
        scrutinee_path.push(0);
        if let Some((call, ret_branch)) = performed_bind_call(
            view,
            computational,
            declarations,
            semantic,
            stack,
            root,
            context_depth,
            branch_remap,
            &scrutinee_path,
            plans,
            parent_oriented_frame,
            Some(spine),
        )? {
            refuse_dropped_after_ret(root, after)?;
            let branch = &view.branches[ret_branch];
            let method =
                peel_match_branch_method(&branch.method, 1, root, &branch.constructor.symbol)?;
            let remap = branch_remap.cloned().unwrap_or_default().enter_match(
                1,
                0,
                computational,
                Vec::new(),
            );
            let body = lower_checked_host_computation(
                method,
                declarations,
                semantic,
                stack,
                root,
                context_depth + 1,
                spine,
                Some(&remap),
                &{
                    let mut p = path.to_vec();
                    p.extend([1, ret_branch as u64]);
                    p
                },
                native_plans.as_deref_mut(),
                parent_oriented_frame,
            )?;
            return Ok(RuntimeExpr::Let {
                value: Box::new(call),
                body: Box::new(body),
            });
        }
        // Rule two on the host route: the same shared gate as the body
        // route, so a split bind reached through host lowering is consumed
        // in direct style instead of falling to the data route.
        let thunk_scrutinee = plans.host_thunk_spine.is_some()
            && owner_thunk_formal(
                &view.scrutinee,
                &owner,
                declarations,
                semantic,
                context_depth,
                branch_remap,
                &spine.host_io,
            )?
            .is_some();
        if let Some(ret_branch) = performed_split_bind_ret(
            view,
            computational,
            declarations,
            semantic,
            &*plans,
            spine,
            &owner,
            root,
            RuleTwoRoute::Host,
            thunk_scrutinee,
            context_depth,
            branch_remap,
            path,
        )? {
            refuse_dropped_after_ret(root, after)?;
            let place = plans.planned_place(&owner, path);
            plans.performed_splits.insert(place);
            // This bind emits no match, so nothing uses its slots.
            plans.retire_performed_bind_match(&owner, view)?;
            let call = lower_checked_host_computation(
                &view.scrutinee,
                declarations,
                semantic,
                stack,
                root,
                context_depth,
                spine,
                branch_remap,
                &scrutinee_path,
                native_plans.as_deref_mut(),
                parent_oriented_frame,
            )?;
            let branch = &view.branches[ret_branch];
            let method =
                peel_match_branch_method(&branch.method, 1, root, &branch.constructor.symbol)?;
            let remap = branch_remap.cloned().unwrap_or_default().enter_match(
                1,
                0,
                computational,
                Vec::new(),
            );
            let mut body_path = path.to_vec();
            body_path.extend([1, ret_branch as u64]);
            let body = lower_checked_host_computation(
                method,
                declarations,
                semantic,
                stack,
                root,
                context_depth + 1,
                spine,
                Some(&remap),
                &body_path,
                native_plans.as_deref_mut(),
                parent_oriented_frame,
            )?;
            return Ok(RuntimeExpr::Let {
                value: Box::new(call),
                body: Box::new(body),
            });
        }
    }
    if let Some(plans) = native_plans.as_deref_mut() {
        let case_owner = plans.plan_declaration(&owner).to_string();
        plans
            .oriented
            .case_split_paths
            .insert((case_owner, path.to_vec()));
    }
    let pending_oriented_frame = if computational {
        native_plans
            .as_deref_mut()
            .map(|plans| {
                let plan_owner = plans.plan_declaration(&owner);
                plans
                    .oriented
                    .begin_match(&plan_owner, path, parent_oriented_frame, view)
            })
            .transpose()?
            .flatten()
    } else {
        None
    };
    let nested_oriented_parent = pending_oriented_frame
        .as_ref()
        .map(|pending| pending.frame_id)
        .or(parent_oriented_frame);
    let branch_slot_templates = if let (Some(plans), Some(pending)) =
        (native_plans.as_deref_mut(), pending_oriented_frame.as_ref())
    {
        plans.consume_computational_ih_slots(&owner, view, path, pending.frame_id)?
    } else {
        vec![Vec::new(); view.branches.len()]
    };
    let scrutinee = if let Some(plans) = native_plans.as_deref_mut() {
        let mut scrutinee_path = path.to_vec();
        scrutinee_path.push(0);
        // Certify only while classifying. In the real pass, performed_bind_call
        // consumes performing binds, and data calls here must stay uncertified.
        let scrutinee_spine = plans.performed_members.is_none().then_some(spine);
        let emitted_call = if computational {
            lower_emitted_member_call(
                &view.scrutinee,
                declarations,
                semantic,
                stack,
                root,
                context_depth,
                branch_remap,
                &scrutinee_path,
                plans,
                nested_oriented_parent,
                scrutinee_spine,
            )?
        } else {
            None
        };
        match emitted_call {
            Some(call) => call,
            None => {
                let saved = plans.host_scrutinee_spine.replace(spine.clone());
                // This match is performed; a bind performs its scrutinee.
                plans.performed_here =
                    computational && checked_bind_ret_case(view, &spine.ret).is_some();
                let lowered = lower_body_term_with_plans(
                    &view.scrutinee,
                    declarations,
                    semantic,
                    stack,
                    root,
                    context_depth,
                    branch_remap,
                    &scrutinee_path,
                    plans,
                    nested_oriented_parent,
                );
                plans.host_scrutinee_spine = saved;
                lowered?
            }
        }
    } else {
        lower_body_term_inner(
            &view.scrutinee,
            declarations,
            semantic,
            stack,
            root,
            context_depth,
            branch_remap,
        )?
    };
    let mut cases = Vec::with_capacity(view.branches.len());
    for (branch_index, branch) in view.branches.iter().enumerate() {
        let constructor = view.runtime_constructor(branch_index);
        reject_level_args_for_family(
            root,
            &constructor.level_args,
            semantic,
            &constructor.family_symbol,
        )?;
        require_expression_supported(
            root,
            &constructor.family_symbol,
            &constructor.family_lowerability,
            "data_lowerability_blocked",
        )?;
        require_expression_supported(
            root,
            &constructor.symbol,
            &constructor.constructor_lowerability,
            "constructor_lowerability_blocked",
        )?;
        let slot_markers = branch_slot_templates[branch_index].clone();
        let slot_templates = slot_markers
            .iter()
            .map(|(slot_template_id, _)| *slot_template_id)
            .collect::<Vec<_>>();
        let checked_occurrence_paths = slot_markers
            .into_iter()
            .map(|(_, path)| path)
            .collect::<Vec<_>>();
        let (method, source_binders, remap) = enter_match_branch_with_lifted_positions(
            &branch.method,
            &branch.constructor,
            constructor,
            view.lifted_host_positions(branch_index),
            computational,
            slot_templates.clone(),
            view.convoy_erased_proof_binder,
            branch_remap,
            root,
        )?;
        let body = lower_checked_host_computation(
            method,
            declarations,
            semantic,
            stack,
            root,
            context_depth + source_binders,
            spine,
            Some(&remap),
            &{
                let mut p = path.to_vec();
                p.extend([1, branch_index as u64]);
                p
            },
            native_plans.as_deref_mut(),
            nested_oriented_parent,
        )?;
        let body = if constructor.symbol == spine.ret {
            after.iter().rev().try_fold(body, |value, outer| {
                let branch = &outer.view.branches[outer.ret_branch];
                let method =
                    peel_match_branch_method(&branch.method, 1, root, &branch.constructor.symbol)?;
                // This arm's fields are in scope at run time, but the outer
                // method was checked outside them.
                let remap = outer
                    .branch_remap
                    .cloned()
                    .unwrap_or_default()
                    .enter_match_fields(0, source_binders, Vec::new(), 0, Vec::new())
                    .enter_match(1, 0, true, Vec::new());
                let mut body_path = outer.path.to_vec();
                body_path.extend([1, outer.ret_branch as u64]);
                let body = lower_checked_host_computation(
                    method,
                    declarations,
                    semantic,
                    stack,
                    root,
                    outer.context_depth + 1,
                    spine,
                    Some(&remap),
                    &body_path,
                    native_plans.as_deref_mut(),
                    nested_oriented_parent,
                )?;
                Ok::<_, ErasureError>(RuntimeExpr::Let {
                    value: Box::new(value),
                    body: Box::new(body),
                })
            })?
        } else {
            body
        };
        let body = if slot_templates.is_empty() {
            body
        } else {
            RuntimeExpr::CheckedComputationalIHSlots {
                slot_template_ids: slot_templates,
                checked_occurrence_paths,
                body: Box::new(body),
            }
        };
        let plan_owner = native_plans
            .as_deref()
            .map_or_else(|| owner.clone(), |plans| plans.plan_declaration(&owner));
        cases.push((constructor, runtime_lifted_host_positions(view, branch_index, &plan_owner), body));
    }
    let default = RuntimeTrap {
        code: RuntimeTrapCode::PatternMatchFailure,
        message: "checked HostIO match had no constructor arm".to_string(),
    };
    let runtime = if computational {
        RuntimeExpr::ComputationalMatch {
            scrutinee: Box::new(scrutinee),
            cases: cases
                .into_iter()
                .map(|(constructor, lifted_host_positions, body)| RuntimeComputationalMatchCase {
                    constructor: constructor.symbol.to_string(),
                    argument_binders: constructor.argument_count,
                    recursive_positions: constructor.recursive_positions.clone(),
                    lifted_host_positions,
                    body,
                })
                .collect(),
            default,
        }
    } else {
        RuntimeExpr::Match {
            scrutinee: Box::new(scrutinee),
            cases: cases
                .into_iter()
                .map(|(constructor, _, body)| RuntimeMatchCase {
                    constructor: constructor.symbol.to_string(),
                    binders: constructor.argument_count,
                    body,
                })
                .collect(),
            default,
            borrowed_lane: checked_match_borrowed_lane(view, semantic, root)?,
        }
    };
    let join_site = native_plans
        .as_deref_mut()
        .and_then(|plans| plans.joins.as_mut())
        .map(|joins| joins.record_match(root, path, view, &runtime, semantic))
        .transpose()?
        .flatten();
    let runtime = if let Some(pending) = pending_oriented_frame {
        let frame_id = native_plans
            .as_deref_mut()
            .expect("pending oriented frame has its collector")
            .oriented
            .finish_match(pending, &runtime)?;
        RuntimeExpr::CheckedSubcontinuationFrame {
            frame_id,
            body: Box::new(runtime),
        }
    } else {
        runtime
    };
    Ok(match join_site {
        Some(site_id) => RuntimeExpr::CheckedJoinSite {
            site_id,
            body: Box::new(runtime),
        },
        None => runtime,
    })
}

/// Canonical ProcessTakePipe has a child and a pipe index. The checked stdin
/// constructor carries only the child; unlike the read constructor it supplies
/// the fixed index at erasure, while constructor identity is still available.
fn normalize_take_stdin_args(
    constructor: &StableSymbol,
    spine: &CheckedHostSpineV1,
    mut args: Vec<RuntimeExpr>,
) -> Vec<RuntimeExpr> {
    if constructor == &spine.process_take_pipe_write_constructor {
        args.push(RuntimeExpr::Value(RuntimeValue::Int(0.into())));
    }
    args
}

#[derive(Debug)]
struct DecodedCheckedHostOperation<'a> {
    operation: ken_host::HostOpV1,
    constructor: &'a checked_core::CheckedCoreConstructorView,
    args: Vec<&'a CheckedCoreBodyTerm>,
}

#[derive(Debug)]
enum CheckedHostOperationSelection<'a> {
    Static(DecodedCheckedHostOperation<'a>),
    RuntimeSelected,
}

/// A host operation whose operands are lowered, waiting for its continuation.
enum LoweredHostOperation<'a> {
    Static {
        decoded: DecodedCheckedHostOperation<'a>,
        capability: Option<RuntimeCapabilityUse>,
        args: Vec<RuntimeExpr>,
    },
    RuntimeSelected(RuntimeExpr),
}

/// The layer at which a Vis node's checked operation enters host decoding,
/// read from the Vis node's own checked operation family E (its first family
/// parameter), never from the operation term's spelling.
#[derive(Clone, Debug, PartialEq, Eq)]
enum HostOperationEntry {
    /// E is the HostIO coproduct (or anything not positively identified as a
    /// leaf family): the existing three-layer decode, unchanged.
    HostIo,
    /// E is exactly one leaf host family (inductive head, no unfolding): the
    /// operation is a constructor of that family with no coproduct injection.
    Leaf(StableSymbol),
}

fn host_operation_entry(
    vis_args: &[&CheckedCoreBodyTerm],
    spine: &CheckedHostSpineV1,
    root: &StableSymbol,
) -> Result<HostOperationEntry, ErasureError> {
    let Some(CheckedCoreBodyTerm::ErasedConstructorArgument { term }) = vis_args.first().copied()
    else {
        return Ok(HostOperationEntry::HostIo);
    };
    let head = checked_core::checked_type_rigid_family_head(term).map_err(|reason| {
        expression_lowering_error(root, "malformed_checked_declaration_body", reason)
    })?;
    Ok(match head {
        Some(family)
            if family == spine.fs_family
                || family == spine.console_family
                || family == spine.clock_family
                || family == spine.entropy_family =>
        {
            HostOperationEntry::Leaf(family)
        }
        _ => HostOperationEntry::HostIo,
    })
}

fn select_checked_host_operation<'a>(
    term: &'a CheckedCoreBodyTerm,
    entry: &HostOperationEntry,
    spine: &CheckedHostSpineV1,
    root: &StableSymbol,
    allow_runtime_selected: bool,
) -> Result<CheckedHostOperationSelection<'a>, ErasureError> {
    match decode_checked_host_operation(term, entry, spine, root) {
        Ok(decoded) => Ok(CheckedHostOperationSelection::Static(decoded)),
        Err(_error)
            if allow_runtime_selected
                && match entry {
                    HostOperationEntry::HostIo => runtime_selected_operation_term(term, spine),
                    HostOperationEntry::Leaf(_) => {
                        matches!(term, CheckedCoreBodyTerm::Variable { .. })
                    }
                } =>
        {
            Ok(CheckedHostOperationSelection::RuntimeSelected)
        }
        Err(error) => Err(error),
    }
}

/// Whether a checked HostIO operation term that static decoding refused is
/// runtime-selected: a neutral variable, or a checked coproduct injection with
/// the spine's exact identity whose payload is itself runtime-selected, along
/// the fixed topology `lower_runtime_selected_host_operation` eliminates --
/// HostIO (FS | ambient), ambient (Console | tail), tail (Clock | Entropy).
/// A constructor of any other identity, an injection past the tail, or any
/// other term shape is not, so its static refusal stands.
fn runtime_selected_operation_term(term: &CheckedCoreBodyTerm, spine: &CheckedHostSpineV1) -> bool {
    fn layer(term: &CheckedCoreBodyTerm, spine: &CheckedHostSpineV1, depth: u8) -> bool {
        if matches!(term, CheckedCoreBodyTerm::Variable { .. }) {
            return true;
        }
        let Some((constructor, args)) = constructor_application_spine(term) else {
            return false;
        };
        let Some(payload) = args.last().copied() else {
            return false;
        };
        if constructor.symbol == spine.in_r && depth < 2 {
            layer(payload, spine, depth + 1)
        } else if constructor.symbol == spine.in_l || constructor.symbol == spine.in_r {
            matches!(payload, CheckedCoreBodyTerm::Variable { .. })
        } else {
            false
        }
    }
    layer(term, spine, 0)
}

fn decode_hostio_coproduct_leaf<'a>(
    term: &'a CheckedCoreBodyTerm,
    spine: &CheckedHostSpineV1,
    root: &StableSymbol,
) -> Result<&'a CheckedCoreBodyTerm, ErasureError> {
    let (outer, outer_args) = constructor_application_spine(term).ok_or_else(|| {
        expression_lowering_error(
            root,
            "host_coproduct_shape",
            format!("HostIO operation is not a checked coproduct constructor: {term:?}"),
        )
    })?;
    let leaf = if outer.symbol == spine.in_l {
        outer_args.last().copied()
    } else if outer.symbol == spine.in_r {
        let ambient = outer_args.last().copied().ok_or_else(|| {
            expression_lowering_error(
                root,
                "host_coproduct_arity",
                "ambient coproduct arm is empty",
            )
        })?;
        let (ambient_arm, ambient_args) =
            constructor_application_spine(ambient).ok_or_else(|| {
                expression_lowering_error(
                    root,
                    "host_coproduct_shape",
                    "ambient operation is not a checked coproduct constructor",
                )
            })?;
        if ambient_arm.symbol == spine.in_l {
            // Coproduct ConsoleOp AmbientTailOp: the left arm is Console.
            ambient_args.last().copied()
        } else if ambient_arm.symbol == spine.in_r {
            // AmbientTailOp is itself Coproduct ClockOp EntropyOp. Static
            // decoding must peel this second layer just as the runtime-selected
            // eliminator below does; stopping at its InL/InR wrapper mistakes a
            // coproduct constructor for the host operation identity.
            let tail = ambient_args.last().copied().ok_or_else(|| {
                expression_lowering_error(
                    root,
                    "host_coproduct_arity",
                    "ambient tail coproduct arm is empty",
                )
            })?;
            let (tail_arm, tail_args) = constructor_application_spine(tail).ok_or_else(|| {
                expression_lowering_error(
                    root,
                    "host_coproduct_shape",
                    "ambient tail operation is not a checked coproduct \
                         constructor",
                )
            })?;
            if tail_arm.symbol != spine.in_l && tail_arm.symbol != spine.in_r {
                return Err(expression_lowering_error(
                    root,
                    "host_coproduct_identity",
                    "ambient tail coproduct constructor identity changed",
                ));
            }
            tail_args.last().copied()
        } else {
            return Err(expression_lowering_error(
                root,
                "host_coproduct_identity",
                "ambient coproduct constructor identity changed",
            ));
        }
    } else {
        return Err(expression_lowering_error(
            root,
            "host_coproduct_identity",
            "HostIO coproduct constructor identity changed",
        ));
    }
    .ok_or_else(|| {
        expression_lowering_error(root, "host_coproduct_arity", "coproduct arm is empty")
    })?;
    Ok(leaf)
}

fn decode_checked_host_operation<'a>(
    term: &'a CheckedCoreBodyTerm,
    entry: &HostOperationEntry,
    spine: &CheckedHostSpineV1,
    root: &StableSymbol,
) -> Result<DecodedCheckedHostOperation<'a>, ErasureError> {
    let leaf = match entry {
        HostOperationEntry::HostIo => decode_hostio_coproduct_leaf(term, spine, root)?,
        HostOperationEntry::Leaf(_) => term,
    };
    let (constructor, args) = constructor_application_spine(leaf).ok_or_else(|| {
        expression_lowering_error(
            root,
            "host_operation_shape",
            "host operation is not a checked constructor application",
        )
    })?;
    let operation = spine
        .operations
        .get(&constructor.symbol)
        .copied()
        .ok_or_else(|| {
            expression_lowering_error(
                root,
                "unknown_host_operation_identity",
                format!("unrecognized checked host operation {}", constructor.symbol),
            )
        })?;
    let expected_family = match crate::export::host_operation_family_v1(operation) {
        crate::export::HostOpFamilyV1::Clock => &spine.clock_family,
        crate::export::HostOpFamilyV1::Console => &spine.console_family,
        crate::export::HostOpFamilyV1::Fs | crate::export::HostOpFamilyV1::Process
        | crate::export::HostOpFamilyV1::Net
        | crate::export::HostOpFamilyV1::Resolve
        | crate::export::HostOpFamilyV1::System => &spine.fs_family,
        crate::export::HostOpFamilyV1::Entropy => &spine.entropy_family,
    };
    if &constructor.family_symbol != expected_family {
        return Err(expression_lowering_error(
            root,
            "host_operation_family_identity",
            "host operation constructor belongs to the wrong checked family",
        ));
    }
    if let HostOperationEntry::Leaf(family) = entry {
        if &constructor.family_symbol != family {
            return Err(expression_lowering_error(
                root,
                "host_operation_family_identity",
                "host operation constructor is not in the checked Vis operation family",
            ));
        }
    }
    let expected = constructor.family_parameter_count + constructor.argument_count;
    if args.len() != expected {
        return Err(expression_lowering_error(
            root,
            "host_operation_arity",
            format!(
                "{} expects {expected} operands, got {}",
                constructor.symbol,
                args.len()
            ),
        ));
    }
    Ok(DecodedCheckedHostOperation {
        operation,
        constructor,
        args,
    })
}

fn lower_runtime_selected_host_operation(
    operation: RuntimeExpr,
    continuation_body: RuntimeExpr,
    semantic: &checked_core::CheckedCoreSemanticInputs,
    spine: &CheckedHostSpineV1,
    root: &StableSymbol,
    entry: &HostOperationEntry,
) -> Result<RuntimeExpr, ErasureError> {
    let leaf_dispatch = |family: &StableSymbol,
                         operation_expr: RuntimeExpr,
                         enclosing_binders: u32|
     -> Result<RuntimeExpr, ErasureError> {
        let data = semantic.data_metadata.get(family).ok_or_else(|| {
            expression_lowering_error(
                root,
                "host_operation_family_identity",
                format!("checked host family {family} has no data metadata"),
            )
        })?;
        let mut cases = Vec::new();
        for constructor in &data.constructors {
            let Some(host_operation) = spine.operations.get(&constructor.symbol).copied() else {
                return Err(expression_lowering_error(
                    root,
                    "unknown_host_operation_identity",
                    format!(
                        "checked host family {family} contains unadmitted constructor {}",
                        constructor.symbol
                    ),
                ));
            };
            let argument_count = constructor.argument_count;
            let argument_shift = u32::try_from(argument_count).map_err(|_| {
                expression_lowering_error(
                    root,
                    "host_operation_arity",
                    "host operation arity does not fit runtime IR",
                )
            })?;
            let expected_family = match crate::export::host_operation_family_v1(host_operation) {
                crate::export::HostOpFamilyV1::Clock => &spine.clock_family,
                crate::export::HostOpFamilyV1::Console => &spine.console_family,
                crate::export::HostOpFamilyV1::Fs | crate::export::HostOpFamilyV1::Process
                | crate::export::HostOpFamilyV1::Net
                | crate::export::HostOpFamilyV1::Resolve
        | crate::export::HostOpFamilyV1::System => &spine.fs_family,
                crate::export::HostOpFamilyV1::Entropy => &spine.entropy_family,
            };
            if family != expected_family {
                return Err(expression_lowering_error(
                    root,
                    "host_operation_family_identity",
                    format!(
                        "operation {} belongs to {family}, expected {expected_family}",
                        constructor.symbol
                    ),
                ));
            }
            let runtime_args = (0..argument_count)
                .map(|index| RuntimeExpr::Var(index as u32))
                .collect::<Vec<_>>();
            let (capability, args) =
                if host_operation.takes_capability_operand() {
                    let mut args = runtime_args.into_iter();
                    let cap = args.next().ok_or_else(|| {
                        expression_lowering_error(
                            root,
                            "host_capability_shape",
                            "FS operation is missing its live capability operand",
                        )
                    })?;
                    (
                        Some(RuntimeCapabilityUse {
                            identity: spine.capability.to_string(),
                            value: Box::new(cap),
                        }),
                        args.collect(),
                    )
                } else if host_operation == ken_host::HostOpV1::ResourceRelease {
                    let resource = runtime_args.get(1).cloned().ok_or_else(|| {
                        expression_lowering_error(
                            root,
                            "resource_release_shape",
                            "ResourceRelease is missing its indexed resource operand",
                        )
                    })?;
                    (None, vec![resource])
                } else {
                    (None, runtime_args)
                };
            let args = normalize_take_stdin_args(&constructor.symbol, spine, args);
            cases.push(RuntimeMatchCase {
                constructor: constructor.symbol.to_string(),
                binders: argument_count,
                body: RuntimeExpr::Let {
                    value: Box::new(RuntimeExpr::Effect {
                        family: family.to_string(),
                        operation: host_operation,
                        capability,
                        args,
                        bracket_acquire: None,
                    }),
                    body: Box::new(shift_runtime_vars(
                        continuation_body.clone(),
                        enclosing_binders + argument_shift,
                        1,
                    )),
                },
            });
        }
        Ok(RuntimeExpr::Match {
            scrutinee: Box::new(operation_expr),
            cases,
            default: RuntimeTrap {
                code: RuntimeTrapCode::PatternMatchFailure,
                message: format!("runtime-selected operation was not in checked family {family}"),
            },
            borrowed_lane: BorrowedLaneAdmission::ByCaseFamily,
        })
    };

    // A leaf-family Vis carries a bare value of that family: dispatch its
    // constructors directly, with no coproduct case binder above the leaf.
    if let HostOperationEntry::Leaf(family) = entry {
        return leaf_dispatch(family, operation, 0);
    }

    // Each nested coproduct Match adds one case binder before its leaf.
    let hostio_leaf_depth = 1;
    let fs = leaf_dispatch(&spine.fs_family, RuntimeExpr::Var(0), hostio_leaf_depth)?;
    let ambient_leaf_depth = hostio_leaf_depth + 1;
    let console = leaf_dispatch(
        &spine.console_family,
        RuntimeExpr::Var(0),
        ambient_leaf_depth,
    )?;
    let tail_leaf_depth = ambient_leaf_depth + 1;
    let clock = leaf_dispatch(&spine.clock_family, RuntimeExpr::Var(0), tail_leaf_depth)?;
    let entropy = leaf_dispatch(&spine.entropy_family, RuntimeExpr::Var(0), tail_leaf_depth)?;
    // The ambient algebra is the closed three-way sum Console + Clock +
    // Entropy, represented as Coproduct ConsoleOp (Coproduct ClockOp
    // EntropyOp). The elimination mirrors that nesting exactly, and lives
    // only here so no other consumer reproduces the topology.
    let clock_or_entropy = RuntimeExpr::Match {
        scrutinee: Box::new(RuntimeExpr::Var(0)),
        cases: vec![
            RuntimeMatchCase {
                constructor: spine.in_l.to_string(),
                binders: 1,
                body: clock,
            },
            RuntimeMatchCase {
                constructor: spine.in_r.to_string(),
                binders: 1,
                body: entropy,
            },
        ],
        default: RuntimeTrap {
            code: RuntimeTrapCode::PatternMatchFailure,
            message: "runtime-selected ambient tail operation had malformed coproduct identity"
                .to_string(),
        },
        borrowed_lane: BorrowedLaneAdmission::ByCaseFamily,
    };
    let ambient = RuntimeExpr::Match {
        scrutinee: Box::new(RuntimeExpr::Var(0)),
        cases: vec![
            RuntimeMatchCase {
                constructor: spine.in_l.to_string(),
                binders: 1,
                body: console,
            },
            RuntimeMatchCase {
                constructor: spine.in_r.to_string(),
                binders: 1,
                body: clock_or_entropy,
            },
        ],
        default: RuntimeTrap {
            code: RuntimeTrapCode::PatternMatchFailure,
            message: "runtime-selected ambient operation had malformed coproduct identity"
                .to_string(),
        },
        borrowed_lane: BorrowedLaneAdmission::ByCaseFamily,
    };
    Ok(RuntimeExpr::Match {
        scrutinee: Box::new(operation),
        cases: vec![
            RuntimeMatchCase {
                constructor: spine.in_l.to_string(),
                binders: 1,
                body: fs,
            },
            RuntimeMatchCase {
                constructor: spine.in_r.to_string(),
                binders: 1,
                body: ambient,
            },
        ],
        default: RuntimeTrap {
            code: RuntimeTrapCode::PatternMatchFailure,
            message: "runtime-selected HostIO operation had malformed coproduct identity"
                .to_string(),
        },
        borrowed_lane: BorrowedLaneAdmission::ByCaseFamily,
    })
}

pub fn emit_proof_erasure_boundary_witness(
    package: &CheckedCorePackage,
    program: &RuntimeProgram,
) -> Result<ProofErasureBoundaryWitness, ErasureError> {
    let expected_targets = program
        .erased_core
        .metadata
        .runtime_declaration_targets
        .clone();
    let record_symbols = package
        .artifact
        .semantic
        .record_sigma_metadata
        .keys()
        .map(ToString::to_string)
        .collect::<BTreeSet<_>>();
    if !record_symbols.is_subset(&expected_targets) {
        return Err(proof_erasure_witness_error(
            ProofErasureBoundaryWitnessStage::WitnessMismatch,
            "runtime_declaration_targets",
            format!(
                "pair-only witness emission cannot distinguish non-target records from missing runtime targets: records={record_symbols:?}, runtime_targets={expected_targets:?}"
            ),
        )
        .into());
    }

    emit_proof_erasure_boundary_witness_with_targets(package, expected_targets, program)
}

pub fn emit_proof_erasure_boundary_witness_for_targets<'a>(
    package: &CheckedCorePackage,
    target_closure: impl IntoIterator<Item = &'a StableSymbol>,
    program: &RuntimeProgram,
) -> Result<ProofErasureBoundaryWitness, ErasureError> {
    let expected_targets = target_closure
        .into_iter()
        .map(ToString::to_string)
        .collect::<BTreeSet<_>>();
    emit_proof_erasure_boundary_witness_with_targets(package, expected_targets, program)
}

fn emit_proof_erasure_boundary_witness_with_targets(
    package: &CheckedCorePackage,
    expected_targets: BTreeSet<String>,
    program: &RuntimeProgram,
) -> Result<ProofErasureBoundaryWitness, ErasureError> {
    validate_checked_core_package(package)?;

    let package_identity = RuntimeArtifactIdentity {
        package_identity: package.header.package_identity.to_string(),
        core_semantic_hash: package.core_semantic_hash,
        artifact_hash: package.artifact_hash,
    };
    let program_identity = RuntimeArtifactIdentity::from_program(program);
    if package_identity != program_identity {
        return Err(proof_erasure_witness_error(
            ProofErasureBoundaryWitnessStage::WitnessIdentity,
            "artifact_identity",
            format!(
                "CheckedCorePackage identity {:?} does not match RuntimeProgram identity {:?}",
                package_identity, program_identity
            ),
        )
        .into());
    }

    let package_facts = proof_erasure_boundary_facts_from_package(package, expected_targets);
    let program_facts = proof_erasure_boundary_facts_from_program(program);
    require_erasure_lane_match(
        &package_facts.runtime_declaration_targets,
        &program_facts.runtime_declaration_targets,
        "runtime_declaration_targets",
    )?;
    require_erasure_lane_match(
        &package_facts.record_field_statuses,
        &program_facts.record_field_statuses,
        "record_field_statuses",
    )?;
    require_erasure_lane_match(
        &package_facts.checked_core_record_field_statuses,
        &program_facts.checked_core_record_field_statuses,
        "checked_core_record_field_statuses",
    )?;
    require_erasure_lane_match(
        &package_facts.lowerability,
        &program_facts.lowerability,
        "lowerability",
    )?;
    require_erasure_lane_match(
        &package_facts.unsupported,
        &program_facts.unsupported,
        "unsupported",
    )?;
    require_erasure_lane_match(
        &package_facts.obligations,
        &program_facts.obligations,
        "obligations",
    )?;
    require_erasure_lane_match(
        &package_facts.obligation_metadata,
        &program_facts.obligation_metadata,
        "obligation_metadata",
    )?;
    require_erasure_lane_match(
        &package_facts.assumptions,
        &program_facts.assumptions,
        "assumptions",
    )?;
    require_erasure_lane_match(
        &package_facts.assumption_trust_metadata,
        &program_facts.assumption_trust_metadata,
        "assumption_trust_metadata",
    )?;
    require_erasure_lane_match(
        &package_facts.trusted_base_delta,
        &program_facts.trusted_base_delta,
        "trusted_base_delta",
    )?;

    let witness = ProofErasureBoundaryWitness {
        artifact: program_identity,
        facts: package_facts,
    };
    validate_proof_erasure_boundary_witness(program, &witness)?;
    Ok(witness)
}

fn reject_reachable_unsupported(
    package: &CheckedCorePackage,
    targets: &[StableSymbol],
) -> Result<(), ErasureError> {
    for target in targets {
        if package.artifact.semantic.unsupported.contains_key(target) {
            return Err(ErasureError::UnsupportedErasure {
                symbol: target.clone(),
                reason: "reachable checked-core unsupported entry".to_string(),
            });
        }
        if let Some(status) = package.artifact.semantic.lowerability.get(target) {
            if status.blocks_lowering() {
                return Err(ErasureError::UnsupportedErasure {
                    symbol: target.clone(),
                    reason: format!("lowerability is blocking: {status:?}"),
                });
            }
        }
    }
    Ok(())
}

fn lower_symbol(
    validated: checked_core::ValidatedCheckedCorePackage<'_>,
    target_closure: &[StableSymbol],
    symbol: &StableSymbol,
) -> Result<RuntimeDeclaration, ErasureError> {
    let package = validated.package();
    let semantic = &package.artifact.semantic;
    let kind = if let Some(meta) = semantic.primitive_metadata.get(symbol) {
        lower_primitive(symbol, meta)?
    } else if let Some(meta) = semantic.data_metadata.get(symbol) {
        lower_data(symbol, meta)?
    } else if let Some(meta) = semantic.record_sigma_metadata.get(symbol) {
        lower_record(symbol, meta)?
    } else if let Some(meta) = semantic.recursion_metadata.get(symbol) {
        lower_recursion(symbol, meta)?
    } else if let Some(meta) = semantic.effects_foreign_metadata.get(symbol) {
        lower_effects(symbol, meta)?
    } else if let Some(meta) = semantic.class_instance_metadata.get(symbol) {
        lower_class_instance(symbol, meta)?
    } else if semantic.declarations.contains_key(symbol) {
        lower_transparent_declaration(validated, target_closure, symbol)?
    } else {
        return Err(ErasureError::MissingRuntimeMetadata {
            symbol: symbol.clone(),
            section: "runtime-lowerable metadata",
        });
    };

    Ok(RuntimeDeclaration {
        symbol: symbol.to_string(),
        kind,
        metadata: metadata_for_symbol(package, symbol),
    })
}

fn lower_symbol_with_plans(
    validated: checked_core::ValidatedCheckedCorePackage<'_>,
    target_closure: &[StableSymbol],
    symbol: &StableSymbol,
    native_plans: &mut NativeLoweringPlanCollector,
) -> Result<RuntimeDeclaration, ErasureError> {
    let package = validated.package();
    let semantic = &package.artifact.semantic;
    let kind = if let Some(meta) = semantic.primitive_metadata.get(symbol) {
        lower_primitive(symbol, meta)?
    } else if let Some(meta) = semantic.data_metadata.get(symbol) {
        lower_data(symbol, meta)?
    } else if let Some(meta) = semantic.record_sigma_metadata.get(symbol) {
        lower_record(symbol, meta)?
    } else if let Some(meta) = semantic.recursion_metadata.get(symbol) {
        lower_recursion(symbol, meta)?
    } else if let Some(meta) = semantic.effects_foreign_metadata.get(symbol) {
        lower_effects(symbol, meta)?
    } else if let Some(meta) = semantic.class_instance_metadata.get(symbol) {
        lower_class_instance(symbol, meta)?
    } else if semantic.declarations.contains_key(symbol) {
        lower_transparent_declaration_with_plans(validated, target_closure, symbol, native_plans)?
    } else {
        return Err(ErasureError::MissingRuntimeMetadata {
            symbol: symbol.clone(),
            section: "runtime-lowerable metadata",
        });
    };

    Ok(RuntimeDeclaration {
        symbol: symbol.to_string(),
        kind,
        metadata: metadata_for_symbol(package, symbol),
    })
}

fn lower_transparent_declaration(
    validated: checked_core::ValidatedCheckedCorePackage<'_>,
    target_closure: &[StableSymbol],
    symbol: &StableSymbol,
) -> Result<RuntimeDeclarationKind, ErasureError> {
    let package = validated.package();
    let semantic = &package.artifact.semantic;
    let reachable_declarations = target_closure
        .iter()
        .filter(|candidate| {
            semantic.declarations.contains_key(*candidate)
                && !has_runtime_metadata(semantic, candidate)
        })
        .cloned()
        .collect::<BTreeSet<_>>();
    let selection = CheckedCoreBodyViewSelection {
        package_identity: package.header.package_identity.clone(),
        package_core_semantic_hash: package.core_semantic_hash,
        package_artifact_hash: package.artifact_hash,
        target_symbol: symbol.clone(),
        reachable_declarations,
        external_symbols: external_declaration_symbols(&package.artifact.semantic),
        dependency_semantic_hashes: package.artifact.semantic.dependency_semantic_hashes.clone(),
    };
    let declarations = checked_host_declaration_closure(validated, &selection, symbol)?;
    let declaration = declarations.get(symbol).ok_or_else(|| {
        expression_lowering_error(
            symbol,
            "missing_expression_body_view",
            "body view did not return the selected transparent declaration",
        )
    })?;
    let mut stack = vec![symbol.clone()];
    let body = lower_top_level_body(
        &declaration.body,
        &declarations,
        semantic,
        &mut stack,
        symbol,
    )?;
    Ok(RuntimeDeclarationKind::Transparent { body })
}

fn lower_top_level_body(
    term: &CheckedCoreBodyTerm,
    declarations: &BTreeMap<StableSymbol, checked_core::CheckedCoreDeclarationBodyView>,
    semantic: &checked_core::CheckedCoreSemanticInputs,
    stack: &mut Vec<StableSymbol>,
    root_symbol: &StableSymbol,
) -> Result<RuntimeExpr, ErasureError> {
    let mut erased_parameters = Vec::new();
    let mut body = term;
    while let CheckedCoreBodyTerm::Lambda {
        body: inner,
        erased_parameter,
        ..
    } = body
    {
        erased_parameters.push(*erased_parameter);
        body = inner;
    }
    let parameter_count = erased_parameters.len();
    if parameter_count == 0 {
        return lower_body_term(body, declarations, semantic, stack, root_symbol, 0);
    }
    if has_free_variable_at_or_above(body, parameter_count) {
        return Err(expression_lowering_error(
            root_symbol,
            "implicit_closure_capture",
            "top-level lambda body references a de Bruijn binding outside its explicit parameter list",
        ));
    }
    let remap = erased_parameters
        .iter()
        .fold(BranchBinderRemap::default(), |map, erased| {
            map.enter_binding(*erased)
        });
    let body = lower_body_term_inner(
        body,
        declarations,
        semantic,
        stack,
        root_symbol,
        parameter_count,
        Some(&remap),
    )?;
    let runtime_count = erased_parameters.iter().filter(|erased| !**erased).count();
    Ok(RuntimeExpr::Closure {
        captures: Vec::new(),
        params: (0..runtime_count)
            .map(|index| format!("arg{index}"))
            .collect(),
        body: Box::new(body),
    })
}

fn lower_transparent_declaration_with_plans(
    validated: checked_core::ValidatedCheckedCorePackage<'_>,
    target_closure: &[StableSymbol],
    symbol: &StableSymbol,
    native_plans: &mut NativeLoweringPlanCollector,
) -> Result<RuntimeDeclarationKind, ErasureError> {
    let package = validated.package();
    let semantic = &package.artifact.semantic;
    let reachable_declarations = target_closure
        .iter()
        .filter(|candidate| {
            semantic.declarations.contains_key(*candidate)
                && !has_runtime_metadata(semantic, candidate)
        })
        .cloned()
        .collect::<BTreeSet<_>>();
    let selection = CheckedCoreBodyViewSelection {
        package_identity: package.header.package_identity.clone(),
        package_core_semantic_hash: package.core_semantic_hash,
        package_artifact_hash: package.artifact_hash,
        target_symbol: symbol.clone(),
        reachable_declarations,
        external_symbols: external_declaration_symbols(&package.artifact.semantic),
        dependency_semantic_hashes: package.artifact.semantic.dependency_semantic_hashes.clone(),
    };
    let declarations = checked_host_declaration_closure(validated, &selection, symbol)?;
    let declaration = declarations.get(symbol).ok_or_else(|| {
        expression_lowering_error(
            symbol,
            "missing_expression_body_view",
            "body view did not return the selected transparent declaration",
        )
    })?;
    let mut erased_parameters = Vec::new();
    let mut body = &declaration.body;
    let mut path = Vec::new();
    while let CheckedCoreBodyTerm::Lambda {
        body: inner,
        erased_parameter,
        ..
    } = body
    {
        erased_parameters.push(*erased_parameter);
        path.push(14);
        body = inner;
    }
    let parameter_count = erased_parameters.len();
    if has_free_variable_at_or_above(body, parameter_count) {
        return Err(expression_lowering_error(
            symbol,
            "implicit_closure_capture",
            "top-level lambda body references a de Bruijn binding outside its explicit \
             parameter list",
        ));
    }
    let remap = erased_parameters
        .iter()
        .fold(BranchBinderRemap::default(), |map, erased| {
            map.enter_binding(*erased)
        });
    if parameter_count > 0 {
        if let Some(joins) = native_plans.joins.as_mut() {
            joins.record_invocation_return(
                symbol,
                &declaration.checked_type,
                parameter_count,
                semantic,
            )?;
        }
    }
    let mut stack = vec![symbol.clone()];
    let body = lower_body_term_with_plans(
        body,
        &declarations,
        semantic,
        &mut stack,
        symbol,
        parameter_count,
        Some(&remap),
        &path,
        native_plans,
        None,
    )?;
    if parameter_count == 0 {
        Ok(RuntimeDeclarationKind::Transparent { body })
    } else {
        let runtime_count = erased_parameters.iter().filter(|erased| !**erased).count();
        Ok(RuntimeDeclarationKind::Transparent {
            body: RuntimeExpr::Closure {
                captures: Vec::new(),
                params: (0..runtime_count)
                    .map(|index| format!("arg{index}"))
                    .collect(),
                body: Box::new(body),
            },
        })
    }
}

fn has_runtime_metadata(
    semantic: &checked_core::CheckedCoreSemanticInputs,
    symbol: &StableSymbol,
) -> bool {
    semantic.primitive_metadata.contains_key(symbol)
        || semantic.data_metadata.contains_key(symbol)
        || semantic.record_sigma_metadata.contains_key(symbol)
        || semantic.recursion_metadata.contains_key(symbol)
        || semantic.effects_foreign_metadata.contains_key(symbol)
        || semantic.class_instance_metadata.contains_key(symbol)
}

fn checked_host_body_view_symbols(
    semantic: &checked_core::CheckedCoreSemanticInputs,
    _target_closure: &[StableSymbol],
) -> BTreeSet<StableSymbol> {
    semantic
        .declarations
        .keys()
        .filter(|symbol| !has_runtime_metadata(semantic, symbol))
        .cloned()
        .collect()
}

fn external_declaration_symbols(
    semantic: &checked_core::CheckedCoreSemanticInputs,
) -> BTreeSet<StableSymbol> {
    semantic
        .symbols
        .iter()
        .filter(|symbol| {
            !semantic.declarations.contains_key(*symbol)
                && !has_runtime_metadata(semantic, symbol)
                && semantic.lowerability.contains_key(*symbol)
        })
        .cloned()
        .collect()
}

fn lower_body_term(
    term: &CheckedCoreBodyTerm,
    declarations: &BTreeMap<StableSymbol, checked_core::CheckedCoreDeclarationBodyView>,
    semantic: &checked_core::CheckedCoreSemanticInputs,
    stack: &mut Vec<StableSymbol>,
    root_symbol: &StableSymbol,
    context_depth: usize,
) -> Result<RuntimeExpr, ErasureError> {
    lower_body_term_inner(
        term,
        declarations,
        semantic,
        stack,
        root_symbol,
        context_depth,
        None,
    )
}

#[derive(Clone, Default)]
struct BranchBinderRemap {
    groups: Vec<BranchBinderGroup>,
    aliases: Vec<BranchBinderAlias>,
    erased_binders: Vec<usize>,
    // The context depth below the current inlined HostIO member's formals.
    host_formal_base: usize,
    // Runtime slots, in method telescope order, of the constructor fields a
    // nested constructor sub-pattern left unbound; the methods of the match
    // lowered next bind them after their own fields. None marks an erased IH
    // binder of a non-computational case. Every enter_* clears it.
    deferred_tail: Vec<Option<usize>>,
}

// Source binders a match method binds for fields an enclosing runtime case
// already bound; they own no runtime slot.
#[derive(Clone)]
struct BranchBinderAlias {
    source_start: usize,
    // Method telescope order: the outermost source binder first. None is an
    // erased binder with no runtime slot.
    runtime_slots: Vec<Option<usize>>,
}

#[derive(Clone)]
struct BranchBinderGroup {
    source_start: usize,
    runtime_start: usize,
    argument_count: usize,
    // The runtime case binds every constructor field, even when the method
    // binds only the first argument_count of them in source.
    runtime_argument_count: usize,
    recursive_count: usize,
    // Source IH ordinals map to the ordinal among retained runtime IHs, that of the
    // first child for a pair of results. Those of its other children follow.
    recursive_ordinals: Vec<Option<usize>>,
    runtime_recursive_count: usize,
    recursive_slot_templates: Vec<u64>,
}

impl BranchBinderRemap {
    fn enter_binding(&self, erased: bool) -> Self {
        let mut remap = self.clone();
        remap.deferred_tail.clear();
        for group in &mut remap.groups {
            group.source_start += 1;
            group.runtime_start += usize::from(!erased);
        }
        for alias in &mut remap.aliases {
            alias.source_start += 1;
            for slot in alias.runtime_slots.iter_mut().flatten() {
                *slot += usize::from(!erased);
            }
        }
        for position in &mut remap.erased_binders {
            *position += 1;
        }
        if erased {
            remap.erased_binders.push(0);
        }
        remap
    }

    fn enter_match(
        &self,
        argument_count: usize,
        recursive_count: usize,
        recursive_runtime: bool,
        recursive_slot_templates: Vec<u64>,
    ) -> Self {
        self.enter_match_fields(
            argument_count,
            argument_count,
            (0..recursive_count).map(|i| recursive_runtime.then_some(i)).collect(),
            if recursive_runtime { recursive_count } else { 0 },
            recursive_slot_templates,
        )
    }

    fn enter_match_fields(
        &self,
        argument_count: usize,
        runtime_argument_count: usize,
        recursive_ordinals: Vec<Option<usize>>,
        runtime_recursive_count: usize,
        recursive_slot_templates: Vec<u64>,
    ) -> Self {
        let mut remap = self.clone();
        remap.deferred_tail.clear();
        let recursive_count = recursive_ordinals.len();
        let runtime_binders = runtime_argument_count + runtime_recursive_count;
        for group in &mut remap.groups {
            group.source_start += argument_count + recursive_count;
            group.runtime_start += runtime_binders;
        }
        for alias in &mut remap.aliases {
            alias.source_start += argument_count + recursive_count;
            for slot in alias.runtime_slots.iter_mut().flatten() {
                *slot += runtime_binders;
            }
        }
        for position in &mut remap.erased_binders {
            *position += argument_count + recursive_count;
        }
        remap.groups.push(BranchBinderGroup {
            source_start: 0,
            runtime_start: 0,
            argument_count,
            runtime_argument_count,
            recursive_count,
            recursive_ordinals,
            runtime_recursive_count,
            recursive_slot_templates,
        });
        remap
    }

    fn enter_alias(&self, runtime_slots: Vec<Option<usize>>) -> Self {
        let mut remap = self.clone();
        remap.deferred_tail.clear();
        let count = runtime_slots.len();
        for group in &mut remap.groups {
            group.source_start += count;
        }
        for alias in &mut remap.aliases {
            alias.source_start += count;
        }
        for position in &mut remap.erased_binders {
            *position += count;
        }
        remap.aliases.push(BranchBinderAlias {
            source_start: 0,
            runtime_slots,
        });
        remap
    }

    /// The runtime binder of one child's result. Results stand innermost first.
    fn runtime_index_of_child(&self, de_bruijn_index: usize, child: usize) -> Option<usize> {
        self.runtime_index(de_bruijn_index)?.checked_sub(child)
    }

    fn runtime_index(&self, de_bruijn_index: usize) -> Option<usize> {
        if self.erased_binders.contains(&de_bruijn_index) {
            return None;
        }
        for alias in &self.aliases {
            let count = alias.runtime_slots.len();
            if (alias.source_start..alias.source_start + count).contains(&de_bruijn_index) {
                return alias.runtime_slots[count - 1 - (de_bruijn_index - alias.source_start)];
            }
        }
        for group in &self.groups {
            let recursive_end = group.source_start + group.recursive_count;
            let group_end = recursive_end + group.argument_count;
            if (group.source_start..recursive_end).contains(&de_bruijn_index) {
                let method_ordinal = group.recursive_count - 1 - (de_bruijn_index - group.source_start);
                let runtime_ordinal = group.recursive_ordinals[method_ordinal]?;
                return Some(group.runtime_start + group.runtime_recursive_count - 1 - runtime_ordinal);
            }
            if (recursive_end..group_end).contains(&de_bruijn_index) {
                let position = group.argument_count - 1 - (de_bruijn_index - recursive_end);
                return (position < group.runtime_argument_count)
                    .then_some(group.runtime_start + group.runtime_recursive_count + position);
            }
        }
        let (runtime_below, source_below) = self.groups.iter()
            .filter(|group| de_bruijn_index >= group.source_start + group.recursive_count + group.argument_count)
            .fold((0, 0), |(runtime, source), group| {
                (runtime + group.runtime_argument_count + group.runtime_recursive_count,
                 source + group.argument_count + group.recursive_count)
            });
        let aliased_below = self
            .aliases
            .iter()
            .filter(|alias| de_bruijn_index >= alias.source_start + alias.runtime_slots.len())
            .map(|alias| alias.runtime_slots.len())
            .sum::<usize>();
        let erased_proofs = self
            .erased_binders
            .iter()
            .filter(|position| **position < de_bruijn_index)
            .count();
        Some(de_bruijn_index + runtime_below - source_below - aliased_below - erased_proofs)
    }

    /// The remap for the body of a `let` of `value`, if that is only a variable. The body
    /// then reads the variable itself: with a second name for one value, the code after a
    /// step would keep that value twice. A recursive result is no such variable, as each
    /// read of it is a call.
    fn enter_name(&self, value: &CheckedCoreBodyTerm) -> Option<Self> {
        let CheckedCoreBodyTerm::Variable { de_bruijn_index, .. } = value else {
            return None;
        };
        let is_result = self.groups.iter().any(|group| {
            (group.source_start..group.source_start + group.recursive_count)
                .contains(de_bruijn_index)
        });
        let slot = self.runtime_index(*de_bruijn_index).filter(|_| !is_result)?;
        Some(self.enter_alias(vec![Some(slot)]))
    }

    fn computational_ih_slot(&self, de_bruijn_index: usize, child: usize) -> Option<u64> {
        for group in &self.groups {
            let recursive_end = group.source_start + group.recursive_count;
            if (group.source_start..recursive_end).contains(&de_bruijn_index) {
                let source_ordinal = de_bruijn_index - group.source_start;
                // IH binders are innermost-first in de Bruijn order, while
                // slot templates are stored in method telescope order.
                let method_ordinal = group.recursive_count - 1 - source_ordinal;
                return group.recursive_slot_templates.get(group.recursive_ordinals[method_ordinal]? + child).copied();
            }
        }
        None
    }

    /// The explicit map from one plan slot's method-telescope frame into this
    /// remap's runtime frame, together with the slot's independently-derived
    /// method ordinal.
    fn computational_ih_binder_morphism(
        &self,
        slot_template_id: u64,
    ) -> Option<(usize, ken_runtime::CheckedComputationalIHBinderMorphism)> {
        for group in &self.groups {
            let Some(runtime_ordinal) = group
                .recursive_slot_templates
                .iter()
                .position(|slot| *slot == slot_template_id)
            else {
                continue;
            };
            let (first, method_binder_ordinal) = group.recursive_ordinals.iter().enumerate()
                .filter_map(|(binder, first)| Some(((*first)?, binder)))
                .filter(|(first, _)| *first <= runtime_ordinal)
                .max()?;
            let source_ordinal = group
                .recursive_count
                .checked_sub(method_binder_ordinal.checked_add(1)?)?;
            let source_binder_index = group.source_start.checked_add(source_ordinal)?;
            let runtime_binder_index = self.runtime_index_of_child(source_binder_index, runtime_ordinal - first)?;
            return Some((
                method_binder_ordinal,
                ken_runtime::CheckedComputationalIHBinderMorphism {
                    method_argument_count: u64::try_from(group.argument_count).ok()?,
                    method_ih_count: u64::try_from(group.recursive_count).ok()?,
                    source_start: u64::try_from(group.source_start).ok()?,
                    source_binder_index: u64::try_from(source_binder_index).ok()?,
                    runtime_binder_index: u64::try_from(runtime_binder_index).ok()?,
                },
            ));
        }
        None
    }

    fn runtime_depth(&self, source_depth: usize) -> usize {
        (0..source_depth)
            .filter_map(|index| self.runtime_index(index))
            .max()
            .map_or(0, |index| index + 1)
    }
}

fn lower_body_term_inner(
    term: &CheckedCoreBodyTerm,
    declarations: &BTreeMap<StableSymbol, checked_core::CheckedCoreDeclarationBodyView>,
    semantic: &checked_core::CheckedCoreSemanticInputs,
    stack: &mut Vec<StableSymbol>,
    root_symbol: &StableSymbol,
    context_depth: usize,
    branch_remap: Option<&BranchBinderRemap>,
) -> Result<RuntimeExpr, ErasureError> {
    let owner = stack
        .last()
        .expect("expression lowering stack always has an owner")
        .clone();
    if let Some((view, arguments)) = recursive_application_spine(term) {
        let callee = lower_recursive_declaration_call(view, declarations, root_symbol)?;
        if arguments.is_empty() {
            return Ok(callee);
        }
        let supplied = arguments.len();
        let args = recursive_runtime_arguments(view, arguments, declarations, root_symbol)?
            .into_iter()
            .map(|(_, argument)| {
                lower_body_term_inner(
                    argument,
                    declarations,
                    semantic,
                    stack,
                    root_symbol,
                    context_depth,
                    branch_remap,
                )
            })
            .collect::<Result<Vec<_>, _>>()?;
        // This route has no occurrence template. Saturate only the callee's
        // visible emission binders, just like an ordinary source lambda.
        let mut missing = Vec::new();
        if let Some(declaration) = declarations.get(&view.symbol) {
            let mut body = &declaration.body;
            let mut index = 0;
            while let CheckedCoreBodyTerm::Lambda {
                body: inner, erased_parameter, ..
            } = body {
                if index >= supplied {
                    missing.push(*erased_parameter);
                }
                index += 1;
                body = inner;
            }
        }
        let runtime_arity = missing.iter().filter(|&&erased| !erased).count();
        let args = if runtime_arity == 0 {
            args
        } else {
            args.into_iter()
                .map(|arg| shift_runtime_vars(arg, runtime_arity as u32, 0))
                .chain((0..runtime_arity).rev().map(|index| RuntimeExpr::Var(index as u32)))
                .collect()
        };
        let mut body = RuntimeExpr::Call { callee: Box::new(callee), args };
        let runtime_depth = branch_remap
            .map(|remap| remap.runtime_depth(context_depth))
            .unwrap_or(context_depth);
        let mut depth = runtime_depth + runtime_arity;
        for erased in missing.into_iter().rev() {
            depth -= usize::from(!erased);
            body = RuntimeExpr::LexicalClosure {
                captures: (0..depth).map(|index| RuntimeExpr::Var(index as u32)).collect(),
                params: if erased { Vec::new() } else { vec!["arg0".to_string()] },
                body: Box::new(body),
            };
        }
        return Ok(body);
    }
    if let Some((symbol, level_args, arguments)) = direct_application_spine(term) {
        reject_level_args(root_symbol, level_args)?;
        if let Some(declaration) = declarations.get(symbol) {
            let mut body = &declaration.body;
            let mut erased_parameters = Vec::new();
            while erased_parameters.len() < arguments.len() {
                let CheckedCoreBodyTerm::Lambda {
                    body: inner,
                    erased_parameter,
                    ..
                } = body
                else {
                    break;
                };
                erased_parameters.push(*erased_parameter);
                body = inner;
            }
            if erased_parameters.len() == arguments.len() {
                let recursive_callee = emitted_member(semantic, symbol);
                if !recursive_callee && stack.contains(symbol) {
                    return Err(expression_lowering_error(
                        root_symbol,
                        "direct_call_cycle",
                        format!("direct declaration call cycle from {owner} reaches {symbol}"),
                    ));
                }
                let mut values = Vec::new();
                for (argument, erased) in arguments.iter().zip(&erased_parameters) {
                    if *erased {
                        if !matches!(*argument, CheckedCoreBodyTerm::ErasedOmegaSubterm) {
                            return Err(expression_lowering_error(
                                root_symbol,
                                "erased_argument_not_omega",
                                "erased binder has an executable argument",
                            ));
                        }
                    } else {
                        values.push(lower_body_term_inner(
                            argument,
                            declarations,
                            semantic,
                            stack,
                            root_symbol,
                            context_depth,
                            branch_remap,
                        )?);
                    }
                }
                if recursive_callee {
                    return Ok(emitted_member_call(symbol, declaration, values));
                }
                let mut inner_remap = branch_remap.cloned().unwrap_or_default();
                for erased in &erased_parameters {
                    inner_remap = inner_remap.enter_binding(*erased);
                }
                stack.push(symbol.clone());
                let lowered = lower_body_term_inner(
                    body,
                    declarations,
                    semantic,
                    stack,
                    root_symbol,
                    context_depth + erased_parameters.len(),
                    Some(&inner_remap),
                );
                stack.pop();
                let mut lowered = lowered?;
                for (index, value) in values.into_iter().enumerate().rev() {
                    lowered = RuntimeExpr::Let {
                        value: Box::new(shift_runtime_vars(value, index as u32, 0)),
                        body: Box::new(lowered),
                    };
                }
                return Ok(lowered);
            }
        }
    }
    if let Some((constructor, args)) = constructor_application_spine(term) {
        return lower_constructor_application(
            constructor,
            &args,
            declarations,
            semantic,
            stack,
            root_symbol,
            context_depth,
            branch_remap,
        );
    }
    match term {
        CheckedCoreBodyTerm::Variable { de_bruijn_index, .. }
        | CheckedCoreBodyTerm::ChildResult { de_bruijn_index, .. } => {
            if *de_bruijn_index >= context_depth {
                return Err(expression_lowering_error(
                    root_symbol,
                    "unbound_de_bruijn_variable",
                    format!(
                        "variable index {de_bruijn_index} escapes runtime context depth {context_depth}"
                    ),
                ));
            }
            let runtime_index = branch_remap
                .map(|remap| remap.runtime_index_of_child(*de_bruijn_index, child_of_result(term)))
                .unwrap_or(Some(*de_bruijn_index))
                .ok_or_else(|| {
                    expression_lowering_error(
                        root_symbol,
                        "erased_induction_hypothesis_reached_runtime",
                        format!(
                            "variable index {de_bruijn_index} names an erased match induction hypothesis"
                        ),
                    )
                })?;
            let index = u32::try_from(runtime_index).map_err(|_| {
                expression_lowering_error(
                    root_symbol,
                    "variable_index_overflow",
                    format!("variable index {runtime_index} does not fit runtime IR"),
                )
            })?;
            Ok(RuntimeExpr::Var(index))
        }
        CheckedCoreBodyTerm::IntegerLiteral { value } => Ok(RuntimeExpr::Value(RuntimeValue::Int(
            runtime_int_from_big_int(value),
        ))),
        CheckedCoreBodyTerm::DirectDeclarationCall { symbol, level_args } => {
            reject_level_args(root_symbol, level_args)?;
            if emitted_member(semantic, symbol) && declarations.contains_key(symbol) {
                return Ok(RuntimeExpr::DeclarationRef {
                    symbol: symbol.to_string(),
                });
            }
            if stack.contains(symbol) {
                return Err(expression_lowering_error(
                    root_symbol,
                    "direct_call_cycle",
                    format!("direct declaration call cycle from {owner} reaches {symbol}"),
                ));
            }
            let declaration = declarations.get(symbol).ok_or_else(|| {
                expression_lowering_error(
                    root_symbol,
                    "unresolved_direct_declaration_call",
                    format!("body references {symbol} without a selected body view"),
                )
            })?;
            stack.push(symbol.clone());
            let lowered = lower_body_term_inner(
                &declaration.body,
                declarations,
                semantic,
                stack,
                root_symbol,
                context_depth,
                branch_remap,
            );
            stack.pop();
            lowered
        }
        CheckedCoreBodyTerm::RecursiveDeclarationCall(view) => {
            lower_recursive_declaration_call(view, declarations, root_symbol)
        }
        CheckedCoreBodyTerm::ImportedDeclarationCall(view) => {
            lower_imported_declaration_call(view, semantic, root_symbol)
        }
        CheckedCoreBodyTerm::PrimitiveLiteral(view) => lower_primitive_literal(root_symbol, view),
        CheckedCoreBodyTerm::PrimitiveApplication(view) => lower_primitive_application(
            view,
            declarations,
            semantic,
            stack,
            root_symbol,
            context_depth,
            branch_remap,
        ),
        CheckedCoreBodyTerm::Lambda {
            body,
            erased_parameter,
            ..
        } => {
            let runtime_depth = branch_remap
                .map(|remap| remap.runtime_depth(context_depth))
                .unwrap_or(context_depth);
            let inner_remap = branch_remap
                .cloned()
                .unwrap_or_default()
                .enter_binding(*erased_parameter);
            Ok(RuntimeExpr::LexicalClosure {
                captures: (0..runtime_depth)
                    .map(|index| RuntimeExpr::Var(index as u32))
                    .collect(),
                params: if *erased_parameter {
                    Vec::new()
                } else {
                    vec!["arg0".to_string()]
                },
                body: Box::new(lower_body_term_inner(
                    body,
                    declarations,
                    semantic,
                    stack,
                    root_symbol,
                    context_depth + 1,
                    Some(&inner_remap),
                )?),
            })
        }
        CheckedCoreBodyTerm::Application { function, argument } => {
            if matches!(function.as_ref(), CheckedCoreBodyTerm::Match(view) if view.convoy_erased_proof_binder)
                && matches!(argument.as_ref(), CheckedCoreBodyTerm::ErasedOmegaSubterm)
            {
                return lower_body_term_inner(
                    function,
                    declarations,
                    semantic,
                    stack,
                    root_symbol,
                    context_depth,
                    branch_remap,
                );
            }
            let args = if matches!(argument.as_ref(), CheckedCoreBodyTerm::ErasedOmegaSubterm) {
                Vec::new()
            } else {
                vec![lower_body_term_inner(
                    argument,
                    declarations,
                    semantic,
                    stack,
                    root_symbol,
                    context_depth,
                    branch_remap,
                )?]
            };
            Ok(apply_runtime_callee(
                lower_body_term_inner(
                    function,
                    declarations,
                    semantic,
                    stack,
                    root_symbol,
                    context_depth,
                    branch_remap,
                )?,
                args,
            ))
        }
        CheckedCoreBodyTerm::Let {
            value,
            body,
            erased_value,
            ..
        } => {
            let remap = branch_remap.cloned().unwrap_or_default();
            let of_name = remap.enter_name(value);
            let is_name = of_name.is_some();
            let inner_remap = of_name.unwrap_or_else(|| remap.enter_binding(*erased_value));
            let lowered_body = lower_body_term_inner(
                body,
                declarations,
                semantic,
                stack,
                root_symbol,
                context_depth + 1,
                Some(&inner_remap),
            )?;
            if *erased_value {
                if !matches!(value.as_ref(), CheckedCoreBodyTerm::ErasedOmegaSubterm) {
                    return Err(expression_lowering_error(
                        root_symbol,
                        "erased_let_value_not_omega",
                        "Ω let binder has an executable value",
                    ));
                }
                Ok(lowered_body)
            } else if is_name {
                Ok(lowered_body)
            } else {
                Ok(RuntimeExpr::Let {
                    value: Box::new(lower_body_term_inner(
                        value,
                        declarations,
                        semantic,
                        stack,
                        root_symbol,
                        context_depth,
                        branch_remap,
                    )?),
                    body: Box::new(lowered_body),
                })
            }
        }
        CheckedCoreBodyTerm::ConstructorReference(_) => {
            unreachable!("constructor references are handled by constructor_application_spine")
        }
        // No well-typed term eliminates a type, so any first-order value
        // keeps the callee's arity; Bool is an immediate on every lane.
        CheckedCoreBodyTerm::CarriedTypeArgument { .. } => {
            Ok(RuntimeExpr::Value(RuntimeValue::Bool(false)))
        }
        CheckedCoreBodyTerm::ErasedConstructorArgument { .. } => Err(expression_lowering_error(
            root_symbol,
            "erased_constructor_argument_outside_constructor",
            "constructor family parameters are erased and cannot appear as runtime expressions",
        )),
        CheckedCoreBodyTerm::ErasedOmegaSubterm => Err(expression_lowering_error(
            root_symbol,
            "erased_omega_subterm_reached_computation",
            "an Ω subterm cannot be lowered as a runtime expression",
        )),
        CheckedCoreBodyTerm::Unreachable => Ok(lower_unreachable(&owner)),
        CheckedCoreBodyTerm::Match(view) => lower_match_view(
            view,
            declarations,
            semantic,
            stack,
            root_symbol,
            context_depth,
            branch_remap,
        ),
        CheckedCoreBodyTerm::StructuralPair { .. }
        | CheckedCoreBodyTerm::StructuralFirstProjection(_)
        | CheckedCoreBodyTerm::StructuralSecondProjection(_)
        | CheckedCoreBodyTerm::RecordSigmaConstruction(_)
        | CheckedCoreBodyTerm::RecordSigmaProjection(_)
        | CheckedCoreBodyTerm::DictionaryConstruction(_) => {
            lower_product(term, root_symbol, &mut |child, _| {
                lower_body_term_inner(
                    child,
                    declarations,
                    semantic,
                    stack,
                    root_symbol,
                    context_depth,
                    branch_remap,
                )
            })
        }
    }
}

/// Lowers a direct subterm. The number says which one of the term's it is.
type LowerChild<'a> =
    dyn FnMut(&CheckedCoreBodyTerm, u64) -> Result<RuntimeExpr, ErasureError> + 'a;

/// Lower a pair, a record, a dictionary or a projection of one. `lower_child` is
/// the caller's own route, so a fold in a field gets its plans if the caller has them.
fn lower_product(
    term: &CheckedCoreBodyTerm,
    root_symbol: &StableSymbol,
    lower_child: &mut LowerChild<'_>,
) -> Result<RuntimeExpr, ErasureError> {
    match term {
        CheckedCoreBodyTerm::StructuralPair { first, second } => {
            let mut fields = Vec::with_capacity(2);
            for (index, name, child) in [(0, "first", first), (1, "second", second)] {
                // The checked decoder marks exactly the plan-classified Ω
                // subtree. A retained Sigma never gives it a runtime slot.
                if matches!(**child, CheckedCoreBodyTerm::ErasedOmegaSubterm) {
                    continue;
                }
                fields.push((
                    name.into(),
                    lower_child(child, index)?,
                ));
            }
            if fields.is_empty() {
                return Err(expression_lowering_error(
                    root_symbol,
                    "erased_omega_subterm_reached_computation",
                    "a relevant Σ pair with no runtime field",
                ));
            }
            Ok(RuntimeExpr::Record { fields })
        }
        CheckedCoreBodyTerm::StructuralFirstProjection(pair)
        | CheckedCoreBodyTerm::StructuralSecondProjection(pair) => {
            let field = if matches!(term, CheckedCoreBodyTerm::StructuralFirstProjection(_)) {
                "first"
            } else {
                "second"
            };
            let record = lower_child(pair, 0)?;
            // The proof-first pair's first field is absent. Even a malformed
            // view forced to project it must refuse before emitting a runtime
            // Project that would read a missing field.
            if matches!(&record, RuntimeExpr::Record { fields } if !fields.iter().any(|(name, _)| name == field))
            {
                return Err(expression_lowering_error(
                    root_symbol,
                    "non_executable_erased_field_projection",
                    format!("a relevant Σ pair has no runtime {field} field"),
                ));
            }
            Ok(RuntimeExpr::Project {
                record: Box::new(record),
                field: field.into(),
            })
        }
        CheckedCoreBodyTerm::RecordSigmaConstruction(view) => {
            lower_record_sigma_construction(view, root_symbol, lower_child)
        }
        CheckedCoreBodyTerm::RecordSigmaProjection(view) => {
            lower_record_sigma_projection(view, root_symbol, lower_child)
        }
        CheckedCoreBodyTerm::DictionaryConstruction(view) => {
            lower_dictionary_construction(view, root_symbol, lower_child)
        }
        _ => unreachable!("only a product or a projection of one is lowered here"),
    }
}

fn runtime_int_from_big_int(value: &BigInt) -> RuntimeIntV1 {
    let (sign, limbs) = value.to_u64_digits();
    let sign = match sign {
        num_bigint::Sign::Minus => ken_runtime::Sign::Negative,
        num_bigint::Sign::NoSign | num_bigint::Sign::Plus => ken_runtime::Sign::NonNegative,
    };
    RuntimeIntV1::from_canonical_parts(sign, limbs)
}

/// Applying a dynamic match whose every arm is a lexical closure of exactly
/// the applied arity is the same computation as the match whose arms apply
/// their own closure. The match compiler produces the applied form when it
/// reverts tail columns over a scrutinee erasure cannot reduce, such as a
/// carried host-response field. Commuting keeps the closure out of the
/// match's value, so native lowering never joins on a closure. Call-by-value
/// order is unchanged: the scrutinee selects one arm (or the default traps),
/// that arm builds its closure, then the arguments are evaluated and applied.
/// Each arm receives a copy of the arguments, so only duplicable arguments
/// commute; a partial application never does. An arm whose closure body only
/// traps, such as one that can't be reached, becomes that trap: the call does
/// nothing else, and native code has no return for such a body.
fn apply_runtime_callee(callee: RuntimeExpr, args: Vec<RuntimeExpr>) -> RuntimeExpr {
    match callee {
        RuntimeExpr::Match {
            scrutinee,
            cases,
            default,
            borrowed_lane,
        } if application_commutes_into_arms(&cases, &args) => RuntimeExpr::Match {
            scrutinee,
            cases: cases
                .into_iter()
                .map(|case| {
                    let binders = case.binders as u32;
                    let body = match case.body {
                        RuntimeExpr::LexicalClosure { body, .. }
                            if matches!(*body, RuntimeExpr::Trap(_)) =>
                        {
                            *body
                        }
                        callee => RuntimeExpr::Call {
                            callee: Box::new(callee),
                            args: args
                                .iter()
                                .cloned()
                                .map(|arg| shift_runtime_vars(arg, binders, 0))
                                .collect(),
                        },
                    };
                    RuntimeMatchCase {
                        constructor: case.constructor,
                        binders: case.binders,
                        body,
                    }
                })
                .collect(),
            default,
            borrowed_lane,
        },
        callee => RuntimeExpr::Call {
            callee: Box::new(callee),
            args,
        },
    }
}

fn application_commutes_into_arms(cases: &[RuntimeMatchCase], args: &[RuntimeExpr]) -> bool {
    !cases.is_empty()
        && !args.is_empty()
        && args.iter().all(runtime_arg_is_duplicable)
        && cases.iter().all(|case| {
            matches!(&case.body, RuntimeExpr::LexicalClosure { params, body, .. }
                if params.len() == args.len()
                    && !matches!(body.as_ref(), RuntimeExpr::LexicalClosure { .. }))
        })
}

fn runtime_arg_is_duplicable(arg: &RuntimeExpr) -> bool {
    match arg {
        RuntimeExpr::Value(_)
        | RuntimeExpr::Var(_)
        | RuntimeExpr::DeclarationRef { .. }
        | RuntimeExpr::ImportedDeclarationRef { .. } => true,
        RuntimeExpr::Construct { args, .. } => args.iter().all(runtime_arg_is_duplicable),
        RuntimeExpr::Record { fields } => {
            fields.iter().all(|(_, field)| runtime_arg_is_duplicable(field))
        }
        RuntimeExpr::Project { record, .. } => runtime_arg_is_duplicable(record),
        _ => false,
    }
}

fn shift_runtime_vars(expr: RuntimeExpr, by: u32, cutoff: u32) -> RuntimeExpr {
    match expr {
        RuntimeExpr::CheckedBracketFinalizer { region, body } => {
            RuntimeExpr::CheckedBracketFinalizer {
                region,
                body: Box::new(shift_runtime_vars(*body, by, cutoff)),
            }
        }
        RuntimeExpr::CheckedJoinSite { site_id, body } => RuntimeExpr::CheckedJoinSite {
            site_id,
            body: Box::new(shift_runtime_vars(*body, by, cutoff)),
        },
        RuntimeExpr::CheckedSubcontinuationFrame { frame_id, body } => {
            RuntimeExpr::CheckedSubcontinuationFrame {
                frame_id,
                body: Box::new(shift_runtime_vars(*body, by, cutoff)),
            }
        }
        RuntimeExpr::CheckedRecursiveInvocation {
            call_template_id,
            checked_occurrence_path,
            body,
        } => RuntimeExpr::CheckedRecursiveInvocation {
            call_template_id,
            checked_occurrence_path,
            body: Box::new(shift_runtime_vars(*body, by, cutoff)),
        },
        RuntimeExpr::CheckedComputationalIHSlots {
            slot_template_ids,
            checked_occurrence_paths,
            body,
        } => RuntimeExpr::CheckedComputationalIHSlots {
            slot_template_ids,
            checked_occurrence_paths,
            body: Box::new(shift_runtime_vars(*body, by, cutoff)),
        },
        RuntimeExpr::CheckedComputationalIHInvocation {
            call_template_id,
            checked_occurrence_path,
            kind,
            binder_morphism,
            body,
        } => RuntimeExpr::CheckedComputationalIHInvocation {
            call_template_id,
            checked_occurrence_path,
            kind,
            binder_morphism: binder_morphism
                .shifted_runtime(by, cutoff)
                .expect("compiler-private computational IH binder shift overflows"),
            body: Box::new(shift_runtime_vars(*body, by, cutoff)),
        },
        RuntimeExpr::Var(index) if index >= cutoff => RuntimeExpr::Var(index + by),
        RuntimeExpr::Var(_)
        | RuntimeExpr::Value(_)
        | RuntimeExpr::DeclarationRef { .. }
        | RuntimeExpr::ImportedDeclarationRef { .. }
        | RuntimeExpr::Trap(_) => expr,
        RuntimeExpr::Let { value, body } => RuntimeExpr::Let {
            value: Box::new(shift_runtime_vars(*value, by, cutoff)),
            body: Box::new(shift_runtime_vars(*body, by, cutoff + 1)),
        },
        RuntimeExpr::If {
            scrutinee,
            then_expr,
            else_expr,
        } => RuntimeExpr::If {
            scrutinee: Box::new(shift_runtime_vars(*scrutinee, by, cutoff)),
            then_expr: Box::new(shift_runtime_vars(*then_expr, by, cutoff)),
            else_expr: Box::new(shift_runtime_vars(*else_expr, by, cutoff)),
        },
        RuntimeExpr::PrimitiveCall { primitive, args } => RuntimeExpr::PrimitiveCall {
            primitive,
            args: args
                .into_iter()
                .map(|arg| shift_runtime_vars(arg, by, cutoff))
                .collect(),
        },
        RuntimeExpr::Construct { constructor, args } => RuntimeExpr::Construct {
            constructor,
            args: args
                .into_iter()
                .map(|arg| shift_runtime_vars(arg, by, cutoff))
                .collect(),
        },
        RuntimeExpr::Match {
            scrutinee,
            cases,
            default,
            borrowed_lane,
        } => RuntimeExpr::Match {
            scrutinee: Box::new(shift_runtime_vars(*scrutinee, by, cutoff)),
            cases: cases
                .into_iter()
                .map(|case| RuntimeMatchCase {
                    constructor: case.constructor,
                    binders: case.binders,
                    body: shift_runtime_vars(case.body, by, cutoff + case.binders as u32),
                })
                .collect(),
            default,
            borrowed_lane,
        },
        RuntimeExpr::ComputationalMatch {
            scrutinee,
            cases,
            default,
        } => RuntimeExpr::ComputationalMatch {
            scrutinee: Box::new(shift_runtime_vars(*scrutinee, by, cutoff)),
            cases: cases
                .into_iter()
                .map(|case| {
                    let binders = case.argument_binders + case.ih_binder_count();
                    RuntimeComputationalMatchCase {
                        constructor: case.constructor,
                        argument_binders: case.argument_binders,
                        recursive_positions: case.recursive_positions,
                        lifted_host_positions: case.lifted_host_positions,
                        body: shift_runtime_vars(case.body, by, cutoff + binders as u32),
                    }
                })
                .collect(),
            default,
        },
        RuntimeExpr::Record { fields } => RuntimeExpr::Record {
            fields: fields
                .into_iter()
                .map(|(name, value)| (name, shift_runtime_vars(value, by, cutoff)))
                .collect(),
        },
        RuntimeExpr::Project { record, field } => RuntimeExpr::Project {
            record: Box::new(shift_runtime_vars(*record, by, cutoff)),
            field,
        },
        RuntimeExpr::Closure {
            captures,
            params,
            body,
        } => {
            let inner_cutoff = cutoff + params.len() as u32;
            RuntimeExpr::Closure {
                captures,
                params,
                body: Box::new(shift_runtime_vars(*body, by, inner_cutoff)),
            }
        }
        RuntimeExpr::LexicalClosure {
            captures,
            params,
            body,
        } => {
            let body_cutoff = cutoff + params.len() as u32 + captures.len() as u32;
            RuntimeExpr::LexicalClosure {
                captures: captures
                    .into_iter()
                    .map(|capture| shift_runtime_vars(capture, by, cutoff))
                    .collect(),
                params,
                body: Box::new(shift_runtime_vars(*body, by, body_cutoff)),
            }
        }
        RuntimeExpr::Call { callee, args } => RuntimeExpr::Call {
            callee: Box::new(shift_runtime_vars(*callee, by, cutoff)),
            args: args
                .into_iter()
                .map(|arg| shift_runtime_vars(arg, by, cutoff))
                .collect(),
        },
        RuntimeExpr::Effect {
            family,
            operation,
            capability,
            args,
            bracket_acquire,
        } => RuntimeExpr::Effect {
            family,
            operation,
            capability: capability.map(|capability| ken_runtime::RuntimeCapabilityUse {
                identity: capability.identity,
                value: Box::new(shift_runtime_vars(*capability.value, by, cutoff)),
            }),
            args: args
                .into_iter()
                .map(|arg| shift_runtime_vars(arg, by, cutoff))
                .collect(),
            bracket_acquire,
        },
    }
}

fn direct_application_spine<'a>(
    term: &'a CheckedCoreBodyTerm,
) -> Option<(
    &'a StableSymbol,
    &'a [CheckedCoreLevelView],
    Vec<&'a CheckedCoreBodyTerm>,
)> {
    let mut arguments = Vec::new();
    let mut current = term;
    while let CheckedCoreBodyTerm::Application { function, argument } = current {
        arguments.push(argument.as_ref());
        current = function.as_ref();
    }
    let CheckedCoreBodyTerm::DirectDeclarationCall { symbol, level_args } = current else {
        return None;
    };
    arguments.reverse();
    Some((symbol, level_args, arguments))
}

/// The child whose result `term` is, among those that share its binder.
fn child_of_result(term: &CheckedCoreBodyTerm) -> usize {
    match term {
        CheckedCoreBodyTerm::ChildResult { child, .. } => *child,
        _ => 0,
    }
}

/// The binder and the child of the result at the head of a computational IH application.
fn result_occurrence(head: &CheckedCoreBodyTerm) -> (usize, usize) {
    match head {
        CheckedCoreBodyTerm::Variable { de_bruijn_index, .. }
        | CheckedCoreBodyTerm::ChildResult { de_bruijn_index, .. } => (*de_bruijn_index, child_of_result(head)),
        _ => unreachable!("computational IH spine has a variable head"),
    }
}

fn term_application_head(mut term: &CheckedCoreBodyTerm) -> &CheckedCoreBodyTerm {
    while let CheckedCoreBodyTerm::Application { function, .. } = term {
        term = function;
    }
    term
}

/// Runtime operands of a recursive call: an argument at a binder the callee's
/// checked Ω plan erased must be the erased Ω subterm and is not passed, as the
/// callee's native signature omits that parameter.
fn recursive_runtime_arguments<'a>(
    view: &checked_core::CheckedCoreRecursiveCallView,
    arguments: Vec<&'a CheckedCoreBodyTerm>,
    declarations: &BTreeMap<StableSymbol, checked_core::CheckedCoreDeclarationBodyView>,
    root_symbol: &StableSymbol,
) -> Result<Vec<(usize, &'a CheckedCoreBodyTerm)>, ErasureError> {
    let mut erased_parameters = Vec::new();
    if let Some(declaration) = declarations.get(&view.symbol) {
        let mut body = &declaration.body;
        while erased_parameters.len() < arguments.len() {
            let CheckedCoreBodyTerm::Lambda {
                body: inner,
                erased_parameter,
                ..
            } = body
            else {
                break;
            };
            erased_parameters.push(*erased_parameter);
            body = inner;
        }
    }
    let mut runtime = Vec::with_capacity(arguments.len());
    for (index, argument) in arguments.into_iter().enumerate() {
        if erased_parameters.get(index).copied().unwrap_or(false) {
            if !matches!(argument, CheckedCoreBodyTerm::ErasedOmegaSubterm) {
                return Err(expression_lowering_error(
                    root_symbol,
                    "erased_argument_not_omega",
                    "erased binder has an executable argument",
                ));
            }
            continue;
        }
        runtime.push((index, argument));
    }
    Ok(runtime)
}

#[cfg(test)]
mod recursive_erased_omega_argument_tests {
    use super::*;

    /// Promise class: durable invariant. MEASURED: only a callee's checked
    /// erased Lambda binder drops its matching Ω operand, preserving the
    /// original indices of both surviving runtime operands. Without callee
    /// evidence, none is dropped; an executable operand at an erased binder
    /// is refused. CLAIMED: recursive runtime arity follows checked callee
    /// binders and never silently consumes proof values. THE GAP: synthetic
    /// checked-body views exercise the helper, not every production call arm.
    #[test]
    fn recursive_runtime_arguments_use_callee_binders_and_keep_original_indices() {
        let symbol = StableSymbol::declaration("fixture", &[], "recursive");
        let view = checked_core::CheckedCoreRecursiveCallView {
            checked_node_id: None,
            symbol: symbol.clone(),
            level_args: Vec::new(),
            group_symbol: symbol.clone(),
            group_members: vec![symbol.clone()],
            admission: checked_core::RecursionAdmission::AcceptedStructural,
            scc_index: 0,
            lowerability: LowerabilityStatus::Supported,
        };
        let declared = checked_core::CheckedCoreDeclarationBodyView {
            symbol: symbol.clone(),
            level_params: Vec::new(),
            checked_type: Vec::new(),
            body: CheckedCoreBodyTerm::Lambda {
                parameter_type: Vec::new(),
                erased_parameter: false,
                body: Box::new(CheckedCoreBodyTerm::Lambda {
                    parameter_type: Vec::new(),
                    erased_parameter: true,
                    body: Box::new(CheckedCoreBodyTerm::Lambda {
                        parameter_type: Vec::new(),
                        erased_parameter: false,
                        body: Box::new(CheckedCoreBodyTerm::Variable { de_bruijn_index: 0, checked_node_id: None }),
                    }),
                }),
            },
        };
        let declarations = BTreeMap::from([(symbol.clone(), declared)]);
        let operands = [
            CheckedCoreBodyTerm::Variable { de_bruijn_index: 0, checked_node_id: None },
            CheckedCoreBodyTerm::ErasedOmegaSubterm,
            CheckedCoreBodyTerm::Variable { de_bruijn_index: 1, checked_node_id: None },
        ];
        let refs = || operands.iter().collect::<Vec<_>>();
        let runtime = recursive_runtime_arguments(&view, refs(), &declarations, &symbol)
            .expect("checked erased binder drops exactly its Ω argument");
        assert_eq!(
            runtime.iter().map(|(index, _)| *index).collect::<Vec<_>>(),
            vec![0, 2]
        );
        assert!(std::ptr::eq(runtime[0].1, &operands[0]));
        assert!(std::ptr::eq(runtime[1].1, &operands[2]));

        let no_evidence = recursive_runtime_arguments(&view, refs(), &BTreeMap::new(), &symbol)
            .expect("absent declaration must not invent erased binders");
        assert_eq!(
            no_evidence
                .iter()
                .map(|(index, _)| *index)
                .collect::<Vec<_>>(),
            vec![0, 1, 2]
        );
        assert!(matches!(
            no_evidence[1].1,
            CheckedCoreBodyTerm::ErasedOmegaSubterm
        ));

        let executable = CheckedCoreBodyTerm::Variable { de_bruijn_index: 1, checked_node_id: None };
        let invalid = recursive_runtime_arguments(
            &view,
            vec![&operands[0], &executable, &operands[2]],
            &declarations,
            &symbol,
        )
        .expect_err("erased binder cannot silently consume a runtime argument");
        assert!(matches!(
            invalid,
            ErasureError::ExpressionLowering {
                lane: "erased_argument_not_omega",
                ..
            }
        ));
    }
}

fn recursive_application_spine(
    term: &CheckedCoreBodyTerm,
) -> Option<(
    &checked_core::CheckedCoreRecursiveCallView,
    Vec<&CheckedCoreBodyTerm>,
)> {
    let mut arguments = Vec::new();
    let mut current = term;
    while let CheckedCoreBodyTerm::Application { function, argument } = current {
        arguments.push(argument.as_ref());
        current = function.as_ref();
    }
    let CheckedCoreBodyTerm::RecursiveDeclarationCall(view) = current else {
        return None;
    };
    arguments.reverse();
    Some((view, arguments))
}

/// The slot, the IH head's checked node id, and the operands of a complete
/// computational IH application.
fn computational_ih_application_spine<'a>(
    term: &'a CheckedCoreBodyTerm,
    branch_remap: Option<&BranchBinderRemap>,
) -> Option<(u64, Option<u32>, Vec<&'a CheckedCoreBodyTerm>)> {
    let mut arguments = Vec::new();
    let mut current = term;
    while let CheckedCoreBodyTerm::Application { function, argument } = current {
        arguments.push(argument.as_ref());
        current = function.as_ref();
    }
    let (CheckedCoreBodyTerm::Variable {
        de_bruijn_index,
        checked_node_id,
    }
    | CheckedCoreBodyTerm::ChildResult {
        de_bruijn_index,
        checked_node_id,
        ..
    }) = current
    else {
        return None;
    };
    let slot_template_id = branch_remap?.computational_ih_slot(*de_bruijn_index, child_of_result(current))?;
    arguments.reverse();
    Some((slot_template_id, *checked_node_id, arguments))
}

/// Derive both ends of the checked-IH binder map independently of the emitted
/// `Var`, then prove that the source occurrence and the ordinary erasure remap
/// name those same ends.
fn checked_computational_ih_binder_morphism(
    root: &StableSymbol,
    branch_remap: Option<&BranchBinderRemap>,
    slot_template_id: u64,
    source_binder_index: usize,
    child: usize,
) -> Result<ken_runtime::CheckedComputationalIHBinderMorphism, ErasureError> {
    let remap = branch_remap.ok_or_else(|| {
        expression_lowering_error(
            root,
            "checked_computational_ih_binder_morphism",
            "checked computational IH has no source-to-runtime binder map",
        )
    })?;
    let (method_binder_ordinal, morphism) = remap
        .computational_ih_binder_morphism(slot_template_id)
        .ok_or_else(|| {
            expression_lowering_error(
                root,
                "checked_computational_ih_binder_morphism",
                "checked computational IH slot is absent from the active binder map",
            )
        })?;
    let method_binder_ordinal = u64::try_from(method_binder_ordinal).map_err(|_| {
        expression_lowering_error(
            root,
            "variable_index_overflow",
            "computational IH method ordinal does not fit runtime IR",
        )
    })?;
    let source_binder_index_u64 = u64::try_from(source_binder_index).map_err(|_| {
        expression_lowering_error(
            root,
            "variable_index_overflow",
            "computational IH source binder index does not fit runtime IR",
        )
    })?;
    if morphism.source_index(method_binder_ordinal) != Some(source_binder_index_u64) {
        return Err(expression_lowering_error(
            root,
            "checked_computational_ih_binder_morphism",
            "checked computational IH slot does not map to the source binder occurrence",
        ));
    }
    let runtime_binder_index = remap.runtime_index_of_child(source_binder_index, child).ok_or_else(|| {
        expression_lowering_error(
            root,
            "checked_computational_ih_runtime_binding",
            "checked computational IH has no runtime binder",
        )
    })?;
    let runtime_binder_index = u64::try_from(runtime_binder_index).map_err(|_| {
        expression_lowering_error(
            root,
            "variable_index_overflow",
            "computational IH runtime index does not fit runtime IR",
        )
    })?;
    if morphism.runtime_index(method_binder_ordinal) != Some(runtime_binder_index) {
        return Err(expression_lowering_error(
            root,
            "checked_computational_ih_binder_morphism",
            "checked computational IH slot map disagrees with ordinary variable erasure",
        ));
    }
    Ok(morphism)
}

fn lower_recursive_declaration_call(
    view: &checked_core::CheckedCoreRecursiveCallView,
    declarations: &BTreeMap<StableSymbol, checked_core::CheckedCoreDeclarationBodyView>,
    root_symbol: &StableSymbol,
) -> Result<RuntimeExpr, ErasureError> {
    reject_level_args(root_symbol, &view.level_args)?;
    require_expression_supported(
        root_symbol,
        &view.symbol,
        &view.lowerability,
        "recursive_lowerability_blocked",
    )?;
    if !matches!(
        view.admission,
        checked_core::RecursionAdmission::AcceptedStructural
            | checked_core::RecursionAdmission::AcceptedSizeChange
    ) {
        return Err(expression_lowering_error(
            root_symbol,
            "unsupported_recursive_shape",
            format!(
                "recursive call to {} has non-executable admission {:?}",
                view.symbol, view.admission
            ),
        ));
    }
    if !view.group_members.contains(&view.symbol) {
        return Err(expression_lowering_error(
            root_symbol,
            "stale_recursive_group_member",
            format!(
                "recursive call to {} is absent from group {}",
                view.symbol, view.group_symbol
            ),
        ));
    }
    if !declarations.contains_key(&view.symbol) {
        return Err(expression_lowering_error(
            root_symbol,
            "unresolved_recursive_declaration_call",
            format!(
                "recursive call to {} has no selected body view in group {}",
                view.symbol, view.group_symbol
            ),
        ));
    }
    Ok(RuntimeExpr::DeclarationRef {
        symbol: view.symbol.to_string(),
    })
}

fn lower_imported_declaration_call(
    view: &checked_core::CheckedCoreImportedDeclarationCallView,
    semantic: &checked_core::CheckedCoreSemanticInputs,
    root_symbol: &StableSymbol,
) -> Result<RuntimeExpr, ErasureError> {
    reject_level_args(root_symbol, &view.level_args)?;
    let lowerability = semantic.lowerability.get(&view.symbol).ok_or_else(|| {
        expression_lowering_error(
            root_symbol,
            "imported_declaration_missing_lowerability",
            format!(
                "imported declaration {} has no lowerability metadata",
                view.symbol
            ),
        )
    })?;
    require_expression_supported(
        root_symbol,
        &view.symbol,
        lowerability,
        "imported_declaration_lowerability_blocked",
    )?;
    if view.dependency_semantic_hash.is_empty() {
        return Err(expression_lowering_error(
            root_symbol,
            "missing_dependency_identity",
            format!(
                "imported declaration {} through {} has an empty semantic hash",
                view.symbol, view.dependency
            ),
        ));
    }
    Ok(RuntimeExpr::ImportedDeclarationRef {
        symbol: view.symbol.to_string(),
        dependency: view.dependency.to_string(),
        dependency_semantic_hash: view.dependency_semantic_hash.clone(),
    })
}

fn lower_dictionary_construction(
    view: &checked_core::CheckedCoreDictionaryConstructionView,
    root_symbol: &StableSymbol,
    lower_child: &mut LowerChild<'_>,
) -> Result<RuntimeExpr, ErasureError> {
    require_expression_supported(
        root_symbol,
        &view.dictionary.symbol,
        &view.dictionary.lowerability,
        "dictionary_lowerability_blocked",
    )?;
    validate_dictionary_field_view(root_symbol, &view.dictionary)?;
    if view.fields.len() != view.dictionary.fields.len() {
        return Err(expression_lowering_error(
            root_symbol,
            "stale_dictionary_field_selection",
            format!(
                "dictionary construction for {} carries {} fields, expected {}",
                view.dictionary.symbol,
                view.fields.len(),
                view.dictionary.fields.len()
            ),
        ));
    }

    let mut runtime_fields = Vec::new();
    for (index, (expected, value)) in view.dictionary.fields.iter().zip(&view.fields).enumerate() {
        match value {
            checked_core::CheckedCoreDictionaryFieldValue::Runtime { field, value } => {
                require_same_dictionary_field(root_symbol, expected, field)?;
                if !matches!(
                    field.runtime,
                    checked_core::DictionaryFieldRuntimeStatus::Runtime
                ) {
                    return Err(expression_lowering_error(
                        root_symbol,
                        "non_executable_dictionary_field_use",
                        format!("dictionary field {} is not executable", field.name),
                    ));
                }
                runtime_fields.push((
                    field.name.clone(),
                    lower_child(value, index as u64)?,
                ));
            }
            checked_core::CheckedCoreDictionaryFieldValue::Erased { field, .. } => {
                require_same_dictionary_field(root_symbol, expected, field)?;
                if matches!(
                    field.runtime,
                    checked_core::DictionaryFieldRuntimeStatus::Runtime
                ) {
                    return Err(expression_lowering_error(
                        root_symbol,
                        "runtime_dictionary_field_erased_value",
                        format!(
                            "runtime dictionary field {} cannot be supplied by erased bytes",
                            field.name
                        ),
                    ));
                }
            }
        }
    }

    Ok(RuntimeExpr::Record {
        fields: runtime_fields,
    })
}

fn validate_dictionary_field_view(
    root_symbol: &StableSymbol,
    dictionary: &checked_core::CheckedCoreDictionaryView,
) -> Result<(), ErasureError> {
    for (expected_position, field) in dictionary.fields.iter().enumerate() {
        if field.position != expected_position {
            return Err(expression_lowering_error(
                root_symbol,
                "stale_dictionary_field_selection",
                format!(
                    "dictionary metadata for {} has field {} at position {}, expected {}",
                    dictionary.symbol, field.name, field.position, expected_position
                ),
            ));
        }
    }
    Ok(())
}

fn require_same_dictionary_field(
    root_symbol: &StableSymbol,
    expected: &checked_core::CheckedCoreDictionaryFieldView,
    actual: &checked_core::CheckedCoreDictionaryFieldView,
) -> Result<(), ErasureError> {
    if expected == actual {
        Ok(())
    } else {
        Err(expression_lowering_error(
            root_symbol,
            "stale_dictionary_field_selection",
            format!("dictionary field view changed: expected {expected:?}, got {actual:?}"),
        ))
    }
}

fn lower_record_sigma_construction(
    view: &checked_core::CheckedCoreRecordSigmaConstructionView,
    root_symbol: &StableSymbol,
    lower_child: &mut LowerChild<'_>,
) -> Result<RuntimeExpr, ErasureError> {
    require_expression_supported(
        root_symbol,
        &view.record.symbol,
        &view.record.lowerability,
        "record_lowerability_blocked",
    )?;
    validate_record_field_view(root_symbol, &view.record)?;
    if view.fields.len() != view.record.fields.len() {
        return Err(expression_lowering_error(
            root_symbol,
            "stale_field_identity_order",
            format!(
                "record/Sigma construction for {} carries {} fields, expected {}",
                view.record.symbol,
                view.fields.len(),
                view.record.fields.len()
            ),
        ));
    }

    let mut runtime_fields = Vec::new();
    for (index, (expected, value)) in view.record.fields.iter().zip(&view.fields).enumerate() {
        match value {
            checked_core::CheckedCoreRecordSigmaFieldValue::Runtime { field, value } => {
                require_same_record_field(root_symbol, expected, field)?;
                if !matches!(field.runtime, checked_core::RuntimeFieldStatus::Runtime) {
                    return Err(expression_lowering_error(
                        root_symbol,
                        "non_runtime_record_field_value",
                        format!("field {} is not executable at runtime", field.name),
                    ));
                }
                runtime_fields.push((
                    field.name.clone(),
                    lower_child(value, index as u64)?,
                ));
            }
            checked_core::CheckedCoreRecordSigmaFieldValue::Erased { field, .. } => {
                require_same_record_field(root_symbol, expected, field)?;
                if matches!(field.runtime, checked_core::RuntimeFieldStatus::Runtime) {
                    return Err(expression_lowering_error(
                        root_symbol,
                        "runtime_field_erased_value",
                        format!(
                            "runtime field {} cannot be supplied by erased bytes",
                            field.name
                        ),
                    ));
                }
            }
        }
    }

    Ok(RuntimeExpr::Record {
        fields: runtime_fields,
    })
}

fn lower_record_sigma_projection(
    view: &checked_core::CheckedCoreRecordSigmaProjectionView,
    root_symbol: &StableSymbol,
    lower_child: &mut LowerChild<'_>,
) -> Result<RuntimeExpr, ErasureError> {
    require_expression_supported(
        root_symbol,
        &view.record.symbol,
        &view.record.lowerability,
        "record_lowerability_blocked",
    )?;
    validate_record_field_view(root_symbol, &view.record)?;
    let expected = view.record.fields.get(view.field.position).ok_or_else(|| {
        expression_lowering_error(
            root_symbol,
            "stale_field_identity_order",
            format!(
                "record/Sigma projection for {} references missing field position {}",
                view.record.symbol, view.field.position
            ),
        )
    })?;
    require_same_record_field(root_symbol, expected, &view.field)?;
    if !matches!(
        view.field.runtime,
        checked_core::RuntimeFieldStatus::Runtime
    ) {
        return Err(expression_lowering_error(
            root_symbol,
            "non_executable_erased_field_projection",
            format!(
                "field {} of {} is erased and cannot become a runtime value",
                view.field.name, view.record.symbol
            ),
        ));
    }
    for skipped in &view.skipped_fields {
        let Some(expected) = view.record.fields.get(skipped.position) else {
            return Err(expression_lowering_error(
                root_symbol,
                "stale_field_identity_order",
                format!(
                    "record/Sigma projection for {} skips missing field position {}",
                    view.record.symbol, skipped.position
                ),
            ));
        };
        require_same_record_field(root_symbol, expected, skipped)?;
    }

    Ok(RuntimeExpr::Project {
        record: Box::new(lower_child(&view.base, 0)?),
        field: view.field.name.clone(),
    })
}

fn validate_record_field_view(
    root_symbol: &StableSymbol,
    record: &checked_core::CheckedCoreRecordSigmaView,
) -> Result<(), ErasureError> {
    for (expected_position, field) in record.fields.iter().enumerate() {
        if field.position != expected_position {
            return Err(expression_lowering_error(
                root_symbol,
                "stale_field_identity_order",
                format!(
                    "record/Sigma metadata for {} has field {} at position {}, expected {}",
                    record.symbol, field.name, field.position, expected_position
                ),
            ));
        }
    }
    Ok(())
}

fn require_same_record_field(
    root_symbol: &StableSymbol,
    expected: &checked_core::CheckedCoreRecordSigmaFieldView,
    actual: &checked_core::CheckedCoreRecordSigmaFieldView,
) -> Result<(), ErasureError> {
    if expected == actual {
        Ok(())
    } else {
        Err(expression_lowering_error(
            root_symbol,
            "stale_field_identity_order",
            format!("record/Sigma field view changed: expected {expected:?}, got {actual:?}"),
        ))
    }
}

fn lower_primitive_literal(
    root_symbol: &StableSymbol,
    view: &checked_core::CheckedCorePrimitiveView,
) -> Result<RuntimeExpr, ErasureError> {
    require_expression_supported(
        root_symbol,
        &view.symbol,
        &view.lowerability,
        "primitive_lowerability_blocked",
    )?;
    if !matches!(
        view.reduction,
        checked_core::PrimitiveReductionMetadata::Literal
    ) {
        return Err(expression_lowering_error(
            root_symbol,
            "stale_primitive_metadata",
            format!(
                "primitive literal view for {} has non-literal reduction {:?}",
                view.symbol, view.reduction
            ),
        ));
    }
    if !matches!(view.partiality, PartialityMetadata::Total) {
        return Err(expression_lowering_error(
            root_symbol,
            "primitive_literal_partiality_unsupported",
            format!(
                "primitive literal {} carries partiality metadata",
                view.symbol
            ),
        ));
    }

    primitive_literal_value(&view.registry_symbol)
        .map(RuntimeExpr::Value)
        .ok_or_else(|| {
            expression_lowering_error(
                root_symbol,
                "unsupported_primitive_literal",
                format!(
                    "primitive literal {} has unsupported registry symbol {}",
                    view.symbol, view.registry_symbol
                ),
            )
        })
}

fn lower_primitive_application(
    view: &checked_core::CheckedCorePrimitiveApplicationView,
    declarations: &BTreeMap<StableSymbol, checked_core::CheckedCoreDeclarationBodyView>,
    semantic: &checked_core::CheckedCoreSemanticInputs,
    stack: &mut Vec<StableSymbol>,
    root_symbol: &StableSymbol,
    context_depth: usize,
    branch_remap: Option<&BranchBinderRemap>,
) -> Result<RuntimeExpr, ErasureError> {
    require_primitive_operation(root_symbol, view)?;
    let mut args = Vec::with_capacity(view.arguments.len());
    for argument in &view.arguments {
        args.push(lower_body_term_inner(
            argument,
            declarations,
            semantic,
            stack,
            root_symbol,
            context_depth,
            branch_remap,
        )?);
    }

    Ok(RuntimeExpr::PrimitiveCall {
        primitive: runtime_primitive_from_view(root_symbol, &view.primitive),
        args,
    })
}

/// A primitive applied to its arguments lowers only as an operation that
/// native code supports.
fn require_primitive_operation(
    root_symbol: &StableSymbol,
    view: &checked_core::CheckedCorePrimitiveApplicationView,
) -> Result<(), ErasureError> {
    require_expression_supported(
        root_symbol,
        &view.primitive.symbol,
        &view.primitive.lowerability,
        "primitive_lowerability_blocked",
    )?;
    if !matches!(
        view.primitive.reduction,
        checked_core::PrimitiveReductionMetadata::Op
    ) {
        return Err(expression_lowering_error(
            root_symbol,
            "stale_primitive_metadata",
            format!(
                "primitive application view for {} has non-op reduction {:?}",
                view.primitive.symbol, view.primitive.reduction
            ),
        ));
    }
    Ok(())
}

fn primitive_literal_value(registry_symbol: &str) -> Option<RuntimeValue> {
    if let Some(raw) = registry_symbol.strip_prefix("lit_int_") {
        return raw
            .parse::<i64>()
            .ok()
            .map(|value| RuntimeValue::Int(value.into()));
    }
    match registry_symbol {
        "lit_bool_true" => return Some(RuntimeValue::Bool(true)),
        "lit_bool_false" => return Some(RuntimeValue::Bool(false)),
        _ => {}
    }
    if let Some(raw) = registry_symbol.strip_prefix("lit_string_") {
        return Some(RuntimeValue::String(raw.to_string()));
    }
    if let Some(raw) = registry_symbol.strip_prefix("lit_bytes_hex_") {
        return decode_hex_bytes(raw).map(RuntimeValue::Bytes);
    }
    None
}

fn decode_hex_bytes(raw: &str) -> Option<Vec<u8>> {
    let bytes = raw.as_bytes();
    if bytes.len() % 2 != 0 {
        return None;
    }
    let mut out = Vec::with_capacity(bytes.len() / 2);
    for pair in bytes.chunks_exact(2) {
        let high = hex_nibble(pair[0])?;
        let low = hex_nibble(pair[1])?;
        out.push((high << 4) | low);
    }
    Some(out)
}

fn hex_nibble(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

fn runtime_primitive_from_view(
    root_symbol: &StableSymbol,
    view: &checked_core::CheckedCorePrimitiveView,
) -> RuntimePrimitive {
    let constructor = |family: &str, name: &str| {
        let package = root_symbol
            .components
            .first()
            .cloned()
            .unwrap_or_else(|| "package".to_string());
        let family = StableSymbol::new(
            checked_core::SymbolNamespace::Declaration,
            vec![package, family.to_string()],
        );
        StableSymbol::constructor(&family, name).to_string()
    };
    let partiality = match view.registry_symbol.as_str() {
        "bytes_at" => RuntimePartiality::SafeOption {
            none: constructor("Option", "None"),
            some: constructor("Option", "Some"),
            obligation: Some(StableSymbol::obligation("bytes_at.bounds").to_string()),
        },
        "bytes_slice" => RuntimePartiality::SafeOption {
            none: constructor("Option", "None"),
            some: constructor("Option", "Some"),
            obligation: None,
        },
        "bytes_decode" => RuntimePartiality::SafeResult {
            err: constructor("Result", "Err"),
            ok: constructor("Result", "Ok"),
            error: constructor("Utf8Error", "InvalidUtf8"),
        },
        _ => runtime_partiality_from_checked(&view.partiality),
    };
    RuntimePrimitive {
        symbol: view.registry_symbol.clone(),
        partiality,
    }
}

fn runtime_partiality_from_checked(partiality: &PartialityMetadata) -> RuntimePartiality {
    match partiality {
        PartialityMetadata::Total => RuntimePartiality::Total,
        PartialityMetadata::CheckedPartial { obligation } => RuntimePartiality::CheckedTrap {
            obligation: obligation.to_string(),
        },
        PartialityMetadata::TrustedPartial { assumption } => RuntimePartiality::TrustedTrap {
            assumption: assumption.to_string(),
        },
    }
}

fn constructor_application_spine<'a>(
    term: &'a CheckedCoreBodyTerm,
) -> Option<(
    &'a checked_core::CheckedCoreConstructorView,
    Vec<&'a CheckedCoreBodyTerm>,
)> {
    let mut args = Vec::new();
    let mut current = term;
    while let CheckedCoreBodyTerm::Application { function, argument } = current {
        args.push(argument.as_ref());
        current = function.as_ref();
    }
    let CheckedCoreBodyTerm::ConstructorReference(constructor) = current else {
        return None;
    };
    args.reverse();
    Some((constructor, args))
}

/// The runtime slot of a constructor field whose argument the Ω plan erased
/// at this site. Data layouts are positional and keep every field (match
/// methods bind it), so the slot is kept and filled with an inert immediate
/// that no computation reads: an Ω-typed field binder has only Ω occurrences.
fn erased_constructor_field() -> RuntimeExpr {
    RuntimeExpr::Value(RuntimeValue::Bool(false))
}

fn lower_constructor_application(
    constructor: &checked_core::CheckedCoreConstructorView,
    args: &[&CheckedCoreBodyTerm],
    declarations: &BTreeMap<StableSymbol, checked_core::CheckedCoreDeclarationBodyView>,
    semantic: &checked_core::CheckedCoreSemanticInputs,
    stack: &mut Vec<StableSymbol>,
    root_symbol: &StableSymbol,
    context_depth: usize,
    branch_remap: Option<&BranchBinderRemap>,
) -> Result<RuntimeExpr, ErasureError> {
    reject_level_args_for_family(
        root_symbol,
        &constructor.level_args,
        semantic,
        &constructor.family_symbol,
    )?;
    require_expression_supported(
        root_symbol,
        &constructor.family_symbol,
        &constructor.family_lowerability,
        "data_lowerability_blocked",
    )?;
    require_expression_supported(
        root_symbol,
        &constructor.symbol,
        &constructor.constructor_lowerability,
        "constructor_lowerability_blocked",
    )?;
    let expected = constructor.family_parameter_count + constructor.argument_count;
    if args.len() != expected {
        return Err(expression_lowering_error(
            root_symbol,
            "constructor_arity_mismatch",
            format!(
                "constructor {} expects {} family parameters plus {} runtime arguments, got {}",
                constructor.symbol,
                constructor.family_parameter_count,
                constructor.argument_count,
                args.len()
            ),
        ));
    }
    let runtime_args = args[constructor.family_parameter_count..]
        .iter()
        .map(|arg| {
            if matches!(**arg, CheckedCoreBodyTerm::ErasedOmegaSubterm) {
                return Ok(erased_constructor_field());
            }
            lower_body_term_inner(
                arg,
                declarations,
                semantic,
                stack,
                root_symbol,
                context_depth,
                branch_remap,
            )
        })
        .collect::<Result<Vec<_>, _>>()?;
    Ok(RuntimeExpr::Construct {
        constructor: constructor.symbol.to_string(),
        args: runtime_args,
    })
}

/// The lists in the process input are `List Bytes` and `List (Prod Bytes Bytes)`,
/// and its pairs are `Prod Bytes Bytes`. A match on any other list or pair never
/// meets one of them. A type whose head may still unfold keeps the lane.
fn checked_match_borrowed_lane(
    view: &checked_core::CheckedCoreMatchView,
    semantic: &checked_core::CheckedCoreSemanticInputs,
    owner: &StableSymbol,
) -> Result<BorrowedLaneAdmission, ErasureError> {
    use checked_core::RigidCheckedType::Former;

    let Some(package) = owner.components.first() else {
        return Ok(BorrowedLaneAdmission::ByCaseFamily);
    };
    let list = StableSymbol::declaration(package, &[], "List");
    let prod = StableSymbol::declaration(package, &[], "Prod");
    // A projected match takes a container of a fold's children apart. The process
    // input holds only Bytes.
    if view.support_elimination.as_ref().is_some_and(|s| s.family == list || s.family == prod) {
        return Ok(BorrowedLaneAdmission::ExcludedByCheckedType);
    }
    let parameter_count = if view.family_symbol == list {
        1
    } else if view.family_symbol == prod {
        2
    } else {
        return Ok(BorrowedLaneAdmission::ByCaseFamily);
    };
    let bytes = StableSymbol::declaration(package, &[], "Bytes");
    let former = |checked_type: &[u8]| {
        checked_core::checked_type_rigid_former(semantic, checked_type, &bytes).map_err(|reason| {
            ErasureError::ExpressionLowering {
                symbol: owner.clone(),
                lane: "malformed_checked_declaration_body",
                reason,
            }
        })
    };
    for parameter in view.parameters.iter().take(parameter_count) {
        let fields = match former(parameter)? {
            None => continue,
            Some(Former(head, _)) if head == bytes => continue,
            Some(Former(head, fields)) if view.family_symbol == list && head == prod => fields,
            Some(_) => return Ok(BorrowedLaneAdmission::ExcludedByCheckedType),
        };
        for field in &fields {
            match former(field)? {
                None => {}
                Some(Former(head, _)) if head == bytes => {}
                Some(_) => return Ok(BorrowedLaneAdmission::ExcludedByCheckedType),
            }
        }
    }
    Ok(BorrowedLaneAdmission::ByCaseFamily)
}

fn runtime_lifted_host_positions(
    view: &checked_core::CheckedCoreMatchView,
    branch: usize,
    owner: &StableSymbol,
) -> Vec<ken_runtime::RuntimeLiftedHostPosition> {
    view.lifted_host_positions(branch).iter().map(|leaf| ken_runtime::RuntimeLiftedHostPosition {
        source_position: leaf.source_position,
        child_path: leaf.child_path.iter().map(|part| part.runtime_field().to_string()).collect(),
        owner: owner.to_string(),
        host_match_ordinal: leaf.host_match_ordinal,
    }).collect()
}

fn lower_match_view(
    view: &checked_core::CheckedCoreMatchView,
    declarations: &BTreeMap<StableSymbol, checked_core::CheckedCoreDeclarationBodyView>,
    semantic: &checked_core::CheckedCoreSemanticInputs,
    stack: &mut Vec<StableSymbol>,
    root_symbol: &StableSymbol,
    context_depth: usize,
    branch_remap: Option<&BranchBinderRemap>,
) -> Result<RuntimeExpr, ErasureError> {
    reject_level_args_for_family(root_symbol, &view.level_args, semantic, &view.family_symbol)?;
    let scrutinee = Box::new(lower_body_term_inner(
        &view.scrutinee,
        declarations,
        semantic,
        stack,
        root_symbol,
        context_depth,
        branch_remap,
    )?);
    let computational = match_uses_computational_recursive_hypothesis(view, root_symbol)?;
    let mut cases = Vec::with_capacity(view.branches.len());
    for (branch_index, branch) in view.branches.iter().enumerate() {
        let constructor = view.runtime_constructor(branch_index);
        reject_level_args_for_family(
            root_symbol,
            &constructor.level_args,
            semantic,
            &constructor.family_symbol,
        )?;
        require_expression_supported(
            root_symbol,
            &constructor.family_symbol,
            &constructor.family_lowerability,
            "data_lowerability_blocked",
        )?;
        require_expression_supported(
            root_symbol,
            &constructor.symbol,
            &constructor.constructor_lowerability,
            "constructor_lowerability_blocked",
        )?;
        let (body, source_binder_count, mut remap) = enter_match_branch_with_lifted_positions(
            &branch.method,
            &branch.constructor,
            constructor,
            view.lifted_host_positions(branch_index),
            computational,
            Vec::new(),
            view.convoy_erased_proof_binder,
            branch_remap,
            root_symbol,
        )?;
        let (body, convoy_binders) = peel_convoy_proof_method(
            body,
            view.convoy_erased_proof_binder,
            root_symbol,
            &constructor.symbol,
        )?;
        if convoy_binders != 0 {
            remap = remap.enter_binding(true);
        }
        cases.push((
            constructor,
            runtime_lifted_host_positions(view, branch_index, stack.last().unwrap_or(root_symbol)),
            lower_body_term_inner(
                body,
                declarations,
                semantic,
                stack,
                root_symbol,
                context_depth + source_binder_count + convoy_binders,
                Some(&remap),
            )?,
        ));
    }
    let default = RuntimeTrap {
        code: RuntimeTrapCode::PatternMatchFailure,
        message: format!("no runtime match case selected for {}", view.family_symbol),
    };
    if computational {
        Ok(RuntimeExpr::ComputationalMatch {
            scrutinee,
            cases: cases
                .into_iter()
                .map(|(constructor, lifted_host_positions, body)| RuntimeComputationalMatchCase {
                    constructor: constructor.symbol.to_string(),
                    argument_binders: constructor.argument_count,
                    recursive_positions: constructor.recursive_positions.clone(),
                    lifted_host_positions,
                    body,
                })
                .collect(),
            default,
        })
    } else {
        Ok(RuntimeExpr::Match {
            scrutinee,
            cases: cases
                .into_iter()
                .map(|(constructor, _, body)| RuntimeMatchCase {
                    constructor: constructor.symbol.to_string(),
                    binders: constructor.argument_count,
                    body,
                })
                .collect(),
            default,
            borrowed_lane: checked_match_borrowed_lane(view, semantic, root_symbol)?,
        })
    }
}

fn is_generated_all_support(
    semantic: &checked_core::CheckedCoreSemanticInputs,
    family: &StableSymbol,
) -> bool {
    semantic.all_support_origins.contains_key(family)
}

fn reject_level_args_for_family(
    root: &StableSymbol,
    level_args: &[CheckedCoreLevelView],
    semantic: &checked_core::CheckedCoreSemanticInputs,
    family: &StableSymbol,
) -> Result<(), ErasureError> {
    if is_generated_all_support(semantic, family) {
        Ok(())
    } else {
        reject_level_args(root, level_args)
    }
}

fn peel_convoy_proof_method<'a>(
    method: &'a CheckedCoreBodyTerm,
    convoy: bool,
    root: &StableSymbol,
    constructor: &StableSymbol,
) -> Result<(&'a CheckedCoreBodyTerm, usize), ErasureError> {
    if !convoy {
        return Ok((method, 0));
    }
    match method {
        CheckedCoreBodyTerm::Lambda {
            body,
            erased_parameter: true,
            ..
        } => Ok((body, 1)),
        _ => Err(expression_lowering_error(
            root,
            "convoy_proof_not_erased",
            format!("branch for {constructor} lacks a classified Ω proof binder"),
        )),
    }
}

fn peel_match_branch_method<'a>(
    mut method: &'a CheckedCoreBodyTerm,
    binders: usize,
    root_symbol: &StableSymbol,
    constructor: &StableSymbol,
) -> Result<&'a CheckedCoreBodyTerm, ErasureError> {
    for position in 0..binders {
        let CheckedCoreBodyTerm::Lambda { body, .. } = method else {
            return Err(expression_lowering_error(
                root_symbol,
                "match_branch_arity_mismatch",
                format!(
                    "branch for constructor {constructor} is missing binder {position} of {binders}"
                ),
            ));
        };
        method = body.as_ref();
    }
    Ok(method)
}

/// Peel one match branch's checked method and enter its binders. The method
/// binds its constructor's fields, its recursive hypotheses, then any tail
/// fields an enclosing nested constructor sub-pattern deferred to this match.
///
/// The elaborator compiles a constructor sub-pattern nested at field p-1 of an
/// n-field constructor, with p < n, as p binders and then a match on binder 0
/// whose motive abstracts the later fields: each of that match's methods binds
/// them after its own binders. The runtime case still binds all n fields, so
/// the fields left unbound are deferred to the nested match by runtime slot,
/// and its methods' binders for them alias those slots. Any other method with
/// too few binders keeps the arity refusal. Returns the body, the number of
/// source binders peeled, and the remap for the body.
#[cfg(test)]
fn enter_match_branch<'a>(
    method: &'a CheckedCoreBodyTerm,
    constructor: &checked_core::CheckedCoreConstructorView,
    runtime_constructor: &checked_core::CheckedCoreConstructorView,
    computational: bool,
    recursive_slot_templates: Vec<u64>,
    convoy: bool,
    branch_remap: Option<&BranchBinderRemap>,
    root_symbol: &StableSymbol,
) -> Result<(&'a CheckedCoreBodyTerm, usize, BranchBinderRemap), ErasureError> {
    enter_match_branch_with_lifted_positions(method, constructor, runtime_constructor, &[], computational,
        recursive_slot_templates, convoy, branch_remap, root_symbol)
}

fn enter_match_branch_with_lifted_positions<'a>(
    method: &'a CheckedCoreBodyTerm,
    constructor: &checked_core::CheckedCoreConstructorView,
    runtime_constructor: &checked_core::CheckedCoreConstructorView,
    lifted: &[checked_core::CheckedLiftedHostPosition],
    computational: bool,
    recursive_slot_templates: Vec<u64>,
    convoy: bool,
    branch_remap: Option<&BranchBinderRemap>,
    root_symbol: &StableSymbol,
) -> Result<(&'a CheckedCoreBodyTerm, usize, BranchBinderRemap), ErasureError> {
    use checked_core::LiftedIHBranchTreatment;

    let base = branch_remap.cloned().unwrap_or_default();
    let inherited = base.deferred_tail.clone();
    let argument_count = constructor.argument_count;
    let treatment = checked_core::lifted_ih_branch_treatment(
        method,
        constructor,
        inherited.len(),
    );
    if treatment == LiftedIHBranchTreatment::Refuse {
        return Err(nested_lifted_ih_use(root_symbol, &constructor.symbol));
    }
    let recursive_count = constructor.ih_binder_count();
    let binders = argument_count + recursive_count + inherited.len();
    let mut body = method;
    let mut peeled = 0;
    while peeled < binders {
        let CheckedCoreBodyTerm::Lambda { body: next, .. } = body else {
            break;
        };
        body = next.as_ref();
        peeled += 1;
    }
    let arity_mismatch = || {
        expression_lowering_error(
            root_symbol,
            "match_branch_arity_mismatch",
            format!(
                "branch for constructor {} is missing binder {peeled} of {binders}",
                constructor.symbol
            ),
        )
    };
    let nested_split = matches!(
        body,
        CheckedCoreBodyTerm::Match(nested)
            if matches!(*nested.scrutinee, CheckedCoreBodyTerm::Variable { de_bruijn_index: 0, .. })
                && !nested.convoy_erased_proof_binder
    );
    // An IH-bearing case may stop short only at one of its own fields, and only
    // when its IHs are erased: the shared classifier refuses any IH read below.
    let ih_short_refused = recursive_count != 0
        && (computational || !lifted.is_empty() || peeled > argument_count);
    if peeled < binders && (peeled == 0 || !nested_split || ih_short_refused || convoy) {
        return Err(arity_mismatch());
    }
    if !inherited.is_empty() && (computational || convoy) {
        return Err(expression_lowering_error(
            root_symbol,
            "match_deferred_tail_unsupported",
            format!(
                "branch for constructor {} binds deferred tail fields under a computational or convoy match",
                constructor.symbol
            ),
        ));
    }
    let source_fields = peeled.min(argument_count);
    let mut next_runtime = 0;
    let suffix_start = if lifted.is_empty() { argument_count } else { runtime_constructor.argument_count };
    let mut evidence_ordinals = vec![None; argument_count - suffix_start];
    let direct_ordinals = constructor.ih_positions().iter().map(|position| {
        (computational && constructor.recursive_positions.contains(position)).then(|| {
            let ordinal = next_runtime;
            next_runtime += 1;
            ordinal
        })
    }).collect::<Vec<_>>();
    for leaf in lifted {
        evidence_ordinals[leaf.evidence_binder - suffix_start].get_or_insert(next_runtime);
        next_runtime += 1;
    }
    evidence_ordinals.extend(direct_ordinals);
    // A short IH-bearing case binds none of its IH binders here; they are
    // deferred erased below. Every other case keeps its ordinals unchanged.
    let short_ih_case = peeled < binders && recursive_count != 0;
    if short_ih_case {
        evidence_ordinals.clear();
    }
    let remap = base.enter_match_fields(
        if peeled < binders { source_fields } else { suffix_start },
        runtime_constructor.argument_count,
        evidence_ordinals,
        if short_ih_case { 0 } else { next_runtime },
        recursive_slot_templates,
    );
    let runtime_binders = runtime_constructor.argument_count + next_runtime;
    let inherited = inherited
        .into_iter()
        .map(|slot| slot.map(|slot| slot + runtime_binders))
        .collect::<Vec<_>>();
    let own_binders = argument_count + recursive_count;
    let aliased = peeled.saturating_sub(own_binders).min(inherited.len());
    let mut remap = if inherited.is_empty() {
        remap
    } else {
        remap.enter_alias(inherited[..aliased].to_vec())
    };
    if peeled < binders {
        // No IH of this case has a runtime slot here, so field j of this case is
        // runtime slot j, and its IH binders are deferred erased.
        remap.deferred_tail = (source_fields..argument_count)
            .map(Some)
            .chain(std::iter::repeat_n(None, recursive_count))
            .chain(inherited[aliased..].iter().copied())
            .collect();
    }
    Ok((body, peeled, remap))
}

fn match_uses_computational_recursive_hypothesis(
    view: &checked_core::CheckedCoreMatchView,
    root_symbol: &StableSymbol,
) -> Result<bool, ErasureError> {
    checked_core::checked_match_uses_computational_recursive_hypothesis(view)
        .map_err(|error| match_classification_error(root_symbol, error))
}

fn match_classification_error(
    root_symbol: &StableSymbol,
    error: checked_core::CheckedComputationalIHClassificationError,
) -> ErasureError {
    use checked_core::CheckedComputationalIHClassificationError;
    match error {
        CheckedComputationalIHClassificationError::MissingBinder { constructor, position, binders } => expression_lowering_error(
            root_symbol,
            "match_branch_arity_mismatch",
            format!("branch for constructor {constructor} is missing binder {position} of {binders}"),
        ),
        CheckedComputationalIHClassificationError::NestedLiftedIHUse { constructor } => {
            nested_lifted_ih_use(root_symbol, &constructor)
        }
        CheckedComputationalIHClassificationError::NestedPatternIHUse { constructor } => expression_lowering_error(
            root_symbol,
            "nested_pattern_ih_use",
            format!("branch for constructor {constructor} stops at a nested pattern in a match that uses an IH"),
        ),
    }
}

fn nested_lifted_ih_use(root: &StableSymbol, constructor: &StableSymbol) -> ErasureError {
    expression_lowering_error(
        root,
        "nested_lifted_ih_use",
        format!("branch for constructor {constructor} uses an IH in a lifted method telescope"),
    )
}

fn require_expression_supported(
    root_symbol: &StableSymbol,
    symbol: &StableSymbol,
    status: &LowerabilityStatus,
    lane: &'static str,
) -> Result<(), ErasureError> {
    if status.blocks_lowering() {
        Err(expression_lowering_error(
            root_symbol,
            lane,
            format!("{symbol} lowerability is blocking: {status:?}"),
        ))
    } else {
        Ok(())
    }
}

fn reject_level_args(
    owner: &StableSymbol,
    level_args: &[CheckedCoreLevelView],
) -> Result<(), ErasureError> {
    if level_args.is_empty() {
        Ok(())
    } else {
        Err(expression_lowering_error(
            owner,
            "level_arguments_unsupported",
            "runtime expression lowering does not instantiate level-polymorphic direct calls",
        ))
    }
}

/// Whether `predicate` holds for `term` or any checked subterm of it. Every
/// runtime child is visited; erased and type-level children carry no checked
/// Constructor node.
fn checked_subterm_any(
    term: &CheckedCoreBodyTerm,
    predicate: &mut impl FnMut(&CheckedCoreBodyTerm) -> bool,
) -> bool {
    if predicate(term) {
        return true;
    }
    match term {
        CheckedCoreBodyTerm::Variable { .. }
        | CheckedCoreBodyTerm::ChildResult { .. }
        | CheckedCoreBodyTerm::IntegerLiteral { .. }
        | CheckedCoreBodyTerm::DirectDeclarationCall { .. }
        | CheckedCoreBodyTerm::RecursiveDeclarationCall(_)
        | CheckedCoreBodyTerm::ImportedDeclarationCall(_)
        | CheckedCoreBodyTerm::PrimitiveLiteral(_)
        | CheckedCoreBodyTerm::ConstructorReference(_)
        | CheckedCoreBodyTerm::ErasedConstructorArgument { .. }
        | CheckedCoreBodyTerm::CarriedTypeArgument { .. }
        | CheckedCoreBodyTerm::ErasedOmegaSubterm
        | CheckedCoreBodyTerm::Unreachable => false,
        CheckedCoreBodyTerm::PrimitiveApplication(view) => view
            .arguments
            .iter()
            .any(|argument| checked_subterm_any(argument, predicate)),
        CheckedCoreBodyTerm::Lambda { body, .. } => checked_subterm_any(body, predicate),
        CheckedCoreBodyTerm::Application { function, argument } => {
            checked_subterm_any(function, predicate) || checked_subterm_any(argument, predicate)
        }
        CheckedCoreBodyTerm::Let { value, body, .. } => {
            checked_subterm_any(value, predicate) || checked_subterm_any(body, predicate)
        }
        CheckedCoreBodyTerm::Match(view) => {
            checked_subterm_any(&view.scrutinee, predicate)
                || view
                    .branches
                    .iter()
                    .any(|branch| checked_subterm_any(&branch.method, predicate))
        }
        CheckedCoreBodyTerm::StructuralPair { first, second } => {
            checked_subterm_any(first, predicate) || checked_subterm_any(second, predicate)
        }
        CheckedCoreBodyTerm::StructuralFirstProjection(pair)
        | CheckedCoreBodyTerm::StructuralSecondProjection(pair) => {
            checked_subterm_any(pair, predicate)
        }
        CheckedCoreBodyTerm::RecordSigmaConstruction(view) => {
            view.fields.iter().any(|field| match field {
                checked_core::CheckedCoreRecordSigmaFieldValue::Runtime { value, .. } => {
                    checked_subterm_any(value, predicate)
                }
                checked_core::CheckedCoreRecordSigmaFieldValue::Erased { .. } => false,
            })
        }
        CheckedCoreBodyTerm::RecordSigmaProjection(view) => {
            checked_subterm_any(&view.base, predicate)
        }
        CheckedCoreBodyTerm::DictionaryConstruction(view) => {
            view.fields.iter().any(|field| match field {
                checked_core::CheckedCoreDictionaryFieldValue::Runtime { value, .. } => {
                    checked_subterm_any(value, predicate)
                }
                checked_core::CheckedCoreDictionaryFieldValue::Erased { .. } => false,
            })
        }
    }
}

fn has_free_variable_at_or_above(term: &CheckedCoreBodyTerm, bound: usize) -> bool {
    match term {
        CheckedCoreBodyTerm::Variable { de_bruijn_index, .. }
        | CheckedCoreBodyTerm::ChildResult { de_bruijn_index, .. } => *de_bruijn_index >= bound,
        CheckedCoreBodyTerm::IntegerLiteral { .. } => false,
        CheckedCoreBodyTerm::DirectDeclarationCall { .. } => false,
        CheckedCoreBodyTerm::RecursiveDeclarationCall(_) => false,
        CheckedCoreBodyTerm::ImportedDeclarationCall(_) => false,
        CheckedCoreBodyTerm::PrimitiveLiteral(_) => false,
        CheckedCoreBodyTerm::PrimitiveApplication(view) => view
            .arguments
            .iter()
            .any(|argument| has_free_variable_at_or_above(argument, bound)),
        CheckedCoreBodyTerm::ConstructorReference(_) => false,
        CheckedCoreBodyTerm::ErasedConstructorArgument { .. }
        | CheckedCoreBodyTerm::CarriedTypeArgument { .. }
        | CheckedCoreBodyTerm::ErasedOmegaSubterm
        | CheckedCoreBodyTerm::Unreachable => false,
        CheckedCoreBodyTerm::Lambda { body, .. } => has_free_variable_at_or_above(body, bound + 1),
        CheckedCoreBodyTerm::Application { function, argument } => {
            has_free_variable_at_or_above(function, bound)
                || has_free_variable_at_or_above(argument, bound)
        }
        CheckedCoreBodyTerm::Let { value, body, .. } => {
            has_free_variable_at_or_above(value, bound)
                || has_free_variable_at_or_above(body, bound + 1)
        }
        CheckedCoreBodyTerm::Match(view) => {
            has_free_variable_at_or_above(&view.scrutinee, bound)
                || view
                    .branches
                    .iter()
                    .any(|branch| has_free_variable_at_or_above(&branch.method, bound))
        }
        CheckedCoreBodyTerm::StructuralPair { first, second } => {
            has_free_variable_at_or_above(first, bound)
                || has_free_variable_at_or_above(second, bound)
        }
        CheckedCoreBodyTerm::StructuralFirstProjection(pair)
        | CheckedCoreBodyTerm::StructuralSecondProjection(pair) => {
            has_free_variable_at_or_above(pair, bound)
        }
        CheckedCoreBodyTerm::RecordSigmaConstruction(view) => {
            view.fields.iter().any(|field| match field {
                checked_core::CheckedCoreRecordSigmaFieldValue::Runtime { value, .. } => {
                    has_free_variable_at_or_above(value, bound)
                }
                checked_core::CheckedCoreRecordSigmaFieldValue::Erased { .. } => false,
            })
        }
        CheckedCoreBodyTerm::RecordSigmaProjection(view) => {
            has_free_variable_at_or_above(&view.base, bound)
        }
        CheckedCoreBodyTerm::DictionaryConstruction(view) => {
            view.fields.iter().any(|field| match field {
                checked_core::CheckedCoreDictionaryFieldValue::Runtime { value, .. } => {
                    has_free_variable_at_or_above(value, bound)
                }
                checked_core::CheckedCoreDictionaryFieldValue::Erased { .. } => false,
            })
        }
    }
}

fn expression_view_error(symbol: &StableSymbol, err: CheckedCoreBodyViewError) -> ErasureError {
    expression_lowering_error(symbol, err.lane(), err.to_string())
}

fn expression_lowering_error(
    symbol: &StableSymbol,
    lane: &'static str,
    reason: impl Into<String>,
) -> ErasureError {
    ErasureError::ExpressionLowering {
        symbol: symbol.clone(),
        lane,
        reason: reason.into(),
    }
}

fn lower_primitive(
    symbol: &StableSymbol,
    meta: &PrimitiveMetadata,
) -> Result<RuntimeDeclarationKind, ErasureError> {
    require_supported(symbol, &meta.lowerability)?;
    Ok(RuntimeDeclarationKind::Primitive {
        op: RuntimePrimitive {
            symbol: meta.registry_symbol.clone(),
            partiality: runtime_partiality_from_checked(&meta.partiality),
        },
    })
}

fn lower_data(
    symbol: &StableSymbol,
    meta: &DataMetadata,
) -> Result<RuntimeDeclarationKind, ErasureError> {
    require_supported(symbol, &meta.lowerability)?;
    require_supported(symbol, &meta.eliminator)?;
    for ctor in &meta.constructors {
        require_supported(&ctor.symbol, &ctor.lowerability)?;
    }
    Ok(RuntimeDeclarationKind::Data {
        constructors: meta
            .constructors
            .iter()
            .map(|ctor| RuntimeConstructor {
                symbol: ctor.symbol.to_string(),
                runtime_arg_count: ctor.argument_count,
            })
            .collect(),
    })
}

fn lower_record(
    symbol: &StableSymbol,
    meta: &RecordSigmaMetadata,
) -> Result<RuntimeDeclarationKind, ErasureError> {
    require_supported(symbol, &meta.lowerability)?;
    Ok(RuntimeDeclarationKind::Record {
        fields: meta
            .fields
            .iter()
            .map(|field| RuntimeField {
                name: field.name.clone(),
                status: match field.runtime {
                    crate::checked_core::RuntimeFieldStatus::Runtime => RuntimeFieldStatus::Runtime,
                    crate::checked_core::RuntimeFieldStatus::ErasedLaw => {
                        RuntimeFieldStatus::ErasedLaw
                    }
                    crate::checked_core::RuntimeFieldStatus::ErasedProof => {
                        RuntimeFieldStatus::ErasedProof
                    }
                },
            })
            .collect(),
    })
}

fn lower_recursion(
    symbol: &StableSymbol,
    meta: &RecursionMetadata,
) -> Result<RuntimeDeclarationKind, ErasureError> {
    require_supported(symbol, &meta.lowerability)?;
    Ok(RuntimeDeclarationKind::RecursiveGroup {
        members: meta.group_members.iter().map(ToString::to_string).collect(),
    })
}

fn lower_effects(
    symbol: &StableSymbol,
    meta: &EffectsForeignMetadata,
) -> Result<RuntimeDeclarationKind, ErasureError> {
    require_supported(symbol, &meta.lowerability)?;
    Ok(RuntimeDeclarationKind::EffectBoundary {
        effects: meta.declared_effects.clone(),
    })
}

fn lower_class_instance(
    symbol: &StableSymbol,
    meta: &ClassInstanceMetadata,
) -> Result<RuntimeDeclarationKind, ErasureError> {
    require_supported(symbol, &meta.lowerability)?;
    match meta.kind {
        ClassInstanceKind::Class | ClassInstanceKind::Instance | ClassInstanceKind::Dictionary => {
            Ok(RuntimeDeclarationKind::MetadataOnly)
        }
    }
}

fn require_supported(
    symbol: &StableSymbol,
    status: &LowerabilityStatus,
) -> Result<(), ErasureError> {
    if status.blocks_lowering() {
        return Err(ErasureError::UnsupportedErasure {
            symbol: symbol.clone(),
            reason: format!("metadata lowerability is blocking: {status:?}"),
        });
    }
    Ok(())
}

fn metadata_for_symbol(
    package: &CheckedCorePackage,
    symbol: &StableSymbol,
) -> RuntimeSymbolMetadata {
    let semantic = &package.artifact.semantic;
    RuntimeSymbolMetadata {
        obligations: semantic
            .obligation_metadata
            .iter()
            .filter_map(|(obligation, meta)| {
                (meta.origin == *symbol).then(|| obligation.to_string())
            })
            .collect(),
        obligation_metadata: semantic
            .obligation_metadata
            .iter()
            .filter_map(|(obligation, meta)| {
                (meta.origin == *symbol)
                    .then(|| (obligation.to_string(), runtime_obligation_metadata(meta)))
            })
            .collect(),
        assumptions: semantic
            .assumption_trust_metadata
            .iter()
            .filter_map(|(assumption, meta)| {
                (meta.target == *symbol).then(|| assumption.to_string())
            })
            .collect(),
        assumption_trust_metadata: semantic
            .assumption_trust_metadata
            .iter()
            .filter_map(|(assumption, meta)| {
                (meta.target == *symbol).then(|| {
                    (
                        assumption.to_string(),
                        runtime_assumption_trust_metadata(meta),
                    )
                })
            })
            .collect(),
        trusted_base_delta: semantic
            .trusted_base_delta
            .keys()
            .filter(|trust| *trust == symbol)
            .map(ToString::to_string)
            .collect(),
        lowerability: semantic
            .lowerability
            .get(symbol)
            .map(runtime_lowerability_status),
        unsupported: semantic.unsupported.get(symbol).cloned(),
        runtime_checks: runtime_checks_for_targets(package, &[symbol.clone()]),
        capabilities: capabilities_for_targets(package, &[symbol.clone()]),
        effects: effects_for_targets(package, &[symbol.clone()]),
    }
}

fn proof_erasure_boundary_facts_from_package(
    package: &CheckedCorePackage,
    expected_targets: BTreeSet<String>,
) -> ProofErasureBoundaryFacts {
    let semantic = &package.artifact.semantic;
    ProofErasureBoundaryFacts {
        record_field_statuses: package_declaration_record_field_statuses(
            package,
            &expected_targets,
        ),
        runtime_declaration_targets: expected_targets,
        checked_core_record_field_statuses: package_record_field_statuses(package),
        lowerability: lowerability_map(&semantic.lowerability),
        unsupported: symbol_bytes_map(&semantic.unsupported),
        obligations: symbol_bytes_map(&semantic.obligations),
        obligation_metadata: obligation_metadata_map(&semantic.obligation_metadata),
        assumptions: symbol_bytes_map(&semantic.assumptions),
        assumption_trust_metadata: assumption_trust_metadata_map(
            &semantic.assumption_trust_metadata,
        ),
        trusted_base_delta: symbol_bytes_map(&semantic.trusted_base_delta),
    }
}

fn package_declaration_record_field_statuses(
    package: &CheckedCorePackage,
    expected_targets: &BTreeSet<String>,
) -> BTreeMap<String, Vec<ProofErasureFieldStatus>> {
    let package_records = package_record_field_statuses(package);
    expected_targets
        .iter()
        .filter_map(|symbol| {
            package_records
                .get(symbol)
                .cloned()
                .map(|fields| (symbol.clone(), fields))
        })
        .collect()
}

fn package_record_field_statuses(
    package: &CheckedCorePackage,
) -> BTreeMap<String, Vec<ProofErasureFieldStatus>> {
    package
        .artifact
        .semantic
        .record_sigma_metadata
        .iter()
        .map(|(symbol, meta)| {
            (
                symbol.to_string(),
                meta.fields
                    .iter()
                    .map(|field| ProofErasureFieldStatus {
                        name: field.name.clone(),
                        status: runtime_field_status(&field.runtime),
                    })
                    .collect(),
            )
        })
        .collect()
}

fn require_erasure_lane_match<T: PartialEq + fmt::Debug>(
    package: &T,
    program: &T,
    lane: &'static str,
) -> Result<(), ErasureError> {
    if package == program {
        Ok(())
    } else {
        Err(proof_erasure_witness_error(
            ProofErasureBoundaryWitnessStage::WitnessMismatch,
            lane,
            format!(
                "CheckedCorePackage lane does not match RuntimeProgram lane: package={package:?}, program={program:?}"
            ),
        )
        .into())
    }
}

fn symbol_bytes_map(map: &BTreeMap<StableSymbol, Vec<u8>>) -> BTreeMap<String, Vec<u8>> {
    map.iter()
        .map(|(symbol, bytes)| (symbol.to_string(), bytes.clone()))
        .collect()
}

fn obligation_metadata_map(
    map: &BTreeMap<StableSymbol, checked_core::ObligationMetadata>,
) -> BTreeMap<String, RuntimeObligationMetadata> {
    map.iter()
        .map(|(symbol, meta)| (symbol.to_string(), runtime_obligation_metadata(meta)))
        .collect()
}

fn assumption_trust_metadata_map(
    map: &BTreeMap<StableSymbol, checked_core::AssumptionTrustMetadata>,
) -> BTreeMap<String, RuntimeAssumptionTrustMetadata> {
    map.iter()
        .map(|(symbol, meta)| (symbol.to_string(), runtime_assumption_trust_metadata(meta)))
        .collect()
}

fn lowerability_map(
    map: &BTreeMap<StableSymbol, LowerabilityStatus>,
) -> BTreeMap<String, RuntimeLowerabilityStatus> {
    map.iter()
        .map(|(symbol, status)| (symbol.to_string(), runtime_lowerability_status(status)))
        .collect()
}

fn checked_core_metadata(
    semantic: &checked_core::CheckedCoreSemanticInputs,
) -> RuntimeCheckedCoreMetadata {
    RuntimeCheckedCoreMetadata {
        primitive_metadata: semantic
            .primitive_metadata
            .iter()
            .map(|(symbol, meta)| (symbol.to_string(), runtime_primitive_metadata(meta)))
            .collect(),
        data_metadata: semantic
            .data_metadata
            .iter()
            .map(|(symbol, meta)| (symbol.to_string(), runtime_data_metadata(meta)))
            .collect(),
        record_sigma_metadata: semantic
            .record_sigma_metadata
            .iter()
            .map(|(symbol, meta)| (symbol.to_string(), runtime_record_sigma_metadata(meta)))
            .collect(),
        class_instance_metadata: semantic
            .class_instance_metadata
            .iter()
            .map(|(symbol, meta)| (symbol.to_string(), runtime_class_instance_metadata(meta)))
            .collect(),
        recursion_metadata: semantic
            .recursion_metadata
            .iter()
            .map(|(symbol, meta)| (symbol.to_string(), runtime_recursion_metadata(meta)))
            .collect(),
        effects_foreign_metadata: semantic
            .effects_foreign_metadata
            .iter()
            .map(|(symbol, meta)| (symbol.to_string(), runtime_effects_foreign_metadata(meta)))
            .collect(),
        metadata: symbol_bytes_map(&semantic.metadata),
        // `D1b-role-b` fills this in `checked_core_metadata_with_roles`, which
        // is the only caller that can report a validation failure. Building it
        // here would have to swallow one.
        runtime_symbols: None,
        // Both typed projections are filled by `checked_core_metadata_with_roles`
        // on the package-backed path; this base builder leaves them absent.
        native_trusted_base: None,
    }
}

/// `RT-DYNAMIC-ARM-SCALAR-MERGE` `D1b-role-b`, item 4 — decode the versioned
/// role record out of the semantic metadata lane and validate every role.
///
/// Returns the audit metadata with `runtime_symbols` populated when the package
/// carries a record. A package that carries none is left `None`: the seed-only
/// lane mints its IR in the legacy namespace and never had one, and *requiring*
/// the field is `D1b-role` item 5, not this slice.
///
/// ⛔ A record that is present but malformed, or whose roles disagree with the
/// package's own `semantic.symbols` / `data_metadata`, is an **error** — never a
/// silent `None`. Absence and corruption are different states and collapsing
/// them would make the item-5 requirement unimplementable on top of this.
fn checked_core_metadata_with_roles(
    semantic: &checked_core::CheckedCoreSemanticInputs,
) -> Result<RuntimeCheckedCoreMetadata, ErasureError> {
    let mut audit = checked_core_metadata(semantic);
    let key = crate::compiler_driver::checked_runtime_symbols_v1_key();
    let Some(bytes) = semantic.metadata.get(&key) else {
        return Ok(audit);
    };
    let record = decode_checked_runtime_symbols_v1(bytes)?;
    validate_runtime_role_symbols(&record, semantic)?;
    audit.runtime_symbols = Some(record);
    audit.native_trusted_base = decode_native_trusted_base_if_present(semantic)?;
    Ok(audit)
}

/// Decode the pre-source trusted-base roster, if the package carries one.
///
/// ⛔ Absence is passed through as `None` **here only**, because this same
/// function serves the seed representation boundary. The refusal for a
/// package-backed compile lives in `native_program_admission`, which requires
/// the roster. Nothing in this function may be read as admitting a program.
///
/// A roster that is *present but malformed* is a hard error, not a `None`:
/// silently degrading a corrupt roster to "absent" would hand the admission the
/// one input it treats as a lawful seed program.
fn decode_native_trusted_base_if_present(
    semantic: &checked_core::CheckedCoreSemanticInputs,
) -> Result<Option<ken_runtime::RuntimeCheckedNativeTrustedBaseV1>, ErasureError> {
    let key = crate::compiler_driver::checked_native_trusted_base_v1_key();
    let Some(bytes) = semantic.metadata.get(&key) else {
        return Ok(None);
    };
    const HEADER: &[u8] = b"CheckedNativeTrustedBaseV1\0";
    if !bytes.starts_with(HEADER) {
        return Err(role_record_error(
            "the trusted-base roster does not carry its version header",
        ));
    }
    let mut offset = HEADER.len();
    let count = read_role_count(bytes, &mut offset)?;
    let mut targets = std::collections::BTreeSet::new();
    for _ in 0..count {
        let target = read_role_symbol(bytes, &mut offset)?;
        if target.trim().is_empty() {
            return Err(role_record_error("the roster carries an empty target"));
        }
        // A duplicate cannot survive a `BTreeSet`, so it would silently shrink
        // the roster rather than being noticed. Catch it on the way in.
        if !targets.insert(target.clone()) {
            return Err(role_record_error(&format!(
                "the roster carries {target} twice; a set cannot represent that, so the encoded \
                 count and the decoded roster disagree"
            )));
        }
    }
    if offset != bytes.len() {
        return Err(role_record_error(
            "the trusted-base roster has trailing bytes after its declared targets",
        ));
    }
    Ok(Some(ken_runtime::RuntimeCheckedNativeTrustedBaseV1 {
        targets,
    }))
}

/// `RT-DYNAMIC-ARM-SCALAR-MERGE` `D1b-role-c1` — decode-side integrity.
///
/// Recompute the package's semantic fingerprint and require it to equal the
/// `core_semantic_hash` the package carries. `D1b-role-a` established that the
/// role record's bytes live in the `semantic.metadata` lane and that the lane is
/// covered by that fingerprint, so **any** substitution inside the record moves
/// the recomputed value — a same-family sibling included, because this compares
/// exact bytes rather than names or shapes.
///
/// ⚠ **State the division, because neither half covers the other.** This catches
/// a **stale** record paired with a newer package, and a **tampered** record. It
/// does **not** catch a record that was consistently mis-produced and hashed
/// consistently with its own package — that is a producer bug, and the roster
/// identity test in `compiler_driver` is what catches it, in CI, where the
/// canonical roles and the exact stable-symbol table are both in scope. That
/// test in turn cannot see a stale or tampered record inside a running process.
fn validate_semantic_integrity(package: &CheckedCorePackage) -> Result<(), ErasureError> {
    let recomputed = checked_core::semantic_fingerprint(&package.artifact.semantic);
    if recomputed != package.core_semantic_hash {
        return Err(ErasureError::InvalidRuntimeRoleAuthority {
            role: "package",
            reason: format!(
                "the package's semantic inputs hash to {recomputed:#x} but it carries {:#x}; \
                 the checked role record is stale or tampered and cannot be trusted as authority",
                package.core_semantic_hash
            ),
        });
    }
    Ok(())
}

/// Read one length-prefixed symbol from `bytes` at `offset`.
fn read_role_symbol(bytes: &[u8], offset: &mut usize) -> Result<String, ErasureError> {
    let header_end = offset
        .checked_add(8)
        .ok_or_else(|| role_record_error("length prefix overflows the record"))?;
    if header_end > bytes.len() {
        return Err(role_record_error(
            "record ends inside a symbol length prefix",
        ));
    }
    let mut length_bytes = [0u8; 8];
    length_bytes.copy_from_slice(&bytes[*offset..header_end]);
    let length = usize::try_from(u64::from_le_bytes(length_bytes))
        .map_err(|_| role_record_error("symbol length does not fit this platform"))?;
    let end = header_end
        .checked_add(length)
        .ok_or_else(|| role_record_error("symbol length overflows the record"))?;
    if end > bytes.len() {
        return Err(role_record_error("record ends inside a symbol"));
    }
    let symbol = std::str::from_utf8(&bytes[header_end..end])
        .map_err(|_| role_record_error("symbol is not valid UTF-8"))?
        .to_string();
    *offset = end;
    Ok(symbol)
}

/// Read a little-endian `u64` count.
fn read_role_count(bytes: &[u8], offset: &mut usize) -> Result<usize, ErasureError> {
    let end = offset
        .checked_add(8)
        .ok_or_else(|| role_record_error("count overflows the record"))?;
    if end > bytes.len() {
        return Err(role_record_error("record ends inside a count"));
    }
    let mut count_bytes = [0u8; 8];
    count_bytes.copy_from_slice(&bytes[*offset..end]);
    *offset = end;
    usize::try_from(u64::from_le_bytes(count_bytes))
        .map_err(|_| role_record_error("count does not fit this platform"))
}

fn role_record_error(reason: &str) -> ErasureError {
    ErasureError::InvalidRuntimeRoleAuthority {
        role: "record",
        reason: reason.to_string(),
    }
}

/// Decode the canonical bytes written by `canonical_checked_runtime_symbols_v1_bytes`.
///
/// Both version headers are checked before anything is read positionally. The
/// format is positional, so an unrecognized header must stop the decode rather
/// than let it bind symbols to the wrong roles from a differently shaped record.
fn decode_checked_runtime_symbols_v1(
    bytes: &[u8],
) -> Result<RuntimeCheckedRoleSymbolsV1, ErasureError> {
    const RECORD_HEADER: &[u8] = b"CheckedRuntimeSymbolsV1\0";
    const SPINE_HEADER: &[u8] = b"HostEffectSpineV1\0";

    let mut offset = 0usize;
    for (header, what) in [(RECORD_HEADER, "record"), (SPINE_HEADER, "host spine")] {
        let end = offset + header.len();
        if bytes.len() < end || &bytes[offset..end] != header {
            return Err(role_record_error(&format!(
                "{what} version header is missing or unrecognized"
            )));
        }
        offset = end;
    }

    let mut ordered = Vec::with_capacity(RuntimeCheckedHostSpineV1::ORDERED_FIELDS.len());
    for _ in 0..RuntimeCheckedHostSpineV1::ORDERED_FIELDS.len() {
        ordered.push(read_role_symbol(bytes, &mut offset)?);
    }

    let resource_kind_symbols = (0..ken_host::RESOURCE_KIND_COUNT_V1)
        .map(|_| read_role_symbol(bytes, &mut offset))
        .collect::<Result<Vec<_>, _>>()?
        .try_into()
        .expect("one decoded symbol per host resource kind");

    let io_error_count = read_role_count(bytes, &mut offset)?;
    let mut io_errors = Vec::with_capacity(io_error_count.min(64));
    for _ in 0..io_error_count {
        io_errors.push(read_role_symbol(bytes, &mut offset)?);
    }

    let operation_count = read_role_count(bytes, &mut offset)?;
    let mut operations = Vec::with_capacity(operation_count.min(64));
    for _ in 0..operation_count {
        let symbol = read_role_symbol(bytes, &mut offset)?;
        let end = offset
            .checked_add(2)
            .ok_or_else(|| role_record_error("operation tag overflows the record"))?;
        if end > bytes.len() {
            return Err(role_record_error("record ends inside an operation tag"));
        }
        let tag = u16::from_le_bytes([bytes[offset], bytes[offset + 1]]);
        offset = end;
        operations.push((symbol, tag));
    }

    let spine = RuntimeCheckedHostSpineV1::from_ordered(ordered, resource_kind_symbols, io_errors, operations)
        .ok_or_else(|| role_record_error("host spine field count does not match this decoder"))?;

    let record = RuntimeCheckedRoleSymbolsV1 {
        spine,
        process_input: read_role_symbol(bytes, &mut offset)?,
        list_nil: read_role_symbol(bytes, &mut offset)?,
        list_cons: read_role_symbol(bytes, &mut offset)?,
        prod: read_role_symbol(bytes, &mut offset)?,
        exit_success: read_role_symbol(bytes, &mut offset)?,
        exit_failure: read_role_symbol(bytes, &mut offset)?,
    };

    // Trailing bytes mean the writer and this decoder disagree about the shape,
    // even though every field read succeeded. Accepting them would let a record
    // with extra roles decode as if it had none of them.
    if offset != bytes.len() {
        return Err(role_record_error(&format!(
            "record has {} trailing byte(s) after the last role",
            bytes.len() - offset
        )));
    }
    Ok(record)
}

/// Validate every decoded role against the package's own checked facts.
///
/// `D1b-role` item 4. Two obligations, applied to every role:
///
/// 1. **existence** — the symbol is in `semantic.symbols`;
/// 2. **unique constructor identity** — a role spelled in the constructor
///    namespace resolves through `data_metadata` to **exactly one** family, and
///    that family records it with its arity and recursive positions.
///
/// ⛔ **This detects stale or mismatched metadata. It does not identify roles.**
/// The role a symbol plays comes from the producer's canonical prelude roster;
/// nothing below infers "this is `Nat`" from a declaration's shape, and the Nat
/// checks are consistency assertions about a pair the record already named.
fn validate_runtime_role_symbols(
    record: &RuntimeCheckedRoleSymbolsV1,
    semantic: &checked_core::CheckedCoreSemanticInputs,
) -> Result<(), ErasureError> {
    let known: BTreeSet<String> = semantic
        .symbols
        .iter()
        .map(|symbol| symbol.to_string())
        .collect();

    for (role, symbol) in record.roles() {
        if !known.contains(symbol.as_str()) {
            return Err(ErasureError::InvalidRuntimeRoleAuthority {
                role,
                reason: format!(
                    "{symbol} is not in the package's semantic symbols, so the record is stale \
                     or was built against a different package"
                ),
            });
        }
        // Only constructor-namespace roles are carried by `data_metadata`;
        // families and operations resolve as declarations and are covered by
        // the existence check above.
        if symbol.starts_with("ctor:") {
            constructor_identity(role, symbol, semantic)?;
        }
    }

    // The Nat pair specifically: same family, `Zero` nullary, `Suc` unary with a
    // recorded recursive position. This is what the native Peano fold depends
    // on, and a record that named two constructors of different families would
    // satisfy every check above.
    let zero = &record.spine.nat_zero;
    let suc = &record.spine.nat_suc;
    let (zero_family, zero_meta) = constructor_identity("nat_zero", zero, semantic)?;
    let (suc_family, suc_meta) = constructor_identity("nat_suc", suc, semantic)?;
    if zero_family != suc_family {
        return Err(ErasureError::InvalidRuntimeRoleAuthority {
            role: "nat_zero/nat_suc",
            reason: format!(
                "{zero} belongs to {zero_family} but {suc} belongs to {suc_family}; the Nat pair \
                 must name two constructors of one family"
            ),
        });
    }
    if zero_meta.argument_count != 0 {
        return Err(ErasureError::InvalidRuntimeRoleAuthority {
            role: "nat_zero",
            reason: format!(
                "{zero} is recorded with {} argument(s); the Nat zero role must be nullary",
                zero_meta.argument_count
            ),
        });
    }
    if suc_meta.argument_count != 1 {
        return Err(ErasureError::InvalidRuntimeRoleAuthority {
            role: "nat_suc",
            reason: format!(
                "{suc} is recorded with {} argument(s); the Nat successor role must be unary",
                suc_meta.argument_count
            ),
        });
    }
    if suc_meta.recursive_positions != vec![0usize] {
        return Err(ErasureError::InvalidRuntimeRoleAuthority {
            role: "nat_suc",
            reason: format!(
                "{suc} records recursive positions {:?}; the Nat successor role must recurse in \
                 its only argument",
                suc_meta.recursive_positions
            ),
        });
    }
    Ok(())
}

/// Resolve a constructor role to its family, requiring the resolution be unique.
///
/// Uniqueness is the load-bearing half: a symbol recorded under two families
/// would make "the family of this role" ambiguous, and every downstream use
/// would silently take whichever the iteration order produced first.
fn constructor_identity<'a>(
    role: &'static str,
    symbol: &str,
    semantic: &'a checked_core::CheckedCoreSemanticInputs,
) -> Result<(&'a StableSymbol, &'a checked_core::ConstructorMetadata), ErasureError> {
    let mut found: Option<(&StableSymbol, &checked_core::ConstructorMetadata)> = None;
    for (family, data) in &semantic.data_metadata {
        for constructor in &data.constructors {
            if constructor.symbol.to_string() == symbol {
                if let Some((first, _)) = found {
                    return Err(ErasureError::InvalidRuntimeRoleAuthority {
                        role,
                        reason: format!(
                            "{symbol} resolves to more than one family ({first} and {family}), so \
                             its constructor identity is ambiguous"
                        ),
                    });
                }
                found = Some((family, constructor));
            }
        }
    }
    found.ok_or_else(|| ErasureError::InvalidRuntimeRoleAuthority {
        role,
        reason: format!(
            "{symbol} is spelled as a constructor but no recorded data family declares it"
        ),
    })
}

fn runtime_obligation_metadata(
    meta: &checked_core::ObligationMetadata,
) -> RuntimeObligationMetadata {
    RuntimeObligationMetadata {
        status: match meta.status {
            checked_core::ObligationStatus::Proved => RuntimeObligationStatus::Proved,
            checked_core::ObligationStatus::Tested => RuntimeObligationStatus::Tested,
            checked_core::ObligationStatus::Delegated => RuntimeObligationStatus::Delegated,
            checked_core::ObligationStatus::Unknown => RuntimeObligationStatus::Unknown,
            checked_core::ObligationStatus::Disproved => RuntimeObligationStatus::Disproved,
        },
        origin: meta.origin.to_string(),
        affects_runtime_meaning: meta.affects_runtime_meaning,
    }
}

fn runtime_assumption_trust_metadata(
    meta: &checked_core::AssumptionTrustMetadata,
) -> RuntimeAssumptionTrustMetadata {
    RuntimeAssumptionTrustMetadata {
        kind: match meta.kind {
            checked_core::AssumptionTrustKind::Postulate => RuntimeAssumptionTrustKind::Postulate,
            checked_core::AssumptionTrustKind::Hole => RuntimeAssumptionTrustKind::Hole,
            checked_core::AssumptionTrustKind::Foreign => RuntimeAssumptionTrustKind::Foreign,
            checked_core::AssumptionTrustKind::Declassify => RuntimeAssumptionTrustKind::Declassify,
            checked_core::AssumptionTrustKind::PrimitiveAssumption => {
                RuntimeAssumptionTrustKind::PrimitiveAssumption
            }
        },
        target: meta.target.to_string(),
        affects_runtime_meaning: meta.affects_runtime_meaning,
    }
}

fn runtime_lowerability_status(status: &LowerabilityStatus) -> RuntimeLowerabilityStatus {
    match status {
        LowerabilityStatus::Supported => RuntimeLowerabilityStatus::Supported,
        LowerabilityStatus::Unsupported { reason } => RuntimeLowerabilityStatus::Unsupported {
            reason: reason.clone(),
        },
        LowerabilityStatus::Deferred {
            later_stage,
            reason,
        } => RuntimeLowerabilityStatus::Deferred {
            later_stage: later_stage.clone(),
            reason: reason.clone(),
        },
        LowerabilityStatus::RequiresFeature { feature, reason } => {
            RuntimeLowerabilityStatus::RequiresFeature {
                feature: feature.clone(),
                reason: reason.clone(),
            }
        }
        LowerabilityStatus::Explicit { state, reason } => RuntimeLowerabilityStatus::Explicit {
            state: state.clone(),
            reason: reason.clone(),
        },
    }
}

fn runtime_primitive_metadata(meta: &PrimitiveMetadata) -> RuntimePrimitiveAuditMetadata {
    RuntimePrimitiveAuditMetadata {
        registry_symbol: meta.registry_symbol.clone(),
        reduction: match meta.reduction {
            checked_core::PrimitiveReductionMetadata::OpaqueType => {
                RuntimePrimitiveReductionMetadata::OpaqueType
            }
            checked_core::PrimitiveReductionMetadata::Literal => {
                RuntimePrimitiveReductionMetadata::Literal
            }
            checked_core::PrimitiveReductionMetadata::Op => RuntimePrimitiveReductionMetadata::Op,
        },
        partiality: match &meta.partiality {
            PartialityMetadata::Total => RuntimePartialityMetadata::Total,
            PartialityMetadata::CheckedPartial { obligation } => {
                RuntimePartialityMetadata::CheckedPartial {
                    obligation: obligation.to_string(),
                }
            }
            PartialityMetadata::TrustedPartial { assumption } => {
                RuntimePartialityMetadata::TrustedPartial {
                    assumption: assumption.to_string(),
                }
            }
        },
        lowerability: runtime_lowerability_status(&meta.lowerability),
    }
}

fn runtime_data_metadata(meta: &DataMetadata) -> RuntimeDataAuditMetadata {
    RuntimeDataAuditMetadata {
        parameter_count: meta.parameter_count,
        index_count: meta.index_count,
        constructors: meta
            .constructors
            .iter()
            .map(|ctor| RuntimeConstructorAuditMetadata {
                symbol: ctor.symbol.to_string(),
                argument_count: ctor.argument_count,
                target_index_count: ctor.target_index_count,
                recursive_positions: ctor.recursive_positions.clone(),
                binder_ih_positions: ctor.binder_ih_positions.clone(),
                lowerability: runtime_lowerability_status(&ctor.lowerability),
            })
            .collect(),
        eliminator: runtime_lowerability_status(&meta.eliminator),
        lowerability: runtime_lowerability_status(&meta.lowerability),
    }
}

fn runtime_record_sigma_metadata(meta: &RecordSigmaMetadata) -> RuntimeRecordSigmaAuditMetadata {
    RuntimeRecordSigmaAuditMetadata {
        kind: match meta.kind {
            checked_core::RecordSigmaKind::Record => RuntimeRecordSigmaKind::Record,
            checked_core::RecordSigmaKind::Sigma => RuntimeRecordSigmaKind::Sigma,
        },
        fields: meta
            .fields
            .iter()
            .map(|field| RuntimeFieldAuditMetadata {
                name: field.name.clone(),
                ty: field.ty.to_string(),
                runtime: runtime_field_status(&field.runtime),
            })
            .collect(),
        lowerability: runtime_lowerability_status(&meta.lowerability),
    }
}

fn runtime_class_instance_metadata(
    meta: &ClassInstanceMetadata,
) -> RuntimeClassInstanceAuditMetadata {
    RuntimeClassInstanceAuditMetadata {
        kind: match meta.kind {
            ClassInstanceKind::Class => RuntimeClassInstanceKind::Class,
            ClassInstanceKind::Instance => RuntimeClassInstanceKind::Instance,
            ClassInstanceKind::Dictionary => RuntimeClassInstanceKind::Dictionary,
        },
        class_symbol: meta.class_symbol.as_ref().map(ToString::to_string),
        dictionary_symbol: meta.dictionary_symbol.as_ref().map(ToString::to_string),
        head_symbol: meta.head_symbol.as_ref().map(ToString::to_string),
        field_order: meta.field_order.clone(),
        runtime_fields: meta.runtime_fields.clone(),
        law_fields: meta.law_fields.clone(),
        lowerability: runtime_lowerability_status(&meta.lowerability),
    }
}

fn runtime_recursion_metadata(meta: &RecursionMetadata) -> RuntimeRecursionAuditMetadata {
    RuntimeRecursionAuditMetadata {
        group_members: meta.group_members.iter().map(ToString::to_string).collect(),
        admission: match meta.admission {
            checked_core::RecursionAdmission::NonRecursive => {
                RuntimeRecursionAdmission::NonRecursive
            }
            checked_core::RecursionAdmission::AcceptedStructural => {
                RuntimeRecursionAdmission::AcceptedStructural
            }
            checked_core::RecursionAdmission::AcceptedSizeChange => {
                RuntimeRecursionAdmission::AcceptedSizeChange
            }
            checked_core::RecursionAdmission::Rejected => RuntimeRecursionAdmission::Rejected,
        },
        scc_index: meta.scc_index,
        lowerability: runtime_lowerability_status(&meta.lowerability),
    }
}

fn runtime_effects_foreign_metadata(
    meta: &EffectsForeignMetadata,
) -> RuntimeEffectsForeignAuditMetadata {
    RuntimeEffectsForeignAuditMetadata {
        declared_effects: meta.declared_effects.clone(),
        capabilities: meta.capabilities.iter().map(ToString::to_string).collect(),
        foreign_symbol: meta.foreign_symbol.clone(),
        boundary: match meta.boundary {
            EffectBoundary::Pure => RuntimeEffectBoundary::Pure,
            EffectBoundary::Effectful => RuntimeEffectBoundary::Effectful,
            EffectBoundary::Foreign => RuntimeEffectBoundary::Foreign,
        },
        runtime_checks: meta
            .runtime_checks
            .iter()
            .map(ToString::to_string)
            .collect(),
        lowerability: runtime_lowerability_status(&meta.lowerability),
    }
}

fn runtime_field_status(status: &checked_core::RuntimeFieldStatus) -> RuntimeFieldStatus {
    match status {
        checked_core::RuntimeFieldStatus::Runtime => RuntimeFieldStatus::Runtime,
        checked_core::RuntimeFieldStatus::ErasedLaw => RuntimeFieldStatus::ErasedLaw,
        checked_core::RuntimeFieldStatus::ErasedProof => RuntimeFieldStatus::ErasedProof,
    }
}

fn runtime_checks_for_targets(
    package: &CheckedCorePackage,
    targets: &[StableSymbol],
) -> BTreeSet<String> {
    package
        .artifact
        .semantic
        .effects_foreign_metadata
        .iter()
        .filter(|(symbol, _)| targets.contains(symbol))
        .flat_map(|(_, meta)| meta.runtime_checks.iter().map(ToString::to_string))
        .collect()
}

fn capabilities_for_targets(
    package: &CheckedCorePackage,
    targets: &[StableSymbol],
) -> BTreeSet<String> {
    package
        .artifact
        .semantic
        .effects_foreign_metadata
        .iter()
        .filter(|(symbol, _)| targets.contains(symbol))
        .flat_map(|(_, meta)| meta.capabilities.iter().map(ToString::to_string))
        .collect()
}

fn effects_for_targets(package: &CheckedCorePackage, targets: &[StableSymbol]) -> BTreeSet<String> {
    package
        .artifact
        .semantic
        .effects_foreign_metadata
        .iter()
        .filter(|(symbol, _)| targets.contains(symbol))
        .flat_map(|(_, meta)| meta.declared_effects.iter().cloned())
        .collect()
}

#[cfg(test)]
thread_local! {
    // AC-5 control: remove only the production static-Effect acquire binding.
    static OMIT_STATIC_ACQUIRE_MARK: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(test)]
#[path = "erasure/borrowed_lane_tests.rs"]
mod borrowed_lane_tests;

#[cfg(test)]
#[path = "erasure/bracket_marker_tests.rs"]
mod bracket_marker_tests;

#[cfg(test)]
#[path = "erasure/selected_host_binder_depth_tests.rs"]
mod selected_host_binder_depth_tests;

#[cfg(test)]
#[path = "erasure/performed_call_scrutinee_tests.rs"]
mod performed_call_scrutinee_tests;

#[cfg(test)]
#[path = "erasure/host_thunk_tests.rs"]
mod host_thunk_tests;

#[cfg(test)]
#[path = "erasure/package_check_tests.rs"]
mod package_check_tests;

#[cfg(test)]
mod performing_argument_flow_tests {
    use super::*;

    fn performing_closure() -> RuntimeExpr {
        RuntimeExpr::LexicalClosure {
            captures: Vec::new(),
            params: vec!["arg0".to_string()],
            body: Box::new(RuntimeExpr::Call {
                callee: Box::new(RuntimeExpr::DeclarationRef {
                    symbol: "decl:test::walk".to_string(),
                }),
                args: vec![RuntimeExpr::Var(0)],
            }),
        }
    }

    fn applied(callee: RuntimeExpr) -> RuntimeExpr {
        RuntimeExpr::Call {
            callee: Box::new(callee),
            args: vec![RuntimeExpr::Var(0)],
        }
    }

    fn record_of(value: RuntimeExpr) -> RuntimeExpr {
        RuntimeExpr::Record {
            fields: vec![("run".to_string(), value)],
        }
    }

    fn projected(value: RuntimeExpr) -> RuntimeExpr {
        RuntimeExpr::Project {
            record: Box::new(record_of(value)),
            field: "run".to_string(),
        }
    }

    fn let_bound(value: RuntimeExpr) -> RuntimeExpr {
        RuntimeExpr::Let {
            value: Box::new(value),
            body: Box::new(RuntimeExpr::Var(0)),
        }
    }

    fn performs(expression: &RuntimeExpr) -> bool {
        runtime_expression_performs(expression, &BTreeSet::from(["decl:test::walk".to_string()]))
    }

    /// Durable invariant. MEASURED: an applied closure whose body calls a
    /// performing member performs when it reaches its application directly,
    /// through a projection, or through a let binding; the same closure that
    /// nothing applies does not. CLAIMED: every operand that can supply a
    /// node's value inherits the pending application. THE GAP: a closure bound
    /// outside the classified expression is not visible here.
    #[test]
    fn an_applied_closure_performs_through_every_value_flow() {
        assert!(performs(&applied(performing_closure())));
        assert!(performs(&applied(projected(performing_closure()))));
        assert!(performs(&applied(let_bound(performing_closure()))));
        assert!(!performs(&performing_closure()));
        assert!(!performs(&projected(performing_closure())));
        assert!(!performs(&record_of(performing_closure())));
        assert!(!performs(&let_bound(performing_closure())));
    }
}

#[cfg(test)]
mod px7l_tests {
    use super::*;

    fn test_answer_interface() -> ken_runtime::CheckedAnswerInterfaceV1 {
        ken_runtime::CheckedAnswerInterfaceV1::new(
            ken_runtime::CHECKED_ANSWER_INTERFACE_V1_HEADER.to_vec(),
        )
        .expect("the fixed checked-answer header is canonical")
    }

    fn test_answer_symbols() -> CheckedJoinAnswerSymbols {
        CheckedJoinAnswerSymbols {
            int: StableSymbol::declaration("px8ta-total-census", &[], "Int"),
            bool_: StableSymbol::declaration("px8ta-total-census", &[], "Bool"),
            structural_nat: StableSymbol::declaration("px8ta-total-census", &[], "Nat"),
            exit_code: StableSymbol::declaration("px8ta-total-census", &[], "ExitCode"),
        }
    }

    /// Durable invariant: erasure preserves arbitrary-precision checked `Int`
    /// literals in the runtime's exact signed-magnitude carrier.
    #[test]
    fn arbitrary_precision_integer_literal_erases_losslessly() {
        let owner = StableSymbol::declaration("native-handle-carrier", &[], "main");
        let value = BigInt::from(u64::MAX);
        let mut stack = vec![owner.clone()];

        let lowered = lower_body_term(
            &CheckedCoreBodyTerm::IntegerLiteral { value },
            &BTreeMap::new(),
            &checked_core::CheckedCoreSemanticInputs::default(),
            &mut stack,
            &owner,
            0,
        )
        .expect("the exact runtime Int carrier accepts values outside i64");

        let RuntimeExpr::Value(RuntimeValue::Int(lowered)) = lowered else {
            panic!("integer literal erasure must produce one runtime Int value");
        };
        assert_eq!(
            lowered,
            RuntimeIntV1::Big {
                sign: ken_runtime::Sign::NonNegative,
                limbs: vec![u64::MAX],
            }
        );
    }

    #[test]
    fn finish_rejects_an_unconsumed_computational_ih_slot_seed() {
        let owner = StableSymbol::declaration("px8ta-total-census", &[], "main");
        let constructor = StableSymbol::constructor(
            &StableSymbol::declaration("px8ta-total-census", &[], "Tree"),
            "Step",
        );
        let seed = CheckedComputationalIHSlotSeed {
            slot_template_id: 7,
            owner: owner.clone(),
            match_ordinal: 0,
            checked_node_id: 0,
            branch_ordinal: 0,
            constructor,
            recursive_position: 0,
            method_binder_ordinal: 0,
            child: 0,
            target: ken_runtime::CheckedComputationalIHSlotTarget::SameFrame,
            local_telescope: Vec::new(),
            ih_interface: test_answer_interface(),
        };
        let collector = NativeLoweringPlanCollector::new(
            Some(test_answer_symbols()),
            Vec::new(),
            vec![seed],
            Vec::new(),
        );
        assert_eq!(
            lane(
                collector
                    .validate_total_computational_ih_seed_consumption()
                    .unwrap_err()
            ),
            "checked_computational_ih_slot_unconsumed"
        );
    }

    #[test]
    fn finish_rejects_an_unconsumed_computational_ih_call_seed() {
        let owner = StableSymbol::declaration("px8ta-total-census", &[], "main");
        let seed = CheckedComputationalIHCallSeed {
            call_template_id: 11,
            owner,
            slot_template_id: 7,
            checked_node_id: 0,
            arity: 0,
            local_telescope: Vec::new(),
            result_interface: test_answer_interface(),
        };
        let collector = NativeLoweringPlanCollector::new(
            Some(test_answer_symbols()),
            Vec::new(),
            Vec::new(),
            vec![seed],
        );
        assert_eq!(
            lane(
                collector
                    .validate_total_computational_ih_seed_consumption()
                    .unwrap_err()
            ),
            "checked_computational_ih_call_unconsumed"
        );
    }

    // -- `D7` checkpoint `1b`: one complete application, one arity ----------
    //
    // The defect these pin is a template describing an application ONE OPERAND
    // SHORTER than the one the emitter produces, because the Host-`Vis` route
    // appends the host result and the template counted only what the source
    // wrote.
    //
    // ⭐⭐ **Every row below drives a REAL erasure route.** The predecessor
    // controls hand-built the slot, the seed, the frame and the injected count,
    // never traversed the Host-`Vis` producer, and compared the resulting number
    // against a separately computed `source + 1` -- arithmetic against itself.
    // Here the fixture supplies only the checked inputs a route consumes; the
    // route decides its own injected count, emits its own application, and both
    // sides of the relation are then READ OFF that one traversal.
    //
    // ⭐ And the two mutation rows do not assert a number at all: they feed the
    // real route's disagreeing template and marker into the EXISTING Runtime
    // marker gate, which is the independent oracle -- a different crate, reading
    // the plan rather than the emitter's arithmetic, refusing before a function
    // is defined. Delete that gate and those rows go red.

    /// Install the checked SLOT side of one IH occurrence, so the fixtures below
    /// vary exactly one thing: the route that consumes the CALL.
    ///
    /// ⛔ The slot and its enclosing frame are installed directly. They are not
    /// what is under test, and driving a whole match view through the slot
    /// consumer would add moving parts to a one-variable measurement.
    fn ih_call_plans(owner: &StableSymbol, source_arguments: usize) -> NativeLoweringPlanCollector {
        ih_call_plans_with(owner, vec![(11, 0, source_arguments)])
    }

    /// [`ih_call_plans`] with one slot-`7` call seed per
    /// `(call_template_id, checked_node_id, arity)`.
    fn ih_call_plans_with(
        owner: &StableSymbol,
        calls: Vec<(u64, u32, usize)>,
    ) -> NativeLoweringPlanCollector {
        let constructor = StableSymbol::constructor(
            &StableSymbol::declaration("d7-1b-arity", &[], "Tree"),
            "Step",
        );
        let slot = CheckedComputationalIHSlotSeed {
            slot_template_id: 7,
            owner: owner.clone(),
            match_ordinal: 0,
            checked_node_id: 0,
            branch_ordinal: 0,
            constructor,
            recursive_position: 0,
            method_binder_ordinal: 0,
            child: 0,
            target: ken_runtime::CheckedComputationalIHSlotTarget::SameFrame,
            local_telescope: Vec::new(),
            ih_interface: test_answer_interface(),
        };
        let calls = calls
            .into_iter()
            .map(|(call_template_id, checked_node_id, arity)| CheckedComputationalIHCallSeed {
                call_template_id,
                owner: owner.clone(),
                slot_template_id: 7,
                checked_node_id,
                // The SOURCE application's argument count, which is what binds
                // this occurrence to its seed and which `1b` deliberately leaves
                // alone.
                arity,
                local_telescope: Vec::new(),
                result_interface: test_answer_interface(),
            })
            .collect();
        let mut collector = NativeLoweringPlanCollector::new(
            Some(test_answer_symbols()),
            Vec::new(),
            vec![slot.clone()],
            calls,
        );
        collector
            .oriented
            .frames
            .push(ken_runtime::OrientedSubcontinuationFramePlanV1 {
                frame_id: 0,
                segment_site_id: 0,
                declaration: owner.to_string(),
                checked_occurrence_path: vec![0],
                semantic_position: 0,
                host_match_ordinal: None,
                input_interface: test_answer_interface(),
                output_interface: test_answer_interface(),
                runtime_frame_fingerprint: 0,
                occurrence_binding_fingerprint: 0,
                control_witness: ken_runtime::OrientedControlWitnessV1::DistinguishedRoot,
            });
        collector
            .pending_computational_ih_slots
            .push((slot, vec![0], 0));
        collector.consumed_computational_ih_slots.insert(7);
        collector
    }

    /// The checked IH application the routes consume: the slot-`7` binder at
    /// de Bruijn `0`, applied to `source_arguments` ordinary operands.
    fn ih_application(source_arguments: usize) -> CheckedCoreBodyTerm {
        (0..source_arguments).fold(
            // The IH head carries the checked node id its call seed names.
            CheckedCoreBodyTerm::Variable { de_bruijn_index: 0, checked_node_id: Some(0) },
            |function, _| CheckedCoreBodyTerm::Application {
                function: Box::new(function),
                argument: Box::new(CheckedCoreBodyTerm::Variable { de_bruijn_index: 1, checked_node_id: None }),
            },
        )
    }

    /// The binder run the routes see: one live computational IH at slot `7`,
    /// then two ordinary binders.
    fn ih_remap() -> BranchBinderRemap {
        BranchBinderRemap::default().enter_match(2, 1, true, vec![7])
    }

    /// How many operands the marker's application ACTUALLY carries.
    ///
    /// A nullary ordinary IH emits a zero-argument `Call`, so "no source
    /// operands" is `0` operands and not a fixture error.
    fn emitted_operand_count(marker: &RuntimeExpr) -> usize {
        let RuntimeExpr::CheckedComputationalIHInvocation { body, .. } = marker else {
            panic!("the route must emit a checked computational IH marker, got {marker:?}")
        };
        match body.as_ref() {
            RuntimeExpr::Call { args, .. } => args.len(),
            _ => 0,
        }
    }

    /// A static `FSOp.ReadFile` operation reading the two ORDINARY binders.
    ///
    /// ⛔ Deliberately not the IH binder at `0`: the operation is scenery here,
    /// and reusing the induction hypothesis as a capability would make the
    /// fixture say something it does not mean.
    fn host_vis_operation(spine: &CheckedHostSpineV1) -> CheckedCoreBodyTerm {
        let leaf = apply_constructor(
            constructor_view(&spine.fs_family, "ReadFile", 1, 2),
            vec![
                erased(),
                CheckedCoreBodyTerm::Variable { de_bruijn_index: 1, checked_node_id: None },
                CheckedCoreBodyTerm::Variable { de_bruijn_index: 2, checked_node_id: None },
            ],
        );
        apply_constructor(
            checked_core::CheckedCoreConstructorView {
                symbol: spine.in_l.clone(),
                ..constructor_view(&family("Coproduct"), "InL", 2, 1)
            },
            vec![erased(), erased(), leaf],
        )
    }

    /// Drive the REAL Host-`Vis` continuation route on `Vis op k`, where `k` is
    /// the checked IH application. Returns the marker the route emitted and the
    /// plan the same traversal produced.
    fn host_vis_route(
        source_arguments: usize,
    ) -> (RuntimeExpr, ken_runtime::OrientedSubcontinuationPlanV1) {
        let owner = StableSymbol::declaration("d7-1b-arity", &[], "main");
        let spine = spine();
        let mut plans = ih_call_plans(&owner, source_arguments);
        // A checked Vis carries its operation family E as canonical bytes;
        // the host decode entry reads E's rigid head (here the HostIO
        // coproduct, so the three-layer entry).
        let term = apply_constructor(
            checked_core::CheckedCoreConstructorView {
                symbol: spine.vis.clone(),
                ..constructor_view(&family("ITree"), "Vis", 2, 2)
            },
            vec![
                CheckedCoreBodyTerm::ErasedConstructorArgument {
                    term: hostio_operation_family_bytes(),
                },
                erased(),
                host_vis_operation(&spine),
                ih_application(source_arguments),
            ],
        );
        let remap = ih_remap();
        let mut stack = vec![owner.clone()];
        let lowered = lower_checked_host_computation(
            &term,
            &BTreeMap::new(),
            &checked_core::CheckedCoreSemanticInputs::default(),
            &mut stack,
            &owner,
            3,
            &spine,
            Some(&remap),
            &[0],
            Some(&mut plans),
            Some(0),
        )
        .expect("the Vis continuation lowers through the real Host-Vis producer");
        // `Vis` becomes the host effect bound around its continuation; the
        // continuation is the marker this checkpoint is about.
        let RuntimeExpr::Let { body, .. } = lowered else {
            panic!("a static Host-Vis lowers to its effect bound around the continuation")
        };
        let (_, plan) = plans.finish().expect("the oriented plan seals");
        (*body, plan)
    }

    /// Drive the REAL ordinary application route on the same checked IH.
    fn ordinary_route(
        source_arguments: usize,
    ) -> (RuntimeExpr, ken_runtime::OrientedSubcontinuationPlanV1) {
        let owner = StableSymbol::declaration("d7-1b-arity", &[], "main");
        let mut plans = ih_call_plans(&owner, source_arguments);
        let remap = ih_remap();
        let mut stack = vec![owner.clone()];
        let lowered = lower_body_term_with_plans(
            &ih_application(source_arguments),
            &BTreeMap::new(),
            &checked_core::CheckedCoreSemanticInputs::default(),
            &mut stack,
            &owner,
            3,
            Some(&remap),
            &[0],
            &mut plans,
            Some(0),
        )
        .expect("the ordinary application lowers through the real marker consumer");
        let (_, plan) = plans.finish().expect("the oriented plan seals");
        (lowered, plan)
    }

    // -- APP-ORDER AC-2: an IH call binds the template stamped at its node ---
    //
    // A same-slot IH twin cannot be written in Ken source: structural
    // recursion elaborates to recursive declaration calls, and the built-in
    // host-bind eliminator has one IH occurrence per slot. So these rows
    // build the checked body directly, with the decoder's node ids on the IH
    // heads.

    /// `g (ih a) (ih b)` under [`ih_remap`]: `g` is the ordinary binder at
    /// de Bruijn `1`, so the generic application arm lowers it, operands
    /// right to left. `ih a` sits at checked node `5` and `ih b` at `9`.
    fn ih_twin() -> CheckedCoreBodyTerm {
        let var = |de_bruijn_index, checked_node_id| CheckedCoreBodyTerm::Variable {
            de_bruijn_index,
            checked_node_id,
        };
        let apply = |function, argument| CheckedCoreBodyTerm::Application {
            function: Box::new(function),
            argument: Box::new(argument),
        };
        apply(
            apply(var(1, Some(1)), apply(var(0, Some(5)), var(2, Some(6)))),
            apply(var(0, Some(9)), var(1, Some(10))),
        )
    }

    fn lower_ih_twin(
        plans: &mut NativeLoweringPlanCollector,
    ) -> Result<RuntimeExpr, ErasureError> {
        let owner = StableSymbol::declaration("d7-1b-arity", &[], "main");
        let mut stack = vec![owner.clone()];
        lower_body_term_with_plans(
            &ih_twin(),
            &BTreeMap::new(),
            &checked_core::CheckedCoreSemanticInputs::default(),
            &mut stack,
            &owner,
            3,
            Some(&ih_remap()),
            &[0],
            plans,
            Some(0),
        )
    }

    /// Each IH marker in `expr`, in Runtime operand order (function before
    /// operands), as `(call_template_id, the runtime index of its argument)`.
    fn ih_markers(expr: &RuntimeExpr, out: &mut Vec<(u64, u32)>) {
        match expr {
            RuntimeExpr::CheckedComputationalIHInvocation {
                call_template_id,
                body,
                ..
            } => {
                let RuntimeExpr::Call { args, .. } = body.as_ref() else {
                    panic!("an IH marker wraps its call, got {body:?}")
                };
                let [RuntimeExpr::Var(argument)] = args.as_slice() else {
                    panic!("each twin IH call has one variable operand, got {args:?}")
                };
                out.push((*call_template_id, *argument));
            }
            RuntimeExpr::Call { callee, args } => {
                ih_markers(callee, out);
                for arg in args {
                    ih_markers(arg, out);
                }
            }
            // The ordinary function `g`.
            RuntimeExpr::Var(_) => {}
            other => panic!("unexpected generic application shape {other:?}"),
        }
    }

    // Durable invariant. MEASURED: both IH calls share slot `7` and arity
    // `1`, so a swap passes the slot and arity checks; the generic arm
    // consumes `ih b` first, yet `ih a` (node `5`, first Runtime operand)
    // carries template `11` and `ih b` (node `9`, second) carries `12`.
    // CLAIMED: an IH call binds by its head's checked node on every route.
    // THE GAP: the checked body is hand-built, so the decoder's stamping of
    // those ids is pinned by the native rows, not here.
    #[test]
    fn ih_twin_binds_each_occurrence_to_its_node_template() {
        let mut plans = ih_call_plans_with(
            &StableSymbol::declaration("d7-1b-arity", &[], "main"),
            vec![(11, 5, 1), (12, 9, 1)],
        );
        let lowered = lower_ih_twin(&mut plans).expect("the IH twin binds both calls");
        let mut markers = Vec::new();
        ih_markers(&lowered, &mut markers);
        // Runtime operand order is source order: `ih a` first, `ih b` second.
        let ids = markers.iter().map(|(id, _)| *id).collect::<Vec<_>>();
        assert_eq!(ids, vec![11, 12], "{lowered:?}");
        assert_ne!(markers[0].1, markers[1].1, "the two calls are distinct occurrences");
        plans
            .validate_total_computational_ih_seed_consumption()
            .expect("each node's seed is consumed exactly once");
    }

    // Durable invariant. MEASURED: with node `9`'s seed absent, the twin
    // refuses `checked_computational_ih_call_missing` naming node `9`, rather
    // than binding `ih b` to node `5`'s seed. CLAIMED: an IH consume arm has
    // no fallback to another occurrence. THE GAP: only the ordinary
    // application route is driven here.
    #[test]
    fn ih_twin_missing_node_seed_refuses() {
        let mut plans = ih_call_plans_with(
            &StableSymbol::declaration("d7-1b-arity", &[], "main"),
            vec![(11, 5, 1)],
        );
        match lower_ih_twin(&mut plans) {
            Err(ErasureError::ExpressionLowering { lane, reason, .. }) => {
                assert_eq!(lane, "checked_computational_ih_call_missing");
                assert!(reason.contains("Some(9)"), "{reason}");
            }
            other => panic!("expected the missing IH template refusal, got {other:?}"),
        }
    }

    /// The one template a route produced.
    fn only_template_arity(plan: &ken_runtime::OrientedSubcontinuationPlanV1) -> u64 {
        assert_eq!(plan.computational_ih_calls.len(), 1);
        plan.computational_ih_calls[0].arity
    }

    /// **Feed a route's own marker and its own plan into the EXISTING Runtime
    /// marker gate**, and report the refusal that gate produced.
    ///
    /// ⭐⭐ This is the independent oracle. The elaborator does not get to say
    /// whether its template and its emission agree: `ken-runtime` decodes the
    /// arity out of the encoded plan, counts the operands in the emitted `Call`,
    /// and refuses at marker ENTRY -- before any function is defined or any
    /// instruction emitted for it.
    ///
    /// ⛔ **Everything below the marker is transport scaffolding, and none of it
    /// is what the rows measure.** `ken-runtime` refuses to lower a checked
    /// marker that is not seated in the declaration shape its transport
    /// preflight recognises -- a frame marker over a computational match, the
    /// slot marker in the selected case, the call marker inside that -- so the
    /// fixture supplies exactly that seat. The MARKER and the PLAN's call
    /// template are the real route's output and are inserted unchanged.
    /// A real driver-compiled carrier, for its checked-core provenance only.
    ///
    /// ⛔ Its `erased_core` is what the marker-gate fixture borrows: role
    /// record, pre-source roster, trust tuples. Nothing executable comes from
    /// it. See the call site.
    fn marker_gate_carrier() -> RuntimeProgram {
        const PKG: &str = "d7_1b_marker_gate_carrier";
        let out = crate::compiler_driver::compile_ken_package_sources(
            &crate::compiler_driver::CompilerManifest::new(PKG, Vec::new()),
            vec![crate::compiler_driver::CompilerSource::new(
                "src/main.ken",
                "const addTwoThree : Nat = Suc (Suc (Suc Zero))",
            )],
            crate::compiler_driver::TargetSelector::StableSymbol {
                package_identity: StableSymbol::new(
                    checked_core::SymbolNamespace::Module,
                    vec![PKG.to_string()],
                ),
                symbol: StableSymbol::declaration(PKG, &[], "addTwoThree"),
                kind: crate::compiler_driver::CompilerTargetKind::Executable,
            },
        )
        .expect("the marker-gate carrier source emits a checked-core package");
        let closure = out.closures.first().expect("selected target closure");
        erase_checked_core_package_for_target(&out.package, closure.reachable_declarations.iter())
            .expect("the marker-gate carrier package erases")
    }

    fn runtime_marker_gate_refusal(
        marker: RuntimeExpr,
        mut plan: ken_runtime::OrientedSubcontinuationPlanV1,
    ) -> Option<(&'static str, String)> {
        let owner = StableSymbol::declaration("d7-1b-arity", &[], "main");
        let symbol = owner.to_string();
        let constructor = StableSymbol::constructor(
            &StableSymbol::declaration("d7-1b-arity", &[], "Tree"),
            "Step",
        )
        .to_string();
        let cases = vec![RuntimeComputationalMatchCase {
            constructor: constructor.clone(),
            argument_binders: 1,
            recursive_positions: vec![0],
            lifted_host_positions: Vec::new(),
            body: RuntimeExpr::CheckedComputationalIHSlots {
                slot_template_ids: vec![7],
                checked_occurrence_paths: vec![vec![0]],
                body: Box::new(marker),
            },
        }];
        let default = RuntimeTrap {
            code: RuntimeTrapCode::PatternMatchFailure,
            message: "d7-1b marker-gate fixture".to_string(),
        };
        // The frame marker's fingerprint is a fact about the match it wraps, so
        // it can only be settled once the match exists. The plan row it lands on
        // is the frame this fixture installed itself.
        let frame_fingerprint =
            ken_runtime::compiler_private_computational_match_frame_fingerprint(&cases, &default);
        let body = RuntimeExpr::Closure {
            captures: Vec::new(),
            params: vec!["scrutinee".to_string()],
            body: Box::new(RuntimeExpr::CheckedSubcontinuationFrame {
                frame_id: 0,
                body: Box::new(RuntimeExpr::ComputationalMatch {
                    scrutinee: Box::new(RuntimeExpr::Construct {
                        constructor,
                        args: vec![RuntimeExpr::Value(RuntimeValue::Int(0.into()))],
                    }),
                    cases,
                    default,
                }),
            }),
        };
        let declaration = RuntimeDeclaration {
            symbol: symbol.clone(),
            kind: RuntimeDeclarationKind::Transparent { body },
            metadata: RuntimeSymbolMetadata {
                lowerability: Some(RuntimeLowerabilityStatus::Supported),
                ..RuntimeSymbolMetadata::empty()
            },
        };
        let frame = plan
            .frames
            .iter_mut()
            .find(|frame| frame.frame_id == 0)
            .expect("the fixture installed exactly one frame");
        frame.runtime_frame_fingerprint = frame_fingerprint;
        frame.occurrence_binding_fingerprint =
            ken_runtime::compiler_private_oriented_occurrence_binding_fingerprint(frame);
        // `RT-DYNAMIC-ARM-SCALAR-MERGE` `D1b-role-c1`: the CARRIER is a real
        // driver-compiled package, not a hand-built shell.
        //
        // ⛔ Only `erased_core` is taken from it -- its checked role record,
        // pre-source trusted-base roster and trust tuples, which package-backed
        // compilation now fails closed without. The declaration, example, marker
        // and plan below are still this fixture's own, so the row keeps
        // measuring the marker gate rather than the carrier. Without this the
        // program is refused at `checked-role-authority` before the gate is
        // reached, and the row would assert a refusal it did not cause.
        let carrier = marker_gate_carrier();
        let mut program = RuntimeProgram {
            package_identity: carrier.package_identity.clone(),
            core_semantic_hash: carrier.core_semantic_hash,
            artifact_hash: carrier.artifact_hash,
            erased_core: ErasedExecutableCore {
                // The fixture's own declaration must be a package symbol, or the
                // marker's declaration reference does not resolve.
                symbols: carrier
                    .erased_core
                    .symbols
                    .iter()
                    .cloned()
                    .chain(std::iter::once(declaration.symbol.clone()))
                    .collect(),
                metadata: carrier.erased_core.metadata.clone(),
            },
            declarations: vec![declaration],
            examples: Vec::new(),
        };
        // ⭐ The marker LOCATIONS are bound by the same production function the
        // driver uses, not transcribed by hand: a fixture that authored them
        // would be free to author them consistently with a template it also
        // authored, and the preflight would then be measuring nothing.
        bind_oriented_runtime_marker_locations(&owner, &program, &mut plan)
            .expect("the fixture's declaration seats every marker the plan names");
        program
            .erased_core
            .metadata
            .checked_core
            .metadata
            .insert("oriented-plan".to_string(), plan.canonical_bytes());
        let observation = RuntimeObservation::Returned(RuntimeGroundValue::Bool(true));
        let example = RuntimeExample {
            name: "d7-1b-marker-gate".to_string(),
            checked_core_shape: "CheckedComputationalIHInvocation".to_string(),
            ir: RuntimeExpr::Call {
                callee: Box::new(RuntimeExpr::DeclarationRef { symbol }),
                args: vec![RuntimeExpr::Value(RuntimeValue::Int(0.into()))],
            },
            observation: observation.clone(),
        };
        program.examples.push(example.clone());
        // ⛔ **The OBJECT-emitting entry, deliberately.** It is the entry that
        // carries the checked plan into lowering at all -- the differential
        // entry drops it, and a marker with no plan is refused by a different
        // clause that would make every row below vacuous. It is also what makes
        // "before definition or emission" observable: an `Err` here is an object
        // that was never produced.
        let artifact = RuntimeArtifactIdentity {
            package_identity: program.package_identity.clone(),
            core_semantic_hash: program.core_semantic_hash,
            artifact_hash: program.artifact_hash,
        };
        let target = RuntimeIrTargetIdentity::from_example(&example);
        let unavailable_fact = |reason: &str| RuntimeIrEvidenceFact::Unavailable {
            reason: reason.to_string(),
        };
        let run_report = RuntimeIrRunReport {
            evaluator: RuntimeIrEvaluator::DirectRuntimeIrEvaluatorV1,
            target: target.clone(),
            artifact: artifact.clone(),
            observation: RuntimeIrObservation {
                artifact,
                target: target.clone(),
                observation,
                evidence_source: "D7 1b marker-gate control".to_string(),
            },
            evidence: RuntimeIrRunEvidence {
                package_identity: program.package_identity.clone(),
                core_semantic_hash: program.core_semantic_hash,
                runtime_artifact_hash: program.artifact_hash,
                target_example: target.example.clone(),
                checked_core_shape: target.checked_core_shape.clone(),
                evidence_sources: BTreeMap::new(),
                unavailable: BTreeSet::new(),
            },
            trust: RuntimeIrTrustReport {
                tier: RuntimeIrTrustTier::RuntimeIrObservation,
                evaluator: unavailable_fact("D7 1b marker-gate control does not run the example"),
                interpreter_oracle: unavailable_fact("no interpreter oracle in this control"),
                native_backend: unavailable_fact("the control measures lowering admission only"),
                object_artifact: unavailable_fact("the control measures lowering admission only"),
                linker: unavailable_fact("no linker in this control"),
                source_level_proof: unavailable_fact("not a source-level semantics proof"),
            },
        };
        match emit_runtime_ir_object_with_cranelift(
            &program,
            &run_report,
            &NativeSeedEnvironment::empty(
                ken_runtime::boundary_resource_profile::starter_smoke_profile(),
            ),
            "ken_d7_1b_marker_gate",
        ) {
            Ok(_) => None,
            Err(CraneliftBackendError::Unsupported(UnsupportedLowering {
                construct,
                reason,
                ..
            })) => Some((construct, reason)),
            Err(other) => Some(("BackendFailure", format!("{other:?}"))),
        }
    }

    /// The exact substring of the Runtime marker gate's arity refusal.
    const MARKER_ARITY_REFUSAL: &str = "checked template names arity";

    /// The construct every plan-, transport- and marker-level refusal in
    /// `ken-runtime` is raised under.
    ///
    /// ⭐⭐ **This is the complete positive control, and it is why the unmutated
    /// row is evidence rather than a coincidence.** A fixture that never reached
    /// the arity comparison would also fail to produce the arity refusal -- so
    /// "no arity refusal" alone proves nothing. Refusing under a DIFFERENT
    /// construct proves more: the transport preflight accepted the marker
    /// ledger, the marker resolved its template, it wrapped a complete
    /// application, and the arity comparison ran and passed. Every one of those
    /// failures would have named this construct.
    ///
    /// Measured: the unmutated fixture refuses at `Call` / `callee is not a
    /// closure` -- a refusal from lowering the marker's BODY, downstream of the
    /// gate. The exact downstream text is not asserted; it belongs to the
    /// fixture's scaffolding rather than to this property, and pinning it would
    /// red this row on unrelated lowering work.
    const CHECKED_PLAN_CONSTRUCT: &str = "OrientedSubcontinuationPlanV1";

    /// A real nullary Host-`Vis` continuation is ONE operand at both
    /// coordinates: the route injects the host result, the emitted application
    /// carries it, and the template names it.
    ///
    /// ⭐ The assertion is the RELATION -- template arity against the operand
    /// count this same traversal emitted. The literal `1` is asserted separately
    /// so the row also pins which shape was exercised.
    #[test]
    fn a_real_nullary_host_vis_continuation_is_one_operand_throughout() {
        let (marker, plan) = host_vis_route(0);
        assert_eq!(
            emitted_operand_count(&marker),
            1,
            "the source wrote nothing, so the emitted application is the injected host result alone"
        );
        assert_eq!(
            only_template_arity(&plan),
            emitted_operand_count(&marker) as u64,
            "the template names the application the route actually emitted"
        );
    }

    /// A real n-argument Host-`Vis` continuation is `n + 1` at both coordinates.
    ///
    /// ⭐ Two values of n, because one row cannot distinguish "adds the injected
    /// operand" from "returns a constant".
    #[test]
    fn a_real_n_argument_host_vis_continuation_is_n_plus_one_throughout() {
        for source_arguments in [1usize, 3] {
            let (marker, plan) = host_vis_route(source_arguments);
            assert_eq!(
                emitted_operand_count(&marker),
                source_arguments + 1,
                "the Host-Vis route emits the checked arguments plus the injected host result"
            );
            assert_eq!(
                only_template_arity(&plan),
                emitted_operand_count(&marker) as u64,
                "the template names the application the route actually emitted"
            );
        }
    }

    /// A real ordinary non-Host application injects nothing and stays at `n`.
    ///
    /// ⭐⭐ **This is the scoping half, and without it every row above is
    /// equally consistent with a global `+1`** that would shift every
    /// application in the program -- which is exactly the defect the first
    /// attempt at this checkpoint shipped, and exactly what took the five `fs_*`
    /// parity rows off their framed base refusal.
    #[test]
    fn a_real_ordinary_application_injects_nothing_and_keeps_its_own_arity() {
        for source_arguments in [0usize, 1, 2] {
            let (marker, plan) = ordinary_route(source_arguments);
            assert_eq!(
                emitted_operand_count(&marker),
                source_arguments,
                "an ordinary application emits exactly what the source wrote"
            );
            assert_eq!(
                only_template_arity(&plan),
                source_arguments as u64,
                "and its template names exactly that, with no injected operand"
            );
        }
    }

    /// **The unmutated Host-`Vis` route gets PAST the Runtime marker gate's
    /// arity comparison.**
    ///
    /// ⭐⭐ This is the positive control for the two mutation rows, and it is
    /// what makes their refusals evidence rather than coincidence. A fixture
    /// that never reached the comparison would also produce "no arity refusal"
    /// here -- so the row additionally asserts that none of the gate's EARLIER
    /// clauses fired, which is only possible if the marker, its `Call` and its
    /// template were all present and well-formed at the comparison.
    #[test]
    fn the_unmutated_host_vis_marker_passes_the_runtime_marker_gate() {
        for source_arguments in [0usize, 2] {
            let (marker, plan) = host_vis_route(source_arguments);
            let Some((construct, reason)) = runtime_marker_gate_refusal(marker, plan) else {
                continue;
            };
            assert!(
                !reason.contains(MARKER_ARITY_REFUSAL),
                "the correct template agrees with the emitted call, got {reason:?}"
            );
            assert_ne!(
                construct, CHECKED_PLAN_CONSTRUCT,
                "the fixture must get past the checked-plan gates entirely, not stop inside \
                 them: {reason:?}"
            );
        }
    }

    /// **Omitting the injected result at the Host-`Vis` route is refused by the
    /// Runtime marker gate, before definition or emission.**
    ///
    /// The mutation changes only the count the TEMPLATE is built from; the route
    /// still appends exactly one `Var(0)`. So the emitted application carries one
    /// operand more than the template names, and the gate says so.
    #[test]
    fn omitting_the_injected_result_is_refused_by_the_runtime_marker_gate() {
        for source_arguments in [0usize, 2] {
            let (marker, plan) = with_host_vis_injection_mutation(
                HostVisInjectionMutation::OmitInjectedResult,
                || host_vis_route(source_arguments),
            );
            assert_eq!(
                emitted_operand_count(&marker),
                source_arguments + 1,
                "the mutation must leave the EMISSION alone; only the template moves"
            );
            assert_eq!(
                only_template_arity(&plan),
                source_arguments as u64,
                "omitting the injected result names one operand too few"
            );
            let (construct, reason) = runtime_marker_gate_refusal(marker, plan)
                .expect("a template that disagrees with its emission is refused");
            assert_eq!(construct, CHECKED_PLAN_CONSTRUCT, "{reason:?}");
            assert!(
                reason.contains(MARKER_ARITY_REFUSAL),
                "the Runtime marker gate must be the one that refuses, got {reason:?}"
            );
        }
    }

    /// **Double-counting the injected result is refused the same way.**
    ///
    /// ⭐⭐ **Both directions, because a correction that can only be wrong one
    /// way is half-measured.** The route emits `source + 1`, so exactly one
    /// injected count agrees; one too few and one too many are each caught by
    /// the same gate.
    #[test]
    fn double_counting_the_injected_result_is_refused_by_the_runtime_marker_gate() {
        for source_arguments in [0usize, 2] {
            let (marker, plan) = with_host_vis_injection_mutation(
                HostVisInjectionMutation::DoubleCountInjectedResult,
                || host_vis_route(source_arguments),
            );
            assert_eq!(
                emitted_operand_count(&marker),
                source_arguments + 1,
                "the mutation must leave the EMISSION alone; only the template moves"
            );
            assert_eq!(
                only_template_arity(&plan),
                source_arguments as u64 + 2,
                "double-counting it names one operand too many"
            );
            let (construct, reason) = runtime_marker_gate_refusal(marker, plan)
                .expect("a template that disagrees with its emission is refused");
            assert_eq!(construct, CHECKED_PLAN_CONSTRUCT, "{reason:?}");
            assert!(
                reason.contains(MARKER_ARITY_REFUSAL),
                "the Runtime marker gate must be the one that refuses, got {reason:?}"
            );
        }
    }

    #[test]
    fn erased_constructor_parameter_and_live_ih_argument_emit_one_runtime_marker() {
        let owner = StableSymbol::declaration("px8ta-runtime-call-census", &[], "main");
        let family = StableSymbol::declaration("px8ta-runtime-call-census", &[], "Box");
        let term = apply_constructor(
            constructor_view(&family, "MkBox", 1, 1),
            vec![
                CheckedCoreBodyTerm::ErasedConstructorArgument { term: vec![0] },
                CheckedCoreBodyTerm::Variable { de_bruijn_index: 0, checked_node_id: Some(0) },
            ],
        );
        let seed = CheckedComputationalIHCallSeed {
            call_template_id: 11,
            owner: owner.clone(),
            slot_template_id: 7,
            checked_node_id: 0,
            arity: 0,
            local_telescope: Vec::new(),
            result_interface: test_answer_interface(),
        };
        let mut plans = NativeLoweringPlanCollector::new(
            Some(test_answer_symbols()),
            Vec::new(),
            Vec::new(),
            vec![seed],
        );
        let remap = BranchBinderRemap::default().enter_match(0, 1, true, vec![7]);
        let mut stack = vec![owner.clone()];
        let lowered = lower_body_term_with_plans(
            &term,
            &BTreeMap::new(),
            &checked_core::CheckedCoreSemanticInputs::default(),
            &mut stack,
            &owner,
            1,
            Some(&remap),
            &[],
            &mut plans,
            None,
        )
        .expect("the mixed constructor application lowers through the real marker consumer");

        let RuntimeExpr::Construct { args, .. } = lowered else {
            panic!("the mixed constructor must remain a Runtime constructor")
        };
        assert_eq!(args.len(), 1, "the erased family parameter is absent");
        assert!(matches!(
            &args[0],
            RuntimeExpr::CheckedComputationalIHInvocation {
                call_template_id: 11,
                body,
                ..
            } if matches!(
                body.as_ref(),
                RuntimeExpr::Call { callee, args }
                    if matches!(callee.as_ref(), RuntimeExpr::Var(0)) && args.is_empty()
            )
        ));
        assert_eq!(plans.consumed_computational_ih_calls, BTreeSet::from([11]));
        assert_eq!(plans.pending_computational_ih_calls.len(), 1);
        plans
            .validate_total_computational_ih_seed_consumption()
            .expect("the one supplied live call seed is consumed exactly once");
    }

    fn oriented_match_view(name: &str, motive: u8) -> checked_core::CheckedCoreMatchView {
        checked_core::CheckedCoreMatchView {
            family_symbol: StableSymbol::declaration("px8ta", &[], name),
            level_args: Vec::new(),
            parameters: Vec::new(),
            motive: vec![motive],
            indices: Vec::new(),
            scrutinee: Box::new(CheckedCoreBodyTerm::Variable { de_bruijn_index: 0, checked_node_id: None }),
            branches: Vec::new(),
            computational_recursive_hypotheses: true,
            convoy_erased_proof_binder: false,
            arguments: Vec::new(),
            support_elimination: None,
            lifted_host_match_ordinal: None,
            checked_node_id: None,
        }
    }

    fn oriented_runtime_frame(name: &str) -> RuntimeExpr {
        RuntimeExpr::ComputationalMatch {
            scrutinee: Box::new(RuntimeExpr::Var(0)),
            cases: Vec::new(),
            default: RuntimeTrap {
                code: RuntimeTrapCode::PatternMatchFailure,
                message: name.to_string(),
            },
        }
    }

    #[test]
    fn checked_producer_emits_inner_to_outer_semantic_chain_before_erasure() {
        let owner = StableSymbol::declaration("px8ta", &[], "main");
        let mut collector = OrientedSubcontinuationPlanCollector::default();
        let outer = collector
            .begin_match(&owner, &[0], None, &oriented_match_view("P0", 0))
            .unwrap()
            .unwrap();
        let middle = collector
            .begin_match(
                &owner,
                &[0, 1],
                Some(outer.frame_id),
                &oriented_match_view("P1", 1),
            )
            .unwrap()
            .unwrap();
        let inner = collector
            .begin_match(
                &owner,
                &[0, 1, 2],
                Some(middle.frame_id),
                &oriented_match_view("P2", 2),
            )
            .unwrap()
            .unwrap();
        collector
            .finish_match(inner, &oriented_runtime_frame("p2"))
            .unwrap();
        collector
            .finish_match(middle, &oriented_runtime_frame("p1"))
            .unwrap();
        collector
            .finish_match(outer, &oriented_runtime_frame("p0"))
            .unwrap();

        let plan = collector.finish(
            BTreeMap::new(),
            BTreeSet::new(),
            Vec::new(),
            BTreeMap::new(),
            BTreeMap::new(),
            BTreeSet::new(),
            BTreeSet::new(),
            Vec::new(),
            Vec::new(),
        )
        .unwrap();
        plan.validate().unwrap();
        let mut frames = plan.frames.iter().collect::<Vec<_>>();
        frames.sort_by_key(|frame| frame.semantic_position);
        assert_eq!(
            frames
                .iter()
                .map(|frame| frame.frame_id)
                .collect::<Vec<_>>(),
            vec![2, 1, 0],
            "checked postorder is the semantic p2, p1, p0 chain"
        );
        assert!(
            frames
                .windows(2)
                .all(|pair| { pair[0].output_interface == pair[1].input_interface }),
            "every child output in this postorder chain composes with its parent input"
        );
        assert!(
            frames
                .iter()
                .all(|frame| frame.segment_site_id == frames[0].segment_site_id),
            "all three frames belong to one prompt region"
        );
    }

    // -- READ-RANGE AC-1: one shared callee endpoint, bound once ------------
    //
    // Promise class: durable invariant. Two recursive calls to one callee
    // share that callee's final static frame. Its endpoint is bound by the
    // first call and must agree with every later call's owner-relative
    // result; a call-local result is refused only where it would reach a plan
    // row. No interface byte value is pinned: each row compares interfaces
    // the fixture mints against each other.

    fn endpoint(tag: &[u8]) -> ken_runtime::CheckedAnswerInterfaceV1 {
        let mut canonical = ken_runtime::CHECKED_ANSWER_INTERFACE_V1_HEADER.to_vec();
        canonical.extend_from_slice(tag);
        ken_runtime::CheckedAnswerInterfaceV1::new(canonical).expect("header-prefixed interface")
    }

    fn self_call_seed(
        owner: &StableSymbol,
        call_template_id: u64,
        result_endpoint: RecursiveResultEndpoint,
    ) -> CheckedRecursiveInvocationSeed {
        CheckedRecursiveInvocationSeed {
            call_template_id,
            owner: owner.clone(),
            checked_node_id: call_template_id as u32,
            callee: owner.clone(),
            level_instantiation: Vec::new(),
            recursion_group: owner.clone(),
            scc_index: 0,
            admission: 1,
            arity: 1,
            eta_erased_parameters: Vec::new(),
            local_telescope: Vec::new(),
            result_endpoint,
        }
    }

    /// Finish a plan in which `ping` owns one oriented frame when `framed`,
    /// and calls itself once per supplied endpoint, in that order.
    /// The refusal `finish` raises for an endpoint conflict at the callee.
    /// These rows call the owner itself, so the callee is `ping`.
    fn endpoint_refusal(reason: &str) -> ErasureError {
        expression_lowering_error(
            &StableSymbol::declaration("rr-endpoint", &[], "ping"),
            "checked_oriented_marker_location",
            reason,
        )
    }

    fn finish_self_calls(
        framed: bool,
        endpoints: Vec<RecursiveResultEndpoint>,
    ) -> Result<ken_runtime::OrientedSubcontinuationPlanV1, ErasureError> {
        let owner = StableSymbol::declaration("rr-endpoint", &[], "ping");
        let mut collector = OrientedSubcontinuationPlanCollector::default();
        if framed {
            let frame = collector
                .begin_match(&owner, &[0], None, &oriented_match_view("P0", 0))
                .unwrap()
                .unwrap();
            collector
                .finish_match(frame, &oriented_runtime_frame("p0"))
                .unwrap();
        }
        finish_collected_self_calls(collector, &owner, endpoints)
    }

    fn finish_collected_self_calls(
        collector: OrientedSubcontinuationPlanCollector,
        owner: &StableSymbol,
        endpoints: Vec<RecursiveResultEndpoint>,
    ) -> Result<ken_runtime::OrientedSubcontinuationPlanV1, ErasureError> {
        let pending = endpoints
            .into_iter()
            .enumerate()
            .map(|(index, result)| {
                (
                    self_call_seed(owner, index as u64, result),
                    vec![0, index as u64 + 1],
                    None,
                )
            })
            .collect::<Vec<_>>();
        let consumed = (0..pending.len() as u64).collect::<BTreeSet<_>>();
        collector.finish(
            BTreeMap::new(),
            consumed,
            pending,
            BTreeMap::new(),
            BTreeMap::new(),
            BTreeSet::new(),
            BTreeSet::new(),
            Vec::new(),
            Vec::new(),
        )
    }

    #[test]
    fn agreeing_self_calls_bind_the_shared_endpoint_once_and_validate() {
        let shared = endpoint(b"owner-relative result");
        let mut plan = finish_self_calls(
            true,
            vec![
                RecursiveResultEndpoint::OwnerRelative(shared.clone()),
                RecursiveResultEndpoint::OwnerRelative(shared.clone()),
            ],
        )
        .expect("two calls with one owner-relative result agree");
        let [frame] = plan.frames.as_slice() else {
            panic!("ping owns one oriented frame")
        };
        assert_eq!(frame.output_interface, shared);
        assert_eq!(plan.recursive_calls.len(), 2);
        for call in &mut plan.recursive_calls {
            let [segment] = call.callee_segments.as_slice() else {
                panic!("ping has one alternative")
            };
            assert_eq!(segment.frame_templates, vec![frame.frame_id]);
            assert_eq!(call.result_interface, shared);
            // Bind the one Runtime occurrence the marker binder would, so the
            // unchanged plan validator can judge the endpoints.
            call.runtime_marker_locations = vec![ken_runtime::CheckedRuntimeMarkerLocationV1 {
                declaration: call.declaration.clone(),
                runtime_path: call.checked_occurrence_path.clone(),
            }];
            call.occurrence_binding_fingerprint =
                ken_runtime::compiler_private_recursive_call_binding_fingerprint(call);
        }
        plan.validate()
            .expect("both calls compose with the endpoint bound once");
    }

    #[test]
    fn disagreeing_self_calls_refuse_in_either_order() {
        let first = endpoint(b"first result");
        let second = endpoint(b"second result");
        for (a, b) in [(&first, &second), (&second, &first)] {
            assert_eq!(
                finish_self_calls(
                    true,
                    vec![
                        RecursiveResultEndpoint::OwnerRelative(a.clone()),
                        RecursiveResultEndpoint::OwnerRelative(b.clone()),
                    ],
                )
                .unwrap_err(),
                endpoint_refusal("recursive call templates disagree on the callee endpoint")
            );
        }
    }

    #[test]
    fn call_local_result_refuses_only_at_a_framed_callee() {
        for endpoints in [
            vec![RecursiveResultEndpoint::CallLocal],
            vec![
                RecursiveResultEndpoint::OwnerRelative(endpoint(b"owner-relative result")),
                RecursiveResultEndpoint::CallLocal,
            ],
        ] {
            assert_eq!(
                finish_self_calls(true, endpoints).unwrap_err(),
                endpoint_refusal("recursive call result depends on a call-local binder")
            );
        }
        // A frameless callee keeps its bare recursive IR and receives no plan
        // row, so a call-local result there is never compared and must pass.
        let plan = finish_self_calls(false, vec![RecursiveResultEndpoint::CallLocal])
            .expect("a frameless call-local result reaches no plan row");
        assert!(plan.recursive_calls.is_empty());
    }

    // -- MULTI-ROOT-SEGMENT: the endpoint rule holds per alternative root ---
    //
    // Promise class: durable invariant.
    // MEASURED: `finish` binds every alternative's root to the calls' result,
    // whatever each root carried before, leaves the frame inside a root alone,
    // and the unchanged plan validator accepts the plan.
    // CLAIMED: the write-once binding is per alternative root.
    // THE GAP: the collector is driven directly. The CLI rows of
    // `rt_native_recursive_callee_multi_root_segment` cover the walk that
    // records the frames and the case split.

    /// Frames of `ping` in two branches of one checked match at `[0]`. The
    /// first branch opens one frame. The second opens a root (frame 1) that
    /// encloses frame 2, so the first frame of that alternative is not its
    /// root. The two roots carry different motives.
    fn two_alternative_collector(owner: &StableSymbol) -> OrientedSubcontinuationPlanCollector {
        let mut collector = OrientedSubcontinuationPlanCollector::default();
        collector
            .case_split_paths
            .insert((owner.to_string(), vec![0]));
        let mut begin = |path: &[u64], parent, name, motive| {
            collector
                .begin_match(owner, path, parent, &oriented_match_view(name, motive))
                .unwrap()
                .unwrap()
        };
        let first = begin(&[0, 1, 0, 7], None, "P0", 0);
        let second = begin(&[0, 1, 1, 7], None, "P1", 1);
        let inner = begin(&[0, 1, 1, 7, 0], Some(second.frame_id), "P2", 2);
        for (frame, name) in [(first, "p0"), (inner, "p2"), (second, "p1")] {
            collector
                .finish_match(frame, &oriented_runtime_frame(name))
                .unwrap();
        }
        collector
    }

    #[test]
    fn agreeing_self_calls_bind_every_alternative_root_and_validate() {
        let owner = StableSymbol::declaration("rr-endpoint", &[], "ping");
        let output = |frames: &[ken_runtime::OrientedSubcontinuationFramePlanV1], id: u64| {
            frames
                .iter()
                .find(|frame| frame.frame_id == id)
                .expect("ping owns the frame")
                .output_interface
                .clone()
        };
        let shared = endpoint(b"owner-relative result");
        let collector = two_alternative_collector(&owner);
        let inner = output(&collector.frames, 2);
        // The roots start apart, and neither is already the calls' result.
        let unbound = [output(&collector.frames, 0), output(&collector.frames, 1)];
        assert_ne!(unbound[0], unbound[1]);
        assert!(!unbound.contains(&shared));

        let mut plan = finish_collected_self_calls(
            collector,
            &owner,
            vec![
                RecursiveResultEndpoint::OwnerRelative(shared.clone()),
                RecursiveResultEndpoint::OwnerRelative(shared.clone()),
            ],
        )
        .expect("two calls with one owner-relative result agree at both roots");
        assert_eq!(output(&plan.frames, 0), shared);
        assert_eq!(output(&plan.frames, 1), shared);
        assert_eq!(output(&plan.frames, 2), inner);
        assert_eq!(plan.recursive_calls.len(), 2);
        for call in &mut plan.recursive_calls {
            let segments = call
                .callee_segments
                .iter()
                .map(|segment| segment.frame_templates.clone())
                .collect::<Vec<_>>();
            assert_eq!(segments, vec![vec![0], vec![2, 1]]);
            call.runtime_marker_locations = vec![ken_runtime::CheckedRuntimeMarkerLocationV1 {
                declaration: call.declaration.clone(),
                runtime_path: call.checked_occurrence_path.clone(),
            }];
            call.occurrence_binding_fingerprint =
                ken_runtime::compiler_private_recursive_call_binding_fingerprint(call);
        }
        plan.validate()
            .expect("both calls compose with every alternative root bound once");
    }

    #[test]
    fn disagreeing_self_calls_refuse_at_a_two_alternative_callee() {
        let owner = StableSymbol::declaration("rr-endpoint", &[], "ping");
        let first = endpoint(b"first result");
        let second = endpoint(b"second result");
        for (a, b) in [(&first, &second), (&second, &first)] {
            assert_eq!(
                finish_collected_self_calls(
                    two_alternative_collector(&owner),
                    &owner,
                    vec![
                        RecursiveResultEndpoint::OwnerRelative(a.clone()),
                        RecursiveResultEndpoint::OwnerRelative(b.clone()),
                    ],
                )
                .unwrap_err(),
                endpoint_refusal("recursive call templates disagree on the callee endpoint")
            );
        }
    }

    fn family(name: &str) -> StableSymbol {
        StableSymbol::declaration("px7l", &[], name)
    }

    fn constructor_view(
        family: &StableSymbol,
        name: &str,
        family_parameter_count: usize,
        argument_count: usize,
    ) -> checked_core::CheckedCoreConstructorView {
        checked_core::CheckedCoreConstructorView {
            checked_node_id: None,
            symbol: StableSymbol::constructor(family, name),
            family_symbol: family.clone(),
            level_args: Vec::new(),
            family_parameter_count,
            family_index_count: 0,
            argument_count,
            target_index_count: 0,
            recursive_positions: Vec::new(),
            lifted_ih_positions: Vec::new(),
            support_evidence: Vec::new(),
            constructor_lowerability: LowerabilityStatus::Supported,
            family_lowerability: LowerabilityStatus::Supported,
        }
    }

    fn apply_constructor(
        constructor: checked_core::CheckedCoreConstructorView,
        args: Vec<CheckedCoreBodyTerm>,
    ) -> CheckedCoreBodyTerm {
        args.into_iter().fold(
            CheckedCoreBodyTerm::ConstructorReference(constructor),
            |function, argument| CheckedCoreBodyTerm::Application {
                function: Box::new(function),
                argument: Box::new(argument),
            },
        )
    }

    fn spine() -> CheckedHostSpineV1 {
        spine_in("px7l")
    }

    fn spine_in(unit: &str) -> CheckedHostSpineV1 {
        let family = |name| StableSymbol::declaration(unit, &[], name);
        let fs_family = family("FSOp");
        let console_family = family("ConsoleOp");
        let clock_family = family("ClockOp");
        let entropy_family = family("EntropyOp");
        let coproduct = family("Coproduct");
        let in_l = StableSymbol::constructor(&coproduct, "InL");
        let in_r = StableSymbol::constructor(&coproduct, "InR");
        let read = StableSymbol::constructor(&fs_family, "ReadFile");
        CheckedHostSpineV1 {
            host_io: family("HostIO"),
            ret: StableSymbol::constructor(&family("ITree"), "Ret"),
            vis: StableSymbol::constructor(&family("ITree"), "Vis"),
            in_l,
            in_r,
            fs_family,
            console_family,
            clock_family,
            entropy_family,
            capability: family("Cap"),
            result_err: StableSymbol::constructor(&family("Result"), "Err"),
            result_ok: StableSymbol::constructor(&family("Result"), "Ok"),
            option_some: StableSymbol::constructor(&family("Option"), "Some"),
            option_none: StableSymbol::constructor(&family("Option"), "None"),
            file_error: StableSymbol::constructor(&family("FileError"), "MkFileError"),
            file_operation_read: StableSymbol::constructor(&family("FileOperation"), "Read"),
            file_operation_write: StableSymbol::constructor(&family("FileOperation"), "Write"),
            file_operation_change_mode: StableSymbol::constructor(
                &family("FileOperation"),
                "ChangeMode",
            ),
            file_operation_append: StableSymbol::constructor(&family("FileOperation"), "Append"),
            file_operation_metadata: StableSymbol::constructor(
                &family("FileOperation"),
                "Metadata",
            ),
            file_metadata: StableSymbol::constructor(&family("FileMetadata"), "Metadata"),
            file_kind_file: StableSymbol::constructor(&family("FileKind"), "File"),
            file_kind_directory: StableSymbol::constructor(&family("FileKind"), "Directory"),
            file_kind_symlink: StableSymbol::constructor(&family("FileKind"), "Symlink"),
            file_kind_other: StableSymbol::constructor(&family("FileKind"), "Other"),
            file_kind_fifo: StableSymbol::constructor(&family("FileKind"), "Fifo"),
            file_kind_socket: StableSymbol::constructor(&family("FileKind"), "Socket"),
            file_kind_block_device: StableSymbol::constructor(&family("FileKind"), "BlockDevice"),
            file_kind_char_device: StableSymbol::constructor(&family("FileKind"), "CharDevice"),
            file_operation_rename: StableSymbol::constructor(&family("FileOperation"), "Rename"),
            file_operation_read_directory: StableSymbol::constructor(
                &family("FileOperation"),
                "ReadDirectory",
            ),
            file_operation_create_directory: StableSymbol::constructor(
                &family("FileOperation"),
                "CreateDirectory",
            ),
            file_operation_remove_file: StableSymbol::constructor(
                &family("FileOperation"),
                "RemoveFile",
            ),
            file_operation_remove_directory: StableSymbol::constructor(
                &family("FileOperation"),
                "RemoveDirectory",
            ),
            dir_entry: StableSymbol::constructor(&family("DirEntry"), "MkDirEntry"),
            directory_entries: StableSymbol::constructor(&family("DirectoryProgress"), "DirectoryEntries"),
            directory_end: StableSymbol::constructor(&family("DirectoryProgress"), "DirectoryEnd"),
            resource_mapping_limit: StableSymbol::constructor(
                &family("ResourceError"),
                "MappingLimit",
            ),
            px10_exit_symbols: ["Exited", "Signaled"]
                .map(|name| StableSymbol::constructor(&family("ChildExit"), name)),
            resource_kind_symbols: std::array::from_fn(|index| {
                let kind = ken_host::resource_kind_population_v1().unwrap()[index].0;
                StableSymbol::constructor(&family("ResourceKind"), format!("{kind:?}"))
            }),
            px11_address_symbols: ["PrivateSocketIPv4", "PrivateSocketIPv6", "PrivateSocketUnix"]
                .map(|name| StableSymbol::constructor(&family("SocketAddress"), name)),
            px11_datagram_symbols: [("DatagramFit", "WholeDatagram"), ("DatagramFit", "TruncatedDatagram"), ("DatagramReceipt", "EmptyDatagram"), ("DatagramReceipt", "ReceivedDatagram")]
                .map(|(owner, name)| StableSymbol::constructor(&family(owner), name)),
            px12_readiness_symbols: [
                ("ReadinessOutcome", "ReadinessReady"),
                ("ReadinessOutcome", "ReadinessExpired"),
                ("ReadinessEvent", "MemberReady"),
                ("ReadinessEvent", "MemberReleased"),
                ("ReadinessInterest", "ReadableInterest"),
                ("ReadinessInterest", "WritableInterest"),
                ("ReadinessInterest", "PeerClosedInterest"),
                ("ReadinessInterest", "ChildExitedInterest"),
                ("ReadinessMode", "LevelTriggered"),
                ("ReadinessMode", "EdgeTriggered"),
                ("ReadinessMode", "OneShot"),
            ]
                .map(|(owner, name)| StableSymbol::constructor(&family(owner), name)),
            px12_nonblocking_symbols: ["Completed", "WouldBlock"]
                .map(|name| StableSymbol::constructor(&family("Nonblocking"), name)),
            px12_signal_symbols: ["Hangup", "Interrupt", "User1", "User2", "Terminate"]
                .map(|name| StableSymbol::constructor(&family("Signal"), name)),
            utf8_invalid: StableSymbol::constructor(&family("Utf8Error"), "InvalidUtf8"),
            file_operation_read_link: StableSymbol::constructor(
                &family("FileOperation"),
                "ReadLink",
            ),
            system_names: StableSymbol::constructor(&family("SystemNames"), "MkSystemNames"),
            system_processors: StableSymbol::constructor(&family("SystemProcessors"), "MkSystemProcessors"),
            process_identity: StableSymbol::constructor(&family("ProcessIdentity"), "MkProcessIdentity"),
            file_operation_create_symbolic_link: StableSymbol::constructor(
                &family("FileOperation"),
                "CreateSymbolicLink",
            ),
            file_operation_create_hard_link: StableSymbol::constructor(
                &family("FileOperation"),
                "CreateHardLink",
            ),
            file_operation_set_times: StableSymbol::constructor(
                &family("FileOperation"),
                "SetTimes",
            ),
            file_operation_change_owner: StableSymbol::constructor(
                &family("FileOperation"),
                "ChangeOwner",
            ),
            user_account: StableSymbol::constructor(&family("UserAccount"), "MkUserAccount"),
            group_account: StableSymbol::constructor(&family("GroupAccount"), "MkGroupAccount"),
            private_directory_grant: StableSymbol::constructor(
                &family("DirectoryGrant"),
                "PrivateDirectoryGrant",
            ),
            process_take_pipe_write_constructor: StableSymbol::constructor(
                &family("FSOp"),
                "PrivateProcessTakePipeWrite",
            ),
            io_errors: Vec::new(),
            resource_host_io: StableSymbol::constructor(&family("ResourceError"), "ResourceHostIO"),
            resource_closed: StableSymbol::constructor(&family("ResourceError"), "Closed"),
            resource_malformed: StableSymbol::constructor(
                &family("ResourceError"),
                "MalformedResource",
            ),
            resource_right_not_held: StableSymbol::constructor(
                &family("ResourceError"),
                "RightNotHeld",
            ),
            resource_release_failed: StableSymbol::constructor(
                &family("ResourceError"),
                "ReleaseFailed",
            ),
            resource_kind_mismatch: StableSymbol::constructor(
                &family("ResourceError"),
                "ResourceKindMismatch",
            ),
            resource_buffer_limit: StableSymbol::constructor(
                &family("ResourceError"),
                "BufferLimit",
            ),
            resource_allocation_failed: StableSymbol::constructor(
                &family("ResourceError"),
                "AllocationFailed",
            ),
            resource_invalid_offset: StableSymbol::constructor(
                &family("ResourceError"),
                "InvalidOffset",
            ),
            resource_invalid_bounds: StableSymbol::constructor(
                &family("ResourceError"),
                "InvalidBounds",
            ),
            resource_no_progress: StableSymbol::constructor(&family("ResourceError"), "NoProgress"),
            resource_trace_identity: StableSymbol::constructor(
                &family("ResourceTraceIdentity"),
                "PrivateResourceTraceIdentity",
            ),
            nat_zero: StableSymbol::constructor(&family("Nat"), "Zero"),
            nat_suc: StableSymbol::constructor(&family("Nat"), "Suc"),
            private_buffer_span: StableSymbol::constructor(
                &family("BufferSpan"),
                "PrivateBufferSpan",
            ),
            private_transfer_count: StableSymbol::constructor(
                &family("TransferCount"),
                "PrivateTransferCount",
            ),
            read_some: StableSymbol::constructor(&family("ReadProgress"), "ReadSome"),
            read_eof: StableSymbol::constructor(&family("ReadProgress"), "ReadEof"),
            wrote: StableSymbol::constructor(&family("WriteProgress"), "Wrote"),
            mk_instant: StableSymbol::constructor(&family("Instant"), "MkInstant"),
            mk_monotonic_instant: StableSymbol::constructor(&family("MonotonicInstant"), "MkMonotonicInstant"),
            mk_deadline: StableSymbol::constructor(&family("Deadline"), "MkDeadline"),
            read_chunk: StableSymbol::constructor(&family("ReadResult"), "Chunk"),
            read_result_eof: StableSymbol::constructor(&family("ReadResult"), "Eof"),
            unit: StableSymbol::constructor(&family("Unit"), "MkUnit"),
            bool_false: StableSymbol::constructor(&family("Bool"), "False"),
            bool_true: StableSymbol::constructor(&family("Bool"), "True"),
            bracket_finalizer_constructor: None,
            operations: BTreeMap::from([(read, ken_host::HostOpV1::FsReadFile)]),
        }
    }

    fn erased() -> CheckedCoreBodyTerm {
        CheckedCoreBodyTerm::ErasedConstructorArgument { term: Vec::new() }
    }

    /// Canonical checked bytes of `Coproduct _ _` over the fixture's
    /// Coproduct family: the head `checked_type_rigid_family_head` reads.
    fn hostio_operation_family_bytes() -> Vec<u8> {
        let tag = |out: &mut Vec<u8>, tag: &str| {
            out.extend_from_slice(&(tag.len() as u64).to_be_bytes());
            out.extend_from_slice(tag.as_bytes());
        };
        let mut out = Vec::new();
        tag(&mut out, "app");
        tag(&mut out, "app");
        tag(&mut out, "ind_former");
        out.extend_from_slice(&checked_core::canonical_symbol_bytes(&family("Coproduct")));
        out.extend_from_slice(&0u64.to_be_bytes());
        out
    }

    fn static_fs_read(spine: &CheckedHostSpineV1) -> CheckedCoreBodyTerm {
        let read = constructor_view(&spine.fs_family, "ReadFile", 1, 2);
        let leaf = apply_constructor(
            read,
            vec![
                erased(),
                CheckedCoreBodyTerm::Variable { de_bruijn_index: 0, checked_node_id: None },
                CheckedCoreBodyTerm::Variable { de_bruijn_index: 1, checked_node_id: None },
            ],
        );
        let coproduct = family("Coproduct");
        apply_constructor(
            checked_core::CheckedCoreConstructorView {
                symbol: spine.in_l.clone(),
                ..constructor_view(&coproduct, "InL", 2, 1)
            },
            vec![erased(), erased(), leaf],
        )
    }

    fn static_fs_read_with_leaf_family(
        spine: &CheckedHostSpineV1,
        leaf_family: &StableSymbol,
    ) -> CheckedCoreBodyTerm {
        let mut read = constructor_view(&spine.fs_family, "ReadFile", 1, 2);
        read.family_symbol = leaf_family.clone();
        let leaf = apply_constructor(
            read,
            vec![
                erased(),
                CheckedCoreBodyTerm::Variable { de_bruijn_index: 0, checked_node_id: None },
                CheckedCoreBodyTerm::Variable { de_bruijn_index: 1, checked_node_id: None },
            ],
        );
        let coproduct = family("Coproduct");
        apply_constructor(
            checked_core::CheckedCoreConstructorView {
                symbol: spine.in_l.clone(),
                ..constructor_view(&coproduct, "InL", 2, 1)
            },
            vec![erased(), erased(), leaf],
        )
    }

    fn arch_nest_lambda(body: CheckedCoreBodyTerm) -> CheckedCoreBodyTerm {
        CheckedCoreBodyTerm::Lambda {
            parameter_type: Vec::new(),
            erased_parameter: false,
            body: Box::new(body),
        }
    }

    // Transition sentinel: retire when native erasure supports lifted IHs.
    // Exercises the branch-entry guard directly, without the classifier.
    #[test]
    fn match_branch_rejects_runtime_use_of_lifted_ih() {
        let family = StableSymbol::declaration("nested_ih", &[], "Tree");
        let root = StableSymbol::declaration("nested_ih", &[], "main");
        let constructor = checked_core::CheckedCoreConstructorView {
            lifted_ih_positions: vec![1],
            ..constructor_view(&family, "Node", 0, 2)
        };
        let method = |de_bruijn_index| {
            arch_nest_lambda(arch_nest_lambda(arch_nest_lambda(
                CheckedCoreBodyTerm::Variable { de_bruijn_index, checked_node_id: None },
            )))
        };
        let field = method(1);
        let (body, peeled, _) =
            enter_match_branch(&field, &constructor, &constructor, false, Vec::new(), false, None, &root)
                .expect("a field reference does not use the IH");
        assert_eq!(peeled, 3);
        assert!(matches!(
            body,
            CheckedCoreBodyTerm::Variable { de_bruijn_index: 1, .. }
        ));

        let ih = method(0);
        let result = enter_match_branch(&ih, &constructor, &constructor, false, Vec::new(), false, None, &root);
        match result {
            Err(ErasureError::ExpressionLowering { symbol, lane, .. }) => {
                assert_eq!(symbol, root);
                assert_eq!(lane, "nested_lifted_ih_use");
            }
            Ok(_) => panic!("lifted IH was admitted at branch entry"),
            Err(other) => panic!("unexpected branch-entry error: {other:?}"),
        }
    }

    // Transition sentinel: no lifted binder may enter native computation.
    #[test]
    fn match_branch_rejects_pure_and_mixed_lifted_ih() {
        let family = StableSymbol::declaration("nested_ih", &[], "LiftRose");
        let root = StableSymbol::declaration("nested_ih", &[], "liftSize");
        let pure_lifted = checked_core::CheckedCoreConstructorView {
            lifted_ih_positions: vec![0],
            ..constructor_view(&family, "LiftNode", 0, 1)
        };
        let uses_ih = arch_nest_lambda(arch_nest_lambda(CheckedCoreBodyTerm::Variable { de_bruijn_index: 0, checked_node_id: None }));
        let refused = enter_match_branch(
            &uses_ih, &pure_lifted, &pure_lifted, false, Vec::new(), false, None, &root,
        );
        assert!(matches!(refused,
            Err(ErasureError::ExpressionLowering { lane: "nested_lifted_ih_use", .. })));

        let mixed = checked_core::CheckedCoreConstructorView {
            recursive_positions: vec![0],
            lifted_ih_positions: vec![1],
            ..constructor_view(&family, "LiftNode", 0, 2)
        };
        // Two fields, then the direct and lifted IHs.
        let mixed_use = arch_nest_lambda(arch_nest_lambda(arch_nest_lambda(arch_nest_lambda(
            CheckedCoreBodyTerm::Variable { de_bruijn_index: 0, checked_node_id: None },
        ))));
        let mixed_result = enter_match_branch(
            &mixed_use, &mixed, &mixed, false, Vec::new(), false, None, &root,
        );
        assert!(matches!(mixed_result,
            Err(ErasureError::ExpressionLowering { lane: "nested_lifted_ih_use", .. })));
    }

    fn arch_nest_match_on(index: usize, family: &StableSymbol) -> CheckedCoreBodyTerm {
        CheckedCoreBodyTerm::Match(checked_core::CheckedCoreMatchView {
            family_symbol: family.clone(),
            level_args: Vec::new(),
            parameters: Vec::new(),
            motive: Vec::new(),
            indices: Vec::new(),
            scrutinee: Box::new(CheckedCoreBodyTerm::Variable {
                de_bruijn_index: index,
                checked_node_id: None,
            }),
            branches: Vec::new(),
            computational_recursive_hypotheses: false,
            convoy_erased_proof_binder: false,
            arguments: Vec::new(),
            support_elimination: None,
            lifted_host_match_ordinal: None,
            checked_node_id: None,
        })
    }

    #[test]
    fn arch_nest_deferred_tail_aliases_the_outer_runtime_fields() {
        let rec_family = StableSymbol::declaration("nest", &[], "Rec");
        let fit_family = StableSymbol::declaration("nest", &[], "Fit");
        let rec = constructor_view(&rec_family, "MkRec", 0, 4);
        let whole = constructor_view(&fit_family, "Whole", 0, 0);
        let root = rec_family.clone();
        // MkRec a _ Whole (Some b): three binders, then a match on the third.
        let outer_method = arch_nest_lambda(arch_nest_lambda(arch_nest_lambda(
            arch_nest_match_on(0, &fit_family),
        )));
        let (body, peeled, outer) =
            enter_match_branch(&outer_method, &rec, &rec, false, Vec::new(), false, None, &root)
                .unwrap();
        assert!(matches!(body, CheckedCoreBodyTerm::Match(_)));
        assert_eq!(peeled, 3);
        assert_eq!(outer.deferred_tail, vec![Some(3)], "the fourth field is deferred");
        // Whole binds no field of its own, then the deferred fourth field.
        let whole_method = arch_nest_lambda(CheckedCoreBodyTerm::Variable { de_bruijn_index: 0, checked_node_id: None });
        let (_, peeled, inner) = enter_match_branch(
            &whole_method,
            &whole,
            &whole,
            false,
            Vec::new(),
            false,
            Some(&outer),
            &root,
        )
        .unwrap();
        assert_eq!(peeled, 1);
        assert!(inner.deferred_tail.is_empty());
        assert_eq!(inner.runtime_index(0), Some(3), "tail aliases field 3");
        assert_eq!(inner.runtime_index(1), Some(2), "fit is field 2");
        assert_eq!(inner.runtime_index(3), Some(0), "a is field 0");
        assert_eq!(inner.runtime_index(4), Some(4), "context sits above all four fields");
        let some = inner.enter_match(1, 0, false, Vec::new());
        assert_eq!(some.runtime_index(0), Some(0), "b");
        assert_eq!(some.runtime_index(1), Some(4), "the aliased tail shifts with Some");
        assert_eq!(some.runtime_index(2), Some(3), "fit");
        assert_eq!(some.runtime_index(4), Some(1), "a");
        assert_eq!(some.runtime_index(5), Some(5), "context");
    }

    // Source: Architect ruling `evt_1k3jsx3kxh7xs`, answer 3: erasure refuses
    // any short IH-bearing case that has lifted leaves, is computational, or
    // stops past its own fields. Durable invariant. MEASURED: malformed short
    // methods and a convoyed split keep the arity refusal; a non-computational
    // IH case defers field 3, then its IH erased; a computational one is
    // refused. CLAIMED: erasure opens only the shape the census accepts. GAP:
    // views, not source; the source rows are in lang_nested_pattern_ih_census.
    #[test]
    fn arch_nest_short_methods_defer_only_at_a_nested_split_without_live_ihs() {
        let rec_family = StableSymbol::declaration("nest", &[], "Rec");
        let fit_family = StableSymbol::declaration("nest", &[], "Fit");
        let rec = constructor_view(&rec_family, "MkRec", 0, 4);
        let root = rec_family.clone();
        let three = |body| arch_nest_lambda(arch_nest_lambda(arch_nest_lambda(body)));
        let malformed = [
            three(CheckedCoreBodyTerm::Variable { de_bruijn_index: 0, checked_node_id: None }),
            three(arch_nest_match_on(1, &fit_family)),
            arch_nest_match_on(0, &fit_family),
        ];
        for method in &malformed {
            let error =
                enter_match_branch(method, &rec, &rec, false, Vec::new(), false, None, &root).err().expect("the short method refuses");
            assert_eq!(lane(error), "match_branch_arity_mismatch");
        }
        let mut recursive = rec.clone();
        recursive.recursive_positions = vec![3];
        let split = three(arch_nest_match_on(0, &fit_family));
        let (_, peeled, remap) = enter_match_branch(&split, &recursive, &recursive, false, Vec::new(), false, None, &root)
            .ok().expect("a non-computational IH case defers its tail");
        assert_eq!(peeled, 3);
        assert_eq!(remap.deferred_tail, vec![Some(3), None], "field 3, then the erased IH");
        let error = enter_match_branch(&split, &recursive, &recursive, true, Vec::new(), false, None, &root)
            .err().expect("a computational IH case keeps the refusal");
        assert_eq!(lane(error), "match_branch_arity_mismatch");
        let convoy_error = enter_match_branch(
            &three(arch_nest_match_on(0, &fit_family)),
            &rec,
            &rec,
            false,
            Vec::new(),
            true,
            None,
            &root,
        )
        .err().expect("the short method refuses");
        assert_eq!(lane(convoy_error), "match_branch_arity_mismatch");
    }

    /// `match xs { Nil ↦ _; Cons (MkReply a b) rest ↦ leaf }` with a direct or
    /// lifted IH for the tail. The leaf sees, innermost first: the IH, rest, b,
    /// a, and the head the outer method bound.
    fn nested_head_pattern_match(
        lifted: bool,
        leaf: CheckedCoreBodyTerm,
    ) -> checked_core::CheckedCoreMatchView {
        let mut cons = constructor_view(&family("List"), "Cons", 0, 2);
        if lifted {
            cons.lifted_ih_positions = vec![1];
        } else {
            cons.recursive_positions = vec![1];
        }
        let reply = family("Reply");
        let four = |body| {
            arch_nest_lambda(arch_nest_lambda(arch_nest_lambda(arch_nest_lambda(body))))
        };
        match_view(
            &family("List"),
            9,
            vec![
                (constructor_view(&family("List"), "Nil", 0, 0), variable(0)),
                (
                    cons,
                    arch_nest_lambda(CheckedCoreBodyTerm::Match(match_view(
                        &reply,
                        0,
                        vec![(constructor_view(&reply, "MkReply", 0, 2), four(leaf))],
                    ))),
                ),
            ],
        )
    }

    fn variable(de_bruijn_index: usize) -> CheckedCoreBodyTerm {
        CheckedCoreBodyTerm::Variable { de_bruijn_index, checked_node_id: None }
    }

    /// A match whose motive is computational, on one variable.
    fn match_view(
        family: &StableSymbol,
        scrutinee: usize,
        branches: Vec<(checked_core::CheckedCoreConstructorView, CheckedCoreBodyTerm)>,
    ) -> checked_core::CheckedCoreMatchView {
        let CheckedCoreBodyTerm::Match(mut view) = arch_nest_match_on(scrutinee, family) else {
            unreachable!("the helper builds a match")
        };
        view.computational_recursive_hypotheses = true;
        view.branches = branches
            .into_iter()
            .map(|(constructor, method)| checked_core::CheckedCoreMatchBranchView { constructor, method })
            .collect();
        view
    }

    fn classify(view: &checked_core::CheckedCoreMatchView) -> Result<bool, &'static str> {
        match_uses_computational_recursive_hypothesis(view, &family("main")).map_err(lane)
    }

    // Source: LANG-DATAGRAM-RUNTIME-MATCH-CENSUS-CONS-BINDER AC-1 (the census
    // and erasure classify every match alike) and Architect ruling
    // `evt_1k3jsx3kxh7xs`: erasure defers the remaining fields by runtime slot
    // and the IHs as erased binders with no slot. Durable invariant. MEASURED:
    // a Cons method that splits its head classifies as not computational when
    // its IH is unread, and erasure defers the tail field's runtime slot and an
    // erased IH; the leaf's binders then name the right slots. CLAIMED: the
    // census and erasure read one shape. GAP: ken-cli's recursive_cons rows
    // observe the values that depend on these slots.
    #[test]
    fn nested_head_pattern_defers_the_tail_field_and_an_erased_ih() {
        for lifted in [false, true] {
            let view = nested_head_pattern_match(lifted, variable(1));
            assert_eq!(classify(&view), Ok(false), "rest is read, the IH is not");
            let cons = &view.branches[1];
            let root = family("main");
            let (body, peeled, outer) = enter_match_branch(
                &cons.method, &cons.constructor, &cons.constructor, false, Vec::new(), false, None, &root,
            )
            .unwrap();
            assert_eq!(peeled, 1);
            assert_eq!(outer.deferred_tail, vec![Some(1), None], "rest, then the erased IH");
            let CheckedCoreBodyTerm::Match(nested) = body else { panic!("the nested split") };
            let reply = &nested.branches[0];
            let (_, peeled, leaf) = enter_match_branch(
                &reply.method, &reply.constructor, &reply.constructor, false, Vec::new(), false,
                Some(&outer), &root,
            )
            .unwrap();
            assert_eq!(peeled, 4);
            assert!(leaf.deferred_tail.is_empty());
            let slots = [0, 1, 2, 3, 4, 5].map(|index| leaf.runtime_index(index));
            // MkReply's a and b take slots 0 and 1, above Cons's head and rest.
            assert_eq!(slots, [None, Some(3), Some(1), Some(0), Some(2), Some(4)]);
        }
    }

    // Source: Architect ruling `evt_1k3jsx3kxh7xs`, answer 2: an IH read
    // through a nested pattern is refused by name in `nested_pattern_ih_use`;
    // deferring a live IH slot through the nested match is a separate design.
    // Transition sentinel: retire it when a work package delivers that design.
    // MEASURED: reading the IH, direct or lifted, in a nested leaf, one or two
    // splits deep, is refused in its own lane; so is a short unread branch of a
    // match another branch makes computational. GAP: the surface cannot write
    // these, so they are built as views.
    #[test]
    fn nested_pattern_ih_use_is_refused_by_name() {
        for lifted in [false, true] {
            let read = nested_head_pattern_match(lifted, variable(0));
            assert_eq!(classify(&read), Err("nested_pattern_ih_use"));
        }

        // Cons (MkReply a b) (Cons c rest): the leaf sees the outer IH, the inner
        // IH, rest and c.
        let second_split = |leaf| {
            let list = family("List");
            let mut cons = constructor_view(&list, "Cons", 0, 2);
            cons.recursive_positions = vec![1];
            let inner = match_view(
                &list,
                0,
                vec![
                    (constructor_view(&list, "Nil", 0, 0), arch_nest_lambda(variable(3))),
                    (cons, (0..4).fold(leaf, |body, _| arch_nest_lambda(body))),
                ],
            );
            let mut view = nested_head_pattern_match(false, variable(0));
            let CheckedCoreBodyTerm::Lambda { body, .. } = &mut view.branches[1].method else {
                unreachable!("the Cons method binds its head")
            };
            let CheckedCoreBodyTerm::Match(reply) = body.as_mut() else {
                unreachable!("and then splits it")
            };
            reply.branches[0].method =
                (0..3).fold(CheckedCoreBodyTerm::Match(inner), |body, _| arch_nest_lambda(body));
            view
        };
        assert_eq!(classify(&second_split(variable(0))), Err("nested_pattern_ih_use"));
        assert_eq!(classify(&second_split(variable(2))), Ok(false), "rest is not the IH");

        let mut sibling = nested_head_pattern_match(false, variable(1));
        let mut wrap = constructor_view(&family("List"), "Wrap", 0, 1);
        wrap.recursive_positions = vec![0];
        sibling.branches.push(checked_core::CheckedCoreMatchBranchView {
            constructor: wrap,
            method: arch_nest_lambda(arch_nest_lambda(variable(0))),
        });
        assert_eq!(classify(&sibling), Err("nested_pattern_ih_use"));
        sibling.branches.remove(1);
        assert_eq!(classify(&sibling), Ok(true), "a full method's IH read still counts");
    }

    // Source: Architect ruling `evt_1k3jsx3kxh7xs`, answer 3: erasure refuses a
    // short IH-bearing case that stops past its own fields or has lifted
    // leaves. Durable invariant. MEASURED: a method may stop at a split of one
    // of its own fields, never at one of its IH binders, and a deferred IH may
    // not be the split's scrutinee. Erasure also refuses a short case that has
    // lifted leaves. GAP: source always splits a field, so these are built as
    // views.
    #[test]
    fn nested_split_on_an_ih_binder_is_refused() {
        let root = family("main");
        let list = family("List");
        // Fork head left right, with IHs for left and right.
        let mut fork = constructor_view(&list, "Fork", 0, 3);
        fork.recursive_positions = vec![1, 2];
        let split = |binders: usize| {
            (0..binders).fold(arch_nest_match_on(0, &list), |body, _| arch_nest_lambda(body))
        };
        let on_list = |method| match_view(&list, 0, vec![(fork.clone(), method)]);
        assert_eq!(classify(&on_list(split(3))), Ok(false), "right is a field");
        assert_eq!(classify(&on_list(split(4))), Err("match_branch_arity_mismatch"));

        let enter = |method: &CheckedCoreBodyTerm, lifted: &[checked_core::CheckedLiftedHostPosition]| {
            enter_match_branch_with_lifted_positions(
                method, &fork, &fork, lifted, false, Vec::new(), false, None, &root,
            )
            .map(|(_, peeled, _)| peeled)
            .map_err(lane)
        };
        assert_eq!(enter(&split(3), &[]), Ok(3));
        assert_eq!(enter(&split(4), &[]), Err("match_branch_arity_mismatch"));
        let leaf = checked_core::CheckedLiftedHostPosition {
            evidence_binder: 2,
            child: 0,
            source_position: 1,
            result_path: Vec::new(),
            child_path: Vec::new(),
            host_match_ordinal: 0,
        };
        assert_eq!(enter(&split(3), &[leaf]), Err("match_branch_arity_mismatch"));

        // The nested MkReply method binds a, b, left, right and the first
        // deferred IH, then splits that IH.
        let reply = family("Reply");
        let nested = match_view(
            &reply,
            0,
            vec![(constructor_view(&reply, "MkReply", 0, 2), split(5))],
        );
        let method = arch_nest_lambda(CheckedCoreBodyTerm::Match(nested));
        assert_eq!(classify(&on_list(method)), Err("nested_pattern_ih_use"));
    }

    fn lane(error: ErasureError) -> &'static str {
        match error {
            ErasureError::ExpressionLowering { lane, .. } => lane,
            other => panic!("expected expression-lowering error, got {other:?}"),
        }
    }

    /// Lower `go a` as the host argument of a formal of `required_arity`, where
    /// `go`'s checked seed lacks the binders `eta`, each erased or not.
    fn partial_member_is_certified(eta: &[bool], required_arity: Option<usize>) -> bool {
        let root = family("go");
        let view = checked_core::CheckedCoreRecursiveCallView {
            checked_node_id: Some(7),
            symbol: root.clone(),
            level_args: Vec::new(),
            group_symbol: root.clone(),
            group_members: vec![root.clone()],
            admission: checked_core::RecursionAdmission::AcceptedStructural,
            scc_index: 0,
            lowerability: checked_core::LowerabilityStatus::Supported,
        };
        let interface = ken_runtime::CheckedAnswerInterfaceV1::new(
            ken_runtime::CHECKED_ANSWER_INTERFACE_V1_HEADER.to_vec(),
        )
        .expect("a canonical header");
        let seed = CheckedRecursiveInvocationSeed {
            call_template_id: 0,
            owner: root.clone(),
            checked_node_id: 7,
            callee: root.clone(),
            level_instantiation: Vec::new(),
            recursion_group: root.clone(),
            scc_index: 0,
            admission: 0,
            arity: 1 + eta.len(),
            eta_erased_parameters: eta.to_vec(),
            local_telescope: Vec::new(),
            result_endpoint: RecursiveResultEndpoint::OwnerRelative(interface),
        };
        let term = CheckedCoreBodyTerm::Application {
            function: Box::new(CheckedCoreBodyTerm::RecursiveDeclarationCall(view)),
            argument: Box::new(variable(0)),
        };
        let body = (0..=eta.len()).fold(variable(0), |body, _| arch_nest_lambda(body));
        // `Type 0 -> .. -> Type 0`: the call reads its callee's signature to
        // learn which formals need a closure, and here none does.
        let mut tags = ["pi", "type", "level_zero"].repeat(1 + eta.len());
        tags.extend(["type", "level_zero"]);
        let checked_type = tags
            .into_iter()
            .flat_map(|tag| [&(tag.len() as u64).to_be_bytes(), tag.as_bytes()].concat())
            .collect();
        let declaration = checked_core::CheckedCoreDeclarationBodyView {
            symbol: root.clone(),
            level_params: Vec::new(),
            checked_type,
            body,
        };
        let mut plans = NativeLoweringPlanCollector::new(None, vec![seed], vec![], vec![]);
        let (_, certified) = lower_host_member_argument(
            &term,
            required_arity,
            &BTreeMap::from([(root.clone(), declaration)]),
            &checked_core::CheckedCoreSemanticInputs::default(),
            &mut vec![root.clone()],
            &root,
            1,
            &spine(),
            None,
            &[],
            Some(&mut plans),
            None,
        )
        .expect("a recursive application lowers whatever it is certified as");
        assert_eq!(plans.consumed_recursive_invocations.len(), 1, "lowered once");
        certified
    }

    // Source: LANG-DATAGRAM-HOST-CLOSURE-PARTIAL-APPLICATION AC-1, bullet 3
    // (the comparison is guarded: eta count 0 with arity 1, and 2 with arity
    // 1, are not certified), and Architect ruling `evt_7kegeefr70tzs`: certify
    // a partial recursive application only when its eta seed count equals the
    // formal's required arity.
    // Durable invariant. MEASURED: a partial recursive application is a
    // certified host argument exactly when it lacks the formal's arity.
    // CLAIMED: an argument the callee would call with another number of
    // operands is never certified. GAP: typing forces the counts to agree, so
    // source cannot reach the unequal rows; they guard the comparison.
    #[test]
    fn partial_member_argument_is_certified_only_at_the_formal_arity() {
        assert!(partial_member_is_certified(&[false], Some(1)));
        assert!(partial_member_is_certified(&[false, false], Some(2)));
        assert!(partial_member_is_certified(&[true, false], Some(2)), "erased binders count");
        assert!(!partial_member_is_certified(&[], Some(1)), "a saturated call is no closure");
        assert!(!partial_member_is_certified(&[false, false], Some(1)), "one operand too few");
        assert!(!partial_member_is_certified(&[true, false], Some(1)), "erased binders count");
        assert!(!partial_member_is_certified(&[false], Some(2)), "one operand too many");
        assert!(!partial_member_is_certified(&[false], None), "no formal asked for a closure");
    }

    /// Lower `inner next` in the body of `outer`, whose only formal is `next`.
    /// `inner` calls its formal with `needed` arguments. `outer` itself calls
    /// `next` with `called` arguments, or else its body is `inner next`. The
    /// variable passed is `argument`, under `binders` binders of `outer`'s body.
    fn passed_on(
        needed: usize,
        called: Option<usize>,
        argument: usize,
        binders: usize,
        spine: Option<&CheckedHostSpineV1>,
    ) -> Result<(), &'static str> {
        let (inner, outer, host_io) = (family("inner"), family("outer"), family("HostIO"));
        let tag = |tag: &str| [&(tag.len() as u64).to_be_bytes(), tag.as_bytes()].concat();
        let data = [tag("type"), tag("level_zero")].concat();
        let host = [
            tag("const"),
            checked_core::canonical_symbol_bytes(&host_io),
            0u64.to_be_bytes().to_vec(),
        ]
        .concat();
        let to = |domain: &[u8], codomain: &[u8]| [&tag("pi"), domain, codomain].concat();
        let apply = |head, arguments: Vec<CheckedCoreBodyTerm>| {
            arguments.into_iter().fold(head, |function, argument| CheckedCoreBodyTerm::Application {
                function: Box::new(function),
                argument: Box::new(argument),
            })
        };
        // A member with one formal, which takes `arity` arguments to `HostIO`.
        let member = |symbol: &StableSymbol, arity: usize, body| {
            let formal = (0..arity).fold(host.clone(), |answer, _| to(&data, &answer));
            let declaration = checked_core::CheckedCoreDeclarationBodyView {
                symbol: symbol.clone(),
                level_params: Vec::new(),
                checked_type: to(&formal, &host),
                body: arch_nest_lambda(body),
            };
            (symbol.clone(), declaration)
        };
        let call = |arity| apply(variable(0), vec![erased(); arity]);
        let passes = |argument| {
            let callee = CheckedCoreBodyTerm::DirectDeclarationCall {
                symbol: inner.clone(),
                level_args: Vec::new(),
            };
            apply(callee, vec![variable(argument)])
        };
        let body = called.map_or_else(|| passes(0), call);
        let declarations = BTreeMap::from([
            member(&inner, needed, call(needed)),
            member(&outer, called.unwrap_or(needed), body),
        ]);
        let semantic = checked_core::CheckedCoreSemanticInputs {
            recursion_metadata: BTreeMap::from([(
                inner.clone(),
                checked_core::RecursionMetadata {
                    group_members: vec![inner.clone()],
                    admission: checked_core::RecursionAdmission::AcceptedStructural,
                    scc_index: 0,
                    lowerability: LowerabilityStatus::Supported,
                },
            )]),
            ..Default::default()
        };
        let mut plans = NativeLoweringPlanCollector::new(None, vec![], vec![], vec![]);
        plans.host_answer_family = Some(host_io);
        let lowered = lower_emitted_member_call(
            &passes(argument), &declarations, &semantic, &mut vec![outer.clone()], &outer,
            1 + binders, None, &[], &mut plans, None, spine,
        )
        .map_err(lane)?;
        let Some(RuntimeExpr::Call { args, .. }) = lowered else {
            panic!("a full call of an emitted member is lowered as a call: {lowered:?}");
        };
        assert!(
            matches!(args.as_slice(), [RuntimeExpr::Var(index)] if *index as usize == argument),
            "{args:?}"
        );
        Ok(())
    }

    // Source: LANG-NATIVE-HOST-CLOSURE-FORMAL-PASSED-ON AC-2.
    // Durable invariant. MEASURED: a caller's own formal is passed on as it is
    // when the callee calls it with the number of arguments that the caller's
    // callers certified, and is refused when the two numbers differ, when the
    // variable is not a formal, and where the call's answer is read as data.
    // CLAIMED: a formal that the callee performs always holds a closure lowered
    // for that call. GAP: typing forces the two numbers to agree, so source
    // cannot reach the unequal rows; they guard the comparison.
    #[test]
    fn a_formal_is_passed_on_only_at_the_arity_it_is_certified_for() {
        let spine = spine();
        let refused = Err("host_answer_member_not_performed");
        assert_eq!(passed_on(1, None, 0, 0, Some(&spine)), Ok(()), "only passed on");
        assert_eq!(passed_on(2, None, 0, 0, Some(&spine)), Ok(()), "two arguments");
        assert_eq!(passed_on(1, Some(1), 0, 0, Some(&spine)), Ok(()), "called by the caller itself");
        assert_eq!(passed_on(1, None, 1, 1, Some(&spine)), Ok(()), "under a binder");
        assert_eq!(passed_on(2, Some(1), 0, 0, Some(&spine)), refused, "one argument too many");
        assert_eq!(passed_on(1, Some(2), 0, 0, Some(&spine)), refused, "one argument too few");
        assert_eq!(passed_on(1, None, 0, 1, Some(&spine)), refused, "bound in the body");
        assert_eq!(passed_on(1, None, 0, 0, None), refused, "read as data");
    }

    // Durable invariant: the fallback has dynamic scope, including on Err.
    // MEASURED: a bad value-route scrutinee returns its lowering error and
    // leaves the prior (distinct or absent) spine in the collector.
    // GAP: this synthetic match exercises restoration, not call admission.
    fn spine_after_erroring_host_fallback_scrutinee(
        prior: Option<CheckedHostSpineV1>,
    ) -> Option<CheckedHostSpineV1> {
        let root = family("main");
        let active = spine();
        let bad_scrutinee = arch_nest_match_on(0, &family("Choice"));
        let mut plans = NativeLoweringPlanCollector::new(None, vec![], vec![], vec![]);
        plans.host_scrutinee_spine = prior;
        let result = lower_checked_host_computation(
            &bad_scrutinee,
            &BTreeMap::new(),
            &checked_core::CheckedCoreSemanticInputs::default(),
            &mut vec![root.clone()],
            &root,
            0,
            &active,
            None,
            &[],
            Some(&mut plans),
            None,
        );
        assert_eq!(
            lane(result.expect_err("the fallback scrutinee has no runtime binder")),
            "unbound_de_bruijn_variable"
        );
        plans.host_scrutinee_spine
    }

    #[test]
    fn erroring_host_fallback_scrutinee_restores_absent_spine() {
        assert!(
            spine_after_erroring_host_fallback_scrutinee(None).is_none(),
            "the temporary spine must not leak when no prior spine was installed"
        );
    }

    #[test]
    fn erroring_host_fallback_scrutinee_restores_present_spine() {
        // A different unit makes every symbol distinguishable from the active
        // spine. Also give the optional and vector fields nonempty values.
        let mut prior = spine_in("px7l-prior");
        prior.bracket_finalizer_constructor = Some(StableSymbol::declaration(
            "px7l-prior",
            &[],
            "BracketFinalizer",
        ));
        prior.io_errors = vec![prior.resource_host_io.clone()];
        let expected = Some(prior);
        assert_eq!(
            spine_after_erroring_host_fallback_scrutinee(expected.clone()),
            expected,
            "the entire prior spine must be restored on scrutinee error"
        );
    }

    #[test]
    fn forced_first_projection_of_an_erased_sigma_field_refuses_before_runtime() {
        // Durable invariant (47 §1, 42 §3.2). MEASURED: forcing a first
        // projection on the very pair whose first slot is absent returns a
        // typed lowering refusal, while second projection is executable.
        // CLAIMED: a malformed view cannot turn an erased field into a
        // missing-name runtime lookup. THE GAP: checked admission must still
        // classify the proof's first projection as erased before this arm.
        let root = family("proof_first_sigma");
        let pair = CheckedCoreBodyTerm::StructuralPair {
            first: Box::new(CheckedCoreBodyTerm::ErasedOmegaSubterm),
            second: Box::new(CheckedCoreBodyTerm::IntegerLiteral { value: 8.into() }),
        };
        let lower = |term: &CheckedCoreBodyTerm| {
            lower_body_term_inner(
                term,
                &BTreeMap::new(),
                &checked_core::CheckedCoreSemanticInputs::default(),
                &mut vec![root.clone()],
                &root,
                0,
                None,
            )
        };
        let first = CheckedCoreBodyTerm::StructuralFirstProjection(Box::new(pair.clone()));
        assert_eq!(
            lane(lower(&first).expect_err("no executable first slot")),
            "non_executable_erased_field_projection"
        );
        let second = CheckedCoreBodyTerm::StructuralSecondProjection(Box::new(pair));
        assert!(matches!(lower(&second).expect("surviving second slot"),
            RuntimeExpr::Project { field, .. } if field == "second"));
    }

    #[test]
    fn runtime_selected_dispatch_is_load_bearing_and_static_decode_stays_exact() {
        let spine = spine();
        let root = family("main");
        let dynamic = CheckedCoreBodyTerm::Variable { de_bruijn_index: 2, checked_node_id: None };
        assert!(matches!(
            select_checked_host_operation(&dynamic, &HostOperationEntry::HostIo, &spine, &root, true).unwrap(),
            CheckedHostOperationSelection::RuntimeSelected
        ));
        assert_eq!(
            lane(select_checked_host_operation(&dynamic, &HostOperationEntry::HostIo, &spine, &root, false).unwrap_err()),
            "host_coproduct_shape"
        );

        let static_read = static_fs_read(&spine);
        let CheckedHostOperationSelection::Static(decoded) =
            select_checked_host_operation(&static_read, &HostOperationEntry::HostIo, &spine, &root, false).unwrap()
        else {
            panic!("visible constructor spine must retain the static path")
        };
        assert_eq!(decoded.operation, ken_host::HostOpV1::FsReadFile);
    }

    fn coproduct_injection(symbol: &StableSymbol, payload: CheckedCoreBodyTerm) -> CheckedCoreBodyTerm {
        let name = symbol.components.last().cloned().unwrap_or_default();
        apply_constructor(
            checked_core::CheckedCoreConstructorView {
                symbol: symbol.clone(),
                ..constructor_view(&family("Coproduct"), &name, 2, 1)
            },
            vec![erased(), erased(), payload],
        )
    }

    fn neutral(index: usize) -> CheckedCoreBodyTerm {
        CheckedCoreBodyTerm::Variable { de_bruijn_index: index, checked_node_id: None }
    }

    // Durable invariant (36 §2.4, 42 §3): a neutral operation under the
    // checked effect-injection wrappers is runtime-selected along the fixed
    // HostIO, ambient and tail topology, and nothing else is. MEASURED: each
    // admitted wrapping selects RuntimeSelected; a foreign constructor keeps
    // its identity refusal and an injection past the tail keeps its refusal.
    // CLAIMED: the runtime eliminator dispatches every admitted term. THE GAP:
    // the payload's runtime value is not inspected here.
    #[test]
    fn wrapped_neutral_operation_is_runtime_selected_along_the_spine_only() {
        let spine = spine();
        let root = family("main");
        let runtime = |term: &CheckedCoreBodyTerm| {
            matches!(
                select_checked_host_operation(term, &HostOperationEntry::HostIo, &spine, &root, true),
                Ok(CheckedHostOperationSelection::RuntimeSelected)
            )
        };

        // (a) The s23 shape: HostIO InR over the ambient operation binder.
        let ambient = coproduct_injection(&spine.in_r, neutral(2));
        // (b) The deepest admitted wrapping: HostIO, ambient, tail.
        let tail = coproduct_injection(
            &spine.in_r,
            coproduct_injection(&spine.in_r, coproduct_injection(&spine.in_l, neutral(0))),
        );
        // (c) A left injection over a neutral operation.
        let left = coproduct_injection(&spine.in_l, neutral(0));
        // P-tail-right: the Entropy arm, HostIO, ambient and tail right.
        let tail_right = coproduct_injection(
            &spine.in_r,
            coproduct_injection(&spine.in_r, coproduct_injection(&spine.in_r, neutral(0))),
        );
        // Observed together, so a guard regression names every admitted shape.
        assert_eq!(
            [runtime(&ambient), runtime(&tail), runtime(&left), runtime(&tail_right)],
            [true, true, true, true],
            "(a) InR (Var 2), (b) InR (InR (InL (Var 0))), (c) InL (Var 0), \
             P-tail-right InR (InR (InR (Var 0))) are runtime-selected"
        );
        assert_eq!(
            lane(select_checked_host_operation(&ambient, &HostOperationEntry::HostIo, &spine, &root, false).unwrap_err()),
            "host_coproduct_shape",
            "InR (Var 2) keeps its static shape refusal when not allowed"
        );

        // (d) A foreign constructor at the ambient layer keeps identity refusal.
        let foreign = StableSymbol::constructor(&family("Foreign"), "Foreign");
        let wrapped_foreign = coproduct_injection(&spine.in_r, coproduct_injection(&foreign, neutral(0)));
        assert_eq!(
            lane(select_checked_host_operation(&wrapped_foreign, &HostOperationEntry::HostIo, &spine, &root, true).unwrap_err()),
            "host_coproduct_identity"
        );

        // (e) An injection past the tail is not admitted.
        let past_tail = coproduct_injection(
            &spine.in_r,
            coproduct_injection(
                &spine.in_r,
                coproduct_injection(&spine.in_r, coproduct_injection(&spine.in_r, neutral(0))),
            ),
        );
        assert!(
            select_checked_host_operation(&past_tail, &HostOperationEntry::HostIo, &spine, &root, true).is_err(),
            "InR (InR (InR (InR (Var 0)))) stays refused"
        );
    }

    // Durable invariant (36 §2.4, 42 §3): the HostIO-entry runtime-selected
    // guard admits exactly the neutral operations reached along the HostIO
    // spine. MEASURED: all seven spine wrappings (bare; InL or InR at the HostIO
    // layer; InR then InL or InR at the ambient layer; InR, InR then InL or InR
    // at the tail layer) select RuntimeSelected, and four off-spine wrappings
    // (past the tail, or a left injection not directly over the operation)
    // refuse. Each shape is named, so dropping or widening one arm names it.
    // CLAIMED: the guard's admitted set is the spine topology. THE GAP:
    // synthetic terms; the payload's runtime value is not inspected here.
    #[test]
    fn every_spine_wrapping_of_a_neutral_operation_is_admitted_and_no_other() {
        let spine = spine();
        let root = family("main");
        let runtime_selected = |term: &CheckedCoreBodyTerm| {
            matches!(
                select_checked_host_operation(term, &HostOperationEntry::HostIo, &spine, &root, true),
                Ok(CheckedHostOperationSelection::RuntimeSelected)
            )
        };
        let accepted = |term: &CheckedCoreBodyTerm| {
            select_checked_host_operation(term, &HostOperationEntry::HostIo, &spine, &root, true).is_ok()
        };
        let inl = |payload| coproduct_injection(&spine.in_l, payload);
        let inr = |payload| coproduct_injection(&spine.in_r, payload);
        let admitted = [
            ("Var", neutral(0)),
            ("InL (Var)", inl(neutral(0))),
            ("InR (Var)", inr(neutral(2))),
            ("InR (InL (Var))", inr(inl(neutral(0)))),
            ("InR (InR (Var))", inr(inr(neutral(1)))),
            ("InR (InR (InL (Var)))", inr(inr(inl(neutral(0))))),
            ("InR (InR (InR (Var)))", inr(inr(inr(neutral(0))))),
        ];
        let not_runtime_selected = admitted
            .iter()
            .filter(|(_, term)| !runtime_selected(term))
            .map(|(shape, _)| *shape)
            .collect::<Vec<_>>();
        assert_eq!(
            not_runtime_selected,
            Vec::<&str>::new(),
            "every spine wrapping of a neutral operation is runtime-selected"
        );
        let off_spine = [
            ("InR (InR (InR (InR (Var))))", inr(inr(inr(inr(neutral(0)))))),
            ("InR (InR (InR (InL (Var))))", inr(inr(inr(inl(neutral(0)))))),
            ("InL (InL (Var))", inl(inl(neutral(0)))),
            ("InL (InR (Var))", inl(inr(neutral(0)))),
        ];
        let accepted_off_spine = off_spine
            .iter()
            .filter(|(_, term)| accepted(term))
            .map(|(shape, _)| *shape)
            .collect::<Vec<_>>();
        assert_eq!(accepted_off_spine, Vec::<&str>::new(), "off-spine wrappings stay refused");
    }

    /// The bare, uninjected FS read inside the fixture's `static_fs_read`.
    fn uninjected_fs_read(spine: &CheckedHostSpineV1) -> CheckedCoreBodyTerm {
        let injected = static_fs_read(spine);
        let (_, args) = constructor_application_spine(&injected)
            .expect("the fixture FS read is a checked InL application");
        (*args.last().expect("InL carries its payload")).clone()
    }

    // Durable invariant (36 §2.4, 42 §3): every non-Console leaf host family
    // enters host decoding at its own leaf. P-leaf-fs, P-leaf-clock and
    // P-leaf-entropy. MEASURED, per family F in {FS, Clock, Entropy}: (1) a
    // Vis whose first argument carries E = F's checked inductive-former bytes
    // has entry Leaf(F); (2) an uninjected admitted F operation decodes under
    // Leaf(F) to its expected host operation. The Console rows are in
    // `leaf_vis_family_enters_host_decode_at_its_own_family`. CLAIMED: the
    // leaf entry covers the whole four-family population. THE GAP: synthetic
    // checked terms; no source program in the WP reaches a non-Console leaf.
    #[test]
    fn non_console_leaf_vis_families_enter_and_decode_at_their_own_leaf() {
        let mut spine = spine();
        let root = family("member");
        let wall_now = constructor_view(&spine.clock_family, "WallNow", 0, 0);
        let random_bytes = constructor_view(&spine.entropy_family, "RandomBytes", 0, 1);
        spine
            .operations
            .insert(wall_now.symbol.clone(), ken_host::HostOpV1::ClockWallNow);
        spine
            .operations
            .insert(random_bytes.symbol.clone(), ken_host::HostOpV1::EntropyRandomBytes);
        let rows = [
            ("P-leaf-fs", spine.fs_family.clone(), uninjected_fs_read(&spine), ken_host::HostOpV1::FsReadFile),
            (
                "P-leaf-clock",
                spine.clock_family.clone(),
                apply_constructor(wall_now, Vec::new()),
                ken_host::HostOpV1::ClockWallNow,
            ),
            (
                "P-leaf-entropy",
                spine.entropy_family.clone(),
                apply_constructor(random_bytes, vec![neutral(0)]),
                ken_host::HostOpV1::EntropyRandomBytes,
            ),
        ];
        // Each row is observed at both steps before asserting, so a regression
        // names every family and step it breaks rather than the first.
        let mut failures = Vec::new();
        for (row, leaf_family, operation, expected) in rows {
            let leaf = HostOperationEntry::Leaf(leaf_family.clone());
            let e = CheckedCoreBodyTerm::ErasedConstructorArgument {
                term: super::selected_host_binder_depth_tests::leaf_family_type_bytes(&leaf_family),
            };
            let continuation = neutral(0);
            match host_operation_entry(&[&e, &operation, &continuation], &spine, &root) {
                Ok(entry) if entry == leaf => {}
                other => failures.push(format!("{row} step 1: E = {leaf_family} gave {other:?}")),
            }
            match decode_checked_host_operation(&operation, &leaf, &spine, &root) {
                Ok(decoded) if decoded.operation == expected => {}
                Ok(decoded) => failures.push(format!("{row} step 2: decoded {:?}", decoded.operation)),
                Err(error) => failures.push(format!("{row} step 2: {error:?}")),
            }
            match select_checked_host_operation(&operation, &leaf, &spine, &root, true) {
                Ok(CheckedHostOperationSelection::Static(selected)) if selected.operation == expected => {}
                Ok(CheckedHostOperationSelection::Static(selected)) => {
                    failures.push(format!("{row} step 2: selected Static {:?}", selected.operation))
                }
                Ok(CheckedHostOperationSelection::RuntimeSelected) => {
                    failures.push(format!("{row} step 2: selected RuntimeSelected"))
                }
                Err(error) => failures.push(format!("{row} step 2: selection {error:?}")),
            }
        }
        assert_eq!(failures, Vec::<String>::new(), "every non-Console leaf family enters and decodes at its own leaf");
    }

    #[test]
    fn computational_ih_and_capture_order_have_independent_opposites() {
        let preserved = BranchBinderRemap::default().enter_match(2, 1, true, Vec::new());
        assert_eq!(preserved.runtime_index(0), Some(0), "IH is live");
        assert_eq!(preserved.runtime_index(1), Some(2), "continuation order");
        assert_eq!(preserved.runtime_index(2), Some(1), "operation order");

        let erased = BranchBinderRemap::default().enter_match(2, 1, false, Vec::new());
        assert_eq!(erased.runtime_index(0), None, "erased-IH mutation flips");
        let root = family("main");
        let mut stack = vec![root.clone()];
        let erased_error = lower_body_term_inner(
            &CheckedCoreBodyTerm::Variable { de_bruijn_index: 0, checked_node_id: None },
            &BTreeMap::new(),
            &checked_core::CheckedCoreSemanticInputs::default(),
            &mut stack,
            &root,
            3,
            Some(&erased),
        )
        .unwrap_err();
        assert_eq!(
            lane(erased_error),
            "erased_induction_hypothesis_reached_runtime"
        );

        let under_lambda = preserved.enter_binding(false);
        assert_eq!(under_lambda.runtime_index(0), Some(0), "lambda parameter");
        assert_eq!(under_lambda.runtime_index(1), Some(1), "captured IH");
        assert_eq!(
            under_lambda.runtime_index(2),
            Some(3),
            "captured continuation"
        );
        assert_eq!(under_lambda.runtime_index(3), Some(2), "captured operation");
        assert_ne!(
            under_lambda.runtime_index(2),
            under_lambda.runtime_index(3),
            "capture-order swap is discriminating"
        );
    }

    #[test]
    fn checked_ih_morphism_preserves_the_plan_ordinal_and_maps_it_to_runtime_four() {
        let mut remap = BranchBinderRemap::default().enter_match(2, 1, true, vec![77]);
        for _ in 0..4 {
            remap = remap.enter_binding(false);
        }
        let (ordinal, morphism) = remap
            .computational_ih_binder_morphism(77)
            .expect("the slot is retained at runtime");
        assert_eq!(ordinal, 0, "the plan authority remains an IH ordinal");
        assert_eq!(morphism.method_argument_count, 2);
        assert_eq!(morphism.method_ih_count, 1);
        assert_eq!(morphism.source_start, 4);
        assert_eq!(morphism.source_binder_index, 4);
        assert_eq!(morphism.runtime_index(ordinal as u64), Some(4));
        assert!(
            remap.computational_ih_binder_morphism(78).is_none(),
            "a different slot must not inherit this morphism"
        );
    }

    #[test]
    fn runtime_selected_response_binder_is_not_shifted_with_its_free_environment() {
        let continuation = RuntimeExpr::Construct {
            constructor: "px7l::ResponseAndOuter".to_string(),
            args: vec![RuntimeExpr::Var(0), RuntimeExpr::Var(1)],
        };
        // ⛔ `RuntimeExpr: PartialEq` is gone (`RT-VALUE-TOTALITY-P2` `D2`): it
        // reached `RuntimeValue::ClosureRef`, so whole-expression equality was
        // ordinary-closure structural equality, which `41 §2.1` denies. The
        // property this control owns is a statement about TWO VAR INDICES, so
        // it is asserted directly — no whole-expression comparison, and
        // deliberately no shared projection helper, which would restore the
        // forbidden capability under a private spelling.
        //
        // Destructuring is itself part of the control: a wrong variant panics
        // loudly rather than comparing as unequal.
        let var_args = |expr: RuntimeExpr| -> Vec<u32> {
            let RuntimeExpr::Construct { constructor, args } = expr else {
                panic!("shift_runtime_vars did not return a Construct");
            };
            assert_eq!(constructor, "px7l::ResponseAndOuter");
            args.into_iter()
                .map(|arg| match arg {
                    RuntimeExpr::Var(index) => index,
                    other => panic!("expected a Var argument, got {other:?}"),
                })
                .collect()
        };

        // The accepted cutoff: the response binder stays bound at 0, and only
        // the free environment variable shifts 1 -> 4.
        assert_eq!(
            var_args(shift_runtime_vars(continuation.clone(), 3, 1)),
            vec![0, 4],
            "response Var(0) stays bound while only the free environment shifts"
        );

        // ⚠ The rejected cutoff-0 mutation, asserted by its EXACT result rather
        // than by mere inequality. `assert_ne!` on whole expressions also passed
        // if some unrelated field moved; pinning `[3, 4]` says precisely what
        // goes wrong — the live response binder is dragged from 0 to 3.
        assert_eq!(
            var_args(shift_runtime_vars(continuation, 3, 0)),
            vec![3, 4],
            "the rejected cutoff-0 mutation moves the live response binder"
        );
    }

    #[test]
    fn checked_host_identity_failures_remain_specific_and_closed() {
        let root = family("main");

        let mut unknown = spine();
        unknown.operations.clear();
        assert_eq!(
            lane(
                decode_checked_host_operation(&static_fs_read(&unknown), &HostOperationEntry::HostIo, &unknown, &root)
                    .unwrap_err()
            ),
            "unknown_host_operation_identity"
        );

        let wrong_family = spine();
        assert_eq!(
            lane(
                decode_checked_host_operation(
                    &static_fs_read_with_leaf_family(&wrong_family, &wrong_family.console_family,),
                    &HostOperationEntry::HostIo,
                    &wrong_family,
                    &root,
                )
                .unwrap_err(),
            ),
            "host_operation_family_identity"
        );

        let malformed = spine();
        assert_eq!(
            lane(
                decode_checked_host_operation(
                    &CheckedCoreBodyTerm::Variable { de_bruijn_index: 7, checked_node_id: None },
                    &HostOperationEntry::HostIo,
                    &malformed,
                    &root,
                )
                .unwrap_err(),
            ),
            "host_coproduct_shape"
        );
    }

}

#[cfg(test)]
mod d1b_role_b_decoder_alignment {
    use super::*;

    /// A symbol whose spelling names the field it was placed in.
    fn sentinel(field: &str) -> StableSymbol {
        StableSymbol::declaration("roundtrip", &[], field)
    }

    /// `RT-DYNAMIC-ARM-SCALAR-MERGE` `D1b-role-b` — the decoder reads every
    /// field into the field the encoder wrote it from.
    ///
    /// **Why this exists.** The wire format is positional and the two orders are
    /// written by hand in different crates: the encoder's array in
    /// `compiler_driver`, the decoder's list in `ken_runtime`'s macro. A
    /// misalignment binds each role to its neighbour's symbol and still produces
    /// a structurally perfect record.
    ///
    /// Control 2 cannot see that for most roles. It checks the Nat pair exactly,
    /// and erasure's validation would reject a misaligned Nat on arity or
    /// family — but two roles of the same shape (`read_some`/`read_eof`, two IO
    /// errors) would swap invisibly. Here each field carries a sentinel naming
    /// itself, so any permutation is caught by name.
    #[test]
    fn every_role_decodes_into_the_field_it_was_encoded_from() {
        let spine = CheckedHostSpineV1 {
            host_io: sentinel("host_io"),
            ret: sentinel("ret"),
            vis: sentinel("vis"),
            in_l: sentinel("in_l"),
            in_r: sentinel("in_r"),
            fs_family: sentinel("fs_family"),
            console_family: sentinel("console_family"),
            clock_family: sentinel("clock_family"),
            entropy_family: sentinel("entropy_family"),
            capability: sentinel("capability"),
            result_err: sentinel("result_err"),
            result_ok: sentinel("result_ok"),
            option_some: sentinel("option_some"),
            option_none: sentinel("option_none"),
            file_error: sentinel("file_error"),
            file_operation_read: sentinel("file_operation_read"),
            file_operation_write: sentinel("file_operation_write"),
            file_operation_change_mode: sentinel("file_operation_change_mode"),
            resource_host_io: sentinel("resource_host_io"),
            resource_closed: sentinel("resource_closed"),
            resource_malformed: sentinel("resource_malformed"),
            resource_right_not_held: sentinel("resource_right_not_held"),
            resource_release_failed: sentinel("resource_release_failed"),
            resource_kind_mismatch: sentinel("resource_kind_mismatch"),
            resource_buffer_limit: sentinel("resource_buffer_limit"),
            resource_allocation_failed: sentinel("resource_allocation_failed"),
            resource_invalid_offset: sentinel("resource_invalid_offset"),
            resource_invalid_bounds: sentinel("resource_invalid_bounds"),
            resource_no_progress: sentinel("resource_no_progress"),
            resource_trace_identity: sentinel("resource_trace_identity"),
            nat_zero: sentinel("nat_zero"),
            nat_suc: sentinel("nat_suc"),
            private_buffer_span: sentinel("private_buffer_span"),
            private_transfer_count: sentinel("private_transfer_count"),
            read_some: sentinel("read_some"),
            read_eof: sentinel("read_eof"),
            wrote: sentinel("wrote"),
            mk_instant: sentinel("mk_instant"),
            mk_monotonic_instant: sentinel("mk_monotonic_instant"),
            mk_deadline: sentinel("mk_deadline"),
            read_chunk: sentinel("read_chunk"),
            read_result_eof: sentinel("read_result_eof"),
            unit: sentinel("unit"),
            bool_false: sentinel("bool_false"),
            bool_true: sentinel("bool_true"),
            file_operation_append: sentinel("file_operation_append"),
            file_operation_metadata: sentinel("file_operation_metadata"),
            file_metadata: sentinel("file_metadata"),
            file_kind_file: sentinel("file_kind_file"),
            file_kind_directory: sentinel("file_kind_directory"),
            file_kind_symlink: sentinel("file_kind_symlink"),
            file_kind_other: sentinel("file_kind_other"),
            file_kind_fifo: sentinel("file_kind_fifo"),
            file_kind_socket: sentinel("file_kind_socket"),
            file_kind_block_device: sentinel("file_kind_block_device"),
            file_kind_char_device: sentinel("file_kind_char_device"),
            file_operation_rename: sentinel("file_operation_rename"),
            file_operation_read_directory: sentinel("file_operation_read_directory"),
            file_operation_create_directory: sentinel("file_operation_create_directory"),
            file_operation_remove_file: sentinel("file_operation_remove_file"),
            file_operation_remove_directory: sentinel("file_operation_remove_directory"),
            dir_entry: sentinel("dir_entry"),
            directory_entries: sentinel("directory_entries"),
            directory_end: sentinel("directory_end"),
            resource_mapping_limit: sentinel("resource_mapping_limit"),
            px10_exit_symbols: [0, 1].map(|i| sentinel(&format!("px10_exit_{i}"))),
            resource_kind_symbols: std::array::from_fn(|i| sentinel(&format!("resource_kind_{i}"))),
            px11_address_symbols: [0, 1, 2].map(|i| sentinel(&format!("px11_address_{i}"))),
            px11_datagram_symbols: std::array::from_fn(|i| sentinel(&format!("px11_datagram_{i}"))),
            px12_readiness_symbols: std::array::from_fn(|i| sentinel(&format!("px12_readiness_{i}"))),
            px12_nonblocking_symbols: std::array::from_fn(|i| sentinel(&format!("px12_nonblocking_{i}"))),
            px12_signal_symbols: std::array::from_fn(|i| sentinel(&format!("px12_signal_{i}"))),
            utf8_invalid: sentinel("utf8_invalid"),
            file_operation_read_link: sentinel("file_operation_read_link"),
            system_names: sentinel("system_names"),
            system_processors: sentinel("system_processors"),
            process_identity: sentinel("process_identity"),
            file_operation_create_symbolic_link: sentinel("file_operation_create_symbolic_link"),
            file_operation_create_hard_link: sentinel("file_operation_create_hard_link"),
            file_operation_set_times: sentinel("file_operation_set_times"),
            file_operation_change_owner: sentinel("file_operation_change_owner"),
            user_account: sentinel("user_account"),
            group_account: sentinel("group_account"),
            private_directory_grant: sentinel("private_directory_grant"),
            process_take_pipe_write_constructor: sentinel("take_stdin"),
            io_errors: (0..13)
                .map(|i| sentinel(&format!("io_error_{i}")))
                .collect(),
            bracket_finalizer_constructor: None,
            operations: [(sentinel("operation_zero"), ken_host::HostOpV1::ConsoleRead)]
                .into_iter()
                .collect(),
        };
        let record = CheckedRuntimeSymbolsV1 {
            spine,
            process_input: sentinel("process_input"),
            list_nil: sentinel("list_nil"),
            list_cons: sentinel("list_cons"),
            prod: sentinel("prod"),
            exit_success: sentinel("exit_success"),
            exit_failure: sentinel("exit_failure"),
        };

        let bytes = crate::compiler_driver::canonical_checked_runtime_symbols_v1_bytes(&record);
        let decoded = decode_checked_runtime_symbols_v1(&bytes)
            .expect("a record this encoder produced must decode");

        let spine = &decoded.spine;
        let pairs: Vec<(&str, &str)> = vec![
            (spine.ret.as_str(), "ret"),
            (spine.vis.as_str(), "vis"),
            (spine.in_l.as_str(), "in_l"),
            (spine.in_r.as_str(), "in_r"),
            (spine.fs_family.as_str(), "fs_family"),
            (spine.console_family.as_str(), "console_family"),
            (spine.clock_family.as_str(), "clock_family"),
            (spine.entropy_family.as_str(), "entropy_family"),
            (spine.capability.as_str(), "capability"),
            (spine.result_err.as_str(), "result_err"),
            (spine.result_ok.as_str(), "result_ok"),
            (spine.option_some.as_str(), "option_some"),
            (spine.option_none.as_str(), "option_none"),
            (spine.file_error.as_str(), "file_error"),
            (spine.file_operation_read.as_str(), "file_operation_read"),
            (spine.file_operation_write.as_str(), "file_operation_write"),
            (
                spine.file_operation_change_mode.as_str(),
                "file_operation_change_mode",
            ),
            (spine.resource_host_io.as_str(), "resource_host_io"),
            (spine.resource_closed.as_str(), "resource_closed"),
            (spine.resource_malformed.as_str(), "resource_malformed"),
            (
                spine.resource_right_not_held.as_str(),
                "resource_right_not_held",
            ),
            (
                spine.resource_release_failed.as_str(),
                "resource_release_failed",
            ),
            (
                spine.resource_kind_mismatch.as_str(),
                "resource_kind_mismatch",
            ),
            (
                spine.resource_buffer_limit.as_str(),
                "resource_buffer_limit",
            ),
            (
                spine.resource_allocation_failed.as_str(),
                "resource_allocation_failed",
            ),
            (
                spine.resource_invalid_offset.as_str(),
                "resource_invalid_offset",
            ),
            (
                spine.resource_invalid_bounds.as_str(),
                "resource_invalid_bounds",
            ),
            (spine.resource_no_progress.as_str(), "resource_no_progress"),
            (
                spine.resource_trace_identity.as_str(),
                "resource_trace_identity",
            ),
            (spine.nat_zero.as_str(), "nat_zero"),
            (spine.nat_suc.as_str(), "nat_suc"),
            (spine.private_buffer_span.as_str(), "private_buffer_span"),
            (
                spine.private_transfer_count.as_str(),
                "private_transfer_count",
            ),
            (spine.read_some.as_str(), "read_some"),
            (spine.read_eof.as_str(), "read_eof"),
            (spine.wrote.as_str(), "wrote"),
            (spine.mk_instant.as_str(), "mk_instant"),
            (spine.mk_monotonic_instant.as_str(), "mk_monotonic_instant"),
            (spine.mk_deadline.as_str(), "mk_deadline"),
            (spine.read_chunk.as_str(), "read_chunk"),
            (spine.read_result_eof.as_str(), "read_result_eof"),
            (spine.unit.as_str(), "unit"),
            (spine.bool_false.as_str(), "bool_false"),
            (spine.bool_true.as_str(), "bool_true"),
            (
                spine.file_operation_append.as_str(),
                "file_operation_append",
            ),
            (
                spine.file_operation_metadata.as_str(),
                "file_operation_metadata",
            ),
            (spine.file_metadata.as_str(), "file_metadata"),
            (spine.file_kind_file.as_str(), "file_kind_file"),
            (spine.file_kind_directory.as_str(), "file_kind_directory"),
            (spine.file_kind_symlink.as_str(), "file_kind_symlink"),
            (spine.file_kind_other.as_str(), "file_kind_other"),
            (spine.file_kind_fifo.as_str(), "file_kind_fifo"),
            (spine.file_kind_socket.as_str(), "file_kind_socket"),
            (
                spine.file_kind_block_device.as_str(),
                "file_kind_block_device",
            ),
            (
                spine.file_kind_char_device.as_str(),
                "file_kind_char_device",
            ),
            (
                spine.file_operation_rename.as_str(),
                "file_operation_rename",
            ),
            (
                spine.file_operation_read_directory.as_str(),
                "file_operation_read_directory",
            ),
            (
                spine.file_operation_create_directory.as_str(),
                "file_operation_create_directory",
            ),
            (
                spine.file_operation_remove_file.as_str(),
                "file_operation_remove_file",
            ),
            (
                spine.file_operation_remove_directory.as_str(),
                "file_operation_remove_directory",
            ),
            (spine.dir_entry.as_str(), "dir_entry"),
            (
                spine.resource_mapping_limit.as_str(),
                "resource_mapping_limit",
            ),
            (spine.utf8_invalid.as_str(), "utf8_invalid"),
            (
                spine.file_operation_read_link.as_str(),
                "file_operation_read_link",
            ),
            (spine.system_names.as_str(), "system_names"),
            (spine.system_processors.as_str(), "system_processors"),
            (spine.process_identity.as_str(), "process_identity"),
            (
                spine.file_operation_create_symbolic_link.as_str(),
                "file_operation_create_symbolic_link",
            ),
            (
                spine.file_operation_create_hard_link.as_str(),
                "file_operation_create_hard_link",
            ),
            (
                spine.file_operation_set_times.as_str(),
                "file_operation_set_times",
            ),
            (
                spine.file_operation_change_owner.as_str(),
                "file_operation_change_owner",
            ),
            (spine.user_account.as_str(), "user_account"),
            (spine.group_account.as_str(), "group_account"),
            (
                spine.private_directory_grant.as_str(),
                "private_directory_grant",
            ),
        ];
        for (decoded_symbol, field) in pairs {
            assert_eq!(
                decoded_symbol,
                sentinel(field).to_string(),
                "field {field} decoded to {decoded_symbol}, which is another field's sentinel \
                 -- the encoder's order and this decoder's order have drifted apart"
            );
        }
        for (index, symbol) in spine.resource_kind_symbols.iter().enumerate() {
            assert_eq!(*symbol, sentinel(&format!("resource_kind_{index}")).to_string());
        }
        for (index, symbol) in spine.io_errors.iter().enumerate() {
            assert_eq!(*symbol, sentinel(&format!("io_error_{index}")).to_string());
        }
        assert_eq!(
            spine.operations,
            vec![(
                sentinel("operation_zero").to_string(),
                ken_host::HostOpV1::ConsoleRead as u16,
            )],
            "the operation tag or its symbol did not survive the round trip"
        );
        for (field, symbol) in [
            ("process_input", &decoded.process_input),
            ("list_nil", &decoded.list_nil),
            ("list_cons", &decoded.list_cons),
            ("prod", &decoded.prod),
            ("exit_success", &decoded.exit_success),
            ("exit_failure", &decoded.exit_failure),
        ] {
            assert_eq!(
                *symbol,
                sentinel(field).to_string(),
                "field {field} misaligned"
            );
        }
    }
}
