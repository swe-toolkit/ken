//! Size-change termination (SCT) gate (`17 §4`).
//!
//! Admitted at definition time by [`sct_check`]. Three steps:
//! 1. Scan each body for `Const` calls to group members; compute size-change
//!    matrices (`sizeRel` per arg vs param, `17 §4.2`).
//! 2. Compute the idempotent closure of self-loop matrices via Floyd-Warshall.
//! 3. Accept iff every idempotent self-loop has ≥1 `↓` on the diagonal.
//!
//! # Limitation: descent is intraprocedural — never through a helper's return
//!
//! SCT traces a structural decrease only through a **direct pattern match
//! feeding the recursive call in the same body** — not through the return value
//! of an intervening non-recursive helper. Factoring a shared guard out into a
//! helper and recursing on its result reds:
//!
//! ```text
//! NotTerminating("SCT: idempotent self-loop has no strictly-decreasing parameter")
//! ```
//!
//! **Mechanism.** `size_rel` contributes a strict `Down` on the self-loop
//! diagonal only for a `Term::Var` whose provenance is a field projection of the
//! parameter matched by the recursing body — that `(param_idx, Down)` provenance
//! is set at the Elim-method boundary in `dispatch_elim_methods` and threaded
//! through the body. An **exact reconstruction** of the matched value is `DownEq`
//! (size-preserving, never strict); constructor-wrapping, application, primitive,
//! and cast are all `Unknown`. A non-recursive helper's return is a `Const`
//! application, so `size_rel` yields `Unknown`; the self-loop matrix then carries
//! no `↓` on its diagonal and [`sct_check`] refuses. This is size-change analysis
//! over the call *group*: descent evidence comes from the recursing body's own
//! match-bound field variables, and a helper's return is opaque by construction —
//! SCT does not inline the helper and holds no size signature for it.
//!
//! **This is an intended conservative limitation, not a defect** (ruled at
//! `LANG-SCT-OPAQUE-THROUGH-HELPER-RETURN` D0). `NotTerminating` is a *refusal* —
//! the fail-closed direction. SCT's contract is soundness: it never admits a
//! non-total definition, and refusing a possibly-total one it cannot prove
//! terminating is the correct conservative behavior, never a soundness hole.
//! Tracing "`helper : List a → List a` returns a subterm ≤ its input" to the call
//! site is *interprocedural* size analysis (sized types / per-function size
//! signatures), a strictly more powerful terminator; its absence is the boundary
//! of this method, not a gap in this realization. Widening to accept it would be
//! a TCB capability extension carrying its own soundness review — a separate
//! kernel node, never a by-product of this gate.
//!
//! **Remedy (authoring-side).** Make the recursive call's decreasing argument a
//! variable bound by matching the recursing function's *own* parameter — a
//! field-projection subterm, which carries `Down` — present in that function's
//! own body. Inline the structural match into the recursive body (a direct
//! `Cons`/`Nil` match at each call site) rather than factoring it into a helper
//! and recursing on the helper's return. The exact-reconstruction path does not
//! rescue this: a reconstructed argument is `DownEq`, so it still yields no strict
//! decrease — the descent must come from a directly-matched field binder.
//!
//! Encountered twice in unrelated work, each time recorded only beside the
//! workaround: `catalog/packages/Tooling/Verification/FoKripke.ken` (the
//! `fok_check_tree → fok_check_rule → fok_check_forall_right → fok_check_tree`
//! clique, where a `fok_single_cert : List FokCert → Option FokCert` singleton
//! guard was inlined as a direct `Cons`/`Nil` match at each call site) and
//! `crates/ken-elaborator/tests/ds5b_dependent_match_refinement_acceptance.rs`.

use std::collections::{BTreeMap, BTreeSet};

use crate::conv::whnf_owned;
use crate::env::{Context, GlobalEnv};
use crate::inductive::{peel_app, recursive_shapes};
use crate::subst::{subst0, weaken};
use crate::term::{GlobalId, Term};

// ---------------------------------------------------------------------------
// Size ordering and entry composition
// ---------------------------------------------------------------------------

/// Size relation between caller argument and callee parameter (`17 §4.2`).
/// Ordered `? < ↓= < ↓`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum SizeOrd {
    Unknown,
    DownEq,
    Down,
}

/// Compose two consecutive size-relation steps (`17 §4.3`).
///
/// `a` = relation from the caller's param to the intermediate param (first
/// call); `b` = relation from the intermediate to the final param (second
/// call).  A `?` at EITHER end breaks the thread.
pub fn compose_ord(a: SizeOrd, b: SizeOrd) -> SizeOrd {
    use SizeOrd::*;
    match (a, b) {
        (Down, Down) | (Down, DownEq) | (DownEq, Down) => Down,
        (DownEq, DownEq) => DownEq,
        _ => Unknown, // any Unknown step breaks the thread
    }
}

// ---------------------------------------------------------------------------
// Size-change matrices
// ---------------------------------------------------------------------------

/// Size-change matrix for one call edge.  `entries[i][j]` = `sizeRel` of
/// caller param `i` to callee param `j`.
#[derive(Clone, Debug, PartialEq)]
struct ScMatrix {
    entries: Vec<Vec<SizeOrd>>,
    nrows: usize, // caller params
    ncols: usize, // callee params
}

impl ScMatrix {
    fn zero(nrows: usize, ncols: usize) -> Self {
        Self {
            entries: vec![vec![SizeOrd::Unknown; ncols]; nrows],
            nrows,
            ncols,
        }
    }

