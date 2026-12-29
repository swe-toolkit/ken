//! APP-COREUTILS-TOUCH: `examples/touch/touch.ken.md`, checked and run.
//!
//! `fixtures/coreutils_touch/gnu.txt` has a tree of names with their times, the arguments,
//! and what GNU coreutils 9.7 `touch` gave for them in that tree with `LC_ALL=C` and
//! `TZ=UTC0`. No test runs a `touch` program. The test named `*_as_stated` pins the tool's
//! own answers and says what GNU does.
//!
//! Every row has a new folder and compares all of its entries before and after: the inode,
//! the kind, the mode, the contents, and both times to the nanosecond. So a row that names
//! no entry also says that nothing was made or changed.
//!
//! A time that is `now` lies between a reading of the coarse clock before the run and one of
//! the ordinary clock after it. The kernel stamps files from its coarse clock.
//!
//! A `ken run` of this tool spends most of its time checking it. So a row test checks the
//! tool once, forks, and runs the checked program in one child for each row, on the real
//! host, with the library function behind `ken run`.
#![cfg(target_os = "linux")]

use std::collections::{BTreeMap, BTreeSet};
use std::ffi::{CString, OsStr};
use std::fs::{File, Permissions};
use std::io::Write;
use std::os::fd::{AsRawFd, OwnedFd};
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::os::unix::fs::{symlink, FileTypeExt, MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use ken_elaborator::modules::{discover_source_path, SourcePathKind};
use ken_elaborator::{ElabEnv, ElabResult};

#[cfg(target_arch = "x86_64")]
#[path = "support/name_swap.rs"]
mod name_swap;

// One run of `ken run`. Checking the tool alone takes about 6 s of processor time.
const RUN: Duration = Duration::from_secs(300);

// One row in a forked child, without the checking.
const ROW: Duration = Duration::from_secs(120);

// The stack `ken run` gives its elaboration and evaluation thread
// (`CLI_ELABORATION_STACK_BYTES` in ken-cli's main.rs). Stated so that these rows run
// on what the command runs on, not on the harness's default.
const STACK: usize = 256 * 1024 * 1024;

const FIXTURE: &str = include_str!("fixtures/coreutils_touch/gnu.txt");

fn tool() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/touch/touch.ken.md")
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

/// Seconds since 1970 and the nanoseconds after them.
type Time = (i64, i64);

#[derive(Clone, Copy, Debug, PartialEq)]
enum Expected {
    /// A time during the run.
    Now,
    At(Time),
}

/// The access time and the modification time.
type Times = [Expected; 2];

/// Arguments and what must come of them. `<W>` is the folder in which the row runs.
#[derive(Clone, Debug)]
struct Row {
    group: &'static str,
    args: Vec<Vec<u8>>,
    environment: BTreeMap<&'static str, Vec<u8>>,
    umask: u32,
    /// What the folder has besides the tree of the fixture, and which system calls fail.
    given: Vec<String>,
    stdout: Out,
    output: Vec<u8>,
    errors: Vec<u8>,
    /// Entries of the tree with new times.
    set: BTreeMap<Vec<u8>, Times>,
    /// New empty files, with their modes.
    made: BTreeMap<Vec<u8>, (u32, Times)>,
    exit: i32,
}

impl Row {
    fn new(group: &'static str, args: &str) -> Row {
        let args = args.split(' ').filter(|arg| !arg.is_empty());
        Row {
            group,
            args: args.map(unescaped).collect(),
            environment: BTreeMap::from([("TZ", b"UTC0".to_vec())]),
            umask: 0o022,
            given: Vec::new(),
            stdout: Out::Kept,
            output: Vec::new(),
            errors: Vec::new(),
            set: BTreeMap::new(),
            made: BTreeMap::new(),
            exit: 0,
        }
    }

    fn given(mut self, step: &str) -> Row {
        self.given.push(step.to_owned());
        self
    }

    fn with(mut self, name: &'static str, value: &str) -> Row {
        self.environment.insert(name, value.into());
        self
    }

    fn prints(mut self, line: &str) -> Row {
        self.output.extend(format!("{line}\n").bytes());
        self
    }

    /// Exit 1, with this line on stderr after the tool's name.
    fn fails(mut self, line: &str) -> Row {
        self.errors.extend(format!("touch: {line}\n").bytes());
        self.exit = 1;
        self
    }

    fn sets(mut self, name: &str, times: Times) -> Row {
        self.set.insert(name.into(), times);
        self
    }

    fn makes(mut self, name: &str, times: Times) -> Row {
        self.made.insert(name.into(), (0o644, times));
        self
    }

    fn into(mut self, stdout: Out) -> Row {
        self.stdout = stdout;
        self
    }
}

/// Undoes the escapes of the fixture: `""`, `\\`, `\n`, `\s` for a space, `\x..`, and
/// `{x*3}` for `xxx`.
fn unescaped(text: &str) -> Vec<u8> {
    let mut octets = Vec::new();
    let mut rest = if text == "\"\"" { "" } else { text };
    while let Some(first) = rest.bytes().next() {
        if let Some((many, after)) = rest.strip_prefix('{').and_then(|rest| rest.split_once('}')) {
            let (part, count) = many.split_once('*').expect("a count");
            octets.extend(part.repeat(count.parse().unwrap()).bytes());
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
        let words: Vec<&str> = text.split(' ').collect();
        match (mark, &words[..]) {
            ("env", [name, value]) => {
                row.environment.insert(name, unescaped(value));
            }
            ("umask", [bits]) => row.umask = octal(bits),
            ("given", _) => row.given.push(text.to_owned()),
            ("!", _) => row.errors.extend([&unescaped(text)[..], b"\n"].concat()),
            ("set", [name, accessed, modified]) => {
                let times = [expected(accessed), expected(modified)];
                row.set.insert(unescaped(name), times);
            }
            ("made", [name, mode, accessed, modified]) => {
                let times = [expected(accessed), expected(modified)];
                row.made.insert(unescaped(name), (octal(mode), times));
            }
            ("exit", [code]) => row.exit = code.parse().unwrap(),
            _ => panic!("{line}"),
        }
    }
    rows
}

fn octal(digits: &str) -> u32 {
    u32::from_str_radix(digits, 8).unwrap()
}

fn expected(text: &str) -> Expected {
    match text {
        "now" => Expected::Now,
        text => Expected::At(time(text)),
    }
}

fn time(text: &str) -> Time {
    let (seconds, nanoseconds) = text.split_once('.').expect("nanoseconds");
    assert_eq!(nanoseconds.len(), 9, "{text}");
    (seconds.parse().unwrap(), nanoseconds.parse().unwrap())
}

/// Sets the times of the entry itself.
fn set_times(path: &Path, times: [Time; 2]) {
    let path = CString::new(path.as_os_str().as_bytes()).unwrap();
    let times = times.map(|(tv_sec, tv_nsec)| libc::timespec { tv_sec, tv_nsec });
    let itself = libc::AT_SYMLINK_NOFOLLOW;
    // SAFETY: `path` ends in a zero byte, and `times` holds two times.
    let done = unsafe { libc::utimensat(libc::AT_FDCWD, path.as_ptr(), times.as_ptr(), itself) };
    assert_eq!(done, 0, "{path:?}: {}", std::io::Error::last_os_error());
}

fn clock(which: libc::clockid_t) -> Time {
    let mut now = libc::timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    // SAFETY: `now` is a valid place for the answer.
    assert_eq!(unsafe { libc::clock_gettime(which, &mut now) }, 0);
    (now.tv_sec, now.tv_nsec)
}

/// An entry's inode, mode with its kind, size, and both times. The size of a directory is
/// left out, since it belongs to the file system.
#[derive(Clone, Debug, PartialEq)]
struct Entry {
    inode: u64,
    mode: u32,
    size: u64,
    times: [Time; 2],
}

fn entry(path: &Path) -> Entry {
    let found = path.symlink_metadata().unwrap();
    Entry {
        inode: found.ino(),
        mode: found.mode(),
        size: if found.is_dir() { 0 } else { found.len() },
        times: [
            (found.atime(), found.atime_nsec()),
            (found.mtime(), found.mtime_nsec()),
        ],
    }
}

/// A new folder with two in it: `<W>`, which has the tree of the fixture and what the row
/// gives, and `else`, which has one file. Links that lead out of `<W>` lead there.
struct Place {
    outer: tempfile::TempDir,
    inner: PathBuf,
    names: Vec<Vec<u8>>,
    contents: Vec<(PathBuf, Vec<u8>)>,
    times: Vec<(PathBuf, [Time; 2])>,
    modes: Vec<(PathBuf, u32)>,
    faults: Vec<(String, i32)>,
}

impl Place {
    fn new(given: &[String]) -> Place {
        let outer = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
        let inner = outer.path().canonicalize().unwrap().join("w");
        std::fs::create_dir(&inner).unwrap();
        std::fs::create_dir(outer.path().join("else")).unwrap();
        std::fs::write(outer.path().join("else/f"), "E").unwrap();
        let mut place = Place {
            outer,
            inner,
            names: vec![b".".to_vec()],
            contents: Vec::new(),
            times: Vec::new(),
            modes: Vec::new(),
            faults: Vec::new(),
        };
        let tree = FIXTURE.lines().filter_map(|line| line.strip_prefix("+ "));
        tree.for_each(|line| place.make(line));
        given.iter().for_each(|step| place.make(step));
        // The last times are set first, since a new name changes those of its folder.
        for (path, times) in &place.times {
            set_times(path, *times);
        }
        for (path, mode) in place.modes.iter().filter(|(path, _)| !path.is_dir()) {
            std::fs::set_permissions(path, Permissions::from_mode(*mode)).unwrap();
        }
        place
    }

    fn path(&self, name: &[u8]) -> PathBuf {
        self.inner.join(OsStr::from_bytes(name))
    }

    /// Makes what a line of the tree or of `given` names, always in `<W>`. Modes and times
    /// are only noted, and so is a system call that fails.
    fn make(&mut self, line: &str) {
        let words: Vec<&str> = line.split(' ').collect();
        let path = |name: &str| self.path(&unescaped(name));
        match words[..] {
            ["dir", name] => std::fs::create_dir(path(name)).unwrap(),
            ["file", name, text] => {
                std::fs::write(path(name), unescaped(text)).unwrap();
                self.contents.push((path(name), unescaped(text)));
            }
            ["link", name, text] => {
                symlink(OsStr::from_bytes(&unescaped(text)), path(name)).unwrap()
            }
            ["fifo", name] => {
                let path = CString::new(path(name).into_os_string().into_vec()).unwrap();
                // SAFETY: `path` ends in a zero byte.
                assert_eq!(unsafe { libc::mkfifo(path.as_ptr(), 0o644) }, 0);
            }
            ["chmod", mode, name] => return self.modes.push((path(name), octal(mode))),
            ["times", name, accessed, modified] => {
                let times = [time(accessed), time(modified)];
                return self.times.push((path(name), times));
            }
            ["fault", call, number] => {
                return self.faults.push((call.to_owned(), number.parse().unwrap()));
            }
            _ => panic!("given: {line}"),
        }
        self.names.push(unescaped(words[1]));
    }

    /// Gives each folder its noted mode, and notes the one that it had. So this closes a
    /// folder before a run, and opens it again after.
    fn swap_folder_modes(&mut self) {
        for (path, mode) in self.modes.iter_mut().filter(|(path, _)| path.is_dir()) {
            let had = path.metadata().unwrap().mode();
            std::fs::set_permissions(&path, Permissions::from_mode(*mode)).unwrap();
            *mode = had;
        }
    }

    /// The entries of the tree. Nothing is read but their attributes, so no time moves.
    fn known(&self) -> BTreeMap<Vec<u8>, Entry> {
        let one = |name: &Vec<u8>| (name.clone(), entry(&self.path(name)));
        self.names.iter().map(one).collect()
    }

    /// The names that are not in the tree. This reads the folders.
    fn new_names(&self) -> BTreeSet<Vec<u8>> {
        let mut names = BTreeSet::new();
        let mut folders = vec![self.inner.clone()];
        while let Some(folder) = folders.pop() {
            for found in std::fs::read_dir(folder).unwrap() {
                let path = found.unwrap().path();
                if path.symlink_metadata().unwrap().is_dir() {
                    folders.push(path.clone());
                }
                let name = path.strip_prefix(&self.inner).unwrap();
                names.insert(name.as_os_str().as_bytes().to_vec());
            }
        }
        self.names.iter().for_each(|name| {
            names.remove(name);
        });
        names
    }

    /// Whether the files of the tree still hold what they held.
    fn contents_kept(&self) -> bool {
        self.contents.iter().all(|(path, text)| {
            let mode = path.metadata().unwrap().mode();
            std::fs::set_permissions(path, Permissions::from_mode(0o600)).unwrap();
            let kept = std::fs::read(path).unwrap() == *text;
            std::fs::set_permissions(path, Permissions::from_mode(mode)).unwrap();
            kept
        })
    }

    /// The text with the folder in the place of its mark.
    fn filled(&self, text: &[u8]) -> Vec<u8> {
        let mut octets = Vec::new();
        let mut rest = text;
        while let Some(first) = rest.first() {
            if let Some(after) = rest.strip_prefix(b"<W>") {
                octets.extend(self.inner.as_os_str().as_bytes());
                rest = after;
            } else {
                octets.push(*first);
                rest = &rest[1..];
            }
        }
        octets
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

/// From here on `call` fails in this process with the error `number`, without doing
/// anything.
fn refuse(call: &str, number: i32) -> Result<(), String> {
    let calls: &[libc::c_long] = match call {
        "utimensat" => &[libc::SYS_utimensat],
        other => return Err(format!("call {other}")),
    };
    let step = |code: u32, value: u32, no: u8| libc::sock_filter {
        code: code as u16,
        jt: 0,
        jf: no,
        k: value,
    };
    // Loads the number of the call, and then compares it with each of `calls`.
    let mut filter = vec![step(libc::BPF_LD | libc::BPF_W | libc::BPF_ABS, 0, 0)];
    for call in calls {
        filter.push(step(
            libc::BPF_JMP | libc::BPF_JEQ | libc::BPF_K,
            u32::try_from(*call).unwrap(),
            1,
        ));
        let refusal = libc::SECCOMP_RET_ERRNO | number as u32;
        filter.push(step(libc::BPF_RET | libc::BPF_K, refusal, 0));
    }
    filter.push(step(
        libc::BPF_RET | libc::BPF_K,
        libc::SECCOMP_RET_ALLOW,
        0,
    ));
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
fn run_row(
    (env, results): Program,
    row: &Row,
    place: &Place,
    streams: [File; 3],
) -> Result<i32, String> {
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
    let variables = row.environment.iter();
    let environment: Vec<(Vec<u8>, Vec<u8>)> = variables
        .map(|(name, value)| (name.as_bytes().to_vec(), place.filled(value)))
        .collect();
    let args: Vec<Vec<u8>> = row.args.iter().map(|arg| place.filled(arg)).collect();
    // SAFETY: `umask` cannot fail, and this process is a forked child.
    unsafe { libc::umask(row.umask) };
    for (call, number) in &place.faults {
        refuse(call, *number)?;
    }
    let seen = ken_cli::run_elaborated_program_effect_observation(
        env,
        results,
        &args,
        &environment,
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
    let rows = gnu_rows().into_iter();
    let rows: Vec<Row> = rows.filter(|row| row.group == group).collect();
    check_rows(name, &rows);
}

/// What a run gave: the exit code, or why there is none, and both streams.
struct Seen {
    exit: Result<i32, String>,
    output: Vec<u8>,
    errors: Vec<u8>,
}

/// Runs the program once for `row` in `place`, in a child process.
fn run(program: &mut Option<Program>, row: &Row, place: &Place) -> Seen {
    let kept = tempfile::tempdir_in("/tmp").unwrap();
    let at = |name: &str| kept.path().join(name);
    // The child writes through its copy of this process's standard streams. Holding both
    // locks across the fork, with nothing buffered, means that no other thread holds one
    // in the child, which has only this thread and may take them again.
    let mut out_lock = std::io::stdout().lock();
    let err_lock = std::io::stderr().lock();
    let streams = [
        File::open("/dev/null").unwrap(),
        match row.stdout {
            Out::Kept => File::create(at("stdout")).unwrap(),
            Out::Full => File::options().write(true).open("/dev/full").unwrap(),
            // The reader is dropped here.
            Out::Gone => File::from(OwnedFd::from(std::io::pipe().unwrap().1)),
            // The child closes it.
            Out::Closed => File::options().write(true).open("/dev/null").unwrap(),
        },
        File::create(at("stderr")).unwrap(),
    ];
    out_lock.flush().unwrap();
    // SAFETY: the child runs only the interpreter, which starts no thread and takes no
    // lock of the harness's but the two held here. It leaves through `_exit`, so it never
    // returns into the harness. glibc keeps the allocator usable in a forked child.
    let child = unsafe { libc::fork() };
    assert!(child >= 0, "fork: {}", std::io::Error::last_os_error());
    if child == 0 {
        let program = program.take().expect("the checked program");
        let ran = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            run_row(program, row, place, streams)
        }));
        // So that the result can be read, whatever umask the row had.
        // SAFETY: `umask` cannot fail.
        unsafe { libc::umask(0o022) };
        let (name, text) = match ran {
            Ok(Ok(code)) => ("code", code.to_string()),
            Ok(Err(error)) => ("failure", error),
            Err(_) => ("failure", "panic".to_owned()),
        };
        let _ = std::fs::write(at(name), text);
        // SAFETY: `_exit` ends the child at once, without unwinding.
        unsafe { libc::_exit(0) };
    }
    drop(streams);
    drop((out_lock, err_lock));
    wait_for(child, ROW);
    let read = |name: &str| std::fs::read(at(name)).unwrap_or_default();
    let code = String::from_utf8(read("code")).unwrap().parse();
    Seen {
        exit: code.map_err(|_| String::from_utf8_lossy(&read("failure")).into_owned()),
        output: read("stdout"),
        errors: read("stderr"),
    }
}

/// The time that the file system keeps when it is asked for `wanted`. One that it cannot
/// hold becomes the nearest that it can.
fn kept_time(place: &Place, wanted: Time) -> Time {
    if (0..1 << 31).contains(&wanted.0) {
        return wanted;
    }
    let probe = place.outer.path().join("probe");
    std::fs::write(&probe, "").unwrap();
    set_times(&probe, [wanted, wanted]);
    let kept = entry(&probe).times[1];
    std::fs::remove_file(probe).unwrap();
    kept
}

/// How a run differs from what `row` expects, if it does.
fn difference(program: &mut Option<Program>, row: &Row) -> Option<String> {
    let mut place = Place::new(&row.given);
    let outside = |place: &Place| {
        let at = |name: &str| entry(&place.outer.path().join(name));
        (at("else"), at("else/f"))
    };
    let (before, before_outside) = (place.known(), outside(&place));
    place.swap_folder_modes();
    let start = clock(libc::CLOCK_REALTIME_COARSE);
    let seen = run(program, row, &place);
    let end = clock(libc::CLOCK_REALTIME);
    place.swap_folder_modes();
    let after = place.known();
    let new = place.new_names();
    let is = |found: Time, expected: Expected| match expected {
        Expected::Now => start <= found && found <= end,
        Expected::At(wanted) => found == kept_time(&place, wanted),
    };
    let are = |found: &Entry, expected: Times| {
        is(found.times[0], expected[0]) && is(found.times[1], expected[1])
    };

    let mut wrong = Vec::new();
    for (name, was) in &before {
        let is_now = &after[name];
        let same_file = (is_now.inode, is_now.mode, is_now.size) == (was.inode, was.mode, was.size);
        let has_new = new.iter().any(|new| folder_of(new) == &name[..]);
        let is_link = was.mode & libc::S_IFMT == libc::S_IFLNK;
        let times_right = match row.set.get(name) {
            Some(times) => are(is_now, *times),
            // A new name changes the time of its folder.
            None if has_new => is_now.times[0] == was.times[0],
            // The access time of a link moves when it is followed.
            None if is_link => is_now.times[1] == was.times[1],
            None => is_now.times == was.times,
        };
        if !same_file || !times_right {
            wrong.push(format!("{}: {is_now:?}", name.escape_ascii()));
        }
    }
    for name in &new {
        let found = entry(&place.path(name));
        let right = row.made.get(name).is_some_and(|(mode, times)| {
            found.mode == libc::S_IFREG | mode && found.size == 0 && are(&found, *times)
        });
        if !right {
            wrong.push(format!("new {}: {found:?}", name.escape_ascii()));
        }
    }
    for name in row.set.keys().filter(|name| !before.contains_key(*name)) {
        wrong.push(format!("{} is not in the tree", name.escape_ascii()));
    }
    for name in row.made.keys().filter(|name| !new.contains(*name)) {
        wrong.push(format!("{} was not made", name.escape_ascii()));
    }
    if !place.contents_kept() {
        wrong.push("a file lost its contents".to_owned());
    }
    if outside(&place) != before_outside {
        wrong.push("something outside changed".to_owned());
    }
    let texts_right =
        seen.output == place.filled(&row.output) && seen.errors == place.filled(&row.errors);
    if wrong.is_empty() && texts_right && seen.exit == Ok(row.exit) {
        return None;
    }
    let short = |octets: &[u8]| octets[..octets.len().min(300)].escape_ascii().to_string();
    let args: Vec<String> = row.args.iter().map(|arg| short(arg)).collect();
    Some(format!(
        "[{}] {args:?} with {:?}, umask {:o}, given {:?}\n  gave     exit {:?}, \"{}\", stderr \"{}\", wrong {wrong:?}\n  expected exit {}, \"{}\", stderr \"{}\", set {:?}, made {:?}",
        row.group,
        row.environment,
        row.umask,
        row.given,
        seen.exit,
        short(&seen.output),
        short(&seen.errors),
        row.exit,
        short(&row.output),
        short(&row.errors),
        row.set,
        row.made,
    ))
}

/// The folder in which a name of the tree lies.
fn folder_of(name: &[u8]) -> &[u8] {
    match name.iter().rposition(|octet| *octet == b'/') {
        Some(slash) => &name[..slash],
        None => b".",
    }
}

/// Waits for the child, and kills it after `limit`.
fn wait_for(child: libc::pid_t, limit: Duration) {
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
        if started.elapsed() > limit {
            // SAFETY: the child has not been reaped, so the id is still its own.
            unsafe { libc::kill(child, libc::SIGKILL) };
        }
        std::thread::sleep(Duration::from_millis(2));
    }
}

/// AC-1. Promise class: normative compatibility vector. Files of every kind, new files with
/// the umask, `-c`, and the errors of the kernel with the message that names the step.
#[test]
fn files_match_gnu() {
    check_group("files_match_gnu", "files");
}

/// AC-1, AC-5. Promise class: normative compatibility vector. `-h` and links that are
/// followed.
#[test]
fn links_match_gnu() {
    check_group("links_match_gnu", "links");
}

/// AC-1, AC-5. Promise class: normative compatibility vector. `-a`, `-m`, `--time`, `-r`,
/// and which of several sources counts.
#[test]
fn the_time_that_is_set_matches_gnu() {
    check_group("the_time_that_is_set_matches_gnu", "which time");
}

/// AC-1. Promise class: normative compatibility vector. How options are read, and which
/// refusal comes first.
#[test]
fn options_match_gnu() {
    check_group("options_match_gnu", "options");
}

/// AC-1. Promise class: normative compatibility vector. The operand of `-t`.
#[test]
fn stamps_match_gnu() {
    check_group("stamps_match_gnu", "stamps");
}

/// AC-1, AC-5. Promise class: normative compatibility vector. Stamps outside the years 2000
/// to 2099. The calendar takes about a second for a year late in its 400, so these rows
/// stand by themselves.
#[test]
fn stamps_of_other_centuries_match_gnu() {
    check_group(
        "stamps_of_other_centuries_match_gnu",
        "stamps far from 2000",
    );
}

/// AC-1. Promise class: normative compatibility vector. `-d @N` with its sign, its fraction
/// and its range.
#[test]
fn seconds_match_gnu() {
    check_group("seconds_match_gnu", "seconds");
}

/// AC-1. Promise class: normative compatibility vector. The zone in the operand of `-d`, and
/// the variable `TZ` where it does not matter.
#[test]
fn zones_match_gnu() {
    check_group("zones_match_gnu", "zones");
}

/// AC-1. Promise class: normative compatibility vector. Calendar dates and times for `-d`,
/// and what GNU refuses too.
#[test]
fn dates_match_gnu() {
    check_group("dates_match_gnu", "dates");
}

const NOW: Times = [Expected::Now, Expected::Now];

fn both(seconds: i64) -> Times {
    [Expected::At((seconds, 0)); 2]
}

/// Promise class: normative compatibility vector, for what the tool itself says. The page
/// states each of these differences from GNU.
#[test]
fn each_divergence_is_as_stated() {
    let row = |args: &str| Row::new("", args);
    let refused = |date: &str| {
        let given = String::from_utf8(unescaped(date)).unwrap();
        let line = format!("invalid date format '{given}'");
        Row::new("", &format!("-d {date} f")).fails(&line)
    };
    let zone = "unsupported time zone TZ='EST5' for a date without a zone";
    let output = "cannot set the times of standard output";
    let mut rows = vec![
        // GNU sets the times of the file that is standard output.
        row("-").fails(output),
        row("-c -").fails(output),
        row("-- -").fails(output),
        row("-h -").fails(output),
        row("f - g").fails(output).sets("f", NOW).sets("g", NOW),
        row("./-").makes("-", NOW),
        // GNU reads the date and, if it is a relative one, adds it to the times of `g`.
        row("-d @5 -r g f").fails("invalid date format '@5'"),
        row("-d 1\\sday -r g f").fails("invalid date format '1 day'"),
        row("-r g -d 1\\sday f").fails("invalid date format '1 day'"),
        row("-d @5 -r none f").fails("invalid date format '@5'"),
        // GNU converts these from the zone EST5.
        row("-t 202001020304 f").with("TZ", "EST5").fails(zone),
        row("-d 2020-01-02 f").with("TZ", "EST5").fails(zone),
        row("-d 2020-01-02T03:04:05 f")
            .with("TZ", "EST5")
            .fails(zone),
        // GNU takes the first word for a date, with a warning.
        row("01020304 f")
            .with("_POSIX2_VERSION", "199209")
            .makes("01020304", NOW)
            .sets("f", NOW),
        // GNU goes where these paths lead.
        row("<W>/f").fails("cannot touch '<W>/f': Capability denied"),
        row("<W>/new").fails("cannot touch '<W>/new': Capability denied"),
        row("d/../f").fails("cannot touch 'd/../f': Capability denied"),
        row("../else/").fails("cannot touch '../else/': Capability denied"),
        row("-c <W>/f").fails("setting times of '<W>/f': Capability denied"),
        row("-c ../none").fails("setting times of '../none': Capability denied"),
        row("-h ../else/f").fails("setting times of '../else/f': Capability denied"),
        row("-r <W>/g f").fails("failed to get attributes of '<W>/g': Capability denied"),
        row("-h -r ../else/f f")
            .fails("failed to get attributes of '../else/f': Capability denied"),
        row("out")
            .given("link out ../else/f")
            .fails("cannot touch 'out': Capability denied"),
        row("out")
            .given("link out ../else/new")
            .fails("cannot touch 'out': Capability denied"),
        row("-r out f")
            .given("link out ../else/f")
            .fails("failed to get attributes of 'out': Capability denied"),
        // GNU says `setting times of 's'` here. `f` is a file.
        row("s")
            .given("link s f/")
            .fails("cannot touch 's': Not a directory"),
        // The two texts are the tool's own. `--help` is in `ken_run_gives_the_same`.
        row("--version").prints("touch (Ken examples)"),
        row("--vers f").prints("touch (Ken examples)"),
        // GNU says this too.
        row("--version")
            .into(Out::Full)
            .fails("write error: No space left on device"),
        // GNU is ended by SIGPIPE.
        row("--version")
            .into(Out::Gone)
            .fails("write error: Broken pipe"),
        // GNU reports `Bad file descriptor` and exits 1.
        row("--version").into(Out::Closed),
    ];
    let mut unset = row("-t 202001020304 f").sets("f", both(1577934240));
    unset.environment.remove("TZ");
    rows.push(unset);
    // GNU reads each of these.
    let others = [
        "now",
        "yesterday",
        "\"\"",
        "20200102",
        "2020-01-02\\stomorrow",
        "2\\sJan\\s2020",
        "20-01-02",
        "10000-01-01",
        "2020-001-02",
        "2020-01-02t03:04",
        "2020-01-02T\\s03:04",
        "2020-01-02\\s3am",
        "2020-01-02z",
        "2020-01-02\\sGMT",
        "2020-01-02T03:04+2",
        "2020-01-02T03:04+02:0",
        "2020-01-02T03:04Z+02",
        "2020-01-02\\sZ\\s03:04",
        "@-\\s5",
        "@--5",
        "2020-01-02x",
        "-",
    ];
    rows.extend(others.map(refused));
    check_rows("each_divergence_is_as_stated", &rows);
}

/// Days from 1970-01-01 to the first of January of `year`.
fn days_before(year: i64) -> i64 {
    let leap = |year: &i64| year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    (1970..year)
        .map(|year| if leap(&year) { 366 } else { 365 })
        .sum()
}

/// AC-1. Promise class: durable invariant. A stamp without a year is one of this year. The
/// fixture cannot hold its answer. GNU gave the same on the day the rows were recorded.
#[test]
fn a_stamp_without_a_year_is_of_this_year() {
    let this_year = || {
        let (now, _) = clock(libc::CLOCK_REALTIME);
        (1970..)
            .find(|year| days_before(year + 1) * 86_400 > now)
            .unwrap()
    };
    // The year may end while the rows run. Then the second try is in the new one.
    for last in [false, true] {
        let year = this_year();
        let at = |second: i64| days_before(year) * 86_400 + second;
        let rows = [
            Row::new("", "-t 01020304.05 f").sets("f", both(at(86_400 + 3 * 3_600 + 4 * 60 + 5))),
            Row::new("", "-t 01010000 f").sets("f", both(at(0))),
            Row::new("", "-t 01312359.60 f").sets("f", both(at(31 * 86_400))),
        ];
        let run = || check_rows("a_stamp_without_a_year_is_of_this_year", &rows);
        match std::panic::catch_unwind(run) {
            Ok(()) => return,
            // A failure counts only if the year is still the one of the rows.
            Err(failure) if last || this_year() == year => std::panic::resume_unwind(failure),
            Err(_) => {}
        }
    }
}

/// `ken run` itself, in `<W>` of `place`: exit code, output and messages.
/// With `preload`, the program runs with this library loaded first.
fn ken_run(place: &Place, args: &[&str], preload: Option<&Path>) -> (Option<i32>, String, String) {
    let kept = tempfile::tempdir_in("/tmp").unwrap();
    let at = |name: &str| kept.path().join(name);
    let mut run = Command::new(env!("CARGO_BIN_EXE_ken"));
    if let Some(library) = preload {
        run.env("LD_PRELOAD", library);
    }
    let mut run = run
        .arg("run")
        .arg(tool().canonicalize().unwrap())
        .arg("--")
        .args(args)
        .env("LC_ALL", "C")
        .env("TZ", "UTC0")
        .current_dir(&place.inner)
        .stdin(Stdio::null())
        .stdout(File::create(at("stdout")).unwrap())
        .stderr(File::create(at("stderr")).unwrap())
        .spawn()
        .unwrap();
    let started = Instant::now();
    let status = loop {
        if let Some(status) = run.try_wait().unwrap() {
            break status;
        }
        if started.elapsed() > RUN {
            let _ = run.kill();
            panic!("ken run took more than {RUN:?}");
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    let read = |name: &str| std::fs::read_to_string(at(name)).unwrap();
    (status.code(), read("stdout"), read("stderr"))
}

/// Promise class: durable invariant. `ken run` gives what the row tests compare, and
/// `--help` ends a run before anything is made.
#[test]
fn ken_run_gives_the_same() {
    let place = Place::new(&[]);
    let before = place.known();
    let (code, output, errors) = ken_run(&place, &["--help", "new"], None);
    assert_eq!((code, &errors[..]), (Some(0), ""));
    assert!(output.starts_with("usage: touch "), "{output}");
    assert_eq!(place.known(), before);

    let args = ["-d", "2020-01-02 03:04:05.5 +02:00", "none/a", "f", "d/new"];
    let (code, output, errors) = ken_run(&place, &args, None);
    assert_eq!((code, &output[..]), (Some(1), ""));
    assert_eq!(
        errors,
        "touch: cannot touch 'none/a': No such file or directory\n"
    );
    for name in ["f", "d/new"] {
        let times = entry(&place.path(name.as_bytes())).times;
        assert_eq!(times, [(1_577_927_045, 500_000_000); 2], "{name}");
    }
    assert_eq!(place.new_names(), BTreeSet::from([b"d/new".to_vec()]));
}

/// A library that acts at the program's own system calls (see `support/name_swap.rs`).
#[cfg(target_arch = "x86_64")]
fn library(folder: &Path, before: &str) -> PathBuf {
    let (source, library) = (folder.join("preload.c"), folder.join("preload.so"));
    let start = "#define _GNU_SOURCE\n#include <errno.h>\n#include <fcntl.h>\n\
                 #include <stdio.h>\n#include <unistd.h>\n";
    let functions = name_swap::functions(before, "");
    std::fs::write(&source, format!("{start}{functions}")).unwrap();
    let mut cc = Command::new("cc");
    cc.args(["-shared", "-fPIC", "-o"])
        .args([&library, &source]);
    assert!(cc.status().unwrap().success(), "compile preload.c");
    library
}

/// AC-3. Promise class: durable invariant.
///
/// MEASURED: the two times in every `utimensat` call of `ken run` that names a path.
/// CLAIMED: the tool makes one request for each file, "now" is left to the kernel's clock in
/// it, and a time that was not asked for is left alone. So a user who may write a file of
/// somebody else can touch it.
/// THE GAP: no row has a file of another owner, since a test has one user.
#[cfg(target_arch = "x86_64")]
#[test]
fn now_is_left_to_the_kernel() {
    // `ken` marks its own store of checked modules as used, by a call without a path.
    const SHOWN: &str = r#"if (sets_times && path)
        dprintf(2, "%ld %ld, %ld %ld\n", (long)times[0].tv_sec, times[0].tv_nsec,
                (long)times[1].tv_sec, times[1].tv_nsec);"#;
    let made = tempfile::tempdir().unwrap();
    let library = library(made.path(), SHOWN);
    let (now, left) = (libc::UTIME_NOW, libc::UTIME_OMIT);
    for (args, expected) in [
        (&["f", "new"][..], format!("0 {now}, 0 {now}\n").repeat(2)),
        (&["-a", "f"], format!("0 {now}, 0 {left}\n")),
        (
            &["-hm", "-d", "@5.5", "lf"],
            format!("0 {left}, 5 500000000\n"),
        ),
    ] {
        let ran = ken_run(&Place::new(&[]), args, Some(&library));
        assert_eq!(ran, (Some(0), String::new(), expected), "{args:?}");
    }
}

/// AC-5. Promise class: durable invariant.
///
/// MEASURED: another process makes `late` with contents right before the call with which the
/// tool would make it. CLAIMED: the tool keeps that file and only sets its times. THE GAP:
/// one point of the run; the call is exclusive, so there is no later one.
#[cfg(target_arch = "x86_64")]
#[test]
fn a_file_that_appears_meanwhile_is_kept() {
    const MADE: &str = r#"if (call == SYS_openat && (flags & O_CREAT) && !strcmp(path, "late")) {
        int file = syscall(SYS_openat, AT_FDCWD, "late", O_WRONLY | O_CREAT | O_EXCL, 0600L, 0L,
                           (long)OURS);
        dprintf(2, "made %d\n", file >= 0 && write(file, "kept", 4) == 4);
        close(file);
    }"#;
    let made = tempfile::tempdir().unwrap();
    let library = library(made.path(), MADE);
    let place = Place::new(&[]);
    let ran = ken_run(&place, &["-d", "@5", "late"], Some(&library));
    assert_eq!(ran, (Some(0), String::new(), "made 1\n".to_owned()));
    let late = place.path(b"late");
    let found = entry(&late);
    assert_eq!((found.times, found.mode & 0o777), ([(5, 0); 2], 0o600));
    assert_eq!(std::fs::read(late).unwrap(), b"kept");
}
