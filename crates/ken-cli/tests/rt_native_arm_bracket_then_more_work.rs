//! RT-NATIVE-ARM-BRACKET-THEN-MORE-WORK: one arm of a match opens a resource,
//! performs a step with it and another one after it, and the program goes on
//! after the match.
//!
//! The write in the bracket and the write after it are performed by two
//! different compiled functions. The planner took them for one step, because
//! both are the same operation of the same function, and refused the build
//! with "has a mixed-owner transport stage". It now looks at each step alone
//! (Architect `evt_5zcr1qe1dn7et`).
//!
//! Promise class: durable invariant. The interpreter is the oracle for a native
//! program (`spec/40-runtime/45-native-backend.md` section 4). MEASURED: every
//! program first gives its stated output under `ken run`; the native program
//! then gives the same stdout, stderr and exit status for arguments that take
//! each arm, with standard output normal and full. Three programs are also
//! compared by their ordered effects. CLAIMED: the steps of the chosen arm are
//! performed once, in their order, and a resource is released before the step
//! that follows it. THE GAP: one step that is emitted both by a declared
//! function and by a continuation is still refused, and no program is known
//! that reaches that refusal. These rows were built before the repair too, so
//! they show that nothing was lost, not that the repair works: `controls`,
//! `a_buffer_in_an_open_file`, `a_file_and_a_buffer_in_an_arm`,
//! `a_loop_in_the_buffer_and_after_it`, `brackets_that_are_given_what_follows`
//! and `a_buffer_on_each_turn_of_a_recursion`. No recursive form was found that
//! needed the repair. With an outer buffer, the arguments are taken out of the
//! input inside it: taken out before, the build is refused as an
//! "UnsupportedRouteEdge", also without a step in the buffer or after it.

#![cfg(all(target_os = "linux", target_env = "gnu"))]

use std::process::{Command, Output, Stdio};

use ken_runtime::HostOpV1;

const KEN: &str = env!("CARGO_BIN_EXE_ken");
const PROFILE: &str = include_str!("fixtures/rt_native_result_join_phase/profile.json");
const NEXT_STEP: &str =
    include_str!("fixtures/rt_native_arm_bracket_then_more_work/next_step_given_to_a_function.ken");
const FILE_READ: &str =
    include_str!("fixtures/rt_native_arm_bracket_then_more_work/file_read_in_an_arm.ken");
const FILE_AND_BUFFER: &str =
    include_str!("fixtures/rt_native_arm_bracket_then_more_work/file_and_buffer_in_an_arm.ken");
const BUFFER_IN_FILE: &str =
    include_str!("fixtures/rt_native_arm_bracket_then_more_work/buffer_in_an_open_file.ken");

/// A generated program exits with 7 if its body passed, 8 if it failed.
const PASSED: i32 = 7;
const FAILED: i32 = 8;

const PRELUDE: &str = r#"program capabilities FS FullAccess

import Capability.Console.Text (flush, write)

import Capability.Process.Exit (host_bind, host_console, host_pure)

import Capability.System.Resource
  (ResourceBodyErr, ResourceBodyOk, ResourceBodyResult, ResourceBracketOk, ResourceBracketResult,
    withBuffer)

const Body : Type = ResourceBodyResult Unit Unit

const Said : Type = Result IOError Unit

const Bracket : Type = Result ResourceError (ResourceBracketResult Unit Unit)

const Texts : Type = ResourceBodyResult Unit Bytes

const passed : HostIO FullAccess Body = host_pure FullAccess Body (ResourceBodyOk Unit Unit MkUnit)

const failed : HostIO FullAccess Body = host_pure FullAccess Body (ResourceBodyErr Unit Unit MkUnit)

fn t (text : String) : Bytes = bytes_encode text

fn arguments (input : ProcessInput) : List Bytes =
  match input { MkProcessInput args _ _ ↦ args }

fn count (list : List Bytes) : Nat = match list { Nil ↦ Zero; Cons _ rest ↦ Suc (count rest) }

