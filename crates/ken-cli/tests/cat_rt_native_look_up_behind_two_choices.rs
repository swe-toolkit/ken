//! RT-NATIVE-LOOK-UP-BEHIND-TWO-CHOICES: a resource is opened behind two matches, and a
//! step follows each of them: "if a name is given, look the file up, then go on".
//!
//! Neither match has two arms that perform, so both binds were kept as data. The outer
//! one then found no body for its next step, because the arm that performs is a bind
//! itself, and the build was refused. Such a choice is now performed where it stands
//! (Architect evt_27kvqwjr6kjvp).
//!
//! **Source.** `spec/40-runtime/45-native-backend.md` section 4: a native program ends as
//! `ken run` does, or its build is refused.
//!
//! **Promise classes.** That both lanes agree is a durable invariant. The programs state
//! their own answers, so a status here is no compatibility vector.
//!
//! **MEASURED:** exit status and standard output of both lanes for operands that take each
//! arm; for two forms with a buffer and one with a directory, the host operations with
//! their requests and answers. **CLAIMED:** of each choice the chosen arm is performed,
//! once; the other opens nothing; the resource is released before the next step runs.
//! **THE GAP:** in the rows with a performing second step only the order is new, since
//! such a program was built before. A choice after a step that is stored as data stays
//! data and has no row here. Beside a stored, never performed action that is a choice with
//! an open in an arm and a step after it, such a program builds and traps. It was refused
//! before. RT-NATIVE-STORED-ACTION-IS-NEVER-PERFORMED, candidate 2, repairs that.
#![cfg(all(target_os = "linux", target_env = "gnu"))]

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use ken_runtime::HostOpV1::{self, BufferAllocate, ConsoleWrite, FsOpenDirectory, ResourceRelease};

const KEN: &str = env!("CARGO_BIN_EXE_ken");
const PROFILE: &str = "tests/fixtures/rt_native_result_join_phase/profile.json";

/// The stack `ken` gives its own thread for the same work
/// (`CLI_ELABORATION_STACK_BYTES` in ken-cli's main.rs), so that a row does not depend on
/// the harness's default. `rt_native_bracket_arm_beside_a_step` measured 2,996 KiB for a
/// larger program in an unoptimized build; the harness gives a test 2 MiB.
const STACK: usize = 256 * 1024 * 1024;

const PRELUDE: &str = r#"program capabilities FS FullAccess

import Capability.Console.Text (write)
import Capability.Filesystem.Authority (withDirectory)
import Capability.Filesystem.TreeWalk (entry_metadata, target_metadata)
import Capability.Process.Exit (host_bind, host_console, host_pure)
import Capability.System.Resource
  (ResourceBodyErr, ResourceBodyOk, ResourceBodyResult, ResourceBracketBodyAndReleaseError,
    ResourceBracketBodyError, ResourceBracketOk, ResourceBracketReleaseError, ResourceBracketResult,
    resourceMetadata, resource_as_error, withBuffer, withResource)

const Said : Type = Result IOError Unit
const Found : Type = Result IOError FileMetadata
const Body : Type = ResourceBodyResult Int Int
const Settled : Type = ResourceBracketResult Int Int

fn plus (a : Int) (b : Int) : Int = add_int a b
fn size (xs : List Bytes) : Int = match xs { Nil ↦ (0 : Int); Cons _ more ↦ plus (size more) (1 : Int) }
fn first (names : List Bytes) : Option Bytes =
  match names { Nil ↦ None Bytes; Cons name _ ↦ Some Bytes name }

proc pure (n : Int) : HostIO FullAccess Int visits [FS, Console] = host_pure FullAccess Int n
proc then_int (m : HostIO FullAccess Int) (k : Int → HostIO FullAccess Int) : HostIO FullAccess Int
    visits [FS, Console] = host_bind FullAccess Int Int m k
proc told (text : String) (n : Int) : HostIO FullAccess Int visits [FS, Console] =
  host_bind FullAccess Said Int
    (host_console FullAccess Said (write ConsoleStream.Stdout (bytes_encode text))) (λ_. pure n)
