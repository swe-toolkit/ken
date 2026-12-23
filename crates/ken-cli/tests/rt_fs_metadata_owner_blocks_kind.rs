//! RT-FS-METADATA-OWNER-BLOCKS-KIND AC-1: a Ken program reads an entry's
//! owner, group, allocated blocks, preferred I/O size, kind and device-node
//! numbers through `Data.Filesystem.Metadata`. GNU `stat` is the oracle. Every
//! row runs as `ken run` and as a native artifact.
#![cfg(target_os = "linux")]

use std::io::{Seek, SeekFrom, Write};
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::os::unix::fs::{symlink, FileExt};
use std::os::unix::net::UnixListener;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const RESOURCE_PROFILE: &str = r#"{"runtime":{"invocation_epochs":18446744073709551615},"call_events":{"event_generations":18446744073709551615,"live_pending_slots":256},"invocation":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536},"persistent":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536}}"#;

/// The root is `/`, so one program reaches `/dev/null` and the scratch
/// directory. Operands are absolute paths without their leading slash.
const COMMON: &str = r#"
fn kind_text (kind : FileKind) : Bytes =
  match kind {
    FileKind.KFile |-> bytes_encode "KFile";
    FileKind.KDirectory |-> bytes_encode "KDirectory";
    FileKind.KSymlink |-> bytes_encode "KSymlink";
    FileKind.KOther |-> bytes_encode "KOther";
    FileKind.KFifo |-> bytes_encode "KFifo";
    FileKind.KSocket |-> bytes_encode "KSocket";
    FileKind.KBlockDevice |-> bytes_encode "KBlockDevice";
    FileKind.KCharDevice |-> bytes_encode "KCharDevice"
  }

proc say (text : Bytes) : HostIO APartial ExitCode visits [Console] =
  host_bind APartial (Result IOError Unit) ExitCode
    (host_console APartial (Result IOError Unit) (write ConsoleStream.Stdout text))
    (\_. host_pure APartial ExitCode ExitCode.Success)

proc main (input : ProcessInput) (caps : ProgramCaps APartial)
  : HostIO APartial ExitCode visits [FS, Console] =
  match caps {
    ProgramCaps.MkProgramCaps cap |->
      match input {
        MkProcessInput argv _ _ |->
          match argv {
            Nil |-> say (bytes_encode "usage");
            Cons path _ |-> perform cap path
          }
      }
  }
"#;

const DESCRIBE: &str = r#"program capabilities FS APartial "/"
import Capability.Console.Text (write)
import Capability.Filesystem.Authority (file_metadata)
import Capability.Process.Exit (host_bind, host_console, host_fs, host_pure)
import Capability.System.Resource (ResourceBodyErr, ResourceBodyOk, ResourceBodyResult, ResourceBracketBodyAndReleaseError, ResourceBracketBodyError, ResourceBracketOk, ResourceBracketReleaseError, ResourceBracketResult, resourceMetadata, withResource)
import Data.Filesystem.Metadata (metadata_block_size, metadata_blocks, metadata_group, metadata_kind, metadata_owner, metadata_special_major, metadata_special_minor)

fn digit (value : Int) : Bytes =
    match eq_int value (0 : Int) { True |-> bytes_encode "0"; False |->
    match eq_int value (1 : Int) { True |-> bytes_encode "1"; False |->
    match eq_int value (2 : Int) { True |-> bytes_encode "2"; False |->
    match eq_int value (3 : Int) { True |-> bytes_encode "3"; False |->
    match eq_int value (4 : Int) { True |-> bytes_encode "4"; False |->
    match eq_int value (5 : Int) { True |-> bytes_encode "5"; False |->
    match eq_int value (6 : Int) { True |-> bytes_encode "6"; False |->
    match eq_int value (7 : Int) { True |-> bytes_encode "7"; False |->
    match eq_int value (8 : Int) { True |-> bytes_encode "8"; False |->
    bytes_encode "9" } } } } } } } } }

