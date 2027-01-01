//! `ken run`, and a resolution report, with a folder of saved modules.
//!
//! SOURCE: `docs/program/issues/LANG-RUN-LOADS-SAVED-MODULES.md`, AC-1 and AC-2;
//! `spec/30-surface/33-declarations.md` §3.2.2.
//!
//! Durable invariants. MEASURED: output, exit status, files and report of the
//! command from source, when it saves the modules and when it loads them.
//! CLAIMED: a program does the same however its modules were checked. THE GAP:
//! small modules made here. `cat_coreutils_{wc,cp,pr,date}` run tables of real
//! programs both ways.
#![cfg(target_os = "linux")]

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// What `main` calls lies two imports away. Each literal has a value that the
/// output shows, and `spare` is used by no one.
const FAR: &str = r#"pub const greeting : String = "good day, "
pub const mark : Bytes = b"\x21\x0a"
pub const seven : Int = 7
pub fn shares (x : Int) (y : Int) : Int = div_int x y
pub fn spare (x : Int) : Int = add_int x 1000
pub data Pace = Slow | Fast Int
export Slow, Fast
axiom told : Equal Int (shares seven seven) seven
"#;
const NEAR: &str = r#"import Far (Fast, Pace, Slow, greeting, mark, seven, shares)
import Far as F
pub fn line (name : Bytes) : Bytes =
  bytes_concat (bytes_encode greeting) (bytes_concat name mark)
pub fn code (length : Int) : UInt8 = int_to_uint8_raw (shares 42 (sub_int length seven))
pub fn pace (length : Int) : Pace =
  match leq_int length seven { True ↦ Slow ; False ↦ Fast length }
"#;
/// With an argument of seven letters the exit code is a division by zero, after
/// the greeting. The last claim is wrong and stays open.
const PROGRAM: &str = r#"program capabilities FS FullAccess
import Capability.Process.Exit (host_bind, host_console, host_fs, host_pure)
import Capability.Filesystem.Authority (writeFile)
import Capability.Console.Text (write)
import Far (Fast, Pace, Slow, spare)
import Near (code, line, pace)

fn slow (x : Pace) : Bool = match x { Slow ↦ True ; Fast _ ↦ False }

proc greet (cap : Cap FullAccess) (name : Bytes) : HostIO FullAccess ExitCode visits [Console, FS] =
  host_bind FullAccess (Result FileError Unit) ExitCode
    (host_fs FullAccess (Result FileError Unit)
      (writeFile cap (bytes_encode "said") CreatePolicy.CreateOrTruncate (line name)))
    (\_. host_bind FullAccess (Result IOError Unit) ExitCode
      (host_console FullAccess (Result IOError Unit) (write ConsoleStream.Stdout (line name)))
      (\_. host_pure FullAccess ExitCode (ExitCode.Failure (code (bytes_length name)))))

proc main (input : ProcessInput) (caps : ProgramCaps FullAccess)
  : HostIO FullAccess ExitCode visits [Console, FS] =
  match caps {
    ProgramCaps.MkProgramCaps cap ↦
      match input {
        MkProcessInput arguments _ _ ↦
          match arguments {
            Nil ↦ host_pure FullAccess ExitCode ExitCode.Success ;
            Cons name _ ↦ greet cap name
          }
      }
  }
const quick : Pace = Fast 3
const five : Int = 5
const six : Int = 6
prove open : Equal Int five six
"#;

struct Place {
    folder: tempfile::TempDir,
}

/// What a command printed, how it ended, and the octets that it left in its folder.
#[derive(Debug, PartialEq)]
struct Seen {
    status: Option<i32>,
    stdout: String,
    stderr: String,
    said: Option<Vec<u8>>,
}

impl Place {
    /// The two modules and the program below a root of their own, with the modules
    /// of the catalog that the program imports.
    fn new() -> Self {
        let place = Self {
            folder: tempfile::tempdir().expect("a folder"),
        };
        for module in ["Process/Exit", "Filesystem/Authority", "Console/Text"] {
            let file = format!("Capability/{module}.ken.md");
            let text = std::fs::read(catalog().join(&file)).expect("a catalog module");
            let copy = place.module(&file);
            std::fs::create_dir_all(copy.parent().expect("a folder")).expect("a folder");
            std::fs::write(copy, text).expect("a file");
        }
        place.write("catalog/packages/Far.ken", FAR);
        place.write("catalog/packages/Near.ken", NEAR);
        place.write("program.ken", PROGRAM);
        place
    }

