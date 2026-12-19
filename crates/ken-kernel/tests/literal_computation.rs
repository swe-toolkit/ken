//! KERNEL-UINT8-INT-LITERAL-COMPUTATION: closed Int and UInt8 literal
//! computation in the kernel.
//!
//! Source: spec `16 §2.2` (literal form and registration, literal operation
//! rules, Bool results by registered identity, the UInt8 `Eq` rule),
//! `17 §3` (prim row), ADR 0013 Layer 2, Architect AC-0 `evt_7sspwfcgexbc7`
//! with `evt_13fqn267xdspt` (one truth constructor per Bool inductive) and
//! `evt_4v8rjktn221cs` (rollback purge). The rows mirror
//! `conformance/kernel/conversion/seed-conversion.md`, section "Int/UInt8
//! literal computation".
//!
//! Promise class: durable invariant. Every row is a kernel WHNF, conversion
//! or registration verdict on a fixture environment built here; unrelated
//! registrations keep each result.
//!
//! MEASURED: kernel `whnf`, `check` and the registration functions on the
//! fixture below. CLAIMED: the production elaborator environment registers
//! the same rows (pinned separately by the ken-interp differential and the
//! ken-elaborator census). GAP: these rows say nothing about which
//! declarations production registers; that is the other two binaries' job.

use ken_kernel::check::register_checked_int_lit_carrier;
use ken_kernel::env::{Context, PrimReduction};
use ken_kernel::obs::{bottom_term, top_term};
use ken_kernel::term::{Level, Term};
use ken_kernel::{
    check, declare_deceq_certificate, declare_def, declare_inductive, declare_primitive, env_mark,
    register_literal_operation, register_uint8_literal_carrier, rollback_to_mark, whnf, CtorSpec,
    GlobalEnv, GlobalId, InductiveSpec, LiteralOperation as L,
};
use num_bigint::BigInt;

fn two_constructor_bool(env: &mut GlobalEnv) -> (GlobalId, GlobalId, GlobalId) {
    let ind = declare_inductive(env, |_| InductiveSpec {
        level_params: vec![],
        params: vec![],
        indices: vec![],
        level: Level::zero(),
        constructors: vec![
            CtorSpec {
                args: vec![],
                target_indices: vec![],
            },
            CtorSpec {
                args: vec![],
                target_indices: vec![],
            },
        ],
    })
    .expect("two-constructor Bool");
    let ctors = &env.inductive(ind).unwrap().constructors;
    (ind, ctors[0].id, ctors[1].id)
}

fn opaque_type(env: &mut GlobalEnv) -> GlobalId {
    declare_primitive(
        env,
        vec![],
        Term::Type(Level::zero()),
        PrimReduction::OpaqueType,
    )
    .expect("opaque primitive type")
}

fn op(env: &mut GlobalEnv, symbol: &'static str, ty: Term) -> GlobalId {
    declare_primitive(env, vec![], ty, PrimReduction::Op { symbol }).expect(symbol)
}

fn binary(a: GlobalId, r: Term) -> Term {
    let a = Term::const_(a, vec![]);
    Term::pi(a.clone(), Term::pi(a, r))
}

struct Fx {
    env: GlobalEnv,
    int: GlobalId,
    uint8: GlobalId,
    widen: GlobalId,
    narrow: GlobalId,
    true_: GlobalId,
    false_: GlobalId,
    add: GlobalId,
    sub: GlobalId,
    mul: GlobalId,
    div: GlobalId,
    modulo: GlobalId,
    eq: GlobalId,
    leq: GlobalId,
    add8: GlobalId,
    wrap8: GlobalId,
}

