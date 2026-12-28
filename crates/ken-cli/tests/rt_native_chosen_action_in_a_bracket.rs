//! RT-NATIVE-CHOSEN-ACTION-AS-A-LATER-STEP: while a resource is open, a match
//! chooses which action a step performs.
//!
//! Such a step was kept as data when no arm called a performing procedure, and
//! the native build then refused it, with one of three texts. It is now
//! performed where it stands. A step that the program only stores is not
//! performed there (Architect `evt_6gcdjnfmgmsbw`): it stays data, or the build
//! is refused.
//!
//! Promise class: durable invariant. The interpreter is the oracle for a native
//! program (`spec/40-runtime/45-native-backend.md` section 4). MEASURED: every
//! program first gives its stated output under `ken run`. A performed choice is
//! built and gives the same stdout, stderr and exit status for an argument that
//! takes each arm, with standard output normal and full; one program is also
//! compared by its ordered effects. A stored action is built and never
//! performed, or `native-build` refuses it and leaves no file. CLAIMED: of a
//! choice, exactly the chosen arm is performed, once, in its place among the
//! other steps and before the release; and no stored action is performed. THE
//! GAP: the resource is a buffer, the operations are on the console, and an
//! action is stored in a `List`.

#![cfg(all(target_os = "linux", target_env = "gnu"))]

use std::process::{Command, Output, Stdio};

const KEN: &str = env!("CARGO_BIN_EXE_ken");
const PROFILE: &str = include_str!("fixtures/rt_native_result_join_phase/profile.json");

/// A program exits with 5 if the bracket's body passed, 6 if it failed.
const PASSED: i32 = 5;
const FAILED: i32 = 6;

const PRELUDE: &str = r#"program capabilities FS AFull

import Capability.Console.Text (flush, read, write)

import Capability.Process.Exit (host_bind, host_console, host_pure)

import Capability.System.Resource
  (ResourceBodyErr, ResourceBodyOk, ResourceBodyResult, ResourceBracketBodyError, ResourceBracketOk,
    ResourceBracketResult, withBuffer)

const Body : Type = ResourceBodyResult Unit Unit

const Said : Type = Result IOError Unit

const Taken : Type = Result IOError ReadResult

const Bracket : Type = Result ResourceError (ResourceBracketResult Unit Unit)

const Act : Type = HostIO AFull Said

const passed : HostIO AFull Body = host_pure AFull Body (ResourceBodyOk Unit Unit MkUnit)

const failed : HostIO AFull Body = host_pure AFull Body (ResourceBodyErr Unit Unit MkUnit)

fn status (outcome : Bracket) : ExitCode =
  match outcome {
    Ok (ResourceBracketOk _) ↦ ExitCode.Failure (5 : UInt8);
    Ok (ResourceBracketBodyError _) ↦ ExitCode.Failure (6 : UInt8);
    Ok _ ↦ ExitCode.Failure (7 : UInt8);
    Err _ ↦ ExitCode.Failure (9 : UInt8)
  }

fn octets (got : ReadResult) : Bytes =
  match got { ReadResult.Eof ↦ bytes_encode "eof"; ReadResult.Chunk some ↦ some }

fn count (acts : List Act) : Nat = match acts { Nil ↦ Zero; Cons _ rest ↦ Suc (count rest) }

fn length (list : List UInt8) : Nat = match list { Nil ↦ Zero; Cons _ rest ↦ Suc (length rest) }

proc ticks (left : Nat) : HostIO AFull Body visits [FS, Console] =
  match left {
    Zero ↦ passed;
    Suc rest ↦ host_bind AFull Said Body
      (host_console AFull Said (write ConsoleStream.Stdout (bytes_encode "t\n"))) (λ_. ticks rest)
  }

proc repeat (left : Nat) (act : Act) : HostIO AFull Body visits [FS, Console] =
  match left { Zero ↦ passed; Suc rest ↦ host_bind AFull Said Body act (λ_. repeat rest act) }
"#;

