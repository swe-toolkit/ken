//! APP-COREUTILS-TR-DROP-IN: `examples/tr/tr.ken.md`, checked and run.
//!
//! `fixtures/coreutils_tr/gnu.txt` has inputs, arguments and what GNU coreutils 9.7 `tr` gave
//! for them with `LC_ALL=C`. No test runs a `tr` program. The tests named `*_as_stated` pin
//! the tool's own answers and say what GNU does.
//!
//! A `ken run` of this tool spends most of its time checking it. So a row test checks the
//! tool once, forks, and runs the checked program in one child for each row, on the real
//! host, with the library function behind `ken run`.
#![cfg(target_os = "linux")]

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::fs::File;
use std::io::Write;
use std::os::fd::{AsRawFd, OwnedFd};
use std::os::unix::ffi::OsStrExt;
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

// One run of `ken run`, checking included. The watchdog leaves room for a shared CI runner.
const RUN: Duration = Duration::from_secs(300);

// One row in a forked child, without the checking. After a row that is killed the later ones
// do not run.
const ROW: Duration = Duration::from_secs(240);
const LONG_ROW: Duration = Duration::from_secs(300);

// The stack `ken run` gives its elaboration and evaluation thread
// (`CLI_ELABORATION_STACK_BYTES` in ken-cli's main.rs). Stated so that these rows run on what
// the command runs on, not on the harness's default.
const STACK: usize = 256 * 1024 * 1024;

// What the tool asks for in one read, `readStdinChunk`'s in the catalog.
const CHUNK: usize = 4096;

const FIXTURE: &str = include_str!("fixtures/coreutils_tr/gnu.txt");

fn tool() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/tr/tr.ken.md")
}

/// Undoes the escapes of the fixture: `\\`, `\n`, `\t`, `\s` for a space, `\x..`.
fn unescaped(text: &str) -> Vec<u8> {
    let mut octets = Vec::new();
    let mut rest = text.bytes();
    while let Some(octet) = rest.next() {
        if octet != b'\\' {
            octets.push(octet);
            continue;
        }
        octets.push(match rest.next().expect("an escape") {
            b'n' => b'\n',
            b't' => b'\t',
            b's' => b' ',
            b'\\' => b'\\',
            b'x' => {
                let digits = [rest.next().unwrap(), rest.next().unwrap()];
                u8::from_str_radix(std::str::from_utf8(&digits).unwrap(), 16).unwrap()
            }
            other => panic!("escape {other}"),
        });
    }
    octets
}

/// An input of the fixture, by its name.
fn input(name: &str) -> Vec<u8> {
    let text = FIXTURE.lines().find_map(|line| {
        let (held, text) = line.strip_prefix("input ")?.split_once(' ')?;
        (held == name).then_some(text)
    });
    unescaped(text.unwrap_or_else(|| panic!("no input {name}")))
}

enum Stdin {
    Regular(Vec<u8>),
    /// A folder, which cannot be read.
    Folder,
    /// Each read gets one of these texts or a part of it. A text is sent when all before it
    /// has been read and standard output has had so many octets.
    Pieces(Vec<(Vec<u8>, usize)>),
    /// The read after this text fails with ECONNRESET.
    Reset(Vec<u8>),
}
use Stdin::{Folder, Pieces, Regular, Reset};

#[derive(Clone, Copy, PartialEq)]
enum Stdout {
    Kept,
    /// `/dev/full`, which refuses every write.
    Full,
    /// A pipe that nobody reads.
    Gone,
}

/// One run in a folder of its own, and what it must print and return.
struct Row {
    group: &'static str,
    args: Vec<Vec<u8>>,
    stdin: Stdin,
    posix: bool,
    stdout_is: Stdout,
    output: Vec<u8>,
    errors: Vec<u8>,
    exit: i32,
    /// Where to write how much memory the row takes, if that is measured.
    most: Option<PathBuf>,
    limit: Duration,
}

