//! KERNEL-METHOD-TYPES-ARE-WELL-FORMED: the type that the kernel builds for an arm of a
//! match is a type (`spec/10-kernel/14-inductive.md` §3, §3.1 and §3.2).
//!
//! The kernel does not check the types that it builds. Here each family is asked once,
//! with variables for its levels, its parameters, the motive and the level of the motive.
//! The type of an arm at a use is an instance of the one asked here.
//!
//! There are three answers. The type is well formed; or the kernel builds none, and then
//! refuses every match on the family; or it is anything else, which is always red.
//!
//! **Promise class:** durable invariants. No row pins a message. Where a row expects that
//! nothing is built it is a transition sentinel: it turns red when the kernel learns to
//! build that type, which then has to be well formed.
//!
//! **MEASURED:** `infer` accepts the type of every method of every family of the prelude,
//! and of the families below, for a motive in `Type` and one in `Ω`; the `All` families
//! that the kernel generates for them are asked too. **CLAIMED:** no family that the kernel
//! admits has an ill-formed method type. **GAP:** a form stands alone or inside one other,
//! not deeper. NOT SHOWN, because nothing is built: a family under a `λ`, and the
//! constructor of an `All` family whose host holds itself there inside another family
//! (§3.2 has no `All` of an `All`).

use ken_elaborator::ElabEnv;
use ken_kernel::inductive::method_type_in;
use ken_kernel::subst::shift;
use ken_kernel::{
    declare_inductive, infer, AllSupportSort, Context, CtorSpec, GlobalEnv, GlobalId,
    InductiveSpec, KernelError, KernelResult, Level, LevelVar, Term,
};

const U: LevelVar = LevelVar(0);
const V: LevelVar = LevelVar(1);
/// The level of the motive. No family has it.
const MOTIVE: LevelVar = LevelVar(u32::MAX);

fn ty0() -> Term {
    Term::ty(Level::zero())
}

fn former(id: GlobalId) -> Term {
    Term::indformer(id, vec![])
}

fn apply(head: Term, arguments: impl IntoIterator<Item = Term>) -> Term {
    arguments.into_iter().fold(head, Term::app)
}

/// `count` variables, the last of which stands under `under` binders.
fn variables(count: usize, under: usize) -> impl Iterator<Item = Term> {
    (0..count).rev().map(move |i| Term::var(under + i))
}

#[derive(Debug, PartialEq)]
enum Answer {
    WellFormed,
    NotBuilt,
    Refused(String),
}

/// What the kernel says about the type of the method for constructor `at` of `family`, in a
/// match on a value at variables. The motive is a variable too, and its values lie in `sort`.
fn method_type(env: &GlobalEnv, family: GlobalId, at: usize, sort: &Term) -> Answer {
    let declared = env.inductive(family).expect("a family");
    let (params, indices) = (declared.params.len(), declared.indices.len());
    let levels = declared.level_params.iter().copied().map(Level::Var);
    let levels: Vec<Level> = levels.collect();
    let matched = Term::indformer(family, levels.clone());
    let matched = apply(
        matched,
        variables(params, indices).chain(variables(indices, 0)),
    );
    let motive = Term::pi(matched, sort.clone());
    let motive = declared
        .indices
        .iter()
        .rfold(motive, |to, index| Term::pi(index.clone(), to));

    let mut ctx = Context::new();
    ctx.extend_tel(&declared.params);
    infer(env, &ctx, &motive).expect("the type of a motive");
    ctx.push(motive);
    let own: Vec<Term> = variables(params, 1).collect();
    match method_type_in(env, &ctx, declared, at, &Term::var(0), &own, &levels) {
        Err(KernelError::PositivityViolation(_)) => Answer::NotBuilt,
        Err(error) => Answer::Refused(error.to_string()),
        Ok(method) => match infer(env, &ctx, &method) {
            Ok(Term::Type(_) | Term::Omega(_)) => Answer::WellFormed,
            Ok(other) => Answer::Refused(format!("a type in {other:?}")),
            Err(error) => Answer::Refused(error.to_string()),
        },
    }
}

/// A family that a `data` declaration declares, or an `All` family generated for it. A
/// constructor of an `All` family has the number of the host's constructor it is about.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Of {
    Declared,
    Generated,
}
use Of::{Declared, Generated};

