//! A numeric literal checked at a type that gives it no meaning is refused by
//! the elaborator at the literal, when that type's head can no longer change.
//! Spec 35 §4, §4.1, §4.2; 39 §3. Sources are inline, so no row reads a
//! repository file.
//!
//! Residual: inside a `let` or a branch, a type stuck on a variable is left to
//! the kernel, which knows the binder's value or the scrutinee's constructor.
//! The kernel refuses a literal that does not fit its context there, at the
//! whole declaration; `a_literal_that_does_not_fit_a_stuck_context_is_refused`
//! holds that case. It does not see an ascription, which is erased, so a wrong
//! one at a stuck type is not reported when the literal fits its context.
//!
//! Promise class: durable invariant, except that the rows at `Nat` and at a
//! refinement of `Nat` are transition sentinels. The literal classes of 35 §4.2
//! may give `Nat` a literal form, and landing them retires those rows.

use ken_elaborator::{ElabEnv, ElabError};
use ken_kernel::KernelError;

fn prelude() -> ElabEnv {
    ElabEnv::new().expect("prelude")
}

fn accepted(env: &mut ElabEnv, source: &str) {
    if let Err(error) = env.elaborate_file(source) {
        panic!("{source}: {error:?}");
    }
}

/// Require a type error whose span is exactly the one occurrence of `literal`.
/// The rows of a test share `env` to save building the prelude for each.
fn refused_at(env: &mut ElabEnv, source: &str, literal: &str) {
    assert_eq!(
        source.matches(literal).count(),
        1,
        "one {literal}: {source}"
    );
    let start = source.find(literal).expect("the literal");
    match env.elaborate_file(source) {
        Err(ElabError::TypeMismatch { span, .. }) => assert_eq!(
            (span.start, span.end),
            (start, start + literal.len()),
            "the refusal is at the literal: {source}"
        ),
        Err(error) => panic!("{source}: {error:?}"),
        Ok(_) => panic!("accepted: {source}"),
    }
}

#[test]
fn an_integer_literal_at_nat_is_refused_at_the_literal() {
    // AC-1. MEASURED: an integer literal is a type error at its own span when
    // it is ascribed `Nat`, is the body of a `Nat` constant or function, or is
    // an argument or a match arm of type `Nat`; `0` is refused too, and `Zero`
    // is accepted. The ascription is refused where the context wants an `Int`
    // as well, although erasing it would leave a well-typed term. CLAIMED: a
    // checked literal never reaches the kernel at `Nat`.
    let mut env = prelude();
    accepted(&mut env, "const zero : Nat = Zero");
    for (source, literal) in [
        ("const nine_places : Nat = (9 : Nat)", "9"),
        ("const x : Int = (9 : Nat)", "9"),
        ("const nine_places : Nat = 9", "9"),
        ("fn nine (u : Nat) : Nat = 9", "9"),
        ("const z : Nat = 0", "0"),
        ("const ten : Nat = Suc 9", "9"),
        (
            "fn f (n : Nat) : Nat = match n { Zero ↦ 9; Suc m ↦ m }",
            "9",
        ),
    ] {
        refused_at(&mut env, source, literal);
    }
}

#[test]
fn an_integer_literal_at_another_type_is_refused_at_the_literal() {
    // AC-1. MEASURED: the same error at an inductive, a user inductive, an
    // applied former, an opaque type, two numeric types whose literals have
    // another form, a function type and a type variable. CLAIMED: the refusal
    // is not keyed on `Nat`. THE GAP: these types, not every one.
    let mut env = prelude();
    for source in [
        "const x : Bool = 9",
        "data Peano = Z | S Peano\nconst x : Peano = 9",
        "const x : List Nat = 9",
        "const x : String = 9",
        "const x : Float = 9",
        "const x : Decimal = 9",
        "const x : Nat → Nat = 9",
        "fn f (a : Type) (x : a) : a = 9",
    ] {
        refused_at(&mut env, source, "9");
    }
}

