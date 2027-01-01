//! RT-NATIVE-SAME-OPERATION-IN-ITS-OWN-ARM, with
//! RT-NATIVE-PREPARED-LOOP-IN-A-BRACKET-BODY: in the body of a bracket, a
//! program performs an operation, looks at the answer, and performs the same
//! operation again.
//!
//! Promise class: durable invariant. The interpreter is the oracle for a native
//! program (`spec/40-runtime/45-native-backend.md` section 4). MEASURED: stdout,
//! stderr and exit status of the linked program and of the interpreter, for
//! every run named in a row. Every expected value is stated here. CLAIMED: such
//! a program builds, and each step takes place once, in its order and with its
//! own operands. THE GAP: a flush, a clock reading and a metadata reading leave
//! nothing behind, so their rows show only that the program goes on; a release
//! cannot be seen from outside.
//!
//! Two faults stood behind each other:
//! - **`repeat_*`**: the function that performs the later step looked for the
//!   operation under one wrapper. A console operation sits under two, and a clock
//!   or entropy operation under three. The step got the operation itself in place
//!   of its operands, so the build was refused or the program trapped.
//! - **`onward_*`**: a further step directly after that one belonged to nobody.
//!   The program trapped in place of performing it.
//!
//! The rows `neighbour_*` always built and were right.
//!
//! Since RT-NATIVE-CHOSEN-ACTION-AS-A-LATER-STEP a later step in an arm is
//! performed where it stands. These rows no longer pass through the drive that
//! was repaired: they check the behaviour only.
//!
//! RT-NATIVE-UNCHECKED-STEP-BEFORE-TWO-CHECKS: **`unchecked_*`** put steps whose
//! answer nobody looks at before, between and after the checked ones. The repair
//! of `onward_*` gave the last two such steps one owner, and a step that a
//! function only answers with was then performed inside that function, which has
//! nothing to give its answer to: the build was refused. Such a step belongs to
//! the caller.

#![cfg(all(target_os = "linux", target_env = "gnu"))]

use std::path::Path;
use std::process::{Command, Stdio};

const PROFILE: &str = include_str!("fixtures/rt_native_result_join_phase/profile.json");

const PRELUDE: &str = r#"program capabilities FS FullAccess, RootExecution Allow

import Capability.Console.Text (flush, is_terminal, read, write)

import Capability.Filesystem.Authority (withDirectory)

import Capability.Process.Exit (host_bind, host_clock, host_console, host_entropy, host_pure)

import Capability.System.Entropy (random_bytes)

import Capability.System.Resource
  (ResourceBodyErr, ResourceBodyOk, ResourceBodyResult, ResourceBracketBodyAndReleaseError,
    ResourceBracketBodyError, ResourceBracketOk, ResourceBracketReleaseError, ResourceBracketResult,
    resourceMetadata, withBuffer, withResource)

import Capability.Time.Monotonic (monotonic_now)

const Body : Type = ResourceBodyResult Unit Unit

const Said : Type = Result IOError Unit

const Taken : Type = Result IOError Bytes

const Seen : Type = Result ResourceError FileMetadata

const passed : HostIO FullAccess Body = host_pure FullAccess Body (ResourceBodyOk Unit Unit MkUnit)

const failed : HostIO FullAccess Body = host_pure FullAccess Body (ResourceBodyErr Unit Unit MkUnit)

fn chosen (name : Bytes) : ConsoleStream =
  match eq_int (bytes_length name) (1 : Int) {
    True ↦ ConsoleStream.Stdout;
    False ↦ ConsoleStream.Stderr
  }

fn status (error : Type) (outcome : Result error (ResourceBracketResult Unit Unit)) : ExitCode =
  match outcome {
    Err _ ↦ ExitCode.Failure (9 : UInt8);
    Ok ended ↦ match ended {
      ResourceBracketOk _ ↦ ExitCode.Failure (5 : UInt8);
      ResourceBracketBodyError _ ↦ ExitCode.Failure (6 : UInt8);
      ResourceBracketReleaseError _ ↦ ExitCode.Failure (7 : UInt8);
      ResourceBracketBodyAndReleaseError _ _ ↦ ExitCode.Failure (8 : UInt8)
    }
  }