fn digits (places : Nat) (value : Int) : Bytes =
  match places {
    Zero |-> bytes_encode "?";
    Suc more |->
      match leq_int value (9 : Int) {
        True |-> digit value;
        False |->
          bytes_concat (digits more (div_int value (10 : Int)))
            (digit (mod_int value (10 : Int)))
      }
  }

fn number (value : Int) : Bytes =
  digits (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc Zero)))))))))))) value

fn optional (value : Option Int) : Bytes =
  match value { None |-> bytes_encode "-"; Some present |-> number present }

fn spaced (first : Bytes) (rest : Bytes) : Bytes =
  bytes_concat first (bytes_concat (bytes_encode " ") rest)

fn describe (metadata : FileMetadata) : Bytes =
  spaced (optional (metadata_owner metadata))
    (spaced (optional (metadata_group metadata))
      (spaced (optional (metadata_blocks metadata))
        (spaced (number (metadata_block_size metadata))
          (spaced (kind_text (metadata_kind metadata))
            (spaced (optional (metadata_special_major metadata))
              (optional (metadata_special_minor metadata)))))))

proc held (resource : Resource ResourceKind.FsHandle)
  : HostIO APartial (ResourceBodyResult ResourceError FileMetadata) visits [FS] =
  host_bind APartial (Result ResourceError FileMetadata)
    (ResourceBodyResult ResourceError FileMetadata)
    (resourceMetadata APartial resource)
    (\answer. match answer {
      Err error |-> host_pure APartial (ResourceBodyResult ResourceError FileMetadata)
        (ResourceBodyErr ResourceError FileMetadata error);
      Ok metadata |-> host_pure APartial (ResourceBodyResult ResourceError FileMetadata)
        (ResourceBodyOk ResourceError FileMetadata metadata)
    })

fn handle_text
  (outcome : Result FileError (ResourceBracketResult ResourceError FileMetadata)) : Bytes =
  match outcome {
    Err _ |-> bytes_encode "open error";
    Ok bracket |-> match bracket {
      ResourceBracketOk metadata |-> describe metadata;
      ResourceBracketBodyError _ |-> bytes_encode "body error";
      ResourceBracketReleaseError _ |-> bytes_encode "release error";
      ResourceBracketBodyAndReleaseError _ _ |-> bytes_encode "body and release errors"
    }
  }

fn path_text (answer : Result FileError FileMetadata) : Bytes =
  match answer { Err _ |-> bytes_encode "error"; Ok metadata |-> describe metadata }

proc perform (cap : Cap APartial) (path : Bytes)
  : HostIO APartial ExitCode visits [FS, Console] =
  host_bind APartial (Result FileError FileMetadata) ExitCode
    (host_fs APartial (Result FileError FileMetadata) (file_metadata APartial cap path))
    (\by_path.
      host_bind APartial (Result FileError (ResourceBracketResult ResourceError FileMetadata))
        ExitCode
        (withResource APartial ResourceError FileMetadata cap path
          ResourceOpenMode.ResourceMetadata held)
        (\by_handle. say
          (bytes_concat (path_text by_path)
            (bytes_concat (bytes_encode "\n") (handle_text by_handle)))))
"#;

const LIST: &str = r#"program capabilities FS APartial "/"
import Capability.Console.Text (write)
import Capability.Filesystem.Authority (withDirectory)
import Capability.Process.Exit (host_bind, host_console, host_fs, host_pure)
import Capability.System.IO (readDirectoryBatch)
import Capability.System.Resource (ResourceBodyErr, ResourceBodyOk, ResourceBodyResult, ResourceBracketBodyAndReleaseError, ResourceBracketBodyError, ResourceBracketOk, ResourceBracketReleaseError, ResourceBracketResult)

