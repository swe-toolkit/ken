//! RT-FS-METADATA-OF-AN-OPEN-FILE: `resourceMetadata` describes a file that is
//! open to read or to write. Every program runs as `ken run` and as a native
//! artifact, each in its own child process and its own fresh tree.
#![cfg(target_os = "linux")]

use std::os::unix::fs::{symlink, MetadataExt};
use std::path::Path;
use std::process::Command;

const RESOURCE_PROFILE: &str = r#"{"runtime":{"invocation_epochs":18446744073709551615},"call_events":{"event_generations":18446744073709551615,"live_pending_slots":256},"invocation":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536},"persistent":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536}}"#;

const METADATA: &str = "ResourceOpenMode.ResourceMetadata";
const READ: &str = "ResourceOpenMode.ResourceRead";
/// Opens a file that is there without a change to it.
const WRITE: &str = "(ResourceOpenMode.ResourceWriteCreate CreatePolicy.CreateOrKeep)";

/// What every program shares: how it prints a record, and the `main` that runs
/// its own `perform` on the first argument. A record is one line with every
/// field in its order.
const SHARED: &str = r#"
fn joined (first : Bytes) (between : String) (rest : Bytes) : Bytes =
  bytes_concat first (bytes_concat (bytes_encode between) rest)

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

const five : Nat = Suc (Suc (Suc (Suc (Suc Zero))))

fn five_more (places : Nat) : Nat = Suc (Suc (Suc (Suc (Suc places))))

-- A time in nanoseconds has 19 digits.
fn number (value : Int) : Bytes = digits (five_more (five_more (five_more five))) value

fn optional (value : Option Int) : Bytes =
  match value { None |-> bytes_encode "-"; Some present |-> number present }

fn time (value : Option Instant) : Bytes =
  match value {
    None |-> bytes_encode "-";
    Some at |-> match at { Instant.MkInstant nanos |-> number nanos }
  }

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

fn record_text (found : FileMetadata) : Bytes =
  match found {
    FileMetadata.MkFileMetadata size kind mode links device_major device_minor inode
      modified changed accessed born owner group blocks block_size special_major special_minor |->
      joined (kind_text kind) " " (joined (optional inode) " " (joined (number size) " "
        (joined (optional links) " " (joined (optional mode) " "
          (joined (number device_major) " " (joined (number device_minor) " "
            (joined (time modified) " " (joined (time changed) " "
              (joined (time accessed) " " (joined (time born) " "
                (joined (optional owner) " " (joined (optional group) " "
                  (joined (optional blocks) " " (joined (number block_size) " "
                    (joined (optional special_major) " "
                      (optional special_minor))))))))))))))))
  }

fn resource_error_text (error : ResourceError) : Bytes =
  match error {
    ResourceError.Closed |-> bytes_encode "Closed";
    ResourceError.RightNotHeld _ _ |-> bytes_encode "RightNotHeld";
    ResourceError.ResourceHostIO _ |-> bytes_encode "ResourceHostIO";
    ResourceError.MalformedResource |-> bytes_encode "MalformedResource";
    ResourceError.ReleaseFailed _ _ _ |-> bytes_encode "ReleaseFailed";
    ResourceError.ResourceKindMismatch _ _ |-> bytes_encode "ResourceKindMismatch";
    ResourceError.BufferLimit |-> bytes_encode "BufferLimit";
    ResourceError.AllocationFailed |-> bytes_encode "AllocationFailed";
    ResourceError.InvalidOffset |-> bytes_encode "InvalidOffset";
    ResourceError.InvalidBounds |-> bytes_encode "InvalidBounds";
    ResourceError.NoProgress |-> bytes_encode "NoProgress";
    ResourceError.MappingLimit |-> bytes_encode "MappingLimit"
  }

fn held_text (answer : Result ResourceError FileMetadata) : Bytes =
  match answer { Err error |-> resource_error_text error; Ok found |-> record_text found }

fn named_text (answer : Result FileError FileMetadata) : Bytes =
  match answer { Err _ |-> bytes_encode "error"; Ok found |-> record_text found }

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

