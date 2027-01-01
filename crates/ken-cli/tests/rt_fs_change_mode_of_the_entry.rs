//! RT-FS-CHANGE-MODE-OF-THE-ENTRY and RT-FS-CHANGE-MODE-OF-THE-ROOT: what a last
//! `/.` asks for, that `change_entry_mode` never follows a last link, and that both
//! changes act on the root. One Ken program performs every row, as `ken run` and as
//! a native artifact, each in its own child process under a deadline.
#![cfg(target_os = "linux")]

use std::os::unix::fs::{symlink, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

// Locally an interpreted run took a few seconds, checking included, and a native
// run a few milliseconds. The limit leaves room for a shared CI runner.
const LIMIT: Duration = Duration::from_secs(60);

const RESOURCE_PROFILE: &str = r#"{"runtime":{"invocation_epochs":18446744073709551615},"call_events":{"event_generations":18446744073709551615,"live_pending_slots":256},"invocation":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536},"persistent":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536}}"#;

/// Arguments are pairs of an operation and a path, and each pair prints a line.
/// `cd` opens a directory, `set` changes the mode to 711, `read` reads a file,
/// `append` appends an octet, `inspect` opens for metadata and `describe` asks for
/// it by name. `entry` changes the mode of the entry itself to 711. `close_all` changes
/// the mode to 0, `set_a_time` sets both times to now, and `which_mode_` tells 711 and 0
/// from any other mode. Each name has its own length. `POLICY` stands for what is done
/// with links, and `FullAccess` for the authority.
const PROGRAM: &str = r#"program capabilities FS FullAccess POLICY
import Capability.Console.Text (write)
import Capability.Filesystem.Authority
  (append_file, change_entry_mode, change_mode, file_metadata, read_bytes, set_times,
   withDirectory)
import Capability.Process.Exit (host_bind, host_console, host_fs, host_pure)
import Capability.System.Resource
  (ResourceBodyOk, ResourceBodyResult, ResourceBracketResult, withResource)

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
    IOError.Other _ |-> "Other\n"
  }

fn failure_text (failure : FileError) : String =
  match failure { MkFileError _ _ cause |-> cause_text cause }

const finished : HostIO FullAccess (ResourceBodyResult Unit Unit) =
  host_pure FullAccess (ResourceBodyResult Unit Unit) (ResourceBodyOk Unit Unit MkUnit)

fn bracket_text (outcome : Result FileError (ResourceBracketResult Unit Unit)) : String =
  match outcome { Err failure |-> failure_text failure; Ok _ |-> "done\n" }

fn unit_text (outcome : Result FileError Unit) : String =
  match outcome { Err failure |-> failure_text failure; Ok _ |-> "done\n" }

proc enter (cap : Cap FullAccess) (path : Bytes) : HostIO FullAccess String visits [FS] =
  host_bind FullAccess (Result FileError (ResourceBracketResult Unit Unit)) String
    (withDirectory FullAccess Unit Unit cap path (\_. finished))
    (\outcome. host_pure FullAccess String (bracket_text outcome))

proc inspect (cap : Cap FullAccess) (path : Bytes) : HostIO FullAccess String visits [FS] =
  host_bind FullAccess (Result FileError (ResourceBracketResult Unit Unit)) String
    (withResource FullAccess Unit Unit cap path ResourceOpenMode.ResourceMetadata (\_. finished))
    (\outcome. host_pure FullAccess String (bracket_text outcome))

proc set (cap : Cap FullAccess) (path : Bytes) : HostIO FullAccess String visits [FS] =
  host_bind FullAccess (Result FileError Unit) String
    (host_fs FullAccess (Result FileError Unit) (change_mode FullAccess cap path (457 : Int)))
    (\outcome. host_pure FullAccess String (unit_text outcome))

proc close (cap : Cap FullAccess) (path : Bytes) : HostIO FullAccess String visits [FS] =
  host_bind FullAccess (Result FileError Unit) String
    (host_fs FullAccess (Result FileError Unit) (change_mode FullAccess cap path (0 : Int)))
    (\outcome. host_pure FullAccess String (unit_text outcome))

