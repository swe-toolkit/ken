//! Decimal/Char DEMOTE→derived acceptance tests
//! (`conformance/surface/numbers/seed-decimal-char-demote.md`).
//!
//! Covers AC-D1/D2 (Decimal exact derivation, the F4 flip), AC-C1/C2/C3
//! (Char refinement, derived ops, Unicode scalar boundary behavior). AC-D3
//! (`Num`/`DecEq Decimal`
//! law instances) and `Ord Char` antisymmetry are re-homed to the
//! lawful-classes lane (Steward ruling) — not covered here. Pin-2 (`String`
//! → `Char` extraction computing the scalar proof) is deferred to the
//! extraction feature (Architect ruling, `evt_164tmsbevyk51`) — not covered
//! here either.
//!
//! Every case drives the REAL derived producer (`decimalAdd`/`decimalMul`/
//! `decimalEq`/`eqChar`/`leqChar`/`intToChar`, elaborated Ken definitions in
//! `ken-elaborator/src/decimal_char.rs`) via `elaborate_decl_v1` + typed `eval_checked` —
//! never a hand-fed expected value
//! ([[conformance-hand-feeds-the-deliverable]]).

#[path = "support/catalog_roots.rs"]
mod catalog_roots;

use ken_elaborator::{ElabEnv, ElabError, NumericLitVal, ObligationKind};
use ken_interp::eval::{eval_checked, EvalStore, EvalVal};
use ken_kernel::{convert, convert_type, infer, whnf, Context, Decl, Term};

/// Elaborate and evaluate a single top-level `view` declaration, seeding the
/// literal side-table from the elaborator's own `num_values` (never a
/// hand-built literal value).
fn eval_view(src: &str) -> EvalVal {
    eval_view_with_import(src, None)
}

fn eval_view_with_import(src: &str, imported: Option<&str>) -> EvalVal {
    let mut env = ElabEnv::new().expect("prelude init");
    if let Some(name) = imported {
        catalog_roots::load(&mut env, "Core.Classes.LawfulClasses");
        env.elaborate_file(&format!("import Core.Classes.LawfulClasses ({name})"))
            .expect("select the checked Char operation");
    }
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
        Some(Decl::Transparent { body, ty, .. }) => eval_checked(body, ty, &env.env, &mut store)
            .expect("admitted declaration erases through the typed evaluator"),
        other => panic!(
            "expected a checked Transparent def, got {:?}",
            other.map(|_| ())
        ),
    }
}

/// The value of `True` or `False`. Every `ElabEnv` registers the prelude in
/// the same order, so the constructor ids of one hold in the next.
fn bool_value(answer: bool) -> EvalVal {
    static IDS: std::sync::OnceLock<[ken_kernel::GlobalId; 2]> = std::sync::OnceLock::new();
    let [true_id, false_id] = *IDS.get_or_init(|| {
        let env = ElabEnv::new().expect("prelude init");
        [env.numeric_env.bool_true_id, env.numeric_env.bool_false_id]
    });
    ken_interp::bool_value(true_id, false_id, answer)
}

// Decimal's internal producer and non-canonical pair have no source route.
// Keep the exact checked operation by reading its pre-source ID before any
// package load, then kernel-check the operation on two representation pairs.
fn eval_decimal_binary(operation: &str, left: (i128, i128), right: (i128, i128)) -> EvalVal {
    let env = ElabEnv::new().expect("pre-source Decimal registry");
    let op_id = env.globals[operation];
    let pair_id = env.prelude_env.mkdecimalpair_id;
    let pair = |(coefficient, exponent): (i128, i128)| {
        Term::app(
            Term::app(
                Term::constructor(pair_id, vec![]),
                Term::IntLit(coefficient.into()),
            ),
            Term::IntLit(exponent.into()),
        )
    };
    let term = Term::app(
        Term::app(Term::const_(op_id, vec![]), pair(left)),
        pair(right),
    );
    let ty = infer(&env.env, &Context::new(), &term).expect("Decimal operation checks");
    eval_checked(
        &term,
        &ty,
        &env.env,
        &mut EvalStore::for_prelude(&env.prelude_env),
    )
    .expect("checked Decimal operation evaluates")
}

