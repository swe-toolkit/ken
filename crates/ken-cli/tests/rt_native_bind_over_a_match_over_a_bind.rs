//! RT-NATIVE-HAND-WRITTEN-OPERATION-CONTINUATION: a bind stands over a match,
//! which stands over another bind, whose own step is chosen by a match.
//!
//! **Source.** `spec/40-runtime/45-native-backend.md` section 4: a native program
//! ends as `ken run` does, or its build is refused.
//!
//! **Promise classes.** That both lanes agree is a durable invariant. The three
//! refused programs are transition sentinels: they go when native code can
//! perform an action that a data value holds.
//!
//! **MEASURED:** exit status and both outputs of the two lanes, for arguments that
//! take each arm, with standard output normal and full; and the text of a refused
//! build. **CLAIMED:** each step is performed once, in its place, whichever fold
//! asks for what follows it. **GAP:** steps on the console only, and two binds.

#![cfg(all(target_os = "linux", target_env = "gnu"))]

use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

const PROFILE: &str = "tests/fixtures/rt_native_result_join_phase/profile.json";

const PRELUDE: &str = r#"program capabilities FS FullAccess, RootExecution Allow

import Capability.Console.Text (IO, print_line, write)

import Capability.Process.Exit (host_bind, host_console, host_pure)

const Said : Type = Result IOError Unit

const Act : Type = HostIO FullAccess Int

data Out = MkOut Bytes Int

fn made (words : List Bytes) : Out = match words {
  Nil ↦ MkOut b"" (4 : Int);
  Cons word rest ↦
    match made rest { MkOut text n ↦ MkOut (bytes_concat word text) (add_int n (1 : Int)) }
}

fn leave (n : Int) : HostIO FullAccess ExitCode =
  host_pure FullAccess ExitCode (ExitCode.Failure (int_to_uint8_raw n))

proc put (text : Bytes) : HostIO FullAccess Said visits [Console] =
  host_console FullAccess Said (write ConsoleStream.Stdout text)

proc put_some (text : Bytes) : HostIO FullAccess Said visits [FS, Console] =
  match eq_int (bytes_length text) (0 : Int) {
    True ↦ host_pure FullAccess Said (Ok IOError Unit MkUnit);
    False ↦ put text
  }

proc put_any (text : Bytes) : HostIO FullAccess Said visits [FS, Console] =
  match eq_int (bytes_length text) (0 : Int) { True ↦ put b"-"; False ↦ put text }

proc say (text : String) (n : Int) : Act visits [Console] =
  host_bind FullAccess Unit Int (host_console FullAccess Unit (print_line text)) (λ_. host_pure FullAccess Int n)
"#;

struct Program {
    directory: tempfile::TempDir,
}

impl Program {
    /// `body` sees the arguments as `words`.
    fn new(definitions: &str, body: &str) -> Self {
        // Under the workspace, so the program finds `catalog/packages` above it.
        let directory = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
        let program = Self { directory };
        let text = format!(
            "{PRELUDE}
{definitions}

proc main (input : ProcessInput) (_caps : ProgramCaps FullAccess)
    : HostIO FullAccess ExitCode visits [FS, Console] =
  match input {{ MkProcessInput words _ _ ↦ {body} }}
"
        );
        std::fs::write(program.path("program.ken"), text).unwrap();
        program
    }

    fn path(&self, name: &str) -> PathBuf {
        self.directory.path().join(name)
    }

    fn build(&self) -> Output {
        Command::new(env!("CARGO_BIN_EXE_ken"))
            .arg("native-build")
            .args(["program.ken", "artifact"].map(|name| self.path(name)))
            .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join(PROFILE))
            .output()
            .unwrap()
    }

    fn interpreter(&self) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_ken"));
        command.arg("run").arg(self.path("program.ken")).arg("--");
        command
    }

    /// The program builds. Both lanes write `stdout` and end with `status` for
    /// each list of words, and agree when standard output is full.
    #[track_caller]
    fn ends(&self, rows: &[(&[&str], &str, i32)]) {
        let built = self.build();
        assert!(built.status.success(), "native build: {built:?}");
        let native = || Command::new(self.path("artifact/ken-starter"));
        for (words, stdout, status) in rows {
            let [interpreted, run] =
                [self.interpreter(), native()].map(|mut lane| lane.args(*words).output().unwrap());
            for (lane, run) in [("ken run", &interpreted), ("native", &run)] {
                assert_eq!(
                    (
                        String::from_utf8_lossy(&run.stdout).as_ref(),
                        run.status.code()
                    ),
                    (*stdout, Some(*status)),
                    "{lane}, {words:?}: {run:?}"
                );
            }
            assert_eq!(interpreted.stderr, run.stderr, "{words:?}");
            let [interpreted, run] = [self.interpreter(), native()].map(|mut lane| {
                let full = std::fs::File::options()
                    .write(true)
                    .open("/dev/full")
                    .unwrap();
                lane.args(*words)
                    .stdout(Stdio::from(full))
                    .output()
                    .unwrap()
            });
            assert_eq!(
                (interpreted.status.code(), interpreted.stderr),
                (run.status.code(), run.stderr),
                "{words:?}, standard output full"
            );
        }
    }
}