proc say (text : Bytes) (next : HostIO FullAccess Body) : HostIO FullAccess Body visits [FS, Console] =
  host_bind FullAccess Said Body (host_console FullAccess Said (write ConsoleStream.Stdout text)) (λ_. next)

proc checked (text : Bytes) (next : HostIO FullAccess Body) : HostIO FullAccess Body visits [FS, Console] =
  host_bind FullAccess Said Body (host_console FullAccess Said (write ConsoleStream.Stdout text))
    (λdone. match done { Err _ ↦ failed; Ok _ ↦ next })

proc sync (next : HostIO FullAccess Body) : HostIO FullAccess Body visits [FS, Console] =
  host_bind FullAccess Said Body (host_console FullAccess Said (flush ConsoleStream.Stdout)) (λ_. next)

proc checked_sync (next : HostIO FullAccess Body) : HostIO FullAccess Body visits [FS, Console] =
  host_bind FullAccess Said Body (host_console FullAccess Said (flush ConsoleStream.Stdout))
    (λdone. match done { Err _ ↦ failed; Ok _ ↦ next })

proc then_z (action : HostIO FullAccess Bracket) : HostIO FullAccess Body visits [FS, Console] =
  host_bind FullAccess Bracket Body action
    (λseen. match seen { Ok (ResourceBracketOk _) ↦ say (t "z") passed; Ok _ ↦ failed; Err _ ↦ failed })

proc then_nothing (action : HostIO FullAccess Bracket) : HostIO FullAccess Body visits [FS, Console] =
  host_bind FullAccess Bracket Body action
    (λseen. match seen { Ok (ResourceBracketOk _) ↦ passed; Ok _ ↦ failed; Err _ ↦ failed })

proc steps (left : Nat) : HostIO FullAccess Body visits [FS, Console] =
  match left { Zero ↦ passed; Suc rest ↦ say (t "s") (steps rest) }

proc checked_walk (list : List Bytes) (last : Bytes) : HostIO FullAccess Body visits [FS, Console] =
  match list { Nil ↦ checked last passed; Cons text rest ↦ checked text (checked_walk rest last) }

proc finish (text : Bytes) (code : ExitCode) : HostIO FullAccess ExitCode visits [FS, Console] =
  host_bind FullAccess Said ExitCode (host_console FullAccess Said (write ConsoleStream.Stdout text))
    (λ_. host_pure FullAccess ExitCode code)
"#;

/// A program that runs `body` and then writes `k` if it passed, `x` if not.
/// `body` sees the process input as `input`.
fn program(more: &str, body: &str) -> String {
    format!(
        r#"{PRELUDE}{more}
proc main (input : ProcessInput) (_caps : ProgramCaps FullAccess)
    : HostIO FullAccess ExitCode visits [FS, Console] =
  host_bind FullAccess Body ExitCode ({body})
    (λseen. match seen {{
      ResourceBodyOk _ ↦ finish (t "k") (ExitCode.Failure ({PASSED} : UInt8));
      ResourceBodyErr _ ↦ finish (t "x") (ExitCode.Failure ({FAILED} : UInt8))
    }})
"#
    )
}

/// `none` without an argument, `some` with one, which it sees as `a`, and the
/// other arguments as `rest`. All of them are `args`.
fn arms(none: &str, some: &str) -> String {
    format!(
        "match input {{ MkProcessInput args _ _ ↦ match args {{ Nil ↦ {none}; Cons a rest ↦ {some} }} }}"
    )
}

/// Opens a buffer, runs `body`.
fn buffer(body: &str) -> String {
    format!("(withBuffer FullAccess Unit Unit (8 : Int) (λ_. {body}))")
}

/// Opens a buffer, runs `body`, releases the buffer, runs `next`.
fn bracket(body: &str, next: &str) -> String {
    format!(
        r#"host_bind FullAccess Bracket Body {}
          (λended. match ended {{ Ok (ResourceBracketOk _) ↦ {next}; Ok _ ↦ say (t "E") failed; Err _ ↦ failed }})"#,
        buffer(body)
    )
}

