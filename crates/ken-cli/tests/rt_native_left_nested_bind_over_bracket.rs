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
//! - the two refusal rows: transition sentinels. Each names the event that
//!   retires it.
//!
//! MEASURED: one build and one run per row; the exit status carries the value
//! that reached the last step.
//! CLAIMED: the outer step runs once, after the inner one, with its value and
//! with the variables it was written with.
//! THE GAP: the order against the release is not visible here;
//! `rt_native_nested_outcome_order` observes it. No program was found in which
//! `k1` or `k2` holds a release whose acquire is outside it, nor one that
//! reaches a route that would drop the outer step, so that guard and the three
//! refusals for them have no row.
#![cfg(all(target_os = "linux", target_env = "gnu"))]

use std::fs;
use std::io::Write;
use std::path::Path;
use std::process::{Command, Output, Stdio};

const PROFILE: &str = r#"{"runtime":{"invocation_epochs":18446744073709551615},"call_events":{"event_generations":18446744073709551615,"live_pending_slots":256},"invocation":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536},"persistent":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536}}"#;

const COMMON: &str = r#"program capabilities FS AFull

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

proc pure (n : Int) : HostIO AFull Int visits [FS, Console] = host_pure AFull Int n
proc exit (n : Int) : HostIO AFull ExitCode visits [FS, Console] = host_pure AFull ExitCode (code n)
proc gives (n : Int) : HostIO AFull Body visits [FS, Console] =
  host_pure AFull Body (ResourceBodyOk Int Int n)
proc fails (n : Int) : HostIO AFull Body visits [FS, Console] =
  host_pure AFull Body (ResourceBodyErr Int Int n)
proc buffer (body : HostIO AFull Body) : HostIO AFull Out visits [FS, Console] =
  withBuffer AFull Int Int (8 : Int) (λ_. body)
proc say (s : String) : HostIO AFull Unit visits [Console] =
  host_bind AFull (Result IOError Unit) Unit
    (host_console AFull (Result IOError Unit) (write ConsoleStream.Stdout (text s)))
    (λ_. host_pure AFull Unit MkUnit)
