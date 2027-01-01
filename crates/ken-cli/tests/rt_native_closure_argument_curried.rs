//! A recursive function can take a function of several arguments and pass itself
//! a new one at each call, and the program builds natively (`42 §3`).
//!
//! Native code has no word for a closure that waits for its next argument. The
//! call of such a parameter evaluates every argument first, then selects the
//! closure and applies all of them there, so only the answer leaves the select.
//! Every row compares the artifact with `ken run`: output and exit status.
//! Sources are inline; the catalog is read for the imports.

#![cfg(target_os = "linux")]

use std::path::Path;
use std::process::Command;

const PURE: &str = "\
program capabilities FS FullAccess
import Capability.Process.Exit (host_pure)
";

const PURE_START: &str = "
proc start (n : Int) (_second : Int) : HostIO FullAccess ExitCode visits [FS, Console] =
  host_pure FullAccess ExitCode (ExitCode.Failure (int_to_uint8_raw (answer n)))
";

/// `put` writes and goes on. `say` writes and exits.
const EFFECT: &str = "\
program capabilities FS FullAccess
import Capability.Console.Text (write)
import Capability.Process.Exit (host_bind, host_console, host_pure)
proc put (t : String) : HostIO FullAccess (Result IOError Unit) visits [Console] =
  host_console FullAccess (Result IOError Unit) (write ConsoleStream.Stdout (bytes_encode t))
proc say (t : String) (code : Int) : HostIO FullAccess ExitCode visits [Console] =
  host_bind FullAccess (Result IOError Unit) ExitCode (put t)
    (λ_. host_pure FullAccess ExitCode (ExitCode.Failure (int_to_uint8_raw code)))
";

/// `body` runs in a buffer bracket, so its effects have a response.
const RESPONSE: &str = "\
program capabilities FS FullAccess
import Capability.Process.Exit (host_bind, host_pure)
import Capability.System.Buffer (BufferHandle, thaw)
import Capability.System.Resource
  (ResourceBodyResult, ResourceBodyOk, ResourceBodyErr, ResourceBracketResult,
    ResourceBracketOk, withBuffer)
";

const RESPONSE_START: &str = "
proc start (first : Int) (second : Int) : HostIO FullAccess ExitCode visits [FS] =
  host_bind FullAccess (Result ResourceError (ResourceBracketResult Unit UInt8)) ExitCode
    (withBuffer FullAccess Unit UInt8 (16 : Int) (body first second))
    (λo. match o {
      Ok (ResourceBracketOk v) ↦ host_pure FullAccess ExitCode (ExitCode.Failure v);
      Ok _ ↦ host_pure FullAccess ExitCode (ExitCode.Failure (71 : UInt8));
      Err _ ↦ host_pure FullAccess ExitCode (ExitCode.Failure (72 : UInt8)) })
";

/// Runs `start` on the lengths of the two arguments.
const MAIN: &str = "
proc main (input : ProcessInput) (_caps : ProgramCaps FullAccess)
  : HostIO FullAccess ExitCode visits [FS, Console] =
  match input {
    MkProcessInput arguments _environment _cwd ↦ match arguments {
      Nil ↦ host_pure FullAccess ExitCode ExitCode.Success;
      Cons first later ↦ match later {
        Nil ↦ host_pure FullAccess ExitCode ExitCode.Success;
        Cons second _ ↦ start (bytes_length first) (bytes_length second)
      }
    }
  }
";

#[derive(Debug, PartialEq, Eq)]
enum End {
    Exit(i32),
    /// The interpreter names a zero divisor, or the artifact reports a trap.
    Fault,
}

struct Program {
    directory: tempfile::TempDir,
    built: Result<(), String>,
}

