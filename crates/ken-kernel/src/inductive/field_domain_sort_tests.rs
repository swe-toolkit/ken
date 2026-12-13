//! Field-domain sort regressions (durable typing invariants, spec 14 §3.2).
use super::{
    method_type_in, peel_app, peel_pi, subst_levels, Context, GlobalEnv, GlobalId, Level, Term,
};
use crate::{check, declare_inductive, AllSupportSort, CtorSpec, InductiveSpec, LevelVar};

const TREE_LEVEL: LevelVar = LevelVar(17);
const HOST_LEVEL: LevelVar = LevelVar(31);

fn type0() -> Term {
    Term::ty(Level::zero())
}

fn ctor(args: Vec<Term>) -> CtorSpec {
    CtorSpec {
        args,
        target_indices: vec![],
    }
}

fn apply(f: Term, args: impl IntoIterator<Item = Term>) -> Term {
    args.into_iter().fold(f, Term::app)
}

fn former(id: GlobalId) -> Term {
    Term::indformer(id, vec![])
}

fn constant_motive(tree: Term, unit: &Term) -> Term {
    Term::Ascript(
        Box::new(Term::lam(tree.clone(), unit.clone())),
        Box::new(Term::pi(tree, type0())),
    )
}

fn unit(env: &mut GlobalEnv) -> GlobalId {
    declare_inductive(env, |_| InductiveSpec {
        level_params: vec![],
        params: vec![],
        indices: vec![],
        level: Level::zero(),
        constructors: vec![ctor(vec![])],
    })
    .expect("Unit declaration")
}

fn list(env: &mut GlobalEnv) -> GlobalId {
    let v = Level::Var(HOST_LEVEL);
    declare_inductive(env, |id| InductiveSpec {
        level_params: vec![HOST_LEVEL],
        params: vec![Term::ty(v.clone())],
        indices: vec![],
        level: v.clone(),
        constructors: vec![
            ctor(vec![]),
            ctor(vec![
                Term::var(0),
                Term::app(Term::indformer(id, vec![v.clone()]), Term::var(1)),
            ]),
        ],
    })
    .expect("checked positive List")
}

// R1: admission must classify B in the support constructor's telescope, not
// the already-extended predicate context (nor the empty context).
#[test]
fn carrier_parameter_domain_in_support_telescope() {
    let mut env = GlobalEnv::new();
    let list = list(&mut env);
    let id = declare_inductive(&mut env, |_| InductiveSpec {
        level_params: vec![],
        params: vec![type0(), type0()], // B, A : Type 0
        indices: vec![],
        level: Level::zero(),
        constructors: vec![ctor(vec![Term::app(
            Term::indformer(list, vec![Level::zero()]),
            Term::pi(Term::var(1), Term::var(1)), // B -> A
        )])],
    })
    .expect("List (B -> A) must not refuse the in-scope parameter B (base: VarOutOfScope index 3)");
    assert!(env.all_support(id, 1, AllSupportSort::Type).is_some());
    assert!(env.all_support(id, 1, AllSupportSort::Omega).is_some());
}

// R1: the Pi domain in the open Sigma family denotes B, the Sigma-bound type.
#[test]
fn carrier_sigma_codomain_uses_its_binder() {
    let mut env = GlobalEnv::new();
    let list = list(&mut env);
    let one = Level::zero().suc();
    let id = declare_inductive(&mut env, |_| InductiveSpec {
        level_params: vec![],
        params: vec![type0()], // A : Type 0
        indices: vec![],
        level: one.clone(),
        constructors: vec![ctor(vec![Term::app(
            Term::indformer(list, vec![one.clone()]),
            Term::sigma(type0(), Term::pi(Term::var(0), Term::var(2))), // Σ B. B -> A
        )])],
    })
    .expect("classify the open family B -> A under the Sigma's B binder");
    assert!(env.all_support(id, 0, AllSupportSort::Type).is_some());
    assert!(env.all_support(id, 0, AllSupportSort::Omega).is_some());
}

#[derive(Clone, Copy)]
enum BranchDomain {
    Parameter,
    EarlierField,
    Closed,
}

