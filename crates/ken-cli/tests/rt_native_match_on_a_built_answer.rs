//! RT-NATIVE-CARRIED-CALL-AT-A-DEFERRED-CASE: a caller matches, straight away,
//! an answer that a `match` in the callee has just built.
//!
//! `step` answers `flip (find ...)`: `find` is recursive, so its answer is a word
//! known only at run time, and `flip` builds a new constructor around what that
//! word holds. `main` binds `step` and matches the answer with nothing between.
//!
//! Durable invariant for every row. MEASURED: output and exit code of both lanes
//! for each list of arguments. The exit code is 10 or more for one constructor
//! of the answer and 20 or more for the other, plus the number or the length it
//! holds. CLAIMED: the caller's arm is chosen by the built constructor and reads
//! its field, also when it reads the whole answer again; what was written, and a
//! fault before the answer or in the arm that reads it, come in the same order
//! in both lanes. THE GAP: answers with one field in each constructor, and
//! `div_int` as the only fault. A division inside the built answer itself goes
//! another way through the compiler and built before; one control has it.
#![cfg(all(target_os = "linux", target_env = "gnu"))]

use std::path::Path;
use std::process::{Command, Output};

use End::{Exit, Fault};

/// `find` answers `Ok 5` at an argument of five octets, and else `Err` with the
/// length of the last one. `split` answers `Ok` with the arguments before one
/// of five octets, and else `Err` with the last one.
const HEAD: &str = r#"program capabilities FS FullAccess

import Capability.Process.Exit (host_bind, host_console, host_pure)
import Capability.Console.Text (print_line)

fn quiet (xs : List Bytes) : Bool =
  match xs { Nil ↦ True; Cons x _ ↦ match eq_int (bytes_length x) (1 : Int) { True ↦ False; False ↦ True } }

fn len (xs : List Bytes) : Int = match xs { Nil ↦ (0 : Int); Cons _ r ↦ add_int (1 : Int) (len r) }

fn leave (q : Int) : HostIO FullAccess ExitCode =
  host_pure FullAccess ExitCode (ExitCode.Failure (int_to_uint8_raw q))

fn find (xs : List Bytes) (k : Int) : Result Int Int =
  match xs {
    Nil ↦ Err Int Int k;
    Cons x r ↦ match eq_int (bytes_length x) (5 : Int) {
      True ↦ Ok Int Int (bytes_length x);
      False ↦ find r (bytes_length x)
    }
  }

fn flip (r : Result Int Int) : Result Int Int =
  match r { Ok v ↦ Err Int Int v; Err e ↦ Ok Int Int e }

fn split (xs : List Bytes) (k : List Bytes) : Result Bytes (List Bytes) =
  match xs {
    Nil ↦ Ok Bytes (List Bytes) k;
    Cons x r ↦ match eq_int (bytes_length x) (5 : Int) {
      True ↦ Ok Bytes (List Bytes) k;
      False ↦ match r { Nil ↦ Err Bytes (List Bytes) x; Cons _ _ ↦ split r (Cons Bytes x k) }
    }
  }

fn turn (r : Result Bytes (List Bytes)) : Result (List Bytes) Bytes =
  match r { Ok v ↦ Err (List Bytes) Bytes v; Err e ↦ Ok (List Bytes) Bytes e }
"#;

const NUMBERS: &str = "Result Int Int";
const OCTETS: &str = "Result (List Bytes) Bytes";
const FLIPPED: &str = "flip (find xs (0 : Int))";
const TURNED: &str = "turn (split xs (Nil Bytes))";
const THREE: &str = "Ok Int Int (3 : Int)";
const ABC: &str = "Ok (List Bytes) Bytes b\"abc\"";

const BY_NUMBER: &str =
    "match r { Ok v ↦ leave (add_int (10 : Int) v); Err e ↦ leave (add_int (20 : Int) e) }";
const BY_LENGTH: &str = "match r {
      Ok v ↦ leave (add_int (10 : Int) (bytes_length v));
      Err e ↦ leave (add_int (20 : Int) (len e)) }";