proc stamp (cap : Cap FullAccess) (path : Bytes) : HostIO FullAccess String visits [FS] =
  host_bind FullAccess (Result FileError Unit) String
    (host_fs FullAccess (Result FileError Unit)
      (set_times FullAccess cap path FileTime.Now FileTime.Now))
    (\outcome. host_pure FullAccess String (unit_text outcome))

proc set_entry (cap : Cap FullAccess) (path : Bytes) : HostIO FullAccess String visits [FS] =
  host_bind FullAccess (Result FileError Unit) String
    (host_fs FullAccess (Result FileError Unit) (change_entry_mode FullAccess cap path (457 : Int)))
    (\outcome. host_pure FullAccess String (unit_text outcome))

proc append (cap : Cap FullAccess) (path : Bytes) : HostIO FullAccess String visits [FS] =
  host_bind FullAccess (Result FileError Unit) String
    (host_fs FullAccess (Result FileError Unit) (append_file FullAccess cap path (bytes_encode "x")))
    (\outcome. host_pure FullAccess String (unit_text outcome))

proc read (cap : Cap FullAccess) (path : Bytes) : HostIO FullAccess String visits [FS] =
  host_bind FullAccess (Result FileError Bytes) String
    (host_fs FullAccess (Result FileError Bytes) (read_bytes FullAccess cap path))
    (\outcome. host_pure FullAccess String
      (match outcome { Err failure |-> failure_text failure; Ok _ |-> "done\n" }))

proc describe (cap : Cap FullAccess) (path : Bytes) : HostIO FullAccess String visits [FS] =
  host_bind FullAccess (Result FileError FileMetadata) String
    (host_fs FullAccess (Result FileError FileMetadata) (file_metadata FullAccess cap path))
    (\outcome. host_pure FullAccess String
      (match outcome { Err failure |-> failure_text failure; Ok _ |-> "done\n" }))

fn mode_of (metadata : FileMetadata) : Option Int =
  match metadata {
    FileMetadata.MkFileMetadata _ _ mode _ _ _ _ _ _ _ _ _ _ _ _ _ _ |-> mode
  }

fn mode_text (mode : Option Int) : String =
  match mode {
    None |-> "none\n";
    Some number |-> match eq_int number (457 : Int) {
      True |-> "711\n";
      False |-> match eq_int number (0 : Int) { True |-> "0\n"; False |-> "another\n" }
    }
  }

proc which (cap : Cap FullAccess) (path : Bytes) : HostIO FullAccess String visits [FS] =
  host_bind FullAccess (Result FileError FileMetadata) String
    (host_fs FullAccess (Result FileError FileMetadata) (file_metadata FullAccess cap path))
    (\outcome. host_pure FullAccess String
      (match outcome {
        Err failure |-> failure_text failure;
        Ok metadata |-> mode_text (mode_of metadata)
      }))

