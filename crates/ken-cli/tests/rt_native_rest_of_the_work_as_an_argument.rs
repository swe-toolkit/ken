//! LANG-NATIVE-REST-OF-THE-WORK-COMPUTED-BEFORE-THE-STEP: a loop hands on the rest of its
//! work as an argument, as in `then writer line (lines writer rest)`. `ken run` computes that
//! action first, up to its first operation, with the faults on the way. Native code may
//! compute it at its use if there can be none. So a program that can divide by zero somewhere
//! has to show that the functions it passes to the loop do not, or only after an operation.
//!
//! **Source.** `spec/40-runtime/42-evaluation.md` §2 and §3.3; Architect evt_77kgx0137k5ek.
//!
//! **Promise classes.** That both lanes write the same and end alike, with the lines in front
//! of a fault, is a durable invariant, and so is that no fault is lost. Each text and status
//! is a normative compatibility vector. The refusals are transition sentinels: one retires
//! when native code can compute the faults of an action before it performs another.
//!
//! **MEASURED:** what both lanes write and how they end, for up to 1,000 operands, and the
//! code and cause of each refusal. **CLAIMED:** such a loop builds if no function that reaches
//! its parameters can fault before its first operation, and then a fault after an operation
//! keeps its place; otherwise it is refused, and never writes what `ken run` does not. **THE
//! GAP:** the listed forms. Which parameters are found to be harmless is in the unit rows of
//! `harmless_parameters`.
#![cfg(all(target_os = "linux", target_env = "gnu"))]

#[path = "support/native_library.rs"]
mod native_library;

use native_library::{Folder, Library};
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const HEAD: &str = "program capabilities FS FullAccess

import Capability.Process.Exit (host_bind, host_console, host_pure)
import Capability.Console.Text (write)

fn count (xs : List Bytes) : Nat = match xs { Nil ↦ Zero; Cons _ rest ↦ Suc (count rest) }
fn int_of (n : Nat) : Int = match n { Zero ↦ 0; Suc m ↦ add_int 1 (int_of m) }
";