/// A row that ends with exit code 0 and prints nothing, until it is told otherwise. There is
/// one space between two arguments.
fn row(args: &str) -> Row {
    let args = args.split(' ').filter(|arg| !arg.is_empty());
    let octets = |arg: &str| match arg {
        "\"\"" => Vec::new(),
        _ => unescaped(arg),
    };
    Row {
        group: "",
        args: args.map(octets).collect(),
        stdin: Regular(Vec::new()),
        posix: false,
        stdout_is: Stdout::Kept,
        output: Vec::new(),
        errors: Vec::new(),
        exit: 0,
        most: None,
        limit: ROW,
    }
}

impl Row {
    fn reads(mut self, stdin: Stdin) -> Row {
        self.stdin = stdin;
        self
    }

    fn prints(mut self, output: impl AsRef<[u8]>) -> Row {
        self.output = output.as_ref().to_vec();
        self
    }

    /// Exit 1 with this line on standard error, after `tr: `.
    fn reports(mut self, line: &str) -> Row {
        self.errors = format!("tr: {line}\n").into_bytes();
        self.exit = 1;
        self
    }
}

/// The rows of the fixture, in order. The head of the fixture says what stands below a line
/// `$ ARGUMENTS`.
fn gnu_rows() -> Vec<Row> {
    let mut rows: Vec<Row> = Vec::new();
    let mut group = "";
    let usual = input("t");
    for line in FIXTURE.lines() {
        let (mark, text) = line.split_once(' ').unwrap_or((line, ""));
        match mark {
            "#" | "input" => continue,
            "==" => {
                group = text;
                continue;
            }
            "$" => {
                let usual = Regular(usual.clone());
                rows.push(Row { group, ..row(text) }.reads(usual));
                continue;
            }
            _ => {}
        }
        let row = rows.last_mut().expect("a row before its lines");
        match mark {
            "from" if text == "d" => row.stdin = Folder,
            "from" => row.stdin = Regular(input(text)),
            "posix" => row.posix = true,
            "full" => row.stdout_is = Stdout::Full,
            "out" => row.output = unescaped(text),
            "!" => row.errors.extend([&unescaped(text)[..], b"\n"].concat()),
            "exit" => row.exit = text.parse().unwrap(),
            other => panic!("mark {other}"),
        }
    }
    rows
}

/// The rows of a group of the fixture.
fn rows_of(group: &str) -> Vec<Row> {
    let rows = gnu_rows().into_iter();
    let rows: Vec<Row> = rows.filter(|row| row.group == group).collect();
    assert!(!rows.is_empty(), "no {group}");
    rows
}

/// The most memory that a run of the tool takes on so many KiB of short lines.
fn most_memory(args: &str, kib: usize, line: &str, becomes: &str) -> usize {
    let out = tempfile::tempdir_in("/tmp").unwrap();
    let most = out.path().join("most");
    let lines = kib * 1024 / line.len();
    let mut long = row(args)
        .prints(becomes.repeat(lines))
        .reads(Regular(line.repeat(lines).into_bytes()));
    long.most = Some(most.clone());
    long.limit = LONG_ROW;
    check_rows("most_memory", vec![long]);
    std::fs::read_to_string(most).unwrap().parse().unwrap()
}

/// Compares the rows of these groups with what GNU gave.
fn check_groups(name: &'static str, groups: &[&str]) {
    check_rows(
        name,
        groups.iter().flat_map(|group| rows_of(group)).collect(),
    );
}

/// As `check_groups`, for one of `parts` parts of the rows, counted from 0. A complement has
/// up to 256 octets, and the tool takes some seconds to make its table. So a test of all such
/// rows would take too long.
fn check_part(name: &'static str, groups: &[&str], part: usize, parts: usize) {
    let rows = groups.iter().flat_map(|group| rows_of(group));
    check_rows(name, rows.skip(part).step_by(parts).collect());
}

