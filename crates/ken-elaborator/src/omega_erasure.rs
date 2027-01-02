//! Kernel-classified runtime erasure of checked core. This is an untrusted
//! compilation plan, not a new kernel admission rule.

use std::borrow::Cow;
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, HashMap};

use ken_kernel::inductive::{
    all_support_evidence_positions, iota_reduct_in, peel_app, recursive_shapes, RecursiveShape,
};
use ken_kernel::subst::{shift, subst0, subst_levels, subst_outer, subst_tel, subst_var, weaken};
use ken_kernel::{
    infer, whnf, ConstructorDecl, Context, Decl, GlobalEnv, GlobalId, InductiveDecl, KernelError,
    Level, ParameterPolarity, PrimReduction, Term,
};

mod answers_functions;
mod children_results;
mod defined_functions;
mod folds_as_functions;
mod guarded_results;
mod harmless_parameters;
mod kept_choice;
mod kept_functions;
mod names_written_out;
mod short_proofs;
mod stored_functions;
mod taken_apart;
mod unread_fields;
pub(crate) use answers_functions::{all_arguments, with_all_arguments};
use children_results::{
    constant_answer, families_of, with_container_opened, Families, FamiliesInScope,
};
use defined_functions::Defined;
pub(crate) use defined_functions::NoDefinitions;
pub(crate) use folds_as_functions::{with_definitions, Finished};
use guarded_results::bind_if_read;
use harmless_parameters::{function_parameters, with_those_they_name, Parameters};
pub(crate) use kept_choice::ChoiceFamilies;
use kept_choice::{mentions_any, InArms, KeptChoice, Outer};
pub(crate) use kept_functions::kept_functions;
use kept_functions::{
    holds_proof, is_constant, needs, storable, type_arguments, KeptFunction, KeptFunctions, Needs,
};
use names_written_out::domains_of;
pub(crate) use names_written_out::{write_out_names, PassedFunctions};
pub(crate) use stored_functions::{
    stores_functions, with_stored_functions, Storing, WithStoredFunctions,
};
pub(crate) use taken_apart::{pass_parts, take_apart};
pub(crate) use unread_fields::without_unread_fields;

/// Kernel inference over a normalized body. `ken_kernel::normalize` drops the
/// ascriptions the elaborator places on motives, while the kernel infers
/// motives. Retry on a copy whose bare-λ motives are re-ascribed; the kernel
/// checks each λ against its ascription, so the hint can refuse but never
/// admit. The copy is never stored, visited, or counted.
fn infer_node(env: &GlobalEnv, ctx: &Context, t: &Term) -> Result<Term, KernelError> {
    match infer(env, ctx, t) {
        Err(KernelError::Msg(reason)) if reason.contains("cannot infer an introduction form") => {
            let hinted = reascribe_motives(env, &mut ctx.clone(), t)?;
            infer(env, ctx, &hinted)
        }
        other => other,
    }
}

/// Whether the kernel refused only because it infers no type for a bare
/// introduction form.
fn is_uninferable_introduction(error: &KernelError) -> bool {
    matches!(error, KernelError::Msg(reason) if reason.contains("cannot infer an introduction form"))
}

/// `inductive::method_type_in` infers the motive when it builds a nested
/// (All-lift) IH type. A normalized body's motive is a bare λ, so retry with a
/// re-ascribed copy. The kernel checks the ascription, so the hint can refuse
/// but never admit; the copy only supplies the expected method type, and the
/// original method is what is visited and counted.
pub(crate) fn method_type_node(
    env: &GlobalEnv,
    ctx: &Context,
    ind: &InductiveDecl,
    k: usize,
    motive: &Term,
    params: &[Term],
    level_args: &[Level],
) -> Result<Term, KernelError> {
    match ken_kernel::inductive::method_type_in(env, ctx, ind, k, motive, params, level_args) {
        Err(KernelError::Msg(reason)) if reason.contains("cannot infer an introduction form") => {
            let inner = reascribe_motives(env, &mut ctx.clone(), motive)?;
            let hinted = ascribe_motive(env, &mut ctx.clone(), inner)?;
            ken_kernel::inductive::method_type_in(env, ctx, ind, k, &hinted, params, level_args)
        }
        other => other,
    }
}

fn ascribe_motive(env: &GlobalEnv, ctx: &mut Context, motive: Term) -> Result<Term, KernelError> {
    if !matches!(motive, Term::Lam(..)) {
        return Ok(motive);
    }
    let mut domains = Vec::new();
    let mut cur = &motive;
    while let Term::Lam(domain, body) = cur {
        domains.push((**domain).clone());
        ctx.push((**domain).clone());
        cur = body;
    }
    let sort = infer(env, ctx, cur).map(|sort| whnf(env, ctx, &sort));
    for _ in &domains {
        ctx.pop();
    }
    let mut ty = sort?;
    for domain in domains.into_iter().rev() {
        ty = Term::pi(domain, ty);
    }
    Ok(Term::Ascript(Box::new(motive), Box::new(ty)))
}

/// Each form that holds another term is rebuilt in a function of its own. This
/// recursion goes as deep as the term, and at opt-level 0 a function's frame
/// holds the temporaries of all its arms at every level.
fn reascribe_motives(env: &GlobalEnv, ctx: &mut Context, t: &Term) -> Result<Term, KernelError> {
    match t {
        Term::Type(_)
        | Term::Omega(_)
        | Term::Var(_)
        | Term::Const { .. }
        | Term::IntLit(_)
        | Term::IndFormer { .. }
        | Term::Constructor { .. } => Ok(t.clone()),
        Term::Lam(..) | Term::Pi(..) | Term::Sigma(..) => reascribe_binder(env, ctx, t),
        Term::Let { .. } => reascribe_let(env, ctx, t),
        Term::App(..) => reascribe_application(env, ctx, t),
        Term::Proj1(..) | Term::Proj2(..) => reascribe_projection(env, ctx, t),
        Term::Elim { .. } => reascribe_eliminator(env, ctx, t),
        _ => reascribe_other(env, ctx, t),
    }
}

#[inline(never)]
fn reascribe_binder(env: &GlobalEnv, ctx: &mut Context, t: &Term) -> Result<Term, KernelError> {
    let (Term::Lam(domain, body) | Term::Pi(domain, body) | Term::Sigma(domain, body)) = t else {
        unreachable!("the caller matched a binder");
    };
    let domain2 = reascribe_motives(env, ctx, domain)?;
    ctx.push((**domain).clone());
    let body2 = reascribe_motives(env, ctx, body);
    ctx.pop();
    let body2 = body2?;
    Ok(match t {
        Term::Lam(..) => Term::lam(domain2, body2),
        Term::Pi(..) => Term::pi(domain2, body2),
        _ => Term::sigma(domain2, body2),
    })
}

#[inline(never)]
fn reascribe_let(env: &GlobalEnv, ctx: &mut Context, t: &Term) -> Result<Term, KernelError> {
    let Term::Let { ty, val, body } = t else {
        unreachable!("the caller matched a `let`");
    };
    let ty2 = reascribe_motives(env, ctx, ty)?;
    let val2 = reascribe_motives(env, ctx, val)?;
    ctx.define(env, ty2.clone(), val2.clone())?;
    let body2 = reascribe_motives(env, ctx, body);
    ctx.pop();
    Ok(Term::Let {
        ty: Box::new(ty2),
        val: Box::new(val2),
        body: Box::new(body2?),
    })
}

#[inline(never)]
fn reascribe_application(env: &GlobalEnv, ctx: &mut Context, t: &Term) -> Result<Term, KernelError> {
    if let Some(applied) = applied_as_let(t) {
        return reascribe_motives(env, ctx, &applied);
    }
    let Term::App(function, argument) = t else {
        unreachable!("the caller matched an application");
    };
    let function = reascribe_motives(env, ctx, function)?;
    Ok(Term::app(function, reascribe_motives(env, ctx, argument)?))
}

/// An application of a λ or a `let`, as a `let`; see [`redex_as_let`].
#[inline(never)]
fn applied_as_let(t: &Term) -> Option<Term> {
    let (head, args) = peel_app(t);
    matches!(head, Term::Lam(..) | Term::Let { .. }).then(|| redex_as_let(&head, &args))
}

#[inline(never)]
fn reascribe_projection(env: &GlobalEnv, ctx: &mut Context, t: &Term) -> Result<Term, KernelError> {
    let (Term::Proj1(pair) | Term::Proj2(pair)) = t else {
        unreachable!("the caller matched a projection");
    };
    match (t, &**pair) {
        (Term::Proj1(_), Term::Pair(side, _)) | (Term::Proj2(_), Term::Pair(_, side)) => {
            reascribe_motives(env, ctx, side)
        }
        // A later field of a record is a projection from a projection. The inner one can
        // leave a bare pair, for which the kernel infers no type either.
        _ => Ok(match (t, reascribe_motives(env, ctx, pair)?) {
            (Term::Proj1(_), Term::Pair(side, _)) | (Term::Proj2(_), Term::Pair(_, side)) => *side,
            (Term::Proj1(_), pair) => Term::proj1(pair),
            (_, pair) => Term::proj2(pair),
        }),
    }
}

#[inline(never)]
fn reascribe_eliminator(env: &GlobalEnv, ctx: &mut Context, t: &Term) -> Result<Term, KernelError> {
    let Term::Elim { fam, level_args, params, motive, methods, indices, scrut } = t else {
        unreachable!("the caller matched an eliminator");
    };
    let motive2 = reascribe_motives(env, ctx, motive)?;
    Ok(Term::Elim {
        fam: *fam,
        level_args: level_args.clone(),
        params: reascribe_each(env, ctx, params)?,
        motive: Box::new(ascribe_motive(env, ctx, motive2)?),
        methods: reascribe_each(env, ctx, methods)?,
        indices: reascribe_each(env, ctx, indices)?,
        scrut: Box::new(reascribe_motives(env, ctx, scrut)?),
    })
}

#[inline(never)]
fn reascribe_each(env: &GlobalEnv, ctx: &mut Context, terms: &[Term]) -> Result<Vec<Term>, KernelError> {
    let mut rebuilt = Vec::with_capacity(terms.len());
    for term in terms {
        rebuilt.push(reascribe_motives(env, ctx, term)?);
    }
    Ok(rebuilt)
}

#[inline(never)]
fn reascribe_other(env: &GlobalEnv, ctx: &mut Context, t: &Term) -> Result<Term, KernelError> {
    let mut rebuild = |child: &Term, ctx: &mut Context| reascribe_motives(env, ctx, child);
    Ok(match t {
        Term::Type(_)
        | Term::Omega(_)
        | Term::Var(_)
        | Term::Const { .. }
        | Term::IntLit(_)
        | Term::IndFormer { .. }
        | Term::Constructor { .. }
        | Term::Lam(..)
        | Term::Pi(..)
        | Term::Sigma(..)
        | Term::Let { .. }
        | Term::App(..)
        | Term::Proj1(..)
        | Term::Proj2(..)
        | Term::Elim { .. } => unreachable!("the caller rebuilds this form elsewhere"),
        Term::Pair(first, second) => Term::pair(rebuild(first, ctx)?, rebuild(second, ctx)?),
        Term::Ascript(term, ty) => {
            Term::Ascript(Box::new(rebuild(term, ctx)?), Box::new(rebuild(ty, ctx)?))
        }
        Term::Eq(ty, lhs, rhs) => Term::Eq(
            Box::new(rebuild(ty, ctx)?),
            Box::new(rebuild(lhs, ctx)?),
            Box::new(rebuild(rhs, ctx)?),
        ),
        Term::Refl(term) => Term::Refl(Box::new(rebuild(term, ctx)?)),
        Term::Cast(ty, lhs, equality, term) => Term::Cast(
            Box::new(rebuild(ty, ctx)?),
            Box::new(rebuild(lhs, ctx)?),
            Box::new(rebuild(equality, ctx)?),
            Box::new(rebuild(term, ctx)?),
        ),
        Term::J(motive, method, equality) => {
            let motive2 = rebuild(motive, ctx)?;
            Term::J(
                Box::new(ascribe_motive(env, ctx, motive2)?),
                Box::new(rebuild(method, ctx)?),
                Box::new(rebuild(equality, ctx)?),
            )
        }
        Term::Quot(ty, relation, equivalence) => Term::Quot(
            Box::new(rebuild(ty, ctx)?),
            Box::new(rebuild(relation, ctx)?),
            Box::new(rebuild(equivalence, ctx)?),
        ),
        Term::QuotClass(term) => Term::QuotClass(Box::new(rebuild(term, ctx)?)),
        Term::QuotElim {
            motive,
            method,
            respect,
            scrut,
        } => {
            let motive2 = rebuild(motive, ctx)?;
            Term::QuotElim {
                motive: Box::new(ascribe_motive(env, ctx, motive2)?),
                method: Box::new(rebuild(method, ctx)?),
                respect: Box::new(rebuild(respect, ctx)?),
                scrut: Box::new(rebuild(scrut, ctx)?),
            }
        }
        Term::Trunc(term) => Term::Trunc(Box::new(rebuild(term, ctx)?)),
        Term::TruncProj(term) => Term::TruncProj(Box::new(rebuild(term, ctx)?)),
        Term::Absurd(motive, proof) => Term::Absurd(
            Box::new(rebuild(motive, ctx)?),
            Box::new(rebuild(proof, ctx)?),
        ),
    })
}

/// `head args`, with a λ or `let` at its head applied as a `let`. Substitution
/// leaves such redexes in a normalized term. The kernel infers no type for a
/// bare λ, and a `let` does not copy the argument.
fn redex_as_let(head: &Term, args: &[Term]) -> Term {
    let under = |body: &Term, args: &[Term]| {
        let args: Vec<_> = args.iter().map(|arg| weaken(arg, 1)).collect();
        Box::new(redex_as_let(body, &args))
    };
    match (head, args) {
        (Term::Lam(domain, body), [first, rest @ ..]) => Term::Let {
            ty: domain.clone(),
            val: Box::new(first.clone()),
            body: under(body, rest),
        },
        (Term::Let { ty, val, body }, [_, ..]) => Term::Let {
            ty: ty.clone(),
            val: val.clone(),
            body: under(body, args),
        },
        _ => args.iter().cloned().fold(head.clone(), Term::app),
    }
}

// Contract only β-redexes in an already-checked type.
fn beta_reduce(t: &Term) -> Term {
    match t {
        Term::Type(_)
        | Term::Omega(_)
        | Term::Var(_)
        | Term::Const { .. }
        | Term::IntLit(_)
        | Term::IndFormer { .. }
        | Term::Constructor { .. } => t.clone(),
        Term::Lam(domain, body) | Term::Pi(domain, body) | Term::Sigma(domain, body) => {
            let domain2 = beta_reduce(domain);
            let body2 = beta_reduce(body);
            match t {
                Term::Lam(..) => Term::lam(domain2, body2),
                Term::Pi(..) => Term::pi(domain2, body2),
                _ => Term::sigma(domain2, body2),
            }
        }
        Term::Let { ty, val, body } => {
            let ty2 = beta_reduce(ty);
            let val2 = beta_reduce(val);
            let body2 = beta_reduce(body);
            Term::Let {
                ty: Box::new(ty2),
                val: Box::new(val2),
                body: Box::new(body2),
            }
        }
        Term::App(function, argument) => {
            let function = beta_reduce(function);
            let argument = beta_reduce(argument);
            match function {
                Term::Lam(_, body) => beta_reduce(&subst0(&body, &argument)),
                function => Term::app(function, argument),
            }
        }
        Term::Pair(first, second) => Term::pair(beta_reduce(first), beta_reduce(second)),
        Term::Proj1(pair) => Term::proj1(beta_reduce(pair)),
        Term::Proj2(pair) => Term::proj2(beta_reduce(pair)),
        Term::Ascript(term, ty) => {
            Term::Ascript(Box::new(beta_reduce(term)), Box::new(beta_reduce(ty)))
        }
        Term::Eq(ty, lhs, rhs) => Term::Eq(
            Box::new(beta_reduce(ty)),
            Box::new(beta_reduce(lhs)),
            Box::new(beta_reduce(rhs)),
        ),
        Term::Refl(term) => Term::Refl(Box::new(beta_reduce(term))),
        Term::Cast(ty, lhs, equality, term) => Term::Cast(
            Box::new(beta_reduce(ty)),
            Box::new(beta_reduce(lhs)),
            Box::new(beta_reduce(equality)),
            Box::new(beta_reduce(term)),
        ),
        Term::J(motive, method, equality) => {
            let motive2 = beta_reduce(motive);
            Term::J(
                Box::new(motive2),
                Box::new(beta_reduce(method)),
                Box::new(beta_reduce(equality)),
            )
        }
        Term::Quot(ty, relation, equivalence) => Term::Quot(
            Box::new(beta_reduce(ty)),
            Box::new(beta_reduce(relation)),
            Box::new(beta_reduce(equivalence)),
        ),
        Term::QuotClass(term) => Term::QuotClass(Box::new(beta_reduce(term))),
        Term::QuotElim {
            motive,
            method,
            respect,
            scrut,
        } => {
            let motive2 = beta_reduce(motive);
            Term::QuotElim {
                motive: Box::new(motive2),
                method: Box::new(beta_reduce(method)),
                respect: Box::new(beta_reduce(respect)),
                scrut: Box::new(beta_reduce(scrut)),
            }
        }
        Term::Trunc(term) => Term::Trunc(Box::new(beta_reduce(term))),
        Term::TruncProj(term) => Term::TruncProj(Box::new(beta_reduce(term))),
        Term::Absurd(motive, proof) => Term::Absurd(
            Box::new(beta_reduce(motive)),
            Box::new(beta_reduce(proof)),
        ),
        Term::Elim {
            fam,
            level_args,
            params,
            motive,
            methods,
            indices,
            scrut,
        } => {
            let motive2 = beta_reduce(motive);
            Term::Elim {
                fam: *fam,
                level_args: level_args.clone(),
                params: params.iter().map(beta_reduce).collect(),
                motive: Box::new(motive2),
                methods: methods.iter().map(beta_reduce).collect(),
                indices: indices.iter().map(beta_reduce).collect(),
                scrut: Box::new(beta_reduce(scrut)),
            }
        }
    }
}

/// A term with `map` applied to each direct subterm. Binders are the caller's care.
pub(crate) fn map_children(term: &Term, map: &mut dyn FnMut(&Term) -> Term) -> Term {
    let mut boxed = |term: &Term| Box::new(map(term));
    match term {
        Term::Type(_)
        | Term::Omega(_)
        | Term::Var(_)
        | Term::IntLit(_)
        | Term::Const { .. }
        | Term::IndFormer { .. }
        | Term::Constructor { .. } => term.clone(),
        Term::Pi(a, b) => Term::Pi(boxed(a), boxed(b)),
        Term::Lam(a, b) => Term::Lam(boxed(a), boxed(b)),
        Term::App(a, b) => Term::App(boxed(a), boxed(b)),
        Term::Sigma(a, b) => Term::Sigma(boxed(a), boxed(b)),
        Term::Pair(a, b) => Term::Pair(boxed(a), boxed(b)),
        Term::Ascript(a, b) => Term::Ascript(boxed(a), boxed(b)),
        Term::Absurd(a, b) => Term::Absurd(boxed(a), boxed(b)),
        Term::Proj1(a) => Term::Proj1(boxed(a)),
        Term::Proj2(a) => Term::Proj2(boxed(a)),
        Term::Refl(a) => Term::Refl(boxed(a)),
        Term::QuotClass(a) => Term::QuotClass(boxed(a)),
        Term::Trunc(a) => Term::Trunc(boxed(a)),
        Term::TruncProj(a) => Term::TruncProj(boxed(a)),
        Term::Let { ty, val, body } => Term::Let {
            ty: boxed(ty),
            val: boxed(val),
            body: boxed(body),
        },
        Term::Eq(a, b, c) => Term::Eq(boxed(a), boxed(b), boxed(c)),
        Term::J(a, b, c) => Term::J(boxed(a), boxed(b), boxed(c)),
        Term::Quot(a, b, c) => Term::Quot(boxed(a), boxed(b), boxed(c)),
        Term::Cast(a, b, c, d) => Term::Cast(boxed(a), boxed(b), boxed(c), boxed(d)),
        Term::QuotElim {
            motive,
            method,
            respect,
            scrut,
        } => Term::QuotElim {
            motive: boxed(motive),
            method: boxed(method),
            respect: boxed(respect),
            scrut: boxed(scrut),
        },
        Term::Elim {
            fam,
            level_args,
            params,
            motive,
            methods,
            indices,
            scrut,
        } => Term::Elim {
            fam: *fam,
            level_args: level_args.clone(),
            params: params.iter().map(|term| *boxed(term)).collect(),
            motive: boxed(motive),
            methods: methods.iter().map(|term| *boxed(term)).collect(),
            indices: indices.iter().map(|term| *boxed(term)).collect(),
            scrut: boxed(scrut),
        },
    }
}

/// `t` with every projection of a written-out pair taken, and no other step: anything more
/// could unfold a definition whose body the kernel infers no type for. It drops the pair's
/// other half, so it is for types, proofs and definitions in the kernel's context, where
/// nothing runs.
fn take_pair_projections(t: &Term) -> Term {
    match map_children(t, &mut take_pair_projections) {
        Term::Proj1(pair) => match pair_parts(&pair) {
            Some((first, _)) => first.clone(),
            None => Term::Proj1(pair),
        },
        Term::Proj2(pair) => match pair_parts(&pair) {
            Some((_, second)) => second.clone(),
            None => Term::Proj2(pair),
        },
        t => t,
    }
}

/// Preorder indices include every term in the canonical checked body, including
/// type terms and descendants of a maximal erased subterm.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OmegaErasurePlan {
    pub erased_subterms: BTreeSet<u32>,
    pub erased_binders: BTreeSet<u32>,
    pub collapsed_sigmas: BTreeSet<u32>,
}

/// What the interpreter's erasure records beyond the durable
/// [`OmegaErasurePlan`], which checked-core lowering consumes unchanged. Each
/// set holds preorder ids.
///
/// The two sets erase a type the way its values are erased, so a cast that
/// recurses through types meets the values they describe: a proof becomes `tt`
/// and its proposition `Top`; a refined value `(x, proof)` becomes `x` and its
/// type `(x : A) × P` becomes `A`.
#[derive(Default)]
struct InterpreterPlan {
    /// A computational J to its checked equation, with endpoints erased in the
    /// J node's own context.
    equations: BTreeMap<u32, Term>,
    /// A Π or Σ whose domain is a proposition.
    proof_domains: BTreeSet<u32>,
    /// A Σ whose second part is a proposition.
    refinements: BTreeSet<u32>,
    /// A type or a type family that the interpreter evaluates (`42 §3.2`).
    types: BTreeSet<u32>,
    /// Above zero inside a marked type, and where nothing is evaluated.
    quiet: u32,
}

/// Visit `node` where the interpreter evaluates nothing, or where a mark
/// around it already holds.
#[allow(clippy::too_many_arguments)]
fn visit_quiet(
    env: &GlobalEnv,
    ctx: &mut Context,
    node: &Term,
    expected: Option<&Term>,
    next: &mut u32,
    plan: &mut OmegaErasurePlan,
    memo: &mut ClassifyMemo,
    mut interpreter: Option<&mut InterpreterPlan>,
) -> Result<(), KernelError> {
    if let Some(interpreter) = interpreter.as_deref_mut() {
        interpreter.quiet += 1;
    }
    let result = visit(
        env,
        ctx,
        node,
        expected,
        next,
        plan,
        memo,
        interpreter.as_deref_mut(),
    );
    if let Some(interpreter) = interpreter {
        interpreter.quiet -= 1;
    }
    result
}

/// What a term of a given checked type is to the interpreter.
#[derive(Clone, Copy, PartialEq, Eq)]
enum TypeLevel {
    /// Its type is a sort.
    Type,
    /// Its type is a function type that ends in a sort.
    Family,
    /// Anything else: it computes a value.
    Value,
}

/// Memoized kernel sort classifications for exactly one immutable GlobalEnv.
/// Scoped entries are dropped at each context pop, so sibling binders cannot
/// share a result merely because they have the same de Bruijn depth.
#[derive(Default)]
pub(crate) struct ClassifyMemo {
    closed: HashMap<Term, bool>,
    scoped: Vec<HashMap<Term, bool>>,
    closed_levels: HashMap<Term, TypeLevel>,
    scoped_levels: Vec<HashMap<Term, TypeLevel>>,
    application_types: HashMap<usize, (Term, Term)>,
    /// Whether the term being normalized is part of a type, which never runs.
    in_type: bool,
    /// How many more subterms are normalized before the rest is left as it is, or
    /// `None` for all of them. Only a measurement (`kept_functions`) and an
    /// [`Self::attempt`] have a limit: what they leave half done is thrown away.
    steps: Option<usize>,
    /// Whether this is a measurement.
    measuring: bool,
    /// Whether the normal form is only asked what it reads (`kept_choice`). A choice
    /// between functions is then written at each use, so that no such question is
    /// asked inside another: the time would double with each choice inside a choice.
    asking: bool,
    /// The innermost [`Self::attempt`] that is running.
    attempt: Option<Attempt>,
}

/// An attempt to write out a call of a function.
struct Attempt {
    /// What the function needs. The call must leave less.
    needs: Needs,
    /// The parameter that each variable of the attempt belongs to, by level.
    origin: Vec<usize>,
    /// What the calls that stayed need, at least.
    found: Needs,
    /// The steps that were left when it could no longer succeed.
    given_up: Option<usize>,
    /// Whether an attempt inside it was refused only for lack of steps.
    short: bool,
}

/// The steps that writing out one call may take once the functions are chosen: a
/// call that stays may be refused. The deepest chain tried that native code can
/// still be built for takes 43,140, and the build 19 s of processor time: seven
/// functions, each with two calls of the one below. With an eighth it is too large.
const STEPS_FOR_A_NEEDED_CONSTANT: usize = 1 << 16;

pub(crate) fn has_free_var(term: &Term, bound: usize) -> bool {
    match term {
        Term::Var(index) => *index >= bound,
        Term::Lam(domain, body) | Term::Pi(domain, body) | Term::Sigma(domain, body) => {
            has_free_var(domain, bound) || has_free_var(body, bound + 1)
        }
        Term::Let { ty, val, body } => {
            has_free_var(ty, bound) || has_free_var(val, bound) || has_free_var(body, bound + 1)
        }
        _ => term
            .children()
            .into_iter()
            .any(|child| has_free_var(child, bound)),
    }
}

impl ClassifyMemo {
    /// For [`kept_functions`], which gives each measurement its steps.
    fn measuring() -> Self {
        Self {
            measuring: true,
            ..Self::new()
        }
    }

    pub(crate) fn new() -> Self {
        Self {
            scoped: vec![HashMap::new()],
            scoped_levels: vec![HashMap::new()],
            ..Self::default()
        }
    }

    /// For [`kept_choice`], which asks what a term below `depth` binders reads.
    fn asking(depth: usize) -> Self {
        Self {
            scoped: vec![HashMap::new(); depth + 1],
            scoped_levels: vec![HashMap::new(); depth + 1],
            asking: true,
            ..Self::default()
        }
    }

    /// Takes one step. Answers `false` if none is left.
    fn step(&mut self) -> bool {
        match &mut self.steps {
            None => true,
            Some(0) => false,
            Some(left) => {
                *left -= 1;
                true
            }
        }
    }

    /// Runs `ask` on a call of `function`, in a context of its own whose variables
    /// belong to the parameters `origin`, and answers `false` if it runs out of
    /// steps. Also answers whether another attempt would say the same.
    ///
    /// Inside another attempt, that one pays for the steps. A measurement does not:
    /// an attempt that fails says nothing about the size of what is measured.
    fn attempt(
        &mut self,
        function: &KeptFunction,
        origin: Vec<usize>,
        ask: impl FnOnce(&mut Self) -> bool,
    ) -> (bool, bool) {
        let own = if self.measuring {
            function.steps
        } else {
            STEPS_FOR_A_NEEDED_CONSTANT
        };
        let outer = self.steps.filter(|_| self.attempt.is_some());
        let limit = outer.map_or(own, |left| left.min(own));
        let mut alone = Self {
            closed: std::mem::take(&mut self.closed),
            closed_levels: std::mem::take(&mut self.closed_levels),
            scoped: vec![HashMap::new(); origin.len() + 1],
            scoped_levels: vec![HashMap::new(); origin.len() + 1],
            measuring: self.measuring,
            asking: self.asking,
            steps: Some(limit),
            attempt: Some(Attempt {
                needs: function.needs.clone(),
                origin,
                found: Needs::none(function.needs.of.len()),
                given_up: None,
                short: false,
            }),
            ..Self::default()
        };
        let less = ask(&mut alone);
        self.closed = alone.closed;
        self.closed_levels = alone.closed_levels;
        let (given_up, inside) = alone
            .attempt
            .map_or((None, false), |attempt| (attempt.given_up, attempt.short));
        let left = given_up.or(alone.steps).unwrap_or(0);
        let ran_out = left == 0 && given_up.is_none();
        let verdict = less && !ran_out && given_up.is_none();
        let short = !verdict && (ran_out || inside);
        let lasting = !short || (limit == own && !self.measuring);
        if let Some(around) = &mut self.attempt {
            around.short |= !lasting;
            self.steps = outer.map(|outer| outer - (limit - left));
        }
        (verdict, lasting)
    }

    /// Runs `f` without a limit, unless an attempt is running: a measurement does
    /// not pay for a call that is written out, whose size it counts.
    fn unmeasured<T>(&mut self, f: impl FnOnce(&mut Self) -> T) -> T {
        if self.attempt.is_some() {
            return f(self);
        }
        let steps = self.steps.take();
        let done = f(self);
        self.steps = steps;
        done
    }

    /// A call of `function` stays, with the normal arguments `args`, under `depth`
    /// binders. The attempt around it ends here if it can no longer leave less than its
    /// function needs. An argument made only from binders inside the attempt is passed
    /// over, and so is a match on one made partly from them: this is a lower bound.
    fn call_stays(&mut self, function: &KeptFunction, args: &[Term], depth: usize) {
        let Some(attempt) = &mut self.attempt else {
            return;
        };
        // Without a step left the arguments are not normal.
        if self.steps == Some(0) {
            return;
        }
        attempt.found.add(function.needs.always, &BTreeSet::new());
        let mut known = Vec::with_capacity(args.len());
        for (i, a) in args.iter().enumerate() {
            let mut variables = BTreeSet::new();
            runtime_variables(a, 0, &mut variables);
            let from = variables
                .iter()
                .map(|i| attempt.origin.get(depth - 1 - i).copied())
                .collect::<Vec<_>>();
            let some = from.iter().flatten().copied().collect::<BTreeSet<_>>();
            if let Some(need) = function.needs.of.get(i) {
                if variables.is_empty() || !some.is_empty() {
                    attempt.found.add(*need, &some);
                }
            }
            known.push(from.iter().all(Option::is_some).then_some(some));
        }
        attempt.found.add_matches_of(&function.needs, &known);
        if !attempt.found.is_less_than(&attempt.needs) {
            attempt.given_up = self.steps;
            self.steps = Some(0);
        }
    }

    fn classify(&mut self, env: &GlobalEnv, ctx: &Context, ty: &Term) -> Result<bool, KernelError> {
        let is_closed = !has_free_var(ty, 0);
        let table = if is_closed {
            &mut self.closed
        } else {
            &mut self.scoped[ctx.len()]
        };
        if let Some(&hit) = table.get(ty) {
            return Ok(hit);
        }
        let value = is_omega_classified(env, ctx, ty)?;
        table.insert(ty.clone(), value);
        Ok(value)
    }

    /// Whether a term of the checked type `ty` is a type, a type family or a
    /// value. The term itself is never asked.
    fn type_level(&mut self, env: &GlobalEnv, ctx: &mut Context, ty: &Term) -> TypeLevel {
        let is_closed = !has_free_var(ty, 0);
        let depth = ctx.len();
        let table = if is_closed {
            &self.closed_levels
        } else {
            &self.scoped_levels[depth]
        };
        if let Some(&hit) = table.get(ty) {
            return hit;
        }
        let mut binders = 0;
        let mut end = whnf(env, ctx, ty);
        while let Term::Pi(domain, codomain) = end {
            ctx.push(*domain);
            binders += 1;
            end = whnf(env, ctx, &codomain);
        }
        for _ in 0..binders {
            ctx.pop();
        }
        let level = match end {
            Term::Type(_) | Term::Omega(_) if binders == 0 => TypeLevel::Type,
            Term::Type(_) | Term::Omega(_) => TypeLevel::Family,
            _ => TypeLevel::Value,
        };
        let table = if is_closed {
            &mut self.closed_levels
        } else {
            &mut self.scoped_levels[depth]
        };
        table.insert(ty.clone(), level);
        level
    }

    /// Enter a `let` body as the kernel's `Let` rules do, with the value: a
    /// later type may spell the value where another names the variable.
    fn under_definition<T>(
        &mut self,
        env: &GlobalEnv,
        ctx: &mut Context,
        ty: &Term,
        val: &Term,
        f: impl FnOnce(&mut Context, &mut Self) -> Result<T, KernelError>,
    ) -> Result<T, KernelError> {
        match ctx.define(env, ty.clone(), val.clone()) {
            // The value's motives lost their ascriptions, as in `infer_node`.
            Err(KernelError::Msg(reason)) if reason.contains("cannot infer an introduction form") => {
                let hinted = reascribe_motives(env, &mut ctx.clone(), val)?;
                ctx.define(env, ty.clone(), hinted)?;
            }
            other => other?,
        }
        self.scoped.push(HashMap::new());
        self.scoped_levels.push(HashMap::new());
        let result = f(ctx, self);
        self.scoped_levels.pop();
        self.scoped.pop();
        ctx.pop();
        result
    }

    fn under_scope<T>(
        &mut self,
        scope: &mut Scope,
        enter: impl FnOnce(&mut Scope),
        f: impl FnOnce(&mut Scope, &mut Self) -> T,
    ) -> T {
        enter(scope);
        self.scoped.push(HashMap::new());
        self.scoped_levels.push(HashMap::new());
        let result = f(scope, self);
        self.scoped_levels.pop();
        self.scoped.pop();
        scope.pop();
        result
    }

    fn under_binding<T>(
        &mut self,
        ctx: &mut Context,
        domain: Term,
        f: impl FnOnce(&mut Context, &mut Self) -> Result<T, KernelError>,
    ) -> Result<T, KernelError> {
        ctx.push(domain);
        self.scoped.push(HashMap::new());
        self.scoped_levels.push(HashMap::new());
        let result = f(ctx, self);
        self.scoped_levels.pop();
        self.scoped.pop();
        ctx.pop();
        result
    }
}

/// One kind of work, named by what runs it: partial primitives applied to an
/// operand that can fault (`42 §2`), definitions, and calls of a function the
/// body does not know. The default, empty set names no work.
#[derive(Default)]
pub(crate) struct Reach {
    partial: BTreeSet<GlobalId>,
    definitions: BTreeSet<GlobalId>,
    /// Definitions whose result is a type. A type never runs.
    types: BTreeSet<GlobalId>,
    unknown_calls: bool,
    /// Whether an eliminator that uses an induction hypothesis is a member.
    folds: bool,
    /// How many arguments a call of each of `definitions` needs before it does
    /// the work, read from the bodies. `None` reads the callee's type instead.
    runs_after: Option<BTreeMap<GlobalId, usize>>,
    /// How many arguments a call of each definition needs before its body calls
    /// a function it was given: `same f = f` calls `f` once it has two. Empty
    /// where only a call of a variable counts as one of an unknown function.
    hands_on: BTreeMap<GlobalId, usize>,
    /// The recursive results in scope that do this work, while the arm that
    /// binds them is normalized.
    results: RefCell<Results>,
    /// The functions in scope that do not do this work when they are called.
    defined: Defined,
    /// The parameters that no call hands a function that does this work.
    harmless: Parameters,
}

/// Generated variables whose reading runs a fold that does the work, by the
/// level of their binder. A level, counted from the bottom of the context, stays
/// put when a kept binding is added above it.
type Results = BTreeMap<usize, ResultOf>;

/// What is known of a recursive result, or of a container's evidence for several.
#[derive(Clone, Copy, PartialEq, Eq)]
struct ResultOf {
    /// How many arguments the value needs before it does the work.
    needs: usize,
    /// The family that the fold recurs over. A function in a `let` has none.
    fold: Option<GlobalId>,
}

/// What a function in a `let` needs in [`Results`] that never does the work.
const NEVER: ResultOf = ResultOf {
    needs: usize::MAX,
    fold: None,
};

/// Where a term stands: how many binders are around it, and the recursive
/// results among them.
#[derive(Clone, Copy)]
struct Place<'a> {
    depth: usize,
    results: &'a Results,
}

impl<'a> Place<'a> {
    fn under(self, binders: usize) -> Self {
        Self {
            depth: self.depth + binders,
            ..self
        }
    }

    /// Variable `i`, if it is a recursive result that can do the work.
    fn result(self, i: usize) -> Option<ResultOf> {
        let level = self.depth.checked_sub(i + 1)?;
        let result = self.results.get(&level).copied();
        result.filter(|result| *result != NEVER)
    }

    /// How many arguments variable `i` needs before it does the work, if it is
    /// a recursive result that can.
    fn needs(self, i: usize) -> Option<usize> {
        self.result(i).map(|result| result.needs)
    }

    /// Whether variable `i` is a function that does not do the work, which is to fault if
    /// `faulting`. A defined function never leads back into the definition being
    /// normalized, but it can fault.
    fn is_harmless(self, defined: &Defined, faulting: bool, i: usize) -> bool {
        self.depth.checked_sub(i + 1).is_some_and(|level| {
            self.results.get(&level) == Some(&NEVER) || defined
                    .borrow()
                    .get(&level)
                    .is_some_and(|faults| !(faulting && *faults))
        })
    }
}