"#;

/// A step: the type of its answer, the action, and what stands for a check of
/// the answer `seen` that goes on with `{next}`.
struct Step {
    answer: &'static str,
    action: String,
    check: String,
}

fn write_to(stream: &str, text: &str) -> Step {
    Step {
        answer: "Said",
        action: format!(
            "host_console FullAccess Said (write ConsoleStream.{stream} (bytes_encode \"{text}\\n\"))"
        ),
        check: "match seen { Err _ ↦ failed; Ok _ ↦ {next} }".into(),
    }
}

fn write(text: &str) -> Step {
    write_to("Stdout", text)
}

fn flush(stream: &str) -> Step {
    Step {
        action: format!("host_console FullAccess Said (flush {stream})"),
        ..write("")
    }
}

fn is_terminal(stream: &str) -> Step {
    Step {
        answer: "Bool",
        action: format!("host_console FullAccess Bool (is_terminal {stream})"),
        check: "match seen { True ↦ failed; False ↦ {next} }".into(),
    }
}

/// The check asks for exactly `count` bytes, so a step that is given another
/// step's count is seen.
fn random(count: &str, bytes: u8) -> Step {
    Step {
        answer: "Taken",
        action: format!("host_entropy FullAccess Taken (random_bytes {count})"),
        check: format!(
            "match seen {{ Err _ ↦ failed; Ok got ↦ \
             match eq_int (bytes_length got) ({bytes} : Int) {{ True ↦ {{next}}; False ↦ failed }} }}"
        ),
    }
}

/// The check asks for `count` bytes that begin with `first`.
fn read(count: u8, first: u8) -> Step {
    Step {
        answer: "(Result IOError ReadResult)",
        action: format!(
            "host_console FullAccess (Result IOError ReadResult) (read ConsoleStream.Stdin ({count} : Int))"
        ),
        check: format!(
            "match seen {{ Err _ ↦ failed; Ok got ↦ match got {{ ReadResult.Eof ↦ failed; \
             ReadResult.Chunk octets ↦ match eq_int (bytes_length octets) ({count} : Int) {{ \
             False ↦ failed; True ↦ match bytes_to_list octets {{ Nil ↦ failed; Cons byte _ ↦ \
             match byte {{ {first} ↦ {{next}}; _ ↦ failed }} }} }} }} }}"
        ),
    }
}

fn clock() -> Step {
    Step {
        answer: "MonotonicInstant",
        action: "host_clock FullAccess MonotonicInstant monotonic_now".into(),
        check: "match seen { MonotonicInstant.MkMonotonicInstant at ↦ \
                match leq_int (0 : Int) at { True ↦ {next}; False ↦ failed } }"
            .into(),
    }
}

fn metadata() -> Step {
    Step {
        answer: "Seen",
        action: "resourceMetadata FullAccess held".into(),
        check: "match seen { Err _ ↦ failed; Ok _ ↦ {next} }".into(),
    }
}

const STDOUT: &str = "ConsoleStream.Stdout";
const CHOSEN: &str = "(chosen name)";
const PASSED: &str = "passed";

impl Step {
    /// This step, and `next` whatever the answer is.
    fn then(&self, next: &str) -> String {
        format!(
            "host_bind FullAccess {} Body ({}) (λ_. {next})",
            self.answer, self.action
        )
    }

    /// This step, a check of its answer, and then `next`.
    fn checked(&self, next: &str) -> String {
        let check = self.check.replace("{next}", next);
        format!(
            "host_bind FullAccess {} Body ({}) (λseen. {check})",
            self.answer, self.action
        )
    }
}

/// `body` in the bracket that `opener` opens. The body may read `name`, the
/// first argument, and `held`, the resource.
fn in_bracket(error: &str, opener: &str, body: &str) -> String {
    format!(
        "{PRELUDE}
proc main (input : ProcessInput) (caps : ProgramCaps FullAccess)
    : HostIO FullAccess ExitCode visits [FS, Console, Clock, Entropy] =
  match caps {{ ProgramCaps.MkProgramCaps cap ↦ match input {{ MkProcessInput arguments _ _ ↦ match arguments {{
    Nil ↦ host_pure FullAccess ExitCode (ExitCode.Failure (99 : UInt8));
    Cons name _ ↦
      host_bind FullAccess (Result {error} (ResourceBracketResult Unit Unit)) ExitCode
        ({opener} (λheld. {body}))
        (λoutcome. host_pure FullAccess ExitCode (status {error} outcome)) }} }} }}
"
    )
}