/// A loop `lines` over a writer and a function that makes the text of a word. It writes the
/// words, each with an `n` after it, and gathers those that are short. A word of three letters
/// is a fault for what reads it with `gap 3`, and its line with `gap 4`.
const LINES: &str = "
def Act = HostIO FullAccess Int
def Writer = Bytes → HostIO FullAccess (Option Bytes)
proc put (t : Bytes) : HostIO FullAccess (Option Bytes) visits [Console] =
  host_bind FullAccess (Result IOError Unit) (Option Bytes)
    (host_console FullAccess (Result IOError Unit) (write ConsoleStream.Stdout t))
    (λw. host_pure FullAccess (Option Bytes) (match w { Ok _ ↦ None Bytes; Err _ ↦ Some Bytes b\"e\" }))
fn gap (n : Int) (t : Bytes) : Bool = leq_int 0 (div_int 10 (sub_int (bytes_length t) n))
fn same (t : Bytes) : Bytes = t
fn divides (t : Bytes) : Bytes = match gap 3 t { True ↦ t; False ↦ t }
proc divides_first (t : Bytes) : HostIO FullAccess (Option Bytes) visits [Console] =
  match gap 4 t { True ↦ put t; False ↦ put t }
proc divides_after (t : Bytes) : HostIO FullAccess (Option Bytes) visits [Console] =
  host_bind FullAccess (Option Bytes) (Option Bytes) (put t)
    (λr. host_pure FullAccess (Option Bytes) (match gap 4 t { True ↦ r; False ↦ r }))
proc then_do (writer : Writer) (t : Bytes) (later : $LATER) : HostIO FullAccess Int visits [Console] =
  host_bind FullAccess (Option Bytes) Int (writer t) (λfailed. match failed {
    None ↦ $USE; Some why ↦ host_pure FullAccess Int (bytes_length why) })
proc lines (writer : Writer) (text_of : $TEXT) (xs : List Bytes) (acc : Bytes) : HostIO FullAccess Int visits [Console] =
  match xs {
    Nil ↦ match eq_int (bytes_length acc) 0 {
      True ↦ host_pure FullAccess Int 0;
      False ↦ then_do writer acc ($HAND (host_pure FullAccess Int 3)) };
    Cons x rest ↦ let more : Bytes = bytes_concat acc (bytes_concat ($READ x) b\"n\") in
      match leq_int 4 (bytes_length more) {
        False ↦ lines writer text_of rest more;
        True ↦ then_do writer more ($HAND (lines writer text_of rest b\"\")) } }
";

/// The program ends with 100 divided by one more than what the loop answers.
const MAIN: &str = "
proc main (input : ProcessInput) (_caps : ProgramCaps FullAccess) : HostIO FullAccess ExitCode visits [FS, Console] =
  match input { MkProcessInput ws _ _ ↦ host_bind FullAccess Int ExitCode ($START)
    (λr. host_pure FullAccess ExitCode (ExitCode.Failure (int_to_uint8_raw (share (add_int r 1))))) }
fn share (n : Int) : Int = div_int 100 n
";

/// What a run writes, and its status or that it divides by zero.
type End = (String, Option<i32>);

fn end(text: &str, status: i32) -> End {
    (text.to_string(), Some(status))
}

fn fault(text: &str) -> End {
    (text.to_string(), None)
}

struct Build {
    directory: tempfile::TempDir,
    source: PathBuf,
    output: Output,
}

impl Build {
    fn of(text: &str) -> Self {
        // Under the workspace, so the program finds `catalog/packages` above it.
        let directory = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
        let source = directory.path().join("program.ken");
        std::fs::write(&source, format!("{HEAD}{text}")).unwrap();
        let output = Command::new(env!("CARGO_BIN_EXE_ken"))
            .arg("native-build")
            .arg(&source)
            .arg(directory.path().join("artifact"))
            .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join(native_library::PROFILE))
            .output()
            .unwrap();
        Self {
            directory,
            source,
            output,
        }
    }

    fn native(&self) -> PathBuf {
        self.directory.path().join("artifact/ken-starter")
    }

    #[track_caller]
    fn interpreted(&self, words: &[&str]) -> End {
        let mut run = Command::new(env!("CARGO_BIN_EXE_ken"));
        run.arg("run").arg(&self.source).arg("--");
        ended(run.args(words), 101, "div_int has zero divisor")
    }

    /// Both lanes end as `expected` says.
    #[track_caller]
    fn ends(&self, words: &[&str], expected: End) {
        let error = String::from_utf8_lossy(&self.output.stderr);
        assert!(self.output.status.success(), "{error}");
        let mut run = Command::new(self.native());
        let native = ended(run.args(words), 1, "ken native trap: division by zero");
        let count = words.len();
        assert_eq!(native, expected, "native, {count} words");
        assert_eq!(self.interpreted(words), expected, "ken run, {count} words");
    }
}

#[track_caller]
fn ended(run: &mut Command, fault: i32, message: &str) -> End {
    let output = run.output().unwrap();
    let error = String::from_utf8_lossy(&output.stderr);
    let text = String::from_utf8(output.stdout).unwrap();
    if output.status.code() == Some(fault) && error.contains(message) {
        return (text, None);
    }
    assert!(error.is_empty(), "{error}");
    (text, Some(output.status.code().expect("a status")))
}

/// The loop, started with this writer and this function for the text of a word.
fn loop_with(writer: &str, text_of: &str) -> String {
    loop_over(writer, text_of, "ws", "Bytes → Bytes", "text_of")
}

/// The same over the words `over`. Its parameter `text_of` has the type `ty`, and it reads
/// the text of a word with `read`.
fn loop_over(writer: &str, text_of: &str, over: &str, ty: &str, read: &str) -> String {
    let lines = LINES
        .replace("$LATER", "Act")
        .replace("$USE", "later")
        .replace("$HAND ", "")
        .replace("$TEXT", ty)
        .replace("$READ", read);
    let start = format!("lines {writer} {text_of} {over} b\"\"");
    format!("{lines}{}", MAIN.replace("$START", &start))
}

/// Without a fault: no word, short ones, long ones, and 1,000.
#[track_caller]
fn writes_every_line(program: &Build) {
    program.ends(&[], end("", 100));
    program.ends(&["aa"], end("aan", 25));
    program.ends(&["a", "bb", "c"], end("anbbncn", 25));
    program.ends(&["aaaa", "bbbbb"], end("aaaanbbbbbn", 100));
    program.ends(&["wwww"; 1000], end(&"wwwwn".repeat(1000), 100));
}

/// The loop builds beside the division in `main`, with a writer and a function that do not
/// divide.
#[test]
fn a_loop_hands_on_the_rest_of_its_work() {
    writes_every_line(&Build::of(&loop_with("put", "same")));
}

/// The same with a writer alone, and one line for each word.
#[test]
fn a_loop_over_a_writer_alone_hands_on_the_rest_of_its_work() {
    let lines = "
proc put (t : Bytes) : HostIO FullAccess (Option Bytes) visits [Console] =
  host_bind FullAccess (Result IOError Unit) (Option Bytes)
    (host_console FullAccess (Result IOError Unit) (write ConsoleStream.Stdout t))
    (λw. host_pure FullAccess (Option Bytes) (match w { Ok _ ↦ None Bytes; Err _ ↦ Some Bytes b\"e\" }))
proc then_do (writer : Bytes → HostIO FullAccess (Option Bytes)) (t : Bytes) (later : HostIO FullAccess Int) : HostIO FullAccess Int visits [Console] =
  host_bind FullAccess (Option Bytes) Int (writer t) (λfailed. match failed {
    None ↦ later; Some why ↦ host_pure FullAccess Int (bytes_length why) })
proc lines (writer : Bytes → HostIO FullAccess (Option Bytes)) (xs : List Bytes) : HostIO FullAccess Int visits [Console] =
  match xs { Nil ↦ host_pure FullAccess Int 3; Cons x rest ↦ then_do writer (bytes_concat x b\"n\") (lines writer rest) }
";
    let program = Build::of(&format!(
        "{lines}{}",
        MAIN.replace("$START", "lines put ws")
    ));
    program.ends(&[], end("", 25));
    program.ends(&["a"], end("an", 25));
    program.ends(&["a", "bb"], end("anbbn", 25));
    program.ends(&["w"; 1000], end(&"wn".repeat(1000), 25));
}

/// The writer divides after its write. The lines in front of the fault are written, that of
/// the word with the fault too, and none behind it.
#[test]
fn a_fault_after_a_write_comes_after_the_lines_in_front_of_it() {
    let program = Build::of(&loop_with("divides_after", "same"));
    writes_every_line(&program);
    program.ends(&["aaaa", "bbb"], fault("aaaanbbbn"));
    program.ends(&["aaaa", "bbbb", "ccc", "dddd"], fault("aaaanbbbbncccn"));
}

/// A fault in front of the first operation of a later turn comes before any line, so the rest
/// of the work may not wait for its use. The program is refused. In the last two the loop
/// cannot know its function: another one calls it, or it comes out of a list.
#[test]
fn a_loop_that_could_fault_before_a_later_write_is_refused() {
    let on = "fn on (f : Bytes → Bytes) (t : Bytes) : Bytes = f t\n";
    let pick = "fn pick (fs : List (Bytes → Bytes)) : Bytes → Bytes =
  match fs { Nil ↦ same; Cons f _ ↦ f }\n";
    let listed = "(pick (Cons (Bytes → Bytes) divides (Nil (Bytes → Bytes))))";
    let handed = "(Bytes → Bytes) → Bytes → Bytes";
    for (name, text) in [
        ("the text", loop_with("put", "divides")),
        ("the writer", loop_with("divides_first", "same")),
        (
            "through another",
            on.to_string() + &loop_over("put", "on", "ws", handed, "text_of divides"),
        ),
        (
            "out of a list",
            pick.to_string() + &loop_with("put", listed),
        ),
    ] {
        let program = Build::of(&text);
        let error = String::from_utf8_lossy(&program.output.stderr);
        assert!(!program.output.status.success(), "{name} builds");
        assert!(
            error.contains("E0079") && error.contains("[host_answer_member_not_performed]"),
            "{name}: {error}"
        );
        assert!(!program.native().exists(), "{name}: a program is left");
        // No line, though the fault is in the second word.
        assert_eq!(program.interpreted(&["aaaa", "bbb"]), fault(""), "{name}");
    }
}

/// What to write in place of the two refused loops: the rest of the work as a function, whose
/// fault then comes in its turn; or all texts before the first line, and their fault too.
#[test]
fn a_loop_that_can_fault_has_two_forms_that_build() {
    let waiting = LINES
        .replace("$LATER", "Unit → Act")
        .replace("$USE", "later MkUnit")
        .replace("$HAND ", "λ_. ")
        .replace("$TEXT", "Bytes → Bytes")
        .replace("$READ", "text_of");
    for functions in ["put divides", "divides_first same"] {
        let start = format!("lines {functions} ws b\"\"");
        let program = Build::of(&format!("{waiting}{}", MAIN.replace("$START", &start)));
        program.ends(&["aaaa", "bbbb"], end("aaaanbbbbn", 100));
        program.ends(&["aaaa", "bbb", "cccc"], fault("aaaan"));
    }
    let texts = "fn texts (xs : List Bytes) : List Bytes =
  match xs { Nil ↦ Nil Bytes; Cons x rest ↦ Cons Bytes (divides x) (texts rest) }\n";
    let first = loop_over("put", "same", "(texts ws)", "Bytes → Bytes", "text_of");
    let program = Build::of(&format!("{texts}{first}"));
    program.ends(&["aaaa", "bbbb"], end("aaaanbbbbn", 100));
    program.ends(&["aaaa", "bbb", "cccc"], fault(""));
}

/// Two loops over functions that perform nothing and whose answer no run uses that gets to
/// three, where `bad` faults. If a call of the parameter were harmless, the fault would be
/// lost and the program would end.
///
/// In the first, one of two callers hands over `bad`. In the second, `h` can fault only
/// because `pf` can, so that `ap` is no better is found in a second round.
#[test]
fn a_fault_in_a_function_whose_answer_is_not_used_is_not_lost() {
    let first = "
fn pf (n : Nat) (f : Int → Int) (x : Int) : Int = match n { Zero ↦ x; Suc m ↦
  let v : Int = f x in match leq_int x 5 { True ↦ pf m f x; False ↦ add_int v x } }
fn run (n : Nat) (x : Int) : Int = add_int (pf n (λy. y) x) (pf n bad x)
";
    let second = "
fn pf (n : Nat) (f : Int → Int) (x : Int) : Int =
  let v : Int = f x in match n { Zero ↦ x; Suc m ↦ match leq_int x 5 { True ↦ pf m f x; False ↦ add_int v x } }
fn ap (k : Nat) (f : Nat → Int → Int) (x : Int) : Int =
  let v : Int = f k x in match k { Zero ↦ x; Suc j ↦ match leq_int x 5 { True ↦ ap j f x; False ↦ add_int v x } }
fn h (n : Nat) (x : Int) : Int = pf n bad x
fn run (n : Nat) (x : Int) : Int = add_int (pf n (λy. y) x) (ap n h x)
";
    for (functions, with_seven) in [(first, 33), (second, 40)] {
        let program = Build::of(&format!(
            "fn bad (y : Int) : Int = div_int 10 (sub_int y 3)
{functions}
proc main (input : ProcessInput) (_caps : ProgramCaps FullAccess) : HostIO FullAccess ExitCode visits [FS] =
  match input {{ MkProcessInput ws _ _ ↦ host_pure FullAccess ExitCode (ExitCode.Failure
    (int_to_uint8_raw (add_int 10 (run (count ws) (int_of (count ws)))))) }}
"
        ));
        for (words, status) in [(0, 10), (1, 12), (2, 14), (4, 18), (7, with_seven)] {
            program.ends(&vec!["x"; words], end("", status));
        }
        program.ends(&["x"; 3], fault(""));
    }
}

/// The same kind of loop out of a compiled library. The function that can fault is one of the
/// library's own, or the program hands it over.
#[test]
fn a_fault_in_a_loop_of_a_compiled_library_is_not_lost() {
    let library = "
fn bad (y : Int) : Int = div_int 10 (sub_int y 3)
fn pf (n : Nat) (f : Int → Int) (x : Int) : Int =
  let v : Int = f x in match n { Zero ↦ x; Suc m ↦ match leq_int x 5 { True ↦ pf m f x; False ↦ add_int v x } }
pub fn calm (n : Nat) (x : Int) : Int = pf n (λy. y) x
pub fn inside (n : Nat) (x : Int) : Int = pf n bad x
pub fn given (n : Nat) (f : Int → Int) (x : Int) : Int = pf n f x
";
    let built = Library::new("L", library, &["calm", "inside", "given"], &[]);
    for call in ["inside n x", "given n (λy. div_int 10 (sub_int y 3)) x"] {
        let program = format!(
            "import L (calm, inside, given)
fn count (xs : List Bytes) : Nat = match xs {{ Nil ↦ Zero; Cons _ rest ↦ Suc (count rest) }}
fn int_of (n : Nat) : Int = match n {{ Zero ↦ 0; Suc m ↦ add_int 1 (int_of m) }}
fn run (n : Nat) (x : Int) : Int = add_int (calm n x) ({call})
proc main (input : ProcessInput) (_caps : ProgramCaps FullAccess) : HostIO FullAccess ExitCode visits [FS] =
  match input {{ MkProcessInput ws _ _ ↦ host_pure FullAccess ExitCode (ExitCode.Failure
    (int_to_uint8_raw (add_int 10 (run (count ws) (int_of (count ws)))))) }}
"
        );
        // The program that is built has the library alone, the one that is run its source.
        let linked = Folder::new(&[]);
        let output = linked.build(&program, &[built.pinned()]);
        assert!(output.status.success(), "{call}: {output:?}");
        let source = Folder::new(&[("L", library)]);
        source.write_program(&program);
        for (words, expected) in [
            (0, end("", 10)),
            (1, end("", 12)),
            (2, end("", 14)),
            (3, fault("")),
            (4, end("", 18)),
            (7, end("", 33)),
        ] {
            let words = vec!["x"; words];
            let mut native = Command::new(linked.path("out/ken-starter"));
            let native = ended(native.args(&words), 1, "ken native trap: division by zero");
            assert_eq!(native, expected, "native, {call}: {words:?}");
            let mut run = Command::new(env!("CARGO_BIN_EXE_ken"));
            run.arg("run").arg(source.path("main.ken")).arg("--");
            let run = ended(run.args(&words), 101, "div_int has zero divisor");
            assert_eq!(run, expected, "ken run, {call}: {words:?}");
        }
    }
}
