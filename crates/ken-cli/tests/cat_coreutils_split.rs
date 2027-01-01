//! APP-COREUTILS-SPLIT: `examples/split/split.ken.md`, checked and run.
//!
//! The expected files, streams and exit codes are what GNU coreutils 9.7
//! `split` gave with `LC_ALL=C` for the same arguments, input and folder,
//! recorded as constants. No test runs a `split` program.
//! `each_divergence_is_as_stated` pins the tool's own answers and says what GNU
//! does.
//!
//! Most of the time of a `ken run` of this tool goes to checking the proofs of
//! the packages it imports. So a test here checks the tool once, forks, and
//! runs the checked program in one child for each row, on the real host, with
//! the library function behind `ken run`. The last tests go through `ken run`
//! itself.
#![cfg(target_os = "linux")]

use std::collections::BTreeMap;
use std::fs::File;
use std::io::{Read, Write};
use std::os::fd::AsRawFd;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use ken_elaborator::modules::{discover_source_path, SourcePathKind};
use ken_elaborator::{ElabEnv, ElabResult};

#[cfg(target_arch = "x86_64")]
#[path = "support/name_swap.rs"]
mod name_swap;

// A whole `ken run` took 184 s with the other tests of this file beside it, on
// a busy shared machine. The watchdog leaves room for a shared CI runner.
const RUN: Duration = Duration::from_secs(600);

// One row in a forked child, without the checking. The longest, the 652 pieces,
// took 158 s on that machine.
const ROW: Duration = Duration::from_secs(600);

// The stack `ken run` gives its elaboration and evaluation thread
// (`CLI_ELABORATION_STACK_BYTES` in ken-cli's main.rs). Stated so that these
// rows run on what the command runs on, not on the harness's default.
const STACK: usize = 256 * 1024 * 1024;

const HELP: &str = "Try 'split --help' for more information.\n";

/// The input of the frame's rows.
const LETTERS: &[u8] = b"a\nb\nc\nd\ne";

fn tool() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/split/split.ken.md")
}

/// Every file under a folder with its contents, and every folder, whose name
/// ends in `/`, with none.
type Tree = BTreeMap<String, Vec<u8>>;

/// One run in a folder of its own: its arguments, standard input, environment
/// and the files there before it, and what it must print, return and leave.
struct Row {
    args: Vec<String>,
    input: Vec<u8>,
    env: Vec<(&'static str, &'static str)>,
    before: Tree,
    /// A name for the file `f` that is a hard link to it.
    link: Option<&'static str>,
    code: i32,
    stdout: Vec<u8>,
    stderr: String,
    pieces: Tree,
}

/// A row that reads LETTERS and ends with exit code 0, no output and no piece
/// until it is told otherwise.
fn row(args: &[&str]) -> Row {
    Row {
        args: args.iter().map(|arg| (*arg).to_owned()).collect(),
        input: LETTERS.to_vec(),
        env: vec![("LC_ALL", "C"), ("PATH", "/usr/bin:/bin")],
        before: Tree::new(),
        link: None,
        code: 0,
        stdout: Vec::new(),
        stderr: String::new(),
        pieces: Tree::new(),
    }
}

impl Row {
    fn reads(mut self, input: &[u8]) -> Row {
        self.input = input.to_vec();
        self
    }

    fn with_env(mut self, name: &'static str, value: &'static str) -> Row {
        self.env.push((name, value));
        self
    }

    /// Puts a file there before the run, or a folder if the name ends in `/`.
    fn given(mut self, name: &str, contents: &[u8]) -> Row {
        self.before.insert(name.to_owned(), contents.to_vec());
        self
    }

    fn linked(mut self, name: &'static str) -> Row {
        self.link = Some(name);
        self
    }

    fn makes(mut self, name: &str, contents: &[u8]) -> Row {
        self.pieces.insert(name.to_owned(), contents.to_vec());
        self
    }

    fn prints(mut self, stdout: &[u8]) -> Row {
        self.stdout = stdout.to_vec();
        self
    }

    fn ends(mut self, code: i32, stderr: &str) -> Row {
        self.code = code;
        self.stderr = stderr.to_owned();
        self
    }

    /// Exit 1 with `split: ` and this message.
    fn fails(self, message: &str) -> Row {
        self.ends(1, &format!("split: {message}\n"))
    }

    /// The same, followed by GNU's `Try` line.
    fn is_misused(self, message: &str) -> Row {
        self.ends(1, &format!("split: {message}\n{HELP}"))
    }

    fn fill(&self, dir: &Path) {
        for (name, contents) in &self.before {
            if name.ends_with('/') {
                std::fs::create_dir(dir.join(name)).unwrap();
            } else {
                std::fs::write(dir.join(name), contents).unwrap();
            }
        }
        if let Some(name) = self.link {
            std::fs::hard_link(dir.join("f"), dir.join(name)).unwrap();
        }
    }

