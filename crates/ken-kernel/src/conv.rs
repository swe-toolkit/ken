//! K1 conversion — weak-head reduction, normalization, and definitional
//! equality (`13-pi-sigma.md §6`).
//!
//! K1 builds only the conversion its own rules require: α (de Bruijn syntactic
//! identity), β/Σ-β/ι/δ reduction, and **type-directed η** for Π and Σ. The
//! full decidable conversion (lazy-WHNF NbE, `Eq`/`cast` equations, Ω proof
//! irrelevance, SCT-gated δ) is **K2c** (`17`). [`convert`] is the standalone
//! entry point the rest of K1 calls and that K2c replaces, body-only, without
//! changing the signature (`13 §6.3`).
//!
//! Termination on the K1 fragment (`14 §9.2`): β strictly decreases size; η
//! descends on the (finite) type; ι descends on structurally smaller
//! scrutinees; δ is **cyclic** post-K2c (recursive transparent defs are the
//! cycles) — its termination is **not** structural here but guaranteed by the
//! SCT gate at admission time (`sct_check`, `17 §4`): every transparent def's
//! δ-unfolding terminates because `whnf`'s δ step only ever unfolds a
//! definition the gate has already certified.

use crate::env::{Context, GlobalEnv};
#[cfg(test)]
use crate::inductive::peel_app;
use crate::inductive::{app_spine, iota_reduct_in};
use crate::subst::{subst0, subst_levels, weaken};
use crate::term::{GlobalId, Level, Term};
use num_bigint::BigInt;
use std::borrow::Cow;
use std::collections::BTreeSet;

/// Decidable level equality (`12 §1`, §6.1) — the semilattice normal form.
pub fn level_eq(a: &Level, b: &Level) -> bool {
    a.equiv(b)
}

/// Equality of level-argument lists (polymorphic uses agree on instantiation).
fn level_args_eq(a: &[Level], b: &[Level]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(x, y)| level_eq(x, y))
}

/// Unfold a transparent constant `c` to its body with `level_args`
/// instantiated (δ-reduction, `11 §4`). Returns `None` if `c` is not
/// transparent (opaque/primitive/inductive — no δ).
fn unfold_const(env: &GlobalEnv, id: crate::term::GlobalId, level_args: &[Level]) -> Option<Term> {
    let (params, body) = env.transparent_body_ref(id)?;
    // The sole δ-expansion site: every reached δ unfold is observed here (a
    // causal count, not the distinct-head-capture proxy). Test-only.
    probe_unfold();
    Some(subst_levels(body, params, level_args))
}

/// Whether a weak-head reduction made **ι-progress**: a successfully taken
/// [`iota_reduct_in`] somewhere in the reduction (directly at the head, or in a
/// nested head reduction of a sub-term). This is the ONLY event the recursive-
/// head totality guard ([`conv_struct_path`]) counts as progress — never β, δ,
/// `let`, ascription removal, stuck-`Elim` rebuilding, an observational
/// (`Eq`/`cast`/`J`/`QuotElim`) reduction, or merely peeling to a constructor.
#[derive(Clone, Copy, Default)]
struct WhnfProgress {
    iota: bool,
}

/// Weak-head normal form: reduce head redexes (β, δ, Σ-β, ι, let, ascription)
/// until the head is not a redex. Infallible — an ι arity mismatch leaves the
/// eliminator stuck (neutral), which is sound (`14 §7.6`).
///
/// This is the eager public entry the rest of the kernel calls. It is a thin
/// wrapper over [`whnf_progress`] that discards the ι-progress flag, so its
/// result is byte-for-byte identical to the historical `whnf`.
pub fn whnf(env: &GlobalEnv, ctx: &Context, t: &Term) -> Term {
    whnf_ref(env, ctx, t).into_owned()
}

/// [`whnf`] of a term the caller gives away.
pub(crate) fn whnf_owned(env: &GlobalEnv, ctx: &Context, t: Term) -> Term {
    whnf_progress_mode(env, ctx, &t, false, false)
        .0
        .unwrap_or(t)
}

/// [`whnf`] of a term the caller only looks at.
pub(crate) fn whnf_ref<'t>(env: &GlobalEnv, ctx: &Context, t: &'t Term) -> Cow<'t, Term> {
    whnf_progress_ref(env, ctx, t).0
}

/// Conversion's first pass: reduce β/ι/etc. but leave a transparent global
/// application folded at the head, so congruence can inspect its spine first.
/// A nested reduction may commit δ only if its consumer fires; otherwise the
/// stuck component is rebuilt in this same deferred-head mode.
fn whnf_defer_head_delta_ref<'t>(
    env: &GlobalEnv,
    ctx: &Context,
    t: &'t Term,
) -> (Cow<'t, Term>, WhnfProgress) {
    or_unchanged(t, whnf_progress_mode(env, ctx, t, true, true))
}

/// Retry full head δ in conversion, retaining deferred heads inside stuck
/// eliminators so a symbolic recursive call reaches its own δ-origin ledger.
fn whnf_progress_for_conversion_ref<'t>(
    env: &GlobalEnv,
    ctx: &Context,
    t: &'t Term,
) -> (Cow<'t, Term>, WhnfProgress) {
    or_unchanged(t, whnf_progress_mode(env, ctx, t, false, true))
}

/// Only a transparent head needs a second pass: it may expose a constructor
/// or a reducible observational type to the enclosing consumer. A neutral
/// deferred head already makes that consumer stuck.
fn deferred_head_is_transparent_const(env: &GlobalEnv, term: &Term) -> bool {
    // Borrow the same peeled head as `peel_app(term).0`, without cloning the
    // entire (often deeply nested) component just to inspect its head.
    let mut head = term;
    while let Term::App(f, _) = head {
        head = f;
    }
    matches!(head, Term::Const { id, .. } if is_transparent(env, *id))
}

/// A component of an eliminator, reduced once in deferred mode. If its folded
/// head can discharge the consumer, δ is retried on that result rather than on
/// the original component. The caller commits both progress flags only when the
/// consumer fires; otherwise it rebuilds from the deferred term and flag.
/// Public `whnf` puts its eager result in the deferred slot, with no retry.
struct Nested<'t> {
    component: &'t Term,
    /// `None`: the component took no step.
    deferred: Option<Term>,
    progress: WhnfProgress,
    eager: Option<(Term, WhnfProgress)>,
}

impl<'t> Nested<'t> {
    fn reduce(
        env: &GlobalEnv,
        ctx: &Context,
        component: &'t Term,
        defer_stuck_nested_delta: bool,
    ) -> Self {
        let (deferred, progress) = whnf_progress_mode(
            env,
            ctx,
            component,
            defer_stuck_nested_delta,
            defer_stuck_nested_delta,
        );
        let folded = deferred.as_ref().unwrap_or(component);
        let eager = if defer_stuck_nested_delta && deferred_head_is_transparent_const(env, folded) {
            Some(retry_head_delta(env, ctx, folded))
        } else {
            None
        };
        Nested {
            component,
            deferred,
            progress,
            eager,
        }
    }

    /// The component as its consumer sees it.
    fn seen(&self) -> &Term {
        match (&self.eager, &self.deferred) {
            (Some((eager, _)), _) => eager,
            (None, Some(deferred)) => deferred,
            (None, None) => self.component,
        }
    }

    /// The ι progress that a firing consumer commits.
    fn fired(&self) -> bool {
        self.progress.iota
            || self
                .eager
                .as_ref()
                .is_some_and(|(_, progress)| progress.iota)
    }

    /// The component as its consumer sees it, given away.
    fn into_seen(self) -> Cow<'t, Term> {
        let reduced = self.eager.map(|(eager, _)| eager).or(self.deferred);
        reduced.map_or(Cow::Borrowed(self.component), Cow::Owned)
    }
}

#[inline(never)]
fn retry_head_delta(env: &GlobalEnv, ctx: &Context, folded: &Term) -> (Term, WhnfProgress) {
    let (eager, progress) = whnf_progress_for_conversion_ref(env, ctx, folded);
    (eager.into_owned(), progress)
}

/// The payload of a canonical UInt8 literal (`16 §2.2`): `t` must already be
/// in whnf and be `narrow x` at the registered carrier, with `whnf(x)` an
/// `IntLit n` and `0 <= n <= 255`. Anything else, including an out-of-range
/// or neutral argument, is not a byte value. Also reports `x`'s ι progress.
pub(crate) fn uint8_literal_value(env: &GlobalEnv, ctx: &Context, t: &Term) -> Option<(u8, bool)> {
    let carrier = env.uint8_literal_carrier()?;
    let Term::App(head, x) = t else { return None };
    let Term::Const { id, level_args } = head.as_ref() else {
        return None;
    };
    if *id != carrier.narrow || !level_args.is_empty() {
        return None;
    }
    let (x_w, progress) = whnf_progress_ref(env, ctx, x);
    match &*x_w {
        Term::IntLit(n) => u8::try_from(n).ok().map(|byte| (byte, progress.iota)),
        _ => None,
    }
}

/// The canonical UInt8 literal `narrow (IntLit n)`.
fn uint8_literal(env: &GlobalEnv, byte: u8) -> Term {
    let carrier = env
        .uint8_literal_carrier()
        .expect("a UInt8 row is registered only after its carrier");
    Term::app(
        Term::const_(carrier.narrow, vec![]),
        Term::IntLit(BigInt::from(byte)),
    )
}

/// The reduct of a fully applied registered literal operation (`16 §2.2`),
/// with the operands' ι progress. `f_w` is the whnf of the function part and
/// `arg` the last argument. `None` leaves the application neutral: an
/// unregistered head, a partial or over-application, an operand that is not
/// a canonical literal after whnf, or a failed guard (zero divisor,
/// checked-byte overflow).
fn literal_operation_reduct(
    env: &GlobalEnv,
    ctx: &Context,
    f_w: &Term,
    arg: &Term,
) -> Option<(Term, bool)> {
    use crate::env::LiteralOperation as L;
    let registered = |head: &Term| match head {
        Term::Const { id, level_args } if level_args.is_empty() => env.literal_operation(*id),
        _ => None,
    };
    if let Some(L::Uint8ToInt) = registered(f_w) {
        let (v_w, vp) = whnf_progress_ref(env, ctx, arg);
        let (byte, xp) = uint8_literal_value(env, ctx, &v_w)?;
        return Some((Term::IntLit(BigInt::from(byte)), vp.iota || xp));
    }
    let Term::App(head, lhs) = f_w else {
        return None;
    };
    let op = registered(head)?;
    let (l_w, lp) = whnf_progress_ref(env, ctx, lhs);
    let (r_w, rp) = whnf_progress_ref(env, ctx, arg);
    let mut iota = lp.iota || rp.iota;
    let reduct = match op {
        L::Uint8ToInt => return None,
        L::AddUint8 | L::WrappingAddUint8 => {
            let (a, ap) = uint8_literal_value(env, ctx, &l_w)?;
            let (b, bp) = uint8_literal_value(env, ctx, &r_w)?;
            iota |= ap || bp;
            let byte = match op {
                L::AddUint8 => a.checked_add(b)?,
                _ => a.wrapping_add(b),
            };
            uint8_literal(env, byte)
        }
        L::AddInt
        | L::SubInt
        | L::MulInt
        | L::DivInt
        | L::ModInt
        | L::EqInt { .. }
        | L::LeqInt { .. } => {
            let (Term::IntLit(m), Term::IntLit(n)) = (&*l_w, &*r_w) else {
                return None;
            };
            let zero = BigInt::from(0u8);
            match op {
                L::AddInt => Term::IntLit(m + n),
                L::SubInt => Term::IntLit(m - n),
                L::MulInt => Term::IntLit(m * n),
                // `BigInt` `/` and `%` truncate toward zero: (-7) mod 3 = -1.
                L::DivInt if *n != zero => Term::IntLit(m / n),
                L::ModInt if *n != zero => Term::IntLit(m % n),
                L::DivInt | L::ModInt => return None,
                L::EqInt { true_id, false_id } => {
                    Term::constructor(if m == n { true_id } else { false_id }, vec![])
                }
                L::LeqInt { true_id, false_id } => {
                    Term::constructor(if m <= n { true_id } else { false_id }, vec![])
                }
                L::Uint8ToInt | L::AddUint8 | L::WrappingAddUint8 => {
                    unreachable!("byte rows are dispatched above")
                }
            }
        }
    };
    Some((reduct, iota))
}

/// K3: only the registered String -> List Char operation on an immutable checked
/// String literal computes. No other primitive call, nor a neutral String
/// argument, gains reduction. Also reports the argument's ι progress.
#[inline(never)]
fn literal_char_view_reduct(
    env: &GlobalEnv,
    ctx: &Context,
    f_w: &Term,
    arg: &Term,
) -> Option<(Term, bool)> {
    let Term::Const { id: op, level_args } = f_w else {
        return None;
    };
    if !level_args.is_empty() {
        return None;
    }
    let (char_type, nil, cons) = env.literal_char_view(*op)?;
    // The original argument remains in the stuck App. Its reductions count
    // toward the δ-origin ledger only when the checked-literal result
    // consumes it.
    let (argument, progress) = whnf_progress_ref(env, ctx, arg);
    let Term::Const {
        id: literal,
        level_args,
    } = &*argument
    else {
        return None;
    };
    if !level_args.is_empty() {
        return None;
    }
    let value = env.checked_literal(*literal)?;
    let char_ty = Term::const_(char_type, vec![]);
    let mut result = Term::app(Term::constructor(nil, vec![]), char_ty.clone());
    for scalar in value.as_str().chars().rev() {
        result = Term::app(
            Term::app(
                Term::app(Term::constructor(cons, vec![]), char_ty.clone()),
                Term::Ascript(
                    Box::new(Term::Pair(
                        Box::new(Term::IntLit((scalar as u32).into())),
                        Box::new(Term::const_(env.tt_id(), vec![])),
                    )),
                    Box::new(char_ty.clone()),
                ),
            ),
            result,
        );
    }
    Some((result, progress.iota))
}

/// The sole weak-head reducer, additionally reporting [`WhnfProgress`]. The
/// reduced `Term` is exactly what the historical `whnf` produced; the only
/// addition is the `iota` flag — set iff an `iota_reduct` was successfully
/// taken during this reduction (at the head or in any nested head reduction).
/// `whnf` drops the flag, so every existing caller is unaffected.
///
/// `ctx` must be the context `t` is scoped in: a variable reached at the head
/// unfolds to that context's definition, so a mismatched context would read
/// another variable's value.
fn whnf_progress_ref<'t>(
    env: &GlobalEnv,
    ctx: &Context,
    t: &'t Term,
) -> (Cow<'t, Term>, WhnfProgress) {
    or_unchanged(t, whnf_progress_mode(env, ctx, t, false, false))
}

/// The reducer's answer for `t`, with `t` itself where no step was taken.
fn or_unchanged<'t>(
    t: &'t Term,
    (reduced, progress): (Option<Term>, WhnfProgress),
) -> (Cow<'t, Term>, WhnfProgress) {
    (reduced.map_or(Cow::Borrowed(t), Cow::Owned), progress)
}

/// `defer_head_delta` applies along the function spine. In conversion-only
/// mode a nested component is rolled back to deferred-head form if its
/// consumer stays stuck; the public reducer still commits eager δ. Local
/// definitions are not deferred: every mode unfolds one at the head.
///
/// `None` says that no step was taken, in `t` or in a component of it: `t` is
/// its own weak-head form, and nobody need copy it to say so. Each kind of head
/// has a function of its own, which keeps the stack that one level of nesting
/// takes small.
///
/// With `defer_head_delta` off, the answer is never a transparent constant:
/// [`leaf_step`] unfolds one. So no consumer below has to unfold a component.
fn whnf_progress_mode(
    env: &GlobalEnv,
    ctx: &Context,
    t: &Term,
    defer_head_delta: bool,
    defer_stuck_nested_delta: bool,
) -> (Option<Term>, WhnfProgress) {
    probe_reducer_entry();
    let mut iota = false;
    // The term as far as it is reduced: `t` itself until a step is taken.
    let mut reduced: Option<Term> = None;
    loop {
        let cur = reduced.as_ref().unwrap_or(t);
        let step = match cur {
            Term::App(f, a) => app_step(
                env,
                ctx,
                f,
                a,
                defer_head_delta,
                defer_stuck_nested_delta,
                &mut iota,
            ),
            Term::Proj1(p) | Term::Proj2(p) => {
                proj_step(env, ctx, cur, p, defer_stuck_nested_delta, &mut iota)
            }
            Term::Elim { .. } => elim_step(env, ctx, cur, defer_stuck_nested_delta, &mut iota),
            Term::QuotElim { .. } => {
                quot_elim_step(env, ctx, cur, defer_stuck_nested_delta, &mut iota)
            }
            Term::Eq(..) => eq_step(env, ctx, cur, defer_stuck_nested_delta, &mut iota),
            Term::Cast(..) => cast_step(env, ctx, cur, defer_stuck_nested_delta, &mut iota),
            _ => leaf_step(env, ctx, cur, defer_head_delta),
        };
        match step {
            Step::Next(term) => reduced = Some(term),
            Step::Stuck(rebuilt) => {
                return (rebuilt.or(reduced), WhnfProgress { iota });
            }
        }
    }
}

/// One step of the weak-head reducer.
enum Step {
    /// The term reduces to this one.
    Next(Term),
    /// The term is stuck. If a component of it did reduce: the term with that
    /// component put back.
    Stuck(Option<Term>),
}

#[inline(never)]
fn app_step(
    env: &GlobalEnv,
    ctx: &Context,
    f: &Term,
    a: &Term,
    defer_head_delta: bool,
    defer_stuck_nested_delta: bool,
    iota: &mut bool,
) -> Step {
    let (reduced, progress) =
        whnf_progress_mode(env, ctx, f, defer_head_delta, defer_stuck_nested_delta);
    *iota |= progress.iota;
    match applied_reduct(env, ctx, reduced.as_ref().unwrap_or(f), a, iota) {
        Some(reduct) => Step::Next(reduct),
        // stuck neutral application
        None => Step::Stuck(reduced.map(|f| Term::app(f, a.clone()))),
    }
}

/// The reduct of a reduced head at an argument, if the pair is a redex.
#[inline(never)]
fn applied_reduct(
    env: &GlobalEnv,
    ctx: &Context,
    f_w: &Term,
    a: &Term,
    iota: &mut bool,
) -> Option<Term> {
    // ADR 0013 Layer 2, `16 §2.2`: a registered literal operation
    // computes only when every operand, after whnf in ctx, is a
    // canonical literal and its guard holds. Dispatch is by the
    // registered identity, never by symbol; otherwise neutral.
    // K3: likewise the registered String -> List Char operation.
    if let Some((reduct, operand_iota)) = literal_operation_reduct(env, ctx, f_w, a)
        .or_else(|| literal_char_view_reduct(env, ctx, f_w, a))
    {
        *iota |= operand_iota;
        return Some(reduct);
    }
    match f_w {
        Term::Lam(_, body) => Some(subst0(body, a)),
        _ => None,
    }
}

#[inline(never)]
fn proj_step(
    env: &GlobalEnv,
    ctx: &Context,
    cur: &Term,
    p: &Term,
    defer_stuck_nested_delta: bool,
    iota: &mut bool,
) -> Step {
    let first = matches!(cur, Term::Proj1(_));
    let project = if first { Term::proj1 } else { Term::proj2 };
    let p_n = Nested::reduce(env, ctx, p, defer_stuck_nested_delta);
    if matches!(p_n.seen(), Term::Pair(..)) {
        *iota |= p_n.fired();
        return component_of_pair(p_n.into_seen(), first).map_or(Step::Stuck(None), Step::Next);
    }
    // In conversion a stuck projectee stays folded, even when it is a
    // transparent constant.
    *iota |= p_n.progress.iota;
    Step::Stuck(p_n.deferred.map(project))
}

fn component_of_pair(pair: Cow<'_, Term>, first: bool) -> Option<Term> {
    match pair {
        Cow::Owned(Term::Pair(a, b)) => Some(if first { *a } else { *b }),
        Cow::Borrowed(Term::Pair(a, b)) => Some((**if first { a } else { b }).clone()),
        _ => None,
    }
}

#[inline(never)]
fn elim_step(
    env: &GlobalEnv,
    ctx: &Context,
    cur: &Term,
    defer_stuck_nested_delta: bool,
    iota: &mut bool,
) -> Step {
    let Term::Elim { scrut, .. } = cur else {
        return Step::Stuck(None);
    };
    let s_n = Nested::reduce(env, ctx, scrut, defer_stuck_nested_delta);
    if let Some(reduct) = constructor_reduct(env, ctx, cur, s_n.seen()) {
        // This ι step subsumes both nested progress flags (`14 §7.2`).
        *iota = true;
        probe_iota();
        return Step::Next(reduct);
    }
    // A stuck scrutinee cannot commit eager nested δ; keep its
    // deferred head for the structural child comparison instead.
    // Indices don't gate ι firing (`14 §7.2`).
    *iota |= s_n.progress.iota;
    Step::Stuck(s_n.deferred.map(|scrut| with_scrutinee(cur, scrut)))
}

/// The reduct of an eliminator at a scrutinee headed by a constructor of its family.
#[inline(never)]
fn constructor_reduct(env: &GlobalEnv, ctx: &Context, elim: &Term, scrut: &Term) -> Option<Term> {
    let Term::Elim {
        fam,
        level_args,
        params,
        motive,
        methods,
        ..
    } = elim
    else {
        return None;
    };
    let (Term::Constructor { id, .. }, args) = app_spine(scrut) else {
        return None;
    };
    let (ind, k) = env.constructor(*id)?;
    if ind.id != *fam {
        return None;
    }
    let args: Vec<Term> = args.into_iter().cloned().collect();
    iota_reduct_in(env, ctx, ind, k, level_args, params, motive, methods, &args).ok()
}

/// Quotient/truncation ι-reduction: `elim_/ M f r [a] ⇝ f a` (`16 §5`);
/// `elim_trunc P f |a| ⇝ f a` (truncation elim encoded as `QuotElim` on a
/// `TruncProj` scrut, `16 §6`). A neutral scrutinee leaves it neutral.
#[inline(never)]
fn quot_elim_step(
    env: &GlobalEnv,
    ctx: &Context,
    cur: &Term,
    defer_stuck_nested_delta: bool,
    iota: &mut bool,
) -> Step {
    let Term::QuotElim { method, scrut, .. } = cur else {
        return Step::Stuck(None);
    };
    let s_n = Nested::reduce(env, ctx, scrut, defer_stuck_nested_delta);
    if let Term::QuotClass(a0) | Term::TruncProj(a0) = s_n.seen() {
        *iota |= s_n.fired();
        return Step::Next(Term::app((**method).clone(), (**a0).clone()));
    }
    *iota |= s_n.progress.iota;
    Step::Stuck(s_n.deferred.map(|scrut| with_scrutinee(cur, scrut)))
}

/// `Eq A a b` reduces by recursion on `whnf(A)` (`15 §2`, `16 §2.2`); a
/// neutral `A` leaves it a neutral proposition.
#[inline(never)]
fn eq_step(
    env: &GlobalEnv,
    ctx: &Context,
    cur: &Term,
    defer_stuck_nested_delta: bool,
    iota: &mut bool,
) -> Step {
    let Term::Eq(ty, x, y) = cur else {
        return Step::Stuck(None);
    };
    let ty_n = Nested::reduce(env, ctx, ty, defer_stuck_nested_delta);
    if let Some(reduct) = crate::obs::eq_reduce(env, ctx, ty_n.seen(), x, y) {
        *iota |= ty_n.fired();
        return Step::Next(reduct);
    }
    *iota |= ty_n.progress.iota;
    Step::Stuck(
        ty_n.deferred
            .map(|ty| Term::Eq(Box::new(ty), x.clone(), y.clone())),
    )
}

/// `cast A B e t` reduces by recursion on `whnf(A)`, `whnf(B)` (`16 §3.2`);
/// mismatched/neutral heads or a neutral proof leave it a neutral cast.
#[inline(never)]
fn cast_step(
    env: &GlobalEnv,
    ctx: &Context,
    cur: &Term,
    defer_stuck_nested_delta: bool,
    iota: &mut bool,
) -> Step {
    let Term::Cast(a, b, e, t) = cur else {
        return Step::Stuck(None);
    };
    let a_n = Nested::reduce(env, ctx, a, defer_stuck_nested_delta);
    let b_n = Nested::reduce(env, ctx, b, defer_stuck_nested_delta);
    if let Some(reduct) = crate::obs::cast_reduce(env, ctx, a_n.seen(), b_n.seen(), e, t) {
        *iota |= a_n.fired() || b_n.fired();
        return Step::Next(reduct);
    }
    *iota |= a_n.progress.iota || b_n.progress.iota;
    Step::Stuck(match (a_n.deferred, b_n.deferred) {
        (None, None) => None,
        (a_d, b_d) => Some(Term::Cast(
            a_d.map_or_else(|| a.clone(), Box::new),
            b_d.map_or_else(|| b.clone(), Box::new),
            e.clone(),
            t.clone(),
        )),
    })
}

/// A head with no component to reduce first.
#[inline(never)]
fn leaf_step(env: &GlobalEnv, ctx: &Context, cur: &Term, defer_head_delta: bool) -> Step {
    let reduct = match cur {
        Term::Const { id, level_args } if !defer_head_delta => unfold_const(env, *id, level_args),
        Term::Let { body, val, .. } => Some(subst0(body, val)),
        Term::Ascript(t, _) => Some((**t).clone()),
        // A well-typed `J` always reduces: `infer_j` guarantees that
        // `eq` infers to `Eq`, so `j_reduce` returns the base on `refl`
        // and a `Cast` otherwise (`15 §4`). It is stuck only for ill-typed
        // raw input; structural conversion keeps that residual fail-closed by
        // providing no `J` arm.
        Term::J(motive, base, eq) => crate::obs::j_reduce(env, ctx, motive, base, eq),
        // δ-local (`17 §3.2`): a defined variable at the head unfolds to
        // its value; an assumption is a neutral head.
        Term::Var(i) => ctx.unfold_definition(*i),
        // already in weak-head normal form
        _ => None,
    };
    reduct.map_or(Step::Stuck(None), Step::Next)
}

/// A stuck eliminator with its reduced scrutinee put back.
#[inline(never)]
fn with_scrutinee(eliminator: &Term, scrut: Term) -> Term {
    match eliminator {
        Term::Elim {
            fam,
            level_args,
            params,
            motive,
            methods,
            indices,
            ..
        } => Term::Elim {
            fam: *fam,
            level_args: level_args.clone(),
            params: params.clone(),
            motive: motive.clone(),
            methods: methods.clone(),
            indices: indices.clone(),
            scrut: Box::new(scrut),
        },
        Term::QuotElim {
            motive,
            method,
            respect,
            ..
        } => Term::QuotElim {
            motive: motive.clone(),
            method: method.clone(),
            respect: respect.clone(),
            scrut: Box::new(scrut),
        },
        _ => scrut,
    }
}

/// Full normal form: whnf, then normalize the sub-terms (recursing under
/// binders). Used by the API surface and by tests; K1 conversion uses
/// [`convert`] (whnf + type-directed η), but `normalize` realises the
/// "reduce to normal form" half of `13 §6.2` for inspection.
pub fn normalize(env: &GlobalEnv, ctx: &Context, t: &Term) -> Term {
    normalize_with(env, ctx, t, None)
}

/// Inspection normal form that keeps selected type-level constant applications
/// folded when their weak-head unfolding is a variable-headed neutral, an
/// under-applied λ, or a stuck elimination. An unfolding headed by a type
/// former, inductive, constructor, or non-transparent (opaque or primitive)
/// constant is canonical and unfolds. The caller selects the constant
/// identities; the kernel still reduces them normally for checking and
/// conversion.
pub fn normalize_folding(
    env: &GlobalEnv,
    ctx: &Context,
    t: &Term,
    folds: &BTreeSet<GlobalId>,
) -> Term {
    normalize_with(env, ctx, t, Some(folds))
}

fn application_head(mut t: &Term) -> &Term {
    while let Term::App(f, _) = t {
        t = f;
    }
    t
}

/// The folded spine `normalize_folding` keeps for `t` with weak-head form `h`:
/// `Some((head, args))`, args in application order, exactly when `t` is headed
/// by a selected constant whose unfolding `h` is not canonical.
pub fn folded_application<'t>(
    t: &'t Term,
    h: &Term,
    folds: &BTreeSet<GlobalId>,
) -> Option<(&'t Term, Vec<&'t Term>)> {
    let head = application_head(t);
    if !matches!(head, Term::Const { id, .. } if folds.contains(id))
        || matches!(
            h,
            Term::Pi(..)
                | Term::Sigma(..)
                | Term::Type(_)
                | Term::Omega(_)
                | Term::Eq(..)
                | Term::Trunc(_)
                | Term::Quot(..)
        )
        || matches!(
            application_head(h),
            Term::IndFormer { .. } | Term::Constructor { .. } | Term::Const { .. }
        )
    {
        return None;
    }
    let mut args = Vec::new();
    let mut prefix = t;
    while let Term::App(f, a) = prefix {
        args.push(a.as_ref());
        prefix = f;
    }
    args.reverse();
    Some((head, args))
}

