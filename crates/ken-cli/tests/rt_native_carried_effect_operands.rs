//! RT-NATIVE-CONSOLE-READ-INSIDE-BRACKET: a read of the console and the removal
//! of a directory build natively and do what `ken run` does, also where the
//! stream or the `recursive` flag reaches the call as a run-time value.
//!
//! In the body of a buffer or a mapping every operand is such a value, even one
//! that is written out in the call.
#![cfg(all(target_os = "linux", target_env = "gnu"))]

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const PRELUDE: &str = r#"program capabilities FS FullAccess, RootExecution Allow

import Capability.Console.Text (write, read)

import Capability.Process.Exit (host_bind, host_console, host_fs, host_pure)

import Capability.Filesystem.Authority (remove_directory)

import Capability.System.Buffer (BufferHandle)

import Capability.System.Mapping (MappingHandle, Anonymous)

import Capability.System.Resource
  (ResourceBodyResult, ResourceBodyOk, ResourceBodyErr, ResourceBracketResult, ResourceBracketOk,
    withBuffer, withMapping)

proc put (b : Bytes) : HostIO FullAccess (Result IOError Unit) visits [Console] =
  host_console FullAccess (Result IOError Unit) (write ConsoleStream.Stdout b)

proc end (code : UInt8) : HostIO FullAccess (ResourceBodyResult Unit UInt8) visits [FS, Console] =
  host_pure FullAccess (ResourceBodyResult Unit UInt8) (ResourceBodyOk Unit UInt8 code)

proc all (fuel : Nat) (left : Int) (total : Int)
    : HostIO FullAccess (ResourceBodyResult Unit UInt8) visits [FS, Console] =
  match fuel {
    Zero ↦ end (99 : UInt8);
    Suc less ↦
      host_bind FullAccess (Result IOError ReadResult) (ResourceBodyResult Unit UInt8)
        (host_console FullAccess (Result IOError ReadResult)
          (read ConsoleStream.Stdin (sub_int left total)))
        (λr. match r {
          Err _ ↦ end (98 : UInt8);
          Ok ReadResult.Eof ↦ end (int_to_uint8_raw total);
          Ok (ReadResult.Chunk b) ↦ all less left (add_int total (bytes_length b))
        })
  }
"#;

/// Where the call stands.
#[derive(Clone, Copy)]
enum Place {
    Buffer,
    Mapping,
    /// In no resource.
    Plain,
}
use Place::{Buffer, Mapping, Plain};

/// `body` knows the arguments `first` and `second`; its answer is the status.
fn program(place: Place, body: &str) -> String {
    let answers = "HostIO FullAccess (ResourceBodyResult Unit UInt8) visits [FS, Console]";
    let takes = "(cap : Cap FullAccess) (first : Bytes) (second : Bytes)";
    let resource = |handle: &str, open: &str| {
        (
            format!("proc body {takes} (_ : {handle}) : {answers} =\n  {body}\n"),
            format!(
                "host_bind FullAccess (Result ResourceError (ResourceBracketResult Unit UInt8)) ExitCode
        ({open} (λh. body cap first second h))
        (λo. match o {{
          Ok (ResourceBracketOk v) ↦ host_pure FullAccess ExitCode (ExitCode.Failure v);
          Ok _ ↦ host_pure FullAccess ExitCode (ExitCode.Failure (71 : UInt8));
          Err _ ↦ host_pure FullAccess ExitCode (ExitCode.Failure (72 : UInt8))
        }})"
            ),
        )
    };
    let (declared, called) = match place {
        Buffer => resource("BufferHandle", "withBuffer FullAccess Unit UInt8 (64 : Int)"),
        Mapping => resource(
            "MappingHandle",
            "withMapping FullAccess Unit UInt8 (Anonymous (4096 : Int)) MappingProt.ReadWrite",
        ),
        Plain => (
            format!("proc body {takes} : {answers} =\n  {body}\n"),
            "host_bind FullAccess (ResourceBodyResult Unit UInt8) ExitCode (body cap first second)
        (λo. match o {
          ResourceBodyOk v ↦ host_pure FullAccess ExitCode (ExitCode.Failure v);
          ResourceBodyErr _ ↦ host_pure FullAccess ExitCode (ExitCode.Failure (71 : UInt8))
        })"
            .to_owned(),
        ),
    };
    format!(
        "{PRELUDE}
{declared}
proc main (input : ProcessInput) (caps : ProgramCaps FullAccess)
    : HostIO FullAccess ExitCode visits [FS, Console] =
  match caps {{ ProgramCaps.MkProgramCaps cap ↦ match input {{ MkProcessInput arguments _ _ ↦
    match arguments {{
      Nil ↦ host_pure FullAccess ExitCode (ExitCode.Failure (99 : UInt8));
      Cons first later ↦ match later {{
        Nil ↦ host_pure FullAccess ExitCode (ExitCode.Failure (98 : UInt8));
        Cons second _ ↦ {called}
      }}
    }} }} }}
"
    )
}

