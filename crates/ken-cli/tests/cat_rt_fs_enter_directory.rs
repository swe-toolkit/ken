//! RT-FS-NAMES-FROM-AN-OPEN-FOLDER: `withCapabilityAt` and `withEntryCapabilityAt` open a
//! directory and give their body a capability at it. One Ken program performs every row, each
//! in its own child process and in a new folder. The rows stand in groups. Each group has a
//! test with `ken run`, and one test performs them all with a native program, whose build
//! takes most of the time.
//!
//! Which right each operation needs through such a capability is a row of `ken-host`, whose
//! dispatcher both lanes share.
#![cfg(target_os = "linux")]

use std::os::unix::fs::{symlink, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

// An interpreted run takes a few seconds, checking included, and a native run a few
// milliseconds. The limit leaves room for a shared CI runner.
const LIMIT: Duration = Duration::from_secs(120);

const RESOURCE_PROFILE: &str = r#"{"runtime":{"invocation_epochs":18446744073709551615},"call_events":{"event_generations":18446744073709551615,"live_pending_slots":256},"invocation":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536},"persistent":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536}}"#;

/// `FORM FOLDER SECOND STEP... after STEP...`: opens `FOLDER` with one of the two brackets,
/// `follow` or `entry`, and performs the first steps in its body. The body returns its
/// capability. A second bracket then opens `SECOND`, and the last steps are performed in it.
///
/// A step is four words, `WHO WHAT PATH OTHER`, and prints a line. `outer` is the
/// capability of the program, and after `after` that of the second bracket. `inner` is
/// always that of the first bracket. `POLICY` is what the grant does with links.
const PROGRAM: &str = r#"program capabilities FS FullAccess POLICY, Net Loopback, Process
import Capability.Console.Text (write)
import Capability.Filesystem.Authority
  (FS, change_mode, create_symbolic_link, file_metadata, read_bytes, rename_file, withCapabilityAt,
    withDirectory, withEntryCapabilityAt, write_file)
import Capability.Net.Stream (socket_ipv4, with_socket_listener)
import Capability.Process.Child (change_niceness)
import Capability.Process.Exit (host_bind, host_console, host_fs, host_pure)
import Capability.System.ErrorText (resource_io_error)
import Capability.System.IO (readDirectoryBatch)
import Capability.System.Resource
  (ResourceBodyResult, ResourceBracketBodyAndReleaseError, ResourceBracketBodyError,
    ResourceBracketOk, ResourceBracketReleaseError, ResourceBracketResult, resource_as_error)
import Core.Classes.LawfulClasses (bytes_deceq_eq)
import Data.Filesystem.Metadata (metadata_kind)
import Data.Vector.Vector (VCons, VNil)

data Kept = MkKept (Cap FullAccess) (List Bytes)

const Answer : Type = HostIO FullAccess Bytes

fn t (text : String) : Bytes = bytes_encode text

fn is (word : Bytes) (name : String) : Bool = bytes_deceq_eq word (t name)

fn say (text : Bytes) : Answer = host_pure FullAccess Bytes text

fn cause_text (cause : IOError) : Bytes =
  match cause {
    IOError.NotFound |-> t "NotFound";
    IOError.PermissionDenied |-> t "PermissionDenied";
    IOError.CapabilityDenied |-> t "CapabilityDenied";
    IOError.InvalidInput |-> t "InvalidInput";
    IOError.NotDirectory |-> t "NotDirectory";
    IOError.Unsupported |-> t "Unsupported";
    IOError.BrokenPipe |-> t "BrokenPipe";
    IOError.Interrupted |-> t "Interrupted";
    IOError.AlreadyExists |-> t "AlreadyExists";
    IOError.IsDirectory |-> t "IsDirectory";
    IOError.NotEmpty |-> t "NotEmpty";
    IOError.Revoked |-> t "Revoked";
    IOError.Other errno |-> t "Other"
  }

-- An error has to name the path as the step gave it.
fn refusal (path : Bytes) (problem : FileError) : Bytes =
  match problem {
    MkFileError _ operand cause |-> match operand {
      None |-> t "no path";
      Some named |-> match bytes_deceq_eq named path {
        True |-> cause_text cause;
        False |-> t "another path"
      }
    }
  }

fn done (path : Bytes) (answer : Result FileError Unit) : Bytes =
  match answer { Ok _ |-> t "done"; Err problem |-> refusal path problem }

fn resource_refusal (problem : ResourceError) : Bytes =
  match resource_io_error problem { None |-> t "no cause"; Some cause |-> cause_text cause }

fn kind_text (kind : FileKind) : Bytes =
  match kind {
    FileKind.KFile |-> t "file";
    FileKind.KDirectory |-> t "folder";
    FileKind.KSymlink |-> t "link";
    FileKind.KOther |-> t "other";
    FileKind.KFifo |-> t "other";
    FileKind.KSocket |-> t "other";
    FileKind.KBlockDevice |-> t "other";
    FileKind.KCharDevice |-> t "other"
  }

proc read_it (cap : Cap FullAccess) (path : Bytes) : Answer visits [FS] =
  host_bind FullAccess (Result FileError Bytes) Bytes
    (host_fs FullAccess (Result FileError Bytes) (read_bytes FullAccess cap path))
    (\answer. say (match answer { Ok text |-> text; Err problem |-> refusal path problem }))

proc kind_of (cap : Cap FullAccess) (path : Bytes) : Answer visits [FS] =
  host_bind FullAccess (Result FileError FileMetadata) Bytes
    (host_fs FullAccess (Result FileError FileMetadata) (file_metadata FullAccess cap path))
    (\answer. say (match answer {
      Ok metadata |-> kind_text (metadata_kind metadata);
      Err problem |-> refusal path problem
    }))

fn names_in (entries : List DirEntry) : Bytes =
  match entries {
    Nil |-> t "";
    Cons entry rest |-> match entry {
      DirEntry.MkDirEntry name _ |-> bytes_concat name (names_in rest)
    }
  }

fn batch_text (batch : Result ResourceError DirectoryProgress) : Bytes =
  match batch {
    Err problem |-> resource_refusal problem;
    Ok progress |-> match progress {
      DirectoryProgress.DirectoryEnd |-> t "nothing";
      DirectoryProgress.DirectoryEntries entries |-> names_in entries
    }
  }

fn bracket_text (bracket : ResourceBracketResult Bytes Bytes) : Bytes =
  match bracket {
    ResourceBracketOk text |-> text;
    ResourceBracketBodyError text |-> text;
    ResourceBracketReleaseError _ |-> t "not released";
    ResourceBracketBodyAndReleaseError _ _ |-> t "not released"
  }

proc list_it (cap : Cap FullAccess) (path : Bytes) : Answer visits [FS] =
  host_bind FullAccess (Result FileError (ResourceBracketResult Bytes Bytes)) Bytes
    (withDirectory FullAccess Bytes Bytes cap path
      (\folder. resource_as_error FullAccess Bytes
        (host_bind FullAccess (Result ResourceError DirectoryProgress) Bytes
          (readDirectoryBatch FullAccess folder)
          (\batch. say (batch_text batch)))))
    (\answer. say (match answer {
      Ok bracket |-> bracket_text bracket;
      Err problem |-> refusal path problem
    }))

proc unit_it (path : Bytes) (action : FS FullAccess (Result FileError Unit)) : Answer visits [FS] =
  host_bind FullAccess (Result FileError Unit) Bytes
    (host_fs FullAccess (Result FileError Unit) action)
    (\answer. say (done path answer))

proc nice (cap : Cap FullAccess) : Answer visits [Process] =
  host_bind FullAccess (Result ResourceError Unit) Bytes
    (change_niceness FullAccess cap (0 : Int))
    (\answer. say (match answer {
      Ok _ |-> t "done";
      Err problem |-> resource_refusal problem
    }))

proc listen (cap : Cap FullAccess) : Answer visits [Net] =
  host_bind FullAccess (Result ResourceError (ResourceBracketResult Bytes Bytes)) Bytes
    (with_socket_listener FullAccess Bytes Bytes cap
      (socket_ipv4
        (VCons UInt8 (Suc (Suc (Suc Zero))) (127 : UInt8)
          (VCons UInt8 (Suc (Suc Zero)) (0 : UInt8)
            (VCons UInt8 (Suc Zero) (0 : UInt8)
              (VCons UInt8 Zero (1 : UInt8) (VNil UInt8)))))
        (0 : UInt16))
      (\_. resource_as_error FullAccess Bytes (say (t "done"))))
    (\answer. say (match answer {
      Ok bracket |-> bracket_text bracket;
      Err problem |-> resource_refusal problem
    }))

-- A bracket inside the bracket. Its capability is used in it and after it.
proc nest (cap : Cap FullAccess) (path : Bytes) (name : Bytes) : Answer visits [FS] =
  host_bind FullAccess (Result FileError (ResourceBracketResult Kept Kept)) Bytes
    (withCapabilityAt FullAccess Kept Kept cap path
      (\deep. resource_as_error FullAccess Kept
        (host_bind FullAccess Bytes Kept (read_it deep name)
          (\text. host_pure FullAccess Kept (MkKept deep (Cons Bytes text (Nil Bytes)))))))
    (\answer. match answer {
      Err problem |-> say (refusal path problem);
      Ok bracket |-> match bracket {
        ResourceBracketBodyError kept |-> match kept {
          MkKept deep texts |->
            host_bind FullAccess Bytes Bytes (read_it deep name)
              (\late. say (match texts {
                Nil |-> t "nothing";
                Cons text _ |-> bytes_concat text (bytes_concat (t ", then ") late)
              }))
        };
        ResourceBracketOk _ |-> say (t "no");
        ResourceBracketReleaseError _ |-> say (t "not released");
        ResourceBracketBodyAndReleaseError _ _ |-> say (t "not released")
      }
    })

proc act (cap : Cap FullAccess) (what : Bytes) (path : Bytes) (other : Bytes)
  : Answer visits [FS, Net, Process] =
  match is what "read" {
    True |-> read_it cap path;
    False |-> match is what "kind" {
      True |-> kind_of cap path;
      False |-> match is what "list" {
        True |-> list_it cap path;
        False |-> match is what "nest" {
          True |-> nest cap path other;
          False |-> match is what "nice" {
            True |-> nice cap;
            False |-> match is what "listen" {
              True |-> listen cap;
              False |-> change cap what path other
            }
          }
        }
      }
    }
  }

proc change (cap : Cap FullAccess) (what : Bytes) (path : Bytes) (other : Bytes)
  : Answer visits [FS] =
  match is what "open_up" {
    True |-> unit_it path (change_mode FullAccess cap path (448 : Int));
    False |-> match is what "move" {
      True |-> unit_it path (rename_file FullAccess cap path other);
      False |-> match is what "link" {
        True |-> unit_it path (create_symbolic_link FullAccess cap other path);
        False |-> unit_it path (write_file FullAccess cap path CreatePolicy.CreateNew other)
      }
    }
  }

proc print (text : Bytes) : HostIO FullAccess (Result IOError Unit) visits [Console] =
  host_console FullAccess (Result IOError Unit)
    (write ConsoleStream.Stdout (bytes_concat text (t "\n")))

-- Up to `after`, whose own four words are left.
proc steps (outer : Cap FullAccess) (inner : Cap FullAccess) (arguments : List Bytes)
  : HostIO FullAccess (List Bytes) visits [FS, Net, Process, Console] =
  match arguments {
    Nil |-> host_pure FullAccess (List Bytes) (Nil Bytes);
    Cons who rest |-> match is who "after" {
      True |-> host_pure FullAccess (List Bytes) rest;
      False |-> match rest {
        Nil |-> host_pure FullAccess (List Bytes) (Nil Bytes);
        Cons what rest |-> match rest {
          Nil |-> host_pure FullAccess (List Bytes) (Nil Bytes);
          Cons path rest |-> match rest {
            Nil |-> host_pure FullAccess (List Bytes) (Nil Bytes);
            Cons other rest |->
              host_bind FullAccess Bytes (List Bytes)
                (match is who "outer" {
                  True |-> act outer what path other;
                  False |-> act inner what path other
                })
                (\text. host_bind FullAccess (Result IOError Unit) (List Bytes) (print text)
                  (\_. steps outer inner rest))
          }
        }
      }
    }
  }

proc first (cap : Cap FullAccess) (form : Bytes) (folder : Bytes) (rest : List Bytes)
  : HostIO FullAccess (Result FileError (ResourceBracketResult Kept Kept))
  visits [FS, Net, Process, Console] =
  match is form "follow" {
    True |-> withCapabilityAt FullAccess Kept Kept cap folder (\inner. body cap inner rest);
    False |-> withEntryCapabilityAt FullAccess Kept Kept cap folder (\inner. body cap inner rest)
  }

proc body (cap : Cap FullAccess) (inner : Cap FullAccess) (rest : List Bytes)
  : HostIO FullAccess (ResourceBodyResult Kept Kept) visits [FS, Net, Process, Console] =
  resource_as_error FullAccess Kept
    (host_bind FullAccess (List Bytes) Kept (steps cap inner rest)
      (\left. host_pure FullAccess Kept (MkKept inner left)))

-- The operation of an error of the bracket is that of reading a folder.
fn opening_refusal (path : Bytes) (problem : FileError) : Bytes =
  match problem {
    MkFileError operation _ _ |-> match operation {
      FileOperation.OpReadDirectory |-> bytes_concat (t "not entered: ") (refusal path problem);
      FileOperation.OpReadFile |-> t "of something else";
      FileOperation.OpWriteFile |-> t "of something else";
      FileOperation.OpAppendFile |-> t "of something else";
      FileOperation.OpMetadata |-> t "of something else";
      FileOperation.OpCreateDirectory |-> t "of something else";
      FileOperation.OpRemoveFile |-> t "of something else";
      FileOperation.OpRemoveDirectory |-> t "of something else";
      FileOperation.OpRename |-> t "of something else";
      FileOperation.OpChangeMode |-> t "of something else";
      FileOperation.OpReadLink |-> t "of something else";
      FileOperation.OpCreateSymbolicLink |-> t "of something else";
      FileOperation.OpCreateHardLink |-> t "of something else";
      FileOperation.OpSetTimes |-> t "of something else";
      FileOperation.OpChangeOwner |-> t "of something else"
    }
  }

fn ended (_result : Result IOError Unit) : HostIO FullAccess ExitCode =
  host_pure FullAccess ExitCode ExitCode.Success

proc second (cap : Cap FullAccess) (folder : Bytes) (kept : Kept)
  : HostIO FullAccess ExitCode visits [FS, Net, Process, Console] =
  match kept {
    MkKept inner left |->
      host_bind FullAccess (Result FileError (ResourceBracketResult Kept Kept)) ExitCode
        (withCapabilityAt FullAccess Kept Kept cap folder (\other. body other inner left))
        (\answer. match answer {
          Ok _ |-> host_pure FullAccess ExitCode ExitCode.Success;
          Err problem |->
            host_bind FullAccess (Result IOError Unit) ExitCode
              (print (opening_refusal folder problem)) ended
        })
  }

proc main (input : ProcessInput) (caps : ProgramCaps FullAccess)
  : HostIO FullAccess ExitCode visits [FS, Net, Process, Console] =
  match caps {
    ProgramCaps.MkProgramCaps cap |-> match input {
      MkProcessInput argv _ _ |-> match argv {
        Nil |-> host_pure FullAccess ExitCode (ExitCode.Failure 2);
        Cons form rest |-> match rest {
          Nil |-> host_pure FullAccess ExitCode (ExitCode.Failure 2);
          Cons folder rest |-> match rest {
            Nil |-> host_pure FullAccess ExitCode (ExitCode.Failure 2);
            Cons other rest |->
              host_bind FullAccess (Result FileError (ResourceBracketResult Kept Kept)) ExitCode
                (first cap form folder rest)
                (\answer. match answer {
                  Err problem |->
                    host_bind FullAccess (Result IOError Unit) ExitCode
                      (print (opening_refusal folder problem)) ended;
                  Ok bracket |-> match bracket {
                    ResourceBracketBodyError kept |-> second cap other kept;
                    ResourceBracketOk _ |-> host_pure FullAccess ExitCode (ExitCode.Failure 3);
                    ResourceBracketReleaseError _ |->
                      host_pure FullAccess ExitCode (ExitCode.Failure 3);
                    ResourceBracketBodyAndReleaseError _ _ |->
                      host_pure FullAccess ExitCode (ExitCode.Failure 3)
                  }
                })
          }
        }
      }
    }
  }
"#;

/// What the program's grant does with links.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Grant {
    Denies,
    Follows,
}

