//! APP-COREUTILS-UNIQ-DROP-IN: `examples/uniq/uniq.ken.md`, checked and run.
//!
//! The expected streams, files and exit codes are what GNU coreutils 9.7 `uniq`
//! gave with `LC_ALL=C` for the same arguments, input and files, recorded as
//! constants. No test runs a `uniq` program. The two tests named `*_as_stated`
//! pin the tool's own answers and say what GNU does.
//!
//! Most of the time of a `ken run` of this tool goes to checking the proofs of
//! the packages it imports. So a row test here checks the tool once, forks, and
//! runs the checked program in one child for each row, on the real host, with
//! the library function behind `ken run`. The tests named `ken_run_*` go through
//! `ken run` itself.
#![cfg(target_os = "linux")]

use std::fs::File;
use std::io::{Read, Write};
use std::os::fd::AsRawFd;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use ken_elaborator::modules::{discover_source_path, SourcePathKind};
use ken_elaborator::{ElabEnv, ElabResult};

// One run of `ken run`, checking included. It took 13 to 33 s on a busy shared
// machine. The watchdog leaves room for a shared CI runner.
const RUN: Duration = Duration::from_secs(300);

// One row in a forked child, without the checking. The longest took 8.9 s on
// that machine.
const ROW: Duration = Duration::from_secs(120);

// The stack `ken run` gives its elaboration and evaluation thread
// (`CLI_ELABORATION_STACK_BYTES` in ken-cli's main.rs). Stated so that these
// rows run on what the command runs on, not on the harness's default.
const STACK: usize = 256 * 1024 * 1024;

const HELP: &str = "Try 'uniq --help' for more information.\n";

/// `chunk_capacity` in the tool: the octets of one read and of one write to a
/// file.
const CHUNK: usize = 4096;

/// The files in the folder of every row, besides the folder `d`, the link
/// `link` to `/dev/null` and the named pipe `pipe`. `no` is never there.
const FILES: [(&str, &[u8]); 10] = [
    ("f", b"a\na\nb\nB\nc 2\nc 2"),
    ("g", b"x 1 k\ny 1 k\nz 2 k\n"),
    ("s", b"a\nb\n"),
    ("e", b""),
    ("t", b"a1\na2\na3\nb\nc1\nc2\nc3\nd\n"),
    ("l", b"\n\na\n\n\n"),
    ("w", b"k a\nk  a\nk\ta\nk\n"),
    ("z", b"x a\0y\na\0z\na\0"),
    ("+1c", b"p\np\n"),
    ("-1", b"q\nq\n"),
];

fn tool() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/uniq/uniq.ken.md")
}

enum Input {
    Octets(Vec<u8>),
    /// Standard input is the folder `d`.
    Folder,
}

