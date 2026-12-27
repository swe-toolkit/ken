//! Which functions that do not recur native code still compiles once and calls.

use super::*;
use ken_kernel::{BarrierEnv, KernelResult};

/// A function whose normal form has this many nodes that run is compiled once
/// and called. A call costs about 70 instructions, a node about 25.
const KEPT_FUNCTION_NODES: usize = 64;

/// The functions beside the recursive ones that native code compiles once, and
/// the view in which they and `barriers`, the recursive ones, are opaque.
/// `answers` are the primitive types a kept function may answer.
///
/// A function is measured after every candidate it reaches, in the view where
/// the kept ones among them are opaque. So it counts as large by what is left
/// when their calls are calls, and no kept function is written out again to
/// measure its callers.
pub(crate) fn kept_functions(
    env: &GlobalEnv,
    mut barriers: Vec<GlobalId>,
    reachable: &BTreeSet<GlobalId>,
    main: GlobalId,
    answers: &[GlobalId],
    folds: &BTreeSet<GlobalId>,
) -> KernelResult<(Vec<GlobalId>, BarrierEnv)> {
    let bodies: BTreeMap<_, _> = reachable
        .iter()
        .filter_map(|id| match env.lookup(*id)? {
            Decl::Transparent { body, .. } => Some((*id, body)),
            _ => None,
        })
        .collect();
    let mut as_value = BTreeSet::new();
    for body in bodies.values() {
        named_without_call(env, body, &mut as_value);
    }
    let mut waiting: BTreeMap<_, _> = bodies
        .iter()
        .filter(|(id, body)| {
            **id != main
                && !env.is_recursive_transparent(**id)
                && !as_value.contains(id)
                && plain_signature(env, **id, body, answers)
        })
        .map(|(id, _)| (*id, reached(&bodies, *id)))
        .collect();
    let mut memo = ClassifyMemo::new();
    let mut view = env.with_recursion_barriers(&barriers)?;
    let mut kept = Vec::new();
    while !waiting.is_empty() {
        let ready: Vec<_> = waiting
            .iter()
            .filter(|(_, below)| !below.iter().any(|id| waiting.contains_key(id)))
            .map(|(id, _)| *id)
            .collect();
        assert!(!ready.is_empty(), "a function that reaches itself recurs");
        waiting.retain(|id, _| !ready.contains(id));
        let large: Vec<_> = ready
            .into_iter()
            .filter(|id| {
                let (ctx, work) = (&mut Context::new(), KeptWork::default());
                let normal =
                    normalize_runtime_body(&view, env, ctx, bodies[id], folds, &work, &mut memo);
                nodes_that_run(&normal) >= KEPT_FUNCTION_NODES
            })
            .collect();
        if !large.is_empty() {
            barriers.extend(&large);
            kept.extend(large);
            view = env.with_recursion_barriers(&barriers)?;
        }
    }
    kept.sort();
    Ok((kept, view))
}

/// Every constant that the body of `id` names where it runs, or that the body
/// of such a constant does, and so on.
fn reached(bodies: &BTreeMap<GlobalId, &Term>, id: GlobalId) -> BTreeSet<GlobalId> {
    let (mut found, mut open) = (BTreeSet::new(), vec![id]);
    while let Some(next) = open.pop() {
        let Some(body) = bodies.get(&next) else {
            continue;
        };
        let mut named = BTreeSet::new();
        named_constants(body, &mut named);
        open.extend(named.into_iter().filter(|name| found.insert(*name)));
    }
    found
}

/// The nodes of `t` outside types, motives and equations.
fn nodes_that_run(t: &Term) -> usize {
    1 + match t {
        Term::Lam(_, x)
        | Term::Ascript(x, _)
        | Term::Cast(_, _, _, x)
        | Term::J(_, x, _)
        | Term::Proj1(x)
        | Term::Proj2(x)
        | Term::QuotClass(x)
        | Term::TruncProj(x) => nodes_that_run(x),
        Term::App(a, b) | Term::Pair(a, b) => nodes_that_run(a) + nodes_that_run(b),
        Term::Let { val, body, .. } => nodes_that_run(val) + nodes_that_run(body),
        Term::Elim { methods, scrut, .. } => {
            nodes_that_run(scrut) + methods.iter().map(nodes_that_run).sum::<usize>()
        }
        Term::QuotElim { method, scrut, .. } => nodes_that_run(method) + nodes_that_run(scrut),
        _ => 0,
    }
}