proc last (n : Int) : HostIO FullAccess ExitCode visits [FS, Console] =
  host_bind FullAccess Int ExitCode (told "3" n)
    (λv. host_pure FullAccess ExitCode (ExitCode.Failure (int_to_uint8_raw v)))

fn answer (settled : Settled) : Int =
  match settled {
    ResourceBracketOk v ↦ v;
    ResourceBracketBodyError e ↦ plus e (100 : Int);
    ResourceBracketReleaseError _ ↦ (90 : Int);
    ResourceBracketBodyAndReleaseError _ _ ↦ (93 : Int)
  }
proc gives (n : Int) : HostIO FullAccess Body visits [FS, Console] =
  host_bind FullAccess Int Body (told "in" n) (λv. host_pure FullAccess Body (ResourceBodyOk Int Int v))
proc fails (n : Int) : HostIO FullAccess Body visits [FS, Console] =
  host_bind FullAccess Int Body (told "in" n) (λv. host_pure FullAccess Body (ResourceBodyErr Int Int v))
proc buffer (body : HostIO FullAccess Body) : HostIO FullAccess Int visits [FS, Console] =
  host_bind FullAccess (Result ResourceError Settled) Int (withBuffer FullAccess Int Int (8 : Int) (λ_. body))
    (λo. match o { Ok settled ↦ pure (answer settled); Err _ ↦ pure (91 : Int) })
proc opened (n : Int) : HostIO FullAccess Int visits [FS, Console] = buffer (gives n)
proc directory (cap : Cap FullAccess) (path : Bytes) (n : Int) : HostIO FullAccess Int visits [FS, Console] =
  host_bind FullAccess (Result FileError Settled) Int
    (withDirectory FullAccess Int Int cap path (λ_. gives n))
    (λo. match o { Ok settled ↦ pure (answer settled); Err _ ↦ pure (92 : Int) })

fn is_found (found : Found) : Int = match found { Ok _ ↦ (3 : Int); Err _ ↦ (4 : Int) }
fn known (found : Result ResourceError FileMetadata) : Found =
  match found { Ok m ↦ Ok IOError FileMetadata m; Err _ ↦ Err IOError FileMetadata IOError.NotFound }
proc by_resource (cap : Cap FullAccess) (path : Bytes) : HostIO FullAccess Int visits [FS, Console] =
  host_bind FullAccess (Result FileError (ResourceBracketResult Found Found)) Int
    (withResource FullAccess Found Found cap path ResourceOpenMode.ResourceMetadata
      (λfile. resource_as_error FullAccess Found
        (host_bind FullAccess (Result ResourceError FileMetadata) Found (resourceMetadata FullAccess file)
          (λf. host_pure FullAccess Found (known f)))))
    (λe. match e { Ok _ ↦ pure (3 : Int); Err _ ↦ pure (4 : Int) })
proc by_target (cap : Cap FullAccess) (path : Bytes) : HostIO FullAccess Int visits [FS, Console] =
  host_bind FullAccess Found Int (target_metadata FullAccess cap path) (λf. pure (is_found f))
proc by_entry (cap : Cap FullAccess) (path : Bytes) : HostIO FullAccess Int visits [FS, Console] =
  host_bind FullAccess Found Int (entry_metadata FullAccess cap path) (λf. pure (is_found f))
"#;

/// A program that ends with `body`, which sees the operands as `args` and has `cap`.
fn program(more: &str, body: &str) -> String {
    format!(
        "{PRELUDE}{more}
proc main (input : ProcessInput) (caps : ProgramCaps FullAccess)
    : HostIO FullAccess ExitCode visits [FS, Console] =
  match input {{ MkProcessInput args _ _ ↦ match caps {{ ProgramCaps.MkProgramCaps cap ↦ {body} }} }}
"
    )
}