/// Extract `(coeff, exp)` from a `Decimal` `Ctor` value — never constructs
/// one, only inspects the real producer's output.
fn as_decimal(v: &EvalVal) -> (i64, i64) {
    match v {
        EvalVal::Ctor { args, .. } => {
            let coeff = match &args[0] {
                EvalVal::Int(n) => *n,
                other => panic!("expected Int coeff, got {:?}", other),
            };
            let exp = match &args[1] {
                EvalVal::Int(n) => *n,
                other => panic!("expected Int exp, got {:?}", other),
            };
            (coeff, exp)
        }
        other => panic!("expected a Decimal Ctor, got {:?}", other),
    }
}

// ── AC-D1/D2 — Decimal derivation is exact; the F4 flip (soundness) ────────

/// surface/numbers/decimal-mul-exact-flips-vs-saturating (soundness)
#[test]
fn decimal_mul_exact_flips_vs_saturating() {
    // Decimal(coeff=10^10, exp=0) * Decimal(coeff=10^10, exp=0):
    // coeff product 10^20 > i64::MAX (~9.22e18) — the old native
    // `mul_decimal` used `saturating_mul`, clamping to i64::MAX. The
    // derived `decimalMul` runs bignum `mul_int`, exact.
    let result = eval_decimal_binary("decimalMul", (10_000_000_000, 0), (10_000_000_000, 0));
    match &result {
        EvalVal::Ctor { args, .. } => {
            match &args[0] {
                EvalVal::BigInt(n) => {
                    assert_eq!(
                        n.to_string(),
                        "100000000000000000000",
                        "exact 10^20, no saturation"
                    );
                }
                EvalVal::Int(n) => panic!("10^20 must widen to BigInt, got Int({})", n),
                other => panic!("expected Int/BigInt coeff, got {:?}", other),
            }
            match &args[1] {
                EvalVal::Int(0) => {}
                other => panic!("expected exp Int(0), got {:?}", other),
            }
        }
        other => panic!("expected a Decimal Ctor, got {:?}", other),
    }
}

/// surface/numbers/decimal-eq-distinct-flips-vs-false-true (soundness) —
/// the F4 closure: two DISTINCT decimals that the old saturating
/// `decimal_eq` compared (wrongly) `True`.
#[test]
fn decimal_eq_distinct_flips_vs_false_true() {
    // a = Decimal(coeff=i64::MAX, exp=0); b = Decimal(coeff=i64::MAX, exp=1)
    // (b = 10 * a exactly: 92233720368547758070 vs 9223372036854775807).
    // Old `decimal_eq` aligned b's coeff via `saturating_mul(10)`, which
    // saturates to i64::MAX, then compared `i64::MAX == i64::MAX` -> true
    // (the F4 hole: two distinct decimals comparing equal). The derived
    // `decimalEq` aligns exactly via `decimalPow10`/`mul_int`, so this must
    // reduce to `false`.
    let result = eval_decimal_binary(
        "decimalEq",
        (9_223_372_036_854_775_807, 0),
        (9_223_372_036_854_775_807, 1),
    );
    assert_eq!(
        result,
        bool_value(false),
        "distinct decimals must compare unequal — the F4 saturating false-True hole must not recur"
    );
}

/// A same-value check on the same vector, aligned the other direction, to
/// confirm `decimalEq` isn't just accidentally always false.
#[test]
fn decimal_eq_same_value_both_alignments_true() {
    let result = eval_decimal_binary(
        "decimalEq",
        (9_223_372_036_854_775_807, 1),
        (92_233_720_368_547_758_070, 0),
    );
    assert_eq!(
        result,
        bool_value(true),
        "9223372036854775807 * 10^1 (as coeff 9223372036854775807, exp 1) \
         must equal the same value spelled as (coeff 92233720368547758070, exp 0)"
    );
}

