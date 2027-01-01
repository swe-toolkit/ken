//! RT-FS-TEXT-OF-A-LINK: `read_link` gives the whole text of a symbolic link or
//! an error. One Ken program performs every row, as `ken run` and as a native
//! artifact, each in its own child process under a deadline.
#![cfg(target_os = "linux")]

use std::ffi::{OsStr, OsString};
use std::io::{Read, Write};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{symlink, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc::{channel, Receiver};
use std::sync::OnceLock;
use std::time::Duration;

// Locally an interpreted run took a few seconds, checking included, and a native
// run a few milliseconds. The limit leaves room for a shared CI runner.
const LIMIT: Duration = Duration::from_secs(60);

const RESOURCE_PROFILE: &str = r#"{"runtime":{"invocation_epochs":18446744073709551615},"call_events":{"event_generations":18446744073709551615,"live_pending_slots":256},"invocation":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536},"persistent":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536}}"#;

/// Reads the link that each argument names and prints `= TEXT`, or
/// `! OPERATION OPERAND CAUSE` from the error, and then `MARK`. An empty
/// argument waits for an octet instead. `POLICY` stands for what is done with links.
const PROGRAM: &str = r#"program capabilities FS FullAccess POLICY
import Capability.Console.Text (read, write)
import Capability.Filesystem.Authority (read_link)
import Capability.Process.Exit (host_bind, host_console, host_fs, host_pure)

fn cause_text (cause : IOError) : String =
  match cause {
    IOError.NotFound |-> " NotFound";
    IOError.PermissionDenied |-> " PermissionDenied";
    IOError.CapabilityDenied |-> " CapabilityDenied";
    IOError.BrokenPipe |-> " BrokenPipe";
    IOError.Interrupted |-> " Interrupted";
    IOError.AlreadyExists |-> " AlreadyExists";
    IOError.InvalidInput |-> " InvalidInput";
    IOError.IsDirectory |-> " IsDirectory";
    IOError.NotDirectory |-> " NotDirectory";
    IOError.NotEmpty |-> " NotEmpty";
    IOError.Unsupported |-> " Unsupported";
    IOError.Revoked |-> " Revoked";
    IOError.Other _ |-> " Other"
  }

fn operation_text (operation : FileOperation) : String =
  match operation {
    FileOperation.OpReadFile |-> "! OpReadFile ";
    FileOperation.OpWriteFile |-> "! OpWriteFile ";
    FileOperation.OpAppendFile |-> "! OpAppendFile ";
    FileOperation.OpMetadata |-> "! OpMetadata ";
    FileOperation.OpReadDirectory |-> "! OpReadDirectory ";
    FileOperation.OpCreateDirectory |-> "! OpCreateDirectory ";
    FileOperation.OpRemoveFile |-> "! OpRemoveFile ";
    FileOperation.OpRemoveDirectory |-> "! OpRemoveDirectory ";
    FileOperation.OpRename |-> "! OpRename ";
    FileOperation.OpChangeMode |-> "! OpChangeMode ";
    FileOperation.OpReadLink |-> "! OpReadLink ";
    FileOperation.OpCreateSymbolicLink |-> "! OpCreateSymbolicLink ";
    FileOperation.OpCreateHardLink |-> "! OpCreateHardLink ";
    FileOperation.OpSetTimes |-> "! OpSetTimes ";
    FileOperation.OpChangeOwner |-> "! OpChangeOwner "
  }

fn operand_text (operand : Option Bytes) : Bytes =
  match operand { None |-> bytes_encode "(none)"; Some path |-> path }

fn answer_text (answer : Result FileError Bytes) : Bytes =
  match answer {
    Ok text |-> bytes_concat (bytes_encode "= ") text;
    Err failure |-> match failure {
      MkFileError operation operand cause |->
        bytes_concat (bytes_encode (operation_text operation))
          (bytes_concat (operand_text operand) (bytes_encode (cause_text cause)))
    }
  }

proc say (text : Bytes) : HostIO FullAccess (Result IOError Unit) visits [Console] =
  host_console FullAccess (Result IOError Unit) (write ConsoleStream.Stdout text)

proc wait : HostIO FullAccess (Result IOError Unit) visits [Console] =
  host_bind FullAccess (Result IOError ReadResult) (Result IOError Unit)
    (host_console FullAccess (Result IOError ReadResult) (read ConsoleStream.Stdin (1 : Int)))
    (\_. host_pure FullAccess (Result IOError Unit) (Ok IOError Unit MkUnit))

proc show_link (cap : Cap FullAccess) (path : Bytes)
  : HostIO FullAccess (Result IOError Unit) visits [FS, Console] =
  host_bind FullAccess (Result FileError Bytes) (Result IOError Unit)
    (host_fs FullAccess (Result FileError Bytes) (read_link FullAccess cap path))
    (\answer. say (bytes_concat (answer_text answer) (bytes_encode "\n--\n")))

proc act (cap : Cap FullAccess) (argument : Bytes)
  : HostIO FullAccess (Result IOError Unit) visits [FS, Console] =
  match eq_int (bytes_length argument) (0 : Int) {
    True |-> wait;
    False |-> show_link cap argument
  }

proc rows (cap : Cap FullAccess) (arguments : List Bytes)
  : HostIO FullAccess ExitCode visits [FS, Console] =
  match arguments {
    Nil |-> host_pure FullAccess ExitCode ExitCode.Success;
    Cons argument rest |->
      host_bind FullAccess (Result IOError Unit) ExitCode (act cap argument)
        (\_. rows cap rest)
  }

proc main (input : ProcessInput) (caps : ProgramCaps FullAccess)
  : HostIO FullAccess ExitCode visits [FS, Console] =
  match caps {
    ProgramCaps.MkProgramCaps cap |->
      match input { MkProcessInput argv _ _ |-> rows cap argv }
  }
"#;

/// What the program prints after each answer. No text here holds it.
const MARK: &[u8] = b"\n--\n";

/// The program, checked and built once for each policy.
struct Program {
    _build: tempfile::TempDir,
    source: PathBuf,
    artifact: PathBuf,
}

fn build(policy: &str) -> Program {
    // Inside the checkout, so the program resolves the catalog.
    let build = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    let source = build.path().join("links.ken");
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

/// Each lane's command, to which a test adds its operands.
fn lanes(follows: bool) -> [(&'static str, Command); 2] {
    static BUILT: [OnceLock<Program>; 2] = [OnceLock::new(), OnceLock::new()];
    let policy = if follows { "FollowWithinScope" } else { "" };
    let program = BUILT[usize::from(follows)].get_or_init(|| build(policy));
    let mut interpreted = Command::new(env!("CARGO_BIN_EXE_ken"));
    interpreted.arg("run").arg(&program.source).arg("--");
    [
        ("interpreted", interpreted),
        ("native", Command::new(&program.artifact)),
    ]
}

/// The next answer from the program's output, or what came instead of one.
fn next_answer(output: &Receiver<u8>) -> Vec<u8> {
    let mut answer = Vec::new();
    while !answer.ends_with(MARK) {
        match output.recv_timeout(LIMIT) {
            Ok(byte) => answer.push(byte),
            Err(why) => {
                answer.extend_from_slice(format!(" and then nothing: {why}").as_bytes());
                return answer;
            }
        }
    }
    answer.truncate(answer.len() - MARK.len());
    answer
}

/// Runs the program on `operands` in `directory` and returns its answers. Each empty
/// one waits until `between` has run, after the answers before it.
fn answers(
    lane: &str,
    mut command: Command,
    directory: &Path,
    operands: &[&OsStr],
    mut between: impl FnMut(),
) -> Vec<Vec<u8>> {
    let mut child = command
        .args(operands)
        .current_dir(directory)
        .env_remove("RUST_MIN_STACK")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut input = child.stdin.take().unwrap();
    let output = child.stdout.take().unwrap();
    let (sender, received) = channel();
    std::thread::spawn(move || {
        for byte in std::io::BufReader::new(output)
            .bytes()
            .map_while(Result::ok)
        {
            if sender.send(byte).is_err() {
                return;
            }
        }
    });
    let mut found = Vec::new();
    for operand in operands {
        if operand.is_empty() {
            between();
            let _ = input.write_all(b"x");
        } else {
            found.push(next_answer(&received));
        }
    }
    drop(input);
    // A program that has printed every answer only ends; one that has not is stopped.
    if found.last().is_some_and(|last| last.ends_with(b"Timeout")) {
        let _ = child.kill();
    }
    let ended = child.wait_with_output().unwrap();
    let complaint = String::from_utf8_lossy(&ended.stderr);
    assert!(
        ended.status.success(),
        "{lane}: {}: {complaint}, after {} answers",
        ended.status,
        found.len()
    );
    found
}

/// Compares the answer of each lane for each operand.
fn check(follows: bool, directory: &Path, rows: &[(OsString, Vec<u8>)]) {
    let operands: Vec<&OsStr> = rows.iter().map(|(operand, _)| operand.as_ref()).collect();
    for (lane, command) in lanes(follows) {
        let found = answers(lane, command, directory, &operands, || {});
        let wrong: Vec<_> = rows
            .iter()
            .zip(&found)
            .filter(|((_, expected), found)| expected != *found)
            .map(|((operand, expected), found)| {
                let shown = |text: &[u8]| {
                    let start = &text[..text.len().min(80)];
                    format!("{} octets {:?}", text.len(), String::from_utf8_lossy(start))
                };
                format!("{operand:?}: {}, not {}", shown(found), shown(expected))
            })
            .collect();
        assert!(
            wrong.is_empty(),
            "{lane}, follows {follows}: wrong rows: {wrong:#?}"
        );
    }
}

fn text(operand: &str, link_text: &[u8]) -> (OsString, Vec<u8>) {
    (operand.into(), [b"= ", link_text].concat())
}

/// The error, which names `read_link` and the operand as it was given.
fn refused(operand: &str, cause: &str) -> (OsString, Vec<u8>) {
    let answer = format!("! OpReadLink {operand} {cause}");
    (operand.into(), answer.into_bytes())
}

/// AC-1. Promise class: durable invariant (spec 38 §1.12).
///
/// MEASURED: in both lanes and under both policies, the octets that `read_link`
/// gives for links to a file, a directory, nothing, a file outside the root by a
/// relative and an absolute text, for a text with a newline and an octet that is
/// not UTF-8, for one of 4,095 octets, and for a link behind another link and behind
/// a directory. CLAIMED: the whole text of the last name, neither decoded nor
/// followed, whatever it names; the policy decides only the links before it.
/// THE GAP: Linux makes no link with a longer text.
#[test]
fn the_text_of_a_link_is_given_whole_and_not_followed() {
    let top = tempfile::tempdir().unwrap();
    let root = top.path().join("root");
    std::fs::create_dir_all(root.join("d")).unwrap();
    std::fs::write(root.join("f"), "payload").unwrap();
    std::fs::write(top.path().join("outside"), "outside").unwrap();
    let absolute = top.path().join("outside").into_os_string();
    let long = [vec![b'x'; 4094], vec![b'y']].concat();
    let raw = b"f\n\xff";
    let links: [(&str, &[u8]); 8] = [
        ("file-link", b"f"),
        ("directory-link", b"d"),
        ("dangling-link", b"gone"),
        ("relative-outside", b"../outside"),
        ("absolute-link", absolute.as_bytes()),
        ("raw-link", raw),
        ("long-link", &long),
        ("d/final", b"text"),
    ];
    let mut rows = Vec::new();
    for (name, link_text) in links {
        symlink(OsStr::from_bytes(link_text), root.join(name)).unwrap();
        rows.push(text(name, link_text));
    }
    for follows in [true, false] {
        let mut rows = rows.clone();
        rows.push(if follows {
            text("directory-link/final", b"text")
        } else {
            refused("directory-link/final", "CapabilityDenied")
        });
        check(follows, &root, &rows);
    }
}

/// AC-1. Promise class: durable invariant (spec 38 §1.12).
///
/// MEASURED: in both lanes and under both policies, the answer for a file, a
/// directory, the root and a missing name, for `x/` and `x/.` of those and of links
/// to them, for `d/.` of a directory that may be searched and not read, and for
/// two names in a directory that may not be searched. Each error is compared with
/// its operation and its operand. CLAIMED: only a link has a text; an operand that
/// asks for a directory follows a last link by the policy, and is then no link.
/// THE GAP: an entry whose kind changes while the host looks at it has no row.
#[test]
fn an_entry_that_is_no_link_has_no_text() {
    let scratch = tempfile::tempdir().unwrap();
    let root = scratch.path();
    std::fs::write(root.join("f"), "payload").unwrap();
    for directory in ["d", "search-only", "closed"] {
        std::fs::create_dir(root.join(directory)).unwrap();
    }
    for (link, link_text) in [
        ("lf", "f"),
        ("ld", "d"),
        ("lg", "missing"),
        ("closed/link", "../f"),
    ] {
        symlink(link_text, root.join(link)).unwrap();
    }
    for (directory, mode) in [("search-only", 0o100), ("closed", 0o400)] {
        std::fs::set_permissions(root.join(directory), PermissionsExt::from_mode(mode)).unwrap();
    }
    // Without this a run as root would be refused nothing.
    let denied = Err(std::io::ErrorKind::PermissionDenied);
    assert_eq!(
        std::fs::read_dir(root.join("search-only"))
            .map(drop)
            .map_err(|error| error.kind()),
        denied,
        "precondition: a directory of mode 100 may not be read"
    );
    for follows in [true, false] {
        let policy = |followed| {
            if follows {
                followed
            } else {
                "CapabilityDenied"
            }
        };
        let mut rows = vec![
            text("lf", b"f"),
            text("ld", b"d"),
            text("lg", b"missing"),
            refused("closed/link", "PermissionDenied"),
            refused("closed/.", "PermissionDenied"),
        ];
        for (operands, cause) in [
            (
                &["f", "d", "d/", "d/.", ".", "search-only/."][..],
                "InvalidInput",
            ),
            (&["f/", "f/."], "NotDirectory"),
            (&["missing", "missing/", "missing/."], "NotFound"),
            (&["ld/", "ld/."], policy("InvalidInput")),
            (&["lf/", "lf/."], policy("NotDirectory")),
            (&["lg/", "lg/."], policy("NotFound")),
        ] {
            rows.extend(operands.iter().map(|operand| refused(operand, cause)));
        }
        check(follows, root, &rows);
    }
    std::fs::set_permissions(root.join("closed"), PermissionsExt::from_mode(0o700)).unwrap();
}

/// AC-2. Promise class: durable invariant (spec 38 §1.12).
///
/// MEASURED: in both lanes, two reads of one name in one run, between which the test
/// has put another link there. CLAIMED: each read gives the text that the entry has
/// at that read. THE GAP: the change is not at the same time as a read.
#[test]
fn a_replaced_link_gives_its_new_text() {
    for (lane, command) in lanes(false) {
        let scratch = tempfile::tempdir().unwrap();
        let link = scratch.path().join("link");
        symlink("first", &link).unwrap();
        let operands = ["link", "", "link"].map(OsStr::new);
        let found = answers(lane, command, scratch.path(), &operands, || {
            std::fs::remove_file(&link).unwrap();
            symlink("second", &link).unwrap();
        });
        assert_eq!(found, [&b"= first"[..], b"= second"], "{lane}");
    }
}

/// Promise class: durable invariant (spec 38 §1.12, 36 §1.4).
///
/// MEASURED: `ken check` of a client that calls the catalog's `read_link` accepts it
/// when its row declares `FS` and refuses it, naming the effect, when the same text
/// declares nothing. CLAIMED: the operation carries its effect to its callers.
/// THE GAP: nothing is run, and the refusal does not name the call: it says
/// `<unknown>` for every file operation.
#[test]
fn a_caller_must_declare_the_effect() {
    const CLIENT: &str = "import Capability.Filesystem.Authority (FS, read_link)\n\n\
        proc link_text (cap : Cap ReadOnly) (path : Bytes)\n    \
        : FS ReadOnly (Result FileError Bytes)\n    visits [ROW] =\n  \
        read_link ReadOnly cap path\n";
    let scratch = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    let checked = |row: &str| {
        let source = scratch.path().join("client.ken");
        std::fs::write(&source, CLIENT.replace("ROW", row)).unwrap();
        let output = Command::new(env!("CARGO_BIN_EXE_ken"))
            .arg("check")
            .arg(&source)
            .output()
            .unwrap();
        let complaint = String::from_utf8_lossy(&output.stderr).into_owned();
        (output.status.success(), complaint)
    };
    let (accepted, complaint) = checked("FS");
    assert!(accepted, "{complaint}");
    let (accepted, complaint) = checked("");
    assert!(
        !accepted && complaint.contains("EffectEscapes in 'link_text': FS"),
        "accepted: {accepted}: {complaint}"
    );
}
