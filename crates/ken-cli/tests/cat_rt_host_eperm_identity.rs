//! RT-HOST-EPERM-IDENTITY AC-1 and AC-2: an operation the host does not allow
//! at all (`EPERM`) and a file whose permission bits refuse the caller
//! (`EACCES`) reach a Ken program as different causes, each with its own text.
//! One program takes both errors from the kernel, as `ken run` and as a native
//! artifact.
#![cfg(target_os = "linux")]

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

const RESOURCE_PROFILE: &str = r#"{"runtime":{"invocation_epochs":18446744073709551615},"call_events":{"event_generations":18446744073709551615,"live_pending_slots":256},"invocation":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536},"persistent":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536}}"#;

/// Belongs to root on every Linux host, and is readable by everyone.
const OWNED_BY_ROOT: &str = "/etc/passwd";

/// Changes the mode of its first argument to 644, reads its second, and
/// prints one line on how each ended.
const PROGRAM: &str = r#"program capabilities FS AFull "/"

import Capability.Console.Text (write)
import Capability.Filesystem.Authority (change_mode, readFile)
import Capability.Process.Exit (host_bind, host_console, host_fs, host_pure)
import Capability.System.ErrorText (io_error_text)

fn cause_name (error : IOError) : String =
  match error {
    IOError.NotFound |-> "NotFound";
    IOError.PermissionDenied |-> "PermissionDenied";
    IOError.CapabilityDenied |-> "CapabilityDenied";
    IOError.BrokenPipe |-> "BrokenPipe";
    IOError.Interrupted |-> "Interrupted";
    IOError.AlreadyExists |-> "AlreadyExists";
    IOError.InvalidInput |-> "InvalidInput";
    IOError.IsDirectory |-> "IsDirectory";
    IOError.NotDirectory |-> "NotDirectory";
    IOError.NotEmpty |-> "NotEmpty";
    IOError.Unsupported |-> "Unsupported";
    IOError.Revoked |-> "Revoked";
    IOError.Other errno |->
      match eq_int errno (1 : Int) { True |-> "Other 1"; False |-> "Other errno" }
  }

fn error_line (error : FileError) : Bytes =
  match error {
    MkFileError _ _ cause |->
      bytes_concat (bytes_encode (cause_name cause))
        (bytes_concat (bytes_encode ": ")
          (bytes_concat (io_error_text cause) (bytes_encode "\n")))
  }

proc say (text : Bytes) : HostIO AFull ExitCode visits [Console] =
  host_bind AFull (Result IOError Unit) ExitCode
    (host_console AFull (Result IOError Unit) (write ConsoleStream.Stdout text))
    (\_. host_pure AFull ExitCode ExitCode.Success)

fn changed_line (answer : Result FileError Unit) : Bytes =
  match answer { Err error |-> error_line error; Ok _ |-> bytes_encode "done\n" }

fn read_line (answer : Result FileError Bytes) : Bytes =
  match answer { Err error |-> error_line error; Ok _ |-> bytes_encode "done\n" }

proc perform (cap : Cap AFull) (owned : Bytes) (sealed : Bytes)
  : HostIO AFull ExitCode visits [FS, Console] =
  host_bind AFull (Result FileError Unit) ExitCode
    (host_fs AFull (Result FileError Unit) (change_mode AFull cap owned (420 : Int)))
    (\changed. host_bind AFull ExitCode ExitCode (say (changed_line changed))
      (\_. host_bind AFull (Result FileError Bytes) ExitCode
        (host_fs AFull (Result FileError Bytes) (readFile AFull cap sealed))
        (\contents. say (read_line contents))))

proc main (input : ProcessInput) (caps : ProgramCaps AFull)
  : HostIO AFull ExitCode visits [FS, Console] =
  match caps {
    ProgramCaps.MkProgramCaps cap |->
      match input {
        MkProcessInput argv _ _ |->
          match argv {
            Nil |-> say (bytes_encode "usage\n");
            Cons owned rest |->
              match rest {
                Nil |-> say (bytes_encode "usage\n");
                Cons sealed _ |-> perform cap owned sealed
              }
          }
      }
  }