    /// Matrix product `self ⊙ rhs`.  `self.ncols` must equal `rhs.nrows`.
    fn compose(&self, rhs: &ScMatrix) -> ScMatrix {
        assert_eq!(self.ncols, rhs.nrows);
        let mut out = ScMatrix::zero(self.nrows, rhs.ncols);
        for i in 0..self.nrows {
            for k in 0..rhs.ncols {
                let mut best = SizeOrd::Unknown;
                for j in 0..self.ncols {
                    let v = compose_ord(self.entries[i][j], rhs.entries[j][k]);
                    if v > best {
                        best = v;
                    }
                }
                out.entries[i][k] = best;
            }
        }
        out
    }

    fn is_square(&self) -> bool {
        self.nrows == self.ncols
    }

    fn is_idempotent(&self) -> bool {
        if !self.is_square() {
            return false;
        }
        self.compose(self) == *self
    }

    fn has_strict_diagonal(&self) -> bool {
        (0..self.nrows).any(|i| self.entries[i][i] == SizeOrd::Down)
    }
}

// ---------------------------------------------------------------------------
// Provenance tracking
// ---------------------------------------------------------------------------

/// Per-variable size relation to a root parameter.
/// Index 0 = Var(0) in the current scope.
type Provenances = Vec<Option<(usize, SizeOrd)>>;

fn prov_push(p: &Provenances, entry: Option<(usize, SizeOrd)>) -> Provenances {
    let mut v = vec![entry];
    v.extend_from_slice(p);
    v
}

fn prov_get(p: &Provenances, i: usize) -> Option<(usize, SizeOrd)> {
    p.get(i).and_then(|x| *x)
}

/// Tags a bound variable as *exactly* field `field_pos` (0-indexed, positional)
/// of an `n_fields`-arity destructuring of caller parameter `param_idx` via
/// constructor `ctor` — i.e. the variable this tag is attached to is the raw
/// binder the match compiler introduced for that field, nothing more.
///
/// `sct-reconstruction-descent` (shape (b)): this is the load-bearing
/// soundness surface. It is consulted only by [`is_exact_reconstruction`],
/// which requires *every* field of a reconstruction to match its tag
/// positionally and by constructor+param — any added structure, reorder, or
/// substitution loses the match and the reconstruction is `Unknown`, never a
/// false `DownEq`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct ReconTag {
    param_idx: usize,
    ctor: GlobalId,
    n_fields: usize,
    field_pos: usize,
}

/// Per-variable reconstruction tag, threaded in lockstep with [`Provenances`]
/// (same push/pop sites, same indexing — `Var(i)`'s tag, if any, describes
/// the same binder `Provenances[i]` describes). Index 0 = Var(0).
type Reconstructions = Vec<Option<ReconTag>>;

fn recon_push(r: &Reconstructions, entry: Option<ReconTag>) -> Reconstructions {
    let mut v = vec![entry];
    v.extend_from_slice(r);
    v
}

fn recon_get(r: &Reconstructions, i: usize) -> Option<ReconTag> {
    r.get(i).and_then(|x| *x)
}

/// Does `arg` peel to `App*(Constructor{id}, args)` where `args` are *exactly*
/// the raw, positionally-ordered field binders of an `n_fields`-arity
/// destructuring of `param_idx` via constructor `id` — i.e. an exact,
/// same-size reconstruction of `param_idx`'s matched value (`Suc m2` where
/// `m2` was bound by matching `param_idx` against `Suc m2`)?
///
/// **The sole unsafe vector for this WP is over-firing this predicate** — see
/// `docs/program/wp/sct-reconstruction-descent.md` §"soundness boundary".
/// Every one of the following must hold or this returns `false` (⇒ caller
/// falls back to `Unknown`, the safe direction):
/// - the head is a bare `Term::Constructor` (not a `Const`, `IndFormer`, …);
/// - each argument is a **bare `Term::Var`**, never itself an application,
///   constant, or further constructor (rules out `badAck2`'s size-increasing
///   `Suc (Suc m2)` — its outer arg is `App(Ctor, App(Ctor, Var))`, not a raw
///   `Var`, so the inner `Var` check fails at position 0);
/// - `args.len()` equals the tag's recorded `n_fields` (rules out a partial
///   or over-applied reconstruction);
/// - each `args[j]`'s tag has the **same** `ctor` (rules out WRONG-CTOR),
///   the **same** `param_idx` (a reconstruction of a *different* param gives
///   no relation to this one), and **`field_pos == j`** (rules out REORDER —
///   a swapped positional match is not the identity reconstruction).
///
/// A tag lookup miss (an untagged var — an IH slot, a deferred continuation
/// slot with no known scrutinee provenance, or any ordinary binder) also
/// fails the check (rules out WRONG-FIELD: passing some other in-scope var).
fn is_exact_reconstruction(param_idx: usize, arg: &Term, recon: &Reconstructions) -> bool {
    let (head, args) = peel_app(arg);
    let Term::Constructor { id: ctor_id, .. } = head else {
        return false;
    };
    let n = args.len();
    for (j, a) in args.iter().enumerate() {
        let Term::Var(v) = a else {
            return false;
        };
        match recon_get(recon, *v) {
            Some(tag)
                if tag.param_idx == param_idx
                    && tag.ctor == ctor_id
                    && tag.n_fields == n
                    && tag.field_pos == j => {}
            _ => return false,
        }
    }
    true
}

/// Size relation of `arg` to parameter `param_idx` (`17 §4.2`).
///
/// Two ways an argument can relate to `param_idx`: it is exactly the bound
/// variable holding a known-related value (`prov`), or it is an **exact
/// reconstruction** of `param_idx`'s matched value via the same constructor
/// and positionally-raw fields (`recon`, `sct-reconstruction-descent`) — a
/// reconstruction is never strictly smaller, so it contributes `DownEq`
/// only, **never `Down`**.
fn size_rel(param_idx: usize, arg: &Term, prov: &Provenances, recon: &Reconstructions) -> SizeOrd {
    if let Term::Var(i) = arg {
        if let Some((p, ord)) = prov_get(prov, *i) {
            if p == param_idx {
                return ord;
            }
        }
    }
    if is_exact_reconstruction(param_idx, arg, recon) {
        return SizeOrd::DownEq;
    }
    SizeOrd::Unknown // constructor-wrapping (inexact), app, prim, cast are all ?
}

