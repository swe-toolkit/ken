//! A match binds the fields of its arm in one step, and what the evaluator has
//! worked out about a body or an arm is found again by its place.

use super::*;
use ken_elaborator::ElabEnv;
use ken_kernel::{declare_def, declare_inductive, CtorSpec, InductiveSpec};

/// A type `W{n}` of `n` numbers, its value `w{n}` that holds 1 to `n`, and a
/// function `taken{n}` that takes it apart and answers the last field.
fn wide(env: &mut ElabEnv, n: usize) {
    let fields = |of: &dyn Fn(usize) -> String| (1..=n).map(of).collect::<Vec<_>>().join(" ");
    let (types, numbers) = (fields(&|_| "Int".into()), fields(&|i| i.to_string()));
    let names = fields(&|i| format!("a{i}"));
    for source in [
        format!("data W{n} = MkW{n} {types}"),
        format!("const w{n} : W{n} = MkW{n} {numbers}"),
        format!("fn taken{n} (w : W{n}) : Int = match w {{ MkW{n} {names} |-> a{n} }}"),
    ] {
        env.elaborate_decl(&source)
            .unwrap_or_else(|error| panic!("{source}: {error:?}"));
    }
}

/// Promise class: durable invariant. MEASURED: the terms entered by a match on a
/// value of 1, 8 and 32 fields that has been evaluated before, with one body.
/// CLAIMED: a match enters its arm in one step, whatever the number of fields.
/// THE GAP: the step copies the fields, which this does not count.
#[test]
fn a_match_enters_an_arm_of_any_width_in_one_step() {
    let mut env = ElabEnv::new().expect("prelude");
    let steps = [1, 8, 32].map(|n| {
        wide(&mut env, n);
        let value = Term::const_(env.globals[&format!("w{n}")], vec![]);
        let taken = Term::const_(env.globals[&format!("taken{n}")], vec![]);
        let mut store = EvalStore::for_prelude(&env.prelude_env);
        with_program_scope(&env.env, &mut store, |store| {
            eval(&[], &value, &env.env, store);
            let (answer, steps) = store.eval_counting_steps(&Term::app(taken, value), &env.env);
            assert_eq!(answer, EvalVal::from(n as i128));
            steps
        })
    });
    assert_eq!(steps[1..], [steps[0]; 2], "1, 8 and 32 fields");
}

/// Promise class: durable invariant. MEASURED: how often a body is looked up by its
/// content while a function of two parameters takes a value of 32 fields apart for
/// each element of a list, at 4, 8 and 12 elements; each call makes one closure.
/// CLAIMED: each place in a program's text is looked up by content once, not once
/// for each time it is reached. THE GAP: the methods that a recursion through a
/// function-valued field copies are not of this kind.
#[test]
fn a_body_is_looked_up_by_content_once_for_its_place() {
    let mut env = ElabEnv::new().expect("prelude");
    wide(&mut env, 32);
    let names = (1..=32)
        .map(|i| format!("a{i}"))
        .collect::<Vec<_>>()
        .join(" ");
    let sum = format!(
        "fn sum (so_far : Int) (ws : List W32) : Int = match ws {{ Nil |-> so_far ; Cons w rest \
         |-> match w {{ MkW32 {names} |-> sum (add_int so_far (add_int a1 a32)) rest }} }}"
    );
    env.elaborate_decl(&sum).expect("sum");
    let lookups = [4, 8, 12].map(|n| {
        let list = (0..n).fold("Nil W32".to_owned(), |rest, _| {
            format!("Cons W32 w32 ({rest})")
        });
        let id = env
            .elaborate_decl(&format!("const sum{n} : Int = sum 0 ({list})"))
            .expect("sum of a list");
        let mut store = EvalStore::for_prelude(&env.prelude_env);
        let sum = eval(&[], &Term::const_(id, vec![]), &env.env, &mut store);
        assert_eq!(sum, EvalVal::from(33 * n as i128));
        store.content_lookups
    });
    assert_eq!(lookups[1..], [lookups[0]; 2], "4, 8 and 12 elements");
}

/// Promise class: durable invariant. MEASURED: the id of a term after another one
/// has taken its place in memory, under a root that the store does not hold; and
/// the lookups by content for a term under a root that it holds. CLAIMED: two
/// bodies never get one id, and a held body is found by its address. THE GAP: the
/// place is reused by hand; the evaluator's own roots are in the other rows.
#[test]
fn an_address_stands_for_a_body_only_inside_one_that_the_store_holds() {
    let mut store = EvalStore::without_checked_nat();
    let mut root = Rc::new(Term::var(0));
    let first = store.share_code_in(Some(&root), &root);
    *Rc::get_mut(&mut root).expect("nobody else holds it") = Term::var(1);
    let second = store.share_code_in(Some(&root), &root);
    assert_eq!(
        (&*first.0, &*second.0),
        (&Term::var(0), &Term::var(1)),
        "another term at the same address"
    );
    assert_ne!(first.1, second.1);

    let inner = Term::app(Term::var(3), Term::var(4));
    let (held, id) = store.own_code(Rc::new(Term::lam(Term::var(2), inner.clone())));
    let Term::Lam(_, body) = &*held else {
        unreachable!()
    };
    let found = store.share_code_in(Some(&held), body);
    assert_eq!(*found.0, inner);
    let before = store.content_lookups;
    assert_eq!(store.share_code(&held).1, id);
    assert_eq!(store.share_code_in(Some(&held), body), found);
    assert_eq!(store.content_lookups, before, "both are found by address");
}