fn normalize_with(
    env: &GlobalEnv,
    ctx: &Context,
    t: &Term,
    folds: Option<&BTreeSet<GlobalId>>,
) -> Term {
    let h = whnf(env, ctx, t);
    if let Some(folds) = folds {
        if let Some((head, args)) = folded_application(t, &h, folds) {
            return args.into_iter().fold(head.clone(), |f, a| {
                Term::app(f, normalize_with(env, ctx, a, Some(folds)))
            });
        }
    }
    match &h {
        Term::Pi(a, b) => {
            let a_n = normalize_with(env, ctx, a, folds);
            let mut ctx2 = ctx.clone();
            ctx2.push((**a).clone());
            Term::pi(a_n, normalize_with(env, &ctx2, b, folds))
        }
        Term::Lam(a, body) => {
            let a_n = normalize_with(env, ctx, a, folds);
            let mut ctx2 = ctx.clone();
            ctx2.push((**a).clone());
            Term::lam(a_n, normalize_with(env, &ctx2, body, folds))
        }
        Term::Sigma(a, b) => {
            let a_n = normalize_with(env, ctx, a, folds);
            let mut ctx2 = ctx.clone();
            ctx2.push((**a).clone());
            Term::sigma(a_n, normalize_with(env, &ctx2, b, folds))
        }
        Term::Pair(a, b) => Term::pair(
            normalize_with(env, ctx, a, folds),
            normalize_with(env, ctx, b, folds),
        ),
        Term::App(f, a) => Term::app(
            normalize_with(env, ctx, f, folds),
            normalize_with(env, ctx, a, folds),
        ),
        Term::Proj1(p) => Term::proj1(normalize_with(env, ctx, p, folds)),
        Term::Proj2(p) => Term::proj2(normalize_with(env, ctx, p, folds)),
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
            params: params
                .iter()
                .map(|p| normalize_with(env, ctx, p, folds))
                .collect(),
            motive: Box::new(normalize_with(env, ctx, motive, folds)),
            methods: methods
                .iter()
                .map(|m| normalize_with(env, ctx, m, folds))
                .collect(),
            indices: indices
                .iter()
                .map(|i| normalize_with(env, ctx, i, folds))
                .collect(),
            scrut: Box::new(normalize_with(env, ctx, scrut, folds)),
        },
        Term::Eq(a, t, u) => Term::Eq(
            Box::new(normalize_with(env, ctx, a, folds)),
            Box::new(normalize_with(env, ctx, t, folds)),
            Box::new(normalize_with(env, ctx, u, folds)),
        ),
        Term::Cast(a, b, e, t) => Term::Cast(
            Box::new(normalize_with(env, ctx, a, folds)),
            Box::new(normalize_with(env, ctx, b, folds)),
            Box::new(normalize_with(env, ctx, e, folds)),
            Box::new(normalize_with(env, ctx, t, folds)),
        ),
        Term::J(m, d, e) => Term::J(
            Box::new(normalize_with(env, ctx, m, folds)),
            Box::new(normalize_with(env, ctx, d, folds)),
            Box::new(normalize_j_evidence(env, ctx, e, folds)),
        ),
        Term::Quot(a, r, e) => Term::Quot(
            Box::new(normalize_with(env, ctx, a, folds)),
            Box::new(normalize_with(env, ctx, r, folds)),
            Box::new(normalize_with(env, ctx, e, folds)),
        ),
        Term::QuotClass(t) => Term::QuotClass(Box::new(normalize_with(env, ctx, t, folds))),
        Term::Trunc(a) => Term::Trunc(Box::new(normalize_with(env, ctx, a, folds))),
        Term::TruncProj(t) => Term::TruncProj(Box::new(normalize_with(env, ctx, t, folds))),
        Term::Refl(t) => Term::Refl(Box::new(normalize_with(env, ctx, t, folds))),
        Term::QuotElim {
            motive,
            method,
            respect,
            scrut,
        } => Term::QuotElim {
            motive: Box::new(normalize_with(env, ctx, motive, folds)),
            method: Box::new(normalize_with(env, ctx, method, folds)),
            respect: Box::new(normalize_with(env, ctx, respect, folds)),
            scrut: Box::new(normalize_with(env, ctx, scrut, folds)),
        },
        Term::Let { ty: _, val, body } => {
            // let reduces to body[val/x] before normalizing (it is a redex).
            normalize_with(env, ctx, &subst0(body, val), folds)
        }
        Term::Ascript(t, _) => normalize_with(env, ctx, t, folds),
        Term::Absurd(motive, proof) => Term::Absurd(
            Box::new(normalize_with(env, ctx, motive, folds)),
            Box::new(normalize_with(env, ctx, proof, folds)),
        ),
        // Leaves and closed-ish nodes: no sub-terms to normalize (levels aside).
        Term::Type(_)
        | Term::Omega(_)
        | Term::Var(_)
        | Term::Const { .. }
        | Term::IndFormer { .. }
        | Term::Constructor { .. }
        | Term::IntLit(_) => h,
    }
}

/// J's recorded Eq evidence keeps its recording through normalization. The
/// recorded formation is authoritative for `j_endpoints`; reducing its Eq
/// head could expose a Pi or Sigma, and stripping it would leave a normal form
/// the checker cannot re-infer. Only the components are normalized, so the
/// recording stays convertible to the checked one and is re-checked on use.
fn normalize_j_evidence(
    env: &GlobalEnv,
    ctx: &Context,
    e: &Term,
    folds: Option<&BTreeSet<GlobalId>>,
) -> Term {
    if let Term::Ascript(inner, recorded) = e {
        if let Term::Eq(a, x, y) = crate::check::eq_formation_head(env, ctx, recorded) {
            return Term::Ascript(
                Box::new(normalize_with(env, ctx, inner, folds)),
                Box::new(Term::Eq(
                    Box::new(normalize_with(env, ctx, &a, folds)),
                    Box::new(normalize_with(env, ctx, &x, folds)),
                    Box::new(normalize_with(env, ctx, &y, folds)),
                )),
            );
        }
    }
    normalize_with(env, ctx, e, folds)
}

/// Is `ty` a proposition — `Γ ⊢ ty : Ω_ℓ` for some `ℓ` (`16 §1.1`)? This is the
/// guard for the Ω proof-irrelevance shortcut (`16 §8.2`): any two terms at a
/// proposition type are definitionally equal. Infallible — an ill-typed `ty` is
/// treated as "not a proposition" (conversion never crashes).
fn is_omega_type(env: &GlobalEnv, ctx: &Context, ty: &Term) -> bool {
    crate::check::infer(env, ctx, ty)
        .map(|t| matches!(&*whnf_ref(env, ctx, &t), Term::Omega(_)))
        .unwrap_or(false)
}

// ===== Path-local no-progress δ-origin ledger (recursive-head totality) =====
//
// At each structural edge, first weak-head reduce while deferring δ at the
// head (`17 §3.3`, §3.5). Equal transparent heads can compare their argument
// spines without unfolding. If congruence fails, or the heads differ, full δ
// is retried. An origin is recorded only if BOTH deferred heads are
// transparent and at least one belongs to a cycle in the transparent-body
// graph, including (c, c) for recursive c. A recurring soft origin can be
// discharged only by ι; a recurring hard one refuses when its SCT-decreasing
// arguments mention a fresh binder, regardless of ι. This never concludes
// equality from a cyclic hypothesis. Each edge either descends on a subterm of
// deferred-whnf inputs or retries δ. Pure non-recursive δ terminates down
// the condensation DAG: if a non-recursive g recurred indefinitely by
// regeneration from recursive f, then g reaches f and f reaches g,
// contradicting g's non-recursiveness. Finite constant pairs force some
// origin to recur infinitely. If it stays soft, each lap needs a fresh ι.
// Without an
// intervening structural descent into a stuck eliminator, a recursive call
// can then be reached only at the whnf head or in an executed ι method on a
// real constructor. Infinitely many such soft discharges form an infinite
// executed call trace of an SCT-admitted recursive group; SCT rules that out.
// Nested δ is committed only by an executed consumer, so a symbolic recursive
// call under a stuck eliminator still reaches the ledger at its Const head.
//
// A hard origin may recur when no SCT-decreasing argument mentions a binder
// introduced after that origin. Suppose an infinite chain did so: infinitely
// many meetings of one recursive head give an idempotent SCT loop with a
// strictly decreasing parameter i. Its position belongs to D(g), the union
// of strict diagonals measured at admission. A decrease obtained through a
// stuck destructuring introduces a method binder after the origin and would
// refuse. Thus every decrease must come from executed ι on a finite term;
// infinitely many such decreases are impossible. Requiring every position in
// D(g) to be non-symbolic suffices without guessing which loop supplies i.
//
// Governing spec: `17 §3.3` step (5) and `17 §3.5` require head-δ deferral
// before congruence; the distinct-identity boundary also forbids unbounded
// cross-identity symbolic retries. SCT (`17 §4`) certifies each admitted
// recursive group, not a lock-step comparison of different groups. The
// black-box twin is `conformance/kernel/conversion/seed-conversion.md`,
// `delta-distinct-recursive-heads-stuck` (durable invariant).

/// A canonical unordered pair of transparent-`Const` GlobalIds (possibly
/// equal) at a δ retry; the origin of a structural conversion edge.
type ConstPair = (GlobalId, GlobalId);

/// A recorded δ-origin. Hard entries have passed into a stuck eliminator's
/// components; a later ι cannot witness descent for a symbolic call.
/// The entry depth identifies binders introduced since this particular retry.
#[derive(Clone, Copy, PartialEq, Eq)]
struct DeltaPathEntry {
    pair: ConstPair,
    hard: bool,
    depth: usize,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum RetryFact {
    Converted,
    Failed,
}

/// A decided original spine pair, visible only to its owner's δ retry and
/// that retry's descendants. Every context carrying this memo is the original
/// context or extends it by push, never by popping or replacing a binder.
/// A hit has the memo-free verdict: its ledger path is identical, and weakening
/// by k new binders preserves conversion of a pair not mentioning them. Every
/// entry of the identical recorded path has depth ≤ the recording depth; its
/// `fresh = ctx.len() - entry.depth` grows by k while free indices
/// shift by k, preserving `mentions_var_below` and `checked_sub`; SCT positions,
/// arity, transparency, and δ origins depend only on the environment, and new
/// entries inside the subcomputation shift uniformly. By induction, memoized
/// conversion agrees with memo-free conversion. Changed paths (recursive-head
/// pushes, ι discharges, hardening) are decided afresh, not claimed linear.
/// A lookup walks the retry's chain and compares terms, so wall time on deep
/// alias towers is quadratic (measured K16 1.8ms, K32 7.6ms on 0b3c6b571)
/// while the structural work the AC-1 pins bound is linear.
struct RetryMemo<'a> {
    depth: usize,
    fact: RetryFact,
    closed: bool,
    left: &'a Term,
    right: &'a Term,
    path: &'a [DeltaPathEntry],
    next: Option<RetryMemoNext<'a>>,
}

// Earlier retries are borrowed; this retry owns its newly recorded chain.
enum RetryMemoNext<'a> {
    Earlier(&'a RetryMemo<'a>),
    ThisRetry(Box<RetryMemo<'a>>),
}

impl<'a> RetryMemoNext<'a> {
    fn as_memo(&self) -> &RetryMemo<'a> {
        match self {
            Self::Earlier(memo) => memo,
            Self::ThisRetry(memo) => memo,
        }
    }
}

fn retry_memo_verdict(
    memo: Option<&RetryMemo<'_>>,
    ctx: &Context,
    path: &[DeltaPathEntry],
    a: &Term,
    b: &Term,
) -> Option<bool> {
    let mut current = memo;
    while let Some(entry) = current {
        if entry.path == path {
            if let Some(k) = ctx.len().checked_sub(entry.depth) {
                let hit = match (entry.fact, k) {
                    // Preserve the existing same-depth failed-pair symmetry.
                    (RetryFact::Failed, 0) => {
                        (entry.left == a && entry.right == b)
                            || (entry.left == b && entry.right == a)
                    }
                    (_, 0) => entry.left == a && entry.right == b,
                    _ if entry.closed => entry.left == a && entry.right == b,
                    _ => *a == weaken(entry.left, k as i64) && *b == weaken(entry.right, k as i64),
                };
                if hit {
                    return Some(entry.fact == RetryFact::Converted);
                }
            }
        }
        current = entry.next.as_ref().map(RetryMemoNext::as_memo);
    }
    None
}

fn retry_pair_is_closed(left: &Term, right: &Term) -> bool {
    !mentions_var_below(left, usize::MAX) && !mentions_var_below(right, usize::MAX)
}

/// Whether an argument mentions one of the `fresh` innermost context binders.
/// Variables bound inside the argument are not context variables: traverse
/// each Pi/Sigma/Lam/Let binder with its own de Bruijn depth.
fn mentions_var_below(term: &Term, fresh: usize) -> bool {
    let mut pending = vec![(term, 0)];
    while let Some((term, local)) = pending.pop() {
        match term {
            Term::Var(i) if *i >= local && *i - local < fresh => return true,
            Term::Pi(domain, body) | Term::Lam(domain, body) | Term::Sigma(domain, body) => {
                pending.push((domain, local));
                pending.push((body, local + 1));
            }
            Term::Let { ty, val, body } => {
                pending.push((ty, local));
                pending.push((val, local));
                pending.push((body, local + 1));
            }
            _ => pending.extend(term.children().into_iter().map(|child| (child, local))),
        }
    }
    false
}

/// Only the parameter positions whose strict diagonals SCT actually checked
/// can justify refusal. The heads/spines are already peeled on the deferred
/// plane; a partial application at a decreasing position is fail-closed.
fn symbolic_since(
    env: &GlobalEnv,
    ctx: &Context,
    left: (&Term, &[&Term]),
    right: (&Term, &[&Term]),
    entry_depth: usize,
) -> bool {
    let Some(fresh) = ctx.len().checked_sub(entry_depth) else {
        return true;
    };
    [left, right].iter().any(|(head, args)| {
        let Term::Const { id, .. } = head else {
            return false;
        };
        if !env.is_recursive_transparent(*id) {
            return false;
        }
        let needs_check = |position: usize| {
            args.get(position)
                .is_none_or(|arg| mentions_var_below(arg, fresh))
        };
        match env.sct_decreasing_positions(*id) {
            Some(positions) if !positions.is_empty() => positions.iter().copied().any(needs_check),
            // Raw transparent installs did not pass SCT. An empty D on a
            // now-cyclic member is likewise no certificate for that cycle.
            // Check every declared position, refusing even the zero-arity
            // case where an unchecked δ-cycle offers no argument to inspect.
            _ => match crate::sct::declared_arity(env, *id) {
                Ok(0) | Err(_) => true,
                Ok(arity) => (0..arity).any(needs_check),
            },
        }
    })
}

/// Canonicalise so `(x, y)` and `(y, x)` denote the same δ-origin.
fn canonical_pair(x: GlobalId, y: GlobalId) -> ConstPair {
    if x <= y {
        (x, y)
    } else {
        (y, x)
    }
}

/// The deferred-whnf δ-origin of a structural retry: `Some((min, max))`
/// iff both sides are applications (possibly nullary) headed by transparent
/// constants and at least one head lies on a transparent-body cycle. Equal
/// recursive heads are included when their spine comparison failed. A pair
/// of non-recursive heads (or any opaque head) has no δ-retry origin.
fn is_transparent(env: &GlobalEnv, id: GlobalId) -> bool {
    matches!(env.lookup(id), Some(crate::env::Decl::Transparent { .. }))
}

fn delta_origin_pair(env: &GlobalEnv, a: &Term, b: &Term) -> Option<ConstPair> {
    let (ha, _) = app_spine(a);
    let (hb, _) = app_spine(b);
    match (ha, hb) {
        (Term::Const { id: ia, .. }, Term::Const { id: ib, .. })
            if is_transparent(env, *ia)
                && is_transparent(env, *ib)
                && (env.is_recursive_transparent(*ia) || env.is_recursive_transparent(*ib)) =>
        {
            Some(canonical_pair(*ia, *ib))
        }
        _ => None,
    }
}

/// Test-only observation of the δ-ledger events — a reached δ unfold (the
/// causal count, at the `unfold_const` edge), deferred-head retry capture, a
/// successful ι-reduction, and a refusal. Compiled to nothing outside
/// `cfg(test)`, so the production conversion path carries zero instrumentation.
#[cfg(test)]
mod delta_probe {
    use std::cell::Cell;
    thread_local! {
        static UNFOLDS: Cell<u64> = const { Cell::new(0) };
        static CAPTURES: Cell<u64> = const { Cell::new(0) };
        static IOTAS: Cell<u64> = const { Cell::new(0) };
        static REFUSALS: Cell<u64> = const { Cell::new(0) };
        static HARD_CONTINUES: Cell<u64> = const { Cell::new(0) };
        static REDUCER_ENTRIES: Cell<u64> = const { Cell::new(0) };
        static STRUCT_ENTRIES: Cell<u64> = const { Cell::new(0) };
        static TRACKED_HEAD: Cell<Option<super::GlobalId>> = const { Cell::new(None) };
        static TRACKED_HEAD_NONEMPTY: Cell<u64> = const { Cell::new(0) };
        static TRACKED_HEAD_HARD: Cell<u64> = const { Cell::new(0) };
        static ASSERT_DEFERRED_FIXED_POINTS: Cell<bool> = const { Cell::new(true) };
        static CHECKING_DEFERRED_FIXED_POINT: Cell<bool> = const { Cell::new(false) };
    }
    pub(super) fn reset() {
        UNFOLDS.with(|c| c.set(0));
        CAPTURES.with(|c| c.set(0));
        IOTAS.with(|c| c.set(0));
        REFUSALS.with(|c| c.set(0));
        HARD_CONTINUES.with(|c| c.set(0));
        REDUCER_ENTRIES.with(|c| c.set(0));
        STRUCT_ENTRIES.with(|c| c.set(0));
        TRACKED_HEAD.with(|c| c.set(None));
        TRACKED_HEAD_NONEMPTY.with(|c| c.set(0));
        TRACKED_HEAD_HARD.with(|c| c.set(0));
    }
    pub(super) fn bump_reducer_entry() {
        REDUCER_ENTRIES.with(|c| c.set(c.get() + 1));
    }
    pub(super) fn reducer_entries() -> u64 {
        REDUCER_ENTRIES.with(|c| c.get())
    }
    pub(super) fn bump_struct_entry() {
        STRUCT_ENTRIES.with(|c| c.set(c.get() + 1));
    }
    pub(super) fn struct_entries() -> u64 {
        STRUCT_ENTRIES.with(|c| c.get())
    }
    pub(super) fn track_head(id: super::GlobalId) {
        TRACKED_HEAD.with(|c| c.set(Some(id)));
    }
    pub(super) fn tracked_head() -> Option<super::GlobalId> {
        TRACKED_HEAD.with(|c| c.get())
    }
    pub(super) fn bump_tracked_head_nonempty() {
        TRACKED_HEAD_NONEMPTY.with(|c| c.set(c.get() + 1));
    }
    pub(super) fn tracked_head_nonempty() -> u64 {
        TRACKED_HEAD_NONEMPTY.with(|c| c.get())
    }
    pub(super) fn bump_tracked_head_hard() {
        TRACKED_HEAD_HARD.with(|c| c.set(c.get() + 1));
    }
    pub(super) fn tracked_head_hard() -> u64 {
        TRACKED_HEAD_HARD.with(|c| c.get())
    }
    pub(super) fn bump_unfold() {
        UNFOLDS.with(|c| c.set(c.get() + 1));
    }
    pub(super) fn bump_capture() {
        CAPTURES.with(|c| c.set(c.get() + 1));
    }
    pub(super) fn bump_iota() {
        IOTAS.with(|c| c.set(c.get() + 1));
    }
    pub(super) fn bump_refusal() {
        REFUSALS.with(|c| c.set(c.get() + 1));
    }
    pub(super) fn bump_hard_continue() {
        HARD_CONTINUES.with(|c| c.set(c.get() + 1));
    }
    pub(super) fn unfolds() -> u64 {
        UNFOLDS.with(|c| c.get())
    }
    pub(super) fn captures() -> u64 {
        CAPTURES.with(|c| c.get())
    }
    pub(super) fn iotas() -> u64 {
        IOTAS.with(|c| c.get())
    }
    pub(super) fn refusals() -> u64 {
        REFUSALS.with(|c| c.get())
    }
    pub(super) fn hard_continues() -> u64 {
        HARD_CONTINUES.with(|c| c.get())
    }
    pub(super) fn deferred_fixed_point_assertions_enabled() -> bool {
        ASSERT_DEFERRED_FIXED_POINTS.with(|c| c.get())
    }
    pub(super) struct DeferredFixedPointAssertionsGuard(bool);
    impl DeferredFixedPointAssertionsGuard {
        pub(super) fn suppress() -> Self {
            let previous = ASSERT_DEFERRED_FIXED_POINTS.with(|c| c.replace(false));
            Self(previous)
        }
    }
    impl Drop for DeferredFixedPointAssertionsGuard {
        fn drop(&mut self) {
            ASSERT_DEFERRED_FIXED_POINTS.with(|c| c.set(self.0));
        }
    }
    pub(super) struct DeferredFixedPointCheckGuard;
    pub(super) fn begin_deferred_fixed_point_check() -> Option<DeferredFixedPointCheckGuard> {
        CHECKING_DEFERRED_FIXED_POINT.with(|c| {
            if c.get() {
                None
            } else {
                c.set(true);
                Some(DeferredFixedPointCheckGuard)
            }
        })
    }
    impl Drop for DeferredFixedPointCheckGuard {
        fn drop(&mut self) {
            CHECKING_DEFERRED_FIXED_POINT.with(|c| c.set(false));
        }
    }
}

#[cfg(test)]
#[inline]
fn probe_reducer_entry() {
    delta_probe::bump_reducer_entry();
}
#[cfg(not(test))]
#[inline(always)]
fn probe_reducer_entry() {}

#[cfg(test)]
#[inline]
fn probe_struct_entry(path: &[DeltaPathEntry], a: &Term, b: &Term) {
    delta_probe::bump_struct_entry();
    if !path.is_empty() {
        if let Some(tracked) = delta_probe::tracked_head() {
            let (ha, _) = peel_app(a);
            let (hb, _) = peel_app(b);
            if matches!((&ha, &hb),
                (Term::Const { id: ia, .. }, Term::Const { id: ib, .. })
                if *ia == tracked && *ib == tracked)
            {
                delta_probe::bump_tracked_head_nonempty();
                if path.iter().all(|entry| entry.hard) {
                    delta_probe::bump_tracked_head_hard();
                }
            }
        }
    }
}
#[cfg(not(test))]
#[inline(always)]
fn probe_struct_entry(_path: &[DeltaPathEntry], _a: &Term, _b: &Term) {}

#[cfg(test)]
#[inline]
fn probe_unfold() {
    delta_probe::bump_unfold();
}
#[cfg(not(test))]
#[inline(always)]
fn probe_unfold() {}

#[cfg(test)]
#[inline]
fn probe_capture() {
    delta_probe::bump_capture();
}
#[cfg(not(test))]
#[inline(always)]
fn probe_capture() {}

#[cfg(test)]
#[inline]
fn probe_iota() {
    delta_probe::bump_iota();
}
#[cfg(not(test))]
#[inline(always)]
fn probe_iota() {}

#[cfg(test)]
#[inline]
fn probe_refusal() {
    delta_probe::bump_refusal();
}
#[cfg(not(test))]
#[inline(always)]
fn probe_refusal() {}

#[cfg(test)]
#[inline]
fn probe_hard_continue() {
    delta_probe::bump_hard_continue();
}
#[cfg(not(test))]
#[inline(always)]
fn probe_hard_continue() {}

/// Definitional equality `Γ ⊢ a ≡ b : A` for the K1 fragment (`13 §6.2`):
/// α (de Bruijn syntactic identity), then type-directed η (Π-η, Σ-η) when the
/// type is a Π/Σ, else structural congruence with whnf. This is the **K2c
/// extension seam** — K2c replaces this body with lazy-WHNF NbE without
/// changing the signature (`13 §6.3`). K2 adds the Ω-PI shortcut (`16 §8.2`).
///
/// The path-local no-progress δ-origin ledger (empty here at the public entry)
/// is threaded through the private recursion to bound no-progress δ retries;
/// see [`conv_struct_path`].
pub fn convert(env: &GlobalEnv, ctx: &Context, ty: &Term, a: &Term, b: &Term) -> bool {
    convert_path(env, ctx, ty, a, b, &[], None)
}

/// [`convert`] with the δ-origin ledger threaded in. Only the private recursion
/// carries `path`; the public entry starts it empty.
fn convert_path(
    env: &GlobalEnv,
    ctx: &Context,
    ty: &Term,
    a: &Term,
    b: &Term,
    path: &[DeltaPathEntry],
    memo: Option<&RetryMemo<'_>>,
) -> bool {
    if a == b {
        return true; // α: syntactic identity under de Bruijn (`13 §6.2` step 1)
    }
    // Ω proof-irrelevance shortcut (`16 §8.2`): if `ty : Ω`, any two terms are
    // definitionally equal — a constant-time "yes" without inspecting contents.
    // This is what makes `Eq : Ω` (and the whole logic) proof-irrelevant, and
    // lets conversion skip propositional arguments.
    if is_omega_type(env, ctx, ty) {
        return true;
    }
    let ty_w = whnf_ref(env, ctx, ty);
    match &*ty_w {
        Term::Pi(dom, cod) => {
            // Π-η (`13 §6.2` step 3): compare `f x` and `g x` at the codomain,
            // for a fresh `x : dom` (`f ≡ λx. f x`). The ledger threads through
            // η so a pair seen above η is still remembered below it.
            let a_w = whnf_ref(env, ctx, a);
            let b_w = whnf_ref(env, ctx, b);
            let a_ext = weaken(&a_w, 1);
            let b_ext = weaken(&b_w, 1);
            let lhs = Term::app(a_ext, Term::var(0));
            let rhs = Term::app(b_ext, Term::var(0));
            let mut ctx2 = ctx.clone();
            ctx2.push((**dom).clone());
            convert_path(env, &ctx2, cod, &lhs, &rhs, path, memo)
        }
        Term::Sigma(dom, cod) => {
            // Σ-η (`13 §6.2` step 3): compare both projections.
            let a_w = whnf_ref(env, ctx, a);
            let b_w = whnf_ref(env, ctx, b);
            let a1 = whnf_owned(env, ctx, Term::proj1(a_w.clone().into_owned()));
            let b1 = whnf_owned(env, ctx, Term::proj1(b_w.clone().into_owned()));
            if !convert_path(env, ctx, dom, &a1, &b1, path, memo) {
                return false;
            }
            let cod_a1 = subst0(cod, &a1); // B[a1/x]
            let a2 = whnf_owned(env, ctx, Term::proj2(a_w.into_owned()));
            let b2 = whnf_owned(env, ctx, Term::proj2(b_w.into_owned()));
            convert_path(env, ctx, &cod_a1, &a2, &b2, path, memo)
        }
        _ => {
            // (4) Unit-η (`17 §2`): any two values of the registered `Unit`
            // are equal. No other `data` family has η (`14 §4`), so this is
            // keyed on the registered identity, never on constructor shape.
            let (ty_head, _ty_args) = app_spine(&ty_w);
            if let Term::IndFormer { id, .. } = ty_head {
                if env.unit_type() == Some(*id) {
                    return true;
                }
            }
            conv_struct_path_memo(env, ctx, a, b, path, memo)
        }
    }
}

/// Definitional equality of two **types** `Γ ⊢ A ≡ B type` (`13 §6.2` for
/// type expressions). Types do not take η (η is for values at Π/Σ types), so
/// this is whnf + structural congruence. Used for domain matching, ascription,
/// and the mode-switch `A ≡ A'` between the expected and inferred types.
pub fn convert_type(env: &GlobalEnv, ctx: &Context, a: &Term, b: &Term) -> bool {
    conv_struct_path(env, ctx, a, b, &[])
}

/// Type conversion for operands already at deferred-head fixed points.
/// `cast_reduce` receives its endpoint operands after the caller's WHNF step.
pub(crate) fn convert_type_deferred_operands(
    env: &GlobalEnv,
    ctx: &Context,
    a_w: &Term,
    b_w: &Term,
) -> bool {
    probe_struct_entry(&[], a_w, b_w);
    a_w == b_w
        || conv_struct_deferred(
            env,
            ctx,
            a_w,
            WhnfProgress::default(),
            b_w,
            WhnfProgress::default(),
            &[],
            None,
        )
}

/// Structural congruence (no type-directed η): whnf both sides, then compare
/// structurally, recursing. Used when the type is not Π/Σ (`13 §6.2` step 4
/// and the congruence closure).
///
/// `path` is the path-local no-progress δ-origin ledger. Reduce both sides
/// with head δ deferred first. Compare same transparent heads by congruence;
/// otherwise retry full δ if a head is transparent, and record the pair of
/// deferred transparent heads only if at least one is recursive. Head
/// ι-progress discharges a recurring soft pair; a recurring hard pair
/// refuses when an SCT-decreasing argument uses a fresh binder. A hard entry
/// otherwise remains hard across its full δ retry; fresh entries start soft.
fn conv_struct_path(
    env: &GlobalEnv,
    ctx: &Context,
    a: &Term,
    b: &Term,
    path: &[DeltaPathEntry],
) -> bool {
    conv_struct_path_memo(env, ctx, a, b, path, None)
}