/// The shape in which `cat` writes a chunk, if there is one to write.
#[test]
fn a_step_that_may_be_left_out() {
    let program = Program::new(
        "proc emit (out : Out) : HostIO FullAccess Int visits [FS, Console] = match out {
  MkOut text n ↦ host_bind FullAccess Said Int (put_some text) (λ_. host_pure FullAccess Int n) }",
        "host_bind FullAccess Int ExitCode (emit (made words)) (λn. leave n)",
    );
    program.ends(&[(&[], "", 4), (&["z"], "z", 5), (&["ab", "c"], "abc", 6)]);
}

/// The match between the binds has an arm without a step.
#[test]
fn a_match_between_the_binds_that_binds_nothing() {
    let program = Program::new(
        "proc emit (text : Bytes) (n : Int) : HostIO FullAccess Int visits [FS, Console] =
  match leq_int n (5 : Int) {
    True ↦ host_bind FullAccess Said Int (put_some text) (λ_. host_pure FullAccess Int n);
    False ↦ host_pure FullAccess Int (9 : Int)
  }",
        "match made words { MkOut text n ↦
    host_bind FullAccess Int ExitCode (emit text n) (λm. leave m) }",
    );
    program.ends(&[(&[], "", 4), (&["z"], "z", 5), (&["ab", "c"], "", 9)]);
}

#[test]
fn a_choice_between_two_steps() {
    let program = Program::new(
        "proc emit (out : Out) : HostIO FullAccess Int visits [FS, Console] = match out {
  MkOut text n ↦ host_bind FullAccess Said Int (put_any text) (λ_. host_pure FullAccess Int n) }",
        "host_bind FullAccess Int ExitCode (emit (made words)) (λn. leave n)",
    );
    program.ends(&[(&[], "-", 4), (&["z"], "z", 5), (&["ab", "c"], "abc", 6)]);
}

