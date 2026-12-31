//! `examples/tee/tee.ken.md` on a real host, through `ken run`.
//!
//! Every expected output is a constant or the input itself. Each message and
//! exit code was recorded from GNU `tee` 9.7 with `LC_ALL=C` on the same
//! bytes and arguments, except where a test says it pins one of the tool's
//! stated divergences.
#![cfg(target_os = "linux")]

use std::fs::File;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use tempfile::TempDir;

// A run took 12 to 55 s on a busy shared machine, checking included. The
// watchdog leaves room for a shared CI runner.
const RUN: Duration = Duration::from_secs(240);

const USAGE: &str = "usage: tee [-a] [-p] [FILE]...\n";

/// Three reads of the tool's 4096-octet buffer, with no two octets 4096
/// apart equal, so a chunk written at another chunk's offset shows.
fn three_reads() -> Vec<u8> {
    (0..10_000u32).map(|i| (i % 251) as u8).collect()
}

/// A fresh directory holding `files` and an empty directory `d`.
fn directory(files: &[(&str, &[u8])]) -> TempDir {
    let dir = tempfile::tempdir_in("/tmp").unwrap();
    std::fs::create_dir(dir.path().join("d")).unwrap();
    for (name, bytes) in files {
        std::fs::write(dir.path().join(name), bytes).unwrap();
    }
    dir
}

/// The tool in `dir`. Its stderr goes to a file beside `dir`'s contents.
fn tee(dir: &TempDir, args: &[&str], stdin: Stdio, stdout: Stdio) -> Child {
    let tool = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/tee/tee.ken.md");
    Command::new(env!("CARGO_BIN_EXE_ken"))
        .arg("run")
        .arg(tool)
        .arg("--")
        .args(args)
        .current_dir(dir.path())
        .env_remove("RUST_MIN_STACK")
        .stdin(stdin)
        .stdout(stdout)
        .stderr(File::create(messages(dir)).unwrap())
        .spawn()
        .expect("spawn ken run")
}

fn messages(dir: &TempDir) -> PathBuf {
    dir.path().join(".stderr")
}