fn in_buffer(body: &str) -> String {
    in_bracket(
        "ResourceError",
        "withBuffer FullAccess Unit Unit (8 : Int)",
        body,
    )
}

fn in_directory(body: &str) -> String {
    in_bracket(
        "FileError",
        "withDirectory FullAccess Unit Unit cap (bytes_encode \"held.d\")",
        body,
    )
}

fn in_file(body: &str) -> String {
    in_bracket(
        "FileError",
        "withResource FullAccess Unit Unit cap (bytes_encode \"held.bin\") ResourceOpenMode.ResourceMetadata",
        body,
    )
}

/// Builds `source` with the `ken` binary and hands each lane's command to
/// `check`, in a folder that holds `held.d` and `held.bin`.
fn in_both_lanes(source: &str, mut check: impl FnMut(&str, Command)) {
    // Inside the package, so that the catalog is found.
    let directory = tempfile::tempdir_in(env!("CARGO_MANIFEST_DIR")).expect("program directory");
    let path = directory.path().join("program.ken");
    let profile = directory.path().join("profile.json");
    let artifact = directory.path().join("native");
    std::fs::write(&path, source).expect("write the program");
    std::fs::write(&profile, PROFILE).expect("write the profile");
    std::fs::write(directory.path().join("held.bin"), b"held").expect("write the held file");
    std::fs::create_dir(directory.path().join("held.d")).expect("create the held directory");
    std::fs::create_dir(&artifact).expect("artifact directory");
    let ken = Path::new(env!("CARGO_BIN_EXE_ken"));
    let mut interpreter = Command::new(ken);
    interpreter.arg("run").arg(&path).arg("--");
    interpreter.current_dir(directory.path());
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
    let mut native = Command::new(artifact.join("ken-starter"));
    native.current_dir(directory.path());
    check("native", native);
}

/// The outcome in both lanes with the argument `a` and with `ab`, which choose
/// different streams, on the standard input `abcdefgh`.
#[track_caller]
fn assert_runs(source: &str, stdout: &str, stderr: &str, status: i32) {
    in_both_lanes(source, |lane, command| {
        for name in ["a", "ab"] {
            let mut input = tempfile::tempfile().expect("an input file");
            std::io::Write::write_all(&mut input, b"abcdefgh").expect("write the input");
            std::io::Seek::rewind(&mut input).expect("rewind the input");
            let mut run = Command::new(command.get_program());
            let done = run
                .args(command.get_args())
                .arg(name)
                .current_dir(command.get_current_dir().expect("a folder"))
                .stdin(input)
                .output()
                .expect("the program runs");
            assert_eq!(
                (
                    String::from_utf8_lossy(&done.stdout).as_ref(),
                    String::from_utf8_lossy(&done.stderr).as_ref(),
                    done.status.code()
                ),
                (stdout, stderr, Some(status)),
                "{lane}, {name}"
            );
        }
    });
}

/// The body reaches its end, after it has written `stdout`.
#[track_caller]
fn assert_passes(source: &str, stdout: &str) {
    assert_runs(source, stdout, "", 5);
}

#[test]
fn repeat_write() {
    let body = write("one").checked(&write("two").then(PASSED));
    assert_passes(&in_buffer(&body), "one\ntwo\n");
}

#[test]
fn repeat_write_to_another_stream() {
    let body = write("one").checked(&write_to("Stderr", "two").then(PASSED));
    assert_runs(&in_buffer(&body), "one\n", "two\n", 5);
}