proc ticks (n : Nat) (v : Int) : HostIO AFull Int visits [FS, Console] =
  match n {
    Zero ↦ host_pure AFull Int v;
    Suc m ↦ host_bind AFull Unit Int (say "t") (λ_. ticks m (plus v (1 : Int))) }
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
        let ken = Path::new(env!("CARGO_BIN_EXE_ken"));
        self.run(ken, &["run", "../main.ken"], "interpreted", stdin)
    }

    fn build(&self) -> Output {
        let ken = Path::new(env!("CARGO_BIN_EXE_ken"));
        self.run(ken, &["native-build", "main.ken", "build", "profile.json"], "", b"")
    }

    fn agrees(&self, stdin: &[u8], status: i32, stdout: &str) {
        let interpreted = self.interpret(stdin);
        assert_eq!(interpreted.status.code(), Some(status), "{interpreted:?}");
        assert_eq!(String::from_utf8_lossy(&interpreted.stdout), stdout);

        let built = self.build();
        assert_eq!(built.status.code(), Some(0), "{built:?}");
        let executable = String::from_utf8(built.stdout).unwrap();
        let native = self.run(&self.root.path().join(executable.trim()), &[], "native", stdin);
        assert_eq!(native.status.code(), Some(status), "{native:?}");
        assert_eq!(String::from_utf8_lossy(&native.stdout), stdout);
        assert_eq!(native.stderr, interpreted.stderr);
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
proc main (_input : ProcessInput) (caps : ProgramCaps AFull)
    : HostIO AFull ExitCode visits [FS, Console] =
  host_bind AFull Out ExitCode
    (host_bind AFull Out Out (withBuffer AFull Int Int ({size}) (λ_. {body}))
      (λo. match o {{
        Ok (ResourceBracketOk v) ↦
          host_pure AFull Out (Ok ResourceError Settled (ResourceBracketOk Int Int (plus v (1 : Int))));
        Ok settled ↦ host_pure AFull Out (Ok ResourceError Settled settled);
        Err e ↦ host_pure AFull Out (Err ResourceError Settled e) }}))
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
proc settled (action : HostIO AFull Out) : HostIO AFull Int visits [FS, Console] =
  host_bind AFull Out Int action (λo. pure (num o))
proc main (_input : ProcessInput) (caps : ProgramCaps AFull)
    : HostIO AFull ExitCode visits [FS, Console] =
  host_bind AFull Int ExitCode (settled (buffer (gives (10 : Int)))) exit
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
proc size_of (cap : Cap AFull) (size : Int) : HostIO AFull Int visits [FS, Console] =
  host_bind AFull FileOut Int
    (withResource AFull Int Int cap (text "out")
      (ResourceOpenMode.ResourceWriteCreate CreatePolicy.CreateNew) (λ_. gives size))
    (λo. match o {
      Ok (ResourceBracketOk v) ↦ pure v;
      Ok _ ↦ pure (4 : Int);
      Err _ ↦ pure (5 : Int) })
proc main (_input : ProcessInput) (caps : ProgramCaps AFull)
    : HostIO AFull ExitCode visits [FS, Console] =
  match caps { ProgramCaps.MkProgramCaps cap ↦
    host_bind AFull Int ExitCode (size_of cap (10 : Int)) exit }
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
proc prints (s : String) (n : Int) : HostIO AFull Body visits [FS, Console] =
  host_bind AFull Unit Body (say s) (λ_. gives n)
proc main (_input : ProcessInput) (caps : ProgramCaps AFull)
    : HostIO AFull ExitCode visits [FS, Console] =
  host_bind AFull Out ExitCode
    (host_bind AFull Out Out (buffer (prints "a" (1 : Int))) (λ_. buffer (prints "b" (2 : Int))))
    (λo. host_bind AFull Unit ExitCode (say "end") (λ_. exit (num o)))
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
proc main (_input : ProcessInput) (caps : ProgramCaps AFull)
    : HostIO AFull ExitCode visits [FS, Console] =
  host_bind AFull Out ExitCode
    (host_bind AFull Int Out
      (host_bind AFull Out Int (buffer (gives (1 : Int))) (λo. pure (plus (num o) (1 : Int))))
      (λn. host_bind AFull Unit Out (say "m") (λ_. buffer (gives (plus n (4 : Int))))))
    (λo. host_bind AFull Unit ExitCode (say "end") (λ_. exit (num o)))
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
proc main (_input : ProcessInput) (caps : ProgramCaps AFull)
    : HostIO AFull ExitCode visits [FS, Console] =
  host_bind AFull Int ExitCode
    (host_bind AFull Out Int (buffer (gives (1 : Int)))
      (λo. host_bind AFull Out Int (buffer (gives (plus (1 : Int) (num o))))
        (λp. ticks (Suc (Suc Zero)) (num p))))
    (λz. host_bind AFull Unit ExitCode (say "end") (λ_. exit z))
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
proc main (_input : ProcessInput) (caps : ProgramCaps AFull)
    : HostIO AFull ExitCode visits [FS, Console] =
  host_bind AFull Int ExitCode
    (host_bind AFull Out Int (buffer (gives ({first} : Int)))
      (λo. match eq_int (num o) (1 : Int) {{
        True ↦ ticks (Suc (Suc Zero)) (num o);
        False ↦ host_bind AFull Out Int (buffer (gives (plus (1 : Int) (num o))))
          (λp. pure (num p)) }}))
    (λz. host_bind AFull Unit ExitCode (say "end") (λ_. exit z))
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
proc main (_input : ProcessInput) (caps : ProgramCaps AFull)
    : HostIO AFull ExitCode visits [FS, Console] =
  host_bind AFull Int ExitCode
    (host_bind AFull Out Int (buffer (gives ({first} : Int)))
      (λo. host_bind AFull Out Int (buffer (gives (plus (1 : Int) (num o))))
        (λp. match eq_int (num o) (1 : Int) {{
          True ↦ pure (num p);
          False ↦ ticks (Suc (Suc Zero)) (num p) }})))
    (λz. host_bind AFull Unit ExitCode (say "end") (λ_. exit z))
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
proc main (_input : ProcessInput) (caps : ProgramCaps AFull)
    : HostIO AFull ExitCode visits [FS, Console] =
  host_bind AFull (Result IOError ReadResult) ExitCode
    (host_console AFull (Result IOError ReadResult) (read ConsoleStream.Stdin (64 : Int)))
    (λr. match r {{
      Err _ ↦ exit (90 : Int);
      Ok chunk ↦ match chunk {{
        ReadResult.Eof ↦ exit (91 : Int);
        ReadResult.Chunk k ↦
          host_bind AFull Int ExitCode
            (host_bind AFull Int Int
              (host_bind AFull Out Int (buffer (gives (10 : Int)))
                (λo. pure (plus (num o) (bytes_length k))))
              (λn. pure (plus n (mul_int (10 : Int) (bytes_length k)))))
            (λn. host_bind AFull Unit ExitCode (say "end") (λ_. exit (plus n (1 : Int)))) }} }})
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
proc main (_input : ProcessInput) (caps : ProgramCaps AFull)
    : HostIO AFull ExitCode visits [FS, Console] =
  host_bind AFull Int ExitCode
    (host_bind AFull ({answer}) Int
      (host_bind AFull Out ({answer}) (buffer (gives (3 : Int)))
        (λo. host_pure AFull ({answer}) ({value})))
      (λy. host_bind AFull Out Int (buffer (gives (add_int ({used}) (1 : Int))))
        (λp. pure (add_int (num p) ({used})))))
    (λz. host_bind AFull Unit ExitCode (say "end") (λ_. exit z))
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
proc main (_input : ProcessInput) (caps : ProgramCaps AFull)
    : HostIO AFull ExitCode visits [FS, Console] =
  host_bind AFull Int ExitCode
    (host_bind AFull (Option Int) Int
      (host_bind AFull Out (Option Int) (buffer (gives (3 : Int)))
        (λo. host_pure AFull (Option Int) (Some Int (num o))))
      (λy. match y {
        None ↦ pure (0 : Int);
        Some v ↦ host_bind AFull Out Int (buffer (gives (add_int v (1 : Int))))
          (λp. pure (add_int (num p) v)) }))
    (λz. host_bind AFull Unit ExitCode (say "end") (λ_. exit z))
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
proc go (n : Nat) (v : Int) : HostIO AFull Int visits [FS, Console] =
  match n {
    Zero ↦ host_pure AFull Int v;
    Suc m ↦
      host_bind AFull Two Int
        (host_bind AFull Out Two (buffer (gives v))
          (λo. host_pure AFull Two (MkTwo (num o) (1 : Int))))
        (λy. host_bind AFull Out Int (buffer (gives (sum2 y)))
          (λp. host_bind AFull Unit Int (say "s")
            (λ_. go m (add_int (num p) (sum2 y))))) }
proc main (_input : ProcessInput) (caps : ProgramCaps AFull)
    : HostIO AFull ExitCode visits [FS, Console] =
  host_bind AFull Int ExitCode (go (Suc (Suc (Suc Zero))) (1 : Int))
    (λz. host_bind AFull Unit ExitCode (say "end") (λ_. exit z))
"#,
        22,
        "sssend",
    );
}

