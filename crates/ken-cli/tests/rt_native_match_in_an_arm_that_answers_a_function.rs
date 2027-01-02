//! LANG-NATIVE-MATCH-IN-AN-ARM-THAT-ANSWERS-A-FUNCTION: a match whose arm is another match
//! builds natively also if both answer a function of a proof about what is matched on, and a
//! value keeps its form when only proofs in it speak of another number.
//!
//! **Source.** `spec/40-runtime/42-evaluation.md` section 2; `spec/10-kernel/16-observational.md`
//! section 8.2; Architect `evt_2qbkdzs3xfcy0`.
//!
//! **Promise classes.** Durable invariants: that these programs build, and that they end or
//! fault as `ken run` does. The refusals of a type that really differs are durable too: a
//! value of one type would be read as one of another.
//!
//! **MEASURED:** how both lanes end for some numbers of operands, with which the program
//! computes. **CLAIMED:** the proof goes through the inner match, and no work moves with it.
//! **GAP:** the listed forms. An argument behind the proof that computes is refused, with an
//! inner match and without one.

#![cfg(target_os = "linux")]

#[path = "support/native_library.rs"]
mod native_library;

use native_library::PROFILE;
use std::path::Path;
use std::process::{Command, Output};

const KEN: &str = env!("CARGO_BIN_EXE_ken");

/// What the rows share. `fails 3` divides by zero, and no other number of operands does.
const SHARED: &str = "program capabilities FS ReadOnly
import Capability.Process.Exit (host_pure)
fn count (xs : List Bytes) : Nat = match xs { Nil ↦ Zero; Cons _ r ↦ Suc (count r) }
fn num (n : Nat) : Int = match n { Zero ↦ 0; Suc m ↦ add_int 1 (num m) }
fn Holds (b : Bool) : Prop = Equal Bool b True
theorem yes (b : Bool) : Equal Bool b b = Refl
theorem same (n : Nat) : Equal Nat n n = Refl
fn small (n : Nat) : Bool = match n { Zero ↦ True; Suc m ↦ small m }
theorem all (n : Nat) : Holds (small n) = match n { Zero ↦ yes True; Suc m ↦ all m }
fn zero_if (x : Int) : Nat = match leq_int x 100 { True ↦ Zero; False ↦ Suc Zero }
fn fails (n : Nat) : Nat = zero_if (div_int 10 (sub_int (num n) 3))
";

/// A program ends with 50 and what `run` answers for the number of its operands.
const MAIN: &str = "
proc main (input : ProcessInput) (_caps : ProgramCaps ReadOnly) : HostIO ReadOnly ExitCode visits [FS] =
  match input { MkProcessInput words _ _ ↦
    host_pure ReadOnly ExitCode (ExitCode.Failure (int_to_uint8_raw (add_int 50 (num (run (count words)))))) }
";

/// The type of most functions below.
const TY: &str = "(d : Nat) → Holds (small n) → Nat";

struct Build {
    folder: tempfile::TempDir,
    output: Output,
}

fn build(functions: &str) -> Build {
    // Under the workspace, so the program finds `catalog/packages` above it.
    let folder = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    let source = folder.path().join("program.ken");
    std::fs::write(&source, format!("{SHARED}{functions}{MAIN}")).unwrap();
    let output = Command::new(KEN)
        .arg("native-build")
        .args([source, folder.path().join("artifact")])
        .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join(PROFILE))
        .output()
        .unwrap();
    Build { folder, output }
}

/// What a run writes and its status, or that it divides by zero.
fn end(output: &Output, fault: i32, message: &str) -> Option<(String, i32)> {
    let error = String::from_utf8_lossy(&output.stderr);
    if output.status.code() == Some(fault) && error.contains(message) {
        return None;
    }
    assert!(error.is_empty(), "{output:?}");
    let written = String::from_utf8(output.stdout.clone()).unwrap();
    Some((written, output.status.code().expect("a status")))
}

fn interpreted(source: &Path, operands: usize) -> Option<(String, i32)> {
    let output = Command::new(KEN)
        .arg("run")
        .arg(source)
        .arg("--")
        .args(std::iter::repeat_n("x", operands))
        .output()
        .unwrap();
    end(&output, 101, "div_int has zero divisor")
}