#[test]
fn a_refinement_admits_a_literal_as_its_carrier_does() {
    // MEASURED: `9` is accepted at a refinement of `Int` and refused at the
    // same refinement of `Nat`. CLAIMED: the check reads the carrier.
    let mut env = prelude();
    accepted(&mut env, "const refined : {n : Int | Equal Int n n} = 9");
    refused_at(&mut env, "const x : {n : Nat | Equal Nat n n} = 9", "9");
}

#[test]
fn every_literal_form_is_refused_where_it_has_no_meaning() {
    // AC-1. MEASURED: each lexical form of 35 §4.1 is accepted at its own type
    // and refused, at the whole literal, at another. CLAIMED: the refusal
    // covers every numeric form, not only bare integers.
    let mut env = prelude();
    for (row, (literal, own, others)) in [
        ("0xFF", "Int", ["Nat", "Float"]),
        ("9.5", "Float", ["Nat", "Int"]),
        ("1e-9", "Float", ["Nat", "Int"]),
        ("0x1p-3", "Float", ["Nat", "Decimal"]),
        ("19.99d", "Decimal", ["Nat", "Float"]),
        ("1.5f32", "Float32", ["Nat", "Float"]),
    ]
    .into_iter()
    .enumerate()
    {
        accepted(&mut env, &format!("const own{row} : {own} = {literal}"));
        for other in others {
            refused_at(&mut env, &format!("const x : {other} = {literal}"), literal);
        }
    }
}

#[test]
fn a_literal_is_accepted_where_its_type_admits_it() {
    // AC-1 controls. MEASURED: `9` is accepted at `Int`, `Int64` and `Char`, at
    // an alias of `Int`, and at a computed type in the branch and the argument
    // where it reduces to `Int`; it is refused in the branch where the same
    // type reduces to `Nat`. CLAIMED: the check compares types up to
    // conversion, not by their spelling.
    let mut env = prelude();
    for source in [
        "const int : Int = 9",
        "const int64 : Int64 = 9",
        "const char : Char = 9",
        "const Count : Type = Int\nconst alias : Count = 9",
        "fn T (b : Bool) : Type = match b { True ↦ Int; False ↦ Nat }",
        "fn branch (b : Bool) : T b = match b { True ↦ 9; False ↦ Zero }",
        "fn g (b : Bool) (x : T b) : Nat = Zero\nconst argument : Nat = g True 9",
    ] {
        accepted(&mut env, source);
    }
    refused_at(
        &mut env,
        "fn f (b : Bool) : T b = match b { True ↦ 8; False ↦ 9 }",
        "9",
    );
}

#[test]
fn a_literal_outside_a_fixed_width_keeps_its_range_error() {
    // AC-1 control. MEASURED: `255` is accepted at `UInt8`, and `256` is the
    // range error at the literal. CLAIMED: a type that admits the form but not
    // the value is reported as before.
    let mut env = prelude();
    accepted(&mut env, "const byte : UInt8 = 255");
    match env.elaborate_file("const x : UInt8 = 256") {
        Err(ElabError::FixedWidthLiteralOutOfRange { span, .. }) => {
            assert_eq!((span.start, span.end), (18, 21));
        }
        Err(error) => panic!("{error:?}"),
        Ok(_) => panic!("256 accepted at UInt8"),
    }
}

