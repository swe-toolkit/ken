//! KERNEL-UINT8-INT-LITERAL-COMPUTATION AC-1: the kernel's normal form of a
//! closed literal operation agrees with the interpreter (`eval.rs`) on every
//! UInt8 operand pair and on an Int boundary set.
//!
//! Source: spec `16 §2.2` (literal operation rules), `18a §5.2`, `§5.3`,
//! `§5.7`; Architect AC-0 `evt_7sspwfcgexbc7` ("a differential sweep of the
//! kernel against eval.rs on all 256x256 UInt8 pairs for each UInt8 arm,
//! plus an Int boundary set covering signs, zero and values above 2^64").
//!
//! Promise class: durable cross-layer invariant. Both sides run in the
//! production elaborator environment: the kernel reduces the elaborated core
//! term with `whnf`, and the interpreter evaluates the same term with `eval`.
//! A kernel neutral must pair with an interpreter neutral, and a value with
//! the same value.
//!
//! MEASURED: kernel `whnf` and interpreter `eval` on identical core terms
//! built from the production `ElabEnv` registrations. CLAIMED: the kernel
//! computes exactly what the runtime computes on closed literals. GAP: both
//! sides use `num_bigint` for Int arithmetic, so the Int rows agree by
//! construction on that library; the independent spec values (truncated
//! `div`/`mod`, values above 2^64) are pinned as literals in the kernel crate
//! row `registered_int_rows_compute_exactly`, and the zero-divisor rows here
//! check the kernel side only, because the interpreter panics there.

use ken_elaborator::ElabEnv;
use ken_interp::eval::{eval, prim_decide, EvalStore, EvalVal};
use ken_kernel::env::Context;
use ken_kernel::term::Term;
use ken_kernel::{whnf, GlobalId};
use num_bigint::BigInt;

struct Prod {
    elab: ElabEnv,
    uint8: GlobalId,
    raw: GlobalId,
}

impl Prod {
    fn new() -> Self {
        let elab = ElabEnv::new().expect("production prelude");
        let uint8 = elab.numeric_env.uint8_id;
        let raw = elab.globals["int_to_uint8_raw"];
        Prod { elab, uint8, raw }
    }

    fn id(&self, name: &str) -> GlobalId {
        self.elab.globals[name]
    }

    fn raw(&self, n: impl Into<BigInt>) -> Term {
        Term::app(Term::const_(self.raw, vec![]), Term::IntLit(n.into()))
    }

    fn kernel(&self, t: &Term) -> Term {
        whnf(&self.elab.env, &Context::new(), t)
    }

    fn interp(&self, store: &mut EvalStore, t: &Term) -> EvalVal {
        eval(&[], t, &self.elab.env, store)
    }

    /// The Int a kernel normal form denotes: `IntLit n` or canonical
    /// `raw (IntLit n)`. `None` for anything else.
    fn kernel_int(&self, t: &Term) -> Option<BigInt> {
        match t {
            Term::IntLit(n) => Some(n.clone()),
            Term::App(head, arg) if **head == Term::const_(self.raw, vec![]) => match &**arg {
                Term::IntLit(n) => Some(n.clone()),
                _ => None,
            },
            _ => None,
        }
    }
}

fn interp_int(v: &EvalVal) -> Option<BigInt> {
    match v {
        EvalVal::Int(n) => Some(BigInt::from(*n)),
        EvalVal::BigInt(n) => Some(n.clone()),
        _ => None,
    }
}

fn call1(op: GlobalId, a: Term) -> Term {
    Term::app(Term::const_(op, vec![]), a)
}

fn call2(op: GlobalId, a: Term, b: Term) -> Term {
    Term::app(Term::app(Term::const_(op, vec![]), a), b)
}

/// Compare one closed term on both sides. A kernel value must be the
/// interpreter's value; a kernel neutral (the term unchanged) must be an
/// interpreter neutral.
fn agree(p: &Prod, store: &mut EvalStore, t: &Term, label: &str) {
    let k = p.kernel(t);
    let i = p.interp(store, t);
    match p.kernel_int(&k) {
        Some(n) => assert_eq!(interp_int(&i), Some(n), "{label}: kernel value"),
        None => {
            assert_eq!(
                &k, t,
                "{label}: kernel result is neither a literal nor neutral"
            );
            assert_eq!(
                i,
                EvalVal::Neutral,
                "{label}: kernel neutral, interpreter value"
            );
        }
    }
}

