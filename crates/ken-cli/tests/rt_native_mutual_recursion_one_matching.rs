//! RT-NATIVE-MUTUAL-RECURSION-ONE-ORIENTED-MEMBER: two procedures that call
//! each other build natively, and do what `ken run` does, whether one or both of
//! them match on the answer of a host operation.
#![cfg(all(target_os = "linux", target_env = "gnu"))]

use std::path::{Path, PathBuf};
use std::process::Command;

const PRELUDE: &str = r#"program capabilities FS FullAccess, RootExecution Allow

import Capability.Console.Text (write)

import Capability.Process.Exit (host_bind, host_console, host_pure)

import Capability.System.Buffer (BufferHandle, thaw)

import Capability.System.Resource
  (ResourceBodyResult, ResourceBodyOk, ResourceBracketResult, ResourceBracketOk, withBuffer)

fn count (xs : List Bytes) : Nat = match xs { Nil ↦ Zero; Cons _x r ↦ Suc (count r) }

fn empty (xs : List Bytes) : Bool = match xs { Nil ↦ True; Cons _x _r ↦ False }

proc end (code : UInt8) : HostIO FullAccess (ResourceBodyResult Unit UInt8) visits [FS, Console] =
  host_pure FullAccess (ResourceBodyResult Unit UInt8) (ResourceBodyOk Unit UInt8 code)
"#;

const MAIN: &str = r#"
proc main (input : ProcessInput) (_caps : ProgramCaps FullAccess)
    : HostIO FullAccess ExitCode visits [FS, Console] =
  match input { MkProcessInput arguments _ _ ↦
    host_bind FullAccess (Result ResourceError (ResourceBracketResult Unit UInt8)) ExitCode
      (withBuffer FullAccess Unit UInt8 (16 : Int)
        (λbuffer. ping buffer (empty arguments) (Suc (Suc (count arguments))) (7 : UInt8)))
      (λanswer. match answer {
        Ok (ResourceBracketOk v) ↦ host_pure FullAccess ExitCode (ExitCode.Failure v);
        Ok _ ↦ host_pure FullAccess ExitCode (ExitCode.Failure (71 : UInt8));
        Err _ ↦ host_pure FullAccess ExitCode (ExitCode.Failure (72 : UInt8))
      })
  }
"#;