fn native(program: &Path, operands: usize) -> Option<(String, i32)> {
    let output = Command::new(program)
        .args(std::iter::repeat_n("x", operands))
        .output()
        .unwrap();
    end(&output, 1, "ken native trap: division by zero")
}

/// The ends with 0, 1, 2 and so on operands: 50 and these numbers.
fn all<const N: usize>(answers: [i32; N]) -> [(usize, Option<i32>); N] {
    std::array::from_fn(|operands| (operands, Some(answers[operands])))
}

/// The program builds, and both lanes end so for a number of operands.
#[track_caller]
fn ends(name: &str, functions: &str, ends: &[(usize, Option<i32>)]) {
    let Build { folder, output } = build(functions);
    assert!(output.status.success(), "{name}: {output:?}");
    for (operands, answer) in ends {
        let expected = answer.map(|answer| (String::new(), 50 + answer));
        assert_eq!(
            [
                native(&folder.path().join("artifact/ken-starter"), *operands),
                interpreted(&folder.path().join("program.ken"), *operands),
            ],
            [expected.clone(), expected],
            "{name}, {operands} operands: native, then interpreter"
        );
    }
}

/// `run`, which calls `s n` with `given` behind a loop, so that nothing is known of it.
fn behind_a_loop(s: &str, given: &str) -> String {
    format!(
        "fn s (n : Nat) : {s}
fn go (k : Nat) (n : Nat) : Nat = match k {{ Zero ↦ s n {given}; Suc j ↦ go j n }}
fn run (n : Nat) : Nat = go n n"
    )
}

/// AC-1.
#[test]
fn a_match_in_an_arm_that_answers_a_function_of_a_proof() {
    let s = format!(
        "{TY} = match n {{ Zero ↦ λd p. d;
  Suc m ↦ match m {{ Zero ↦ λd p. Suc d; Suc k ↦ λd p. Suc (Suc d) }} }}"
    );
    ends(
        "nested",
        &behind_a_loop(&s, "(Suc Zero) (all n)"),
        &all([1, 2, 3, 3, 3, 3, 3]),
    );
}

/// Three matches deep; the inner one over a truth value; the function handed on; one that
/// calls itself behind the inner match; and one more argument behind the proof, given later.
#[test]
fn near_forms_of_a_match_in_an_arm() {
    ends(
        "near forms",
        &format!(
            "fn deep (n : Nat) : {TY} = match n {{ Zero ↦ λd p. d;
  Suc m ↦ match m {{ Zero ↦ λd p. Suc d;
    Suc k ↦ match k {{ Zero ↦ λd p. Suc (Suc d); Suc j ↦ λd p. Suc (Suc (Suc d)) }} }} }}
fn on_truth (n : Nat) : {TY} = match n {{ Zero ↦ λd p. d;
  Suc m ↦ match small m {{ True ↦ λd p. Suc d; False ↦ λd p. Suc (Suc d) }} }}
fn nested (n : Nat) : {TY} = match n {{ Zero ↦ λd p. d;
  Suc m ↦ match m {{ Zero ↦ λd p. Suc d; Suc k ↦ λd p. Suc (Suc d) }} }}
fn itself (n : Nat) : Holds (small n) → Nat = match n {{ Zero ↦ λp. Zero;
  Suc m ↦ match m {{ Zero ↦ λp. Suc Zero; Suc k ↦ λp. Suc (Suc (Suc (itself k p))) }} }}
fn later (n : Nat) : Holds (small n) → (d : Nat) → Nat = match n {{ Zero ↦ λp d. d;
  Suc m ↦ match m {{ Zero ↦ λp d. Suc d; Suc k ↦ λp d. Suc (Suc Zero) }} }}
fn ask (b : Nat) (f : Holds (small b) → Nat) (k : Nat) : Nat = match k {{ Zero ↦ f (all b); Suc j ↦ ask b f j }}
fn twice (f : Nat → Nat) (k : Nat) : Nat = match k {{ Zero ↦ f (f Zero); Suc j ↦ twice f j }}
fn plus (a : Nat) (b : Nat) : Nat = match a {{ Zero ↦ b; Suc m ↦ Suc (plus m b) }}
fn go (k : Nat) (n : Nat) : Nat = match k {{
  Zero ↦ plus (deep n (Suc Zero) (all n)) (plus (on_truth n Zero (all n)) (itself n (all n)));
  Suc j ↦ go j n }}
fn run (n : Nat) : Nat =
  plus (go n n) (plus (ask n (nested n Zero) n) (twice (later n (all n)) n))"
        ),
        &all([1, 7, 11, 13, 15]),
    );
}