// ---------------------------------------------------------------------------
// Call extraction
// ---------------------------------------------------------------------------

struct CallEdge {
    caller: usize,
    callee: usize,
    matrix: ScMatrix,
}

/// One not-yet-bound binder's provenance + reconstruction tag, queued in the
/// order the match-compiler's `Lam`s bind them. Bundled (rather than two
/// parallel queues) so a slot's `prov` and `recon` can never drift out of
/// sync as `enter_method` consumes the queue one binder at a time.
#[derive(Clone, Copy, Debug, Default)]
struct PendingSlot {
    prov: Option<(usize, SizeOrd)>,
    recon: Option<ReconTag>,
}

/// Ordered pending queue for one constructor's own arity: `n_fields` field
/// slots (each `field_prov`, and — iff the scrutinee's own param is known —
/// a [`ReconTag`] positionally identifying it as field `j` of `ctor`)
/// followed by `n_ihs` IH slots (always empty) — the order the
/// match-compiler binds them in.
fn ctor_pending(
    n_fields: usize,
    n_ihs: usize,
    field_prov: Option<(usize, SizeOrd)>,
    ctor: GlobalId,
) -> Vec<PendingSlot> {
    let param_idx = field_prov.map(|(pi, _)| pi);
    let mut v = Vec::with_capacity(n_fields + n_ihs);
    v.extend((0..n_fields).map(|field_pos| PendingSlot {
        prov: field_prov,
        recon: param_idx.map(|param_idx| ReconTag {
            param_idx,
            ctor,
            n_fields,
            field_pos,
        }),
    }));
    v.extend(std::iter::repeat(PendingSlot::default()).take(n_ihs));
    v
}

/// Peel a method body's leading `Lam` binders against `pending` (front =
/// next binder's provenance).
///
/// `pending` is *not* assumed to be a flat run of exactly `pending.len()`
/// leading lambdas: the match-compiler can interleave a **nested**
/// sub-pattern-split `Elim` before all of the current constructor's own
/// fields/IHs are bound (`sct-completeness` #12 — e.g. `Node (Node ll lc
/// lr) c r`, whose `Node` method binds only `l` before splitting on it,
/// deferring `c, r` and both IH slots into each branch of that split).
/// When that happens, `dispatch_elim_methods` recurses into the nested
/// split with the *remaining* `pending` threaded through as a
/// continuation, so every branch still binds the deferred slots — with
/// their true `field_prov`/`None` — after its own fresh arity, regardless
/// of nesting depth.
///
/// Only a bare `Term::Var` scrutinee is recognized as a genuine nested
/// split of the fields currently being bound (the match-compiler only
/// ever splits on an already-bound variable this way); anything else
/// falls back to the original flat-peel behavior — stop and hand off to
/// `collect_calls` generically, which pushes `None` for any further
/// binders. That fallback is the pre-existing, already-sound
/// under-assignment (over-rejection is the safe direction) — this
/// function only ever *adds* correctly-scoped `Down`/`None` assignments
/// it can positively justify, never guesses.
fn enter_method<'a>(
    mut term: &'a Term,
    mut pending: &[PendingSlot],
    prov: &Provenances,
    recon: &Reconstructions,
    caller_idx: usize,
    n_caller: usize,
    group: &[(GlobalId, usize)],
    env: &GlobalEnv,
    out: &mut Vec<CallEdge>,
) {
    let mut cur_prov = prov.clone();
    let mut cur_recon = recon.clone();
    loop {
        if pending.is_empty() {
            collect_calls(
                term, caller_idx, n_caller, group, &cur_prov, &cur_recon, env, out,
            );
            return;
        }
        match term {
            Term::Lam(_, body) => {
                cur_prov = prov_push(&cur_prov, pending[0].prov);
                cur_recon = recon_push(&cur_recon, pending[0].recon);
                pending = &pending[1..];
                term = body;
            }
            Term::Elim { scrut, .. } if matches!(scrut.as_ref(), Term::Var(_)) => {
                dispatch_elim_methods(
                    term, caller_idx, n_caller, group, &cur_prov, &cur_recon, env, out, pending,
                );
                return;
            }
            _ => break,
        }
    }
    collect_calls(
        term, caller_idx, n_caller, group, &cur_prov, &cur_recon, env, out,
    );
}

/// Shared `Term::Elim` dispatch: scan `params`/`motive`/`indices`/`scrut`
/// for calls, compute the scrutinee's field provenance, then recurse into
/// each constructor method with its own fresh arity queue followed by
/// `continuation` (the enclosing constructor's still-unbound fields/IHs —
/// empty at the top level, from `collect_calls`'s own `Elim` arm; nonempty
/// only when `enter_method` threads a nested split's remainder through).
fn dispatch_elim_methods(
    term: &Term,
    caller_idx: usize,
    n_caller: usize,
    group: &[(GlobalId, usize)],
    prov: &Provenances,
    recon: &Reconstructions,
    env: &GlobalEnv,
    out: &mut Vec<CallEdge>,
    continuation: &[PendingSlot],
) {
    let Term::Elim {
        fam,
        params,
        motive,
        methods,
        indices,
        scrut,
        ..
    } = term
    else {
        return;
    };
    for p in params {
        collect_calls(p, caller_idx, n_caller, group, prov, recon, env, out);
    }
    collect_calls(motive, caller_idx, n_caller, group, prov, recon, env, out);
    for ix in indices {
        collect_calls(ix, caller_idx, n_caller, group, prov, recon, env, out);
    }
    collect_calls(scrut, caller_idx, n_caller, group, prov, recon, env, out);

    let scrut_prov = match scrut.as_ref() {
        Term::Var(i) => prov_get(prov, *i),
        _ => None,
    };
    let field_prov = scrut_prov.map(|(pi, _)| (pi, SizeOrd::Down));

    if let Some(ind) = env.inductive(*fam) {
        for (k, method) in methods.iter().enumerate() {
            if k >= ind.constructors.len() {
                break;
            }
            let c = &ind.constructors[k];
            let n_fields = c.args.len();
            // Use the kernel's complete recursive-shape producer. Falling back
            // to every field on an impossible post-admission derivation error
            // is conservative: over-counting loses SCT precision, while
            // under-counting can attach decreasing provenance to an IH slot.
            let n_ihs = recursive_shapes(env, c, *fam, ind.params.len())
                .map(|shapes| shapes.len())
                .unwrap_or(c.args.len());
            let mut own_pending = ctor_pending(n_fields, n_ihs, field_prov, c.id);
            own_pending.extend_from_slice(continuation);
            enter_method(
                method,
                &own_pending,
                prov,
                recon,
                caller_idx,
                n_caller,
                group,
                env,
                out,
            );
        }
    } else {
        for method in methods {
            collect_calls(method, caller_idx, n_caller, group, prov, recon, env, out);
        }
    }
}

