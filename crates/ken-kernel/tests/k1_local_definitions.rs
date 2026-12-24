//! K1 local definitions: a `let` body is typed under `x : A := v`.
//! Contract: spec/10-kernel/11-syntax.md §3; 17-conversion.md §3.2;
//! 18-judgments.md §1, §2.
//!
//! Promise class for every row: durable invariant. A conservative extension of
//! the calculus keeps each accepted and each refused term as it is here.

use ken_kernel::env::Context;
use ken_kernel::obs::{top_term, tt_term};
use ken_kernel::{
    check, convert_type, declare_def, declare_inductive, declare_postulate, infer, CtorSpec,
    GlobalEnv, GlobalId, InductiveSpec, KernelError, Level, Term,
};

fn var(i: usize) -> Term {
    Term::var(i)
}

fn type0() -> Term {
    Term::Type(Level::zero())
}

fn type1() -> Term {
    Term::Type(Level::zero().suc())
}

fn let_(ty: Term, val: Term, body: Term) -> Term {
    Term::Let { ty: Box::new(ty), val: Box::new(val), body: Box::new(body) }
}

fn ascribe(term: Term, ty: Term) -> Term {
    Term::Ascript(Box::new(term), Box::new(ty))
}

fn eq(ty: &Term, left: Term, right: Term) -> Term {
    Term::Eq(Box::new(ty.clone()), Box::new(left), Box::new(right))
}

fn refl(term: Term) -> Term {
    Term::Refl(Box::new(term))
}

fn post(env: &mut GlobalEnv, name: &str, ty: Term) -> Term {
    Term::const_(declare_postulate(env, name.into(), vec![], ty).expect(name), vec![])
}

/// `Bool`, `P : Bool → Type 0` and `at_true : P true`, the latter two opaque,
/// so `P b` and `P true` convert only when `b` does to `true`.
struct Fixture {
    env: GlobalEnv,
    bool_id: GlobalId,
    bool_: Term,
    true_: Term,
    false_: Term,
    family: Term,
    at_true: Term,
}

impl Fixture {
    fn new() -> Self {
        let mut env = GlobalEnv::new();
        let nullary = || CtorSpec { args: vec![], target_indices: vec![] };
        let bool_id = declare_inductive(&mut env, |_| InductiveSpec {
            level_params: vec![],
            params: vec![],
            indices: vec![],
            level: Level::zero(),
            constructors: vec![nullary(), nullary()],
        })
        .expect("Bool");
        let constructors = &env.inductive(bool_id).unwrap().constructors;
        let true_ = Term::constructor(constructors[0].id, vec![]);
        let false_ = Term::constructor(constructors[1].id, vec![]);
        let bool_ = Term::indformer(bool_id, vec![]);
        let family = post(&mut env, "P", Term::pi(bool_.clone(), type0()));
        let at_true = post(&mut env, "at_true", Term::app(family.clone(), true_.clone()));
        Self { env, bool_id, bool_, true_, false_, family, at_true }
    }

    fn p(&self, index: Term) -> Term {
        Term::app(self.family.clone(), index)
    }

    fn let_bool(&self, val: &Term, body: Term) -> Term {
        let_(self.bool_.clone(), val.clone(), body)
    }

    fn infer(&self, term: &Term) -> Result<Term, KernelError> {
        infer(&self.env, &Context::new(), term)
    }

    fn check(&self, term: &Term, ty: &Term) -> Result<(), KernelError> {
        check(&self.env, &Context::new(), term, ty)
    }

    /// `term` infers a type convertible to `ty` in the empty context, which
    /// also proves that the type mentions no binder it was moved out of.
    fn assert_infers(&self, term: &Term, ty: &Term) {
        let inferred = self.infer(term).expect("the term infers");
        infer(&self.env, &Context::new(), &inferred).expect("its type is closed");
        assert!(
            convert_type(&self.env, &Context::new(), &inferred, ty),
            "inferred {inferred:?}, expected {ty:?}"
        );
    }
}

fn assert_mismatch(result: Result<impl std::fmt::Debug, KernelError>) {
    assert!(matches!(result, Err(KernelError::TypeMismatch { .. })), "{result:?}");
}

/// MEASURED: `at_true : P x` is accepted exactly for the variables whose value
/// is `true`, over two definitions with different values, through a definition
/// that mentions an earlier one, and below a λ.
/// CLAIMED: a defined variable unfolds to its own value, weakened to the use.
/// THE GAP: conversion is the only observer; the reducer is the one it calls.
#[test]
fn a_defined_variable_unfolds_to_its_own_value() {
    let f = Fixture::new();
    let at = |index: usize| ascribe(f.at_true.clone(), f.p(var(index)));
    let two = |body: Term| f.let_bool(&f.true_, f.let_bool(&f.false_, body));

    f.assert_infers(&two(at(1)), &f.p(f.true_.clone()));
    assert_mismatch(f.infer(&two(at(0))));
    f.assert_infers(
        &f.let_bool(&f.true_, f.let_bool(&var(0), at(0))),
        &f.p(f.true_.clone()),
    );

    let under_lambda = |index: usize| {
        two(ascribe(
            Term::lam(f.bool_.clone(), f.at_true.clone()),
            Term::pi(f.bool_.clone(), f.p(var(index))),
        ))
    };
    f.assert_infers(
        &under_lambda(2),
        &Term::pi(f.bool_.clone(), f.p(f.true_.clone())),
    );
    assert_mismatch(f.infer(&under_lambda(1)));
    // The λ's own variable is an assumption, so it stays neutral.
    assert_mismatch(f.infer(&under_lambda(0)));
}

