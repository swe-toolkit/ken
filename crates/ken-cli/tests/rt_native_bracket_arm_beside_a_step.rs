//! RT-NATIVE-BRACKET-ARM-BESIDE-A-STEP: one arm of a match opens a resource, the
//! other performs a step, and the program goes on with the answer.
//!
//! Such a choice was kept as data. If nothing stored as data came before it, no
//! function owned its answer, and the build was refused with
//! "UnsupportedRouteEdge", depending only on where the program made the choice.
//! There it is now performed where it stands (Architect `evt_7ywbvdve241v9`).
//!
//! After a step that is stored as data the choice stays data, and each arm goes on
//! with a body of its own. The build was refused with "different recursive body
//! units" if two unrelated counts happened to be equal in both arms. The label of
//! the issued slot now tells the arms apart (Architect `evt_41exxt409ct58`). These
//! are the rows under `after_a_stored_step`.
//!
//! Promise class: durable invariant. The interpreter is the
//! oracle for a native program (`spec/40-runtime/45-native-backend.md` section 4).
//! MEASURED, in each row that calls `assert_same`: the program first gives its
//! stated output under `ken run`; the native program then gives the same stdout,
//! stderr and exit status for no, one and two operands, with standard output
//! normal and full. Four of these programs are also compared by their ordered
//! effects. CLAIMED: of a choice, exactly the chosen arm is performed, once; the
//! other opens nothing; and a resource is released before the program goes on.
//! THE GAP: the resource is a buffer and the step a write to the console; one
//! program closes a pipe instead. `a_choice_after_a_stored_step_stays_data`, the
//! first row under `after_a_stored_step` and the programs under `controls` were
//! built before too. The other rows there were refused only because of the equal
//! counts, so a change to what a closure captures can leave them green without
//! testing the slot.

#![cfg(all(target_os = "linux", target_env = "gnu"))]

use std::process::{Command, Output, Stdio};

use ken_runtime::HostOpV1::{
    self, BufferAllocate, ConsoleWrite, ProcessPlanOpen, ProcessPlanPush, ProcessSpawn,
    ProcessTakePipe, ProcessWait, ResourceRelease, ResourceStreamRead,
};

const KEN: &str = env!("CARGO_BIN_EXE_ken");
const PROFILE: &str = include_str!("fixtures/rt_native_result_join_phase/profile.json");
const PIPE_CLOSE: &str =
    include_str!("fixtures/rt_native_bracket_arm_beside_a_step/pipe_close_beside_a_buffer.ken");

/// The stack `ken` gives its own thread for the same work
/// (`CLI_ELABORATION_STACK_BYTES` in ken-cli's main.rs), so that a row does not
/// depend on the harness's default. MEASURED in an unoptimized build: the row with
/// the pipe, the largest, uses 2,996 KiB, so 253 MiB are left for other programs,
/// builds and toolchains. The harness gives a test 2 MiB.
const STACK: usize = 256 * 1024 * 1024;

/// A program exits with 7 if its body passed, 8 if it failed.
const PASSED: i32 = 7;
const FAILED: i32 = 8;

const PRELUDE: &str = r#"program capabilities FS FullAccess

import Capability.Console.Text (write)

import Capability.Process.Exit (host_bind, host_console, host_pure)

import Capability.System.Resource
  (ResourceBodyErr, ResourceBodyOk, ResourceBodyResult, ResourceBracketOk, ResourceBracketResult,
    withBuffer)

const Body : Type = ResourceBodyResult Unit Unit

const Said : Type = Result IOError Unit

const Bracket : Type = Result ResourceError (ResourceBracketResult Unit Unit)

const passed : HostIO FullAccess Body = host_pure FullAccess Body (ResourceBodyOk Unit Unit MkUnit)

const failed : HostIO FullAccess Body = host_pure FullAccess Body (ResourceBodyErr Unit Unit MkUnit)