/// Int carrier, Bool, the UInt8 carrier and every row registered.
fn fixture() -> Fx {
    let mut env = GlobalEnv::new();
    let (bool_, true_, false_) = two_constructor_bool(&mut env);
    let int = opaque_type(&mut env);
    register_checked_int_lit_carrier(&mut env, int).unwrap();
    let uint8 = opaque_type(&mut env);
    let int_t = Term::const_(int, vec![]);
    let uint8_t = Term::const_(uint8, vec![]);
    let widen = op(
        &mut env,
        "uint8_to_int",
        Term::pi(uint8_t.clone(), int_t.clone()),
    );
    let narrow = op(
        &mut env,
        "int_to_uint8_raw",
        Term::pi(int_t.clone(), uint8_t),
    );
    register_uint8_literal_carrier(&mut env, uint8, widen, narrow).unwrap();
    let bool_t = Term::indformer(bool_, vec![]);
    let add = op(&mut env, "add_int", binary(int, int_t.clone()));
    let sub = op(&mut env, "sub_int", binary(int, int_t.clone()));
    let mul = op(&mut env, "mul_int", binary(int, int_t.clone()));
    let div = op(&mut env, "div_int", binary(int, int_t.clone()));
    let modulo = op(&mut env, "mod_int", binary(int, int_t));
    let eq = op(&mut env, "eq_int", binary(int, bool_t.clone()));
    let leq = op(&mut env, "leq_int", binary(int, bool_t));
    let add8 = op(
        &mut env,
        "add_uint8",
        binary(uint8, Term::const_(uint8, vec![])),
    );
    let wrap8 = op(
        &mut env,
        "wrapping_add_uint8",
        binary(uint8, Term::const_(uint8, vec![])),
    );
    let (true_id, false_id) = (true_, false_);
    for (id, row) in [
        (add, L::AddInt),
        (sub, L::SubInt),
        (mul, L::MulInt),
        (div, L::DivInt),
        (modulo, L::ModInt),
        (eq, L::EqInt { true_id, false_id }),
        (leq, L::LeqInt { true_id, false_id }),
        (widen, L::Uint8ToInt),
        (add8, L::AddUint8),
        (wrap8, L::WrappingAddUint8),
    ] {
        register_literal_operation(&mut env, id, row).unwrap();
    }
    Fx {
        env,
        int,
        uint8,
        widen,
        narrow,
        true_,
        false_,
        add,
        sub,
        mul,
        div,
        modulo,
        eq,
        leq,
        add8,
        wrap8,
    }
}

fn lit(n: impl Into<BigInt>) -> Term {
    Term::IntLit(n.into())
}

fn big(s: &str) -> BigInt {
    s.parse().unwrap()
}

fn call2(op: GlobalId, a: Term, b: Term) -> Term {
    Term::app(Term::app(Term::const_(op, vec![]), a), b)
}

fn call1(op: GlobalId, a: Term) -> Term {
    Term::app(Term::const_(op, vec![]), a)
}

impl Fx {
    fn raw(&self, n: impl Into<BigInt>) -> Term {
        call1(self.narrow, lit(n))
    }

    fn whnf(&self, t: &Term) -> Term {
        whnf(&self.env, &Context::new(), t)
    }

    /// A context with one variable of type `ty`, as `Var(0)`.
    fn open(&self, ty: GlobalId) -> Context {
        let mut ctx = Context::new();
        ctx.push(Term::const_(ty, vec![]));
        ctx
    }

    fn ctor(&self, id: GlobalId) -> Term {
        Term::constructor(id, vec![])
    }

    fn eq_uint8(&self, a: Term, b: Term) -> Term {
        Term::Eq(
            Box::new(Term::const_(self.uint8, vec![])),
            Box::new(a),
            Box::new(b),
        )
    }
}

/// Assert `t` is its own WHNF in `ctx`: no arm fired.
fn assert_neutral(env: &GlobalEnv, ctx: &Context, t: &Term, label: &str) {
    assert_eq!(&whnf(env, ctx, t), t, "{label} must stay neutral");
}

