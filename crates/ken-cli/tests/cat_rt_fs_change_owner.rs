//! RT-FS-CHANGE-OWNER: `change_owner` and `change_entry_owner` set the owner and the group
//! of an entry, each left or given. One Ken program performs every row, as `ken run` and as
//! a native artifact, each in its own child process and in a new folder.
//!
//! One user cannot give a file away, so the rows do not wait for new numbers. The system
//! makes the same call for a twin, and says what is right for the user of the test. A
//! successful call clears the set-user bit of a file, also if no number changes, so that
//! bit shows which entry was reached.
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

/// Performs a step for every four arguments, a word, a path and two numbers, and prints a
/// line. A number is `left` or decimal. `set` and `entry` are the two operations, and there
/// the program picks each `Option Int` when it runs. In `half`, `whole` and `beyond` the
/// program text has some or all of it. `copy` takes both numbers from the metadata of
/// another entry. `AUTHORITY` is the grant, and `POLICY` is what is done with links.
const PROGRAM: &str = r#"program capabilities FS AUTHORITY POLICY
import Capability.Console.Text (write)
import Capability.Filesystem.Authority (FS, change_entry_owner, change_owner, file_metadata)
import Capability.Process.Exit (host_bind, host_console, host_fs, host_pure)
import Core.Classes.LawfulClasses (bool_and, bytes_deceq_eq)
import Data.Filesystem.Metadata (metadata_group, metadata_owner)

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

fn asked (word : Bytes) : Option Int =
  match is word "left" { True |-> None Int; False |-> Some Int (number word) }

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
    IOError.Other errno |-> match eq_int errno (1 : Int) {
      True |-> t "Other 1\n";
      False |-> t "Other\n"
    }
  }

fn of_change_owner (operation : FileOperation) : Bool =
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
    FileOperation.OpSetTimes |-> False;
    FileOperation.OpChangeOwner |-> True
  }

fn names (operand : Option Bytes) (path : Bytes) : Bool =
  match operand { None |-> False; Some named |-> bytes_deceq_eq named path }

fn told (path : Bytes) (answer : Result FileError Unit) : Bytes =
  match answer {
    Ok _ |-> t "done\n";
    Err (MkFileError operation operand cause) |->
      match bool_and (of_change_owner operation) (names operand path) {
        True |-> cause_text cause;
        False |-> t "of something else\n"
      }
  }

proc set (cap : Cap AUTHORITY) (word : Bytes) (path : Bytes) (owner : Bytes) (group : Bytes)
  : FS AUTHORITY (Result FileError Unit) visits [FS] =
  match is word "set" {
    True |-> change_owner AUTHORITY cap path (asked owner) (asked group);
    False |-> match is word "entry" {
      True |-> change_entry_owner AUTHORITY cap path (asked owner) (asked group);
      False |-> match is word "half" {
        True |-> change_owner AUTHORITY cap path (None Int) (Some Int (number group));
        False |-> match is word "whole" {
          True |-> change_owner AUTHORITY cap path (Some Int (3 : Int)) (Some Int (4 : Int));
          False |->
            change_owner AUTHORITY cap path (Some Int (18446744073709551616 : Int)) (None Int)
        }
      }
    }
  }

proc copy (cap : Cap AUTHORITY) (path : Bytes) (from : Bytes)
  : HostIO AUTHORITY (Result FileError Unit) visits [FS] =
  host_bind AUTHORITY (Result FileError FileMetadata) (Result FileError Unit)
    (host_fs AUTHORITY (Result FileError FileMetadata) (file_metadata AUTHORITY cap from))
    (\found. match found {
      Err failure |-> host_pure AUTHORITY (Result FileError Unit) (Err FileError Unit failure);
      Ok metadata |->
        host_fs AUTHORITY (Result FileError Unit)
          (change_owner AUTHORITY cap path (metadata_owner metadata) (metadata_group metadata))
    })

