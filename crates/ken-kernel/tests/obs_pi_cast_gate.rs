//! Durable invariants: observational casts and J fire only with the side
//! conditions their reducts need (10-kernel/16 §3.2, 15 §4).
use ken_kernel::env::Context;
use ken_kernel::term::{GlobalId, Level, LevelVar, Term};
use ken_kernel::{
    check, declare_inductive, declare_postulate, infer, whnf, CtorSpec, GlobalEnv, InductiveSpec,
    KernelError,
};

fn opaque(env: &mut GlobalEnv, label: &str, ty: Term) -> Term {
    Term::const_(
        declare_postulate(env, label.into(), vec![], ty).unwrap(),
        vec![],
    )
}

fn quotient_with_checked_equivalence(env: &mut GlobalEnv, carrier: Term, relation: Term) -> Term {
    let equiv = opaque(
        env,
        "relation_equivalence",
        ken_kernel::check::quotient_equivalence_type(&carrier, &relation),
    );
    Term::Quot(Box::new(carrier), Box::new(relation), Box::new(equiv))
}

fn family(
    env: &mut GlobalEnv,
    levels: Vec<LevelVar>,
    params: Vec<Term>,
    indices: Vec<Term>,
    ctors: Vec<CtorSpec>,
) -> GlobalId {
    declare_inductive(env, |_| InductiveSpec {
        level_params: levels,
        params,
        indices,
        level: Level::zero(),
        constructors: ctors,
    })
    .unwrap()
}

fn ctor(env: &GlobalEnv, family: GlobalId, index: usize, levels: Vec<Level>) -> Term {
    Term::Constructor {
        id: env.inductive(family).unwrap().constructors[index].id,
        level_args: levels,
    }
}

fn cast(env: &mut GlobalEnv, source: Term, target: Term, value: Term) -> (Context, Term) {
    let ctx = Context::new();
    let Term::Type(level) = infer(env, &ctx, &source).unwrap() else {
        panic!("source must be Type-sorted");
    };
    assert_eq!(infer(env, &ctx, &target), Ok(Term::Type(level.clone())));
    let equality = Term::Eq(
        Box::new(Term::Type(level)),
        Box::new(source.clone()),
        Box::new(target.clone()),
    );
    let e = opaque(env, "endpoint_equality", equality);
    let term = Term::Cast(
        Box::new(source),
        Box::new(target.clone()),
        Box::new(e),
        Box::new(value),
    );
    assert_eq!(infer(env, &ctx, &term), Ok(target));
    (ctx, term)
}

fn assert_stuck(env: &GlobalEnv, ctx: &Context, redex: &Term) {
    let trusted = env.trusted_base();
    assert_eq!(whnf(env, ctx, redex), *redex);
    assert_eq!(env.trusted_base(), trusted);
}

fn assert_reduct_checks(env: &GlobalEnv, ctx: &Context, redex: &Term) -> Term {
    let expected = infer(env, ctx, redex).unwrap();
    let trusted = env.trusted_base();
    let reduct = whnf(env, ctx, redex);
    assert_ne!(reduct, *redex, "a valid rule must still reduce");
    assert_eq!(check(env, ctx, &reduct, &expected), Ok(()));
    assert_eq!(env.trusted_base(), trusted);
    reduct
}

#[test]
fn pi_codomain_level_mismatch_stays_neutral() {
    let mut env = GlobalEnv::new();
    let nat = Term::indformer(
        family(
            &mut env,
            vec![],
            vec![],
            vec![],
            vec![CtorSpec {
                args: vec![],
                target_indices: vec![],
            }],
        ),
        vec![],
    );
    let ty0 = Term::Type(Level::zero());
    let source = Term::pi(ty0.clone(), nat);
    let target = Term::pi(ty0.clone(), ty0.clone());
    let value = opaque(&mut env, "f_level", source.clone());
    let (ctx, redex) = cast(&mut env, source, target, value);
    assert_stuck(&env, &ctx, &redex);
}

#[test]
fn pi_dependent_codomain_level_mismatch_stays_neutral() {
    let mut env = GlobalEnv::new();
    let ty0 = Term::Type(Level::zero());
    let source = Term::pi(ty0.clone(), Term::var(0));
    let target = Term::pi(ty0.clone(), ty0);
    let value = opaque(&mut env, "f_dependent", source.clone());
    let (ctx, redex) = cast(&mut env, source, target, value);
    assert_stuck(&env, &ctx, &redex);
}

