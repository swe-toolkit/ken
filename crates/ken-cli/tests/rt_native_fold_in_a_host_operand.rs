//! A fold over a tree whose nodes hold their children in a list, written as an
//! operand of a host operation. Each program runs through the interpreter and
//! as a linked native binary.
//!
//! SOURCE: `spec/40-runtime/42-evaluation.md` §3.3 (an arm receives a lifted
//! result for each nested argument) and §2 (an operand is a value before the
//! operation runs).
//!
//! Durable invariant for every row here. MEASURED: for none to three arguments
//! both lanes write the same octets and end alike, and the octets and the exit
//! code are the stated ones. CLAIMED: an operand that is a fold holds the fold
//! of its tree. THE GAP: the rows cover a write, a stream, a file capability
//! and the size of a buffer, not every operation. An operation that is itself
//! chosen by a fold is refused, as one chosen by any match is.
#![cfg(all(target_os = "linux", target_env = "gnu"))]

use std::path::Path;
use std::process::Command;

const PROFILE: &str = "tests/fixtures/rt_native_result_join_phase/profile.json";

const HEAD: &str = r#"program capabilities FS FullAccess, RootExecution Allow

import Capability.Console.Text (write)
import Capability.Filesystem.Authority (read_bytes)
import Capability.Process.Exit (host_bind, host_console, host_fs, host_pure)
import Capability.System.Resource
  (ResourceBodyOk, ResourceBodyResult, ResourceBracketOk, ResourceBracketResult, withBuffer)

data T = Leaf Bytes | Node Bytes (List T)

fn args_of (input : ProcessInput) : List Bytes = match input { MkProcessInput args _ _ ↦ args }
fn deep (args : List Bytes) : T =
  match args { Nil ↦ Leaf b"."; Cons a more ↦ Node a (Cons T (deep more) (Cons T (Leaf b"-") (Cons T (deep more) (Nil T)))) }
fn go (t : T) : Bytes =
  match t { Leaf k ↦ k; Node k kids ↦ match kids { Nil ↦ k; Cons x rest ↦ bytes_concat (recursive result for x) (recursive result for rest) } }
fn weigh (t : T) : Int =
  match t { Leaf k ↦ bytes_length k; Node k kids ↦ match kids { Nil ↦ 7; Cons x rest ↦ add_int (recursive result for x) (recursive result for rest) } }
"#;

const MAIN: &str = r#"
proc main (input : ProcessInput) (caps : ProgramCaps FullAccess) : HostIO FullAccess ExitCode visits [FS, Console] =
"#;

/// Writes `text` to `stream`, then ends with `code`. `r` is the answer of the
/// write.
fn writes(stream: &str, text: &str, code: &str) -> String {
    format!(
        "{MAIN}  host_bind FullAccess (Result IOError Unit) ExitCode
    (host_console FullAccess (Result IOError Unit) (write {stream} {text}))
    (λr. host_pure FullAccess ExitCode {code})
"
    )
}

/// 0 after a write that worked, 4 after one that failed.
const OUTCOME: &str = "(match r { Ok _ ↦ ExitCode.Success; Err _ ↦ ExitCode.Failure 4 })";

#[derive(Debug, PartialEq, Eq)]
enum End {
    /// Completed with this status.
    Exit(i32),
    /// The interpreter names a zero divisor, or the starter reports a trap.
    /// Which trap line the starter prints is not part of the claim.
    Fault,
}

/// A program and its native binary, in one directory.
struct Built(tempfile::TempDir);