/// Traverse `term` collecting edges for all `Const` calls to group members.
fn collect_calls(
    term: &Term,
    caller_idx: usize,
    n_caller: usize,
    group: &[(GlobalId, usize)],
    prov: &Provenances,
    recon: &Reconstructions,
    env: &GlobalEnv,
    out: &mut Vec<CallEdge>,
) {
    match term {
        Term::App(_, _) => {
            let (head, args) = peel_app(term);
            let mut head_is_applied_group_call = false;
            if let Term::Const { id, .. } = &head {
                if let Some(callee_idx) = group.iter().position(|(gid, _)| gid == id) {
                    head_is_applied_group_call = true;
                    let n_callee = group[callee_idx].1;
                    let mut m = ScMatrix::zero(n_caller, n_callee);
                    for (j, arg) in args.iter().enumerate().take(n_callee) {
                        for i in 0..n_caller {
                            m.entries[i][j] = size_rel(i, arg, prov, recon);
                        }
                    }
                    out.push(CallEdge {
                        caller: caller_idx,
                        callee: callee_idx,
                        matrix: m,
                    });
                }
            }
            // Recurse into head — unless it's a group-member Const already
            // handled above as the applied call above: re-collecting it would
            // hit the bare-occurrence arm and push a second, spurious
            // ?-everywhere self-loop edge alongside the real one just computed
            // from `args`. Args always recurse (an argument position is never
            // "the same application").
            if !head_is_applied_group_call {
                collect_calls(&head, caller_idx, n_caller, group, prov, recon, env, out);
            }
            for arg in &args {
                collect_calls(arg, caller_idx, n_caller, group, prov, recon, env, out);
            }
        }
        Term::Lam(a, body) => {
            collect_calls(a, caller_idx, n_caller, group, prov, recon, env, out);
            let p2 = prov_push(prov, None);
            let r2 = recon_push(recon, None);
            collect_calls(body, caller_idx, n_caller, group, &p2, &r2, env, out);
        }
        Term::Pi(a, b) | Term::Sigma(a, b) => {
            collect_calls(a, caller_idx, n_caller, group, prov, recon, env, out);
            let p2 = prov_push(prov, None);
            let r2 = recon_push(recon, None);
            collect_calls(b, caller_idx, n_caller, group, &p2, &r2, env, out);
        }
        Term::Let { ty, val, body } => {
            collect_calls(ty, caller_idx, n_caller, group, prov, recon, env, out);
            collect_calls(val, caller_idx, n_caller, group, prov, recon, env, out);
            let p2 = prov_push(prov, None);
            let r2 = recon_push(recon, None);
            collect_calls(body, caller_idx, n_caller, group, &p2, &r2, env, out);
        }
        Term::Elim { .. } => {
            dispatch_elim_methods(
                term,
                caller_idx,
                n_caller,
                group,
                prov,
                recon,
                env,
                out,
                &[],
            );
        }
        // Terms with no binders: recurse uniformly.
        Term::Pair(a, b) | Term::Ascript(a, b) => {
            collect_calls(a, caller_idx, n_caller, group, prov, recon, env, out);
            collect_calls(b, caller_idx, n_caller, group, prov, recon, env, out);
        }
        Term::Quot(a, r, e) => {
            collect_calls(a, caller_idx, n_caller, group, prov, recon, env, out);
            collect_calls(r, caller_idx, n_caller, group, prov, recon, env, out);
            collect_calls(e, caller_idx, n_caller, group, prov, recon, env, out);
        }
        Term::Proj1(p)
        | Term::Proj2(p)
        | Term::Refl(p)
        | Term::QuotClass(p)
        | Term::Trunc(p)
        | Term::TruncProj(p) => {
            collect_calls(p, caller_idx, n_caller, group, prov, recon, env, out);
        }
        Term::Eq(a, x, y) => {
            collect_calls(a, caller_idx, n_caller, group, prov, recon, env, out);
            collect_calls(x, caller_idx, n_caller, group, prov, recon, env, out);
            collect_calls(y, caller_idx, n_caller, group, prov, recon, env, out);
        }
        Term::Cast(a, b, e, t) => {
            collect_calls(a, caller_idx, n_caller, group, prov, recon, env, out);
            collect_calls(b, caller_idx, n_caller, group, prov, recon, env, out);
            collect_calls(e, caller_idx, n_caller, group, prov, recon, env, out);
            collect_calls(t, caller_idx, n_caller, group, prov, recon, env, out);
        }
        Term::J(m, d, e) => {
            collect_calls(m, caller_idx, n_caller, group, prov, recon, env, out);
            collect_calls(d, caller_idx, n_caller, group, prov, recon, env, out);
            collect_calls(e, caller_idx, n_caller, group, prov, recon, env, out);
        }
        Term::QuotElim {
            motive,
            method,
            respect,
            scrut,
        } => {
            collect_calls(motive, caller_idx, n_caller, group, prov, recon, env, out);
            collect_calls(method, caller_idx, n_caller, group, prov, recon, env, out);
            collect_calls(respect, caller_idx, n_caller, group, prov, recon, env, out);
            collect_calls(scrut, caller_idx, n_caller, group, prov, recon, env, out);
        }
        Term::Absurd(motive, proof) => {
            collect_calls(motive, caller_idx, n_caller, group, prov, recon, env, out);
            collect_calls(proof, caller_idx, n_caller, group, prov, recon, env, out);
        }
        Term::Const { id, .. } => {
            // A bare (unapplied) group-member occurrence: model as a
            // ?-everywhere self-loop. ScMatrix::zero = all SizeOrd::Unknown;
            // that matrix is idempotent with no strict diagonal, so
            // sct_check rejects. Bare self-references cannot be certified
            // terminating — use an eliminator.
            if let Some(callee_idx) = group.iter().position(|(gid, _)| gid == id) {
                let n_callee = group[callee_idx].1;
                out.push(CallEdge {
                    caller: caller_idx,
                    callee: callee_idx,
                    matrix: ScMatrix::zero(n_caller, n_callee),
                });
            }
        }
        // Leaves: no sub-terms with calls.
        Term::Var(_)
        | Term::Type(_)
        | Term::Omega(_)
        | Term::IndFormer { .. }
        | Term::Constructor { .. }
        | Term::IntLit(_) => {}
    }
}