/// Reads 16 octets from `stream` and goes on with `next`, which knows the
/// answer `r`.
fn reads(stream: &str, next: &str) -> String {
    format!(
        "host_bind FullAccess (Result IOError ReadResult) (ResourceBodyResult Unit UInt8)
    (host_console FullAccess (Result IOError ReadResult) (read ({stream}) (16 : Int)))
    (λr. {next})"
    )
}

/// Writes what was read. 9 is the end of the input, 8 a refused stream.
const SHOWN: &str = "match r {
      Err _ ↦ end (8 : UInt8);
      Ok ReadResult.Eof ↦ end (9 : UInt8);
      Ok (ReadResult.Chunk b) ↦
        host_bind FullAccess (Result IOError Unit) (ResourceBodyResult Unit UInt8) (put b)
          (λ_. end (5 : UInt8))
    }";

/// Removes the directory `first` and goes on with `next`, which knows the
/// answer `r`.
fn removes(recursive: &str, next: &str) -> String {
    format!(
        "host_bind FullAccess (Result FileError Unit) (ResourceBodyResult Unit UInt8)
    (host_fs FullAccess (Result FileError Unit) (remove_directory FullAccess cap ({recursive}) first))
    (λr. {next})"
    )
}

const REMOVED: &str = "match r { Ok _ ↦ end (3 : UInt8); Err _ ↦ end (4 : UInt8) }";

/// Whether the second argument is one octet long.
const CHOSEN: &str = "eq_int (bytes_length second) (1 : Int)";

/// Runs in a new directory that holds `full/x` and `empty`. Answers the exit
/// code, what was written, and what is left there.
fn run(mut command: Command, input: &str, arguments: [&str; 2]) -> (Option<i32>, String, String) {
    let scratch = tempfile::tempdir().unwrap();
    let directory = scratch.path().join("d");
    std::fs::create_dir_all(directory.join("full")).unwrap();
    std::fs::create_dir(directory.join("empty")).unwrap();
    std::fs::write(directory.join("full/x"), "").unwrap();
    let given = scratch.path().join("input");
    std::fs::write(&given, input).unwrap();
    let output = command
        .args(arguments)
        .current_dir(&directory)
        .stdin(Stdio::from(std::fs::File::open(&given).unwrap()))
        .output()
        .unwrap();
    let left = ["full", "full/x", "empty"].map(|path| {
        let left = directory.join(path).exists();
        if left {
            path
        } else {
            "-"
        }
    });
    let written = String::from_utf8_lossy(&output.stdout).into_owned();
    (output.status.code(), written, left.join(" "))
}

