//! A bind over a match, where one arm performs one step and another calls a
//! recursive function that performs. Each program runs through the interpreter
//! and as a native binary.
//!
//! SOURCE: `spec/30-surface/36-effects.md` §2.2 (a `bind` performs its first
//! computation and goes on with the answer), `spec/40-runtime/42-evaluation.md`
//! §2 (a `match` evaluates the arm it selects) and
//! `spec/40-runtime/45-native-backend.md` §4 (native code does what the
//! interpreter does).
//!
//! Durable invariant for every row. MEASURED: for each list of operands, the
//! program writes the stated text and ends with the stated code, under `ken run`
//! and natively; the arms write different words, so the text names the arm that
//! ran. CLAIMED: native code performs the chosen arm once, performs nothing of
//! the other arms, and then goes on with the bind's continuation. THE GAP: the
//! steps are console operations and one buffer write; an arm that opens a
//! bracket, or that stops at a nested pattern, is still refused and has no row.
//!
//! Before the package, the step was taken only inside a recursive function, so
//! the same match in `main` was refused with E0079 `host_computation_as_data`.
//! The rows that say "built before" show parity only.
#![cfg(all(target_os = "linux", target_env = "gnu"))]

use std::io::Write;
use std::path::Path;
use std::process::{Command, Output, Stdio};

const PROFILE: &str = "tests/fixtures/rt_native_result_join_phase/profile.json";

/// `turns` writes `first` and then every operand but the last, and ends with
/// `q`. `steps` writes one `s` for each unit of its number.
const HEAD: &str = r#"program capabilities FS FullAccess, RootExecution Allow

import Capability.Console.Text (flush, read, write)
import Capability.Process.Exit (host_bind, host_console, host_pure)
import Capability.System.Buffer (thaw)
import Capability.System.Resource
  (ResourceBodyResult, ResourceBodyOk, ResourceBodyErr, ResourceBracketResult, ResourceBracketOk,
    withBuffer)

const Said : Type = Result IOError Unit
const Taken : Type = Result IOError ReadResult
const Body : Type = ResourceBodyResult Unit Unit
const Bracket : Type = Result ResourceError (ResourceBracketResult Unit Unit)

const passed : HostIO FullAccess Body = host_pure FullAccess Body (ResourceBodyOk Unit Unit MkUnit)
const failed : HostIO FullAccess Body = host_pure FullAccess Body (ResourceBodyErr Unit Unit MkUnit)

fn count (l : List Bytes) : Nat = match l { Nil ↦ Zero; Cons _ rest ↦ Suc (count rest) }
fn size (b : Bytes) : Int = bytes_length b

proc say (text : Bytes) (next : HostIO FullAccess Body) : HostIO FullAccess Body visits [FS, Console] =
  host_bind FullAccess Said Body (host_console FullAccess Said (write ConsoleStream.Stdout text)) (λ_. next)

proc finish (text : Bytes) (code : ExitCode) : HostIO FullAccess ExitCode visits [FS, Console] =
  host_bind FullAccess Said ExitCode
    (host_console FullAccess Said (write ConsoleStream.Stdout text)) (λ_. host_pure FullAccess ExitCode code)

proc steps (left : Nat) : HostIO FullAccess Body visits [FS, Console] =
  match left { Zero ↦ passed; Suc rest ↦ say b"s" (steps rest) }

proc turns (l : List Bytes) (first : Bytes) : HostIO FullAccess Body visits [FS, Console] =
  match l {
    Nil ↦ say b"q" passed;
    Cons b more ↦ host_bind FullAccess Said Body
      (host_console FullAccess Said (write ConsoleStream.Stdout first))
      (λdone. match done { Err _ ↦ failed; Ok _ ↦ turns more b })
  }
"#;

/// Writes `k` and ends with 7 if the action passed; `x` and 8 if it failed.
const END: &str = "(λseen. match seen {
      ResourceBodyOk _ ↦ finish b\"k\" (ExitCode.Failure 7);
      ResourceBodyErr _ ↦ finish b\"x\" (ExitCode.Failure 8) })";

const STEP: &str = "say b\"n\" passed";
const CALL: &str = "turns rest a";

/// The operands of a run, what it writes, and its exit code.
type Case = (&'static [&'static str], &'static str, i32);

const THREE: &[&str] = &["a", "bc", "def"];

/// What the plain row writes for no, one and three operands.
const PLAIN: [Case; 3] = [(&[], "nk", 7), (&["a"], "qk", 7), (THREE, "abcqk", 7)];
/// The same with one more step after the choice.
const THEN_W: [Case; 3] = [(&[], "nwk", 7), (&["a"], "qwk", 7), (THREE, "abcqwk", 7)];

