//! RT-FS-OPEN-AN-EXISTING-FILE-TO-WRITE AC-1 to AC-3: `ResourceWriteExisting`
//! opens a file that is there and never creates one. One Ken program performs
//! every row, as `ken run` and as a native artifact, each in its own child
//! process under a deadline, so a lane that waits for a FIFO's reader fails its
//! rows instead of hanging.
#![cfg(target_os = "linux")]

use std::fs::File;
use std::os::unix::fs::{symlink, MetadataExt, OpenOptionsExt, PermissionsExt};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

#[path = "support/open_refusals.rs"]
mod open_refusals;

// Locally an interpreted run took a few seconds, checking included, and a native
// run a few milliseconds. The limit leaves room for a shared CI runner.
const LIMIT: Duration = Duration::from_secs(60);

const RESOURCE_PROFILE: &str = r#"{"runtime":{"invocation_epochs":18446744073709551615},"call_events":{"event_generations":18446744073709551615,"live_pending_slots":256},"invocation":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536},"persistent":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536}}"#;

/// Arguments are pairs of an operation and a path, and each pair prints a line.
/// `open` opens the file that is there, `cut` also sets its length to 3, and
/// `create` opens it with `CreateOrKeep`. Each name has its own length.
const PROGRAM: &str = r#"program capabilities FS FullAccess FollowWithinScope
import Capability.Console.Text (write)
import Capability.Process.Exit (host_bind, host_console, host_pure)
import Capability.System.IO (setLength)
import Capability.System.Resource
  (ResourceBodyOk, ResourceBodyResult, ResourceBracketBodyAndReleaseError,
   ResourceBracketBodyError, ResourceBracketOk, ResourceBracketReleaseError,
   ResourceBracketResult, withResource)

fn cause_text (cause : IOError) : String =
  match cause {
    IOError.NotFound |-> "NotFound\n";
    IOError.PermissionDenied |-> "PermissionDenied\n";
    IOError.CapabilityDenied |-> "CapabilityDenied\n";
    IOError.BrokenPipe |-> "BrokenPipe\n";
    IOError.Interrupted |-> "Interrupted\n";
    IOError.AlreadyExists |-> "AlreadyExists\n";
    IOError.InvalidInput |-> "InvalidInput\n";
    IOError.IsDirectory |-> "IsDirectory\n";
    IOError.NotDirectory |-> "NotDirectory\n";
    IOError.NotEmpty |-> "NotEmpty\n";
    IOError.Unsupported |-> "Unsupported\n";
    IOError.Revoked |-> "Revoked\n";
    IOError.Other code |->
      match eq_int code (6 : Int) {
        True |-> "ENXIO\n";
        False |-> match eq_int code (11 : Int) { True |-> "EAGAIN\n"; False |-> "Other\n" }
      }
  }

fn resource_text (error : ResourceError) : String =
  match error {
    ResourceError.ResourceHostIO cause |-> cause_text cause;
    ResourceError.RightNotHeld _ _ |-> "RightNotHeld\n";
    ResourceError.Closed |-> "Closed\n";
    ResourceError.MalformedResource |-> "MalformedResource\n";
    ResourceError.ReleaseFailed _ _ _ |-> "ReleaseFailed\n";
    ResourceError.ResourceKindMismatch _ _ |-> "ResourceKindMismatch\n";
    ResourceError.BufferLimit |-> "BufferLimit\n";
    ResourceError.AllocationFailed |-> "AllocationFailed\n";
    ResourceError.InvalidOffset |-> "InvalidOffset\n";
    ResourceError.InvalidBounds |-> "InvalidBounds\n";
    ResourceError.NoProgress |-> "NoProgress\n";
    ResourceError.MappingLimit |-> "MappingLimit\n"
  }

fn answer_text (outcome : Result FileError (ResourceBracketResult Unit String)) : String =
  match outcome {
    Err (MkFileError _ _ cause) |-> cause_text cause;
    Ok (ResourceBracketOk text) |-> text;
    Ok other |-> "bracket error\n"
  }

proc opened (file : Resource ResourceKind.FsHandle)
  : HostIO FullAccess (ResourceBodyResult Unit String) visits [FS] =
  host_pure FullAccess (ResourceBodyResult Unit String) (ResourceBodyOk Unit String "opened\n")

proc cut (file : Resource ResourceKind.FsHandle)
  : HostIO FullAccess (ResourceBodyResult Unit String) visits [FS] =
  host_bind FullAccess (Result ResourceError Unit) (ResourceBodyResult Unit String)
    (setLength FullAccess file (3 : Int))
    (\done. host_pure FullAccess (ResourceBodyResult Unit String)
      (ResourceBodyOk Unit String
        (match done { Ok _ |-> "cut\n"; Err error |-> resource_text error })))

