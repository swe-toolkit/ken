//! APP-COREUTILS-LN: `examples/ln/ln.ken.md`, checked and run.
//!
//! `fixtures/coreutils_ln/gnu.txt` has a tree of names, the arguments, and what GNU
//! coreutils 9.7 `ln` gave for them in that tree with `LC_ALL=C`. No test runs an `ln`
//! program. The test named `*_as_stated` pins the tool's own answers and says what GNU
//! does.
//!
//! Every row has a new folder and compares all of its entries before and after: the
//! inode, the kind, the mode, and the contents or the text of a link. So a row that
//! names no change also says that nothing was lost and that no spare name was left.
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

// One run of `ken run`. Checking the tool alone takes about 15 s of processor time.
const RUN: Duration = Duration::from_secs(300);

// One row in a forked child, without the checking.
const ROW: Duration = Duration::from_secs(120);

// The stack `ken run` gives its elaboration and evaluation thread
// (`CLI_ELABORATION_STACK_BYTES` in ken-cli's main.rs). Stated so that these rows run
// on what the command runs on, not on the harness's default.
const STACK: usize = 256 * 1024 * 1024;

const FIXTURE: &str = include_str!("fixtures/coreutils_ln/gnu.txt");

fn tool() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/ln/ln.ken.md")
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

/// Arguments and what must come of them. `<W>` is the folder in which the row runs.
#[derive(Clone, Debug)]
struct Row {
    group: &'static str,
    args: Vec<Vec<u8>>,
    /// What the folder has besides the tree of the fixture, and which system calls fail.
    given: Vec<String>,
    posix: bool,
    stdout: Out,
    output: Vec<u8>,
    errors: Vec<u8>,
    /// `= NAME OLD` for a name that is now the entry that was at OLD, and `~ NAME TEXT`
    /// for a new symbolic link.
    changes: Vec<String>,
    exit: i32,
}

