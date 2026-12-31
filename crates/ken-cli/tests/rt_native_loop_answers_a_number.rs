//! RT-NATIVE-LOOP-ANSWERS-A-NUMBER: a function performs two steps, of which the
//! first can stop it, and then loops to an answer that is not a constructor.
//!
//! **Source.** `docs/program/issues/RT-NATIVE-LOOP-ANSWERS-A-NUMBER.md` for the
//! shapes, and `spec/40-runtime/45-native-backend.md` section 4 for the
//! agreement of the lanes.
//!
//! **Promise classes.** That both lanes agree is a durable invariant. The rows
//! `refused_*` are transition sentinels: they retire when native code can keep a
//! computation as data. Until then such a program must not build, because its
//! steps would be lost.
//!
//! **MEASURED:** exit status and stdout of `ken run` and of the native program,
//! once with a stdout that takes everything and once with one that takes nothing;
//! for the refused rows the text of the refusal. **CLAIMED:** the type of a
//! loop's answer does not decide whether the program builds. **GAP:** an answer
//! that is a record or a function; both are refused for other reasons.

#![cfg(all(target_os = "linux", target_env = "gnu"))]

use std::path::PathBuf;
use std::process::{Command, Stdio};

const PROFILE: &str = include_str!("fixtures/rt_native_result_join_phase/profile.json");

struct Program {
    directory: tempfile::TempDir,
}

impl Program {
    fn new(source: &str) -> Self {
        // Inside the package, so that the catalog is found.
        let directory = tempfile::tempdir_in(env!("CARGO_MANIFEST_DIR")).unwrap();
        let program = Self { directory };
        std::fs::write(program.path("program.ken"), source).unwrap();
        std::fs::write(program.path("profile.json"), PROFILE).unwrap();
        std::fs::create_dir(program.path("native")).unwrap();
        program
    }

    fn path(&self, name: &str) -> PathBuf {
        self.directory.path().join(name)
    }

    fn native_build(&self) -> std::process::Output {
        Command::new(env!("CARGO_BIN_EXE_ken"))
            .arg("native-build")
            .args(["program.ken", "native", "profile.json"].map(|name| self.path(name)))
            .output()
            .unwrap()
    }
}

/// Both lanes print `stdout` and end with `status`, and end with `stopped` where
/// the first step cannot write.
#[track_caller]
fn runs(source: &str, stdout: &str, status: i32, stopped: i32) {
    let program = Program::new(source);
    let built = program.native_build();
    assert!(built.status.success(), "native-build: {built:?}");
    let mut interpreter = Command::new(env!("CARGO_BIN_EXE_ken"));
    interpreter.arg("run").arg(program.path("program.ken"));
    let native = Command::new(program.path("native/ken-starter"));
    for (lane, mut command) in [("ken run", interpreter), ("native", native)] {
        let done = command.stdin(Stdio::null()).output().unwrap();
        assert_eq!(
            (
                String::from_utf8_lossy(&done.stdout).as_ref(),
                done.status.code()
            ),
            (stdout, Some(status)),
            "{lane}: {done:?}"
        );
        let full = std::fs::OpenOptions::new()
            .write(true)
            .open("/dev/full")
            .unwrap();
        let done = command.stdout(full).output().unwrap();
        assert_eq!(done.status.code(), Some(stopped), "{lane}, full: {done:?}");
    }
}

/// `ken run` prints `stdout` and ends with 7. The native build is refused, and
/// says `reason`.
#[track_caller]
fn refused(source: &str, stdout: &str, reason: &str) {
    let program = Program::new(source);
    let run = Command::new(env!("CARGO_BIN_EXE_ken"))
        .arg("run")
        .arg(program.path("program.ken"))
        .stdin(Stdio::null())
        .output()
        .unwrap();
    assert_eq!(
        (
            String::from_utf8_lossy(&run.stdout).as_ref(),
            run.status.code()
        ),
        (stdout, Some(7)),
        "{run:?}"
    );
    let built = program.native_build();
    let text = String::from_utf8_lossy(&built.stderr);
    assert!(!built.status.success(), "it builds, and would lose steps");
    assert!(text.contains(reason), "another refusal: {text}");
}

