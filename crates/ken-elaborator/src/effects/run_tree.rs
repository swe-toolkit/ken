//! Running an interaction tree against a function that answers its operations
//! (`99-host-model §3`).
//!
//! `run_tree` is one `Term::Elim` over the tree, like `bind` and `run_state` in
//! [`super::state`]: the kernel's induction hypothesis is the run of the subtree at
//! an answer, so there is no self-reference, no bound on the steps and no
//! trusted entry. Surface recursion cannot say it, since the termination check does
//! not count the tree `next answer` as smaller than the tree that holds `next`.
//!
//! The module shares the de Bruijn conventions of [`super::state`].

use ken_kernel::{
    declare_def, declare_inductive, CtorSpec, GlobalEnv, GlobalId, InductiveSpec, Level, Term,
};

use super::state::{apply_all, ascribed, lam_chain, om0, pi_chain, ty0, v};

/// The checked identities that both definitions mention.
#[derive(Clone, Copy)]
pub struct TreeIds {
    pub itree: GlobalId,
    pub prod: GlobalId,
    pub mkprod: GlobalId,
}

impl TreeIds {
    fn itree(&self, e: Term, resp: Term, r: Term) -> Term {
        apply_all(Term::indformer(self.itree, vec![]), &[e, resp, r])
    }

    fn prod(&self, r: Term, w: Term) -> Term {
        apply_all(Term::indformer(self.prod, vec![]), &[r, w])
    }
}

/// `w -> (op : e) -> resp op`, in a context of length `len` that holds the three
/// at the given positions.
fn host_ty(len: usize, e: usize, resp: usize, w: usize) -> Term {
    Term::pi(
        v(len, w),
        Term::pi(
            v(len + 1, e),
            Term::app(v(len + 2, resp), v(len + 2, len + 1)),
        ),
    )
}

/// `w -> e -> w`, placed like [`host_ty`].
fn after_ty(len: usize, e: usize, w: usize) -> Term {
    Term::pi(v(len, w), Term::pi(v(len + 1, e), v(len + 2, w)))
}

/// `run_tree e resp r w host after world tree : Prod r w`.
///
/// `run_tree … s (Ret x) = MkProd x s`, and
/// `run_tree … s (Vis op k) = run_tree … (after s op) (k (host s op))`.
pub fn declare_run_tree(env: &mut GlobalEnv, ids: TreeIds) -> Result<GlobalId, String> {
    // Positions: e0 resp1 r2 w3 host4 after5 world6 tree7.
    let domains = [
        ty0(),
        Term::pi(v(1, 0), ty0()),
        ty0(),
        ty0(),
        host_ty(4, 0, 1, 3),
        after_ty(5, 0, 3),
        v(6, 3),
        ids.itree(v(7, 0), v(7, 1), v(7, 2)),
    ];

    // Motive: the run is a function of the world it starts in.
    let motive_dom = ids.itree(v(8, 0), v(8, 1), v(8, 2));
    let motive = ascribed(
        Term::lam(
            motive_dom.clone(),
            Term::pi(v(9, 3), ids.prod(v(10, 2), v(10, 3))),
        ),
        Term::pi(motive_dom, ty0()),
    );

    // λ x s. MkProd x s.
    let pair = apply_all(
        Term::constructor(ids.mkprod, vec![]),
        &[v(10, 2), v(10, 3), v(10, 8), v(10, 9)],
    );
    let method_ret = Term::lam(v(8, 2), Term::lam(v(9, 3), pair));

    // λ op next ih s. ih (host s op) (after s op).
    let next_dom = Term::pi(
        Term::app(v(9, 1), v(9, 8)),
        ids.itree(v(10, 0), v(10, 1), v(10, 2)),
    );
    let ih_dom = Term::pi(
        Term::app(v(10, 1), v(10, 8)),
        Term::pi(v(11, 3), ids.prod(v(12, 2), v(12, 3))),
    );
    let step = apply_all(
        v(12, 10),
        &[
            apply_all(v(12, 4), &[v(12, 11), v(12, 8)]),
            apply_all(v(12, 5), &[v(12, 11), v(12, 8)]),
        ],
    );
    let method_vis = lam_chain(&[v(8, 0), next_dom, ih_dom, v(11, 3)], step);

    let elim = Term::Elim {
        fam: ids.itree,
        level_args: vec![],
        params: vec![v(8, 0), v(8, 1), v(8, 2)],
        motive: Box::new(motive),
        methods: vec![method_ret, method_vis],
        indices: vec![],
        scrut: Box::new(v(8, 7)),
    };
    let ty = pi_chain(&domains, ids.prod(v(8, 2), v(8, 3)));
    let body = lam_chain(&domains, Term::app(elim, v(8, 6)));
    declare_def(env, vec![], ty, body).map_err(|e| format!("run_tree: {e:?}"))
}