// ---------------------------------------------------------------------------
// Composition-set closure (correct SCT algorithm)
// ---------------------------------------------------------------------------

/// Compute the composition closure of the call-edge set and return every
/// distinct idempotent self-loop matrix.
///
/// The size-change principle (Ben-Amram / Lee–Jones) requires that **every**
/// idempotent matrix in the reachable composition set has a strict diagonal —
/// not just the element-wise max (union) over all paths.  The union
/// over-approximates: two distinct loops `M_A = [[↓]]` and `M_B = [[↓=]]`
/// union to `[[↓]]`, making the gate miss `M_B`'s lack of strict decrease and
/// wrongly admit a non-terminating definition.
///
/// This function keeps each distinct `(caller, callee, matrix)` triple
/// separately; the closure is closed under composition until no new triple
/// appears.  Idempotent self-loops are then collected without merging.
fn composition_closure_self_loops(edges: &[CallEdge]) -> Vec<(usize, ScMatrix)> {
    // G* = full reachable set of (caller, callee, matrix) triples.
    let mut closure: Vec<(usize, usize, ScMatrix)> = Vec::new();

    // Seed from direct edges.
    for e in edges {
        let triple = (e.caller, e.callee, e.matrix.clone());
        if !closure.contains(&triple) {
            closure.push(triple);
        }
    }

    // Close under composition: each round works from a snapshot so that new
    // entries discovered this round are composed in the next round.
    loop {
        let snap = closure.clone();
        let mut added = false;
        for &(ci, cj, ref mi) in &snap {
            for &(cj2, ck, ref mj) in &snap {
                if cj != cj2 || mi.ncols != mj.nrows {
                    continue;
                }
                let composed = mi.compose(mj);
                let triple = (ci, ck, composed);
                if !closure.contains(&triple) {
                    closure.push(triple);
                    added = true;
                }
            }
        }
        if !added {
            break;
        }
    }

    // Collect all distinct idempotent self-loop matrices.
    closure
        .into_iter()
        .filter_map(|(i, k, m)| {
            if i == k && m.is_idempotent() {
                Some((i, m))
            } else {
                None
            }
        })
        .collect()
}

// ---------------------------------------------------------------------------
// Public API
// ---------------------------------------------------------------------------

/// Count the number of leading `Lam` binders.
pub fn count_params(body: &Term) -> usize {
    let mut n = 0;
    let mut cur = body;
    while let Term::Lam(_, b) = cur {
        n += 1;
        cur = b;
    }
    n
}

/// The maximal Π telescope of a recursive member's declared type.
///
/// Weak-head reduction is demand-driven at each codomain, so a Π hidden behind
/// a reducible head still contributes a parameter. A Π in the return type is
/// deliberately part of the telescope: SCT dimensions the eta-long body, not
/// merely the lambdas visible in the producer's original syntax.
fn declared_telescope(
    env: &GlobalEnv,
    id: GlobalId,
) -> crate::error::KernelResult<(Vec<Term>, Context)> {
    let (_, mut ty) = env.const_type(id).ok_or_else(|| {
        crate::error::KernelError::IllFormedDecl(format!(
            "SCT: recursive group member {id:?} has no declared type"
        ))
    })?;
    let mut doms = Vec::new();
    let mut ctx = Context::new();
    loop {
        match whnf_owned(env, &ctx, ty) {
            Term::Pi(dom, cod) => {
                let dom = *dom;
                ctx.push(dom.clone());
                doms.push(dom);
                ty = *cod;
            }
            _ => return Ok((doms, ctx)),
        }
    }
}

pub(crate) fn declared_arity(env: &GlobalEnv, id: GlobalId) -> crate::error::KernelResult<usize> {
    Ok(declared_telescope(env, id)?.0.len())
}

