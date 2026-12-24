//! A `Bool` that a primitive computed selects the same branch as a written one
//! (`42 §1`, `§3.3`), because it is the same value.
//!
//! The four primitives that answer a `Bool` hand over its constructor, `True`
//! or `False`, found from their checked result type. A wrong constructor would
//! be a wrong value, which is worse than a stuck one, so the rows pin the
//! orientation twice: at the primitive, against the prelude's constructor ids,
//! and at the `match`, against the written constructor.

use ken_elaborator::{ElabEnv, NumericLitVal};
use ken_interp::eval::{eval, prim_reduce, prim_reduce_elaborated, EvalStore, EvalVal};
use ken_kernel::Decl;

fn eval_view(src: &str) -> EvalVal {
    let mut env = ElabEnv::new().expect("prelude init");
    let r = env.elaborate_decl_v1(src).expect("elaborates");
    let mut store = EvalStore::for_prelude(&env.prelude_env);
    let mkdecimalpair_id = env.prelude_env.mkdecimalpair_id;
    for (id, v) in &env.num_values {
        let val = match v {
            NumericLitVal::Int(n) => EvalVal::from(n.clone()),
            NumericLitVal::Float(f) => EvalVal::Float(*f),
            NumericLitVal::Float32(f) => EvalVal::Float32(*f),
            NumericLitVal::Decimal { coeff, exp } => {
            ken_interp::decimal_value(mkdecimalpair_id, coeff.clone(), *exp)
            }
            NumericLitVal::Str(s) => EvalVal::Str(s.clone()),
            NumericLitVal::Bytes(b) => EvalVal::Bytes(b.clone()),
        };
        store.num_values.insert(*id, val);
    }
    match env.env.lookup(r.def_id) {
        Some(Decl::Transparent { body, .. }) => eval(&[], body, &env.env, &mut store),
        other => panic!("expected a checked Transparent def, got {:?}", other.map(|_| ())),
    }
}

/// Computed-Bool true-branch dispatch soundness:
/// `match (eq_int a a) { True => 1 ; False => 2 }` on a COMPUTED `Bool`
/// (genuinely `eq_int 5 5`, never a bare literal) must pick the `True`
/// branch, matching `data Bool = True | False`'s declared index 0.
/// runtime/evaluation/computed-bool-true-selects-true-method
#[test]
fn computed_bool_true_dispatches_to_first_method() {
    let result = eval_view(
        "const t = match (eq_int 5 5) { True |-> 1 ; False |-> 2 }",
    );
    assert_eq!(result, EvalVal::Int(1), "eq_int 5 5 is True — must select methods[0]");
}

/// Computed-Bool false-branch dispatch soundness:
/// the discriminating PAIR: a genuinely FALSE computed `Bool` must pick the
/// OTHER branch (methods[1]), not the same one as the True case (which
/// would net a flipped/collapsed mapping,
/// [[taint-axis-orientation-needs-distinguishing-pair]]).
/// runtime/evaluation/computed-bool-false-selects-false-method
#[test]
fn computed_bool_false_dispatches_to_second_method() {
    let result = eval_view(
        "const t = match (eq_int 5 6) { True |-> 1 ; False |-> 2 }",
    );
    assert_eq!(result, EvalVal::Int(2), "eq_int 5 6 is False — must select methods[1]");
}

/// Computed-Bool and literal-Bool dispatch agreement:
/// a computed `Bool` and a bare `True`/`False` literal scrutinee must
/// dispatch to the IDENTICAL branch for the "same" logical value — pins
/// that the computed constructor is the literal's, not just that the match
/// happens to produce SOME value.
/// runtime/evaluation/computed-bool-agrees-with-constructor
#[test]
fn computed_bool_agrees_with_literal_bool_dispatch() {
    let computed_true = eval_view("const t = match (eq_int 5 5) { True |-> 1 ; False |-> 2 }");
    let literal_true = eval_view("const t = match True { True |-> 1 ; False |-> 2 }");
    assert_eq!(computed_true, literal_true, "computed True and literal True must agree");

    let computed_false = eval_view("const t = match (eq_int 5 6) { True |-> 1 ; False |-> 2 }");
    let literal_false = eval_view("const t = match False { True |-> 1 ; False |-> 2 }");
    assert_eq!(computed_false, literal_false, "computed False and literal False must agree");
}

