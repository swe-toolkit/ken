//! APP-COREUTILS-PR: `examples/pr/pr.ken.md`, checked and run.
//!
//! `fixtures/coreutils_pr/gnu.txt` has the files, the arguments and what GNU
//! coreutils 9.7 `pr` gave for them with `LC_ALL=C` and `TZ=UTC`. No test runs a
//! `pr` program. The tests named `*_as_stated` pin the tool's own answers and say
//! what GNU does.
//!
//! A `ken run` of this tool spends most of its time checking it. So a row test
//! checks the tool once, forks, and runs the checked program in one child for each
//! row, on the real host, with the library function behind `ken run`.
#![cfg(target_os = "linux")]

use std::alloc::{GlobalAlloc, Layout, System};
use std::ffi::{CString, OsStr};
use std::fs::{File, FileTimes};
use std::io::Write;
use std::os::fd::{AsRawFd, OwnedFd};
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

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

// One run of `ken run`. Checking the tool alone takes about 60 s of processor time, as
// that of `date` does, and took five minutes on a very busy machine.
const RUN: Duration = Duration::from_secs(900);

// One row in a forked child, without the checking.
const ROW: Duration = Duration::from_secs(240);

// The stack `ken run` gives its elaboration and evaluation thread
// (`CLI_ELABORATION_STACK_BYTES` in ken-cli's main.rs). Stated so that these rows run
// on what the command runs on, not on the harness's default.
const STACK: usize = 256 * 1024 * 1024;

/// 2026-03-04 05:06:07 UTC, the time of every file of the rows.
const CHANGED: u64 = 1_772_600_767;

const ROWS: &str = include_str!("fixtures/coreutils_pr/gnu.txt");

fn tool() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/pr/pr.ken.md")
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
struct Row {
    group: &'static str,
    args: Vec<Vec<u8>>,
    posix: Option<Vec<u8>>,
    zone: Option<Vec<u8>>,
    /// None for a closed one.
    stdin: Option<Vec<u8>>,
    stdout: Stdout,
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
            zone: Some(b"UTC".to_vec()),
            stdin: Some(Vec::new()),
            stdout: Stdout::Kept,
            output: Vec::new(),
            errors: Vec::new(),
            exit: 0,
        }
    }

    /// The row fails with these lines on stderr, each after the tool's name.
    fn fails(mut self, lines: &[&str]) -> Row {
        for line in lines {
            self.errors
                .extend([b"pr: ", line.as_bytes(), b"\n"].concat());
        }
        self.exit = 1;
        self
    }

    fn gives(mut self, output: &[u8]) -> Row {
        self.output = output.to_vec();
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
    let numbers = first.parse::<u32>().unwrap()..=last.parse().unwrap();
    numbers
        .flat_map(|n| format!("{n}\n").into_bytes())
        .collect()
}

/// The files of the fixture.
fn files() -> impl Iterator<Item = (Vec<u8>, Vec<u8>)> {
    ROWS.lines().filter_map(|line| {
        let mut words = line.strip_prefix("file ")?.splitn(3, ' ');
        let (name, form) = (words.next().unwrap(), words.next().unwrap());
        let text = words.next().unwrap_or("");
        let octets = match form {
            "count" => counted(&format!("1 {text}")),
            "is" => unescaped(text),
            other => panic!("file form {other}"),
        };
        Some((unescaped(name), octets))
    })
}

