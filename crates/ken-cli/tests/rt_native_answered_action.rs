//! A procedure whose answer is a HostIO computation, or data that holds one.
//! Each program runs through the interpreter and is given to the native build.
//!
//! SOURCE: `spec/30-surface/36-effects.md` §2.2 (`ret` gives its value back
//! without a step; only `bind` goes on into a computation) and
//! `spec/40-runtime/42-evaluation.md` §2 (a `let` binds a value).
//!
//! Durable invariant for every row here. MEASURED: for the arguments `a` and
//! `ab`, `ken run` writes the stated text and exits 5; the native build refuses
//! the program by the lane `host_computation_as_data` with the stated words, or
//! builds it and the binary does as `ken run` does. CLAIMED: native code never
//! performs an answered computation before the caller performs it. THE GAP: two
//! arguments a row; the refused programs are lawful Ken, so a package that can
//! keep the computation turns their rows into answers. A computation held
//! inside a continuation that is itself lowered as data is not covered here.
//!
//! Unguarded, a program that answers with a step built and wrote its text
//! early; a caller that performed the answer later trapped, also where the
//! answer has no step. An answer that is data with a stored call in it is
//! refused where the call is stored, by the rule for a host call kept as data.
#![cfg(all(target_os = "linux", target_env = "gnu"))]

use std::path::Path;
use std::process::{Command, Output};

const PROFILE: &str = "tests/fixtures/rt_native_result_join_phase/profile.json";

const HEAD: &str = r#"program capabilities FS FullAccess, RootExecution Allow

import Capability.Console.Text (write)
import Capability.Process.Exit (host_bind, host_console, host_pure)

const Said : Type = Result IOError Unit
const Act : Type = HostIO FullAccess Said

data Box = Hold (HostIO FullAccess Said) Int

fn nat_of (l : List UInt8) : Nat = match l { Nil ↦ Zero; Cons _ rest ↦ Suc (nat_of rest) }
fn short (name : Bytes) : Bool = eq_int (bytes_length name) 1

proc ticks (left : Nat) : HostIO FullAccess Unit visits [FS, Console] =
  match left {
    Zero ↦ host_pure FullAccess Unit MkUnit;
    Suc rest ↦ host_bind FullAccess Said Unit
      (host_console FullAccess Said (write ConsoleStream.Stdout b"t\n")) (λ_. ticks rest)
  }
"#;

const ACTION: &str = "(HostIO FullAccess Said)";
const DONE: &str = "host_pure FullAccess ExitCode (ExitCode.Failure 5)";

/// One write.
fn say(text: &str) -> String {
    format!("(host_console FullAccess Said (write ConsoleStream.Stdout b\"{text}\\n\"))")
}

/// `first`, a computation of a `kind`, and then one write.
fn then_say(kind: &str, first: &str, text: &str) -> String {
    format!("(host_bind FullAccess {kind} Said {first} (λ_. {}))", say(text))
}

/// A computation that starts with a call of a performing procedure.
fn call_then_say() -> String {
    then_say("Unit", "(ticks (Suc Zero))", "mid")
}

fn chosen(yes: &str, no: &str) -> String {
    format!("(match short name {{ True ↦ {yes}; False ↦ {no} }})")
}

/// In the caller: write `text`, then go on with `rest`.
fn after_saying(text: &str, rest: &str) -> String {
    format!("host_bind FullAccess Said ExitCode {} (λ_. {rest})", say(text))
}

/// In the caller: perform the answer, then end.
fn perform_it() -> String {
    format!("host_bind FullAccess Said ExitCode held (λ_. {DONE})")
}

/// `make` writes `c` once for each octet of the argument and then ends with
/// `last`, a computation that answers with a `kind`. The caller goes on with
/// `rest`, where `held` is the answer.
fn program_ending(kind: &str, last: &str, rest: &str) -> String {
    let count = say("c");
    format!(
        "{HEAD}
proc make (name : Bytes) (n : Nat) : HostIO FullAccess {kind} visits [FS, Console] =
  match n {{ Zero ↦ {last}; Suc more ↦ host_bind FullAccess Said {kind} {count} (λ_. make name more) }}
{}",
        caller(kind, "(make name (nat_of (bytes_to_list name)))", rest)
    )
}