fn plain(constructors: Vec<Vec<Term>>) -> InductiveSpec {
    let constructors = constructors.into_iter().map(|args| CtorSpec {
        args,
        target_indices: vec![],
    });
    InductiveSpec {
        level_params: vec![],
        params: vec![],
        indices: vec![],
        level: Level::zero(),
        constructors: constructors.collect(),
    }
}

fn motive(family: GlobalId, answer: Term) -> Term {
    let family = Term::indformer(family, vec![]);
    Term::Ascript(
        Box::new(Term::lam(family.clone(), answer)),
        Box::new(Term::pi(family, Term::Type(Level::zero()))),
    )
}

/// `λ (x : family). match x { methods }`.
fn fold(family: GlobalId, answer: Term, methods: Vec<Term>) -> Term {
    Term::lam(
        Term::indformer(family, vec![]),
        Term::Elim {
            fam: family,
            level_args: vec![],
            params: vec![],
            motive: Box::new(motive(family, answer)),
            methods,
            indices: vec![],
            scrut: Box::new(Term::var(0)),
        },
    )
}

/// One of two sets of declarations with the same ids. The field of `two`'s second
/// constructor is a `bit` in the one and recursive in the other, so the function
/// `(id, "λx y. y")` has a field and no recursive result, or both.
struct Twin {
    env: GlobalEnv,
    function: GlobalId,
    argument: Term,
    /// What the answer still has to be applied to.
    rest: Option<EvalVal>,
    answer: GlobalId,
}

fn twin(recursive: bool) -> Twin {
    let mut env = GlobalEnv::new();
    let bit = declare_inductive(&mut env, |_| plain(vec![vec![], vec![]])).expect("bit");
    let ty = |id| Term::indformer(id, vec![]);
    let two = declare_inductive(&mut env, |two| {
        plain(vec![vec![], vec![ty(if recursive { two } else { bit })]])
    })
    .expect("two");
    let made = |env: &GlobalEnv, id, k: usize| env.inductive(id).unwrap().constructors[k].id;
    let ctor = |id| Term::constructor(id, vec![]);
    let (no, yes) = (made(&env, bit, 0), made(&env, bit, 1));
    let (stop, more) = (made(&env, two, 0), made(&env, two, 1));
    let sort = || Term::Type(Level::zero());
    let mut named = |ty: Term, body: Term| {
        let id = declare_def(&mut env, vec![], ty, body).expect("a definition");
        Term::const_(id, vec![])
    };
    let field = named(sort(), ty(if recursive { two } else { bit }));
    let bits = Term::pi(ty(bit), ty(bit));
    let answer = named(sort(), if recursive { ty(bit) } else { bits });
    let at_stop = if recursive {
        ctor(yes)
    } else {
        Term::lam(ty(bit), ctor(no))
    };
    let at_stop = named(answer.clone(), at_stop);
    // `y` is the recursive result, or the argument of the function answered.
    let at_more = Term::lam(field, Term::lam(ty(bit), Term::var(0)));
    let function = named(
        Term::pi(ty(two), answer.clone()),
        fold(two, answer, vec![at_stop, at_more]),
    );
    let Term::Const { id: function, .. } = function else {
        unreachable!()
    };
    let argument = Term::app(ctor(more), ctor(if recursive { stop } else { yes }));
    Twin {
        env,
        function,
        argument,
        rest: (!recursive).then(|| ordinary_ctor(no, vec![])),
        answer: if recursive { yes } else { no },
    }
}

impl Twin {
    /// The function's answer, and where its body is held.
    fn run(&self, store: &mut EvalStore) -> (EvalVal, *const Term) {
        let Some(Decl::Transparent { body, ty, .. }) = self.env.lookup(self.function) else {
            unreachable!()
        };
        let call = Term::app(Term::const_(self.function, vec![]), self.argument.clone());
        let mut value = eval(&[], &call, &self.env, store);
        if let Some(rest) = &self.rest {
            value = apply(value, rest.clone(), &self.env, store);
        }
        let body = erased_transparent_body(self.function, body, ty, &self.env, store);
        (value, Rc::as_ptr(&store.share_code(&body).0))
    }

