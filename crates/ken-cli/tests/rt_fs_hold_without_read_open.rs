//! RT-FS-HOLD-WITHOUT-READ-OPEN AC-1 and AC-2: `change_mode`, the walk through
//! parent directories and the startup root need only the permission the host
//! needs for the same act. Every row runs one Ken program as `ken run` and as
//! a native artifact, each in its own child process under a deadline, so a
//! lane that waits for a FIFO's writer fails its row instead of hanging.
#![cfg(target_os = "linux")]

use std::collections::BTreeMap;
use std::os::unix::fs::{symlink, PermissionsExt};
use std::os::unix::net::UnixListener;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

// One interpreted row took under 3 s locally, checking included, and a native
// row a few milliseconds. The limits leave room for a shared CI runner.
const INTERPRETED: Duration = Duration::from_secs(60);
const NATIVE: Duration = Duration::from_secs(20);

const RESOURCE_PROFILE: &str = r#"{"runtime":{"invocation_epochs":18446744073709551615},"call_events":{"event_generations":18446744073709551615,"live_pending_slots":256},"invocation":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536},"persistent":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536}}"#;

const COMMON: &str = r#"
import Capability.Console.Text (write)
import Capability.Process.Exit (host_bind, host_console, host_fs, host_pure)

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

/// Prints what `file_metadata` says about its argument, then what
/// `change_mode` to 644 does to it.
const PROBE: &str = r#"
import Capability.Filesystem.Authority (change_mode, file_metadata)

fn kind_text (answer : Result FileError FileMetadata) : String =
  match answer {
    Err error |-> error_text error;
    Ok (FileMetadata.MkFileMetadata _ kind _ _ _ _ _ _ _ _ _ _ _ _ _ _ _) |->
      match kind {
        FileKind.KFile |-> "KFile";
        FileKind.KDirectory |-> "KDirectory";
        FileKind.KSymlink |-> "KSymlink";
        FileKind.KOther |-> "KOther";
        FileKind.KFifo |-> "KFifo";
        FileKind.KSocket |-> "KSocket";
        FileKind.KBlockDevice |-> "KBlockDevice";
        FileKind.KCharDevice |-> "KCharDevice"
      }
  }

fn changed_text (answer : Result FileError Unit) : String =
  match answer { Err error |-> error_text error; Ok _ |-> "done" }

proc perform (cap : Cap FullAccess) (path : Bytes)
  : HostIO FullAccess ExitCode visits [FS, Console] =
  host_bind FullAccess (Result FileError FileMetadata) ExitCode
    (host_fs FullAccess (Result FileError FileMetadata) (file_metadata FullAccess cap path))
    (\described. host_bind FullAccess ExitCode ExitCode (say (kind_text described))
      (\_. host_bind FullAccess ExitCode ExitCode (say " ")
        (\_. host_bind FullAccess (Result FileError Unit) ExitCode
          (host_fs FullAccess (Result FileError Unit) (change_mode FullAccess cap path (420 : Int)))
          (\changed. say (changed_text changed)))))

proc main (input : ProcessInput) (caps : ProgramCaps FullAccess)
  : HostIO FullAccess ExitCode visits [FS, Console] =
  match caps {
    ProgramCaps.MkProgramCaps cap |->
      match input {
        MkProcessInput argv _ _ |->
          match argv { Nil |-> say "usage"; Cons path _ |-> perform cap path }
      }
  }
"#;

/// Performs `OPERATION`, a `HostIO FullAccess (Result FileError ANSWER)`, on its
/// argument and prints how it ended.
const ONE_OPERATION: &str = r#"
fn answer_text (answer : Result FileError (ANSWER)) : String =
  match answer { Err error |-> error_text error; Ok _ |-> "done" }

proc perform (cap : Cap FullAccess) (path : Bytes)
  : HostIO FullAccess ExitCode visits [FS, Console] =
  host_bind FullAccess (Result FileError (ANSWER)) ExitCode
    (OPERATION)
    (\answer. say (answer_text answer))

