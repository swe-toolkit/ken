//! RT-NATIVE-LEFT-NESTED-BIND-OVER-BRACKET: a bracket may be settled in an
//! inner bind and continued in an outer one.
//!
//! The bracket's release is inside the outer bind's scrutinee and its acquire
//! is not, so the scrutinee stays on the data route. Erasure used to fold the
//! outer bind over that data, and the build refused unless the inner step
//! performed an effect in place. It now lowers `bind (bind m k1) k2` as
//! `bind m (x. bind (k1 x) k2)`.
//!
//! Promise classes:
//! - the parity rows: durable invariants. Exit status and both output streams
//!   agree with `ken run`.
//! - the refusal row: a transition sentinel. It names the event that retires it.
//!
//! MEASURED: one build per row, and one run or one for each count of arguments;
//! the exit status carries the value that reached the last step.
//! CLAIMED: the outer step runs once, after the inner one, with its value and
//! with the variables it was written with.
//! THE GAP: the order against the release is seen here only for a loop over
//! files; `rt_native_nested_outcome_order` observes it for other programs. No
//! program was found in which `k1` or `k2` holds a release whose acquire is
//! outside it, nor one that reaches a route that would drop the outer step, so
//! that guard and the three refusals for them have no row.
#![cfg(all(target_os = "linux", target_env = "gnu"))]

use std::fs;
use std::io::Write;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

const PROFILE: &str = r#"{"runtime":{"invocation_epochs":18446744073709551615},"call_events":{"event_generations":18446744073709551615,"live_pending_slots":256},"invocation":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536},"persistent":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536}}"#;

const COMMON: &str = r#"program capabilities FS FullAccess

import Capability.Console.Text (read, write)
import Capability.Filesystem.Authority (FS)
import Capability.Process.Exit (host_bind, host_pure, host_console)
import Capability.System.Resource
  (ResourceBodyResult, ResourceBodyOk, ResourceBodyErr, ResourceBracketResult, ResourceBracketOk,
    ResourceBracketBodyError, ResourceBracketReleaseError, ResourceBracketBodyAndReleaseError,
    withBuffer, withResource)

const Body : Type = ResourceBodyResult Int Int
const Settled : Type = ResourceBracketResult Int Int
const Out : Type = Result ResourceError Settled

fn text (s : String) : Bytes = bytes_encode s
fn code (n : Int) : ExitCode = ExitCode.Failure (int_to_uint8_raw n)
fn plus (a : Int) (b : Int) : Int = add_int a b

fn num (o : Out) : Int =
  match o {
    Err _ ↦ (3 : Int);
    Ok settled ↦ match settled {
      ResourceBracketOk v ↦ v;
      ResourceBracketBodyError e ↦ plus e (100 : Int);
      ResourceBracketReleaseError _ ↦ (5 : Int);
      ResourceBracketBodyAndReleaseError _ _ ↦ (6 : Int) } }

proc pure (n : Int) : HostIO FullAccess Int visits [FS, Console] = host_pure FullAccess Int n
proc exit (n : Int) : HostIO FullAccess ExitCode visits [FS, Console] = host_pure FullAccess ExitCode (code n)
proc gives (n : Int) : HostIO FullAccess Body visits [FS, Console] =
  host_pure FullAccess Body (ResourceBodyOk Int Int n)
proc fails (n : Int) : HostIO FullAccess Body visits [FS, Console] =
  host_pure FullAccess Body (ResourceBodyErr Int Int n)
proc buffer (body : HostIO FullAccess Body) : HostIO FullAccess Out visits [FS, Console] =
  withBuffer FullAccess Int Int (8 : Int) (λ_. body)
proc say (s : String) : HostIO FullAccess Unit visits [Console] =
  host_bind FullAccess (Result IOError Unit) Unit
    (host_console FullAccess (Result IOError Unit) (write ConsoleStream.Stdout (text s)))
    (λ_. host_pure FullAccess Unit MkUnit)
proc ticks (n : Nat) (v : Int) : HostIO FullAccess Int visits [FS, Console] =
  match n {
    Zero ↦ host_pure FullAccess Int v;
    Suc m ↦ host_bind FullAccess Unit Int (say "t") (λ_. ticks m (plus v (1 : Int))) }
