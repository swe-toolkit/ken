//! A written type inside a `let` body is classified knowing the values of the
//! enclosing `let` binders, as `18-judgments.md` §2 (Let-Check) checks the body
//! itself. Sources are inline, so no row reads a repository file.
//!
//! Residuals, each refused: an obligation posed after a `let` whose type needs
//! an earlier `let` value; `Refl` at a goal that is a `let`-bound proposition's
//! name; a match that omits an arm only the `let` value makes impossible.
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
    // binders lie between. THE GAP: the types of later bindings in such
    // a branch are measured by the indexed-branch row below.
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

const VEC: &str = "data Vec (a : Type) : Nat → Type where {
  VNil : Vec a Zero;
  VCons : (n : Nat) → a → Vec a n → Vec a (Suc n)
}";

/// Accept every program and refuse each with `right` replaced by `wrong`.
/// Returns each refused source with its error.
fn only_at_the_right_value(
    prelude: &[&str],
    rows: &[(&str, &str, &str)],
) -> Vec<(String, ElabError)> {
    let mut refused = Vec::new();
    let mut env = ElabEnv::new().expect("prelude");
    for source in prelude {
        accepted(&mut env, source);
    }
    for (source, right, wrong) in rows {
        assert!(source.contains(right), "no {right} in {source}");
        let mut twin = ElabEnv::new().expect("prelude");
        for source in prelude {
            accepted(&mut twin, source);
        }
        let changed = source.replace(right, wrong);
        let Err(error) = twin.elaborate_file(&changed) else {
            panic!("accepted: {changed}");
        };
        refused.push((changed, error));
        accepted(&mut env, source);
    }
    refused
}

#[test]
fn refl_proves_an_equation_that_holds_by_a_let_value() {
    // MEASURED: `Refl` proves `Equal Bool z x` when `z` is `x`, directly,
    // through a second `let`, and in an indexed branch; when `z` is `y` the
    // written `Refl` is refused. CLAIMED: `Refl` compares its sides knowing the
    // `let` values, and asking again with them neither accepts a wrong goal nor
    // moves its refusal to the declaration's final check.
    let refused = only_at_the_right_value(
        &[VEC],
        &[
            (
                "theorem direct (x : Bool) (y : Bool) : Equal Bool x x =
  let z : Bool = x in let p : Equal Bool z x = Refl in p",
                "z : Bool = x",
                "z : Bool = y",
            ),
            (
                "theorem chained (x : Bool) (y : Bool) : Equal Bool x x =
  let z : Bool = x; w : Bool = z; p : Equal Bool x w = Refl in p",
                "z : Bool = x",
                "z : Bool = y",
            ),
            (
                "theorem in_branch (n : Nat) (v : Vec Bool n) (x : Bool) (y : Bool) : Equal Bool x x =
  let z : Bool = x in match v {
    VNil ↦ let p : Equal Bool z x = Refl in p;
    VCons m b rest ↦ let p : Equal Bool z x = Refl in p
  }",
                "z : Bool = x",
                "z : Bool = y",
            ),
        ],
    );
    for (source, error) in &refused {
        match error {
            ElabError::TypeMismatch { span, reason } => {
                assert!(reason.contains("not convertible"), "{source}: {reason}");
                assert_eq!(&source[span.start..span.end], "Refl", "{source}");
            }
            other => panic!("{source}: {other:?}"),
        }
    }
}

#[test]
fn an_indexed_branch_is_checked_with_the_enclosing_let_values() {
    // MEASURED: a later `let` typed through `o : Type = Bool` is accepted in
    // the branches of a match on `Vec`, of a match nested in one, and in a
    // nested branch that itself binds `o`; each is refused at `Nat`. CLAIMED:
    // the kernel checks made while an indexed match is compiled know the
    // enclosing `let` values.
    let (right, wrong) = ("o : Type = Bool", "o : Type = Nat");
    only_at_the_right_value(
        &[VEC],
        &[
            (
                "theorem equation (n : Nat) (v : Vec Bool n) (x : Bool) (y : Bool)
    (h : Equal Bool x y) : Equal Bool x y =
  let o : Type = Bool in match v {
    VNil ↦ let p : Equal o x y = h in p;
    VCons m b rest ↦ let p : Equal o x y = h in p
  }",
                right,
                wrong,
            ),
            (
                "fn field (n : Nat) (v : Vec Bool (Suc n)) : Bool =
  let o : Type = Bool in match v {
    VCons m b rest ↦ let r : Vec o m = rest in let c : o = b in c
  }",
                right,
                wrong,
            ),
            (
                "theorem nested (n : Nat) (v : Vec Bool n) (w : Vec Bool n) (x : Bool) (y : Bool)
    (h : Equal Bool x y) : Equal Bool x y =
  let o : Type = Bool in match v {
    VNil ↦ match w { VNil ↦ let p : Equal o x y = h in p };
    VCons m b rest ↦ match rest {
      VNil ↦ let p : Equal o x y = h in p;
      VCons k c more ↦ let q : Vec o k = more; p : Equal o x y = h in p
    }
  }",
                right,
                wrong,
            ),
            (
                "theorem inner_let (n : Nat) (v : Vec Bool n) (w : Vec Bool n) (x : Bool) (y : Bool)
    (h : Equal Bool x y) : Equal Bool x y =
  match v {
    VNil ↦ match w { VNil ↦ let o : Type = Bool; p : Equal o x y = h in p };
    VCons m b r ↦ match w { VCons m2 c s ↦ let o : Type = Bool; p : Equal o x y = h in p }
  }",
                right,
                wrong,
            ),
        ],
    );
}

#[test]
fn a_let_whose_own_type_needs_an_earlier_value_still_has_a_value() {
    // MEASURED: `Equal (g h) x y` is accepted when `g` returns `Bool`, where
    // `g`'s type is well formed only by `o`'s value; refused when `g` returns
    // `Nat` or `o` is `Nat`. CLAIMED: a later annotation knows `g`'s value.
    let source = theorem(
        "value_of_g",
        "let o : Type = Bool; g : Equal o x y → Type = λe. Bool; p : Equal (g h) x y = h in p",
    );
    only_at_the_right_value(&[], &[(&source, "λe. Bool", "λe. Nat")]);
    only_at_the_right_value(&[], &[(&source, "o : Type = Bool", "o : Type = Nat")]);
}

#[test]
fn a_condition_is_a_bool_by_a_let_value() {
    // MEASURED: `c : o` is a condition when `o` is `Bool`, not when it is
    // `Nat`. CLAIMED: the condition check goes through the same gateway.
    only_at_the_right_value(
        &[],
        &[(
            "fn f (b : Bool) (n : Nat) : Bool = let o : Type = Bool; c : o = b in if c then False else True",
            "o : Type = Bool; c : o = b",
            "o : Type = Nat; c : o = n",
        )],
    );
}