impl Built {
    fn new(source: &str) -> Self {
        // Inside the checkout, so the program finds the catalog.
        let directory = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
        let path = |name: &str| directory.path().join(name);
        std::fs::write(path("program.ken"), format!("{HEAD}{source}")).unwrap();
        std::fs::write(path("note.txt"), "the note\n").unwrap();
        let built = Command::new(env!("CARGO_BIN_EXE_ken"))
            .arg("native-build")
            .args([path("program.ken"), path("native")])
            .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join(PROFILE))
            .output()
            .unwrap();
        assert!(built.status.success(), "{source}: {built:?}");
        Self(directory)
    }

    /// Both lanes write this to standard output, and end like this. With `full`,
    /// every write there fails.
    fn assert_ends(&self, arguments: &[&str], full: bool, written: &str, end: End) {
        let mut interpreter = Command::new(env!("CARGO_BIN_EXE_ken"));
        interpreter.args(["run", "program.ken", "--"]);
        let native = Command::new(self.0.path().join("native/ken-starter"));
        for (lane, mut command) in [("ken run", interpreter), ("native", native)] {
            command.args(arguments).current_dir(self.0.path());
            if full {
                let sink = std::fs::File::options().write(true).open("/dev/full");
                command.stdout(sink.unwrap());
            }
            let output = command.output().unwrap();
            let errors = String::from_utf8_lossy(&output.stderr);
            let faulted = match lane {
                "native" => {
                    output.status.code() == Some(1) && errors.starts_with("ken native trap: ")
                }
                _ => output.status.code() == Some(101) && errors.contains("_int has zero divisor"),
            };
            let ended = if faulted {
                End::Fault
            } else {
                assert!(errors.is_empty(), "{lane}, {arguments:?}: {output:?}");
                End::Exit(output.status.code().unwrap())
            };
            assert_eq!(
                (String::from_utf8_lossy(&output.stdout).as_ref(), &ended),
                (written, &end),
                "{lane}, {arguments:?}, full: {full}"
            );
        }
    }
}

const ARGUMENTS: [&[&str]; 4] = [&[], &["a"], &["a", "bb"], &["a", "bb", "c"]];

/// What `go` answers for the tree of each of `ARGUMENTS`.
const JOINED: [&str; 4] = [".", ".-.a", ".-.bb-.-.bba", ".-.c-.-.cbb-.-.c-.-.cbba"];

/// Each of `ARGUMENTS` writes and ends like this.
fn assert_rows(source: &str, rows: [(&str, i32); 4]) {
    let built = Built::new(source);
    for (arguments, (written, code)) in ARGUMENTS.into_iter().zip(rows) {
        built.assert_ends(arguments, false, written, End::Exit(code));
    }
}

#[test]
fn a_fold_as_the_written_bytes() {
    let built = Built::new(&writes(
        "ConsoleStream.Stdout",
        "(go (deep (args_of input)))",
        OUTCOME,
    ));
    for (arguments, written) in ARGUMENTS.into_iter().zip(JOINED) {
        built.assert_ends(arguments, false, written, End::Exit(0));
        built.assert_ends(arguments, true, "", End::Exit(4));
    }
}

#[test]
fn a_fold_bound_before_the_write() {
    let main = writes("ConsoleStream.Stdout", "text", OUTCOME).replacen(
        "  host_bind",
        "  let text : Bytes = go (deep (args_of input)) in\n  host_bind",
        1,
    );
    assert_rows(&main, JOINED.map(|written| (written, 0)));
}

#[test]
fn a_fold_passed_through_a_function() {
    let main = writes(
        "ConsoleStream.Stdout",
        "(say (go (deep (args_of input))))",
        OUTCOME,
    );
    let written = JOINED.map(|written| format!("{written}!"));
    assert_rows(
        &format!("fn say (t : Bytes) : Bytes = bytes_concat t b\"!\"\n{main}"),
        written.each_ref().map(|written| (written.as_str(), 0)),
    );
}

#[test]
fn a_fold_over_a_plain_list_as_the_written_bytes() {
    let main = writes("ConsoleStream.Stdout", "(joined (args_of input))", OUTCOME);
    assert_rows(
        &format!("fn joined (xs : List Bytes) : Bytes = match xs {{ Nil ↦ b\".\"; Cons x rest ↦ bytes_concat x (joined rest) }}\n{main}"),
        [(".", 0), ("a.", 0), ("abb.", 0), ("abbc.", 0)],
    );
}

