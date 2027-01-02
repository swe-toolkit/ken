//! APP-COREUTILS-SHUF: `examples/shuf/shuf.ken.md`, checked and run.
//!
//! The expected exit codes, messages and files, and the lines before they are
//! put in order, are what GNU coreutils 9.7 `shuf` gave with `LC_ALL=C` for the
//! same arguments, input and files, recorded as constants. No test runs a `shuf`
//! program. The tests named `*_as_stated` pin the tool's own answers and say what
//! GNU does.
//!
//! A `ken run` of this tool spends most of its time checking proofs. So a row
//! test checks the tool once, forks, and runs the checked program in one child
//! for each row, on the real host, with the library function behind `ken run`.
//! The tests with fixed random octets go through `ken run` itself, since they
//! replace the host's `/dev/urandom`.
#![cfg(target_os = "linux")]

use std::fs::File;
use std::io::{Read, Write};
use std::os::fd::AsRawFd;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use ken_elaborator::modules::{discover_source_path, SourcePathKind};
use ken_elaborator::{ElabEnv, ElabResult};

// One run of `ken run`, checking included. The watchdog leaves room for a shared
// CI runner.
const RUN: Duration = Duration::from_secs(300);

// One row in a forked child, without the checking.
const ROW: Duration = Duration::from_secs(120);

// The stack `ken run` gives its elaboration and evaluation thread
// (`CLI_ELABORATION_STACK_BYTES` in ken-cli's main.rs). Stated so that these
// rows run on what the command runs on, not on the harness's default.
const STACK: usize = 256 * 1024 * 1024;

const POSSIBILITIES: &str = "option '--=x' is ambiguous; possibilities: '--echo' \
    '--input-range' '--head-count' '--output' '--random-source' '--repeat' \
    '--zero-terminated' '--help' '--version'";

const HELP: &str = "\
usage: shuf [OPTION]... [FILE]
       shuf -e [OPTION]... [LINE]...
       shuf -i LO-HI [OPTION]...
Write the lines of FILE, or of standard input, in a random order.

  -e, --echo               take each operand as a line
  -i, --input-range=LO-HI  take each number from LO to HI as a line
  -n, --head-count=COUNT   write at most COUNT lines
  -o, --output=FILE        write to FILE, not to standard output
  -r, --repeat             let a line come more than once
  -z, --zero-terminated    end lines with NUL instead of LF
      --help               print this text
      --version            print the tool's name
";

const TRY: &str = "Try 'shuf --help' for more information.\n";

/// The files in the folder of every row, besides `w`, which nobody may read, the
/// link `link` to `/dev/null` and the folder `d`. `no` is never there.
const FILES: [(&str, &[u8]); 9] = [
    ("f", b"a\nb\nc\n"),
    ("g", b"a\nb"),
    ("e", b""),
    ("z", b"x\0y\0"),
    ("h", b"3\n1\n2\n"),
    ("bl", b"a\n\n\nb"),
    ("nul", b"a\0b\nc\0"),
    ("ro", b"q\n"),
    ("w", b"a\n"),
];

fn tool() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/shuf/shuf.ken.md")
}

/// What a row must print or write.
enum Text {
    /// These octets, with the pieces that end in the octet in any order.
    AnyOrder(Vec<u8>, u8),
    /// So many lines, each one of these.
    Repeats(usize, &'static [&'static str]),
    /// So many different numbers, each from the first to the last.
    Distinct(usize, u64, u64),
}
use Text::{AnyOrder, Distinct, Repeats};

impl Text {
    /// What is wrong with `seen`, if anything.
    fn differs(&self, seen: &[u8]) -> Option<String> {
        let lines = || -> Vec<&str> { std::str::from_utf8(seen).unwrap_or("?").lines().collect() };
        let right = match self {
            AnyOrder(expected, end) => pieces(seen, *end) == pieces(expected, *end),
            Repeats(count, from) => {
                lines().len() == *count && lines().iter().all(|line| from.contains(line))
            }
            Distinct(count, first, last) => {
                let numbers = lines().into_iter().map(|line| line.parse::<u64>());
                let mut numbers: Vec<u64> = numbers.map(|n| n.unwrap_or(u64::MAX)).collect();
                numbers.sort_unstable();
                numbers.dedup();
                numbers.len() == *count && numbers.iter().all(|n| first <= n && n <= last)
            }
        };
        let expected = match self {
            AnyOrder(expected, _) => format!("in any order {}", shown(expected)),
            Repeats(count, from) => format!("{count} lines of {from:?}"),
            Distinct(count, first, last) => {
                format!("{count} different numbers from {first} to {last}")
            }
        };
        (!right).then(|| format!("{}\n  expected {expected}", shown(seen)))
    }
}

fn pieces(text: &[u8], end: u8) -> Vec<&[u8]> {
    let mut pieces: Vec<&[u8]> = text.split_inclusive(|octet| *octet == end).collect();
    pieces.sort_unstable();
    pieces
}