/// The text of a bracket whose body answers with a text.
const BRACKET_TEXT: &str = r#"
fn bracket_text (outcome : Result FileError (ResourceBracketResult Unit Bytes)) : Bytes =
  match outcome {
    Err _ |-> bytes_encode "not opened";
    Ok (ResourceBracketOk text) |-> text;
    Ok other |-> bytes_encode "bracket error"
  }
"#;

/// Prints the record of the path, by its name.
const NAMED: &str = r#"
proc perform (cap : Cap FullAccess) (path : Bytes)
  : HostIO FullAccess ExitCode visits [FS, Console] =
  host_bind FullAccess (Result FileError FileMetadata) ExitCode
    (host_fs FullAccess (Result FileError FileMetadata) (file_metadata FullAccess cap path))
    (\answer. say (named_text answer))
"#;

/// Opens the path in `MODE` and prints the record of the open file.
const OPENED: &str = r#"
proc described (file : Resource ResourceKind.FsHandle)
  : HostIO FullAccess (ResourceBodyResult Unit Bytes) visits [FS] =
  host_bind FullAccess (Result ResourceError FileMetadata) (ResourceBodyResult Unit Bytes)
    (resourceMetadata FullAccess file)
    (\answer. host_pure FullAccess (ResourceBodyResult Unit Bytes)
      (ResourceBodyOk Unit Bytes (held_text answer)))

proc perform (cap : Cap FullAccess) (path : Bytes)
  : HostIO FullAccess ExitCode visits [FS, Console] =
  host_bind FullAccess (Result FileError (ResourceBracketResult Unit Bytes)) ExitCode
    (withResource FullAccess Unit Bytes cap path MODE described)
    (\outcome. say (bracket_text outcome))
"#;

/// Opens the path in `MODE`, gives its name to the file `other`, and prints the
/// record of the open file and then the one of the name.
const SWAPPED: &str = r#"
proc both_records (cap : Cap FullAccess) (path : Bytes) (file : Resource ResourceKind.FsHandle)
  : HostIO FullAccess (ResourceBodyResult Unit Bytes) visits [FS] =
  host_bind FullAccess (Result ResourceError FileMetadata) (ResourceBodyResult Unit Bytes)
    (resourceMetadata FullAccess file)
    (\held. host_bind FullAccess (Result FileError FileMetadata) (ResourceBodyResult Unit Bytes)
      (host_fs FullAccess (Result FileError FileMetadata) (file_metadata FullAccess cap path))
      (\named. host_pure FullAccess (ResourceBodyResult Unit Bytes)
        (ResourceBodyOk Unit Bytes (joined (held_text held) "\n" (named_text named)))))

proc swapped (cap : Cap FullAccess) (path : Bytes) (file : Resource ResourceKind.FsHandle)
  : HostIO FullAccess (ResourceBodyResult Unit Bytes) visits [FS] =
  host_bind FullAccess (Result FileError Unit) (ResourceBodyResult Unit Bytes)
    (host_fs FullAccess (Result FileError Unit)
      (rename_file FullAccess cap (bytes_encode "other") path))
    (\renamed. match renamed {
      Err _ |-> host_pure FullAccess (ResourceBodyResult Unit Bytes)
        (ResourceBodyErr Unit Bytes MkUnit);
      Ok _ |-> both_records cap path file
    })

proc perform (cap : Cap FullAccess) (path : Bytes)
  : HostIO FullAccess ExitCode visits [FS, Console] =
  host_bind FullAccess (Result FileError (ResourceBracketResult Unit Bytes)) ExitCode
    (withResource FullAccess Unit Bytes cap path MODE (swapped cap path))
    (\outcome. say (bracket_text outcome))
"#;

/// Keeps a file that was open in `MODE` until its bracket has ended, and asks
/// for its record then.
const KEPT: &str = r#"
proc after_bracket (bracket : ResourceBracketResult Unit (Resource ResourceKind.FsHandle))
  : HostIO FullAccess ExitCode visits [FS, Console] =
  match bracket {
    ResourceBracketOk file |->
      host_bind FullAccess (Result ResourceError FileMetadata) ExitCode
        (resourceMetadata FullAccess file)
        (\answer. say (held_text answer));
    ResourceBracketBodyError _ |-> say (bytes_encode "body error");
    ResourceBracketReleaseError _ |-> say (bytes_encode "release error");
    ResourceBracketBodyAndReleaseError _ _ |-> say (bytes_encode "both errors")
  }

