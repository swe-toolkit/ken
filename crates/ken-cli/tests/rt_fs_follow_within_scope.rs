//! RT-SYMLINK-LANE: a program whose FS declaration ends in
//! `FollowWithinScope` follows a symbolic link that stays beneath its root,
//! and one that does not ask is refused. Every row runs one Ken program as
//! `ken run` and as a native artifact, each in its own child process and its
//! own fresh tree.
//!
//! The entry outside the root is a FIFO that nobody writes to. Opening it for
//! reading never returns, so a row that answers has not read it.
#![cfg(target_os = "linux")]

use std::os::unix::fs::{symlink, PermissionsExt};
use std::os::unix::process::CommandExt;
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

const ASKS: &str = "program capabilities FS FullAccess FollowWithinScope\n";
const DOES_NOT_ASK: &str = "program capabilities FS FullAccess\n";

/// What every program shares: its imports, how it prints an answer, and the
/// `main` that runs its own `perform` on the first argument.
const SHARED: &str = r#"
import Capability.Console.Text (write)
import Capability.Process.Exit (host_bind, host_console, host_fs, host_pure)

fn other_text (loops : Bool) (too_long : Bool) (io : Bool) : String =
  match loops {
    True |-> "ELOOP";
    False |->
      match too_long {
        True |-> "ENAMETOOLONG";
        False |-> match io { True |-> "EIO"; False |-> "Other" }
      }
  }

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
    IOError.Other code |->
      other_text (eq_int code (40 : Int)) (eq_int code (36 : Int)) (eq_int code (5 : Int))
  }

fn error_text (error : FileError) : Bytes =
  match error { MkFileError _ _ cause |-> bytes_encode (cause_text cause) }

proc say (text : Bytes) : HostIO FullAccess ExitCode visits [Console] =
  host_bind FullAccess (Result IOError Unit) ExitCode
    (host_console FullAccess (Result IOError Unit) (write ConsoleStream.Stdout text))
    (\_. host_pure FullAccess ExitCode ExitCode.Success)

proc main (input : ProcessInput) (caps : ProgramCaps FullAccess)
  : HostIO FullAccess ExitCode visits [FS, Console] =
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

/// The program's text after its header and `SHARED`, for an operation that
/// answers `Result FileError reply`.
fn performing(import: &str, reply: &str, operation: &str, shown: &str) -> String {
    format!(
        r#"
import {import}

proc perform (cap : Cap FullAccess) (path : Bytes)
  : HostIO FullAccess ExitCode visits [FS, Console] =
  host_bind FullAccess (Result FileError {reply}) ExitCode
    ({operation})
    (\answer. match answer {{
      Err error |-> say (error_text error);
      Ok found |-> say ({shown})
    }})
"#
    )
}

fn on_fs(reply: &str, operation: &str) -> String {
    format!("host_fs FullAccess (Result FileError {reply}) ({operation})")
}

fn unit(name: &str, arguments: &str) -> String {
    performing(
        &format!("Capability.Filesystem.Authority ({name})"),
        "Unit",
        &on_fs("Unit", &format!("{name} FullAccess cap path {arguments}")),
        r#"bytes_encode "done""#,
    )
}

const KINDS: &str = r#"
fn kind_text (kind : FileKind) : Bytes =
  bytes_encode (match kind {
    FileKind.KFile |-> "KFile";
    FileKind.KDirectory |-> "KDirectory";
    FileKind.KSymlink |-> "KSymlink";
    FileKind.KOther |-> "KOther";
    FileKind.KFifo |-> "KFifo";
    FileKind.KSocket |-> "KSocket";
    FileKind.KBlockDevice |-> "KBlockDevice";
    FileKind.KCharDevice |-> "KCharDevice"
  })

fn metadata_text (metadata : FileMetadata) : Bytes =
  match metadata {
    FileMetadata.MkFileMetadata _ kind _ _ _ _ _ _ _ _ _ _ _ _ _ _ _ |-> kind_text kind
  }
"#;

const BRACKETS: &str = r#"
import Capability.System.Resource
  (ResourceBodyErr, ResourceBodyOk, ResourceBodyResult, ResourceBracketBodyAndReleaseError,
   ResourceBracketBodyError, ResourceBracketOk, ResourceBracketReleaseError,
   ResourceBracketResult, resourceMetadata, withResource)

fn bracket_text (outcome : ResourceBracketResult ResourceError Bytes) : Bytes =
  match outcome {
    ResourceBracketOk shown |-> shown;
    ResourceBracketBodyError _ |-> bytes_encode "body error";
    ResourceBracketReleaseError _ |-> bytes_encode "release error";
    ResourceBracketBodyAndReleaseError _ _ |-> bytes_encode "body and release errors"
  }
"#;

/// A tree with one name for each thing a link can mean. The root is `root`;
/// everything else in `dir` is outside the grant.
struct Tree {
    dir: tempfile::TempDir,
}

impl Tree {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("root");
        std::fs::create_dir_all(root.join("d/sub")).unwrap();
        std::fs::create_dir(root.join("sub")).unwrap();
        // `sub/g` is the wrong file that an early `..` would reach.
        for (name, text) in [("f", "f"), ("d/g", "inner"), ("sub/g", "wrong")] {
            std::fs::write(root.join(name), text).unwrap();
        }
        let outside = dir.path().join("outside");
        let made = Command::new("mkfifo").arg(&outside).status().unwrap();
        assert!(made.success(), "mkfifo");
        for (link, text) in [
            ("in_scope", "f"),
            ("dirlink", "d"),
            ("d/up", "sub/../g"),
            ("d/back", "sub/../../f"),
            ("d/sub/above", ".."),
            ("slash", "f/"),
            ("dot", "f/."),
            ("through-file", "f/../f"),
            ("through-gone", "gone/../f"),
            ("self", "."),
            ("dangling", "gone"),
            ("loop", "loop"),
            ("out", "../outside"),
            ("hop", "out"),
            ("absolute", outside.to_str().unwrap()),
            ("chain1", "f"),
        ] {
            symlink(text, root.join(link)).unwrap();
        }
        for n in 2..=41 {
            symlink(format!("chain{}", n - 1), root.join(format!("chain{n}"))).unwrap();
        }
        Self { dir }
    }

    fn root(&self) -> PathBuf {
        self.dir.path().join("root")
    }

    /// Every entry of the tree, outside included, by path.
    fn entries(&self) -> Vec<(String, String)> {
        fn visit(base: &Path, at: &Path, found: &mut Vec<(String, String)>) {
            for entry in std::fs::read_dir(at).unwrap() {
                let path = entry.unwrap().path();
                let data = std::fs::symlink_metadata(&path).unwrap();
                let mode = data.permissions().mode() & 0o7777;
                let shown = if data.is_symlink() {
                    format!("link {}", std::fs::read_link(&path).unwrap().display())
                } else if data.is_dir() {
                    visit(base, &path, found);
                    format!("directory {mode:o}")
                } else if data.is_file() {
                    format!("file {mode:o} {}", std::fs::read_to_string(&path).unwrap())
                } else {
                    format!("other {mode:o}")
                };
                let name = path.strip_prefix(base).unwrap().display().to_string();
                found.push((name, shown));
            }
        }
        let mut found = Vec::new();
        visit(self.dir.path(), self.dir.path(), &mut found);
        found.sort();
        found
    }
}

