//! RT-FS-SET-TIMES: `set_times` and `set_entry_times` set the access and the modification
//! time of an entry, each left, given or now. One Ken program performs every row, as `ken
//! run` and as a native artifact, each in its own child process and in a new folder.
#![cfg(target_os = "linux")]

use std::ffi::CString;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{symlink, MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

#[cfg(target_arch = "x86_64")]
#[path = "support/name_swap.rs"]
mod name_swap;

// An interpreted run takes a few seconds, checking included, and a native run a few
// milliseconds. The limit leaves room for a shared CI runner.
const LIMIT: Duration = Duration::from_secs(120);

const RESOURCE_PROFILE: &str = r#"{"runtime":{"invocation_epochs":18446744073709551615},"call_events":{"event_generations":18446744073709551615,"live_pending_slots":256},"invocation":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536},"persistent":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536}}"#;

/// Performs a step for every four arguments, a word, a path and two times, and prints a
/// line. A time is `left`, `now` or nanoseconds. `set` and `entry` are the two operations,
/// and there the program picks each `FileTime` when it runs. In `half`, `before` and
/// `second` the program text has some or all of it. `copy` takes both times from the
/// metadata of another entry, and `seen` compares the metadata of an entry with the times.
/// `POLICY` is what is done with links.
const PROGRAM: &str = r#"program capabilities FS FullAccess POLICY
import Capability.Console.Text (write)
import Capability.Filesystem.Authority (FS, file_metadata, set_entry_times, set_times)
import Capability.Process.Exit (host_bind, host_console, host_fs, host_pure)
import Core.Classes.LawfulClasses (bool_and, bytes_deceq_eq)
import Data.Filesystem.Metadata (metadata_accessed, metadata_modified)

fn t (text : String) : Bytes = bytes_encode text

fn is (word : Bytes) (name : String) : Bool = bytes_deceq_eq word (t name)

fn digits (octets : List UInt8) (so_far : Int) : Int =
  match octets {
    Nil |-> so_far;
    Cons octet rest |->
      digits rest (add_int (mul_int so_far (10 : Int)) (sub_int (uint8_to_int octet) (48 : Int)))
  }

fn number (word : Bytes) : Int =
  match bytes_to_list word {
    Nil |-> (0 : Int);
    Cons first rest |-> match eq_int (uint8_to_int first) (45 : Int) {
      True |-> sub_int (0 : Int) (digits rest (0 : Int));
      False |-> digits (Cons UInt8 first rest) (0 : Int)
    }
  }

fn time (word : Bytes) : FileTime =
  match is word "left" {
    True |-> FileTime.Unchanged;
    False |-> match is word "now" {
      True |-> FileTime.Now;
      False |-> FileTime.At (Instant.MkInstant (number word))
    }
  }

fn reported (time : Option Instant) : FileTime =
  match time { None |-> FileTime.Unchanged; Some instant |-> FileTime.At instant }

fn cause_text (cause : IOError) : Bytes =
  match cause {
    IOError.NotFound |-> t "NotFound\n";
    IOError.PermissionDenied |-> t "PermissionDenied\n";
    IOError.CapabilityDenied |-> t "CapabilityDenied\n";
    IOError.InvalidInput |-> t "InvalidInput\n";
    IOError.NotDirectory |-> t "NotDirectory\n";
    IOError.Unsupported |-> t "Unsupported\n";
    IOError.BrokenPipe |-> t "BrokenPipe\n";
    IOError.Interrupted |-> t "Interrupted\n";
    IOError.AlreadyExists |-> t "AlreadyExists\n";
    IOError.IsDirectory |-> t "IsDirectory\n";
    IOError.NotEmpty |-> t "NotEmpty\n";
    IOError.Revoked |-> t "Revoked\n";
    IOError.Other _ |-> t "Other\n"
  }

fn of_set_times (operation : FileOperation) : Bool =
  match operation {
    FileOperation.OpReadFile |-> False;
    FileOperation.OpWriteFile |-> False;
    FileOperation.OpAppendFile |-> False;
    FileOperation.OpMetadata |-> False;
    FileOperation.OpReadDirectory |-> False;
    FileOperation.OpCreateDirectory |-> False;
    FileOperation.OpRemoveFile |-> False;
    FileOperation.OpRemoveDirectory |-> False;
    FileOperation.OpRename |-> False;
    FileOperation.OpChangeMode |-> False;
    FileOperation.OpReadLink |-> False;
    FileOperation.OpCreateSymbolicLink |-> False;
    FileOperation.OpCreateHardLink |-> False;
    FileOperation.OpSetTimes |-> True;
    FileOperation.OpChangeOwner |-> False
  }

fn names (operand : Option Bytes) (path : Bytes) : Bool =
  match operand { None |-> False; Some named |-> bytes_deceq_eq named path }

fn told (path : Bytes) (answer : Result FileError Unit) : Bytes =
  match answer {
    Ok _ |-> t "done\n";
    Err (MkFileError operation operand cause) |->
      match bool_and (of_set_times operation) (names operand path) {
        True |-> cause_text cause;
        False |-> t "of something else\n"
      }
  }

proc set (cap : Cap FullAccess) (word : Bytes) (path : Bytes) (accessed : Bytes) (modified : Bytes)
  : FS FullAccess (Result FileError Unit) visits [FS] =
  match is word "set" {
    True |-> set_times FullAccess cap path (time accessed) (time modified);
    False |-> match is word "entry" {
      True |-> set_entry_times FullAccess cap path (time accessed) (time modified);
      False |-> match is word "half" {
        True |->
          set_times FullAccess cap path (FileTime.At (Instant.MkInstant (number accessed))) FileTime.Now;
        False |-> match is word "before" {
          True |->
            set_times FullAccess cap path
              (FileTime.At (Instant.MkInstant (sub_int (0 : Int) (1 : Int)))) FileTime.Unchanged;
          False |->
            set_times FullAccess cap path FileTime.Unchanged
              (FileTime.At (Instant.MkInstant (18446744074709551616 : Int)))
        }
      }
    }
  }

proc copy (cap : Cap FullAccess) (path : Bytes) (from : Bytes)
  : HostIO FullAccess (Result FileError Unit) visits [FS] =
  host_bind FullAccess (Result FileError FileMetadata) (Result FileError Unit)
    (host_fs FullAccess (Result FileError FileMetadata) (file_metadata FullAccess cap from))
    (\found. match found {
      Err failure |-> host_pure FullAccess (Result FileError Unit) (Err FileError Unit failure);
      Ok metadata |->
        host_fs FullAccess (Result FileError Unit)
          (set_times FullAccess cap path
            (reported (metadata_accessed metadata)) (reported (metadata_modified metadata)))
    })

fn is_time (time : Option Instant) (word : Bytes) : Bool =
  match time {
    None |-> False;
    Some (Instant.MkInstant nanoseconds) |-> eq_int nanoseconds (number word)
  }

proc seen (cap : Cap FullAccess) (path : Bytes) (accessed : Bytes) (modified : Bytes)
  : HostIO FullAccess Bytes visits [FS] =
  host_bind FullAccess (Result FileError FileMetadata) Bytes
    (host_fs FullAccess (Result FileError FileMetadata) (file_metadata FullAccess cap path))
    (\found. host_pure FullAccess Bytes (match found {
      Err (MkFileError _ _ cause) |-> cause_text cause;
      Ok metadata |->
        match bool_and (is_time (metadata_accessed metadata) accessed)
            (is_time (metadata_modified metadata) modified) {
          True |-> t "done\n";
          False |-> t "other times\n"
        }
    }))

proc act (cap : Cap FullAccess) (word : Bytes) (path : Bytes) (accessed : Bytes) (modified : Bytes)
  : HostIO FullAccess Bytes visits [FS] =
  match is word "seen" {
    True |-> seen cap path accessed modified;
    False |->
      host_bind FullAccess (Result FileError Unit) Bytes
        (match is word "copy" {
          True |-> copy cap path accessed;
          False |-> host_fs FullAccess (Result FileError Unit) (set cap word path accessed modified)
        })
        (\answer. host_pure FullAccess Bytes (told path answer))
  }

proc steps (cap : Cap FullAccess) (arguments : List Bytes) : HostIO FullAccess ExitCode visits [FS, Console] =
  match arguments {
    Nil |-> host_pure FullAccess ExitCode ExitCode.Success;
    Cons word rest |-> match rest {
      Nil |-> host_pure FullAccess ExitCode (ExitCode.Failure 2);
      Cons path rest |-> match rest {
        Nil |-> host_pure FullAccess ExitCode (ExitCode.Failure 2);
        Cons accessed rest |-> match rest {
          Nil |-> host_pure FullAccess ExitCode (ExitCode.Failure 2);
          Cons modified rest |->
            host_bind FullAccess Bytes ExitCode (act cap word path accessed modified)
              (\text. host_bind FullAccess (Result IOError Unit) ExitCode
                (host_console FullAccess (Result IOError Unit)
                  (write ConsoleStream.Stdout text))
                (\_. steps cap rest))
        }
      }
    }
  }

proc main (input : ProcessInput) (caps : ProgramCaps FullAccess)
  : HostIO FullAccess ExitCode visits [FS, Console] =
  match caps {
    ProgramCaps.MkProgramCaps cap |->
      match input { MkProcessInput argv _ _ |-> steps cap argv }
  }
"#;

/// The program, checked and built once for each policy.
struct Program {
    _build: tempfile::TempDir,
    source: PathBuf,
    artifact: PathBuf,
}

fn build(policy: &str) -> Program {
    // Inside the checkout, so the program resolves the catalog.
    let build = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    let source = build.path().join("times.ken");
    std::fs::write(&source, PROGRAM.replace("POLICY", policy)).unwrap();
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

const LANES: [&str; 2] = ["interpreted", "native"];

fn program(lane: &str, follows: bool) -> Command {
    static BUILT: [OnceLock<Program>; 2] = [const { OnceLock::new() }; 2];
    let policy = if follows { "FollowWithinScope" } else { "" };
    let program = BUILT[usize::from(follows)].get_or_init(|| build(policy));
    if lane == "native" {
        return Command::new(&program.artifact);
    }
    let mut interpreted = Command::new(env!("CARGO_BIN_EXE_ken"));
    interpreted.arg("run").arg(&program.source).arg("--");
    interpreted
}

/// Performs the steps, each `WORD PATH ACCESSED MODIFIED` with its answer, in `folder`, and
/// gives what the run wrote to stderr.
fn perform(lane: &str, mut command: Command, folder: &Path, steps: &[(String, &str)]) -> String {
    for (step, _) in steps {
        assert_eq!(step.split(' ').count(), 4, "{step}");
        command.args(step.split(' '));
    }
    let mut child = command
        .current_dir(folder)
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
    let found: Vec<(&str, &str)> = steps
        .iter()
        .map(|(step, _)| step.as_str())
        .zip(printed.lines().chain(std::iter::repeat("nothing")))
        .collect();
    let expected: Vec<(&str, &str)> = steps
        .iter()
        .map(|(step, answer)| (step.as_str(), *answer))
        .collect();
    assert_eq!(found, expected, "{lane}");
    complaint
}

fn step<'a>(step: &str, answer: &'a str) -> (String, &'a str) {
    (step.to_owned(), answer)
}

/// Seconds and nanoseconds, as the system gives them.
type Time = (i64, i64);

/// The access and the modification time of the entry itself.
fn times_of(path: &Path) -> [Time; 2] {
    let about = std::fs::symlink_metadata(path).unwrap();
    [
        (about.atime(), about.atime_nsec()),
        (about.mtime(), about.mtime_nsec()),
    ]
}

/// The time that a word of a step names, or `None` for `left`.
fn named(word: &str) -> Option<Time> {
    if word == "left" {
        return None;
    }
    let nanoseconds: i128 = word.parse().unwrap();
    let second = 1_000_000_000;
    Some((
        i64::try_from(nanoseconds.div_euclid(second)).unwrap(),
        i64::try_from(nanoseconds.rem_euclid(second)).unwrap(),
    ))
}

/// Has the system set the times of the entry itself, without Ken.
fn set_by_the_system(path: &Path, times: [Option<Time>; 2]) {
    let path = CString::new(path.as_os_str().as_bytes()).unwrap();
    let times = times.map(|time| {
        let (tv_sec, tv_nsec) = time.unwrap_or((0, libc::UTIME_OMIT));
        libc::timespec { tv_sec, tv_nsec }
    });
    // SAFETY: the path ends in a zero octet, and there are two times.
    let done = unsafe {
        libc::utimensat(
            libc::AT_FDCWD,
            path.as_ptr(),
            times.as_ptr(),
            libc::AT_SYMLINK_NOFOLLOW,
        )
    };
    assert_eq!(done, 0, "{}", std::io::Error::last_os_error());
}

/// What every entry starts with.
const START: [Time; 2] = [(1_000_000_000, 1), (1_100_000_000, 999_999_999)];

fn started(path: &Path) {
    set_by_the_system(path, START.map(Some));
}

/// AC-1. Promise class: durable invariant (38 §1.12).
///
/// MEASURED: in both lanes and on two file systems, the two times that the system gives for
/// a file after `set_times`, beside a twin that the system itself set to the same: each time
/// alone and both, zero, one nanosecond to either side of it, nanoseconds before 1970,
/// counts of more than 64 bits and both ends of the range; with a `FileTime` picked at run
/// time, with one that the program text has in part or whole, and with the times of another
/// file's metadata; and what the metadata then says to the program. CLAIMED: a given time
/// arrives to the nanosecond and in its place, one that is left stays, and a file system
/// with a smaller range cuts it as it does for anyone. THE GAP: both file systems keep
/// nanoseconds, so rounding to a coarser step is not seen.
#[test]
fn given_times_arrive_to_the_nanosecond() {
    const GIVEN: [(&str, &str); 14] = [
        ("left", "1234567890123456789"),
        ("1234567890123456789", "left"),
        ("1300000000000000007", "1400000000999999999"),
        ("0", "1"),
        ("-1", "999999999"),
        ("-1000000001", "-999999999"),
        ("left", "-1"),
        ("18446744074709551616", "left"),
        ("left", "-18446744074709551616"),
        ("36028797018963968", "-36028797018963969"),
        ("9223372036854775807", "9223372036854775808"),
        ("-9223372036854775808", "-9223372036854775809"),
        ("9223372036854775807999999999", "left"),
        ("left", "-9223372036854775808000000000"),
    ];
    for place in [Path::new("/tmp"), Path::new(env!("CARGO_TARGET_TMPDIR"))] {
        for lane in LANES {
            let folder = tempfile::tempdir_in(place).unwrap();
            let folder = folder.path();
            let mut steps = Vec::new();
            let mut pairs = Vec::new();
            let mut pair = |name: String, wanted: [Option<Time>; 2]| {
                let twin = format!("twin-{name}");
                for name in [&name, &twin] {
                    std::fs::write(folder.join(name), "octets").unwrap();
                    started(&folder.join(name));
                }
                set_by_the_system(&folder.join(&twin), wanted);
                pairs.push((name, twin));
            };
            for (index, (accessed, modified)) in GIVEN.iter().enumerate() {
                let name = format!("f{index}");
                steps.push(step(&format!("set {name} {accessed} {modified}"), "done"));
                pair(name, [named(accessed), named(modified)]);
            }
            steps.push(step("before in-text - -", "done"));
            pair("in-text".to_owned(), [named("-1"), None]);
            steps.push(step("second long-in-text - -", "done"));
            pair(
                "long-in-text".to_owned(),
                [None, named("18446744074709551616")],
            );
            // The third file has two ordinary times.
            let (accessed, modified) = GIVEN[2];
            steps.push(step("copy copied f2 -", "done"));
            pair("copied".to_owned(), [named(accessed), named(modified)]);
            steps.push(step(&format!("seen f2 {accessed} {modified}"), "done"));
            steps.push(step(
                &format!("seen f2 {modified} {accessed}"),
                "other times",
            ));
            steps.push(step(&format!("seen copied {accessed} {modified}"), "done"));
            perform(lane, program(lane, false), folder, &steps);
            for (name, twin) in &pairs {
                let [set, wanted] = [name, twin].map(|name| times_of(&folder.join(name)));
                assert_eq!(set, wanted, "{lane}, {}: {name}", place.display());
            }
            // The twin is not the only word on it.
            let after = |name: &str| times_of(&folder.join(name));
            assert_eq!(
                after("f0"),
                [START[0], (1_234_567_890, 123_456_789)],
                "{lane}"
            );
            assert_eq!(after("f4"), [(-1, 999_999_999), (0, 999_999_999)], "{lane}");
        }
    }
}

/// Promise class: durable invariant (38 §1.12).
///
/// MEASURED: in both lanes, the answer for a missing name to each first count beyond the
/// range of either sign, in either place, and to a count of three limbs; and beside them to
/// both ends of the range. CLAIMED: a time out of range is refused before the path is
/// looked at. THE GAP: that it comes before the rights is a row in `ken-host`.
#[test]
fn a_time_out_of_range_is_refused_before_the_path() {
    let steps = [
        step(
            "set missing 9223372036854775808000000000 left",
            "InvalidInput",
        ),
        step(
            "set missing left 9223372036854775808000000000",
            "InvalidInput",
        ),
        step(
            "set missing now -9223372036854775808000000001",
            "InvalidInput",
        ),
        step(
            "entry missing -9223372036854775809000000000 now",
            "InvalidInput",
        ),
        step(
            "set missing 340282366920938463463374607431768211456 left",
            "InvalidInput",
        ),
        step(
            "set missing left -680564733841876926926749214863536422913",
            "InvalidInput",
        ),
        step("set missing 9223372036854775807999999999 left", "NotFound"),
        step("set missing left -9223372036854775808000000000", "NotFound"),
    ];
    for lane in LANES {
        let folder = tempfile::tempdir().unwrap();
        perform(lane, program(lane, false), folder.path(), &steps);
        assert_eq!(
            std::fs::read_dir(folder.path()).unwrap().count(),
            0,
            "{lane}"
        );
    }
}

/// AC-2. Promise class: durable invariant (38 §1.12).
///
/// MEASURED: in both lanes, under one policy here and the other in the next test, the
/// answers of both operations for a file, a folder, a closed file, a pipe, links to each
/// and to nothing, with and without a last `/` or `/.`, missing names, names that lead out
/// of the working directory, a closed folder and the working directory; and afterwards the
/// times of every entry, those of a link's target among them, and the status-change time
/// where both times are left. CLAIMED: `set_times` puts a last link to the policy,
/// `set_entry_times` takes the link itself, and nothing else changes. THE GAP: the access
/// time of a link moves when the walk reads its text, so for a link that is not set only
/// the modification time is compared.
fn a_last_link(follows: bool) {
    const LINKS: [(&str, &str); 10] = [
        ("to-followed", "followed"),
        ("to-spared", "spared"),
        ("to-room", "room"),
        ("to-room/", "room"),
        ("to-hall", "hall"),
        ("dangling", "nothing"),
        ("alone", "nothing"),
        ("out", "../else/outside"),
        ("in-place", "../else/outside"),
        ("away", "../else"),
    ];
    let policy = |followed: &'static str| match follows {
        true => followed,
        false => "CapabilityDenied",
    };
    for lane in LANES {
        let outer = tempfile::tempdir().unwrap();
        let root = outer.path().join("root");
        for folder in ["root", "root/room", "root/hall", "root/closed", "else"] {
            std::fs::create_dir(outer.path().join(folder)).unwrap();
        }
        let files = [
            "file",
            "plain",
            "followed",
            "spared",
            "shut",
            "kept",
            "closed/file",
        ];
        for file in files.into_iter().chain(["../else/outside"]) {
            std::fs::write(root.join(file), "octets").unwrap();
        }
        for (link, text) in LINKS.iter().filter(|(link, _)| !link.ends_with('/')) {
            symlink(text, root.join(link)).unwrap();
        }
        let made = Command::new("mkfifo").arg(root.join("pipe")).status();
        assert!(made.unwrap().success(), "mkfifo");
        let links = LINKS
            .iter()
            .map(|(link, _)| *link)
            .filter(|link| !link.ends_with('/'));
        let folders = [
            "room",
            "hall",
            "closed",
            "pipe",
            "../else/outside",
            "../else",
        ];
        let names: Vec<&str> = files.into_iter().chain(folders).chain(links).collect();
        for name in &names {
            started(&root.join(name));
        }
        let mode = |name: &str, mode| {
            std::fs::set_permissions(root.join(name), PermissionsExt::from_mode(mode)).unwrap()
        };
        mode("shut", 0);
        mode("closed", 0);
        let status_change = || {
            let about = std::fs::symlink_metadata(root.join("kept")).unwrap();
            (about.ctime(), about.ctime_nsec())
        };
        let changed_before = status_change();

        // Each step with its answer, and the entry that it changes.
        let rows = [
            ("set file", "done", Some("file")),
            ("entry plain", "done", Some("plain")),
            ("set shut", "done", Some("shut")),
            ("set pipe", "done", Some("pipe")),
            (
                "set to-followed",
                policy("done"),
                follows.then_some("followed"),
            ),
            ("entry to-spared", "done", Some("to-spared")),
            ("set to-room/", policy("done"), follows.then_some("room")),
            ("entry to-hall/", "NotDirectory", None),
            ("entry to-hall/.", "NotDirectory", None),
            ("entry hall/", "done", Some("hall")),
            ("set spared/", "NotDirectory", None),
            ("entry spared/.", "NotDirectory", None),
            ("set dangling", policy("NotFound"), None),
            ("entry alone", "done", Some("alone")),
            ("set out", "CapabilityDenied", None),
            ("entry in-place", "done", Some("in-place")),
            ("set ../else/outside", "CapabilityDenied", None),
            ("set away/outside", "CapabilityDenied", None),
            ("entry away/outside", "CapabilityDenied", None),
            ("set missing", "NotFound", None),
            ("entry missing", "NotFound", None),
            ("set closed/file", "PermissionDenied", None),
            ("entry closed/.", "PermissionDenied", None),
            ("set .", "done", Some(".")),
        ];
        let mut steps = Vec::new();
        let mut wanted: Vec<(&str, [Time; 2])> = names.iter().map(|name| (*name, START)).collect();
        for (index, (row, answer, changed)) in (2_i64..).zip(rows) {
            steps.push(step(
                &format!("{row} {index}000000003 -{index}000000004"),
                answer,
            ));
            if let Some(changed) = changed {
                wanted.retain(|(name, _)| *name != changed);
                wanted.push((changed, [(index, 3), (-index - 1, 999_999_996)]));
            }
        }
        steps.push(step("set kept left left", "done"));
        steps.push(step("entry missing left left", "NotFound"));
        perform(lane, program(lane, follows), &root, &steps);
        mode("closed", 0o700);
        assert_eq!(status_change(), changed_before, "{lane}, follows {follows}");
        for (name, times) in wanted {
            let mut found = times_of(&root.join(name));
            if times == START && LINKS.iter().any(|(link, _)| *link == name) {
                found[0] = START[0];
            }
            assert_eq!(found, times, "{lane}, follows {follows}: {name}");
        }
        // The working directory as the entry itself.
        let steps = [step("entry . 5 6", "done")];
        perform(lane, program(lane, follows), &root, &steps);
        assert_eq!(
            times_of(&root),
            [(0, 5), (0, 6)],
            "{lane}, follows {follows}"
        );
    }
}

