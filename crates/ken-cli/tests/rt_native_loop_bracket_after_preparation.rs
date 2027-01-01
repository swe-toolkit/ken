//! RT-NATIVE-LOOP-BRACKET-AFTER-PREPARATION: a program that prepares a few
//! things and then serves in a loop, with a bracket on every turn.
//!
//! Promise class: durable invariant. The interpreter is the oracle for a native
//! program (`spec/40-runtime/45-native-backend.md` section 4). MEASURED: stdout,
//! stderr and exit status of the linked program and of the interpreter, for
//! every run named in a row. Every expected value is stated here. CLAIMED: such
//! a program builds, whatever the turn does in the bracket, before it and after
//! it, and each step takes place once and in its order. THE GAP: a buffer's
//! release cannot be seen from outside, so the order of release is not pinned
//! here.
//!
//! Three groups of rows were refused, for two reasons, and a third fault stood
//! behind them:
//! - **`bracket_*`** (N0001): the loop's function has a pending record for the
//!   steps before the loop, and a bracket on which nobody waits was not allowed
//!   to settle in such a function.
//! - **`answer_*` and `frozen_*`** (N0004): after a call the pending record was
//!   copied up before the call's answer was read, and the check of the finished
//!   code cannot rule out that the copy reaches the answer.
//!   (`frozen_*`: RT-NATIVE-FREEZE-WRITE-THEN-RECURSION.)
//! - **All three groups**, once built, would trap when the waiting bind takes the
//!   loop's answer. A loop answers with a bare value, and the function that ran
//!   after the last step handed it on without the `Ret` that its caller asks for.
//!
//! The rows `neighbour_*` leave out one part each, or are programs of the same
//! kind that always built and were right.

#![cfg(all(target_os = "linux", target_env = "gnu"))]

use std::path::Path;
use std::process::{Command, Stdio};

const PROFILE: &str = include_str!("fixtures/rt_native_result_join_phase/profile.json");

/// One run: its arguments, and the stdout and exit status it must give.
type Run<'a> = (&'a [&'a str], &'a str, i32);

/// Builds `source` with the `ken` binary and hands each lane's command to
/// `check`.
fn in_both_lanes(source: &str, mut check: impl FnMut(&str, Command)) {
    // Inside the package, so that the catalog is found.
    let directory = tempfile::tempdir_in(env!("CARGO_MANIFEST_DIR")).expect("program directory");
    let path = directory.path().join("program.ken");
    let profile = directory.path().join("profile.json");
    let artifact = directory.path().join("native");
    std::fs::write(&path, source).expect("write the program");
    std::fs::write(&profile, PROFILE).expect("write the profile");
    std::fs::create_dir(&artifact).expect("artifact directory");
    let ken = Path::new(env!("CARGO_BIN_EXE_ken"));
    let mut interpreter = Command::new(ken);
    interpreter.arg("run").arg(&path).arg("--");
    check("ken run", interpreter);
    let built = Command::new(ken)
        .arg("native-build")
        .args([&path, &artifact, &profile])
        .env_remove("RUST_MIN_STACK")
        .output()
        .expect("ken runs");
    assert!(
        built.status.success(),
        "native-build: {}",
        String::from_utf8_lossy(&built.stderr)
    );
    check("native", Command::new(artifact.join("ken-starter")));
}