/// The answer of `action` is the exit status, after a `3` on standard output.
fn ends_with(action: &str) -> String {
    format!("host_bind FullAccess Int ExitCode ({action}) last")
}

const QUIET: &str = "λb. pure (plus b (10 : Int))";
const TELLS: &str = r#"λb. told "2" (plus b (10 : Int))"#;

/// No operand: 1. One: 2, then `next`. Two: what `opens` answers, then `next`.
fn two_choices(opens: &str, next: &str) -> String {
    let inner = format!("match rest {{ Nil ↦ pure (2 : Int); Cons b _ ↦ {opens} }}");
    format!(
        "match args {{ Nil ↦ pure (1 : Int);
      Cons a rest ↦ host_bind FullAccess Int Int ({inner}) ({next}) }}"
    )
}

struct Program {
    folder: tempfile::TempDir,
}

impl Program {
    /// Builds the program. It runs in a folder that holds a file `present`.
    #[track_caller]
    fn built(source: &str) -> Self {
        // Under the workspace, so the program finds `catalog/packages` above it.
        let folder = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
        let program = Self { folder };
        std::fs::write(program.path("program.ken"), source).unwrap();
        std::fs::create_dir(program.path("work")).unwrap();
        std::fs::write(program.path("work/present"), "text").unwrap();
        let built = Command::new(KEN)
            .arg("native-build")
            .args(["program.ken", "artifact"].map(|name| program.path(name)))
            .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join(PROFILE))
            .output()
            .unwrap();
        let error = String::from_utf8_lossy(&built.stderr);
        assert!(built.status.success(), "{error}{source}");
        program
    }

    fn path(&self, name: &str) -> PathBuf {
        self.folder.path().join(name)
    }

    /// Exit status, standard output and standard error of `ken run` and the native program.
    fn run(&self, operands: &[&str]) -> [(Option<i32>, String, String); 2] {
        let mut interpreter = Command::new(KEN);
        interpreter
            .arg("run")
            .arg(self.path("program.ken"))
            .arg("--");
        let native = Command::new(self.path("artifact/ken-starter"));
        [interpreter, native].map(|mut lane| {
            let done = lane
                .args(operands)
                .current_dir(self.path("work"))
                .stdin(Stdio::null())
                .output()
                .unwrap();
            let text = |bytes: &[u8]| String::from_utf8_lossy(bytes).into_owned();
            (done.status.code(), text(&done.stdout), text(&done.stderr))
        })
    }

    #[track_caller]
    fn ends(&self, name: &str, operands: &[&str], stdout: &str, status: i32) {
        let expected = (Some(status), stdout.to_owned(), String::new());
        let [interpreted, native] = self.run(operands);
        assert_eq!(interpreted, expected, "ken run: {name}, {operands:?}");
        assert_eq!(native, expected, "native: {name}, {operands:?}");
    }

    /// Both lanes write `stdout` and then divide by zero.
    #[track_caller]
    fn faults(&self, name: &str, operands: &[&str], stdout: &str) {
        let [interpreted, native] = self.run(operands);
        for (lane, (code, written, said), status, message) in [
            ("ken run", interpreted, 101, "zero divisor"),
            ("native", native, 1, "ken native trap"),
        ] {
            assert_eq!(
                (code, written.as_str()),
                (Some(status), stdout),
                "{lane}: {name}: {said}"
            );
            assert!(said.contains(message), "{lane}: {name}: {said}");
        }
    }
}