#[test]
fn pi_decomposition_still_reduces_and_checks() {
    let mut env = GlobalEnv::new();
    let nat = Term::indformer(
        family(
            &mut env,
            vec![],
            vec![],
            vec![],
            vec![CtorSpec {
                args: vec![],
                target_indices: vec![],
            }],
        ),
        vec![],
    );
    let a = opaque(&mut env, "A", Term::Type(Level::zero()));
    let b = opaque(&mut env, "B", Term::Type(Level::zero()));
    let source = Term::pi(nat.clone(), a);
    let target = Term::pi(nat, b);
    let value = opaque(&mut env, "f_components", source.clone());
    let (ctx, redex) = cast(&mut env, source, target, value);
    assert!(matches!(
        assert_reduct_checks(&env, &ctx, &redex),
        Term::Lam(..)
    ));
}

#[test]
fn pi_omega_to_type_codomain_still_reduces_and_checks() {
    let mut env = GlobalEnv::new();
    let ty0 = Term::Type(Level::zero());
    let source = Term::pi(ty0.clone(), Term::Omega(Level::zero()));
    let target = Term::pi(ty0.clone(), ty0);
    let value = opaque(&mut env, "f_omega", source.clone());
    let (ctx, redex) = cast(&mut env, source, target, value);
    assert!(matches!(
        assert_reduct_checks(&env, &ctx, &redex),
        Term::Lam(..)
    ));
}

/// AC-0's dependent-earlier-index instance exposes a typed Sigma telescope,
/// but its changed first index is Type/opaque, not same-constructor-headed.
/// Thus the old index-inversion guard itself prevents the cast from firing.
#[test]
fn dependent_earlier_index_decomposes_but_nonconstructor_change_stays_neutral() {
    let mut env = GlobalEnv::new();
    let l0 = Level::zero();
    let l1 = l0.clone().suc();
    let l2 = l1.clone().suc();
    let d = declare_inductive(&mut env, |_| InductiveSpec {
        level_params: vec![],
        params: vec![],
        indices: vec![Term::Type(l1.clone()), Term::var(0)],
        level: l2.clone(),
        constructors: vec![CtorSpec {
            args: vec![Term::Type(l1.clone()), Term::var(0)],
            target_indices: vec![Term::var(1), Term::var(0)],
        }],
    })
    .unwrap();
    let x0 = opaque(&mut env, "x0", Term::Type(l0.clone()));
    let a1 = opaque(&mut env, "A1", Term::Type(l1));
    let x1 = opaque(&mut env, "x1", a1.clone());
    let former = Term::indformer(d, vec![]);
    let source = Term::app(
        Term::app(former.clone(), Term::Type(l0.clone())),
        x0.clone(),
    );
    let target = Term::app(Term::app(former, a1), x1);
    let eq = Term::Eq(
        Box::new(Term::Type(l2)),
        Box::new(source.clone()),
        Box::new(target.clone()),
    );
    let reduct = whnf(&env, &Context::new(), &eq);
    assert!(matches!(reduct, Term::Sigma(..)));
    assert!(infer(&env, &Context::new(), &reduct).is_ok());
    let value = Term::app(Term::app(ctor(&env, d, 0, vec![]), Term::Type(l0)), x0);
    let (ctx, redex) = cast(&mut env, source, target, value);
    assert_stuck(&env, &ctx, &redex);
}