/// One run of the program in a new folder that `make` fills.
struct Row {
    grant: Grant,
    make: fn(&Path),
    /// `FORM FOLDER SECOND`.
    begin: String,
    /// Each step with its answer. A `~` is an empty word, and `after` has no answer. If the
    /// bracket is not entered there is no step, and only the answer to that.
    steps: Vec<(&'static str, &'static str)>,
}

fn row(begin: &str, steps: &[(&'static str, &'static str)]) -> Row {
    Row {
        grant: Grant::Follows,
        make: tree,
        begin: begin.to_owned(),
        steps: steps.to_vec(),
    }
}

/// Writes `program` as `enter.ken` to `folder`. That has to be inside the checkout, so that
/// the program resolves the catalog.
fn written(folder: &Path, program: &str) -> PathBuf {
    let source = folder.join("enter.ken");
    std::fs::write(&source, program).unwrap();
    source
}

/// Checks `program` in `folder` and gives its native build.
fn built(folder: &Path, program: &str) -> PathBuf {
    let source = written(folder, program);
    let profile = folder.join("profile.json");
    std::fs::write(&profile, RESOURCE_PROFILE).unwrap();
    let built = Command::new(env!("CARGO_BIN_EXE_ken"))
        .arg("native-build")
        .args([&source, &folder.join("native"), &profile])
        .output()
        .unwrap();
    let complaint = String::from_utf8_lossy(&built.stderr);
    assert!(built.status.success(), "{complaint}");
    PathBuf::from(String::from_utf8(built.stdout).unwrap().trim())
}

