//! RT-INTERP-STUCK-MATCH-IN-AN-EQUATION-SIDE (Architect AC-0
//! `evt_1enpttt42a729`): in a type, a match on a value that is no constructor
//! keeps its branches, the matched value and the captured values that the
//! branches mention.

use ken_elaborator::ElabEnv;
use ken_kernel::{check, declare_def, env::Context, Level};

use super::*;

/// `over` and `more` are two numbers that no evaluation computes, since their
/// sums are out of range. Outside a type they are no fault, as a division by
/// zero would be.
const DECLARATIONS: [&str; 24] = [
    "data At : Int → Type where { MkAt : (k : Int) → At k }",
    "fn sum (n : Int) : Int = int8_to_int (add_int8 (int_to_int8_raw n) (int_to_int8_raw 100))",
    "const sum_again : Int → Int = sum",
    "const over : Int = sum 100",
    "const more : Int = sum 101",
    "const uni : Int = 1",
    "fn pick (k : Int) : Int = match eq_int k 3 { True ↦ 1; False ↦ 2 }",
    "fn choose (k : Int) : Int = pick k",
    "fn written_again (j : Int) : Int = match eq_int j 3 { True ↦ 1; False ↦ 2 }",
    "fn other_branch (k : Int) : Int = match eq_int k 3 { True ↦ 1; False ↦ 4 }",
    "fn named_branch (k : Int) : Int = match eq_int k 3 { True ↦ uni; False ↦ 2 }",
    "fn hold (c : Int) (k : Int) : Int = match eq_int k 3 { True ↦ c; False ↦ 2 }",
    "fn hold_unread (c : Int) (k : Int) : Int = pick k",
    "data Box = MkBox Int",
    "fn boxed (k : Int) : Box = match eq_int k 3 { True ↦ MkBox 1; False ↦ MkBox 2 }",
    "fn beside_field (c : Int) (k : Int) : Int = match boxed k { MkBox _ ↦ c }",
    "fn field_alone (c : Int) (k : Int) : Int = match boxed k { MkBox n ↦ n }",
    "fn call (f : Int → Int) (k : Int) : Int = match eq_int k 3 { True ↦ f 1; False ↦ 2 }",
    "fn count (n : Nat) (k : Int) : Int = \
       match n { Zero ↦ k; Suc m ↦ match eq_int (count m k) 3 { True ↦ 1; False ↦ 2 } }",
    "fn step (k : Int) : Int → Int = match eq_int k 3 { True ↦ λj. j; False ↦ λj. add_int j 1 }",
    "fn both (k : Int) : (a : Int) × Int = match eq_int k 3 { True ↦ (1, 2); False ↦ (3, 4) }",
    "fn tagged (k : Int) (x : Nat) : Nat = match eq_int k 1 { True ↦ x; False ↦ Zero }",
    "fn related (k : Int) (x : Nat) (y : Nat) : Prop = Equal Nat (tagged k x) (tagged k y)",
    "fn related_by (f : Int → Int) (x : Nat) (y : Nat) : Prop = \
       Equal Nat (tagged (f 1) x) (tagged (f 1) y)",
];

fn elaborated() -> ElabEnv {
    let mut elab = ElabEnv::new().expect("checked prelude");
    for declaration in DECLARATIONS {
        elab.elaborate_decl(declaration)
            .unwrap_or_else(|error| panic!("{declaration}: {error:?}"));
    }
    elab
}

/// A checked number written in Ken.
fn number(elab: &mut ElabEnv, text: &str) -> Term {
    let name = format!("number_{}", elab.globals.len());
    elab.elaborate_decl(&format!("const {name} : Int = {text}"))
        .unwrap_or_else(|error| panic!("{text}: {error:?}"));
    Term::const_(elab.globals[&name], vec![])
}