#[test]
fn byte_rows_agree_with_the_interpreter_on_every_operand_pair() {
    let p = Prod::new();
    let mut store = EvalStore::for_prelude(&p.elab.prelude_env);
    let widen = p.id("uint8_to_int");
    let add = p.id("add_uint8");
    let wrap = p.id("wrapping_add_uint8");
    let (top, bottom) = (p.elab.env.top_id(), p.elab.env.bottom_id());
    let mut computed = 0u32;
    for a in 0u16..=255 {
        let ra = p.raw(a);
        agree(
            &p,
            &mut store,
            &call1(widen, ra.clone()),
            &format!("uint8_to_int {a}"),
        );
        for b in 0u16..=255 {
            let rb = p.raw(b);
            for (name, op) in [("add_uint8", add), ("wrapping_add_uint8", wrap)] {
                let t = call2(op, ra.clone(), rb.clone());
                agree(&p, &mut store, &t, &format!("{name} {a} {b}"));
                computed += u32::from(p.kernel(&t) != t);
            }
            // `Eq UInt8` is a proposition: compare its kernel verdict with
            // the interpreter's equality on the widened bytes.
            let verdict = match p.kernel(&Term::Eq(
                Box::new(Term::const_(p.uint8, vec![])),
                Box::new(ra.clone()),
                Box::new(rb.clone()),
            )) {
                Term::Const { id, .. } if id == top => true,
                Term::Const { id, .. } if id == bottom => false,
                other => panic!("Eq UInt8 {a} {b} did not decide: {other:?}"),
            };
            let interp = prim_decide(
                "eq_int",
                &[
                    p.interp(&mut store, &call1(widen, ra.clone())),
                    p.interp(&mut store, &call1(widen, rb)),
                ],
            );
            assert_eq!(Some(verdict), interp, "Eq UInt8 {a} {b}");
        }
    }
    // Every wrapping pair computes, and checked addition computes exactly the
    // 256*257/2 pairs whose sum is at most 255.
    assert_eq!(computed, 256 * 256 + 256 * 257 / 2);
}

#[test]
fn int_rows_agree_with_the_interpreter_on_the_boundary_set() {
    let p = Prod::new();
    let mut store = EvalStore::for_prelude(&p.elab.prelude_env);
    let big = |s: &str| s.parse::<BigInt>().unwrap();
    let p64 = big("18446744073709551616");
    let p127 = big("170141183460469231731687303715884105728");
    let mut values: Vec<BigInt> = [
        0i64,
        1,
        -1,
        2,
        -2,
        3,
        -3,
        7,
        -7,
        255,
        256,
        i64::MAX,
        i64::MIN,
    ]
    .into_iter()
    .map(BigInt::from)
    .collect();
    values.extend([
        p64.clone(),
        -p64.clone(),
        p64.clone() + 1,
        p127.clone(),
        -p127.clone(),
        p127 * 2 + 5,
    ]);
    let ops = [
        "add_int", "sub_int", "mul_int", "eq_int", "leq_int", "div_int", "mod_int",
    ];
    let (true_id, false_id) = (
        p.elab.numeric_env.bool_true_id,
        p.elab.numeric_env.bool_false_id,
    );
    for name in ops {
        let op = p.id(name);
        for m in &values {
            for n in &values {
                let t = call2(op, Term::IntLit(m.clone()), Term::IntLit(n.clone()));
                let label = format!("{name} {m} {n}");
                if matches!(name, "div_int" | "mod_int") && *n == BigInt::from(0) {
                    assert_eq!(p.kernel(&t), t, "{label}: zero divisor stays neutral");
                    continue;
                }
                if matches!(name, "eq_int" | "leq_int") {
                    let k = match p.kernel(&t) {
                        Term::Constructor { id, .. } if id == true_id => true,
                        Term::Constructor { id, .. } if id == false_id => false,
                        other => panic!("{label} did not decide: {other:?}"),
                    };
                    let expected = ken_interp::bool_value(true_id, false_id, k);
                    assert_eq!(p.interp(&mut store, &t), expected, "{label}");
                    continue;
                }
                agree(&p, &mut store, &t, &label);
            }
        }
    }
}

#[test]
fn out_of_range_raw_byte_stays_neutral_in_kernel_and_widens_unwrapped_in_interp() {
    let p = Prod::new();
    let mut store = EvalStore::for_prelude(&p.elab.prelude_env);
    let widen = p.id("uint8_to_int");
    for bad in [256i64, -1, 300] {
        let k = p.kernel(&call1(widen, p.raw(bad)));
        assert_eq!(
            k,
            call1(widen, p.raw(bad)),
            "uint8_to_int (raw {bad}) stays neutral"
        );
        // The runtime holds the unwrapped Int there; the kernel invents no
        // byte value, wrapped or otherwise.
        assert_eq!(
            interp_int(&p.interp(&mut store, &call1(widen, p.raw(bad)))),
            Some(BigInt::from(bad))
        );
    }
}