enum Output {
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
    input: Input,
    env: Vec<(&'static str, &'static str)>,
    output: Output,
    /// The most octets a file may get.
    limit: Option<u64>,
    code: i32,
    stdout: Vec<u8>,
    stderr: String,
    /// A file and its contents after the run, or None if it must not be there.
    file: Option<(&'static str, Option<Vec<u8>>)>,
}

/// A row with an empty input that ends with exit code 0 and this output until
/// it is told otherwise.
fn row(args: &[&str], stdout: &[u8]) -> Row {
    Row {
        args: args.iter().map(|arg| arg.as_bytes().to_vec()).collect(),
        input: Input::Octets(Vec::new()),
        env: vec![("LC_ALL", "C"), ("PATH", "/usr/bin:/bin")],
        output: Output::Kept,
        limit: None,
        code: 0,
        stdout: stdout.into(),
        stderr: String::new(),
        file: None,
    }
}

/// A row that only refuses its arguments: exit 1 with `uniq: `, this message
/// and GNU's `Try` line.
fn misuse(args: &[&str], message: &str) -> Row {
    let mut row = row(args, b"").reports(message);
    row.stderr.push_str(HELP);
    row
}

/// The arguments of a table entry, which have no spaces in them.
fn words(args: &str) -> Vec<&str> {
    args.split(' ').collect()
}

fn prints(table: &[(&str, &[u8])]) -> Vec<Row> {
    let made = table.iter().map(|(args, out)| row(&words(args), out));
    made.collect()
}

fn fails(table: &[(&str, &str)]) -> Vec<Row> {
    let made = table
        .iter()
        .map(|(args, why)| row(&words(args), b"").reports(why));
    made.collect()
}

fn misuses(table: &[(&str, &str)]) -> Vec<Row> {
    let made = table.iter().map(|(args, why)| misuse(&words(args), why));
    made.collect()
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

    fn given(mut self, name: &'static str, value: &'static str) -> Row {
        self.env.push((name, value));
        self
    }

    fn into(mut self, output: Output) -> Row {
        self.output = output;
        self
    }

    fn limited(mut self, octets: u64) -> Row {
        self.limit = Some(octets);
        self
    }

    fn writes(mut self, name: &'static str, contents: &[u8]) -> Row {
        self.file = Some((name, Some(contents.to_vec())));
        self
    }

    fn leaves_out(mut self, name: &'static str) -> Row {
        self.file = Some((name, None));
        self
    }

    /// Exit 1 with `uniq: ` and this line on standard error.
    fn reports(mut self, line: &str) -> Row {
        self.code = 1;
        self.stderr = format!("uniq: {line}\n");
        self
    }
}

/// Puts FILES, the folders `d` and `that's`, the link `link` to `/dev/null` and the named
/// pipe `pipe` in `dir`.
fn fill(dir: &Path) {
    for (name, contents) in FILES {
        std::fs::write(dir.join(name), contents).unwrap();
    }
    for name in ["d", "that's"] {
        std::fs::create_dir(dir.join(name)).unwrap();
    }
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
    let stdin = File::open(match row.input {
        Input::Octets(_) => out.join("stdin"),
        Input::Folder => dir.join("d"),
    })
    .map_err(text)?;
    let stdout = match row.output {
        Output::Kept => File::create(out.join("stdout")).map_err(text)?,
        Output::Full => File::options()
            .write(true)
            .open("/dev/full")
            .map_err(text)?,
        Output::Gone => {
            let (reader, writer) = std::io::pipe().map_err(text)?;
            drop(reader);
            File::from(std::os::fd::OwnedFd::from(writer))
        }
    };
    let stderr = File::create(out.join("stderr")).map_err(text)?;
    for (file, stream) in [(&stdin, 0), (&stdout, 1), (&stderr, 2)] {
        // SAFETY: both descriptors are open, and this process is a forked
        // child whose standard streams nothing else uses.
        if unsafe { libc::dup2(file.as_raw_fd(), stream) } != stream {
            return Err(text(std::io::Error::last_os_error()));
        }
    }
    std::env::set_current_dir(dir).map_err(text)?;
    if let Some(octets) = row.limit {
        let limit = libc::rlimit {
            rlim_cur: octets,
            rlim_max: octets,
        };
        // SAFETY: `limit` is a valid pointer for the call, and this process is a
        // forked child, so neither the limit nor the ignored signal reaches the
        // harness.
        unsafe {
            libc::signal(libc::SIGXFSZ, libc::SIG_IGN);
            if libc::setrlimit(libc::RLIMIT_FSIZE, &limit) != 0 {
                return Err(text(std::io::Error::last_os_error()));
            }
        }
    }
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
        if let Some((name, expected)) = &row.file {
            let seen = match *name {
                "pipe" => Some(held_by(&mut pipe)),
                _ => std::fs::read(dir.path().join(name)).ok(),
            };
            if seen != *expected {
                let show = |file: &Option<Vec<u8>>| file.as_deref().map(shown);
                let (seen, expected) = (show(&seen), show(expected));
                wrong.push(format!("{name}: {seen:?}\n  expected {expected:?}"));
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
/// and where it puts counts and empty lines).
#[test]
fn groups_and_counts_match_gnu() {
    let rows = prints(&[
        ("f", b"a\nb\nB\nc 2\n"),
        ("-c f", b"      2 a\n      1 b\n      1 B\n      2 c 2\n"),
        ("-d f", b"a\nc 2\n"),
        ("-u f", b"b\nB\n"),
        ("-du f", b""),
        ("-cd f", b"      2 a\n      2 c 2\n"),
        ("-cu f", b"      1 b\n      1 B\n"),
        ("-cdu f", b""),
        ("-D f", b"a\na\nc 2\nc 2\n"),
        ("-D -d f", b"a\na\nc 2\nc 2\n"),
        ("-D -w1 t", b"a1\na2\na3\nc1\nc2\nc3\n"),
        ("-D -u -w1 t", b"a1\na2\nc1\nc2\n"),
        ("-Dud -w1 t", b"a1\na2\nc1\nc2\n"),
        ("-D s", b""),
        ("--all-repeated f", b"a\na\nc 2\nc 2\n"),
        ("--all-repeated=none f", b"a\na\nc 2\nc 2\n"),
        (
            "--all-repeated=separate -w1 t",
            b"a1\na2\na3\n\nc1\nc2\nc3\n",
        ),
        (
            "--all-repeated=prepend -w1 t",
            b"\na1\na2\na3\n\nc1\nc2\nc3\n",
        ),
        ("--all-repeated=separate -u -w1 t", b"a1\na2\n\nc1\nc2\n"),
        ("--all-repeated=prepend -u -w1 t", b"\na1\na2\n\nc1\nc2\n"),
        ("--all-repeated=prepend s", b""),
        ("-D --all-repeated=separate f", b"a\na\n\nc 2\nc 2\n"),
        ("--all-repeated=separate -D f", b"a\na\nc 2\nc 2\n"),
        ("--group f", b"a\na\n\nb\n\nB\n\nc 2\nc 2\n"),
        ("--group=separate f", b"a\na\n\nb\n\nB\n\nc 2\nc 2\n"),
        ("--group=prepend f", b"\na\na\n\nb\n\nB\n\nc 2\nc 2\n"),
        ("--group=append f", b"a\na\n\nb\n\nB\n\nc 2\nc 2\n\n"),
        ("--group=both f", b"\na\na\n\nb\n\nB\n\nc 2\nc 2\n\n"),
        ("--group -w1 t", b"a1\na2\na3\n\nb\n\nc1\nc2\nc3\n\nd\n"),
        ("--group=both --group f", b"a\na\n\nb\n\nB\n\nc 2\nc 2\n"),
        ("l", b"\na\n\n"),
        ("-c l", b"      2 \n      1 a\n      2 \n"),
        ("-u l", b"a\n"),
        ("-D l", b"\n\n\n\n"),
        ("--group l", b"\n\n\na\n\n\n\n"),
        ("e", b""),
        ("-c e", b""),
        ("-D e", b""),
        ("--group=append e", b""),
        ("--group=both e", b""),
    ]);
    check_rows("groups_and_counts_match_gnu", rows);
}

/// AC-1. Promise class: normative compatibility vector (what GNU compares).
#[test]
fn compared_parts_match_gnu() {
    let mut rows = prints(&[
        ("-i f", b"a\nb\nc 2\n"),
        ("-ci f", b"      2 a\n      2 b\n      2 c 2\n"),
        ("-f1 g", b"x 1 k\nz 2 k\n"),
        ("-f1 -s2 g", b"x 1 k\n"),
        ("-f 1 -s 2 -w 0 g", b"x 1 k\n"),
        ("-f1 s", b"a\n"),
        ("-f9 g", b"x 1 k\n"),
        ("-s9 s", b"a\n"),
        ("-s1 -w1 t", b"a1\na2\na3\nb\nc1\nc2\nc3\nd\n"),
        ("-s1 -c g", b"      2 x 1 k\n      1 z 2 k\n"),
        (
            "-w1 -c t",
            b"      3 a1\n      1 b\n      3 c1\n      1 d\n",
        ),
        ("-w0 f", b"a\n"),
        ("-w0 -c t", b"      8 a1\n"),
        ("-f1 w", b"k a\nk  a\nk\ta\nk\n"),
        ("-f1 -s1 w", b"k a\nk  a\nk\ta\nk\n"),
        ("-f1 -w1 g", b"x 1 k\n"),
        ("-f0 -s0 s", b"a\nb\n"),
        ("-z z", b"x a\0y\na\0z\na\0"),
        ("-z -c z", b"      1 x a\0      1 y\na\0      1 z\na\0"),
        ("-z --group z", b"x a\0\0y\na\0\0z\na\0"),
        ("-zf1 z", b"x a\0y\na\0"),
        ("-z f", b"a\na\nb\nB\nc 2\nc 2\0"),
    ]);
    rows.extend([
        row(&["-i"], b"\xc0\n\xe0\nZ\n[\n{\n@\n`\n").reads(b"\xc0\n\xe0\nZ\nz\n[\n{\n@\n`\n"),
        row(&["-i", "-w1"], b"Ab\nBc\n").reads(b"Ab\naB\nBc\n"),
        row(&[], b"a\0b\na\0c\na\n").reads(b"a\0b\na\0c\na\n"),
        row(&[], b"a\n").reads(b"a\na"),
        row(&[], b"a\nb\n").reads(b"a\nb"),
        row(&["-f1"], b"x\0y\n").reads(b"x\0y\nx\0z\n"),
        row(&["-f1"], b"x\ty\nx\tz\n").reads(b"x\ty\nx\tz\n"),
        row(&["-f1"], b"x\x0by\n").reads(b"x\x0by\nx\x0bz\n"),
        row(&["-f1"], b"x\x0cy\n").reads(b"x\x0cy\nx\x0cz\n"),
        row(&["-f1"], b"x\ry\n").reads(b"x\ry\nx\rz\n"),
        row(&["-f1"], b"x\x1fy\n").reads(b"x\x1fy\nx\x1fz\n"),
        row(&["-f1"], b"x y\nx z\n").reads(b"x y\nx z\n"),
        row(&["-f1"], b"x!y\n").reads(b"x!y\nx!z\n"),
        row(&["-f1"], b"x\xa0y\n").reads(b"x\xa0y\nx\xa0z\n"),
        row(&["-zD"], b"a\0a\0").reads(b"a\0a\0b"),
    ]);
    check_rows("compared_parts_match_gnu", rows);
}

/// AC-1. Promise class: normative compatibility vector (GNU's option forms,
/// numbers and environment).
#[test]
fn options_and_numbers_match_gnu() {
    let mut rows = prints(&[
        ("g -c", b"      1 x 1 k\n      1 y 1 k\n      1 z 2 k\n"),
        ("-- g", b"x 1 k\ny 1 k\nz 2 k\n"),
        ("-c -- g", b"      1 x 1 k\n      1 y 1 k\n      1 z 2 k\n"),
        ("-- ./-1", b"q\n"),
        ("-- -1", b"q\n"),
        ("+1c", b"p\n"),
        ("--co f", b"      2 a\n      1 b\n      1 B\n      2 c 2\n"),
        ("--r f", b"a\nc 2\n"),
        ("--a f", b"a\na\nc 2\nc 2\n"),
        ("--all-r=p f", b"\na\na\n\nc 2\nc 2\n"),
        ("--g=b s", b"\na\n\nb\n\n"),
        ("--group=a s", b"a\n\nb\n\n"),
        ("--i f", b"a\nb\nc 2\n"),
        ("--u f", b"b\nB\n"),
        ("--skip-f=1 g", b"x 1 k\nz 2 k\n"),
        ("--skip-f 1 g", b"x 1 k\nz 2 k\n"),
        ("--skip-c 1 s", b"a\n"),
        ("--ch=0 s", b"a\n"),
        ("--z z", b"x a\0y\na\0z\na\0"),
        ("-cf1 g", b"      2 x 1 k\n      1 z 2 k\n"),
        ("-1 g", b"x 1 k\nz 2 k\n"),
        ("-2 g", b"x 1 k\n"),
        ("-c1 g", b"      2 x 1 k\n      1 z 2 k\n"),
        ("-1c g", b"      2 x 1 k\n      1 z 2 k\n"),
        ("-1 -2 g", b"x 1 k\n"),
        ("-1f2 g", b"x 1 k\n"),
        ("-f2 -1 g", b"x 1 k\nz 2 k\n"),
        ("-1 -f0 g", b"x 1 k\ny 1 k\nz 2 k\n"),
        ("g -1", b"x 1 k\nz 2 k\n"),
        ("+1 g", b"x 1 k\nz 2 k\n"),
        ("+4 g", b"x 1 k\n"),
        ("-1 +2 g", b"x 1 k\n"),
        ("-s4 +1 g", b"x 1 k\nz 2 k\n"),
        ("+1 -s4 g", b"x 1 k\n"),
        ("+1 +4 g", b"x 1 k\n"),
        ("-w 99999999999999999999999 f", b"a\nb\nB\nc 2\n"),
        ("-f 99999999999999999999999 f", b"a\n"),
        ("-s 99999999999999999999999 f", b"a\n"),
        ("-99999999999999999999999 g", b"x 1 k\n"),
        ("+99999999999999999999999 g", b"x 1 k\n"),
        ("-f +1 g", b"x 1 k\nz 2 k\n"),
        ("-f 01 g", b"x 1 k\nz 2 k\n"),
        ("-f -0 g", b"x 1 k\ny 1 k\nz 2 k\n"),
        ("-f -00 g", b"x 1 k\ny 1 k\nz 2 k\n"),
    ]);
    rows.extend(fails(&[
        ("-f1c g", "1c: invalid number of fields to skip"),
        ("-f x f", "x: invalid number of fields to skip"),
        ("-f + f", "+: invalid number of fields to skip"),
        ("-f - f", "-: invalid number of fields to skip"),
        ("-f -1 f", "-1: invalid number of fields to skip"),
        ("-f +-0 f", "+-0: invalid number of fields to skip"),
        ("-f ++1 f", "++1: invalid number of fields to skip"),
        ("-f 1k f", "1k: invalid number of fields to skip"),
        ("-f 0x1 f", "0x1: invalid number of fields to skip"),
        (
            "-f 99999999999999999999999x f",
            "99999999999999999999999x: invalid number of fields to skip",
        ),
        ("-s -1 f", "-1: invalid number of bytes to skip"),
        ("-w x f", "x: invalid number of bytes to compare"),
        ("-f=1 f", "=1: invalid number of fields to skip"),
        ("--skip-fields= f", ": invalid number of fields to skip"),
        ("--skip-chars=x f", "x: invalid number of bytes to skip"),
        (
            "--check-chars=1x f",
            "1x: invalid number of bytes to compare",
        ),
        ("-f1 -fx f", "x: invalid number of fields to skip"),
        ("-f x --help", "x: invalid number of fields to skip"),
    ]));
    rows.extend([
        row(&["-"], b"a\n").reads(b"a\na\n"),
        row(&["-", "-"], b"a\n").reads(b"a\na\n"),
        row(&["-f", " 1", "g"], b"x 1 k\nz 2 k\n"),
        row(&["-f", "\t\x0b\x0c\r\n +1", "g"], b"x 1 k\nz 2 k\n"),
        row(&["-12"], b"a a a a a a a a a a a a a a\n")
            .reads(b"a a a a a a a a a a a a a a\na a a a a a a a a a a b a a\n"),
        row(
            &["-12"],
            b"a a a a a a a a a a a a a a\na a a a a a a a a a a a b a\n",
        )
        .reads(b"a a a a a a a a a a a a a a\na a a a a a a a a a a a b a\n"),
        row(
            &["-1", "-c", "-2"],
            b"      2 a a a a a a a a a a a a a a\n",
        )
        .reads(b"a a a a a a a a a a a a a a\na a a a a a a a a a a b a a\n"),
        row(
            &["-1", "-c", "-2"],
            b"      1 a a a a a a a a a a a a a a\n      1 a a a a a a a a a a a a b a\n",
        )
        .reads(b"a a a a a a a a a a a a a a\na a a a a a a a a a a a b a\n"),
        row(&["-f3", "-1", "-2"], b"a a a a a a a a a a a a a a\n")
            .reads(b"a a a a a a a a a a a a a a\na a a a a a a a a a a b a a\n"),
        row(
            &["-f3", "-1", "-2"],
            b"a a a a a a a a a a a a a a\na a a a a a a a a a a a b a\n",
        )
        .reads(b"a a a a a a a a a a a a a a\na a a a a a a a a a a a b a\n"),
        row(&["-1", "-f3", "-2"], b"a a a a a a a a a a a a a a\n")
            .reads(b"a a a a a a a a a a a a a a\na b a a a a a a a a a a a a\n"),
        row(
            &["-1", "-f3", "-2"],
            b"a a a a a a a a a a a a a a\na a b a a a a a a a a a a a\n",
        )
        .reads(b"a a a a a a a a a a a a a a\na a b a a a a a a a a a a a\n"),
        row(&["-1", "+0", "-2"], b"a a a a a a a a a a a a a a\n")
            .reads(b"a a a a a a a a a a a a a a\na a a a a a a a a a a b a a\n"),
        row(
            &["-1", "-s0", "-2"],
            b"a a a a a a a a a a a a a a\na a a a a a a a a a a a b a\n",
        )
        .reads(b"a a a a a a a a a a a a a a\na a a a a a a a a a a a b a\n"),
        row(&["-f", "", "f"], b"").reports(": invalid number of fields to skip"),
        row(&["-f", "- 0", "f"], b"").reports("- 0: invalid number of fields to skip"),
        row(&["-f", "+ 1", "f"], b"").reports("+ 1: invalid number of fields to skip"),
        row(&["-f", "1 ", "f"], b"").reports("1 : invalid number of fields to skip"),
        row(&["-f", "x\ny", "f"], b"").reports("x\ny: invalid number of fields to skip"),
        row(&["g", "-c"], b"")
            .given("POSIXLY_CORRECT", "")
            .writes("-c", b"x 1 k\ny 1 k\nz 2 k\n"),
        row(&["-", "--"], b"")
            .reads(b"a\na\n")
            .given("POSIXLY_CORRECT", "")
            .writes("--", b"a\n"),
        row(&["g", "+1"], b"")
            .given("POSIXLY_CORRECT", "")
            .writes("+1", b"x 1 k\ny 1 k\nz 2 k\n"),
        row(&["-c", "g", "+1"], b"")
            .given("POSIXLY_CORRECT", "")
            .writes("+1", b"      1 x 1 k\n      1 y 1 k\n      1 z 2 k\n"),
        row(&["+1", "-c", "g"], b"      2 x 1 k\n      1 z 2 k\n").given("POSIXLY_CORRECT", ""),
        misuse(&["+1", "g", "-c", "x"], "extra operand 'x'").given("POSIXLY_CORRECT", ""),
        misuse(&["g", "--", "x"], "extra operand 'x'").given("POSIXLY_CORRECT", ""),
        row(&["+1", "g"], b"x 1 k\nz 2 k\n").given("_POSIX2_VERSION", "200111"),
        row(&["+1", "g"], b"x 1 k\nz 2 k\n").given("_POSIX2_VERSION", "200809"),
        row(&["+1", "g"], b"x 1 k\nz 2 k\n").given("_POSIX2_VERSION", ""),
        row(&["+1", "g"], b"x 1 k\nz 2 k\n").given("_POSIX2_VERSION", "x"),
        row(&["+1", "g"], b"x 1 k\nz 2 k\n").given("_POSIX2_VERSION", "200112x"),
        row(&["+1", "g"], b"x 1 k\nz 2 k\n").given("_POSIX2_VERSION", "-1"),
        row(&["+1"], b"")
            .reports("+1: No such file or directory")
            .given("_POSIX2_VERSION", "200112"),
        row(&["+1"], b"")
            .reports("+1: No such file or directory")
            .given("_POSIX2_VERSION", " 200112"),
        row(&["+1"], b"")
            .reports("+1: No such file or directory")
            .given("_POSIX2_VERSION", "200808"),
        row(&["+1", "-c", "x"], b"")
            .reports("+1: No such file or directory")
            .given("_POSIX2_VERSION", "200112"),
        misuse(&["+1", "g", "x"], "extra operand 'x'").given("_POSIX2_VERSION", "200112"),
        row(&["-1", "g"], b"x 1 k\nz 2 k\n").given("_POSIX2_VERSION", "200112"),
    ]);
    check_rows("options_and_numbers_match_gnu", rows);
}

/// AC-1. Promise class: normative compatibility vector (what GNU leaves in
/// OUTPUT, and that it opens INPUT first). The long line is written in three
/// pieces.
#[test]
fn output_files_match_gnu() {
    let mut rows = prints(&[("f -", b"a\nb\nB\nc 2\n")]);
    rows.extend(fails(&[
        ("no d", "no: No such file or directory"),
        ("f d", "d: Is a directory"),
        ("f no/x", "no/x: No such file or directory"),
        ("f s/x", "s/x: Not a directory"),
    ]));
    rows.extend([
        row(&["f", "o"], b"").writes("o", b"a\nb\nB\nc 2\n"),
        row(&["-c", "f", "o"], b"").writes("o", b"      2 a\n      1 b\n      1 B\n      2 c 2\n"),
        row(&["e", "o"], b"").writes("o", b""),
        row(&["f", "pipe"], b"").writes("pipe", b"a\nb\nB\nc 2\n"),
        row(&["f", "s"], b"").writes("s", b"a\nb\nB\nc 2\n"),
        row(&["s", "s"], b"").writes("s", b""),
        row(&["-", "o"], b"").reads(b"a\na\n").writes("o", b"a\n"),
        row(&["f", "d/o"], b"").writes("d/o", b"a\nb\nB\nc 2\n"),
        row(&["no", "o"], b"")
            .reports("no: No such file or directory")
            .leaves_out("o"),
        row(&["d", "o"], b"")
            .reports("error reading 'd': Is a directory")
            .writes("o", b""),
        row(&["f", ""], b"").reports("'': No such file or directory"),
        misuse(&["f", "o", "x"], "extra operand 'x'").leaves_out("o"),
        misuse(
            &["-cD", "f", "o"],
            "printing all duplicated lines and repeat counts is meaningless",
        )
        .leaves_out("o"),
    ]);
    let long = [vec![b'x'; 2 * CHUNK + 100], b"\n".to_vec()].concat();
    let numbers: Vec<u8> = (0..1000)
        .flat_map(|n| format!("{n}\n").into_bytes())
        .collect();
    rows.extend([
        row(&["-", "o"], b"")
            .reads(&[&long[..], &long, b"y"].concat())
            .writes("o", &[&long[..], b"y\n"].concat()),
        row(&["-", "o"], b"")
            .reads(&numbers)
            .limited(1024)
            .reports("write error: File too large")
            .writes("o", &numbers[..1024]),
        row(&["-", "o"], b"")
            .reads_the_folder()
            .reports("error reading '-': Is a directory")
            .writes("o", b""),
    ]);
    check_rows("output_files_match_gnu", rows);
}

/// AC-1. Promise class: normative compatibility vector (GNU's messages and exit
/// codes).
#[test]
fn errors_match_gnu() {
    let mut rows = Vec::new();
    rows.extend(fails(&[
        ("no", "no: No such file or directory"),
        ("d", "error reading 'd': Is a directory"),
        ("d/", "error reading 'd/': Is a directory"),
        ("that's", "error reading \"that's\": Is a directory"),
        ("s/x", "s/x: Not a directory"),
        ("it's", "\"it's\": No such file or directory"),
        ("x'$y", "'x'\\''$y': No such file or directory"),
        ("--group none", "none: No such file or directory"),
    ]));
    rows.extend(misuses(&[
("f o x", "extra operand 'x'"),
("f o x y", "extra operand 'x'"),
("f o -Q x", "invalid option -- 'Q'"),
("f o x -Q", "extra operand 'x'"),
("f - -- +1", "extra operand '+1'"),
("f o it's", "extra operand 'it\\'s'"),
("-cD f", "printing all duplicated lines and repeat counts is meaningless"),
("-D -c f", "printing all duplicated lines and repeat counts is meaningless"),
("--group -c f", "--group is mutually exclusive with -c/-d/-D/-u"),
("--group -d f", "--group is mutually exclusive with -c/-d/-D/-u"),
("--group -D f", "--group is mutually exclusive with -c/-d/-D/-u"),
("-u --group f", "--group is mutually exclusive with -c/-d/-D/-u"),
("--group -cD f", "--group is mutually exclusive with -c/-d/-D/-u"),
("--c f", "option '--c' is ambiguous; possibilities: '--count' '--check-chars'"),
("--s=1 f", "option '--s=1' is ambiguous; possibilities: '--skip-fields' '--skip-chars'"),
("--=3 f", "option '--=3' is ambiguous; possibilities: '--count' '--repeated' '--all-repeated' '--group' '--ignore-case' '--unique' '--skip-fields' '--skip-chars' '--check-chars' '--zero-terminated' '--help' '--version'"),
("-Q f", "invalid option -- 'Q'"),
("-cx f", "invalid option -- 'x'"),
("-1x f", "invalid option -- 'x'"),
("-D=none f", "invalid option -- '='"),
("--zz f", "unrecognized option '--zz'"),
("--zz=1 f", "unrecognized option '--zz=1'"),
("-s", "option requires an argument -- 's'"),
("-c -f", "option requires an argument -- 'f'"),
("-1w", "option requires an argument -- 'w'"),
("--skip-fields", "option '--skip-fields' requires an argument"),
("--ch", "option '--check-chars' requires an argument"),
("--count=3 f", "option '--count' doesn't allow an argument"),
("--h=1", "option '--help' doesn't allow an argument"),
("--v=1", "option '--version' doesn't allow an argument"),
]));
    rows.extend([
row(&[""], b"").reports("'': No such file or directory"),
row(&["a b"], b"").reports("'a b': No such file or directory"),
row(&["n\no"], b"").reports("'n'$'\\n''o': No such file or directory"),
row(&["no no/x"], b"").reports("'no no/x': No such file or directory"),
misuse(&["f", "o", ""], "extra operand ''"),
misuse(&["f", "o", "a b"], "extra operand 'a b'"),
misuse(&["f", "o", "n\no"], "extra operand 'n\\no'"),
misuse(&["--group=x", "f"], "invalid argument 'x' for '--group'\nValid arguments are:\n  - 'prepend'\n  - 'append'\n  - 'separate'\n  - 'both'"),
misuse(&["--all-repeated=x", "f"], "invalid argument 'x' for '--all-repeated'\nValid arguments are:\n  - 'none'\n  - 'prepend'\n  - 'separate'"),
misuse(&["--all-repeated=append", "f"], "invalid argument 'append' for '--all-repeated'\nValid arguments are:\n  - 'none'\n  - 'prepend'\n  - 'separate'"),
misuse(&["--group=", "f"], "ambiguous argument '' for '--group'\nValid arguments are:\n  - 'prepend'\n  - 'append'\n  - 'separate'\n  - 'both'"),
misuse(&["--all-repeated=", "f"], "ambiguous argument '' for '--all-repeated'\nValid arguments are:\n  - 'none'\n  - 'prepend'\n  - 'separate'"),
misuse(&["--group=x\ny", "f"], "invalid argument 'x\\ny' for '--group'\nValid arguments are:\n  - 'prepend'\n  - 'append'\n  - 'separate'\n  - 'both'"),
misuse(&["--group=it's", "f"], "invalid argument 'it\\'s' for '--group'\nValid arguments are:\n  - 'prepend'\n  - 'append'\n  - 'separate'\n  - 'both'"),
misuse(&["--group=separatex", "f"], "invalid argument 'separatex' for '--group'\nValid arguments are:\n  - 'prepend'\n  - 'append'\n  - 'separate'\n  - 'both'"),
]);
    let full = "write error: No space left on device";
    rows.extend([
        row(&[], b"")
            .reads_the_folder()
            .reports("error reading '-': Is a directory"),
        row(&["f"], b"").into(Output::Full).reports(full),
        row(&["--help"], b"").into(Output::Full).reports(full),
        row(&["d"], b"")
            .into(Output::Full)
            .reports("error reading 'd': Is a directory"),
    ]);
    check_rows("errors_match_gnu", rows);
}

/// AC-2. Promise class: durable invariant. Each input has something at CHUNK
/// that a tool which starts afresh there gets wrong, and is given as a file and
/// as standard input. The outputs are GNU's.
#[test]
fn a_line_a_field_and_a_group_may_cross_a_chunk_boundary() {
    let x = |count: usize, after: &str| [vec![b'x'; count], after.into()].concat();
    let group = |count: usize| b"a\n".repeat(count);
    let cases: Vec<(&[&str], Vec<u8>, Vec<u8>, Vec<u8>)> = vec![
        // A line, whose equal follows it.
        (
            &["-c"],
            x(CHUNK, ""),
            [b"ab\n".to_vec(), x(CHUNK, "ab\nz")].concat(),
            [b"      2 ".to_vec(), x(CHUNK, "ab\n      1 z\n")].concat(),
        ),
        // A line that ends at the boundary, and one that ends after it.
        (
            &["-c"],
            x(CHUNK - 1, "\n"),
            x(CHUNK - 1, "\n"),
            [b"      2 ".to_vec(), x(CHUNK - 1, "\n")].concat(),
        ),
        (
            &["-c"],
            x(CHUNK, ""),
            [b"\n".to_vec(), x(CHUNK, "")].concat(),
            [b"      2 ".to_vec(), x(CHUNK, "\n")].concat(),
        ),
        // The second field, and the blanks before it.
        (
            &["-f2"],
            x(CHUNK - 2, " q"),
            b"q k\ny zzz k\n".to_vec(),
            x(CHUNK - 2, " qq k\n"),
        ),
        (
            &["-f2"],
            x(CHUNK - 1, " "),
            b" q k\ny z k\n".to_vec(),
            x(CHUNK - 1, "  q k\n"),
        ),
        // A group, and the place between two.
        (
            &["-c"],
            group(CHUNK / 2),
            b"a\na\nb\n".to_vec(),
            b"   2050 a\n      1 b\n".to_vec(),
        ),
        (
            &["-D"],
            group(CHUNK / 2),
            b"a\na\nb\n".to_vec(),
            group(CHUNK / 2 + 2),
        ),
        (
            &["-Du"],
            group(CHUNK / 2),
            b"a\na\nb\n".to_vec(),
            group(CHUNK / 2 + 1),
        ),
        (
            &["--group=both"],
            group(CHUNK / 2),
            b"a\nb\n".to_vec(),
            [b"\n".to_vec(), group(CHUNK / 2 + 1), b"\nb\n\n".to_vec()].concat(),
        ),
        (
            &["--all-repeated=separate"],
            group(CHUNK / 2),
            b"b\nb\n".to_vec(),
            [group(CHUNK / 2), b"\nb\nb\n".to_vec()].concat(),
        ),
    ];
    let mut rows = Vec::new();
    for (args, before, after, stdout) in cases {
        assert_eq!(before.len(), CHUNK);
        let input = [before, after].concat();
        rows.push(row(args, &stdout).reads(&input));
        let mut from_file = row(&[args, &["-", "o"]].concat(), b"").reads(&input);
        from_file.file = Some(("o", Some(stdout)));
        rows.push(from_file);
    }
    check_rows(
        "a_line_a_field_and_a_group_may_cross_a_chunk_boundary",
        rows,
    );
}

/// The tool's own answers where they differ from GNU's. Promise class:
/// transition sentinel. A row goes red when its divergence is closed, and is
/// then replaced by GNU's answer, which stands beside it.
#[test]
fn each_divergence_is_as_stated() {
    let help = "\
usage: uniq [OPTION]... [INPUT [OUTPUT]]
Print the first line of each group of adjacent equal lines.
INPUT is standard input and OUTPUT standard output, unless named.

  -c, --count                  print the size of the group before the line
  -d, --repeated               print only groups of two or more lines
  -u, --unique                 print only groups of one line
  -D, --all-repeated[=METHOD]  print every line of groups of two or more;
                               METHOD: none, prepend or separate
      --group[=METHOD]         print every line, with empty lines around groups;
                               METHOD: separate, prepend, append or both
  -f, --skip-fields=N          do not compare the first N fields
  -s, --skip-chars=N           do not compare the first N bytes after them
  -w, --check-chars=N          compare at most N bytes
  -i, --ignore-case            compare A to Z as a to z
  -z, --zero-terminated        end lines with NUL instead of LF
      --help                   print this text
      --version                print the tool's name
";
    let mut rows = vec![
        // GNU prints texts of its own.
        row(&["--help", "-Q"], help.as_bytes()),
        row(&["--version"], b"uniq (Ken examples)\n"),
        // GNU is ended by SIGPIPE, and prints nothing.
        row(&["f"], b"")
            .into(Output::Gone)
            .reports("write error: Broken pipe"),
    ];
    // GNU prints `Is a directory`, and creates nothing either.
    let folder = row(&["f", "new/"], b"").reports("new/: No such file or directory");
    rows.push(folder.leaves_out("new"));
    check_rows("each_divergence_is_as_stated", rows);
}

/// Runs the tool through `ken run`, in a folder that `fill` made and that has
/// `input` too, with the standard streams where the shell's `redirection` puts
/// them. `preload` is one of the host's calls, `read` or `write`, the end of the
/// name of the files that it is for, and the body that it has for them, where
/// `next` is the real one. Returns the exit code and the streams.
fn ken_run(
    args: &[&str],
    input: &[u8],
    redirection: &str,
    preload: Option<[&str; 3]>,
) -> (Option<i32>, String, String) {
    let outer = tempfile::tempdir_in("/tmp").unwrap();
    let dir = tempfile::tempdir_in(outer.path()).unwrap();
    fill(dir.path());
    let out = tempfile::tempdir_in("/tmp").unwrap();
    std::fs::write(dir.path().join("input"), input).unwrap();
    std::fs::write(out.path().join("stdout"), b"").unwrap();
    let mut command = Command::new("/bin/sh");
    command
        .args(["-c", &format!("exec \"$@\" {redirection}"), "sh"])
        .arg(env!("CARGO_BIN_EXE_ken"))
        .arg("run")
        .arg(tool())
        .arg("--")
        .args(args)
        .current_dir(dir.path())
        .env("OUT", out.path().join("stdout"))
        .env_remove("RUST_MIN_STACK")
        .env_remove("POSIXLY_CORRECT")
        .env_remove("_POSIX2_VERSION")
        .stdin(File::open(dir.path().join("input")).unwrap())
        .stderr(File::create(out.path().join("stderr")).unwrap());
    if let Some(call) = preload {
        command.env("LD_PRELOAD", preloaded(out.path(), call));
    }
    let started = Instant::now();
    let child = command.spawn().expect("spawn ken run");
    let code = exit_code(started, child);
    let read = |name: &str| std::fs::read_to_string(out.path().join(name)).unwrap();
    (code, read("stdout"), read("stderr"))
}

fn preloaded(dir: &Path, [call, end, body]: [&str; 3]) -> PathBuf {
    let buffer = match call {
        "read" => "void *buf",
        _ => "const void *buf",
    };
    // The files are read and written in order, and others are left alone.
    let source = format!(
        "#define _GNU_SOURCE\n#include <dlfcn.h>\n#include <errno.h>\n#include <stdio.h>\n\
         #include <string.h>\n#include <sys/types.h>\n#include <unistd.h>\n\
         ssize_t {call}(int fd, {buffer}, size_t count) {{\n\
         static ssize_t (*next)(int, {buffer}, size_t) = 0;\n\
         if (!next) next = dlsym(RTLD_NEXT, \"{call}\");\n\
         char name[64], path[4096], end[] = \"{end}\";\n\
         snprintf(name, sizeof name, \"/proc/self/fd/%d\", fd);\n\
         ssize_t start = readlink(name, path, sizeof path) - (ssize_t)strlen(end);\n\
         if (start < 0 || memcmp(path + start, end, strlen(end)))\n\
         return next(fd, buf, count);\n\
         off_t offset = lseek(fd, 0, SEEK_CUR);\n(void)offset;\n{body}\n}}\n"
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

/// At most 61 octets are read or written at once.
const SHORT: &str = "return next(fd, buf, count > 61 ? 61 : count);";

/// AC-2, through `ken run`. Promise class: normative compatibility vector. The
/// host gives at most 61 octets for a read, so most boundaries fall inside a
/// line. 61 is prime, so they drift across the lines. The output is GNU's.
#[test]
fn ken_run_prints_the_same_in_short_reads() {
    let long = format!("long {}\n", "0123456789".repeat(210));
    let input = format!("{long}{long}a\na\na\nb\na\nc\nc");
    let short = ["read", "/input", SHORT];
    let ran = ken_run(&["-c", "input"], input.as_bytes(), ">\"$OUT\"", Some(short));
    let expected = format!("      2 {long}      3 a\n      1 b\n      1 a\n      2 c\n");
    assert_eq!(ran, (Some(0), expected, String::new()));
}

/// APP-COREUTILS-ABSOLUTE-PATHS. Promise class: normative compatibility vector. The host
/// takes at most 61 octets of a write to OUTPUT. The output is GNU's.
#[test]
fn ken_run_prints_the_same_in_short_writes() {
    let long = format!("long {}\n", "0123456789".repeat(840));
    let input = format!("{long}{long}a\na\nb");
    let short = ["write", "/stdout", SHORT];
    let args = ["-c", "input", "/dev/stdout"];
    let ran = ken_run(&args, input.as_bytes(), ">\"$OUT\"", Some(short));
    let expected = format!("      2 {long}      2 a\n      1 b\n");
    assert_eq!(ran, (Some(0), expected, String::new()));
}

/// Promise class: normative compatibility vector. The second read of a file
/// fails. As GNU does, the tool prints the groups that had ended. It does not
/// complete the last group, but `both` still ends it with an empty line.
#[test]
fn ken_run_prints_what_had_ended_when_a_read_fails() {
    let start = "a\na\nb\n";
    let lines = (CHUNK - start.len()) / 2;
    let input = format!("{start}{}c\n", "c\n".repeat(lines));
    let failing = "if (offset > 0) { errno = EIO; return -1; }\nreturn next(fd, buf, count);";
    let failing = ["read", "/input", failing];
    let every = format!("\na\na\n\nb\n\n{}\n", "c\n".repeat(lines));
    std::thread::scope(|scope| {
        for (option, expected) in [
            ("-c", "      2 a\n      1 b\n".to_owned()),
            ("--group=both", every),
        ] {
            let input = input.as_bytes();
            scope.spawn(move || {
                let ran = ken_run(&[option, "input"], input, ">\"$OUT\"", Some(failing));
                let message = "uniq: error reading 'input': Input/output error\n";
                assert_eq!(ran, (Some(1), expected, message.into()), "{option}");
            });
        }
    });
}

/// The tool's own answers for closed standard streams, through `ken run`.
/// Promise class: transition sentinel. A run goes red when its divergence is
/// closed, and is then replaced by GNU's answer, which stands beside it.
#[test]
fn ken_run_on_closed_streams_is_as_stated() {
    std::thread::scope(|scope| {
        for (args, redirection) in [
            // GNU prints `write error: Bad file descriptor` and exits 1.
            ("input", ">&-"),
            // GNU prints `error reading '-': Bad file descriptor` and exits 1.
            ("-", "<&- >\"$OUT\""),
        ] {
            scope.spawn(move || {
                let ran = ken_run(&[args], b"a\na\n", redirection, None);
                assert_eq!(
                    ran,
                    (Some(0), String::new(), String::new()),
                    "{redirection}"
                );
            });
        }
    });
}
