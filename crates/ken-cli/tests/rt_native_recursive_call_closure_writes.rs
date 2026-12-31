//! LANG-NATIVE-RECURSIVE-CALL-CLOSURE-WRITES-LOST: an I/O closure that a
//! recursive function passes to its own call performs its writes in a native
//! program, as it does in the interpreter.
//!
//! In every row but `the_answer_of_the_recursive_call_is_used` and the one
//! without a closure, a recursive function takes `k : Int → HostIO FullAccess
//! ExitCode` and calls it. The defect showed when the function's own call came
//! first in a `host_bind` and passed a new closure for `k`: the native program
//! printed only what the outermost `k` wrote and exited with the right status,
//! so only standard output told the two lanes apart. The rows and positions
//! marked as controls never lost anything; they keep the repair from refusing a
//! program that was right.
//!
//! **Promise classes.** That both lanes agree is a durable invariant
//! (`spec/40-runtime/42-evaluation.md` §6.4). Each output and status is a
//! normative compatibility vector, read off the program.
//!
//! **MEASURED:** the status, standard output and standard error of both lanes,
//! without arguments and with one. **CLAIMED:** a closure passed at a recursive
//! call for a parameter that the function calls keeps its effects and their
//! order. **GAP:** seven ways to write a one-argument closure, in four
//! positions of the call; a closure of two arguments is refused for another
//! reason and has no row.

#![cfg(target_os = "linux")]

use std::path::Path;
use std::process::Command;

const PROFILE: &str = "tests/fixtures/rt_native_result_join_phase/profile.json";

const PRELUDE: &str = r#"program capabilities FS FullAccess, RootExecution Allow

import Capability.Console.Text (write)
import Capability.Process.Exit (host_bind, host_console, host_pure)

proc say (text : Bytes) (code : Int) : HostIO FullAccess ExitCode visits [FS, Console] =
  host_bind FullAccess (Result IOError Unit) ExitCode
    (host_console FullAccess (Result IOError Unit) (write ConsoleStream.Stdout text))
    (\w. host_pure FullAccess ExitCode (ExitCode.Failure (int_to_uint8_raw code)))
"#;

/// `go` over `fuel`, which calls `k` at zero and runs `step` otherwise. The
/// program calls it at two levels with a `k` that prints `end` and answers 4.
fn go(step: &str) -> String {
    format!(
        r#"
proc go (fuel : Nat) (n : Int) (k : Int → HostIO FullAccess ExitCode)
  : HostIO FullAccess ExitCode visits [FS, Console] =
  match fuel {{ Zero ↦ k (2 : Int); Suc smaller ↦ {step} }}
{}"#,
        main(
            r#"go (Suc (Suc Zero)) (bytes_length argv0) (\a. say (bytes_encode "end") (4 : Int))"#
        )
    )
}

fn main(body: &str) -> String {
    format!(
        r#"
proc main (input : ProcessInput) (_caps : ProgramCaps FullAccess)
  : HostIO FullAccess ExitCode visits [FS, Console] =
  match input {{
    MkProcessInput arguments _environment _cwd ↦ match arguments {{
      Nil ↦ host_pure FullAccess ExitCode ExitCode.Success;
      Cons argv0 _rest ↦ {body}
    }}
  }}
"#
    )
}

/// What the interpreter and the native program do: the status, standard output
/// and standard error without arguments and with one, or the native refusal.
fn lanes(program: &str) -> [String; 2] {
    // Under the workspace, so the program finds `catalog/packages` above it.
    let directory = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    let source = directory.path().join("program.ken");
    std::fs::write(&source, format!("{PRELUDE}{program}")).unwrap();
    let ken = |command: &str| {
        let mut ken = Command::new(env!("CARGO_BIN_EXE_ken"));
        ken.arg(command).arg(&source);
        ken
    };
    let run = |command: &dyn Fn() -> Command| {
        let runs = [&[][..], &["a"][..]].map(|arguments| {
            let output = command().args(arguments).output().unwrap();
            let status = output.status.code();
            let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
            answer(status, &stdout, &String::from_utf8_lossy(&output.stderr))
        });
        runs.join("; ")
    };
    let interpreted = run(&|| {
        let mut command = ken("run");
        command.arg("--");
        command
    });
    let built = ken("native-build")
        .arg(directory.path().join("artifact"))
        .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join(PROFILE))
        .output()
        .unwrap();
    let native = if built.status.success() {
        run(&|| Command::new(directory.path().join("artifact/ken-starter")))
    } else {
        format!("refused: {}", String::from_utf8_lossy(&built.stderr))
    };
    [interpreted, native]
}

fn answer(status: Option<i32>, stdout: &str, stderr: &str) -> String {
    format!("{status:?} {stdout:?} {stderr:?}")
}

/// Without arguments both lanes exit 0 and write nothing. With one, both exit
/// with `code` after writing `stdout`.
fn agreed(code: i32, stdout: &str) -> [String; 2] {
    let both = [answer(Some(0), "", ""), answer(Some(code), stdout, "")].join("; ");
    [both.clone(), both]
}