proc act (cap : Cap FullAccess) (operation : Int) (path : Bytes)
  : HostIO FullAccess String visits [FS] =
  match eq_int operation (2 : Int) {
    True |-> enter cap path;
    False |-> match eq_int operation (3 : Int) {
      True |-> set cap path;
      False |-> match eq_int operation (4 : Int) {
        True |-> read cap path;
        False |-> match eq_int operation (5 : Int) {
          True |-> set_entry cap path;
          False |-> match eq_int operation (6 : Int) {
            True |-> append cap path;
            False |-> match eq_int operation (7 : Int) {
              True |-> inspect cap path;
              False |-> match eq_int operation (8 : Int) {
                True |-> describe cap path;
                False |-> match eq_int operation (9 : Int) {
                  True |-> close cap path;
                  False |-> match eq_int operation (10 : Int) {
                    True |-> stamp cap path;
                    False |-> which cap path
                  }
                }
              }
            }
          }
        }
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
        host_bind FullAccess String ExitCode (act cap (bytes_length operation) path)
          (\text. host_bind FullAccess (Result IOError Unit) ExitCode
            (host_console FullAccess (Result IOError Unit)
              (write ConsoleStream.Stdout (bytes_encode text)))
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

/// The program, checked and built once for each policy and authority.
struct Program {
    _build: tempfile::TempDir,
    source: PathBuf,
    artifact: PathBuf,
}

fn build(authority: &str, policy: &str) -> Program {
    // Inside the checkout, so the program resolves the catalog.
    let build = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    let source = build.path().join("paths.ken");
    let program = PROGRAM
        .replace("FullAccess", authority)
        .replace("POLICY", policy);
    std::fs::write(&source, program).unwrap();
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

/// Each lane's command, to which a test adds its rows. The grant is full.
fn lanes(follows: bool) -> [(&'static str, Command); 2] {
    static BUILT: [OnceLock<Program>; 2] = [OnceLock::new(), OnceLock::new()];
    let policy = if follows { "FollowWithinScope" } else { "" };
    commands(BUILT[usize::from(follows)].get_or_init(|| build("FullAccess", policy)))
}

fn commands(program: &Program) -> [(&'static str, Command); 2] {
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

/// The modes of the directories, each named by its mode. The owner may search the
/// first three.
const MODES: [u32; 6] = [0o755, 0o300, 0o100, 0o400, 0o600, 0o000];

fn name(mode: u32) -> String {
    format!("{mode:03o}")
}

/// A directory of each mode, a file, and links to the directory that is closed.
fn entries() -> tempfile::TempDir {
    let scratch = tempfile::tempdir().unwrap();
    let root = scratch.path();
    for mode in MODES {
        std::fs::create_dir(root.join(name(mode))).unwrap();
        std::fs::set_permissions(root.join(name(mode)), PermissionsExt::from_mode(mode)).unwrap();
    }
    std::fs::write(root.join("file"), "before").unwrap();
    std::fs::set_permissions(root.join("file"), PermissionsExt::from_mode(0o640)).unwrap();
    for (target, link) in [
        ("000", "link"),
        ("000/.", "to-dot"),
        ("755/.", "to-open-dot"),
    ] {
        symlink(target, root.join(link)).unwrap();
    }
    // Without this a run as root would be refused nothing.
    assert_eq!(
        std::fs::metadata(root.join("000/."))
            .map(drop)
            .map_err(|error| error.kind()),
        Err(std::io::ErrorKind::PermissionDenied),
        "precondition: a directory of mode 000 may not be searched"
    );
    scratch
}

fn mode_of(root: &Path, entry: &str) -> u32 {
    let about = std::fs::symlink_metadata(root.join(entry)).unwrap();
    about.permissions().mode() & 0o7777
}

fn modes(root: &Path) -> [u32; 6] {
    MODES.map(|mode| mode_of(root, &name(mode)))
}

/// AC-4. Promise class: durable invariant (POSIX: a final `.` is looked up in the
/// directory before it).
///
/// MEASURED: in both lanes, for a directory of each mode, what each operation
/// answers for `d/.` and for `d/`, and the modes that the two changes leave; the
/// same for links to a closed directory, a file and a missing name. The answers
/// for `d/.` are the kernel's. CLAIMED: a last `/.` needs the right to search the
/// directory, in every operation that opens, describes or changes what the path
/// names, and `d/` does not. THE GAP: `ResourceWriteCreate` and `writeFile` go
/// through the same walk and have no row.
#[test]
fn a_last_dot_needs_the_right_to_search() {
    const REFUSED: &str = "PermissionDenied";
    for (lane, command) in lanes(true) {
        let scratch = entries();
        let root = scratch.path();
        let mut dotted = Vec::new();
        let mut slashed = Vec::new();
        for mode in MODES {
            let (may_read, may_search) = (mode & 0o400 != 0, mode & 0o100 != 0);
            let when = |allowed: bool, answer: &'static str| if allowed { answer } else { REFUSED };
            for (operation, dot, slash) in [
                ("describe", when(may_search, "done"), "done"),
                ("inspect", when(may_search, "done"), "done"),
                (
                    "cd",
                    when(may_search && may_read, "done"),
                    when(may_read, "done"),
                ),
                (
                    "read",
                    when(may_search && may_read, "IsDirectory"),
                    when(may_read, "IsDirectory"),
                ),
                ("append", when(may_search, "IsDirectory"), "IsDirectory"),
                ("set", when(may_search, "done"), "done"),
            ] {
                dotted.push((format!("{operation} {}/.", name(mode)), dot));
                slashed.push((format!("{operation} {}/", name(mode)), slash));
            }
        }
        for (row, answer) in [
            ("describe link/", "done"),
            ("describe link/.", REFUSED),
            ("describe link/.//", REFUSED),
            ("inspect link", "done"),
            ("inspect to-dot", REFUSED),
            ("inspect to-dot/", REFUSED),
            ("inspect to-open-dot", "done"),
            ("set link/.", REFUSED),
            ("set to-dot", REFUSED),
            ("describe file/.", "NotDirectory"),
            ("append file/.", "NotDirectory"),
            ("set file/.", "NotDirectory"),
            ("describe missing/.", "NotFound"),
            ("append missing/.", "NotFound"),
        ] {
            dotted.push((row.to_string(), answer));
        }
        fn borrowed<'a>(rows: &'a [(String, &'a str)]) -> Vec<(&'a str, &'a str)> {
            rows.iter()
                .map(|(row, answer)| (row.as_str(), *answer))
                .collect()
        }
        // The rows of `d/` change every mode, so they come second.
        let again = fresh(&command);
        check(lane, command, root, &borrowed(&dotted));
        assert_eq!(
            modes(root),
            [0o711, 0o711, 0o711, 0o400, 0o600, 0],
            "{lane}"
        );
        for mode in MODES {
            std::fs::set_permissions(root.join(name(mode)), PermissionsExt::from_mode(mode))
                .unwrap();
        }
        check(lane, again, root, &borrowed(&slashed));
        assert_eq!(modes(root), [0o711; 6], "{lane}");
        assert_eq!(
            std::fs::read_to_string(root.join("file")).unwrap(),
            "before",
            "{lane}"
        );
        assert_eq!(mode_of(root, "file"), 0o640, "{lane}");
    }
}

/// AC-1. Promise class: durable invariant (spec 38 §1.12).
///
/// MEASURED: in both lanes and under both policies, what `change_entry_mode` to 711
/// answers for each kind of entry and each ending of the name, and every mode
/// afterwards; beside it, `change_mode` on the same links. CLAIMED: it changes the
/// entry that the name ends at or nothing, and the policy decides only the links
/// before that. THE GAP: the last link is there from the start; the swap is in
/// `cat_coreutils_chmod`.
#[test]
fn only_the_entry_itself_changes_its_mode() {
    const NAMES: [&str; 5] = ["file", "folder", "folder/file", "fifo", "closed"];
    for follows in [true, false] {
        let policy = |followed: &'static str| {
            if follows {
                followed
            } else {
                "CapabilityDenied"
            }
        };
        for (lane, command) in lanes(follows) {
            let scratch = tempfile::tempdir().unwrap();
            let root = scratch.path();
            std::fs::create_dir(root.join("folder")).unwrap();
            std::fs::create_dir(root.join("closed")).unwrap();
            std::fs::write(root.join("file"), "before").unwrap();
            std::fs::write(root.join("folder/file"), "before").unwrap();
            let made = Command::new("mkfifo").arg(root.join("fifo")).status();
            assert!(made.unwrap().success(), "mkfifo");
            for (target, link) in [
                ("file", "to-file"),
                ("folder", "to-folder"),
                ("missing", "dangling"),
                ("folder/.", "to-dot"),
            ] {
                symlink(target, root.join(link)).unwrap();
            }
            let reset = |mode: u32| {
                for name in NAMES {
                    let path = root.join(name);
                    std::fs::set_permissions(path, PermissionsExt::from_mode(mode)).unwrap();
                }
                std::fs::set_permissions(root.join("closed"), PermissionsExt::from_mode(0))
                    .unwrap();
            };
            let seen = || NAMES.map(|name| mode_of(root, name));
            let run = |rows: &[(&str, &str)]| {
                check(lane, fresh(&command), root, rows);
            };
            reset(0o700);
            // Nothing here changes anything.
            run(&[
                ("entry to-file", "Unsupported"),
                ("entry to-folder", "Unsupported"),
                ("entry dangling", "Unsupported"),
                ("entry to-dot", "Unsupported"),
                ("entry to-folder/", "NotDirectory"),
                ("entry to-folder/.", "NotDirectory"),
                ("entry to-file/", "NotDirectory"),
                ("entry file/", "NotDirectory"),
                ("entry file/.", "NotDirectory"),
                ("entry missing", "NotFound"),
                ("entry closed/.", "PermissionDenied"),
                ("entry closed/file", "PermissionDenied"),
            ]);
            assert_eq!(
                seen(),
                [0o700, 0o700, 0o700, 0o700, 0],
                "{lane}, follows {follows}"
            );
            run(&[
                ("entry file", "done"),
                ("entry to-folder/file", policy("done")),
                ("entry folder", "done"),
                ("entry fifo", "done"),
                ("entry closed/", "done"),
            ]);
            let inner = if follows { 0o711 } else { 0o700 };
            assert_eq!(
                seen(),
                [0o711, 0o711, inner, 0o711, 0o711],
                "{lane}, follows {follows}"
            );
            // The neighbour: `change_mode` puts the same links to the policy.
            reset(0o700);
            run(&[
                ("set to-file", policy("done")),
                ("set to-folder", policy("done")),
                ("set dangling", policy("NotFound")),
            ]);
            assert_eq!(
                seen(),
                [inner, inner, 0o700, 0o700, 0],
                "{lane}, follows {follows}"
            );
            reset(0o700);
            run(&[("entry folder/.", "done")]);
            assert_eq!(
                seen(),
                [0o700, 0o711, 0o700, 0o700, 0],
                "{lane}, follows {follows}"
            );
        }
    }
}

/// A folder in a new folder, to be the root of a run. Dropping it opens the root
/// first, so that a test which fails leaves nothing that cannot be removed.
struct Root {
    scratch: tempfile::TempDir,
}

impl Root {
    /// The root is open, and holds a file, a folder, and two links back to the root.
    fn new() -> Root {
        let scratch = tempfile::tempdir().unwrap();
        let root = Root { scratch };
        std::fs::create_dir(root.path()).unwrap();
        std::fs::create_dir(root.path().join("folder")).unwrap();
        std::fs::write(root.path().join("file"), "before").unwrap();
        for (target, link) in [(".", "self"), ("..", "folder/up")] {
            symlink(target, root.path().join(link)).unwrap();
        }
        root.open();
        root
    }

    fn path(&self) -> PathBuf {
        self.scratch.path().join("root")
    }

    fn open(&self) {
        std::fs::set_permissions(self.path(), PermissionsExt::from_mode(0o755)).unwrap();
    }

    fn mode(&self) -> u32 {
        mode_of(self.scratch.path(), "root")
    }
}

impl Drop for Root {
    fn drop(&mut self) {
        let _ = std::fs::set_permissions(self.path(), PermissionsExt::from_mode(0o700));
    }
}

/// `command` again, without the rows that a run adds to it.
fn fresh(command: &Command) -> Command {
    let mut again = Command::new(command.get_program());
    again.args(command.get_args());
    again
}

/// RT-FS-CHANGE-MODE-OF-THE-ROOT AC-1. Promise class: durable invariant (spec 38
/// §1.12).
///
/// MEASURED: in both lanes and under both policies, for each spelling of the root and
/// for two links back to it, what `change_mode` and `change_entry_mode` answer, the
/// mode that the program then reads, and the mode that the test reads after the run;
/// the same for a grant that lacks the right to change a mode. CLAIMED: the root is
/// changed as any other entry is, a link to it is put to the policy, and the right is
/// asked for. THE GAP: two modes stand for all; `root_target_rows` in `ken-host` and
/// in `ken-interp` has others.
#[test]
fn the_root_changes_its_mode() {
    // Each change is undone before the next, so each is seen by itself.
    let mut spellings = vec![("which_mode_ .".to_owned(), "another")];
    for change in ["set", "entry"] {
        for name in ["", ".", "./.", "./"] {
            spellings.push((format!("{change} {name}"), "done"));
            spellings.push(("which_mode_ .".to_owned(), "711"));
            spellings.push((format!("close_all {name}"), "done"));
            spellings.push(("which_mode_ .".to_owned(), "0"));
        }
    }
    spellings.push(("entry .".to_owned(), "done"));
    let spellings: Vec<_> = spellings
        .iter()
        .map(|(row, answer)| (&**row, *answer))
        .collect();
    let mut runs = Vec::new();
    for (lane, command) in lanes(true) {
        runs.push((lane, fresh(&command), spellings.clone(), 0o711));
        for (entry, set) in [
            ("entry self", "set self"),
            ("entry folder/up", "set folder/up"),
        ] {
            let rows = vec![
                (entry, "Unsupported"),
                ("which_mode_ .", "another"),
                (set, "done"),
                ("which_mode_ .", "711"),
            ];
            runs.push((lane, fresh(&command), rows, 0o711));
        }
    }
    for (lane, command) in lanes(false) {
        runs.push((lane, fresh(&command), spellings.clone(), 0o711));
        let rows = vec![
            ("entry self", "Unsupported"),
            ("entry folder/up", "Unsupported"),
            ("set self", "CapabilityDenied"),
            ("set folder/up", "CapabilityDenied"),
        ];
        runs.push((lane, command, rows, 0o755));
    }
    let partial = build("ReadOnly", "FollowWithinScope");
    for (lane, command) in commands(&partial) {
        let refused = ["set .", "set ./.", "set self", "entry .", "close_all ."];
        let mut rows = refused.map(|row| (row, "CapabilityDenied")).to_vec();
        rows.push(("which_mode_ .", "another"));
        runs.push((lane, command, rows, 0o755));
    }
    for (lane, command, rows, mode) in runs {
        let root = Root::new();
        check(lane, command, &root.path(), &rows);
        assert_eq!(root.mode(), mode, "{lane}: {rows:?}");
    }
}

/// RT-FS-CHANGE-MODE-OF-THE-ROOT AC-2. Promise class: durable invariant (POSIX: a name
/// is looked up in a directory that may be searched; spec 38 §1.12: the root is held).
///
/// MEASURED: in both lanes, after a program has closed its own root, what each
/// operation answers for a file, a folder, a missing name, two links back to the root
/// and four spellings of the root; and that the program can open the root again. The
/// kernel is asked for the same names after the run. CLAIMED: a closed root refuses
/// every name in it, and the holder can always undo that. THE GAP: the operations that
/// make, remove or move an entry have no row.
#[test]
fn a_root_that_its_program_closes_refuses_every_name() {
    const REFUSED: &str = "PermissionDenied";
    const NAMES: [&str; 5] = ["file", "folder", "missing", "self", "folder/up"];
    let mut rows = vec![("close_all .".to_owned(), "done")];
    for name in NAMES {
        for operation in [
            "describe",
            "inspect",
            "cd",
            "read",
            "append",
            "set",
            "entry",
            "set_a_time",
        ] {
            rows.push((format!("{operation} {name}"), REFUSED));
        }
    }
    for name in ["", ".", "./.", "./"] {
        for (operation, answer) in [
            ("describe", "done"),
            ("inspect", "done"),
            ("cd", REFUSED),
            ("read", REFUSED),
            ("append", "InvalidInput"),
            ("set_a_time", "done"),
            ("which_mode_", "0"),
        ] {
            rows.push((format!("{operation} {name}"), answer));
        }
    }
    for (row, answer) in [
        ("set .", "done"),
        ("read file", "done"),
        ("append file", "done"),
        // Through a link the root can be closed, and not opened again.
        ("close_all self", "done"),
        ("set self", REFUSED),
        ("entry .", "done"),
        ("describe folder", "done"),
        ("close_all .", "done"),
    ] {
        rows.push((row.to_owned(), answer));
    }
    let rows: Vec<_> = rows.iter().map(|(row, answer)| (&**row, *answer)).collect();
    for (lane, command) in lanes(true) {
        let root = Root::new();
        check(lane, command, &root.path(), &rows);
        assert_eq!(root.mode(), 0, "{lane}");
        // Without this a run as root would be refused nothing.
        for name in NAMES {
            let asked = std::fs::symlink_metadata(root.path().join(name)).map(drop);
            assert_eq!(
                asked.map_err(|error| error.kind()),
                Err(std::io::ErrorKind::PermissionDenied),
                "precondition: a closed root hides {name}"
            );
        }
        root.open();
        let file = std::fs::read_to_string(root.path().join("file")).unwrap();
        assert_eq!(file, "beforex", "{lane}");
    }
}