proc act (cap : Cap AUTHORITY) (word : Bytes) (path : Bytes) (owner : Bytes) (group : Bytes)
  : HostIO AUTHORITY Bytes visits [FS] =
  host_bind AUTHORITY (Result FileError Unit) Bytes
    (match is word "copy" {
      True |-> copy cap path owner;
      False |-> host_fs AUTHORITY (Result FileError Unit) (set cap word path owner group)
    })
    (\answer. host_pure AUTHORITY Bytes (told path answer))

proc steps (cap : Cap AUTHORITY) (arguments : List Bytes)
  : HostIO AUTHORITY ExitCode visits [FS, Console] =
  match arguments {
    Nil |-> host_pure AUTHORITY ExitCode ExitCode.Success;
    Cons word rest |-> match rest {
      Nil |-> host_pure AUTHORITY ExitCode (ExitCode.Failure 2);
      Cons path rest |-> match rest {
        Nil |-> host_pure AUTHORITY ExitCode (ExitCode.Failure 2);
        Cons owner rest |-> match rest {
          Nil |-> host_pure AUTHORITY ExitCode (ExitCode.Failure 2);
          Cons group rest |->
            host_bind AUTHORITY Bytes ExitCode (act cap word path owner group)
              (\text. host_bind AUTHORITY (Result IOError Unit) ExitCode
                (host_console AUTHORITY (Result IOError Unit)
                  (write ConsoleStream.Stdout text))
                (\_. steps cap rest))
        }
      }
    }
  }

proc main (input : ProcessInput) (caps : ProgramCaps AUTHORITY)
  : HostIO AUTHORITY ExitCode visits [FS, Console] =
  match caps {
    ProgramCaps.MkProgramCaps cap |->
      match input { MkProcessInput argv _ _ |-> steps cap argv }
  }
"#;

/// The grant of a program.
#[derive(Clone, Copy, Debug)]
enum Grant {
    Denies,
    Follows,
    Partial,
}

/// The program, checked and built once for each grant.
struct Program {
    _build: tempfile::TempDir,
    source: PathBuf,
    artifact: PathBuf,
}

fn build(grant: Grant) -> Program {
    let (authority, policy) = match grant {
        Grant::Denies => ("FullAccess", ""),
        Grant::Follows => ("FullAccess", "FollowWithinScope"),
        Grant::Partial => ("ReadOnly", ""),
    };
    // Inside the checkout, so the program resolves the catalog.
    let build = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    let source = build.path().join("owner.ken");
    let program = PROGRAM
        .replace("AUTHORITY", authority)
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

const LANES: [&str; 2] = ["interpreted", "native"];

fn program(lane: &str, grant: Grant) -> Command {
    static BUILT: [OnceLock<Program>; 3] = [const { OnceLock::new() }; 3];
    let program = BUILT[grant as usize].get_or_init(|| build(grant));
    if lane == "native" {
        return Command::new(&program.artifact);
    }
    let mut interpreted = Command::new(env!("CARGO_BIN_EXE_ken"));
    interpreted.arg("run").arg(&program.source).arg("--");
    interpreted
}

/// Performs the steps, each `WORD PATH OWNER GROUP` with its answer, in `folder`, and gives
/// what the run wrote to stderr.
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

/// The mode, the owner and the group of the entry itself.
fn about(path: &Path) -> (u32, u32, u32) {
    let about = std::fs::symlink_metadata(path).unwrap();
    (about.mode() & 0o7777, about.uid(), about.gid())
}

fn set_mode(path: &Path, mode: u32) {
    std::fs::set_permissions(path, PermissionsExt::from_mode(mode)).unwrap();
}

/// Has the system change the owner of the entry itself, without Ken, and gives the word that
/// the program prints for the answer.
fn change_by_the_system(path: &Path, owner: Option<u32>, group: Option<u32>) -> &'static str {
    let name = CString::new(path.as_os_str().as_bytes()).unwrap();
    // SAFETY: the path ends in a zero octet. The largest number leaves the entry's own.
    let done = unsafe {
        libc::fchownat(
            libc::AT_FDCWD,
            name.as_ptr(),
            owner.unwrap_or(u32::MAX),
            group.unwrap_or(u32::MAX),
            libc::AT_SYMLINK_NOFOLLOW,
        )
    };
    if done == 0 {
        return "done";
    }
    let error = std::io::Error::last_os_error();
    match error.raw_os_error() {
        Some(libc::EPERM) => "Other 1",
        Some(libc::EINVAL) => "InvalidInput",
        _ => panic!("{}: {error}", path.display()),
    }
}

