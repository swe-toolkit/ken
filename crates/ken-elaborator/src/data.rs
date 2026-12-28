//! Inductive type declaration elaboration (`34 §1`, `14 §8`).
//!
//! `elab_data_decl` translates a resolved `data D p₁…pₙ = C₁ τ… | …`
//! declaration into a kernel `InductiveSpec`, calls `declare_inductive`,
//! and registers the type former + all constructors in `globals`.
//!
//! ## De Bruijn conventions
//! - The kernel stores ctor arg types in context `[Δ_p]` (params innermost-first):
//!   `Var(0)` = last param, `Var(m-1)` = first param.
//! - The resolver has params in scope left-to-right: pushing them in order
//!   gives last_param at `Var(0)`, first_param at `Var(m-1)` — same convention.
//! - Ctor arg `j` is in context `[Δ_p, arg₀…argⱼ₋₁]`; raw kernel storage uses
//!   context `[Δ_p]` only, so arg `j` is weakened by `j` before being stored.

use std::collections::{HashMap, HashSet};

use ken_kernel::subst::weaken;
use ken_kernel::{
    declare_inductive, declare_inductive_try, infer, level_eq, whnf, Context, CtorSpec, Decl,
    GlobalEnv, GlobalId, InductiveSpec, KernelError, Level, Term,
};

use crate::error::{ElabError, Span};
use crate::resolve::{RCtorDecl, RExplicitCtorDecl, RTelescopeEntry, RType};

/// Elaborate `data D p₁…pₙ = C₁ τ… | …` (`34 §1`).
///
/// Registers D (the type former) and every constructor Cₖ in `globals`.
/// Returns the `GlobalId` of the type former.
/// An explicitly supplied type is checked by the shared surface elaborator
/// under a provisional family and then checked again by the kernel on final
/// inductive admission. The independent structural converter is retained only
/// for declarations with no refinement-bearing positions.
pub(crate) struct CheckedInductiveTypes {
    pub params: Vec<Term>,
    pub indices: Vec<Term>,
    pub fields: Vec<Vec<Term>>,
    pub results: Vec<Option<Term>>,
}

pub(crate) fn elab_data_decl(
    env: &mut GlobalEnv,
    globals: &mut HashMap<String, GlobalId>,
    ctor_decl_spans: &mut HashMap<String, Span>,
    d_name: &str,
    type_params: &[String],
    ctors: &[RCtorDecl],
    span: &Span,
) -> Result<GlobalId, ElabError> {
    elab_data_decl_with_field_types(
        env, globals, ctor_decl_spans, d_name, type_params, ctors, None, span,
    )
}

/// Checked field terms are already scoped to `[Δp, args<j]`. The ordinary
/// structural route has no such terms and retains its original weakening.
#[allow(clippy::too_many_arguments)]
pub(crate) fn elab_data_decl_with_field_types(
    env: &mut GlobalEnv,
    globals: &mut HashMap<String, GlobalId>,
    ctor_decl_spans: &mut HashMap<String, Span>,
    d_name: &str,
    type_params: &[String],
    ctors: &[RCtorDecl],
    field_types: Option<&[Vec<Term>]>,
    span: &Span,
) -> Result<GlobalId, ElabError> {
    if field_types.is_some_and(|types| {
        types.len() != ctors.len()
            || types.iter().zip(ctors).any(|(types, ctor)| types.len() != ctor.args.len())
    }) {
        return Err(ElabError::Internal("constructor field type count disagrees with declaration".into()));
    }
    let m = type_params.len();

    // Snapshot globals + inductive-id set BEFORE the `declare_inductive` closure borrows `env`.
    let global_info: HashMap<String, GlobalId> = globals.clone();
    let (ind_id_set, ctor_id_set) = types_and_constructors(env, globals);

    // Params: m params each of type `Type 0` (left-to-right, innermost-last in the Π-chain).
    let params: Vec<Term> = (0..m).map(|_| Term::ty(Level::Zero)).collect();

    // Clone ctors so the closure can take ownership.
    let ctors_owned = ctors.to_vec();
    let d_name_owned = d_name.to_string();
    let d_id = declare_inductive_try(env, |d_id| {
        build_legacy_inductive_spec(
            d_id,
            &d_name_owned,
            &params,
            &ctors_owned,
            &global_info,
            &ind_id_set,
            &ctor_id_set,
            field_types,
        )
    })
    .map_err(|error| {
        translate_legacy_kernel_error(
            env,
            error,
            d_name,
            &params,
            ctors,
            &global_info,
            &ind_id_set,
            &ctor_id_set,
            span,
        )
    })??;

    // Register the type former.
    globals.insert(d_name.to_string(), d_id);

    // Register constructors in declaration order.
    // `env.inductive` is available again now that `declare_inductive` returned.
    let ctor_ids: Vec<GlobalId> = env
        .inductive(d_id)
        .ok_or_else(|| ElabError::Internal("inductive not found after declare".into()))?
        .constructors
        .iter()
        .map(|c| c.id)
        .collect();

    let own_ctor_ids: HashSet<GlobalId> = ctor_ids.iter().copied().collect();
    for (i, c) in ctors.iter().enumerate() {
        guard_constructor_spelling(env, globals, ctor_decl_spans, &own_ctor_ids, &c.name, &c.span)?;
        globals.insert(c.name.clone(), ctor_ids[i]);
        ctor_decl_spans.insert(c.name.clone(), c.span.clone());
    }

    Ok(d_id)
}

