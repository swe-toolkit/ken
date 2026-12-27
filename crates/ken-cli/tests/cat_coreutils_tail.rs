//! APP-COREUTILS-TAIL-DROP-IN: `examples/tail/tail.ken.md`, checked and run.
//!
//! `fixtures/coreutils_tail/gnu.txt` has the files, the arguments and what GNU coreutils
//! 9.7 `tail` gave for them with `LC_ALL=C`. No test runs a `tail` program. The tests
//! named `*_as_stated` pin the tool's own answers and say what GNU does.
//!
//! A `ken run` of this tool spends most of its time checking it. So a row test checks the
//! tool once, forks, and runs the checked program in one child for each row, on the real
//! host, with the library function behind `ken run`.
#![cfg(target_os = "linux")]

use std::alloc::{GlobalAlloc, Layout, System};
use std::ffi::{CString, OsStr};
use std::fs::File;
use std::io::{Seek, SeekFrom, Write};
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::{Duration, Instant};

use ken_elaborator::modules::{discover_source_path, SourcePathKind};
use ken_elaborator::{ElabEnv, ElabResult};

// Counts the memory that this process holds, so that a row can tell what its run held
// at most. Resident memory also counts what the allocator keeps for later use.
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
        // SAFETY: `at` came from this allocator, with this layout, and the caller's
        // promise about `size` is handed on.
        unsafe { System.realloc(at, layout, size) }
    }
}

#[global_allocator]
static COUNTING: Counting = Counting;

// One run of `ken run`. Checking the tool alone takes about 15 s of processor time.
const RUN: Duration = Duration::from_secs(600);

// One row in a forked child, without the checking.
const ROW: Duration = Duration::from_secs(120);

// The stack `ken run` gives its elaboration and evaluation thread
// (`CLI_ELABORATION_STACK_BYTES` in ken-cli's main.rs). Stated so that these rows run
// on what the command runs on, not on the harness's default.
const STACK: usize = 256 * 1024 * 1024;

/// What the tool asks for in one read, `block_size` in its text.
const BLOCK: usize = 4096;

const ROWS: &str = include_str!("fixtures/coreutils_tail/gnu.txt");

fn tool() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/tail/tail.ken.md")
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Stdout {
    Kept,
    /// `/dev/full`, which refuses every write.
    Full,
    /// `/dev/null`, open for reading only.
    ReadOnly,
    /// A pipe that nobody reads.
    Gone,
}

#[derive(Clone, Debug)]
enum Stdin {
    Closed,
    /// The folder in which the row runs.
    Folder,
    /// A regular file, read from an offset on.
    File(Vec<u8>, u64),
    Pipe(Vec<u8>),
    /// Each read gets one of these texts, and then the end of the input.
    Pieces(Vec<Vec<u8>>),
    /// The same, but the input does not end: a read after the last text waits for ever.
    Endless(Vec<Vec<u8>>),
}

#[derive(Clone, Debug)]
struct Row {
    group: &'static str,
    args: Vec<Vec<u8>>,
    posix: Option<Vec<u8>>,
    version: Option<Vec<u8>>,
    stdin: Stdin,
    stdout: Stdout,
    /// Where the row runs, if not in the folder of its table.
    folder: Option<PathBuf>,
    output: Vec<u8>,
    errors: Vec<u8>,
    exit: i32,
}

impl Row {
    fn new(group: &'static str, args: &str) -> Row {
        let args = args.split(' ').filter(|arg| !arg.is_empty());
        let octets = |arg: &str| match arg {
            "\"\"" => Vec::new(),
            _ => unescaped(arg),
        };
        Row {
            group,
            args: args.map(octets).collect(),
            posix: None,
            version: None,
            stdin: Stdin::File(Vec::new(), 0),
            stdout: Stdout::Kept,
            folder: None,
            output: Vec::new(),
            errors: Vec::new(),
            exit: 0,
        }
    }

    /// The row fails with these lines on stderr, each after the tool's name.
    fn fails(mut self, lines: &[&str]) -> Row {
        for line in lines {
            self.errors
                .extend([b"tail: ", line.as_bytes(), b"\n"].concat());
        }
        self.exit = 1;
        self
    }

    fn gives(mut self, output: &[u8]) -> Row {
        self.output = output.to_vec();
        self
    }

    fn reads(mut self, stdin: Stdin) -> Row {
        self.stdin = stdin;
        self
    }

