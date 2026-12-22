//! KERNEL-CAST-REDUCE-INDUCTIVE-SCRUTINEE: a cast of a call computes when the
//! call does (`spec/10-kernel/16-observational.md` §3.2, §8.1(2)).
//!
//! Promise class: durable invariant. MEASURED: each theorem is a checked
//! equation between a transported call and its value, and its twin with a
//! wrong value is refused by the kernel. CLAIMED: source programs that
//! transport the result of a call compute. THE GAP: one indexed family, one
//! family over functions, and transport through `J` only; the kernel rows in
//! `ken-kernel/tests/obs_cast_reads_weak_head.rs` cover each head position.

use ken_elaborator::{ElabEnv, ElabError};

const FIN: &str = "
data Fin : Nat → Type where {
  FZero : (n : Nat) → Fin (Suc n);
  FSuc : (n : Nat) → Fin n → Fin (Suc n)
}
fn tcast (ty : Type) (ty2 : Type) (e : Eq Type ty ty2) (t : ty) : ty2 =
  J (λx _. x) t e
fn zero_at (u : Nat) : Fin (Suc Zero) = FZero Zero
fn one_at (u : Nat) : Fin (Suc (Suc Zero)) = FSuc (Suc Zero) (zero_at u)
fn value (n : Nat) (x : Fin n) : Nat =
  match x { FZero m ↦ Zero; FSuc m i ↦ Suc (value m i) }
theorem same_fin (n : Nat) (x : Fin n) : Equal (Fin n) x x = Refl
theorem same_nat (n : Nat) : Equal Nat n n = Refl
";

/// `y02` of the AC-0 probes: a function whose result type is transported along
/// a proved equality, so the cast's value is an application.
const FUNCTION_RESULT: &str = "
fn tcast (ty : Type) (ty2 : Type) (e : Eq Type ty ty2) (t : ty) : ty2 =
  J (λx _. x) t e
fn id_nat (n : Nat) : Nat = n
fn add_zero (n : Nat) : Nat = match n { Zero ↦ Zero; Suc k ↦ Suc (add_zero k) }
theorem same_nat (n : Nat) : Equal Nat n n = Refl
theorem same_type (t : Type) : Eq Type t t = Refl
theorem add_zero_id (n : Nat) : Equal Nat (add_zero n) n =
  match n { Zero ↦ same_nat Zero; Suc k ↦ add_zero_id k }
theorem same_fn : Equal (Nat → Nat) add_zero id_nat = λn. add_zero_id n
data CFn (f : Nat → Nat) : Type where { MkCFn : CFn f }
fn Res (f : Nat → Nat) : Type = Nat → CFn f
theorem same_res : Eq Type (Res add_zero) (Res id_nat) =
  J (λh _. Eq Type (Res add_zero) (Res h)) (same_type (Res add_zero)) same_fn
const answer : Nat =
  match tcast (Nat → CFn add_zero) (Nat → CFn id_nat) same_res (λk. MkCFn add_zero) Zero {
    MkCFn ↦ Suc Zero
  }
";

fn assert_only(prelude: &str, right: &str, wrong: &str) {
    let mut env = ElabEnv::new().expect("prelude");
    env.elaborate_file(prelude)
        .expect("the shared declarations");
    env.elaborate_decl(right)
        .unwrap_or_else(|error| panic!("{right}: {error:?}"));
    let failure = env
        .elaborate_decl(wrong)
        .expect_err("a wrong value must be refused");
    assert!(
        matches!(failure, ElabError::KernelRejected { .. }),
        "{wrong}: {failure:?}"
    );
}

#[test]
fn a_transported_call_equals_its_transported_constructor() {
    let statement = |name: &str, value: &str, answer: &str| {
        format!(
            "theorem {name} (m : Nat) (e : Eq Type (Fin (Suc Zero)) (Fin (Suc (Suc m)))) :
               Equal (Fin (Suc (Suc m)))
                 (tcast (Fin (Suc Zero)) (Fin (Suc (Suc m))) e ({value})) ({answer}) =
               same_fin (Suc (Suc m)) ({answer})"
        )
    };
    let wrong = statement("wrong", "zero_at Zero", "FSuc (Suc m) (FZero m)");
    assert_only(
        FIN,
        &statement("literal", "FZero Zero", "FZero (Suc m)"),
        &wrong,
    );
    assert_only(
        FIN,
        &statement("call", "zero_at Zero", "FZero (Suc m)"),
        &wrong,
    );
}

/// `value` recurses through the transported call, and so through the sub-cast
/// that the first reduction leaves on the constructor's own argument.
#[test]
fn a_recursive_function_of_a_transported_call_computes() {
    let statement = |name: &str, answer: &str| {
        format!(
            "theorem {name} (m : Nat)
               (e : Eq Type (Fin (Suc (Suc Zero))) (Fin (Suc (Suc m)))) :
               Equal Nat
                 (value (Suc (Suc m))
                   (tcast (Fin (Suc (Suc Zero))) (Fin (Suc (Suc m))) e (one_at Zero)))
                 ({answer}) =
               same_nat ({answer})"
        )
    };
    assert_only(
        FIN,
        &statement("one", "Suc Zero"),
        &statement("zero", "Zero"),
    );
}

#[test]
fn a_transported_function_applied_to_an_argument_computes() {
    assert_only(
        FUNCTION_RESULT,
        "theorem one : Equal Nat answer (Suc Zero) = same_nat (Suc Zero)",
        "theorem zero : Equal Nat answer Zero = same_nat Zero",
    );
}