    fn path(&self, name: &str) -> PathBuf {
        self.folder.path().join(name)
    }

    fn module(&self, file: &str) -> PathBuf {
        self.path("catalog/packages").join(file)
    }

    fn write(&self, name: &str, text: &str) {
        std::fs::write(self.path(name), text).expect("a file");
    }

    fn command(&self, route: &str, cache: &Path) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_ken"));
        command.arg(route).current_dir(self.folder.path());
        command.env("KEN_MODULE_CACHE", cache);
        command
    }

    fn run(&self, cache: &Path, file: &str, arguments: &[&str]) -> Seen {
        let mut command = self.command("run", cache);
        command.arg(file).arg("--").args(arguments);
        self.seen(command)
    }

    fn seen(&self, mut command: Command) -> Seen {
        let said = self.path("said");
        let _ = std::fs::remove_file(&said);
        let output = command.output().expect("the command");
        let text = |octets| String::from_utf8(octets).expect("UTF-8");
        Seen {
            status: output.status.code(),
            stdout: text(output.stdout),
            stderr: without_thread_number(&text(output.stderr)),
            said: std::fs::read(said).ok(),
        }
    }

    /// Runs `file` from source, then twice with a folder: the first run saves the
    /// modules and the second loads them.
    fn run_three_times(&self, file: &str, arguments: &[&str]) -> Seen {
        let folder = tempfile::tempdir().expect("a folder");
        // The command makes it, for this user alone.
        let cache = folder.path().join("cache");
        let source = self.run(Path::new("off"), file, arguments);
        assert_eq!(self.run(&cache, file, arguments), source, "saving");
        assert!(count(&cache) > 0, "nothing is saved");
        assert_eq!(self.run(&cache, file, arguments), source, "loading");
        source
    }
}

fn catalog() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages")
}

/// A panic names its thread with a number that the system chose.
fn without_thread_number(text: &str) -> String {
    let lines = text.lines().map(|line| match line.split_once("' (") {
        Some((name, rest)) if line.starts_with("thread '") => {
            let rest = rest.split_once(')').map_or("", |(_, rest)| rest);
            format!("{name}'{rest}")
        }
        _ => line.to_owned(),
    });
    lines.collect::<Vec<_>>().join("\n")
}

/// How many files lie below `folder`, which may be missing.
fn count(folder: &Path) -> usize {
    let entries = std::fs::read_dir(folder).into_iter().flatten();
    let paths = entries.map(|entry| entry.expect("an entry").path());
    paths
        .map(|path| if path.is_dir() { count(&path) } else { 1 })
        .sum()
}

/// AC-1, with a program that ends in a fault after its first effects.
#[test]
fn a_program_does_the_same_with_saved_modules() {
    let place = Place::new();
    let seen = place.run_three_times("program.ken", &["reader!!"]);
    assert_eq!(seen.status, Some(42), "{seen:?}");
    assert_eq!(seen.stdout, "good day, reader!!!\n");
    assert_eq!(seen.said.as_deref(), Some(&b"good day, reader!!!\n"[..]));
    assert!(seen.stderr.starts_with("unknown open"), "{seen:?}");

    let fault = place.run_three_times("program.ken", &["seven77"]);
    assert_eq!(fault.status, Some(101), "{fault:?}");
    assert!(fault.stderr.contains("zero divisor"), "{fault:?}");
    assert_eq!(fault.said.as_deref(), Some(&b"good day, seven77!\n"[..]));

    let none = place.run_three_times("program.ken", &[]);
    assert_eq!((none.status, none.stdout.as_str()), (Some(0), ""));
}