/// Standard output and status for no, one and two operands.
type Ends = [(&'static str, i32); 3];

const OPERANDS: [&[&str]; 3] = [&[], &["a"], &["a", "b"]];

#[track_caller]
fn check(name: &str, source: &str, ends: Ends) {
    let program = Program::built(source);
    for (operands, (stdout, status)) in OPERANDS.into_iter().zip(ends) {
        program.ends(name, operands, stdout, status);
    }
}

/// Looks `path` up with `look`, unless `path` is empty, and then takes one more step.
fn look_up(look: &str) -> String {
    format!(
        r#"host_bind FullAccess Int Int (match path {{ b"" ↦ pure (4 : Int); _ ↦ {look} }}) (λb. pure b)"#
    )
}

/// `chosen` looks up a file, or answers 4 if no name is given.
fn if_a_name_is_given(chosen: &str) -> String {
    let more = format!(
        "
proc chosen (cap : Cap FullAccess) (name : Option Bytes) : HostIO FullAccess Int visits [FS, Console] =
  {chosen}
"
    );
    program(&more, &ends_with("chosen cap (first args)"))
}

#[track_caller]
fn finds(name: &str, source: &str, without: &str) {
    let program = Program::built(source);
    program.ends(name, &[], without, 4);
    program.ends(name, &["absent"], "3", 4);
    program.ends(name, &["present"], "3", 3);
}

#[test]
fn a_file_is_looked_up_only_if_a_name_is_given() {
    let by_length = "match eq_int (bytes_length path) (7 : Int) {
      True ↦ buffer (host_pure FullAccess Body (ResourceBodyOk Int Int (3 : Int))); False ↦ pure (4 : Int) }";
    for look in ["by_resource cap path", "by_target cap path", by_length] {
        let chosen = format!(
            "match name {{ None ↦ pure (4 : Int); Some path ↦ {} }}",
            look_up(look)
        );
        finds(look, &if_a_name_is_given(&chosen), "3");
    }
}

/// A `Bool` decides whether there is a name.
#[test]
fn a_file_is_looked_up_only_if_the_name_is_not_empty() {
    let source = program(
        "
proc chosen (cap : Cap FullAccess) (path : Bytes) : HostIO FullAccess Int visits [FS, Console] =
  match leq_int (bytes_length path) (0 : Int) {
    True ↦ pure (4 : Int); False ↦ by_target cap path }
fn name (args : List Bytes) : Bytes = match args { Nil ↦ b\"\"; Cons path _ ↦ path }
",
        &ends_with("chosen cap (name args)"),
    );
    finds("a Bool", &source, "3");
}

/// Each differs from the refused form in one thing, and was built before.
#[test]
fn the_neighbours_of_the_form_keep_their_answers() {
    let inner = look_up("by_resource cap path");
    let some = |arm: &str| format!("match name {{ None ↦ pure (4 : Int); Some path ↦ {arm} }}");
    let written = r#"told "none" (4 : Int)"#;
    for (name, chosen, without) in [
        ("no inner match", some("by_resource cap path"), "3"),
        (
            "no step after the inner match",
            some(r#"match path { b"" ↦ pure (4 : Int); _ ↦ by_resource cap path }"#),
            "3",
        ),
        (
            "the outer pure arm writes",
            format!("match name {{ None ↦ {written}; Some path ↦ {inner} }}"),
            "none3",
        ),
        (
            "the inner pure arm writes",
            some(&inner.replace("pure (4 : Int)", written)),
            "3",
        ),
        (
            "a host operation in place of the bracket",
            some(&look_up("by_entry cap path")),
            "3",
        ),
    ] {
        finds(name, &if_a_name_is_given(&chosen), without);
    }

    // No step after the outer match, and no outer match.
    let code = "λb. host_pure FullAccess ExitCode (ExitCode.Failure (int_to_uint8_raw b))";
    let source = program(
        "",
        &format!(
            "match first args {{ None ↦ host_pure FullAccess ExitCode (ExitCode.Failure 4);
      Some path ↦ host_bind FullAccess Int ExitCode ({inner}) ({code}) }}"
        ),
    );
    let program_without = Program::built(&source);
    program_without.ends("no last step", &[], "", 4);
    program_without.ends("no last step", &["absent"], "", 4);
    program_without.ends("no last step", &["present"], "", 3);

    let source = program(
        "",
        &format!(
            "match args {{ Nil ↦ last (4 : Int); Cons path _ ↦ {} }}",
            ends_with(&inner)
        ),
    );
    finds("no outer match", &source, "3");
}

#[test]
fn the_same_form_in_other_places() {
    let three = format!(
        "match args {{ Nil ↦ pure (1 : Int); Cons a rest ↦
      host_bind FullAccess Int Int (match rest {{ Nil ↦ pure (2 : Int); Cons b _ ↦
        host_bind FullAccess Int Int
          (match eq_int (bytes_length b) (0 : Int) {{ True ↦ pure (7 : Int); False ↦ opened (5 : Int) }})
          (λb. pure (plus b (20 : Int))) }})
        ({QUIET}) }}"
    );
    // The bind in the arm has another bind on its left.
    let left = format!(
        "match args {{ Nil ↦ pure (1 : Int); Cons a rest ↦
      host_bind FullAccess Int Int
        (host_bind FullAccess Int Int
          (match rest {{ Nil ↦ pure (2 : Int); Cons b _ ↦ opened (5 : Int) }}) ({QUIET}))
        ({QUIET}) }}"
    );
    for (name, action, ends) in [
        ("three choices", three, [("3", 1), ("3", 12), ("in3", 35)]),
        (
            "a bind on the left",
            left,
            [("3", 1), ("3", 22), ("in3", 25)],
        ),
        (
            "a body that fails",
            two_choices("buffer (fails (5 : Int))", QUIET),
            [("3", 1), ("3", 12), ("in3", 115)],
        ),
    ] {
        check(name, &program("", &ends_with(&action)), ends);
    }
}