/// Runs the program with the words of `row`, and compares the lines that it prints.
fn compare(lane: &str, mut command: Command, row: &Row) {
    let folder = tempfile::tempdir().unwrap();
    (row.make)(folder.path());
    let words = row.steps.iter().map(|(step, _)| *step);
    for word in std::iter::once(&*row.begin)
        .chain(words.filter(|step| !step.is_empty()))
        .flat_map(|step| step.split(' '))
    {
        command.arg(if word == "~" { "" } else { word });
    }
    let mut child = command
        .current_dir(folder.path())
        .env_remove("RUST_MIN_STACK")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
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
    let complaint = String::from_utf8(output.stderr).unwrap();
    assert!(output.status.success(), "{lane}: {complaint}");
    let printed = String::from_utf8(output.stdout).unwrap();
    let told = row.steps.iter().filter(|(step, _)| *step != "after");
    let expected: Vec<(&str, &str)> = told.copied().collect();
    let found: Vec<(&str, &str)> = expected
        .iter()
        .map(|(step, _)| *step)
        .zip(printed.lines().chain(std::iter::repeat("nothing")))
        .collect();
    assert_eq!(found, expected, "{lane}: {}", row.begin);
    assert_eq!(printed.lines().count(), expected.len(), "{lane}: {printed}");
}

