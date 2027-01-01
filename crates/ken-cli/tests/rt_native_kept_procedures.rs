//! LANG-NATIVE-PERFORMING-HELPER-WRITTEN-OUT-AT-EVERY-CALL: a large procedure that is called
//! from more than one place stands once in a native program, and its call performs it.
//!
//! **Source.** `spec/40-runtime/42-evaluation.md` §2 and §3.3; Architect evt_4zcddmbqc1m4d.
//!
//! **Promise classes.** That both lanes end and write alike, and that a chain of procedures
//! grows by the same for each, are durable invariants. The statuses and texts are normative
//! compatibility vectors. The refusal of `a_stored_choice_is_refused_as_before` is a
//! transition sentinel: it retires when native code can choose an action out of data.
//!
//! **MEASURED:** the status and the output of both lanes, and the size of an object. **CLAIMED:**
//! an action is performed where the source reaches it, as often as that, and its arguments
//! are computed before it. **THE GAP:** which procedures are kept is asked in
//! `omega_erasure::kept_functions`, and in which order the forms of a refused program are
//! tried in `compiler_driver::way_back`. That a second try without kept procedures gives the
//! object of before is measured by no row.
#![cfg(all(target_os = "linux", target_env = "gnu"))]

#[path = "support/native_library.rs"]
mod native_library;

use native_library::*;
use std::process::{Command, Output, Stdio};

/// `big` is a large procedure: it writes two or three times and answers a number.
const HEAD: &str = "program capabilities FS FullAccess, RootExecution Allow

import Capability.Console.Text (write)
import Capability.Process.Exit (host_bind, host_console, host_pure)
import Capability.System.Buffer (BufferHandle)
import Capability.System.Resource (ResourceBodyOk, ResourceBodyResult, ResourceBracketResult, withBuffer)

proc put (text : Bytes) : HostIO FullAccess (Result IOError Unit) visits [FS, Console] =
  host_console FullAccess (Result IOError Unit) (write ConsoleStream.Stdout text)
fn longer (name : Bytes) (n : Int) : Bool = leq_int n (bytes_length name)
fn code (n : Int) : ExitCode = match eq_int n 0 { True ↦ ExitCode.Success; False ↦
  match eq_int n 11 { True ↦ ExitCode.Failure 11; False ↦
  match eq_int n 21 { True ↦ ExitCode.Failure 21; False ↦ ExitCode.Failure 3 } } }
fn leave (n : Int) : HostIO FullAccess ExitCode = host_pure FullAccess ExitCode (code n)
fn ended (c : ExitCode) : HostIO FullAccess (ResourceBodyResult ExitCode ExitCode) =
  host_pure FullAccess (ResourceBodyResult ExitCode ExitCode) (ResourceBodyOk ExitCode ExitCode c)
";