/// Every constant that `t` names, where it runs, with fewer arguments than its
/// type takes. Native code has no value for a function that it only calls.
fn named_without_call(env: &GlobalEnv, t: &Term, found: &mut BTreeSet<GlobalId>) {
    match t {
        Term::Const { .. } | Term::App(..) => {
            let (args, waits) = application_arguments(env, t);
            match application_head(t) {
                Term::Const { id, .. } if waits => {
                    found.insert(*id);
                }
                Term::Const { .. } => {}
                head => named_without_call(env, head, found),
            }
            args.iter().for_each(|a| named_without_call(env, a, found));
        }
        Term::Lam(_, x)
        | Term::Ascript(x, _)
        | Term::Cast(_, _, _, x)
        | Term::J(_, x, _)
        | Term::Proj1(x)
        | Term::Proj2(x)
        | Term::QuotClass(x)
        | Term::TruncProj(x) => named_without_call(env, x, found),
        Term::Pair(a, b) => {
            named_without_call(env, a, found);
            named_without_call(env, b, found);
        }
        Term::Let { val, body, .. } => {
            named_without_call(env, val, found);
            named_without_call(env, body, found);
        }
        Term::Elim { methods, scrut, .. } => {
            named_without_call(env, scrut, found);
            methods
                .iter()
                .for_each(|m| named_without_call(env, m, found));
        }
        Term::QuotElim { method, scrut, .. } => {
            named_without_call(env, method, found);
            named_without_call(env, scrut, found);
        }
        _ => {}
    }
}

/// Whether `id` takes plain data only, at least one, and answers one of
/// `answers`: a value without a constructor, so that no caller can need its form
/// while it is compiled.
fn plain_signature(env: &GlobalEnv, id: GlobalId, body: &Term, answers: &[GlobalId]) -> bool {
    let Some((level_params, ty)) = env.const_type(id) else {
        return false;
    };
    let count = leading_arrows(&ty);
    if !level_params.is_empty() || count == 0 || leading_lambdas(body) < count {
        return false;
    }
    let ctx = Context::new();
    let mut rest = &ty;
    while let Term::Pi(domain, codomain) = rest {
        if has_free_var(domain, 0) || !plain(env, &ctx, domain, &mut Vec::new()) {
            return false;
        }
        rest = codomain;
    }
    !has_free_var(rest, 0)
        && matches!(whnf(env, &ctx, rest), Term::Const { id, .. } if answers.contains(&id))
}

/// Whether every value of `ty` is data through and through: a primitive value,
/// or a constructor whose fields are plain. The host computation tree is not,
/// because one of its fields is a function. `within` are the families around
/// `ty`, whose own fields are being asked about already.
fn plain(env: &GlobalEnv, ctx: &Context, ty: &Term, within: &mut Vec<GlobalId>) -> bool {
    let (head, args) = peel_app(&whnf(env, ctx, ty));
    let id = match head {
        // A parameter of a family around it; its argument is asked about there.
        Term::Var(_) => return args.is_empty() && !within.is_empty(),
        Term::Const { id, .. } => {
            let primitive = matches!(
                env.lookup(id),
                Some(Decl::Primitive {
                    reduction: PrimReduction::OpaqueType,
                    ..
                })
            );
            return args.is_empty() && primitive;
        }
        Term::IndFormer { id, .. } => id,
        _ => return false,
    };
    let Some(family) = env.inductive(id) else {
        return false;
    };
    if !family.indices.is_empty() || !matches!(is_omega_classified(env, ctx, ty), Ok(false)) {
        return false;
    }
    if !args.iter().all(|arg| plain(env, ctx, arg, within)) {
        return false;
    }
    if within.contains(&id) {
        return true;
    }
    within.push(id);
    let plain_fields = family.constructors.iter().all(|constructor| {
        let mut ctx = Context::new();
        family
            .params
            .iter()
            .for_each(|param| ctx.push(param.clone()));
        constructor.args.iter().all(|field| {
            let is_plain = plain(env, &ctx, field, within);
            ctx.push(field.clone());
            is_plain
        })
    });
    within.pop();
    plain_fields
}