/// The work normalization may not move or copy freely. The default, with both
/// sets empty and `once` off, makes normalization exactly the kernel's.
#[derive(Default)]
pub(crate) struct KeptWork {
    /// Work that can fault: it stays where the interpreter runs it.
    faults: Reach,
    /// Work that can lead back to the definition being normalized: a call in
    /// its recursive cycle or a call of an unknown function. Copying it to a
    /// second place that runs doubles the work at every level. A fold is here
    /// too: native lowering refuses two copies of one in sequence over the same
    /// recursive result.
    calls: Reach,
    /// The definitions each recursive definition names.
    callees: BTreeMap<GlobalId, BTreeSet<GlobalId>>,
    /// The host computation tree. A value of this type is performed, not
    /// computed, so binding it would not run it once.
    host_tree: Option<GlobalId>,
    /// Whether an argument that still computes after reduction is bound when it
    /// is used more than once, or once where the use can run again, whatever work
    /// it does (`42 §2`: a bound result is evaluated once and reused).
    once: bool,
    /// The functions that are compiled once. A call of one can be written out.
    kept: KeptFunctions,
    /// What a choice between functions is kept in.
    choice: Option<ChoiceFamilies>,
    /// The definitions that stay folded: those that answer a type.
    folds: BTreeSet<GlobalId>,
    /// Whether a function that is used more than once can become a definition.
    defines: bool,
    /// The functions in scope that become one.
    defined: Defined,
    /// Whether a recursive result that is read inside another match with results of its own
    /// is bound in front of that, where it can fault. Otherwise such a read stays where it
    /// is for [`with_definitions`]: it makes a call of it, or binds it in front after all if
    /// the fold cannot become a function that calls itself.
    binds_in_front: bool,
    /// How many times a body was reduced again because a function in front of it is used
    /// once at most.
    reduced_again: std::cell::Cell<usize>,
    /// The nodes that functions written at more than one use may still add, or `None`
    /// for no limit. Without one left, the rest stays as it is ([`kept_functions`]).
    copies: std::cell::Cell<Option<usize>>,
    /// Whether a recursive result that can fault was written where it is read. If no run
    /// reads it, its fault is gone, though the program as written has it.
    placed: std::cell::Cell<bool>,
    /// Whether a choice between functions is opened under the `λ` of its arms although one
    /// of them computes there before it gets its next argument. What can fault is not moved.
    opens_what_computes: bool,
    /// Whether a choice was left closed for that reason alone.
    left_closed: std::cell::Cell<bool>,
    /// Whether a recursive result that can fault was bound in front of a match although not
    /// every run reads it there.
    moved_fault: std::cell::Cell<bool>,
    /// How many terms were normalized, and the most that may be. Without one left, the rest
    /// stays as it is, and what comes out is no normal form.
    steps: std::cell::Cell<usize>,
    most_steps: Option<usize>,
    /// Whether a body is reduced only to learn what it runs first. No stored action is written
    /// out then ([`StrictHead::is_run_first_and_once`]).
    only_asks: std::cell::Cell<bool>,
    /// The family of each recursive result in scope.
    families: FamiliesInScope,
    /// The nodes that opening containers may still add to the arm at hand, or `None` if none
    /// was opened there.
    may_add: std::cell::Cell<Option<usize>>,
    /// The recursive results of the arms that [`share_in_arm`] is at, by level. The notes of
    /// `families` and `faults` are gone by then.
    sharing: RefCell<Levels>,
}

impl KeptWork {
    /// The levels of all recursive results in scope, and of the evidence of containers.
    fn results_in_scope(&self) -> Levels {
        let mut levels = self.families.levels();
        levels.extend(self.faults.results.borrow().keys());
        levels.extend(self.sharing.borrow().iter());
        levels
    }

    /// Notes more of them for as long as the guard lives.
    fn share(&self, levels: impl IntoIterator<Item = usize>) -> impl Drop + '_ {
        struct Sharing<'a>(&'a RefCell<Levels>, Vec<usize>);
        impl Drop for Sharing<'_> {
            fn drop(&mut self) {
                let mut levels = self.0.borrow_mut();
                self.1.iter().for_each(|level| {
                    levels.remove(level);
                });
            }
        }
        let mut noted = self.sharing.borrow_mut();
        let new = levels.into_iter().filter(|level| noted.insert(*level));
        let new = new.collect();
        drop(noted);
        Sharing(&self.sharing, new)
    }

    pub(crate) fn of(
        env: &GlobalEnv,
        barrier: &GlobalEnv,
        root: GlobalId,
        bodies: &[(GlobalId, &Term)],
        folds: &BTreeSet<GlobalId>,
        host_tree: GlobalId,
        kept: KeptFunctions,
        families: ChoiceFamilies,
    ) -> Self {
        let defined = Defined::default();
        let faults = Reach {
            defined: defined.clone(),
            ..Reach::of(env, barrier, root, bodies, folds, host_tree, &kept, families)
        };
        let calls = Reach {
            defined: defined.clone(),
            types: type_valued(env),
            unknown_calls: true,
            folds: true,
            ..Reach::default()
        };
        let recursive = recursive_transparent_ids(env);
        let callees = recursive
            .iter()
            .filter_map(|id| {
                let (_, body) = env.transparent_body(*id)?;
                let mut named = BTreeSet::new();
                named_constants(&body, &mut named);
                Some((*id, named.intersection(&recursive).copied().collect()))
            })
            .collect();
        Self {
            folds: folds.clone(),
            faults,
            calls,
            callees,
            host_tree: Some(host_tree),
            once: true,
            kept,
            choice: Some(families),
            defines: true,
            defined,
            ..Self::default()
        }
    }

    /// Whether a function that is used more than once can become a definition, or is
    /// written at each use.
    pub(crate) fn set_defines(&mut self, defines: bool) {
        self.defines = defines;
    }

    /// Whether a recursive result that is read inside another match with results of its own
    /// is bound in front of that.
    pub(crate) fn set_binds_in_front(&mut self, binds: bool) {
        self.binds_in_front = binds;
    }

    /// Whether a choice is opened although one of its arms computes under the `λ`.
    pub(crate) fn set_opens_what_computes(&mut self, opens: bool) {
        self.opens_what_computes = opens;
    }

    /// Whether [`Self::set_opens_what_computes`] would have opened a choice that was left
    /// closed since this was last asked.
    pub(crate) fn take_left_closed(&self) -> bool {
        self.left_closed.take()
    }

    /// Whether a fault was moved in front of a match since this was last asked.
    pub(crate) fn take_moved_fault(&self) -> bool {
        self.moved_fault.take()
    }

    /// Normalize no more than this many terms, in all bodies together.
    pub(crate) fn set_most_steps(&mut self, most: Option<usize>) {
        self.most_steps = most;
    }

    pub(crate) fn steps(&self) -> usize {
        self.steps.get()
    }

    /// Whether what was normalized last is unfinished for want of steps.
    pub(crate) fn is_out_of_steps(&self) -> bool {
        self.most_steps.is_some_and(|most| self.steps.get() > most)
    }

    /// Takes one step. Answers `false` if none is left.
    fn step(&self) -> bool {
        if !self.is_out_of_steps() {
            self.steps.set(self.steps.get() + 1);
        }
        !self.is_out_of_steps()
    }

    /// Prepare to normalize the body of `id`: its cycle is every definition
    /// that it reaches and that reaches it.
    pub(crate) fn enter_definition(&mut self, id: GlobalId) {
        let reached = |from: GlobalId| {
            let mut seen = BTreeSet::new();
            let mut open = vec![from];
            while let Some(at) = open.pop() {
                for next in self.callees.get(&at).into_iter().flatten() {
                    if seen.insert(*next) {
                        open.push(*next);
                    }
                }
            }
            seen
        };
        let cycle = reached(id)
            .into_iter()
            .filter(|other| !self.calls.types.contains(other) && reached(*other).contains(&id))
            .collect();
        self.calls.definitions = cycle;
    }

    /// The body that is normalized next is that of the given definition, which came from its
    /// checked body, or one with other parameters.
    pub(crate) fn enter_parameters(&mut self, of: Option<(GlobalId, &Term)>) {
        let marks = of.map(|(id, body)| self.faults.harmless_in(id, body));
        self.faults.results.replace(marks.unwrap_or_default());
    }

    fn mentions(&self, env: &GlobalEnv, ctx: &Context, t: &Term) -> bool {
        self.faults.mentions(env, ctx.len(), t) || self.calls.mentions(env, ctx.len(), t)
    }
}

/// Definitions whose result is a type.
fn type_valued(env: &GlobalEnv) -> BTreeSet<GlobalId> {
    env.decls()
        .filter_map(|decl| match decl {
            Decl::Transparent { id, ty, .. } => {
                let mut result = ty;
                while let Term::Pi(_, codomain) = result {
                    result = codomain;
                }
                matches!(result, Term::Type(_) | Term::Omega(_)).then_some(*id)
            }
            _ => None,
        })
        .collect()
}

impl Reach {
    /// The work of primitives that end a run, alone. A fixed-width overflow does not: the
    /// interpreter goes on with an unknown value, and the backend has no such primitive. A
    /// primitive that joins the backend and can end a run has to be named here.
    fn of_primitives(env: &GlobalEnv) -> Self {
        let partial = env.decls().filter_map(|decl| match decl {
            Decl::Primitive {
                id,
                reduction: PrimReduction::Op { symbol },
                ..
            } if matches!(*symbol, "div_int" | "mod_int") => Some(*id),
            _ => None,
        });
        Self {
            partial: partial.collect(),
            ..Self::default()
        }
    }

    /// The set for a program whose executable declarations are `bodies`. Of
    /// these, only `root` is called from outside. `env` is the checked
    /// environment; its barrier view hides recursive bodies.
    ///
    /// A source body shows a divisor only as a parameter, so the first pass
    /// keeps too much. It drops no fault but that of a recursive result that no
    /// run reads, so what it leaves decides which recursive definitions can really
    /// fault, and whether any can. Where it wrote such a result in its place, the
    /// next pass has to do the same, so that one still keeps to the order of faults.
    pub(crate) fn of(
        env: &GlobalEnv,
        barrier: &GlobalEnv,
        root: GlobalId,
        bodies: &[(GlobalId, &Term)],
        folds: &BTreeSet<GlobalId>,
        host_tree: GlobalId,
        kept: &KeptFunctions,
        families: ChoiceFamilies,
    ) -> Self {
        let Reach { partial, .. } = Reach::of_primitives(env);
        let types = type_valued(env);
        let start = |unknown_calls| Reach {
            partial: partial.clone(),
            definitions: BTreeSet::new(),
            types: types.clone(),
            unknown_calls,
            folds: false,
            runs_after: None,
            hands_on: BTreeMap::new(),
            results: RefCell::default(),
            defined: Defined::default(),
            harmless: Parameters::new(),
        };
        let sources = start(false).close(env, &BTreeMap::new());
        if !bodies.iter().any(|(_, body)| sources.mentions(env, 0, body)) {
            return Self::default();
        }
        let start_all = |harmless: &Parameters| Reach {
            hands_on: hands_on(env, harmless),
            ..start(true)
        };
        let defined = Defined::default();
        let widest = KeptWork {
            faults: Reach {
                defined: defined.clone(),
                ..start_all(&Parameters::new())
                    .close(env, &BTreeMap::new())
                    .count_arguments(env, &BTreeMap::new())
            },
            host_tree: Some(host_tree),
            once: true,
            kept: KeptFunctions {
                answers: kept.answers.clone(),
                absent: kept.absent.clone(),
                ..KeptFunctions::default()
            },
            choice: Some(families),
            folds: folds.clone(),
            defines: true,
            defined,
            ..KeptWork::default()
        };
        let mut memo = ClassifyMemo::new();
        let kept: BTreeMap<GlobalId, Term> = bodies
            .iter()
            .map(|(id, body)| {
                (
                    *id,
                    normalize_runtime_body(
                        barrier,
                        env,
                        &mut Context::new(),
                        body,
                        folds,
                        &widest,
                        &mut memo,
                    ),
                )
            })
            .collect();
        let direct = start(false);
        let can_fault = kept.values().any(|body| direct.mentions(env, 0, body));
        if !can_fault && !widest.placed.get() {
            return Self::default();
        }
        let kept = with_those_they_name(env, kept);
        let all = function_parameters(env, root, &kept);
        Self::with_harmless(env, &kept, all, start_all)
    }

    /// Fill in `runs_after`, reading `reduced` in place of the source where it
    /// has a body.
    fn count_arguments(mut self, env: &GlobalEnv, reduced: &BTreeMap<GlobalId, Term>) -> Self {
        let bodies = env.decls().filter_map(|decl| match decl {
            Decl::Transparent { id, ty, body, .. } if self.definitions.contains(id) => {
                let body = reduced.get(id).unwrap_or(body);
                Some((*id, not_with_fewer(env, ty, body), body))
            }
            _ => None,
        });
        let after = fewest_arguments(bodies, |after, id, body, applied| {
            let _marked = self.mark(0, &self.harmless_in(id, body));
            self.runs(env, after, 0, body, applied)
        });
        self.runs_after = Some(after);
        self
    }

    /// Whether evaluating `t`, and then applying its value to `applied`
    /// arguments that are values already, does this work.
    /// `t` stands under `depth` binders.
    fn runs(
        &self,
        env: &GlobalEnv,
        after: &BTreeMap<GlobalId, usize>,
        depth: usize,
        t: &Term,
        applied: usize,
    ) -> bool {
        let results = &self.results.borrow();
        self.runs_in(env, after, Place { depth, results }, t, applied)
    }

    fn runs_in(
        &self,
        env: &GlobalEnv,
        after: &BTreeMap<GlobalId, usize>,
        scope: Place,
        t: &Term,
        applied: usize,
    ) -> bool {
        let runs = |t: &Term, applied: usize| self.runs_in(env, after, scope, t, applied);
        let under = |t: &Term, applied: usize| self.runs_in(env, after, scope.under(1), t, applied);
        let mentions = |t: &Term| self.mentions_in(env, scope, t);
        match t {
            Term::Lam(_, x) => applied > 0 && under(x, applied - 1),
            Term::Ascript(x, _) | Term::Cast(_, _, _, x) | Term::J(_, x, _) => runs(x, applied),
            Term::Pair(a, b) => runs(a, 0) || runs(b, 0),
            Term::Proj1(x) | Term::Proj2(x) => {
                runs(x, 0) || (applied > 0 && (self.unknown_calls || mentions(x)))
            }
            Term::QuotClass(x) | Term::TruncProj(x) => runs(x, 0),
            Term::Let { val, body, .. } if matches!(**val, Term::Lam(..)) && !mentions(val) => {
                let mut results = scope.results.clone();
                results.insert(scope.depth, NEVER);
                let results = &results;
                let scope = Place { results, ..scope }.under(1);
                self.runs_in(env, after, scope, body, applied)
            }
            Term::Let { val, body, .. } => runs(val, 0) || under(body, applied),
            Term::Elim {
                fam,
                motive,
                methods,
                scrut,
                ..
            } => {
                // Evidence that is not a result itself is written out here, and the arms
                // read the results that it holds.
                let evidence = evidence_of(env, scope, *fam, scrut).or_else(|| {
                    let built = env.all_support_origin(*fam).is_some() && mentions(scrut);
                    built.then_some(ResultOf {
                        needs: 0,
                        fold: None,
                    })
                });
                (self.folds && uses_induction(env, *fam, methods))
                    || (evidence.is_none() && runs(scrut, 0))
                    || match known_method_binders(env, *fam, methods) {
                        Some(binders) if !uses_induction(env, *fam, methods) => {
                            let arms = arm_results(env, *fam, methods.len(), evidence, None);
                            self.an_arm_runs(env, after, scope, methods, &binders, &arms, applied)
                        }
                        Some(binders) => self
                            .fold_needs(
                                env,
                                after,
                                scope,
                                (*fam, motive, methods, &binders),
                                evidence,
                                applied,
                            )
                            .is_some_and(|needed| applied >= needed),
                        None => methods.iter().any(mentions),
                    }
            }
            Term::QuotElim { method, scrut, .. } => runs(scrut, 0) || runs(method, applied + 1),
            Term::Var(i) => {
                (self.unknown_calls && applied > 0 && !scope.is_harmless(&self.defined, !self.partial.is_empty(), *i))
                    || scope.needs(*i).is_some_and(|needed| applied >= needed)
            }
            Term::Const { .. } | Term::App(..) => {
                let (head, args) = peel_app(t);
                if matches!(head, Term::IndFormer { .. })
                    || matches!(&head, Term::Const { id, .. } if self.types.contains(id))
                {
                    return false;
                }
                // A container's evidence only holds its children's results.
                if matches!(&head, Term::Constructor { id, .. } if is_evidence(env, *id)) {
                    return false;
                }
                let (beyond, applied) = (applied, args.len() + applied);
                args.iter().any(|a| runs(a, 0))
                    || match &head {
                        Term::Const { id, .. } if self.partial.contains(id) => {
                            applied > 1 && !args.get(1).is_some_and(|d| is_nonzero_literal(env, d))
                        }
                        Term::Const { id, .. } => match after.get(id) {
                            Some(needed) => applied >= *needed,
                            // It does no such work itself, but it can call a
                            // function it was given: one of these arguments, or
                            // one from outside `t`. A primitive has no body to
                            // ask, so it may call any of its arguments.
                            None => {
                                let calls = self.hands_on.get(id);
                                let outside =
                                    beyond > 0 || args.iter().any(|a| has_free_var(a, 0));
                                calls.is_none_or(|needed| applied >= *needed)
                                    && (args.iter().any(mentions)
                                        || (calls.is_some() && self.unknown_calls && outside))
                            }
                        },
                        Term::Constructor { .. } => false,
                        head => runs(head, applied),
                    }
            }
            _ => false,
        }
    }

    /// Whether an arm of a match does this work once it has its binders and
    /// `applied` arguments. `results` are the recursive results each arm binds.
    fn an_arm_runs(
        &self,
        env: &GlobalEnv,
        after: &BTreeMap<GlobalId, usize>,
        scope: Place,
        methods: &[Term],
        binders: &[usize],
        results: &[Results],
        applied: usize,
    ) -> bool {
        methods.iter().zip(binders).zip(results).any(|((method, binders), arm)| {
            let mut results = Cow::Borrowed(scope.results);
            for (binder, needed) in arm {
                results.to_mut().insert(scope.depth + binder, *needed);
            }
            let scope = Place {
                results: &results,
                ..scope
            };
            self.runs_in(env, after, scope, method, binders + applied)
        })
    }

    /// How many arguments the value of a match that recurs needs before one of
    /// its arms does this work, if any arm can, up to what its type and arms
    /// show or `applied`. An arm that reads the match's own recursive result
    /// does what the match does, so the count falls until no arm needs fewer.
    /// `evidence` is the recursive result that is matched on.
    fn fold_needs(
        &self,
        env: &GlobalEnv,
        after: &BTreeMap<GlobalId, usize>,
        scope: Place,
        (fam, motive, methods, binders): (GlobalId, &Term, &[Term], &[usize]),
        evidence: Option<ResultOf>,
        applied: usize,
    ) -> Option<usize> {
        let shown = methods
            .iter()
            .zip(binders)
            .map(|(method, binders)| leading_lambdas(method).saturating_sub(*binders))
            .chain([leading_arrows(motive_result(motive))])
            .max()
            .unwrap_or(0);
        let mut fewest = None;
        loop {
            let arms = arm_results(env, fam, methods.len(), evidence, fewest);
            let below = fewest.unwrap_or(shown.max(applied) + 1);
            let runs = |n: &usize| self.an_arm_runs(env, after, scope, methods, binders, &arms, *n);
            match (0..below).find(runs) {
                Some(fewer) => fewest = Some(fewer),
                None => return fewest,
            }
        }
    }

    /// The binders of each arm of a match, by position, that are recursive
    /// results which do this work, with what each needs.
    fn arm_results_at(
        &self,
        env: &GlobalEnv,
        depth: usize,
        fam: GlobalId,
        motive: &Term,
        methods: &[Term],
        scrut: &Term,
    ) -> Vec<Results> {
        let Some(after) = &self.runs_after else {
            return vec![Results::new(); methods.len()];
        };
        let results = &self.results.borrow();
        let scope = Place { depth, results };
        let evidence = evidence_of(env, scope, fam, scrut);
        let own = known_method_binders(env, fam, methods)
            .filter(|_| uses_induction(env, fam, methods))
            .and_then(|binders| {
                let fold = (fam, motive, methods, &binders[..]);
                self.fold_needs(env, after, scope, fold, evidence, 0)
            });
        arm_results(env, fam, methods.len(), evidence, own)
    }

    /// Add every definition that reaches a member, reading `reduced` in place
    /// of the source where it has a body.
    fn close(mut self, env: &GlobalEnv, reduced: &BTreeMap<GlobalId, Term>) -> Self {
        loop {
            let found: Vec<GlobalId> = env
                .decls()
                .filter_map(|decl| match decl {
                    Decl::Transparent { id, body, .. }
                        if !self.definitions.contains(id) && !self.types.contains(id) =>
                    {
                        let body = reduced.get(id).unwrap_or(body);
                        let _marked = self.mark(0, &self.harmless_in(*id, body));
                        self.mentions(env, 0, body).then_some(*id)
                    }
                    _ => None,
                })
                .collect();
            if found.is_empty() {
                return self;
            }
            self.definitions.extend(found);
        }
    }

    /// Whether running `t`, or a function inside its value, does this work.
    /// Types, motives and proofs are not run.
    /// `t` stands under `depth` binders.
    fn mentions(&self, env: &GlobalEnv, depth: usize, t: &Term) -> bool {
        let results = &self.results.borrow();
        self.mentions_in(env, Place { depth, results }, t)
    }

    fn mentions_in(&self, env: &GlobalEnv, scope: Place, t: &Term) -> bool {
        let mentions = |t: &Term| self.mentions_in(env, scope, t);
        let under = |t: &Term| self.mentions_in(env, scope.under(1), t);
        match t {
            Term::Var(i) => scope.needs(*i).is_some(),
            Term::Const { id, .. } => self.partial.contains(id) || self.definitions.contains(id),
            Term::App(f, a) => {
                let head = application_head(f);
                if matches!(head, Term::IndFormer { .. })
                    || matches!(head, Term::Const { id, .. } if self.types.contains(id))
                {
                    return false;
                }
                if let Term::App(op, dividend) = f.as_ref() {
                    if matches!(op.as_ref(), Term::Const { id, .. } if self.partial.contains(id))
                        && is_nonzero_literal(env, a)
                    {
                        return mentions(dividend);
                    }
                }
                (self.unknown_calls
                    && (matches!(head, Term::Var(i) if !scope.is_harmless(&self.defined, !self.partial.is_empty(), *i))
                        || (!self.hands_on.is_empty() && self.calls_given(env, scope, t))))
                    || mentions(f)
                    || mentions(a)
            }
            Term::Lam(_, x) => under(x),
            Term::Ascript(x, _)
            | Term::Cast(_, _, _, x)
            | Term::J(_, x, _)
            | Term::Proj1(x)
            | Term::Proj2(x)
            | Term::QuotClass(x)
            | Term::TruncProj(x) => mentions(x),
            Term::Pair(a, b) => mentions(a) || mentions(b),
            Term::Let { val, body, .. } if matches!(**val, Term::Lam(..)) && !mentions(val) => {
                let mut results = scope.results.clone();
                results.insert(scope.depth, NEVER);
                let results = &results;
                let scope = Place { results, ..scope }.under(1);
                self.mentions_in(env, scope, body)
            }
            Term::Let { val, body, .. } => mentions(val) || under(body),
            Term::Elim { fam, methods, scrut, .. } => {
                (self.folds && uses_induction(env, *fam, methods))
                    || mentions(scrut)
                    || methods.iter().any(mentions)
            }
            Term::QuotElim { method, scrut, .. } => {
                mentions(method) || mentions(scrut)
            }
            _ => false,
        }
    }

    /// Whether evaluating `t` can call a function that `t` does not define, by what
    /// [`Self::hands_on`] says of the definitions.
    fn calls_given(&self, env: &GlobalEnv, scope: Place, t: &Term) -> bool {
        let harmless = |i: usize| scope.is_harmless(&self.defined, !self.partial.is_empty(), i);
        calls_given(env, &self.hands_on, &harmless, t, 0)
    }

    /// Mark the binders of an arm that are recursive results, by position, for
    /// as long as the guard lives. The arm's first binder goes to level `depth`.
    fn mark(&self, depth: usize, arm: &Results) -> Marked<'_> {
        let levels: Vec<usize> = arm.keys().map(|binder| depth + binder).collect();
        let marks = levels.iter().copied().zip(arm.values().copied());
        self.results.borrow_mut().extend(marks);
        Marked { of: self, levels }
    }

    /// Whether a call of the function `f` with `applied` arguments does this work.
    fn call_reaches(&self, env: &GlobalEnv, depth: usize, f: &Term, applied: usize) -> bool {
        match &self.runs_after {
            Some(after) => self.runs(env, after, depth, f, applied),
            None => self.mentions(env, depth, f),
        }
    }

    /// Whether evaluating `t` to a value does this work. A function that would
    /// do it when called is already a value.
    fn evaluation_reaches(&self, env: &GlobalEnv, depth: usize, t: &Term) -> bool {
        if let Some(after) = &self.runs_after {
            return self.runs(env, after, depth, t, 0);
        }
        match t {
            Term::Lam(..) => false,
            Term::Ascript(x, _) => self.evaluation_reaches(env, depth, x),
            Term::Pair(a, b) => {
                self.evaluation_reaches(env, depth, a) || self.evaluation_reaches(env, depth, b)
            }
            Term::Const { .. } | Term::App(..) => {
                let (args, waits) = application_arguments(env, t);
                if waits {
                    args.into_iter().any(|a| self.evaluation_reaches(env, depth, a))
                } else {
                    self.mentions(env, depth, t)
                }
            }
            _ => self.mentions(env, depth, t),
        }
    }
}

/// Recursive results marked for one arm; dropping it takes the marks away.
struct Marked<'a> {
    of: &'a Reach,
    levels: Vec<usize>,
}

impl Drop for Marked<'_> {
    fn drop(&mut self) {
        let mut results = self.of.results.borrow_mut();
        for level in &self.levels {
            results.remove(level);
        }
    }
}

/// One above the arguments that the type `ty` or the `body` shows, for a definition that
/// does not do what is asked with any number of them. The type may end in a name for a
/// function type.
fn not_with_fewer(env: &GlobalEnv, ty: &Term, body: &Term) -> usize {
    let mut answer = ty;
    while let Term::Pi(_, codomain) = answer {
        answer = codomain;
    }
    let arrows = match application_head(answer) {
        Term::Const { .. } => domains_of(env, ty, usize::MAX).len(),
        _ => leading_arrows(ty),
    };
    arrows.max(leading_lambdas(body)) + 1
}

/// For each definition, the fewest arguments with which its body `does` what is
/// asked, given the counts of the others. Each count starts at the most that it can be,
/// as [`not_with_fewer`] says, and they fall until none can fall further.
fn fewest_arguments<'t>(
    definitions: impl Iterator<Item = (GlobalId, usize, &'t Term)>,
    does: impl Fn(&BTreeMap<GlobalId, usize>, GlobalId, &Term, usize) -> bool,
) -> BTreeMap<GlobalId, usize> {
    let mut counts = BTreeMap::new();
    let mut bodies = Vec::new();
    for (id, most, body) in definitions {
        counts.insert(id, most);
        bodies.push((id, body));
    }
    loop {
        let fallen: Vec<(GlobalId, usize)> = bodies
            .iter()
            .filter_map(|(id, body)| {
                (0..counts[id])
                    .find(|applied| does(&counts, *id, body, *applied))
                    .map(|applied| (*id, applied))
            })
            .collect();
        if fallen.is_empty() {
            return counts;
        }
        counts.extend(fallen);
    }
}

/// For every definition, how many arguments a call needs before its body calls
/// a function it was given, if that is not one of the `harmless` parameters.
fn hands_on(env: &GlobalEnv, harmless: &Parameters) -> BTreeMap<GlobalId, usize> {
    let definitions = env.decls().filter_map(|decl| match decl {
        Decl::Transparent { id, ty, body, .. } => Some((*id, not_with_fewer(env, ty, body), body)),
        _ => None,
    });
    fewest_arguments(definitions, |hands_on, id, mut body, mut applied| {
        // Inside its first parameters, so that each is a variable here.
        let mut entered = 0usize;
        while let (Term::Lam(_, inner), 1..) = (body, applied) {
            (body, applied, entered) = (inner, applied - 1, entered + 1);
        }
        let harmless = harmless.get(&id);
        let harmless = |i: usize| {
            let at = entered.checked_sub(i + 1);
            harmless.zip(at).is_some_and(|(of, at)| of.contains_key(&at))
        };
        calls_given(env, hands_on, &harmless, body, applied)
    })
}

/// Whether applying the value of `t` to `applied` arguments can call a function
/// that `t` does not define: a variable, unless it is `harmless`, or one taken out of a
/// pair. The arguments and scrutinees inside `t` are separate questions.
fn calls_given(
    env: &GlobalEnv,
    hands_on: &BTreeMap<GlobalId, usize>,
    harmless: &dyn Fn(usize) -> bool,
    t: &Term,
    applied: usize,
) -> bool {
    let calls = |t: &Term, applied: usize| calls_given(env, hands_on, harmless, t, applied);
    let under = |t: &Term, applied: usize| {
        let harmless = |i: usize| i.checked_sub(1).is_some_and(harmless);
        calls_given(env, hands_on, &harmless, t, applied)
    };
    match t {
        Term::Var(i) => applied > 0 && !harmless(*i),
        Term::Proj1(_) | Term::Proj2(_) => applied > 0,
        Term::Lam(_, x) => applied > 0 && under(x, applied - 1),
        Term::Ascript(x, _) | Term::Cast(_, _, _, x) | Term::J(_, x, _) => calls(x, applied),
        Term::Let { body, .. } => under(body, applied),
        Term::Elim { fam, methods, .. } => known_method_binders(env, *fam, methods)
            .is_none_or(|binders| {
                methods
                    .iter()
                    .zip(binders)
                    .any(|(method, binders)| calls(method, binders + applied))
            }),
        Term::QuotElim { method, .. } => calls(method, applied + 1),
        Term::Const { .. } | Term::App(..) => {
            let (head, args) = peel_app(t);
            let (beyond, applied) = (applied, args.len() + applied);
            match &head {
                Term::Const { id, .. } => {
                    hands_on.get(id).is_some_and(|needed| applied >= *needed)
                        && (beyond > 0 || args.iter().any(|a| has_free_var(a, 0)))
                }
                Term::Constructor { .. } | Term::IndFormer { .. } => false,
                head => calls(head, applied),
            }
        }
        _ => false,
    }
}

/// Every constant `t` names where it runs.
fn named_constants(t: &Term, found: &mut BTreeSet<GlobalId>) {
    for_each_named(t, &mut |id| {
        found.insert(id);
    });
}

/// `found` gets each constant that `t` names where it runs, once for each place.
fn for_each_named(t: &Term, found: &mut dyn FnMut(GlobalId)) {
    match t {
        Term::Const { id, .. } => found(*id),
        Term::Lam(_, x)
        | Term::Ascript(x, _)
        | Term::Cast(_, _, _, x)
        | Term::J(_, x, _)
        | Term::Proj1(x)
        | Term::Proj2(x)
        | Term::QuotClass(x)
        | Term::TruncProj(x) => for_each_named(x, found),
        Term::App(a, b) | Term::Pair(a, b) => {
            for_each_named(a, found);
            for_each_named(b, found);
        }
        Term::Let { val, body, .. } => {
            for_each_named(val, found);
            for_each_named(body, found);
        }
        Term::Elim { methods, scrut, .. } => {
            for_each_named(scrut, found);
            methods.iter().for_each(|m| for_each_named(m, found));
        }
        Term::QuotElim { method, scrut, .. } => {
            for_each_named(method, found);
            for_each_named(scrut, found);
        }
        _ => {}
    }
}

fn leading_arrows(mut ty: &Term) -> usize {
    let mut count = 0;
    while let Term::Pi(_, codomain) = ty {
        (count, ty) = (count + 1, codomain);
    }
    count
}

pub(crate) fn leading_lambdas(mut t: &Term) -> usize {
    let mut count = 0;
    while let Term::Lam(_, body) = t {
        (count, t) = (count + 1, body);
    }
    count
}

/// Whether `method` reads the argument it takes after `earlier` others. One that
/// is not written as a function that far counts as reading it.
fn reads_argument(method: &Term, earlier: usize) -> bool {
    let mut body = method;
    for _ in 0..=earlier {
        let Term::Lam(_, inner) = body else {
            return true;
        };
        body = inner;
    }
    runtime_uses(body, 0) > 0
}

fn application_head(mut t: &Term) -> &Term {
    while let Term::App(f, _) = t {
        t = f;
    }
    t
}

/// The arguments of `t`'s spine, and whether they only build a value: the head
/// is a constructor, or a constant whose type still expects an argument.
fn application_arguments<'t>(env: &GlobalEnv, t: &'t Term) -> (Vec<&'t Term>, bool) {
    let mut args = Vec::new();
    let mut head = t;
    while let Term::App(f, a) = head {
        args.push(a.as_ref());
        head = f;
    }
    args.reverse();
    let waits = match head {
        Term::Constructor { .. } => true,
        Term::Const { id, .. } => env
            .const_type(*id)
            .is_some_and(|(_, ty)| leading_arrows(&ty) > args.len()),
        _ => false,
    };
    (args, waits)
}

fn is_nonzero_literal(env: &GlobalEnv, t: &Term) -> bool {
    match t {
        Term::Ascript(x, _) => is_nonzero_literal(env, x),
        Term::IntLit(n) => *n != num_bigint::BigInt::from(0u8),
        Term::Const { id, .. } => env
            .transparent_body(*id)
            .is_some_and(|(_, body)| is_nonzero_literal(env, &body)),
        _ => false,
    }
}

/// The scope of a term being normalized, in two views. A kept binding is a
/// definition where a term is typed: its body was admitted with the value in
/// place of the variable, and one type may spell the value where another names
/// it. It is an assumption where a term is reduced, because reducing the
/// variable would undo the binding. As a [`Context`] it is the typing view.
#[derive(Clone)]
struct Scope {
    types: Context,
    run: Context,
    /// [`KeptWork::defined`]. A level leaves it with its variable.
    defined: Defined,
}

impl std::ops::Deref for Scope {
    type Target = Context;

    fn deref(&self) -> &Context {
        &self.types
    }
}

impl Scope {
    fn of(ctx: &Context) -> Self {
        Self {
            types: ctx.clone(),
            run: ctx.clone(),
            defined: Defined::default(),
        }
    }

    /// The same for a body that is normalized with `work`.
    fn for_work(ctx: &Context, work: &KeptWork) -> Self {
        Self {
            defined: work.defined.clone(),
            ..Self::of(ctx)
        }
    }

    /// Enter what `kept` binds.
    fn keep(&mut self, env: &GlobalEnv, kept: &Kept) {
        self.bind(env, &kept.ty, &kept.written);
        if kept.function {
            self.defined.borrow_mut().insert(self.len() - 1, kept.faults);
        }
    }

    fn push(&mut self, ty: Term) {
        self.defined.borrow_mut().remove(&self.types.len());
        self.run.push(ty.clone());
        self.types.push(ty);
    }

    /// Enter the body of `let _ : ty = val`. A value that the kernel does not
    /// accept at `ty` stays an assumption in both views, so that typing can
    /// refuse a term and never admits one.
    fn bind(&mut self, env: &GlobalEnv, ty: &Term, val: &Term) {
        self.defined.borrow_mut().remove(&self.types.len());
        self.run.push(ty.clone());
        // In short form, so that the value has one spelling here and in a proof about it
        // (`short_proofs`). If the kernel does not accept that, as the value is written.
        let short_ty = take_pair_projections(ty);
        let mut define = |ty: &Term, val: &Term| {
            self.types.define(env, ty.clone(), val.clone()).or_else(|_| {
                // The value's motives lost their ascriptions, as in `infer_node`. The type can
                // name a part of a written-out pair, as in `keep_bindings`.
                let hinted = reascribe_motives(env, &mut self.types.clone(), val)?;
                self.types.define(env, short_ty.clone(), hinted)
            })
        };
        let defined = define(&short_ty, &take_pair_projections(val)).or_else(|_| define(ty, val));
        if let Err(error) = defined {
            debug_assert!(false, "a kept value does not have its type: {error}");
            self.types.push(ty.clone());
        }
    }

    fn pop(&mut self) {
        self.truncate(self.types.len() - 1);
    }

    fn truncate(&mut self, len: usize) {
        self.run.truncate(len);
        self.types.truncate(len);
        self.defined.borrow_mut().split_off(&len);
    }
}

/// The most bindings that sharing the fields of one value may add. Each is a `let`
/// around the rest of the body, and every function made there captures those it reads,
/// so many of them cost time and memory in the native build. A value that needs more
/// is written at each use, fields and all.
const MOST_SHARED_FIELDS: usize = 64;

/// Weak-head reduction in the reference evaluator's order (`42 §3`): the same
/// reductions as the kernel's, except that a computation which can fault is
/// bound where it runs instead of being substituted away or postponed, and a
/// repeated call that leads back to the definition being normalized is bound
/// once instead of being copied to each use. With `once`, so is every other
/// repeated argument that still computes.
struct StrictHead<'a> {
    env: &'a GlobalEnv,
    /// Where the body was admitted. Every question about a type is asked here:
    /// a type can need a recursive function unfolded, and in `env` it would
    /// have no answer. Terms are reduced in `env` only.
    checked: &'a GlobalEnv,
    work: &'a KeptWork,
    /// [`KeptWork::once`], or off where no binding may stand.
    once: bool,
    /// Whether a choice between functions is kept as data.
    choices: bool,
    /// Whether a recursive result that is read inside another match with results of its own
    /// is bound in front of that.
    in_front: bool,
}

/// A kept binding: its type and value, each scoped under the ones before it.
#[derive(Clone)]
struct Kept {
    ty: Term,
    val: Term,
    /// `val` as the program wrote it, before it was reduced. A type around the binding can
    /// name the value too, and spells it like this, so this is what the scope defines the
    /// variable as: compared with `val`, the kernel would compute both. Whatever moves `ty`
    /// and `val` to another scope moves this too.
    written: Term,
    /// Kept only so that the value is not computed again. It cannot fault, so it
    /// may also run later, or not at all.
    only_once: bool,
    /// Kept for the arms of a stuck match. The match is given it later, so one
    /// use here becomes one in each arm that reads it.
    for_arms: bool,
    /// A function that becomes a definition ([`define_functions`](defined_functions::define_functions)). It is never written
    /// back: nothing would reduce its call then.
    function: bool,
    /// Whether a call of that function can fault.
    faults: bool,
}