/// `ken run` of a file below `catalog/packages` finds its `main` as a unit of the
/// root.
#[test]
fn a_program_of_the_catalog_does_the_same_with_saved_modules() {
    let place = Place::new();
    place.write("catalog/packages/Program.ken", PROGRAM);
    let seen = place.run_three_times("catalog/packages/Program.ken", &["reader!!"]);
    assert_eq!(seen.status, Some(42), "{seen:?}");
    assert_eq!(seen.stdout, "good day, reader!!!\n");

    // It is saved for no one: the file of the command line comes from source.
    let wrong = PROGRAM.replace("Fast _ ↦ False", "Fast _ ↦ spare");
    place.write("catalog/packages/Program.ken", &wrong);
    let refused = place.run_three_times("catalog/packages/Program.ken", &["reader!!"]);
    assert_eq!((refused.status, refused.said), (Some(1), None));
}

/// Nothing runs of a program that is refused, and the refusal is the one from
/// source.
#[test]
fn a_program_is_refused_as_from_source() {
    let place = Place::new();
    for (from, to) in [
        ("Fast _ ↦ False", "Fast _ ↦ spare"),
        ("Near (code, line, pace)", "Near (code, line, place)"),
        ("proc main ", "proc other "),
        ("FS FullAccess\n", "FS NoAccess\n"),
    ] {
        assert_eq!(PROGRAM.matches(from).count(), 1, "{from}");
        place.write("program.ken", &PROGRAM.replace(from, to));
        let seen = place.run_three_times("program.ken", &["reader!!"]);
        assert_eq!(
            (seen.status, &seen.said),
            (Some(1), &None),
            "{to}: {seen:?}"
        );
    }
    place.write("program.ken", PROGRAM);
    let seen = place.run(Path::new("cache"), "program.ken", &["reader!!"]);
    assert_eq!((seen.status, seen.said), (Some(1), None));
    assert!(seen.stderr.contains("KEN_MODULE_CACHE"), "{}", seen.stderr);
}

/// A changed module two steps away is checked again, and a damaged file is not
/// believed.
#[test]
fn a_program_runs_what_the_source_says() {
    let place = Place::new();
    let cache = place.path("cache");
    let said = || place.run(&cache, "program.ken", &["reader!!"]).stdout;
    assert_eq!(said(), "good day, reader!!!\n");
    place.write("catalog/packages/Far.ken", &FAR.replace("day", "night"));
    assert_eq!(said(), "good night, reader!!!\n");
    assert_eq!(said(), "good night, reader!!!\n");
    place.write("catalog/packages/Far.ken", FAR);
    assert_eq!(said(), "good day, reader!!!\n");
    let mut pending = vec![cache.clone()];
    while let Some(path) = pending.pop() {
        if path.is_dir() {
            let entries = std::fs::read_dir(&path).expect("a folder");
            pending.extend(entries.map(|entry| entry.expect("an entry").path()));
        } else {
            let file = std::fs::OpenOptions::new().append(true).open(&path);
            file.expect("the file").write_all(b"x").expect("a file");
        }
    }
    assert_eq!(said(), "good day, reader!!!\n");
}

/// AC-2. The program mentions constructors, a class of the catalog and values of
/// units that it imports, and no more than a part of these units is admitted.
#[test]
fn a_report_has_the_same_octets_with_saved_modules() {
    let place = Place::new();
    place.write("catalog/packages/Program.ken", PROGRAM);
    for file in ["program.ken", "catalog/packages/Program.ken"] {
        for route in ["check", "run"] {
            let folder = tempfile::tempdir().expect("a folder");
            let cache = folder.path().join("cache");
            let report = |cache: &Path| {
                let path = place.path("report");
                let mut command = place.command(route, cache);
                command.stdin(Stdio::null());
                command.arg("--resolution-report=report").arg(file);
                let seen = place.seen(command);
                let report = std::fs::read_to_string(&path).expect("a report");
                std::fs::remove_file(&path).expect("the report");
                (seen, report)
            };
            let source = report(Path::new("off"));
            assert_eq!(source.0.status, Some(0), "{:?}", source.0);
            for name in ["\"Pace.Fast\"", "\"line\"", "\"Near\"", "\"Far\""] {
                assert!(source.1.contains(name), "{name} in {}", source.1);
            }
            for _ in 0..2 {
                assert_eq!(report(&cache), source, "{route} {file}");
                assert!(count(&cache) > 0, "nothing is saved");
            }
        }
    }
}
