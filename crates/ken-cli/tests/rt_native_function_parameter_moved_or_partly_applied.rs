//! LANG-NATIVE-FUNCTION-PARAMETER-PARTLY-APPLIED-OR-MOVED: a function that hands on its own
//! function parameter with some of its arguments, as in `inner n (l 5)`, or in another place
//! of a recursive call, as in `p s l k`, builds natively like the same program with a `λ`.
//!
//! **Promise classes.** That the native program writes and answers, or faults, as `ken run`
//! does is a durable invariant (`spec/40-runtime/42-evaluation.md` §2), and so is that these
//! programs build. The answers are what the text of each program says. The refusals are
//! durable for functions that do work between two of their arguments: with a `λ` around
//! them that work would be lost. The others are transition sentinels, and their rows name
//! what retires them.
//!
//! **MEASURED:** what both lanes write and their exit status for zero to three arguments,
//! whose number the program computes with. **CLAIMED:** an argument that is given early is
//! computed once, before the function is handed on; parameters may change places in any
//! order, and a loop that does so needs no more memory than one that does not. **GAP:** the
//! listed forms.

#![cfg(target_os = "linux")]

use std::path::Path;
use std::process::{Command, Output};

const KEN: &str = env!("CARGO_BIN_EXE_ken");

/// The resources of a program: `nodes` values, and what they hold.
fn profile(nodes: usize) -> String {
    let region = format!(
        r#"{{"nodes":{nodes},"words":{},"data_bytes":{},"native_int_limbs":65536}}"#,
        nodes * 4,
        nodes * 16
    );
    format!(
        r#"{{"runtime":{{"invocation_epochs":18446744073709551615}},"call_events":{{"event_generations":18446744073709551615,"live_pending_slots":256}},"invocation":{region},"persistent":{region}}}"#
    )
}

const USUAL: usize = 65536;

/// What the rows share. A program ends with `start` of the number of its arguments, as a
/// `Nat` and as an `Int`.
const SHARED: &str = "program capabilities FS FullAccess

import Capability.Process.Exit (host_bind, host_console, host_pure)

import Capability.Console.Text (write)

def Ans = Int
fn int_of (n : Nat) : Int = match n { Zero ↦ 0; Suc m ↦ add_int 1 (int_of m) }
fn count (w : List Bytes) : Nat = match w { Nil ↦ Zero; Cons _ r ↦ Suc (count r) }
proc say (t : Bytes) (next : HostIO FullAccess Ans) : HostIO FullAccess Ans visits [Console] =
  host_bind FullAccess (Result IOError Unit) Ans
    (host_console FullAccess (Result IOError Unit) (write ConsoleStream.Stdout t)) (λ_. next)
proc a_ (a : Int) : HostIO FullAccess Ans visits [Console] = say b\"A\" (host_pure FullAccess Ans (add_int a 1))
proc b_ (b : Int) : HostIO FullAccess Ans visits [Console] = say b\"B\" (host_pure FullAccess Ans (add_int b 20))
proc c_ (c : Int) : HostIO FullAccess Ans visits [Console] = say b\"C\" (host_pure FullAccess Ans (add_int c 7))
proc l_ (a : Int) (b : Int) : HostIO FullAccess Ans visits [Console] =
  say b\"L\" (host_pure FullAccess Ans (add_int (mul_int a 3) b))
-- They hand their function on unchanged. The second one never calls it.
proc inner (fuel : Nat) (n : Int) (k : Int → HostIO FullAccess Ans) : HostIO FullAccess Ans visits [Console] =
  match fuel { Zero ↦ k n; Suc s ↦ inner s (add_int n 10) k }
