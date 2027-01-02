//! APP-COREUTILS-CSPLIT: `examples/csplit/csplit.ken.md`, checked and run.
//!
//! The expected files, streams and exit codes are what GNU coreutils 9.7
//! `csplit` gave with `LC_ALL=C` for the same arguments and input, recorded as
//! constants. No test runs a `csplit` program. `each_divergence_is_as_stated`
//! pins the tool's own answers and says what GNU does.
//!
//! Every row compares the whole folder afterwards. So a row that names no file
//! also says that none was left behind.
//!
//! Most of the time of a `ken run` of this tool goes to checking the proofs of
//! the packages it imports. So a row test here checks the tool once, forks, and
//! runs the checked program in one child for each row, on the real host, with
//! the library function behind `ken run`. The last tests go through `ken run`
//! itself.
#![cfg(target_os = "linux")]

use std::collections::BTreeMap;
use std::fs::Permissions;
use std::io::{Read, Write};
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{symlink, MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use ken_elaborator::modules::{discover_source_path, SourcePathKind};
use ken_elaborator::{ElabEnv, ElabResult};

use Output::{Full, Gone, Kept};
use Setup::{Dir, Fifo, File, Link, Mode};

// One run of `ken run`, checking included. Cutting 2000 lines took 129 s on a
// busy shared machine. The watchdog leaves room for a shared CI runner.
const RUN: Duration = Duration::from_secs(600);

// One row in a forked child, without the checking. The longest took 13 s on
// that machine.
const ROW: Duration = Duration::from_secs(120);

// The stack `ken run` gives its elaboration and evaluation thread
// (`CLI_ELABORATION_STACK_BYTES` in ken-cli's main.rs). Stated so that these
// rows run on what the command runs on, not on the harness's default.
const STACK: usize = 256 * 1024 * 1024;

const HELP: &str = "Try 'csplit --help' for more information.\n";

/// The file `in` of every row that does not give another.
const INPUT: &[u8] = b"a\nb\nSEC 1\nc\nd\nSEC 2\ne\n";

/// Lines of 9000 octets, so that lines and pieces cross the ends of the tool's
/// chunks.
static LONG: [u8; 20_000] = long_lines();

const fn long_lines() -> [u8; 20_000] {
    let mut octets = [b'\n'; 20_000];
    let mut at = 0;
    while at < octets.len() {
        if at % 9000 != 8999 {
            octets[at] = b'a' + (at % 26) as u8;
        }
        at += 1;
    }
    octets
}

/// One thing that a row's folder has besides `in`, made in order. A `Mode`
/// comes last.
#[derive(Clone, Copy)]
enum Setup {
    Dir(&'static str),
    /// A name and its contents.
    File(&'static str, &'static [u8]),
    Mode(&'static str, u32),
    /// A name, and where the link leads.
    Link(&'static str, &'static str),
    Fifo(&'static str),
}

/// Standard output: a file, `/dev/full`, which refuses every write, or a pipe
/// that nobody reads.
#[derive(Clone, Copy, PartialEq)]
enum Output {
    Kept,
    Full,
    Gone,
}

fn tool() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/csplit/csplit.ken.md")
}

/// One run in a folder of its own, and what it must print, return and leave.
struct Row {
    args: Vec<String>,
    input: &'static [u8],
    stdin: &'static [u8],
    setup: Vec<Setup>,
    posix: bool,
    /// No file may grow beyond this many octets.
    limit: Option<libc::rlim_t>,
    /// The piece to wait for, and the one to delete then, before standard input
    /// ends.
    deletes: Option<(&'static str, &'static str)>,
    output: Output,
    code: i32,
    stdout: String,
    stderr: String,
    left: Vec<(String, &'static [u8])>,
    lost: Vec<&'static str>,
}

/// A row that cuts `in`, ends with exit code 0, prints nothing and leaves the
/// folder as it was until it is told otherwise.
fn row(args: &[&str]) -> Row {
    Row {
        args: args.iter().map(|arg| (*arg).to_owned()).collect(),
        input: INPUT,
        stdin: b"",
        setup: Vec::new(),
        posix: false,
        limit: None,
        deletes: None,
        output: Kept,
        code: 0,
        stdout: String::new(),
        stderr: String::new(),
        left: Vec::new(),
        lost: Vec::new(),
    }
}

impl Row {
    /// Another `in`.
    fn reading(mut self, input: &'static [u8]) -> Row {
        self.input = input;
        self
    }

    /// Standard input.
    fn typed(mut self, stdin: &'static [u8]) -> Row {
        self.stdin = stdin;
        self
    }

    fn given(mut self, more: &[Setup]) -> Row {
        self.setup.extend(more);
        self
    }

    /// `POSIXLY_CORRECT` is set, to nothing.
    fn posix(mut self) -> Row {
        self.posix = true;
        self
    }

    /// These stand there already, and the folder cannot be written.
    fn shut_with_old(self, names: &[&'static str]) -> Row {
        let old = names.iter().map(|name| File(name, b"old\n"));
        let setup: Vec<Setup> = old.chain([Mode(".", 0o555)]).collect();
        self.given(&setup)
    }

    fn limited_to(mut self, octets: libc::rlim_t) -> Row {
        self.limit = Some(octets);
        self
    }

    /// Standard input is a pipe. It ends when `awaited` is there and `deleted`
    /// is gone.
    fn deleting(mut self, awaited: &'static str, deleted: &'static str) -> Row {
        self.deletes = Some((awaited, deleted));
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

    /// `xx00`, `xx01` and on, with these contents.
    fn makes(mut self, pieces: &[&'static [u8]]) -> Row {
        let named = |(index, piece): (usize, &&'static [u8])| (format!("xx{index:02}"), *piece);
        self.left = pieces.iter().enumerate().map(named).collect();
        self
    }

    fn leaves(mut self, files: &[(&str, &'static [u8])]) -> Row {
        self.left = files
            .iter()
            .map(|(n, piece)| ((*n).to_owned(), *piece))
            .collect();
        self
    }

    /// These names were there before the run and are not afterwards.
    fn loses(mut self, names: &[&'static str]) -> Row {
        self.lost = names.to_vec();
        self
    }

    fn prints(mut self, stdout: &str) -> Row {
        self.stdout = stdout.to_owned();
        self
    }

    /// `csplit: ` and each of these messages, with exit code 0.
    fn warns(mut self, messages: &[&str]) -> Row {
        self.stderr = messages
            .iter()
            .map(|text| format!("csplit: {text}\n"))
            .collect();
        self
    }

    /// The same with exit code 1.
    fn fails(mut self, messages: &[&str]) -> Row {
        self.code = 1;
        self.warns(messages)
    }

    /// Exit 1, with `csplit: `, this message and GNU's `Try` line.
    fn misused(mut self, message: &str) -> Row {
        self.code = 1;
        self.stderr = format!("csplit: {message}\n{HELP}");
        self
    }
}

fn make(root: &Path, setup: &Setup) {
    match *setup {
        Dir(name) => std::fs::create_dir(root.join(name)),
        File(name, contents) => std::fs::write(root.join(name), contents),
        Mode(name, mode) => std::fs::set_permissions(root.join(name), Permissions::from_mode(mode)),
        Link(name, target) => symlink(target, root.join(name)),
        Fifo(name) => {
            let made = Command::new("mkfifo").arg(root.join(name)).status();
            assert!(made.unwrap().success(), "mkfifo");
            Ok(())
        }
    }
    .unwrap();
}

/// Every name in the folder, with what it holds.
type Tree = BTreeMap<String, String>;

fn held(contents: &[u8]) -> String {
    format!("a file with \"{}\"", contents.escape_ascii())
}

/// Reads the folder, after giving itself the right to read each file.
fn tree(root: &Path) -> Tree {
    let entries = std::fs::read_dir(root).unwrap();
    entries
        .map(|entry| {
            let entry = entry.unwrap();
            let path = entry.path();
            let metadata = std::fs::symlink_metadata(&path).unwrap();
            let kind = metadata.file_type();
            let holds = if kind.is_dir() {
                "a directory".to_owned()
            } else if kind.is_symlink() {
                format!("a link to {}", std::fs::read_link(&path).unwrap().display())
            } else if kind.is_file() {
                let mode = Permissions::from_mode(metadata.mode() | 0o600);
                std::fs::set_permissions(&path, mode).unwrap();
                held(&std::fs::read(&path).unwrap())
            } else {
                "a FIFO".to_owned()
            };
            (entry.file_name().into_string().unwrap(), holds)
        })
        .collect()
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

/// A new pipe: the reading end and the writing end.
fn pipe() -> std::io::Result<(OwnedFd, OwnedFd)> {
    let mut ends = [0; 2];
    // SAFETY: the call writes two descriptors to `ends`.
    if unsafe { libc::pipe(ends.as_mut_ptr()) } != 0 {
        return Err(std::io::Error::last_os_error());
    }
    // SAFETY: both descriptors are new and owned by nothing else.
    Ok(unsafe { (OwnedFd::from_raw_fd(ends[0]), OwnedFd::from_raw_fd(ends[1])) })
}

/// Runs `main` of the checked program for `row` in this forked child, whose
/// standard streams and working directory it replaces.
fn run_row(
    program: Program,
    row: &Row,
    typed: Option<OwnedFd>,
    dir: &Path,
    out: &Path,
) -> Result<i32, String> {
    let (env, results) = program;
    let text = |error: std::io::Error| error.to_string();
    std::fs::write(out.join("stdin"), row.stdin).map_err(text)?;
    let create = |name: &str| std::fs::File::create(out.join(name));
    let stdin: OwnedFd = match typed {
        Some(pipe) => pipe,
        None => std::fs::File::open(out.join("stdin")).map_err(text)?.into(),
    };
    let stdout: OwnedFd = match row.output {
        Kept => create("stdout").map_err(text)?.into(),
        Full => {
            let full = std::fs::File::options().write(true).open("/dev/full");
            full.map_err(text)?.into()
        }
        // The reading end closes here.
        Gone => pipe().map_err(text)?.1,
    };
    let stderr: OwnedFd = create("stderr").map_err(text)?.into();
    for (file, stream) in [(&stdin, 0), (&stdout, 1), (&stderr, 2)] {
        // SAFETY: both descriptors are open, and this process is a forked
        // child whose standard streams nothing else uses.
        if unsafe { libc::dup2(file.as_raw_fd(), stream) } != stream {
            return Err(text(std::io::Error::last_os_error()));
        }
    }
    std::env::set_current_dir(dir).map_err(text)?;
    if let Some(octets) = row.limit {
        let limit = libc::rlimit {
            rlim_cur: octets,
            rlim_max: octets,
        };
        // SAFETY: the limit and the signal are this forked child's own, and
        // `limit` outlives the call. Without the signal a write that goes
        // beyond the limit returns an error.
        let set = unsafe {
            libc::signal(libc::SIGXFSZ, libc::SIG_IGN);
            libc::setrlimit(libc::RLIMIT_FSIZE, &limit)
        };
        if set != 0 {
            return Err(text(std::io::Error::last_os_error()));
        }
    }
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
        make(dir.path(), &File("in", row.input));
        let (modes, others): (Vec<Setup>, Vec<Setup>) = row
            .setup
            .iter()
            .partition(|setup| matches!(setup, Mode(..)));
        others.iter().for_each(|setup| make(dir.path(), setup));
        let mut expected_tree = tree(dir.path());
        expected_tree.retain(|name, _| !row.lost.contains(&name.as_str()));
        expected_tree.extend(
            row.left
                .iter()
                .map(|(name, piece)| (name.clone(), held(piece))),
        );
        modes.iter().for_each(|setup| make(dir.path(), setup));
        // A pipe that nobody has open for writing makes the tool wait.
        let writers: Vec<std::fs::File> = row
            .setup
            .iter()
            .filter_map(|setup| match setup {
                Fifo(name) => Some(dir.path().join(name)),
                _ => None,
            })
            .map(|pipe| {
                let mut both = std::fs::File::options();
                both.read(true).write(true).open(pipe).unwrap()
            })
            .collect();
        let typed = row.deletes.map(|_| pipe().unwrap());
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
                // The writing end closes here, so that the input can end.
                let typed = typed.map(|(reading, _)| reading);
                run_row(program, row, typed, dir.path(), out.path())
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
        if let (Some((reading, writing)), Some((awaited, deleted))) = (typed, row.deletes) {
            drop(reading);
            // The pipe holds all of it, so this does not wait for the child.
            std::fs::File::from(writing.try_clone().unwrap())
                .write_all(row.stdin)
                .unwrap();
            while !dir.path().join(awaited).exists() && begun.elapsed() < ROW {
                std::thread::sleep(Duration::from_millis(5));
            }
            let _ = std::fs::remove_file(dir.path().join(deleted));
            drop(writing);
        }
        let ended = wait_for(child);
        drop(writers);
        longest = longest.max(begun.elapsed());
        std::fs::set_permissions(dir.path(), Permissions::from_mode(0o755)).unwrap();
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

/// Promise class: normative compatibility vector (where GNU cuts, and the
/// sizes it prints).
#[test]
fn cuts_match_gnu() {
    let rows = vec![
        row(&["in", "3"])
            .makes(&[b"a\nb\n", b"SEC 1\nc\nd\nSEC 2\ne\n"])
            .prints("4\n18\n"),
        row(&["in", "3", "5"])
            .makes(&[b"a\nb\n", b"SEC 1\nc\n", b"d\nSEC 2\ne\n"])
            .prints("4\n8\n10\n"),
        row(&["in", "2", "{2}"])
            .makes(&[b"a\n", b"b\nSEC 1\n", b"c\nd\n", b"SEC 2\ne\n"])
            .prints("2\n8\n4\n8\n"),
        row(&["in", "/SEC/", "{*}"])
            .makes(&[b"a\nb\n", b"SEC 1\nc\nd\n", b"SEC 2\ne\n"])
            .prints("4\n10\n8\n"),
        row(&["in", "/SEC/-1"])
            .makes(&[b"a\n", b"b\nSEC 1\nc\nd\nSEC 2\ne\n"])
            .prints("2\n20\n"),
        row(&["in", "%SEC%"])
            .makes(&[b"SEC 1\nc\nd\nSEC 2\ne\n"])
            .prints("18\n"),
        row(&["in", "%SEC%", "/SEC/+1"])
            .makes(&[b"SEC 1\nc\nd\nSEC 2\n", b"e\n"])
            .prints("16\n2\n"),
        row(&["in", "/a/"])
            .makes(&[b"", b"a\nb\nSEC 1\nc\nd\nSEC 2\ne\n"])
            .prints("0\n22\n"),
        row(&["-z", "in", "/a/"])
            .makes(&[b"a\nb\nSEC 1\nc\nd\nSEC 2\ne\n"])
            .prints("22\n"),
        row(&["--suppress-matched", "in", "/SEC/", "{*}"])
            .makes(&[b"a\nb\n", b"c\nd\n", b"e\n"])
            .prints("4\n4\n2\n"),
        row(&["-f", "p", "-n", "3", "in", "3"])
            .leaves(&[("p000", b"a\nb\n"), ("p001", b"SEC 1\nc\nd\nSEC 2\ne\n")])
            .prints("4\n18\n"),
        row(&["-s", "in", "3"]).makes(&[b"a\nb\n", b"SEC 1\nc\nd\nSEC 2\ne\n"]),
        row(&["-q", "in", "3"]).makes(&[b"a\nb\n", b"SEC 1\nc\nd\nSEC 2\ne\n"]),
        row(&["in", "3", "3"])
            .makes(&[b"a\nb\n", b"", b"SEC 1\nc\nd\nSEC 2\ne\n"])
            .prints("4\n0\n18\n")
            .warns(&["warning: line number '3' is the same as preceding line number"]),
        row(&["in", "1"])
            .makes(&[b"", b"a\nb\nSEC 1\nc\nd\nSEC 2\ne\n"])
            .prints("0\n22\n"),
        row(&["in", "7"])
            .makes(&[b"a\nb\nSEC 1\nc\nd\nSEC 2\n", b"e\n"])
            .prints("20\n2\n"),
        row(&["in", "3", "{0}"])
            .makes(&[b"a\nb\n", b"SEC 1\nc\nd\nSEC 2\ne\n"])
            .prints("4\n18\n"),
        row(&["in", "3", "{+1}"])
            .makes(&[b"a\nb\n", b"SEC 1\nc\nd\n", b"SEC 2\ne\n"])
            .prints("4\n10\n8\n"),
        row(&["in", "/SEC/", "/SEC/"])
            .makes(&[b"a\nb\n", b"SEC 1\nc\nd\n", b"SEC 2\ne\n"])
            .prints("4\n10\n8\n"),
        row(&["in", "4", "/SEC/"])
            .makes(&[b"a\nb\nSEC 1\n", b"c\nd\n", b"SEC 2\ne\n"])
            .prints("10\n4\n8\n"),
        row(&["in", "3", "/SEC/"])
            .makes(&[b"a\nb\n", b"", b"SEC 1\nc\nd\nSEC 2\ne\n"])
            .prints("4\n0\n18\n"),
        row(&["in", "/SEC/", "5"])
            .makes(&[b"a\nb\n", b"SEC 1\nc\n", b"d\nSEC 2\ne\n"])
            .prints("4\n8\n10\n"),
        row(&["in", "%SEC%", "5"])
            .makes(&[b"SEC 1\nc\n", b"d\nSEC 2\ne\n"])
            .prints("8\n10\n"),
        row(&["in", "/SEC/", "%e%"])
            .makes(&[b"a\nb\n", b"e\n"])
            .prints("4\n2\n"),
        row(&["in", "%SEC%", "{1}"])
            .makes(&[b"SEC 2\ne\n"])
            .prints("8\n"),
        row(&["in", "%SEC%", "{*}"]),
        row(&["in", "%SEC%-1"])
            .makes(&[b"b\nSEC 1\nc\nd\nSEC 2\ne\n"])
            .prints("20\n"),
        row(&["in", "%SEC%+1"])
            .makes(&[b"c\nd\nSEC 2\ne\n"])
            .prints("12\n"),
        row(&["in", "%NOPE%", "{*}"]),
        row(&["in", "/NOPE/", "{*}"])
            .makes(&[b"a\nb\nSEC 1\nc\nd\nSEC 2\ne\n"])
            .prints("22\n"),
        row(&["in", "/SEC/", "{*}", "99"])
            .makes(&[b"a\nb\n", b"SEC 1\nc\nd\n", b"SEC 2\ne\n"])
            .prints("4\n10\n8\n"),
        row(&["in", "5", "/SEC/", "5"])
            .makes(&[b"a\nb\nSEC 1\nc\n", b"d\n", b"", b"SEC 2\ne\n"])
            .prints("12\n2\n0\n8\n")
            .warns(&["warning: line number '5' is the same as preceding line number"]),
        row(&["in", "3", "3", "3"])
            .makes(&[b"a\nb\n", b"", b"", b"SEC 1\nc\nd\nSEC 2\ne\n"])
            .prints("4\n0\n0\n18\n")
            .warns(&[
                "warning: line number '3' is the same as preceding line number",
                "warning: line number '3' is the same as preceding line number",
            ]),
        row(&["in", "003", "3"])
            .makes(&[b"a\nb\n", b"", b"SEC 1\nc\nd\nSEC 2\ne\n"])
            .prints("4\n0\n18\n")
            .warns(&["warning: line number '3' is the same as preceding line number"]),
    ];
    check_rows("cuts", rows);
}

/// Promise class: normative compatibility vector (where GNU goes on after
/// an offset, a line number behind the last cut, and a line left out).
#[test]
fn positions_match_gnu() {
    let rows = vec![
        row(&["in", "/SEC/-1", "{*}"])
            .makes(&[b"a\n", b"b\nSEC 1\nc\n", b"d\nSEC 2\ne\n"])
            .prints("2\n10\n10\n"),
        row(&["in", "/SEC/-2", "{1}"])
            .makes(&[b"", b"a\nb\nSEC 1\n", b"c\nd\nSEC 2\ne\n"])
            .prints("0\n10\n12\n"),
        row(&["in", "/SEC/+1", "{*}"])
            .makes(&[b"a\nb\nSEC 1\n", b"c\nd\nSEC 2\n", b"e\n"])
            .prints("10\n10\n2\n"),
        row(&["in", "/SEC/+4"])
            .makes(&[b"a\nb\nSEC 1\nc\nd\nSEC 2\n", b"e\n"])
            .prints("20\n2\n"),
        row(&["in", "/SEC/+5"])
            .makes(&[b"a\nb\nSEC 1\nc\nd\nSEC 2\ne\n", b""])
            .prints("22\n0\n"),
        row(&["in", "/SEC/", "/SEC/-3"])
            .makes(&[b"a\nb\n", b"", b"SEC 1\nc\nd\nSEC 2\ne\n"])
            .prints("4\n0\n18\n"),
        row(&["in", "/SEC/", "2"])
            .makes(&[b"a\nb\n", b"", b"SEC 1\nc\nd\nSEC 2\ne\n"])
            .prints("4\n0\n18\n"),
        row(&["in", "/SEC/", "3"])
            .makes(&[b"a\nb\n", b"", b"SEC 1\nc\nd\nSEC 2\ne\n"])
            .prints("4\n0\n18\n"),
        row(&["in", "%SEC%", "3"])
            .makes(&[b"", b"SEC 1\nc\nd\nSEC 2\ne\n"])
            .prints("0\n18\n"),
        row(&["in", "2", "/SEC/"])
            .makes(&[b"a\n", b"b\n", b"SEC 1\nc\nd\nSEC 2\ne\n"])
            .prints("2\n2\n18\n"),
        row(&["in", "/SEC/", "2", "/SEC/"])
            .makes(&[b"a\nb\n", b"", b"SEC 1\nc\nd\n", b"SEC 2\ne\n"])
            .prints("4\n0\n10\n8\n"),
        row(&["in", "/SEC/+2", "{1}"])
            .makes(&[b"a\nb\nSEC 1\nc\n", b"d\nSEC 2\ne\n", b""])
            .prints("12\n10\n0\n"),
        row(&["in", "/SEC/+3", "/e/"])
            .makes(&[b"a\nb\nSEC 1\nc\nd\n", b"SEC 2\n", b"e\n"])
            .prints("14\n6\n2\n"),
        row(&["in", "%A%-1", "4", "/A/-1"])
            .reading(b"\nB\nB\nA")
            .prints("2\n")
            .fails(&["'4': line number out of range"]),
        row(&["-k", "in", "%^$%-3", "5"])
            .reading(b"y\nB\ny\ny\nA\n\n")
            .makes(&[b"y\ny\n"])
            .prints("4\n")
            .fails(&["'5': line number out of range"]),
        row(&["in", "1", "{2}", "1", "{*}"])
            .reading(b"\n\n\n")
            .prints("0\n1\n1\n0\n0\n0\n1\n")
            .fails(&[
                "warning: line number '1' is the same as preceding line number",
                "'1': line number out of range on repetition 3",
            ]),
        row(&["-z", "in", "1", "{1}", "1"])
            .reading(b"\nB\n")
            .makes(&[b"\n", b"B\n"])
            .prints("1\n2\n")
            .warns(&["warning: line number '1' is the same as preceding line number"]),
        row(&["in", "/x/+2", "{2}"])
            .reading(b"x\n\nx\nB\nx\n")
            .prints("3\n6\n")
            .fails(&["'/x/+2': line number out of range"]),
        row(&["in", "/B/+3", "2"])
            .reading(b"A\nB\nx\nx\nx")
            .prints("8\n0\n")
            .fails(&["'2': line number out of range"]),
        row(&["--suppress-matched", "in", "3"])
            .makes(&[b"a\nb\n", b"c\nd\nSEC 2\ne\n"])
            .prints("4\n12\n"),
        row(&["--suppress-matched", "in", "3", "5"])
            .makes(&[b"a\nb\n", b"c\n", b"SEC 2\ne\n"])
            .prints("4\n2\n8\n"),
        row(&["--suppress-matched", "in", "3", "4"])
            .makes(&[b"a\nb\n", b"", b"d\nSEC 2\ne\n"])
            .prints("4\n0\n10\n"),
        row(&["--suppress-matched", "in", "3", "3"])
            .makes(&[b"a\nb\n", b"", b"d\nSEC 2\ne\n"])
            .prints("4\n0\n10\n")
            .warns(&["warning: line number '3' is the same as preceding line number"]),
        row(&["--suppress-matched", "in", "1"])
            .makes(&[b"", b"b\nSEC 1\nc\nd\nSEC 2\ne\n"])
            .prints("0\n20\n"),
        row(&["--suppress-matched", "-z", "in", "1"])
            .makes(&[b"b\nSEC 1\nc\nd\nSEC 2\ne\n"])
            .prints("20\n"),
        row(&["--suppress-matched", "in", "7"])
            .makes(&[b"a\nb\nSEC 1\nc\nd\nSEC 2\n", b""])
            .prints("20\n0\n"),
        row(&["--suppress-matched", "in", "8"])
            .makes(&[b"a\nb\nSEC 1\nc\nd\nSEC 2\ne\n", b""])
            .prints("22\n0\n"),
        row(&["--suppress-matched", "in", "9"])
            .prints("22\n")
            .fails(&["'9': line number out of range"]),
        row(&["--suppress-matched", "in", "/SEC/+1"])
            .makes(&[b"a\nb\nSEC 1\n", b"d\nSEC 2\ne\n"])
            .prints("10\n10\n"),
        row(&["--suppress-matched", "in", "/SEC/-1"])
            .makes(&[b"a\n", b"SEC 1\nc\nd\nSEC 2\ne\n"])
            .prints("2\n18\n"),
        row(&["--suppress-matched", "in", "/SEC/-1", "{*}"])
            .makes(&[b"a\n", b"SEC 1\nc\n", b"SEC 2\ne\n"])
            .prints("2\n8\n8\n"),
        row(&["--suppress-matched", "in", "%SEC%+1", "/SEC/"])
            .makes(&[b"d\n", b"e\n"])
            .prints("2\n2\n"),
        row(&["--suppress-matched", "in", "%e%"])
            .makes(&[b""])
            .prints("0\n"),
        row(&["--suppress-matched", "in", "/e/"])
            .makes(&[b"a\nb\nSEC 1\nc\nd\nSEC 2\n", b""])
            .prints("20\n0\n"),
        row(&["--suppress-matched", "in", "3", "/SEC/"])
            .makes(&[b"a\nb\n", b"c\nd\n", b"e\n"])
            .prints("4\n4\n2\n"),
        row(&["--suppress-matched", "in", "2", "/SEC/"])
            .makes(&[b"a\n", b"", b"c\nd\nSEC 2\ne\n"])
            .prints("2\n0\n12\n"),
        row(&["--suppress-matched", "in", "3", "{*}"])
            .prints("4\n4\n2\n")
            .fails(&["'3': line number out of range on repetition 2"]),
        row(&["--suppress-matched", "in", "1", "{*}"])
            .reading(b"a\nb\nc\n")
            .prints("0\n0\n0\n0\n")
            .fails(&["'1': line number out of range on repetition 3"]),
        row(&["--suppress-matched", "in", "%B%-2", "{0}", "5"])
            .reading(b"A\nx\ny\ny\n\ny\nB\n")
            .prints("0\n")
            .fails(&["'5': line number out of range"]),
        row(&[
            "--suppress-matched",
            "-k",
            "in",
            "3",
            "{0}",
            "/B/-3",
            "7",
            "{0}",
        ])
        .reading(b"\ny\nB\n\ny\nA\ny\nB\n")
        .makes(&[b"\ny\n", b"\n", b""])
        .prints("3\n1\n0\n")
        .fails(&["'7': line number out of range"]),
    ];
    check_rows("positions", rows);
}

/// Promise class: normative compatibility vector (GNU's message, exit code
/// and remaining files when a pattern finds no place to cut).
#[test]
fn failures_match_gnu() {
    let rows = vec![
        row(&["in", "9"])
            .prints("22\n")
            .fails(&["'9': line number out of range"]),
        row(&["in", "/NOPE/"])
            .prints("22\n")
            .fails(&["'/NOPE/': match not found"]),
        row(&["in", "/SEC/", "{5}"])
            .prints("4\n10\n8\n")
            .fails(&["'/SEC/': match not found on repetition 2"]),
        row(&["-k", "in", "9"])
            .makes(&[b"a\nb\nSEC 1\nc\nd\nSEC 2\ne\n"])
            .prints("22\n")
            .fails(&["'9': line number out of range"]),
        row(&["-k", "in", "/SEC/", "{5}"])
            .makes(&[b"a\nb\n", b"SEC 1\nc\nd\n", b"SEC 2\ne\n"])
            .prints("4\n10\n8\n")
            .fails(&["'/SEC/': match not found on repetition 2"]),
        row(&["-s", "in", "9"]).fails(&["'9': line number out of range"]),
        row(&["-ks", "in", "9"])
            .makes(&[b"a\nb\nSEC 1\nc\nd\nSEC 2\ne\n"])
            .fails(&["'9': line number out of range"]),
        row(&["-z", "in", "9"])
            .prints("22\n")
            .fails(&["'9': line number out of range"]),
        row(&["-z", "in", "1", "9"])
            .prints("22\n")
            .fails(&["'9': line number out of range"]),
        row(&["-k", "-z", "in", "1", "9"])
            .makes(&[b"a\nb\nSEC 1\nc\nd\nSEC 2\ne\n"])
            .prints("22\n")
            .fails(&["'9': line number out of range"]),
        row(&["in", "8"])
            .prints("22\n")
            .fails(&["'8': line number out of range"]),
        row(&["in", "7", "8"])
            .prints("20\n2\n")
            .fails(&["'8': line number out of range"]),
        row(&["in", "3", "{*}"])
            .prints("4\n10\n8\n")
            .fails(&["'3': line number out of range on repetition 2"]),
        row(&["in", "7", "{*}"])
            .prints("20\n2\n")
            .fails(&["'7': line number out of range on repetition 1"]),
        row(&["in", "1", "{*}"])
            .prints("0\n2\n2\n6\n2\n2\n6\n2\n")
            .fails(&["'1': line number out of range on repetition 7"]),
        row(&["in", "9", "{*}"])
            .prints("22\n")
            .fails(&["'9': line number out of range"]),
        row(&["in", "%NOPE%"]).fails(&["'%NOPE%': match not found"]),
        row(&["-k", "in", "%NOPE%"]).fails(&["'%NOPE%': match not found"]),
        row(&["in", "%SEC%", "%NOPE%"]).fails(&["'%NOPE%': match not found"]),
        row(&["in", "/SEC/", "%NOPE%"])
            .prints("4\n")
            .fails(&["'%NOPE%': match not found"]),
        row(&["in", "/SEC/-3"])
            .prints("0\n")
            .fails(&["'/SEC/-3': line number out of range"]),
        row(&["in", "/SEC/", "/SEC/-4"])
            .prints("4\n0\n")
            .fails(&["'/SEC/-4': line number out of range"]),
        row(&["in", "%SEC%-5"]).fails(&["'%SEC%-5': line number out of range"]),
        row(&["in", "%SEC%+9"]).fails(&["'%SEC%+9': line number out of range"]),
        row(&["in", "/SEC/+6"])
            .prints("22\n")
            .fails(&["'/SEC/+6': line number out of range"]),
        row(&["in", "099"])
            .prints("22\n")
            .fails(&["'99': line number out of range"]),
        row(&["in", "/SEC/ +9"])
            .prints("22\n")
            .fails(&["'/SEC/ +9': line number out of range"]),
        row(&["in", "/NOPE/ 1"])
            .prints("22\n")
            .fails(&["'/NOPE/ 1': match not found"]),
        row(&["in", "9223372036854775807"])
            .prints("22\n")
            .fails(&["'9223372036854775807': line number out of range"]),
        row(&["in", "3", "{9223372036854775807}"])
            .prints("4\n10\n8\n")
            .fails(&["'3': line number out of range on repetition 2"]),
        // The last number of sixteen digits, and the first of seventeen.
        row(&["in", "9999999999999999"])
            .prints("22\n")
            .fails(&["'9999999999999999': line number out of range"]),
        row(&["in", "10000000000000000"])
            .prints("22\n")
            .fails(&["'10000000000000000': line number out of range"]),
        // The largest offset that GNU adds to line 3 without an overflow.
        row(&["in", "/SEC/+9223372036854775804"])
            .prints("22\n")
            .fails(&["'/SEC/+9223372036854775804': line number out of range"]),
        row(&["-k", "in", "/SEC/+9223372036854775804"])
            .makes(&[INPUT])
            .prints("22\n")
            .fails(&["'/SEC/+9223372036854775804': line number out of range"]),
        row(&["in", "/SEC/-9223372036854775808"])
            .prints("0\n")
            .fails(&["'/SEC/-9223372036854775808': line number out of range"]),
    ];
    check_rows("failures", rows);
}

/// AC-1 and AC-2 of APP-COREUTILS-CSPLIT-FAILURE-PATHS. Promise class:
/// normative compatibility vector (GNU's messages, exit codes and files when a
/// piece cannot be removed, and when one is already gone).
#[test]
fn failed_removals_match_gnu() {
    let (first, second) = ("xx00: Permission denied", "xx01: Permission denied");
    let rows = vec![
        // The next piece goes into the file that stayed.
        row(&["-z", "in", "/a/"])
            .reading(b"a\nb\n")
            .shut_with_old(&["xx00"])
            .makes(&[b"a\nb\n"])
            .prints("4\n")
            .warns(&[first]),
        row(&["-z", "-k", "in", "/a/"])
            .reading(b"a\nb\n")
            .shut_with_old(&["xx00"])
            .makes(&[b"a\nb\n"])
            .prints("4\n")
            .warns(&[first]),
        row(&["-z", "in", "/a/", "{*}"])
            .reading(b"a\nb\na\n")
            .shut_with_old(&["xx00", "xx01"])
            .makes(&[b"a\nb\n", b"a\n"])
            .prints("4\n2\n")
            .warns(&[first]),
        // The last piece is the empty one.
        row(&["-z", "in", "/a/+1"])
            .reading(b"a\n")
            .shut_with_old(&["xx00", "xx01"])
            .makes(&[b"a\n", b""])
            .prints("2\n")
            .warns(&[second]),
        // After an error the pieces cannot be removed either.
        row(&["-z", "in", "/a/", "/zz/"])
            .reading(b"a\n")
            .shut_with_old(&["xx00", "xx01"])
            .makes(&[b"a\n"])
            .prints("2\n")
            .fails(&[first, "'/zz/': match not found", first]),
        row(&["-z", "-k", "in", "/a/", "/zz/"])
            .reading(b"a\n")
            .shut_with_old(&["xx00", "xx01"])
            .makes(&[b"a\n"])
            .prints("2\n")
            .fails(&[first, "'/zz/': match not found"]),
        row(&["-z", "in", "/a/", "/b/"])
            .reading(b"a\nb\n")
            .shut_with_old(&["xx00"])
            .makes(&[b"a\n"])
            .prints("2\n")
            .fails(&[first, second, first]),
        row(&["in", "/b/", "/zz/"])
            .reading(b"a\nb\n")
            .shut_with_old(&["xx00", "xx01"])
            .makes(&[b"a\n", b"b\n"])
            .prints("2\n2\n")
            .fails(&["'/zz/': match not found", second, first]),
        // An empty piece at the error is removed after the message, with -k too.
        row(&["-z", "in", "1"])
            .reading(b"")
            .shut_with_old(&["xx00"])
            .makes(&[b""])
            .fails(&["'1': line number out of range", first]),
        row(&["-z", "-k", "in", "1"])
            .reading(b"")
            .shut_with_old(&["xx00"])
            .makes(&[b""])
            .fails(&["'1': line number out of range", first]),
        // But it comes first if the piece was closed with a line still held.
        row(&["-z", "-k", "in", "%b%", "1"])
            .reading(b"a\nb\n")
            .shut_with_old(&["xx00"])
            .makes(&[b""])
            .fails(&[first, "'1': line number out of range"]),
        row(&["-z", "in", "/b/", "1"])
            .reading(b"a\nb\n")
            .shut_with_old(&["xx00", "xx01"])
            .makes(&[b"a\n", b""])
            .prints("2\n")
            .fails(&[second, "'1': line number out of range", first]),
        // Here no line is left.
        row(&["-z", "in", "%a%+1", "1"])
            .reading(b"a\n")
            .shut_with_old(&["xx00"])
            .makes(&[b""])
            .fails(&["'1': line number out of range", first]),
        // `xx00` is deleted by somebody else while the tool reads.
        row(&["-", "2", "9"])
            .typed(&LONG)
            .deleting("xx01", "xx00")
            .prints("9000\n11000\n")
            .fails(&["'9': line number out of range"]),
    ];
    check_rows("removals", rows);
}

/// AC-1 of APP-COREUTILS-CSPLIT-FAILURE-PATHS. Promise class: normative
/// compatibility vector (GNU's two messages for a piece that cannot be written,
/// and the sizes at which it changes from one to the other). Blocks of 4096
/// octets are written while the piece is cut, and the rest when it is closed.
#[test]
fn failed_writes_match_gnu() {
    let cutting = "write error for 'xx00': File too large";
    let closing = "xx00: File too large";
    let mut rows = Vec::new();
    for (sizes, limit, message) in [
        (&[3000][..], 1024, closing),
        // A block that is just full waits, and one more octet writes it.
        (&[1000, 1000, 2096], 1024, closing),
        (&[1000, 1000, 2097], 1024, cutting),
        // The first line of a piece does not wait if it fills a block alone.
        (&[4095], 1024, closing),
        (&[4096], 1024, cutting),
        (&[4096, 4096], 5120, closing),
        (&[4096, 4097], 5120, cutting),
        // A line that does not fit is written up to its last full block.
        (&[100, 3996, 4096], 5120, cutting),
        (&[100, 12188], 9216, cutting),
        (&[100, 12187], 9216, closing),
    ] {
        let input = lines_of(sizes);
        // The number of the line `END`. To search the long lines for it would
        // take most of the time.
        let end = (sizes.len() + 1).to_string();
        let row = row(&["-k", "in", &end]).reading(input);
        rows.push(
            row.limited_to(limit)
                .makes(&[&input[..limit as usize]])
                .fails(&[message]),
        );
    }
    let (small, large) = (lines_of(&[3000]), lines_of(&[4200]));
    rows.extend([
        // A piece that ends at the limit is no failure.
        row(&["in", "3"])
            .reading(lines_of(&[4096, 4096]))
            .limited_to(8192)
            .makes(&[&lines_of(&[4096, 4096])[..8192], b"END\nz\n"])
            .prints("8192\n6\n"),
        // Without -k the piece is removed. Both messages quote its name. The
        // first row searches for the end of the piece.
        row(&["in", "/END/"])
            .reading(large)
            .limited_to(1024)
            .fails(&[cutting]),
        row(&["-f", "x y", "in", "2"])
            .reading(large)
            .limited_to(1024)
            .fails(&["write error for 'x y00': File too large"]),
        row(&["-f", "x y", "in", "2"])
            .reading(small)
            .limited_to(1024)
            .fails(&["'x y00': File too large"]),
        // The last piece, which no pattern ends.
        row(&["-k", "in", "1"])
            .reading(large)
            .limited_to(1024)
            .makes(&[b"", &large[..1024]])
            .prints("0\n")
            .fails(&["write error for 'xx01': File too large"]),
    ]);
    check_rows("writes", rows);
}

/// Lines of these sizes, each with its LF, and then `END` and `z`.
fn lines_of(sizes: &[usize]) -> &'static [u8] {
    let mut text = Vec::new();
    for size in sizes {
        text.resize(text.len() + size - 1, b'x');
        text.push(b'\n');
    }
    text.extend_from_slice(b"END\nz\n");
    text.leak()
}

/// Promise class: normative compatibility vector (GNU's pattern syntax, and
/// the order in which it finds errors).
#[test]
fn patterns_match_gnu() {
    let rows = vec![
        row(&["nofile", "3"])
            .fails(&["cannot open 'nofile' for reading: No such file or directory"]),
        row(&["nofile", "x"])
            .fails(&["cannot open 'nofile' for reading: No such file or directory"]),
        row(&["nofile", "5", "3"])
            .fails(&["cannot open 'nofile' for reading: No such file or directory"]),
        row(&["in", "5", "3"]).fails(&["line number '3' is smaller than preceding line number, 5"]),
        row(&["in", "0"]).fails(&["0: line number must be greater than zero"]),
        row(&["in", "/SEC"]).fails(&["/SEC: closing delimiter '/' missing"]),
        row(&["in", "x"]).fails(&["'x': invalid pattern"]),
        row(&["in", "{2}"]).fails(&["'{2}': invalid pattern"]),
        row(&["in", "{*}"]).fails(&["'{*}': invalid pattern"]),
        row(&["in", "3x"]).fails(&["'3x': invalid pattern"]),
        row(&["in", "--", "-3"]).fails(&["'-3': invalid pattern"]),
        row(&["in", "--", "-0"]).fails(&["'-0': invalid pattern"]),
        row(&["in", "++3"]).fails(&["'++3': invalid pattern"]),
        row(&["in", "3", "{x}"]).fails(&["'{x'}: integer required between '{' and '}'"]),
        row(&["in", "3", "{2"]).fails(&["'{2': '}' is required in repeat count"]),
        row(&["in", "3", "{}"]).fails(&["'{'}: integer required between '{' and '}'"]),
        row(&["in", "3", "{"]).fails(&["'{': '}' is required in repeat count"]),
        row(&["in", "3", "{2}x"]).fails(&["'{2}x': '}' is required in repeat count"]),
        row(&["in", "3", "{-1}"]).fails(&["'{-1'}: integer required between '{' and '}'"]),
        row(&["in", "3", "{-0}"]).fails(&["'{-0'}: integer required between '{' and '}'"]),
        row(&["in", "3", "{*"]).fails(&["'{*': '}' is required in repeat count"]),
        row(&["in", "3", "{2 }"]).fails(&["'{2 '}: integer required between '{' and '}'"]),
        row(&["in", "3", "{ 1}"])
            .makes(&[b"a\nb\n", b"SEC 1\nc\nd\n", b"SEC 2\ne\n"])
            .prints("4\n10\n8\n"),
        row(&["in", "3", "{it's}"]).fails(&["'{it\\'s'}: integer required between '{' and '}'"]),
        row(&["in", "2", "{1}", "{1}"]).fails(&["'{1}': invalid pattern"]),
        row(&["in", "3", "x"]).fails(&["'x': invalid pattern"]),
        row(&["in", "9", "3", "x"])
            .fails(&["line number '3' is smaller than preceding line number, 9"]),
        row(&["in", "3", "3", "x"]).fails(&[
            "warning: line number '3' is the same as preceding line number",
            "'x': invalid pattern",
        ]),
        row(&["in", "3", "3", "{x}"]).fails(&[
            "warning: line number '3' is the same as preceding line number",
            "'{x'}: integer required between '{' and '}'",
        ]),
        row(&["in", "5", "3", "{x}"])
            .fails(&["line number '3' is smaller than preceding line number, 5"]),
        row(&["in", "5", "/x/", "3"])
            .fails(&["line number '3' is smaller than preceding line number, 5"]),
        row(&["in", "+5", "003"])
            .fails(&["line number '003' is smaller than preceding line number, 5"]),
        row(&["in", "3", "0"]).fails(&["0: line number must be greater than zero"]),
        row(&["in", "00"]).fails(&["00: line number must be greater than zero"]),
        row(&["in", "+0"]).fails(&["+0: line number must be greater than zero"]),
        row(&["in", ""]).fails(&["'': invalid pattern"]),
        row(&["in", " 3"])
            .makes(&[b"a\nb\n", b"SEC 1\nc\nd\nSEC 2\ne\n"])
            .prints("4\n18\n"),
        row(&["in", "\t+3"])
            .makes(&[b"a\nb\n", b"SEC 1\nc\nd\nSEC 2\ne\n"])
            .prints("4\n18\n"),
        row(&["in", "it's"]).fails(&["'it\\'s': invalid pattern"]),
        row(&["in", "n\nl"]).fails(&["'n\\nl': invalid pattern"]),
        row(&["in", "/SEC/ "]).fails(&["'/SEC/ ': integer expected after delimiter"]),
        row(&["in", "/SEC/x"]).fails(&["'/SEC/x': integer expected after delimiter"]),
        row(&["in", "/SEC/+"]).fails(&["'/SEC/+': integer expected after delimiter"]),
        row(&["in", "/SEC/+1x"]).fails(&["'/SEC/+1x': integer expected after delimiter"]),
        row(&["in", "/SEC/+ 1"]).fails(&["'/SEC/+ 1': integer expected after delimiter"]),
        row(&["in", "/SEC/1"])
            .makes(&[b"a\nb\nSEC 1\n", b"c\nd\nSEC 2\ne\n"])
            .prints("10\n12\n"),
        row(&["in", "/SEC/ 1"])
            .makes(&[b"a\nb\nSEC 1\n", b"c\nd\nSEC 2\ne\n"])
            .prints("10\n12\n"),
        row(&["in", "/SEC/-0"])
            .makes(&[b"a\nb\n", b"SEC 1\nc\nd\nSEC 2\ne\n"])
            .prints("4\n18\n"),
        row(&["in", "/SEC/%"]).fails(&["'/SEC/%': integer expected after delimiter"]),
        row(&["in", "%SEC"]).fails(&["%SEC: closing delimiter '%' missing"]),
        row(&["in", "/"]).fails(&["/: closing delimiter '/' missing"]),
        row(&["in", "%"]).fails(&["%: closing delimiter '%' missing"]),
        row(&["in", "/it's"]).fails(&["/it's: closing delimiter '/' missing"]),
        row(&["in", "//"])
            .makes(&[b"", b"a\nb\nSEC 1\nc\nd\nSEC 2\ne\n"])
            .prints("0\n22\n"),
        row(&["in", "/a/b/"])
            .prints("22\n")
            .fails(&["'/a/b/': match not found"]),
        row(&["in", "%SEC%x"]).fails(&["'%SEC%x': integer expected after delimiter"]),
        row(&["in", "9223372036854775808"]).fails(&["'9223372036854775808': invalid pattern"]),
        row(&["in", "3", "{9223372036854775808}"])
            .fails(&["'{9223372036854775808'}: integer required between '{' and '}'"]),
        row(&["in", "/SEC/+9223372036854775808"])
            .fails(&["'/SEC/+9223372036854775808': integer expected after delimiter"]),
        row(&["in", "/SEC/-9223372036854775809"])
            .fails(&["'/SEC/-9223372036854775809': integer expected after delimiter"]),
    ];
    check_rows("patterns", rows);
}

/// Promise class: normative compatibility vector (GNU's text for a bad
/// expression, and what the expression sees of a line).
#[test]
fn expressions_match_gnu() {
    let rows = vec![
        row(&["in", "/\\(/"]).fails(&["'/\\\\(/': invalid regular expression: Unmatched ( or \\("]),
        row(&["in", "/\\)/"]).fails(&["'/\\\\)/': invalid regular expression: Unmatched ) or \\)"]),
        row(&["in", "/[/"])
            .fails(&["'/[/': invalid regular expression: Invalid regular expression"]),
        row(&["in", "/[a/"])
            .fails(&["'/[a/': invalid regular expression: Unmatched [, [^, [:, [., or [="]),
        row(&["in", "/a\\{1/"]).fails(&["'/a\\\\{1/': invalid regular expression: Unmatched \\{"]),
        row(&["in", "/a\\{2,1\\}/"])
            .fails(&["'/a\\\\{2,1\\\\}/': invalid regular expression: Invalid content of \\{\\}"]),
        row(&["in", "/\\/"]).fails(&["'/\\\\/': invalid regular expression: Trailing backslash"]),
        row(&["in", "/[[:foo:]]/"])
            .fails(&["'/[[:foo:]]/': invalid regular expression: Invalid character class name"]),
        row(&["in", "%\\(%"]).fails(&["'%\\\\(%': invalid regular expression: Unmatched ( or \\("]),
        row(&["in", "/\\(/x"])
            .fails(&["'/\\\\(/x': invalid regular expression: Unmatched ( or \\("]),
        row(&["in", "/\\(/", "{x}"])
            .fails(&["'/\\\\(/': invalid regular expression: Unmatched ( or \\("]),
        row(&["in", "/'\\(/"])
            .fails(&["'/\\'\\\\(/': invalid regular expression: Unmatched ( or \\("]),
        row(&["in", "/[z-a]/"])
            .prints("22\n")
            .fails(&["'/[z-a]/': match not found"]),
        row(&["in", "/*/"])
            .prints("22\n")
            .fails(&["'/*/': match not found"]),
        row(&["in", "/^[[:lower:]]$/", "{*}"])
            .makes(&[b"", b"a\n", b"b\nSEC 1\n", b"c\n", b"d\nSEC 2\n", b"e\n"])
            .prints("0\n2\n8\n2\n8\n2\n"),
        row(&["in", "/\\(SEC\\) [2-9]/"])
            .makes(&[b"a\nb\nSEC 1\nc\nd\n", b"SEC 2\ne\n"])
            .prints("14\n8\n"),
        row(&["in", "/a\\|e$/", "{*}"])
            .makes(&[b"", b"a\nb\nSEC 1\nc\nd\nSEC 2\n", b"e\n"])
            .prints("0\n20\n2\n"),
        row(&["in", "/^.\\{5\\}$/"])
            .makes(&[b"a\nb\n", b"SEC 1\nc\nd\nSEC 2\ne\n"])
            .prints("4\n18\n"),
        row(&["-", "/./", "{*}"])
            .typed(b"x\n\0\n\xff\ny\n")
            .makes(&[b"", b"x\n\0\n", b"\xff\n", b"y\n"])
            .prints("0\n4\n2\n2\n"),
        row(&["-", "/[^x]/", "{*}"])
            .typed(b"x\n\0\ny\n")
            .makes(&[b"x\n", b"\0\n", b"y\n"])
            .prints("2\n2\n2\n"),
        row(&["-", "/x$/"])
            .typed(b"x\r\ny")
            .prints("4\n")
            .fails(&["'/x$/': match not found"]),
        row(&["-", "/^$/", "{*}"])
            .typed(b"\n\n\n")
            .makes(&[b"", b"\n", b"\n", b"\n"])
            .prints("0\n1\n1\n1\n"),
        row(&["-", "/\\<x/", "{*}"])
            .typed(b"ax\na x\n")
            .makes(&[b"ax\n", b"a x\n"])
            .prints("3\n4\n"),
        row(&["in", "/a\nb/"])
            .prints("22\n")
            .fails(&["'/a\\nb/': match not found"]),
    ];
    check_rows("expressions", rows);
}

/// Promise class: normative compatibility vector (standard input, a last
/// line without LF, an empty input, and an input that cannot be read).
#[test]
fn inputs_match_gnu() {
    let rows = vec![
        row(&["in", "2"])
            .reading(&LONG)
            .makes(&[&LONG[..9000], &LONG[9000..]])
            .prints("9000\n11000\n"),
        row(&["-", "2"])
            .typed(b"x\ny\nz\n")
            .makes(&[b"x\n", b"y\nz\n"])
            .prints("2\n4\n"),
        row(&["-", "2"])
            .typed(b"a\nb")
            .makes(&[b"a\n", b"b"])
            .prints("2\n1\n"),
        row(&["-", "3"])
            .typed(b"a\nb")
            .prints("3\n")
            .fails(&["'3': line number out of range"]),
        row(&["-", "1"])
            .typed(b"a")
            .makes(&[b"", b"a"])
            .prints("0\n1\n"),
        row(&["-", "1"])
            .typed(b"")
            .prints("0\n")
            .fails(&["'1': line number out of range"]),
        row(&["-", "/x/"])
            .typed(b"")
            .prints("0\n")
            .fails(&["'/x/': match not found"]),
        row(&["-", "/x/", "{*}"])
            .typed(b"")
            .makes(&[b""])
            .prints("0\n"),
        row(&["-", "/b$/"])
            .typed(b"a\nb")
            .makes(&[b"a\n", b"b"])
            .prints("2\n1\n"),
        row(&["-", "/b/+1"])
            .typed(b"a\nb")
            .makes(&[b"a\nb", b""])
            .prints("3\n0\n"),
        row(&["-z", "-", "1"])
            .typed(b"")
            .fails(&["'1': line number out of range"]),
        row(&["-z", "-", "/x/", "{*}"]).typed(b""),
        row(&[".", "3"])
            .prints("0\n")
            .fails(&["read error: Is a directory"]),
        row(&[".", "%x%"]).fails(&["read error: Is a directory"]),
        row(&["-k", ".", "3"])
            .makes(&[b""])
            .prints("0\n")
            .fails(&["read error: Is a directory"]),
        row(&["-z", ".", "3"]).fails(&["read error: Is a directory"]),
        row(&["", "3"]).fails(&["cannot open '' for reading: No such file or directory"]),
        row(&["a b", "3"]).fails(&["cannot open 'a b' for reading: No such file or directory"]),
        row(&["it's", "3"]).fails(&["cannot open \"it's\" for reading: No such file or directory"]),
        row(&["n\nl", "3"])
            .fails(&["cannot open 'n'$'\\n''l' for reading: No such file or directory"]),
        row(&["in", "3"])
            .given(&[Mode("in", 0o000)])
            .fails(&["cannot open 'in' for reading: Permission denied"]),
    ];
    check_rows("inputs", rows);
}

/// Promise class: normative compatibility vector (names, files that are in
/// the way, and a standard output that refuses the sizes).
#[test]
fn files_match_gnu() {
    let rows = vec![
        row(&["in", "3"])
            .given(&[
                File("xx00", b"an old long onean old long onean old long one"),
                File("xx05", b"old"),
            ])
            .makes(&[b"a\nb\n", b"SEC 1\nc\nd\nSEC 2\ne\n"])
            .prints("4\n18\n"),
        row(&["in", "9"])
            .given(&[File("xx00", b"old"), File("xx01", b"old")])
            .loses(&["xx00"])
            .prints("22\n")
            .fails(&["'9': line number out of range"]),
        row(&["-z", "in", "/SEC/", "7"])
            .given(&[File("xx02", b"old")])
            .makes(&[b"a\nb\n", b"SEC 1\nc\nd\nSEC 2\n", b"e\n"])
            .prints("4\n16\n2\n"),
        row(&["-z", "--suppress-matched", "in", "7"])
            .given(&[File("xx01", b"old")])
            .makes(&[b"a\nb\nSEC 1\nc\nd\nSEC 2\n"])
            .loses(&["xx01"])
            .prints("20\n"),
        row(&["in", "3"])
            .given(&[Dir("xx01")])
            .prints("4\n")
            .fails(&["xx01: Is a directory"]),
        row(&["-k", "in", "3"])
            .given(&[Dir("xx01")])
            .makes(&[b"a\nb\n"])
            .prints("4\n")
            .fails(&["xx01: Is a directory"]),
        row(&["in", "/NOPE/"])
            .given(&[Dir("xx00")])
            .fails(&["xx00: Is a directory"]),
        row(&["in", "%NOPE%"])
            .given(&[Dir("xx00")])
            .fails(&["'%NOPE%': match not found"]),
        row(&["in", "/SEC/", "/NOPE/"])
            .given(&[Dir("xx01")])
            .prints("4\n")
            .fails(&["xx01: Is a directory"]),
        row(&["in", "3"])
            .given(&[File("xx01", b"kept"), Mode("xx01", 0o444)])
            .prints("4\n")
            .fails(&["xx01: Permission denied"]),
        row(&["-f", "no/x", "in", "3"]).fails(&["no/x00: No such file or directory"]),
        row(&["-kf", "no/x", "in", "3"]).fails(&["no/x00: No such file or directory"]),
        row(&["-f", "a b/", "in", "3"]).fails(&["'a b/00': No such file or directory"]),
        row(&["-f", "no'/", "in", "3"]).fails(&["\"no'/00\": No such file or directory"]),
        row(&["-f", "", "in", "3"])
            .leaves(&[("00", b"a\nb\n"), ("01", b"SEC 1\nc\nd\nSEC 2\ne\n")])
            .prints("4\n18\n"),
        row(&["-f", "a b", "in", "3"])
            .leaves(&[("a b00", b"a\nb\n"), ("a b01", b"SEC 1\nc\nd\nSEC 2\ne\n")])
            .prints("4\n18\n"),
        row(&["xx01", "3"])
            .given(&[File("xx01", b"a\nb\nSEC 1\nc\nd\nSEC 2\ne\n")])
            .makes(&[b"a\nb\n", b"SEC 1\nc\nd\nSEC 2\ne\n"])
            .prints("4\n18\n"),
        row(&["xx00", "3"])
            .given(&[File("xx00", b"a\nb\nSEC 1\nc\nd\nSEC 2\ne\n")])
            .loses(&["xx00"])
            .prints("0\n")
            .fails(&["'3': line number out of range"]),
        row(&["in", "3"])
            .into_full()
            .makes(&[b"a\nb\n", b"SEC 1\nc\nd\nSEC 2\ne\n"])
            .fails(&["write error: No space left on device"]),
        row(&["in", "9"]).into_full().fails(&[
            "'9': line number out of range",
            "write error: No space left on device",
        ]),
        // The reason goes if one of these messages comes after the last lost
        // size. A pattern that finds no place is not one of them: GNU prints
        // the sizes after that message.
        row(&["in", "3", "%zz%"]).into_full().fails(&[
            "'%zz%': match not found",
            "write error: No space left on device",
        ]),
        row(&["in", "3"])
            .into_full()
            .given(&[Dir("xx01")])
            .fails(&["xx01: Is a directory", "write error"]),
        row(&["in", "9"])
            .into_full()
            .shut_with_old(&["xx00"])
            .makes(&[b"a\nb\nSEC 1\nc\nd\nSEC 2\ne\n"])
            .fails(&[
                "'9': line number out of range",
                "xx00: Permission denied",
                "write error",
            ]),
        row(&["-z", "in", "/a/+1"])
            .reading(b"a\n")
            .into_full()
            .shut_with_old(&["xx00", "xx01"])
            .makes(&[b"a\n", b""])
            .fails(&["xx01: Permission denied", "write error"]),
        row(&["-k", "in", "1"])
            .reading(lines_of(&[4200]))
            .into_full()
            .limited_to(1024)
            .makes(&[b"", &lines_of(&[4200])[..1024]])
            .fails(&["write error for 'xx01': File too large", "write error"]),
        row(&["-s", "in", "3"])
            .into_full()
            .makes(&[b"a\nb\n", b"SEC 1\nc\nd\nSEC 2\ne\n"]),
        row(&["in", "1", "{11}"])
            .reading(b"a\na\na\na\na\na\na\na\na\na\na\na\n")
            .makes(&[
                b"", b"a\n", b"a\n", b"a\n", b"a\n", b"a\n", b"a\n", b"a\n", b"a\n", b"a\n",
                b"a\n", b"a\n", b"a\n",
            ])
            .prints("0\n2\n2\n2\n2\n2\n2\n2\n2\n2\n2\n2\n2\n"),
    ];
    check_rows("files", rows);
}

/// Promise class: normative compatibility vector (GNU's option syntax and
/// its messages).
#[test]
fn options_match_gnu() {
    let rows = vec![
        row(&[]).misused("missing operand"),
        row(&["in"]).misused("missing operand after 'in'"),
        row(&["-s"]).misused("missing operand"),
        row(&["--"]).misused("missing operand"),
        row(&["--", "in"]).misused("missing operand after 'in'"),
        row(&["--", "in", "3"]).makes(&[b"a\nb\n", b"SEC 1\nc\nd\nSEC 2\ne\n"]).prints("4\n18\n"),
        row(&["in", "3", "-s"]).makes(&[b"a\nb\n", b"SEC 1\nc\nd\nSEC 2\ne\n"]),
        row(&["--", "in", "3", "-s"]).fails(&["'-s': invalid pattern"]),
        row(&["in", "3", "--", "5"]).makes(&[b"a\nb\n", b"SEC 1\nc\n", b"d\nSEC 2\ne\n"]).prints("4\n8\n10\n"),
        row(&["-n", "1", "in", "3"]).leaves(&[("xx0", b"a\nb\n"), ("xx1", b"SEC 1\nc\nd\nSEC 2\ne\n")]).prints("4\n18\n"),
        row(&["-n", "0", "in", "3"]).leaves(&[("xx0", b"a\nb\n"), ("xx1", b"SEC 1\nc\nd\nSEC 2\ne\n")]).prints("4\n18\n"),
        row(&["-n", "-0", "in", "3"]).leaves(&[("xx0", b"a\nb\n"), ("xx1", b"SEC 1\nc\nd\nSEC 2\ne\n")]).prints("4\n18\n"),
        row(&["-n", "+3", "in", "3"]).leaves(&[("xx000", b"a\nb\n"), ("xx001", b"SEC 1\nc\nd\nSEC 2\ne\n")]).prints("4\n18\n"),
        row(&["-n12", "in", "3"]).leaves(&[("xx000000000000", b"a\nb\n"), ("xx000000000001", b"SEC 1\nc\nd\nSEC 2\ne\n")]).prints("4\n18\n"),
        row(&["-n", "x", "in", "3"]).fails(&["invalid number: 'x'"]),
        row(&["-n", "", "in", "3"]).fails(&["invalid number: ''"]),
        row(&["-n", "3k", "in", "3"]).fails(&["invalid number: '3k'"]),
        row(&["-n", "-1", "in", "3"]).fails(&["invalid number: '-1': Value too large for defined data type"]),
        row(&["-n", "2147483648", "in", "3"]).fails(&["invalid number: '2147483648': Value too large for defined data type"]),
        row(&["-n", "99999999999999999999", "in", "3"]).fails(&["invalid number: '99999999999999999999': Value too large for defined data type"]),
        row(&["-n"]).misused("option requires an argument -- 'n'"),
        row(&["-f"]).misused("option requires an argument -- 'f'"),
        row(&["--digits"]).misused("option '--digits' requires an argument"),
        row(&["-b"]).misused("option requires an argument -- 'b'"),
        row(&["--suf"]).misused("option '--suffix-format' requires an argument"),
        row(&["--digits=1", "in", "3"]).leaves(&[("xx0", b"a\nb\n"), ("xx1", b"SEC 1\nc\nd\nSEC 2\ne\n")]).prints("4\n18\n"),
        row(&["--digits", "1", "in", "3"]).leaves(&[("xx0", b"a\nb\n"), ("xx1", b"SEC 1\nc\nd\nSEC 2\ne\n")]).prints("4\n18\n"),
        row(&["--prefix=p", "in", "3"]).leaves(&[("p00", b"a\nb\n"), ("p01", b"SEC 1\nc\nd\nSEC 2\ne\n")]).prints("4\n18\n"),
        row(&["--d=1", "in", "3"]).leaves(&[("xx0", b"a\nb\n"), ("xx1", b"SEC 1\nc\nd\nSEC 2\ne\n")]).prints("4\n18\n"),
        row(&["--prefix", "p", "in", "3"]).leaves(&[("p00", b"a\nb\n"), ("p01", b"SEC 1\nc\nd\nSEC 2\ne\n")]).prints("4\n18\n"),
        row(&["--si", "in", "3"]).makes(&[b"a\nb\n", b"SEC 1\nc\nd\nSEC 2\ne\n"]),
        row(&["--quiet", "in", "3"]).makes(&[b"a\nb\n", b"SEC 1\nc\nd\nSEC 2\ne\n"]),
        row(&["--k", "in", "9"]).makes(&[b"a\nb\nSEC 1\nc\nd\nSEC 2\ne\n"]).prints("22\n").fails(&["'9': line number out of range"]),
        row(&["--keep-files", "in", "9"]).makes(&[b"a\nb\nSEC 1\nc\nd\nSEC 2\ne\n"]).prints("22\n").fails(&["'9': line number out of range"]),
        row(&["--elide-empty-files", "in", "/a/"]).makes(&[b"a\nb\nSEC 1\nc\nd\nSEC 2\ne\n"]).prints("22\n"),
        row(&["--e", "in", "/a/"]).makes(&[b"a\nb\nSEC 1\nc\nd\nSEC 2\ne\n"]).prints("22\n"),
        row(&["--sup", "in", "3"]).makes(&[b"a\nb\n", b"c\nd\nSEC 2\ne\n"]).prints("4\n12\n"),
        row(&["--s", "in", "3"]).misused("option '--s' is ambiguous; possibilities: '--silent' '--suffix-format' '--suppress-matched'"),
        row(&["--su", "in", "3"]).misused("option '--su' is ambiguous; possibilities: '--suffix-format' '--suppress-matched'"),
        row(&["--=1", "in", "3"]).misused("option '--=1' is ambiguous; possibilities: '--digits' '--quiet' '--silent' '--keep-files' '--elide-empty-files' '--prefix' '--suffix-format' '--suppress-matched' '--help' '--version'"),
        row(&["--quiet=1", "in", "3"]).misused("option '--quiet' doesn't allow an argument"),
        row(&["--help=1"]).misused("option '--help' doesn't allow an argument"),
        row(&["--version=1"]).misused("option '--version' doesn't allow an argument"),
        row(&["--bogus", "in", "3"]).misused("unrecognized option '--bogus'"),
        row(&["--bogus=1", "in", "3"]).misused("unrecognized option '--bogus=1'"),
        row(&["-x", "in", "3"]).misused("invalid option -- 'x'"),
        row(&["-5", "in"]).misused("invalid option -- '5'"),
        row(&["-sx", "in", "3"]).misused("invalid option -- 'x'"),
        row(&["-szfq", "in", "/a/"]).leaves(&[("q00", b"a\nb\nSEC 1\nc\nd\nSEC 2\ne\n")]),
        row(&["-kn1", "in", "9"]).leaves(&[("xx0", b"a\nb\nSEC 1\nc\nd\nSEC 2\ne\n")]).prints("22\n").fails(&["'9': line number out of range"]),
        row(&["-n", "x", "-Z"]).fails(&["invalid number: 'x'"]),
        row(&["-Z", "-n", "x"]).misused("invalid option -- 'Z'"),
        row(&["in", "x", "-Z"]).misused("invalid option -- 'Z'"),
        row(&["in", "3", "-s"]).posix().fails(&["'-s': invalid pattern"]),
        row(&["-s", "in", "3"]).posix().makes(&[b"a\nb\n", b"SEC 1\nc\nd\nSEC 2\ne\n"]),
        row(&["-ff", "-n", "1", "-n", "3", "-fg", "in", "3"]).leaves(&[("g000", b"a\nb\n"), ("g001", b"SEC 1\nc\nd\nSEC 2\ne\n")]).prints("4\n18\n"),
    ];
    check_rows("options", rows);
}

const OWN_HELP: &str = "\
usage: csplit [OPTION]... FILE PATTERN...
Cut FILE before the lines that each PATTERN names, into xx00, xx01, ...
FILE - is standard input.

  -n, --digits=N             at least N digits in a name instead of 2
  -s, -q, --quiet, --silent  print no sizes
  -k, --keep-files           keep the pieces after an error
  -z, --elide-empty-files    make no empty pieces
  -f, --prefix=PREFIX        start names with PREFIX instead of xx
      --suppress-matched     leave out the line at each cut
      --help                 print this text
      --version              print the tool's name

A PATTERN is a line number, /REGEXP/ or, to drop what comes before,
%REGEXP%. A number of lines after the expression, with + or -, moves
the cut. {N} repeats the pattern before it N times, and {*} for as long
as it matches.
";

/// Promise class: normative compatibility vector for the tool's own answers
/// where they differ from GNU's. Each comment says what GNU does. A later
/// change that closes a divergence changes its rows and the list in the
/// literate file.
#[test]
fn each_divergence_is_as_stated() {
    const HALVES: [&[u8]; 2] = [b"a\nb\n", b"SEC 1\nc\nd\nSEC 2\ne\n"];
    let no_option = |name: &str| format!("unsupported option '{name}'");
    let rows = vec![
        // GNU names the pieces with the format.
        row(&["-b", "%03d", "in", "3"]).fails(&[&no_option("-b")]),
        row(&["-sb%03d", "in", "3"]).fails(&[&no_option("-b")]),
        row(&["--suffix-format=%03d", "in", "3"]).fails(&[&no_option("--suffix-format")]),
        row(&["--suf", "%03d", "in", "3"]).fails(&[&no_option("--suffix-format")]),
        // GNU searches for both, and finds neither in this input.
        row(&["in", "/\\(a\\)\\1/"]).fails(&[
            "'/\\\\(a\\\\)\\\\1/': invalid regular expression: Back-references are not supported",
        ]),
        row(&["in", "/a\\{300\\}/"])
            .fails(&["'/a\\\\{300\\\\}/': invalid regular expression: Regular expression too big"]),
        // GNU says `Invalid back reference`.
        row(&["in", "/\\1/"])
            .fails(&["'/\\\\1/': invalid regular expression: Back-references are not supported"]),
        // GNU fails to make the first piece, whose name is too long.
        row(&["-n", "256", "in", "3"])
            .fails(&["invalid number: '256': more than the limit of 255"]),
        row(&["-n", "254", "in", "3"])
            .fails(&[&format!("xx{}: File name too long", "0".repeat(254))]),
        // GNU's sum overflows, and it prints `4`.
        row(&["in", "/SEC/+9223372036854775805"])
            .prints("22\n")
            .fails(&["'/SEC/+9223372036854775805': line number out of range"]),
        // GNU prints `4` and keeps the two lines before the match.
        row(&["-k", "in", "/SEC/+9223372036854775805"])
            .makes(&[INPUT])
            .prints("22\n")
            .fails(&["'/SEC/+9223372036854775805': line number out of range"]),
        // GNU is ended by SIGPIPE when it prints the sizes, and removes the
        // pieces.
        row(&["in", "3"])
            .into_a_pipe_without_a_reader()
            .makes(&HALVES)
            .fails(&[]),
        row(&["--version"]).prints("csplit (Ken examples)\n"),
        row(&["in", "--help", "x"]).prints(OWN_HELP),
    ];
    check_rows("divergences", rows);
}

/// Runs the tool through `ken run` in `dir`, through a shell that adds this
/// redirection, and returns its exit code and streams.
fn ken_run(dir: &Path, redirection: &str, args: &[&str]) -> (Option<i32>, String, String) {
    let out = tempfile::tempdir_in("/tmp").unwrap();
    let create = |name: &str| std::fs::File::create(out.path().join(name)).unwrap();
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

/// AC-2, through `ken run`. Promise class: normative compatibility vector (the
/// sizes are GNU's). A section starts at every hundredth line.
#[test]
fn ken_run_cuts_two_thousand_lines() {
    let outer = tempfile::tempdir_in("/tmp").unwrap();
    let dir = tempfile::tempdir_in(outer.path()).unwrap();
    let line = |number: usize| match number % 100 {
        0 => format!("SEC {number}\n"),
        _ => format!("line {number}\n"),
    };
    let input: String = (1..=2000).map(line).collect();
    std::fs::write(dir.path().join("in"), &input).unwrap();
    let sizes = "783\n899\n899\n899\n899\n899\n899\n899\n899\n899\n999\n999\n999\n999\n999\n999\n999\n999\n999\n999\n9\n";
    let ran = ken_run(dir.path(), "", &["in", "/SEC/", "{*}"]);
    assert_eq!(ran, (Some(0), sizes.into(), String::new()));
    let piece = |index| std::fs::read_to_string(dir.path().join(format!("xx{index:02}")));
    let pieces: Vec<String> = (0..21).map(|index| piece(index).unwrap()).collect();
    assert_eq!(pieces.concat(), input);
    assert!(pieces[1..].iter().all(|piece| piece.starts_with("SEC ")));
    // The pieces and the input, and nothing else.
    assert_eq!(tree(dir.path()).len(), pieces.len() + 1);
}

/// Promise class: normative compatibility vector. A piece whose name belongs to a pipe goes
/// into the pipe.
#[test]
fn ken_run_puts_a_piece_into_a_pipe() {
    let outer = tempfile::tempdir_in("/tmp").unwrap();
    let dir = tempfile::tempdir_in(outer.path()).unwrap();
    make(dir.path(), &File("in", b"a\nb\nc\n"));
    make(dir.path(), &Fifo("xx00"));
    // Without another end the tool would wait for one when it opens the pipe.
    let mut both_ends = std::fs::File::options();
    let pipe = dir.path().join("xx00");
    let mut both_ends = both_ends.read(true).write(true).open(pipe).unwrap();
    let ran = ken_run(dir.path(), "", &["in", "2"]);
    assert_eq!(ran, (Some(0), "2\n4\n".into(), String::new()));
    // One octet more, so that nothing waits if the pipe is empty.
    both_ends.write_all(b".").unwrap();
    let mut text = [0; 100];
    let length = both_ends.read(&mut text).unwrap();
    assert_eq!(&text[..length], b"a\n.");
    assert_eq!(std::fs::read(dir.path().join("xx01")).unwrap(), b"b\nc\n");
}

/// A divergence. Promise class: normative compatibility vector for the tool's
/// own answer. Standard input is closed. GNU makes the first piece, prints `0`,
/// and then fails with `read error: Bad file descriptor` and removes it.
#[test]
fn ken_run_reads_a_closed_standard_input_as_empty() {
    let outer = tempfile::tempdir_in("/tmp").unwrap();
    let dir = tempfile::tempdir_in(outer.path()).unwrap();
    let ran = ken_run(dir.path(), "<&-", &["-", "/x/", "{*}"]);
    assert_eq!(ran, (Some(0), "0\n".into(), String::new()));
    assert_eq!(tree(dir.path()), Tree::from([("xx00".into(), held(b""))]));
}