fn split(none: &str, some: &str) -> String {
    format!("match args {{ Nil ↦ {none}; Cons a rest ↦ {some} }}")
}

fn bind(action: &str, then: &str) -> String {
    format!("host_bind FullAccess Body ExitCode ({action}) {then}")
}

/// Performs `action`, then writes `w`.
fn then_w(action: &str) -> String {
    format!(
        "host_bind FullAccess Body Body ({action}) (λseen. match seen {{
          ResourceBodyOk _ ↦ say b\"w\" passed; ResourceBodyErr _ ↦ failed }})"
    )
}

/// `body` performs in `main`, with the operands as `args`.
fn program(helpers: &str, body: &str) -> String {
    format!(
        "{HEAD}
{helpers}
proc main (input : ProcessInput) (_ : ProgramCaps FullAccess) : HostIO FullAccess ExitCode visits [FS, Console] =
  match input {{ MkProcessInput args _ _ ↦ {body} }}
"
    )
}

/// `main` performs `action` and ends.
fn ending(action: &str) -> String {
    program("", &bind(action, END))
}

/// Runs with `hi` as standard input.
fn output(mut command: Command, operands: &[&str]) -> Output {
    let mut child = command
        .args(operands)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    // A program that ends without reading may close the pipe first.
    let _ = child.stdin.take().unwrap().write_all(b"hi");
    child.wait_with_output().unwrap()
}

/// A built program, which answers `ken run` and the native binary in turn.
struct Lanes {
    source: String,
    directory: tempfile::TempDir,
}

impl Lanes {
    fn new(source: String) -> Self {
        // Inside the checkout, so the program finds the catalog.
        let directory = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
        let path = |name: &str| directory.path().join(name);
        std::fs::write(path("program.ken"), &source).unwrap();
        let built = Command::new(env!("CARGO_BIN_EXE_ken"))
            .arg("native-build")
            .args([path("program.ken"), path("native")])
            .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join(PROFILE))
            .output()
            .unwrap();
        let errors = String::from_utf8_lossy(&built.stderr);
        assert!(built.status.success(), "{source}: {errors}");
        Self { source, directory }
    }

    fn outputs(&self, operands: &[&str]) -> [(&'static str, Output); 2] {
        let mut run = Command::new(env!("CARGO_BIN_EXE_ken"));
        run.arg("run")
            .arg(self.directory.path().join("program.ken"))
            .arg("--");
        let native = Command::new(self.directory.path().join("native/ken-starter"));
        [
            ("ken run", output(run, operands)),
            ("native", output(native, operands)),
        ]
    }

    fn end(&self, cases: &[Case]) {
        for (operands, written, code) in cases {
            for (lane, output) in self.outputs(operands) {
                assert_eq!(
                    (
                        String::from_utf8_lossy(&output.stdout).as_ref(),
                        String::from_utf8_lossy(&output.stderr).as_ref(),
                        output.status.code()
                    ),
                    (*written, "", Some(*code)),
                    "{lane}, {operands:?}: {}",
                    self.source
                );
            }
        }
    }

    /// The program divides by zero before it writes anything: the interpreter
    /// names the zero divisor, the native program traps.
    fn fault(&self, operands: &[&str]) {
        let faults = [(101, "div_int has zero divisor"), (1, "ken native trap: ")];
        for ((lane, output), (code, words)) in self.outputs(operands).into_iter().zip(faults) {
            assert_eq!(output.status.code(), Some(code), "{lane}: {output:?}");
            assert!(output.stdout.is_empty(), "{lane}: {output:?}");
            assert!(
                String::from_utf8_lossy(&output.stderr).contains(words),
                "{lane}: {output:?}"
            );
        }
    }
}

fn agrees(source: String, cases: &[Case]) {
    Lanes::new(source).end(cases);
}

#[test]
fn a_write_beside_a_recursive_call() {
    agrees(ending(&split(STEP, CALL)), &PLAIN);
}

/// The match on the program's input stands under the bind too.
#[test]
fn the_match_on_the_input_under_the_bind() {
    let action = format!(
        "match input {{ MkProcessInput args _ _ ↦ {} }}",
        split(STEP, CALL)
    );
    let source = format!(
        "{HEAD}
proc main (input : ProcessInput) (_ : ProgramCaps FullAccess) : HostIO FullAccess ExitCode visits [FS, Console] =
  {}
",
        bind(&action, END)
    );
    agrees(source, &PLAIN);
}