/// Writes `mark` and goes on with `next`.
fn writes(mark: &str, next: &str) -> String {
    format!(
        "host_bind FullAccess (Result IOError Unit) (ResourceBodyResult Unit UInt8)
    (host_console FullAccess (Result IOError Unit)
      (write ConsoleStream.Stdout (bytes_encode \"{mark}\")))
    (λ_. {next})"
    )
}

/// Matches on the answer of a host operation: writes `mark` and goes on with
/// `next`, or takes `failed`, which these programs never do.
fn matches(mark: &str, next: &str, failed: &str) -> String {
    format!(
        "host_bind FullAccess (Result ResourceError BufferSpan) (ResourceBodyResult Unit UInt8)
    (thaw FullAccess buffer (2 : Int) (bytes_encode \"hello\"))
    (λanswer. match answer {{ Ok _ ↦ {}; Err _ ↦ {failed} }})",
        writes(mark, next)
    )
}

/// `step` while there is fuel; it knows the rest as `m`.
fn fueled(step: &str) -> String {
    format!("match n {{ Zero ↦ end acc; Suc m ↦ {step} }}")
}

/// One run: how many arguments, the exit code and the output of `ken run`.
type Row<'a> = (usize, i32, &'a str);

/// Builds the program of `ping` and `pong` and compares each run with `ken run`.
#[track_caller]
fn agrees(ping: &str, pong: &str, rows: &[Row]) {
    let [ping, pong] = [("ping", ping), ("pong", pong)].map(|(name, body)| {
        format!(
            "proc {name} (buffer : BufferHandle) (flag : Bool) (n : Nat) (acc : UInt8)
    : HostIO FullAccess (ResourceBodyResult Unit UInt8) visits [FS, Console] =\n  {body}\n"
        )
    });
    // Under the workspace, so the program finds `catalog/packages` above it.
    let work = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    let program = work.path().join("program.ken");
    std::fs::write(&program, format!("{PRELUDE}\n{ping}\n{pong}{MAIN}")).unwrap();
    let profile: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/rt_native_result_join_phase/profile.json");
    let ken = env!("CARGO_BIN_EXE_ken");
    let artifact = work.path().join("artifact");
    let built = Command::new(ken)
        .arg("native-build")
        .args([&program, &artifact, &profile])
        .output()
        .unwrap();
    let errors = String::from_utf8_lossy(&built.stderr);
    assert!(built.status.success(), "native-build: {errors}");
    for (arguments, code, written) in rows {
        let run = |command: &mut Command| {
            let output = command.args(vec!["x"; *arguments]).output().unwrap();
            let written = String::from_utf8(output.stdout).unwrap();
            (output.status.code(), written)
        };
        let expected = (Some(*code), written.to_string());
        let mut interpreter = Command::new(ken);
        interpreter.arg("run").arg(&program).arg("--");
        assert_eq!(
            run(&mut interpreter),
            expected,
            "ken run, {arguments} arguments"
        );
        let native = run(&mut Command::new(artifact.join("ken-starter")));
        assert_eq!(native, expected, "native, {arguments} arguments");
    }
}

const PING_AGAIN: &str = "ping buffer flag m (50 : UInt8)";
const PONG_AGAIN: &str = "pong buffer flag m (40 : UInt8)";

// Durable invariant.
// MEASURED: that each program builds, and exit code and output of `ken run` and
// of the native program for two and for three rounds of the recursion. CLAIMED:
// which members of a recursion group match on a host answer does not decide
// whether the group builds. THE GAP: groups of two members, and one operation
// whose answer is matched on. `planning::plan_extraction_tests` in `ken-runtime`
// holds the other side, a callee outside the group.

#[test]
fn only_the_first_matches_an_answer() {
    agrees(
        &fueled(&matches("P", PONG_AGAIN, "end acc")),
        &fueled(&writes("q", PING_AGAIN)),
        &[(0, 50, "Pq"), (1, 40, "PqP")],
    );
}

/// The first matches one answer in each arm of a choice, and turns the choice.
#[test]
fn only_the_first_matches_an_answer_in_each_arm() {
    let arm = |mark, flag, acc| {
        let next = format!("pong buffer {flag} m ({acc} : UInt8)");
        fueled(&matches(mark, &next, "end acc"))
    };
    agrees(
        &format!(
            "match flag {{ True ↦ {}; False ↦ {} }}",
            arm("P", "False", 40),
            arm("p", "True", 60)
        ),
        &fueled(&writes("q", PING_AGAIN)),
        &[(0, 50, "Pq"), (1, 40, "pqP"), (2, 50, "pqPq")],
    );
}

/// The second makes no host call. It chooses, and may call the first.
#[test]
fn the_second_only_chooses() {
    agrees(
        &fueled(&matches("P", PONG_AGAIN, "end acc")),
        "match flag { True ↦ end acc; False ↦ ping buffer flag n (50 : UInt8) }",
        &[(0, 40, "P"), (1, 50, "PPP")],
    );
}

/// Control: built before.
#[test]
fn both_match_an_answer() {
    agrees(
        &fueled(&matches("P", PONG_AGAIN, "end acc")),
        &fueled(&matches("q", PING_AGAIN, "end acc")),
        &[(0, 50, "Pq"), (1, 40, "PqP")],
    );
}

/// Control: built before, because the first also calls itself.
#[test]
fn the_first_also_calls_itself() {
    let itself = "ping buffer flag m (8 : UInt8)";
    agrees(
        &fueled(&matches("P", PONG_AGAIN, itself)),
        &fueled(&writes("q", PING_AGAIN)),
        &[(0, 50, "Pq"), (1, 40, "PqP")],
    );
}