    fn check(&self, store: &mut EvalStore, name: &str) -> *const Term {
        let (value, place) = self.run(store);
        assert_eq!(value, ordinary_ctor(self.answer, vec![]), "{name}");
        place
    }
}

/// Promise class: durable invariant. MEASURED: one function of two sets of
/// declarations, whose bodies are equal and held at one address, in one store: each
/// answer, in both orders, one scope after the other and inside the other's scope.
/// CLAIMED: what is known about an arm is used only for the declarations it was
/// worked out for. THE GAP: one pair of declarations, which differ in one field.
#[test]
fn an_arm_worked_out_for_other_declarations_is_not_used() {
    let twins = [twin(false), twin(true)];
    for (first, second) in [(0, 1), (1, 0)] {
        let (first, second) = (&twins[first], &twins[second]);
        let mut store = EvalStore::without_checked_nat();
        let places = [first, second, first].map(|twin| {
            with_program_scope(&twin.env, &mut store, |store| {
                twin.check(store, "a scope of its own")
            })
        });
        assert_eq!(places[1..], [places[0]; 2], "one body for both");

        let mut store = EvalStore::without_checked_nat();
        with_program_scope(&first.env, &mut store, |store| {
            for twin in [first, second, first] {
                twin.check(store, "the first one's scope");
            }
        });
    }
}

/// `Num = Zero | Suc Num`, and `Tree = Leaf Num | Node Num Tree Tree`.
struct Trees {
    env: GlobalEnv,
    num: GlobalId,
    zero: GlobalId,
    suc: GlobalId,
    tree: GlobalId,
    leaf: GlobalId,
    node: GlobalId,
}

impl Trees {
    fn new() -> Self {
        let mut env = GlobalEnv::new();
        let ty = |id| Term::indformer(id, vec![]);
        let num = declare_inductive(&mut env, |num| plain(vec![vec![], vec![ty(num)]]));
        let num = num.expect("Num");
        let tree = declare_inductive(&mut env, |tree| {
            plain(vec![vec![ty(num)], vec![ty(num), ty(tree), ty(tree)]])
        });
        let tree = tree.expect("Tree");
        let made = |id, k: usize| env.inductive(id).unwrap().constructors[k].id;
        let (zero, suc) = (made(num, 0), made(num, 1));
        let (leaf, node) = (made(tree, 0), made(tree, 1));
        Trees {
            env,
            num,
            zero,
            suc,
            tree,
            leaf,
            node,
        }
    }

    fn num(&self) -> Term {
        Term::indformer(self.num, vec![])
    }

    fn tree(&self) -> Term {
        Term::indformer(self.tree, vec![])
    }

    fn number(&self, n: usize) -> Term {
        (0..n).fold(Term::constructor(self.zero, vec![]), |term, _| {
            Term::app(Term::constructor(self.suc, vec![]), term)
        })
    }

    fn leaf(&self, n: Term) -> Term {
        Term::app(Term::constructor(self.leaf, vec![]), n)
    }

    fn node(&self, [n, left, right]: [Term; 3]) -> Term {
        [n, left, right]
            .into_iter()
            .fold(Term::constructor(self.node, vec![]), Term::app)
    }

    /// The types of what a `Node` method takes: number, left, right, and the
    /// recursive results of both.
    fn taken(&self) -> [Term; 5] {
        [
            self.num(),
            self.tree(),
            self.tree(),
            self.tree(),
            self.tree(),
        ]
    }

    /// A function that takes the last `n` of them.
    fn takes(&self, n: usize, body: Term) -> Term {
        let last = self.taken().into_iter().rev().take(n);
        last.fold(body, |body, ty| Term::lam(ty, body))
    }

    /// The type of [`Self::takes`].
    fn takes_type(&self, n: usize) -> Term {
        let last = self.taken().into_iter().rev().take(n);
        last.fold(self.tree(), |body, ty| Term::pi(ty, body))
    }

    fn shown(&self, value: &EvalVal) -> String {
        let EvalVal::Ctor { id, args } = value else {
            return format!("{value:?}");
        };
        let mut args = args.iter().map(|arg| self.shown(arg));
        let mut next = || args.next().expect("a field");
        match *id {
            id if id == self.zero => "0".to_owned(),
            id if id == self.suc => (next().parse::<usize>().unwrap() + 1).to_string(),
            id if id == self.leaf => format!("leaf {}", next()),
            _ => format!("({}, {}, {})", next(), next(), next()),
        }
    }
}

