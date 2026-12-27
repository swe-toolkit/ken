//! APP-COREUTILS-HEAD-DROP-IN: `examples/head/head.ken.md`, checked and run.
//!
//! The expected output, messages and exit codes are what GNU coreutils 9.7
//! `head` gave with `LC_ALL=C` for the same arguments, input and files, recorded
//! as constants. No test runs a `head` program. The tests named `*_as_stated`
//! pin the tool's own answers and say what GNU does.
//!
//! A `ken run` of this tool spends most of its time checking it. So a row test
//! checks the tool once, forks, and runs the checked program in one child for
//! each row, on the real host, with the library function behind `ken run`.
#![cfg(target_os = "linux")]

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::fs::File;
use std::io::{Seek, Write};
use std::os::fd::{AsRawFd, OwnedFd};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::{Duration, Instant};

use ken_elaborator::modules::{discover_source_path, SourcePathKind};
use ken_elaborator::{ElabEnv, ElabResult};

// Counts the memory that this process holds, so that a row can tell what its run
// held at most. Resident memory also counts what the allocator keeps for later
// use, and is too coarse for a few KiB.
struct Counting;

static HELD: AtomicUsize = AtomicUsize::new(0);
static MOST: AtomicUsize = AtomicUsize::new(0);

// SAFETY: every call goes to the system's allocator unchanged. The provided
// `alloc_zeroed` calls `alloc`.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let held = HELD.fetch_add(layout.size(), Relaxed) + layout.size();
        MOST.fetch_max(held, Relaxed);
        // SAFETY: the caller's promise about `layout` is handed on.
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, at: *mut u8, layout: Layout) {
        HELD.fetch_sub(layout.size(), Relaxed);
        // SAFETY: `at` came from this allocator, with this layout.
        unsafe { System.dealloc(at, layout) }
    }

    unsafe fn realloc(&self, at: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        HELD.fetch_sub(layout.size(), Relaxed);
        let held = HELD.fetch_add(size, Relaxed) + size;
        MOST.fetch_max(held, Relaxed);
        // SAFETY: `at` came from this allocator, with this layout, and the
        // caller's promise about `size` is handed on.
        unsafe { System.realloc(at, layout, size) }
    }
}

#[global_allocator]
static COUNTING: Counting = Counting;

// One run of `ken run`, checking included. The watchdog leaves room for a shared
// CI runner.
const RUN: Duration = Duration::from_secs(300);

// One row in a forked child, without the checking, on a few octets or on a file
// of up to 80 KiB. After a row that is killed the later ones do not run.
const ROW: Duration = Duration::from_secs(60);
const LONG_ROW: Duration = Duration::from_secs(600);

// The stack `ken run` gives its elaboration and evaluation thread
// (`CLI_ELABORATION_STACK_BYTES` in ken-cli's main.rs). Stated so that these
// rows run on what the command runs on, not on the harness's default.
const STACK: usize = 256 * 1024 * 1024;

const TRY: &str = "Try 'head --help' for more information.\n";

// What the tool asks for in one read, `chunk_capacity` in its text.
const CHUNK: usize = 4096;

fn tool() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/head/head.ken.md")
}

/// The numbers from 1 to `last`, a line each.
fn numbers(last: usize) -> Vec<u8> {
    (1..=last)
        .flat_map(|n| format!("{n}\n").into_bytes())
        .collect()
}

/// The folder of every row, besides `no`, which is never there.
fn fill(dir: &Path) {
    let files: [(&str, &[u8]); 9] = [
        ("f", &numbers(12)),
        ("g", b"a\nb\nc"),
        ("e", b""),
        ("z", b"x\0y\0z"),
        ("-x", b"d\n"),
        ("w", b"a\n"),
        ("a b", b"q\n"),
        ("n\no", b"q\n"),
        ("big", &numbers(3000)),
    ];
    for (name, contents) in files {
        std::fs::write(dir.join(name), contents).unwrap();
    }
    std::fs::set_permissions(dir.join("w"), PermissionsExt::from_mode(0)).unwrap();
    std::fs::create_dir(dir.join("d")).unwrap();
    let links = [
        ("g", "link"),
        ("loop", "loop"),
        ("none", "lost"),
        ("/dev/null", "away"),
    ];
    for (to, link) in links {
        std::os::unix::fs::symlink(to, dir.join(link)).unwrap();
    }
    let pipe = std::ffi::CString::new(dir.join("pipe").as_os_str().as_bytes()).unwrap();
    // SAFETY: `pipe` is a NUL-terminated path that outlives the call.
    assert_eq!(unsafe { libc::mkfifo(pipe.as_ptr(), 0o600) }, 0);
}

enum Stdin {
    Regular(Vec<u8>),
    /// The folder `d`.
    Folder,
    /// Each read gets one of these texts or a part of it, and then the end of the input.
    Pieces(Vec<Vec<u8>>),
    /// The same, but the input does not end: a read after the last text waits
    /// for ever.
    Endless(Vec<Vec<u8>>),
}
use Stdin::{Endless, Folder, Pieces, Regular};

#[derive(PartialEq)]
enum Stdout {
    Kept,
    /// `/dev/full`, which refuses every write.
    Full,
    /// A pipe that nobody reads.
    Gone,
}

/// One run in a folder of its own: its arguments, standard input and
/// environment, and what it must print and return.
struct Row {
    args: Vec<Vec<u8>>,
    stdin: Stdin,
    posix: bool,
    stdout_is: Stdout,
    /// A file to put into the folder.
    file: Option<(&'static str, Vec<u8>)>,
    /// The length that file then gets. No octets are written for it.
    file_length: Option<u64>,
    code: i32,
    stdout: Vec<u8>,
    stderr: String,
    /// Where to write how much memory the row takes, if that is measured.
    most: Option<PathBuf>,
    /// Where the row leaves a regular standard input.
    position: Option<u64>,
    limit: Duration,
}

/// A row that ends with exit code 0 and this output, until it is told
/// otherwise.
fn row(args: &[&str], stdout: impl AsRef<[u8]>) -> Row {
    Row {
        args: args.iter().map(|arg| arg.as_bytes().to_vec()).collect(),
        stdin: Regular(Vec::new()),
        posix: false,
        stdout_is: Stdout::Kept,
        file: None,
        file_length: None,
        code: 0,
        stdout: stdout.as_ref().to_vec(),
        stderr: String::new(),
        most: None,
        position: None,
        limit: ROW,
    }
}

/// The arguments of a table entry, which have no spaces in them.
fn words(args: &str) -> Vec<&str> {
    args.split(' ').filter(|word| !word.is_empty()).collect()
}

/// A row whose arguments have no spaces in them.
fn of(args: &str, stdout: impl AsRef<[u8]>) -> Row {
    row(&words(args), stdout)
}

impl Row {
    fn reads(mut self, stdin: Stdin) -> Row {
        self.stdin = stdin;
        self
    }