impl Row {
    fn new(group: &'static str, args: &str) -> Row {
        let args = args.split(' ').filter(|arg| !arg.is_empty());
        Row {
            group,
            args: args.map(unescaped).collect(),
            given: Vec::new(),
            posix: false,
            stdout: Out::Kept,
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

    fn prints(mut self, line: &str) -> Row {
        self.output.extend(format!("{line}\n").bytes());
        self
    }

    /// Exit 1, with this line on stderr after the tool's name.
    fn fails(mut self, line: &str) -> Row {
        self.errors.extend(format!("ln: {line}\n").bytes());
        self.exit = 1;
        self
    }

    fn changes(mut self, line: &str) -> Row {
        self.changes.push(line.to_owned());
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

fn escaped(octets: &[u8]) -> String {
    if octets.is_empty() {
        return "\"\"".to_owned();
    }
    let one = |octet: &u8| match octet {
        b'\n' => "\\n".to_owned(),
        b' ' => "\\s".to_owned(),
        b'\\' => "\\\\".to_owned(),
        33..=126 => char::from(*octet).to_string(),
        _ => format!("\\x{octet:02x}"),
    };
    octets.iter().map(one).collect()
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
        match mark {
            "given" => row.given.push(text.to_owned()),
            "posix" => row.posix = true,
            "full" => row.stdout = Out::Full,
            "closed" => row.stdout = Out::Closed,
            "out" => row.output.extend([&unescaped(text)[..], b"\n"].concat()),
            "!" => row.errors.extend([&unescaped(text)[..], b"\n"].concat()),
            "=" | "~" => row.changes.push(line.to_owned()),
            "exit" => row.exit = text.parse().unwrap(),
            other => panic!("mark {other}"),
        }
    }
    rows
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
        };
        for line in FIXTURE.lines().filter_map(|line| line.strip_prefix("+ ")) {
            place.make(line);
        }
        row.given.iter().for_each(|step| place.make(step));
        place
    }

    /// Makes what a line of the tree or of `given` names, always in `<W>`. A mode is only
    /// noted, and so is a system call that fails.
    fn make(&mut self, line: &str) {
        let words: Vec<&str> = line.split(' ').collect();
        let octets = |word: &str| self.filled(&unescaped(word));
        let path = |name: &str| self.inner.join(OsStr::from_bytes(&octets(name)));
        match words[..] {
            ["dir" | "mkdir", name] => std::fs::create_dir(path(name)).unwrap(),
            ["file", name, text] | ["write", name, text] => {
                std::fs::write(path(name), octets(text)).unwrap()
            }
            ["link", name, text] | ["ln", "-s", text, name] => {
                symlink(OsStr::from_bytes(&octets(text)), path(name)).unwrap()
            }
            ["ln", file, name] => std::fs::hard_link(path(file), path(name)).unwrap(),
            ["mkfifo", name] => {
                let name = std::ffi::CString::new(path(name).into_os_string().into_vec()).unwrap();
                // SAFETY: `name` is a string that ends in a zero octet.
                assert_eq!(unsafe { libc::mkfifo(name.as_ptr(), 0o600) }, 0);
            }
            ["chmod", mode, name] => {
                let mode = u32::from_str_radix(mode, 8).unwrap();
                self.modes.push((path(name), mode));
            }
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
                    kind if kind.is_file() => std::fs::read(&path).unwrap(),
                    _ => Vec::new(),
                };
                if found.is_dir() {
                    folders.push(path.clone());
                }
                let name = path.strip_prefix(&self.inner).unwrap();
                let name = name.as_os_str().as_bytes().to_vec();
                entries.insert(name, (found.ino(), found.mode(), held));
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

/// What a run did to the entries, in the words of the fixture and in the order of names.
fn changes(before: &BTreeMap<Vec<u8>, Entry>, after: &BTreeMap<Vec<u8>, Entry>) -> Vec<String> {
    let mut changes = Vec::new();
    for name in before.keys().filter(|name| !after.contains_key(*name)) {
        changes.push(format!("- {}", escaped(name)));
    }
    for (name, entry) in after {
        if before.get(name) == Some(entry) {
            continue;
        }
        let name = escaped(name);
        let earlier = before.iter().find(|(_, earlier)| *earlier == entry);
        changes.push(match earlier {
            Some((earlier, _)) => format!("= {name} {}", escaped(earlier)),
            None if entry.1 & libc::S_IFMT == libc::S_IFLNK => {
                format!("~ {name} {}", escaped(&entry.2))
            }
            None => format!("? {name} mode {:o}", entry.1),
        });
    }
    changes
}

/// Puts `.ln-*` in the place of each spare name, which has 16 random letters.
fn without_letters(octets: &[u8]) -> Vec<u8> {
    let mut kept = Vec::new();
    let mut rest = octets;
    while let Some(first) = rest.first() {
        let letters = rest.strip_prefix(b".ln-").and_then(|after| after.get(..16));
        if letters.is_some_and(|letters| letters.iter().all(|one| (b'a'..=b'p').contains(one))) {
            kept.extend(b".ln-*");
            rest = &rest[20..];
        } else {
            kept.push(*first);
            rest = &rest[1..];
        }
    }
    kept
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
/// anything. No test can fill a file system or give a file 65,000 names, so the kernel is
/// told to refuse.
fn refuse(call: &str, number: i32) -> Result<(), String> {
    let calls: &[libc::c_long] = match call {
        "linkat" => &[libc::SYS_linkat],
        "symlinkat" => &[libc::SYS_symlinkat],
        "unlinkat" => &[libc::SYS_unlinkat],
        "renameat" => &[libc::SYS_renameat, libc::SYS_renameat2],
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
    let environment: Vec<(Vec<u8>, Vec<u8>)> = match row.posix {
        true => vec![(b"POSIXLY_CORRECT".to_vec(), Vec::new())],
        false => Vec::new(),
    };
    let args: Vec<Vec<u8>> = row.args.iter().map(|arg| place.filled(arg)).collect();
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

/// How a run differs from what `row` expects, if it does.
fn difference(program: &mut Option<Program>, row: &Row) -> Option<String> {
    let mut place = Place::new(row);
    let kept = tempfile::tempdir_in("/tmp").unwrap();
    let at = |name: &str| kept.path().join(name);
    let before = place.entries();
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
            run_row(program, row, &place, streams)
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
    wait_for(child, ROW);
    // So that the folder can be read and removed.
    place.swap_modes();
    let after = place.entries();
    assert_eq!(place.beside(), 2, "{row:?} made an entry outside");
    let changed: Vec<String> = changes(&before, &after)
        .into_iter()
        .map(|line| String::from_utf8(without_letters(line.as_bytes())).unwrap())
        .collect();
    let filled = |line: &String| String::from_utf8(place.filled(line.as_bytes())).unwrap();
    let expected: Vec<String> = row.changes.iter().map(filled).collect();
    let read = |name: &str| std::fs::read(at(name)).unwrap_or_default();
    let exit: Option<i32> = String::from_utf8(read("code")).unwrap().parse().ok();
    let (output, errors) = (place.filled(&row.output), place.filled(&row.errors));
    let (gave, said) = (read("stdout"), without_letters(&read("stderr")));
    if exit == Some(row.exit) && gave == output && said == errors && changed == expected {
        return None;
    }
    let short = |octets: &[u8]| octets[..octets.len().min(300)].escape_ascii().to_string();
    let args: Vec<String> = row.args.iter().map(|arg| short(arg)).collect();
    Some(format!(
        "[{}] {args:?} given {:?} {}\n  gave     exit {exit:?}, \"{}\", stderr \"{}\", {changed:?}\n  expected exit {}, \"{}\", stderr \"{}\", {expected:?}",
        row.group,
        row.given,
        String::from_utf8_lossy(&read("failure")),
        short(&gave),
        short(&said),
        row.exit,
        short(&output),
        short(&errors),
    ))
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

/// AC-1. Promise class: normative compatibility vector. The commands of the frame.
#[test]
fn the_commands_of_the_frame_match_gnu() {
    check_group("the_commands_of_the_frame_match_gnu", "frame");
}

/// AC-1. Promise class: normative compatibility vector. Which name a link gets: slashes
/// and dots at the end, links to directories, and `-t`, `-T` and `-n`.
#[test]
fn names_of_links_match_gnu() {
    check_group("names_of_links_match_gnu", "names");
}

/// AC-1. Promise class: normative compatibility vector. `-L` and `-P`.
#[test]
fn followed_targets_match_gnu() {
    check_group("followed_targets_match_gnu", "following");
}

/// AC-1, AC-2. Promise class: normative compatibility vector. `-f`: what is replaced, and
/// what is refused because it is the same file or was just made.
#[test]
fn replacements_match_gnu() {
    check_group("replacements_match_gnu", "replacing");
}

/// APP-COREUTILS-LN-SAME-NAME-BY-ANOTHER-PATH, AC-1. Promise class: normative compatibility
/// vector. `-sf` where the old entry is one of two names of a file and TARGET is absolute or
/// goes through `..`. The same name is refused however TARGET is spelled, and stays with its
/// file. Another name, another file and a missing one are not taken for it.
#[test]
fn other_spellings_of_a_name_match_gnu() {
    check_group("other_spellings_of_a_name_match_gnu", "other spellings");
}

/// APP-COREUTILS-LN-SAME-NAME-INTO-A-LINKED-FOLDER, AC-1. Promise class: normative
/// compatibility vector. `-f` where a directory is a link, over a file with a second name.
/// The same name in the directory that a DIRECTORY leads to is refused however both are
/// spelled. A LINK in full counts the link itself: it is refused for a TARGET through the
/// same link, and replaced for one through the directory behind it, as GNU does it. So is
/// an entry whose file has another name that TARGET leads to from the new link.
#[test]
fn links_in_linked_folders_match_gnu() {
    check_group("links_in_linked_folders_match_gnu", "linked folders");
}

/// AC-1. Promise class: normative compatibility vector. Names of 255 and 256 octets, and
/// paths and texts of 4,095 and 4,096, the most that the kernel takes and one more.
#[test]
fn long_names_match_gnu() {
    check_group("long_names_match_gnu", "long names");
}

/// AC-1, AC-2. Promise class: normative compatibility vector. Names that are missing or in
/// a closed directory, and quoted ones.
#[test]
fn refusals_match_gnu() {
    check_group("refusals_match_gnu", "refusals");
}

/// AC-1. Promise class: normative compatibility vector. How options are read.
#[test]
fn options_match_gnu() {
    check_group("options_match_gnu", "options");
}

/// AC-1. Promise class: normative compatibility vector. A standard output that is full or
/// closed.
#[test]
fn lost_output_matches_gnu() {
    check_group("lost_output_matches_gnu", "output");
}

/// AC-1, AC-2. Promise class: normative compatibility vector. The kernel refuses a link or
/// a rename for each reason that has its own message. After a refused rename the old entry
/// is there and the spare name is not.
#[test]
fn refusals_of_the_kernel_match_gnu() {
    check_group("refusals_of_the_kernel_match_gnu", "faults");
}

/// Promise class: normative compatibility vector, for what the tool itself says. The page
/// states each of these differences from GNU.
#[test]
fn each_divergence_is_as_stated() {
    let row = |args: &str| Row::new("", args);
    let refused = |args: &str, name: &str| row(args).fails(&format!("unsupported option '{name}'"));
    let untold = |text: &str, name: &str| {
        format!("cannot replace '{name}': '{text}' leads outside and may be the same file")
    };
    let rows = vec![
        refused("-b f g", "-b"),
        refused("-i f g", "-i"),
        refused("-sr f d/n", "-r"),
        refused("-r f n", "-r"),
        refused("-d d n", "-d"),
        refused("-F d n", "-F"),
        refused("-S .old f g", "-S"),
        refused("-f --backup f g", "--backup"),
        refused("--backup=t f g", "--backup"),
        refused("--suffix=.old f g", "--suffix"),
        refused("--interactive f g", "--interactive"),
        refused("--rel -s f n", "--relative"),
        refused("--directory d n", "--directory"),
        refused("f n -b", "-b"),
        // GNU goes where these paths lead.
        row("<W>/f n").fails("failed to access '<W>/f': Capability denied"),
        row("e/../f n").fails("failed to access 'e/../f': Capability denied"),
        row("../x n").fails("failed to access '../x': Capability denied"),
        row("f <W>/n").fails("failed to create hard link '<W>/n' => 'f': Capability denied"),
        row("-s f ../n").fails("failed to create symbolic link '../n': Capability denied"),
        row("-s f ..").fails("failed to create symbolic link '../f': Capability denied"),
        row("-sf f <W>/g").fails("failed to access '<W>/g': Capability denied"),
        row("-t <W>/d f").fails("failed to access '<W>/d': Capability denied"),
        row("f g ..")
            .fails("failed to create hard link '../f' => 'f': Capability denied")
            .fails("failed to create hard link '../g' => 'g': Capability denied"),
        // A LINK that leads out may be a directory.
        row("f out")
            .given("ln -s ../else out")
            .fails("failed to create hard link 'out' => 'f': Capability denied"),
        row("-sf f out")
            .given("ln -s ../else/nosuch out")
            .fails("failed to create symbolic link 'out': Capability denied"),
        row("-sfn f out")
            .given("ln -s ../else out")
            .changes("~ out f"),
        row("-L out n")
            .given("ln -s ../else/nosuch out")
            .fails("failed to access 'out': Capability denied"),
        // The text of a new link may lead anywhere.
        row("-s /usr/nosuch n").changes("~ n /usr/nosuch"),
        row("-s ../../x n").changes("~ n ../../x"),
        row("-s /").fails("failed to create symbolic link './': No such file or directory"),
        // A file is not replaced if the text could lead back to it. GNU would know.
        row("-sf /usr/nosuch g").fails(&untold("/usr/nosuch", "g")),
        row("-sf ../x g").fails(&untold("../x", "g")),
        row("-sf ../../x d/x").fails(&untold("../../x", "d/x")),
        row("-sf ../../x f d")
            .given("write d/f D")
            .fails(&untold("../../x", "d/x"))
            .changes("~ d/f f"),
        // From the working directory there is no such file, so GNU replaces this one by a link
        // that leads to itself.
        row("-sf ../d/x d")
            .given("ln d/x h")
            .fails("'../d/x' and 'd/x' are the same file"),
        row("-sf ../d/x ld")
            .given("ln d/x h")
            .fails("'../d/x' and 'ld/x' are the same file"),
        row("-sf ../y d/sub/x")
            .given("mkdir d/sub")
            .given("ln d/x d/sub/x")
            .given("ln -s sub/x d/y")
            .fails("'../y' and 'd/sub/x' are the same file"),
        // GNU looks at the link `ld` itself, takes the names for two and replaces this one by
        // a link that leads to itself or to nothing.
        row("-sf <W>/ld/x d/x")
            .given("ln d/x h")
            .fails("'<W>/ld/x' and 'd/x' are the same file"),
        row("-sf ../w/ld/x d")
            .given("ln d/x h")
            .fails("'../w/ld/x' and 'd/x' are the same file"),
        row("-sf <W>/ld/x ld")
            .given("ln d/x h")
            .fails("'<W>/ld/x' and 'ld/x' are the same file"),
        row("-sf ../w/ld/x ld")
            .given("ln d/x h")
            .fails("'../w/ld/x' and 'ld/x' are the same file"),
        // A link is.
        row("-sfn /usr ld").changes("~ ld /usr"),
        row("-sfn ../x ld").changes("~ ld ../x"),
        // GNU says nothing and exits 0.
        row("-f f h")
            .given("ln f h")
            .given("fault unlinkat 1")
            .changes("= .ln-* f")
            .fails("cannot remove './.ln-*': Operation not permitted"),
        row("--version").prints("ln (Ken examples)"),
        // GNU is ended by SIGPIPE.
        row("-sv f n")
            .into(Out::Gone)
            .changes("~ n f")
            .fails("write error: Broken pipe"),
        // GNU reports `Bad file descriptor` and exits 1.
        row("-sv f n").into(Out::Closed).changes("~ n f"),
    ];
    check_rows("each_divergence_is_as_stated", &rows);
}

/// `ken run` itself, in `<W>` of `place`: exit code, output and messages.
fn ken_run(place: &Place, args: &[&str]) -> (Option<i32>, String, String) {
    let kept = tempfile::tempdir_in("/tmp").unwrap();
    let at = |name: &str| kept.path().join(name);
    let mut run = Command::new(env!("CARGO_BIN_EXE_ken"))
        .arg("run")
        .arg(tool().canonicalize().unwrap())
        .arg("--")
        .args(args)
        .env("LC_ALL", "C")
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
/// `--help` ends a run before any link is made.
#[test]
fn ken_run_gives_the_same() {
    let place = Place::new(&Row::new("", ""));
    let before = place.entries();
    let (exit, help, errors) = ken_run(&place, &["f", "n", "--help", "--nosuch"]);
    assert!(help.starts_with("usage: ln "), "{help}");
    assert_eq!((exit, errors.as_str()), (Some(0), ""));
    assert_eq!(changes(&before, &place.entries()), Vec::<String>::new());
    let seen = ken_run(&place, &["-vf", "f", "none", "g", "ld"]);
    let missing = "ln: failed to access 'none': No such file or directory\n";
    let made = "'ld/f' => 'f'\n'ld/g' => 'g'\n";
    assert_eq!(seen, (Some(1), made.to_owned(), missing.to_owned()));
    let made = ["= d/f f".to_owned(), "= d/g g".to_owned()];
    assert_eq!(changes(&before, &place.entries()), made);
}
