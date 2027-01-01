//! APP-COREUTILS-YES: `examples/yes/yes.ken.md`, checked and run.
//!
//! The expected lines, messages and exit codes are what GNU coreutils 9.7 `yes`
//! gave for the same arguments, environment and standard output, with `SIGPIPE`
//! ignored, as a Ken program has it. They are recorded as constants. No test runs
//! a `yes` program. The tests named `*_as_stated` pin the tool's own answers and
//! say what GNU does.
//!
//! A run of `yes` has no end of its own. So every run here has a reader that takes
//! a fixed number of octets and leaves, or an output that refuses a write, and
//! each run has a time limit too.
//!
//! A `ken run` of this tool spends most of its time checking it. So a row test
//! checks the tool once, forks, and runs the checked program in one child for
//! each row, on the real host, with the library function behind `ken run`. One
//! test builds the tool natively and runs the rows of GNU on that program, in the
//! same kind of child.
#![cfg(target_os = "linux")]

#[path = "support/exact_environment.rs"]
mod exact_environment;

use std::ffi::{CString, OsStr};
use std::fs::File;
use std::io::{PipeReader, Read, Write};
use std::os::fd::{AsRawFd, OwnedFd};
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use ken_elaborator::modules::{discover_source_path, SourcePathKind};
use ken_elaborator::{ElabEnv, ElabResult};

// One run of `ken run`, checking included. The watchdog leaves room for a shared
// CI runner.
const RUN: Duration = Duration::from_secs(240);

// One row in a forked child, without the checking.
const ROW: Duration = Duration::from_secs(60);

// The native build took 167 to 217 s on a busy shared machine, of which 65 s was
// processor time.
const BUILD: Duration = Duration::from_secs(1200);

// The stack `ken run` gives its elaboration and evaluation thread
// (`CLI_ELABORATION_STACK_BYTES` in ken-cli's main.rs). Stated so that these
// rows run on what the command runs on, not on the harness's default.
const STACK: usize = 256 * 1024 * 1024;

/// What the readers take: more than three writes of a short line, and no whole
/// number of them.
const TAKEN: usize = 200_000;

fn tool() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/yes/yes.ken.md")
}

#[derive(Clone, Copy, Debug)]
enum Stdout {
    /// A pipe whose reader takes so many octets and leaves.
    Taken(usize),
    /// A pipe that refuses to wait, and that nobody reads before the run ends.
    Unread,
    /// `/dev/full`, which refuses every write.
    Full,
    /// `/dev/null`, open for reading only.
    ReadOnly,
    Closed,
}

/// The arguments, standard output, the exit code or None if the run goes on until
/// it is killed, what the reader got, and what goes to stderr.
struct Row {
    args: Vec<Vec<u8>>,
    posix: Option<&'static [u8]>,
    stdout: Stdout,
    exit: Option<i32>,
    octets: Vec<u8>,
    stderr: Vec<u8>,
    limit: Duration,
}

fn row(args: &[&[u8]], stdout: Stdout, octets: Vec<u8>, stderr: &[u8]) -> Row {
    Row {
        args: args.iter().map(|arg| arg.to_vec()).collect(),
        posix: None,
        stdout,
        exit: Some(1),
        octets,
        stderr: stderr.to_vec(),
        limit: ROW,
    }
}

/// A run whose reader takes `taken` octets of `line`, again and again, and goes.
fn repeats(args: &[&[u8]], line: &[u8], taken: usize) -> Row {
    let octets = line.iter().copied().cycle().take(taken).collect();
    row(args, Stdout::Taken(taken), octets, READER_GONE)
}

/// A run that writes nothing but a message.
fn refuses(args: &[&[u8]], message: &[u8]) -> Row {
    row(args, Stdout::Taken(TAKEN), Vec::new(), message)
}

const READER_GONE: &[u8] = b"yes: standard output: Broken pipe\n";

/// The lines GNU writes for an option it does not know.
macro_rules! misuse {
    ($why:literal) => {
        concat!("yes: ", $why, "\nTry 'yes --help' for more information.\n").as_bytes()
    };
}