fn pure(answer: &str, value: &str) -> String {
    format!("host_pure FullAccess ({answer}) ({value})")
}

fn say(answer: &str, line: &str, next: &str) -> String {
    format!(
        "host_bind FullAccess Unit ({answer}) (host_console FullAccess Unit (print_line \"{line}\")) (λ_. {next})"
    )
}

/// `step` runs `quiet_arm` unless the first argument is one octet long; then it
/// writes `x` and answers `loud`.
fn program(helpers: &str, answer: &str, quiet_arm: &str, loud: &str, after: &str) -> String {
    let other = say(answer, "x", &pure(answer, loud));
    let step = format!("match b {{ True ↦ {quiet_arm}; False ↦ {other} }}");
    around(helpers, answer, &step, after)
}

/// `step` over the arguments; `main` hands its answer to `after` as `r`.
fn around(helpers: &str, answer: &str, step: &str, after: &str) -> String {
    format!(
        "{HEAD}{helpers}
proc step (xs : List Bytes) (b : Bool) : HostIO FullAccess ({answer}) visits [Console] =
  {step}

proc main (input : ProcessInput) (_caps : ProgramCaps FullAccess) : HostIO FullAccess ExitCode visits [FS, Console] =
  match input {{ MkProcessInput arguments _ _ ↦
    host_bind FullAccess ({answer}) ExitCode (step arguments (quiet arguments)) (λr. {after}) }}
"
    )
}