/// The proof is an equation, and behind it stands a value of a family with an index. The
/// inner match stands in the first arm, and in the second one over work that faults.
#[test]
fn a_match_in_an_arm_that_answers_a_function_of_an_indexed_value() {
    const FIN: &str = "data Fin : Nat → Type where {
  FZero : (n : Nat) → Fin (Suc n); FSuc : (n : Nat) → Fin n → Fin (Suc n) }
fn rank (n : Nat) (x : Fin n) : Nat = match x { FZero _ ↦ Suc Zero; FSuc m y ↦ Suc (rank m y) }
fn top (n : Nat) : Fin (Suc n) = match n { Zero ↦ FZero Zero; Suc m ↦ FSuc (Suc m) (top m) }
fn plus (a : Nat) (b : Nat) : Nat = match a { Zero ↦ b; Suc m ↦ Suc (plus m b) }
";
    for (name, arms, expected) in [
        (
            "in the first arm",
            "FZero m ↦ match small m { True ↦ λq y. Suc (Suc (rank (Suc m) y)); False ↦ λq y. rank (Suc m) y };
  FSuc m i ↦ λq y. plus (rank (Suc m) y) (Suc (Suc (Suc Zero)))",
            &all([6, 8, 9, 10, 11])[..],
        ),
        (
            "over work that faults",
            "FZero m ↦ λq y. Suc (Suc (rank (Suc m) y));
  FSuc m i ↦ match fails (Suc m) { Zero ↦ λq y. plus (rank (Suc m) y) (Suc (Suc (Suc Zero))); Suc k ↦ λq y. rank (Suc m) y }",
            &[(1, Some(8)), (2, None), (3, Some(10))][..],
        ),
    ] {
        let functions = format!(
            "{FIN}fn pick (n : Nat) (x : Fin n) : Equal Nat n n → Fin n → Nat = match x {{
  {arms} }}
fn go (k : Nat) (n : Nat) (x : Fin n) (y : Fin n) : Nat = match k {{ Zero ↦ pick n x (same n) y; Suc j ↦ go j n x y }}
fn run (n : Nat) : Nat = plus (go n (Suc n) (top n) (FZero n)) (go n (Suc n) (FZero n) (top n))"
        );
        ends(name, &functions, expected);
    }
}

/// AC-3. Work that faults in front of the `λ`s of an inner arm, between the two matches, and
/// as what the inner match is over.
#[test]
fn work_around_the_inner_match_keeps_its_fault() {
    for (name, arm, two) in [
        (
            "in an inner arm",
            "match m { Zero ↦ λd. let x : Nat = fails m in λp. d; Suc k ↦ λd. let x : Nat = fails n in λp. Suc d }",
            2,
        ),
        (
            "between the matches",
            "let x : Nat = fails n in match m { Zero ↦ λd p. Suc d; Suc k ↦ λd p. Suc (Suc d) }",
            3,
        ),
        (
            "what the inner match is over",
            "match fails n { Zero ↦ λd p. Suc d; Suc k ↦ λd p. Suc (Suc d) }",
            2,
        ),
    ] {
        let s = format!("{TY} = match n {{ Zero ↦ λd p. d; Suc m ↦ {arm} }}");
        ends(
            name,
            &behind_a_loop(&s, "(Suc Zero) (all n)"),
            &[(2, Some(two)), (3, None)],
        );
    }
}