proc act (cap : Cap FullAccess) (operation : Bytes) (path : Bytes)
  : HostIO FullAccess (Result FileError (ResourceBracketResult Unit String)) visits [FS] =
  match eq_int (bytes_length operation) (3 : Int) {
    True |-> withResource FullAccess Unit String cap path ResourceOpenMode.ResourceWriteExisting cut;
    False |-> match eq_int (bytes_length operation) (4 : Int) {
      True |->
        withResource FullAccess Unit String cap path ResourceOpenMode.ResourceWriteExisting opened;
      False |->
        withResource FullAccess Unit String cap path
          (ResourceOpenMode.ResourceWriteCreate CreatePolicy.CreateOrKeep) opened
    }
  }

proc rows (cap : Cap FullAccess) (arguments : List Bytes)
  : HostIO FullAccess ExitCode visits [FS, Console] =
  match arguments {
    Nil |-> host_pure FullAccess ExitCode ExitCode.Success;
    Cons operation rest |-> match rest {
      Nil |-> host_pure FullAccess ExitCode ExitCode.Success;
      Cons path more |->
        host_bind FullAccess (Result FileError (ResourceBracketResult Unit String)) ExitCode
          (act cap operation path)
          (\outcome. host_bind FullAccess (Result IOError Unit) ExitCode
            (host_console FullAccess (Result IOError Unit)
              (write ConsoleStream.Stdout (bytes_encode (answer_text outcome))))
            (\_. rows cap more))
    }
  }

proc main (input : ProcessInput) (caps : ProgramCaps FullAccess)
  : HostIO FullAccess ExitCode visits [FS, Console] =
  match caps {
    ProgramCaps.MkProgramCaps cap |->
      match input { MkProcessInput argv _ _ |-> rows cap argv }
  }
"#;

/// The program, checked and built once for every test here.
struct Program {
    _build: tempfile::TempDir,
    source: PathBuf,
    artifact: PathBuf,
}

fn build() -> Program {
    // Inside the checkout, so the program resolves the catalog.
    let build = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    let source = build.path().join("opens.ken");
    std::fs::write(&source, PROGRAM).unwrap();
    let profile = build.path().join("profile.json");
    std::fs::write(&profile, RESOURCE_PROFILE).unwrap();
    let built = Command::new(env!("CARGO_BIN_EXE_ken"))
        .arg("native-build")
        .args([&source, &build.path().join("native"), &profile])
        .output()
        .unwrap();
    let complaint = String::from_utf8_lossy(&built.stderr);
    assert!(built.status.success(), "{complaint}");
    Program {
        source,
        artifact: PathBuf::from(String::from_utf8(built.stdout).unwrap().trim()),
        _build: build,
    }
}