/// The user of the test, and the user's group and other groups.
fn user() -> (u32, u32, Vec<u32>) {
    // SAFETY: neither call has an operand or can fail.
    let (user, group) = unsafe { (libc::geteuid(), libc::getegid()) };
    let mut groups = vec![0; 65536];
    let room = i32::try_from(groups.len()).unwrap();
    // SAFETY: there is room for as many groups as the call is told.
    let count = unsafe { libc::getgroups(room, groups.as_mut_ptr()) };
    groups.truncate(usize::try_from(count).unwrap());
    groups.retain(|other| *other != group);
    (user, group, groups)
}

fn word(number: Option<u32>) -> String {
    number.map_or("left".to_owned(), |number| number.to_string())
}

/// AC-1. Promise class: durable invariant (38 §1.12).
///
/// MEASURED: in both lanes, the answer to `change_owner` and the mode, the owner and the
/// group afterwards, beside a twin for which the system itself made the same call: both
/// numbers left, the user's own, each other group of the user, and the largest number as
/// owner and as group; for a file of mode 6755, one of 2644 and a folder of 6755; and once
/// with the numbers of another entry's metadata. CLAIMED: the host is asked even where both
/// numbers are left, its answer is passed on, and the bits that the system clears are
/// cleared. THE GAP: for a user without other groups no number changes here; the arguments
/// of the call have a row below.
#[test]
fn the_system_answers_and_clears_the_bits_as_for_anyone() {
    const LAST: Option<u32> = Some(u32::MAX - 1);
    let (user, group, others) = user();
    let mut pairs = vec![
        (None, None),
        (Some(user), None),
        (None, Some(group)),
        (Some(user), Some(group)),
        (LAST, None),
        (None, LAST),
    ];
    for other in others {
        pairs.push((None, Some(other)));
        pairs.push((Some(user), Some(other)));
    }
    for lane in LANES {
        let folder = tempfile::tempdir().unwrap();
        let folder = folder.path();
        let mut steps = Vec::new();
        let mut entries = Vec::new();
        let mut pair = |name: String, mode, owner, group| {
            let twin = format!("twin-{name}");
            for name in [&name, &twin] {
                let path = folder.join(name);
                match name.ends_with("folder") {
                    true => std::fs::create_dir(&path).unwrap(),
                    false => std::fs::write(&path, "octets").unwrap(),
                }
                set_mode(&path, mode);
            }
            let answer = change_by_the_system(&folder.join(&twin), owner, group);
            entries.push((name, twin));
            answer
        };
        for (index, (owner, group)) in pairs.iter().enumerate() {
            for (kind, mode) in [("file", 0o6755), ("plain", 0o2644), ("folder", 0o6755)] {
                let name = format!("{index}-{kind}");
                let row = format!("set {name} {} {}", word(*owner), word(*group));
                steps.push((row, pair(name, mode, *owner, *group)));
            }
        }
        // Its numbers are those of the last pair, which is of the user.
        let (from, _) = steps
            .last()
            .unwrap()
            .0
            .split_once(' ')
            .unwrap()
            .1
            .split_once(' ')
            .unwrap();
        let row = format!("copy copied {from} -");
        let (_, own, from_group) = about(&folder.join(format!("twin-{from}")));
        steps.push((
            row,
            pair("copied".to_owned(), 0o6755, Some(own), Some(from_group)),
        ));
        perform(lane, program(lane, Grant::Denies), folder, &steps);
        for (name, twin) in &entries {
            let [changed, wanted] = [name, twin].map(|name| about(&folder.join(name)));
            assert_eq!(changed, wanted, "{lane}: {name}");
        }
        // The twin is not the only word on it: a call that changes no number.
        let mode = |name: &str| about(&folder.join(name)).0;
        assert_eq!(mode("0-file"), 0o755, "{lane}");
        assert_eq!(mode("0-folder"), 0o6755, "{lane}");
    }
}