impl Program {
    fn new(source: &str) -> Self {
        // Under the workspace, so the program finds `catalog/packages` above it.
        let directory = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
        let path = directory.path().join("program.ken");
        std::fs::write(&path, source).unwrap();
        let output = Command::new(env!("CARGO_BIN_EXE_ken"))
            .arg("native-build")
            .arg(&path)
            .arg(directory.path().join("artifact"))
            .arg(
                Path::new(env!("CARGO_MANIFEST_DIR"))
                    .join("tests/fixtures/rt_native_result_join_phase/profile.json"),
            )
            .output()
            .unwrap();
        let built = match output.status.success() {
            true => Ok(()),
            false => Err(String::from_utf8_lossy(&output.stderr).into_owned()),
        };
        Self { directory, built }
    }

    fn interpreted(&self, first: &str) -> (String, End) {
        let mut command = Command::new(env!("CARGO_BIN_EXE_ken"));
        command
            .arg("run")
            .arg(self.directory.path().join("program.ken"))
            .arg("--");
        observe(
            command.args([first, "four"]),
            101,
            "div_int has zero divisor",
        )
    }

    fn native(&self, first: &str) -> (String, End) {
        let mut command = Command::new(self.directory.path().join("artifact/ken-starter"));
        observe(command.args([first, "four"]), 1, "ken native trap: ")
    }
}

fn observe(command: &mut Command, fault_status: i32, fault_text: &str) -> (String, End) {
    let output = command.output().unwrap();
    let stderr = String::from_utf8_lossy(&output.stderr);
    let end = match output.status.code() {
        Some(code) if code == fault_status && stderr.contains(fault_text) => End::Fault,
        Some(code) if stderr.is_empty() => End::Exit(code),
        _ => panic!("{}: {stderr}", output.status),
    };
    (String::from_utf8(output.stdout).unwrap(), end)
}

/// Both lanes, for each `(first argument, output, end)`.
#[track_caller]
fn assert_agrees(name: &str, source: &str, runs: &[(&str, &str, End)]) {
    let program = Program::new(source);
    for (first, stdout, end) in runs {
        let (output, reached) = program.interpreted(first);
        assert_eq!(
            (output.as_str(), &reached),
            (*stdout, end),
            "{name}, {first:?}: ken run"
        );
    }
    program
        .built
        .as_ref()
        .unwrap_or_else(|error| panic!("{name}: {error}"));
    for (first, stdout, end) in runs {
        let (output, reached) = program.native(first);
        assert_eq!(
            (output.as_str(), &reached),
            (*stdout, end),
            "{name}, {first:?}: native"
        );
    }
}

/// `ken run` runs the program, and the native build refuses it with `refusal`.
#[track_caller]
fn assert_refused(name: &str, source: &str, status: i32, refusal: &str) {
    let program = Program::new(source);
    assert_eq!(
        program.interpreted("x"),
        (String::new(), End::Exit(status)),
        "{name}: ken run"
    );
    let error = program.built.expect_err(name);
    assert!(error.contains(refusal), "{name}: {error}");
}

fn pure_program(declarations: &str) -> String {
    format!("{PURE}{declarations}{PURE_START}{MAIN}")
}

fn effect_program(declarations: &str) -> String {
    format!("{EFFECT}{declarations}{MAIN}")
}