/// Canonical eta-head for SCT analysis below the declared telescope `ctx` of
/// length `n`.
///
/// Conceptually this builds
/// `λx₀ ... xₙ₋₁. body↑n x₀ ... xₙ₋₁`, then returns the term beneath those
/// exactly `n` binders. Each application weak-head-reduces only its function
/// head far enough to expose and fire that eta β-redex. The final inner term is
/// not normalized: an eliminator or transport in its body remains for
/// `collect_calls` to traverse exactly as before.
fn canonical_inner_in(env: &GlobalEnv, ctx: &Context, body: &Term, n: usize) -> Term {
    let mut inner = weaken(body, n as i64);
    for k in (0..n).rev() {
        let head = whnf_owned(env, ctx, inner);
        inner = match head {
            Term::Lam(_, lam_body) => subst0(&lam_body, &Term::var(k)),
            other => Term::app(other, Term::var(k)),
        };
    }
    inner
}

#[cfg(test)]
fn canonical_inner(
    env: &GlobalEnv,
    id: GlobalId,
    body: &Term,
    n: usize,
) -> crate::error::KernelResult<Term> {
    let (_, ctx) = declared_telescope(env, id)?;
    Ok(canonical_inner_in(env, &ctx, body, n))
}

/// Build provenance for the outermost `n` lambda parameters.
/// `Var(0)` = innermost param = `param (n-1)`.
fn initial_prov(n: usize) -> Provenances {
    (0..n).map(|k| Some((n - 1 - k, SizeOrd::DownEq))).collect()
}

/// Build the (empty) reconstruction tags for the outermost `n` lambda
/// parameters — a group's own formal parameters are never reconstructions of
/// anything, only fields bound inside a match arm can be.
fn initial_recon(n: usize) -> Reconstructions {
    vec![None; n]
}

/// SCT gate: accept iff every idempotent self-loop has ≥1 `↓` on the diagonal.
/// Returns the union of strict diagonal positions of those loops, by member;
/// conversion uses the very same closure and parameter coordinates as admission.
///
/// `group_bodies` = `(id, body)` for each member of the mutually-recursive
/// group. Bodies are eta-canonicalized at the declared Π arity; they may have
/// fewer leading lambdas. All members must be pre-admitted as opaque.
pub fn sct_check(
    env: &GlobalEnv,
    group_bodies: &[(GlobalId, Term)],
) -> crate::error::KernelResult<BTreeMap<GlobalId, BTreeSet<usize>>> {
    if group_bodies.is_empty() {
        return Ok(BTreeMap::new());
    }

    let telescopes = group_bodies
        .iter()
        .map(|(id, _body)| declared_telescope(env, *id))
        .collect::<crate::error::KernelResult<Vec<_>>>()?;
    let group: Vec<(GlobalId, usize)> = group_bodies
        .iter()
        .zip(&telescopes)
        .map(|((id, _body), (doms, _))| (*id, doms.len()))
        .collect();

    let mut edges: Vec<CallEdge> = Vec::new();
    for (caller_idx, (_id, body)) in group_bodies.iter().enumerate() {
        let n = group[caller_idx].1;
        let inner = canonical_inner_in(env, &telescopes[caller_idx].1, body, n);
        let prov = initial_prov(n);
        let recon = initial_recon(n);
        collect_calls(
            &inner, caller_idx, n, &group, &prov, &recon, env, &mut edges,
        );
    }

    let mut decreasing: BTreeMap<GlobalId, BTreeSet<usize>> =
        group.iter().map(|(id, _)| (*id, BTreeSet::new())).collect();
    // The closure preserves its caller identity; no second graph, parameter
    // count, or matrix product can drift from the actual admission decision.
    for (caller, m) in composition_closure_self_loops(&edges) {
        if !m.has_strict_diagonal() {
            return Err(crate::error::KernelError::NotTerminating(
                "SCT: idempotent self-loop has no strictly-decreasing parameter".into(),
            ));
        }
        decreasing
            .get_mut(&group[caller].0)
            .expect("group member")
            .extend((0..m.nrows).filter(|&i| m.entries[i][i] == SizeOrd::Down));
    }
    Ok(decreasing)
}

#[cfg(test)]
mod tests {
    use super::*;

    // -----------------------------------------------------------------------
    // `sct-reconstruction-descent` — direct unit tests of the load-bearing
    // `is_exact_reconstruction` predicate.
    //
    // AC3 requires the `DownEq`-only / exact-reconstruction boundary to be
    // *tested*, not just asserted. The REORDER/WRONG-FIELD/WRONG-CTOR near-
    // misses are pinned here directly against the predicate rather than as
    // full elaborated `.ken` programs: constructing a surface program that is
    // (a) genuinely non-terminating and (b) would *only* be wrongly accepted
    // by a positionally-blind version of this exact predicate turns out to be
    // nontrivial — a naive "swap two fields on the recursive call" surface
    // program (`f (m,n) = f (n-derived, m-derived)`) is easy to accidentally
    // make into a *real*, differently-shaped terminating descent (a
    // decreasing potential function on `m+n`), which is a legitimate accept,
    // not a discriminator at all. Testing the predicate directly is strictly
    // more precise for exactly this shape of question — it isolates the
    // mechanism from the surrounding SCT composition machinery, per
    // [[isolate-mechanism-from-orthogonal-fail-closed-gates]] — while
    // `badAck`/`badAck2`/`ack` (below, via the elaborator integration tests)
    // cover the end-to-end accept/reject behavior for the shapes that ARE
    // unambiguous at the surface level.
    // -----------------------------------------------------------------------

    const CTOR_A: GlobalId = GlobalId(9001);
    const CTOR_B: GlobalId = GlobalId(9002);

    /// `recon[i]` = tag for `Var(i)` directly (no reordering) — these tests
    /// exercise the predicate in isolation, not the real field-to-Var
    /// assignment `ctor_pending`/`enter_method` produce (that end-to-end
    /// wiring is covered by the elaborator-level `ack`/`badAck`/`badAck2`
    /// tests instead).
    fn recons(entries: Vec<Option<ReconTag>>) -> Reconstructions {
        entries
    }

