//! APP-COREUTILS-FAILED-WRITE-EXITS-ONE: seven tools of `examples/` whose output cannot be
//! written, where something else happens too: a refused operand, a file that cannot be closed,
//! no output at all, or a pipe whose reader has gone.
//!
//! The answers for `/dev/full` are those of GNU coreutils 9.7 with `LC_ALL=C`, recorded; no test
//! runs a tool of the machine. A lost line and nothing else is tested with each tool.
#![cfg(target_os = "linux")]

use std::fs::File;
use std::os::fd::OwnedFd;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

struct Run {
    dir: tempfile::TempDir,
    preload: Option<PathBuf>,
}

/// The exit code and standard error.
type Ended = (Option<i32>, String);

const FULL: &str = "write error: No space left on device\n";

fn full() -> Stdio {
    File::options()
        .write(true)
        .open("/dev/full")
        .unwrap()
        .into()
}

/// A pipe that nobody will read.
fn pipe_without_a_reader() -> Stdio {
    let (reader, writer) = std::io::pipe().unwrap();
    drop(reader);
    OwnedFd::from(writer).into()
}

impl Run {
    fn with(files: &[(&str, &[u8])]) -> Run {
        let dir = tempfile::tempdir().unwrap();
        for (name, octets) in files {
            std::fs::write(dir.path().join(name), octets).unwrap();
        }
        Run { dir, preload: None }
    }

    /// Runs `TOOL ARGUMENT...` with the file `input` as standard input, or with none.
    fn ends(&self, command: &str, input: Option<&str>, stdout: Stdio) -> Ended {
        let mut words = command.split(' ');
        let tool = words.next().unwrap();
        let page = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join(format!("../../examples/{tool}/{tool}.ken.md"));
        let mut run = Command::new(env!("CARGO_BIN_EXE_ken"));
        run.arg("run").arg(page).arg("--").args(words);
        run.current_dir(self.dir.path())
            .env_remove("RUST_MIN_STACK")
            .stdin(match input {
                Some(name) => File::open(self.dir.path().join(name)).unwrap().into(),
                None => Stdio::null(),
            })
            .stdout(stdout);
        if let Some(library) = &self.preload {
            run.env("LD_PRELOAD", library)
                .env("FAIL_CLOSE", "/closed")
                .env("FAIL_CLOSE_WORKER", "KEN_CLI_WORKER_CHILD_FAULT_FD");
        }
        let ended = run.stderr(Stdio::piped()).output().unwrap();
        (
            ended.status.code(),
            String::from_utf8(ended.stderr).unwrap(),
        )
    }

    /// Asserts what each command says and its exit code, with every write to stdout failing.
    fn into_full(&self, rows: &[(&str, Option<&str>, i32, &str)]) {
        for (command, input, code, said) in rows {
            let ended = self.ends(command, *input, full());
            assert_eq!(ended, (Some(*code), (*said).to_owned()), "{command}");
        }
    }
}

/// Promise class: normative compatibility vector. Empty output is not written, so nothing is
/// lost, and a tool that has refused its operand has nothing to write.
#[test]
fn no_output_cannot_be_lost() {
    let run = Run::with(&[("empty", b"")]);
    run.into_full(&[
        ("base32 empty", None, 0, ""),
        ("base64 empty", None, 0, ""),
        ("expand empty", None, 0, ""),
        ("seq 1 0", None, 0, ""),
        ("numfmt --to=si", Some("empty"), 0, ""),
        ("unexpand empty", None, 0, ""),
        ("numfmt --to=si x", None, 2, "numfmt: invalid number: 'x'\n"),
    ]);
}