fn assert_list_branch_method(domain: BranchDomain) {
    let mut env = GlobalEnv::new();
    let list = list(&mut env);
    let unit = former(unit(&mut env));
    let (params, instantiation, earlier, universe) = match domain {
        BranchDomain::Parameter => (vec![type0()], vec![unit.clone()], vec![], Level::zero()),
        BranchDomain::EarlierField => (vec![], vec![], vec![type0()], Level::zero().suc()),
        BranchDomain::Closed => (vec![], vec![], vec![], Level::zero()),
    };
    let field_count = earlier.len() + 1;
    let tree = declare_inductive(&mut env, |id| {
        let (argument, branch) = match domain {
            BranchDomain::Parameter => (Term::var(0), Term::app(former(id), Term::var(1))),
            BranchDomain::EarlierField => (Term::var(0), former(id)),
            BranchDomain::Closed => (unit.clone(), former(id)),
        };
        let mut fields = earlier;
        fields.push(Term::app(
            Term::indformer(list, vec![universe.clone()]),
            Term::pi(argument, branch),
        ));
        InductiveSpec {
            level_params: vec![],
            params,
            indices: vec![],
            level: universe,
            constructors: vec![ctor(vec![]), ctor(fields)],
        }
    })
    .expect("checked Tree declaration");
    let motive = constant_motive(apply(former(tree), instantiation.iter().cloned()), &unit);
    let ctx = Context::new();
    let ty = method_type_in(
        &env,
        &ctx,
        env.inductive(tree).unwrap(),
        1,
        &motive,
        &instantiation,
        &[],
    )
    .expect("form the nested IH from the instantiated, scoped Pi domain");
    let (binders, _) = peel_pi(&ty);
    assert_eq!(
        binders.len(),
        field_count + 1,
        "fields and one structured IH"
    );
    crate::infer(&env, &ctx, &ty).expect("the assembled method type is well formed");
}

#[test]
fn recursive_pi_domain_uses_instantiated_parameter() {
    assert_list_branch_method(BranchDomain::Parameter);
}

#[test]
fn recursive_pi_domain_sees_earlier_field() {
    assert_list_branch_method(BranchDomain::EarlierField);
}

#[test]
fn closed_monomorphic_pi_domain_still_forms_method() {
    assert_list_branch_method(BranchDomain::Closed);
}

struct PolyTree {
    env: GlobalEnv,
    node_family: GlobalId,
    container: GlobalId,
    unit: GlobalId,
}

impl PolyTree {
    fn new(double: bool) -> Self {
        let mut env = GlobalEnv::new();
        let v = Level::Var(HOST_LEVEL);
        let container = declare_inductive(&mut env, |_| InductiveSpec {
            level_params: vec![HOST_LEVEL],
            params: vec![Term::ty(v.clone())],
            indices: vec![],
            level: v,
            constructors: vec![ctor(vec![Term::var(0)])],
        })
        .expect("checked positive Box");
        let unit = unit(&mut env);
        let u = Level::Var(TREE_LEVEL);
        let node_family = declare_inductive(&mut env, |tree| {
            let at_u = Term::indformer(container, vec![u.clone().suc()]);
            let branch = Term::pi(Term::ty(u.clone()), Term::indformer(tree, vec![u.clone()]));
            let boxed = Term::app(at_u.clone(), branch);
            let field = if double {
                Term::app(at_u, boxed)
            } else {
                boxed
            };
            InductiveSpec {
                level_params: vec![TREE_LEVEL],
                params: vec![],
                indices: vec![],
                level: u.suc(),
                constructors: vec![ctor(vec![]), ctor(vec![field])],
            }
        })
        .expect("checked PolyTree[u]");
        Self {
            env,
            node_family,
            container,
            unit,
        }
    }

    fn support(&self) -> GlobalId {
        self.env
            .all_support(self.container, 0, AllSupportSort::Type)
            .unwrap()
    }

    fn assert_instantiated_method(&self) {
        let zero = Level::zero();
        let tree = Term::indformer(self.node_family, vec![zero.clone()]);
        let motive = constant_motive(tree, &former(self.unit));
        let decl = self.env.inductive(self.node_family).unwrap();
        let ty = method_type_in(
            &self.env,
            &Context::new(),
            decl,
            1,
            &motive,
            &[],
            &[zero.clone()],
        )
        .expect("form the Node method at u := 0");
        let (binders, _) = peel_pi(&ty);
        let [_, ih] = binders.as_slice() else {
            panic!("expected Node field and IH: {ty:?}")
        };
        let (head, _) = peel_app(ih);
        let one = zero.suc();
        assert_eq!(
            head,
            Term::indformer(self.support(), vec![one.clone(), one])
        );
        // A non-identity substitution would change the term if u leaked
        // anywhere in the result, not just in the outer IH's support head.
        assert_eq!(
            subst_levels(&ty, &[TREE_LEVEL], &[Level::zero()]),
            ty,
            "method type at u := 0 must be closed in the declaration's level parameter"
        );
    }
}

