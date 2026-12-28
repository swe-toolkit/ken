//! RT-INTERP-CONSTANT-EVALUATED-ONCE: within one program scope a constant is
//! evaluated at its first use, and its value kept for the later ones.
//!
//! Every row is a durable invariant. Work is counted as the number of times
//! evaluation enters a term that only the constant's own work contains, so no
//! row depends on the machine's speed.

use super::eval::{eval, run_io, with_program_scope, CaptureHost, ConsoleIds, EvalStore, EvalVal};
use ken_elaborator::ElabEnv;
use ken_kernel::{declare_def, declare_postulate, Decl, Term};
use std::panic::{catch_unwind, AssertUnwindSafe};

fn elaborated(declarations: &[&str]) -> ElabEnv {
    let mut env = ElabEnv::new().expect("prelude");
    for declaration in declarations {
        env.elaborate_decl(declaration)
            .unwrap_or_else(|error| panic!("{declaration}: {error:?}"));
    }
    env
}

fn constant(env: &ElabEnv, name: &str) -> Term {
    Term::const_(env.globals[name], vec![])
}

fn body<'e>(env: &'e ElabEnv, name: &str) -> &'e Term {
    match env.env.lookup(env.globals[name]) {
        Some(Decl::Transparent { body, .. }) => body,
        other => panic!("{name} has no body: {other:?}"),
    }
}

/// The value of `term` in a scope of its own, and how often evaluation enters
/// `work`.
fn counted(env: &ElabEnv, work: &Term, term: &Term) -> (EvalVal, usize) {
    EvalStore::for_prelude(&env.prelude_env).eval_counting_entries(term, work, &env.env)
}

/// MEASURED: entries to a constant's body for no use, one and ten. CLAIMED: an
/// unused constant is not evaluated, and ten uses do the work of one.
#[test]
fn ten_uses_enter_the_body_once() {
    let sum = |uses: usize| "add_int work (".repeat(uses) + "0" + &")".repeat(uses);
    let env = elaborated(&[
        "const work : Int = mul_int 6 7",
        &format!("const none : Int = {}", sum(0)),
        &format!("const one : Int = {}", sum(1)),
        &format!("const ten : Int = {}", sum(10)),
    ]);
    for (name, value, entries) in [("none", 0, 0), ("one", 42, 1), ("ten", 420, 1)] {
        assert_eq!(
            counted(&env, body(&env, "work"), &constant(&env, name)),
            (EvalVal::Int(value), entries),
            "{name}"
        );
    }
}

/// MEASURED: entries to the body of the first of seven constants, where each
/// later one reads the one before several times. In `in_a_type` a type names the
/// last constant and the first holds an overflow; in `beside_a_type` a type in
/// the first constant has the overflow, and the values are plain numbers.
/// `in_both` names the first constant in a type and in a value. CLAIMED: a
/// primitive without an answer does not stop a constant from being kept, so the
/// work does not grow with the number of ways through the chain; a type and a
/// value keep one each. GAP: the first constant's body, not those after it.
#[test]
fn a_constant_without_an_answer_is_kept_for_types_and_for_values() {
    const SUM: &str = "add_int8 (int_to_int8_raw 100) (int_to_int8_raw 100)";
    let mut declarations = [
        "data At : Int8 → Type where { MkAt : (k : Int8) → At k }",
        "data Kept a = MkKept Nat",
        "data Both = MkBoth Int8 Nat",
        "fn low (b : Both) : Int8 = match b { MkBoth a _ ↦ a }",
        "fn count (b : Both) : Nat = match b { MkBoth _ n ↦ n }",
        "fn kept (t : Type) (k : Kept t) : Nat = match k { MkKept n ↦ n }",
        "fn pick (a : Nat) (b : Nat) : Nat = match a { Zero ↦ Zero; Suc _ ↦ b }",
        "const one : Nat = Suc Zero",
    ]
    .map(str::to_owned)
    .to_vec();
    declarations.push(format!("const c0 : Both = MkBoth ({SUM}) one"));
    // Erasure marks the type in this body, so the row counts a call of it.
    declarations.push(format!(
        "fn with_type (n : Nat) : Nat = kept (At ({SUM})) (MkKept (At ({SUM})) n)"
    ));
    declarations.push("const d0 : Nat = with_type one".to_owned());
    for step in 1..=6 {
        let (c, d) = (format!("c{}", step - 1), format!("d{}", step - 1));
        declarations.push(format!(
            "const c{step} : Both = MkBoth (low {c}) (pick (count {c}) (count {c}))"
        ));
        declarations.push(format!("const d{step} : Nat = pick {d} {d}"));
    }
    for named in [
        "const in_a_type : Nat = kept (At (low c6)) (MkKept (At (low c6)) one)",
        "const beside_a_type : Nat = d6",
        "const in_both : Nat = pick (count c0) (kept (At (low c0)) (MkKept (At (low c0)) one))",
    ] {
        declarations.push(named.to_owned());
    }
    let env = elaborated(&declarations.iter().map(String::as_str).collect::<Vec<_>>());
    let one = eval(
        &[],
        &constant(&env, "one"),
        &env.env,
        &mut EvalStore::for_prelude(&env.prelude_env),
    );
    for (name, first, entries) in [
        ("in_a_type", "c0", 1),
        ("beside_a_type", "d0", 1),
        ("in_both", "c0", 2),
    ] {
        assert_eq!(
            counted(&env, body(&env, first), &constant(&env, name)),
            (one.clone(), entries),
            "{name}"
        );
    }
}

