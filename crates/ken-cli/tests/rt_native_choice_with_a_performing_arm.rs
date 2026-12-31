//! LANG-NATIVE-PERFORMED-CALL-TAKEN-AS-DATA: a choice between two actions, one of which is
//! a loop, and a step after it. `tail` and `tee` were refused at such a choice, because it
//! was kept as data and an arm of it performs.
//!
//! **Source.** `spec/40-runtime/45-native-backend.md` section 4: a native program ends as
//! `ken run` does, or its build is refused.
//!
//! **Promise classes.** That both lanes agree is a durable invariant. The programs state
//! their own answers, so a status here is no compatibility vector.
//!
//! **MEASURED:** exit status and standard output of both lanes, for operands that take each
//! arm. Each action writes its own letter. **CLAIMED:** of each choice the chosen arm is
//! performed, once and in its place; the other arm is not performed. **THE GAP:** the
//! rows do not show when a file or a buffer is closed. A choice below a record is still
//! refused if an arm opens something and no arm ends in a call that performs, and the
//! data route has no body for the step behind it. So is a loop's own next turn beside a
//! changed answer. An action whose body holds such a choice, and that only stands in a
//! list, is refused as before.
#![cfg(all(target_os = "linux", target_env = "gnu"))]

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const KEN: &str = env!("CARGO_BIN_EXE_ken");
const PROFILE: &str = "tests/fixtures/rt_native_result_join_phase/profile.json";

const PRELUDE: &str = r#"program capabilities FS FullAccess

import Capability.Console.Text (write)
import Capability.Process.Exit (host_bind, host_console, host_pure)
import Capability.System.Resource
  (ResourceBodyOk, ResourceBodyResult, ResourceBracketResult, ResourceNoValue, ResourceReleased,
    ResourceUnreleased, resource_as_error, resource_bracket_end, withBuffer, withResource)

const Settled : Type = ResourceBracketResult Int Int

proc pure (n : Int) : HostIO FullAccess Int visits [FS, Console] = host_pure FullAccess Int n
proc then_int (m : HostIO FullAccess Int) (k : Int → HostIO FullAccess Int) : HostIO FullAccess Int
    visits [FS, Console] = host_bind FullAccess Int Int m k
-- Answers 1 if the text is written.
proc say (text : Bytes) : HostIO FullAccess Int visits [Console] =
  host_bind FullAccess (Result IOError Unit) Int
    (host_console FullAccess (Result IOError Unit) (write ConsoleStream.Stdout text))
    (λw. host_pure FullAccess Int (match w { Ok _ ↦ 1; Err _ ↦ 2 }))
-- Writes `text` once for each name and answers `n` and their number.
proc loop (text : Bytes) (names : List Bytes) (n : Int) : HostIO FullAccess Int visits [Console] =
  match names {
    Nil ↦ host_pure FullAccess Int n;
    Cons _ rest ↦ host_bind FullAccess Int Int (say text) (λk. loop text rest (add_int n k))
  }
proc last (n : Int) : HostIO FullAccess ExitCode visits [Console] =
  host_bind FullAccess Int ExitCode (say b"e")
    (λ_. host_pure FullAccess ExitCode (ExitCode.Failure (int_to_uint8_raw n)))
proc ending (action : HostIO FullAccess Int) : HostIO FullAccess ExitCode visits [FS, Console] =
  host_bind FullAccess Int ExitCode action last
const one : List Bytes = Cons Bytes b"x" (Nil Bytes)
fn more (n : Int) (by : Int) : Int = add_int n by

fn ended (settled : Settled) : Int =
  match resource_bracket_end Int settled {
    ResourceReleased v ↦ v;
    ResourceNoValue _ ↦ 90;
    ResourceUnreleased _ _ ↦ 91
  }
proc with_file (cap : Cap FullAccess) (body : HostIO FullAccess Int) : HostIO FullAccess Int visits [FS, Console] =
  host_bind FullAccess (Result FileError Settled) Int
    (withResource FullAccess Int Int cap b"file"
      (ResourceOpenMode.ResourceWriteCreate CreatePolicy.CreateOrTruncate)
      (λfile. resource_as_error FullAccess Int body))
    (λdone. match done { Err _ ↦ pure 92; Ok settled ↦ pure (ended settled) })
proc with_buffer (body : HostIO FullAccess Int) : HostIO FullAccess Int visits [FS, Console] =
  host_bind FullAccess (Result ResourceError Settled) Int
    (withBuffer FullAccess Int Int 8 (λ_. resource_as_error FullAccess Int body))
    (λdone. match done { Err _ ↦ pure 93; Ok settled ↦ pure (ended settled) })