#[test]
fn a_last_link_is_followed_or_is_the_entry() {
    a_last_link(true);
}

#[test]
fn a_last_link_is_denied_or_is_the_entry() {
    a_last_link(false);
}

/// AC-3. Promise class: durable invariant (38 §1.12).
///
/// MEASURED: in both lanes, that each time set to now is not before a reading of the
/// kernel's coarse clock taken before the run and not after a reading of its clock taken
/// after it, for both times, for one beside a time that is left and for one beside a given
/// time, on files and on a link; and that the status-change time is so after one time is set
/// to a given one. CLAIMED: such a time is that of the call. THE GAP: that the kernel's clock
/// and not the program's gives it is the row below.
#[test]
fn now_is_the_time_of_the_call() {
    fn reading(clock: libc::clockid_t) -> Time {
        let mut time = libc::timespec {
            tv_sec: 0,
            tv_nsec: 0,
        };
        // SAFETY: `time` is a valid place for the answer.
        assert_eq!(unsafe { libc::clock_gettime(clock, &mut time) }, 0);
        (time.tv_sec, time.tv_nsec)
    }
    for lane in LANES {
        let folder = tempfile::tempdir().unwrap();
        let folder = folder.path();
        for file in ["both", "one", "half", "target", "given"] {
            std::fs::write(folder.join(file), "octets").unwrap();
            started(&folder.join(file));
        }
        symlink("target", folder.join("link")).unwrap();
        started(&folder.join("link"));
        let steps = [
            step("set both now now", "done"),
            step("set one left now", "done"),
            step("half half 7 -", "done"),
            step("entry link now now", "done"),
            step("set given 5 left", "done"),
        ];
        let changed = || {
            let about = std::fs::metadata(folder.join("given")).unwrap();
            (about.ctime(), about.ctime_nsec())
        };
        while reading(libc::CLOCK_REALTIME_COARSE) <= changed() {
            std::thread::sleep(Duration::from_millis(1));
        }
        let before = reading(libc::CLOCK_REALTIME_COARSE);
        perform(lane, program(lane, false), folder, &steps);
        let after = reading(libc::CLOCK_REALTIME);
        let is_now = |time: Time| assert!(before <= time && time <= after, "{lane}: {time:?}");
        let times = |name: &str| times_of(&folder.join(name));
        times("both").map(is_now);
        times("link").map(is_now);
        assert_eq!(times("one")[0], START[0], "{lane}");
        is_now(times("one")[1]);
        assert_eq!(times("half")[0], (0, 7), "{lane}");
        is_now(times("half")[1]);
        assert_eq!(times("target"), START, "{lane}");
        assert_eq!(times("given"), [(0, 5), START[1]], "{lane}");
        is_now(changed());
    }
}