/// Standard output and how the program ended.
#[derive(Debug, PartialEq, Eq)]
enum End {
    Exit(&'static str, i32),
    /// The interpreter names the zero divisor; the native program traps.
    Fault(&'static str),
}

/// Builds the program once and runs it in both lanes with each argument list.
#[track_caller]
fn check(program: &str, rows: &[(&[&str], End)]) {
    // Under the workspace, so the program finds `catalog/packages` above it.
    let work = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    let source = work.path().join("program.ken");
    std::fs::write(&source, program).unwrap();
    let ken = env!("CARGO_BIN_EXE_ken");
    let artifact = work.path().join("artifact");
    let built = Command::new(ken)
        .arg("native-build")
        .arg(&source)
        .arg(&artifact)
        .arg(
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("tests/fixtures/rt_native_result_join_phase/profile.json"),
        )
        .output()
        .unwrap();
    assert!(built.status.success(), "{built:?}");
    for (arguments, end) in rows {
        let mut interpreter = Command::new(ken);
        interpreter.arg("run").arg(&source).arg("--");
        let native = Command::new(artifact.join("ken-starter"));
        for (lane, fault, mut command) in [
            ("ken run", (101, "div_int has zero divisor"), interpreter),
            ("native", (1, "ken native trap: "), native),
        ] {
            let output: Output = command.args(*arguments).output().unwrap();
            let stdout = String::from_utf8_lossy(&output.stdout);
            let stderr = String::from_utf8_lossy(&output.stderr);
            let holds = match end {
                End::Exit(written, code) => {
                    stdout == *written && stderr.is_empty() && output.status.code() == Some(*code)
                }
                End::Fault(written) => {
                    stdout == *written
                        && output.status.code() == Some(fault.0)
                        && stderr.contains(fault.1)
                }
            };
            assert!(
                holds,
                "{lane} with {arguments:?}: not {end:?} but {output:?}"
            );
        }
    }
}

#[test]
fn an_answer_that_holds_a_number() {
    check(
        &program("", NUMBERS, &pure(NUMBERS, FLIPPED), THREE, BY_NUMBER),
        &[
            (&[], Exit("", 10)),
            (&["a"], Exit("x\n", 13)),
            (&["ab"], Exit("", 12)),
            (&["ab", "abc"], Exit("", 13)),
            (&["abcde"], Exit("", 25)),
        ],
    );
}

#[test]
fn an_answer_that_holds_octets_or_a_list() {
    check(
        &program("", OCTETS, &pure(OCTETS, TURNED), ABC, BY_LENGTH),
        &[
            (&[], Exit("", 20)),
            (&["a"], Exit("x\n", 13)),
            (&["ab"], Exit("", 12)),
            (&["ab", "abcde", "z"], Exit("", 21)),
        ],
    );
}

/// The match that builds the answer is over the process input: no call recurs.
#[test]
fn an_answer_built_from_the_arguments() {
    let first = "
fn first (xs : List Bytes) : Result (List Bytes) Bytes =
  match xs { Nil ↦ Err (List Bytes) Bytes xs; Cons x r ↦ Ok (List Bytes) Bytes x }
";
    check(
        &program(first, OCTETS, &pure(OCTETS, "first xs"), ABC, BY_LENGTH),
        &[
            (&[], Exit("", 20)),
            (&["a"], Exit("x\n", 13)),
            (&["ab", "abc"], Exit("", 12)),
        ],
    );
}

#[test]
fn a_list_matched_for_its_head() {
    let list_of = "
fn list_of (r : Result Bytes (List Bytes)) : List Bytes =
  match r { Ok v ↦ Cons Bytes b\"kkkkkk\" v; Err e ↦ Cons Bytes e (Nil Bytes) }
";
    let list = "List Bytes";
    let after = "match r {
      Nil ↦ leave (10 : Int);
      Cons h t ↦ leave (add_int (20 : Int) (add_int (bytes_length h) (len t))) }";
    let answer = pure(list, "list_of (split xs (Nil Bytes))");
    check(
        &program(list_of, list, &answer, "Nil Bytes", after),
        &[
            (&[], Exit("", 26)),
            (&["a"], Exit("x\n", 10)),
            (&["ab"], Exit("", 22)),
            (&["ab", "abcde", "z"], Exit("", 27)),
        ],
    );
}

/// Each arm reads `r`, which is bound outside the match.
#[test]
fn an_answer_that_is_read_again_in_the_arm() {
    let size = "
fn size (r : Result (List Bytes) Bytes) : Int =
  match r { Ok v ↦ bytes_length v; Err e ↦ add_int (30 : Int) (len e) }
";
    let after = "match r {
      Ok v ↦ leave (add_int (10 : Int) (size r));
      Err e ↦ leave (add_int (len e) (size r)) }";
    check(
        &program(size, OCTETS, &pure(OCTETS, TURNED), ABC, after),
        &[
            (&[], Exit("", 30)),
            (&["a"], Exit("x\n", 13)),
            (&["ab"], Exit("", 12)),
            (&["ab", "abcde", "z"], Exit("", 32)),
        ],
    );
}

/// The same program with its `step` renamed to `inner`, and `around` as a new
/// `step` that runs `inner xs b`.
fn within(program: &str, around: &str) -> String {
    program.replace("\nproc step ", "\nproc inner ").replace(
        "\nproc main ",
        &format!(
            "
proc step (xs : List Bytes) (b : Bool) : HostIO FullAccess ({NUMBERS}) visits [Console] = {around}

proc main "
        ),
    )
}

#[test]
fn a_step_that_writes_before_it_answers() {
    let plain = program("", NUMBERS, &pure(NUMBERS, FLIPPED), THREE, BY_NUMBER);
    check(
        &within(&plain, &say(NUMBERS, "y", "inner xs b")),
        &[
            (&[], Exit("y\n", 10)),
            (&["a"], Exit("y\nx\n", 13)),
            (&["ab"], Exit("y\n", 12)),
            (&["abcde"], Exit("y\n", 25)),
        ],
    );
}

/// The division comes before the answer: in the step around the one that builds
/// it, where the quotient is not read, or in the arm that writes `x` first. The
/// divisor is one less than the number of arguments.
#[test]
fn a_division_by_zero_before_the_answer() {
    let quotient = "div_int (6 : Int) (sub_int (len xs) (1 : Int))";
    let plain = program("", NUMBERS, &pure(NUMBERS, FLIPPED), THREE, BY_NUMBER);
    check(
        &within(&plain, &format!("let q : Int = {quotient} in inner xs b")),
        &[
            (&["ab"], Fault("")),
            (&["ab", "abc"], Exit("", 13)),
            (&["ab", "abcde", "z"], Exit("", 25)),
        ],
    );
    let divided = format!("Ok Int Int ({quotient})");
    check(
        &program("", NUMBERS, &pure(NUMBERS, FLIPPED), &divided, BY_NUMBER),
        &[
            (&["a"], Fault("x\n")),
            (&["a", "b"], Exit("x\n", 16)),
            (&["ab"], Exit("", 12)),
            (&["abcde"], Exit("", 25)),
        ],
    );
}

/// The caller's arm divides by two less than the number it reads, after `y`.
#[test]
fn a_division_by_zero_in_the_arm_that_reads_the_answer() {
    let after = "match r {
      Ok v ↦ leave (add_int (10 : Int) (div_int (6 : Int) (sub_int v (2 : Int))));
      Err e ↦ leave (add_int (20 : Int) e) }";
    let plain = program("", NUMBERS, &pure(NUMBERS, FLIPPED), THREE, after);
    check(
        &within(&plain, &say(NUMBERS, "y", "inner xs b")),
        &[
            (&["ab"], Fault("y\n")),
            (&["ab", "abc"], Exit("y\n", 16)),
            (&["abcde"], Exit("y\n", 25)),
        ],
    );
}