/// Sanity: `decimalAdd` at the same exponent needs no alignment.
#[test]
fn decimal_add_same_exponent() {
    let result = eval_decimal_binary("decimalAdd", (1, 0), (2, 0));
    assert_eq!(as_decimal(&result), (3, 0));
}

// ── AC-C1 — Char refinement (soundness) ─────────────────────────────────────

/// surface/numbers/char-excludes-surrogates (soundness)
///
/// Promise class: durable invariant.
/// MEASURED: a valid character literal elaborates, while the surrogate escape
/// is an `InvalidEscape` with the exact scalar-specific diagnostic.
/// CLAIMED: the character-literal route excludes surrogate code points.
/// THE GAP: this pins only the literal route; it does not establish named
/// refinement introductions.
#[test]
fn char_literal_rejects_surrogate_escape() {
    let mut env = ElabEnv::new().expect("prelude init");
    env.elaborate_decl_v1("const a : Char = 'a'")
        .expect("a valid scalar character literal elaborates as Char");

    let error = env
        .elaborate_decl_v1(r"const b : Char = '\u{D800}'")
        .expect_err("a surrogate character escape must be rejected");
    assert!(
        matches!(
            &error,
            ElabError::InvalidEscape { reason, .. }
                if reason == "unicode escape is not a valid scalar value"
        ),
        "surrogate rejection must identify the invalid scalar: {error:?}"
    );
    assert_eq!(
        error.to_string(),
        "invalid escape at 18-26: unicode escape is not a valid scalar value"
    );
}

/// surface/numbers/char-expected-integer-literal-scalar-boundary (soundness)
///
/// Promise class: durable invariant. MEASURED: each expected-Char integer
/// literal emits its own checked isScalar goal; D800 remains an open hole,
/// while D7FF is discharged. CLAIMED: introducing Char from an integer never
/// silently accepts a surrogate as a proved scalar. THE GAP: these two
/// boundary values do not exhaust every Int-to-Char introduction route.
#[test]
fn expected_char_integer_literals_report_scalar_boundary() {
    let mut env = ElabEnv::new().expect("prelude init");
    let is_scalar = Term::const_(env.globals["isScalar"], vec![]);
    for (source, codepoint, must_stay_open) in [
        ("const char_D800 : Char = 55296", 55296, true),
        ("const char_D7FF : Char = 55295", 55295, false),
    ] {
        let result = env
            .elaborate_decl_v1(source)
            .unwrap_or_else(|error| panic!("{source}: {error:?}"));
        let [obligation] = result.obligations.as_slice() else {
            panic!(
                "{source}: expected one scalar-introduction goal, got {:?}",
                result.obligations
            );
        };
        assert!(matches!(
            obligation.kind,
            ObligationKind::RefinementIntroduction
        ));
        assert_eq!(
            obligation.goal_closed,
            Term::app(is_scalar.clone(), Term::IntLit(codepoint.into())),
            "{source}: the obligation must constrain this codepoint"
        );
        assert_eq!(
            env.is_open_hole(obligation.hole_id),
            must_stay_open,
            "{source}: surrogate remains open; adjacent scalar discharges"
        );
    }
}