/// AC-3. Promise class: durable invariant (38 §1.12).
///
/// MEASURED: in both lanes, the two times in every system call of the program that sets
/// times, seen by a handler that makes the call for it. CLAIMED: each operation makes one
/// call for both times, and for `FileTime.Now` that call asks the kernel for its own clock.
/// THE GAP: the handler sees `utimensat` only; the rows above show that nothing else moves.
#[cfg(target_arch = "x86_64")]
#[test]
fn each_operation_makes_one_call_and_leaves_now_to_the_kernel() {
    const SHOWN: &str = r#"if (sets_times)
        dprintf(2, "%ld %ld, %ld %ld\n", (long)times[0].tv_sec, times[0].tv_nsec,
                (long)times[1].tv_sec, times[1].tv_nsec);"#;
    let folder = tempfile::tempdir().unwrap();
    let folder = folder.path();
    std::fs::write(folder.join("file"), "octets").unwrap();
    let (source, library) = (folder.join("shown.c"), folder.join("shown.so"));
    let start = "#define _GNU_SOURCE\n#include <errno.h>\n#include <fcntl.h>\n\
                 #include <stdio.h>\n#include <unistd.h>\n";
    let functions = name_swap::functions(SHOWN, "");
    std::fs::write(&source, format!("{start}{functions}")).unwrap();
    let mut cc = Command::new("cc");
    cc.args(["-shared", "-fPIC", "-o"])
        .arg(&library)
        .arg(&source);
    assert!(cc.status().unwrap().success(), "compile shown.c");
    // The handler is only for a program that a `ken` starts, as `ken run` does. So a shell
    // of that name starts the native one.
    let shell = folder.join("ken");
    symlink("/bin/sh", &shell).unwrap();
    let steps = [
        step("set file now now", "done"),
        step("set file now left", "done"),
        step("half file -1 -", "done"),
        step("entry file left left", "done"),
        step("set file 1234567890123456789 0", "done"),
    ];
    let (now, left) = (libc::UTIME_NOW, libc::UTIME_OMIT);
    let expected = [
        format!("0 {now}, 0 {now}"),
        format!("0 {now}, 0 {left}"),
        format!("-1 999999999, 0 {now}"),
        format!("0 {left}, 0 {left}"),
        "1234567890 123456789, 0 0".to_owned(),
    ];
    for lane in LANES {
        let mut command = program(lane, false);
        if lane == "native" {
            let artifact = command.get_program().to_owned();
            command = Command::new(&shell);
            command.args(["-c", "\"$@\"; exit $?", "ken"]).arg(artifact);
        }
        // `ken` sets the times of a saved module that it uses, which is no call of the program.
        command.env("KEN_MODULE_CACHE", "off");
        command.env("LD_PRELOAD", &library);
        let seen = perform(lane, command, folder, &steps);
        assert_eq!(seen.lines().collect::<Vec<_>>(), expected, "{lane}");
    }
}