/// Promise class: durable invariant (`42 §3.2`).
///
/// MEASURED: pairs of numbers whose evaluation in a type meets a match on
/// `over` or `more`, whether the two agree, and whether a cast between two types
/// indexed by them moves its value. CLAIMED: they agree exactly
/// where the branches are the same and the matched value, and each captured
/// value that a branch mentions, agree; a primitive keeps such a match as it
/// keeps any operand. THE GAP: branches that differ in text but unfold to one
/// number are refused (`named_branch`), which takes the kernel's conversion to
/// see; so is a branch that mentions a captured function, since function values
/// are never compared (`42 §1`).
#[test]
fn two_stuck_matches_agree_branch_by_branch_and_value_by_value() {
    let mut elab = elaborated();
    let mut store = EvalStore::for_prelude(&elab.prelude_env);
    for (a, b, equal) in [
        ("pick over", "pick over", true),
        ("pick over", "choose over", true),
        ("pick over", "written_again over", true),
        ("pick over", "other_branch over", false),
        ("pick over", "named_branch over", false),
        ("pick over", "pick more", false),
        ("hold 1 over", "hold 1 over", true),
        ("hold 1 over", "hold 5 over", false),
        ("hold_unread 1 over", "hold_unread 5 over", true),
        ("hold over over", "hold more over", false),
        ("beside_field 1 over", "beside_field 1 over", true),
        ("beside_field 1 over", "beside_field 5 over", false),
        ("field_alone 1 over", "field_alone 5 over", true),
        ("hold (pick more) over", "hold (choose more) over", true),
        (
            "hold (pick more) over",
            "hold (other_branch more) over",
            false,
        ),
        ("pick (pick over)", "choose (choose over)", true),
        ("pick (pick over)", "pick (other_branch over)", false),
        ("pick (pick over)", "pick over", false),
        ("count 5 over", "count 5 over", true),
        ("count 5 over", "count 4 over", false),
        ("call sum over", "call sum over", false),
        ("add_int (pick over) 1", "add_int (choose over) 1", true),
        ("add_int 1 (pick over)", "add_int 1 (choose over)", true),
        ("add_int (pick over) 1", "add_int 1 (pick over)", false),
        (
            "add_int (pick over) 1",
            "add_int (other_branch over) 1",
            false,
        ),
        ("add_int (pick over) 1", "add_int (pick over) 2", false),
        ("eq_int_of (pick over)", "eq_int_of (choose over)", true),
    ] {
        let mut terms = Vec::new();
        let [x, y] = [a, b].map(|side| {
            let side = side
                .replace("count 5", "count (Suc (Suc (Suc (Suc (Suc Zero)))))")
                .replace("count 4", "count (Suc (Suc (Suc (Suc Zero))))")
                .replace("eq_int_of", "pick");
            let term = number(&mut elab, &side);
            let value = eval_type(&[], &term, &elab.env, &mut store);
            assert!(is_kept_stuck(&value), "{side}: {value:?}");
            let outside = eval(&[], &term, &elab.env, &mut store);
            assert_eq!(outside, EvalVal::Neutral, "{side}");
            terms.push(term);
            value
        });
        assert_eq!(eq_type_eq(&x, &y), equal, "{a}, {b}");
        assert_eq!(eq_type_eq(&y, &x), equal, "{b}, {a}");
        let [x, y] = [0, 1].map(|i| terms[i].clone());
        let [from, to] = [&x, &y]
            .map(|index| Term::app(Term::indformer(elab.globals["At"], vec![]), index.clone()));
        let made = Term::app(Term::constructor(elab.globals["MkAt"], vec![]), x);
        let moved = cast_along(&mut elab, made, from, to);
        let is_moved = matches!(moved, EvalVal::Ctor { .. });
        assert_eq!(is_moved, equal, "{a}, {b}: {moved:?}");
    }
}

/// Promise class: durable invariant. MEASURED: a match on a stuck operation that
/// is handed to it, in a type and in a value. CLAIMED: only a type keeps a stuck
/// match, whatever the matched value is. THE GAP: no evaluation of a program hands
/// a stuck operation to a value; the row does it by hand.
#[test]
fn only_a_type_keeps_a_stuck_match() {
    let mut elab = elaborated();
    elab.elaborate_decl("fn flip (b : Bool) : Int = match b { True ↦ 1; False ↦ 2 }")
        .unwrap();
    let mut store = EvalStore::for_prelude(&elab.prelude_env);
    let flip = Term::const_(elab.globals["flip"], vec![]);
    let flip = eval(&[], &flip, &elab.env, &mut store);
    let stuck = EvalVal::StuckPrim {
        id: elab.globals["eq_int"],
        args: Fields::new(vec![EvalVal::Int(1), EvalVal::Int(2)]),
    };
    let in_value = apply(flip.clone(), stuck.clone(), &elab.env, &mut store);
    assert_eq!(in_value, EvalVal::Neutral);
    store.in_type = true;
    let in_type = apply(flip, stuck, &elab.env, &mut store);
    assert!(is_kept_stuck(&in_type), "{in_type:?}");
}