/// surface/numbers/char-excludes-surrogates (Int-expression route, soundness)
///
/// Promise class: durable invariant. MEASURED: a free Int converted to Char
/// creates an open isScalar n goal under its binder, whereas a guarded
/// intToChar result is reused and its closed fallback is discharged.
/// CLAIMED: a function result of Char cannot silently treat every Int as
/// scalar. THE GAP: the guarded control tests this Option/Char path, not
/// arbitrary user-defined guards or every way to construct a Char.
#[test]
fn int_expression_at_char_result_reports_scalar_obligation() {
    let mut env = ElabEnv::new().expect("prelude init");
    catalog_roots::load(&mut env, "Core.Classes.LawfulClasses");
    env.elaborate_file("import Core.Classes.LawfulClasses (intToChar)")
        .expect("select the checked scalar conversion");
    let raw = env
        .elaborate_decl_v1("fn toC (n : Int) : Char = n")
        .expect("free Int introduction is checked with a visible obligation");
    let [obligation] = raw.obligations.as_slice() else {
        panic!(
            "toC: expected one scalar-introduction goal, got {:?}",
            raw.obligations
        );
    };
    assert!(matches!(
        obligation.kind,
        ObligationKind::RefinementIntroduction
    ));
    assert_eq!(
        obligation.goal_closed,
        Term::pi(
            Term::const_(env.globals["Int"], vec![]),
            Term::app(Term::const_(env.globals["isScalar"], vec![]), Term::var(0))
        ),
        "toC must require isScalar of its free n under the function binder"
    );
    assert!(
        env.is_open_hole(obligation.hole_id),
        "isScalar n is not proved"
    );

    let guarded = env
        .elaborate_decl_v1(
            "fn toC_guarded (n : Int) : Char = match (intToChar n) { Some c |-> c ; None |-> 65 }",
        )
        .expect("the prelude's guarded conversion can return a checked Char");
    let [fallback] = guarded.obligations.as_slice() else {
        panic!(
            "guarded Char fallback must introduce one goal: {:?}",
            guarded.obligations
        );
    };
    assert!(matches!(
        fallback.kind,
        ObligationKind::RefinementIntroduction
    ));
    assert!(
        !env.is_open_hole(fallback.hole_id),
        "the 65 fallback closes; the Some arm reuses intToChar's checked Char"
    );
}

/// surface/numbers/char-is-isscalar-refinement (soundness)
#[test]
fn char_is_isscalar_refinement() {
    // `Char` is a checked subset pair; its Ω proof erases at the typed
    // interpreter boundary, leaving the Int codepoint as a runtime value.
    let result = eval_view("const t : Char = 65");
    assert_eq!(result, EvalVal::Int(65));
}

// ── AC-C2 — derived Char ops over the projection (soundness) ───────────────

/// surface/numbers/char-eq-and-ord-on-projection (soundness)
#[test]
fn char_eq_and_ord_on_projection() {
    assert_eq!(eval_view("const t = eqChar 65 65"), bool_value(true));
    assert_eq!(eval_view("const t = eqChar 65 66"), bool_value(false));
    // The order PAIR (accept a<=b while reject b<=a) — a single accept is
    // green-vs-green under an orientation flip.
    assert_eq!(eval_view_with_import("const t = leqChar 65 66", Some("leqChar")), bool_value(true));
    assert_eq!(eval_view_with_import("const t = leqChar 66 65", Some("leqChar")), bool_value(false));
    assert_eq!(eval_view_with_import("const t = charToInt 65", Some("charToInt")), EvalVal::Int(65));
}

// AC-C3 — surrogate/OOR reject, flips vs inRangeBool := True (soundness)

/// surface/numbers/int-to-char-rejects-surrogate-and-oor (soundness)
///
/// Replaces the source-text oracle in
/// `docs/program/issues/TEST-SOURCE-TEXT-ORACLE-RETIRE.md`, item 13.
/// Promise class: normative compatibility vector.
///
/// MEASURED: the real `intToChar` elaboration and evaluator produce the `Some`
/// or `None` constructor at each codepoint. CLAIMED: the row's surrogate and
/// out-of-range cases reject while U+0041 accepts. THE GAP: this vector covers
/// these edges, not every interior value or negative integer.
#[test]
fn int_to_char_unicode_scalar_boundaries() {
    let cases = [
        (0xD7FF_u32, true),
        (0xE000, true),
        (0xD800, false),
        (0xDFFF, false),
        (0x10FFFF, true),
        (0x110000, false),
        (0x41_u32, true),
    ];
    for (codepoint, accepted) in cases {
        let result = eval_view_with_import(&format!("const t = intToChar {codepoint}"), Some("intToChar"));
        let is_some = match result {
            EvalVal::Ctor { args, .. } if args.len() == 2 => true,
            EvalVal::Ctor { args, .. } if args.len() == 1 => false,
            other => panic!("intToChar U+{codepoint:04X} must return Option, got {other:?}"),
        };
        assert_eq!(
            is_some, accepted,
            "intToChar U+{codepoint:04X} accept/reject boundary"
        );
    }
}

