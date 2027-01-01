//! RT-FS-METADATA-WITHOUT-READ-OPEN AC-1: `file_metadata`, and a resource
//! opened with `ResourceOpenMode.ResourceMetadata`, describe an entry without
//! opening it for reading. Every row runs one Ken program as `ken run` and as
//! a native artifact, each in its own child process under a deadline, so a
//! lane that waits for a FIFO's writer fails its row instead of hanging.
#![cfg(target_os = "linux")]

use std::os::unix::fs::{symlink, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

// One interpreted row took under 2 s locally, checking included, and a native
// row a few milliseconds. The limits leave room for a shared CI runner.
const INTERPRETED: Duration = Duration::from_secs(60);
const NATIVE: Duration = Duration::from_secs(20);

const RESOURCE_PROFILE: &str = r#"{"runtime":{"invocation_epochs":18446744073709551615},"call_events":{"event_generations":18446744073709551615,"live_pending_slots":256},"invocation":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536},"persistent":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536}}"#;

/// The imports every program shares; each adds its own operation's.
const IMPORTS: &str = r#"program capabilities FS FullAccess
import Capability.Console.Text (write)
import Capability.Process.Exit (host_bind, host_console, host_fs, host_pure)
"#;

/// Prints the answer: an `IOError` by name, or the kind and whether the size
/// is 5.
const ANSWERS: &str = r#"
fn cause_text (error : IOError) : String =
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
    IOError.Other _ |-> "Other"
  }

fn error_text (error : FileError) : String =
  match error { MkFileError _ _ cause |-> cause_text cause }

proc say (text : String) : HostIO FullAccess ExitCode visits [Console] =
  host_bind FullAccess (Result IOError Unit) ExitCode
    (host_console FullAccess (Result IOError Unit)
      (write ConsoleStream.Stdout (bytes_encode text)))
    (\_. host_pure FullAccess ExitCode ExitCode.Success)
"#;

const DESCRIPTIONS: &str = r#"
fn sized (five : Bool) (yes : String) (no : String) : String =
  match five { True |-> yes; False |-> no }

fn kind_text (kind : FileKind) (five : Bool) : String =
  match kind {
    FileKind.KFile |-> sized five "KFile 5" "KFile other";
    FileKind.KDirectory |-> "KDirectory";
    FileKind.KSymlink |-> sized five "KSymlink 5" "KSymlink other";
    FileKind.KOther |-> "KOther";
    FileKind.KFifo |-> "KFifo";
    FileKind.KSocket |-> "KSocket";
    FileKind.KBlockDevice |-> "KBlockDevice";
    FileKind.KCharDevice |-> "KCharDevice"
  }

fn metadata_text (metadata : FileMetadata) : String =
  match metadata {
    FileMetadata.MkFileMetadata size kind _ _ _ _ _ _ _ _ _ _ _ _ _ _ _ |->
      kind_text kind (eq_int size (5 : Int))
  }
"#;

/// Runs the program's own `perform` on its first argument.
const MAIN: &str = r#"
proc main (input : ProcessInput) (caps : ProgramCaps FullAccess)
  : HostIO FullAccess ExitCode visits [FS, Console] =
  match caps {
    ProgramCaps.MkProgramCaps cap |->
      match input {
        MkProcessInput argv _ _ |->
          match argv {
            Nil |-> say "usage";
            Cons path _ |-> perform cap path
          }
      }
  }
"#;

const FILE_METADATA: &str = r#"
proc perform (cap : Cap FullAccess) (path : Bytes)
  : HostIO FullAccess ExitCode visits [FS, Console] =
  host_bind FullAccess (Result FileError FileMetadata) ExitCode
    (host_fs FullAccess (Result FileError FileMetadata) (file_metadata FullAccess cap path))
    (\answer. match answer {
      Err error |-> say (error_text error);
      Ok metadata |-> say (metadata_text metadata)
    })
"#;

