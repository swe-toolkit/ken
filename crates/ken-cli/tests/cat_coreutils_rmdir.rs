//! APP-COREUTILS-RMDIR: `examples/rmdir/rmdir.ken.md`, checked and run.
//!
//! The expected streams, exit codes and removals are what GNU coreutils 9.7
//! `rmdir` gave with `LC_ALL=C` for the same arguments and files, recorded as
//! constants. No test runs an `rmdir` program. `each_divergence_is_as_stated`
//! pins the tool's own answers and says what GNU does.
//!
//! Every row runs in `root`, beside a folder `out`. `root` always holds one more
//! file, `keep`, so that no climb under `-p` gets out of it. A row compares both
//! folders before and after: each name's inode, kind and contents. So every row
//! also says that nothing else was lost.
//!
//! A row test checks the tool once, forks, and runs the checked program in one
//! child for each row, on the real host, with the library function behind
//! `ken run`, as `cat_coreutils_rm.rs` does. The last tests go through `ken run`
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

// A whole `ken run` of this tool took 56 s on a busy shared machine. The
// watchdog leaves room for a shared CI runner.
const RUN: Duration = Duration::from_secs(600);

// One row in a forked child, without the checking.
const ROW: Duration = Duration::from_secs(120);

// The stack `ken run` gives its elaboration and evaluation thread
// (`CLI_ELABORATION_STACK_BYTES` in ken-cli's main.rs). Stated so that these
// rows run on what the command runs on, not on the harness's default.
const STACK: usize = 256 * 1024 * 1024;

const HELP: &str = "Try 'rmdir --help' for more information.\n";

/// Standard output: a file, `/dev/full`, which refuses every write, or a pipe
/// that nobody reads.
#[derive(Clone, Copy, PartialEq)]
enum Output {
    Kept,
    Full,
    Gone,
}

fn tool() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/rmdir/rmdir.ken.md")
}

/// One run, and what it must print, return and remove.
struct Row {
    /// What `root` has besides `keep`, in the notation of `make`.
    setup: Vec<String>,
    args: Vec<String>,
    output: Output,
    /// The value of `POSIXLY_CORRECT`, if it is set.
    posix: Option<&'static str>,
    code: i32,
    stdout: String,
    stderr: String,
    removes: Vec<String>,
}

fn owned(texts: &[&str]) -> Vec<String> {
    texts.iter().map(|text| (*text).to_owned()).collect()
}

/// A row that ends with exit code 0, prints nothing and removes nothing until
/// it is told otherwise.
fn row(setup: &[&str], args: &[&str]) -> Row {
    Row {
        setup: owned(setup),
        args: owned(args),
        output: Kept,
        posix: None,
        code: 0,
        stdout: String::new(),
        stderr: String::new(),
        removes: Vec::new(),
    }
}

impl Row {
    fn into(mut self, output: Output) -> Row {
        self.output = output;
        self
    }

    fn posix(mut self, value: &'static str) -> Row {
        self.posix = Some(value);
        self
    }

    /// These names go, each with everything below it.
    fn removes(mut self, names: &[&str]) -> Row {
        self.removes = owned(names);
        self
    }

    /// The `-v` lines, each given by the name as it is quoted there.
    fn tries(mut self, names: &[&str]) -> Row {
        let line = |name: &&str| format!("rmdir: removing directory, {name}\n");
        self.stdout = names.iter().map(line).collect();
        self
    }

    /// Exit 1, with `rmdir: ` and each of these messages.
    fn fails(mut self, messages: &[&str]) -> Row {
        self.code = 1;
        let line = |text: &&str| format!("rmdir: {text}\n");
        self.stderr = messages.iter().map(line).collect();
        self
    }

    /// Exit 1, with `rmdir: `, this message and GNU's `Try` line.
    fn misused(mut self, message: &str) -> Row {
        self.code = 1;
        self.stderr = format!("rmdir: {message}\n{HELP}");
        self
    }
}

/// Makes one thing in `root`, and the directories it is in: `d/` is a directory,
/// `l>t` a link `l` to `t`, `p|` a FIFO, and any other name a file. `d=555` gives
/// `d` that mode.
fn make(root: &Path, item: &str) {
    let in_folder = |name: &str| {
        let path = root.join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        path
    };
    if let Some(name) = item.strip_suffix('/') {
        std::fs::create_dir_all(root.join(name)).unwrap();
    } else if let Some(name) = item.strip_suffix('|') {
        let made = Command::new("mkfifo").arg(in_folder(name)).status();
        assert!(made.unwrap().success(), "mkfifo");
    } else if let Some((name, target)) = item.split_once('>') {
        symlink(target, in_folder(name)).unwrap();
    } else if let Some((name, mode)) = item.split_once('=') {
        let mode = Permissions::from_mode(u32::from_str_radix(mode, 8).unwrap());
        std::fs::set_permissions(root.join(name), mode).unwrap();
    } else {
        std::fs::write(in_folder(item), item).unwrap();
    }
}

/// A new folder with `root`, which has `setup`, and `out` beside it. The modes
/// are left for later.
fn planted(setup: &[String]) -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir_in("/tmp").unwrap();
    let root = dir.path().join("root");
    make(dir.path(), "out/in/");
    make(dir.path(), "out/keep");
    make(&root, "keep");
    let others = setup.iter().filter(|item| !item.contains('='));
    others.for_each(|item| make(&root, item));
    (dir, root)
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

