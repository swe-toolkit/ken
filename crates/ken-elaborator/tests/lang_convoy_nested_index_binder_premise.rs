//! A nested match on two indexed arguments checks when an enclosing parameter
//! is typed over both of them, as it does when the same premise is bound by a
//! lambda in each arm. The result may be a function. Promise class of every
//! row: durable invariant. Spec 34 §3.2, §3.2.1. Sources are inline, so no row
//! reads a repository file.

use ken_elaborator::{ElabEnv, ElabError};
use ken_interp::eval::{eval_checked, CheckedNatIds, EvalStore};
use ken_kernel::{normalize, Context, Decl, KernelError, Term};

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

/// Require a type error located in `arm`, the one wrong arm of `source`. An
/// ill-typed generated motive is reported at the whole inner match instead.
fn refused_in_arm(source: &str, arm: &str) {
    assert_eq!(source.matches(arm).count(), 1, "one occurrence of {arm}");
    let start = source.find(arm).expect("the wrong arm");
    let error = fin_env()
        .elaborate_file(source)
        .expect_err("a wrong proof must be refused");
    let span = match &error {
        ElabError::TypeMismatch { span, .. }
        | ElabError::KernelRejected {
            error: KernelError::TypeMismatch { .. },
            span,
        } => span,
        _ => panic!("{source}: {error:?}"),
    };
    assert!(
        start <= span.start && span.end <= start + arm.len(),
        "refused outside `{arm}`: {error:?}"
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
        refused_in_arm(
            &replaced(USES_PREMISE, "FSuc _ j ↦ Zero };", "FSuc _ j ↦ g True p };"),
            "FSuc _ j ↦ g True p",
        );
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
        for (from, to, arm) in [
            (
                "(Fin (Suc m)) i j",
                "(Fin (Suc m)) j i",
                "FSuc _ j ↦ cong (Fin m) (Fin (Suc m)) j i (FSuc m) (feq_sound m i j p)",
            ),
            (
                "(feq_sound m i j p)",
                "(feq_sound m j i p)",
                "FSuc _ j ↦ cong (Fin m) (Fin (Suc m)) i j (FSuc m) (feq_sound m j i p)",
            ),
            ("FSuc _ j ↦ absurd p", "FSuc _ j ↦ Refl", "FSuc _ j ↦ Refl"),
        ] {
            refused_in_arm(&replaced(SOUND, from, to), arm);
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
        refused_in_arm(
            &replaced(SOUND, "(p : Holds (feq n x y))", "(p : Holds (feq n x x))"),
            "FSuc _ j ↦ absurd p",
        );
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
        refused_in_arm(
            &replaced(source, "(depth m i j p)", "(depth m j i p)"),
            "FSuc _ j ↦ Suc (depth m j i p)",
        );
    });
}

/// Check `head` over the nested match on `x` and `y` with these arms, listed as
/// (FZero, FZero), (FZero, FSuc), (FSuc, FZero), (FSuc, FSuc).
fn nested(head: &str, arms: [&str; 4]) -> String {
    let [zero_zero, zero_suc, suc_zero, suc_suc] = arms;
    format!(
        "{head} =\n  match x {{\n    \
         FZero m ↦ match y {{ FZero _ ↦ {zero_zero}; FSuc _ j ↦ {zero_suc} }};\n    \
         FSuc m i ↦ match y {{ FZero _ ↦ {suc_zero}; FSuc _ j ↦ {suc_suc} }}\n  }}\n"
    )
}

/// `p` is used at its refined type under an arrow goal.
const ARROW_USES_PREMISE: &str = "fn s (n : Nat) (x : Fin n) (y : Fin n) \
    (p : Holds (feq n x y)) (g : (b : Bool) → Holds b → Nat) : Nat → Nat";

#[test]
fn an_arrow_goal_checks() {
    // The reproducer with result `Nat → Nat`. MEASURED: it checks and adds no
    // trust. CLAIMED: a function goal that mentions neither scrutinee takes
    // the same repair as a goal that is not a function. THE GAP: `p` is unused
    // here; the rows below use it.
    on_elaboration_stack(|| {
        checks(&nested(
            "fn s (n : Nat) (x : Fin n) (y : Fin n) (p : Holds (feq n x y)) : Nat → Nat",
            ["λk. k"; 4],
        ));
    });
}

#[test]
fn an_arrow_goal_over_both_scrutinees_checks() {
    // MEASURED: a goal whose argument type mentions `x` and `y` checks and
    // adds no trust. CLAIMED: the goal and `p` are carried at one index.
    on_elaboration_stack(|| {
        checks(&nested(
            "fn s (n : Nat) (x : Fin n) (y : Fin n) (p : Holds (feq n x y)) \
             : Holds (feq n x y) → Nat",
            ["λq. Zero"; 4],
        ));
    });
}