#[test]
fn recursive_poly_pi_uses_instantiated_support_level() {
    PolyTree::new(false).assert_instantiated_method();
}

#[test]
fn recursive_nested_former_uses_instantiated_host_level() {
    PolyTree::new(true).assert_instantiated_method();
}

#[test]
fn recursive_sort_rejects_inconsistent_actual_topology() {
    use super::{recursive_shape_sort, RecursiveFormerArgument, RecursiveShape, Sort};
    use crate::KernelError;

    let f = PolyTree::new(false);
    let ctx = Context::new();
    let leaf = Sort::Type(Level::zero());
    let direct = || {
        Box::new(RecursiveShape::Direct {
            index_exprs: vec![],
        })
    };
    let expect_error = |shape: &RecursiveShape, actual: &Term, reason: &str| {
        assert_eq!(
            recursive_shape_sort(&f.env, &ctx, shape, actual, &leaf)
                .expect_err("inconsistent shape must be refused"),
            KernelError::PositivityViolation(reason.into()),
        );
    };
    expect_error(
        &RecursiveShape::Pi {
            domains: vec![type0()],
            body: direct(),
        },
        &type0(),
        "recursive sort skeleton and normalized field arity disagree",
    );
    expect_error(
        &RecursiveShape::Sigma {
            domain: None,
            codomain: Some(direct()),
        },
        &type0(),
        "recursive sort lost its Sigma type",
    );
    let former_shape = RecursiveShape::Former {
        former: f.container,
        level_args: vec![Level::zero()],
        arguments: vec![RecursiveFormerArgument {
            term: former(f.unit),
            shape: Some(direct()),
        }],
    };
    for actual in [
        type0(),
        Term::app(former(f.unit), former(f.unit)),
        Term::indformer(f.container, vec![Level::zero()]),
    ] {
        expect_error(&former_shape, &actual, "recursive sort former mismatch");
    }
}

#[test]
fn closed_polytree_eliminator_checks_at_concrete_level() {
    let f = PolyTree::new(false);
    let zero = Level::zero();
    let one = zero.clone().suc();
    let levels = vec![zero];
    let tree = Term::indformer(f.node_family, levels.clone());
    let decl = f.env.inductive(f.node_family).unwrap();
    let leaf = Term::constructor(decl.constructors[0].id, levels.clone());
    let node = Term::constructor(decl.constructors[1].id, levels.clone());
    let unit = former(f.unit);
    let unit_value = Term::constructor(f.env.inductive(f.unit).unwrap().constructors[0].id, vec![]);
    let box_ctor = Term::constructor(
        f.env.inductive(f.container).unwrap().constructors[0].id,
        vec![one.clone()],
    );
    let branch = Term::pi(type0(), tree.clone());
    let boxed_type = Term::app(
        Term::indformer(f.container, vec![one.clone()]),
        branch.clone(),
    );
    let boxed_value = apply(box_ctor, [branch.clone(), Term::lam(type0(), leaf)]);

    // Specify the Node IH independently of method_type_in (spec 14 §3.2).
    let predicate = Term::lam(branch.clone(), Term::pi(type0(), unit.clone()));
    let ih = apply(
        Term::indformer(f.support(), vec![one.clone(), one]),
        [branch, predicate, Term::var(0)],
    );
    let elim = Term::Elim {
        fam: f.node_family,
        level_args: levels,
        params: vec![],
        motive: Box::new(constant_motive(tree, &unit)),
        methods: vec![
            unit_value.clone(),
            Term::lam(boxed_type, Term::lam(ih, unit_value)),
        ],
        indices: vec![],
        scrut: Box::new(Term::app(node, boxed_value)),
    };
    check(&f.env, &Context::new(), &elim, &unit).expect(
        "PolyTree[0] must check against Unit; base TypeMismatch expected AllBox[suc 0, suc u17] \
         instead of the supplied AllBox[suc 0, suc 0]",
    );
}
