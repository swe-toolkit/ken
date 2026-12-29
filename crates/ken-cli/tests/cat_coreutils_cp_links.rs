//! APP-COREUTILS-CP-LINKS-AND-ATTRIBUTES: `examples/cp/cp.ken.md`, checked and run with the
//! options for links, modes and times.
//!
//! `fixtures/coreutils_cp/gnu.txt` has a tree of names, the arguments, and what GNU
//! coreutils 9.7 `cp` gave for them in that tree with `LC_ALL=C`. No test runs a `cp`
//! program. The tests named `*_as_stated` pin the tool's own answers and say what GNU does.
//!
//! Every row has a new folder and compares all of its entries before and after: which names
//! are one file, the kind, the mode, the contents or the text of a link, and both times to
//! the nanosecond. So a row that names no entry also says that nothing was made or changed.
//! `cat_coreutils_cp.rs` has the rows for the options that came first.
//!
//! A `ken run` of this tool spends most of its time checking it. So a row test checks the
//! tool once, forks, and runs the checked program in one child for each row, on the real
//! host, with the library function behind `ken run`.
#![cfg(target_os = "linux")]

use std::collections::BTreeMap;
use std::ffi::{CString, OsStr};
use std::fs::{File, Permissions};
use std::io::Write;
use std::os::fd::AsRawFd;
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::os::unix::fs::{symlink, MetadataExt, OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use ken_elaborator::modules::{discover_source_path, SourcePathKind};
use ken_elaborator::{ElabEnv, ElabResult};

// One row in a forked child, without the checking.
const ROW: Duration = Duration::from_secs(120);

// The stack `ken run` gives its elaboration and evaluation thread
// (`CLI_ELABORATION_STACK_BYTES` in ken-cli's main.rs). Stated so that these rows run
// on what the command runs on, not on the harness's default.
const STACK: usize = 256 * 1024 * 1024;

const FIXTURE: &str = include_str!("fixtures/coreutils_cp/gnu.txt");

fn tool() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/cp/cp.ken.md")
}

/// Seconds since 1970 and the nanoseconds after them.
type Time = (i64, i64);

/// Arguments and what must come of them.
#[derive(Clone, Debug)]
struct Row {
    group: &'static str,
    args: Vec<Vec<u8>>,
    environment: BTreeMap<&'static str, Vec<u8>>,
    umask: u32,
    /// What the folder has besides the tree of the fixture, and which system calls fail.
    given: Vec<String>,
    /// The lines on stdout and stderr. Their order is that of the inode numbers in a
    /// folder, so they are sorted.
    output: Vec<String>,
    errors: Vec<String>,
    /// The entries that are new, have changed, or have gone.
    changes: Vec<String>,
    exit: i32,
}

impl Row {
    fn new(group: &'static str, args: &str) -> Row {
        let args = args.split(' ').filter(|arg| !arg.is_empty());
        Row {
            group,
            args: args.map(unescaped).collect(),
            environment: BTreeMap::new(),
            umask: 0o022,
            given: Vec::new(),
            output: Vec::new(),
            errors: Vec::new(),
            changes: Vec::new(),
            exit: 0,
        }
    }

    fn given(mut self, step: &str) -> Row {
        self.given.push(step.to_owned());
        self
    }

    /// Exit 1, with this line on stderr after the tool's name.
    fn fails(mut self, line: &str) -> Row {
        self.errors.push(format!("cp: {line}"));
        self.exit = 1;
        self
    }

