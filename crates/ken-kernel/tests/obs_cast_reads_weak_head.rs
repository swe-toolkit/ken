//! A cast reduces the terms whose heads it reads (`16 §3.2`, §8.1(2)).
//!
//! Promise class: durable invariant. A redex and its weak-head form must cast
//! to the same reduct, whatever the redex is, and a term that reduces to no
//! constructor must leave the cast stuck.
//!
//! MEASURED: one row per kind of value redex, and one per index position the
//! inductive rule reads; each reduct is compared with an expected term built
//! from constructors and checked at the target type. CLAIMED: `cast_reduce`
//! reads every head in weak-head form. THE GAP: the equality proofs are
//! postulates, which a cast never inspects, and each row changes one position.

use ken_kernel::env::Context;
use ken_kernel::term::{Level, Term};
use ken_kernel::{
    check, declare_def, declare_inductive, declare_postulate, infer, normalize, whnf, CtorSpec,
    GlobalEnv, GlobalId, InductiveSpec,
};

struct Fixture {
    env: GlobalEnv,
    nat_id: GlobalId,
    nat: Term,
    zero: Term,
    suc: Term,
    /// `λ k. Suc k` and `λ k. k`, as transparent constants.
    succ: Term,
    identity: Term,
    m: Term,
}

fn ctor_spec(args: Vec<Term>, target_indices: Vec<Term>) -> CtorSpec {
    CtorSpec {
        args,
        target_indices,
    }
}

fn app(function: &Term, argument: &Term) -> Term {
    Term::app(function.clone(), argument.clone())
}

fn ascribe(term: Term, ty: Term) -> Term {
    Term::Ascript(Box::new(term), Box::new(ty))
}

impl Fixture {
    fn new() -> Self {
        let mut env = GlobalEnv::new();
        let nat_id = declare_inductive(&mut env, |id| InductiveSpec {
            level_params: vec![],
            params: vec![],
            indices: vec![],
            level: Level::zero(),
            constructors: vec![
                ctor_spec(vec![], vec![]),
                ctor_spec(vec![Term::indformer(id, vec![])], vec![]),
            ],
        })
        .unwrap();
        let ctor =
            |i: usize| Term::constructor(env.inductive(nat_id).unwrap().constructors[i].id, vec![]);
        let (zero, suc) = (ctor(0), ctor(1));
        let nat = Term::indformer(nat_id, vec![]);
        let arrow = Term::pi(nat.clone(), nat.clone());
        let mut define = |body: Term| {
            Term::const_(
                declare_def(&mut env, vec![], arrow.clone(), body).unwrap(),
                vec![],
            )
        };
        let succ = define(Term::lam(nat.clone(), app(&suc, &Term::var(0))));
        let identity = define(Term::lam(nat.clone(), Term::var(0)));
        let mut fixture = Fixture {
            env,
            nat_id,
            nat: nat.clone(),
            zero,
            suc,
            succ,
            identity,
            m: nat.clone(),
        };
        fixture.m = fixture.opaque("m", nat);
        fixture
    }

    fn opaque(&mut self, label: &str, ty: Term) -> Term {
        Term::const_(
            declare_postulate(&mut self.env, label.into(), vec![], ty).unwrap(),
            vec![],
        )
    }

    fn define(&mut self, ty: Term, body: Term) -> Term {
        Term::const_(
            declare_def(&mut self.env, vec![], ty, body).unwrap(),
            vec![],
        )
    }

    /// A family over `Nat` with one constructor `(n : Nat) → F (index n)`.
    /// `index` is written under the constructor's binder.
    fn indexed(&mut self, index: Term) -> (Term, Term) {
        let nat = self.nat.clone();
        self.data(vec![], vec![nat.clone()], ctor_spec(vec![nat], vec![index]))
    }