fn caller(kind: &str, call: &str, rest: &str) -> String {
    format!(
        "
proc main (input : ProcessInput) (_ : ProgramCaps FullAccess) : HostIO FullAccess ExitCode visits [FS, Console] =
  match input {{ MkProcessInput arguments _ _ ↦ match arguments {{
    Nil ↦ host_pure FullAccess ExitCode ExitCode.Success;
    Cons name _ ↦ host_bind FullAccess {kind} ExitCode {call} (λheld. {rest}) }} }}
"
    )
}

/// The same, where `make` ends by answering `answer`.
fn program(kind: &str, answer: &str, rest: &str) -> String {
    program_ending(kind, &format!("host_pure FullAccess {kind} {answer}"), rest)
}

fn assert_ends(lane: &str, source: &str, command: impl Fn() -> Command, written: [&str; 2]) {
    for (argument, written) in ["a", "ab"].into_iter().zip(written) {
        let output = command().arg(argument).output().unwrap();
        assert_eq!(
            (
                String::from_utf8_lossy(&output.stdout).as_ref(),
                String::from_utf8_lossy(&output.stderr).as_ref(),
                output.status.code()
            ),
            (written, "", Some(5)),
            "{lane}, {argument}: {source}"
        );
    }
}

/// What `ken run` does, then the native build.
fn build(source: &str, written: [&str; 2]) -> (tempfile::TempDir, Output) {
    // Inside the checkout, so the program finds the catalog.
    let directory = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    let path = |name: &str| directory.path().join(name);
    std::fs::write(path("program.ken"), source).unwrap();
    let run = || {
        let mut run = Command::new(env!("CARGO_BIN_EXE_ken"));
        run.arg("run").arg(path("program.ken")).arg("--");
        run
    };
    assert_ends("ken run", source, run, written);
    let built = Command::new(env!("CARGO_BIN_EXE_ken"))
        .arg("native-build")
        .args([path("program.ken"), path("native")])
        .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join(PROFILE))
        .output()
        .unwrap();
    (directory, built)
}

/// Refused at `what`, because it is or performs a computation, as `why` says.
/// "the answer" is this file's own rule. "the call" is the rule for a call or a
/// bind that is stored: it stands in front of every row that names it.
fn refused(source: &str, written: [&str; 2], what: &str, why: &str) {
    let (directory, built) = build(source, written);
    let errors = String::from_utf8_lossy(&built.stderr);
    assert_eq!(built.status.code(), Some(1), "{source}: {errors}");
    for text in [
        "[host_computation_as_data]: ".to_string() + what + " at checked path ",
        why.into(),
    ] {
        assert!(errors.contains(&text), "{text}: {errors}");
    }
    assert!(
        !directory.path().join("native/ken-starter").exists(),
        "{source}"
    );
}

const IS_ONE: &str = "] is a HostIO computation; native code would perform it there";
const PERFORMS: &str = "] performs a HostIO computation where it is built";

fn agrees(source: &str, written: [&str; 2]) {
    let (directory, built) = build(source, written);
    assert!(built.status.success(), "{source}: {built:?}");
    let native = || Command::new(directory.path().join("native/ken-starter"));
    assert_ends("native", source, native, written);
}

/// The caller drops the answer.
fn dropped(answer: &str) {
    refused(
        &program(ACTION, answer, DONE),
        ["c\n", "c\nc\n"],
        "the answer",
        IS_ONE,
    );
}

#[test]
fn a_write_answered_and_dropped() {
    dropped(&say("only"));
}

#[test]
fn two_writes_answered_and_dropped() {
    dropped(&then_say("Said", &say("one"), "two"));
}

#[test]
fn a_chosen_write_answered_and_dropped() {
    dropped(&then_say("Said", &chosen(&say("one"), &say("two")), "mid"));
}

#[test]
fn a_call_answered_and_dropped() {
    dropped(&call_then_say());
}

#[test]
fn an_answer_whose_type_has_another_name() {
    let source = program("Act", &say("only"), DONE);
    refused(&source, ["c\n", "c\nc\n"], "the answer", IS_ONE);
}

