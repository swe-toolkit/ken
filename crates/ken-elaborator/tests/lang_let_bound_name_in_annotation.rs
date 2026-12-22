//! A written type inside a `let` body is classified knowing the values of the
//! enclosing `let` binders, as `18-judgments.md` §2 (Let-Check) checks the body
//! itself. Sources are inline, so no row reads a repository file.
//!
//! Residual: a `let` whose own annotation needs an earlier binder's value, such
//! as `g : Equal o x y → Type = λe. Bool` under `o : Type = Bool`, records no
//! value for `g`, so a later annotation that needs `g`'s value is still refused.
//!
//! Promise class of every row: durable invariant.

use ken_elaborator::{ElabEnv, ElabError};

/// The theorem `name`: `Equal Bool x y`, proved from `h` by `body`.
fn theorem(name: &str, body: &str) -> String {
    format!(
        "theorem {name} (x : Bool) (y : Bool) (h : Equal Bool x y) : Equal Bool x y =\n  {body}"
    )
}

fn accepted(env: &mut ElabEnv, source: &str) {
    if let Err(error) = env.elaborate_file(source) {
        panic!("{source}: {error:?}");
    }
}

/// The source text a kernel refusal points at.
fn refused_span<'s>(env: &mut ElabEnv, source: &'s str) -> &'s str {
    match env.elaborate_file(source) {
        Err(ElabError::KernelRejected { span, .. }) => &source[span.start..span.end],
        Err(error) => panic!("{source}: {error:?}"),
        Ok(_) => panic!("accepted: {source}"),
    }
}

#[test]
fn a_let_bound_type_name_stands_for_its_value_in_a_later_written_type() {
    // AC-1. MEASURED: with `o : Type = Bool`, `Equal o x y` is accepted at
    // `x y : Bool` as a later annotation, as an ascription, with a `λ` or a
    // `Bool` match between the `let` and the annotation, and as an ascription
    // where a nested match has solved one index against another. The last is
    // classified in a context rebuilt with the match's premises. CLAIMED:
    // classifying a written type uses the enclosing `let` values, whatever
    // binders lie between. THE GAP: in such a branch the type of a later
    // binding, rather than an ascription, is refused by a separate check.
    let mut env = ElabEnv::new().expect("prelude");
    for source in [
        theorem(
            "later_annotation",
            "let o : Type = Bool; p : Equal o x y = h in p",
        ),
        theorem("ascription", "let o : Type = Bool in (h : Equal o x y)"),
        "theorem under_lambda (x : Bool) (y : Bool) : Equal Bool x y → Equal Bool x y =\n  \
         let o : Type = Bool in λh. let p : Equal o x y = h in p"
            .to_string(),
        "theorem in_match (b : Bool) (x : Bool) (y : Bool) (h : Equal Bool x y) : Equal Bool x y =
  let o : Type = Bool in match b {
    True ↦ let p : Equal o x y = h in p;
    False ↦ let p : Equal o x y = h in p
  }"
        .to_string(),
        "data Fin : Nat → Type where {
  FZero : (n : Nat) → Fin (Suc n);
  FSuc : (n : Nat) → Fin n → Fin (Suc n)
}
theorem in_indexed (n : Nat) (i : Fin n) (j : Fin n) (x : Bool) (y : Bool) (h : Equal Bool x y)
    : Equal Bool x y =
  match i {
    FZero m ↦ match j { FZero _ ↦ let o : Type = Bool in (h : Equal o x y); FSuc _ l ↦ h };
    FSuc m k ↦ match j { FZero _ ↦ h; FSuc _ l ↦ let o : Type = Bool in (h : Equal o x y) }
  }"
        .to_string(),
    ] {
        accepted(&mut env, &source);
    }
}

#[test]
fn a_let_bound_name_may_stand_for_the_universe_that_classifies_a_type() {
    // MEASURED: `o : U` is accepted as a type when `U : Type 1 = Type 0`.
    // Without `U`'s value the kernel does not fail here: it answers that `o` is
    // classified by `U`. CLAIMED: that answer is not taken as a refusal either.
    let mut env = ElabEnv::new().expect("prelude");
    accepted(
        &mut env,
        "fn f (x : Bool) : Bool = let U : Type 1 = Type 0; o : U = Bool; p : o = x in p",
    );
}

#[test]
fn a_written_type_that_is_wrong_at_the_let_value_is_refused_where_it_is_written() {
    // AC-1. MEASURED: `Equal o x y` with `o : Type = Nat`, and `Triple o` where
    // two parameters are needed, are kernel refusals at that annotation. The
    // second must be refused before its `match` is compiled, which panics on an
    // under-applied family. CLAIMED: a `let` value admits only what it makes
    // well-formed, and the refusal still comes before match compilation.
    let mut env = ElabEnv::new().expect("prelude");
    let at_nat = theorem("at_nat", "let o : Type = Nat; p : Equal o x y = h in p");
    assert_eq!(refused_span(&mut env, &at_nat), "Equal o x y");

    accepted(
        &mut env,
        "data Triple (s : Type) (f : Type) : Type where {
  MkTriple : Int → s → f → Triple s f;
  Other : f → Triple s f
}",
    );
    let under_applied = "fn f (p : Result (Triple Bool Bool) Int) : Int =
  let o : Type = Bool in
  let q : Result (Triple o) Int = p in
  match q { Err (MkTriple n _ _) ↦ n; Err (Other _) ↦ (1 : Int); Ok n ↦ n }";
    assert_eq!(
        refused_span(&mut env, under_applied),
        "Result (Triple o) Int"
    );
}

#[test]
fn a_wrong_let_value_is_not_blamed_on_a_written_type_that_never_uses_it() {
    // MEASURED: with the ill-typed `n : Nat = b`, the program is refused, but
    // not at `Equal o x y`, which mentions `o` alone. CLAIMED: classifying a
    // written type depends only on the `let` values it uses.
    let mut env = ElabEnv::new().expect("prelude");
    let source =
        "theorem t (b : Bool) (x : Bool) (y : Bool) (h : Equal Bool x y) : Equal Bool x y =
  let n : Nat = b; o : Type = Bool; p : Equal o x y = h in p";
    assert_ne!(refused_span(&mut env, source), "Equal o x y");
}

#[test]
fn a_let_value_that_needs_no_unfolding_to_classify_keeps_its_verdict() {
    // AC-1 controls: these verdicts predate the repair and cannot show it.
    // MEASURED: `p : o` and `p : Equal Bool z y` with `z : Bool = x` are
    // accepted; the same with `z : Bool = y` is refused.
    let mut env = ElabEnv::new().expect("prelude");
    accepted(
        &mut env,
        "fn f (x : Bool) : Bool = let o : Type = Bool; p : o = x in p",
    );
    accepted(
        &mut env,
        &theorem(
            "right_value",
            "let z : Bool = x; p : Equal Bool z y = h in p",
        ),
    );
    let wrong = theorem(
        "wrong_value",
        "let z : Bool = y; p : Equal Bool z y = h in p",
    );
    refused_span(&mut env, &wrong);
}