fn listed (entries : List DirEntry) : Bytes =
  match entries {
    Nil |-> bytes_encode "";
    Cons entry rest |-> match entry {
      DirEntry.MkDirEntry name kind |->
        bytes_concat name
          (bytes_concat (bytes_encode " ")
            (bytes_concat (kind_text kind)
              (bytes_concat (bytes_encode "\n") (listed rest))))
    }
  }

proc put_then
  (text : Bytes) (next : HostIO APartial (ResourceBodyResult Unit Unit))
  : HostIO APartial (ResourceBodyResult Unit Unit) visits [FS, Console] =
  host_bind APartial (Result IOError Unit) (ResourceBodyResult Unit Unit)
    (host_console APartial (Result IOError Unit) (write ConsoleStream.Stdout text))
    (\_. next)

const finished : HostIO APartial (ResourceBodyResult Unit Unit) =
  host_pure APartial (ResourceBodyResult Unit Unit) (ResourceBodyOk Unit Unit MkUnit)

proc batches (dir : DirectoryHandle) (calls : Nat)
  : HostIO APartial (ResourceBodyResult Unit Unit) visits [FS, Console] =
  match calls {
    Zero |-> put_then (bytes_encode "too many batches") finished;
    Suc more |->
      host_bind APartial (Result ResourceError DirectoryProgress) (ResourceBodyResult Unit Unit)
        (readDirectoryBatch APartial dir)
        (\answer. match answer {
          Err _ |-> put_then (bytes_encode "read error") finished;
          Ok progress |-> match progress {
            DirectoryProgress.DirectoryEntries entries |->
              put_then (listed entries) (batches dir more);
            DirectoryProgress.DirectoryEnd |-> finished
          }
        })
  }

fn outcome_text (outcome : Result FileError (ResourceBracketResult Unit Unit)) : Bytes =
  match outcome {
    Err _ |-> bytes_encode "open error";
    Ok bracket |-> match bracket {
      ResourceBracketOk _ |-> bytes_encode "";
      ResourceBracketBodyError _ |-> bytes_encode "body error";
      ResourceBracketReleaseError _ |-> bytes_encode "release error";
      ResourceBracketBodyAndReleaseError _ _ |-> bytes_encode "body and release errors"
    }
  }

proc perform (cap : Cap APartial) (path : Bytes)
  : HostIO APartial ExitCode visits [FS, Console] =
  host_bind APartial (Result FileError (ResourceBracketResult Unit Unit)) ExitCode
    (withDirectory APartial Unit Unit cap path (\dir. batches dir (Suc (Suc (Suc Zero)))))
    (\outcome. say (outcome_text outcome))
"#;

/// Uses the size as an offset into ten digits.
const SLICE: &str = r#"program capabilities FS APartial "/"
import Capability.Console.Text (write)
import Capability.Filesystem.Authority (file_metadata)
import Capability.Process.Exit (host_bind, host_console, host_fs, host_pure)
import Data.Filesystem.Metadata (metadata_size)

fn digit (value : Int) : Bytes =
  match bytes_slice (bytes_encode "0123456789") value (1 : Int) {
    None |-> bytes_encode "outside";
    Some one |-> one
  }

proc perform (cap : Cap APartial) (path : Bytes)
  : HostIO APartial ExitCode visits [FS, Console] =
  host_bind APartial (Result FileError FileMetadata) ExitCode
    (host_fs APartial (Result FileError FileMetadata) (file_metadata APartial cap path))
    (\answer. match answer {
      Err _ |-> say (bytes_encode "error");
      Ok metadata |-> say (digit (metadata_size metadata))
    })
"#;

/// Writes a program inside the checkout, so that it resolves the catalog.
fn write_program(name: &str, own: &str) -> (tempfile::TempDir, PathBuf) {
    let build = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    let source = build.path().join(format!("{name}.ken"));
    std::fs::write(&source, [own, COMMON].concat()).unwrap();
    (build, source)
}