/// The rows of the fixture, in order. Below a line `$ ARGUMENTS` come what differs from
/// the usual surroundings, the output and the exit code. In the output `| TEXT` is a
/// line, `|- TEXT` one without its newline, `~ N` are N empty lines, and `# A B` are the
/// numbers from A to B. `! TEXT` is a line on stderr.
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
            "posix" => row.posix = Some(unescaped(text)),
            "tz" if text == "unset" => row.zone = None,
            "tz" => row.zone = Some(unescaped(text.strip_prefix("is").unwrap().trim_start())),
            "stdin" => row.stdin = Some(unescaped(text)),
            "full" => row.stdout = Stdout::Full,
            "|" => row.output.extend([&unescaped(text)[..], b"\n"].concat()),
            "|-" => row.output.extend(unescaped(text)),
            "~" => row.output.extend(vec![b'\n'; text.parse().unwrap()]),
            "#" => row.output.extend(counted(text)),
            "!" => row.errors.extend([&unescaped(text)[..], b"\n"].concat()),
            "exit" => row.exit = text.parse().unwrap(),
            other => panic!("mark {other}"),
        }
    }
    rows
}

/// A folder with the files of the fixture, all changed at `CHANGED`, and its link, which
/// is as old as the folder.
fn folder() -> tempfile::TempDir {
    let made = tempfile::tempdir_in("/tmp").unwrap();
    for (name, octets) in files() {
        write_at(
            &made.path().join(OsStr::from_bytes(&name)),
            &octets,
            CHANGED,
        );
    }
    let links = ROWS.lines().filter_map(|line| line.strip_prefix("link "));
    for (link, file) in links.filter_map(|names| names.split_once(' ')) {
        std::os::unix::fs::symlink(file, made.path().join(link)).unwrap();
    }
    made
}

fn write_at(path: &Path, octets: &[u8], seconds: u64) {
    let mut file = File::create(path).unwrap();
    file.write_all(octets).unwrap();
    let time = UNIX_EPOCH + Duration::from_secs(seconds);
    file.set_times(FileTimes::new().set_modified(time)).unwrap();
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
    if row.stdin.is_none() {
        // SAFETY: nothing in this child uses descriptor 0 but the program.
        unsafe { libc::close(0) };
    }
    let entry = |name: &[u8], value: &Option<Vec<u8>>| {
        let value = value.clone()?;
        Some((name.to_vec(), value))
    };
    let environment: Vec<(Vec<u8>, Vec<u8>)> = [
        entry(b"TZ", &row.zone),
        entry(b"POSIXLY_CORRECT", &row.posix),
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
    let failures = on_a_large_stack(|| differing_rows(name, tables, checked_tool()));
    assert!(failures.is_empty(), "\n{}", failures.join("\n"));
}

fn differing_rows(name: &str, tables: &[(&Path, &[Row])], program: Program) -> Vec<String> {
    let count: usize = tables.iter().map(|(_, rows)| rows.len()).sum();
    assert!(count > 0, "{name}: no rows");
    let started = Instant::now();
    let mut program = Some(program);
    let mut failures = Vec::new();
    for (dir, rows) in tables {
        for row in *rows {
            failures.extend(difference(row, &run_in_child(&mut program, row, dir)));
        }
    }
    eprintln!("{name}: {count} rows: {:?}", started.elapsed());
    failures
}

/// The rows of some groups of the fixture.
fn rows_of(groups: &[&str]) -> Vec<Row> {
    gnu_rows()
        .into_iter()
        .filter(|row| groups.contains(&row.group))
        .collect()
}

fn check_groups(name: &str, groups: &[&str]) {
    check_rows(name, folder().path(), &rows_of(groups));
}

/// The same with the tool checked from source and with saved modules
/// (`LANG-RUN-LOADS-SAVED-MODULES`, AC-1).
fn check_groups_both_ways(name: &str, groups: &[&str]) {
    let (folder, rows) = (folder(), rows_of(groups));
    let tables = [(folder.path(), &rows[..])];
    let seen = on_a_large_stack(|| {
        let programs = checked_both_ways::checked_both_ways(&tool());
        programs.map(|(way, program)| (way, differing_rows(name, &tables, program)))
    });
    for (way, failures) in seen {
        assert!(failures.is_empty(), "{way}:\n{}", failures.join("\n"));
    }
}

fn run_in_child(program: &mut Option<Program>, row: &Row, dir: &Path) -> Seen {
    let kept = tempfile::tempdir_in("/tmp").unwrap();
    let at = |name: &str| kept.path().join(name);
    std::fs::write(at("stdin"), row.stdin.as_deref().unwrap_or_default()).unwrap();
    let stdout = match row.stdout {
        Stdout::Kept => File::create(at("stdout")).unwrap(),
        Stdout::Full => File::options().write(true).open("/dev/full").unwrap(),
        Stdout::ReadOnly => File::open("/dev/null").unwrap(),
        // The reader is dropped here.
        Stdout::Gone => File::from(OwnedFd::from(std::io::pipe().unwrap().1)),
    };
    let streams = [
        File::open(at("stdin")).unwrap(),
        stdout,
        File::create(at("stderr")).unwrap(),
    ];
    // The child writes through its copy of this process's standard streams. Holding both
    // locks across the fork, with nothing buffered, means that no other thread holds one
    // in the child, which has only this thread and may take them again.
    let mut out_lock = std::io::stdout().lock();
    let err_lock = std::io::stderr().lock();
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
    drop((out_lock, err_lock, streams));
    wait_for(child);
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
            "{args:?} posix {:?} zone {:?} {:?} {}\n  gave     exit {:?}, from {at}: \"{}\", stderr \"{}\"\n  expected exit {}, from {at}: \"{}\", stderr \"{}\"",
            row.posix, row.zone, row.stdout, seen.failure,
            seen.exit, from(&seen.output), seen.errors.escape_ascii(),
            row.exit, from(&row.output), row.errors.escape_ascii(),
        )
    })
}