/// Each lane's command, to which a test adds its rows.
fn lanes() -> [(&'static str, Command); 2] {
    static BUILT: OnceLock<Program> = OnceLock::new();
    let program = BUILT.get_or_init(build);
    let mut interpreted = Command::new(env!("CARGO_BIN_EXE_ken"));
    interpreted.arg("run").arg(&program.source).arg("--");
    [
        ("interpreted", interpreted),
        ("native", Command::new(&program.artifact)),
    ]
}

/// Performs the rows, each `OPERATION PATH`, in `directory` and compares the line
/// that each prints.
fn check(lane: &str, mut command: Command, directory: &Path, rows: &[(&str, &str)]) {
    for (row, _) in rows {
        command.args(row.split(' '));
    }
    let mut child = command
        .current_dir(directory)
        .env_remove("RUST_MIN_STACK")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let started = Instant::now();
    // A run prints a few hundred bytes, so neither pipe can fill first.
    while child.try_wait().unwrap().is_none() {
        if started.elapsed() > LIMIT {
            let _ = child.kill();
            let _ = child.wait();
            panic!("{lane}: no answer in {LIMIT:?}");
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    let output = child.wait_with_output().unwrap();
    let stdout = String::from_utf8_lossy(&output.stdout);
    let answers: Vec<_> = stdout.lines().collect();
    let expected: Vec<_> = rows.iter().map(|(_, answer)| *answer).collect();
    let failure = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{lane}: {failure}");
    assert_eq!(answers, expected, "{lane}: {rows:?}");
}

/// Files that hold `before`, a directory, links and a FIFO. A file's name is its
/// mode.
fn entries() -> tempfile::TempDir {
    let scratch = tempfile::tempdir().unwrap();
    let root = scratch.path();
    std::fs::create_dir(root.join("directory")).unwrap();
    for (name, mode) in [("640", 0o640), ("400", 0o400), ("200", 0o200)] {
        std::fs::write(root.join(name), "before").unwrap();
        std::fs::set_permissions(root.join(name), PermissionsExt::from_mode(mode)).unwrap();
    }
    for (target, link) in [
        ("640", "link"),
        ("missing", "dangling"),
        ("directory", "link-directory"),
    ] {
        symlink(target, root.join(link)).unwrap();
    }
    let made = Command::new("mkfifo").arg(root.join("fifo")).status();
    assert!(made.unwrap().success(), "mkfifo");
    scratch
}

/// Every entry with its inode, owner, group, mode and size, in the order of the
/// names.
fn look(root: &Path) -> Vec<(String, u64, u32, u32, u32, u64)> {
    let mut found: Vec<_> = std::fs::read_dir(root)
        .unwrap()
        .map(|entry| {
            let entry = entry.unwrap();
            let about = entry.metadata().unwrap();
            let name = entry.file_name().into_string().unwrap();
            let (inode, mode, size) = (about.ino(), about.mode(), about.size());
            (name, inode, about.uid(), about.gid(), mode, size)
        })
        .collect();
    found.sort();
    found
}

/// AC-1 and AC-2. Promise class: durable invariant (spec 38 §1.3.1).
///
/// MEASURED: in both lanes, the answer of the open for a file of each mode, a
/// missing name, a directory, links, names with a slash at the end, the root and
/// a FIFO without a reader, under a deadline; and that no entry has appeared or
/// changed its inode, owner, mode or size. CLAIMED: the open never creates a file
/// and keeps the one that is there, needs write permission alone, and does not
/// wait. THE GAP: the user owns every file here; another user's file is measured
/// in the handoff.
#[test]
fn the_open_changes_nothing() {
    for (lane, command) in lanes() {
        let scratch = entries();
        // Without this a run as root would pass the row of mode 400 on any open.
        assert_eq!(
            File::options()
                .write(true)
                .open(scratch.path().join("400"))
                .map(drop)
                .map_err(|error| error.kind()),
            Err(std::io::ErrorKind::PermissionDenied),
            "precondition: a plain write open of a mode 400 file is refused"
        );
        let before = look(scratch.path());
        check(
            lane,
            command,
            scratch.path(),
            &[
                ("open 640", "opened"),
                ("open 200", "opened"),
                ("open 400", "PermissionDenied"),
                ("open link", "opened"),
                ("open missing", "NotFound"),
                ("open missing/", "NotFound"),
                ("open dangling", "NotFound"),
                ("open directory", "IsDirectory"),
                ("open directory/", "IsDirectory"),
                ("open link-directory", "IsDirectory"),
                ("open 640/", "NotDirectory"),
                ("open 640/missing", "NotDirectory"),
                ("open .", "InvalidInput"),
                ("open fifo", "ENXIO"),
                ("cut fifo", "ENXIO"),
            ],
        );
        assert_eq!(look(scratch.path()), before, "{lane}");
        let kept = std::fs::read_to_string(scratch.path().join("640")).unwrap();
        assert_eq!(kept, "before", "{lane}");
    }
}

/// AC-1 and AC-3. Promise class: durable invariant (spec 38 §1.3.1).
///
/// MEASURED: in both lanes, that a file is opened and cut to 3 octets, with the
/// same inode, owner and mode, while every `openat` with `O_CREAT` is refused.
/// The last row shows that the refusal is there. CLAIMED: the open does not ask to
/// create, so it succeeds in a folder where Linux refuses that. THE GAP: the
/// refusal is a filter on `openat` and not a real folder of
/// `fs.protected_regular`, which takes a second user.
#[test]
fn a_file_is_written_where_none_may_be_created() {
    for (lane, mut command) in lanes() {
        let scratch = entries();
        let mut expected = look(scratch.path());
        for (name, _, _, _, _, size) in &mut expected {
            if ["640", "200"].contains(&name.as_str()) {
                *size = 3;
            }
        }
        // SAFETY: the filter makes only async-signal-safe calls, and holds for
        // the forked process and those that it starts.
        unsafe { command.pre_exec(open_refusals::refuse_to_create) };
        check(
            lane,
            command,
            scratch.path(),
            &[
                ("cut link", "cut"),
                ("cut 200", "cut"),
                ("cut missing", "NotFound"),
                ("create 640", "PermissionDenied"),
            ],
        );
        assert_eq!(look(scratch.path()), expected, "{lane}");
        let kept = std::fs::read_to_string(scratch.path().join("640")).unwrap();
        assert_eq!(kept, "bef", "{lane}");
    }
}

/// AC-1. Promise class: durable invariant (spec 38 §1.3.1).
///
/// MEASURED: in both lanes, under a deadline, the answers for a FIFO that has a
/// reader and for a file on which another process holds a lease. CLAIMED: the
/// open does not wait for what the host would have to wait for. THE GAP: network
/// file systems have other reasons to wait.
#[test]
fn the_open_does_not_wait() {
    for (lane, command) in lanes() {
        let scratch = entries();
        let reader = File::options()
            .read(true)
            .custom_flags(libc::O_NONBLOCK)
            .open(scratch.path().join("fifo"))
            .unwrap();
        let lease = open_refusals::lease(&scratch.path().join("640"));
        check(
            lane,
            command,
            scratch.path(),
            &[
                ("open fifo", "opened"),
                ("cut fifo", "InvalidInput"),
                ("open 640", "EAGAIN"),
                ("cut 200", "cut"),
            ],
        );
        drop((reader, lease));
    }
}
