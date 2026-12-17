//! A proof that matches one indexed argument inside a match on another checks,
//! including when the goal mentions a field of the outer match.
//! Promise class of every row: durable invariant. Spec 34 §3.1, §3.2.1;
//! spec 16 §3.2. Sources are inline, so no row reads a repository file.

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

const SOUND: &str = "\
theorem feq_sound (n : Nat) (x : Fin n) (y : Fin n) : Holds (feq n x y) → Equal (Fin n) x y =
  match x {
    FZero m ↦ match y { FZero _ ↦ λp. Refl; FSuc _ j ↦ λp. absurd p };
    FSuc m i ↦
      match y {
        FZero _ ↦ λp. absurd p;
        FSuc _ j ↦ λp. cong (Fin m) (Fin (Suc m)) i j (FSuc m) (feq_sound m i j p)
      }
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

fn refusal(source: &str) -> ElabError {
    fin_env()
        .elaborate_file(source)
        .expect_err("a wrong proof must be refused")
}

/// A nested match on `x` and then `y` whose four arms are all `λp. Refl`.
/// `outer_suc` stands in front of the match on `y` in the outer `FSuc` arm.
fn refl_proof(goal: &str, outer_suc: &str) -> String {
    let arms = "match y { FZero _ ↦ λp. Refl; FSuc _ j ↦ λp. Refl }";
    format!(
        "theorem row (n : Nat) (x : Fin n) (y : Fin n) : {goal} =\n  \
         match x {{ FZero m ↦ {arms}; FSuc m i ↦ {outer_suc} {arms} }}\n"
    )
}

fn replaced(source: &str, from: &str, to: &str) -> String {
    assert_eq!(source.matches(from).count(), 1, "one occurrence of {from}");
    source.replace(from, to)
}

#[test]
fn decidable_equality_soundness_checks() {
    // R1. MEASURED: `feq_sound` checks and adds no trust. CLAIMED: a goal that
    // mentions the outer field `i : Fin m` stays at `m` in the inner match.
    // THE GAP: one family and one proof; the other rows vary both.
    on_elaboration_stack(|| {
        checks(SOUND);
    });
}

#[test]
fn recursive_arm_must_descend_through_the_outer_field() {
    // R4. MEASURED: the recursive call on `i` checks, and a call of the same
    // type on `FSuc m i` is refused as not terminating. CLAIMED: the kernel
    // still sees `i` as a field of `x`, so the goal was not repaired by
    // rebinding `i`. THE GAP: one call that does not descend.
    on_elaboration_stack(|| {
        checks(SOUND);
        let error = refusal(&replaced(
            SOUND,
            "cong (Fin m) (Fin (Suc m)) i j (FSuc m) (feq_sound m i j p)",
            "feq_sound (Suc m) (FSuc m i) (FSuc m j) p",
        ));
        assert!(
            matches!(
                error,
                ElabError::KernelRejected {
                    error: KernelError::NotTerminating(..),
                    ..
                }
            ),
            "{error:?}"
        );
    });
}

#[test]
fn cross_arm_refuses_a_proof_that_the_premise_excludes() {
    // R2, R3. MEASURED: each cross arm checks with `absurd p` in
    // `decidable_equality_soundness_checks` and is refused with `Refl`.
    // CLAIMED: both arms are checked at a goal between different constructors.
    // THE GAP: `Refl` is one wrong proof.
    on_elaboration_stack(|| {
        for arm in ["FSuc _ j ↦ λp. absurd p", "FZero _ ↦ λp. absurd p"] {
            let error = refusal(&replaced(SOUND, arm, &arm.replace("absurd p", "Refl")));
            assert!(
                matches!(error, ElabError::TypeMismatch { .. }),
                "{arm}: {error:?}"
            );
        }
    });
}

#[test]
fn swapped_arguments_are_refused_by_the_kernel() {
    // R5. MEASURED: `cong` and the recursive call with `i` and `j` swapped are
    // each a kernel type mismatch. CLAIMED: the repair did not skip a check.
    // THE GAP: two swaps, not every wrong argument.
    on_elaboration_stack(|| {
        for (from, to) in [
            ("(Fin (Suc m)) i j", "(Fin (Suc m)) j i"),
            ("(feq_sound m i j p)", "(feq_sound m j i p)"),
        ] {
            let error = refusal(&replaced(SOUND, from, to));
            assert!(
                matches!(
                    error,
                    ElabError::KernelRejected {
                        error: KernelError::TypeMismatch { .. },
                        ..
                    }
                ),
                "{to}: {error:?}"
            );
        }
    });
}

#[test]
fn reflexivity_does_not_prove_the_recursive_arm() {
    // R5. MEASURED: `λp. Refl` in the arm for two successors is a surface type
    // mismatch. CLAIMED: that arm's goal relates `FSuc m i` and `FSuc m j`.
    // THE GAP: it does not test other proofs of the same arm.
    on_elaboration_stack(|| {
        let proof = "cong (Fin m) (Fin (Suc m)) i j (FSuc m) (feq_sound m i j p)";
        let error = refusal(&replaced(SOUND, proof, "Refl"));
        assert!(matches!(error, ElabError::TypeMismatch { .. }), "{error:?}");
    });
}

#[test]
fn another_index_type_checks() {
    // R6. MEASURED: the same proof checks for a family indexed by `Level`.
    // CLAIMED: the repair is not keyed on `Nat` or `Fin`. THE GAP: `Level` has
    // Nat's shape. An index type of another shape takes a different route.
    on_elaboration_stack(|| {
        let mut env = ElabEnv::new().expect("prelude");
        let family = "data Level = Ground | Up Level\n".to_string() + FIN;
        for source in [LOGIC, &family, FEQ, SOUND] {
            let source = source.replace("Nat", "Level").replace("(Suc ", "(Up ");
            env.elaborate_file(&source)
                .unwrap_or_else(|error| panic!("{source}: {error:?}"));
        }
    });
}

#[test]
fn a_local_alias_of_the_outer_field_checks() {
    // R7. MEASURED: `feq_sound` checks with `let k : Fin m = i` around the
    // inner match. CLAIMED: the context convoy is empty once a goal keeps its
    // index, so `k` is not rebound. THE GAP: `k` does not depend on `y`.
    on_elaboration_stack(|| {
        checks(&replaced(
            SOUND,
            "FSuc m i ↦\n",
            "FSuc m i ↦\n      let k : Fin m = i in\n",
        ));
    });
}

#[test]
fn nested_reflexivity_goals_check() {
    // R8, R9, and the goal whose premise does not mention the index.
    // MEASURED: each goal checks with and without the local alias. CLAIMED:
    // neither the premise nor the conclusion has to have the shape of
    // `feq_sound`. THE GAP: these are three shapes, not every goal.
    on_elaboration_stack(|| {
        for goal in [
            "Holds (feq n x y) → Equal (Fin n) x x",
            "Holds (feq n x y) → Equal Nat n n",
            "Equal Nat Zero Zero → Equal (Fin n) (pick n x y) (pick n x y)",
        ] {
            for outer_suc in ["", "let k : Fin m = i in"] {
                let mut env = fin_env();
                env.elaborate_file("fn pick (n : Nat) (x : Fin n) (y : Fin n) : Fin n = x")
                    .expect("a function of both arguments");
                let source = refl_proof(goal, outer_suc);
                env.elaborate_file(&source)
                    .unwrap_or_else(|error| panic!("{source}: {error:?}"));
            }
        }
    });
}

#[test]
fn a_local_proof_about_the_inner_argument_still_checks() {
    // MEASURED: `let k : Equal (Fin (Suc m)) y y = Refl` around the inner match
    // checks when the goal does not mention `y`'s index through `i`. CLAIMED:
    // a convoy entry that depends on `y` is not dropped. THE GAP: the same
    // `let` is refused when the goal mentions both arguments.
    on_elaboration_stack(|| {
        for goal in [
            "Equal Nat n n → Equal Nat n n",
            "Holds (feq n y y) → Equal (Fin n) y y",
        ] {
            checks(&refl_proof(
                goal,
                "let k : Equal (Fin (Suc m)) y y = Refl in",
            ));
        }
    });
}