/// Reject a constructor spelling already bound to a constructor of a *different*
/// inductive family, at declaration time, naming both sites
/// (`LANG-CONSTRUCTOR-NAMESPACE-SHADOWING-GUARD`). The constructor namespace is
/// flat: an unguarded insert would silently shadow the earlier binding and
/// surface downstream as an unrelated `TypeMismatch`. Bindings that are not
/// constructors (a type former, a def) or that belong to the family being
/// declared (`own_ctor_ids`) are left to the normal insert.
fn guard_constructor_spelling(
    env: &GlobalEnv,
    globals: &HashMap<String, GlobalId>,
    ctor_decl_spans: &HashMap<String, Span>,
    own_ctor_ids: &HashSet<GlobalId>,
    name: &str,
    span: &Span,
) -> Result<(), ElabError> {
    if let Some(&existing_id) = globals.get(name) {
        if env.constructor(existing_id).is_some() && !own_ctor_ids.contains(&existing_id) {
            return Err(ElabError::DuplicateConstructorSpelling {
                name: name.to_string(),
                first_span: ctor_decl_spans.get(name).cloned().unwrap_or_else(Span::zero),
                second_span: span.clone(),
            });
        }
    }
    Ok(())
}

/// The named data types and the named constructors. This goes through what is
/// declared and does not ask about each name: most names of a program have no
/// part in the new type, and the environment notes a question about one that was
/// left out (`GlobalEnv::leave_out`).
fn types_and_constructors(
    env: &GlobalEnv,
    globals: &HashMap<String, GlobalId>,
) -> (HashSet<GlobalId>, HashSet<GlobalId>) {
    let named: HashSet<GlobalId> = globals.values().copied().collect();
    let families = env.decls().filter_map(|decl| match decl {
        Decl::Inductive(family) => Some(family),
        _ => None,
    });
    let (mut types, mut constructors) = (HashSet::new(), HashSet::new());
    for family in families {
        types.extend([family.id].into_iter().filter(|id| named.contains(id)));
        let own = family.constructors.iter().map(|constructor| constructor.id);
        constructors.extend(own.filter(|id| named.contains(id)));
    }
    (types, constructors)
}

fn build_legacy_inductive_spec(
    d_id: GlobalId,
    d_name: &str,
    params: &[Term],
    ctors: &[RCtorDecl],
    globals: &HashMap<String, GlobalId>,
    ind_ids: &HashSet<GlobalId>,
    ctor_ids: &HashSet<GlobalId>,
    field_types: Option<&[Vec<Term>]>,
) -> Result<InductiveSpec, ElabError> {
    let constructors = ctors
        .iter()
        .enumerate()
        .map(|(i, ctor)| {
            let args = ctor
                .args
                .iter()
                .enumerate()
                .map(|(j, rty)| {
                    if let Some(types) = field_types {
                        return Ok(types[i][j].clone());
                    }
                    // The resolved legacy type is based in [Δ_p]. Argument j
                    // is checked in [Δ_p, arg₀…argⱼ₋₁], so weaken it by j.
                    rtype_to_kernel_checked(rty, d_name, d_id, globals, ind_ids, ctor_ids)
                        .map(|raw| weaken(&raw, j as i64))
                })
                .collect::<Result<Vec<_>, _>>()?;
            Ok(CtorSpec {
                args,
                target_indices: vec![],
            })
        })
        .collect::<Result<Vec<_>, _>>()?;

    Ok(InductiveSpec {
        level_params: vec![],
        params: params.to_vec(),
        indices: vec![],
        level: Level::Zero,
        constructors,
    })
}