proc perform (cap : Cap FullAccess) (path : Bytes)
  : HostIO FullAccess ExitCode visits [FS, Console] =
  host_bind FullAccess
    (Result FileError (ResourceBracketResult Unit (Resource ResourceKind.FsHandle))) ExitCode
    (withResource FullAccess Unit (Resource ResourceKind.FsHandle) cap path MODE
      (\file. host_pure FullAccess (ResourceBodyResult Unit (Resource ResourceKind.FsHandle))
        (ResourceBodyOk Unit (Resource ResourceKind.FsHandle) file)))
    (\outcome. match outcome {
      Err _ |-> say (bytes_encode "not opened");
      Ok bracket |-> after_bracket bracket
    })
"#;

/// A file `f` of 5 octets, a file `other` of 7, a directory, and a link to `f`.
fn tree() -> tempfile::TempDir {
    let root = tempfile::tempdir().unwrap();
    std::fs::write(root.path().join("f"), "hello").unwrap();
    std::fs::write(root.path().join("other"), "seven77").unwrap();
    std::fs::create_dir(root.path().join("d")).unwrap();
    symlink("f", root.path().join("link")).unwrap();
    root
}

/// Checks and builds `parts` with `mode` in place of `MODE`. The answer runs it
/// in one lane, in `root` and on `path`, and returns the lines it prints.
fn build(authority: &str, parts: &[&str], mode: &str) -> impl Fn(&str, &Path, &str) -> Vec<String> {
    let ken = env!("CARGO_BIN_EXE_ken");
    // Inside the checkout, so the program resolves the catalog.
    let build = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    let source = build.path().join("program.ken");
    let header = format!(
        "program capabilities FS FullAccess FollowWithinScope\n\
         import Capability.Console.Text (write)\n{authority}\
         import Capability.Process.Exit (host_bind, host_console, host_fs, host_pure)\n\
         import Capability.System.Resource\n  \
         (ResourceBodyErr, ResourceBodyOk, ResourceBodyResult,\n   \
         ResourceBracketBodyAndReleaseError, ResourceBracketBodyError, ResourceBracketOk,\n   \
         ResourceBracketReleaseError, ResourceBracketResult, resourceMetadata, withResource)\n"
    );
    let text = [&header, SHARED, &parts.concat()].concat();
    std::fs::write(&source, text.replace("MODE", mode)).unwrap();
    let profile = build.path().join("profile.json");
    std::fs::write(&profile, RESOURCE_PROFILE).unwrap();
    let built = Command::new(ken)
        .arg("native-build")
        .args([&source, &build.path().join("native"), &profile])
        .output()
        .unwrap();
    let complaint = String::from_utf8_lossy(&built.stderr);
    assert!(built.status.success(), "{mode}: {complaint}");
    let artifact = String::from_utf8(built.stdout).unwrap().trim().to_owned();
    let mode = mode.to_owned();
    move |lane, root, path| {
        let _ = &build;
        let mut command = if lane == "native" {
            Command::new(&artifact)
        } else {
            let mut command = Command::new(ken);
            command.arg("run").arg(&source).arg("--");
            command
        };
        let run = command
            .arg(path)
            .current_dir(root)
            .env_remove("RUST_MIN_STACK")
            .output()
            .unwrap();
        assert!(run.status.success(), "{lane} {mode} {path}: {run:?}");
        let text = String::from_utf8(run.stdout).unwrap();
        text.lines().map(str::to_owned).collect()
    }
}

const LANES: [&str; 2] = ["interpreted", "native"];
const BY_NAME: &str = "import Capability.Filesystem.Authority (file_metadata)\n";
const BY_NAME_AND_RENAME: &str =
    "import Capability.Filesystem.Authority (file_metadata, rename_file)\n";

/// The first fields of a record's line.
fn record(kind: &str, file: &std::fs::Metadata, links: u64) -> String {
    format!("{kind} {} {} {links} ", file.ino(), file.len())
}

