//! An obligation posed after a `let` keeps that `let`'s value where its closed
//! goal cannot type without it (`22-obligations.md` §3, the `let` item).
//! Sources are inline, so no row reads a repository file.
//!
//! Residual, refused: `let o : Type = a in y / z` for a parameter `a : Type`.
//! The goal is closed over the universe of `a` before the `let` has fixed it;
//! `a : Type 0` is accepted.
//!
//! Residual, accepted with an open obligation that has a proof: a certificate
//! found only by knowing a `let` value, as for `n : I = 5` returned at
//! `{ r : Int | Equal Int r 5 }` after `I : Type 0 = Int`.
//!
//! Promise class of every row: durable invariant.

use ken_elaborator::extract::{v2_extract, ObligationTriple};
use ken_elaborator::{ElabEnv, ElabError, ElabResult};
use ken_kernel::{KernelError, Term};

const DECLS: &str = "data W (A : Type) (a : A) : Type where { MkW : W A a }
data Tag (n : Nat) : Type where { MkTag : Tag n }
fn needs_five (a : Int) : Int requires Equal Int a 5 = a
fn takes_five (a : { r : Int | Equal Int r 5 }) : Int = 0";

fn env() -> ElabEnv {
    let mut env = ElabEnv::new().expect("prelude");
    env.elaborate_file(DECLS).expect("shared declarations");
    env
}

fn accepted(env: &mut ElabEnv, source: &str) -> ElabResult {
    env.elaborate_decl_v1(source)
        .unwrap_or_else(|error| panic!("{source}: {error:?}"))
}

fn assert_refused(env: &mut ElabEnv, source: &str) {
    match env.elaborate_decl_v1(source) {
        Err(ElabError::KernelRejected { .. }) => {}
        Err(error) => panic!("{source}: {error:?}"),
        Ok(_) => panic!("accepted: {source}"),
    }
}

fn goals(result: &ElabResult) -> Vec<ObligationTriple> {
    v2_extract(result).obligations
}

/// Each obligation as a reader and a proof see it: its proposition, how many
/// binders it is under, and whether its hole is open.
fn reported(env: &ElabEnv, result: &ElabResult) -> Vec<(Term, usize, bool)> {
    goals(result)
        .into_iter()
        .map(|goal| (goal.phi, goal.context.len(), env.is_open_hole(goal.hole_id)))
        .collect()
}

/// `source` with `@` as `written`, declared as `name`.
fn variant(source: &str, name: &str, written: &str) -> String {
    source
        .replacen("fn f ", &format!("fn {name} "), 1)
        .replace('@', written)
}

