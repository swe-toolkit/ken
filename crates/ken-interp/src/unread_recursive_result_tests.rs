//! RT-INTERP-NESTED-PATTERN-RECURSION-DOUBLES: an eliminator method's
//! recursive result is evaluated when the method reads it, and only then,
//! whatever shape the method has. A read is an evaluation of its variable, so
//! an arm that is not taken reads nothing (`42 §3.3`).
//!
//! Every row is a durable invariant. The first tests build methods by hand,
//! because no surface program reads a recursive result under a nested pattern.

use super::eval::{EvalStore, EvalVal};
use ken_elaborator::ElabEnv;
use ken_kernel::subst::shift;
use ken_kernel::{
    check, declare_def, declare_inductive, Context, CtorSpec, GlobalEnv, GlobalId, InductiveSpec,
    Level, Term,
};

struct Families {
    nat: GlobalId,
    zero: GlobalId,
    suc: GlobalId,
    tree: GlobalId,
    leaf: GlobalId,
    node: GlobalId,
}

/// `Nat`, and `Tree = Leaf Nat | Node Nat Tree Tree`.
fn families(env: &mut GlobalEnv) -> Families {
    let plain = |constructors| InductiveSpec {
        level_params: vec![],
        params: vec![],
        indices: vec![],
        level: Level::zero(),
        constructors,
    };
    let ctor = |args| CtorSpec {
        args,
        target_indices: vec![],
    };
    let ty = |id| Term::indformer(id, vec![]);
    let nat =
        declare_inductive(env, |nat| plain(vec![ctor(vec![]), ctor(vec![ty(nat)])])).expect("Nat");
    let tree = declare_inductive(env, |tree| {
        plain(vec![
            ctor(vec![ty(nat)]),
            ctor(vec![ty(nat), ty(tree), ty(tree)]),
        ])
    })
    .expect("Tree");
    let made = |id, k: usize| env.inductive(id).unwrap().constructors[k].id;
    Families {
        nat,
        zero: made(nat, 0),
        suc: made(nat, 1),
        tree,
        leaf: made(tree, 0),
        node: made(tree, 1),
    }
}

/// A motive that is `result` at every value of `family`.
fn motive(family: GlobalId, result: Term) -> Term {
    let family = Term::indformer(family, vec![]);
    Term::Ascript(
        Box::new(Term::lam(family.clone(), result)),
        Box::new(Term::pi(family, Term::Type(Level::zero()))),
    )
}

impl Families {
    fn number(&self, n: usize) -> Term {
        (0..n).fold(Term::constructor(self.zero, vec![]), |term, _| {
            Term::app(Term::constructor(self.suc, vec![]), term)
        })
    }

    fn value(&self, value: &EvalVal) -> usize {
        match value {
            EvalVal::Ctor { id, args } if *id == self.zero && args.is_empty() => 0,
            EvalVal::Ctor { id, args } if *id == self.suc => 1 + self.value(&args[0]),
            other => panic!("expected a Nat, found {other:?}"),
        }
    }

    /// `λ (left right : Tree) (from_left from_right : Nat). body`
    fn rest(&self, body: Term) -> Term {
        let (nat, tree) = (
            Term::indformer(self.nat, vec![]),
            Term::indformer(self.tree, vec![]),
        );
        Term::lam(
            tree.clone(),
            Term::lam(tree, Term::lam(nat.clone(), Term::lam(nat, body))),
        )
    }

    /// The type of [`Self::rest`].
    fn rest_type(&self) -> Term {
        let (nat, tree) = (
            Term::indformer(self.nat, vec![]),
            Term::indformer(self.tree, vec![]),
        );
        Term::pi(
            tree.clone(),
            Term::pi(tree, Term::pi(nat.clone(), Term::pi(nat.clone(), nat))),
        )
    }

    /// A `Node` method that stops at an eliminator over the node's number. The
    /// `Suc` arm has a field and a recursive result of its own.
    fn nested(&self, zero_arm: Term, suc_arm: Term) -> Term {
        let nat = Term::indformer(self.nat, vec![]);
        Term::lam(
            nat.clone(),
            Term::Elim {
                fam: self.nat,
                level_args: vec![],
                params: vec![],
                motive: Box::new(motive(self.nat, self.rest_type())),
                methods: vec![
                    self.rest(zero_arm),
                    Term::lam(nat, Term::lam(self.rest_type(), self.rest(suc_arm))),
                ],
                indices: vec![],
                scrut: Box::new(Term::var(0)),
            },
        )
    }
}

