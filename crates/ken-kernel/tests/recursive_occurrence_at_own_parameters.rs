//! KERNEL-RECURSIVE-OCCURRENCE-AT-ITS-OWN-PARAMETERS: an induction hypothesis is
//! about a value of the family that is matched, at the parameters it is matched at
//! (`spec/10-kernel/14-inductive.md` §1 and §3).
//!
//! The terms are built here, without the elaborator, whose refusals would hide the
//! kernel's.
//!
//! **Promise class:** durable invariants. No row pins a message.
//!
//! **MEASURED:** whether the kernel admits a family, what a refusal leaves behind,
//! and whether the type of each method of an admitted family is well formed for any
//! motive. **CLAIMED:** a family is admitted only if it holds itself at its own
//! parameters and levels, so an induction hypothesis always has a type. **GAP:** the
//! forms below stand one at a time, and not each inside every other. A match on a
//! family that stands under a `λ` is refused, so those two rows show only that its
//! declaration is admitted.

use ken_kernel::inductive::method_type_in;
use ken_kernel::{
    check, declare_def, declare_inductive, infer, Context, CtorSpec, GlobalEnv, GlobalId,
    InductiveSpec, KernelError, KernelResult, Level, LevelVar, Term,
};

const U: LevelVar = LevelVar(0);

fn ty0() -> Term {
    Term::ty(Level::zero())
}

fn former(id: GlobalId) -> Term {
    Term::indformer(id, vec![])
}

fn apply(head: Term, arguments: impl IntoIterator<Item = Term>) -> Term {
    arguments.into_iter().fold(head, Term::app)
}

fn constructor(args: Vec<Term>) -> CtorSpec {
    CtorSpec {
        args,
        target_indices: vec![],
    }
}

/// A family of `Type 0` without level parameters.
fn declare_family(
    env: &mut GlobalEnv,
    params: Vec<Term>,
    constructors: impl FnOnce(GlobalId) -> Vec<CtorSpec>,
) -> KernelResult<GlobalId> {
    declare_inductive(env, |id| InductiveSpec {
        level_params: vec![],
        params,
        indices: vec![],
        level: Level::zero(),
        constructors: constructors(id),
    })
}

struct World {
    env: GlobalEnv,
    bool_: GlobalId,
    nat: GlobalId,
    list: GlobalId,
}

impl World {
    fn new() -> Self {
        let mut env = GlobalEnv::new();
        let env_ = &mut env;
        let bool_ = declare_family(env_, vec![], |_| {
            vec![constructor(vec![]), constructor(vec![])]
        })
        .expect("Bool");
        let nat = declare_family(env_, vec![], |nat| {
            vec![constructor(vec![]), constructor(vec![former(nat)])]
        })
        .expect("Nat");
        let list = declare_family(env_, vec![ty0()], |list| {
            let rest = Term::app(former(list), Term::var(1));
            vec![constructor(vec![]), constructor(vec![Term::var(0), rest])]
        })
        .expect("List");
        Self {
            env,
            bool_,
            nat,
            list,
        }
    }

    fn constructor(&self, family: GlobalId, at: usize) -> Term {
        let family = self.env.inductive(family).unwrap();
        Term::constructor(family.constructors[at].id, vec![])
    }

    fn truth(&self, value: bool) -> Term {
        self.constructor(self.bool_, usize::from(!value))
    }

    fn equal(&self, a: Term, b: Term) -> Term {
        Term::Eq(Box::new(former(self.bool_)), Box::new(a), Box::new(b))
    }

    fn list_of(&self, element: Term) -> Term {
        Term::app(former(self.list), element)
    }

    /// Every method type of `family` is well formed, for a match on a value at `params`
    /// and a motive that is a variable.
    #[track_caller]
    fn methods_are_well_formed(&self, family: GlobalId, levels: &[Level], params: &[Term]) {
        let matched = apply(Term::indformer(family, levels.to_vec()), params.to_vec());
        let mut ctx = Context::new();
        ctx.push(Term::pi(matched, ty0()));
        let motive = Term::var(0);
        let family = self.env.inductive(family).unwrap();
        for at in 0..family.constructors.len() {
            let method = method_type_in(&self.env, &ctx, family, at, &motive, params, levels);
            infer(&self.env, &ctx, &method.unwrap()).expect("the type of a method");
        }
    }