/// Asks for every method type of `family` and of the `All` families generated for it. The
/// kernel builds none for the constructors in `not_built`; each other one is well formed.
/// Returns how many were asked.
#[track_caller]
fn are_well_formed(
    env: &GlobalEnv,
    name: &str,
    family: GlobalId,
    not_built: &[(Of, usize)],
) -> usize {
    let (mut asked, mut wrong) = (0, vec![]);
    for &id in [family].iter().chain(env.all_supports_for(family)) {
        let of = if id == family { Declared } else { Generated };
        for at in 0..env.inductive(id).expect("a family").constructors.len() {
            let level = Level::Var(MOTIVE);
            for sort in [Term::ty(level.clone()), Term::omega(level)] {
                let expected = if not_built.contains(&(of, at)) {
                    Answer::NotBuilt
                } else {
                    Answer::WellFormed
                };
                let answer = method_type(env, id, at, &sort);
                asked += 1;
                if answer != expected {
                    wrong.push((of, at, sort, answer));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{name}: {wrong:#?}");
    asked
}

fn declare(
    env: &mut GlobalEnv,
    level_params: &[LevelVar],
    params: Vec<Term>,
    indices: Vec<Term>,
    constructors: impl FnOnce(GlobalId) -> Vec<CtorSpec>,
) -> KernelResult<GlobalId> {
    let own = level_params.iter().copied().map(Level::Var);
    let level = own.reduce(Level::max).unwrap_or(Level::zero());
    declare_inductive(env, |id| InductiveSpec {
        level_params: level_params.to_vec(),
        params,
        indices,
        level,
        constructors: constructors(id),
    })
}

fn constructor(args: Vec<Term>, target_indices: Vec<Term>) -> CtorSpec {
    CtorSpec {
        args,
        target_indices,
    }
}

/// Families that hold values of another type, at any level.
struct Holders {
    bool_: GlobalId,
    nat: GlobalId,
    /// `data List (a : Type u) = Nil | Cons a (List a)`
    list: GlobalId,
    /// `data Vec (a : Type u) : Nat → Type u`
    vec: GlobalId,
    /// `data Two (a : Type u) (b : Type v) = MkTwo a b`
    two: GlobalId,
    /// `data Rose (a : Type u) = Node a (Nat → Rose a) (List (Rose a))`
    rose: GlobalId,
    zero: Term,
    successor: Term,
    truth: Term,
}

impl Holders {
    fn declare() -> (GlobalEnv, Self) {
        let elab = ElabEnv::new().expect("the prelude");
        let [bool_, nat] = ["Bool", "Nat"].map(|name| elab.globals[name]);
        let mut env = elab.env;
        let [zero, successor] = [0, 1].map(|at| constructor_of(&env, nat, at));
        let truth = constructor_of(&env, bool_, 0);
        let own = vec![Level::Var(U)];
        let a = || vec![Term::ty(Level::Var(U))];
        let list = declare(&mut env, &[U], a(), vec![], |list| {
            let rest = Term::app(Term::indformer(list, own.clone()), Term::var(1));
            vec![
                constructor(vec![], vec![]),
                constructor(vec![Term::var(0), rest], vec![]),
            ]
        })
        .expect("List");
        let vec = declare(&mut env, &[U], a(), vec![former(nat)], |vec| {
            let rest = [Term::var(2), Term::var(1)];
            let rest = apply(Term::indformer(vec, own.clone()), rest);
            let one_more = Term::app(successor.clone(), Term::var(2));
            vec![
                constructor(vec![], vec![zero.clone()]),
                constructor(vec![former(nat), Term::var(1), rest], vec![one_more]),
            ]
        })
        .expect("Vec");
        let b = Term::ty(Level::Var(V));
        let two = declare(&mut env, &[U, V], vec![a().remove(0), b], vec![], |_| {
            vec![constructor(vec![Term::var(1), Term::var(1)], vec![])]
        })
        .expect("Two");
        let rose = declare(&mut env, &[U], a(), vec![], |rose| {
            let at_a = |family| Term::app(Term::indformer(family, own.clone()), Term::var(2));
            let branches = Term::pi(former(nat), at_a(rose));
            let below = Term::app(Term::indformer(list, own.clone()), at_a(rose));
            vec![constructor(vec![Term::var(0), branches, below], vec![])]
        })
        .expect("Rose");
        let holders = Self {
            bool_,
            nat,
            list,
            vec,
            two,
            rose,
            zero,
            successor,
            truth,
        };
        (env, holders)
    }

    fn nat(&self) -> Term {
        former(self.nat)
    }
}

fn constructor_of(env: &GlobalEnv, family: GlobalId, at: usize) -> Term {
    Term::constructor(env.inductive(family).unwrap().constructors[at].id, vec![])
}

/// The family that is declared, as it stands under a number of binders, and its level.
struct Occurrence<'a> {
    under: &'a dyn Fn(usize) -> Term,
    level: Level,
}

/// A constructor argument that holds the occurrence, itself under a number of binders.
type Form = fn(&Holders, &Occurrence, usize) -> Term;

/// Whether the family stands inside another family.
#[derive(Clone, Copy, PartialEq)]
enum Place {
    Outside,
    Inside,
}
use Place::{Inside, Outside};

fn held(holder: GlobalId, d: &Occurrence, under: usize) -> Term {
    Term::app(
        Term::indformer(holder, vec![d.level.clone()]),
        (d.under)(under),
    )
}

fn two(h: &Holders, first: (Level, Term), second: (Level, Term)) -> Term {
    let two = Term::indformer(h.two, vec![first.0, second.0]);
    apply(two, [first.1, second.1])
}

/// The forms in which strict positivity admits the family (`14-inductive.md` §2.1, §8).
const FORMS: [(&str, Place, Form); 10] = [
    ("a field", Outside, |_, d, k| (d.under)(k)),
    ("a function's result", Outside, |h, d, k| {
        Term::pi(h.nat(), (d.under)(k + 1))
    }),
    ("the first of a pair", Outside, |h, d, k| {
        Term::sigma((d.under)(k), h.nat())
    }),
    ("the second of a pair", Outside, |h, d, k| {
        Term::sigma(h.nat(), (d.under)(k + 1))
    }),
    ("both of a pair", Outside, |_, d, k| {
        Term::sigma((d.under)(k), (d.under)(k + 1))
    }),
    ("in a list", Inside, |h, d, k| held(h.list, d, k)),
    ("in a vector", Inside, |h, d, k| {
        Term::app(held(h.vec, d, k), h.zero.clone())
    }),
    ("in one parameter of two", Inside, |h, d, k| {
        two(h, (Level::zero(), h.nat()), (d.level.clone(), (d.under)(k)))
    }),
    ("in both parameters of two", Inside, |h, d, k| {
        let both = || (d.level.clone(), (d.under)(k));
        two(h, both(), both())
    }),
    ("in a rose tree", Inside, |h, d, k| held(h.rose, d, k)),
];

/// A constructor argument that holds the family in one form, or in one form inside another.
struct Argument {
    name: String,
    outer: Form,
    inner: Option<Form>,
    place: Place,
}

impl Argument {
    /// Each form alone, and each inside each.
    fn each() -> Vec<Self> {
        let mut each = vec![];
        for (name, place, outer) in FORMS {
            each.push(Self {
                name: name.into(),
                outer,
                inner: None,
                place,
            });
            for (inner_name, inner_place, inner) in FORMS {
                let outside = place == Outside && inner_place == Outside;
                each.push(Self {
                    name: format!("{name}, {inner_name}"),
                    outer,
                    inner: Some(inner),
                    place: if outside { Outside } else { Inside },
                });
            }
        }
        each
    }

    fn holding(&self, h: &Holders, d: &Occurrence) -> Term {
        let Some(inner) = self.inner else {
            return (self.outer)(h, d, 0);
        };
        let under = &|k| inner(h, d, k);
        let level = d.level.clone();
        (self.outer)(h, &Occurrence { under, level }, 0)
    }

    /// What is not built when constructor `at` holds this argument: an `All` family has no
    /// `All` of its own to hold itself in.
    fn not_built(&self, at: usize) -> Vec<(Of, usize)> {
        match self.place {
            Outside => vec![],
            Inside => vec![(Generated, at)],
        }
    }
}

/// Every family of the prelude, and nothing there is left unbuilt.
#[test]
fn of_the_prelude() {
    let elab = ElabEnv::new().expect("the prelude");
    let env = &elab.env;
    let ids = env.declarations().iter().map(|declared| declared.id());
    let families = ids.filter(|&id| env.inductive(id).is_some() && !env.is_terminal_support(id));
    let families: Vec<GlobalId> = families.collect();
    for name in ["Bool", "Nat", "List"] {
        assert!(families.contains(&elab.globals[name]), "{name}");
    }
    let asked = families
        .iter()
        .map(|&family| are_well_formed(env, "the prelude", family, &[]));
    println!("{} method types", asked.sum::<usize>());
}

/// `data D = End | More …D…`
#[test]
fn of_a_family_without_parameters() {
    let (mut env, h) = Holders::declare();
    for argument in Argument::each() {
        let family = declare(&mut env, &[], vec![], vec![], |family| {
            let under = &|_| former(family);
            let level = Level::zero();
            let more = argument.holding(&h, &Occurrence { under, level });
            vec![constructor(vec![], vec![]), constructor(vec![more], vec![])]
        });
        are_well_formed(&env, &argument.name, family.expect(&argument.name), &[]);
    }
}

/// `data D (b : Bool) (a : Type) : Nat → Type`, with a constructor `End a : D b a Zero` and
/// one `More (n : Nat) (…D b a n…) (D b a n) : D b a (Suc n)`, which has two hypotheses.
/// With `True` for `b` in the first of them the kernel refuses it. If it did not, its method types
/// would have to be types too.
#[test]
fn of_a_family_with_parameters_and_an_index() {
    let (mut env, h) = Holders::declare();
    for argument in Argument::each() {
        for own in [true, false] {
            let params = vec![former(h.bool_), ty0()];
            let family = declare(&mut env, &[], params, vec![h.nat()], |family| {
                let at = |b, k| apply(former(family), [b, Term::var(k + 1), Term::var(k)]);
                let under = &|k: usize| match own {
                    true => at(Term::var(k + 2), k),
                    false => at(h.truth.clone(), k),
                };
                let level = Level::zero();
                let more = argument.holding(&h, &Occurrence { under, level });
                let one_more = Term::app(h.successor.clone(), Term::var(2));
                vec![
                    constructor(vec![Term::var(0)], vec![h.zero.clone()]),
                    constructor(vec![h.nat(), more, at(Term::var(3), 1)], vec![one_more]),
                ]
            });
            let name = format!("{}, own parameters: {own}", argument.name);
            match family {
                Ok(family) => {
                    are_well_formed(&env, &name, family, &argument.not_built(1));
                }
                Err(refusal) => assert!(!own, "{name}: {refusal}"),
            }
        }
    }
}

/// `data D (a : Type u) (b : Type v) : Type (max u v)`, with `End a b` and `More …D a b…`.
#[test]
fn of_a_family_at_two_levels() {
    let (mut env, h) = Holders::declare();
    let [u, v] = [U, V].map(Level::Var);
    for argument in Argument::each() {
        let params = [u.clone(), v.clone()].map(Term::ty).to_vec();
        let family = declare(&mut env, &[U, V], params, vec![], |family| {
            let at_own = Term::indformer(family, vec![u.clone(), v.clone()]);
            let under = &|k: usize| apply(at_own.clone(), [Term::var(k + 1), Term::var(k)]);
            let level = u.clone().max(v.clone());
            let more = argument.holding(&h, &Occurrence { under, level });
            vec![
                constructor(vec![Term::var(1), Term::var(1)], vec![]),
                constructor(vec![more], vec![]),
            ]
        });
        let family = family.expect(&argument.name);
        are_well_formed(&env, &argument.name, family, &argument.not_built(1));
    }
}

/// `data D : Nat → Type` at an index that the argument itself binds: `(n : Nat) → D n` and
/// `(n : Nat) × D n`, alone and in a list.
#[test]
fn at_an_index_that_is_bound_beside_the_family() {
    let (mut env, h) = Holders::declare();
    let binders: [(&str, fn(Term, Term) -> Term); 2] =
        [("a function", Term::pi), ("a pair", Term::sigma)];
    for (name, bind) in binders {
        for in_a_list in [false, true] {
            let family = declare(&mut env, &[], vec![], vec![h.nat()], |family| {
                let bound = bind(h.nat(), Term::app(former(family), Term::var(0)));
                let list = Term::indformer(h.list, vec![Level::zero()]);
                let more = if in_a_list {
                    Term::app(list, bound)
                } else {
                    bound
                };
                vec![
                    constructor(vec![], vec![h.zero.clone()]),
                    constructor(vec![h.nat(), more], vec![Term::var(1)]),
                ]
            });
            are_well_formed(&env, name, family.expect(name), &[]);
        }
    }
}

/// `data On (f : Type → Type) = MkOn (f Nat)` in `data D a = End | Held (a → Nat) (On (λ_.
/// D a))`. The kernel admits `D` and builds no method type for `Held`.
#[test]
fn under_a_lambda_nothing_is_built() {
    let (mut env, h) = Holders::declare();
    let on = declare(&mut env, &[], vec![Term::pi(ty0(), ty0())], vec![], |_| {
        vec![constructor(vec![Term::app(Term::var(0), h.nat())], vec![])]
    })
    .expect("On");
    let family = declare(&mut env, &[], vec![ty0()], vec![], |family| {
        let held = Term::lam(ty0(), Term::app(former(family), Term::var(2)));
        let negative = Term::pi(Term::var(0), h.nat());
        let held = vec![negative, Term::app(former(on), held)];
        vec![constructor(vec![], vec![]), constructor(held, vec![])]
    })
    .expect("a family under a λ");
    are_well_formed(&env, "On", on, &[]);
    are_well_formed(&env, "under a λ", family, &[(Declared, 1)]);
}

/// Where the kernel builds no method type it refuses the match. The match is on an `All` of
/// `data D a = More (D a)` and of `data D a = More (List (D a))`, and all but the field of
/// `More` is made in the same way:
///
/// ```text
/// (a : Type) (P : a → Type) (d : D a) (e : All_D a P d) ⊢ match e { More f p ↦ Zero }
/// ```
#[test]
fn a_match_without_a_method_type_is_refused() {
    let (mut env, h) = Holders::declare();
    let mut answer = |held: fn(&Holders, Term) -> Term| {
        let host = declare(&mut env, &[], vec![ty0()], vec![], |host| {
            let own = Term::app(former(host), Term::var(0));
            vec![constructor(vec![held(&h, own)], vec![])]
        })
        .expect("a host");
        let all = env.all_support(host, 0, AllSupportSort::Type);
        let all = all.expect("the All family of the host");
        let declared = env.inductive(all).unwrap();
        let level_args: Vec<Level> = declared
            .level_params
            .iter()
            .copied()
            .map(Level::Var)
            .collect();
        let all_at =
            |arguments: Vec<Term>| apply(Term::indformer(all, level_args.clone()), arguments);
        let mut ctx = Context::new();
        ctx.extend_tel(&declared.params);
        ctx.extend_tel(&declared.indices);
        ctx.push(all_at([2, 1, 0].map(Term::var).to_vec()));
        // Under `d` and `e` the motive binds a `d` and an `e` of its own.
        let index = shift(&declared.indices[0], 2, 0);
        let value = all_at([4, 3, 0].map(Term::var).to_vec());
        let motive = Term::Ascript(
            Box::new(Term::lam(index.clone(), Term::lam(value.clone(), h.nat()))),
            Box::new(Term::pi(index, Term::pi(value, ty0()))),
        );
        let fields = declared.constructors[0].args.iter().enumerate();
        let fields = fields
            .map(|(at, field)| shift(field, 2, at))
            .chain([h.nat()]);
        let fields: Vec<Term> = fields.collect();
        let method = fields
            .into_iter()
            .rfold(h.zero.clone(), |body, field| Term::lam(field, body));
        let matched = Term::Elim {
            fam: all,
            level_args: level_args.clone(),
            params: variables(2, 2).collect(),
            motive: Box::new(motive),
            methods: vec![method],
            indices: vec![Term::var(1)],
            scrut: Box::new(Term::var(0)),
        };
        infer(&env, &ctx, &matched)
    };
    let own = answer(|_, own| own);
    assert!(own.is_ok(), "{own:?}");
    let in_a_list = |h: &Holders, own| Term::app(Term::indformer(h.list, vec![Level::zero()]), own);
    let nested = answer(in_a_list);
    assert!(
        matches!(nested, Err(KernelError::PositivityViolation(_))),
        "{nested:?}"
    );
}
