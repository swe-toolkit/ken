//! RT-NATIVE-PENDING-VIS-WORKER-CAPSULE AC-2: a continuation that is saved
//! while its unit returns another effect, and whose code is a capturing worker,
//! resumes with that worker's words in that worker's order.
//!
//! Each program recurses once per extra argument, with a closure argument that
//! captures the lengths of the first two. A child bracket is several effects
//! in a row, so its continuations are saved in a pending-Vis frame, and each
//! one carries the closure's captures as words. The closure compares
//! `100 * left + 10 * right + count`, so two words that trade places change
//! the exit status.
//!
//! **Promise classes.** That both lanes agree is a durable invariant
//! (`spec/40-runtime/42-evaluation.md` §2). Each status is a normative
//! compatibility vector, counted from the program.
//!
//! **MEASURED:** the exit status in both lanes, with the two arguments in each
//! order. **CLAIMED:** a saved continuation's words reach its worker in order.
//! **GAP:** a relay stores its environment by another path, and no row here
//! has a relay whose continuation is a capturing worker.

#![cfg(target_os = "linux")]

use std::path::Path;
use std::process::Command;

const PROFILE: &str = "tests/fixtures/rt_native_result_join_phase/profile.json";

const PRELUDE: &str = r#"program capabilities FS FullAccess, Process

import Capability.Process.Child (spawn_plan, wait_child, withChild)

import Capability.Process.Exit (host_bind, host_pure)

import Capability.System.Resource
  (ResourceBodyResult,
    ResourceBodyOk,
    ResourceBodyErr,
    ResourceBracketResult,
    ResourceBracketOk,
    ResourceBracketBodyError,
    ResourceBracketReleaseError,
    ResourceBracketBodyAndReleaseError)

const Body : Type = ResourceBodyResult Unit Unit

const Next : Type = Int → HostIO FullAccess Body

const passed : HostIO FullAccess Body = host_pure FullAccess Body (ResourceBodyOk Unit Unit MkUnit)

const failed : HostIO FullAccess Body = host_pure FullAccess Body (ResourceBodyErr Unit Unit MkUnit)

const true_path : Bytes = bytes_encode "/bin/true"

fn units (xs : List Bytes) : List Unit =
  match xs { Nil ↦ Nil Unit; Cons _ rest ↦ Cons Unit MkUnit (units rest) }

fn score (left : Bytes) (right : Bytes) (count : Int) : Int =
  add_int
    (mul_int (100 : Int) (bytes_length left))
    (add_int (mul_int (10 : Int) (bytes_length right)) count)

fn expect (actual : Int) (expected : Int) : HostIO FullAccess Body =
  match eq_int actual expected { True ↦ passed; False ↦ failed }

fn settled (answer : Result ResourceError (ResourceBracketResult Unit Unit)) : HostIO FullAccess Body =
  match answer {
    Ok (ResourceBracketOk _) ↦ passed;
    Ok (ResourceBracketBodyError _) ↦ failed;
    Ok (ResourceBracketReleaseError _) ↦ failed;
    Ok (ResourceBracketBodyAndReleaseError _ _) ↦ failed;
    Err _ ↦ failed
  }

fn status (answer : Body) : HostIO FullAccess ExitCode =
  match answer {
    ResourceBodyOk _ ↦ host_pure FullAccess ExitCode (ExitCode.Failure (7 : UInt8));
    ResourceBodyErr _ ↦ host_pure FullAccess ExitCode (ExitCode.Failure (9 : UInt8))
  }
"#;

/// A run of `/bin/true` in a child bracket: `inside` over `ended`, the answer
/// of the wait, then `after` over `answer`, the bracket's.
fn child(inside: &str, after: &str) -> String {
    format!(
        "host_bind FullAccess (Result ResourceError (ResourceBracketResult Unit Unit)) Body
        (withChild FullAccess Unit Unit cap
          (spawn_plan true_path (Cons Bytes true_path (Nil Bytes)))
          (λchild.
            host_bind FullAccess (Result ResourceError ChildExit) Body
              (wait_child FullAccess child)
              (λended. {inside})))
        (λanswer. {after})"
    )
}

/// `run` ends with `last` and otherwise performs `step`. `formals` are its
/// closure arguments after `count`, and `actuals` the closures `main` passes,
/// over `left` and `right`.
fn program(formals: &str, last: &str, step: &str, actuals: &str) -> String {
    format!(
        "{PRELUDE}
proc run (cap : Cap FullAccess) (actions : List Unit) (count : Int) {formals} : HostIO FullAccess Body
    visits [FS, Process] =
  match actions {{
    Nil ↦ {last};
    Cons _ rest ↦
      {step}
  }}

proc main (input : ProcessInput) (caps : ProgramCaps FullAccess) : HostIO FullAccess ExitCode
    visits [FS, Process] =
  match caps {{
    ProgramCaps.MkProgramCaps cap ↦
      match input {{
        MkProcessInput arguments _ _ ↦
          match arguments {{
            Nil ↦ host_pure FullAccess ExitCode (ExitCode.Failure (99 : UInt8));
            Cons left more ↦
              match more {{
                Nil ↦ host_pure FullAccess ExitCode (ExitCode.Failure (98 : UInt8));
                Cons right rest ↦
                  host_bind FullAccess Body ExitCode
                    (run cap (units rest) (0 : Int) {actuals})
                    (λanswer. status answer)
              }}
          }}
      }}
  }}
"
    )
}