    fn into(mut self, stdout: Stdout) -> Row {
        self.stdout = stdout;
        self
    }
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

/// The numbers from the first to the second of `bounds`, one on each line.
fn counted(bounds: &str) -> Vec<u8> {
    let (first, last) = bounds.split_once(' ').unwrap();
    numbers(first.parse().unwrap(), last.parse().unwrap())
}

fn numbers(first: u32, last: u32) -> Vec<u8> {
    (first..=last)
        .flat_map(|n| format!("{n}\n").into_bytes())
        .collect()
}

/// `is TEXT`, or `count N` for the numbers from 1 to N.
fn contents(form: &str) -> Vec<u8> {
    let (form, text) = form.split_once(' ').unwrap_or((form, ""));
    match form {
        "count" => numbers(1, text.parse().unwrap()),
        "is" => unescaped(text),
        other => panic!("form {other}"),
    }
}

/// `stdin HOW OFFSET CONTENTS`.
fn stdin_of(text: &str) -> Stdin {
    let mut words = text.splitn(3, ' ');
    let (how, offset) = (words.next().unwrap(), words.next().unwrap());
    let text = contents(words.next().unwrap_or("is"));
    match how {
        "file" => Stdin::File(text, offset.parse().unwrap()),
        "pipe" => Stdin::Pipe(text),
        "folder" => Stdin::Folder,
        other => panic!("stdin {other}"),
    }
}

/// The rows of the fixture, in order. Below a line `$ ARGUMENTS` come what differs from
/// the usual surroundings, the output and the exit code. In the output `| TEXT` is a
/// line, `|- TEXT` one without its newline, and `# A B` are the numbers from A to B.
/// `! TEXT` is a line on stderr.
fn gnu_rows() -> Vec<Row> {
    let mut rows: Vec<Row> = Vec::new();
    let mut group = "";
    for line in ROWS.lines() {
        let (mark, text) = line.split_once(' ').unwrap_or((line, ""));
        match mark {
            "" | "file" | "link" => continue,
            "==" => {
                group = text;
                continue;
            }
            "$" => {
                rows.push(Row::new(group, text));
                continue;
            }
            _ => {}
        }
        // The comment at the top has the mark of `# A B`, but stands before any row.
        let Some(row) = rows.last_mut() else { continue };
        match mark {
            "posix" => row.posix = Some(Vec::new()),
            "version" => row.version = Some(unescaped(text)),
            "stdin" => row.stdin = stdin_of(text),
            "in" => row.folder = Some(text.into()),
            "full" => row.stdout = Stdout::Full,
            "|" => row.output.extend([&unescaped(text)[..], b"\n"].concat()),
            "|-" => row.output.extend(unescaped(text)),
            "#" => row.output.extend(counted(text)),
            "!" => row.errors.extend([&unescaped(text)[..], b"\n"].concat()),
            "exit" => row.exit = text.parse().unwrap(),
            other => panic!("mark {other}"),
        }
    }
    rows
}

/// A folder with the files of the fixture and its links, the folder `d`, and no right to
/// read `w`.
fn folder() -> tempfile::TempDir {
    let made = tempfile::tempdir_in("/tmp").unwrap();
    let at = |name: &str| made.path().join(OsStr::from_bytes(&unescaped(name)));
    for line in ROWS.lines() {
        if let Some((name, form)) = line.strip_prefix("file ").and_then(|l| l.split_once(' ')) {
            std::fs::write(at(name), contents(form)).unwrap();
        }
        if let Some((link, to)) = line.strip_prefix("link ").and_then(|l| l.split_once(' ')) {
            std::os::unix::fs::symlink(to, at(link)).unwrap();
        }
    }
    std::fs::set_permissions(at("w"), PermissionsExt::from_mode(0)).unwrap();
    std::fs::create_dir(at("d")).unwrap();
    made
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

/// Runs `main` of the checked program in this forked child, in `dir`, with `streams`
/// for its standard streams.
///
/// Gives the exit code, and how much of what the run held was its record of every read
/// and write. Only the function that runs a row here keeps one, not `ken run`.
fn run_row(
    program: Program,
    row: &Row,
    dir: &Path,
    streams: [File; 3],
) -> Result<(i32, usize), String> {
    let (env, results) = program;
    std::env::set_current_dir(dir).map_err(|error| error.to_string())?;
    for (file, stream) in streams.iter().zip(0..) {
        // SAFETY: both descriptors are open, and this process is a forked child whose
        // standard streams nothing else uses.
        if unsafe { libc::dup2(file.as_raw_fd(), stream) } != stream {
            return Err(std::io::Error::last_os_error().to_string());
        }
    }
    drop(streams);
    if matches!(row.stdin, Stdin::Closed) {
        // SAFETY: nothing in this child uses descriptor 0 but the program.
        unsafe { libc::close(0) };
    }
    let entry = |name: &[u8], value: &Option<Vec<u8>>| Some((name.to_vec(), value.clone()?));
    let environment: Vec<(Vec<u8>, Vec<u8>)> = [
        entry(b"POSIXLY_CORRECT", &row.posix),
        entry(b"_POSIX2_VERSION", &row.version),
    ]
    .into_iter()
    .flatten()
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
    if let Some(error) = &seen.terminal_error {
        return Err(format!("terminal error: {error:?}"));
    }
    // As the exit of `ken run` does.
    let _ = std::io::stdout().flush();
    let (exit, with_record) = (seen.exit_status, HELD.load(Relaxed));
    drop(seen);
    Ok((exit, with_record - HELD.load(Relaxed)))
}

/// The memory of one run, as octets asked of the allocator.
#[derive(Debug)]
struct Memory {
    /// How much the run held at most, beyond what the checked tool takes and without
    /// the record.
    most: usize,
    record: usize,
}

/// What came of one run.
#[derive(Debug)]
struct Seen {
    exit: Option<i32>,
    output: Vec<u8>,
    errors: Vec<u8>,
    /// Why there is no exit code of the program's, if that is so.
    failure: String,
    /// What the child measured, if it did.
    memory: Option<Memory>,
}

/// Calls `body` on a thread with the stack of `ken run`.
fn on_a_large_stack<T: Send>(body: impl FnOnce() -> T + Send) -> T {
    std::thread::scope(|scope| {
        std::thread::Builder::new()
            .stack_size(STACK)
            .spawn_scoped(scope, body)
            .unwrap()
            .join()
            .expect("the row runner finished")
    })
}

/// Checks the tool once, runs every row in its own child process, in `dir`, and fails
/// with all the rows that differ.
fn check_rows(name: &str, dir: &Path, rows: &[Row]) {
    check_tables(name, &[(dir, rows)]);
}

/// Several folders, each with its rows.
fn check_tables(name: &str, tables: &[(&Path, &[Row])]) {
    let count: usize = tables.iter().map(|(_, rows)| rows.len()).sum();
    assert!(count > 0, "{name}: no rows");
    let failures = on_a_large_stack(|| {
        let started = Instant::now();
        let mut program = Some(checked_tool());
        eprintln!("{name}: checked: {:?}", started.elapsed());
        let mut failures = Vec::new();
        for (dir, rows) in tables {
            for row in *rows {
                let dir = row.folder.as_deref().unwrap_or(dir);
                failures.extend(difference(row, &run_in_child(&mut program, row, dir)));
            }
        }
        eprintln!("{name}: {count} rows: {:?}", started.elapsed());
        failures
    });
    assert!(failures.is_empty(), "\n{}", failures.join("\n"));
}

/// The rows of some groups of the fixture.
fn check_groups(name: &str, groups: &[&str]) {
    let rows: Vec<Row> = gnu_rows()
        .into_iter()
        .filter(|row| groups.contains(&row.group))
        .collect();
    check_rows(name, folder().path(), &rows);
}

/// Both ends of a packet socket. A read takes one packet at most, so the texts sent with
/// `send` are the pieces in which the input arrives.
fn packets() -> (File, File) {
    let mut ends = [0; 2];
    // SAFETY: `ends` has room for the two descriptors, and each then has one owner.
    unsafe {
        let made = libc::socketpair(libc::AF_UNIX, libc::SOCK_SEQPACKET, 0, ends.as_mut_ptr());
        assert_eq!(made, 0, "{}", std::io::Error::last_os_error());
        let own = |end| File::from(OwnedFd::from_raw_fd(end));
        (own(ends[0]), own(ends[1]))
    }
}

/// Sends `texts` to a child that runs already, since a socket has room for few packets.
/// A child that ended without reading them all, or that reads no more, is no fault here:
/// its row shows it.
fn send(mut writer: &File, texts: &[Vec<u8>]) {
    use std::io::ErrorKind::{BrokenPipe, ConnectionReset, WouldBlock};
    let limit = libc::timeval {
        tv_sec: ROW.as_secs() as libc::time_t,
        tv_usec: 0,
    };
    // SAFETY: the descriptor is open, and `limit` is a value of the size given.
    let set = unsafe {
        libc::setsockopt(
            writer.as_raw_fd(),
            libc::SOL_SOCKET,
            libc::SO_SNDTIMEO,
            (&raw const limit).cast(),
            std::mem::size_of_val(&limit) as libc::socklen_t,
        )
    };
    assert_eq!(set, 0, "{}", std::io::Error::last_os_error());
    for text in texts {
        assert!(!text.is_empty() && text.len() <= BLOCK);
        match writer.write(text) {
            Ok(count) => assert_eq!(count, text.len()),
            Err(error) if matches!(error.kind(), BrokenPipe | ConnectionReset | WouldBlock) => {
                return
            }
            Err(error) => panic!("{error}"),
        }
    }
}

fn run_in_child(program: &mut Option<Program>, row: &Row, dir: &Path) -> Seen {
    let kept = tempfile::tempdir_in("/tmp").unwrap();
    let at = |name: &str| kept.path().join(name);
    // The child writes through its copy of this process's standard streams. Holding both
    // locks across the fork, with nothing buffered, means that no other thread holds one
    // in the child, which has only this thread and may take them again. The input is made
    // under them too, so that no other child gets a copy of its ends.
    let mut out_lock = std::io::stdout().lock();
    let err_lock = std::io::stderr().lock();
    let mut other_end = None;
    let stdin = match &row.stdin {
        Stdin::Closed => File::open("/dev/null").unwrap(),
        Stdin::Folder => File::open(dir).unwrap(),
        Stdin::File(text, offset) => {
            std::fs::write(at("stdin"), text).unwrap();
            let mut file = File::open(at("stdin")).unwrap();
            file.seek(SeekFrom::Start(*offset)).unwrap();
            file
        }
        Stdin::Pipe(text) => {
            let (reader, mut writer) = std::io::pipe().unwrap();
            // A pipe has room for 64 KiB.
            assert!(text.len() <= 64 * 1024);
            writer.write_all(text).unwrap();
            File::from(OwnedFd::from(reader))
        }
        Stdin::Pieces(_) | Stdin::Endless(_) => {
            let (reader, writer) = packets();
            other_end = Some(writer);
            reader
        }
    };
    let stdout = match row.stdout {
        Stdout::Kept => File::create(at("stdout")).unwrap(),
        Stdout::Full => File::options().write(true).open("/dev/full").unwrap(),
        Stdout::ReadOnly => File::open("/dev/null").unwrap(),
        // The reader is dropped here.
        Stdout::Gone => File::from(OwnedFd::from(std::io::pipe().unwrap().1)),
    };
    let streams = [stdin, stdout, File::create(at("stderr")).unwrap()];
    out_lock.flush().unwrap();
    // SAFETY: the child runs only the interpreter, which starts no thread and takes no
    // lock of the harness's but the two held here. It leaves through `_exit`, so it never
    // returns into the harness. glibc keeps the allocator usable in a forked child.
    let child = unsafe { libc::fork() };
    assert!(child >= 0, "fork: {}", std::io::Error::last_os_error());
    if child == 0 {
        let program = program.take().expect("the checked program");
        let held = HELD.load(Relaxed);
        MOST.store(held, Relaxed);
        let ran = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            run_row(program, row, dir, streams)
        }));
        let most = MOST.load(Relaxed);
        let (name, text) = match ran {
            Ok(Ok((code, record))) => {
                if let Some(most) = most.checked_sub(held + record) {
                    let _ = std::fs::write(at("memory"), format!("{most} {record}"));
                }
                ("code", code.to_string())
            }
            Ok(Err(error)) => ("failure", error),
            Err(_) => ("failure", "panic".to_owned()),
        };
        let _ = std::fs::write(at(name), text);
        // SAFETY: `_exit` ends the child at once, without unwinding.
        unsafe { libc::_exit(0) };
    }
    drop(streams);
    drop((out_lock, err_lock));
    match (&row.stdin, &other_end) {
        (Stdin::Pieces(texts), Some(writer)) => {
            send(writer, texts);
            // The input ends here, also if another child has a copy of this end.
            // SAFETY: the descriptor is open.
            assert_eq!(
                unsafe { libc::shutdown(writer.as_raw_fd(), libc::SHUT_WR) },
                0
            );
        }
        (Stdin::Endless(texts), Some(writer)) => send(writer, texts),
        _ => {}
    }
    wait_for(child);
    drop(other_end);
    let read = |name: &str| std::fs::read(at(name)).unwrap_or_default();
    let memory = || {
        let text = String::from_utf8(read("memory")).ok()?;
        let (most, record) = text.split_once(' ')?;
        Some(Memory {
            most: most.parse().ok()?,
            record: record.parse().ok()?,
        })
    };
    Seen {
        exit: String::from_utf8(read("code")).unwrap().parse().ok(),
        output: read("stdout"),
        errors: read("stderr"),
        failure: String::from_utf8_lossy(&read("failure")).into_owned(),
        memory: memory(),
    }
}

