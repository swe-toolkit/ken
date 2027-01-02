//! `examples/tee/tee.ken.md` on a real host, through `ken run`.
//!
//! Every expected output is a constant or the input itself. Each message and
//! exit code was recorded from GNU `tee` 9.7 with `LC_ALL=C` on the same
//! bytes and arguments, except where a test says it pins one of the tool's
//! stated divergences.
//!
//! One more test builds the tool natively and compares that program with
//! `ken run`.
#![cfg(target_os = "linux")]

use std::fs::File;
use std::io::{Read, Write};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use tempfile::TempDir;

// A run took 12 to 55 s on a busy shared machine, checking included. The
// watchdog leaves room for a shared CI runner.
const RUN: Duration = Duration::from_secs(240);

const PROFILE: &str = r#"{"runtime":{"invocation_epochs":18446744073709551615},"call_events":{"event_generations":18446744073709551615,"live_pending_slots":64},"invocation":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536},"persistent":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536}}"#;

const HELP: &str = "\
usage: tee [OPTION]... [FILE]...
Copy standard input to standard output and to each FILE.

  -a, --append   add to the end of each FILE
  -p             go on when nobody reads standard output
      --help     print this text
      --version  print the tool's name
";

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

fn tool() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/tee/tee.ken.md")
}

/// The tool in `dir`. Its stderr goes to a file beside `dir`'s contents.
fn tee(dir: &TempDir, args: &[&str], stdin: Stdio, stdout: Stdio) -> Child {
    let mut command = command(dir, args);
    command.stdin(stdin).stdout(stdout);
    command.spawn().expect("spawn ken run")
}

fn command(dir: &TempDir, args: &[&str]) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_ken"));
    command
        .arg("run")
        .arg(tool())
        .arg("--")
        .args(args)
        .current_dir(dir.path())
        .env_remove("RUST_MIN_STACK")
        .env_remove("POSIXLY_CORRECT")
        .stderr(File::create(messages(dir)).unwrap());
    command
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
    assert!(std::fs::read(&stdout).unwrap() == input, "stdout");
}