data Settings = MkSettings Bool (List Bytes)
fn settings (names : List Bytes) : Settings =
  match names { Nil ↦ MkSettings True names; Cons _ rest ↦ MkSettings False rest }
"#;

/// The answer of `action` is the exit status, after an `e` on standard output.
fn program(more: &str, action: &str) -> String {
    program_of(more, &format!("ending ({action})"))
}

/// `body` answers with the exit status. It sees the operands as `args` and has `cap`.
fn program_of(more: &str, body: &str) -> String {
    format!(
        "{PRELUDE}{more}
proc main (input : ProcessInput) (caps : ProgramCaps FullAccess)
    : HostIO FullAccess ExitCode visits [FS, Console] =
  match input {{ MkProcessInput args _ _ ↦ match caps {{ ProgramCaps.MkProgramCaps cap ↦ {body} }} }}
"
    )
}

struct Program {
    folder: tempfile::TempDir,
}

impl Program {
    #[track_caller]
    fn built(source: &str) -> Self {
        // Under the workspace, so the program finds `catalog/packages` above it.
        let folder = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
        let program = Self { folder };
        std::fs::write(program.path("program.ken"), source).unwrap();
        std::fs::create_dir(program.path("work")).unwrap();
        let built = Command::new(KEN)
            .arg("native-build")
            .args(["program.ken", "artifact"].map(|name| program.path(name)))
            .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join(PROFILE))
            .output()
            .unwrap();
        let error = String::from_utf8_lossy(&built.stderr);
        assert!(built.status.success(), "{error}{source}");
        program
    }

    fn path(&self, name: &str) -> PathBuf {
        self.folder.path().join(name)
    }

    /// Exit status, standard output and standard error of `ken run` and the native program.
    fn run(&self, operands: &[&str]) -> [(Option<i32>, String, String); 2] {
        let mut interpreter = Command::new(KEN);
        interpreter
            .arg("run")
            .arg(self.path("program.ken"))
            .arg("--");
        let native = Command::new(self.path("artifact/ken-starter"));
        [interpreter, native].map(|mut lane| {
            let done = lane
                .args(operands)
                .current_dir(self.path("work"))
                .stdin(Stdio::null())
                .output()
                .unwrap();
            let text = |bytes: &[u8]| String::from_utf8_lossy(bytes).into_owned();
            (done.status.code(), text(&done.stdout), text(&done.stderr))
        })
    }

    #[track_caller]
    fn ends(&self, operands: &[&str], stdout: &str, status: i32) {
        let expected = (Some(status), stdout.to_owned(), String::new());
        let [interpreted, native] = self.run(operands);
        assert_eq!(interpreted, expected, "ken run: {operands:?}");
        assert_eq!(native, expected, "native: {operands:?}");
    }
}

/// Builds the program and checks standard output and status for no, one and three operands.
#[track_caller]
fn check(more: &str, action: &str, ends: [(&str, i32); 3]) {
    check_source(&program(more, action), ends);
}

#[track_caller]
fn check_source(source: &str, ends: [(&str, i32); 3]) {
    let program = Program::built(source);
    for (operands, (stdout, status)) in [&[][..], &["a"], &["a", "b", "c"]].into_iter().zip(ends) {
        program.ends(operands, stdout, status);
    }
}

/// `tail`: one arm is a loop, the other a loop whose answer is changed.
const LOOP_OR_CHANGED: &str = r#"match args {
    Nil ↦ then_int (loop b"n" one 1) (λr. pure (more r 1));
    Cons _ _ ↦ loop b"c" args 1 }"#;

#[test]
fn a_loop_beside_a_changed_answer_in_an_open_file() {
    let after = "λv. pure (more v 10)";
    check(
        "",
        &format!("with_file cap (then_int ({LOOP_OR_CHANGED}) ({after}))"),
        [("ne", 13), ("ce", 12), ("ccce", 14)],
    );
}

/// The step before the choice is an operation, so the choice is part of what is stored
/// with that operation.
#[test]
fn the_choice_after_a_step_in_an_open_file() {
    check(
        "",
        &format!(
            r#"with_file cap (then_int (say b"1")
                (λk. then_int ({LOOP_OR_CHANGED}) (λv. then_int (say b"2") (λ_. pure (more v k)))))"#
        ),
        [("1n2e", 4), ("1c2e", 3), ("1ccc2e", 5)],
    );
}