    fn with_file(mut self, name: &'static str, contents: &[u8]) -> Row {
        self.file = Some((name, contents.to_vec()));
        self
    }

    fn into_full(mut self) -> Row {
        self.stdout_is = Stdout::Full;
        self
    }

    fn posix(mut self) -> Row {
        self.posix = true;
        self
    }

    /// Exit 1 with these lines on standard error, each after `head: `.
    fn reports(mut self, lines: &[&str]) -> Row {
        self.code = 1;
        self.stderr = lines.iter().map(|line| format!("head: {line}\n")).collect();
        self
    }

    /// Exit 1 with this line and GNU's `Try` line.
    fn misuses(self, line: &str) -> Row {
        let mut row = self.reports(&[line]);
        row.stderr.push_str(TRY);
        row
    }
}

/// The octets for a message, cut short when there are many.
fn shown(octets: &[u8]) -> String {
    let start = octets[..octets.len().min(200)].escape_ascii();
    format!("{} octets \"{start}\"", octets.len())
}

/// Standard input that arrives in pieces. The next text is sent when the tool has read all
/// that is there, so no read gets octets of two texts, and a shorter read leaves the rest.
struct Feed {
    writer: File,
    texts: std::collections::VecDeque<Vec<u8>>,
    /// Whether the input ends after the last text. Without that a read then waits for ever.
    ends: bool,
}

impl Feed {
    /// A stream socket and not a pipe: its end can be sent although another child has a
    /// copy of the writer.
    fn new(texts: &[Vec<u8>], ends: bool) -> (File, Feed) {
        let (reader, writer) = std::os::unix::net::UnixStream::pair().unwrap();
        let mut feed = Feed {
            writer: File::from(OwnedFd::from(writer)),
            texts: texts.iter().cloned().collect(),
            ends,
        };
        let reader = File::from(OwnedFd::from(reader));
        feed.go_on(&reader);
        (reader, feed)
    }

    /// Sends the next text, or the end, if nothing is left to read at `reader`.
    fn go_on(&mut self, reader: &File) {
        let mut left: libc::c_int = 0;
        // SAFETY: the descriptor is open, and `left` is a valid out-pointer.
        let asked = unsafe { libc::ioctl(reader.as_raw_fd(), libc::FIONREAD, &mut left) };
        assert_eq!(asked, 0, "{}", std::io::Error::last_os_error());
        if left > 0 {
            return;
        }
        if let Some(text) = self.texts.pop_front() {
            assert!(!text.is_empty() && text.len() <= CHUNK);
            assert_eq!(self.writer.write(&text).unwrap(), text.len());
        } else if self.ends {
            // SAFETY: the descriptor is open.
            unsafe { libc::shutdown(self.writer.as_raw_fd(), libc::SHUT_WR) };
        }
    }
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
fn run_row(program: Program, row: &Row, dir: &Path, streams: [File; 3]) -> Result<i32, String> {
    let (env, results) = program;
    for (file, stream) in streams.iter().zip(0..) {
        // SAFETY: both descriptors are open, and this process is a forked
        // child whose standard streams nothing else uses.
        if unsafe { libc::dup2(file.as_raw_fd(), stream) } != stream {
            return Err(std::io::Error::last_os_error().to_string());
        }
    }
    drop(streams);
    std::env::set_current_dir(dir).map_err(|error| error.to_string())?;
    let mut environment: Vec<(Vec<u8>, Vec<u8>)> = vec![(b"LC_ALL".into(), b"C".into())];
    if row.posix {
        environment.push((b"POSIXLY_CORRECT".into(), Vec::new()));
    }
    if let Some(most) = &row.most {
        return run_measured(row, &environment, dir, most);
    }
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

/// Checks and runs the tool with the function behind `ken run` itself, and writes
/// to `most` how many octets the run held at most, beyond what the checked tool
/// takes. The function that the other rows use also keeps a record of all that
/// was read and written.
fn run_measured(
    row: &Row,
    environment: &[(Vec<u8>, Vec<u8>)],
    dir: &Path,
    most: &Path,
) -> Result<i32, String> {
    let found = discover_source_path(&tool()).expect("the tool exists");
    let source = std::fs::read_to_string(&found.canonical).expect("read the tool");
    let SourcePathKind::Isolated(root) = found.kind else {
        panic!("the tool is not a catalog package");
    };
    let checked = Cell::new(0);
    let outcome = ken_cli::run_program_with_obligations(
        &source,
        ken_cli::SourceFormat::LiterateKen,
        &root.into_iter().collect::<Vec<_>>(),
        &row.args,
        environment,
        dir.as_os_str().as_bytes(),
        &mut ken_interp::PosixHost::new(),
        |_| {
            checked.set(HELD.load(Relaxed));
            MOST.store(checked.get(), Relaxed);
        },
    )
    .map_err(|error| format!("run error: {error:?}"))?;
    let more = MOST.load(Relaxed) - checked.get();
    std::fs::write(most, more.to_string()).map_err(|error| error.to_string())?;
    let _ = std::io::stdout().flush();
    Ok(outcome.exit_status)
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
        let dir = tempfile::tempdir_in("/tmp").unwrap();
        let out = tempfile::tempdir_in("/tmp").unwrap();
        fill(dir.path());
        if let Some((name, contents)) = &row.file {
            let mut file = File::create(dir.path().join(name)).unwrap();
            file.write_all(contents).unwrap();
            if let Some(length) = row.file_length {
                file.set_len(length).unwrap();
            }
        }
        // Opening a named pipe waits for its other end, in GNU too. This is
        // both ends, and it does not wait.
        let mut both_ends = File::options();
        both_ends.read(true).write(true);
        let _pipe = both_ends.open(dir.path().join("pipe")).unwrap();
        let at = |name: &str| out.path().join(name);
        let mut feed = None;
        let stdin = match &row.stdin {
            Regular(text) => {
                std::fs::write(at("stdin"), text).unwrap();
                File::open(at("stdin")).unwrap()
            }
            Folder => File::open(dir.path().join("d")).unwrap(),
            Pieces(texts) | Endless(texts) => {
                let (reader, sender) = Feed::new(texts, matches!(row.stdin, Pieces(_)));
                feed = Some((sender, reader.try_clone().unwrap()));
                reader
            }
        };
        let stdout = match row.stdout_is {
            Stdout::Kept => File::create(at("stdout")).unwrap(),
            Stdout::Full => File::options().write(true).open("/dev/full").unwrap(),
            // The reader is dropped here.
            Stdout::Gone => File::from(OwnedFd::from(std::io::pipe().unwrap().1)),
        };
        let streams = [stdin, stdout, File::create(at("stderr")).unwrap()];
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
                run_row(program, row, dir.path(), streams)
            }));
            let (name, text) = match ran {
                Ok(Ok(code)) => ("code", code.to_string()),
                Ok(Err(error)) => ("error", error),
                Err(_) => ("error", "panic".to_owned()),
            };
            let _ = std::fs::write(at(name), text);
            // SAFETY: `_exit` ends the child at once, without unwinding.
            unsafe { libc::_exit(0) };
        }
        drop((stdout, stderr));
        let ended = wait_for(child, row.limit, || {
            if let Some((sender, reader)) = &mut feed {
                sender.go_on(reader);
            }
        });
        longest = longest.max(begun.elapsed());
        let read = |name: &str| std::fs::read(at(name)).unwrap_or_default();
        let lossy = |name: &str| String::from_utf8_lossy(&read(name)).into_owned();
        let shown_args = row.args.iter().map(|arg| arg.escape_ascii().to_string());
        let args: Vec<String> = shown_args.collect();
        if ended != Some(0) || !read("error").is_empty() {
            failures.push(format!("{args:?}: {ended:?}: {}", lossy("error")));
            if ended.is_none() {
                break;
            }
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
        if row.stdout_is == Stdout::Kept && stdout != row.stdout {
            let (seen, expected) = (shown(&stdout), shown(&row.stdout));
            wrong.push(format!("stdout {seen}\n  expected {expected}"));
        }
        if let Some(expected) = row.position {
            // The child had this file's position, not a copy of it.
            let position = (&streams[0]).stream_position().unwrap();
            if position != expected {
                wrong.push(format!("standard input at {position}, expected {expected}"));
            }
        }
        if !wrong.is_empty() {
            failures.push(format!("{args:?}\n  {}", wrong.join("\n  ")));
        }
    }
    eprintln!(
        "{name}: {} rows: {:?}, the longest {longest:?}",
        rows.len(),
        started.elapsed()
    );
    failures
}