/// A program that performs two steps and goes on with `next`, which answers an
/// `answer`. It answers `early` where the first step fails, and ends with `end`.
fn program(definitions: &str, answer: &str, early: &str, next: &str, end: &str) -> String {
    format!(
        r#"program capabilities FS FullAccess, RootExecution Allow

import Capability.Console.Text (write)

import Capability.Process.Exit (host_bind, host_console, host_pure)

import Capability.System.Resource (ResourceBodyResult, ResourceBodyOk, ResourceBracketResult, withBuffer)

const Outcome : Type = Result ResourceError (ResourceBracketResult Unit Unit)

const Said : Type = Result IOError Unit

proc say (text : String) : HostIO FullAccess Said visits [FS, Console] =
  host_console FullAccess Said (write ConsoleStream.Stdout (bytes_encode text))

{definitions}

proc run : HostIO FullAccess {answer} visits [FS, Console] =
  host_bind FullAccess Said {answer} (say "one\n") (λdone. match done {{
    Err _ ↦ host_pure FullAccess {answer} ({early});
    Ok _ ↦ host_bind FullAccess Said {answer} (say "two\n") ({next})
  }})

proc main (input : ProcessInput) (caps : ProgramCaps FullAccess)
    : HostIO FullAccess ExitCode visits [FS, Console] =
  host_bind FullAccess {answer} ExitCode run (λanswer. {end})
"#
    )
}

/// A loop of two turns, each of which performs `step`. It answers `last`, and
/// hands on `next` in place of its parameter `n`.
fn turns(answer: &str, n: &str, last: &str, step: &str, next: &str) -> String {
    format!(
        "proc turns (left : Nat) (n : {n}) : HostIO FullAccess {answer} visits [FS, Console] =\n  \
           match left {{ Zero ↦ {last}; Suc rest ↦ {step} (λ_. turns rest {next}) }}\n"
    )
}

const TWO: &str = "(Suc (Suc Zero))";
const SAID: &str = "one\ntwo\nw\nw\n";

/// Ends with 7 where the answer is 5, and with 9 otherwise.
const IS_FIVE: &str = "host_pure FullAccess ExitCode (match eq_int answer (5 : Int) \
     { True ↦ ExitCode.Failure (7 : UInt8); False ↦ ExitCode.Failure (9 : UInt8) })";
const IS_THE_CODE: &str = "host_pure FullAccess ExitCode (ExitCode.Failure answer)";

fn prints(answer: &str) -> String {
    format!(
        "host_bind FullAccess Said ExitCode (host_console FullAccess Said (write ConsoleStream.Stdout \
         ({answer}))) (λ_. host_pure FullAccess ExitCode (ExitCode.Failure (7 : UInt8)))"
    )
}

fn say(text: &str, answer: &str) -> String {
    format!("host_bind FullAccess Said {answer} (say \"{text}\\n\")")
}

/// A loop whose parameter `n` starts at 3 and is counted up, and which answers
/// the `Int` that `last` performs.
fn counts(last: &str) -> String {
    let turns = turns(
        "Int",
        "Int",
        last,
        &say("w", "Int"),
        "(add_int n (1 : Int))",
    );
    program(
        &turns,
        "Int",
        "4 : Int",
        &format!("λ_. turns {TWO} (3 : Int)"),
        IS_FIVE,
    )
}

#[test]
fn a_loop_answers_a_uint8() {
    let last = "host_pure FullAccess UInt8 (5 : UInt8)";
    let turns = turns("UInt8", "Unit", last, &say("w", "UInt8"), "n");
    let next = format!("λ_. turns {TWO} MkUnit");
    runs(
        &program(&turns, "UInt8", "4 : UInt8", &next, IS_THE_CODE),
        SAID,
        5,
        4,
    );
}

#[test]
fn a_loop_answers_an_int() {
    runs(&counts("host_pure FullAccess Int (5 : Int)"), SAID, 7, 9);
}

#[test]
fn a_loop_answers_a_string() {
    let last = "host_pure FullAccess String \"five\\n\"";
    let turns = turns("String", "Unit", last, &say("w", "String"), "n");
    let next = format!("λ_. turns {TWO} MkUnit");
    let end = prints("bytes_encode answer");
    runs(
        &program(&turns, "String", "\"4\"", &next, &end),
        "one\ntwo\nw\nw\nfive\n",
        7,
        7,
    );
}