/// Each turn opens the file, chooses, and goes on after the file is closed.
#[test]
fn the_choice_on_each_turn_of_a_loop() {
    check(
        &format!(
            "proc turns (cap : Cap FullAccess) (args : List Bytes) (left : List Bytes) (n : Int)
    : HostIO FullAccess Int visits [FS, Console] =
  match left {{
    Nil ↦ pure n;
    Cons _ rest ↦ then_int (with_file cap (then_int ({LOOP_OR_CHANGED}) (λv. pure (more v 1))))
      (λv. turns cap args rest (more n v)) }}\n"
        ),
        "turns cap args (Cons Bytes b\"\" one) 0",
        [("nne", 8), ("cce", 6), ("cccccce", 10)],
    );
}

/// An arm that is a choice again. Its loop is written in the program and never reached.
#[test]
fn an_arm_that_is_not_chosen_is_not_performed() {
    check(
        "",
        r#"with_file cap (then_int (match args {
            Nil ↦ loop b"n" one 1;
            Cons _ rest ↦ match leq_int 100 (bytes_length (match rest { Nil ↦ b""; Cons b _ ↦ b })) {
              True ↦ then_int (loop b"never" args 7) (λr. pure (more r 1));
              False ↦ pure 5 } }) (λv. pure (more v 10)))"#,
        [("ne", 12), ("e", 15), ("e", 15)],
    );
}

/// `tee`: the settings are taken apart in front of the choice. One arm is a loop, the other
/// opens a buffer.
#[test]
fn the_choice_below_a_record() {
    check(
        "",
        r#"match settings args { MkSettings none rest ↦ match none {
            True ↦ loop b"n" one 3;
            False ↦ with_buffer (loop b"b" rest 5) } }"#,
        [("ne", 4), ("e", 5), ("bbe", 7)],
    );
}

/// Each arm opens a buffer and goes on, and no arm ends in a loop.
const TWO_BUFFERS: &str = r#"match settings args { MkSettings none rest ↦ match none {
    True ↦ then_int (said_in_buffer b"n") (λv. pure (more v 10));
    False ↦ then_int (said_in_buffer b"b") (λv. then_int (say b"k") (λ_. pure (more v 20))) } }"#;

const LIST_OF_ACTIONS: &str = "const Act : Type = HostIO FullAccess Int
fn many (actions : List Act) : Int =
  match actions { Nil ↦ 0; Cons _ rest ↦ more (many rest) 1 }
const Body : Type = ResourceBodyResult Int Int
proc said_in_buffer (text : Bytes) : HostIO FullAccess Int visits [FS, Console] =
  host_bind FullAccess (Result ResourceError Settled) Int
    (withBuffer FullAccess Int Int 8
      (λ_. host_bind FullAccess Int Body (say text) (λk. host_pure FullAccess Body (ResourceBodyOk Int Int k))))
    (λdone. match done { Err _ ↦ pure 93; Ok settled ↦ pure (ended settled) })\n";

/// The action also stands in a list and is never performed there. Such a program builds
/// only as long as the performed choice is kept as data.
#[test]
fn a_choice_that_also_stands_in_a_list() {
    let listed = format!("many (Cons Act ({TWO_BUFFERS}) (Nil Act))");
    for body in [
        format!("match {listed} {{ 0 ↦ last 9; _ ↦ ending ({TWO_BUFFERS}) }}"),
        format!(
            "host_bind FullAccess Int ExitCode ({TWO_BUFFERS})
              (λv. match {listed} {{ 0 ↦ last 9; _ ↦ last v }})"
        ),
    ] {
        let ends = [("ne", 11), ("bke", 21), ("bke", 21)];
        check_source(&program_of(LIST_OF_ACTIONS, &body), ends);
    }
}

/// The division stays in front of the choice, and its fault too.
#[test]
fn a_kept_let_below_a_record() {
    let source = program(
        "fn share (n : Int) : Int = div_int 100 n\n",
        r#"match settings args { MkSettings none rest ↦
            let part : Int = share (bytes_length (match rest { Nil ↦ b"x"; Cons a _ ↦ a })) in
              match leq_int part 40 {
                True ↦ loop b"n" one part;
                False ↦ with_buffer (say b"b") } }"#,
    );
    let program = Program::built(&source);
    program.ends(&[], "be", 1);
    program.ends(&["", "abc"], "ne", 34);
    let [interpreted, native] = program.run(&["a", ""]);
    for (lane, (code, written, said), status, message) in [
        ("ken run", interpreted, 101, "zero divisor"),
        ("native", native, 1, "ken native trap"),
    ] {
        assert_eq!(
            (code, written.as_str()),
            (Some(status), ""),
            "{lane}: {said}"
        );
        assert!(said.contains(message), "{lane}: {said}");
    }
}