"#;

struct Row {
    root: tempfile::TempDir,
}

impl Row {
    fn new(source: &str) -> Self {
        let root = tempfile::tempdir().unwrap();
        let path = |name: &str| root.path().join(name);
        fs::write(path("main.ken"), source).unwrap();
        fs::write(path("profile.json"), PROFILE).unwrap();
        // Imports are found in catalog/packages beside an ancestor of the source.
        let packages = path("catalog/packages");
        fs::create_dir(packages.parent().unwrap()).unwrap();
        for directory in ["build", "interpreted", "native"] {
            fs::create_dir(path(directory)).unwrap();
        }
        std::os::unix::fs::symlink(
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages"),
            packages,
        )
        .unwrap();
        Self { root }
    }

    /// Each engine runs in its own empty directory.
    fn run(&self, program: &Path, args: &[&str], directory: &str, stdin: &[u8]) -> Output {
        let mut child = Command::new(program)
            .args(args)
            .current_dir(self.root.path().join(directory))
            .env_remove("RUST_MIN_STACK")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        child.stdin.take().unwrap().write_all(stdin).unwrap();
        child.wait_with_output().unwrap()
    }

    fn interpret(&self, stdin: &[u8]) -> Output {
        self.interpret_with(&[], stdin)
    }

    fn interpret_with(&self, arguments: &[&str], stdin: &[u8]) -> Output {
        let ken = Path::new(env!("CARGO_BIN_EXE_ken"));
        let args = [&["run", "../main.ken", "--"], arguments].concat();
        self.run(ken, &args, "interpreted", stdin)
    }

    fn build(&self) -> Output {
        let ken = Path::new(env!("CARGO_BIN_EXE_ken"));
        self.run(ken, &["native-build", "main.ken", "build", "profile.json"], "", b"")
    }

    fn agrees(&self, stdin: &[u8], status: i32, stdout: &str) {
        let interpreted = self.interpret(stdin);
        assert_eq!(interpreted.status.code(), Some(status), "{interpreted:?}");
        assert_eq!(String::from_utf8_lossy(&interpreted.stdout), stdout);

        let native = self.run(&self.executable(), &[], "native", stdin);
        assert_eq!(native.status.code(), Some(status), "{native:?}");
        assert_eq!(String::from_utf8_lossy(&native.stdout), stdout);
        assert_eq!(native.stderr, interpreted.stderr);
    }

    fn executable(&self) -> PathBuf {
        let built = self.build();
        assert_eq!(built.status.code(), Some(0), "{built:?}");
        let executable = String::from_utf8(built.stdout).unwrap();
        self.root.path().join(executable.trim())
    }

    /// Both engines run with the first arguments of `aa bb cc`, one more each time, in a
    /// folder that holds `files`. `runs` holds the exit code and the output for none, one,
    /// two and three.
    #[track_caller]
    fn agrees_for_each_count(&self, executable: &Path, files: &[&str], runs: [(i32, &str); 4]) {
        for (count, (status, stdout)) in runs.into_iter().enumerate() {
            let arguments = &["aa", "bb", "cc"][..count];
            for directory in ["interpreted", "native"] {
                let place = self.root.path().join(directory);
                fs::remove_dir_all(&place).unwrap();
                fs::create_dir(&place).unwrap();
                for file in files {
                    fs::write(place.join(file), "").unwrap();
                }
            }
            let native = self.run(executable, arguments, "native", b"");
            for ended in [self.interpret_with(arguments, b""), native] {
                assert_eq!(
                    (
                        ended.status.code(),
                        &*String::from_utf8_lossy(&ended.stdout)
                    ),
                    (Some(status), stdout),
                    "{arguments:?}: {ended:?}"
                );
            }
        }
    }

    fn refuses(&self, status: i32, reason: &str) {
        assert_eq!(self.interpret(b"").status.code(), Some(status));
        let built = self.build();
        assert_eq!(built.status.code(), Some(1), "{built:?}");
        let stderr = String::from_utf8_lossy(&built.stderr);
        assert!(stderr.contains(reason), "{stderr}");
        assert_eq!(fs::read_dir(self.root.path().join("build")).unwrap().count(), 0);
    }
}