    fn data(&mut self, params: Vec<Term>, indices: Vec<Term>, ctor: CtorSpec) -> (Term, Term) {
        let id = declare_inductive(&mut self.env, |_| InductiveSpec {
            level_params: vec![],
            params,
            indices,
            level: Level::zero(),
            constructors: vec![ctor],
        })
        .unwrap();
        let ctor = self.env.inductive(id).unwrap().constructors[0].id;
        (Term::indformer(id, vec![]), Term::constructor(ctor, vec![]))
    }

    fn equality(&mut self, source: &Term, target: &Term) -> Term {
        let equality = Term::Eq(
            Box::new(Term::Type(Level::zero())),
            Box::new(source.clone()),
            Box::new(target.clone()),
        );
        self.opaque("endpoints", equality)
    }

    fn match_on(&self, scrutinee: Term, ty: &Term, answer: &Term) -> Term {
        Term::Elim {
            fam: self.nat_id,
            level_args: vec![],
            params: vec![],
            motive: Box::new(ascribe(
                Term::lam(self.nat.clone(), ty.clone()),
                Term::pi(self.nat.clone(), Term::Type(Level::zero())),
            )),
            methods: vec![
                answer.clone(),
                Term::lam(self.nat.clone(), Term::lam(ty.clone(), answer.clone())),
            ],
            indices: vec![],
            scrut: Box::new(scrutinee),
        }
    }

    /// `redex : ty` for each way of writing `value : ty` that is not
    /// constructor-headed.
    fn redexes(&mut self, ty: &Term, value: &Term) -> Vec<(&'static str, Term)> {
        let (nat, zero) = (self.nat.clone(), self.zero.clone());
        let function = Term::pi(nat.clone(), ty.clone());
        let pair = Term::sigma(ty.clone(), nat.clone());
        let constant = self.define(ty.clone(), value.clone());
        let call = self.define(function.clone(), Term::lam(nat.clone(), value.clone()));
        vec![
            ("constant", constant),
            ("call", app(&call, &zero)),
            (
                "beta redex",
                Term::app(
                    ascribe(Term::lam(nat.clone(), value.clone()), function),
                    zero.clone(),
                ),
            ),
            ("match", self.match_on(zero.clone(), ty, value)),
            ("ascription", ascribe(value.clone(), ty.clone())),
            (
                "let",
                Term::Let {
                    ty: Box::new(nat),
                    val: Box::new(zero.clone()),
                    body: Box::new(ascribe(value.clone(), ty.clone())),
                },
            ),
            (
                "projection",
                Term::proj1(ascribe(Term::pair(value.clone(), zero), pair)),
            ),
        ]
    }

    fn cast(&self, source: &Term, target: &Term, proof: &Term, value: &Term) -> Term {
        let cast = Term::Cast(
            Box::new(source.clone()),
            Box::new(target.clone()),
            Box::new(proof.clone()),
            Box::new(value.clone()),
        );
        assert_eq!(
            infer(&self.env, &Context::new(), &cast),
            Ok(target.clone()),
            "the row's cast must be well typed"
        );
        cast
    }

    fn assert_reduces(&self, row: &str, cast: &Term, target: &Term, expected: &Term) {
        let ctx = Context::new();
        let reduct = whnf(&self.env, &ctx, cast);
        assert_eq!(&reduct, expected, "{row}: reduct");
        assert_eq!(
            check(&self.env, &ctx, &reduct, target),
            Ok(()),
            "{row}: reduct is well typed"
        );
        assert_eq!(
            normalize(&self.env, &ctx, cast),
            normalize(&self.env, &ctx, expected),
            "{row}: normal form"
        );
    }

    fn assert_stuck(&self, row: &str, cast: &Term) {
        assert_eq!(
            &whnf(&self.env, &Context::new(), cast),
            cast,
            "{row}: a stuck cast keeps its value as written"
        );
    }
}

/// `Fin`'s first constructor: casting it from index `Suc Zero` to `Suc m`.
struct IndexChange {
    fixture: Fixture,
    source: Term,
    target: Term,
    proof: Term,
    value: Term,
    rebuilt: Term,
}