/// What `command` prints, run on the absolute `path` without its slash.
fn answer(mut command: Command, path: &Path) -> String {
    let output = command
        .arg(path.strip_prefix("/").unwrap())
        .env_remove("RUST_MIN_STACK")
        .stdin(Stdio::null())
        .output()
        .unwrap();
    let failure = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{command:?}: {failure}");
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn interpreted(source: &Path) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_ken"));
    command.arg("run").arg(source).arg("--");
    command
}

/// One program, checked and built, that both lanes run on one operand.
struct Program {
    _build: tempfile::TempDir,
    source: PathBuf,
    artifact: PathBuf,
}

impl Program {
    fn build(name: &str, own: &str) -> Self {
        let (build, source) = write_program(name, own);
        let profile = build.path().join("profile.json");
        std::fs::write(&profile, RESOURCE_PROFILE).unwrap();
        let built = Command::new(env!("CARGO_BIN_EXE_ken"))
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
        Program {
            _build: build,
            source,
            artifact,
        }
    }

    /// What each lane prints for the absolute `path`.
    fn answers(&self, path: &Path) -> [(&'static str, String); 2] {
        [
            ("interpreted", answer(interpreted(&self.source), path)),
            ("native", answer(Command::new(&self.artifact), path)),
        ]
    }
}

/// A canonical scratch directory with one entry of every kind that a user
/// without privileges can create.
fn entries() -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    let mut hole = std::fs::File::create(root.join("hole")).unwrap();
    hole.seek(SeekFrom::Start(1 << 20)).unwrap();
    hole.write_all(b"x").unwrap();
    // Some filesystems allocate blocks only when they write the data back.
    hole.sync_all().unwrap();
    std::fs::create_dir(root.join("directory")).unwrap();
    symlink("nothing", root.join("link")).unwrap();
    let fifo = root.join("fifo");
    let made = Command::new("mkfifo").arg(&fifo).status().unwrap();
    assert!(made.success(), "mkfifo");
    // The entry outlives its listener.
    drop(UnixListener::bind(root.join("socket")).unwrap());
    (dir, root)
}

/// GNU `stat`'s description of the entry itself, in the program's form.
fn stat_line(path: &Path) -> String {
    let output = Command::new("stat")
        .env("LC_ALL", "C")
        .args(["-c", "%u %g %b %o|%F|%t %T"])
        .arg(path)
        .output()
        .unwrap();
    assert!(output.status.success(), "stat {path:?}");
    let text = String::from_utf8(output.stdout).unwrap();
    let [numbers, kind, device] = text.trim_end().split('|').collect::<Vec<_>>()[..] else {
        panic!("stat printed {text:?}");
    };
    let kind = match kind {
        "regular file" | "regular empty file" => "KFile",
        "directory" => "KDirectory",
        "symbolic link" => "KSymlink",
        "fifo" => "KFifo",
        "socket" => "KSocket",
        "block special file" => "KBlockDevice",
        "character special file" => "KCharDevice",
        other => panic!("stat kind {other:?}"),
    };
    let device = if matches!(kind, "KBlockDevice" | "KCharDevice") {
        // `stat` prints these two in hexadecimal.
        let parts = device.split(' ');
        let decimal = parts.map(|part| u64::from_str_radix(part, 16).unwrap().to_string());
        decimal.collect::<Vec<_>>().join(" ")
    } else {
        "- -".to_owned()
    };
    format!("{numbers} {kind} {device}")
}