fn agrees(program: &str, status: i32, stdout: &str) {
    Row::new(&format!("{COMMON}{program}")).agrees(b"", status, stdout);
}

/// The inner step matches the outcome and passes one on; the outer step
/// matches it again.
fn passes_its_outcome_on(size: &str, body: &str) -> String {
    format!(
        r#"
proc main (_input : ProcessInput) (caps : ProgramCaps FullAccess)
    : HostIO FullAccess ExitCode visits [FS, Console] =
  host_bind FullAccess Out ExitCode
    (host_bind FullAccess Out Out (withBuffer FullAccess Int Int ({size}) (λ_. {body}))
      (λo. match o {{
        Ok (ResourceBracketOk v) ↦
          host_pure FullAccess Out (Ok ResourceError Settled (ResourceBracketOk Int Int (plus v (1 : Int))));
        Ok settled ↦ host_pure FullAccess Out (Ok ResourceError Settled settled);
        Err e ↦ host_pure FullAccess Out (Err ResourceError Settled e) }}))
    (λo. exit (num o))
"#
    )
}

#[test]
fn the_outer_bind_sees_a_success() {
    agrees(&passes_its_outcome_on("8 : Int", "gives (10 : Int)"), 11, "");
}

#[test]
fn the_outer_bind_sees_a_failed_body() {
    agrees(&passes_its_outcome_on("8 : Int", "fails (10 : Int)"), 110, "");
}

#[test]
fn the_outer_bind_sees_a_failed_acquire() {
    agrees(&passes_its_outcome_on("0 : Int", "gives (10 : Int)"), 3, "");
}

#[test]
fn the_inner_bind_may_be_in_a_helper_over_an_action() {
    agrees(
        r#"
proc settled (action : HostIO FullAccess Out) : HostIO FullAccess Int visits [FS, Console] =
  host_bind FullAccess Out Int action (λo. pure (num o))
proc main (_input : ProcessInput) (caps : ProgramCaps FullAccess)
    : HostIO FullAccess ExitCode visits [FS, Console] =
  host_bind FullAccess Int ExitCode (settled (buffer (gives (10 : Int)))) exit
"#,
        10,
        "",
    );
}

#[test]
fn a_file_bracket_settles_in_a_helper() {
    agrees(
        r#"
const FileOut : Type = Result FileError Settled
proc size_of (cap : Cap FullAccess) (size : Int) : HostIO FullAccess Int visits [FS, Console] =
  host_bind FullAccess FileOut Int
    (withResource FullAccess Int Int cap (text "out")
      (ResourceOpenMode.ResourceWriteCreate CreatePolicy.CreateNew) (λ_. gives size))
    (λo. match o {
      Ok (ResourceBracketOk v) ↦ pure v;
      Ok _ ↦ pure (4 : Int);
      Err _ ↦ pure (5 : Int) })
proc main (_input : ProcessInput) (caps : ProgramCaps FullAccess)
    : HostIO FullAccess ExitCode visits [FS, Console] =
  match caps { ProgramCaps.MkProgramCaps cap ↦
    host_bind FullAccess Int ExitCode (size_of cap (10 : Int)) exit }
"#,
        10,
        "",
    );
}

/// The inner step is a bracket that no bind of its own settles, so its release
/// is where that step ends. Such binds stay on the data route.
#[test]
fn the_inner_step_ends_in_a_bracket() {
    agrees(
        r#"
proc prints (s : String) (n : Int) : HostIO FullAccess Body visits [FS, Console] =
  host_bind FullAccess Unit Body (say s) (λ_. gives n)
proc main (_input : ProcessInput) (caps : ProgramCaps FullAccess)
    : HostIO FullAccess ExitCode visits [FS, Console] =
  host_bind FullAccess Out ExitCode
    (host_bind FullAccess Out Out (buffer (prints "a" (1 : Int))) (λ_. buffer (prints "b" (2 : Int))))
    (λo. host_bind FullAccess Unit ExitCode (say "end") (λ_. exit (num o)))
"#,
        2,
        "abend",
    );
}