/// What a row leaves behind: the one entry that changed, or none. The new
/// entry's mode depends on the umask, so a file is compared by its text.
type Change = Option<(&'static str, &'static str)>;

/// One operand, the answer, and the change to the tree.
type Row = (&'static str, &'static str, Change);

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

const KEN: &str = env!("CARGO_BIN_EXE_ken");

/// One program, checked and built for both lanes.
struct Built {
    _directory: tempfile::TempDir,
    source: PathBuf,
    artifact: PathBuf,
}

impl Built {
    /// The program in `lane` on `path`, and how long it may take.
    fn command(&self, lane: &str, path: &str) -> (Command, Duration) {
        if lane == "native" {
            let mut command = Command::new(&self.artifact);
            command.arg(path);
            (command, NATIVE)
        } else {
            let mut command = Command::new(KEN);
            command.arg("run").arg(&self.source).arg("--").arg(path);
            (command, INTERPRETED)
        }
    }
}

/// Checks and builds `header`, `SHARED` and `program`.
fn build(name: &str, header: &str, program: &str) -> Built {
    // Inside the checkout, so the program resolves the catalog.
    let build = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    let source = build.path().join(format!("{name}.ken"));
    // Imports come first, whichever part they are in.
    let (imports, rest): (Vec<&str>, Vec<&str>) = [SHARED, program]
        .iter()
        .flat_map(|part| part.split("\n\n"))
        .partition(|block| block.trim_start().starts_with("import "));
    let text = [header, &imports.join("\n\n"), "\n\n", &rest.join("\n\n")].concat();
    std::fs::write(&source, text).unwrap();
    let profile = build.path().join("profile.json");
    std::fs::write(&profile, RESOURCE_PROFILE).unwrap();
    let built = Command::new(KEN)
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
    Built {
        _directory: build,
        source,
        artifact,
    }
}

/// Builds a program and runs it on each row's path in both lanes. All rows run
/// before the assertion, so a failure names every wrong one.
fn both_lanes(name: &str, header: &str, program: &str, rows: &[Row]) {
    let built = build(name, header, program);
    let jobs: Vec<_> = rows
        .iter()
        .flat_map(|row| [("interpreted", row), ("native", row)])
        .collect();
    let next = AtomicUsize::new(0);
    let wrong = Mutex::new(Vec::new());
    std::thread::scope(|threads| {
        for _ in 0..3 {
            threads.spawn(|| {
                while let Some(&(lane, &(path, expected, change))) =
                    jobs.get(next.fetch_add(1, Ordering::Relaxed))
                {
                    let tree = Tree::new();
                    let before = tree.entries();
                    let (command, limit) = built.command(lane, path);
                    let found = answer(command, &tree.root(), limit);
                    let changed: Vec<_> = tree
                        .entries()
                        .into_iter()
                        .filter(|entry| !before.contains(entry))
                        .collect();
                    let as_expected = match (change, changed.as_slice()) {
                        (None, []) => true,
                        (Some((name, text)), [(at, shown)]) => {
                            at == name && shown.contains(text)
                        }
                        _ => false,
                    };
                    let kept = before.len() <= tree.entries().len();
                    if found != expected || !as_expected || !kept {
                        wrong.lock().unwrap().push(format!(
                            "{lane} {path}: {found} changing {changed:?}, \
                             not {expected} changing {change:?}"
                        ));
                    }
                }
            });
        }
    });
    let mut wrong = wrong.into_inner().unwrap();
    wrong.sort();
    assert!(wrong.is_empty(), "{name}, wrong rows: {wrong:#?}");
}

fn read() -> String {
    performing(
        "Capability.Filesystem.Authority (read_bytes)",
        "Bytes",
        &on_fs("Bytes", "read_bytes FullAccess cap path"),
        "found",
    )
}

/// Promise class: durable invariant (ADR 0017 §4 step 4; spec 38 §1.12).
///
/// MEASURED: in both lanes, the bytes or the error one program prints for a
/// read of each link. CLAIMED: a link that stays beneath the root answers as
/// it does to the kernel, whose own answers these rows are; one that leaves
/// is refused, and nothing outside is read; more than 40 links is `ELOOP`.
/// THE GAP: the program sees `CapabilityDenied`, not which denial;
/// `path_walk_v1`'s tests pin `ScopeEscape`.
#[test]
fn a_read_follows_a_link_that_stays_in_scope() {
    let rows = [
        ("in_scope", "f"),
        ("dirlink/g", "inner"),
        ("d/up", "inner"),
        ("dirlink/up", "inner"),
        ("d/back", "f"),
        ("d/sub/above/g", "inner"),
        ("self/f", "f"),
        ("chain40", "f"),
        ("slash", "NotDirectory"),
        ("dot", "NotDirectory"),
        ("through-file", "NotDirectory"),
        ("through-gone", "NotFound"),
        ("dangling", "NotFound"),
        ("dirlink", "IsDirectory"),
        ("self", "IsDirectory"),
        ("chain41", "ELOOP"),
        ("loop", "ELOOP"),
        ("out", "CapabilityDenied"),
        ("hop", "CapabilityDenied"),
        ("absolute", "CapabilityDenied"),
    ]
    .map(|(path, answer)| (path, answer, None));
    both_lanes("read", ASKS, &read(), &rows);
}

/// Promise class: durable invariant (ADR 0017 §4 step 4).
///
/// MEASURED: the reading program without `FollowWithinScope` in its header,
/// in both lanes. CLAIMED: a program that does not ask follows nothing.
/// THE GAP: one operation stands for the rest, which share the walk; its
/// unit rows cover every rule under `NoFollow`.
#[test]
fn a_program_that_does_not_ask_follows_nothing() {
    let rows = [
        ("f", "f"),
        ("in_scope", "CapabilityDenied"),
        ("dirlink/g", "CapabilityDenied"),
        ("self/f", "CapabilityDenied"),
        ("loop", "CapabilityDenied"),
        ("out", "CapabilityDenied"),
    ]
    .map(|(path, answer)| (path, answer, None));
    both_lanes("unasked", DOES_NOT_ASK, &read(), &rows);
}