/// MEASURED: the value of one fold over a node whose leaves hold 2 and 5, and
/// how often the leaf method runs. CLAIMED: a recursive result reaches the
/// method that reads it, and no other recursive result is evaluated. GAP: the
/// methods are the shapes the match compiler emits and one it does not.
#[test]
fn a_method_gets_the_recursive_results_it_reads_and_no_others() {
    let mut env = GlobalEnv::new();
    let f = families(&mut env);
    let nat = || Term::indformer(f.nat, vec![]);
    let (from_left, from_right) = (|| Term::var(1), || Term::var(0));
    let nothing = || f.number(0);

    // A function applied to a component and then to the rest, as a tuple or
    // record sub-pattern compiles.
    let applied = |body: Term| {
        let function = Term::Ascript(
            Box::new(Term::lam(nat(), f.rest(body))),
            Box::new(Term::pi(nat(), f.rest_type())),
        );
        Term::lam(nat(), Term::app(function, Term::var(0)))
    };
    let typed = |function: Term| {
        let ty = Term::pi(nat(), nat());
        Term::Ascript(Box::new(function), Box::new(ty))
    };
    let ignore = || typed(Term::lam(nat(), f.number(0)));
    // `(λu. (λ_. u) read) read`: the variable is read twice.
    let apply_twice = |read: Term| {
        let again = Term::app(typed(Term::lam(nat(), Term::var(1))), shift(&read, 1, 0));
        Term::app(typed(Term::lam(nat(), again)), read)
    };
    let method_type = Term::pi(nat(), f.rest_type());
    let named = declare_def(
        &mut env,
        vec![],
        method_type,
        Term::lam(nat(), f.rest(nothing())),
    )
    .expect("a method with a name");

    // (method, the node's number, the fold's value, leaf methods run). A leaf
    // folds to one more than it holds: 3 on the left and 6 on the right.
    let rows = [
        ("flat, left", Term::lam(nat(), f.rest(from_left())), 1, 3, 1),
        (
            "flat, neither",
            Term::lam(nat(), f.rest(nothing())),
            1,
            0,
            0,
        ),
        ("nested, left", f.nested(from_left(), from_left()), 1, 3, 1),
        (
            "nested, right",
            f.nested(from_right(), from_right()),
            1,
            6,
            1,
        ),
        ("nested, neither", f.nested(nothing(), nothing()), 1, 0, 0),
        // Only the arm that is not taken reads it.
        (
            "nested, other arm",
            f.nested(nothing(), from_left()),
            0,
            0,
            0,
        ),
        // Read twice, and evaluated once.
        (
            "flat, left twice",
            Term::lam(nat(), f.rest(apply_twice(from_left()))),
            1,
            3,
            1,
        ),
        // A `let` reads what it binds, and an argument is evaluated.
        (
            "flat, left in an unread let",
            Term::lam(
                nat(),
                f.rest(Term::Let {
                    ty: Box::new(nat()),
                    val: Box::new(from_left()),
                    body: Box::new(nothing()),
                }),
            ),
            1,
            0,
            1,
        ),
        (
            "flat, left as an unread argument",
            Term::lam(nat(), f.rest(Term::app(ignore(), from_left()))),
            1,
            0,
            1,
        ),
        // A function that is never called reads nothing.
        (
            "flat, left in a function that is not called",
            Term::lam(
                nat(),
                f.rest(Term::Let {
                    ty: Box::new(Term::pi(nat(), nat())),
                    val: Box::new(Term::lam(nat(), Term::var(2))),
                    body: Box::new(nothing()),
                }),
            ),
            1,
            0,
            0,
        ),
        // Only the arm with a recursive result of its own reads it.
        (
            "nested, left in suc",
            f.nested(nothing(), from_left()),
            1,
            3,
            1,
        ),
        (
            "nested, right in suc",
            f.nested(nothing(), from_right()),
            1,
            6,
            1,
        ),
        ("applied, left", applied(from_left()), 1, 3, 1),
        ("applied, right", applied(from_right()), 1, 6, 1),
        ("applied, neither", applied(nothing()), 1, 0, 0),
        // A method that is a name is a function too, and reads neither.
        ("named", Term::const_(named, vec![]), 1, 0, 0),
    ];
    // Unlike any other term here, since entries are counted by its structure.
    let leaf_method = Term::lam(
        nat(),
        Term::app(Term::constructor(f.suc, vec![]), Term::var(0)),
    );
    for (name, method, number, value, leaves) in rows {
        let leaf = |n| Term::app(Term::constructor(f.leaf, vec![]), f.number(n));
        let node = [f.number(number), leaf(2), leaf(5)]
            .into_iter()
            .fold(Term::constructor(f.node, vec![]), Term::app);
        let fold = Term::Elim {
            fam: f.tree,
            level_args: vec![],
            params: vec![],
            motive: Box::new(motive(f.tree, nat())),
            methods: vec![leaf_method.clone(), method],
            indices: vec![],
            scrut: Box::new(node),
        };
        check(&env, &Context::new(), &fold, &nat())
            .unwrap_or_else(|error| panic!("{name}: {error:?}"));
        let mut store = EvalStore::without_checked_nat();
        let (result, runs) = store.eval_counting_entries(&fold, &leaf_method, &env);
        assert_eq!((f.value(&result), runs), (value, leaves), "{name}");
    }
}