/// The middle step ends in its own answer and the last one in a bracket.
#[test]
fn a_chain_of_three_ends_in_a_bracket() {
    agrees(
        r#"
proc main (_input : ProcessInput) (caps : ProgramCaps FullAccess)
    : HostIO FullAccess ExitCode visits [FS, Console] =
  host_bind FullAccess Out ExitCode
    (host_bind FullAccess Int Out
      (host_bind FullAccess Out Int (buffer (gives (1 : Int))) (λo. pure (plus (num o) (1 : Int))))
      (λn. host_bind FullAccess Unit Out (say "m") (λ_. buffer (gives (plus n (4 : Int))))))
    (λo. host_bind FullAccess Unit ExitCode (say "end") (λ_. exit (num o)))
"#,
        6,
        "mend",
    );
}

/// The inner step holds a whole bracket of its own and ends in a call.
#[test]
fn the_inner_step_runs_a_bracket_and_then_a_call() {
    agrees(
        r#"
proc main (_input : ProcessInput) (caps : ProgramCaps FullAccess)
    : HostIO FullAccess ExitCode visits [FS, Console] =
  host_bind FullAccess Int ExitCode
    (host_bind FullAccess Out Int (buffer (gives (1 : Int)))
      (λo. host_bind FullAccess Out Int (buffer (gives (plus (1 : Int) (num o))))
        (λp. ticks (Suc (Suc Zero)) (num p))))
    (λz. host_bind FullAccess Unit ExitCode (say "end") (λ_. exit z))
"#,
        4,
        "ttend",
    );
}

#[test]
fn the_inner_step_branches_to_a_call_or_a_bracket() {
    for (first, status, stdout) in [("1", 3, "ttend"), ("7", 8, "end")] {
        agrees(
            &format!(
                r#"
proc main (_input : ProcessInput) (caps : ProgramCaps FullAccess)
    : HostIO FullAccess ExitCode visits [FS, Console] =
  host_bind FullAccess Int ExitCode
    (host_bind FullAccess Out Int (buffer (gives ({first} : Int)))
      (λo. match eq_int (num o) (1 : Int) {{
        True ↦ ticks (Suc (Suc Zero)) (num o);
        False ↦ host_bind FullAccess Out Int (buffer (gives (plus (1 : Int) (num o))))
          (λp. pure (num p)) }}))
    (λz. host_bind FullAccess Unit ExitCode (say "end") (λ_. exit z))
"#
            ),
            status,
            stdout,
        );
    }
}

#[test]
fn the_inner_step_runs_a_bracket_and_then_branches() {
    for (first, status, stdout) in [("1", 2, "end"), ("7", 10, "ttend")] {
        agrees(
            &format!(
                r#"
proc main (_input : ProcessInput) (caps : ProgramCaps FullAccess)
    : HostIO FullAccess ExitCode visits [FS, Console] =
  host_bind FullAccess Int ExitCode
    (host_bind FullAccess Out Int (buffer (gives ({first} : Int)))
      (λo. host_bind FullAccess Out Int (buffer (gives (plus (1 : Int) (num o))))
        (λp. match eq_int (num o) (1 : Int) {{
          True ↦ pure (num p);
          False ↦ ticks (Suc (Suc Zero)) (num p) }})))
    (λz. host_bind FullAccess Unit ExitCode (say "end") (λ_. exit z))
"#
            ),
            status,
            stdout,
        );
    }
}

/// The two inner steps of a chain of three read `k`, which is known only at
/// run time and is bound outside them. The steps weight it differently, so
/// a step that read another variable would change the status.
#[test]
fn a_chain_of_three_reads_a_variable_bound_outside() {
    let row = Row::new(&format!(
        r#"{COMMON}
proc main (_input : ProcessInput) (caps : ProgramCaps FullAccess)
    : HostIO FullAccess ExitCode visits [FS, Console] =
  host_bind FullAccess (Result IOError ReadResult) ExitCode
    (host_console FullAccess (Result IOError ReadResult) (read ConsoleStream.Stdin (64 : Int)))
    (λr. match r {{
      Err _ ↦ exit (90 : Int);
      Ok chunk ↦ match chunk {{
        ReadResult.Eof ↦ exit (91 : Int);
        ReadResult.Chunk k ↦
          host_bind FullAccess Int ExitCode
            (host_bind FullAccess Int Int
              (host_bind FullAccess Out Int (buffer (gives (10 : Int)))
                (λo. pure (plus (num o) (bytes_length k))))
              (λn. pure (plus n (mul_int (10 : Int) (bytes_length k)))))
            (λn. host_bind FullAccess Unit ExitCode (say "end") (λ_. exit (plus n (1 : Int)))) }} }})
"#
    ));
    row.agrees(b"abc", 44, "end");
}