/// An operation written out, `x`, with a continuation that performs another one.
fn written_out(definitions: &str, rest: &str) -> Program {
    Program::new(
        definitions,
        &format!(
            "host_bind FullAccess Said ExitCode
    (host_console FullAccess Said
      (ITree.Vis ConsoleOp console_resp Said (ConsoleOp.Write ConsoleStream.Stdout b\"x\") ({rest})))
    (λ_. leave (7 : Int))"
        ),
    )
}

const AFTER: &str = "\
proc after (text : Bytes) (answer : Said) : IO Said visits [Console] = match answer {
  Ok _ ↦ write ConsoleStream.Stdout text;
  Err cause ↦ ITree.Ret ConsoleOp console_resp Said (Err IOError Unit cause) }";

#[test]
fn an_operation_written_out_with_a_named_continuation() {
    written_out(AFTER, "after b\"y\"").ends(&[(&[], "xy", 7)]);
}

#[test]
fn an_operation_written_out_with_a_continuation_in_place() {
    written_out(
        AFTER,
        "λanswer. after (match words { Nil ↦ b\"none\"; Cons word _ ↦ word }) answer",
    )
    .ends(&[(&[], "xnone", 7), (&["z"], "xz", 7)]);
}

#[test]
fn an_operation_written_out_with_a_match_in_its_continuation() {
    written_out(
        "",
        "λanswer. match answer { Ok _ ↦ write ConsoleStream.Stdout b\"z\"; \
         Err cause ↦ ITree.Ret ConsoleOp console_resp Said (Err IOError Unit cause) }",
    )
    .ends(&[(&[], "xz", 7)]);
}

/// What a loop over a list of actions can say instead: the list holds a
/// description of each action, and a match performs it.
#[test]
fn a_list_that_describes_actions() {
    let program = Program::new(
        "data Do = Say String Int | Stay Int
proc act (d : Do) : Act visits [FS, Console] =
  match d { Say text n ↦ say text n; Stay n ↦ host_pure FullAccess Int n }
proc all (left : List Do) (sum : Int) : HostIO FullAccess ExitCode visits [FS, Console] = match left {
  Nil ↦ leave sum;
  Cons d rest ↦ host_bind FullAccess Int ExitCode (act d) (λn. all rest (add_int sum n)) }",
        "match words {
    Nil ↦ all (Nil Do) (3 : Int);
    Cons _ _ ↦
      all (Cons Do (Say \"x\" 5) (Cons Do (Stay 1) (Cons Do (Say \"y\" 8) (Nil Do)))) (3 : Int) }",
    );
    program.ends(&[(&[], "", 3), (&["z"], "x\ny\n", 17)]);
}

/// The same with the match in the loop itself.
#[test]
fn a_loop_that_performs_what_a_list_describes() {
    let program = Program::new(
        "data Do = Say String Int
proc all (left : List Do) (sum : Int) : HostIO FullAccess ExitCode visits [FS, Console] = match left {
  Nil ↦ leave sum;
  Cons d rest ↦ match d { Say text n ↦
    host_bind FullAccess Int ExitCode (say text n) (λm. all rest (add_int sum m)) } }",
        "match words {
    Nil ↦ all (Nil Do) (3 : Int);
    Cons _ _ ↦ all (Cons Do (Say \"x\" 5) (Cons Do (Say \"y\" 8) (Nil Do))) (3 : Int) }",
    );
    program.ends(&[(&[], "", 3), (&["z"], "x\ny\n", 16)]);
}

/// Native code cannot perform an action out of a data value inside a function
/// that recurs. The build says what to write instead.
#[test]
fn an_action_out_of_a_data_value_is_refused() {
    let list = Program::new(
        "proc all (left : List Act) (sum : Int) : HostIO FullAccess ExitCode visits [FS, Console] =
  match left {
    Nil ↦ leave sum;
    Cons act rest ↦ host_bind FullAccess Int ExitCode act (λn. all rest (add_int sum n)) }",
        "match words {
    Nil ↦ all (Nil Act) (3 : Int);
    Cons _ _ ↦ all (Cons Act (say \"x\" 5) (Cons Act (say \"y\" 8) (Nil Act))) (3 : Int) }",
    );
    let pair = Program::new(
        "data Two = MkTwo Act Act
proc walk (left : Nat) (n : Int) : HostIO FullAccess ExitCode visits [FS, Console] = match left {
  Zero ↦ leave n;
  Suc rest ↦ host_bind FullAccess Int ExitCode
    (match (match eq_int n (0 : Int) {
        True ↦ MkTwo (say \"l\" 1) (say \"m\" 2); False ↦ MkTwo (say \"x\" 5) (say \"y\" 8) }) {
      MkTwo one other ↦ host_bind FullAccess Int Int one (λ_. other) })
    (λm. walk rest m) }",
        "walk (Suc (Suc Zero)) (match words { Nil ↦ (0 : Int); Cons _ _ ↦ (1 : Int) })",
    );
    let option = Program::new(
        "proc last (act : Option Act) (n : Int) : HostIO FullAccess ExitCode visits [FS, Console] =
  match act {
    None ↦ leave n;
    Some act ↦ host_bind FullAccess Int ExitCode act (λm.
      host_bind FullAccess Int ExitCode (say \"then\" (add_int m n)) (λk. leave k)) }
proc many (left : Nat) (act : Option Act) (n : Int) : HostIO FullAccess ExitCode visits [FS, Console] =
  match left {
    Zero ↦ last act n;
    Suc rest ↦ host_bind FullAccess Int ExitCode (say \"many\" 2) (λm. many rest act (add_int n m)) }",
        "many (Suc Zero)
    (match words { Nil ↦ None Act; Cons _ _ ↦ Some Act (say \"x\" 5) }) (3 : Int)",
    );
    for (program, stdout, status) in [
        (list, "x\ny\n", 16),
        (pair, "x\ny\nx\ny\n", 8),
        (option, "many\nx\nthen\n", 10),
    ] {
        let run = program.interpreter().arg("z").output().unwrap();
        assert_eq!(String::from_utf8_lossy(&run.stdout), stdout, "{run:?}");
        assert_eq!(run.status.code(), Some(status), "{run:?}");
        let built = program.build();
        let text = String::from_utf8_lossy(&built.stderr);
        assert_eq!(built.status.code(), Some(1), "{built:?}");
        for part in [
            "a carried recursive hypothesis is an eliminated value, not a callable",
            "keep a description of the action there and let a match perform it",
        ] {
            assert!(text.contains(part), "{text}");
        }
    }
}