proc main (input : ProcessInput) (caps : ProgramCaps FullAccess)
  : HostIO FullAccess ExitCode visits [FS, Console] =
  match caps {
    ProgramCaps.MkProgramCaps cap |->
      match input {
        MkProcessInput argv _ _ |->
          match argv { Nil |-> say "usage"; Cons path _ |-> perform cap path }
      }
  }
"#;

/// Opens its directory and closes it again.
const LISTING: &str = r#"
import Capability.Filesystem.Authority (withDirectory)
import Capability.System.Resource
  (ResourceBodyErr, ResourceBodyResult, ResourceBracketResult)

const stop : HostIO FullAccess (ResourceBodyResult Unit Unit) =
  host_pure FullAccess (ResourceBodyResult Unit Unit) (ResourceBodyErr Unit Unit MkUnit)
"#;

fn one_operation(preamble: &str, answer: &str, operation: &str) -> Program {
    let body = ONE_OPERATION
        .replace("ANSWER", answer)
        .replace("OPERATION", operation);
    Program::rooted(None, &format!("{preamble}{body}"))
}

fn set_mode(path: &Path, mode: u32) {
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode)).unwrap();
}

/// The entry's own permission bits; a link is not followed.
fn mode_of(path: &Path) -> u32 {
    std::fs::symlink_metadata(path)
        .unwrap()
        .permissions()
        .mode()
        & 0o7777
}

fn mkfifo(path: &Path) {
    let made = Command::new("mkfifo").arg(path).status().unwrap();
    assert!(made.success(), "mkfifo");
}

/// A scratch directory whose permissions are restored before it is removed.
struct Scratch(tempfile::TempDir);

impl Scratch {
    fn new() -> Self {
        let scratch = Scratch(tempfile::tempdir().unwrap());
        // Not whatever the umask leaves, since a row reads this mode back.
        set_mode(scratch.path(), 0o700);
        // Without this a run as root would pass every row on any open.
        let sealed = scratch.path().join("precondition");
        std::fs::write(&sealed, b"").unwrap();
        set_mode(&sealed, 0);
        assert_eq!(
            std::fs::File::open(&sealed)
                .map(drop)
                .map_err(|error| error.kind()),
            Err(std::io::ErrorKind::PermissionDenied),
            "precondition: a plain read open of a mode-000 file is refused"
        );
        scratch
    }