fn t (text : String) : Bytes = bytes_encode text

proc say (text : Bytes) (next : HostIO FullAccess Body) : HostIO FullAccess Body visits [FS, Console] =
  host_bind FullAccess Said Body (host_console FullAccess Said (write ConsoleStream.Stdout text)) (λ_. next)

proc checked (text : Bytes) (next : HostIO FullAccess Body) : HostIO FullAccess Body visits [FS, Console] =
  host_bind FullAccess Said Body (host_console FullAccess Said (write ConsoleStream.Stdout text))
    (λdone. match done { Err _ ↦ failed; Ok _ ↦ next })

proc wrote (text : Bytes) : HostIO FullAccess Bracket visits [FS, Console] =
  host_bind FullAccess Said Bracket (host_console FullAccess Said (write ConsoleStream.Stdout text))
    (λ_. host_pure FullAccess Bracket
      (Ok ResourceError (ResourceBracketResult Unit Unit) (ResourceBracketOk Unit Unit MkUnit)))

proc pick (args : List Bytes) : HostIO FullAccess Said visits [FS, Console] =
  match args {
    Nil ↦ host_bind FullAccess Bracket Said (withBuffer FullAccess Unit Unit (1 : Int) (λ_. passed))
      (λ_. host_pure FullAccess Said (Ok IOError Unit MkUnit));
    Cons a _ ↦ host_console FullAccess Said (write ConsoleStream.Stdout a)
  }

proc picked (args : List Bytes) : HostIO FullAccess Body visits [FS, Console] =
  host_bind FullAccess Said Body (pick args) (λseen. match seen { Ok _ ↦ passed; Err _ ↦ failed })

proc picked_twice (args : List Bytes) : HostIO FullAccess Body visits [FS, Console] =
  host_bind FullAccess Said Body (host_console FullAccess Said (write ConsoleStream.Stdout (t "m")))
    (λfirst. match first {
      Err _ ↦ host_bind FullAccess Said Body (pick args) (λ_. failed);
      Ok _ ↦ picked args
    })

proc finish (text : Bytes) (code : ExitCode) : HostIO FullAccess ExitCode visits [FS, Console] =
  host_bind FullAccess Said ExitCode (host_console FullAccess Said (write ConsoleStream.Stdout text))
    (λ_. host_pure FullAccess ExitCode code)
"#;

/// A program that runs `body`, which sees the operands as `args`, and then
/// writes `k` if it passed, `x` if not.
fn program(more: &str, body: &str) -> String {
    format!(
        r#"{PRELUDE}{more}
proc main (input : ProcessInput) (_caps : ProgramCaps FullAccess)
    : HostIO FullAccess ExitCode visits [FS, Console] =
  match input {{ MkProcessInput args _ _ ↦
    host_bind FullAccess Body ExitCode ({body})
      (λseen. match seen {{
        ResourceBodyOk _ ↦ finish (t "k") (ExitCode.Failure ({PASSED} : UInt8));
        ResourceBodyErr _ ↦ finish (t "x") (ExitCode.Failure ({FAILED} : UInt8))
      }})
  }}
"#
    )
}

/// The same, but `body` runs in a buffer, and nothing stands between the two.
fn in_a_buffer(more: &str, body: &str) -> String {
    format!(
        r#"{PRELUDE}{more}
proc main (input : ProcessInput) (_caps : ProgramCaps FullAccess)
    : HostIO FullAccess ExitCode visits [FS, Console] =
  match input {{ MkProcessInput args _ _ ↦
    host_bind FullAccess Bracket ExitCode {}
      (λseen. match seen {{
        Ok (ResourceBracketOk _) ↦ finish (t "k") (ExitCode.Failure ({PASSED} : UInt8));
        Ok _ ↦ finish (t "x") (ExitCode.Failure ({FAILED} : UInt8));
        Err _ ↦ finish (t "y") (ExitCode.Failure ({FAILED} : UInt8))
      }})
  }}
"#,
        buffer(body)
    )
}