#[test]
fn a_write_answered_and_performed_later() {
    let source = program(ACTION, &say("only"), &after_saying("before", &perform_it()));
    let written = ["c\nbefore\nonly\n", "c\nc\nbefore\nonly\n"];
    refused(&source, written, "the answer", IS_ONE);
}

#[test]
fn a_write_answered_and_performed_at_once() {
    let source = program(ACTION, &say("only"), &perform_it());
    refused(&source, ["c\nonly\n", "c\nc\nonly\n"], "the answer", IS_ONE);
}

/// Nothing is performed early here. The caller would read the plain value as a
/// computation, so only the answer's type shows the fault.
#[test]
fn a_computation_without_a_step_answered_and_performed_later() {
    let source = program(
        ACTION,
        "(host_pure FullAccess Said (Ok IOError Unit MkUnit))",
        &after_saying("before", &perform_it()),
    );
    refused(
        &source,
        ["c\nbefore\n", "c\nc\nbefore\n"],
        "the answer",
        IS_ONE,
    );
}

/// `Hold` with the computation `held`; the caller writes and never looks at it.
fn boxed(held: &str) -> String {
    program(
        "Box",
        &format!("(Hold {held} 1)"),
        &after_saying("before", DONE),
    )
}

#[test]
fn a_call_held_in_a_field_of_the_answer() {
    let source = boxed(&call_then_say());
    refused(
        &source,
        ["c\nbefore\n", "c\nc\nbefore\n"],
        "the call",
        PERFORMS,
    );
}

#[test]
fn a_call_held_in_an_answered_option_that_is_looked_at() {
    let source = program(
        "(Option (HostIO FullAccess Said))",
        &format!("(Some {ACTION} {})", call_then_say()),
        &format!(
            "match held {{ None ↦ host_pure FullAccess ExitCode ExitCode.Success; Some _ ↦ {DONE} }}"
        ),
    );
    refused(&source, ["c\n", "c\nc\n"], "the call", PERFORMS);
}

/// The division can fault, so normalization keeps the `let`; the answer is then
/// only its variable.
fn answered_through_a_let(held: &str) -> String {
    let kind = "(Option (HostIO FullAccess Said))";
    program_ending(
        kind,
        &format!(
            "let kept : Option (HostIO FullAccess Said) =
         match eq_int (div_int 8 (bytes_length name)) 8 {{ True ↦ Some {ACTION} {held}; False ↦ None {ACTION} }}
       in host_pure FullAccess {kind} kept"
        ),
        &format!(
            "host_bind FullAccess Said ExitCode (match held {{ None ↦ {}; Some _ ↦ {} }}) (λ_. {DONE})",
            say("none"),
            say("some")
        ),
    )
}

#[test]
fn a_call_held_by_a_let_and_answered() {
    let source = answered_through_a_let(&call_then_say());
    refused(&source, ["c\nsome\n", "c\nc\nnone\n"], "the call", PERFORMS);
}

/// Here the answer is that of a bracket's body. The caller drops it.
#[test]
fn a_call_held_in_the_answer_of_a_brackets_body() {
    let body = format!("(ResourceBodyResult Unit {ACTION})");
    let kind = format!("(Result ResourceError (ResourceBracketResult Unit {ACTION}))");
    let bracket = format!(
        "(withBuffer FullAccess Unit {ACTION} (8 : Int) (λ_.
      host_pure FullAccess {body} (ResourceBodyOk Unit {ACTION} {})))",
        call_then_say()
    );
    let head = HEAD.replace(
        "import Capability.Process.Exit (host_bind, host_console, host_pure)",
        "import Capability.Process.Exit (host_bind, host_console, host_pure)
import Capability.System.Resource
  (ResourceBodyOk, ResourceBodyResult, ResourceBracketResult, withBuffer)",
    );
    let source = head + &caller(&kind, &bracket, &after_saying("before", DONE));
    refused(&source, ["before\n"; 2], "the call", PERFORMS);
}

#[test]
fn a_write_held_by_a_let_and_answered() {
    agrees(
        &answered_through_a_let(&say("only")),
        ["c\nsome\n", "c\nc\nnone\n"],
    );
}

#[test]
fn a_write_held_in_a_field_of_the_answer() {
    agrees(&boxed(&say("only")), ["c\nbefore\n", "c\nc\nbefore\n"]);
}

