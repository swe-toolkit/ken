//! APP-COREUTILS-WC-DROP-IN: `examples/wc/wc.ken.md`, checked and run.
//!
//! The expected streams and exit codes are what GNU coreutils 9.7 `wc` gave
//! with `LC_ALL=C` for the same arguments, input and files, recorded as
//! constants. No test runs a `wc` program. `each_divergence_is_as_stated` pins
//! the tool's own answers and says what GNU does.
//!
//! Most of the time of a `ken run` of this tool goes to checking the proofs of
//! the packages it imports. So a row test here checks the tool once, forks, and
//! runs the checked program in one child for each row, on the real host, with
//! the library function behind `ken run`. The last tests go through `ken run`
//! itself.
#![cfg(target_os = "linux")]

use std::fs::File;
use std::io::Write;
use std::os::fd::{AsRawFd, OwnedFd};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use ken_elaborator::modules::{discover_source_path, SourcePathKind};
use ken_elaborator::{ElabEnv, ElabResult};

// A whole `ken run` of this tool took 85 s beside this file's other tests, on
// a busy shared machine. The watchdog leaves room for a shared CI runner.
const RUN: Duration = Duration::from_secs(600);

// One row in a forked child, without the checking. The longest, the 588895
// octets of `big`, took 150 s on that machine.
const ROW: Duration = Duration::from_secs(900);

// The stack `ken run` gives its elaboration and evaluation thread
// (`CLI_ELABORATION_STACK_BYTES` in ken-cli's main.rs). Stated so that these
// rows run on what the command runs on, not on the harness's default.
const STACK: usize = 256 * 1024 * 1024;

const HELP: &str = "Try 'wc --help' for more information.\n";

/// What `foldFile` and `foldStdin` ask the host for at a time.
const CHUNK: usize = 4096;

/// The files in the folder of every row, besides the folder `d`. `no` is never
/// there.
const FILES: [(&str, &[u8]); 12] = [
    ("a", b"one two\nthree\n"),
    ("b", b"x\ty\n  z"),
    ("e", b""),
    ("sp ace", b"two\nli nes\n"),
    ("n\nl", b"q\n"),
    ("nb", b"a\xa0b"),
    ("list", b"a\0b\0"),
    ("hole", b"a\0\0b"),
    ("none", b""),
    ("one", b"a"),
    ("dash", b"a\0-\0"),
    ("li st", b"\0"),
];

fn tool() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/wc/wc.ken.md")
}

enum Input {
    Octets(Vec<u8>),
    /// Standard input is the folder `d`.
    Folder,
    /// Standard input gives these octets, and then a read fails.
    Broken(Vec<u8>),
}

/// One run in a folder of its own: its arguments, standard input, environment,
/// any further file and any further symbolic links, each a name and its text,
/// and what it must print and return.
struct Row {
    args: Vec<Vec<u8>>,
    input: Input,
    env: Vec<(&'static str, &'static str)>,
    file: Option<(&'static str, Vec<u8>)>,
    links: &'static [(&'static str, &'static str)],
    /// Standard output is `/dev/full`, which refuses every write.
    full: bool,
    code: i32,
    stdout: Vec<u8>,
    stderr: String,
}

/// A row with an empty input that ends with exit code 0 and this output until
/// it is told otherwise.
fn row(args: &[&str], stdout: &str) -> Row {
    Row {
        args: args.iter().map(|arg| arg.as_bytes().to_vec()).collect(),
        input: Input::Octets(Vec::new()),
        env: vec![("LC_ALL", "C"), ("PATH", "/usr/bin:/bin")],
        file: None,
        links: &[],
        full: false,
        code: 0,
        stdout: stdout.into(),
        stderr: String::new(),
    }
}

/// A row that only refuses its arguments: exit 1 with `wc: `, this message and
/// GNU's `Try` line.
fn misuse(args: &[&str], message: &str) -> Row {
    row(args, "").ends(1, &format!("wc: {message}\n{HELP}"))
}

impl Row {
    fn reads(mut self, input: &[u8]) -> Row {
        self.input = Input::Octets(input.to_vec());
        self
    }

    fn reads_the_folder(mut self) -> Row {
        self.input = Input::Folder;
        self
    }

    fn reads_until_a_failure(mut self, input: &[u8]) -> Row {
        self.input = Input::Broken(input.to_vec());
        self
    }

    fn posix(mut self, value: &'static str) -> Row {
        self.env.push(("POSIXLY_CORRECT", value));
        self
    }

    fn given(mut self, name: &'static str, contents: &[u8]) -> Row {
        self.file = Some((name, contents.to_vec()));
        self
    }

    fn linked(mut self, links: &'static [(&'static str, &'static str)]) -> Row {
        self.links = links;
        self
    }