/// AC-1 and AC-2. MEASURED: at each site that poses an obligation, and for
/// each kind of `let` value a later type can need, the program that names the
/// value reports the same propositions, binder counts and open holes as the
/// program that writes it out, and is refused when the value is wrong.
/// CLAIMED: a goal is closed with the values it needs, wherever it is posed.
/// THE GAP: a hypothesis may differ from the twin's, with the value where the
/// twin has the name; the rows below measure hypotheses through certificates.
#[test]
fn an_obligation_after_a_let_is_that_of_the_written_out_program() {
    // The named value is `@`; `wrong` changes the value it is bound to.
    const TYPE: (&str, &str) = ("o : Type = Bool", "o : Type = Nat");
    let sites = [
        ("(a : Int) (b : Int) : Int", "a / b"),
        ("(a : Int) (b : Int) : Int", "a % b"),
        ("(a : Int64) (b : Int64) : Int64", "a + b"),
        ("(a : Int) : Int", "needs_five a"),
        ("(a : Int) : Int ensures Equal Int result 5", "a"),
        ("(a : Int) : { r : Int | Equal Int r 5 }", "a"),
        ("(a : Int) : Int", "takes_five a"),
        (
            "(a : Int) : Int",
            "let c : { r : Int | Equal Int r 5 } = a in 0",
        ),
        ("(a : Int) (b : Int) : Int → Int", "λz. a / b"),
        (
            "(a : Int) (b : Int) : Int",
            "match x { True ↦ a / b; False ↦ 0 }",
        ),
        ("(a : Int) (b : Int) : Int", "if x then a / b else 0"),
        ("(a : Int) (b : Int) : Int", "let c : Int = a / b in c"),
    ]
    .map(|(signature, body)| {
        (
            format!("fn f (x : Bool) {signature} =\n  let o : Type = Bool; p : @ = x in {body}"),
            ("o", "Bool"),
            TYPE,
        )
    });
    let values = [
        // Only the value of `o` shows that the type of `p` is a proposition, so
        // it gives the goal no equation of `p`.
        (
            "fn f (x : Bool) (y : Bool) (h : Equal Bool x y) (a : Int) (b : Int) : Int =\n  \
             let o : Type = Bool; p : Equal @ x y = h in a / b",
            ("o", "Bool"),
            TYPE,
        ),
        (
            "fn f (x : Bool) (y : Bool) (q : W Bool x) (a : Int) (b : Int) : Int =\n  \
             let z : Bool = x; r : W Bool @ = q in a / b",
            ("z", "x"),
            ("z : Bool = x", "z : Bool = y"),
        ),
        (
            "fn f (m : Nat) (q : Tag (Suc m)) (a : Int) (b : Int) : Int =\n  \
             let n : Nat = Suc m; r : Tag @ = q in a / b",
            ("n", "(Suc m)"),
            ("n : Nat = Suc m", "n : Nat = m"),
        ),
        // Only the value of `o` shows that the type of `t` is a `Type`, so only
        // it gives the goal the equation of `t`.
        (
            "fn f (x : Bool) (q : W Bool x) (a : Int) (b : Int) : Int =\n  \
             let o : Type = Bool; t : W @ x = q in a / b",
            ("o", "Bool"),
            TYPE,
        ),
        // The value of `o2` is itself a `let`-bound name: both are needed.
        (
            "fn f (x : Bool) (a : Int) (b : Int) : Int =\n  \
             let o : Type = Bool; o2 : Type = o; p : @ = x in a / b",
            ("o2", "Bool"),
            TYPE,
        ),
    ]
    .map(|(source, written, wrong)| (source.to_string(), written, wrong));
    let mut env = env();
    for (index, (source, (name, value), (right, wrong))) in
        sites.into_iter().chain(values).enumerate()
    {
        let named = variant(&source, &format!("named_{index}"), name);
        let twin = accepted(&mut env, &variant(&source, &format!("twin_{index}"), value));
        let result = accepted(&mut env, &named);
        assert!(
            !result.obligations.is_empty(),
            "poses no obligation: {named}"
        );
        assert_eq!(reported(&env, &result), reported(&env, &twin), "{named}");
        assert!(named.contains(right), "{named}");
        assert_refused(
            &mut env,
            &variant(&source, &format!("wrong_{index}"), name).replacen(right, wrong, 1),
        );
    }
}

/// AC-3. MEASURED: where `n` is 5 the goal `Equal Int n 5` types only with the
/// value of `o`, and its hole is closed by a certificate; where `n` is 4 the
/// hole stays open. A certificate that uses a premise also closes its hole.
/// CLAIMED: a goal filled with a `let` value still accepts the certificate
/// found for it. THE GAP: the prover's verdict is not read here.
#[test]
fn a_goal_that_needs_a_let_value_is_discharged() {
    let mut env = env();
    for (source, open) in [
        (
            "fn by_equation (x : Bool) : { r : Int | Equal Int r 5 } =\n  \
             let o : Type = Bool; p : o = x; n : Int = 5 in n",
            false,
        ),
        (
            "fn not_by_equation (x : Bool) : { r : Int | Equal Int r 5 } =\n  \
             let o : Type = Bool; p : o = x; n : Int = 4 in n",
            true,
        ),
        (
            "fn by_premise (x : Bool) (a : Int) (y : Int) (h : Equal Int a y)\n  \
             : { r : Int | Equal Int r y } = let o : Type = Bool; p : o = x in a",
            false,
        ),
    ] {
        let result = accepted(&mut env, source);
        let open_holes: Vec<bool> = reported(&env, &result)
            .into_iter()
            .map(|goal| goal.2)
            .collect();
        assert_eq!(open_holes, [open], "{source}");
    }
}

