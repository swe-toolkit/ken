//! Copyable end-to-end example for deterministic Ken application tests.

use ken_cli::{run_program, run_program_effect_observation, ProgramOutcome, SourceFormat};
use ken_interp::{
    CaptureHost, ConsoleStream, ConsoleTrace, FsTrace, HostCreatePolicy, VirtualFsNode,
};

const APP: &str = r#"program capabilities FS FullAccess
import Capability.Console.Text (write)
import Capability.Filesystem.Authority (writeFile)
import Capability.Process.Exit (host_bind, host_console, host_fs, host_pure)
proc main (input : ProcessInput) (caps : ProgramCaps FullAccess)
  : HostIO FullAccess ExitCode visits [FS, Console] =
  match input {
    MkProcessInput arguments environment cwd |->
      match arguments {
        Nil |-> host_pure FullAccess ExitCode (ExitCode.Failure 2) ;
        Cons argument _ |->
          match environment {
            Nil |-> host_pure FullAccess ExitCode (ExitCode.Failure 3) ;
            Cons entry _ |->
              match entry {
                MkProd _ value |->
                  match caps {
                    ProgramCaps.MkProgramCaps cap |->
                      host_bind FullAccess (Result FileError Unit) ExitCode
                        (host_fs FullAccess (Result FileError Unit)
                          (writeFile cap cwd CreatePolicy.CreateNew value))
                        (\_ .
                          host_bind FullAccess (Result IOError Unit) ExitCode
                            (host_console FullAccess (Result IOError Unit)
                              (write ConsoleStream.Stdout argument))
                            (\_ . host_pure FullAccess ExitCode ExitCode.Success))
                  }
              }
          }
      }
  }
"#;

#[derive(Debug, PartialEq, Eq)]
struct Snapshot {
    outcome: ProgramOutcome,
    stdout: Vec<u8>,
    console: Vec<ConsoleTrace>,
    filesystem: Vec<FsTrace>,
}

fn run_once() -> Snapshot {
    let mut host = CaptureHost::new(b"fixed stdin".to_vec());
    host.insert_directory(b"sandbox".to_vec());

    let outcome = run_program(
        APP,
        SourceFormat::Ken,
        &[std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages")],
        &[b"fixed argv".to_vec()],
        &[(b"FIXED_KEY".to_vec(), b"fixed env value".to_vec())],
        b"sandbox/output",
        &mut host,
    )
    .expect("application runs through the public driver");

    assert_eq!(host.stdout(), b"fixed argv");
    assert_eq!(
        host.trace(),
        &[ConsoleTrace::Write {
            stream: ConsoleStream::Stdout,
            bytes: b"fixed argv".to_vec(),
        }]
    );
    assert_eq!(
        host.fs_trace(),
        &[FsTrace::WriteFile {
            path: b"sandbox/output".to_vec(),
            policy: HostCreatePolicy::CreateNew,
            bytes: b"fixed env value".to_vec(),
        }]
    );
    assert_eq!(
        host.fs_nodes().get(b"sandbox/output".as_slice()),
        Some(&VirtualFsNode::File(b"fixed env value".to_vec()))
    );

    Snapshot {
        outcome,
        stdout: host.stdout().to_vec(),
        console: host.trace().to_vec(),
        filesystem: host.fs_trace().to_vec(),
    }
}

#[test]
fn injected_application_run_is_byte_identical_and_drives_capture_host() {
    let first = run_once();
    let second = run_once();
    assert_eq!(first, second);
    assert_eq!(first.outcome.exit_status, 0);
}

#[test]
fn checked_application_exposes_the_real_dispatch_observation() {
    let mut host = CaptureHost::new(b"fixed stdin".to_vec());
    host.insert_directory(b"sandbox".to_vec());
    let observation = run_program_effect_observation(
        APP,
        SourceFormat::Ken,
        &[std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages")],
        &[b"fixed argv".to_vec()],
        &[(b"FIXED_KEY".to_vec(), b"fixed env value".to_vec())],
        b"sandbox/./output",
        &mut host,
    )
    .expect("checked application produces a canonical interpreter observation");

    assert_eq!(observation.stdout, b"fixed argv");
    assert!(observation.stderr.is_empty());
    assert!(observation.filesystem_delta.is_empty());
    assert_eq!(observation.terminal_error, None);
    assert_eq!(observation.exit_status, 0);
    assert_eq!(observation.effect_trace.len(), 2);
    assert_eq!(observation.effect_trace[0].sequence, 0);
    assert_eq!(
        observation.effect_trace[0].operation,
        ken_runtime::HostOpV1::FsWriteFile
    );
    assert_eq!(
        observation.effect_trace[0]
            .capability
            .as_ref()
            .map(|identity| identity.0.as_str()),
        Some("FS")
    );
    assert!(matches!(
        &observation.effect_trace[0].request,
        ken_runtime::CanonicalRequestV1::FsWriteFile { path, bytes, .. }
            if path == b"sandbox/./output" && bytes == b"fixed env value"
    ));
    assert_eq!(observation.effect_trace[1].sequence, 1);
    assert_eq!(
        observation.effect_trace[1].operation,
        ken_runtime::HostOpV1::ConsoleWrite
    );
    assert_eq!(observation.effect_trace[1].capability, None);
    assert_eq!(host.stdout(), b"fixed argv");
    assert_eq!(
        host.fs_nodes().get(b"sandbox/output".as_slice()),
        Some(&VirtualFsNode::File(b"fixed env value".to_vec()))
    );

    let mut sibling_host = CaptureHost::new(b"fixed stdin".to_vec());
    sibling_host.insert_directory(b"sandbox".to_vec());
    let sibling = run_program_effect_observation(
        APP,
        SourceFormat::Ken,
        &[std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages")],
        &[b"fixed argv".to_vec()],
        &[(b"FIXED_KEY".to_vec(), b"fixed env value".to_vec())],
        b"sandbox/output",
        &mut sibling_host,
    )
    .expect("descriptor-equivalent sibling run produces an observation");
    assert_ne!(
        observation.effect_trace[0].request, sibling.effect_trace[0].request,
        "descriptor-equivalent paths retain distinct dispatched raw bytes"
    );
    assert_eq!(host.fs_nodes(), sibling_host.fs_nodes());
}