/// AC-1. Promise class: normative compatibility vector. The commands of the first
/// script behind the frame, without the options that the tool refuses.
#[test]
fn the_first_commands_match_gnu() {
    check_groups("the_first_commands_match_gnu", &["first"]);
}

/// AC-1. Promise class: normative compatibility vector. The commands of the second
/// script, and standard input, also when it is read more than once.
#[test]
fn the_second_commands_match_gnu() {
    check_groups_both_ways(
        "the_second_commands_match_gnu",
        &["second", "stdin", "environment"],
    );
}

/// AC-1. Promise class: normative compatibility vector.
#[test]
fn arguments_match_gnu() {
    check_groups("arguments_match_gnu", &["ranges", "numbers", "letters"]);
}

/// Promise class: normative compatibility vector. Long names, whole and shortened, their
/// values, and what `--` makes of a `+1` behind it.
#[test]
fn long_names_match_gnu() {
    check_groups("long_names_match_gnu", &["long names"]);
}

/// AC-1. Promise class: normative compatibility vector. Backspaces, widths in the header,
/// names in messages, and lost output.
#[test]
fn texts_and_lost_output_match_gnu() {
    check_groups("texts_and_lost_output_match_gnu", &["text", "lost"]);
}

/// AC-1. Promise class: normative compatibility vector. Files of a few letters, newlines,
/// form feeds, tabs and backspaces, chosen at random once, under mixed options.
#[test]
fn mixed_pages_match_gnu() {
    check_groups("mixed_pages_match_gnu", &["mixed"]);
}

/// AC-1. Promise class: normative compatibility vector. As `mixed_pages_match_gnu`, with
/// other files and options. Together the two would take more than half of the time that CI
/// gives a test.
#[test]
fn more_mixed_pages_match_gnu() {
    check_groups("more_mixed_pages_match_gnu", &["more mixed"]);
}