/// The inner step answers `value`, of type `answer`, and the outer one opens a
/// bracket that captures it. `used` is the number the outer step reads from the
/// answer `y`, twice.
fn answers(answer: &str, value: &str, used: &str) -> String {
    format!(
        r#"
data Two = MkTwo Int Int
fn sum2 (p : Two) : Int = match p {{ MkTwo a b ↦ add_int a b }}
const five : Int = add_int (2 : Int) (3 : Int)
proc main (_input : ProcessInput) (caps : ProgramCaps FullAccess)
    : HostIO FullAccess ExitCode visits [FS, Console] =
  host_bind FullAccess Int ExitCode
    (host_bind FullAccess ({answer}) Int
      (host_bind FullAccess Out ({answer}) (buffer (gives (3 : Int)))
        (λo. host_pure FullAccess ({answer}) ({value})))
      (λy. host_bind FullAccess Out Int (buffer (gives (add_int ({used}) (1 : Int))))
        (λp. pure (add_int (num p) ({used})))))
    (λz. host_bind FullAccess Unit ExitCode (say "end") (λ_. exit z))
"#
    )
}

#[test]
fn a_later_bracket_captures_a_primitive() {
    agrees(&answers("Int", "add_int (num o) (1 : Int)", "y"), 9, "end");
}

#[test]
fn a_later_bracket_captures_a_literal() {
    agrees(&answers("Int", "7 : Int", "y"), 15, "end");
}

#[test]
fn a_later_bracket_captures_a_unit() {
    agrees(&answers("Unit", "MkUnit", "match y { MkUnit ↦ (7 : Int) }"), 15, "end");
}

#[test]
fn a_later_bracket_captures_a_constant() {
    agrees(&answers("Int", "five", "y"), 11, "end");
}

#[test]
fn a_later_bracket_captures_a_constructor() {
    let value = "MkTwo (num o) (add_int (num o) (1 : Int))";
    agrees(&answers("Two", value, "sum2 y"), 15, "end");
}

/// The outer step matches the inner one's answer and opens the later bracket in
/// an arm.
#[test]
fn a_later_bracket_opens_in_an_arm_over_the_answer() {
    agrees(
        r#"
proc main (_input : ProcessInput) (caps : ProgramCaps FullAccess)
    : HostIO FullAccess ExitCode visits [FS, Console] =
  host_bind FullAccess Int ExitCode
    (host_bind FullAccess (Option Int) Int
      (host_bind FullAccess Out (Option Int) (buffer (gives (3 : Int)))
        (λo. host_pure FullAccess (Option Int) (Some Int (num o))))
      (λy. match y {
        None ↦ pure (0 : Int);
        Some v ↦ host_bind FullAccess Out Int (buffer (gives (add_int v (1 : Int))))
          (λp. pure (add_int (num p) v)) }))
    (λz. host_bind FullAccess Unit ExitCode (say "end") (λ_. exit z))
"#,
        7,
        "end",
    );
}