    /// The kernel refuses the declaration, and the environment is as before: the next
    /// family gets the number that it would have got.
    #[track_caller]
    fn refuses(&mut self, declare: impl FnOnce(&mut GlobalEnv) -> KernelResult<GlobalId>) {
        let empty = |env: &mut GlobalEnv| declare_family(env, vec![], |_| vec![]).unwrap();
        let next = empty(&mut self.env.clone());
        let declarations = self.env.declarations().len();
        let refusal = declare(&mut self.env);
        assert!(
            matches!(refusal, Err(KernelError::IllFormedDecl(_))),
            "{refusal:?}"
        );
        assert_eq!(self.env.declarations().len(), declarations);
        assert_eq!(empty(&mut self.env), next);
    }
}

/// The fields of a constructor, from the family applied to an argument.
type Fields = fn(&World, Term) -> Vec<Term>;

/// A family with one parameter, a constructor that holds nothing and one with `fields`,
/// in which the family stands at `argument`.
fn family_at(
    env: &mut GlobalEnv,
    world: &World,
    param: &Term,
    argument: Term,
    fields: Fields,
) -> KernelResult<GlobalId> {
    declare_family(env, vec![param.clone()], |family| {
        let occurrence = Term::app(former(family), argument);
        vec![constructor(vec![]), constructor(fields(world, occurrence))]
    })
}

/// The kernel admits the family at each argument in `own`, with well-formed methods,
/// and refuses it at `other`.
#[track_caller]
fn only_at_its_own_parameter(
    param: Term,
    matched_at: Term,
    own: &[Term],
    other: Term,
    fields: Fields,
) {
    let world = World::new();
    for own in own {
        let mut admitting = World::new();
        let family = family_at(&mut admitting.env, &world, &param, own.clone(), fields)
            .expect("at its own parameter");
        admitting.methods_are_well_formed(family, &[], &[matched_at.clone()]);
    }
    World::new().refuses(|env| family_at(env, &world, &param, other, fields));
}

/// `D b` and `D True` in each form that a constructor argument may have.
#[test]
fn in_every_form() {
    let world = World::new();
    let forms: [(&str, usize, Fields); 8] = [
        ("a field", 0, |_, d| vec![d]),
        ("a later field", 1, |w, d| vec![former(w.nat), d]),
        ("a function's result", 1, |w, d| {
            vec![Term::pi(former(w.nat), d)]
        }),
        ("the first of a pair", 0, |w, d| {
            vec![Term::sigma(d, former(w.nat))]
        }),
        ("the second of a pair", 1, |w, d| {
            vec![Term::sigma(former(w.nat), d)]
        }),
        ("in a list", 0, |w, d| vec![w.list_of(d)]),
        (
            "in a list of lists",
            0,
            |w, d| vec![w.list_of(w.list_of(d))],
        ),
        ("a function's result in a list", 1, |w, d| {
            vec![w.list_of(Term::pi(former(w.nat), d))]
        }),
    ];
    for (form, binders, fields) in forms {
        println!("{form}");
        only_at_its_own_parameter(
            former(world.bool_),
            world.truth(false),
            &[Term::var(binders)],
            world.truth(true),
            fields,
        );
    }
}

/// `(c : Bool) → D b` and `(c : Bool) → D c`.
#[test]
fn at_a_bound_variable() {
    let world = World::new();
    let (boolean, falsehood) = (former(world.bool_), world.truth(false));
    let own = [Term::var(1)];
    only_at_its_own_parameter(boolean, falsehood, &own, Term::var(0), |w, d| {
        vec![Term::pi(former(w.bool_), d)]
    });
}

/// `D a` and `D (List a)`. In the second family `a` also stands left of an arrow, so
/// the kernel generates no `All` for it, whose own check could refuse the family.
#[test]
fn at_a_type() {
    let world = World::new();
    let forms: [(usize, Fields); 2] = [
        (0, |_, d| vec![d]),
        (1, |w, d| vec![Term::pi(Term::var(0), former(w.nat)), d]),
    ];
    for (binders, fields) in forms {
        let own = Term::var(binders);
        let other = world.list_of(own.clone());
        only_at_its_own_parameter(ty0(), former(world.nat), &[own], other, fields);
    }
}