#[test]
fn repeat_write_where_the_first_failed() {
    let source = in_buffer(&format!(
        "host_bind FullAccess Said Body ({}) (λseen. match seen {{ Err _ ↦ {}; Ok _ ↦ passed }})",
        write("one").action,
        write_to("Stderr", "no room").then("failed")
    ));
    in_both_lanes(&source, |lane, mut command| {
        let full = std::fs::OpenOptions::new()
            .write(true)
            .open("/dev/full")
            .expect("a full device");
        let done = command
            .arg("a")
            .stdin(Stdio::null())
            .stdout(full)
            .output()
            .expect("the program runs");
        assert_eq!(
            (
                String::from_utf8_lossy(&done.stderr).as_ref(),
                done.status.code()
            ),
            ("no room\n", Some(6)),
            "{lane}"
        );
    });
}

#[test]
fn repeat_write_three_deep() {
    let body = write("one").checked(&write("two").checked(&write("three").then(PASSED)));
    assert_passes(&in_buffer(&body), "one\ntwo\nthree\n");
}

#[test]
fn repeat_write_in_a_directory() {
    let body = write("one").checked(&write("two").then(PASSED));
    assert_passes(&in_directory(&body), "one\ntwo\n");
}

#[test]
fn repeat_read() {
    let body = read(2, b'a').checked(&read(3, b'c').checked(PASSED));
    assert_passes(&in_buffer(&body), "");
}

#[test]
fn repeat_flush() {
    let body = flush(STDOUT).checked(&flush(STDOUT).checked(PASSED));
    assert_passes(&in_buffer(&body), "");
}

#[test]
fn repeat_flush_of_a_chosen_stream() {
    let body = flush(CHOSEN).checked(&flush(CHOSEN).checked(PASSED));
    assert_passes(&in_buffer(&body), "");
}

#[test]
fn repeat_is_terminal() {
    let body = is_terminal(STDOUT).checked(&is_terminal(STDOUT).checked(PASSED));
    assert_passes(&in_buffer(&body), "");
}

#[test]
fn repeat_is_terminal_of_a_chosen_stream() {
    let body = is_terminal(CHOSEN).checked(&is_terminal(CHOSEN).checked(PASSED));
    assert_passes(&in_buffer(&body), "");
}

#[test]
fn repeat_random_bytes() {
    let second = random(
        "(add_int (3 : Int) (bytes_length (bytes_encode \"ab\")))",
        5,
    );
    let body = random("(2 : Int)", 2).checked(&second.checked(PASSED));
    assert_passes(&in_buffer(&body), "");
}

#[test]
fn onward_two_writes() {
    let body = write("one").checked(&write("two").then(&write("three").then(PASSED)));
    assert_passes(&in_buffer(&body), "one\ntwo\nthree\n");
}

#[test]
fn onward_three_writes() {
    let rest = write("two").then(&write("three").then(&write("four").then(PASSED)));
    assert_passes(
        &in_buffer(&write("one").checked(&rest)),
        "one\ntwo\nthree\nfour\n",
    );
}

#[test]
fn onward_two_writes_after_a_second_check() {
    let rest = write("three").then(&write("four").then(PASSED));
    let body = write("one").checked(&write("two").checked(&rest));
    assert_passes(&in_buffer(&body), "one\ntwo\nthree\nfour\n");
}

#[test]
fn onward_two_writes_in_a_directory() {
    let body = write("one").checked(&write("two").then(&write("three").then(PASSED)));
    assert_passes(&in_directory(&body), "one\ntwo\nthree\n");
}

#[test]
fn onward_a_checked_write() {
    let body = write("one").checked(&write("two").then(&write("three").checked(PASSED)));
    assert_passes(&in_buffer(&body), "one\ntwo\nthree\n");
}

#[test]
fn onward_a_flush() {
    let body = write("one").checked(&write("two").then(&flush(STDOUT).then(PASSED)));
    assert_passes(&in_buffer(&body), "one\ntwo\n");
}

#[test]
fn onward_random_bytes() {
    let rest = random("(3 : Int)", 3).then(&random("(5 : Int)", 5).checked(PASSED));
    assert_passes(&in_buffer(&random("(2 : Int)", 2).checked(&rest)), "");
}

#[test]
fn onward_two_clock_readings() {
    let body = clock().checked(&clock().then(&clock().then(PASSED)));
    assert_passes(&in_buffer(&body), "");
}

#[test]
fn onward_a_write_after_a_clock_reading() {
    let body = clock().checked(&clock().then(&write("two").then(PASSED)));
    assert_passes(&in_buffer(&body), "two\n");
}