/// AC-3. Work that faults in an argument, which no arm reads, and between the `λ` of the
/// proof and the next one.
#[test]
fn work_in_or_between_the_arguments_keeps_its_fault() {
    let unread = format!(
        "{TY} = match n {{ Zero ↦ λd p. Zero;
  Suc m ↦ match m {{ Zero ↦ λd p. Suc Zero; Suc k ↦ λd p. Suc (Suc Zero) }} }}"
    );
    let between = "Holds (small n) → (d : Nat) → Nat = match n { Zero ↦ λp d. d;
  Suc m ↦ match m { Zero ↦ λp. let x : Nat = fails n in λd. Suc d;
    Suc k ↦ λp. let x : Nat = fails n in λd. Suc (Suc d) } }";
    for (name, s, given, two) in [
        ("an argument", &unread[..], "(fails n) (all n)", 2),
        ("between two", between, "(all n) n", 4),
    ] {
        ends(name, &behind_a_loop(s, given), &[(2, Some(two)), (3, None)]);
    }
}

/// The argument is a number or a truth value, and a function of a number or of a proof, as
/// the matched number says. Both are refused before the rule of this package asks.
#[test]
fn an_argument_whose_type_differs_stays_refused() {
    for (name, functions, one) in [
        (
            "a value",
            "fn Arg (n : Nat) : Type = match n { Zero ↦ Nat; Suc _ ↦ Bool }
fn bit (b : Bool) : Nat = match b { True ↦ Suc Zero; False ↦ Zero }
fn arg (n : Nat) : Arg n = match n { Zero ↦ Suc Zero; Suc _ ↦ True }
fn s (n : Nat) : Arg n → Nat = match n { Zero ↦ λx. x;
  Suc m ↦ match m { Zero ↦ λx. bit x; Suc k ↦ λx. Suc (bit x) } }",
            1,
        ),
        (
            "a function",
            "fn Arg (n : Nat) : Type = match n { Zero ↦ Nat → Nat; Suc _ ↦ Holds True → Nat }
fn arg (n : Nat) : Arg n = match n { Zero ↦ λx. Suc x; Suc _ ↦ λp. Suc Zero }
fn s (n : Nat) : Arg n → Nat = match n { Zero ↦ λg. g Zero;
  Suc m ↦ match m { Zero ↦ λg. g (yes True); Suc k ↦ λg. Suc (g (yes True)) } }",
            1,
        ),
    ] {
        let functions = format!(
            "{functions}
fn go (k : Nat) (n : Nat) : Nat = match k {{ Zero ↦ s n (arg n); Suc j ↦ go j n }}
fn run (n : Nat) : Nat = go n n"
        );
        let Build { folder, output } = build(&functions);
        let error = String::from_utf8_lossy(&output.stderr);
        assert!(
            !output.status.success()
                && error.contains("error[E0075]")
                && error.contains("in lane unsupported_dependent_motive:"),
            "{name}: {output:?}"
        );
        let end = interpreted(&folder.path().join("program.ken"), 1);
        assert_eq!(end, Some((String::new(), 50 + one)), "{name}");
    }
}

/// A family `P` with this field `field`, whose value is taken out of a family with an index.
/// The arm answers a `P` of the number in that value, and the match one of the number outside:
/// a cast, which stays because the value comes through a loop.
fn cast(own: &str, constructors: &str, value: &str, low: &str) -> String {
    format!(
        "{own}
data P (p : Nat) : Type where {{ {constructors} }}
data Is : Nat → Type where {{ MkIs : (k : Nat) → P k → Is k }}
fn made (n : Nat) (v : Nat) : Is n = MkIs n ({value})
fn taken (n : Nat) (i : Is n) : P n = match i {{ MkIs k p ↦ p }}
fn low (n : Nat) (x : P n) : Nat = match x {{ {low} }}
fn go (k : Nat) (n : Nat) (i : Is n) : Nat = match k {{ Zero ↦ low n (taken n i); Suc j ↦ go j n i }}
fn run (n : Nat) : Nat = go n n (made n (Suc n))"
    )
}

const DIV: &str =
    "data Div (d : Nat) (n : Nat) : Type where { MkDiv : (q : Nat) → Equal Nat n n → Div d n }
data Either_ (a : Omega) (c : Omega) : Type where { L : a → Either_ a c; R : c → Either_ a c }";