/// Computed-Bool dispatch through `leq_int`: the
/// exact shape `decimalAdd`'s alignment needs: `leq_int`-computed `Bool` as
/// a match scrutinee (not `eq_int`), confirming the fix isn't narrowly
/// specific to one prim symbol.
/// runtime/evaluation/computed-bool-elimination-producer-independent
#[test]
fn computed_bool_via_leq_int_dispatches_correctly() {
    let le = eval_view("const t = match (leq_int 3 5) { True |-> 1 ; False |-> 2 }");
    assert_eq!(le, EvalVal::Int(1), "leq_int 3 5 is True — must select methods[0]");
    let gt = eval_view("const t = match (leq_int 5 3) { True |-> 1 ; False |-> 2 }");
    assert_eq!(gt, EvalVal::Int(2), "leq_int 5 3 is False — must select methods[1]");
}

/// The answer of `symbol` for each pair of operands is the constructor that the
/// prelude records for that truth value.
fn answers(symbol: &str, rows: &[(EvalVal, EvalVal, bool)]) {
    let env = ElabEnv::new().expect("prelude init");
    let roles = &env.prelude_env.runtime_roles;
    let mut store = EvalStore::for_prelude(&env.prelude_env);
    for (a, b, answer) in rows {
        let expected = ken_interp::bool_value(roles.bool_true, roles.bool_false, *answer);
        let got = prim_reduce_elaborated(symbol, &[a.clone(), b.clone()], &env, &mut store);
        assert_eq!(got, expected, "{symbol} {a:?} {b:?}");
    }
}

// Promise class of the four rows below: normative compatibility vector (`18a
// §5.2`, `§5.2.2`, IEEE 754 equality). MEASURED: the reduction of one primitive
// on ground operands, by constructor id. CLAIMED: it answers with the `Bool` of
// the prelude, the right way round. GAP: the path of a program to the
// primitive, which the `match` rows above take for the two integer ones.

#[test]
fn eq_int_answers_the_prelude_constructors() {
    let int = EvalVal::Int;
    answers("eq_int", &[(int(5), int(5), true), (int(5), int(6), false)]);
}

#[test]
fn leq_int_answers_the_prelude_constructors() {
    let int = EvalVal::Int;
    answers(
        "leq_int",
        &[
            (int(5), int(5), true),
            (int(5), int(6), true),
            (int(6), int(5), false),
        ],
    );
}

#[test]
fn eq_float_answers_the_prelude_constructors() {
    let float = EvalVal::Float;
    answers(
        "eq_float",
        &[
            (float(1.5), float(1.5), true),
            (float(1.5), float(2.5), false),
            (float(f64::NAN), float(f64::NAN), false),
            (float(0.0), float(-0.0), true),
        ],
    );
}

#[test]
fn eq_float32_answers_the_prelude_constructors() {
    let float = EvalVal::Float32;
    answers(
        "eq_float32",
        &[
            (float(1.5), float(1.5), true),
            (float(1.5), float(2.5), false),
            (float(f32::NAN), float(f32::NAN), false),
            (float(0.0), float(-0.0), true),
        ],
    );
}

/// An operand that is unknown, or of another type, settles nothing.
#[test]
fn an_unsettled_comparison_stays_unknown_or_stuck() {
    let env = ElabEnv::new().expect("prelude init");
    let mut store = EvalStore::for_prelude(&env.prelude_env);
    for symbol in ["eq_int", "leq_int", "eq_float", "eq_float32"] {
        for (operand, expected) in [
            (EvalVal::Unknown, EvalVal::Unknown),
            (EvalVal::Neutral, EvalVal::Neutral),
            (EvalVal::Str("1".into()), EvalVal::Neutral),
        ] {
            let operands = [operand, EvalVal::Int(1)];
            let got = prim_reduce_elaborated(symbol, &operands, &env, &mut store);
            assert_eq!(got, expected, "{symbol} {operands:?}");
        }
    }
}

/// Without an environment a settled comparison has no constructor to answer
/// with, and must not pass for a stuck one.
#[test]
#[should_panic(expected = "eq_int answers a Bool")]
fn a_settled_comparison_needs_the_environment() {
    prim_reduce("eq_int", &[EvalVal::Int(5), EvalVal::Int(5)]);
}