// Int rows: exact arbitrary-precision results, including across the i128
// boundary, and the truncated quotient and remainder.
#[test]
fn registered_int_rows_compute_exactly() {
    let f = fixture();
    let p127 = big("170141183460469231731687303715884105728");
    let p64 = big("18446744073709551616");
    let p128 = big("340282366920938463463374607431768211456");
    let cases = [
        (
            call2(f.add, lit(p127.clone()), lit(1)),
            lit(p127.clone() + 1),
        ),
        (call2(f.sub, lit(-p127.clone()), lit(1)), lit(-p127 - 1)),
        (call2(f.mul, lit(p64.clone()), lit(p64)), lit(p128.clone())),
        (call2(f.div, lit(-7), lit(3)), lit(-2)),
        (call2(f.div, lit(7), lit(-2)), lit(-3)),
        (call2(f.modulo, lit(-7), lit(3)), lit(-1)),
        (call2(f.modulo, lit(7), lit(-3)), lit(1)),
        (call2(f.eq, lit(0), lit(0)), f.ctor(f.true_)),
        (call2(f.eq, lit(0), lit(p128)), f.ctor(f.false_)),
        (call2(f.leq, lit(-5), lit(-3)), f.ctor(f.true_)),
        (call2(f.leq, lit(1), lit(0)), f.ctor(f.false_)),
    ];
    for (term, expected) in cases {
        assert_eq!(f.whnf(&term), expected, "{term:?}");
    }
}

// The Int guards: an open operand on either side, and a zero divisor.
#[test]
fn open_int_operands_and_zero_divisors_stay_neutral() {
    let f = fixture();
    let ctx = f.open(f.int);
    for op in [f.add, f.sub, f.mul, f.div, f.modulo, f.eq, f.leq] {
        for term in [
            call2(op, Term::var(0), lit(3)),
            call2(op, lit(3), Term::var(0)),
        ] {
            assert_neutral(&f.env, &ctx, &term, "open Int operand");
        }
    }
    for op in [f.div, f.modulo] {
        assert_neutral(
            &f.env,
            &Context::new(),
            &call2(op, lit(7), lit(0)),
            "zero divisor",
        );
        assert_neutral(
            &f.env,
            &Context::new(),
            &call2(op, lit(-7), lit(0)),
            "zero divisor",
        );
    }
}

// Byte rows on recognized canonical bytes, at both ends of the range.
#[test]
fn byte_rows_compute_on_recognized_bytes() {
    let f = fixture();
    let cases = [
        (call1(f.widen, f.raw(255)), lit(255)),
        (call1(f.widen, f.raw(0)), lit(0)),
        (call2(f.add8, f.raw(200), f.raw(55)), f.raw(255)),
        (call2(f.add8, f.raw(0), f.raw(0)), f.raw(0)),
        (call2(f.wrap8, f.raw(200), f.raw(100)), f.raw(44)),
        (call2(f.wrap8, f.raw(255), f.raw(1)), f.raw(0)),
        (f.eq_uint8(f.raw(47), f.raw(47)), top_term(&f.env)),
        (f.eq_uint8(f.raw(47), f.raw(48)), bottom_term(&f.env)),
        (f.eq_uint8(f.raw(0), f.raw(255)), bottom_term(&f.env)),
    ];
    for (term, expected) in cases {
        assert_eq!(f.whnf(&term), expected, "{term:?}");
    }
}