#[test]
fn a_write_beside_a_recursion_over_a_number() {
    agrees(
        ending(&split(STEP, "steps (count rest)")),
        &[(&[], "nk", 7), (&["a"], "k", 7), (THREE, "ssk", 7)],
    );
}

#[test]
fn a_flush_beside_a_recursive_call() {
    let flush = "host_bind FullAccess Said Body
      (host_console FullAccess Said (flush ConsoleStream.Stdout)) (λ_. passed)";
    agrees(
        ending(&split(flush, CALL)),
        &[(&[], "k", 7), (&["a"], "qk", 7), (THREE, "abcqk", 7)],
    );
}

/// Built before.
#[test]
fn a_pure_result_beside_a_recursive_call() {
    agrees(
        ending(&split("passed", CALL)),
        &[(&[], "k", 7), (&["a"], "qk", 7), (THREE, "abcqk", 7)],
    );
}

/// Built before: no arm calls a recursive function.
#[test]
fn a_write_beside_a_write() {
    agrees(
        ending(&split(STEP, "say a passed")),
        &[(&[], "nk", 7), (&["a"], "ak", 7), (THREE, "ak", 7)],
    );
}

/// Built before.
#[test]
fn two_recursive_calls() {
    agrees(
        ending(&split("steps (Suc (Suc Zero))", CALL)),
        &[(&[], "ssk", 7), (&["a"], "qk", 7), (THREE, "abcqk", 7)],
    );
}

/// Built before.
#[test]
fn a_recursive_call_without_a_choice() {
    agrees(
        ending("turns args b\"g\""),
        &[(&[], "qk", 7), (&["a"], "gqk", 7), (THREE, "gabcqk", 7)],
    );
}

#[test]
fn the_write_in_the_later_arm() {
    agrees(
        ending(&split(
            "turns (Cons Bytes b\"u\" (Nil Bytes)) b\"v\"",
            "say a passed",
        )),
        &[(&[], "vqk", 7), (&["a"], "ak", 7), (THREE, "ak", 7)],
    );
}

/// The step's arm fails, and the continuation sees it.
#[test]
fn a_pure_result_a_write_and_a_recursive_call() {
    let choice = "match eq_int (size a) 1 { True ↦ say a failed; False ↦ turns rest a }";
    agrees(
        ending(&split("passed", choice)),
        &[
            (&[], "k", 7),
            (&["a"], "ax", 8),
            (&["abcd", "e"], "abcdqk", 7),
        ],
    );
}

#[test]
fn a_second_choice_in_an_arm() {
    let choice = "match rest { Nil ↦ say b\"o\" passed; Cons b more ↦ turns more b }";
    agrees(
        ending(&split(STEP, choice)),
        &[(&[], "nk", 7), (&["a"], "ok", 7), (THREE, "bcqk", 7)],
    );
}

/// Built before, by another route.
#[test]
fn a_write_beside_a_bind_of_a_recursive_call() {
    agrees(
        ending(&split(STEP, &then_w(CALL))),
        &[(&[], "nk", 7), (&["a"], "qwk", 7), (THREE, "abcqwk", 7)],
    );
}

#[test]
fn in_a_function_that_does_not_recurse() {
    let pick = format!(
        "proc pick (args : List Bytes) : HostIO FullAccess Body visits [FS, Console] =
  {}
",
        then_w(&split(STEP, CALL))
    );
    agrees(program(&pick, &bind("pick args", END)), &THEN_W);
}

/// Built before.
#[test]
fn in_the_body_of_a_bracket() {
    let body = format!(
        "host_bind FullAccess Bracket ExitCode
      (withBuffer FullAccess Unit Unit 8 (λ_. {})) {AFTER}",
        then_w(&split(STEP, CALL))
    );
    agrees(program("", &body), &THEN_W);
}

/// As [`END`], for the answer of a bracket.
const AFTER: &str = "(λseen. match seen {
      Ok (ResourceBracketOk _) ↦ finish b\"k\" (ExitCode.Failure 7);
      Ok _ ↦ finish b\"x\" (ExitCode.Failure 8);
      Err _ ↦ finish b\"y\" (ExitCode.Failure 9) })";

#[test]
fn a_bind_of_a_bind() {
    agrees(ending(&then_w(&split(STEP, CALL))), &THEN_W);
}