/// The child's exit code, or None if it was killed, by this watchdog or
/// otherwise. `meanwhile` is called again and again until then.
fn wait_for(child: libc::pid_t, limit: Duration, mut meanwhile: impl FnMut()) -> Option<i32> {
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
        if started.elapsed() > limit {
            // SAFETY: the child has not been reaped, so the id is still its own.
            unsafe { libc::kill(child, libc::SIGKILL) };
        }
        meanwhile();
        std::thread::sleep(Duration::from_millis(2));
    }
}

/// AC-1. Promise class: normative compatibility vector (what GNU prints).
#[test]
fn output_matches_gnu() {
    let table: &[(&str, &str)] = &[
        ("f", "1\n2\n3\n4\n5\n6\n7\n8\n9\n10\n"),
        ("g", "a\nb\nc"),
        ("e", ""),
        (
            "f g",
            "==> f <==\n1\n2\n3\n4\n5\n6\n7\n8\n9\n10\n\n==> g <==\na\nb\nc",
        ),
        ("-n 2 f", "1\n2\n"),
        ("-n2 f", "1\n2\n"),
        ("-n 0 f", ""),
        ("-n 0 d", ""),
        ("-n 0 g e", "==> g <==\n\n==> e <==\n"),
        ("-n 0 d g", "==> d <==\n\n==> g <==\n"),
        ("-n +2 f", "1\n2\n"),
        ("-n 007 f", "1\n2\n3\n4\n5\n6\n7\n"),
        ("-n -0 g", "a\nb\nc"),
        ("-n -1 g", "a\nb\n"),
        ("-n -2 g", "a\n"),
        ("-n -3 g", ""),
        ("-n -9 g", ""),
        ("-n -10 f", "1\n2\n"),
        ("-n -1 e", ""),
        ("-n 99999999999999999999999 g", "a\nb\nc"),
        ("-n -99999999999999999999999 g", ""),
        // From 2^64 - 1 on nothing is read, so that `d` is a folder does not show.
        ("-n -18446744073709551615 d", ""),
        ("-c -18446744073709551615 d", ""),
        ("-n -16E d g", "==> d <==\n\n==> g <==\n"),
        ("-c -18446744073709551616 g d", "==> g <==\n\n==> d <==\n"),
        ("-n 1 -n 0 g", ""),
        ("-c 3 f", "1\n2"),
        ("-c3 f", "1\n2"),
        ("-c 0 f", ""),
        ("-c -0 g", "a\nb\nc"),
        ("-c -1 g", "a\nb\n"),
        ("-c -4 g", "a"),
        ("-c -5 g", ""),
        ("-c -9 g", ""),
        ("-c 1b f", "1\n2\n3\n4\n5\n6\n7\n8\n9\n10\n11\n12\n"),
        ("-c 1K g", "a\nb\nc"),
        ("-c 1kB g", "a\nb\nc"),
        ("-c 1KiB g", "a\nb\nc"),
        ("-c 1k g", "a\nb\nc"),
        ("-c 1MB g", "a\nb\nc"),
        ("-c 1M g", "a\nb\nc"),
        ("-c 1G g", "a\nb\nc"),
        ("-c 1T g", "a\nb\nc"),
        ("-c 1P g", "a\nb\nc"),
        ("-c 1E g", "a\nb\nc"),
        ("-c 1Z g", "a\nb\nc"),
        ("-c 1Y g", "a\nb\nc"),
        ("-c 1R g", "a\nb\nc"),
        ("-c 1Q g", "a\nb\nc"),
        ("-c 1m g", "a\nb\nc"),
        ("-c 1KB g", "a\nb\nc"),
        ("-c 1kD g", "a\nb\nc"),
        ("-c 1MD g", "a\nb\nc"),
        ("-c K g", "a\nb\nc"),
        ("-c -1K g", ""),
        ("-c -1Q g", ""),
        ("-n 1K g", "a\nb\nc"),
        ("-n 1b g", "a\nb\nc"),
        ("-c 2 -n 1 f", "1\n"),
        ("-n 1 -c 2 f", "1\n"),
        ("-1 f", "1\n"),
        ("-2 f", "1\n2\n"),
        ("-12 g", "a\nb\nc"),
        ("-1c f", "1"),
        ("-1l f", "1\n"),
        ("-1b g", "a\nb\nc"),
        ("-1k g", "a\nb\nc"),
        ("-1m g", "a\nb\nc"),
        ("-1cl f", "1\n"),
        ("-1lc f", "1"),
        ("-2q f g", "1\n2\na\nb\n"),
        ("-2v g", "==> g <==\na\nb\n"),
        ("-2z z", "x\0y\0"),
        ("-1kc f", "1"),
        ("-0 f", ""),
        ("-99999999999999999999999 g", "a\nb\nc"),
        ("-5 -c 2 f", "1\n"),
        ("-1vq f", "1\n"),
        ("-1qv f", "==> f <==\n1\n"),
        ("-q f g", "1\n2\n3\n4\n5\n6\n7\n8\n9\n10\na\nb\nc"),
        ("-v g", "==> g <==\na\nb\nc"),
        ("-qv g", "==> g <==\na\nb\nc"),
        ("-vq g e", "a\nb\nc"),
        ("-v e", "==> e <==\n"),
        ("-z z", "x\0y\0z"),
        ("-z -n 1 z", "x\0"),
        ("-zn 1 z", "x\0"),
        ("-qn1 z", "x\0y\0z"),
        ("-z -n -1 z", "x\0y\0"),
        ("-z -v -n 1 z", "==> z <==\nx\0"),
        ("-z -n 1 z z", "==> z <==\nx\0\n==> z <==\nx\0"),
        ("--lines=1 g", "a\n"),
        ("--lines 1 g", "a\n"),
        ("--lines=-1 g", "a\nb\n"),
        ("--bytes=2 g", "a\n"),
        ("--by 1 g", "a"),
        ("--li=1 g", "a\n"),
        ("--quiet g e", "a\nb\nc"),
        ("--silent g e", "a\nb\nc"),
        ("--verbose g", "==> g <==\na\nb\nc"),
        ("--zero-terminated z", "x\0y\0z"),
        ("--qu g", "a\nb\nc"),
        ("--s g e", "a\nb\nc"),
        ("---presume-input-pipe g", "a\nb\nc"),
        ("-- -x", "d\n"),
        ("-- g", "a\nb\nc"),
        ("g -n 1", "a\n"),
        ("-", ""),
        ("- g", "==> standard input <==\n\n==> g <==\na\nb\nc"),
        ("-- -", ""),
        ("--", ""),
        ("g g", "==> g <==\na\nb\nc\n==> g <==\na\nb\nc"),
        ("-n 1 g -v", "==> g <==\na\n"),
        ("-n 1kiB g", "a\nb\nc"),
        ("-n 1miB g", "a\nb\nc"),
        ("-n -K g", ""),
        ("-n -b g", ""),
        ("-n -0K g", "a\nb\nc"),
        ("-n -+1 g", "a\nb\n"),
        ("-v link", "==> link <==\na\nb\nc"),
    ];
    let exact: &[(&[&str], &str)] = &[
        (&["-n", " 1", "g"], "a\n"),
        (&["-n", "\t\x0b\x0c\x0d\n+1", "g"], "a\n"),
        (&["-n", "- 1", "g"], "a\nb\n"),
        (&["-n", "- +1", "g"], "a\nb\n"),
        (&["-v", "n\no"], "==> n\no <==\nq\n"),
        (&["a b", "n\no"], "==> a b <==\nq\n\n==> n\no <==\nq\n"),
    ];
    let mut rows: Vec<Row> = table.iter().map(|(args, out)| of(args, out)).collect();
    rows.extend(exact.iter().map(|(args, out)| row(args, out)));
    // The units of the old form, which a short file cannot tell apart.
    let huge = numbers(2000);
    let lines = |count| numbers(count);
    let octets = |count: usize| huge[..count].to_vec();
    for (args, out) in [
        ("-1b n", octets(512)),
        ("-1k n", octets(1024)),
        ("-3kq n", octets(3072)),
        ("-1bk n", octets(1024)),
        ("-1kb n", octets(512)),
        ("-1lb n", octets(512)),
        ("-1lk n", octets(1024)),
        ("-1cb n", octets(512)),
        ("-1mc n", octets(1)),
        ("-1bl n", lines(512)),
        ("-1kl n", lines(1024)),
        ("-c 1b n", octets(512)),
        ("-c 2K n", octets(2048)),
        ("-c 2kB n", octets(2000)),
        ("-c 1KD n", octets(1000)),
        ("-c 2kD n", octets(2000)),
        ("-n 1K n", lines(1024)),
        ("-n 1KB n", lines(1000)),
        ("-n 1KD n", lines(1000)),
        ("-n -1K n", lines(976)),
    ] {
        rows.push(of(args, out).with_file("n", &huge));
    }
    check_rows("output_matches_gnu", rows);
}