/// AC-1. Promise class: normative compatibility vector. A chunk of input has at most
/// 4096 octets.
///
/// MEASURED: a form feed, the newline after it, a tab and a backspace, and a line, each
/// on both sides of the end of the first chunk. CLAIMED: where a read ends does not show.
/// THE GAP: a pipe may end a read anywhere, and only these places are tried.
#[test]
fn where_a_read_ends_does_not_show() {
    let dir = folder();
    // What stands around octet 4096, and what `-t -n: -l 2` makes of the text from the
    // last line of dots on.
    let cases: [(&[u8], &[u8]); 5] = [
        (b"\x0c\nb\n", b"\n\x0c 2:b\n"),
        (b"\x0cb\n", b"\n\x0c 2:b\n"),
        (b"\t\x08\x08b\n", b"\t\x08\x08b\n"),
        (b"\nb\n\x0cc\n", b"\n 2:b\n 3:c\n"),
        (b"bcd\ne\n\nf", b"bcd\n 2:e\n 3:\n 4:f\n"),
    ];
    let mut rows = Vec::new();
    for (tail, end) in cases {
        for before in 0..tail.len().min(4) {
            let name = format!("cut{}", rows.len());
            let dots = vec![b'.'; 4096 - before];
            write_at(
                &dir.path().join(&name),
                &[&dots[..], tail].concat(),
                CHANGED,
            );
            let output = [&b" 1:"[..], &dots, end].concat();
            rows.push(Row::new("", &format!("-t -n:2 -l 2 {name}")).gives(&output));
        }
    }
    check_rows("where_a_read_ends_does_not_show", dir.path(), &rows);
}

/// AC-2. Promise class: durable invariant.
///
/// MEASURED: the most memory that `-t -n` takes at a time on 8 KiB and on 40 KiB of
/// lines, as octets asked of the allocator. The function that runs a row keeps a record
/// of every read and write, and `ken run` does not, so the record is taken off. CLAIMED:
/// the tool does not keep its input, not even once. The longer file took 4 KiB less. A
/// run that also keeps each chunk took 32 KiB more, as much as the files differ, and one
/// that joins the chunks 125 KiB. THE GAP: a tool that keeps less than half of its input
/// would pass, and resident memory is not measured here; the tool's text has it.
///
/// Both files take more than one read. The second read alone adds 2 MiB, since the first
/// chunk is still held then.
#[test]
fn the_file_is_not_held() {
    let dir = folder();
    let line = b"a line of thirty-two octets, ok\n";
    let most = on_a_large_stack(|| {
        let mut program = Some(checked_tool());
        [8, 40].map(|kib: usize| {
            let count = kib * 1024 / line.len();
            write_at(&dir.path().join("long"), &line.repeat(count), CHANGED);
            let numbered = (1..=count).map(|n| format!("{n:5}\t{}", String::from_utf8_lossy(line)));
            let row = Row::new("", "-t -n long").gives(numbered.collect::<String>().as_bytes());
            let seen = run_in_child(&mut program, &row, dir.path());
            let why = difference(&row, &seen);
            assert!(why.is_none(), "{}", why.unwrap_or_default());
            let memory = seen.memory.expect("the run measured its memory");
            eprintln!("{kib} KiB: {memory:?}");
            // The run holds a chunk at least, and the record holds all that was read.
            // A count below that was not taken.
            assert!(memory.most >= 8 * 1024, "{memory:?}");
            assert!(memory.record >= kib * 1024, "{memory:?}");
            memory.most
        })
    });
    eprintln!("most for 8 and 40 KiB: {most:?}");
    // Half of what the files differ by.
    assert!(most[1] < most[0] + 32 * 1024 / 2, "{most:?}");
}

/// Promise class: normative compatibility vector; the tool's own answers, each a stated
/// divergence. The functions below say what GNU does.
#[test]
fn each_divergence_is_as_stated() {
    let (dir, late_dir) = (folder(), tempfile::tempdir_in("/dev/shm").unwrap());
    let (unsupported, late) = (unsupported_rows(), late_rows(late_dir.path()));
    let others = other_rows();
    check_tables(
        "each_divergence_is_as_stated",
        &[
            (dir.path(), &unsupported),
            (dir.path(), &others),
            (late_dir.path(), &late),
        ],
    );
}