/// Promise class: durable invariant (38 §1.12).
///
/// MEASURED: in both lanes, for a file and for a missing name, the answer to -1, to the
/// number that Linux reads as "leave it", to the next one and to the first without a 64-bit
/// form, each as owner and as group, and to one that stands in the program text; that the
/// file keeps its bits; and beside them the answer where both numbers are left. CLAIMED: a
/// number out of range is refused before the path is looked at, and no call is made. THE
/// GAP: that it comes before the rights is a row in `ken-host`.
#[test]
fn a_number_out_of_range_is_refused_before_the_path() {
    let mut steps = Vec::new();
    for path in ["file", "missing"] {
        for number in ["-1", "4294967295", "4294967296", "18446744073709551616"] {
            for pair in [format!("{number} left"), format!("left {number}")] {
                steps.push(step(&format!("set {path} {pair}"), "InvalidInput"));
            }
        }
        steps.push(step(
            &format!("entry {path} 4294967295 left"),
            "InvalidInput",
        ));
        steps.push(step(&format!("beyond {path} - -"), "InvalidInput"));
    }
    steps.push(step("set missing left left", "NotFound"));
    for lane in LANES {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("file");
        std::fs::write(&file, "octets").unwrap();
        set_mode(&file, 0o6755);
        perform(lane, program(lane, Grant::Denies), folder.path(), &steps);
        assert_eq!(about(&file).0, 0o6755, "{lane}");
        assert_eq!(
            std::fs::read_dir(folder.path()).unwrap().count(),
            1,
            "{lane}"
        );
    }
}