/// `D f` and `D (λy. f y)`, and `D (λy. Suc (f y))`.
#[test]
fn at_a_function() {
    let world = World::new();
    let nat = former(world.nat);
    let applied = Term::app(Term::var(1), Term::var(0));
    let successor = world.constructor(world.nat, 1);
    let one_more = Term::app(successor.clone(), applied.clone());
    only_at_its_own_parameter(
        Term::pi(nat.clone(), nat.clone()),
        successor,
        &[Term::var(0), Term::lam(nat.clone(), applied)],
        Term::lam(nat, one_more),
        |_, d| vec![d],
    );
}

/// `same b` computes to `b`, and `always b` to `True`.
#[test]
fn behind_a_definition() {
    let mut world = World::new();
    let boolean = former(world.bool_);
    let truth = world.truth(true);
    let mut defined = |body: Term| {
        let ty = Term::pi(boolean.clone(), boolean.clone());
        let function = Term::lam(boolean.clone(), body);
        let id = declare_def(&mut world.env, vec![], ty, function).expect("a definition");
        Term::app(Term::const_(id, vec![]), Term::var(0))
    };
    let (same, always) = (defined(Term::var(0)), defined(truth));
    let shown = World {
        env: world.env.clone(),
        ..world
    };
    let fields: Fields = |_, d| vec![d];
    let mut declare = |at| family_at(&mut world.env, &shown, &boolean, at, fields);
    let family = declare(same).expect("at its own parameter");
    world.methods_are_well_formed(family, &[], &[world.truth(false)]);
    world.refuses(|env| family_at(env, &shown, &boolean, always, fields));
}

/// The family has a level `u` and holds itself at `u`, at `max u u`, and at 0.
#[test]
fn at_another_level() {
    let declare = |env: &mut GlobalEnv, level: Level| {
        declare_inductive(env, |family| InductiveSpec {
            level_params: vec![U],
            params: vec![],
            indices: vec![],
            level: Level::Var(U),
            constructors: vec![
                constructor(vec![]),
                constructor(vec![Term::indformer(family, vec![level])]),
            ],
        })
    };
    let mut world = World::new();
    let own = Level::Var(U);
    for own in [own.clone(), own.clone().max(own)] {
        let family = declare(&mut world.env, own).expect("at its own level");
        world.methods_are_well_formed(family, &[Level::zero().suc()], &[]);
    }
    world.refuses(|env| declare(env, Level::zero()));
}

/// A family with `params` that holds itself at `arguments`.
fn family_over(env: &mut GlobalEnv, params: &[Term], arguments: &[Term]) -> KernelResult<GlobalId> {
    declare_family(env, params.to_vec(), |family| {
        let occurrence = apply(former(family), arguments.to_vec());
        vec![constructor(vec![]), constructor(vec![occurrence])]
    })
}

/// `D (b : Bool) (n : Nat)` as `D b n`, and with one argument changed at a time.
#[test]
fn at_each_of_two_parameters() {
    let mut world = World::new();
    let params = [former(world.bool_), former(world.nat)];
    let [b, n] = [1, 0].map(Term::var);
    let own = [b.clone(), n.clone()];
    let family = family_over(&mut world.env, &params, &own).expect("at its own parameters");
    let matched_at = [world.truth(false), world.constructor(world.nat, 0)];
    world.methods_are_well_formed(family, &[], &matched_at);

    let next = Term::app(world.constructor(world.nat, 1), n.clone());
    let others = [
        ("D b (Suc n)", [b, next]),
        ("D True n", [world.truth(true), n]),
    ];
    let mut admitted = vec![];
    for (name, other) in &others {
        if family_over(&mut world.env.clone(), &params, other).is_ok() {
            admitted.push(name);
        }
    }
    assert!(admitted.is_empty(), "{admitted:?}");
    for (_, other) in &others {
        world.refuses(|env| family_over(env, &params, other));
    }
}