/// MEASURED: entries to a constant's body when five host operations each write
/// it, in one program scope and with no scope around the run. CLAIMED: the
/// value outlives the host step that first used it. The second count shows that
/// each step does ask for the constant. GAP: `ken run` opens the scope in
/// `ken-cli`; `rt_interp_constant_evaluated_once` covers that.
#[test]
fn host_steps_share_the_value() {
    let env = elaborated(&[
        "const line : Bytes = bytes_concat (bytes_encode \"a\") (bytes_encode \"b\")",
        "fn writes (n : Nat) : ITree ConsoleOp console_resp Unit = match n { \
           Zero |-> ITree.Ret ConsoleOp console_resp Unit MkUnit ; \
           Suc m |-> ITree.Vis ConsoleOp console_resp Unit \
             (ConsoleOp.Write ConsoleStream.Stdout line) (\\_answer. writes m) }",
        "const job : ITree ConsoleOp console_resp Unit = \
           writes (Suc (Suc (Suc (Suc (Suc Zero)))))",
    ]);
    let ids = ConsoleIds::from_elab(&env.prelude_env).expect("the console's identities");
    let run = |store: &mut EvalStore| {
        let mut host = CaptureHost::new(Vec::new());
        let tree = eval(&[], &constant(&env, "job"), &env.env, store);
        run_io(tree, &mut host, &ids, None, None, None, &env.env, store).expect("the run ends");
        host.stdout().to_vec()
    };
    let work = body(&env, "line");
    let mut store = EvalStore::for_prelude(&env.prelude_env);
    let shared = store.counting_entries(work, |store| with_program_scope(&env.env, store, run));
    assert_eq!(shared, (b"ababababab".to_vec(), 1), "one scope");
    let separate = store.counting_entries(work, run);
    assert_eq!(separate, (b"ababababab".to_vec(), 5), "no scope");
}

/// MEASURED: entries to the term that makes a record, when three constants
/// read its fields, one of them through another name. CLAIMED: a computed
/// record is evaluated once for all its fields. In a record that is written
/// out, a field that is passed is evaluated too, for its fault, and once; the
/// field read first in part is entered again when it is read as a whole.
#[test]
fn the_fields_of_a_record_share_its_value() {
    let env = elaborated(&[
        "fn make (n : Int) : (x : Int) × (y : Int) × Int = \
           (add_int n 1, (add_int n 2, add_int n 3))",
        "const triple : (x : Int) × (y : Int) × Int = make 4",
        "const alias : (x : Int) × (y : Int) × Int = triple",
        "const fields : Int = \
           add_int triple.1 (add_int triple.2.1 (add_int triple.2.2 alias.2.1))",
        "const left : Int = mul_int 6 7",
        "const right : Int = mul_int 8 9",
        "const written : (x : Int) × Int = (left, right)",
        "const twice : Int = add_int written.2 written.2",
    ]);
    let Term::Lam(_, made) = body(&env, "make") else {
        panic!("make is a function");
    };
    for (name, work, value, entries) in [
        ("fields", &**made, 5 + 6 + 7 + 6, 1),
        ("twice", body(&env, "right"), 144, 1),
        ("twice", body(&env, "left"), 144, 1),
    ] {
        assert_eq!(
            counted(&env, work, &constant(&env, name)),
            (EvalVal::Int(value), entries),
            "{name}, {work:?}"
        );
    }
}