/// Performs `rows` with `ken run`.
fn interpreted(rows: &[Row]) {
    let folder = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    for row in rows {
        let policy = match row.grant {
            Grant::Denies => "",
            Grant::Follows => "FollowWithinScope",
        };
        let source = written(folder.path(), &PROGRAM.replace("POLICY", policy));
        let mut command = Command::new(env!("CARGO_BIN_EXE_ken"));
        command.arg("run").arg(&source).arg("--");
        compare("interpreted", command, row);
    }
}

/// AC-5. Promise class: durable invariant (38 §1.14.3).
///
/// MEASURED: every row of every group below whose grant follows links, performed by one
/// native program. CLAIMED: a native program gets the same answers as `ken run`. THE GAP:
/// the rows with a grant that denies links; how a native grant takes a link has rows with
/// every other operation on a path.
#[test]
fn a_native_program_gets_the_same_answers() {
    let build = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    let artifact = built(
        build.path(),
        &PROGRAM.replace("POLICY", "FollowWithinScope"),
    );
    let groups = [
        links_below_the_root(),
        an_opened_directory_that_moves(),
        final_links(),
        programs_and_sockets(),
        a_capability_after_its_bracket(),
        names_above_the_root(),
        a_closed_directory(),
        a_bracket_in_a_bracket(),
    ];
    for row in groups
        .iter()
        .flatten()
        .filter(|row| row.grant == Grant::Follows)
    {
        compare("native", Command::new(&artifact), row);
    }
}