impl StrictHead<'_> {
    /// Reduce `t`. Leaves `ctx` extended by the returned bindings, which scope
    /// the returned head.
    fn head(&self, ctx: &mut Scope, t: &Term) -> (Vec<Kept>, Term) {
        let env = self.env;
        let mut kept = Vec::new();
        let mut cur = t.clone();
        loop {
            if self.work.copies.get() == Some(0) {
                return (kept, cur);
            }
            if !self.once && !self.work.mentions(env, ctx, &cur) {
                return (kept, whnf_admitted(env, self.checked, ctx, &cur));
            }
            match cur {
                Term::Ascript(x, _) => cur = *x,
                Term::Let { ty, val, body } => {
                    return self.enter(ctx, kept, *val, *ty, *body);
                }
                Term::App(..) => {
                    let depth = ctx.len();
                    let (f, args) = peel_app(&cur);
                    let f = self.reduce(ctx, &mut kept, &f);
                    let by = (ctx.len() - depth) as i64;
                    let f = self.with_parameters(ctx, f, args.len());
                    let mut args = args.iter().map(|a| weaken(a, by));
                    let apply =
                        |f: Term, args: &mut dyn Iterator<Item = Term>| args.fold(f, Term::app);
                    if let Term::Lam(dom, body) = f {
                        let first = args.next().expect("an application has an argument");
                        // The later arguments run after this one and before the
                        // body, so they go with the body.
                        let body = apply(*body, &mut args.map(|a| weaken(&a, 1)));
                        return self.enter(ctx, kept, first, *dom, body);
                    }
                    cur = apply(f, &mut args);
                    cur = self.settle_functions(ctx, &mut kept, cur);
                    cur = self.open_functions(ctx, &mut kept, cur);
                    cur = self.share_among_arms(ctx, &mut kept, cur);
                    if self.work.faults.mentions(env, ctx.len(), &cur) {
                        return (kept, cur);
                    }
                    return (kept, whnf_admitted(env, self.checked, ctx, &cur));
                }
                // A finished value stays a reference. What looks at it asks `looked_at`.
                Term::Const { id, .. } if self.work.kept.is_constant(id) => return (kept, cur),
                Term::Const { id, ref level_args } => match env.transparent_body(id) {
                    Some((params, body)) => cur = subst_levels(&body, &params, level_args),
                    None => return (kept, cur),
                },
                Term::Proj1(ref pair) | Term::Proj2(ref pair) => {
                    let first = matches!(cur, Term::Proj1(_));
                    let ty = infer_node(self.checked, ctx, pair).ok();
                    let depth = ctx.len();
                    let p = self.reduce(ctx, &mut kept, pair);
                    let ty = ty.map(|ty| weaken(&ty, (ctx.len() - depth) as i64));
                    match self.settle(ctx, &mut kept, p, ty, &self.work.faults) {
                        Term::Pair(a, b) => cur = if first { *a } else { *b },
                        p => {
                            return (
                                kept,
                                if first {
                                    Term::proj1(p)
                                } else {
                                    Term::proj2(p)
                                },
                            )
                        }
                    }
                }
                Term::Elim {
                    fam,
                    level_args,
                    params,
                    motive,
                    methods,
                    indices,
                    scrut,
                } => {
                    let depth = ctx.len();
                    let s = self.reduce(ctx, &mut kept, &scrut);
                    let s = self.looked_at(ctx, &mut kept, s);
                    let (con, _) = peel_app(&s);
                    let method = match con {
                        Term::Constructor { id, .. } => {
                            env.constructor(id).filter(|(ind, _)| ind.id == fam)
                        }
                        _ => None,
                    };
                    let s = if method.is_some() {
                        self.settle(ctx, &mut kept, s, None, &self.work.faults)
                    } else {
                        s
                    };
                    let by = (ctx.len() - depth) as i64;
                    let w = |ts: &[Term]| ts.iter().map(|t| weaken(t, by)).collect::<Vec<_>>();
                    let (params, methods, indices) = (w(&params), w(&methods), w(&indices));
                    let motive = weaken(&motive, by);
                    if let Some((ind, k)) = method {
                        if let Ok(reduct) = iota_reduct_in(
                            env,
                            ctx,
                            ind,
                            k,
                            &level_args,
                            &params,
                            &motive,
                            &methods,
                            &peel_app(&s).1,
                        ) {
                            let values = indices.iter().chain([&s]).cloned();
                            let answer = values.fold(motive.clone(), Term::app);
                            if !self.keeps_fold(ctx, fam, k, &reduct, &answer) {
                                cur = self.with_results_in_place(ctx, fam, k, reduct);
                                continue;
                            }
                        }
                    }
                    let stuck = Term::Elim {
                        fam,
                        level_args,
                        params,
                        motive: Box::new(motive),
                        methods,
                        indices,
                        scrut: Box::new(s),
                    };
                    return self.head_of_stuck_match(ctx, kept, stuck);
                }
                Term::Cast(a, b, e, x) => {
                    let depth = ctx.len();
                    let x = self.reduce(ctx, &mut kept, &x);
                    let w = |t: &Term| Box::new(weaken(t, (ctx.len() - depth) as i64));
                    let cast = Term::Cast(w(&a), w(&b), w(&e), Box::new(x));
                    return (kept, whnf_admitted(env, self.checked, ctx, &cast));
                }
                Term::J(m, d, e) => {
                    let depth = ctx.len();
                    let d = self.reduce(ctx, &mut kept, &d);
                    let w = |t: &Term| Box::new(weaken(t, (ctx.len() - depth) as i64));
                    let j = Term::J(w(&m), Box::new(d), w(&e));
                    return (kept, whnf_admitted(env, self.checked, ctx, &j));
                }
                Term::QuotElim {
                    motive,
                    method,
                    respect,
                    scrut,
                } => {
                    let depth = ctx.len();
                    let s = self.reduce(ctx, &mut kept, &scrut);
                    let w = |t: &Term| Box::new(weaken(t, (ctx.len() - depth) as i64));
                    let method = w(&method);
                    match s {
                        Term::QuotClass(x) | Term::TruncProj(x) => cur = Term::App(method, x),
                        s => {
                            return (
                                kept,
                                Term::QuotElim {
                                    motive: w(&motive),
                                    method,
                                    respect: w(&respect),
                                    scrut: Box::new(s),
                                },
                            )
                        }
                    }
                }
                _ => return (kept, cur),
            }
        }
    }

    /// Whether a fold over a known `node` stays a fold: `reduct`, which would take its place,
    /// gives the method evidence of a container that is known only at run time.
    /// Native code would build that evidence as a value, with the results of all children
    /// computed in it, though a run reads each only where it is named (`42 §3.3`). This is
    /// asked only of results that can fault, and of a fold that answers data.
    fn keeps_fold(
        &self,
        ctx: &Scope,
        fam: GlobalId,
        k: usize,
        reduct: &Term,
        answer: &Term,
    ) -> bool {
        let faults = &self.work.faults;
        let Some(family) = self
            .env
            .inductive(fam)
            .filter(|_| !faults.partial.is_empty())
        else {
            return false;
        };
        let fields = family.constructors[k].args.len();
        let waits = |result: &Term| {
            faults.mentions(self.env, ctx.len(), result) && self.awaits_container(ctx, result)
        };
        peel_app(reduct).1.iter().skip(fields).any(waits) && self.bindable(ctx, answer)
    }

    /// Whether `result` is evidence that is not written out to its end, at any depth: a
    /// container in it is known only at run time. A child's result is no evidence. Its type
    /// says so, and it is not reduced for that: a method that reads a result twice would be
    /// reduced twice at each level.
    fn awaits_container(&self, ctx: &Scope, result: &Term) -> bool {
        if self.is_childs_data(ctx, result) {
            return false;
        }
        match whnf_admitted(self.env, self.checked, ctx, result) {
            Term::Pair(a, b) => self.awaits_container(ctx, &a) || self.awaits_container(ctx, &b),
            // A fold over a container that makes evidence.
            Term::Elim { motive, .. } => {
                matches!(application_head(motive_result(&motive)), Term::IndFormer { id, .. }
                    if self.checked.all_support_origin(*id).is_some())
            }
            evidence @ Term::App(..) => {
                let (head, args) = peel_app(&evidence);
                matches!(head, Term::Constructor { id, .. } if is_evidence(self.checked, id))
                    && args.iter().any(|part| self.awaits_container(ctx, part))
            }
            _ => false,
        }
    }

    /// Whether `result` is a fold whose motive answers a primitive type, a pair, or a family
    /// that is no evidence. Only the type is reduced for that. Where the motive does not show
    /// it, the answer is no. No fold that answers a pair is evidence: a field that is a pair
    /// has a written pair of results.
    fn is_childs_data(&self, ctx: &Scope, result: &Term) -> bool {
        let Term::Elim { motive, .. } = result else {
            return false;
        };
        let mut ctx = ctx.types.clone();
        let mut answer = &**motive;
        while let Term::Ascript(x, _) | Term::Lam(_, x) = answer {
            if let Term::Lam(domain, _) = answer {
                ctx.push((**domain).clone());
            }
            answer = x;
        }
        match application_head(&whnf(self.checked, &ctx, answer)) {
            Term::IndFormer { id, .. } => self.checked.all_support_origin(*id).is_none(),
            Term::Const { id, .. } => self.checked.transparent_body(*id).is_none(),
            Term::Sigma(..) => true,
            _ => false,
        }
    }

    /// `reduct`, a method applied to the fields of constructor `k` and to the recursive
    /// results, with each result that can fault written where the method reads it. As
    /// an argument it would be evaluated before the method, also if no run reads it
    /// (`42 §3.3`). One that a run can read again is bound first, as
    /// [`bind_where_read`] can.
    fn with_results_in_place(
        &self,
        ctx: &mut Scope,
        fam: GlobalId,
        k: usize,
        reduct: Term,
    ) -> Term {
        let faults = &self.work.faults;
        if faults.partial.is_empty() {
            return reduct;
        }
        let (method, args) = peel_app(&reduct);
        let family = self.env.inductive(fam);
        let fields = family.map_or(0, |family| family.constructors[k].args.len());
        let Some(arm) = results_of_arms(self.env, fam).into_iter().nth(k) else {
            return reduct;
        };
        if leading_lambdas(&method) < args.len() {
            return reduct;
        }
        // The kernel leaves out the hypotheses that the method does not use.
        let binders = args.len();
        let of_evidence = arm.results.iter().map(|(result, _)| *result);
        let of_evidence = of_evidence.filter(|result| *result < fields);
        let depth = ctx.len();
        let results: BTreeSet<_> = of_evidence
            .chain(fields..binders)
            .filter(|result| faults.mentions(self.env, depth, &args[*result]))
            .collect();
        if results.is_empty() {
            return reduct;
        }
        self.work.placed.set(true);
        let mut domains = Vec::new();
        let mut body = method;
        while let (Term::Lam(domain, inner), true) = (&body, domains.len() < binders) {
            let inner = (**inner).clone();
            ctx.push((**domain).clone());
            domains.push((**domain).clone());
            body = inner;
        }
        // All evidence here is written out, so a match on it is reduced next. A match on
        // a child's data can stay; what is written into its arms is a whole term.
        let written_out: Levels = results.iter().map(|result| depth + result).collect();
        for result in results.iter().rev() {
            let index = binders - 1 - result;
            let ty = ctx.lookup(index).map(|ty| weaken(ty, index as i64 + 1));
            if let Some(ty) = ty.filter(|ty| self.is_single(ctx, ty, &args[*result])) {
                let known = Known::new();
                let bound = bind_where_read(self, ctx, &body, index, &ty, &written_out, &known);
                body = bound.unwrap_or(body);
            }
        }
        let mut called = BTreeMap::new();
        for result in &results {
            let index = binders - 1 - result;
            let as_function = self.with_result_called(ctx, &body, index, &args[*result], binders);
            body = if let Some((with_calls, ty)) = as_function {
                called.insert(*result, ty);
                with_calls
            } else {
                with_result_written(&body, index, &args[*result], binders)
            };
        }
        ctx.truncate(depth);
        for (binder, domain) in domains.into_iter().enumerate().rev() {
            body = if let Some(ty) = called.get(&binder) {
                Term::lam(weaken(ty, binder as i64), body)
            } else if results.contains(&binder) {
                // Only types can still name it.
                subst0(&body, &weaken(&args[binder], binder as i64))
            } else {
                Term::lam(domain, body)
            };
        }
        let given = args.into_iter().enumerate();
        let given = given.filter(|(binder, _)| called.contains_key(binder) || !results.contains(binder));
        given.fold(body, |f, (binder, a)| match called.get(&binder) {
            Some(Term::Pi(unit, _)) => {
                Term::app(f, Term::lam((**unit).clone(), weaken(&a, 1)))
            }
            _ => Term::app(f, a),
        })
    }

    /// `body` with a call in place of each read of variable `index`, and the type of the
    /// function that is called, if `result` would be written more than once and holds results
    /// of its own. The function takes a unit and computes the result, so the result is
    /// written once and still computed only by a run that reads it, at each read
    /// ([`Self::defines`]). `body` stands under `binders` more binders than `result`.
    fn with_result_called(
        &self,
        ctx: &Scope,
        body: &Term,
        index: usize,
        result: &Term,
        binders: usize,
    ) -> Option<(Term, Term)> {
        let families = self.work.choice?;
        if !self.once
            || !self.work.defines
            || runtime_uses(body, index) < 2
            || !self.has_results(ctx, result)
        {
            return None;
        }
        // The type has to hold outside the binders, and no type in the body may name the
        // result: there it would be a function.
        let ty = weaken(ctx.lookup(index)?, index as i64 + 1);
        let unread = with_reads_replaced(body, index, &|_, _, _| Term::IntLit(0.into()));
        if mentions_any(&ty, 0, binders) || mentions_any(&unread, index, 1) {
            return None;
        }
        let unit = Term::constructor(families.mkunit, vec![]);
        let with_calls = with_reads_replaced(body, index, &|_, path, at| {
            with_projections(Term::app(Term::var(at), unit.clone()), path)
        });
        let answer = shift(&ty, 1 - binders as i64, 0);
        Some((with_calls, Term::Pi(Box::new(result_parameter(families)), Box::new(answer))))
    }

    /// Whether `result` is a child's data and the child has children of its own.
    fn has_results(&self, ctx: &Scope, result: &Term) -> bool {
        if !self.is_childs_data(ctx, result) {
            return false;
        }
        let Term::Elim { fam, scrut, .. } = result else {
            return false;
        };
        let node = whnf_admitted(self.env, self.checked, ctx, scrut);
        let Term::Constructor { id, .. } = application_head(&node) else {
            return false;
        };
        let arm = self
            .env
            .constructor(*id)
            .and_then(|(_, k)| results_of_arms(self.env, *fam).into_iter().nth(k));
        arm.is_some_and(|arm| !arm.results.is_empty())
    }

    /// Whether `result`, of type `ty`, is one child's data: no evidence, which holds
    /// several, and no pair of results.
    fn is_single(&self, ctx: &Scope, ty: &Term, result: &Term) -> bool {
        let shape = whnf(self.checked, ctx, ty);
        let of_evidence = matches!(application_head(&shape), Term::IndFormer { id, .. }
            if self.checked.all_support_origin(*id).is_some());
        !of_evidence && pair_parts(result).is_none() && self.bindable(ctx, ty)
    }

    /// The arms of a stuck match, with each pair of recursive results that can fault
    /// written as `(p.1, p.2)` where an arm uses it whole. Such a use reads the results
    /// of all children in the pair (`42 §3.3`), and one of its parts can be dropped
    /// later, as [`Self::settle`] knows of a written pair. A projection stays: it reads
    /// what is under it alone.
    fn write_out_pairs(
        &self,
        ctx: &mut Scope,
        fam: GlobalId,
        motive: &Term,
        methods: Vec<Term>,
        scrut: &Term,
    ) -> Vec<Term> {
        let Some(ind) = self.checked.inductive(fam) else {
            return methods;
        };
        let own = |c: &ConstructorDecl| {
            recursive_shapes(self.checked, c, fam, ind.params.len()).unwrap_or_default()
        };
        let has_pair =
            |c: &ConstructorDecl| own(c).iter().any(|own| is_pair_of_results(&own.shape));
        let faults = &self.work.faults;
        let of_evidence = {
            let results = &faults.results.borrow();
            let depth = ctx.len();
            evidence_of(self.env, Place { depth, results }, fam, scrut).is_some()
        };
        if !of_evidence && !ind.constructors.iter().any(has_pair) {
            return methods;
        }
        let marks = faults.arm_results_at(self.env, ctx.len(), fam, motive, &methods, scrut);
        let write = |method: Term, c: &ConstructorDecl, arm: ArmResults, marks: &Results| {
            let mut domains = Vec::new();
            let mut body = &method;
            while domains.len() < arm.binders {
                let Term::Lam(domain, inner) = body else {
                    return method;
                };
                domains.push((**domain).clone());
                body = inner;
            }
            let mut written = None;
            for (result, field) in arm.results {
                let Some(ResultOf {
                    needs: 0,
                    fold: Some(fold),
                }) = marks.get(&result)
                else {
                    continue;
                };
                let shape = shape_of_result(self.checked, c, result, &domains[field], *fold);
                if let Some(shape) = shape.filter(is_pair_of_results) {
                    let body = written.as_ref().unwrap_or(body);
                    let index = arm.binders - 1 - result;
                    written = Some(with_pairs_written(body, index, &shape));
                }
            }
            match written {
                Some(body) => under_lambdas(domains, body),
                None => method,
            }
        };
        let arms = ind
            .constructors
            .iter()
            .zip(results_of_arms(self.checked, fam));
        methods
            .into_iter()
            .zip(arms)
            .zip(&marks)
            .map(|((method, (c, arm)), marks)| write(method, c, arm, marks))
            .collect()
    }

    /// `t`, which a match looks at, written out if it is a constant that is compiled once. So
    /// the match is decided while the program is built.
    fn looked_at(&self, ctx: &mut Scope, kept: &mut Vec<Kept>, t: Term) -> Term {
        match t {
            Term::Const { id, .. } if self.work.kept.is_constant(id) => {
                let body = self.checked.transparent_body(id);
                let (_, body) = body.expect("a kept constant has a body");
                let value = self.reduce(ctx, kept, &body);
                // It can be another such constant.
                self.looked_at(ctx, kept, value)
            }
            t => t,
        }
    }

    fn reduce(&self, ctx: &mut Scope, kept: &mut Vec<Kept>, t: &Term) -> Term {
        let (more, head) = self.head(ctx, t);
        kept.extend(more);
        head
    }

    /// Reduce `body` with its variable 0 bound to `val : ty`.
    fn enter(
        &self,
        ctx: &mut Scope,
        mut kept: Vec<Kept>,
        val: Term,
        ty: Term,
        body: Term,
    ) -> (Vec<Kept>, Term) {
        #[cfg(test)]
        BODIES_REDUCED.with(|bodies| bodies.set(bodies.get() + 1));
        let runs = self.must_run(ctx, &val, &ty);
        let shares = path_uses(self.env, &body, 0, 0) > 1 && self.shareable(ctx, &val, &ty);
        let again = self.once && (runtime_uses(&body, 0) > 1 || self.repeats(&body, 0, 0));
        let once = again && self.bindable(ctx, &ty);
        if !runs && !shares && !once {
            // A function is written at each use, but what it was built from is
            // computed once, here.
            let (val, body) = if again && self.runs_when_applied(ctx, &ty) {
                let depth = ctx.len();
                let written = val;
                let val = self.reduce(ctx, &mut kept, &written);
                let by = (ctx.len() - depth) as i64;
                let (ty, body) = (weaken(&ty, by), shift(&body, by, 1));
                if let Some(choice) = self.keep_choice(ctx, &val, &ty) {
                    return self.enter_choice(ctx, kept, choice, &ty, &body);
                }
                if self.defines(ctx, &val, &ty) {
                    let function = (weaken(&written, by), val, ty);
                    return self.enter_function(ctx, kept, function, &body);
                }
                if let Some(left) = self.work.copies.get() {
                    let more = runtime_uses(&body, 0).saturating_sub(1);
                    let nodes = more.saturating_mul(kept_functions::nodes_that_run(&val));
                    self.work.copies.set(Some(left.saturating_sub(nodes)));
                }
                (val, body)
            } else {
                (val, body)
            };
            let head = self.reduce(ctx, &mut kept, &subst0(&body, &val));
            return (kept, head);
        }
        let depth = ctx.len();
        let mut v = self.reduce(ctx, &mut kept, &val);
        let here = weaken(&ty, (ctx.len() - depth) as i64);
        if let Some(choice) = self.keep_choice(ctx, &v, &here) {
            let body = shift(&body, (ctx.len() - depth) as i64, 1);
            return self.enter_choice(ctx, kept, choice, &here, &body);
        }
        for (wanted, set) in [(runs, &self.work.faults), (shares, &self.work.calls)] {
            if wanted {
                let ty_v = weaken(&ty, (ctx.len() - depth) as i64);
                v = self.settle(ctx, &mut kept, v, Some(ty_v), set);
            }
        }
        let by = (ctx.len() - depth) as i64;
        let body = shift(&body, by, 1);
        let ty = weaken(&ty, by);
        v = self.with_short_proofs(ctx, v, &ty);
        #[cfg(test)]
        LARGEST_VALUE.with(|nodes| nodes.set(nodes.get().max(node_count(&v))));
        let faults = self.work.faults.evaluation_reaches(self.env, ctx.len(), &v);
        let shares = shares && self.shareable(ctx, &v, &ty) && !builds_value(self.env, &v);
        let repeated = once;
        let once = once && computed(self.env, &v);
        if !faults && !shares && !once {
            if repeated {
                let (at, start) = (kept.len(), ctx.len());
                let shared = self.share_fields(ctx, &mut kept, v.clone(), &ty);
                if (1..=MOST_SHARED_FIELDS).contains(&(kept.len() - at)) {
                    let body = shift(&body, (ctx.len() - start) as i64, 1);
                    let (more, head) = self.head(ctx, &subst0(&body, &shared));
                    let mut bindings = kept.split_off(at);
                    bindings.extend(more);
                    // Reducing the body can leave a field with one use, or none.
                    let (bindings, head) = self.drop_single_uses(bindings, head);
                    ctx.truncate(start);
                    for binding in &bindings {
                        ctx.keep(self.checked, binding);
                    }
                    kept.extend(bindings);
                    return (kept, head);
                }
                ctx.truncate(start);
                kept.truncate(at);
            }
            let head = self.reduce(ctx, &mut kept, &subst0(&body, &v));
            return (kept, head);
        }
        let only_once = !faults && !shares;
        let at = ctx.len();
        let written = weaken(&val, by);
        // A call performs where it stands, so an action that is stored must not be one.
        if !only_once {
            if let Some(action) = self.procedures_written_out(&v) {
                if !self.is_run_first_and_once(ctx, &ty, &written, &body) {
                    return self.enter(ctx, kept, action, ty, body);
                }
            }
        }
        ctx.bind(self.checked, &ty, &written);
        let (more, head) = self.head(ctx, &body);
        // The first and only thing the body runs is this value: running it in
        // place keeps the order, and lets a computation of host type stay
        // where native lowering performs it.
        if more.is_empty() && stuck_on_newest(&head) && runtime_uses(&head, 0) == 1 {
            ctx.pop();
            return (kept, subst0(&head, &v));
        }
        // Reducing the body can leave one use that runs once, or none. Nothing
        // is computed twice then.
        let last = more.len();
        if only_once && !self.used_again(&more, &head) {
            ctx.truncate(at);
            let put_back = |t: &Term, i: usize| subst_var(t, i, &weaken(&v, i as i64));
            let in_type = |t: &Term, i: usize| subst_var(t, i, &weaken(&written, i as i64));
            for (i, later) in more.into_iter().enumerate() {
                let later = Kept {
                    ty: in_type(&later.ty, i),
                    val: put_back(&later.val, i),
                    written: in_type(&later.written, i),
                    ..later
                };
                ctx.keep(self.checked, &later);
                kept.push(later);
            }
            return (kept, put_back(&head, last));
        }
        kept.push(Kept {
            ty,
            val: v,
            written,
            only_once,
            for_arms: false,
            function: false,
            faults: false,
        });
        kept.extend(more);
        (kept, head)
    }

    /// Whether variable 0 of `body`, bound to `written : ty`, is the first and only thing
    /// that it runs. No action is written out for this answer: the time would double with
    /// each stored action in a row.
    fn is_run_first_and_once(
        &self,
        ctx: &mut Scope,
        ty: &Term,
        written: &Term,
        body: &Term,
    ) -> bool {
        #[cfg(test)]
        BODIES_REDUCED.with(|bodies| bodies.set(bodies.get() + 1));
        let (at, copies) = (ctx.len(), self.work.copies.get());
        let before = self.work.only_asks.replace(true);
        ctx.bind(self.checked, ty, written);
        let (more, head) = self.head(ctx, body);
        ctx.truncate(at);
        self.work.only_asks.set(before);
        self.work.copies.set(copies);
        more.is_empty() && stuck_on_newest(&head) && runtime_uses(&head, 0) == 1
    }

    /// The head of a match whose scrutinee is reduced and no constructor. In a function of its
    /// own, since [`Self::head`] calls itself and what this holds is large.
    fn head_of_stuck_match(
        &self,
        ctx: &mut Scope,
        kept: Vec<Kept>,
        stuck: Term,
    ) -> (Vec<Kept>, Term) {
        let Term::Elim {
            fam,
            level_args,
            params,
            motive,
            methods,
            indices,
            scrut,
        } = stuck
        else {
            return (kept, stuck);
        };
        let outer = Outer {
            fam,
            level_args: &level_args,
            params: &params,
            motive: &motive,
            methods: &methods,
            indices: &indices,
        };
        match self.match_in_arms(ctx, &outer, &scrut) {
            Some(InArms::Pushed(choice)) => return (kept, choice),
            Some(InArms::KeptFirst(choice, ty)) => {
                let w = |ts: &[Term]| ts.iter().map(|t| weaken(t, 1)).collect();
                let body = Term::Elim {
                    fam,
                    level_args,
                    params: w(&params),
                    motive: Box::new(weaken(&motive, 1)),
                    methods: w(&methods),
                    indices: w(&indices),
                    scrut: Box::new(Term::var(0)),
                };
                return self.enter_choice(ctx, kept, choice, &ty, &body);
            }
            None => {}
        }
        let methods = self.write_out_pairs(ctx, fam, &motive, methods, &scrut);
        let head = Term::Elim {
            fam,
            level_args,
            params,
            motive,
            methods,
            indices,
            scrut,
        };
        (kept, head)
    }

    /// Reduce `body` with its variable 0 bound to the value of `choice`, of type `ty`.
    fn enter_choice(
        &self,
        ctx: &mut Scope,
        kept: Vec<Kept>,
        choice: KeptChoice,
        ty: &Term,
        body: &Term,
    ) -> (Vec<Kept>, Term) {
        // The decision stands around the value.
        let body = shift(body, 1, 1);
        let body = if choice.opened || matches!(choice.value, Term::Lam(..)) {
            Term::Let {
                ty: Box::new(weaken(ty, 1)),
                val: Box::new(choice.value),
                body: Box::new(body),
            }
        } else {
            subst0(&body, &choice.value)
        };
        self.enter(ctx, kept, choice.decision, choice.decision_ty, body)
    }

    /// Bind what the fields of `v : ty`, a constructor or a pair, still compute,
    /// so that `v` can be written at each use and its fields are computed once.
    /// A field that can fault was bound by [`Self::settle`] before.
    fn share_fields(&self, ctx: &mut Scope, kept: &mut Vec<Kept>, v: Term, ty: &Term) -> Term {
        if !fields_compute(self.env, &v) {
            return v;
        }
        let depth = ctx.len();
        if let Term::Pair(a, b) = &v {
            let Term::Sigma(dom, cod) = whnf(self.checked, ctx, ty) else {
                return v;
            };
            let first = self.share_field(ctx, kept, a, Some(*dom));
            let at = ctx.len();
            let by = (at - depth) as i64;
            let second_ty = subst0(&shift(&cod, by, 1), &first);
            let second = self.share_field(ctx, kept, &weaken(b, by), Some(second_ty));
            return Term::pair(weaken(&first, (ctx.len() - at) as i64), second);
        }
        self.share_arguments(ctx, kept, &v)
    }

    /// [`Self::share_fields`] for the arguments that the function `v` was given already,
    /// if it is a call that waits for more. They would run again at each call.
    fn share_given(&self, ctx: &mut Scope, kept: &mut Vec<Kept>, v: Term) -> Term {
        let waits = matches!(v, Term::App(..)) && application_arguments(self.env, &v).1;
        if !waits || matches!(application_head(&v), Term::Constructor { .. }) {
            return v;
        }
        self.share_arguments(ctx, kept, &v)
    }

    fn share_arguments(&self, ctx: &mut Scope, kept: &mut Vec<Kept>, v: &Term) -> Term {
        let depth = ctx.len();
        let (head, args) = peel_app(v);
        let mut shared = Vec::new();
        for (i, a) in args.iter().enumerate() {
            let mut a = weaken(a, (ctx.len() - depth) as i64);
            if field_computes(self.env, &a) {
                let ty = self.argument_type(ctx, &head, &args, i, depth, &a);
                a = self.share_field(ctx, kept, &a, ty);
            }
            shared.push((a, ctx.len()));
        }
        let end = ctx.len();
        shared
            .into_iter()
            .fold(weaken(&head, (end - depth) as i64), |f, (a, at)| {
                Term::app(f, weaken(&a, (end - at) as i64))
            })
    }

    /// The field `a : ty` for [`Self::share_fields`]. Data is bound if a binding can
    /// hold it. A function, or data that holds one, is still written at each use,
    /// but what it was built from is bound here. Data that holds a proof and is made
    /// by a call stays as it was.
    fn share_field(
        &self,
        ctx: &mut Scope,
        kept: &mut Vec<Kept>,
        a: &Term,
        ty: Option<Term>,
    ) -> Term {
        let faults = |a: &Term| self.work.faults.evaluation_reaches(self.env, ctx.len(), a);
        let Some(ty) = ty.filter(|_| field_computes(self.env, a) && !faults(a)) else {
            return a.clone();
        };
        // A proof first: whether it is data is asked of its reduced type, and that
        // computes both sides of an equation.
        if is_omega_classified(self.checked, ctx, &ty).unwrap_or(false) {
            return a.clone();
        }
        let data = self.bindable(ctx, &ty);
        if !data && !self.runs_when_applied(ctx, &ty) {
            return a.clone();
        }
        let (depth, before) = (ctx.len(), kept.len());
        let v = self.reduce(ctx, kept, a);
        let ty = weaken(&ty, (ctx.len() - depth) as i64);
        if data && !computed(self.env, &v) {
            // A constructor that only this reduction shows puts a proof beside what it is
            // about. The kernel then computes that whenever it reads the type again.
            if !builds_value(self.env, a) && holds_proof(self.checked, ctx, &ty, &mut Vec::new()) {
                ctx.truncate(depth);
                kept.truncate(before);
                return a.clone();
            }
            return self.share_fields(ctx, kept, v, &ty);
        }
        if let Some(choice) = self.keep_choice(ctx, &v, &ty) {
            ctx.bind(self.checked, &choice.decision_ty, &choice.decision);
            kept.push(Kept {
                ty: choice.decision_ty,
                written: choice.decision.clone(),
                val: choice.decision,
                only_once: true,
                for_arms: false,
                function: false,
                faults: false,
            });
            return if choice.opened {
                self.share_fields(ctx, kept, choice.value, &weaken(&ty, 1))
            } else {
                choice.value
            };
        }
        let v = if data { v } else { self.share_given(ctx, kept, v) };
        if !data || !storable(self.checked, ctx, &ty, &self.work.kept.absent) {
            return if ctx.len() > depth { v } else { a.clone() };
        }
        let written = weaken(a, (ctx.len() - depth) as i64);
        ctx.bind(self.checked, &ty, &written);
        kept.push(Kept {
            ty,
            val: v,
            written,
            only_once: true,
            for_arms: false,
            function: false,
            faults: false,
        });
        Term::var(0)
    }

    /// Bind the fields of a constructor, pair or partial application whose
    /// evaluation still reaches `set`, in order. A stuck match that can fault is
    /// returned with its arms reduced and, if native code cannot store its
    /// answer, decided by a bound value. Any other term is returned as it is.
    fn settle(
        &self,
        ctx: &mut Scope,
        kept: &mut Vec<Kept>,
        v: Term,
        ty: Option<Term>,
        set: &Reach,
    ) -> Term {
        let env = self.env;
        if !set.evaluation_reaches(env, ctx.len(), &v) {
            return v;
        }
        let mut v = v;
        if std::ptr::eq(set, &self.work.faults) && matches!(application_head(&v), Term::Elim { .. })
        {
            v = self.open_arms(ctx, v);
            if ty.is_some_and(|ty| self.unstorable(ctx, &ty)) {
                v = self.settle_choice(ctx, kept, v);
            }
            return v;
        }
        let depth = ctx.len();
        if let Term::Pair(a, b) = &v {
            let Some(Term::Sigma(dom, cod)) = ty.map(|ty| whnf(self.checked, ctx, &ty)) else {
                return v;
            };
            let first = self.field(ctx, kept, a, Some(*dom), set);
            let at = ctx.len();
            let by = (at - depth) as i64;
            let second_ty = subst0(&shift(&cod, by, 1), &first);
            let second = self.field(ctx, kept, &weaken(b, by), Some(second_ty), set);
            return Term::pair(weaken(&first, (ctx.len() - at) as i64), second);
        }
        let (args, waits) = application_arguments(env, &v);
        if !waits {
            return v;
        }
        let all = args.len();
        self.settle_arguments(ctx, kept, &v, all, set)
    }

    /// Bind those of the first `count` arguments of `call` whose evaluation
    /// still reaches `set`, in order.
    fn settle_arguments(
        &self,
        ctx: &mut Scope,
        kept: &mut Vec<Kept>,
        call: &Term,
        count: usize,
        set: &Reach,
    ) -> Term {
        let depth = ctx.len();
        let (head, args) = peel_app(call);
        let mut settled = Vec::new();
        for (i, a) in args.iter().enumerate() {
            let mut a = weaken(a, (ctx.len() - depth) as i64);
            if i < count && set.evaluation_reaches(self.env, ctx.len(), &a) {
                let ty = self.argument_type(ctx, &head, &args, i, depth, &a);
                a = self.field(ctx, kept, &a, ty, set);
            }
            settled.push((a, ctx.len()));
        }
        let end = ctx.len();
        settled
            .into_iter()
            .fold(weaken(&head, (end - depth) as i64), |f, (a, at)| {
                Term::app(f, weaken(&a, (end - at) as i64))
            })
    }

    /// The type of `a`, which is argument `i` of `head args` in the scope now;
    /// the call itself stands in the scope of the first `depth` variables. The
    /// kernel infers no type for a function or a pair, nor for one behind a
    /// `let`. It checked that one against the parameter, whose type is then the
    /// answer.
    fn argument_type(
        &self,
        ctx: &Scope,
        head: &Term,
        args: &[Term],
        i: usize,
        depth: usize,
        a: &Term,
    ) -> Option<Term> {
        match infer_node(self.checked, ctx, a) {
            Err(error) if is_uninferable_introduction(&error) => {}
            inferred => return inferred.ok(),
        }
        let by = (ctx.len() - depth) as i64;
        let mut ty = infer_node(self.checked, ctx, &weaken(head, by)).ok()?;
        for earlier in &args[..i] {
            let Term::Pi(_, codomain) = whnf(self.checked, ctx, &ty) else {
                return None;
            };
            ty = subst0(&codomain, &weaken(earlier, by));
        }
        match whnf(self.checked, ctx, &ty) {
            Term::Pi(domain, _) => Some(*domain),
            _ => None,
        }
    }

    /// Native lowering takes a function argument only as a written lambda. If
    /// evaluating one can fault, bind that work before the call, and bind the
    /// arguments before it too, so that the first fault stays the first.
    fn settle_functions(&self, ctx: &mut Scope, kept: &mut Vec<Kept>, call: Term) -> Term {
        let faults = &self.work.faults;
        if !faults.mentions(self.env, ctx.len(), &call) {
            return call;
        }
        let depth = ctx.len();
        let (head, args) = peel_app(&call);
        let last = (0..args.len()).rfind(|&i| {
            faults.evaluation_reaches(self.env, depth, &args[i])
                && self
                    .argument_type(ctx, &head, &args, i, depth, &args[i])
                    .is_some_and(|ty| matches!(whnf(self.checked, ctx, &ty), Term::Pi(..)))
        });
        match last {
            Some(last) => self.settle_arguments(ctx, kept, &call, last + 1, faults),
            None => call,
        }
    }

    /// A call can run a function it is given any number of times. Bind before the
    /// call what building that function computes, so that it is computed once and
    /// not again at each run: `keep (let c = v in λx. b) xs` becomes
    /// `let c = v in keep (λx. b) xs`. A function whose building can fault is
    /// left to `settle_functions`. A constructor runs nothing.
    fn open_functions(&self, ctx: &mut Scope, kept: &mut Vec<Kept>, call: Term) -> Term {
        let (head, args) = peel_app(&call);
        if !self.once || matches!(head, Term::Constructor { .. }) {
            return call;
        }
        let depth = ctx.len();
        let mut given = Vec::new();
        for (i, a) in args.iter().enumerate() {
            let mut a = weaken(a, (ctx.len() - depth) as i64);
            let built = !matches!(a, Term::Lam(..) | Term::Var(_) | Term::Const { .. });
            if built
                && !self.work.faults.evaluation_reaches(self.env, ctx.len(), &a)
                && self
                    .argument_type(ctx, &head, &args, i, depth, &a)
                    .is_some_and(|ty| self.runs_when_applied(ctx, &ty))
            {
                let at = ctx.len();
                let opened = self.reduce(ctx, kept, &a);
                if ctx.len() > at {
                    a = opened;
                }
            }
            given.push((a, ctx.len()));
        }
        let end = ctx.len();
        if end == depth {
            return call;
        }
        given
            .into_iter()
            .fold(weaken(&head, (end - depth) as i64), |f, (a, at)| {
                Term::app(f, weaken(&a, (end - at) as i64))
            })
    }

    /// `apply_in_arms` writes the arguments of a stuck match into each arm. Bind
    /// one that still computes and that more than one arm reads, so that it is
    /// not copied. One that can fault stays where it is: an arm's own work may
    /// have to run first. An argument that is a function is still copied into
    /// every arm, because native code cannot keep one in a binding.
    fn share_among_arms(&self, ctx: &mut Scope, kept: &mut Vec<Kept>, call: Term) -> Term {
        let (head, args) = peel_app(&call);
        let Term::Elim { fam, methods, .. } = &head else {
            return call;
        };
        if !self.once {
            return call;
        }
        if apply_in_arms(self.env, self.checked, ctx, self.work, &call, false).is_none() {
            return call;
        }
        let Some(binders) = known_method_binders(self.env, *fam, methods) else {
            return call;
        };
        // `a` stands in the scope at the time of the call.
        let runs_free =
            |ctx: &Scope, a: &Term| !self.work.faults.evaluation_reaches(self.env, ctx.len(), a);
        let depth = ctx.len();
        let mut given = Vec::new();
        for (i, a) in args.iter().enumerate() {
            let mut a = weaken(a, (ctx.len() - depth) as i64);
            let arms = methods.iter().zip(&binders);
            let readers = arms.filter(|(method, binders)| reads_argument(method, **binders + i));
            if readers.count() > 1 && runs_free(ctx, &a) {
                let ty = infer_node(self.checked, ctx, &a).ok();
                if let Some(ty) = ty.filter(|ty| self.bindable(ctx, ty)) {
                    let at = ctx.len();
                    let given = a.clone();
                    a = self.reduce(ctx, kept, &a);
                    if computed(self.env, &a) && runs_free(ctx, &a) {
                        let by = (ctx.len() - at) as i64;
                        let (ty, written) = (weaken(&ty, by), weaken(&given, by));
                        ctx.bind(self.checked, &ty, &written);
                        kept.push(Kept {
                            ty,
                            val: a,
                            written,
                            only_once: true,
                            for_arms: true,
                            function: false,
                            faults: false,
                        });
                        a = Term::var(0);
                    }
                }
            }
            given.push((a, ctx.len()));
        }
        let end = ctx.len();
        given
            .into_iter()
            .fold(weaken(&head, (end - depth) as i64), |f, (a, at)| {
                Term::app(f, weaken(&a, (end - at) as i64))
            })
    }

    /// Reduce each arm of a stuck match that can fault, so that a division its
    /// body only reaches later no longer counts as running now.
    fn open_arms(&self, ctx: &mut Scope, v: Term) -> Term {
        match v {
            Term::App(f, a) => Term::app(self.open_arms(ctx, *f), *a),
            Term::Elim {
                fam,
                level_args,
                params,
                motive,
                methods,
                indices,
                scrut,
            } => {
                let methods = match known_method_binders(self.env, fam, &methods) {
                    Some(binders) => {
                        let faults = &self.work.faults;
                        let results =
                            faults.arm_results_at(self.env, ctx.len(), fam, &motive, &methods, &scrut);
                        methods
                            .into_iter()
                            .zip(binders)
                            .zip(results)
                            .map(|((method, binders), results)| {
                                self.open_arm(ctx, method, binders, &results)
                            })
                            .collect()
                    }
                    None => methods,
                };
                Term::Elim {
                    fam,
                    level_args,
                    params,
                    motive,
                    methods,
                    indices,
                    scrut,
                }
            }
            v => v,
        }
    }

    fn open_arm(
        &self,
        ctx: &mut Scope,
        method: Term,
        binders: usize,
        results: &Results,
    ) -> Term {
        let depth = ctx.len();
        let _marked = self.work.faults.mark(depth, results);
        if leading_lambdas(&method) < binders || !self.arm_faults(depth, &method, binders) {
            return method;
        }
        let mut domains = Vec::new();
        let mut body = method;
        while domains.len() < binders {
            let Term::Lam(domain, inner) = body else {
                unreachable!("the binders were counted")
            };
            ctx.push((*domain).clone());
            domains.push(domain);
            body = *inner;
        }
        let (kept, head) = self.head(ctx, &body);
        let head = self.open_arms(ctx, head);
        ctx.truncate(depth);
        let body = kept
            .into_iter()
            .rev()
            .fold(head, |body, kept| Term::Let {
                ty: Box::new(kept.ty),
                val: Box::new(kept.val),
                body: Box::new(body),
            });
        domains
            .into_iter()
            .rev()
            .fold(body, |body, domain| Term::lam(*domain, body))
    }

    /// Whether an arm can fault once it has `applied` arguments.
    fn arm_faults(&self, depth: usize, method: &Term, applied: usize) -> bool {
        let faults = &self.work.faults;
        match &faults.runs_after {
            Some(after) => faults.runs(self.env, after, depth, method, applied),
            None => faults.mentions(self.env, depth, method),
        }
    }

    /// Whether a value of type `ty` is a function or a host computation, which
    /// native code cannot keep in a binding.
    fn unstorable(&self, ctx: &Scope, ty: &Term) -> bool {
        match application_head(&whnf(self.checked, ctx, ty)) {
            Term::Pi(..) => true,
            Term::IndFormer { id, .. } => Some(*id) == self.work.host_tree,
            _ => false,
        }
    }

    /// Bind what a stuck match is decided by, and then the arguments it is
    /// applied to. What is left cannot fault, so the choice can be repeated
    /// where its answer is used. A match with an arm that can itself fault is
    /// returned as it is: that arm runs between the two. A bind is a match on a
    /// host computation, which is performed and never bound.
    fn settle_choice(&self, ctx: &mut Scope, kept: &mut Vec<Kept>, v: Term) -> Term {
        let (head, args) = peel_app(&v);
        let Term::Elim {
            fam,
            level_args,
            params,
            motive,
            methods,
            indices,
            scrut,
        } = head
        else {
            return v;
        };
        let faults = &self.work.faults;
        let results = faults.arm_results_at(self.env, ctx.len(), fam, &motive, &methods, &scrut);
        let settled = known_method_binders(self.env, fam, &methods).is_some_and(|binders| {
            methods
                .iter()
                .zip(binders)
                .zip(&results)
                .all(|((method, binders), results)| {
                    let _marked = faults.mark(ctx.len(), results);
                    !self.arm_faults(ctx.len(), method, binders + args.len())
                })
        });
        if !settled {
            return v;
        }
        let depth = ctx.len();
        let scrut = if Some(fam) == self.work.host_tree {
            self.settle_performed(ctx, kept, &scrut)
        } else {
            self.field(ctx, kept, &scrut, None, faults)
        };
        let by = (ctx.len() - depth) as i64;
        let w = |ts: &[Term]| ts.iter().map(|t| weaken(t, by)).collect::<Vec<_>>();
        let choice = Term::Elim {
            fam,
            level_args,
            params: w(&params),
            motive: Box::new(weaken(&motive, by)),
            methods: w(&methods),
            indices: w(&indices),
            scrut: Box::new(scrut),
        };
        let count = args.len();
        let call = w(&args).into_iter().fold(choice, Term::app);
        self.settle_arguments(ctx, kept, &call, count, faults)
    }

    /// The first half of a bind. It is performed where it stands, so it is not
    /// bound itself; what chooses it still is.
    fn settle_performed(&self, ctx: &mut Scope, kept: &mut Vec<Kept>, first: &Term) -> Term {
        let Ok(ty) = infer_node(self.checked, ctx, first) else {
            return first.clone();
        };
        let depth = ctx.len();
        let v = self.reduce(ctx, kept, first);
        let ty = weaken(&ty, (ctx.len() - depth) as i64);
        self.settle(ctx, kept, v, Some(ty), &self.work.faults)
    }

    fn field(
        &self,
        ctx: &mut Scope,
        kept: &mut Vec<Kept>,
        a: &Term,
        ty: Option<Term>,
        set: &Reach,
    ) -> Term {
        if !set.evaluation_reaches(self.env, ctx.len(), a) {
            return a.clone();
        }
        let Some(ty) = ty.or_else(|| infer_node(self.checked, ctx, a).ok()) else {
            return a.clone();
        };
        let sharing = std::ptr::eq(set, &self.work.calls);
        let wanted = |ctx: &Scope, a: &Term, ty: &Term| {
            if sharing {
                self.shareable(ctx, a, ty)
            } else {
                self.must_run(ctx, a, ty)
            }
        };
        if !wanted(ctx, a, &ty) {
            return a.clone();
        }
        let depth = ctx.len();
        let v = self.reduce(ctx, kept, a);
        let ty_v = weaken(&ty, (ctx.len() - depth) as i64);
        let v = self.settle(ctx, kept, v, Some(ty_v), set);
        let ty = weaken(&ty, (ctx.len() - depth) as i64);
        if !set.evaluation_reaches(self.env, ctx.len(), &v) || (sharing && builds_value(self.env, &v)) {
            return v;
        }
        if let Some(action) = self.procedures_written_out(&v) {
            return self.field(ctx, kept, &action, Some(ty), set);
        }
        let written = weaken(a, (ctx.len() - depth) as i64);
        ctx.bind(self.checked, &ty, &written);
        kept.push(Kept {
            ty,
            val: v,
            written,
            only_once: false,
            for_arms: false,
            function: false,
            faults: false,
        });
        Term::var(0)
    }

    /// `v`, an action that is about to be stored because it can fault, with each call of a
    /// kept procedure at which its value begins written out. `None` if there is none.
    /// Written out the action is a value, and only what can fault in it is bound.
    fn procedures_written_out(&self, v: &Term) -> Option<Term> {
        if self.work.only_asks.get() {
            return None;
        }
        let written_out = |t: &Term| self.procedures_written_out(t);
        match v {
            Term::Ascript(x, _) => written_out(x),
            Term::Let { ty, val, body } => Some(Term::Let {
                ty: ty.clone(),
                val: val.clone(),
                body: Box::new(written_out(body)?),
            }),
            Term::Elim {
                fam,
                level_args,
                params,
                motive,
                methods,
                indices,
                scrut,
            } => {
                let binders = known_method_binders(self.env, *fam, methods)?;
                let first = written_out(scrut);
                let mut any = first.is_some();
                let arms = methods.iter().zip(binders).map(|(method, binders)| {
                    let arm = opened(method, binders).and_then(|(domains, body)| {
                        Some(under_lambdas(domains, written_out(body)?))
                    });
                    any |= arm.is_some();
                    arm.unwrap_or_else(|| method.clone())
                });
                let methods = arms.collect();
                any.then(|| Term::Elim {
                    fam: *fam,
                    level_args: level_args.clone(),
                    params: params.clone(),
                    motive: motive.clone(),
                    methods,
                    indices: indices.clone(),
                    scrut: first.map_or_else(|| scrut.clone(), Box::new),
                })
            }
            Term::Const { .. } | Term::App(..) => {
                let (head, args) = peel_app(v);
                let head = match &head {
                    Term::Const { id, level_args } => {
                        self.work
                            .kept
                            .functions
                            .get(id)
                            .filter(|one| one.performs)?;
                        let (params, body) = self.checked.transparent_body(*id)?;
                        subst_levels(&body, &params, level_args)
                    }
                    Term::Elim { .. } => written_out(&head)?,
                    _ => return None,
                };
                Some(args.into_iter().fold(head, Term::app))
            }
            _ => None,
        }
    }

    /// Proofs are erased, so they never run.
    fn must_run(&self, ctx: &Scope, val: &Term, ty: &Term) -> bool {
        self.work.faults.evaluation_reaches(self.env, ctx.len(), val)
            && !is_omega_classified(self.checked, ctx, ty).unwrap_or(false)
    }

    /// Whether running `val` twice would repeat a call whose result can be
    /// bound: not a proof, a type, a function or a host computation.
    fn shareable(&self, ctx: &Scope, val: &Term, ty: &Term) -> bool {
        self.work.calls.evaluation_reaches(self.env, ctx.len(), val) && self.bindable(ctx, ty)
    }

    /// Whether a value of type `ty` is a function that runs once it is applied:
    /// not one that answers a type or a proof.
    fn runs_when_applied(&self, ctx: &Scope, ty: &Term) -> bool {
        let shape = whnf(self.checked, ctx, ty);
        let mut answer = &shape;
        while let Term::Pi(_, codomain) = answer {
            answer = codomain;
        }
        matches!(shape, Term::Pi(..))
            && !matches!(answer, Term::Type(_) | Term::Omega(_))
            && !is_omega_classified(self.checked, ctx, ty).unwrap_or(false)
    }

    /// [`repeats`] in this program.
    fn repeats(&self, t: &Term, i: usize, args: usize) -> bool {
        repeats(self.env, self.work.host_tree, t, i, args)
    }

    /// Whether the value bound just before `later`, which scope `head`, is
    /// computed more than once if each use computes it.
    fn used_again(&self, later: &[Kept], head: &Term) -> bool {
        let terms = || later.iter().map(|kept| &kept.val).chain([head]).enumerate();
        terms().map(|(i, t)| runtime_uses(t, i)).sum::<usize>() > 1
            || terms().any(|(i, t)| self.repeats(t, i, 0))
    }

    /// Put back each binding that only avoids a repetition and no longer does:
    /// the function that repeated it has been applied since.
    fn drop_single_uses(&self, bindings: Vec<Kept>, head: Term) -> (Vec<Kept>, Term) {
        let mut kept: Vec<Kept> = Vec::new();
        let mut head = head;
        for first in bindings.into_iter().rev() {
            // `kept` holds the later bindings, outermost first.
            if first.only_once
                && !first.for_arms
                && !first.function
                && !self.used_again(&kept, &head)
            {
                let put_back = |t: &Term, i: usize| subst_var(t, i, &weaken(&first.val, i as i64));
                let in_type =
                    |t: &Term, i: usize| subst_var(t, i, &weaken(&first.written, i as i64));
                head = put_back(&head, kept.len());
                for (i, later) in kept.iter_mut().enumerate() {
                    later.ty = in_type(&later.ty, i);
                    later.val = put_back(&later.val, i);
                    later.written = in_type(&later.written, i);
                }
            } else {
                kept.insert(0, first);
            }
        }
        (kept, head)
    }

    /// Whether a value of type `ty` is data: not a proof, a type, a function or
    /// a host computation.
    fn bindable(&self, ctx: &Scope, ty: &Term) -> bool {
        let shape = whnf(self.checked, ctx, ty);
        match application_head(&shape) {
            Term::Pi(..) | Term::Type(_) | Term::Omega(_) => false,
            Term::IndFormer { id, .. } if Some(*id) == self.work.host_tree => false,
            _ => !is_omega_classified(self.checked, ctx, ty).unwrap_or(false),
        }
    }
}