/// GNU does what these options say. With `-W 20` for one column that is only
/// a narrower header. For `--help` and `--version` it has texts of its own.
fn unsupported_rows() -> Vec<Row> {
    let refused = |args: &str, option: &str| {
        Row::new("", args).fails(&[&format!("option -{option} is not supported")])
    };
    let help = "\
usage: pr [+FIRST[:LAST]] [OPTION]... [FILE]...
Write each FILE, or standard input for - or no FILE, as pages with a header.

      --pages=FIRST[:LAST]  write only these pages, as +FIRST[:LAST] does
  -d, --double-space        write a blank line after each line
  -F, -f, --form-feed       end a page with a form feed, not with blank lines
  -h, --header=TITLE        put TITLE in the header, not the file's name
  -l, --length=LINES        the length of a page (66)
  -n, --number-lines[=[SEP][DIGITS]]
                            number the lines, in DIGITS places (5) and then SEP
                            (a tab)
  -N, --first-line-number=NUMBER
                            give NUMBER to the first line that is written
  -o, --indent=MARGIN       start each line with so many spaces
  -r, --no-file-warnings    do not say which files cannot be opened
  -t, --omit-header         write no header and no blank lines around a page
  -T, --omit-pagination     as -t, and leave out form feeds
      --help                print this text
      --version             print the tool's name
";
    let zone = |name: &str| {
        let line = format!("unsupported time zone TZ='{name}'; use TZ=UTC, or -t");
        let mut row = Row::new("", "-l 12 n5 missing").fails(&[&line]);
        row.zone = Some(name.as_bytes().to_vec());
        row
    };
    let mut without_header = Row::new("", "-t nonl").gives(b"no newline\n");
    without_header.zone = Some(b"Asia/Tokyo".to_vec());
    vec![
        refused("-2 -t n5", "2"),
        refused("-1 -1 -t n5", "1"),
        refused("-10 -t n5", "0"),
        refused("-a -t n5", "a"),
        refused("-m -t n5 n5", "m"),
        refused("-t -c n5", "c"),
        refused("-D %Y n5", "D"),
        refused("-t -e tab", "e"),
        refused("-t -i tab", "i"),
        refused("-t -J n5", "J"),
        refused("-t -s n5", "s"),
        refused("-t -S n5", "S"),
        refused("-t -v oct", "v"),
        refused("-tw 20 n5", "w"),
        refused("-W 20 -l 12 n5", "W"),
        refused("--columns=2 n5", "-columns"),
        refused("-t --acr n5", "-across"),
        refused("--show-c n5", "-show-control-chars"),
        refused("--date-format %Y n5", "-date-format"),
        refused("--expand-tabs tab", "-expand-tabs"),
        refused("--output-tabs=x tab", "-output-tabs"),
        refused("--join n5", "-join-lines"),
        refused("--merge n5", "-merge"),
        refused("--separator n5", "-separator"),
        refused("--sep-string=x n5", "-sep-string"),
        refused("--show-n n5", "-show-nonprinting"),
        refused("--width=20 n5", "-width"),
        refused("--page-width 20 n5", "-page-width"),
        // The two texts are the tool's own.
        Row::new("", "-t --help n5 -Z").gives(help.as_bytes()),
        Row::new("", "--vers n5").gives(b"pr (Ken examples)\n"),
        zone("Asia/Tokyo"),
        zone("GMT"),
        without_header,
    ]
}

/// GNU dies of SIGPIPE where the reader has gone. With that signal ignored it goes on,
/// and also reports `missing`. It reports `Bad file descriptor`, with exit 1, where stdout
/// is only for reading or stdin is closed.
fn other_rows() -> Vec<Row> {
    let mut closed = Row::new("", "-t - nonl").gives(b"no newline\n");
    closed.stdin = None;
    vec![
        Row::new("", "-t n5 missing")
            .into(Stdout::Gone)
            .fails(&[]),
        Row::new("", "-t n5").into(Stdout::ReadOnly),
        closed,
    ]
}

