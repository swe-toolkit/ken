//! APP-COREUTILS-MKTEMP: `examples/mktemp/mktemp.ken.md`, checked and run.
//!
//! `fixtures/coreutils_mktemp/gnu.txt` has a tree of names, the arguments, and what GNU
//! coreutils 9.7 `mktemp` gave for them in that tree with `LC_ALL=C`. No test runs a
//! `mktemp` program. The test named `*_as_stated` pins the tool's own answers and says what
//! GNU does.
//!
//! A random name cannot be recorded. In its place stands a `#` for each octet that was not
//! the same in eight runs of GNU. A row compares all other octets, asks for a letter or a
//! digit at each `#`, and asks that the name that was printed is the name that was made.
//!
//! Every row has a new folder and compares all of its entries before and after: the inode,
//! the kind, the mode and the contents. So a row that names no new entry also says that
//! nothing was made or changed.
//!
//! Not reached here: the end after 238,328 names that are all taken. Under `ken run` that
//! takes minutes. `the_only_free_name_is_the_one_made` goes through a few hundred.
//!
//! A `ken run` of this tool spends most of its time checking it. So a row test checks the
//! tool once, forks, and runs the checked program in one child for each row, on the real
//! host, with the library function behind `ken run`.
#![cfg(target_os = "linux")]

use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::fs::{File, Permissions};
use std::io::Write;
use std::os::fd::{AsRawFd, OwnedFd};
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::os::unix::fs::{symlink, MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use ken_elaborator::modules::{discover_source_path, SourcePathKind};
use ken_elaborator::{ElabEnv, ElabResult};

// One run of `ken run`. Checking the tool alone takes about 6 s of processor time.
const RUN: Duration = Duration::from_secs(300);

// One row in a forked child, without the checking.
const ROW: Duration = Duration::from_secs(120);

// The stack `ken run` gives its elaboration and evaluation thread
// (`CLI_ELABORATION_STACK_BYTES` in ken-cli's main.rs). Stated so that these rows run
// on what the command runs on, not on the harness's default.
const STACK: usize = 256 * 1024 * 1024;

const FIXTURE: &str = include_str!("fixtures/coreutils_mktemp/gnu.txt");

fn tool() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/mktemp/mktemp.ken.md")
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

/// The kind (`f` or `d`), the mode and the name of a new entry.
type New = (char, u32, Vec<u8>);

/// Arguments and what must come of them. `<W>` is the folder in which the row runs. In
/// `output` and in the name of `made`, `#` stands for a random character.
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
    made: Option<New>,
    exit: i32,
}

impl Row {
    fn new(group: &'static str, args: &str) -> Row {
        let args = args.split(' ').filter(|arg| !arg.is_empty());
        Row {
            group,
            args: args.map(unescaped).collect(),
            environment: BTreeMap::from([("TMPDIR", b"t".to_vec())]),
            umask: 0o022,
            given: Vec::new(),
            stdout: Out::Kept,
            output: Vec::new(),
            errors: Vec::new(),
            made: None,
            exit: 0,
        }
    }

    fn given(mut self, step: &str) -> Row {
        self.given.push(step.to_owned());
        self
    }

    fn temporary(mut self, folder: &str) -> Row {
        self.environment.insert("TMPDIR", folder.into());
        self
    }

    fn without_temporary(mut self) -> Row {
        self.environment.remove("TMPDIR");
        self
    }

    fn prints(mut self, line: &str) -> Row {
        self.output.extend(format!("{line}\n").bytes());
        self
    }

    /// Exit 1, with this line on stderr after the tool's name.
    fn fails(mut self, line: &str) -> Row {
        self.errors.extend(format!("mktemp: {line}\n").bytes());
        self.exit = 1;
        self
    }