/// Promise class: durable invariant (38 §1.12, 36 §1.4).
///
/// MEASURED: `ken check` of a procedure that calls each of the two operations, with `FS` in
/// its row and with an empty row. CLAIMED: a caller declares `FS`, and nothing for a clock.
/// THE GAP: nothing is run.
#[test]
fn a_caller_must_declare_the_effect() {
    const CLIENT: &str = "import Capability.Filesystem.Authority (FS, set_entry_times, set_times)

proc touch (cap : Cap FullAccess) (path : Bytes) : FS FullAccess (Result FileError Unit) visits [ROW] =
  OPERATION FullAccess cap path FileTime.Now FileTime.Now
";
    let scratch = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    let source = scratch.path().join("client.ken");
    for operation in ["set_times", "set_entry_times"] {
        for (row, refusal) in [("FS", None), ("", Some("EffectEscapes in 'touch': FS"))] {
            let client = CLIENT.replace("OPERATION", operation).replace("ROW", row);
            std::fs::write(&source, client).unwrap();
            let mut check = Command::new(env!("CARGO_BIN_EXE_ken"));
            let output = check.arg("check").arg(&source).output().unwrap();
            let complaint = String::from_utf8_lossy(&output.stderr);
            assert_eq!(output.status.success(), refusal.is_none(), "{complaint}");
            assert!(complaint.contains(refusal.unwrap_or("")), "{complaint}");
        }
    }
}