/// MEASURED: after `Context::define`, `at_true : P x` is accepted for the
/// value `true` and refused for `false`. A value of another type and a type
/// that is not one are refused, after which the context has its old length,
/// newest type and newest definition.
/// CLAIMED: outside the kernel a definition enters a context only checked, and
/// a refused one leaves no trace.
/// THE GAP: that no other public method adds one is item visibility:
/// `push_definition` is `pub(crate)`.
#[test]
fn a_context_takes_a_definition_only_with_its_value_checked() {
    let f = Fixture::new();
    let holds_at_newest =
        |ctx: &Context| check(&f.env, ctx, &f.at_true, &f.p(var(0)));

    let mut ctx = Context::new();
    ctx.define(&f.env, f.bool_.clone(), f.false_.clone()).expect("false : Bool");
    assert_mismatch(holds_at_newest(&ctx));
    ctx.define(&f.env, f.bool_.clone(), f.true_.clone()).expect("true : Bool");
    assert_eq!(holds_at_newest(&ctx), Ok(()));

    assert_mismatch(ctx.define(&f.env, f.bool_.clone(), f.at_true.clone()));
    assert!(ctx.define(&f.env, f.true_.clone(), f.true_.clone()).is_err());
    assert_eq!(ctx.len(), 2);
    assert_eq!(ctx.lookup(0), Some(&f.bool_));
    assert_eq!(holds_at_newest(&ctx), Ok(()));
}

/// MEASURED: `λ x h. let y := true in h` checks at `(x : Bool) → P x → P x`
/// and not at `(x : Bool) → P x → P true`.
/// CLAIMED: `Let-Check` weakens its expected type past the new binder.
/// THE GAP: none for this rule; `y := true` would make an unweakened type
/// agree on the second, refused goal.
#[test]
fn a_checked_body_sees_the_expected_type_weakened() {
    let f = Fixture::new();
    let term = Term::lam(
        f.bool_.clone(),
        Term::lam(f.p(var(0)), f.let_bool(&f.true_, var(1))),
    );
    let goal = |result: Term| Term::pi(f.bool_.clone(), Term::pi(f.p(var(0)), result));
    assert_eq!(f.check(&term, &goal(f.p(var(1)))), Ok(()));
    assert_mismatch(f.check(&term, &goal(f.p(f.true_.clone()))));
}

/// Spec 18 §2, the two lets on which K1 and substitution-first disagree.
#[test]
fn a_let_uses_the_binders_declared_type() {
    let mut f = Fixture::new();
    // (a) The bare λ heads no inferable application; the binder does.
    let identity = Term::lam(f.bool_.clone(), var(0));
    let arrow = Term::pi(f.bool_.clone(), f.bool_.clone());
    assert!(f.infer(&Term::app(identity.clone(), f.true_.clone())).is_err());
    f.assert_infers(
        &let_(arrow, identity, Term::app(var(0), f.true_.clone())),
        &f.bool_,
    );

    // (b) F true = Bool, F false = Top, and F b is stuck.
    let fiber = Term::lam(
        f.bool_.clone(),
        Term::Elim {
            fam: f.bool_id,
            level_args: vec![],
            params: vec![],
            motive: Box::new(ascribe(
                Term::lam(f.bool_.clone(), type0()),
                Term::pi(f.bool_.clone(), type1()),
            )),
            methods: vec![f.bool_.clone(), f.p(f.false_.clone())],
            indices: vec![],
            scrut: Box::new(var(0)),
        },
    );
    let fiber = declare_def(&mut f.env, vec![], Term::pi(f.bool_.clone(), type0()), fiber)
        .expect("F");
    let declared = Term::sigma(f.bool_.clone(), Term::app(Term::const_(fiber, vec![]), var(0)));
    let constant = Term::sigma(f.bool_.clone(), f.bool_.clone());
    let pair = Term::pair(f.true_.clone(), f.true_.clone());
    assert_eq!(f.check(&pair, &declared), Ok(()));
    assert_eq!(f.check(&pair, &constant), Ok(()));
    let local = let_(declared.clone(), pair, var(0));
    assert_eq!(f.check(&local, &declared), Ok(()));
    assert_mismatch(f.check(&local, &constant));
}

/// J over `Eq (Bool → Bool) f f`, whose WHNF is a Π: the endpoints are
/// readable only from a recorded formation.
struct JFixture {
    f: Fixture,
    end: Term,
    evidence_ty: Term,
    motive: Term,
    base: Term,
    recorded: Term,
}