/// A file operation sits under one wrapper, so only the second fault is here.
#[test]
fn onward_two_metadata_readings() {
    let body = metadata().checked(&metadata().then(&metadata().then(PASSED)));
    assert_passes(&in_file(&body), "");
}

#[test]
fn onward_a_write_after_a_metadata_reading() {
    let body = metadata().checked(&metadata().then(&write("two").then(PASSED)));
    assert_passes(&in_file(&body), "two\n");
}

#[test]
fn neighbour_flush_in_the_arm_of_a_write() {
    let body = write("one").checked(&flush(STDOUT).checked(&write("two").then(PASSED)));
    assert_passes(&in_buffer(&body), "one\ntwo\n");
}

#[test]
fn neighbour_writes_without_a_check() {
    let body = write("one").then(&write("two").then(&write("three").then(PASSED)));
    assert_passes(&in_buffer(&body), "one\ntwo\nthree\n");
}

#[test]
fn neighbour_metadata_read_twice() {
    let body = metadata().checked(&metadata().then(PASSED));
    assert_passes(&in_file(&body), "");
}

/// RT-NATIVE-PREPARED-LOOP-IN-A-BRACKET-BODY: `run` prepares in `steps` steps,
/// the first of which can stop it, and then takes three turns. One bracket is
/// open meanwhile.
fn prepared_loop(steps: &[&str], turn: &str) -> String {
    let say = |text: &str| {
        format!("host_console FullAccess Said (write ConsoleStream.Stdout (bytes_encode \"{text}\\n\"))")
    };
    let mut rest = "turns (Suc (Suc (Suc Zero)))".to_string();
    for text in steps[1..].iter().rev() {
        rest = format!("host_bind FullAccess Said ExitCode ({}) (λ_. {rest})", say(text));
    }
    let bracket = "ResourceError";
    format!(
        "{PRELUDE}
proc turns (left : Nat) : HostIO FullAccess ExitCode visits [FS, Console] =
  match left {{
    Zero ↦ host_pure FullAccess ExitCode ExitCode.Success;
    Suc rest ↦ {turn}
  }}

proc run : HostIO FullAccess ExitCode visits [FS, Console] =
  host_bind FullAccess Said ExitCode ({first})
    (λdone. match done {{ Err _ ↦ host_pure FullAccess ExitCode (ExitCode.Failure (4 : UInt8)); Ok _ ↦ {rest} }})

proc main (_input : ProcessInput) (_caps : ProgramCaps FullAccess)
    : HostIO FullAccess ExitCode visits [FS, Console] =
  host_bind FullAccess (Result {bracket} (ResourceBracketResult Unit Unit)) ExitCode
    (withBuffer FullAccess Unit Unit (8 : Int)
      (λ_. host_bind FullAccess ExitCode Body run (λcode. match code {{
        ExitCode.Success ↦ host_bind FullAccess Said Body ({last}) (λ_. passed);
        ExitCode.Failure _ ↦ failed }})))
    (λoutcome. host_pure FullAccess ExitCode (status {bracket} outcome))
",
        first = say(steps[0]),
        last = say("end")
    )
}

fn writing_turn() -> &'static str {
    "host_bind FullAccess Said ExitCode \
     (host_console FullAccess Said (write ConsoleStream.Stdout (bytes_encode \"w\\n\"))) (λ_. turns rest)"
}

fn bracket_turn() -> &'static str {
    "host_bind FullAccess (Result ResourceError (ResourceBracketResult Unit Unit)) ExitCode \
     (withBuffer FullAccess Unit Unit (8 : Int) (λ_. passed)) (λ_. turns rest)"
}

#[test]
fn onward_a_loop_after_three_steps() {
    let source = prepared_loop(&["one", "two", "three"], writing_turn());
    assert_passes(&source, "one\ntwo\nthree\nw\nw\nw\nend\n");
}