/// Prints the kind that `file_metadata` gives.
fn describe() -> String {
    let perform = performing(
        "Capability.Filesystem.Authority (file_metadata)",
        "FileMetadata",
        &on_fs("FileMetadata", "file_metadata FullAccess cap path"),
        "metadata_text found",
    );
    [KINDS, &perform].concat()
}

/// Prints the kind that `resourceMetadata` gives after an open for metadata.
fn open_describe() -> String {
    let body = r#"

proc held (resource : Resource ResourceKind.FsHandle)
  : HostIO FullAccess (ResourceBodyResult ResourceError Bytes) visits [FS] =
  host_bind FullAccess (Result ResourceError FileMetadata) (ResourceBodyResult ResourceError Bytes)
    (resourceMetadata FullAccess resource)
    (\answer. match answer {
      Err error |-> host_pure FullAccess (ResourceBodyResult ResourceError Bytes)
        (ResourceBodyErr ResourceError Bytes error);
      Ok metadata |-> host_pure FullAccess (ResourceBodyResult ResourceError Bytes)
        (ResourceBodyOk ResourceError Bytes (metadata_text metadata))
    })
"#;
    let perform = r#"
proc perform (cap : Cap FullAccess) (path : Bytes)
  : HostIO FullAccess ExitCode visits [FS, Console] =
  host_bind FullAccess (Result FileError (ResourceBracketResult ResourceError Bytes)) ExitCode
    (withResource FullAccess ResourceError Bytes cap path ResourceOpenMode.ResourceMetadata held)
    (\answer. match answer {
      Err error |-> say (error_text error);
      Ok found |-> say (bracket_text found)
    })
"#;
    [BRACKETS, KINDS, body, perform].concat()
}

/// Promise class: durable invariant (spec 38 §1.12).
///
/// MEASURED: in both lanes, the kind that `file_metadata` prints for a link,
/// and that `resourceMetadata` prints after an open for metadata. CLAIMED:
/// the first describes the link and the second what it leads to, so a program
/// has both answers. THE GAP: only the kind is compared.
#[test]
fn metadata_describes_the_link_and_an_open_describes_its_target() {
    let rows = [
        ("in_scope", "KSymlink"),
        ("dirlink", "KSymlink"),
        ("dangling", "KSymlink"),
        ("out", "KSymlink"),
        ("dirlink/", "KDirectory"),
        ("dirlink/.", "KDirectory"),
        ("in_scope/", "NotDirectory"),
        ("dirlink/g", "KFile"),
        ("self/", "KDirectory"),
        ("out/", "CapabilityDenied"),
    ]
    .map(|(path, answer)| (path, answer, None));
    both_lanes("describe", ASKS, &describe(), &rows);

    let rows = [
        ("in_scope", "KFile"),
        ("dirlink", "KDirectory"),
        ("self", "KDirectory"),
        ("d/sub/above", "KDirectory"),
        ("dangling", "NotFound"),
        ("in_scope/", "NotDirectory"),
        ("out", "CapabilityDenied"),
    ]
    .map(|(path, answer)| (path, answer, None));
    both_lanes("open-describe", ASKS, &open_describe(), &rows);
}

/// Links in `/proc` that an ordinary user can see and not read.
const UNREADABLE: [&str; 4] = ["1/exe", "1/cwd", "1/root", "1/ns/net"];

/// A path through one of them. No system has the name, so nothing is at stake
/// even if a fault lets a write or a removal through.
const BELOW: &str = "1/cwd/ken-row-names-nothing";

/// One program: its name, its header, the text after `SHARED`, and the answer
/// for each path.
type InProc<'a> = (&'a str, &'a str, String, Vec<(&'a str, &'a str)>);

/// `check_at` with `/proc` as the working directory.
///
/// NEEDS: an ordinary user, and a process 1 that belongs to another user, so
/// that its links can be seen and not read. An ordinary file system has no
/// such link. A host without one fails here and does not pass.
fn check_in_proc(programs: &[InProc]) {
    let proc = Path::new("/proc");
    for path in UNREADABLE {
        let link = proc.join(path);
        let seen = std::fs::symlink_metadata(&link).is_ok_and(|entry| entry.is_symlink());
        let read = std::fs::read_link(&link).map_err(|error| error.kind());
        assert!(
            seen && read == Err(std::io::ErrorKind::PermissionDenied),
            "this row needs {link:?} to be a link that this user can see and not \
             read; run it as an ordinary user, with process 1 another user's. \
             Reading it gave {read:?}"
        );
    }
    check_at(proc, programs);
}

/// Builds each program and runs it on its paths in both lanes, with `root` as
/// the working directory.
fn check_at(root: &Path, programs: &[InProc]) {
    let wrong = Mutex::new(Vec::new());
    std::thread::scope(|threads| {
        let wrong = &wrong;
        for (name, header, program, rows) in programs {
            threads.spawn(move || {
                let built = build(name, header, program);
                for (path, expected) in rows {
                    for lane in ["interpreted", "native"] {
                        let (command, limit) = built.command(lane, path);
                        let found = answer(command, root, limit);
                        if found != *expected {
                            wrong
                                .lock()
                                .unwrap()
                                .push(format!("{name} {lane} {path}: {found}, not {expected}"));
                        }
                    }
                }
            });
        }
    });
    let mut wrong = wrong.into_inner().unwrap();
    wrong.sort();
    assert!(wrong.is_empty(), "wrong rows: {wrong:#?}");
}

/// Promise class: durable invariant (spec 38 §1.12).
///
/// MEASURED: in both lanes, what an open for metadata prints for links that
/// the user may not read and for two that they may, and what an open that does
/// not follow, and `file_metadata` in either kind of program, print for the
/// first. CLAIMED: an open that follows describes the target or fails; it never
/// describes the link in its place. THE GAP: the walk refuses these links
/// itself. One put there between the walk and the open is refused by
/// `refuse_held_link_v1`, and `a_link_put_in_place_after_the_walk_is_not_described`
/// in `ken-host` and in `ken-interp` has the rows.
#[test]
fn an_open_for_metadata_refuses_a_link_that_cannot_be_read() {
    let refused = UNREADABLE.map(|path| (path, "PermissionDenied"));
    let itself = UNREADABLE.map(|path| (path, "KSymlink"));
    // `mounts` leads through `self` to a file.
    let readable = [("mounts", "KFile"), ("self", "KDirectory")];
    check_in_proc(&[
        (
            "open",
            ASKS,
            open_describe(),
            [&refused[..], &readable].concat(),
        ),
        (
            "open-unasked",
            DOES_NOT_ASK,
            open_describe(),
            itself.to_vec(),
        ),
        ("describe", ASKS, describe(), itself.to_vec()),
        (
            "describe-unasked",
            DOES_NOT_ASK,
            describe(),
            itself.to_vec(),
        ),
    ]);
}