/// The step after the inner match is a parameter of the procedure.
#[test]
fn the_form_in_a_procedure_that_is_told_the_next_step() {
    let more = format!(
        "
proc both (k : Int → HostIO FullAccess Int) (args : List Bytes) : HostIO FullAccess Int visits [FS, Console] =
  host_bind FullAccess Int Int ({}) ({QUIET})
",
        two_choices("opened (5 : Int)", "k")
    );
    let source = program(&more, &ends_with("both (λv. pure (plus v (1 : Int))) args"));
    check("a parameter", &source, [("3", 11), ("3", 13), ("in3", 16)]);
}

#[test]
fn the_form_on_each_turn_of_a_loop() {
    let more = format!(
        "
proc turns (n : Nat) (args : List Bytes) (v : Int) : HostIO FullAccess Int visits [FS, Console] =
  match n {{ Zero ↦ pure v; Suc m ↦
    host_bind FullAccess Int Int ({}) (λw. turns m args (plus v w)) }}
",
        two_choices("opened (5 : Int)", QUIET)
    );
    let source = program(
        &more,
        &ends_with("turns (Suc (Suc (Suc Zero))) args (0 : Int)"),
    );
    check("a loop", &source, [("3", 3), ("3", 36), ("ininin3", 45)]);
}

/// A `let` that can fault stands in front of the inner bind. Its fault comes before
/// anything is opened.
#[test]
fn a_kept_let_in_front_of_the_inner_step() {
    let action = format!(
        "match args {{ Nil ↦ pure (1 : Int); Cons a rest ↦
      let x : Int = div_int (12 : Int) (size rest) in
        host_bind FullAccess Int Int
          (match eq_int (bytes_length a) (1 : Int) {{ True ↦ opened x; False ↦ pure x }}) ({QUIET}) }}"
    );
    let program = Program::built(&program("", &ends_with(&action)));
    program.ends("no operand", &[], "3", 1);
    program.faults("one", &["a"], "");
    program.ends("the inner arm that opens", &["a", "b"], "in3", 22);
    program.ends("the pure inner arm", &["ab", "b", "c"], "3", 16);
}