fn index_change() -> IndexChange {
    let mut fixture = Fixture::new();
    let (family, mk) = fixture.indexed(app(&fixture.suc, &Term::var(0)));
    let source = app(&family, &app(&fixture.suc, &fixture.zero));
    let target = app(&family, &app(&fixture.suc, &fixture.m));
    let proof = fixture.equality(&source, &target);
    IndexChange {
        value: app(&mk, &fixture.zero),
        rebuilt: app(&mk, &fixture.m),
        fixture,
        source,
        target,
        proof,
    }
}

#[test]
fn an_index_changing_cast_reduces_its_value() {
    let IndexChange {
        mut fixture,
        source,
        target,
        proof,
        value,
        rebuilt,
    } = index_change();
    let literal = fixture.cast(&source, &target, &proof, &value);
    fixture.assert_reduces("literal", &literal, &target, &rebuilt);

    let mut redexes = fixture.redexes(&source, &value);
    let back = fixture.equality(&target, &source);
    redexes.push((
        "inner cast",
        fixture.cast(&target, &source, &back, &rebuilt),
    ));
    for (row, redex) in redexes {
        let cast = fixture.cast(&source, &target, &proof, &redex);
        fixture.assert_reduces(row, &cast, &target, &rebuilt);
    }
}

#[test]
fn a_parameter_changing_cast_reduces_its_value() {
    let mut fixture = Fixture::new();
    let arrow = Term::pi(fixture.nat.clone(), fixture.nat.clone());
    let (family, mk) = fixture.data(vec![arrow.clone()], vec![], ctor_spec(vec![], vec![]));
    let (f, g) = (
        fixture.opaque("f", arrow.clone()),
        fixture.opaque("g", arrow),
    );
    let (source, target) = (app(&family, &f), app(&family, &g));
    let proof = fixture.equality(&source, &target);
    for (row, redex) in fixture.redexes(&source, &app(&mk, &f)) {
        let cast = fixture.cast(&source, &target, &proof, &redex);
        fixture.assert_reduces(row, &cast, &target, &app(&mk, &g));
    }
}

#[test]
fn a_quotient_cast_reduces_its_value() {
    let mut fixture = Fixture::new();
    let nat = fixture.nat.clone();
    let relation = Term::pi(
        nat.clone(),
        Term::pi(nat.clone(), Term::Omega(Level::zero())),
    );
    let mut quotient = |label: &str| {
        let relation = fixture.opaque(label, relation.clone());
        let proof = fixture.opaque(
            "equivalence",
            ken_kernel::check::quotient_equivalence_type(&nat, &relation),
        );
        Term::Quot(Box::new(nat.clone()), Box::new(relation), Box::new(proof))
    };
    let (source, target) = (quotient("R"), quotient("S"));
    let proof = fixture.equality(&source, &target);
    let class = Term::QuotClass(Box::new(fixture.m.clone()));
    let rebuilt = Term::QuotClass(Box::new(Term::Cast(
        Box::new(nat.clone()),
        Box::new(nat),
        Box::new(Term::proj1(proof.clone())),
        Box::new(fixture.m.clone()),
    )));
    let literal = fixture.cast(&source, &target, &proof, &class);
    fixture.assert_reduces("literal", &literal, &target, &rebuilt);
    for (row, redex) in fixture.redexes(&source, &class) {
        let cast = fixture.cast(&source, &target, &proof, &redex);
        fixture.assert_reduces(row, &cast, &target, &rebuilt);
    }

    let neutral = fixture.opaque("q", source.clone());
    let cast = fixture.cast(&source, &target, &proof, &neutral);
    fixture.assert_stuck("neutral quotient value", &cast);
}