#[test]
fn a_type_that_reduces_only_where_the_kernel_checks_it_admits_a_literal() {
    // MEASURED: a literal is accepted at a type that names a `let` binder, at a
    // type stuck on the scrutinee of the enclosing match or `if`, and at a
    // refinement of a refinement. A rigid head inside a `let` or a branch is
    // still refused at the literal. CLAIMED: the refusal reads a head that
    // cannot change, so it refuses no literal whose type would become its own.
    // THE GAP: these forms, not every one.
    let mut env = prelude();
    for source in [
        "const ascribed : Int = let T : Type = Int in (9 : T)",
        "const unannotated : Int = let T = Int in (9 : T)",
        "const binder : Int = let T : Type = Int in let y : T = 9 in y",
        "const float : Float = let T : Type = Float in (9.5 : T)",
        "fn T (b : Bool) : Type = match b { True ↦ Int; False ↦ Nat }",
        "const value : Int = let b : Bool = True in (9 : T b)",
        "fn scrutinee (b : Bool) : Int = match b { True ↦ (9 : T b); False ↦ 0 }",
        "fn g (b : Bool) : Int = if b then (9 : T b) else 0",
        "const nested : {m : {n : Int | Equal Int n n} | Equal Int 1 1} = 9",
        "const nested_byte : {m : {n : UInt8 | Equal UInt8 n n} | Equal Int 1 1} = 9",
    ] {
        accepted(&mut env, source);
    }
    for source in [
        "const x : Nat = let y : Int = 1 in 9",
        "fn f (b : Bool) : Nat = match b { True ↦ 9; False ↦ Zero }",
        "const x : {m : {n : Nat | Equal Nat n n} | Equal Int 1 1} = 9",
    ] {
        refused_at(&mut env, source, "9");
    }
}

/// A type that is `Int` at `True`, and a test of an `Int` against a literal.
const STUCK_TYPES: &str = "\
fn T (b : Bool) : Type = match b { True ↦ Int; False ↦ Nat }
fn zero (n : Int) : Bool = match n { 0 ↦ True; _ ↦ False }
";

#[test]
fn a_literal_pattern_branch_admits_a_literal_at_its_stuck_type() {
    // MEASURED: in the `0` branch of a literal match on `n`, `9` is accepted at
    // `T (zero n)`, which is `Int` only once `n` is known to be `0`; at `Nat`
    // the same branch refuses it at the literal. CLAIMED: a literal-pattern
    // branch defers a stuck type as a constructor branch does. THE GAP: one
    // literal pattern, and the ascription is erased, so the row shows that the
    // literal is not refused, not that the kernel found the type to be `Int`.
    let mut env = prelude();
    accepted(&mut env, STUCK_TYPES);
    accepted(
        &mut env,
        "fn f (n : Int) : Int = match n { 0 ↦ (9 : T (zero n)); _ ↦ 1 }",
    );
    refused_at(
        &mut env,
        "fn g (n : Int) : Nat = match n { 0 ↦ 9; _ ↦ Zero }",
        "9",
    );
}

#[test]
fn a_literal_that_does_not_fit_a_stuck_context_is_refused() {
    // The residual named above. MEASURED: `9` is a type error where `Nat` is
    // wanted and the type at the literal is a `let` binder whose value is
    // `Nat`, or is `T b` in the branch where that is `Nat`; and where `T c` is
    // wanted in branches that say nothing about `c`. CLAIMED: leaving a stuck
    // type to the kernel accepts no ill-typed term. The rows take the refusal
    // from either layer, so a better report later keeps them green. THE GAP:
    // today the kernel reports these at the whole declaration.
    let mut env = prelude();
    accepted(&mut env, STUCK_TYPES);
    for source in [
        "const x : Nat = let U : Type = Nat in (9 : U)",
        "fn f (b : Bool) : Nat = match b { True ↦ Zero; False ↦ (9 : T b) }",
        "fn f (b : Bool) (c : Bool) : T c = match b { True ↦ 9; False ↦ 9 }",
    ] {
        match env.elaborate_file(source) {
            Err(
                ElabError::TypeMismatch { .. }
                | ElabError::KernelRejected {
                    error: KernelError::TypeMismatch { .. },
                    ..
                },
            ) => {}
            Err(error) => panic!("{source}: {error:?}"),
            Ok(_) => panic!("accepted: {source}"),
        }
    }
}