/// `run_tree_bind`: the run of `bind tree k` is the run of `tree` followed by the
/// run of `k` at its result, in the world that it left.
///
/// `run_rest e resp a b w host after k end` names the second half, a match on the
/// pair `end`. The theorem is one eliminator on `tree` whose motive
/// keeps the world general, since the hypothesis is used at the next world.
pub fn declare_run_tree_bind(
    env: &mut GlobalEnv,
    ids: TreeIds,
    bind: GlobalId,
    run_tree: GlobalId,
    run_rest: GlobalId,
) -> Result<GlobalId, String> {
    // Positions: e0 resp1 a2 b3 w4 host5 after6 k7 world8 tree9.
    let domains = [
        ty0(),
        Term::pi(v(1, 0), ty0()),
        ty0(),
        ty0(),
        ty0(),
        host_ty(5, 0, 1, 4),
        after_ty(6, 0, 4),
        Term::pi(v(7, 2), ids.itree(v(8, 0), v(8, 1), v(8, 3))),
        v(8, 4),
        ids.itree(v(9, 0), v(9, 1), v(9, 2)),
    ];
    // The run that answers the type at position `r`, in a context of length `len`.
    let run = |len: usize, r: usize, world: Term, tree: Term| {
        apply_all(
            Term::const_(run_tree, vec![]),
            &[
                v(len, 0),
                v(len, 1),
                v(len, r),
                v(len, 4),
                v(len, 5),
                v(len, 6),
                world,
                tree,
            ],
        )
    };
    // The statement at a world and a tree, in a context of length `len`.
    let statement = |len: usize, world: Term, tree: Term| {
        let joined = apply_all(
            Term::const_(bind, vec![]),
            &[
                v(len, 0),
                v(len, 1),
                v(len, 2),
                v(len, 3),
                tree.clone(),
                v(len, 7),
            ],
        );
        let rest = apply_all(
            Term::const_(run_rest, vec![]),
            &[
                v(len, 0),
                v(len, 1),
                v(len, 2),
                v(len, 3),
                v(len, 4),
                v(len, 5),
                v(len, 6),
                v(len, 7),
                run(len, 2, world.clone(), tree),
            ],
        );
        Term::Eq(
            Box::new(ids.prod(v(len, 3), v(len, 4))),
            Box::new(run(len, 3, world, joined)),
            Box::new(rest),
        )
    };

    // Motive: λ s. Π (at : w). the statement at `at` and `s`.
    let motive_dom = ids.itree(v(10, 0), v(10, 1), v(10, 2));
    let motive = ascribed(
        Term::lam(
            motive_dom.clone(),
            Term::pi(v(11, 4), statement(12, v(12, 11), v(12, 10))),
        ),
        Term::pi(motive_dom, om0()),
    );

    // λ x at. refl (run at (k x)): both sides compute to it.
    let method_ret = Term::lam(
        v(10, 2),
        Term::lam(
            v(11, 4),
            Term::Refl(Box::new(run(
                12,
                3,
                v(12, 11),
                Term::app(v(12, 7), v(12, 10)),
            ))),
        ),
    );

    // λ op next ih at. ih (host at op) (after at op).
    let next_dom = Term::pi(
        Term::app(v(11, 1), v(11, 10)),
        ids.itree(v(12, 0), v(12, 1), v(12, 2)),
    );
    let ih_dom = Term::pi(
        Term::app(v(12, 1), v(12, 10)),
        Term::pi(
            v(13, 4),
            statement(14, v(14, 13), Term::app(v(14, 11), v(14, 12))),
        ),
    );
    let step = apply_all(
        v(14, 12),
        &[
            apply_all(v(14, 5), &[v(14, 13), v(14, 10)]),
            apply_all(v(14, 6), &[v(14, 13), v(14, 10)]),
        ],
    );
    let method_vis = lam_chain(&[v(10, 0), next_dom, ih_dom, v(13, 4)], step);

    let elim = Term::Elim {
        fam: ids.itree,
        level_args: vec![],
        params: vec![v(10, 0), v(10, 1), v(10, 2)],
        motive: Box::new(motive),
        methods: vec![method_ret, method_vis],
        indices: vec![],
        scrut: Box::new(v(10, 9)),
    };
    let ty = pi_chain(&domains, statement(10, v(10, 8), v(10, 9)));
    let body = lam_chain(&domains, Term::app(elim, v(10, 8)));
    declare_def(env, vec![], ty, body).map_err(|e| format!("run_tree_bind: {e:?}"))
}

/// `Told answer = MkTold (q : ask) (answer -> reply q)`: what an operation with
/// this type of answer asks, and how its answer reads as a reply to that.
///
/// The second field's type depends on the first field, which surface `data` cannot
/// say. One value holds both, so that the description of an operation is one match.
pub fn declare_told(
    env: &mut GlobalEnv,
    ask: GlobalId,
    reply: GlobalId,
) -> Result<(GlobalId, GlobalId), String> {
    let told = declare_inductive(env, |_| InductiveSpec {
        level_params: vec![],
        params: vec![ty0()],
        indices: vec![],
        level: Level::zero(),
        constructors: vec![CtorSpec {
            args: vec![
                Term::indformer(ask, vec![]),
                Term::pi(v(2, 0), Term::app(Term::const_(reply, vec![]), v(3, 1))),
            ],
            target_indices: vec![],
        }],
    })
    .map_err(|e| format!("Told: {e:?}"))?;
    let constructor = env
        .inductive(told)
        .and_then(|family| family.constructors.first())
        .map(|constructor| constructor.id)
        .ok_or("Told: no constructor")?;
    Ok((told, constructor))
}