/// Whether `t` is a constructor, pair, function or partial application: its
/// parts may run, but it is not itself a call.
fn builds_value(env: &GlobalEnv, t: &Term) -> bool {
    match t {
        Term::Lam(..) | Term::Pair(..) => true,
        Term::Ascript(x, _) => builds_value(env, x),
        _ => application_arguments(env, t).1,
    }
}

/// Whether a reduced term still computes: not a variable, literal, bare
/// constant, function, pair, constructor application or partial application.
fn computed(env: &GlobalEnv, t: &Term) -> bool {
    match t {
        Term::Var(_) | Term::IntLit(_) | Term::Const { .. } => false,
        Term::Ascript(x, _) => computed(env, x),
        _ => !builds_value(env, t),
    }
}

/// Whether a field of `t`, a constructor or a pair, still computes. The parameters
/// of a constructor are types.
fn fields_compute(env: &GlobalEnv, t: &Term) -> bool {
    match t {
        Term::Ascript(x, _) => fields_compute(env, x),
        Term::Pair(a, b) => field_computes(env, a) || field_computes(env, b),
        _ => {
            let Term::Constructor { id, .. } = application_head(t) else {
                return false;
            };
            let types = env.constructor(*id).map_or(0, |(ind, _)| ind.params.len());
            let fields = application_arguments(env, t).0.into_iter().skip(types);
            fields.into_iter().any(|a| field_computes(env, a))
        }
    }
}

/// Whether the field `t` computes, or what it was built from does.
fn field_computes(env: &GlobalEnv, t: &Term) -> bool {
    match t {
        Term::Var(_)
        | Term::IntLit(_)
        | Term::Const { .. }
        | Term::Constructor { .. }
        | Term::Lam(..)
        | Term::Type(_)
        | Term::Omega(_)
        | Term::Pi(..)
        | Term::Sigma(..)
        | Term::IndFormer { .. } => false,
        Term::Ascript(x, _) => field_computes(env, x),
        Term::Pair(..) => fields_compute(env, t),
        _ => match application_head(t) {
            Term::Constructor { .. } => fields_compute(env, t),
            Term::IndFormer { .. } => false,
            _ => match application_arguments(env, t) {
                (args, true) => args.into_iter().any(|a| field_computes(env, a)),
                _ => true,
            },
        },
    }
}

/// How many arguments each of `methods` takes before its body runs, or `None`
/// where that is not known.
fn known_method_binders(env: &GlobalEnv, fam: GlobalId, methods: &[Term]) -> Option<Vec<usize>> {
    let ind = env.inductive(fam)?;
    let binders = ind
        .constructors
        .iter()
        .map(|c| {
            let hypotheses = recursive_shapes(env, c, fam, ind.params.len()).ok()?;
            Some(c.args.len() + hypotheses.len())
        })
        .collect::<Option<Vec<_>>>()?;
    (binders.len() == methods.len()).then_some(binders)
}

/// The field and induction-hypothesis binder counts of each method of `fam`.
fn method_binders(env: &GlobalEnv, fam: GlobalId) -> Vec<(usize, usize)> {
    env.inductive(fam).map_or_else(Vec::new, |ind| {
        ind.constructors
            .iter()
            .map(|c| {
                let hypotheses = recursive_shapes(env, c, fam, ind.params.len());
                (c.args.len(), hypotheses.map_or(0, |shapes| shapes.len()))
            })
            .collect()
    })
}

/// Whether a constructor makes the evidence of a container.
fn is_evidence(env: &GlobalEnv, constructor: GlobalId) -> bool {
    env.constructor(constructor)
        .is_some_and(|(family, _)| env.all_support_origin(family.id).is_some())
}

/// Where a match on `scrut` takes apart the evidence of a recursive result that
/// does the work, that result. The arms read it through the evidence fields; the
/// match itself runs nothing.
fn evidence_of(env: &GlobalEnv, scope: Place, fam: GlobalId, scrut: &Term) -> Option<ResultOf> {
    env.all_support_origin(fam)?;
    scope.result(matched_variable(scrut)?)
}

/// The variable that a match on `scrut` takes apart, or a part of it.
fn matched_variable(scrut: &Term) -> Option<usize> {
    let mut head = scrut;
    loop {
        match head {
            Term::Ascript(x, _) | Term::Cast(_, _, _, x) | Term::Proj1(x) | Term::Proj2(x) => {
                head = x;
            }
            Term::App(f, _) => head = f,
            Term::Var(i) => return Some(*i),
            _ => return None,
        }
    }
}

/// For each of the `arms` of a match on `fam`, the recursive results among its
/// binders, by position. `evidence` is the matched recursive result, for the
/// fields that hold its parts; `own` is what the match's value needs,
/// for its induction hypotheses. One for a function field needs that function's
/// arguments first.
fn arm_results(
    env: &GlobalEnv,
    fam: GlobalId,
    arms: usize,
    evidence: Option<ResultOf>,
    own: Option<usize>,
) -> Vec<Results> {
    fn arguments(shape: &RecursiveShape) -> usize {
        match shape {
            RecursiveShape::Pi { domains, body } => domains.len() + arguments(body),
            _ => 0,
        }
    }
    let mut results = vec![Results::new(); arms];
    let Some(ind) = env.inductive(fam) else {
        return results;
    };
    for (ordinal, (c, arm)) in ind.constructors.iter().zip(&mut results).enumerate() {
        if let Some(needed) = evidence {
            let fields = all_support_evidence_positions(env, fam, ordinal).map_or(0, |at| at.len());
            arm.extend((c.args.len() - fields..c.args.len()).map(|field| (field, needed)));
        }
        if let Some(needed) = own {
            let shapes = recursive_shapes(env, c, fam, ind.params.len()).unwrap_or_default();
            arm.extend(shapes.iter().enumerate().map(|(hypothesis, shape)| {
                let needs = arguments(&shape.shape) + needed;
                let fold = Some(fam);
                (c.args.len() + hypothesis, ResultOf { needs, fold })
            }));
        }
    }
    results
}

/// What a motive answers, under its indices and value.
fn motive_result(mut motive: &Term) -> &Term {
    while let Term::Ascript(x, _) | Term::Lam(_, x) = motive {
        motive = x;
    }
    motive
}

/// Whether a method uses an induction hypothesis, so the eliminator recurs. A
/// method that does not bind its hypotheses in place counts as using them.
fn uses_induction(env: &GlobalEnv, fam: GlobalId, methods: &[Term]) -> bool {
    methods
        .iter()
        .zip(method_binders(env, fam))
        .any(|(method, (fields, hypotheses))| {
            let mut body = method;
            for _ in 0..fields + hypotheses {
                let Term::Lam(_, inner) = body else {
                    return hypotheses > 0;
                };
                body = inner;
            }
            (0..hypotheses).any(|i| runtime_uses(body, i) > 0)
        })
}

/// How often one run of `t`, applied to `args` arguments, can evaluate variable
/// `i`: 0, 1, or 2 for more than once. Match arms are alternatives. A function
/// that is not applied here, or a method that recurs, can run any number of
/// times. Types, motives and equations do not run.
fn path_uses(env: &GlobalEnv, t: &Term, i: usize, args: usize) -> usize {
    let many = |uses: usize| if uses > 0 { 2 } else { 0 };
    let uses = match t {
        Term::Var(j) => usize::from(*j == i),
        Term::Lam(_, x) if args > 0 => path_uses(env, x, i + 1, args - 1),
        Term::Lam(_, x) => many(path_uses(env, x, i + 1, 0)),
        Term::App(f, a) => path_uses(env, f, i, args + 1) + path_uses(env, a, i, 0),
        Term::Pair(a, b) => path_uses(env, a, i, 0) + path_uses(env, b, i, 0),
        Term::Ascript(x, _) | Term::Cast(_, _, _, x) | Term::J(_, x, _) => {
            path_uses(env, x, i, args)
        }
        Term::Proj1(x) | Term::Proj2(x) | Term::QuotClass(x) | Term::TruncProj(x) => {
            path_uses(env, x, i, 0)
        }
        Term::Let { val, body, .. } => {
            path_uses(env, val, i, 0) + path_uses(env, body, i + 1, args)
        }
        Term::Elim {
            fam,
            methods,
            scrut,
            ..
        } => {
            let recurs = uses_induction(env, *fam, methods);
            let in_methods = methods
                .iter()
                .zip(method_binders(env, *fam))
                .map(|(method, (fields, hypotheses))| {
                    path_uses(env, method, i, fields + hypotheses + args)
                })
                .max()
                .unwrap_or(0);
            path_uses(env, scrut, i, 0) + if recurs { many(in_methods) } else { in_methods }
        }
        Term::QuotElim { method, scrut, .. } => {
            path_uses(env, scrut, i, 0) + path_uses(env, method, i, args + 1)
        }
        _ => 0,
    };
    uses.min(2)
}

/// Whether one run of `t`, applied to `args` arguments, can evaluate a single
/// use of variable `i` more than once: the use stands in a function that is not
/// applied here, or in a method that recurs. What follows a host operation runs
/// once per operation, so neither the function that receives its answer nor a
/// bind counts.
fn repeats(env: &GlobalEnv, host_tree: Option<GlobalId>, t: &Term, i: usize, args: usize) -> bool {
    let within = |t: &Term, i: usize, args: usize| repeats(env, host_tree, t, i, args);
    let of_host = |fam: GlobalId| Some(fam) == host_tree;
    match t {
        Term::Lam(_, x) if args > 0 => within(x, i + 1, args - 1),
        Term::Lam(_, x) => runtime_uses(x, i + 1) > 0,
        Term::App(f, a) => {
            let performed = matches!(application_head(f), Term::Constructor { id, .. }
                if env.constructor(*id).is_some_and(|(ind, _)| of_host(ind.id)));
            within(f, i, args + 1) || within(a, i, usize::from(performed))
        }
        Term::Pair(a, b) => within(a, i, 0) || within(b, i, 0),
        Term::Ascript(x, _) | Term::Cast(_, _, _, x) | Term::J(_, x, _) => within(x, i, args),
        Term::Proj1(x) | Term::Proj2(x) | Term::QuotClass(x) | Term::TruncProj(x) => {
            within(x, i, 0)
        }
        Term::Let { val, body, .. } => within(val, i, 0) || within(body, i + 1, args),
        Term::Elim {
            fam,
            methods,
            scrut,
            ..
        } => {
            let recurs = !of_host(*fam) && uses_induction(env, *fam, methods);
            let in_methods = if recurs {
                methods.iter().any(|method| runtime_uses(method, i) > 0)
            } else {
                methods
                    .iter()
                    .zip(method_binders(env, *fam))
                    .any(|(method, (fields, hypotheses))| {
                        within(method, i, fields + hypotheses + args)
                    })
            };
            in_methods || within(scrut, i, 0)
        }
        Term::QuotElim { method, scrut, .. } => {
            within(scrut, i, 0) || within(method, i, args + 1)
        }
        _ => false,
    }
}

/// Whether a value of type `ty` is a type or a proof. Nothing of one runs (`42 §3.2`), so
/// what it names is not read there.
fn never_runs(checked: &GlobalEnv, ctx: &Context, ty: &Term) -> bool {
    is_omega_classified(checked, ctx, ty).unwrap_or(false)
        || matches!(whnf(checked, ctx, ty), Term::Type(_) | Term::Omega(_))
}

/// [`never_runs`] for the value `part` of a pair. The kernel infers no type for a bare `λ`,
/// and one that answers a proof is a proof.
fn part_never_runs(checked: &GlobalEnv, ctx: &Context, part: &Term) -> bool {
    if let Term::Lam(domain, body) = part {
        let mut ctx = ctx.clone();
        ctx.push((**domain).clone());
        return part_never_runs(checked, &ctx, body);
    }
    infer_node(checked, ctx, part).is_ok_and(|ty| never_runs(checked, ctx, &ty))
}

/// Whether every run of `t`, applied to `args` arguments, evaluates variable `i`: the
/// lower twin of [`path_uses`]. A function that is not applied here may never be. An
/// argument that erasure drops is not evaluated, nor is a proof in a pair or a `let`.
/// `ctx` is the scope of `t`, and is left as it was.
fn always_reads(head: &StrictHead<'_>, ctx: &mut Scope, t: &Term, i: usize, args: usize) -> bool {
    let (env, checked, depth) = (head.env, head.checked, ctx.len());
    match t {
        Term::Var(j) => *j == i,
        Term::Lam(domain, x) => {
            args > 0 && {
                ctx.push((**domain).clone());
                let reads = always_reads(head, ctx, x, i + 1, args - 1);
                ctx.truncate(depth);
                reads
            }
        }
        Term::App(..) => {
            let (given, _) = application_arguments(env, t);
            let function = application_head(t);
            let read: Vec<_> = given
                .iter()
                .map(|a| always_reads(head, ctx, a, i, 0))
                .collect();
            always_reads(head, ctx, function, i, given.len() + args)
                || (read.contains(&true) && {
                    let erased = erased_arguments(env, function, given.len());
                    read.into_iter()
                        .zip(erased)
                        .any(|(read, erased)| read && !erased)
                })
        }
        Term::Pair(a, b) => [a, b].into_iter().any(|part| {
            always_reads(head, ctx, part, i, 0) && !part_never_runs(checked, ctx, part)
        }),
        Term::Ascript(x, _) | Term::Cast(_, _, _, x) | Term::J(_, x, _) => {
            always_reads(head, ctx, x, i, args)
        }
        Term::Proj1(x) | Term::Proj2(x) | Term::QuotClass(x) | Term::TruncProj(x) => {
            always_reads(head, ctx, x, i, 0)
        }
        Term::Let { ty, val, body } => {
            (always_reads(head, ctx, val, i, 0) && !never_runs(checked, ctx, ty)) || {
                ctx.bind(checked, ty, val);
                let reads = always_reads(head, ctx, body, i + 1, args);
                ctx.truncate(depth);
                reads
            }
        }
        Term::Elim {
            fam,
            methods,
            scrut,
            ..
        } => {
            let binders = method_binders(env, *fam);
            always_reads(head, ctx, scrut, i, 0)
                || (binders.len() == methods.len()
                    && methods
                        .iter()
                        .zip(binders)
                        .all(|(method, (fields, hypotheses))| {
                            always_reads(head, ctx, method, i, fields + hypotheses + args)
                        }))
        }
        Term::QuotElim { method, scrut, .. } => {
            always_reads(head, ctx, scrut, i, 0) || always_reads(head, ctx, method, i, args + 1)
        }
        _ => false,
    }
}

/// Whether the recursive result of a value of this shape holds no evidence of a container:
/// native code has no value for that.
fn holds_results_only(shape: &RecursiveShape) -> bool {
    match shape {
        RecursiveShape::Direct { .. } => true,
        RecursiveShape::Pi { body, .. } => holds_results_only(body),
        RecursiveShape::Sigma { domain, codomain } => [domain, codomain]
            .into_iter()
            .flatten()
            .all(|part| holds_results_only(part)),
        RecursiveShape::Former { .. } => false,
    }
}

/// Whether a value of this shape is a pair with a child in both parts, so that its
/// recursive result is a pair of results.
fn is_pair_of_results(shape: &RecursiveShape) -> bool {
    holds_results_only(shape) && pair_of_results(shape).is_ok()
}

/// The two parts of a pair of results, or the shape of the one result. A pair with a
/// child in one part has that child's result alone.
fn pair_of_results(
    shape: &RecursiveShape,
) -> Result<(&RecursiveShape, &RecursiveShape), &RecursiveShape> {
    match shape {
        RecursiveShape::Sigma {
            domain: Some(a),
            codomain: Some(b),
        } => Ok((a, b)),
        RecursiveShape::Sigma {
            domain: Some(part),
            codomain: None,
        }
        | RecursiveShape::Sigma {
            domain: None,
            codomain: Some(part),
        } => pair_of_results(part),
        one => Err(one),
    }
}

/// `t`, in which variable `i` is a recursive result of this shape: each pair of results
/// that is used whole becomes a written pair of its parts.
fn with_pairs_written(t: &Term, i: usize, shape: &RecursiveShape) -> Term {
    fn whole(t: Term, shape: &RecursiveShape) -> Term {
        match pair_of_results(shape) {
            Ok((a, b)) => Term::pair(whole(Term::proj1(t.clone()), a), whole(Term::proj2(t), b)),
            Err(_one) => t,
        }
    }
    // Past a single result a projection reads a part of that result's value.
    with_reads_replaced(t, i, &|read, path, _| {
        let part = path.iter().try_fold(shape, |shape, first| {
            let (a, b) = pair_of_results(shape).ok()?;
            Some(if *first { a } else { b })
        });
        part.map_or_else(|| read.clone(), |shape| whole(read.clone(), shape))
    })
}

/// `t`, which stands under `binders` more binders than `result`, with that recursive
/// result in place of variable `i`. A projection takes its part of a pair of results and
/// leaves the other: only a use of the whole pair reads both.
fn with_result_written(t: &Term, i: usize, result: &Term, binders: usize) -> Term {
    with_reads_replaced(t, i, &|_, path, at| {
        let mut part = result;
        let mut path = path.iter();
        let mut rest = path.as_slice();
        while let (Some(first), Some((a, b))) = (path.next(), pair_parts(part)) {
            part = if *first { a } else { b };
            rest = path.as_slice();
        }
        with_projections(weaken(part, (binders + at - i) as i64), rest)
    })
}

/// `t` with projections around it, the first one first; `true` stands for a first part.
fn with_projections(t: Term, path: &[bool]) -> Term {
    path.iter().fold(t, |part, first| {
        if *first {
            Term::proj1(part)
        } else {
            Term::proj2(part)
        }
    })
}

/// The parts of a written pair.
fn pair_parts(t: &Term) -> Option<(&Term, &Term)> {
    match t {
        Term::Pair(a, b) => Some((a, b)),
        Term::Ascript(x, _) => pair_parts(x),
        _ => None,
    }
}

/// `t` with `replace` in place of each read of variable `i` that runs. A read is the
/// variable with all the projections around it. `replace` gets it, the projections from
/// the variable outwards, `true` for a first part, and the variable's index there.
fn with_reads_replaced(
    t: &Term,
    i: usize,
    replace: &dyn Fn(&Term, &[bool], usize) -> Term,
) -> Term {
    fn path(t: &Term, i: usize) -> Option<Vec<bool>> {
        let (part, first) = match t {
            Term::Var(j) => return (*j == i).then(Vec::new),
            Term::Ascript(x, _) => return path(x, i),
            Term::Proj1(x) => (x, true),
            Term::Proj2(x) => (x, false),
            _ => return None,
        };
        let mut path = path(part, i)?;
        path.push(first);
        Some(path)
    }
    if runtime_uses(t, i) == 0 {
        return t.clone();
    }
    if let Some(path) = path(t, i) {
        return replace(t, &path, i);
    }
    let here = |t: &Term| Box::new(with_reads_replaced(t, i, replace));
    let under = |t: &Term| Box::new(with_reads_replaced(t, i + 1, replace));
    match t {
        Term::Lam(domain, x) => Term::Lam(domain.clone(), under(x)),
        Term::App(a, b) => Term::App(here(a), here(b)),
        Term::Pair(a, b) => Term::Pair(here(a), here(b)),
        Term::Ascript(x, ty) => Term::Ascript(here(x), ty.clone()),
        Term::Cast(a, b, e, x) => Term::Cast(a.clone(), b.clone(), e.clone(), here(x)),
        Term::J(motive, x, e) => Term::J(motive.clone(), here(x), e.clone()),
        Term::Proj1(x) => Term::Proj1(here(x)),
        Term::Proj2(x) => Term::Proj2(here(x)),
        Term::QuotClass(x) => Term::QuotClass(here(x)),
        Term::TruncProj(x) => Term::TruncProj(here(x)),
        Term::Let { ty, val, body } => Term::Let {
            ty: ty.clone(),
            val: here(val),
            body: under(body),
        },
        Term::Elim {
            fam,
            level_args,
            params,
            motive,
            methods,
            indices,
            scrut,
        } => Term::Elim {
            fam: *fam,
            level_args: level_args.clone(),
            params: params.clone(),
            motive: motive.clone(),
            methods: methods.iter().map(|method| *here(method)).collect(),
            indices: indices.clone(),
            scrut: here(scrut),
        },
        Term::QuotElim {
            motive,
            method,
            respect,
            scrut,
        } => Term::QuotElim {
            motive: motive.clone(),
            method: here(method),
            respect: respect.clone(),
            scrut: here(scrut),
        },
        // `runtime_uses` finds no use in any other form.
        t => t.clone(),
    }
}

/// The type of the parameter of a function that computes a recursive result. The ascription
/// tells it from a function that a program makes, which is not defined if it can fault. The
/// answer does not rest on that: a call of any defined function that can fault counts as one.
fn result_parameter(families: ChoiceFamilies) -> Term {
    Term::Ascript(
        Box::new(Term::indformer(families.unit, vec![])),
        Box::new(Term::Type(Level::zero())),
    )
}

/// Whether a head normal form is stuck on variable 0.
fn stuck_on_newest(head: &Term) -> bool {
    match head {
        Term::Var(0) => true,
        Term::App(x, _) | Term::Proj1(x) | Term::Proj2(x) | Term::Cast(_, _, _, x) => {
            stuck_on_newest(x)
        }
        Term::Elim { scrut, .. } | Term::QuotElim { scrut, .. } => stuck_on_newest(scrut),
        _ => false,
    }
}

/// Occurrences of variable `i` outside types, motives and equations.
fn runtime_uses(t: &Term, i: usize) -> usize {
    match t {
        Term::Var(j) => usize::from(*j == i),
        Term::Lam(_, x) => runtime_uses(x, i + 1),
        Term::App(a, b) | Term::Pair(a, b) => runtime_uses(a, i) + runtime_uses(b, i),
        Term::Ascript(x, _)
        | Term::Cast(_, _, _, x)
        | Term::J(_, x, _)
        | Term::Proj1(x)
        | Term::Proj2(x)
        | Term::QuotClass(x)
        | Term::TruncProj(x) => runtime_uses(x, i),
        Term::Let { val, body, .. } => runtime_uses(val, i) + runtime_uses(body, i + 1),
        Term::Elim { methods, scrut, .. } => {
            runtime_uses(scrut, i) + methods.iter().map(|m| runtime_uses(m, i)).sum::<usize>()
        }
        Term::QuotElim { method, scrut, .. } => runtime_uses(method, i) + runtime_uses(scrut, i),
        _ => 0,
    }
}

/// Whether running `t` reads variable `i`. Unlike [`runtime_uses`] this leaves out what
/// erasure drops from the arguments of a constructor or a constant.
fn reads(env: &GlobalEnv, t: &Term, i: usize) -> bool {
    match t {
        Term::Var(j) => *j == i,
        Term::Lam(_, x) => reads(env, x, i + 1),
        Term::App(..) => {
            let (args, _) = application_arguments(env, t);
            let head = application_head(t);
            let read: Vec<_> = args.iter().map(|a| reads(env, a, i)).collect();
            let called = reads(env, head, i);
            if called || !read.contains(&true) {
                return called;
            }
            let erased = erased_arguments(env, head, args.len());
            read.into_iter().zip(erased).any(|(r, e)| r && !e)
        }
        Term::Pair(a, b) => reads(env, a, i) || reads(env, b, i),
        Term::Ascript(x, _)
        | Term::Cast(_, _, _, x)
        | Term::J(_, x, _)
        | Term::Proj1(x)
        | Term::Proj2(x)
        | Term::QuotClass(x)
        | Term::TruncProj(x) => reads(env, x, i),
        Term::Let { val, body, .. } => reads(env, val, i) || reads(env, body, i + 1),
        Term::Elim { methods, scrut, .. } => {
            reads(env, scrut, i) || methods.iter().any(|m| reads(env, m, i))
        }
        Term::QuotElim { method, scrut, .. } => reads(env, method, i) || reads(env, scrut, i),
        _ => false,
    }
}

/// Which of the first `count` arguments of `head` erasure drops: the parameters of a
/// constructor, types and proofs. Only a constructor and a constant declare that.
fn erased_arguments(env: &GlobalEnv, head: &Term, count: usize) -> Vec<bool> {
    let (parameters, mut ty) = match head {
        Term::Constructor { id, .. } => (
            env.constructor(*id).map_or(0, |(ind, _)| ind.params.len()),
            infer_node(env, &Context::new(), head).ok(),
        ),
        Term::Const { .. } => (0, infer_node(env, &Context::new(), head).ok()),
        _ => (0, None),
    };
    let mut ctx = Context::new();
    (0..count)
        .map(|k| {
            let Some(Term::Pi(domain, rest)) = ty.take() else {
                return k < parameters;
            };
            let erased = k < parameters
                || matches!(*domain, Term::Type(_) | Term::Omega(_))
                || is_omega_classified(env, &ctx, &domain).unwrap_or(false);
            ctx.push(*domain);
            ty = Some(*rest);
            erased
        })
        .collect()
}