#[test]
fn an_index_changing_cast_reduces_the_endpoint_indices() {
    let IndexChange {
        mut fixture,
        source,
        target,
        value,
        rebuilt,
        ..
    } = index_change();
    let Term::App(family, _) = &source else {
        panic!("the source is an applied family")
    };
    let source_call = app(family, &app(&fixture.succ, &fixture.zero));
    let target_call = app(family, &app(&fixture.succ, &fixture.m));
    for (row, from, to) in [
        ("source index is a call", &source_call, &target),
        ("target index is a call", &source, &target_call),
        ("both indices are calls", &source_call, &target_call),
    ] {
        let proof = fixture.equality(from, to);
        let cast = fixture.cast(from, to, &proof, &value);
        fixture.assert_reduces(row, &cast, to, &rebuilt);
    }
}

#[test]
fn an_index_changing_cast_reduces_the_declared_index() {
    let mut fixture = Fixture::new();
    let (suc, succ, identity) = (
        fixture.suc.clone(),
        fixture.succ.clone(),
        fixture.identity.clone(),
    );
    for (row, declared) in [
        ("declared index is a call", app(&succ, &Term::var(0))),
        (
            "argument of the declared index is a call",
            app(&suc, &app(&identity, &Term::var(0))),
        ),
    ] {
        let (family, mk) = fixture.indexed(declared);
        let source = app(&family, &app(&suc, &fixture.zero));
        let target = app(&family, &app(&suc, &fixture.m));
        let proof = fixture.equality(&source, &target);
        let cast = fixture.cast(&source, &target, &proof, &app(&mk, &fixture.zero));
        fixture.assert_reduces(row, &cast, &target, &app(&mk, &fixture.m));
    }
}

#[test]
fn a_cast_with_no_constructor_to_read_stays_stuck() {
    let IndexChange {
        mut fixture,
        source,
        target,
        proof,
        value,
        ..
    } = index_change();
    let neutral = fixture.opaque("x", source.clone());
    let cast = fixture.cast(&source, &target, &proof, &neutral);
    fixture.assert_stuck("neutral value", &cast);

    let scrutinee = fixture.opaque("k", fixture.nat.clone());
    let blocked = fixture.match_on(scrutinee, &source, &value);
    let cast = fixture.cast(&source, &target, &proof, &blocked);
    fixture.assert_stuck("match on a neutral", &cast);

    // The value is a call that does reduce, so only the endpoints refuse.
    let call = fixture.define(source.clone(), value);
    let Term::App(family, _) = &source else {
        panic!("the source is an applied family")
    };
    let at_zero = app(family, &fixture.zero);
    let nat = fixture.nat.clone();
    for (row, to) in [
        ("target index has another head", at_zero),
        ("target is another family", nat),
    ] {
        let proof = fixture.equality(&source, &to);
        let cast = fixture.cast(&source, &to, &proof, &call);
        fixture.assert_stuck(row, &cast);
    }
}

/// A cast whose value is a cast recurses through `whnf`. The kernel's own
/// `infer` allows about 85 such levels on this stack in a debug build, so 64
/// typed levels must also reduce. Reducing the value inside
/// `cast_at_inductive`, whose frame is large, overflows here.
#[test]
fn nested_casts_that_infer_accepts_also_reduce_in_two_mebibytes() {
    std::thread::Builder::new()
        .stack_size(2 * 1024 * 1024)
        .spawn(|| {
            let IndexChange {
                mut fixture,
                source,
                target,
                proof,
                ..
            } = index_change();
            let back = fixture.equality(&target, &source);
            let mut term = fixture.opaque("x", source.clone());
            for level in 0..64 {
                let (from, to, proof) = if level % 2 == 0 {
                    (&source, &target, &proof)
                } else {
                    (&target, &source, &back)
                };
                term = Term::Cast(
                    Box::new(from.clone()),
                    Box::new(to.clone()),
                    Box::new(proof.clone()),
                    Box::new(term),
                );
            }
            let ctx = Context::new();
            assert_eq!(infer(&fixture.env, &ctx, &term), Ok(source));
            assert_eq!(whnf(&fixture.env, &ctx, &term), term);
        })
        .unwrap()
        .join()
        .expect("64 nested casts fit in 2 MiB");
}