/// AC-1. Promise class: normative compatibility vector (GNU's messages and exit
/// codes, and what is printed all the same).
#[test]
fn refusals_match_gnu() {
    let table: &[(&str, &str, &[&str])] = &[
        (
            "no",
            "",
            &["cannot open 'no' for reading: No such file or directory"],
        ),
        (".", "", &["error reading '.': Is a directory"]),
        ("d", "", &["error reading 'd': Is a directory"]),
        ("w", "", &["cannot open 'w' for reading: Permission denied"]),
        (
            "g no e",
            "==> g <==\na\nb\nc\n==> e <==\n",
            &["cannot open 'no' for reading: No such file or directory"],
        ),
        (
            "no g",
            "==> g <==\na\nb\nc",
            &["cannot open 'no' for reading: No such file or directory"],
        ),
        (
            "d g",
            "==> d <==\n\n==> g <==\na\nb\nc",
            &["error reading 'd': Is a directory"],
        ),
        (
            "w g",
            "==> g <==\na\nb\nc",
            &["cannot open 'w' for reading: Permission denied"],
        ),
        (
            "-n 0 no",
            "",
            &["cannot open 'no' for reading: No such file or directory"],
        ),
        ("-n -1 d", "", &["error reading 'd': Is a directory"]),
        (
            "-n -18446744073709551614 d",
            "",
            &["error reading 'd': Is a directory"],
        ),
        (
            "-c -18446744073709551614 d g",
            "==> d <==\n\n==> g <==\n",
            &["error reading 'd': Is a directory"],
        ),
        (
            "-n 18446744073709551615 d",
            "",
            &["error reading 'd': Is a directory"],
        ),
        ("-c 16E d", "", &["error reading 'd': Is a directory"]),
        (
            "-n -16E no",
            "",
            &["cannot open 'no' for reading: No such file or directory"],
        ),
        ("-n x f", "", &["invalid number of lines: 'x'"]),
        ("-n 1x f", "", &["invalid number of lines: '1x'"]),
        ("-n -x f", "", &["invalid number of lines: 'x'"]),
        ("-n -- g", "", &["invalid number of lines: '-'"]),
        (
            "-c 0 no",
            "",
            &["cannot open 'no' for reading: No such file or directory"],
        ),
        ("-c x f", "", &["invalid number of bytes: 'x'"]),
        ("-c 1x f", "", &["invalid number of bytes: '1x'"]),
        ("-c -x f", "", &["invalid number of bytes: 'x'"]),
        ("-c 1g g", "", &["invalid number of bytes: '1g'"]),
        ("-c 1B g", "", &["invalid number of bytes: '1B'"]),
        ("-c 1c g", "", &["invalid number of bytes: '1c'"]),
        ("-c 1w g", "", &["invalid number of bytes: '1w'"]),
        ("-c 1D g", "", &["invalid number of bytes: '1D'"]),
        ("-c 1bD g", "", &["invalid number of bytes: '1bD'"]),
        ("-c 1KiD g", "", &["invalid number of bytes: '1KiD'"]),
        (
            "-- -1",
            "",
            &["cannot open '-1' for reading: No such file or directory"],
        ),
        (
            "-v no",
            "",
            &["cannot open 'no' for reading: No such file or directory"],
        ),
        (
            "-v d",
            "==> d <==\n",
            &["error reading 'd': Is a directory"],
        ),
        ("--lines= g", "", &["invalid number of lines: ''"]),
        ("--lines=x --help", "", &["invalid number of lines: 'x'"]),
        ("-c= g", "", &["invalid number of bytes: '='"]),
        (
            "g/ -n 1",
            "",
            &["cannot open 'g/' for reading: Not a directory"],
        ),
        (
            "no/x",
            "",
            &["cannot open 'no/x' for reading: No such file or directory"],
        ),
        (
            "g/x",
            "",
            &["cannot open 'g/x' for reading: Not a directory"],
        ),
        (
            "-n 1 -- g -v",
            "==> g <==\na\n",
            &["cannot open '-v' for reading: No such file or directory"],
        ),
        (
            "it's",
            "",
            &["cannot open \"it's\" for reading: No such file or directory"],
        ),
        ("-n 1iB g", "", &["invalid number of lines: '1iB'"]),
        ("-n 1Kib g", "", &["invalid number of lines: '1Kib'"]),
        ("-n 1KK g", "", &["invalid number of lines: '1KK'"]),
        ("-n 1bB g", "", &["invalid number of lines: '1bB'"]),
        ("-n 1qB g", "", &["invalid number of lines: '1qB'"]),
        ("-n 1D g", "", &["invalid number of lines: '1D'"]),
        ("-n +K g", "", &["invalid number of lines: '+K'"]),
        ("-n -", "", &["invalid number of lines: ''"]),
        ("-n +", "", &["invalid number of lines: '+'"]),
        ("-n --1 g", "", &["invalid number of lines: '-1'"]),
        ("-n +-1 g", "", &["invalid number of lines: '+-1'"]),
        ("-n BK g", "", &["invalid number of lines: 'BK'"]),
        ("-n 1b0 g", "", &["invalid number of lines: '1b0'"]),
        ("-c a'b g", "", &["invalid number of bytes: 'a\\'b'"]),
        ("-c a\\b g", "", &["invalid number of bytes: 'a\\\\b'"]),
        (
            "lost",
            "",
            &["cannot open 'lost' for reading: No such file or directory"],
        ),
        (
            "loop",
            "",
            &["cannot open 'loop' for reading: Too many levels of symbolic links"],
        ),
    ];
    let exact: &[(&[&str], &str, &[&str])] = &[
        (
            &[""],
            "",
            &["cannot open '' for reading: No such file or directory"],
        ),
        (
            &["", "g"],
            "==> g <==\na\nb\nc",
            &["cannot open '' for reading: No such file or directory"],
        ),
        (&["-n", "", "g"], "", &["invalid number of lines: ''"]),
        (&["-c", "", "g"], "", &["invalid number of bytes: ''"]),
        (&["-n", "1 ", "g"], "", &["invalid number of lines: '1 '"]),
        (&["-n", " K", "g"], "", &["invalid number of lines: ' K'"]),
        (
            &["n\nno"],
            "",
            &["cannot open 'n'$'\\n''no' for reading: No such file or directory"],
        ),
        (
            &["a c"],
            "",
            &["cannot open 'a c' for reading: No such file or directory"],
        ),
        (
            &["-n", "1\n", "g"],
            "",
            &["invalid number of lines: '1\\n'"],
        ),
        (
            &["-n", "é", "g"],
            "",
            &["invalid number of lines: '\\303\\251'"],
        ),
    ];
    let misuses = [
("-n", "option requires an argument -- 'n'"),
("-1x f", "invalid trailing option -- x"),
("-1 -2 f", "invalid trailing option -- 2"),
("-n 3 -1 f", "invalid trailing option -- 1"),
("f -1", "invalid trailing option -- 1"),
("-q -1 f", "invalid trailing option -- 1"),
("-q1 f", "invalid trailing option -- 1"),
("-1n f", "invalid trailing option -- n"),
("-1c5 f", "invalid trailing option -- 5"),
("-1-", "invalid trailing option -- -"),
("--ver g", "option '--ver' is ambiguous; possibilities: '--verbose' '--version'"),
("--ve g", "option '--ve' is ambiguous; possibilities: '--verbose' '--version'"),
("--v g", "option '--v' is ambiguous; possibilities: '--verbose' '--version'"),
("--=x", "option '--=x' is ambiguous; possibilities: '--bytes' '--lines' '---presume-input-pipe' '--quiet' '--silent' '--verbose' '--zero-terminated' '--help' '--version'"),
("--quiet=1 g", "option '--quiet' doesn't allow an argument"),
("--help=x", "option '--help' doesn't allow an argument"),
("--lines", "option '--lines' requires an argument"),
("-Q g", "invalid option -- 'Q'"),
("--zz g", "unrecognized option '--zz'"),
("-x", "invalid option -- 'x'"),
    ];
    let mut rows: Vec<Row> = Vec::new();
    rows.extend(
        table
            .iter()
            .map(|(args, out, why)| of(args, out).reports(why)),
    );
    rows.extend(
        exact
            .iter()
            .map(|(args, out, why)| row(args, out).reports(why)),
    );
    rows.extend(misuses.map(|(args, why)| of(args, "").misuses(why)));
    // With POSIXLY_CORRECT the first operand ends the options.
    let missing =
        |name: &str| format!("cannot open '{name}' for reading: No such file or directory");
    let (option, value) = (missing("-n"), missing("1"));
    rows.push(
        of("g -n 1", "==> g <==\na\nb\nc")
            .posix()
            .reports(&[&option, &value]),
    );
    rows.push(of("-2 -q f g", "1\n2\na\nb\n").posix());
    let folder = "error reading 'standard input': Is a directory";
    rows.push(of("", "").reads(Folder).reports(&[folder]));
    rows.push(of("-n 0", "").reads(Folder));
    rows.push(
        of("- g", "==> standard input <==\n\n==> g <==\na\nb\nc")
            .reads(Folder)
            .reports(&[folder]),
    );
    check_rows("refusals_match_gnu", rows);
}

