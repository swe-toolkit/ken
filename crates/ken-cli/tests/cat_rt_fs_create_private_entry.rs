//! RT-FS-CREATE-PRIVATE-ENTRY: `CreatePolicy.CreateNewPrivate` makes a file with the mode
//! 0600 and `create_private_directory` a directory with the mode 0700, in the call that
//! makes the entry. One Ken program performs every row, as `ken run` and as a native
//! artifact, each in its own child process, with its own umask and in a folder of its own.
#![cfg(target_os = "linux")]

use std::os::unix::fs::{symlink, MetadataExt, PermissionsExt};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

// An interpreted run takes a few seconds, checking included, and a native run a few
// milliseconds. The limit leaves room for a shared CI runner.
const LIMIT: Duration = Duration::from_secs(120);

const RESOURCE_PROFILE: &str = r#"{"runtime":{"invocation_epochs":18446744073709551615},"call_events":{"event_generations":18446744073709551615,"live_pending_slots":256},"invocation":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536},"persistent":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536}}"#;

/// The start of both programs. Each performs a step for every two arguments, a word and a
/// path, and prints a line. A private or a new entry is asked for by `private` and `new`,
/// where the kind is written out in the program, and by `chosen-private` and `chosen-new`,
/// where the program picks the policy when it runs. `IMPORTS` and `POLICY`, what is done with
/// links, are filled in.
const START: &str = r#"program capabilities FS FullAccess POLICY
import Capability.Console.Text (write)
import Capability.Process.Exit (host_bind, host_console, host_fs, host_pure)
import Core.Classes.LawfulClasses (bytes_deceq_eq)
import Data.Filesystem.Metadata (metadata_mode)
IMPORTS
fn t (text : String) : Bytes = bytes_encode text

fn is (step : Bytes) (name : String) : Bool = bytes_deceq_eq step (t name)

fn number (value : Int) : Bytes =
  match value {
    18 |-> t "18";
    256 |-> t "256";
    320 |-> t "320";
    384 |-> t "384";
    420 |-> t "420";
    438 |-> t "438";
    448 |-> t "448";
    493 |-> t "493";
    511 |-> t "511";
    _ |-> t "another number"
  }

fn cause_text (cause : IOError) : Bytes =
  match cause {
    IOError.NotFound |-> t "NotFound";
    IOError.PermissionDenied |-> t "PermissionDenied";
    IOError.CapabilityDenied |-> t "CapabilityDenied";
    IOError.BrokenPipe |-> t "BrokenPipe";
    IOError.Interrupted |-> t "Interrupted";
    IOError.AlreadyExists |-> t "AlreadyExists";
    IOError.InvalidInput |-> t "InvalidInput";
    IOError.IsDirectory |-> t "IsDirectory";
    IOError.NotDirectory |-> t "NotDirectory";
    IOError.NotEmpty |-> t "NotEmpty";
    IOError.Unsupported |-> t "Unsupported";
    IOError.Revoked |-> t "Revoked";
    IOError.Other code |-> bytes_concat (t "Other ") (number code)
  }

fn file_text (failure : FileError) : Bytes =
  match failure { MkFileError _ _ cause |-> cause_text cause }

fn mode_text (found : FileMetadata) : Bytes =
  match metadata_mode found { None |-> t "no mode"; Some mode |-> number mode }

proc say (text : Bytes) : HostIO FullAccess Unit visits [Console] =
  host_bind FullAccess (Result IOError Unit) Unit
    (host_console FullAccess (Result IOError Unit)
      (write ConsoleStream.Stdout (bytes_concat text (t "\n"))))
    (\_. host_pure FullAccess Unit MkUnit)

fn chosen (step : Bytes) : CreatePolicy =
  match is step "chosen-private" {
    True |-> CreatePolicy.CreateNewPrivate;
    False |-> CreatePolicy.CreateNew
  }
"#;