enum Stdout {
    Kept,
    /// `/dev/full`, which refuses every write.
    Full,
    /// A pipe that nobody reads.
    Gone,
}

/// One run in a folder of its own: its arguments, standard input and
/// environment, and what it must print, write and return.
struct Row {
    args: Vec<Vec<u8>>,
    input: &'static [u8],
    /// Standard input is the folder `d`.
    reads_folder: bool,
    env: Vec<(&'static str, &'static str)>,
    stdout_is: Stdout,
    code: i32,
    stdout: Text,
    stderr: String,
    /// A file and what it must hold, or None if it must not be there.
    file: Option<(&'static str, Option<Text>)>,
}

/// A row that ends with exit code 0 and these lines in any order, until it is
/// told otherwise.
fn row(args: &[&str], stdout: &[u8]) -> Row {
    Row {
        args: args.iter().map(|arg| arg.as_bytes().to_vec()).collect(),
        input: b"",
        reads_folder: false,
        env: vec![("LC_ALL", "C"), ("PATH", "/usr/bin:/bin")],
        stdout_is: Stdout::Kept,
        code: 0,
        stdout: lines(stdout),
        stderr: String::new(),
        file: None,
    }
}

fn lines(text: &[u8]) -> Text {
    AnyOrder(text.to_vec(), b'\n')
}

/// The arguments of a table entry, which have no spaces in them.
fn words(args: &str) -> Vec<&str> {
    args.split(' ').filter(|word| !word.is_empty()).collect()
}

impl Row {
    fn reads(mut self, input: &'static [u8]) -> Row {
        self.input = input;
        self
    }

    fn prints(mut self, stdout: Text) -> Row {
        self.stdout = stdout;
        self
    }

    fn into_full(mut self) -> Row {
        self.stdout_is = Stdout::Full;
        self
    }

    fn posix(mut self) -> Row {
        self.env.push(("POSIXLY_CORRECT", ""));
        self
    }

    fn writes(mut self, name: &'static str, contents: Text) -> Row {
        self.file = Some((name, Some(contents)));
        self
    }

    fn leaves_out(mut self, name: &'static str) -> Row {
        self.file = Some((name, None));
        self
    }

    /// Exit 1 with `shuf: ` and this line on standard error.
    fn reports(mut self, line: &str) -> Row {
        self.code = 1;
        self.stderr = format!("shuf: {line}\n");
        self
    }