/// AC-1. Promise class: normative compatibility vector (what GNU prints for a
/// regular file on standard input, and, but for the rows of
/// `each_divergence_is_as_stated`, for a pipe).
#[test]
fn standard_input_matches_gnu() {
    let table = [
        ("", "a\nb\nc"),
        ("-", "a\nb\nc"),
        ("g -", "==> g <==\na\nb\nc\n==> standard input <==\na\nb\nc"),
        (
            "- -",
            "==> standard input <==\na\nb\nc\n==> standard input <==\n",
        ),
        ("-v", "==> standard input <==\na\nb\nc"),
        ("-v -", "==> standard input <==\na\nb\nc"),
        ("-n -1", "a\nb\n"),
        ("-n -1 -", "a\nb\n"),
        ("-c -2", "a\nb"),
        ("-c 2", "a\n"),
        ("-n 1", "a\n"),
        ("-n 0", ""),
        (
            "-c 1 - - -",
            "==> standard input <==\na\n==> standard input <==\n\n\n==> standard input <==\nb",
        ),
        (
            "-n -1 - -",
            "==> standard input <==\na\nb\n\n==> standard input <==\n",
        ),
        (
            "-c -1 - -",
            "==> standard input <==\na\nb\n\n==> standard input <==\n",
        ),
        (
            "-n -2 - g -",
            "==> standard input <==\na\n\n==> g <==\na\n\n==> standard input <==\n",
        ),
        (
            "-n 0 - -",
            "==> standard input <==\n\n==> standard input <==\n",
        ),
        (
            "-n -0 - -",
            "==> standard input <==\na\nb\nc\n==> standard input <==\n",
        ),
        (
            "-n 1 - -",
            "==> standard input <==\na\n\n==> standard input <==\nb\n",
        ),
        (
            "-n 1 - g -",
            "==> standard input <==\na\n\n==> g <==\na\n\n==> standard input <==\nb\n",
        ),
    ];
    let rows = table.into_iter().flat_map(|(args, out)| {
        let whole = b"a\nb\nc".to_vec();
        let regular = of(args, out).reads(Regular(whole.clone()));
        [regular, of(args, out).reads(Pieces(vec![whole]))]
    });
    check_rows("standard_input_matches_gnu", rows.collect());
}