/// AC-1. Promise class: durable invariant (38 §1.12).
///
/// MEASURED: in both lanes, under one policy here and the other in the next test, the
/// answers of both operations for a file, a folder, a closed file, a pipe, links to each and
/// to nothing, with and without a last `/` or `/.`, missing names, names that lead out of the
/// working directory, a closed folder and the working directory; and afterwards which
/// entries have a new status-change time, and the set-user bit of every file. Both numbers
/// are left in every row, so each may be asked for by anyone who owns the entry. CLAIMED:
/// `change_owner` puts a last link to the policy, `change_entry_owner` takes the link itself,
/// and nothing else changes. THE GAP: no number changes here.
fn a_last_link(grant: Grant) {
    const LINKS: [(&str, &str); 9] = [
        ("to-followed", "followed"),
        ("to-spared", "spared"),
        ("to-room", "room"),
        ("to-hall", "hall"),
        ("dangling", "nothing"),
        ("alone", "nothing"),
        ("out", "../else/outside"),
        ("in-place", "../else/outside"),
        ("away", "../else"),
    ];
    let follows = matches!(grant, Grant::Follows);
    let policy = |followed: &'static str| match follows {
        true => followed,
        false => "CapabilityDenied",
    };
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
    // SAFETY: the call has no operand and cannot fail.
    let opens_everything = unsafe { libc::geteuid() } == 0;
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
            "kept",
            "../else/outside",
        ];
        for file in files.into_iter().chain(["shut", "closed/file"]) {
            std::fs::write(root.join(file), "octets").unwrap();
            set_mode(&root.join(file), 0o6755);
        }
        for (link, text) in LINKS {
            symlink(text, root.join(link)).unwrap();
        }
        let made = Command::new("mkfifo").arg(root.join("pipe")).status();
        assert!(made.unwrap().success(), "mkfifo");
        set_mode(&root.join("shut"), 0);
        set_mode(&root.join("closed"), 0);
        let folders = ["room", "hall", "closed", "pipe", "shut", "../else", "."];
        let links = LINKS.map(|(link, _)| link);
        let names: Vec<&str> = files.into_iter().chain(folders).chain(links).collect();
        let status_changes = || {
            let changed = |name: &&str| {
                let about = std::fs::symlink_metadata(root.join(name)).unwrap();
                (about.ctime(), about.ctime_nsec())
            };
            names.iter().map(changed).collect::<Vec<_>>()
        };
        // A change in the same step of the clock would not show.
        let before = status_changes();
        let latest = *before.iter().max().unwrap();
        let clock = || {
            let mut time = libc::timespec {
                tv_sec: 0,
                tv_nsec: 0,
            };
            // SAFETY: `time` is a valid place for the answer.
            let read = unsafe { libc::clock_gettime(libc::CLOCK_REALTIME_COARSE, &mut time) };
            assert_eq!(read, 0);
            (time.tv_sec, time.tv_nsec)
        };
        while clock() <= latest {
            std::thread::sleep(Duration::from_millis(1));
        }
        // No mode closes a folder to the superuser.
        let (steps, wanted): (Vec<_>, Vec<_>) = rows
            .into_iter()
            .filter(|(row, _, _)| !(opens_everything && row.contains("closed")))
            .map(|(row, answer, changed)| (step(&format!("{row} left left"), answer), changed))
            .unzip();
        perform(lane, program(lane, grant), &root, &steps);
        let after = status_changes();
        let mut changed: Vec<&str> = names
            .iter()
            .zip(before.iter().zip(&after))
            .filter(|(_, (before, after))| before != after)
            .map(|(name, _)| *name)
            .collect();
        let mut wanted: Vec<&str> = wanted.into_iter().flatten().collect();
        changed.sort_unstable();
        wanted.sort_unstable();
        assert_eq!(changed, wanted, "{lane}, {grant:?}");
        set_mode(&root.join("closed"), 0o700);
        for file in files.into_iter().chain(["closed/file"]) {
            let mode = if wanted.contains(&file) {
                0o755
            } else {
                0o6755
            };
            assert_eq!(about(&root.join(file)).0, mode, "{lane}, {grant:?}: {file}");
        }
        // The working directory as the entry itself.
        let before = status_changes();
        while clock() <= *before.iter().max().unwrap() {
            std::thread::sleep(Duration::from_millis(1));
        }
        let steps = [step("entry . left left", "done")];
        perform(lane, program(lane, grant), &root, &steps);
        let at = names.iter().position(|name| *name == ".").unwrap();
        assert!(status_changes()[at] > before[at], "{lane}, {grant:?}");
    }
}

#[test]
fn a_last_link_is_followed_or_is_the_entry() {
    a_last_link(Grant::Follows);
}

#[test]
fn a_last_link_is_denied_or_is_the_entry() {
    a_last_link(Grant::Denies);
}

/// AC-1. Promise class: durable invariant (38 §1.12, 62).
///
/// MEASURED: in both lanes, the answers to a program whose grant is `ReadOnly`, which could
/// ask the system for the same with a full one, for both operations, and to a number out of
/// range; and that the file keeps its bits. CLAIMED: without the right the system is not
/// asked. THE GAP: that this one right is the one that is missing is a row in `ken-host`.
#[test]
fn without_the_right_the_system_is_not_asked() {
    let steps = [
        step("set file left left", "CapabilityDenied"),
        step("entry file left left", "CapabilityDenied"),
        step("copy file file -", "CapabilityDenied"),
        step("set file 4294967295 left", "InvalidInput"),
    ];
    for lane in LANES {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("file");
        std::fs::write(&file, "octets").unwrap();
        set_mode(&file, 0o6755);
        perform(lane, program(lane, Grant::Partial), folder.path(), &steps);
        assert_eq!(about(&file).0, 0o6755, "{lane}");
    }
}