/// The constructor has only one Nat argument, forced by every changed
/// index, so its index cast never projects an equality proof for a dependent
/// constructor argument. The fourth index either depends on the first index
/// or has the fixed type Nat; both cast paths must reach the shape gate.
fn deep_index_shape_fixture(last_index_dependent: bool) -> (GlobalEnv, Term, Term, Term, Term) {
    let mut env = GlobalEnv::new();
    let nat_id = declare_inductive(&mut env, |id| InductiveSpec {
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
                args: vec![Term::indformer(id, vec![])],
                target_indices: vec![],
            },
        ],
    })
    .unwrap();
    let nat = Term::indformer(nat_id, vec![]);
    let suc = ctor(&env, nat_id, 1, vec![]);
    let n0 = opaque(&mut env, "deep_n0", nat.clone());
    let n1 = opaque(&mut env, "deep_n1", nat.clone());
    let box_id = family(
        &mut env,
        vec![],
        vec![],
        vec![nat.clone()],
        vec![CtorSpec {
            args: vec![nat.clone()],
            target_indices: vec![Term::app(suc.clone(), Term::var(0))],
        }],
    );
    let box_ty = Term::indformer(box_id, vec![]);
    let mk_box = ctor(&env, box_id, 0, vec![]);
    let mut indices = vec![
        nat.clone(),
        Term::app(box_ty.clone(), Term::var(0)),
        Term::app(box_ty.clone(), Term::var(1)),
    ];
    indices.push(if last_index_dependent {
        Term::app(box_ty, Term::var(2))
    } else {
        nat.clone()
    });
    let mut target_indices = vec![
        Term::app(suc.clone(), Term::var(0)),
        Term::app(mk_box.clone(), Term::var(0)),
        Term::app(mk_box.clone(), Term::var(0)),
    ];
    target_indices.push(if last_index_dependent {
        Term::app(mk_box.clone(), Term::var(0))
    } else {
        Term::app(suc.clone(), Term::var(0))
    });
    let indexed = family(
        &mut env,
        vec![],
        vec![],
        indices,
        vec![CtorSpec {
            args: vec![nat],
            target_indices,
        }],
    );
    let former = Term::indformer(indexed, vec![]);
    let endpoints = |n: &Term| {
        let mut result = former.clone();
        result = Term::app(result, Term::app(suc.clone(), n.clone()));
        for _ in 0..2 {
            result = Term::app(result, Term::app(mk_box.clone(), n.clone()));
        }
        Term::app(
            result,
            if last_index_dependent {
                Term::app(mk_box.clone(), n.clone())
            } else {
                Term::app(suc.clone(), n.clone())
            },
        )
    };
    let source = endpoints(&n0);
    let target = endpoints(&n1);
    let value = Term::app(ctor(&env, indexed, 0, vec![]), n0);
    let rebuilt = Term::app(ctor(&env, indexed, 0, vec![]), n1);
    (env, source, target, value, rebuilt)
}

/// Four consecutively dependent indices: the later equalities need a cast whose
/// value is itself a cast, so this decomposes only if a cast reduces its value.
#[test]
fn index_cast_with_four_dependent_indices_reduces() {
    let (mut env, source, target, value, rebuilt) = deep_index_shape_fixture(true);
    let ctx = Context::new();
    let eq = Term::Eq(
        Box::new(Term::Type(Level::zero())),
        Box::new(source.clone()),
        Box::new(target.clone()),
    );
    let reduct = whnf(&env, &ctx, &eq);
    assert!(matches!(reduct, Term::Sigma(..)));
    assert!(infer(&env, &ctx, &reduct).is_ok());
    let (ctx, redex) = cast(&mut env, source, target, value);
    assert_eq!(assert_reduct_checks(&env, &ctx, &redex), rebuilt);
}

/// Transition sentinel for `inductive_eq_has_telescope`. The first index is a
/// bare `λ`, so the third index's type `Box (f n)` holds an applied `λ`, which
/// `infer` cannot type, and the equality builder leaves Eq Type neutral. Every
/// changed index is constructor-headed and the rebuilt indices match the target,
/// so removing only the shape condition makes this cast reduce. If the builder
/// later types that index, replace the witness; do not delete the condition.
#[test]
fn index_cast_waits_for_neutral_type_equality_at_a_lambda_index() {
    let mut env = GlobalEnv::new();
    let nat_id = declare_inductive(&mut env, |id| InductiveSpec {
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
                args: vec![Term::indformer(id, vec![])],
                target_indices: vec![],
            },
        ],
    })
    .unwrap();
    let nat = Term::indformer(nat_id, vec![]);
    let suc = ctor(&env, nat_id, 1, vec![]);
    let n0 = opaque(&mut env, "lambda_n0", nat.clone());
    let n1 = opaque(&mut env, "lambda_n1", nat.clone());
    let box_id = family(
        &mut env,
        vec![],
        vec![],
        vec![nat.clone()],
        vec![CtorSpec {
            args: vec![nat.clone()],
            target_indices: vec![Term::app(suc.clone(), Term::var(0))],
        }],
    );
    let mk_box = ctor(&env, box_id, 0, vec![]);
    let identity = Term::lam(nat.clone(), Term::var(0));
    // D : (f : Nat -> Nat) (n : Nat) (b : Box (f n)) -> Type
    let indexed = family(
        &mut env,
        vec![],
        vec![],
        vec![
            Term::pi(nat.clone(), nat.clone()),
            nat.clone(),
            Term::app(
                Term::indformer(box_id, vec![]),
                Term::app(Term::var(1), Term::var(0)),
            ),
        ],
        vec![CtorSpec {
            args: vec![nat],
            target_indices: vec![
                identity.clone(),
                Term::app(suc.clone(), Term::var(0)),
                Term::app(mk_box.clone(), Term::var(0)),
            ],
        }],
    );
    let at = |n: &Term| {
        [
            identity.clone(),
            Term::app(suc.clone(), n.clone()),
            Term::app(mk_box.clone(), n.clone()),
        ]
        .into_iter()
        .fold(Term::indformer(indexed, vec![]), Term::app)
    };
    let (source, target) = (at(&n0), at(&n1));
    let ctx = Context::new();
    let eq = Term::Eq(
        Box::new(Term::Type(Level::zero())),
        Box::new(source.clone()),
        Box::new(target.clone()),
    );
    assert_eq!(infer(&env, &ctx, &eq), Ok(Term::Omega(Level::zero().suc())));
    assert_eq!(whnf(&env, &ctx, &eq), eq, "no index telescope");
    let mk = ctor(&env, indexed, 0, vec![]);
    let rebuilt = Term::app(mk.clone(), n1);
    assert!(check(&env, &ctx, &rebuilt, &target).is_ok());
    let (ctx, redex) = cast(&mut env, source, target, Term::app(mk, n0));
    assert_stuck(&env, &ctx, &redex);
}