/// Makes files with `writeFile` and, for a word with `directory-`, directories. `mode` prints
/// the mode of an entry, and `content` a file's octets.
const NAMES: &str = r#"
proc making (cap : Cap FullAccess) (step : Bytes) (path : Bytes)
  : FS FullAccess (Result FileError Unit) visits [FS] =
  match is step "private" {
    True |-> writeFile cap path CreatePolicy.CreateNewPrivate (t "octets");
    False |-> match is step "new" {
      True |-> writeFile cap path CreatePolicy.CreateNew (t "octets");
      False |-> match is step "directory-private" {
        True |-> create_private_directory FullAccess cap path;
        False |-> match is step "directory-new" {
          True |-> create_directory FullAccess cap path;
          False |-> writeFile cap path (chosen step) (t "octets")
        }
      }
    }
  }

proc act (cap : Cap FullAccess) (step : Bytes) (path : Bytes)
  : HostIO FullAccess Unit visits [FS, Console] =
  match is step "mode" {
    True |->
      host_bind FullAccess (Result FileError FileMetadata) Unit
        (host_fs FullAccess (Result FileError FileMetadata) (file_metadata FullAccess cap path))
        (\found. say (match found {
          Err failure |-> file_text failure;
          Ok metadata |-> mode_text metadata
        }));
    False |-> match is step "content" {
      True |->
        host_bind FullAccess (Result FileError Bytes) Unit
          (host_fs FullAccess (Result FileError Bytes) (readFile FullAccess cap path))
          (\found. say (match found { Err failure |-> file_text failure; Ok text |-> text }));
      False |->
        host_bind FullAccess (Result FileError Unit) Unit
          (host_fs FullAccess (Result FileError Unit) (making cap step path))
          (\made. say (match made { Err failure |-> file_text failure; Ok _ |-> t "done" }))
    }
  }

proc steps (cap : Cap FullAccess) (arguments : List Bytes)
  : HostIO FullAccess ExitCode visits [FS, Console] =
  match arguments {
    Nil |-> host_pure FullAccess ExitCode ExitCode.Success;
    Cons step operands |-> match operands {
      Nil |-> host_pure FullAccess ExitCode (ExitCode.Failure 2);
      Cons path rest |->
        host_bind FullAccess Unit ExitCode (act cap step path) (\_. steps cap rest)
    }
  }

proc main (input : ProcessInput) (caps : ProgramCaps FullAccess)
  : HostIO FullAccess ExitCode visits [FS, Console] =
  match caps {
    ProgramCaps.MkProgramCaps cap |->
      match input { MkProcessInput argv _ _ |-> steps cap argv }
  }
"#;

/// Makes files with `ResourceWriteCreate`, writes through the handle, and prints the mode
/// that the handle's metadata gives.
const HANDLES: &str = r#"
proc described (file : Resource ResourceKind.FsHandle) (written : Result ResourceError Unit)
  : HostIO FullAccess Bytes visits [FS] =
  match written {
    Err _ |-> host_pure FullAccess Bytes (t "not written");
    Ok _ |->
      host_bind FullAccess (Result ResourceError FileMetadata) Bytes (resourceMetadata FullAccess file)
        (\found. host_pure FullAccess Bytes
          (match found { Err _ |-> t "not described"; Ok metadata |-> mode_text metadata }))
  }

proc fill (buffer : BufferHandle) (file : Resource ResourceKind.FsHandle)
  : HostIO FullAccess (ResourceBodyResult Unit Bytes) visits [FS] =
  host_bind FullAccess (Result ResourceError Unit) (ResourceBodyResult Unit Bytes)
    (writeBytesAt FullAccess file (0 : Int) buffer (t "octets"))
    (\written. host_bind FullAccess Bytes (ResourceBodyResult Unit Bytes) (described file written)
      (\text. host_pure FullAccess (ResourceBodyResult Unit Bytes) (ResourceBodyOk Unit Bytes text)))

proc opened (cap : Cap FullAccess) (buffer : BufferHandle) (step : Bytes) (path : Bytes)
  : HostIO FullAccess (Result FileError (ResourceBracketResult Unit Bytes)) visits [FS] =
  match is step "private" {
    True |-> withResource FullAccess Unit Bytes cap path
      (ResourceOpenMode.ResourceWriteCreate CreatePolicy.CreateNewPrivate) (fill buffer);
    False |-> withResource FullAccess Unit Bytes cap path
      (ResourceOpenMode.ResourceWriteCreate (chosen step)) (fill buffer)
  }