    fn into_full(mut self) -> Row {
        self.full = true;
        self
    }

    fn ends(mut self, code: i32, stderr: &str) -> Row {
        self.code = code;
        self.stderr = stderr.to_owned();
        self
    }

    /// Exit 1 with `wc: ` before each of these lines.
    fn reports(self, lines: &[&str]) -> Row {
        let stderr: String = lines.iter().map(|line| format!("wc: {line}\n")).collect();
        self.ends(1, &stderr)
    }
}

/// Puts FILES, the folder `d` and the link `link` to `a` in `dir`.
fn fill(dir: &Path) {
    for (name, contents) in FILES {
        std::fs::write(dir.join(name), contents).unwrap();
    }
    std::fs::create_dir(dir.join("d")).unwrap();
    std::os::unix::fs::symlink("a", dir.join("link")).unwrap();
}

/// The octets for a message, cut short when there are many.
fn shown(octets: &[u8]) -> String {
    let start = octets[..octets.len().min(120)].escape_ascii();
    format!("{} octets \"{start}\"", octets.len())
}

#[path = "support/checked_both_ways.rs"]
mod checked_both_ways;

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

/// A stream that gives `octets`. The next read fails with `Connection reset by
/// peer`, because the other end closed without reading what it was sent.
fn broken(octets: &[u8]) -> std::io::Result<File> {
    let (mut here, mut there) = UnixStream::pair()?;
    there.write_all(octets)?;
    here.write_all(b"!")?;
    drop(there);
    Ok(File::from(OwnedFd::from(here)))
}

/// Runs `main` of the checked program for `row` in this forked child, whose
/// standard streams and working directory it replaces.
fn run_row(program: Program, row: &Row, dir: &Path, out: &Path) -> Result<i32, String> {
    let (env, results) = program;
    let text = |error: std::io::Error| error.to_string();
    let stdin = match &row.input {
        Input::Octets(_) => File::open(out.join("stdin")),
        Input::Folder => File::open(dir.join("d")),
        Input::Broken(octets) => broken(octets),
    }
    .map_err(text)?;
    let stdout = if row.full {
        File::options().write(true).open("/dev/full")
    } else {
        File::create(out.join("stdout"))
    }
    .map_err(text)?;
    let stderr = File::create(out.join("stderr")).map_err(text)?;
    for (file, stream) in [(&stdin, 0), (&stdout, 1), (&stderr, 2)] {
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
        .spawn(move || differing_rows(name, &rows, checked_tool()))
        .unwrap();
    let failures = worker.join().expect("the row runner finished");
    assert!(failures.is_empty(), "\n{}", failures.join("\n"));
}

/// The same with the tool checked from source and with saved modules
/// (`LANG-RUN-LOADS-SAVED-MODULES`, AC-1).
fn check_rows_both_ways(name: &'static str, rows: Vec<Row>) {
    let worker = std::thread::Builder::new()
        .stack_size(STACK)
        .spawn(move || {
            let programs = checked_both_ways::checked_both_ways(&tool());
            programs.map(|(way, program)| (way, differing_rows(name, &rows, program)))
        })
        .unwrap();
    for (way, failures) in worker.join().expect("the row runner finished") {
        assert!(failures.is_empty(), "{way}:\n{}", failures.join("\n"));
    }
}

fn differing_rows(name: &str, rows: &[Row], program: Program) -> Vec<String> {
    let started = Instant::now();
    let mut failures = Vec::new();
    let mut longest = Duration::ZERO;
    for row in rows {
        let begun = Instant::now();
        let dir = tempfile::tempdir_in("/tmp").unwrap();
        let out = tempfile::tempdir_in("/tmp").unwrap();
        fill(dir.path());
        if let Some((name, contents)) = &row.file {
            std::fs::write(dir.path().join(name), contents).unwrap();
        }
        for (link, text) in row.links {
            std::os::unix::fs::symlink(text, dir.path().join(link)).unwrap();
        }
        if let Input::Octets(octets) = &row.input {
            std::fs::write(out.path().join("stdin"), octets).unwrap();
        }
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
        if stdout != row.stdout {
            let (seen, expected) = (shown(&stdout), shown(&row.stdout));
            wrong.push(format!("stdout {seen}\n  expected {expected}"));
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

/// Promise class: normative compatibility vector (GNU's columns, their order
/// and their width).
#[test]
fn columns_and_widths_match_gnu() {
    let a = FILES[0].1;
    let mut big = Vec::new();
    for number in 1..=100_000 {
        writeln!(big, "{number}").unwrap();
    }
    check_rows(
        "columns_and_widths_match_gnu",
        vec![
            row(&["a", "b"], " 2  3 14 a\n 1  3  7 b\n 3  6 21 total\n"),
            row(&["-l", "a"], "2 a\n"),
            row(&["-l", "a", "b"], " 2 a\n 1 b\n 3 total\n"),
            row(
                &["-l", "a", "big"],
                "     2 a\n100000 big\n100002 total\n",
            )
            .given("big", &big),
            row(
                &["-lwcmL", "a", "b"],
                " 2  3 14 14  7 a\n 1  3  7  7  9 b\n 3  6 21 21  9 total\n",
            ),
            row(&["b", "-c", "-l", "a"], " 1  7 b\n 2 14 a\n 3 21 total\n"),
            row(&["-L", "-m", "-w", "a"], " 3 14  7 a\n"),
            row(&["-mc", "a"], "14 14 a\n"),
            row(&["-ll", "a"], "2 a\n"),
            row(&["-L", "a", "b"], " 7 a\n 9 b\n 9 total\n"),
            row(&["e"], "0 0 0 e\n"),
            row(&["e", "e"], "0 0 0 e\n0 0 0 e\n0 0 0 total\n"),
            row(&[], "      2       3      14\n").reads(a),
            row(&["-"], "      2       3      14 -\n").reads(a),
            row(&["-l"], "2\n").reads(a),
            row(
                &["-l", "-", "b"],
                "      2 -\n      1 b\n      3 total\n",
            )
            .reads(a),
            row(
                &["-", "-"],
                "      2       3      14 -\n      0       0       0 -\n      2       3      14 total\n",
            )
            .reads(a),
            row(&["sp ace"], " 2  3 11 sp ace\n"),
            row(&["n\nl"], "1 1 2 'n'$'\\n''l'\n"),
        ],
    );
}

/// Promise class: normative compatibility vector (GNU's option forms and
/// totals).
#[test]
fn options_and_totals_match_gnu() {
    let a = FILES[0].1;
    let both = " 2  3 14 a\n 1  3  7 b\n 3  6 21 total\n";
    check_rows_both_ways(
        "options_and_totals_match_gnu",
        vec![
            row(&["--lin", "a"], "2 a\n"),
            row(&["--m", "a"], "7 a\n"),
            row(&["--bytes", "--chars", "--words", "a"], " 3 14 14 a\n"),
            row(&["--debug", "a"], " 2  3 14 a\n"),
            row(&["--", "a"], " 2  3 14 a\n"),
            row(&["a", "--", "-l"], " 2  3 14 a\n 2  3 14 total\n")
                .reports(&["-l: No such file or directory"]),
            // With POSIXLY_CORRECT the first operand ends the options.
            row(&["-l", "a", "-w"], " 2 a\n 2 total\n")
                .posix("1")
                .reports(&["-w: No such file or directory"]),
            row(&["--total=auto", "a"], " 2  3 14 a\n"),
            row(&["--total=auto", "a", "b"], both),
            row(&["--total=always", "a"], " 2  3 14 a\n 2  3 14 total\n"),
            row(&["--total", "al", "a"], " 2  3 14 a\n 2  3 14 total\n"),
            row(
                &["--total=always"],
                "      2       3      14\n      2       3      14 total\n",
            )
            .reads(a),
            row(&["--total=never", "a", "b"], " 2  3 14 a\n 1  3  7 b\n"),
            row(&["--total=on", "a", "b"], "3 6 21\n"),
            row(&["-L", "--total=only", "a", "b"], "9\n"),
            row(&["--total=never", "--total=only", "a", "b"], "3 6 21\n"),
            row(
                &["--total=only", "--total=never", "a", "b"],
                " 2  3 14 a\n 1  3  7 b\n",
            ),
        ],
    );
}

/// Promise class: normative compatibility vector (GNU's words and line widths
/// by octet).
#[test]
fn words_and_line_widths_match_gnu() {
    let printable = 95;
    let every_octet: Vec<u8> = (0..=255).collect();
    let one = |option: &str, input: &[u8], count: usize| {
        row(&[option], &format!("{count}\n")).reads(input)
    };
    let mut rows = vec![
        one("-w", b"a\xa0b", 2),
        one("-w", b"a\xa0b", 1).posix("1"),
        one("-w", b"a\xa0b", 1).posix(""),
        one("-L", b"a\xa0b", 2),
        one("-w", b"\x01 \x01", 2),
        one("-L", b"\x01 \x01", 1),
        one("-w", b"ab\rcdefg\rx", 3),
        one("-L", b"ab\rcdefg\rx", 5),
        one("-w", b"abc\x0bde", 2),
        one("-L", b"abc\x0bde", 5),
        one("-w", b"12345678\tz", 2),
        one("-L", b"12345678\tz", 17),
        one("-L", b"1234567\tz", 9),
        one("-L", b"\t\r\t", 8),
        one("-L", b"ab\n\n", 2),
        // HT, LF, FF and CR take no part in these widths: CR is the last of
        // them and the printable octets follow it.
        one("-L", &every_octet, printable),
        // HT to CR and SP and 0xA0 leave four words.
        one("-w", &every_octet, 4),
    ];
    // An octet between two letters separates them or not.
    for (octet, words) in [(9, 2), (10, 2), (11, 2), (12, 2), (13, 2), (32, 2)] {
        rows.push(one("-w", &[b'a', octet, b'b'], words));
    }
    for octet in [0, 8, 14, 31, 33, 127, 133, 159, 161, 255] {
        rows.push(one("-w", &[b'a', octet, b'b'], 1));
    }
    check_rows("words_and_line_widths_match_gnu", rows);
}

/// AC-2. Promise class: durable invariant. Each input has something at CHUNK
/// that a count which starts afresh there gets wrong. The counts are GNU's.
#[test]
fn a_word_a_tab_stop_and_a_line_may_cross_a_chunk_boundary() {
    let x = |count: usize| vec![b'x'; count];
    let mut rows = Vec::new();
    for (before, after, lines, words, widest) in [
        ([vec![b' '; CHUNK - 2], b"ab".to_vec()], "cd\n", 1, 1, 4098),
        ([x(CHUNK), Vec::new()], " b", 0, 2, 4098),
        ([x(CHUNK - 1), b" ".to_vec()], "b", 0, 2, 4097),
        ([b"\n".to_vec(), x(CHUNK - 1)], "\tz", 1, 2, 4097),
        ([x(CHUNK - 1), b"\r".to_vec()], "yyy", 0, 2, 4095),
        ([x(CHUNK), Vec::new()], "\ryy", 0, 2, 4096),
        ([x(CHUNK), Vec::new()], "\nyy", 1, 2, 4096),
    ] {
        let input = [before.concat(), after.into()].concat();
        assert_eq!(input.len(), CHUNK + after.len());
        let counts = format!("{lines:4} {words:4} {widest:4} f\n");
        rows.push(row(&["-lwL", "f"], &counts).given("f", &input));
        let counts = format!("{lines:7} {words:7} {widest:7}\n");
        rows.push(row(&["-lwL"], &counts).reads(&input));
    }
    check_rows(
        "a_word_a_tab_stop_and_a_line_may_cross_a_chunk_boundary",
        rows,
    );
}

/// Promise class: normative compatibility vector (GNU's `--files0-from`).
#[test]
fn names_from_a_file_match_gnu() {
    let both = " 2  3 14 a\n 1  3  7 b\n 3  6 21 total\n";
    let narrow = "2 3 14 a\n1 3 7 b\n3 6 21 total\n";
    let piped = &["--files0-from=-"];
    check_rows(
        "names_from_a_file_match_gnu",
        vec![
            row(&["--files0-from=list"], both),
            row(&["--files0", "list"], both),
            row(&["--files0-from=no", "--files0-from=list"], both),
            row(piped, narrow).reads(b"a\0b\0"),
            row(piped, narrow).reads(b"a\0b"),
            row(&["--files0-from=hole"], both)
                .reports(&["hole:2: invalid zero-length file name"]),
            row(&["--files0-from=li st"], "")
                .reports(&["'li st':1: invalid zero-length file name"]),
            row(piped, narrow)
                .reads(b"a\0\0b")
                .reports(&["-:2: invalid zero-length file name"]),
            row(&["--files0-from=none"], ""),
            row(piped, ""),
            row(&["--total=always", "--files0-from=none"], "0 0 0 total\n"),
            row(&["--total=only", "--files0-from=none"], "0 0 0\n"),
            row(&["-l", "--files0-from=one"], "2 a\n"),
            row(piped, "2 3 14 a\n2 3 14 total\n").reads(b"a\0-\0").reports(&[
                "when reading file names from stdin, no file name of '-' allowed",
            ]),
            row(
                &["--files0-from=dash"],
                "      2       3      14 a\n      1       3       7 -\n      3       6      21 total\n",
            )
            .reads(FILES[1].1),
            misuse(
                &["--files0-from=list", "a", "b"],
                "extra operand 'a'\nfile operands cannot be combined with --files0-from",
            ),
            misuse(
                &["n\nl", "--files0-from=no"],
                "extra operand 'n'$'\\n''l'\nfile operands cannot be combined with --files0-from",
            ),
            row(&["--files0-from=no"], "")
                .reports(&["cannot open 'no' for reading: No such file or directory"]),
            row(&["--files0-from=it's"], "")
                .reports(&["cannot open \"it's\" for reading: No such file or directory"]),
            row(&["--files0-from="], "")
                .reports(&["cannot open '' for reading: No such file or directory"]),
        ],
    );
}

/// Promise class: normative compatibility vector (what GNU counts, and which
/// total it prints, when its list of names cannot be read to its end).
#[test]
fn a_list_that_fails_matches_gnu() {
    let piped = "--files0-from=-";
    let both = "2 3 14 a\n1 3 7 b\n";
    let folder = "d: read error: Is a directory";
    let input = "-: read error: Is a directory";
    let reset = "-: read error: Connection reset by peer";
    let after = |names: &[u8], total: &str, stdout: &str| {
        row(&[piped, total], stdout)
            .reads_until_a_failure(names)
            .reports(&[reset])
    };
    check_rows(
        "a_list_that_fails_matches_gnu",
        vec![
            // A directory gives no name. The default total is none.
            row(&["--files0-from=d"], "").reports(&[folder]),
            row(&["--files0-from=d", "--total=always"], "0 0 0 total\n").reports(&[folder]),
            row(&["--files0-from=d", "--total=only"], "0 0 0\n").reports(&[folder]),
            row(&["--files0-from=ld", "--total=always"], "0 0 0 total\n")
                .linked(&[("ld", "d")])
                .reports(&["ld: read error: Is a directory"]),
            row(&[piped], "").reads_the_folder().reports(&[input]),
            row(&[piped, "--total=always"], "0 0 0 total\n")
                .reads_the_folder()
                .reports(&[input]),
            row(&[piped, "--total=only"], "0 0 0\n")
                .reads_the_folder()
                .reports(&[input]),
            // The names before the failure are counted, ended or not.
            after(b"a\0b\0", "--total=auto", &format!("{both}3 6 21 total\n")),
            after(
                b"a\0b\0",
                "--total=always",
                &format!("{both}3 6 21 total\n"),
            ),
            after(b"a\0b\0", "--total=only", "3 6 21\n"),
            after(b"a\0b\0", "--total=never", both),
            after(b"a\0b", "--total=auto", &format!("{both}3 6 21 total\n")),
            // The failure is not a second source, so there is no total.
            after(b"a\0", "--total=auto", "2 3 14 a\n"),
            after(b"", "--total=auto", ""),
            // Their own messages come before the list's.
            after(b"a\0no\0", "--total=auto", "2 3 14 a\n2 3 14 total\n")
                .reports(&["no: No such file or directory", reset]),
            after(b"\0", "--total=auto", "")
                .reports(&["-:1: invalid zero-length file name", reset]),
        ],
    );
}

/// Promise class: normative compatibility vector (GNU's messages and exit
/// codes).
#[test]
fn errors_match_gnu() {
    let when = |what: &str, value: &str| {
        format!(
            "{what} argument {value} for '--total'\nValid arguments are:\n  - 'auto'\n  - 'always'\n  - 'only'\n  - 'never'"
        )
    };
    let missing = "no: No such file or directory";
    let folder = "d: Is a directory";
    let mut not_text = misuse(&[], "invalid option -- '\u{fffd}'");
    not_text.args = vec![b"-\xff".to_vec()];
    check_rows(
        "errors_match_gnu",
        vec![
            row(&["no"], "").reports(&[missing]),
            row(&["a", "no"], " 2  3 14 a\n 2  3 14 total\n").reports(&[missing]),
            row(&["no", "a"], " 2  3 14 a\n 2  3 14 total\n").reports(&[missing]),
            row(&["no", "no"], "0 0 0 total\n").reports(&[missing, missing]),
            row(&["--total=only", "no"], "0 0 0\n").reports(&[missing]),
            row(&["d"], "      0       0       0 d\n").reports(&[folder]),
            row(&["-l", "d"], "0 d\n").reports(&[folder]),
            row(
                &["-l", "a", "d", "no"],
                "      2 a\n      0 d\n      2 total\n",
            )
            .reports(&[folder, missing]),
            row(&[""], "").reports(&["invalid zero-length file name"]),
            row(&["", "a"], " 2  3 14 a\n 2  3 14 total\n")
                .reports(&["invalid zero-length file name"]),
            row(&["a b"], "").reports(&["'a b': No such file or directory"]),
            row(&["it's"], "").reports(&["\"it's\": No such file or directory"]),
            row(&["x'$y"], "").reports(&["'x'\\''$y': No such file or directory"]),
            row(&["n\no"], "").reports(&["'n'$'\\n''o': No such file or directory"]),
            row(&["a/x"], "").reports(&["a/x: Not a directory"]),
            row(&[], "      0       0       0\n")
                .reads_the_folder()
                .reports(&["'standard input': Is a directory"]),
            row(
                &["-", "a"],
                "      0       0       0 -\n      2       3      14 a\n      2       3      14 total\n",
            )
            .reads_the_folder()
            .reports(&["-: Is a directory"]),
            misuse(&["-q"], "invalid option -- 'q'"),
            misuse(&["no", "-lq"], "invalid option -- 'q'"),
            not_text,
            misuse(&["--bogus"], "unrecognized option '--bogus'"),
            misuse(&["--bogus=3"], "unrecognized option '--bogus=3'"),
            misuse(&["--total"], "option '--total' requires an argument"),
            misuse(&["--t"], "option '--total' requires an argument"),
            misuse(
                &["--files0-from"],
                "option '--files0-from' requires an argument",
            ),
            misuse(&["--lines=3"], "option '--lines' doesn't allow an argument"),
            misuse(&["--v=1"], "option '--version' doesn't allow an argument"),
            misuse(
                &["--=3"],
                "option '--=3' is ambiguous; possibilities: '--bytes' '--chars' '--lines' '--words' '--debug' '--files0-from' '--max-line-length' '--total' '--help' '--version'",
            ),
            misuse(&["--total=x"], &when("invalid", "'x'")),
            misuse(&["--total=x\ny"], &when("invalid", "'x\\ny'")),
            misuse(&["--total=a"], &when("ambiguous", "'a'")),
            misuse(&["--total="], &when("ambiguous", "''")),
            row(&["a"], "").into_full().reports(&["write error"]),
            row(&["--help"], "").into_full().reports(&["write error"]),
            // The later operands are still read, so that their errors show.
            row(&["a", "no", "d"], "")
                .into_full()
                .reports(&[missing, folder, "write error"]),
        ],
    );
}

/// Promise class: normative compatibility vector. Links that stay in the
/// folder. A link that is itself an operand is counted alone here, because it
/// takes part in the width in the tool's own way.
#[test]
fn links_in_the_folder_match_gnu() {
    check_rows(
        "links_in_the_folder_match_gnu",
        vec![
            row(&["-l", "link"], "2 link\n"),
            row(
                &["ld/g", "b"],
                " 1  2  8 ld/g\n 1  3  7 b\n 2  5 15 total\n",
            )
            .given("d/g", b"inner g\n")
            .linked(&[("ld", "d")]),
            row(&["-l", "ld/up"], "2 ld/up\n").linked(&[("ld", "d"), ("d/up", "../a")]),
            row(
                &["--files0-from=ll"],
                " 2  3 14 a\n 1  3  7 b\n 3  6 21 total\n",
            )
            .linked(&[("ll", "list")]),
            row(&["-l", "ld"], "0 ld\n")
                .linked(&[("ld", "d")])
                .reports(&["ld: Is a directory"]),
            row(&["-l", "loop"], "")
                .linked(&[("loop", "loop")])
                .reports(&["loop: Too many levels of symbolic links"]),
            row(&["-l", "gone"], "")
                .linked(&[("gone", "nothing")])
                .reports(&["gone: No such file or directory"]),
            row(&["-l", "link/"], "").reports(&["link/: Not a directory"]),
        ],
    );
}

/// Promise class: normative compatibility vector for the tool's own answers.
#[test]
fn each_divergence_is_as_stated() {
    let help = "\
usage: wc [OPTION]... [FILE]...
       wc [OPTION]... --files0-from=F
Count each FILE, or standard input for - or no FILE. The default is -lwc.

  -l, --lines            print the number of line ends
  -w, --words            print the number of words
  -m, --chars            print the number of characters, which are bytes
  -c, --bytes            print the number of bytes
  -L, --max-line-length  print the width of the widest line
      --total=WHEN       print a total: auto, always, only or never
      --files0-from=F    count the files named in F, each name ended by NUL;
                         with - the names come from standard input
      --debug            ignored
      --help             print this text
      --version          print the tool's name
";
    let list = FILES[6].1;
    check_rows(
        "each_divergence_is_as_stated",
        vec![
            // Standard input is a regular file in these three. GNU uses its
            // size for the width: ` 2  3 14`, and for the names ` 2  3 14 a`
            // and the lines under it.
            row(&[], "      2       3      14\n").reads(FILES[0].1),
            row(&["-l", "-", "b"], "      2 -\n      1 b\n      3 total\n").reads(FILES[0].1),
            row(&["--files0-from=-"], "2 3 14 a\n1 3 7 b\n3 6 21 total\n").reads(list),
            // GNU prints texts of its own.
            row(&["--help", "-q"], help),
            row(&["--version"], "wc (Ken examples)\n"),
            // GNU adds `wc: using avx2 hardware support`, or what else the
            // processor has.
            row(&["--debug", "-l", "a"], "2 a\n"),
            // GNU follows these.
            row(&["-l", "../x", "/dev/null", "a"], " 2 a\n 2 total\n")
                .reports(&["../x: Capability denied", "/dev/null: Capability denied"]),
            row(&["-l", "out"], "")
                .linked(&[("out", "/dev/null")])
                .reports(&["out: Capability denied"]),
            // GNU uses the size of `a` for the width: ` 2  3 14 link`, and the
            // lines under it.
            row(
                &["link", "b"],
                "      2       3      14 link\n      1       3       7 b\n      3       6      21 total\n",
            ),
            row(&["--files0-from=/dev/null"], "")
                .reports(&["cannot open '/dev/null' for reading: Capability denied"]),
        ],
    );
}

/// Starts `ken run` on the tool in `dir`, which holds FILES, with an empty
/// standard input and, if there is one, this C source preloaded.
fn ken_run(dir: &Path, args: &[&str], stdout: Stdio, preload: Option<&str>) -> std::process::Child {
    let mut command = Command::new(env!("CARGO_BIN_EXE_ken"));
    command
        .arg("run")
        .arg(tool())
        .arg("--")
        .args(args)
        .current_dir(dir)
        .env_remove("RUST_MIN_STACK")
        .env_remove("POSIXLY_CORRECT")
        .stdin(Stdio::null())
        .stdout(stdout)
        .stderr(File::create(dir.join("stderr")).unwrap());
    if let Some(source) = preload {
        let (file, library) = (dir.join("preload.c"), dir.join("preload.so"));
        std::fs::write(&file, source).unwrap();
        let status = Command::new("cc")
            .args(["-shared", "-fPIC", "-o"])
            .args([&library, &file])
            .arg("-ldl")
            .status()
            .expect("compile the preload");
        assert!(status.success(), "the preload does not compile");
        command.env("LD_PRELOAD", library);
    }
    command.spawn().expect("spawn ken run")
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

/// Runs the tool through `ken run` with this body for the host's positioned
/// reads, where `next` is the real one, and returns its result and streams.
fn with_reads(body: &str, args: &[&str], f: &[u8]) -> (Option<i32>, String, String) {
    let dir = tempfile::tempdir_in("/tmp").unwrap();
    fill(dir.path());
    std::fs::write(dir.path().join("f"), f).unwrap();
    let one = |name: &str, offset: &str| {
        format!(
            "ssize_t {name}(int fd, void *buf, size_t count, {offset} offset) {{\n\
             static ssize_t (*next)(int, void *, size_t, {offset}) = 0;\n\
             if (!next) next = dlsym(RTLD_NEXT, \"{name}\");\n{body}\n}}\n"
        )
    };
    let source = format!(
        "#define _GNU_SOURCE\n#include <dlfcn.h>\n#include <errno.h>\n#include <sys/types.h>\n\
         #include <unistd.h>\n{}{}",
        one("pread", "off_t"),
        one("pread64", "off64_t")
    );
    let started = Instant::now();
    let stdout = File::create(dir.path().join("stdout")).unwrap();
    let child = ken_run(dir.path(), args, stdout.into(), Some(&source));
    let code = exit_code(started, child);
    let read = |name: &str| std::fs::read_to_string(dir.path().join(name)).unwrap();
    (code, read("stdout"), read("stderr"))
}

/// AC-2, through `ken run`. Promise class: durable invariant. The file has two
/// chunks and a tail, with a word across the first boundary and an LF before
/// the second. The host gives at most 61 octets for a read, so most of the
/// boundaries fall inside a word. 61 is prime, so they drift across the
/// repeating text. The counts are GNU's.
#[test]
fn ken_run_counts_the_same_in_short_reads() {
    let mut input = Vec::new();
    while input.len() < CHUNK - 4 {
        input.extend_from_slice(b"ab cd\tef\r\n");
    }
    input.truncate(CHUNK - 4);
    input.extend_from_slice(b" straddle ");
    while input.len() < 2 * CHUNK - 1 {
        input.extend_from_slice(b"\xc3\xa9t\x00 x\x0b");
    }
    input.truncate(2 * CHUNK - 1);
    input.extend_from_slice(b"\nthird chunk\x0cwords\nand an unterminated tail");
    let short = "return next(fd, buf, count > 61 ? 61 : count, offset);";
    let expected = " 411 2405 8234 1764 f\n";
    let ran = with_reads(short, &["-lwcL", "f"], &input);
    assert_eq!(ran, (Some(0), expected.into(), String::new()));
}

/// Through `ken run`. Promise class: normative compatibility vector. Reading a
/// list that is a regular file fails. GNU then counts nothing and prints no
/// total, whatever was asked for.
#[test]
fn ken_run_counts_nothing_when_a_list_in_a_file_fails() {
    let failing = "(void)next; errno = EIO; return -1;";
    let args = &["--files0-from=f", "--total=always"];
    let ran = with_reads(failing, args, b"a\0b\0");
    let message = "wc: cannot read file names from 'f'\n";
    assert_eq!(ran, (Some(1), String::new(), message.into()));
}

/// The host's read after the first `CHUNK` octets of a file fails. A smaller file
/// is read to its end.
const SECOND_CHUNK_FAILS: &str =
    "if (offset == 4096) { errno = EIO; return -1; }\nreturn next(fd, buf, count, offset);";

/// Promise class: normative compatibility vector (GNU's answer for this list).
/// The first read gives both names, and the second one fails. The row shows
/// that the tool counts nothing after a later read of a small list either.
#[test]
fn ken_run_counts_nothing_when_a_later_read_of_a_list_fails() {
    let failing =
        "if (offset > 0) { errno = EIO; return -1; }\nreturn next(fd, buf, count, offset);";
    let args = &["--files0-from=f", "--total=always"];
    let ran = with_reads(failing, args, b"a\0b\0");
    let message = "wc: cannot read file names from 'f'\n";
    assert_eq!(ran, (Some(1), String::new(), message.into()));
}

/// The most octets of a list that GNU reads whole before it counts: 10 MiB.
const READ_WHOLE: usize = 10_485_760;

/// Runs the tool on a list of `size` octets whose second read fails. The first
/// chunk holds `a` and the start of a second name, which is a long spelling of
/// `b` as far as it was read. Gives that name too.
fn a_list_that_fails(size: usize) -> (String, (Option<i32>, String, String)) {
    let name = [".//", &"./".repeat((CHUNK - 6) / 2), "b"].concat();
    let mut list = format!("a\0{name}").into_bytes();
    assert_eq!(list.len(), CHUNK);
    list.resize(size, b'z');
    let ran = with_reads(SECOND_CHUNK_FAILS, &["--files0-from=f"], &list);
    (name, ran)
}

/// Promise class: normative compatibility vector (GNU 9.7's answer for this
/// list, whose second read `strace` made fail). Nothing of the first chunk is
/// counted. This is the largest list for which that holds: with one octet more
/// the row below applies.
#[test]
fn ken_run_counts_nothing_when_the_largest_whole_list_fails() {
    let (_, ran) = a_list_that_fails(READ_WHOLE);
    let message = "wc: cannot read file names from 'f'\n";
    assert_eq!(ran, (Some(1), String::new(), message.into()));
}

/// Promise class: normative compatibility vector (GNU 9.7's answer for this
/// list, whose second read `strace` made fail). The list is one octet longer
/// than the one above, and both names are counted. The size alone decides.
#[test]
fn ken_run_counts_the_names_before_a_failure_in_a_large_list() {
    let (name, (code, stdout, stderr)) = a_list_that_fails(READ_WHOLE + 1);
    assert_eq!(stderr, "wc: f: read error: Input/output error\n");
    assert_eq!(stdout, format!("2 3 14 a\n1 3 7 {name}\n3 6 21 total\n"));
    assert_eq!(code, Some(1));
}

/// Promise class: normative compatibility vector (GNU's answer, whose second
/// read was made to fail as well). What was counted before the failure is
/// printed and is part of the total.
#[test]
fn ken_run_counts_what_it_read_of_a_file_that_fails_part_way() {
    let input = [vec![b'x'; CHUNK - 1], b"\nmore".to_vec()].concat();
    let ran = with_reads(SECOND_CHUNK_FAILS, &["f", "a"], &input);
    let message = "wc: f: Input/output error\n";
    let counts = "   1    1 4096 f\n   2    3   14 a\n   3    4 4110 total\n";
    assert_eq!(ran, (Some(1), counts.into(), message.into()));
}

/// A divergence. Promise class: normative compatibility vector for the tool's
/// own answer. Nobody reads standard output. The tool stops without a word and
/// exits 1. GNU is ended by SIGPIPE, also without a word.
#[test]
fn ken_run_is_silent_when_the_reader_has_gone() {
    let dir = tempfile::tempdir_in("/tmp").unwrap();
    fill(dir.path());
    let started = Instant::now();
    let mut child = ken_run(dir.path(), &["a", "no"], Stdio::piped(), None);
    drop(child.stdout.take());
    assert_eq!(exit_code(started, child), Some(1));
    let stderr = std::fs::read_to_string(dir.path().join("stderr")).unwrap();
    assert_eq!(stderr, "");
}