fn assert_runs(source: &str, runs: &[Run<'_>]) {
    in_both_lanes(source, |lane, command| {
        for (arguments, stdout, status) in runs {
            let mut run = Command::new(command.get_program());
            let done = run
                .args(command.get_args())
                .args(*arguments)
                .stdin(Stdio::null())
                .output()
                .expect("the program runs");
            assert_eq!(
                (
                    String::from_utf8_lossy(&done.stdout).as_ref(),
                    String::from_utf8_lossy(&done.stderr).as_ref(),
                    done.status.code()
                ),
                (*stdout, "", Some(*status)),
                "{lane}, {arguments:?}"
            );
        }
    });
}

/// The first step cannot write, and the program stops with 4.
fn assert_stops_at_the_first_step(source: &str) {
    in_both_lanes(source, |lane, mut command| {
        let full = std::fs::OpenOptions::new()
            .write(true)
            .open("/dev/full")
            .expect("a full device");
        let done = command
            .stdin(Stdio::null())
            .stdout(full)
            .output()
            .expect("the program runs");
        assert_eq!(done.status.code(), Some(4), "{lane}: {done:?}");
    });
}

const PRELUDE: &str = r#"program capabilities FS FullAccess, RootExecution Allow

import Capability.Console.Text (write)

import Capability.Process.Exit (host_bind, host_console, host_pure)

import Capability.System.Resource
  (ResourceBodyErr, ResourceBodyOk, ResourceBodyResult, ResourceBracketOk, ResourceBracketResult, withBuffer)

const Body : Type = ResourceBodyResult Unit Unit

const Outcome : Type = Result ResourceError (ResourceBracketResult Unit Unit)

const Said : Type = Result IOError Unit

proc say (text : String) : HostIO FullAccess Said visits [Console] =
  host_console FullAccess Said (write ConsoleStream.Stdout (bytes_encode text))

const passed : HostIO FullAccess Body = host_pure FullAccess Body (ResourceBodyOk Unit Unit MkUnit)

const failed : HostIO FullAccess Body = host_pure FullAccess Body (ResourceBodyErr Unit Unit MkUnit)

fn stop (code : UInt8) : HostIO FullAccess ExitCode = host_pure FullAccess ExitCode (ExitCode.Failure code)

proc said_body (text : String) (next : HostIO FullAccess Body) : HostIO FullAccess Body visits [Console] =
  host_bind FullAccess Said Body (say text) (λ_. next)

proc given
      (input : ProcessInput) (none : HostIO FullAccess Body) (some : HostIO FullAccess Body)
    : HostIO FullAccess Body
    visits [FS, Console] =
  match input { MkProcessInput args _ _ ↦ match args { Nil ↦ none; Cons _ _ ↦ some } }
"#;

/// A bracket around `body`, and then `next`, which may read the outcome `seen`.
fn bracket(body: &str, next: &str) -> String {
    format!(
        "host_bind FullAccess Outcome ExitCode (withBuffer FullAccess Unit Unit (8 : Int) (λ_. {body})) \
         (λseen. {next})"
    )
}

/// Says `text`, and then goes on with `next`.
fn say(text: &str, next: &str) -> String {
    format!("host_bind FullAccess Said ExitCode (say \"{text}\") (λ_. {next})")
}

/// Says `text`, stops with `code` if that failed, and goes on with `next`.
fn say_or_stop(text: &str, code: u8, next: &str) -> String {
    format!(
        "host_bind FullAccess Said ExitCode (say \"{text}\") \
         (λdone. match done {{ Err _ ↦ stop ({code} : UInt8); Ok _ ↦ {next} }})"
    )
}

const AGAIN: &str = "turns rest input";
const LOOP: &str = "turns (Suc (Suc (Suc Zero))) input";
const RUN: &str = "run input";
const PREPARED: &str = "one\\ntwo\\nthree\\n";

/// Three steps before `next`, of which the first can stop the program.
fn prepare(next: &str) -> String {
    say_or_stop("one\\n", 4, &say("two\\n", &say("three\\n", next)))
}

/// A bind that waits for the whole of `answer`.
fn wait_for(answer: &str) -> String {
    format!("host_bind FullAccess ExitCode ExitCode ({answer}) (λcode. host_pure FullAccess ExitCode code)")
}

/// `turns` takes `turn` three times, `run` is `prepared` and `main` is `whole`.
fn program(turn: &str, prepared: &str, whole: &str) -> String {
    format!(
        "{PRELUDE}
proc turns (left : Nat) (input : ProcessInput) : HostIO FullAccess ExitCode visits [FS, Console] =
  match left {{
    Zero ↦ host_pure FullAccess ExitCode ExitCode.Success;
    Suc rest ↦ {turn}
  }}

proc run (input : ProcessInput) : HostIO FullAccess ExitCode visits [FS, Console] =
  {prepared}

proc main (input : ProcessInput) (_caps : ProgramCaps FullAccess)
    : HostIO FullAccess ExitCode visits [FS, Console] =
  {whole}
"
    )
}

/// `turn`, prepared and waited for: the shape that was refused.
fn served(turn: &str) -> String {
    program(turn, &prepare(LOOP), &wait_for(RUN))
}

/// The stdout of the preparation and then `rest`.
fn after_preparation(rest: &str) -> String {
    PREPARED.replace("\\n", "\n") + rest
}

/// The same outcome without an argument and with one.
fn assert_always(source: &str, stdout: &str) {
    assert_runs(source, &[(&[], stdout, 0), (&["a"], stdout, 0)]);
}

fn quiet_turn() -> String {
    bracket("passed", AGAIN)
}

/// Writes in the bracket and after it, as a server does.
fn serving_turn() -> String {
    bracket("said_body \"b\" passed", &say("w\\n", AGAIN))
}

#[test]
fn bracket_with_nothing_in_it() {
    let source = served(&quiet_turn());
    assert_always(&source, &after_preparation(""));
    assert_stops_at_the_first_step(&source);
}

#[test]
fn bracket_with_a_write_in_it_and_an_early_stop() {
    let turn = bracket(
        "given input (said_body \"b\" passed) (said_body \"f\" failed)",
        &format!(
            "match seen {{ Ok (ResourceBracketOk _) ↦ {AGAIN}; Ok _ ↦ {}; Err _ ↦ stop (8 : UInt8) }}",
            say("bad\\n", "stop (7 : UInt8)")
        ),
    );
    assert_runs(
        &served(&turn),
        &[
            (&[], &after_preparation("bbb"), 0),
            (&["a"], &after_preparation("fbad\n"), 7),
        ],
    );
}

#[test]
fn bracket_with_a_write_after_it() {
    let turn = bracket("passed", &say("w\\n", AGAIN));
    assert_always(&served(&turn), &after_preparation("w\nw\nw\n"));
}

#[test]
fn bracket_with_a_write_before_it() {
    let turn = say("t", &quiet_turn());
    assert_always(&served(&turn), &after_preparation("ttt"));
}

#[test]
fn bracket_after_steps_that_can_all_stop() {
    let steps = say_or_stop(
        "one\\n",
        4,
        &say_or_stop("two\\n", 5, &say_or_stop("three\\n", 6, LOOP)),
    );
    let source = program(&quiet_turn(), &steps, &wait_for(RUN));
    assert_always(&source, &after_preparation(""));
    assert_stops_at_the_first_step(&source);
}

#[test]
fn answer_with_writes_in_the_bracket_and_after_it() {
    let turn = bracket(
        "said_body \"b\" (given input passed failed)",
        &format!(
            "match seen {{ Ok (ResourceBracketOk _) ↦ {}; Ok _ ↦ {}; Err _ ↦ stop (8 : UInt8) }}",
            say("w\\n", AGAIN),
            say("bad\\n", "stop (7 : UInt8)")
        ),
    );
    assert_runs(
        &served(&turn),
        &[
            (&[], &after_preparation("bw\nbw\nbw\n"), 0),
            (&["a"], &after_preparation("bbad\n"), 7),
        ],
    );
}

#[test]
fn answer_with_a_bracket_in_the_bracket() {
    let inner = "host_bind FullAccess Outcome Body \
                 (withBuffer FullAccess Unit Unit (8 : Int) (λ_. said_body \"i\" passed)) \
                 (λ_. said_body \"o\" passed)";
    let turn = bracket(inner, &say("w\\n", AGAIN));
    assert_always(&served(&turn), &after_preparation("iow\niow\niow\n"));
}

#[test]
fn answer_with_a_write_after_the_loop() {
    let whole = format!(
        "host_bind FullAccess ExitCode ExitCode ({RUN}) (λcode. {})",
        say("end\\n", "host_pure FullAccess ExitCode code")
    );
    assert_always(
        &program(&serving_turn(), &prepare(LOOP), &whole),
        &after_preparation("bw\nbw\nbw\nend\n"),
    );
}

#[test]
fn answer_of_two_loops_in_turn() {
    let turn = bracket("said_body \"b\" passed", AGAIN);
    let both = format!(
        "host_bind FullAccess ExitCode ExitCode ({LOOP}) (λ_. {})",
        say("again\\n", LOOP)
    );
    assert_always(
        &program(&turn, &prepare(&both), &wait_for(RUN)),
        &after_preparation("bbbagain\nbbb"),
    );
}

#[test]
fn answer_inside_an_outer_bracket() {
    let whole = bracket(
        &format!("host_bind FullAccess ExitCode Body ({RUN}) (λ_. said_body \"z\" passed)"),
        "host_pure FullAccess ExitCode ExitCode.Success",
    );
    assert_always(
        &program(&serving_turn(), &prepare(LOOP), &whole),
        &after_preparation("bw\nbw\nbw\nz"),
    );
}

/// No bracket at all: the loop only writes.
#[test]
fn answer_of_a_loop_that_only_writes() {
    assert_always(
        &served(&say("t\\n", AGAIN)),
        &after_preparation("t\nt\nt\n"),
    );
}

#[test]
fn neighbour_after_two_steps() {
    let steps = say_or_stop("one\\n", 4, &say("two\\n", LOOP));
    assert_always(
        &program(&quiet_turn(), &steps, &wait_for(RUN)),
        "one\ntwo\n",
    );
}

#[test]
fn neighbour_that_only_writes_after_two_steps() {
    let steps = say_or_stop("one\\n", 4, &say("two\\n", LOOP));
    assert_always(
        &program(&say("t\\n", AGAIN), &steps, &wait_for(RUN)),
        "one\ntwo\nt\nt\nt\n",
    );
}

#[test]
fn neighbour_after_steps_that_cannot_stop() {
    let steps = say("one\\n", &say("two\\n", &say("three\\n", LOOP)));
    assert_always(
        &program(&quiet_turn(), &steps, &wait_for(RUN)),
        &after_preparation(""),
    );
}

#[test]
fn neighbour_with_one_bracket_and_no_loop() {
    let once = bracket("passed", "host_pure FullAccess ExitCode ExitCode.Success");
    assert_always(
        &program(&quiet_turn(), &prepare(&once), &wait_for(RUN)),
        &after_preparation(""),
    );
}

#[test]
fn neighbour_prepared_by_a_function_of_its_own() {
    let ready = "host_bind FullAccess Said ExitCode ready \
                 (λdone. match done { Err _ ↦ stop (4 : UInt8); Ok _ ↦ turns (Suc (Suc (Suc Zero))) input })";
    let source = program(&quiet_turn(), ready, &wait_for(RUN)).replace(
        "\nproc turns ",
        "
proc ready : HostIO FullAccess Said visits [Console] =
  host_bind FullAccess Said Said (say \"one\\n\")
    (λdone.
      match done {
        Err bad ↦ host_pure FullAccess Said (Err IOError Unit bad);
        Ok _ ↦ host_bind FullAccess Said Said (say \"two\\n\") (λ_. say \"three\\n\")
      })

proc turns ",
    );
    assert_always(&source, &after_preparation(""));
}

#[test]
fn neighbour_that_nothing_waits_for() {
    assert_always(
        &program(&quiet_turn(), &prepare(LOOP), RUN),
        &after_preparation(""),
    );
}

#[test]
fn neighbour_that_serves_without_preparation() {
    assert_always(
        &program(&serving_turn(), LOOP, &wait_for(RUN)),
        "bw\nbw\nbw\n",
    );
}

#[test]
fn neighbour_that_serves_after_one_step() {
    assert_always(
        &program(
            &serving_turn(),
            &say_or_stop("one\\n", 4, LOOP),
            &wait_for(RUN),
        ),
        "one\nbw\nbw\nbw\n",
    );
}

#[test]
fn neighbour_that_serves_and_nothing_waits_for() {
    assert_always(
        &program(&serving_turn(), &prepare(LOOP), RUN),
        &after_preparation("bw\nbw\nbw\n"),
    );
}

/// A server that listens on a free loopback port and opens an accept bracket on
/// each turn. Nobody connects, so it stops with 31 when its turns are used up.
#[test]
fn neighbour_server_that_accepts_on_each_turn() {
    let source = include_str!("fixtures/rt_native_loop_bracket_after_preparation/server.ken");
    assert_runs(source, &[(&[], "", 31)]);
}

/// Octets are taken out of a buffer, one more step takes place, and then a
/// recursive function writes the arguments. `taken` is what follows `freeze`.
fn frozen(taken: &str, turn: &str) -> String {
    format!(
        r#"program capabilities FS FullAccess

import Capability.Console.Text (write)

import Capability.Process.Exit (host_bind, host_console, host_pure)

import Capability.System.Buffer (BufferHandle, freeze, thaw)

import Capability.System.Resource
  (ResourceBodyErr, ResourceBodyOk, ResourceBodyResult, ResourceBracketOk, ResourceBracketResult, withBuffer)

const Body : Type = ResourceBodyResult Unit UInt8

const Said : Type = Result IOError Unit

const Octets : Type = Result ResourceError Bytes

const lost : HostIO FullAccess Body = host_pure FullAccess Body (ResourceBodyErr Unit UInt8 MkUnit)

proc put (octets : Bytes) : HostIO FullAccess Said visits [Console] =
  host_console FullAccess Said (write ConsoleStream.Stdout octets)

proc spin (words : List Bytes) : HostIO FullAccess Body visits [Console] =
  match words {{
    Nil ↦ host_pure FullAccess Body (ResourceBodyOk Unit UInt8 (7 : UInt8));
    Cons word rest ↦ {turn}
  }}

proc body (words : List Bytes) (buffer : BufferHandle) : HostIO FullAccess Body visits [FS, Console] =
  host_bind FullAccess (Result ResourceError BufferSpan) Body
    (thaw FullAccess buffer (0 : Int) b"ab")
    (λstaged.
      match staged {{
        Err _ ↦ lost;
        Ok span ↦ host_bind FullAccess Octets Body (freeze FullAccess buffer span) (λfrozen. {taken})
      }})

proc main (input : ProcessInput) (_caps : ProgramCaps FullAccess)
    : HostIO FullAccess ExitCode visits [FS, Console] =
  match input {{
    MkProcessInput words _ _ ↦
      host_bind FullAccess (Result ResourceError (ResourceBracketResult Unit UInt8)) ExitCode
        (withBuffer FullAccess Unit UInt8 (64 : Int) (body words))
        (λclosed.
          match closed {{
            Ok (ResourceBracketOk code) ↦ host_pure FullAccess ExitCode (ExitCode.Failure code);
            Ok _ ↦ host_pure FullAccess ExitCode (ExitCode.Failure (71 : UInt8));
            Err _ ↦ host_pure FullAccess ExitCode (ExitCode.Failure (72 : UInt8))
          }})
  }}
"#
    )
}

const SPIN_ALOUD: &str = "host_bind FullAccess Said Body (put word) (λ_. spin rest)";
const PUT_THEN_SPIN: &str = "host_bind FullAccess Said Body (put b\"p\") (λ_. spin words)";

fn if_taken(next: &str) -> String {
    format!("match frozen {{ Err _ ↦ lost; Ok octets ↦ {next} }}")
}

fn assert_frozen(source: &str, alone: &str, with_two: &str) {
    assert_runs(source, &[(&[], alone, 7), (&["x", "yz"], with_two, 7)]);
}

#[test]
fn frozen_then_a_write_and_a_loop() {
    assert_frozen(&frozen(&if_taken(PUT_THEN_SPIN), SPIN_ALOUD), "p", "pxyz");
}

#[test]
fn frozen_octets_are_written_before_the_loop() {
    let next = "host_bind FullAccess Said Body (put octets) (λ_. spin words)";
    assert_frozen(&frozen(&if_taken(next), SPIN_ALOUD), "ab", "abxyz");
}

#[test]
fn frozen_twice_before_the_loop() {
    let next = "host_bind FullAccess Octets Body (freeze FullAccess buffer span) (λ_. spin words)";
    assert_frozen(&frozen(&if_taken(next), SPIN_ALOUD), "", "xyz");
}

#[test]
fn frozen_before_a_loop_that_writes_nothing() {
    assert_frozen(&frozen(&if_taken(PUT_THEN_SPIN), "spin rest"), "p", "p");
}

#[test]
fn frozen_and_not_looked_at() {
    assert_frozen(&frozen(PUT_THEN_SPIN, SPIN_ALOUD), "p", "pxyz");
}

/// Reads a file in pieces of four octets through one buffer, writes each piece
/// with a mark after it, and calls the reading function again.
#[test]
fn neighbour_that_reads_a_file_in_pieces() {
    let source = include_str!("fixtures/rt_native_loop_bracket_after_preparation/pieces.ken");
    in_both_lanes(source, |lane, command| {
        for (input, stdout) in [("abcdefghij", "abcd|efgh|ij|"), ("abcd", "abcd|"), ("", "")] {
            let directory = tempfile::tempdir().expect("isolated directory");
            std::fs::write(directory.path().join("input"), input).expect("write the input");
            let done = Command::new(command.get_program())
                .args(command.get_args())
                .current_dir(directory.path())
                .output()
                .expect("the program runs");
            assert_eq!(
                (
                    String::from_utf8_lossy(&done.stdout).as_ref(),
                    done.status.code()
                ),
                (stdout, Some(0)),
                "{lane}, {input:?}: {done:?}"
            );
        }
    });
}

/// The bracket is a directory instead of a buffer. Without the directory the
/// bracket's body does not run, so only the write after it is left.
#[test]
fn answer_with_a_directory_on_each_turn() {
    let source = include_str!("fixtures/rt_native_loop_bracket_after_preparation/directory.ken");
    in_both_lanes(source, |lane, command| {
        for (present, turns) in [(true, "bw\nbw\nbw\n"), (false, "w\nw\nw\n")] {
            let directory = tempfile::tempdir().expect("isolated directory");
            if present {
                std::fs::create_dir(directory.path().join("d")).expect("make the folder");
            }
            let done = Command::new(command.get_program())
                .args(command.get_args())
                .current_dir(directory.path())
                .stdin(Stdio::null())
                .output()
                .expect("the program runs");
            assert_eq!(
                (
                    String::from_utf8_lossy(&done.stdout).as_ref(),
                    String::from_utf8_lossy(&done.stderr).as_ref(),
                    done.status.code()
                ),
                (after_preparation(turns).as_str(), "", Some(0)),
                "{lane}, the directory is there: {present}"
            );
        }
    });
}
