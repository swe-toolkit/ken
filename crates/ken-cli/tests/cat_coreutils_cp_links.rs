//! APP-COREUTILS-CP-LINKS-AND-ATTRIBUTES and APP-COREUTILS-CP-REPLACING:
//! `examples/cp/cp.ken.md`, checked and run with the options for links, modes and times, and
//! with those about a file that is there already.
//!
//! `fixtures/coreutils_cp/gnu.txt` has a tree of names, the arguments, and what GNU
//! coreutils 9.7 `cp` gave for them in that tree with `LC_ALL=C`. `replacing.txt` has more
//! rows in the same tree. No test runs a `cp` program. The tests named `*_as_stated` pin the
//! tool's own answers and say what GNU does.
//!
//! GNU copies two names of one file in the order in which the file system lists them. Where
//! that shows, a row has two answers, one for each order, and the tool must give one of them.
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
const REPLACING: &str = include_str!("fixtures/coreutils_cp/replacing.txt");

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
    /// What is on standard input.
    input: Vec<u8>,
    /// What the folder has besides the tree of the fixture, and which system calls fail.
    given: Vec<String>,
    /// One answer, or two if they depend on the order in which a folder is listed.
    answers: Vec<Answer>,
}

/// The lines of both streams, the exit code, and what has changed in the folder.
#[derive(Clone, Debug, Default)]
struct Answer {
    output: Vec<String>,
    errors: Vec<String>,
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
            input: Vec::new(),
            given: Vec::new(),
            answers: vec![Answer::default()],
        }
    }

    fn answer(&mut self) -> &mut Answer {
        self.answers.last_mut().expect("an answer")
    }

    fn given(mut self, step: &str) -> Row {
        self.given.push(step.to_owned());
        self
    }

    /// Exit 1, with this line on stderr.
    fn fails(mut self, line: &str) -> Row {
        self.answer().errors.push(format!("cp: {line}"));
        self.answer().exit = 1;
        self
    }

    fn answers(mut self, input: &str) -> Row {
        self.input = input.into();
        self
    }

    fn prints(mut self, line: &str) -> Row {
        self.answer().output.push(line.to_owned());
        self
    }

    /// A change, as the fixture writes it.
    fn changes(mut self, line: &str) -> Row {
        self.answer().changes.push(line.to_owned());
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

/// The rows of the fixtures, in order. Their first lines say what the marks mean.
fn gnu_rows() -> Vec<Row> {
    let mut rows: Vec<Row> = Vec::new();
    let mut group = "";
    for line in FIXTURE.lines().chain(REPLACING.lines()) {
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
            ("stdin", _) => row.input = unescaped(text),
            ("given", _) => row.given.push(text.to_owned()),
            (">", _) => row.answer().output.push(text.to_owned()),
            ("!", _) => row.answer().errors.push(text.to_owned()),
            ("made" | "now" | "gone", _) => row.answer().changes.push(line.to_owned()),
            ("exit", [code]) => row.answer().exit = code.parse().unwrap(),
            ("or", _) => row.answers.push(Answer::default()),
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
            [kind @ ("fifo" | "socket"), _, mode, accessed, modified] => {
                let kind = match kind {
                    "fifo" => libc::S_IFIFO,
                    _ => libc::S_IFSOCK,
                };
                // SAFETY: the path ends in a zero byte.
                assert_eq!(
                    unsafe { libc::mknod(c_path(&path).as_ptr(), kind | 0o644, 0) },
                    0
                );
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
            ["times", _, accessed, modified] => (None, Some((accessed, modified))),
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

/// The folder `dir`, as `.`, and every entry below it. All attributes are read before any
/// contents, since reading can move a time. A closed folder or file is opened for the look and
/// closed again.
fn entries(dir: &Path) -> BTreeMap<Vec<u8>, Entry> {
    let mut found = BTreeMap::new();
    note(dir, Path::new("."), &mut found);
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

/// Notes the attributes of one entry.
fn note(dir: &Path, name: &Path, found: &mut BTreeMap<Vec<u8>, Entry>) -> (&'static str, u32) {
    let path = dir.join(name);
    let seen = path.symlink_metadata().unwrap();
    let mode = seen.mode() & 0o7777;
    let kind = match seen.mode() & libc::S_IFMT {
        libc::S_IFREG => "file",
        libc::S_IFDIR => "dir",
        libc::S_IFLNK => "link",
        libc::S_IFIFO => "fifo",
        libc::S_IFSOCK => "socket",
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
    (kind, mode)
}

fn look_below(dir: &Path, below: &Path, found: &mut BTreeMap<Vec<u8>, Entry>) {
    for name in std::fs::read_dir(dir.join(below)).unwrap() {
        let name = below.join(name.unwrap().file_name());
        let path = dir.join(&name);
        let (kind, mode) = note(dir, &name, found);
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
/// `start` and `end` is `now`. An old entry is left out if nothing but the usual has happened to
/// it: its access time is the old one or `now`, and so is the time of a folder.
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
                // A new name changes the time of its folder, and reading an entry its access
                // time. Any other time was set by the program.
                let written = same_time || entry.kind == "dir" && times[1] == "now";
                let read = was.times[0] == entry.times[0] || times[0] == "now";
                if same && written && read {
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

impl Answer {
    /// Whether a run gave this answer. The order of the lines does not count.
    fn takes(&self, gave: &Answer) -> bool {
        let sorted = |lines: &[String]| {
            let mut lines = lines.to_vec();
            lines.sort();
            lines
        };
        gave.exit == self.exit
            && sorted(&gave.output) == sorted(&self.output)
            && sorted(&gave.errors) == sorted(&self.errors)
            && agree(&sorted(&gave.changes), &sorted(&self.changes))
    }

    /// The lines that the other answer does not have.
    fn without(&self, other: &Answer) -> String {
        let only = |some: &[String], others: &[String]| {
            let lines = some.iter().filter(|line| !others.contains(line));
            let lines = lines.map(|line| format!("\n    {line}"));
            lines.collect::<String>()
        };
        [
            only(&self.output, &other.output),
            only(&self.errors, &other.errors),
            only(&self.changes, &other.changes),
        ]
        .concat()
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
/// anything. The number 0 stands for the end of the process at that call.
fn refuse(call: &str, number: i32) -> Result<(), String> {
    let calls: &[libc::c_long] = match call {
        "utimensat" => &[libc::SYS_utimensat],
        "chmod" => &[libc::SYS_fchmod, libc::SYS_fchmodat, SYS_FCHMODAT2],
        "symlink" => &[libc::SYS_symlinkat],
        "link" => &[libc::SYS_linkat],
        "rename" => &[libc::SYS_renameat, libc::SYS_renameat2],
        "remove" => &[libc::SYS_unlinkat],
        "readlink" => &[libc::SYS_readlinkat],
        "write" => &[libc::SYS_pwrite64],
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
        let refusal = match number {
            0 => libc::SECCOMP_RET_KILL_PROCESS,
            _ => libc::SECCOMP_RET_ERRNO | number as u32,
        };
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
        if *number == 0 {
            let none = libc::rlimit {
                rlim_cur: 0,
                rlim_max: 0,
            };
            // SAFETY: `none` is a valid limit. A process that is ended leaves no core file.
            unsafe { libc::setrlimit(libc::RLIMIT_CORE, &none) };
        }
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
    std::fs::write(at("stdin"), &row.input).unwrap();
    let streams = [
        File::open(at("stdin")).unwrap(),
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

/// The lines of a stream as the fixture writes them, sorted. A space at the end of a line is
/// `\s`, and a last line without its end has `\c`.
fn lines(stream: &[u8]) -> Vec<String> {
    let line = |line: &[u8]| {
        let octet = |octet: &u8| match octet {
            b'\'' | b'"' => (*octet as char).to_string(),
            _ => octet.escape_ascii().to_string(),
        };
        let text = line.iter().map(octet).collect::<String>();
        match text.strip_suffix(' ') {
            Some(start) => format!("{start}\\s"),
            None => text,
        }
    };
    let mut lines: Vec<String> = stream.split(|octet| *octet == b'\n').map(line).collect();
    match lines.pop() {
        Some(last) if !last.is_empty() => lines.push(format!("{last}\\c")),
        _ => {}
    }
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
    let outside_kept = outside() == before_outside;
    open_up(&place.inner);

    let gave = Answer {
        output: lines(&seen.output),
        errors: lines(&seen.errors),
        changes: found,
        exit: *seen.exit.as_ref().unwrap_or(&-1),
    };
    if outside_kept && row.answers.iter().any(|answer| answer.takes(&gave)) {
        return None;
    }
    let args: Vec<String> = row.args.iter().map(|arg| escaped(arg)).collect();
    let mut text = format!(
        "[{}] {} with {:?}, umask {:o}, given {:?}, outside kept: {outside_kept}\n  gave {:?}",
        row.group,
        args.join(" "),
        row.environment,
        row.umask,
        row.given,
        seen.exit,
    );
    for answer in &row.answers {
        text += &format!("\n  not here{}", gave.without(answer));
        text += &format!("\n  expected exit {}{}", answer.exit, answer.without(&gave));
    }
    Some(text)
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

/// AC-1. Promise class: normative compatibility vector. How a link in the way of a file is
/// treated without any of the new options.
#[test]
fn files_match_gnu() {
    check_group("files_match_gnu", "files");
}

/// AC-1. Promise class: normative compatibility vector. `-P`, and `-r` alone.
#[test]
fn copied_links_match_gnu() {
    check_group("copied_links_match_gnu", "copied links");
}

/// AC-1. Promise class: normative compatibility vector. `-L` and `-H`, also where a link leads
/// back up.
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

/// AC-1. Promise class: normative compatibility vector. `-p`, and AC-3 for a folder without
/// write permission.
#[test]
fn modes_and_times_match_gnu() {
    check_group("modes_and_times_match_gnu", "modes and times");
}

/// AC-1. Promise class: normative compatibility vector. `-a`, with AC-2 and AC-3.
#[test]
fn archives_match_gnu() {
    check_group("archives_match_gnu", "archives");
}

/// AC-1. Promise class: normative compatibility vector. The order of options, long names, and
/// what is refused.
#[test]
fn options_match_gnu() {
    check_group("options_match_gnu", "options");
}

/// AC-1. Promise class: normative compatibility vector. What is said and what is left when a
/// system call fails.
#[test]
fn faults_match_gnu() {
    check_group("faults_match_gnu", "faults");
}

/// CP-REPLACING AC-1. Promise class: normative compatibility vector. `--remove-destination`,
/// and `-f`.
#[test]
fn removal_first_matches_gnu() {
    check_group("removal_first_matches_gnu", "removed first");
}

/// CP-REPLACING AC-1. Promise class: normative compatibility vector. `-i`, and what an answer is.
#[test]
fn questions_match_gnu() {
    check_group("questions_match_gnu", "questions");
}

/// CP-REPLACING AC-1. Promise class: normative compatibility vector. `-u`, `--update` and `-n`.
#[test]
fn updates_match_gnu() {
    check_group("updates_match_gnu", "updates");
}

/// CP-REPLACING AC-1. Promise class: normative compatibility vector. `-b`, `-S`, the two
/// variables, and `cp -bf a a`.
#[test]
fn backups_match_gnu() {
    check_group("backups_match_gnu", "backups");
}

/// CP-REPLACING AC-1. Promise class: normative compatibility vector. `-b` and
/// `--remove-destination` when both names lead to one file.
#[test]
fn names_of_backups_match_gnu() {
    check_group("names_of_backups_match_gnu", "two names and a backup");
}

/// CP-REPLACING AC-1. Promise class: normative compatibility vector. `--parents` and
/// `--strip-trailing-slashes`.
#[test]
fn parents_match_gnu() {
    check_group("parents_match_gnu", "parents");
}

/// CP-PIPE-AND-PASSED-DIRECTORIES AC-1. Promise class: normative compatibility vector. A
/// link to a pipe or a socket, with `-l` and `-s`, where something has the name already.
/// Links to a symbolic link and to a plain file are the controls.
#[test]
fn special_files_match_gnu() {
    check_group("special_files_match_gnu", "special files");
}

/// CP-PIPE-AND-PASSED-DIRECTORIES AC-1. Promise class: normative compatibility vector. The
/// modes and times of the directories that `--parents` makes when a file or nothing stands
/// on the way, with other modes and masks. The controls get as far as the copy.
#[test]
fn ways_that_end_match_gnu() {
    check_group("ways_that_end_match_gnu", "ways that end");
}

/// CP-REPLACING AC-1. Promise class: normative compatibility vector. `--attributes-only`,
/// `--sparse`, `--reflink`, `--debug`, `-x`, `--copy-contents` and `--keep-directory-symlink`.
#[test]
fn contents_match_gnu() {
    check_group("contents_match_gnu", "contents");
}

/// CP-REPLACING AC-3. Promise class: normative compatibility vector. Pairs of options that
/// the groups above do not have. With them, each two of the 14 options about a file that is
/// there stand together in a row.
#[test]
fn pairs_of_options_match_gnu() {
    check_group("pairs_of_options_match_gnu", "pairs of options");
}

/// CP-REPLACING AC-1. Promise class: normative compatibility vector. What excludes what, and
/// short beginnings of names and words.
#[test]
fn words_match_gnu() {
    check_group("words_match_gnu", "words");
}

/// CP-REPLACING AC-1. Promise class: normative compatibility vector. Random commands with two
/// or more of these options.
#[test]
fn mixed_options_match_gnu() {
    check_group("mixed_options_match_gnu", "mixed");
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
    let changes = &row.expect("the row").answers[0].changes;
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

/// Promise class: durable invariant of the comparison itself. MEASURED: every row with two
/// answers, against each of them and against both mixtures of their changes. CLAIMED: a run
/// may copy two names in either order, and a mixture passes only if no source shows that it
/// was read, as in a file system that keeps no access times. THE GAP: none known.
#[test]
fn a_row_takes_each_order_and_no_mixture() {
    let rows = gnu_rows();
    let two = |row: &&Row| row.answers.len() > 1;
    let mut mixtures = 0;
    for row in rows.iter().filter(two) {
        let takes = |gave: &Answer| row.answers.iter().any(|answer| answer.takes(gave));
        let told = |answer: &Answer| Answer {
            changes: answer.changes.iter().map(|line| one_time(line)).collect(),
            ..answer.clone()
        };
        let [first, second] = &row.answers[..] else {
            panic!("{row:?}");
        };
        let (first, second) = (told(first), told(second));
        assert!(takes(&first) && takes(&second), "{row:?}");
        // What is made of one of the two names, and all else from the other answer.
        let of_one = |line: &&String| {
            let name = line.split(' ').nth(2).unwrap_or_default();
            name.ends_with("/x") || name.ends_with("/1")
        };
        for (one, other) in [(&first, &second), (&second, &first)] {
            let mut mixed = one.clone();
            mixed.changes.retain(|line| !of_one(&line));
            mixed
                .changes
                .extend(other.changes.iter().filter(of_one).cloned());
            if mixed.takes(one) || mixed.takes(other) {
                continue;
            }
            // An access time that shows the reading, or a link to the other name.
            let shows = |line: &String| {
                let common = first.changes.contains(line) && second.changes.contains(line);
                !common && (line.contains(" now ") || line.starts_with("made same "))
            };
            let order_shows = mixed.changes.iter().any(shows);
            assert!(!takes(&mixed) || !order_shows, "{row:?}: {mixed:?}");
            mixtures += 1;
        }
    }
    assert!(mixtures > 0);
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

/// Promise class: normative compatibility vector, GNU coreutils 9.7 `cp` with `LC_ALL=C`. The
/// working folder has the mode 755. A copy onto it gives it the mode and the times of the
/// source, if they are kept, by every name that it has. If they are not kept, its access time
/// stays as it was or is that of a reading.
#[test]
fn a_copy_onto_the_working_folder_matches_gnu() {
    let row = |args: &str, mode: &str| {
        Row::new("", args)
            .given(&format!("dir t {mode} 60.000000000 60.000000000"))
            .given("file t/k k 600 60.000000000 60.000000000")
            .given("link here . 60.000000000")
            .given("times . 50.000000000 50.000000000")
    };
    let kept = "made file k k 600 60.000000000 60.000000000";
    let becomes = |mode: &str| format!("now dir . {mode} 60.000000000 60.000000000");
    let mut rows = Vec::new();
    for mode in ["700", "755", "555", "1777"] {
        rows.push(row("-a t/. .", mode).changes(kept).changes(&becomes(mode)));
    }
    for args in ["-rp t/. .", "-a t/. ./", "-a t/. ./.", "-a t/. here/"] {
        rows.push(row(args, "700").changes(kept).changes(&becomes("700")));
    }
    // Neither is kept, the mode, or the times.
    let now = "made file k k 600 now now";
    let fresh = |args: &str| row(args, "700");
    rows.push(fresh("-r t/. .").changes(now));
    rows.push(
        fresh("-r --preserve=mode t/. .")
            .changes(now)
            .changes("now dir . 700 now/50.000000000 now"),
    );
    rows.push(
        fresh("-r --preserve=timestamps t/. .")
            .changes(kept)
            .changes(&becomes("755")),
    );
    check_rows("a_copy_onto_the_working_folder_matches_gnu", &rows);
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

/// Promise class: transition sentinel for the divergences in the tool's text that belong to
/// the options about a file that is there. Each row says what GNU does.
#[test]
fn each_divergence_in_replacing_is_as_stated() {
    let row = |args: &str| Row::new("", args);
    let denied = "cannot open 'zero' for reading: Permission denied";
    let no_clone = |to: &str| format!("failed to clone '{to}' from 'a': Operation not supported");
    let full = |name: &str| format!("error writing '{name}': No space left on device");
    let plain = "copy offload: avoided, reflink: no, sparse detection: no";
    let destroys = "backing up 'a' might destroy source;  'a~' not copied";
    let made_b = "made file b aaa 640 now now";
    let old = "file e/a q 644 60.000000000 60.000000000";
    let long = |count: usize| "n".repeat(count);
    let rows = [
        // GNU has removed or emptied the old file by then.
        row("--remove-destination zero a").fails(denied),
        row("--remove-destination -v zero a")
            .fails(denied)
            .prints("'zero' -> 'a'"),
        row("-adv zero a").fails(denied).prints("'zero' -> 'a'"),
        row("--remove-destination b a")
            .given("fault write 28")
            .fails(&full("a")),
        row("--preserve=links b a")
            .given("fault write 28")
            .fails(&full("a")),
        row("-f b ro").given("fault write 28").fails(&full("ro")),
        row("--remove-destination -s a e/x")
            .fails("e/x: can make relative symbolic links only in current directory"),
        row("-P la b")
            .given("fault symlink 28")
            .fails("cannot create symbolic link 'b': No space left on device"),
        row("-sdv b e/ha")
            .given("same e/ha a")
            .fails("e/ha: can make relative symbolic links only in current directory")
            .prints("'b' -> 'e/ha'"),
        row("-rs d/s/. e/s")
            .given("fifo d/s/p 644 60.000000000 60.000000000")
            .given("file e/s/p P 600 60.000000000 60.000000000")
            .fails("e/s/./p: can make relative symbolic links only in current directory")
            .fails("e/s/./y: can make relative symbolic links only in current directory"),
        // GNU does not print the line of the copy.
        row("-Pv la ro_d/q")
            .fails("cannot remove 'ro_d/q': Permission denied")
            .prints("'la' -> 'ro_d/q'"),
        row("-dv a ro_d/q")
            .given("same q ro_d/q")
            .fails("cannot remove 'ro_d/q': Permission denied")
            .prints("'a' -> 'ro_d/q'"),
        // GNU removes the old file in a step of its own, and says the same if that fails.
        row("-P la b")
            .given("fault rename 16")
            .fails("cannot remove 'b': Device or resource busy"),
        row("-d b a")
            .given("fault rename 16")
            .fails("cannot remove 'a': Device or resource busy"),
        row("--remove-destination b a")
            .given("fault rename 13")
            .fails("cannot remove 'a': Permission denied"),
        row("--reflink=always a b").fails(&no_clone("b")),
        row("--reflink=always -f a ro").fails(&no_clone("ro")),
        row("--reflink --remove-destination a b").fails(&no_clone("b")),
        // GNU names the missing folder.
        row("--reflink a no/n").fails(&no_clone("no/n")),
        // GNU removes the link and then finds no source.
        row("--remove-destination la la").changes("made file la aaa 640 now now"),
        row("--remove-destination -l la la").changes("made same la a"),
        // GNU replaces the link `a~` by the backup and then cannot read it.
        row("-bP a~ a")
            .given("link a~ b 60.000000000")
            .fails(destroys),
        // GNU cuts these names and makes a backup.
        row(&format!("-b b {}", long(255)))
            .given(&format!(
                "file {} k 644 60.000000000 60.000000000",
                long(255)
            ))
            .fails(&format!(
                "cannot backup '{}': File name too long",
                long(255)
            )),
        row(&format!("-S {} b a", long(255))).fails("cannot backup 'a': File name too long"),
        // GNU fails with `File exists` for `e/a`, since it has made a folder before.
        row("--parents d/x a e")
            .given(old)
            .changes("made dir e/d 700 now now")
            .changes("made file e/d/x xx 600 now now")
            .changes("now file e/a aaa 644 60.000000000 now"),
        row("--parents -n d/x a e")
            .given(old)
            .changes("made dir e/d 700 now now")
            .changes("made file e/d/x xx 600 now now"),
        row("--parents -b d/x a e")
            .given(old)
            .changes("made dir e/d 700 now now")
            .changes("made file e/d/x xx 600 now now")
            .changes("made file e/a aaa 640 now now")
            .changes("made file e/a~ q 644 60.000000000 60.000000000"),
        row("--parents -r d/s/. e")
            .changes("made dir e/d 700 now now")
            .changes("made dir e/d/s 755 now now")
            .changes("made file e/d/s/y yy 644 now now"),
        // GNU goes there.
        row("--parents d/../a e")
            .fails("failed to get attributes of 'd/..': Capability denied")
            .changes("made dir e/d 700 now now"),
        // GNU says `failed to preserve times for`.
        row("--parents -p d/s/y e")
            .given("fault utimensat 1")
            .fails("preserving times for 'e/d/s': Operation not permitted")
            .fails("preserving times for 'e/d/s/y': Operation not permitted")
            .changes("made dir e/d 700 now now")
            .changes("made dir e/d/s 700 now now")
            .changes("made file e/d/s/y yy 644 now now"),
        // GNU copies in another way and says so.
        row("--debug a n")
            .prints("'a' -> 'n'")
            .prints(plain)
            .changes("made file n aaa 640 now now"),
        row("--debug --sparse=always --remove-destination a b")
            .prints("'a' -> 'b'")
            .prints("removed 'b'")
            .prints(plain)
            .changes(made_b),
        row("--debug zero n").prints("'zero' -> 'n'").fails(denied),
        // GNU reads the pipe, and waits for a writer.
        row("--copy-contents p n").fails("not copying special file 'p'"),
        row("--copy-contents -r p n").fails("not copying special file 'p'"),
        // GNU makes a pipe and a backup, or asks first.
        row("-rb p a").fails("not copying special file 'p'"),
        row("-ri p b")
            .answers(
                "y
",
            )
            .fails("overwrite 'b'? cp: not copying special file 'p'"),
        // GNU replaces a pipe that nobody may write to.
        row("-f a p2")
            .given("fifo p2 0 60.000000000 60.000000000")
            .fails("not writing to special file 'p2'"),
        // GNU removes `b` and makes no backup.
        row("-rb d/s/. b")
            .changes("made dir b 755 now now")
            .changes("made file b/y yy 644 now now")
            .changes("made file b~ bbbbb 755 91.000000002 200.000000000"),
        // GNU says this of each entry in the folder.
        row("-a --remove-destination ld/. d").fails("'ld/.' and 'd/.' are the same file"),
        row("-ab ld/. d").fails("'ld/.' and 'd/.' are the same file"),
        // GNU removes the newer `e/ha` and makes it another name of `e/a`.
        row("-u a ha e")
            .given("file e/a new 644 60.000000000 500.000000000")
            .given("file e/ha neu 644 60.000000000 500.000000000"),
    ];
    check_rows("each_divergence_in_replacing_is_as_stated", &rows);
}

/// CP-REPLACING AC-2. Promise class: normative compatibility vector, for what the tool itself
/// says. With `-b` the copy is made before the old file is renamed. MEASURED: commands that
/// fail with an older backup there, or whose source is a link to one. CLAIMED: after each of
/// them every old text is there, and the first part has those where GNU loses one. THE GAP:
/// the last rename may fail, and no row has that.
#[test]
fn a_backup_loses_no_text_as_stated() {
    let older = "file a~ older 644 60.000000000 60.000000000";
    let to_older = "link l a~ 60.000000000";
    let kept_a = "made same a~ ha";
    let row = |args: &str| Row::new("", args).given(older);
    let denied = "cannot open 'zero' for reading: Permission denied";
    let elsewhere = "can make relative symbolic links only in current directory";
    let destroys = "backing up 'a' might destroy source;  'l' not copied";
    let first_number = |folder: &str, mode: &str| {
        Row::new("", &format!("--backup=numbered b {folder}/a"))
            .given(&format!("dir {folder} {mode} 60.000000000 60.000000000"))
            .given(&format!(
                "file {folder}/a old 644 60.000000000 60.000000000"
            ))
            .given(&format!(
                "file {folder}/a.~1~ older 644 60.000000000 60.000000000"
            ))
    };
    let rows = [
        // GNU does not end.
        first_number("shut", "300").fails("cannot backup 'shut/a': File exists"),
        Row::new("", "-bf --backup=numbered shut/a shut/a")
            .given("dir shut 300 60.000000000 60.000000000")
            .given("file shut/a old 644 60.000000000 60.000000000")
            .given("file shut/a.~1~ older 644 60.000000000 60.000000000")
            .fails("cannot backup 'shut/a': File exists"),
        Row::new("", "-r --backup=numbered d/s shut/a")
            .given("dir shut 300 60.000000000 60.000000000")
            .given("file shut/a old 644 60.000000000 60.000000000")
            .given("file shut/a.~1~ older 644 60.000000000 60.000000000")
            .fails("cannot backup 'shut/a': File exists"),
        // As with GNU, if the folder can be listed.
        first_number("open", "755")
            .changes("made file open/a bbbbb 755 now now")
            .changes("made file open/a.~2~ old 644 60.000000000 60.000000000"),
        // GNU loses the source, or the older backup. `a` has its text now.
        row("-b l a")
            .given(to_older)
            .changes("made file a older 644 now now")
            .changes(kept_a),
        row("-bl l a")
            .given(to_older)
            .changes("made file a older 644 60.000000000 60.000000000")
            .changes(kept_a),
        row("-bs l a").given(to_older).fails(destroys),
        // The older backup has another name, so its text stays.
        row("-bs l a")
            .given(to_older)
            .given("same more a~")
            .changes("made link a l now now")
            .changes(kept_a),
        // GNU loses the older backup.
        row("-b zero a").fails(denied),
        row("-bf zero a").fails(denied),
        row("-b b a")
            .given("fault write 28")
            .fails("error writing 'a': No space left on device"),
        row("-b -s b e/x")
            .given("file e/x~ older 644 60.000000000 60.000000000")
            .fails(&format!("e/x: {elsewhere}")),
        // GNU gives the old file its name back, and says so.
        Row::new("", "-bv -s a e/x")
            .prints("'a' -> 'e/x' (backup: 'e/x~')")
            .fails(&format!("e/x: {elsewhere}")),
        // GNU does not print the line of the copy.
        Row::new("", "-bv a ro_d/q")
            .prints("'a' -> 'ro_d/q' (backup: 'ro_d/q~')")
            .fails("cannot backup 'ro_d/q': Permission denied"),
        Row::new("", "-bv b a")
            .given("dir a~ 755 60.000000000 60.000000000")
            .prints("'b' -> 'a' (backup: 'a~')")
            .fails("cannot backup 'a': Is a directory"),
        // GNU keeps the old file and not the copy.
        Row::new("", "-b -p b a")
            .given("fault utimensat 1")
            .fails("preserving times for 'a': Operation not permitted")
            .changes("made file a bbbbb 755 now now")
            .changes(kept_a),
    ];
    check_rows("a_backup_loses_no_text_as_stated", &rows);
}

/// Promise class: normative compatibility vector, for what the tool itself says. MEASURED:
/// commands with `-b` whose way to the source, or whose earlier copy, is the file that gets
/// another name. CLAIMED: the tool copies there, while GNU renames that file first and then
/// fails. THE GAP: none known.
#[test]
fn a_backup_of_the_way_to_the_source_is_as_stated() {
    let row = |args: &str| {
        let row = Row::new("", args).given("link lla la 60.000000000");
        row.given("same hla la")
    };
    let mut asked = row("--no-preserve=mode -i -bu d/lx ld")
        .answers("y\n")
        .changes("made file d/lx xx 644 now now")
        .changes("made link d/lx~ x now/60.000000000 60.000000000");
    let question = "cp: overwrite 'ld/lx'?\\s\\c".to_owned();
    asked.answer().errors.push(question);
    let through = |args: &str| {
        row(args)
            .prints("'lla' -> 'la' (backup: 'la~')")
            .changes("made file la aaa 640 now now")
            .changes("made same la~ hla")
    };
    let rows = [
        through("-bv lla la"),
        through("-bfv lla la"),
        through("-uvb lla la"),
        row("-lvb la la")
            .prints("'la' -> 'la' (backup: 'la~')")
            .changes("made same la a")
            .changes("made same la~ hla"),
        row("-lvb hla hla")
            .prints("'hla' -> 'hla' (backup: 'hla~')")
            .changes("made same hla a")
            .changes("made same hla~ la"),
        row("-lvb lla lla")
            .prints("'lla' -> 'lla' (backup: 'lla~')")
            .changes("made link lla~ la now/60.000000000 60.000000000")
            .changes("made same lla a"),
        asked,
        // GNU says `File exists`.
        row("-b b ha")
            .given("same ha~ ha")
            .changes("made file ha bbbbb 755 now now"),
        // GNU finds no `e/a` for the second name.
        row("-a --backup=t a ha a e")
            .changes("made file e/a aaa 640 90.000000001 100.123456789")
            .changes("made same e/ha e/a")
            .changes("made same e/a.~1~ e/a"),
    ];
    check_rows("a_backup_of_the_way_to_the_source_is_as_stated", &rows);
}

/// CP-REPLACING AC-2. Promise class: durable invariant. A run that is killed in the middle of
/// a copy that takes the place of a file leaves the old text, under its own name or under
/// that of the backup.
#[test]
fn a_killed_run_leaves_the_old_file() {
    // The arguments, the call at which the process ends, where the text of `a` is then, and
    // the other names that are new.
    let cases: [(&str, &str, &str, &[&str]); 9] = [
        ("--remove-destination b a", "write", "a", &[".cp-*"]),
        ("--remove-destination b a", "rename", "a", &[".cp-*"]),
        ("--preserve=links b a", "write", "a", &[".cp-*"]),
        ("-P la2 a", "rename", "a", &[".cp-*"]),
        ("-lf b a", "rename", "a", &[".cp-*"]),
        ("-b b a", "rename", "a", &[".cp-*"]),
        ("-b b a", "write", "a", &[".cp-*"]),
        ("--backup=numbered b a", "write", "a", &[".cp-*"]),
        ("-b -P la2 a", "symlink", "a", &[]),
    ];
    let work = || {
        let mut program = Some(checked_tool());
        for (args, call, old, new) in cases {
            let row = Row::new("", args)
                .given("link la2 b 60.000000000")
                .given(&format!("fault {call} 0"));
            let place = Place::new(&row.given);
            let before = entries(&place.inner);
            let seen = run(&mut program, &row, &place);
            let after = entries(&place.inner);
            let name = |name: &Vec<u8>| {
                let name = String::from_utf8(name.clone()).unwrap();
                match name.strip_prefix(".cp-") {
                    Some(letters) if letters.len() == 16 => ".cp-*".to_owned(),
                    _ => name,
                }
            };
            let of = |found: &BTreeMap<Vec<u8>, Entry>, key: &str| {
                let entry = found.get(key.as_bytes()).map(|entry| entry.text.clone());
                entry.unwrap_or_default()
            };
            assert!(seen.exit.is_err(), "{args} at {call}: {:?}", seen.exit);
            assert_eq!(of(&after, old), b"aaa", "{args} at {call}: {old}");
            let was = |key: &&Vec<u8>| match before.get(*key) {
                Some(entry) => entry.file == after[*key].file,
                None => false,
            };
            let fresh: Vec<String> = after.keys().filter(|key| !was(key)).map(name).collect();
            assert_eq!(fresh, new, "{args} at {call}");
            assert_eq!(of(&after, "b"), b"bbbbb", "{args} at {call}: the source");
        }
    };
    std::thread::scope(|scope| {
        let worker = std::thread::Builder::new().stack_size(STACK);
        let worker = worker.spawn_scoped(scope, work).unwrap();
        worker.join().expect("every old text is there");
    });
}