/// `held` with `file`, `sub/file` and a link `link` to `target`; `target` with `file` and
/// `sub/file`; and `alias`, a link to `target`.
fn tree(root: &Path) {
    for folder in ["held/sub", "target/sub"] {
        std::fs::create_dir_all(root.join(folder)).unwrap();
    }
    for (path, text) in [
        ("held/file", "held"),
        ("held/sub/file", "below"),
        ("target/file", "target"),
        ("target/sub/file", "target below"),
    ] {
        std::fs::write(root.join(path), text).unwrap();
    }
    symlink("../target", root.join("held/link")).unwrap();
    symlink("target", root.join("alias")).unwrap();
}

/// `tree`, where nobody may read or search `held`.
fn closed(root: &Path) {
    tree(root);
    std::fs::set_permissions(root.join("held"), PermissionsExt::from_mode(0)).unwrap();
}

fn links_below_the_root() -> Vec<Row> {
    vec![row(
        "follow held target",
        &[
            ("inner read link/file ~", "CapabilityDenied"),
            ("outer read held/link/file ~", "target"),
            ("inner read sub/file ~", "below"),
            ("outer move held/sub held/was", "done"),
            ("outer link held/sub ../target", "done"),
            ("inner read sub/file ~", "CapabilityDenied"),
            ("inner list sub ~", "CapabilityDenied"),
            ("inner new sub/new text", "CapabilityDenied"),
            ("outer kind target/new ~", "NotFound"),
            ("inner kind sub ~", "link"),
            ("inner read was/file ~", "below"),
            ("outer read held/sub/file ~", "target"),
        ],
    )]
}