/// Adds the free variables of `t` that occur outside types, motives and equations.
fn runtime_variables(t: &Term, bound: usize, found: &mut BTreeSet<usize>) {
    match t {
        Term::Var(i) => found.extend(i.checked_sub(bound)),
        Term::Lam(_, x) => runtime_variables(x, bound + 1, found),
        Term::App(a, b) | Term::Pair(a, b) => {
            runtime_variables(a, bound, found);
            runtime_variables(b, bound, found);
        }
        Term::Ascript(x, _)
        | Term::Cast(_, _, _, x)
        | Term::J(_, x, _)
        | Term::Proj1(x)
        | Term::Proj2(x)
        | Term::QuotClass(x)
        | Term::TruncProj(x) => runtime_variables(x, bound, found),
        Term::Let { val, body, .. } => {
            runtime_variables(val, bound, found);
            runtime_variables(body, bound + 1, found);
        }
        Term::Elim { methods, scrut, .. } => {
            runtime_variables(scrut, bound, found);
            methods.iter().for_each(|m| runtime_variables(m, bound, found));
        }
        Term::QuotElim { method, scrut, .. } => {
            runtime_variables(method, bound, found);
            runtime_variables(scrut, bound, found);
        }
        _ => {}
    }
}

/// `let k* in λdom. body` as `λdom'. let k* in body`, where `dom'` spells the
/// bound values out. A value that one run of the body computes once at most is
/// written at its use.
fn under_parameter(head: &StrictHead<'_>, bindings: &[Kept], dom: &Term, body: &Term) -> Term {
    let count = bindings.len();
    let dom = bindings
        .iter()
        .rev()
        .fold(dom.clone(), |dom, kept| subst0(&dom, &kept.val));
    // The parameter goes from innermost to outermost.
    let inner = subst0(&shift(body, 1, count + 1), &Term::var(count));
    let body = bindings
        .iter()
        .enumerate()
        .rev()
        .fold(inner, |body, (i, kept)| {
            let val = shift(&kept.val, 1, i);
            if !kept.function && !head.used_again(&[], &body) {
                return subst0(&body, &val);
            }
            Term::Let {
                ty: Box::new(shift(&kept.ty, 1, i)),
                val: Box::new(val),
                body: Box::new(body),
            }
        });
    Term::lam(dom, body)
}

fn keep_bindings(
    env: &GlobalEnv,
    checked: &GlobalEnv,
    ctx: &mut Scope,
    mut bindings: std::collections::VecDeque<Kept>,
    head: &Term,
    folds: &BTreeSet<GlobalId>,
    work: &KeptWork,
    memo: &mut ClassifyMemo,
) -> Term {
    let Some(first) = bindings.pop_front() else {
        return normalize_components(env, checked, ctx, head.clone(), folds, work, memo);
    };
    // The body's types spell the value as it was. After `apply_in_arms` the
    // kernel no longer equates the two.
    let body = memo.under_scope(
        ctx,
        |ctx| ctx.keep(checked, &first),
        |ctx, memo| keep_bindings(env, checked, ctx, bindings, head, folds, work, memo),
    );
    // Only now is every projection of a constructor taken that seemed to read the value.
    // It cannot fault, so it goes if nothing that runs reads it. Native code may not even
    // have a form for it.
    if first.only_once && !reads(checked, &body, 0) {
        return subst0(&body, &first.written);
    }
    let normal = normalize_components(env, checked, ctx, first.val, folds, work, memo);
    // The kernel gives a recursive result its motive applied to the child, and a child in a
    // pair that is written out is a projection of it. For that pair it infers no type.
    Term::Let {
        ty: Box::new(take_pair_projections(&first.ty)),
        val: Box::new(normal),
        body: Box::new(body),
    }
}

/// Takes the `J` step that `h` is stuck on, if any. The kernel types a `J`
/// before reducing it. Where recursive functions are opaque an admitted base
/// can fail to type, so the step is taken in the checked environment.
fn step_stuck_j(checked: &GlobalEnv, ctx: &Context, h: &Term) -> Option<Term> {
    match h {
        Term::J(motive, base, eq) => ken_kernel::obs::j_reduce(checked, ctx, motive, base, eq),
        Term::App(f, a) => Some(Term::app(step_stuck_j(checked, ctx, f)?, (**a).clone())),
        Term::Proj1(p) => Some(Term::proj1(step_stuck_j(checked, ctx, p)?)),
        Term::Proj2(p) => Some(Term::proj2(step_stuck_j(checked, ctx, p)?)),
        _ => None,
    }
}

/// Weak-head reduction in the view `env`, taking each stuck `J` step in the
/// environment `checked`, where the body was admitted.
fn whnf_admitted(env: &GlobalEnv, checked: &GlobalEnv, ctx: &Scope, t: &Term) -> Term {
    let mut h = whnf(env, &ctx.run, t);
    while let Some(next) = step_stuck_j(checked, ctx, &h) {
        h = whnf(env, &ctx.run, &next);
    }
    h
}

/// Runtime-build normalization of a checked executable body. This uses the
/// kernel's folding normal form, but returns a subterm whose kernel-inferred
/// type is Ω-classified (the predicate `visit` erases on) as written before
/// weak-head reduction. An unclassified subterm is not skipped. After whnf,
/// selected noncanonical applications keep their heads folded; their arguments
/// still go through both gates. Each gate only declines kernel reductions,
/// so the result is a reduct of `t`, convertible at the same type (`16 §8.2`).
/// One step is not a kernel reduction: `apply_in_arms` gives the arguments of a
/// stuck match to its arms, which the kernel does not equate with the match
/// applied to them. It does the same work in the same order: the scrutinee, the
/// chosen arm, then the arguments. A proof is kept as written, so one about the
/// match no longer fits a value changed this way. The step is therefore taken
/// only where the term runs and native code could not carry it as it is.
/// J subtrees keep the kernel's folding treatment, including recorded endpoints.
/// `env` decides what unfolds; `checked`, where the body was admitted, answers
/// every question about a type.
pub(crate) fn normalize_runtime_body(
    env: &GlobalEnv,
    checked: &GlobalEnv,
    ctx: &mut Context,
    t: &Term,
    folds: &BTreeSet<GlobalId>,
    work: &KeptWork,
    memo: &mut ClassifyMemo,
) -> Term {
    let mut scope = Scope::for_work(ctx, work);
    normalize_in(env, checked, &mut scope, t, folds, work, memo)
}

fn normalize_in(
    env: &GlobalEnv,
    checked: &GlobalEnv,
    ctx: &mut Scope,
    t: &Term,
    folds: &BTreeSet<GlobalId>,
    work: &KeptWork,
    memo: &mut ClassifyMemo,
) -> Term {
    if work.copies.get() == Some(0) || !work.step() || !memo.step() {
        return t.clone();
    }
    let ty = infer_node(checked, ctx, t);
    // A term without a type would be taken for data that runs. The kernel infers
    // none for a bare λ, pair or `refl`, and those compute nothing themselves.
    debug_assert!(
        !work.once || !matches!(&ty, Err(error) if !is_uninferable_introduction(error)),
        "a term being normalized is ill typed: {ty:?}"
    );
    // A type, or a function that returns one, does not run.
    let is_type = ty
        .as_ref()
        .is_ok_and(|ty| memo.type_level(checked, &mut ctx.types, ty) != TypeLevel::Value);
    let is_function = ty
        .as_ref()
        .is_ok_and(|ty| matches!(whnf(checked, ctx, ty), Term::Pi(..)));
    let is_proof = ty
        .and_then(|ty| memo.classify(checked, ctx, &ty))
        .unwrap_or(false);
    if is_proof {
        return t.clone();
    }
    // Nothing in a type needs the form native code can carry.
    if is_type && !memo.in_type {
        memo.in_type = true;
        let normal = normalize_in(env, checked, ctx, t, folds, work, memo);
        memo.in_type = false;
        return normal;
    }
    let choices = !memo.asking;
    let strict = |once: bool| StrictHead {
        env,
        checked,
        work,
        once,
        choices,
        in_front: work.binds_in_front,
    };
    let head = |ctx: &mut Scope, once: bool| {
        let depth = ctx.len();
        let reduced = strict(once).head(ctx, t);
        ctx.truncate(depth);
        reduced
    };
    if !is_type && (work.once || work.mentions(env, ctx, t)) {
        let (mut bindings, mut reduced) = head(ctx, work.once);
        // Native lowering accepts no binding in front of a function. A function
        // given to a call has its bindings before that call (`open_functions`).
        // Here there is no call: a binding that only avoids a repetition moves
        // under the parameter, where it runs once per call. If another kind
        // stands there too, the function is reduced again without the first kind.
        let is_function = is_function || matches!(reduced, Term::Lam(..));
        if is_function && bindings.iter().any(|kept| kept.only_once) {
            match &reduced {
                Term::Lam(dom, body) if bindings.iter().all(|kept| kept.only_once) => {
                    reduced = under_parameter(&strict(true), &bindings, dom, body);
                    bindings.clear();
                }
                _ => (bindings, reduced) = head(ctx, false),
            }
        } else {
            (bindings, reduced) = strict(work.once).drop_single_uses(bindings, reduced);
        }
        return keep_bindings(
            env,
            checked,
            ctx,
            bindings.into(),
            &reduced,
            folds,
            work,
            memo,
        );
    }
    let h = whnf_admitted(env, checked, ctx, t);
    if let Some((head, args)) = ken_kernel::folded_application(t, &h, folds) {
        return args.into_iter().fold(head.clone(), |f, a| {
            Term::app(
                f,
                normalize_in(env, checked, ctx, a, folds, work, memo),
            )
        });
    }
    normalize_components(env, checked, ctx, h, folds, work, memo)
}

/// The match that gives each arm the arguments of the stuck match `t` is, or
/// `None` where `t` keeps its form. The arms of such a match are functions,
/// which native code cannot carry as its answer.
///
/// The match compiler writes this form for a pattern that splits a field before
/// others: each arm is a function of the later fields. No arm is copied. `None`
/// stands for a match with an arm that reads a recursive result, for one with an
/// arm that [`with_all_fields_bound`] leaves without all its fields, for an
/// argument whose type depends on the value matched on, and for what erasure
/// repairs itself. Erasure does not do that `inside_split`, where `t` stands in an
/// arm that waits for more arguments (see [`with_all_fields_bound`]).
fn apply_in_arms(
    env: &GlobalEnv,
    checked: &GlobalEnv,
    ctx: &mut Scope,
    work: &KeptWork,
    t: &Term,
    inside_split: bool,
) -> Option<Term> {
    if !matches!((t, application_head(t)), (Term::App(..), Term::Elim { .. })) {
        return None;
    }
    let (head, args) = peel_app(t);
    let Term::Elim {
        fam,
        level_args,
        params,
        motive,
        methods,
        indices,
        scrut,
    } = head
    else {
        return None;
    };
    let ind = checked.inductive(fam)?;
    let binders = known_method_binders(checked, fam, &methods)?;
    let bound = |(method, binders): (&Term, &usize)| leading_lambdas(method) >= *binders;
    if uses_induction(checked, fam, &methods) || !methods.iter().zip(&binders).all(bound) {
        return None;
    }
    let depth = ctx.len();
    let applied = apply_motive_body(checked, ctx, &motive, indices.len() + 1, &args);
    let performed = applied.as_ref().is_some_and(|(_, answer)| {
        let head = application_head(answer);
        matches!(head, Term::IndFormer { id, .. } if Some(*id) == work.host_tree)
    });
    ctx.truncate(depth);
    let (motive, _) = applied?;
    let repaired = !performed && !inside_split;
    if repaired && erasure_applies(env, checked, ctx, &methods, &binders, &args) {
        return None;
    }
    let methods = methods
        .into_iter()
        .zip(binders)
        .enumerate()
        .map(|(k, (method, binders))| {
            // The type of a hypothesis names the match's answer, so the binders
            // are read from the new method type.
            let mut expected =
                method_type_node(checked, ctx, ind, k, &motive, &params, &level_args).ok()?;
            let mut domains = Vec::new();
            let mut body = method;
            while domains.len() < binders {
                let (Term::Lam(_, inner), Term::Pi(domain, rest)) =
                    (body, whnf(checked, ctx, &expected))
                else {
                    return None;
                };
                ctx.push((*domain).clone());
                domains.push(*domain);
                (body, expected) = (*inner, *rest);
            }
            ctx.truncate(depth);
            // A variable takes the place of the parameter. As an argument it would count as
            // read, also where the arm drops it.
            let given = args.iter().map(|a| weaken(a, binders as i64));
            let body = given.fold(body, |f, a| match (f, a) {
                (Term::Lam(_, body), a @ Term::Var(_)) => subst0(&body, &a),
                (f, a) => Term::app(f, a),
            });
            Some(under_lambdas(domains, body))
        })
        .collect::<Option<Vec<_>>>();
    ctx.truncate(depth);
    Some(Term::Elim {
        fam,
        level_args,
        params,
        motive: Box::new(motive),
        methods: methods?,
        indices,
        scrut,
    })
}

/// The match `t` with arms that bind all their fields, or `None` where it has no other arm
/// that can.
///
/// The match compiler stops an arm at a pattern that splits a field, and binds the later
/// fields behind the split:
///
/// ```text
/// λd. match d { Mk0 f _ ↦ λk. body }     becomes     λd k. match d { Mk0 f _ ↦ body }
/// ```
/// What reads a match takes the arm for its answer, so a bind over the first form stays data,
/// and what follows it is copied into each arm. No fault moves: a method always gets all its
/// fields at once, and they are variables here. Nothing is copied.
///
/// An arm keeps its form as a whole where [`apply_in_arms`] gives the later fields to no arm
/// behind the split, or where one of those reads a recursive result of `t`.
///
/// `inside_split`, `t` is such a split itself, in an arm that waits for more fields. All
/// matches down to the arms that take these are done first then, also behind an arm that
/// has its own fields: another field of the outer arm may be split there.
fn with_all_fields_bound(
    env: &GlobalEnv,
    checked: &GlobalEnv,
    ctx: &mut Scope,
    work: &KeptWork,
    t: &Term,
    inside_split: bool,
) -> Option<Term> {
    let Term::Elim {
        fam,
        level_args,
        params,
        motive,
        methods,
        indices,
        scrut,
    } = t
    else {
        return None;
    };
    let stops = |(method, binders): (&Term, &usize)| {
        let mut body = method;
        let mut bound = 0;
        while let (Term::Lam(_, inner), true) = (body, bound < *binders) {
            (body, bound) = (inner, bound + 1);
        }
        bound < *binders && matches!(body, Term::Elim { .. })
    };
    let binders = known_method_binders(checked, *fam, methods)?;
    if !inside_split && !methods.iter().zip(&binders).any(stops) {
        return None;
    }
    let ind = checked.inductive(*fam)?;
    let results = method_binders(checked, *fam);
    let mut changed = false;
    let methods = methods
        .iter()
        .zip(&binders)
        .enumerate()
        .map(|(k, (method, binders))| {
            let depth = ctx.len();
            let bound = if stops((method, binders)) {
                let ty = method_type_node(checked, ctx, ind, k, motive, params, level_args);
                ty.ok().and_then(|ty| {
                    let (results, inside) = (results[k], inside_split);
                    arm_with_all_fields(env, checked, ctx, work, method, ty, results, inside)
                })
            } else if inside_split {
                let (mut domains, mut body) = (Vec::new(), method);
                while let Term::Lam(domain, inner) = body {
                    ctx.push((**domain).clone());
                    domains.push((**domain).clone());
                    body = inner;
                }
                with_all_fields_bound(env, checked, ctx, work, body, true)
                    .map(|body| under_lambdas(domains, body))
            } else {
                None
            };
            ctx.truncate(depth);
            changed |= bound.is_some();
            bound.unwrap_or_else(|| method.clone())
        })
        .collect();
    changed.then(|| Term::Elim {
        fam: *fam,
        level_args: level_args.clone(),
        params: params.clone(),
        motive: motive.clone(),
        methods,
        indices: indices.clone(),
        scrut: scrut.clone(),
    })
}

/// `method : ty`, which stops at a match before it has its `binders`, as one that binds them
/// all in front of that match. Leaves `ctx` extended.
fn arm_with_all_fields(
    env: &GlobalEnv,
    checked: &GlobalEnv,
    ctx: &mut Scope,
    work: &KeptWork,
    method: &Term,
    mut ty: Term,
    (fields, results): (usize, usize),
    inside_split: bool,
) -> Option<Term> {
    let mut domains = Vec::new();
    let mut body = method;
    while let Term::Lam(_, inner) = body {
        let Term::Pi(domain, rest) = whnf(checked, ctx, &ty) else {
            return None;
        };
        ctx.push((*domain).clone());
        domains.push(*domain);
        (body, ty) = (inner, *rest);
    }
    // The arms of the split bind their own fields first.
    let split = with_all_fields_bound(env, checked, ctx, work, body, true);
    let split = split.as_ref().unwrap_or(body);
    let later = fields + results - domains.len();
    for _ in 0..later {
        let Term::Pi(domain, rest) = whnf(checked, ctx, &ty) else {
            return None;
        };
        ctx.push((*domain).clone());
        domains.push(*domain);
        ty = *rest;
    }
    let fields = (0..later).rev().map(Term::var);
    let given = fields.fold(weaken(split, later as i64), Term::app);
    let body = apply_in_every_arm(env, checked, ctx, work, &given, inside_split)?;
    // The recursive results stand behind the fields.
    let reads = (0..results).any(|i| runtime_uses(&body, i) > 0);
    (!reads).then(|| under_lambdas(domains, body))
}

/// [`apply_in_arms`], and the same in each arm that is a match again. So an argument reaches
/// the arms that take it, and one that they all drop is gone.
fn apply_in_every_arm(
    env: &GlobalEnv,
    checked: &GlobalEnv,
    ctx: &mut Scope,
    work: &KeptWork,
    t: &Term,
    inside_split: bool,
) -> Option<Term> {
    let mut applied = apply_in_arms(env, checked, ctx, work, t, inside_split)?;
    let Term::Elim { fam, methods, .. } = &mut applied else {
        unreachable!("a match stays one")
    };
    let binders = known_method_binders(checked, *fam, methods)?;
    for (method, binders) in methods.iter_mut().zip(binders) {
        let depth = ctx.len();
        let mut domains = Vec::new();
        let mut body = &*method;
        while let (Term::Lam(domain, inner), true) = (body, domains.len() < binders) {
            ctx.push((**domain).clone());
            domains.push((**domain).clone());
            body = inner;
        }
        let inner = apply_in_every_arm(env, checked, ctx, work, body, true);
        ctx.truncate(depth);
        if let Some(inner) = inner {
            *method = under_lambdas(domains, inner);
        }
    }
    Some(applied)
}

/// The motive with `binders` binders whose answer is what `motive` answers once
/// it has `args`, and that answer reduced. Leaves `ctx` extended by the binders.
fn apply_motive_body(
    env: &GlobalEnv,
    ctx: &mut Scope,
    motive: &Term,
    binders: usize,
    args: &[Term],
) -> Option<(Term, Term)> {
    let mut domains = Vec::new();
    let mut answer = motive;
    while domains.len() < binders {
        match answer {
            Term::Ascript(x, _) => answer = x,
            Term::Lam(domain, body) => {
                ctx.push((**domain).clone());
                domains.push((**domain).clone());
                answer = body;
            }
            _ => return None,
        }
    }
    let answer = args.iter().try_fold(answer.clone(), |answer, a| {
        let Term::Pi(domain, codomain) = whnf(env, ctx, &answer) else {
            return None;
        };
        // The two shifts differ only at a variable that the motive binds. The type of a
        // recursive result is the outer motive applied to the field, and that may drop it.
        let names_one = |ty: &Term| shift(ty, 1, 0) != shift(ty, 1, binders);
        let depends = names_one(&domain) && names_one(&ken_kernel::normalize(env, ctx, &domain));
        (!depends).then(|| subst0(&codomain, &weaken(a, binders as i64)))
    })?;
    let reduced = whnf(env, ctx, &answer);
    Some((under_lambdas(domains, answer), reduced))
}

fn under_lambdas(domains: Vec<Term>, body: Term) -> Term {
    let bind = |body, domain| Term::lam(domain, body);
    domains.into_iter().rev().fold(body, bind)
}

/// Whether erasure gives the arms their argument itself: it does for one that it
/// can copy, where each arm takes just that one (`apply_runtime_callee`). That
/// form is left alone, because a proof about it still fits. A proof is dropped
/// before erasure could give it to an arm.
fn erasure_applies(
    env: &GlobalEnv,
    checked: &GlobalEnv,
    ctx: &mut Scope,
    methods: &[Term],
    binders: &[usize],
    args: &[Term],
) -> bool {
    let depth = ctx.len();
    let [a] = args else {
        return false;
    };
    let is_proof = || {
        let ty = infer_node(checked, ctx, a);
        ty.and_then(|ty| is_omega_classified(checked, ctx, &ty))
    };
    copyable(env, checked, ctx, a)
        && !is_proof().unwrap_or(false)
        && methods.iter().zip(binders).all(|(method, binders)| {
            let mut body = method;
            for _ in 0..*binders {
                let Term::Lam(domain, inner) = body else {
                    return false;
                };
                ctx.push((**domain).clone());
                body = inner;
            }
            let takes_one = match whnf_admitted(env, checked, ctx, body) {
                Term::Lam(domain, inner) => {
                    ctx.push(*domain);
                    !matches!(whnf_admitted(env, checked, ctx, &inner), Term::Lam(..))
                }
                _ => false,
            };
            ctx.truncate(depth);
            takes_one
        })
}

/// Whether erasure turns `a` into an expression that it copies freely
/// (`runtime_arg_is_duplicable`).
fn copyable(env: &GlobalEnv, checked: &GlobalEnv, ctx: &Scope, a: &Term) -> bool {
    let copyable = |a: &Term| copyable(env, checked, ctx, a);
    match whnf_admitted(env, checked, ctx, a) {
        Term::Var(_) | Term::IntLit(_) | Term::Const { .. } | Term::Constructor { .. } => true,
        Term::Proj1(p) | Term::Proj2(p) => copyable(&p),
        Term::Pair(x, y) => copyable(&x) && copyable(&y),
        a @ Term::App(..) => {
            let (head, args) = peel_app(&a);
            matches!(head, Term::Constructor { .. }) && args.iter().all(copyable)
        }
        _ => false,
    }
}

/// Normalize an arm from its binder number `at`, with those of its binders
/// marked that are recursive results. Each is marked once it is in the context:
/// its own type is outside its scope.
fn normalize_arm(
    env: &GlobalEnv,
    checked: &GlobalEnv,
    ctx: &mut Scope,
    arm: &Term,
    at: usize,
    (results, families): (&Results, &Families),
    folds: &BTreeSet<GlobalId>,
    work: &KeptWork,
    memo: &mut ClassifyMemo,
) -> Term {
    let is_left = results.range(at..).next().is_some() || families.range(at..).next().is_some();
    let (Term::Lam(domain, body), true) = (arm, is_left) else {
        return normalize_in(env, checked, ctx, arm, folds, work, memo);
    };
    let normal = normalize_in(env, checked, ctx, domain, folds, work, memo);
    let body = memo.under_scope(
        ctx,
        |ctx| ctx.push((**domain).clone()),
        |ctx, memo| {
            let own = results.get(&at).map(|needed| (0, *needed)).into_iter().collect();
            let _marked = work.faults.mark(ctx.len() - 1, &own);
            let _noted = work.families.mark(ctx.len() - 1, families.get(&at).copied());
            let results = (results, families);
            normalize_arm(env, checked, ctx, body, at + 1, results, folds, work, memo)
        },
    );
    Term::lam(normal, body)
}

/// Bind each recursive result that one run of its arm can read more than once. The
/// erasure makes a call of each read, and two calls at every level double the work with
/// each. A result that one run reads once at most stays where it is read.
///
/// A result is evaluated only by a run that reads it (`42 §3.3`). One that cannot fault is
/// bound at the start of the arm, with the question whether this run does
/// ([`bind_if_read`]). One that can is bound where every run does. `marks`
/// says for each arm which results those are, and `families` what each result's fold recurs
/// over. `answer` is the type of the match if it does not name what is matched. Answers
/// whether a result was bound.
fn share_results(
    head: &StrictHead<'_>,
    ctx: &mut Scope,
    fam: GlobalId,
    methods: &mut [Term],
    marks: &[Results],
    families: &[Families],
    answer: Option<&Term>,
) -> bool {
    let mut any = false;
    let depth = ctx.len();
    let constructors = head
        .checked
        .inductive(fam)
        .map_or(&[][..], |family| &family.constructors);
    let arms = constructors
        .iter()
        .zip(results_of_arms(head.env, fam))
        .zip(marks.iter().zip(families));
    for (method, ((c, results), known)) in methods.iter_mut().zip(arms) {
        let mut body = &*method;
        for _ in 0..results.binders {
            let Term::Lam(domain, inner) = body else {
                break;
            };
            ctx.push((**domain).clone());
            body = inner;
        }
        if ctx.len() == depth + results.binders {
            let answer = answer.map(|ty| weaken(ty, results.binders as i64));
            if let Some(shared) = share_in_arm(head, ctx, body, c, &results, known, answer) {
                any = true;
                *method = (0..results.binders).fold(shared, |body, i| {
                    let domain = ctx.lookup(i).expect("a binder of the arm");
                    Term::lam(domain.clone(), body)
                });
            }
        }
        ctx.truncate(depth);
    }
    any
}

/// The recursive results among the binders of an arm.
struct ArmResults {
    /// How many binders the arm has.
    binders: usize,
    /// The place of each result among them, and of the field that it comes from.
    results: Vec<(usize, usize)>,
}

/// For each arm of a match on `fam`: its induction hypotheses and, if `fam` is the
/// evidence of a container, the fields that hold the results of its elements. The
/// container's own fields stand before those, in their order.
fn results_of_arms(env: &GlobalEnv, fam: GlobalId) -> Vec<ArmResults> {
    let Some(ind) = env.inductive(fam) else {
        return Vec::new();
    };
    let is_evidence = env.all_support_origin(fam).is_some();
    let of_arm = |(ordinal, c): (usize, &ConstructorDecl)| {
        let fields = c.args.len();
        let own = recursive_shapes(env, c, fam, ind.params.len()).unwrap_or_default();
        let evidence = match is_evidence {
            true => all_support_evidence_positions(env, fam, ordinal).unwrap_or_default(),
            false => Vec::new(),
        };
        let first = fields - evidence.len();
        let evidence = evidence.iter().enumerate();
        let evidence = evidence.map(|(i, field)| (first + i, *field));
        let hypotheses = own.iter().enumerate();
        let hypotheses = hypotheses.map(|(i, shape)| (fields + i, shape.position));
        ArmResults {
            binders: fields + own.len(),
            results: evidence.chain(hypotheses).collect(),
        }
    };
    ind.constructors.iter().enumerate().map(of_arm).collect()
}

/// The shape of recursive result number `result` of an arm of a match on `c`'s family. It
/// is that of the field the result comes from, in `fold`, the family that the fold recurs
/// over. For a child in a container's evidence, `field` is the type of that field.
fn shape_of_result(
    checked: &GlobalEnv,
    c: &ConstructorDecl,
    result: usize,
    field: &Term,
    fold: GlobalId,
) -> Option<RecursiveShape> {
    let count = checked.inductive(fold)?.params.len();
    let shape = match result.checked_sub(c.args.len()) {
        Some(hypothesis) => {
            let own = recursive_shapes(checked, c, fold, count).ok()?;
            own.into_iter().nth(hypothesis)?
        }
        None => {
            let field = ConstructorDecl {
                args: vec![field.clone()],
                ..c.clone()
            };
            recursive_shapes(checked, &field, fold, count).ok()?.pop()?
        }
    };
    Some(shape.shape)
}

/// Where the `let` of a recursive result goes.
#[derive(Clone, Copy)]
enum Binding<'a> {
    /// In each place where every run reads it, for one that can fault.
    WhereRead,
    InFront,
    /// In front, with the question whether this run reads it. Nothing is bound if every run
    /// does, or if that cannot be told. The results at these levels are bound further out.
    IfRead(&'a Levels),
}

/// `body`, which stands under the binders of its arm for constructor `c`, with a `let` for
/// each result that one run of it can read more than once, or `None` if there is none.
fn share_in_arm(
    head: &StrictHead<'_>,
    ctx: &mut Scope,
    body: &Term,
    c: &ConstructorDecl,
    results: &ArmResults,
    (marks, families): (&Results, &Families),
    answer: Option<Term>,
) -> Option<Term> {
    let index = |binder: usize| results.binders - 1 - binder;
    let level = |ctx: &Scope, binder: usize| ctx.len() - 1 - index(binder);
    let may_add = head.work.may_add.get();
    let can_fault = |result: usize| marks.get(&result).is_some_and(|mark| mark.fold.is_some());
    let family = |result: usize| families.get(&result).copied();
    let typed = |ctx: &Scope, result: usize, field: usize| {
        let i = index(result);
        let ty = weaken(ctx.lookup(i)?, i as i64 + 1);
        Some((i, ty, ctx.lookup(index(field))?.clone()))
    };
    let shape = |result: usize, field: &Term| {
        let fold = family(result)?;
        shape_of_result(head.checked, c, result, field, fold)
    };
    let bind = |ctx: &mut Scope, body: &Term, (result, field): (usize, usize), binding| {
        let (i, ty, field) = typed(ctx, result, field)?;
        match shape(result, &field) {
            Some(shape) => bind_parts(head, ctx, body, i, &ty, &shape, binding),
            None if can_fault(result) => None,
            None if !is_one_result(head.checked, ctx, &ty, &field) => None,
            None => bind_one(head, ctx, body, i, &ty, binding),
        }
    };
    let mut bound: Option<Term> = None;
    // Whether a run reads a result can depend on another one that every run reads. So those
    // that ask are bound first, which is further in.
    let mut asking = BTreeSet::new();
    let mut finished = Levels::new();
    if results
        .results
        .iter()
        .any(|(result, _)| !can_fault(*result))
    {
        let _sharing = head.work.share(
            results
                .results
                .iter()
                .map(|(result, _)| level(ctx, *result)),
        );
        let read = results.results.iter().filter(|(result, field)| {
            let Some((i, ty, field)) = typed(ctx, *result, *field) else {
                return false;
            };
            let is_one = match shape(*result, &field) {
                Some(shape) => holds_results_only(&shape) && pair_of_results(&shape).is_err(),
                None => !can_fault(*result) && is_one_result(head.checked, ctx, &ty, &field),
            };
            is_one && head.bindable(ctx, &ty) && always_reads(head, ctx, body, i, 0)
        });
        let read: Vec<_> = read.map(|(result, _)| *result).collect();
        finished.extend(read.into_iter().map(|result| level(ctx, result)));
        for &(result, field) in results.results.iter().rev() {
            let body = bound.as_ref().unwrap_or(body);
            if !can_fault(result) {
                let with = bind(ctx, body, (result, field), Binding::IfRead(&finished));
                asking.extend(with.is_some().then_some(result));
                bound = with.or(bound);
            }
        }
    }
    // The first result is the outermost.
    for &(result, field) in results.results.iter().rev() {
        if asking.contains(&result) {
            continue;
        }
        let body = bound.as_ref().unwrap_or(body);
        let Some((i, ty, _)) = typed(ctx, result, field) else {
            continue;
        };
        let binding = match can_fault(result) {
            true => Binding::WhereRead,
            false => Binding::InFront,
        };
        let with = bind(ctx, body, (result, field), binding);
        let known = (marks.get(&result).copied(), family(result));
        let with = with
            .or_else(|| with_container_opened(head, ctx, body, i, &ty, known, answer.as_ref()));
        bound = with.or(bound);
    }
    if may_add.is_none() {
        head.work.may_add.set(None);
    }
    // Native lowering accepts no binding in front of a function.
    bound.filter(|_| !is_function(head.checked, ctx, body))
}

/// `t` with a `let` for variable `i`, one result of type `ty`, if one run reads it again.
fn bind_one(
    head: &StrictHead<'_>,
    ctx: &mut Scope,
    t: &Term,
    i: usize,
    ty: &Term,
    binding: Binding<'_>,
) -> Option<Term> {
    if !head.bindable(ctx, ty) {
        return None;
    }
    match binding {
        Binding::WhereRead => bind_where_read(head, ctx, t, i, ty, &Levels::new(), &Known::new()),
        _ if !reads_again(head, t, i) => None,
        Binding::InFront => Some(bind_result(t, i, ty.clone())),
        Binding::IfRead(finished) => bind_if_read(head, ctx, t, i, ty, finished),
    }
}

/// `t` with variable `i`, a result of this shape, bound. The results in a pair of them are
/// bound each for itself: native code has no value for them together.
fn bind_parts(
    head: &StrictHead<'_>,
    ctx: &mut Scope,
    t: &Term,
    i: usize,
    ty: &Term,
    shape: &RecursiveShape,
    binding: Binding<'_>,
) -> Option<Term> {
    if !holds_results_only(shape) || runtime_uses(t, i) == 0 {
        return None;
    }
    let Ok((first, second)) = pair_of_results(shape) else {
        return bind_one(head, ctx, t, i, ty, binding);
    };
    // A use of the whole pair reads both parts. One that can fault was written so before.
    let can_fault = matches!(binding, Binding::WhereRead);
    let written = (!can_fault).then(|| with_pairs_written(t, i, shape));
    let t = written.as_ref().unwrap_or(t);
    let Term::Sigma(first_ty, second_ty) = whnf(head.checked, ctx, ty) else {
        return None;
    };
    // Each part gets a variable for as long as it takes to bind it.
    let split = with_reads_replaced(&shift(t, 2, 0), i + 2, &|read, path, at| {
        let Some((is_first, rest)) = path.split_first() else {
            return read.clone();
        };
        let part = Term::var(at - (i + 2) + usize::from(*is_first));
        with_projections(part, rest)
    });
    let depth = ctx.len();
    ctx.push((*first_ty).clone());
    ctx.push((*second_ty).clone());
    let parts = [
        (1, weaken(&first_ty, 2), first),
        (0, weaken(&second_ty, 1), second),
    ];
    let bound = match binding {
        Binding::IfRead(finished) => bind_parts_if_read(head, ctx, &split, &parts, finished),
        binding => parts.iter().rev().fold(None, |bound, (part, ty, shape)| {
            let t = bound.as_ref().unwrap_or(&split);
            bind_parts(head, ctx, t, *part, ty, shape, binding).or(bound)
        }),
    };
    ctx.truncate(depth);
    let pair = Term::var(i);
    let split = subst0(&bound?, &weaken(&Term::proj2(pair.clone()), 1));
    Some(subst0(&split, &Term::proj1(pair)))
}

/// [`bind_parts`] with [`Binding::IfRead`] for the two `parts` of a pair, which are the newest
/// variables of `ctx`. If one of them asks, the other is bound around it.
fn bind_parts_if_read(
    head: &StrictHead<'_>,
    ctx: &mut Scope,
    t: &Term,
    parts: &[(usize, Term, &RecursiveShape); 2],
    finished: &Levels,
) -> Option<Term> {
    let depth = ctx.len();
    let _sharing = head.work.share([depth - 2, depth - 1]);
    let mut bound: Option<Term> = None;
    let mut left = Vec::new();
    for (at, (part, ty, shape)) in parts.iter().enumerate().rev() {
        let (other, other_ty, other_shape) = &parts[1 - at];
        let mut finished = finished.clone();
        // The other part is bound further out if it does not ask.
        if pair_of_results(other_shape).is_err()
            && head.bindable(ctx, other_ty)
            && always_reads(head, ctx, t, *other, 0)
        {
            finished.insert(depth - 1 - other);
        }
        let t = bound.as_ref().unwrap_or(t);
        match bind_parts(head, ctx, t, *part, ty, shape, Binding::IfRead(&finished)) {
            Some(with) => bound = Some(with),
            None => left.push((part, ty, shape)),
        }
    }
    bound.as_ref()?;
    for (part, ty, shape) in left {
        let t = bound.as_ref().unwrap_or(t);
        bound = bind_parts(head, ctx, t, *part, ty, shape, Binding::InFront).or(bound);
    }
    bound
}

/// Whether one run of `t` can read variable `i` more than once.
fn reads_again(head: &StrictHead<'_>, t: &Term, i: usize) -> bool {
    path_uses(head.env, t, i, 0) > 1 || head.repeats(t, i, 0)
}

/// `t` with a `let` in front that all its reads of variable `i`, of type `ty`, go to.
fn bind_result(t: &Term, i: usize, ty: Term) -> Term {
    bind_result_to(t, i, ty, Term::var(i))
}

/// [`bind_result`] with `value` in the `let`.
fn bind_result_to(t: &Term, i: usize, ty: Term, value: Term) -> Term {
    // Variable 0 takes the place of variable `i`, which is `i + 1` under the `let`.
    let under = shift(&shift(t, 1, 0), 1, i + 2);
    Term::Let {
        ty: Box::new(ty),
        val: Box::new(value),
        body: Box::new(subst_var(&under, i + 1, &Term::var(0))),
    }
}