/// Promise class: durable invariant (ADR 0017 §3b step 4; spec 38 §1.12,
/// fields 2 and 12 to 17).
///
/// MEASURED: for one entry of each kind and for `/dev/null`, both operations
/// in both lanes print what GNU `stat` prints. CLAIMED: each field reaches the
/// program from its own `statx` slot. THE GAP: the user's two ids may be
/// equal, and no block device or absent field occurs here; the `ken-host`
/// rows on a scripted reply and the reply-record rows cover those.
#[test]
fn metadata_describes_every_kind_as_stat_does() {
    let program = Program::build("describe", DESCRIBE);
    let (_dir, root) = entries();
    let mut paths: Vec<_> = ["hole", "directory", "link", "fifo", "socket"]
        .map(|name| root.join(name))
        .to_vec();
    paths.push(PathBuf::from("/dev/null"));
    // Where this file exists, its user and group usually differ, which the
    // scratch entries' may not. Describing it needs no permission on it.
    paths.extend(Some(PathBuf::from("/etc/shadow")).filter(|path| path.symlink_metadata().is_ok()));

    let hole = std::fs::metadata(root.join("hole")).unwrap();
    let blocks = std::os::unix::fs::MetadataExt::blocks(&hole);
    assert!(
        blocks * 512 < hole.len(),
        "precondition: the hole leaves {blocks} blocks for {} bytes",
        hole.len()
    );
    assert!(stat_line(Path::new("/dev/null")).ends_with("KCharDevice 1 3"));

    let program = &program;
    let wrong: Vec<_> = std::thread::scope(|threads| {
        let rows: Vec<_> = paths
            .iter()
            .map(|path| threads.spawn(move || (path, stat_line(path), program.answers(path))))
            .collect();
        rows.into_iter()
            .map(|row| row.join().unwrap())
            .flat_map(|(path, line, answers)| {
                answers.map(|(lane, found)| (lane, path, found, format!("{line}\n{line}")))
            })
            .filter(|(_, _, found, expected)| found != expected)
            .collect()
    });
    assert!(wrong.is_empty(), "lane, path, found, expected: {wrong:#?}");
}

/// Promise class: durable invariant (spec 38 §1.12, field 2).
///
/// MEASURED: the names and kinds that a directory with one entry of each kind
/// gives until its end, in both lanes. CLAIMED: a batch reports the kinds that
/// `file_metadata` does. THE GAP: no user without privileges can create a
/// device node, and this filesystem reports every entry's type; the scripted
/// row below covers both.
#[test]
fn a_directory_batch_reports_every_kind() {
    let program = Program::build("list", LIST);
    let (_dir, root) = entries();
    for (lane, found) in program.answers(&root) {
        let mut lines: Vec<_> = found.lines().collect();
        lines.sort_unstable();
        assert_eq!(
            lines,
            [
                "directory KDirectory",
                "fifo KFifo",
                "hole KFile",
                "link KSymlink",
                "socket KSocket"
            ],
            "{lane}"
        );
    }
}

/// Makes this thread's `getdents64` calls, and those of every process it
/// starts, wait for an answer on the returned descriptor.
fn intercept_directory_reads() -> OwnedFd {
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
            libc::SYS_getdents64 as u32,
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

/// Answers the first read of `dir` with `reply` and later ones with the end of
/// the directory, and lets every other directory read proceed. Returns how
/// many reads of `dir` it answered, once no process is left to make one.
fn serve_directory_reads(listener: OwnedFd, dir: &Path, reply: &[u8]) -> usize {
    let receive = libc::_IOWR::<libc::seccomp_notif>(u32::from(b'!'), 0);
    let send = libc::_IOWR::<libc::seccomp_notif_resp>(u32::from(b'!'), 1);
    let mut answered = 0;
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
            return answered;
        }
        // SAFETY: the kernel requires a zeroed record and fills it.
        let mut call: libc::seccomp_notif = unsafe { std::mem::zeroed() };
        if unsafe { libc::ioctl(ready.fd, receive, &mut call) } != 0 {
            continue; // the caller died first
        }
        let mut response = libc::seccomp_notif_resp {
            id: call.id,
            val: 0,
            error: 0,
            flags: libc::SECCOMP_USER_NOTIF_FLAG_CONTINUE as u32,
        };
        let [descriptor, buffer, ..] = call.data.args;
        let process = PathBuf::from(format!("/proc/{}", call.pid));
        if std::fs::read_link(process.join(format!("fd/{descriptor}"))).is_ok_and(|at| at == dir) {
            response.flags = 0;
            if answered == 0 {
                let memory = std::fs::OpenOptions::new()
                    .write(true)
                    .open(process.join("mem"))
                    .unwrap();
                memory.write_all_at(reply, buffer).unwrap();
                response.val = reply.len() as i64;
            }
            answered += 1;
        }
        // SAFETY: `response` answers the call just received.
        unsafe { libc::ioctl(ready.fd, send, &mut response) };
    }
}