/// Each turn settles a bracket into a constructor and captures it in the next.
#[test]
fn a_loop_captures_a_constructor_on_every_turn() {
    agrees(
        r#"
data Two = MkTwo Int Int
fn sum2 (p : Two) : Int = match p { MkTwo a b ↦ add_int a b }
proc go (n : Nat) (v : Int) : HostIO FullAccess Int visits [FS, Console] =
  match n {
    Zero ↦ host_pure FullAccess Int v;
    Suc m ↦
      host_bind FullAccess Two Int
        (host_bind FullAccess Out Two (buffer (gives v))
          (λo. host_pure FullAccess Two (MkTwo (num o) (1 : Int))))
        (λy. host_bind FullAccess Out Int (buffer (gives (sum2 y)))
          (λp. host_bind FullAccess Unit Int (say "s")
            (λ_. go m (add_int (num p) (sum2 y))))) }
proc main (_input : ProcessInput) (caps : ProgramCaps FullAccess)
    : HostIO FullAccess ExitCode visits [FS, Console] =
  host_bind FullAccess Int ExitCode (go (Suc (Suc (Suc Zero))) (1 : Int))
    (λz. host_bind FullAccess Unit ExitCode (say "end") (λ_. exit z))
"#,
        22,
        "sssend",
    );
}

/// The left-nested binds are the bracket's body, and the inner one ends in the loop.
/// So the loop's answer goes to the last step and not to the end of the bracket.
#[test]
fn a_loop_with_left_nested_binds_in_a_bracket_body() {
    let source = r#"program capabilities FS FullAccess

import Capability.Filesystem.Authority (readFile)
import Capability.Process.Exit (host_bind, host_fs, host_pure)
import Capability.System.Resource
  (withBuffer, ResourceBodyResult, ResourceBodyOk, ResourceBodyErr, ResourceBracketResult)

const Body : Type = ResourceBodyResult Unit Unit
const ok : HostIO FullAccess Body = host_pure FullAccess Body (ResourceBodyOk Unit Unit MkUnit)
const no : HostIO FullAccess Body = host_pure FullAccess Body (ResourceBodyErr Unit Unit MkUnit)

proc step (cap : Cap FullAccess) : HostIO FullAccess Body visits [FS] =
  host_bind FullAccess (Result FileError Bytes) Body
    (host_fs FullAccess (Result FileError Bytes) (readFile FullAccess cap (bytes_encode "missing.bin")))
    (λread. match read { Err _ ↦ ok; Ok _ ↦ no })

proc loop (cap : Cap FullAccess) (steps : List Bytes) : HostIO FullAccess Body visits [FS] =
  match steps {
    Nil ↦ ok;
    Cons _ rest ↦
      host_bind FullAccess (Result ResourceError (ResourceBracketResult Unit Unit)) Body
        (withBuffer FullAccess Unit Unit (8 : Int)
          (λ_. host_bind FullAccess Body Body
            (host_bind FullAccess Body Body (step cap) (λ_. loop cap rest))
            (λlast. host_pure FullAccess Body last)))
        (λanswer. match answer { Ok _ ↦ ok; Err _ ↦ no }) }

proc main (input : ProcessInput) (caps : ProgramCaps FullAccess) : HostIO FullAccess ExitCode visits [FS] =
  match caps { ProgramCaps.MkProgramCaps cap ↦
    match input { MkProcessInput arguments _ _ ↦
      host_bind FullAccess Body ExitCode (loop cap arguments)
        (λanswer. match answer {
          ResourceBodyOk _ ↦ host_pure FullAccess ExitCode (ExitCode.Failure (7 : UInt8));
          ResourceBodyErr _ ↦ host_pure FullAccess ExitCode (ExitCode.Failure (9 : UInt8)) }) } }
"#;
    let row = Row::new(source);
    row.agrees_for_each_count(&row.executable(), &[], [(7, ""); 4]);
}