/// Promise class: durable invariant; each status is a compatibility vector from
/// strict evaluation. MEASURED: programs whose parameter takes two or three
/// arguments and is replaced at each recursive call exit as `ken run` does. The
/// arguments differ, and one closure swaps two of them. CLAIMED: every argument
/// reaches the parameter it was written for, at every layer. THE GAP: `Int`
/// arguments, and one static function captured beside the parameter.
#[test]
fn a_parameter_of_several_arguments_that_changes_agrees() {
    for (name, status, declarations) in [
        (
            "two arguments",
            35,
            "fn go (fuel : Nat) (n : Int) (k : Int → Int → Int) : Int =
  match fuel { Zero ↦ k n (5 : Int); Suc s ↦ go s n (λa. λb. k (add_int a (1 : Int)) b) }
fn answer (n : Int) : Int = go (Suc (Suc Zero)) n (λa. λb. add_int (mul_int a (10 : Int)) b)",
        ),
        (
            "two arguments, beside a static function",
            35,
            "fn go (f : Int → Int) (fuel : Nat) (n : Int) (k : Int → Int → Int) : Int =
  match fuel { Zero ↦ k n (5 : Int); Suc s ↦ go f s n (λa. λb. k (f a) b) }
fn answer (n : Int) : Int =
  go (λm. add_int m (1 : Int)) (Suc (Suc Zero)) n (λa. λb. add_int (mul_int a (10 : Int)) b)",
        ),
        (
            "three arguments, two of them swapped",
            99,
            "fn go (fuel : Nat) (n : Int) (k : Int → Int → Int → Int) : Int =
  match fuel { Zero ↦ k n (2 : Int) (3 : Int);
    Suc s ↦ go s n (λa. λb. λc. k (add_int a (1 : Int)) c b) }
fn answer (n : Int) : Int =
  go (Suc (Suc Zero)) n
    (λa. λb. λc. add_int (mul_int (add_int (mul_int a (10 : Int)) b) (3 : Int)) c)",
        ),
        (
            "three arguments, beside a static function",
            103,
            "fn go (f : Int → Int) (fuel : Nat) (n : Int) (k : Int → Int → Int → Int) : Int =
  match fuel { Zero ↦ k n (2 : Int) (3 : Int); Suc s ↦ go f s n (λa. λb. λc. k (f a) c (f b)) }
fn answer (n : Int) : Int =
  go (λm. add_int m (1 : Int)) (Suc (Suc Zero)) n
    (λa. λb. λc. add_int (mul_int (add_int (mul_int a (10 : Int)) b) (3 : Int)) c)",
        ),
    ] {
        assert_agrees(
            name,
            &pure_program(declarations),
            &[("x", "", End::Exit(status))],
        );
    }
}

