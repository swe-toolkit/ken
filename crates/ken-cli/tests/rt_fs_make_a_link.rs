//! RT-FS-MAKE-A-LINK: `create_symbolic_link` and `create_hard_link` make one entry
//! and never replace one. One Ken program performs every row, as `ken run` and as a
//! native artifact, each in its own child process and in a folder of its own.
#![cfg(target_os = "linux")]

use std::ffi::OsString;
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::os::unix::fs::{symlink, MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

// An interpreted run takes a few seconds, checking included, and a native run a few
// milliseconds. The limit leaves room for a shared CI runner.
const LIMIT: Duration = Duration::from_secs(120);

const RESOURCE_PROFILE: &str = r#"{"runtime":{"invocation_epochs":18446744073709551615},"call_events":{"event_generations":18446744073709551615,"live_pending_slots":256},"invocation":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536},"persistent":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536}}"#;

/// Performs a step for every three arguments, and prints `= OCTETS` or
/// `! OPERATION OPERAND CAUSE` from the error, and then `MARK`. `POLICY` stands for
/// what is done with links. The steps are those of `Step`.
const PROGRAM: &str = r#"program capabilities FS FullAccess POLICY
import Capability.Console.Text (write)
import Capability.Filesystem.Authority
  (append_file, create_hard_link, create_symbolic_link, read_bytes, read_link, remove_file)
import Capability.Process.Exit (host_bind, host_console, host_fs, host_pure)
import Core.Classes.LawfulClasses (bytes_deceq_eq)

fn number_text (number : Int) : String =
  match eq_int number (1 : Int) {
    True |-> " Other 1";
    False |->
      match eq_int number (36 : Int) { True |-> " Other 36"; False |-> " Other" }
  }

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
    IOError.Other number |-> number_text number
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

fn failure_text (failure : FileError) : Bytes =
  match failure {
    MkFileError operation operand cause |->
      bytes_concat (bytes_encode (operation_text operation))
        (bytes_concat (operand_text operand) (bytes_encode (cause_text cause)))
  }

proc say (text : Bytes) : HostIO FullAccess Unit visits [Console] =
  host_bind FullAccess (Result IOError Unit) Unit
    (host_console FullAccess (Result IOError Unit)
      (write ConsoleStream.Stdout (bytes_concat text (bytes_encode "\n--\n"))))
    (\_. host_pure FullAccess Unit MkUnit)

proc say_octets (action : HostIO FullAccess (Result FileError Bytes))
  : HostIO FullAccess Unit visits [FS, Console] =
  host_bind FullAccess (Result FileError Bytes) Unit action
    (\answer. match answer {
      Ok text |-> say (bytes_concat (bytes_encode "= ") text);
      Err failure |-> say (failure_text failure)
    })

proc say_done (action : HostIO FullAccess (Result FileError Unit))
  : HostIO FullAccess Unit visits [FS, Console] =
  host_bind FullAccess (Result FileError Unit) Unit action
    (\answer. match answer {
      Ok _ |-> say (bytes_encode "= ");
      Err failure |-> say (failure_text failure)
    })

fn is (step : Bytes) (name : String) : Bool = bytes_deceq_eq step (bytes_encode name)

proc act (cap : Cap FullAccess) (step : Bytes) (first : Bytes) (second : Bytes)
  : HostIO FullAccess Unit visits [FS, Console] =
  match is step "symbolic" {
    True |-> say_done (host_fs FullAccess (Result FileError Unit) (create_symbolic_link FullAccess cap first second));
    False |-> match is step "zero" {
      True |-> say_done (host_fs FullAccess (Result FileError Unit) (create_symbolic_link FullAccess cap b"a\x00b" second));
      False |-> match is step "hard" {
        True |-> say_done (host_fs FullAccess (Result FileError Unit) (create_hard_link FullAccess cap first second));
        False |-> match is step "append" {
          True |-> say_done (host_fs FullAccess (Result FileError Unit) (append_file FullAccess cap second first));
          False |-> match is step "remove" {
            True |-> say_done (host_fs FullAccess (Result FileError Unit) (remove_file FullAccess cap second));
            False |-> match is step "text" {
              True |-> say_octets (host_fs FullAccess (Result FileError Bytes) (read_link FullAccess cap second));
              False |-> say_octets (host_fs FullAccess (Result FileError Bytes) (read_bytes FullAccess cap second))
            }
          }
        }
      }
    }
  }

proc steps (cap : Cap FullAccess) (arguments : List Bytes)
  : HostIO FullAccess ExitCode visits [FS, Console] =
  match arguments {
    Nil |-> host_pure FullAccess ExitCode ExitCode.Success;
    Cons step operands |-> match operands {
      Nil |-> host_pure FullAccess ExitCode (ExitCode.Failure 2);
      Cons first others |-> match others {
        Nil |-> host_pure FullAccess ExitCode (ExitCode.Failure 2);
        Cons second rest |->
          host_bind FullAccess Unit ExitCode (act cap step first second) (\_. steps cap rest)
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

/// What the program prints after each answer. No text here holds it.
const MARK: &[u8] = b"\n--\n";

/// A step, its two operands, and the answer to it.
struct Step([OsString; 3], Vec<u8>);

fn octets(text: &[u8]) -> OsString {
    OsString::from_vec(text.to_vec())
}

/// A symbolic link with this text at `path`.
fn symbolic(text: &[u8], path: &str) -> Step {
    Step(["symbolic".into(), octets(text), path.into()], done())
}

/// The second name `path` for `existing`.
fn hard(existing: &str, path: &str) -> Step {
    Step(["hard".into(), existing.into(), path.into()], done())
}

/// Appends to a file, removes an entry, reads a file, or reads a link's text.
fn append(text: &str, path: &str) -> Step {
    Step(["append".into(), text.into(), path.into()], done())
}

fn remove(path: &str) -> Step {
    Step(["remove".into(), "".into(), path.into()], done())
}

fn content(path: &str, expected: &str) -> Step {
    Step(
        ["content".into(), "".into(), path.into()],
        given(expected.as_bytes()),
    )
}

fn text(path: &str, expected: &[u8]) -> Step {
    Step(["text".into(), "".into(), path.into()], given(expected))
}

fn done() -> Vec<u8> {
    given(b"")
}

fn given(text: &[u8]) -> Vec<u8> {
    [b"= ", text].concat()
}

impl Step {
    /// The same step, refused. The error names the operation and one operand: the
    /// existing entry for a hard link, and otherwise the path.
    fn refused(self, cause: &str) -> Step {
        let Step([step, first, second], _) = self;
        let (operation, operand) = match step.to_str().unwrap() {
            "symbolic" | "zero" => ("OpCreateSymbolicLink", &second),
            "hard" => ("OpCreateHardLink", &first),
            "append" => ("OpAppendFile", &second),
            "content" => ("OpReadFile", &second),
            other => panic!("no refusal of {other} here"),
        };
        let mut answer = format!("! {operation} ").into_bytes();
        answer.extend(operand.as_bytes());
        answer.extend(format!(" {cause}").bytes());
        Step([step, first, second], answer)
    }
}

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

/// Each lane's command, to which a test adds its steps.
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

/// Runs the program in `directory` and returns its answers.
fn answers(lane: &str, mut command: Command, directory: &Path, steps: &[Step]) -> Vec<Vec<u8>> {
    let kept = tempfile::tempdir().unwrap();
    let at = |name: &str| std::fs::File::create(kept.path().join(name)).unwrap();
    let mut child = command
        .args(steps.iter().flat_map(|Step(words, _)| words))
        .current_dir(directory)
        .env_remove("RUST_MIN_STACK")
        .stdin(Stdio::null())
        .stdout(at("output"))
        .stderr(at("errors"))
        .spawn()
        .unwrap();
    let started = Instant::now();
    let status = loop {
        if let Some(status) = child.try_wait().unwrap() {
            break status;
        }
        if started.elapsed() > LIMIT {
            let _ = child.kill();
            let _ = child.wait();
            panic!("{lane}: no end after {LIMIT:?}");
        }
        std::thread::sleep(Duration::from_millis(5));
    };
    let read = |name: &str| std::fs::read(kept.path().join(name)).unwrap();
    let complaint = String::from_utf8_lossy(&read("errors")).into_owned();
    assert!(status.success(), "{lane}: {status}: {complaint}");
    let output = read("output");
    let mut found = Vec::new();
    let mut rest = &output[..];
    while let Some(end) = rest.windows(MARK.len()).position(|part| part == MARK) {
        found.push(rest[..end].to_vec());
        rest = &rest[end + MARK.len()..];
    }
    assert!(rest.is_empty(), "{lane}: an answer without its mark");
    found
}

/// Runs the steps in each lane, in a new folder that `prepare` has filled, compares
/// the answers, and lets `look` see the folder. The root is `root` in that folder.
fn check(
    follows: bool,
    prepare: impl Fn(&Path),
    steps: impl Fn(&Path) -> Vec<Step>,
    look: impl Fn(&str, &Path),
) {
    for (lane, command) in lanes(follows) {
        let top = tempfile::tempdir().unwrap();
        let root = top.path().join("root");
        std::fs::create_dir(&root).unwrap();
        prepare(&root);
        let steps = steps(&root);
        let found = answers(lane, command, &root, &steps);
        assert_eq!(found.len(), steps.len(), "{lane}: answers");
        let shown = |text: &[u8]| {
            let start = &text[..text.len().min(80)];
            format!("{} octets {:?}", text.len(), String::from_utf8_lossy(start))
        };
        let wrong: Vec<String> = steps
            .iter()
            .zip(&found)
            .filter(|(Step(_, expected), found)| expected != *found)
            .map(|(Step([step, first, second], expected), found)| {
                let first = shown(first.as_bytes());
                format!(
                    "{step:?} {first} {second:?}: {}, not {}",
                    shown(found),
                    shown(expected)
                )
            })
            .collect();
        assert!(
            wrong.is_empty(),
            "{lane}, follows {follows}: wrong rows: {wrong:#?}"
        );
        look(lane, &root);
    }
}

/// Every entry below `folder`: its path, inode, link count, and octets or text.
fn entries(folder: &Path) -> Vec<(PathBuf, u64, u64, Vec<u8>)> {
    let mut found = Vec::new();
    for entry in std::fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        let about = std::fs::symlink_metadata(&path).unwrap();
        let holds = if about.is_symlink() {
            std::fs::read_link(&path)
                .unwrap()
                .into_os_string()
                .into_vec()
        } else if about.is_file() {
            std::fs::read(&path).unwrap()
        } else {
            Vec::new()
        };
        if about.is_dir() {
            found.extend(entries(&path));
        }
        found.push((path, about.ino(), about.nlink(), holds));
    }
    found.sort();
    found
}

/// AC-1. Promise class: durable invariant (spec 38 §1.12).
///
/// MEASURED: in both lanes, the answer to making a link with a text that is relative,
/// absolute, leads out of the root, names nothing, has a newline and an octet that is
/// not UTF-8, has 4,095 octets, is empty, has 4,096 octets, or has a zero octet; what
/// `read_link` and the system then give for each. CLAIMED: the text is stored as it
/// is and not looked at, and a text that no link can hold makes nothing.
/// THE GAP: the limit is that of Linux.
#[test]
fn a_symbolic_link_holds_the_text_it_was_given() {
    let texts: [(&str, Vec<u8>); 6] = [
        ("relative", b"f".to_vec()),
        ("absolute", b"/no/such/place".to_vec()),
        ("outside", b"../outside".to_vec()),
        ("dangling", b"gone".to_vec()),
        ("raw", b"a\nb\xff".to_vec()),
        ("long", [vec![b'x'; 4094], vec![b'y']].concat()),
    ];
    check(
        false,
        |root| std::fs::write(root.join("f"), "payload").unwrap(),
        |_| {
            let mut steps = Vec::new();
            for (name, link_text) in &texts {
                steps.push(symbolic(link_text, name));
                steps.push(text(name, link_text));
            }
            steps.push(symbolic(b"", "none").refused("NotFound"));
            steps.push(symbolic(&[b'x'; 4096], "none").refused("Other 36"));
            let zero = Step(["zero".into(), "".into(), "none".into()], done());
            steps.push(zero.refused("InvalidInput"));
            steps
        },
        |lane, root| {
            for (name, link_text) in &texts {
                let found = std::fs::read_link(root.join(name)).unwrap();
                assert_eq!(found.as_os_str().as_bytes(), link_text, "{lane}: {name}");
            }
            let none = std::fs::symlink_metadata(root.join("none"));
            assert!(none.is_err(), "{lane}: a refused text made an entry");
        },
    );
}

/// AC-2. Promise class: durable invariant (spec 38 §1.12).
///
/// MEASURED: in both lanes, what each name of a file gives after an append through
/// the other, and after one name is removed; and the second names of a link to a file
/// and of a link that leads nowhere. CLAIMED: two names are one file, and a link gets
/// the second name itself, not what it leads to. THE GAP: two file systems have their
/// row in `ken-host`.
#[test]
fn a_hard_link_is_a_second_name_of_the_same_entry() {
    check(
        true,
        |root| {
            std::fs::write(root.join("f"), "one").unwrap();
            std::fs::create_dir(root.join("d")).unwrap();
            symlink("f", root.join("lf")).unwrap();
            symlink("gone", root.join("dangling")).unwrap();
        },
        |_| {
            vec![
                hard("f", "d/twin"),
                append(" two", "f"),
                content("d/twin", "one two"),
                append(" three", "d/twin"),
                content("f", "one two three"),
                remove("f"),
                content("d/twin", "one two three"),
                hard("lf", "second"),
                text("second", b"f"),
                hard("dangling", "third"),
                text("third", b"gone"),
            ]
        },
        |lane, root| {
            let about = |name: &str| std::fs::symlink_metadata(root.join(name)).unwrap();
            assert_eq!(about("d/twin").nlink(), 1, "{lane}: one name is left");
            for (link, name) in [("lf", "second"), ("dangling", "third")] {
                assert_eq!(about(link).ino(), about(name).ino(), "{lane}: {name}");
            }
        },
    );
}

/// AC-3. Promise class: durable invariant (spec 38 §1.12).
///
/// MEASURED: in both lanes and under both policies, the answer for a new name that is
/// taken by a file, a directory, a link and a dangling link, each also with a slash at
/// the end; for a free name with a slash; for `x/.` and the root; for a missing parent,
/// a file as the parent, one without write permission, and one that leads out of the
/// root; for each of these in the place of the existing entry, and for a directory
/// there. The tree with inodes, link counts and texts is compared before and after.
/// CLAIMED: a refusal makes and replaces nothing. THE GAP: an entry that appears while
/// the host looks has no row.
#[test]
fn a_refusal_makes_and_replaces_nothing() {
    for follows in [true, false] {
        let before = std::cell::RefCell::new(Vec::new());
        check(
            follows,
            |root| {
                std::fs::write(root.join("f"), "payload").unwrap();
                std::fs::create_dir(root.join("d")).unwrap();
                std::fs::create_dir(root.join("closed")).unwrap();
                for (link, link_text) in [
                    ("ld", "d"),
                    ("lf", "f"),
                    ("dangling", "gone"),
                    ("out", ".."),
                ] {
                    symlink(link_text, root.join(link)).unwrap();
                }
                let closed = root.join("closed");
                std::fs::set_permissions(&closed, PermissionsExt::from_mode(0o500)).unwrap();
                // Without this a run as root would be refused nothing.
                assert!(
                    std::fs::write(closed.join("probe"), "").is_err(),
                    "precondition: a directory of mode 500 takes no entry"
                );
                *before.borrow_mut() = entries(root.parent().unwrap());
            },
            |_| {
                let mut steps = Vec::new();
                for (paths, cause) in [
                    (&["f", "d", "ld", "lf", "dangling"][..], "AlreadyExists"),
                    (&["f/", "d/", "ld/", "lf/", "dangling/"], "AlreadyExists"),
                    (&["new/", "no/new", "no/new/"], "NotFound"),
                    (&["new/.", "f/.", "d/.", "ld/.", "."], "InvalidInput"),
                    (&["f/new"], "NotDirectory"),
                    (&["closed/new"], "PermissionDenied"),
                    (
                        &["out/new", "../new", "/new", "d/../new"],
                        "CapabilityDenied",
                    ),
                ] {
                    for path in paths {
                        steps.push(symbolic(b"f", path).refused(cause));
                        steps.push(hard("f", path).refused(cause));
                    }
                }
                for (existing, cause) in [
                    ("no", "NotFound"),
                    ("no/", "NotFound"),
                    ("f/", "NotDirectory"),
                    ("lf/", "NotDirectory"),
                    ("ld/", "NotDirectory"),
                    ("dangling/", "NotDirectory"),
                    ("d", "Other 1"),
                    ("d/", "Other 1"),
                    ("f/.", "InvalidInput"),
                    (".", "InvalidInput"),
                    ("out/root", "CapabilityDenied"),
                    ("../root/f", "CapabilityDenied"),
                    ("/etc/hostname", "CapabilityDenied"),
                ] {
                    steps.push(hard(existing, "new").refused(cause));
                }
                steps.push(hard("d", "f").refused("AlreadyExists"));
                steps
            },
            |lane, root| {
                let after = entries(root.parent().unwrap());
                assert_eq!(after, *before.borrow(), "{lane}, follows {follows}");
            },
        );
    }
}

/// AC-3 and the frame's stop condition. Promise class: durable invariant (spec 38
/// §1.12, ADR 0017).
///
/// MEASURED: in both lanes and under both policies, a program makes links to `..`, to
/// a file outside its root by its absolute path, and to a file inside; then it reads,
/// appends and makes a hard link through each. CLAIMED: a link that a program made
/// opens nothing outside its grant to it. THE GAP: another program is not bound by the
/// grant and may follow the link.
#[test]
fn a_link_that_the_program_made_does_not_lead_it_out_of_its_grant() {
    for follows in [true, false] {
        check(
            follows,
            |root| {
                std::fs::write(root.join("f"), "inside").unwrap();
                std::fs::write(root.parent().unwrap().join("outside"), "secret").unwrap();
            },
            |root| {
                let outside = root.parent().unwrap().join("outside");
                let denied = "CapabilityDenied";
                let through = content("inner", "inside");
                vec![
                    symbolic(b"..", "up"),
                    symbolic(outside.as_os_str().as_bytes(), "away"),
                    symbolic(b"f", "inner"),
                    if follows {
                        through
                    } else {
                        through.refused(denied)
                    },
                    content("up/outside", "").refused(denied),
                    content("away", "").refused(denied),
                    append("x", "up/outside").refused(denied),
                    append("x", "away").refused(denied),
                    hard("up/outside", "got").refused(denied),
                    hard("away", "got"),
                    content("got", "").refused(denied),
                ]
            },
            |lane, root| {
                let outside = root.parent().unwrap().join("outside");
                assert_eq!(std::fs::read(&outside).unwrap(), b"secret", "{lane}");
                assert_eq!(std::fs::metadata(&outside).unwrap().nlink(), 1, "{lane}");
            },
        );
    }
}

/// Promise class: durable invariant (spec 38 §1.12, 36 §1.4).
///
/// MEASURED: `ken check` of a client that calls each operation accepts it when its row
/// declares `FS` and refuses it, naming the effect, when the same text declares
/// nothing. CLAIMED: both operations carry their effect to their callers.
/// THE GAP: nothing is run.
#[test]
fn a_caller_must_declare_the_effect() {
    let scratch = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    for operation in ["create_symbolic_link", "create_hard_link"] {
        let checked = |row: &str| {
            let source = scratch.path().join("client.ken");
            let client = format!(
                "import Capability.Filesystem.Authority (FS, {operation})\n\n\
                 proc make (cap : Cap FullAccess) (first : Bytes) (second : Bytes)\n    \
                 : FS FullAccess (Result FileError Unit)\n    visits [{row}] =\n  \
                 {operation} FullAccess cap first second\n"
            );
            std::fs::write(&source, client).unwrap();
            let output = Command::new(env!("CARGO_BIN_EXE_ken"))
                .arg("check")
                .arg(&source)
                .output()
                .unwrap();
            let complaint = String::from_utf8_lossy(&output.stderr).into_owned();
            (output.status.success(), complaint)
        };
        let (accepted, complaint) = checked("FS");
        assert!(accepted, "{operation}: {complaint}");
        let (accepted, complaint) = checked("");
        assert!(
            !accepted && complaint.contains("EffectEscapes in 'make': FS"),
            "{operation}: accepted: {accepted}: {complaint}"
        );
    }
}
