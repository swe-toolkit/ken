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
//! other steps and before the release; no stored action is performed; and none
//! takes a performed step away. THE GAP: the resource is a buffer, or a mapping in two
//! rows; an action is stored in a `List`, an `Option`, a pair, a record or the answer of
//! a function. An action with a bracket in it is stored in
//! `rt_native_stored_step_without_its_rest.rs`.

#![cfg(all(target_os = "linux", target_env = "gnu"))]

use std::process::{Command, Output, Stdio};

const KEN: &str = env!("CARGO_BIN_EXE_ken");
const PROFILE: &str = include_str!("fixtures/rt_native_result_join_phase/profile.json");

/// A program exits with 5 if the bracket's body passed, 6 if it failed.
const PASSED: i32 = 5;
const FAILED: i32 = 6;

const PRELUDE: &str = r#"program capabilities FS FullAccess

import Capability.Console.Text (flush, read, write)

import Capability.Process.Exit (host_bind, host_console, host_pure)

import Capability.System.Resource
  (ResourceBodyErr, ResourceBodyOk, ResourceBodyResult, ResourceBracketBodyError, ResourceBracketOk,
    ResourceBracketResult, withBuffer)

const Body : Type = ResourceBodyResult Unit Unit

const Said : Type = Result IOError Unit

const Taken : Type = Result IOError ReadResult

const Bracket : Type = Result ResourceError (ResourceBracketResult Unit Unit)

const Act : Type = HostIO FullAccess Said

const passed : HostIO FullAccess Body = host_pure FullAccess Body (ResourceBodyOk Unit Unit MkUnit)

const failed : HostIO FullAccess Body = host_pure FullAccess Body (ResourceBodyErr Unit Unit MkUnit)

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

proc ticks (left : Nat) : HostIO FullAccess Body visits [FS, Console] =
  match left {
    Zero ↦ passed;
    Suc rest ↦ host_bind FullAccess Said Body
      (host_console FullAccess Said (write ConsoleStream.Stdout (bytes_encode "t\n"))) (λ_. ticks rest)
  }

proc repeat (left : Nat) (act : Act) : HostIO FullAccess Body visits [FS, Console] =
  match left { Zero ↦ passed; Suc rest ↦ host_bind FullAccess Said Body act (λ_. repeat rest act) }
"#;

/// A program whose bracket has `body`, which sees the first argument as `name`.
fn program(body: &str) -> String {
    format!(
        "{PRELUDE}
proc main (input : ProcessInput) (_caps : ProgramCaps FullAccess)
    : HostIO FullAccess ExitCode visits [FS, Console] =
  match input {{
    MkProcessInput arguments _ _ ↦ match arguments {{
      Nil ↦ host_pure FullAccess ExitCode (ExitCode.Failure (99 : UInt8));
      Cons name _ ↦ host_bind FullAccess Bracket ExitCode
        (withBuffer FullAccess Unit Unit (8 : Int) (λ_. {body}))
        (λoutcome. host_pure FullAccess ExitCode (status outcome))
    }}
  }}
"
    )
}

fn put_on(stream: &str, bytes: &str) -> String {
    format!("(host_console FullAccess Said (write ConsoleStream.{stream} ({bytes})))")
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
    format!("host_bind FullAccess Said Body {action} (λ_. {rest})")
}

/// Performs `action`, then `rest` if it succeeded, which has the answer as
/// `got`. Otherwise the body fails.
fn checked(answer: &str, action: &str, rest: &str) -> String {
    format!(
        "host_bind FullAccess {answer} Body {action}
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
        "(host_bind FullAccess {answer} Said {action} (λ_. {}))",
        say("mid")
    )
}

struct Built {
    folder: tempfile::TempDir,
    output: Output,
}

impl Built {
    fn new(body: &str) -> Self {
        Self::of(&program(body))
    }