/// The same with the step written out in the body. The read fails, or it succeeds when the
/// file is there; so each arm of the match on it runs once.
#[test]
fn a_loop_with_the_step_in_a_bracket_body() {
    let source = r#"program capabilities FS FullAccess

import Capability.Filesystem.Authority (readFile)
import Capability.Process.Exit (host_bind, host_fs, host_pure)
import Capability.System.Resource
  (withBuffer, ResourceBodyResult, ResourceBodyOk, ResourceBodyErr, ResourceBracketResult)

const Body : Type = ResourceBodyResult Unit Unit
const ok : HostIO FullAccess Body = host_pure FullAccess Body (ResourceBodyOk Unit Unit MkUnit)
const no : HostIO FullAccess Body = host_pure FullAccess Body (ResourceBodyErr Unit Unit MkUnit)

proc loop (cap : Cap FullAccess) (steps : List Bytes) : HostIO FullAccess Body visits [FS] =
  match steps {
    Nil ↦ ok;
    Cons _ rest ↦
      host_bind FullAccess (Result ResourceError (ResourceBracketResult Unit Unit)) Body
        (withBuffer FullAccess Unit Unit (8 : Int)
          (λ_. host_bind FullAccess Body Body
            (host_bind FullAccess Body Body
              (host_bind FullAccess (Result FileError Bytes) Body
                (host_fs FullAccess (Result FileError Bytes)
                  (readFile FullAccess cap (bytes_encode "missing.bin")))
                (λread. match read { Err _ ↦ ok; Ok _ ↦ no }))
              (λ_. loop cap rest))
            (λlast. host_pure FullAccess Body last)))
        (λanswer. match answer { Ok _ ↦ ok; Err _ ↦ no }) }

proc main (input : ProcessInput) (caps : ProgramCaps FullAccess) : HostIO FullAccess ExitCode visits [FS] =
  match caps { ProgramCaps.MkProgramCaps cap ↦
    match input { MkProcessInput arguments _ _ ↦
      host_bind FullAccess Body ExitCode (loop cap arguments)
        (λanswer. match answer {
          ResourceBodyOk _ ↦ host_pure FullAccess ExitCode (ExitCode.Failure (7 : UInt8));
          ResourceBodyErr _ ↦ host_pure FullAccess ExitCode (ExitCode.Failure (9 : UInt8)) }) } }
"#;
    let row = Row::new(source);
    let executable = row.executable();
    row.agrees_for_each_count(&executable, &[], [(7, ""); 4]);
    row.agrees_for_each_count(&executable, &["missing.bin"], [(7, ""); 4]);
}

/// A program that opens a file for each argument. `step` performs a read that fails, and
/// answers `answered`; `loop` holds the file `name` open while it runs `body`, and prints
/// "." once it has closed it.
fn a_loop_over_files(answered: &str, last: &str, body: &str) -> String {
    let head = COMMON
        .replace("Authority (FS)", "Authority (FS, readFile)")
        .replace("host_console)", "host_console, host_fs)");
    assert!(head.contains("readFile") && head.contains("host_fs"));
    format!(
        r#"{head}
const FileOut : Type = Result FileError Settled
proc step (cap : Cap FullAccess) : HostIO FullAccess Body visits [FS, Console] =
  host_bind FullAccess (Result FileError Bytes) Body
    (host_fs FullAccess (Result FileError Bytes) (readFile FullAccess cap (text "missing.bin")))
    (λread. match read {{ Err _ ↦ {answered}; Ok _ ↦ gives 1 }})
proc settle (o : FileOut) : HostIO FullAccess Body visits [FS, Console] =
  match o {{
    Ok b ↦ match b {{
      ResourceBracketOk v ↦ gives v;
      ResourceBracketBodyError v ↦ fails v;
      ResourceBracketReleaseError _ ↦ fails 50;
      ResourceBracketBodyAndReleaseError _ _ ↦ fails 60 }};
    Err _ ↦ fails 70 }}
fn both (a : Body) (b : Body) : Body =
  match a {{
    ResourceBodyOk x ↦ match b {{
      ResourceBodyOk y ↦ ResourceBodyOk Int Int (plus x y);
      ResourceBodyErr y ↦ ResourceBodyErr Int Int y }};
    ResourceBodyErr x ↦ ResourceBodyErr Int Int x }}
proc loop (cap : Cap FullAccess) (names : List Bytes) : HostIO FullAccess Body visits [FS, Console] =
  match names {{
    Nil ↦ {last};
    Cons name rest ↦
      host_bind FullAccess FileOut Body
        (withResource FullAccess Int Int cap name
          (ResourceOpenMode.ResourceWriteCreate CreatePolicy.CreateOrTruncate)
          (λ_. {body}))
        (λanswer. host_bind FullAccess Unit Body (say ".") (λ_. settle answer)) }}

proc main (input : ProcessInput) (caps : ProgramCaps FullAccess)
    : HostIO FullAccess ExitCode visits [FS, Console] =
  match caps {{ ProgramCaps.MkProgramCaps cap ↦
    match input {{ MkProcessInput arguments _ _ ↦
      host_bind FullAccess Body ExitCode (loop cap arguments)
        (λanswer. match answer {{
          ResourceBodyOk v ↦ exit v;
          ResourceBodyErr v ↦ exit (plus v (100 : Int)) }}) }} }}
"#
    )
}