/// Built before this package too: the step answers the recursive call itself, the
/// caller hands the answer to a recursive function or writes before the match, the
/// step has one arm only, or the arm itself writes, or divides, before it answers.
#[test]
fn control_neighbours_that_do_not_match_a_built_answer_at_once() {
    let bare = program(
        "",
        NUMBERS,
        &pure(NUMBERS, "find xs (0 : Int)"),
        THREE,
        BY_NUMBER,
    );
    check(
        &bare,
        &[
            (&["ab"], Exit("", 22)),
            (&["abcde"], Exit("", 15)),
            (&["a"], Exit("x\n", 13)),
        ],
    );

    let count = "
fn count (r : Result (List Bytes) Bytes) (xs : List Bytes) : Int =
  match xs {
    Nil ↦ match r { Ok v ↦ bytes_length v; Err e ↦ add_int (20 : Int) (len e) };
    Cons _ t ↦ count r t
  }
";
    let folded = program(
        count,
        OCTETS,
        &pure(OCTETS, TURNED),
        ABC,
        "leave (count r arguments)",
    );
    check(
        &folded,
        &[
            (&["ab"], Exit("", 2)),
            (&["ab", "abcde", "z"], Exit("", 21)),
            (&["a"], Exit("x\n", 3)),
        ],
    );

    let later = say("ExitCode", "z", BY_NUMBER);
    let later = program("", NUMBERS, &pure(NUMBERS, FLIPPED), THREE, &later);
    check(
        &later,
        &[
            (&["ab"], Exit("z\n", 12)),
            (&["abcde"], Exit("z\n", 25)),
            (&["a"], Exit("x\nz\n", 13)),
        ],
    );

    let one_arm = say(NUMBERS, "x", &pure(NUMBERS, FLIPPED));
    let one_arm = around("", NUMBERS, &one_arm, BY_NUMBER);
    check(
        &one_arm,
        &[(&["ab"], Exit("x\n", 12)), (&["abcde"], Exit("x\n", 25))],
    );

    let divided = "flip (find xs (div_int (6 : Int) (sub_int (len xs) (1 : Int))))";
    let arm = say(NUMBERS, "y", &pure(NUMBERS, divided));
    check(
        &program("", NUMBERS, &arm, THREE, BY_NUMBER),
        &[
            (&["ab"], Fault("y\n")),
            (&["ab", "abc"], Exit("y\n", 13)),
            (&["ab", "abcde", "z"], Exit("y\n", 25)),
        ],
    );
}