impl JFixture {
    fn new() -> Self {
        let mut f = Fixture::new();
        let carrier = Term::pi(f.bool_.clone(), f.bool_.clone());
        let end = post(&mut f.env, "f", carrier.clone());
        let evidence_ty = eq(&carrier, end.clone(), end.clone());
        let motive = post(
            &mut f.env,
            "motive",
            Term::pi(
                carrier.clone(),
                Term::pi(eq(&carrier, end.clone(), var(0)), type0()),
            ),
        );
        let at_refl = Term::app(Term::app(motive.clone(), end.clone()), refl(end.clone()));
        let base = post(&mut f.env, "base", at_refl);
        let recorded = ascribe(refl(end.clone()), evidence_ty.clone());
        Self { f, end, evidence_ty, motive, base, recorded }
    }

    fn j(&self, evidence: Term) -> Term {
        Term::J(Box::new(self.motive.clone()), Box::new(self.base.clone()), Box::new(evidence))
    }

    /// The J infers what the same J on the recorded evidence does.
    fn assert_agrees_with_recorded(&self, term: &Term) {
        let expected = self.f.infer(&self.j(self.recorded.clone())).expect("the recorded J");
        self.f.assert_infers(term, &expected);
    }
}

/// MEASURED: J eliminates `p` where `p : Eq A a b := (refl : Eq A a b)`.
/// CLAIMED: `j_endpoints` reads a defined variable's recorded formation.
/// THE GAP: the assumption control shows that the variable's type alone, at
/// the kernel's unrecorded demand, does not give the endpoints.
#[test]
fn j_reads_the_formation_of_a_let_bound_proof() {
    let j = JFixture::new();
    j.assert_agrees_with_recorded(&let_(
        j.evidence_ty.clone(), j.recorded.clone(), j.j(var(0)),
    ));
    let mut assumed = Context::new();
    assumed.push(j.evidence_ty.clone());
    let refused = infer(&j.f.env, &assumed, &j.j(var(0)));
    assert!(matches!(refused, Err(KernelError::BadEliminator(_))), "{refused:?}");
}

/// MEASURED: the recorded type is itself `E` where `E := Eq A a b`, on an
/// ascription and on a let-bound proof.
/// CLAIMED: `eq_formation_head` peels a defined variable to its formation.
/// THE GAP: an equality hidden in another position is not read this way.
#[test]
fn j_reads_a_formation_recorded_through_a_let_bound_type() {
    let j = JFixture::new();
    let omega = Term::Omega(Level::zero());
    let recorded = |ty: Term| ascribe(refl(j.end.clone()), ty);
    j.assert_agrees_with_recorded(&let_(
        omega.clone(), j.evidence_ty.clone(), j.j(recorded(var(0))),
    ));
    j.assert_agrees_with_recorded(&let_(
        omega,
        j.evidence_ty.clone(),
        let_(var(0), recorded(var(0)), j.j(var(0))),
    ));
}

/// The quotient motive's codomain sits below its own binder. Read in the
/// context outside that binder, its variable `b` names the definition one
/// entry older, `a`.
///
/// MEASURED: with `a := Ω`, `b := Type 0`, an eliminator into `b` without a
/// respect proof is refused, and one into `a` is accepted.
/// CLAIMED: the codomain is classified under the motive's binder.
/// THE GAP: classifying `b` as `a` would exempt a relevant eliminator from
/// respect, and the identity method would then separate equal classes.
#[test]
fn a_quotient_motive_codomain_is_read_under_its_binder() {
    let f = Fixture::new();
    let (top, tt) = (top_term(&f.env), tt_term(&f.env));
    let lam_bool = |body: Term| Term::lam(f.bool_.clone(), body);
    let relation = ascribe(
        lam_bool(lam_bool(top.clone())),
        Term::pi(f.bool_.clone(), Term::pi(f.bool_.clone(), Term::Omega(Level::zero()))),
    );
    let lam_top = |body: Term| Term::lam(top.clone(), body);
    let total = Term::pair(
        lam_bool(tt.clone()),
        Term::pair(
            lam_bool(lam_bool(lam_top(tt.clone()))),
            lam_bool(lam_bool(lam_bool(lam_top(lam_top(tt.clone()))))),
        ),
    );
    let quotient =
        Term::Quot(Box::new(f.bool_.clone()), Box::new(relation), Box::new(total));
    // `codomain` is scoped in [a, b, z].
    let eliminate = |result: Term, codomain: Term, method: Term| {
        let elim = Term::QuotElim {
            motive: Box::new(ascribe(
                Term::lam(quotient.clone(), result),
                Term::pi(quotient.clone(), codomain),
            )),
            method: Box::new(method),
            respect: Box::new(tt.clone()),
            scrut: Box::new(ascribe(
                Term::QuotClass(Box::new(f.true_.clone())),
                quotient.clone(),
            )),
        };
        let_(type1(), Term::Omega(Level::zero()), let_(type1(), type0(), elim))
    };

    let into_type = f.infer(&eliminate(f.bool_.clone(), var(1), lam_bool(var(0))));
    assert!(into_type.is_err(), "no respect proof was given: {into_type:?}");
    f.assert_infers(&eliminate(top.clone(), var(2), lam_bool(tt.clone())), &top);
}