/// MEASURED: what the value of a fold holds that answers a type: `Nat` at zero, and at
/// each successor the functions from `Nat` to the type of the level below. CLAIMED: a
/// type that names a recursive result holds its answer, because types are compared by
/// what they hold. GAP: one shape of type.
#[test]
fn a_type_holds_the_answer_of_a_recursive_result() {
    let mut env = GlobalEnv::new();
    let f = families(&mut env);
    let nat = || Term::indformer(f.nat, vec![]);
    let small = || Term::Type(Level::zero());
    let motive = Term::Ascript(
        Box::new(Term::lam(nat(), small())),
        Box::new(Term::pi(nat(), Term::Type(Level::zero().suc()))),
    );
    // `λ (n : Nat) (below : Type). Nat → below`
    let suc = Term::lam(nat(), Term::lam(small(), Term::pi(nat(), Term::var(1))));
    let fold = Term::Elim {
        fam: f.nat,
        level_args: vec![],
        params: vec![],
        motive: Box::new(motive),
        methods: vec![nat(), suc],
        indices: vec![],
        scrut: Box::new(f.number(2)),
    };
    check(&env, &Context::new(), &fold, &small()).expect("a fold that answers a type");
    let mut store = EvalStore::without_checked_nat();
    let (mut ty, _) = store.eval_counting_entries(&fold, &small(), &env);
    for level in 0..2 {
        let EvalVal::PiTy { env: held, .. } = &ty else {
            panic!("level {level}: expected a function type, found {ty:?}");
        };
        let below = held.last().expect("the type of the level below").clone();
        assert!(
            !matches!(below, EvalVal::Deferred(_)),
            "level {level}: {held:?}"
        );
        ty = below;
    }
    assert_eq!(ty, EvalVal::IndFormerVal { id: f.nat });
}

/// Each function looks for a key no element has, so it visits every element. No
/// tuple, record or literal pattern is here: the termination checker refuses a
/// recursive call under one.
const LOOKUPS: [(&str, &str); 5] = [
    ("flat", "fn flat (want : Int) (xs : List Entry) : Int = match xs { Nil |-> 0 ; Cons p rest |-> match p { MkEntry key value |-> match eq_int key want { True |-> value ; False |-> flat want rest } } }"),
    ("nested", "fn nested (want : Int) (xs : List Entry) : Int = match xs { Nil |-> 0 ; Cons (MkEntry key value) rest |-> match eq_int key want { True |-> value ; False |-> nested want rest } }"),
    ("twice_nested", "fn twice_nested (want : Int) (xs : List Boxed) : Int = match xs { Nil |-> 0 ; Cons (MkBoxed (MkEntry key value) extra) rest |-> match eq_int key want { True |-> value ; False |-> twice_nested want rest } }"),
    ("two_elements", "fn two_elements (want : Int) (xs : List Entry) : Int = match xs { Nil |-> 0 ; Cons a Nil |-> 0 ; Cons (MkEntry key value) (Cons (MkEntry other last) rest) |-> match eq_int key want { True |-> value ; False |-> two_elements want rest } }"),
    ("tree", "fn tree (want : Int) (t : Tree) : Int = match t { Leaf |-> 0 ; Node left (MkEntry key value) right |-> match eq_int key want { True |-> value ; False |-> tree want right } }"),
];

/// The structure each lookup searches, `n` elements deep.
fn searched(name: &str) -> (&'static str, &'static str) {
    match name {
        "twice_nested" => ("List Boxed", "Cons Boxed (MkBoxed (MkEntry 1 2) 3)"),
        "tree" => ("Tree", "Node Leaf (MkEntry 1 2)"),
        _ => ("List Entry", "Cons Entry (MkEntry 1 2)"),
    }
}

/// MEASURED: how many terms a lookup evaluates at 4, 8 and 12 elements.
/// CLAIMED: each element costs the same, whatever pattern matches it. GAP: the
/// count leaves out the check that decides whether a result is read, which
/// runs at every match.
#[test]
fn each_element_costs_the_same_under_every_pattern() {
    let mut env = ElabEnv::new().expect("prelude");
    for declaration in [
        "data Entry = MkEntry Int Int",
        "data Boxed = MkBoxed Entry Int",
        "data Tree = Leaf | Node Tree Entry Tree",
    ] {
        env.elaborate_decl(declaration).expect(declaration);
    }
    for (name, source) in LOOKUPS {
        env.elaborate_decl(source)
            .unwrap_or_else(|error| panic!("{name}: {error:?}"));
        let (ty, element) = searched(name);
        let empty = match ty.strip_prefix("List ") {
            Some(of) => format!("Nil {of}"),
            None => "Leaf".to_owned(),
        };
        let steps = [4, 8, 12].map(|n| {
            let elements = (0..n).fold(empty.clone(), |rest, _| format!("{element} ({rest})"));
            let id = env
                .elaborate_decl(&format!("const {name}_{n} : Int = {name} 9 ({elements})"))
                .unwrap_or_else(|error| panic!("{name} {n}: {error:?}"));
            let mut store = EvalStore::for_prelude(&env.prelude_env);
            let (value, steps) = store.eval_counting_steps(&Term::const_(id, vec![]), &env.env);
            assert_eq!(value, EvalVal::from(0i128), "{name} {n}");
            steps
        });
        assert_eq!(
            steps[2] - steps[1],
            steps[1] - steps[0],
            "{name}: {steps:?} terms at 4, 8 and 12 elements"
        );
    }
}