/// Promise class: durable invariant (ADR 0017 §4 step 4; spec 38 §1.12).
///
/// MEASURED: in both lanes, and whether or not the program asks to follow, the
/// answers of a read, a truncating write, an append, a removal and an open for
/// metadata through a link that the user may not read, and of a read of one.
/// CLAIMED: the refusal is the answer, so no program takes the link for
/// something that is not there, and one that does not ask is not told that its
/// policy is the reason (`filesystem-unreadable-link-text-refusal`). THE GAP:
/// the other operations share the walk, whose unit row covers every rule.
#[test]
fn a_refused_link_read_is_the_answer_of_every_operation() {
    const DENIED: &str = "PermissionDenied";
    let changed = "PermissionDenied PermissionDenied PermissionDenied ";
    let programs = [
        (ASKS, ["read", "open", "change"]),
        (
            DOES_NOT_ASK,
            ["read-unasked", "open-unasked", "change-unasked"],
        ),
    ]
    .map(|(header, [read_name, open_name, change_name])| {
        [
            (
                read_name,
                header,
                read(),
                vec![("1/exe", DENIED), (BELOW, DENIED)],
            ),
            (open_name, header, open_describe(), vec![(BELOW, DENIED)]),
            (change_name, header, change(), vec![(BELOW, changed)]),
        ]
    });
    check_in_proc(&programs.concat());
}

/// Prints the answers of a truncating write, an append and a removal.
fn change() -> String {
    r#"
import Capability.Filesystem.Authority (append_file, remove_file, write_file)

fn shown (answer : Result FileError Unit) : Bytes =
  match answer {
    Err error |-> bytes_concat (error_text error) (bytes_encode " ");
    Ok _ |-> bytes_encode "done "
  }

proc perform (cap : Cap FullAccess) (path : Bytes)
  : HostIO FullAccess ExitCode visits [FS, Console] =
  host_bind FullAccess (Result FileError Unit) ExitCode
    (host_fs FullAccess (Result FileError Unit)
      (write_file FullAccess cap path CreatePolicy.CreateOrTruncate (bytes_encode "new")))
    (\written. host_bind FullAccess (Result FileError Unit) ExitCode
      (host_fs FullAccess (Result FileError Unit) (append_file FullAccess cap path (bytes_encode "new")))
      (\appended. host_bind FullAccess (Result FileError Unit) ExitCode
        (host_fs FullAccess (Result FileError Unit) (remove_file FullAccess cap path))
        (\removed. say
          (bytes_concat (shown written) (bytes_concat (shown appended) (shown removed))))))
"#
    .to_owned()
}

/// A process of this test. It is ended and waited for when dropped.
struct Process(std::process::Child);

impl Drop for Process {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

impl Process {
    /// Its directory in `/proc`, where `cwd` is a link to its working directory.
    fn in_proc(&self) -> PathBuf {
        PathBuf::from(format!("/proc/{}", self.0.id()))
    }
}

/// A process whose working directory is below the folder of the test, by a path
/// longer than the 4,096 bytes that Linux gives for the text of a link. The
/// directory holds the file `x`.
///
/// Two chains of directories make it, and one is moved to the end of the other
/// when the process runs. No call of the test then uses a directory whose path
/// is too long: the read audit of CI could not name it either. When dropped,
/// the chain is moved back, so that the folder can be removed in the same way.
struct FarDown {
    process: Process,
    /// Where the second chain was made, and where it is now.
    moved: [PathBuf; 2],
}

impl FarDown {
    fn new(top: &Path) -> Self {
        let chain = |name: &str| {
            let mut end = top.join(name);
            for _ in 0..11 {
                end.push("a".repeat(200));
            }
            std::fs::create_dir_all(&end).unwrap();
            end
        };
        let (first, second) = (chain("first"), chain("second"));
        std::fs::write(second.join("x"), "").unwrap();
        let mut command = Command::new("sleep");
        command
            .arg("3600")
            .current_dir(&second)
            .stdin(Stdio::null());
        let process = Process(command.spawn().expect("a process far down"));
        let moved = [top.join("second"), first.join("second")];
        std::fs::rename(&moved[0], &moved[1]).unwrap();
        Self { process, moved }
    }
}

impl Drop for FarDown {
    fn drop(&mut self) {
        let back = std::fs::rename(&self.moved[1], &self.moved[0]);
        assert!(back.is_ok() || std::thread::panicking(), "{back:?}");
    }
}

/// A process that has ended and is not yet waited for, so it is still in
/// `/proc`, where its `cwd` is a link that leads nowhere.
fn ended() -> Process {
    let process = Process(Command::new("true").spawn().expect("a process that ends"));
    // SAFETY: a zeroed `siginfo_t` is valid, and the call writes only to it.
    // `WNOWAIT` leaves the process to be waited for.
    let waited = unsafe {
        let mut info: libc::siginfo_t = std::mem::zeroed();
        libc::waitid(
            libc::P_PID,
            process.0.id(),
            &mut info,
            libc::WEXITED | libc::WNOWAIT,
        )
    };
    assert_eq!(waited, 0, "{}", std::io::Error::last_os_error());
    process
}

/// Promise class: durable invariant (ADR 0017 §4 step 4; spec 38 §1.12).
///
/// MEASURED: in both lanes, and whether or not the program asks to follow, the
/// answers of a read, a truncating write, an append, a removal and an open for
/// metadata through two links whose text the host cannot give: one that is too
/// long, and the one of an ended process, for which Linux answers as for an
/// entry that is no link. CLAIMED: whatever the error is, it is the answer, so
/// no program takes the link for something that is not a directory. THE GAP:
/// `an_injected_error_of_a_link_look_is_the_answer` has the errors that no
/// link in `/proc` gives.
#[test]
fn any_failed_link_read_is_the_answer_of_every_operation() {
    let top = tempfile::tempdir().unwrap();
    let far = FarDown::new(top.path());
    let gone = ended();
    let kept = far.process.in_proc().join("cwd/x");
    let look = |process: &Process, errno| {
        let link = process.in_proc().join("cwd");
        let seen = std::fs::symlink_metadata(&link).is_ok_and(|entry| entry.is_symlink());
        let read = std::fs::read_link(&link).map_err(|error| error.raw_os_error());
        assert!(
            seen && read == Err(Some(errno)),
            "precondition: {link:?} is a link whose text gives errno {errno}, not {read:?}"
        );
    };
    look(&far.process, libc::ENAMETOOLONG);
    look(&gone, libc::ENOENT);
    assert!(kept.is_file(), "precondition: the kernel follows {kept:?}");

    let proc = Path::new("/proc");
    let below = |process: &Process| format!("{}/cwd/x", process.0.id());
    let (below_far, below_gone) = (below(&far.process), below(&gone));
    let answers = |once: &str, times| [once, " "].concat().repeat(times);
    let (far_changed, gone_changed) = (answers("ENAMETOOLONG", 3), answers("NotFound", 3));
    let once = vec![
        (below_far.as_str(), "ENAMETOOLONG"),
        (below_gone.as_str(), "NotFound"),
    ];
    let changed = vec![
        (below_far.as_str(), far_changed.as_str()),
        (below_gone.as_str(), gone_changed.as_str()),
    ];
    let programs = [
        (ASKS, ["read", "open", "change"]),
        (
            DOES_NOT_ASK,
            ["read-unasked", "open-unasked", "change-unasked"],
        ),
    ]
    .map(|(header, [read_name, open_name, change_name])| {
        [
            (read_name, header, read(), once.clone()),
            (open_name, header, open_describe(), once.clone()),
            (change_name, header, change(), changed.clone()),
        ]
    });
    check_at(proc, &programs.concat());
    assert!(kept.is_file(), "a removal went through the link");
}

/// A system call that looks at a link on the way, told by its number and one
/// argument, and the error that the kernel answers in its place.
#[derive(Clone, Copy)]
struct FailingLook {
    call: libc::c_long,
    argument: usize,
    value: u32,
    /// Whether the call is the look when the argument is `value`, or when it
    /// is not.
    when_equal: bool,
    errno: i32,
}

impl FailingLook {
    /// The read of a held link's text. The standard library reads links by
    /// path, from `AT_FDCWD`.
    fn text(errno: i32) -> Self {
        Self {
            call: libc::SYS_readlinkat,
            argument: 0,
            value: libc::AT_FDCWD as u32,
            when_equal: false,
            errno,
        }
    }