// Every byte arm stays neutral on a variable, on `raw 256` and on `raw -1`;
// checked addition also on overflow. `raw` itself never rewrites.
#[test]
fn byte_rows_stay_neutral_on_unrecognized_operands() {
    let f = fixture();
    let ctx = f.open(f.uint8);
    let x = Term::var(0);
    let mut rows = vec![
        call1(f.widen, x.clone()),
        call2(f.add8, x.clone(), f.raw(1)),
        call2(f.add8, f.raw(1), x.clone()),
        call2(f.wrap8, x.clone(), f.raw(1)),
        call2(f.wrap8, f.raw(1), x.clone()),
        f.eq_uint8(x.clone(), x.clone()),
        f.eq_uint8(x.clone(), f.raw(47)),
        call2(f.add8, f.raw(200), f.raw(100)),
        call2(f.add8, f.raw(255), f.raw(1)),
    ];
    for bad in [256, -1] {
        rows.extend([
            f.raw(bad),
            call1(f.widen, f.raw(bad)),
            call2(f.add8, f.raw(bad), f.raw(0)),
            call2(f.add8, f.raw(0), f.raw(bad)),
            call2(f.wrap8, f.raw(bad), f.raw(0)),
            call2(f.wrap8, f.raw(0), f.raw(bad)),
            f.eq_uint8(f.raw(bad), f.raw(bad)),
            f.eq_uint8(f.raw(bad), f.raw(255)),
        ]);
    }
    rows.push(f.raw(47));
    for term in rows {
        assert_neutral(&f.env, &ctx, &term, &format!("{term:?}"));
    }
}

// The canonical form needs no conversion rule: two occurrences of byte 47
// are syntactically equal, so refl checks; distinct bytes are refuted.
#[test]
fn equal_bytes_close_by_refl_and_distinct_bytes_do_not() {
    let f = fixture();
    let ctx = Context::new();
    let refl = Term::Refl(Box::new(f.raw(47)));
    check(&f.env, &ctx, &refl, &f.eq_uint8(f.raw(47), f.raw(47))).expect("refl at byte 47");
    let wrapped = call2(f.wrap8, f.raw(200), f.raw(100));
    check(&f.env, &ctx, &refl, &f.eq_uint8(f.raw(47), f.raw(47))).unwrap();
    check(
        &f.env,
        &ctx,
        &Term::Refl(Box::new(f.raw(44))),
        &f.eq_uint8(wrapped, f.raw(44)),
    )
    .expect("a closed byte computation meets its literal");
    check(&f.env, &ctx, &refl, &f.eq_uint8(f.raw(47), f.raw(48)))
        .expect_err("distinct bytes are not equal");
}

// A local definition supplies a literal through δ-local unfolding, and a
// transparent alias through δ; a genuinely open variable does not.
#[test]
fn defined_operands_reach_the_arms() {
    let mut f = fixture();
    let byte = f.raw(47);
    let alias = declare_def(&mut f.env, vec![], Term::const_(f.uint8, vec![]), byte)
        .expect("transparent byte alias");
    assert_eq!(
        f.whnf(&call1(f.widen, Term::const_(alias, vec![]))),
        lit(47)
    );
    // `let k : UInt8 := raw 47 in (refl k : Eq UInt8 k (raw 47))`.
    let body = Term::Ascript(
        Box::new(Term::Refl(Box::new(Term::var(0)))),
        Box::new(f.eq_uint8(Term::var(0), f.raw(47))),
    );
    let let_term = Term::Let {
        ty: Box::new(Term::const_(f.uint8, vec![])),
        val: Box::new(f.raw(47)),
        body: Box::new(body),
    };
    ken_kernel::infer(&f.env, &Context::new(), &let_term)
        .expect("a let-bound byte meets its literal");
    let mut open = f.open(f.uint8);
    open.push(Term::const_(f.uint8, vec![]));
    assert_neutral(
        &f.env,
        &open,
        &f.eq_uint8(Term::var(0), f.raw(47)),
        "an assumed byte variable",
    );
}