/// The same for a run that an option ends: it prints `printed`, and the old file `x` stays.
fn assert_ended_early(args: &[&str], code: i32, printed: &str, stderr: &str) {
    let dir = directory(&[("x", b"old"), ("in", b"hey")]);
    let input = File::open(dir.path().join("in")).unwrap();
    let output = dir.path().join(".stdout");
    let child = command(&dir, args)
        .stdin(input)
        .stdout(File::create(&output).unwrap())
        .spawn()
        .expect("spawn ken run");
    assert_ended(&dir, child, code, stderr);
    assert_eq!(
        std::fs::read_to_string(&output).unwrap(),
        printed,
        "{args:?}"
    );
    assert_file(&dir, "x", b"old");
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
/// works, and exits 1, a stated divergence: GNU dies of SIGPIPE there. In
/// both `f` has got nothing.
#[test]
fn a_gone_reader_ends_the_copy() {
    for (args, code) in [(&["-p"][..], 0), (&["f"], 1)] {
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

/// Promise class: normative compatibility vector; the messages are GNU's. MEASURED: shortened and
/// joined options, what is wrong with one, and POSIXLY_CORRECT. CLAIMED: options are read as GNU
/// reads them, and a refused one ends the run before a file is opened. THE GAP: the options that
/// the tool does not have, which are in the next test.
#[test]
fn options_match_gnu() {
    let dir = directory(&[("x", b"old"), ("y", b"old")]);
    assert_tee(&dir, &["x", "--app"], b"hey", 0, "");
    assert_file(&dir, "x", b"oldhey");
    assert_tee(&dir, &["--a", "-p", "y"], b"hey", 0, "");
    assert_file(&dir, "y", b"oldhey");
    for (args, problem) in [
        (&["x", "-Q"][..], "invalid option -- 'Q'"),
        (&["-ax", "x"], "invalid option -- 'x'"),
        (&["-Q", "--help", "x"], "invalid option -- 'Q'"),
        (&["x", "--nope"], "unrecognized option '--nope'"),
        (
            &["--append=3", "x"],
            "option '--append' doesn't allow an argument",
        ),
        (
            &["--=x", "x"],
            "option '--=x' is ambiguous; possibilities: '--append' '--ignore-interrupts' \
             '--output-error' '--help' '--version'",
        ),
    ] {
        let help = "Try 'tee --help' for more information.\n";
        assert_ended_early(args, 1, "", &format!("tee: {problem}\n{help}"));
    }
    // The first operand ends the options, so `-a` names a file and `f` is replaced.
    let dir = directory(&[("f", b"old")]);
    let mut posix = command(&dir, &["f", "-a"]);
    posix
        .env("POSIXLY_CORRECT", "")
        .stdin(Stdio::null())
        .stdout(Stdio::null());
    assert_ended(&dir, posix.spawn().unwrap(), 0, "");
    assert_file(&dir, "f", b"");
    assert_file(&dir, "-a", b"");
}

/// Promise class: transition sentinel for the tool's own answers, each a stated divergence. GNU
/// has the options, and texts of its own. A row retires when the tool has the option.
#[test]
fn other_options_are_refused() {
    for (given, option) in [
        ("-i", "-i"),
        ("-ai", "-i"),
        ("--ignore", "--ignore-interrupts"),
        ("--output-error", "--output-error"),
        ("--out=warn", "--output-error"),
    ] {
        let message = format!("tee: unsupported option '{option}'\n");
        assert_ended_early(&["x", given], 1, "", &message);
    }
    assert_ended_early(&["x", "--help", "-Q"], 0, HELP, "");
    assert_ended_early(&["--vers", "x"], 0, "tee (Ken examples)\n", "");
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

/// Everything that a run leaves: its exit code, standard output, its messages, and each file
/// of its directory.
type Left = (Option<i32>, Vec<u8>, String, Vec<(String, Vec<u8>)>);

/// Runs `tool` in a fresh directory with an old file, a directory and a file that may not be
/// written. Every name stands in this directory.
fn left_by(mut tool: Command, args: &[&str], input: &[u8]) -> Left {
    let dir = directory(&[("old", b"before\n"), ("shut", b"shut\n")]);
    let shut = dir.path().join("shut");
    std::fs::set_permissions(&shut, PermissionsExt::from_mode(0o444)).unwrap();
    let streams = tempfile::tempdir_in("/tmp").unwrap();
    let stdin = streams.path().join("in");
    std::fs::write(&stdin, input).unwrap();
    let ended = tool
        .args(args)
        .current_dir(dir.path())
        .env_remove("RUST_MIN_STACK")
        .stdin(File::open(&stdin).unwrap())
        .output()
        .unwrap();
    let entries = std::fs::read_dir(dir.path()).unwrap();
    let files = entries
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.is_file());
    let mut files: Vec<_> = files
        .map(|path| {
            let name = path.file_name().unwrap().to_string_lossy().into_owned();
            (name, std::fs::read(path).unwrap())
        })
        .collect();
    files.sort();
    let messages = String::from_utf8_lossy(&ended.stderr).into_owned();
    (ended.status.code(), ended.stdout, messages, files)
}

/// LANG-NATIVE-FUNCTIONS-IN-A-LIST-MADE-AT-RUN-TIME, AC-3. The tool keeps one function for each
/// output in a list, and native code has no value for a function. Promise class: durable
/// invariant. MEASURED: the native program against `ken run` on fifteen command lines: exit
/// code, standard output, messages and every file. CLAIMED: the two are one tool. THE GAP:
/// outputs that fail while the tool runs, and readers that go away, are tried with `ken run`
/// alone, by the tests above.
#[test]
fn the_native_program_equals_the_interpreter() {
    let directory = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    let [profile, artifact] = ["profile.json", "artifact"].map(|name| directory.path().join(name));
    std::fs::write(&profile, PROFILE).unwrap();
    let started = Instant::now();
    let built = Command::new(env!("CARGO_BIN_EXE_ken"))
        .arg("native-build")
        .args([&tool(), &artifact, &profile])
        .output()
        .unwrap();
    assert!(built.status.success(), "native build: {built:?}");
    eprintln!("tee: built in {:?}", started.elapsed());
    let large = three_reads();
    let rows: [(&[&str], &[u8]); 15] = [
        (&[], b"abc\n"),
        (&["f"], b"abc\n"),
        (&["f", "g"], &large),
        (&["-a", "f"], b"more\n"),
        (&["-a", "old", "new"], b"more\n"),
        (&["old"], b"x"),
        (&["d"], b"abc\n"),
        (&["f", "d", "g"], b"abc\n"),
        (&["-a", "d", "f"], b"abc\n"),
        (&["", "f"], b"abc\n"),
        (&["f", "f"], b"abc\n"),
        (&["shut"], b"abc\n"),
        (&["-p", "f"], b""),
        (&["--nope"], b"abc\n"),
        (&["f", "g", "h", "i", "j"], &large),
    ];
    for (args, input) in rows {
        let mut interpreter = Command::new(env!("CARGO_BIN_EXE_ken"));
        interpreter.arg("run").arg(tool()).arg("--");
        let native = Command::new(artifact.join("ken-starter"));
        let [interpreted, native] = [interpreter, native].map(|tool| left_by(tool, args, input));
        assert!(
            native == interpreted,
            "{args:?}: {:?} and {:?}",
            (native.0, &native.2),
            (interpreted.0, &interpreted.2)
        );
        assert!(interpreted.1 == input || args == ["--nope"], "{args:?}");
    }
}
