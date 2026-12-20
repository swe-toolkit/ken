//! A nested match on two indexed arguments checks when an enclosing parameter
//! is typed over both of them, as it does when the same premise is bound by a
//! lambda in each arm. Promise class of every row: durable invariant. Spec 34
//! §3.2, §3.2.1. Sources are inline, so no row reads a repository file.

use ken_elaborator::{ElabEnv, ElabError};
use ken_kernel::KernelError;

// Adjacent dependent-match suites measured a 3 MiB minimum for the prelude and
// an indexed match. The fixed 8 MiB thread is independent of RUST_MIN_STACK.
const ELABORATION_STACK_BYTES: usize = 8 * 1024 * 1024;

fn on_elaboration_stack(f: impl FnOnce() + Send + 'static) {
    std::thread::Builder::new()
        .stack_size(ELABORATION_STACK_BYTES)
        .spawn(f)
        .expect("spawn stated-stack elaboration")
        .join()
        .expect("stated-stack elaboration panicked");
}

const LOGIC: &str = "\
fn Holds (b : Bool) : Prop = Equal Bool b True
theorem cong (a : Type) (b : Type) (x : a) (y : a) (f : a → b) (e : Equal a x y) : Equal b (f x) (f y) =
  J (λz _. Equal b (f x) (f z)) Refl e
";

const FIN: &str = "\
data Fin : Nat → Type where {
  FZero : (n : Nat) → Fin (Suc n);
  FSuc : (n : Nat) → Fin n → Fin (Suc n)
}
";

const FEQ: &str = "\
fn feq (n : Nat) (x : Fin n) (y : Fin n) : Bool =
  match x {
    FZero m ↦ match y { FZero _ ↦ True; FSuc _ j ↦ False };
    FSuc m i ↦ match y { FZero _ ↦ False; FSuc _ j ↦ feq m i j }
  }
";

/// The frame's reproducer: the goal is constant and `p` is never used.
const REPRODUCER: &str = "\
fn s (n : Nat) (x : Fin n) (y : Fin n) (p : Holds (feq n x y)) : Nat =
  match x {
    FZero m ↦ match y { FZero _ ↦ Zero; FSuc _ j ↦ Zero };
    FSuc m i ↦ match y { FZero _ ↦ Zero; FSuc _ j ↦ Zero }
  }
";

/// `feq_sound` with its premise as a parameter rather than a lambda.
const SOUND: &str = "\
theorem feq_sound (n : Nat) (x : Fin n) (y : Fin n) (p : Holds (feq n x y)) : Equal (Fin n) x y =
  match x {
    FZero m ↦ match y { FZero _ ↦ Refl; FSuc _ j ↦ absurd p };
    FSuc m i ↦
      match y {
        FZero _ ↦ absurd p;
        FSuc _ j ↦ cong (Fin m) (Fin (Suc m)) i j (FSuc m) (feq_sound m i j p)
      }
  }
";

/// Each arm passes `p` where its refined type is required: `Holds True` when
/// both are `FZero`, and `Holds (feq m i j)` when both are `FSuc`.
const USES_PREMISE: &str = "\
fn s (n : Nat) (x : Fin n) (y : Fin n) (p : Holds (feq n x y)) (g : (b : Bool) → Holds b → Nat) : Nat =
  match x {
    FZero m ↦ match y { FZero _ ↦ g True p; FSuc _ j ↦ Zero };
    FSuc m i ↦ match y { FZero _ ↦ Zero; FSuc _ j ↦ g (feq m i j) p }
  }
";

/// `Fin`, `feq` and the two logic lemmas.
fn fin_env() -> ElabEnv {
    let mut env = ElabEnv::new().expect("prelude");
    for source in [LOGIC, FIN, FEQ] {
        env.elaborate_file(source)
            .unwrap_or_else(|error| panic!("{source}: {error:?}"));
    }
    env
}

/// Check `source` after `feq` and require that it adds no trusted constant.
fn checks(source: &str) {
    let mut env = fin_env();
    let trust = env.env.trusted_base();
    env.elaborate_file(source)
        .unwrap_or_else(|error| panic!("{source}: {error:?}"));
    assert_eq!(env.env.trusted_base(), trust, "no new trust: {source}");
}

/// Require that `source` is refused as a type error the user made: by the
/// surface checker or by the kernel, never as an internal error.
fn refused_as_type_error(source: &str) {
    let error = fin_env()
        .elaborate_file(source)
        .expect_err("a wrong proof must be refused");
    assert!(
        matches!(
            error,
            ElabError::TypeMismatch { .. }
                | ElabError::KernelRejected {
                    error: KernelError::TypeMismatch { .. },
                    ..
                }
        ),
        "{source}: {error:?}"
    );
}

fn replaced(source: &str, from: &str, to: &str) -> String {
    assert_eq!(source.matches(from).count(), 1, "one occurrence of {from}");
    source.replace(from, to)
}

#[test]
fn parameter_over_both_scrutinees_checks() {
    // AC-1, the reproducer. MEASURED: it checks and adds no trust. CLAIMED: a
    // parameter whose type mentions both scrutinees no longer makes the inner
    // motive ill-typed. THE GAP: `p` is unused here; the rows below use it.
    on_elaboration_stack(|| checks(REPRODUCER));
}