// Dispatch is by registered identity: a same-spelling, same-typed operation
// that was never registered stays neutral, and so does a non-`narrow`
// Int → UInt8 head applied to an in-range IntLit.
#[test]
fn unregistered_same_spelling_operations_stay_neutral() {
    let mut f = fixture();
    let other_add = op(
        &mut f.env,
        "add_int",
        binary(f.int, Term::const_(f.int, vec![])),
    );
    let other_raw = op(
        &mut f.env,
        "int_to_uint8_raw",
        Term::pi(Term::const_(f.int, vec![]), Term::const_(f.uint8, vec![])),
    );
    let ctx = Context::new();
    assert_eq!(f.whnf(&call2(f.add, lit(2), lit(3))), lit(5));
    assert_neutral(
        &f.env,
        &ctx,
        &call2(other_add, lit(2), lit(3)),
        "unregistered add",
    );
    let fake = call1(other_raw, lit(3));
    assert_neutral(
        &f.env,
        &ctx,
        &call1(f.widen, fake.clone()),
        "non-narrow byte head",
    );
    assert_neutral(
        &f.env,
        &ctx,
        &f.eq_uint8(fake.clone(), fake),
        "non-narrow Eq endpoint",
    );
}

// Registration and computation add no declaration to the trusted base.
#[test]
fn registration_and_computation_leave_trusted_base_unchanged() {
    let mut env = GlobalEnv::new();
    let int = opaque_type(&mut env);
    let uint8 = opaque_type(&mut env);
    let int_t = Term::const_(int, vec![]);
    let widen = op(
        &mut env,
        "uint8_to_int",
        Term::pi(Term::const_(uint8, vec![]), int_t.clone()),
    );
    let narrow = op(
        &mut env,
        "int_to_uint8_raw",
        Term::pi(int_t.clone(), Term::const_(uint8, vec![])),
    );
    let add = op(&mut env, "add_int", binary(int, int_t));
    let before = env.trusted_base();
    register_checked_int_lit_carrier(&mut env, int).unwrap();
    register_uint8_literal_carrier(&mut env, uint8, widen, narrow).unwrap();
    register_literal_operation(&mut env, add, L::AddInt).unwrap();
    register_literal_operation(&mut env, widen, L::Uint8ToInt).unwrap();
    assert_eq!(
        whnf(&env, &Context::new(), &call2(add, lit(2), lit(3))),
        lit(5)
    );
    assert_eq!(env.trusted_base(), before);
}

// Registration refusals. Each refused call leaves the registries unchanged,
// shown by a following query or registration that would differ otherwise.
#[test]
fn malformed_registrations_are_refused() {
    let mut env = GlobalEnv::new();
    let (_, t, fl) = two_constructor_bool(&mut env);
    let int = opaque_type(&mut env);
    let uint8 = opaque_type(&mut env);
    let int_t = Term::const_(int, vec![]);
    let uint8_t = Term::const_(uint8, vec![]);
    let widen = op(
        &mut env,
        "uint8_to_int",
        Term::pi(uint8_t.clone(), int_t.clone()),
    );
    let narrow = op(
        &mut env,
        "int_to_uint8_raw",
        Term::pi(int_t.clone(), uint8_t.clone()),
    );
    let add = op(&mut env, "add_int", binary(int, int_t.clone()));
    let add8 = op(&mut env, "add_uint8", binary(uint8, uint8_t.clone()));
    let other_widen = op(
        &mut env,
        "uint8_to_int",
        Term::pi(uint8_t.clone(), int_t.clone()),
    );

    // Nothing registers before the Int carrier.
    assert!(register_uint8_literal_carrier(&mut env, uint8, widen, narrow).is_err());
    assert!(register_literal_operation(&mut env, add, L::AddInt).is_err());
    register_checked_int_lit_carrier(&mut env, int).unwrap();
    // Byte rows need the UInt8 carrier.
    assert!(register_literal_operation(&mut env, add8, L::AddUint8).is_err());
    // Carrier shape: widening and narrowing swapped, an operation as the
    // type, the same operation twice.
    assert!(register_uint8_literal_carrier(&mut env, uint8, narrow, widen).is_err());
    assert!(register_uint8_literal_carrier(&mut env, widen, widen, narrow).is_err());
    assert!(register_uint8_literal_carrier(&mut env, uint8, widen, widen).is_err());
    assert_eq!(env.uint8_literal_carrier(), None);
    register_uint8_literal_carrier(&mut env, uint8, widen, narrow).unwrap();
    assert!(
        register_uint8_literal_carrier(&mut env, uint8, widen, narrow).is_err(),
        "duplicate carrier"
    );
    // Row signatures: an Int row at a byte operation, a Bool row at an
    // Int-valued operation, a byte row at an Int operation.
    assert!(register_literal_operation(&mut env, add8, L::AddInt).is_err());
    assert!(register_literal_operation(
        &mut env,
        add,
        L::EqInt {
            true_id: t,
            false_id: fl
        }
    )
    .is_err());
    assert!(register_literal_operation(&mut env, add, L::WrappingAddUint8).is_err());
    // Only the carrier's own widening computes as uint8_to_int.
    assert!(register_literal_operation(&mut env, other_widen, L::Uint8ToInt).is_err());
    assert_eq!(env.literal_operation(add), None);
    assert_eq!(env.literal_operation(other_widen), None);
    register_literal_operation(&mut env, add, L::AddInt).unwrap();
    assert!(
        register_literal_operation(&mut env, add, L::SubInt).is_err(),
        "duplicate operation"
    );
    assert_eq!(env.literal_operation(add), Some(L::AddInt));
}