/// Promise class: normative compatibility vector. A refused number is still named after a lost
/// result, also from a later read, and the exit code is then 1 and not 2. The reason of the loss
/// is left out if a message came after it.
#[test]
fn numfmt_goes_on_after_a_lost_result() {
    // The first read of 4096 octets ends inside of the third line.
    let long = format!("1000\n5\n{}1\nx\n", "0".repeat(4200));
    let run = Run::with(&[("long", long.as_bytes()), ("lines", b"1000\n5")]);
    let refused = "numfmt: invalid number: 'x'\nnumfmt: write error\n";
    let lost = format!("numfmt: {FULL}");
    run.into_full(&[
        ("numfmt --to=si 1000 x", None, 1, refused),
        ("numfmt --to=si", Some("long"), 1, refused),
        ("numfmt --to=si", Some("lines"), 1, &lost),
    ]);
}

/// Promise class: normative compatibility vector. Later operands are still read, and named if
/// they cannot be, until more than 4096 octets are lost since the last message.
#[test]
fn unexpand_goes_on_after_a_lost_output() {
    let line = |octets: usize| [vec![b'x'; octets - 1], vec![b'\n']].concat();
    let (most, over) = (line(4096), line(4097));
    let run = Run::with(&[("f", b"        c\n"), ("most", &most), ("over", &over)]);
    let lost = format!("unexpand: {FULL}");
    let nope = "unexpand: nope: No such file or directory\n";
    let after = format!("{nope}unexpand: write error\n");
    let before = format!("{nope}{lost}");
    let nor = nope.replace("nope", "nor");
    let both = format!("{nope}{nor}unexpand: write error\n");
    run.into_full(&[
        ("unexpand f nope", None, 1, &after),
        ("unexpand nope f", None, 1, &before),
        ("unexpand f nope f nor", None, 1, &both),
        ("unexpand most nope", None, 1, &after),
        ("unexpand most nope most nor", None, 1, &both),
        ("unexpand over nope", None, 1, &lost),
        ("unexpand most f nope", None, 1, &lost),
        ("unexpand f nope over nor", None, 1, &before),
    ]);
}

/// AC-2. Promise class: normative compatibility vector for the row with a good output, and for
/// the exit code of the other; GNU names the file there as well, since it reads on after a small
/// loss. MEASURED: `expand` with a file whose close fails. CLAIMED: a failed write is reported
/// whether or not the file can be closed. The first row shows that the close does fail.
#[cfg(target_arch = "x86_64")]
#[test]
fn expand_names_the_write_although_the_close_fails() {
    let mut run = Run::with(&[
        ("closed", b"a\tb\n"),
        ("fail_close.c", include_bytes!("support/fail_close.c")),
    ]);
    let library = run.dir.path().join("libfail_close.so");
    let compiled = Command::new("cc")
        .args(["-Wall", "-shared", "-fPIC", "-o"])
        .args([&library, &run.dir.path().join("fail_close.c")])
        .status()
        .expect("compile the close preload");
    assert!(compiled.success(), "the close preload did not compile");
    run.preload = Some(library);
    let unclosed = "expand: closed: Input/output error\n".to_owned();
    let good = run.ends("expand closed", None, Stdio::null());
    assert_eq!(good, (Some(1), unclosed));
    run.into_full(&[("expand closed", None, 1, &format!("expand: {FULL}"))]);
}

/// Promise class: normative compatibility vector, for what the tools themselves say. GNU's are
/// ended by SIGPIPE. The run ends at once: `numfmt` and `unexpand` do not come to what they
/// would refuse.
#[test]
fn a_pipe_without_a_reader_is_a_write_error() {
    let long = format!("1000\n{}1\nx\n", "0".repeat(4200));
    let run = Run::with(&[("f", b"a\tb\n"), ("long", long.as_bytes())]);
    for (command, input) in [
        ("base32 f", None),
        ("base64 f", None),
        ("date -u", None),
        ("expand f", None),
        ("numfmt --to=si", Some("long")),
        ("seq 3", None),
        ("unexpand f nope", None),
    ] {
        let tool = command.split(' ').next().unwrap();
        let said = format!("{tool}: write error: Broken pipe\n");
        let ended = run.ends(command, input, pipe_without_a_reader());
        assert_eq!(ended, (Some(1), said), "{command}");
    }
}