/// Promise class: durable invariant (`42 §3.2`). MEASURED: matches with the same
/// two branches on one stuck operation that is handed to them, over two types of
/// two constructors each and over one type under two names. CLAIMED: the type that
/// is matched on belongs to a stuck match, beside its branches and values. THE GAP:
/// in checked terms one value has one type, so there the matched values differ
/// already; the row hands the operation over without a check.
#[test]
fn stuck_matches_over_two_types_do_not_agree() {
    let mut elab = elaborated();
    for declaration in [
        "data Side = Left | Right",
        "fn of_bool (b : Bool) : Int = match b { True ↦ 1; False ↦ 2 }",
        "fn of_bool_again (b : Bool) : Int = match b { True ↦ 1; False ↦ 2 }",
        "fn of_side (s : Side) : Int = match s { Left ↦ 1; Right ↦ 2 }",
    ] {
        elab.elaborate_decl(declaration)
            .unwrap_or_else(|error| panic!("{declaration}: {error:?}"));
    }
    let mut store = EvalStore::for_prelude(&elab.prelude_env);
    let stuck = EvalVal::StuckPrim {
        id: elab.globals["eq_int"],
        args: Fields::new(vec![EvalVal::Int(1), EvalVal::Int(2)]),
    };
    let [of_bool, again, of_side] = ["of_bool", "of_bool_again", "of_side"].map(|name| {
        let function = Term::const_(elab.globals[name], vec![]);
        let function = eval(&[], &function, &elab.env, &mut store);
        store.in_type = true;
        apply(function, stuck.clone(), &elab.env, &mut store)
    });
    let kept = |value: &EvalVal| match value {
        EvalVal::StuckMatch { methods, parts, .. } => (methods.to_vec(), parts.to_vec()),
        other => panic!("{other:?}"),
    };
    assert_eq!(kept(&of_bool), kept(&of_side), "all but the type");
    assert!(eq_type_eq(&of_bool, &again));
    assert!(!eq_type_eq(&of_bool, &of_side));
    assert!(!eq_type_eq(&of_side, &of_bool));
}

/// Promise class: durable invariant (`42 §3.2`). MEASURED: a stuck match inside
/// another value, against one that differs in the matched type, in one branch, in
/// the number of branches, in one part or in the number of parts, and against an
/// equal one made apart. CLAIMED: the equality of values and the agreement of types
/// each look at all five. THE GAP: the matches are made by hand, and evaluation
/// makes none whose equal branches come with another number of parts.
#[test]
fn a_stuck_match_inside_a_value_is_compared_in_everything_it_keeps() {
    let holding = |fam: u32, branches: &[usize], parts: &[i64]| EvalVal::Ctor {
        id: GlobalId(1),
        args: Fields::new(vec![EvalVal::StuckMatch {
            fam: GlobalId(fam),
            methods: branches.iter().map(|n| Rc::new(Term::var(*n))).collect(),
            parts: Fields::new(parts.iter().map(|n| EvalVal::Int(*n)).collect()),
        }]),
    };
    let one = holding(4, &[0, 1], &[7, 8]);
    for (other, equal, difference) in [
        (holding(4, &[0, 1], &[7, 8]), true, "none"),
        (holding(5, &[0, 1], &[7, 8]), false, "the matched type"),
        (holding(4, &[0, 2], &[7, 8]), false, "a branch"),
        (holding(4, &[0], &[7, 8]), false, "the number of branches"),
        (holding(4, &[0, 1], &[7, 9]), false, "a part"),
        (holding(4, &[0, 1], &[7]), false, "the number of parts"),
    ] {
        assert_eq!(one == other, equal, "{difference}");
        assert_eq!(other == one, equal, "{difference}, the other way");
        assert_eq!(
            values_agree(&one, &other, false),
            equal,
            "in a type: {difference}"
        );
        assert_eq!(
            values_agree(&other, &one, false),
            equal,
            "in a type: {difference}"
        );
    }
}