/// Same index-change and no-projection constructor, but the fourth binder is
/// independent. Its Eq Type exposes a typed Sigma and the cast still reduces.
#[test]
fn index_cast_with_decomposing_four_index_type_equality_still_reduces() {
    let (mut env, source, target, value, rebuilt) = deep_index_shape_fixture(false);
    let ctx = Context::new();
    let eq = Term::Eq(
        Box::new(Term::Type(Level::zero())),
        Box::new(source.clone()),
        Box::new(target.clone()),
    );
    let reduct = whnf(&env, &ctx, &eq);
    assert!(matches!(reduct, Term::Sigma(..)));
    assert!(infer(&env, &ctx, &reduct).is_ok());
    let (ctx, redex) = cast(&mut env, source, target, value);
    assert_eq!(assert_reduct_checks(&env, &ctx, &redex), rebuilt);
}

/// A one-index family exposes a single Eq component, not an outer Sigma.
/// An unhandled *constant* target-index template must not be silently carried.
#[test]
fn index_rewrite_refuses_unhandled_template_but_preserves_forced_argument() {
    let mut env = GlobalEnv::new();
    let bool_id = family(
        &mut env,
        vec![],
        vec![],
        vec![],
        vec![
            CtorSpec {
                args: vec![],
                target_indices: vec![],
            },
            CtorSpec {
                args: vec![],
                target_indices: vec![],
            },
        ],
    );
    let bool_ty = Term::indformer(bool_id, vec![]);
    let left = ctor(&env, bool_id, 0, vec![]);
    let right = ctor(&env, bool_id, 1, vec![]);
    let rel = opaque(
        &mut env,
        "R",
        Term::pi(
            bool_ty.clone(),
            Term::pi(bool_ty.clone(), Term::Omega(Level::zero())),
        ),
    );
    let related_endpoints = Term::app(Term::app(rel.clone(), left.clone()), right.clone());
    let quotient = quotient_with_checked_equivalence(&mut env, bool_ty, rel);
    let qleft = Term::QuotClass(Box::new(left));
    let qright = Term::QuotClass(Box::new(right));
    let box_id = family(
        &mut env,
        vec![],
        vec![],
        vec![],
        vec![CtorSpec {
            args: vec![quotient.clone()],
            target_indices: vec![],
        }],
    );
    let box_ty = Term::indformer(box_id, vec![]);
    let bx = ctor(&env, box_id, 0, vec![]);
    let indexed = family(
        &mut env,
        vec![],
        vec![],
        vec![box_ty],
        vec![
            CtorSpec {
                args: vec![],
                target_indices: vec![Term::app(bx.clone(), qleft.clone())],
            },
            CtorSpec {
                args: vec![quotient],
                target_indices: vec![Term::app(bx, Term::var(0))],
            },
        ],
    );
    let idx_left = Term::app(ctor(&env, box_id, 0, vec![]), qleft.clone());
    let idx_right = Term::app(ctor(&env, box_id, 0, vec![]), qright.clone());
    let source = Term::app(Term::indformer(indexed, vec![]), idx_left);
    let target = Term::app(Term::indformer(indexed, vec![]), idx_right);
    let eq = Term::Eq(
        Box::new(Term::Type(Level::zero())),
        Box::new(source.clone()),
        Box::new(target.clone()),
    );
    assert_eq!(
        whnf(&env, &Context::new(), &eq),
        related_endpoints,
        "the single index equality now computes through class Eq to R"
    );
    let bad = ctor(&env, indexed, 0, vec![]);
    let good = Term::app(ctor(&env, indexed, 1, vec![]), qleft);
    let (ctx, redex) = cast(&mut env, source.clone(), target.clone(), bad);
    assert_stuck(&env, &ctx, &redex);
    let (ctx, redex) = cast(&mut env, source, target, good);
    let reduct = assert_reduct_checks(&env, &ctx, &redex);
    assert_eq!(reduct, Term::app(ctor(&env, indexed, 1, vec![]), qright));
}