/// The octets for a message, cut short when there are many.
fn shown(octets: &[u8]) -> String {
    let start = octets[..octets.len().min(200)].escape_ascii();
    format!("{} octets \"{start}\"", octets.len())
}

/// A stream that has this text and then fails: its other end was closed with an octet that
/// it had not read.
fn reset_after(text: &[u8]) -> File {
    let (mut reader, mut writer) = std::os::unix::net::UnixStream::pair().unwrap();
    writer.write_all(text).unwrap();
    reader.write_all(b"x").unwrap();
    drop(writer);
    File::from(OwnedFd::from(reader))
}

/// Standard input that arrives in pieces.
struct Feed {
    writer: File,
    reader: File,
    /// Each text, and how many octets of output come before it.
    texts: std::collections::VecDeque<(Vec<u8>, usize)>,
}

impl Feed {
    /// A stream socket and not a pipe: its end can be sent although another child has a copy
    /// of the writer.
    fn new(texts: &[(Vec<u8>, usize)]) -> Feed {
        let (reader, writer) = std::os::unix::net::UnixStream::pair().unwrap();
        Feed {
            writer: File::from(OwnedFd::from(writer)),
            reader: File::from(OwnedFd::from(reader)),
            texts: texts.iter().cloned().collect(),
        }
    }