const ONE_FORMAL: &str = "(next : Next)";
const ONE_ACTUAL: &str = "(λcount. expect (score left right count) (213 : Int))";
const RECUR: &str = "run cap rest (add_int count (1 : Int)) next";

/// Builds the program once and checks each `(arguments, status)` in both lanes.
#[track_caller]
fn assert_rows(source_text: &str, rows: &[(&[&str], i32)]) {
    // Under the workspace, so the program finds `catalog/packages` above it.
    let directory = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    let source = directory.path().join("program.ken");
    std::fs::write(&source, source_text).unwrap();
    let artifact = directory.path().join("artifact");
    let build = Command::new(env!("CARGO_BIN_EXE_ken"))
        .arg("native-build")
        .arg(&source)
        .arg(&artifact)
        .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join(PROFILE))
        .output()
        .unwrap();
    assert!(
        build.status.success(),
        "native build: {}",
        String::from_utf8_lossy(&build.stderr)
    );
    for (arguments, status) in rows {
        let interpreted = Command::new(env!("CARGO_BIN_EXE_ken"))
            .arg("run")
            .arg(&source)
            .arg("--")
            .args(*arguments)
            .output()
            .unwrap();
        assert_eq!(
            interpreted.status.code(),
            Some(*status),
            "{arguments:?}: interpreter: {}",
            String::from_utf8_lossy(&interpreted.stderr)
        );
        let native = Command::new(artifact.join("ken-starter"))
            .args(*arguments)
            .output()
            .unwrap();
        assert_eq!(native.status.code(), Some(*status), "{arguments:?}: native");
    }
}

/// 213 is `left` of length 2, `right` of length 1 and three steps, an odd
/// number, so words that trade places once per step end up traded.
const BOTH_ORDERS: &[(&[&str], i32)] = &[
    (&["ab", "a", "x", "y", "z"], 7),
    (&["a", "ab", "x", "y", "z"], 9),
];

/// Here the closure reaches the next step past the bracket, so this row shows
/// that such a program builds and runs; the rows below read the saved words.
#[test]
fn a_step_that_recurs_after_its_bracket() {
    let step = child(
        "passed",
        &format!("match answer {{ Ok _ ↦ {RECUR}; Err _ ↦ failed }}"),
    );
    assert_rows(
        &program(ONE_FORMAL, "next count", &step, ONE_ACTUAL),
        BOTH_ORDERS,
    );
}

/// The words of two closures follow one another in one worker's run. `next`
/// answers after three steps and `stop` after one, both odd, so words that
/// trade places once per step do not trade back before they are read.
#[test]
fn a_step_that_carries_two_closure_arguments() {
    let step = child(
        &format!("match ended {{ Ok _ ↦ {RECUR} stop; Err _ ↦ failed }}"),
        "settled answer",
    );
    let last = "match eq_int count (3 : Int) { True ↦ next count; False ↦ stop count }";
    let actuals = format!("{ONE_ACTUAL} (λcount. expect (score right left count) (121 : Int))");
    assert_rows(
        &program("(next : Next) (stop : Next)", last, &step, &actuals),
        &[
            (&["ab", "a", "x", "y", "z"], 7),
            (&["ab", "a", "x"], 7),
            (&["a", "ab", "x", "y", "z"], 9),
            (&["a", "ab", "x"], 9),
        ],
    );
}

/// The recursion is inside the bracket, as in `examples/supervisor`.
#[test]
fn a_step_that_recurs_inside_its_bracket() {
    let step = child(
        &format!("match ended {{ Ok _ ↦ {RECUR}; Err _ ↦ failed }}"),
        "settled answer",
    );
    assert_rows(
        &program(ONE_FORMAL, "next count", &step, ONE_ACTUAL),
        BOTH_ORDERS,
    );
}

#[test]
fn a_step_that_recurs_from_two_arms_inside_its_bracket() {
    let step = child(
        &format!("match ended {{ Ok _ ↦ {RECUR}; Err _ ↦ {RECUR} }}"),
        "settled answer",
    );
    assert_rows(
        &program(ONE_FORMAL, "next count", &step, ONE_ACTUAL),
        BOTH_ORDERS,
    );
}
