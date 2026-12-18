//! Promise class: durable invariant, a bound on checking work (`18 §2`).
//!
//! MEASURED: over a chain `v_i = g v_{i-1} x`, checking and inferring the
//! group types `g` once per binding.
//! CLAIMED: each `Let` rule checks a bound value once.
//! THE GAP: `g` occurs once in each value and nowhere else, and no comparison
//! in this chain unfolds a binding, so a second visit is a second check.

use crate::check::{check, const_probe, infer};
use crate::env::Context;
use crate::{declare_postulate, GlobalEnv, Level, Term};

const BINDINGS: usize = 12;

#[test]
fn each_let_rule_checks_a_bound_value_once() {
    let mut env = GlobalEnv::new();
    let mut post = |ty: Term| {
        declare_postulate(&mut env, "fixture".into(), vec![], ty).expect("fixture declaration")
    };
    let nat = Term::const_(post(Term::Type(Level::zero())), vec![]);
    let g = post(Term::pi(nat.clone(), Term::pi(nat.clone(), nat.clone())));

    // In [x], v_0 = g x x; in [x, v_0, .., v_{i-1}], v_i = g v_{i-1} x.
    let group = (0..BINDINGS).rev().fold(Term::var(0), |body, i| Term::Let {
        ty: Box::new(nat.clone()),
        val: Box::new(Term::app(
            Term::app(Term::const_(g, vec![]), Term::var(0)),
            Term::var(i),
        )),
        body: Box::new(body),
    });
    let mut ctx = Context::new();
    ctx.push(nat.clone());

    let checked = const_probe::count(g, || check(&env, &ctx, &group, &nat).expect("checks"));
    assert_eq!(checked, BINDINGS, "Let-Check typed a bound value again");
    let inferred = const_probe::count(g, || {
        assert_eq!(infer(&env, &ctx, &group), Ok(nat.clone()));
    });
    assert_eq!(inferred, BINDINGS, "Let-Inf typed a bound value again");
}