proc steps (cap : Cap FullAccess) (buffer : BufferHandle) (arguments : List Bytes)
  : HostIO FullAccess Unit visits [FS, Console] =
  match arguments {
    Nil |-> host_pure FullAccess Unit MkUnit;
    Cons step operands |-> match operands {
      Nil |-> host_pure FullAccess Unit MkUnit;
      Cons path rest |->
        host_bind FullAccess (Result FileError (ResourceBracketResult Unit Bytes)) Unit
          (opened cap buffer step path)
          (\outcome. host_bind FullAccess Unit Unit
            (say (match outcome {
              Err failure |-> file_text failure;
              Ok (ResourceBracketOk text) |-> text;
              Ok other |-> t "bracket error"
            }))
            (\_. steps cap buffer rest))
    }
  }

proc in_buffer (cap : Cap FullAccess) (arguments : List Bytes) (buffer : BufferHandle)
  : HostIO FullAccess (ResourceBodyResult Unit Unit) visits [FS, Console] =
  host_bind FullAccess Unit (ResourceBodyResult Unit Unit) (steps cap buffer arguments)
    (\done. host_pure FullAccess (ResourceBodyResult Unit Unit) (ResourceBodyOk Unit Unit done))

proc main (input : ProcessInput) (caps : ProgramCaps FullAccess)
  : HostIO FullAccess ExitCode visits [FS, Console] =
  match caps {
    ProgramCaps.MkProgramCaps cap |->
      match input {
        MkProcessInput argv _ _ |->
          host_bind FullAccess (Result ResourceError (ResourceBracketResult Unit Unit)) ExitCode
            (withBuffer FullAccess Unit Unit (64 : Int) (in_buffer cap argv))
            (\_. host_pure FullAccess ExitCode ExitCode.Success)
      }
  }
"#;

/// Which program performs the steps.
#[derive(Clone, Copy, Debug)]
enum By {
    Names,
    Handles,
}

impl By {
    fn source(self, policy: &str) -> String {
        let (imports, rest) = match self {
            By::Names => (
                "import Capability.Filesystem.Authority\n  (FS, create_directory, \
                 create_private_directory, file_metadata, readFile, writeFile)",
                NAMES,
            ),
            By::Handles => (
                "import Capability.System.Buffer (BufferHandle)\n\
                 import Capability.System.IO (writeBytesAt)\n\
                 import Capability.System.Resource\n  (ResourceBodyOk, ResourceBodyResult, \
                 ResourceBracketOk, ResourceBracketResult, resourceMetadata, withBuffer, \
                 withResource)",
                HANDLES,
            ),
        };
        let start = START.replace("IMPORTS", imports).replace("POLICY", policy);
        start + rest
    }

    /// The words that ask for a private entry and for another one, and whether they make a
    /// directory.
    fn ways(self) -> &'static [(&'static str, &'static str, bool)] {
        let files_and_directory = &[
            ("private", "new", false),
            ("chosen-private", "chosen-new", false),
            ("directory-private", "directory-new", true),
        ];
        match self {
            By::Names => files_and_directory,
            By::Handles => &files_and_directory[..2],
        }
    }

    /// What a step prints that has made an entry with this mode.
    fn made(self, mode: u32) -> String {
        match self {
            By::Names => "done".to_owned(),
            By::Handles => mode.to_string(),
        }
    }
}

/// A program, checked and built once for each policy.
struct Program {
    _build: tempfile::TempDir,
    source: PathBuf,
    artifact: PathBuf,
}