/// The tree without these names of `root` and everything below them.
fn after_removal(mut tree: Tree, removed: &[String]) -> Tree {
    for name in removed {
        let top = format!("root/{name}");
        let below = |entry: &str| {
            entry
                .strip_prefix(&top)
                .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
        };
        assert!(tree.contains_key(&top), "no {name} to remove");
        tree.retain(|entry, _| !below(entry));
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

/// A pipe that nobody reads.
fn unread_pipe() -> std::io::Result<OwnedFd> {
    let mut ends = [0; 2];
    // SAFETY: the call writes two descriptors to `ends`.
    if unsafe { libc::pipe(ends.as_mut_ptr()) } != 0 {
        return Err(std::io::Error::last_os_error());
    }
    // SAFETY: both descriptors are new and owned by nothing else.
    let [read, write] = ends.map(|end| unsafe { OwnedFd::from_raw_fd(end) });
    drop(read);
    Ok(write)
}

/// Runs `main` of the checked program for `row` in this forked child, whose
/// standard streams and working directory it replaces.
fn run_row(program: Program, row: &Row, root: &Path, out: &Path) -> Result<i32, String> {
    let (env, results) = program;
    let text = |error: std::io::Error| error.to_string();
    let stdin: OwnedFd = File::open("/dev/null").map_err(text)?.into();
    let stdout: OwnedFd = match row.output {
        Kept => File::create(out.join("stdout")).map_err(text)?.into(),
        Full => {
            let full = File::options().write(true).open("/dev/full");
            full.map_err(text)?.into()
        }
        Gone => unread_pipe().map_err(text)?,
    };
    let stderr: OwnedFd = File::create(out.join("stderr")).map_err(text)?.into();
    for (file, stream) in [(&stdin, 0), (&stdout, 1), (&stderr, 2)] {
        // SAFETY: both descriptors are open, and this process is a forked
        // child whose standard streams nothing else uses.
        if unsafe { libc::dup2(file.as_raw_fd(), stream) } != stream {
            return Err(text(std::io::Error::last_os_error()));
        }
    }
    std::env::set_current_dir(root).map_err(text)?;
    let mut environment = vec![(b"LC_ALL".to_vec(), b"C".to_vec())];
    if let Some(value) = row.posix {
        environment.push((b"POSIXLY_CORRECT".to_vec(), value.into()));
    }
    let arguments: Vec<Vec<u8>> = row.args.iter().map(|arg| arg.clone().into()).collect();
    let seen = ken_cli::run_elaborated_program_effect_observation(
        env,
        results,
        &arguments,
        &environment,
        root.as_os_str().as_bytes(),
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

/// Enough of a long argument to know the row by.
fn shown(args: &[String]) -> Vec<String> {
    let short = |arg: &String| match arg.len() {
        0..=60 => arg.clone(),
        length => format!(
            "{}... of {length}",
            arg.chars().take(12).collect::<String>()
        ),
    };
    args.iter().map(short).collect()
}

fn differing_rows(name: &str, rows: &[Row]) -> Vec<String> {
    let started = Instant::now();
    let program = checked_tool();
    eprintln!("{name}: checked: {:?}", started.elapsed());
    let mut failures = Vec::new();
    let mut longest = Duration::ZERO;
    for row in rows {
        let (dir, root) = planted(&row.setup);
        let out = tempfile::tempdir_in("/tmp").unwrap();
        let expected_tree = after_removal(tree(dir.path()), &row.removes);
        let modes = row.setup.iter().filter(|item| item.contains('='));
        modes.for_each(|item| make(&root, item));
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
                run_row(program, row, &root, out.path())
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
        let about = format!("{:?} {:?}", shown(&row.setup), shown(&row.args));
        if ended != Some(0) || !read("error").is_empty() {
            failures.push(format!("{about}: {ended:?}: {}", read("error")));
            continue;
        }
        let expected = (row.code.to_string(), row.stdout.clone(), row.stderr.clone());
        let seen = (read("code"), read("stdout"), read("stderr"));
        if seen != expected {
            failures.push(format!(
                "{about}\n  gave     {seen:?}\n  expected {expected:?}"
            ));
        }
        if seen_tree != expected_tree {
            let differences = differences(&seen_tree, &expected_tree);
            failures.push(format!("{about}\n  {differences}"));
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

/// AC-1. Promise class: normative compatibility vector (GNU's messages, exit
/// codes and what is left).
#[test]
fn operands_match_gnu() {
    check_rows(
        "operands",
        vec![
            row(&["a/"], &["a"]).removes(&["a"]),
            row(&["a/", "b/"], &["a", "b"]).removes(&["a", "b"]),
            row(&["a/b/"], &["-v", "a"])
                .tries(&["'a'"])
                .fails(&["failed to remove 'a': Directory not empty"]),
            row(&["a/b/", "c/"], &["-v", "a", "c"])
                .tries(&["'a'", "'c'"])
                .removes(&["c"])
                .fails(&["failed to remove 'a': Directory not empty"]),
            row(&["f"], &["f"]).fails(&["failed to remove 'f': Not a directory"]),
            row(&["f"], &["-v", "f/x"])
                .tries(&["'f/x'"])
                .fails(&["failed to remove 'f/x': Not a directory"]),
            row(&[], &["nope"]).fails(&["failed to remove 'nope': No such file or directory"]),
            row(&[], &[""]).fails(&["failed to remove '': No such file or directory"]),
            row(&[], &["-pv", ""])
                .tries(&["''"])
                .fails(&["failed to remove '': No such file or directory"]),
            row(&["a/"], &["a", "a"])
                .removes(&["a"])
                .fails(&["failed to remove 'a': No such file or directory"]),
            row(&["a/"], &["a/nope/x"])
                .fails(&["failed to remove 'a/nope/x': No such file or directory"]),
            row(&["f"], &["f/x/y"]).fails(&["failed to remove 'f/x/y': Not a directory"]),
            row(&["p|"], &["p"]).fails(&["failed to remove 'p': Not a directory"]),
            row(&["a/"], &["./a"]).removes(&["a"]),
            row(&["a/"], &["a/"]).removes(&["a"]),
            row(&["a/"], &["a//"]).removes(&["a"]),
            row(&["a/b/"], &["a/b"]).removes(&["a/b"]),
            row(&["a/b/"], &["a//b/"]).removes(&["a/b"]),
            row(&["a/"], &["-", "a"])
                .removes(&["a"])
                .fails(&["failed to remove '-': No such file or directory"]),
            row(&["a/x"], &["a"]).fails(&["failed to remove 'a': Directory not empty"]),
            row(&["a/"], &["", "a"])
                .removes(&["a"])
                .fails(&["failed to remove '': No such file or directory"]),
        ],
    );
}

/// AC-1. Promise class: normative compatibility vector (which parents GNU tries
/// under `-p`, by which names, and where it stops). A link that is a parent has the
/// words for an operand.
#[test]
fn parents_match_gnu() {
    check_rows(
        "parents",
        vec![
            row(&["a/b/c/"], &["-p", "a/b/c"]).removes(&["a"]),
            row(&["a/b/c/", "a/x/"], &["-p", "a/b/c"])
                .removes(&["a/b"])
                .fails(&["failed to remove directory 'a': Directory not empty"]),
            row(&["a/b/c/"], &["-pv", "a/b/c"])
                .tries(&["'a/b/c'", "'a/b'", "'a'"])
                .removes(&["a"]),
            row(&["a/b/c/"], &["-pv", "a//b/c///"])
                .tries(&["'a//b/c///'", "'a//b'", "'a'"])
                .removes(&["a"]),
            row(&["a/b/"], &["-pv", "./a/b"])
                .tries(&["'./a/b'", "'./a'", "'.'"])
                .removes(&["a"])
                .fails(&["failed to remove directory '.': Invalid argument"]),
            row(&["a/b/"], &["-p", "-v", "a/./b"])
                .tries(&["'a/./b'", "'a/.'"])
                .removes(&["a/b"])
                .fails(&["failed to remove directory 'a/.': Invalid argument"]),
            row(&["a/b/"], &["-p", "a/b/nope"])
                .fails(&["failed to remove 'a/b/nope': No such file or directory"]),
            row(&["a/b/"], &["-vvpp", "a/b"])
                .tries(&["'a/b'", "'a'"])
                .removes(&["a"]),
            row(&["a/"], &["-vvpp", "a"])
                .tries(&["'a'"])
                .removes(&["a"]),
            row(&["a/"], &["-p", "a/"]).removes(&["a"]),
            row(&["a/"], &["-pv", ".//a"])
                .tries(&["'.//a'", "'.'"])
                .removes(&["a"])
                .fails(&["failed to remove directory '.': Invalid argument"]),
            row(&["a/b/"], &["-pv", "a/.//b"])
                .tries(&["'a/.//b'", "'a/.'"])
                .removes(&["a/b"])
                .fails(&["failed to remove directory 'a/.': Invalid argument"]),
            row(&["a/b/"], &["-pv", "a///b"])
                .tries(&["'a///b'", "'a'"])
                .removes(&["a"]),
            row(&["a/b/"], &["-pv", "a/b/."])
                .tries(&["'a/b/.'"])
                .fails(&["failed to remove 'a/b/.': Invalid argument"]),
            row(&["a/b/"], &["-pv", "a/b/.."])
                .tries(&["'a/b/..'"])
                .fails(&["failed to remove 'a/b/..': Directory not empty"]),
            row(&["a/b/c/"], &["-p", "a/b/c", "a"])
                .removes(&["a"])
                .fails(&["failed to remove 'a': No such file or directory"]),
            row(&["a/b/", "a/c/", "e/"], &["-pv", "a/b", "a/c", "e"])
                .tries(&["'a/b'", "'a'", "'a/c'", "'a'", "'e'"])
                .removes(&["a", "e"])
                .fails(&["failed to remove directory 'a': Directory not empty"]),
            row(&["a/b/c/", "a/f"], &["-pv", "a/b/c"])
                .tries(&["'a/b/c'", "'a/b'", "'a'"])
                .removes(&["a/b"])
                .fails(&["failed to remove directory 'a': Directory not empty"]),
            row(&["a/b/c/d/e/"], &["-p", "a/b/c/d/e"]).removes(&["a"]),
            row(&["a/b/", "l>a"], &["-pv", "l/b"])
                .tries(&["'l/b'", "'l'"])
                .removes(&["a/b"])
                .fails(&["failed to remove 'l': Not a directory"]),
            row(&["a/b/c/", "l>a"], &["-pv", "l/b/c"])
                .tries(&["'l/b/c'", "'l/b'", "'l'"])
                .removes(&["a/b"])
                .fails(&["failed to remove 'l': Not a directory"]),
            row(&["a/b/", "l>a"], &["-pv", "l/./b"])
                .tries(&["'l/./b'", "'l/.'"])
                .removes(&["a/b"])
                .fails(&["failed to remove directory 'l/.': Invalid argument"]),
            row(&["a/b/.c/..d/e./"], &["-pv", "a/b/.c/..d/e."])
                .tries(&[
                    "'a/b/.c/..d/e.'",
                    "'a/b/.c/..d'",
                    "'a/b/.c'",
                    "'a/b'",
                    "'a'",
                ])
                .removes(&["a"]),
            row(&["a/b/c/", "a/b/f", "c/"], &["-pv", "a/b/c", "c"])
                .tries(&["'a/b/c'", "'a/b'", "'c'"])
                .removes(&["a/b/c", "c"])
                .fails(&["failed to remove directory 'a/b': Directory not empty"]),
        ],
    );
}

/// AC-1. Promise class: normative compatibility vector. GNU removes nothing by a
/// name that ends in `.` or `..`. The host refuses `a/.` too, but for another reason
/// than GNU gives for `nope/.` and `f/.`. The name `x` is there because the tool asks
/// for it.
#[test]
fn dot_operands_match_gnu() {
    check_rows(
        "dots",
        vec![
            row(&["a/"], &["a/."]).fails(&["failed to remove 'a/.': Invalid argument"]),
            row(&["a/"], &["a/.."]).fails(&["failed to remove 'a/..': Directory not empty"]),
            row(&["a/"], &["."]).fails(&["failed to remove '.': Invalid argument"]),
            row(&[], &[".."]).fails(&["failed to remove '..': Directory not empty"]),
            row(&[], &["../"]).fails(&["failed to remove '../': Directory not empty"]),
            row(&[], &["./"]).fails(&["failed to remove './': Invalid argument"]),
            row(&[], &["./."]).fails(&["failed to remove './.': Invalid argument"]),
            row(&[], &["./.."]).fails(&["failed to remove './..': Directory not empty"]),
            row(&["a/"], &["a/./"]).fails(&["failed to remove 'a/./': Invalid argument"]),
            row(&["a/"], &["a//."]).fails(&["failed to remove 'a//.': Invalid argument"]),
            row(&["a/"], &["a/../"]).fails(&["failed to remove 'a/../': Directory not empty"]),
            row(&["a/"], &["a/.//.."]).fails(&["failed to remove 'a/.//..': Directory not empty"]),
            row(&["a/x"], &["a/."]).fails(&["failed to remove 'a/.': Invalid argument"]),
            row(&["a/x"], &["a/.."]).fails(&["failed to remove 'a/..': Directory not empty"]),
            row(&["a/"], &["nope/."])
                .fails(&["failed to remove 'nope/.': No such file or directory"]),
            row(&["a/"], &["nope/.."])
                .fails(&["failed to remove 'nope/..': No such file or directory"]),
            row(&["a/"], &["a/nope/."])
                .fails(&["failed to remove 'a/nope/.': No such file or directory"]),
            row(&["f"], &["f/."]).fails(&["failed to remove 'f/.': Not a directory"]),
            row(&["f"], &["f/.."]).fails(&["failed to remove 'f/..': Not a directory"]),
            row(&["p|"], &["p/."]).fails(&["failed to remove 'p/.': Not a directory"]),
            row(&["a/", "l>a"], &["l/."]).fails(&["failed to remove 'l/.': Invalid argument"]),
            row(&["a/", "l>a"], &["l/.."]).fails(&["failed to remove 'l/..': Directory not empty"]),
            row(&["dl>none"], &["dl/."])
                .fails(&["failed to remove 'dl/.': No such file or directory"]),
            row(&["dl>none"], &["dl/.."])
                .fails(&["failed to remove 'dl/..': No such file or directory"]),
            row(&["f", "lf>f"], &["lf/."]).fails(&["failed to remove 'lf/.': Not a directory"]),
            row(&["a/"], &["a/..", "a"])
                .removes(&["a"])
                .fails(&["failed to remove 'a/..': Directory not empty"]),
            row(&[".a/", "a./", "..a/", ".../"], &[".a", "a.", "..a", "..."])
                .removes(&["...", "..a", ".a", "a."]),
            row(&["x/"], &["x/."]).fails(&["failed to remove 'x/.': Invalid argument"]),
            row(&["x>none"], &["."]).fails(&["failed to remove '.': Invalid argument"]),
            row(&["a/", "a/x>none"], &["a/."]).fails(&["failed to remove 'a/.': Invalid argument"]),
        ],
    );
}

/// AC-1. Promise class: normative compatibility vector. A link is never removed. A
/// link before the last name is followed.
#[test]
fn links_match_gnu() {
    check_rows(
        "links",
        vec![
            row(&["a/", "l>a"], &["l"]).fails(&["failed to remove 'l': Not a directory"]),
            row(&["a/", "l>a"], &["l/"])
                .fails(&["failed to remove 'l/': Symbolic link not followed"]),
            row(&["a/", "l>a"], &["-v", "l/"])
                .tries(&["'l/'"])
                .fails(&["failed to remove 'l/': Symbolic link not followed"]),
            row(&["a/", "l>a"], &["l//"])
                .fails(&["failed to remove 'l//': Symbolic link not followed"]),
            row(&["a/", "l>a", "ll>l"], &["ll/"])
                .fails(&["failed to remove 'll/': Symbolic link not followed"]),
            row(&["dl>none"], &["dl"]).fails(&["failed to remove 'dl': Not a directory"]),
            row(&["dl>none"], &["dl/"])
                .fails(&["failed to remove 'dl/': Symbolic link not followed"]),
            row(&["loop>loop"], &["loop"]).fails(&["failed to remove 'loop': Not a directory"]),
            row(&["loop>loop"], &["loop/"])
                .fails(&["failed to remove 'loop/': Symbolic link not followed"]),
            row(&["f", "lf>f"], &["lf"]).fails(&["failed to remove 'lf': Not a directory"]),
            row(&["f", "lf>f"], &["lf/"]).fails(&["failed to remove 'lf/': Not a directory"]),
            row(&["f"], &["f/"]).fails(&["failed to remove 'f/': Not a directory"]),
            row(&["p|"], &["p/"]).fails(&["failed to remove 'p/': Not a directory"]),
            row(&["p|", "lp>p"], &["lp/"]).fails(&["failed to remove 'lp/': Not a directory"]),
            row(&[], &["nope/"]).fails(&["failed to remove 'nope/': No such file or directory"]),
            row(&["a/b/", "l>a"], &["l/b"]).removes(&["a/b"]),
            row(&["a/b/", "l>a"], &["l/b/"]).removes(&["a/b"]),
            row(&["a/b/", "l>a", "ll>l"], &["ll/b"]).removes(&["a/b"]),
            row(&["a/b/", "a/l>../a"], &["a/l/b"]).removes(&["a/b"]),
            row(&["loop>loop"], &["loop/x"])
                .fails(&["failed to remove 'loop/x': Too many levels of symbolic links"]),
            row(&["dl>none"], &["dl/x"])
                .fails(&["failed to remove 'dl/x': No such file or directory"]),
            row(&["a/", "l>a"], &["-p", "l/"])
                .fails(&["failed to remove 'l/': Symbolic link not followed"]),
            row(&["lo>../out"], &["lo/"])
                .fails(&["failed to remove 'lo/': Symbolic link not followed"]),
            row(&["lk>../out/keep"], &["lk/"]).fails(&["failed to remove 'lk/': Not a directory"]),
            row(&["a/b/"], &["a/../a/b"]).removes(&["a/b"]),
            row(&["a/b/"], &["../root/a/b"]).removes(&["a/b"]),
            row(&["a/b/", "lo>../out"], &["-p", "lo/../root/a/b"])
                .removes(&["a/b", "a"])
                .fails(&["failed to remove directory 'lo/../root': Directory not empty"]),
            row(
                &["a/", "lo>../out"],
                &["a/../.", "a/../a/..", "lo/.", "lo/.."],
            )
            .fails(&[
                "failed to remove 'a/../.': Invalid argument",
                "failed to remove 'a/../a/..': Directory not empty",
                "failed to remove 'lo/.': Invalid argument",
                "failed to remove 'lo/..': Directory not empty",
            ]),
            row(&["a/b/x", "l>a/b"], &["l", "l/"]).fails(&[
                "failed to remove 'l': Not a directory",
                "failed to remove 'l/': Symbolic link not followed",
            ]),
        ],
    );
}

/// AC-1. Promise class: normative compatibility vector (what GNU says where a
/// directory may not be searched, read or changed).
#[test]
fn closed_directories_match_gnu() {
    check_rows(
        "modes",
        vec![
            row(&["p/q/", "p=555"], &["p/q"]).fails(&["failed to remove 'p/q': Permission denied"]),
            row(&["p/q/", "p=000"], &["-p", "p/q"])
                .fails(&["failed to remove 'p/q': Permission denied"]),
            row(
                &["a/b/", "a=000"],
                &["a/.", "a/..", "a/b/.", "a/b/..", "a/b", "a"],
            )
            .fails(&[
                "failed to remove 'a/.': Permission denied",
                "failed to remove 'a/..': Permission denied",
                "failed to remove 'a/b/.': Permission denied",
                "failed to remove 'a/b/..': Permission denied",
                "failed to remove 'a/b': Permission denied",
                "failed to remove 'a': Directory not empty",
            ]),
            row(
                &["a/b/", "a=444"],
                &["a/.", "a/..", "a/b/.", "a/b/..", "a/b", "a"],
            )
            .fails(&[
                "failed to remove 'a/.': Permission denied",
                "failed to remove 'a/..': Permission denied",
                "failed to remove 'a/b/.': Permission denied",
                "failed to remove 'a/b/..': Permission denied",
                "failed to remove 'a/b': Permission denied",
                "failed to remove 'a': Directory not empty",
            ]),
            row(
                &["a/b/", "a=111"],
                &["a/.", "a/..", "a/b/.", "a/b/..", "a/b", "a"],
            )
            .fails(&[
                "failed to remove 'a/.': Invalid argument",
                "failed to remove 'a/..': Directory not empty",
                "failed to remove 'a/b/.': Invalid argument",
                "failed to remove 'a/b/..': Directory not empty",
                "failed to remove 'a/b': Permission denied",
                "failed to remove 'a': Directory not empty",
            ]),
            row(
                &["a/b/", "a=555"],
                &["a/.", "a/..", "a/b/.", "a/b/..", "a/b", "a"],
            )
            .fails(&[
                "failed to remove 'a/.': Invalid argument",
                "failed to remove 'a/..': Directory not empty",
                "failed to remove 'a/b/.': Invalid argument",
                "failed to remove 'a/b/..': Directory not empty",
                "failed to remove 'a/b': Permission denied",
                "failed to remove 'a': Directory not empty",
            ]),
            row(&["a/", "l>a", "a=000"], &["l/", "l/.", "l/..", "a"])
                .removes(&["a"])
                .fails(&[
                    "failed to remove 'l/': Symbolic link not followed",
                    "failed to remove 'l/.': Permission denied",
                    "failed to remove 'l/..': Permission denied",
                ]),
            row(&["a/", "l>a", "a=444"], &["l/", "l/.", "l/..", "a"])
                .removes(&["a"])
                .fails(&[
                    "failed to remove 'l/': Symbolic link not followed",
                    "failed to remove 'l/.': Permission denied",
                    "failed to remove 'l/..': Permission denied",
                ]),
            row(&["a/", "l>a", "a=111"], &["l/", "l/.", "l/..", "a"])
                .removes(&["a"])
                .fails(&[
                    "failed to remove 'l/': Symbolic link not followed",
                    "failed to remove 'l/.': Invalid argument",
                    "failed to remove 'l/..': Directory not empty",
                ]),
            row(&["a/b/", "l>a/b", "a=000"], &["l/", "l/."]).fails(&[
                "failed to remove 'l/': Symbolic link not followed",
                "failed to remove 'l/.': Permission denied",
            ]),
            row(&["a/b/", "a/l>b", "a=555"], &["a/l/", "a/l"]).fails(&[
                "failed to remove 'a/l/': Permission denied",
                "failed to remove 'a/l': Permission denied",
            ]),
            row(
                &["a/b/", "a/f", "a=555"],
                &["a/f/", "a/f", "a/b/", "a/nope", "a/nope/"],
            )
            .fails(&[
                "failed to remove 'a/f/': Permission denied",
                "failed to remove 'a/f': Permission denied",
                "failed to remove 'a/b/': Permission denied",
                "failed to remove 'a/nope': No such file or directory",
                "failed to remove 'a/nope/': No such file or directory",
            ]),
            row(
                &["a/b/", "a/f", "a/l>b", "a=000"],
                &["a/f/", "a/l/", "a/b/", "a/nope/"],
            )
            .fails(&[
                "failed to remove 'a/f/': Permission denied",
                "failed to remove 'a/l/': Permission denied",
                "failed to remove 'a/b/': Permission denied",
                "failed to remove 'a/nope/': Permission denied",
            ]),
            row(&["a/b/c/", "a=555"], &["-pv", "a/b/c"])
                .tries(&["'a/b/c'", "'a/b'"])
                .removes(&["a/b/c"])
                .fails(&["failed to remove directory 'a/b': Permission denied"]),
            row(&["a/b/", "a/b=000"], &["-p", "a/b"]).removes(&["a"]),
            row(&["a/b/c/", "a/b=300"], &["-p", "a/b/c"]).removes(&["a"]),
            row(&["a/b/c/", "a=300"], &["-p", "a/b/c"]).removes(&["a"]),
        ],
    );
}

/// AC-1. Promise class: normative compatibility vector, `POSIXLY_CORRECT`
/// included.
#[test]
fn options_match_gnu() {
    check_rows(
        "options",
        vec![
            row(&[], &[]).misused("missing operand"),
            row(&[], &["-v"]).misused("missing operand"),
            row(&["a/"], &["-v", "--"]).misused("missing operand"),
            row(&["a/"], &["-x", "a"]).misused("invalid option -- 'x'"),
            row(&["a/"], &["a", "-v"]).tries(&["'a'"]).removes(&["a"]),
            row(&["a/b/"], &["-v", "a/b"])
                .tries(&["'a/b'"])
                .removes(&["a/b"]),
            row(&["a/"], &["a", "-pvx"]).misused("invalid option -- 'x'"),
            row(&["a/"], &["a", "-vZp"]).misused("invalid option -- 'Z'"),
            row(&["a/"], &["a", "-m"]).misused("invalid option -- 'm'"),
            row(&["a/"], &["-h"]).misused("invalid option -- 'h'"),
            row(&["a/"], &["a", "-x", "-y"]).misused("invalid option -- 'x'"),
            row(&["a/"], &["a", "--zz"]).misused("unrecognized option '--zz'"),
            row(&["a/"], &["--zz", "a", "-x"]).misused("unrecognized option '--zz'"),
            row(&["a/b/"], &["a/b", "--parents"]).removes(&["a"]),
            row(&["a/b/"], &["--path", "a/b"]).removes(&["a"]),
            // It fits two names, but both of one option.
            row(&["a/b/"], &["--p", "a/b"]).removes(&["a"]),
            row(&["a/"], &["--verb", "a"])
                .tries(&["'a'"])
                .removes(&["a"]),
            row(&["a/"], &["a", "--pa=1"]).misused("option '--path' doesn't allow an argument"),
            row(&["a/"], &["a", "--par="]).misused("option '--parents' doesn't allow an argument"),
            row(&["a/"], &["a", "--v"])
                .misused("option '--v' is ambiguous; possibilities: '--verbose' '--version'"),
            row(&["a/"], &["a", "--="]).misused(
                "option '--=' is ambiguous; possibilities: '--ignore-fail-on-non-empty' \
                 '--path' '--parents' '--verbose' '--help' '--version'",
            ),
            row(&["-v/"], &["--", "-v"]).removes(&["-v"]),
            row(&["a/", "--/"], &["--", "--", "a"]).removes(&["--", "a"]),
            row(&["a/"], &["a", "--", "-v"])
                .removes(&["a"])
                .fails(&["failed to remove '-v': No such file or directory"]),
            row(&["a/b/"], &["a/b", "-p"]).removes(&["a"]),
            row(&["a/", "-/"], &["-", "a"]).removes(&["-", "a"]),
            row(&["a/"], &["a", "-9"]).misused("invalid option -- '9'"),
            row(&["a/"], &["-v", "a", "--", "a"])
                .tries(&["'a'", "'a'"])
                .removes(&["a"])
                .fails(&["failed to remove 'a': No such file or directory"]),
            row(&["a/", "b/", "-v/"], &["a", "-v"])
                .posix("")
                .removes(&["-v", "a"]),
            row(&["a/", "b/", "-v/"], &["-v", "a"])
                .posix("")
                .tries(&["'a'"])
                .removes(&["a"]),
            row(&["a/", "b/", "-v/"], &["a", "--", "b"])
                .posix("")
                .removes(&["a", "b"])
                .fails(&["failed to remove '--': No such file or directory"]),
            row(&["a/", "b/", "-v/"], &["-v", "a", "-x", "b"])
                .posix("")
                .tries(&["'a'", "'-x'", "'b'"])
                .removes(&["a", "b"])
                .fails(&["failed to remove '-x': No such file or directory"]),
            row(&["a/", "b/", "-v/"], &["--", "a", "-p"])
                .posix("")
                .removes(&["a"])
                .fails(&["failed to remove '-p': No such file or directory"]),
            row(&["a/", "b/", "-v/"], &["-x", "a"])
                .posix("")
                .misused("invalid option -- 'x'"),
            row(&["a/", "b/", "-v/"], &["a", "-v"])
                .posix("1")
                .removes(&["-v", "a"]),
            row(&["a/", "b/", "-v/"], &["-v", "a"])
                .posix("1")
                .tries(&["'a'"])
                .removes(&["a"]),
            row(&["a/", "b/", "-v/"], &["a", "--", "b"])
                .posix("1")
                .removes(&["a", "b"])
                .fails(&["failed to remove '--': No such file or directory"]),
            row(&["a/", "b/", "-v/"], &["-v", "a", "-x", "b"])
                .posix("1")
                .tries(&["'a'", "'-x'", "'b'"])
                .removes(&["a", "b"])
                .fails(&["failed to remove '-x': No such file or directory"]),
            row(&["a/", "b/", "-v/"], &["--", "a", "-p"])
                .posix("1")
                .removes(&["a"])
                .fails(&["failed to remove '-p': No such file or directory"]),
            row(&["a/", "b/", "-v/"], &["-x", "a"])
                .posix("1")
                .misused("invalid option -- 'x'"),
        ],
    );
}

/// AC-1. Promise class: normative compatibility vector. Both kinds of line quote a
/// name for the shell.
#[test]
fn quoted_names_match_gnu() {
    check_rows(
        "quoting",
        vec![
            row(&["a b/", "c\nd/"], &["-v", "a b", "c\nd"])
                .tries(&["'a b'", "'c'$'\\n''d'"])
                .removes(&["a b", "c\nd"]),
            row(&["it's/"], &["-v", "it's", "n'o"])
                .tries(&["\"it's\"", "\"n'o\""])
                .removes(&["it's"])
                .fails(&["failed to remove \"n'o\": No such file or directory"]),
            row(&["it's/b/", "it's/f"], &["-pv", "it's/b"])
                .tries(&["\"it's/b\"", "\"it's\""])
                .removes(&["it's/b"])
                .fails(&["failed to remove directory \"it's\": Directory not empty"]),
            row(
                &[],
                &[
                    "-v", "c\nd", "e\\f", "g*", "'", "\u{7f}", "\t", "a\"b", "é", "it's*", "$x",
                    "a:b", "-",
                ],
            )
            .tries(&[
                "'c'$'\\n''d'",
                "'e\\f'",
                "'g*'",
                "\"'\"",
                "''$'\\177'",
                "''$'\\t'",
                "'a\"b'",
                "''$'\\303\\251'",
                "'it'\\''s*'",
                "'$x'",
                "'a:b'",
                "'-'",
            ])
            .fails(&[
                "failed to remove 'c'$'\\n''d': No such file or directory",
                "failed to remove 'e\\f': No such file or directory",
                "failed to remove 'g*': No such file or directory",
                "failed to remove \"'\": No such file or directory",
                "failed to remove ''$'\\177': No such file or directory",
                "failed to remove ''$'\\t': No such file or directory",
                "failed to remove 'a\"b': No such file or directory",
                "failed to remove ''$'\\303\\251': No such file or directory",
                "failed to remove 'it'\\''s*': No such file or directory",
                "failed to remove '$x': No such file or directory",
                "failed to remove 'a:b': No such file or directory",
                "failed to remove '-': No such file or directory",
            ]),
        ],
    );
}

/// AC-1. Promise class: normative compatibility vector. GNU removes everything it can,
/// and knows why a write failed only if no message followed the last lost line.
#[test]
fn a_lost_line_is_reported_as_gnu_does() {
    check_rows(
        "lost lines",
        vec![
            row(&["a/", "b/", "c/d/", "e/f/", "e/g"], &["-v", "a"])
                .into(Full)
                .removes(&["a"])
                .fails(&["write error: No space left on device"]),
            row(&["a/", "b/", "c/d/", "e/f/", "e/g"], &["-v", "a", "b"])
                .into(Full)
                .removes(&["a", "b"])
                .fails(&["write error: No space left on device"]),
            row(&["a/", "b/", "c/d/", "e/f/", "e/g"], &["-v", "no"])
                .into(Full)
                .fails(&[
                    "failed to remove 'no': No such file or directory",
                    "write error",
                ]),
            row(&["a/", "b/", "c/d/", "e/f/", "e/g"], &["-v", "no", "a"])
                .into(Full)
                .removes(&["a"])
                .fails(&[
                    "failed to remove 'no': No such file or directory",
                    "write error: No space left on device",
                ]),
            row(&["a/", "b/", "c/d/", "e/f/", "e/g"], &["-v", "a", "no"])
                .into(Full)
                .removes(&["a"])
                .fails(&[
                    "failed to remove 'no': No such file or directory",
                    "write error",
                ]),
            row(
                &["a/", "b/", "c/d/", "e/f/", "e/g"],
                &["-v", "a", "no", "b"],
            )
            .into(Full)
            .removes(&["a", "b"])
            .fails(&[
                "failed to remove 'no': No such file or directory",
                "write error: No space left on device",
            ]),
            row(&["a/", "b/", "c/d/", "e/f/", "e/g"], &["-pv", "c/d"])
                .into(Full)
                .removes(&["c"])
                .fails(&["write error: No space left on device"]),
            row(&["a/", "b/", "c/d/", "e/f/", "e/g"], &["-pv", "e/f"])
                .into(Full)
                .removes(&["e/f"])
                .fails(&[
                    "failed to remove directory 'e': Directory not empty",
                    "write error",
                ]),
            row(&["a/", "b/", "c/d/", "e/f/", "e/g"], &["-pv", "e/f", "a"])
                .into(Full)
                .removes(&["a", "e/f"])
                .fails(&[
                    "failed to remove directory 'e': Directory not empty",
                    "write error: No space left on device",
                ]),
            row(&["a/", "b/", "c/d/", "e/f/", "e/g"], &["a"])
                .into(Full)
                .removes(&["a"]),
            row(&["a/", "b/", "c/d/", "e/f/", "e/g"], &["no"])
                .into(Full)
                .fails(&["failed to remove 'no': No such file or directory"]),
            row(&["a/", "b/", "c/d/", "e/f/", "e/g"], &["-v"])
                .into(Full)
                .misused("missing operand"),
            row(&["a/", "b/", "c/d/", "e/f/", "e/g"], &["a", "-x"])
                .into(Full)
                .misused("invalid option -- 'x'"),
        ],
    );
}

/// AC-1. Promise class: normative compatibility vector. Linux takes a name of up
/// to 255 octets and a path of up to 4095. A longer path is refused although it
/// names an empty directory.
#[test]
fn long_operands_match_gnu() {
    let (longest, too_long) = ("n".repeat(255), "n".repeat(256));
    let dots = "./".repeat(2047);
    let too_long_at = |path: &str| format!("failed to remove '{path}': File name too long");
    let mut rows = vec![
        row(&[&format!("{longest}/")], &[&longest]).removes(&[&longest]),
        row(&["a/"], &[&format!("nope/{too_long}")]).fails(&[&format!(
            "failed to remove 'nope/{too_long}': No such file or directory"
        )]),
        row(&["a/"], &[&format!("{dots}a")]).removes(&["a"]),
        row(&["a/"], &["-p", &format!("{dots}a")])
            .removes(&["a"])
            .fails(&[&format!(
                "failed to remove directory '{}': Invalid argument",
                dots.trim_end_matches('/')
            )]),
        row(&["a/"], &[&format!("{dots}.")])
            .fails(&[&format!("failed to remove '{dots}.': Invalid argument")]),
    ];
    for path in [
        too_long.clone(),
        format!("a/{too_long}"),
        format!("{too_long}/."),
        format!("{too_long}/.."),
        format!("{dots}/a"),
    ] {
        rows.push(row(&["a/"], &[&path]).fails(&[&too_long_at(&path)]));
    }
    check_rows("long operands", rows);
}

const HELP_TEXT: &str = "usage: rmdir [OPTION]... DIRECTORY...
Remove each DIRECTORY, if it is empty.

  -p, --path, --parents  remove the parents that the operand names too
  -v, --verbose          name each directory before the attempt
      --help             print this text
      --version          print the tool's name
";

/// The accepted divergences. Promise class: normative compatibility vector for
/// the tool's own answers. The comments say what GNU does.
#[test]
fn each_divergence_is_as_stated() {
    let no = "failed to remove 'no': No such file or directory";
    let mut rows = vec![
        // GNU is ended by SIGPIPE at its next message, or at the end, and keeps
        // `b` in the first row.
        row(&["a/", "b/"], &["-v", "a", "no", "b"])
            .into(Gone)
            .removes(&["a", "b"])
            .fails(&[no]),
        Row {
            code: 1,
            ..row(&["a/", "b/"], &["-v", "a", "b"])
                .into(Gone)
                .removes(&["a", "b"])
        },
        // GNU has texts of its own.
        Row {
            stdout: HELP_TEXT.into(),
            ..row(&["a/"], &["a", "--help", "-x"])
        },
        Row {
            stdout: "rmdir (Ken examples)\n".into(),
            ..row(&["a/"], &["--vers", "a"])
        },
    ];
    // GNU obeys these.
    let refused = "unsupported option '--ignore-fail-on-non-empty'";
    for option in ["--ignore-fail-on-non-empty", "--ignore"] {
        rows.push(row(&["a/"], &["a", option]).fails(&[refused]));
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

/// AC-1, through `ken run`, with both streams in one file. Promise class:
/// normative compatibility vector. GNU names a directory before it tries it.
#[test]
fn ken_run_names_a_directory_before_the_attempt() {
    let (dir, root) = planted(&owned(&["a/", "b/x", "c/"]));
    let expected = after_removal(tree(dir.path()), &owned(&["a", "c"]));
    let ran = ken_run(&root, "2>&1", &["-v", "a", "b", "c"]);
    let lines = "rmdir: removing directory, 'a'\n\
                 rmdir: removing directory, 'b'\n\
                 rmdir: failed to remove 'b': Directory not empty\n\
                 rmdir: removing directory, 'c'\n";
    assert_eq!(ran, (Some(1), lines.into(), String::new()));
    assert_eq!(tree(dir.path()), expected);
}

/// A divergence. Promise class: normative compatibility vector for the tool's
/// own answer. Standard output is closed. GNU removes the directory too, but
/// prints `rmdir: write error: Bad file descriptor` and exits 1.
#[test]
fn ken_run_does_not_see_a_closed_standard_output() {
    let (dir, root) = planted(&owned(&["a/"]));
    let expected = after_removal(tree(dir.path()), &owned(&["a"]));
    let ran = ken_run(&root, ">&-", &["-v", "a"]);
    assert_eq!(ran, (Some(0), String::new(), String::new()));
    assert_eq!(tree(dir.path()), expected);
}
