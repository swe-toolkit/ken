//! LANG-NATIVE-KEPT-LET-BESIDE-BRACKET: a `let` that native preparation keeps
//! builds beside a resource bracket.
//!
//! Each program is one loop over its arguments that opens a buffer per level.
//! It binds a value and uses it inside the bracket or after it, so the
//! bracket's continuation captures the bound value and needs a static source
//! for it. Preparation keeps a `let` whose value is a call of an unknown
//! function, or can fault (`spec/40-runtime/42-evaluation.md` §2).
//!
//! **Promise classes.** The parity rows are durable invariants: exit status and
//! output agree with `ken run` at every depth tried. The expected output of
//! each row is a normative compatibility vector, read off the program. The
//! refusal row is a transition sentinel: native lowering that can call a
//! function held in a boundary word retires it.
//!
//! **MEASURED:** status and output of both lanes at the listed argument counts.
//! **CLAIMED:** the captured value is the one the `let` bound, whatever call or
//! primitive made it. **GAP:** the rows do not observe which slot was read.
//! `a_second_kept_value` would show two swapped ones, and the planner unit row
//! `bracket_let_sources_a_kept_value_at_its_own_slot` pins the
//! coordinate.

#![cfg(target_os = "linux")]

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const PROFILE: &str = "tests/fixtures/rt_native_result_join_phase/profile.json";

const PRELUDE: &str = r#"program capabilities FS FullAccess
import Capability.Process.Exit (host_bind, host_fs, host_console, host_pure)
import Capability.Console.Text (write)
import Capability.System.Resource
  (withBuffer, ResourceBodyResult, ResourceBodyOk, ResourceBracketResult, ResourceBracketOk,
    ResourceBracketBodyError, ResourceBracketReleaseError, ResourceBracketBodyAndReleaseError)

const Buf : Type = ResourceBodyResult Unit Bytes

fn cat (a : Bytes) (b : Bytes) : Bytes = bytes_concat a b

fn lit (a : String) : Bytes = bytes_encode a

fn units (xs : List Bytes) : List Unit =
  match xs { Nil ↦ Nil Unit; Cons _ rest ↦ Cons Unit MkUnit (units rest) }

fn unbuf (r : Result ResourceError (ResourceBracketResult Unit Bytes)) : Bytes =
  match r {
    Ok (ResourceBracketOk b) ↦ b;
    Ok (ResourceBracketBodyError _) ↦ lit "E";
    Ok (ResourceBracketReleaseError _) ↦ lit "R";
    Ok (ResourceBracketBodyAndReleaseError _ _) ↦ lit "B";
    Err _ ↦ lit "X"
  }

fn flat (bs : List Bytes) : Bytes = match bs { Nil ↦ lit "."; Cons b t ↦ cat b (flat t) }
"#;

/// One loop: `run xs a f` takes a function, and `main` passes it `function`.
struct Program {
    function_type: &'static str,
    function: &'static str,
    last: &'static str,
    step: String,
}

const APPEND: &str = r#"(λx. cat x (lit "f"))"#;

/// Keeps its argument's meaning but divides, so a call of it can fault: it
/// does at three octets.
const DIVIDES: &str = r#"(λx. match eq_int (div_int (4 : Int) (sub_int (bytes_length x) (3 : Int))) (0 : Int) { True ↦ cat x (lit "z"); False ↦ cat x (lit "f") })"#;

fn bracket(body: &str, answer: &str) -> String {
    format!(
        "host_bind FullAccess (Result ResourceError (ResourceBracketResult Unit Bytes)) Bytes
        (withBuffer FullAccess Unit Bytes (8 : Int)
          (λh. host_bind FullAccess Bytes Buf ({body}) (λv. host_pure FullAccess Buf (ResourceBodyOk Unit Bytes v))))
        (λr. host_pure FullAccess Bytes ({answer}))"
    )
}

/// `body` runs inside the bracket.
fn inside(body: &str) -> Program {
    Program {
        function_type: "Bytes → Bytes",
        function: APPEND,
        last: "a",
        step: bracket(body, "unbuf r"),
    }
}

/// `binding` comes before the bracket, and `answer` uses it after.
fn after(binding: &str, answer: &str) -> Program {
    Program {
        step: format!("{binding} in {}", bracket("run rest (cat a a) f", answer)),
        ..inside("")
    }
}

/// Write `value`, then do `next`.
fn then(value: &str, next: &str) -> String {
    format!(
        "host_bind FullAccess (Result IOError Unit) Bytes (host_console FullAccess (Result IOError Unit) (write ConsoleStream.Stdout ({value}))) (λ_. {next})"
    )
}