/// Elaborate `data D (Δp) : (Δi) -> Type where { C : (Δk) -> D Δp t̄ }`
/// (`34 §2`, `39 §2.2`) through the same kernel inductive-family admission path
/// used by legacy simple data.
pub(crate) fn elab_explicit_data_decl(
    env: &mut GlobalEnv,
    globals: &mut HashMap<String, GlobalId>,
    ctor_decl_spans: &mut HashMap<String, Span>,
    d_name: &str,
    params: &[RTelescopeEntry],
    indices: &[RTelescopeEntry],
    level: Option<u32>,
    ctors: &[RExplicitCtorDecl],
    span: &Span,
) -> Result<GlobalId, ElabError> {
    elab_explicit_data_decl_with_types(
        env, globals, ctor_decl_spans, d_name, params, indices, level, ctors, None, span,
    )
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn elab_explicit_data_decl_with_types(
    env: &mut GlobalEnv,
    globals: &mut HashMap<String, GlobalId>,
    ctor_decl_spans: &mut HashMap<String, Span>,
    d_name: &str,
    params: &[RTelescopeEntry],
    indices: &[RTelescopeEntry],
    level: Option<u32>,
    ctors: &[RExplicitCtorDecl],
    checked: Option<&CheckedInductiveTypes>,
    span: &Span,
) -> Result<GlobalId, ElabError> {
    let m = params.len();
    if checked.is_some_and(|types| {
        types.params.len() != params.len()
            || types.indices.len() != indices.len()
            || types.fields.len() != ctors.len()
            || types.results.len() != ctors.len()
            || types.fields.iter().zip(ctors).any(|(fields, ctor)| fields.len() != ctor.args.len())
            || types.results.iter().zip(ctors).any(|(result, ctor)| result.is_some() != ctor.result.is_some())
    }) {
        return Err(ElabError::Internal("checked inductive telescope disagrees with declaration".into()));
    }

    let global_info: HashMap<String, GlobalId> = globals.clone();
    let (ind_id_set, ctor_id_set) = types_and_constructors(env, globals);

    let param_terms = params
        .iter()
        .map(|p| {
            rtype_to_kernel_checked(
                &p.ty,
                d_name,
                GlobalId(u32::MAX),
                &global_info,
                &ind_id_set,
                &ctor_id_set,
            )
        })
        .collect::<Result<Vec<_>, _>>()?;
    let index_terms = indices
        .iter()
        .map(|i| {
            rtype_to_kernel_checked(
                &i.ty,
                d_name,
                GlobalId(u32::MAX),
                &global_info,
                &ind_id_set,
                &ctor_id_set,
            )
        })
        .collect::<Result<Vec<_>, _>>()?;
    let param_terms = checked.map_or(param_terms, |types| types.params.clone());
    let index_terms = checked.map_or(index_terms, |types| types.indices.clone());
    let level = level.map(level_from_nat).unwrap_or(Level::Zero);
    let ctors_owned = ctors.to_vec();
    let d_name_owned = d_name.to_string();
    let d_id = declare_inductive_try(env, |d_id| {
        build_explicit_inductive_spec(
            d_id,
            &d_name_owned,
            m,
            indices.len(),
            &param_terms,
            &index_terms,
            level.clone(),
            &ctors_owned,
            &global_info,
            &ind_id_set,
            &ctor_id_set,
            checked,
        )
    })
    .map_err(|error| {
        translate_explicit_kernel_error(
            env,
            error,
            d_name,
            &param_terms,
            &index_terms,
            &level,
            ctors,
            &global_info,
            &ind_id_set,
            &ctor_id_set,
            span,
        )
    })??;

    globals.insert(d_name.to_string(), d_id);

    let ctor_ids: Vec<GlobalId> = env
        .inductive(d_id)
        .ok_or_else(|| ElabError::Internal("inductive not found after declare".into()))?
        .constructors
        .iter()
        .map(|c| c.id)
        .collect();

    let own_ctor_ids: HashSet<GlobalId> = ctor_ids.iter().copied().collect();
    for (i, c) in ctors.iter().enumerate() {
        guard_constructor_spelling(env, globals, ctor_decl_spans, &own_ctor_ids, &c.name, &c.span)?;
        globals.insert(c.name.clone(), ctor_ids[i]);
        ctor_decl_spans.insert(c.name.clone(), c.span.clone());
    }

    Ok(d_id)
}

#[allow(clippy::too_many_arguments)]
fn build_explicit_inductive_spec(
    d_id: GlobalId,
    d_name: &str,
    param_count: usize,
    index_count: usize,
    params: &[Term],
    indices: &[Term],
    level: Level,
    ctors: &[RExplicitCtorDecl],
    globals: &HashMap<String, GlobalId>,
    ind_ids: &HashSet<GlobalId>,
    ctor_ids: &HashSet<GlobalId>,
    checked: Option<&CheckedInductiveTypes>,
) -> Result<InductiveSpec, ElabError> {
    let constructors = ctors
        .iter()
        .enumerate()
        .map(|(i, c)| {
            let args = if let Some(checked) = checked {
                checked.fields[i].clone()
            } else {
                c.args.iter().map(|arg| {
                    rtype_to_kernel_checked(&arg.ty, d_name, d_id, globals, ind_ids, ctor_ids)
                }).collect::<Result<Vec<_>, _>>()?
            };

            let target_indices = match &c.result {
                Some(result) => {
                    let result_term = if let Some(checked) = checked {
                        checked.results[i].as_ref().expect("checked result count validated").clone()
                    } else {
                        rtype_to_kernel_checked(result, d_name, d_id, globals, ind_ids, ctor_ids)?
                    };
                    validate_ctor_result_target(
                        &result_term,
                        d_id,
                        d_name,
                        param_count,
                        index_count,
                        &args,
                        c,
                    )?
                }
                None => {
                    if index_count == 0 {
                        vec![]
                    } else {
                        return Err(bad_ctor_target(
                            c,
                            d_name,
                            "simple constructor sugar cannot target an indexed family",
                        ));
                    }
                }
            };

            Ok(CtorSpec {
                args,
                target_indices,
            })
        })
        .collect::<Result<Vec<_>, _>>()?;

    Ok(InductiveSpec {
        level_params: vec![],
        params: params.to_vec(),
        indices: indices.to_vec(),
        level,
        constructors,
    })
}

fn validate_ctor_result_target(
    result: &Term,
    d_id: GlobalId,
    d_name: &str,
    param_count: usize,
    index_count: usize,
    ctor_args: &[Term],
    ctor: &RExplicitCtorDecl,
) -> Result<Vec<Term>, ElabError> {
    let (head, args) = peel_app(result);
    match head {
        Term::IndFormer { id, .. } if id == d_id => {}
        _ => {
            return Err(bad_ctor_target(
                ctor,
                d_name,
                "result target does not expose the declared family head",
            ))
        }
    }

    let expected_args = param_count + index_count;
    if args.len() != expected_args {
        return Err(bad_ctor_target(
            ctor,
            d_name,
            "result target has the wrong number of parameters or indices",
        ));
    }

    let ctor_arg_count = ctor_args.len();
    for j in 0..param_count {
        let expected = Term::var(ctor_arg_count + param_count - 1 - j);
        if args[j] != expected {
            return Err(bad_ctor_target(
                ctor,
                d_name,
                "result target changes a data-head parameter",
            ));
        }
    }

    Ok(args[param_count..].to_vec())
}

fn bad_ctor_target(ctor: &RExplicitCtorDecl, d_name: &str, reason: &str) -> ElabError {
    ElabError::TypeMismatch {
        span: ctor.span.clone(),
        reason: format!(
            "bad constructor result target for '{}': expected family head '{}'; {}",
            ctor.name, d_name, reason
        ),
    }
}

fn peel_app(term: &Term) -> (Term, Vec<Term>) {
    let mut head = term.clone();
    let mut args = Vec::new();
    while let Term::App(f, a) = head {
        args.push(*a);
        head = *f;
    }
    args.reverse();
    (head, args)
}

fn level_from_nat(n: u32) -> Level {
    let mut level = Level::Zero;
    for _ in 0..n {
        level = Level::Suc(Box::new(level));
    }
    level
}

#[derive(Clone)]
struct UniverseArgument {
    constructor: String,
    name: Option<String>,
    index: usize,
    span: Span,
}

#[allow(clippy::too_many_arguments)]
fn translate_legacy_kernel_error(
    env: &GlobalEnv,
    error: KernelError,
    d_name: &str,
    params: &[Term],
    ctors: &[RCtorDecl],
    globals: &HashMap<String, GlobalId>,
    ind_ids: &HashSet<GlobalId>,
    ctor_ids: &HashSet<GlobalId>,
    decl_span: &Span,
) -> ElabError {
    match error {
        KernelError::ConstructorUniverseViolation { argument, family } => {
            let located = locate_legacy_universe_argument(
                env, d_name, params, ctors, globals, ind_ids, ctor_ids, &argument,
            );
            surface_universe_error(d_name, located, argument, family, decl_span)
        }
        error => ElabError::KernelRejected {
            error,
            span: decl_span.clone(),
        },
    }
}

#[allow(clippy::too_many_arguments)]
fn translate_explicit_kernel_error(
    env: &GlobalEnv,
    error: KernelError,
    d_name: &str,
    params: &[Term],
    indices: &[Term],
    family_level: &Level,
    ctors: &[RExplicitCtorDecl],
    globals: &HashMap<String, GlobalId>,
    ind_ids: &HashSet<GlobalId>,
    ctor_ids: &HashSet<GlobalId>,
    decl_span: &Span,
) -> ElabError {
    match error {
        KernelError::ConstructorUniverseViolation { argument, family } => {
            let located = locate_explicit_universe_argument(
                env,
                d_name,
                params,
                indices,
                family_level,
                ctors,
                globals,
                ind_ids,
                ctor_ids,
                &argument,
            );
            surface_universe_error(d_name, located, argument, family, decl_span)
        }
        error => ElabError::KernelRejected {
            error,
            span: decl_span.clone(),
        },
    }
}

fn surface_universe_error(
    d_name: &str,
    located: Option<UniverseArgument>,
    argument_level: Level,
    family_level: Level,
    decl_span: &Span,
) -> ElabError {
    match located {
        Some(located) => ElabError::ConstructorUniverseViolation {
            data: d_name.to_string(),
            constructor: located.constructor,
            argument_name: located.name,
            argument_index: located.index,
            argument_level,
            family_level,
            span: located.span,
        },
        None => ElabError::KernelRejected {
            error: KernelError::ConstructorUniverseViolation {
                argument: argument_level,
                family: family_level,
            },
            span: decl_span.clone(),
        },
    }
}

#[allow(clippy::too_many_arguments)]
fn locate_legacy_universe_argument(
    env: &GlobalEnv,
    d_name: &str,
    params: &[Term],
    ctors: &[RCtorDecl],
    globals: &HashMap<String, GlobalId>,
    ind_ids: &HashSet<GlobalId>,
    ctor_ids: &HashSet<GlobalId>,
    target_level: &Level,
) -> Option<UniverseArgument> {
    let (probe_env, d_id) = family_probe(env, params, &[], Level::Zero)?;
    let mut fallback = None;
    for ctor in ctors {
        let mut ctx = Context::new();
        ctx.extend_tel(params);
        for (index, rty) in ctor.args.iter().enumerate() {
            let located = UniverseArgument {
                constructor: ctor.name.clone(),
                name: ctor
                    .field_labels
                    .as_ref()
                    .and_then(|names| names.get(index).cloned()),
                index,
                span: rty.span().clone(),
            };
            fallback.get_or_insert_with(|| located.clone());
            let term = rtype_to_kernel_checked(rty, d_name, d_id, globals, ind_ids, ctor_ids)
                .ok()
                .map(|raw| weaken(&raw, index as i64));
            if let Some(term) = term {
                if inferred_sort_level(&probe_env, &ctx, &term)
                    .is_some_and(|level| level_eq(&level, target_level))
                {
                    return Some(located);
                }
                ctx.push(term);
            }
        }
    }
    fallback
}

#[allow(clippy::too_many_arguments)]
fn locate_explicit_universe_argument(
    env: &GlobalEnv,
    d_name: &str,
    params: &[Term],
    indices: &[Term],
    family_level: &Level,
    ctors: &[RExplicitCtorDecl],
    globals: &HashMap<String, GlobalId>,
    ind_ids: &HashSet<GlobalId>,
    ctor_ids: &HashSet<GlobalId>,
    target_level: &Level,
) -> Option<UniverseArgument> {
    let (probe_env, d_id) = family_probe(env, params, indices, family_level.clone())?;
    let mut fallback = None;
    for ctor in ctors {
        let mut ctx = Context::new();
        ctx.extend_tel(params);
        for (index, arg) in ctor.args.iter().enumerate() {
            let located = UniverseArgument {
                constructor: ctor.name.clone(),
                name: arg.name.clone(),
                index,
                span: arg.span.clone(),
            };
            fallback.get_or_insert_with(|| located.clone());
            if let Ok(term) =
                rtype_to_kernel_checked(&arg.ty, d_name, d_id, globals, ind_ids, ctor_ids)
            {
                if inferred_sort_level(&probe_env, &ctx, &term)
                    .is_some_and(|level| level_eq(&level, target_level))
                {
                    return Some(located);
                }
                ctx.push(term);
            }
        }
    }
    fallback
}

/// Recreate only the already-accepted family head in a cloned environment so
/// diagnostic attribution can classify each surface argument in the same
/// context as the kernel gate. This runs only after the real admission has
/// rejected and rolled back; it neither decides acceptance nor mutates `env`.
fn family_probe(
    env: &GlobalEnv,
    params: &[Term],
    indices: &[Term],
    level: Level,
) -> Option<(GlobalEnv, GlobalId)> {
    let mut probe = env.clone();
    let params = params.to_vec();
    let indices = indices.to_vec();
    let id = declare_inductive(&mut probe, |_| InductiveSpec {
        level_params: vec![],
        params,
        indices,
        level,
        constructors: vec![],
    })
    .ok()?;
    Some((probe, id))
}

fn inferred_sort_level(env: &GlobalEnv, ctx: &Context, term: &Term) -> Option<Level> {
    match whnf(env, ctx, &infer(env, ctx, term).ok()?) {
        Term::Type(level) | Term::Omega(level) => Some(level),
        _ => None,
    }
}

/// The structural data converter rejects named projections because it has no
/// class field list. Check the same boundary before the provisional checked-
/// type route: an earlier `Sack c` application must not replace the located
/// `d.Query` refusal with `infer_proj`'s context-free fallback.
pub(crate) fn reject_data_projection(ty: &RType) -> Result<(), ElabError> {
    match ty {
        RType::RProj(_, field, span) => Err(data_projection_error(field, span)),
        RType::RPi(_, left, right, _)
        | RType::RSigma(_, left, right, _)
        | RType::RArr(left, right, _)
        | RType::REffectArr(left, _, right, _)
        | RType::RApp(left, right, _) => {
            reject_data_projection(left)?;
            reject_data_projection(right)
        }
        RType::RRefine(_, carrier, _, _) | RType::RTrunc(carrier, _) => {
            reject_data_projection(carrier)
        }
        RType::RUniv(_, _)
        | RType::RCon(_, _)
        | RType::RCheckedGlobal { .. }
        | RType::RVarTy(_, _, _)
        | RType::RPatternAliasTy(_, _, _) => Ok(()),
    }
}

fn data_projection_error(field: &str, span: &Span) -> ElabError {
    ElabError::TypeMismatch {
        span: span.clone(),
        reason: format!(
            "`.{field}` projection is not available in a data declaration's \
             type; the class field list is not in scope here"
        ),
    }
}

fn rtype_to_kernel_checked(
    rty: &RType,
    d_name: &str,
    d_id: GlobalId,
    globals: &HashMap<String, GlobalId>,
    ind_id_set: &HashSet<GlobalId>,
    ctor_id_set: &HashSet<GlobalId>,
) -> Result<Term, ElabError> {
    match rty {
        RType::RCheckedGlobal { id, .. } => {
            if ind_id_set.contains(id) {
                Ok(Term::IndFormer { id: *id, level_args: vec![] })
            } else if ctor_id_set.contains(id) {
                Ok(Term::Constructor { id: *id, level_args: vec![] })
            } else {
                Ok(Term::const_(*id, vec![]))
            }
        }
        RType::RCon(name, span) => {
            if name == "Omega" {
                Ok(Term::omega(Level::Zero))
            } else if name == d_name {
                Ok(Term::IndFormer {
                    id: d_id,
                    level_args: vec![],
                })
            } else if let Some(&id) = globals.get(name) {
                if ind_id_set.contains(&id) {
                    Ok(Term::IndFormer {
                        id,
                        level_args: vec![],
                    })
                } else if ctor_id_set.contains(&id) {
                    Ok(Term::Constructor {
                        id,
                        level_args: vec![],
                    })
                } else {
                    Ok(Term::const_(id, vec![]))
                }
            } else {
                Err(ElabError::UnresolvedCon {
                    name: name.clone(),
                    span: span.clone(),
                })
            }
        }

        RType::RVarTy(i, _, _) => Ok(Term::var(*i)),
        RType::RPatternAliasTy(_, name, _) => Err(ElabError::Internal(format!(
            "record-pattern type binding '{name}' escaped into a data declaration"
        ))),

        RType::RArr(a, b, _) | RType::REffectArr(a, _, b, _) => {
            let a_k = rtype_to_kernel_checked(a, d_name, d_id, globals, ind_id_set, ctor_id_set)?;
            let b_k = rtype_to_kernel_checked(b, d_name, d_id, globals, ind_id_set, ctor_id_set)?;
            Ok(Term::pi(a_k, weaken(&b_k, 1)))
        }

        RType::RPi(_, a, b, _) => {
            let a_k = rtype_to_kernel_checked(a, d_name, d_id, globals, ind_id_set, ctor_id_set)?;
            let b_k = rtype_to_kernel_checked(b, d_name, d_id, globals, ind_id_set, ctor_id_set)?;
            Ok(Term::pi(a_k, b_k))
        }

        RType::RSigma(_, a, b, _) => {
            let a_k = rtype_to_kernel_checked(a, d_name, d_id, globals, ind_id_set, ctor_id_set)?;
            let b_k = rtype_to_kernel_checked(b, d_name, d_id, globals, ind_id_set, ctor_id_set)?;
            Ok(Term::sigma(a_k, b_k))
        }

        RType::RApp(f, a, _) => {
            let f_k = rtype_to_kernel_checked(f, d_name, d_id, globals, ind_id_set, ctor_id_set)?;
            let a_k = rtype_to_kernel_checked(a, d_name, d_id, globals, ind_id_set, ctor_id_set)?;
            Ok(Term::app(f_k, a_k))
        }

        RType::RUniv(None, _) => Ok(Term::ty(Level::Zero)),
        RType::RUniv(Some(n), _) => Ok(Term::ty(level_from_nat(*n))),

        RType::RRefine(_, carrier, _, _) => {
            rtype_to_kernel_checked(carrier, d_name, d_id, globals, ind_id_set, ctor_id_set)
        }
        // A projection needs the class's field list to turn a field NAME into
        // an index, and that map lives in `classes::ClassEnv`, which this
        // data-declaration path does not carry. Refuse with the PROJECTION's
        // own span rather than fabricating an index or panicking: the shape is
        // reachable from ordinary syntax (`data D (d : C a) (x : d.Field) …`),
        // so it owes a located diagnostic.
        RType::RProj(_, field, span) => Err(data_projection_error(field, span)),
        RType::RTrunc(inner, _) => Ok(Term::Trunc(Box::new(rtype_to_kernel_checked(
            inner, d_name, d_id, globals, ind_id_set, ctor_id_set,
        )?))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Promise class: durable invariant (spec 34 §2; spec 39 §5.6).
    /// MEASURED: an unlocated universe error retains its kernel error and
    /// declaration span. CLAIMED: a failed source lookup invents no constructor
    /// attribution. THE GAP: this pins the fallback arm directly; the malformed
    /// surface family now refuses earlier, and the separate legacy diagnostic
    /// test exercises the attributed path through actual elaboration.
    #[test]
    fn unlocated_universe_error_preserves_kernel_refusal() {
        let decl_span = Span::new(17, 63);
        let argument_level = Level::zero().suc();
        let family_level = Level::zero();
        let error = surface_universe_error(
            "D",
            None,
            argument_level.clone(),
            family_level.clone(),
            &decl_span,
        );
        assert!(
            matches!(
                &error,
                ElabError::KernelRejected {
                    error: KernelError::ConstructorUniverseViolation { argument, family },
                    span,
                } if *argument == argument_level
                    && *family == family_level
                    && *span == decl_span
            ),
            "an unlocated universe error must preserve the kernel refusal: {error:?}"
        );
        let diagnostic = error.to_string();
        for invented in ["<unknown>", "#1", "C.safe"] {
            assert!(
                !diagnostic.contains(invented),
                "diagnostic fabricated source attribution '{invented}': {diagnostic}"
            );
        }
    }
}