#[test]
fn a_chosen_write_held_in_a_field_that_is_looked_at() {
    let answer = format!("(Hold {} 1)", chosen(&say("one"), &say("two")));
    let source = program(
        "Box",
        &answer,
        &format!("match held {{ Hold _ _ ↦ {DONE} }}"),
    );
    agrees(&source, ["c\n", "c\nc\n"]);
}

/// The field with the call is never read, so normalization drops it with the
/// `let` and nothing is left to refuse.
#[test]
fn a_call_held_beside_a_number_that_is_read() {
    let source = program_ending(
        "Said",
        &format!(
            "let kept : Box = Hold {} (div_int 8 (bytes_length name)) in
      match kept {{ Hold _ q ↦ match eq_int q 8 {{ True ↦ {}; False ↦ {} }} }}",
            call_then_say(),
            say("eight"),
            say("less")
        ),
        DONE,
    );
    agrees(&source, ["c\neight\n", "c\nc\nless\n"]);
}

/// A function that performs when it is applied is a value.
#[test]
fn a_function_answered_and_dropped() {
    let source = program(
        "(Unit → HostIO FullAccess Said)",
        &format!("(λ_. {})", say("only")),
        DONE,
    );
    agrees(&source, ["c\n", "c\nc\n"]);
}

#[test]
fn plain_data_answered_after_the_writes() {
    let source = program(
        "Bytes",
        "name",
        &format!(
            "host_bind FullAccess Said ExitCode
      (host_console FullAccess Said (write ConsoleStream.Stdout held)) (λ_. {DONE})"
        ),
    );
    agrees(&source, ["c\na", "c\nc\nab"]);
}

/// The call is unfolded, so the answer stands where the caller performs it.
#[test]
fn an_answer_of_a_procedure_that_is_not_recursive() {
    let rest = after_saying("before", &perform_it());
    let source = format!(
        "{HEAD}
proc give : HostIO FullAccess {ACTION} visits [FS, Console] =
  host_bind FullAccess Said {ACTION} {} (λ_. host_pure FullAccess {ACTION} {})
{}",
        say("c"),
        say("only"),
        caller(ACTION, "give", &rest)
    );
    agrees(&source, ["c\nbefore\nonly\n"; 2]);
}

/// `bottom` follows the first branches of a tree down to its leaf. Every arm is
/// a recursive result or a call of a recursive function, so the fold has the
/// shape of a computation, but its answer is a number and nothing is performed.
/// `make` ends with `last`, and the caller writes whether the answer is 3.
fn folded(last: &str) {
    let source = program_ending(
        "Int",
        last,
        &format!(
            "host_bind FullAccess Said ExitCode (match eq_int held 3 {{ True ↦ {}; False ↦ {} }}) (λ_. {DONE})",
            say("three"),
            say("other")
        ),
    );
    let source = source.replace(
        "\nproc make",
        r#"
data T = Leaf Bytes | Node Bytes (List T)

fn len (l : List UInt8) : Int = match l { Nil ↦ 0; Cons _ rest ↦ add_int 1 (len rest) }
fn deep (n : Nat) : T =
  match n { Zero ↦ Leaf b"xyz"; Suc more ↦ Node b"q" (Cons T (deep more) (Nil T)) }
fn bottom (t : T) : Int =
  match t {
    Leaf k ↦ len (bytes_to_list k);
    Node k kids ↦ match kids {
      Nil ↦ len (bytes_to_list k);
      Cons x rest ↦ recursive result for x
    }
  }

proc make"#,
    );
    agrees(&source, ["c\nthree\n", "c\nc\nthree\n"]);
}

#[test]
fn a_number_folded_from_a_tree_answered() {
    folded("host_pure FullAccess Int (bottom (deep (nat_of (bytes_to_list name))))");
}

/// The division can fault, so normalization keeps the `let`.
#[test]
fn a_number_folded_from_a_tree_held_by_a_let_and_answered() {
    folded(
        "let kept : Int = match eq_int (div_int 8 (bytes_length name)) 0 {
         True ↦ 0; False ↦ bottom (deep (nat_of (bytes_to_list name))) }
       in host_pure FullAccess Int kept",
    );
}
