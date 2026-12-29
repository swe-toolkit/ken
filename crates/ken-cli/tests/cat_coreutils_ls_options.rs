//! APP-COREUTILS-LS-LONG-AND-ORDER, APP-COREUTILS-LS-COLUMNS and
//! APP-COREUTILS-LS-NAMES-THAT-LOOK-MARKED: `examples/ls/ls.ken.md`, checked and run with its
//! options.
//!
//! `fixtures/coreutils_ls/gnu.txt`, `layout.txt` and `marks.txt` have trees, commands, and what
//! GNU coreutils 9.7 `ls` gave for them with `LC_ALL=C` and `TZ=UTC`. No test runs an `ls`
//! program. The tests named `*_as_stated` pin the tool's own answers and say what GNU does.
//!
//! What a test cannot set, it states: owners, inode numbers, blocks, the size of a directory,
//! three of the four times, devices, and the time of the clock. `files.c` is a library that
//! stands before the C library and puts the stated values in the answers of the system. It
//! stood before GNU `ls` when the rows were recorded. The accounts are those of `accounts.c`,
//! which the test of `id` uses too. So no row depends on the machine or on the file system.
//!
//! A `ken run` of this tool spends most of its time checking it. So a row test starts itself
//! again behind the two libraries, checks the tool once, forks, and runs the checked program in
//! one child for each row, on the real host, with the library function behind `ken run`.
#![cfg(target_os = "linux")]

use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsStr;
use std::fs::{File, Permissions};
use std::io::{Read, Write};
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{symlink, FileTypeExt, MetadataExt, PermissionsExt};
use std::os::unix::net::UnixListener;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use ken_elaborator::modules::{discover_source_path, SourcePathKind};
use ken_elaborator::{ElabEnv, ElabResult};

// One row in a forked child, without the checking.
const ROW: Duration = Duration::from_secs(150);

// The stack `ken run` gives its elaboration and evaluation thread
// (`CLI_ELABORATION_STACK_BYTES` in ken-cli's main.rs). Stated so that these rows run
// on what the command runs on, not on the harness's default.
const STACK: usize = 256 * 1024 * 1024;

const GNU: &str = include_str!("fixtures/coreutils_ls/gnu.txt");
const GNU_LAYOUT: &str = include_str!("fixtures/coreutils_ls/layout.txt");
const GNU_MARKS: &str = include_str!("fixtures/coreutils_ls/marks.txt");

/// All recorded rows.
fn recorded() -> Vec<Row> {
    [rows_in(GNU), rows_in(GNU_LAYOUT), rows_in(GNU_MARKS)].concat()
}

/// Set in a process that runs behind the libraries.
const BEHIND: &str = "TEST_BEHIND_STATED_FILES";

/// The time of the clock, unless a row states another one: 2026-12-29 12:00:00.5.
const NOW: &str = "1798545600500000000";

fn tool() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/ls/ls.ken.md")
}

/// Seconds since 1970 and the nanoseconds after them.
type Time = (i64, i64);

/// A time that the file system does not keep.
const NO_TIME: Time = (i64::MIN, -1);

#[derive(Clone, Copy, Debug, PartialEq)]
enum Out {
    Apart,
    /// The file that standard error goes to as well.
    WithErrors,
    /// `/dev/full`, which refuses every write.
    Full,
    /// A pipe that nobody reads.
    Gone,
    Closed,
    /// A new terminal of so many columns and lines, or of none that it knows of.
    Terminal(u16, u16),
}

/// A command line, its surroundings, and what must come of it.
#[derive(Clone, Debug)]
struct Row {
    group: &'static str,
    /// The line of the fixture.
    line: String,
    tree: Vec<String>,
    args: Vec<Vec<u8>>,
    environment: BTreeMap<String, Vec<u8>>,
    now: String,
    /// The read of a directory that fails.
    fault: &'static str,
    /// The kinds of accounts that cannot be looked up, as `accounts.c` names them.
    broken: &'static str,
    /// The folder of the tree in which the program starts.
    from: Vec<u8>,
    /// Whether the lines may come in any order, since the file system decides it.
    any_order: bool,
    stdout: Out,
    output: Vec<u8>,
    errors: Vec<u8>,
    exit: i32,
}

impl Row {
    /// The line as a fixture has it: the settings, each with a `=`, `ls`, and its arguments.
    fn new(group: &'static str, tree: &[String], line: &'static str) -> Row {
        let mut row = Row {
            group,
            line: line.to_owned(),
            tree: tree.to_vec(),
            args: Vec::new(),
            environment: BTreeMap::from([("TZ".to_owned(), b"UTC".to_vec())]),
            now: NOW.to_owned(),
            fault: "",
            broken: "",
            from: Vec::new(),
            any_order: false,
            stdout: Out::Apart,
            output: Vec::new(),
            errors: Vec::new(),
            exit: 0,
        };
        let mut words = line.split(' ');
        for word in words.by_ref().take_while(|word| *word != "ls") {
            match word.split_once('=').expect("a setting before the command") {
                ("now", time) => row.now = nanoseconds(time),
                ("fault", read) => row.fault = read,
                ("broken", kinds) => row.broken = kinds,
                ("order", "any") => row.any_order = true,
                ("streams", "one") => row.stdout = Out::WithErrors,
                ("stdout", "full") => row.stdout = Out::Full,
                ("stdout", "tty") => row.stdout = Out::Terminal(0, 0),
                ("stdout", size) => {
                    let (columns, lines) = size.split_once('x').expect("COLUMNSxLINES");
                    row.stdout = Out::Terminal(columns.parse().unwrap(), lines.parse().unwrap());
                }
                ("from", folder) => row.from = unescaped(folder),
                ("unset", name) => drop(row.environment.remove(name)),
                (name, value) => {
                    let value = unescaped(value);
                    row.environment.insert(name.to_owned(), value);
                }
            }
        }
        row.args = words.map(unescaped).collect();
        row
    }

    /// This line on stderr after `ls: `, and this exit code.
    fn fails(mut self, exit: i32, line: &str) -> Row {
        self.errors.extend(format!("ls: {line}\n").bytes());
        self.exit = exit;
        self
    }