/// The loop runs twice in the body of each file, so three names open seven files and at
/// most three at once.
///
/// MEASURED: how many descriptors the native program may have when it still ends as the
/// interpreter does, and when it does not. CLAIMED: each file is closed where its bracket
/// ends; one closed later, or never, needs a descriptor more. THE GAP: what a buffer's
/// release does is not seen here.
#[test]
fn a_file_is_closed_before_the_next_step_of_a_loop_that_runs_twice() {
    let source = a_loop_over_files(
        "gives 1",
        "gives 3",
        r#"host_bind FullAccess Body Body
            (host_bind FullAccess Body Body (step cap) (λ_. loop cap rest))
            (λlast. host_bind FullAccess Body Body (loop cap rest)
              (λagain. host_bind FullAccess Unit Body (say ">")
                (λ_. host_pure FullAccess Body (both last again))))"#,
    );
    let row = Row::new(&source);
    let names = ["aa", "bb", "cc"];
    let interpreted = row.interpret_with(&names, b"");
    let printed = ">.>.>.>.>.>.>.";
    assert_eq!(interpreted.status.code(), Some(24), "{interpreted:?}");
    assert_eq!(String::from_utf8_lossy(&interpreted.stdout), printed);

    let executable = row.executable();
    let limited = |descriptors| {
        let limit = libc::rlimit {
            rlim_cur: descriptors,
            rlim_max: descriptors,
        };
        let mut command = Command::new(&executable);
        command
            .args(names)
            .current_dir(row.root.path().join("native"))
            .stdin(Stdio::null());
        // SAFETY: the forked process alone gets the limit, through one
        // async-signal-safe call before exec.
        unsafe {
            command.pre_exec(move || {
                if libc::setrlimit(libc::RLIMIT_NOFILE, &limit) != 0 {
                    return Err(std::io::Error::last_os_error());
                }
                Ok(())
            });
        }
        command.output().unwrap()
    };
    // The standard streams, the folder that names are looked up in, and three files.
    let enough = limited(7);
    assert_eq!(enough.status.code(), Some(24), "{enough:?}");
    assert_eq!(String::from_utf8_lossy(&enough.stdout), printed);
    let short = limited(6);
    assert_eq!(
        short.status.code(),
        Some(170),
        "the third file cannot be opened: {short:?}"
    );
}

/// The body of each bracket ends in an error, which its caller gets after the file is
/// closed.
#[test]
fn a_loop_under_left_nested_binds_hands_an_error_on() {
    let source = a_loop_over_files(
        "fails 2",
        "fails 3",
        r#"host_bind FullAccess Body Body
            (host_bind FullAccess Body Body (step cap) (λ_. loop cap rest))
            (λlast. host_pure FullAccess Body last)"#,
    );
    let row = Row::new(&source);
    let runs = [(103, ""), (103, "."), (103, ".."), (103, "...")];
    row.agrees_for_each_count(&row.executable(), &[], runs);
}

/// Transition sentinel: it retires when a bracket's body may hold left-nested
/// binds whose inner step ends in a call. The binds are lowered as data there,
/// so they never reach the route this package repairs.
#[test]
fn a_call_under_left_nested_binds_in_a_bracket_body_is_refused() {
    Row::new(&format!(
        r#"{COMMON}
proc main (_input : ProcessInput) (caps : ProgramCaps FullAccess)
    : HostIO FullAccess ExitCode visits [FS, Console] =
  host_bind FullAccess Out ExitCode
    (buffer
      (host_bind FullAccess Int Body
        (host_bind FullAccess Out Int (buffer (gives (10 : Int)))
          (λo. ticks (Suc (Suc Zero)) (num o)))
        gives))
    (λo. exit (num o))
"#
    ))
    .refuses(12, "host_computation_as_data");
}