    /// The same, and GNU's `Try` line.
    fn misuses(self, line: &str) -> Row {
        let mut row = self.reports(line);
        row.stderr.push_str(TRY);
        row
    }
}

fn fill(dir: &Path) {
    for (name, contents) in FILES {
        std::fs::write(dir.join(name), contents).unwrap();
    }
    for (name, mode) in [("ro", 0o444), ("w", 0)] {
        std::fs::set_permissions(dir.join(name), PermissionsExt::from_mode(mode)).unwrap();
    }
    std::fs::create_dir(dir.join("d")).unwrap();
    std::os::unix::fs::symlink("/dev/null", dir.join("link")).unwrap();
    let pipe = std::ffi::CString::new(dir.join("pipe").as_os_str().as_bytes()).unwrap();
    // SAFETY: `pipe` is a NUL-terminated path that outlives the call.
    assert_eq!(unsafe { libc::mkfifo(pipe.as_ptr(), 0o600) }, 0);
}

/// The octets for a message, cut short when there are many.
fn shown(octets: &[u8]) -> String {
    let start = octets[..octets.len().min(120)].escape_ascii();
    format!("{} octets \"{start}\"", octets.len())
}

type Program = (ElabEnv, Vec<ElabResult>);

/// Checks the tool the way `ken run` does.
fn checked_tool() -> Program {
    let found = discover_source_path(&tool()).expect("the tool exists");
    let source = std::fs::read_to_string(&found.canonical).expect("read the tool");
    let SourcePathKind::Isolated(root) = found.kind else {
        panic!("the tool is not a catalog package");
    };
    let roots: Vec<PathBuf> = root.into_iter().collect();
    let mut env = ElabEnv::new().expect("elaborator starts");
    let results = env
        .elaborate_isolated_ken_md_file_strict_v1(&roots, &source)
        .unwrap_or_else(|error| panic!("the tool does not check: {error:?}"));
    (env, results)
}

/// Runs `main` of the checked program for `row` in this forked child, whose
/// standard streams and working directory it replaces.
fn run_row(program: Program, row: &Row, dir: &Path, out: &Path) -> Result<i32, String> {
    let (env, results) = program;
    let text = |error: std::io::Error| error.to_string();
    let stdin = match row.reads_folder {
        true => File::open(dir.join("d")),
        false => File::open(out.join("stdin")),
    };
    let stdout = match row.stdout_is {
        Stdout::Kept => File::create(out.join("stdout")),
        Stdout::Full => File::options().write(true).open("/dev/full"),
        // The reader is dropped here.
        Stdout::Gone => {
            std::io::pipe().map(|(_, writer)| File::from(std::os::fd::OwnedFd::from(writer)))
        }
    };
    let stderr = File::create(out.join("stderr"));
    for (file, stream) in [(stdin, 0), (stdout, 1), (stderr, 2)] {
        let file = file.map_err(text)?;
        // SAFETY: both descriptors are open, and this process is a forked
        // child whose standard streams nothing else uses.
        if unsafe { libc::dup2(file.as_raw_fd(), stream) } != stream {
            return Err(text(std::io::Error::last_os_error()));
        }
    }
    std::env::set_current_dir(dir).map_err(text)?;
    let environment: Vec<(Vec<u8>, Vec<u8>)> = row
        .env
        .iter()
        .map(|(name, value)| ((*name).into(), (*value).into()))
        .collect();
    let seen = ken_cli::run_elaborated_program_effect_observation(
        env,
        results,
        &row.args,
        &environment,
        dir.as_os_str().as_bytes(),
        &mut ken_interp::PosixHost::new(),
    )
    .map_err(|error| format!("run error: {error:?}"))?;
    if let Some(error) = seen.terminal_error {
        return Err(format!("terminal error: {error:?}"));
    }
    // As the exit of `ken run` does.
    let _ = std::io::stdout().flush();
    Ok(seen.exit_status)
}

/// Checks the tool once, runs every row in its own child process, and fails
/// with all the rows that differ.
fn check_rows(name: &'static str, rows: Vec<Row>) {
    let worker = std::thread::Builder::new()
        .stack_size(STACK)
        .spawn(move || differing_rows(name, &rows))
        .unwrap();
    let failures = worker.join().expect("the row runner finished");
    assert!(failures.is_empty(), "\n{}", failures.join("\n"));
}

fn differing_rows(name: &str, rows: &[Row]) -> Vec<String> {
    let started = Instant::now();
    let program = checked_tool();
    eprintln!("{name}: checked: {:?}", started.elapsed());
    let mut failures = Vec::new();
    let mut longest = Duration::ZERO;
    for row in rows {
        let begun = Instant::now();
        let outer = tempfile::tempdir_in("/tmp").unwrap();
        let dir = tempfile::tempdir_in(outer.path()).unwrap();
        let out = tempfile::tempdir_in("/tmp").unwrap();
        fill(dir.path());
        // Opening a named pipe waits for its other end, in GNU too. This is
        // both ends, and it does not wait.
        let mut both_ends = File::options();
        both_ends.read(true).write(true);
        let mut pipe = both_ends.open(dir.path().join("pipe")).unwrap();
        std::fs::write(out.path().join("stdin"), row.input).unwrap();
        // The child writes through its copy of this process's standard
        // streams. Holding both locks across the fork, with nothing buffered,
        // means that no other thread holds one in the child, which has only
        // this thread and may take them again.
        let mut stdout = std::io::stdout().lock();
        let stderr = std::io::stderr().lock();
        stdout.flush().unwrap();
        // SAFETY: the child runs only the interpreter, which starts no thread
        // and takes no lock of the harness's but the two held here. It leaves
        // through `_exit`, so it never returns into the harness. glibc keeps
        // the allocator usable in a forked child.
        let child = unsafe { libc::fork() };
        assert!(child >= 0, "fork: {}", std::io::Error::last_os_error());
        if child == 0 {
            let ran = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                run_row(program, row, dir.path(), out.path())
            }));
            let (name, text) = match ran {
                Ok(Ok(code)) => ("code", code.to_string()),
                Ok(Err(error)) => ("error", error),
                Err(_) => ("error", "panic".to_owned()),
            };
            let _ = std::fs::write(out.path().join(name), text);
            // SAFETY: `_exit` ends the child at once, without unwinding.
            unsafe { libc::_exit(0) };
        }
        drop((stdout, stderr));
        let ended = wait_for(child);
        longest = longest.max(begun.elapsed());
        let read = |name: &str| std::fs::read(out.path().join(name)).unwrap_or_default();
        let lossy = |name: &str| String::from_utf8_lossy(&read(name)).into_owned();
        let shown_args = row.args.iter().map(|arg| arg.escape_ascii().to_string());
        let args: Vec<String> = shown_args.collect();
        if ended != Some(0) || !read("error").is_empty() {
            failures.push(format!("{args:?}: {ended:?}: {}", lossy("error")));
            continue;
        }
        let mut wrong = Vec::new();
        let (code, stderr, stdout) = (lossy("code"), lossy("stderr"), read("stdout"));
        if code != row.code.to_string() {
            wrong.push(format!("exit {code}, expected {}", row.code));
        }
        if stderr != row.stderr {
            wrong.push(format!("stderr {stderr:?}\n  expected {:?}", row.stderr));
        }
        if let Some(difference) = row.stdout.differs(&stdout) {
            wrong.push(format!("stdout {difference}"));
        }
        if let Some((name, expected)) = &row.file {
            let seen = match *name {
                "pipe" => Some(held_by(&mut pipe)),
                _ => std::fs::read(dir.path().join(name)).ok(),
            };
            match (&seen, expected) {
                (None, None) => {}
                (Some(seen), Some(expected)) => {
                    wrong.extend(expected.differs(seen).map(|how| format!("{name}: {how}")));
                }
                (seen, _) => wrong.push(format!("{name}: {:?}", seen.as_deref().map(shown))),
            }
        }
        if !wrong.is_empty() {
            failures.push(format!("{args:?}\n  {}", wrong.join("\n  ")));
        }
    }
    eprintln!(
        "{name}: {} rows: {:?}, the longest {longest:?} (watchdog {ROW:?})",
        rows.len(),
        started.elapsed()
    );
    failures
}