    fn prints(mut self, lines: &str) -> Row {
        self.output.extend(format!("{lines}\n").bytes());
        self
    }

    fn into(mut self, stdout: Out) -> Row {
        self.stdout = stdout;
        self
    }
}

/// Undoes the escapes of the fixture. An argument `""` is an empty one.
fn unescaped(text: &str) -> Vec<u8> {
    let mut octets = Vec::new();
    let mut rest = text.bytes();
    if text == "\"\"" {
        return octets;
    }
    while let Some(octet) = rest.next() {
        if octet != b'\\' {
            octets.push(octet);
            continue;
        }
        octets.push(match rest.next().expect("an escape") {
            b'n' => b'\n',
            b't' => b'\t',
            b's' => b' ',
            b'0' => 0,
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

/// A line of output, whose newline is left out in the fixture unless there is none.
fn output_line(text: &str) -> Vec<u8> {
    match text.strip_suffix("\\c") {
        Some(text) => unescaped(text),
        None => [&unescaped(text)[..], b"\n"].concat(),
    }
}

/// The rows of a fixture, in order. `@@` begins a tree, whose entries have a `+`, and the rows
/// for it. `==` begins a group of rows, `@` goes back to an earlier tree, `$` is a command, `|`
/// a line of output, and `!` one of stderr.
fn rows_in(fixture: &'static str) -> Vec<Row> {
    let mut trees: BTreeMap<&str, Vec<String>> = BTreeMap::new();
    let mut rows: Vec<Row> = Vec::new();
    let (mut group, mut tree) = ("", "");
    for line in fixture.lines() {
        let (mark, text) = line.split_once(' ').unwrap_or((line, ""));
        match mark {
            "#" => {}
            "==" => group = text,
            "@@" => {
                tree = text;
                trees.insert(tree, Vec::new());
            }
            "@" => tree = text,
            "+" => trees.get_mut(tree).unwrap().push(text.to_owned()),
            "$" => rows.push(Row::new(group, &trees[tree], text)),
            "|" => rows.last_mut().unwrap().output.extend(output_line(text)),
            "!" => rows.last_mut().unwrap().errors.extend(output_line(text)),
            "exit" => rows.last_mut().unwrap().exit = text.parse().unwrap(),
            other => panic!("mark {other:?}"),
        }
    }
    rows
}

fn time(text: &str) -> Time {
    if text == "none" {
        return NO_TIME;
    }
    let (seconds, rest) = text.split_once('.').unwrap_or((text, "0"));
    (
        seconds.parse().unwrap(),
        format!("{rest:0<9}").parse().unwrap(),
    )
}

fn nanoseconds(text: &str) -> String {
    let (seconds, rest) = time(text);
    format!("{seconds}{rest:09}")
}

/// A new folder for one row: `w` holds the tree, and `table` says what is stated of it.
struct Place {
    outer: tempfile::TempDir,
    modes: Vec<(PathBuf, u32)>,
}

/// What a line of a tree states of an entry, beside its name and mode.
struct Stated {
    path: PathBuf,
    kind: String,
    mode: u32,
    modified: Time,
    number: u64,
    values: BTreeMap<String, String>,
}

impl Place {
    fn new(tree: &[String]) -> Place {
        let outer = tempfile::tempdir_in("/tmp").unwrap();
        let mut place = Place {
            outer,
            modes: Vec::new(),
        };
        std::fs::create_dir(place.inner()).unwrap();
        set_mode(&place.inner(), 0o755);
        let mut stated = Vec::new();
        for line in tree {
            place.make(line, &mut stated);
        }
        let table: Vec<u8> = stated.iter().flat_map(record).collect();
        std::fs::write(place.outer.path().join("table"), table).unwrap();
        for (path, mode) in place.modes.iter().rev() {
            set_mode(path, *mode);
        }
        place
    }

    fn inner(&self) -> PathBuf {
        self.outer.path().join("w")
    }

    /// Where the program starts, without links.
    fn start(&self, row: &Row) -> PathBuf {
        let start = self.inner().join(OsStr::from_bytes(&row.from));
        start.canonicalize().unwrap()
    }

    /// The output with words in the place of what differs from run to run: `HOST` for the
    /// name of this machine after `file://`, then `DIR` for the tree, and `TOP` for the
    /// folder above it.
    fn with_words(&self, output: &[u8]) -> Vec<u8> {
        let tree = self.inner().canonicalize().unwrap();
        let machine = [b"file://", &machine_name()[..]].concat();
        let below = |path: &Path| [&machine[..], path.as_os_str().as_bytes()].concat();
        let words = [
            (below(&tree), &b"file://HOST/DIR"[..]),
            (below(tree.parent().unwrap()), b"file://HOST/TOP"),
            (machine.clone(), b"file://HOST"),
        ];
        let mut shown = Vec::new();
        let mut rest = output;
        while let Some(first) = rest.first() {
            match words.iter().find(|(text, _)| rest.starts_with(text)) {
                Some((text, word)) => {
                    shown.extend(*word);
                    rest = &rest[text.len()..];
                }
                None => {
                    shown.push(*first);
                    rest = &rest[1..];
                }
            }
        }
        shown
    }

    /// Makes what a line of the tree names, always in `w`.
    fn make(&mut self, line: &str, stated: &mut Vec<Stated>) {
        let is_value = |word: &&str| {
            let keys = [
                "u", "g", "ino", "size", "blocks", "a", "c", "b", "dev", "links",
            ];
            word.split_once('=')
                .is_some_and(|(key, _)| keys.contains(&key))
        };
        let (values, words): (Vec<&str>, Vec<&str>) = line.split(' ').partition(is_value);
        let values = values.iter().map(|word| word.split_once('=').unwrap());
        let values = values.map(|(key, value)| (key.to_owned(), value.to_owned()));
        if let ["fill", name, count] = words[..] {
            for number in 0..count.parse().unwrap() {
                let (size, owner) = (number * 37 % 5000, 1000 + number % 3);
                let (group, inode) = ([1000, 100][number % 2], 1000 + number);
                let written = 1_700_000_000 + number * 7919 % 100_000;
                let entry = format!("file {name}{number:04} x 644 {written}");
                let line = format!("{entry} size={size} u={owner} g={group} ino={inode}");
                self.make(&line, stated);
            }
            return;
        }
        let path = match words[1] {
            "." => self.inner(),
            name => self.inner().join(OsStr::from_bytes(&unescaped(name))),
        };
        let (mode, modified) = match words[..] {
            ["same", _, other] => {
                let other = self.inner().join(OsStr::from_bytes(&unescaped(other)));
                return std::fs::hard_link(other, path).unwrap();
            }
            ["dir", name, mode, modified] => {
                if name != "." {
                    std::fs::create_dir(&path).unwrap();
                }
                (mode, modified)
            }
            ["file", _, text, mode, modified] => {
                std::fs::write(&path, unescaped(text)).unwrap();
                (mode, modified)
            }
            ["link", _, text, modified] => {
                symlink(OsStr::from_bytes(&unescaped(text)), &path).unwrap();
                ("777", modified)
            }
            ["fifo", _, mode, modified] => {
                let path = std::ffi::CString::new(path.as_os_str().as_bytes()).unwrap();
                // SAFETY: the path ends in a zero octet.
                assert_eq!(unsafe { libc::mkfifo(path.as_ptr(), 0o600) }, 0);
                (mode, modified)
            }
            ["sock", _, mode, modified] => {
                drop(UnixListener::bind(&path).unwrap());
                (mode, modified)
            }
            ["char" | "block", _, mode, modified] => {
                File::create(&path).unwrap();
                (mode, modified)
            }
            ["gone", _] => {
                File::create(&path).unwrap();
                ("644", "0")
            }
            _ => panic!("tree: {line}"),
        };
        let mode = u32::from_str_radix(mode, 8).unwrap();
        if ["dir", "file"].contains(&words[0]) {
            self.modes.push((path.clone(), mode));
        }
        stated.push(Stated {
            path,
            kind: words[0].to_owned(),
            mode,
            modified: time(modified),
            number: 101 + stated.len() as u64,
            values: values.collect(),
        });
    }
}

/// The name of this machine, as the system has it.
fn machine_name() -> Vec<u8> {
    // SAFETY: `utsname` is plain octets, for which zeros are valid, and `uname` fills it.
    let names = unsafe {
        let mut names: libc::utsname = std::mem::zeroed();
        assert_eq!(libc::uname(&mut names), 0);
        names
    };
    let name = names.nodename.iter().map(|octet| *octet as u8);
    name.take_while(|octet| *octet != 0).collect()
}

/// Both ends of a new terminal of this size, which passes every octet on as it is.
fn terminal(columns: u16, lines: u16) -> (OwnedFd, OwnedFd) {
    let mut ends = [0; 2];
    let size = libc::winsize {
        ws_row: lines,
        ws_col: columns,
        ws_xpixel: 0,
        ws_ypixel: 0,
    };
    // SAFETY: `openpty` writes two descriptors, reads the attributes and the size, and takes
    // null for the name. `cfmakeraw` changes attributes for which zeros are valid.
    let made = unsafe {
        let mut attributes: libc::termios = std::mem::zeroed();
        libc::cfmakeraw(&mut attributes);
        let (first, second) = (&mut ends[0] as *mut _, &mut ends[1] as *mut _);
        libc::openpty(first, second, std::ptr::null_mut(), &attributes, &size)
    };
    assert_eq!(made, 0, "openpty: {}", std::io::Error::last_os_error());
    // SAFETY: both descriptors are new and owned by nothing else.
    unsafe { (OwnedFd::from_raw_fd(ends[0]), OwnedFd::from_raw_fd(ends[1])) }
}

/// What comes out of a terminal until nobody holds its other end, which reads as an error.
fn all_from(screen: OwnedFd) -> Vec<u8> {
    let mut screen = File::from(screen);
    let (mut output, mut some) = (Vec::new(), [0; 4096]);
    while let Ok(count @ 1..) = screen.read(&mut some) {
        output.extend_from_slice(&some[..count]);
    }
    output
}

impl Drop for Place {
    /// Opens every folder, so that the harness can remove it.
    fn drop(&mut self) {
        open_up(&self.inner());
    }
}

fn open_up(folder: &Path) {
    set_mode(folder, 0o700);
    for entry in std::fs::read_dir(folder).unwrap() {
        let entry = entry.unwrap();
        if entry.file_type().unwrap().is_dir() {
            open_up(&entry.path());
        }
    }
}

fn set_mode(path: &Path, mode: u32) {
    std::fs::set_permissions(path, Permissions::from_mode(mode)).unwrap();
}

/// A `struct stated` of `files.c`. A directory has 4096 octets, a file as many blocks as fit
/// its size, and the times that are not stated lie around the one that is.
fn record(stated: &Stated) -> Vec<u8> {
    let seen = stated.path.symlink_metadata().unwrap();
    let is_dir = seen.is_dir();
    let value = |key: &str, usual: u64| match stated.values.get(key) {
        Some(value) => value.parse().unwrap(),
        None => usual,
    };
    let links = match is_dir {
        false => seen.nlink(),
        true => {
            let below = std::fs::read_dir(&stated.path).unwrap();
            2 + below
                .filter(|entry| entry.as_ref().unwrap().file_type().unwrap().is_dir())
                .count() as u64
        }
    };
    let size = value("size", if is_dir { 4096 } else { seen.len() });
    let has_blocks = is_dir || stated.kind == "file";
    let blocks = if has_blocks {
        size.div_ceil(4096) * 8
    } else {
        0
    };
    let device = stated.values.get("dev").map_or("0,0", |device| device);
    let (major, minor) = device.split_once(',').unwrap();
    let kind = match stated.kind.as_str() {
        "dir" => libc::S_IFDIR,
        "link" => libc::S_IFLNK,
        "fifo" => libc::S_IFIFO,
        "sock" => libc::S_IFSOCK,
        "char" => libc::S_IFCHR,
        "block" => libc::S_IFBLK,
        _ => libc::S_IFREG,
    };
    let around = |key: &str, seconds: i64| match stated.values.get(key) {
        Some(stated) => time(stated),
        None => (stated.modified.0 + seconds, stated.modified.1),
    };
    let numbers = [
        seen.ino(),
        u64::from(stated.kind == "gone"),
        value("ino", stated.number),
        u64::from(kind | stated.mode),
        value("u", 1000),
        value("g", 1000),
        value("links", links),
        size,
        value("blocks", blocks),
        major.parse().unwrap(),
        minor.parse().unwrap(),
    ];
    let times = [
        around("a", 100),
        stated.modified,
        around("c", 200),
        around("b", -300),
    ];
    let numbers = numbers.iter().flat_map(|number| number.to_ne_bytes());
    let times = times.iter().flat_map(|time| [time.0, time.1]);
    numbers.chain(times.flat_map(i64::to_ne_bytes)).collect()
}

/// Compiles the two libraries into this folder, and gives the value of `LD_PRELOAD`.
fn libraries(folder: &Path) -> String {
    let sources = [
        ("files", include_str!("fixtures/coreutils_ls/files.c")),
        ("accounts", include_str!("fixtures/coreutils_id/accounts.c")),
    ];
    let paths = sources.map(|(name, text)| {
        let (source, library) = (
            folder.join(format!("{name}.c")),
            folder.join(format!("{name}.so")),
        );
        std::fs::write(&source, text).unwrap();
        let mut cc = Command::new("cc");
        cc.args(["-O1", "-shared", "-fPIC", "-o"])
            .args([&library, &source]);
        assert!(cc.status().unwrap().success(), "compile {name}.c");
        library.into_os_string().into_string().unwrap()
    });
    paths.join(":")
}

/// Whether this process runs behind the libraries. If it does not, this starts the test of
/// this name again in one that does, and waits for it to pass.
fn is_behind(test: &str) -> bool {
    if std::env::var_os(BEHIND).is_some() {
        return true;
    }
    let work = tempfile::tempdir_in("/tmp").unwrap();
    let ran = Command::new(std::env::current_exe().unwrap())
        .args([test, "--exact", "--nocapture"])
        .env("LD_PRELOAD", libraries(work.path()))
        .env(BEHIND, "1")
        .output()
        .unwrap();
    let output = String::from_utf8_lossy(&ran.stdout);
    eprintln!("{output}{}", String::from_utf8_lossy(&ran.stderr));
    let passed = ran.status.success() && output.contains("1 passed");
    assert!(passed, "{test} behind the libraries: {}", ran.status);
    false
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

/// Runs `main` of the checked program in this forked child, with `streams` for its standard
/// streams.
fn run_row(
    (env, results): Program,
    row: &Row,
    place: &Place,
    streams: [File; 3],
) -> Result<i32, String> {
    for (file, stream) in streams.iter().zip(0..) {
        // SAFETY: both descriptors are open, and this process is a forked child whose
        // standard streams nothing else uses.
        if unsafe { libc::dup2(file.as_raw_fd(), stream) } != stream {
            return Err(std::io::Error::last_os_error().to_string());
        }
    }
    if row.stdout == Out::WithErrors {
        // SAFETY: as above.
        unsafe { libc::dup2(1, 2) };
    }
    drop(streams);
    if row.stdout == Out::Closed {
        // SAFETY: nothing in this child uses descriptor 1 but the program.
        unsafe { libc::close(1) };
    }
    let start = place.start(row);
    std::env::set_current_dir(&start).map_err(|error| error.to_string())?;
    // The libraries read these when the program asks.
    let outer = place.outer.path();
    std::env::set_var("STATED_FILES", outer.join("table"));
    std::env::set_var("STATED_LOG", outer.join("log"));
    std::env::set_var("STATED_NOW", &row.now);
    std::env::set_var("ACCOUNTS_BROKEN", row.broken);
    if !row.fault.is_empty() {
        std::env::set_var("STATED_FAULT", row.fault);
    }
    let environment = row.environment.iter();
    let environment: Vec<(Vec<u8>, Vec<u8>)> = environment
        .map(|(name, value)| (name.clone().into_bytes(), value.clone()))
        .collect();
    let seen = ken_cli::run_elaborated_program_effect_observation(
        env,
        results,
        &row.args,
        &environment,
        start.as_os_str().as_bytes(),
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

/// What a run gave: the exit code, or why there is none, both streams, and the requests for
/// accounts.
struct Seen {
    exit: Result<i32, String>,
    output: Vec<u8>,
    errors: Vec<u8>,
    requests: String,
    /// The processor time of the child.
    took: Duration,
}

/// Runs the program once for `row` in a new place.
fn run(program: &mut Option<Program>, row: &Row) -> Seen {
    run_in(program, row, &Place::new(&row.tree))
}

/// Runs the program once for `row` in this place, in a child process.
fn run_in(program: &mut Option<Program>, row: &Row, place: &Place) -> Seen {
    let kept = tempfile::tempdir_in("/tmp").unwrap();
    let at = |name: &str| kept.path().join(name);
    // The child writes through its copy of this process's standard streams. Holding both
    // locks across the fork, with nothing buffered, means that no other thread holds one
    // in the child, which has only this thread and may take them again.
    let mut out_lock = std::io::stdout().lock();
    let err_lock = std::io::stderr().lock();
    let mut screen = None;
    let streams = [
        File::open("/dev/null").unwrap(),
        match row.stdout {
            Out::Apart | Out::WithErrors => File::create(at("stdout")).unwrap(),
            Out::Full => File::options().write(true).open("/dev/full").unwrap(),
            // The reader is dropped here.
            Out::Gone => File::from(OwnedFd::from(std::io::pipe().unwrap().1)),
            // The child closes it.
            Out::Closed => File::options().write(true).open("/dev/null").unwrap(),
            Out::Terminal(columns, lines) => {
                let (reading, writing) = terminal(columns, lines);
                screen = Some(reading);
                File::from(writing)
            }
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
    // The terminal holds only a few thousand octets, so it is read while the child runs.
    let screen = screen.map(|screen| std::thread::spawn(|| all_from(screen)));
    let took = wait_for(child, ROW);
    let screen = screen.map(|output| output.join().unwrap());
    let read = |name: &str| std::fs::read(at(name)).unwrap_or_default();
    let code = String::from_utf8(read("code")).unwrap().parse();
    let requests = std::fs::read_to_string(place.outer.path().join("log"));
    Seen {
        exit: code.map_err(|_| String::from_utf8_lossy(&read("failure")).into_owned()),
        output: place.with_words(&screen.unwrap_or_else(|| read("stdout"))),
        errors: read("stderr"),
        requests: requests.unwrap_or_default(),
        took,
    }
}

/// Waits for the child, kills it after `limit`, and gives its processor time.
fn wait_for(child: libc::pid_t, limit: Duration) -> Duration {
    let started = Instant::now();
    let mut status: libc::c_int = 0;
    loop {
        // SAFETY: `child` is this process's own child and is waited for only here; `status` and
        // `usage` are valid out-pointers, and zeros are a valid `rusage`.
        let (waited, usage) = unsafe {
            let mut usage: libc::rusage = std::mem::zeroed();
            let waited = libc::wait4(child, &mut status, libc::WNOHANG, &mut usage);
            (waited, usage)
        };
        if waited == child {
            let time = |time: libc::timeval| {
                Duration::from_secs(time.tv_sec as u64) + Duration::from_micros(time.tv_usec as u64)
            };
            return time(usage.ru_utime) + time(usage.ru_stime);
        }
        let error = std::io::Error::last_os_error();
        assert!(
            waited == 0 || error.kind() == std::io::ErrorKind::Interrupted,
            "wait4: {error}"
        );
        if started.elapsed() > limit {
            // SAFETY: the child has not been reaped, so the id is still its own.
            unsafe { libc::kill(child, libc::SIGKILL) };
        }
        std::thread::sleep(Duration::from_millis(2));
    }
}

/// The lines of a stream, for showing and comparing.
fn lines(stream: &[u8], sorted: bool) -> Vec<String> {
    let lines = stream.split(|octet| *octet == b'\n');
    let mut lines: Vec<String> = lines.map(|line| line.escape_ascii().to_string()).collect();
    if sorted {
        lines.sort();
    }
    lines
}

/// How a run differs from what `row` expects, if it does. Messages may come in any order,
/// since those about the entries of a folder follow the order in which it is listed.
fn difference(row: &Row, seen: &Seen) -> Option<String> {
    let output = |stream: &[u8]| lines(stream, row.any_order);
    let (gave, wanted) = (output(&seen.output), output(&row.output));
    let (said, awaited) = (lines(&seen.errors, true), lines(&row.errors, true));
    if seen.exit == Ok(row.exit) && gave == wanted && said == awaited {
        return None;
    }
    let mut text = format!(
        "[{}] $ {}\n  exit {:?}, expected {}",
        row.group, row.line, seen.exit, row.exit
    );
    for (found, expected, what) in [(gave, wanted, "output"), (said, awaited, "stderr")] {
        let without = |some: &[String], others: &[String]| {
            let missing = some.iter().filter(|line| !others.contains(line));
            missing.take(8).cloned().collect::<Vec<_>>()
        };
        if found != expected {
            let (more, less) = (without(&found, &expected), without(&expected, &found));
            text += &format!("\n  {what} has {more:#?}\n  and not {less:#?}");
        }
    }
    Some(text)
}

/// Checks the tool once, runs every row in its own child process, and fails with all the rows
/// that differ. `name` is that of the test that calls this.
fn check_rows(name: &str, rows: &[Row]) {
    assert!(!rows.is_empty(), "{name}: no rows");
    with_program(name, |program| {
        let failures = rows.iter().filter_map(|row| {
            let seen = run(program, row);
            difference(row, &seen)
        });
        let failures: Vec<String> = failures.collect();
        assert!(
            failures.is_empty(),
            "\n{} of {} differ\n{}",
            failures.len(),
            rows.len(),
            failures.join("\n")
        );
    });
}

/// Gives the checked program to `work`, behind the libraries, on a thread with the stack of
/// `ken run`.
fn with_program(name: &str, work: impl FnOnce(&mut Option<Program>) + Send) {
    if !is_behind(name) {
        return;
    }
    std::thread::scope(|scope| {
        let work = || {
            let started = Instant::now();
            let mut program = Some(checked_tool());
            eprintln!("{name}: checked: {:?}", started.elapsed());
            work(&mut program);
            eprintln!("{name}: done: {:?}", started.elapsed());
        };
        let worker = std::thread::Builder::new().stack_size(STACK);
        let worker = worker.spawn_scoped(scope, work).unwrap();
        if let Err(panic) = worker.join() {
            std::panic::resume_unwind(panic);
        }
    });
}

/// Checks the rows of this group of the fixture.
fn check_group(name: &str, group: &str) {
    let rows = recorded().into_iter();
    let rows: Vec<Row> = rows.filter(|row| row.group == group).collect();
    check_rows(name, &rows);
}

/// The tests with this macro have one promise. Promise class: normative compatibility vector.
/// MEASURED: standard output and the exit code, octet by octet, and the lines of standard
/// error, for the rows of a group of the fixture. CLAIMED: the tool answers these commands as
/// GNU `ls` 9.7 did. THE GAP: options that act on different things are not tried in all
/// pairs.
macro_rules! rows_of_gnu {
    ($($test:ident: $group:literal;)*) => {
        const GROUPS: &[&str] = &[$($group),*];

        $(#[test]
        fn $test() {
            check_group(stringify!($test), $group);
        })*
    };
}

rows_of_gnu! {
    the_measured_table_matches_gnu: "steward";
    chosen_entries_match_gnu: "choose";
    patterns_match_gnu: "patterns";
    links_match_gnu: "links";
    orders_match_gnu: "order";
    names_match_gnu: "names";
    descriptions_match_gnu: "describe";
    sizes_match_gnu: "sizes";
    times_match_gnu: "times";
    operands_and_failures_match_gnu: "operands";
    wrong_words_match_gnu: "words";
    the_measured_commands_of_part_two_match_gnu: "frame";
    columns_match_gnu: "columns";
    columns_of_described_names_match_gnu: "described columns";
    tabs_match_gnu: "tabs";
    widths_match_gnu: "widths";
    layouts_match_gnu: "layouts";
    names_in_columns_match_gnu: "names in columns";
    security_contexts_match_gnu: "security contexts";
    places_for_emacs_match_gnu: "places";
    usual_colours_match_gnu: "usual colours";
    colours_of_links_match_gnu: "colours of links";
    colours_by_mode_match_gnu: "colours by mode";
    colours_by_ending_match_gnu: "endings";
    colour_settings_match_gnu: "LS_COLORS";
    clearing_the_line_matches_gnu: "clearing the line";
    colours_out_of_sight_match_gnu: "colours out of sight";
    hyperlinks_match_gnu: "hyperlinks";
    terminals_match_gnu: "terminal";
    signs_in_names_match_gnu: "signs in names";
    signs_in_the_long_format_match_gnu: "signs in the long format";
    signs_between_quotes_match_gnu: "signs between quotes";
    signs_on_a_terminal_match_gnu: "signs on a terminal";
    numbers_without_an_order_match_gnu: "numbers without an order";
    units_with_more_after_them_match_gnu: "units with more after them";
    slashes_after_a_directory_match_gnu: "slashes after a directory";
}

/// Promise class: durable invariant of this file. MEASURED: the groups of the fixture and those
/// that the tests above take. CLAIMED: every recorded row belongs to a test.
#[test]
fn every_recorded_row_belongs_to_a_test() {
    let recorded: BTreeSet<&str> = recorded().iter().map(|row| row.group).collect();
    assert_eq!(recorded, GROUPS.iter().copied().collect());
}

/// Promise class: durable invariant. MEASURED: the two lines of a link `e` and of a file `e@`, in
/// each style of quoting with each option that marks links. CLAIMED: whoever reads the listing
/// can tell a marked name from one that ends in the mark, unless the style is `literal`. THE GAP:
/// the other signs are in the recorded rows only.
#[test]
fn a_marked_link_and_a_file_with_the_sign_in_its_name_differ() {
    let tree = [
        "dir . 755 1700000000",
        "file e@ x 644 1700000000",
        "link e x 1700000000",
    ];
    let tree = tree.map(str::to_owned);
    let name = "a_marked_link_and_a_file_with_the_sign_in_its_name_differ";
    with_program(name, |program| {
        for mark in ["-F", "--file-type"] {
            let mut same = Vec::new();
            for style in [
                "literal",
                "shell",
                "shell-always",
                "shell-escape",
                "shell-escape-always",
                "c",
                "c-maybe",
                "clocale",
                "escape",
                "locale",
            ] {
                let line = String::leak(format!("ls {mark} --quoting-style={style}"));
                let seen = run(program, &Row::new("look alike", &tree, line));
                assert_eq!((seen.exit, &seen.errors[..]), (Ok(0), &b""[..]), "{line}");
                let lines: Vec<&[u8]> = seen.output.split(|octet| *octet == b'\n').collect();
                assert_eq!(lines.len(), 3, "{line}: {lines:?}");
                if lines[0] == lines[1] {
                    same.push(style);
                }
            }
            assert_eq!(same, ["literal"], "{mark}");
        }
    });
}

/// The length and the FNV-1a hash of what GNU printed for `ls -l` of 1,100 such files.
const RECORDED_LISTING: (usize, u64) = (51_711, 0xbf5f_150b_30cc_3d26);

/// The FNV-1a hash.
fn fnv(octets: &[u8]) -> u64 {
    octets.iter().fold(0xcbf2_9ce4_8422_2325, |hash, octet| {
        (hash ^ u64::from(*octet)).wrapping_mul(0x100_0000_01b3)
    })
}

/// The tree that `fill` makes, as `ls -l` shows it.
fn many_lines(count: usize) -> String {
    let blocks: usize = (0..count).map(|n| (n * 37 % 5000).div_ceil(4096) * 4).sum();
    let mut text = format!("total {blocks}\n");
    for number in 0..count {
        let written = 1_700_000_000 + number * 7919 % 100_000;
        // Midnight of November 15 and 16, 2023.
        let day =
            14 + usize::from(written >= 1_700_006_400) + usize::from(written >= 1_700_092_800);
        text += &format!(
            "-rw-r--r-- 1 {} {:<5} {:>4} Nov {day}  2023 f{number:04}\n",
            ["ann", "bob", "cyd"][number % 3],
            ["ann", "users"][number % 2],
            number * 37 % 5000,
        );
    }
    text
}

/// Promise class: normative compatibility vector for the listing, durable invariant for the
/// requests. MEASURED: the listing of 1,100 files with `-l`, which need more than one read of
/// the directory, and each request for an account. CLAIMED: the listing is GNU's, and each user
/// and group is looked up once in a run, also with `-R` over two directories, and only if its
/// column is shown.
#[test]
fn a_long_listing_of_1100_files_asks_once_for_each_owner() {
    let tree = |lines: &[&str]| {
        lines
            .iter()
            .map(|line| line.to_string())
            .collect::<Vec<_>>()
    };
    let many = tree(&["dir . 755 1700000000", "fill f 1100"]);
    let two = tree(&[
        "dir . 755 1700000000",
        "fill f 7",
        "dir d 755 1700000000 u=1001",
        "fill d/g 7",
    ]);
    let all = [
        "group 100",
        "group 1000",
        "user 1000",
        "user 1001",
        "user 1002",
    ];
    let requests = |seen: &Seen| {
        let mut requests: Vec<String> = seen.requests.lines().map(str::to_owned).collect();
        requests.sort();
        requests
    };
    let expected = many_lines(1100);
    let hash = fnv(expected.as_bytes());
    assert_eq!((expected.len(), hash), RECORDED_LISTING);

    let name = "a_long_listing_of_1100_files_asks_once_for_each_owner";
    with_program(name, |program| {
        let started = Instant::now();
        let mut row = Row::new("many", &many, "ls -l");
        row.output = expected.into_bytes();
        let seen = run(program, &row);
        eprintln!("1100 files: {:?} of {ROW:?}", started.elapsed());
        assert_eq!(difference(&row, &seen), None);
        assert_eq!(requests(&seen), all);

        let asks = |program: &mut Option<Program>, line: &'static str, expected: &[&str]| {
            let seen = run(program, &Row::new("two", &two, line));
            assert_eq!(seen.exit, Ok(0), "{line}");
            assert_eq!(requests(&seen), expected, "{line}");
        };
        asks(program, "ls -lR", &all);
        asks(program, "ls -gR", &all[..2]);
        asks(program, "ls -oR", &all[2..]);
        asks(program, "ls -gR --author", &all);
        asks(program, "ls -nR", &[]);
        asks(program, "ls -sR", &[]);
    });
}

/// Promise class: durable invariant. MEASURED: the output of `ls -U` and the order in which
/// `std::fs::read_dir` lists the same folder. CLAIMED: without an order the entries stay as the
/// file system lists them, and `.` and `..` come first.
#[test]
fn a_listing_without_an_order_is_that_of_the_file_system() {
    let names = ["zz", "b", "x1", "a", "m", "x0", "c", "yy"];
    let mut tree = vec!["dir . 755 1700000000".to_owned()];
    tree.extend(names.map(|name| format!("file {name} x 644 1700000000")));
    let name = "a_listing_without_an_order_is_that_of_the_file_system";
    with_program(name, |program| {
        let place = Place::new(&tree);
        let listed = std::fs::read_dir(place.inner()).unwrap();
        let listed = listed.map(|entry| entry.unwrap().file_name().into_string().unwrap());
        let mut expected: String = listed.map(|name| name + "\n").collect();
        for line in ["ls -U", "ls -rU", "ls -aU"] {
            if line == "ls -aU" {
                expected.insert_str(0, ".\n..\n");
            }
            let mut row = Row::new("order", &tree, line);
            row.output = expected.clone().into_bytes();
            let seen = run_in(program, &row, &place);
            assert_eq!(difference(&row, &seen), None);
        }
    });
}

/// Promise class: normative compatibility vector for `/dev/full` and for a run that has other
/// failures. The other two rows pin what the page says of a pipe without a reader, where GNU is
/// ended by SIGPIPE, and of a closed standard output, where GNU reports a bad descriptor.
#[test]
fn lost_output_is_reported_as_stated() {
    let tree = ["dir . 755 1700000000", "file a x 644 1700000000"];
    let tree = tree.map(str::to_owned);
    let row = |line| Row::new("lost", &tree, line);
    let full = "write error: No space left on device";
    let rows = [
        row("ls -l").into(Out::Full).fails(2, full),
        row("ls --help").into(Out::Full).fails(2, full),
        // The message comes before the output is lost, so the reason is given.
        row("ls nope a")
            .into(Out::Full)
            .fails(2, "cannot access 'nope': No such file or directory")
            .fails(2, full),
        row("ls -l")
            .into(Out::Gone)
            .fails(2, "write error: Broken pipe"),
        row("ls -l").into(Out::Closed),
    ];
    check_rows("lost_output_is_reported_as_stated", &rows);
}

/// Promise class: transition sentinel for the divergences that the page states. Each row says
/// what GNU does. A row retires when the tool or the host gains what it lacks here.
#[test]
fn each_divergence_is_as_stated() {
    let tree = [
        "dir . 755 1700000000",
        "file a hello 644 1000 size=30",
        "file z x 644 -1000 size=0",
        "dir d 755 1700000000",
        "file d/x x 644 1700000000",
        "link out ../table 1700000000",
        "link far /etc 1700000000",
    ];
    let tree = tree.map(str::to_owned);
    let row = |line| Row::new("divergences", &tree, line);
    let above = "d????????? ? ?   ?      ?            ? ..";
    let here = "drwxr-xr-x 3 ann ann 4096 Nov 14  2023 .";
    let file = "-rw-r--r-- 1 ann ann   30 Jan  1  1970 a";
    let below = "drwxr-xr-x 2 ann ann 4096 Nov 14  2023 d";
    let last = "-rw-r--r-- 1 ann ann    0 Dec 31  1969 z";
    let links = "lrwxrwxrwx 1 ann ann    4 Nov 14  2023 far -> /etc\n\
                 lrwxrwxrwx 1 ann ann    8 Nov 14  2023 out -> ../table";
    let mut rows = vec![
        // GNU knows the folder above. `z` has no octets and so no blocks.
        row("ls -la").prints(&format!(
            "total 12\n{here}\n{above}\n{file}\n{below}\n{links}\n{last}"
        )),
        row("ls -la .").prints(&format!(
            "total 12\n{here}\n{above}\n{file}\n{below}\n{links}\n{last}"
        )),
        row("ls -laF --hide=x -I far -I out").prints(&format!(
            "total 12\n{here}/\n{above}/\n{file}\n{below}/\n{last}"
        )),
        row("ls -laR -I far -I out").prints(
            &format!(
                "'.:\ntotal 12\n{here}\n{above}\n{file}\n{below}\n{last}\n\n./d:\ntotal 12\n\
             drwxr-xr-x 2 ann ann 4096 Nov 14  2023 .\n\
             drwxr-xr-x 3 ann ann 4096 Nov 14  2023 ..\n\
             -rw-r--r-- 1 ann ann    1 Nov 14  2023 x"
            )
            .replace("'.:", ".:"),
        ),
        // It stands where an empty file of 1970 would: after `a`, and before `z`.
        row("ls -at -I far -I out -I d").prints(".\na\n..\nz"),
        row("ls -aS -I far -I out -I d").prints(".\na\n..\nz"),
        row("ls -ais -I far -I out -I d -I z").prints("total 8\n101 4 .\n  ? ? ..\n102 4 a"),
        // GNU lists all of these.
        row("ls ..").fails(2, "cannot access '..': Capability denied"),
        row("ls d/../a").fails(2, "cannot access 'd/../a': Capability denied"),
        row("ls /etc").fails(2, "cannot access '/etc': Capability denied"),
        row("ls out").fails(2, "cannot access 'out': Capability denied"),
        row("ls -L far").fails(2, "cannot access 'far': Capability denied"),
        row("ls -l out").prints("lrwxrwxrwx 1 ann ann 8 Nov 14  2023 out -> ../table"),
        // GNU prints `-> /etc/`, since that is a folder.
        row("ls -lF far").prints("lrwxrwxrwx 1 ann ann 4 Nov 14  2023 far -> /etc"),
        row("ls -LF -I d")
            .fails(1, "cannot access 'far': Capability denied")
            .fails(1, "cannot access 'out': Capability denied")
            .prints("a\nfar@\nout@\nz"),
        // GNU knows other zones, and says nothing of one that does not exist.
        row("TZ=EST5 ls -l a").fails(2, "unsupported time zone TZ='EST5'"),
        row("TZ=Etc/UTC ls --full-time a").fails(2, "unsupported time zone TZ='Etc/UTC'"),
        // GNU prints a value for each.
        row("ls -l --time-style=+%G a").fails(2, "unsupported directive '%G'"),
        row("ls -l --time-style=+%Y\\n%q a").fails(2, "unsupported directive '%q'"),
        row("ls -l --time-style=+%1048577d a").fails(2, "field too wide in directive '%1048577d'"),
    ];
    let years = [
        "dir . 755 1700000000",
        "file a x 644 253402300800 c=99999999999999",
        "file b x 644 -62167219201 c=-62167219201.5",
        "file c x 644 99999999999999999 c=1",
    ];
    let years = years.map(str::to_owned);
    let row = |line| Row::new("years", &years, line);
    rows.extend([
        // GNU prints `Jan  1  10000`, `Dec 31  -001` and the third as here.
        row("ls -l").prints(
            "total 12\n\
             -rw-r--r-- 1 ann ann 1 253402300800 a\n\
             -rw-r--r-- 1 ann ann 1 -62167219201 b\n\
             -rw-r--r-- 1 ann ann 1 99999999999999999 c",
        ),
        row("ls -lc --time-style=+%Y a b").prints(
            "-rw-r--r-- 1 ann ann 1 99999999999999 a\n\
             -rw-r--r-- 1 ann ann 1 -62167219201 b",
        ),
    ]);
    check_rows("each_divergence_is_as_stated", &rows);
}

/// Promise class: transition sentinel for the divergences of columns, colours and hyperlinks that
/// the page states. Each row says what GNU does. What GNU prints for a file with a capability,
/// or on a system with security contexts, was not measured.
#[test]
fn each_divergence_of_the_layout_is_as_stated() {
    let tree = [
        "dir . 755 1700000000",
        "file a hello 644 1700000000",
        "dir d 755 1700000000",
        "link far /etc 1700000000",
        "link in d/../a 1700000000",
        "link out ../table 1700000000",
        "file run x 755 1700000000",
    ];
    let tree = tree.map(str::to_owned);
    let row = |line| Row::new("divergences of the layout", &tree, line);
    let address =
        |path: &str, name: &str| format!("\x1b]8;;file://HOST/DIR/{path}\x07{name}\x1b]8;;\x07");
    let link = "lrwxrwxrwx 1 ann ann";
    let endless = ["dir . 755 1700000000", "link e e/x 1700000000"].map(str::to_owned);
    let rows = [
        // The terminal has 100 columns, and GNU fills these with one line.
        row("stdout=100x30 COLUMNS=12 ls").prints("a  far\tout\nd  in\trun"),
        // It has 12, and GNU prints what is above.
        row("stdout=12x30 ls").prints("a  d  far  in  out  run"),
        // GNU asks for the capabilities of `run`, which has none.
        row("LS_COLORS=ca=32:ex=0 ls --color run").prints("run"),
        // GNU sees a folder behind `far`, and the file that it is behind `out`.
        row("LS_COLORS=or=31:mi=35 ls -ld --color far in out").prints(&format!(
            "{link} 4 Nov 14  2023 \x1b[0m\x1b[01;36mfar\x1b[0m -> /etc\n\
             {link} 6 Nov 14  2023 \x1b[01;36min\x1b[0m -> d/../a\n\
             {link} 8 Nov 14  2023 \x1b[01;36mout\x1b[0m -> ../table"
        )),
        row("LS_COLORS=ln=target:or=31:fi=32 ls -d --color far in out")
            .prints("far\n\x1b[0m\x1b[32min\x1b[0m\nout"),
        // GNU has an address for each: `/etc`, and `table` in the folder above.
        row("ls --hyperlink -d far in out").prints(&format!("far\n{}\nout", address("a", "in"))),
        row("ls --hyperlink -ld far in").prints(&format!(
            "{link} 4 Nov 14  2023 far -> /etc\n{link} 6 Nov 14  2023 {} -> {}",
            address("a", "in"),
            address("a", "d/../a")
        )),
        // GNU does not end.
        Row::new("a link into itself", &endless, "ls --hyperlink").prints("e"),
    ];
    check_rows("each_divergence_of_the_layout_is_as_stated", &rows);
}

/// The length and the FNV-1a hash of what GNU printed for `ls -C` of 1,100 files `f0000` to
/// `f1099`, with 80 columns.
const RECORDED_COLUMNS: (usize, u64) = (7_500, 0x47e6_6b8e_5ac6_24db);

/// Promise class: normative compatibility vector for the output, durable invariant for the time.
/// MEASURED: the output of `ls -C` for 1,100 files, and its processor time and that of `ls -1`,
/// without the checking of the tool. CLAIMED: finding the number of columns does not take as
/// long as the rest. THE GAP: a line of thousands of columns takes longer, since more numbers
/// are tried.
#[test]
fn columns_of_1100_names_take_less_than_twice_the_time_of_lines() {
    let tree = ["dir . 755 1700000000", "fill f 1100"].map(str::to_owned);
    let name = "columns_of_1100_names_take_less_than_twice_the_time_of_lines";
    with_program(name, |program| {
        let mut measured = |line| {
            let seen = run(program, &Row::new("many", &tree, line));
            assert_eq!((seen.exit, &seen.errors[..]), (Ok(0), &b""[..]), "{line}");
            (seen.took, seen.output)
        };
        let ((lines, _), (columns, output)) = (measured("ls -1"), measured("ls -C"));
        eprintln!("1100 names: {lines:?} in lines, {columns:?} in columns");
        assert_eq!((output.len(), fnv(&output)), RECORDED_COLUMNS);
        assert!(columns < 2 * lines, "{columns:?} against {lines:?}");
    });
}