#[test]
fn equality_parameter_with_an_index_goal_checks() {
    // AC-1, the first refused control. MEASURED: an equality parameter over
    // both scrutinees, with a goal that mentions only the index, checks and
    // adds no trust. CLAIMED: a proposition goal takes the same repair.
    on_elaboration_stack(|| {
        checks(
            "theorem s (n : Nat) (x : Fin n) (y : Fin n) (p : Equal (Fin n) x y) : Equal Nat n n =\n  \
             match x {\n    \
             FZero m ↦ match y { FZero _ ↦ Refl; FSuc _ j ↦ Refl };\n    \
             FSuc m i ↦ match y { FZero _ ↦ Refl; FSuc _ j ↦ Refl }\n  }\n",
        );
    });
}

#[test]
fn soundness_with_a_parameter_premise_checks() {
    // AC-1, the second refused control. MEASURED: `feq_sound` with `p` as a
    // parameter checks and adds no trust. CLAIMED: each arm sees `p` at its
    // refined type: `absurd p` closes both cross arms and the recursive call
    // receives `p` at `feq m i j`. THE GAP: one family and one proof.
    on_elaboration_stack(|| checks(SOUND));
}

#[test]
fn the_parameter_is_refined_in_each_arm() {
    // MEASURED: `g True p` checks where both are `FZero`, and `g (feq m i j) p`
    // where both are `FSuc`; `g True p` where `x` is `FZero` and `y` is `FSuc`
    // is a type error. CLAIMED: `p` is carried into each arm at its own type,
    // not left at the ambient `Holds (feq n x y)`. Leaving it there would fail
    // the first source and accept no fewer wrong ones.
    on_elaboration_stack(|| {
        checks(USES_PREMISE);
        refused_as_type_error(&replaced(
            USES_PREMISE,
            "FSuc _ j ↦ Zero };",
            "FSuc _ j ↦ g True p };",
        ));
    });
}

#[test]
fn a_parameter_over_one_scrutinee_checks() {
    // Found at AC-0: a parameter that mentions only `x`, and a lambda-bound
    // premise under a goal that is a type, took the same ill-typed route.
    // MEASURED: both check and add no trust. CLAIMED: the repair is keyed on
    // the index variable the motive would leave behind, not on `y`.
    on_elaboration_stack(|| {
        checks(
            "fn s (n : Nat) (x : Fin n) (y : Fin n) (p : Equal (Fin n) x x) : Nat =\n  \
             match x {\n    \
             FZero m ↦ match y { FZero _ ↦ Zero; FSuc _ j ↦ Zero };\n    \
             FSuc m i ↦ match y { FZero _ ↦ Zero; FSuc _ j ↦ Zero }\n  }\n",
        );
        checks(
            "fn s (n : Nat) (x : Fin n) (y : Fin n) : Holds (feq n x y) → Nat =\n  \
             match x {\n    \
             FZero m ↦ match y { FZero _ ↦ λp. Zero; FSuc _ j ↦ λp. Zero };\n    \
             FSuc m i ↦ match y { FZero _ ↦ λp. Zero; FSuc _ j ↦ λp. Zero }\n  }\n",
        );
    });
}

#[test]
fn wrong_arguments_to_the_soundness_proof_are_refused() {
    // AC-2. MEASURED: `feq_sound` checks, and each wrong argument below is a
    // type error, never an internal error and never accepted: `cong` and the
    // recursive call with `i` and `j` swapped, and `Refl` in a cross arm.
    // CLAIMED: the repair did not skip a check. THE GAP: three wrong
    // arguments, not every one.
    on_elaboration_stack(|| {
        checks(SOUND);
        for (from, to) in [
            ("(Fin (Suc m)) i j", "(Fin (Suc m)) j i"),
            ("(feq_sound m i j p)", "(feq_sound m j i p)"),
            ("FSuc _ j ↦ absurd p", "FSuc _ j ↦ Refl"),
        ] {
            refused_as_type_error(&replaced(SOUND, from, to));
        }
    });
}

#[test]
fn a_premise_that_excludes_nothing_does_not_prove_the_cross_arms() {
    // MEASURED: `feq_sound` checks, and with `p : Holds (feq n x x)` instead
    // the same proof is a type error. CLAIMED: the cross arms are closed by what `p` says about
    // `y`, not by the route. THE GAP: one premise that excludes nothing.
    on_elaboration_stack(|| {
        checks(SOUND);
        refused_as_type_error(&replaced(
            SOUND,
            "(p : Holds (feq n x y))",
            "(p : Holds (feq n x x))",
        ));
    });
}

#[test]
fn a_recursive_function_passes_the_refined_parameter_on() {
    // MEASURED: a function into `Nat` that recurs on `i` and `j` with `p`
    // checks and adds no trust, and the call with `i` and `j` swapped is a
    // type error. CLAIMED: the recursive arm receives `p` at `feq m i j` when
    // the goal is a type as well as when it is a proposition.
    on_elaboration_stack(|| {
        let source =
            "fn depth (n : Nat) (x : Fin n) (y : Fin n) (p : Holds (feq n x y)) : Nat =\n  \
             match x {\n    \
             FZero m ↦ match y { FZero _ ↦ Zero; FSuc _ j ↦ Zero };\n    \
             FSuc m i ↦ match y { FZero _ ↦ Zero; FSuc _ j ↦ Suc (depth m i j p) }\n  }\n";
        checks(source);
        refused_as_type_error(&replaced(source, "(depth m i j p)", "(depth m j i p)"));
    });
}