/// surface/numbers/char-deceq-collapses-on-codepoint (soundness, hard-AC)
///
/// Replaces the source-text oracle in
/// `docs/program/issues/TEST-SOURCE-TEXT-ORACLE-RETIRE.md`, item 13 (structural half).
/// Promise class: durable invariant. MEASURED: `isScalar 97` is Ω-sorted, and
/// two distinct neutral proofs of it are definitionally equal in the kernel.
/// CLAIMED: `isScalar` is proof-irrelevant, so no scalar proof can distinguish
/// two `Char`s with one codepoint. THE GAP: only codepoint 97 is instantiated;
/// `Char` itself is a checked pair, so the value half is pinned by the eqChar test.
#[test]
fn is_scalar_proofs_are_irrelevant() {
    let mut env = ElabEnv::new().expect("prelude init");
    let empty = Context::new();
    let int97 = Term::IntLit(97u32.into());
    let is_scalar = Term::const_(env.globals["isScalar"], vec![]);
    let pred = Term::app(is_scalar, int97.clone());

    let pred_sort = infer(&env.env, &empty, &pred).expect("isScalar 97 is well typed");
    let reduced_pred_sort = whnf(&env.env, &empty, &pred_sort);
    let omega_sort = match &reduced_pred_sort {
        Term::Omega(level) => Term::Omega(level.clone()),
        other => panic!("isScalar 97 must reduce to an Ω sort, got {other:?}"),
    };
    assert!(convert_type(&env.env, &empty, &pred_sort, &omega_sort));

    let mut ctx = Context::new();
    ctx.push(pred.clone());
    ctx.push(pred.clone());
    let proof_left = Term::var(1);
    let proof_right = Term::var(0);
    let proof_left_ty = infer(&env.env, &ctx, &proof_left).expect("left proof variable");
    let proof_right_ty = infer(&env.env, &ctx, &proof_right).expect("right proof variable");
    assert!(convert_type(&env.env, &ctx, &proof_left_ty, &pred));
    assert!(convert_type(&env.env, &ctx, &proof_right_ty, &pred));
    assert!(
        convert(&env.env, &ctx, &pred, &proof_left, &proof_right),
        "distinct neutral proofs of an Ω predicate must convert"
    );

    env.elaborate_decl("fn tag97 (c : Int) : Type 0 = Bool")
        .expect("Type-sorted fixture predicate elaborates");
    let type_pred = Term::app(Term::const_(env.globals["tag97"], vec![]), int97);
    let type_sort =
        infer(&env.env, &empty, &type_pred).expect("Type-sorted fixture predicate is well typed");
    let reduced_type_sort = whnf(&env.env, &empty, &type_sort);
    assert!(
        matches!(&reduced_type_sort, Term::Type(_)),
        "fixture predicate must be Type-sorted, got {reduced_type_sort:?}"
    );

    let mut type_ctx = Context::new();
    type_ctx.push(type_pred.clone());
    type_ctx.push(type_pred.clone());
    assert!(
        !convert(
            &env.env,
            &type_ctx,
            &type_pred,
            &Term::var(1),
            &Term::var(0)
        ),
        "distinct neutral Bool values must remain proof-relevant"
    );
}

/// Value-consequence of pin 1: `eqChar` (which routes through `eq_int` on
/// the projection, per pin 1's payoff) agrees with direct `Int` equality —
/// observable only because `IsTrue` is proof-irrelevant so no separate
/// scalar-proof component can desync the comparison.
#[test]
fn char_deceq_pin1_value_consequence() {
    assert_eq!(eval_view("const t = eqChar 97 97"), bool_value(true));
}