/// Promise class: durable invariant (spec 38 §1.3.1 and §1.12).
///
/// MEASURED: in both lanes, all 17 fields of one file by its name, from an open
/// for metadata, from an open to read and from an open to write, each printed
/// by its own program on the same tree; and the kind, inode and size against
/// the host's own look. CLAIMED: an open file gives the record of the file that
/// the open leads to. For a link that is followed, that is not the record of
/// the name, which describes the link. THE GAP: no program reads or writes an
/// octet, since that can change the times.
#[test]
fn an_open_file_gives_the_record_of_an_open_for_metadata() {
    let programs = [
        ("by name", BY_NAME, NAMED, ""),
        ("for metadata", "", OPENED, METADATA),
        ("to read", "", OPENED, READ),
        ("to write", "", OPENED, WRITE),
    ];
    let built = std::thread::scope(|threads| {
        programs
            .map(|(name, authority, perform, mode)| {
                threads.spawn(move || (name, build(authority, &[BRACKET_TEXT, perform], mode)))
            })
            .map(|built| built.join().unwrap())
    });
    let root = tree();
    let mut wrong = Vec::new();
    for lane in LANES {
        for path in ["f", "link", "d"] {
            let file = std::fs::metadata(root.path().join(path)).unwrap();
            let kind = if path == "d" { "KDirectory" } else { "KFile" };
            let answers = built
                .each_ref()
                .map(|(_, run)| run(lane, root.path(), path));
            let [_, for_metadata, ..] = &answers;
            let [expected] = for_metadata.as_slice() else {
                panic!("{lane} {path}: one line, not {for_metadata:?}")
            };
            assert!(
                expected.starts_with(&record(kind, &file, file.nlink()))
                    && expected.split(' ').count() == 17,
                "precondition: {lane} {path}: {expected}"
            );
            for ((name, _), answer) in std::iter::zip(&built, &answers) {
                let right = match (*name, path) {
                    ("by name", "link") => answer[0].starts_with("KSymlink "),
                    // A directory cannot be opened to write.
                    ("to write", "d") => answer == &["not opened"],
                    _ => answer == for_metadata,
                };
                if !right {
                    wrong.push(format!("{lane} {path} {name}: {answer:?}, not {expected}"));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "wrong rows: {wrong:#?}");
}

/// Promise class: durable invariant (spec 38 §1.3.1).
///
/// MEASURED: in both lanes, the kind, inode, size and link count of an open
/// file and of its name, after the program itself gave the name to another
/// file. CLAIMED: the open file is asked, and not the name. THE GAP: the first
/// file has no name left; a file that still has another one is not tried.
#[test]
fn an_open_file_is_described_after_its_name_went_to_another() {
    std::thread::scope(|threads| {
        for mode in [READ, WRITE] {
            threads.spawn(move || {
                let run = build(BY_NAME_AND_RENAME, &[BRACKET_TEXT, SWAPPED], mode);
                for lane in LANES {
                    let root = tree();
                    let look = |name| std::fs::metadata(root.path().join(name)).unwrap();
                    let (held, other) = (look("f"), look("other"));
                    assert_ne!(held.ino(), other.ino(), "precondition: two files");
                    let lines = run(lane, root.path(), "f");
                    let expected = [record("KFile", &held, 0), record("KFile", &other, 1)];
                    assert!(
                        lines.len() == 2
                            && std::iter::zip(&lines, &expected).all(|(l, e)| l.starts_with(e)),
                        "{lane} {mode}: {lines:#?}, not {expected:#?}"
                    );
                }
            });
        }
    });
}

/// Promise class: durable invariant (spec 38 §1.3).
///
/// MEASURED: in both lanes, `Closed` for a file that was open to read or to
/// write and is asked after its bracket. CLAIMED: the metadata right does not
/// outlive the bracket. THE GAP: a file closed by an early `release` is not
/// tried here.
#[test]
fn a_file_that_is_closed_gives_no_record() {
    std::thread::scope(|threads| {
        for mode in [READ, WRITE] {
            threads.spawn(move || {
                let run = build("", &[KEPT], mode);
                let root = tree();
                for lane in LANES {
                    assert_eq!(run(lane, root.path(), "f"), ["Closed"], "{lane} {mode}");
                }
            });
        }
    });
}