/// Seed `directory-bracket-refuses-links-below-its-root`. Promise class: durable invariant.
///
/// MEASURED: under a grant that follows links, the answer for a file behind a link in the
/// opened directory, through its capability and through the program's own; the same after a
/// directory in it was moved away and a link to another one put in its place; and that a file
/// there is neither read nor made. CLAIMED: no name leads the capability out of its directory
/// through a link, whenever the link came. THE GAP: each operation takes the same walk, but
/// only reading, describing, listing and making a file are asked here.
#[test]
fn a_link_below_the_root_is_refused() {
    interpreted(&links_below_the_root());
}

fn an_opened_directory_that_moves() -> Vec<Row> {
    vec![row(
        "follow held target",
        &[
            ("outer move held moved", "done"),
            ("outer link held target", "done"),
            ("inner read file ~", "held"),
            ("inner list sub ~", "file"),
            ("inner kind . ~", "folder"),
            ("inner new made here", "done"),
            ("outer read held/file ~", "target"),
            ("outer read moved/made ~", "here"),
        ],
    )]
}

/// Seed `directory-bracket-retains-open-directory-after-rename`. Promise class: durable
/// invariant.
///
/// MEASURED: what the capability reads and lists after its directory was renamed and a link
/// to another directory took the name, beside the program's own answer for that name. CLAIMED:
/// the root is the directory and not the name. THE GAP: the directory stays below the
/// program's own root; one that is moved out of it is not tried.
#[test]
fn the_root_stays_the_directory_that_was_opened() {
    interpreted(&an_opened_directory_that_moves());
}

fn final_links() -> Vec<Row> {
    const MISSING: &str = "not entered: NotFound";
    const NO_DIRECTORY: &str = "not entered: NotDirectory";
    const DENIED: &str = "not entered: CapabilityDenied";
    let mut rows = Vec::new();
    for (grant, form, link) in [
        (Grant::Follows, "follow", "target"),
        (Grant::Follows, "entry", NO_DIRECTORY),
        (Grant::Denies, "follow", DENIED),
        (Grant::Denies, "entry", NO_DIRECTORY),
    ] {
        for (folder, answer) in [
            ("held", "held"),
            ("alias", link),
            ("held/file", NO_DIRECTORY),
            ("held/none", MISSING),
        ] {
            let step = match answer.starts_with("not") {
                true => "",
                false => "inner read file ~",
            };
            rows.push(Row {
                grant,
                ..row(&format!("{form} {folder} target"), &[(step, answer)])
            });
        }
    }
    rows
}

/// Seed `directory-bracket-opening-forms-differ-on-a-final-link`. Promise class: durable
/// invariant.
///
/// MEASURED: under both grants and for both brackets, whether the body is entered or else the
/// error, for a directory, a link to one, a file and a missing name. The program looks at the
/// error's operation and path. CLAIMED: the two brackets differ only for a final link, which
/// one puts to the grant's policy and the other takes for no directory. THE GAP: a link in
/// the middle of the path has the rule of every other operation and no row here.
#[test]
fn the_two_brackets_differ_for_a_final_link() {
    interpreted(&final_links());
}

fn programs_and_sockets() -> Vec<Row> {
    vec![row(
        "follow held target",
        &[
            ("outer nice ~ ~", "done"),
            ("inner nice ~ ~", "CapabilityDenied"),
            ("outer listen ~ ~", "done"),
            ("inner listen ~ ~", "CapabilityDenied"),
        ],
    )]
}

/// Seed `directory-bracket-removes-execute-and-net`. Promise class: durable authority
/// invariant.
///
/// MEASURED: a change of the program's niceness by nothing, which needs the right to run
/// programs, and a listener on the loopback interface, through the program's capability and
/// through that of a directory. CLAIMED: the capability at a directory has neither the right
/// to run programs nor the grant for sockets. THE GAP: the start of a child asks for the same
/// right in the same place; `ken-host` has the row.
#[test]
fn the_body_can_neither_run_programs_nor_open_sockets() {
    interpreted(&programs_and_sockets());
}

fn a_capability_after_its_bracket() -> Vec<Row> {
    vec![row(
        "follow held target",
        &[
            ("inner read file ~", "held"),
            ("after", ""),
            ("inner read file ~", "Revoked"),
            ("inner kind . ~", "Revoked"),
            ("inner list . ~", "Revoked"),
            ("inner new made text", "Revoked"),
            ("inner move file gone", "Revoked"),
            ("inner open_up file ~", "Revoked"),
            ("inner link made file", "Revoked"),
            ("inner nest sub file", "Revoked"),
            ("inner nice ~ ~", "Revoked"),
            ("inner listen ~ ~", "Revoked"),
            ("outer read file ~", "target"),
            ("outer kind made ~", "NotFound"),
        ],
    )]
}