/// An action that is only stored is not performed, also beside the form.
#[test]
fn an_action_stored_in_the_second_step_is_not_performed() {
    let more = "
const Act : Type = HostIO FullAccess Int
fn many (xs : List Act) : Nat = match xs { Nil ↦ Zero; Cons _ rest ↦ Suc (many rest) }
";
    let next = r#"λb. match many (Cons Act (told "p" (1 : Int)) (Nil Act)) {
      Zero ↦ pure (0 : Int); Suc _ ↦ pure (plus b (10 : Int)) }"#;
    let source = program(more, &ends_with(&two_choices("opened (5 : Int)", next)));
    check(
        "a stored action",
        &source,
        [("3", 1), ("3", 12), ("in3", 15)],
    );
}

/// Both lanes perform `expected` for no, one and two operands, with equal requests and
/// answers. The program is compiled and interpreted in this process, on a thread with the
/// stated stack.
fn assert_effects(name: &str, source: &str, expected: [&[HostOpV1]; 3]) {
    std::thread::scope(|scope| {
        let compared = std::thread::Builder::new()
            .stack_size(STACK)
            .spawn_scoped(scope, || compare_effects(name, source, expected))
            .unwrap();
        if let Err(panic) = compared.join() {
            std::panic::resume_unwind(panic);
        }
    });
}

fn compare_effects(name: &str, source: &str, expected: [&[HostOpV1]; 3]) {
    let folder = tempfile::tempdir().unwrap();
    let roots = [Path::new(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages")];
    // As in `PROFILE`.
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
    let work = folder.path().join("work");
    std::fs::create_dir_all(work.join("b")).unwrap();
    for (operands, expected) in OPERANDS.into_iter().zip(expected) {
        let native = ken_runtime::run_bound_process_effect_observation(
            &built.artifact,
            &ken_runtime::NativeEffectRunOptionsV1 {
                arguments: operands.iter().map(|text| (*text).into()).collect(),
                environment: Vec::new(),
                cwd: work.clone(),
                plan_hash: built.plan_transport_hash,
            },
        )
        .unwrap();
        let arguments: Vec<_> = operands
            .iter()
            .map(|text| text.as_bytes().to_vec())
            .collect();
        let interpreted = ken_cli::run_program_effect_observation(
            source,
            ken_cli::SourceFormat::Ken,
            &roots,
            &arguments,
            &[],
            work.as_os_str().as_encoded_bytes(),
            &mut ken_interp::PosixHost::new_at(&work),
        )
        .unwrap();
        let operations: Vec<_> = native
            .effect_trace
            .iter()
            .map(|event| event.operation)
            .collect();
        assert_eq!(operations, expected, "{name}, {operands:?}");
        assert_eq!(native.effect_trace, interpreted.effect_trace);
        assert_eq!(native.exit_status, interpreted.exit_status);
        assert_eq!(native.terminal_error, None);
    }
}

/// The resource is released before the second step, and that comes before the third. An
/// arm that is not chosen opens nothing.
#[test]
fn a_buffer_is_released_before_the_next_step() {
    let source = |next| program("", &ends_with(&two_choices("opened (5 : Int)", next)));
    let quiet: [&[HostOpV1]; 3] = [
        &[ConsoleWrite],
        &[ConsoleWrite],
        &[BufferAllocate, ConsoleWrite, ResourceRelease, ConsoleWrite],
    ];
    assert_effects("rt-two-choices-quiet", &source(QUIET), quiet);
    let tells: [&[HostOpV1]; 3] = [
        &[ConsoleWrite],
        &[ConsoleWrite, ConsoleWrite],
        &[
            BufferAllocate,
            ConsoleWrite,
            ResourceRelease,
            ConsoleWrite,
            ConsoleWrite,
        ],
    ];
    assert_effects("rt-two-choices-tells", &source(TELLS), tells);
}

#[test]
fn a_directory_is_released_before_the_next_step() {
    let source = program(
        "",
        &ends_with(&two_choices("directory cap b (5 : Int)", QUIET)),
    );
    let expected: [&[HostOpV1]; 3] = [
        &[ConsoleWrite],
        &[ConsoleWrite],
        &[FsOpenDirectory, ConsoleWrite, ResourceRelease, ConsoleWrite],
    ];
    assert_effects("rt-two-choices-directory", &source, expected);
}