#[test]
fn onward_a_loop_whose_first_step_fails() {
    let source = prepared_loop(&["one", "two", "three"], writing_turn());
    in_both_lanes(&source, |lane, mut command| {
        let full = std::fs::OpenOptions::new()
            .write(true)
            .open("/dev/full")
            .expect("a full device");
        let done = command
            .arg("a")
            .stdin(Stdio::null())
            .stdout(full)
            .output()
            .expect("the program runs");
        assert_eq!(done.status.code(), Some(6), "{lane}: {done:?}");
    });
}

#[test]
fn neighbour_loop_with_a_bracket_after_three_steps() {
    let source = prepared_loop(&["one", "two", "three"], bracket_turn());
    assert_passes(&source, "one\ntwo\nthree\nend\n");
}

#[test]
fn neighbour_loop_after_one_step() {
    let source = prepared_loop(&["one"], writing_turn());
    assert_passes(&source, "one\nw\nw\nw\nend\n");
}

#[test]
fn neighbour_loop_with_a_bracket_after_one_step() {
    let source = prepared_loop(&["one"], bracket_turn());
    assert_passes(&source, "one\nend\n");
}

/// One write for each letter of `steps`, the first writes `a`, the next `b`: `u`
/// is one whose answer nobody looks at, `c` one whose answer is checked. The
/// last goes on with `end`.
fn writes(steps: &str, end: &str) -> String {
    let steps = steps.char_indices().rev();
    steps.fold(end.to_string(), |next, (at, kind)| {
        let step = write(&steps_name(at));
        match kind {
            'u' => step.then(&next),
            'c' => step.checked(&next),
            _ => panic!("a step is `u` or `c`"),
        }
    })
}

fn steps_name(at: usize) -> String {
    char::from(b'a' + u8::try_from(at).expect("few steps")).to_string()
}

/// Every step of `steps` is performed once and in its order.
#[track_caller]
fn assert_writes(steps: &str) {
    let written: String = (0..steps.len()).map(|at| steps_name(at) + "\n").collect();
    assert_passes(&in_buffer(&writes(steps, PASSED)), &written);
}

#[test]
fn unchecked_step_before_two_checks_and_two_after() {
    assert_writes("uccuu");
}

#[test]
fn unchecked_step_before_two_checks_and_one_after() {
    assert_writes("uccu");
}

#[test]
fn unchecked_steps_two_before_two_checks_and_two_after() {
    assert_writes("uuccuu");
}

#[test]
fn unchecked_steps_two_after_two_checks() {
    assert_writes("ccuu");
}

#[test]
fn unchecked_steps_three_after_two_checks() {
    assert_writes("ccuuu");
}

#[test]
fn unchecked_step_between_two_checks() {
    assert_writes("cucuu");
}

#[test]
fn unchecked_steps_before_and_between_the_checks() {
    assert_writes("ucuccuu");
}

#[test]
fn unchecked_step_before_one_check() {
    assert_writes("ucuu");
}

/// The two last steps stand in the other arm, so this run does not take them.
#[test]
fn unchecked_steps_where_the_second_check_failed() {
    let other = write("d").then(&write("e").then(PASSED));
    let check = format!("match seen {{ Err _ ↦ {other}; Ok _ ↦ {{next}} }}");
    let last = Step {
        check,
        ..write("c")
    };
    let body = write("a").then(&write("b").checked(&last.checked(PASSED)));
    assert_passes(&in_buffer(&body), "a\nb\nc\n");
}

#[test]
fn unchecked_step_before_two_checks_in_a_directory() {
    assert_passes(&in_directory(&writes("uccuu", PASSED)), "a\nb\nc\nd\ne\n");
}

/// The same steps as the body of `main`, without a resource.
#[test]
fn unchecked_step_before_two_checks_without_a_bracket() {
    let steps = writes("uccuu", PASSED).replace(" Body ", " ExitCode ");
    let ends =
        |status: u8| format!("host_pure FullAccess ExitCode (ExitCode.Failure ({status} : UInt8))");
    let steps = steps.replace(PASSED, &ends(5)).replace("failed", &ends(6));
    let source = format!(
        "{PRELUDE}
proc main (_input : ProcessInput) (_caps : ProgramCaps FullAccess)
    : HostIO FullAccess ExitCode visits [FS, Console] =
  {steps}
"
    );
    assert_passes(&source, "a\nb\nc\nd\ne\n");
}