/// Seed `directory-bracket-revokes-returned-capability-after-slot-reuse`. Promise class:
/// durable invariant.
///
/// MEASURED: a capability that the body returned, used while a second bracket holds another
/// directory: for reading, describing, listing, making, moving, a mode, a link, another
/// bracket, a program and a socket; and the second capability beside it. CLAIMED: a
/// capability ends with its bracket for every operation and never stands for another
/// directory. THE GAP: that the second directory has the same place in the host's table is a
/// row of `ken-host`.
#[test]
fn a_capability_ends_with_its_bracket() {
    interpreted(&a_capability_after_its_bracket());
}

fn names_above_the_root() -> Vec<Row> {
    let mut rows = vec![
        row(
            "follow held target",
            &[
                ("inner kind . ~", "folder"),
                ("inner kind .. ~", "CapabilityDenied"),
                ("inner read ../target/file ~", "CapabilityDenied"),
                ("inner read sub/../file ~", "CapabilityDenied"),
                ("inner read /etc/passwd ~", "CapabilityDenied"),
                ("outer read target/file ~", "target"),
            ],
        ),
        row(
            "follow . target",
            &[
                ("inner kind . ~", "folder"),
                ("inner read held/file ~", "held"),
            ],
        ),
    ];
    for folder in ["..", "/", "held/.."] {
        let refused = [("", "not entered: CapabilityDenied")];
        rows.push(row(&format!("entry {folder} target"), &refused));
    }
    rows
}

/// Seed `directory-bracket-root-is-not-a-path-name`. Promise class: durable invariant.
///
/// MEASURED: `.`, `..`, a path through `..` and an absolute path through the capability at a
/// directory, beside the program's own; and a bracket at `.` and at names that no operation
/// takes. CLAIMED: the opened directory is the root for every name. THE GAP: a link's text
/// with `..` in it is in the first group.
#[test]
fn no_name_leads_above_the_root() {
    interpreted(&names_above_the_root());
}

fn a_closed_directory() -> Vec<Row> {
    // SAFETY: the call has no operand and cannot fail.
    let root = unsafe { libc::geteuid() } == 0;
    let steps = [
        ("inner read file ~", "PermissionDenied"),
        ("inner open_up . ~", "done"),
        ("inner read file ~", "held"),
        ("outer read held/file ~", "held"),
    ];
    ["follow held target", "entry held target"]
        .map(|begin| Row {
            make: closed,
            ..row(begin, &steps[usize::from(root)..])
        })
        .into()
}

/// Seed `directory-bracket-opens-mode-zero-folder`. Promise class: durable invariant.
///
/// MEASURED: for a directory of mode 000, with each bracket: a look into it, a new mode for
/// `.`, and the look again. CLAIMED: opening needs no permission on the directory itself. THE
/// GAP: if the test runs as root, the first look succeeds and shows nothing, so it is not
/// asked then.
#[test]
fn a_closed_directory_can_be_entered_and_opened_up() {
    interpreted(&a_closed_directory());
}

fn a_bracket_in_a_bracket() -> Vec<Row> {
    vec![row(
        "follow held target",
        &[
            ("inner nest sub file", "below, then Revoked"),
            ("inner read sub/file ~", "below"),
            ("inner nest held/sub file", "NotFound"),
            ("inner nest link file", "CapabilityDenied"),
            ("inner read file ~", "held"),
        ],
    )]
}

/// Seed `nested-directory-brackets-use-relative-roots`. Promise class: durable invariant.
///
/// MEASURED: a bracket opened through the capability of another one, with a path from there:
/// what it reads, what its capability answers after it, and that the outer one still works.
/// CLAIMED: each bracket starts from the capability that it is given and ends its own alone.
/// THE GAP: two levels.
#[test]
fn a_bracket_in_a_bracket_starts_from_its_directory() {
    interpreted(&a_bracket_in_a_bracket());
}

/// Opens and closes a bracket at `d` as often as the program's one argument is long, times a
/// hundred. Every body reads a file, and every other one then ends with an error. The exit
/// code is 0 if exactly the others ended well.
const MANY: &str = r#"program capabilities FS FullAccess
import Capability.Filesystem.Authority (read_bytes, withCapabilityAt)
import Capability.Process.Exit (host_bind, host_fs, host_pure)
import Capability.System.IO (Again, Done, Turn, loop_doublings, repeat_turns)
import Capability.System.Resource
  (ResourceBodyErr, ResourceBodyOk, ResourceBodyResult, ResourceBracketBodyAndReleaseError,
    ResourceBracketBodyError, ResourceBracketOk, ResourceBracketReleaseError,
    ResourceBracketResult)