/// `D (b : Bool) (a : Type) (x : a) (f : a → a)`. Each argument but `a`, which the
/// others need, is changed alone. The type of the last two is an earlier parameter.
#[test]
fn at_each_of_several_parameters() {
    let mut world = World::new();
    let to_itself = Term::pi(Term::var(1), Term::var(2));
    let params = [former(world.bool_), ty0(), Term::var(0), to_itself];
    let own = [3, 2, 1, 0].map(Term::var);
    let with = |at: usize, argument: Term| {
        let mut arguments = own.clone();
        arguments[at] = argument;
        arguments
    };
    let spelled_out = Term::lam(Term::var(2), Term::app(Term::var(1), Term::var(0)));
    let nat = former(world.nat);
    let [zero, successor] = [0, 1].map(|at| world.constructor(world.nat, at));
    let matched_at = [world.truth(false), nat, zero, successor];
    for own in [own.clone(), with(3, spelled_out)] {
        let family = family_over(&mut world.env, &params, &own).expect("at its own parameters");
        world.methods_are_well_formed(family, &[], &matched_at);
    }
    for other in [
        with(0, world.truth(true)),
        with(2, Term::app(Term::var(0), Term::var(1))),
        with(3, Term::lam(Term::var(2), Term::var(2))),
    ] {
        world.refuses(|env| family_over(env, &params, &other));
    }
}

/// `D (b : Bool) (c : Bool)` is not at its own parameters as `D c b` or `D b b`.
#[test]
fn at_its_own_parameters_in_another_order() {
    let mut world = World::new();
    let params = [former(world.bool_), former(world.bool_)];
    let own = [1, 0].map(Term::var);
    let family = family_over(&mut world.env, &params, &own).expect("at its own parameters");
    world.methods_are_well_formed(family, &[], &[true, false].map(|value| world.truth(value)));
    for other in [[0, 1], [1, 1], [0, 0]] {
        world.refuses(|env| family_over(env, &params, &other.map(Term::var)));
    }
}

/// The same for the levels `u` and `v` of a family in `Type (max u v)`.
#[test]
fn at_each_of_several_levels() {
    let own = [U, LevelVar(1)].map(Level::Var);
    let [u, v] = own.clone();
    let declare = |env: &mut GlobalEnv, levels: &[Level]| {
        declare_inductive(env, |family| InductiveSpec {
            level_params: vec![U, LevelVar(1)],
            params: vec![],
            indices: vec![],
            level: u.clone().max(v.clone()),
            constructors: vec![
                constructor(vec![]),
                constructor(vec![Term::indformer(family, levels.to_vec())]),
            ],
        })
    };
    let mut world = World::new();
    let family = declare(&mut world.env, &own).expect("at its own levels");
    world.methods_are_well_formed(family, &[Level::zero(), Level::zero().suc()], &[]);
    for other in [
        [u.clone(), Level::zero()],
        [Level::zero(), v.clone()],
        [v.clone(), u.clone()],
    ] {
        world.refuses(|env| declare(env, &other));
    }
}

/// `data On (f : Type → Type) = MkOn (f Nat)` may hold `λx. D a`. It may not hold `D`
/// without its arguments: `f Nat` is then a `D Nat` inside a `D a`. The field `a → Nat`
/// keeps the kernel from generating an `All` for `a`, which has no form for the `λ`.
#[test]
fn without_its_arguments() {
    let mut world = World::new();
    let nat = former(world.nat);
    let on = declare_family(&mut world.env, vec![Term::pi(ty0(), ty0())], |_| {
        vec![constructor(vec![Term::app(Term::var(0), nat.clone())])]
    })
    .expect("On");
    let on = |f: Term| Term::app(former(on), f);
    // The argument of the family is a parameter, or else an index.
    let with_parameter = |env: &mut GlobalEnv, held: fn(Term) -> Term| {
        declare_family(env, vec![ty0()], |family| {
            let negative = Term::pi(Term::var(0), nat.clone());
            vec![constructor(vec![negative, on(held(former(family)))])]
        })
    };
    let with_index = |env: &mut GlobalEnv, held: fn(Term) -> Term| {
        declare_inductive(env, |family| InductiveSpec {
            level_params: vec![],
            params: vec![],
            indices: vec![ty0()],
            level: Level::zero(),
            constructors: vec![CtorSpec {
                args: vec![on(held(former(family)))],
                target_indices: vec![nat.clone()],
            }],
        })
    };
    let at_parameter = |d| Term::lam(ty0(), Term::app(d, Term::var(2)));
    let at_index = |d| Term::lam(ty0(), Term::app(d, Term::var(0)));
    with_parameter(&mut world.env, at_parameter).expect("at its own parameter");
    with_index(&mut world.env, at_index).expect("at any index");
    world.refuses(|env| with_parameter(env, |d| d));
    world.refuses(|env| with_index(env, |d| d));
}