/// `text`, a list of arguments with one space between them.
fn words(text: &'static str) -> Vec<&'static [u8]> {
    text.split(' ').map(str::as_bytes).collect()
}

type Program = (ElabEnv, Vec<ElabResult>);

/// What runs a row.
enum Lane {
    /// The checked program. A child takes it, and its parent keeps it.
    Interpreter(Option<Program>),
    /// The path of the native program.
    Native(CString),
}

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

/// Runs the row in this forked child, whose standard streams it replaces. No
/// `stdout` means a closed one. Gives the exit code of the interpreter; the native
/// program takes the place of this process.
fn run_row(
    lane: &mut Lane,
    row: &Row,
    stdin: File,
    stdout: Option<File>,
    stderr: File,
) -> Result<i32, String> {
    let last_error = || std::io::Error::last_os_error().to_string();
    for (file, stream) in [(Some(&stdin), 0), (stdout.as_ref(), 1), (Some(&stderr), 2)] {
        // SAFETY: the descriptors are open, and this process is a forked child
        // whose standard streams nothing else uses.
        let done = match file {
            Some(file) => unsafe { libc::dup2(file.as_raw_fd(), stream) == stream },
            None => unsafe { libc::close(stream) == 0 },
        };
        if !done {
            return Err(last_error());
        }
    }
    // The child has inherited what every test thread had open, the reading ends
    // of pipes too. A reader has gone only when no process has its end.
    std::mem::forget((stdin, stdout, stderr));
    // SAFETY: this child uses only its standard streams from here on, and it
    // ends through `_exit`, which closes no file a second time.
    if unsafe { libc::close_range(3, libc::c_uint::MAX, 0) } != 0 {
        return Err(last_error());
    }
    let posix = row
        .posix
        .map(|value| (b"POSIXLY_CORRECT".to_vec(), value.to_vec()));
    let environment: Vec<_> = posix.into_iter().collect();
    let program = match lane {
        Lane::Interpreter(program) => program.take().expect("the checked program"),
        Lane::Native(path) => {
            let string = |text: Vec<u8>| CString::new(text).unwrap();
            let args = row.args.iter().map(|arg| string(arg.clone()));
            let args: Vec<CString> = std::iter::once(path.clone()).chain(args).collect();
            let entries = environment.iter();
            let entries = entries.map(|(name, value)| string([&name[..], b"=", value].concat()));
            let entries: Vec<CString> = entries.collect();
            let addresses = |all: &[CString]| -> Vec<*const libc::c_char> {
                let each = all.iter().map(|one| one.as_ptr());
                each.chain([std::ptr::null()]).collect()
            };
            let (args, entries) = (addresses(&args), addresses(&entries));
            // SAFETY: both lists end with a null pointer, and what they point to
            // lives until the end of this arm.
            unsafe { libc::execve(path.as_ptr(), args.as_ptr(), entries.as_ptr()) };
            return Err(last_error());
        }
    };
    let (env, results) = program;
    let seen = ken_cli::run_elaborated_program_effect_observation(
        env,
        results,
        &row.args,
        &environment,
        b"/",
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

/// What came of one run.
#[derive(Debug, Default)]
struct Seen {
    exit: Option<i32>,
    octets: Vec<u8>,
    stderr: Vec<u8>,
    /// Why the child has no exit code of the program's, if that is so.
    error: String,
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

/// Checks the tool once, runs every row in its own child process, and fails
/// with all the rows that differ.
fn check_rows(name: &'static str, rows: Vec<Row>) {
    let failures = on_a_large_stack(|| {
        let started = Instant::now();
        let mut lane = Lane::Interpreter(Some(checked_tool()));
        eprintln!("{name}: checked: {:?}", started.elapsed());
        let failures = differing_rows(&mut lane, &rows);
        eprintln!("{name}: {} rows: {:?}", rows.len(), started.elapsed());
        failures
    });
    assert!(failures.is_empty(), "\n{}", failures.join("\n"));
}

fn differing_rows(lane: &mut Lane, rows: &[Row]) -> Vec<String> {
    let run = |row| difference(row, &run_in_child(lane, row));
    rows.iter().filter_map(run).collect()
}

/// Runs one row in a forked child and is its reader.
fn run_in_child(lane: &mut Lane, row: &Row) -> Seen {
    let dir = tempfile::tempdir_in("/tmp").unwrap();
    let at = |name: &str| dir.path().join(name);
    let (mut reader, stdout) = match row.stdout {
        Stdout::Taken(_) | Stdout::Unread => {
            let (reader, writer) = std::io::pipe().unwrap();
            set_nonblocking(reader.as_raw_fd());
            if let Stdout::Unread = row.stdout {
                set_nonblocking(writer.as_raw_fd());
            }
            (Some(reader), Some(File::from(OwnedFd::from(writer))))
        }
        Stdout::Full => (
            None,
            Some(File::options().write(true).open("/dev/full").unwrap()),
        ),
        Stdout::ReadOnly => (None, Some(File::open("/dev/null").unwrap())),
        Stdout::Closed => (None, None),
    };
    let stdin = File::open("/dev/null").unwrap();
    let stderr = File::create(at("stderr")).unwrap();
    // The child writes through its copy of this process's standard streams.
    // Holding both locks across the fork, with nothing buffered, means that no
    // other thread holds one in the child, which has only this thread and may
    // take them again.
    let mut out_lock = std::io::stdout().lock();
    let err_lock = std::io::stderr().lock();
    out_lock.flush().unwrap();
    // SAFETY: the child runs only the interpreter, which starts no thread and
    // takes no lock of the harness's but the two held here. It leaves through
    // `_exit`, so it never returns into the harness. glibc keeps the allocator
    // usable in a forked child.
    let child = unsafe { libc::fork() };
    assert!(child >= 0, "fork: {}", std::io::Error::last_os_error());
    if child == 0 {
        let ran = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            run_row(lane, row, stdin, stdout, stderr)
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
    drop((out_lock, err_lock, stdin, stdout, stderr));
    let mut seen = Seen::default();
    let started = Instant::now();
    loop {
        if let Stdout::Taken(most) = row.stdout {
            if take_up_to(&mut reader, most, &mut seen.octets) {
                // The reader goes.
                reader = None;
            }
        }
        let mut status: libc::c_int = 0;
        // SAFETY: `child` is this process's own child and is waited for only
        // here; `status` is a valid out-pointer.
        let waited = unsafe { libc::waitpid(child, &mut status, libc::WNOHANG) };
        if waited == child {
            if let Lane::Native(_) = lane {
                seen.exit = libc::WIFEXITED(status).then(|| libc::WEXITSTATUS(status));
            }
            break;
        }
        let error = std::io::Error::last_os_error();
        assert!(
            waited == 0 || error.kind() == std::io::ErrorKind::Interrupted,
            "waitpid: {error}"
        );
        if started.elapsed() > row.limit {
            // SAFETY: the child has not been reaped, so the id is still its own.
            unsafe { libc::kill(child, libc::SIGKILL) };
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    // What a run that has ended left in the pipe.
    if reader.is_some() {
        take_up_to(&mut reader, usize::MAX, &mut seen.octets);
    }
    let read = |name: &str| std::fs::read(at(name)).unwrap_or_default();
    if let Lane::Interpreter(_) = lane {
        seen.exit = String::from_utf8(read("code")).unwrap().parse().ok();
    }
    seen.stderr = read("stderr");
    seen.error = String::from_utf8_lossy(&read("error")).into_owned();
    seen
}

fn set_nonblocking(file: libc::c_int) {
    // SAFETY: `file` is an open descriptor of the caller's.
    let set = unsafe { libc::fcntl(file, libc::F_SETFL, libc::O_NONBLOCK) };
    assert_eq!(set, 0, "fcntl: {}", std::io::Error::last_os_error());
}

/// Reads what is there, until `octets` holds `most`, and says whether it does.
fn take_up_to(reader: &mut Option<PipeReader>, most: usize, octets: &mut Vec<u8>) -> bool {
    let Some(pipe) = reader else { return false };
    let mut chunk = [0; 4096];
    while octets.len() < most {
        let room = chunk.len().min(most - octets.len());
        match pipe.read(&mut chunk[..room]) {
            Ok(0) => return false,
            Ok(count) => octets.extend_from_slice(&chunk[..count]),
            Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => return false,
            Err(error) => panic!("read: {error}"),
        }
    }
    true
}

/// The resident size, in KiB, of the last process that `process` leads to. `ken
/// run` starts a process of its own for the program.
fn resident_kib(process: u32) -> usize {
    let read = |name: &str| std::fs::read_to_string(format!("/proc/{process}/{name}")).unwrap();
    if let Some(child) = read(&format!("task/{process}/children"))
        .split_whitespace()
        .next()
    {
        return resident_kib(child.parse().unwrap());
    }
    let status = read("status");
    let line = status.lines().find(|line| line.starts_with("VmRSS:"));
    let size = line.and_then(|line| line.split_whitespace().nth(1));
    size.expect("a resident size").parse().unwrap()
}

/// How a run differs from what `row` expects, if it does.
fn difference(row: &Row, seen: &Seen) -> Option<String> {
    let differ = row
        .octets
        .iter()
        .zip(&seen.octets)
        .position(|(a, b)| a != b);
    let same = seen.exit == row.exit
        && seen.stderr == row.stderr
        && seen.octets == row.octets
        && seen.error.is_empty();
    let start = |octets: &[u8]| {
        let first = octets[..octets.len().min(40)].escape_ascii();
        format!("{} octets \"{first}\"", octets.len())
    };
    let show = |exit: Option<i32>, octets: &[u8], stderr: &[u8]| {
        let stderr = stderr.escape_ascii();
        format!("exit {exit:?}, {}, stderr \"{stderr}\"", start(octets))
    };
    (!same).then(|| {
        let args: Vec<_> = row.args.iter().map(|arg| start(arg)).collect();
        format!(
            "{args:?} {:?} {:?} {}\n  gave     {}\n  expected {}\n  first octet that differs: {differ:?}",
            row.posix,
            row.stdout,
            seen.error,
            show(seen.exit, &seen.octets, &seen.stderr),
            show(row.exit, &row.octets, &row.stderr),
        )
    })
}

/// AC-1. Promise class: normative compatibility vector. Each reader takes more
/// than one write, so a tool that stops after its first one fails here.
#[test]
fn the_line_is_repeated_as_by_gnu() {
    check_rows("the_line_is_repeated_as_by_gnu", line_rows());
}

fn line_rows() -> Vec<Row> {
    let lines: &[(&[&[u8]], &[u8])] = &[
        (&[], b"y\n"),
        (&[b"a"], b"a\n"),
        (&[b"a", b"b"], b"a b\n"),
        (&[b"a", b"", b"b"], b"a  b\n"),
        (&[b"a b", b"c"], b"a b c\n"),
        (&[b""], b"\n"),
        (&[b"", b""], b" \n"),
        (&[b"", b"a"], b" a\n"),
        (&[b"a", b""], b"a \n"),
        (&[b"a\nb"], b"a\nb\n"),
        (&[b"\n"], b"\n\n"),
        (&[b"\xffx"], b"\xffx\n"),
        (&[b"\xc3\xa9", b"\x01"], b"\xc3\xa9 \x01\n"),
        (&[b"\\n", b"%s"], b"\\n %s\n"),
        (&[b"-"], b"-\n"),
        (&[b"-", b"a", b"-"], b"- a -\n"),
        (&[b"+n"], b"+n\n"),
    ];
    let rows = lines.iter().map(|(args, line)| repeats(args, line, TAKEN));
    rows.collect()
}

/// AC-1. Promise class: normative compatibility vector. The lines around 64 KiB
/// are around the size of the tool's block. Without `--`, and with the profile
/// below, the native program ran out of memory at 545 STRINGs of two octets when
/// each octet was copied again for each STRING before it.
#[test]
fn a_long_line_is_repeated_as_by_gnu() {
    check_rows("a_long_line_is_repeated_as_by_gnu", long_line_rows());
}

fn long_line_rows() -> Vec<Row> {
    let of_length = |octets: usize| {
        let string: Vec<u8> = (b'a'..=b'z').cycle().take(octets - 1).collect();
        let line = [&string[..], b"\n"].concat();
        repeats(&[&string], &line, 2 * TAKEN)
    };
    let lengths = [2_001, 20_000, 65_535, 65_536, 65_537, 131_072];
    let mut rows: Vec<Row> = lengths.map(of_length).into();
    let many: Vec<&[u8]> = vec![b"ab"; 5_000];
    let line = [many.join(&b' '), b"\n".to_vec()].concat();
    rows.push(repeats(&many, &line, TAKEN));
    rows
}

/// AC-1. Promise class: normative compatibility vector.
#[test]
fn arguments_are_read_as_by_gnu() {
    check_rows("arguments_are_read_as_by_gnu", argument_rows());
}

fn argument_rows() -> Vec<Row> {
    let lines = [
        ("--", "y\n"),
        ("-- -a", "-a\n"),
        ("-- --", "--\n"),
        ("-- -- --", "-- --\n"),
        ("-- a -- b", "a -- b\n"),
        ("-- --help", "--help\n"),
        ("a -- b", "a b\n"),
        ("a --", "a\n"),
        ("a -- -n", "a -n\n"),
        ("a -- --", "a --\n"),
        ("a b -- --foo", "a b --foo\n"),
        ("- -- -", "- -\n"),
    ];
    let refused: &[(&[&[u8]], &[u8])] = &[
        (&[b"-n"], misuse!("invalid option -- 'n'")),
        (&[b"-abc"], misuse!("invalid option -- 'a'")),
        (&[b"-n-"], misuse!("invalid option -- 'n'")),
        (&[b"-'"], misuse!("invalid option -- '''")),
        (&[b"- "], misuse!("invalid option -- ' '")),
        (&[b"-\n"], misuse!("invalid option -- '\n'")),
        (
            &[b"-\xc3\xa9"],
            b"yes: invalid option -- '\xc3'\nTry 'yes --help' for more information.\n",
        ),
        (&[b"a", b"-n"], misuse!("invalid option -- 'n'")),
        (&[b"", b"-n"], misuse!("invalid option -- 'n'")),
        (&[b"-", b"-n"], misuse!("invalid option -- 'n'")),
        (
            &[b"a", b"-n", b"--", b"b"],
            misuse!("invalid option -- 'n'"),
        ),
        (&[b"-n", b"--foo"], misuse!("invalid option -- 'n'")),
        (&[b"--foo", b"-n"], misuse!("unrecognized option '--foo'")),
        (&[b"--foo"], misuse!("unrecognized option '--foo'")),
        (&[b"a", b"--foo"], misuse!("unrecognized option '--foo'")),
        (&[b"--foo=1"], misuse!("unrecognized option '--foo=1'")),
        (&[b"---"], misuse!("unrecognized option '---'")),
        (
            &[b"--\xff"],
            b"yes: unrecognized option '--\xff'\nTry 'yes --help' for more information.\n",
        ),
    ];
    let lines = lines.map(|(args, line)| repeats(&words(args), line.as_bytes(), TAKEN));
    let refused = refused.iter().map(|(args, message)| refuses(args, message));
    lines.into_iter().chain(refused).collect()
}

/// AC-1. Promise class: normative compatibility vector. The first STRING ends the
/// options then.
#[test]
fn posixly_correct_is_as_by_gnu() {
    check_rows("posixly_correct_is_as_by_gnu", posix_rows());
}

fn posix_rows() -> Vec<Row> {
    let lines = [
        ("a -n", "a -n\n"),
        ("a -- b", "a -- b\n"),
        ("a --foo", "a --foo\n"),
        ("a --", "a --\n"),
        ("- -n", "- -n\n"),
        ("-- a -n", "a -n\n"),
        ("-- --", "--\n"),
        ("-- -n", "-n\n"),
    ];
    let mut rows: Vec<Row> = lines
        .map(|(args, line)| repeats(&words(args), line.as_bytes(), TAKEN))
        .into();
    rows.push(repeats(&[], b"y\n", TAKEN));
    rows.push(repeats(&[b"", b"-n"], b" -n\n", TAKEN));
    rows.push(refuses(&[b"-n", b"a"], misuse!("invalid option -- 'n'")));
    rows.push(refuses(&[b"--foo"], misuse!("unrecognized option '--foo'")));
    for row in &mut rows {
        row.posix = Some(b"");
    }
    let mut set = repeats(&[b"a", b"-n"], b"a -n\n", TAKEN);
    set.posix = Some(b"1");
    rows.push(set);
    rows
}

/// AC-1. Promise class: normative compatibility vector. A pipe that nobody reads
/// and that refuses to wait holds 64 KiB, and has them when the run ends.
#[test]
fn a_failed_write_is_reported_as_by_gnu() {
    check_rows("a_failed_write_is_reported_as_by_gnu", failed_write_rows());
}

fn failed_write_rows() -> Vec<Row> {
    let full = b"yes: standard output: No space left on device\n";
    let again = b"yes: standard output: Resource temporarily unavailable\n";
    let held = b"abc\n".repeat(16_384);
    vec![
        row(&[], Stdout::Full, Vec::new(), full),
        row(&[b"a"], Stdout::Full, Vec::new(), full),
        // The reader goes without reading.
        row(&[b"a"], Stdout::Taken(0), Vec::new(), READER_GONE),
        // The reader goes inside the first write.
        repeats(&[b"a", b"b"], b"a b\n", 5),
        row(&[b"abc"], Stdout::Unread, held, again),
        row(
            &[b"-n"],
            Stdout::Full,
            Vec::new(),
            misuse!("invalid option -- 'n'"),
        ),
    ]
}

/// AC-1 and AC-4. Promise class: normative compatibility vector. Every row of the
/// tests above, on the native program.
#[test]
fn the_native_program_gives_the_same_results() {
    let dir = tempfile::tempdir_in("/tmp").unwrap();
    let mut native = Lane::Native(native_program(dir.path()));
    let rows = [
        line_rows(),
        long_line_rows(),
        argument_rows(),
        posix_rows(),
        failed_write_rows(),
        long_option_rows(),
    ];
    let failures = differing_rows(&mut native, &rows.into_iter().flatten().collect::<Vec<_>>());
    assert!(failures.is_empty(), "\n{}", failures.join("\n"));
}

/// Builds the tool in `dir`. The error text's look-up and the STRINGs need more
/// than the starter's limits.
fn native_program(dir: &Path) -> CString {
    let region = serde_json::json!({
        "nodes": 65536, "words": 262144, "data_bytes": 1048576,
        "native_int_limbs": 65536,
    });
    let profile = serde_json::json!({
        "runtime": { "invocation_epochs": u64::MAX },
        "call_events": { "event_generations": u64::MAX, "live_pending_slots": 256 },
        "invocation": region,
        "persistent": region,
    });
    let profile_path = dir.join("profile.json");
    std::fs::write(&profile_path, profile.to_string()).unwrap();
    let errors = dir.join("build-errors");
    let mut command = Command::new(env!("CARGO_BIN_EXE_ken"));
    command
        .arg("native-build")
        .arg(tool())
        .arg(dir)
        .arg(profile_path)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(File::create(&errors).unwrap());
    let started = Instant::now();
    let mut child = command.spawn().expect("spawn ken native-build");
    let status = loop {
        if let Some(status) = child.try_wait().unwrap() {
            break status;
        }
        if started.elapsed() > BUILD {
            let _ = child.kill();
            let _ = child.wait();
            panic!("ken native-build exceeded {BUILD:?}");
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    eprintln!("native build: {:?} (watchdog {BUILD:?})", started.elapsed());
    let errors = std::fs::read(&errors).unwrap();
    assert!(status.success(), "{}", String::from_utf8_lossy(&errors));
    CString::new(dir.join("ken-starter").as_os_str().as_bytes()).unwrap()
}

/// AC-2. Promise class: durable invariant.
///
/// MEASURED: the resident size of `ken run` when its reader has had 30 and 160
/// blocks. CLAIMED: the memory in use does not grow with the number of turns. A run
/// that keeps a copy of its blocks takes at least 8 MiB more. THE GAP: a tool that
/// keeps less than 39 KiB for each turn would pass.
///
/// The other tests cannot measure this. The function that they call keeps a record
/// of every write.
#[test]
fn memory_does_not_grow_with_the_turns() {
    const BLOCK: usize = 65_536;
    let row = repeats(&[], b"y\n", 161 * BLOCK);
    let (seen, resident) = run_command(&row, &[], &[30 * BLOCK, 160 * BLOCK]);
    let why = difference(&row, &seen);
    assert!(why.is_none(), "{}", why.unwrap_or_default());
    let [early, late] = resident[..] else {
        panic!("two sizes: {resident:?}");
    };
    assert!(late < early + 5 * 1024, "{resident:?} KiB");
}

/// AC-1. Promise class: normative compatibility vector. A long option is refused if it
/// has a value or fits both names. The last row writes the help, and its words for a
/// failed write are not those of the loop.
#[test]
fn long_options_are_refused_as_by_gnu() {
    check_rows("long_options_are_refused_as_by_gnu", long_option_rows());
}

fn long_option_rows() -> Vec<Row> {
    let both = misuse!("option '--=1' is ambiguous; possibilities: '--help' '--version'");
    let refused = [
        (
            "--help=1",
            misuse!("option '--help' doesn't allow an argument"),
        ),
        (
            "a --ver=",
            misuse!("option '--version' doesn't allow an argument"),
        ),
        ("--=1", both),
    ];
    let mut rows: Vec<Row> = refused
        .map(|(args, message)| refuses(&words(args), message))
        .into();
    let full = b"yes: write error: No space left on device\n";
    rows.push(row(&[b"--help"], Stdout::Full, Vec::new(), full));
    rows
}

/// Promise class: normative compatibility vector; the tool's own text, a stated
/// divergence. GNU has its own, also with exit 0 and for any start of the two names.
#[test]
fn help_and_version_are_as_stated() {
    let help: &[u8] = b"usage: yes [STRING]...
   or: yes OPTION
Write a line with the STRINGs, or y, again and again until a write fails.

      --help     print this text
      --version  print the tool's name
";
    let texts = [
        ("--help", help),
        ("--h", help),
        ("a --help -n", help),
        ("--version", b"yes (Ken examples)\n"),
    ];
    let rows = texts.map(|(args, text)| Row {
        exit: Some(0),
        ..row(&words(args), Stdout::Taken(TAKEN), text.to_vec(), b"")
    });
    check_rows("help_and_version_are_as_stated", rows.into());
}

/// Promise class: normative compatibility vector; the tool's own answers, a stated
/// divergence. The run goes on until it is killed, here after three seconds. GNU
/// prints `yes: standard output: Bad file descriptor` and exits 1.
#[test]
fn an_output_that_takes_no_write_is_as_stated() {
    let rows = [Stdout::Closed, Stdout::ReadOnly].map(|stdout| Row {
        exit: None,
        limit: Duration::from_secs(3),
        ..row(&[], stdout, Vec::new(), b"")
    });
    check_rows("an_output_that_takes_no_write_is_as_stated", rows.into());
}

/// AC-1. Promise class: normative compatibility vector, but for one stated
/// divergence: this run starts with the usual effect of `SIGPIPE`, of which GNU
/// dies without a message.
///
/// MEASURED: `ken run` with a reader that leaves, and with `POSIXLY_CORRECT`.
/// CLAIMED: the command passes on the arguments and the environment, and ends when
/// its reader goes. THE GAP: the other rows, which run the checked program without
/// the command.
#[test]
fn the_command_ends_when_its_reader_goes() {
    let row = repeats(&[b"a", b"-n"], b"a -n\n", TAKEN);
    let (seen, _) = run_command(&row, &[b"POSIXLY_CORRECT="], &[]);
    let why = difference(&row, &seen);
    assert!(why.is_none(), "{}", why.unwrap_or_default());
}

/// Runs the tool through `ken run`, with exactly `environment`, and is its reader.
/// Also gives the resident size at each of `marks`, numbers of octets read.
fn run_command(row: &Row, environment: &[&[u8]], marks: &[usize]) -> (Seen, Vec<usize>) {
    let Stdout::Taken(most) = row.stdout else {
        panic!("only a reader that leaves");
    };
    let kept = tempfile::tempdir_in("/tmp").unwrap();
    let stderr = kept.path().join("stderr");
    let (reader, writer) = std::io::pipe().unwrap();
    set_nonblocking(reader.as_raw_fd());
    let mut command = Command::new(env!("CARGO_BIN_EXE_ken"));
    command
        .arg("run")
        .arg(tool().canonicalize().unwrap())
        .arg("--")
        .args(row.args.iter().map(|arg| OsStr::from_bytes(arg)))
        .stdin(Stdio::null())
        .stdout(writer)
        .stderr(File::create(&stderr).unwrap());
    exact_environment::set_exact_environment(&mut command, environment);
    let started = Instant::now();
    let mut child = command.spawn().expect("spawn ken run");
    // This process keeps no writing end.
    drop(command);
    let (mut reader, mut octets, mut resident) = (Some(reader), Vec::new(), Vec::new());
    let status = loop {
        let next = marks.get(resident.len()).copied();
        if take_up_to(&mut reader, next.unwrap_or(most), &mut octets) {
            if next.is_some() {
                resident.push(resident_kib(child.id()));
                continue;
            }
            reader = None;
        }
        if let Some(status) = child.try_wait().unwrap() {
            break status;
        }
        if started.elapsed() > RUN {
            let _ = child.kill();
            let _ = child.wait();
            panic!("ken run exceeded {RUN:?}, {} octets", octets.len());
        }
        std::thread::sleep(Duration::from_millis(1));
    };
    let took = started.elapsed();
    eprintln!("ken run: {took:?} (watchdog {RUN:?}), resident {resident:?} KiB");
    let seen = Seen {
        exit: status.code(),
        octets,
        stderr: std::fs::read(&stderr).unwrap(),
        ..Seen::default()
    };
    (seen, resident)
}