#[test]
fn an_arrow_goal_over_the_outer_scrutinee_checks() {
    // MEASURED: a goal whose argument type mentions only `x` checks and adds
    // no trust. CLAIMED: the inner match need not refine the argument type.
    on_elaboration_stack(|| {
        checks(&nested(
            "fn s (n : Nat) (x : Fin n) (y : Fin n) (p : Holds (feq n x y)) \
             : Equal (Fin n) x x → Nat",
            ["λq. Zero"; 4],
        ));
    });
}

#[test]
fn an_arrow_goal_over_the_index_checks() {
    // MEASURED: a proposition goal whose argument and result mention only the
    // index checks and adds no trust. CLAIMED: the argument is returned as the
    // result, so both stay at the same index.
    on_elaboration_stack(|| {
        checks(&nested(
            "theorem s (n : Nat) (x : Fin n) (y : Fin n) (p : Holds (feq n x y)) \
             : Equal Nat n n → Equal Nat n n",
            ["λe. e"; 4],
        ));
    });
}

#[test]
fn the_parameter_is_refined_under_an_arrow_goal() {
    // MEASURED: `g True p` checks where both are `FZero`, and `g (feq m i j) p`
    // where both are `FSuc`, inside the returned function. CLAIMED: `p` is
    // carried into each arm at its own type when the goal is a function.
    on_elaboration_stack(|| {
        checks(&nested(
            ARROW_USES_PREMISE,
            ["λk. g True p", "λk. k", "λk. k", "λk. g (feq m i j) p"],
        ));
    });
}

#[test]
fn soundness_under_an_arrow_goal_checks() {
    // MEASURED: `feq_sound` behind an extra `Nat` argument checks and adds no
    // trust. CLAIMED: `absurd p` closes both cross arms, and the recursive
    // call receives `p` at `feq m i j`, under a function goal that mentions
    // both scrutinees. THE GAP: one family and one proof.
    on_elaboration_stack(|| {
        checks(&nested(
            "theorem s (n : Nat) (x : Fin n) (y : Fin n) (p : Holds (feq n x y)) \
             : Nat → Equal (Fin n) x y",
            [
                "λk. Refl",
                "λk. absurd p",
                "λk. absurd p",
                "λk. cong (Fin m) (Fin (Suc m)) i j (FSuc m) (s m i j p k)",
            ],
        ));
    });
}

#[test]
fn a_recursive_function_passes_the_parameter_on_under_an_arrow_goal() {
    // MEASURED: a function into `Nat → Nat` that recurs on `i` and `j` with
    // `p` checks and adds no trust. CLAIMED: the recursive arm receives `p` at
    // `feq m i j`. The next test swaps `i` and `j` in the same call.
    on_elaboration_stack(|| {
        checks(&nested(
            "fn s (n : Nat) (x : Fin n) (y : Fin n) (p : Holds (feq n x y)) : Nat → Nat",
            ["λk. k", "λk. k", "λk. k", "λk. s m i j p k"],
        ));
    });
}

#[test]
fn wrong_arms_under_an_arrow_goal_are_refused_in_the_arm() {
    // AC-2. MEASURED: `g True p` in a cross arm, and the recursive call with
    // `i` and `j` swapped, are type errors located in that arm. The two tests
    // above check the same programs with the arm corrected. CLAIMED: the
    // refusal is of the wrong arm, not of the generated motive, which would be
    // reported at the whole inner match. THE GAP: two wrong arms.
    on_elaboration_stack(|| {
        refused_in_arm(
            &nested(
                ARROW_USES_PREMISE,
                [
                    "λk. g True p",
                    "λk. g True p",
                    "λk. k",
                    "λk. g (feq m i j) p",
                ],
            ),
            "FSuc _ j ↦ λk. g True p",
        );
        refused_in_arm(
            &nested(
                "fn s (n : Nat) (x : Fin n) (y : Fin n) (p : Holds (feq n x y)) : Nat → Nat",
                ["λk. k", "λk. k", "λk. k", "λk. s m j i p k"],
            ),
            "FSuc _ j ↦ λk. s m j i p k",
        );
    });
}

#[test]
fn an_index_only_parameter_stays_usable_under_an_arrow_goal() {
    // MEASURED: `z : Fin n`, which mentions only the index, is used at
    // `Fin (Suc m)` in every arm. CLAIMED: the route keeps the index, so a
    // parameter that depends on nothing else needs no rebinding.
    on_elaboration_stack(|| {
        checks(&nested(
            "fn s (n : Nat) (x : Fin n) (y : Fin n) (z : Fin n) (p : Holds (feq n x y)) \
             : Nat → Bool",
            [
                "λk. feq (Suc m) z (FZero m)",
                "λk. feq (Suc m) z (FSuc m j)",
                "λk. feq (Suc m) z (FSuc m i)",
                "λk. feq (Suc m) z (FSuc m j)",
            ],
        ));
    });
}

/// `value` gives the number a `Fin` stands for, so an arm's result shows which
/// field it used. `same` is the premise that the observed calls pass.
const VALUE: &str = "\
fn value (n : Nat) (x : Fin n) : Nat =
  match x { FZero m ↦ Zero; FSuc m i ↦ Suc (value m i) }