const BIG: &str = "
proc big (name : Bytes) (n : Int) : HostIO FullAccess Int visits [FS, Console] =
  PUT_INT (put b\"[\") (λ_. match longer name n {
    True ↦ PUT_INT (put name) (λ_. match longer name 4 {
      True ↦ PUT_INT (put b\" long]\") (λ_. host_pure FullAccess Int (add_int n 10));
      False ↦ PUT_INT (put b\" short]\") (λ_. host_pure FullAccess Int (add_int n 20)) });
    False ↦ PUT_INT (put b\"none]\") (λdone.
      match done { Ok _ ↦ host_pure FullAccess Int 0; Err _ ↦ host_pure FullAccess Int 1 }) })
";

/// The operand is the first one of the program, or empty.
const MAIN: &str = "
proc main (input : ProcessInput) (_caps : ProgramCaps FullAccess) : HostIO FullAccess ExitCode visits [FS, Console] =
  go (match input { MkProcessInput args _ _ ↦ match args { Nil ↦ b\"\"; Cons name _ ↦ name } })
";

/// `INT_EXIT act (λn. next)` binds a number in a computation that answers an exit code, and
/// the others alike.
fn written(text: &str) -> String {
    let bind = |from: &str, to: &str| format!("host_bind FullAccess {from} {to}");
    let (wrote, body) = (
        "(Result IOError Unit)",
        "(ResourceBodyResult ExitCode ExitCode)",
    );
    text.replace("PUT_INT", &bind(wrote, "Int"))
        .replace("PUT_EXIT", &bind(wrote, "ExitCode"))
        .replace("INT_EXIT", &bind("Int", "ExitCode"))
        .replace("INT_INT", &bind("Int", "Int"))
        .replace("INT_BODY", &bind("Int", body))
        .replace("EXIT_BODY", &bind("ExitCode", body))
}

/// A bracket around a buffer with the computation `body`, which ends in `ended`, and then
/// `after`, which knows how it went as `done`.
fn bracket(body: &str, after: &str) -> String {
    format!(
        "host_bind FullAccess (Result ResourceError (ResourceBracketResult ExitCode ExitCode)) ExitCode
    (withBuffer FullAccess ExitCode ExitCode 8 (λbuffer. {body})) (λdone. {after})"
    )
}

struct Program(Folder);

impl Program {
    #[track_caller]
    fn of(functions: &str) -> Self {
        let (program, built) = Self::tried(functions);
        let error = String::from_utf8_lossy(&built.stderr);
        assert!(
            built.status.success(),
            "{}: {error}{functions}",
            built.status
        );
        program
    }

    fn tried(functions: &str) -> (Self, Output) {
        let folder = Folder::with_catalog(&[]);
        folder.write("main.ken", &written(&format!("{HEAD}{functions}{MAIN}")));
        let mut build = folder.ken();
        build.args(["main.ken", "out"].map(|name| folder.path(name)));
        build.arg(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(PROFILE));
        let built = build.output().unwrap();
        (Self(folder), built)
    }

    /// Both lanes write `text` for the operand, and end with `status`, or with a division by
    /// zero.
    #[track_caller]
    fn ends(&self, operand: &str, text: &str, status: Option<i32>) {
        let mut source = Command::new(env!("CARGO_BIN_EXE_ken"));
        source.arg("run").arg(self.0.path("main.ken")).arg("--");
        let source = source.arg(operand).stdin(Stdio::null()).output().unwrap();
        for (lane, run, fault, says) in [
            ("ken run", source, 101, "zero divisor"),
            ("native", self.0.run(&[operand]), 1, "division by zero"),
        ] {
            let error = String::from_utf8_lossy(&run.stderr);
            let output = String::from_utf8_lossy(&run.stdout);
            assert_eq!(output, text, "{lane}, {operand:?}: {error}");
            let expected = Some(status.unwrap_or(fault));
            assert_eq!(run.status.code(), expected, "{lane}, {operand:?}: {error}");
            assert_eq!(error.contains(says), status.is_none(), "{lane}: {error}");
        }
    }

    fn size(&self) -> u64 {
        std::fs::metadata(object_of(&self.0)).unwrap().len()
    }
}

/// `n` procedures, each of which calls the next from two places.
fn chain(n: usize) -> String {
    let mut text = format!("proc s{n} (name : Bytes) : HostIO FullAccess ExitCode visits [FS, Console] =\n  PUT_EXIT (put b\"end\") (λ_. leave 0)\n");
    for at in (0..n).rev() {
        let next = at + 1;
        text += &format!(
            "proc s{at} (name : Bytes) : HostIO FullAccess ExitCode visits [FS, Console] =
  match longer name {next} {{ True ↦ PUT_EXIT (put b\"{at} \") (λ_. s{next} name); False ↦ s{next} name }}\n"
        );
    }
    text + "proc go (name : Bytes) : HostIO FullAccess ExitCode visits [FS, Console] = s0 name\n"
}

/// AC-1. Written out at every call, each procedure would double the program, and at 10 it
/// is too large to be compiled.
#[test]
fn a_chain_of_procedures_grows_by_the_same_for_each() {
    let [eight, ten, twelve] = [8, 10, 12].map(|n| Program::of(&chain(n)));
    ten.ends("abc", "0 1 2 end", Some(0));
    twelve.ends("abc", "0 1 2 end", Some(0));
    let (first, second) = (ten.size() - eight.size(), twelve.size() - ten.size());
    assert!(second <= first + first / 4, "{first}, then {second}");
}

/// Calls at the end of a choice, in a loop and after a nested bracket.
#[test]
fn a_kept_procedure_performs_where_it_is_called() {
    let choice = Program::of(&format!(
        "{BIG}
proc turns (n : Nat) (name : Bytes) (sum : Int) : HostIO FullAccess Int visits [FS, Console] =
  match n {{ Zero ↦ host_pure FullAccess Int sum; Suc m ↦ INT_INT (big name sum) (λa.
    INT_INT (big name 1) (λb. turns m name (sub_int a b))) }}
proc go (name : Bytes) : HostIO FullAccess ExitCode visits [FS, Console] =
  INT_EXIT (match longer name 2 {{ True ↦ big name 1; False ↦ turns (Suc (Suc Zero)) name 1 }}) (λa.
    PUT_EXIT (put b\" after\") (λ_. leave a))
"
    ));
    choice.ends("a", "[a short][a short][a short][a short] after", Some(3));
    choice.ends("abc", "[abc short] after", Some(21));

    let held = bracket(
        "INT_BODY (big name 1) (λa. ended (code a))",
        "match done { Err _ ↦ leave 3; Ok _ ↦ INT_EXIT (big name 2) (λb. leave b) }",
    );
    let outer = bracket(
        "EXIT_BODY (match longer name 2 { True ↦ held name; False ↦ INT_EXIT (big name 3) (λa. leave a) })
           (λc. ended c)",
        "match done { Err _ ↦ leave 3; Ok _ ↦ held name }",
    );
    let nested = Program::of(&format!(
        "{BIG}
proc held (name : Bytes) : HostIO FullAccess ExitCode visits [FS, Console] =\n  {held}
proc go (name : Bytes) : HostIO FullAccess ExitCode visits [FS, Console] =\n  {outer}\n"
    ));
    nested.ends("a", "[none][a short][none]", Some(0));
    nested.ends(
        "abc",
        "[abc short][abc short][abc short][abc short]",
        Some(3),
    );
}

/// The ending of a bracket inside another one is read as a tree, so the call gives a `Ret`
/// there. The second program calls a recursive procedure, which was refused before too.
#[test]
fn a_call_ends_a_bracket_inside_another() {
    let say = "
proc say (name : Bytes) (n : Int) : HostIO FullAccess ExitCode visits [FS, Console] =
  PUT_EXIT (put b\"<\") (λ_. PUT_EXIT (put name) (λ_. PUT_EXIT (put b\">\") (λdone.
    match done { Ok _ ↦ leave n; Err _ ↦ leave 3 })))
proc tell (m : Nat) (n : Int) : HostIO FullAccess ExitCode visits [FS, Console] =
  match m { Zero ↦ leave n; Suc less ↦ PUT_EXIT (put b\"tell \") (λ_. tell less n) }
";
    for (ending, a, abc) in [
        (
            "match done { Err _ ↦ leave 3; Ok _ ↦ match longer name 2 { True ↦ say name 21; False ↦ leave 11 } }",
            ("<a><a>", 0),
            ("<abc><abc><abc>", 0),
        ),
        (
            "match done { Err _ ↦ leave 3; Ok _ ↦ match longer name 2 {
               True ↦ tell (Suc (Suc Zero)) 21; False ↦ say name 11 } }",
            ("<a><a><a>", 0),
            ("<abc>tell tell <abc>", 0),
        ),
    ] {
        let inner = bracket("EXIT_BODY (say name 1) (λc. ended c)", ending);
        let outer = bracket(
            &format!("EXIT_BODY ({inner}) (λc. ended c)"),
            "match done { Err _ ↦ say name 3; Ok _ ↦ say name 0 }",
        );
        let program = Program::of(&format!(
            "{say}proc go (name : Bytes) : HostIO FullAccess ExitCode visits [FS, Console] =\n  {outer}\n"
        ));
        program.ends("a", a.0, Some(a.1));
        program.ends("abc", abc.0, Some(abc.1));
    }
}

/// A match with a nested pattern under a bind is read as a tree too. One arm ends in a call
/// of a recursive procedure, which was refused before.
#[test]
fn a_call_ends_a_nested_arm_under_a_bind() {
    let program = Program::of(
        "
fn words (name : Bytes) : List Bytes =
  match longer name 1 { False ↦ Nil Bytes; True ↦ Cons Bytes b\"a\" (
  match longer name 2 { False ↦ Nil Bytes; True ↦ Cons Bytes b\"b\" (
  match longer name 3 { False ↦ Nil Bytes; True ↦ Cons Bytes b\"c\" (
  match longer name 4 { False ↦ Nil Bytes; True ↦ Cons Bytes b\"d\" (Cons Bytes b\"e\" (Nil Bytes)) }) }) }) }
proc send (items : List Bytes) (n : Int) : HostIO FullAccess Int visits [FS, Console] =
  match items { Nil ↦ host_pure FullAccess Int n;
    Cons text rest ↦ PUT_INT (put text) (λ_. send rest (add_int n 1)) }
proc pick (items : List Bytes) : HostIO FullAccess Int visits [FS, Console] =
  match items { Nil ↦ host_pure FullAccess Int 40; Cons _ (Cons _ rest) ↦ send rest 20;
    Cons _ Nil ↦ host_pure FullAccess Int 30 }
proc go (name : Bytes) : HostIO FullAccess ExitCode visits [FS, Console] =
  match words name { Nil ↦ leave 11; Cons _ rest ↦ INT_EXIT (pick rest) (λn.
    PUT_EXIT (put b\".\") (λ_. host_pure FullAccess ExitCode (ExitCode.Failure (int_to_uint8_raw (add_int n 1))))) }
",
    );
    for (operand, text, status) in [
        ("", "", 11),
        ("w", ".", 41),
        ("ww", ".", 31),
        ("www", ".", 21),
        ("wwww", "de.", 23),
    ] {
        program.ends(operand, text, Some(status));
    }
}

/// An action that is built before it is performed: what can fault in it, before its first
/// operation, faults where it is built, also if it is never performed.
#[test]
fn a_stored_action_faults_where_it_is_built() {
    let divided = "(div_int 6 (bytes_length name))";
    let early = format!(
        "
proc early (name : Bytes) : HostIO FullAccess Int visits [FS, Console] =
  match leq_int 3 {divided} {{ True ↦ INT_INT (big name 1) (λa. host_pure FullAccess Int (add_int a 1));
    False ↦ INT_INT (big name 2) (λa. big name 3) }}
"
    );
    let later =
        "PUT_EXIT (put b\"first \") (λ_. INT_EXIT act (λa. INT_EXIT (big name 1) (λb. leave a)))";
    let never = "PUT_EXIT (put b\"first \") (λ_. INT_EXIT (early b\"four\") (λa. INT_EXIT (big name 9) (λ_. leave a)))";
    let twice = "INT_EXIT act (λa. INT_EXIT act (λb. leave (sub_int a b)))";
    let given = format!("big name {divided}");
    for (body, act, a, abc) in [
        (
            later,
            "early name",
            ("start first [a short][a short]", 3),
            ("start first [abc short][abc short][abc short]", 3),
        ),
        (
            never,
            "early name",
            ("start first [four long][four long][none]", 3),
            ("start first [four long][four long][none]", 3),
        ),
        (
            twice,
            &given,
            ("start [none][none]", 0),
            ("start [abc short][abc short]", 0),
        ),
    ] {
        let program = Program::of(&format!(
            "{BIG}{early}
proc with (name : Bytes) (act : HostIO FullAccess Int) : HostIO FullAccess ExitCode visits [FS, Console] =\n  {body}
proc go (name : Bytes) : HostIO FullAccess ExitCode visits [FS, Console] =
  PUT_EXIT (put b\"start \") (λ_. with name ({act}))\n"
        ));
        program.ends("", "start ", None);
        program.ends("a", a.0, Some(a.1));
        program.ends("abc", abc.0, Some(abc.1));
    }

    let data = Program::of(&format!(
        "{BIG}
data Act = MkAct (HostIO FullAccess Int)
proc go (name : Bytes) : HostIO FullAccess ExitCode visits [FS, Console] =
  match MkAct (big name {divided}) {{ MkAct act ↦ PUT_EXIT (put b\"first \") (λ_. INT_EXIT act (λa.
    INT_EXIT (big name (div_int a (sub_int (bytes_length name) 1))) (λb. leave b))) }}\n"
    ));
    data.ends("", "", None);
    data.ends("a", "first [none]", None);
    data.ends("abc", "first [abc short][none]", Some(0));
}

/// `count` uses the answer of the kept `loud` and is used in a bracket itself. Called from two
/// places it is kept too, also if it gets a constant. Called once it is written out into the
/// bracket, and native code has no code for that beside a kept `loud`. So this program is
/// tried without kept procedures, which is its form of before.
#[test]
fn a_program_that_cannot_keep_its_procedures_builds_without() {
    let count = BIG.replace("(put ", "(loud ").replace("big", "count");
    for (ending, a, abc) in [
        (
            "INT_EXIT (count name 2) (λb. leave b)",
            ("[.none].", 0),
            ("[.abc. short].", 3),
        ),
        ("leave 11", ("", 11), ("", 11)),
    ] {
        let go = bracket(
            "INT_BODY (count name 1) (λa. ended (code a))",
            &format!("match done {{ Err _ ↦ leave 3; Ok _ ↦ {ending} }}"),
        );
        let program = Program::of(&format!(
            "
proc loud (text : Bytes) : HostIO FullAccess (Result IOError Unit) visits [FS, Console] =
  host_bind FullAccess (Result IOError Unit) (Result IOError Unit) (put text) (λ_. put b\".\")
{count}proc go (name : Bytes) : HostIO FullAccess ExitCode visits [FS, Console] =\n  {go}\n"
        ));
        program.ends("a", &format!("[.a. short].{}", a.0), Some(a.1));
        program.ends("abc", &format!("[.abc. short].{}", abc.0), Some(abc.1));
    }
}

/// The text is that of the program without kept procedures, as before.
#[test]
fn a_stored_choice_is_refused_as_before() {
    let (_, built) = Program::tried(&format!(
        "{BIG}
proc go (name : Bytes) : HostIO FullAccess ExitCode visits [FS, Console] =
  match (match longer name 2 {{ True ↦ Cons (HostIO FullAccess Int) (big name 1) (Cons (HostIO FullAccess Int)
      (big name 2) (Nil (HostIO FullAccess Int))); False ↦ Nil (HostIO FullAccess Int) }}) {{
    Nil ↦ leave 0; Cons act _ ↦ INT_EXIT act (λa. leave a) }}\n"
    ));
    let error = String::from_utf8(built.stderr).unwrap();
    assert!(!built.status.success());
    assert!(error.contains("error[N0003]"), "{error}");
    assert!(
        error.contains("reached an invoker with no environment route"),
        "{error}"
    );
}

/// The exported procedure is the root of an object of its own.
#[test]
fn a_procedure_is_kept_in_a_library() {
    let library = written(&format!(
        "import Capability.Console.Text (write)
import Capability.Process.Exit (host_bind, host_console, host_pure)
proc put (text : Bytes) : HostIO FullAccess (Result IOError Unit) visits [FS, Console] =
  host_console FullAccess (Result IOError Unit) (write ConsoleStream.Stdout text)
fn longer (name : Bytes) (n : Int) : Bool = leq_int n (bytes_length name)
{BIG}
pub proc both (name : Bytes) : HostIO FullAccess Int visits [FS, Console] =
  INT_INT (big name 1) (λa. INT_INT (big name 2) (λb. host_pure FullAccess Int (sub_int b a)))
"
    ));
    both_answer(
        &[("L", &library, &["both"])],
        &[],
        &written(&format!(
            "import L (both)
proc go (name : Bytes) : HostIO FullAccess ExitCode visits [FS, Console] =
  INT_EXIT (both name) (λa. match eq_int a 1 {{ True ↦ host_pure FullAccess ExitCode ExitCode.Success;
    False ↦ host_pure FullAccess ExitCode (ExitCode.Failure 9) }})
{MAIN}"
        )),
        &[(&["abc"], "[abc short][abc short]"), (&["abcdef"], "[abcdef long][abcdef long]")],
    );
}