/// Promise class: transition sentinel. It retires when a stuck match keeps an
/// argument or a projection that follows it. MEASURED and CLAIMED: today both
/// lose the match, and so agree with nothing. THE GAP: `42 §3.1` allows more.
#[test]
fn an_applied_or_projected_stuck_match_is_not_kept_yet() {
    let mut elab = elaborated();
    let mut store = EvalStore::for_prelude(&elab.prelude_env);
    for side in ["step over 1", "(both over).1", "(both over).2"] {
        let term = number(&mut elab, side);
        let value = eval_type(&[], &term, &elab.env, &mut store);
        assert_eq!(value, EvalVal::Neutral, "{side}");
        assert!(!eq_type_eq(&value, &value), "{side}");
    }
}

/// Promise class: durable invariant. MEASURED: entries to the body of the first
/// of 13 constants, where each later one matches on the one before and names it
/// in a branch too, and pairs compared for the last against itself under another
/// name. CLAIMED: neither grows with the number of ways through the chain, which
/// doubles at each step. THE GAP: one shape of chain.
#[test]
fn a_chain_of_stuck_matches_is_evaluated_and_compared_in_linear_work() {
    let mut elab = elaborated();
    elab.elaborate_decl("const m0 : Int = pick over").unwrap();
    for step in 1..=12 {
        let before = step - 1;
        elab.elaborate_decl(&format!(
            "const m{step} : Int = \
               match eq_int m{before} 3 {{ True ↦ m{before}; False ↦ add_int m{before} 1 }}"
        ))
        .unwrap();
        elab.elaborate_decl(&format!("const same{step} : Int = m{step}"))
            .unwrap();
    }
    let constant = |name: &str| Term::const_(elab.globals[name], vec![]);
    let (_, _, first) = match elab.env.lookup(elab.globals["m0"]) {
        Some(Decl::Transparent { id, ty, body, .. }) => (id, ty, body.clone()),
        other => panic!("m0 has no body: {other:?}"),
    };
    let mut store = EvalStore::for_prelude(&elab.prelude_env);
    let last = constant("m12");
    let (value, entries) =
        store.counting_entries(&first, |store| eval_type(&[], &last, &elab.env, store));
    assert_eq!(entries, 1);
    assert!(is_kept_stuck(&value), "{value:?}");
    let pairs = [4, 8, 12].map(|step| {
        let [x, y] = ["m", "same"].map(|name| {
            let mut store = EvalStore::for_prelude(&elab.prelude_env);
            let term = constant(&format!("{name}{step}"));
            eval_type(&[], &term, &elab.env, &mut store)
        });
        COMPARED.with(|count| count.set(0));
        assert!(eq_type_eq(&x, &y), "{step}");
        COMPARED.with(|count| count.get())
    });
    assert_eq!(pairs[2] - pairs[1], pairs[1] - pairs[0], "{pairs:?}");
}

/// `value`, of type `a`, cast to `b` along a postulated equation, with its
/// proofs erased as in a program.
fn cast_along(elab: &mut ElabEnv, value: Term, a: Term, b: Term) -> EvalVal {
    let types = Term::Eq(
        Box::new(Term::Type(Level::zero())),
        Box::new(a.clone()),
        Box::new(b.clone()),
    );
    let name = format!("equation_{}", elab.globals.len());
    let equation = elab
        .declare_postulate_raw(&name, types)
        .expect("a postulated equation");
    let cast = Term::Cast(
        Box::new(a),
        Box::new(b.clone()),
        Box::new(Term::const_(equation, vec![])),
        Box::new(value),
    );
    ken_kernel::check(&elab.env, &Context::new(), &cast, &b).expect("a checked cast");
    let mut store = EvalStore::for_prelude(&elab.prelude_env);
    eval_checked(&cast, &b, &elab.env, &mut store).expect("its proofs can be erased")
}

/// The class of zero, cast between two quotients of `Nat`.
fn class_along(elab: &mut ElabEnv, a: Term, b: Term) -> EvalVal {
    let zero = Term::constructor(elab.prelude_env.zero_id, vec![]);
    let class = Term::Ascript(
        Box::new(Term::QuotClass(Box::new(zero))),
        Box::new(a.clone()),
    );
    cast_along(elab, class, a, b)
}

