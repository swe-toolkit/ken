//! APP-COREUTILS-MV: `examples/mv/mv.ken.md`, checked and run.
//!
//! The expected streams, exit codes and moves are what GNU coreutils 9.7 `mv`
//! gave with `LC_ALL=C` for the same arguments and files, recorded as
//! constants. No test runs an `mv` program. `each_divergence_is_as_stated` pins
//! the tool's own answers and says what GNU does.
//!
//! Every row compares the whole folder before and after: each name's inode,
//! kind and contents. So a row without moves also says that nothing was lost.
//!
//! Most of the time of a `ken run` of this tool goes to checking the proofs of
//! the packages it imports. So a row test here checks the tool once, forks, and
//! runs the checked program in one child for each row, on the real host, with
//! the library function behind `ken run`. The last tests go through `ken run`
//! itself.
#![cfg(target_os = "linux")]

use std::collections::BTreeMap;
use std::fs::{File, Permissions};
use std::io::Write;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{symlink, MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use ken_elaborator::modules::{discover_source_path, SourcePathKind};
use ken_elaborator::{ElabEnv, ElabResult};

use Output::{Full, Gone, Kept};
use Setup::{Dir, Fifo, Hard, Link, Mode};

// A whole `ken run` of this tool took 57 s beside this file's other tests, on
// a busy shared machine. The watchdog leaves room for a shared CI runner.
const RUN: Duration = Duration::from_secs(600);

// One row in a forked child, without the checking. The longest took 3.4 s on
// that machine.
const ROW: Duration = Duration::from_secs(120);

// The stack `ken run` gives its elaboration and evaluation thread
// (`CLI_ELABORATION_STACK_BYTES` in ken-cli's main.rs). Stated so that these
// rows run on what the command runs on, not on the harness's default.
const STACK: usize = 256 * 1024 * 1024;

const HELP: &str = "Try 'mv --help' for more information.\n";

/// One thing that a row's folder has besides `FIXTURE`, made in order. A `Mode`
/// comes last, after the folder has been read.
#[derive(Clone, Copy)]
enum Setup {
    Dir(&'static str),
    /// A name and its contents.
    File(&'static str, &'static str),
    Mode(&'static str, u32),
    /// Where the link leads, and its name.
    Link(&'static str, &'static str),
    /// A file and a second name for it.
    Hard(&'static str, &'static str),
    Fifo(&'static str),
}

/// The folder of every row.
const FIXTURE: [Setup; 16] = [
    Dir("sub"),
    Dir("d/full"),
    Dir("e/x"),
    Dir("full/k"),
    Dir("ro"),
    Setup::File("a", "A"),
    Setup::File("b", "B"),
    Setup::File("sub/a", "SA"),
    Setup::File("d/c", "DC"),
    Setup::File("d/full/z", "Z"),
    Setup::File("e/x/l", "L"),
    Setup::File("full/k/f", "F"),
    Setup::File("ro/r", "R"),
    Hard("a", "hard"),
    Link("a", "sym"),
    Mode("ro", 0o555),
];

/// Standard output: a file, `/dev/full`, which refuses every write, or a pipe
/// that nobody reads.
#[derive(Clone, Copy, PartialEq)]
enum Output {
    Kept,
    Full,
    Gone,
}

fn tool() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/mv/mv.ken.md")
}

/// One run in a folder of its own, and what it must print, return and move.
struct Row {
    args: Vec<String>,
    setup: Vec<Setup>,
    posix: bool,
    output: Output,
    terminal: bool,
    code: i32,
    stdout: String,
    stderr: String,
    moves: Vec<(&'static str, &'static str)>,
}

/// A row that ends with exit code 0, prints nothing and moves nothing until it
/// is told otherwise.
fn row(args: &[&str]) -> Row {
    Row {
        args: args.iter().map(|arg| (*arg).to_owned()).collect(),
        setup: FIXTURE.to_vec(),
        posix: false,
        output: Kept,
        terminal: false,
        code: 0,
        stdout: String::new(),
        stderr: String::new(),
        moves: Vec::new(),
    }
}

impl Row {
    fn given(mut self, more: &[Setup]) -> Row {
        self.setup.extend(more);
        self
    }

    /// `POSIXLY_CORRECT` is set, to nothing.
    fn posix(mut self) -> Row {
        self.posix = true;
        self
    }

    fn into_full(mut self) -> Row {
        self.output = Full;
        self
    }

    fn into_a_pipe_without_a_reader(mut self) -> Row {
        self.output = Gone;
        self
    }

    /// Standard input is a terminal.
    fn at_a_terminal(mut self) -> Row {
        self.terminal = true;
        self
    }

    fn moves(mut self, moves: &[(&'static str, &'static str)]) -> Row {
        self.moves = moves.to_vec();
        self
    }

    fn prints(mut self, stdout: &str) -> Row {
        self.stdout = stdout.to_owned();
        self
    }

    /// Exit 1, with `mv: ` and each of these messages.
    fn fails(mut self, messages: &[&str]) -> Row {
        self.code = 1;
        self.stderr = messages
            .iter()
            .map(|text| format!("mv: {text}\n"))
            .collect();
        self
    }

    /// Exit 1, with `mv: `, this message and GNU's `Try` line.
    fn misused(mut self, message: &str) -> Row {
        self.code = 1;
        self.stderr = format!("mv: {message}\n{HELP}");
        self
    }
}

fn make(root: &Path, setup: &Setup) {
    match *setup {
        Dir(name) => std::fs::create_dir_all(root.join(name)),
        Setup::File(name, contents) => std::fs::write(root.join(name), contents),
        Mode(name, mode) => std::fs::set_permissions(root.join(name), Permissions::from_mode(mode)),
        Link(target, name) => symlink(target, root.join(name)),
        Hard(file, name) => std::fs::hard_link(root.join(file), root.join(name)),
        Fifo(name) => {
            let made = Command::new("mkfifo").arg(root.join(name)).status();
            assert!(made.unwrap().success(), "mkfifo");
            Ok(())
        }
    }
    .unwrap();
}

/// Every name below the folder, with its inode number and what it holds.
type Tree = BTreeMap<String, (u64, String)>;

/// Reads the folder, after giving itself the right to read each entry.
fn tree(root: &Path) -> Tree {
    let mut found = Tree::new();
    let mut pending = vec![root.to_owned()];
    while let Some(path) = pending.pop() {
        let metadata = std::fs::symlink_metadata(&path).unwrap();
        let grant = |bits: u32| {
            let mode = Permissions::from_mode(metadata.mode() | bits);
            std::fs::set_permissions(&path, mode).unwrap();
        };
        let kind = metadata.file_type();
        let held = if kind.is_dir() {
            grant(0o700);
            let entries = std::fs::read_dir(&path).unwrap();
            pending.extend(entries.map(|entry| entry.unwrap().path()));
            "a directory".to_owned()
        } else if kind.is_symlink() {
            format!("a link to {}", std::fs::read_link(&path).unwrap().display())
        } else if kind.is_file() {
            grant(0o600);
            format!("a file with {:?}", std::fs::read_to_string(&path).unwrap())
        } else {
            "a FIFO".to_owned()
        };
        let name = path.strip_prefix(root).unwrap().to_str().unwrap();
        if !name.is_empty() {
            found.insert(name.to_owned(), (metadata.ino(), held));
        }
    }
    found
}

/// The tree after these renames, each of which replaces what is in its way.
fn after_moves(mut tree: Tree, moves: &[(&str, &str)]) -> Tree {
    for (from, to) in moves {
        let below = |name: &str, top: &str| {
            name.strip_prefix(top)
                .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
        };
        let (moved, mut rest): (Tree, Tree) =
            tree.into_iter().partition(|(name, _)| below(name, from));
        assert!(!moved.is_empty(), "no {from} to move");
        rest.retain(|name, _| !below(name, to));
        rest.extend(
            moved
                .into_iter()
                .map(|(name, held)| (format!("{to}{}", &name[from.len()..]), held)),
        );
        tree = rest;
    }
    tree
}

/// The names that differ, with what each tree has there.
fn differences(seen: &Tree, expected: &Tree) -> String {
    let mut names: Vec<&String> = seen.keys().chain(expected.keys()).collect();
    names.sort();
    names.dedup();
    names.retain(|name| seen.get(*name) != expected.get(*name));
    let shown = |name: &&String| {
        let (seen, expected) = (seen.get(*name), expected.get(*name));
        format!("{name}: {seen:?}, expected {expected:?}")
    };
    names.iter().map(shown).collect::<Vec<_>>().join("\n  ")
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

/// Both ends of a new terminal, or of a new pipe.
fn pair(terminal: bool) -> std::io::Result<(OwnedFd, OwnedFd)> {
    let mut ends = [0; 2];
    // SAFETY: both calls write two descriptors to `ends`, and `openpty` takes
    // null for the name, the attributes and the size.
    let made = unsafe {
        if terminal {
            let (first, second) = (&mut ends[0] as *mut _, &mut ends[1] as *mut _);
            let none = std::ptr::null_mut();
            libc::openpty(first, second, none, none.cast(), none.cast())
        } else {
            libc::pipe(ends.as_mut_ptr())
        }
    };
    if made != 0 {
        return Err(std::io::Error::last_os_error());
    }
    // SAFETY: both descriptors are new and owned by nothing else.
    Ok(unsafe { (OwnedFd::from_raw_fd(ends[0]), OwnedFd::from_raw_fd(ends[1])) })
}

/// Runs `main` of the checked program for `row` in this forked child, whose
/// standard streams and working directory it replaces.
fn run_row(program: Program, row: &Row, dir: &Path, out: &Path) -> Result<i32, String> {
    let (env, results) = program;
    let text = |error: std::io::Error| error.to_string();
    let (_keyboard, screen) = pair(true).map_err(text)?;
    let stdin = if row.terminal {
        screen
    } else {
        File::open("/dev/null").map_err(text)?.into()
    };
    let stdout: OwnedFd = match row.output {
        Kept => File::create(out.join("stdout")).map_err(text)?.into(),
        Full => {
            let full = File::options().write(true).open("/dev/full");
            full.map_err(text)?.into()
        }
        // The reading end closes here.
        Gone => pair(false).map_err(text)?.1,
    };
    let stderr: OwnedFd = File::create(out.join("stderr")).map_err(text)?.into();
    for (file, stream) in [(&stdin, 0), (&stdout, 1), (&stderr, 2)] {
        // SAFETY: both descriptors are open, and this process is a forked
        // child whose standard streams nothing else uses.
        if unsafe { libc::dup2(file.as_raw_fd(), stream) } != stream {
            return Err(text(std::io::Error::last_os_error()));
        }
    }
    std::env::set_current_dir(dir).map_err(text)?;
    let mut environment = vec![(b"LC_ALL".to_vec(), b"C".to_vec())];
    if row.posix {
        environment.push((b"POSIXLY_CORRECT".to_vec(), Vec::new()));
    }
    let arguments: Vec<Vec<u8>> = row.args.iter().map(|arg| arg.clone().into()).collect();
    let seen = ken_cli::run_elaborated_program_effect_observation(
        env,
        results,
        &arguments,
        &environment,
        dir.as_os_str().as_bytes(),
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

/// Checks the tool once, runs every row in its own child process, and fails
/// with all the rows that differ.
fn check_rows(name: &'static str, rows: Vec<Row>) {
    let worker = std::thread::Builder::new()
        .stack_size(STACK)
        .spawn(move || differing_rows(name, &rows))
        .unwrap();
    let failures = worker.join().expect("the row runner finished");
    assert!(failures.is_empty(), "\n{}", failures.join("\n"));
}

fn differing_rows(name: &str, rows: &[Row]) -> Vec<String> {
    let started = Instant::now();
    let program = checked_tool();
    eprintln!("{name}: checked: {:?}", started.elapsed());
    let mut failures = Vec::new();
    let mut longest = Duration::ZERO;
    for row in rows {
        let outer = tempfile::tempdir_in("/tmp").unwrap();
        let dir = tempfile::tempdir_in(outer.path()).unwrap();
        let out = tempfile::tempdir_in("/tmp").unwrap();
        let (modes, others): (Vec<Setup>, Vec<Setup>) = row
            .setup
            .iter()
            .partition(|setup| matches!(setup, Mode(..)));
        others.iter().for_each(|setup| make(dir.path(), setup));
        let expected_tree = after_moves(tree(dir.path()), &row.moves);
        modes.iter().for_each(|setup| make(dir.path(), setup));
        let begun = Instant::now();
        // The child writes through its copy of this process's standard
        // streams. Holding both locks across the fork, with nothing buffered,
        // means that no other thread holds one in the child, which has only
        // this thread and may take them again.
        let mut stdout = std::io::stdout().lock();
        let stderr = std::io::stderr().lock();
        stdout.flush().unwrap();
        // SAFETY: the child runs only the interpreter, which starts no thread
        // and takes no lock of the harness's but the two held here. It leaves
        // through `_exit`, so it never returns into the harness. glibc keeps
        // the allocator usable in a forked child.
        let child = unsafe { libc::fork() };
        assert!(child >= 0, "fork: {}", std::io::Error::last_os_error());
        if child == 0 {
            let ran = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                run_row(program, row, dir.path(), out.path())
            }));
            let (name, text) = match ran {
                Ok(Ok(code)) => ("code", code.to_string()),
                Ok(Err(error)) => ("error", error),
                Err(_) => ("error", "panic".to_owned()),
            };
            let _ = std::fs::write(out.path().join(name), text);
            // SAFETY: `_exit` ends the child at once, without unwinding.
            unsafe { libc::_exit(0) };
        }
        drop((stdout, stderr));
        let ended = wait_for(child);
        longest = longest.max(begun.elapsed());
        // Read first, so that the folder can be removed whatever the row left.
        let seen_tree = tree(dir.path());
        let read = |name: &str| {
            std::fs::read(out.path().join(name))
                .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
                .unwrap_or_default()
        };
        let args = &row.args;
        if ended != Some(0) || !read("error").is_empty() {
            failures.push(format!("{args:?}: {ended:?}: {}", read("error")));
            continue;
        }
        let expected = (row.code.to_string(), row.stdout.clone(), row.stderr.clone());
        let seen = (read("code"), read("stdout"), read("stderr"));
        if seen != expected {
            failures.push(format!(
                "{args:?}\n  gave     {seen:?}\n  expected {expected:?}"
            ));
        }
        if seen_tree != expected_tree {
            let differences = differences(&seen_tree, &expected_tree);
            failures.push(format!("{args:?}\n  {differences}"));
        }
    }
    eprintln!(
        "{name}: {} rows: {:?}, the longest {longest:?} (watchdog {ROW:?})",
        rows.len(),
        started.elapsed()
    );
    failures
}

/// The child's exit code, or None if it was killed, by this watchdog or
/// otherwise.
fn wait_for(child: libc::pid_t) -> Option<i32> {
    let started = Instant::now();
    let mut status: libc::c_int = 0;
    loop {
        // SAFETY: `child` is this process's own child and is waited for only
        // here; `status` is a valid out-pointer.
        let waited = unsafe { libc::waitpid(child, &mut status, libc::WNOHANG) };
        if waited == child {
            return libc::WIFEXITED(status).then(|| libc::WEXITSTATUS(status));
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
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// Promise class: normative compatibility vector (what GNU moves where, and
/// its `-v` lines).
#[test]
fn moves_match_gnu() {
    let rows = vec![
        row(&["a", "z"]).moves(&[("a", "z")]),
        row(&["a", "b"]).moves(&[("a", "b")]),
        row(&["a", "d"]).moves(&[("a", "d/a")]),
        row(&["a", "d/"]).moves(&[("a", "d/a")]),
        row(&["d", "z"]).moves(&[("d", "z")]),
        row(&["e", "d"]).moves(&[("e", "d/e")]),
        row(&["e/x/", "z"]).moves(&[("e/x", "z")]),
        row(&["a", "b", "d"]).moves(&[("a", "d/a"), ("b", "d/b")]),
        row(&["-t", "d", "a", "b"]).moves(&[("a", "d/a"), ("b", "d/b")]),
        row(&["-v", "a", "b", "d"])
            .moves(&[("a", "d/a"), ("b", "d/b")])
            .prints("renamed 'a' -> 'd/a'\nrenamed 'b' -> 'd/b'\n"),
        row(&["-n", "a", "b"]),
        row(&["-nv", "a", "b"]),
        row(&["-vt", "d", "a", "nofile", "b"])
            .moves(&[("a", "d/a"), ("b", "d/b")])
            .prints("renamed 'a' -> 'd/a'\nrenamed 'b' -> 'd/b'\n")
            .fails(&["cannot stat 'nofile': No such file or directory"]),
        row(&["-v", "e/x///", "d/"])
            .moves(&[("e/x", "d/x")])
            .prints("renamed 'e/x///' -> 'd/x'\n"),
        row(&["-v", "d", "z//"])
            .moves(&[("d", "z")])
            .prints("renamed 'd' -> 'z//'\n"),
        row(&["-v", "sub/a", "./"])
            .moves(&[("sub/a", "a")])
            .prints("renamed 'sub/a' -> './a'\n"),
        row(&["-v", "a", "d/."])
            .moves(&[("a", "d/a")])
            .prints("renamed 'a' -> 'd/./a'\n"),
        row(&["sub/a", "."]).moves(&[("sub/a", "a")]),
        row(&["full", "d/full/n"]).moves(&[("full", "d/full/n")]),
        row(&["full/k", "d/full"]).moves(&[("full/k", "d/full/k")]),
        row(&["-n", "a", "z"]).moves(&[("a", "z")]),
        row(&["a", "hard", "d"]).moves(&[("a", "d/a"), ("hard", "d/hard")]),
        row(&["sub/a", "b"]).moves(&[("sub/a", "b")]),
        // A symbolic link moves itself, not the file that it leads to.
        row(&["sym", "z"]).moves(&[("sym", "z")]),
        row(&["-v", "b", "sym", "d"])
            .moves(&[("b", "d/b"), ("sym", "d/sym")])
            .prints("renamed 'b' -> 'd/b'\nrenamed 'sym' -> 'd/sym'\n"),
        row(&["-T", "d", "x"])
            .given(&[Dir("x")])
            .moves(&[("d", "x")]),
        row(&["a", "d/a"])
            .given(&[Dir("d/a")])
            .moves(&[("a", "d/a/a")]),
        row(&["-vT", "d/", "x/"])
            .given(&[Dir("x")])
            .moves(&[("d", "x")])
            .prints("renamed 'd/' -> 'x/'\n"),
        row(&["-v", "p", "z"])
            .given(&[Fifo("p"), Mode("p", 0o000)])
            .moves(&[("p", "z")])
            .prints("renamed 'p' -> 'z'\n"),
        row(&["a", "b"])
            .given(&[Mode("a", 0o000), Mode("b", 0o000)])
            .moves(&[("a", "b")]),
        row(&["d", "z"])
            .given(&[Mode("d", 0o000)])
            .moves(&[("d", "z")]),
        row(&["full", "z"])
            .given(&[Link("gone", "full/dang")])
            .moves(&[("full", "z")]),
    ];
    check_rows("moves", rows);
}

/// Promise class: normative compatibility vector (GNU's message, exit code and
/// order of checks for a source that cannot move, and for `-n`).
#[test]
fn refusals_match_gnu() {
    let long = "x".repeat(300);
    let too_long = |name: &str| format!("cannot stat '{name}': File name too long");
    let rows = vec![
        row(&["nofile", "z"]).fails(&["cannot stat 'nofile': No such file or directory"]),
        row(&["a", "b/z"]).fails(&["cannot stat 'b/z': Not a directory"]),
        row(&["a", "a"]).fails(&["'a' and 'a' are the same file"]),
        row(&["a", "./a"]).fails(&["'a' and './a' are the same file"]),
        row(&["a", "hard"]).fails(&["'a' and 'hard' are the same file"]),
        row(&["d", "b"]).fails(&["cannot overwrite non-directory 'b' with directory 'd'"]),
        row(&["-T", "a", "d"]).fails(&["cannot overwrite directory 'd' with non-directory 'a'"]),
        row(&["full", "d"]).fails(&["cannot overwrite 'd/full': Directory not empty"]),
        row(&["d", "d/n"]).fails(&["cannot move 'd' to a subdirectory of itself, 'd/n'"]),
        row(&["d", "d"]).fails(&["cannot move 'd' to a subdirectory of itself, 'd/d'"]),
        row(&["a", "z/"]).fails(&["cannot move 'a' to 'z/': Not a directory"]),
        row(&["a", "nodir/z"]).fails(&["cannot move 'a' to 'nodir/z': No such file or directory"]),
        row(&["ro/r", "z"]).fails(&["cannot move 'ro/r' to 'z': Permission denied"]),
        row(&["a", "ro"]).fails(&["cannot move 'a' to 'ro/a': Permission denied"]),
        row(&["a", "b", "z"]).fails(&["target 'z': No such file or directory"]),
        row(&["-t", "nodir", "a"]).fails(&["target directory 'nodir': No such file or directory"]),
        row(&["a", "sub/a", "d"])
            .moves(&[("a", "d/a")])
            .fails(&["will not overwrite just-created 'd/a' with 'sub/a'"]),
        row(&["nofile", "b/z"]).fails(&["cannot stat 'nofile': No such file or directory"]),
        row(&["nofile", "nodir/z"]).fails(&["cannot stat 'nofile': No such file or directory"]),
        row(&["nofile/", "z"]).fails(&["cannot stat 'nofile/': No such file or directory"]),
        row(&["a/", "z"]).fails(&["cannot stat 'a/': Not a directory"]),
        row(&["a", "b/"]).fails(&["cannot stat 'b/': Not a directory"]),
        row(&["d", "b/"]).fails(&["cannot stat 'b/': Not a directory"]),
        row(&["a", "."]).fails(&["'a' and './a' are the same file"]),
        row(&["d/c", "d"]).fails(&["'d/c' and 'd/c' are the same file"]),
        row(&["-T", "d", "./d"]).fails(&["'d' and './d' are the same file"]),
        row(&["d", "d/c"]).fails(&["cannot overwrite non-directory 'd/c' with directory 'd'"]),
        row(&["d", "d/nodir/x"])
            .fails(&["cannot move 'd' to 'd/nodir/x': No such file or directory"]),
        row(&["-T", "e/x", "e"]).fails(&["cannot overwrite 'e': Directory not empty"]),
        row(&["d/", "d/n/"]).fails(&["cannot move 'd/' to a subdirectory of itself, 'd/n/'"]),
        row(&["b", "ro/r"]).fails(&["cannot move 'b' to 'ro/r': Permission denied"]),
        row(&["-f", "b", "ro/r"]).fails(&["cannot move 'b' to 'ro/r': Permission denied"]),
        row(&["-n", "nofile", "b"]).fails(&["cannot stat 'nofile': No such file or directory"]),
        row(&["-n", "a", "b/z"]).fails(&["cannot stat 'b/z': Not a directory"]),
        row(&["-n", "d", "d/n"]).fails(&["cannot move 'd' to a subdirectory of itself, 'd/n'"]),
        row(&["a", "b", "hard"]).fails(&["target 'hard': Not a directory"]),
        row(&["-t", "b", "a"]).fails(&["target directory 'b': Not a directory"]),
        row(&["a", "b", "z/"]).fails(&["target 'z/': No such file or directory"]),
        row(&["-t", "d/c/", "a"]).fails(&["target directory 'd/c/': Not a directory"]),
        row(&["a", "z/."]).fails(&["cannot move 'a' to 'z/.': No such file or directory"]),
        row(&["", "z"]).fails(&["cannot stat '': No such file or directory"]),
        row(&["a", ""]).fails(&["cannot overwrite directory '' with non-directory 'a'"]),
        row(&["d", ""]).fails(&["cannot move 'd' to '': Device or resource busy"]),
        row(&["", ""]).fails(&["cannot stat '': No such file or directory"]),
        row(&["a", "b", ""]).fails(&["target '': No such file or directory"]),
        row(&["-t", "", "a"]).fails(&["target directory '': No such file or directory"]),
        row(&[".", "z"]).fails(&["cannot move '.' to 'z': Device or resource busy"]),
        row(&[".", "d"]).fails(&["cannot move '.' to 'd/.': Device or resource busy"]),
        row(&["d/.", "sub"]).fails(&["cannot move 'd/.' to 'sub/.': Device or resource busy"]),
        row(&[".", "b"]).fails(&["cannot overwrite non-directory 'b' with directory '.'"]),
        row(&["-T", "d", "."]).fails(&["cannot move 'd' to '.': Device or resource busy"]),
        row(&["-T", "a", "./"]).fails(&["cannot overwrite directory './' with non-directory 'a'"]),
        row(&["a", "d"])
            .given(&[Dir("d/a")])
            .fails(&["cannot overwrite directory 'd/a' with non-directory 'a'"]),
        row(&["e", "d"])
            .given(&[Setup::File("d/e", "q")])
            .fails(&["cannot overwrite non-directory 'd/e' with directory 'e'"]),
        row(&["-T", "x", "d"])
            .given(&[Dir("x")])
            .fails(&["cannot overwrite 'd': Directory not empty"]),
        row(&["a", "d"])
            .given(&[Mode("d", 0o000)])
            .fails(&["cannot stat 'd/a': Permission denied"]),
        row(&["d/c", "z"])
            .given(&[Mode("d", 0o000)])
            .fails(&["cannot stat 'd/c': Permission denied"]),
        row(&["a", "d"])
            .given(&[Mode("d", 0o444)])
            .fails(&["cannot stat 'd/a': Permission denied"]),
        row(&["e", "sub"])
            .given(&[Mode("e", 0o000)])
            .fails(&["cannot move 'e' to 'sub/e': Permission denied"]),
        row(&["-n", "a", "d"])
            .given(&[Mode("d", 0o000)])
            .fails(&["cannot stat 'd/a': Permission denied"]),
        row(&[&long, "z"]).fails(&[&too_long(&long)]),
        row(&["a", &long]).fails(&[&too_long(&long)]),
        // `-n` leaves an existing destination alone before any other check.
        row(&["-n", "a", "a"]),
        row(&["-n", "a", "hard"]),
        row(&["-n", "d", "b"]),
        row(&["-n", "full", "d"]),
        row(&["-nT", "a", "d"]),
        row(&["-n", "b", "ro/r"]),
        row(&["-n", "a", "sub/a", "d"]).moves(&[("a", "d/a")]),
        row(&["-n", "a", ""]),
    ];
    check_rows("refusals", rows);
}

/// Promise class: normative compatibility vector (GNU moves the other sources
/// when one fails, and never replaces a file that the same run has moved).
#[test]
fn several_sources_match_gnu() {
    let rows = vec![
        row(&["a", "a", "d"])
            .moves(&[("a", "d/a")])
            .fails(&["cannot stat 'a': No such file or directory"]),
        row(&["sub/a", "a", "d"])
            .moves(&[("sub/a", "d/a")])
            .fails(&["will not overwrite just-created 'd/a' with 'a'"]),
        row(&["a", "d/a", "d"])
            .moves(&[("a", "d/a")])
            .fails(&["'d/a' and 'd/a' are the same file"]),
        row(&["-v", "a", "sub/a", "b", "d"])
            .moves(&[("a", "d/a"), ("b", "d/b")])
            .prints("renamed 'a' -> 'd/a'\nrenamed 'b' -> 'd/b'\n")
            .fails(&["will not overwrite just-created 'd/a' with 'sub/a'"]),
        row(&["nofile", "a", "nodir/q", "b", "d"])
            .moves(&[("a", "d/a"), ("b", "d/b")])
            .fails(&[
                "cannot stat 'nofile': No such file or directory",
                "cannot stat 'nodir/q': No such file or directory",
            ]),
        row(&["a", "sub/a", "sub/a", "d"])
            .moves(&[("a", "d/a")])
            .fails(&[
                "will not overwrite just-created 'd/a' with 'sub/a'",
                "will not overwrite just-created 'd/a' with 'sub/a'",
            ]),
        row(&["a", "b", "c", "d"])
            .moves(&[("a", "d/a"), ("b", "d/b")])
            .fails(&["cannot stat 'c': No such file or directory"]),
        row(&["-t", "d", "a", "sub/a"])
            .moves(&[("a", "d/a")])
            .fails(&["will not overwrite just-created 'd/a' with 'sub/a'"]),
        row(&["-v", "x", "sub/x", "d"])
            .given(&[Dir("x"), Dir("sub/x"), Setup::File("sub/x/q", "q")])
            .moves(&[("x", "d/x"), ("sub/x", "d/x")])
            .prints("renamed 'x' -> 'd/x'\nrenamed 'sub/x' -> 'd/x'\n"),
        row(&["x", "sub/x", "d"])
            .given(&[Dir("x"), Dir("sub/x"), Setup::File("x/q", "q")])
            .moves(&[("x", "d/x")])
            .fails(&["cannot overwrite 'd/x': Directory not empty"]),
        row(&["x", "sub/x", "d"])
            .given(&[Setup::File("x", "q"), Dir("sub/x")])
            .moves(&[("x", "d/x")])
            .fails(&["cannot overwrite non-directory 'd/x' with directory 'sub/x'"]),
        row(&["x", "sub/x", "d"])
            .given(&[Dir("x"), Setup::File("sub/x", "q")])
            .moves(&[("x", "d/x")])
            .fails(&["cannot overwrite directory 'd/x' with non-directory 'sub/x'"]),
        row(&["x", "sub/x", "d"])
            .given(&[
                Setup::File("x", "q"),
                Hard("x", "d/x"),
                Setup::File("sub/x", "r"),
            ])
            .moves(&[("sub/x", "d/x")])
            .fails(&["'x' and 'd/x' are the same file"]),
        row(&["b", "x", "d"])
            .given(&[Dir("d/b"), Setup::File("x", "q")])
            .moves(&[("x", "d/x")])
            .fails(&["cannot overwrite directory 'd/b' with non-directory 'b'"]),
        row(&["-t", "d", "a", "b"])
            .given(&[Mode("d", 0o000)])
            .fails(&[
                "cannot stat 'd/a': Permission denied",
                "cannot stat 'd/b': Permission denied",
            ]),
        row(&["-v", "a", "z"])
            .into_full()
            .moves(&[("a", "z")])
            .fails(&["write error: No space left on device"]),
        row(&["-v", "a", "nofile", "b", "d"])
            .into_full()
            .moves(&[("a", "d/a"), ("b", "d/b")])
            .fails(&[
                "cannot stat 'nofile': No such file or directory",
                "write error: No space left on device",
            ]),
        // The reason goes if a message comes after the last lost line.
        row(&["-v", "a", "nofile", "d"])
            .into_full()
            .moves(&[("a", "d/a")])
            .fails(&[
                "cannot stat 'nofile': No such file or directory",
                "write error",
            ]),
        row(&["-v", "nofile", "a", "d"])
            .into_full()
            .moves(&[("a", "d/a")])
            .fails(&[
                "cannot stat 'nofile': No such file or directory",
                "write error: No space left on device",
            ]),
        row(&["a", "z"]).into_full().moves(&[("a", "z")]),
    ];
    check_rows("several sources", rows);
}

/// Promise class: normative compatibility vector (GNU's option syntax and its
/// messages for a refused command line).
#[test]
fn options_match_gnu() {
    let rows = vec![
        row(&["-nf", "a", "b"]).moves(&[("a", "b")]),
        row(&["-fn", "a", "b"]),
        row(&["-nvf", "a", "b"]).moves(&[("a", "b")]).prints("renamed 'a' -> 'b'\n"),
        row(&["--no-clobber", "--force", "a", "b"]).moves(&[("a", "b")]),
        row(&["--no-clobber", "a", "b"]),
        row(&["--verbose", "a", "z"]).moves(&[("a", "z")]).prints("renamed 'a' -> 'z'\n"),
        row(&["--verb", "a", "z"]).moves(&[("a", "z")]).prints("renamed 'a' -> 'z'\n"),
        row(&["--no-target-directory", "d", "z"]).moves(&[("d", "z")]),
        row(&["-td", "a", "b"]).moves(&[("a", "d/a"), ("b", "d/b")]),
        row(&["-vtd", "a"]).moves(&[("a", "d/a")]).prints("renamed 'a' -> 'd/a'\n"),
        row(&["-tvd", "a"]).fails(&["target directory 'vd': No such file or directory"]),
        row(&["--target-directory=d", "a"]).moves(&[("a", "d/a")]),
        row(&["--target=d", "a"]).moves(&[("a", "d/a")]),
        row(&["--target-directory", "d", "a"]).moves(&[("a", "d/a")]),
        row(&["a", "-v", "z"]).moves(&[("a", "z")]).prints("renamed 'a' -> 'z'\n"),
        row(&["--", "a", "z"]).moves(&[("a", "z")]),
        row(&["a", "b", "--", "-v"]).fails(&["target '-v': No such file or directory"]),
        row(&["-", "z"]).fails(&["cannot stat '-': No such file or directory"]),
        row(&[]).misused("missing file operand"),
        row(&["a"]).misused("missing destination file operand after 'a'"),
        row(&["-T"]).misused("missing file operand"),
        row(&["-T", "a"]).misused("missing destination file operand after 'a'"),
        row(&["-T", "a", "b", "c"]).misused("extra operand 'c'"),
        row(&["-t", "d"]).misused("missing file operand"),
        row(&["-t"]).misused("option requires an argument -- 't'"),
        row(&["--target-directory"]).misused("option '--target-directory' requires an argument"),
        row(&["--target-directory=", "a"]).fails(&["target directory '': No such file or directory"]),
        row(&["--bogus", "a", "b"]).misused("unrecognized option '--bogus'"),
        row(&["--bogus=1", "a", "b"]).misused("unrecognized option '--bogus=1'"),
        row(&["a", "--bogus"]).misused("unrecognized option '--bogus'"),
        row(&["-x", "a", "b"]).misused("invalid option -- 'x'"),
        row(&["-vx", "a", "b"]).misused("invalid option -- 'x'"),
        row(&["--force=1", "a", "b"]).misused("option '--force' doesn't allow an argument"),
        row(&["--no", "a", "b"]).misused("option '--no' is ambiguous; possibilities: '--no-clobber' '--no-copy' '--no-target-directory'"),
        row(&["--s", "a", "b"]).misused("option '--s' is ambiguous; possibilities: '--strip-trailing-slashes' '--suffix'"),
        row(&["--ver", "a", "b"]).misused("option '--ver' is ambiguous; possibilities: '--verbose' '--version'"),
        row(&["--=", "a", "b"]).misused("option '--=' is ambiguous; possibilities: '--backup' '--context' '--debug' '--exchange' '--force' '--interactive' '--no-clobber' '--no-copy' '--no-target-directory' '--strip-trailing-slashes' '--suffix' '--target-directory' '--update' '--verbose' '--help' '--version'"),
        row(&["-T", "-t", "d", "a"]).fails(&["cannot combine --target-directory (-t) and --no-target-directory (-T)"]),
        row(&["-T", "-t", "d"]).misused("missing file operand"),
        row(&["-t", "d", "-t", "sub", "a"]).fails(&["multiple target directories specified"]),
        row(&["-t", "d", "-t", "sub", "--bogus", "a"]).fails(&["multiple target directories specified"]),
        row(&["a", "z", "-v"]).posix().fails(&["target '-v': No such file or directory"]),
        row(&["a", "-v", "d"]).posix().moves(&[("a", "d/a")]).fails(&["cannot stat '-v': No such file or directory"]),
        row(&["--", "-x", "z"]).given(&[Setup::File("-x", "q")]).moves(&[("-x", "z")]),
    ];
    check_rows("options", rows);
}

/// Promise class: normative compatibility vector (GNU's quoting of a name in a
/// message and in a `-v` line).
#[test]
fn quoted_names_match_gnu() {
    let rows = vec![
        row(&["-v", "p q", "it's"])
            .given(&[Setup::File("p q", "q")])
            .moves(&[("p q", "it's")])
            .prints("renamed 'p q' -> \"it's\"\n"),
        row(&["-v", "x", "n\nl"])
            .given(&[Setup::File("x", "q")])
            .moves(&[("x", "n\nl")])
            .prints("renamed 'x' -> 'n'$'\\n''l'\n"),
        row(&["it's", "z"]).fails(&["cannot stat \"it's\": No such file or directory"]),
        row(&["a\\b", "z"]).fails(&["cannot stat 'a\\b': No such file or directory"]),
        row(&["n\nl", "z"]).fails(&["cannot stat 'n'$'\\n''l': No such file or directory"]),
        row(&["é", "z"]).fails(&["cannot stat ''$'\\303\\251': No such file or directory"]),
        row(&["it's"]).misused("missing destination file operand after \"it's\""),
        row(&["-T", "a", "b", "it's $x"]).misused("extra operand 'it'\\''s $x'"),
        row(&["a", "b", "it's"]).fails(&["target \"it's\": No such file or directory"]),
        row(&["-t", "no'd", "a"]).fails(&["target directory \"no'd\": No such file or directory"]),
        row(&["it's", "./it's"])
            .given(&[Setup::File("it's", "q")])
            .fails(&["\"it's\" and \"./it's\" are the same file"]),
        row(&["it's", "b"])
            .given(&[Dir("it's")])
            .fails(&["cannot overwrite non-directory 'b' with directory \"it's\""]),
        row(&["-v", "q'", "a:b"])
            .given(&[Setup::File("q'", "q")])
            .moves(&[("q'", "a:b")])
            .prints("renamed \"q'\" -> 'a:b'\n"),
        row(&["--bo'gus", "a"]).misused("unrecognized option '--bo'gus'"),
    ];
    check_rows("names", rows);
}

/// APP-COREUTILS-ABSOLUTE-PATHS. Promise class: normative compatibility vector (what GNU does
/// with a symbolic link as SOURCE and as DEST).
///
/// MEASURED: the exit code, both streams, and the tree with its inode numbers, so that a file
/// that was made anew would show. CLAIMED: a link is moved or replaced as an entry of its own,
/// a link to a directory takes sources into that directory, and a file that a link leads to is
/// not lost. THE GAP: what another process does in between.
#[test]
fn links_match_gnu() {
    let same = |one: &str, other: &str| format!("'{one}' and '{other}' are the same file");
    let linked = [Link("d", "ld")];
    let rows = vec![
        // The file would be gone, and the link would lead to itself.
        row(&["sym", "a"]).fails(&[&same("sym", "a")]),
        row(&["sym", "./sub/../a"]).fails(&[&same("sym", "./sub/../a")]),
        row(&["sym", "sym"]).fails(&[&same("sym", "sym")]),
        row(&["-f", "far", "a"])
            .given(&[Link("sym", "far")])
            .fails(&[&same("far", "a")]),
        row(&["ld/c", "d/c"])
            .given(&linked)
            .fails(&[&same("ld/c", "d/c")]),
        // `a` is still there after these.
        row(&["sym", "hard"]).moves(&[("sym", "hard")]),
        row(&["sym", "b"]).moves(&[("sym", "b")]),
        row(&["a", "sym"]).moves(&[("a", "sym")]),
        row(&["b", "sym"]).moves(&[("b", "sym")]),
        row(&["b", "dl"])
            .given(&[Link("none", "dl")])
            .moves(&[("b", "dl")]),
        row(&["b", "loop"])
            .given(&[Link("loop", "loop")])
            .moves(&[("b", "loop")]),
        row(&["-T", "a", "ld"]).given(&linked).moves(&[("a", "ld")]),
        row(&["a", "d"])
            .given(&[Link("c", "d/a")])
            .moves(&[("a", "d/a")]),
        row(&["-n", "a", "sym"]),
        row(&["-nT", "a", "sym"]),
        row(&["-v", "a", "ld"])
            .given(&linked)
            .moves(&[("a", "d/a")])
            .prints("renamed 'a' -> 'ld/a'\n"),
        row(&["a", "ld/"]).given(&linked).moves(&[("a", "d/a")]),
        row(&["a", "ld/z"]).given(&linked).moves(&[("a", "d/z")]),
        row(&["a", "b", "ld"])
            .given(&linked)
            .moves(&[("a", "d/a"), ("b", "d/b")]),
        row(&["-t", "ld", "a"])
            .given(&linked)
            .moves(&[("a", "d/a")]),
        row(&["ld", "e"]).given(&linked).moves(&[("ld", "e/ld")]),
        row(&["d", "ld"])
            .given(&linked)
            .fails(&["cannot move 'd' to a subdirectory of itself, 'ld/d'"]),
        row(&["ld/", "z"])
            .given(&linked)
            .fails(&["cannot move 'ld/' to 'z': Not a directory"]),
        row(&["a", "sym/"]).fails(&["cannot stat 'sym/': Not a directory"]),
        row(&["e", "sym"]).fails(&["cannot overwrite non-directory 'sym' with directory 'e'"]),
        row(&["-t", "sym", "b"]).fails(&["target directory 'sym': Not a directory"]),
        row(&["-t", "dl", "b"])
            .given(&[Link("none", "dl")])
            .fails(&["target directory 'dl': No such file or directory"]),
        row(&["-T", "e", "ld"])
            .given(&linked)
            .fails(&["cannot overwrite non-directory 'ld' with directory 'e'"]),
        row(&["d/../a", "z"]).moves(&[("a", "z")]),
    ];
    check_rows("links", rows);
}

/// The tool's own help text.
const OWN_HELP: &str = "\
usage: mv [OPTION]... SOURCE DEST
       mv [OPTION]... SOURCE... DIRECTORY
       mv [OPTION]... -t DIRECTORY SOURCE...
Rename each SOURCE to DEST, or into DIRECTORY, on one filesystem.

  -f, --force                 replace existing files (default)
  -n, --no-clobber            leave existing files alone
  -T, --no-target-directory   take DEST as a name, never as a directory
  -t, --target-directory=DIR  move every SOURCE into DIR
  -v, --verbose               print each move
      --help                  print this text
      --version               print the tool's name
";

/// Promise class: normative compatibility vector for the tool's own answers
/// where it differs from GNU, as the literate file states them. In no refused
/// row does anything move.
#[test]
fn each_divergence_is_as_stated() {
    let mut rows = vec![
        // GNU says `No such file or directory`.
        row(&[".", "nodir/z"]).fails(&["cannot move '.' to 'nodir/z': Device or resource busy"]),
        // GNU warns the second time: `source directory 'd' specified more than once`.
        row(&["d/", "d", "ld"]).given(&[Link("d", "ld")]).fails(&[
            "cannot move 'd/' to a subdirectory of itself, 'ld/d'",
            "cannot move 'd' to a subdirectory of itself, 'ld/d'",
        ]),
        // GNU says `cannot move 'd' to a subdirectory of itself, 'ld/d'`.
        row(&["-t", "ld", "ld", "d"])
            .given(&[Link("d", "ld")])
            .moves(&[("ld", "d/ld")])
            .fails(&["cannot move 'd' to 'ld/d': No such file or directory"]),
        // GNU asks `mv: replace 'b', overriding mode 0444 (r--r--r--)?` first.
        row(&["a", "b"])
            .given(&[Mode("b", 0o444)])
            .at_a_terminal()
            .moves(&[("a", "b")]),
        // GNU makes both moves too, and is then ended by SIGPIPE.
        row(&["-v", "a", "b", "d"])
            .into_a_pipe_without_a_reader()
            .moves(&[("a", "d/a"), ("b", "d/b")])
            .fails(&[]),
        row(&["--version"]).prints("mv (Ken examples)\n"),
        row(&["a", "--help", "b"]).prints(OWN_HELP),
    ];
    // GNU obeys all of these. A refused option is found before anything moves.
    for (option, name) in [
        ("-b", "-b"),
        ("-fi", "-i"),
        ("-u", "-u"),
        ("-S~", "-S"),
        ("-Z", "-Z"),
        ("--backup", "--backup"),
        ("--backup=simple", "--backup"),
        ("--context", "--context"),
        ("--debug", "--debug"),
        ("--exchange", "--exchange"),
        ("--interactive", "--interactive"),
        ("--no-copy", "--no-copy"),
        ("--strip-trailing-slashes", "--strip-trailing-slashes"),
        ("--suffix=~", "--suffix"),
        ("--u", "--update"),
    ] {
        rows.push(row(&["a", "b", option]).fails(&[&format!("unsupported option '{name}'")]));
    }
    check_rows("divergences", rows);
}

/// Runs the tool through `ken run` in `dir`, through a shell that adds this
/// redirection, and returns its exit code and streams.
fn ken_run(dir: &Path, redirection: &str, args: &[&str]) -> (Option<i32>, String, String) {
    let out = tempfile::tempdir_in("/tmp").unwrap();
    let create = |name: &str| File::create(out.path().join(name)).unwrap();
    let started = Instant::now();
    let mut child = Command::new("/bin/sh")
        .args(["-c", &format!("exec \"$@\" {redirection}"), "sh"])
        .arg(env!("CARGO_BIN_EXE_ken"))
        .arg("run")
        .arg(tool())
        .arg("--")
        .args(args)
        .current_dir(dir)
        .env_remove("RUST_MIN_STACK")
        .env_remove("POSIXLY_CORRECT")
        .stdin(Stdio::null())
        .stdout(create("stdout"))
        .stderr(create("stderr"))
        .spawn()
        .expect("spawn ken run");
    let status = loop {
        if let Some(status) = child.try_wait().unwrap() {
            break status;
        }
        if started.elapsed() > RUN {
            let _ = child.kill();
            let _ = child.wait();
            panic!("ken run: exceeded {RUN:?}");
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    eprintln!("ken run: {:?} (watchdog {RUN:?})", started.elapsed());
    let read = |name: &str| std::fs::read_to_string(out.path().join(name)).unwrap();
    (status.code(), read("stdout"), read("stderr"))
}

/// AC-1, through `ken run`. Promise class: normative compatibility vector. The
/// sources around the missing one move.
#[test]
fn ken_run_moves_the_other_sources() {
    let outer = tempfile::tempdir_in("/tmp").unwrap();
    let dir = tempfile::tempdir_in(outer.path()).unwrap();
    let setup = [Dir("d"), Setup::File("a", "A"), Setup::File("b", "B")];
    setup.iter().for_each(|setup| make(dir.path(), setup));
    let expected = after_moves(tree(dir.path()), &[("a", "d/a"), ("b", "d/b")]);
    let ran = ken_run(dir.path(), "", &["-vt", "d", "a", "nofile", "b"]);
    let moved = "renamed 'a' -> 'd/a'\nrenamed 'b' -> 'd/b'\n";
    let missing = "mv: cannot stat 'nofile': No such file or directory\n";
    assert_eq!(ran, (Some(1), moved.into(), missing.into()));
    assert_eq!(tree(dir.path()), expected);
}

/// A divergence. Promise class: normative compatibility vector for the tool's
/// own answer. One folder is on `/tmp`, and one on another filesystem. GNU copies
/// the file and removes the original.
#[test]
fn ken_run_refuses_another_filesystem() {
    let here = tempfile::tempdir_in("/tmp").unwrap();
    let there = tempfile::tempdir_in("/dev/shm").unwrap();
    let device = |dir: &Path| std::fs::metadata(dir).unwrap().dev();
    assert_ne!(device(here.path()), device(there.path()), "one filesystem");
    make(here.path(), &Setup::File("a", "A"));
    let before = tree(here.path());
    let whole = |dir: &Path| dir.join("a").to_str().unwrap().to_owned();
    let (from, to) = (whole(here.path()), whole(there.path()));
    let ran = ken_run(here.path(), "", &["-v", &from, &to]);
    let message = format!("mv: cannot move '{from}' to '{to}': Invalid cross-device link\n");
    assert_eq!(ran, (Some(1), String::new(), message));
    assert_eq!(tree(here.path()), before);
    assert_eq!(tree(there.path()), Tree::new());
}

/// A divergence. Promise class: normative compatibility vector for the tool's
/// own answer. Standard output is closed. GNU moves the file too, but prints
/// `mv: write error: Bad file descriptor` and exits 1.
#[test]
fn ken_run_does_not_see_a_closed_standard_output() {
    let outer = tempfile::tempdir_in("/tmp").unwrap();
    let dir = tempfile::tempdir_in(outer.path()).unwrap();
    make(dir.path(), &Setup::File("a", "A"));
    let expected = after_moves(tree(dir.path()), &[("a", "z")]);
    let ran = ken_run(dir.path(), ">&-", &["-v", "a", "z"]);
    assert_eq!(ran, (Some(0), String::new(), String::new()));
    assert_eq!(tree(dir.path()), expected);
}