data Count = MkCount Int Int

fn ending (left : Int) (read : Result FileError Bytes) : ResourceBodyResult Unit Unit =
  match read {
    Err _ |-> ResourceBodyErr Unit Unit MkUnit;
    Ok _ |-> match eq_int (mod_int left (2 : Int)) (0 : Int) {
      True |-> ResourceBodyOk Unit Unit MkUnit;
      False |-> ResourceBodyErr Unit Unit MkUnit
    }
  }

fn counted (left : Int) (good : Int)
  (opened : Result FileError (ResourceBracketResult Unit Unit)) : Turn Count Int =
  match opened {
    Err _ |-> Done Count Int good;
    Ok bracket |-> match bracket {
      ResourceBracketOk _ |->
        Again Count Int (MkCount (sub_int left (1 : Int)) (add_int good (1 : Int)));
      ResourceBracketBodyError _ |-> Again Count Int (MkCount (sub_int left (1 : Int)) good);
      ResourceBracketReleaseError _ |-> Done Count Int good;
      ResourceBracketBodyAndReleaseError _ _ |-> Done Count Int good
    }
  }

proc turn (cap : Cap FullAccess) (count : Count) : HostIO FullAccess (Turn Count Int) visits [FS] =
  match count {
    MkCount left good |-> match eq_int left (0 : Int) {
      True |-> host_pure FullAccess (Turn Count Int) (Done Count Int good);
      False |->
        host_bind FullAccess (Result FileError (ResourceBracketResult Unit Unit)) (Turn Count Int)
          (withCapabilityAt FullAccess Unit Unit cap (bytes_encode "d")
            (\inner. host_bind FullAccess (Result FileError Bytes) (ResourceBodyResult Unit Unit)
              (host_fs FullAccess (Result FileError Bytes)
                (read_bytes FullAccess inner (bytes_encode "f")))
              (\read. host_pure FullAccess (ResourceBodyResult Unit Unit) (ending left read))))
          (\opened. host_pure FullAccess (Turn Count Int) (counted left good opened))
    }
  }

fn good_ones (turn : Turn Count Int) : Int =
  match turn { Done good |-> good; Again _ |-> (0 : Int) }

proc main (input : ProcessInput) (caps : ProgramCaps FullAccess)
  : HostIO FullAccess ExitCode visits [FS] =
  match caps {
    ProgramCaps.MkProgramCaps cap |-> match input {
      MkProcessInput argv _ _ |-> match argv {
        Nil |-> host_pure FullAccess ExitCode (ExitCode.Failure 2);
        Cons word _ |->
          host_bind FullAccess (Turn Count Int) ExitCode
            (repeat_turns FullAccess Count Int (turn cap) loop_doublings
              (MkCount (mul_int (bytes_length word) (100 : Int)) (0 : Int)))
            (\end. host_pure FullAccess ExitCode
              (match eq_int (good_ones end) (mul_int (bytes_length word) (50 : Int)) {
                True |-> ExitCode.Success;
                False |-> ExitCode.Failure 1
              }))
      }
    }
  }
"#;

/// Promise class: durable invariant (38 §1.14.3).
///
/// MEASURED: in both lanes, 10,000 brackets in a row under a limit of 64 open files. The body
/// reads a file each time, and every other body ends with an error. CLAIMED: each bracket
/// closes its directory, whichever way its body ends. THE GAP: a body that the end of the
/// program cuts short is not here; the host closes everything then.
#[test]
fn ten_thousand_brackets_leave_nothing_open() {
    let build = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    let artifact = built(build.path(), MANY);
    let folder = tempfile::tempdir().unwrap();
    std::fs::create_dir(folder.path().join("d")).unwrap();
    std::fs::write(folder.path().join("d/f"), "text").unwrap();
    let source = build.path().join("enter.ken");
    let ken = Path::new(env!("CARGO_BIN_EXE_ken"));
    let interpreted = [ken, Path::new("run"), &source, Path::new("--")];
    for (lane, command) in [("interpreted", &interpreted[..]), ("native", &[&*artifact])] {
        let output = Command::new("/bin/sh")
            .args(["-c", "ulimit -n 64 && exec \"$@\"", "sh"])
            .args(command)
            .arg("x".repeat(100))
            .current_dir(folder.path())
            .env_remove("RUST_MIN_STACK")
            .stdin(Stdio::null())
            .output()
            .unwrap();
        let complaint = String::from_utf8_lossy(&output.stderr);
        assert!(
            output.status.success(),
            "{lane}: {}, {complaint}",
            output.status
        );
    }
}