/// MEASURED: in `o : Type = Bool; p : o = x; n : Int = 5 in a / n` the goal
/// needs the value of `o` only. It still says that `n` is nonzero, not that 5
/// is, and keeps `Eq Int n 5` to prove it from. CLAIMED: a value the goal types
/// without is left as a binder and its equation. THE GAP: with several values
/// that could each make a goal type, which one is used is not pinned.
#[test]
fn a_let_value_the_goal_does_not_need_keeps_its_name() {
    let mut env = env();
    let source =
        "fn f (x : Bool) (a : Int) : Int =\n  let o : Type = Bool; p : @ = x; n : Int = 5 in a / n";
    let twin = accepted(&mut env, &variant(source, "twin", "Bool"));
    let named = accepted(&mut env, &variant(source, "named", "o"));
    let ([twin], [named]) = (&goals(&twin)[..], &goals(&named)[..]) else {
        panic!("one division, one goal");
    };
    assert_eq!(named.phi, twin.phi);
    let equation = named.context.last().expect("the equation of `n`");
    assert!(
        matches!(equation, Term::Eq(_, left, right)
            if matches!(**left, Term::Var(_)) && matches!(**right, Term::IntLit(_))),
        "{equation:?}"
    );
    assert_eq!(Some(equation), twin.context.last());
}

/// MEASURED: with `U : Type 1 = Type 0; o : U = Bool; p : o = x`, the goal of a
/// division is that of the program that writes `Type 0`, and has the equation
/// of `p`. It is refused when the value of `o` is wrong. CLAIMED: a value may be
/// a universe. THE GAP: one universe and one site.
#[test]
fn a_let_value_may_be_a_universe() {
    let mut env = env();
    let program = |name: &str, universe: &str, value: &str| {
        format!(
            "fn {name} (x : Bool) (a : Int) (b : Int) : Int =\n  \
             let U : Type 1 = Type 0; o : {universe} = {value}; p : o = x in a / b"
        )
    };
    let twin = accepted(&mut env, &program("twin", "Type 0", "Bool"));
    let named = accepted(&mut env, &program("named", "U", "Bool"));
    assert_eq!(reported(&env, &named), reported(&env, &twin));
    let named = goals(&named);
    let equation = named[0].context.last().expect("the equation of `p`");
    assert!(
        matches!(equation, Term::Eq(_, _, right) if matches!(**right, Term::Var(_))),
        "{equation:?}"
    );
    assert_refused(&mut env, &program("wrong", "U", "Nat"));
}

/// MEASURED: with the wrong value, the refusal expects the name `o`, as it did
/// before any goal was filled, not the value `Nat`. CLAIMED: a goal that no
/// `let` value makes type is declared as written. THE GAP: only the head of the
/// expected type is read, for one site.
#[test]
fn a_goal_that_no_value_makes_type_is_refused_as_written() {
    let source =
        "fn f (x : Bool) (a : Int) (b : Int) : Int =\n  let o : Type = Nat; p : o = x in a / b";
    match env().elaborate_decl_v1(source) {
        Err(ElabError::KernelRejected {
            error: KernelError::TypeMismatch { expected, .. },
            span,
        }) => {
            assert!(matches!(*expected, Term::Var(_)), "{expected:?}");
            assert_eq!(&source[span.start..span.end], "a / b");
        }
        Err(error) => panic!("{error:?}"),
        Ok(_) => panic!("accepted: {source}"),
    }
}