/// GNU writes the header with `10000-01-01 00:00`, and then `nonl`. Only some filesystems
/// have such a time, and `/dev/shm` is one.
fn late_rows(dir: &Path) -> Vec<Row> {
    let late = dir.join("late");
    write_at(&late, b"x\n", 253_402_300_800);
    write_at(&dir.join("nonl"), b"no newline", CHANGED);
    let time = std::fs::metadata(&late).unwrap().modified().unwrap();
    let seconds = time.duration_since(UNIX_EPOCH).unwrap().as_secs();
    assert_eq!(seconds, 253_402_300_800, "the filesystem keeps the time");
    vec![Row::new("", "-l 12 late nonl").fails(&["late: its time cannot be written"])]
}

/// A run of `ken run` in `dir`, with exactly this environment and its standard input.
fn ken_run(dir: &Path, args: &[&str], entries: &[(&str, &str)], stdin: Stdio) -> Seen {
    let kept = tempfile::tempdir_in("/tmp").unwrap();
    let (out, err) = (kept.path().join("stdout"), kept.path().join("stderr"));
    let started = Instant::now();
    let mut child = Command::new(env!("CARGO_BIN_EXE_ken"))
        .arg("run")
        .arg(tool().canonicalize().unwrap())
        .arg("--")
        .args(args)
        .current_dir(dir)
        .env_clear()
        .envs(entries.iter().copied())
        .stdin(stdin)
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
    Seen {
        exit: status.code(),
        output: std::fs::read(&out).unwrap(),
        errors: std::fs::read(&err).unwrap(),
        failure: String::new(),
        memory: None,
    }
}

/// AC-1. Promise class: normative compatibility vector.
///
/// MEASURED: `ken run` on standard input, with a header. CLAIMED: the header has the time
/// at which the tool ran, an empty title, and the form that `POSIXLY_CORRECT` asks for,
/// and the command passes on the arguments and the environment. THE GAP: the rows, which
/// run the checked program without the command and have no header for standard input.
#[test]
fn standard_input_has_the_time_of_the_run() {
    let dir = folder();
    let minute = || {
        let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap();
        now.as_secs() / 60
    };
    let first = minute();
    let input = File::open(dir.path().join("nonl")).unwrap();
    let entries = [("TZ", "UTC"), ("POSIXLY_CORRECT", "")];
    let seen = ken_run(dir.path(), &["-l", "12"], &entries, input.into());
    let last = minute();
    assert_eq!(
        (seen.exit, seen.errors.escape_ascii().to_string()),
        (Some(0), String::new())
    );
    let output = String::from_utf8(seen.output).unwrap();
    // `Mar  4 05:06 2026`, and `Page 1` at column 72. Two lines of text and five empty ones
    // follow the header.
    let time = output.trim_start_matches('\n').get(..17).unwrap_or("");
    assert!(
        (first..=last).any(|at| posix_time(at) == time),
        "{output:?}"
    );
    let page = format!(
        "\n\n{time}{:>55}\n\n\nno newline\n{}",
        "Page 1",
        "\n".repeat(6)
    );
    assert_eq!(output, page);
}

/// The time so many minutes after 1970 began, as in `Mar  4 05:06 2026`.
fn posix_time(minutes: u64) -> String {
    let (mut day, mut year) = (minutes / (24 * 60), 1970);
    let leap = |year: u64| (year % 4 == 0 && year % 100 != 0) || year % 400 == 0;
    while day >= 365 + u64::from(leap(year)) {
        day -= 365 + u64::from(leap(year));
        year += 1;
    }
    let february = 28 + u64::from(leap(year));
    let lengths = [31, february, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
    let mut month = 0;
    while day >= lengths[month] {
        day -= lengths[month];
        month += 1;
    }
    let names = "JanFebMarAprMayJunJulAugSepOctNovDec";
    let (name, day) = (&names[3 * month..3 * month + 3], day + 1);
    let (hour, minute) = (minutes / 60 % 24, minutes % 60);
    format!("{name} {day:2} {hour:02}:{minute:02} {year}")
}