/// The second changed index must be checked even after the first exposes a
/// forced argument. A guard that checks only the first template misses this.
#[test]
fn index_rewrite_checks_later_template_after_earlier_forced_position() {
    let mut env = GlobalEnv::new();
    let bool_id = family(
        &mut env,
        vec![],
        vec![],
        vec![],
        vec![
            CtorSpec {
                args: vec![],
                target_indices: vec![],
            },
            CtorSpec {
                args: vec![],
                target_indices: vec![],
            },
        ],
    );
    let bool_ty = Term::indformer(bool_id, vec![]);
    let rel = opaque(
        &mut env,
        "R_later",
        Term::pi(
            bool_ty.clone(),
            Term::pi(bool_ty.clone(), Term::Omega(Level::zero())),
        ),
    );
    let quotient = quotient_with_checked_equivalence(&mut env, bool_ty, rel);
    let qleft = Term::QuotClass(Box::new(ctor(&env, bool_id, 0, vec![])));
    let qright = Term::QuotClass(Box::new(ctor(&env, bool_id, 1, vec![])));
    let box_id = family(
        &mut env,
        vec![],
        vec![],
        vec![],
        vec![CtorSpec {
            args: vec![quotient.clone()],
            target_indices: vec![],
        }],
    );
    let bx = ctor(&env, box_id, 0, vec![]);
    let box_ty = Term::indformer(box_id, vec![]);
    let indexed = family(
        &mut env,
        vec![],
        vec![],
        vec![box_ty.clone(), box_ty],
        vec![
            CtorSpec {
                args: vec![quotient.clone()],
                target_indices: vec![
                    Term::app(bx.clone(), Term::var(0)),
                    Term::app(bx.clone(), qleft.clone()),
                ],
            },
            CtorSpec {
                args: vec![quotient],
                target_indices: vec![
                    Term::app(bx.clone(), Term::var(0)),
                    Term::app(bx.clone(), Term::var(0)),
                ],
            },
        ],
    );
    let former = Term::indformer(indexed, vec![]);
    let source_index = Term::app(bx.clone(), qleft.clone());
    let target_index = Term::app(bx, qright.clone());
    let source = Term::app(
        Term::app(former.clone(), source_index.clone()),
        source_index,
    );
    let target = Term::app(Term::app(former, target_index.clone()), target_index);
    let incorrect = Term::app(ctor(&env, indexed, 0, vec![]), qleft.clone());
    let (ctx, bad) = cast(&mut env, source.clone(), target.clone(), incorrect);
    assert_stuck(&env, &ctx, &bad);
    let valid = Term::app(ctor(&env, indexed, 1, vec![]), qleft);
    let (ctx, good) = cast(&mut env, source, target, valid);
    assert_eq!(
        assert_reduct_checks(&env, &ctx, &good),
        Term::app(ctor(&env, indexed, 1, vec![]), qright)
    );
}