#[test]
fn a_loop_with_a_bracket_answers_a_uint8() {
    let bracket = "host_bind FullAccess Outcome UInt8 (withBuffer FullAccess Unit Unit (8 : Int) \
         (λ_. host_pure FullAccess (ResourceBodyResult Unit Unit) (ResourceBodyOk Unit Unit MkUnit)))";
    let last = "host_pure FullAccess UInt8 (5 : UInt8)";
    let turns = turns("UInt8", "Unit", last, bracket, "n");
    let next = format!("λ_. turns {TWO} MkUnit");
    runs(
        &program(&turns, "UInt8", "4 : UInt8", &next, IS_THE_CODE),
        "one\ntwo\n",
        5,
        4,
    );
}

#[test]
fn a_loop_answers_its_parameter() {
    runs(&counts("host_pure FullAccess Int n"), SAID, 7, 9);
}

#[test]
fn a_loop_answers_what_it_computes_from_its_parameter() {
    let last = "host_pure FullAccess Int (sub_int (mul_int n (2 : Int)) (5 : Int))";
    runs(&counts(last), SAID, 7, 9);
}

#[test]
fn a_loop_answers_the_bytes_it_was_given() {
    let next = "(bytes_concat n (bytes_encode \"x\"))";
    let turns = turns(
        "Bytes",
        "Bytes",
        "host_pure FullAccess Bytes n",
        &say("w", "Bytes"),
        next,
    );
    let start = format!("λ_. turns {TWO} (bytes_encode \"a\")");
    let source = program(
        &turns,
        "Bytes",
        "bytes_encode \"4\"",
        &start,
        &prints("answer"),
    );
    runs(&source, "one\ntwo\nw\nw\naxx", 7, 7);
}

#[test]
fn a_loop_answers_a_field_of_its_parameter() {
    let last = "host_pure FullAccess Int (match n { MkTwo _ b ↦ b })";
    let turns = turns("Int", "Two", last, &say("w", "Int"), "n");
    let next = format!("λ_. turns {TWO} (MkTwo (2 : Int) (5 : Int))");
    let definitions = format!("data Two = MkTwo Int Int\n\n{turns}");
    runs(
        &program(&definitions, "Int", "4 : Int", &next, IS_FIVE),
        SAID,
        7,
        9,
    );
}

/// A computation that says `last` and answers 5.
const LAST: &str =
    "(host_bind FullAccess Said Int (say \"last\\n\") (λ_. host_pure FullAccess Int (5 : Int)))";

/// A variable that is a computation, in the place where the rows above answer
/// with one that is a number: the loop performs it.
#[test]
fn a_loop_ends_with_a_computation_it_was_given() {
    let turns = turns("Int", "HostIO FullAccess Int", "n", &say("w", "Int"), "n");
    let next = format!("λ_. turns {TWO} {LAST}");
    let source = program(&turns, "Int", "4 : Int", &next, IS_FIVE);
    runs(&source, "one\ntwo\nw\nw\nlast\n", 7, 9);
}

#[test]
fn a_loop_ends_with_a_computation_in_two_arms() {
    let turns = "proc turns (left : Nat) (t : HostIO FullAccess Int) : HostIO FullAccess Int visits [FS, Console] =\n  \
         match left { Zero ↦ t; Suc rest ↦ host_bind FullAccess Said Int (say \"w\\n\") \
         (λdone. match done { Err _ ↦ t; Ok _ ↦ turns rest t }) }\n";
    let next = format!("λ_. turns {TWO} {LAST}");
    let source = program(turns, "Int", "4 : Int", &next, IS_FIVE);
    runs(&source, "one\ntwo\nw\nw\nlast\n", 7, 9);
}

/// `unbox` takes a computation out of a data value and returns it unperformed.
/// Its caller would read it as an answer.
const UNBOX: &str = "data Box = MkBox (HostIO FullAccess Int)\n\n\
     proc unbox (left : Nat) (b : Box) : HostIO FullAccess Int visits [FS, Console] =\n  \
       match left { Zero ↦ match b { MkBox t ↦ t }; Suc rest ↦ unbox rest b }\n";