/// What the pipe holds. The octet more means that the read waits for nothing.
fn held_by(pipe: &mut File) -> Vec<u8> {
    pipe.write_all(b".").unwrap();
    let mut text = [0; 4096];
    let length = pipe.read(&mut text).unwrap();
    text[..length - 1].to_vec()
}

/// The child's exit code, or None if it was killed, by this watchdog or
/// otherwise.
fn wait_for(child: libc::pid_t) -> Option<i32> {
    let started = Instant::now();
    let mut status: libc::c_int = 0;
    loop {
        // SAFETY: `child` is this process's own child and is waited for only
        // here; `status` is a valid out-pointer.
        let waited = unsafe { libc::waitpid(child, &mut status, libc::WNOHANG) };
        if waited == child {
            return libc::WIFEXITED(status).then(|| libc::WEXITSTATUS(status));
        }
        let error = std::io::Error::last_os_error();
        assert!(
            waited == 0 || error.kind() == std::io::ErrorKind::Interrupted,
            "waitpid: {error}"
        );
        if started.elapsed() > ROW {
            // SAFETY: the child has not been reaped, so the id is still its own.
            unsafe { libc::kill(child, libc::SIGKILL) };
        }
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// AC-1. Promise class: normative compatibility vector (which lines GNU prints,
/// not their order).
#[test]
fn every_line_is_printed_once_as_by_gnu() {
    const F: &[u8] = b"a\nb\nc\n";
    let table: &[(&str, &[u8])] = &[
        ("f", F),
        ("g", b"a\nb\n"),
        ("e", b""),
        ("", b""),
        ("-", b""),
        ("-- f", F),
        ("--", b""),
        ("bl", b"a\n\n\nb\n"),
        ("nul", b"a\0b\nc\0\n"),
        ("-n 0 f", b""),
        ("-n 9 f", F),
        ("-n 007 f", F),
        ("-n +1 e", b""),
        ("-n 99999999999999999999999 f", F),
        ("-n 1 -n 0 f", b""),
        ("-n 0 -n 1 f", b""),
        ("-en1 a", b"a\n"),
        ("f -n1 -e", b"f\n"),
        ("-e", b""),
        ("-e a b c", F),
        ("-e -n0 a", b""),
        ("-i 1-3", b"1\n2\n3\n"),
        ("-i 01-03", b"1\n2\n3\n"),
        ("-i +1-3", b"1\n2\n3\n"),
        ("-i1-3 -n3", b"1\n2\n3\n"),
        ("-i 2-1", b""),
        ("-i 0-0", b"0\n"),
        ("-i 1-0", b""),
        ("-i 5-4 -n 3", b""),
        ("-i 18446744073709551615-18446744073709551614", b""),
        (
            "-i 18446744073709551615-18446744073709551615",
            b"18446744073709551615\n",
        ),
        (
            "-i 9223372036854775806-9223372036854775808",
            b"9223372036854775806\n9223372036854775807\n9223372036854775808\n",
        ),
        // Nothing is read for no lines, and nothing repeats.
        ("-n 0 no", b""),
        ("-n 0 w", b""),
        ("-n 0 d", b""),
        ("-r -n 0 no", b""),
        ("-r -n 0 e", b""),
        ("-i 5-4 -r -n 0", b""),
        ("-r -n 3 -e x", b"x\nx\nx\n"),
        ("-re x -n2", b"x\nx\n"),
        ("-r -n 3 -i 7-7", b"7\n7\n7\n"),
    ];
    let mut rows: Vec<Row> = table
        .iter()
        .map(|(args, out)| row(&words(args), out))
        .collect();
    for blanks in [" 3", "\t+3", "\u{b}3"] {
        rows.push(row(&["-n", blanks, "f"], F));
    }
    for range in [" 1-3", "1- +3", "\t1-\n3"] {
        rows.push(row(&["-i", range], b"1\n2\n3\n"));
    }
    rows.push(row(&["-e", ""], b"\n"));
    rows.push(row(&["-e", "a\nb"], b"a\nb\n"));
    rows.push(row(&[], F).reads(b"a\nb\nc"));
    rows.push(row(&["-"], F).reads(b"a\nb\nc\n"));
    // Lines that end in NUL.
    for (args, out) in [
        ("-z z", b"x\0y\0".as_slice()),
        ("-z f", b"a\nb\nc\n\0"),
        ("-z nul", b"a\0b\nc\0"),
        ("-e -z a b", b"a\0b\0"),
        ("-z -i 1-3", b"1\x002\x003\0"),
        ("-ez -- -n 3", b"-n\x003\0"),
        ("-zr -n 2 -e x", b"x\0x\0"),
    ] {
        rows.push(row(&words(args), b"").prints(AnyOrder(out.to_vec(), 0)));
    }
    // With POSIXLY_CORRECT the first operand ends the options.
    rows.push(row(&["-e", "a", "-n1", "b"], b"a\n-n1\nb\n").posix());
    rows.push(row(&["-e", "-n1", "a"], b"a\n").posix());
    rows.push(
        row(&["f", "-n", "1"], b"")
            .posix()
            .misuses("extra operand '-n'"),
    );
    check_rows("every_line_is_printed_once_as_by_gnu", rows);
}

/// AC-1. Promise class: durable invariant. MEASURED: the number of lines and
/// where they come from, for output that is random in more than its order.
/// CLAIMED: `-n` takes different lines, `-r` may take a line again, and a short
/// choice from a long range does not build the range, which no machine could
/// hold. THE GAP: chance is not tested here; `*_fixed_octets_*` tests the draws.
#[test]
fn a_choice_has_the_right_size_and_source() {
    const LETTERS: &[&str] = &["a", "b", "c"];
    let of = |args: &str, out: Text| row(&words(args), b"").prints(out);
    let trillion = 1_000_000_000_000;
    let rows = vec![
        of("-n 2 -i 1-3", Distinct(2, 1, 3)),
        of("-n 2 -n 5 -i 1-9", Distinct(2, 1, 9)),
        of("-i 1-10 -n 4", Distinct(4, 1, 10)),
        of("-i 1-10 -n 5", Distinct(5, 1, 10)),
        of("-i 1-10 -n 6", Distinct(6, 1, 10)),
        of("-i 1-1000000000000 -n 3", Distinct(3, 1, trillion)),
        of("-i 1-1000000000000 -n 300", Distinct(300, 1, trillion)),
        of(
            "-i 0-18446744073709551614 -n 3",
            Distinct(3, 0, u64::MAX - 1),
        ),
        of("-n 2 f", Repeats(2, LETTERS)),
        of("-r -n 50 f", Repeats(50, LETTERS)),
        of("-r -n 300 g", Repeats(300, LETTERS)),
        of("-r -n 200 -i 1-3", Repeats(200, &["1", "2", "3"])),
        of("-r -n 9 -i 1-1 -z", AnyOrder(b"1\0".repeat(9), 0)),
    ];
    check_rows("a_choice_has_the_right_size_and_source", rows);
}

/// AC-1. Promise class: normative compatibility vector (GNU's messages and exit
/// codes, and which of two errors is reported).
#[test]
fn refusals_match_gnu() {
    const RANGE: &str = "Value too large for defined data type";
    let misuses = [
        ("f g", "extra operand 'g'"),
        ("no g", "extra operand 'g'"),
        ("- -", "extra operand '-'"),
        ("-n", "option requires an argument -- 'n'"),
        ("-en", "option requires an argument -- 'n'"),
        ("-i", "option requires an argument -- 'i'"),
        ("-o", "option requires an argument -- 'o'"),
        ("-i 1-3 f", "extra operand 'f'"),
        ("-i 1-3 f g", "extra operand 'f'"),
        ("-i 1-3 -e", "cannot combine -e and -i options"),
        ("-e -i 1-3 f", "cannot combine -e and -i options"),
        ("-q", "invalid option -- 'q'"),
        ("-zq f", "invalid option -- 'q'"),
        ("-?", "invalid option -- '?'"),
        ("-h", "invalid option -- 'h'"),
        ("-q -n x", "invalid option -- 'q'"),
        ("--foo=1", "unrecognized option '--foo=1'"),
        ("--echo=1", "option '--echo' doesn't allow an argument"),
        ("--head-count", "option '--head-count' requires an argument"),
        ("--input 1-3 --ech", "cannot combine -e and -i options"),
        (
            "--h=1",
            "option '--h=1' is ambiguous; possibilities: '--head-count' '--help'",
        ),
        (
            "--random-source",
            "option '--random-source' requires an argument",
        ),
        ("--=x", POSSIBILITIES),
    ];
    let reports = [
        ("-n x f", "invalid line count: 'x'"),
        ("-n -1 f", "invalid line count: '-1'"),
        ("-n -0 f", "invalid line count: '-0'"),
        ("-ne 1 a", "invalid line count: 'e'"),
        ("-n3x f", "invalid line count: '3x'"),
        ("-n 1.5 f", "invalid line count: '1.5'"),
        ("-n + f", "invalid line count: '+'"),
        ("-n ++1 f", "invalid line count: '++1'"),
        ("-n 5 -n x f", "invalid line count: 'x'"),
        ("f g -n x", "invalid line count: 'x'"),
        ("-n x -q", "invalid line count: 'x'"),
        ("-i 3-1", "invalid input range: '3-1'"),
        ("-i 3", "invalid input range: '3'"),
        ("-i 1-x", "invalid input range: '1-x'"),
        ("-i -3-5", "invalid input range: '-3-5'"),
        ("-i 1--3", "invalid input range: '1--3'"),
        ("-i -", "invalid input range: '-'"),
        ("-i 1-", "invalid input range: '1-'"),
        ("-i +-3", "invalid input range: '+-3'"),
        ("-i 1-3-4", "invalid input range: '1-3-4'"),
        ("-i a'b-3", "invalid input range: 'a\\'b-3'"),
        ("-i 1-3 -i 2-4", "multiple -i options specified"),
        ("-i 1-3 -i x", "multiple -i options specified"),
        ("-i x -i 1-3", "invalid input range: 'x'"),
        (
            "-i 0-18446744073709551615 -n 0",
            "invalid input range: '0-18446744073709551615'",
        ),
        (
            "-i x-18446744073709551616",
            "invalid input range: 'x-18446744073709551616'",
        ),
        (
            "-i 5-18446744073709551616x",
            "invalid input range: '5-18446744073709551616x'",
        ),
        ("-i 1-18446744073709551615", "memory exhausted"),
        ("-r e", "no lines to repeat"),
        ("-r -n 2 e", "no lines to repeat"),
        ("-r -e", "no lines to repeat"),
        ("-i 5-4 -r", "no lines to repeat"),
        ("no", "no: No such file or directory"),
        ("it's", "\"it's\": No such file or directory"),
        (".", "read error: Is a directory"),
        ("w", "w: Permission denied"),
        ("-o out -o out2 f", "multiple output files specified"),
        ("-o out -o ./out f", "multiple output files specified"),
        ("-o a -o b -i x", "multiple output files specified"),
    ];
    let mut rows: Vec<Row> = Vec::new();
    rows.extend(misuses.map(|(args, why)| row(&words(args), b"").misuses(why)));
    rows.extend(reports.map(|(args, why)| row(&words(args), b"").reports(why)));
    for range in [
        "0-18446744073709551616",
        "18446744073709551616-1",
        "18446744073709551616",
        "18446744073709551616x-1",
    ] {
        let why = format!("invalid input range: '{range}': {RANGE}");
        rows.push(row(&["-i", range, "-n", "1"], b"").reports(&why));
    }
    rows.push(row(&["-n", "", "f"], b"").reports("invalid line count: ''"));
    rows.push(row(&["-n", "3 ", "f"], b"").reports("invalid line count: '3 '"));
    rows.push(row(&["-i", ""], b"").reports("invalid input range: ''"));
    rows.push(row(&["-i", "1 -3"], b"").reports("invalid input range: '1 -3'"));
    rows.push(row(&["a b"], b"").reports("'a b': No such file or directory"));
    rows.push(row(&[""], b"").reports("'': No such file or directory"));
    let mut folder = row(&[], b"").reports("read error: Is a directory");
    folder.reads_folder = true;
    rows.push(folder);
    check_rows("refusals_match_gnu", rows);
}

/// AC-1. Promise class: normative compatibility vector (the file of `-o`, when it
/// is made, and what a failed write says).
#[test]
fn output_files_and_failed_writes_match_gnu() {
    let of = |args: &str| row(&words(args), b"");
    let full = "write error: No space left on device";
    let mut long = vec![b'q'; 9000];
    long.push(b'\n');
    let long: &'static [u8] = long.leak();
    let rows = vec![
        of("-o out f").writes("out", lines(b"a\nb\nc\n")),
        of("-o out -o out f").writes("out", lines(b"a\nb\nc\n")),
        of("-o - f").writes("-", lines(b"a\nb\nc\n")),
        of("h -o h").writes("h", lines(b"1\n2\n3\n")),
        of("-e -o out a b").writes("out", lines(b"a\nb\n")),
        of("-i 1-3 -o out").writes("out", lines(b"1\n2\n3\n")),
        // More than one write, and a line longer than the buffer.
        of("-r -n 3000 -i 7-7 -o out").writes("out", lines(&b"7\n".repeat(3000))),
        of("-o out").reads(long).writes("out", lines(long)),
        of("").reads(long).prints(lines(long)),
        of("-n 0 -o out f").writes("out", lines(b"")),
        of("-o out no")
            .reports("no: No such file or directory")
            .leaves_out("out"),
        of("-o out d")
            .reports("read error: Is a directory")
            .leaves_out("out"),
        of("-r e -o out")
            .reports("no lines to repeat")
            .writes("out", lines(b"")),
        of("-o none/x f").reports("none/x: No such file or directory"),
        of("-o none/x no").reports("no: No such file or directory"),
        of("-n 0 -o none/x no").reports("none/x: No such file or directory"),
        of("-r -o none/x e").reports("none/x: No such file or directory"),
        of("-o d f").reports("d: Is a directory"),
        of("-o . f").reports(".: Is a directory"),
        of("-o pipe f").writes("pipe", lines(b"a\nb\nc\n")),
        of("-o d/ f").reports("d/: Is a directory"),
        of("-o f/x g").reports("f/x: Not a directory"),
        of("-o ro f").reports("ro: Permission denied"),
        row(&["-o", "", "f"], b"").reports("'': No such file or directory"),
        of("f").into_full().reports(full),
        of("-i 1-100").into_full().reports(full),
        // No newline ends this output.
        of("-z z").into_full().reports(full),
        // Without -n these end only because the write fails.
        of("-r f").into_full().reports(full),
        of("-r -i 1-3").into_full().reports(full),
        of("-n 0 f").into_full(),
    ];
    check_rows("output_files_and_failed_writes_match_gnu", rows);
}

/// Promise class: transition sentinel for the divergences in the tool's text.
/// Each row says what GNU does. A row retires when the tool gains the option.
#[test]
fn each_divergence_is_as_stated() {
    let of = |args: &str| row(&words(args), b"");
    let rows = vec![
        // GNU takes its random numbers from the file.
        of("--random-source=f f").reports("unsupported option '--random-source'"),
        of("--ra f f").reports("unsupported option '--random-source'"),
        // GNU has texts of its own.
        of("-e --help -Q").prints(lines(HELP.as_bytes())),
        of("--vers a b").prints(lines(b"shuf (Ken examples)\n")),
        // GNU prints `Is a directory`, and makes nothing either.
        of("-o new/ f")
            .reports("new/: No such file or directory")
            .leaves_out("new"),
    ];
    check_rows("each_divergence_is_as_stated", rows);
}

/// Runs the tool through `ken run`, in a folder that `fill` made, with the
/// standard streams where the shell's `redirection` puts them. `library` is
/// loaded before all others.
fn ken_run(
    args: &str,
    redirection: &str,
    library: Option<PathBuf>,
) -> (Option<i32>, String, String) {
    let outer = tempfile::tempdir_in("/tmp").unwrap();
    let dir = tempfile::tempdir_in(outer.path()).unwrap();
    fill(dir.path());
    let out = tempfile::tempdir_in("/tmp").unwrap();
    let output = |name: &str| File::create(out.path().join(name)).unwrap();
    let mut command = Command::new("/bin/sh");
    command
        .args(["-c", &format!("exec \"$@\" {redirection}"), "sh"])
        .arg(env!("CARGO_BIN_EXE_ken"))
        .arg("run")
        .arg(tool())
        .arg("--")
        .args(words(args))
        .current_dir(dir.path())
        .env_remove("RUST_MIN_STACK")
        .env_remove("POSIXLY_CORRECT")
        .stdin(Stdio::null())
        .stdout(output("stdout"))
        .stderr(output("stderr"));
    if let Some(library) = library {
        command.env("LD_PRELOAD", library);
    }
    let started = Instant::now();
    let code = exit_code(started, command.spawn().expect("spawn ken run"));
    let read = |name: &str| std::fs::read_to_string(out.path().join(name)).unwrap();
    (code, read("stdout"), read("stderr"))
}

/// Promise class: transition sentinel for the stated divergences of the standard
/// streams. GNU ends by SIGPIPE when the reader has gone, and prints
/// `Bad file descriptor` for a closed stream. A row retires when `ken` leaves
/// SIGPIPE alone or the host reports a closed stream.
#[test]
fn closed_streams_end_as_stated() {
    let quiet = (Some(0), String::new(), String::new());
    std::thread::scope(|scope| {
        let input = scope.spawn(|| ken_run("-", "<&-", None));
        let output = ken_run("f", ">&-", None);
        assert_eq!(input.join().unwrap(), quiet, "closed standard input");
        assert_eq!(output, quiet, "closed standard output");
    });
    let mut gone = row(&words("-r f"), b"");
    gone.code = 1;
    gone.stdout_is = Stdout::Gone;
    check_rows("closed_streams_end_as_stated", vec![gone]);
}

/// The same with a replaced `/dev/urandom`. With `octets`, every request for
/// random octets gets the first ones of these. With None the host has no
/// entropy.
fn with_fixed_octets(args: &str, octets: Option<&[u8]>) -> (Option<i32>, String, String) {
    let made = tempfile::tempdir_in("/tmp").unwrap();
    let source = made.path().join("octets");
    if let Some(octets) = octets {
        std::fs::write(&source, octets).unwrap();
    }
    ken_run(args, "", Some(replaced_urandom(made.path(), &source)))
}

/// A library that opens `source` for `/dev/urandom`.
fn replaced_urandom(dir: &Path, source: &Path) -> PathBuf {
    let instead = source.to_str().unwrap();
    let one = |name: &str| {
        format!(
            "int {name}(const char *path, int flags, ...) {{\n\
             static int (*next)(const char *, int, ...) = 0;\n\
             if (!next) next = dlsym(RTLD_NEXT, \"{name}\");\n\
             if (!strcmp(path, \"/dev/urandom\")) path = \"{instead}\";\n\
             // Only a call that can make a file has a mode.\n\
             if (!(flags & O_CREAT) && (flags & O_TMPFILE) != O_TMPFILE)\n\
             return next(path, flags);\n\
             va_list rest; va_start(rest, flags); mode_t mode = va_arg(rest, mode_t);\n\
             va_end(rest);\n\
             return next(path, flags, mode);\n}}\n"
        )
    };
    let source = format!(
        "#define _GNU_SOURCE\n#include <dlfcn.h>\n#include <fcntl.h>\n\
         #include <stdarg.h>\n#include <string.h>\n{}{}",
        one("open"),
        one("open64")
    );
    let (file, library) = (dir.join("preload.c"), dir.join("preload.so"));
    std::fs::write(&file, source).unwrap();
    let status = Command::new("cc")
        .args(["-shared", "-fPIC", "-o"])
        .args([&library, &file])
        .arg("-ldl")
        .status()
        .expect("compile the preload");
    assert!(status.success(), "the preload does not compile");
    library
}

fn within_run(started: Instant, child: &mut std::process::Child, what: &str) {
    if started.elapsed() > RUN {
        let _ = child.kill();
        let _ = child.wait();
        panic!("{what}: exceeded {RUN:?}");
    }
    std::thread::sleep(Duration::from_millis(20));
}

fn exit_code(started: Instant, mut child: std::process::Child) -> Option<i32> {
    let status = loop {
        if let Some(status) = child.try_wait().unwrap() {
            break status;
        }
        within_run(started, &mut child, "ken run");
    };
    eprintln!("ken run: {:?} (watchdog {RUN:?})", started.elapsed());
    status.code()
}

/// AC-3. Promise class: durable invariant. MEASURED: the output for three lines
/// and six lists of three draws, one for each order of their sizes. CLAIMED: each
/// of the 6 orders is reached, and the draws alone decide which. THE GAP: that the
/// orders are equally likely follows from the sort of independent draws, and is
/// argued in the tool's text.
#[test]
fn six_fixed_octets_give_the_six_orders() {
    let draws = |sizes: [u8; 3]| sizes.map(|size| [size; 16]).concat();
    let orders = [
        ([1, 2, 3], "a\nb\nc\n"),
        ([1, 3, 2], "a\nc\nb\n"),
        ([2, 1, 3], "b\na\nc\n"),
        ([3, 1, 2], "b\nc\na\n"),
        ([2, 3, 1], "c\na\nb\n"),
        ([3, 2, 1], "c\nb\na\n"),
    ];
    let found: Vec<_> = std::thread::scope(|scope| {
        let halves: Vec<_> = orders
            .chunks(3)
            .map(|half| {
                scope.spawn(move || {
                    let run =
                        |(sizes, _): &([u8; 3], &str)| with_fixed_octets("f", Some(&draws(*sizes)));
                    half.iter().map(run).collect::<Vec<_>>()
                })
            })
            .collect();
        let joined = halves.into_iter().map(|half| half.join().unwrap());
        joined.collect::<Vec<_>>().concat()
    });
    let expected = orders.map(|(_, order)| (Some(0), order.to_owned(), String::new()));
    assert_eq!(found, expected);
}

/// Promise class: durable invariant. MEASURED: the places for draws at the edges
/// of the shares. CLAIMED: a place is the share of 2^64 that the draw falls into,
/// and a draw past the last share is dropped and drawn again, so no place is more
/// likely than another. With 3 places a share is (2^64 - 1) / 3, so the last draw
/// here is past the shares.
#[test]
fn fixed_octets_at_the_edges_of_a_share_give_its_place() {
    let share = u64::MAX / 3;
    let draws = [3 * share - 1, share - 1, share, 3 * share].map(u64::to_be_bytes);
    // The fourth line comes from a second request, which starts at the first
    // draw again. So it is the last place, and not the first one, which a draw
    // past the shares would give if it were taken for zero.
    let ran = with_fixed_octets("-r -i 1-3 -n 4", Some(&draws.concat()));
    assert_eq!(ran, (Some(0), "3\n1\n2\n3\n".to_owned(), String::new()));
}

/// Promise class: transition sentinel (the tool's own messages, which its text
/// states; GNU has no such cases). MEASURED: a host without entropy, and one
/// whose random octets are always the same. CLAIMED: each ends with a message
/// and exit 1, and neither writes a wrong choice.
#[test]
fn no_entropy_and_stuck_entropy_end_as_stated() {
    let (none, stuck) = std::thread::scope(|scope| {
        let none = scope.spawn(|| with_fixed_octets("f", None));
        let stuck = with_fixed_octets("-i 1-10 -n 3", Some(&[0; 1024]));
        (none.join().unwrap(), stuck)
    });
    let failed = |why: &str| (Some(1), String::new(), format!("shuf: {why}\n"));
    let unsupported = "cannot get random numbers: Operation not supported";
    assert_eq!(none, failed(unsupported));
    assert_eq!(stuck, failed("the random numbers keep repeating"));
}