/// `λk. Nat / relation k`, where the equivalence is postulated.
fn quotients_by(elab: &mut ElabEnv, relation: &str, argument: &Term) -> GlobalId {
    let nat = Term::indformer(elab.prelude_env.nat_id, vec![]);
    let related = Term::app(Term::const_(elab.globals[relation], vec![]), Term::var(0));
    let equivalent = Term::pi(
        argument.clone(),
        check::quotient_equivalence_type(&nat, &related),
    );
    let proof = elab
        .declare_postulate_raw(&format!("{relation}_equivalent"), equivalent)
        .expect("a postulated equivalence");
    let quotient = Term::Quot(
        Box::new(nat),
        Box::new(related),
        Box::new(Term::app(Term::const_(proof, vec![]), Term::var(0))),
    );
    declare_def(
        &mut elab.env,
        vec![],
        Term::pi(argument.clone(), Term::Type(Level::zero())),
        Term::lam(argument.clone(), quotient),
    )
    .expect("a family of quotients")
}

/// Promise class: durable invariant (`42 §1`, `§3.2`).
///
/// MEASURED: whether a cast along a postulated equation moves a class between
/// two quotients of `Nat` whose relations captured the two numbers of each row,
/// or are postulates. CLAIMED: a quotient is compared as a pair type is, by the
/// text of its relation and the captured values that it mentions, and a value
/// that lost its content agrees with nothing. THE GAP: core terms, since no
/// source form makes a quotient. Two refusals are stricter than equality needs:
/// a relation that is a bare postulate, or that captured a function (`42 §1`),
/// agrees with itself only where the two types are written the same.
#[test]
fn a_class_moves_only_between_quotients_whose_relations_agree() {
    let mut elab = elaborated();
    let nat = Term::indformer(elab.prelude_env.nat_id, vec![]);
    let int = Term::const_(elab.globals["Int"], vec![]);
    for name in ["some", "other"] {
        elab.declare_postulate_raw(name, int.clone())
            .expect("a number without a value");
    }
    let family = quotients_by(&mut elab, "related", &int);
    let by_function = quotients_by(&mut elab, "related_by", &Term::pi(int.clone(), int.clone()));
    let mut wrong = Vec::new();
    for (a, b, moves) in [
        ("1", "1", true),
        ("1", "2", false),
        ("over", "over", true),
        ("over", "more", false),
        ("pick over", "choose over", true),
        ("pick over", "other_branch over", false),
        ("pick over", "pick more", false),
        ("step over 1", "step more 1", false),
        ("some", "other", false),
    ] {
        let [x, y] = [a, b].map(|side| {
            let side = match side {
                "some" | "other" => Term::const_(elab.globals[side], vec![]),
                _ => number(&mut elab, side),
            };
            Term::app(Term::const_(family, vec![]), side)
        });
        let value = class_along(&mut elab, x, y);
        if matches!(value, EvalVal::Ctor { .. }) != moves {
            wrong.push((a, b, value));
        }
    }
    // `first` and `second` are postulates, and `first_again` is `first`.
    let relation = Term::pi(
        nat.clone(),
        Term::pi(nat.clone(), Term::Omega(Level::zero())),
    );
    let [first, second] = ["first", "second"].map(|name| {
        elab.declare_postulate_raw(name, relation.clone())
            .expect("a postulated relation")
    });
    let first_again = declare_def(&mut elab.env, vec![], relation, Term::const_(first, vec![]))
        .expect("a second name");
    let mut quotient = |related: GlobalId| {
        let related = Term::const_(related, vec![]);
        let name = format!("equivalent_{}", elab.globals.len());
        let equivalent = check::quotient_equivalence_type(&nat, &related);
        let proof = elab
            .declare_postulate_raw(&name, equivalent)
            .expect("a postulated equivalence");
        Term::Quot(
            Box::new(nat.clone()),
            Box::new(related),
            Box::new(Term::const_(proof, vec![])),
        )
    };
    let [first, second, first_again] = [first, second, first_again].map(&mut quotient);
    let [of_sum, of_sum_again] = ["sum", "sum_again"].map(|name| {
        let function = Term::const_(elab.globals[name], vec![]);
        Term::app(Term::const_(by_function, vec![]), function)
    });
    for (what, a, b, moves) in [
        ("two postulates", &first, &second, false),
        ("a postulate, written the same", &first, &first, true),
        ("a postulate under two names", &first, &first_again, false),
        ("a function, written the same", &of_sum, &of_sum, true),
        ("a function under two names", &of_sum, &of_sum_again, false),
    ] {
        let value = class_along(&mut elab, a.clone(), b.clone());
        if matches!(value, EvalVal::Ctor { .. }) != moves {
            wrong.push((what, what, value));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}
