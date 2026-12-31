//! Runs a literate file tool of `examples/` on recorded commands and compares all that it says
//! and leaves behind.
//!
//! The test that uses this module names the tool, `TOOL`, and its recorded files, `FIXTURES`.
//! The first of them has the tree in which every command runs, and says in its first lines
//! what its marks mean. A row with the mark `bare` has only the entries that it gives.
//! `IN_ORDER` says whether the order of the lines on a stream counts. A tool that prints a
//! line for each entry of a folder takes them in the order of the host.
//!
//! Every row has a new folder and compares all of its entries before and after: which names
//! are one file, the kind, the mode, the contents or the text of a link, and both times to
//! the nanosecond. So a row that names no entry also says that nothing was made or changed.
//!
//! A test of owners runs behind the library of `support/stated_owners.rs`, which states the
//! accounts and who has each file. The changes of owners that a run has asked for are then
//! among the lines that are compared, and so is [their order](same_order_of_calls).
//!
//! A row can also give what stands at the other end of a pipe, and says then what came through
//! it: see [`Ends`].
//!
//! A `ken run` of a tool spends most of its time checking it. So a row test checks the tool
//! once, forks, and runs the checked program in one child for each row, on the real host, with
//! the library function behind `ken run`.
#![allow(dead_code)] // Each including test binary uses a subset.