    /// The question for a held link's owner, the only `statx` that asks for
    /// nothing else.
    fn owner(errno: i32) -> Self {
        Self {
            call: libc::SYS_statx,
            argument: 3,
            value: libc::STATX_UID as u32,
            when_equal: true,
            errno,
        }
    }

    /// Makes the look fail in the program that `command` runs.
    fn in_program(self, mut command: Command) -> Command {
        let step = |code: u32, k: u32, jt: u8, jf: u8| libc::sock_filter {
            code: code as u16,
            jt,
            jf,
            k,
        };
        let load = libc::BPF_LD | libc::BPF_W | libc::BPF_ABS;
        let equal = libc::BPF_JMP | libc::BPF_JEQ | libc::BPF_K;
        let answer = libc::BPF_RET | libc::BPF_K;
        let number = std::mem::offset_of!(libc::seccomp_data, nr);
        let argument = std::mem::offset_of!(libc::seccomp_data, args) + 8 * self.argument;
        let (if_equal, if_not) = if self.when_equal { (0, 1) } else { (1, 0) };
        // The low half of an argument comes first on a little-endian machine.
        let mut filter = [
            step(load, number as u32, 0, 0),
            step(equal, self.call as u32, 0, 3),
            step(load, argument as u32, 0, 0),
            step(equal, self.value, if_equal, if_not),
            step(answer, libc::SECCOMP_RET_ERRNO | self.errno as u32, 0, 0),
            step(answer, libc::SECCOMP_RET_ALLOW, 0, 0),
        ];
        // SAFETY: between fork and exec the child makes only these two system
        // calls. The kernel copies the filter, which the closure owns.
        unsafe {
            command.pre_exec(move || {
                let program = libc::sock_fprog {
                    len: filter.len() as u16,
                    filter: filter.as_mut_ptr(),
                };
                let (none, one): (libc::c_ulong, libc::c_ulong) = (0, 1);
                let mode = libc::c_ulong::from(libc::SECCOMP_MODE_FILTER);
                let program = &raw const program;
                if libc::prctl(libc::PR_SET_NO_NEW_PRIVS, one, none, none, none) == 0
                    && libc::prctl(libc::PR_SET_SECCOMP, mode, program) == 0
                {
                    Ok(())
                } else {
                    Err(std::io::Error::last_os_error())
                }
            });
        }
        command
    }
}

/// Promise class: durable invariant (ADR 0017 §4 step 4; spec 38 §1.12).
///
/// MEASURED: in both lanes, and whether or not the program asks to follow, the
/// answers of a read, a truncating write, an append, a removal and an open for
/// metadata below a link when the kernel answers `EIO` or `ENOENT` for its
/// text, or `EIO` for its owner; the file behind the link afterwards; and the
/// same programs without a link on the way or without the failure. CLAIMED:
/// the error is the answer, and nothing happens behind the link. THE GAP: the
/// failures are injected, and `path_walk_v1` in `ken-host` has the other looks.
#[test]
fn an_injected_error_of_a_link_look_is_the_answer() {
    let failures = [
        ("text EIO", FailingLook::text(libc::EIO), "EIO"),
        ("text ENOENT", FailingLook::text(libc::ENOENT), "NotFound"),
        ("owner EIO", FailingLook::owner(libc::EIO), "EIO"),
    ];
    let headers = [(ASKS, None), (DOES_NOT_ASK, Some("CapabilityDenied"))];
    let programs = headers.map(|(header, refused)| {
        [
            (header, "read", read(), 1, "x", refused),
            (header, "open", open_describe(), 1, "KFile", refused),
            (header, "change", change(), 3, "done", refused),
        ]
    });
    let wrong = Mutex::new(Vec::new());
    std::thread::scope(|threads| {
        for (header, name, program, times, answered, refused) in programs.concat() {
            let (wrong, failures) = (&wrong, &failures);
            threads.spawn(move || {
                let shown = |text: &str| match times {
                    1 => text.to_owned(),
                    _ => [text, " "].concat().repeat(times),
                };
                let built = build(name, header, &program);
                let check = |case: &str, look: Option<FailingLook>, path, expected: &str| {
                    for lane in ["interpreted", "native"] {
                        let tree = tempfile::tempdir().unwrap();
                        let file = tree.path().join("d/x");
                        std::fs::create_dir(tree.path().join("d")).unwrap();
                        std::fs::write(&file, "x").unwrap();
                        symlink("d", tree.path().join("ld")).unwrap();
                        let (command, limit) = built.command(lane, path);
                        let command = match look {
                            Some(look) => look.in_program(command),
                            None => command,
                        };
                        let found = answer(command, tree.path(), limit);
                        let left = std::fs::read_to_string(&file).ok();
                        // The program that changes the file removes it last.
                        let removed = expected == "done done done ";
                        if found != expected || left.as_deref() != (!removed).then_some("x") {
                            wrong.lock().unwrap().push(format!(
                                "{lane} {name} {path}, {case}, follows: {}: {found}, \
                                 not {expected}, leaving {left:?}",
                                refused.is_none()
                            ));
                        }
                    }
                };
                for (case, look, error) in failures {
                    check(case, Some(*look), "ld/x", &shown(error));
                    check(case, Some(*look), "d/x", &shown(answered));
                }
                let unhindered = shown(refused.unwrap_or(answered));
                check("no failure", None, "ld/x", &unhindered);
            });
        }
    });
    let mut wrong = wrong.into_inner().unwrap();
    wrong.sort();
    assert!(wrong.is_empty(), "wrong rows: {wrong:#?}");
}

/// The text of the link that the operand names.
fn link_text() -> String {
    performing(
        "Capability.Filesystem.Authority (read_link)",
        "Bytes",
        &on_fs("Bytes", "read_link FullAccess cap path"),
        "found",
    )
}

/// Promise class: durable invariant (spec 38 §1.12).
///
/// MEASURED: in both lanes, and whether or not the program asks to follow, what
/// `read_link` answers for four links that the user may see and not read.
/// CLAIMED: the kernel's refusal of the text is the answer, and neither the policy
/// nor a missing name takes its place. THE GAP: the metadata of the same links has
/// its rows in `an_open_for_metadata_refuses_a_link_that_cannot_be_read`.
#[test]
fn the_text_of_a_link_that_cannot_be_read_is_refused() {
    let refused = UNREADABLE.map(|path| (path, "PermissionDenied"));
    check_in_proc(&[
        ("text", ASKS, link_text(), refused.to_vec()),
        ("text-unasked", DOES_NOT_ASK, link_text(), refused.to_vec()),
    ]);
}

/// Promise class: durable invariant (spec 38 §1.12).
///
/// MEASURED: in both lanes, and whether or not the program asks to follow, what
/// `read_link` answers for `link` when the kernel gives `EIO` or `ENOENT` for its
/// text, and what it answers without that failure. No link is on the way, so the
/// one text that is read is the last name's. CLAIMED: whatever the error is, it is
/// the answer. THE GAP: the failures are injected.
#[test]
fn an_injected_error_of_the_text_is_the_answer() {
    let cases = [
        (None, "gone"),
        (Some(FailingLook::text(libc::EIO)), "EIO"),
        (Some(FailingLook::text(libc::ENOENT)), "NotFound"),
    ];
    for (name, header) in [("text", ASKS), ("text-unasked", DOES_NOT_ASK)] {
        let built = build(name, header, &link_text());
        let tree = tempfile::tempdir().unwrap();
        symlink("gone", tree.path().join("link")).unwrap();
        for lane in ["interpreted", "native"] {
            for (look, expected) in cases {
                let (command, limit) = built.command(lane, "link");
                let command = match look {
                    Some(look) => look.in_program(command),
                    None => command,
                };
                assert_eq!(
                    answer(command, tree.path(), limit),
                    expected,
                    "{lane} {name}"
                );
            }
        }
    }
}

/// A tree with two directories that a link's text steps back out of: `shut`,
/// which may not be searched, and `search`, which may be searched and not read.
/// The links to try are named after them. When dropped, both get their mode
/// back, so that the tree can be removed.
struct SteppedBack {
    tree: tempfile::TempDir,
}

impl SteppedBack {
    fn new() -> Self {
        let made = Self {
            tree: tempfile::tempdir().unwrap(),
        };
        let root = made.tree.path();
        std::fs::write(root.join("f"), "f").unwrap();
        for directory in ["shut", "search"] {
            std::fs::create_dir_all(root.join(directory).join("sub")).unwrap();
            for (link, text) in [
                ("file", "../f"),
                ("above", ".."),
                ("deep", "sub/../../f"),
                ("lost", "../gone"),
                ("leaves", "../.."),
            ] {
                symlink(
                    format!("{directory}/{text}"),
                    root.join(format!("{directory}-{link}")),
                )
                .unwrap();
            }
        }
        made.set_modes([0, 0o100]).unwrap();
        made
    }

