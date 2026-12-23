//! Three programs the match planner used to refuse with the wrong error or at
//! all: a top-level match at a compound index, a parameter in a larger
//! universe than the result, and a missing arm beside a parameter that
//! mentions the scrutinee. Promise class of every row: durable invariant.
//! Spec 34 §3.2, §3.2.1, §4.3. Sources are inline, so no row reads a
//! repository file.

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

/// `isz` holds of `FZero` only.
const ISZ: &str = "\
fn isz (n : Nat) (x : Fin n) : Bool = match x { FZero m ↦ True; FSuc m i ↦ False }
";

/// `Fin`, `feq`, `isz` and the two logic lemmas.
fn fin_env() -> ElabEnv {
    let mut env = ElabEnv::new().expect("prelude");
    for source in [LOGIC, FIN, FEQ, ISZ] {
        env.elaborate_file(source)
            .unwrap_or_else(|error| panic!("{source}: {error:?}"));
    }
    env
}

/// Check `source` and require that it adds no trusted constant.
fn checks(source: &str) {
    let mut env = fin_env();
    let trust = env.env.trusted_base();
    env.elaborate_file(source)
        .unwrap_or_else(|error| panic!("{source}: {error:?}"));
    assert_eq!(env.env.trusted_base(), trust, "no new trust: {source}");
}