/// The parameter arm's two constructors differ only in whether their target
/// index follows the parameter or stays at the original fixed quotient class.
fn parameter_rewrite_fixture() -> (GlobalEnv, GlobalId, Term, Term, Term, Term) {
    let mut env = GlobalEnv::new();
    let bool_id = family(
        &mut env,
        vec![],
        vec![],
        vec![],
        vec![
            CtorSpec {
                args: vec![],
                target_indices: vec![],
            },
            CtorSpec {
                args: vec![],
                target_indices: vec![],
            },
        ],
    );
    let bool_ty = Term::indformer(bool_id, vec![]);
    let rel = opaque(
        &mut env,
        "R_param",
        Term::pi(
            bool_ty.clone(),
            Term::pi(bool_ty.clone(), Term::Omega(Level::zero())),
        ),
    );
    let q = quotient_with_checked_equivalence(&mut env, bool_ty, rel);
    let qleft = Term::QuotClass(Box::new(ctor(&env, bool_id, 0, vec![])));
    let qright = Term::QuotClass(Box::new(ctor(&env, bool_id, 1, vec![])));
    let indexed = family(
        &mut env,
        vec![],
        vec![q.clone()],
        vec![q],
        vec![
            CtorSpec {
                args: vec![],
                target_indices: vec![Term::var(0)],
            },
            CtorSpec {
                args: vec![],
                target_indices: vec![qleft.clone()],
            },
        ],
    );
    let former = Term::indformer(indexed, vec![]);
    let source = Term::app(Term::app(former.clone(), qleft.clone()), qleft.clone());
    let target = Term::app(Term::app(former, qright.clone()), qleft.clone());
    (env, indexed, source, target, qleft, qright)
}

/// Rebuilding `rfl qright` changes the target index away from `qleft`.
#[test]
fn parameter_rewrite_checks_rebuilt_target_index() {
    let (mut env, indexed, source, target, qleft, _) = parameter_rewrite_fixture();
    let value = Term::app(ctor(&env, indexed, 0, vec![]), qleft);
    let (ctx, redex) = cast(&mut env, source, target, value);
    assert_stuck(&env, &ctx, &redex);
}

/// `fixed qright` still targets `qleft`, so the same parameter arm reduces.
#[test]
fn parameter_rewrite_preserves_fixed_target_index() {
    let (mut env, indexed, source, target, qleft, qright) = parameter_rewrite_fixture();
    let value = Term::app(ctor(&env, indexed, 1, vec![]), qleft);
    let (ctx, redex) = cast(&mut env, source, target, value);
    assert_eq!(
        assert_reduct_checks(&env, &ctx, &redex),
        Term::app(ctor(&env, indexed, 1, vec![]), qright)
    );
}

fn level_cast_fixture() -> (GlobalEnv, GlobalId, Term, Term, Term, Term, Term, Level) {
    let mut env = GlobalEnv::new();
    let indexed = family(
        &mut env,
        vec![LevelVar(0)],
        vec![Term::Type(Level::zero())],
        vec![],
        vec![CtorSpec {
            args: vec![],
            target_indices: vec![],
        }],
    );
    let p = opaque(&mut env, "level_P", Term::Type(Level::zero()));
    let q = opaque(&mut env, "level_Q", Term::Type(Level::zero()));
    let l0 = Level::zero();
    let l1 = l0.clone().suc();
    let source = Term::app(Term::indformer(indexed, vec![l0.clone()]), p.clone());
    let target_mismatch = Term::app(Term::indformer(indexed, vec![l1]), q.clone());
    let value = Term::app(ctor(&env, indexed, 0, vec![l0.clone()]), p);
    let target = Term::app(Term::indformer(indexed, vec![l0.clone()]), q.clone());
    (env, indexed, source, target_mismatch, target, value, q, l0)
}

#[test]
fn level_instantiation_mismatch_stays_neutral() {
    let (mut env, _, source, target_mismatch, _, value, _, _) = level_cast_fixture();
    let (ctx, redex) = cast(&mut env, source, target_mismatch, value);
    assert_stuck(&env, &ctx, &redex);
}

#[test]
fn level_same_instantiation_still_computes() {
    let (mut env, indexed, source, _, target, value, q, l0) = level_cast_fixture();
    let (ctx, redex) = cast(&mut env, source, target, value);
    assert_eq!(
        assert_reduct_checks(&env, &ctx, &redex),
        Term::app(ctor(&env, indexed, 0, vec![l0]), q)
    );
}

fn j_carrier_nat_env() -> (GlobalEnv, Term, Term) {
    let mut env = GlobalEnv::new();
    let nat_id = family(
        &mut env,
        vec![],
        vec![],
        vec![],
        vec![CtorSpec {
            args: vec![],
            target_indices: vec![],
        }],
    );
    let nat_ty = Term::indformer(nat_id, vec![]);
    let nat_zero = ctor(&env, nat_id, 0, vec![]);
    (env, nat_ty, nat_zero)
}