/// The `literal-op-bool-by-identity` fixture: `Bool'` declares `F'` first
/// and `T'` second; `eq_int' : Int → Int → Bool'`.
struct BoolFx {
    env: GlobalEnv,
    int: GlobalId,
    bool_: GlobalId,
    t: GlobalId,
    f: GlobalId,
    eq: GlobalId,
}

fn bool_fixture() -> BoolFx {
    let mut env = GlobalEnv::new();
    let (bool_, f, t) = two_constructor_bool(&mut env);
    let int = opaque_type(&mut env);
    register_checked_int_lit_carrier(&mut env, int).unwrap();
    let eq = op(
        &mut env,
        "eq_int",
        binary(int, Term::indformer(bool_, vec![])),
    );
    BoolFx {
        env,
        int,
        bool_,
        t,
        f,
        eq,
    }
}

impl BoolFx {
    fn register(&mut self, true_id: GlobalId, false_id: GlobalId) -> bool {
        register_literal_operation(&mut self.env, self.eq, L::EqInt { true_id, false_id }).is_ok()
    }

    fn certify(&mut self, eq_op: GlobalId, bool_true: GlobalId) -> bool {
        declare_deceq_certificate(&mut self.env, self.int, eq_op, self.bool_, bool_true).is_ok()
    }
}

// Seed `conversion/literal-op-bool-by-identity`, cases 1-7, each in a fresh
// environment.
#[test]
fn bool_results_follow_one_registered_truth_constructor() {
    // 1: no certificate; results by identity, not by position.
    let mut c = bool_fixture();
    assert!(c.register(c.t, c.f));
    let three = call2(c.eq, lit(3), lit(3));
    assert_eq!(
        whnf(&c.env, &Context::new(), &three),
        Term::constructor(c.t, vec![])
    );
    assert_eq!(
        whnf(&c.env, &Context::new(), &call2(c.eq, lit(3), lit(4))),
        Term::constructor(c.f, vec![])
    );
    // 2: certificate then agreeing op.
    let mut c = bool_fixture();
    assert!(c.certify(c.eq, c.t));
    assert!(c.register(c.t, c.f));
    // 3: certificate then disagreeing op: the op is refused.
    let mut c = bool_fixture();
    assert!(c.certify(c.eq, c.t));
    assert!(!c.register(c.f, c.t));
    assert_eq!(c.env.literal_operation(c.eq), None);
    // 4: disagreeing op then certificate: the certificate is refused.
    let mut c = bool_fixture();
    assert!(c.register(c.f, c.t));
    let decls = c.env.declarations().len();
    assert!(!c.certify(c.eq, c.t));
    assert_eq!(
        c.env.declarations().len(),
        decls,
        "a refused certificate admits nothing"
    );
    assert_eq!(c.env.deceq_cert(c.int), None);
    // 5: agreeing op then certificate.
    let mut c = bool_fixture();
    assert!(c.register(c.t, c.f));
    assert!(c.certify(c.eq, c.t));
    // 6: an ill-shaped certificate with bool_true = F' records nothing.
    let mut c = bool_fixture();
    let bad = op(
        &mut c.env,
        "bad",
        Term::pi(
            Term::const_(c.int, vec![]),
            Term::indformer(c.bool_, vec![]),
        ),
    );
    assert!(!c.certify(bad, c.f));
    assert!(c.register(c.t, c.f));
    assert_eq!(
        whnf(&c.env, &Context::new(), &call2(c.eq, lit(3), lit(3))),
        Term::constructor(c.t, vec![])
    );
    // 7: a non-distinct op registration records nothing.
    let mut c = bool_fixture();
    assert!(!c.register(c.f, c.f));
    assert!(c.certify(c.eq, c.t));
}