/// Promise class: durable invariant (`42 §3.3`).
///
/// MEASURED: one fold over a node of 1 with leaves of 2 and 5, whose leaves answer
/// one more, for each shape that a node's method can have: all its functions, fewer
/// than fields, none, and an ascribed one; with the recursive results read, not read,
/// and only one of the two read. Each runs as a term of its own, and twice as a named
/// function. CLAIMED: each field and each recursive result reaches its own place,
/// however many functions take them. THE GAP: the methods are the shapes that the
/// match compiler emits, and three that it does not.
#[test]
fn every_shape_of_a_method_gets_its_fields_and_results_in_their_places() {
    let mut f = Trees::new();
    let var = Term::var;
    // The number, left, right, and the results of left and right.
    let bodies = [
        ("neither", [4, 3, 2], "(1, leaf 2, leaf 5)"),
        ("neither, exchanged", [4, 2, 3], "(1, leaf 5, leaf 2)"),
        ("both", [4, 1, 0], "(1, leaf 3, leaf 6)"),
        ("the first", [4, 1, 2], "(1, leaf 3, leaf 5)"),
        ("the second", [4, 3, 0], "(1, leaf 2, leaf 6)"),
    ];
    for (results, places, expected) in bodies {
        let whole = f.takes(5, f.node(places.map(var)));
        let ty = f.takes_type(5);
        let named = declare_def(&mut f.env, vec![], ty.clone(), whole.clone()).expect("a name");
        let named = Term::const_(named, vec![]);
        // Under the number's own field and result, the rest is two further out.
        let deeper = f.node([var(6), var(places[1]), var(places[2])]);
        let nested = Term::lam(
            f.num(),
            Term::Elim {
                fam: f.num,
                level_args: vec![],
                params: vec![],
                motive: Box::new(motive(f.num, f.takes_type(4))),
                methods: vec![
                    f.takes(4, f.leaf(f.number(0))),
                    f.takes(4, deeper).under([f.num(), f.takes_type(4)]),
                ],
                indices: vec![],
                scrut: Box::new(var(0)),
            },
        );
        for (shape, method) in [
            ("all functions", whole.clone()),
            (
                "one function",
                Term::lam(f.num(), Term::app(named.clone(), var(0))),
            ),
            ("nested", nested),
            ("a name", named),
            ("ascribed", Term::Ascript(Box::new(whole), Box::new(ty))),
        ] {
            let suc = Term::app(Term::constructor(f.suc, vec![]), var(0));
            let at_leaf = Term::lam(f.num(), f.leaf(suc));
            let function = fold(f.tree, f.tree(), vec![at_leaf, method]);
            let ty = Term::pi(f.tree(), f.tree());
            let id = declare_def(&mut f.env, vec![], ty, function.clone()).expect("a fold");
            let argument = f.node([f.number(1), f.leaf(f.number(2)), f.leaf(f.number(5))]);
            let mut store = EvalStore::without_checked_nat();
            let mut run = |function: Term| {
                let call = Term::app(function, argument.clone());
                f.shown(&eval(&[], &call, &f.env, &mut store))
            };
            assert_eq!(run(function), expected, "{shape}, reads {results}");
            with_program_scope(&f.env, &mut store, |store| {
                for time in ["first", "second"] {
                    let call = Term::app(Term::const_(id, vec![]), argument.clone());
                    let value = f.shown(&eval(&[], &call, &f.env, store));
                    assert_eq!(value, expected, "{shape}, reads {results}, {time} time");
                }
            });
        }
    }
}

trait Under {
    /// The term as the body of functions of these types, outermost first.
    fn under<const N: usize>(self, types: [Term; N]) -> Term;
}

impl Under for Term {
    fn under<const N: usize>(self, types: [Term; N]) -> Term {
        types
            .into_iter()
            .rev()
            .fold(self, |body, ty| Term::lam(ty, body))
    }
}

/// Promise class: durable invariant (`42 §4`). MEASURED: a match on a node whose
/// left tree is unknown, with an arm that answers the right one and with one that
/// answers the left. CLAIMED: binding all fields at once reads none of them. THE
/// GAP: evaluation makes no node with an unknown field, so it is built by hand.
#[test]
fn an_unknown_field_counts_only_where_it_is_read() {
    let f = Trees::new();
    let leaf = ordinary_ctor(f.leaf, vec![ordinary_ctor(f.zero, vec![])]);
    let node = ordinary_ctor(
        f.node,
        vec![
            ordinary_ctor(f.zero, vec![]),
            EvalVal::Unknown,
            leaf.clone(),
        ],
    );
    for (place, answer) in [(2, leaf), (3, EvalVal::Unknown)] {
        let at_leaf = Term::lam(f.num(), f.leaf(Term::var(0)));
        let methods = vec![at_leaf, f.takes(5, Term::var(place))];
        let mut store = EvalStore::without_checked_nat();
        let function = eval(&[], &fold(f.tree, f.tree(), methods), &f.env, &mut store);
        assert_eq!(apply(function, node.clone(), &f.env, &mut store), answer);
    }
}