/// Waits for the child, and kills it after `ROW`.
fn wait_for(child: libc::pid_t) {
    let started = Instant::now();
    let mut status: libc::c_int = 0;
    loop {
        // SAFETY: `child` is this process's own child and is waited for only here;
        // `status` is a valid out-pointer.
        let waited = unsafe { libc::waitpid(child, &mut status, libc::WNOHANG) };
        if waited == child {
            return;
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
        std::thread::sleep(Duration::from_millis(2));
    }
}

/// How a run differs from what `row` expects, if it does.
fn difference(row: &Row, seen: &Seen) -> Option<String> {
    let same = seen.exit == Some(row.exit)
        && seen.output == row.output
        && seen.errors == row.errors
        && seen.failure.is_empty();
    let args: Vec<_> = row.args.iter().map(|arg| arg.escape_ascii()).collect();
    let args: Vec<_> = args.into_iter().map(|arg| arg.to_string()).collect();
    let at = seen
        .output
        .iter()
        .zip(&row.output)
        .take_while(|(a, b)| a == b);
    let at = at.count();
    let from = |octets: &[u8]| {
        let start = at.saturating_sub(20).min(octets.len());
        octets[start..octets.len().min(at + 60)]
            .escape_ascii()
            .to_string()
    };
    (!same).then(|| {
        format!(
            "{args:?} posix {:?} version {:?} {:?} {}\n  gave     exit {:?}, from {at}: \"{}\", stderr \"{}\"\n  expected exit {}, from {at}: \"{}\", stderr \"{}\"",
            row.posix, row.version, row.stdout, seen.failure,
            seen.exit, from(&seen.output), seen.errors.escape_ascii(),
            row.exit, from(&row.output), row.errors.escape_ascii(),
        )
    })
}

/// AC-1. Promise class: normative compatibility vector. The commands of the script behind
/// the frame, without those that follow a file, and files that the system makes up, whose
/// size is 0.
#[test]
fn the_commands_of_the_frame_match_gnu() {
    check_groups(
        "the_commands_of_the_frame_match_gnu",
        &["frame", "frame lost", "proc"],
    );
}

/// AC-1. Promise class: normative compatibility vector. The commands of that script on
/// standard input, a file and a pipe, also when a part of it was read before.
#[test]
fn standard_input_matches_gnu() {
    check_groups("standard_input_matches_gnu", &["frame stdin"]);
}

/// AC-1. Promise class: normative compatibility vector.
#[test]
fn the_old_form_matches_gnu() {
    check_groups("the_old_form_matches_gnu", &["old"]);
}

/// AC-1. Promise class: normative compatibility vector.
#[test]
fn numbers_match_gnu() {
    check_groups("numbers_match_gnu", &["numbers"]);
}

/// AC-1. Promise class: normative compatibility vector. Warnings, the values of the
/// options for following, and every option that is refused.
#[test]
fn options_for_following_match_gnu() {
    check_groups("options_for_following_match_gnu", &["follow"]);
}

/// AC-1. Promise class: normative compatibility vector. Links, folders and starts far
/// after the end.
#[test]
fn files_and_folders_match_gnu() {
    check_groups("files_and_folders_match_gnu", &["files"]);
}

/// AC-1. Promise class: normative compatibility vector. Files and input of more than one
/// block.
#[test]
fn large_inputs_match_gnu() {
    check_groups("large_inputs_match_gnu", &["large"]);
}

/// AC-1. Promise class: normative compatibility vector.
#[test]
fn lost_output_matches_gnu() {
    check_groups("lost_output_matches_gnu", &["lost"]);
}

/// What the last `count` items of `text` are, by counting the ends of lines from the
/// start. This is not how the tool does it.
fn last_lines(text: &[u8], count: usize) -> &[u8] {
    let ends = text
        .iter()
        .enumerate()
        .filter(|(_, octet)| **octet == b'\n');
    let mut starts: Vec<usize> = [0].into_iter().chain(ends.map(|(at, _)| at + 1)).collect();
    starts.retain(|start| *start < text.len());
    let skipped = starts.len().saturating_sub(count);
    starts.get(skipped).map_or(&[], |start| &text[*start..])
}

/// AC-2. Promise class: durable invariant.
///
/// MEASURED: short inputs that arrive cut at each place and one octet at a time, for `-n`,
/// `-c` and `+N`. CLAIMED: where a read ends changes nothing. THE GAP: the laws in the
/// tool are about what is chosen from the pieces, and these rows about the reading around
/// it. More than 16 pieces make the tool trim what it holds, which the last forms do.
#[test]
fn where_a_read_ends_does_not_show() {
    const TEXT: &str = "ab\n\ncd\ne";
    let mut rows = Vec::new();
    for (args, out) in [
        ("-n 1", "e"),
        ("-n 2", "cd\ne"),
        ("-n 3", "\ncd\ne"),
        ("-n 4", TEXT),
        ("-n 9", TEXT),
        ("-c 3", "d\ne"),
        ("-c 5", "\ncd\ne"),
        ("-n +2", "\ncd\ne"),
        ("-n +3", "cd\ne"),
        ("-n +5", ""),
        ("-c +3", "\n\ncd\ne"),
        ("-c +8", "e"),
    ] {
        let row = |pieces| {
            let row = Row::new("", args).gives(out.as_bytes());
            row.reads(Stdin::Pieces(pieces))
        };
        rows.push(row(TEXT.bytes().map(|octet| vec![octet]).collect()));
        for at in 1..TEXT.len() {
            let (first, second) = TEXT.as_bytes().split_at(at);
            rows.push(row(vec![first.into(), second.into()]));
        }
    }
    // 64 pieces of 3 octets, and 70. Some are lines, and some hold two ends or none.
    // The tool drops what it no longer needs after every 16 pieces, so with 64 it does so
    // just before the input ends.
    let long = b"ab\ncdefg\n\nhi\n\n".repeat(15);
    for long in [&long[..192], &long[..]] {
        let pieces: Vec<Vec<u8>> = long.chunks(3).map(<[u8]>::to_vec).collect();
        for count in [1, 2, 5, 30, 44, 60, 74, 75, 76, 200] {
            let row = Row::new("", &format!("-n {count}")).gives(last_lines(long, count));
            rows.push(row.reads(Stdin::Pieces(pieces.clone())));
            let from = long.len().saturating_sub(count);
            let row = Row::new("", &format!("-c {count}")).gives(&long[from..]);
            rows.push(row.reads(Stdin::Pieces(pieces.clone())));
        }
    }
    check_rows("where_a_read_ends_does_not_show", folder().path(), &rows);
}

/// Texts whose lines cross the blocks of a read, or are longer than two of them.
fn texts_over_blocks() -> Vec<Vec<u8>> {
    let line = |length: usize| [vec![b'x'; length], b"\n".to_vec()].concat();
    vec![
        // The last line starts one octet after the start of the last block, on it, and one
        // octet before it. Then the block before starts with the end of a line.
        [line(4500), line(BLOCK - 2)].concat(),
        [line(4500), line(BLOCK - 1)].concat(),
        [line(4500), line(BLOCK)].concat(),
        // A line of more than two blocks, in the middle and at the end.
        [line(10), line(3 * BLOCK), line(20)].concat(),
        [line(10), line(20), line(2 * BLOCK + 100)].concat(),
        // No newline at the end.
        [line(4500), line(30), b"end".to_vec()].concat(),
        [line(10), vec![b'x'; 2 * BLOCK + 1]].concat(),
        // Only empty lines, and none.
        vec![b'\n'; 2 * BLOCK + 3],
        vec![b'x'; 2 * BLOCK + 3],
        // Just larger than what is held, and just not.
        [line(5), vec![b'y'; BLOCK - 5]].concat(),
        [line(5), vec![b'y'; BLOCK - 6]].concat(),
    ]
}

/// AC-2. Promise class: durable invariant.
///
/// MEASURED: files whose lines cross the blocks that are read from the end, one with a
/// line of more than two blocks. CLAIMED: the last lines are whole. THE GAP: the sizes are
/// chosen around one and two blocks, and no file changes while it is read.
#[test]
fn lines_that_cross_blocks_are_whole() {
    let dir = folder();
    let mut rows = Vec::new();
    for (at, text) in texts_over_blocks().iter().enumerate() {
        let name = format!("t{at}");
        std::fs::write(dir.path().join(&name), text).unwrap();
        for count in [1, 2, 3, 4097] {
            let row = Row::new("", &format!("-n {count} {name}"));
            rows.push(row.gives(last_lines(text, count)));
        }
    }
    check_rows("lines_that_cross_blocks_are_whole", dir.path(), &rows);
}

/// AC-2. Promise class: durable invariant.
///
/// MEASURED: the same texts, read from the start: from a pipe, and `+2` of a file.
/// CLAIMED: the lines are whole there too. THE GAP: as for the files.
#[test]
fn lines_that_cross_reads_are_whole() {
    let dir = folder();
    let mut rows = Vec::new();
    for (at, text) in texts_over_blocks().iter().enumerate() {
        for count in [1, 2, 3, 4097] {
            let row = Row::new("", &format!("-n {count}")).gives(last_lines(text, count));
            rows.push(row.reads(Stdin::Pipe(text.clone())));
        }
        let name = format!("t{at}");
        std::fs::write(dir.path().join(&name), text).unwrap();
        let end = text.iter().position(|octet| *octet == b'\n');
        let rest = end.map_or(&[][..], |end| &text[end + 1..]);
        rows.push(Row::new("", &format!("-n +2 {name}")).gives(rest));
    }
    check_rows("lines_that_cross_reads_are_whole", dir.path(), &rows);
}

/// AC-3. Promise class: durable invariant.
///
/// MEASURED: the last lines and the last octets of a file of 2^36 octets of which only the
/// last 34 were ever written, and `+N` on an input that does not end, into a pipe that
/// nobody reads. CLAIMED: a large file is read from its end, and `+N` writes what it has
/// before it reads on. THE GAP: the tool could read more than one block from the end, as
/// long as it does so in the time of a row; the memory test counts what is read.
#[test]
fn only_the_end_of_a_large_file_is_read() {
    let dir = folder();
    let end = b"\na line of\nthirty-four octets, ok\n\n";
    let mut sparse = File::create(dir.path().join("sparse")).unwrap();
    sparse.set_len(1 << 36).unwrap();
    sparse.seek(SeekFrom::End(0)).unwrap();
    sparse.write_all(end).unwrap();
    let endless = |text: &[u8]| Stdin::Endless(vec![text.to_vec()]);
    let rows = [
        Row::new("", "-n 3 sparse").gives(&end[1..]),
        Row::new("", "-c 8 sparse").gives(b"ts, ok\n\n"),
        Row::new("", "-c +68719476760 sparse").gives(b"octets, ok\n\n"),
        Row::new("", "-n +2")
            .reads(endless(b"a\nb\n"))
            .into(Stdout::Gone)
            .fails(&[]),
        Row::new("", "-c +2")
            .reads(endless(b"ab"))
            .into(Stdout::Gone)
            .fails(&[]),
    ];
    check_rows("only_the_end_of_a_large_file_is_read", dir.path(), &rows);
}

/// A folder of the test's own in which a file can have the largest size, 2^63 - 1. ext4 stops
/// at 2^44 octets, and tmpfs does not.
fn folder_for_the_largest_file() -> tempfile::TempDir {
    for place in ["/tmp", "/dev/shm"] {
        let Ok(made) = tempfile::tempdir_in(place) else {
            continue;
        };
        let file = File::create(made.path().join("top")).unwrap();
        if file.set_len(i64::MAX as u64).is_ok() {
            return made;
        }
    }
    panic!("neither /tmp nor /dev/shm holds a file of 2^63 - 1 octets, so nothing is measured");
}

/// AC-1. Promise class: durable invariant.
///
/// MEASURED: files of 2^62 + 100 and of 2^63 - 1 octets, of which only the last few were
/// ever written, from an octet after 2^62, from and at the end, and from their last octets
/// and line. GNU 9.7 gives the same, but for the last two rows: it asks for a whole buffer
/// there, which Linux refuses, and reports an invalid argument. CLAIMED: `-c +N` starts at
/// the octet N wherever a file has one. THE GAP: this needs a file system that holds such
/// a file. On a machine that has none the test fails, and says so.
#[test]
fn the_largest_files_are_read_to_their_end() {
    let dir = folder_for_the_largest_file();
    let end = b"\nline\nEND";
    let write = |name: &str, size: u64| {
        let mut file = File::create(dir.path().join(name)).unwrap();
        file.set_len(size).unwrap();
        file.seek(SeekFrom::Start(size - end.len() as u64)).unwrap();
        file.write_all(end).unwrap();
    };
    write("beyond", (1 << 62) + 100);
    write("top", i64::MAX as u64);
    let last_fifty = [&[0; 50 - 9][..], end].concat();
    let rows = [
        Row::new("", "-c +4611686018427387955 beyond").gives(&last_fifty),
        Row::new("", "-c +4611686018427388004 beyond").gives(b"D"),
        Row::new("", "-c +4611686018427388005 beyond"),
        Row::new("", "-c 50 beyond").gives(&last_fifty),
        Row::new("", "-n 2 beyond").gives(&end[1..]),
        Row::new("", "-c 50 top").gives(&last_fifty),
        Row::new("", "-c 5000 top").gives(&[&[0; 5000 - 9][..], end].concat()),
        Row::new("", "-n 2 top").gives(&end[1..]),
        Row::new("", "-c +9223372036854775803 top").gives(&end[4..]),
        Row::new("", "-c +9223372036854775808 top"),
    ];
    check_rows("the_largest_files_are_read_to_their_end", dir.path(), &rows);
}

/// AC-3. Promise class: durable invariant.
///
/// MEASURED: the most memory that a run takes at a time, as octets asked of the allocator,
/// and the record that the function behind a row keeps of all that is read and written,
/// which `ken run` does not keep. CLAIMED: `-n 10` of 1 MiB reads and holds no more than of
/// 64 KiB, `-n +2` holds no more of 256 KiB than of 64 KiB, and the last lines of a pipe do
/// not hold all that came. THE GAP: resident memory and time are not measured here. The
/// tool's text has them.
#[test]
fn the_input_is_not_held() {
    let dir = folder();
    let line = b"a line of thirty-two octets, ok\n";
    let text = |kib: usize| line.repeat(kib * 1024 / line.len());
    for kib in [64, 256, 1024] {
        std::fs::write(dir.path().join(format!("k{kib}")), text(kib)).unwrap();
    }
    let piped = |kib: usize| {
        let pieces = text(kib).chunks(BLOCK).map(<[u8]>::to_vec).collect();
        let row = Row::new("", "-n 10").gives(&line.repeat(10));
        row.reads(Stdin::Pieces(pieces))
    };
    let rows = [
        Row::new("", "-n 10 k64").gives(&line.repeat(10)),
        Row::new("", "-n 10 k1024").gives(&line.repeat(10)),
        Row::new("", "-n +2 k64").gives(&text(64)[line.len()..]),
        Row::new("", "-n +2 k256").gives(&text(256)[line.len()..]),
        // The tool drops what it no longer needs after every 64 KiB, so both do that often.
        piped(256),
        piped(1024),
    ];
    let seen = on_a_large_stack(|| {
        let mut program = Some(checked_tool());
        rows.map(|row| {
            let seen = run_in_child(&mut program, &row, dir.path());
            let why = difference(&row, &seen);
            assert!(why.is_none(), "{}", why.unwrap_or_default());
            let memory = seen.memory.expect("the run measured its memory");
            eprintln!("{:?}: {memory:?}", row.args.len());
            // The run holds a block at least. A count below that was not taken.
            assert!(memory.most >= BLOCK && memory.record >= BLOCK, "{memory:?}");
            memory
        })
    });
    let [short, long, skip, skip_long, pipe, pipe_long] = seen;
    let kib = 1024;
    // What the two files differ by is 960, 192 and 768 KiB.
    assert!(long.record < short.record + kib, "{long:?} {short:?}");
    assert!(long.most < short.most + 16 * kib, "{long:?} {short:?}");
    assert!(
        skip_long.most < skip.most + 64 * kib,
        "{skip_long:?} {skip:?}"
    );
    assert!(
        pipe_long.most < pipe.most + 64 * kib,
        "{pipe_long:?} {pipe:?}"
    );
}

const HELP: &str = "\
usage: tail [OPTION]... [FILE]...\n\
Write the last 10 lines of each FILE, or of standard input for - or no FILE.\n\
With more than one FILE, a header with its name comes before each.\n\
\n\
\x20 -n, --lines=[+]N       write the last N lines; with +, from line N on\n\
\x20 -c, --bytes=[+]N       write the last N bytes; with +, from byte N on\n\
\x20 -q, --quiet, --silent  write no headers\n\
\x20 -v, --verbose          always write headers\n\
\x20 -z, --zero-terminated  lines end in NUL, not in a newline\n\
\x20     --help             print this text\n\
\x20     --version          print the tool's name\n\
\n\
These follow a file as it grows, which this tool does not do yet:\n\
\x20 -f, --follow[=descriptor|name], -F\n\
These are read, and matter only when following:\n\
\x20 --retry, --pid=PID, -s, --sleep-interval=N, --max-unchanged-stats=N\n\
\n\
N may end in b (512), K (1024), KB (1000), M, MB, and so on for G T P E Z Y R Q.\n\
";

/// Promise class: transition sentinel. GNU follows the file after these. The rows retire
/// with `APP-COREUTILS-TAIL-FOLLOW`.
#[test]
fn following_is_refused_as_stated() {
    let refused = [
        "-f g",
        "-F g",
        "--follow g",
        "--follow=descriptor g",
        "--follow=name g",
        "--fol=n g",
        "--follow=d no",
        "-F -f -",
        "-f",
        "-fn1 g",
        "-1f g",
        "+2cf g",
        "-f -n 0 g",
        "--retry --pid=1 -s 2 --max-unchanged-stats=5 -f g",
    ];
    let row = |args| Row::new("", args).fails(&["following a file is not supported"]);
    check_rows(
        "following_is_refused_as_stated",
        folder().path(),
        &refused.map(row),
    );
}

/// Promise class: normative compatibility vector; the tool's own answers, each a stated
/// divergence. The comments say what GNU does.
#[test]
fn each_divergence_is_as_stated() {
    let (dir, outside) = (folder(), tempfile::tempdir_in("/tmp").unwrap());
    std::fs::write(outside.path().join("f"), "f\n").unwrap();
    std::os::unix::fs::symlink(outside.path().join("f"), dir.path().join("out")).unwrap();
    let pipe = CString::new(dir.path().join("pipe").into_os_string().into_vec()).unwrap();
    // SAFETY: `pipe` is a string that ends with a null octet.
    assert_eq!(unsafe { libc::mkfifo(pipe.as_ptr(), 0o600) }, 0);
    // Opening a named pipe waits for its other end. This is both, and does not wait.
    let mut both = File::options();
    let _both = both.read(true).write(true).open(dir.path().join("pipe"));
    let absolute = format!("{}/f", outside.path().display());
    let denied = |name: &str| format!("cannot open '{name}' for reading: Capability denied");
    let rows = vec![
        // GNU prints its own texts.
        Row::new("", "--version").gives(b"tail (Ken examples)\n"),
        Row::new("", "--help").gives(HELP.as_bytes()),
        // GNU opens them.
        Row::new("", "out").fails(&[&denied("out")]),
        Row::new("", &absolute).fails(&[&denied(&absolute)]),
        Row::new("", "-n 1 ../g").fails(&[&denied("../g")]),
        // GNU reads a named pipe.
        Row::new("", "pipe").fails(&["error reading 'pipe': Illegal seek"]),
        // GNU ends by SIGPIPE.
        Row::new("", "g").into(Stdout::Gone).fails(&[]),
        // GNU reports a bad file descriptor, with exit 1.
        Row::new("", "g").into(Stdout::ReadOnly),
        Row::new("", "").reads(Stdin::Closed),
        // GNU reports `write error` at the end: the header is among the 4096 octets.
        Row::new("", "-v -c 4084 big")
            .into(Stdout::Full)
            .fails(&["error writing 'standard output': No space left on device"]),
        // Where the file system has no such offset, GNU reports `g: cannot seek to relative
        // offset`, with exit 1.
        Row::new("", "-c +17T g"),
        Row::new("", "-c +9223372036854775808 g"),
        // GNU rounds the number to -0.
        Row::new("", "-s -1e-400 g").fails(&["invalid number of seconds: '-1e-400'"]),
    ];
    check_rows("each_divergence_is_as_stated", dir.path(), &rows);
}

/// A library that cuts every read at an offset to at most `cap` octets.
fn short_reads(dir: &Path, cap: usize) -> PathBuf {
    let (source, library) = (dir.join("short.c"), dir.join("libshort.so"));
    let text = r#"#define _GNU_SOURCE
#include <dlfcn.h>
#include <sys/types.h>
#define CUT(name, type)                                                     \
  ssize_t name(int fd, void *into, size_t count, type offset) {             \
    static ssize_t (*next)(int, void *, size_t, type) = 0;                  \
    if (!next) next = dlsym(RTLD_NEXT, #name);                              \
    return next(fd, into, count > CAP ? CAP : count, offset);               \
  }
CUT(pread, off_t)
CUT(pread64, off64_t)
"#;
    std::fs::write(&source, text).unwrap();
    let made = Command::new("cc")
        .arg(format!("-DCAP={cap}"))
        .args(["-shared", "-fPIC", "-o"])
        .args([&library, &source])
        .arg("-ldl")
        .status()
        .expect("run cc");
    assert!(made.success());
    library
}

/// AC-1 and AC-2. Promise class: durable invariant.
///
/// MEASURED: `ken run` itself, with a message, an exit code and an environment, where every
/// read of a file gives at most 1000 octets of the 4096 asked for. CLAIMED: a block that
/// comes back short does not change the output, and the command passes on arguments and
/// environment. THE GAP: the reads are cut the same way each time, and the file itself does
/// not shrink.
#[test]
fn ken_run_with_short_reads() {
    let (dir, kept) = (folder(), tempfile::tempdir_in("/tmp").unwrap());
    let (out, err) = (kept.path().join("stdout"), kept.path().join("stderr"));
    let started = Instant::now();
    let mut child = Command::new(env!("CARGO_BIN_EXE_ken"))
        .arg("run")
        .arg(tool().canonicalize().unwrap())
        .args(["--", "-n", "300", "big", "-q"])
        .current_dir(dir.path())
        .env_remove("RUST_MIN_STACK")
        .env("LD_PRELOAD", short_reads(kept.path(), 1000))
        .env("POSIXLY_CORRECT", "")
        .stdin(Stdio::null())
        .stdout(File::create(&out).unwrap())
        .stderr(File::create(&err).unwrap())
        .spawn()
        .expect("spawn ken run");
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
    let output = [b"==> big <==\n", &numbers(2701, 3000)[..]].concat();
    let missing = "tail: cannot open '-q' for reading: No such file or directory\n";
    assert_eq!(std::fs::read_to_string(&err).unwrap(), missing);
    assert!(std::fs::read(&out).unwrap() == output);
    assert_eq!(status.code(), Some(1));
}
