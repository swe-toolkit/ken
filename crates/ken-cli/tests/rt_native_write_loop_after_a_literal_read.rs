//! A read at a literal offset, and then a loop that writes what was read, build
//! natively and do what the interpreter does.
//!
//! The check of a literal offset reduces while compiling. The function that
//! handles the write's answer then holds the whole write loop, and it has to
//! prove that it returns a `Ret`. It builds one and matches on it at once. The
//! match must not bring in its `Vis` case, which that `Ret` never selects.

#![cfg(all(target_os = "linux", target_env = "gnu"))]

use std::path::{Path, PathBuf};
use std::process::Command;

const PROGRAM: &str = r#"program capabilities FS FullAccess

import Capability.Process.Exit (host_bind, host_pure)

import Capability.System.Buffer (BufferHandle, MkBufferWindow)

import Capability.System.IO (readAt, writeAll)

import Capability.System.Resource
  (ResourceBodyErr,
    ResourceBodyOk,
    ResourceBodyResult,
    ResourceBracketOk,
    ResourceBracketResult,
    withBuffer,
    withResource)

const File : Type = Resource ResourceKind.FsHandle

const Body : Type = ResourceBodyResult Unit Unit

const Closed : Type = ResourceBracketResult Unit Unit

const good : Body = ResourceBodyOk Unit Unit MkUnit

const bad : Body = ResourceBodyErr Unit Unit MkUnit

proc copy
      (input : File) (output : File) (buffer : BufferHandle)
    : HostIO FullAccess Body
    visits [FS] =
  host_bind
    FullAccess
    (Result ResourceError ReadProgress)
    Body
    (readAt FullAccess input (0 : Int) buffer (MkBufferWindow (0 : Int) (8 : Int)))
    (λread.
      match read {
        Err _ ↦ host_pure FullAccess Body bad;
        Ok progress ↦
          match progress {
            ReadProgress.ReadEof ↦ host_pure FullAccess Body bad;
            ReadProgress.ReadSome span _ ↦
              host_bind
                FullAccess
                (Result ResourceError Unit)
                Body
                (writeAll FullAccess output (3 : Int) buffer span)
                (λwritten.
                  host_pure FullAccess Body (match written { Err _ ↦ bad; Ok _ ↦ good }))
          }
      })

proc into (input : File) (output : File) : HostIO FullAccess Body visits [FS] =
  host_bind
    FullAccess
    (Result ResourceError Closed)
    Body
    (withBuffer FullAccess Unit Unit (8 : Int) (copy input output))
    (λo.
      host_pure
        FullAccess
        Body
        (match o { Ok (ResourceBracketOk _) ↦ good; Ok _ ↦ bad; Err _ ↦ bad }))

proc from (cap : Cap FullAccess) (input : File) : HostIO FullAccess Body visits [FS] =
  host_bind
    FullAccess
    (Result FileError Closed)
    Body
    (withResource
      FullAccess
      Unit
      Unit
      cap
      (bytes_encode "output")
      (ResourceOpenMode.ResourceWriteCreate CreatePolicy.CreateOrTruncate)
      (into input))
    (λo.
      host_pure
        FullAccess
        Body
        (match o { Ok (ResourceBracketOk _) ↦ good; Ok _ ↦ bad; Err _ ↦ bad }))

proc main
      (_input : ProcessInput) (caps : ProgramCaps FullAccess)
    : HostIO FullAccess ExitCode
    visits [FS] =
  match caps {
    ProgramCaps.MkProgramCaps cap ↦
      host_bind
        FullAccess
        (Result FileError Closed)
        ExitCode
        (withResource
          FullAccess
          Unit
          Unit
          cap
          (bytes_encode "input")
          ResourceOpenMode.ResourceRead
          (from cap))
        (λo.
          host_pure
            FullAccess
            ExitCode
            (match o {
              Ok (ResourceBracketOk _) ↦ ExitCode.Success;
              Ok _ ↦ ExitCode.Failure 82;
              Err _ ↦ ExitCode.Failure 81
            }))
  }
"#;

/// The exit status of a run beside a file `input`, and what `output` holds.
fn run(mut command: Command, input: Option<&[u8]>) -> (i32, Option<Vec<u8>>) {
    let dir = tempfile::tempdir().expect("isolated directory");
    if let Some(octets) = input {
        std::fs::write(dir.path().join("input"), octets).expect("write the input");
    }
    let done = command
        .current_dir(dir.path())
        .output()
        .expect("the program runs");
    assert!(done.stdout.is_empty() && done.stderr.is_empty(), "{done:?}");
    (
        done.status.code().expect("exit status"),
        std::fs::read(dir.path().join("output")).ok(),
    )
}

/// Durable invariant: the build is accepted, and both runs give the stated
/// status and file. The transfers are those of `spec/30-surface/38-ffi-io.md`
/// sections 1.7.1 (`readAt`) and 1.7.3 (`writeAll`). The build belongs to
/// RT-NATIVE-CLOSURE-NEST-WITH-A-DIRECT-HOST-CALL: a host call that stands
/// directly in a bracket's body, once its offset check has reduced, builds.
#[test]
fn a_write_loop_after_a_read_at_a_literal_offset_matches_the_interpreter() {
    let package = Path::new(env!("CARGO_MANIFEST_DIR"));
    let catalog: [PathBuf; 1] = [package.join("../../catalog/packages")];
    let artifact = tempfile::tempdir().expect("isolated artifact directory");
    let built = ken_cli::build_native_program_with_roots(
        PROGRAM,
        ken_cli::SourceFormat::Ken,
        &catalog,
        "native-program",
        artifact.path(),
        ken_runtime::boundary_resource_profile::starter_smoke_profile(),
    )
    .unwrap_or_else(|error| panic!("the program builds: {error}"));
    // Inside the package, so that the interpreter finds the catalog.
    let source = tempfile::tempdir_in(package).expect("source directory");
    let path = source.path().join("program.ken");
    std::fs::write(&path, PROGRAM).expect("write the program");

    let runs: [(Option<&[u8]>, i32, Option<&[u8]>); 4] = [
        (Some(b"abcdefgh"), 0, Some(b"\0\0\0abcdefgh")),
        (Some(b"xyz"), 0, Some(b"\0\0\0xyz")),
        (Some(b""), 82, Some(b"")),
        (None, 81, None),
    ];
    for (input, status, output) in runs {
        let expected = (status, output.map(<[u8]>::to_vec));
        let mut interpreter = Command::new(env!("CARGO_BIN_EXE_ken"));
        interpreter.arg("run").arg(&path);
        assert_eq!(run(interpreter, input), expected, "interpreter, {input:?}");
        let native = Command::new(&built.artifact.executable_path);
        assert_eq!(run(native, input), expected, "native, {input:?}");
    }
}