    fn path(&self) -> &Path {
        self.0.path()
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        fn open_up(directory: &Path) {
            let _ = std::fs::set_permissions(directory, std::fs::Permissions::from_mode(0o700));
            for entry in std::fs::read_dir(directory).into_iter().flatten().flatten() {
                if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
                    open_up(&entry.path());
                }
            }
        }
        open_up(self.path());
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Lane {
    Interpreted,
    Native,
}

const LANES: [Lane; 2] = [Lane::Interpreted, Lane::Native];

/// One Ken program, checked and built for both lanes.
struct Program {
    _build: tempfile::TempDir,
    source: PathBuf,
    artifact: PathBuf,
}

impl Program {
    fn new(source_text: &str) -> Self {
        // Inside the checkout, so the program resolves the catalog.
        let build = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
        let source = build.path().join("program.ken");
        std::fs::write(&source, source_text).unwrap();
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

    /// With the working directory's root, or with the declared `root`.
    fn rooted(root: Option<&Path>, body: &str) -> Self {
        let root = root.map_or(String::new(), |root| format!(" \"{}\"", root.display()));
        Self::new(&format!(
            "program capabilities FS FullAccess{root}\n{COMMON}{body}"
        ))
    }

    fn arguments(&self, lane: Lane, arguments: &[&str]) -> Vec<std::ffi::OsString> {
        let mut command: Vec<std::ffi::OsString> = match lane {
            Lane::Native => vec![self.artifact.clone().into()],
            Lane::Interpreted => vec![
                env!("CARGO_BIN_EXE_ken").into(),
                "run".into(),
                self.source.clone().into(),
                "--".into(),
            ],
        };
        command.extend(arguments.iter().map(Into::into));
        command
    }

    /// Runs in `directory` and returns stdout, or what went wrong.
    fn run(&self, lane: Lane, directory: &Path, arguments: &[&str]) -> String {
        let command = self.arguments(lane, arguments);
        let mut child = Command::new(&command[0]);
        child.args(&command[1..]).current_dir(directory);
        answer(child, lane)
    }

    /// Runs in `directory` after its parent, then it, take the given modes. A
    /// process can start in a directory it could no longer enter.
    fn run_shut_in(
        &self,
        lane: Lane,
        directory: &Path,
        (parent, own): (&str, &str),
        arguments: &[&str],
    ) -> String {
        let mut shell = Command::new("sh");
        shell
            .args([
                "-c",
                r#"chmod "$1" .. && chmod "$2" . && shift 2 && exec "$@""#,
                "sh",
            ])
            .args([parent, own])
            .args(self.arguments(lane, arguments))
            .current_dir(directory);
        answer(shell, lane)
    }
}

fn answer(mut command: Command, lane: Lane) -> String {
    let limit = match lane {
        Lane::Interpreted => INTERPRETED,
        Lane::Native => NATIVE,
    };
    let mut child = command
        .env_remove("RUST_MIN_STACK")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn a row");
    let started = Instant::now();
    // A row prints a few lines, so neither pipe can fill before it exits.
    while child.try_wait().unwrap().is_none() {
        if started.elapsed() > limit {
            let _ = child.kill();
            let _ = child.wait();
            return format!("no answer in {limit:?}");
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    let output = child.wait_with_output().unwrap();
    let stdout = String::from_utf8_lossy(&output.stdout);
    if output.status.success() {
        stdout.into_owned()
    } else {
        let stderr = String::from_utf8_lossy(&output.stderr);
        format!("{stdout}{}: {stderr}", output.status)
    }
}

/// What a program whose root cannot be held answers: status 1, no output and
/// one line naming the reason.
fn refused(lane: Lane, reason: &str) -> String {
    let prefix = match lane {
        Lane::Interpreted => "error[X0011]: ken run",
        Lane::Native => "ken native",
    };
    format!("exit status: 1: {prefix}: filesystem capability root unavailable: {reason}\n")
}

/// Runs `job` on every item, three at a time, and fails with every complaint.
fn check_all<T: Sync>(items: &[T], job: impl Fn(&T) -> Vec<String> + Sync) {
    let next = AtomicUsize::new(0);
    let wrong = Mutex::new(Vec::new());
    std::thread::scope(|threads| {
        for _ in 0..3 {
            threads.spawn(|| {
                while let Some(item) = items.get(next.fetch_add(1, Ordering::Relaxed)) {
                    let found = job(item);
                    wrong.lock().unwrap().extend(found);
                }
            });
        }
    });
    let wrong = wrong.into_inner().unwrap();
    assert!(wrong.is_empty(), "wrong rows: {wrong:#?}");
}

fn differs(what: String, found: String, expected: String) -> Vec<String> {
    if found == expected {
        Vec::new()
    } else {
        vec![format!("{what}: {found:?}, not {expected:?}")]
    }
}

/// Promise class: durable invariant (ADR 0019 section 1, ADR 0017 section 3b
/// step 4).
///
/// MEASURED: in both lanes, what `file_metadata` and then `change_mode` to 644
/// answer for each entry, and the entry's mode afterwards. CLAIMED: changing a
/// mode needs no permission on the entry and does not wait for a FIFO's
/// writer; a parent needs only search permission; no link is followed. THE
/// GAP: a swap of the entry between the open and the change is not raced.
#[test]
fn change_mode_holds_an_entry_without_reading_it() {
    let program = Program::rooted(None, PROBE);
    // The path, the answer, an entry to look at afterwards and its mode.
    let rows = [
        ("fifo", "KFifo done", "fifo", 0o644),
        ("sealed", "KFile done", "sealed", 0o644),
        ("unlisted", "KDirectory done", "unlisted", 0o644),
        ("unlisted/", "KDirectory done", "unlisted", 0o644),
        ("d/f", "KFile done", "d/f", 0o644),
        ("d/f/", "NotDirectory NotDirectory", "d/f", 0o600),
        ("d/none", "NotFound NotFound", "d", 0o311),
        ("d/link", "KSymlink CapabilityDenied", "d/f", 0o600),
        ("link", "KSymlink CapabilityDenied", "plain", 0o600),
        ("link-dangling", "KSymlink CapabilityDenied", "plain", 0o600),
        ("link-dir", "KSymlink CapabilityDenied", "inner", 0o700),
        (
            "link-dir/",
            "CapabilityDenied CapabilityDenied",
            "inner",
            0o700,
        ),
        (
            "link-dir/f",
            "CapabilityDenied CapabilityDenied",
            "inner/f",
            0o600,
        ),
        ("shut/f", "PermissionDenied PermissionDenied", "shut", 0),
        (".", "KDirectory done", ".", 0o644),
    ];
    let jobs: Vec<_> = LANES
        .iter()
        .flat_map(|&lane| rows.iter().map(move |row| (lane, row)))
        .collect();
    check_all(&jobs, |&(lane, &(path, expected, entry, mode))| {
        let scratch = Scratch::new();
        let root = scratch.path();
        for directory in ["unlisted", "d", "inner", "shut"] {
            std::fs::create_dir(root.join(directory)).unwrap();
            set_mode(&root.join(directory), 0o700);
        }
        for file in ["sealed", "plain", "d/f", "inner/f", "shut/f"] {
            std::fs::write(root.join(file), b"hello").unwrap();
            set_mode(&root.join(file), 0o600);
        }
        mkfifo(&root.join("fifo"));
        for (target, link) in [
            ("plain", "link"),
            ("gone", "link-dangling"),
            ("inner", "link-dir"),
            ("f", "d/link"),
        ] {
            symlink(target, root.join(link)).unwrap();
        }
        for (entry, mode) in [
            ("fifo", 0o600),
            ("sealed", 0),
            ("unlisted", 0o311),
            ("d", 0o311),
            ("shut", 0),
        ] {
            set_mode(&root.join(entry), mode);
        }
        let found = program.run(lane, root, &[path]);
        let mut wrong = differs(format!("{lane:?} {path}"), found, expected.into());
        // Without the last `.`, which cannot be looked up in a root of mode 644.
        let entry_path: PathBuf = root.join(entry).components().collect();
        wrong.extend(differs(
            format!("{lane:?} {path}, mode of {entry}"),
            format!("{:o}", mode_of(&entry_path)),
            format!("{mode:o}"),
        ));
        wrong
    });
}

/// Promise class: durable invariant (ADR 0017 section 3b step 4).
///
/// MEASURED: in both lanes, the answer of a program performing one path
/// operation on an entry of a mode-311 directory, and what is on disk
/// afterwards. CLAIMED: the walk needs only search permission on a parent, and
/// listing a directory still needs read permission on it. THE GAP: `d` is the
/// only parent, one level deep; that the walk treats every parent alike is not
/// measured.
#[test]
fn every_operation_works_below_a_directory_it_can_only_search() {
    // The procedure, its other arguments, the answer's type, then the entry,
    // and the name and content that differ on disk afterwards.
    let changes = [
        ("read_bytes", "path", "Bytes", "f", vec![]),
        (
            "write_file",
            "path CreatePolicy.CreateOrTruncate (bytes_encode \"new\")",
            "Unit",
            "f",
            vec![("f", Some("new"))],
        ),
        (
            "write_file",
            "path CreatePolicy.CreateNew (bytes_encode \"new\")",
            "Unit",
            "made",
            vec![("made", Some("new"))],
        ),
        (
            "append_file",
            "path (bytes_encode \"+\")",
            "Unit",
            "f",
            vec![("f", Some("was+"))],
        ),
        (
            "append_file",
            "path (bytes_encode \"+\")",
            "Unit",
            "made",
            vec![("made", Some("+"))],
        ),
        (
            "create_directory",
            "path",
            "Unit",
            "made",
            vec![("made", Some("directory"))],
        ),
        ("remove_file", "path", "Unit", "f", vec![("f", None)]),
        (
            "remove_directory",
            "False path",
            "Unit",
            "sub",
            vec![("sub", None)],
        ),
        (
            "remove_directory",
            "True path",
            "Unit",
            "tree",
            vec![("tree", None)],
        ),
        (
            "rename_file",
            "path (bytes_encode \"d/to\")",
            "Unit",
            "f",
            vec![("f", None), ("to", Some("was"))],
        ),
    ];
    let run = |program: &Program, path: &str, answer: &str, after: &[(&str, Option<&str>)]| {
        let mut wrong = Vec::new();
        for lane in LANES {
            let scratch = Scratch::new();
            let d = scratch.path().join("d");
            for directory in ["", "sub", "tree"] {
                std::fs::create_dir(d.join(directory)).unwrap();
            }
            std::fs::write(d.join("f"), b"was").unwrap();
            std::fs::write(d.join("tree/x"), b"was").unwrap();
            set_mode(&d, 0o311);
            let found = program.run(lane, scratch.path(), &[path]);
            wrong.extend(differs(format!("{lane:?} {path}"), found, answer.into()));
            set_mode(&d, 0o700);
            let mut left = BTreeMap::new();
            for entry in std::fs::read_dir(&d).unwrap() {
                let entry = entry.unwrap();
                let content = std::fs::read_to_string(entry.path());
                left.insert(
                    entry.file_name().into_string().unwrap(),
                    content.unwrap_or("directory".into()),
                );
            }
            let mut expected: BTreeMap<String, String> =
                [("f", "was"), ("sub", "directory"), ("tree", "directory")]
                    .map(|(name, content)| (name.into(), content.into()))
                    .into();
            for &(name, content) in after {
                match content {
                    Some(content) => drop(expected.insert(name.into(), content.into())),
                    None => drop(expected.remove(name)),
                }
            }
            if left != expected {
                wrong.push(format!("{lane:?} {path}: left {left:?}, not {expected:?}"));
            }
        }
        wrong
    };
    check_all(&changes, |(procedure, arguments, answer, entry, after)| {
        let program = one_operation(
            &format!("import Capability.Filesystem.Authority ({procedure})\n"),
            answer,
            &format!(
                "host_fs FullAccess (Result FileError {answer}) ({procedure} FullAccess cap {arguments})"
            ),
        );
        run(&program, &format!("d/{entry}"), "done", after)
            .into_iter()
            .map(|wrong| format!("{procedure} {arguments}: {wrong}"))
            .collect()
    });
    let listing = one_operation(
        LISTING,
        "ResourceBracketResult Unit Unit",
        "withDirectory FullAccess Unit Unit cap path (\\_. stop)",
    );
    check_all(
        &[("d/sub", "done"), ("d", "PermissionDenied")],
        |&(path, answer)| run(&listing, path, answer, &[]),
    );
}

/// Promise class: durable invariant (ADR 0019 section 3).
///
/// MEASURED: in both lanes, a program whose root is its working directory,
/// started where the directory or its parent has the given mode. CLAIMED: it
/// starts wherever the directory can be held, by `.` or by its path, and each
/// call then answers as the host does; otherwise it prints one line and exits
/// 1. THE GAP: a move of the directory between the two spellings is not raced.
#[test]
fn a_program_starts_in_a_directory_it_can_only_hold() {
    let program = Program::rooted(None, PROBE);
    let denied = "PermissionDenied PermissionDenied";
    // The parent's mode, the directory's, the path and the answer.
    let rows = [
        ("755", "311", "f", Some("KFile done")),
        ("755", "311", ".", Some("KDirectory done")),
        ("755", "444", "f", Some(denied)),
        ("755", "000", "f", Some(denied)),
        ("000", "755", "f", Some("KFile done")),
        ("444", "755", "f", Some("KFile done")),
        ("000", "444", "f", None),
    ];
    let jobs: Vec<_> = LANES
        .iter()
        .flat_map(|&lane| rows.iter().map(move |row| (lane, row)))
        .collect();
    check_all(&jobs, |&(lane, &(parent, own, path, expected))| {
        let scratch = Scratch::new();
        let directory = scratch.path().join("up/in");
        std::fs::create_dir_all(&directory).unwrap();
        std::fs::write(directory.join("f"), b"hello").unwrap();
        let found = program.run_shut_in(lane, &directory, (parent, own), &[path]);
        differs(
            format!("{lane:?} {path} in {parent}/{own}"),
            found,
            expected.map_or_else(
                || refused(lane, "Permission denied (os error 13)"),
                String::from,
            ),
        )
    });
}

/// Promise class: durable invariant (ADR 0019 section 3).
///
/// MEASURED: in both lanes, one program with an absolute declared root, run
/// with something different at that path each time. CLAIMED: an absolute root
/// does not depend on the working directory, is held without being read, and
/// must be a directory; when it cannot be held the program prints one line and
/// exits 1. The last row is the control for ownership: a file of another user
/// keeps its mode. THE GAP: a root on an unmounted automount point.
#[test]
fn an_absolute_root_is_held_or_refused_in_one_line() {
    let scratch = Scratch::new();
    let root = std::fs::canonicalize(scratch.path()).unwrap().join("root");
    let program = Program::rooted(Some(&root), PROBE);
    let directory = |mode: u32| {
        std::fs::create_dir(&root).unwrap();
        std::fs::write(root.join("f"), b"hello").unwrap();
        set_mode(&root, mode);
    };
    let clear = || {
        if std::fs::symlink_metadata(&root).is_ok_and(|found| found.is_dir()) {
            set_mode(&root, 0o700);
            std::fs::remove_dir_all(&root).unwrap();
        } else {
            let _ = std::fs::remove_file(&root);
        }
    };
    let mut wrong = Vec::new();
    for lane in LANES {
        let mut row = |what: &str, shut: (&str, &str), path: &str, expected: Result<&str, &str>| {
            let start = Scratch::new();
            let cwd = start.path().join("up/in");
            std::fs::create_dir_all(&cwd).unwrap();
            let found = program.run_shut_in(lane, &cwd, shut, &[path]);
            let expected = expected.map_or_else(|reason| refused(lane, reason), String::from);
            wrong.extend(differs(
                format!("{lane:?} {what} {shut:?}"),
                found,
                expected,
            ));
            clear();
        };
        let open = ("755", "755");
        for shut in [
            ("755", "311"),
            ("755", "000"),
            ("000", "755"),
            ("000", "444"),
        ] {
            directory(0o755);
            row("readable root", shut, "f", Ok("KFile done"));
        }
        directory(0o311);
        row("root of mode 311", open, "f", Ok("KFile done"));
        directory(0);
        row(
            "root of mode 000",
            open,
            "f",
            Ok("PermissionDenied PermissionDenied"),
        );
        row(
            "no root",
            open,
            "f",
            Err("No such file or directory (os error 2)"),
        );
        std::fs::write(&root, b"hello").unwrap();
        row(
            "file as root",
            open,
            "f",
            Err("Not a directory (os error 20)"),
        );
        mkfifo(&root);
        row(
            "FIFO as root",
            open,
            "f",
            Err("Not a directory (os error 20)"),
        );
        symlink("/etc", &root).unwrap();
        row(
            "link to /etc as root",
            open,
            "passwd",
            // EPERM: the file belongs to another user.
            Ok("KFile Other"),
        );
    }
    assert!(wrong.is_empty(), "wrong rows: {wrong:#?}");
}

/// Promise class: durable invariant (ADR 0019 section 3).
///
/// MEASURED: in both lanes, the status and output of a program whose declared
/// root is a missing directory under the user's home, and of one started in a
/// removed directory. CLAIMED: neither stops without saying why, and neither
/// prints more than one line. THE GAP: the reason's own wording is not pinned
/// for the home root, only that the lanes give the same one.
#[test]
fn a_program_that_cannot_start_says_why_in_one_line() {
    let missing = format!("~/ken-no-such-root-{}", std::process::id());
    let program = Program::rooted(Some(Path::new(&missing)), PROBE);
    let scratch = Scratch::new();
    let reasons = LANES.map(|lane| {
        let prefix = match lane {
            Lane::Interpreted => "exit status: 1: error[H0002]: ken run",
            Lane::Native => "exit status: 1: ken native",
        };
        let found = program.run(lane, scratch.path(), &["f"]);
        let reason = found
            .strip_prefix(&format!(
                "{prefix}: filesystem capability home root unavailable: "
            ))
            .unwrap_or_else(|| panic!("{lane:?}: {found:?}"));
        assert!(reason.len() > 1, "{lane:?}: {found:?}");
        assert_eq!(reason.find('\n'), Some(reason.len() - 1), "{lane:?}");
        reason.to_owned()
    });
    assert_eq!(reasons[0], reasons[1]);

    for (lane, expected) in [
        (
            Lane::Interpreted,
            "exit status: 1: error[C0021]: ken run: cannot read working directory: \
             No such file or directory (os error 2)\n",
        ),
        (
            Lane::Native,
            "exit status: 1: ken native: working directory unavailable\n",
        ),
    ] {
        let removed = scratch.path().join("removed");
        std::fs::create_dir(&removed).unwrap();
        let mut shell = Command::new("sh");
        shell
            .args(["-c", r#"rmdir "$PWD" && exec "$@""#, "sh"])
            .args(program.arguments(lane, &["f"]))
            .current_dir(&removed)
            .env("PWD", &removed);
        assert_eq!(answer(shell, lane), expected, "{lane:?}");
    }
}

/// Promise class: durable invariant (spec 38 section 1.13).
///
/// MEASURED: in both lanes, the exit status of a program that listens on, and
/// one that connects to, a Unix path in a mode-311 directory beneath the
/// declared root. CLAIMED: the socket walk needs only search permission on a
/// parent. THE GAP: the datagram operations share that walk and are not run.
#[test]
fn unix_sockets_work_below_a_directory_they_can_only_search() {
    let program = Program::new(include_str!("fixtures/rt_net_unix_root_scope.ken"));
    let jobs: Vec<_> = LANES
        .iter()
        .flat_map(|&lane| ["listen", "connect"].map(|operation| (lane, operation)))
        .collect();
    check_all(&jobs, |&(lane, operation)| {
        let scratch = Scratch::new();
        let start = std::fs::canonicalize(scratch.path()).unwrap();
        let directory = start.join("jail/d");
        std::fs::create_dir_all(&directory).unwrap();
        let address = directory.join("s");
        let _peer = (operation == "connect").then(|| UnixListener::bind(&address).unwrap());
        set_mode(&directory, 0o311);
        let found = program.run(lane, &start, &[operation, address.to_str().unwrap()]);
        differs(format!("{lane:?} {operation}"), found, String::new())
    });
}