proc idle (fuel : Nat) (n : Int) (k : Int → HostIO FullAccess Ans) : HostIO FullAccess Ans visits [Console] =
  match fuel { Suc s ↦ idle s (add_int n 10) k;
    Zero ↦ match leq_int n 100 { True ↦ say b\"N\" (host_pure FullAccess Ans n); False ↦ k n } }
fn pure_inner (fuel : Nat) (n : Int) (k : Int → Int) : Int =
  match fuel { Zero ↦ k n; Suc s ↦ pure_inner s (add_int n 10) k }
fn pure_idle (fuel : Nat) (n : Int) (k : Int → Int) : Int = match fuel {
  Zero ↦ match leq_int n 100 { True ↦ n; False ↦ k n }; Suc s ↦ pure_idle s (add_int n 10) k }
";

const MAIN: &str = "
proc main (input : ProcessInput) (_caps : ProgramCaps FullAccess) : HostIO FullAccess ExitCode visits [FS, Console] =
  match input { MkProcessInput words _ _ ↦
    host_bind FullAccess Ans ExitCode (start (count words) (int_of (count words)))
      (λr. host_pure FullAccess ExitCode (ExitCode.Failure (int_to_uint8_raw r))) }
";

struct Build {
    folder: tempfile::TempDir,
    output: Output,
}

fn build(declarations: &str, nodes: usize) -> Build {
    // Under the workspace, so the program finds `catalog/packages` above it.
    let folder = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    let path = |name: &str| folder.path().join(name);
    let program = format!("{SHARED}{declarations}{MAIN}");
    std::fs::write(path("program.ken"), program).unwrap();
    std::fs::write(path("profile.json"), profile(nodes)).unwrap();
    std::fs::create_dir(path("artifact")).unwrap();
    let output = Command::new(KEN)
        .arg("native-build")
        .args(["program.ken", "artifact", "profile.json"].map(path))
        .output()
        .unwrap();
    Build { folder, output }
}

/// What a run writes and its status, or, for `None`, that it divides by zero.
type End = Option<(&'static str, i32)>;

fn end(output: &Output, fault: i32, message: &str) -> Option<(String, i32)> {
    let stderr = String::from_utf8_lossy(&output.stderr);
    if output.status.code() == Some(fault) && stderr.contains(message) {
        return None;
    }
    let written = String::from_utf8(output.stdout.clone()).unwrap();
    assert!(stderr.is_empty(), "{output:?}");
    Some((written, output.status.code().expect("a status")))
}

/// The program builds, and both lanes end as `expected` says for no argument, for one, and
/// so on.
#[track_caller]
fn answers(declarations: &str, expected: [End; 4]) {
    answers_with(USUAL, declarations, &expected);
}

#[track_caller]
fn answers_with(nodes: usize, declarations: &str, expected: &[End]) {
    let Build { folder, output } = build(declarations, nodes);
    assert!(output.status.success(), "{declarations}\n{output:?}");
    let executable = String::from_utf8(output.stdout).unwrap();
    for (count, expected) in expected.iter().enumerate() {
        let arguments = &["a", "b", "c"][..count];
        let native = Command::new(Path::new(executable.trim()))
            .args(arguments)
            .output()
            .unwrap();
        let interpreted = Command::new(KEN)
            .arg("run")
            .arg(folder.path().join("program.ken"))
            .arg("--")
            .args(arguments)
            .output()
            .unwrap();
        let expected = expected.map(|(written, status)| (written.to_string(), status));
        assert_eq!(
            [
                end(&native, 1, "ken native trap: division by zero"),
                end(&interpreted, 101, "div_int has zero divisor"),
            ],
            [expected.clone(), expected],
            "{declarations}\n{count} arguments: native, then interpreter"
        );
    }
}

/// Both lanes check the program, `ken run` ends as `expected` says without arguments, and
/// the native build is refused for `reason`.
#[track_caller]
fn refuses(declarations: &str, expected: End, reason: &str) {
    let Build { folder, output } = build(declarations, USUAL);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        !output.status.success() && stderr.trim_end().ends_with(reason),
        "{declarations}\n{output:?}"
    );
    let interpreted = Command::new(KEN)
        .arg("run")
        .arg(folder.path().join("program.ken"))
        .output()
        .unwrap();
    let expected = expected.map(|(written, status)| (written.to_string(), status));
    assert_eq!(end(&interpreted, 101, "div_int has zero divisor"), expected);
}

/// `p`, a loop over functions that perform, with its call of itself, and its start.
fn moving(parameters: &str, last: &str, turn: &str, given: &str) -> String {
    let parameters: String = parameters
        .split(' ')
        .map(|name| format!(" ({name} : Int → HostIO FullAccess Ans)"))
        .collect();
    format!(
        "proc p (fuel : Nat) (n : Int){parameters} : HostIO FullAccess Ans visits [Console] =
  match fuel {{ Zero ↦ {last}; Suc s ↦ {turn} }}
proc start (words : Nat) (n : Int) : HostIO FullAccess Ans visits [Console] = p words n {given}"
    )
}

/// `outer`, which hands on `argument`, made of its parameter `l` of two arguments.
fn early(callee: &str, argument: &str) -> String {
    format!(
        "proc outer (fuel : Nat) (n : Int) (l : Int → Int → HostIO FullAccess Ans) : HostIO FullAccess Ans visits [Console] =
  match fuel {{ Zero ↦ {callee} (Suc Zero) n ({argument}); Suc s ↦ outer s (add_int n 1) l }}
proc start (words : Nat) (n : Int) : HostIO FullAccess Ans visits [Console] = outer words n (λa b. l_ a b)"
    )
}

/// The same for functions that perform nothing, with what `start` gives for `l`.
fn pure_early(callee: &str, argument: &str, given: &str) -> String {
    format!(
        "fn outer (fuel : Nat) (n : Int) (l : Int → Int → Int) : Int =
  match fuel {{ Zero ↦ {callee} (Suc Zero) n ({argument}); Suc s ↦ outer s (add_int n 1) l }}
proc start (words : Nat) (n : Int) : HostIO FullAccess Ans visits [Console] =
  host_pure FullAccess Ans (outer words n ({given}))"
    )
}

const TWO: &str = "(λa. a_ a) (λb. b_ b)";
const THREE: &str = "(λa. a_ a) (λb. b_ b) (λc. c_ c)";

/// AC-1. Two parameters change places at each turn.
#[test]
fn two_change_places() {
    answers(
        &moving("k l", "k n", "p s (add_int n 1) l k", TWO),
        [("A", 1), ("B", 22), ("A", 5), ("B", 26)].map(Some),
    );
}

/// AC-1. One takes the place of the other, and stays in its own too.
#[test]
fn one_takes_both_places() {
    answers(
        &moving("k l", "k n", "p s (add_int n 1) l l", TWO),
        [("A", 1), ("B", 22), ("B", 24), ("B", 26)].map(Some),
    );
}

/// AC-1. One moves, and a function that calls the other is new at each turn.
#[test]
fn one_moves_and_one_grows() {
    answers(
        &moving(
            "k l",
            "k n",
            "p s n l (λx. say b\"g\" (k (add_int x 1)))",
            TWO,
        ),
        [("A", 1), ("B", 21), ("gA", 4), ("gB", 24)].map(Some),
    );
}

/// AC-3. Three change places in a circle, and only the first is ever called.
#[test]
fn three_change_places_in_a_circle() {
    answers(
        &moving("k l m", "k n", "p s (add_int n 1) l m k", THREE),
        [("A", 1), ("B", 22), ("C", 11), ("A", 7)].map(Some),
    );
}

/// AC-3. Two change places beside a third that stays.
#[test]
fn two_change_places_beside_one_that_stays() {
    answers(
        &moving(
            "k l m",
            "match leq_int n 2 { True ↦ k n; False ↦ m n }",
            "p s (add_int n 1) l k m",
            THREE,
        ),
        [("A", 1), ("B", 22), ("C", 11), ("C", 13)].map(Some),
    );
}

/// The call that moves them stands in the function that runs after a write.
#[test]
fn they_change_places_after_a_write() {
    answers(
        &moving("k l", "k n", "say b\"t\" (p s (add_int n 1) l k)", TWO),
        [("A", 1), ("tB", 22), ("ttA", 5), ("tttB", 26)].map(Some),
    );
}

/// Two calls of the loop in its own body move them differently.
#[test]
fn two_calls_move_them_differently() {
    answers(
        &moving(
            "k l",
            "k n",
            "match leq_int n 1 { True ↦ p s (add_int n 1) l k; False ↦ p s (add_int n 1) k k }",
            TWO,
        ),
        [("A", 1), ("B", 22), ("A", 5), ("A", 7)].map(Some),
    );
}

/// Two calls from outside give different functions.
#[test]
fn two_calls_from_outside_give_different_functions() {
    let given = "(λa. a_ a) (λb. b_ b)";
    let loops = moving("k l", "k n", "p s (add_int n 1) l k", given).replace(
        &format!("= p words n {given}"),
        &format!(
            "= match leq_int n 1 {{ True ↦ p words n {given}; False ↦ p words n (λc. c_ c) (λa. a_ a) }}"
        ),
    );
    answers(&loops, [("A", 1), ("B", 22), ("C", 11), ("A", 7)].map(Some));
}

/// The functions take two arguments, and the loop gives both.
#[test]
fn functions_of_two_arguments_change_places() {
    answers(
        "proc p (fuel : Nat) (n : Int) (k : Int → Int → HostIO FullAccess Ans) (l : Int → Int → HostIO FullAccess Ans) : HostIO FullAccess Ans visits [Console] =
  match fuel { Zero ↦ k n 7; Suc s ↦ p s (add_int n 1) l k }
proc start (words : Nat) (n : Int) : HostIO FullAccess Ans visits [Console] =
  p words n (λa c. a_ (add_int a c)) (λa c. l_ a c)",
        [("A", 8), ("L", 13), ("A", 12), ("L", 25)].map(Some),
    );
}

/// The same for functions that perform nothing.
#[test]
fn functions_that_perform_nothing_change_places() {
    answers(
        "fn q (fuel : Nat) (n : Int) (k : Int → Int) (l : Int → Int) : Int =
  match fuel { Zero ↦ k n; Suc s ↦ q s (add_int n 1) l k }
proc start (words : Nat) (n : Int) : HostIO FullAccess Ans visits [Console] =
  host_pure FullAccess Ans (q words n (λa. add_int a 1) (λb. mul_int b 20))",
        [("", 1), ("", 40), ("", 5), ("", 120)].map(Some),
    );
}

/// `2^doublings` turns, and one more for each argument.
fn many_turns(doublings: usize) -> String {
    let count = format!("{}Zero{}", "(Suc ".repeat(doublings), ")".repeat(doublings));
    format!(
        "fn twice (n : Nat) : Nat = match n {{ Zero ↦ Zero; Suc m ↦ Suc (Suc (twice m)) }}
fn grown (k : Nat) (n : Nat) : Nat = match k {{ Zero ↦ n; Suc j ↦ grown j (twice n) }}
fn plus (a : Nat) (b : Nat) : Nat = match a {{ Zero ↦ b; Suc m ↦ Suc (plus m b) }}
{}",
        moving("k l", "k n", "p s n l k", TWO).replace(
            "= p words n",
            &format!("= p (plus words (grown {count} (Suc Zero))) n"),
        )
    )
}

/// The functions go on as they are. With a new `λ` around each at every turn this loop
/// takes more values than a program usually has.
#[test]
fn many_turns_need_no_more_memory() {
    answers_with(USUAL, &many_turns(14), &[("A", 1), ("B", 21)].map(Some));
}

/// The same for 131,072 turns, whose number alone is more than a program usually holds.
#[test]
fn a_great_many_turns() {
    answers_with(1 << 23, &many_turns(17), &[("A", 1), ("B", 21)].map(Some));
}

/// AC-1. A parameter of two arguments is handed on with one.
#[test]
fn a_parameter_with_one_argument() {
    answers(
        &early("inner", "l 5"),
        [("L", 25), ("L", 27), ("L", 29), ("L", 31)].map(Some),
    );
}

/// AC-1. A choice between two of these.
#[test]
fn a_choice_between_a_parameter_with_one_argument_and_with_another() {
    answers(
        &early("inner", "match leq_int n 1 { True ↦ l 5; False ↦ l 6 }"),
        [("L", 25), ("L", 30), ("L", 32), ("L", 34)].map(Some),
    );
}

/// AC-2. The early argument can fault.
#[test]
fn an_early_argument_that_faults() {
    answers(
        &early("inner", "l (div_int 12 n)"),
        [None, Some(("L", 30)), Some(("L", 23)), Some(("L", 22))],
    );
}

/// AC-2. It faults also if nobody calls the function.
#[test]
fn an_early_argument_that_faults_where_nobody_calls() {
    answers(
        &early("idle", "l (div_int 12 n)"),
        [None, Some(("N", 12)), Some(("N", 14)), Some(("N", 16))],
    );
}

/// AC-2. In an arm it does not fault where the arm is not taken.
#[test]
fn an_early_argument_in_an_arm_that_is_not_taken() {
    answers(
        &early(
            "inner",
            "match leq_int 1 n { True ↦ l (div_int 12 n); False ↦ l 5 }",
        ),
        [("L", 25), ("L", 30), ("L", 23), ("L", 22)].map(Some),
    );
}

/// AC-2. And it does where the arm is taken, though nobody calls the function.
#[test]
fn an_early_argument_in_an_arm_that_faults_where_nobody_calls() {
    answers(
        &early(
            "idle",
            "match leq_int n 2 { True ↦ l (div_int 12 n); False ↦ l 5 }",
        ),
        [None, Some(("N", 12)), Some(("N", 14)), Some(("N", 16))],
    );
}

/// AC-2. The loop's call of itself makes its new function from another parameter.
#[test]
fn an_early_argument_in_the_loops_own_call() {
    answers(
        "proc p (fuel : Nat) (n : Int) (k : Int → HostIO FullAccess Ans) (l : Int → Int → HostIO FullAccess Ans) : HostIO FullAccess Ans visits [Console] =
  match fuel { Zero ↦ k n; Suc s ↦ p s (add_int n 1) (l (div_int 12 (sub_int 4 n))) l }
proc start (words : Nat) (n : Int) : HostIO FullAccess Ans visits [Console] =
  p words n (λa. a_ a) (λa b. l_ a b)",
        [Some(("A", 1)), Some(("L", 14)), Some(("L", 40)), None],
    );
}

/// AC-1. The same for functions that perform nothing.
#[test]
fn a_pure_parameter_with_one_argument() {
    answers(
        &pure_early("pure_inner", "l 5", "λa b. add_int (mul_int a 3) b"),
        [("", 25), ("", 27), ("", 29), ("", 31)].map(Some),
    );
}

/// AC-2.
#[test]
fn an_early_argument_of_a_pure_parameter_that_faults_where_nobody_calls() {
    answers(
        &pure_early(
            "pure_idle",
            "l (div_int 12 n)",
            "λa b. add_int (mul_int a 3) b",
        ),
        [None, Some(("", 12)), Some(("", 14)), Some(("", 16))],
    );
}

/// AC-2. The early argument takes more than 4,096 values to compute, and the function is
/// called 21 times. The program has 65,536 values, so it ends only if the argument is
/// computed once.
#[test]
fn an_early_argument_is_computed_once() {
    let count = format!("{}Zero{}", "(Suc ".repeat(12), ")".repeat(12));
    let calls = format!("{}Zero{}", "(Suc ".repeat(20), ")".repeat(20));
    let outer = pure_early(
        "pure_inner",
        "l (add_int n 0)",
        "λa b. add_int (sub_int a 4095) b",
    );
    let outer = outer.replace(
        "pure_inner (Suc Zero) n (l (add_int n 0))",
        &format!("sums {calls} n (l (int_of (grown {count} (Suc Zero))))"),
    );
    answers(
        &format!(
            "fn twice (n : Nat) : Nat = match n {{ Zero ↦ Zero; Suc m ↦ Suc (Suc (twice m)) }}
fn grown (k : Nat) (n : Nat) : Nat = match k {{ Zero ↦ n; Suc j ↦ grown j (twice n) }}
fn sums (fuel : Nat) (n : Int) (k : Int → Int) : Int =
  match fuel {{ Zero ↦ k n; Suc s ↦ add_int (k n) (sums s n k) }}
{outer}"
        ),
        [("", 21), ("", 63), ("", 105), ("", 147)].map(Some),
    );
}

/// A function that divides between its two arguments, chosen while the program runs. `ken
/// run` divides by zero where the function gets its first argument, though nobody calls it
/// with the second. With a `λ` for both around the choice this fault would be lost.
#[test]
fn a_chosen_function_that_divides_between_its_arguments_is_refused() {
    refuses(
        &pure_early(
            "pure_idle",
            "l 1",
            "match leq_int n 5 {
  True ↦ λa. match leq_int (div_int 60 (sub_int a 1)) 20 { True ↦ λb. add_int 1 b; False ↦ λb. add_int 2 b };
  False ↦ λa b. add_int a b }",
        ),
        None,
        "ClosureArgument: the argument at parameter 2 of decl:native-program::outer is not a static lexical closure",
    );
}

/// The same where the function gets both arguments at once. If the arm asks for both before
/// it divides, the program builds.
#[test]
fn a_chosen_function_that_divides_is_refused_with_all_arguments_too() {
    let whole = |arm: &str| {
        let given = format!("match leq_int n 5 {{ True ↦ {arm}; False ↦ λa b. add_int a b }}");
        pure_early("pure_inner", "l 1", &given).replace("pure_inner (Suc Zero) n (l 1)", "l 1 n")
    };
    refuses(&whole("λa. let c : Int = div_int 60 (sub_int a n) in λb. add_int c b"), Some(("", 60)), "ClosureArgument: the argument at parameter 2 of decl:native-program::outer is not a static lexical closure");
    answers_with(
        USUAL,
        &whole("λa b. let c : Int = div_int 60 (sub_int a n) in add_int c b"),
        &[Some(("", 60))],
    );
}

/// A definition that divides after its first argument, by its name in the choice.
#[test]
fn a_chosen_name_that_divides_after_its_first_argument_is_refused() {
    let half = "fn half (a : Int) : Int → Int =
  match leq_int (div_int 60 (sub_int a 1)) 20 { True ↦ λb. add_int 1 b; False ↦ λb. add_int 2 b }
";
    refuses(
        &format!(
            "{half}{}",
            pure_early(
                "pure_idle",
                "l 1",
                "match leq_int n 5 { True ↦ half; False ↦ λa b. add_int a b }"
            )
        ),
        None,
        "ClosureArgument: the argument at parameter 2 of decl:native-program::outer is not a static lexical closure",
    );
}

/// The same function without a choice, for one that performs.
#[test]
fn a_function_that_divides_between_its_arguments_is_refused() {
    let given = "(λa. let c : Int = div_int 60 (sub_int a 5) in λb. l_ c b)";
    refuses(
        &early("idle", "l 5").replace("(λa b. l_ a b)", given),
        None,
        "decl:native-program::outer [host_answer_member_not_performed]: decl:native-program::idle requires a host-lowered closure at formal parameter 3",
    );
}

/// Transition sentinel: a parameter that moves is a value, and one that is handed on to
/// another function is none. A package that gives such a function a value retires this row.
#[test]
fn a_parameter_that_moves_and_is_handed_on_to_another_function_is_refused() {
    refuses(
        &moving("k l", "inner (Suc Zero) n k", "p s (add_int n 1) l k", TWO),
        Some(("A", 11)),
        "ClosureArgument: the argument at parameter 2 of decl:native-program::inner is not a static lexical closure",
    );
}

/// Functions of `f : Int → Int → Int`, which give it one argument, and `late`, which divides
/// before it asks for the second one. Each program ends with `answer`.
fn with_late(answer: &str) -> String {
    format!(
        "fn late (a : Int) : Int → Int = let v : Int = div_int 100 a in λb. add_int v b
fn plus (a : Int) (b : Int) : Int = add_int a b
fn never (g : Int → Int) (k : Nat) : Int = match k {{ Zero ↦ 7; Suc m ↦ never g m }}
fn unread (f : Int → Int → Int) (x : Int) (k : Nat) : Int =
  match k {{ Zero ↦ (let h : Int → Int = f x in 7); Suc m ↦ unread f x m }}
fn part (f : Int → Int → Int) (x : Int) (k : Nat) : Int =
  match k {{ Zero ↦ never (f x) (Suc Zero); Suc m ↦ part f x m }}
fn through (f : Int → Int → Int) (x : Int) (k : Nat) : Int =
  match k {{ Zero ↦ part f x (Suc Zero); Suc m ↦ through f x m }}
record Rule {{ run : Int → Int → Int, more : Int }}
fn ruled (d : Rule) (x : Int) (k : Nat) : Int =
  match k {{ Zero ↦ never (d.run x) (Suc Zero); Suc m ↦ ruled d x m }}
proc start (words : Nat) (n : Int) : HostIO FullAccess Ans visits [Console] =
  host_pure FullAccess Ans ({answer})"
    )
}

/// The program divides by zero without arguments, though nobody calls what comes back.
#[track_caller]
fn faults_first(answer: &str, then: i32) {
    let then = Some(("", then));
    answers(&with_late(answer), [None, then, then, then]);
}

/// The counterexamples of `evt_6492j2vvafrpn` and `evt_6kfw7628as7rv`. With a `λ` for both
/// arguments around the parameter the division waits for one that never comes. The twin
/// beside it passes a function that waits for both.
#[test]
fn a_function_that_divides_early_is_passed_for_the_parameter() {
    faults_first("part late n words", 7);
    answers(&with_late("part plus n words"), [Some(("", 7)); 4]);
}

#[test]
fn what_comes_back_from_the_parameter_is_not_read() {
    faults_first("unread late n words", 7);
}

#[test]
fn a_lambda_that_divides_early_in_an_arm_is_passed() {
    faults_first(
        "part (λa. match words { Zero ↦ late a; Suc _ ↦ add_int a }) n words",
        7,
    );
}

#[test]
fn a_function_that_divides_early_is_passed_through_another_function() {
    faults_first("through late n words", 7);
}

#[test]
fn a_function_that_divides_early_is_a_part_of_a_record() {
    faults_first("ruled ({ run = late, more = 1 } : Rule) n words", 7);
}

/// The least of the two decides, also for the call that passes `plus`. Transition sentinel:
/// a package that makes a function of its own for each of the two calls retires the refusal.
#[test]
fn one_of_two_calls_passes_a_function_that_divides_early() {
    faults_first("add_int (unread plus 3 words) (unread late n words)", 14);
    let both_plus = with_late("add_int (part plus 3 words) (part plus n words)");
    answers(&both_plus, [Some(("", 14)); 4]);
    refuses(
        &with_late("add_int (part plus 3 words) (part late n words)"),
        None,
        "Closure: a closure cannot cross the boundary: it is runtime-local and live-domain only, and it has no durable lane",
    );
}