/// AC-2. Promise class: durable invariant.
///
/// MEASURED: the output for one input that arrives whole, one octet at a time,
/// and cut at each place, and for a file whose lines and last lines cross the
/// end of a read. CLAIMED: where a read ends changes nothing, for each of the
/// four forms. THE GAP: the theorem `reads_do_not_show` in the tool is about
/// what is chosen from each read; these rows are about the reading around it.
#[test]
fn where_a_read_ends_does_not_show() {
    const TEXT: &str = "ab\n\ncd\ne";
    let forms = [
        ("-n 2", "ab\n\n"),
        ("-n 3", "ab\n\ncd\n"),
        ("-n -1", "ab\n\ncd\n"),
        ("-n -2", "ab\n\n"),
        ("-c 4", "ab\n\n"),
        ("-c 5", "ab\n\nc"),
        ("-c -3", "ab\n\nc"),
        ("-c -5", "ab\n"),
        // A second operand goes on after the last octet that was used.
        ("-q -n 2 - -", TEXT),
        ("-q -c 3 - - -", TEXT),
    ];
    let mut rows = Vec::new();
    for (args, out) in forms {
        let single = TEXT.bytes().map(|octet| vec![octet]).collect();
        rows.push(of(args, out).reads(Pieces(single)));
        for at in 1..TEXT.len() {
            let (first, second) = TEXT.split_at(at);
            let pieces = vec![first.into(), second.into()];
            rows.push(of(args, out).reads(Pieces(pieces)));
        }
    }
    // The second line crosses the end of the first read, and so do the last two.
    let mut long = b"one\n".to_vec();
    long.resize(CHUNK + 10, b'x');
    long.extend_from_slice(b"\ntwo\nthree");
    let end = long.len();
    for (args, out) in [
        ("-n 2 l", &long[..CHUNK + 11]),
        ("-n -2 l", &long[..CHUNK + 11]),
        ("-n -3 l", &long[..4]),
        ("-n -4 l", &long[..0]),
        ("-c 4097 l", &long[..CHUNK + 1]),
        ("-c -20 l", &long[..end - 20]),
        ("-c -4100 l", &long[..end - 4100]),
    ] {
        rows.push(of(args, out).with_file("l", &long));
    }
    check_rows("where_a_read_ends_does_not_show", rows);
}