/// The second J domain is dependent on the NEW `b`, not the original `a`.
/// With open outer A/a bindings, a wrong but still Eq-shaped domain must fail.
#[test]
fn j_motive_second_domain_uses_bound_endpoint_in_open_context() {
    let (env, nat, zero) = j_carrier_nat_env();
    let mut ctx = Context::new();
    ctx.push(Term::Type(Level::zero())); // A
    ctx.push(Term::var(0)); // a : A
    ctx.push(Term::Eq(
        Box::new(Term::var(1)),
        Box::new(Term::var(0)),
        Box::new(Term::var(0)),
    )); // e : Eq A a a
    let good_domain = Term::Eq(
        Box::new(Term::var(3)),
        Box::new(Term::var(2)),
        Box::new(Term::var(0)), // newly bound b
    );
    let wrong_domain = Term::Eq(
        Box::new(Term::var(3)),
        Box::new(Term::var(2)),
        Box::new(Term::var(2)), // original a, not b
    );
    let make_j = |domain: Term| {
        let motive = Term::Ascript(
            Box::new(Term::lam(
                Term::var(2),
                Term::lam(domain.clone(), nat.clone()),
            )),
            Box::new(Term::pi(
                Term::var(2),
                Term::pi(domain, Term::Type(Level::zero())),
            )),
        );
        Term::J(
            Box::new(motive),
            Box::new(zero.clone()),
            Box::new(Term::var(0)),
        )
    };
    let trusted = env.trusted_base();
    let wrong = make_j(wrong_domain);
    assert_eq!(
        infer(&env, &ctx, &wrong),
        Err(KernelError::BadEliminator(
            "J motive's second domain ≠ Eq A a b".into()
        ))
    );
    let right = make_j(good_domain);
    let ty = infer(&env, &ctx, &right).expect("open dependent J motive");
    assert!(ken_kernel::convert_type(&env, &ctx, &ty, &nat));
    assert_eq!(env.trusted_base(), trusted);
}

/// A constant lambda deliberately ignores its ill-typed second argument on
/// beta reduction. The old first-domain-only inference accepted this J.
#[test]
fn j_motive_rejects_wrong_second_domain_but_accepts_equality_domain() {
    let (mut env, nat, zero) = j_carrier_nat_env();
    let a_ty = opaque(&mut env, "J_A", Term::Type(Level::zero()));
    let value = opaque(&mut env, "J_a", a_ty.clone());
    let mut ctx = Context::new();
    let eq = Term::Eq(
        Box::new(a_ty.clone()),
        Box::new(value.clone()),
        Box::new(value.clone()),
    );
    assert_eq!(whnf(&env, &ctx, &eq), eq, "neutral carrier keeps Eq open");
    ctx.push(eq.clone());
    let expected = Term::Eq(
        Box::new(a_ty.clone()),
        Box::new(value),
        Box::new(Term::var(0)),
    );
    let wrong_type = Term::pi(
        a_ty.clone(),
        Term::pi(nat.clone(), Term::Type(Level::zero())),
    );
    let bad_motive = Term::Ascript(
        Box::new(Term::lam(a_ty.clone(), Term::lam(nat.clone(), nat.clone()))),
        Box::new(wrong_type),
    );
    let bad = Term::J(
        Box::new(bad_motive),
        Box::new(zero.clone()),
        Box::new(Term::var(0)),
    );
    let trusted = env.trusted_base();
    assert_eq!(
        infer(&env, &ctx, &bad),
        Err(KernelError::BadEliminator(
            "J motive's second domain ≠ Eq A a b".into()
        ))
    );
    let good_type = Term::pi(
        a_ty.clone(),
        Term::pi(expected.clone(), Term::Type(Level::zero())),
    );
    let good_motive = Term::Ascript(
        Box::new(Term::lam(a_ty, Term::lam(expected, nat.clone()))),
        Box::new(good_type),
    );
    let good = Term::J(
        Box::new(good_motive),
        Box::new(zero),
        Box::new(Term::var(0)),
    );
    let inferred = infer(&env, &ctx, &good).expect("valid J motive");
    assert!(ken_kernel::convert_type(&env, &ctx, &inferred, &nat));
    assert_eq!(infer(&env, &ctx, &inferred), Ok(Term::Type(Level::zero())));
    assert_eq!(env.trusted_base(), trusted);
}