const RESOURCE_METADATA: &str = r#"
proc held (resource : Resource ResourceKind.FsHandle)
  : HostIO FullAccess (ResourceBodyResult ResourceError FileMetadata) visits [FS] =
  host_bind FullAccess (Result ResourceError FileMetadata)
    (ResourceBodyResult ResourceError FileMetadata)
    (resourceMetadata FullAccess resource)
    (\answer. match answer {
      Err error |-> host_pure FullAccess (ResourceBodyResult ResourceError FileMetadata)
        (ResourceBodyErr ResourceError FileMetadata error);
      Ok metadata |-> host_pure FullAccess (ResourceBodyResult ResourceError FileMetadata)
        (ResourceBodyOk ResourceError FileMetadata metadata)
    })

proc finish
  (outcome : Result FileError (ResourceBracketResult ResourceError FileMetadata))
  : HostIO FullAccess ExitCode visits [Console] =
  match outcome {
    Err error |-> say (error_text error);
    Ok bracket |-> match bracket {
      ResourceBracketOk metadata |-> say (metadata_text metadata);
      ResourceBracketBodyError _ |-> say "body error";
      ResourceBracketReleaseError _ |-> say "release error";
      ResourceBracketBodyAndReleaseError _ _ |-> say "body and release errors"
    }
  }

proc perform (cap : Cap FullAccess) (path : Bytes)
  : HostIO FullAccess ExitCode visits [FS, Console] =
  host_bind FullAccess (Result FileError (ResourceBracketResult ResourceError FileMetadata))
    ExitCode
    (withResource FullAccess ResourceError FileMetadata cap path
      ResourceOpenMode.ResourceMetadata held)
    (\outcome. finish outcome)
"#;

const READ_BYTES: &str = r#"
proc perform (cap : Cap FullAccess) (path : Bytes)
  : HostIO FullAccess ExitCode visits [FS, Console] =
  host_bind FullAccess (Result FileError Bytes) ExitCode
    (host_fs FullAccess (Result FileError Bytes) (read_bytes FullAccess cap path))
    (\answer. match answer {
      Err error |-> say (error_text error);
      Ok _ |-> say "done"
    })
"#;

const CHANGE_MODE: &str = r#"
proc perform (cap : Cap FullAccess) (path : Bytes)
  : HostIO FullAccess ExitCode visits [FS, Console] =
  host_bind FullAccess (Result FileError Unit) ExitCode
    (host_fs FullAccess (Result FileError Unit) (change_mode FullAccess cap path (420 : Int)))
    (\answer. match answer {
      Err error |-> say (error_text error);
      Ok _ |-> say "done"
    })
"#;

/// The scope the rows run in. Every link's own target text is 5 bytes long,
/// while the files the inside and outside links name hold 7, so a link
/// reported as itself has size 5 and a followed link does not.
///
/// Dropping it restores permissions first, so the directory can be removed.
struct Scope {
    dir: tempfile::TempDir,
}

impl Scope {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let scope = Scope { dir };
        let root = scope.root();
        std::fs::create_dir(&root).unwrap();
        std::fs::write(root.join("plain"), b"seven77").unwrap();
        std::fs::write(scope.dir.path().join("o7"), b"seven77").unwrap();
        std::fs::create_dir(root.join("inner")).unwrap();
        std::fs::write(root.join("inner/f"), b"hello").unwrap();
        for name in ["five", "sealed"] {
            std::fs::write(root.join(name), b"hello").unwrap();
        }
        std::fs::create_dir(root.join("sealed-dir")).unwrap();
        let made = Command::new("mkfifo")
            .arg(root.join("fifo"))
            .status()
            .unwrap();
        assert!(made.success(), "mkfifo");
        for (target, link) in [
            ("plain", "link-in"),
            ("../o7", "link-out"),
            ("gone5", "link-dangling"),
            ("inner", "link-dir"),
        ] {
            symlink(target, root.join(link)).unwrap();
        }
        scope.set_modes(0o000);
        // Without this a run as root would pass the sealed rows on any open.
        for sealed in ["sealed", "sealed-dir"] {
            assert_eq!(
                std::fs::File::open(root.join(sealed))
                    .map(drop)
                    .map_err(|error| error.kind()),
                Err(std::io::ErrorKind::PermissionDenied),
                "precondition: a plain read open of the mode-000 `{sealed}` is refused"
            );
        }
        scope
    }

    fn root(&self) -> PathBuf {
        self.dir.path().join("root")
    }

    fn set_modes(&self, mode: u32) {
        for name in ["sealed", "sealed-dir"] {
            let path = self.root().join(name);
            let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode));
        }
    }
}