"#;

/// Runs one lane to its end, or panics at `limit`.
fn answer(mut command: Command, limit: Duration) -> (Option<i32>, String, String) {
    let mut child = command
        .env_remove("RUST_MIN_STACK")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let started = Instant::now();
    // The program prints two lines, so neither pipe can fill before it exits.
    while child.try_wait().unwrap().is_none() {
        if started.elapsed() > limit {
            let _ = child.kill();
            let _ = child.wait();
            panic!("no answer in {limit:?}: {command:?}");
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    let output = child.wait_with_output().unwrap();
    let text = |bytes| String::from_utf8(bytes).unwrap();
    (
        output.status.code(),
        text(output.stdout),
        text(output.stderr),
    )
}

/// Promise class: normative compatibility vector (38 §1.8 (4), 95 §2).
///
/// MEASURED: status, stdout and stderr of one program, in both lanes, after
/// `change_mode` on a file of root's and `readFile` on a mode-000 file of the
/// caller's. CLAIMED: the kernel's `EPERM` arrives as `Other 1` and its
/// `EACCES` as `PermissionDenied`, and each prints the C library's text. THE
/// GAP: the preconditions prove which errno the kernel gives for the same two
/// acts, not for the program's own calls; other operations share the one
/// mapping, whose unit row is in ken-host.
#[test]
fn eperm_and_eacces_reach_a_program_as_different_causes() {
    let scratch = tempfile::tempdir().unwrap();
    let sealed = scratch.path().canonicalize().unwrap().join("sealed");
    std::fs::write(&sealed, b"").unwrap();
    std::fs::set_permissions(&sealed, std::fs::Permissions::from_mode(0)).unwrap();
    // Root passes both checks, so a run as root stops here. The mode asked for
    // is the one the file has.
    let owned = std::fs::metadata(OWNED_BY_ROOT).unwrap().permissions();
    let errno = |result: std::io::Result<()>| result.map_err(|error| error.raw_os_error());
    assert_eq!(
        errno(std::fs::set_permissions(OWNED_BY_ROOT, owned)),
        Err(Some(libc::EPERM)),
        "precondition: the caller does not own {OWNED_BY_ROOT}"
    );
    assert_eq!(
        errno(std::fs::File::open(&sealed).map(drop)),
        Err(Some(libc::EACCES)),
        "precondition: a mode-000 file is refused"
    );

    // Inside the checkout, so the program resolves the catalog.
    let build = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    let source = build.path().join("program.ken");
    let profile = build.path().join("profile.json");
    std::fs::write(&source, PROGRAM).unwrap();
    std::fs::write(&profile, RESOURCE_PROFILE).unwrap();
    let built = Command::new(env!("CARGO_BIN_EXE_ken"))
        .arg("native-build")
        .args([&source, &build.path().join("native"), &profile])
        .output()
        .unwrap();
    assert!(
        built.status.success(),
        "{}",
        String::from_utf8_lossy(&built.stderr)
    );
    let artifact = PathBuf::from(String::from_utf8(built.stdout).unwrap().trim());

    let mut interpreted = Command::new(env!("CARGO_BIN_EXE_ken"));
    interpreted.arg("run").arg(&source).arg("--");
    let native = Command::new(artifact);
    // The program's root is `/`, and its paths are relative to that.
    let from_root = |path: &Path| path.strip_prefix("/").unwrap().to_owned();
    let expected = "Other 1: Operation not permitted\nPermissionDenied: Permission denied\n";
    for (lane, mut command, limit) in [
        // The interpreter checks the whole program first.
        ("ken run", interpreted, Duration::from_secs(120)),
        ("native", native, Duration::from_secs(20)),
    ] {
        command
            .arg(from_root(Path::new(OWNED_BY_ROOT)))
            .arg(from_root(&sealed));
        assert_eq!(
            answer(command, limit),
            (Some(0), expected.to_owned(), String::new()),
            "{lane}"
        );
    }
}