    fn tag(param_idx: usize, ctor: GlobalId, n_fields: usize, field_pos: usize) -> ReconTag {
        ReconTag {
            param_idx,
            ctor,
            n_fields,
            field_pos,
        }
    }

    #[test]
    fn is_exact_reconstruction_positive() {
        // `C x0 x1` reconstructing param 0's C-destructuring, exact position.
        let recon = recons(vec![Some(tag(0, CTOR_A, 2, 0)), Some(tag(0, CTOR_A, 2, 1))]);
        let arg = Term::app(
            Term::app(Term::constructor(CTOR_A, vec![]), Term::var(0)),
            Term::var(1),
        );
        assert!(is_exact_reconstruction(0, &arg, &recon));
        // A different param's check must fail (recon targets param 0, not 1).
        assert!(!is_exact_reconstruction(1, &arg, &recon));
    }

    #[test]
    fn is_exact_reconstruction_reorder_rejected() {
        // `C x1 x0` — same fields, same ctor, POSITIONALLY SWAPPED.
        let recon = recons(vec![Some(tag(0, CTOR_A, 2, 0)), Some(tag(0, CTOR_A, 2, 1))]);
        let arg = Term::app(
            Term::app(Term::constructor(CTOR_A, vec![]), Term::var(1)),
            Term::var(0),
        );
        assert!(
            !is_exact_reconstruction(0, &arg, &recon),
            "positional swap must not be treated as an exact reconstruction"
        );
    }

    #[test]
    fn is_exact_reconstruction_wrong_field_rejected() {
        // `C x0 z` — z is an in-scope var with NO tag (not a field of this
        // destructuring at all).
        let recon = recons(vec![
            Some(tag(0, CTOR_A, 2, 0)),
            Some(tag(0, CTOR_A, 2, 1)),
            None,
        ]);
        let arg = Term::app(
            Term::app(Term::constructor(CTOR_A, vec![]), Term::var(0)),
            Term::var(2),
        );
        assert!(
            !is_exact_reconstruction(0, &arg, &recon),
            "substituting an untagged var must not be treated as an exact reconstruction"
        );
    }

    #[test]
    fn is_exact_reconstruction_wrong_ctor_rejected() {
        // `D x0 x1` — fields tagged for ctor A, reconstructed via ctor B.
        let recon = recons(vec![Some(tag(0, CTOR_A, 2, 0)), Some(tag(0, CTOR_A, 2, 1))]);
        let arg = Term::app(
            Term::app(Term::constructor(CTOR_B, vec![]), Term::var(0)),
            Term::var(1),
        );
        assert!(
            !is_exact_reconstruction(0, &arg, &recon),
            "reconstructing via a different constructor must not be treated as an exact reconstruction"
        );
    }

    #[test]
    fn is_exact_reconstruction_structural_increase_rejected() {
        // `C (C x0 x1) x1` — arg 0 is itself a further application, not a
        // bare Var (badAck2's `Suc (Suc m2)` shape, generalized).
        let recon = recons(vec![Some(tag(0, CTOR_A, 2, 0)), Some(tag(0, CTOR_A, 2, 1))]);
        let inner = Term::app(
            Term::app(Term::constructor(CTOR_A, vec![]), Term::var(0)),
            Term::var(1),
        );
        let arg = Term::app(
            Term::app(Term::constructor(CTOR_A, vec![]), inner),
            Term::var(1),
        );
        assert!(
            !is_exact_reconstruction(0, &arg, &recon),
            "a net structural increase (non-bare-Var field) must not be treated as an exact reconstruction"
        );
    }

    #[test]
    fn is_exact_reconstruction_non_constructor_head_rejected() {
        // Applying a non-constructor head (e.g. a Const) is never a
        // reconstruction, regardless of its args' tags.
        let recon = recons(vec![Some(tag(0, CTOR_A, 1, 0))]);
        let arg = Term::app(Term::const_(GlobalId(1), vec![]), Term::var(0));
        assert!(!is_exact_reconstruction(0, &arg, &recon));
    }

    /// Promise class: durable invariant. The SCT dimension is the complete
    /// declared Π telescope, including a Π in the return type; body syntax is
    /// an independent control and deliberately exposes only one lambda.
    #[test]
    fn declared_telescope_is_maximal_and_not_body_counted() {
        let mut env = GlobalEnv::new();
        let sort = Term::Type(crate::term::Level::zero());
        let ty = Term::pi(sort.clone(), Term::pi(sort.clone(), sort.clone()));
        let id = crate::check::declare_postulate(
            &mut env,
            "SCT declared-telescope control".to_string(),
            vec![],
            ty,
        )
        .expect("control declaration");
        let body_control = Term::lam(sort, Term::var(0));

        assert_eq!(count_params(&body_control), 1, "pre-fix body reading");
        assert_eq!(declared_arity(&env, id).unwrap(), 2, "maximal telescope");
    }

    /// Promise class: durable invariant. Canonical bodies retain the exact
    /// pre-change analysed inner term; no interior normalisation is allowed.
    #[test]
    fn canonical_eta_head_preserves_canonical_body_inner() {
        let mut env = GlobalEnv::new();
        let sort = Term::Type(crate::term::Level::zero());
        let ty = Term::pi(sort.clone(), Term::pi(sort.clone(), sort.clone()));
        let id = crate::check::declare_postulate(
            &mut env,
            "SCT canonical-body control".to_string(),
            vec![],
            ty,
        )
        .expect("control declaration");
        let body = Term::lam(sort.clone(), Term::lam(sort, Term::var(0)));

        assert_eq!(canonical_inner(&env, id, &body, 2).unwrap(), Term::var(0));
    }