/// What varies may stand in an index.
#[test]
fn an_index_may_vary() {
    let mut world = World::new();
    let (truth, boolean) = (world.truth(true), former(world.bool_));
    let family = declare_inductive(&mut world.env, |family| InductiveSpec {
        level_params: vec![],
        params: vec![],
        indices: vec![boolean.clone()],
        level: Level::zero(),
        constructors: vec![CtorSpec {
            args: vec![boolean, Term::app(former(family), truth)],
            target_indices: vec![Term::var(1)],
        }],
    });
    family.expect("a family that holds itself at another index");
}

/// A family with whose hypothesis at another parameter `False = True` had a proof:
///
/// ```text
/// data Bag (b : Bool) (a : Type) = End (b = True) | One (b = True) a | Join (Bag X a)
/// ```
fn bag(env: &mut GlobalEnv, world: &World, at: Term) -> KernelResult<GlobalId> {
    let is_true = world.equal(Term::var(1), world.truth(true));
    declare_family(env, vec![former(world.bool_), ty0()], |bag| {
        vec![
            constructor(vec![is_true.clone()]),
            constructor(vec![is_true, Term::var(1)]),
            constructor(vec![apply(former(bag), [at, Term::var(0)])]),
        ]
    })
}

/// With `Join (Bag b a)`, induction on a `Bag False Nat` proves `False = True`, and no
/// closed `Bag False Nat` starts it. With `Join (Bag True a)` one does, and that family
/// is refused.
#[test]
fn no_proof_of_a_false_equation() {
    let mut world = World::new();
    let shown = World::new();
    world.refuses(|env| bag(env, &shown, shown.truth(true)));

    let family = bag(&mut world.env, &shown, Term::var(1)).expect("at its own parameters");
    let nat = former(world.nat);
    let [falsehood, truth] = [false, true].map(|value| world.truth(value));
    let goal = world.equal(falsehood.clone(), truth.clone());
    let at = |value: &Term| apply(former(family), [value.clone(), nat.clone()]);
    let matched = at(&falsehood);
    let motive = Term::Ascript(
        Box::new(Term::lam(matched.clone(), goal.clone())),
        Box::new(Term::pi(matched.clone(), Term::omega(Level::zero()))),
    );
    let induction = |bag: Term| Term::Elim {
        fam: family,
        level_args: vec![],
        params: vec![falsehood.clone(), nat.clone()],
        motive: Box::new(motive.clone()),
        methods: vec![
            Term::lam(goal.clone(), Term::var(0)),
            Term::lam(goal.clone(), Term::lam(nat.clone(), Term::var(1))),
            Term::lam(matched.clone(), Term::lam(goal.clone(), Term::var(0))),
        ],
        indices: vec![],
        scrut: Box::new(bag),
    };
    let accepts = |term: &Term, ty: &Term| check(&world.env, &Context::new(), term, ty).is_ok();
    let step = Term::lam(matched.clone(), induction(Term::var(0)));
    assert!(accepts(&step, &Term::pi(matched.clone(), goal.clone())));

    let refl = Term::Refl(Box::new(truth.clone()));
    let end = [truth.clone(), nat.clone(), refl];
    let end = apply(world.constructor(family, 0), end);
    assert!(accepts(&end, &at(&truth)));
    let joined = [falsehood.clone(), nat.clone(), end];
    let joined = apply(world.constructor(family, 2), joined);
    assert!(!accepts(&joined, &matched));
    assert!(!accepts(&induction(joined), &goal));
}