fn buffer(body: &str) -> String {
    format!("(withBuffer FullAccess Unit Unit (8 : Int) (λ_. {body}))")
}

/// Performs `action`, which answers as a bracket does, then `next`.
fn after(action: &str, next: &str) -> String {
    format!("host_bind FullAccess Bracket Body ({action}) (λ_. {next})")
}

fn choose(none: &str, some: &str) -> String {
    format!("match args {{ Nil ↦ {none}; Cons a rest ↦ {some} }}")
}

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
        std::fs::create_dir(folder.path().join("artifact")).unwrap();
        let output = Command::new(KEN)
            .args(["native-build", "program.ken", "artifact", "profile.json"])
            .current_dir(folder.path())
            .output()
            .unwrap();
        Self { folder, output }
    }

    /// The path of the native program, which must have been built.
    #[track_caller]
    fn executable(&self) -> String {
        assert!(self.output.status.success(), "{:?}", self.output);
        let said = String::from_utf8(self.output.stdout.clone()).unwrap();
        said.trim().to_string()
    }

    /// What `ken run` does with the program: see `run`.
    fn interpret(&self, operands: &[&str], full: bool) -> (Option<i32>, String, String) {
        let mut command = Command::new(KEN);
        command.args(["run", "program.ken", "--"]);
        self.run(command, operands, full)
    }

    /// The exit status, stdout and stderr of a program that gets `operands`.
    fn run(
        &self,
        mut command: Command,
        operands: &[&str],
        full: bool,
    ) -> (Option<i32>, String, String) {
        let stdout = if full {
            Stdio::from(std::fs::File::create("/dev/full").unwrap())
        } else {
            Stdio::piped()
        };
        let done = command
            .args(operands)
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
}

const OPERANDS: [&[&str]; 3] = [&[], &["a"], &["a", "bc"]];

/// For no, one and two operands, the program passes and writes the stated text.
/// If standard output is full, it exits with the stated status.
#[track_caller]
fn assert_same(source: &str, expected: [(&str, i32); 3]) {
    let built = Built::new(source);
    let executable = built.executable();
    for (operands, (stdout, full)) in OPERANDS.into_iter().zip(expected) {
        for to_full in [false, true] {
            let interpreted = built.interpret(operands, to_full);
            let (code, said) = if to_full {
                (full, "")
            } else {
                (PASSED, stdout)
            };
            assert_eq!(
                (interpreted.0, interpreted.1.as_str()),
                (Some(code), said),
                "{operands:?}"
            );
            let native = built.run(Command::new(&executable), operands, to_full);
            assert_eq!(native, interpreted, "{operands:?}");
        }
    }
}

fn called_in_a_buffer() -> String {
    in_a_buffer("", "picked args")
}

fn called_twice_after_a_write() -> String {
    program("", "picked_twice args")
}

/// The choice is the first step of the buffer's body.
#[test]
fn a_choice_that_begins_the_body_of_a_buffer() {
    let expected = [("k", PASSED), ("ak", FAILED), ("ak", FAILED)];
    assert_same(&called_in_a_buffer(), expected);
}

/// The choice is made in both arms of a match on the answer of a write.
#[test]
fn a_choice_in_both_arms_after_a_write() {
    let expected = [("mk", FAILED), ("mak", FAILED), ("mak", FAILED)];
    assert_same(&called_twice_after_a_write(), expected);
}

