//! RT-FS-WRITE-OPEN-LEAST-MODE AC-1 to AC-3: `append_file` is a real append,
//! and it and `write_file` need only the permissions the host needs for the
//! same act. One Ken program performs every row, as `ken run` and as a native
//! artifact, each in its own child process under a deadline, so a lane that
//! waits for a FIFO's reader fails its rows instead of hanging.
//!
//! RT-FS-WRITE-WITHOUT-SECOND-DESCRIPTOR: the same acts by a process at its
//! descriptor limit, through a second program, and on devices.
#![cfg(target_os = "linux")]

use std::fs::File;
use std::io::{Read, Write};
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::os::unix::fs::{symlink, OpenOptionsExt, PermissionsExt};
use std::os::unix::net::UnixListener;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

// Locally an interpreted run took a few seconds, checking included, and a
// native run a few milliseconds. The limit leaves room for a shared CI runner.
const LIMIT: Duration = Duration::from_secs(60);

const RESOURCE_PROFILE: &str = r#"{"runtime":{"invocation_epochs":18446744073709551615},"call_events":{"event_generations":18446744073709551615,"live_pending_slots":256},"invocation":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536},"persistent":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536}}"#;

/// Arguments are pairs of an operation and a path. The program performs each
/// with the contents `new` and prints one line for it. Each operation's name
/// has its own length.
const PROGRAM: &str = r#"program capabilities FS FullAccess
import Capability.Console.Text (write)
import Capability.Filesystem.Authority (append_file, write_file)
import Capability.Process.Exit (host_bind, host_console, host_fs, host_pure)

fn answer_text (answer : Result FileError Unit) : String =
  match answer {
    Ok _ |-> "done\n";
    Err (MkFileError _ _ cause) |->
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
          match eq_int code (29 : Int) { True |-> "ESPIPE\n"; False |-> "Other\n" }
      }
  }

const contents : Bytes = bytes_encode "new"

proc act (cap : Cap FullAccess) (operation : Bytes) (path : Bytes)
  : HostIO FullAccess (Result FileError Unit) visits [FS] =
  match eq_int (bytes_length operation) (bytes_length (bytes_encode "append")) {
    True |->
      host_fs FullAccess (Result FileError Unit) (append_file FullAccess cap path contents);
    False |-> match eq_int (bytes_length operation) (bytes_length (bytes_encode "new")) {
      True |-> host_fs FullAccess (Result FileError Unit)
        (write_file FullAccess cap path CreatePolicy.CreateNew contents);
      False |-> match eq_int (bytes_length operation) (bytes_length (bytes_encode "keep")) {
        True |-> host_fs FullAccess (Result FileError Unit)
          (write_file FullAccess cap path CreatePolicy.CreateOrKeep contents);
        False |-> host_fs FullAccess (Result FileError Unit)
          (write_file FullAccess cap path CreatePolicy.CreateOrTruncate contents)
      }
    }
  }