    /// Promise class: durable invariant. A definitionally transparent head
    /// wrapper cannot make admission and SCT analyse different parameter
    /// dimensions: head-only canonicalisation exposes the same lambda without
    /// reducing its interior.
    #[test]
    fn canonical_eta_head_realigns_wrapped_body() {
        let mut env = GlobalEnv::new();
        let sort = Term::Type(crate::term::Level::zero());
        let ty = Term::pi(sort.clone(), sort.clone());
        let id = crate::check::declare_postulate(
            &mut env,
            "SCT wrapped-body control".to_string(),
            vec![],
            ty.clone(),
        )
        .expect("control declaration");
        let body = Term::Ascript(Box::new(Term::lam(sort, Term::var(0))), Box::new(ty));

        assert_eq!(count_params(&body), 0, "pre-fix body reading");
        assert_eq!(canonical_inner(&env, id, &body, 1).unwrap(), Term::var(0));
    }

    #[test]
    fn compose_table() {
        use SizeOrd::*;
        // Strict decrease dominates only when second step is not Unknown.
        assert_eq!(compose_ord(Down, Down), Down);
        assert_eq!(compose_ord(Down, DownEq), Down);
        assert_eq!(compose_ord(Down, Unknown), Unknown); // ? breaks thread
        assert_eq!(compose_ord(DownEq, Down), Down);
        assert_eq!(compose_ord(DownEq, DownEq), DownEq);
        assert_eq!(compose_ord(DownEq, Unknown), Unknown);
        assert_eq!(compose_ord(Unknown, Down), Unknown);
        assert_eq!(compose_ord(Unknown, DownEq), Unknown);
        assert_eq!(compose_ord(Unknown, Unknown), Unknown);
    }

    #[test]
    fn loop_self_loop_rejected() {
        // M = [[↓=]] — self-loop, no strict decrease.
        let m = ScMatrix {
            entries: vec![vec![SizeOrd::DownEq]],
            nrows: 1,
            ncols: 1,
        };
        assert!(m.is_idempotent());
        assert!(!m.has_strict_diagonal());
    }

    #[test]
    fn strict_self_loop_accepted() {
        let m = ScMatrix {
            entries: vec![vec![SizeOrd::Down]],
            nrows: 1,
            ncols: 1,
        };
        assert!(m.is_idempotent());
        assert!(m.has_strict_diagonal());
    }

    #[test]
    fn g_matrix_accepts() {
        // g(acc, n) → g(suc acc, n') where n' < n.
        // M = [[?, ?], [?, ↓]] — second param strictly decreases.
        use SizeOrd::*;
        let m = ScMatrix {
            entries: vec![vec![Unknown, Unknown], vec![Unknown, Down]],
            nrows: 2,
            ncols: 2,
        };
        assert!(m.is_idempotent());
        assert!(m.has_strict_diagonal());
    }

    #[test]
    fn ctor_wrap_compose_rejected() {
        // p→q: [[↓]], q→p: [[?]].
        // compose(↓, ?) = ? (per conformance seed) → self-loop [[?]] → REJECT.
        use SizeOrd::*;
        let m_pq = ScMatrix {
            entries: vec![vec![Down]],
            nrows: 1,
            ncols: 1,
        };
        let m_qp = ScMatrix {
            entries: vec![vec![Unknown]],
            nrows: 1,
            ncols: 1,
        };
        let composed = m_pq.compose(&m_qp); // p→q then q→p = p self-loop
        assert_eq!(composed.entries[0][0], Unknown);
        assert!(composed.is_idempotent());
        assert!(!composed.has_strict_diagonal());
    }

    /// Promise class: durable invariant. Two owners with identical matrix
    /// values remain distinct in the closure, so D(g) cannot be assigned to
    /// the wrong recursive group member.
    #[test]
    fn idempotent_closure_preserves_the_loop_owner() {
        let matrix = ScMatrix {
            entries: vec![vec![SizeOrd::Down]],
            nrows: 1,
            ncols: 1,
        };
        let edges = vec![
            CallEdge {
                caller: 0,
                callee: 0,
                matrix: matrix.clone(),
            },
            CallEdge {
                caller: 1,
                callee: 1,
                matrix,
            },
        ];
        let loops = composition_closure_self_loops(&edges);
        assert_eq!(loops.len(), 2);
        assert!(loops
            .iter()
            .any(|(owner, m)| *owner == 0 && m.has_strict_diagonal()));
        assert!(loops
            .iter()
            .any(|(owner, m)| *owner == 1 && m.has_strict_diagonal()));
    }

    #[test]
    fn union_masking_correctly_rejected() {
        // Architect counterexample: f has two distinct self-loops.
        //   M_A = [[↓]]  — structural call: strictly decreasing.
        //   M_B = [[↓=]] — stationary call: no strict decrease → idempotent, must REJECT.
        //
        // A union-based gate merges to [[↓]] and wrongly accepts.
        // The composition-set gate keeps M_B separate and rejects.
        use SizeOrd::*;
        let m_a = ScMatrix {
            entries: vec![vec![Down]],
            nrows: 1,
            ncols: 1,
        };
        let m_b = ScMatrix {
            entries: vec![vec![DownEq]],
            nrows: 1,
            ncols: 1,
        };
        assert!(m_a.is_idempotent() && m_b.is_idempotent());
        assert!(!m_b.has_strict_diagonal());

        // Verify the union would incorrectly mask M_B.
        assert_eq!(
            if Down > DownEq { Down } else { DownEq },
            Down // union = [[↓]], looks OK but hides M_B
        );

        let edges = vec![
            CallEdge {
                caller: 0,
                callee: 0,
                matrix: m_a,
            },
            CallEdge {
                caller: 0,
                callee: 0,
                matrix: m_b,
            },
        ];
        let loops = composition_closure_self_loops(&edges);
        assert!(
            loops.iter().any(|(_, m)| !m.has_strict_diagonal()),
            "M_B = [[↓=]] must survive as a distinct idempotent loop"
        );
    }
}