/// `t` with a `let` for variable `i`, of type `ty`, in each place where every run reads it,
/// if the text there reads it more than once or a run can do so. `None` if there is no
/// such place. The way there goes past a `let`, into the arms of a match, if their own
/// work does not read the variable, and into the arguments of a call and the parts of a
/// pair, which are always evaluated. An argument that erasure drops and a proof in a pair
/// are left alone: nothing runs there. Anywhere else the result is written, and computed,
/// at each read.
///
/// The `let` can stand in front of work that faults itself. Every run that gets there
/// reads the result, so a run that faults still does, but it can be the other fault that
/// it meets first. No lane tells the two apart. If a diagnostic is to name the operation
/// or its place, this has to be looked at again.
///
/// Native code cannot read the result inside a match that reads recursive results of its
/// own. If the fold cannot be a function that calls itself ([`with_definitions`]), the
/// result is bound in front of such a match. A run that does not read it there then sees
/// its fault. A match on `written_out` evidence is no such match, since it is reduced away.
/// `known` has the constructor of each variable that the way there matched on.
fn bind_where_read(
    head: &StrictHead<'_>,
    ctx: &mut Scope,
    t: &Term,
    i: usize,
    ty: &Term,
    written_out: &Levels,
    known: &Known,
) -> Option<Term> {
    let in_front = head.in_front;
    let is_enclosed = in_front && read_beside_own_results(head.env, t, i, ctx.len(), written_out);
    let is_repeated = runtime_uses(t, i) > 1 || reads_again(head, t, i);
    if !is_enclosed && !is_repeated {
        return None;
    }
    if is_repeated && always_reads(head, ctx, t, i, 0) {
        return (!is_function(head.checked, ctx, t)).then(|| bind_result(t, i, ty.clone()));
    }
    let depth = ctx.len();
    match t {
        Term::Let { ty: of, val, body }
            if runtime_uses(val, i) == 0 || never_runs(head.checked, ctx, of) =>
        {
            ctx.bind(head.checked, of, val);
            let bound = bind_where_read(head, ctx, body, i + 1, &weaken(ty, 1), written_out, known);
            ctx.truncate(depth);
            Some(Term::Let {
                ty: of.clone(),
                val: val.clone(),
                body: Box::new(bound?),
            })
        }
        Term::Elim {
            fam,
            level_args,
            params,
            motive,
            methods,
            indices,
            scrut,
        } if runtime_uses(scrut, i) == 0
            && (is_among(scrut, depth, written_out)
                || match in_front {
                    true => !reads_own_results(head.env, *fam, methods),
                    false => !uses_induction(head.env, *fam, methods),
                }) =>
        {
            let evidence = evidence_in_arms(head.env, *fam, scrut, depth, written_out);
            let binders = known_method_binders(head.env, *fam, methods)?;
            let mut any = false;
            let mut arm = |(ordinal, ((method, binders), evidence)): (_, ((&Term, _), _))| {
                let mut known = known.clone();
                known.extend(matched_level(scrut, depth).map(|level| (level, ordinal)));
                let mut domains = Vec::new();
                let mut body = method;
                while domains.len() < binders {
                    let Term::Lam(domain, inner) = body else {
                        break;
                    };
                    ctx.push((**domain).clone());
                    domains.push((**domain).clone());
                    body = inner;
                }
                let bound = (domains.len() == binders)
                    .then(|| {
                        let ty = weaken(ty, binders as i64);
                        bind_where_read(head, ctx, body, i + binders, &ty, evidence, &known)
                    })
                    .flatten();
                ctx.truncate(depth);
                any |= bound.is_some();
                bound.map_or_else(|| method.clone(), |body| under_lambdas(domains, body))
            };
            let arms = methods.iter().zip(binders).zip(&evidence);
            let methods = arms.enumerate().map(&mut arm).collect();
            any.then(|| Term::Elim {
                fam: *fam,
                level_args: level_args.clone(),
                params: params.clone(),
                motive: motive.clone(),
                methods,
                indices: indices.clone(),
                scrut: scrut.clone(),
            })
        }
        Term::Elim { scrut, .. } if !in_front && runtime_uses(scrut, i) == 0 => {
            bind_before_first_turn(head, ctx, t, i, ty, known)
        }
        Term::App(..) => {
            let (function, mut args) = peel_app(t);
            let erased = erased_arguments(head.env, &function, args.len());
            let encloses = |t: &Term| {
                in_front && read_beside_own_results(head.env, t, i, depth, written_out)
            };
            let mut any = false;
            let mut is_left = encloses(&function);
            for (a, _) in args.iter_mut().zip(erased).filter(|(_, erased)| !erased) {
                if let Some(bound) = bind_where_read(head, ctx, a, i, ty, written_out, known) {
                    *a = bound;
                    any = true;
                } else {
                    is_left |= encloses(a);
                }
            }
            if is_left && !is_function(head.checked, ctx, t) {
                head.work.moved_fault.set(true);
                return Some(bind_result(t, i, ty.clone()));
            }
            any.then(|| args.into_iter().fold(function, Term::app))
        }
        Term::Pair(..) | Term::Proj1(_) | Term::Proj2(_) | Term::Ascript(..) => {
            let (mut any, mut is_left) = (false, false);
            let bound = map_children(t, &mut |part| {
                if runtime_uses(part, i) == 0 || part_never_runs(head.checked, ctx, part) {
                    return part.clone();
                }
                let bound = bind_where_read(head, ctx, part, i, ty, written_out, known);
                any |= bound.is_some();
                is_left |= bound.is_none()
                    && in_front
                    && read_beside_own_results(head.env, part, i, depth, written_out);
                bound.unwrap_or_else(|| part.clone())
            });
            if is_left && !is_function(head.checked, ctx, t) {
                head.work.moved_fault.set(true);
                return Some(bind_result(t, i, ty.clone()));
            }
            any.then_some(bound)
        }
        t if is_enclosed && !is_function(head.checked, ctx, t) => {
            head.work.moved_fault.set(true);
            Some(bind_result(t, i, ty.clone()))
        }
        _ => None,
    }
}

/// The number of the constructor that each of some variables has, by level.
type Known = BTreeMap<usize, usize>;

/// The level of the variable that a match under `depth` binders is on.
fn matched_level(scrut: &Term, depth: usize) -> Option<usize> {
    match scrut {
        Term::Var(i) => Some(depth - 1 - i),
        _ => None,
    }
}

/// The fold `t`, which can read variable `i` in each of its turns, with a `let` for it in
/// front, for a value whose first turn always reads it. If that value's constructor is not
/// `known`, a match on it stands around: an arm of that has the fold behind the `let`, the
/// fold as it is, or the fold's own arm if no turn follows. So the fold stands at most once
/// for each constructor, however many results it reads. `None` if no first turn always reads
/// the variable.
fn bind_before_first_turn(
    head: &StrictHead<'_>,
    ctx: &mut Scope,
    t: &Term,
    i: usize,
    ty: &Term,
    known: &Known,
) -> Option<Term> {
    let Term::Elim {
        fam,
        level_args,
        params,
        motive,
        methods,
        indices,
        scrut,
    } = t
    else {
        return None;
    };
    // The arms of the match around answer what the fold does, so that has to be one type.
    let binders = indices.len() + 1;
    let answers_one_type =
        leading_lambdas(motive) == binders && !mentions_any(motive_result(motive), 0, binders);
    let level = matched_level(scrut, ctx.len())?;
    if !answers_one_type || is_function(head.checked, ctx, t) {
        return None;
    }
    let mut any = false;
    let arms = methods.iter().zip(method_binders(head.env, *fam)).enumerate();
    let arms = arms.map(|(ordinal, (method, (fields, turns)))| {
        let (domains, body) = opened(method, fields + turns)?;
        let up = domains.len();
        for domain in &domains {
            ctx.push(domain.clone());
        }
        let reads = always_reads(head, ctx, body, i + up, 0);
        ctx.truncate(ctx.len() - up);
        let arm = if reads {
            any |= known.get(&level).is_none_or(|known| *known == ordinal);
            bind_result(&weaken(t, up as i64), i + up, weaken(ty, up as i64))
        } else if (0..turns).all(|turn| runtime_uses(body, turn) == 0) {
            body.clone()
        } else {
            weaken(t, up as i64)
        };
        Some(under_lambdas(domains, arm))
    });
    let methods = arms.collect::<Option<_>>()?;
    match any {
        false => None,
        true if known.contains_key(&level) => Some(bind_result(t, i, ty.clone())),
        true => Some(Term::Elim {
            fam: *fam,
            level_args: level_args.clone(),
            params: params.clone(),
            motive: motive.clone(),
            methods,
            indices: indices.clone(),
            scrut: scrut.clone(),
        }),
    }
}

/// The domains of the first `binders` `λ`s of `t`, and what stands under them.
fn opened(mut t: &Term, binders: usize) -> Option<(Vec<Term>, &Term)> {
    let mut domains = Vec::with_capacity(binders);
    for _ in 0..binders {
        let Term::Lam(domain, body) = t else {
            return None;
        };
        domains.push((**domain).clone());
        t = body;
    }
    Some((domains, t))
}

/// Whether a match reads a recursive result of its own: an induction hypothesis, or a
/// child's result out of the evidence that it matches on.
fn reads_own_results(env: &GlobalEnv, fam: GlobalId, methods: &[Term]) -> bool {
    uses_induction(env, fam, methods)
        || methods
            .iter()
            .zip(results_of_arms(env, fam))
            .any(|(method, arm)| {
                let mut body = method;
                for _ in 0..arm.binders {
                    let Term::Lam(_, inner) = body else {
                        return !arm.results.is_empty();
                    };
                    body = inner;
                }
                let used = |result: usize| runtime_uses(body, arm.binders - 1 - result) > 0;
                arm.results.iter().any(|(result, _)| used(*result))
            })
}

/// Binders by their level, counted from the bottom of the context.
type Levels = BTreeSet<usize>;

/// Whether a match under `depth` binders is on one of the `evidence`, or a part of it.
fn is_among(scrut: &Term, depth: usize, evidence: &Levels) -> bool {
    let level = matched_variable(scrut).and_then(|i| depth.checked_sub(i + 1));
    level.is_some_and(|level| evidence.contains(&level))
}

/// For each arm of a match under `depth` binders: `evidence`, and what the arm takes out of
/// it if the match is on one of these.
fn evidence_in_arms(
    env: &GlobalEnv,
    fam: GlobalId,
    scrut: &Term,
    depth: usize,
    evidence: &Levels,
) -> Vec<Levels> {
    let is_known = is_among(scrut, depth, evidence);
    let of_arm = |arm: ArmResults| {
        let mut evidence = evidence.clone();
        if is_known {
            evidence.extend(arm.results.iter().map(|(result, _)| depth + result));
        }
        evidence
    };
    results_of_arms(env, fam).into_iter().map(of_arm).collect()
}

/// Whether a match in `t` that reads recursive results of its own reads variable `i` in one
/// of its arms. One on `written_out` evidence does not count. `t` stands under `depth`
/// binders.
fn read_beside_own_results(
    env: &GlobalEnv,
    t: &Term,
    i: usize,
    depth: usize,
    written_out: &Levels,
) -> bool {
    if runtime_uses(t, i) == 0 {
        return false;
    }
    let within = |t: &Term| read_beside_own_results(env, t, i, depth, written_out);
    let under = |t: &Term| read_beside_own_results(env, t, i + 1, depth + 1, written_out);
    match t {
        Term::Lam(_, x) => under(x),
        Term::App(a, b) | Term::Pair(a, b) => within(a) || within(b),
        Term::Ascript(x, _)
        | Term::Cast(_, _, _, x)
        | Term::J(_, x, _)
        | Term::Proj1(x)
        | Term::Proj2(x)
        | Term::QuotClass(x)
        | Term::TruncProj(x) => within(x),
        Term::Let { val, body, .. } => within(val) || under(body),
        Term::Elim {
            fam,
            methods,
            scrut,
            ..
        } => {
            let encloses =
                !is_among(scrut, depth, written_out) && reads_own_results(env, *fam, methods);
            let known = evidence_in_arms(env, *fam, scrut, depth, written_out);
            let in_arm = |(method, known): (&Term, &Levels)| {
                (encloses && runtime_uses(method, i) > 0)
                    || read_beside_own_results(env, method, i, depth, known)
            };
            within(scrut) || methods.iter().zip(&known).any(in_arm)
        }
        Term::QuotElim { method, scrut, .. } => within(method) || within(scrut),
        _ => false,
    }
}

fn is_function(checked: &GlobalEnv, ctx: &Scope, t: &Term) -> bool {
    let ty = infer_node(checked, ctx, t);
    matches!(t, Term::Lam(..)) || ty.is_ok_and(|ty| matches!(whnf(checked, ctx, &ty), Term::Pi(..)))
}

/// Whether a recursive result is one value: the result of one child. The evidence of a
/// container, or of a pair with more than one child, holds several, and native code has
/// no value for them together. `field` is the type of the field the result comes from.
/// Where the field and its result are both pairs it may be one or two, so the answer
/// is no.
fn is_one_result(checked: &GlobalEnv, ctx: &Scope, result: &Term, field: &Term) -> bool {
    let result = whnf(checked, ctx, result);
    match application_head(&result) {
        Term::IndFormer { id, .. } => checked.all_support_origin(*id).is_none(),
        Term::Sigma(..) => !matches!(whnf(checked, ctx, field), Term::Sigma(..)),
        _ => true,
    }
}

/// A call of a function that is compiled once, written out and normalized, if the
/// constants it gives leave less for native code to refuse than the function holds.
///
/// That is asked of the function and the constants alone: whatever else the
/// arguments hold stands for a variable. So the answer is the same for every such
/// call, and an argument with a fold of its own does not count.
fn written_out(
    env: &GlobalEnv,
    checked: &GlobalEnv,
    ctx: &mut Scope,
    folds: &BTreeSet<GlobalId>,
    work: &KeptWork,
    memo: &mut ClassifyMemo,
    call: &Term,
) -> Option<Term> {
    let Term::Const { id, level_args } = application_head(call) else {
        return None;
    };
    let function = work.kept.functions.get(id)?;
    let (args, _) = application_arguments(checked, call);
    let parameters = function.needs.of.len();
    if function.needs.total() == 0 || args.len() < parameters {
        return None;
    }
    let mut variables = Vec::new();
    let known: Vec<_> = args
        .iter()
        .enumerate()
        .map(|(i, a)| constant_part(env, checked, ctx, a, i, &mut variables))
        .collect::<Option<_>>()?;
    if known.iter().all(|a| matches!(a, Term::Var(_))) {
        return None;
    }
    let (params, body) = checked.transparent_body(*id)?;
    let body = subst_levels(&body, &params, level_args);
    let key = (*id, known);
    let remembered = work.kept.verdicts.borrow().get(&key).copied();
    let leaves_less = remembered.unwrap_or_else(|| {
        let defined = work.defined.take();
        let mut alone = Scope::for_work(&Context::new(), work);
        variables.iter().rev().for_each(|(ty, _)| alone.push(ty.clone()));
        let origin: Vec<_> = variables.iter().rev().map(|(_, parameter)| *parameter).collect();
        let call = key.1.iter().cloned().fold(body.clone(), Term::app);
        // The marks name levels of the context around the call.
        let marks = (work.faults.results.take(), work.calls.results.take());
        let families = work.families.take();
        // An attempt says nothing about the size of what is measured, in copies either.
        let copies = work.copies.get();
        work.copies.set(copies.map(|_| function.copies));
        let (verdict, lasting) = memo.attempt(function, origin.clone(), |memo| {
            let normal = normalize_in(env, checked, &mut alone, &call, folds, work, memo);
            if work.copies.get() == Some(0) {
                // What is half reduced is not asked, and the attempt ends like one without
                // a step left.
                memo.steps = Some(0);
                return false;
            }
            let left = needs(
                checked,
                &work.kept,
                &mut alone.types,
                origin,
                parameters,
                function.performs,
                &normal,
            );
            left.is_less_than(&function.needs)
        });
        work.faults.results.replace(marks.0);
        work.calls.results.replace(marks.1);
        work.families.put_back(families);
        work.defined.replace(defined);
        work.copies.set(copies);
        if lasting {
            work.kept.verdicts.borrow_mut().insert(key, verdict);
        }
        verdict
    });
    let call = args.into_iter().cloned().fold(body, Term::app);
    leaves_less.then(|| {
        memo.unmeasured(|memo| normalize_in(env, checked, ctx, &call, folds, work, memo))
    })
}

/// What is known of `t` while it is compiled: its constructors and literals, with
/// a variable for each other part. `variables` gets the types of these, the type
/// of variable 0 first, each with the `parameter` it stands in. `None` if one of
/// them is not closed.
fn constant_part(
    env: &GlobalEnv,
    checked: &GlobalEnv,
    ctx: &Scope,
    t: &Term,
    parameter: usize,
    variables: &mut Vec<(Term, usize)>,
) -> Option<Term> {
    let value = whnf_admitted(env, checked, ctx, t);
    if !is_constant(&value) {
        let ty = whnf(checked, ctx, &infer_node(checked, ctx, t).ok()?);
        if has_free_var(&ty, 0) {
            return None;
        }
        variables.push((ty, parameter));
        return Some(Term::Var(variables.len() - 1));
    }
    let (head, args) = peel_app(&value);
    let Term::Constructor { id, .. } = head else {
        return (!has_free_var(&value, 0)).then_some(value);
    };
    let parameters = checked.constructor(id)?.0.params.len();
    args.iter().enumerate().try_fold(head, |known, (i, a)| {
        let a = if i < parameters {
            (!has_free_var(a, 0)).then(|| a.clone())?
        } else {
            constant_part(env, checked, ctx, a, parameter, variables)?
        };
        Some(Term::app(known, a))
    })
}

/// Normalize the immediate subterms of a weak-head normal term.
fn normalize_components(
    env: &GlobalEnv,
    checked: &GlobalEnv,
    ctx: &mut Scope,
    h: Term,
    folds: &BTreeSet<GlobalId>,
    work: &KeptWork,
    memo: &mut ClassifyMemo,
) -> Term {
    if !memo.in_type {
        // Also the head of an application: its arms get their own fields before the arguments.
        if matches!(application_head(&h), Term::Elim { .. }) {
            let (head, args) = peel_app(&h);
            if let Some(bound) = with_all_fields_bound(env, checked, ctx, work, &head, false) {
                let bound = args.into_iter().fold(bound, Term::app);
                return normalize_components(env, checked, ctx, bound, folds, work, memo);
            }
        }
        if let Some(applied) = apply_in_arms(env, checked, ctx, work, &h, false) {
            return normalize_components(env, checked, ctx, applied, folds, work, memo);
        }
        if let Some(normal) = written_out(env, checked, ctx, folds, work, memo, &h) {
            return normal;
        }
    }
    let (kept, is_bound) = match application_head(&h) {
        Term::Const { id, .. } => (work.kept.functions.get(id), false),
        Term::Var(i) => (None, work.defined.borrow().contains_key(&(ctx.len() - 1 - i))),
        _ => (None, false),
    };
    // A call that stays keeps its function whole: part of a call is not written out, and
    // part of a call of a bound function would get the other arguments again.
    if kept.is_some() || is_bound {
        let (head, args) = peel_app(&h);
        let args: Vec<_> = args
            .iter()
            .map(|a| normalize_in(env, checked, ctx, a, folds, work, memo))
            .collect();
        if let Some(function) = kept.filter(|_| !memo.in_type) {
            memo.call_stays(function, &args, ctx.len());
        }
        return args.into_iter().fold(head, Term::app);
    }
    let n = |ctx: &mut Scope, memo: &mut ClassifyMemo, s: &Term| {
        normalize_in(env, checked, ctx, s, folds, work, memo)
    };
    let in_type = |ctx: &mut Scope, memo: &mut ClassifyMemo, s: &Term| {
        let outer = std::mem::replace(&mut memo.in_type, true);
        let normal = n(ctx, memo, s);
        memo.in_type = outer;
        normal
    };
    fn under(
        env: &GlobalEnv,
        checked: &GlobalEnv,
        ctx: &mut Scope,
        folds: &BTreeSet<GlobalId>,
        work: &KeptWork,
        memo: &mut ClassifyMemo,
        domain: &Term,
        body: &Term,
    ) -> Term {
        memo.under_scope(
            ctx,
            |ctx| ctx.push(domain.clone()),
            |ctx, memo| normalize_in(env, checked, ctx, body, folds, work, memo),
        )
    }
    match &h {
        Term::Pi(a, b) => {
            let a_n = n(ctx, memo, a);
            Term::pi(a_n, under(env, checked, ctx, folds, work, memo, a, b))
        }
        Term::Lam(a, body) => {
            let a_n = n(ctx, memo, a);
            Term::lam(a_n, under(env, checked, ctx, folds, work, memo, a, body))
        }
        Term::Sigma(a, b) => {
            let a_n = n(ctx, memo, a);
            Term::sigma(a_n, under(env, checked, ctx, folds, work, memo, a, b))
        }
        Term::Pair(a, b) => {
            let a_n = n(ctx, memo, a);
            Term::pair(a_n, n(ctx, memo, b))
        }
        Term::App(f, a) => {
            let f_n = n(ctx, memo, f);
            Term::app(f_n, n(ctx, memo, a))
        }
        Term::Proj1(p) => Term::proj1(n(ctx, memo, p)),
        Term::Proj2(p) => Term::proj2(n(ctx, memo, p)),
        Term::Elim {
            fam,
            level_args,
            params,
            motive,
            methods,
            indices,
            scrut,
        } => {
            let faults = &work.faults;
            let results = faults.arm_results_at(env, ctx.len(), *fam, motive, methods, scrut);
            let families = work.families.of_arms(env, ctx.len(), *fam, methods, scrut);
            let mut arm = |ctx: &mut Scope, (method, known): (&Term, (&Results, &Families))| {
                normalize_arm(env, checked, ctx, method, 0, known, folds, work, memo)
            };
            let mut methods: Vec<_> = methods
                .iter()
                .zip(results.iter().zip(&families))
                .map(|m| arm(ctx, m))
                .collect();
            if work.once && !memo.in_type {
                let head = StrictHead {
                    env,
                    checked,
                    work,
                    once: true,
                    choices: true,
                    in_front: work.binds_in_front,
                };
                let moved = work.moved_fault.get();
                let answer = constant_answer(env, *fam, motive);
                let answer = answer.as_ref();
                share_results(&head, ctx, *fam, &mut methods, &results, &families, answer);
                // What is only asked about goes into no program.
                if memo.asking {
                    work.moved_fault.set(moved);
                }
            }
            Term::Elim {
                fam: *fam,
                level_args: level_args.clone(),
                params: params.iter().map(|p| in_type(ctx, memo, p)).collect(),
                motive: Box::new(in_type(ctx, memo, motive)),
                methods,
                indices: indices.iter().map(|i| in_type(ctx, memo, i)).collect(),
                scrut: Box::new(n(ctx, memo, scrut)),
            }
        }
        Term::Eq(a, x, y) => Term::Eq(
            Box::new(n(ctx, memo, a)),
            Box::new(n(ctx, memo, x)),
            Box::new(n(ctx, memo, y)),
        ),
        Term::Cast(a, b, e, x) => Term::Cast(
            Box::new(n(ctx, memo, a)),
            Box::new(n(ctx, memo, b)),
            Box::new(n(ctx, memo, e)),
            Box::new(n(ctx, memo, x)),
        ),
        Term::J(..) => ken_kernel::normalize_folding(env, &ctx.run, &h, folds),
        Term::Quot(a, r, e) => Term::Quot(
            Box::new(n(ctx, memo, a)),
            Box::new(n(ctx, memo, r)),
            Box::new(n(ctx, memo, e)),
        ),
        Term::QuotClass(x) => Term::QuotClass(Box::new(n(ctx, memo, x))),
        Term::Trunc(a) => Term::Trunc(Box::new(n(ctx, memo, a))),
        Term::TruncProj(x) => Term::TruncProj(Box::new(n(ctx, memo, x))),
        Term::Refl(x) => Term::Refl(Box::new(n(ctx, memo, x))),
        Term::QuotElim {
            motive,
            method,
            respect,
            scrut,
        } => Term::QuotElim {
            motive: Box::new(n(ctx, memo, motive)),
            method: Box::new(n(ctx, memo, method)),
            respect: Box::new(n(ctx, memo, respect)),
            scrut: Box::new(n(ctx, memo, scrut)),
        },
        Term::Let { ty: _, val, body } => n(ctx, memo, &subst0(body, val)),
        Term::Ascript(x, _) => n(ctx, memo, x),
        Term::Absurd(motive, proof) => Term::Absurd(
            Box::new(n(ctx, memo, motive)),
            Box::new(n(ctx, memo, proof)),
        ),
        Term::Type(_)
        | Term::Omega(_)
        | Term::Var(_)
        | Term::Const { .. }
        | Term::IndFormer { .. }
        | Term::Constructor { .. }
        | Term::IntLit(_) => h,
    }
}

/// A type is erasable exactly when the kernel infers an Ω sort for that type.
/// In particular, the spelling of the type and of its inhabitant is irrelevant.
pub fn is_omega_classified(env: &GlobalEnv, ctx: &Context, ty: &Term) -> Result<bool, KernelError> {
    let sort = match infer(env, ctx, ty) {
        Ok(sort) => sort,
        Err(KernelError::Msg(reason)) if reason.contains("cannot infer an introduction form") => {
            // Eliminator method types are constructed by the kernel as Π
            // telescopes whose codomain can contain an unapplied motive λ.
            // Kernel checking reduces that codomain at use, whereas raw
            // inference of the unreduced telescope cannot synthesize λ.
            // Rung 1 contracts β-redexes only (no δ/ι/ζ), so the kernel
            // first infers the sort near the checked type's size. On a rung-1
            // error, rung 2 normalizes the already-checked type while keeping
            // recursive transparent constants folded where unfolding is
            // stuck. Folding only declines kernel reductions, so either rung
            // preserves the Ω/Type classification, which the kernel decides.
            match infer_node(env, ctx, &beta_reduce(ty)) {
                Ok(sort) => sort,
                Err(_) => {
                    let folds = recursive_transparent_ids(env);
                    infer_node(
                        env,
                        ctx,
                        &ken_kernel::normalize_folding(env, ctx, ty, &folds),
                    )?
                }
            }
        }
        Err(error) => return Err(error),
    };
    Ok(matches!(whnf(env, ctx, &sort), Term::Omega(_)))
}

/// Every transparent constant on a cycle of transparent-body references.
fn recursive_transparent_ids(env: &GlobalEnv) -> BTreeSet<GlobalId> {
    env.decls()
        .filter_map(|decl| match decl {
            Decl::Transparent { id, .. } if env.is_recursive_transparent(*id) => Some(*id),
            _ => None,
        })
        .collect()
}

/// Build the plan from a closed, already admitted body and its checked type.
/// Introduction forms are checked bidirectionally: the kernel does not infer
/// the type of a bare lambda, pair or refl. A bare lambda with no expected
/// type remains relevant; a shape that cannot be classified safely refuses
/// rather than guessing that the position is computationally relevant.
pub fn omega_erasure_plan(
    env: &GlobalEnv,
    body: &Term,
    checked_type: &Term,
) -> Result<OmegaErasurePlan, KernelError> {
    omega_erasure_plan_with_count(env, body, checked_type).map(|(plan, _)| plan)
}

/// The visited count includes descendants skipped by maximal erasure, so it
/// can be compared with the separately parsed canonical-body preorder.
pub(crate) fn omega_erasure_plan_with_count(
    env: &GlobalEnv,
    body: &Term,
    checked_type: &Term,
) -> Result<(OmegaErasurePlan, u32), KernelError> {
    omega_erasure_plan_with_memo(env, body, checked_type, &mut ClassifyMemo::new())
}

pub(crate) fn omega_erasure_plan_with_memo(
    env: &GlobalEnv,
    body: &Term,
    checked_type: &Term,
    memo: &mut ClassifyMemo,
) -> Result<(OmegaErasurePlan, u32), KernelError> {
    let mut plan = OmegaErasurePlan::default();
    let mut next = 0u32;
    let mut ctx = Context::new();
    visit(
        env,
        &mut ctx,
        body,
        Some(checked_type),
        &mut next,
        &mut plan,
        memo,
        None,
    )?;
    Ok((plan, next))
}

/// Erase a checked body for the interpreter. Unlike the durable plan, the
/// computational J's erased evidence slot carries its checked equation, so
/// its endpoints can decide J-beta after the proof itself has been erased.
pub fn erase_for_interpreter(
    env: &GlobalEnv,
    body: &Term,
    checked_type: &Term,
) -> Result<Term, KernelError> {
    let mut plan = OmegaErasurePlan::default();
    let mut interpreter = InterpreterPlan::default();
    let mut next = 0u32;
    visit(
        env,
        &mut Context::new(),
        body,
        Some(checked_type),
        &mut next,
        &mut plan,
        &mut ClassifyMemo::new(),
        Some(&mut interpreter),
    )?;
    let mut next = 0u32;
    rewrite(env, body, &plan, Some(&interpreter), &mut next)
}

/// A constructor's checked type `Π Δp. Π Δk. D Δp t̄` erased for the
/// interpreter, so that a field's type agrees with the field's erased value.
pub fn erase_constructor_type_for_interpreter(
    env: &GlobalEnv,
    constructor: &ConstructorDecl,
) -> Result<Term, KernelError> {
    let mut plan = OmegaErasurePlan::default();
    let mut interpreter = InterpreterPlan::default();
    // Its reader evaluates every part of it as a type.
    visit_quiet(
        env,
        &mut Context::new(),
        &constructor.type_,
        None,
        &mut 0,
        &mut plan,
        &mut ClassifyMemo::new(),
        Some(&mut interpreter),
    )?;
    rewrite(env, &constructor.type_, &plan, Some(&interpreter), &mut 0)
}

/// `constructor` of `family` with the types of its fields as the interpreter stores
/// their values: a pair whose second part is a proof is its first part alone, whether
/// the type is written out or stands behind a name such as a class. `None` if no field
/// has such a pair where a nested family can stand (`14 §3.2`).
///
/// Only the shape of these types is meant to be read. A type to the right of such a
/// pair can still project from it.
pub fn stored_constructor_for_interpreter(
    env: &GlobalEnv,
    family: &InductiveDecl,
    constructor: &ConstructorDecl,
) -> Option<ConstructorDecl> {
    let mut ctx = Context::from_types(family.params.iter().cloned());
    let mut stored = Vec::with_capacity(constructor.args.len());
    let mut differs = false;
    for field in &constructor.args {
        let as_stored = stored_type(env, &mut ctx, field);
        differs |= as_stored.is_some();
        stored.push(as_stored.unwrap_or_else(|| field.clone()));
        ctx.push(field.clone());
    }
    differs.then(|| ConstructorDecl {
        args: stored,
        ..constructor.clone()
    })
}

/// `ty` as [`stored_constructor_for_interpreter`] states it, or `None` for `ty` itself.
/// The steps into the type are those of the kernel's recursive shape. A second part that
/// cannot be classified stays; erasure refuses to build a pair of that type.
fn stored_type(env: &GlobalEnv, ctx: &mut Context, ty: &Term) -> Option<Term> {
    fn under<T>(ctx: &mut Context, domain: &Term, read: impl FnOnce(&mut Context) -> T) -> T {
        ctx.push(domain.clone());
        let read = read(ctx);
        ctx.pop();
        read
    }
    match whnf(env, ctx, ty) {
        Term::Pi(domain, codomain) => under(ctx, &domain, |ctx| stored_type(env, ctx, &codomain))
            .map(|codomain| Term::pi(*domain, codomain)),
        Term::Sigma(first, second) => {
            let stored_first = stored_type(env, ctx, &first);
            let (proof, stored_second) = under(ctx, &first, |ctx| {
                match is_omega_classified(env, ctx, &second) {
                    Ok(true) => (true, None),
                    _ => (false, stored_type(env, ctx, &second)),
                }
            });
            if proof {
                return Some(stored_first.unwrap_or(*first));
            }
            (stored_first.is_some() || stored_second.is_some()).then(|| {
                Term::sigma(
                    stored_first.unwrap_or(*first),
                    stored_second.unwrap_or(*second),
                )
            })
        }
        applied => {
            let (head, mut arguments) = peel_app(&applied);
            let Term::IndFormer { id, .. } = &head else {
                return None;
            };
            let polarities = &env.inductive(*id)?.parameter_polarities;
            let mut differs = false;
            for (argument, polarity) in arguments.iter_mut().zip(polarities) {
                if *polarity == ParameterPolarity::StrictlyPositive {
                    if let Some(stored) = stored_type(env, ctx, argument) {
                        *argument = stored;
                        differs = true;
                    }
                }
            }
            differs.then(|| arguments.into_iter().fold(head, Term::app))
        }
    }
}

/// The checked equation for J, preferring the elaborator's recorded Eq
/// ascription as in the kernel's endpoint derivation (15 §4). A carrier read
/// by inference at Type is refused: its WHNF may expose other endpoints.
fn erased_j_equation(
    env: &GlobalEnv,
    ctx: &mut Context,
    evidence: &Term,
    memo: &mut ClassifyMemo,
) -> Option<Term> {
    let (carrier, lhs, rhs) = match evidence {
        Term::Ascript(_, recorded) => match recorded.as_ref() {
            Term::Eq(a, x, y) => ((**a).clone(), (**x).clone(), (**y).clone()),
            _ => return None,
        },
        _ => match whnf(env, ctx, &infer_node(env, ctx, evidence).ok()?) {
            Term::Eq(a, x, y) if !matches!(whnf(env, ctx, &a), Term::Type(_)) => (*a, *x, *y),
            _ => return None,
        },
    };
    let lhs = erase_open(env, ctx, &lhs, &carrier, memo)?;
    let rhs = erase_open(env, ctx, &rhs, &carrier, memo)?;
    // Carrier slot is never evaluated by the interpreter's J arm.
    Some(Term::Eq(Box::new(carrier), Box::new(lhs), Box::new(rhs)))
}

fn erase_open(
    env: &GlobalEnv,
    ctx: &mut Context,
    term: &Term,
    expected: &Term,
    memo: &mut ClassifyMemo,
) -> Option<Term> {
    let mut plan = OmegaErasurePlan::default();
    let mut interpreter = InterpreterPlan::default();
    let mut next = 0u32;
    visit(
        env,
        ctx,
        term,
        Some(expected),
        &mut next,
        &mut plan,
        memo,
        Some(&mut interpreter),
    )
    .ok()?;
    let mut next = 0u32;
    rewrite(env, term, &plan, Some(&interpreter), &mut next).ok()
}

fn skipped_nodes(node: &Term, next: &mut u32) -> Result<(), KernelError> {
    *next = next
        .checked_add(1)
        .ok_or_else(|| KernelError::Msg("erasure plan node index overflow".into()))?;
    for child in node.children() {
        skipped_nodes(child, next)?;
    }
    Ok(())
}

/// Locate one node in the SAME checked preorder used by the Ω erasure plan.
/// Skipped siblings are counted with the plan's own traversal, including
/// descendants that the executable decoder later erases.
pub(crate) fn checked_body_preorder_id_at_path(
    body: &Term,
    path: &[usize],
) -> Result<Option<u32>, KernelError> {
    fn descend(node: &Term, path: &[usize], next: &mut u32) -> Result<Option<u32>, KernelError> {
        let here = *next;
        *next = next
            .checked_add(1)
            .ok_or_else(|| KernelError::Msg("erasure plan node index overflow".into()))?;
        let Some((&selected, tail)) = path.split_first() else {
            return Ok(Some(here));
        };
        let children = node.children();
        let Some(child) = children.get(selected) else {
            return Ok(None);
        };
        for preceding in children.iter().take(selected) {
            skipped_nodes(preceding, next)?;
        }
        descend(child, tail, next)
    }
    descend(body, path, &mut 0)
}