    fn makes(mut self, kind: char, mode: u32, name: &str) -> Row {
        self.made = Some((kind, mode, name.into()));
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
            ("unset", [name]) => {
                row.environment.remove(name);
            }
            ("umask", [bits]) => row.umask = octal(bits),
            ("given", _) => row.given.push(text.to_owned()),
            ("full", _) => row.stdout = Out::Full,
            ("out", _) => row.output.extend([&unescaped(text)[..], b"\n"].concat()),
            ("!", _) => row.errors.extend([&unescaped(text)[..], b"\n"].concat()),
            ("made", [kind, mode, name]) => {
                row.made = Some((kind.parse().unwrap(), octal(mode), unescaped(name)));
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

/// A name's inode, kind and mode, and the contents or the text of a link.
type Entry = (u64, u32, Vec<u8>);

/// A new folder with two in it: `<W>`, which has the tree of the fixture and what the row
/// gives, and `else`, which stays empty. Links that lead out of `<W>` lead there.
struct Place {
    outer: tempfile::TempDir,
    inner: PathBuf,
    modes: Vec<(PathBuf, u32)>,
    faults: Vec<(String, i32)>,
}

impl Place {
    fn new(given: &[String]) -> Place {
        let outer = tempfile::tempdir_in("/tmp").unwrap();
        let inner = outer.path().canonicalize().unwrap().join("w");
        std::fs::create_dir(&inner).unwrap();
        std::fs::create_dir(outer.path().join("else")).unwrap();
        let mut place = Place {
            outer,
            inner,
            modes: Vec::new(),
            faults: Vec::new(),
        };
        for line in FIXTURE.lines().filter_map(|line| line.strip_prefix("+ ")) {
            place.make(line);
        }
        given.iter().for_each(|step| place.make(step));
        place
    }

    /// Makes what a line of the tree or of `given` names, always in `<W>`. A mode is only
    /// noted, and so is a system call that fails.
    fn make(&mut self, line: &str) {
        let words: Vec<&str> = line.split(' ').collect();
        let path = |name: &str| self.inner.join(OsStr::from_bytes(&unescaped(name)));
        match words[..] {
            ["dir", name] => std::fs::create_dir(path(name)).unwrap(),
            ["file", name, text] => std::fs::write(path(name), unescaped(text)).unwrap(),
            ["link", name, text] => {
                symlink(OsStr::from_bytes(&unescaped(text)), path(name)).unwrap()
            }
            ["chmod", mode, name] => self.modes.push((path(name), octal(mode))),
            ["fault", call, number] => {
                self.faults.push((call.to_owned(), number.parse().unwrap()));
            }
            _ => panic!("given: {line}"),
        }
    }

    /// Gives each path its mode, and keeps the one that it had.
    fn swap_modes(&mut self) {
        for (path, mode) in &mut self.modes {
            let had = path.metadata().unwrap().mode();
            std::fs::set_permissions(&path, Permissions::from_mode(*mode)).unwrap();
            *mode = had;
        }
    }

    /// The names in the folder that holds `<W>`. No run may change them.
    fn beside(&self) -> usize {
        let outer = self.outer.path();
        let count = |folder: &Path| std::fs::read_dir(folder).unwrap().count();
        count(outer) + count(&outer.join("else"))
    }

    fn entries(&self) -> BTreeMap<Vec<u8>, Entry> {
        let mut entries = BTreeMap::new();
        let mut folders = vec![self.inner.clone()];
        while let Some(folder) = folders.pop() {
            for entry in std::fs::read_dir(folder).unwrap() {
                let path = entry.unwrap().path();
                let found = path.symlink_metadata().unwrap();
                let held = match found.file_type() {
                    kind if kind.is_symlink() => {
                        path.read_link().unwrap().into_os_string().into_vec()
                    }
                    // A file that a umask closed is empty if its length is 0.
                    kind if kind.is_file() && found.len() > 0 => std::fs::read(&path).unwrap(),
                    _ => Vec::new(),
                };
                let name = path.strip_prefix(&self.inner).unwrap();
                let name = name.as_os_str().as_bytes().to_vec();
                entries.insert(name, (found.ino(), found.mode(), held));
                // A new directory that a umask closed cannot be read. Nothing can be in it.
                if found.is_dir() && found.mode() & 0o500 == 0o500 {
                    folders.push(path);
                }
            }
        }
        entries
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

/// The random characters of `text`, if it is `shape` with a letter or a digit for each `#`.
fn random_part(shape: &[u8], text: &[u8]) -> Option<Vec<u8>> {
    if shape.len() != text.len() {
        return None;
    }
    let mut random = Vec::new();
    for (expected, octet) in shape.iter().zip(text) {
        match expected {
            b'#' if octet.is_ascii_alphanumeric() => random.push(*octet),
            _ if expected == octet => {}
            _ => return None,
        }
    }
    Some(random)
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
        "unlinkat" => &[libc::SYS_unlinkat],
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
fn run(program: &mut Option<Program>, row: &Row, place: &mut Place) -> Seen {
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
    place.swap_modes();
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
    // So that the folder can be read and removed.
    place.swap_modes();
    let read = |name: &str| std::fs::read(at(name)).unwrap_or_default();
    let code = String::from_utf8(read("code")).unwrap().parse();
    Seen {
        exit: code.map_err(|_| String::from_utf8_lossy(&read("failure")).into_owned()),
        output: read("stdout"),
        errors: read("stderr"),
    }
}

/// How a run differs from what `row` expects, if it does.
fn difference(program: &mut Option<Program>, row: &Row) -> Option<String> {
    let mut place = Place::new(&row.given);
    let before = place.entries();
    let seen = run(program, row, &mut place);
    let mut after = place.entries();
    assert_eq!(place.beside(), 2, "{row:?} made an entry outside");
    let kept = before
        .iter()
        .all(|(name, entry)| after.get(name) == Some(entry));
    after.retain(|name, _| !before.contains_key(name));
    let new: Vec<New> = after.into_iter().map(new_entry).collect();

    let printed = random_part(&place.filled(&row.output), &seen.output);
    let made = match (&row.made, &new[..]) {
        (None, []) => Some(None),
        (Some((kind, mode, shape)), [(new_kind, new_mode, name)])
            if (kind, mode) == (new_kind, new_mode) =>
        {
            random_part(shape, name).map(Some)
        }
        _ => None,
    };
    let same_name = match (&printed, &made) {
        // Nothing was made, or its name could not be printed.
        (Some(_), Some(None)) => true,
        (Some(printed), Some(Some(made))) => row.output.is_empty() || printed == made,
        _ => false,
    };
    if kept && same_name && seen.exit == Ok(row.exit) && seen.errors == place.filled(&row.errors) {
        return None;
    }
    let short = |octets: &[u8]| octets[..octets.len().min(300)].escape_ascii().to_string();
    let args: Vec<String> = row.args.iter().map(|arg| short(arg)).collect();
    let named = |(kind, mode, name): &New| format!("{kind} {mode:o} {}", short(name));
    Some(format!(
        "[{}] {args:?} with {:?}, umask {:o}, given {:?}\n  gave     exit {:?}, \"{}\", stderr \"{}\", new {:?}, the rest {}\n  expected exit {}, \"{}\", stderr \"{}\", new {:?}",
        row.group,
        row.environment,
        row.umask,
        row.given,
        seen.exit,
        short(&seen.output),
        short(&seen.errors),
        new.iter().map(named).collect::<Vec<_>>(),
        if kept { "kept" } else { "changed" },
        row.exit,
        short(&row.output),
        short(&row.errors),
        row.made.as_ref().map(named),
    ))
}

/// The kind and the mode of a new entry. One that is no directory and no empty file is `?`.
fn new_entry((name, (_, mode, held)): (Vec<u8>, Entry)) -> New {
    let kind = match mode & libc::S_IFMT {
        libc::S_IFDIR => 'd',
        libc::S_IFREG if held.is_empty() => 'f',
        _ => '?',
    };
    (kind, mode & 0o7777, name)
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

/// AC-1. Promise class: normative compatibility vector. Which part of a template becomes
/// random, `--suffix`, `-d` and `-u`.
#[test]
fn templates_match_gnu() {
    check_group("templates_match_gnu", "forms");
}

/// AC-1. Promise class: normative compatibility vector. `-p`, `--tmpdir`, `-t` and the
/// variable `TMPDIR`.
#[test]
fn directories_match_gnu() {
    check_group("directories_match_gnu", "directories");
}

/// AC-1. Promise class: normative compatibility vector. Wrong templates, and entries that
/// the kernel does not make. `-q` silences only the second kind.
#[test]
fn refusals_match_gnu() {
    check_group("refusals_match_gnu", "refusals");
}

/// AC-1. Promise class: normative compatibility vector. Slashes after the random part: only
/// at its very end, where they ask for a directory.
#[test]
fn slashes_at_the_end_match_gnu() {
    check_group("slashes_at_the_end_match_gnu", "slashes");
}

/// AC-1. Promise class: normative compatibility vector. How options are read.
#[test]
fn options_match_gnu() {
    check_group("options_match_gnu", "options");
}

/// AC-1. Promise class: normative compatibility vector. The mode is 0600 or 0700, less the
/// umask.
#[test]
fn modes_match_gnu() {
    check_group("modes_match_gnu", "umask");
}

/// AC-1, AC-5. Promise class: normative compatibility vector. A standard output that is
/// full: the new entry is removed again.
#[test]
fn lost_output_matches_gnu() {
    check_group("lost_output_matches_gnu", "output");
}

/// Promise class: normative compatibility vector, for what the tool itself says. The page
/// states each of these differences from GNU.
#[test]
fn each_divergence_is_as_stated() {
    let row = |args: &str| Row::new("", args);
    let file = |template: &str| {
        format!("failed to create file via template '{template}': Capability denied")
    };
    let folder = |template: &str| {
        format!("failed to create directory via template '{template}': Capability denied")
    };
    let rows = vec![
        // GNU makes each of these entries.
        row("")
            .without_temporary()
            .fails(&file("/tmp/tmp.XXXXXXXXXX")),
        row("-d")
            .temporary("")
            .fails(&folder("/tmp/tmp.XXXXXXXXXX")),
        row("")
            .temporary("<W>/t")
            .fails(&file("<W>/t/tmp.XXXXXXXXXX")),
        row("-p <W>/d aXXX").fails(&file("<W>/d/aXXX")),
        row("<W>/aXXX").fails(&file("<W>/aXXX")),
        row("d/../aXXXX").fails(&file("d/../aXXXX")),
        row("-d ../aXXXX").fails(&folder("../aXXXX")),
        row("out/aXXX")
            .given("link out ../else")
            .fails(&file("out/aXXX")),
        Row {
            exit: 1,
            ..row("-q <W>/aXXX")
        },
        // With `-u` a name is printed there, as with GNU.
        row("-u").temporary("<W>/t").prints("<W>/t/tmp.##########"),
        row("-u").without_temporary().prints("/tmp/tmp.##########"),
        row("-u d/../aXXX").prints("d/../a###"),
        row("-u out/aXXX")
            .given("link out ../else")
            .prints("out/a###"),
        // The two texts are the tool's own. `--help` is in `ken_run_gives_the_same`.
        row("--version").prints("mktemp (Ken examples)"),
        row("-V a b").prints("mktemp (Ken examples)"),
        // GNU is ended by SIGPIPE, and the entry stays.
        row("aXXX")
            .into(Out::Gone)
            .fails("write error: Broken pipe"),
        row("-d aXXX")
            .into(Out::Gone)
            .fails("write error: Broken pipe"),
        // GNU removes the entry, reports `Bad file descriptor` and exits 1.
        row("aXXX").into(Out::Closed).makes('f', 0o600, "a###"),
    ];
    check_rows("each_divergence_is_as_stated", &rows);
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
        .env("TMPDIR", "t")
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
    let before = place.entries();

    let (code, output, errors) = ken_run(&place, &["--help", "aXXXX"], None);
    assert_eq!((code, &errors[..]), (Some(0), ""));
    assert!(output.starts_with("usage: mktemp "), "{output}");
    assert_eq!(place.entries(), before);

    let (code, output, errors) = ken_run(&place, &["--suffix=.c"], None);
    assert_eq!((code, &errors[..]), (Some(0), ""));
    let mut after = place.entries();
    after.retain(|name, _| !before.contains_key(name));
    let new: Vec<New> = after.into_iter().map(new_entry).collect();
    let name = output.strip_suffix('\n').unwrap().as_bytes().to_vec();
    assert!(
        random_part(b"t/tmp.##########.c", &name).is_some(),
        "{output}"
    );
    assert_eq!(new, [('f', 0o600, name)]);

    let (code, output, errors) = ken_run(&place, &["aXX"], None);
    assert_eq!((code, &output[..]), (Some(1), ""));
    assert_eq!(errors, "mktemp: too few X's in template 'aXX'\n");
}

/// `ken run` in `place` with a replaced `/dev/urandom`: each request for random octets gets
/// the first ones of `octets`. With None there are none.
fn with_fixed_octets(
    place: &Place,
    args: &[&str],
    octets: Option<&[u8]>,
) -> (Option<i32>, String, String) {
    let made = tempfile::tempdir_in("/tmp").unwrap();
    let source = made.path().join("octets");
    if let Some(octets) = octets {
        std::fs::write(&source, octets).unwrap();
    }
    ken_run(place, args, Some(&replaced_urandom(made.path(), &source)))
}

/// A library that opens `source` for `/dev/urandom`.
fn replaced_urandom(dir: &Path, source: &Path) -> PathBuf {
    let instead = source.to_str().unwrap();
    let one = |name: &str| {
        format!(
            "int {name}(const char *path, int flags, ...) {{\n\
             static int (*next)(const char *, int, ...) = 0;\n\
             if (!next) next = dlsym(RTLD_NEXT, \"{name}\");\n\
             if (!strcmp(path, \"/dev/urandom\")) path = \"{instead}\";\n\
             // Only a call that can make a file has a mode.\n\
             if (!(flags & O_CREAT) && (flags & O_TMPFILE) != O_TMPFILE)\n\
             return next(path, flags);\n\
             va_list rest; va_start(rest, flags); mode_t mode = va_arg(rest, mode_t);\n\
             va_end(rest);\n\
             return next(path, flags, mode);\n}}\n"
        )
    };
    let source = format!(
        "#define _GNU_SOURCE\n#include <dlfcn.h>\n#include <fcntl.h>\n\
         #include <stdarg.h>\n#include <string.h>\n{}{}",
        one("open"),
        one("open64")
    );
    let (file, library) = (dir.join("preload.c"), dir.join("preload.so"));
    std::fs::write(&file, source).unwrap();
    let status = Command::new("cc")
        .args(["-shared", "-fPIC", "-o"])
        .args([&library, &file])
        .arg("-ldl")
        .status()
        .expect("compile the preload");
    assert!(status.success(), "the preload does not compile");
    library
}

const CHARACTERS: &[u8; 62] = b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz";

/// The character that an octet gives, written from the page's words.
fn character(octet: u8) -> Option<u8> {
    (octet < 248).then(|| CHARACTERS[usize::from(octet) % 62])
}

/// AC-2. Promise class: durable invariant. MEASURED: the name that `ken run` prints when the
/// host gives all 256 octets in a mixed order. CLAIMED: each octet below 248 gives its
/// character and every other octet none, in the program that runs and not only in the law.
/// A name that needs a second request keeps the characters of the first.
/// THE GAP: that the host's octets are equally likely.
#[test]
fn each_octet_gives_its_character() {
    let place = Place::new(&[]);
    // 77 is odd, so this meets every octet once in 256.
    let octets: Vec<u8> = (0..1024u32).map(|n| (n * 77 + 5) as u8).collect();
    // One request gives 992 characters, so this name takes two. The host refuses to look at
    // an absolute path, so the name may be longer than a file system allows.
    let template = format!("/{}", "X".repeat(1500));
    let ran = with_fixed_octets(&place, &["-u", &template], Some(&octets));
    let characters = octets[..256].iter().filter_map(|octet| character(*octet));
    // The first character that is drawn stands last.
    let mut expected: Vec<u8> = characters.cycle().take(1500).collect();
    expected.reverse();
    let expected = format!("/{}\n", String::from_utf8(expected).unwrap());
    assert_eq!(ran, (Some(0), expected, String::new()));
}

/// AC-3, AC-5. Promise class: durable invariant. The draws are fixed, and every name but the
/// last that they give is taken, by entries of five kinds. The run ends with that name and
/// changes nothing else.
#[test]
fn the_only_free_name_is_the_one_made() {
    let mut place = Place::new(&["dir n".to_owned()]);
    let octets: Vec<u8> = (0..1024u32).map(|n| (n * n / 7 + n) as u8).collect();
    let characters: Vec<u8> = octets.iter().filter_map(|one| character(*one)).collect();
    let mut names: Vec<String> = Vec::new();
    for three in characters.chunks_exact(3) {
        let three = three.iter().rev().map(|one| char::from(*one));
        let name = format!("n/a{}", three.collect::<String>());
        if !names.contains(&name) {
            names.push(name);
        }
    }
    let free = names.pop().unwrap();
    assert!(names.len() > 200, "{} names", names.len());
    for (name, kind) in names.iter().zip((0..5).cycle()) {
        place.make(&match kind {
            0 => format!("file {name} kept"),
            1 => format!("link {name} nothing"),
            2 => format!("link {name} ../f"),
            3 => format!("link {name} ../d"),
            _ => format!("dir {name}"),
        });
    }
    let before = place.entries();
    for (option, new) in [
        ("-u", None),
        ("-q", Some(('f', 0o600))),
        ("-d", Some(('d', 0o700))),
    ] {
        let ran = with_fixed_octets(&place, &[option, "n/aXXX"], Some(&octets));
        assert_eq!(
            ran,
            (Some(0), format!("{free}\n"), String::new()),
            "{option}"
        );
        let mut after = place.entries();
        for (name, entry) in &before {
            assert_eq!(
                after.remove(name).as_ref(),
                Some(entry),
                "{}",
                name.escape_ascii()
            );
        }
        let made: Vec<New> = after.into_iter().map(new_entry).collect();
        let new = new.map(|(kind, mode)| (kind, mode, free.clone().into_bytes()));
        assert_eq!(made, Vec::from_iter(new), "{option}");
        match option {
            "-q" => std::fs::remove_file(place.inner.join(&free)).unwrap(),
            "-d" => std::fs::remove_dir(place.inner.join(&free)).unwrap(),
            _ => {}
        }
    }
}

/// Promise class: normative compatibility vector, for what the tool itself says. GNU takes
/// its characters from another source if the kernel gives no random octets.
#[test]
fn no_random_octets_end_as_stated() {
    let place = Place::new(&[]);
    let before = place.entries();
    let message = "mktemp: cannot get random numbers: Operation not supported\n";
    let ran = with_fixed_octets(&place, &["aXXXX"], None);
    assert_eq!(ran, (Some(1), String::new(), message.to_owned()));
    let ran = with_fixed_octets(&place, &["-q", "aXXXX"], None);
    assert_eq!(ran, (Some(1), String::new(), String::new()));
    assert_eq!(place.entries(), before);
}