/// Architect `evt_5q19ytbst185c`. A value is taken for one of another number, which only
/// proofs in it name: in a family of its own, under a proposition that is a parameter, in
/// the family itself, in a list of it, one family further in, and in what a parameter
/// answers. What is read after the cast is what was stored.
#[test]
fn a_value_keeps_its_form_when_only_proofs_name_the_number() {
    for (name, own, constructors, value, low, answers) in [
        (
            "a family",
            DIV,
            "MkP : Nat → Div Zero p → P p",
            "MkP n v (MkDiv Zero n v (same n))",
            "MkP v d ↦ match d { MkDiv q _ ↦ Suc q }",
            [2, 3, 4],
        ),
        (
            "a proposition",
            DIV,
            "MkP : Nat → Either_ (Equal Nat p p) (Equal Nat Zero Zero) → P p",
            "MkP n v (L (Equal Nat n n) (Equal Nat Zero Zero) (same n))",
            "MkP v e ↦ match e { L _ ↦ v; R _ ↦ Zero }",
            [1, 2, 3],
        ),
        (
            "itself",
            "",
            "End : Equal Nat p p → P p; MkP : Nat → P p → P p",
            "MkP n v (MkP n (Suc v) (End n (same n)))",
            "End _ ↦ Zero; MkP _ r ↦ match r { End _ ↦ Zero; MkP w _ ↦ w }",
            [2, 3, 4],
        ),
        (
            "a list of itself",
            "",
            "MkP : Nat → List (P p) → P p",
            "MkP n v (Cons (P n) (MkP n (Suc v) (Nil (P n))) (Nil (P n)))",
            "MkP v r ↦ match r { Nil ↦ v; Cons x _ ↦ match x { MkP w _ ↦ w } }",
            [2, 3, 4],
        ),
        (
            "what a parameter answers",
            "fn Ek (n : Nat) : Prop = Equal Nat n n
data Wf (f : Nat → Omega) (q : Nat) : Type where { MkWf : Nat → f q → Wf f q }",
            "MkP : Nat → Wf Ek p → P p",
            "MkP n v (MkWf Ek n (Suc v) (same n))",
            "MkP v r ↦ match r { MkWf w _ ↦ w }",
            [2, 3, 4],
        ),
    ] {
        ends(name, &cast(own, constructors, value, low), &all(answers));
    }
}

/// What is stored is a function of a number or of a truth value, as the number says: in a
/// field, one family further in, behind the field that holds the family itself, and through
/// a parameter that answers types.
#[test]
fn a_value_whose_form_differs_with_the_number_stays_refused() {
    const SEL: &str = "fn Sel (n : Nat) : Type = match n { Zero ↦ Nat; Suc _ ↦ Bool }";
    for (name, own, constructors, value, low) in [
        (
            "a field",
            "",
            "MkP : Nat → (Sel p → Nat) → P p",
            "MkP n v (λx. Zero)",
            "MkP v _ ↦ v",
        ),
        (
            "further in",
            "data B (p : Nat) : Type where { MkB : Nat → (Sel p → Nat) → B p }",
            "MkP : Nat → B p → P p",
            "MkP n v (MkB n v (λx. Zero))",
            "MkP v _ ↦ v",
        ),
        (
            "behind itself",
            "",
            "End : Equal Nat p p → P p; MkP : Nat → P p → (Sel p → Nat) → P p",
            "MkP n v (End n (same n)) (λx. Zero)",
            "End _ ↦ Zero; MkP v _ _ ↦ v",
        ),
        (
            "through a parameter",
            "fn G (n : Nat) : Type = Sel n → Nat
data Ho (f : Nat → Type) (q : Nat) : Type where { MkHo : f q → Ho f q }",
            "MkP : Nat → Ho G p → P p",
            "MkP n v (MkHo G n (λx. Zero))",
            "MkP v _ ↦ v",
        ),
    ] {
        let functions = cast(&format!("{SEL}\n{own}"), constructors, value, low);
        let Build { folder, output } = build(&functions);
        let error = String::from_utf8_lossy(&output.stderr);
        assert!(
            !output.status.success()
                && error.contains("error[E0075]")
                && error.contains("uses unsupported body term cast"),
            "{name}: {output:?}"
        );
        let end = interpreted(&folder.path().join("program.ken"), 1);
        assert_eq!(end, Some((String::new(), 52)), "{name}");
    }
}
