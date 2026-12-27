//! Which functions that do not recur native code still compiles once and calls.

use super::*;
use ken_kernel::{BarrierEnv, KernelResult};

/// A function whose normal form has this many nodes that run is compiled once
/// and called. A call costs about 70 instructions, a node about 25.
const KEPT_FUNCTION_NODES: usize = 64;

/// A function whose normal form has more nodes than this has grown, unless its
/// source accounts for them: see [`room`].
const GROWN_FUNCTION_NODES: usize = 512;

/// The steps that the measurement of a function may take for each node of its
/// [`room`]. A step is a subterm normalized, in a type too. A function with an
/// open call (`Uses::open`) may be kept with more nodes than its room.
const STEPS_PER_NODE: usize = 3;
const STEPS_PER_NODE_OPEN: usize = 8;

/// The functions beside the recursive ones that native code compiles once, and
/// the view in which they and `barriers`, the recursive ones, are opaque.
/// `answers` are the primitive types a kept function may answer, `absent` those
/// native code has no value for.
///
/// A function is not kept if its body needs to know an argument while it is
/// compiled (`needs_a_form`). Written out at each call, it knows a constant one.
/// Nor is it kept if it grows past its [`room`] and each call gives it a constant:
/// that may be what keeps the call small. A call without one is written out whole,
/// so keeping the function costs no more. No measurement goes on without end.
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
    absent: &[GlobalId],
    folds: &BTreeSet<GlobalId>,
) -> KernelResult<(Vec<GlobalId>, BarrierEnv)> {
    let bodies: BTreeMap<_, _> = reachable
        .iter()
        .filter_map(|id| match env.lookup(*id)? {
            Decl::Transparent { body, .. } => Some((*id, body)),
            _ => None,
        })
        .collect();
    let mut uses = Uses::default();
    for body in bodies.values() {
        uses.add(env, body);
    }
    let mut waiting: BTreeMap<_, _> = bodies
        .iter()
        .filter(|(id, body)| {
            **id != main
                && !env.is_recursive_transparent(**id)
                && !uses.as_value.contains(id)
                && plain_signature(env, **id, body, answers, absent)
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
                let room = room(&bodies, *id);
                let open = uses.open.contains(id);
                let steps = if open {
                    STEPS_PER_NODE_OPEN
                } else {
                    STEPS_PER_NODE
                };
                memo.steps = Some(steps * room);
                let normal =
                    normalize_runtime_body(&view, env, ctx, bodies[id], folds, &work, &mut memo);
                let nodes = nodes_that_run(&normal);
                memo.steps != Some(0)
                    && nodes >= KEPT_FUNCTION_NODES
                    && (open || nodes <= room)
                    && !needs_a_form(env, &mut Context::new(), &normal, absent)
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

/// The nodes that the normal form of `id` may have before it counts as grown:
/// twice what `id` and all it reaches are written with, each definition counted
/// once. A function that calls others from many of its arms grows by a factor
/// with each one in a chain, and is past this after a few.
fn room(bodies: &BTreeMap<GlobalId, &Term>, id: GlobalId) -> usize {
    let below = reached(bodies, id);
    let written = below.iter().chain([&id]).filter_map(|id| bodies.get(id));
    let nodes: usize = written.map(|body| nodes_that_run(body)).sum();
    GROWN_FUNCTION_NODES.max(2 * nodes)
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

/// Whether native code refuses `t`, a normal form, because of a value that only
/// a known argument decides:
///
/// - a match that answers anything but plain data. It has no value for a chosen
///   function, needs the package's own name for a pair's type, and cannot match
///   where the type of the answer depends on what is matched;
/// - a match that recurs, a fold. It does not take every fold over a tree that
///   is made while the program runs;
/// - a transport or a match on a quotient.
///
/// A match that answers a type or a proof does not run. `t` may be refused for
/// one of these where no argument is a constant; then the function is written
/// out at each call as well, and refused there.
fn needs_a_form(env: &GlobalEnv, ctx: &mut Context, t: &Term, absent: &[GlobalId]) -> bool {
    match t {
        Term::App(..) => {
            let (args, _) = application_arguments(env, t);
            match_needs_a_form(env, ctx, application_head(t), args.len(), absent)
                || args.iter().any(|a| needs_a_form(env, ctx, a, absent))
        }
        Term::Elim { .. } => match_needs_a_form(env, ctx, t, 0, absent),
        Term::Lam(domain, x) => under(ctx, domain, |ctx| needs_a_form(env, ctx, x, absent)),
        Term::Let { ty, val, body } => {
            needs_a_form(env, ctx, val, absent)
                || under(ctx, ty, |ctx| needs_a_form(env, ctx, body, absent))
        }
        Term::Pair(a, b) => needs_a_form(env, ctx, a, absent) || needs_a_form(env, ctx, b, absent),
        Term::Ascript(x, _)
        | Term::Proj1(x)
        | Term::Proj2(x)
        | Term::QuotClass(x)
        | Term::TruncProj(x) => needs_a_form(env, ctx, x, absent),
        Term::Cast(..) | Term::J(..) | Term::QuotElim { .. } => {
            let proof = infer_node(env, ctx, t).and_then(|ty| is_omega_classified(env, ctx, &ty));
            !matches!(proof, Ok(true))
        }
        _ => false,
    }
}

fn under<T>(ctx: &mut Context, domain: &Term, f: impl FnOnce(&mut Context) -> T) -> T {
    ctx.push(domain.clone());
    let found = f(ctx);
    ctx.pop();
    found
}

/// [`needs_a_form`] for `t` with `applied` arguments.
fn match_needs_a_form(
    env: &GlobalEnv,
    ctx: &mut Context,
    t: &Term,
    applied: usize,
    absent: &[GlobalId],
) -> bool {
    let Term::Elim {
        fam,
        motive,
        methods,
        indices,
        scrut,
        ..
    } = t
    else {
        return needs_a_form(env, ctx, t, absent);
    };
    let depth = ctx.len();
    let answer = match_answer(env, ctx, motive, indices.len() + 1, applied, absent);
    ctx.truncate(depth);
    match answer {
        MatchAnswer::NotRun => false,
        MatchAnswer::Other => true,
        MatchAnswer::Plain => {
            uses_induction(env, *fam, methods)
                || needs_a_form(env, ctx, scrut, absent)
                || methods.iter().any(|m| needs_a_form(env, ctx, m, absent))
        }
    }
}

enum MatchAnswer {
    /// Plain data, as are the arguments it is applied to.
    Plain,
    /// A type or a proof.
    NotRun,
    Other,
}

/// What a match with `motive`, of `binders` binders, answers once it has
/// `applied` arguments. Leaves `ctx` extended.
fn match_answer(
    env: &GlobalEnv,
    ctx: &mut Context,
    mut motive: &Term,
    mut binders: usize,
    applied: usize,
    absent: &[GlobalId],
) -> MatchAnswer {
    while binders > 0 {
        match motive {
            Term::Ascript(x, _) => motive = x,
            Term::Lam(domain, body) => {
                ctx.push((**domain).clone());
                (motive, binders) = (body, binders - 1);
            }
            _ => return MatchAnswer::Other,
        }
    }
    let is_proof = |ctx: &Context, ty: &Term| matches!(is_omega_classified(env, ctx, ty), Ok(true));
    let mut answer = whnf(env, ctx, motive);
    for _ in 0..applied {
        if is_proof(ctx, &answer) {
            return MatchAnswer::NotRun;
        }
        let Term::Pi(domain, codomain) = answer else {
            return MatchAnswer::Other;
        };
        if !is_proof(ctx, &domain) && !plain(env, ctx, &domain, &mut Vec::new(), absent) {
            return MatchAnswer::Other;
        }
        ctx.push(*domain);
        answer = whnf(env, ctx, &codomain);
    }
    if matches!(answer, Term::Type(_) | Term::Omega(_)) || is_proof(ctx, &answer) {
        MatchAnswer::NotRun
    } else if plain(env, ctx, &answer, &mut Vec::new(), absent) {
        MatchAnswer::Plain
    } else {
        MatchAnswer::Other
    }
}

/// How the program uses its functions, where it runs.
#[derive(Default)]
struct Uses {
    /// Those named with fewer arguments than their type takes. Native code has no
    /// value for a function that it only calls.
    as_value: BTreeSet<GlobalId>,
    /// Those with a call that gives no constant for any argument.
    open: BTreeSet<GlobalId>,
}

impl Uses {
    /// Adds what `t` uses.
    fn add(&mut self, env: &GlobalEnv, t: &Term) {
        match t {
            Term::Const { .. } | Term::App(..) => {
                let (args, waits) = application_arguments(env, t);
                match application_head(t) {
                    Term::Const { id, .. } => {
                        if waits {
                            self.as_value.insert(*id);
                        } else if !args.iter().any(|a| is_constant(a)) {
                            self.open.insert(*id);
                        }
                    }
                    head => self.add(env, head),
                }
                args.iter().for_each(|a| self.add(env, a));
            }
            Term::Lam(_, x)
            | Term::Ascript(x, _)
            | Term::Cast(_, _, _, x)
            | Term::J(_, x, _)
            | Term::Proj1(x)
            | Term::Proj2(x)
            | Term::QuotClass(x)
            | Term::TruncProj(x) => self.add(env, x),
            Term::Pair(a, b) => {
                self.add(env, a);
                self.add(env, b);
            }
            Term::Let { val, body, .. } => {
                self.add(env, val);
                self.add(env, body);
            }
            Term::Elim { methods, scrut, .. } => {
                self.add(env, scrut);
                methods.iter().for_each(|m| self.add(env, m));
            }
            Term::QuotElim { method, scrut, .. } => {
                self.add(env, method);
                self.add(env, scrut);
            }
            _ => {}
        }
    }
}

/// Whether a match on `t` or a comparison with it can be decided from how `t` is
/// written: a literal, a constructor whatever its fields are, or a constant.
fn is_constant(t: &Term) -> bool {
    match t {
        Term::Ascript(x, _) => is_constant(x),
        Term::App(..) => matches!(application_head(t), Term::Constructor { .. }),
        Term::IntLit(_) | Term::Constructor { .. } | Term::Const { .. } | Term::Pair(..) => true,
        _ => false,
    }
}

/// Whether `id` takes plain data only, at least one, and answers one of
/// `answers`: a value without a constructor, so that no caller can need its form
/// while it is compiled. What the body needs is `needs_a_form`'s question.
fn plain_signature(
    env: &GlobalEnv,
    id: GlobalId,
    body: &Term,
    answers: &[GlobalId],
    absent: &[GlobalId],
) -> bool {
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
        if has_free_var(domain, 0) || !plain(env, &ctx, domain, &mut Vec::new(), absent) {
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
/// `ty`, whose own fields are being asked about already. A type in `absent` is not
/// plain: native code has no value for it, so a constant of it must not be left
/// in a call.
fn plain(
    env: &GlobalEnv,
    ctx: &Context,
    ty: &Term,
    within: &mut Vec<GlobalId>,
    absent: &[GlobalId],
) -> bool {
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
            return args.is_empty() && primitive && !absent.contains(&id);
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
    if !args.iter().all(|arg| plain(env, ctx, arg, within, absent)) {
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
            let is_plain = plain(env, &ctx, field, within, absent);
            ctx.push(field.clone());
            is_plain
        })
    });
    within.pop();
    plain_fields
}