#[cfg(test)]
thread_local! {
    /// How many bodies were reduced with their variable bound, or to learn what they run first.
    pub(crate) static BODIES_REDUCED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    /// The nodes of the largest value that was finished and then written at its uses.
    static LARGEST_VALUE: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

#[cfg(test)]
thread_local! {
    static VISIT_INFER_NODES: std::cell::Cell<Option<usize>> = const { std::cell::Cell::new(None) };
}

fn node_count(term: &Term) -> usize {
    1 + term.children().into_iter().map(node_count).sum::<usize>()
}

#[cfg(test)]
fn record_visit_infer(term: &Term) {
    VISIT_INFER_NODES.with(|nodes| {
        if let Some(total) = nodes.get() {
            nodes.set(Some(total + node_count(term)));
        }
    });
}

fn visit(
    env: &GlobalEnv,
    ctx: &mut Context,
    node: &Term,
    expected: Option<&Term>,
    next: &mut u32,
    plan: &mut OmegaErasurePlan,
    memo: &mut ClassifyMemo,
    mut interpreter: Option<&mut InterpreterPlan>,
) -> Result<(), KernelError> {
    let here = *next;
    *next = next
        .checked_add(1)
        .ok_or_else(|| KernelError::Msg("erasure plan node index overflow".into()))?;
    // The checked expectation, when present, is the sort plane for
    // non-inferable introduction forms; otherwise use the kernel's inference.
    let inferred: Option<Cow<'_, Term>> = if let Some(ty) = expected {
        Some(Cow::Borrowed(ty))
    } else {
        #[cfg(test)]
        record_visit_infer(node);
        match infer_node(env, ctx, node) {
            Ok(ty) => Some(Cow::Owned(ty)),
            Err(_) if matches!(node, Term::Lam(..)) => None,
            Err(error) => {
                return Err(KernelError::Msg(format!(
                    "Ω erasure plan at preorder node {here} ({:?}): {error}",
                    std::mem::discriminant(node)
                )))
            }
        }
    };
    if inferred
        .as_deref()
        .map(|ty| {
            memo.classify(env, ctx, ty).map_err(|error| {
                KernelError::Msg(format!(
                    "Ω erasure sort at node {here} ({:?}): {error}",
                    std::mem::discriminant(ty)
                ))
            })
        })
        .transpose()?
        .unwrap_or(false)
    {
        // Never descend into proof bytes, including open holes and refl.
        plan.erased_subterms.insert(here);
        for child in node.children() {
            skipped_nodes(child, next)?;
        }
        return Ok(());
    }
    // The mark is read off the checked type. These four hold nothing that
    // could fault, and a λ is not evaluated: its body is marked instead.
    let unmarked = matches!(
        node,
        Term::Var(_) | Term::Type(_) | Term::Omega(_) | Term::IndFormer { .. } | Term::Lam(..)
    );
    if let (false, Some(interpreter), Some(ty)) =
        (unmarked, interpreter.as_deref_mut(), inferred.as_deref())
    {
        if interpreter.quiet == 0 {
            match memo.type_level(env, ctx, ty) {
                TypeLevel::Type => {
                    interpreter.types.insert(here);
                    *next = here;
                    return visit_quiet(
                        env,
                        ctx,
                        node,
                        Some(ty),
                        next,
                        plan,
                        memo,
                        Some(interpreter),
                    );
                }
                // A function made inside it can be called after the mark ends.
                TypeLevel::Family => {
                    interpreter.types.insert(here);
                }
                TypeLevel::Value => {}
            }
        }
    }
    match node {
        Term::Lam(dom, body) => {
            visit_quiet(
                env,
                ctx,
                dom,
                None,
                next,
                plan,
                memo,
                interpreter.as_deref_mut(),
            )?;
            if memo.classify(env, ctx, dom)? {
                plan.erased_binders.insert(here);
            }
            let expected_body = inferred.as_deref().and_then(|ty| match whnf(env, ctx, ty) {
                Term::Pi(_, cod) => Some(*cod),
                _ => None,
            });
            memo.under_binding(ctx, (**dom).clone(), |ctx, memo| {
                visit(
                    env,
                    ctx,
                    body,
                    expected_body.as_ref(),
                    next,
                    plan,
                    memo,
                    interpreter,
                )
            })
        }
        Term::Pi(dom, cod) | Term::Sigma(dom, cod) => {
            if let Some(interpreter) = interpreter.as_deref_mut() {
                if memo.classify(env, ctx, dom)? {
                    interpreter.proof_domains.insert(here);
                }
                if matches!(node, Term::Sigma(..))
                    && memo.under_binding(ctx, (**dom).clone(), |ctx, memo| {
                        memo.classify(env, ctx, cod)
                    })?
                {
                    interpreter.refinements.insert(here);
                }
            }
            visit(
                env,
                ctx,
                dom,
                None,
                next,
                plan,
                memo,
                interpreter.as_deref_mut(),
            )?;
            memo.under_binding(ctx, (**dom).clone(), |ctx, memo| {
                visit(env, ctx, cod, None, next, plan, memo, interpreter)
            })
        }
        Term::Let { ty, val, body } => {
            visit_quiet(
                env,
                ctx,
                ty,
                None,
                next,
                plan,
                memo,
                interpreter.as_deref_mut(),
            )?;
            if memo.classify(env, ctx, ty)? {
                plan.erased_binders.insert(here);
            }
            visit(
                env,
                ctx,
                val,
                Some(ty),
                next,
                plan,
                memo,
                interpreter.as_deref_mut(),
            )?;
            let expected_body = inferred.as_deref().map(|t| weaken(t, 1));
            memo.under_definition(env, ctx, ty, val, |ctx, memo| {
                visit(
                    env,
                    ctx,
                    body,
                    expected_body.as_ref(),
                    next,
                    plan,
                    memo,
                    interpreter,
                )
            })
        }
        Term::App(function, argument) => {
            let key = node as *const Term as usize;
            if !memo.application_types.contains_key(&key) {
                // One head inference and one Π instantiation per argument.
                // Cache each partial application's immediate function type
                // while descending the same checked AST spine in preorder.
                let mut nodes = Vec::new();
                let mut head = node;
                while let Term::App(f, a) = head {
                    nodes.push((head as *const Term as usize, a.as_ref()));
                    head = f;
                }
                #[cfg(test)]
                record_visit_infer(head);
                // A checked eliminator head has the kernel's result type
                // `M ī s` (`14 §3`; `infer_elim` step 6). Read it off the node
                // instead of re-inferring: re-inference re-checks every method,
                // including Ω-classified proof methods, which `visit` erases.
                // The Elim node itself is still visited below with its method
                // types passed down.
                let mut ty = match head {
                    Term::Elim {
                        motive,
                        indices,
                        scrut,
                        ..
                    } => {
                        let mut result = (**motive).clone();
                        for index in indices {
                            result = Term::app(result, index.clone());
                        }
                        Term::app(result, (**scrut).clone())
                    }
                    _ => infer_node(env, ctx, head).map_err(|error| {
                        KernelError::Msg(format!(
                            "Ω erasure application head at node {here}: {error}"
                        ))
                    })?,
                };
                for (app, argument) in nodes.into_iter().rev() {
                    let Term::Pi(domain, codomain) = whnf(env, ctx, &ty) else {
                        return Err(KernelError::Msg(
                            "checked application has no Pi domain for erasure".into(),
                        ));
                    };
                    let next_type = subst0(&codomain, argument);
                    memo.application_types.insert(app, (ty, *domain));
                    ty = next_type;
                }
            }
            let (function_type, domain) = memo
                .application_types
                .remove(&key)
                .expect("a checked application spine has an inferred Π at every node");
            visit(
                env,
                ctx,
                function,
                Some(&function_type),
                next,
                plan,
                memo,
                interpreter.as_deref_mut(),
            )?;
            visit(
                env,
                ctx,
                argument,
                Some(&domain),
                next,
                plan,
                memo,
                interpreter,
            )
        }
        Term::Pair(first, second) => {
            let Some(ty) = inferred else {
                return Err(KernelError::Msg(
                    "checked pair has no Sigma type for erasure".into(),
                ));
            };
            let Term::Sigma(domain, codomain) = whnf(env, ctx, &ty) else {
                return Err(KernelError::Msg(
                    "checked pair has no Sigma type for erasure".into(),
                ));
            };
            let collapsed = memo.under_binding(ctx, (*domain).clone(), |ctx, memo| {
                memo.classify(env, ctx, &codomain)
            })?;
            if collapsed {
                plan.collapsed_sigmas.insert(here);
            }
            visit(
                env,
                ctx,
                first,
                Some(&domain),
                next,
                plan,
                memo,
                interpreter.as_deref_mut(),
            )?;
            let second_type = subst0(&codomain, first);
            visit(
                env,
                ctx,
                second,
                Some(&second_type),
                next,
                plan,
                memo,
                interpreter,
            )
        }
        Term::Proj1(pair) => {
            #[cfg(test)]
            record_visit_infer(pair);
            let pair_type = infer_node(env, ctx, pair)?;
            let Term::Sigma(domain, codomain) = whnf(env, ctx, &pair_type) else {
                return Err(KernelError::Msg(
                    "checked projection has no Sigma type for erasure".into(),
                ));
            };
            let collapsed = memo.under_binding(ctx, (*domain).clone(), |ctx, memo| {
                memo.classify(env, ctx, &codomain)
            })?;
            if collapsed {
                plan.collapsed_sigmas.insert(here);
            }
            visit(
                env,
                ctx,
                pair,
                Some(&pair_type),
                next,
                plan,
                memo,
                interpreter,
            )
        }
        Term::Ascript(term, ty) => {
            visit(
                env,
                ctx,
                term,
                Some(ty),
                next,
                plan,
                memo,
                interpreter.as_deref_mut(),
            )?;
            visit_quiet(env, ctx, ty, None, next, plan, memo, interpreter)
        }
        Term::Elim {
            fam,
            level_args,
            params,
            motive,
            methods,
            indices,
            scrut,
        } => {
            // The kernel checks methods against these dependent Π types;
            // bare method lambdas cannot synthesize them by inference.
            let ind = env.inductive(*fam).ok_or_else(|| {
                KernelError::Msg(format!("erasure plan has unknown family {fam:?}"))
            })?;
            // The kernel's elimination rule (check.rs infer_elim steps 1, 4, 5)
            // fixes the type of every parameter, index and the scrutinee. The body
            // is already admitted, so pass those types down instead of re-inferring:
            // re-inference re-admits every eliminator nested in a scrutinee.
            let inst_params: Vec<Term> = ind
                .params
                .iter()
                .map(|p| subst_levels(p, &ind.level_params, level_args))
                .collect();
            for (j, param) in params.iter().enumerate() {
                let param_type = subst_tel(&inst_params[j], &params[..j]);
                visit_quiet(
                    env,
                    ctx,
                    param,
                    Some(&param_type),
                    next,
                    plan,
                    memo,
                    interpreter.as_deref_mut(),
                )?;
            }
            visit_quiet(
                env,
                ctx,
                motive,
                None,
                next,
                plan,
                memo,
                interpreter.as_deref_mut(),
            )
            .map_err(|error| KernelError::Msg(format!("Ω erasure eliminator motive: {error}")))?;
            for (k, method) in methods.iter().enumerate() {
                let method_ty = method_type_node(env, ctx, ind, k, motive, params, level_args)
                    .map_err(|error| {
                        KernelError::Msg(format!("Ω erasure method type {k}: {error}"))
                    })?;
                visit(
                    env,
                    ctx,
                    method,
                    Some(&method_ty),
                    next,
                    plan,
                    memo,
                    interpreter.as_deref_mut(),
                )
                .map_err(|error| {
                    KernelError::Msg(format!("Ω erasure eliminator method {k}: {error}"))
                })?;
            }
            let inst_indices: Vec<Term> = ind
                .indices
                .iter()
                .map(|i| subst_levels(i, &ind.level_params, level_args))
                .collect();
            for (j, index) in indices.iter().enumerate() {
                let index_type = subst_tel(
                    &subst_outer(&inst_indices[j], params.len(), params, j),
                    &indices[..j],
                );
                visit_quiet(
                    env,
                    ctx,
                    index,
                    Some(&index_type),
                    next,
                    plan,
                    memo,
                    interpreter.as_deref_mut(),
                )?;
            }
            let mut scrut_type = Term::IndFormer {
                id: *fam,
                level_args: level_args.clone(),
            };
            for param in params {
                scrut_type = Term::app(scrut_type, param.clone());
            }
            for index in indices {
                scrut_type = Term::app(scrut_type, index.clone());
            }
            visit(
                env,
                ctx,
                scrut,
                Some(&scrut_type),
                next,
                plan,
                memo,
                interpreter,
            )
        }
        Term::J(_, _, evidence) => {
            for child in node.children() {
                visit(
                    env,
                    ctx,
                    child,
                    None,
                    next,
                    plan,
                    memo,
                    interpreter.as_deref_mut(),
                )?;
            }
            if let Some(interpreter) = interpreter {
                if let Some(equation) = erased_j_equation(env, ctx, evidence, memo) {
                    interpreter.equations.insert(here, equation);
                }
            }
            Ok(())
        }
        _ => {
            for child in node.children() {
                visit(
                    env,
                    ctx,
                    child,
                    None,
                    next,
                    plan,
                    memo,
                    interpreter.as_deref_mut(),
                )?;
            }
            Ok(())
        }
    }
}

/// Rewrite the interpreter's already-checked core before value-only CBV eval.
/// Keeping erased binders (and supplying `tt` in their argument slots) means
/// this tree keeps its de Bruijn indexing without a second runtime remapper.
pub fn apply_omega_erasure(
    env: &GlobalEnv,
    term: &Term,
    plan: &OmegaErasurePlan,
) -> Result<Term, KernelError> {
    let mut next = 0u32;
    rewrite(env, term, plan, None, &mut next)
}

/// Rewrite one node. A type that the interpreter evaluates is ascribed to a
/// sort: only a mark, since nothing checks the erased term again.
fn rewrite(
    env: &GlobalEnv,
    node: &Term,
    plan: &OmegaErasurePlan,
    interpreter: Option<&InterpreterPlan>,
    next: &mut u32,
) -> Result<Term, KernelError> {
    let marked = interpreter.is_some_and(|plan| plan.types.contains(next));
    let term = rewrite_unmarked(env, node, plan, interpreter, next)?;
    Ok(if marked {
        Term::Ascript(Box::new(term), Box::new(Term::Type(Level::zero())))
    } else {
        term
    })
}