/// A program whose bracket has `body`, which sees the first argument as `name`.
fn program(body: &str) -> String {
    format!(
        "{PRELUDE}
proc main (input : ProcessInput) (_caps : ProgramCaps AFull)
    : HostIO AFull ExitCode visits [FS, Console] =
  match input {{
    MkProcessInput arguments _ _ ↦ match arguments {{
      Nil ↦ host_pure AFull ExitCode (ExitCode.Failure (99 : UInt8));
      Cons name _ ↦ host_bind AFull Bracket ExitCode
        (withBuffer AFull Unit Unit (8 : Int) (λ_. {body}))
        (λoutcome. host_pure AFull ExitCode (status outcome))
    }}
  }}
"
    )
}

fn put_on(stream: &str, bytes: &str) -> String {
    format!("(host_console AFull Said (write ConsoleStream.{stream} ({bytes})))")
}

fn say(text: &str) -> String {
    put_on("Stdout", &format!(r#"bytes_encode "{text}\n""#))
}

/// `one` for an argument of one byte, `other` for a longer one.
fn choose(one: &str, other: &str) -> String {
    format!("(match eq_int (bytes_length name) (1 : Int) {{ True ↦ {one}; False ↦ {other} }})")
}

/// The choice between writing `a1` and writing `a2`.
fn a1_or_a2() -> String {
    choose(&say("a1"), &say("a2"))
}

/// Performs `action`, then `rest`.
fn then(action: &str, rest: &str) -> String {
    format!("host_bind AFull Said Body {action} (λ_. {rest})")
}

/// Performs `action`, then `rest` if it succeeded, which has the answer as
/// `got`. Otherwise the body fails.
fn checked(answer: &str, action: &str, rest: &str) -> String {
    format!(
        "host_bind AFull {answer} Body {action}
          (λseen. match seen {{ Err _ ↦ failed; Ok got ↦ {rest} }})"
    )
}

fn after_one(rest: &str) -> String {
    checked("Said", &say("one"), rest)
}

fn three() -> String {
    then(&say("three"), "passed")
}

/// The number of a list that holds `action` decides the body's answer.
fn only_counted(action: &str) -> String {
    format!("match count (Cons Act {action} (Nil Act)) {{ Zero ↦ failed; Suc _ ↦ passed }}")
}

/// An action of two steps.
fn and_mid(answer: &str, action: &str) -> String {
    format!(
        "(host_bind AFull {answer} Said {action} (λ_. {}))",
        say("mid")
    )
}

struct Built {
    folder: tempfile::TempDir,
    output: Output,
}

impl Built {
    fn new(body: &str) -> Self {
        // Inside the package, so that the catalog is found.
        let folder = tempfile::tempdir_in(env!("CARGO_MANIFEST_DIR")).unwrap();
        std::fs::write(folder.path().join("program.ken"), program(body)).unwrap();
        std::fs::write(folder.path().join("profile.json"), PROFILE).unwrap();
        std::fs::write(folder.path().join("input"), "abcdefgh").unwrap();
        std::fs::create_dir(folder.path().join("artifact")).unwrap();
        let output = Command::new(KEN)
            .args(["native-build", "program.ken", "artifact", "profile.json"])
            .current_dir(folder.path())
            .output()
            .unwrap();
        Self { folder, output }
    }

    /// The exit status, stdout and stderr of a program that gets `argument`.
    fn run(
        &self,
        mut command: Command,
        argument: &str,
        full: bool,
    ) -> (Option<i32>, String, String) {
        let stdout = if full {
            Stdio::from(std::fs::File::create("/dev/full").unwrap())
        } else {
            Stdio::piped()
        };
        let done = command
            .arg(argument)
            .current_dir(self.folder.path())
            .env_remove("RUST_MIN_STACK")
            .stdin(std::fs::File::open(self.folder.path().join("input")).unwrap())
            .stdout(stdout)
            .stderr(Stdio::piped())
            .spawn()
            .unwrap()
            .wait_with_output()
            .unwrap();
        let text = |bytes: &[u8]| String::from_utf8_lossy(bytes).into_owned();
        (done.status.code(), text(&done.stdout), text(&done.stderr))
    }

    fn interpreted(&self, argument: &str, full: bool) -> (Option<i32>, String, String) {
        let mut command = Command::new(KEN);
        command.args(["run", "program.ken", "--"]);
        self.run(command, argument, full)
    }
}

/// The body passes and writes `one` for the argument `a`, `other` for `ab`. If
/// standard output is full, it exits with `full`.
#[track_caller]
fn assert_same(body: &str, one: &str, other: &str, full: i32) {
    let built = Built::new(body);
    assert!(built.output.status.success(), "{:?}", built.output);
    let executable = String::from_utf8(built.output.stdout.clone()).unwrap();
    for (argument, expected) in [("a", one), ("ab", other)] {
        let interpreted = built.interpreted(argument, false);
        assert_eq!(
            (interpreted.0, interpreted.1.as_str()),
            (Some(PASSED), expected)
        );
        assert_eq!(
            built.run(Command::new(executable.trim()), argument, false),
            interpreted
        );
        let interpreted = built.interpreted(argument, true);
        assert_eq!(interpreted.0, Some(full));
        assert_eq!(
            built.run(Command::new(executable.trim()), argument, true),
            interpreted
        );
    }
}

/// The body passes and writes `stdout` whatever the argument, and the build is
/// refused. Why it is refused is not this file's matter.
#[track_caller]
fn assert_refused(body: &str, stdout: &str) {
    let built = Built::new(body);
    for argument in ["a", "ab"] {
        let expected = (Some(PASSED), stdout.to_string(), String::new());
        assert_eq!(built.interpreted(argument, false), expected);
    }
    let said = String::from_utf8_lossy(&built.output.stderr);
    assert_eq!(built.output.status.code(), Some(1), "{said}");
    let left = std::fs::read_dir(built.folder.path().join("artifact")).unwrap();
    assert_eq!(left.count(), 0);
}

#[test]
fn a_choice_after_a_checked_step() {
    let body = after_one(&then(&a1_or_a2(), &three()));
    assert_same(&body, "one\na1\nthree\n", "one\na2\nthree\n", FAILED);
}

#[test]
fn a_choice_that_ends_the_body() {
    let body = after_one(&then(&a1_or_a2(), "passed"));
    assert_same(&body, "one\na1\n", "one\na2\n", FAILED);
}

/// This one also needs the choice to be performed where the whole body is.
#[test]
fn a_choice_whose_answer_is_checked() {
    let body = after_one(&checked("Said", &a1_or_a2(), &three()));
    assert_same(&body, "one\na1\nthree\n", "one\na2\nthree\n", FAILED);
}

#[test]
fn a_choice_as_the_first_step() {
    assert_same(
        &then(&a1_or_a2(), &three()),
        "a1\nthree\n",
        "a2\nthree\n",
        PASSED,
    );
}

#[test]
fn a_choice_after_an_unchecked_step() {
    let body = then(&say("one"), &then(&a1_or_a2(), &three()));
    assert_same(&body, "one\na1\nthree\n", "one\na2\nthree\n", PASSED);
}

#[test]
fn a_choice_between_a_write_and_a_flush() {
    let flush = "(host_console AFull Said (flush ConsoleStream.Stdout))";
    let body = after_one(&then(&choose(&say("a1"), flush), &three()));
    assert_same(&body, "one\na1\nthree\n", "one\nthree\n", FAILED);
}

#[test]
fn a_choice_between_a_write_and_a_pure_value() {
    let pure = "(host_pure AFull Said (Ok IOError Unit MkUnit))";
    let body = after_one(&then(&choose(&say("a1"), pure), &three()));
    assert_same(&body, "one\na1\nthree\n", "one\nthree\n", FAILED);
}

/// The next step uses what the chosen one read.
#[test]
fn a_choice_between_two_reads() {
    let read =
        |size: u32| format!("(host_console AFull Taken (read ConsoleStream.Stdin ({size} : Int)))");
    let next = then(&put_on("Stdout", "octets got"), "passed");
    let body = after_one(&checked("Taken", &choose(&read(2), &read(3)), &next));
    assert_same(&body, "one\nab", "one\nabc", FAILED);
}

/// An arm of two steps, the second of them a choice again.
#[test]
fn a_choice_in_an_arm_of_a_choice() {
    let arm = format!(
        "(host_bind AFull Said Said {} (λ_. {}))",
        say("first"),
        a1_or_a2()
    );
    let body = after_one(&then(&choose(&arm, &say("b")), &three()));
    assert_same(&body, "one\nfirst\na1\nthree\n", "one\nb\nthree\n", FAILED);
}

#[test]
fn two_choices_and_then_a_loop() {
    let second = choose(&say("b1"), &say("b2"));
    let body = after_one(&then(&a1_or_a2(), &then(&second, "ticks (Suc (Suc Zero))")));
    assert_same(&body, "one\na1\nb1\nt\nt\n", "one\na2\nb2\nt\nt\n", FAILED);
}

/// Both lanes acquire the buffer, write three times and release it, in that
/// order, with equal requests and answers.
#[test]
fn a_choice_runs_in_its_place_before_the_release() {
    use ken_runtime::HostOpV1::{BufferAllocate, ConsoleWrite, ResourceRelease};

    let source = program(&after_one(&then(&a1_or_a2(), &three())));
    let folder = tempfile::tempdir().unwrap();
    let roots = [std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages")];
    let built = ken_cli::build_native_program_with_roots(
        &source,
        ken_cli::SourceFormat::Ken,
        &roots,
        "rt-native-chosen-action-in-a-bracket",
        folder.path(),
        ken_runtime::boundary_resource_profile::starter_smoke_profile(),
    )
    .unwrap();
    for argument in ["a", "ab"] {
        let native = ken_runtime::run_bound_process_effect_observation(
            &built.artifact,
            &ken_runtime::NativeEffectRunOptionsV1 {
                arguments: vec![argument.into()],
                environment: Vec::new(),
                cwd: folder.path().to_owned(),
                plan_hash: built.plan_transport_hash,
            },
        )
        .unwrap();
        let interpreted = ken_cli::run_program_effect_observation(
            &source,
            ken_cli::SourceFormat::Ken,
            &roots,
            &[argument.as_bytes().to_vec()],
            &[],
            folder.path().as_os_str().as_encoded_bytes(),
            &mut ken_interp::PosixHost::new_at(folder.path()),
        )
        .unwrap();
        assert_eq!(interpreted.exit_status, PASSED);
        assert_eq!(native.exit_status, PASSED);
        let operations: Vec<_> = native
            .effect_trace
            .iter()
            .map(|event| event.operation)
            .collect();
        let writes = [ConsoleWrite; 3];
        assert_eq!(
            operations,
            [&[BufferAllocate][..], &writes, &[ResourceRelease]].concat()
        );
        assert_eq!(native.effect_trace, interpreted.effect_trace);
    }
}

/// An action that is an argument is performed at each turn, and not before.
#[test]
fn a_choice_given_to_a_loop_that_performs_it() {
    let body = format!(
        "repeat (length (bytes_to_list name)) {}",
        and_mid("Said", &a1_or_a2())
    );
    assert_same(&body, "a1\nmid\n", "a2\nmid\na2\nmid\n", PASSED);
}

#[test]
fn a_stored_action_without_a_choice_is_not_performed() {
    assert_same(&only_counted(&and_mid("Said", &say("p"))), "", "", PASSED);
}

/// Native code cannot keep such an action yet. The build must not become a
/// program that performs the choice while it makes the list.
#[test]
fn a_stored_action_that_begins_with_a_choice_is_refused() {
    let body = only_counted(&and_mid("Said", &a1_or_a2()));
    assert_refused(&body, "");
}

#[test]
fn a_stored_choice_after_a_checked_step_is_refused() {
    let body = after_one(&only_counted(&and_mid("Said", &a1_or_a2())));
    assert_refused(&body, "one\n");
}