#[test]
fn in_a_function_given_to_another() {
    let over = "proc over (l : List Bytes) (act : Bytes → HostIO FullAccess Body)
    : HostIO FullAccess Body visits [FS, Console] =
  match l { Nil ↦ passed; Cons b more ↦ host_bind FullAccess Body Body (act b) (λ_. over more act) }
";
    let act = "over args (λb. host_bind FullAccess Body Body
      (match eq_int (size b) 1 { True ↦ say b passed; False ↦ steps (Suc Zero) })
      (λ_. say b\"/\" passed))";
    agrees(
        program(over, &bind(act, END)),
        &[(&[], "k", 7), (&["a"], "a/k", 7), (THREE, "a/s/s/k", 7)],
    );
}

/// `walk` writes each operand and answers with the last. The choice answers
/// with `answer`, seen as `v` in `rest`.
fn answers(answer: &str, step: &str, first: &str, last: &str, rest: &str) -> String {
    let walk = format!(
        "proc walk (l : List Bytes) (held : {answer}) : HostIO FullAccess {answer} visits [FS, Console] =
  match l {{
    Nil ↦ host_pure FullAccess {answer} held;
    Cons b more ↦ host_bind FullAccess Said {answer}
      (host_console FullAccess Said (write ConsoleStream.Stdout b)) (λ_. walk more ({last}))
  }}
"
    );
    let choice = split(step, &format!("walk rest ({first})"));
    program(
        &walk,
        &format!("host_bind FullAccess {answer} ExitCode ({choice}) (λv. {rest})"),
    )
}

#[test]
fn a_choice_that_answers_with_what_was_read() {
    let read = "host_console FullAccess Taken (read ConsoleStream.Stdin 16)";
    let chunk = |octets: &str| format!("Ok IOError ReadResult (ReadResult.Chunk {octets})");
    let rest = "match v {
      Err _ ↦ finish b\"E\" (ExitCode.Failure 8);
      Ok ReadResult.Eof ↦ finish b\"0\" (ExitCode.Failure 8);
      Ok (ReadResult.Chunk octets) ↦ finish octets (ExitCode.Failure 7) }";
    agrees(
        answers("Taken", read, &chunk("a"), &chunk("b"), rest),
        &[(&[], "hi", 7), (&["a"], "a", 7), (THREE, "bcdefdef", 7)],
    );
}