/// `linux_dirent64` records: inode, offset, record length, type, and the name
/// with its terminator, padded to 8 bytes.
fn directory_reply(entries: &[(&str, u8)]) -> Vec<u8> {
    let mut reply = Vec::new();
    for (index, (name, kind)) in entries.iter().enumerate() {
        let length = (19 + name.len() + 1).next_multiple_of(8);
        let start = reply.len();
        reply.extend_from_slice(&(index as u64 + 1).to_ne_bytes());
        reply.extend_from_slice(&(index as i64 + 1).to_ne_bytes());
        reply.extend_from_slice(&(length as u16).to_ne_bytes());
        reply.push(*kind);
        reply.extend_from_slice(name.as_bytes());
        reply.resize(start + length, 0);
    }
    reply
}

/// Promise class: durable invariant (spec 38 §1.12, field 2).
///
/// MEASURED: the public `DirEntry` values, in both lanes, for a directory
/// whose `getdents64` reply this test writes: one entry of each device type,
/// and three real entries whose type the reply leaves unknown. CLAIMED: a
/// batch reports a device node by its type, and finds a type that the
/// directory does not report. THE GAP: the two device entries exist only in
/// the reply; that `/dev/null` itself is a character device is the `stat` row.
#[test]
fn a_scripted_directory_batch_reports_devices_and_finds_unreported_types() {
    let program = Program::build("scripted", LIST);
    let (_dir, root) = entries();
    let reply = directory_reply(&[
        ("block", libc::DT_BLK),
        ("char", libc::DT_CHR),
        ("fifo", libc::DT_UNKNOWN),
        ("socket", libc::DT_UNKNOWN),
        ("directory", libc::DT_UNKNOWN),
    ]);
    let lanes = [
        ("interpreted", interpreted(&program.source)),
        ("native", Command::new(&program.artifact)),
    ];
    let outcomes = lanes.map(|(lane, command)| {
        let (found, answered) = std::thread::scope(|threads| {
            let (give, take) = std::sync::mpsc::channel();
            let root = &root;
            // The filter stays with this thread and the program it starts.
            let run = threads.spawn(move || {
                give.send(intercept_directory_reads()).unwrap();
                answer(command, root)
            });
            let answered = serve_directory_reads(take.recv().unwrap(), root, &reply);
            (run.join().unwrap(), answered)
        });
        (lane, found, answered)
    });
    let expected = "block KBlockDevice\nchar KCharDevice\nfifo KFifo\nsocket KSocket\n\
                    directory KDirectory\n";
    // Two reads: the one batch, then the end.
    assert_eq!(
        outcomes,
        ["interpreted", "native"].map(|lane| (lane, expected.to_owned(), 2))
    );
}

/// Promise class: durable invariant (spec 38 §1.12, field 1).
///
/// MEASURED: `ken run` slices ten digits at the size of a file of 5 bytes and
/// of one of 10. CLAIMED: a number in a metadata reply is an ordinary `Int`,
/// which `bytes_slice` accepts. THE GAP: the native build refuses a slice at
/// an offset it does not know at build time, so this row has one lane; the
/// rows above compute with the same numbers in both.
#[test]
fn a_size_serves_as_an_offset() {
    let (_build, source) = write_program("slice", SLICE);
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    for (length, expected) in [(5, "5"), (10, "outside")] {
        let path = root.join(length.to_string());
        std::fs::write(&path, vec![0; length]).unwrap();
        assert_eq!(answer(interpreted(&source), &path), expected);
    }
}