#[track_caller]
fn refused_as_unperformed(definitions: &str, next: &str, stdout: &str, member: &str) {
    refused(
        &program(definitions, "Int", "4 : Int", next, IS_FIVE),
        stdout,
        &format!("::{member} answers a HostIO computation, but its native emission is not"),
    );
}

#[test]
fn refused_a_computation_from_a_data_value() {
    refused_as_unperformed(
        UNBOX,
        &format!("λ_. unbox {TWO} (MkBox {LAST})"),
        "one\ntwo\nlast\n",
        "unbox",
    );
}

#[test]
fn refused_a_computation_from_a_list() {
    let nth = "proc nth (left : Nat) (all : List (HostIO FullAccess Int)) : HostIO FullAccess Int visits [FS, Console] =\n  \
         match all { Nil ↦ host_pure FullAccess Int (9 : Int); \
         Cons t others ↦ match left { Zero ↦ t; Suc rest ↦ nth rest others } }\n";
    let two = format!(
        "(Cons (HostIO FullAccess Int) {LAST} (Cons (HostIO FullAccess Int) {LAST} (Nil (HostIO FullAccess Int))))"
    );
    refused_as_unperformed(
        nth,
        &format!("λ_. nth (Suc Zero) {two}"),
        "one\ntwo\nlast\n",
        "nth",
    );
}

#[test]
fn refused_a_computation_from_a_data_value_in_an_arm() {
    let next = format!(
        "λdone. match done {{ Err _ ↦ unbox {TWO} (MkBox {LAST}); Ok _ ↦ unbox Zero (MkBox {LAST}) }}"
    );
    refused_as_unperformed(UNBOX, &next, "one\ntwo\nlast\n", "unbox");
}

/// The function that ends the step performs, and answers with the call of one
/// that does not.
#[test]
fn refused_a_computation_from_a_data_value_inside_a_unit() {
    let outer = format!(
        "{UNBOX}\nproc outer (left : Nat) (b : Box) : HostIO FullAccess Int visits [FS, Console] =\n  \
         match left {{ Zero ↦ unbox (Suc Zero) b; \
         Suc rest ↦ host_bind FullAccess Said Int (say \"m\\n\") (λ_. outer rest b) }}\n"
    );
    let next = format!("λ_. outer {TWO} (MkBox {LAST})");
    refused_as_unperformed(&outer, &next, "one\ntwo\nm\nm\nlast\n", "unbox");
}

/// A loop that performs two steps and answers with `answer`.
fn hand(ty: &str, answer: &str) -> String {
    format!(
        "proc hand (left : Nat) : HostIO FullAccess ({ty}) visits [FS, Console] =\n  \
         match left {{ Zero ↦ host_pure FullAccess ({ty}) {answer}; \
         Suc rest ↦ host_bind FullAccess Said ({ty}) (say \"h\\n\") (λ_. hand rest) }}\n"
    )
}

/// The answer of `hand` is the computation itself, and the code that follows
/// returns the variable that holds it.
#[test]
fn refused_a_function_that_answers_with_a_computation() {
    let next = format!("λ_. host_bind FullAccess (HostIO FullAccess Int) Int (hand {TWO}) (λt. t)");
    refused(
        &program(
            &hand("HostIO FullAccess Int", LAST),
            "Int",
            "4 : Int",
            &next,
            IS_FIVE,
        ),
        "one\ntwo\nh\nh\nlast\n",
        "the continuation returns a variable that may hold a computation",
    );
}

/// The answer of `hand` is data that holds the computation. The variable stands
/// in the code that follows the last step, and not in a function whose answer it
/// would be.
#[test]
fn refused_a_variable_that_holds_a_computation() {
    let hand = hand("Box", &format!("(MkBox {LAST})"));
    let definitions = format!("data Box = MkBox (HostIO FullAccess Int)\n\n{hand}");
    let next = format!("λ_. host_bind FullAccess Box Int (hand {TWO}) (λb. match b {{ MkBox t ↦ t }})");
    refused(
        &program(&definitions, "Int", "4 : Int", &next, IS_FIVE),
        "one\ntwo\nh\nh\nlast\n",
        "the continuation returns a variable that may hold a computation",
    );
}