/// Both operands of one write are folds.
#[test]
fn a_fold_as_each_operand_of_one_write() {
    let main = writes(
        "(stream_of (deep (args_of input)))",
        "(go (deep (args_of input)))",
        OUTCOME,
    );
    assert_rows(
        &format!("fn stream_of (t : T) : ConsoleStream =\n  match t {{ Leaf k ↦ ConsoleStream.Stdout; Node k kids ↦ match kids {{ Nil ↦ ConsoleStream.Stderr; Cons x rest ↦ (recursive result for x) }} }}\n{main}"),
        JOINED.map(|written| (written, 0)),
    );
}

/// The compiler counts the matches of a body in source order, so the operand
/// must be lowered before what follows the write.
#[test]
fn a_fold_in_the_write_and_another_after_it() {
    let code = "(ExitCode.Failure (int_to_uint8_raw (weigh (deep (args_of input)))))";
    let codes = [1, 10, 28, 64];
    let mut rows = JOINED.map(|written| (written, 0));
    for (row, code) in rows.iter_mut().zip(codes) {
        row.1 = code;
    }
    assert_rows(
        &writes("ConsoleStream.Stdout", "(go (deep (args_of input)))", code),
        rows,
    );
}

#[test]
fn a_fold_written_in_each_turn_of_a_loop() {
    assert_rows(
        &format!(
            "proc each (args : List Bytes) (n : Int) : HostIO FullAccess ExitCode visits [FS, Console] =
  match args {{ Nil ↦ host_pure FullAccess ExitCode (ExitCode.Failure (int_to_uint8_raw n));
    Cons a more ↦ host_bind FullAccess (Result IOError Unit) ExitCode
      (host_console FullAccess (Result IOError Unit) (write ConsoleStream.Stdout (go (deep args))))
      (λ_. each more (add_int n 1)) }}
{MAIN}  each (args_of input) 7
"
        ),
        [
            ("", 7),
            (".-.a", 8),
            (".-.bb-.-.bba.-.bb", 9),
            (".-.c-.-.cbb-.-.c-.-.cbba.-.c-.-.cbb.-.c", 10),
        ],
    );
}