fn say(text: &str, next: &str) -> String {
    format!(r#"say (t "{text}") ({next})"#)
}

fn checked(text: &str, next: &str) -> String {
    format!(r#"checked (t "{text}") ({next})"#)
}

/// A folder with the program, its build and the file `in.dat`.
struct Built {
    folder: tempfile::TempDir,
    output: Output,
}

impl Built {
    fn new(source: &str) -> Self {
        // Inside the package, so that the catalog is found.
        let folder = tempfile::tempdir_in(env!("CARGO_MANIFEST_DIR")).unwrap();
        std::fs::write(folder.path().join("program.ken"), source).unwrap();
        std::fs::write(folder.path().join("profile.json"), PROFILE).unwrap();
        std::fs::write(folder.path().join("in.dat"), "abcdefgh").unwrap();
        std::fs::create_dir(folder.path().join("artifact")).unwrap();
        let output = Command::new(KEN)
            .args(["native-build", "program.ken", "artifact", "profile.json"])
            .current_dir(folder.path())
            .output()
            .unwrap();
        Self { folder, output }
    }

    /// The exit status, stdout and stderr of a program that gets `arguments`.
    fn run(
        &self,
        mut command: Command,
        arguments: &[&str],
        full: bool,
    ) -> (Option<i32>, String, String) {
        let stdout = if full {
            Stdio::from(std::fs::File::create("/dev/full").unwrap())
        } else {
            Stdio::piped()
        };
        let done = command
            .args(arguments)
            .current_dir(self.folder.path())
            .env_remove("RUST_MIN_STACK")
            .stdin(Stdio::null())
            .stdout(stdout)
            .stderr(Stdio::piped())
            .spawn()
            .unwrap()
            .wait_with_output()
            .unwrap();
        let text = |bytes: &[u8]| String::from_utf8_lossy(bytes).into_owned();
        (done.status.code(), text(&done.stdout), text(&done.stderr))
    }

    /// Both lanes write `stdout` and exit with `status`; if standard output is
    /// full, they exit with `full`.
    #[track_caller]
    fn assert_same(&self, arguments: &[&str], stdout: &str, status: i32, full: i32) {
        assert!(self.output.status.success(), "{:?}", self.output);
        let executable = String::from_utf8(self.output.stdout.clone()).unwrap();
        for to_full in [false, true] {
            let mut command = Command::new(KEN);
            command.args(["run", "program.ken", "--"]);
            let interpreted = self.run(command, arguments, to_full);
            let (code, said) = if to_full {
                (full, "")
            } else {
                (status, stdout)
            };
            assert_eq!(
                (interpreted.0, interpreted.1.as_str()),
                (Some(code), said),
                "{arguments:?}"
            );
            assert_eq!(
                self.run(Command::new(executable.trim()), arguments, to_full),
                interpreted,
                "{arguments:?}"
            );
        }
    }
}

/// Without an argument, with `a`, and with `a bc`, the body passes and the
/// program writes what `expected` says. If standard output is full, it exits
/// with `full`.
#[track_caller]
fn assert_body(more: &str, body: &str, expected: [&str; 3], full: i32) {
    let built = Built::new(&program(more, body));
    for (arguments, stdout) in [&[][..], &["a"], &["a", "bc"]].into_iter().zip(expected) {
        built.assert_same(arguments, stdout, PASSED, full);
    }
}

fn then_z(body: &str) -> String {
    format!("then_z {}", buffer(body))
}

fn say_a() -> &'static str {
    "say a passed"
}

/// The frame's smallest program.
#[test]
fn a_buffer_in_one_arm_and_a_write_after_it() {
    let body = arms(&then_z(&say("m", "passed")), say_a());
    assert_body("", &body, ["mzk", "ak", "ak"], PASSED);
}

#[test]
fn the_same_while_another_buffer_is_open() {
    let body = bracket(&arms(&then_z(&say("m", "passed")), say_a()), "passed");
    assert_body("", &body, ["mzk", "ak", "ak"], PASSED);
}

#[test]
fn the_buffer_is_in_the_other_arm() {
    let body = bracket(&arms(&say("m", "passed"), &then_z(say_a())), "passed");
    assert_body("", &body, ["mk", "azk", "azk"], PASSED);
}

#[test]
fn a_buffer_in_both_arms() {
    let some = format!("say a ({})", then_z("passed"));
    let body = bracket(&arms(&then_z(&say("m", "passed")), &some), "passed");
    assert_body("", &body, ["mzk", "azk", "azk"], PASSED);
}

/// The arm calls a procedure that opens the buffer and is given the next step
/// as a function.
#[test]
fn the_next_step_is_given_to_a_function() {
    let built = Built::new(NEXT_STEP);
    for arguments in [&[][..], &["a"]] {
        built.assert_same(arguments, "q\nb\nx\n", 0, 4);
    }
}

/// The match here is the one on the answer of the write before.
#[test]
fn a_second_buffer_after_a_checked_step() {
    let inner = bracket(&say("i", "passed"), &say("o", "passed"));
    let body = bracket(&checked("1", &inner), "passed");
    assert_body("", &body, ["1iok"; 3], FAILED);
    let body = bracket(&checked("1", &say("2", &inner)), "passed");
    assert_body("", &body, ["12iok"; 3], FAILED);
}

#[test]
fn a_second_buffer_whose_first_step_is_chosen() {
    let write = |text| format!(r#"host_console FullAccess Said (write ConsoleStream.Stdout {text})"#);
    let chosen = format!(
        "host_bind FullAccess Said Body ({}) (λ_. {})",
        arms(&write(r#"(t "n")"#), &write("a")),
        say("i", "passed")
    );
    let inner = bracket(&chosen, &say("o", "passed"));
    let body = bracket(&checked("1", &inner), "passed");
    assert_body("", &body, ["1niok", "1aiok", "1aiok"], FAILED);
}

#[test]
fn a_loop_after_the_buffer() {
    let none = bracket(&say("m", "passed"), "steps (Suc (Suc Zero))");
    let some = bracket(&say("n", "passed"), "steps (count args)");
    assert_body("", &arms(&none, &some), ["mssk", "nsk", "nssk"], PASSED);
}

#[test]
fn a_loop_in_the_buffer_and_after_it() {
    let none = bracket(
        r#"checked_walk (Nil Bytes) (t "m")"#,
        r#"checked_walk (Nil Bytes) (t "z")"#,
    );
    let some = bracket(
        "checked_walk rest a",
        r#"checked_walk (Cons Bytes a rest) (t "z")"#,
    );
    let expected = ["mzk", "aazk", "bcaabczk"];
    assert_body("", &arms(&none, &some), expected, FAILED);
}

/// What the bracket answers is written after it.
#[test]
fn the_answer_of_the_bracket_is_written() {
    let more = r#"
proc twice (text : Bytes) : HostIO FullAccess Texts visits [FS, Console] =
  host_bind FullAccess Said Texts (host_console FullAccess Said (write ConsoleStream.Stdout text))
    (λdone. match done {
      Ok _ ↦ host_pure FullAccess Texts (ResourceBodyOk Unit Bytes (bytes_concat text text));
      Err _ ↦ host_pure FullAccess Texts (ResourceBodyOk Unit Bytes (t "F"))
    })
"#;
    let some = "host_bind FullAccess (Result ResourceError (ResourceBracketResult Unit Bytes)) Body
        (withBuffer FullAccess Unit Bytes (8 : Int) (λ_. twice a))
        (λended. match ended { Ok (ResourceBracketOk both) ↦ checked both (say a passed); Ok _ ↦ failed; Err _ ↦ failed })";
    let body = arms(&say("n", "passed"), some);
    let built = Built::new(&program(more, &body));
    built.assert_same(&[], "nk", PASSED, PASSED);
    built.assert_same(&["a"], "aaaak", PASSED, FAILED);
}

/// Three brackets in a row, each of which is given what follows it.
#[test]
fn brackets_that_are_given_what_follows() {
    let more = format!(
        "
proc around (text : Bytes) (next : HostIO FullAccess Body) : HostIO FullAccess Body visits [FS, Console] =
  {}
",
        bracket("say text passed", r#"checked (t "z") next"#)
    );
    let some = r#"around a (checked a (around (t "r") (say a passed)))"#;
    let body = arms(r#"around (t "m") (say (t "p") passed)"#, some);
    assert_body(&more, &body, ["mzpk", "azarzak", "azarzak"], FAILED);
}

#[test]
fn writes_and_flushes_in_the_buffer_and_after_it() {
    let none = bracket(
        &checked("m", "checked_sync passed"),
        &checked("z", &format!("checked_sync ({})", checked("y", "passed"))),
    );
    let some = bracket(
        "checked_sync (checked a (checked_sync passed))",
        r#"checked a (sync (say (t "y") (checked_sync passed)))"#,
    );
    assert_body("", &arms(&none, &some), ["mzyk", "aayk", "aayk"], FAILED);
}

/// The body of the bracket fails, and the arm writes that.
#[test]
fn a_body_that_fails() {
    let none = bracket(&say("m", "failed"), &say("z", "passed"));
    let built = Built::new(&program("", &arms(&none, say_a())));
    built.assert_same(&[], "mEx", FAILED, FAILED);
    built.assert_same(&["a"], "ak", PASSED, PASSED);
}

/// A recursive procedure whose turns each choose between a buffer with a write
/// after it and a plain write, and then go on.
fn turns() -> String {
    let buffered = bracket("say a passed", &say("z", "passed"));
    let more = format!(
        "
proc turns (list : List Bytes) : HostIO FullAccess Body visits [FS, Console] =
  match list {{ Nil ↦ passed; Cons a rest ↦
    host_bind FullAccess Body Body
      (match eq_int (bytes_length a) (1 : Int) {{ True ↦ {buffered}; False ↦ say a passed }})
      (λ_. turns rest) }}
"
    );
    program(&more, "turns (arguments input)")
}

#[test]
fn a_buffer_on_each_turn_of_a_recursion() {
    let built = Built::new(&turns());
    built.assert_same(&[], "k", PASSED, PASSED);
    built.assert_same(&["a", "bc", "d"], "azbcdzk", PASSED, PASSED);
}

/// The arm opens a file, writes, reads the file and writes what it read, closes
/// the file and writes again. The write has to be the first step with the file:
/// it is the one that the arm's own function performs.
#[test]
fn a_file_read_in_an_arm() {
    let built = Built::new(FILE_READ);
    built.assert_same(&[], "none", 0, 0);
    built.assert_same(&["in.dat"], "reading abcde closed", 0, 0);
    built.assert_same(&["missing"], "no file", 8, 8);
}

/// The arm opens a file and a buffer, reads, closes both and writes what it
/// read.
#[test]
fn a_file_and_a_buffer_in_an_arm() {
    let built = Built::new(FILE_AND_BUFFER);
    built.assert_same(&[], "none-", 0, 0);
    built.assert_same(&["in.dat"], "abcdedone", 0, 0);
    built.assert_same(&["missing"], "no fileopen", 9, 9);
}

/// The body answers with the result of a recursive function.
#[test]
fn a_buffer_in_an_open_file() {
    let built = Built::new(BUFFER_IN_FILE);
    built.assert_same(&["x", "y"], "", 0, 0);
    std::fs::remove_file(built.folder.path().join("in.dat")).unwrap();
    built.assert_same(&["x", "y"], "", 20, 20);
}

/// Both lanes perform `expected`, with equal requests and answers.
#[track_caller]
fn assert_effects(name: &str, source: &str, arguments: &[&str], expected: &[HostOpV1]) {
    let folder = tempfile::tempdir().unwrap();
    std::fs::write(folder.path().join("in.dat"), "abcdefgh").unwrap();
    let roots = [std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages")];
    let built = ken_cli::build_native_program_with_roots(
        source,
        ken_cli::SourceFormat::Ken,
        &roots,
        name,
        folder.path(),
        ken_runtime::boundary_resource_profile::starter_smoke_profile(),
    )
    .unwrap();
    let native = ken_runtime::run_bound_process_effect_observation(
        &built.artifact,
        &ken_runtime::NativeEffectRunOptionsV1 {
            arguments: arguments.iter().map(|text| (*text).into()).collect(),
            environment: Vec::new(),
            cwd: folder.path().to_owned(),
            plan_hash: built.plan_transport_hash,
        },
    )
    .unwrap();
    let interpreted = ken_cli::run_program_effect_observation(
        source,
        ken_cli::SourceFormat::Ken,
        &roots,
        &arguments
            .iter()
            .map(|text| text.as_bytes().to_vec())
            .collect::<Vec<_>>(),
        &[],
        folder.path().as_os_str().as_encoded_bytes(),
        &mut ken_interp::PosixHost::new_at(folder.path()),
    )
    .unwrap();
    let operations: Vec<_> = native
        .effect_trace
        .iter()
        .map(|event| event.operation)
        .collect();
    assert_eq!(operations, expected);
    assert_eq!(native.effect_trace, interpreted.effect_trace);
    assert_eq!(native.exit_status, interpreted.exit_status);
}

#[test]
fn the_buffer_is_released_before_the_next_step() {
    use HostOpV1::{BufferAllocate, ConsoleWrite, ResourceRelease};

    let body = arms(&then_z(&say("m", "passed")), say_a());
    let one = [BufferAllocate, ConsoleWrite, ResourceRelease, ConsoleWrite];
    let expected = [&one[..], &[ConsoleWrite]].concat();
    let source = program("", &body);
    assert_effects("rt-arm-bracket-one", &source, &[], &expected);
    let expected = [&one[..], &[ConsoleWrite], &one, &[ConsoleWrite]].concat();
    let arguments = ["a", "bc", "d"];
    assert_effects("rt-arm-bracket-turns", &turns(), &arguments, &expected);
}

#[test]
fn the_file_is_closed_before_the_next_step() {
    use HostOpV1::{BufferAllocate, BufferFreeze, ConsoleWrite, FsOpen, FsReadAt, ResourceRelease};

    let expected = [
        BufferAllocate,
        FsOpen,
        ConsoleWrite,
        FsReadAt,
        BufferFreeze,
        ConsoleWrite,
        ResourceRelease,
        ConsoleWrite,
        ResourceRelease,
    ];
    assert_effects("rt-arm-bracket-file", FILE_READ, &["in.dat"], &expected);
}

/// Programs that lack one of the three conditions: a step in the bracket, a
/// step after it in the same arm, and the match itself.
mod controls {
    use super::*;

    #[test]
    fn no_step_in_the_buffer() {
        let none = say("m", &then_z("passed"));
        let body = bracket(&arms(&none, say_a()), "passed");
        assert_body("", &body, ["mzk", "ak", "ak"], PASSED);
    }

    #[test]
    fn no_step_after_the_buffer() {
        let none = format!("then_nothing {}", buffer(&say("m", "passed")));
        let body = bracket(&arms(&none, say_a()), "passed");
        assert_body("", &body, ["mk", "ak", "ak"], PASSED);
    }

    #[test]
    fn the_step_after_the_buffer_is_after_the_match() {
        let opened = arms(&buffer(&say("m", "passed")), &buffer(say_a()));
        let body = bracket(&format!("then_z ({opened})"), "passed");
        assert_body("", &body, ["mzk", "azk", "azk"], PASSED);
    }

    #[test]
    fn no_match() {
        let body = bracket(&then_z(&say("m", "passed")), "passed");
        assert_body("", &body, ["mzk"; 3], PASSED);
    }
}