    fn of(program: &str) -> Self {
        // Inside the package, so that the catalog is found.
        let folder = tempfile::tempdir_in(env!("CARGO_MANIFEST_DIR")).unwrap();
        std::fs::write(folder.path().join("program.ken"), program).unwrap();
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
    assert_same_run(&Built::new(body), one, other, full);
}

#[track_caller]
fn assert_same_run(built: &Built, one: &str, other: &str, full: i32) {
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
    assert_refused_for_each(body, stdout, stdout);
}

/// The same for a body that writes `one` for the argument `a`, `other` for `ab`.
#[track_caller]
fn assert_refused_for_each(body: &str, one: &str, other: &str) {
    let built = Built::new(body);
    for (argument, stdout) in [("a", one), ("ab", other)] {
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
    let flush = "(host_console FullAccess Said (flush ConsoleStream.Stdout))";
    let body = after_one(&then(&choose(&say("a1"), flush), &three()));
    assert_same(&body, "one\na1\nthree\n", "one\nthree\n", FAILED);
}

#[test]
fn a_choice_between_a_write_and_a_pure_value() {
    let pure = "(host_pure FullAccess Said (Ok IOError Unit MkUnit))";
    let body = after_one(&then(&choose(&say("a1"), pure), &three()));
    assert_same(&body, "one\na1\nthree\n", "one\nthree\n", FAILED);
}

/// The next step uses what the chosen one read.
#[test]
fn a_choice_between_two_reads() {
    let read =
        |size: u32| format!("(host_console FullAccess Taken (read ConsoleStream.Stdin ({size} : Int)))");
    let next = then(&put_on("Stdout", "octets got"), "passed");
    let body = after_one(&checked("Taken", &choose(&read(2), &read(3)), &next));
    assert_same(&body, "one\nab", "one\nabc", FAILED);
}

/// An arm of two steps, the second of them a choice again.
#[test]
fn a_choice_in_an_arm_of_a_choice() {
    let arm = format!(
        "(host_bind FullAccess Said Said {} (λ_. {}))",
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

// An action that the program stores after a checked step. The step's continuation
// contains it, but does not perform it (Architect `evt_nsv97hjxvamd`).

/// Counts a list that holds `actions`, then does `rest`.
fn counted(actions: &[&str], rest: &str) -> String {
    let list = actions
        .iter()
        .rev()
        .fold("(Nil Act)".to_string(), |more, action| {
            format!("(Cons Act {action} {more})")
        });
    format!("match count {list} {{ Zero ↦ failed; Suc _ ↦ {rest} }}")
}

#[test]
fn a_stored_choice_after_a_step_is_not_performed() {
    let body = after_one(&only_counted(&a1_or_a2()));
    assert_same(&body, "one\n", "one\n", FAILED);
}

#[test]
fn two_stored_choices_are_not_performed() {
    let body = after_one(&counted(&[&a1_or_a2(), &a1_or_a2()], "passed"));
    assert_same(&body, "one\n", "one\n", FAILED);
}

#[test]
fn a_step_after_a_stored_choice_is_the_only_one() {
    let body = after_one(&counted(&[&a1_or_a2()], &three()));
    assert_same(&body, "one\nthree\n", "one\nthree\n", FAILED);
}

/// The same choice is stored twice and performed once.
#[test]
fn a_choice_that_is_stored_and_performed() {
    let perform = then(&a1_or_a2(), "passed");
    let body = after_one(&counted(&[&a1_or_a2(), &a1_or_a2()], &perform));
    assert_same(&body, "one\na1\n", "one\na2\n", FAILED);
}

#[test]
fn a_stored_step_without_a_choice_is_not_performed_after_a_step() {
    let body = after_one(&only_counted(&say("p")));
    assert_same(&body, "one\n", "one\n", FAILED);
}

#[test]
fn a_choice_stored_behind_a_choice_is_not_performed() {
    let list = choose("(Nil Act)", &format!("(Cons Act {} (Nil Act))", a1_or_a2()));
    let body = after_one(&format!(
        "match count {list} {{ Zero ↦ passed; Suc _ ↦ passed }}"
    ));
    assert_same(&body, "one\n", "one\n", FAILED);
}

#[test]
fn a_choice_stored_in_an_option_is_not_performed() {
    let body = after_one(&format!(
        "match (match Some Act {} {{ None ↦ Zero; Some _ ↦ length (bytes_to_list name) }})
          {{ Zero ↦ failed; Suc _ ↦ passed }}",
        a1_or_a2()
    ));
    assert_same(&body, "one\n", "one\n", FAILED);
}

#[test]
fn a_choice_stored_in_a_pair_is_not_performed() {
    let body = after_one(&format!(
        "match pair_snd Act Nat (mk_pair Act Nat {} (length (bytes_to_list name)))
          {{ Zero ↦ failed; Suc _ ↦ passed }}",
        a1_or_a2()
    ));
    assert_same(&body, "one\n", "one\n", FAILED);
}

/// A program whose bracket has `steps`, which see the first argument as `name` and the
/// open mapping as `m`.
fn on_a_mapping(steps: &str) -> String {
    r#"program capabilities FS FullAccess

import Capability.Console.Text (write)

import Capability.Process.Exit (host_bind, host_console, host_pure)

import Capability.System.Mapping (Anonymous, MappingHandle, MkMappingWindow, mapBytes, mapWrite)

import Capability.System.Resource
  (ResourceBodyErr, ResourceBodyOk, ResourceBodyResult, ResourceBracketOk, ResourceBracketResult,
    withMapping)

const Body : Type = ResourceBodyResult Unit Unit

const Said : Type = Result IOError Unit

const Wrote : Type = Result ResourceError Unit

const Got : Type = Result ResourceError Bytes

const Bracket : Type = Result ResourceError (ResourceBracketResult Unit Unit)

const Act : Type = HostIO FullAccess Wrote

const passed : HostIO FullAccess Body = host_pure FullAccess Body (ResourceBodyOk Unit Unit MkUnit)

const failed : HostIO FullAccess Body = host_pure FullAccess Body (ResourceBodyErr Unit Unit MkUnit)

fn status (outcome : Bracket) : ExitCode =
  match outcome {
    Ok (ResourceBracketOk _) ↦ ExitCode.Failure (5 : UInt8);
    Ok _ ↦ ExitCode.Failure (6 : UInt8);
    Err _ ↦ ExitCode.Failure (9 : UInt8)
  }

fn count (acts : List Act) : Nat = match acts { Nil ↦ Zero; Cons _ rest ↦ Suc (count rest) }

proc put (m : MappingHandle) (text : String) : HostIO FullAccess Wrote visits [FS] =
  mapWrite FullAccess m (0 : Int) (bytes_encode text)

proc show (m : MappingHandle) : HostIO FullAccess Body visits [FS, Console] =
  host_bind FullAccess Got Body (mapBytes FullAccess m (MkMappingWindow (0 : Int) (3 : Int)))
    (λseen. match seen {
      Err _ ↦ failed;
      Ok octets ↦ host_bind FullAccess Said Body
        (host_console FullAccess Said (write ConsoleStream.Stdout octets))
        (λdone. match done { Err _ ↦ failed; Ok _ ↦ passed })
    })

proc main (input : ProcessInput) (_caps : ProgramCaps FullAccess)
    : HostIO FullAccess ExitCode visits [FS, Console] =
  match input {
    MkProcessInput arguments _ _ ↦ match arguments {
      Nil ↦ host_pure FullAccess ExitCode (ExitCode.Failure (99 : UInt8));
      Cons name _ ↦ host_bind FullAccess Bracket ExitCode
        (withMapping FullAccess Unit Unit (Anonymous (8 : Int)) MappingProt.ReadWrite
          (λm. STEPS))
        (λoutcome. host_pure FullAccess ExitCode (status outcome))
    }
  }
"#
    .replace("STEPS", steps)
}

/// A stored write to a mapping leaves the mapping as it was.
#[test]
fn a_stored_write_to_a_mapping_is_not_made() {
    let steps = r#"host_bind FullAccess Wrote Body (put m "ONE") (λr. match r {
            Err _ ↦ failed;
            Ok _ ↦ match count (Cons Act
                (match eq_int (bytes_length name) (1 : Int) {
                  True ↦ put m "AAA"; False ↦ put m "BBB" })
                (Nil Act)) { Zero ↦ failed; Suc _ ↦ show m } })"#;
    assert_same_run(&Built::of(&on_a_mapping(steps)), "ONE", "ONE", FAILED);
}

// A stored action whose first step is chosen and has a step after it is refused, whether
// or not the body performs such a choice as well.

/// The stored action chooses twice, one choice after the other, and the body performs
/// the same choice.
#[test]
fn two_stored_choices_in_sequence_are_refused() {
    let second = and_mid("Said", &a1_or_a2());
    let stored = format!("(host_bind FullAccess Said Said {} (λ_. {second}))", a1_or_a2());
    let perform = then(&a1_or_a2(), "passed");
    let body = after_one(&counted(&[&stored], &perform));
    assert_refused_for_each(&body, "one\na1\n", "one\na2\n");
}

#[test]
fn a_stored_choice_whose_answer_is_matched_is_refused() {
    let stored = format!(
        "(host_bind FullAccess Said Said {} (λr. match r {{ Ok _ ↦ {}; Err _ ↦ {} }}))",
        a1_or_a2(),
        say("good"),
        say("bad")
    );
    assert_refused(&after_one(&only_counted(&stored)), "one\n");
}

#[test]
fn a_stored_choice_between_actions_of_two_steps_is_refused() {
    let stored = choose(&and_mid("Said", &say("a1")), &and_mid("Said", &a1_or_a2()));
    assert_refused(&after_one(&only_counted(&stored)), "one\n");
}

// Performed, and so it must stay.

/// Each arm is an action of two steps, and one of them begins with a choice.
#[test]
fn a_choice_between_actions_of_two_steps_is_performed() {
    let chosen = choose(&and_mid("Said", &say("p")), &and_mid("Said", &a1_or_a2()));
    let body = after_one(&then(&chosen, "passed"));
    assert_same(&body, "one\np\nmid\n", "one\na2\nmid\n", FAILED);
}

/// A step that the program only stores decides nothing about the steps that it performs.
/// Rows of RT-NATIVE-STORED-ACTION-IS-NEVER-PERFORMED (Architect `evt_461pwz8ff47s0`).
/// The exit status is the right one in most of these faults, so the output and the
/// folder are what the rows compare.
mod beside_performed_steps {
    use super::*;

    /// An action that does nothing.
    const NOTHING: &str = "(host_pure FullAccess Said (Ok IOError Unit MkUnit))";

    /// Performs the one action, then the other.
    fn bound(one: &str, other: &str) -> String {
        format!("(host_bind FullAccess Said Said {one} (λ_. {other}))")
    }

    /// An action that begins with a choice and has a step after it.
    fn chosen_and_more() -> String {
        bound(&a1_or_a2(), &say("more"))
    }

    fn then_all(actions: &[String], rest: &str) -> String {
        let steps = actions.iter().rev();
        steps.fold(rest.to_string(), |rest, action| {
            format!("({})", then(action, &rest))
        })
    }

    // The stored action was performed.

    #[test]
    fn a_stored_choice_with_a_pure_arm_after_a_choice_with_one() {
        let stored = bound(&choose(NOTHING, &say("a2")), &say("more"));
        let body = then_all(
            &[choose(NOTHING, &say("one"))],
            &counted(&[&stored], "passed"),
        );
        assert_same(&body, "", "one\n", PASSED);
    }

    #[test]
    fn a_stored_choice_before_a_choice_with_a_pure_arm() {
        let last = then(&choose(NOTHING, &say("last")), "passed");
        let first = [say("one"), choose(NOTHING, &say("two")), say("three")];
        let body = then_all(&first, &counted(&[&chosen_and_more()], &last));
        assert_same(&body, "one\nthree\n", "one\ntwo\nthree\nlast\n", PASSED);
    }

    #[test]
    fn a_stored_choice_at_the_end_of_the_body() {
        let first = [say("one"), choose(&say("two"), &say("three")), say("four")];
        let body = then_all(&first, &counted(&[&chosen_and_more()], "passed"));
        assert_same(&body, "one\ntwo\nfour\n", "one\nthree\nfour\n", PASSED);
    }

    /// The program removes no file, and makes the folder that it performs.
    #[test]
    fn a_stored_removal_leaves_the_file() {
        let text = r#"program capabilities FS FullAccess

import Capability.Filesystem.Authority (create_directory, remove_file)

import Capability.Process.Exit (host_bind, host_fs, host_pure)

import Capability.System.Resource
  (ResourceBodyOk, ResourceBodyResult, ResourceBracketResult, withBuffer)

const Done : Type = Result FileError Unit

const Body : Type = ResourceBodyResult Unit Unit

const Bracket : Type = Result ResourceError (ResourceBracketResult Unit Unit)

const Act : Type = HostIO FullAccess Done

const passed : HostIO FullAccess Body = host_pure FullAccess Body (ResourceBodyOk Unit Unit MkUnit)

const nothing : Act = host_pure FullAccess Done (Ok FileError Unit MkUnit)

fn count (acts : List Act) : Nat = match acts { Nil ↦ Zero; Cons _ rest ↦ Suc (count rest) }

proc main (input : ProcessInput) (caps : ProgramCaps FullAccess)
    : HostIO FullAccess ExitCode visits [FS] =
  match caps { ProgramCaps.MkProgramCaps cap ↦
  match input { MkProcessInput arguments _ _ ↦
    host_bind FullAccess Bracket ExitCode
      (withBuffer FullAccess Unit Unit (8 : Int) (λ_.
        host_bind FullAccess Done Body
          (match arguments { Nil ↦ nothing; Cons _ _ ↦ host_fs FullAccess Done (create_directory FullAccess cap b"made") })
          (λ_. match count (Cons Act
              (host_bind FullAccess Done Done
                (match arguments { Nil ↦ nothing; Cons _ _ ↦ host_fs FullAccess Done (remove_file FullAccess cap b"keep") })
                (λ_. host_fs FullAccess Done (create_directory FullAccess cap b"second")))
              (Nil Act)) { Zero ↦ passed; Suc _ ↦ passed })))
      (λ_. host_pure FullAccess ExitCode (ExitCode.Failure (5 : UInt8))) } }
"#;
        let built = Built::of(text);
        assert!(built.output.status.success(), "{:?}", built.output);
        let executable = String::from_utf8(built.output.stdout.clone()).unwrap();
        let at = |name: &str| built.folder.path().join(name);
        std::fs::write(at("keep"), "data").unwrap();
        for native in [false, true] {
            let done = if native {
                built.run(Command::new(executable.trim()), "a", false)
            } else {
                built.interpreted("a", false)
            };
            assert_eq!(done, (Some(PASSED), String::new(), String::new()));
            assert_eq!(
                std::fs::read(at("keep")).unwrap(),
                b"data",
                "native {native}"
            );
            assert!(!at("second").exists(), "native {native}");
            std::fs::remove_dir(at("made")).unwrap();
        }
    }

    // A performed step was lost, with a trap or without one.

    #[test]
    fn a_write_after_a_choice_is_kept() {
        for stored in [say("p"), a1_or_a2(), bound(&say("p"), &say("q"))] {
            let first = [say("one"), choose(&say("two"), &say("three")), say("four")];
            let body = then_all(&first, &counted(&[&stored], "passed"));
            assert_same(&body, "one\ntwo\nfour\n", "one\nthree\nfour\n", PASSED);
        }
    }

    #[test]
    fn a_write_after_a_choice_that_is_stored_as_well() {
        let rest = then_all(
            &["act".to_string(), say("four")],
            &counted(&["act"], "passed"),
        );
        let body = then(
            &say("one"),
            &format!(
                "match Some Act {} {{ None ↦ failed; Some act ↦ {rest} }}",
                choose(&say("two"), &say("three"))
            ),
        );
        assert_same(&body, "one\ntwo\nfour\n", "one\nthree\nfour\n", PASSED);
    }

    /// The program ended well without the write `more`.
    #[test]
    fn a_step_after_a_choice_in_one_action_is_kept() {
        let body = then(
            &say("one"),
            &counted(&[&say("p")], &then(&chosen_and_more(), "passed")),
        );
        assert_same(&body, "one\na1\nmore\n", "one\na2\nmore\n", PASSED);
    }

    // The same faults with the action in something else than a list.

    #[test]
    fn stored_in_a_pair_a_record_and_an_answer_of_a_function() {
        let size = "(length (bytes_to_list name))";
        let in_something: [fn(&str, &str) -> String; 3] = [
            |action, size| format!("(pair_snd Act Nat (mk_pair Act Nat {action} {size}))"),
            |action, size| format!("({{ act = {action}, size = {size} }} : Held).size"),
            |action, _| format!("(count (Cons Act (keep {action}) (Nil Act)))"),
        ];
        let held =
            "record Held { act : Act, size : Nat }\n\nfn keep (x : Act) : Act = x\n\nproc main ";
        for something in in_something {
            let stored = bound(&choose(NOTHING, &say("a2")), &say("more"));
            let performed = format!(
                "match {} {{ Zero ↦ failed; Suc _ ↦ passed }}",
                something(&stored, size)
            );
            let body = then(&choose(NOTHING, &say("one")), &performed);
            let built = Built::of(&program(&body).replace("proc main ", held));
            assert_same_run(&built, "", "one\n", PASSED);

            let kept = then(&chosen_and_more(), "passed");
            let kept = format!(
                "match {} {{ Zero ↦ failed; Suc _ ↦ {kept} }}",
                something(&say("p"), size)
            );
            let built = Built::of(&program(&then(&say("one"), &kept)).replace("proc main ", held));
            assert_same_run(&built, "one\na1\nmore\n", "one\na2\nmore\n", PASSED);
        }
    }

    #[test]
    fn a_stored_write_to_a_mapping_beside_a_choice() {
        let steps = r#"host_bind FullAccess Wrote Body
            (match eq_int (bytes_length name) (1 : Int) {
              True ↦ host_pure FullAccess Wrote (Ok ResourceError Unit MkUnit); False ↦ put m "ONE" })
            (λ_. match count (Cons Act
                (host_bind FullAccess Wrote Wrote
                  (match eq_int (bytes_length name) (1 : Int) {
                    True ↦ host_pure FullAccess Wrote (Ok ResourceError Unit MkUnit); False ↦ put m "BBB" })
                  (λ_. put m "CCC"))
                (Nil Act)) { Zero ↦ failed; Suc _ ↦ show m })"#;
        assert_same_run(&Built::of(&on_a_mapping(steps)), "\0\0\0", "ONE", FAILED);
    }

    // A stored action that is performed after all.

    #[test]
    fn an_action_taken_out_of_a_list_is_performed() {
        let first = "match (Cons Act STORED (Nil Act)) { Nil ↦ failed; Cons act _ ↦ REST }";
        let rest = then_all(
            &[
                "act".to_string(),
                choose(&say("two"), &say("three")),
                say("four"),
            ],
            "passed",
        );
        let taken = first
            .replace("STORED", &chosen_and_more())
            .replace("REST", &rest);
        let body = then(&a1_or_a2(), &taken);
        let one = "a1\na1\nmore\ntwo\nfour\n";
        assert_same(&body, one, "a2\na2\nmore\nthree\nfour\n", PASSED);
    }

    // Right before, too. A stored bind is built as a value here, so it still needs the
    // context of its steps.

    #[test]
    fn a_stored_choice_with_a_step_after_it_is_built() {
        let body = then(&say("one"), &counted(&[&chosen_and_more()], &three()));
        assert_same(&body, "one\nthree\n", "one\nthree\n", PASSED);
    }
}

/// A stored step is built without its rest (Architect `evt_77x267n8m127p`). It was built
/// with one that the program then read: with two binds around a choice, that ended the
/// program in a trap before the next step.
mod built_without_its_rest {
    use super::*;

    /// An action that does nothing.
    const NOTHING: &str = "(host_pure FullAccess Said (Ok IOError Unit MkUnit))";

    fn bound(one: &str, other: &str) -> String {
        format!("(host_bind FullAccess Said Said {one} (λ_. {other}))")
    }

    /// Performs `one`, then `other` if it succeeded.
    fn read(one: &str, other: &str) -> String {
        format!(
            "(host_bind FullAccess Said Said {one}
               (λseen. match seen {{ Ok _ ↦ {other}; Err _ ↦ {NOTHING} }}))"
        )
    }

    /// Two binds around a choice.
    fn two_binds(chosen: &str) -> String {
        bound(&bound(chosen, &say("s4")), &say("s5"))
    }

    fn s2_or_s3() -> String {
        choose(&say("s2"), &say("s3"))
    }

    /// Stores `action`, then writes `s30`.
    fn stored_then_a_write(action: &str) -> String {
        counted(&[action], &then(&say("s30"), "passed"))
    }

    fn assert_kept_after_s1(action: &str) {
        let body = then(&say("s1"), &stored_then_a_write(action));
        assert_same(&body, "s1\ns30\n", "s1\ns30\n", PASSED);
    }

    #[test]
    fn two_binds_around_a_choice() {
        assert_kept_after_s1(&two_binds(&s2_or_s3()));
    }

    #[test]
    fn two_binds_around_a_choice_with_a_pure_arm() {
        assert_kept_after_s1(&two_binds(&choose(&say("s2"), NOTHING)));
    }

    #[test]
    fn three_binds_around_a_choice() {
        assert_kept_after_s1(&bound(&two_binds(&s2_or_s3()), &say("s6")));
    }

    #[test]
    fn a_bind_around_a_choice_with_a_bind_around_a_choice_in_an_arm() {
        let inner = bound(&choose(&say("s2"), &say("s8")), &say("s7"));
        assert_kept_after_s1(&bound(&choose(&inner, &say("s3")), &say("s4")));
    }

    #[test]
    fn after_a_checked_step_and_with_its_answer_matched() {
        let stored = read(&bound(&s2_or_s3(), &say("s4")), &say("s5"));
        let body = checked("Said", &say("s1"), &stored_then_a_write(&stored));
        assert_same(&body, "s1\ns30\n", "s1\ns30\n", FAILED);
    }

    #[test]
    fn after_a_performed_choice() {
        let rest = then(&say("s8"), &stored_then_a_write(&two_binds(&s2_or_s3())));
        let body = then(&choose(&say("s1"), &say("s9")), &rest);
        assert_same(&body, "s1\ns8\ns30\n", "s9\ns8\ns30\n", PASSED);
    }

    /// The binds and the choice stand in functions of the program.
    #[test]
    fn two_binds_around_a_choice_made_by_functions() {
        let helpers = "proc pick (c : Bool) (a : Act) (b : Act)
    : HostIO FullAccess Said visits [FS, Console] =
  match c { True ↦ a; False ↦ b }

proc both (a : Act) (b : Act) : HostIO FullAccess Said visits [FS, Console] =
  host_bind FullAccess Said Said a (λ_. b)

proc main ";
        let picked = format!(
            "(pick (eq_int (bytes_length name) (1 : Int)) {} {})",
            say("s2"),
            say("s3")
        );
        let both = |one: &str, other: &str| format!("(both {one} {other})");
        let action = both(&both(&picked, &say("s4")), &say("s5"));
        let body = then(&say("s1"), &stored_then_a_write(&choose(NOTHING, &action)));
        let built = Built::of(&program(&body).replace("proc main ", helpers));
        assert_same_run(&built, "s1\ns30\n", "s1\ns30\n", PASSED);
    }

    // Right before, too: the action is stored and then performed. Only the stored copy
    // loses its rest.

    fn stored_and_performed(action: &str) -> String {
        let perform = then(action, &then(&say("d1"), "passed"));
        then(&say("a1"), &counted(&[action], &perform))
    }

    #[test]
    fn a_choice_between_two_steps() {
        let action = bound(&say("q1"), &bound(&s2_or_s3(), &say("q4")));
        let body = stored_and_performed(&action);
        assert_same(
            &body,
            "a1\nq1\ns2\nq4\nd1\n",
            "a1\nq1\ns3\nq4\nd1\n",
            PASSED,
        );
    }

    #[test]
    fn a_choice_with_an_arm_of_two_steps() {
        let chosen = choose(&bound(&say("q2"), &say("q3")), &say("q4"));
        let action = bound(&say("q1"), &bound(&chosen, &say("q5")));
        let (one, other) = ("a1\nq1\nq2\nq3\nq5\nd1\n", "a1\nq1\nq4\nq5\nd1\n");
        assert_same(&stored_and_performed(&action), one, other, PASSED);
    }

    #[test]
    fn a_choice_in_an_arm_of_a_choice() {
        let inner = bound(&choose(&say("q2"), &say("q3")), &say("q4"));
        let chosen = choose(&inner, &say("q5"));
        let action = bound(&say("q1"), &bound(&chosen, &say("q6")));
        let (one, other) = ("a1\nq1\nq2\nq4\nq6\nd1\n", "a1\nq1\nq5\nq6\nd1\n");
        assert_same(&stored_and_performed(&action), one, other, PASSED);
    }

    #[test]
    fn two_binds_around_a_choice_after_a_step() {
        let action = bound(&say("q1"), &two_binds(&s2_or_s3()));
        let (one, other) = ("a1\nq1\ns2\ns4\ns5\nd1\n", "a1\nq1\ns3\ns4\ns5\nd1\n");
        assert_same(&stored_and_performed(&action), one, other, PASSED);
    }

    #[test]
    fn two_binds_that_match_the_answer() {
        let chosen = read(&read(&s2_or_s3(), &say("s4")), &say("s5"));
        let action = bound(&say("q1"), &chosen);
        let (one, other) = ("a1\nq1\ns2\ns4\ns5\nd1\n", "a1\nq1\ns3\ns4\ns5\nd1\n");
        let body = stored_and_performed(&action);
        assert_same(&body, one, other, PASSED);
    }

    #[test]
    fn arms_that_match_the_answer() {
        let chosen = choose(&read(&say("q2"), &say("q3")), &read(&say("q4"), &say("q5")));
        let action = bound(&say("q1"), &read(&chosen, &say("q6")));
        let (one, other) = ("a1\nq1\nq2\nq3\nq6\nd1\n", "a1\nq1\nq4\nq5\nq6\nd1\n");
        assert_same(&stored_and_performed(&action), one, other, PASSED);
    }

    #[test]
    fn a_bracket_between_two_steps() {
        let bracket = format!(
            "(host_bind FullAccess Bracket Said
               (withBuffer FullAccess Unit Unit (1 : Int) (λ_. {})) (λ_. {NOTHING}))",
            then(&say("q2"), "passed")
        );
        let action = bound(&say("q1"), &bound(&bracket, &say("q4")));
        let written = "a1\nq1\nq2\nq4\nd1\n";
        assert_same(&stored_and_performed(&action), written, written, PASSED);
    }

    #[test]
    fn a_step_taken_out_of_a_list() {
        let first = "fn first (xs : List Act) (other : Act) : Act =
  match xs { Nil ↦ other; Cons act _ ↦ act }

proc main ";
        let taken = format!("(first (Cons Act {} (Nil Act)) {NOTHING})", say("q2"));
        let action = bound(&say("q1"), &bound(&taken, &say("q3")));
        let text = program(&stored_and_performed(&action)).replace("proc main ", first);
        let written = "a1\nq1\nq2\nq3\nd1\n";
        assert_same_run(&Built::of(&text), written, written, PASSED);
    }
}