proc rows (cap : Cap FullAccess) (arguments : List Bytes)
  : HostIO FullAccess ExitCode visits [FS, Console] =
  match arguments {
    Nil |-> host_pure FullAccess ExitCode ExitCode.Success;
    Cons operation rest |-> match rest {
      Nil |-> host_pure FullAccess ExitCode ExitCode.Success;
      Cons path more |->
        host_bind FullAccess (Result FileError Unit) ExitCode (act cap operation path)
          (\answer. host_bind FullAccess (Result IOError Unit) ExitCode
            (host_console FullAccess (Result IOError Unit)
              (write ConsoleStream.Stdout (bytes_encode (answer_text answer))))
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

/// Holds one more read descriptor for each argument until the host refuses
/// one. Then, and again after each of the first three releases, it replaces a
/// file and appends to another with the contents `new`, and prints a line for
/// each. So the acts on names ending in 0, 1, 2 and 3 run with that many
/// descriptors free.
const AT_THE_LIMIT: &str = r#"program capabilities FS FullAccess
import Capability.Console.Text (write)
import Capability.Filesystem.Authority (append_file, write_file)
import Capability.Process.Exit (host_bind, host_console, host_fs, host_pure)
import Capability.System.Resource
  (ResourceBodyResult, ResourceBodyOk, ResourceBodyErr, ResourceBracketResult,
    ResourceBracketOk, ResourceBracketBodyError, ResourceBracketReleaseError,
    ResourceBracketBodyAndReleaseError, withResource)

const Levels : Type = List Bytes
const Body : Type = ResourceBodyResult Unit Levels
const Bracket : Type = Result FileError (ResourceBracketResult Unit Levels)

fn answer_text (answer : Result FileError Unit) : Bytes =
  match answer {
    Ok _ |-> bytes_encode "done\n";
    Err (MkFileError _ _ cause) |->
      match cause {
        IOError.Other code |->
          match eq_int code (24 : Int) {
            True |-> bytes_encode "EMFILE\n";
            False |-> match eq_int code (29 : Int) {
              True |-> bytes_encode "ESPIPE\n";
              False |-> bytes_encode "Other\n"
            }
          };
        IOError.InvalidInput |-> bytes_encode "InvalidInput\n";
        IOError.NotFound |-> bytes_encode "NotFound\n";
        IOError.PermissionDenied |-> bytes_encode "PermissionDenied\n";
        IOError.CapabilityDenied |-> bytes_encode "CapabilityDenied\n";
        IOError.BrokenPipe |-> bytes_encode "BrokenPipe\n";
        IOError.Interrupted |-> bytes_encode "Interrupted\n";
        IOError.AlreadyExists |-> bytes_encode "AlreadyExists\n";
        IOError.IsDirectory |-> bytes_encode "IsDirectory\n";
        IOError.NotDirectory |-> bytes_encode "NotDirectory\n";
        IOError.NotEmpty |-> bytes_encode "NotEmpty\n";
        IOError.Unsupported |-> bytes_encode "Unsupported\n";
        IOError.Revoked |-> bytes_encode "Revoked\n"
      }
  }

const contents : Bytes = bytes_encode "new"

proc say (answer : Result FileError Unit)
  : HostIO FullAccess (Result IOError Unit) visits [Console] =
  host_console FullAccess (Result IOError Unit) (write ConsoleStream.Stdout (answer_text answer))

proc replace (cap : Cap FullAccess) (path : Bytes)
  : HostIO FullAccess (Result IOError Unit) visits [FS, Console] =
  host_bind FullAccess (Result FileError Unit) (Result IOError Unit)
    (host_fs FullAccess (Result FileError Unit)
      (write_file FullAccess cap path CreatePolicy.CreateOrTruncate contents))
    (\answer. say answer)

proc extend (cap : Cap FullAccess) (path : Bytes)
  : HostIO FullAccess (Result IOError Unit) visits [FS, Console] =
  host_bind FullAccess (Result FileError Unit) (Result IOError Unit)
    (host_fs FullAccess (Result FileError Unit) (append_file FullAccess cap path contents))
    (\answer. say answer)

proc act (cap : Cap FullAccess) (levels : Levels) : HostIO FullAccess Body visits [FS, Console] =
  match levels {
    Nil |-> host_pure FullAccess Body (ResourceBodyOk Unit Levels (Nil Bytes));
    Cons level more |->
      host_bind FullAccess (Result IOError Unit) Body
        (replace cap (bytes_concat (bytes_encode "replaced-") level))
        (\_. host_bind FullAccess (Result IOError Unit) Body
          (extend cap (bytes_concat (bytes_encode "extended-") level))
          (\_. host_pure FullAccess Body (ResourceBodyOk Unit Levels more)))
  }

proc hold (cap : Cap FullAccess) (names : List Bytes) : HostIO FullAccess Body visits [FS, Console] =
  match names {
    Nil |-> host_pure FullAccess Body (ResourceBodyErr Unit Levels MkUnit);
    Cons name rest |->
      host_bind FullAccess Bracket Body
        (withResource FullAccess Unit Levels cap name ResourceOpenMode.ResourceRead
          (\_. hold cap rest))
        (\held. match held {
          Err _ |-> act cap (Cons Bytes (bytes_encode "0") (Cons Bytes (bytes_encode "1")
            (Cons Bytes (bytes_encode "2") (Cons Bytes (bytes_encode "3") (Nil Bytes)))));
          Ok outcome |-> match outcome {
            ResourceBracketOk levels |-> act cap levels;
            ResourceBracketBodyError _ |-> host_pure FullAccess Body (ResourceBodyErr Unit Levels MkUnit);
            ResourceBracketReleaseError _ |-> host_pure FullAccess Body (ResourceBodyErr Unit Levels MkUnit);
            ResourceBracketBodyAndReleaseError _ _ |-> host_pure FullAccess Body (ResourceBodyErr Unit Levels MkUnit)
          }
        })
  }

proc main (input : ProcessInput) (caps : ProgramCaps FullAccess)
  : HostIO FullAccess ExitCode visits [FS, Console] =
  match input { MkProcessInput argv _ _ |-> match caps { ProgramCaps.MkProgramCaps cap |->
    host_bind FullAccess Body ExitCode (hold cap argv)
      (\_. host_pure FullAccess ExitCode ExitCode.Success) } }
"#;

const OPERATIONS: [&str; 4] = ["append", "new", "keep", "truncate"];

/// A program, checked and built once for every test here that runs it.
struct Program {
    _build: tempfile::TempDir,
    source: PathBuf,
    artifact: PathBuf,
}

impl Program {
    fn build(text: &str) -> Self {
        // Inside the checkout, so the program resolves the catalog.
        let build = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
        let source = build.path().join("writes.ken");
        std::fs::write(&source, text).unwrap();
        let profile = build.path().join("profile.json");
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
        Program {
            _build: build,
            source,
            artifact,
        }
    }

    /// Each lane's command, to which a test adds its rows.
    fn lanes(&self) -> [(&'static str, Command); 2] {
        let mut interpreted = Command::new(env!("CARGO_BIN_EXE_ken"));
        interpreted.arg("run").arg(&self.source).arg("--");
        [
            ("interpreted", interpreted),
            ("native", Command::new(&self.artifact)),
        ]
    }
}

fn lanes() -> [(&'static str, Command); 2] {
    static BUILT: OnceLock<Program> = OnceLock::new();
    BUILT.get_or_init(|| Program::build(PROGRAM)).lanes()
}

/// Runs `command` in `directory` and returns the lines it prints, or what
/// went wrong.
fn answers(mut command: Command, directory: &Path) -> Vec<String> {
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
            return vec![format!("no answer in {LIMIT:?}")];
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    let output = child.wait_with_output().unwrap();
    let mut lines: Vec<_> = String::from_utf8_lossy(&output.stdout)
        .lines()
        .map(str::to_owned)
        .collect();
    if !output.status.success() {
        let failure = String::from_utf8_lossy(&output.stderr);
        lines.push(format!("{}: {failure}", output.status));
    }
    lines
}

fn set_mode(path: &Path, mode: u32) {
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode)).unwrap();
}

/// The contents of a file of any mode.
fn contents(path: &Path) -> String {
    set_mode(path, 0o600);
    std::fs::read_to_string(path).unwrap()
}

/// A directory for each operation, with the same entries in each. Every file
/// holds `before`, and its name is its mode.
fn entries() -> tempfile::TempDir {
    let scratch = tempfile::tempdir().unwrap();
    for operation in OPERATIONS {
        let root = scratch.path().join(operation);
        std::fs::create_dir(&root).unwrap();
        for (name, mode) in [("644", 0o644), ("400", 0o400), ("200", 0o200), ("000", 0)] {
            std::fs::write(root.join(name), "before").unwrap();
            set_mode(&root.join(name), mode);
        }
        // Without this a run as root would pass every row on any open.
        assert_eq!(
            std::fs::File::open(root.join("000"))
                .map(drop)
                .map_err(|error| error.kind()),
            Err(std::io::ErrorKind::PermissionDenied),
            "precondition: a plain read open of a mode 000 file is refused"
        );
        std::fs::create_dir(root.join("directory")).unwrap();
        std::fs::write(root.join("directory/file"), "before").unwrap();
        let made = Command::new("mkfifo").arg(root.join("fifo")).status();
        assert!(made.unwrap().success(), "mkfifo");
        // The entry outlives its listener.
        drop(UnixListener::bind(root.join("socket")).unwrap());
        for (target, link) in [
            ("644", "link"),
            ("missing", "dangling"),
            ("directory", "link-directory"),
        ] {
            symlink(target, root.join(link)).unwrap();
        }
    }
    scratch
}

/// Performs every operation on the entry each row names, in both lanes, and
/// compares the answers, which a row lists in the order of `OPERATIONS`.
/// Returns each lane's scratch directory for a look at the files.
fn check(rows: &[(&str, [&str; 4])]) -> Vec<(&'static str, tempfile::TempDir)> {
    let mut wrong = Vec::new();
    let mut after = Vec::new();
    for (lane, mut command) in lanes() {
        let mut expected = Vec::new();
        for (entry, answers) in rows {
            for (operation, answer) in OPERATIONS.iter().zip(answers) {
                let path = format!("{operation}/{entry}");
                command.args([operation, path.as_str()]);
                expected.push((path, (*answer).to_owned()));
            }
        }
        let scratch = entries();
        let mut found = answers(command, scratch.path()).into_iter();
        for (path, answer) in expected {
            let line = found.next().unwrap_or("nothing".to_owned());
            if line != answer {
                wrong.push(format!("{lane} {path}: {line}, not {answer}"));
            }
        }
        wrong.extend(found.map(|line| format!("{lane}: also {line}")));
        after.push((lane, scratch));
    }
    assert!(wrong.is_empty(), "wrong rows: {wrong:#?}");
    after
}

/// Promise class: durable invariant (ADR 0019 section 1).
///
/// MEASURED: in both lanes, what the append and each of the three policies
/// answer for a file of each mode, a missing file, a directory and a socket,
/// and every file's contents afterwards. CLAIMED: an append and a replacement
/// need write permission alone, and `CreateNew` and `CreateOrKeep` need none.
/// THE GAP: the user owns every file here, so no row has another user's file.
#[test]
fn each_operation_needs_only_the_permission_it_uses() {
    const DENIED: &str = "PermissionDenied";
    const EXISTS: &str = "AlreadyExists";
    const DIRECTORY: &str = "IsDirectory";
    // The host answers `ENXIO` to any open of a socket.
    let after = check(&[
        ("644", ["done", EXISTS, "done", "done"]),
        ("400", [DENIED, EXISTS, "done", DENIED]),
        ("200", ["done", EXISTS, "done", "done"]),
        ("000", [DENIED, EXISTS, "done", DENIED]),
        ("missing-before", ["done"; 4]),
        ("directory", [DIRECTORY, EXISTS, DIRECTORY, DIRECTORY]),
        ("socket", ["Other", EXISTS, "done", "Other"]),
    ]);
    for (lane, scratch) in after {
        for (name, expected) in [
            ("644", ["beforenew", "before", "before", "new"]),
            ("400", ["before"; 4]),
            ("200", ["beforenew", "before", "before", "new"]),
            ("000", ["before"; 4]),
            ("missing-before", ["new"; 4]),
        ] {
            let found =
                OPERATIONS.map(|operation| contents(&scratch.path().join(operation).join(name)));
            assert_eq!(found, expected, "{lane} {name}");
        }
    }
}

/// Promise class: durable invariant (ADR 0017 section 3b step 4).
///
/// MEASURED: in both lanes, the answers for a FIFO that nothing reads, under a
/// deadline. CLAIMED: no whole-file operation waits for a reader. THE GAP: a
/// FIFO that replaces a file between the check and the open can still make the
/// open wait.
#[test]
fn a_fifo_is_answered_without_waiting_for_a_reader() {
    check(&[("fifo", ["ESPIPE", "AlreadyExists", "done", "InvalidInput"])]);
}

/// Promise class: durable invariant (ADR 0017 section 3b step 4).
///
/// MEASURED: in both lanes, the answers for a link as the last component,
/// through a link, through a directory leaf and for the root, and that no
/// target changed or appeared. CLAIMED: the narrower opens keep the
/// confinement of the old ones, and a create-new, which acts on the entry
/// itself, finds a link already there. THE GAP: a link that replaces the entry
/// between the check and the open is left to `O_NOFOLLOW` and not raced.
#[test]
fn links_and_directory_leaves_are_refused_without_writing() {
    const REFUSED: &str = "CapabilityDenied";
    const LINK: [&str; 4] = [REFUSED, "AlreadyExists", REFUSED, REFUSED];
    const THROUGH: [&str; 4] = [REFUSED; 4];
    let after = check(&[
        ("link", LINK),
        ("dangling", LINK),
        ("link-directory", LINK),
        ("link-directory/", [REFUSED, "NotDirectory", REFUSED, REFUSED]),
        ("link-directory/file", THROUGH),
        ("644/", ["NotDirectory"; 4]),
        ("directory/", ["IsDirectory"; 4]),
        ("absent/", ["NotFound"; 4]),
        ("../644", THROUGH),
    ]);
    for (lane, scratch) in after {
        for operation in OPERATIONS {
            let root = scratch.path().join(operation);
            for file in ["644", "directory/file"] {
                assert_eq!(
                    contents(&root.join(file)),
                    "before",
                    "{lane} {operation} {file}"
                );
            }
            for absent in ["missing", "absent"] {
                let found = root.join(absent).symlink_metadata();
                assert!(found.is_err(), "{lane} {operation} made {absent}");
            }
        }
    }
}

/// Makes this thread's `write` calls, and those of every process it starts,
/// wait for an answer on the returned descriptor.
fn intercept_writes() -> OwnedFd {
    let code = |code: u32, k: u32, jf: u8| libc::sock_filter {
        code: code as u16,
        jt: 0,
        jf,
        k,
    };
    let mut filter = [
        // Offset 0 of `seccomp_data` is the system call's number.
        code(libc::BPF_LD | libc::BPF_W | libc::BPF_ABS, 0, 0),
        code(
            libc::BPF_JMP | libc::BPF_JEQ | libc::BPF_K,
            libc::SYS_write as u32,
            1,
        ),
        code(libc::BPF_RET | libc::BPF_K, libc::SECCOMP_RET_USER_NOTIF, 0),
        code(libc::BPF_RET | libc::BPF_K, libc::SECCOMP_RET_ALLOW, 0),
    ];
    let program = libc::sock_fprog {
        len: filter.len() as u16,
        filter: filter.as_mut_ptr(),
    };
    // SAFETY: `program` outlives the call, and a successful call returns a new
    // descriptor that nothing else owns.
    unsafe {
        assert_eq!(libc::prctl(libc::PR_SET_NO_NEW_PRIVS, 1, 0, 0, 0), 0);
        let listener = libc::syscall(
            libc::SYS_seccomp,
            libc::SECCOMP_SET_MODE_FILTER,
            libc::SECCOMP_FILTER_FLAG_NEW_LISTENER,
            &program,
        );
        assert!(
            listener >= 0,
            "seccomp: {}",
            std::io::Error::last_os_error()
        );
        OwnedFd::from_raw_fd(listener as i32)
    }
}

/// Lets every intercepted write proceed, and calls `before` ahead of each one
/// to `entry`. Returns how many those were, once no process is left to write.
fn watch_writes(listener: OwnedFd, entry: &Path, before: impl Fn()) -> usize {
    let receive = libc::_IOWR::<libc::seccomp_notif>(u32::from(b'!'), 0);
    let send = libc::_IOWR::<libc::seccomp_notif_resp>(u32::from(b'!'), 1);
    let mut writes = 0;
    loop {
        let mut ready = libc::pollfd {
            fd: listener.as_raw_fd(),
            events: libc::POLLIN,
            revents: 0,
        };
        // SAFETY: `ready` is one valid entry.
        unsafe { libc::poll(&mut ready, 1, -1) };
        if ready.revents & libc::POLLIN == 0 {
            if ready.revents == 0 {
                continue; // interrupted
            }
            return writes;
        }
        // SAFETY: the kernel requires a zeroed record and fills it.
        let mut call: libc::seccomp_notif = unsafe { std::mem::zeroed() };
        if unsafe { libc::ioctl(ready.fd, receive, &mut call) } != 0 {
            continue; // the caller died first
        }
        let descriptor = format!("/proc/{}/fd/{}", call.pid, call.data.args[0]);
        if std::fs::read_link(descriptor).is_ok_and(|at| at == entry) {
            before();
            writes += 1;
        }
        let mut response = libc::seccomp_notif_resp {
            id: call.id,
            val: 0,
            error: 0,
            flags: libc::SECCOMP_USER_NOTIF_FLAG_CONTINUE as u32,
        };
        // SAFETY: `response` answers the call just received.
        unsafe { libc::ioctl(ready.fd, send, &mut response) };
    }
}

/// Promise class: durable invariant (`examples/tee`: "a real append, so
/// another writer's lines survive").
///
/// MEASURED: in both lanes, the file after another writer appends while Ken's
/// own write, already issued, waits to run. CLAIMED: an append never lands on
/// octets that another process added after Ken opened the file. THE GAP: a
/// filesystem that does not honour `O_APPEND` between hosts is out of scope.
#[test]
fn an_append_keeps_what_another_writer_adds_after_the_open() {
    let outcomes = lanes().map(|(lane, mut command)| {
        let scratch = tempfile::tempdir().unwrap();
        let root = scratch.path().canonicalize().unwrap();
        let log = root.join("log");
        std::fs::write(&log, "before ").unwrap();
        command.args(["append", "log"]);
        let (printed, writes) = std::thread::scope(|threads| {
            let (give, take) = std::sync::mpsc::channel();
            // The filter stays with this thread and the program it starts.
            let run = threads.spawn(|| {
                let give = give;
                give.send(intercept_writes()).unwrap();
                answers(command, &root)
            });
            let writes = watch_writes(take.recv().unwrap(), &log, || {
                let mut other = std::fs::OpenOptions::new().append(true).open(&log).unwrap();
                other.write_all(b"other ").unwrap();
            });
            (run.join().unwrap(), writes)
        });
        (lane, printed, writes, contents(&log))
    });
    assert_eq!(
        outcomes,
        ["interpreted", "native"].map(|lane| {
            (
                lane,
                vec!["done".to_owned()],
                1,
                "before other new".to_owned(),
            )
        })
    );
}

/// Runs `AT_THE_LIMIT` in both lanes, on eight entries that `make` creates.
/// Returns each lane's lines, two for each number of free descriptors, and its
/// directory.
fn at_the_limit(make: impl Fn(&Path)) -> [(&'static str, Vec<String>, tempfile::TempDir); 2] {
    // Checking a program needs fewer than this at once.
    const DESCRIPTORS: libc::rlim_t = 32;
    static BUILT: OnceLock<Program> = OnceLock::new();
    let program = BUILT.get_or_init(|| Program::build(AT_THE_LIMIT));
    program.lanes().map(|(lane, mut command)| {
        let scratch = tempfile::tempdir().unwrap();
        std::fs::write(scratch.path().join("held"), "").unwrap();
        for free in 0..4 {
            make(&scratch.path().join(format!("replaced-{free}")));
            make(&scratch.path().join(format!("extended-{free}")));
        }
        command.args(vec!["held"; DESCRIPTORS as usize]);
        let limit = libc::rlimit {
            rlim_cur: DESCRIPTORS,
            rlim_max: DESCRIPTORS,
        };
        // SAFETY: the forked process alone gets the limit, through one
        // async-signal-safe call before exec.
        unsafe {
            command.pre_exec(move || {
                if libc::setrlimit(libc::RLIMIT_NOFILE, &limit) != 0 {
                    return Err(std::io::Error::last_os_error());
                }
                Ok(())
            });
        }
        (lane, answers(command, scratch.path()), scratch)
    })
}

/// Promise class: durable invariant.
///
/// MEASURED: in both lanes, with 0, 1, 2 and 3 descriptors free, the answer of
/// a replacement and of an append, and the file's contents afterwards.
/// CLAIMED: a write that fails for want of a descriptor has changed nothing.
/// THE GAP: a write can still fail after the open for another reason, such as
/// a full disk, and then the file is not whole.
#[test]
fn a_write_at_the_descriptor_limit_changes_the_whole_file_or_nothing() {
    let answered = [["EMFILE"; 2], ["done"; 2], ["done"; 2], ["done"; 2]].concat();
    let appended = "before new";
    let existing = [
        ["before ", "new", "new", "new"],
        ["before ", appended, appended, appended],
    ];
    let missing = [["absent", "new", "new", "new"]; 2];
    for (before, after) in [(Some("before "), existing), (None, missing)] {
        let ran = at_the_limit(|entry| {
            if let Some(before) = before {
                std::fs::write(entry, before).unwrap();
            }
        });
        for (lane, lines, scratch) in ran {
            let found = ["replaced", "extended"].map(|name| {
                [0, 1, 2, 3].map(|free| {
                    let entry = scratch.path().join(format!("{name}-{free}"));
                    if entry.exists() {
                        contents(&entry)
                    } else {
                        "absent".to_owned()
                    }
                })
            });
            // Together, so that a failure shows what became of each file.
            let expected = (answered.join(" "), after.map(|row| row.map(str::to_owned)));
            assert_eq!(
                (lines.join(" "), found),
                expected,
                "{lane}, {before:?} before"
            );
        }
    }
}

fn make_fifo(entry: &Path) {
    let made = Command::new("mkfifo").arg(entry).status();
    assert!(made.unwrap().success(), "mkfifo");
}

/// Promise class: durable invariant (ADR 0017 section 3b step 4).
///
/// MEASURED: in both lanes, the answers for a FIFO that nothing reads, with 0,
/// 1, 2 and 3 descriptors free, under a deadline. CLAIMED: the check for a FIFO
/// needs no descriptor beyond the one that the open would. THE GAP: as for a
/// FIFO with descriptors to spare.
#[test]
fn a_fifo_is_answered_at_the_descriptor_limit() {
    let kind = ["InvalidInput", "ESPIPE"];
    for (lane, lines, _) in at_the_limit(make_fifo) {
        assert_eq!(lines, [["EMFILE"; 2], kind, kind, kind].concat(), "{lane}");
    }
}

/// Makes this process's opens that only hold an entry which is no directory
/// fail with `EACCES`. A write makes two: the walk's, to see whether the last
/// component is a link, and the check for a FIFO. The walk does not answer with
/// such a refusal, so the check meets it too.
fn refuse_to_hold_an_entry() -> std::io::Result<()> {
    const HOLD: i32 = libc::O_PATH | libc::O_NOFOLLOW;
    let code = |code: u32, k: u32, jf: u8| libc::sock_filter {
        code: code as u16,
        jt: 0,
        jf,
        k,
    };
    let filter = [
        // Offset 0 of `seccomp_data` is the system call's number, and offset
        // 32 the low half of its third argument.
        code(libc::BPF_LD | libc::BPF_W | libc::BPF_ABS, 0, 0),
        code(
            libc::BPF_JMP | libc::BPF_JEQ | libc::BPF_K,
            libc::SYS_openat as u32,
            4,
        ),
        code(libc::BPF_LD | libc::BPF_W | libc::BPF_ABS, 32, 0),
        code(
            libc::BPF_ALU | libc::BPF_AND | libc::BPF_K,
            (HOLD | libc::O_DIRECTORY) as u32,
            0,
        ),
        code(libc::BPF_JMP | libc::BPF_JEQ | libc::BPF_K, HOLD as u32, 1),
        code(
            libc::BPF_RET | libc::BPF_K,
            libc::SECCOMP_RET_ERRNO | libc::EACCES as u32,
            0,
        ),
        code(libc::BPF_RET | libc::BPF_K, libc::SECCOMP_RET_ALLOW, 0),
    ];
    let program = libc::sock_fprog {
        len: filter.len() as u16,
        filter: filter.as_ptr().cast_mut(),
    };
    // SAFETY: `program` outlives the calls, which are async-signal-safe.
    let installed = unsafe {
        libc::prctl(libc::PR_SET_NO_NEW_PRIVS, 1, 0, 0, 0) == 0
            && libc::syscall(libc::SYS_seccomp, libc::SECCOMP_SET_MODE_FILTER, 0, &program) == 0
    };
    if installed {
        Ok(())
    } else {
        Err(std::io::Error::last_os_error())
    }
}

/// Promise class: durable invariant (ADR 0017 section 3b step 4).
///
/// MEASURED: in both lanes, the answers for a FIFO that nothing reads when the
/// check for one is refused and an open would not be, under a deadline.
/// CLAIMED: any error of the check but a missing entry is the answer. THE GAP:
/// one error stands for them all.
#[test]
fn a_refused_check_for_a_fifo_is_the_answer() {
    for (lane, mut command) in lanes() {
        let scratch = tempfile::tempdir().unwrap();
        make_fifo(&scratch.path().join("fifo"));
        command.args(["append", "fifo", "truncate", "fifo", "truncate", "missing"]);
        // SAFETY: the filter makes only async-signal-safe calls, and holds for
        // the forked process alone.
        unsafe { command.pre_exec(refuse_to_hold_an_entry) };
        assert_eq!(
            answers(command, scratch.path()),
            ["PermissionDenied"; 3],
            "{lane}"
        );
    }
}

/// A pseudo-terminal: what is written to its second end arrives at the first.
fn terminal() -> (File, File, PathBuf) {
    let mut name = [0; 64];
    // SAFETY: a successful `posix_openpt` returns a new descriptor that nothing
    // else owns, and `name` is as long as `ptsname_r` is told.
    let master = unsafe {
        let master = libc::posix_openpt(libc::O_RDWR | libc::O_NOCTTY | libc::O_CLOEXEC);
        assert!(master >= 0, "{}", std::io::Error::last_os_error());
        let master = OwnedFd::from_raw_fd(master);
        assert_eq!(libc::grantpt(master.as_raw_fd()), 0);
        assert_eq!(libc::unlockpt(master.as_raw_fd()), 0);
        let named = libc::ptsname_r(master.as_raw_fd(), name.as_mut_ptr(), name.len());
        assert_eq!(named, 0);
        master
    };
    let name: Vec<u8> = name.iter().map(|byte| *byte as u8).collect();
    let name = std::ffi::CStr::from_bytes_until_nul(&name).unwrap();
    let path = PathBuf::from(name.to_str().unwrap());
    let slave = std::fs::OpenOptions::new()
        .write(true)
        .custom_flags(libc::O_NOCTTY)
        .open(&path)
        .unwrap();
    (master.into(), slave, path)
}

/// Promise class: durable invariant.
///
/// MEASURED: in both lanes, the answers for replacing a terminal, `/dev/full`
/// and `/dev/null`, and what the terminal received. CLAIMED: only a regular
/// file is replaced, and nothing is written to anything else. THE GAP: a block
/// device needs rights that this test does not have.
#[test]
fn a_device_is_not_replaced() {
    for (lane, mut command) in lanes() {
        let (mut master, mut slave, path) = terminal();
        let path = path.strip_prefix("/dev").unwrap();
        command.arg("truncate").arg(path);
        command.args(["truncate", "full", "truncate", "null"]);
        let lines = answers(command, Path::new("/dev"));
        // Whatever the program wrote arrives ahead of this.
        slave.write_all(b"end").unwrap();
        let mut received = Vec::new();
        while !received.ends_with(b"end") {
            let mut bytes = [0; 64];
            let count = master.read(&mut bytes).unwrap();
            received.extend_from_slice(&bytes[..count]);
        }
        // Together, because `/dev/full` alone would hide the terminal's part.
        let received = String::from_utf8(received).unwrap();
        let expected = vec!["InvalidInput".to_owned(); 3];
        assert_eq!((received.as_str(), lines), ("end", expected), "{lane}");
    }
}
