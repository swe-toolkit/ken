//! A proof that matches one indexed argument inside a match on another checks,
//! including when the goal mentions a field of the outer match.
//! Promise class of every row: durable invariant, except one row labelled a
//! transition sentinel. Spec 34 §3.1, §3.2.1; spec 16 §3.2. Sources are
//! inline, so no row reads a repository file.

use ken_elaborator::{ElabEnv, ElabError};
use ken_kernel::{Decl, GlobalId, KernelError, Term};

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

/// A subterm and the number of binders around it.
type At<'a> = (&'a Term, usize);

/// The first match on `family` inside `term`, outermost first.
fn find_match<'a>((term, depth): At<'a>, family: GlobalId) -> Option<At<'a>> {
    match term {
        Term::Elim { fam, .. } if *fam == family => Some((term, depth)),
        Term::Elim { motive, .. } => find_match((motive, depth), family),
        Term::Lam(_, body) | Term::Let { body, .. } => find_match((body, depth + 1), family),
        Term::App(f, a) => {
            find_match((f, depth), family).or_else(|| find_match((a, depth), family))
        }
        Term::Ascript(body, _) => find_match((body, depth), family),
        _ => None,
    }
}

/// The motive and methods of the first match on `family` inside `term`.
fn match_on<'a>(term: At<'a>, family: GlobalId) -> (At<'a>, Vec<At<'a>>) {
    match find_match(term, family) {
        Some((
            Term::Elim {
                motive, methods, ..
            },
            depth,
        )) => (
            (motive, depth),
            methods.iter().map(|method| (method, depth)).collect(),
        ),
        _ => panic!("no match on {family:?} in {term:?}"),
    }
}

fn spine(mut term: &Term) -> (&Term, Vec<&Term>) {
    let mut args = Vec::new();
    while let Term::App(f, a) = term {
        args.push(&**a);
        term = f;
    }
    args.reverse();
    (term, args)
}

/// The constructor or family `name` applied to `args`.
fn apply<const N: usize>(env: &ElabEnv, name: &str, args: [Term; N]) -> Term {
    let id = env.globals[name];
    let head = match env.env.lookup(id) {
        Some(Decl::Inductive(_)) => Term::indformer(id, vec![]),
        _ => Term::constructor(id, vec![]),
    };
    args.into_iter().fold(head, Term::app)
}

/// The goal that the inner match of `feq_sound` gives its `Suc` index, in the
/// arm for outer constructor `outer`, with its binders named by position from
/// the root: the outer field `m`, and the selector's index `k` and value `v`.
struct SucGoal {
    m: usize,
    k: usize,
    v: usize,
    /// Both arguments as they occur in the premise, then in the conclusion,
    /// with the index beside them and the depth of that occurrence.
    sides: [(Term, Term, Term, usize); 2],
}

fn inner_suc_goal(env: &ElabEnv, proof: GlobalId, outer: usize) -> SucGoal {
    let Some(Decl::Transparent { body, .. }) = env.env.lookup(proof) else {
        panic!("a proof with a stored body");
    };
    let fin = env.globals["Fin"];
    let (_, outer_methods) = match_on((body, 0), fin);
    let (inner_motive, _) = match_on(outer_methods[outer], fin);
    let (_, index_methods) = match_on(inner_motive, env.globals["Nat"]);
    let (method, k) = index_methods[1];
    // λ k. λ (hypothesis). λ v. (index equation) → premise → conclusion
    let Term::Lam(_, body) = method else {
        panic!("{method:?}")
    };
    let Term::Lam(_, body) = &**body else {
        panic!("{body:?}")
    };
    let Term::Lam(_, body) = &**body else {
        panic!("{body:?}")
    };
    let Term::Pi(equation, goal) = &**body else {
        panic!("{body:?}")
    };
    assert!(matches!(**equation, Term::Eq(..)), "{equation:?}");
    // The next binder is the goal's own premise, so nothing is rebound here.
    let Term::Pi(premise, conclusion) = &**goal else {
        panic!("{goal:?}")
    };
    let (holds, premise) = spine(premise);
    assert_eq!(*holds, Term::const_(env.globals["Holds"], vec![]));
    let (feq, premise) = spine(premise[0]);
    assert_eq!(*feq, Term::const_(env.globals["feq"], vec![]));
    let (_, conclusion) = spine(conclusion);
    let (family, index) = spine(conclusion[0]);
    assert_eq!(*family, Term::indformer(fin, vec![]));
    let side =
        |index: &Term, x: &Term, y: &Term, depth| (index.clone(), x.clone(), y.clone(), depth);
    SucGoal {
        m: outer_methods[outer].1,
        k,
        v: k + 2,
        sides: [
            side(premise[0], premise[1], premise[2], k + 4),
            side(index[0], conclusion[1], conclusion[2], k + 5),
        ],
    }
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
fn inner_goal_stays_at_an_index_an_outer_field_uses() {
    // The generated goal in the arm for `FSuc m i`. MEASURED: at index `Suc k`
    // with value `v : Fin (Suc k)`, the inner goal relates `FSuc m i` to `v`
    // cast from `Fin (Suc k)` to `Fin (Suc m)`, all at `Suc m`, and no other
    // binder stands before it. CLAIMED: an index that an outer field still
    // uses stays in the goal. THE GAP: the equality inside the cast is not
    // inspected here; the kernel checks it.
    on_elaboration_stack(|| {
        let mut env = fin_env();
        env.elaborate_file(SOUND).expect("feq_sound");
        let goal = inner_suc_goal(&env, env.globals["feq_sound"], 1);
        for (index, x, y, depth) in &goal.sides {
            let var = |position: usize| Term::var(depth - 1 - position);
            let (m, i) = (var(goal.m), var(goal.m + 1));
            assert_eq!(*index, apply(&env, "Suc", [m.clone()]));
            assert_eq!(*x, apply(&env, "FSuc", [m.clone(), i]));
            let Term::Cast(from, to, _, value) = y else {
                panic!("the matched value must be cast: {y:?}");
            };
            let fin_suc = |n| apply(&env, "Fin", [apply(&env, "Suc", [n])]);
            assert_eq!(**from, fin_suc(var(goal.k)));
            assert_eq!(**to, fin_suc(m));
            assert_eq!(**value, var(goal.v));
        }
    });
}

#[test]
fn inner_goal_moves_to_an_index_no_outer_field_uses() {
    // The generated goal in the arm for `FZero m`, which has no field indexed
    // by `m`. Promise class: transition sentinel. Casting here would also be
    // sound, so choosing one direction for every index retires this row.
    // MEASURED: at index `Suc k` with value `v : Fin (Suc k)`, the inner goal
    // relates `FZero k` to `v` at `Suc k`, with no cast. CLAIMED: the choice is
    // made for each goal from its context. THE GAP: one context that allows it.
    on_elaboration_stack(|| {
        let mut env = fin_env();
        env.elaborate_file(SOUND).expect("feq_sound");
        let goal = inner_suc_goal(&env, env.globals["feq_sound"], 0);
        for (index, x, y, depth) in &goal.sides {
            let var = |position: usize| Term::var(depth - 1 - position);
            assert_eq!(*index, apply(&env, "Suc", [var(goal.k)]));
            assert_eq!(*x, apply(&env, "FZero", [var(goal.k)]));
            assert_eq!(*y, var(goal.v));
        }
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