/// The capability of a file operation is an operand as well.
#[test]
fn a_fold_as_the_capability() {
    assert_rows(
        &format!(
            "fn pick (c : Cap FullAccess) (t : T) : Cap FullAccess =
  match t {{ Leaf k ↦ c; Node k kids ↦ match kids {{ Nil ↦ c; Cons x rest ↦ (recursive result for x) }} }}
{MAIN}  match caps {{ ProgramCaps.MkProgramCaps cap ↦
    host_bind FullAccess (Result FileError Bytes) ExitCode
      (host_fs FullAccess (Result FileError Bytes) (read_bytes FullAccess (pick cap (deep (args_of input))) b\"note.txt\"))
      (λgot. match got {{
        Err _ ↦ host_pure FullAccess ExitCode (ExitCode.Failure 9);
        Ok text ↦ host_bind FullAccess (Result IOError Unit) ExitCode
          (host_console FullAccess (Result IOError Unit) (write ConsoleStream.Stdout text))
          (λ_. host_pure FullAccess ExitCode ExitCode.Success) }}) }}
"
        ),
        [("the note\n", 0); 4],
    );
}

/// A fold gives the size of a buffer. Another is written in the buffer's body,
/// and again after it.
#[test]
fn a_fold_as_the_size_of_a_buffer() {
    let written = JOINED.map(|written| written.repeat(2));
    let codes = [1, 10, 28, 64];
    assert_rows(
        &format!(
            "proc say (t : T) (args : List Bytes) : HostIO FullAccess (ResourceBodyResult Unit Int) visits [FS, Console] =
  host_bind FullAccess (Result IOError Unit) (ResourceBodyResult Unit Int)
    (host_console FullAccess (Result IOError Unit) (write ConsoleStream.Stdout (go t)))
    (λ_. host_pure FullAccess (ResourceBodyResult Unit Int) (ResourceBodyOk Unit Int (weigh (deep args))))
{MAIN}  host_bind FullAccess (Result ResourceError (ResourceBracketResult Unit Int)) ExitCode
    (withBuffer FullAccess Unit Int (weigh (deep (args_of input))) (λ_. say (deep (args_of input)) (args_of input)))
    (λo. match o {{
      Ok (ResourceBracketOk n) ↦ host_bind FullAccess (Result IOError Unit) ExitCode
        (host_console FullAccess (Result IOError Unit) (write ConsoleStream.Stdout (go (deep (args_of input)))))
        (λ_. host_pure FullAccess ExitCode (ExitCode.Failure (int_to_uint8_raw n)));
      Ok _ ↦ host_pure FullAccess ExitCode (ExitCode.Failure 200);
      Err _ ↦ host_pure FullAccess ExitCode (ExitCode.Failure 201) }})
"
        ),
        std::array::from_fn(|index| (written[index].as_str(), codes[index])),
    );
}

/// The write stands after the call of the procedure to itself.
#[test]
fn a_fold_written_after_the_recursive_call() {
    assert_rows(
        &format!(
            "proc each (args : List Bytes) : HostIO FullAccess Int visits [FS, Console] =
  match args {{ Nil ↦ host_pure FullAccess Int 1;
    Cons a more ↦ host_bind FullAccess Int Int (each more)
      (λn. host_bind FullAccess (Result IOError Unit) Int
        (host_console FullAccess (Result IOError Unit) (write ConsoleStream.Stdout (bytes_concat (go (Node a (Cons T (Leaf a) (Cons T (deep args) (Nil T))))) b\"/\")))
        (λ_. host_pure FullAccess Int (add_int (mul_int n 3) (bytes_length a)))) }}
{MAIN}  host_bind FullAccess Int ExitCode (each (args_of input)) (λn. host_pure FullAccess ExitCode (ExitCode.Failure (int_to_uint8_raw n)))
"
        ),
        [
            ("", 1),
            ("a.-.aa/", 4),
            ("bb.-.bbbb/a.-.bb-.-.bbaa/", 16),
            (
                "c.-.cc/bb.-.c-.-.cbbbb/a.-.c-.-.cbb-.-.c-.-.cbbaa/",
                43,
            ),
        ],
    );
}

/// THE GAP: a computation that can fault is bound before the operation, so this
/// fold does not stand in the operand when the operation is lowered. The row
/// pins the order that a user sees: the first write is done, or has failed,
/// when the fold stops the program, and the second write is not done.
#[test]
fn a_fold_that_faults_stops_between_the_writes() {
    let built = Built::new(&format!(
        "fn sum (t : T) : Int =
  match t {{ Leaf k ↦ 1; Node k kids ↦ match kids {{ Nil ↦ 0; Cons x rest ↦ add_int (div_int 12 (sub_int (bytes_length k) 1)) (add_int (recursive result for x) (recursive result for rest)) }} }}
fn show (n : Int) : Bytes = match leq_int n 14 {{ True ↦ b\"small\"; False ↦ b\"large\" }}
{MAIN}  host_bind FullAccess (Result IOError Unit) ExitCode
    (host_console FullAccess (Result IOError Unit) (write ConsoleStream.Stdout b\"first \"))
    (λa. host_bind FullAccess (Result IOError Unit) ExitCode
      (host_console FullAccess (Result IOError Unit) (write ConsoleStream.Stdout (show (sum (deep (args_of input))))))
      (λb. host_pure FullAccess ExitCode (match a {{ Err _ ↦ ExitCode.Failure 4; Ok _ ↦ match b {{ Err _ ↦ ExitCode.Failure 5; Ok _ ↦ ExitCode.Success }} }})))
"
    ));
    let rows: [(&[&str], &str, End, End); 4] = [
        (&[], "first small", End::Exit(0), End::Exit(4)),
        (&["bb"], "first large", End::Exit(0), End::Exit(4)),
        (&["a"], "first ", End::Fault, End::Fault),
        (&["bb", "a"], "first ", End::Fault, End::Fault),
    ];
    for (arguments, written, end, end_when_full) in rows {
        built.assert_ends(arguments, false, written, end);
        built.assert_ends(arguments, true, "", end_when_full);
    }
}