#[track_caller]
fn assert_lanes_agree(program: &str, code: i32, stdout: &str) {
    assert_eq!(lanes(program), agreed(code, stdout));
}

/// `go smaller n argument` in four positions. All four are measured before any
/// is compared, so one failure does not hide another. `helpers` are placed
/// before `go`, and `before` before its step's recursive call.
#[track_caller]
fn assert_every_position(
    (helpers, before, argument): (&str, &str, &str),
    first: &str,
    [tail, second]: [(i32, &str); 2],
) {
    let call = format!("go smaller n {argument}");
    let bind = format!(r"host_bind FullAccess ExitCode ExitCode ({call}) (\w. k (5 : Int))");
    let positions = [
        // The two positions that lost the writes.
        ("first in a bind", bind.clone(), (4, first)),
        (
            "first in a bind, in an arm",
            format!("match eq_int n (1 : Int) {{ True ↦ {bind}; False ↦ k n }}"),
            (4, first),
        ),
        // Controls.
        ("tail", call.clone(), tail),
        (
            "in a continuation",
            format!(r#"host_bind FullAccess ExitCode ExitCode (say (bytes_encode "p") n) (\w. {call})"#),
            second,
        ),
    ];
    let (measured, expected): (Vec<_>, Vec<_>) = positions
        .into_iter()
        .map(|(position, step, (code, stdout))| {
            let program = format!("{helpers}{}", go(&format!("{before}{step}")));
            (
                (position, lanes(&program)),
                (position, agreed(code, stdout)),
            )
        })
        .unzip();
    assert_eq!(measured, expected);
}

#[test]
fn a_lambda() {
    let argument = r#"(\a. say (bytes_encode "x") a)"#;
    assert_every_position(("", "", argument), "xxend", [(2, "x"), (2, "ppx")]);
}

#[test]
fn a_let_bound_lambda() {
    let before = r#"let f : Int → HostIO FullAccess ExitCode = \a. say (bytes_encode "x") a in "#;
    assert_every_position(("", before, "f"), "xxend", [(2, "x"), (2, "ppx")]);
}

#[test]
fn a_named_function() {
    let helpers = r#"
proc sayx (a : Int) : HostIO FullAccess ExitCode visits [FS, Console] = say (bytes_encode "x") a
"#;
    assert_every_position((helpers, "", "sayx"), "xxend", [(2, "x"), (2, "ppx")]);
}

#[test]
fn a_partial_application_over_the_outer_closure() {
    let helpers = r#"
proc wrap (j : Int → HostIO FullAccess ExitCode) (a : Int)
  : HostIO FullAccess ExitCode visits [FS, Console] =
  host_bind FullAccess ExitCode ExitCode (say (bytes_encode "w") a) (\q. j a)
"#;
    let row = (helpers, "", "(wrap k)");
    assert_every_position(row, "wwendwendend", [(4, "wwend"), (4, "ppwwend")]);
}

/// Control in every position: the closure only calls `k`.
#[test]
fn a_lambda_that_only_calls_the_outer_closure() {
    let row = ("", "", r"(\a. k a)");
    assert_every_position(row, "endendend", [(4, "end"), (4, "ppend")]);
}

/// Control in every position: the closure writes nothing.
#[test]
fn a_lambda_that_writes_nothing() {
    let argument = r"(\a. host_pure FullAccess ExitCode (ExitCode.Failure (int_to_uint8_raw a)))";
    assert_every_position(("", "", argument), "end", [(2, ""), (2, "pp")]);
}

/// Control in every position: the closure calls another recursive function.
#[test]
fn a_lambda_that_calls_another_recursive_function() {
    let helpers = r#"
proc rep (fuel : Nat) (a : Int) : HostIO FullAccess ExitCode visits [FS, Console] =
  match fuel { Zero ↦ say (bytes_encode "r") a;
    Suc m ↦ host_bind FullAccess ExitCode ExitCode (say (bytes_encode "r") a) (\w. rep m a) }
"#;
    let row = (helpers, "", r"(\a. rep smaller a)");
    assert_every_position(row, "rrrend", [(2, "r"), (2, "ppr")]);
}

/// Here `k` and `go` answer an `Int`, and the continuation adds to the
/// recursive call's answer. The native program trapped before writing anything.
#[test]
fn the_answer_of_the_recursive_call_is_used() {
    let procedures = r#"
proc sayi (text : Bytes) (n : Int) : HostIO FullAccess Int visits [FS, Console] =
  host_bind FullAccess (Result IOError Unit) Int
    (host_console FullAccess (Result IOError Unit) (write ConsoleStream.Stdout text))
    (\w. host_pure FullAccess Int (add_int n (1 : Int)))

proc go (fuel : Nat) (n : Int) (k : Int → HostIO FullAccess Int)
  : HostIO FullAccess Int visits [FS, Console] =
  match fuel { Zero ↦ k n;
    Suc m ↦ host_bind FullAccess Int Int
      (go m n (\a. sayi (bytes_encode "x") a)) (\v. k (add_int v (10 : Int))) }
"#;
    let body = r#"host_bind FullAccess Int ExitCode
        (go (Suc (Suc Zero)) (bytes_length argv0) (\a. sayi (bytes_encode "e") a))
        (\v. host_pure FullAccess ExitCode (ExitCode.Failure (int_to_uint8_raw v)))"#;
    assert_lanes_agree(&format!("{procedures}{}", main(body)), 24, "xxe");
}

/// `t1_say`: the continuation does not use `k` at all.
#[test]
fn a_new_closure_before_an_unrelated_write() {
    let step = r#"host_bind FullAccess ExitCode ExitCode
    (go smaller n (\a. say (bytes_encode "x") a)) (\w. say (bytes_encode "s") (5 : Int))"#;
    assert_lanes_agree(&go(step), 5, "xss");
}

/// `a_choose`: the closure's writes depend on its argument, and one arm calls
/// the `k` it closes over.
#[test]
fn a_new_closure_that_chooses_between_a_write_and_the_outer_closure() {
    let step = r#"host_bind FullAccess ExitCode ExitCode
    (go smaller n
      (\a. match eq_int a (2 : Int) { True ↦ say (bytes_encode "2") a; False ↦ k a }))
    (\w. k (5 : Int))"#;
    assert_lanes_agree(&go(step), 4, "2endend");
}

/// `a_deep`: the recursive call is first in a bind that is itself first.
#[test]
fn a_new_closure_under_two_binds() {
    let step = r#"host_bind FullAccess ExitCode ExitCode
    (host_bind FullAccess ExitCode ExitCode
      (go smaller n (\a. say (bytes_encode "x") a)) (\w. say (bytes_encode "m") (1 : Int)))
    (\w. k (5 : Int))"#;
    assert_lanes_agree(&go(step), 4, "xmxmend");
}

/// `a_mutual`: `inner` loses its own closure, and a second recursive function
/// calls it with another one.
#[test]
fn a_new_closure_in_a_recursive_function_called_by_another() {
    let inner = r#"
proc inner (fuel : Nat) (k : Int → HostIO FullAccess ExitCode)
  : HostIO FullAccess ExitCode visits [FS, Console] =
  match fuel { Zero ↦ k (3 : Int);
    Suc m ↦ host_bind FullAccess ExitCode ExitCode
      (inner m (\a. say (bytes_encode "i") a)) (\w. k (4 : Int)) }
"#;
    let step = r#"host_bind FullAccess ExitCode ExitCode
    (inner (Suc Zero) (\a. say (bytes_encode "x") a)) (\w. go smaller n k)"#;
    assert_lanes_agree(&format!("{inner}{}", go(step)), 4, "ixixend");
}

/// `t1_unch`, control: `k` is passed on as it is.
#[test]
fn an_unchanged_closure_parameter() {
    let step = "host_bind FullAccess ExitCode ExitCode (go smaller n k) (\\w. k (5 : Int))";
    assert_lanes_agree(&go(step), 4, "endendend");
}

/// `m_pass`, control: two functions of one recursive cycle pass `k` on to each
/// other as it is, and only the last step calls it. Its native build needs
/// RT-NATIVE-FUNCTION-PARAMETER-FORWARDED; the repair here must not refuse it.
#[test]
fn an_unchanged_closure_parameter_between_two_recursive_functions() {
    let procedures = r#"
proc ping (fuel : Nat) (k : Int → HostIO FullAccess ExitCode)
  : HostIO FullAccess ExitCode visits [FS, Console] =
  match fuel { Zero ↦ k (2 : Int); Suc m ↦ pong m k }

proc pong (fuel : Nat) (k : Int → HostIO FullAccess ExitCode)
  : HostIO FullAccess ExitCode visits [FS, Console] =
  match fuel { Zero ↦ k (3 : Int); Suc m ↦ ping m k }
"#;
    let body = r#"ping (Suc (Suc Zero)) (\a. say (bytes_encode "end") (4 : Int))"#;
    assert_lanes_agree(&format!("{procedures}{}", main(body)), 4, "end");
}

/// `t1_nok`, control: the same recursion without a closure.
#[test]
fn a_recursive_call_without_a_closure() {
    let program = format!(
        r#"
proc go (fuel : Nat) (n : Int) : HostIO FullAccess ExitCode visits [FS, Console] =
  match fuel {{ Zero ↦ say (bytes_encode "x") n;
    Suc smaller ↦ host_bind FullAccess ExitCode ExitCode
      (go smaller n) (\w. say (bytes_encode "s") (5 : Int)) }}
{}"#,
        main("go (Suc (Suc Zero)) (bytes_length argv0)")
    );
    assert_lanes_agree(&program, 5, "xss");
}