/// AC-3. Promise class: durable invariant.
///
/// MEASURED: runs whose standard input has the owed text and does not end, and
/// one on a file of 2^36 octets with the owed lines in its first read. CLAIMED:
/// no read starts after the last owed octet, and what is chosen from a read is
/// written before the next. THE GAP: only the row into `/dev/full` sees the writing,
/// because a refused write ends the run.
#[test]
fn reading_stops_when_nothing_is_owed() {
    let pieces =
        |texts: &[&str]| Endless(texts.iter().map(|text| text.as_bytes().into()).collect());
    let full = "error writing 'standard output': No space left on device";
    let mut sparse = of("-n 5 sparse", numbers(5)).with_file("sparse", &numbers(12));
    sparse.file_length = Some(1 << 36);
    let rows = vec![
        of("-n 1", "a\n").reads(pieces(&["a\nb\n"])),
        of("-n 1", "a\n").reads(pieces(&["a", "\nb"])),
        of("-c 1", "a").reads(pieces(&["a"])),
        of("-c 3", "abc").reads(pieces(&["ab", "cd"])),
        of("-zn 1", "a\n\0").reads(pieces(&["a\n", "\0"])),
        of("-n 0", "").reads(pieces(&[])),
        of("-c -0 g", "a\nb\nc").reads(pieces(&[])),
        of("-q -n 1 - -", "a\nb\n").reads(pieces(&["a\nb\n"])),
        of("-n 9", "")
            .reads(pieces(&[&"a".repeat(CHUNK)]))
            .into_full()
            .reports(&[full]),
        sparse,
    ];
    check_rows("reading_stops_when_nothing_is_owed", rows);
}

/// AC-3. Promise class: durable invariant.
///
/// MEASURED: the most memory that `-n -2` takes at a time on 24 KiB and on 80 KiB
/// of lines, as octets asked of the allocator. CLAIMED: the tool holds what may
/// still be dropped, and not the file. A run that keeps every octet takes at least
/// 56 KiB more for the longer file. The tool took 45 KiB more. THE GAP: a tool that
/// keeps less than 11 KiB of the 56 would pass.
///
/// The 45 KiB are not a rate. The reading loop, `repeat_turns`, doubles, and a level
/// that has yet to run its second half keeps the state in which it began. So the
/// loop holds one more old state from the turns 5, 21 and 85 on, in binary 101,
/// 10101 and 1010101: once each time that the file is four times as long. Both
/// sizes lie between the first two of these. What is left is about 15 KiB for each
/// further level of the loop.
#[test]
fn the_negative_forms_do_not_hold_the_file() {
    let out = tempfile::tempdir_in("/tmp").unwrap();
    let line = b"a line of thirty-two octets, ok\n";
    let sizes = [24, 80];
    let at = |kib: usize| out.path().join(kib.to_string());
    let rows = sizes.map(|kib| {
        let whole = line.repeat(kib * 1024 / line.len());
        let kept = &whole[..whole.len() - 2 * line.len()];
        let mut long = of("-n -2 t", kept).with_file("t", &whole);
        long.limit = LONG_ROW;
        long.most = Some(at(kib));
        long
    });
    check_rows("the_negative_forms_do_not_hold_the_file", rows.into());
    let most = sizes.map(|kib| std::fs::read_to_string(at(kib)).unwrap());
    let most = most.map(|octets| octets.parse::<usize>().unwrap());
    eprintln!("peaks: {most:?}");
    let longer_by = (sizes[1] - sizes[0]) * 1024;
    assert!(most[1] < most[0] + longer_by, "{most:?}");
}

/// AC-1. Promise class: normative compatibility vector (what GNU says when
/// standard output refuses every write).
#[test]
fn failed_writes_match_gnu() {
    let at_end = "write error: No space left on device";
    let at_once = "error writing 'standard output': No space left on device";
    let folder = "error reading 'd': Is a directory";
    let missing = "cannot open 'no' for reading: No such file or directory";
    let table: &[(&str, &[&str])] = &[
        ("f f", &[at_end]),
        ("-v e", &[at_end]),
        ("--help", &[at_end]),
        ("--version", &[at_end]),
        ("-n -1 f no", &[missing, "write error"]),
        ("f no", &[missing, "write error"]),
        ("no g", &[missing, at_end]),
        ("g no g", &[missing, at_end]),
        ("g d", &[folder, "write error"]),
        ("d g", &[folder, at_end]),
        ("-v d", &[folder, "write error"]),
        ("d", &[folder]),
        ("big -n 1000", &[at_end]),
        ("big -n 2000", &[at_once]),
        ("-n -1 big", &[at_once]),
        ("-n 1500 big no", &[at_once]),
        ("no big -n 1500", &[missing, at_once]),
        ("-c 4095 big", &[at_end]),
        ("-c 4096 big", &[at_once]),
        // The header has 12 octets.
        ("-v -c 4083 big", &[at_end]),
        ("-v -c 4085 big", &[at_once]),
        ("-q -c 4000 big f no", &[missing, "write error"]),
        ("-q -c 4000 big no big", &[missing, at_end]),
        ("-q -c 4000 big big", &[at_once]),
    ];
    let mut rows: Vec<Row> = Vec::new();
    rows.extend(
        table
            .iter()
            .map(|(args, why)| of(args, "").into_full().reports(why)),
    );
    rows.push(of("-n 0 f", "").into_full());
    check_rows("failed_writes_match_gnu", rows);
}