/// Waits for the exit code, and asserts it and the messages.
fn assert_ended(dir: &TempDir, mut child: Child, code: i32, stderr: &str) {
    let started = Instant::now();
    let status = loop {
        if let Some(status) = child.try_wait().unwrap() {
            break status;
        }
        if started.elapsed() > RUN {
            let _ = child.kill();
            let _ = child.wait();
            panic!("ken run exceeded {RUN:?}");
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    eprintln!("tee: {:?} (watchdog {RUN:?})", started.elapsed());
    let written = std::fs::read(messages(dir)).unwrap();
    assert_eq!(String::from_utf8_lossy(&written), stderr);
    assert_eq!(status.code(), Some(code));
}

/// Runs the tool on `input` from a file, and asserts its stdout, messages
/// and exit code.
fn assert_tee(dir: &TempDir, args: &[&str], input: &[u8], code: i32, stderr: &str) {
    let streams = tempfile::tempdir_in("/tmp").unwrap();
    let (stdin, stdout) = (streams.path().join("in"), streams.path().join("out"));
    std::fs::write(&stdin, input).unwrap();
    let child = tee(
        dir,
        args,
        File::open(&stdin).unwrap().into(),
        File::create(&stdout).unwrap().into(),
    );
    assert_ended(dir, child, code, stderr);
    let expected = if stderr == USAGE { b"" } else { input };
    assert!(std::fs::read(&stdout).unwrap() == expected, "stdout");
}

#[track_caller]
fn assert_file(dir: &TempDir, name: &str, expected: &[u8]) {
    let found = std::fs::read(dir.path().join(name)).unwrap();
    assert!(
        found == expected,
        "{name} holds {} octets, not the expected {}",
        found.len(),
        expected.len()
    );
}

/// Promise class: normative compatibility vector. The second input takes
/// three reads, so it is red if a chunk is written at the wrong offset. The
/// old contents of `x` are longer than the first input.
#[test]
fn every_output_gets_the_input() {
    let dir = directory(&[("x", b"old contents")]);
    for input in [&b"hey\n"[..], &three_reads()] {
        assert_tee(&dir, &["x", "y"], input, 0, "");
        assert_file(&dir, "x", input);
        assert_file(&dir, "y", input);
    }
}

/// Promise class: normative compatibility vector. The second row takes three
/// reads and creates its file.
#[test]
fn append_adds_to_the_end() {
    let dir = directory(&[("x", b"old")]);
    assert_tee(&dir, &["-a", "x"], b"hey", 0, "");
    assert_file(&dir, "x", b"oldhey");
    let input = three_reads();
    assert_tee(&dir, &["new", "--append"], &input, 0, "");
    assert_file(&dir, "new", &input);
}

/// Promise class: normative compatibility vector. Two opens of one file
/// write the same place; two appends do not.
#[test]
fn a_file_named_twice() {
    let dir = directory(&[]);
    assert_tee(&dir, &["s", "s"], b"hey", 0, "");
    assert_file(&dir, "s", b"hey");
    assert_tee(&dir, &["-a", "t", "t"], b"hey", 0, "");
    assert_file(&dir, "t", b"heyhey");
}

/// Promise class: normative compatibility vector. Files that do not open are
/// named in order, and the others get the input.
#[test]
fn files_that_do_not_open_are_named_and_skipped() {
    let messages = "tee: d: Is a directory\ntee: no/such: No such file or directory\n";
    for args in [&["d", "no/such", "z"][..], &["-a", "d", "no/such", "z"]] {
        let dir = directory(&[]);
        assert_tee(&dir, args, b"hey", 1, messages);
        assert_file(&dir, "z", b"hey");
    }
}

/// Promise class: normative compatibility vector. The empty name is a
/// missing file, and names are quoted as a shell would need them.
#[test]
fn names_in_messages() {
    let dir = directory(&[]);
    let empty = "tee: '': No such file or directory\n";
    assert_tee(&dir, &[""], b"hey", 1, empty);
    assert_tee(&dir, &["-a", ""], b"hey", 1, empty);
    assert_tee(
        &dir,
        &["a b/c", "it's/x"],
        b"hey",
        1,
        "tee: 'a b/c': No such file or directory\n\
         tee: \"it's/x\": No such file or directory\n",
    );
}

/// Promise class: normative compatibility vector. The file is opened before
/// the first read, so it exists.
#[test]
fn a_read_error_is_reported() {
    let dir = directory(&[]);
    let child = tee(
        &dir,
        &["f"],
        File::open(dir.path().join("d")).unwrap().into(),
        Stdio::null(),
    );
    assert_ended(&dir, child, 1, "tee: read error: Is a directory\n");
    assert_file(&dir, "f", b"");
}

/// Promise class: normative compatibility vector. Standard output fails on
/// the first of three chunks. It is reported once, and `w` gets them all.
#[test]
fn a_failed_output_does_not_stop_the_others() {
    let dir = directory(&[]);
    let input = three_reads();
    std::fs::write(dir.path().join("in"), &input).unwrap();
    let child = tee(
        &dir,
        &["w"],
        File::open(dir.path().join("in")).unwrap().into(),
        File::options()
            .write(true)
            .open("/dev/full")
            .unwrap()
            .into(),
    );
    assert_ended(
        &dir,
        child,
        1,
        "tee: 'standard output': No space left on device\n",
    );
    assert_file(&dir, "w", &input);
}

/// Promise class: durable invariant. With the input still open, each piece
/// reaches the reader of stdout and the file. That is red if the host keeps
/// what it was given. No piece holds a newline, because a line buffer writes out
/// whole lines by itself and would hide the fault.
#[test]
fn input_reaches_every_output_before_it_ends() {
    let dir = directory(&[]);
    let mut child = tee(&dir, &["f"], Stdio::piped(), Stdio::piped());
    let mut stdin = child.stdin.take().unwrap();
    let mut stdout = child.stdout.take().unwrap();
    let (send, received) = mpsc::channel();
    std::thread::spawn(move || {
        let mut buffer = [0; 64];
        while let Ok(count @ 1..) = stdout.read(&mut buffer) {
            if send.send(buffer[..count].to_vec()).is_err() {
                break;
            }
        }
    });
    let (mut sent, mut seen) = (Vec::new(), Vec::new());
    for piece in [&b"first"[..], b"second"] {
        stdin.write_all(piece).unwrap();
        sent.extend_from_slice(piece);
        let deadline = Instant::now() + RUN;
        while seen.len() < sent.len() {
            let left = deadline.saturating_duration_since(Instant::now());
            match received.recv_timeout(left) {
                Ok(octets) => seen.extend(octets),
                Err(error) => {
                    let _ = child.kill();
                    let _ = child.wait();
                    panic!("stdout gave {seen:?} of {sent:?}: {error}");
                }
            }
        }
        assert_eq!(seen, sent);
        // The file is written after stdout, so it may be a moment behind.
        while std::fs::read(dir.path().join("f")).unwrap() != sent {
            if Instant::now() > deadline {
                let _ = child.kill();
                let _ = child.wait();
                panic!("f did not get {sent:?} in {RUN:?}");
            }
            std::thread::sleep(Duration::from_millis(20));
        }
    }
    assert!(
        child.try_wait().unwrap().is_none(),
        "the input is still open"
    );
    drop(stdin);
    assert_ended(&dir, child, 0, "");
}

/// Starts the tool with nobody reading its stdout.
fn tee_without_a_reader(dir: &TempDir, args: &[&str]) -> Child {
    let mut child = tee(dir, args, Stdio::piped(), Stdio::piped());
    drop(child.stdout.take());
    child
}

/// Promise class: normative compatibility vector. The file still gets all
/// three chunks.
#[test]
fn with_p_a_gone_reader_is_ignored() {
    let dir = directory(&[]);
    let mut child = tee_without_a_reader(&dir, &["-p", "f"]);
    let input = three_reads();
    child.stdin.take().unwrap().write_all(&input).unwrap();
    assert_ended(&dir, child, 0, "");
    assert_file(&dir, "f", &input);
}

/// Promise class: normative compatibility vector for `-p`, as in
/// `yes | tee -p | true`. The input never ends, so the tool has to stop by
/// itself once no output is left. Without `-p` it stops although `f` still
/// works, and exits 3, a stated divergence: GNU dies of SIGPIPE there. In
/// both `f` has got nothing.
#[test]
fn a_gone_reader_ends_the_copy() {
    for (args, code) in [(&["-p"][..], 0), (&["f"], 3)] {
        let dir = directory(&[("f", b"")]);
        let mut child = tee_without_a_reader(&dir, args);
        let mut stdin = child.stdin.take().unwrap();
        let writer = std::thread::spawn(move || while stdin.write_all(b"y\n").is_ok() {});
        assert_ended(&dir, child, code, "");
        writer.join().unwrap();
        assert_file(&dir, "f", b"");
    }
}

/// Promise class: normative compatibility vector. A cluster after an
/// operand, and `--` before a file named `-a`. The operand `-` is a file.
#[test]
fn options_and_operands_mix() {
    let dir = directory(&[("x", b"old"), ("-a", b"old")]);
    assert_tee(&dir, &["x", "-pa", "-", "--", "-a"], b"hey", 0, "");
    assert_file(&dir, "x", b"oldhey");
    assert_file(&dir, "-a", b"oldhey");
    assert_file(&dir, "-", b"hey");
}

/// Promise class: normative compatibility vector; the tool's own usage line
/// for what it does not support, a stated divergence. No file is opened.
#[test]
fn other_options_print_the_usage_line() {
    for option in ["-i", "--output-error", "-ax"] {
        let dir = directory(&[("x", b"old")]);
        assert_tee(&dir, &["x", option], b"hey", 1, USAGE);
        assert_file(&dir, "x", b"old");
    }
}

/// Promise class: normative compatibility vector. A named pipe as FILE gets the text, and is
/// a stated divergence with `-a`: the host appends only to a file with offsets, and GNU writes
/// to the pipe there too.
#[test]
fn a_named_pipe_gets_the_text() {
    let dir = directory(&[]);
    let pipe = dir.path().join("pipe");
    let made = std::process::Command::new("mkfifo").arg(&pipe).status();
    assert!(made.unwrap().success(), "mkfifo");
    // Without another end the tool would wait for one when it opens the pipe.
    let mut both_ends = std::fs::File::options();
    let mut both_ends = both_ends.read(true).write(true).open(&pipe).unwrap();
    assert_tee(&dir, &["pipe", "z"], b"hey", 0, "");
    let mut text = [0; 3];
    both_ends.read_exact(&mut text).unwrap();
    assert_eq!(&text, b"hey");
    assert_tee(
        &dir,
        &["-a", "pipe"],
        b"hey",
        1,
        "tee: pipe: Illegal seek\n",
    );
    assert_file(&dir, "z", b"hey");
}