fn conv_struct_path_memo(
    env: &GlobalEnv,
    ctx: &Context,
    a: &Term,
    b: &Term,
    path: &[DeltaPathEntry],
    memo: Option<&RetryMemo<'_>>,
) -> bool {
    probe_struct_entry(path, a, b);
    // Syntactic-identity fast path (pre-δ, `13 §6.2` step 1): identical
    // de Bruijn terms are convertible with no reduction and no ledger touch.
    if a == b {
        return true;
    }
    if let Some(verdict) = retry_memo_verdict(memo, ctx, path, a, b) {
        return verdict;
    }

    let (a_deferred, ad) = whnf_defer_head_delta_ref(env, ctx, a);
    let (b_deferred, bd) = whnf_defer_head_delta_ref(env, ctx, b);
    conv_struct_deferred(env, ctx, &a_deferred, ad, &b_deferred, bd, path, memo)
}

/// Structural conversion after deferred-head reduction. A caller that already
/// holds deferred fixed points may enter with default progress and avoid doing
/// that reduction again.
fn conv_struct_deferred(
    env: &GlobalEnv,
    ctx: &Context,
    a_deferred: &Term,
    ad: WhnfProgress,
    b_deferred: &Term,
    bd: WhnfProgress,
    path: &[DeltaPathEntry],
    memo: Option<&RetryMemo<'_>>,
) -> bool {
    #[cfg(test)]
    {
        debug_assert_deferred_fixed_point(env, ctx, a_deferred, ad);
        debug_assert_deferred_fixed_point(env, ctx, b_deferred, bd);
    }
    if a_deferred == b_deferred {
        return true;
    }
    if let Some(verdict) = retry_memo_verdict(memo, ctx, path, a_deferred, b_deferred) {
        return verdict;
    }

    // Head identity is observed AFTER β/let/ascription reduction. A head
    // hidden under β in the source is just as eligible for spine congruence
    // as one visible before weak-head reduction. A failed spine comparison
    // falls through to δ retry (e.g. a constant ignoring that argument).
    let (ha, args_a) = app_spine(a_deferred);
    let (hb, args_b) = app_spine(b_deferred);
    let mut failed_spine = None;
    let mut converted_spine = Vec::new();
    if let (
        Term::Const {
            id: ia,
            level_args: la,
        },
        Term::Const {
            id: ib,
            level_args: lb,
        },
    ) = (ha, hb)
    {
        if ia == ib
            && is_transparent(env, *ia)
            && level_args_eq(la, lb)
            && args_a.len() == args_b.len()
        {
            let mut mismatch = None;
            for (&x, &y) in args_a.iter().zip(&args_b) {
                if !conv_struct_path_memo(env, ctx, x, y, path, memo) {
                    mismatch = Some((x, y));
                    break;
                }
                converted_spine.push((x, y));
            }
            if mismatch.is_none() {
                return true;
            }
            failed_spine = mismatch;
        }
    }

    // The ledger's origin belongs to the deferred plane, which reveals a
    // transparent head even if β hid it in the original terms. A recursive
    // same-head retry is recorded too: it can recur one binder deeper.
    let transparent_head = |head: &Term| match head {
        Term::Const { id, .. } => is_transparent(env, *id),
        _ => false,
    };
    let retry = transparent_head(ha) || transparent_head(hb);
    // Only decided pairs precede the mismatch. They belong to this node's δ
    // retry, not to the original spine's other arguments or sibling callers.
    let retry_entries = if retry {
        failed_spine.map(|(left, right)| {
            let mut next = memo.map(RetryMemoNext::Earlier);
            for (x, y) in converted_spine {
                next = Some(RetryMemoNext::ThisRetry(Box::new(RetryMemo {
                    depth: ctx.len(),
                    fact: RetryFact::Converted,
                    closed: retry_pair_is_closed(x, y),
                    left: x,
                    right: y,
                    path,
                    next,
                })));
            }
            RetryMemo {
                depth: ctx.len(),
                fact: RetryFact::Failed,
                closed: retry_pair_is_closed(left, right),
                left,
                right,
                path,
                next,
            }
        })
    } else {
        None
    };
    let retry_memo = retry_entries.as_ref().or(memo);
    let origin = if retry {
        delta_origin_pair(env, a_deferred, b_deferred)
    } else {
        None
    };
    if origin.is_some() {
        probe_capture();
    }
    let (a, ap) = if retry {
        whnf_progress_for_conversion_ref(env, ctx, a_deferred)
    } else {
        (Cow::Borrowed(a_deferred), WhnfProgress::default())
    };
    let (b, bp) = if retry {
        whnf_progress_for_conversion_ref(env, ctx, b_deferred)
    } else {
        (Cow::Borrowed(b_deferred), WhnfProgress::default())
    };
    let iota_progress = ad.iota || bd.iota || ap.iota || bp.iota;

    if a == b {
        return true;
    }

    // The ledger the structural descendants inherit. A first sighting is
    // recorded even if the current whnf happened to do ι: only a later ι may
    // discharge a *previously recorded* soft entry. A hard entry is never
    // discharged, and both α checks above precede every refusal.
    let hard_entry = origin.and_then(|p| path.iter().find(|entry| entry.pair == p && entry.hard));
    let child_storage: Vec<DeltaPathEntry>;
    let child_path: &[DeltaPathEntry] = match origin {
        Some(_)
            if hard_entry.is_some_and(|entry| {
                symbolic_since(env, ctx, (ha, &args_a), (hb, &args_b), entry.depth)
            }) =>
        {
            probe_refusal();
            return false;
        }
        // Do not enter the soft ι arm: even a closed-argument recurrence
        // remains hard for every descendant of this path.
        Some(_) if hard_entry.is_some() => {
            probe_hard_continue();
            path
        }
        Some(p) if !path.iter().any(|entry| entry.pair == p) => {
            child_storage = {
                let mut v = path.to_vec();
                v.push(DeltaPathEntry {
                    pair: p,
                    hard: false,
                    depth: ctx.len(),
                });
                v
            };
            &child_storage
        }
        Some(p) if iota_progress => {
            child_storage = path
                .iter()
                .copied()
                .filter(|entry| entry.pair != p)
                .collect();
            &child_storage
        }
        Some(_) => {
            probe_refusal();
            return false;
        }
        None => path,
    };

    // Only a structural match on a whnf-stuck eliminator descends into its
    // components. Canonical forms, binders, neutral App spines and Ascript do
    // not harden. J has no structural congruence arm: stuck J already refuses.
    let hard_storage: Vec<DeltaPathEntry>;
    let child_path: &[DeltaPathEntry] = if !child_path.is_empty()
        && matches!(
            (&*a, &*b),
            (Term::Elim { .. }, Term::Elim { .. })
                | (Term::QuotElim { .. }, Term::QuotElim { .. })
                | (Term::Proj1(_), Term::Proj1(_))
                | (Term::Proj2(_), Term::Proj2(_))
                | (Term::TruncProj(_), Term::TruncProj(_))
                | (Term::Cast(_, _, _, _), Term::Cast(_, _, _, _))
                | (Term::Absurd(_, _), Term::Absurd(_, _))
        ) {
        hard_storage = child_path
            .iter()
            .map(|entry| DeltaPathEntry {
                pair: entry.pair,
                hard: true,
                depth: entry.depth,
            })
            .collect();
        &hard_storage
    } else {
        child_path
    };

    match (&*a, &*b) {
        (Term::Type(l1), Term::Type(l2)) => level_eq(l1, l2),
        // Proposition-universe congruence (`17 §3.3`, §3.6), deliberately
        // distinct from proof irrelevance: these are two universe terms, not
        // two proofs at one proposition. Their levels must be equivalent.
        (Term::Omega(l1), Term::Omega(l2)) => level_eq(l1, l2),
        (Term::Var(i), Term::Var(j)) => i == j,
        (
            Term::Const {
                id: id1,
                level_args: la1,
            },
            Term::Const {
                id: id2,
                level_args: la2,
            },
        ) => id1 == id2 && level_args_eq(la1, la2),
        (
            Term::IndFormer {
                id: id1,
                level_args: la1,
            },
            Term::IndFormer {
                id: id2,
                level_args: la2,
            },
        ) => id1 == id2 && level_args_eq(la1, la2),
        (
            Term::Constructor {
                id: id1,
                level_args: la1,
            },
            Term::Constructor {
                id: id2,
                level_args: la2,
            },
        ) => id1 == id2 && level_args_eq(la1, la2),
        (Term::Pi(a1, b1), Term::Pi(a2, b2)) => {
            conv_struct_path_memo(env, ctx, a1, a2, child_path, retry_memo) && {
                let mut c = ctx.clone();
                c.push((**a1).clone());
                conv_struct_path_memo(env, &c, b1, b2, child_path, retry_memo)
            }
        }
        (Term::Lam(a1, t1), Term::Lam(a2, t2)) => {
            conv_struct_path_memo(env, ctx, a1, a2, child_path, retry_memo) && {
                let mut c = ctx.clone();
                c.push((**a1).clone());
                conv_struct_path_memo(env, &c, t1, t2, child_path, retry_memo)
            }
        }
        (Term::Sigma(a1, b1), Term::Sigma(a2, b2)) => {
            conv_struct_path_memo(env, ctx, a1, a2, child_path, retry_memo) && {
                let mut c = ctx.clone();
                c.push((**a1).clone());
                conv_struct_path_memo(env, &c, b1, b2, child_path, retry_memo)
            }
        }
        (Term::Pair(a1, b1), Term::Pair(a2, b2)) => {
            conv_struct_path_memo(env, ctx, a1, a2, child_path, retry_memo)
                && conv_struct_path_memo(env, ctx, b1, b2, child_path, retry_memo)
        }
        (Term::App(f1, a1), Term::App(f2, a2)) => {
            if !conv_struct_path_memo(env, ctx, f1, f2, child_path, retry_memo) {
                return false;
            }
            // Propositional-argument skip (`16 §8.2`): compare the argument at
            // the function's domain type via [`convert`], so an Ω-typed
            // argument is skipped (Ω-PI) and a Π/Σ-typed argument gets η. Falls
            // back to structural congruence if the function's type can't be
            // inferred (then this matches the K1 behaviour exactly).
            if let Ok(tf) = crate::check::infer(env, ctx, f1) {
                let tf_w = whnf_ref(env, ctx, &tf);
                if let Term::Pi(dom, _cod) = &*tf_w {
                    return convert_path(env, ctx, dom, a1, a2, child_path, retry_memo);
                }
            }
            conv_struct_path_memo(env, ctx, a1, a2, child_path, retry_memo)
        }
        (Term::Proj1(p1), Term::Proj1(p2)) => {
            conv_struct_path_memo(env, ctx, p1, p2, child_path, retry_memo)
        }
        (Term::Proj2(p1), Term::Proj2(p2)) => {
            conv_struct_path_memo(env, ctx, p1, p2, child_path, retry_memo)
        }
        // Neutral Cast congruence (`16 §3.1`, §8.2): the equality proof is
        // always at `Eq (Type l) A B : Ω`, so this position needs no inferred
        // type. The enclosing conversion is called only on well-typed terms;
        // source, target and value remain structurally significant.
        (Term::Cast(a1, b1, _e1, t1), Term::Cast(a2, b2, _e2, t2)) => {
            conv_struct_deferred(
                env,
                ctx,
                a1,
                WhnfProgress::default(),
                a2,
                WhnfProgress::default(),
                child_path,
                retry_memo,
            ) && conv_struct_deferred(
                env,
                ctx,
                b1,
                WhnfProgress::default(),
                b2,
                WhnfProgress::default(),
                child_path,
                retry_memo,
            ) && conv_struct_path_memo(env, ctx, t1, t2, child_path, retry_memo)
        }
        // Quotient congruence (`16 §5`, `17 §3.3`): quotient types compare
        // their carriers and relations structurally. Class introductions
        // compare only their representatives; relation-respect is an
        // elimination-time obligation, never an extra equality premise here.
        (Term::Quot(a1, r1, _e1), Term::Quot(a2, r2, _e2)) => {
            conv_struct_path_memo(env, ctx, a1, a2, child_path, retry_memo)
                && conv_struct_path_memo(env, ctx, r1, r2, child_path, retry_memo)
        }
        (Term::QuotClass(t1), Term::QuotClass(t2)) => {
            conv_struct_path_memo(env, ctx, t1, t2, child_path, retry_memo)
        }
        // A neutral quotient eliminator is congruent exactly when its four
        // fields are (`16 §5`, `17 §3.3`). `respect` remains structural rather
        // than proof-irrelevance-skipped for the same reason as Cast's `e`.
        (
            Term::QuotElim {
                motive: m1,
                method: f1,
                respect: r1,
                scrut: s1,
            },
            Term::QuotElim {
                motive: m2,
                method: f2,
                respect: r2,
                scrut: s2,
            },
        ) => {
            conv_struct_path_memo(env, ctx, m1, m2, child_path, retry_memo)
                && conv_struct_path_memo(env, ctx, f1, f2, child_path, retry_memo)
                && conv_struct_path_memo(env, ctx, r1, r2, child_path, retry_memo)
                && conv_struct_path_memo(env, ctx, s1, s2, child_path, retry_memo)
        }
        // Truncation congruence (`16 §6`): the former compares its underlying
        // type, and `|a|` compares its sole introduction operand.
        (Term::Trunc(a1), Term::Trunc(a2)) => {
            conv_struct_path_memo(env, ctx, a1, a2, child_path, retry_memo)
        }
        (Term::TruncProj(t1), Term::TruncProj(t2)) => {
            conv_struct_path_memo(env, ctx, t1, t2, child_path, retry_memo)
        }
        (
            Term::Elim {
                fam: f1,
                level_args: la1,
                params: p1,
                motive: m1,
                methods: ms1,
                indices: ix1,
                scrut: s1,
            },
            Term::Elim {
                fam: f2,
                level_args: la2,
                params: p2,
                motive: m2,
                methods: ms2,
                indices: ix2,
                scrut: s2,
            },
        ) => {
            f1 == f2
                && level_args_eq(la1, la2)
                && p1.len() == p2.len()
                && p1
                    .iter()
                    .zip(p2)
                    .all(|(x, y)| conv_struct_path_memo(env, ctx, x, y, child_path, retry_memo))
                && conv_struct_path_memo(env, ctx, m1, m2, child_path, retry_memo)
                && ms1.len() == ms2.len()
                && ms1
                    .iter()
                    .zip(ms2)
                    .all(|(x, y)| conv_struct_path_memo(env, ctx, x, y, child_path, retry_memo))
                && ix1.len() == ix2.len()
                && ix1
                    .iter()
                    .zip(ix2)
                    .all(|(x, y)| conv_struct_path_memo(env, ctx, x, y, child_path, retry_memo))
                && conv_struct_path_memo(env, ctx, s1, s2, child_path, retry_memo)
        }
        (Term::Ascript(t1, _), x) => conv_struct_path_memo(env, ctx, t1, x, child_path, retry_memo),
        (x, Term::Ascript(t2, _)) => conv_struct_path_memo(env, ctx, x, t2, child_path, retry_memo),
        // `absurd` congruence. For Ω motives this is usually bypassed by the
        // proof-irrelevance shortcut; for Type motives it keeps `Absurd`
        // structurally comparable without adding any reduction rule.
        (Term::Absurd(m1, p1), Term::Absurd(m2, p2)) => {
            conv_struct_path_memo(env, ctx, m1, m2, child_path, retry_memo)
                && conv_struct_path_memo(env, ctx, p1, p2, child_path, retry_memo)
        }
        // `Eq` congruence (`17 §3.3`): compare carriers structurally first,
        // then endpoints positionally at the converted left carrier. Typed
        // conversion restores Ω-PI (`16 §8.2`) and Π/Σ-η (`13 §6.2`), as in
        // the App arm's Ω-argument skip, with the same path and retry memo.
        // `ty1` governs both endpoint comparisons only after `ty1 ≡ ty2`.
        (Term::Eq(ty1, a1, b1), Term::Eq(ty2, a2, b2)) => {
            conv_struct_path_memo(env, ctx, ty1, ty2, child_path, retry_memo)
                && convert_path(env, ctx, ty1, a1, a2, child_path, retry_memo)
                && convert_path(env, ctx, ty1, b1, b2, child_path, retry_memo)
        }
        // `IntLit` definitional equality: by `BigInt` value, matching the
        // observational `Eq`-at-registered-literal reduction (`obs.rs`).
        // Redundant with the `a == b` fast path above (canonical `BigInt`
        // representation makes derived `PartialEq` already correct here) —
        // kept explicit for auditability and defense-in-depth rather than
        // relying solely on the fast path.
        (Term::IntLit(m), Term::IntLit(n)) => m == n,
        _ => false,
    }
}

#[cfg(test)]
fn whnf_progress(env: &GlobalEnv, ctx: &Context, t: &Term) -> (Term, WhnfProgress) {
    let (reduced, progress) = whnf_progress_ref(env, ctx, t);
    (reduced.into_owned(), progress)
}

#[cfg(test)]
fn whnf_defer_head_delta(env: &GlobalEnv, ctx: &Context, t: &Term) -> (Term, WhnfProgress) {
    let (reduced, progress) = whnf_defer_head_delta_ref(env, ctx, t);
    (reduced.into_owned(), progress)
}

#[cfg(test)]
fn whnf_progress_for_conversion(env: &GlobalEnv, ctx: &Context, t: &Term) -> (Term, WhnfProgress) {
    let (reduced, progress) = whnf_progress_for_conversion_ref(env, ctx, t);
    (reduced.into_owned(), progress)
}

#[cfg(test)]
pub(crate) fn deferred_fixed_point_assertions_enabled() -> bool {
    delta_probe::deferred_fixed_point_assertions_enabled()
}