/// Promise class: durable invariant (`42 §2`, strict evaluation). MEASURED: the
/// first or the second argument divides by the first argument's length, no
/// closure reads it, and the selected closure writes. With length 0 both lanes
/// fault with no output; with length 1 both write. CLAIMED: every argument is
/// computed before the closure's own effects, whether it is read or not. THE
/// GAP: the faults are divisions, and no row says which of two comes first.
#[test]
fn every_argument_is_computed_before_the_closure_runs() {
    let divide = "fn divide (fuel : Nat) (n : Int) : Int =
  match fuel { Zero ↦ div_int (6 : Int) n; Suc s ↦ divide s n }
";
    for (name, call) in [
        ("second argument", "k (2 : Int) (divide (Suc Zero) n)"),
        ("first argument", "k (divide (Suc Zero) n) (2 : Int)"),
    ] {
        let source = effect_program(&format!(
            "{divide}proc go (fuel : Nat) (n : Int) (k : Int → Int → HostIO FullAccess ExitCode)
  : HostIO FullAccess ExitCode visits [Console] =
  match fuel {{ Zero ↦ {call};
    Suc s ↦ go s n (λa. λb. host_bind FullAccess (Result IOError Unit) ExitCode (put \"x\")
      (λ_. k (3 : Int) (4 : Int))) }}
proc start (n : Int) (_second : Int) : HostIO FullAccess ExitCode visits [FS, Console] =
  go (Suc (Suc Zero)) n (λa. λb. say \"end\" (7 : Int))
"
        ));
        let runs = [("", "", End::Fault), ("x", "xxend", End::Exit(7))];
        assert_agrees(name, &source, &runs);
    }
}

/// Promise class: durable invariant. An argument has no effect, so how often it
/// is computed, and where, shows only in cost. MEASURED: (1) an argument that is
/// itself the recursive call, 16 deep, exits as `ken run` does; computed twice,
/// the calls double at each level and the artifact fails. (2) Five applications
/// nested in their last arguments, over four closures, build and agree; emitted
/// inside each closure's arm, the arguments multiply by the closures at every
/// level and the function is too large to compile. CLAIMED: each argument is
/// computed once, and its code is emitted once, before the select. THE GAP: both
/// rows rest on limits far above the correct cost, not on a count.
#[test]
fn every_argument_is_computed_once_outside_the_select() {
    let peano = |n: usize| (0..n).fold("Zero".to_owned(), |n, _| format!("(Suc {n})"));
    let nested = (0..5).fold("(1 : Int)".to_owned(), |inner, _| format!("(k n {inner})"));
    for (name, status, declarations) in [
        (
            "an argument that is the recursive call",
            137,
            format!(
                "fn go (fuel : Nat) (n : Int) (k : Int → Int → Int) : Int =
  match fuel {{ Zero ↦ n;
    Suc s ↦ k (1 : Int) (go s n (λa. λb. k (add_int a (1 : Int)) b)) }}
fn answer (n : Int) : Int = go {} n (λa. λb. add_int a b)",
                peano(16)
            ),
        ),
        (
            "applications nested in their last arguments",
            31,
            format!(
                "fn go (fuel : Nat) (n : Int) (k : Int → Int → Int) : Int =
  match fuel {{ Zero ↦ k n {nested};
    Suc s ↦ match eq_int n (1 : Int) {{
      True ↦ go s (add_int n (1 : Int)) (λa. λb. k (add_int a (1 : Int)) b);
      False ↦ match eq_int n (2 : Int) {{
        True ↦ go s (add_int n (1 : Int)) (λa. λb. k a (add_int b (1 : Int)));
        False ↦ go s n (λa. λb. k b a) }} }} }}
fn answer (n : Int) : Int = go {} n (λa. λb. add_int a b)",
                peano(3)
            ),
        ),
    ] {
        assert_agrees(
            name,
            &pure_program(&declarations),
            &[("x", "", End::Exit(status))],
        );
    }
}

/// Promise class: durable invariant. MEASURED: closures passed at the recursive
/// call write, and the artifact writes what `ken run` writes, in that order, and
/// exits the same. CLAIMED: the effects of a closure of several arguments happen
/// when the select applies it, wherever the closure was written. THE GAP:
/// console output, and one buffer bracket whose write has a response.
#[test]
fn a_closure_of_several_arguments_performs_its_effects() {
    let go = |k: &str, call: &str, changed: &str| {
        format!(
            "proc go (fuel : Nat) (n : Int) (k : {k} → HostIO FullAccess ExitCode)
  : HostIO FullAccess ExitCode visits [Console] =
  match fuel {{ Zero ↦ {call}; Suc s ↦ go s n ({changed}) }}
proc start (n : Int) (_second : Int) : HostIO FullAccess ExitCode visits [FS, Console] =
  go (Suc (Suc Zero)) n "
        )
    };
    let bind = "host_bind FullAccess (Result IOError Unit) ExitCode (put \"x\")";
    for (name, stdout, status, declarations) in [
        (
            "writes, then calls on",
            "xxend",
            52,
            go(
                "Int → Int",
                "k n (2 : Int)",
                &format!("λa. λb. {bind} (λ_. k (add_int a b) (add_int b n))"),
            ) + "(λa. λb. say \"end\" (add_int (mul_int a (8 : Int)) b))",
        ),
        (
            "writes, then answers",
            "x",
            2,
            go(
                "Int → Int",
                "k n (2 : Int)",
                &format!("λa. λb. {bind} (λ_. host_pure FullAccess ExitCode (ExitCode.Failure (int_to_uint8_raw b)))"),
            ) + "(λa. λb. say \"end\" a)",
        ),
        (
            "three arguments",
            "xxend",
            29,
            go(
                "Int → Int → Int",
                "k n (2 : Int) (3 : Int)",
                &format!("λa. λb. λc. {bind} (λ_. k (add_int a c) c b)"),
            ) + "(λa. λb. λc. say \"end\" (add_int (mul_int a (4 : Int)) (add_int b c)))",
        ),
        (
            "chooses whether to write",
            "xend",
            2,
            go(
                "Int → Int",
                "k n (2 : Int)",
                &format!("λa. λb. match eq_int a (2 : Int) {{ True ↦ say \"end\" b; False ↦ {bind} (λ_. k (add_int a (1 : Int)) b) }}"),
            ) + "(λa. λb. say \"other\" a)",
        ),
        (
            "writes through another procedure",
            "midmidend",
            3,
            go(
                "Int → Int",
                "k n (2 : Int)",
                "λa. λb. host_bind FullAccess ExitCode ExitCode (say \"mid\" a) (λ_. k (add_int a (1 : Int)) b)",
            ) + "(λa. λb. say \"end\" a)",
        ),
    ] {
        let source = effect_program(&format!("{declarations}\n"));
        assert_agrees(name, &source, &[("x", stdout, End::Exit(status))]);
    }

    let body = "proc loop (buffer : BufferHandle) (fuel : Nat) (acc : Int)
    (k : Int → Int → HostIO FullAccess (ResourceBodyResult Unit UInt8))
  : HostIO FullAccess (ResourceBodyResult Unit UInt8) visits [FS] =
  match fuel {
    Zero ↦ host_bind FullAccess (Result ResourceError BufferSpan) (ResourceBodyResult Unit UInt8)
      (thaw FullAccess buffer (0 : Int) (bytes_encode \"ab\"))
      (λa. match a { Err _ ↦ k (90 : Int) (3 : Int); Ok _ ↦ k (add_int acc (1 : Int)) (3 : Int) });
    Suc s ↦ loop buffer s acc (λv. λi. loop buffer s (add_int v i) k)
  }
proc body (first : Int) (_second : Int) (buffer : BufferHandle)
  : HostIO FullAccess (ResourceBodyResult Unit UInt8) visits [FS] =
  loop buffer (Suc (Suc Zero)) first (λv. λi. host_pure FullAccess (ResourceBodyResult Unit UInt8)
    (ResourceBodyOk Unit UInt8 (int_to_uint8_raw (add_int (mul_int v (2 : Int)) i))))";
    let source = format!("{RESPONSE}{body}{RESPONSE_START}{MAIN}");
    assert_agrees(
        "runs the loop again in a bracket",
        &source,
        &[("x", "", End::Exit(31))],
    );
}

/// Promise class: durable refusal. A closure that computes before its second
/// argument arrives is not applied in one step: that would move this work after
/// the second argument. MEASURED: `ken run` runs the program and the native build
/// refuses it by the parameter's name. CLAIMED: it is not lowered as if it took
/// every argument at once. THE GAP: one shape.
#[test]
fn a_closure_that_does_not_take_every_argument_directly_is_refused() {
    assert_refused(
        "computes between two arguments",
        &pure_program(
            "fn go (fuel : Nat) (n : Int) (k : Int → Int → Int) : Int =
  match fuel { Zero ↦ k n (2 : Int);
    Suc s ↦ go s n (λa. match eq_int a (0 : Int) { True ↦ (λb. b); False ↦ (λb. k a b) }) }
fn answer (n : Int) : Int = go (Suc Zero) n (λa. λb. add_int (mul_int a (10 : Int)) b)",
        ),
        12,
        "parameter 2 of decl:native-program::go is applied to 2 arguments, \
         but a closure passed for it does not take them all directly",
    );
}

/// Promise class: durable parity. MEASURED: output and exit status against `ken
/// run` for three values. CLAIMED: a parameter that changes at each call may be
/// handed on with one of its two arguments. THE GAP: one shape; more are in
/// `rt_native_function_parameter_moved_or_partly_applied`.
#[test]
fn a_changing_parameter_given_one_of_its_two_arguments_agrees() {
    assert_agrees(
        "given one of its two arguments",
        &pure_program(
            "fn rep (left : Nat) (g : Int → Int) (x : Int) : Int =
  match left { Zero ↦ x; Suc m ↦ rep m g (g x) }
fn go (fuel : Nat) (n : Int) (k : Int → Int → Int) : Int =
  match fuel { Zero ↦ rep (Suc (Suc Zero)) (k n) (2 : Int);
    Suc s ↦ go s n (λa. λb. k (add_int a (1 : Int)) b) }
fn answer (n : Int) : Int = go (Suc (Suc Zero)) n (λa. λb. add_int a b)",
        ),
        &[
            ("", "", End::Exit(6)),
            ("x", "", End::Exit(8)),
            ("xxx", "", End::Exit(12)),
        ],
    );
}
