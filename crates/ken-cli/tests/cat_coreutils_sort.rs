//! APP-COREUTILS-SORT-KEYS-AND-MODES: `examples/sort/sort.ken.md`, checked and run.
//!
//! `fixtures/coreutils_sort/gnu.txt` has files, arguments, and what GNU coreutils 9.7 `sort`
//! gave for them with `LC_ALL=C`. No test runs a `sort` program. The test named `*_as_stated`
//! pins the tool's own answers and says what GNU does.
//!
//! Every row has a new folder and compares all of its entries before and after. So a row that
//! names no change also says that no file was made or changed.
//!
//! A `ken run` of this tool spends most of its time checking it. So a row test checks the
//! tool once, forks, and runs the checked program in one child for each row, on the real
//! host, with the library function behind `ken run`.
#![cfg(target_os = "linux")]

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::fs::{File, Permissions};
use std::io::{Read, Write};
use std::os::fd::{AsRawFd, OwnedFd};
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::os::unix::fs::{symlink, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::{Duration, Instant};

use ken_elaborator::modules::{discover_source_path, SourcePathKind};
use ken_elaborator::{ElabEnv, ElabResult};

// Counts the memory that this process holds, so that a row can tell what its run held at
// most. Resident memory also counts what the allocator keeps for later use.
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

// One run of `ken run`. Checking the tool alone takes about 15 s of processor time.
const RUN: Duration = Duration::from_secs(300);

// One row in a forked child, without the checking.
const ROW: Duration = Duration::from_secs(120);

// A measured row checks the tool too.
const MEASURED: Duration = Duration::from_secs(300);

// The stack `ken run` gives its elaboration and evaluation thread
// (`CLI_ELABORATION_STACK_BYTES` in ken-cli's main.rs). Stated so that these rows run
// on what the command runs on, not on the harness's default.
const STACK: usize = 256 * 1024 * 1024;

const FIXTURE: &str = include_str!("fixtures/coreutils_sort/gnu.txt");

fn tool() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/sort/sort.ken.md")
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Out {
    Kept,
    /// `/dev/full`, which refuses every write.
    Full,
    /// A pipe that nobody reads.
    Gone,
    Closed,
}

/// Arguments and what must come of them.
#[derive(Clone, Debug)]
struct Row {
    group: &'static str,
    args: Vec<Vec<u8>>,
    /// What the folder has besides the files of the fixture, and which system calls fail.
    given: Vec<String>,
    stdin: Vec<u8>,
    environment: Vec<(Vec<u8>, Vec<u8>)>,
    /// The size that no file may pass.
    limit: Option<u64>,
    stdout: Out,
    output: Vec<u8>,
    errors: Vec<u8>,
    /// `file NAME TEXT` for each file that is new or has another text now.
    changes: Vec<String>,
    exit: i32,
    /// Where to write how much memory the row takes, if that is measured.
    most: Option<PathBuf>,
}

impl Row {
    fn new(group: &'static str, args: &str) -> Row {
        let args = args.split(' ').filter(|arg| !arg.is_empty());
        Row {
            group,
            args: args.map(unescaped).collect(),
            given: Vec::new(),
            stdin: Vec::new(),
            environment: Vec::new(),
            limit: None,
            stdout: Out::Kept,
            output: Vec::new(),
            errors: Vec::new(),
            changes: Vec::new(),
            exit: 0,
            most: None,
        }
    }

    fn given(mut self, step: &str) -> Row {
        self.given.push(step.to_owned());
        self
    }

    fn reads(mut self, text: impl AsRef<[u8]>) -> Row {
        self.stdin = text.as_ref().to_vec();
        self
    }

    fn prints(mut self, text: impl AsRef<[u8]>) -> Row {
        self.output = text.as_ref().to_vec();
        self
    }

    /// Exit 2, with this line on stderr after the tool's name.
    fn fails(mut self, line: &str) -> Row {
        self.errors.extend(format!("sort: {line}\n").bytes());
        self.exit = 2;
        self
    }

    fn changes(mut self, line: &str) -> Row {
        self.changes.push(line.to_owned());
        self
    }

    fn exits(mut self, code: i32) -> Row {
        self.exit = code;
        self
    }

    fn into(mut self, stdout: Out) -> Row {
        self.stdout = stdout;
        self
    }
}

/// Undoes the escapes of the fixture: `""`, `\\`, `\n`, `\t`, `\s` for a space, `\x..`, and
/// `{x*3}` for `xxx`.
fn unescaped(text: &str) -> Vec<u8> {
    let mut octets = Vec::new();
    let mut rest = if text == "\"\"" { "" } else { text };
    while let Some(first) = rest.bytes().next() {
        if let Some((many, after)) = rest.strip_prefix('{').and_then(|rest| rest.split_once('}')) {
            let (part, count) = many.split_once('*').expect("a count");
            octets.extend(unescaped(part).repeat(count.parse().unwrap()));
            rest = after;
            continue;
        }
        if first != b'\\' {
            octets.push(first);
            rest = &rest[1..];
            continue;
        }
        let (octet, length) = match rest.as_bytes()[1] {
            b'n' => (b'\n', 2),
            b't' => (b'\t', 2),
            b's' => (b' ', 2),
            b'\\' => (b'\\', 2),
            b'x' => (u8::from_str_radix(&rest[2..4], 16).unwrap(), 4),
            other => panic!("escape {other}"),
        };
        octets.push(octet);
        rest = &rest[length..];
    }
    octets
}

/// The rows of the fixture, in order. Its first lines say what the marks mean.
fn gnu_rows() -> Vec<Row> {
    let mut rows: Vec<Row> = Vec::new();
    let mut group = "";
    for line in FIXTURE.lines() {
        let (mark, text) = line.split_once(' ').unwrap_or((line, ""));
        match mark {
            "#" | "+" => continue,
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
        let row = rows.last_mut().expect("a row before its lines");
        let named = |name: &str, value: &str| (name.as_bytes().to_vec(), unescaped(value));
        match mark {
            "given" => row.given.push(text.to_owned()),
            "in" => row.stdin = unescaped(text),
            "posix" => row.environment.push(named("POSIXLY_CORRECT", "")),
            "p2v" => row.environment.push(named("_POSIX2_VERSION", text)),
            "limit" => row.limit = Some(text.parse().unwrap()),
            "full" => row.stdout = Out::Full,
            "out" => row.output.extend([&unescaped(text)[..], b"\n"].concat()),
            "out|" => row.output.extend(unescaped(text)),
            "!" => row.errors.extend([&unescaped(text)[..], b"\n"].concat()),
            "!|" => row.errors.extend(unescaped(text)),
            "file" => row.changes.push(line.to_owned()),
            "exit" => row.exit = text.parse().unwrap(),
            other => panic!("mark {other}"),
        }
    }
    rows
}

/// A name's kind, and the contents or the text of a link.
type Entries = BTreeMap<Vec<u8>, (char, Vec<u8>)>;

/// A new folder with two in it: the one in which the row runs, and `else`, which stays empty.
/// Links that lead out of the first lead there.
struct Place {
    outer: tempfile::TempDir,
    inner: PathBuf,
    modes: Vec<(PathBuf, u32)>,
    faults: Vec<(String, i32)>,
    /// The named pipes, open at both ends, so that nothing waits when it opens one.
    pipes: Vec<File>,
}

impl Place {
    fn new(row: &Row) -> Place {
        let outer = tempfile::tempdir_in("/tmp").unwrap();
        let inner = outer.path().canonicalize().unwrap().join("w");
        std::fs::create_dir(&inner).unwrap();
        std::fs::create_dir(outer.path().join("else")).unwrap();
        let mut place = Place {
            outer,
            inner,
            modes: Vec::new(),
            faults: Vec::new(),
            pipes: Vec::new(),
        };
        for line in FIXTURE.lines().filter_map(|line| line.strip_prefix("+ ")) {
            place.make(&format!("write {line}"));
        }
        place.make("mkdir dir");
        place.make("link lf f");
        row.given.iter().for_each(|step| place.make(step));
        place
    }

    /// Makes what a line of the fixture names, always in the row's folder. A mode is only
    /// noted, and so is a system call that fails.
    fn make(&mut self, line: &str) {
        let words: Vec<&str> = line.split(' ').collect();
        let path = |name: &str| self.inner.join(OsStr::from_bytes(&unescaped(name)));
        match words[..] {
            ["mkdir", name] => std::fs::create_dir(path(name)).unwrap(),
            ["write", name, text] => std::fs::write(path(name), unescaped(text)).unwrap(),
            ["fill", name, text, count] => {
                let text = unescaped(text).repeat(count.parse().unwrap());
                std::fs::write(path(name), text).unwrap()
            }
            ["link", name, text] => {
                symlink(OsStr::from_bytes(&unescaped(text)), path(name)).unwrap()
            }
            ["mkfifo", name] => {
                let path = path(name);
                let name = std::ffi::CString::new(path.clone().into_os_string().into_vec());
                // SAFETY: `name` is a string that ends in a zero octet.
                assert_eq!(unsafe { libc::mkfifo(name.unwrap().as_ptr(), 0o600) }, 0);
                let both = File::options().read(true).write(true).open(path);
                self.pipes.push(both.unwrap());
            }
            ["chmod", mode, name] => {
                let mode = u32::from_str_radix(mode, 8).unwrap();
                self.modes.push((path(name), mode));
            }
            ["fault", call, error] => {
                let number = match error {
                    "EIO" => libc::EIO,
                    "EINVAL" => libc::EINVAL,
                    "ENOSPC" => libc::ENOSPC,
                    other => panic!("error {other}"),
                };
                self.faults.push((call.to_owned(), number));
            }
            _ => panic!("given: {line}"),
        }
    }

    /// Gives each path its mode, and keeps the one that it had.
    fn swap_modes(&mut self) {
        for (path, mode) in &mut self.modes {
            let had = path.metadata().unwrap().permissions().mode();
            std::fs::set_permissions(&path, Permissions::from_mode(*mode)).unwrap();
            *mode = had;
        }
    }

    /// The names beside the row's folder. No run may change them.
    fn beside(&self) -> usize {
        let outer = self.outer.path();
        let count = |folder: &Path| std::fs::read_dir(folder).unwrap().count();
        count(outer) + count(&outer.join("else"))
    }

    fn entries(&self) -> Entries {
        let mut entries = BTreeMap::new();
        let mut folders = vec![self.inner.clone()];
        while let Some(folder) = folders.pop() {
            for entry in std::fs::read_dir(folder).unwrap() {
                let path = entry.unwrap().path();
                let found = match path.symlink_metadata().unwrap().file_type() {
                    kind if kind.is_symlink() => {
                        ('l', path.read_link().unwrap().into_os_string().into_vec())
                    }
                    kind if kind.is_file() => ('f', std::fs::read(&path).unwrap()),
                    kind if kind.is_dir() => {
                        folders.push(path.clone());
                        ('d', Vec::new())
                    }
                    _ => ('?', Vec::new()),
                };
                let name = path.strip_prefix(&self.inner).unwrap();
                entries.insert(name.as_os_str().as_bytes().to_vec(), found);
            }
        }
        entries
    }
}

/// What the folder must hold after the run: `before` with the row's changes.
fn changed(before: &Entries, changes: &[String]) -> Entries {
    let mut after = before.clone();
    for line in changes {
        match line.split(' ').collect::<Vec<_>>()[..] {
            ["file", name, text] => after.insert(unescaped(name), ('f', unescaped(text))),
            _ => panic!("change: {line}"),
        };
    }
    after
}

type Program = (ElabEnv, Vec<ElabResult>);

fn tool_source() -> (Vec<PathBuf>, String) {
    let found = discover_source_path(&tool()).expect("the tool exists");
    let source = std::fs::read_to_string(&found.canonical).expect("read the tool");
    let SourcePathKind::Isolated(root) = found.kind else {
        panic!("the tool is not a catalog package");
    };
    (root.into_iter().collect(), source)
}

/// Checks the tool the way `ken run` does.
fn checked_tool() -> Program {
    let (roots, source) = tool_source();
    let mut env = ElabEnv::new().expect("elaborator starts");
    let results = env
        .elaborate_isolated_ken_md_file_strict_v1(&roots, &source)
        .unwrap_or_else(|error| panic!("the tool does not check: {error:?}"));
    (env, results)
}

/// From here on `call` fails in this process with the error `number`, without doing
/// anything.
fn refuse(call: &str, number: i32) -> Result<(), String> {
    let call = match call {
        "ftruncate" => libc::SYS_ftruncate,
        "pwrite64" => libc::SYS_pwrite64,
        "pread64" => libc::SYS_pread64,
        "close" => libc::SYS_close,
        other => return Err(format!("call {other}")),
    };
    let step = |code: u32, value: u32, no: u8| libc::sock_filter {
        code: code as u16,
        jt: 0,
        jf: no,
        k: value,
    };
    // Loads the number of the call, and compares it.
    let mut filter = [
        step(libc::BPF_LD | libc::BPF_W | libc::BPF_ABS, 0, 0),
        step(
            libc::BPF_JMP | libc::BPF_JEQ | libc::BPF_K,
            u32::try_from(call).unwrap(),
            1,
        ),
        step(
            libc::BPF_RET | libc::BPF_K,
            libc::SECCOMP_RET_ERRNO | number as u32,
            0,
        ),
        step(libc::BPF_RET | libc::BPF_K, libc::SECCOMP_RET_ALLOW, 0),
    ];
    let program = libc::sock_fprog {
        len: filter.len() as u16,
        filter: filter.as_mut_ptr(),
    };
    // SAFETY: `program` points to `filter`, which lives until the kernel has copied it. The
    // filter holds for this forked child only.
    let done = unsafe {
        libc::prctl(libc::PR_SET_NO_NEW_PRIVS, 1, 0, 0, 0) == 0
            && libc::prctl(libc::PR_SET_SECCOMP, libc::SECCOMP_MODE_FILTER, &program) == 0
    };
    match done {
        true => Ok(()),
        false => Err(format!("seccomp: {}", std::io::Error::last_os_error())),
    }
}

/// Runs `main` of the checked program in this forked child, in `place`, with `streams` for
/// its standard streams.
fn run_row(program: Program, row: &Row, place: &Place, streams: [File; 3]) -> Result<i32, String> {
    std::env::set_current_dir(&place.inner).map_err(|error| error.to_string())?;
    for (file, stream) in streams.iter().zip(0..) {
        // SAFETY: both descriptors are open, and this process is a forked child whose
        // standard streams nothing else uses.
        if unsafe { libc::dup2(file.as_raw_fd(), stream) } != stream {
            return Err(std::io::Error::last_os_error().to_string());
        }
    }
    drop(streams);
    if row.stdout == Out::Closed {
        // SAFETY: nothing in this child uses descriptor 1 but the program.
        unsafe { libc::close(1) };
    }
    if let Some(size) = row.limit {
        let limit = libc::rlimit {
            rlim_cur: size,
            rlim_max: size,
        };
        // SAFETY: `limit` is a valid limit, and it holds for this forked child only. Without
        // the signal a write past the limit gives an error, as in the recorded runs.
        unsafe {
            libc::signal(libc::SIGXFSZ, libc::SIG_IGN);
            libc::setrlimit(libc::RLIMIT_FSIZE, &limit);
        }
    }
    for (call, number) in &place.faults {
        refuse(call, *number)?;
    }
    if let Some(most) = &row.most {
        return run_measured(row, place, most);
    }
    let (env, results) = program;
    let seen = ken_cli::run_elaborated_program_effect_observation(
        env,
        results,
        &row.args,
        &row.environment,
        place.inner.as_os_str().as_bytes(),
        &mut ken_interp::PosixHost::new(),
    )
    .map_err(|error| format!("run error: {error:?}"))?;
    if let Some(error) = &seen.terminal_error {
        return Err(format!("terminal error: {error:?}"));
    }
    // As the exit of `ken run` does.
    let _ = std::io::stdout().flush();
    Ok(seen.exit_status)
}

/// Checks and runs the tool with the function behind `ken run` itself, and writes to `most`
/// how many octets the run held at most, beyond what the checked tool takes. The function
/// that the other rows use also keeps a record of all that was read and written.
fn run_measured(row: &Row, place: &Place, most: &Path) -> Result<i32, String> {
    let (roots, source) = tool_source();
    let checked = Cell::new(0);
    let outcome = ken_cli::run_program_with_obligations(
        &source,
        ken_cli::SourceFormat::LiterateKen,
        &roots,
        &row.args,
        &row.environment,
        place.inner.as_os_str().as_bytes(),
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
fn check_rows(name: &str, rows: &[Row]) {
    assert!(!rows.is_empty(), "{name}: no rows");
    let failures = std::thread::scope(|scope| {
        let work = || {
            let started = Instant::now();
            let mut program = Some(checked_tool());
            eprintln!("{name}: checked: {:?}", started.elapsed());
            let run = |row| difference(&mut program, row);
            let failures: Vec<String> = rows.iter().filter_map(run).collect();
            eprintln!("{name}: {} rows: {:?}", rows.len(), started.elapsed());
            failures
        };
        let worker = std::thread::Builder::new().stack_size(STACK);
        let worker = worker.spawn_scoped(scope, work).unwrap();
        worker.join().expect("the row runner finished")
    });
    assert!(
        failures.is_empty(),
        "\n{} of {} differ\n{}",
        failures.len(),
        rows.len(),
        failures.join("\n")
    );
}

/// Checks the rows of this group of the fixture.
fn check_group(name: &str, group: &str) {
    check_part(name, group, 0, 1);
}

/// Checks one of `parts` parts of a group, counted from 0. A test of all the rows would take
/// too long.
fn check_part(name: &str, group: &str, part: usize, parts: usize) {
    let rows = gnu_rows().into_iter().filter(|row| row.group == group);
    let rows: Vec<Row> = rows.skip(part).step_by(parts).collect();
    check_rows(name, &rows);
}

/// What a pipe holds now. A child of another test may still have its other end, so there may
/// be no end to wait for.
fn waiting_text(pipe: std::io::PipeReader) -> Vec<u8> {
    // SAFETY: the descriptor is open.
    unsafe { libc::fcntl(pipe.as_raw_fd(), libc::F_SETFL, libc::O_NONBLOCK) };
    let mut text = vec![0; 65536];
    let mut pipe = pipe;
    let length = pipe.read(&mut text).unwrap_or(0);
    text.truncate(length);
    text
}

/// How a run differs from what `row` expects, if it does.
fn difference(program: &mut Option<Program>, row: &Row) -> Option<String> {
    let mut place = Place::new(row);
    let kept = tempfile::tempdir_in("/tmp").unwrap();
    let at = |name: &str| kept.path().join(name);
    let before = place.entries();
    std::fs::write(at("stdin"), &row.stdin).unwrap();
    // A pipe holds the messages, since a row may limit the size of files.
    let (messages, message_writer) = std::io::pipe().unwrap();
    // The child writes through its copy of this process's standard streams. Holding both
    // locks across the fork, with nothing buffered, means that no other thread holds one
    // in the child, which has only this thread and may take them again.
    let mut out_lock = std::io::stdout().lock();
    let err_lock = std::io::stderr().lock();
    let streams = [
        File::open(at("stdin")).unwrap(),
        match row.stdout {
            Out::Kept => File::create(at("stdout")).unwrap(),
            Out::Full => File::options().write(true).open("/dev/full").unwrap(),
            // The reader is dropped here.
            Out::Gone => File::from(OwnedFd::from(std::io::pipe().unwrap().1)),
            // The child closes it.
            Out::Closed => File::options().write(true).open("/dev/null").unwrap(),
        },
        File::from(OwnedFd::from(message_writer)),
    ];
    out_lock.flush().unwrap();
    place.swap_modes();
    // SAFETY: the child runs only the interpreter, which starts no thread and takes no
    // lock of the harness's but the two held here. It leaves through `_exit`, so it never
    // returns into the harness. glibc keeps the allocator usable in a forked child.
    let child = unsafe { libc::fork() };
    assert!(child >= 0, "fork: {}", std::io::Error::last_os_error());
    if child == 0 {
        let program = program.take().expect("the checked program");
        let ran = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            run_row(program, row, &place, streams)
        }));
        let code = match ran {
            Ok(Ok(code)) => code,
            Ok(Err(error)) => {
                let _ = std::fs::write(at("failure"), error);
                FAILED
            }
            Err(_) => FAILED,
        };
        // SAFETY: `_exit` ends the child at once, without unwinding.
        unsafe { libc::_exit(code) };
    }
    drop(streams);
    drop((out_lock, err_lock));
    let limit = if row.most.is_some() { MEASURED } else { ROW };
    let exit = wait_for(child, limit);
    // So that the folder can be read and removed.
    place.swap_modes();
    let after = place.entries();
    assert_eq!(place.beside(), 2, "{row:?} made an entry outside");
    let expected = changed(&before, &row.changes);
    let read = |name: &str| std::fs::read(at(name)).unwrap_or_default();
    let (gave, said) = (read("stdout"), waiting_text(messages));
    if exit == Some(row.exit) && gave == row.output && said == row.errors && after == expected {
        return None;
    }
    let short = |octets: &[u8]| octets[..octets.len().min(300)].escape_ascii().to_string();
    let args: Vec<String> = row.args.iter().map(|arg| short(arg)).collect();
    let differing: Vec<String> = after
        .iter()
        .filter(|(name, found)| expected.get(*name) != Some(*found))
        .map(|(name, (kind, text))| format!("{} {kind} \"{}\"", short(name), short(text)))
        .collect();
    Some(format!(
        "[{}] {args:?} given {:?}, stdin \"{}\" {}\n  gave     exit {exit:?}, \"{}\", stderr \"{}\", files {differing:?}\n  expected exit {}, \"{}\", stderr \"{}\", {:?}",
        row.group,
        row.given,
        short(&row.stdin),
        String::from_utf8_lossy(&read("failure")),
        short(&gave),
        short(&said),
        row.exit,
        short(&row.output),
        short(&row.errors),
        row.changes,
    ))
}

// The exit code of a child whose run did not come to an end of its own. No row expects it.
const FAILED: i32 = 99;

/// Waits for the child, and kills it after `limit`. None if it was killed.
fn wait_for(child: libc::pid_t, limit: Duration) -> Option<i32> {
    let started = Instant::now();
    let mut status: libc::c_int = 0;
    loop {
        // SAFETY: `child` is this process's own child and is waited for only here;
        // `status` is a valid out-pointer.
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
        std::thread::sleep(Duration::from_millis(2));
    }
}

/// AC-1. Promise class: normative compatibility vector. The commands of the frame, in four
/// parts.
#[test]
fn first_commands_of_the_frame_match_gnu() {
    check_group("first_commands_of_the_frame_match_gnu", "frame 1");
}

/// AC-1. Promise class: normative compatibility vector.
#[test]
fn second_commands_of_the_frame_match_gnu() {
    check_group("second_commands_of_the_frame_match_gnu", "frame 2");
}

/// AC-1. Promise class: normative compatibility vector.
#[test]
fn third_commands_of_the_frame_match_gnu() {
    check_group("third_commands_of_the_frame_match_gnu", "frame 3");
}

/// AC-1. Promise class: normative compatibility vector.
#[test]
fn fourth_commands_of_the_frame_match_gnu() {
    check_group("fourth_commands_of_the_frame_match_gnu", "frame 4");
}

/// AC-1. Promise class: normative compatibility vector. Which ordering options go together,
/// and which letters a refusal names.
#[test]
fn option_pairs_match_gnu() {
    check_group("option_pairs_match_gnu", "option pairs");
}

/// AC-1. Promise class: normative compatibility vector. How options are read, and which
/// refusal comes first.
#[test]
fn first_options_match_gnu() {
    check_part("first_options_match_gnu", "options", 0, 2);
}

/// AC-1. Promise class: normative compatibility vector. More of the rows of
/// `first_options_match_gnu`.
#[test]
fn second_options_match_gnu() {
    check_part("second_options_match_gnu", "options", 1, 2);
}

/// AC-1. Promise class: normative compatibility vector. `+N -M`, and what POSIXLY_CORRECT
/// and _POSIX2_VERSION change.
#[test]
fn old_keys_match_gnu() {
    check_group("old_keys_match_gnu", "old keys");
}

/// AC-1. Promise class: normative compatibility vector. The numbers of `-k`, `-S`,
/// `--parallel` and `--batch-size`, up to those that do not fit in 64 bits.
#[test]
fn numbers_in_options_match_gnu() {
    check_group("numbers_in_options_match_gnu", "numbers");
}

/// AC-1. Promise class: normative compatibility vector. Where a key begins and ends: blanks,
/// separators, octets past the end of a field, and a LF inside a line of `-z`.
#[test]
fn places_of_keys_match_gnu() {
    check_group("places_of_keys_match_gnu", "fields");
}

/// AC-1, AC-4. Promise class: normative compatibility vector. What a number, a size, a month
/// and a filtered text are worth.
#[test]
fn values_of_keys_match_gnu() {
    check_group("values_of_keys_match_gnu", "orders");
}

/// AC-1, AC-4. Promise class: normative compatibility vector. `-c` and `-C`.
#[test]
fn checks_match_gnu() {
    check_group("checks_match_gnu", "check");
}

/// AC-1. Promise class: normative compatibility vector. `-m`, also for inputs that are not in
/// order and for more inputs than GNU merges at once.
#[test]
fn merges_match_gnu() {
    check_group("merges_match_gnu", "merge");
}

/// AC-1, AC-3. Promise class: normative compatibility vector. Writes that fail: the message
/// tells whether the output fitted in GNU's buffer, and the file holds what was written
/// before. An input that is missing or cannot be read leaves the file as it was.
#[test]
fn first_failed_writes_match_gnu() {
    check_part("first_failed_writes_match_gnu", "output", 0, 2);
}

/// AC-1, AC-3. Promise class: normative compatibility vector. More of the rows of
/// `first_failed_writes_match_gnu`.
#[test]
fn second_failed_writes_match_gnu() {
    check_part("second_failed_writes_match_gnu", "output", 1, 2);
}

/// AC-2. Promise class: durable invariant.
///
/// MEASURED: how much more memory a run holds at most on 12 KiB than on 4 KiB, as octets
/// asked of the allocator beyond what the checked tool takes. CLAIMED: an octet of input costs
/// at most 1 KiB, the frame's bound. THE GAP: the lines have about 32 octets. Shorter ones
/// cost more for each octet, since every line has an entry of its own. That time grows as a
/// sort should is measured and stated in the tool's text, not tested, since other work on the
/// machine changes it.
#[test]
fn an_octet_of_input_costs_at_most_a_kib() {
    let sizes = [4, 12];
    let peaks = std::thread::scope(|scope| {
        let measured = sizes.map(|kib| scope.spawn(move || most_memory("-k2,2n -k1,1", kib)));
        measured.map(|peak| peak.join().unwrap())
    });
    eprintln!("peaks: {peaks:?}");
    let added = (sizes[1] - sizes[0]) * 1024;
    assert!(peaks[1] <= peaks[0] + added * 1024, "{peaks:?}");
}

/// The most memory that a run takes on so many KiB of lines `wNNNNN MMMMMMM ...` in an order
/// that the sort has to undo.
fn most_memory(args: &str, kib: usize) -> usize {
    let out = tempfile::tempdir_in("/tmp").unwrap();
    let most = out.path().join("most");
    let count = kib * 1024 / 32;
    // 7919 is a prime and larger than `count`, so each number comes once.
    let number = |at: usize| at * 7919 % count;
    let line = |number: usize| format!("w{:05} {number:07} abcdefghijklmnop\n", number % 97);
    let input: String = (0..count).map(|at| line(number(at))).collect();
    assert_eq!(input.len(), kib * 1024);
    let mut row = Row::new("", args)
        .reads(input)
        .prints((0..count).map(line).collect::<String>());
    row.most = Some(most.clone());
    check_rows("most_memory", &[row]);
    std::fs::read_to_string(most).unwrap().parse().unwrap()
}

/// Promise class: durable invariant. A line of 9,000 octets spans three reads and three
/// writes, and the lines around it stay whole.
#[test]
fn a_line_may_be_longer_than_a_read() {
    let long = "m".repeat(9_000);
    let rows = [
        Row::new("", "-")
            .reads(format!("z\n{long}\nb\n{long}a"))
            .prints(format!("b\n{long}\n{long}a\nz\n")),
        Row::new("", "-c").reads(format!("a\n{long}\nz")),
        Row::new("", "-c")
            .reads(format!("a\n{long}\n{}", &long[1..]))
            .fails(&format!("-:3: disorder: {}", &long[1..]))
            .exits(1),
    ];
    check_rows("a_line_may_be_longer_than_a_read", &rows);
}

/// Promise class: normative compatibility vector. GNU was recorded with only one failing
/// `close`, since its start needs the others; here every one fails. The last row has no input
/// file, so its first failing `close` that the tool sees is that of the output.
#[test]
fn a_file_that_does_not_close_is_reported() {
    let rows = [
        Row::new("", "f")
            .given("fault close EIO")
            .fails("close failed: f: Input/output error"),
        Row::new("", "-c s1")
            .given("fault close EIO")
            .fails("close failed: s1: Input/output error"),
        Row::new("", "-o O")
            .reads("b\na\n")
            .given("fault close EIO")
            .changes("file O a\\nb\\n")
            .fails("write error: Input/output error"),
    ];
    check_rows("a_file_that_does_not_close_is_reported", &rows);
}

/// Promise class: transition sentinel. APP-COREUTILS-SORT-DROP-IN gives the tool these options
/// and retires this test.
#[test]
fn options_of_the_second_part_are_refused() {
    let later = |args: &str, name: &str| {
        Row::new("", args).fails(&format!("option '{name}' is not supported yet"))
    };
    let rows = [
        later("-g f", "-g"),
        later("-ng f", "-g"),
        later("-R f", "-R"),
        later("-k1g f", "-g"),
        later("-k1,1nR f", "-R"),
        later("--general f", "--general-numeric-sort"),
        later("--random-sort f", "--random-sort"),
        later("--random-source=f s1", "--random-source"),
        later("--debug f", "--debug"),
        later("--files0-from=names", "--files0-from"),
        later("--sort=g f", "--sort=general-numeric"),
        later("--sort=random f", "--sort=random"),
    ];
    check_rows("options_of_the_second_part_are_refused", &rows);
}

/// Promise class: normative compatibility vector. The accepted divergences, as the tool's text
/// states them. Each row says what GNU does. Only a new decision on a divergence changes its
/// row.
#[test]
fn each_divergence_is_as_stated() {
    let row = |args: &str| Row::new("", args);
    let sorted = "a 10\na 9\nb 3\nc 2\n";
    let gone = |args: &str| row(args).into(Out::Gone).exits(2);
    let rows = [
        // GNU goes where these paths lead.
        row("/dev/null").fails("cannot read: /dev/null: Capability denied"),
        row("dir/../f").fails("cannot read: dir/../f: Capability denied"),
        row("-c dir/../f").fails("open failed: dir/../f: Capability denied"),
        row("-o dir/../O f").fails("open failed: dir/../O: Capability denied"),
        row("out")
            .given("link out ../else/x")
            .fails("cannot read: out: Capability denied"),
        row("-o out f")
            .given("link out ../else/x")
            .fails("open failed: out: Capability denied"),
        // GNU reads it. Both wait until its other end is open.
        row("p")
            .given("mkfifo p")
            .fails("read failed: p: Illegal seek"),
        // GNU writes to it.
        row("-o p f")
            .given("mkfifo p")
            .fails("p: error truncating: Invalid argument"),
        // GNU has emptied `f` by then.
        row("-m -o f f dir").fails("read failed: dir: Is a directory"),
        // GNU gives the limit of open files in a second line, and has the same words for
        // each number above that limit.
        row("--batch-size=18446744073709551616 f")
            .fails("--batch-size argument '18446744073709551616' too large"),
        row("--batch-size=18446744073709551615 f").prints(sorted),
        row("--batch-size=99999999999999999999 f")
            .fails("--batch-size argument '99999999999999999999' too large"),
        // GNU says so for a smaller number too if it does not get the memory.
        row("--parallel=18446744073709551616 f").fails("memory exhausted"),
        row("--parallel=18446744073709551615 f").prints(sorted),
        // GNU refuses it if so many percent of the memory do not fit in 64 bits.
        row("-S 18446744073709551615% f").prints(sorted),
        // GNU's address of the octet overflows, and it compares octets outside the line.
        row("-k1.18446744073709551615 f").prints(sorted),
        row("-k1.3,1.18446744073709551615 -s f").prints("a 10\nc 2\nb 3\na 9\n"),
        row("--version").prints("sort (Ken examples)\n"),
        row("-r --help -x").prints(HELP),
        // GNU is ended by SIGPIPE.
        gone("f"),
        // GNU reports `Bad file descriptor` and exits 2.
        row("f").into(Out::Closed),
    ];
    check_rows("each_divergence_is_as_stated", &rows);
}

const HELP: &str = "\
usage: sort [OPTION]... [FILE]...\n\
Write the lines of every FILE, sorted together, to standard output.\n\
With no FILE, or where FILE is -, read standard input.\n\
\n\
What is compared:\n\
\x20 -k, --key=F[.C][LETTERS][,F[.C][LETTERS]]  from field F, octet C, to\n\
\x20                                field F, octet C; LETTERS are bdfhiMnrV\n\
\x20 -t, --field-separator=C        fields end at C\n\
\x20 -b, --ignore-leading-blanks    leave out blanks at the start\n\
\x20 -d, --dictionary-order         only blanks, letters and digits\n\
\x20 -i, --ignore-nonprinting       only printable characters\n\
\x20 -f, --ignore-case              small letters as large ones\n\
\n\
The order:\n\
\x20 -n, --numeric-sort             by numbers\n\
\x20 -h, --human-numeric-sort       by numbers with a size letter, as 2K\n\
\x20 -M, --month-sort               by months, as JAN\n\
\x20 -V, --version-sort             with runs of digits as numbers\n\
\x20     --sort=WORD                numeric, human-numeric, month, version\n\
\x20 -r, --reverse                  the largest first\n\
\x20 -s, --stable                   lines with equal keys keep their order\n\
\n\
What is done:\n\
\x20 -c, --check                    say where the input is not in order\n\
\x20 -C, --check=quiet              the same by the exit code only\n\
\x20 -m, --merge                    merge sorted files\n\
\x20 -u, --unique                   keep the first of equal lines\n\
\x20 -o, --output=FILE              write to FILE\n\
\x20 -z, --zero-terminated          lines end with NUL\n\
\n\
Checked and otherwise without effect: -S, --buffer-size=SIZE,\n\
-T, --temporary-directory=DIR, --parallel=N, --batch-size=N,\n\
--compress-program=PROGRAM.\n\
\n\
\x20     --help                     print this text and exit\n\
\x20     --version                  print the version and exit\n\
";

/// Runs the tool through `ken run`, with the standard streams where the shell's
/// `redirection` puts them.
fn ken_run(args: &str, redirection: &str) -> (Option<i32>, String, String) {
    let place = Place::new(&Row::new("", ""));
    let out = tempfile::tempdir_in("/tmp").unwrap();
    let output = |name: &str| File::create(out.path().join(name)).unwrap();
    let mut command = Command::new("/bin/sh");
    command
        .args(["-c", &format!("exec \"$@\" {redirection}"), "sh"])
        .arg(env!("CARGO_BIN_EXE_ken"))
        .arg("run")
        .arg(tool().canonicalize().unwrap())
        .arg("--")
        .args(args.split(' '))
        .current_dir(&place.inner)
        .env_remove("RUST_MIN_STACK")
        .env_remove("POSIXLY_CORRECT")
        .env_remove("_POSIX2_VERSION")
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

/// AC-1. Promise class: normative compatibility vector. The tool as the command runs it.
/// The last run has a closed standard input, which reads as empty; GNU reports it and
/// exits 2.
#[test]
fn ken_run_gives_the_same() {
    std::thread::scope(|scope| {
        let checked = scope.spawn(|| ken_run("-c f", ""));
        let sorted = ken_run("-k2,2n f - s2", "<s1");
        let expected = "a\nb\nb\nb\nc\nd\nc 2\nb 3\na 9\na 10\n";
        assert_eq!(sorted, (Some(0), expected.to_owned(), String::new()));
        let message = "sort: f:2: disorder: a 10\n".to_owned();
        assert_eq!(checked.join().unwrap(), (Some(1), String::new(), message));
    });
    let closed = ken_run("-", "<&-");
    assert_eq!(closed, (Some(0), String::new(), String::new()));
}
