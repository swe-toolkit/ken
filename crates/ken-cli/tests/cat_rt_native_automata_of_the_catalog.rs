//! LANG-NATIVE-DATA-THAT-HOLDS-A-FUNCTION: the automata and the lexer of the catalog run in
//! native code. A `Dfa`, an `Nfa` and the operations of a cursor are data values with
//! functions in them, which the catalog's loops hand on.
//!
//! SOURCE: `spec/40-runtime/42-evaluation.md` §2 (both lanes give the same answer).
//!
//! Durable invariant for every row. MEASURED: the native build succeeds, and both lanes end
//! with the stated exit code for no argument up to three. CLAIMED: a program can use these
//! packages in both lanes. THE GAP: the listed functions of the catalog. `determinize` is
//! refused: its automaton has a type of states that is computed from a list.
#![cfg(all(target_os = "linux", target_env = "gnu"))]

use std::process::Command;

const PROFILE: &str = r#"{"runtime":{"invocation_epochs":18446744073709551615},"call_events":{"event_generations":18446744073709551615,"live_pending_slots":64},"invocation":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536},"persistent":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536}}"#;

/// The number of the arguments is `n`; `counting n` accepts a word whose letters and `n`
/// have a sum of 7 or more.
const HEAD: &str = "program capabilities FS FullAccess

import Capability.Process.Exit (host_pure)
import Algorithm.FormalLanguages.Dfa (Dfa, MkDfa, run, accepts, complement, intersection, union)

fn count (xs : List Bytes) : Int = match xs { Nil ↦ (0 : Int); Cons _ r ↦ add_int 1 (count r) }
fn counting (n : Int) : Dfa Int Int =
  MkDfa Int Int (λs. λx. add_int s x) n (λs. leq_int 7 s)
const word : List Int = Cons Int 4 (Cons Int 2 (Nil Int))
fn weight (b : Bool) (w : Int) : Int = match b { True ↦ w; False ↦ 0 }
";

const MAIN: &str = "
proc main (input : ProcessInput) (_caps : ProgramCaps FullAccess) : HostIO FullAccess ExitCode visits [FS] =
  match input { MkProcessInput arguments _ _ ↦
    host_pure FullAccess ExitCode (ExitCode.Failure (int_to_uint8_raw (answer (count arguments)))) }
";

/// Both lanes end with `codes` for zero to three arguments.
#[track_caller]
fn answers(declarations: &str, codes: [i32; 4]) {
    // Under the workspace: `ken run` looks for the catalog above the program.
    let folder = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    let source = folder.path().join("program.ken");
    std::fs::write(&source, format!("{HEAD}{declarations}{MAIN}")).unwrap();
    let [profile, native] = ["profile.json", "native"].map(|name| folder.path().join(name));
    std::fs::write(&profile, PROFILE).unwrap();
    let built = Command::new(env!("CARGO_BIN_EXE_ken"))
        .arg("native-build")
        .args([&source, &native, &profile])
        .output()
        .unwrap();
    assert!(built.status.success(), "{built:?}");
    for (arguments, code) in codes.into_iter().enumerate() {
        let mut interpreted = Command::new(env!("CARGO_BIN_EXE_ken"));
        interpreted.arg("run").arg(&source).arg("--");
        for mut lane in [interpreted, Command::new(native.join("ken-starter"))] {
            let ended = lane.args(vec!["a"; arguments]).output().unwrap();
            assert_eq!(ended.status.code(), Some(code), "{arguments}: {ended:?}");
            assert!(ended.stderr.is_empty(), "{arguments}: {ended:?}");
        }
    }
}

/// AC-2. The state after a word, from a state of the caller's choice.
#[test]
fn an_automaton_runs_from_a_state() {
    answers(
        "fn answer (n : Int) : Int = run Int Int (counting n) (add_int n 1) word",
        [7, 8, 9, 10],
    );
}

/// AC-2. An automaton made of others holds functions that call theirs.
#[test]
fn automata_made_of_others_accept() {
    answers(
        "const small : Dfa Int Int = MkDfa Int Int (λs. λx. x) 0 (λs. leq_int s 2)
fn answer (n : Int) : Int = let d : Dfa Int Int = counting n in
  add_int (add_int 16 (weight (accepts Int Int d word) 1))
    (add_int (weight (accepts Int Int (complement Int Int d) word) 2)
      (add_int (weight (accepts (Pair Int Int) Int (intersection Int Int Int d small) word) 4)
        (weight (accepts (Pair Int Int) Int (union Int Int Int d small) (Cons Int 3 word)) 8)))",
        // The word has a sum of 6 and ends with 2.
        [26, 29, 29, 29],
    );
}

/// AC-2. A cursor over bytes, with four functions of its own.
#[test]
fn the_lexer_runs_an_automaton_over_a_cursor() {
    answers(
        "import Capability.Parsing.Lexer (dfa_cursor_run, dfa_cursor_accepts)
import Capability.Parsing.Cursor (ArgCursor, ArgLocation, arg_cursor_ops, arg_cursor_start)
fn bytes (n : Int) : Dfa Int UInt8 =
  MkDfa Int UInt8 (λs. λx. add_int s (sub_int (uint8_to_int x) 96)) n (λs. leq_int 7 s)
const text : ArgCursor = arg_cursor_start (Cons Bytes (bytes_encode \"abc\") (Nil Bytes))
fn answer (n : Int) : Int = add_int
  (dfa_cursor_run Int ArgCursor UInt8 ArgLocation (bytes n) arg_cursor_ops 1 text)
  (weight (dfa_cursor_accepts Int ArgCursor UInt8 ArgLocation (bytes n) arg_cursor_ops text) 32)",
        [7, 39, 39, 39],
    );
}

/// AC-2. The catalog's `Nfa` keeps three functions. The loop follows one path through it.
#[test]
fn an_automaton_with_choices_follows_a_path() {
    answers(
        "import Algorithm.FormalLanguages.Nfa (Nfa, MkNfa, nfa_step, nfa_initial, nfa_final)
fn follows (q : Type) (a : Type) (m : Nfa q a) (s : q) (path : List (Pair a q)) : Bool = match path {
  Nil ↦ nfa_final q a m s;
  Cons e r ↦ match nfa_step q a m s (pair_fst a q e) (pair_snd a q e) {
    True ↦ follows q a m (pair_snd a q e) r; False ↦ False } }
-- A step adds its letter or drops it, and may add `n` in front.
fn adds (n : Int) : Nfa Int Int = MkNfa Int Int
  (λs. λx. λt. match eq_int t s { True ↦ True; False ↦ eq_int t (add_int n (add_int s x)) })
  (λs. eq_int s 0) (λs. leq_int 7 s)
fn answer (n : Int) : Int = add_int 1 (add_int (weight (nfa_initial Int Int (adds n) n) 2)
  (weight (follows Int Int (adds n) 1
    (Cons (Pair Int Int) (mk_pair Int Int 4 6) (Cons (Pair Int Int) (mk_pair Int Int 2 9) (Nil (Pair Int Int))))) 5))",
        // 1 + 4 + n is 6, and 6 + 2 + n is 9.
        [3, 6, 1, 1],
    );
}