impl Drop for Scope {
    fn drop(&mut self) {
        self.set_modes(0o700);
    }
}

/// Runs `command` in `root` and returns its stdout, or what went wrong.
fn answer(mut command: Command, root: &Path, limit: Duration) -> String {
    let mut child = command
        .current_dir(root)
        .env_remove("RUST_MIN_STACK")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn a row");
    let started = Instant::now();
    // A row prints a few bytes, so neither pipe can fill before it exits.
    while child.try_wait().unwrap().is_none() {
        if started.elapsed() > limit {
            let _ = child.kill();
            let _ = child.wait();
            return format!("no answer in {limit:?}");
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    let output = child.wait_with_output().unwrap();
    if output.status.success() {
        String::from_utf8_lossy(&output.stdout).into_owned()
    } else {
        format!(
            "{}: {}",
            output.status,
            String::from_utf8_lossy(&output.stderr)
        )
    }
}

/// Checks and builds the program made of `imports` and `parts`, then runs it
/// on each row's path in both lanes and asserts each row's answer. All rows
/// run before the assertion, so a failure names every wrong one.
fn both_lanes(name: &str, imports: &str, parts: &[&str], rows: &[(&str, &str)]) {
    let ken = env!("CARGO_BIN_EXE_ken");
    // Inside the checkout, so the program resolves the catalog.
    let build = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    let source = build.path().join(format!("{name}.ken"));
    std::fs::write(&source, [IMPORTS, imports, &parts.concat(), MAIN].concat()).unwrap();
    let profile = build.path().join("profile.json");
    std::fs::write(&profile, RESOURCE_PROFILE).unwrap();
    let built = Command::new(ken)
        .arg("native-build")
        .args([&source, &build.path().join("native"), &profile])
        .output()
        .unwrap();
    assert!(
        built.status.success(),
        "{name}: {}",
        String::from_utf8_lossy(&built.stderr)
    );
    let artifact = PathBuf::from(String::from_utf8(built.stdout).unwrap().trim());

    let scope = Scope::new();
    let root = scope.root();
    let jobs: Vec<_> = rows
        .iter()
        .flat_map(|&(path, expected)| [("interpreted", path, expected), ("native", path, expected)])
        .collect();
    let next = AtomicUsize::new(0);
    let wrong = Mutex::new(Vec::new());
    std::thread::scope(|threads| {
        for _ in 0..3 {
            threads.spawn(|| {
                while let Some(&(lane, path, expected)) =
                    jobs.get(next.fetch_add(1, Ordering::Relaxed))
                {
                    let (command, limit) = if lane == "native" {
                        let mut command = Command::new(&artifact);
                        command.arg(path);
                        (command, NATIVE)
                    } else {
                        let mut command = Command::new(ken);
                        command.arg("run").arg(&source).arg("--").arg(path);
                        (command, INTERPRETED)
                    };
                    let found = answer(command, &root, limit);
                    if found != expected {
                        wrong
                            .lock()
                            .unwrap()
                            .push(format!("{lane} {path}: {found}, not {expected}"));
                    }
                }
            });
        }
    });
    let mut wrong = wrong.into_inner().unwrap();
    wrong.sort();
    assert!(wrong.is_empty(), "{name}, wrong rows: {wrong:#?}");
}

/// Promise class: durable invariant (ADR 0017 §3b step 4; spec 38, the
/// `statx` paragraph).
///
/// MEASURED: in both lanes, one Ken program's printed kind and size, or
/// error, for each row's entry. CLAIMED: `file_metadata` needs no permission
/// on the entry, does not wait for a FIFO's writer, reports a final symlink
/// as itself, and still refuses to go through one. THE GAP: the program sees
/// `CapabilityDenied`, not which denial; the `ken-verify` policy scenario and
/// the lane unit rows pin `SymlinkDenied`.
#[test]
fn file_metadata_describes_an_entry_without_reading_it() {
    both_lanes(
        "file_metadata",
        "import Capability.Filesystem.Authority (file_metadata)\n",
        &[ANSWERS, DESCRIPTIONS, FILE_METADATA],
        &[
            ("five", "KFile 5"),
            ("plain", "KFile other"),
            ("absent", "NotFound"),
            ("fifo", "KFifo"),
            ("fifo/", "NotDirectory"),
            ("sealed", "KFile 5"),
            ("sealed-dir", "KDirectory"),
            ("sealed-dir/", "KDirectory"),
            ("link-in", "KSymlink 5"),
            ("link-out", "KSymlink 5"),
            ("link-dangling", "KSymlink 5"),
            ("link-dir", "KSymlink 5"),
            // These two spellings ask for the directory the link names.
            ("link-dir/", "CapabilityDenied"),
            ("link-dir/.", "CapabilityDenied"),
            // The link is not the final component.
            ("link-dir/f", "CapabilityDenied"),
            ("inner/f", "KFile 5"),
        ],
    );
}

/// Promise class: durable invariant, as `file_metadata` above.
///
/// MEASURED: the same answers through `withResource` in `ResourceMetadata`
/// mode and `resourceMetadata`. CLAIMED: an open for metadata takes the same
/// open and the same link rule. THE GAP: what else the handle permits is the
/// dispatcher's right check, which is not exercised here.
#[test]
fn an_open_for_metadata_describes_an_entry_without_reading_it() {
    both_lanes(
        "resource_metadata",
        "import Capability.System.Resource (ResourceBodyErr, ResourceBodyOk, \
         ResourceBodyResult, ResourceBracketBodyAndReleaseError, \
         ResourceBracketBodyError, ResourceBracketOk, ResourceBracketReleaseError, \
         ResourceBracketResult, resourceMetadata, withResource)\n",
        &[ANSWERS, DESCRIPTIONS, RESOURCE_METADATA],
        &[
            ("five", "KFile 5"),
            ("fifo", "KFifo"),
            ("sealed", "KFile 5"),
            ("sealed-dir/", "KDirectory"),
            (".", "KDirectory"),
            ("link-in", "KSymlink 5"),
            ("link-dangling", "KSymlink 5"),
            ("link-dir/", "CapabilityDenied"),
            ("link-dir/f", "CapabilityDenied"),
        ],
    );
}

/// Promise class: durable invariant. The controls: only describing an entry
/// accepts a final symlink.
///
/// MEASURED: `read_bytes` and `change_mode` on a link to a readable file in
/// the scope are refused in both lanes, and succeed on that file's sibling.
/// CLAIMED: the leaf rule is lifted for metadata alone. THE GAP: the other
/// operations' leaf refusals are pinned by their own tests, not here.
#[test]
fn operations_that_use_an_entry_still_refuse_a_final_symlink() {
    let rows = [("five", "done"), ("link-in", "CapabilityDenied")];
    std::thread::scope(|threads| {
        for (name, import, body) in [
            ("read_bytes", "read_bytes", READ_BYTES),
            ("change_mode", "change_mode", CHANGE_MODE),
        ] {
            let imports = format!("import Capability.Filesystem.Authority ({import})\n");
            threads.spawn(move || both_lanes(name, &imports, &[ANSWERS, body], &rows));
        }
    });
}