#[test]
fn a_choice_that_answers_with_octets() {
    let step = "host_bind FullAccess Said Bytes
      (host_console FullAccess Said (write ConsoleStream.Stdout b\"n\"))
      (λr. match r { Ok _ ↦ host_pure FullAccess Bytes b\"ok\"; Err _ ↦ host_pure FullAccess Bytes b\"er\" })";
    agrees(
        answers("Bytes", step, "a", "b", "finish v (ExitCode.Failure 7)"),
        &[(&[], "nok", 7), (&["a"], "a", 7), (THREE, "bcdefdef", 7)],
    );
}

/// `6 / (size a - 1)` decides between two words, so an operand of one octet
/// divides by zero. The division stays in a `let` before the step.
const MAY_FAULT: &str =
    "(match eq_int (div_int 6 (sub_int (size a) 1)) 3 { True ↦ b\"3\"; False ↦ b\"e\" })";

#[test]
fn a_step_whose_operand_may_fault() {
    let step = format!("say {MAY_FAULT} passed");
    let lanes = Lanes::new(ending(&split("turns args b\"g\"", &step)));
    lanes.end(&[
        (&[], "qk", 7),
        (&["abc"], "3k", 7),
        (&["abcd", "e"], "ek", 7),
    ]);
    lanes.fault(&["a"]);
}

/// Writes its operand twice.
const TWICE: &str = "proc twice_said (x : Bytes) : HostIO FullAccess Body visits [FS, Console] =
  say x (say x passed)
";
/// The operand is computed once, in a `let` before the two steps.
const COMPUTED_TWICE: &str = "twice_said (bytes_concat a (list_to_bytes (bytes_to_list a)))";

#[test]
fn a_computed_operand_used_by_two_steps() {
    agrees(
        program(
            TWICE,
            &bind(&split("turns args b\"g\"", COMPUTED_TWICE), END),
        ),
        &[
            (&[], "qk", 7),
            (&["a"], "aaaak", 7),
            (&["bc", "d"], "bcbcbcbck", 7),
        ],
    );
}

/// While a bracket is open, a choice whose only steps stand under `let`s, with
/// no recursive call beside them. Built before, by another route.
#[test]
fn a_choice_of_steps_under_lets_in_a_bracket() {
    let choice = format!(
        "match eq_int (size a) 1 {{ True ↦ {COMPUTED_TWICE}; False ↦ say {MAY_FAULT} passed }}"
    );
    let body = format!(
        "host_bind FullAccess Bracket ExitCode
      (withBuffer FullAccess Unit Unit 8 (λ_. {})) {AFTER}",
        then_w(&split("passed", &choice))
    );
    agrees(
        program(TWICE, &body),
        &[
            (&[], "wk", 7),
            (&["a"], "aaaawk", 7),
            (&["abc", "d"], "3wk", 7),
        ],
    );
}

#[test]
fn a_step_under_a_written_let() {
    let step = "let z : Int = div_int 6 (size a) in
      say (match eq_int z 6 { True ↦ a; False ↦ b\"m\" })
        (say (match eq_int z 3 { True ↦ a; False ↦ b\"M\" }) passed)";
    agrees(
        ending(&split("turns args b\"g\"", step)),
        &[
            (&[], "qk", 7),
            (&["a"], "aMk", 7),
            (&["ab", "c"], "mabk", 7),
        ],
    );
}

/// The division stands before the choice, so it faults whichever arm is meant.
#[test]
fn a_let_before_the_choice() {
    let text =
        |number: &str| format!("(match eq_int z {number} {{ True ↦ b\"3\"; False ↦ b\"e\" }})");
    let choice = split(
        &format!("say {} passed", text("1")),
        &format!("turns rest {}", text("3")),
    );
    let action = format!(
        "let z : Int = div_int 6 (size (match args {{ Nil ↦ b\"\"; Cons first _ ↦ first }})) in {choice}"
    );
    let lanes = Lanes::new(ending(&action));
    lanes.end(&[
        (&["a"], "qk", 7),
        (&["a", "b"], "eqk", 7),
        (&["ab", "c"], "3qk", 7),
    ]);
    lanes.fault(&[]);
}

/// The step's continuation chooses again and calls two recursive functions.
#[test]
fn recursive_calls_after_the_step() {
    let step = format!(
        "say b\"i\" ({})",
        then_w("match args { Nil ↦ steps (Suc Zero); Cons z more ↦ turns more z }")
    );
    agrees(
        ending(&split(&step, CALL)),
        &[(&[], "iswk", 7), (&["a"], "qk", 7), (THREE, "abcqk", 7)],
    );
}

/// The inner choice stands under the match on what the step answered.
#[test]
fn a_choice_after_a_read_in_an_arm() {
    let arm = "host_bind FullAccess Taken Body
      (host_console FullAccess Taken (read ConsoleStream.Stdin 16)) (λr. match r {
        Ok (ReadResult.Chunk c) ↦ host_bind FullAccess Body Body
          (match eq_int (size a) 1 { True ↦ say c passed; False ↦ turns rest c })
          (λ_. turns (Cons Bytes c (Nil Bytes)) c);
        Ok ReadResult.Eof ↦ failed;
        Err _ ↦ failed })";
    agrees(
        ending(&split("turns args b\"g\"", arm)),
        &[
            (&[], "qk", 7),
            (&["a"], "hihiqk", 7),
            (&["abc", "d"], "hiqhiqk", 7),
        ],
    );
}

/// The offset lies outside the buffer, so the outcome of the step is known when
/// the program is built, and its call of `turns` is never made. Built before.
#[test]
fn a_step_whose_outcome_is_known() {
    let step = "host_bind FullAccess (Result ResourceError BufferSpan) Body
      (thaw FullAccess buffer 64 b\"yo\")
      (λr. match r { Ok _ ↦ turns args b\"g\"; Err _ ↦ say b\"b\" passed })";
    let body = format!(
        "host_bind FullAccess Bracket ExitCode
      (withBuffer FullAccess Unit Unit 8 (λbuffer. {})) {AFTER}",
        then_w(&split(step, CALL))
    );
    agrees(
        program("", &body),
        &[(&[], "bwk", 7), (&["a"], "qwk", 7), (THREE, "abcqwk", 7)],
    );
}

#[test]
fn five_binds_in_a_row() {
    let mut body = END.to_string();
    for word in ["0", "1", "2", "3"] {
        let choice = split(&format!("say b\"{word}\" passed"), CALL);
        body = format!("(λ_. {})", bind(&choice, &body));
    }
    agrees(
        program("", &bind(&split(STEP, CALL), &body)),
        &[
            (&[], "n3210k", 7),
            (&["a"], "qqqqqk", 7),
            (THREE, "abcqabcqabcqabcqabcqk", 7),
        ],
    );
}