/// Require a type error located in `arm`, the one wrong arm of `source`. An
/// ill-typed generated motive is reported at the whole match instead.
fn refused_in_arm(source: &str, arm: &str) {
    assert_eq!(source.matches(arm).count(), 1, "one occurrence of {arm}");
    let start = source.find(arm).expect("the wrong arm");
    let error = fin_env()
        .elaborate_file(source)
        .expect_err("a wrong arm must be refused");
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

/// Require that `source` is refused because its one match `incomplete` has no
/// arm for `constructor`.
fn missing_arm(source: &str, incomplete: &str, constructor: &str, arity: usize) {
    assert_eq!(source.matches(incomplete).count(), 1, "one {incomplete}");
    let start = source.find(incomplete).expect("the incomplete match");
    match fin_env().elaborate_file(source) {
        Err(ElabError::ExhaustivenessError { missing, span }) => {
            assert_eq!(missing.constructor, constructor, "{source}");
            assert_eq!(missing.arity, arity, "{source}");
            assert!(
                start <= span.start && span.end <= start + incomplete.len(),
                "reported outside `{incomplete}`: {span:?}"
            );
        }
        other => panic!("{source}: expected a missing {constructor}, got {other:?}"),
    }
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

/// A match on `y : Fin (Suc m)` with no enclosing match. `p` compares `y` with
/// a value built from the variable inside that index.
const TOP: &str = "(m : Nat) (i : Fin m) (y : Fin (Suc m)) (p : Holds (feq (Suc m) (FSuc m i) y))";

/// Passes a proof of `Holds b` on, so an arm shows the type it has for `p`.
const GIVE: &str = "(give : (b : Bool) → Holds b → Nat)";

#[test]
fn a_top_level_match_at_a_compound_index_checks() {
    // AC-1, item 1. MEASURED: the frame's program and its `Nat → Nat` twin
    // check and add no trust, and each arm passes `p` on at its own refined
    // type. CLAIMED: a match needs no enclosing match for its parameters to be
    // carried. THE GAP: one family and one compound index.
    on_elaboration_stack(|| {
        checks(&format!(
            "fn t {TOP} : Nat =\n  match y {{ FZero _ ↦ Zero; FSuc _ j ↦ Zero }}\n"
        ));
        checks(&format!(
            "fn t {TOP} : Nat → Nat =\n  match y {{ FZero _ ↦ λk. k; FSuc _ j ↦ λk. k }}\n"
        ));
        checks(&format!(
            "fn t {TOP} {GIVE} : Nat =\n  \
             match y {{ FZero _ ↦ give False p; FSuc _ j ↦ give (feq m i j) p }}\n"
        ));
    });
}

#[test]
fn a_parameter_the_match_rebinds_keeps_its_dependents_typed() {
    // The match on `y : Fin (Suc m)` also moves `i`, whose type has the same
    // index, so `Q m i` types only at the kept index although it names neither
    // `y` nor `Suc m`. MEASURED: with `Q m i` as a parameter's type and as the
    // goal, the match checks at the top and inside a match on `Bool`. CLAIMED:
    // what a match rebinds counts, not only what it matches on. THE GAP: one
    // parameter between the index and its dependent.
    on_elaboration_stack(|| {
        let head = "fn t (b : Bool) (Q : (k : Nat) → Fin (Suc k) → Type) (m : Nat) \
                    (y : Fin (Suc m)) (i : Fin (Suc m)) (q : Q m i)";
        for (goal, body) in [("Nat", "Zero"), ("Q m i", "q")] {
            let inner = format!("match y {{ FZero _ ↦ {body}; FSuc _ j ↦ {body} }}");
            checks(&format!("{head} : {goal} =\n  {inner}\n"));
            checks(&format!(
                "{head} : {goal} =\n  match b {{ True ↦ {inner}; False ↦ {body} }}\n"
            ));
        }
    });
}

#[test]
fn a_wrong_arm_of_a_top_level_match_is_refused_in_the_arm() {
    // AC-3, item 1. MEASURED: `give True p` where `y` is `FZero`, and a `Bool`
    // where `Nat` is due, are type errors located in that arm. The test above
    // checks both programs with the arm corrected. THE GAP: two wrong arms.
    on_elaboration_stack(|| {
        refused_in_arm(
            &format!(
                "fn t {TOP} {GIVE} : Nat =\n  \
                 match y {{ FZero _ ↦ give True p; FSuc _ j ↦ give (feq m i j) p }}\n"
            ),
            "FZero _ ↦ give True p",
        );
        refused_in_arm(
            &format!("fn t {TOP} : Nat =\n  match y {{ FZero _ ↦ True; FSuc _ j ↦ Zero }}\n"),
            "FZero _ ↦ True",
        );
    });
}

/// The three parameters of every nested row.
const XY: &str = "(n : Nat) (x : Fin n) (y : Fin n)";

/// `p`, and `g` whose type is one universe above `Nat`.
const PG: &str = "(p : Holds (feq n x y)) (g : Holds (feq n x y) → Type)";

/// Passes `g` on, so an arm shows the type it has for `g`.
const TAKE: &str = "(take : (b : Bool) → (Holds b → Type) → Nat)";

#[test]
fn a_parameter_in_a_larger_universe_checks() {
    // AC-1, item 2. MEASURED: `s` with `g` checks and adds no trust for goal
    // `Nat`, `Nat → Nat` and a proposition, with one more universe step, and
    // with each arm passing `g` on at its own refined type. CLAIMED: the
    // universe of a carried parameter does not limit which goals a match has.
    // THE GAP: every universe here is a literal, and the index is `Nat`.
    on_elaboration_stack(|| {
        checks(&nested(&format!("fn s {XY} {PG} : Nat"), ["Zero"; 4]));
        checks(&nested(
            &format!("fn s {XY} {PG} : Nat → Nat"),
            ["λk. k"; 4],
        ));
        checks(&nested(
            &format!("theorem s {XY} {PG} : Equal Nat n n"),
            ["Refl"; 4],
        ));
        checks(&nested(
            &format!(
                "fn s {XY} (g : Holds (feq n x y) → Type 1) (h : Holds (feq n x y) → Type) : Nat"
            ),
            ["Zero"; 4],
        ));
        checks(&nested(
            &format!("fn s {XY} {PG} {TAKE} : Nat"),
            [
                "take True g",
                "take False g",
                "take False g",
                "take (feq m i j) g",
            ],
        ));
        checks(&nested(
            &format!("fn s {XY} {PG} {TAKE} : Nat → Nat"),
            [
                "λk. take True g",
                "λk. take False g",
                "λk. take False g",
                "λk. take (feq m i j) g",
            ],
        ));
    });
}

#[test]
fn a_proof_recurses_with_a_parameter_in_a_larger_universe() {
    // MEASURED: `feq_sound` with `g` as an added parameter checks and adds no
    // trust, with its premise as a parameter and behind an arrow. CLAIMED: the
    // recursive arm transports `g` at its own universe; without that the
    // selector is accepted and the outer match is refused.
    on_elaboration_stack(|| {
        checks(&nested(
            &format!("theorem s {XY} {PG} : Equal (Fin n) x y"),
            [
                "Refl",
                "absurd p",
                "absurd p",
                "cong (Fin m) (Fin (Suc m)) i j (FSuc m) (s m i j p g)",
            ],
        ));
        checks(&nested(
            &format!(
                "theorem s {XY} (g : Holds (feq n x y) → Type) : Holds (feq n x y) → Equal (Fin n) x y"
            ),
            [
                "λp. Refl",
                "λp. absurd p",
                "λp. absurd p",
                "λp. cong (Fin m) (Fin (Suc m)) i j (FSuc m) (s m i j g p)",
            ],
        ));
    });
}

#[test]
fn a_function_shaped_proposition_beside_a_larger_universe_checks() {
    // The Architect's rows f1 and f3. MEASURED: both check and add no trust.
    // CLAIMED: a function-shaped goal that cannot be stated at the parameter's
    // universe is planned in place on the two routes the nested rows do not
    // take: `g` mentions the scrutinee in the first and not in the second.
    on_elaboration_stack(|| {
        checks(
            "theorem f1 (m : Nat) (y : Fin (Suc m)) (g : Holds (feq (Suc m) y y) → Type) \
             : (p : Holds (feq (Suc m) y y)) → Equal Nat m m =\n  \
             match y { FZero _ ↦ λp. Refl; FSuc _ j ↦ λp. Refl }\n",
        );
        checks(
            "theorem f3 (m : Nat) (y : Fin (Suc m)) (g : Fin (Suc m) → Type) \
             (h : (z : Fin (Suc m)) → g z → Equal Nat m m) \
             : (z : Fin (Suc m)) → g z → Equal Nat m m =\n  \
             match y { FZero _ ↦ λz w. h z w; FSuc _ j ↦ λz w. h z w }\n",
        );
    });
}

#[test]
fn a_wrong_arm_beside_a_larger_universe_is_refused_in_the_arm() {
    // AC-3, item 2. MEASURED: `take True g` in a cross arm, a `Bool` where
    // `Nat` is due, and the recursive call with `i` and `j` swapped are type
    // errors located in that arm. The tests above check the first two with the
    // arm corrected. THE GAP: four wrong arms.
    on_elaboration_stack(|| {
        refused_in_arm(
            &nested(
                &format!("fn s {XY} {PG} {TAKE} : Nat"),
                [
                    "take True g",
                    "take True g",
                    "take False g",
                    "take (feq m i j) g",
                ],
            ),
            "FSuc _ j ↦ take True g",
        );
        refused_in_arm(
            &nested(
                &format!("fn s {XY} {PG} {TAKE} : Nat → Nat"),
                [
                    "λk. take True g",
                    "λk. take True g",
                    "λk. take False g",
                    "λk. take (feq m i j) g",
                ],
            ),
            "FSuc _ j ↦ λk. take True g",
        );
        refused_in_arm(
            &nested(
                &format!("fn s {XY} {PG} : Nat"),
                ["Zero", "True", "Zero", "Zero"],
            ),
            "FSuc _ j ↦ True",
        );
        checks(&nested(
            &format!("fn s {XY} {PG} : Nat"),
            ["Zero", "Zero", "Zero", "Suc (s m i j p g)"],
        ));
        refused_in_arm(
            &nested(
                &format!("fn s {XY} {PG} : Nat"),
                ["Zero", "Zero", "Zero", "Suc (s m j i p g)"],
            ),
            "FSuc _ j ↦ Suc (s m j i p g)",
        );
    });
}

#[test]
fn a_missing_inner_arm_is_reported_as_missing() {
    // AC-2, item 3. MEASURED: omitting any one of the four inner arms, with
    // goal `Nat` and `Nat → Nat`, with and without `p`, names the omitted
    // constructor at the inner match. CLAIMED: a carried parameter changes
    // neither which arms are required nor how a missing one is reported.
    on_elaboration_stack(|| {
        for premise in ["", " (p : Holds (feq n x y))"] {
            for (goal, body) in [("Nat", "Zero"), ("Nat → Nat", "λk. k")] {
                for omitted in 0..4 {
                    let (constructor, arity) = [("FZero", 1), ("FSuc", 2)][omitted % 2];
                    let kept = ["FSuc _ j", "FZero _"][omitted % 2];
                    let incomplete = format!("match y {{ {kept} ↦ {body} }}");
                    let complete = format!("match y {{ FZero _ ↦ {body}; FSuc _ j ↦ {body} }}");
                    let (zero, suc) = if omitted < 2 {
                        (&incomplete, &complete)
                    } else {
                        (&complete, &incomplete)
                    };
                    missing_arm(
                        &format!(
                            "fn s {XY}{premise} : {goal} =\n  \
                             match x {{ FZero m ↦ {zero}; FSuc m i ↦ {suc} }}\n"
                        ),
                        &incomplete,
                        constructor,
                        arity,
                    );
                }
            }
        }
    });
}

#[test]
fn a_parameter_does_not_excuse_a_missing_arm() {
    // Spec 34 §4.3: an arm may be omitted exactly when the constructor is
    // impossible at the scrutinee's index. MEASURED: where a parameter's type
    // is refuted in an arm but the index is not, omitting the arm is reported,
    // and writing it with `absurd` checks. The rows are a top-level match, one
    // with a compound index, one inside a match on `Bool`, and one on a family
    // whose second index has a type that mentions the first. THE GAP: the last
    // row has no written form here.
    on_elaboration_stack(|| {
        let single = "fn e (n : Nat) (x : Fin n) (q : Holds (isz n x)) : Nat =\n  ";
        missing_arm(
            &format!("{single}match x {{ FZero m ↦ Zero }}\n"),
            "match x { FZero m ↦ Zero }",
            "FSuc",
            2,
        );
        checks(&format!(
            "{single}match x {{ FZero m ↦ Zero; FSuc m i ↦ absurd q }}\n"
        ));

        let incomplete = "match y { FSuc _ j ↦ Zero }";
        let complete = "match y { FZero _ ↦ absurd p; FSuc _ j ↦ Zero }";
        let top = |body: &str| format!("fn t {TOP} : Nat =\n  {body}\n");
        missing_arm(&top(incomplete), incomplete, "FZero", 1);
        checks(&top(complete));
        let inside = |body: &str| {
            format!("fn t (b : Bool) {TOP} : Nat =\n  match b {{ True ↦ {body}; False ↦ Zero }}\n")
        };
        missing_arm(&inside(incomplete), incomplete, "FZero", 1);
        checks(&inside(complete));

        missing_arm(
            "data P : (n : Nat) → Fin n → Type where {\n  \
             PZ : (n : Nat) → P (Suc n) (FZero n);\n  \
             PS : (n : Nat) → (i : Fin n) → P (Suc n) (FSuc n i)\n}\n\
             fn isp (n : Nat) (z : Fin n) (x : P n z) : Bool =\n  \
             match x { PZ m ↦ False; PS m i ↦ True }\n\
             fn e (m : Nat) (x : P (Suc m) (FZero m)) \
             (q : Holds (isp (Suc m) (FZero m) x)) : Nat =\n  \
             match x { PS _ i ↦ Zero }\n",
            "match x { PS _ i ↦ Zero }",
            "PZ",
            1,
        );
    });
}

/// Two functions that call each other from a match on the record they are
/// indexed by, with `arms` as that match's arms after `M`'s.
fn mutual_pair(scrutinee: &str, arms: &str) -> String {
    let function = |name: &str, partner: &str| {
        format!(
            "fn {name} (fuel : Nat) (i : Nat) (f : Bool) : W ({scrutinee}) =\n  \
             match fuel {{\n    Zero ↦ MkW ({scrutinee});\n    \
             Suc s ↦ match ({scrutinee}) {{ M l lf ↦ {partner} s l lf{arms} }}\n  }}\n"
        )
    };
    format!(
        "data C = M Nat Bool | O Nat Bool\n\
         data W : C → Type where {{ MkW : (w : C) → W w }}\n\
         fn mk (i : Nat) (f : Bool) : C = M i f\n{}{}",
        function("a", "b"),
        function("b", "a")
    )
}

#[test]
fn a_mutual_call_does_not_excuse_a_missing_arm() {
    // Spec 34 §4.3: every constructor of a type without indices needs an arm.
    // MEASURED: in a mutually recursive pair whose arm calls the partner, a
    // match on `M i f` without an arm for `O` names `O`. With the arm written
    // it checks, on `M i f` and on a function that computes it, and adds no
    // trust. A wrong arm for `O` is a type error at that match. CLAIMED: the
    // equation the partner's result adds excuses no arm and refuses no complete
    // match. THE GAP: one record type with two constructors. The error names
    // the match, not the arm. The outer match unfolds `mk` in the goal, so
    // there an arm keeps the goal's own index.
    on_elaboration_stack(|| {
        let incomplete = "match (M i f) { M l lf ↦ b s l lf }";
        missing_arm(&mutual_pair("M i f", ""), incomplete, "O", 2);
        checks(&mutual_pair("M i f", "; O l lf ↦ MkW (O l lf)"));
        checks(&mutual_pair("mk i f", "; O l lf ↦ MkW (mk i f)"));
        let complete = "match (M i f) { M l lf ↦ b s l lf; O l lf ↦ MkW (O l lf) }";
        let wrong = "match (M i f) { M l lf ↦ b s l lf; O l lf ↦ Zero }";
        let right = mutual_pair("M i f", "; O l lf ↦ MkW (O l lf)");
        assert_eq!(right.matches(complete).count(), 1, "one {complete}");
        refused_in_arm(&right.replace(complete, wrong), wrong);
    });
}

#[test]
fn an_impossible_index_still_excuses_a_missing_arm() {
    // The other side of §4.3. MEASURED: an arm is omitted where the first
    // index, the second of two independent indices, or an index beside a
    // carried parameter refutes it. CLAIMED: every index equation is
    // consulted, and only the parameters after them are not.
    on_elaboration_stack(|| {
        checks("fn e (x : Fin Zero) : Nat = match x { }\n");
        checks("fn e (x : Fin Zero) (q : Holds (isz Zero x)) : Nat = match x { }\n");
        checks(
            "data W : Bool → Bool → Type where { WT : W True True; WF : W False False }\n\
             fn e (b : Bool) (w : W b True) : Nat = match w { WT ↦ Zero }\n",
        );
    });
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

/// What each closed `Nat` call returns after `source`. The kernel's normal form
/// and the interpreter each compute the emitted body, and must agree.
fn results<const N: usize>(source: &str, calls: [&str; N]) -> [u64; N] {
    let mut env = fin_env();
    env.elaborate_file(source)
        .unwrap_or_else(|error| panic!("{source}: {error:?}"));
    let nat = CheckedNatIds::from_prelude(&env.prelude_env);
    let mut slot = 0;
    calls.map(|call| {
        slot += 1;
        let ids = env
            .elaborate_file(&format!("const call{slot} : Nat = {call}\n"))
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
    })
}

/// `value` gives the number a `Fin` stands for, so a result shows which field
/// an arm used. `same` is a premise that holds of every pair.
const VALUE: &str = "\
fn value (n : Nat) (x : Fin n) : Nat =
  match x { FZero m ↦ Zero; FSuc m i ↦ Suc (value m i) }
theorem same (n : Nat) (x : Fin n) (y : Fin n) : Equal Bool (feq n x y) (feq n x y) = Refl
";

#[test]
fn accepted_functions_return_what_their_arms_say() {
    // MEASURED: closed calls of one function per repaired shape enter every
    // arm and return the number that arm states, in the kernel and in the
    // interpreter. CLAIMED: the emitted body keeps each arm in its place with
    // its own fields, and recursion passes the larger parameter on. THE GAP:
    // two functions.
    on_elaboration_stack(|| {
        let two = "(Suc (Suc Zero))";
        let three = "(Suc (Suc (Suc Zero)))";
        // 0 and 1 in `Fin 2`; 0, 1 and 2 in `Fin 3`.
        let low = "(FZero (Suc Zero))";
        let high = "(FSuc (Suc Zero) (FZero Zero))";
        let zero = format!("(FZero {two})");
        let one = format!("(FSuc {two} {low})");
        let last = format!("(FSuc {two} {high})");

        let top = format!(
            "{VALUE}fn t (m : Nat) (i : Fin m) (y : Fin (Suc m)) \
             (p : Equal Bool (feq (Suc m) (FSuc m i) y) (feq (Suc m) (FSuc m i) y)) : Nat =\n  \
             match y {{ FZero _ ↦ value m i; FSuc _ j ↦ Suc (Suc (Suc (value m j))) }}\n"
        );
        let call =
            |i: &str, y: &str| format!("t {two} {i} {y} (same {three} (FSuc {two} {i}) {y})");
        assert_eq!(
            results(
                &top,
                [
                    call(low, &zero).as_str(),
                    call(high, &zero).as_str(),
                    call(low, &one).as_str(),
                    call(low, &last).as_str(),
                ]
            ),
            [0, 1, 3, 4]
        );

        let larger = format!(
            "{VALUE}{}",
            nested(
                &format!("fn s {XY} (g : Equal Bool (feq n x y) (feq n x y) → Type) : Nat"),
                [
                    "Zero",
                    "Suc (value m j)",
                    "Suc (Suc (Suc (value m i)))",
                    "Suc (Suc (Suc (Suc (Suc (s m i j g)))))",
                ],
            )
        );
        let call = |x: &str, y: &str| format!("s {three} {x} {y} (λq. Nat)");
        assert_eq!(
            results(
                &larger,
                [
                    call(&zero, &zero).as_str(),
                    call(&zero, &last).as_str(),
                    call(&last, &zero).as_str(),
                    call(&one, &last).as_str(),
                    call(&one, &one).as_str(),
                ]
            ),
            [0, 2, 4, 6, 5]
        );
    });
}