#[cfg(test)]
fn debug_assert_deferred_fixed_point(
    env: &GlobalEnv,
    ctx: &Context,
    term: &Term,
    progress: WhnfProgress,
) {
    if progress.iota || !delta_probe::deferred_fixed_point_assertions_enabled() {
        return;
    }
    let Some(_guard) = delta_probe::begin_deferred_fixed_point_check() else {
        return;
    };
    let (again, again_progress) = whnf_defer_head_delta(env, ctx, term);
    assert_eq!(
        again, *term,
        "a deferred-head WHNF fixed point changed when reduced again"
    );
    assert_eq!(
        again_progress.iota, progress.iota,
        "re-reducing a deferred-head WHNF fixed point introduced iota progress"
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::env::PrimReduction;
    use crate::term::{Level, LevelVar};

    struct FoldingFixture {
        env: GlobalEnv,
        bool_ty: Term,
        false_: Term,
        true_: Term,
        family: GlobalId,
        pi: Term,
        list: Term,
    }

    impl FoldingFixture {
        fn new() -> Self {
            let mut env = GlobalEnv::new();
            let (bool_id, false_id, true_id) = declare_bool(&mut env);
            let (list_id, _, _) = declare_list(&mut env);
            let bool_ty = bool_ty(bool_id);
            let type_0 = Term::Type(Level::zero());
            let pi = Term::pi(bool_ty.clone(), bool_ty.clone());
            let list = list_at(list_id, Level::zero(), bool_ty.clone());
            let family = declare_def(
                &mut env,
                vec![],
                Term::pi(bool_ty.clone(), Term::pi(bool_ty.clone(), type_0.clone())),
                Term::lam(
                    bool_ty.clone(),
                    Term::lam(
                        bool_ty.clone(),
                        Term::Elim {
                            fam: bool_id,
                            level_args: vec![],
                            params: vec![],
                            motive: Box::new(Term::Ascript(
                                Box::new(Term::lam(bool_ty.clone(), type_0)),
                                Box::new(Term::pi(
                                    bool_ty.clone(),
                                    Term::Type(Level::zero().suc()),
                                )),
                            )),
                            methods: vec![pi.clone(), list.clone()],
                            indices: vec![],
                            scrut: Box::new(Term::var(1)),
                        },
                    ),
                ),
            )
            .expect("checked two-argument Type family");
            Self {
                env,
                bool_ty,
                false_: Term::constructor(false_id, vec![]),
                true_: Term::constructor(true_id, vec![]),
                family,
                pi,
                list,
            }
        }

        fn head(&self) -> Term {
            Term::const_(self.family, vec![])
        }

        fn applied(&self, first: Term, second: Term) -> Term {
            Term::app(Term::app(self.head(), first), second)
        }

        fn stuck(&self) -> (Context, Term) {
            let mut ctx = Context::new();
            ctx.push(self.bool_ty.clone());
            let identity = Term::Ascript(
                Box::new(Term::lam(self.bool_ty.clone(), Term::var(0))),
                Box::new(Term::pi(self.bool_ty.clone(), self.bool_ty.clone())),
            );
            let redex = |arg| Term::app(identity.clone(), arg);
            (
                ctx,
                self.applied(redex(Term::var(0)), redex(self.true_.clone())),
            )
        }

        fn folds(&self) -> BTreeSet<GlobalId> {
            BTreeSet::from([self.family])
        }
    }

    // Durable invariants for the inspection entry point. Structural pins
    // observe the representation; the inferred-type conversion pin measures
    // semantic agreement independently of the emitted shape.
    #[test]
    fn folding_normalization_empty_set_matches_full_normalization() {
        let fx = FoldingFixture::new();
        let ctx = Context::new();
        let source = Term::lam(
            fx.bool_ty.clone(),
            fx.applied(Term::var(0), fx.true_.clone()),
        );
        let full = normalize(&fx.env, &ctx, &source);
        assert_ne!(full, source, "full normalization must reach the family");
        assert_eq!(
            normalize_folding(&fx.env, &ctx, &source, &BTreeSet::new()),
            full
        );
    }

    #[test]
    fn folding_normalization_retains_unapplied_type_family() {
        let fx = FoldingFixture::new();
        let ctx = Context::new();
        assert!(matches!(
            normalize(&fx.env, &ctx, &fx.head()),
            Term::Lam(..)
        ));
        assert_eq!(
            normalize_folding(&fx.env, &ctx, &fx.head(), &fx.folds()),
            fx.head()
        );
    }

    #[test]
    fn folding_normalization_exposes_canonical_pi_and_inductive_spine() {
        let fx = FoldingFixture::new();
        let ctx = Context::new();
        for (tag, canonical) in [(fx.false_.clone(), &fx.pi), (fx.true_.clone(), &fx.list)] {
            let source = fx.applied(tag, fx.false_.clone());
            assert_eq!(&normalize(&fx.env, &ctx, &source), canonical);
            assert_eq!(
                &normalize_folding(&fx.env, &ctx, &source, &fx.folds()),
                canonical
            );
        }
    }

    // Durable invariant. MEASURED: the selected alias unfolds to the opaque
    // Type constant. CLAIMED: inspection exposes non-transparent global type
    // heads without unfolding the globals themselves. THE GAP: this checks
    // normal form, not whether native code can inhabit a postulated type.
    #[test]
    fn folding_normalization_exposes_opaque_type_constant() {
        let mut env = GlobalEnv::new();
        let type_0 = Term::Type(Level::zero());
        let opaque = declare_postulate(&mut env, "OpaqueType".into(), vec![], type_0.clone())
            .expect("checked opaque type declaration");
        let opaque = Term::const_(opaque, vec![]);
        let alias =
            declare_def(&mut env, vec![], type_0, opaque.clone()).expect("checked type alias");
        let source = Term::const_(alias, vec![]);
        let ctx = Context::new();
        assert_eq!(normalize(&env, &ctx, &source), opaque);
        assert_eq!(
            normalize_folding(&env, &ctx, &source, &BTreeSet::from([alias])),
            opaque
        );
    }

    // Durable invariant. MEASURED: the alias application survives when full
    // normalization exposes a bound type variable. CLAIMED: inspection keeps
    // the alias's declared sort visible for this neutral head. THE GAP:
    // this structural assertion does not test native motive admission.
    #[test]
    fn folding_normalization_retains_variable_headed_alias() {
        let mut env = GlobalEnv::new();
        let type_0 = Term::Type(Level::zero());
        let alias = declare_def(
            &mut env,
            vec![],
            Term::pi(type_0.clone(), type_0.clone()),
            Term::lam(type_0.clone(), Term::var(0)),
        )
        .expect("checked type identity");
        let mut ctx = Context::new();
        ctx.push(type_0);
        let source = Term::app(Term::const_(alias, vec![]), Term::var(0));
        assert_eq!(normalize(&env, &ctx, &source), Term::var(0));
        assert_eq!(
            normalize_folding(&env, &ctx, &source, &BTreeSet::from([alias])),
            source
        );
    }

    #[test]
    fn folding_normalization_retains_neutral_family_and_normalizes_ordered_arguments() {
        let fx = FoldingFixture::new();
        let (ctx, source) = fx.stuck();
        assert!(matches!(
            normalize(&fx.env, &ctx, &source),
            Term::Elim { .. }
        ));
        assert_eq!(
            normalize_folding(&fx.env, &ctx, &source, &fx.folds()),
            fx.applied(Term::var(0), fx.true_.clone()),
        );
    }

    #[test]
    fn folding_normalization_is_convertible_at_the_inferred_type() {
        let fx = FoldingFixture::new();
        let closed = Context::new();
        let (open, stuck) = fx.stuck();
        for (ctx, source) in [
            (&closed, fx.head()),
            (&closed, fx.applied(fx.false_.clone(), fx.true_.clone())),
            (&closed, fx.applied(fx.true_.clone(), fx.false_.clone())),
            (&open, stuck),
        ] {
            let ty = crate::check::infer(&fx.env, ctx, &source).expect("checked source type");
            let full = normalize(&fx.env, ctx, &source);
            let folded = normalize_folding(&fx.env, ctx, &source, &fx.folds());
            assert!(convert(&fx.env, ctx, &ty, &folded, &full), "{source:?}");
        }
    }

    // Stable bound for the checked and six synthetic no-soft-transition rows.
    const SPINE_LINEAR_ENTRY_FACTOR: u64 = 16;
    const SPINE_SOFT_ENTRY_FACTOR: u64 = 3;

    fn declare_checked_nat_pred(env: &mut GlobalEnv, nat: GlobalId, zero: GlobalId) -> GlobalId {
        let nt = Term::indformer(nat, vec![]);
        declare_def(
            env,
            vec![],
            Term::pi(nt.clone(), nt.clone()),
            Term::lam(
                nt.clone(),
                Term::Elim {
                    fam: nat,
                    level_args: vec![],
                    params: vec![],
                    motive: Box::new(Term::Ascript(
                        Box::new(Term::lam(nt.clone(), nt.clone())),
                        Box::new(Term::pi(nt.clone(), Term::Type(Level::zero()))),
                    )),
                    methods: vec![
                        Term::constructor(zero, vec![]),
                        Term::lam(nt.clone(), Term::lam(nt.clone(), Term::var(1))),
                    ],
                    indices: vec![],
                    scrut: Box::new(Term::var(0)),
                },
            ),
        )
        .expect("checked non-recursive pred")
    }

    // Kernel-checked aliases and applications: H swaps the two arguments,
    // Hc puts the second argument below a Pi binder. Int is a live primitive
    // type; no synthetic transparent declarations participate in the towers.
    fn checked_retry_alias(
        env: &mut GlobalEnv,
        bool_ty: &Term,
        int_ty: &Term,
        swapped: bool,
        codomain: bool,
    ) -> GlobalId {
        let type_one = Term::Type(Level::zero().suc());
        let (first, second) = if swapped {
            (type_one.clone(), bool_ty.clone())
        } else {
            (bool_ty.clone(), type_one.clone())
        };
        let body = if codomain {
            Term::pi(int_ty.clone(), Term::var(1))
        } else {
            Term::pi(Term::var(if swapped { 1 } else { 0 }), int_ty.clone())
        };
        declare_def(
            env,
            vec![],
            Term::pi(first.clone(), Term::pi(second.clone(), type_one)),
            Term::lam(first, Term::lam(second, body)),
        )
        .expect("checked retry alias")
    }

    fn retry_alias_tower(
        alias: GlobalId,
        flag: &Term,
        leaf: Term,
        k: usize,
        swapped: bool,
    ) -> Term {
        (0..k).fold(leaf, |term, _| {
            let args = if swapped {
                (term, flag.clone())
            } else {
                (flag.clone(), term)
            };
            Term::app(Term::app(Term::const_(alias, vec![]), args.0), args.1)
        })
    }

    // Both independent AC-1 pins share the checked fixture, not the measured
    // result: reverting either memo half must redden only its own test.
    fn checked_retry_towers_for(variant: &str) {
        let mut env = GlobalEnv::new();
        let (bool_id, false_id, true_id) = declare_bool(&mut env);
        let bool_ty = bool_ty(bool_id);
        let true_ = Term::constructor(true_id, vec![]);
        let false_ = Term::constructor(false_id, vec![]);
        let int_id = crate::check::declare_primitive(
            &mut env,
            vec![],
            Term::Type(Level::zero()),
            PrimReduction::OpaqueType,
        )
        .expect("checked Int carrier");
        let int_ty = Term::const_(int_id, vec![]);
        let swapped = checked_retry_alias(&mut env, &bool_ty, &int_ty, true, false);
        let codomain = checked_retry_alias(&mut env, &bool_ty, &int_ty, false, true);
        let r2 = checked_retry_alias(&mut env, &bool_ty, &int_ty, false, false);
        let ctx = Context::new();
        let leaf = Term::Type(Level::zero());
        let different_leaf = Term::pi(leaf.clone(), leaf.clone());
        let type_one = Term::Type(Level::zero().suc());
        for (row, alias, swapped_args, flags, leaves, expected) in [
            (
                "swapped",
                swapped,
                true,
                (&true_, &false_),
                (&leaf, &leaf),
                true,
            ),
            (
                "R2c",
                codomain,
                false,
                (&true_, &true_),
                (&leaf, &different_leaf),
                false,
            ),
            (
                "R1",
                r2,
                false,
                (&true_, &false_),
                (&leaf, &different_leaf),
                false,
            ),
            (
                "R2",
                r2,
                false,
                (&true_, &true_),
                (&leaf, &different_leaf),
                false,
            ),
            (
                "R1c",
                codomain,
                false,
                (&true_, &false_),
                (&leaf, &leaf),
                true,
            ),
        ] {
            if row != variant && !(variant == "controls" && row != "swapped" && row != "R2c") {
                continue;
            }
            let depths: &[usize] = match row {
                "swapped" | "R2c" => &[12, 16, 20],
                _ => &[12, 20],
            };
            for &k in depths {
                let left = retry_alias_tower(alias, flags.0, leaves.0.clone(), k, swapped_args);
                let right = retry_alias_tower(alias, flags.1, leaves.1.clone(), k, swapped_args);
                assert_ne!(left, right, "{row} k={k}: must not take α shortcut");
                assert_typed(&env, &ctx, &left);
                assert_typed(&env, &ctx, &right);
                // Suppress only test-only deferred-fixed-point assertions before
                // resetting the production-cost counter, not the verdict.
                let assertions = delta_probe::DeferredFixedPointAssertionsGuard::suppress();
                delta_probe::reset();
                let verdict = convert_type(&env, &ctx, &left, &right);
                let entries = delta_probe::struct_entries();
                drop(assertions);
                assert_eq!(verdict, expected, "{row} k={k}: base conversion verdict");
                eprintln!("retry row={row} k={k} entries={entries} verdict={verdict}");
                assert!(
                    entries >= (if variant == "controls" { 2 } else { 3 }) * k as u64
                        && entries <= 8 * k as u64,
                    "{row} k={k}: {entries} structural entries (bound {}..={})",
                    (if variant == "controls" { 2 } else { 3 }) * k,
                    8 * k
                );
            }
        }
        // Type 0 and Type 0 -> Type 0 both inhabit Type 1: the R2c
        // mismatch is a genuine same-sort type comparison, not an ill-typed
        // witness whose failure could satisfy the negative control vacuously.
        assert_typed(&env, &ctx, &leaf);
        assert_typed(&env, &ctx, &different_leaf);
        assert!(crate::check::check(&env, &ctx, &leaf, &type_one).is_ok());
        assert!(crate::check::check(&env, &ctx, &different_leaf, &type_one).is_ok());
    }

    /// Durable retry bound (`17 §3.3`, §3.5): the swapped positive sibling
    /// is reused within the same δ retry. MEASURED: `convert_type` true and
    /// structural entries at K=12/16/20 through a checked H alias and typed
    /// towers. CLAIMED: linear structural work with the true base verdict.
    /// GAP: entries exclude whnf and allocation; changed paths are afresh.
    #[test]
    fn checked_swapped_retry_towers_are_linear() {
        checked_retry_towers_for("swapped");
    }

    /// Durable retry bound (`17 §3.3`, §3.5): the failed R2c child is reused
    /// beneath the Pi binder by weakening. MEASURED: `convert_type` false and
    /// structural entries at K=12/16/20 through a checked Hc alias and typed
    /// towers. CLAIMED: linear structural work with the false base verdict.
    /// GAP: entries exclude whnf and allocation; changed paths are afresh.
    #[test]
    fn checked_codomain_retry_towers_are_linear() {
        checked_retry_towers_for("R2c");
    }

    #[test]
    fn checked_retry_alias_r1_r2_r1c_controls_keep_verdicts_and_bounds() {
        checked_retry_towers_for("controls");
    }

    /// Durable invariant (`17 §3.5`, §5): a negative same-head spine comparison
    /// is not recomputed at every level of its own non-recursive δ retry.
    /// MEASURED: `conv_struct_path` entries, including failed comparisons, for
    /// six deferred consumer shapes at depths 8/16/20; both false and true
    /// verdicts are checked through `convert`. CLAIMED: conversion-local
    /// retry descent takes linear structural-comparison work in that depth.
    /// GAP: this counter excludes work inside `whnf` and allocation. The five
    /// non-Elim consumer declarations below are synthetic raw-shape probes;
    /// the separate checked Nat/`pred` fixture proves real admission reach.
    /// Public nested Cast `whnf` work is outside this pin (WP stop condition).
    #[test]
    fn nonrecursive_delta_retry_failed_spines_have_linear_structural_entries() {
        use crate::env::Decl;

        // The named neutral is closed and opaque, so Eq/Cast stay stuck without
        // accidentally measuring their independent observational reductions.
        let mut env = GlobalEnv::new();
        let neutral = declare_postulate(
            &mut env,
            "retry-shape-neutral".into(),
            vec![],
            Term::Type(Level::zero()),
        )
        .expect("closed neutral type");
        let static_neutral = Term::const_(neutral, vec![]);
        let ty = Term::Type(Level::zero());
        let mut ctx = Context::new();
        ctx.push(ty.clone());
        ctx.push(ty.clone());
        let nested =
            |head, k, seed| (0..k).fold(seed, |arg, _| Term::app(Term::const_(head, vec![]), arg));

        // An intentionally synthetic constant, not checked admission: a term
        // can't inhabit all six consumer result types at every nesting depth.
        // The checked Nat/Elim witness below independently reaches `convert`.
        for shape in ["proj1", "proj2", "elim", "quot", "eq", "cast"] {
            let deep = Term::var(0);
            let body = match shape {
                "proj1" => Term::proj1(deep),
                "proj2" => Term::proj2(deep),
                "elim" => Term::Elim {
                    fam: GlobalId(9000),
                    level_args: vec![],
                    params: vec![],
                    motive: Box::new(static_neutral.clone()),
                    methods: vec![],
                    indices: vec![],
                    scrut: Box::new(deep),
                },
                "quot" => Term::QuotElim {
                    motive: Box::new(static_neutral.clone()),
                    method: Box::new(static_neutral.clone()),
                    respect: Box::new(static_neutral.clone()),
                    scrut: Box::new(deep),
                },
                "eq" => Term::Eq(
                    Box::new(static_neutral.clone()),
                    Box::new(deep),
                    Box::new(static_neutral.clone()),
                ),
                "cast" => Term::Cast(
                    Box::new(static_neutral.clone()),
                    Box::new(ty.clone()),
                    Box::new(static_neutral.clone()),
                    Box::new(deep),
                ),
                _ => unreachable!(),
            };
            let head = env.fresh_id();
            env.add_decl(Decl::Transparent {
                id: head,
                level_params: vec![],
                ty: Term::pi(ty.clone(), ty.clone()),
                body: Term::lam(ty.clone(), body),
            });
            assert!(!env.is_recursive_transparent(head), "{shape} head");
            for k in [8, 16, 20] {
                let left = nested(head, k, Term::var(1));
                let right = nested(head, k, Term::var(0));
                delta_probe::reset();
                assert!(!convert(&env, &ctx, &ty, &left, &right), "{shape} k={k}");
                let entries = delta_probe::struct_entries();
                assert!(
                    entries > 0 && entries <= SPINE_LINEAR_ENTRY_FACTOR * k,
                    "{shape} k={k}: {entries} structural entries, limit {}",
                    SPINE_LINEAR_ENTRY_FACTOR * k
                );

                let same_rebuilt = nested(
                    head,
                    k,
                    Term::Ascript(Box::new(Term::var(1)), Box::new(ty.clone())),
                );
                assert_ne!(left, same_rebuilt, "{shape} positive is not α");
                delta_probe::reset();
                assert!(
                    convert(&env, &ctx, &ty, &left, &same_rebuilt),
                    "{shape} k={k}: same variable rebuilt through ascription"
                );
                assert!(
                    delta_probe::struct_entries() > 0,
                    "{shape} reached conversion"
                );
            }
        }

        // Real checked admission: the original non-recursive `pred` witness.
        let (nat, zero, _) = declare_nat_for_iota(&mut env);
        let nt = Term::indformer(nat, vec![]);
        let pred = declare_checked_nat_pred(&mut env, nat, zero);
        assert!(!env.is_recursive_transparent(pred));
        let mut nat_ctx = Context::new();
        nat_ctx.push(nt.clone());
        nat_ctx.push(nt.clone());
        for k in [8, 16, 20] {
            let left = nested(pred, k, Term::var(1));
            let right = nested(pred, k, Term::var(0));
            assert_typed(&env, &nat_ctx, &left);
            assert_typed(&env, &nat_ctx, &right);
            delta_probe::reset();
            assert!(!convert(&env, &nat_ctx, &nt, &left, &right));
            let entries = delta_probe::struct_entries();
            assert!(
                entries > 0 && entries <= SPINE_LINEAR_ENTRY_FACTOR * k,
                "checked pred k={k}: {entries} structural entries"
            );
            let same_rebuilt = nested(
                pred,
                k,
                Term::Ascript(Box::new(Term::var(1)), Box::new(nt.clone())),
            );
            assert_ne!(left, same_rebuilt);
            assert_typed(&env, &nat_ctx, &same_rebuilt);
            assert!(convert(&env, &nat_ctx, &nt, &left, &same_rebuilt));
        }

        // Completeness control: keep the eager δ retry, since its body can
        // erase a failed spine argument and converge to a single constructor.
        let k0 = declare_def(
            &mut env,
            vec![],
            Term::pi(nt.clone(), nt.clone()),
            Term::lam(nt.clone(), Term::constructor(zero, vec![])),
        )
        .expect("checked argument-ignoring wrapper");
        assert!(!env.is_recursive_transparent(k0));
        for k in [8, 16, 20] {
            let left = nested(k0, k, Term::var(1));
            let right = nested(k0, k, Term::var(0));
            assert_typed(&env, &nat_ctx, &left);
            assert_typed(&env, &nat_ctx, &right);
            assert!(convert(&env, &nat_ctx, &nt, &left, &right), "k0 k={k}");
        }
    }

    /// Non-empty-path pin (`17 §3.5`, §5): a recursive `map` head exposes the
    /// checked `pred^k x`/`pred^k y` pair beneath its δ-origin ledger.
    /// MEASURED: `convert`'s structural entries at k=8/16/20 after a real
    /// recursive head captures an origin; every nonempty pred-head comparison
    /// sees a wholly hard ledger. CLAIMED: this checked recursive-head
    /// descendant does not restart exponential work under its hard path.
    /// GAP: the entry counter excludes whnf/allocations; this fixture does
    /// not establish linearity for soft-to-hard transitions (pinned below).
    /// The empty-path pair is independently pinned above.
    #[test]
    fn checked_pred_under_recursive_delta_origin_has_linear_structural_entries() {
        let mut env = GlobalEnv::new();
        let (nat, zero, _) = declare_nat_for_iota(&mut env);
        let nt = Term::indformer(nat, vec![]);
        let pred = declare_checked_nat_pred(&mut env, nat, zero);
        let (list, nil, cons) = declare_list(&mut env);
        let map = declare_map(&mut env, list, nil, cons);
        let list_nt = list_at(list, Level::zero(), nt.clone());
        assert!(!env.is_recursive_transparent(pred));
        assert!(env.is_recursive_transparent(map));
        let mut ctx = Context::new();
        ctx.push(nt.clone()); // x, de Bruijn 2
        ctx.push(nt.clone()); // y, de Bruijn 1
        ctx.push(list_nt.clone()); // shared list, de Bruijn 0
        let nested_pred =
            |k, seed| (0..k).fold(seed, |arg, _| Term::app(Term::const_(pred, vec![]), arg));
        for k in [8, 16, 20] {
            let left_pred = nested_pred(k, Term::var(2));
            let right_pred = nested_pred(k, Term::var(1));
            let left_f = Term::lam(nt.clone(), weaken(&left_pred, 1));
            let right_f = Term::lam(nt.clone(), weaken(&right_pred, 1));
            let left = map_apply(map, nt.clone(), nt.clone(), left_f, Term::var(0));
            let right = map_apply(map, nt.clone(), nt.clone(), right_f, Term::var(0));
            assert_typed(&env, &ctx, &left);
            assert_typed(&env, &ctx, &right);
            delta_probe::reset();
            delta_probe::track_head(pred);
            assert!(
                !convert(&env, &ctx, &list_nt, &left, &right),
                "map/pred k={k}"
            );
            assert!(
                delta_probe::captures() > 0,
                "map/pred k={k}: origin captured"
            );
            let nonempty = delta_probe::tracked_head_nonempty();
            let hard = delta_probe::tracked_head_hard();
            assert!(
                nonempty > 0 && hard == nonempty,
                "map/pred k={k}: expected only hard ledger comparisons ({nonempty}, {hard})"
            );
            let entries = delta_probe::struct_entries();
            assert!(
                entries > 0 && entries <= SPINE_LINEAR_ENTRY_FACTOR * k,
                "map/pred k={k}: {entries} structural entries, limit {}",
                SPINE_LINEAR_ENTRY_FACTOR * k
            );
        }
    }

    /// Durable polynomial residual (`17 §3.5`, §5; Architect ruling
    /// `evt_37g2qxwesq2zz`): soft→hard transition at each soft level;
    /// accepted polynomial residual. MEASURED: `conv_struct_path` entries for
    /// the checked Nat `pred^k x`/`pred^k y` pair at k=8/16/20 under a
    /// seeded nonempty soft ledger, plus witnesses of both soft and hardened
    /// pred comparisons. CLAIMED: this transition costs at most quadratic
    /// structural work in k, never the original exponential retry.
    /// GAP: the ledger is seeded privately; no checked caller has been shown
    /// to deliver a soft entry to pred, and this counter excludes whnf and
    /// allocation. The checked reachable *hard* path stays pinned above.
    #[test]
    fn seeded_soft_delta_path_pred_retry_has_quadratic_structural_bound() {
        let mut env = GlobalEnv::new();
        let (nat, zero, _) = declare_nat_for_iota(&mut env);
        let nt = Term::indformer(nat, vec![]);
        let pred = declare_checked_nat_pred(&mut env, nat, zero);
        let (list, nil, cons) = declare_list(&mut env);
        let map = declare_map(&mut env, list, nil, cons);
        assert!(!env.is_recursive_transparent(pred));
        assert!(env.is_recursive_transparent(map));
        let mut ctx = Context::new();
        ctx.push(nt.clone());
        ctx.push(nt.clone());
        let soft_path = [DeltaPathEntry {
            pair: (map, map),
            hard: false,
            depth: ctx.len(),
        }];
        let nested_pred =
            |k, seed| (0..k).fold(seed, |arg, _| Term::app(Term::const_(pred, vec![]), arg));
        for k in [8, 16, 20] {
            let left = nested_pred(k, Term::var(1));
            let right = nested_pred(k, Term::var(0));
            assert_typed(&env, &ctx, &left);
            assert_typed(&env, &ctx, &right);
            delta_probe::reset();
            delta_probe::track_head(pred);
            assert!(!conv_struct_path(&env, &ctx, &left, &right, &soft_path));
            let nonempty = delta_probe::tracked_head_nonempty();
            let hard = delta_probe::tracked_head_hard();
            assert!(
                hard > 0 && nonempty > hard,
                "pred k={k}: both soft and hard ledger comparisons must run ({nonempty}, {hard})"
            );
            let entries = delta_probe::struct_entries();
            assert!(
                entries > 0 && entries <= SPINE_SOFT_ENTRY_FACTOR * k * k,
                "soft-to-hard pred k={k}: {entries} structural entries, limit {}",
                SPINE_SOFT_ENTRY_FACTOR * k * k
            );
        }
    }

    /// Memo-key control (durable invariant): a failed pair requires the same
    /// full δ ledger and either the original or the lifted pair. The six-shape
    /// pin above establishes real conversion reach.
    #[test]
    fn failed_spine_memo_requires_original_or_lifted_pair_and_delta_path() {
        let env = GlobalEnv::new();
        let ty = Term::Type(Level::zero());
        let mut ctx = Context::new();
        ctx.push(ty.clone());
        ctx.push(ty.clone());
        let left = Term::var(1);
        let right = Term::var(0);
        let path = [DeltaPathEntry {
            pair: (GlobalId(11), GlobalId(12)),
            hard: false,
            depth: ctx.len(),
        }];
        let failure = RetryMemo {
            depth: ctx.len(),
            fact: RetryFact::Failed,
            closed: retry_pair_is_closed(&left, &right),
            left: &left,
            right: &right,
            path: &path,
            next: None,
        };
        let memo = Some(&failure);
        assert_eq!(
            retry_memo_verdict(memo, &ctx, &path, &left, &right),
            Some(false)
        );
        assert_eq!(
            retry_memo_verdict(memo, &ctx, &path, &right, &left),
            Some(false)
        );
        assert_eq!(retry_memo_verdict(memo, &ctx, &[], &left, &right), None);
        let hard_path = [DeltaPathEntry {
            hard: true,
            ..path[0]
        }];
        assert_eq!(
            retry_memo_verdict(memo, &ctx, &hard_path, &left, &right),
            None
        );
        let changed_origin = [DeltaPathEntry {
            pair: (GlobalId(11), GlobalId(13)),
            ..path[0]
        }];
        assert_eq!(
            retry_memo_verdict(memo, &ctx, &changed_origin, &left, &right),
            None
        );
        let mut deeper = ctx.clone();
        deeper.push(ty.clone());
        assert_eq!(
            retry_memo_verdict(memo, &deeper, &path, &left, &right),
            None
        );
        assert_eq!(
            retry_memo_verdict(memo, &deeper, &path, &Term::var(2), &Term::var(1)),
            Some(false)
        );
        assert_eq!(retry_memo_verdict(memo, &ctx, &path, &left, &left), None);

        // The α path wins even over an artificial equal-pair memo node.
        let artificial = RetryMemo {
            depth: ctx.len(),
            fact: RetryFact::Failed,
            closed: retry_pair_is_closed(&left, &left),
            left: &left,
            right: &left,
            path: &path,
            next: None,
        };
        assert!(conv_struct_path_memo(
            &env,
            &ctx,
            &left,
            &left,
            &path,
            Some(&artificial)
        ));
        let rebuilt = Term::Ascript(Box::new(left.clone()), Box::new(ty));
        assert_eq!(
            retry_memo_verdict(memo, &ctx, &path, &rebuilt, &right),
            None
        );
        assert!(!conv_struct_path_memo(
            &env, &ctx, &rebuilt, &right, &path, memo
        ));
    }

    /// Durable retry-key invariant (`17 §3.5`): facts are ordered and scoped
    /// by the exact path; failed open pairs lift under new context binders.
    /// MEASURED: lookup returns Some only at the original ordered pair/path
    /// or its actual weakening. CLAIMED: no cross-path or fresh-Var reuse.
    /// GAP: callers must preserve the context prefix (see RetryMemo's invariant).
    #[test]
    fn retry_memo_verdict_respects_orientation_path_and_weakening() {
        let ty = Term::Type(Level::zero());
        let omega = Term::Omega(Level::zero());
        let path = [];
        let changed_path = [DeltaPathEntry {
            pair: (GlobalId(123), GlobalId(456)),
            hard: false,
            depth: 0,
        }];
        let empty = Context::new();
        let converted = RetryMemo {
            depth: 0,
            fact: RetryFact::Converted,
            closed: retry_pair_is_closed(&ty, &omega),
            left: &ty,
            right: &omega,
            path: &path,
            next: None,
        };
        assert_eq!(
            retry_memo_verdict(Some(&converted), &empty, &path, &ty, &omega),
            Some(true)
        );
        assert_eq!(
            retry_memo_verdict(Some(&converted), &empty, &path, &omega, &ty),
            None
        );
        assert_eq!(
            retry_memo_verdict(Some(&converted), &empty, &changed_path, &ty, &omega),
            None
        );

        let failed_closed = RetryMemo {
            depth: 0,
            fact: RetryFact::Failed,
            closed: retry_pair_is_closed(&ty, &omega),
            left: &ty,
            right: &omega,
            path: &path,
            next: None,
        };
        let mut deeper = Context::new();
        deeper.push(ty.clone());
        assert_eq!(
            retry_memo_verdict(Some(&failed_closed), &deeper, &path, &ty, &omega),
            Some(false)
        );
        assert_eq!(
            retry_memo_verdict(Some(&failed_closed), &empty, &path, &omega, &ty),
            Some(false)
        );

        let left = Term::var(0);
        let right = Term::var(1);
        deeper.push(ty.clone());
        let failed_open = RetryMemo {
            depth: deeper.len(),
            fact: RetryFact::Failed,
            closed: retry_pair_is_closed(&left, &right),
            left: &left,
            right: &right,
            path: &path,
            next: None,
        };
        assert!(!failed_open.closed);
        assert_eq!(
            retry_memo_verdict(Some(&failed_open), &deeper, &path, &right, &left),
            Some(false)
        );
        deeper.push(ty);
        assert_eq!(
            retry_memo_verdict(
                Some(&failed_open),
                &deeper,
                &path,
                &Term::var(1),
                &Term::var(2)
            ),
            Some(false)
        );
        assert_eq!(
            retry_memo_verdict(Some(&failed_open), &deeper, &path, &left, &right),
            None
        );
    }

    /// Durable open-term control (`17 §3.5`): a failed pair reached one binder
    /// deeper is reused only at its weakening. MEASURED: a reducer is skipped
    /// for the lifted failure and entered for fresh Var(0), with both false
    /// verdicts agreeing with public, memo-free conversion, plus a checked
    /// Hc tower that installs the failed open pair automatically. CLAIMED:
    /// lifted reuse and newly decided fresh binders. GAP: the synthetic memo
    /// pins both paths at the lookup; the checked tower pins installation.
    #[test]
    fn open_retry_pair_lifts_but_fresh_var_is_decided_afresh() {
        let mut env = GlobalEnv::new();
        let ty = Term::Type(Level::zero().suc());
        let mut ctx = Context::new();
        ctx.push(ty.clone());
        ctx.push(ty.clone());
        let (bool_id, _, true_id) = declare_bool(&mut env);
        let bool_ty = bool_ty(bool_id);
        let int_id = crate::check::declare_primitive(
            &mut env,
            vec![],
            Term::Type(Level::zero()),
            PrimReduction::OpaqueType,
        )
        .expect("checked Int carrier");
        let int_ty = Term::const_(int_id, vec![]);
        let hc = checked_retry_alias(&mut env, &bool_ty, &int_ty, false, true);
        let flag = Term::constructor(true_id, vec![]);
        let open_left = retry_alias_tower(hc, &flag, Term::var(0), 12, false);
        let open_right = retry_alias_tower(hc, &flag, Term::var(1), 12, false);
        assert_typed(&env, &ctx, &open_left);
        assert_typed(&env, &ctx, &open_right);
        let assertions = delta_probe::DeferredFixedPointAssertionsGuard::suppress();
        delta_probe::reset();
        assert!(!convert_type(&env, &ctx, &open_left, &open_right));
        let entries = delta_probe::struct_entries();
        drop(assertions);
        assert!(
            entries >= 36 && entries <= 96,
            "open Hc K=12: {entries} entries"
        );
        let left = Term::var(0);
        let right = Term::var(1);
        assert_typed(&env, &ctx, &left);
        assert_typed(&env, &ctx, &right);
        assert!(!convert_type(&env, &ctx, &left, &right));
        let path = [];
        let failed = RetryMemo {
            depth: ctx.len(),
            fact: RetryFact::Failed,
            closed: retry_pair_is_closed(&left, &right),
            left: &left,
            right: &right,
            path: &path,
            next: None,
        };
        ctx.push(ty);
        let lifted_left = Term::var(1);
        let lifted_right = Term::var(2);
        for term in [&left, &right, &lifted_left, &lifted_right] {
            assert_typed(&env, &ctx, term);
        }
        assert!(!convert_type(&env, &ctx, &lifted_left, &lifted_right));
        assert!(!convert_type(&env, &ctx, &left, &right));
        delta_probe::reset();
        assert!(!conv_struct_path_memo(
            &env,
            &ctx,
            &lifted_left,
            &lifted_right,
            &path,
            Some(&failed)
        ));
        assert_eq!(
            delta_probe::reducer_entries(),
            0,
            "lifted failure must hit before reduction"
        );
        delta_probe::reset();
        assert!(!conv_struct_path_memo(
            &env,
            &ctx,
            &left,
            &right,
            &path,
            Some(&failed)
        ));
        assert!(
            delta_probe::reducer_entries() > 0,
            "fresh Var(0) must be newly decided"
        );
    }

    /// Durable memo lookup invariant (`17 §3.5`, §5): a failed checked pred
    /// pair is reused on each side of deferred WHNF. MEASURED: the same
    /// Ascript-wrapped input compares in constant structural work against a
    /// supplied memo entry matching only before, or only after, deferred WHNF.
    /// CLAIMED: neither lookup plane recomputes a known failed spine pair.
    /// GAP: the memo is supplied privately here; the six-shape and checked
    /// conversion rows establish automatic installation during a δ retry.
    #[test]
    fn failed_spine_memo_is_consulted_before_and_after_deferred_whnf() {
        let mut env = GlobalEnv::new();
        let (nat, zero, _) = declare_nat_for_iota(&mut env);
        let nt = Term::indformer(nat, vec![]);
        let pred = declare_checked_nat_pred(&mut env, nat, zero);
        let mut ctx = Context::new();
        ctx.push(nt.clone());
        ctx.push(nt.clone());
        let nested_pred =
            |k, seed| (0..k).fold(seed, |arg, _| Term::app(Term::const_(pred, vec![]), arg));
        let left = nested_pred(8, Term::var(1));
        let right = nested_pred(8, Term::var(0));
        let ascribed_left = Term::Ascript(Box::new(left.clone()), Box::new(nt.clone()));
        for term in [&left, &right, &ascribed_left] {
            assert_typed(&env, &ctx, term);
        }
        assert_ne!(ascribed_left, left);
        assert_eq!(whnf_defer_head_delta(&env, &ctx, &ascribed_left).0, left);
        let path = [];
        assert!(!conv_struct_path(&env, &ctx, &left, &right, &path));
        assert!(!conv_struct_path(&env, &ctx, &ascribed_left, &right, &path));

        for (plane, remembered_left, matches_before) in [
            ("before deferred WHNF", &ascribed_left, true),
            ("after deferred WHNF", &left, false),
        ] {
            let failure = RetryMemo {
                depth: ctx.len(),
                fact: RetryFact::Failed,
                closed: retry_pair_is_closed(remembered_left, &right),
                left: remembered_left,
                right: &right,
                path: &path,
                next: None,
            };
            let memo = Some(&failure);
            assert_eq!(
                retry_memo_verdict(memo, &ctx, &path, &ascribed_left, &right),
                matches_before.then_some(false),
                "{plane}: fixture must select its intended lookup plane"
            );
            assert_eq!(
                retry_memo_verdict(memo, &ctx, &path, &left, &right),
                (!matches_before).then_some(false),
                "{plane}: the other lookup must not mask a deleted guard"
            );
            delta_probe::reset();
            assert!(
                !conv_struct_path_memo(&env, &ctx, &ascribed_left, &right, &path, memo),
                "{plane}: known failed pair stays unequal"
            );
            let entries = delta_probe::struct_entries();
            assert!(
                entries > 0 && entries <= 2,
                "{plane}: known failure must avoid subtree recomparison ({entries} entries)"
            );
        }
    }

    /// The recursive-head counterpart retains the existing δ-origin ledger
    /// verdict (`17 §3.5`, §5): unlike `pred`, `map` carries a certified
    /// recursive origin and must not acquire an equality from memoized fails.
    /// This is a durable invariant over checked List/Bool/`map` terms.
    #[test]
    fn nested_recursive_map_head_still_refuses_distinct_neutrals() {
        let mut env = GlobalEnv::new();
        let (list, nil, cons) = declare_list(&mut env);
        let map = declare_map(&mut env, list, nil, cons);
        let (bool_id, false_id, true_id) = declare_bool(&mut env);
        let not = declare_not(&mut env, bool_id, false_id, true_id);
        let bt = bool_ty(bool_id);
        let list_bt = list_at(list, Level::zero(), bt.clone());
        let mut ctx = Context::new();
        ctx.push(list_bt.clone());
        ctx.push(list_bt.clone());
        let nest = |k, seed| {
            (0..k).fold(seed, |xs, _| {
                map_apply(map, bt.clone(), bt.clone(), cref0(not), xs)
            })
        };
        assert!(env.is_recursive_transparent(map));
        for k in [2, 4, 8] {
            let left = nest(k, Term::var(1));
            let right = nest(k, Term::var(0));
            assert_typed(&env, &ctx, &left);
            assert_typed(&env, &ctx, &right);
            delta_probe::reset();
            assert!(!convert(&env, &ctx, &list_bt, &left, &right), "map k={k}");
            assert!(delta_probe::captures() > 0, "map k={k}: ledger reached");
        }
    }

    fn cast_chain(env: &GlobalEnv, ctx: &mut Context, depth: usize) -> Term {
        let mut level = Level::zero();
        for _ in 0..depth {
            level = level.suc();
        }
        ctx.push(Term::Type(level.clone())); // X : Type depth
        let mut current = Term::var(0);
        for i in 1..=depth {
            let lower = (0..depth - i).fold(Level::zero(), |acc, _| acc.suc());
            let target = Term::Type(lower.clone());
            let evidence_ty = Term::Eq(
                Box::new(Term::Type(level)),
                Box::new(current.clone()),
                Box::new(target.clone()),
            );
            ctx.push(evidence_ty);
            current = weaken(&current, 1);
            ctx.push(current.clone()); // t_i : L_(i-1)
            current = Term::Cast(
                Box::new(weaken(&current, 1)),
                Box::new(target.clone()),
                Box::new(Term::var(1)),
                Box::new(Term::var(0)),
            );
            assert_eq!(
                crate::check::infer(env, ctx, &current),
                Ok(target),
                "nested type-valued cast at level {i} must be typed"
            );
            level = lower;
        }
        current
    }

    /// AC-1: two independently typed, stuck Cast chains under public `whnf`.
    /// MEASURED: reducer entries in the public reducer after construction, not
    /// in a private conversion path. CLAIMED: T1/T2 at these depths are linear
    /// in nesting. GAP: this bounds entry counts, not allocation or all Cast
    /// inputs. Each measurement suppresses the test-only fixed-point
    /// assertion that deliberately redoes the work being measured; the N2
    /// premise is also run separately with that assertion on at k=8.
    #[test]
    fn nested_cast_public_whnf_has_linear_reducer_entries() {
        let mut env = GlobalEnv::new();
        let sentinel = declare_postulate(
            &mut env,
            "unchanged_trust_sentinel".into(),
            vec![],
            Term::Type(Level::zero()),
        )
        .expect("well-formed trust sentinel");
        let trust = env.trusted_base();
        assert!(trust.contains(&sentinel), "trust comparison is nonempty");
        for k in [8, 16, 20] {
            let _measurement = delta_probe::DeferredFixedPointAssertionsGuard::suppress();
            let mut ctx = Context::new();
            let left = cast_chain(&env, &mut ctx, k);
            delta_probe::reset();
            assert_eq!(whnf(&env, &ctx, &left), left, "T1 k={k} stuck result");
            let t1 = delta_probe::reducer_entries();
            assert!(t1 > 0 && t1 <= 4 * k as u64, "T1 k={k}: {t1} entries");

            let mut left = weaken(&left, 1);
            let mut right = cast_chain(&env, &mut ctx, k);
            // `cast_chain` pushed X and 2k evidence/value binders after L_k.
            left = weaken(&left, 2 * k as i64);
            let e_type = Term::Eq(
                Box::new(Term::Type(Level::zero())),
                Box::new(left.clone()),
                Box::new(right.clone()),
            );
            ctx.push(e_type);
            left = weaken(&left, 1);
            right = weaken(&right, 1);
            ctx.push(left.clone());
            let outer = Term::Cast(
                Box::new(weaken(&left, 1)),
                Box::new(weaken(&right, 1)),
                Box::new(Term::var(1)),
                Box::new(Term::var(0)),
            );
            assert_eq!(
                crate::check::infer(&env, &ctx, &outer),
                Ok(weaken(&right, 1)),
                "T2 k={k} redex must be typed"
            );
            delta_probe::reset();
            assert_eq!(whnf(&env, &ctx, &outer), outer, "T2 k={k} stuck result");
            let t2 = delta_probe::reducer_entries();
            assert!(t2 > 0 && t2 <= 8 * k as u64, "T2 k={k}: {t2} entries");
            eprintln!("nested Cast T1/T2 k={k}: {t1}/{t2} reducer entries");
            if k == 8 {
                // Exercise the exact measured shapes once with the fixed-point
                // assertion enabled. Its reducer work is not part of AC-1's
                // suppressed measurement.
                drop(_measurement);
                let left_at_outer = weaken(&left, 1);
                assert_eq!(whnf(&env, &ctx, &left_at_outer), left_at_outer);
                assert_eq!(whnf(&env, &ctx, &outer), outer);
            }
        }
        assert_eq!(env.trusted_base(), trust, "no new trusted declarations");
    }

    /// AC-1 successor fixture: a source-writable `step_i` telescope, where
    /// each transparent helper's body is `J (λx _. x) t e`. Inline J in the
    /// dependent parameter type does not parse on the surface; the helper
    /// form was source-checked separately in AC-0b (`evt_27neq92xrvanm`).
    /// Both the assertion-on verdict and suppressed production-cost pins use
    /// this exact source-derived fixture. Only the depth k varies.
    fn source_derived_nested_j_cast_fixture(
        k: usize,
    ) -> (GlobalEnv, Context, Term, Term, Vec<GlobalId>) {
        let mut env = GlobalEnv::new();
        let type0 = Term::Type(Level::zero());
        let type_id = crate::check::declare_def(
            &mut env,
            vec![],
            Term::pi(type0.clone(), type0.clone()),
            Term::lam(type0.clone(), Term::var(0)),
        )
        .expect("transparent type identity");
        let trust = env.trusted_base();
        let mut ctx = Context::new();
        ctx.push(Term::Type((0..k).fold(Level::zero(), |l, _| l.suc())));
        let mut current = Term::var(0);
        for i in 1..=k {
            let high = (0..k - i + 1).fold(Level::zero(), |l, _| l.suc());
            let lower = (0..k - i).fold(Level::zero(), |l, _| l.suc());
            let high_type = Term::Type(high.clone());
            let low_type = Term::Type(lower);
            let domain_eq = Term::Eq(
                Box::new(high_type.clone()),
                Box::new(Term::var(0)),
                Box::new(low_type.clone()),
            );
            let helper_ty = Term::pi(
                high_type.clone(),
                Term::pi(domain_eq.clone(), Term::pi(Term::var(1), low_type.clone())),
            );
            // Under A, e, t, x, p: A is @4 and x is @1. `J` returns x.
            let eq_at_x = Term::Eq(
                Box::new(high_type.clone()),
                Box::new(Term::var(3)),
                Box::new(Term::var(0)),
            );
            let motive = Term::Ascript(
                Box::new(Term::lam(
                    high_type.clone(),
                    Term::lam(eq_at_x.clone(), Term::var(1)),
                )),
                Box::new(Term::pi(
                    high_type.clone(),
                    Term::pi(eq_at_x, high_type.clone()),
                )),
            );
            let helper = crate::check::declare_def(
                &mut env,
                vec![],
                helper_ty,
                Term::lam(
                    high_type.clone(),
                    Term::lam(
                        domain_eq,
                        Term::lam(
                            Term::var(1),
                            Term::J(
                                Box::new(motive),
                                Box::new(Term::var(0)),
                                Box::new(Term::var(1)),
                            ),
                        ),
                    ),
                ),
            )
            .expect("source-derived transparent step_i helper");
            ctx.push(Term::Eq(
                Box::new(high_type),
                Box::new(current.clone()),
                Box::new(low_type),
            ));
            current = weaken(&current, 1);
            ctx.push(current.clone());
            let source = weaken(&current, 1);
            current = Term::app(
                Term::app(
                    Term::app(Term::const_(helper, vec![]), source),
                    Term::var(1),
                ),
                Term::var(0),
            );
        }
        let equality = Term::Eq(
            Box::new(type0),
            Box::new(current.clone()),
            Box::new(Term::app(Term::const_(type_id, vec![]), current.clone())),
        );
        let proof = Term::Refl(Box::new(current));
        (env, ctx, proof, equality, trust)
    }

    /// The committed verdict pin keeps both test-only assertions on.
    #[test]
    fn source_derived_nested_j_cast_check_accepts_at_four() {
        let (env, ctx, proof, equality, trust) = source_derived_nested_j_cast_fixture(4);
        assert_eq!(crate::check::check(&env, &ctx, &proof, &equality), Ok(()));
        assert_eq!(env.trusted_base(), trust);
    }

    /// Production-cost work pin: the J population is linear, and reducer
    /// entries remain quadratic with a fourfold bound from depth 8 to 16.
    /// Suppress only test-only assertions; the verdict above keeps them on.
    #[test]
    fn source_derived_nested_j_cast_check_has_quadratic_entries() {
        let mut entries_at_eight = None;
        for k in [4_u64, 8, 16] {
            let (env, ctx, proof, equality, trust) =
                source_derived_nested_j_cast_fixture(k as usize);
            let _measurement = delta_probe::DeferredFixedPointAssertionsGuard::suppress();
            crate::obs::reset_j_nonrefl_calls();
            delta_probe::reset();
            let verdict = crate::check::check(&env, &ctx, &proof, &equality);
            let entries = delta_probe::reducer_entries();
            let calls = crate::obs::j_nonrefl_calls();
            drop(_measurement);
            assert_eq!(verdict, Ok(()), "source-derived check at depth {k}");
            assert_eq!(calls, 6 * k, "each J reduces only once at depth {k}");
            assert!(
                entries <= 220 * k * k,
                "depth {k} exceeded the quadratic reducer-entry bound: {entries}"
            );
            assert_eq!(env.trusted_base(), trust, "no new trusted declarations");
            if k == 8 {
                entries_at_eight = Some(entries);
            } else if k == 16 {
                assert!(
                    entries <= 4 * entries_at_eight.expect("depth 8 was measured"),
                    "depth 16 entry count {entries} exceeds fourfold growth"
                );
            }
        }
    }

    /// Formation-head endpoints permit a well-typed J to reduce after β,
    /// even when whnf of its Eq Type evidence has become Top or a Sigma.
    #[test]
    fn rigid_type_eq_j_reduces_after_beta() {
        let mut env = GlobalEnv::new();
        let trust = env.trusted_base();
        let type0 = Term::Type(Level::zero());
        let type1 = Term::Type(Level::zero().suc());
        let domain_eq = Term::Eq(
            Box::new(type1.clone()),
            Box::new(Term::var(0)),
            Box::new(type0.clone()),
        );
        let helper_ty = Term::pi(
            type1.clone(),
            Term::pi(domain_eq.clone(), Term::pi(Term::var(1), type0.clone())),
        );
        let eq_at_x = Term::Eq(
            Box::new(type1.clone()),
            Box::new(Term::var(3)),
            Box::new(Term::var(0)),
        );
        let motive = Term::Ascript(
            Box::new(Term::lam(
                type1.clone(),
                Term::lam(eq_at_x.clone(), Term::var(1)),
            )),
            Box::new(Term::pi(type1.clone(), Term::pi(eq_at_x, type1.clone()))),
        );
        let step = crate::check::declare_def(
            &mut env,
            vec![],
            helper_ty,
            Term::lam(
                type1.clone(),
                Term::lam(
                    domain_eq,
                    Term::lam(
                        Term::var(1),
                        Term::J(
                            Box::new(motive),
                            Box::new(Term::var(0)),
                            Box::new(Term::var(1)),
                        ),
                    ),
                ),
            ),
        )
        .expect("step helper checks with a neutral X");
        let mut ctx = Context::new();
        ctx.push(Term::Eq(
            Box::new(type1.clone()),
            Box::new(type0.clone()),
            Box::new(type0.clone()),
        ));
        ctx.push(type0.clone());
        let term = Term::app(
            Term::app(
                Term::app(Term::const_(step, vec![]), type0.clone()),
                Term::var(1),
            ),
            Term::var(0),
        );
        assert_eq!(crate::check::infer(&env, &ctx, &term), Ok(type0.clone()));
        assert_eq!(whnf(&env, &ctx, &term), Term::var(0));
        assert_eq!(
            crate::check::check(
                &env,
                &ctx,
                &Term::Refl(Box::new(Term::var(0))),
                &Term::Eq(Box::new(type0), Box::new(term), Box::new(Term::var(0))),
            ),
            Ok(())
        );
        assert_eq!(env.trusted_base(), trust);
    }

    /// A typed evidence ascription leaves a non-refl J reducible. The result
    /// is syntactically the original Cast and J-witness schema, not merely
    /// convertible to it. A wrong-typed raw base must stay a neutral J.
    #[test]
    fn nonrefl_j_guard_preserves_reduct_and_refuses_ill_typed_raw_base() {
        let env = GlobalEnv::new();
        let trust = env.trusted_base();
        let type0 = Term::Type(Level::zero());
        let type1 = Term::Type(Level::zero().suc());
        let type2 = Term::Type(Level::zero().suc().suc());
        let carrier = type1.clone();
        let mut ctx = Context::new();
        let recorded_eq = Term::Eq(
            Box::new(carrier.clone()),
            Box::new(type0.clone()),
            Box::new(type0.clone()),
        );
        ctx.push(recorded_eq.clone());
        let evidence = Term::Ascript(Box::new(Term::var(0)), Box::new(recorded_eq.clone()));
        let proof_domain = Term::Eq(
            Box::new(weaken(&carrier, 1)),
            Box::new(weaken(&type0, 1)),
            Box::new(Term::var(0)),
        );
        let motive = Term::Ascript(
            Box::new(Term::lam(
                carrier.clone(),
                Term::lam(proof_domain.clone(), type1.clone()),
            )),
            Box::new(Term::pi(
                carrier.clone(),
                Term::pi(proof_domain.clone(), type2.clone()),
            )),
        );
        let base = type0.clone();
        let good = Term::J(
            Box::new(motive.clone()),
            Box::new(base.clone()),
            Box::new(evidence.clone()),
        );
        assert!(convert_type(
            &env,
            &ctx,
            &crate::check::infer(&env, &ctx, &good).expect("typed J"),
            &type1,
        ));

        let source = Term::app(
            Term::app(motive.clone(), type0.clone()),
            Term::Refl(Box::new(type0.clone())),
        );
        let target = Term::app(Term::app(motive.clone(), type0.clone()), evidence.clone());
        let family_at_y = Term::app(Term::app(weaken(&motive, 2), Term::var(1)), Term::var(0));
        let witness_motive = Term::Ascript(
            Box::new(Term::lam(
                carrier.clone(),
                Term::lam(
                    proof_domain.clone(),
                    Term::Eq(
                        Box::new(type2.clone()),
                        Box::new(weaken(&source, 2)),
                        Box::new(family_at_y),
                    ),
                ),
            )),
            Box::new(Term::pi(
                carrier.clone(),
                Term::pi(proof_domain, Term::Omega(Level::zero().suc().suc().suc())),
            )),
        );
        let witness = Term::J(
            Box::new(witness_motive),
            Box::new(Term::Refl(Box::new(source.clone()))),
            Box::new(Term::Ascript(
                Box::new(evidence.clone()),
                Box::new(recorded_eq),
            )),
        );
        let expected = Term::Cast(
            Box::new(source),
            Box::new(target),
            Box::new(witness),
            Box::new(base),
        );
        assert_eq!(
            crate::obs::j_reduce(&env, &ctx, &motive, &type0, &evidence),
            Some(expected),
            "well-typed reduct keeps the precise pre-repair Cast schema"
        );

        let wrong_base = type1;
        let raw = Term::J(
            Box::new(motive.clone()),
            Box::new(wrong_base.clone()),
            Box::new(evidence.clone()),
        );
        assert!(
            matches!(
                crate::check::infer(&env, &ctx, &raw),
                Err(crate::error::KernelError::TypeMismatch { .. })
            ),
            "wrong-typed raw J base must be refused as a type mismatch"
        );
        assert_eq!(whnf(&env, &ctx, &raw), raw, "ill-typed raw J stays neutral");
        assert_eq!(
            crate::obs::j_reduce(&env, &ctx, &motive, &wrong_base, &evidence),
            None,
            "without the guard this raw J would produce a Cast"
        );
        assert_eq!(env.trusted_base(), trust);
    }

    /// AC-2: the regularity arm still reduces, while a neutral cast stays
    /// neutral. Both are typed and pass through the public reducer.
    #[test]
    fn nested_cast_repair_preserves_regularity_and_neutral_cast() {
        let env = GlobalEnv::new();
        let trust = env.trusted_base();
        let a = Term::Type(Level::zero().suc());
        let value = Term::Type(Level::zero());
        let regular = Term::Cast(
            Box::new(a.clone()),
            Box::new(a.clone()),
            Box::new(Term::Refl(Box::new(a))),
            Box::new(value.clone()),
        );
        assert_eq!(
            crate::check::infer(&env, &Context::new(), &regular),
            Ok(Term::Type(Level::zero().suc()))
        );
        assert_eq!(whnf(&env, &Context::new(), &regular), value);

        let mut ctx = Context::new();
        ctx.push(Term::Type(Level::zero())); // A
        ctx.push(Term::Type(Level::zero())); // B
        ctx.push(Term::Eq(
            Box::new(Term::Type(Level::zero())),
            Box::new(Term::var(1)),
            Box::new(Term::var(0)),
        ));
        ctx.push(Term::var(2)); // t : A
        let stuck = Term::Cast(
            Box::new(Term::var(3)),
            Box::new(Term::var(2)),
            Box::new(Term::var(1)),
            Box::new(Term::var(0)),
        );
        assert_eq!(crate::check::infer(&env, &ctx, &stuck), Ok(Term::var(2)));
        assert_eq!(whnf(&env, &ctx, &stuck), stuck);
        assert_eq!(env.trusted_base(), trust);
    }

    /// Durable reducer-work invariant: a stuck component is reduced once,
    /// even when conversion defers its head δ. MEASURED: reducer entries at
    /// depths 16/32/64 across every nested-consumer arm, against public whnf
    /// on the identical neutral term. CLAIMED: conversion's deferral adds no
    /// exponential work on nested stuck components. GAP: entry counts do not
    /// measure allocation, nor independent computation inside a consumer.
    /// Cast tests *both type components* as deep neutral projection chains;
    /// `Cast^k` itself already repeats conversion within public `whnf`.
    #[test]
    fn stuck_nested_components_take_linear_reducer_entries() {
        let env = GlobalEnv::new();
        let mut ctx = Context::new();
        ctx.push(Term::Type(Level::zero()));
        for shape in ["proj1", "proj2", "elim", "quot", "eq", "cast"] {
            for k in [16, 32, 64] {
                let mut term = Term::var(0);
                for _ in 0..k {
                    term = match shape {
                        "proj1" => Term::proj1(term),
                        "proj2" => Term::proj2(term),
                        "elim" => Term::Elim {
                            fam: GlobalId(9000),
                            level_args: vec![],
                            params: vec![],
                            motive: Box::new(Term::var(1)),
                            methods: vec![],
                            indices: vec![],
                            scrut: Box::new(term),
                        },
                        "quot" => Term::QuotElim {
                            motive: Box::new(Term::var(1)),
                            method: Box::new(Term::var(1)),
                            respect: Box::new(Term::var(1)),
                            scrut: Box::new(term),
                        },
                        "eq" => Term::Eq(
                            Box::new(term),
                            Box::new(Term::var(1)),
                            Box::new(Term::var(2)),
                        ),
                        // Both Cast types carry k nested stuck projectees.
                        "cast" => Term::proj2(term),
                        _ => unreachable!(),
                    };
                }
                if shape == "proj2" {
                    // This deep neutral projectee can arise from a checked
                    // Σ-field chain, not only from a raw reducer probe.
                    let mut field_type = Term::Type(Level::zero());
                    for _ in 0..k {
                        field_type = Term::sigma(Term::Type(Level::zero()), field_type);
                    }
                    let mut typed_ctx = Context::new();
                    typed_ctx.push(field_type);
                    assert_eq!(
                        crate::check::infer(&env, &typed_ctx, &term).expect("nested Σ projection"),
                        Term::Type(Level::zero())
                    );
                }
                if shape == "cast" {
                    let mut other = Term::var(0);
                    for _ in 0..k {
                        other = Term::proj1(other);
                    }
                    term = Term::Cast(
                        Box::new(term),
                        Box::new(other),
                        Box::new(Term::var(1)),
                        Box::new(Term::var(2)),
                    );
                }
                delta_probe::reset();
                let public = whnf(&env, &ctx, &term);
                let public_count = delta_probe::reducer_entries();
                delta_probe::reset();
                let deferred = whnf_defer_head_delta(&env, &ctx, &term).0;
                let deferred_count = delta_probe::reducer_entries();
                delta_probe::reset();
                let full = whnf_progress_for_conversion(&env, &ctx, &term).0;
                let full_count = delta_probe::reducer_entries();
                assert_eq!(public, deferred, "deferred {shape} depth {k}");
                assert_eq!(public, full, "full {shape} depth {k}");
                assert!(
                    public_count > k,
                    "public reducer must reach the nested site"
                );
                for (mode, entries) in [("deferred", deferred_count), ("full", full_count)] {
                    assert!(
                        entries <= public_count * 2 && entries <= k * 6 + 8,
                        "{shape} depth {k}: {mode} {entries} vs public {public_count} entries"
                    );
                }
            }
        }
    }

    #[test]
    fn level_semilattice_eq() {
        assert!(level_eq(&Level::zero(), &Level::zero()));
        assert!(level_eq(
            &Level::zero().max(Level::suc(Level::zero())),
            &Level::suc(Level::zero())
        ));
        assert!(level_eq(
            &Level::suc(Level::zero()).max(Level::Zero),
            &Level::suc(Level::zero())
        ));
        assert!(level_eq(&Level::zero().max(Level::zero()), &Level::zero())); // idempotent
        assert!(!level_eq(&Level::zero(), &Level::suc(Level::zero())));
    }

    // --- BLOCKER 1 regression: distinct level variables must not collapse ---
    // (Architect review on dec_2hnhhdb7mrxze.) The old domination test dropped
    // `max`-atoms by offset ignoring atom identity, so `max (suc u) v`
    // normalized to `suc u`. Distinct variables are incomparable.

    #[test]
    fn level_max_two_distinct_vars_do_not_collapse() {
        let u = Level::Var(LevelVar(0));
        let v = Level::Var(LevelVar(1));
        // max u v  must NOT equal u or v (they are distinct, incomparable vars).
        assert!(!level_eq(&u.clone().max(v.clone()), &u));
        assert!(!level_eq(&u.clone().max(v.clone()), &v));
        // max (suc u) v  must NOT equal suc u (v may exceed u).
        assert!(!level_eq(&u.clone().suc().max(v.clone()), &u.clone().suc()));
    }

    #[test]
    fn level_max_same_var_higher_offset_dominates() {
        // max (suc u) u = suc u  — same variable, higher offset absorbs lower.
        let u = Level::Var(LevelVar(0));
        assert!(level_eq(&u.clone().suc().max(u.clone()), &u.clone().suc()));
        // max u u = u  (idempotent, same variable).
        assert!(level_eq(&u.clone().max(u.clone()), &u));
    }

    #[test]
    fn level_max_zero_absorbed_by_var_at_same_offset() {
        // max (suc^n v) (suc^n 0) = suc^n v  — Zero absorbed by a Var at the
        // same offset (the `max ℓ 0 = ℓ` law at a non-zero offset).
        let v = Level::Var(LevelVar(2));
        assert!(level_eq(
            &v.clone().suc().max(Level::zero().suc()),
            &v.clone().suc()
        ));
    }

    #[test]
    fn level_equiv_reproduction_max_suc_u_v() {
        // The Architect's exact reproduction: equiv(max (suc u) v, suc u) must
        // be FALSE. (At u:=0, v:=5, `max 1 5 = 5 != 1`.)
        let u = Level::Var(LevelVar(0));
        let v = Level::Var(LevelVar(1));
        assert!(!u.clone().suc().max(v).equiv(&u.clone().suc()));
    }

    #[test]
    fn beta_whnf() {
        let env = GlobalEnv::new();
        let ctx = Context::new();
        // (λ x. x) y  ⇝  y   (x at index 0, y a free var 0 in empty ctx)
        let redex = Term::app(
            Term::lam(Term::Type(Level::zero()), Term::var(0)),
            Term::Type(Level::zero()),
        );
        assert_eq!(whnf(&env, &ctx, &redex), Term::Type(Level::zero()));
    }

    #[test]
    fn sigma_beta_whnf() {
        let env = GlobalEnv::new();
        let ctx = Context::new();
        let pair = Term::pair(Term::Type(Level::zero()), Term::Omega(Level::zero()));
        assert_eq!(
            whnf(&env, &ctx, &Term::proj1(pair.clone())),
            Term::Type(Level::zero())
        );
        assert_eq!(
            whnf(&env, &ctx, &Term::proj2(pair)),
            Term::Omega(Level::zero())
        );
    }

    #[test]
    fn pi_eta_convert() {
        let env = GlobalEnv::new();
        let ctx = Context::new();
        // f : (x:A)→B  in context; f ≡ λx. f x  at the Π-type.
        let a = Term::Type(Level::zero());
        let b = Term::Type(Level::suc(Level::zero()));
        let pi_ty = Term::pi(a.clone(), b.clone());
        // context: f at index 0 with type (x:A)→B
        let mut c = ctx.clone();
        c.push(pi_ty.clone());
        let f = Term::var(0);
        let eta = Term::lam(a.clone(), Term::app(Term::var(1), Term::var(0))); // λx. f x (f at 1, x at 0)
        assert!(convert(&env, &c, &pi_ty, &f, &eta));
        assert!(convert(&env, &c, &pi_ty, &eta, &f));
    }

    #[test]
    fn sigma_eta_convert() {
        let env = GlobalEnv::new();
        let ctx = Context::new();
        let a = Term::Type(Level::zero());
        let b = Term::Type(Level::suc(Level::zero()));
        let sig_ty = Term::sigma(a.clone(), b.clone());
        let mut c = ctx.clone();
        c.push(sig_ty.clone());
        let p = Term::var(0);
        let eta = Term::pair(Term::proj1(p.clone()), Term::proj2(p.clone()));
        assert!(convert(&env, &c, &sig_ty, &p, &eta));
    }

    fn beta_identity(domain: Term, argument: Term) -> Term {
        Term::app(Term::lam(domain, Term::var(0)), argument)
    }

    fn cast_term(a: Term, b: Term, e: Term, t: Term) -> Term {
        Term::Cast(Box::new(a), Box::new(b), Box::new(e), Box::new(t))
    }

    fn quotient_elim_term(motive: Term, method: Term, respect: Term, scrut: Term) -> Term {
        Term::QuotElim {
            motive: Box::new(motive),
            method: Box::new(method),
            respect: Box::new(respect),
            scrut: Box::new(scrut),
        }
    }

    fn assert_structural_verdict(
        env: &GlobalEnv,
        ctx: &Context,
        left: Term,
        right: Term,
        expected: bool,
        field: &str,
    ) {
        assert_ne!(left, right, "{field} control must avoid syntactic equality");
        assert_eq!(
            conv_struct_path(env, ctx, &left, &right, &[]),
            expected,
            "unexpected {field} verdict left-to-right"
        );
        assert_eq!(
            conv_struct_path(env, ctx, &right, &left, &[]),
            expected,
            "unexpected {field} verdict right-to-left"
        );
    }

    /// Durable invariant (`16 §6`): `Trunc` is congruent exactly when its
    /// interior is; a distinct universe remains distinct.
    #[test]
    fn trunc_congruence_accepts_convertible_interior_and_rejects_distinct_interior() {
        let env = GlobalEnv::new();
        let ctx = Context::new();
        let type_zero = Term::Type(Level::zero());
        let type_one = Term::Type(Level::suc(Level::zero()));
        let beta_type_zero = beta_identity(type_one.clone(), type_zero.clone());

        assert!(convert_type(
            &env,
            &ctx,
            &Term::Trunc(Box::new(beta_type_zero)),
            &Term::Trunc(Box::new(type_zero.clone())),
        ));
        assert!(!convert_type(
            &env,
            &ctx,
            &Term::Trunc(Box::new(type_zero)),
            &Term::Trunc(Box::new(type_one)),
        ));
    }

    /// Durable invariant (`17 §3.3`, §3.6): Omega congruence uses semantic
    /// level equality, while non-equivalent levels remain distinct.
    #[test]
    fn omega_congruence_accepts_level_equivalence_and_rejects_distinct_levels() {
        let env = GlobalEnv::new();
        let ctx = Context::new();
        let level = Level::Var(LevelVar(0));

        assert!(convert_type(
            &env,
            &ctx,
            &Term::Omega(level.clone().max(Level::zero())),
            &Term::Omega(level),
        ));
        assert!(!convert_type(
            &env,
            &ctx,
            &Term::Omega(Level::zero()),
            &Term::Omega(Level::suc(Level::zero())),
        ));
    }

    /// Durable invariant (`16 §5`, `17 §3.3`): quotient congruence accepts a
    /// reducible relation and independently rejects a changed carrier or
    /// relation.
    #[test]
    fn quotient_congruence_compares_carrier_and_relation_directionally() {
        let env = GlobalEnv::new();
        let carrier = Term::Type(Level::zero());
        let other_carrier = Term::Type(Level::suc(Level::zero()));
        let relation_type = Term::pi(
            carrier.clone(),
            Term::pi(carrier.clone(), Term::Omega(Level::zero())),
        );
        let mut ctx = Context::new();
        ctx.push(relation_type.clone());
        ctx.push(relation_type);
        let reducible_relation =
            beta_identity(ctx.lookup(0).expect("relation type").clone(), Term::var(0));

        let quotient = |a, r| {
            // Structural-congruence fixture: the third proof is ignored after
            // admission and cannot change the carrier/relation comparison.
            Term::Quot(Box::new(a), Box::new(r), Box::new(Term::var(0)))
        };
        assert!(convert_type(
            &env,
            &ctx,
            &quotient(carrier.clone(), reducible_relation),
            &quotient(carrier.clone(), Term::var(0)),
        ));
        assert!(!convert_type(
            &env,
            &ctx,
            &quotient(carrier.clone(), Term::var(0)),
            &quotient(other_carrier, Term::var(0)),
        ));
        assert!(!convert_type(
            &env,
            &ctx,
            &quotient(carrier.clone(), Term::var(0)),
            &quotient(carrier, Term::var(1)),
        ));
    }

    /// Durable structural-path pin (`16 §3.1`, §8.2): neutral Cast skips
    /// the proof fixed at Ω by formation. This synthetic fixture isolates
    /// raw congruence; the checked integration test establishes typed reach.
    #[test]
    fn cast_congruence_skips_proof_and_compares_other_fields_directionally() {
        let env = GlobalEnv::new();
        let mut ctx = Context::new();
        for _ in 0..10 {
            ctx.push(Term::Type(Level::zero()));
        }
        let level = Level::Var(LevelVar(0));
        let omega = Term::Omega(level.clone());
        let omega_max_zero = Term::Omega(level.max(Level::zero()));
        let (a, b, e, t, other) = (
            Term::var(9),
            Term::var(8),
            Term::var(7),
            Term::var(6),
            Term::var(5),
        );

        for (field, left, right) in [
            (
                "Cast source type A",
                cast_term(omega_max_zero.clone(), b.clone(), e.clone(), t.clone()),
                cast_term(omega.clone(), b.clone(), e.clone(), t.clone()),
            ),
            (
                "Cast target type B",
                cast_term(a.clone(), omega_max_zero, e.clone(), t.clone()),
                cast_term(a.clone(), omega, e.clone(), t.clone()),
            ),
            (
                "Cast equality proof e",
                cast_term(a.clone(), b.clone(), other.clone(), t.clone()),
                cast_term(a.clone(), b.clone(), e.clone(), t.clone()),
            ),
            (
                "Cast value t",
                cast_term(
                    a.clone(),
                    b.clone(),
                    e.clone(),
                    beta_identity(Term::Type(Level::zero()), t.clone()),
                ),
                cast_term(a.clone(), b.clone(), e.clone(), t.clone()),
            ),
        ] {
            assert_structural_verdict(&env, &ctx, left, right, true, field);
        }
    }

    /// Durable structural-path negative control (`16 §3.1`, §8.2): even
    /// with an irrelevant Cast proof, independently changing A, B, or t
    /// must not make the syntactic Cast fields congruent. These deliberately
    /// synthetic terms isolate the raw arm; genuinely distinct B endpoints
    /// cannot both inhabit a shared result type for a typed `convert` call.
    #[test]
    fn cast_congruence_retains_source_target_and_value() {
        let env = GlobalEnv::new();
        let mut ctx = Context::new();
        for _ in 0..10 {
            ctx.push(Term::Type(Level::zero()));
        }
        let (a, b, e, t, other) = (
            Term::var(9),
            Term::var(8),
            Term::var(7),
            Term::var(6),
            Term::var(5),
        );
        let baseline = cast_term(a.clone(), b.clone(), e.clone(), t.clone());
        for (field, changed) in [
            (
                "Cast source type A",
                cast_term(other.clone(), b.clone(), e.clone(), t.clone()),
            ),
            (
                "Cast target type B",
                cast_term(a.clone(), other.clone(), e.clone(), t.clone()),
            ),
            ("Cast value t", cast_term(a, b, e, other)),
        ] {
            assert_structural_verdict(&env, &ctx, baseline.clone(), changed, false, field);
        }
    }

    /// Durable invariant (`16 §5`): quotient-class congruence compares only
    /// representatives. A reducible representative accepts; distinct open
    /// representatives reject rather than acquiring relatedness implicitly.
    #[test]
    fn quotient_class_congruence_compares_representatives_only() {
        let env = GlobalEnv::new();
        let representative_type = Term::Type(Level::zero());
        let mut ctx = Context::new();
        ctx.push(representative_type.clone());
        ctx.push(representative_type.clone());
        let reducible_representative = beta_identity(representative_type, Term::var(0));

        assert!(conv_struct_path(
            &env,
            &ctx,
            &Term::QuotClass(Box::new(reducible_representative)),
            &Term::QuotClass(Box::new(Term::var(0))),
            &[],
        ));
        assert!(!conv_struct_path(
            &env,
            &ctx,
            &Term::QuotClass(Box::new(Term::var(0))),
            &Term::QuotClass(Box::new(Term::var(1))),
            &[],
        ));
    }

    /// Durable invariant (`16 §5`, `17 §3.3`): a neutral QuotElim compares
    /// motive, method, respect proof, and scrutinee structurally. Every field
    /// has a non-syntactic acceptance and a bidirectional lone-field reject.
    #[test]
    fn quotient_elim_congruence_compares_all_four_fields_directionally() {
        let env = GlobalEnv::new();
        let mut ctx = Context::new();
        for _ in 0..12 {
            ctx.push(Term::Type(Level::zero()));
        }
        let (motive, method, respect, scrut, other) = (
            Term::var(11),
            Term::var(10),
            Term::var(9),
            Term::var(8),
            Term::var(7),
        );
        let beta = |term| beta_identity(Term::Type(Level::zero()), term);
        let level = Level::Var(LevelVar(0));
        let scrut_left = Term::app(Term::var(6), Term::Omega(level.clone().max(Level::zero())));
        let scrut_right = Term::app(Term::var(6), Term::Omega(level));

        for (field, left, right) in [
            (
                "QuotElim motive",
                quotient_elim_term(
                    beta(motive.clone()),
                    method.clone(),
                    respect.clone(),
                    scrut.clone(),
                ),
                quotient_elim_term(
                    motive.clone(),
                    method.clone(),
                    respect.clone(),
                    scrut.clone(),
                ),
            ),
            (
                "QuotElim method",
                quotient_elim_term(
                    motive.clone(),
                    beta(method.clone()),
                    respect.clone(),
                    scrut.clone(),
                ),
                quotient_elim_term(
                    motive.clone(),
                    method.clone(),
                    respect.clone(),
                    scrut.clone(),
                ),
            ),
            (
                "QuotElim respect proof",
                quotient_elim_term(
                    motive.clone(),
                    method.clone(),
                    beta(respect.clone()),
                    scrut.clone(),
                ),
                quotient_elim_term(
                    motive.clone(),
                    method.clone(),
                    respect.clone(),
                    scrut.clone(),
                ),
            ),
            (
                "QuotElim scrutinee",
                quotient_elim_term(motive.clone(), method.clone(), respect.clone(), scrut_left),
                quotient_elim_term(motive.clone(), method.clone(), respect.clone(), scrut_right),
            ),
        ] {
            assert_structural_verdict(&env, &ctx, left, right, true, field);
        }

        let baseline = quotient_elim_term(
            motive.clone(),
            method.clone(),
            respect.clone(),
            scrut.clone(),
        );
        for (field, changed) in [
            (
                "QuotElim motive",
                quotient_elim_term(
                    other.clone(),
                    method.clone(),
                    respect.clone(),
                    scrut.clone(),
                ),
            ),
            (
                "QuotElim method",
                quotient_elim_term(
                    motive.clone(),
                    other.clone(),
                    respect.clone(),
                    scrut.clone(),
                ),
            ),
            (
                "QuotElim respect proof",
                quotient_elim_term(motive.clone(), method.clone(), other.clone(), scrut.clone()),
            ),
            (
                "QuotElim scrutinee",
                quotient_elim_term(motive, method, respect, other),
            ),
        ] {
            assert_structural_verdict(&env, &ctx, baseline.clone(), changed, false, field);
        }
    }

    /// Durable invariant: heterogeneous heads remain fail-closed after adding
    /// the two same-former congruence arms.
    #[test]
    fn cast_and_quotient_elim_heterogeneous_heads_stay_distinct() {
        let env = GlobalEnv::new();
        let mut ctx = Context::new();
        for _ in 0..4 {
            ctx.push(Term::Type(Level::zero()));
        }
        let cast = cast_term(Term::var(3), Term::var(2), Term::var(1), Term::var(0));
        let elim = quotient_elim_term(Term::var(3), Term::var(2), Term::var(1), Term::var(0));
        assert!(!conv_struct_path(&env, &ctx, &cast, &elim, &[]));
        assert!(!conv_struct_path(&env, &ctx, &elim, &cast, &[]));
    }

    /// Durable invariant (`16 §6`): structural `TruncProj` congruence recurses
    /// through its sole introduction operand; distinct open operands reject.
    #[test]
    fn trunc_proj_congruence_accepts_convertible_interior_and_rejects_distinct_interior() {
        let env = GlobalEnv::new();
        let mut ctx = Context::new();
        let type_zero = Term::Type(Level::zero());
        ctx.push(type_zero.clone());
        ctx.push(type_zero.clone());
        let beta_var_zero = beta_identity(type_zero, Term::var(0));

        assert!(conv_struct_path(
            &env,
            &ctx,
            &Term::TruncProj(Box::new(beta_var_zero)),
            &Term::TruncProj(Box::new(Term::var(0))),
            &[],
        ));
        assert!(!conv_struct_path(
            &env,
            &ctx,
            &Term::TruncProj(Box::new(Term::var(0))),
            &Term::TruncProj(Box::new(Term::var(1))),
            &[],
        ));
    }

    // ===== Recursive-head totality: δ-origin ledger observation matrix =====
    //
    // The path-local no-progress δ-origin ledger is exercised through its
    // observable events — reached δ unfold, pre-whnf capture, successful ι,
    // refusal — on the canonical distinct-recursive-`map` fixture that motivated
    // it. The `delta_probe` counters are compiled only under `cfg(test)`; the
    // production path carries zero instrumentation. These are the counter-level
    // twin of the integration file's 2 MiB normal-exit black-box contract.
    //
    // Traceability. Durable black-box twin:
    // `conformance/kernel/conversion/seed-conversion.md`,
    // `delta-distinct-recursive-heads-stuck` (promise class: durable invariant).
    // Governing spec: `17 §3.5` (distinct recursive-identity boundary) and
    // `17 §5` obligation 3 (cross-identity symbolic retry is not SCT-certified).
    // SCT itself is `17 §4` and is explicitly NOT this rule. Carriers/values are
    // the seed's well-typed `Bool`/`not`/`true`/`false` (`Type 0` inhabitants),
    // each checked well-typed by `assert_typed` before conversion. This is
    // authored traceability, not an executable scan of repository text.

    use crate::check::{
        declare_def, declare_inductive, declare_postulate, declare_recursive_group, CtorSpec,
        InductiveSpec,
    };

    const LU: LevelVar = LevelVar(0);

    fn lu() -> Level {
        Level::Var(LU)
    }
    fn zero() -> Level {
        Level::zero()
    }
    fn type0() -> Term {
        Term::Type(Level::zero())
    }

    fn cref_at(id: GlobalId, level: Level) -> Term {
        Term::Const {
            id,
            level_args: vec![level],
        }
    }
    fn cref0(id: GlobalId) -> Term {
        Term::Const {
            id,
            level_args: vec![],
        }
    }
    fn list_at(list: GlobalId, level: Level, element: Term) -> Term {
        Term::app(Term::indformer(list, vec![level]), element)
    }

    fn declare_list(env: &mut GlobalEnv) -> (GlobalId, GlobalId, GlobalId) {
        let list = declare_inductive(env, |list| InductiveSpec {
            level_params: vec![LU],
            params: vec![Term::Type(lu())],
            indices: vec![],
            level: lu(),
            constructors: vec![
                CtorSpec {
                    args: vec![],
                    target_indices: vec![],
                },
                CtorSpec {
                    args: vec![Term::var(0), list_at(list, lu(), Term::var(1))],
                    target_indices: vec![],
                },
            ],
        })
        .expect("List admission");
        let constructors = &env.inductive(list).expect("List lookup").constructors;
        (list, constructors[0].id, constructors[1].id)
    }

    fn map_type(list: GlobalId) -> Term {
        let type_u = Term::Type(lu());
        Term::pi(
            type_u.clone(),
            Term::pi(
                type_u,
                Term::pi(
                    Term::pi(Term::var(1), Term::var(1)),
                    Term::pi(
                        list_at(list, lu(), Term::var(2)),
                        list_at(list, lu(), Term::var(2)),
                    ),
                ),
            ),
        )
    }

    /// `map` body whose recursive edge targets `rec_target` (its own id for the
    /// self-recursive forms, or an already-declared const for the delegating
    /// control). When `dup` is set the cons method emits the mapped head TWICE
    /// (`Cons (f head) (Cons (f head) rec)`) — a genuinely different, still
    /// well-typed constructor equation, i.e. a different function from `map`.
    fn map_body_gen(
        list: GlobalId,
        nil: GlobalId,
        cons: GlobalId,
        rec_target: GlobalId,
        dup: bool,
    ) -> Term {
        let type_u = Term::Type(lu());
        let list_a = list_at(list, lu(), Term::var(3));
        let list_b_under_motive = list_at(list, lu(), Term::var(3));
        let motive = Term::Ascript(
            Box::new(Term::lam(list_a.clone(), list_b_under_motive)),
            Box::new(Term::pi(list_a, type_u.clone())),
        );
        let nil_b = Term::app(Term::constructor(nil, vec![lu()]), Term::var(2));
        // `f head` (identical, well-typed) in both variants.
        let head_image = Term::app(Term::var(4), Term::var(2));
        // The self/delegated recursion on the tail (`rec_target A B f xs`).
        let rec_call = Term::app(
            Term::app(
                Term::app(
                    Term::app(cref_at(rec_target, lu()), Term::var(6)),
                    Term::var(5),
                ),
                Term::var(4),
            ),
            Term::var(1),
        );
        // `Cons var5 (f head) <tail>`.
        let one_cons = |tail: Term| {
            Term::app(
                Term::app(
                    Term::app(Term::constructor(cons, vec![lu()]), Term::var(5)),
                    head_image.clone(),
                ),
                tail,
            )
        };
        let cons_body = if dup {
            one_cons(one_cons(rec_call))
        } else {
            one_cons(rec_call)
        };
        let cons_method = Term::lam(
            Term::var(3),
            Term::lam(
                list_at(list, lu(), Term::var(4)),
                Term::lam(list_at(list, lu(), Term::var(4)), cons_body),
            ),
        );
        let elim = Term::Elim {
            fam: list,
            level_args: vec![lu()],
            params: vec![Term::var(3)],
            motive: Box::new(motive),
            methods: vec![nil_b, cons_method],
            indices: vec![],
            scrut: Box::new(Term::var(0)),
        };
        Term::lam(
            type_u.clone(),
            Term::lam(
                type_u,
                Term::lam(
                    Term::pi(Term::var(1), Term::var(1)),
                    Term::lam(list_at(list, lu(), Term::var(2)), elim),
                ),
            ),
        )
    }

    /// The plain self-recursive `map` (`f head`).
    fn declare_map(env: &mut GlobalEnv, list: GlobalId, nil: GlobalId, cons: GlobalId) -> GlobalId {
        let ty = map_type(list);
        declare_recursive_group(env, vec![(vec![LU], ty)], |ids| {
            vec![map_body_gen(list, nil, cons, ids[0], false)]
        })
        .expect("recursive map must be SCT-admitted")[0]
    }

    /// Control 1: a separately SCT-admitted self-recursive map whose constructor
    /// equation genuinely differs (emits each mapped element twice), so it is a
    /// different function from `map`, not a source-isomorphic copy.
    fn declare_map_twice(
        env: &mut GlobalEnv,
        list: GlobalId,
        nil: GlobalId,
        cons: GlobalId,
    ) -> GlobalId {
        let ty = map_type(list);
        declare_recursive_group(env, vec![(vec![LU], ty)], |ids| {
            vec![map_body_gen(list, nil, cons, ids[0], true)]
        })
        .expect("double-image map must be SCT-admitted")[0]
    }

    /// Control 2: a separately declared map whose recursive edge references
    /// `target` (an already-declared map) rather than itself, so its unfolded
    /// body is identical to `target`'s and the open comparison must be `true`.
    fn declare_map_delegating(
        env: &mut GlobalEnv,
        list: GlobalId,
        nil: GlobalId,
        cons: GlobalId,
        target: GlobalId,
    ) -> GlobalId {
        let ty = map_type(list);
        declare_def(
            env,
            vec![LU],
            ty,
            map_body_gen(list, nil, cons, target, false),
        )
        .expect("delegating map admission")
    }

    /// `Nil` at element-type `ty`, monomorphic at level 0.
    fn nil_val(nil: GlobalId, ty: Term) -> Term {
        Term::app(Term::constructor(nil, vec![zero()]), ty)
    }
    /// `Cons ty head tail`, monomorphic at level 0.
    fn cons_val(cons: GlobalId, ty: Term, head: Term, tail: Term) -> Term {
        Term::app(
            Term::app(Term::app(Term::constructor(cons, vec![zero()]), ty), head),
            tail,
        )
    }
    /// `map<self> A B f xs`, monomorphic at level 0.
    fn map_apply(self_id: GlobalId, a: Term, b: Term, f: Term, xs: Term) -> Term {
        Term::app(
            Term::app(Term::app(Term::app(cref_at(self_id, zero()), a), b), f),
            xs,
        )
    }
    // ---- Well-typed Type-0 carriers/values (the seed's `Bool`/`not`) ----
    // The level-zero `map` requires its `A`/`B` arguments to inhabit `Type 0`.
    // `Term::Type(Level::zero())` does NOT (it inhabits `Type (suc 0)`), so the
    // normative carriers are a declared `Bool : Type 0` with `true`/`false`
    // values and `not : Bool -> Bool` — matching
    // `conformance/kernel/conversion/seed-conversion.md`
    // (`delta-distinct-recursive-heads-stuck`).

    /// `Bool : Type 0` with constructors `false` (0) and `true` (1).
    fn declare_bool(env: &mut GlobalEnv) -> (GlobalId, GlobalId, GlobalId) {
        let b = declare_inductive(env, |_b| InductiveSpec {
            level_params: vec![],
            params: vec![],
            indices: vec![],
            level: Level::zero(),
            constructors: vec![
                CtorSpec {
                    args: vec![],
                    target_indices: vec![],
                },
                CtorSpec {
                    args: vec![],
                    target_indices: vec![],
                },
            ],
        })
        .expect("Bool admission");
        let ctors = &env.inductive(b).expect("Bool lookup").constructors;
        (b, ctors[0].id, ctors[1].id)
    }
    fn declare_nat_for_iota(env: &mut GlobalEnv) -> (GlobalId, GlobalId, GlobalId) {
        let nat = declare_inductive(env, |nat| InductiveSpec {
            level_params: vec![],
            params: vec![],
            indices: vec![],
            level: Level::zero(),
            constructors: vec![
                CtorSpec {
                    args: vec![],
                    target_indices: vec![],
                },
                CtorSpec {
                    args: vec![Term::indformer(nat, vec![])],
                    target_indices: vec![],
                },
            ],
        })
        .expect("Nat admission");
        let ctors = &env.inductive(nat).expect("Nat lookup").constructors;
        (nat, ctors[0].id, ctors[1].id)
    }

    /// `Bool` as a type term (`Type 0` inhabitant).
    fn bool_ty(bool_id: GlobalId) -> Term {
        Term::indformer(bool_id, vec![])
    }
    /// A nullary `Bool` constructor as a value.
    fn bool_ctor(id: GlobalId) -> Term {
        Term::constructor(id, vec![])
    }
    /// `not : Bool -> Bool` (`not false = true`, `not true = false`).
    fn declare_not(
        env: &mut GlobalEnv,
        bool_id: GlobalId,
        false_id: GlobalId,
        true_id: GlobalId,
    ) -> GlobalId {
        let bt = bool_ty(bool_id);
        let motive = Term::Ascript(
            Box::new(Term::lam(bt.clone(), bt.clone())),
            Box::new(Term::pi(bt.clone(), Term::Type(Level::zero()))),
        );
        let body = Term::lam(
            bt.clone(),
            Term::Elim {
                fam: bool_id,
                level_args: vec![],
                params: vec![],
                motive: Box::new(motive),
                methods: vec![bool_ctor(true_id), bool_ctor(false_id)],
                indices: vec![],
                scrut: Box::new(Term::var(0)),
            },
        );
        declare_def(env, vec![], Term::pi(bt.clone(), bt), body).expect("not admission")
    }

    /// Positive typing/admission observation: the fixture is well-typed BEFORE
    /// it is fed to `convert`/`convert_type` (which accept raw terms and do not
    /// establish typing), so a green verdict is over a normative input.
    fn assert_typed(env: &GlobalEnv, ctx: &Context, t: &Term) {
        assert!(
            crate::check::infer(env, ctx, t).is_ok(),
            "fixture must be well-typed before conversion; infer error: {:?}",
            crate::check::infer(env, ctx, t).err()
        );
    }

    /// Case 2 (zero δ unfold): two applications of the SAME recursive `map`
    /// close via the same-`Const`/spine fast path. The load-bearing assertion is
    /// `unfolds() == 0` — a CAUSAL count at the `unfold_const` edge, so it
    /// genuinely establishes that the recursive head was never δ-expanded (the
    /// distinct-head `captures()` proxy could not: it is blind to a same-head
    /// unfold). A β-redex third argument (vs its contractum) keeps it off the
    /// raw syntactic-identity path, so the spine path is what closes it.
    #[test]
    fn framed_case2_same_const_spine_does_zero_delta_unfold() {
        let mut env = GlobalEnv::new();
        let (list, nil, cons) = declare_list(&mut env);
        let map_f = declare_map(&mut env, list, nil, cons);
        let (bool_id, false_id, true_id) = declare_bool(&mut env);
        let not = declare_not(&mut env, bool_id, false_id, true_id);
        let bt = bool_ty(bool_id);
        let ctx = Context::new();
        let a = map_apply(
            map_f,
            bt.clone(),
            bt.clone(),
            cref0(not),
            nil_val(nil, bt.clone()),
        );
        // Same spine (same `map_f`, same `not`), differing only in the list
        // argument by a type ASCRIPTION — convertible via the ascription arm
        // (α/strip, no δ), and both well-typed. This keeps the pair off the raw
        // syntactic-identity path while performing zero δ unfold.
        let ascribed_nil = Term::Ascript(
            Box::new(nil_val(nil, bt.clone())),
            Box::new(list_at(list, zero(), bt.clone())),
        );
        let b = map_apply(map_f, bt.clone(), bt.clone(), cref0(not), ascribed_nil);
        assert_ne!(a, b, "must not be caught by the raw syntactic fast path");
        assert_typed(&env, &ctx, &a);
        assert_typed(&env, &ctx, &b);
        delta_probe::reset();
        assert!(convert_type(&env, &ctx, &a, &b));
        assert_eq!(
            delta_probe::unfolds(),
            0,
            "same-Const spine must perform zero δ unfolds (causal, not the capture proxy)"
        );
        assert_eq!(
            delta_probe::captures(),
            0,
            "successful same-Const spine captures no δ-retry origin"
        );
        assert_eq!(delta_probe::iotas(), 0, "case 2 performs no ι reduction");
        assert_eq!(delta_probe::refusals(), 0);
    }

    /// Durable invariant (`17 §3.3`, §3.5): β can reveal the same recursive
    /// head after the old pre-whnf spine check. Compare its arguments before
    /// unfolding δ; this is the closed-Nil instance of the public conversion
    /// path, not a source-shape assertion.
    #[test]
    fn beta_reveals_same_head_and_spine_converts_without_delta() {
        let mut env = GlobalEnv::new();
        let (list, nil, cons) = declare_list(&mut env);
        let map = declare_map(&mut env, list, nil, cons);
        let (bool_id, false_id, true_id) = declare_bool(&mut env);
        let not = declare_not(&mut env, bool_id, false_id, true_id);
        let bt = bool_ty(bool_id);
        let list_bool = list_at(list, zero(), bt.clone());
        let original = map_apply(map, bt.clone(), bt.clone(), cref0(not), nil_val(nil, bt));
        let beta_hidden = Term::app(
            Term::Ascript(
                Box::new(Term::lam(list_bool.clone(), Term::var(0))),
                Box::new(Term::pi(list_bool.clone(), list_bool.clone())),
            ),
            original.clone(),
        );
        let ascribed = Term::Ascript(Box::new(original), Box::new(list_bool));
        let ctx = Context::new();
        assert_typed(&env, &ctx, &beta_hidden);
        assert_typed(&env, &ctx, &ascribed);
        delta_probe::reset();
        assert!(convert_type(&env, &ctx, &beta_hidden, &ascribed));
        assert_eq!(
            delta_probe::unfolds(),
            0,
            "β-revealed shared head must retain δ deferral"
        );
        assert_eq!(delta_probe::refusals(), 0);
    }

    /// Deferred δ applies only at the outer head: a transparent function
    /// inside an ι scrutinee must still unfold and expose its constructor.
    #[test]
    fn deferred_outer_head_keeps_full_delta_in_eliminator_scrutinee() {
        let mut env = GlobalEnv::new();
        let (bool_id, false_id, true_id) = declare_bool(&mut env);
        let not = declare_not(&mut env, bool_id, false_id, true_id);
        let bt = bool_ty(bool_id);
        let motive = Term::Ascript(
            Box::new(Term::lam(bt.clone(), bt.clone())),
            Box::new(Term::pi(bt.clone(), Term::Type(Level::zero()))),
        );
        let scrut = Term::app(cref0(not), bool_ctor(true_id));
        let elim = Term::Elim {
            fam: bool_id,
            level_args: vec![],
            params: vec![],
            motive: Box::new(motive),
            methods: vec![bool_ctor(true_id), bool_ctor(false_id)],
            indices: vec![],
            scrut: Box::new(scrut),
        };
        let ctx = Context::new();
        assert_typed(&env, &ctx, &elim);
        delta_probe::reset();
        let (reduced, progress) = whnf_defer_head_delta(&env, &ctx, &elim);
        assert_eq!(reduced, bool_ctor(true_id));
        assert!(progress.iota);
        assert!(
            delta_probe::unfolds() >= 1,
            "nested `not` must still δ-unfold"
        );
        assert_eq!(whnf(&env, &ctx, &elim), bool_ctor(true_id));
    }

    /// SCT-admitted `ignore f z n`: the base is `true`, and the Suc method
    /// passes both otherwise-unused inputs unchanged to the recursive call.
    /// On an open `n`, unequal `f` or `z` must be refused at the SAME-head
    /// origin after spine conversion fails, not equated by a cyclic premise.
    fn declare_unused_recursive_inputs(
        env: &mut GlobalEnv,
        nat: GlobalId,
        true_id: GlobalId,
        bool_id: GlobalId,
    ) -> GlobalId {
        let bt = bool_ty(bool_id);
        let nt = Term::indformer(nat, vec![]);
        let ft = Term::pi(bt.clone(), bt.clone());
        let ty = Term::pi(
            ft.clone(),
            Term::pi(bt.clone(), Term::pi(nt.clone(), bt.clone())),
        );
        declare_recursive_group(env, vec![(vec![], ty)], |ids| {
            let recursive_call = Term::app(
                Term::app(Term::app(cref0(ids[0]), Term::var(4)), Term::var(3)),
                Term::var(1),
            );
            let suc_method = Term::lam(nt.clone(), Term::lam(bt.clone(), recursive_call));
            let motive = Term::Ascript(
                Box::new(Term::lam(nt.clone(), bt.clone())),
                Box::new(Term::pi(nt.clone(), Term::Type(Level::zero()))),
            );
            vec![Term::lam(
                ft.clone(),
                Term::lam(
                    bt.clone(),
                    Term::lam(
                        nt.clone(),
                        Term::Elim {
                            fam: nat,
                            level_args: vec![],
                            params: vec![],
                            motive: Box::new(motive),
                            methods: vec![bool_ctor(true_id), suc_method],
                            indices: vec![],
                            scrut: Box::new(Term::var(0)),
                        },
                    ),
                ),
            )]
        })
        .expect("structural recursion ignoring two carried inputs must be admitted")[0]
    }

    fn unused_recursive_apply(id: GlobalId, f: Term, z: Term, n: Term) -> Term {
        Term::app(Term::app(Term::app(cref0(id), f), z), n)
    }

    #[test]
    fn same_head_open_recursive_retry_refuses_nonconvertible_function_and_accumulator() {
        let mut env = GlobalEnv::new();
        let (bool_id, false_id, true_id) = declare_bool(&mut env);
        let bt = bool_ty(bool_id);
        let nat = declare_inductive(&mut env, |nat| InductiveSpec {
            level_params: vec![],
            params: vec![],
            indices: vec![],
            level: Level::zero(),
            constructors: vec![
                CtorSpec {
                    args: vec![],
                    target_indices: vec![],
                },
                CtorSpec {
                    args: vec![Term::indformer(nat, vec![])],
                    target_indices: vec![],
                },
            ],
        })
        .expect("Nat admission");
        let id = declare_unused_recursive_inputs(&mut env, nat, true_id, bool_id);
        let not = declare_not(&mut env, bool_id, false_id, true_id);
        let identity = declare_def(
            &mut env,
            vec![],
            Term::pi(bt.clone(), bt.clone()),
            Term::lam(bt.clone(), Term::var(0)),
        )
        .expect("Bool identity admission");
        let nt = Term::indformer(nat, vec![]);
        let mut ctx = Context::new();
        ctx.push(nt);
        let left = unused_recursive_apply(id, cref0(not), bool_ctor(true_id), Term::var(0));
        let changed_function =
            unused_recursive_apply(id, cref0(identity), bool_ctor(true_id), Term::var(0));
        let changed_accumulator =
            unused_recursive_apply(id, cref0(not), bool_ctor(false_id), Term::var(0));
        for term in [&left, &changed_function, &changed_accumulator] {
            assert_typed(&env, &ctx, term);
        }
        for other in [&changed_function, &changed_accumulator] {
            delta_probe::reset();
            assert!(!convert_type(&env, &ctx, &left, other));
            assert_eq!(delta_probe::iotas(), 0, "open Nat cannot ι-reduce");
            assert!(
                delta_probe::captures() >= 1,
                "same transparent head must reach a retry"
            );
            assert_eq!(
                delta_probe::refusals(),
                1,
                "same-head no-progress recurrence must refuse"
            );
        }
    }

    /// Case 3 (finite δ retry, nonzero δ, zero refusal, true): two DISTINCT
    /// transparent non-recursive constants that ARE convertible. They genuinely
    /// δ-unfold (`unfolds() >= 1`) without a ledger origin. This is the
    /// nonzero-δ counterpart to case 2's zero: a finite convergent pair must
    /// not be refused or mistaken for a recursive retry.
    #[test]
    fn framed_case3_distinct_convertible_consts_unfold_but_never_refuse() {
        let mut env = GlobalEnv::new();
        let type1 = Term::Type(Level::suc(Level::zero()));
        // f := Type0 ; h := f — distinct constants; h δ-unfolds through f to
        // Type0 (finite δ retries on the h side), so they converge.
        let f = declare_def(&mut env, vec![], type1.clone(), type0()).expect("f admission");
        let h = declare_def(&mut env, vec![], type1, cref0(f)).expect("h admission");
        let ctx = Context::new();
        assert_typed(&env, &ctx, &cref0(f));
        assert_typed(&env, &ctx, &cref0(h));
        delta_probe::reset();
        assert!(convert_type(&env, &ctx, &cref0(f), &cref0(h)));
        assert!(
            delta_probe::unfolds() >= 1,
            "distinct convertible heads must actually δ-unfold (nonzero, vs case 2's zero)"
        );
        assert_eq!(
            delta_probe::captures(),
            0,
            "two acyclic heads never create a recursion-keyed δ-origin"
        );
        assert_eq!(delta_probe::iotas(), 0, "aliases converge by δ/β, not ι");
        assert_eq!(
            delta_probe::refusals(),
            0,
            "a convergent distinct-const pair must never be refused"
        );
    }

    /// Control 1 (frame AC-MATRIX case 4): a separately SCT-admitted recursive
    /// function whose constructor equation genuinely DIFFERS from `map` (emits
    /// each element twice). The open comparison is `false` for a SEMANTIC reason
    /// — the cons-method bodies diverge structurally — and this MUST be
    /// distinguished from the source-isomorphic false case, which is false via
    /// the divergence refusal. The discriminator is `refusals() == 0`: the
    /// structural body difference is caught before any recurring-pair refusal,
    /// so `false` here is NOT produced by the ledger guard (while `captures()`
    /// confirms the ledger did engage on the distinct heads).
    #[test]
    fn control_genuinely_different_recursive_function_is_false_without_refusal() {
        let mut env = GlobalEnv::new();
        let (list, nil, cons) = declare_list(&mut env);
        let map_f = declare_map(&mut env, list, nil, cons);
        let map_twice = declare_map_twice(&mut env, list, nil, cons);
        assert_ne!(map_f, map_twice);
        let ctx = Context::new();
        assert_typed(&env, &ctx, &cref_at(map_f, lu()));
        assert_typed(&env, &ctx, &cref_at(map_twice, lu()));
        delta_probe::reset();
        assert!(
            !convert_type(&env, &ctx, &cref_at(map_f, lu()), &cref_at(map_twice, lu())),
            "a genuinely different recursive function must not convert with map"
        );
        assert!(
            delta_probe::captures() >= 1,
            "the distinct (map_f, map_twice) heads are captured (ledger engaged)"
        );
        assert_eq!(
            delta_probe::refusals(),
            0,
            "false must come from the structural body difference, NOT a ledger refusal"
        );
    }

    /// Control 2 (seed one-axis positive): a separately declared `map_g` whose
    /// recursive edge references `map_f` (not itself). Its unfolded body is
    /// syntactically identical to `map_f`'s, so the open comparison FLIPS to
    /// `true` — the ledger captures the pair, then converges at the post-whnf
    /// equality without refusing. This is the positive twin of the
    /// source-isomorphic (self-referencing) `map_g`, which stays false.
    #[test]
    fn control_delegating_map_g_flips_open_comparison_to_true() {
        let mut env = GlobalEnv::new();
        let (list, nil, cons) = declare_list(&mut env);
        let map_f = declare_map(&mut env, list, nil, cons);
        let map_g_deleg = declare_map_delegating(&mut env, list, nil, cons, map_f);
        assert_ne!(map_f, map_g_deleg);
        let ctx = Context::new();
        assert_typed(&env, &ctx, &cref_at(map_f, lu()));
        assert_typed(&env, &ctx, &cref_at(map_g_deleg, lu()));
        delta_probe::reset();
        assert!(
            convert_type(
                &env,
                &ctx,
                &cref_at(map_f, lu()),
                &cref_at(map_g_deleg, lu())
            ),
            "a map delegating its recursive edge to map_f must convert with map_f"
        );
        assert!(
            delta_probe::captures() >= 1,
            "the distinct (map_f, map_g_deleg) heads are captured"
        );
        assert_eq!(
            delta_probe::refusals(),
            0,
            "the delegating map converges (identical unfolded body), so never refuses"
        );
    }

    fn neutral_nat_recursive_elim(
        nat: GlobalId,
        bool_id: GlobalId,
        true_id: GlobalId,
        self_id: GlobalId,
    ) -> Term {
        let bt = bool_ty(bool_id);
        let nt = Term::indformer(nat, vec![]);
        let recursive_call = Term::app(cref0(self_id), Term::var(1));
        Term::Elim {
            fam: nat,
            level_args: vec![],
            params: vec![],
            motive: Box::new(Term::Ascript(
                Box::new(Term::lam(nt.clone(), bt.clone())),
                Box::new(Term::pi(nt.clone(), Term::Type(Level::zero()))),
            )),
            methods: vec![
                bool_ctor(true_id),
                Term::lam(nt.clone(), Term::lam(bt, recursive_call)),
            ],
            indices: vec![],
            scrut: Box::new(Term::var(0)),
        }
    }

    /// Both declarations are SCT-admitted independently. A closed Bool ι-step
    /// selects a neutral Nat eliminator whose step method calls its own head on
    /// the predecessor; the two heads have distinct identities.
    fn closed_iota_recursive_pair(
        env: &mut GlobalEnv,
        nat: GlobalId,
        bool_id: GlobalId,
        true_id: GlobalId,
    ) -> GlobalId {
        let bt = bool_ty(bool_id);
        let nt = Term::indformer(nat, vec![]);
        let ty = Term::pi(nt.clone(), bt.clone());
        declare_recursive_group(env, vec![(vec![], ty)], |ids| {
            let nat_elim = neutral_nat_recursive_elim(nat, bool_id, true_id, ids[0]);
            let closed_bool_elim = Term::Elim {
                fam: bool_id,
                level_args: vec![],
                params: vec![],
                motive: Box::new(Term::Ascript(
                    Box::new(Term::lam(bt.clone(), bt.clone())),
                    Box::new(Term::pi(bt.clone(), Term::Type(Level::zero()))),
                )),
                methods: vec![nat_elim.clone(), nat_elim],
                indices: vec![],
                scrut: Box::new(bool_ctor(true_id)),
            };
            vec![Term::lam(nt.clone(), closed_bool_elim)]
        })
        .expect("closed-Bool wrapper remains SCT-admitted")[0]
    }

    fn closed_nat_recursive_pair(
        env: &mut GlobalEnv,
        nat: GlobalId,
        zero_id: GlobalId,
        bool_id: GlobalId,
        true_id: GlobalId,
    ) -> GlobalId {
        let bt = bool_ty(bool_id);
        let nt = Term::indformer(nat, vec![]);
        let ty = Term::pi(nt.clone(), bt.clone());
        declare_recursive_group(env, vec![(vec![], ty)], |ids| {
            let nat_elim = neutral_nat_recursive_elim(nat, bool_id, true_id, ids[0]);
            let closed_nat_elim = Term::Elim {
                fam: nat,
                level_args: vec![],
                params: vec![],
                motive: Box::new(Term::Ascript(
                    Box::new(Term::lam(nt.clone(), bt.clone())),
                    Box::new(Term::pi(nt.clone(), Term::Type(Level::zero()))),
                )),
                methods: vec![
                    nat_elim,
                    Term::lam(nt.clone(), Term::lam(bt.clone(), bool_ctor(true_id))),
                ],
                indices: vec![],
                scrut: Box::new(Term::constructor(zero_id, vec![])),
            };
            vec![Term::lam(nt.clone(), closed_nat_elim)]
        })
        .expect("closed-Nat wrapper remains SCT-admitted")[0]
    }

    /// The recursive call occurs as a Nat-eliminator scrutinee inside the
    /// predecessor method of another Nat elimination. Both groups must pass
    /// SCT; the closed Bool only selects this neutral computation.
    fn closed_iota_recursive_scrutinee_pair(
        env: &mut GlobalEnv,
        nat: GlobalId,
        zero_id: GlobalId,
        suc_id: GlobalId,
        bool_id: GlobalId,
        true_id: GlobalId,
    ) -> GlobalId {
        let nt = Term::indformer(nat, vec![]);
        let bt = bool_ty(bool_id);
        let motive = || {
            Term::Ascript(
                Box::new(Term::lam(nt.clone(), nt.clone())),
                Box::new(Term::pi(nt.clone(), Term::Type(Level::zero()))),
            )
        };
        let zero = Term::constructor(zero_id, vec![]);
        declare_recursive_group(
            env,
            vec![(vec![], Term::pi(nt.clone(), nt.clone()))],
            |ids| {
                let inner_step = Term::lam(
                    nt.clone(),
                    Term::lam(
                        nt.clone(),
                        Term::app(Term::constructor(suc_id, vec![]), Term::var(0)),
                    ),
                );
                let inner = Term::Elim {
                    fam: nat,
                    level_args: vec![],
                    params: vec![],
                    motive: Box::new(motive()),
                    methods: vec![zero.clone(), inner_step],
                    indices: vec![],
                    scrut: Box::new(Term::app(cref0(ids[0]), Term::var(1))),
                };
                let outer_nat = Term::Elim {
                    fam: nat,
                    level_args: vec![],
                    params: vec![],
                    motive: Box::new(motive()),
                    methods: vec![
                        zero.clone(),
                        Term::lam(nt.clone(), Term::lam(nt.clone(), inner)),
                    ],
                    indices: vec![],
                    scrut: Box::new(Term::var(0)),
                };
                let closed_bool = Term::Elim {
                    fam: bool_id,
                    level_args: vec![],
                    params: vec![],
                    motive: Box::new(Term::Ascript(
                        Box::new(Term::lam(bt.clone(), nt.clone())),
                        Box::new(Term::pi(bt.clone(), Term::Type(Level::zero()))),
                    )),
                    methods: vec![outer_nat.clone(), outer_nat],
                    indices: vec![],
                    scrut: Box::new(bool_ctor(true_id)),
                };
                vec![Term::lam(nt.clone(), closed_bool)]
            },
        )
        .expect("recursive-call-in-scrutinee must be SCT-admitted")[0]
    }

    /// Durable invariant, `17 §3.5`: unrelated closed ι cannot erase the
    /// identity boundary of two recursive heads beneath a stuck eliminator.
    #[test]
    fn closed_bool_iota_cannot_erase_distinct_recursive_heads() {
        let mut env = GlobalEnv::new();
        let (bool_id, _, true_id) = declare_bool(&mut env);
        let (nat, _, _) = declare_nat_for_iota(&mut env);
        let c = closed_iota_recursive_pair(&mut env, nat, bool_id, true_id);
        let d = closed_iota_recursive_pair(&mut env, nat, bool_id, true_id);
        assert_ne!(c, d, "separately admitted heads must remain distinct");
        let mut ctx = Context::new();
        ctx.push(Term::indformer(nat, vec![]));
        let lhs = Term::app(cref0(c), Term::var(0));
        let rhs = Term::app(cref0(d), Term::var(0));
        assert_typed(&env, &ctx, &lhs);
        assert_typed(&env, &ctx, &rhs);
        delta_probe::reset();
        assert!(
            !convert_type(&env, &ctx, &lhs, &rhs),
            "a closed Bool ι must not make distinct neutral recursion equal"
        );
        assert!(
            delta_probe::captures() >= 1,
            "the pair must reach the δ-ledger"
        );
        assert!(
            delta_probe::iotas() >= 1,
            "the closed Bool scrutinee must ι-reduce"
        );
        assert_eq!(
            delta_probe::refusals(),
            1,
            "the recurrent hard pair must refuse"
        );
    }

    /// Durable invariant, `17 §3.5`: changing the unrelated closed ι from
    /// Bool to Nat cannot erase a distinct recursive-identity boundary.
    #[test]
    fn closed_nat_iota_cannot_erase_distinct_recursive_heads() {
        let mut env = GlobalEnv::new();
        let (bool_id, _, true_id) = declare_bool(&mut env);
        let (nat, zero, _) = declare_nat_for_iota(&mut env);
        let c = closed_nat_recursive_pair(&mut env, nat, zero, bool_id, true_id);
        let d = closed_nat_recursive_pair(&mut env, nat, zero, bool_id, true_id);
        assert_ne!(c, d);
        let mut ctx = Context::new();
        ctx.push(Term::indformer(nat, vec![]));
        let lhs = Term::app(cref0(c), Term::var(0));
        let rhs = Term::app(cref0(d), Term::var(0));
        assert_typed(&env, &ctx, &lhs);
        assert_typed(&env, &ctx, &rhs);
        delta_probe::reset();
        assert!(
            !convert_type(&env, &ctx, &lhs, &rhs),
            "a closed Nat ι must not make distinct neutral recursion equal"
        );
        assert!(
            delta_probe::captures() >= 1,
            "the pair must reach the δ-ledger"
        );
        assert!(
            delta_probe::iotas() >= 1,
            "the closed Nat scrutinee must ι-reduce"
        );
        assert_eq!(
            delta_probe::refusals(),
            1,
            "the recurrent hard pair must refuse"
        );
    }

    /// Durable invariant, `17 §3.5`: an unexecuted recursive call in an
    /// eliminator's scrutinee remains a symbolic cross-identity boundary.
    #[test]
    fn recursive_call_in_scrutinee_under_closed_iota_refuses() {
        let mut env = GlobalEnv::new();
        let (bool_id, _, true_id) = declare_bool(&mut env);
        let (nat, zero_id, suc_id) = declare_nat_for_iota(&mut env);
        let c =
            closed_iota_recursive_scrutinee_pair(&mut env, nat, zero_id, suc_id, bool_id, true_id);
        let d =
            closed_iota_recursive_scrutinee_pair(&mut env, nat, zero_id, suc_id, bool_id, true_id);
        assert_ne!(c, d);
        let mut ctx = Context::new();
        ctx.push(Term::indformer(nat, vec![]));
        let lhs = Term::app(cref0(c), Term::var(0));
        let rhs = Term::app(cref0(d), Term::var(0));
        assert_typed(&env, &ctx, &lhs);
        assert_typed(&env, &ctx, &rhs);
        delta_probe::reset();
        assert!(!convert_type(&env, &ctx, &lhs, &rhs));
        assert!(
            delta_probe::captures() >= 1,
            "scrutinee calls must enter the ledger"
        );
        assert!(
            delta_probe::iotas() >= 1,
            "closed Bool selector must execute"
        );
        assert!(
            delta_probe::refusals() >= 1,
            "symbolic recursive calls must refuse"
        );
    }

    fn declare_is_even(
        env: &mut GlobalEnv,
        nat: GlobalId,
        bool_id: GlobalId,
        true_id: GlobalId,
        not_id: GlobalId,
    ) -> GlobalId {
        let nt = Term::indformer(nat, vec![]);
        let bt = bool_ty(bool_id);
        declare_recursive_group(
            env,
            vec![(vec![], Term::pi(nt.clone(), bt.clone()))],
            |ids| {
                let recursive_call = Term::app(cref0(ids[0]), Term::var(1));
                let step = Term::lam(
                    nt.clone(),
                    Term::lam(bt.clone(), Term::app(cref0(not_id), recursive_call)),
                );
                vec![Term::lam(
                    nt.clone(),
                    Term::Elim {
                        fam: nat,
                        level_args: vec![],
                        params: vec![],
                        motive: Box::new(Term::Ascript(
                            Box::new(Term::lam(nt.clone(), bt.clone())),
                            Box::new(Term::pi(nt.clone(), Term::Type(Level::zero()))),
                        )),
                        methods: vec![bool_ctor(true_id), step],
                        indices: vec![],
                        scrut: Box::new(Term::var(0)),
                    },
                )]
            },
        )
        .expect("each isEven twin must be SCT-admitted")[0]
    }

    fn nat_value(zero_id: GlobalId, suc_id: GlobalId, n: usize) -> Term {
        (0..n).fold(Term::constructor(zero_id, vec![]), |prev, _| {
            Term::app(Term::constructor(suc_id, vec![]), prev)
        })
    }

    /// Durable invariant, `17 §3.5`: canonical recursive inputs compute to a
    /// shared Bool, but a neutral input never identifies distinct recursive
    /// GlobalIds through an unexecuted method.
    #[test]
    fn is_even_closed_three_converges_but_neutral_twin_refuses() {
        let mut env = GlobalEnv::new();
        let (bool_id, false_id, true_id) = declare_bool(&mut env);
        let (nat, zero_id, suc_id) = declare_nat_for_iota(&mut env);
        let not_id = declare_not(&mut env, bool_id, false_id, true_id);
        let c = declare_is_even(&mut env, nat, bool_id, true_id, not_id);
        let d = declare_is_even(&mut env, nat, bool_id, true_id, not_id);
        assert_ne!(c, d);
        for id in [c, d] {
            assert_eq!(
                env.sct_decreasing_positions(id),
                Some(&std::collections::BTreeSet::from([0usize]))
            );
        }

        let three = nat_value(zero_id, suc_id, 3);
        let closed_lhs = Term::app(cref0(c), three.clone());
        let closed_rhs = Term::app(cref0(d), three);
        let empty = Context::new();
        assert_typed(&env, &empty, &closed_lhs);
        assert_typed(&env, &empty, &closed_rhs);
        assert_eq!(whnf(&env, &empty, &closed_lhs), bool_ctor(false_id));
        assert_eq!(whnf(&env, &empty, &closed_rhs), bool_ctor(false_id));
        assert!(
            convert_type(&env, &empty, &closed_lhs, &closed_rhs),
            "honest canonical descent to equal Bool constructors must convert"
        );

        let mut open = Context::new();
        open.push(Term::indformer(nat, vec![]));
        let open_lhs = Term::app(cref0(c), Term::var(0));
        let open_rhs = Term::app(cref0(d), Term::var(0));
        assert_typed(&env, &open, &open_lhs);
        assert_typed(&env, &open, &open_rhs);
        delta_probe::reset();
        assert!(
            !convert_type(&env, &open, &open_lhs, &open_rhs),
            "neutral twin recursion cannot use ι as an equality hypothesis"
        );
        assert!(
            delta_probe::captures() >= 1,
            "neutral twins must reach the ledger"
        );
        assert!(
            delta_probe::refusals() >= 1,
            "neutral recurrence must refuse"
        );
    }

    fn declare_mutual_even_odd(
        env: &mut GlobalEnv,
        nat: GlobalId,
        bool_id: GlobalId,
        false_id: GlobalId,
        true_id: GlobalId,
    ) -> (GlobalId, GlobalId) {
        let nt = Term::indformer(nat, vec![]);
        let bt = bool_ty(bool_id);
        let ty = Term::pi(nt.clone(), bt.clone());
        let ids = declare_recursive_group(env, vec![(vec![], ty.clone()), (vec![], ty)], |ids| {
            let body = |callee: GlobalId, base: GlobalId| {
                let method = Term::lam(
                    nt.clone(),
                    Term::lam(bt.clone(), Term::app(cref0(callee), Term::var(1))),
                );
                Term::lam(
                    nt.clone(),
                    Term::Elim {
                        fam: nat,
                        level_args: vec![],
                        params: vec![],
                        motive: Box::new(Term::Ascript(
                            Box::new(Term::lam(nt.clone(), bt.clone())),
                            Box::new(Term::pi(nt.clone(), Term::Type(Level::zero()))),
                        )),
                        methods: vec![bool_ctor(base), method],
                        indices: vec![],
                        scrut: Box::new(Term::var(0)),
                    },
                )
            };
            vec![body(ids[1], true_id), body(ids[0], false_id)]
        })
        .expect("mutual even/odd must be admitted as one SCT group");
        (ids[0], ids[1])
    }

    /// Durable invariant, `17 §3.5`: distinct mutual SCCs must not acquire a
    /// cyclic cross-group equality through their unexecuted step methods.
    #[test]
    fn mutual_even_odd_neutral_twins_refuse_without_affecting_closed_three() {
        let mut env = GlobalEnv::new();
        let (bool_id, false_id, true_id) = declare_bool(&mut env);
        let (nat, zero_id, suc_id) = declare_nat_for_iota(&mut env);
        let (even_a, odd_a) = declare_mutual_even_odd(&mut env, nat, bool_id, false_id, true_id);
        let (even_b, odd_b) = declare_mutual_even_odd(&mut env, nat, bool_id, false_id, true_id);
        assert_ne!(even_a, even_b);
        assert_ne!(odd_a, odd_b);
        for id in [even_a, odd_a, even_b, odd_b] {
            assert!(
                env.is_recursive_transparent(id),
                "every mutual member is recursive"
            );
            assert_eq!(
                env.sct_decreasing_positions(id),
                Some(&std::collections::BTreeSet::from([0usize]))
            );
        }
        let empty = Context::new();
        let three = nat_value(zero_id, suc_id, 3);
        let closed_a = Term::app(cref0(even_a), three.clone());
        let closed_b = Term::app(cref0(even_b), three);
        assert_typed(&env, &empty, &closed_a);
        assert_typed(&env, &empty, &closed_b);
        assert_eq!(whnf(&env, &empty, &closed_a), bool_ctor(false_id));
        assert_eq!(whnf(&env, &empty, &closed_b), bool_ctor(false_id));
        assert!(convert_type(&env, &empty, &closed_a, &closed_b));

        let mut open = Context::new();
        open.push(Term::indformer(nat, vec![]));
        let open_a = Term::app(cref0(even_a), Term::var(0));
        let open_b = Term::app(cref0(even_b), Term::var(0));
        assert_typed(&env, &open, &open_a);
        assert_typed(&env, &open, &open_b);
        delta_probe::reset();
        assert!(!convert_type(&env, &open, &open_a, &open_b));
        assert!(
            delta_probe::captures() >= 1,
            "mutual comparison must reach the ledger"
        );
        assert!(
            delta_probe::refusals() >= 1,
            "neutral mutual recurrence must refuse"
        );
    }

    /// A locally bound Var(0) is not a fresh context variable. Each binder
    /// must shift the fresh-window test; the outer Var(0), seen as Var(1)
    /// inside that binder, still counts.
    #[test]
    fn fresh_binder_scan_distinguishes_local_and_context_variables() {
        let nt = Term::Type(Level::zero());
        assert!(!mentions_var_below(&Term::lam(nt.clone(), Term::var(0)), 1));
        assert!(mentions_var_below(&Term::lam(nt.clone(), Term::var(1)), 1));
        assert!(!mentions_var_below(&Term::pi(nt.clone(), Term::var(0)), 1));
        assert!(mentions_var_below(
            &Term::sigma(nt.clone(), Term::var(1)),
            1
        ));
        let local_let = Term::Let {
            ty: Box::new(nt.clone()),
            val: Box::new(nt),
            body: Box::new(Term::var(0)),
        };
        assert!(!mentions_var_below(&local_let, 1));
    }

    /// A recursive List-to-Decoder-shaped function: its result type is a
    /// transparent alias to `Nat → Bool`, so SCT's declared arity is two.
    /// Only its List argument strictly decreases. Its cursor is a fresh
    /// method binder in the neutral Nat elimination, but does not decrease.
    fn declare_list_decoder_twin(
        env: &mut GlobalEnv,
        list: GlobalId,
        nat: GlobalId,
        bool_id: GlobalId,
        true_id: GlobalId,
        alias: GlobalId,
    ) -> GlobalId {
        let nt = Term::indformer(nat, vec![]);
        let bt = bool_ty(bool_id);
        let list_nat = list_at(list, zero(), nt.clone());
        let ty = Term::pi(list_nat.clone(), cref0(alias));
        let id = declare_recursive_group(env, vec![(vec![], ty)], |ids| {
            let nat_motive = Term::Ascript(
                Box::new(Term::lam(nt.clone(), bt.clone())),
                Box::new(Term::pi(nt.clone(), type0())),
            );
            // In the Suc method: ihNat=0, pred=1, cur=2, ihList=3,
            // tail=4, head=5, xs=6. The recursive List argument is tail;
            // the returned function takes the fresh Nat predecessor.
            let call = Term::app(Term::app(cref0(ids[0]), Term::var(4)), Term::var(1));
            let nat_step = Term::lam(nt.clone(), Term::lam(bt.clone(), call));
            let on_cursor = Term::Elim {
                fam: nat,
                level_args: vec![],
                params: vec![],
                motive: Box::new(nat_motive),
                methods: vec![bool_ctor(true_id), nat_step],
                indices: vec![],
                scrut: Box::new(Term::var(0)),
            };
            let cons_method = Term::lam(
                nt.clone(),
                Term::lam(
                    list_nat.clone(),
                    Term::lam(cref0(alias), Term::lam(nt.clone(), on_cursor)),
                ),
            );
            let list_motive = Term::Ascript(
                Box::new(Term::lam(list_nat.clone(), cref0(alias))),
                Box::new(Term::pi(list_nat.clone(), type0())),
            );
            vec![Term::lam(
                list_nat.clone(),
                Term::Elim {
                    fam: list,
                    level_args: vec![zero()],
                    params: vec![nt.clone()],
                    motive: Box::new(list_motive),
                    methods: vec![Term::lam(nt.clone(), bool_ctor(true_id)), cons_method],
                    indices: vec![],
                    scrut: Box::new(Term::var(0)),
                },
            )]
        })
        .expect("checked decoder-shaped recursive definition")[0];
        assert_eq!(
            env.sct_decreasing_positions(id),
            Some(&std::collections::BTreeSet::from([0usize])),
            "SCT must certify descent only through the List argument"
        );
        id
    }

    /// Durable invariant (`17 §3.5`): a fresh argument to the returned
    /// function must not be mistaken for the List parameter that SCT proves
    /// decreases. Reuse the SAME pair of checked definitions for the two
    /// controls: closed List ι accepts, neutral List binder refuses.
    #[test]
    fn closed_list_decoder_accepts_fresh_cursor_but_neutral_tail_refuses() {
        let mut env = GlobalEnv::new();
        let (list, nil, cons) = declare_list(&mut env);
        let (nat, zero_id, _) = declare_nat_for_iota(&mut env);
        let (bool_id, _, true_id) = declare_bool(&mut env);
        let nt = Term::indformer(nat, vec![]);
        let list_nat = list_at(list, zero(), nt.clone());
        let alias = declare_def(
            &mut env,
            vec![],
            type0(),
            Term::pi(nt.clone(), bool_ty(bool_id)),
        )
        .expect("checked alias to returned decoder function");
        let f = declare_list_decoder_twin(&mut env, list, nat, bool_id, true_id, alias);
        let g = declare_list_decoder_twin(&mut env, list, nat, bool_id, true_id, alias);
        let call = |id, xs, cur| Term::app(Term::app(cref0(id), xs), cur);

        let nil = nil_val(nil, nt.clone());
        let closed_tail = cons_val(cons, nt.clone(), Term::constructor(zero_id, vec![]), nil);
        let closed_list = cons_val(
            cons,
            nt.clone(),
            Term::constructor(zero_id, vec![]),
            closed_tail,
        );
        let mut cursor_ctx = Context::new();
        cursor_ctx.push(nt.clone());
        let positive_lhs = call(f, closed_list.clone(), Term::var(0));
        let positive_rhs = call(g, closed_list, Term::var(0));
        assert_typed(&env, &cursor_ctx, &positive_lhs);
        assert_typed(&env, &cursor_ctx, &positive_rhs);
        delta_probe::reset();
        assert!(
            convert_type(&env, &cursor_ctx, &positive_lhs, &positive_rhs),
            "a fresh cursor outside SCT's decreasing List position must convert"
        );
        assert!(delta_probe::iotas() >= 1, "the closed List must execute ι");
        assert!(
            delta_probe::hard_continues() >= 1,
            "SCT non-symbolic hard arm must fire"
        );
        assert_eq!(
            delta_probe::refusals(),
            0,
            "no hard or soft refusal on the positive"
        );

        let mut neutral_ctx = Context::new();
        neutral_ctx.push(list_nat);
        neutral_ctx.push(nt);
        let negative_lhs = call(f, Term::var(1), Term::var(0));
        let negative_rhs = call(g, Term::var(1), Term::var(0));
        assert_typed(&env, &neutral_ctx, &negative_lhs);
        assert_typed(&env, &neutral_ctx, &negative_rhs);
        delta_probe::reset();
        assert!(!convert_type(
            &env,
            &neutral_ctx,
            &negative_lhs,
            &negative_rhs
        ));
        assert_eq!(
            delta_probe::refusals(),
            1,
            "the method's fresh List tail must trip exactly the hard refusal"
        );
    }

    /// The function type's second Π is hidden behind a checked alias, and
    /// the body exposes only one leading λ before a let. SCT eta-expands it,
    /// still recording parameter 1 (the Nat cursor) as the strict diagonal.
    fn declare_eta_decoder_twin(
        env: &mut GlobalEnv,
        nat: GlobalId,
        bool_id: GlobalId,
        true_id: GlobalId,
        alias: GlobalId,
    ) -> GlobalId {
        let nt = Term::indformer(nat, vec![]);
        let bt = bool_ty(bool_id);
        let id = declare_recursive_group(
            env,
            vec![(vec![], Term::pi(nt.clone(), cref0(alias)))],
            |ids| {
                let call = Term::app(Term::app(cref0(ids[0]), Term::var(3)), Term::var(1));
                let step = Term::lam(nt.clone(), Term::lam(bt.clone(), call));
                let cursor_body = Term::Elim {
                    fam: nat,
                    level_args: vec![],
                    params: vec![],
                    motive: Box::new(Term::Ascript(
                        Box::new(Term::lam(nt.clone(), bt.clone())),
                        Box::new(Term::pi(nt.clone(), type0())),
                    )),
                    methods: vec![bool_ctor(true_id), step],
                    indices: vec![],
                    scrut: Box::new(Term::var(0)),
                };
                vec![Term::lam(
                    nt.clone(),
                    Term::Let {
                        ty: Box::new(cref0(alias)),
                        val: Box::new(Term::lam(nt.clone(), cursor_body)),
                        body: Box::new(Term::var(0)),
                    },
                )]
            },
        )
        .expect("SCT admits a one-lambda body at two declared positions")[0];
        assert_eq!(
            env.sct_decreasing_positions(id),
            Some(&std::collections::BTreeSet::from([1usize])),
            "eta-canonical SCT must include the beyond-leading-lambda descent"
        );
        id
    }

    /// Durable invariant: the body-lambda shortcut would miss SCT's second
    /// parameter and let a fresh Nat predecessor pass a hard origin.
    #[test]
    fn eta_expanded_decreasing_cursor_still_refuses_fresh_predecessor() {
        let mut env = GlobalEnv::new();
        let (nat, zero_id, _) = declare_nat_for_iota(&mut env);
        let (bool_id, _, true_id) = declare_bool(&mut env);
        let nt = Term::indformer(nat, vec![]);
        let alias = declare_def(
            &mut env,
            vec![],
            type0(),
            Term::pi(nt.clone(), bool_ty(bool_id)),
        )
        .expect("checked alias to second Nat argument");
        let f = declare_eta_decoder_twin(&mut env, nat, bool_id, true_id, alias);
        let g = declare_eta_decoder_twin(&mut env, nat, bool_id, true_id, alias);
        let zero = Term::constructor(zero_id, vec![]);
        let mut ctx = Context::new();
        ctx.push(nt);
        let lhs = Term::app(Term::app(cref0(f), zero.clone()), Term::var(0));
        let rhs = Term::app(Term::app(cref0(g), zero), Term::var(0));
        assert_typed(&env, &ctx, &lhs);
        assert_typed(&env, &ctx, &rhs);
        delta_probe::reset();
        assert!(!convert_type(&env, &ctx, &lhs, &rhs));
        assert_eq!(
            delta_probe::refusals(),
            1,
            "fresh predecessor is SCT parameter 1"
        );
    }

    /// A rolled-back recursive body loses its SCT diagonal certificate;
    /// reusing the same GlobalId for an acyclic checked definition cannot
    /// inherit that earlier proof. The new body's D is empty, not missing.
    #[test]
    fn sct_decreasing_positions_clear_on_rollback_and_id_reuse() {
        let mut env = GlobalEnv::new();
        let (bool_id, false_id, true_id) = declare_bool(&mut env);
        let (nat, _, _) = declare_nat_for_iota(&mut env);
        let not_id = declare_not(&mut env, bool_id, false_id, true_id);
        let recursive = declare_is_even(&mut env, nat, bool_id, true_id, not_id);
        assert_eq!(
            env.sct_decreasing_positions(recursive),
            Some(&std::collections::BTreeSet::from([0usize]))
        );
        assert_eq!(env.remove_last().map(|decl| decl.id()), Some(recursive));
        assert_eq!(env.sct_decreasing_positions(recursive), None);

        let nt = Term::indformer(nat, vec![]);
        let nonrecursive = declare_def(
            &mut env,
            vec![],
            Term::pi(nt.clone(), bool_ty(bool_id)),
            Term::lam(nt, bool_ctor(true_id)),
        )
        .expect("checked acyclic definition reuses the released id");
        assert_eq!(nonrecursive, recursive);
        assert_eq!(
            env.sct_decreasing_positions(nonrecursive),
            Some(&std::collections::BTreeSet::new())
        );
        assert!(!env.is_recursive_transparent(nonrecursive));
    }

    fn literal_is_even_body(env: &GlobalEnv, id: GlobalId, input: &Term) -> Term {
        let (_, body) = env.transparent_body(id).expect("checked isEven body");
        let Term::Lam(_, body) = body else {
            panic!("isEven definition must be a lambda");
        };
        subst0(&body, input)
    }

    fn bool_elim_on_scrut(
        bool_id: GlobalId,
        false_id: GlobalId,
        true_id: GlobalId,
        scrut: Term,
    ) -> Term {
        let bt = bool_ty(bool_id);
        Term::Elim {
            fam: bool_id,
            level_args: vec![],
            params: vec![],
            motive: Box::new(Term::Ascript(
                Box::new(Term::lam(bt.clone(), bt.clone())),
                Box::new(Term::pi(bt, Term::Type(Level::zero()))),
            )),
            methods: vec![bool_ctor(false_id), bool_ctor(true_id)],
            indices: vec![],
            scrut: Box::new(scrut),
        }
    }

    /// Durable invariant, `17 §3.3`/§3.5: a deferred scrutinee must still
    /// compare equal to its literal δ-unfolding, not become syntactically rigid.
    /// This pin uses the checked declaration's stored body as the independent
    /// expected constructor, not the conversion reducer's output.
    #[test]
    fn stuck_bool_elim_compares_with_literal_is_even_delta_unfolding() {
        let mut env = GlobalEnv::new();
        let (bool_id, false_id, true_id) = declare_bool(&mut env);
        let (nat, _, _) = declare_nat_for_iota(&mut env);
        let not_id = declare_not(&mut env, bool_id, false_id, true_id);
        let a = declare_is_even(&mut env, nat, bool_id, true_id, not_id);
        let mut ctx = Context::new();
        ctx.push(Term::indformer(nat, vec![]));
        let folded = Term::app(cref0(a), Term::var(0));
        let literal = literal_is_even_body(&env, a, &Term::var(0));
        assert_ne!(folded, literal, "δ must visibly change this scrutinee");
        assert_typed(&env, &ctx, &folded);
        assert_typed(&env, &ctx, &literal);
        let lhs = bool_elim_on_scrut(bool_id, false_id, true_id, folded.clone());
        let rhs = bool_elim_on_scrut(bool_id, false_id, true_id, literal.clone());
        assert_typed(&env, &ctx, &lhs);
        assert_typed(&env, &ctx, &rhs);
        delta_probe::reset();
        assert!(
            convert_type(&env, &ctx, &lhs, &rhs),
            "a stuck folded recursive scrutinee converts to its literal δ body"
        );
        assert!(
            delta_probe::unfolds() >= 1,
            "comparison must retry δ on demand"
        );

        // Public whnf retains the historical eager stuck-eliminator rebuild;
        // only the private conversion reducer may leave `folded` in place.
        let eager = whnf(&env, &ctx, &lhs);
        let Term::Elim { fam, scrut, .. } = eager else {
            panic!("open Bool elimination must remain stuck");
        };
        assert_eq!(fam, bool_id);
        assert_eq!(scrut.as_ref(), &literal);
        assert_ne!(scrut.as_ref(), &folded);
    }

    /// Durable invariant: an acyclic transparent scrutinee still computes to
    /// a constructor and its elimination performs ι, including in conversion.
    #[test]
    fn nonrecursive_transparent_bool_scrutinee_still_iota_reduces() {
        let mut env = GlobalEnv::new();
        let (bool_id, false_id, true_id) = declare_bool(&mut env);
        let bt = bool_ty(bool_id);
        let constant = declare_def(&mut env, vec![], bt, bool_ctor(true_id))
            .expect("checked nonrecursive Bool constant");
        let source = bool_elim_on_scrut(bool_id, false_id, true_id, cref0(constant));
        let expected = bool_ctor(true_id);
        let ctx = Context::new();
        assert_typed(&env, &ctx, &source);
        assert_eq!(whnf(&env, &ctx, &source), expected);
        delta_probe::reset();
        assert!(convert_type(&env, &ctx, &source, &expected));
        assert!(
            delta_probe::iotas() >= 1,
            "real constructor selection must run"
        );
        assert_eq!(normalize(&env, &ctx, &source), expected);
    }

    /// Durable invariant: when projection-β cannot fire, conversion retains
    /// a checked transparent alias as a deferred projectee, while public whnf
    /// still exposes its opaque target. Both projection arms are exercised.
    #[test]
    fn stuck_projections_defer_nested_delta_but_public_whnf_does_not() {
        let mut env = GlobalEnv::new();
        let (nat, _, _) = declare_nat_for_iota(&mut env);
        let nt = Term::indformer(nat, vec![]);
        let pair_ty = Term::sigma(nt.clone(), nt);
        let opaque = declare_postulate(&mut env, "opaque_pair".into(), vec![], pair_ty.clone())
            .expect("opaque pair declaration");
        let alias =
            declare_def(&mut env, vec![], pair_ty, cref0(opaque)).expect("checked pair alias");
        let ctx = Context::new();
        for projection in [Term::proj1 as fn(Term) -> Term, Term::proj2] {
            let source = projection(cref0(alias));
            let unfolded = projection(cref0(opaque));
            assert_typed(&env, &ctx, &source);
            assert_typed(&env, &ctx, &unfolded);
            assert_ne!(source, unfolded);
            assert_eq!(whnf_progress_for_conversion(&env, &ctx, &source).0, source);
            assert_eq!(whnf(&env, &ctx, &source), unfolded);
            assert!(convert_type(&env, &ctx, &source, &unfolded));
        }
    }

    /// Durable invariant: Eq at an opaque type and Cast between opaque types
    /// cannot commit nested δ unless their observational reduction fires.
    /// This compares the conversion-only stuck rebuild to the eager public one
    /// for both type-observation arms independently.
    #[test]
    fn stuck_eq_and_cast_types_defer_nested_delta() {
        let mut env = GlobalEnv::new();
        let ty = Term::Type(Level::zero());
        let opaque_a =
            declare_postulate(&mut env, "opaque_a".into(), vec![], ty.clone()).expect("opaque A");
        let opaque_b =
            declare_postulate(&mut env, "opaque_b".into(), vec![], ty.clone()).expect("opaque B");
        let alias_a =
            declare_def(&mut env, vec![], ty.clone(), cref0(opaque_a)).expect("checked A alias");
        let alias_b =
            declare_def(&mut env, vec![], ty.clone(), cref0(opaque_b)).expect("checked B alias");
        let x = declare_postulate(&mut env, "x".into(), vec![], cref0(opaque_a))
            .expect("opaque A value");
        let proof_ty = Term::Eq(
            Box::new(ty),
            Box::new(cref0(opaque_a)),
            Box::new(cref0(opaque_b)),
        );
        let proof = declare_postulate(&mut env, "cast_proof".into(), vec![], proof_ty)
            .expect("opaque cast certificate");
        let ctx = Context::new();
        let eq_alias = Term::Eq(
            Box::new(cref0(alias_a)),
            Box::new(cref0(x)),
            Box::new(cref0(x)),
        );
        let eq_opaque = Term::Eq(
            Box::new(cref0(opaque_a)),
            Box::new(cref0(x)),
            Box::new(cref0(x)),
        );
        assert_typed(&env, &ctx, &eq_alias);
        assert_eq!(
            whnf_progress_for_conversion(&env, &ctx, &eq_alias).0,
            eq_alias
        );
        assert_eq!(whnf(&env, &ctx, &eq_alias), eq_opaque);
        assert!(convert_type(&env, &ctx, &eq_alias, &eq_opaque));

        let cast_alias = Term::Cast(
            Box::new(cref0(alias_a)),
            Box::new(cref0(alias_b)),
            Box::new(cref0(proof)),
            Box::new(cref0(x)),
        );
        let cast_opaque = Term::Cast(
            Box::new(cref0(opaque_a)),
            Box::new(cref0(opaque_b)),
            Box::new(cref0(proof)),
            Box::new(cref0(x)),
        );
        assert_typed(&env, &ctx, &cast_alias);
        assert_eq!(
            whnf_progress_for_conversion(&env, &ctx, &cast_alias).0,
            cast_alias
        );
        assert_eq!(whnf(&env, &ctx, &cast_alias), cast_opaque);
        assert!(convert_type(&env, &ctx, &cast_alias, &cast_opaque));
    }

    /// Durable invariant: a checked quotient eliminator with an opaque
    /// scrutinee does not consume its checked alias's δ-unfolding merely by
    /// staying stuck. Public whnf remains eager on that same scrutinee.
    #[test]
    fn stuck_quot_elim_preserves_deferred_alias_and_eager_public_whnf() {
        let mut env = GlobalEnv::new();
        let (nat, zero_id, _) = declare_nat_for_iota(&mut env);
        let nt = Term::indformer(nat, vec![]);
        let rel_ty = Term::pi(nt.clone(), Term::pi(nt.clone(), Term::Omega(Level::zero())));
        let top = cref0(env.top_id());
        let tt = cref0(env.tt_id());
        let rel = declare_def(
            &mut env,
            vec![],
            rel_ty,
            Term::lam(nt.clone(), Term::lam(nt.clone(), top.clone())),
        )
        .expect("checked total quotient relation");
        let equivalence = Term::pair(
            Term::lam(nt.clone(), tt.clone()),
            Term::pair(
                Term::lam(
                    nt.clone(),
                    Term::lam(nt.clone(), Term::lam(top.clone(), tt.clone())),
                ),
                Term::lam(
                    nt.clone(),
                    Term::lam(
                        nt.clone(),
                        Term::lam(nt.clone(), Term::lam(top.clone(), Term::lam(top, tt))),
                    ),
                ),
            ),
        );
        let quot_ty = Term::Quot(
            Box::new(nt.clone()),
            Box::new(cref0(rel)),
            Box::new(equivalence),
        );
        let q = declare_postulate(&mut env, "opaque_quot".into(), vec![], quot_ty.clone())
            .expect("opaque quotient value");
        let alias = declare_def(&mut env, vec![], quot_ty.clone(), cref0(q))
            .expect("checked quotient alias");
        let motive = declare_def(
            &mut env,
            vec![],
            Term::pi(quot_ty.clone(), Term::Type(Level::zero())),
            Term::lam(quot_ty, nt.clone()),
        )
        .expect("checked constant quotient motive");
        let zero = Term::constructor(zero_id, vec![]);
        let method = declare_def(
            &mut env,
            vec![],
            Term::pi(nt.clone(), nt.clone()),
            Term::lam(nt.clone(), zero),
        )
        .expect("checked constant quotient method");
        let h_ty = Term::app(Term::app(cref0(rel), Term::var(1)), Term::var(0));
        let respect = Term::lam(
            nt.clone(),
            Term::lam(nt.clone(), Term::lam(h_ty, cref0(env.tt_id()))),
        );
        let elim = |scrut| Term::QuotElim {
            motive: Box::new(cref0(motive)),
            method: Box::new(cref0(method)),
            respect: Box::new(respect.clone()),
            scrut: Box::new(scrut),
        };
        let source = elim(cref0(alias));
        let unfolded = elim(cref0(q));
        let ctx = Context::new();
        assert_typed(&env, &ctx, &source);
        assert_typed(&env, &ctx, &unfolded);
        assert_eq!(whnf_progress_for_conversion(&env, &ctx, &source).0, source);
        assert_eq!(whnf(&env, &ctx, &source), unfolded);
        assert!(convert_type(&env, &ctx, &source, &unfolded));
    }

    /// Open-recursive case (recurring pair, no ι, one refusal, false): two
    /// DISTINCT recursive `map`s whose recursion sits on a neutral (bound)
    /// scrutinee — no ι ever fires, so the (map_f, map_g) δ-origin recurs and
    /// the guard refuses exactly once, returning `false` in finite time (the
    /// D0 divergence, observed at the counter level rather than by stack
    /// exhaustion).
    #[test]
    fn open_recursive_distinct_maps_refuse_once_and_return_false() {
        let mut env = GlobalEnv::new();
        let (list, nil, cons) = declare_list(&mut env);
        let map_f = declare_map(&mut env, list, nil, cons);
        let map_g = declare_map(&mut env, list, nil, cons);
        assert_ne!(map_f, map_g, "the two maps must be distinct constants");
        let ctx = Context::new();
        assert_typed(&env, &ctx, &cref_at(map_f, lu()));
        assert_typed(&env, &ctx, &cref_at(map_g, lu()));
        delta_probe::reset();
        assert!(
            !convert_type(&env, &ctx, &cref_at(map_f, lu()), &cref_at(map_g, lu())),
            "distinct recursive maps are not definitionally equal"
        );
        assert!(
            delta_probe::captures() >= 1,
            "the (map_f, map_g) δ-origin must be captured"
        );
        assert_eq!(
            delta_probe::iotas(),
            0,
            "the neutral scrutinee means no ι ever fires"
        );
        assert_eq!(
            delta_probe::refusals(),
            1,
            "the recurring no-progress pair refuses exactly once"
        );
    }

    /// The K3 view is neutral when a closed ι-redex produces a runtime-only
    /// String operation, even though reducing that *discarded* argument did
    /// perform ι. The no-progress δ-origin ledger must not inherit that event.
    #[test]
    fn k3_closed_iota_to_neutral_argument_does_not_report_iota_progress() {
        use crate::check::{
            checked_char_literal, declare_checked_string_literal, declare_primitive,
            register_checked_char_carrier, register_checked_int_lit_carrier,
            register_checked_string_carrier,
            register_literal_char_view,
        };
        use crate::env::PrimReduction;
        let mut env = GlobalEnv::new();
        let int = declare_primitive(&mut env, vec![], type0(), PrimReduction::OpaqueType).unwrap();
        register_checked_int_lit_carrier(&mut env, int).unwrap();
        let true_prop = cref0(env.top_id());
        let char_id = declare_def(
            &mut env, vec![], type0(),
            Term::sigma(cref0(int), true_prop),
        ).unwrap();
        register_checked_char_carrier(&mut env, char_id).unwrap();
        let string_id =
            declare_primitive(&mut env, vec![], type0(), PrimReduction::OpaqueType).unwrap();
        register_checked_string_carrier(&mut env, string_id).unwrap();
        let str_ty = cref0(string_id);
        let char_ty = cref0(char_id);
        let list = declare_inductive(&mut env, |list| InductiveSpec {
            level_params: vec![],
            params: vec![type0()],
            indices: vec![],
            level: zero(),
            constructors: vec![
                CtorSpec {
                    args: vec![],
                    target_indices: vec![],
                },
                CtorSpec {
                    args: vec![
                        Term::var(0),
                        Term::app(Term::indformer(list, vec![]), Term::var(1)),
                    ],
                    target_indices: vec![],
                },
            ],
        })
        .unwrap();
        let nil = env.inductive(list).unwrap().constructors[0].id;
        let cons = env.inductive(list).unwrap().constructors[1].id;
        let list_char = Term::app(Term::indformer(list, vec![]), char_ty.clone());
        let view = declare_primitive(
            &mut env,
            vec![],
            Term::pi(str_ty.clone(), list_char.clone()),
            PrimReduction::Op {
                symbol: "string_to_list_char",
            },
        )
        .unwrap();
        let inverse = declare_primitive(
            &mut env,
            vec![],
            Term::pi(list_char.clone(), str_ty.clone()),
            PrimReduction::Op {
                symbol: "list_char_to_string",
            },
        )
        .unwrap();
        register_literal_char_view(&mut env, string_id, char_id, view, list, nil, cons).unwrap();
        let (bool_id, _, true_id) = declare_bool(&mut env);
        let bool_type = bool_ty(bool_id);
        let neutral_string = Term::app(
            cref0(inverse),
            Term::app(Term::constructor(nil, vec![]), char_ty.clone()),
        );
        let motive = Term::Ascript(
            Box::new(Term::lam(bool_type.clone(), str_ty)),
            Box::new(Term::pi(bool_type, type0())),
        );
        let iota_to_neutral = Term::Elim {
            fam: bool_id,
            level_args: vec![],
            params: vec![],
            motive: Box::new(motive),
            methods: vec![neutral_string.clone(), neutral_string],
            indices: vec![],
            scrut: Box::new(bool_ctor(true_id)),
        };
        let stuck_view = Term::app(cref0(view), iota_to_neutral);
        assert_typed(&env, &Context::new(), &stuck_view);
        let (reduct, progress) = whnf_progress(&env, &Context::new(), &stuck_view);
        assert_eq!(
            reduct, stuck_view,
            "the closed ι argument is discarded on a neutral result"
        );
        assert!(
            !progress.iota,
            "discarded argument ι cannot discharge a δ-origin"
        );

        // A positive through the *same* ι construction: when the selected
        // method returns an admitted literal, the K3 operation consumes it.
        // That ι event legitimately propagates and the result is checked.
        let literal = declare_checked_string_literal(&mut env, "Az").unwrap();
        let checked_iota = Term::Elim {
            fam: bool_id,
            level_args: vec![],
            params: vec![],
            motive: Box::new(Term::Ascript(
                Box::new(Term::lam(bool_ty(bool_id), cref0(string_id))),
                Box::new(Term::pi(bool_ty(bool_id), type0())),
            )),
            methods: vec![cref0(literal), cref0(literal)],
            indices: vec![],
            scrut: Box::new(bool_ctor(true_id)),
        };
        let positive = Term::app(cref0(view), checked_iota);
        assert_typed(&env, &Context::new(), &positive);
        let (list_result, positive_progress) = whnf_progress(&env, &Context::new(), &positive);
        assert!(positive_progress.iota, "consumed argument ι must propagate");
        crate::check::check(&env, &Context::new(), &list_result, &list_char).unwrap();
        let expected = Term::app(
            Term::app(
                Term::app(Term::constructor(cons, vec![]), char_ty.clone()),
                checked_char_literal(&env, 65).unwrap(),
            ),
            Term::app(
                Term::app(
                    Term::app(Term::constructor(cons, vec![]), char_ty.clone()),
                    checked_char_literal(&env, 122).unwrap(),
                ),
                Term::app(Term::constructor(nil, vec![]), char_ty.clone()),
            ),
        );
        assert_eq!(list_result, expected, "NFC view keeps source scalar order");

        // Two distinct SCT-admitted recursive definitions on the same List
        // return a recurring δ-origin pair when the scrutinee is neutral.
        // Unlike a synthetic primed ledger, both sides here are closed and
        // independently kernel-typed before conversion.
        let declare_self_map = |env: &mut GlobalEnv| {
            let list_char = list_char.clone();
            let char_ty = char_ty.clone();
            declare_recursive_group(
                env,
                vec![(vec![], Term::pi(list_char.clone(), list_char.clone()))],
                |ids| {
                    let recur = Term::app(cref0(ids[0]), Term::var(1));
                    let cons_result = Term::app(
                        Term::app(
                            Term::app(Term::constructor(cons, vec![]), char_ty.clone()),
                            Term::var(2),
                        ),
                        recur,
                    );
                    let method = Term::lam(
                        char_ty.clone(),
                        Term::lam(list_char.clone(), Term::lam(list_char.clone(), cons_result)),
                    );
                    let motive = Term::Ascript(
                        Box::new(Term::lam(list_char.clone(), list_char.clone())),
                        Box::new(Term::pi(list_char.clone(), type0())),
                    );
                    vec![Term::lam(
                        list_char.clone(),
                        Term::Elim {
                            fam: list,
                            level_args: vec![],
                            params: vec![char_ty.clone()],
                            motive: Box::new(motive),
                            methods: vec![
                                Term::app(Term::constructor(nil, vec![]), char_ty),
                                method,
                            ],
                            indices: vec![],
                            scrut: Box::new(Term::var(0)),
                        },
                    )]
                },
            )
            .expect("self-map must pass SCT")[0]
        };
        let f = declare_self_map(&mut env);
        let g = declare_self_map(&mut env);
        assert_ne!(f, g);
        let lhs = Term::app(cref0(f), stuck_view.clone());
        let rhs = Term::app(cref0(g), stuck_view);
        assert_typed(&env, &Context::new(), &lhs);
        assert_typed(&env, &Context::new(), &rhs);
        delta_probe::reset();
        assert!(!convert_type(&env, &Context::new(), &lhs, &rhs));
        assert!(
            delta_probe::captures() >= 1,
            "distinct recursive δ origins must be reached"
        );
        assert!(
            delta_probe::iotas() >= 1,
            "the discarded String argument really performs ι"
        );
        assert_eq!(
            delta_probe::refusals(),
            1,
            "a discarded argument ι must not erase the recurring no-progress pair"
        );
    }

    /// Closed positive (Nil): `map_f Nil ≡ map_g Nil` — both ι-reduce to the
    /// same closed `Nil B`, so ι fires and the verdict is `true` with zero
    /// refusals. This positive converges at the post-whnf equality, so it does
    /// NOT depend on ι-discharge (contrast the two-Cons positive).
    #[test]
    fn closed_nil_positive_reduces_by_iota_without_refusal() {
        let mut env = GlobalEnv::new();
        let (list, nil, cons) = declare_list(&mut env);
        let map_f = declare_map(&mut env, list, nil, cons);
        let map_g = declare_map(&mut env, list, nil, cons);
        let (bool_id, false_id, true_id) = declare_bool(&mut env);
        let not = declare_not(&mut env, bool_id, false_id, true_id);
        let _ = cons;
        let bt = bool_ty(bool_id);
        let ctx = Context::new();
        let lhs = map_apply(
            map_f,
            bt.clone(),
            bt.clone(),
            cref0(not),
            nil_val(nil, bt.clone()),
        );
        let rhs = map_apply(map_g, bt.clone(), bt.clone(), cref0(not), nil_val(nil, bt));
        assert_typed(&env, &ctx, &lhs);
        assert_typed(&env, &ctx, &rhs);
        delta_probe::reset();
        assert!(convert_type(&env, &ctx, &lhs, &rhs));
        assert!(delta_probe::iotas() >= 1, "the Nil scrutinee must fire ι");
        assert_eq!(delta_probe::refusals(), 0);
    }

    /// Closed positive (two-Cons): `map_f L ≡ map_g L` for a closed 2-element
    /// list. Both distinct maps ι-reduce in lock-step; the ledger DISCHARGES
    /// the (map_f, map_g) pair on each ι step, letting the structural descent
    /// reach equality. This is the ι-discharge-load-bearing positive — the one
    /// that reddens under the "suppress real-ι discharge" mutation.
    #[test]
    fn closed_two_cons_positive_reduces_by_iota_without_refusal() {
        let mut env = GlobalEnv::new();
        let (list, nil, cons) = declare_list(&mut env);
        let map_f = declare_map(&mut env, list, nil, cons);
        let map_g = declare_map(&mut env, list, nil, cons);
        let (bool_id, false_id, true_id) = declare_bool(&mut env);
        let not = declare_not(&mut env, bool_id, false_id, true_id);
        let bt = bool_ty(bool_id);
        let ctx = Context::new();
        // L = Cons Bool true (Cons Bool false (Nil Bool)) — distinct elements.
        let l = cons_val(
            cons,
            bt.clone(),
            bool_ctor(true_id),
            cons_val(
                cons,
                bt.clone(),
                bool_ctor(false_id),
                nil_val(nil, bt.clone()),
            ),
        );
        let lhs = map_apply(map_f, bt.clone(), bt.clone(), cref0(not), l.clone());
        let rhs = map_apply(map_g, bt.clone(), bt.clone(), cref0(not), l);
        assert_typed(&env, &ctx, &lhs);
        assert_typed(&env, &ctx, &rhs);
        delta_probe::reset();
        assert!(convert_type(&env, &ctx, &lhs, &rhs));
        assert!(
            delta_probe::iotas() >= 1,
            "the Cons scrutinees must fire ι at each level"
        );
        assert_eq!(
            delta_probe::refusals(),
            0,
            "ι-discharge must keep the lock-step descent refusal-free"
        );
    }
}