    fn set_modes(&self, modes: [u32; 2]) -> std::io::Result<()> {
        let set = |(name, mode)| {
            std::fs::set_permissions(self.tree.path().join(name), PermissionsExt::from_mode(mode))
        };
        ["shut", "search"].into_iter().zip(modes).try_for_each(set)
    }
}

impl Drop for SteppedBack {
    fn drop(&mut self) {
        let back = self.set_modes([0o700; 2]);
        assert!(back.is_ok() || std::thread::panicking(), "{back:?}");
    }
}

/// AC-1. Promise class: durable invariant (POSIX: a `..` is looked up in the
/// directory before it).
///
/// MEASURED: in both lanes, a read, the metadata of an entry, an open for metadata,
/// the text of a link, and a write, an append and a removal, each through a link
/// whose text steps back out of a directory that may not be searched and out of one
/// that may. The kernel's answers to the same reads are checked first. CLAIMED: the
/// step needs the right to search the directory it leaves, and no other right on it;
/// the refusal comes before what follows the step, and nothing is changed. THE GAP:
/// no mode changes while a row runs.
#[test]
fn a_step_back_needs_the_right_to_search_the_directory_it_leaves() {
    const DENIED: &str = "PermissionDenied";
    let stepped = SteppedBack::new();
    let root = stepped.tree.path();
    // The kernel does not stop at the root of the grant, so `leaves` is not asked.
    for (path, expected) in [
        ("shut-file", Err(std::io::ErrorKind::PermissionDenied)),
        ("shut-above/f", Err(std::io::ErrorKind::PermissionDenied)),
        ("shut-lost", Err(std::io::ErrorKind::PermissionDenied)),
        ("search-file", Ok("f".to_owned())),
        ("search-above/f", Ok("f".to_owned())),
        ("search-lost", Err(std::io::ErrorKind::NotFound)),
    ] {
        let found = std::fs::read_to_string(root.join(path)).map_err(|error| error.kind());
        assert_eq!(
            found, expected,
            "{path}: the kernel's answer; run this as an ordinary user"
        );
    }
    let changed = [DENIED, " "].concat().repeat(3);
    let programs = [
        (
            "read",
            read(),
            vec![
                ("shut-file", DENIED),
                ("shut-above/f", DENIED),
                ("shut-deep", DENIED),
                ("shut-lost", DENIED),
                ("shut-leaves", DENIED),
                ("search-file", "f"),
                ("search-above/f", "f"),
                ("search-deep", "f"),
                ("search-lost", "NotFound"),
                ("search-leaves", "CapabilityDenied"),
            ],
        ),
        (
            "describe",
            describe(),
            vec![
                ("shut-above", "KSymlink"),
                ("shut-above/", DENIED),
                ("shut-above/f", DENIED),
                ("search-above/", "KDirectory"),
                ("search-above/f", "KFile"),
            ],
        ),
        (
            "open",
            open_describe(),
            vec![("shut-above", DENIED), ("search-above", "KDirectory")],
        ),
        (
            "text",
            link_text(),
            vec![
                ("shut-above/shut-file", DENIED),
                ("search-above/shut-file", "shut/../f"),
            ],
        ),
        (
            "change",
            change(),
            vec![
                ("shut-above/new", changed.as_str()),
                ("search-above/new", "done done done "),
            ],
        ),
    ]
    .map(|(name, program, rows)| (name, ASKS, program, rows));
    check_at(root, &programs);
    assert!(!root.join("new").exists(), "a refused write made the file");
}

/// How deep the deep tree is, and how many descriptors its rows may use.
const DEEP: usize = 1100;
const DESCRIPTORS: libc::rlim_t = 64;

/// Limits what `command` may open, for the program that it runs.
fn with_few_descriptors(mut command: Command) -> Command {
    let limit = libc::rlimit {
        rlim_cur: DESCRIPTORS,
        rlim_max: DESCRIPTORS,
    };
    // SAFETY: between fork and exec the child makes this one system call.
    unsafe {
        command.pre_exec(move || match libc::setrlimit(libc::RLIMIT_NOFILE, &limit) {
            0 => Ok(()),
            _ => Err(std::io::Error::last_os_error()),
        });
    }
    command
}

/// Promise class: durable invariant (ADR 0017 §4 step 4).
///
/// MEASURED: in both lanes, with 64 descriptors, `read_bytes` and a metadata
/// open of a file 1,100 directories down, and of links beside it whose text
/// goes up 5 and down again, up 600 and down again, and up one more than there
/// are. CLAIMED: how many descriptors a path needs does not depend on how deep
/// it is or how far its links go back. A link that leaves the root is refused
/// there too. THE GAP: no directory is moved while a row runs; `path_walk_v1`
/// scripts that.
#[test]
fn a_deep_path_needs_few_descriptors() {
    let program = r#"
import Capability.Filesystem.Authority (read_bytes)

proc held (resource : Resource ResourceKind.FsHandle)
  : HostIO FullAccess (ResourceBodyResult ResourceError Bytes) visits [FS] =
  host_bind FullAccess (Result ResourceError FileMetadata) (ResourceBodyResult ResourceError Bytes)
    (resourceMetadata FullAccess resource)
    (\answer. host_pure FullAccess (ResourceBodyResult ResourceError Bytes)
      (match answer {
        Err error |-> ResourceBodyErr ResourceError Bytes error;
        Ok metadata |-> ResourceBodyOk ResourceError Bytes (metadata_text metadata)
      }))

fn both (read : Result FileError Bytes)
    (opened : Result FileError (ResourceBracketResult ResourceError Bytes)) : Bytes =
  bytes_concat
    (match read { Err error |-> error_text error; Ok found |-> found })
    (bytes_concat (bytes_encode " ")
      (match opened { Err error |-> error_text error; Ok found |-> bracket_text found }))

proc perform (cap : Cap FullAccess) (path : Bytes)
  : HostIO FullAccess ExitCode visits [FS, Console] =
  host_bind FullAccess (Result FileError Bytes) ExitCode
    (host_fs FullAccess (Result FileError Bytes) (read_bytes FullAccess cap path))
    (\read.
      host_bind FullAccess (Result FileError (ResourceBracketResult ResourceError Bytes)) ExitCode
        (withResource FullAccess ResourceError Bytes cap path ResourceOpenMode.ResourceMetadata held)
        (\opened. say (both read opened)))
"#;
    let program = [BRACKETS, KINDS, program].concat();
    let tree = tempfile::tempdir().unwrap();
    let bottom = tree.path().join("a/".repeat(DEEP));
    std::fs::create_dir_all(&bottom).unwrap();
    std::fs::write(bottom.join("f"), "deep").unwrap();
    for (link, up) in [("near", 5), ("far", 600)] {
        let text = "../".repeat(up) + &"a/".repeat(up) + "f";
        symlink(text, bottom.join(link)).unwrap();
    }
    symlink("../".repeat(DEEP + 1) + "f", bottom.join("out")).unwrap();
    let mut wrong = Vec::new();
    for (name, header, rows) in [
        (
            "deep-asked",
            ASKS,
            [
                ("f", "deep KFile"),
                ("near", "deep KFile"),
                ("far", "deep KFile"),
                ("out", "CapabilityDenied CapabilityDenied"),
            ],
        ),
        (
            "deep-unasked",
            DOES_NOT_ASK,
            [
                ("f", "deep KFile"),
                ("near", "CapabilityDenied KSymlink"),
                ("far", "CapabilityDenied KSymlink"),
                ("out", "CapabilityDenied KSymlink"),
            ],
        ),
    ] {
        let built = build(name, header, &program);
        for (entry, expected) in rows {
            let path = "a/".repeat(DEEP) + entry;
            for lane in ["interpreted", "native"] {
                let (command, limit) = built.command(lane, &path);
                let found = answer(with_few_descriptors(command), tree.path(), limit);
                if found != expected {
                    wrong.push(format!("{name} {lane} {entry}: {found}, not {expected}"));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "wrong rows: {wrong:#?}");
}

/// Promise class: durable invariant (ADR 0017 §4 step 4).
///
/// MEASURED: in both lanes, `withDirectory` on each link. CLAIMED: it follows
/// a link to a directory. THE GAP: the listing itself is not read.
#[test]
fn a_directory_open_follows_a_link_to_a_directory() {
    let program = [
        BRACKETS,
        r#"
import Capability.Filesystem.Authority (withDirectory)

proc held (_directory : DirectoryHandle)
  : HostIO FullAccess (ResourceBodyResult ResourceError Bytes) visits [FS] =
  host_pure FullAccess (ResourceBodyResult ResourceError Bytes)
    (ResourceBodyOk ResourceError Bytes (bytes_encode "opened"))

proc perform (cap : Cap FullAccess) (path : Bytes)
  : HostIO FullAccess ExitCode visits [FS, Console] =
  host_bind FullAccess (Result FileError (ResourceBracketResult ResourceError Bytes)) ExitCode
    (withDirectory FullAccess ResourceError Bytes cap path held)
    (\answer. match answer {
      Err error |-> say (error_text error);
      Ok found |-> say (bracket_text found)
    })
"#,
    ]
    .concat();
    let rows = [
        ("dirlink", "opened"),
        ("self", "opened"),
        ("d/sub/above", "opened"),
        ("in_scope", "NotDirectory"),
        ("out", "CapabilityDenied"),
    ]
    .map(|(path, answer)| (path, answer, None));
    both_lanes("directory", ASKS, &program, &rows);
}

/// Promise class: durable invariant (ADR 0017 §4 step 4; spec 38 §1.12).
///
/// MEASURED: in both lanes, each write's answer and every entry of the tree
/// afterwards. CLAIMED: a write goes through a link to its target, creating
/// it inside the scope if it is missing, while a create-new write acts on the
/// name and never follows. A link back to the root answers as `.` does. THE
/// GAP: opening a resource to write has its own row below.
#[test]
fn a_write_goes_through_a_link_and_a_create_new_does_not() {
    let write = |policy: &str| {
        performing(
            "Capability.Filesystem.Authority (write_file)",
            "Unit",
            &on_fs(
                "Unit",
                &format!(
                    "write_file FullAccess cap path CreatePolicy.{policy} (bytes_encode \"new\")"
                ),
            ),
            r#"bytes_encode "done""#,
        )
    };
    let refusals = [
        ("self", "InvalidInput", None),
        ("d/sub/above", "IsDirectory", None),
        ("dirlink", "IsDirectory", None),
        ("out", "CapabilityDenied", None),
        ("loop", "ELOOP", None),
    ];
    let through = [
        ("in_scope", "done", Some(("root/f", "new"))),
        ("dangling", "done", Some(("root/gone", "new"))),
    ];
    both_lanes(
        "write",
        ASKS,
        &write("CreateOrTruncate"),
        &[&through[..], &refusals].concat(),
    );
    both_lanes(
        "create-new",
        ASKS,
        &write("CreateNew"),
        &[
            ("dangling", "AlreadyExists", None),
            ("in_scope", "AlreadyExists", None),
            ("out", "AlreadyExists", None),
            ("self", "AlreadyExists", None),
            ("dirlink/fresh", "done", Some(("root/d/fresh", "new"))),
        ],
    );
    let append = unit("append_file", "(bytes_encode \"new\")");
    let through = [
        ("in_scope", "done", Some(("root/f", "fnew"))),
        ("dangling", "done", Some(("root/gone", "new"))),
    ];
    both_lanes(
        "append",
        ASKS,
        &append,
        &[&through[..], &refusals].concat(),
    );
}

/// Promise class: durable invariant (ADR 0017 §4 step 4; spec 38 §1.12).
///
/// MEASURED: in both lanes, `withResource` opening each link to write, and
/// every entry of the tree afterwards. CLAIMED: the open follows the same
/// rule as `write_file` for each create policy. THE GAP: nothing is written
/// through the opened resource; the open itself creates or empties the file.
#[test]
fn a_resource_open_to_write_follows_and_a_create_new_does_not() {
    let program = |policy: &str| {
        let perform = format!(
            r#"

proc held (_resource : Resource ResourceKind.FsHandle)
  : HostIO FullAccess (ResourceBodyResult ResourceError Bytes) visits [FS] =
  host_pure FullAccess (ResourceBodyResult ResourceError Bytes)
    (ResourceBodyOk ResourceError Bytes (bytes_encode "opened"))

proc perform (cap : Cap FullAccess) (path : Bytes)
  : HostIO FullAccess ExitCode visits [FS, Console] =
  host_bind FullAccess (Result FileError (ResourceBracketResult ResourceError Bytes)) ExitCode
    (withResource FullAccess ResourceError Bytes cap path
      (ResourceOpenMode.ResourceWriteCreate CreatePolicy.{policy}) held)
    (\answer. match answer {{
      Err error |-> say (error_text error);
      Ok found |-> say (bracket_text found)
    }})
"#
        );
        [BRACKETS, &perform].concat()
    };
    both_lanes(
        "open-write",
        ASKS,
        &program("CreateOrTruncate"),
        &[
            ("in_scope", "opened", Some(("root/f", "file"))),
            ("dangling", "opened", Some(("root/gone", "file"))),
            ("self", "InvalidInput", None),
            ("d/sub/above", "IsDirectory", None),
            ("out", "CapabilityDenied", None),
        ],
    );
    both_lanes(
        "open-create-new",
        ASKS,
        &program("CreateNew"),
        &[
            ("dangling", "AlreadyExists", None),
            ("in_scope", "AlreadyExists", None),
            ("self", "AlreadyExists", None),
            ("dirlink/fresh", "opened", Some(("root/d/fresh", "file"))),
        ],
    );
}

/// Promise class: durable invariant (ADR 0017 §4 step 4; spec 38 §1.12).
///
/// MEASURED: in both lanes, `change_mode` through each link and every mode in
/// the tree afterwards. CLAIMED: the target changes, never the link. THE GAP:
/// `entries` does not hold the root's own mode, so the link back to it has its
/// rows in `rt_fs_change_mode_of_the_entry`.
#[test]
fn a_mode_change_goes_through_a_link() {
    both_lanes(
        "chmod",
        ASKS,
        &unit("change_mode", "(448 : Int)"),
        &[
            ("in_scope", "done", Some(("root/f", "file 700"))),
            ("dirlink", "done", Some(("root/d", "directory 700"))),
            ("d/sub/above", "done", Some(("root/d", "directory 700"))),
            ("dangling", "NotFound", None),
            ("out", "CapabilityDenied", None),
        ],
    );
}