/// AC-2. Promise class: durable invariant (38 §1.12).
///
/// MEASURED: in both lanes, the arguments of every system call of the program that changes
/// an owner, seen by a handler that answers `EPERM` in its place: with each number left and
/// given, 0 among them, picked at run time, partly or wholly in the program text and from
/// the metadata of another entry; and the answer that the program gets. CLAIMED: each
/// operation makes one call on the held entry, with each number in its place. THE GAP: the
/// handler sees `fchownat` only; no owner is changed.
#[cfg(target_arch = "x86_64")]
#[test]
fn each_operation_makes_one_call_with_the_numbers_in_their_places() {
    const SHOWN: &str = r#"if (sets_owner) {
        dprintf(2, "%u %u '%s' %x\n", owner, group, path, flags);
        answer = EPERM;
      }"#;
    let folder = tempfile::tempdir().unwrap();
    let folder = folder.path();
    for file in ["file", "other"] {
        std::fs::write(folder.join(file), "octets").unwrap();
        set_mode(&folder.join(file), 0o6755);
    }
    // Another group than the user's own number, if the user has one.
    let (user, _, others) = user();
    if let Some(group) = others.into_iter().find(|group| *group != user) {
        assert_eq!(
            change_by_the_system(&folder.join("other"), None, Some(group)),
            "done"
        );
    }
    let (_, other_owner, other_group) = about(&folder.join("other"));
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
    let rows = [
        ("set file left left", (u32::MAX, u32::MAX)),
        ("set file 0 left", (0, u32::MAX)),
        ("set file left 0", (u32::MAX, 0)),
        ("set file 1 2", (1, 2)),
        ("entry file 4294967294 5", (u32::MAX - 1, 5)),
        ("half file - 6", (u32::MAX, 6)),
        ("whole file - -", (3, 4)),
        ("copy file other -", (other_owner, other_group)),
    ];
    let steps = rows.map(|(row, _)| step(row, "Other 1"));
    let expected = rows.map(|(_, (owner, group))| format!("{owner} {group} '' 1000"));
    for lane in LANES {
        let mut command = program(lane, Grant::Denies);
        if lane == "native" {
            let artifact = command.get_program().to_owned();
            command = Command::new(&shell);
            command.args(["-c", "\"$@\"; exit $?", "ken"]).arg(artifact);
        }
        command.env("KEN_MODULE_CACHE", "off");
        command.env("LD_PRELOAD", &library);
        let seen = perform(lane, command, folder, &steps);
        assert_eq!(seen.lines().collect::<Vec<_>>(), expected, "{lane}");
        assert_eq!(about(&folder.join("file")).0, 0o6755, "{lane}");
    }
}

/// Promise class: durable invariant (38 §1.12, 36 §1.4).
///
/// MEASURED: `ken check` of a procedure that calls each of the two operations, with `FS` in
/// its row and with an empty row. CLAIMED: a caller declares `FS`. THE GAP: nothing is run.
#[test]
fn a_caller_must_declare_the_effect() {
    const CLIENT: &str =
        "import Capability.Filesystem.Authority (FS, change_entry_owner, change_owner)

proc give (cap : Cap FullAccess) (path : Bytes) : FS FullAccess (Result FileError Unit) visits [ROW] =
  OPERATION FullAccess cap path (None Int) (Some Int (1 : Int))
";
    let scratch = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    let source = scratch.path().join("client.ken");
    for operation in ["change_owner", "change_entry_owner"] {
        for (row, refusal) in [("FS", None), ("", Some("EffectEscapes in 'give': FS"))] {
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