    fn left(&self) -> Tree {
        let mut left = self.before.clone();
        if let Some(name) = self.link {
            left.insert(name.to_owned(), self.before["f"].clone());
        }
        left.extend(self.pieces.clone());
        left
    }
}

fn tree(dir: &Path) -> Tree {
    let mut found = Tree::new();
    for entry in std::fs::read_dir(dir).unwrap() {
        let entry = entry.unwrap();
        let name = entry.file_name().into_string().unwrap();
        if entry.file_type().unwrap().is_dir() {
            for (below, contents) in tree(&entry.path()) {
                found.insert(format!("{name}/{below}"), contents);
            }
            found.insert(format!("{name}/"), Vec::new());
        } else {
            found.insert(name, std::fs::read(entry.path()).unwrap());
        }
    }
    found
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
    let stdin = File::open(out.join("stdin")).map_err(text)?;
    let stdout = File::create(out.join("stdout")).map_err(text)?;
    let stderr = File::create(out.join("stderr")).map_err(text)?;
    for (file, stream) in [(&stdin, 0), (&stdout, 1), (&stderr, 2)] {
        // SAFETY: both descriptors are open, and this process is a forked
        // child whose standard streams nothing else uses.
        if unsafe { libc::dup2(file.as_raw_fd(), stream) } != stream {
            return Err(text(std::io::Error::last_os_error()));
        }
    }
    std::env::set_current_dir(dir).map_err(text)?;
    let arguments: Vec<Vec<u8>> = row.args.iter().map(|arg| arg.clone().into()).collect();
    let environment: Vec<(Vec<u8>, Vec<u8>)> = row
        .env
        .iter()
        .map(|(name, value)| ((*name).into(), (*value).into()))
        .collect();
    let seen = ken_cli::run_elaborated_program_effect_observation(
        env,
        results,
        &arguments,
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
        row.fill(dir.path());
        std::fs::write(out.path().join("stdin"), &row.input).unwrap();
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
        let args = &row.args;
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
        if stdout != row.stdout {
            let (seen, expected) = (shown(&stdout), shown(&row.stdout));
            wrong.push(format!("stdout {seen}\n  expected {expected}"));
        }
        wrong.extend(differing_files(&tree(dir.path()), &row.left()));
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

fn differing_files(seen: &Tree, expected: &Tree) -> Vec<String> {
    let mut wrong = Vec::new();
    for (name, contents) in expected {
        match seen.get(name) {
            None => wrong.push(format!("no {name}")),
            Some(other) if other != contents => {
                let (other, contents) = (shown(other), shown(contents));
                wrong.push(format!("{name} holds {other}\n  expected {contents}"));
            }
            Some(_) => {}
        }
    }
    let extra = seen.keys().filter(|name| !expected.contains_key(*name));
    wrong.extend(extra.map(|name| format!("an extra {name}")));
    wrong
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

/// Promise class: normative compatibility vector (GNU's pieces, names and
/// option forms).
#[test]
fn pieces_and_names_match_gnu() {
    let by_two = |args: &[&str]| {
        row(args)
            .makes("xaa", b"a\nb\n")
            .makes("xab", b"c\nd\n")
            .makes("xac", b"e")
    };
    let whole = |args: &[&str]| row(args).makes("xaa", LETTERS);
    let mut rows = vec![
        by_two(&["-l", "2"]),
        by_two(&["-l2"]),
        by_two(&["--lines=2"]),
        by_two(&["--lines", "2", "-"]),
        by_two(&["-l", "+2", "-a", "0"]),
        by_two(&["-l", "2", "f"])
            .given("f", LETTERS)
            .reads(b"not this"),
        row(&["-b", "3", "-d"])
            .makes("x00", b"a\nb")
            .makes("x01", b"\nc\n")
            .makes("x02", b"d\ne"),
        row(&["-b", "1", "-a", "1", "--additional-suffix=.t", "-", "p"])
            .makes("pa.t", b"a")
            .makes("pb.t", b"\n")
            .makes("pc.t", b"b")
            .makes("pd.t", b"\n")
            .makes("pe.t", b"c")
            .makes("pf.t", b"\n")
            .makes("pg.t", b"d")
            .makes("ph.t", b"\n")
            .makes("pi.t", b"e"),
        row(&["-l", "2"]).reads(b""),
        whole(&[]),
        whole(&["-l", "5"]),
        whole(&["-b", "9"]),
        whole(&["-b", "010"]),
        whole(&["-l", "99999999999999999999"]),
        whole(&["-b", "9999999999999999999K"]),
        // The end of a piece at the end of the input makes no empty piece.
        row(&["-l", "1"])
            .reads(b"\n\n")
            .makes("xaa", b"\n")
            .makes("xab", b"\n"),
        row(&["-dl", "4", "--", "-", "-p"])
            .makes("-p00", b"a\nb\nc\nd\n")
            .makes("-p01", b"e"),
        row(&["--by=5", "p/", "--suf=3"])
            .given("p/", b"")
            .fails("p/: Is a directory"),
        row(&["--by=5", "-", "p/", "--suf=3"])
            .given("p/", b"")
            .makes("p/aaa", b"a\nb\nc")
            .makes("p/aab", b"\nd\ne"),
        // Opening a piece's file empties it.
        by_two(&["-l", "2"]).given("xac", b"longer than the piece"),
        by_two(&["-l", "2", "f"])
            .given("f", LETTERS)
            .given("xab", b"longer than the piece"),
    ];
    // A piece that is one unit long shows how long the unit is.
    let long = vec![b'a'; 2001];
    for (size, length) in [
        ("b", 512),
        ("2b", 1024),
        ("K", 1024),
        ("1k", 1024),
        ("1KiB", 1024),
        ("1KB", 1000),
        ("2kB", 2000),
        ("1KD", 1000),
        ("2kD", 2000),
    ] {
        let pieces = long.chunks(length).zip(["xaa", "xab", "xac", "xad"]);
        let begun = row(&["-b", size]).reads(&long);
        rows.push(pieces.fold(begun, |row, (piece, name)| row.makes(name, piece)));
    }
    for size in ["1M", "1m", "1G", "1MD", "1TB", "1PiB", "1E"] {
        rows.push(whole(&["-b", size]));
    }
    check_rows("pieces and names", rows);
}

/// Promise class: normative compatibility vector. Letters that share an argument, shortened
/// names, a number as an option, where each argument with digits replaces the number of the one
/// before, and the messages about them.
#[test]
fn option_forms_match_gnu() {
    let rows = vec![
        row(&["-2"]).makes("xaa", b"a\nb\n").makes("xab", b"c\nd\n").makes("xac", b"e"),
        row(&["-12"]).makes("xaa", b"a\nb\nc\nd\ne"),
        row(&["-02"]).makes("xaa", b"a\nb\n").makes("xab", b"c\nd\n").makes("xac", b"e"),
        row(&["-1", "-2"]).makes("xaa", b"a\nb\n").makes("xab", b"c\nd\n").makes("xac", b"e"),
        row(&["-d2"]).makes("x00", b"a\nb\n").makes("x01", b"c\nd\n").makes("x02", b"e"),
        row(&["-2", "-d"]).makes("x00", b"a\nb\n").makes("x01", b"c\nd\n").makes("x02", b"e"),
        row(&["-da1", "-2"]).makes("x0", b"a\nb\n").makes("x1", b"c\nd\n").makes("x2", b"e"),
        row(&["-a1", "-3"]).makes("xa", b"a\nb\nc\n").makes("xb", b"d\ne"),
        row(&["-1", "-a1", "-2"]).makes("xa", b"a\nb\n").makes("xb", b"c\nd\n").makes("xc", b"e"),
        row(&["-3", "-", "p"]).makes("paa", b"a\nb\nc\n").makes("pab", b"d\ne"),
        row(&["--numeric", "-3"]).makes("x00", b"a\nb\nc\n").makes("x01", b"d\ne"),
        row(&["-d", "-2", "--", "-", "p"]).makes("p00", b"a\nb\n").makes("p01", b"c\nd\n").makes("p02", b"e"),
        row(&["-l", "2", "-d"]).makes("x00", b"a\nb\n").makes("x01", b"c\nd\n").makes("x02", b"e"),
        row(&["--lines=2", "--suffix-length=3"]).makes("xaaa", b"a\nb\n").makes("xaab", b"c\nd\n").makes("xaac", b"e"),
        row(&["--l", "2"]).is_misused("option '--l' is ambiguous; possibilities: '--lines' '--line-bytes'"),
        row(&["--suf=1", "-2"]).makes("xa", b"a\nb\n").makes("xb", b"c\nd\n").makes("xc", b"e"),
        row(&["--additional=.t", "-3"]).makes("xaa.t", b"a\nb\nc\n").makes("xab.t", b"d\ne"),
        row(&["--filter=cat>$FILE", "-3"]).makes("xaa", b"a\nb\nc\n").makes("xab", b"d\ne"),
        row(&["-l", "2", "--he"])
            .is_misused("option '--he' is ambiguous; possibilities: '--hex-suffixes' '--help'"),
        row(&["-0"]).is_misused("invalid number of lines: '0'"),
        row(&["-0", "-2"]).makes("xaa", b"a\nb\n").makes("xab", b"c\nd\n").makes("xac", b"e"),
        row(&["-2", "-0"]).is_misused("invalid number of lines: '0'"),
        row(&["-99999999999999999999999"]).makes("xaa", b"a\nb\nc\nd\ne"),
        row(&["-2", "-l", "3"]).is_misused("cannot split in more than one way"),
        row(&["-l", "2", "-3"]).is_misused("cannot split in more than one way"),
        row(&["-l3", "-l3"]).is_misused("cannot split in more than one way"),
        row(&["-b", "1", "-2"]).is_misused("cannot split in more than one way"),
        row(&["-2", "-b", "2"]).is_misused("cannot split in more than one way"),
        row(&["-a", "-1"]).fails("invalid suffix length: '-1': Value too large for defined data type"),
        row(&["-a", "-0"]).makes("xaa", b"a\nb\nc\nd\ne"),
        row(&["-a-5"]).fails("invalid suffix length: '-5': Value too large for defined data type"),
        row(&["--suffix-length=-3"]).fails("invalid suffix length: '-3': Value too large for defined data type"),
        row(&["-a", "+2"]).makes("xaa", b"a\nb\nc\nd\ne"),
        row(&["-aa"]).fails("invalid suffix length: 'a'"),
        row(&["--=3"]).is_misused("option '--=3' is ambiguous; possibilities: '--bytes' '--lines' '--line-bytes' '--number' '--elide-empty-files' '--unbuffered' '--suffix-length' '--additional-suffix' '--numeric-suffixes' '--hex-suffixes' '--filter' '--verbose' '--separator' '---io-blksize' '--help' '--version'"),
        row(&["--n=2"]).is_misused("option '--n=2' is ambiguous; possibilities: '--number' '--numeric-suffixes'"),
        row(&["--su"]).is_misused("option '--suffix-length' requires an argument"),
        row(&["--l"]).is_misused("option '--l' is ambiguous; possibilities: '--lines' '--line-bytes'"),
        row(&["--f"]).is_misused("option '--filter' requires an argument"),
        row(&["--h=1"]).is_misused("option '--h=1' is ambiguous; possibilities: '--hex-suffixes' '--help'"),
        row(&["--ver=1"]).is_misused("option '--ver=1' is ambiguous; possibilities: '--verbose' '--version'"),
        row(&["--verbose=1"]).is_misused("option '--verbose' doesn't allow an argument"),
        row(&["--unbuffered=2"]).is_misused("option '--unbuffered' doesn't allow an argument"),
        row(&["--suffix-length"]).is_misused("option '--suffix-length' requires an argument"),
        row(&["--additional-suffix"]).is_misused("option '--additional-suffix' requires an argument"),
        row(&["--filter"]).is_misused("option '--filter' requires an argument"),
        row(&["-2", "f", "g", "h"]).is_misused("extra operand 'h'"),
        row(&["--", "-2"]).fails("cannot open '-2' for reading: No such file or directory"),
        row(&["-2", "--", "-3"]).fails("cannot open '-3' for reading: No such file or directory"),
        row(&["--5"]).is_misused("unrecognized option '--5'"),
        row(&["-l2", "-", "-d"]).with_env("POSIXLY_CORRECT", "").makes("-daa", b"a\nb\n").makes("-dab", b"c\nd\n").makes("-dac", b"e"),
        row(&["-12", "f"])
            .given("f", &[b'\n'; 12])
            .makes("xaa", &[b'\n'; 12]),
        row(&["f", "-d", "-12"])
            .given("f", &[b'\n'; 12])
            .makes("x00", &[b'\n'; 12]),
        row(&["f", "-d12"])
            .given("f", &[b'\n'; 12])
            .makes("x00", &[b'\n'; 12]),
        row(&["f", "-3"])
            .given("f", &[b'\n'; 3])
            .makes("xaa", &[b'\n'; 3]),
    ];
    check_rows("option forms", rows);
}

/// Promise class: normative compatibility vector (GNU's names on both sides of
/// the place where they grow, and where names of a fixed length run out).
///
/// `xyz` is the 650th name and `x89` the 90th.
#[test]
fn names_grow_and_run_out_as_in_gnu() {
    let input: Vec<u8> = (0..652_u32).map(|piece| (piece % 251) as u8).collect();
    let alphabet = "abcdefghijklmnopqrstuvwxyz";
    let two_letters = alphabet[..25].chars().flat_map(|first| {
        alphabet
            .chars()
            .map(move |second| format!("x{first}{second}"))
    });
    let letters = two_letters.chain(["xzaaa".to_owned(), "xzaab".to_owned()]);
    let digits = (0..90)
        .map(|number| format!("x{number:02}"))
        .chain(["x9000".to_owned(), "x9001".to_owned()]);
    let pieces = |row: Row, names: &mut dyn Iterator<Item = String>| {
        let input = row.input.clone();
        input
            .chunks(1)
            .zip(names)
            .fold(row, |row, (piece, name)| row.makes(&name, piece))
    };
    let rows = vec![
        pieces(row(&["-b", "1"]).reads(&input), &mut letters.into_iter()),
        pieces(
            row(&["-b", "1", "-d"]).reads(&input[..92]),
            &mut digits.into_iter(),
        ),
        pieces(
            row(&["-b", "1", "-a", "1"]).reads(&input[..27]),
            &mut alphabet.chars().map(|letter| format!("x{letter}")),
        )
        .fails("output file suffixes exhausted"),
        pieces(
            row(&["-b", "1", "-a", "1", "-d"]).reads(&input[..10]),
            &mut (0..10).map(|digit| format!("x{digit}")),
        ),
    ];
    check_rows("names", rows);
}

/// Promise class: normative compatibility vector (GNU's messages and exit
/// codes, and the pieces that stay).
#[test]
fn refusals_and_errors_match_gnu() {
    let rows = vec![
        row(&["-l", "0"]).fails("invalid number of lines: '0'"),
        row(&["-l", "x"]).fails("invalid number of lines: 'x'"),
        row(&["-l", "1k"]).fails("invalid number of lines: '1k'"),
        row(&["-l", "it's"]).fails("invalid number of lines: 'it\\'s'"),
        row(&["-b", "0"]).fails("invalid number of bytes: '0'"),
        row(&["-b", "1x"]).fails("invalid number of bytes: '1x'"),
        row(&["-b", "-3"]).fails("invalid number of bytes: '-3'"),
        row(&["-b", ""]).fails("invalid number of bytes: ''"),
        row(&["-b", "1Ki"]).fails("invalid number of bytes: '1Ki'"),
        row(&["-b", "1bB"]).fails("invalid number of bytes: '1bB'"),
        row(&["-b", "1D"]).fails("invalid number of bytes: '1D'"),
        row(&["-b", "1bD"]).fails("invalid number of bytes: '1bD'"),
        row(&["-b", "1KiD"]).fails("invalid number of bytes: '1KiD'"),
        row(&["-b", "1g"]).fails("invalid number of bytes: '1g'"),
        row(&["-a", "x"]).fails("invalid suffix length: 'x'"),
        row(&["-l", "2", "-l", "3"]).is_misused("cannot split in more than one way"),
        row(&["-l", "2", "-b", "0"]).is_misused("cannot split in more than one way"),
        row(&["--additional-suffix=a/b"])
            .is_misused("invalid suffix 'a/b', contains directory separator"),
        row(&["nofile", "p", "extra"]).is_misused("extra operand 'extra'"),
        row(&["-q"]).is_misused("invalid option -- 'q'"),
        row(&["--bogus"]).is_misused("unrecognized option '--bogus'"),
        row(&["-l"]).is_misused("option requires an argument -- 'l'"),
        row(&["--by"]).is_misused("option '--bytes' requires an argument"),
        row(&["--li=2"])
            .is_misused("option '--li=2' is ambiguous; possibilities: '--lines' '--line-bytes'"),
        row(&["nofile"]).fails("cannot open 'nofile' for reading: No such file or directory"),
        row(&["it's"]).fails("cannot open \"it's\" for reading: No such file or directory"),
        row(&[""]).fails("cannot open '' for reading: No such file or directory"),
        row(&["."]).fails(".: Is a directory"),
        row(&["-l", "2", "-", "nodir/x"]).fails("nodir/xaa: No such file or directory"),
        row(&["-l", "2", "-", "a b/x"]).fails("'a b/xaa': No such file or directory"),
        row(&["-l", "2"])
            .given("xab/", b"")
            .makes("xaa", b"a\nb\n")
            .fails("xab: Is a directory"),
        row(&["-l", "2", "xaa"])
            .given("xaa", LETTERS)
            .fails("'xaa' would overwrite input; aborting"),
        row(&["-l", "2", "f"])
            .given("f", LETTERS)
            .linked("xaa")
            .fails("'xaa' would overwrite input; aborting"),
        row(&["-l", "2", "xab"])
            .given("xab", LETTERS)
            .makes("xaa", b"a\nb\n")
            .fails("'xab' would overwrite input; aborting"),
    ];
    check_rows("refusals", rows);
}

/// Promise class: normative compatibility vector (GNU's output, exit code and
/// message for each way a command can end).
#[test]
fn commands_match_gnu() {
    let two = |command: &str| row(&["-l", "2", &format!("--filter={command}")]);
    let stops = |command: &str, code: i32, how: &str| {
        let message = format!("split: with FILE=xaa, {how} from command: {command}\n");
        two(command).ends(code, &message)
    };
    let rows = vec![
        two("cat >$FILE.z")
            .makes("xaa.z", b"a\nb\n")
            .makes("xab.z", b"c\nd\n")
            .makes("xac.z", b"e"),
        two("echo $FILE; cat").prints(b"xaa\na\nb\nxab\nc\nd\nxac\ne"),
        two("echo $FILE").reads(b""),
        stops("exit 3", 3, "exit 3"),
        stops("echo $FILE; exit 3", 3, "exit 3").prints(b"xaa\n"),
        stops("kill -TERM $$", 143, "signal TERM"),
        stops("kill -29 $$", 157, "signal POLL"),
        stops("kill -34 $$", 162, "signal RTMIN"),
        stops("kill -49 $$", 177, "signal RTMIN+15"),
        stops("kill -50 $$", 178, "signal RTMAX-14"),
        // GNU goes on after a command that SIGPIPE killed.
        two("echo $FILE; kill -PIPE $$").prints(b"xaa\nxab\nxac\n"),
        row(&["-l", "2", "--filter=exit 3", "-", "p q"])
            .ends(3, "split: with FILE='p qaa', exit 3 from command: exit 3\n"),
        // Only one FILE is in the command's environment.
        two("env | grep ^FILE=")
            .with_env("FILE", "old")
            .prints(b"FILE=xaa\nFILE=xab\nFILE=xac\n"),
        two("echo ${BASH_VERSION:+bash} $0")
            .with_env("SHELL", "/bin/bash")
            .prints(b"bash bash\nbash bash\nbash bash\n"),
        two("echo $0").prints(b"sh\nsh\nsh\n"),
        // The first SHELL counts, and no name that is longer or shorter.
        two("echo $0")
            .with_env("SHELLX", "/none")
            .with_env("SHEL", "/none")
            .with_env("SHELL", "/bin/bash")
            .with_env("SHELL", "/none")
            .prints(b"bash\nbash\nbash\n"),
        // The input may be a file, and names run out as they do for files.
        row(&["-b", "4", "-a", "1", "--filter=echo $FILE; cat", "f"])
            .given("f", LETTERS)
            .prints(b"xa\na\nb\nxb\nc\nd\nxc\ne"),
        row(&["-b1", "-a1", "-d", "--filter=printf $FILE"])
            .reads(&[b'a'; 11])
            .prints(b"x0x1x2x3x4x5x6x7x8x9")
            .fails("output file suffixes exhausted"),
    ];
    check_rows("commands", rows);
}

/// Promise class: normative compatibility vector (what GNU leaves and prints
/// for a line, a piece and an output that are longer than a pipe or a chunk).
#[test]
fn a_mebibyte_line_is_cut_by_octets() {
    let mut line = vec![b'a'; 1024 * 1024 - 1];
    line.push(b'\n');
    let names = ('a'..='p').map(|letter| format!("xa{letter}"));
    let begun = row(&["-b", "64K"]).reads(&line);
    let pieces = line.chunks(64 * 1024).zip(names);
    let row = pieces.fold(begun, |row, (piece, name)| row.makes(&name, piece));
    check_rows("mebibyte", vec![row]);
}

/// Promise class: normative compatibility vector. Each command reads one octet
/// of its 100000 and goes away, and that is not an error. The second row's
/// commands print about 600000 octets each before they read.
#[test]
fn a_command_may_stop_reading_early_or_start_late() {
    let numbers: String = (1..=100_000).map(|number| format!("{number}\n")).collect();
    let mut late = Vec::new();
    for piece in LETTERS.chunks(4) {
        late.extend_from_slice(numbers.as_bytes());
        late.extend_from_slice(piece);
    }
    let rows = vec![
        row(&["-l", "100000", "--filter=head -c1"])
            .reads(&vec![b'\n'; 300_000])
            .prints(b"\n\n\n"),
        row(&["-l", "2", "--filter=seq 100000; cat"]).prints(&late),
    ];
    check_rows("early and late", rows);
}

const HELP_TEXT: &str = "\
usage: split [OPTION]... [FILE [PREFIX]]
Cut FILE, or standard input for - or no FILE, into pieces PREFIXaa, PREFIXab
and so on. PREFIX is x if it is not given.

  -b, --bytes=SIZE           SIZE bytes in each piece
  -l, --lines=N              N lines in each piece; 1000 without an option
  -a, --suffix-length=N      suffixes of N characters; 0 for as many as needed
      --additional-suffix=S  put S after each name
  -d                         suffixes of digits instead of letters
      --numeric-suffixes[=FROM]
                             the same; FROM is not supported
      --filter=COMMAND       run COMMAND for each piece, with its name in FILE
      --help                 print this text
      --version              print the tool's name

-N is the same as -l N. SIZE may end in b (512), K (1024), KB (1000), M, MB,
and so on for G T P E Z Y R Q.
";

/// Promise class: durable invariant for the first four groups of rows, which
/// are the divergences that the frame asks for: each says so by name, and GNU
/// does something else. The rest pin the tool's own answers.
#[test]
fn each_divergence_is_as_stated() {
    let mut rows: Vec<Row> = [
        // GNU cuts in another way, or prints what it does.
        (&["-n", "2"][..], "-n"),
        (&["-C", "3"], "-C"),
        (&["-e"], "-e"),
        (&["-t", "b"], "-t"),
        (&["-u"], "-u"),
        (&["-dx"], "-x"),
        (&["--verbose"], "--verbose"),
        (&["--numeric-suffixes=5"], "--numeric-suffixes=FROM"),
        (&["--number=2"], "--number"),
        (&["--line-bytes=3"], "--line-bytes"),
        (&["--elide"], "--elide-empty-files"),
        (&["--separator=b"], "--separator"),
        (&["--unbuffered"], "--unbuffered"),
        (&["--hex"], "--hex-suffixes"),
        // GNU reads the digits as `-5`.
        (&["-5d"], "-5d"),
        (&["-d5a1"], "-5a1"),
    ]
    .into_iter()
    .map(|(args, name)| row(args).fails(&format!("unsupported option '{name}'")))
    .collect();
    rows.extend([
        // GNU's child prints this line, and GNU adds one about the child.
        row(&["-l", "2", "--filter=cat"])
            .with_env("SHELL", "/none")
            .fails("failed to run command: \"/none -c cat\": No such file or directory"),
        // The same for a SHELL that is set and empty.
        row(&["-l", "2", "--filter=cat"])
            .with_env("SHELL", "")
            .fails("failed to run command: \" -c cat\": No such file or directory"),
        // GNU accepts a length of 256 and then cannot make the name.
        row(&["-a", "256"]).fails("invalid suffix length: '256': more than the limit of 255"),
        row(&["-a", "99999999999999999999"])
            .fails("invalid suffix length: '99999999999999999999': more than the limit of 255"),
        row(&["-a", "255"]).fails(&format!("x{}: File name too long", "a".repeat(255))),
        row(&["-a", "254"]).makes(&format!("x{}", "a".repeat(254)), LETTERS),
        // GNU reads 2 if an operand stands right before the number. It reads 12 too for
        // `-12 f` and `f -d -12`, and 3 for `f -3`, as `option_forms_match_gnu` has it.
        row(&["f", "-12"])
            .given("f", &[b'\n'; 24])
            .makes("xaa", &[b'\n'; 12])
            .makes("xab", &[b'\n'; 12]),
        row(&["f", "p", "-12"])
            .given("f", &[b'\n'; 12])
            .makes("paa", &[b'\n'; 12]),
        // The two texts are the tool's own.
        row(&["-l", "2", "--hel"]).prints(HELP_TEXT.as_bytes()),
        row(&["--vers", "-q"]).prints(b"split (Ken examples)\n"),
    ]);
    check_rows("divergences", rows);
}

/// `ken run` of the tool in `dir`. The caller gives it standard input.
fn ken_run(dir: &Path, args: &[&str]) -> std::process::Child {
    ken_run_command(dir, args).spawn().expect("spawn ken run")
}

fn ken_run_command(dir: &Path, args: &[&str]) -> Command {
    let create = |name: &str| File::create(dir.join(name)).unwrap();
    let mut command = Command::new(env!("CARGO_BIN_EXE_ken"));
    command
        .arg("run")
        .arg(tool())
        .arg("--")
        .args(args)
        .current_dir(dir)
        .env_remove("RUST_MIN_STACK")
        .env("LC_ALL", "C")
        .env("SHELL", "/bin/sh")
        .stdin(Stdio::piped())
        .stdout(create("stdout"))
        .stderr(create("stderr"));
    command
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

/// Promise class: durable invariant. A piece's first octets are in its file
/// while the rest of the piece has not been sent, so the tool cannot be holding
/// the whole piece. It is also one run through `ken run` itself, with the whole
/// environment of this process.
#[test]
fn ken_run_writes_a_piece_before_it_has_read_all_of_it() {
    let outer = tempfile::tempdir_in("/tmp").unwrap();
    let dir = tempfile::tempdir_in(outer.path()).unwrap();
    let started = Instant::now();
    let mut child = ken_run(dir.path(), &["-b", "64K", "-", "p"]);
    let mut input = child.stdin.take().unwrap();
    input.write_all(&[b'a'; 5000]).unwrap();
    let written = || std::fs::metadata(dir.path().join("paa")).map_or(0, |found| found.len());
    while written() < 5000 {
        within_run(started, &mut child, "the first octets");
    }
    input.write_all(&[b'b'; 64 * 1024]).unwrap();
    drop(input);
    assert_eq!(exit_code(started, child), Some(0));
    let read = |name: &str| std::fs::read(dir.path().join(name)).unwrap();
    let first = [vec![b'a'; 5000], vec![b'b'; 64 * 1024 - 5000]].concat();
    assert_eq!((read("stdout"), read("stderr")), (Vec::new(), Vec::new()));
    assert!(read("paa") == first, "paa: {}", shown(&read("paa")));
    assert_eq!(shown(&read("pab")), shown(&[b'b'; 5000]));
}

/// Promise class: normative compatibility vector (GNU's result for a command
/// that fails), through `ken run` with the whole environment of this process.
#[test]
fn ken_run_passes_on_a_commands_failure() {
    let outer = tempfile::tempdir_in("/tmp").unwrap();
    let dir = tempfile::tempdir_in(outer.path()).unwrap();
    let started = Instant::now();
    let mut child = ken_run(dir.path(), &["-l", "2", "--filter=cat; test $FILE = xaa"]);
    child.stdin.take().unwrap().write_all(LETTERS).unwrap();
    assert_eq!(exit_code(started, child), Some(1));
    let read = |name: &str| std::fs::read_to_string(dir.path().join(name)).unwrap();
    assert_eq!(read("stdout"), "a\nb\nc\nd\n");
    assert_eq!(
        read("stderr"),
        "split: with FILE=xab, exit 1 from command: cat; test $FILE = xaa\n"
    );
}

/// RT-FS-METADATA-OF-AN-OPEN-FILE AC-4 and APP-COREUTILS-SPLIT-PIECE-IS-THE-INPUT
/// AC-2. Promise class: durable invariant.
///
/// MEASURED: the exit code, the message and both files, when the names `f` and
/// `xaa` are exchanged only while the tool opens its input `f`, and when they are
/// exchanged only while it opens its first piece `xaa`. Both times it holds one
/// file as input and as piece, although the names before and after lead to two.
/// CLAIMED: the tool asks the files that it holds which ones they are, and not the
/// names, and it empties a piece only after that. THE GAP: standard input, which
/// cannot be asked; the tool's text states it.
#[cfg(target_arch = "x86_64")]
#[test]
fn input_and_piece_are_known_by_the_open_files() {
    let input = r#"if (opens("f", O_RDONLY)) swap("f", "xaa");"#;
    let piece = r#"if (opens("xaa", O_WRONLY)) swap("f", "xaa");"#;
    for opened in [input, piece] {
        let outer = tempfile::tempdir_in("/tmp").unwrap();
        let dir = tempfile::tempdir_in(outer.path()).unwrap();
        let files = [("f", "by name\n"), ("xaa", "held\n")];
        for (name, text) in files {
            std::fs::write(dir.path().join(name), text).unwrap();
        }
        let built = tempfile::tempdir_in("/tmp").unwrap();
        let (source, library) = (built.path().join("lib.c"), built.path().join("lib.so"));
        let functions = name_swap::functions(opened, opened);
        let start = "#define _GNU_SOURCE\n#include <errno.h>\n#include <fcntl.h>\n\
                     #include <stdio.h>\n#include <unistd.h>\n";
        std::fs::write(&source, [start, &functions].concat()).unwrap();
        let mut cc = Command::new("cc");
        cc.args(["-shared", "-fPIC", "-o"])
            .arg(&library)
            .arg(&source);
        assert!(cc.status().unwrap().success(), "compile lib.c");
        let started = Instant::now();
        let child = ken_run_command(dir.path(), &["f"])
            .env("LD_PRELOAD", library)
            .stdin(Stdio::null())
            .spawn()
            .expect("spawn ken run");
        let code = exit_code(started, child);
        let read = |name: &str| std::fs::read_to_string(dir.path().join(name)).unwrap();
        assert_eq!(
            (code, read("stderr").as_str()),
            (Some(1), "split: 'xaa' would overwrite input; aborting\n"),
            "{opened}"
        );
        assert_eq!(
            files.map(|(name, _)| read(name)),
            files.map(|(_, text)| text),
            "{opened}"
        );
    }
}

/// Promise class: normative compatibility vector. A piece whose name belongs to a pipe goes
/// into the pipe.
#[test]
fn a_piece_that_is_a_pipe_goes_into_it() {
    let outer = tempfile::tempdir_in("/tmp").unwrap();
    let dir = tempfile::tempdir_in(outer.path()).unwrap();
    std::fs::write(dir.path().join("f"), LETTERS).unwrap();
    let pipe = dir.path().join("xaa");
    let made = Command::new("mkfifo").arg(&pipe).status().unwrap();
    assert!(made.success(), "mkfifo");
    // Without another end the tool would wait for one when it opens the pipe.
    let mut both_ends = File::options().read(true).write(true).open(&pipe).unwrap();
    let started = Instant::now();
    let child = ken_run_command(dir.path(), &["-l", "2", "f"])
        .stdin(Stdio::null())
        .spawn()
        .expect("spawn ken run");
    let code = exit_code(started, child);
    let read = |name: &str| std::fs::read_to_string(dir.path().join(name)).unwrap();
    assert_eq!((code, read("stderr").as_str()), (Some(0), ""));
    // One octet more, so that nothing waits if the pipe is empty.
    both_ends.write_all(b".").unwrap();
    let mut text = [0; 100];
    let length = both_ends.read(&mut text).unwrap();
    assert_eq!(&text[..length], b"a\nb\n.");
    assert_eq!([read("xab"), read("xac")], ["c\nd\n", "e"]);
}