fn rewrite_unmarked(
    env: &GlobalEnv,
    node: &Term,
    plan: &OmegaErasurePlan,
    interpreter: Option<&InterpreterPlan>,
    next: &mut u32,
) -> Result<Term, KernelError> {
    let here = *next;
    *next = next
        .checked_add(1)
        .ok_or_else(|| KernelError::Msg("erasure plan node index overflow".into()))?;
    if plan.erased_subterms.contains(&here) {
        for child in node.children() {
            skipped_nodes(child, next)?;
        }
        return Ok(Term::const_(env.tt_id(), Vec::new()));
    }
    let mut child = |t: &Term| rewrite(env, t, plan, interpreter, next);
    match node {
        Term::Pair(a, b) if plan.collapsed_sigmas.contains(&here) => {
            let first = child(a)?;
            let _ = child(b)?;
            Ok(first)
        }
        Term::Proj1(p) if plan.collapsed_sigmas.contains(&here) => child(p),
        Term::Pi(a, b) | Term::Sigma(a, b) => {
            let (mut domain, codomain) = (child(a)?, child(b)?);
            if interpreter.is_some_and(|plan| plan.proof_domains.contains(&here)) {
                domain = Term::indformer(env.top_id(), Vec::new());
            }
            Ok(match node {
                Term::Pi(..) => Term::pi(domain, codomain),
                _ if interpreter.is_some_and(|plan| plan.refinements.contains(&here)) => domain,
                _ => Term::sigma(domain, codomain),
            })
        }
        Term::Lam(a, b) => Ok(Term::lam(child(a)?, child(b)?)),
        Term::App(f, a) => Ok(Term::app(child(f)?, child(a)?)),
        Term::Pair(a, b) => Ok(Term::pair(child(a)?, child(b)?)),
        Term::Proj1(p) => Ok(Term::proj1(child(p)?)),
        Term::Proj2(p) => Ok(Term::proj2(child(p)?)),
        Term::Ascript(t, ty) => Ok(Term::Ascript(Box::new(child(t)?), Box::new(child(ty)?))),
        Term::Let { ty, val, body } => Ok(Term::Let {
            ty: Box::new(child(ty)?),
            val: Box::new(child(val)?),
            body: Box::new(child(body)?),
        }),
        Term::Elim {
            fam,
            level_args,
            params,
            motive,
            methods,
            indices,
            scrut,
        } => Ok(Term::Elim {
            fam: *fam,
            level_args: level_args.clone(),
            params: params.iter().map(&mut child).collect::<Result<_, _>>()?,
            motive: Box::new(child(motive)?),
            methods: methods.iter().map(&mut child).collect::<Result<_, _>>()?,
            indices: indices.iter().map(&mut child).collect::<Result<_, _>>()?,
            scrut: Box::new(child(scrut)?),
        }),
        Term::Eq(a, x, y) => Ok(Term::Eq(
            Box::new(child(a)?),
            Box::new(child(x)?),
            Box::new(child(y)?),
        )),
        Term::Refl(t) => Ok(Term::Refl(Box::new(child(t)?))),
        Term::Cast(a, b, e, t) => Ok(Term::Cast(
            Box::new(child(a)?),
            Box::new(child(b)?),
            Box::new(child(e)?),
            Box::new(child(t)?),
        )),
        Term::J(m, d, e) => {
            let motive = child(m)?;
            let base = child(d)?;
            let erased = child(e)?;
            let evidence = interpreter
                .and_then(|plan| plan.equations.get(&here))
                .cloned()
                .unwrap_or(erased);
            Ok(Term::J(
                Box::new(motive),
                Box::new(base),
                Box::new(evidence),
            ))
        }
        Term::Quot(a, r, e) => Ok(Term::Quot(
            Box::new(child(a)?),
            Box::new(child(r)?),
            Box::new(child(e)?),
        )),
        Term::QuotClass(t) => Ok(Term::QuotClass(Box::new(child(t)?))),
        Term::QuotElim {
            motive,
            method,
            respect,
            scrut,
        } => Ok(Term::QuotElim {
            motive: Box::new(child(motive)?),
            method: Box::new(child(method)?),
            respect: Box::new(child(respect)?),
            scrut: Box::new(child(scrut)?),
        }),
        Term::Trunc(t) => Ok(Term::Trunc(Box::new(child(t)?))),
        Term::TruncProj(t) => Ok(Term::TruncProj(Box::new(child(t)?))),
        Term::Absurd(motive, proof) => Ok(Term::Absurd(
            Box::new(child(motive)?),
            Box::new(child(proof)?),
        )),
        Term::Type(_)
        | Term::Omega(_)
        | Term::Var(_)
        | Term::Const { .. }
        | Term::IndFormer { .. }
        | Term::Constructor { .. }
        | Term::IntLit(_) => Ok(node.clone()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ElabEnv;

    /// Stack for the classifier pin. MEASURED in a debug test build on a
    /// 16 KiB grid: with the folding fallback the classification needs more
    /// than 480 KiB and passes at 496 KiB, so 1 MiB leaves 528 KiB for
    /// build and toolchain variation. With the fallback reverted to full
    /// normalization the same thread overflows this stack, and 16 MiB; at
    /// 256 MiB it exhausts an 8 GiB address-space cap instead. The size is
    /// fixed so the outcome does not borrow the ambient `RUST_MIN_STACK`,
    /// which `Builder::stack_size` overrides. Elaboration of the fixture is
    /// outside the bound.
    const CLASSIFIER_STACK: usize = 1 << 20;

    /// The `eq` field type of R1's `DecEq (Fin n)` record literal and the
    /// `sound` field type of a variant record, under the context `n : Nat`.
    /// Projection erasure classifies a field type with the record's earlier
    /// fields substituted; for R1 that puts the bare `eq` λ at an
    /// application head, which β-reduction makes inferable. The variant
    /// record's first field is the pair `(eq, n)` at `(f : eq_type) × Nat`,
    /// and its `sound` field type reads `eq` as that field's `.1`, so the
    /// substituted type holds `(eq, n).1`, which β leaves in place. The
    /// kernel checks the pair at its field type and the variant record,
    /// with R1's own `sound` value, at its Σ type.
    fn record_field_types() -> (ElabEnv, Context, Term, Term) {
        let source =
            include_str!("../../ken-cli/tests/fixtures/rt_interp_deceq_record_recursive_eq.ken");
        let mut env = ElabEnv::new().expect("checked prelude");
        let roots =
            [std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages")];
        env.elaborate_isolated_file_strict_v1(&roots, source)
            .expect("checked R1");
        let Decl::Transparent { body, ty, .. } = env
            .env
            .lookup(env.globals["vertex_eq"])
            .expect("checked vertex_eq")
        else {
            panic!("vertex_eq must have a body");
        };
        let Term::Lam(index, record) = body else {
            panic!("vertex_eq takes the vertex count");
        };
        let Term::Pair(eq, fields) = record.as_ref() else {
            panic!("the record literal starts with its eq field");
        };
        let Term::Pair(sound_value, _) = fields.as_ref() else {
            panic!("the sound field follows eq");
        };
        let Term::Pi(_, dictionary) = ty else {
            panic!("vertex_eq has a Π type");
        };
        let mut ctx = Context::new();
        ctx.push(index.as_ref().clone());
        let Term::Sigma(eq_type, rest) = whnf(&env.env, &ctx, dictionary) else {
            panic!("DecEq (Fin n) is a Σ record");
        };
        let Term::Sigma(sound_type, _) = *rest else {
            panic!("the sound field follows eq");
        };
        let first_type = Term::sigma((*eq_type).clone(), index.as_ref().clone());
        let first = Term::pair(eq.as_ref().clone(), Term::Var(0));
        ken_kernel::check(&env.env, &ctx, &first, &first_type)
            .expect("the pair checks at its field type");
        let sound_of_first = subst0(
            &ken_kernel::subst::shift(&sound_type, 1, 1),
            &Term::proj1(Term::Var(0)),
        );
        let variant = Term::pair(first.clone(), sound_value.as_ref().clone());
        let variant_type = Term::sigma(first_type, sound_of_first.clone());
        ken_kernel::check(&env.env, &ctx, &variant, &variant_type)
            .expect("the variant record checks");
        let sound = subst0(&sound_of_first, &first);
        (env, ctx, *eq_type, sound)
    }

    /// Durable invariant (16 §8.2, 42 §2 and §3.2; Architect ruling
    /// evt_3f14pmyvps3mx, pin 5). MEASURED: the kernel checks the variant
    /// record whose `sound` field type this is; kernel inference refuses
    /// that type as an introduction form, and so does rung 1 after
    /// β-reduction, so classification takes the folding rung; on a stated
    /// stack that rung classifies the type as Ω and the `eq` field type as
    /// not Ω. CLAIMED: the folding rung's reduct stops at stuck recursive
    /// constants (`nat_same`, `fin_nat`) instead of unfolding them under
    /// their matches. With the rung reverted to `ken_kernel::normalize`, the
    /// classifier thread overflows this stack. THE GAP: this test builds the
    /// variant record in core; no surface program found on this base reaches
    /// the folding rung, because R1's own field type is inferable after β.
    /// On this base the surface refuses a projection of an earlier field
    /// inside a later field type in two forms: a named projection in a class
    /// field type (`.field`: E0038), and a positional `.1` written in type
    /// position (E0001). The same Σ written as the body of a `Type`-valued
    /// function, where `.1` is an expression, is accepted, but its later
    /// component is not classified through its substituted type. None of
    /// these surface forms reaches the folding rung. A recursive
    /// constant whose unfolding is canonical and holds a stuck self-call is
    /// not reached here either.
    #[test]
    fn classifier_fallback_keeps_recursive_eq_folded_in_record_field_type() {
        let (env, ctx, eq_type, sound) = record_field_types();
        let refusal = infer(&env.env, &ctx, &sound).expect_err("the pair is not inferred");
        assert!(
            matches!(&refusal, KernelError::Msg(reason) if reason.contains("cannot infer an introduction form")),
            "the sound field type must reach the classifier fallback, got {refusal:?}"
        );
        let rung1 = infer_node(&env.env, &ctx, &beta_reduce(&sound))
            .expect_err("β leaves the projected pair");
        assert!(
            matches!(&rung1, KernelError::Msg(reason) if reason.contains("cannot infer an introduction form")),
            "the witness must pass rung 1 to the folding rung, got {rung1:?}"
        );
        let (sound_omega, eq_omega) = std::thread::scope(|scope| {
            std::thread::Builder::new()
                .name("classifier-fallback-pin".into())
                .stack_size(CLASSIFIER_STACK)
                .spawn_scoped(scope, || {
                    (
                        is_omega_classified(&env.env, &ctx, &sound),
                        is_omega_classified(&env.env, &ctx, &eq_type),
                    )
                })
                .expect("spawn classifier thread")
                .join()
                .expect("classifier thread returned")
        });
        assert!(
            sound_omega.expect("sound field type classifies"),
            "sound is a proof field"
        );
        assert!(
            !eq_omega.expect("eq field type classifies"),
            "eq is computational"
        );
    }

    /// Durable invariant (16 §8.2, 42 §5). On the checked `go` body under
    /// its recursion barrier, DECISION's empty-fold result agrees with full
    /// normalization except that it retains the classified `one_refl` proof
    /// constant. This pins the measured old-walk result, not native cost.
    #[test]
    fn runtime_normalization_empty_folds_preserves_singleton_proof() {
        let source = include_str!(concat!(
            "../../ken-cli/tests/fixtures/",
            "rt_native_decision_normalization_singleton.ken"
        ));
        let mut env = ElabEnv::new().expect("checked prelude");
        let roots = [std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../catalog/packages")];
        env.elaborate_isolated_file_strict_v1(&roots, source)
            .expect("checked singleton parity fixture");
        let count = env.globals["count"];
        let ken_kernel::Decl::Transparent { body, .. } =
            env.env.lookup(env.globals["go"]).expect("checked go")
        else {
            panic!("go must have a body");
        };
        let barrier = env.env.with_recursion_barriers(&[count]).expect("count barrier");
        let Term::Lam(domain, branch) = ken_kernel::normalize(&barrier, &Context::new(), body)
        else {
            panic!("go takes fuel");
        };
        let Term::App(call, proof) = *branch else {
            panic!("go supplies the membership proof");
        };
        assert_eq!(*call, Term::app(Term::const_(count, vec![]), Term::var(0)));
        let Term::TruncProj(member) = *proof else {
            panic!("go supplies a truncated membership witness");
        };
        let Term::App(constructor, normalized_leaf) = *member else {
            panic!("expected the membership constructor applied to its proof");
        };
        assert_eq!(*normalized_leaf, Term::const_(env.env.tt_id(), Vec::new()));
        let proof_constant = Term::const_(env.globals["one_refl"], vec![]);
        let expected = Term::lam(
            *domain,
            Term::app(
                *call,
                Term::TruncProj(Box::new(Term::app(*constructor, proof_constant))),
            ),
        );
        assert_eq!(
            normalize_runtime_body(
                &barrier,
                &env.env,
                &mut Context::new(),
                body,
                &BTreeSet::new(),
                &KeptWork::default(),
                &mut ClassifyMemo::new(),
            ),
            expected,
        );
    }

    /// Durable invariant. MEASURED: the use count of one variable in checked
    /// eliminators over `Nat`. CLAIMED: match arms are alternatives, and a
    /// function that is not applied, or a method of an eliminator that uses its
    /// induction hypothesis, can run any number of times. Counting such a use
    /// as one would copy a call that repeats. GAP:
    /// `an_argument_used_inside_a_fold` covers the last case natively, for one
    /// program.
    #[test]
    fn path_uses_counts_what_one_run_can_evaluate() {
        let env = ElabEnv::new().expect("checked prelude");
        let nat = env.globals["Nat"];
        let nat_ty = || Term::indformer(nat, vec![]);
        // The counted variable is 0 outside; a `Suc` method binds two more.
        let split = |zero: Term, suc_body: Term, scrut: Term| Term::Elim {
            fam: nat,
            level_args: vec![],
            params: vec![],
            motive: Box::new(Term::lam(nat_ty(), nat_ty())),
            methods: vec![zero, Term::lam(nat_ty(), Term::lam(nat_ty(), suc_body))],
            indices: vec![],
            scrut: Box::new(scrut),
        };
        let uses = |t: &Term| path_uses(&env.env, t, 0, 0);
        let (counted, other) = (Term::var(0), Term::var(1));

        let alternatives = split(counted.clone(), Term::var(2), other.clone());
        assert_eq!(uses(&alternatives), 1);
        let scrutinee_and_arm = split(other.clone(), Term::var(2), counted.clone());
        assert_eq!(uses(&scrutinee_and_arm), 2);

        let field_and_use = Term::pair(Term::var(1), Term::var(2));
        assert_eq!(uses(&split(other.clone(), field_and_use, other.clone())), 1);
        let hypothesis_and_use = Term::pair(Term::var(0), Term::var(2));
        assert_eq!(uses(&split(other.clone(), hypothesis_and_use, other.clone())), 2);

        let function = Term::lam(nat_ty(), Term::var(1));
        assert_eq!(uses(&function), 2);
        assert_eq!(uses(&Term::app(function, other)), 1);
    }

    /// Durable invariant. MEASURED: whether one use of a variable can run more
    /// than once, in checked eliminators over `Nat`, with `Nat` as an ordinary
    /// family and in the place of the host tree. CLAIMED: a use in a function
    /// that is not applied, or in a method that recurs, can; one use in each arm,
    /// or in a function applied in place, cannot; neither can one in the function
    /// that receives a host operation's answer, or in a bind, since each runs once
    /// per operation. GAP: the host tree itself is read by the rows of
    /// `rt_native_function_built_once`.
    #[test]
    fn repeats_tells_a_use_that_can_run_again() {
        let env = ElabEnv::new().expect("checked prelude");
        let nat = env.globals["Nat"];
        let nat_ty = || Term::indformer(nat, vec![]);
        // The variable is 0 outside; a `Suc` method binds two more.
        let split = |zero: Term, suc_body: Term| Term::Elim {
            fam: nat,
            level_args: vec![],
            params: vec![],
            motive: Box::new(Term::lam(nat_ty(), nat_ty())),
            methods: vec![zero, Term::lam(nat_ty(), Term::lam(nat_ty(), suc_body))],
            indices: vec![],
            scrut: Box::new(Term::var(1)),
        };
        let pure = |t: &Term| repeats(&env.env, None, t, 0, 0);
        let host = |t: &Term| repeats(&env.env, Some(nat), t, 0, 0);

        let function = Term::lam(nat_ty(), Term::var(1));
        assert!(pure(&function));
        assert!(host(&function));
        assert!(!pure(&Term::app(function.clone(), Term::var(1))));
        assert!(!pure(&Term::lam(nat_ty(), Term::var(2))), "not a use");

        assert!(!pure(&split(Term::var(0), Term::var(2))));
        let recurring = split(Term::var(1), Term::pair(Term::var(0), Term::var(2)));
        assert!(pure(&recurring));
        assert!(!host(&recurring), "a bind runs once per operation");

        let suc = Term::constructor(env.globals["Suc"], vec![]);
        let performed = Term::app(suc, function);
        assert!(pure(&performed));
        assert!(!host(&performed), "an answer is received once");
    }

    /// Promise class: durable invariant (15 §4, 16 §8.2, 42 §3.2). `t` is
    /// recursive and takes a proof of `Holds (small k)`; the body transports
    /// `t n k p` along a variable equation. MEASURED: with `p` a proof of
    /// `Holds (small (Suc k))` the body is planned in the checked environment
    /// and refused where recursive functions are opaque, and normalization
    /// computes the transport. With `p` a proof of `Holds (small m)`, for
    /// another variable, both refuse the plan and the transport stays. CLAIMED:
    /// planning and normalization agree with the kernel on the premise; neither
    /// skips the check. THE GAP: the call is under a `J`, because the planner
    /// does not re-check the arguments of a plain checked call.
    #[test]
    fn a_premise_is_typed_where_its_body_was_admitted() {
        let mut elaborated = ElabEnv::new().expect("checked prelude");
        elaborated
            .elaborate_file(
                "fn Holds (b : Bool) : Prop = Equal Bool b True\n\
                 fn small (n : Nat) : Bool = match n { Zero ↦ True; Suc m ↦ small m }\n\
                 fn t (n : Nat) (k : Nat) (p : Holds (small k)) : Nat = \
                 match n { Zero ↦ Zero; Suc m ↦ t m k p }",
            )
            .expect("checked declarations");
        let env = &elaborated.env;
        let global = |name: &str| Term::const_(elaborated.globals[name], Vec::new());
        let nat = Term::indformer(elaborated.globals["Nat"], Vec::new());
        let suc = |n| {
            Term::app(
                Term::constructor(elaborated.globals["Suc"], Vec::new()),
                n,
            )
        };
        let holds_small = |n| Term::app(global("Holds"), Term::app(global("small"), n));
        let opaque = env
            .with_recursion_barriers(&[elaborated.globals["small"], elaborated.globals["t"]])
            .expect("recursive functions are opaque");
        let call = [Term::var(4), Term::var(3), Term::var(0)]
            .into_iter()
            .fold(global("t"), Term::app);
        // λ n k m (e : Eq Nat m k) (p : premise). J (λ _ _. Nat) (t n k p) e
        let equation = |m, k| {
            Term::Eq(
                Box::new(nat.clone()),
                Box::new(Term::var(m)),
                Box::new(Term::var(k)),
            )
        };
        // The kernel infers a `J` motive, so it carries its type.
        let motive = Term::Ascript(
            Box::new(Term::lam(
                nat.clone(),
                Term::lam(equation(3, 0), nat.clone()),
            )),
            Box::new(Term::pi(
                nat.clone(),
                Term::pi(equation(3, 0), Term::Type(Level::zero())),
            )),
        );
        let telescope = |premise: Term, end: Term, bind: fn(Term, Term) -> Term| {
            [premise, equation(0, 1), nat.clone(), nat.clone(), nat.clone()]
                .into_iter()
                .fold(end, |body, domain| bind(domain, body))
        };
        for (premise, admitted) in [
            (holds_small(suc(Term::var(2))), true),
            (holds_small(Term::var(1)), false),
        ] {
            let transport = Term::J(
                Box::new(motive.clone()),
                Box::new(call.clone()),
                Box::new(Term::var(1)),
            );
            let body = telescope(premise.clone(), transport.clone(), Term::lam);
            let ty = telescope(premise.clone(), nat.clone(), Term::pi);
            assert_eq!(
                ken_kernel::check(env, &Context::new(), &body, &ty).is_ok(),
                admitted,
                "the kernel's own verdict"
            );
            assert_eq!(omega_erasure_plan(env, &body, &ty).is_ok(), admitted);
            omega_erasure_plan(&opaque, &body, &ty)
                .expect_err("the premise needs `small` to unfold");
            let normalized = normalize_runtime_body(
                &opaque,
                env,
                &mut Context::new(),
                &body,
                &BTreeSet::new(),
                &KeptWork::default(),
                &mut ClassifyMemo::new(),
            );
            let mut inner = &normalized;
            while let Term::Lam(_, next) = inner {
                inner = next;
            }
            assert_eq!(*inner == call, admitted, "{inner:?}");
            assert_eq!(matches!(inner, Term::J(..)), !admitted, "{inner:?}");
        }
    }

    /// The dividends of the divisions in `t`, in the order strict evaluation
    /// reaches them, once for each choice of arms. Every division here is by a
    /// variable, so any can fault.
    fn dividends_in_order(t: &Term, division: GlobalId) -> Vec<Vec<Term>> {
        let each = |t: &Term| dividends_in_order(t, division);
        let then = |first: Vec<Vec<Term>>, next: Vec<Vec<Term>>| -> Vec<Vec<Term>> {
            let after = |a: &Vec<Term>| next.iter().map(|b| [&a[..], &b[..]].concat()).collect();
            first
                .iter()
                .flat_map(|a| -> Vec<Vec<Term>> { after(a) })
                .collect()
        };
        match t {
            Term::Let { val, body, .. } => then(each(val), each(body)),
            Term::Elim { methods, scrut, .. } => {
                then(each(scrut), methods.iter().flat_map(each).collect())
            }
            Term::Lam(_, x) | Term::Ascript(x, _) => each(x),
            Term::App(..) => {
                let (head, args) = peel_app(t);
                let operands = args
                    .iter()
                    .fold(each(&head), |found, a| then(found, each(a)));
                match head {
                    Term::Const { id, .. } if id == division => {
                        then(operands, vec![vec![args[0].clone()]])
                    }
                    _ => operands,
                }
            }
            _ => vec![Vec::new()],
        }
    }

    /// Durable invariant (`42 §2`: the first fault in left-to-right order is the
    /// one that propagates; Architect evt_24bn7qxqh7aeb). A `match` whose answer
    /// is a function is applied to an argument that divides. MEASURED: the order
    /// of the divisions in the normalized body, for each arm. CLAIMED: an arm
    /// that divides still does so before the argument: `settle_choice` does not
    /// bind the argument before such a match, and `apply_in_arms` gives it to
    /// the arm after the arm's own work. The second program is the control: with
    /// no division in the arm, the argument's division is bound before the
    /// match. THE GAP: this reads the normalized term. Native code reports every
    /// division by zero alike, so no native row can show the order.
    #[test]
    fn an_arm_that_divides_keeps_its_place_before_the_argument() {
        for (arm, expected, bound_first) in [
            (
                "let q : Int = div_int (6 : Int) d in λx. λy. add_int q x",
                [vec![7], vec![6, 7]],
                false,
            ),
            ("λx. λy. add_int d x", [vec![7], vec![7]], true),
        ] {
            let mut elaborated = ElabEnv::new().expect("checked prelude");
            elaborated
                .elaborate_file(&format!(
                    "fn choose (d : Int) (flag : Int) : Int → Int → Int = \
                     match eq_int flag (0 : Int) {{ True ↦ λx. λy. x; False ↦ {arm} }}\n\
                     fn probe (d : Int) (flag : Int) (e : Int) : Int = \
                     let g : Int → Int = choose d flag (div_int (7 : Int) e) in g (1 : Int)"
                ))
                .expect("checked declarations");
            let env = &elaborated.env;
            let probe = elaborated.globals["probe"];
            let (_, body) = env.transparent_body(probe).expect("probe has a body");
            let folds = BTreeSet::new();
            let mut work = KeptWork::of(
                env,
                env,
                probe,
                &[(probe, &body)],
                &folds,
                elaborated.prelude_env.itree_id,
                KeptFunctions::default(),
                ChoiceFamilies::of(&elaborated.prelude_env),
            );
            work.enter_definition(probe);
            let normalized = normalize_runtime_body(
                env,
                env,
                &mut Context::new(),
                &body,
                &folds,
                &work,
                &mut ClassifyMemo::new(),
            );
            let found = dividends_in_order(&normalized, elaborated.globals["div_int"]);
            let literals =
                |arm: Vec<i64>| arm.into_iter().map(|n| Term::IntLit(n.into())).collect();
            let expected: Vec<Vec<Term>> = expected.into_iter().map(literals).collect();
            assert_eq!(found, expected, "{normalized:?}");
            let mut inner = &normalized;
            while let Term::Lam(_, next) = inner {
                inner = next;
            }
            let binds_the_argument = matches!(inner, Term::Let { val, .. }
                if peel_app(val).1.first() == Some(&Term::IntLit(7.into())));
            assert_eq!(binds_the_argument, bound_first, "{inner:?}");
        }
    }

    /// The normal form of the body of `name`, in which a function that calls itself stays a
    /// call.
    fn normal_form(elaborated: &ElabEnv, name: &str) -> Term {
        let env = &elaborated.env;
        let id = elaborated.globals[name];
        let (_, body) = env.transparent_body(id).expect("it has a body");
        let recursive: Vec<_> = recursive_transparent_ids(env).into_iter().collect();
        let view = env.with_recursion_barriers(&recursive).expect("a view");
        let folds = BTreeSet::new();
        let mut work = KeptWork::of(
            &view,
            env,
            id,
            &[(id, &body)],
            &folds,
            elaborated.prelude_env.itree_id,
            KeptFunctions::default(),
            ChoiceFamilies::of(&elaborated.prelude_env),
        );
        work.enter_definition(id);
        let (ctx, memo) = (&mut Context::new(), &mut ClassifyMemo::new());
        normalize_runtime_body(&view, env, ctx, &body, &folds, &work, memo)
    }

    /// `t` with the name `to` in place of `from`, where it runs.
    fn renamed(t: &Term, from: GlobalId, to: GlobalId) -> Term {
        let all = |ts: &[Term]| ts.iter().map(|t| renamed(t, from, to)).collect::<Vec<_>>();
        match t {
            Term::Const { id, level_args } if *id == from => Term::const_(to, level_args.clone()),
            Term::App(f, a) => Term::app(renamed(f, from, to), renamed(a, from, to)),
            Term::Lam(ty, body) => Term::lam((**ty).clone(), renamed(body, from, to)),
            Term::Let { ty, val, body } => Term::Let {
                ty: ty.clone(),
                val: Box::new(renamed(val, from, to)),
                body: Box::new(renamed(body, from, to)),
            },
            Term::Elim {
                fam,
                level_args,
                params,
                motive,
                methods,
                indices,
                scrut,
            } => Term::Elim {
                fam: *fam,
                level_args: level_args.clone(),
                params: params.clone(),
                motive: motive.clone(),
                methods: all(methods),
                indices: indices.clone(),
                scrut: Box::new(renamed(scrut, from, to)),
            },
            _ => t.clone(),
        }
    }

    /// Whether an arm in `t` has a match before it has bound all its fields.
    fn has_short_arm(env: &GlobalEnv, t: &Term) -> bool {
        let short = match t {
            Term::Elim { fam, methods, .. } => {
                let binders = known_method_binders(env, *fam, methods).expect("a known family");
                methods.iter().zip(binders).any(|(method, binders)| {
                    let mut body = method;
                    for _ in 0..leading_lambdas(method).min(binders) {
                        let Term::Lam(_, inner) = body else {
                            unreachable!("they were counted")
                        };
                        body = inner;
                    }
                    leading_lambdas(method) < binders && matches!(body, Term::Elim { .. })
                })
            }
            _ => false,
        };
        short || t.children().into_iter().any(|t| has_short_arm(env, t))
    }

    /// Durable invariant (Architect evt_1krrdnh1kg139), but for the last two programs, which
    /// are transition sentinels. MEASURED: whether an arm of the normal form has a match before
    /// it has bound all its fields, and whether that form is the one of the same matches
    /// written one inside the other. CLAIMED: each arm binds all its fields first, at every
    /// depth, and an arm that cannot keeps its form as a whole. THE GAP: what such programs do
    /// is in `rt_native_arm_binds_all_its_fields`.
    ///
    /// The sentinels: a later field whose type names the split one, retired by a form for it;
    /// and a pattern with one split whose one later field erasure gives to the arms itself,
    /// retired with that step of erasure.
    #[test]
    fn an_arm_binds_all_its_fields_before_a_match() {
        const DATA: &str = "
data I = P Bool Int | Q
data E = A Int | B I Int
data S = MkS E Int Int
data D : Type where { MkD : (b : Bool) → Equal Bool b b → Int → D }
data One = MkOne Bool Int
data U = Ua Bool
data V = Va Bool U Bool | Vb U U
data W = MkW V Int
data L = End | More E I L
data T = Lf Bool Int | Nd T Int T
fn f (a : Int) (b : Int) (c : Int) : Int = add_int a (add_int b c)
";
        for (name, nested, apart) in [
            (
                "one split",
                "(s : S) : Int = match s { MkS (A x) y z ↦ f x y z; MkS (B i x) y z ↦ f z x y }",
                Some("(s : S) : Int = match s { MkS e y z ↦ match e { A x ↦ f x y z; B i x ↦ f z x y } }"),
            ),
            (
                "three deep",
                "(s : S) : Int = match s { MkS (A x) y z ↦ f x y z; MkS (B Q x) y z ↦ f z x y;
  MkS (B (P True k) x) y z ↦ f k x z; MkS (B (P False k) x) y z ↦ f y x k }",
                Some("(s : S) : Int = match s { MkS e y z ↦ match e { A x ↦ f x y z; B i x ↦ match i {
  Q ↦ f z x y; P b k ↦ match b { True ↦ f k x z; False ↦ f y x k } } } }"),
            ),
            (
                "an inner arm with one later field",
                "(w : W) : Int = match w { MkW (Va True (Ua _) _) k ↦ f k 1 2; MkW (Va False (Ua _) _) k ↦ f 2 k 1;
  MkW (Vb (Ua True) (Ua _)) k ↦ f k 3 4; MkW (Vb (Ua False) (Ua _)) k ↦ f k k 5 }",
                Some("(w : W) : Int = match w { MkW v k ↦ match v {
  Va b u _ ↦ match b { True ↦ match u { Ua _ ↦ f k 1 2 }; False ↦ match u { Ua _ ↦ f 2 k 1 } };
  Vb u v ↦ match u { Ua b ↦ match b { True ↦ match v { Ua _ ↦ f k 3 4 }; False ↦ match v { Ua _ ↦ f k k 5 } } } } }"),
            ),
            (
                "two splits beside a recursive result",
                "(l : L) : Int = match l { End ↦ 0; More (A x) (P b y) r ↦ f x y (nested r); More (A x) Q r ↦ f x 1 (nested r);
  More (B i x) (P b y) r ↦ f y x (nested r); More (B i x) Q _ ↦ x }",
                Some("(l : L) : Int = match l { End ↦ 0; More e j r ↦ match e {
  A x ↦ match j { P b y ↦ f x y (apart r); Q ↦ f x 1 (apart r) };
  B i x ↦ match j { P b y ↦ f y x (apart r); Q ↦ x } } }"),
            ),
            (
                "the split field is the recursive one",
                "(t : T) : Int = match t { Lf _ i ↦ i; Nd (Lf True a) i r ↦ f a i (nested r); Nd (Lf False a) i r ↦ f i a (nested r);
  Nd (Nd x _ _) i r ↦ f i (nested x) (nested r) }",
                Some("(t : T) : Int = match t { Lf _ i ↦ i; Nd l i r ↦ match l {
  Lf b a ↦ match b { True ↦ f a i (apart r); False ↦ f i a (apart r) }; Nd x _ _ ↦ f i (apart x) (apart r) } }"),
            ),
            (
                "a type that depends",
                "(d : D) : Int = match d { MkD True _ y ↦ y; MkD False _ y ↦ f y y 1 }",
                None,
            ),
            (
                "erasure gives the field",
                "(o : One) : Int = match o { MkOne True y ↦ y; MkOne False y ↦ f y y 1 }",
                None,
            ),
        ] {
            let mut elaborated = ElabEnv::new().expect("checked prelude");
            let twin = apart.unwrap_or(nested);
            elaborated
                .elaborate_file(&format!("{DATA}fn nested {nested}\nfn apart {twin}\n"))
                .unwrap_or_else(|error| panic!("{name}: {error:?}"));
            let [nested, twin] = ["nested", "apart"].map(|name| normal_form(&elaborated, name));
            assert_eq!(has_short_arm(&elaborated.env, &nested), apart.is_none(), "{name}");
            // A function that calls itself names itself.
            let [own, other] = ["nested", "apart"].map(|name| elaborated.globals[name]);
            assert_eq!(renamed(&nested, own, other), twin, "{name}");
        }
    }

    /// Durable invariant (`42 §2`; Architect evt_1bpn4ygysg727). A function of three numbers
    /// that is used more than once is bound, and becomes a definition. It gets two of its
    /// arguments, which both divide. MEASURED: the order of the divisions in the normalized
    /// body, and that the function is still bound there. CLAIMED: the arguments are bound in
    /// front of what is left of the function, the first one first. THE GAP: as in the row
    /// above, this reads the normalized term, since native code reports every division by
    /// zero alike.
    #[test]
    fn the_given_arguments_of_a_bound_function_keep_their_order() {
        let mut elaborated = ElabEnv::new().expect("checked prelude");
        let part = |a: &str, b: &str| format!("(add_int (mul_int {a} {b}) (add_int {a} {b}))");
        let large = [
            part("y", "w"),
            part("w", "z"),
            part("z", "y"),
            part("y", "y"),
        ];
        let large = large.iter().fold("n".to_string(), |sum, part| {
            format!("(add_int {sum} (add_int {part} {part}))")
        });
        elaborated
            .elaborate_file(&format!(
                "fn probe (d : Int) (e : Int) (n : Int) : Int =
                 let g : Int → Int → Int → Int = λy. λw. λz. {large} in
                 let h : Int → Int = g (div_int (6 : Int) d) (div_int (7 : Int) e) in
                 add_int (g n n n) (add_int (h (1 : Int)) (h (2 : Int)))"
            ))
            .expect("checked declarations");
        let env = &elaborated.env;
        let probe = elaborated.globals["probe"];
        let (_, body) = env.transparent_body(probe).expect("probe has a body");
        let folds = BTreeSet::new();
        let families = ChoiceFamilies::of(&elaborated.prelude_env);
        let tree = elaborated.prelude_env.itree_id;
        let numbers = &elaborated.numeric_env;
        let (kept, normal_env) = kept_functions(
            env,
            Vec::new(),
            &BTreeSet::from([probe]),
            (probe, None),
            &[numbers.int_id],
            &[numbers.float_id],
            &folds,
            tree,
            families,
            true,
        )
        .expect("the functions that are compiled once");
        let bodies = [(probe, &body)];
        let families = ChoiceFamilies::of(&elaborated.prelude_env);
        let mut work = KeptWork::of(env, &normal_env, probe, &bodies, &folds, tree, kept, families);
        work.enter_definition(probe);
        let normalized = normalize_runtime_body(
            &normal_env,
            env,
            &mut Context::new(),
            &body,
            &folds,
            &work,
            &mut ClassifyMemo::new(),
        );
        assert!(defined_functions::binds_functions(&normalized), "{normalized:?}");
        let found = dividends_in_order(&normalized, elaborated.globals["div_int"]);
        let expected = [6, 7].map(|n| Term::IntLit(n.into())).to_vec();
        assert_eq!(found, [expected], "{normalized:?}");
    }

    /// The types of the bindings in `t`.
    fn binding_types(t: &Term) -> Vec<Term> {
        let own = match t {
            Term::Let { ty, .. } => Some((**ty).clone()),
            _ => None,
        };
        let below = t.children().into_iter().flat_map(binding_types);
        own.into_iter().chain(below).collect()
    }

    /// Durable invariant (Architect evt_1pjyqxtvj4xkg). MEASURED: the step on a projection
    /// of a projection and beside a function that is applied; the types of the bindings in
    /// two normalized definitions, and the erasure plan of each. CLAIMED: the type of a
    /// binding that stays holds no projection of a written-out pair, for which the kernel
    /// infers no type, and a definition in it stays folded, because the body of one can
    /// hold a term without a type. THE GAP: two definitions; the native rows are in
    /// `rt_native_fold_over_a_runtime_tree`.
    #[test]
    fn the_type_of_a_binding_takes_the_part_of_a_written_out_pair_and_unfolds_nothing() {
        let [first, second, third] = [1, 2, 3].map(Term::var);
        let pair = Term::pair(Term::pair(first, second.clone()), third);
        let applied = Term::app(Term::lam(Term::Var(4), Term::var(0)), Term::var(5));
        let ty = |part: Term| Term::app(applied.clone(), part);
        let given = ty(Term::proj2(Term::proj1(pair)));
        assert_eq!(take_pair_projections(&given), ty(second));

        let mut elaborated = ElabEnv::new().expect("checked prelude");
        elaborated
            .elaborate_file(
                "data T = Leaf Int | Node (List ((x : T) × T))
                 fn both (t : T) : Int = match t { Leaf k ↦ k; Node c ↦ match c { Nil ↦ 0;
                   Cons p more ↦ add_int (recursive result for p).1 (recursive result for p).2 } }
                 fn leaf_of (n : Nat) : T = match n { Zero ↦ Leaf 1; Suc _ ↦ Leaf 2 }
                 fn of_a_pair (n : Nat) : Int =
                   both (Node (Cons ((x : T) × T) (leaf_of n, Leaf 5) (Nil ((x : T) × T))))
                 fn letters (n : Nat) : List Char =
                   match n { Zero ↦ Nil Char; Suc m ↦ Cons Char 'a' (letters m) }
                 fn count (xs : List Char) (all : Int) : Int =
                   match xs { Nil ↦ all; Cons _ rest ↦ count rest (add_int all 1) }
                 fn of_a_definition (n : Nat) : Int =
                   let word : List Char = letters n in add_int (count word 0) (count word 1)",
            )
            .expect("checked declarations");
        let env = &elaborated.env;
        // As in the driver, a function that calls itself stays a call.
        let calls = ["letters", "count"].map(|name| elaborated.globals[name]);
        let barrier = env.with_recursion_barriers(&calls).expect("barriers");
        let folds = BTreeSet::new();
        let types = ["of_a_pair", "of_a_definition"].map(|name| {
            let id = elaborated.globals[name];
            let (_, body) = env.transparent_body(id).expect("it has a body");
            let mut work = KeptWork::of(
                env,
                &barrier,
                id,
                &[(id, &body)],
                &folds,
                elaborated.prelude_env.itree_id,
                KeptFunctions::default(),
                ChoiceFamilies::of(&elaborated.prelude_env),
            );
            work.enter_definition(id);
            let normalized = normalize_runtime_body(
                &barrier,
                env,
                &mut Context::new(),
                &body,
                &folds,
                &work,
                &mut ClassifyMemo::new(),
            );
            let Some(Decl::Transparent { ty, .. }) = env.lookup(id) else {
                panic!("{name} is a definition");
            };
            let planned = omega_erasure_plan(env, &normalized, ty);
            assert!(planned.is_ok(), "{name}: {planned:?}, {normalized:?}");
            binding_types(&normalized)
        });
        let is_projected = |ty: &Term| take_pair_projections(ty) != *ty;
        assert!(
            !types[0].is_empty(),
            "the result of the child that is not known is bound"
        );
        assert!(!types[0].iter().any(is_projected), "{:?}", types[0]);
        let char_type = elaborated.globals["Char"];
        let is_folded = |ty: &Term| {
            ty.children()
                .iter()
                .any(|part| matches!(part, Term::Const { id, .. } if *id == char_type))
        };
        assert!(types[1].iter().any(is_folded), "{:?}", types[1]);
    }

    /// The `let`s of `t` outside types, motives and proofs.
    pub(super) fn runtime_lets(t: &Term) -> usize {
        match t {
            Term::Lam(_, x) | Term::Ascript(x, _) => runtime_lets(x),
            Term::App(a, b) => runtime_lets(a) + runtime_lets(b),
            Term::Let { val, body, .. } => 1 + runtime_lets(val) + runtime_lets(body),
            Term::Elim { methods, scrut, .. } => {
                runtime_lets(scrut) + methods.iter().map(runtime_lets).sum::<usize>()
            }
            _ => 0,
        }
    }

    /// Durable invariant (`42 §2`; Architect evt_2q5m9phdh7ey). A fold over a
    /// nested type answers a function, and each program binds its recursive
    /// result, or a call of it, without reading it. MEASURED: how many bindings
    /// the normalized body has. CLAIMED: a recursive result counts as work that
    /// can fault once it has the arguments that its fold needs, and not before:
    /// a binding that only names the function goes away. THE GAP: native code
    /// refuses every one of these folds, so no native row can show it; and a
    /// call of any unknown function counts as such work, so the rows that call
    /// the result do not depend on its mark.
    #[test]
    fn a_recursive_result_faults_only_with_the_arguments_its_fold_needs() {
        for (leaf, node, expected) in [
            ("λx. div_int x n", "let g : Int → Int = fold p in λx. 7", 0),
            ("λx. div_int x n", "let q : Int = fold p 14 in λx. 7", 1),
            ("λx. div_int x n", "λx. let q : Int = fold p x in 7", 1),
            ("let q : Int = div_int 14 n in λx. q", "let g : Int → Int = fold p in λx. 7", 2),
            ("λx. add_int x n", "let g : Int → Int = fold p in λx. 7", 0),
        ] {
            let normalized = normalized_fold(&format!(
                "fn fold (t : Rose) : Int → Int = match t {{ Tip n ↦ {leaf}; \
                 Join k b ↦ match b {{ MkBox p ↦ {node} }}; Fork _ ↦ λx. x }}"
            ));
            assert_eq!(runtime_lets(&normalized), expected, "{leaf}; {node}: {normalized:?}");
        }
    }

    /// The normalized body of the function `fold` that `source` declares over `Rose`.
    fn normalized_fold(source: &str) -> Term {
        let types = "data Box a = MkBox a\n\
                     data Rose = Tip Int | Join Int (Box Rose) | Fork (Box ((_ : Rose) × Rose))";
        normalized_fold_of(types, source)
    }

    /// The same over the last of these `types`.
    pub(super) fn normalized_fold_of(types: &str, source: &str) -> Term {
        let mut elaborated = ElabEnv::new().expect("checked prelude");
        elaborated
            .elaborate_file(&format!(
                "{types}\n\
                 {source}\n\
                 fn other (n : Int) : Int = div_int 1 n"
            ))
            .expect("checked declarations");
        let env = &elaborated.env;
        let fold = elaborated.globals["fold"];
        let (_, body) = env.transparent_body(fold).expect("fold has a body");
        let folds = BTreeSet::new();
        let (_, other) = env
            .transparent_body(elaborated.globals["other"])
            .expect("other has a body");
        let mut work = KeptWork::of(
            env,
            env,
            fold,
            &[(fold, &body), (elaborated.globals["other"], &other)],
            &folds,
            elaborated.prelude_env.itree_id,
            KeptFunctions::default(),
            ChoiceFamilies::of(&elaborated.prelude_env),
        );
        work.enter_definition(fold);
        let normalized = normalize_runtime_body(
            env,
            env,
            &mut Context::new(),
            &body,
            &folds,
            &work,
            &mut ClassifyMemo::new(),
        );
        assert!(work.faults.results.borrow().is_empty(), "marks outlive their arm");
        assert!(work.families.take().is_empty(), "families outlive their arm");
        assert_eq!(work.may_add.get(), None, "a limit outlives its arm");
        normalized
    }

    /// Durable invariant (`42 §3.3`; Architect evt_5mpvtbc1ft7qp). MEASURED: how many
    /// bindings the normalized body of a fold has that reads its recursive result not at
    /// all, once, once in each of two arms, twice, twice in one arm, and through two
    /// `let`s; of one whose leaf can fault; and of one over a pair of two children, whose
    /// results stand in one variable. CLAIMED: a result that one run can read more than
    /// once is bound once, and nothing else is. THE GAP: that native code then runs it
    /// once is in `rt_native_recursive_result_shared`.
    #[test]
    fn a_recursive_result_is_bound_once_if_one_run_can_read_it_twice() {
        for (leaf, node, expected) in [
            ("n", "k", 0),
            ("n", "fold p", 0),
            ("n", "match leq_int k 0 { True ↦ fold p; False ↦ add_int (fold p) 1 }", 0),
            ("n", "add_int (fold p) (fold p)", 1),
            ("n", "match leq_int k 0 { True ↦ k; False ↦ add_int (fold p) (fold p) }", 1),
            ("n", "let u : Int = fold p in let v : Int = fold p in add_int u v", 1),
            ("div_int 7 n", "let u : Int = fold p in add_int u u", 1),
        ] {
            let normalized = normalized_fold(&format!(
                "fn fold (t : Rose) : Int = match t {{ Tip n ↦ {leaf}; \
                 Join k b ↦ match b {{ MkBox p ↦ {node} }}; Fork _ ↦ 0 }}"
            ));
            assert_eq!(runtime_lets(&normalized), expected, "{leaf}; {node}: {normalized:?}");
        }
        let two = "fn fold (t : Rose) : Int = match t { Tip n ↦ n; Join k _ ↦ k; \
                   Fork b ↦ match b { MkBox p ↦ \
                   add_int (recursive result for p).1 (recursive result for p).2 } }";
        let normalized = normalized_fold(two);
        assert_eq!(runtime_lets(&normalized), 0, "{normalized:?}");
    }

    /// How many matches stand around each binding that runs, from left to right.
    fn matches_around_lets(t: &Term) -> Vec<usize> {
        fn walk(t: &Term, around: usize, found: &mut Vec<usize>) {
            match t {
                Term::Lam(_, x)
                | Term::Ascript(x, _)
                | Term::Cast(_, _, _, x)
                | Term::Proj1(x)
                | Term::Proj2(x) => walk(x, around, found),
                Term::App(a, b) | Term::Pair(a, b) => {
                    walk(a, around, found);
                    walk(b, around, found);
                }
                Term::Let { val, body, .. } => {
                    found.push(around);
                    walk(val, around, found);
                    walk(body, around, found);
                }
                Term::Elim { methods, scrut, .. } => {
                    walk(scrut, around, found);
                    methods
                        .iter()
                        .for_each(|method| walk(method, around + 1, found));
                }
                _ => {}
            }
        }
        let mut found = Vec::new();
        walk(t, 0, &mut found);
        found
    }

    /// Durable invariant (`42 §3.3`; Architect evt_3gq440yggpy6n). MEASURED: how many
    /// matches stand around each binding of the normalized body, for folds whose leaf
    /// cannot fault and can. CLAIMED: a result that can fault is bound where every run
    /// reads it, also under an addition, and never before a decision that can avoid it. A
    /// result read once in each arm is bound in front of them. THE GAP: where each of two
    /// arguments may read it there is no such place, and each read computes the result.
    #[test]
    fn a_result_that_can_fault_is_bound_where_every_run_reads_it() {
        let one_arm = "match leq_int k 0 { True ↦ k; False ↦ add_int (fold p) (fold p) }";
        let both_arms = "match leq_int k 0 { True ↦ fold p; False ↦ add_int (fold p) (fold p) }";
        let after_a_let = format!("let u : Int = div_int 5 k in {one_arm}");
        let added = format!("add_int 1 ({one_arm})");
        let in_each_arm = "match leq_int k 0 { True ↦ fold p; False ↦ add_int (fold p) 1 }";
        let in_two = format!("add_int ({one_arm}) (match leq_int k 1 {{ True ↦ fold p; False ↦ 1 }})");
        for (leaf, node, expected) in [
            ("n", one_arm, vec![2]),
            ("div_int 7 n", one_arm, vec![3]),
            ("div_int 7 n", both_arms, vec![2]),
            ("div_int 7 n", "add_int (fold p) (fold p)", vec![2]),
            ("div_int 7 n", &after_a_let, vec![2, 3]),
            ("n", &added, vec![2]),
            ("div_int 7 n", &added, vec![3]),
            ("div_int 7 n", in_each_arm, vec![2]),
            ("div_int 7 n", &in_two, vec![3]),
        ] {
            let normalized = normalized_fold(&format!(
                "fn fold (t : Rose) : Int = match t {{ Tip n ↦ {leaf}; \
                 Join k b ↦ match b {{ MkBox p ↦ {node} }}; Fork _ ↦ 0 }}"
            ));
            assert_eq!(
                matches_around_lets(&normalized),
                expected,
                "{leaf}; {node}: {normalized:?}"
            );
        }
    }

    /// Durable invariant (`42 §3.3`; Architect evt_3gq440yggpy6n). MEASURED: how many
    /// bindings the normalized body of a fold over a pair of children has that reads one
    /// part of the pair of results, directly and through the whole pair. CLAIMED: a use of
    /// the whole pair keeps the part that nothing reads, if it can fault, and a projection
    /// or a fold that cannot fault keeps nothing. THE GAP: what native code does with it is
    /// in `rt_native_recursive_result_shared`.
    #[test]
    fn a_whole_pair_of_results_keeps_the_part_that_nothing_reads() {
        let whole = "let q : (a : Int) × Int = recursive result for p in q.1";
        for (leaf, node, expected) in [
            ("div_int 7 n", "(recursive result for p).1", 0),
            ("div_int 7 n", whole, 2),
            ("n", whole, 0),
        ] {
            let normalized = normalized_fold(&format!(
                "fn fold (t : Rose) : Int = match t {{ Tip n ↦ {leaf}; Join k _ ↦ k; \
                 Fork b ↦ match b {{ MkBox p ↦ {node} }} }}"
            ));
            assert_eq!(
                runtime_lets(&normalized),
                expected,
                "{leaf}; {node}: {normalized:?}"
            );
        }
    }

    /// Conformance: `whole-pair-child-results-are-read-left-to-right`, for native code. Each
    /// result has a `let`, and what a `let` binds is computed before what follows it.
    #[test]
    fn a_whole_pair_of_results_is_read_from_left_to_right() {
        fn bound(t: &Term, found: &mut Vec<&'static str>) {
            if let Term::Let { val, .. } = t {
                found.extend(match &**val {
                    Term::Proj1(_) => Some("first"),
                    Term::Proj2(_) => Some("second"),
                    _ => None,
                });
            }
            t.children().into_iter().for_each(|x| bound(x, found));
        }
        let normalized = normalized_fold(
            "fn fold (t : Rose) : Int = match t { Tip n ↦ div_int 7 n; Join k _ ↦ k; \
             Fork b ↦ match b { MkBox p ↦ \
             let q : (a : Int) × Int = recursive result for p in q.1 } }",
        );
        let mut found = Vec::new();
        bound(&normalized, &mut found);
        assert_eq!(found, ["first", "second"], "{normalized:?}");
    }

    /// Durable invariant (Architect evt_24bn7qxqh7aeb): a `match` whose methods
    /// have an unknown number of binders may do anything its methods mention.
    /// MEASURED: both answers for two eliminators that differ only in whether
    /// the environment knows the family. CLAIMED: not knowing it never reads as
    /// "cannot fault" or "calls nothing it was given". THE GAP: the kernel
    /// admits no such eliminator, so this one is built by hand.
    #[test]
    fn a_match_on_an_unknown_family_may_do_what_its_methods_mention() {
        let elaborated = ElabEnv::new().expect("checked prelude");
        let env = &elaborated.env;
        let int = Term::const_(elaborated.globals["Int"], vec![]);
        let division = elaborated.globals["div_int"];
        let faults = Reach {
            partial: BTreeSet::from([division]),
            ..Reach::default()
        };
        let bool_id = elaborated.globals["Bool"];
        let unknown = GlobalId(u32::MAX);
        assert!(env.inductive(unknown).is_none());
        for (fam, known) in [(bool_id, true), (unknown, false)] {
            let eliminates = |method: Term| Term::Elim {
                fam,
                level_args: vec![],
                params: vec![],
                motive: Box::new(int.clone()),
                methods: vec![method.clone(), method],
                indices: vec![],
                scrut: Box::new(Term::var(0)),
            };
            // A function that would divide, and one that would call `Var(1)`.
            // Choosing one of them does neither yet.
            let divides = [Term::IntLit(6.into()), Term::var(0)]
                .into_iter()
                .fold(Term::const_(division, vec![]), Term::app);
            let divides = eliminates(Term::lam(int.clone(), divides));
            assert_eq!(faults.runs(env, &BTreeMap::new(), 0, &divides, 0), !known, "{fam:?}");
            let calls = eliminates(Term::lam(int.clone(), Term::app(Term::var(1), Term::var(0))));
            assert_eq!(calls_given(env, &BTreeMap::new(), &|_| false, &calls, 0), !known, "{fam:?}");
        }
    }

    fn folding_family(env: &mut GlobalEnv, argument_type: &Term) -> Term {
        let universe = Term::Type(Level::zero());
        let family = ken_kernel::declare_def(
            env,
            vec![],
            Term::pi(
                universe.clone(),
                Term::pi(argument_type.clone(), universe.clone()),
            ),
            Term::lam(universe, Term::lam(argument_type.clone(), Term::var(1))),
        )
        .expect("checked type family");
        Term::const_(family, vec![])
    }

    fn applied_family(head: Term, argument: Term) -> Term {
        Term::app(Term::app(head, Term::var(0)), argument)
    }

    fn combined_normal_form(env: &GlobalEnv, ctx: &mut Context, head: &Term, t: &Term) -> Term {
        let Term::Const { id, .. } = head else {
            panic!("expected the checked type family head");
        };
        normalize_runtime_body(
            env,
            env,
            ctx,
            t,
            &BTreeSet::from([*id]),
            &KeptWork::default(),
            &mut ClassifyMemo::new(),
        )
    }

    /// Durable invariant. MEASURED: for a checked non-proof application the
    /// combined walk retains the same head and reduces the same argument as
    /// kernel folding. CLAIMED: the Ω gate does not change THAW's handling
    /// of this neutral family. THE GAP: this is one open type-family spine.
    #[test]
    fn runtime_normalization_matches_kernel_folding_without_proofs() {
        let mut env = ElabEnv::new().expect("checked prelude");
        let bool_ty = Term::indformer(env.globals["Bool"], vec![]);
        let truth = Term::constructor(env.globals["True"], vec![]);
        let head = folding_family(&mut env.env, &bool_ty);
        let Term::Const { id, .. } = &head else {
            unreachable!("folding_family returns a constant");
        };
        let mut ctx = Context::new();
        ctx.push(Term::Type(Level::zero()));
        let t = applied_family(
            head.clone(),
            Term::Ascript(Box::new(truth.clone()), Box::new(bool_ty)),
        );
        ken_kernel::check(&env.env, &ctx, &t, &Term::Type(Level::zero()))
            .expect("typed neutral application");
        let kernel = ken_kernel::normalize_folding(&env.env, &ctx, &t, &BTreeSet::from([*id]));
        assert_eq!(kernel, applied_family(head.clone(), truth));
        assert_eq!(combined_normal_form(&env.env, &mut ctx, &head, &t), kernel);
    }

    /// Durable invariant (16 §8.2; inspection normal form, 13 §6.2).
    /// MEASURED: the selected head survives and a reducible proof argument
    /// stays as written. CLAIMED: both gates apply on a single folded spine.
    /// THE GAP: the test pins syntax on this checked spine, not native cost.
    #[test]
    fn runtime_normalization_folds_head_and_skips_proof_argument() {
        let mut env = ElabEnv::new().expect("checked prelude");
        let bool_ty = Term::indformer(env.globals["Bool"], vec![]);
        let truth = Term::constructor(env.globals["True"], vec![]);
        let equality = Term::Eq(
            Box::new(bool_ty),
            Box::new(truth.clone()),
            Box::new(truth.clone()),
        );
        let proof = Term::Ascript(Box::new(Term::Refl(Box::new(truth))), Box::new(equality.clone()));
        let head = folding_family(&mut env.env, &equality);
        let Term::Const { id, .. } = &head else {
            unreachable!("folding_family returns a constant");
        };
        let mut ctx = Context::new();
        ctx.push(Term::Type(Level::zero()));
        let t = applied_family(head.clone(), proof);
        ken_kernel::check(&env.env, &ctx, &t, &Term::Type(Level::zero()))
            .expect("typed neutral application with proof argument");
        assert_ne!(
            ken_kernel::normalize_folding(&env.env, &ctx, &t, &BTreeSet::from([*id])),
            t,
            "kernel folding alone must reduce the proof argument",
        );
        assert_eq!(combined_normal_form(&env.env, &mut ctx, &head, &t), t);
    }

    /// Durable invariant. MEASURED: the inference inputs sent by `visit`
    /// total at most twice the size of an admitted, normalized Bool chain.
    /// CLAIMED: the planner does not re-admit each nested scrutinee.
    /// THE GAP: this bounds input work on this chain, not classification
    /// cost, inference cost per node, or the cost of other term shapes.
    #[test]
    fn nested_eliminator_scrutinees_bound_inference_input() {
        let elaborated = ElabEnv::new().expect("checked prelude");
        let env = &elaborated.env;
        let fam = elaborated.globals["Bool"];
        let bool_type = Term::indformer(fam, vec![]);
        let constant = Term::constructor(elaborated.globals["True"], vec![]);
        let ctx = Context::new();
        let motive = ascribe_motive(
            env,
            &mut ctx.clone(),
            Term::lam(bool_type.clone(), bool_type.clone()),
        )
        .expect("constant Bool motive has a checked type");
        let scrutinee = (0..16).fold(Term::var(0), |scrut, _| Term::Elim {
            fam,
            level_args: vec![],
            params: vec![],
            motive: Box::new(motive.clone()),
            methods: vec![constant.clone(), constant.clone()],
            indices: vec![],
            scrut: Box::new(scrut),
        });
        let body = Term::lam(bool_type.clone(), scrutinee);
        let ty = Term::pi(bool_type.clone(), bool_type);
        ken_kernel::check(env, &ctx, &body, &ty).expect("the closed chain is admitted");
        let body = ken_kernel::normalize(env, &ctx, &body);
        let body_nodes = node_count(&body);
        VISIT_INFER_NODES.with(|nodes| nodes.set(Some(0)));
        let plan = omega_erasure_plan(env, &body, &ty);
        let infer_nodes = VISIT_INFER_NODES.with(|nodes| nodes.replace(None).unwrap());
        plan.expect("the normalized chain receives a plan");
        eprintln!("visit inference input: {infer_nodes} nodes; body: {body_nodes} nodes");
        assert!(
            infer_nodes <= 2 * body_nodes,
            "visit inferred {infer_nodes} input nodes, exceeding twice the {body_nodes}-node body"
        );
    }

    /// Promise class: durable invariant (15 §4, 42 §3.2). MEASURED: the
    /// checked Ω-valued J theorem's erased root is the canonical tt constant,
    /// while the computational J path does not see its original proof body.
    /// CLAIMED: proof J remains erased, not computationally reduced. THE GAP:
    /// this root assertion alone cannot speak for other Ω cast evidence;
    /// existing proof-erasure controls cover those positions.
    #[test]
    fn proof_valued_j_is_erased_before_interpretation() {
        let mut elaborated = ElabEnv::new().expect("checked prelude");
        let id = elaborated
            .elaborate_decl(
                "theorem jProof (x : Bool) (h : Equal Bool x True) : \
                 Equal Bool x True = J (λp _. Equal Bool x True) h h",
            )
            .expect("the proof J must be kernel checked");
        let ken_kernel::Decl::Transparent { body, ty, .. } = elaborated
            .env
            .lookup(id)
            .expect("checked theorem is in the environment")
        else {
            panic!("the theorem must have a checked transparent body");
        };
        let erased = erase_for_interpreter(&elaborated.env, body, ty)
            .expect("interpreter erasure classifies the proof J");
        assert_eq!(erased, Term::const_(elaborated.env.tt_id(), Vec::new()));
    }

    /// Promise class: durable invariant (11 §5). MEASURED: the non-allocating
    /// free-variable walker agrees with kernel weakening on open and closed
    /// terms, including binding and eliminator shapes. CLAIMED: memoizing a
    /// closed classification cannot reuse a context-dependent type result.
    /// THE GAP: a newly added Term variant must be recursed by children().
    #[test]
    fn memo_closedness_matches_kernel_weakening() {
        let int = Term::IntLit(0.into());
        let terms = [
            Term::var(0),
            Term::lam(int.clone(), Term::var(0)),
            Term::lam(int.clone(), Term::var(1)),
            Term::pi(int.clone(), Term::sigma(int.clone(), Term::var(1))),
            Term::Let {
                ty: Box::new(int.clone()),
                val: Box::new(int.clone()),
                body: Box::new(Term::var(0)),
            },
            Term::app(int.clone(), Term::var(0)),
            Term::Elim {
                fam: ken_kernel::GlobalId(0),
                level_args: vec![],
                params: vec![],
                motive: Box::new(int.clone()),
                methods: vec![Term::var(0)],
                indices: vec![],
                scrut: Box::new(int),
            },
        ];
        for term in terms {
            assert_eq!(
                !has_free_var(&term, 0),
                weaken(&term, 1) == term,
                "{term:?}"
            );
        }
    }

    /// Promise class: durable invariant (14 §3.2, 42 §3.2).
    /// MEASURED: a kernel-checked nested-recursion elimination retains a
    /// well-sorted bare-λ motive after normalization, while changing only its
    /// body to a non-type makes the method-type hint and plan both refuse.
    /// CLAIMED: a motive hint may recover an expected method type but may not
    /// admit an ill-sorted motive. THE GAP: this exercises one nested All-lift
    /// family; C2 pins the production admission and byte-count boundary.
    #[test]
    fn nested_method_type_hint_refuses_ill_sorted_motive() {
        let mut elaborated = ElabEnv::new().expect("prelude admits");
        elaborated
            .elaborate_file(
                "data Bag (a : Type) : Type where { Empty : Bag a ; One : a -> Bag a }\n\
                 data Tree = Leaf | Node (Bag Tree)",
            )
            .expect("nested recursive family admits");
        let tree_id = elaborated.globals["Tree"];
        let tree_type = Term::indformer(tree_id, Vec::new());
        let nat_type = Term::indformer(elaborated.globals["Nat"], Vec::new());
        let zero = Term::constructor(elaborated.globals["Zero"], Vec::new());
        let context = Context::new();
        let good_motive = Term::lam(tree_type.clone(), nat_type.clone());
        let bad_motive = Term::lam(tree_type.clone(), Term::var(0));
        let ind = elaborated
            .env
            .inductive(tree_id)
            .expect("Tree family exists");
        assert!(matches!(
            ken_kernel::inductive::method_type(&elaborated.env, ind, 1, &good_motive, &[], &[]),
            Err(KernelError::Msg(reason)) if reason.contains("cannot infer an introduction form")
        ));
        let good_type = method_type_node(&elaborated.env, &context, ind, 1, &good_motive, &[], &[])
            .expect("the kernel checks a well-sorted motive hint");
        assert!(matches!(
            whnf(&elaborated.env, &context, &good_type),
            Term::Pi(..)
        ));
        let bad_type = method_type_node(&elaborated.env, &context, ind, 1, &bad_motive, &[], &[])
            .expect_err("an ill-sorted motive cannot gain a method type from a hint");
        assert!(
            bad_type.to_string().contains("motive result is not a type"),
            "the kernel must reject the motive's result sort: {bad_type}"
        );

        // The checked term is normalized to precisely the bare-λ motive that
        // the package writer sees; the scrutinee is opaque, so no ι fires.
        let opaque = ken_kernel::declare_postulate(
            &mut elaborated.env,
            "tree_probe".into(),
            Vec::new(),
            tree_type.clone(),
        )
        .expect("typed opaque tree admits");
        let ind = elaborated
            .env
            .inductive(tree_id)
            .expect("Tree family exists");
        let hinted_motive = ascribe_motive(&elaborated.env, &mut context.clone(), good_motive)
            .expect("the well-sorted motive can be ascribed");
        let methods = (0..ind.constructors.len())
            .map(|k| {
                let method_type = ken_kernel::inductive::method_type(
                    &elaborated.env,
                    ind,
                    k,
                    &hinted_motive,
                    &[],
                    &[],
                )
                .expect("ascribed method type admits");
                fn constant_zero_method(env: &GlobalEnv, ty: &Term, zero: &Term) -> Term {
                    match whnf(env, &Context::new(), ty) {
                        Term::Pi(domain, codomain) => {
                            Term::lam(*domain, constant_zero_method(env, &codomain, zero))
                        }
                        _ => zero.clone(),
                    }
                }
                constant_zero_method(&elaborated.env, &method_type, &zero)
            })
            .collect::<Vec<_>>();
        let checked = Term::Elim {
            fam: tree_id,
            level_args: Vec::new(),
            params: Vec::new(),
            motive: Box::new(hinted_motive),
            methods,
            indices: Vec::new(),
            scrut: Box::new(Term::const_(opaque, Vec::new())),
        };
        ken_kernel::check(&elaborated.env, &context, &checked, &nat_type)
            .expect("positive eliminator is kernel-checked");
        let normalized = ken_kernel::normalize(&elaborated.env, &context, &checked);
        let Term::Elim { motive, .. } = &normalized else {
            panic!("opaque scrutinee must retain its elimination");
        };
        assert!(matches!(motive.as_ref(), Term::Lam(..)));
        omega_erasure_plan(&elaborated.env, &normalized, &nat_type)
            .expect("well-sorted normalized motive receives a plan");
        let Term::Elim {
            fam,
            level_args,
            params,
            methods,
            indices,
            scrut,
            ..
        } = normalized
        else {
            unreachable!()
        };
        let malformed = Term::Elim {
            fam,
            level_args,
            params,
            motive: Box::new(bad_motive),
            methods,
            indices,
            scrut,
        };
        omega_erasure_plan(&elaborated.env, &malformed, &nat_type)
            .expect_err("an ill-sorted motive must never acquire an erasure plan");
    }

    /// Promise class: transition sentinel for the kernel's current
    /// introduction-inference diagnostic. MEASURED: a reducible checked
    /// type whose unreduced head is a lambda cannot be synthesized, while
    /// its normal form classifies at Ω. CLAIMED: the narrow fallback keeps
    /// eliminator method codomains classifiable. THE GAP: if the kernel's
    /// diagnostic changes, this row must redden until the gate is revisited.
    #[test]
    fn normalized_introduction_type_uses_kernel_omega_fallback() {
        let env = ElabEnv::new().expect("prelude");
        let int = Term::const_(env.globals["Int"], Vec::new());
        let zero = Term::IntLit(0.into());
        let proposition = Term::Eq(
            Box::new(int.clone()),
            Box::new(zero.clone()),
            Box::new(zero.clone()),
        );
        let reduced_type = Term::app(Term::lam(int, proposition), zero);
        let ctx = Context::new();
        assert!(
            matches!(
                infer(&env.env, &ctx, &reduced_type),
                Err(KernelError::Msg(reason)) if reason.contains("cannot infer an introduction form")
            ),
            "fallback must be reached by the expected kernel diagnostic"
        );
        assert!(is_omega_classified(&env.env, &ctx, &reduced_type)
            .expect("kernel normal form of the checked type is Ω"));
    }
}
