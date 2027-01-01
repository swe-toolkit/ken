//! LANG-NATIVE-PURE-RECURSIVE-CALL-COUNTED-AS-IO: functions of the catalog whose arms all
//! end in calls of other recursive functions run in native code.
//!
//! SOURCE: `spec/40-runtime/42-evaluation.md` §2 (both lanes give the same answer).
//!
//! Durable invariant for every row. MEASURED: the native build succeeds, and both lanes end
//! with the stated exit code for no argument up to three. CLAIMED: a program can use these
//! functions in both lanes. THE GAP: the listed functions of the catalog.
#![cfg(all(target_os = "linux", target_env = "gnu"))]

use std::process::Command;

const PROFILE: &str = r#"{"runtime":{"invocation_epochs":18446744073709551615},"call_events":{"event_generations":18446744073709551615,"live_pending_slots":64},"invocation":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536},"persistent":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536}}"#;

const HEAD: &str = "program capabilities FS FullAccess

import Capability.Process.Exit (host_pure)

fn count (xs : List Bytes) : Int = match xs { Nil ↦ (0 : Int); Cons _ r ↦ add_int 1 (count r) }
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

/// AC-1b. `sorted_compare` merges two sorted lists into the lines that `comm` prints. The
/// program weighs them: 1 for the first list alone, 3 for the second, 9 for both.
#[test]
fn two_sorted_lists_are_compared() {
    answers(
        "import Algorithm.Sorting.SortedCompare (sorted_compare, Compared, FirstOnly, SecondOnly, InBoth)
fn weigh (xs : List (Compared Int)) : Int = match xs {
  Nil ↦ 20;
  Cons c r ↦ add_int (match c { FirstOnly _ ↦ 1; SecondOnly _ ↦ 3; InBoth _ _ ↦ 9 }) (weigh r) }
fn answer (n : Int) : Int = weigh (sorted_compare Int leq_int
  (Cons Int 1 (Cons Int 3 (Nil Int))) (Cons Int n (Cons Int 3 (Nil Int))))",
        [33, 38, 33, 33],
    );
}

/// AC-3. `expr` was refused at `cells`, which this search calls.
#[test]
fn a_regular_expression_is_searched() {
    answers(
        "import Data.Text.BasicRegex (basic_regex, basic_regex_match_span, ByteSpan)
fn text (n : Int) : Bytes = match eq_int n 0 {
  True ↦ b\"xaab\"; False ↦ match eq_int n 1 { True ↦ b\"b\"; False ↦ b\"xyz\" } }
fn length_of (n : Nat) (k : Int) : Int = match n { Zero ↦ k; Suc m ↦ length_of m (add_int k 1) }
fn answer (n : Int) : Int = match basic_regex (bytes_to_list b\"a*b\") {
  Err _ ↦ 90;
  Ok r ↦ match basic_regex_match_span r (bytes_to_list (text n)) {
    None ↦ 50; Some s ↦ match s { ByteSpan from long ↦ length_of from (length_of long 20) } } }",
        [24, 21, 50, 50],
    );
}