/// MEASURED: entries to the half that both reads of a nested written pair pass,
/// when the first read goes deeper than the second. The half is written in
/// place: a constant there would keep its own value and hide a second entry.
/// The second read is an argument, because a `match` on it would read its two
/// halves and never the whole. CLAIMED: the value of a passed half is found
/// again by a later read that stops higher up.
#[test]
fn a_passed_half_is_evaluated_once_for_reads_of_different_depth() {
    let env = elaborated(&[
        "const same : Int = mul_int 6 7",
        "fn sum (p : (a : Int) × Int) : Int = add_int p.1 p.2",
        "const nested : (p : (a : Int) × Int) × Int = ((3, 5), mul_int 6 7)",
        "const reads : Int = add_int nested.1.2 (sum nested.1)",
    ]);
    assert_eq!(
        counted(&env, body(&env, "same"), &constant(&env, "reads")),
        (EvalVal::Int(5 + 3 + 5), 1)
    );
}

/// MEASURED: a pair with one unknown half, whole and by halves, in both orders
/// in one scope. CLAIMED: the good half answers although the pair as a whole is
/// unknown (`conformance/runtime/evaluation/seed-evaluation.md`,
/// `subset-proof-erased-only-at-omega`), and an unknown value is not kept as
/// the good half's.
#[test]
fn a_good_half_answers_beside_an_unknown_one() {
    let mut env = ElabEnv::new().expect("prelude");
    // Built by hand: no surface form gives an integer an unknown value.
    let int = Term::const_(env.globals["Int"], vec![]);
    let hole =
        declare_postulate(&mut env.env, "hole".to_owned(), vec![], int.clone()).expect("hole");
    let half = declare_def(
        &mut env.env,
        vec![],
        Term::Sigma(Box::new(int.clone()), Box::new(int)),
        Term::Pair(
            Box::new(Term::IntLit(5.into())),
            Box::new(Term::const_(hole, vec![])),
        ),
    )
    .expect("half");
    let whole = Term::const_(half, vec![]);
    let first = Term::Proj1(Box::new(whole.clone()));
    let second = Term::Proj2(Box::new(whole.clone()));
    for order in [
        [&whole, &first, &second, &whole, &first],
        [&first, &whole, &first, &second, &whole],
    ] {
        let mut store = EvalStore::for_prelude(&env.prelude_env);
        let answers = with_program_scope(&env.env, &mut store, |store| {
            order.map(|term| eval(&[], term, &env.env, store))
        });
        let expected = order.map(|term| {
            if *term == first {
                EvalVal::Int(5)
            } else {
                EvalVal::Unknown
            }
        });
        assert_eq!(answers, expected, "{order:?}");
    }
}

/// MEASURED: a constant that divides by zero, in an arm that is not taken and
/// in one that is, twice on one store. CLAIMED: an unused fault does not stop
/// a program, a used one does each time, and it leaves no open scope behind.
#[test]
fn a_faulting_constant_faults_only_where_it_is_used() {
    let env = elaborated(&[
        "const bad : Int = div_int 1 0",
        "const unused : Int = match True { True |-> 5 ; False |-> bad }",
        "const used : Int = match False { True |-> 5 ; False |-> bad }",
    ]);
    let mut store = EvalStore::for_prelude(&env.prelude_env);
    let mut answer = |name: &str| {
        let term = constant(&env, name);
        catch_unwind(AssertUnwindSafe(|| {
            with_program_scope(&env.env, &mut store, |store| {
                eval(&[], &term, &env.env, store)
            })
        }))
        .map_err(|fault| fault.downcast_ref::<String>().cloned())
    };
    let fault = Err(Some("div_int has zero divisor".to_owned()));
    for (name, expected) in [
        ("unused", Ok(EvalVal::Int(5))),
        ("used", fault.clone()),
        ("used", fault),
        ("unused", Ok(EvalVal::Int(5))),
    ] {
        assert_eq!(answer(name), expected, "{name}");
    }
}