theorem same (n : Nat) (x : Fin n) (y : Fin n) : Equal Bool (feq n x y) (feq n x y) = Refl
";

/// Arms whose results differ from each other and depend on `i`, `j` and `k`.
const DISTINCT_ARMS: [&str; 4] = [
    "λk. k",
    "λk. Suc (value m j)",
    "λk. Suc (Suc (value m i))",
    "λk. Suc (Suc (Suc (s m i j p k)))",
];

/// `s` with an arrow goal and these arms. The premise mentions both scrutinees
/// and holds of every pair, so closed calls can reach each of the four arms.
fn with_arms(arms: [&str; 4]) -> String {
    let head = "fn s (n : Nat) (x : Fin n) (y : Fin n) \
                (p : Equal Bool (feq n x y) (feq n x y)) : Nat → Nat";
    format!("{VALUE}{}", nested(head, arms))
}

/// The number a normalized `Nat` term stands for.
fn numeral(env: &ElabEnv, mut term: &Term) -> u64 {
    let mut count = 0;
    loop {
        match term {
            Term::App(function, argument)
                if matches!(&**function, Term::Constructor { id, .. }
                    if *id == env.prelude_env.suc_id) =>
            {
                count += 1;
                term = argument;
            }
            Term::Constructor { id, .. } if *id == env.prelude_env.zero_id => return count,
            other => panic!("not a numeral: {other:?}"),
        }
    }
}

/// What `s` with these arms returns for `k = 2` on the pairs (0, 0), (0, 2),
/// (2, 0), (1, 2) and (1, 1) of `Fin 3`. The kernel's normal form and the
/// interpreter each compute the emitted body, and must agree.
fn results(arms: [&str; 4]) -> [u64; 5] {
    let mut env = fin_env();
    let trust = env.env.trusted_base();
    let source = with_arms(arms);
    env.elaborate_file(&source)
        .unwrap_or_else(|error| panic!("{source}: {error:?}"));
    let zero = "(FZero (Suc (Suc Zero)))";
    let one = "(FSuc (Suc (Suc Zero)) (FZero (Suc Zero)))";
    let two = "(FSuc (Suc (Suc Zero)) (FSuc (Suc Zero) (FZero Zero)))";
    let nat = CheckedNatIds::from_prelude(&env.prelude_env);
    let pairs = [
        (zero, zero),
        (zero, two),
        (two, zero),
        (one, two),
        (one, one),
    ];
    let mut slot = 0;
    let results = pairs.map(|(x, y)| {
        let n = "(Suc (Suc (Suc Zero)))";
        let call =
            format!("const call{slot} : Nat = s {n} {x} {y} (same {n} {x} {y}) (Suc (Suc Zero))\n");
        slot += 1;
        let ids = env
            .elaborate_file(&call)
            .unwrap_or_else(|error| panic!("{call}: {error:?}"));
        let Some(Decl::Transparent { body, ty, .. }) = env.env.lookup(ids[0]) else {
            panic!("{call}: expected a transparent declaration");
        };
        let computed = numeral(&env, &normalize(&env.env, &Context::new(), body));
        let mut store = EvalStore::for_prelude(&env.prelude_env);
        let value = eval_checked(body, ty, &env.env, &mut store)
            .unwrap_or_else(|error| panic!("{call}: {error:?}"));
        let evaluated = nat.count(&value).expect("a ground Nat");
        assert_eq!(u64::try_from(evaluated).ok(), Some(computed), "{call}");
        computed
    });
    assert_eq!(env.env.trusted_base(), trust, "no new trust: {source}");
    results
}

#[test]
fn an_arrow_goal_function_returns_what_its_arms_say() {
    // MEASURED: five closed calls of an accepted function into `Nat → Nat`,
    // which between them enter every arm, return the values its arms state,
    // both in the kernel and in the interpreter. Each replacement below is a
    // well-typed arm that is accepted and changes the results it should.
    // CLAIMED: the emitted body keeps each arm in its place, with its own
    // fields, the argument `k`, and the recursive call on `i`, `j` and `k`; a
    // well-typed body that did not would be seen here. THE GAP: one function.
    on_elaboration_stack(|| {
        assert_eq!(results(DISTINCT_ARMS), [2, 2, 3, 4, 5]);
        for (arm, replacement, expected) in [
            (0, "λk. Suc k", [3, 2, 3, 4, 6]),
            (1, "λk. Suc (Suc (value m j))", [2, 3, 3, 5, 5]),
            (2, "λk. Suc (value m i)", [2, 2, 2, 4, 5]),
            (3, "λk. Suc (Suc (Suc k))", [2, 2, 3, 5, 5]),
            (
                3,
                "λk. Suc (Suc (Suc (s m i j p (Suc k))))",
                [2, 2, 3, 4, 6],
            ),
        ] {
            let mut arms = DISTINCT_ARMS;
            arms[arm] = replacement;
            assert_eq!(results(arms), expected, "arm {arm}: {replacement}");
        }
    });
}