    /// Sends the next text, or after the last one the end of the input, if nothing is left to
    /// read and enough was printed. So no read gets octets of two texts.
    fn go_on(&mut self, printed: usize) {
        let mut left: libc::c_int = 0;
        // SAFETY: the descriptor is open, and `left` is a valid out-pointer.
        let asked = unsafe { libc::ioctl(self.reader.as_raw_fd(), libc::FIONREAD, &mut left) };
        assert_eq!(asked, 0, "{}", std::io::Error::last_os_error());
        if left > 0 {
            return;
        }
        match self.texts.front() {
            Some((_, before)) if printed < *before => {}
            Some((text, _)) => {
                assert!(!text.is_empty() && text.len() <= CHUNK);
                assert_eq!(self.writer.write(text).unwrap(), text.len());
                self.texts.pop_front();
            }
            // SAFETY: the descriptor is open.
            None => unsafe {
                libc::shutdown(self.writer.as_raw_fd(), libc::SHUT_WR);
            },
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

/// Runs `main` of the checked program for `row` in this forked child, whose standard streams
/// and working directory it replaces.
fn run_row(program: Program, row: &Row, dir: &Path, streams: [File; 3]) -> Result<i32, String> {
    let (env, results) = program;
    for (file, stream) in streams.iter().zip(0..) {
        // SAFETY: both descriptors are open, and this process is a forked child whose
        // standard streams nothing else uses.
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

/// Checks the tool once, runs every row in its own child process, and fails with all the
/// rows that differ.
fn check_rows(name: &'static str, rows: Vec<Row>) {
    let worker = std::thread::Builder::new()
        .stack_size(STACK)
        .spawn(move || differing_rows(name, &rows))
        .unwrap();
    let failures = worker.join().expect("the row runner finished");
    assert!(
        failures.is_empty(),
        "\n{} rows differ\n{}",
        failures.len(),
        failures.join("\n")
    );
}

fn differing_rows(name: &str, rows: &[Row]) -> Vec<String> {
    let started = Instant::now();
    let program = checked_tool();
    eprintln!("{name}: checked: {:?}", started.elapsed());
    let dir = tempfile::tempdir_in("/tmp").unwrap();
    let mut failures = Vec::new();
    let mut longest = Duration::ZERO;
    for row in rows {
        let begun = Instant::now();
        let out = tempfile::tempdir_in("/tmp").unwrap();
        let at = |name: &str| out.path().join(name);
        let mut feed = None;
        let stdin = match &row.stdin {
            Regular(text) => {
                std::fs::write(at("stdin"), text).unwrap();
                File::open(at("stdin")).unwrap()
            }
            Folder => File::open(dir.path()).unwrap(),
            Reset(text) => reset_after(text),
            Pieces(texts) => {
                let texts = feed.insert(Feed::new(texts));
                texts.reader.try_clone().unwrap()
            }
        };
        let stdout = match row.stdout_is {
            Stdout::Kept => File::create(at("stdout")).unwrap(),
            Stdout::Full => File::options().write(true).open("/dev/full").unwrap(),
            // The reader is dropped here.
            Stdout::Gone => File::from(OwnedFd::from(std::io::pipe().unwrap().1)),
        };
        let streams = [stdin, stdout, File::create(at("stderr")).unwrap()];
        // The child writes through its copy of this process's standard streams. Holding both
        // locks across the fork, with nothing buffered, means that no other thread holds one
        // in the child, which has only this thread and may take them again.
        let mut stdout = std::io::stdout().lock();
        let stderr = std::io::stderr().lock();
        stdout.flush().unwrap();
        // SAFETY: the child runs only the interpreter, which starts no thread and takes no
        // lock of the harness's but the two held here. It leaves through `_exit`, so it never
        // returns into the harness. glibc keeps the allocator usable in a forked child.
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
        drop((stdout, stderr, streams));
        let ended = wait_for(child, row.limit, || {
            if let Some(feed) = &mut feed {
                feed.go_on(std::fs::metadata(at("stdout")).map_or(0, |kept| kept.len() as usize));
            }
        });
        longest = longest.max(begun.elapsed());
        let read = |name: &str| std::fs::read(at(name)).unwrap_or_default();
        let shown_args = row.args.iter().map(|arg| arg.escape_ascii().to_string());
        let args: Vec<String> = shown_args.collect();
        let (error, code) = (read("error"), read("code"));
        if ended != Some(0) || !error.is_empty() {
            let error = String::from_utf8_lossy(&error);
            failures.push(format!("{args:?}: {ended:?}: {error}"));
            if ended.is_none() {
                break;
            }
            continue;
        }
        let (output, errors) = (read("stdout"), read("stderr"));
        if code == row.exit.to_string().as_bytes()
            && errors == row.errors
            && (row.stdout_is != Stdout::Kept || output == row.output)
        {
            continue;
        }
        failures.push(format!(
            "[{}] {args:?}\n  gave     exit {}, {}, stderr {}\n  expected exit {}, {}, stderr {}",
            row.group,
            String::from_utf8_lossy(&code),
            shown(&output),
            shown(&errors),
            row.exit,
            shown(&row.output),
            shown(&row.errors),
        ));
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
fn translations_match_gnu() {
    check_groups("translations_match_gnu", &["translate", "truncate"]);
}

/// AC-1. Promise class: normative compatibility vector. `[:lower:]` beside `[:upper:]` or
/// beside itself, and `[=c=]`.
#[test]
fn cases_and_equivalences_match_gnu() {
    check_groups(
        "cases_and_equivalences_match_gnu",
        &["case classes", "equivalence"],
    );
}

/// AC-1. Promise class: normative compatibility vector.
#[test]
fn first_deletions_and_squeezes_match_gnu() {
    check_part(
        "first_deletions_and_squeezes_match_gnu",
        &["delete", "squeeze", "delete and squeeze"],
        0,
        2,
    );
}

/// AC-1. Promise class: normative compatibility vector. More of the rows of
/// `first_deletions_and_squeezes_match_gnu`.
#[test]
fn second_deletions_and_squeezes_match_gnu() {
    check_part(
        "second_deletions_and_squeezes_match_gnu",
        &["delete", "squeeze", "delete and squeeze"],
        1,
        2,
    );
}

/// AC-1. Promise class: normative compatibility vector. Where a class, a repeat or a range begins
/// and ends when their signs stand close together, and the messages about them.
#[test]
fn forms_match_gnu() {
    check_groups("forms_match_gnu", &["forms"]);
}

/// AC-1. Promise class: normative compatibility vector. What `-c` takes, and in which order.
#[test]
fn first_complements_match_gnu() {
    check_part("first_complements_match_gnu", &["complement"], 0, 3);
}

/// AC-1. Promise class: normative compatibility vector. More of the rows of
/// `first_complements_match_gnu`.
#[test]
fn second_complements_match_gnu() {
    check_part("second_complements_match_gnu", &["complement"], 1, 3);
}

/// AC-1. Promise class: normative compatibility vector. More of the rows of
/// `first_complements_match_gnu`.
#[test]
fn third_complements_match_gnu() {
    check_part("third_complements_match_gnu", &["complement"], 2, 3);
}

/// AC-1. Promise class: normative compatibility vector. With `-c` and a class in SET1, SET2 must
/// give one octet for all.
#[test]
fn first_complements_of_classes_match_gnu() {
    check_part(
        "first_complements_of_classes_match_gnu",
        &["complement of a class"],
        0,
        2,
    );
}

/// AC-1. Promise class: normative compatibility vector. More of the rows of
/// `first_complements_of_classes_match_gnu`.
#[test]
fn second_complements_of_classes_match_gnu() {
    check_part(
        "second_complements_of_classes_match_gnu",
        &["complement of a class"],
        1,
        2,
    );
}

/// AC-1. Promise class: normative compatibility vector. Each class, alone and complemented, on
/// all the octets.
#[test]
fn first_each_class_matches_gnu() {
    check_part("first_each_class_matches_gnu", &["each class"], 0, 2);
}

/// AC-1. Promise class: normative compatibility vector. More of the rows of
/// `first_each_class_matches_gnu`.
#[test]
fn second_each_class_matches_gnu() {
    check_part("second_each_class_matches_gnu", &["each class"], 1, 2);
}

/// AC-1. Promise class: normative compatibility vector. Where a class may stand.
#[test]
fn places_of_classes_match_gnu() {
    check_groups("places_of_classes_match_gnu", &["classes"]);
}

/// AC-1. Promise class: normative compatibility vector. `[c*n]` with its counts, up to the
/// largest.
#[test]
fn repeats_match_gnu() {
    check_groups("repeats_match_gnu", &["repeats"]);
}

/// AC-1. Promise class: normative compatibility vector. Escapes, and the warnings about them.
#[test]
fn escapes_match_gnu() {
    check_groups("escapes_match_gnu", &["escapes"]);
}

/// AC-1. Promise class: normative compatibility vector. Options and operands.
#[test]
fn usage_matches_gnu() {
    check_groups("usage_matches_gnu", &["usage"]);
}

/// AC-1. Promise class: normative compatibility vector. Empty input, a folder as standard
/// input, all the octets, and what POSIXLY_CORRECT does not change.
#[test]
fn streams_match_gnu() {
    check_groups("streams_match_gnu", &["input", "POSIXLY_CORRECT"]);
}

/// The same input in one piece for each octet, and in two pieces for each place in it.
fn splits(text: &[u8]) -> Vec<Stdin> {
    let single = text.iter().map(|octet| (vec![*octet], 0)).collect();
    let pair = |at: usize| Pieces(vec![(text[..at].into(), 0), (text[at..].into(), 0)]);
    let mut all = vec![Pieces(single)];
    all.extend((1..text.len()).map(pair));
    all
}

/// AC-2. Promise class: durable invariant.
///
/// MEASURED: the output for one input that arrives one octet at a time and cut at each place.
/// CLAIMED: where a read ends changes nothing, for squeezing alone, after a translation and
/// after a deletion. THE GAP: the theorem `reads_do_not_show` in the tool is about what each
/// read is rewritten to; these rows are about the reading around it.
#[test]
fn a_run_that_two_reads_split_is_squeezed_once() {
    // What GNU printed for this input in one piece.
    const TEXT: &[u8] = b"aabb-b  bba";
    let forms = [
        ("-s ab", "ab-b  ba"),
        ("-s ab xx", "x-x  x"),
        ("-ds - b", "aab  ba"),
        ("-s ab [x*]", "x-x  x"),
    ];
    let mut rows = Vec::new();
    for (args, output) in forms {
        for stdin in splits(TEXT) {
            rows.push(row(args).prints(output).reads(stdin));
        }
    }
    // The table for a complement takes long to make, so this form has one row.
    let single = splits(TEXT).swap_remove(0);
    rows.push(row("-cs ab _").prints("aabb_b_bba").reads(single));
    check_rows("a_run_that_two_reads_split_is_squeezed_once", rows);
}

/// AC-2. Promise class: durable invariant.
///
/// MEASURED: runs whose next piece of standard input is sent only when standard output has
/// what the earlier ones give. CLAIMED: the tool answers for what it has read before it asks
/// for more, also within a line. THE GAP: a tool that waited for more would not end, and the
/// watchdog would stop it.
#[test]
fn each_read_is_answered_while_the_input_is_open() {
    let pieces = |texts: &[(&str, usize)]| {
        let texts = texts
            .iter()
            .map(|(text, printed)| (text.as_bytes().to_vec(), *printed));
        Pieces(texts.collect())
    };
    let rows = vec![
        row("a-z A-Z")
            .prints("AB\nCD\n")
            .reads(pieces(&[("ab\n", 0), ("cd\n", 3)])),
        row("a b")
            .prints("bcb")
            .reads(pieces(&[("a", 0), ("c", 1), ("a", 2)])),
        row("-s a")
            .prints("ab")
            .reads(pieces(&[("aa", 0), ("ab", 1)])),
        row("-d a")
            .prints("bb")
            .reads(pieces(&[("ab", 0), ("ab", 1)])),
    ];
    check_rows("each_read_is_answered_while_the_input_is_open", rows);
}

/// Promise class: normative compatibility vector. A read that fails after some octets: they
/// are written, and GNU has the same message. If they are lost, a second message says so.
#[test]
fn a_read_that_fails_is_reported_after_what_was_read() {
    let failing = row("a b")
        .reports("read error: Connection reset by peer")
        .prints("bc")
        .reads(Reset(b"ac".to_vec()));
    let mut full = row("a b")
        .reports("read error: Connection reset by peer")
        .reads(Reset(b"ac".to_vec()));
    full.stdout_is = Stdout::Full;
    full.errors.extend_from_slice(b"tr: write error\n");
    check_rows(
        "a_read_that_fails_is_reported_after_what_was_read",
        vec![failing, full],
    );
}

/// AC-2. Promise class: durable invariant.
///
/// MEASURED: a run on 80 KiB takes less memory beyond one on 24 KiB than the 56 KiB of input
/// that are added, as octets asked of the allocator beyond what the checked tool takes.
/// CLAIMED: the tool does not keep what it has read. THE GAP: memory does grow a little. The
/// reading loop, `repeat_turns`, doubles, and a level that has yet to run its second half
/// keeps the state in which it began, so the growth is with the logarithm of the number of
/// reads. A tool that kept a small part of its input would pass.
#[test]
fn memory_grows_by_less_than_the_input() {
    let sizes = [24, 80];
    let peaks = std::thread::scope(|scope| {
        let measured = sizes.map(|kib| {
            scope
                .spawn(move || most_memory("-s ab xy", kib, "aabbcdefghijklm\n", "xycdefghijklm\n"))
        });
        measured.map(|peak| peak.join().unwrap())
    });
    eprintln!("peaks: {peaks:?}");
    assert!(
        peaks[1] < peaks[0] + (sizes[1] - sizes[0]) * 1024,
        "{peaks:?}"
    );
}

const HELP: &str = "\
usage: tr [OPTION]... SET1 [SET2]\n\
Copy standard input to standard output, with each byte of SET1 replaced by\n\
the byte at the same place in SET2, deleted or squeezed.\n\
\n\
\x20 -c, -C, --complement   take the bytes that are not in SET1\n\
\x20 -d, --delete           delete the bytes of SET1\n\
\x20 -s, --squeeze-repeats  write a run of one byte of the last set once\n\
\x20 -t, --truncate-set1    cut SET1 to the length of SET2\n\
\x20     --help             print this text\n\
\x20     --version          print the tool's name\n\
\n\
A set is bytes, with these forms:\n\
\x20 \\NNN \\\\ \\a \\b \\f \\n \\r \\t \\v  one byte\n\
\x20 A-Z                             the bytes from A through Z\n\
\x20 [A*N], [A*]                     in SET2, A N times, or as often as needed\n\
\x20 [:alnum:] and the like          the bytes of a class\n\
\x20 [=A=]                           A\n\
";

/// Promise class: transition sentinel for the divergences in the tool's text. Each row says
/// what GNU does. A row retires when the host gains what it lacks here.
#[test]
fn each_divergence_is_as_stated() {
    let mut gone = row("a b").reads(Regular(b"a".to_vec()));
    gone.stdout_is = Stdout::Gone;
    gone.exit = 1;
    let rows = vec![
        // GNU prints its own texts.
        row("--version").prints("tr (Ken examples)\n"),
        row("--vers -x").prints("tr (Ken examples)\n"),
        row("--help").prints(HELP),
        row("-d --he -x").prints(HELP),
        // GNU is ended by SIGPIPE.
        gone,
    ];
    check_rows("each_divergence_is_as_stated", rows);
}

/// Runs the tool through `ken run`, with the standard streams where the shell's
/// `redirection` puts them.
fn ken_run(args: &str, redirection: &str) -> (Option<i32>, String, String) {
    let dir = tempfile::tempdir_in("/tmp").unwrap();
    std::fs::write(dir.path().join("f"), "Hello, World\n").unwrap();
    let out = tempfile::tempdir_in("/tmp").unwrap();
    let output = |name: &str| File::create(out.path().join(name)).unwrap();
    let mut command = Command::new("/bin/sh");
    command
        .args(["-c", &format!("exec \"$@\" {redirection}"), "sh"])
        .arg(env!("CARGO_BIN_EXE_ken"))
        .arg("run")
        .arg(tool())
        .arg("--")
        .args(args.split(' '))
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

/// AC-1. Promise class: normative compatibility vector. The tool as the command runs it: a
/// text, a warning, a message and the exit codes.
#[test]
fn ken_run_prints_and_reports() {
    std::thread::scope(|scope| {
        let warned = scope.spawn(|| ken_run("a-z A-Z\\", "<f"));
        let (code, stdout, stderr) = ken_run("z-a x", "<f");
        assert_eq!((code, stdout.as_str()), (Some(1), ""));
        assert_eq!(
            stderr,
            "tr: range-endpoints of 'z-a' are in reverse collating sequence order\n"
        );
        let (code, stdout, stderr) = warned.join().unwrap();
        assert_eq!((code, stdout.as_str()), (Some(0), "HELLO, WORLD\n"));
        assert_eq!(
            stderr,
            "tr: warning: an unescaped backslash at end of string is not portable\n"
        );
    });
}

/// Promise class: transition sentinel for the stated divergences of the standard streams.
/// GNU prints `Bad file descriptor` for a closed stream and exits 1. A row retires when the
/// host reports a closed stream.
#[test]
fn closed_streams_end_as_stated() {
    let quiet = (Some(0), String::new(), String::new());
    std::thread::scope(|scope| {
        let input = scope.spawn(|| ken_run("a b", "<&-"));
        let output = ken_run("a b", "<f >&-");
        assert_eq!(input.join().unwrap(), quiet, "closed standard input");
        assert_eq!(output, quiet, "closed standard output");
    });
}