impl Program {
    fn source(&self) -> String {
        let Self {
            function_type,
            function,
            last,
            step,
        } = self;
        format!(
            r#"{PRELUDE}
proc run (xs : List Unit) (a : Bytes) (f : {function_type}) : HostIO FullAccess Bytes visits [FS, Console] =
  match xs {{
    Nil ↦ host_pure FullAccess Bytes ({last});
    Cons _ rest ↦ {step}
  }}

proc main (input : ProcessInput) (_caps : ProgramCaps FullAccess) : HostIO FullAccess ExitCode visits [FS, Console] =
  match input {{
    MkProcessInput arguments _ _ ↦
      match arguments {{
        Nil ↦ host_pure FullAccess ExitCode (ExitCode.Failure (99 : UInt8));
        Cons left rest ↦
          host_bind FullAccess Bytes ExitCode (run (units rest) left {function})
            (λout. host_bind FullAccess (Result IOError Unit) ExitCode
              (host_console FullAccess (Result IOError Unit) (write ConsoleStream.Stdout (cat out (lit "!\n"))))
              (λ_. host_pure FullAccess ExitCode (ExitCode.Failure (7 : UInt8))))
      }}
  }}
"#
        )
    }

    fn build(&self) -> (Built, Output) {
        // Under the workspace, so the program finds `catalog/packages` above it.
        let directory = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
        let source = directory.path().join("program.ken");
        std::fs::write(&source, self.source()).unwrap();
        let output = Command::new(env!("CARGO_BIN_EXE_ken"))
            .arg("native-build")
            .arg(&source)
            .arg(directory.path().join("artifact"))
            .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join(PROFILE))
            .output()
            .unwrap();
        (Built { directory, source }, output)
    }

    #[track_caller]
    fn built(&self) -> Built {
        let (built, output) = self.build();
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(output.status.success(), "native build: {stderr}");
        built
    }

    /// Both lanes exit 7 with the same output at each argument count, and
    /// print `expected` at two arguments, which is one level.
    #[track_caller]
    fn agrees(&self, counts: &[usize], expected: &str) {
        let built = self.built();
        for &count in [2].iter().chain(counts) {
            let interpreted = built.interpreter(count);
            let native = built.native(count);
            assert_eq!(
                interpreted.status.code(),
                Some(7),
                "{count}: {interpreted:?}"
            );
            assert_eq!(native.status.code(), Some(7), "{count}: {native:?}");
            assert_eq!(native.stdout, interpreted.stdout, "{count} arguments");
            if count == 2 {
                assert_eq!(
                    String::from_utf8_lossy(&native.stdout),
                    format!("{expected}!\n")
                );
            }
        }
    }
}

struct Built {
    directory: tempfile::TempDir,
    source: PathBuf,
}

impl Built {
    fn interpreter(&self, count: usize) -> Output {
        Command::new(env!("CARGO_BIN_EXE_ken"))
            .arg("run")
            .arg(&self.source)
            .arg("--")
            .args(vec!["a"; count])
            .output()
            .unwrap()
    }

    fn native(&self, count: usize) -> Output {
        Command::new(self.directory.path().join("artifact/ken-starter"))
            .args(vec!["a"; count])
            .output()
            .unwrap()
    }
}

#[test]
fn a_result_used_twice_inside() {
    inside("let b : Bytes = f a in run rest (cat b b) f").agrees(&[1, 4], "afaf");
}

#[test]
fn a_result_that_selects_a_branch_inside() {
    inside(
        "let b : Bytes = f a in match eq_int (bytes_length b) (3 : Int) {
          True ↦ run rest b f; False ↦ run rest (cat a b) f }",
    )
    .agrees(&[1, 4], "aaf");
}

#[test]
fn a_result_written_and_then_passed_on() {
    let step = format!("let b : Bytes = f a in {}", then("b", "run rest b f"));
    inside(&step).agrees(&[1, 4], "afaf");
}

#[test]
fn a_result_bound_by_the_host_monad() {
    let step = format!(
        "host_bind FullAccess Bytes Bytes (host_pure FullAccess Bytes (f a)) (λb. {})",
        then("b", "run rest b f")
    );
    inside(&step).agrees(&[1, 4], "afaf");
}

#[test]
fn a_result_used_once_after_a_write() {
    let step = format!(
        "let b : Bytes = f a in {}",
        then("lit \"o\"", "run rest b f")
    );
    inside(&step).agrees(&[1, 4], "oaf");
}

#[test]
fn a_result_bound_before_and_used_after() {
    after("let v : Bytes = f a", "cat (unbuf r) v").agrees(&[1, 4], "aaaf");
}

/// The bound value is a branch: one arm calls, the other is a literal.
#[test]
fn a_branch_with_a_call_and_a_literal() {
    inside(
        "let b : Bytes = match eq_int (bytes_length a) (1 : Int) { True ↦ f a; False ↦ lit \"z\" }
         in run rest (cat b b) f",
    )
    .agrees(&[1, 4], "afaf");
}

/// One arm builds a constructor around the call.
#[test]
fn a_branch_with_a_call_inside_a_constructor() {
    inside(
        "let t : List Bytes = match eq_int (bytes_length a) (1 : Int) {
           True ↦ Cons Bytes (f a) (Nil Bytes); False ↦ Nil Bytes }
         in run rest (cat (flat t) (flat t)) f",
    )
    .agrees(&[1, 4], "af.af.");
}

const QUOTIENT: &str = "let n : Int = div_int (8 : Int) (bytes_length a)";