use std::collections::{BTreeMap, BTreeSet};
use std::ffi::{CString, OsStr};
use std::fs::{File, Permissions};
use std::io::{ErrorKind, Read, Write};
use std::os::fd::{AsRawFd, OwnedFd};
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::os::unix::fs::{symlink, MetadataExt, OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use ken_elaborator::modules::{discover_source_path, SourcePathKind};
use ken_elaborator::{ElabEnv, ElabResult};

use super::{FIXTURES, IN_ORDER, TOOL};

#[path = "stated_owners.rs"]
pub mod stated_owners;
use stated_owners::Rights;

// One row in a forked child, without the checking.
pub const ROW: Duration = Duration::from_secs(120);

// The stack `ken run` gives its elaboration and evaluation thread
// (`CLI_ELABORATION_STACK_BYTES` in ken-cli's main.rs). Stated so that these rows run
// on what the command runs on, not on the harness's default.
pub const STACK: usize = 256 * 1024 * 1024;

pub fn tool() -> PathBuf {
    let page = format!("../../examples/{TOOL}/{TOOL}.ken.md");
    Path::new(env!("CARGO_MANIFEST_DIR")).join(page)
}

/// Seconds since 1970 and the nanoseconds after them.
pub type Time = (i64, i64);

/// Arguments and what must come of them.
#[derive(Clone, Debug)]
pub struct Row {
    pub group: &'static str,
    pub args: Vec<Vec<u8>>,
    pub environment: BTreeMap<&'static str, Vec<u8>>,
    pub umask: u32,
    /// What is on standard input.
    pub input: Vec<u8>,
    /// What the folder has besides the tree of the fixture, and which system calls fail.
    pub given: Vec<String>,
    /// Folders without a call of their own, and whether the tool went through each.
    pub walked: Vec<(String, bool)>,
    /// One answer, or two if they depend on the order in which a folder is listed.
    pub answers: Vec<Answer>,
}

/// The lines of both streams, the exit code, and what has changed in the folder.
#[derive(Clone, Debug, Default)]
pub struct Answer {
    pub output: Vec<String>,
    pub errors: Vec<String>,
    pub changes: Vec<String>,
    pub exit: i32,
}

impl Row {
    pub fn new(group: &'static str, args: &str) -> Row {
        let args = args.split(' ').filter(|arg| !arg.is_empty());
        Row {
            group,
            args: args.map(unescaped).collect(),
            environment: BTreeMap::new(),
            umask: 0o022,
            input: Vec::new(),
            given: Vec::new(),
            walked: Vec::new(),
            answers: vec![Answer::default()],
        }
    }

    pub fn answer(&mut self) -> &mut Answer {
        self.answers.last_mut().expect("an answer")
    }

    pub fn given(mut self, step: &str) -> Row {
        self.given.push(step.to_owned());
        self
    }

    /// Exit 1, with this line on stderr.
    pub fn fails(mut self, line: &str) -> Row {
        self.answer().errors.push(format!("{TOOL}: {line}"));
        self.answer().exit = 1;
        self
    }

    pub fn answers(mut self, input: &str) -> Row {
        self.input = input.into();
        self
    }

    pub fn prints(mut self, line: &str) -> Row {
        self.answer().output.push(line.to_owned());
        self
    }

    /// A change, as the fixture writes it.
    pub fn changes(mut self, line: &str) -> Row {
        self.answer().changes.push(line.to_owned());
        self
    }
}

/// Undoes the escapes of the fixture: `""`, `\\`, `\n`, `\s` for a space, `\x..`, and
/// `{x*3}` for `xxx`.
pub fn unescaped(text: &str) -> Vec<u8> {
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

/// The line with `xxx` for `{x*3}`.
fn in_full(line: &str) -> String {
    let mut parts = line.split('{');
    let mut full = parts.next().unwrap().to_owned();
    for part in parts {
        let (many, after) = part.split_once('}').expect("a closing brace");
        let (repeated, count) = many.split_once('*').expect("a count");
        full += &repeated.repeat(count.parse().unwrap());
        full += after;
    }
    full
}

/// A name or a text as the fixture writes it.
pub fn escaped(octets: &[u8]) -> String {
    match octets {
        b"" => "\"\"".to_owned(),
        _ => printable(octets).replace(' ', "\\s"),
    }
}

/// The text with an escape for each octet that is no printable character. A quote is one.
fn printable(octets: &[u8]) -> String {
    let octet = |octet: &u8| match octet {
        b'\'' | b'"' => (*octet as char).to_string(),
        _ => octet.escape_ascii().to_string(),
    };
    octets.iter().map(octet).collect()
}

/// The rows of the fixtures, in order.
pub fn gnu_rows() -> Vec<Row> {
    FIXTURES
        .iter()
        .flat_map(|fixture| rows_of(fixture))
        .collect()
}

/// The rows of one text. The first lines of the fixtures say what the marks mean.
pub fn rows_of(text: &'static str) -> Vec<Row> {
    let mut rows: Vec<Row> = Vec::new();
    let mut group = "";
    for line in text.lines() {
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
            ("bare", _) => row.given.push("bare".to_owned()),
            ("walked", [name]) => row.walked.push((name.to_string(), true)),
            ("not", ["walked", name]) => row.walked.push((name.to_string(), false)),
            (">", _) => row.answer().output.push(text.to_owned()),
            ("!", _) => row.answer().errors.push(text.to_owned()),
            ("made" | "now" | "gone" | "call" | "refused" | "read" | "unread", _) => {
                row.answer().changes.push(in_full(line))
            }
            ("exit", [code]) => row.answer().exit = code.parse().unwrap(),
            ("or", _) => row.answers.push(Answer::default()),
            _ => panic!("{line}"),
        }
    }
    rows
}

pub fn octal(digits: &str) -> u32 {
    u32::from_str_radix(digits, 8).unwrap()
}

pub fn time(text: &str) -> Time {
    let (seconds, nanoseconds) = text.split_once('.').expect("nanoseconds");
    assert_eq!(nanoseconds.len(), 9, "{text}");
    (seconds.parse().unwrap(), nanoseconds.parse().unwrap())
}

/// Sets the times of the entry itself.
pub fn set_times(path: &Path, times: [Time; 2]) {
    let path = c_path(path);
    let times = times.map(|(tv_sec, tv_nsec)| libc::timespec { tv_sec, tv_nsec });
    let itself = libc::AT_SYMLINK_NOFOLLOW;
    // SAFETY: `path` ends in a zero byte, and `times` holds two times.
    let done = unsafe { libc::utimensat(libc::AT_FDCWD, path.as_ptr(), times.as_ptr(), itself) };
    assert_eq!(done, 0, "{path:?}: {}", std::io::Error::last_os_error());
}

pub fn c_path(path: &Path) -> CString {
    CString::new(path.as_os_str().as_bytes()).unwrap()
}

pub fn clock(which: libc::clockid_t) -> Time {
    let mut now = libc::timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    // SAFETY: `now` is a valid place for the answer.
    assert_eq!(unsafe { libc::clock_gettime(which, &mut now) }, 0);
    (now.tv_sec, now.tv_nsec)
}

pub fn set_mode(path: &Path, mode: u32) {
    std::fs::set_permissions(path, Permissions::from_mode(mode)).unwrap();
}

/// A new folder with two in it: `w`, which has the tree of the fixture and what the row
/// gives, and `else`, which has one file.
pub struct Place {
    pub outer: tempfile::TempDir,
    pub inner: PathBuf,
    /// Where the tool starts: `inner`, or the folder of `in NAME`.
    pub start: PathBuf,
    pub modes: Vec<(PathBuf, u32)>,
    pub times: Vec<(PathBuf, [Time; 2])>,
    pub faults: Vec<(String, i32)>,
    pub ends: Ends,
    /// For the library of `support/stated_owners.rs`.
    pub stated: Vec<String>,
}

impl Place {
    pub fn new(given: &[String]) -> Place {
        let outer = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
        let inner = outer.path().canonicalize().unwrap().join("w");
        std::fs::create_dir(&inner).unwrap();
        set_mode(&inner, 0o755);
        std::fs::create_dir(outer.path().join("else")).unwrap();
        std::fs::write(outer.path().join("else/f"), "E").unwrap();
        let mut place = Place {
            outer,
            start: inner.clone(),
            inner,
            modes: Vec::new(),
            times: Vec::new(),
            faults: Vec::new(),
            ends: Ends::default(),
            stated: Vec::new(),
        };
        place.is_owned("1000 1000", &place.inner.clone());
        let tree = FIXTURES[0].lines();
        let tree = tree.filter_map(|line| line.strip_prefix("+ "));
        let bare = given.iter().any(|step| step == "bare");
        tree.filter(|_| !bare).for_each(|line| place.make(line));
        let given = given.iter().filter(|step| *step != "bare");
        given.for_each(|step| place.make(step));
        place.stamp();
        for (path, mode) in place.modes.iter().rev() {
            set_mode(path, *mode);
        }
        place
    }

    /// Gives all entries their times. A new name changes those of its folder, so the
    /// folders come after what is in them.
    pub fn stamp(&self) {
        for (path, times) in self.times.iter().rev() {
            reached(&self.inner, path, || set_times(path, *times));
        }
    }

    /// States who has the file. The library takes a file without such a line for a new one.
    fn is_owned(&mut self, owner: &str, path: &Path) {
        let (device, inode) = file_of(path);
        let line = format!("owner {device} {inode} {owner}");
        self.stated.push(line);
    }

    pub fn path(&self, name: &str) -> PathBuf {
        self.inner.join(OsStr::from_bytes(&unescaped(name)))
    }

    /// Makes what a line of the tree or of `given` names, always in `w`. Modes and times
    /// are only noted, and so is a system call that fails.
    pub fn make(&mut self, line: &str) {
        let words: Vec<&str> = line.split(' ').collect();
        if let ["fault", call, number] = words[..] {
            return self.faults.push((call.to_owned(), number.parse().unwrap()));
        }
        if let ["as" | "fails" | "root" | "broken", ..] = words[..] {
            return self.stated.push(line.to_owned());
        }
        match words[..] {
            ["in", name] => return self.start = self.path(name),
            ["writer", name, text] => {
                let end = (name.to_owned(), self.path(name), unescaped(text));
                return self.ends.writers.push(end);
            }
            ["reader", name] => return self.ends.readers.push((name.to_owned(), self.path(name))),
            ["limit", octets] => return self.ends.limit = Some(octets.parse().unwrap()),
            ["pipes"] => return self.ends.of_streams = true,
            _ => {}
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
            ["owner", _, user, group] => {
                self.is_owned(&format!("{user} {group}"), &path);
                (None, None)
            }
            ["mode", _, mode] => {
                let known = self.modes.iter_mut().find(|(known, _)| *known == path);
                known.expect("an entry with a mode").1 = octal(mode);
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
        if let "dir" | "file" | "fifo" | "socket" | "link" = words[0] {
            self.is_owned("1000 1000", &path);
        }
        if let Some(mode) = mode {
            self.modes.push((path.clone(), octal(mode)));
        }
        if let Some((accessed, modified)) = times {
            self.times.push((path, [time(accessed), time(modified)]));
        }
    }
}

/// What stands at the other ends of the pipes of a row, and where a write fails.
#[derive(Default)]
pub struct Ends {
    /// `writer NAME TEXT`: when the tool opens the pipe to read it, the text is written to it and
    /// that end is closed. If the tool never does, the answer has the line `unread NAME`.
    pub writers: Vec<(String, PathBuf, Vec<u8>)>,
    /// `reader NAME`: the pipe has a reader from the start. What came through it is the line
    /// `read NAME TEXT` of the answer.
    pub readers: Vec<(String, PathBuf)>,
    /// `limit OCTETS`: a file cannot get longer than this.
    pub limit: Option<u64>,
    /// `pipes`: standard input and standard output are pipes. Else they are files.
    pub of_streams: bool,
}

impl Ends {
    /// Does `run` while the other ends are there. When the writers have ended, and their last
    /// writes have moved the times, it does `look`, and only then reads the pipes. Returns what
    /// the two gave, and the lines about the ends.
    pub fn during<T, U>(
        &self,
        run: impl FnOnce() -> T,
        look: impl FnOnce() -> U,
    ) -> (T, U, Vec<String>) {
        let read_end = |(name, path): &(String, PathBuf)| {
            let mut options = File::options();
            options.read(true).custom_flags(libc::O_NONBLOCK);
            (name.clone(), options.open(path).unwrap())
        };
        let readers: Vec<(String, File)> = self.readers.iter().map(read_end).collect();
        let ended = AtomicBool::new(false);
        let mut told = Vec::new();
        let ran = std::thread::scope(|scope| {
            let ended = &ended;
            let mut writers = Vec::new();
            for (name, path, text) in &self.writers {
                writers.push((name, scope.spawn(|| write_when_read(path, text, ended))));
            }
            let ran = run();
            ended.store(true, Ordering::Relaxed);
            for (name, writer) in writers {
                if !writer.join().unwrap() {
                    told.push(format!("unread {name}"));
                }
            }
            ran
        });
        let seen = look();
        for (name, mut reader) in readers {
            told.push(format!("read {name} {}", escaped(&all_there(&mut reader))));
        }
        (ran, seen, told)
    }
}

/// Writes the text to the pipe as soon as something has opened it to read. False if nothing has
/// before `ended` is set.
fn write_when_read(path: &Path, text: &[u8], ended: &AtomicBool) -> bool {
    let mut options = File::options();
    options.write(true).custom_flags(libc::O_NONBLOCK);
    while !ended.load(Ordering::Relaxed) {
        let Ok(mut pipe) = options.open(path) else {
            std::thread::sleep(Duration::from_millis(1));
            continue;
        };
        // SAFETY: the descriptor is open. The writes wait for room from here on.
        let set = unsafe { libc::fcntl(pipe.as_raw_fd(), libc::F_SETFL, 0) };
        assert_eq!(set, 0);
        match pipe.write_all(text) {
            Err(error) if error.kind() != ErrorKind::BrokenPipe => panic!("{path:?}: {error}"),
            _ => return true,
        }
    }
    false
}

/// What is in a pipe that is opened with `O_NONBLOCK`.
fn all_there(pipe: &mut File) -> Vec<u8> {
    let mut found = Vec::new();
    match pipe.read_to_end(&mut found) {
        Err(error) if error.kind() != ErrorKind::WouldBlock => panic!("{error}"),
        _ => found,
    }
}

/// Which file the entry itself is.
pub fn file_of(path: &Path) -> (u64, u64) {
    let seen = path.symlink_metadata().unwrap();
    (seen.dev(), seen.ino())
}

/// An entry's kind, mode, contents or text, times, and which file it is.
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub kind: &'static str,
    pub mode: u32,
    pub text: Vec<u8>,
    pub times: [Time; 2],
    pub file: (u64, u64),
}

/// The folder `dir`, as `.`, and every entry below it. All attributes are read before any
/// contents, since reading can move a time. A closed folder or file is opened for the look and
/// closed again.
pub fn entries(dir: &Path) -> BTreeMap<Vec<u8>, Entry> {
    let mut found = BTreeMap::new();
    note(dir, Path::new("."), &mut found);
    look_below(dir, Path::new(""), &mut found);
    let names: Vec<Vec<u8>> = found.keys().cloned().collect();
    for name in names {
        let path = dir.join(OsStr::from_bytes(&name));
        let entry = found.get_mut(&name).unwrap();
        entry.text = match entry.kind {
            "link" => {
                let text = std::fs::read_link(&path);
                let text =
                    text.or_else(|_| in_open_folders(dir, &path, || std::fs::read_link(&path)));
                text.unwrap().into_os_string().into_vec()
            }
            "file" => contents(dir, &path, entry.mode),
            _ => Vec::new(),
        };
    }
    found
}

/// Notes the attributes of one entry.
pub fn note(dir: &Path, name: &Path, found: &mut BTreeMap<Vec<u8>, Entry>) -> (&'static str, u32) {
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

pub fn look_below(dir: &Path, below: &Path, found: &mut BTreeMap<Vec<u8>, Entry>) {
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

pub fn contents(dir: &Path, path: &Path, mode: u32) -> Vec<u8> {
    if let Ok(text) = std::fs::read(path) {
        return text;
    }
    in_open_folders(dir, path, || {
        set_mode(path, mode | 0o400);
        let text = std::fs::read(path).unwrap();
        set_mode(path, mode);
        text
    })
}

/// Does something with the entry `path`, also if it lies in a closed folder.
pub fn reached<T>(dir: &Path, path: &Path, look: impl FnOnce() -> T) -> T {
    match path.symlink_metadata() {
        Ok(_) => look(),
        Err(_) => in_open_folders(dir, path, look),
    }
}

/// Opens every folder between `dir` and `path` for `read`, and closes them again.
pub fn in_open_folders<T>(dir: &Path, path: &Path, read: impl FnOnce() -> T) -> T {
    let above = path.ancestors().skip(1).take_while(|above| *above != dir);
    let mut had: Vec<(&Path, u32)> = Vec::new();
    for folder in above.collect::<Vec<_>>().into_iter().rev() {
        had.push((folder, folder.metadata().unwrap().mode() & 0o7777));
        set_mode(folder, 0o700);
    }
    let found = read();
    had.iter()
        .rev()
        .for_each(|(folder, mode)| set_mode(folder, *mode));
    found
}

/// Holds every entry open without a right to it. So its inode number does not go to a new
/// one when it is removed.
pub fn held(dir: &Path, names: &BTreeMap<Vec<u8>, Entry>) -> Vec<File> {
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
pub fn changes(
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
pub fn agree(found: &[String], expected: &[String]) -> bool {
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

/// Whether two runs that asked for the same changes of owners asked for them in the same order.
///
/// With `IN_ORDER` the order is the same throughout. Without it, two entries of one folder may
/// change places, with all that is below them, if the folder itself changed hands or is one of
/// `walked`: then the tool went through the folder, and took them in the order of the host. An
/// entry never changes places with one below it, two calls for one entry never do, and neither do
/// two operands. The calls for a folder and all that is below it stay together, if they are
/// together in `expected`, also if the folder has no call of its own. This is not asked where an
/// entry in the folder was met twice, by two names or through a link: how the other visit falls
/// depends on the host too. The call for a folder may also stand apart from a link back to it:
/// with a link `d/sub/up` to `d`, the call for `d` need not be beside those for `d/sub`.
///
/// `links` are the links that the tool can go through, each with the entry that it leads to. That
/// entry, and each one below it, then has a name through the link too, and counts under all of
/// its names: with a link `d/ld` to `od`, the entry `od/z` is `d/ld/z`, one in `d`.
pub fn same_order_of_calls(
    found: &[String],
    expected: &[String],
    links: &[(String, String)],
    walked: &[&str],
) -> bool {
    fn calls(lines: &[String]) -> Vec<(&str, &str)> {
        let words = lines.iter().map(|line| (line, line.split(' ')));
        let calls = words.filter_map(|(line, mut words)| match words.next() {
            Some("call" | "refused") => Some((words.next()?, line.as_str())),
            _ => None,
        });
        calls.collect()
    }
    // The working folder has no part.
    fn parts(name: &str) -> Vec<&str> {
        name.split('/').filter(|part| *part != ".").collect()
    }
    // Each link is used once at most, so a link back to a folder above it adds no names for ever.
    fn all_names<'a>(
        name: Vec<&'a str>,
        links: &[(&'a str, &'a str)],
        known: &mut BTreeSet<Vec<&'a str>>,
    ) {
        for (at, &(link, leads_to)) in links.iter().enumerate() {
            if let Some(below) = name.strip_prefix(&parts(leads_to)[..]) {
                let others = [&links[..at], &links[at + 1..]].concat();
                all_names([&parts(link)[..], below].concat(), &others, known);
            }
        }
        known.insert(name);
    }
    let (found, expected) = (calls(found), calls(expected));
    if IN_ORDER {
        return found == expected;
    }
    let names: BTreeSet<&str> = expected.iter().map(|(name, _)| *name).collect();
    let links: Vec<_> = links.iter().map(|(link, to)| (link.as_str(), to.as_str())).collect();
    let names_of: BTreeMap<&str, BTreeSet<Vec<&str>>> = names
        .iter()
        .map(|name| {
            let mut known = BTreeSet::new();
            all_names(parts(name), &links, &mut known);
            (*name, known)
        })
        .collect();
    let mut without_call = BTreeSet::new();
    for folder in walked {
        all_names(parts(folder), &links, &mut without_call);
    }
    let walked = names_of.values().flatten().chain(&without_call);
    let walked: BTreeSet<&[&str]> = walked.map(Vec::as_slice).collect();
    let are_in_one_folder = |one: &[&str], other: &[&str]| {
        let shared = one.iter().zip(other).take_while(|(a, b)| a == b).count();
        shared < one.len() && shared < other.len() && walked.contains(&one[..shared])
    };
    let is_free = |one: &str, other: &str| {
        let others = &names_of[other];
        names_of[one].iter().any(|one| others.iter().any(|other| are_in_one_folder(one, other)))
    };
    let of_two = |calls: &[(&str, &str)], one: &str, other: &str| -> Vec<String> {
        let calls = calls.iter().filter(|(name, _)| [one, other].contains(name));
        calls.map(|(_, line)| line.to_string()).collect()
    };
    let pairs_agree = names.iter().all(|one| {
        names.range::<&str, _>(*one..).all(|other| {
            is_free(one, other) || of_two(&found, one, other) == of_two(&expected, one, other)
        })
    });

    // The entry at the end of a path, through the links on the way.
    let end_of = |path: &[&str]| -> Vec<String> {
        let mut path: Vec<&str> = path.to_vec();
        for _ in 0..=links.len() {
            let next = links.iter().find_map(|&(link, leads_to)| {
                let below = path.strip_prefix(&parts(link)[..])?;
                Some([&parts(leads_to)[..], below].concat())
            });
            match next {
                Some(next) => path = next,
                None => break,
            }
        }
        path.into_iter().map(str::to_owned).collect()
    };
    // Whether the first `count` entries of the way along a path, from the working folder on,
    // are all different ones. No walk goes on behind a link to a folder that it is in.
    let differ = |path: &[&str], count: usize| {
        let mut met = BTreeSet::new();
        (0..count).all(|end| met.insert(end_of(&path[..end])))
    };
    let ways_below = |name: &str, folder: &[&str]| -> Vec<&Vec<&str>> {
        let names = names_of.get(name).into_iter().flatten();
        let names = names.filter(|way| way.starts_with(folder) && differ(way, way.len()));
        names.collect()
    };
    let is_below = |name: &str, folder: &[&str]| !ways_below(name, folder).is_empty();
    // Whether the entry is below the folder only through a link back to a folder that the walk is
    // in. Its call is made at that link or after the walk, and does not say which.
    let is_led_back = |name: &str, folder: &[&str]| {
        let ways = ways_below(name, folder);
        let firm = |way: &&Vec<&str>| **way == parts(name) || differ(way, way.len() + 1);
        !ways.is_empty() && !ways.iter().any(firm)
    };
    let stretches = |calls: &[(&str, &str)], folder: &[&str]| {
        let calls = calls.iter().filter(|(name, _)| !is_led_back(name, folder));
        let below: Vec<bool> = calls.map(|(name, _)| is_below(name, folder)).collect();
        below.chunk_by(|a, b| a == b).filter(|stretch| stretch[0]).count()
    };
    let stays_together = |folder: &[&str]| {
        let inside: Vec<_> = expected.iter().filter(|(name, _)| is_below(name, folder)).collect();
        // Two calls in a row for one entry are one visit, unless they ask for the same.
        let visits = inside.chunk_by(|(one, asks), (other, asked)| one == other && asks != asked);
        let mut met = BTreeSet::new();
        let is_met_once = visits.into_iter().all(|visit| met.insert(visit[0].0));
        !is_met_once || stretches(&expected, folder) != 1 || stretches(&found, folder) == 1
    };
    // Every folder on the way to a call, also one that makes none, since it has its owner already.
    let folders: BTreeSet<&[&str]> = walked
        .iter()
        .flat_map(|path| (1..=path.len()).map(|end| &path[..end]))
        .collect();
    let mut folders = folders.into_iter().filter(|path| differ(path, path.len() + 1));
    pairs_agree && folders.all(stays_together)
}

/// The links of a row, each with the name of the entry that it leads to, as `same_order_of_calls`
/// takes them. A link that leads nowhere is left out.
fn followed_links(place: &Place, before: &BTreeMap<Vec<u8>, Entry>) -> Vec<(String, String)> {
    let leads_to = |name: &[u8]| {
        let path = place.inner.join(OsStr::from_bytes(name));
        let seen = reached(&place.inner, &path, || path.metadata()).ok()?;
        let file = (seen.dev(), seen.ino());
        if file == file_of(&place.inner) {
            return Some(".".to_owned());
        }
        let known = before.iter().find(|(_, entry)| entry.file == file);
        known.map(|(name, _)| escaped(name))
    };
    let links = before.iter().filter(|(_, entry)| entry.kind == "link");
    links.filter_map(|(name, _)| Some((escaped(name), leads_to(name)?))).collect()
}

/// Whether the row has one of these letters, or a word that begins with one of these.
fn has_option(row: &Row, letters: &[u8], words: &[&str]) -> bool {
    row.args.iter().any(|arg| match arg.starts_with(b"--") {
        true => words.iter().any(|word| arg.starts_with(word.as_bytes())),
        false => arg.starts_with(b"-") && arg.iter().any(|letter| letters.contains(letter)),
    })
}

/// The links that the tool can go through with the options of the row.
fn links_of(row: &Row, place: &Place, before: &BTreeMap<Vec<u8>, Entry>) -> Vec<(String, String)> {
    // With these options a tool goes through a folder by a link to it.
    match has_option(row, b"LH", &["--keep-directory-symlink"]) {
        true => followed_links(place, before),
        false => Vec::new(),
    }
}

/// Every order of the calls that some listing of the folders gives. `walk` has the path of each
/// call, one with all its folders from `depth` on. The entries of a folder change places, each
/// with all that is below it, if the folder has a call too or is one of `walked`, and none of
/// them was met twice.
fn listed(
    walk: &[(Vec<&str>, usize)],
    depth: usize,
    walked: &BTreeSet<Vec<&str>>,
) -> Vec<Vec<usize>> {
    let runs = walk.chunk_by(|(one, _), (other, _)| one.get(depth) == other.get(depth));
    let runs: Vec<_> = runs.collect();
    let name = |run: usize| runs[run][0].0.get(depth);
    let names: BTreeSet<_> = (0..runs.len()).map(name).collect();
    let has_no_call = |(path, _): &(Vec<&str>, usize)| walked.contains(&path[..depth]);
    let is_gone_through = names.contains(&None) || walk.first().is_some_and(has_no_call);
    let is_walked = depth > 0 && is_gone_through && names.len() == runs.len();
    let within = |run: usize| match name(run) {
        None => vec![runs[run].iter().map(|(_, call)| *call).collect()],
        Some(_) => listed(runs[run], depth + 1, walked),
    };
    let within: Vec<Vec<Vec<usize>>> = (0..runs.len()).map(within).collect();
    // Each order so far, with the entries that it has.
    let mut orders: Vec<(Vec<usize>, Vec<usize>)> = vec![Default::default()];
    for at in 0..runs.len() {
        let follows = |taken: &[usize], run: &usize| match is_walked && name(at).is_some() {
            true => name(*run).is_some() && !taken.contains(run),
            false => *run == at,
        };
        let longer = |(calls, taken): &(Vec<usize>, Vec<usize>)| {
            let next = (0..runs.len()).filter(|run| follows(taken, run));
            let next = next.flat_map(|run| within[run].iter().map(move |order| (run, order)));
            let next = next.map(|(run, order)| {
                let calls = [&calls[..], &order[..]].concat();
                (calls, [&taken[..], &[run]].concat())
            });
            next.collect::<Vec<_>>()
        };
        orders = orders.iter().flat_map(longer).collect();
    }
    orders.into_iter().map(|(calls, _)| calls).collect()
}

/// Goes over the recorded rows and asks whether `same_order_of_calls` takes every order that a
/// listing of the walked folders can give. A row with `-v` says the path of each call. In another
/// one the names of the calls are the paths, if the tool goes through no link. A row in which
/// several entries of a folder have a call and the folder has none must say whether the tool went
/// through it. Returns the orders that are refused and the rows that do not say that, and for how
/// many rows there was more than one order.
pub fn refused_listings() -> (Vec<String>, usize) {
    fn parts(path: &str) -> Vec<&str> {
        let parts = path.split('/');
        parts.filter(|part| !["", "."].contains(part)).collect()
    }
    let (mut refused, mut moved) = (Vec::new(), 0);
    // Without these options the tool walks through no folder, and all entries are operands.
    let walks = |row: &Row| has_option(row, b"Rra", &["--rec", "--arc"]);
    for row in gnu_rows().into_iter().filter(walks) {
        let place = Place::new(&row.given);
        let before = entries(&place.inner);
        let links = links_of(&row, &place, &before);
        for answer in &row.answers {
            let is_call = |line: &&String| {
                let verb = line.split(' ').next();
                verb == Some("call") || verb == Some("refused")
            };
            let calls: Vec<&String> = answer.changes.iter().filter(is_call).collect();
            let names = calls.iter().map(|line| line.split(' ').nth(1).unwrap());
            let names: Vec<&str> = names.collect();
            let args = || {
                let args: Vec<String> = row.args.iter().map(|arg| escaped(arg)).collect();
                format!("{} with {:?}", args.join(" "), row.given)
            };
            for folder in without_call(&names, &place) {
                if !row.walked.iter().any(|(known, _)| *known == folder) {
                    refused.push(format!("{}: is `{folder}` walked or not?", args()));
                }
            }
            let told = answer.output.iter().filter_map(|line| line.split('\'').nth(1));
            let told: Vec<&str> = told.collect();
            // Whether the path leads to the entry with that name.
            let is_at = |(path, name): (&&str, &&str)| {
                let path = place.path(path);
                let known = before.get(&unescaped(name)).map(|entry| entry.file);
                let led = reached(&place.inner, &path, || path.metadata());
                let led = led.ok().map(|seen| (seen.dev(), seen.ino()));
                let itself = reached(&place.inner, &path, || path.symlink_metadata());
                let itself = itself.ok().map(|seen| (seen.dev(), seen.ino()));
                known.is_some() && (known == itself || known == led)
            };
            let paths = match told.len() == names.len() && told.iter().zip(&names).all(is_at) {
                true => told,
                false if links.is_empty() => names,
                false => continue,
            };
            let walk = paths.iter().enumerate().map(|(call, path)| (parts(path), call));
            let walk: Vec<(Vec<&str>, usize)> = walk.collect();
            let walked = walked_in(&row);
            let folders = walked.iter().map(|folder| parts(folder)).collect();
            let orders = listed(&walk, 0, &folders);
            moved += usize::from(orders.len() > 1);
            for order in orders {
                let found: Vec<String> = order.iter().map(|&call| calls[call].clone()).collect();
                if !same_order_of_calls(&found, &answer.changes, &links, &walked) {
                    refused.push(format!("{}: {found:?}", args()));
                }
            }
        }
        open_up(&place.inner);
    }
    (refused, moved)
}

/// The folders that the tool went through without a call for them.
fn walked_in(row: &Row) -> Vec<&str> {
    let walked = row.walked.iter().filter(|(_, is_walked)| *is_walked);
    walked.map(|(folder, _)| folder.as_str()).collect()
}

/// The folders in which more than one entry has a call or something below it with one, if the
/// folder has none, also not by another name. The working folder is left out: only operands and
/// links lead to its entries.
fn without_call<'a>(names: &[&'a str], place: &Place) -> Vec<&'a str> {
    let mut entries: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
    for name in names {
        for (at, _) in name.match_indices('/') {
            let entry = name[at + 1..].split('/').next().unwrap();
            entries.entry(&name[..at]).or_default().insert(entry);
        }
    }
    // An entry that the run makes is not there, and has no other name yet.
    let file = |name: &str| {
        let seen = place.path(name).metadata().ok()?;
        Some((seen.dev(), seen.ino()))
    };
    let called: BTreeSet<_> = names.iter().filter_map(|name| file(name)).collect();
    let has_none = |folder: &str| !file(folder).is_some_and(|file| called.contains(&file));
    let several = entries.into_iter().filter(|(_, entries)| entries.len() > 1);
    let folders = several.map(|(folder, _)| folder);
    folders.filter(|folder| !names.contains(folder) && has_none(folder)).collect()
}

impl Answer {
    /// Whether a run gave this answer. The order of its changes does not count here.
    pub fn takes(&self, gave: &Answer) -> bool {
        let sorted = |lines: &[String]| {
            let mut lines = lines.to_vec();
            lines.sort();
            lines
        };
        let told = |lines: &[String]| match IN_ORDER {
            true => lines.to_vec(),
            false => sorted(lines),
        };
        gave.exit == self.exit
            && told(&gave.output) == told(&self.output)
            && told(&gave.errors) == told(&self.errors)
            && agree(&sorted(&gave.changes), &sorted(&self.changes))
    }

    /// The lines that the other answer does not have.
    pub fn without(&self, other: &Answer) -> String {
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

pub type Program = (ElabEnv, Vec<ElabResult>);

/// Checks the tool the way `ken run` does.
pub fn checked_tool() -> Program {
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
pub fn refuse(call: &str, number: i32) -> Result<(), String> {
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
pub fn run_row(
    (env, results): Program,
    row: &Row,
    place: &Place,
    streams: [File; 3],
    kept: &Path,
) -> Result<i32, String> {
    std::env::set_current_dir(&place.start).map_err(|error| error.to_string())?;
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
    if let Some(octets) = place.ends.limit {
        let limit = libc::rlimit {
            rlim_cur: octets,
            rlim_max: octets,
        };
        // SAFETY: `limit` is a valid limit, and this process is a forked child. Without the
        // signal the write gives an error.
        unsafe {
            libc::signal(libc::SIGXFSZ, libc::SIG_IGN);
            assert_eq!(libc::setrlimit(libc::RLIMIT_FSIZE, &limit), 0);
        }
    }
    stated_owners::start(&kept.join("stated"), &kept.join("owners"));
    let seen = ken_cli::run_elaborated_program_effect_observation(
        env,
        results,
        &row.args,
        &environment,
        place.start.as_os_str().as_bytes(),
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
pub fn check_rows(name: &str, rows: &[Row]) {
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
pub fn check_group(name: &str, group: &str) {
    let rows = gnu_rows().into_iter();
    let rows: Vec<Row> = rows.filter(|row| row.group == group).collect();
    check_rows(name, &rows);
}

/// What a run gave: the exit code, or why there is none, and both streams.
pub struct Seen {
    pub exit: Result<i32, String>,
    pub output: Vec<u8>,
    pub errors: Vec<u8>,
    /// What the library of `support/stated_owners.rs` has noted.
    pub owners: Vec<u8>,
}

/// Runs the program once for `row` in `place`, in a child process.
pub fn run(program: &mut Option<Program>, row: &Row, place: &Place) -> Seen {
    let kept = tempfile::tempdir_in("/tmp").unwrap();
    let at = |name: &str| kept.path().join(name);
    // The child writes through its copy of this process's standard streams. Holding both
    // locks across the fork, with nothing buffered, means that no other thread holds one
    // in the child, which has only this thread and may take them again.
    let mut out_lock = std::io::stdout().lock();
    let err_lock = std::io::stderr().lock();
    std::fs::write(at("stdin"), &row.input).unwrap();
    let stated = place.stated.iter().map(|line| format!("{line}\n"));
    std::fs::write(at("stated"), stated.collect::<String>()).unwrap();
    let (mut streams, mut piped) = (
        [
            File::open(at("stdin")).unwrap(),
            File::create(at("stdout")).unwrap(),
            File::create(at("stderr")).unwrap(),
        ],
        None,
    );
    if place.ends.of_streams {
        let (input, mut written) = std::io::pipe().unwrap();
        written.write_all(&row.input).unwrap();
        let (read, output) = std::io::pipe().unwrap();
        streams[0] = OwnedFd::from(input).into();
        streams[1] = OwnedFd::from(output).into();
        piped = Some(File::from(OwnedFd::from(read)));
    }
    out_lock.flush().unwrap();
    // SAFETY: the child runs only the interpreter, which starts no thread and takes no
    // lock of the harness's but the two held here. It leaves through `_exit`, so it never
    // returns into the harness. glibc keeps the allocator usable in a forked child.
    let child = unsafe { libc::fork() };
    assert!(child >= 0, "fork: {}", std::io::Error::last_os_error());
    if child == 0 {
        let program = program.take().expect("the checked program");
        let ran = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            run_row(program, row, place, streams, kept.path())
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
        output: piped.map_or_else(
            || read("stdout"),
            |mut pipe| {
                // SAFETY: the descriptor is open. Nothing more comes, since the run has ended.
                let set = unsafe { libc::fcntl(pipe.as_raw_fd(), libc::F_SETFL, libc::O_NONBLOCK) };
                assert_eq!(set, 0);
                all_there(&mut pipe)
            },
        ),
        errors: read("stderr"),
        owners: read("owners"),
    }
}

/// The lines of a stream as the fixture writes them. A space at the end of a line is
/// `\s`, and a last line without its end has `\c`.
pub fn lines(stream: &[u8]) -> Vec<String> {
    let line = |line: &[u8]| {
        let text = printable(line);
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
    lines
}

/// How a run differs from what `row` expects, if it does.
pub fn difference(program: &mut Option<Program>, row: &Row) -> Option<String> {
    let place = Place::new(&row.given);
    let mut before = entries(&place.inner);
    // Reading the contents has moved some times.
    place.stamp();
    for (name, entry) in &mut before {
        let path = place.inner.join(OsStr::from_bytes(name));
        let seen = reached(&place.inner, &path, || path.symlink_metadata().unwrap());
        entry.times = [
            (seen.atime(), seen.atime_nsec()),
            (seen.mtime(), seen.mtime_nsec()),
        ];
    }
    let outside = || {
        let names = entries(place.outer.path()).into_iter();
        names
            .filter(|(name, _)| !name.starts_with(b"w"))
            .map(|(name, entry)| (name, entry.mode, entry.text, entry.times[1]))
            .collect::<Vec<_>>()
    };
    let before_outside = outside();
    let links = links_of(row, &place, &before);
    let held = held(&place.inner, &before);
    place.stamp();
    let start = clock(libc::CLOCK_REALTIME_COARSE);
    let look = || (clock(libc::CLOCK_REALTIME), entries(&place.inner));
    let (seen, (end, after), told) = place.ends.during(|| run(program, row, &place), look);
    drop(held);
    let mut found = changes(&before, &after, start, end);
    found.extend(told);
    found.extend(changed_owners(&place, &[&before, &after], &seen));
    let outside_kept = outside() == before_outside;
    open_up(&place.inner);

    let gave = Answer {
        output: lines(&seen.output),
        errors: lines(&seen.errors),
        changes: found,
        exit: *seen.exit.as_ref().unwrap_or(&-1),
    };
    let is_given = |answer: &Answer| {
        answer.takes(&gave)
            && same_order_of_calls(&gave.changes, &answer.changes, &links, &walked_in(row))
    };
    if outside_kept && row.answers.iter().any(is_given) {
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
        if gave.without(answer).is_empty() && answer.without(&gave).is_empty() {
            text += "\n  the same lines in another order or number";
        }
        text += &format!("\n  not here{}", gave.without(answer));
        text += &format!("\n  expected exit {}{}", answer.exit, answer.without(&gave));
    }
    Some(text)
}

/// Runs each row, which must end with exit 0 and make something that changes hands, and checks
/// the claim for each new entry. It is given the rights that the entry had one after the other,
/// from the first change of its owner or its mode to the end.
pub fn check_rights(rows: &[Row], claim: fn(&[Rights]) -> bool) {
    // Who makes every file.
    let maker = (1000, 1000);
    let work = || {
        let mut program = Some(checked_tool());
        for row in rows {
            let place = Place::new(&row.given);
            let before = entries(&place.inner);
            let held = held(&place.inner, &before);
            let seen = run(&mut program, row, &place);
            drop(held);
            let after = entries(&place.inner);
            let args: Vec<String> = row.args.iter().map(|arg| escaped(arg)).collect();
            assert_eq!(seen.exit, Ok(0), "{args:?}");
            let new = after.iter().filter(|(name, _)| !before.contains_key(*name));
            let mut handed_over = 0;
            for (name, entry) in new.filter(|(_, entry)| entry.kind != "link") {
                let states = stated_owners::rights_of(entry, &seen, maker);
                assert!(claim(&states), "{args:?}: {}: {states:?}", escaped(name));
                let last = states[states.len() - 1];
                handed_over += usize::from((last.user, last.group) != maker);
            }
            assert!(handed_over > 0, "{args:?}: nothing changed hands");
        }
    };
    std::thread::scope(|scope| {
        let worker = std::thread::Builder::new().stack_size(STACK);
        let worker = worker.spawn_scoped(scope, work).unwrap();
        worker.join().expect("the rights are as claimed");
    });
}

/// The changes of owners in their order, as the fixture writes them. A file is named as in the
/// first of `looks` that has it.
pub fn changed_owners(
    place: &Place,
    looks: &[&BTreeMap<Vec<u8>, Entry>],
    seen: &Seen,
) -> Vec<String> {
    let name_of = |file: (u64, u64)| match file_of(&place.inner) == file {
        true => ".".to_owned(),
        false => {
            let mut entries = looks.iter().flat_map(|look| look.iter());
            let known = entries.find(|(_, entry)| entry.file == file);
            escaped(known.expect("a file of the row").0)
        }
    };
    let line = |line: &str| {
        let words: Vec<&str> = line.split(' ').collect();
        let [device, inode, user, group, errno, _mode] = words[..] else {
            panic!("owners: {line}");
        };
        let name = name_of((device.parse().unwrap(), inode.parse().unwrap()));
        let number = |number| match number {
            "4294967295" => "-",
            _ => number,
        };
        let (user, group) = (number(user), number(group));
        match errno {
            "0" => format!("call {name} {user} {group}"),
            _ => format!("refused {name} {user} {group} {errno}"),
        }
    };
    let noted = String::from_utf8(seen.owners.clone()).unwrap();
    let owners = noted.lines().filter(|line| !line.starts_with("mode "));
    owners.map(line).collect()
}

/// Lets the harness remove every folder below `dir`.
pub fn open_up(dir: &Path) {
    set_mode(dir, 0o700);
    for entry in std::fs::read_dir(dir).unwrap() {
        let entry = entry.unwrap();
        if entry.file_type().unwrap().is_dir() {
            open_up(&entry.path());
        }
    }
}

/// Waits for the child, and kills it after `limit`.
pub fn wait_for(child: libc::pid_t, limit: Duration) {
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