/// The operands are taken out of the input outside the buffer, and the arm with
/// the inner buffer goes on after it.
#[test]
fn a_buffer_in_one_arm_and_a_write_after_it() {
    let none = after(&buffer(r#"say (t "m") passed"#), r#"say (t "z") passed"#);
    let source = in_a_buffer("", &choose(&none, "say a passed"));
    assert_same(&source, [("mzk", PASSED), ("ak", PASSED), ("ak", PASSED)]);
}

/// Each arm is the buffer itself, and a bind takes the answer of both. If the
/// choice ended in a release that no bind takes, it would stay data.
#[test]
fn a_buffer_in_both_arms() {
    let choice = choose(&buffer("passed"), &buffer("say a passed"));
    let source = in_a_buffer("", &after(&choice, "passed"));
    assert_same(&source, [("k", PASSED), ("ak", PASSED), ("ak", PASSED)]);
}

/// What follows tells the end of a body that passed from one that failed.
#[test]
fn the_answer_of_the_chosen_arm_is_read() {
    let choice = choose(r#"wrote (t "s")"#, &buffer("failed"));
    let body = format!(
        r#"host_bind FullAccess Bracket Body ({choice})
          (λended. match ended {{
            Ok (ResourceBracketOk _) ↦ say (t "O") passed; Ok _ ↦ say (t "B") passed; Err _ ↦ failed
          }})"#
    );
    let expected = [("sOk", PASSED), ("Bk", PASSED), ("Bk", PASSED)];
    assert_same(&in_a_buffer("", &body), expected);
}

#[test]
fn a_choice_with_a_nested_pattern() {
    let opened = buffer(r#"checked (t "w") passed"#);
    let choice = format!(
        r#"match args {{ Nil ↦ {opened}; Cons a (Cons b _) ↦ {opened}; Cons a Nil ↦ wrote (t "s") }}"#
    );
    let body = after(&choice, r#"checked (t "e") passed"#);
    let expected = [("wek", FAILED), ("sek", FAILED), ("wek", FAILED)];
    assert_same(&in_a_buffer("", &body), expected);
}

#[test]
fn one_such_choice_after_another() {
    let opened = buffer(r#"checked (t "w") passed"#);
    let stepped = r#"wrote (t "s")"#;
    let second = after(&choose(stepped, &opened), r#"checked (t "e") passed"#);
    let body = after(&choose(&opened, stepped), &second);
    let expected = [("wsek", FAILED), ("swek", FAILED), ("swek", FAILED)];
    assert_same(&in_a_buffer("", &body), expected);
}

/// An arm is itself a bind over such a choice. The inner choice is reached while
/// the outer one is performed.
#[test]
fn a_choice_in_an_arm_of_a_choice() {
    let stepped = r#"wrote (t "s")"#;
    let opened = buffer(r#"checked (t "w") passed"#);
    let inner = format!(
        "host_bind FullAccess Bracket Bracket (match rest {{ Nil ↦ {opened}; Cons _ _ ↦ {stepped} }})
          (λ_. {stepped})"
    );
    let body = after(&choose(stepped, &inner), r#"checked (t "e") passed"#);
    let expected = [("sek", FAILED), ("wsek", FAILED), ("ssek", FAILED)];
    assert_same(&in_a_buffer("", &body), expected);
}

/// Each turn opens a buffer and makes the choice in it. The first turn stands
/// after a checked step of another buffer.
#[test]
fn a_choice_on_each_turn_of_a_recursion() {
    let opened = after(&buffer("say a passed"), r#"say (t "z") passed"#);
    let turn = buffer(&format!(
        "match eq_int (bytes_length a) (1 : Int) {{ True ↦ {opened}; False ↦ say a passed }}"
    ));
    let more = format!(
        "
proc turns (list : List Bytes) : HostIO FullAccess Body visits [FS, Console] =
  match list {{ Nil ↦ passed; Cons a rest ↦ {} }}
",
        after(&turn, "turns rest")
    );
    let body = r#"checked (t "1") (host_bind FullAccess Body Body (turns args)
      (λended. match ended { ResourceBodyOk _ ↦ say (t "e") passed; ResourceBodyErr _ ↦ failed }))"#;
    let expected = [("1ek", FAILED), ("1azek", FAILED), ("1azbcek", FAILED)];
    assert_same(&in_a_buffer(&more, body), expected);
}

/// Here a step stored as data comes before the choice, so the choice stays data.
/// Performed there, it would end the program with a trap after the inner buffer.
/// The pure arm keeps the choice as data too, so this row turns red only if the
/// place and the two counts are both ignored. The buffer has to be in the first
/// arm: in the second one, the program would be right there as well.
#[test]
fn a_choice_after_a_stored_step_stays_data() {
    let pure = "host_pure FullAccess Bracket
      (Ok ResourceError (ResourceBracketResult Unit Unit) (ResourceBracketOk Unit Unit MkUnit))";
    let choice = choose(&buffer(r#"say (t "i") passed"#), pure);
    let body = format!(
        r#"checked (t "1") ({})"#,
        after(&choice, r#"say (t "3") passed"#)
    );
    let expected = [("1i3k", FAILED), ("13k", FAILED), ("13k", FAILED)];
    assert_same(&in_a_buffer("", &body), expected);
}

/// Both lanes perform `expected`, with equal requests and answers. The program is
/// compiled and interpreted in this process, on a thread with the stated stack.
fn assert_effects(name: &str, source: &str, operands: &[&str], expected: &[HostOpV1]) {
    std::thread::scope(|scope| {
        let compared = std::thread::Builder::new()
            .stack_size(STACK)
            .spawn_scoped(scope, || compare_effects(name, source, operands, expected))
            .unwrap();
        if let Err(panic) = compared.join() {
            std::panic::resume_unwind(panic);
        }
    });
}

fn compare_effects(name: &str, source: &str, operands: &[&str], expected: &[HostOpV1]) {
    let folder = tempfile::tempdir().unwrap();
    let roots = [std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages")];
    // As in `PROFILE`: the starter has no room for the run of a child process.
    let mut profile = ken_runtime::boundary_resource_profile::starter_smoke_profile();
    profile.invocation.nodes = 65536;
    profile.invocation.words = 262144;
    profile.invocation.data_bytes = 1048576;
    let built = ken_cli::build_native_program_with_roots(
        source,
        ken_cli::SourceFormat::Ken,
        &roots,
        name,
        folder.path(),
        profile,
    )
    .unwrap();
    let native = ken_runtime::run_bound_process_effect_observation(
        &built.artifact,
        &ken_runtime::NativeEffectRunOptionsV1 {
            arguments: operands.iter().map(|text| (*text).into()).collect(),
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
        &operands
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
    assert_eq!(native.terminal_error, None);
}

/// The buffer of the chosen arm is released before the program goes on, and the
/// arm that is not chosen opens none.
#[test]
fn only_the_chosen_arm_opens_its_buffer() {
    let source = called_in_a_buffer();
    let opened = [
        BufferAllocate,
        BufferAllocate,
        ResourceRelease,
        ResourceRelease,
        ConsoleWrite,
    ];
    assert_effects("rt-beside-inner", &source, &[], &opened);
    let stepped = [BufferAllocate, ConsoleWrite, ResourceRelease, ConsoleWrite];
    assert_effects("rt-beside-inner-step", &source, &["a"], &stepped);

    let source = called_twice_after_a_write();
    let opened = [ConsoleWrite, BufferAllocate, ResourceRelease, ConsoleWrite];
    assert_effects("rt-beside-twice", &source, &[], &opened);
    assert_effects("rt-beside-twice-step", &source, &["a"], &[ConsoleWrite; 3]);
}

mod after_a_stored_step {
    use super::*;

    const LAST: &str = r#"
fn last (args : List Bytes) : Bytes =
  match args { Nil ↦ t ""; Cons a rest ↦ match rest { Nil ↦ a; Cons b _ ↦ b } }
"#;

    /// Chooses by the length of the last operand: 0, 1 and 2 for no, one and two.
    fn by_length(length: u8, then: &str, otherwise: &str) -> String {
        format!(
            "match eq_int (bytes_length (last args)) ({length} : Int)
              {{ True ↦ {then}; False ↦ {otherwise} }}"
        )
    }

    fn opened() -> String {
        buffer(r#"say (t "i") passed"#)
    }

    fn other_buffer() -> String {
        buffer(r#"say (t "j") passed"#)
    }

    const STEPPED: &str = r#"wrote (t "s")"#;

    /// In a buffer: writes `1`, performs `choice`, then writes `3`.
    fn between_writes(choice: &str) -> String {
        let rest = after(choice, r#"say (t "3") passed"#);
        in_a_buffer(LAST, &format!(r#"say (t "1") ({rest})"#))
    }

    /// The choice is in the body of the second buffer, not beside it.
    #[test]
    fn a_choice_in_the_buffer_that_follows() {
        let write =
            |text| format!("host_console FullAccess Said (write ConsoleStream.Stdout (t \"{text}\"))");
        let choice = by_length(1, &write("a"), &write("b"));
        let inner = buffer(&format!(
            r#"host_bind FullAccess Said Body ({choice}) (λ_. say (t "i") passed)"#
        ));
        let expected = [("1bi3k", PASSED), ("1ai3k", PASSED), ("1bi3k", PASSED)];
        assert_same(&between_writes(&inner), expected);
    }

    #[test]
    fn a_buffer_or_a_write() {
        let source = between_writes(&by_length(1, &opened(), STEPPED));
        assert_same(
            &source,
            [("1s3k", PASSED), ("1i3k", PASSED), ("1s3k", PASSED)],
        );
        // The second buffer is released before the program goes on.
        let chosen = [
            BufferAllocate,
            ConsoleWrite,
            BufferAllocate,
            ConsoleWrite,
            ResourceRelease,
            ConsoleWrite,
            ResourceRelease,
            ConsoleWrite,
        ];
        assert_effects("rt-beside-stored", &source, &["a"], &chosen);
        let stepped = [
            BufferAllocate,
            ConsoleWrite,
            ConsoleWrite,
            ConsoleWrite,
            ResourceRelease,
            ConsoleWrite,
        ];
        assert_effects("rt-beside-stored-step", &source, &[], &stepped);
    }

    /// The program looks at the answer of the first write.
    #[test]
    fn a_buffer_or_a_write_after_a_checked_write() {
        let rest = after(&by_length(1, &opened(), STEPPED), r#"say (t "3") passed"#);
        let source = in_a_buffer(LAST, &format!(r#"checked (t "1") ({rest})"#));
        assert_same(
            &source,
            [("1s3k", FAILED), ("1i3k", FAILED), ("1s3k", FAILED)],
        );
    }

    #[test]
    fn a_write_or_a_buffer() {
        let source = between_writes(&by_length(1, STEPPED, &opened()));
        assert_same(
            &source,
            [("1i3k", PASSED), ("1s3k", PASSED), ("1i3k", PASSED)],
        );
    }

    #[test]
    fn one_of_two_buffers() {
        let source = between_writes(&by_length(1, &opened(), &other_buffer()));
        assert_same(
            &source,
            [("1j3k", PASSED), ("1i3k", PASSED), ("1j3k", PASSED)],
        );
    }

    /// The choice in the second arm declares two bodies itself.
    #[test]
    fn one_of_three_arms() {
        let nested = by_length(2, STEPPED, &other_buffer());
        let source = between_writes(&by_length(1, &opened(), &nested));
        assert_same(
            &source,
            [("1j3k", PASSED), ("1i3k", PASSED), ("1s3k", PASSED)],
        );
    }

    /// Both arms write a value made before the choice, each in its own way.
    #[test]
    fn each_arm_gets_its_own_captured_values() {
        let choice = format!(
            "match eq_int (bytes_length more) (2 : Int)
              {{ True ↦ {}; False ↦ wrote (bytes_concat more more) }}",
            buffer("say more passed")
        );
        let body = format!(
            r#"say (last args) (let more : Bytes = bytes_concat (last args) (t "!") in {})"#,
            after(&choice, "say more passed")
        );
        let expected = [
            ("!!!k", PASSED),
            ("aa!a!k", PASSED),
            ("bcbc!bc!bc!k", PASSED),
        ];
        assert_same(&in_a_buffer(LAST, &body), expected);
    }

    /// The body of the second buffer makes such a choice again.
    #[test]
    fn a_choice_in_the_buffer_of_an_arm() {
        let deep = buffer(r#"say (t "d") passed"#);
        let inner = after(&by_length(1, &deep, STEPPED), "passed");
        let outer = buffer(&format!(r#"say (t "i") ({inner})"#));
        let source = between_writes(&by_length(1, &outer, STEPPED));
        assert_same(
            &source,
            [("1s3k", PASSED), ("1id3k", PASSED), ("1s3k", PASSED)],
        );
    }

    /// What follows reads the answer of the chosen arm, not only its output.
    #[test]
    fn a_second_buffer_whose_body_fails() {
        let choice = by_length(1, &buffer(r#"say (t "i") failed"#), STEPPED);
        let body = format!(
            r#"say (t "1") (host_bind FullAccess Bracket Body ({choice})
              (λended. match ended {{
                Ok (ResourceBracketOk _) ↦ say (t "O") passed;
                Ok _ ↦ say (t "B") passed;
                Err _ ↦ failed
              }}))"#
        );
        let expected = [("1sOk", PASSED), ("1iBk", PASSED), ("1sOk", PASSED)];
        assert_same(&in_a_buffer(LAST, &body), expected);
    }

    /// A child's pipe is read, then closed, in one arm beside a buffer. The program
    /// chooses by the length of its working directory; the second one turns the
    /// limit so that the arm with the buffer runs. Both end alike, so what tells the
    /// arms apart is their ordered effects.
    #[test]
    fn a_pipe_closed_beside_a_buffer() {
        let limit = "leq_int source (0 : Int)";
        assert_eq!(PIPE_CLOSE.matches(limit).count(), 1);
        let with_the_buffer = PIPE_CLOSE.replace(limit, "leq_int source (100000 : Int)");
        let mut read = vec![BufferAllocate, ProcessPlanOpen];
        read.extend([ProcessPlanPush; 7]);
        read.extend([
            ProcessSpawn,
            ResourceRelease,
            ProcessTakePipe,
            ResourceStreamRead,
        ]);
        // Then the child and the outer buffer are released, and before them the pipe if
        // it is still open.
        let closed = vec![
            ResourceRelease,
            ProcessWait,
            ResourceRelease,
            ResourceRelease,
        ];
        let mut buffered = vec![BufferAllocate, ResourceRelease, ProcessWait];
        buffered.extend([ResourceRelease; 3]);
        for (name, source, chosen) in [
            ("rt-beside-pipe", PIPE_CLOSE, closed),
            ("rt-beside-pipe-buffer", &with_the_buffer, buffered),
        ] {
            let built = Built::new(source);
            let interpreted = built.interpret(&[], false);
            assert_eq!(interpreted, (Some(0), String::new(), String::new()));
            let native = Command::new(built.executable());
            assert_eq!(built.run(native, &[], false), interpreted);
            assert_effects(name, source, &[], &[read.clone(), chosen].concat());
        }
    }
}

/// The same choice where it was built before.
mod controls {
    use super::*;

    #[test]
    fn a_choice_at_the_top_of_main() {
        let expected = [("k", PASSED), ("ak", FAILED), ("ak", FAILED)];
        assert_same(&program("", "picked args"), expected);
    }

    #[test]
    fn a_choice_after_a_step_in_a_buffer() {
        let expected = [("mk", FAILED), ("mak", FAILED), ("mak", FAILED)];
        assert_same(&in_a_buffer("", "picked_twice args"), expected);
    }
}