/// The loop calls its function at the end: one that it only passes on is
/// refused for a reason of its own.
fn calls_at_the_end(program: Program) -> Program {
    Program {
        last: "f a",
        ..program
    }
}

#[test]
fn a_primitive_that_can_fault_inside() {
    let next = "run rest (match eq_int n (8 : Int) { True ↦ cat a a; False ↦ a }) f";
    calls_at_the_end(inside(&format!("{QUOTIENT} in {next}"))).agrees(&[1, 4], "aaf");
}

#[test]
fn a_primitive_that_can_fault_used_after() {
    let answer = "match eq_int n (8 : Int) { True ↦ cat (unbuf r) a; False ↦ unbuf r }";
    calls_at_the_end(after(QUOTIENT, answer)).agrees(&[1, 4], "aafa");
}

/// The next level may fault, so preparation settles what runs before it. The
/// next level is itself a host computation: it is performed where it stands, and
/// must not become the value of a `let`. No `let` is written here.
#[test]
fn a_primitive_that_can_fault_in_the_argument_of_the_next_level() {
    let next = "run rest (match eq_int (div_int (8 : Int) (bytes_length a)) (8 : Int) {
          True ↦ cat a a; False ↦ a }) f";
    calls_at_the_end(inside(next)).agrees(&[1, 4], "aaf");
}

#[test]
fn a_primitive_that_can_fault_and_is_never_read() {
    let body = format!("{QUOTIENT} in run rest (cat a a) f");
    calls_at_the_end(inside(&body)).agrees(&[1, 4], "aaf");
}

/// The `let` stands around the bind, not in its first half.
#[test]
fn a_primitive_that_can_fault_around_the_whole_body() {
    let program = inside("run rest (match eq_int n (8 : Int) { True ↦ cat a a; False ↦ a }) f");
    let step = program.step.replacen("(λh. ", &format!("(λh. {QUOTIENT} in "), 1);
    assert_ne!(step, program.step);
    calls_at_the_end(Program { step, ..program }).agrees(&[1, 4], "aaf");
}

/// Control: this quotient cannot fault, so nothing is kept.
#[test]
fn a_primitive_with_a_known_divisor() {
    let next = "run rest (match eq_int (div_int (bytes_length a) (2 : Int)) (0 : Int) {
          True ↦ cat a a; False ↦ a }) f";
    calls_at_the_end(inside(next)).agrees(&[1, 4], "aaf");
}

/// Two kept values in one body: swapped slots would swap the output.
#[test]
fn a_second_kept_value() {
    inside("let b : Bytes = f a in let c : Bytes = f (cat b b) in run rest (cat (cat c b) c) f")
        .agrees(&[1, 3], "afaffafafaff");
}

/// The call faults at the third level. Both lanes stop there, after the two
/// writes that come before it. They report a fault with different statuses.
#[test]
fn a_call_that_faults_stops_where_the_interpreter_does() {
    let step = format!(
        "let b : Bytes = f a in {}",
        then("lit \"o\"", "run rest b f")
    );
    let program = Program {
        function: DIVIDES,
        ..inside(&step)
    };
    program.agrees(&[1, 3], "oaf");
    let built = program.built();
    for output in [built.interpreter(4), built.native(4)] {
        assert_eq!(String::from_utf8_lossy(&output.stdout), "oo", "{output:?}");
        assert!(!matches!(output.status.code(), Some(0 | 7)), "{output:?}");
    }
}

/// A function one call longer at each level, that uses its result repeatedly.
/// Copying the call in place of binding it triples the work at each level.
const LONGER: &str = "(λx. let c : Bytes = f x in match eq_int (bytes_length c) (3 : Int) {
  True ↦ c;
  False ↦ match eq_int (bytes_length c) (4 : Int) { True ↦ a; False ↦ c } })";

/// Control: the bracket captures no kept value here, so this row also builds
/// without the repair. It fails if the repeated call is copied again.
#[test]
fn a_repeated_call_inside_a_bracket() {
    let program = calls_at_the_end(inside(&format!("run rest a {LONGER}")));
    program.agrees(&[1, 8, 19], "af");
}

/// The same loop with a kept value that the bracket captures.
#[test]
fn a_repeated_call_beside_a_captured_result() {
    let step = format!(
        "let b : Bytes = f a in {}",
        then("b", &then("b", &format!("run rest a {LONGER}")))
    );
    inside(&step).agrees(&[1, 8, 19], "afafa");
}

/// The planner cannot see that a call returns a function, so lowering refuses
/// it by name. The result is bound because the call can fault.
#[test]
fn a_kept_function_result_refuses() {
    let program = Program {
        function_type: "Bytes → Bytes → Bytes",
        function: "(λx. match eq_int (div_int (8 : Int) (bytes_length x)) (8 : Int) {
          True ↦ λy. cat y x; False ↦ λy. cat x y })",
        ..inside("let g : Bytes → Bytes = f a in run rest (cat (g a) (g (lit \"k\"))) f")
    };
    let (_, output) = program.build();
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(1), "{stderr}");
    assert!(stderr.contains("Call: callee is not a closure"), "{stderr}");
}
