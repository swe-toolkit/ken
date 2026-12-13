//! Kernel-checked convoy fixtures shared by the native legs in
//! `src/compiler_driver.rs` and the checked-eval legs in
//! `tests/kernel_convoy_checked_eval.rs`.

use std::collections::HashMap;

use ken_kernel::{declare_def, whnf, Context, GlobalEnv, GlobalId, Level, Term};

// Keep the oracle independent of the result literals in the fixture bodies.
pub(super) const EXPECTED: i64 = 7;

#[allow(dead_code)] // The native leg uses id; the checked-eval leg uses body and int_ty.
pub(super) struct ConvoyFixture {
    pub id: GlobalId,
    pub body: Term,
    pub int_ty: Term,
}

pub(super) fn bool_convoy(
    env: &mut GlobalEnv,
    globals: &HashMap<String, GlobalId>,
    convoy: bool,
) -> ConvoyFixture {
    let bool_id = globals["Bool"];
    let true_id = globals["True"];
    let false_id = globals["False"];
    let int_ty = Term::const_(globals["Int"], vec![]);
    let bool_ty = Term::indformer(bool_id, vec![]);
    let scrut = Term::Constructor {
        id: true_id,
        level_args: vec![],
    };
    let proposition = |ctor: Term| {
        Term::Eq(
            Box::new(bool_ty.clone()),
            Box::new(scrut.clone()),
            Box::new(ctor),
        )
    };
    let motive_body = if convoy {
        Term::pi(
            Term::Eq(
                Box::new(bool_ty.clone()),
                Box::new(scrut.clone()),
                Box::new(Term::var(0)),
            ),
            int_ty.clone(),
        )
    } else {
        int_ty.clone()
    };
    let motive = Term::Ascript(
        Box::new(Term::lam(bool_ty.clone(), motive_body)),
        Box::new(Term::pi(bool_ty.clone(), Term::ty(Level::zero()))),
    );
    let method = |ctor: Term, value: i64| {
        let result = Term::IntLit(num_bigint::BigInt::from(value));
        if convoy {
            Term::lam(proposition(ctor), result)
        } else {
            result
        }
    };
    let elimination = Term::Elim {
        fam: bool_id,
        level_args: vec![],
        params: vec![],
        motive: Box::new(motive),
        methods: vec![
            method(scrut.clone(), 7),
            method(
                Term::Constructor {
                    id: false_id,
                    level_args: vec![],
                },
                8,
            ),
        ],
        indices: vec![],
        scrut: Box::new(scrut.clone()),
    };
    let body = if convoy {
        Term::app(elimination, Term::Refl(Box::new(scrut)))
    } else {
        elimination
    };
    let id = declare_def(env, vec![], int_ty.clone(), body.clone())
        .expect("kernel admits the convoy");
    ConvoyFixture { id, body, int_ty }
}

fn pi_parts(env: &ken_kernel::GlobalEnv, ctx: &Context, ty: &Term) -> (Term, Term) {
    let Term::Pi(dom, cod) = whnf(env, ctx, ty) else {
        panic!("kernel method type must be a Π")
    };
    (*dom, *cod)
}

pub(super) fn nat_convoy(
    env: &mut GlobalEnv,
    globals: &HashMap<String, GlobalId>,
    convoy: bool,
) -> ConvoyFixture {
    let nat_id = globals["Nat"];
    let nat_ty = Term::indformer(nat_id, vec![]);
    let int_ty = Term::const_(globals["Int"], vec![]);
    let zero = Term::Constructor {
        id: globals["Zero"],
        level_args: vec![],
    };
    let suc = Term::Constructor {
        id: globals["Suc"],
        level_args: vec![],
    };
    let scrut = Term::app(suc, zero);
    let motive_body = if convoy {
        Term::pi(
            Term::Eq(
                Box::new(nat_ty.clone()),
                Box::new(scrut.clone()),
                Box::new(Term::var(0)),
            ),
            int_ty.clone(),
        )
    } else {
        int_ty.clone()
    };
    let motive = Term::Ascript(
        Box::new(Term::lam(nat_ty.clone(), motive_body)),
        Box::new(Term::pi(nat_ty, Term::ty(Level::zero()))),
    );
    let family = env.inductive(nat_id).expect("Nat family");
    let zero_ty =
        ken_kernel::inductive::method_type(env, family, 0, &motive, &[], &[])
            .expect("kernel zero method type");
    let zero_method = if convoy {
        let (proof_ty, _) = pi_parts(env, &Context::new(), &zero_ty);
        Term::lam(proof_ty, Term::IntLit(8.into()))
    } else {
        Term::IntLit(8.into())
    };
    let suc_ty = ken_kernel::inductive::method_type(env, family, 1, &motive, &[], &[])
        .expect("kernel suc method type");
    let mut context = Context::new();
    let (n_ty, ih_pi) = pi_parts(env, &context, &suc_ty);
    context.push(n_ty.clone());
    let (ih_ty, proof_pi) = pi_parts(env, &context, &ih_pi);
    context.push(ih_ty.clone());
    let result = if convoy {
        let (proof_ty, _) = pi_parts(env, &context, &proof_pi);
        Term::lam(proof_ty, Term::IntLit(7.into()))
    } else {
        Term::IntLit(7.into())
    };
    let suc_method = Term::lam(n_ty, Term::lam(ih_ty, result));
    let elimination = Term::Elim {
        fam: nat_id,
        level_args: vec![],
        params: vec![],
        motive: Box::new(motive),
        methods: vec![zero_method, suc_method],
        indices: vec![],
        scrut: Box::new(scrut.clone()),
    };
    let body = if convoy {
        Term::app(elimination, Term::Refl(Box::new(scrut)))
    } else {
        elimination
    };
    let id = declare_def(env, vec![], int_ty.clone(), body.clone())
        .expect("kernel admits Nat match");
    ConvoyFixture { id, body, int_ty }
}