const HELP: &str = "\
usage: head [OPTION]... [FILE]...\n\
Write the first 10 lines of each FILE, or of standard input for - or no FILE.\n\
With more than one FILE, a header with its name comes before each.\n\
\n\
\x20 -n, --lines=[-]N       write the first N lines; with -, all but the last N\n\
\x20 -c, --bytes=[-]N       write the first N bytes; with -, all but the last N\n\
\x20 -q, --quiet, --silent  write no headers\n\
\x20 -v, --verbose          always write headers\n\
\x20 -z, --zero-terminated  lines end in NUL, not in a newline\n\
\x20     --help             print this text\n\
\x20     --version          print the tool's name\n\
\n\
N may end in b (512), K (1024), KB (1000), M, MB, and so on for G T P E Z Y R Q.\n\
";

/// Promise class: normative compatibility vector.
///
/// MEASURED: where `-c` leaves a file that is its standard input, which the next command
/// shares, and what is written. CLAIMED: `-c N` takes no octet that it does not write, as
/// GNU 9.7. THE GAP: `-n` and `-c -N` leave the file elsewhere, and have their rows among the
/// divergences.
#[test]
fn a_number_of_octets_leaves_the_rest_of_the_input() {
    let text = numbers(3000);
    let cases = [
        ("-c 7", 7),
        ("-c 0", 0),
        ("-c 4096", 4096),
        ("-c 4097", 4097),
        ("-c 5000", 5000),
        ("-c 1M", text.len()),
    ];
    let row = |args: &str, written: &[u8], position: usize| {
        let written = std::str::from_utf8(written).unwrap();
        let mut row = of(args, written).reads(Regular(text.clone()));
        row.position = Some(position as u64);
        row
    };
    let mut rows: Vec<Row> = cases
        .iter()
        .map(|(args, count)| row(args, &text[..*count], *count))
        .collect();
    rows.push(row("-q -c 7 - -", &text[..14], 14));
    check_rows("a_number_of_octets_leaves_the_rest_of_the_input", rows);
}

/// Promise class: transition sentinel for the divergences in the tool's text.
/// Each row says what GNU does. A row retires when the host gains what it
/// lacks here.
#[test]
fn each_divergence_is_as_stated() {
    let denied = |name: &str| format!("cannot open '{name}' for reading: Capability denied");
    let refused = |name: &str| of(name, "").reports(&[&denied(name)]);
    let whole = |args: &str, out: &str| of(args, out).reads(Pieces(vec![b"a\nb\nc".to_vec()]));
    let mut left = of("-n 1", "1\n").reads(Regular(numbers(3000)));
    // GNU leaves it at 2, after the line. This position is a compatibility vector (Linux):
    // the tool asks for 4096 octets, and the language allows a read to give fewer. It holds
    // because all of the file is there before the tool starts.
    left.position = Some(4096);
    let text = numbers(3000);
    let written = std::str::from_utf8(&text[..text.len() - 7]).unwrap();
    let mut all_but = of("-c -7", written).reads(Regular(text.clone()));
    // GNU leaves it after what it has written, 7 octets before the end.
    all_but.position = Some(text.len() as u64);
    let rows = vec![
        // GNU prints its own texts.
        of("--version", "head (Ken examples)\n"),
        of("--help", HELP),
        of("--vers", "head (Ken examples)\n"),
        // GNU opens them.
        refused("/dev/null"),
        refused("/proc/version"),
        refused("../x"),
        refused("away"),
        // GNU reads a named pipe.
        of("pipe", "").reports(&["error reading 'pipe': Illegal seek"]),
        left,
        all_but,
        // GNU drops what it read from a pipe after the last owed line, here
        // `b`, so its second header has nothing under it.
        whole(
            "-n 1 - -",
            "==> standard input <==\na\n\n==> standard input <==\nb\n",
        ),
        // GNU reports the loss at the end: 12 octets of header and 4084 fill its
        // buffer and do not overflow it.
        of("-v -c 4084 big", "")
            .into_full()
            .reports(&["error writing 'standard output': No space left on device"]),
    ];
    check_rows("each_divergence_is_as_stated", rows);
}

/// Runs the tool through `ken run`, in a folder that `fill` made, with the
/// standard streams where the shell's `redirection` puts them.
fn ken_run(args: &str, redirection: &str) -> (Option<i32>, String, String) {
    let dir = tempfile::tempdir_in("/tmp").unwrap();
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
    let started = Instant::now();
    let mut child = command.spawn().expect("spawn ken run");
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
    eprintln!("ken run: {:?} (watchdog {RUN:?})", started.elapsed());
    let read = |name: &str| std::fs::read_to_string(out.path().join(name)).unwrap();
    (status.code(), read("stdout"), read("stderr"))
}

/// AC-1. Promise class: normative compatibility vector. The tool as the command
/// runs it: a file, a message and the exit code.
#[test]
fn ken_run_prints_and_reports() {
    let (code, stdout, stderr) = ken_run("-n -1 g no", "");
    assert_eq!(code, Some(1));
    assert_eq!(stdout, "==> g <==\na\nb\n");
    let missing = "head: cannot open 'no' for reading: No such file or directory\n";
    assert_eq!(stderr, missing);
}

/// Promise class: transition sentinel for the stated divergences of the standard
/// streams. GNU ends by SIGPIPE when the reader has gone, and prints
/// `Bad file descriptor` for a closed stream. A row retires when `ken` leaves
/// SIGPIPE alone or the host reports a closed stream.
#[test]
fn closed_streams_end_as_stated() {
    let quiet = (Some(0), String::new(), String::new());
    std::thread::scope(|scope| {
        let input = scope.spawn(|| ken_run("-", "<&-"));
        let output = ken_run("g", ">&-");
        assert_eq!(input.join().unwrap(), quiet, "closed standard input");
        assert_eq!(output, quiet, "closed standard output");
    });
    let mut gone = of("f no", "").reports(&[]);
    gone.stdout_is = Stdout::Gone;
    check_rows("closed_streams_end_as_stated", vec![gone]);
}