/// Transition sentinel for RT-NATIVE-BRACKET-BODY-LEFT-NESTED-BRANCH: its
/// repair turns this row red. The left-nested binds are the bracket's body.
#[test]
fn a_loop_with_left_nested_binds_in_a_bracket_body_is_refused() {
    let source = r#"program capabilities FS AFull

import Capability.Filesystem.Authority (readFile)
import Capability.Process.Exit (host_bind, host_fs, host_pure)
import Capability.System.Resource
  (withBuffer, ResourceBodyResult, ResourceBodyOk, ResourceBodyErr, ResourceBracketResult)

const Body : Type = ResourceBodyResult Unit Unit
const ok : HostIO AFull Body = host_pure AFull Body (ResourceBodyOk Unit Unit MkUnit)
const no : HostIO AFull Body = host_pure AFull Body (ResourceBodyErr Unit Unit MkUnit)

proc step (cap : Cap AFull) : HostIO AFull Body visits [FS] =
  host_bind AFull (Result FileError Bytes) Body
    (host_fs AFull (Result FileError Bytes) (readFile AFull cap (bytes_encode "missing.bin")))
    (λread. match read { Err _ ↦ ok; Ok _ ↦ no })

proc loop (cap : Cap AFull) (steps : List Bytes) : HostIO AFull Body visits [FS] =
  match steps {
    Nil ↦ ok;
    Cons _ rest ↦
      host_bind AFull (Result ResourceError (ResourceBracketResult Unit Unit)) Body
        (withBuffer AFull Unit Unit (8 : Int)
          (λ_. host_bind AFull Body Body
            (host_bind AFull Body Body (step cap) (λ_. loop cap rest))
            (λlast. host_pure AFull Body last)))
        (λanswer. match answer { Ok _ ↦ ok; Err _ ↦ no }) }

proc main (input : ProcessInput) (caps : ProgramCaps AFull) : HostIO AFull ExitCode visits [FS] =
  match caps { ProgramCaps.MkProgramCaps cap ↦
    match input { MkProcessInput arguments _ _ ↦
      host_bind AFull Body ExitCode (loop cap arguments)
        (λanswer. match answer {
          ResourceBodyOk _ ↦ host_pure AFull ExitCode (ExitCode.Failure (7 : UInt8));
          ResourceBodyErr _ ↦ host_pure AFull ExitCode (ExitCode.Failure (9 : UInt8)) }) } }
"#;
    Row::new(source).refuses(7, "BracketReturnClause");
}

/// Transition sentinel: it retires when a bracket's body may hold left-nested
/// binds whose inner step ends in a call. The binds are lowered as data there,
/// so they never reach the route this package repairs.
#[test]
fn a_call_under_left_nested_binds_in_a_bracket_body_is_refused() {
    Row::new(&format!(
        r#"{COMMON}
proc main (_input : ProcessInput) (caps : ProgramCaps AFull)
    : HostIO AFull ExitCode visits [FS, Console] =
  host_bind AFull Out ExitCode
    (buffer
      (host_bind AFull Int Body
        (host_bind AFull Out Int (buffer (gives (10 : Int)))
          (λo. ticks (Suc (Suc Zero)) (num o)))
        gives))
    (λo. exit (num o))
"#
    ))
    .refuses(12, "performed_call_scrutinee_not_direct");
}