fn build(by: By, policy: &str) -> Program {
    // Inside the checkout, so the program resolves the catalog.
    let build = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    let source = build.path().join("private.ken");
    std::fs::write(&source, by.source(policy)).unwrap();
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

/// Each lane's command, to which a test adds its steps.
fn lanes(by: By, follows: bool) -> [(&'static str, Command); 2] {
    static BUILT: [[OnceLock<Program>; 2]; 2] = [const { [const { OnceLock::new() }; 2] }; 2];
    let policy = if follows { "FollowWithinScope" } else { "" };
    let program = BUILT[by as usize][usize::from(follows)].get_or_init(|| build(by, policy));
    let mut interpreted = Command::new(env!("CARGO_BIN_EXE_ken"));
    interpreted.arg("run").arg(&program.source).arg("--");
    [
        ("interpreted", interpreted),
        ("native", Command::new(&program.artifact)),
    ]
}

/// Runs the steps, each `STEP PATH` with its answer, in each lane, with this umask, in a new
/// folder that `prepare` has filled. Then `see` gets the folder.
fn check(
    by: By,
    follows: bool,
    umask: libc::mode_t,
    filtered: bool,
    prepare: impl Fn(&Path),
    steps: &[(String, String)],
    see: impl Fn(&str, &Path),
) {
    for (lane, mut command) in lanes(by, follows) {
        let top = tempfile::tempdir().unwrap();
        let root = top.path().join("root");
        std::fs::create_dir(&root).unwrap();
        prepare(&root);
        for (step, _) in steps {
            command.args(step.split(' '));
        }
        command
            .current_dir(&root)
            .env_remove("RUST_MIN_STACK")
            // The compiler's own folder is made with a wide mode, which the filter refuses.
            .env("KEN_MODULE_CACHE", "off")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        // SAFETY: the closure only makes system calls, on data that it owns or borrows.
        unsafe {
            command.pre_exec(move || {
                libc::umask(umask);
                if filtered {
                    filter::only_private_creations()?;
                }
                Ok(())
            })
        };
        let mut child = command.spawn().unwrap();
        let started = Instant::now();
        // A run prints a few hundred octets, so neither pipe can fill first.
        while child.try_wait().unwrap().is_none() {
            if started.elapsed() > LIMIT {
                let _ = child.kill();
                let _ = child.wait();
                panic!("{lane}: no end after {LIMIT:?}");
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        let output = child.wait_with_output().unwrap();
        let complaint = String::from_utf8_lossy(&output.stderr);
        assert!(output.status.success(), "{lane}: {complaint}");
        let printed = String::from_utf8(output.stdout).unwrap();
        let found: Vec<(&str, &str)> = steps
            .iter()
            .map(|(step, _)| step.as_str())
            .zip(printed.lines().chain(std::iter::repeat("nothing")))
            .collect();
        let expected: Vec<(&str, &str)> = steps
            .iter()
            .map(|(step, answer)| (step.as_str(), answer.as_str()))
            .collect();
        assert_eq!(found, expected, "{lane}, umask {umask:o}");
        assert_eq!(printed.lines().count(), steps.len(), "{lane}: {printed}");
        see(lane, &root);
    }
}

fn step(step: &str, answer: impl ToString) -> (String, String) {
    (step.to_owned(), answer.to_string())
}

fn mode_of(path: &Path) -> u32 {
    std::fs::symlink_metadata(path).unwrap().mode() & 0o7777
}

fn mode_for(directory: bool, private: bool) -> u32 {
    match (directory, private) {
        (false, true) => 0o600,
        (true, true) => 0o700,
        (false, false) => 0o666,
        (true, false) => 0o777,
    }
}

/// AC-1. MEASURED: in both lanes and with the umasks 0, 022 and 0277, the mode of a private
/// and of another entry, with the policy written out and picked at run time: what the
/// handle's metadata, the metadata of the path and the system say, and a file's octets.
/// CLAIMED: a private entry has 0600 or 0700 less the umask, and every other creation keeps
/// 0666 and 0777. THE GAP: the mode that an entry has in the end does not tell how it got it;
/// the rows with the filter do.
fn modes_are_those_of_the_kind(by: By) {
    for umask in [0, 0o022, 0o277] {
        let mut steps = Vec::new();
        let mut modes = Vec::new();
        for (private, new, directory) in by.ways() {
            for (word, is_private) in [(private, true), (new, false)] {
                let mode = mode_for(*directory, is_private) & !umask;
                steps.push(step(&format!("{word} {word}"), by.made(mode)));
                modes.push((*word, *directory, mode));
            }
        }
        if let By::Names = by {
            for (word, directory, mode) in &modes {
                steps.push(step(&format!("mode {word}"), mode));
                if !directory {
                    steps.push(step(&format!("content {word}"), "octets"));
                }
            }
        }
        check(
            by,
            false,
            umask,
            false,
            |_| (),
            &steps,
            |lane, root| {
                for (name, directory, mode) in &modes {
                    let path = root.join(name);
                    assert_eq!(mode_of(&path), *mode, "{lane}: {name}");
                    if *directory {
                        // So that the folder can be removed.
                        std::fs::set_permissions(path, PermissionsExt::from_mode(0o700)).unwrap();
                    } else {
                        assert_eq!(std::fs::read(path).unwrap(), b"octets", "{lane}: {name}");
                    }
                }
            },
        );
    }
}

/// Promise class: normative compatibility vector (spec 38 §1.3.1).
#[test]
fn a_private_file_or_directory_has_the_mode_of_its_owner_only() {
    modes_are_those_of_the_kind(By::Names);
}

/// Promise class: normative compatibility vector (spec 38 §1.3.1).
#[test]
fn a_private_file_opened_to_write_has_the_mode_of_its_owner_only() {
    modes_are_those_of_the_kind(By::Handles);
}

/// AC-3. MEASURED: under a filter that refuses to make an entry with a permission for its
/// group or for others, and refuses every call that changes a mode or the umask, each private
/// creation succeeds in both lanes and each other one fails with the filter's error. CLAIMED:
/// the mode is an argument of the call that makes the entry, so the entry is private from its
/// first moment. THE GAP: the filter knows the calls of 64-bit programs only.
#[cfg(target_arch = "x86_64")]
fn private_creations_pass_the_filter(by: By) {
    let mut steps = Vec::new();
    for (private, new, directory) in by.ways() {
        let made = by.made(mode_for(*directory, true));
        steps.push(step(&format!("{private} {private}"), made));
        // The control: the filter sees the wide mode of each other creation.
        let refused = format!("Other {}", libc::EXDEV);
        steps.push(step(&format!("{new} {new}"), refused));
    }
    let made = by.ways().len();
    check(
        by,
        false,
        0,
        true,
        |_| (),
        &steps,
        |lane, root| {
            assert_eq!(std::fs::read_dir(root).unwrap().count(), made, "{lane}");
        },
    );
}

/// Promise class: durable invariant (spec 38 §1.3.1).
#[cfg(target_arch = "x86_64")]
#[test]
fn a_private_file_or_directory_is_never_open_to_others() {
    private_creations_pass_the_filter(By::Names);
}

/// Promise class: durable invariant (spec 38 §1.3.1).
#[cfg(target_arch = "x86_64")]
#[test]
fn a_private_file_opened_to_write_is_never_open_to_others() {
    private_creations_pass_the_filter(By::Handles);
}

/// AC-2. MEASURED: in both lanes, the answer to each private creation, and to another one, at
/// a name that a file, a directory or a dangling link has, below a folder that is not there,
/// and below a link that leads out of the root; and that the entries are the same afterwards.
/// CLAIMED: a private creation never opens, changes, replaces or follows what is there. THE
/// GAP: an entry that appears during the call is left to the kernel's exclusive creation.
fn what_is_there_stays(by: By, follows: bool) {
    let mut steps = Vec::new();
    for word in by
        .ways()
        .iter()
        .flat_map(|(private, new, _)| [private, new])
    {
        for name in ["file", "folder", "dangling"] {
            steps.push(step(&format!("{word} {name}"), "AlreadyExists"));
        }
        steps.push(step(&format!("{word} none/x"), "NotFound"));
        steps.push(step(&format!("{word} out/x"), "CapabilityDenied"));
    }
    let prepare = |root: &Path| {
        std::fs::write(root.join("file"), "precious").unwrap();
        std::fs::set_permissions(root.join("file"), PermissionsExt::from_mode(0o644)).unwrap();
        std::fs::create_dir(root.join("folder")).unwrap();
        std::fs::write(root.join("folder/inner"), "inner").unwrap();
        symlink("missing", root.join("dangling")).unwrap();
        std::fs::create_dir(root.join("../outside")).unwrap();
        symlink("../outside", root.join("out")).unwrap();
    };
    check(by, follows, 0o022, false, prepare, &steps, |lane, root| {
        assert_eq!(
            std::fs::read(root.join("file")).unwrap(),
            b"precious",
            "{lane}"
        );
        assert_eq!(mode_of(&root.join("file")), 0o644, "{lane}");
        assert_eq!(std::fs::read(root.join("folder/inner")).unwrap(), b"inner");
        let link = std::fs::read_link(root.join("dangling")).unwrap();
        assert_eq!(link, Path::new("missing"), "{lane}");
        let count = |folder: &Path| std::fs::read_dir(folder).unwrap().count();
        assert_eq!(count(root), 4, "{lane}: an entry was made");
        assert_eq!(count(&root.join("folder")), 1, "{lane}");
        assert_eq!(count(&root.join("../outside")), 0, "{lane}");
    });
}

/// Promise class: durable invariant (spec 38 §1.3.1, §1.12).
#[test]
fn a_private_creation_leaves_what_is_there() {
    what_is_there_stays(By::Names, false);
}

/// Promise class: durable invariant (spec 38 §1.3.1, §1.12), where links are followed.
#[test]
fn a_private_creation_leaves_what_is_there_and_follows_no_last_link() {
    what_is_there_stays(By::Names, true);
}

/// Promise class: durable invariant (spec 38 §1.3.1, §1.12). A file that is there is not
/// opened: with the policy written out, a wrong number for the open mode in the native lane
/// would open it and answer success.
#[test]
fn a_private_open_leaves_what_is_there() {
    what_is_there_stays(By::Handles, false);
}

/// Promise class: durable invariant (spec 38 §1.3.1, §1.12), where links are followed.
#[test]
fn a_private_open_leaves_what_is_there_and_follows_no_last_link() {
    what_is_there_stays(By::Handles, true);
}

/// Promise class: durable invariant (spec 38 §1.3.1).
///
/// MEASURED: the modes of private entries below a folder whose default access control list
/// gives everything to everybody, with the umask 0, beside a plain file that gets it.
/// CLAIMED: a default list cannot open a private entry. THE GAP: a file system without such
/// lists has no row; the test then says so.
#[test]
fn a_default_access_list_does_not_open_a_private_entry() {
    let folder = tempfile::tempdir().unwrap();
    if let Err(error) = open_to_all_by_default(folder.path()) {
        eprintln!("skipped: no default access control lists here: {error}");
        return;
    }
    for by in [By::Names, By::Handles] {
        let mut steps = Vec::new();
        let mut modes = Vec::new();
        for (private, new, directory) in by.ways() {
            for (word, is_private) in [(private, true), (new, false)] {
                let mode = mode_for(*directory, is_private);
                steps.push(step(&format!("{word} open/{word}"), by.made(mode)));
                modes.push((*word, mode));
            }
        }
        let prepare = |root: &Path| {
            std::fs::create_dir(root.join("open")).unwrap();
            open_to_all_by_default(&root.join("open")).unwrap();
        };
        // The umask does not count below such a folder.
        check(by, false, 0o077, false, prepare, &steps, |lane, root| {
            for (name, mode) in &modes {
                let found = mode_of(&root.join("open").join(name));
                assert_eq!(found, *mode, "{lane}: {name}");
            }
        });
    }
}

/// Gives a folder the default access control list `rwx` for owner, group and others.
fn open_to_all_by_default(folder: &Path) -> std::io::Result<()> {
    let mut list = 2_u32.to_le_bytes().to_vec();
    for tag in [0x01_u16, 0x04, 0x20] {
        list.extend(tag.to_le_bytes());
        list.extend(7_u16.to_le_bytes());
        list.extend(u32::MAX.to_le_bytes());
    }
    let path = std::ffi::CString::new(folder.as_os_str().as_encoded_bytes()).unwrap();
    let name = c"system.posix_acl_default";
    // SAFETY: both strings end in a zero octet, and `list` has the length that is given.
    let done = unsafe {
        libc::setxattr(
            path.as_ptr(),
            name.as_ptr(),
            list.as_ptr().cast(),
            list.len(),
            0,
        )
    };
    match done {
        0 => Ok(()),
        _ => Err(std::io::Error::last_os_error()),
    }
}

/// A system call filter for this process and what it runs.
#[cfg(target_arch = "x86_64")]
mod filter {
    // Offsets in `seccomp_data`: the call's number, and the low half of an argument.
    const NUMBER: u32 = 0;
    const fn argument(index: u32) -> u32 {
        16 + 8 * index
    }

    // `O_TMPFILE` without `O_DIRECTORY`: that call has a mode as well.
    const CREATES: u32 = libc::O_CREAT as u32 | 0o20000000;
    const FOR_OTHERS: u32 = 0o077;
    const FCHMODAT2: libc::c_long = 452;

    /// What is refused outright. `openat2` has its mode in memory, where a filter cannot
    /// read it.
    const REFUSED: [libc::c_long; 13] = [
        libc::SYS_openat2,
        libc::SYS_creat,
        libc::SYS_mkdir,
        libc::SYS_mknod,
        libc::SYS_mknodat,
        libc::SYS_chmod,
        libc::SYS_fchmod,
        libc::SYS_fchmodat,
        FCHMODAT2,
        libc::SYS_umask,
        libc::SYS_setxattr,
        libc::SYS_lsetxattr,
        libc::SYS_fsetxattr,
    ];

    const fn load(offset: u32) -> libc::sock_filter {
        step(libc::BPF_LD | libc::BPF_W | libc::BPF_ABS, offset, 0, 0)
    }

    const fn step(code: u32, value: u32, yes: u8, no: u8) -> libc::sock_filter {
        libc::sock_filter {
            code: code as u16,
            jt: yes,
            jf: no,
            k: value,
        }
    }

    const IS: u32 = libc::BPF_JMP | libc::BPF_JEQ | libc::BPF_K;
    const HAS: u32 = libc::BPF_JMP | libc::BPF_JSET | libc::BPF_K;
    const ANSWER: u32 = libc::BPF_RET | libc::BPF_K;
    const REFUSE: libc::sock_filter =
        step(ANSWER, libc::SECCOMP_RET_ERRNO | libc::EXDEV as u32, 0, 0);
    const ALLOW: libc::sock_filter = step(ANSWER, libc::SECCOMP_RET_ALLOW, 0, 0);

    // For each refused call, a test and the refusal; then the four calls that are looked at.
    const LENGTH: usize = 1 + 2 * REFUSED.len() + 5 + 7 + 4 + 1;

    const fn program() -> [libc::sock_filter; LENGTH] {
        let mut all = [ALLOW; LENGTH];
        all[0] = load(NUMBER);
        let mut at = 1;
        let mut call = 0;
        while call < REFUSED.len() {
            all[at] = step(IS, REFUSED[call] as u32, 0, 1);
            all[at + 1] = REFUSE;
            at += 2;
            call += 1;
        }
        // open: refused if it can make a file.
        all[at] = step(IS, libc::SYS_open as u32, 0, 4);
        all[at + 1] = load(argument(1));
        all[at + 2] = step(HAS, CREATES, 0, 1);
        all[at + 3] = REFUSE;
        all[at + 4] = ALLOW;
        at += 5;
        // openat: refused if it can make a file that is not private.
        all[at] = step(IS, libc::SYS_openat as u32, 0, 6);
        all[at + 1] = load(argument(2));
        all[at + 2] = step(HAS, CREATES, 0, 3);
        all[at + 3] = load(argument(3));
        all[at + 4] = step(HAS, FOR_OTHERS, 0, 1);
        all[at + 5] = REFUSE;
        all[at + 6] = ALLOW;
        at += 7;
        // mkdirat: refused if the directory is not private.
        all[at] = step(IS, libc::SYS_mkdirat as u32, 0, 3);
        all[at + 1] = load(argument(2));
        all[at + 2] = step(HAS, FOR_OTHERS, 0, 1);
        all[at + 3] = REFUSE;
        all[at + 4] = ALLOW;
        all
    }

    static PROGRAM: [libc::sock_filter; LENGTH] = program();

    pub fn only_private_creations() -> std::io::Result<()> {
        let filter = libc::sock_fprog {
            len: LENGTH as u16,
            filter: PROGRAM.as_ptr().cast_mut(),
        };
        // SAFETY: the kernel copies the filter, and does not write to it.
        let done = unsafe {
            libc::prctl(libc::PR_SET_NO_NEW_PRIVS, 1, 0, 0, 0) == 0
                && libc::prctl(libc::PR_SET_SECCOMP, libc::SECCOMP_MODE_FILTER, &filter) == 0
        };
        match done {
            true => Ok(()),
            false => Err(std::io::Error::last_os_error()),
        }
    }
}

#[cfg(not(target_arch = "x86_64"))]
mod filter {
    pub fn only_private_creations() -> std::io::Result<()> {
        Err(std::io::ErrorKind::Unsupported.into())
    }
}