    /// One line of the fixture about an entry.
    fn changes(mut self, line: &str) -> Row {
        self.changes.push(line.to_owned());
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

/// A name or a text as the fixture writes it. Nothing in the tree needs an escape.
fn escaped(octets: &[u8]) -> String {
    match octets {
        b"" => "\"\"".to_owned(),
        _ => octets.escape_ascii().to_string().replace(' ', "\\s"),
    }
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
        match (mark, &text.split(' ').collect::<Vec<_>>()[..]) {
            ("env", [name, value]) => {
                row.environment.insert(name, unescaped(value));
            }
            ("umask", [bits]) => row.umask = octal(bits),
            ("given", _) => row.given.push(text.to_owned()),
            (">", _) => row.output.push(text.to_owned()),
            ("!", _) => row.errors.push(text.to_owned()),
            ("made" | "now" | "gone", _) => row.changes.push(line.to_owned()),
            ("exit", [code]) => row.exit = code.parse().unwrap(),
            _ => panic!("{line}"),
        }
    }
    rows
}

fn octal(digits: &str) -> u32 {
    u32::from_str_radix(digits, 8).unwrap()
}

fn time(text: &str) -> Time {
    let (seconds, nanoseconds) = text.split_once('.').expect("nanoseconds");
    assert_eq!(nanoseconds.len(), 9, "{text}");
    (seconds.parse().unwrap(), nanoseconds.parse().unwrap())
}

/// Sets the times of the entry itself.
fn set_times(path: &Path, times: [Time; 2]) {
    let path = c_path(path);
    let times = times.map(|(tv_sec, tv_nsec)| libc::timespec { tv_sec, tv_nsec });
    let itself = libc::AT_SYMLINK_NOFOLLOW;
    // SAFETY: `path` ends in a zero byte, and `times` holds two times.
    let done = unsafe { libc::utimensat(libc::AT_FDCWD, path.as_ptr(), times.as_ptr(), itself) };
    assert_eq!(done, 0, "{path:?}: {}", std::io::Error::last_os_error());
}

fn c_path(path: &Path) -> CString {
    CString::new(path.as_os_str().as_bytes()).unwrap()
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

fn set_mode(path: &Path, mode: u32) {
    std::fs::set_permissions(path, Permissions::from_mode(mode)).unwrap();
}

/// A new folder with two in it: `w`, which has the tree of the fixture and what the row
/// gives, and `else`, which has one file.
struct Place {
    outer: tempfile::TempDir,
    inner: PathBuf,
    modes: Vec<(PathBuf, u32)>,
    times: Vec<(PathBuf, [Time; 2])>,
    faults: Vec<(String, i32)>,
}

impl Place {
    fn new(given: &[String]) -> Place {
        let outer = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
        let inner = outer.path().canonicalize().unwrap().join("w");
        std::fs::create_dir(&inner).unwrap();
        set_mode(&inner, 0o755);
        std::fs::create_dir(outer.path().join("else")).unwrap();
        std::fs::write(outer.path().join("else/f"), "E").unwrap();
        let mut place = Place {
            outer,
            inner,
            modes: Vec::new(),
            times: Vec::new(),
            faults: Vec::new(),
        };
        let tree = FIXTURE.lines().filter_map(|line| line.strip_prefix("+ "));
        tree.for_each(|line| place.make(line));
        given.iter().for_each(|step| place.make(step));
        place.stamp();
        for (path, mode) in place.modes.iter().rev() {
            set_mode(path, *mode);
        }
        place
    }

    /// Gives all entries their times. A new name changes those of its folder, so the
    /// folders come after what is in them.
    fn stamp(&self) {
        for (path, times) in self.times.iter().rev() {
            set_times(path, *times);
        }
    }

    fn path(&self, name: &str) -> PathBuf {
        self.inner.join(OsStr::from_bytes(&unescaped(name)))
    }

    /// Makes what a line of the tree or of `given` names, always in `w`. Modes and times
    /// are only noted, and so is a system call that fails.
    fn make(&mut self, line: &str) {
        let words: Vec<&str> = line.split(' ').collect();
        if let ["fault", call, number] = words[..] {
            return self.faults.push((call.to_owned(), number.parse().unwrap()));
        }
        let path = self.path(words[1]);
        let (mode, times) = match words[..] {
            ["dir", _, mode, accessed, modified] => {
                std::fs::create_dir(&path).unwrap();
                (Some(mode), Some((accessed, modified)))
            }
            ["file", _, text, mode, accessed, modified] => {
                std::fs::write(&path, unescaped(text)).unwrap();
                (Some(mode), Some((accessed, modified)))
            }
            ["fifo", _, mode, accessed, modified] => {
                // SAFETY: the path ends in a zero byte.
                assert_eq!(unsafe { libc::mkfifo(c_path(&path).as_ptr(), 0o644) }, 0);
                (Some(mode), Some((accessed, modified)))
            }
            ["link", _, text, both] => {
                symlink(OsStr::from_bytes(&unescaped(text)), &path).unwrap();
                (None, Some((both, both)))
            }
            ["same", _, other] => {
                std::fs::hard_link(self.path(other), &path).unwrap();
                (None, None)
            }
            ["gone", _] => {
                std::fs::remove_file(&path).unwrap();
                self.modes.retain(|(known, _)| *known != path);
                self.times.retain(|(known, _)| *known != path);
                (None, None)
            }
            _ => panic!("given: {line}"),
        };
        if let Some(mode) = mode {
            self.modes.push((path.clone(), octal(mode)));
        }
        if let Some((accessed, modified)) = times {
            self.times.push((path, [time(accessed), time(modified)]));
        }
    }
}

/// An entry's kind, mode, contents or text, times, and which file it is.
#[derive(Clone, Debug, PartialEq)]
struct Entry {
    kind: &'static str,
    mode: u32,
    text: Vec<u8>,
    times: [Time; 2],
    file: (u64, u64),
}

/// Every entry below `dir`. All attributes are read before any contents, since reading can
/// move a time. A closed folder or file is opened for the look and closed again.
fn entries(dir: &Path) -> BTreeMap<Vec<u8>, Entry> {
    let mut found = BTreeMap::new();
    look_below(dir, Path::new(""), &mut found);
    let names: Vec<Vec<u8>> = found.keys().cloned().collect();
    for name in names {
        let path = dir.join(OsStr::from_bytes(&name));
        let entry = found.get_mut(&name).unwrap();
        entry.text = match entry.kind {
            "link" => std::fs::read_link(&path)
                .unwrap()
                .into_os_string()
                .into_vec(),
            "file" => contents(dir, &path, entry.mode),
            _ => Vec::new(),
        };
    }
    found
}

fn look_below(dir: &Path, below: &Path, found: &mut BTreeMap<Vec<u8>, Entry>) {
    for name in std::fs::read_dir(dir.join(below)).unwrap() {
        let name = below.join(name.unwrap().file_name());
        let path = dir.join(&name);
        let seen = path.symlink_metadata().unwrap();
        let mode = seen.mode() & 0o7777;
        let kind = match seen.mode() & libc::S_IFMT {
            libc::S_IFREG => "file",
            libc::S_IFDIR => "dir",
            libc::S_IFLNK => "link",
            libc::S_IFIFO => "fifo",
            other => panic!("{path:?}: kind {other:o}"),
        };
        let entry = Entry {
            kind,
            mode,
            text: Vec::new(),
            times: [
                (seen.atime(), seen.atime_nsec()),
                (seen.mtime(), seen.mtime_nsec()),
            ],
            file: (seen.dev(), seen.ino()),
        };
        found.insert(name.as_os_str().as_bytes().to_vec(), entry);
        if kind == "dir" {
            let closed = mode & 0o500 != 0o500;
            if closed {
                set_mode(&path, mode | 0o700);
            }
            look_below(dir, &name, found);
            if closed {
                set_mode(&path, mode);
            }
        }
    }
}

fn contents(dir: &Path, path: &Path, mode: u32) -> Vec<u8> {
    if let Ok(text) = std::fs::read(path) {
        return text;
    }
    let above = path.ancestors().skip(1).take_while(|above| *above != dir);
    let mut had: Vec<(&Path, u32)> = Vec::new();
    for folder in above.collect::<Vec<_>>().into_iter().rev() {
        had.push((folder, folder.metadata().unwrap().mode() & 0o7777));
        set_mode(folder, 0o700);
    }
    set_mode(path, mode | 0o400);
    let text = std::fs::read(path).unwrap();
    set_mode(path, mode);
    had.iter()
        .rev()
        .for_each(|(folder, mode)| set_mode(folder, *mode));
    text
}

/// Holds every entry open without a right to it. So its inode number does not go to a new
/// one when it is removed.
fn held(dir: &Path, names: &BTreeMap<Vec<u8>, Entry>) -> Vec<File> {
    let open = |name: &Vec<u8>| {
        let mut options = File::options();
        options.read(true);
        options.custom_flags(libc::O_PATH | libc::O_NOFOLLOW);
        // What lies in a closed folder is not reached, and not changed either.
        options.open(dir.join(OsStr::from_bytes(name))).ok()
    };
    names.keys().filter_map(open).collect()
}

/// The new, the changed and the missing entries, as the fixture writes them. A time between
/// `start` and `end` is `now`.
fn changes(
    old: &BTreeMap<Vec<u8>, Entry>,
    new: &BTreeMap<Vec<u8>, Entry>,
    start: Time,
    end: Time,
) -> Vec<String> {
    let text_of = |time: Time| match start <= time && time <= end {
        true => "now".to_owned(),
        false => format!("{}.{:09}", time.0, time.1),
    };
    // The name that stands for a file with more than one: an old one, or the first.
    let was_there = |name: &Vec<u8>| old.get(name).is_some_and(|was| was.file == new[name].file);
    let mut first: BTreeMap<(u64, u64), &Vec<u8>> = BTreeMap::new();
    let (kept, fresh): (Vec<_>, Vec<_>) = new.keys().partition(|name| was_there(name));
    for name in kept.into_iter().chain(fresh) {
        first.entry(new[name].file).or_insert(name);
    }
    let mut lines = Vec::new();
    for name in old.keys().filter(|name| !new.contains_key(*name)) {
        lines.push(format!("gone {}", escaped(name)));
    }
    for (name, entry) in new {
        let times = entry.times.map(text_of);
        let verb = match old.get(name) {
            Some(was) if was.file == entry.file => {
                let same = was.mode == entry.mode && was.text == entry.text;
                let same_time = was.times[1] == entry.times[1];
                // A new name changes the time of its folder.
                if same && (same_time || entry.kind == "dir" && times[1] == "now") {
                    continue;
                }
                "now"
            }
            _ => "made",
        };
        let (mode, shown) = (entry.mode, escaped(name));
        let what = match (first[&entry.file], entry.kind) {
            (known, _) if known != name => format!("same {shown} {}", escaped(known)),
            (_, "file") => format!("file {shown} {} {mode:o}", escaped(&entry.text)),
            (_, "link") => format!("link {shown} {}", escaped(&entry.text)),
            (_, kind) => format!("{kind} {shown} {mode:o}"),
        };
        lines.push(match what.starts_with("same ") {
            true => format!("{verb} {what}"),
            false => format!("{verb} {what} {} {}", times[0], times[1]),
        });
    }
    lines.sort();
    lines
}

/// Whether the changes are the expected ones, word by word. `now/TIME` stands for either of
/// the two: GNU reads some sources twice, so that it finds an access time of its own making,
/// and TIME is the one that this source had before.
fn agree(found: &[String], expected: &[String]) -> bool {
    let word = |(found, expected): (&str, &str)| match expected.strip_prefix("now/") {
        Some(before) => found == "now" || found == before,
        None => found == expected,
    };
    let line = |(found, expected): (&String, &String)| {
        let count = |line: &str| line.split(' ').count();
        count(found) == count(expected) && found.split(' ').zip(expected.split(' ')).all(word)
    };
    found.len() == expected.len() && found.iter().zip(expected).all(line)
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
        "chmod" => &[libc::SYS_fchmod, libc::SYS_fchmodat, SYS_FCHMODAT2],
        "symlink" => &[libc::SYS_symlinkat],
        "link" => &[libc::SYS_linkat],
        "rename" => &[libc::SYS_renameat, libc::SYS_renameat2],
        "remove" => &[libc::SYS_unlinkat],
        "readlink" => &[libc::SYS_readlinkat],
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

/// `fchmodat2`, which has this number on every architecture.
const SYS_FCHMODAT2: libc::c_long = 452;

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
    let variables = row.environment.iter();
    let environment: Vec<(Vec<u8>, Vec<u8>)> = variables
        .map(|(name, value)| (name.as_bytes().to_vec(), value.clone()))
        .collect();
    // SAFETY: `umask` cannot fail, and this process is a forked child.
    unsafe { libc::umask(row.umask) };
    for (call, number) in &place.faults {
        refuse(call, *number)?;
    }
    let seen = ken_cli::run_elaborated_program_effect_observation(
        env,
        results,
        &row.args,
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
        File::create(at("stdout")).unwrap(),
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

/// The lines of a stream as the fixture writes them, sorted.
fn lines(stream: &[u8]) -> Vec<String> {
    let text = stream.strip_suffix(b"\n").unwrap_or(stream);
    let line = |line: &[u8]| {
        let octet = |octet: &u8| match octet {
            b'\'' | b'"' => (*octet as char).to_string(),
            _ => octet.escape_ascii().to_string(),
        };
        line.iter().map(octet).collect::<String>()
    };
    let mut lines: Vec<String> = match text {
        b"" => Vec::new(),
        _ => text.split(|octet| *octet == b'\n').map(line).collect(),
    };
    lines.sort();
    lines
}

/// How a run differs from what `row` expects, if it does.
fn difference(program: &mut Option<Program>, row: &Row) -> Option<String> {
    let place = Place::new(&row.given);
    let mut before = entries(&place.inner);
    // Reading the contents has moved some times.
    place.stamp();
    for (name, entry) in &mut before {
        // What lies in a closed folder was stamped before it was closed.
        if let Ok(seen) = place.inner.join(OsStr::from_bytes(name)).symlink_metadata() {
            entry.times = [
                (seen.atime(), seen.atime_nsec()),
                (seen.mtime(), seen.mtime_nsec()),
            ];
        }
    }
    let outside = || {
        let names = entries(place.outer.path()).into_iter();
        names
            .filter(|(name, _)| !name.starts_with(b"w"))
            .map(|(name, entry)| (name, entry.mode, entry.text, entry.times[1]))
            .collect::<Vec<_>>()
    };
    let before_outside = outside();
    let held = held(&place.inner, &before);
    place.stamp();
    let start = clock(libc::CLOCK_REALTIME_COARSE);
    let seen = run(program, row, &place);
    let end = clock(libc::CLOCK_REALTIME);
    let after = entries(&place.inner);
    drop(held);
    let found = changes(&before, &after, start, end);
    let mut expected = row.changes.clone();
    expected.sort();
    let outside_kept = outside() == before_outside;
    open_up(&place.inner);

    let sorted = |lines: &[String]| {
        let mut lines = lines.to_vec();
        lines.sort();
        lines
    };
    let (output, errors) = (lines(&seen.output), lines(&seen.errors));
    let texts_right = output == sorted(&row.output) && errors == sorted(&row.errors);
    if texts_right && agree(&found, &expected) && outside_kept && seen.exit == Ok(row.exit) {
        return None;
    }
    let args: Vec<String> = row.args.iter().map(|arg| escaped(arg)).collect();
    let only = |some: &[String], others: &[String]| {
        let lines = some.iter().filter(|line| !others.contains(line));
        lines
            .map(|line| format!("\n    {line}"))
            .collect::<String>()
    };
    let (row_output, row_errors) = (sorted(&row.output), sorted(&row.errors));
    Some(format!(
        "[{}] {} with {:?}, umask {:o}, given {:?}, outside kept: {outside_kept}\n  gave     exit {:?}{}{}{}\n  expected exit {}{}{}{}",
        row.group,
        args.join(" "),
        row.environment,
        row.umask,
        row.given,
        seen.exit,
        only(&output, &row_output),
        only(&errors, &row_errors),
        only(&found, &expected),
        row.exit,
        only(&row_output, &output),
        only(&row_errors, &errors),
        only(&expected, &found),
    ))
}

/// Lets the harness remove every folder below `dir`.
fn open_up(dir: &Path) {
    set_mode(dir, 0o700);
    for entry in std::fs::read_dir(dir).unwrap() {
        let entry = entry.unwrap();
        if entry.file_type().unwrap().is_dir() {
            open_up(&entry.path());
        }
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

/// AC-1. Promise class: normative compatibility vector. How a link in the way of a file is treated without any of the new options.
#[test]
fn files_match_gnu() {
    check_group("files_match_gnu", "files");
}

/// AC-1. Promise class: normative compatibility vector. `-P`, and `-r` alone.
#[test]
fn copied_links_match_gnu() {
    check_group("copied_links_match_gnu", "copied links");
}

/// AC-1. Promise class: normative compatibility vector. `-L` and `-H`, also where a link leads back up.
#[test]
fn followed_links_match_gnu() {
    check_group("followed_links_match_gnu", "followed links");
}

/// AC-1. Promise class: normative compatibility vector. AC-2: `-d` and `--preserve=links`.
#[test]
fn names_of_one_file_match_gnu() {
    check_group("names_of_one_file_match_gnu", "names of one file");
}

/// AC-1. Promise class: normative compatibility vector. `-l`.
#[test]
fn hard_links_match_gnu() {
    check_group("hard_links_match_gnu", "hard links");
}

/// AC-1. Promise class: normative compatibility vector. `-s`.
#[test]
fn symbolic_links_match_gnu() {
    check_group("symbolic_links_match_gnu", "symbolic links");
}

/// AC-1. Promise class: normative compatibility vector. `--preserve` and `--no-preserve`.
#[test]
fn attributes_match_gnu() {
    check_group("attributes_match_gnu", "attributes");
}

/// AC-1. Promise class: normative compatibility vector. `-p`, and AC-3 for a folder without write permission.
#[test]
fn modes_and_times_match_gnu() {
    check_group("modes_and_times_match_gnu", "modes and times");
}

/// AC-1. Promise class: normative compatibility vector. `-a`, with AC-2 and AC-3.
#[test]
fn archives_match_gnu() {
    check_group("archives_match_gnu", "archives");
}

/// AC-1. Promise class: normative compatibility vector. The order of options, long names, and what is refused.
#[test]
fn options_match_gnu() {
    check_group("options_match_gnu", "options");
}

/// AC-1. Promise class: normative compatibility vector. What is said and what is left when a system call fails.
#[test]
fn faults_match_gnu() {
    check_group("faults_match_gnu", "faults");
}

/// Promise class: durable invariant of the comparison itself. MEASURED: which access times it
/// takes for the folder `n/ls` of `-aL d n`, whose source is `d/s`. CLAIMED: only GNU's `now`
/// and the time of that source. Three other folders have the same modification time.
#[test]
fn an_access_time_is_that_of_the_source() {
    let rows = gnu_rows();
    let row = rows
        .iter()
        .find(|row| row.args == [&b"-aL"[..], b"d", b"n"]);
    let changes = &row.expect("the row").changes;
    let at = changes
        .iter()
        .position(|line| line.starts_with("made dir n/ls "));
    let at = at.expect("the folder");
    let takes = |accessed: &str| {
        let mut found: Vec<String> = changes.iter().map(|line| one_time(line)).collect();
        found[at] = format!("made dir n/ls 755 {accessed} 140.000000000");
        agree(&found, changes)
    };
    assert!(takes("now") && takes("99.000000010"));
    for other in [
        "97.000000008",
        "98.000000009",
        "106.000000016",
        "140.000000000",
    ] {
        assert!(!takes(other), "{other}");
    }
}

/// A line of the fixture with the first of two times.
fn one_time(line: &str) -> String {
    let words = line.split(' ');
    let words = words.map(|word| match word.strip_prefix("now/") {
        Some(_) => "now",
        None => word,
    });
    words.collect::<Vec<_>>().join(" ")
}

/// Promise class: transition sentinel for the divergences in the tool's text that belong to
/// these options. Each row says what GNU does. A row retires when the host gains what it
/// lacks here.
#[test]
fn each_divergence_is_as_stated() {
    let row = |args: &str| Row::new("", args);
    let pipe = "not copying special file 'p'";
    let denied = |name: &str| format!("cannot stat '{name}': Capability denied");
    let inside =
        |from: &str, to: &str| format!("cannot copy a directory, '{from}', into itself, '{to}'");
    let no_times = |name: &str| format!("preserving times for '{name}': Operation not permitted");
    let rows = [
        // GNU makes a pipe.
        row("-a p n").fails(pipe),
        row("-P p n").fails(pipe),
        row("-rp p n").fails(pipe),
        row("-a p b").fails(pipe),
        row("-a a p e")
            .fails(pipe)
            .changes("made file e/a aaa 640 90.000000001 100.123456789"),
        // GNU is silent too, since something has the name.
        row("-an p b"),
        // GNU copies its own copy until the path is too long: `c/o` leads to the folder
        // that the copy goes into.
        row("-rL c e")
            .given("dir c 755 60.000000000 60.000000000")
            .given("link c/o ../e 60.000000000")
            .fails(&inside("c", "e/c"))
            .changes("made dir e/c 755 now now")
            .changes("made dir e/c/o 755 now now")
            .changes("made dir e/c/o/s 755 now now")
            .changes("made file e/c/o/x ex 644 now now"),
        row("-rL d d/n").fails(&inside("d", "d/n")),
        row("-a d d").fails(&inside("d", "d/d")),
        // GNU follows these. It copies the last one as a link, and so does the tool.
        row("-L out n")
            .given("link out ../else/f 60.000000000")
            .fails(&denied("out")),
        row("-l out n")
            .given("link out ../else/f 60.000000000")
            .fails(&denied("out")),
        row("-a out n")
            .given("link out ../else/f 60.000000000")
            .changes("made link n ../else/f 60.000000000 60.000000000"),
        row("-s d/../a n").fails(&denied("d/../a")),
        row("-l a ../else/n").fails(&denied("../else/n")),
        // The mode of the working folder is 755. GNU changes it to that of the source. If
        // both are the same, nothing is to be done.
        row("-a t/. .")
            .given("dir t 700 60.000000000 60.000000000")
            .given("file t/k k 600 60.000000000 60.000000000")
            .fails("preserving permissions for './.': Invalid argument")
            .changes("made file k k 600 60.000000000 60.000000000"),
        row("-a t/. .")
            .given("dir t 755 60.000000000 60.000000000")
            .given("file t/k k 600 60.000000000 60.000000000")
            .changes("made file k k 600 60.000000000 60.000000000"),
        // GNU gives `d/e/s` the access time 103.000000013. Here the tool has read `e/s`
        // before, unless the file system does not keep access times.
        row("-a e ld/.")
            .changes("made dir d/e 755 98.000000009 140.000000000")
            .changes("made dir d/e/s 755 now/103.000000013 150.000000000")
            .changes("made file d/e/x ex 644 104.000000014 400.000000000"),
        // GNU gives no mode if the times cannot be set: 600 for `a`, and 700 for `ro_d`.
        row("-p a n")
            .given("fault utimensat 1")
            .fails(&no_times("n"))
            .changes("made file n aaa 640 now now"),
        row("-p su n")
            .given("fault utimensat 1")
            .fails(&no_times("n"))
            .changes("made file n su 751 now now"),
        row("-p a b")
            .given("fault utimensat 1")
            .fails(&no_times("b"))
            .changes("now file b aaa 640 91.000000002 now"),
        row("-a ro_d n")
            .given("fault utimensat 1")
            .fails(&no_times("n"))
            .fails(&no_times("n/q"))
            .changes("made dir n 555 now now")
            .changes("made file n/q q 644 now now"),
    ];
    check_rows("each_divergence_is_as_stated", &rows);
}