// Promise class: durable invariant. The `LeqInt` sibling of case 1 above:
// the fixture's Bool declares `False` at constructor position 0 and `True` at
// position 1, so a result chosen by constructor position rather than by the
// registered identities disagrees with this row in every case. MEASURED:
// `leq_int` on literal pairs below, equal to and above reduces to the
// registered `true_id`, `true_id` and `false_id`. CLAIMED: the `LeqInt`
// reducer selects its result by registered identity (spec 16 §2.2), on its
// own arm, independently of `EqInt`. THE GAP: one Bool with two
// constructors in one order; the other order is the existing
// `leq_int_literal_reduction` fixture.
#[test]
fn leq_results_follow_registered_identity_when_false_is_declared_first() {
    let mut c = bool_fixture();
    let leq = op(
        &mut c.env,
        "leq_int",
        binary(c.int, Term::indformer(c.bool_, vec![])),
    );
    register_literal_operation(
        &mut c.env,
        leq,
        L::LeqInt {
            true_id: c.t,
            false_id: c.f,
        },
    )
    .expect("LeqInt registers with distinct identities");
    for (left, right, expected) in [
        (lit(0), lit(1), c.t),
        (lit(-5), lit(-5), c.t),
        (lit(1), lit(0), c.f),
        (
            lit(big("340282366920938463463374607431768211456")),
            lit(-1),
            c.f,
        ),
    ] {
        let label = format!("leq_int {left:?} {right:?}");
        assert_eq!(
            whnf(&c.env, &Context::new(), &call2(leq, left, right)),
            Term::constructor(expected, vec![]),
            "{label}"
        );
    }
}

// Rollback purge (Architect `evt_4v8rjktn221cs`): a truth record keyed on a
// rolled-back Bool' must not refuse a fresh registration that reuses its ids.
#[test]
fn rollback_purges_truth_record_for_reused_ids() {
    let mut env = GlobalEnv::new();
    let int = opaque_type(&mut env);
    register_checked_int_lit_carrier(&mut env, int).unwrap();
    let mark = env_mark(&env);
    let declare = |env: &mut GlobalEnv| {
        let (bool_, f, t) = two_constructor_bool(env);
        let eq = op(env, "eq_int", binary(int, Term::indformer(bool_, vec![])));
        (bool_, f, t, eq)
    };
    let first = declare(&mut env);
    register_literal_operation(
        &mut env,
        first.3,
        L::EqInt {
            true_id: first.1,
            false_id: first.2,
        },
    )
    .unwrap();
    rollback_to_mark(&mut env, mark).unwrap();
    let second = declare(&mut env);
    assert_eq!(second, first, "the restored allocator reuses the ids");
    assert_eq!(env.truth_constructor(second.0), None);
    assert_eq!(env.literal_operation(second.3), None);
    register_literal_operation(
        &mut env,
        second.3,
        L::EqInt {
            true_id: second.2,
            false_id: second.1,
        },
    )
    .expect("no stale truth record survives the rollback");
}