/// One run: standard input, the two arguments, and the exit code of `ken run`.
type Row<'a> = (&'a str, [&'a str; 2], i32);

/// Builds the program and compares each run with `ken run`: the exit code, the
/// output, and what is left of the directories.
#[track_caller]
fn agrees(source: &str, rows: &[Row]) {
    // Under the workspace, so the program finds `catalog/packages` above it.
    let work = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    let program = work.path().join("program.ken");
    std::fs::write(&program, source).unwrap();
    let profile: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/rt_native_result_join_phase/profile.json");
    let ken = env!("CARGO_BIN_EXE_ken");
    let artifact = work.path().join("artifact");
    let built = Command::new(ken)
        .arg("native-build")
        .args([&program, &artifact, &profile])
        .output()
        .unwrap();
    let errors = String::from_utf8_lossy(&built.stderr);
    assert!(built.status.success(), "native-build: {errors}");
    for (input, arguments, code) in rows {
        let mut command = Command::new(ken);
        command.arg("run").arg(&program).arg("--");
        let interpreted = run(command, input, *arguments);
        assert_eq!(
            interpreted.0,
            Some(*code),
            "ken run, {input:?} {arguments:?}"
        );
        let native = run(
            Command::new(artifact.join("ken-starter")),
            input,
            *arguments,
        );
        assert_eq!(native, interpreted, "{input:?} {arguments:?}");
    }
}

// Durable invariant (`38 §1.12`, which has both operations).
// MEASURED: exit code, output and remaining files of each native run against
// `ken run`, and the exit codes of `ken run` itself. CLAIMED: how a stream or a
// flag reaches the call does not decide whether the program builds, nor what
// the call does. THE GAP: the streams are those of a test process, no terminal.

#[test]
fn a_read_of_standard_input() {
    for place in [Buffer, Mapping] {
        let source = program(place, &reads("ConsoleStream.Stdin", SHOWN));
        agrees(&source, &[("", ["full", "a"], 9), ("zz", ["full", "a"], 5)]);
    }
}

#[test]
fn a_read_whose_answer_is_ignored() {
    let source = program(Buffer, &reads("ConsoleStream.Stdin", "end (7 : UInt8)"));
    agrees(&source, &[("", ["full", "a"], 7), ("zz", ["full", "a"], 7)]);
}

#[test]
fn a_read_of_a_stream_chosen_at_run_time() {
    let stream =
        format!("match {CHOSEN} {{ True ↦ ConsoleStream.Stdin; False ↦ ConsoleStream.Stdout }}");
    for place in [Buffer, Mapping, Plain] {
        let source = program(place, &reads(&stream, SHOWN));
        agrees(
            &source,
            &[("zz", ["full", "a"], 5), ("zz", ["full", "bb"], 8)],
        );
    }
}

#[test]
fn two_reads_in_sequence() {
    let second = "match r {
      Err _ ↦ end (8 : UInt8);
      Ok ReadResult.Eof ↦ end (6 : UInt8);
      Ok (ReadResult.Chunk b) ↦ end (int_to_uint8_raw (bytes_length b))
    }";
    let source = program(
        Buffer,
        &reads("ConsoleStream.Stdin", &reads("ConsoleStream.Stdin", second)),
    );
    let long = "123456789012345678901";
    agrees(
        &source,
        &[("zz", ["full", "a"], 6), (long, ["full", "a"], 5)],
    );
}

/// Control: a recursive reader runs its reads in direct style, and built before.
/// It counts from 20, because an exit code of 0 or 1 could come from elsewhere.
#[test]
fn a_recursive_reader() {
    let source = program(Buffer, "all (Suc (Suc (Suc Zero))) (24 : Int) (20 : Int)");
    agrees(
        &source,
        &[("", ["full", "a"], 20), ("zz", ["full", "a"], 22)],
    );
}

/// A directory with a file in it goes exactly when the flag is true.
#[test]
fn a_removal_with_a_written_flag() {
    for (place, flag, full) in [
        (Buffer, "True", 3),
        (Mapping, "False", 4),
        (Plain, "True", 3),
    ] {
        let source = program(place, &removes(flag, REMOVED));
        agrees(
            &source,
            &[
                ("", ["full", "a"], full),
                ("", ["empty", "a"], 3),
                ("", ["missing", "a"], 4),
            ],
        );
    }
}

#[test]
fn a_removal_with_a_computed_flag() {
    for place in [Buffer, Mapping, Plain] {
        let source = program(place, &removes(CHOSEN, REMOVED));
        agrees(&source, &[("", ["full", "a"], 3), ("", ["full", "bb"], 4)]);
    }
}

/// The flag is the answer of a match, and the opposite of the row above.
#[test]
fn a_removal_with_a_flag_chosen_by_a_match() {
    let flag = format!("match {CHOSEN} {{ True ↦ False; False ↦ True }}");
    for place in [Buffer, Plain] {
        let source = program(place, &removes(&flag, REMOVED));
        agrees(&source, &[("", ["full", "a"], 4), ("", ["full", "bb"], 3)]);
    }
}

#[test]
fn a_removal_and_then_a_read() {
    let source = program(
        Buffer,
        &removes(CHOSEN, &reads("ConsoleStream.Stdin", SHOWN)),
    );
    agrees(
        &source,
        &[("zz", ["full", "a"], 5), ("", ["full", "bb"], 9)],
    );
}
