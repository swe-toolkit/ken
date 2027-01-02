//! APP-COREUTILS-CHMOD: `examples/chmod/chmod.ken.md`, checked and run.
//!
//! The expected streams, exit codes and modes are what GNU coreutils 9.7 `chmod`
//! gave with `LC_ALL=C` for the same arguments and files, recorded as constants.
//! No test runs a `chmod` program. `each_divergence_is_as_stated` pins the tool's
//! own answers and says what GNU does.
//!
//! Every row runs in `root`, beside a folder `out` that links of `root` lead to.
//! It compares the kind and the mode of everything in both folders, so every row
//! also says that no other mode changed.
//!
//! A row test checks the tool once, forks, and runs the checked program in one
//! child for each row, on the real host, with the library function behind
//! `ken run`, as `cat_coreutils_rm.rs` does. The last tests go through `ken run`
//! itself.
#![cfg(target_os = "linux")]

#[path = "support/stated_root.rs"]
mod stated_root;

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::fs::{File, Permissions};
use std::io::Write;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{symlink, MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use ken_elaborator::modules::{discover_source_path, SourcePathKind};
use ken_elaborator::{ElabEnv, ElabResult, NumericLitVal};
use ken_interp::eval::{eval_checked, EvalStore, EvalVal, ListCharIds};
use ken_kernel::Decl;

#[cfg(target_arch = "x86_64")]
#[path = "support/name_swap.rs"]
mod name_swap;

use Output::{Full, Gone, Kept};
use Setup::{Dir, Fifo, Link};

// A whole `ken run` of this tool took 32 s on a busy shared machine. The
// watchdog leaves room for a shared CI runner.
const RUN: Duration = Duration::from_secs(600);

// One row in a forked child, without the checking. An entry costs about 0.1 s,
// and a directory 0.25 s.
const ROW: Duration = Duration::from_secs(240);

// The stack `ken run` gives its elaboration and evaluation thread
// (`CLI_ELABORATION_STACK_BYTES` in ken-cli's main.rs). Stated so that these
// rows run on what the command runs on, not on the harness's default.
const STACK: usize = 256 * 1024 * 1024;

const HELP: &str = "Try 'chmod --help' for more information.\n";

/// One thing in a row's folder, by its name relative to `root`, with its mode.
#[derive(Clone, Copy)]
enum Setup {
    Dir(&'static str, u32),
    File(&'static str, u32),
    Fifo(&'static str, u32),
    /// Where the link leads, and its name.
    Link(&'static str, &'static str),
}

/// What a row has if it does not say otherwise. The links in `d` lead out of
/// `d`, and two of them out of `root`.
const HELP_TEXT: [&str; 16] = [
    "usage: chmod [OPTION]... MODE[,MODE]... FILE...",
    "       chmod [OPTION]... OCTAL-MODE FILE...",
    "Set the permissions of each FILE to MODE.",
    "",
    "  -c, --changes           say what became of each mode that changed",
    "  -R, --recursive         change directories with all that is in them",
    "      --no-preserve-root  let -R change all of / (the default)",
    "      --preserve-root     keep -R from changing all of /",
    "  -f, --quiet             no message about a file that stays as it was",
    "      --silent            the same as --quiet",
    "  -v, --verbose           say what became of each mode",
    "      --help              print this text",
    "      --version           print the tool's name",
    "",
    "A MODE is a number such as 644, or [ugoa]...[-+=][rwxXst]... such as u+x,go-w,",
    "or an = with one of ugo behind it.",
];

const FIXTURE: [Setup; 24] = [
    Setup::File("f", 0o644),
    Setup::File("g", 0o600),
    Dir("d", 0o755),
    Setup::File("d/x", 0o644),
    Dir("d/s", 0o755),
    Setup::File("d/s/y", 0o640),
    Link("../o", "d/lf"),
    Link("../e", "d/ld"),
    Link("none", "d/dl"),
    Setup::File("o", 0o600),
    Dir("e", 0o700),
    Setup::File("e/i", 0o600),
    Link("f", "l"),
    Link("d", "ld"),
    Link("ld", "ll"),
    Link("none", "dl"),
    Link("dl", "ddl"),
    Link("loop", "loop"),
    Link("d/s", "pp"),
    Dir("../out", 0o755),
    Setup::File("../out/keep", 0o644),
    Dir("../out/sub", 0o755),
    Link("../out/keep", "of"),
    Link("../out", "od"),
];

/// A tree with one entry of each kind.
const SMALL: [Setup; 3] = [Dir("d", 0o755), Setup::File("d/x", 0o644), Link("d", "ld")];

/// The modes after `-R 700 d`.
const OPENED: [(&str, u32); 4] = [
    ("d", 0o700),
    ("d/s", 0o700),
    ("d/s/y", 0o700),
    ("d/x", 0o700),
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
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/chmod/chmod.ken.md")
}

/// One run, what it must print and return, and the modes it must leave.
struct Row {
    args: Vec<String>,
    setup: Vec<Setup>,
    output: Output,
    posix: bool,
    /// Where the row runs, if not in its own folder.
    at: Option<&'static str>,
    /// The mode that a new terminal has before the row and after it. `T` in the
    /// arguments and the streams stands for its name.
    terminal: Option<[u32; 2]>,
    walks: bool,
    code: i32,
    stdout: String,
    stderr: String,
    sets: Vec<(&'static str, u32)>,
}

/// A row with these arguments that ends with exit code 0, prints nothing and
/// changes nothing until it is told otherwise.
fn words(args: &[&str]) -> Row {
    Row {
        args: args.iter().map(|arg| (*arg).to_owned()).collect(),
        setup: FIXTURE.to_vec(),
        output: Kept,
        posix: false,
        at: None,
        terminal: None,
        walks: false,
        code: 0,
        stdout: String::new(),
        stderr: String::new(),
        sets: Vec::new(),
    }
}

/// As `words`, with a space between the arguments.
fn row(line: &str) -> Row {
    words(&line.split_whitespace().collect::<Vec<_>>())
}

impl Row {
    /// These files instead of `FIXTURE`.
    fn with(mut self, setup: &[Setup]) -> Row {
        self.setup = setup.to_vec();
        self
    }

    /// A tree `d` and a file `z`, where `d` and `d/s` have these modes.
    fn closed(self, top: u32, inner: u32) -> Row {
        self.with(&[
            Dir("d", top),
            Dir("d/s", inner),
            Setup::File("d/s/y", 0o640),
            Setup::File("d/x", 0o644),
            Setup::File("z", 0o600),
        ])
    }

    fn given(mut self, more: &[Setup]) -> Row {
        self.setup.extend(more);
        self
    }

    fn into(mut self, output: Output) -> Row {
        self.output = output;
        self
    }

    /// With `POSIXLY_CORRECT` in the environment.
    fn posixly(mut self) -> Row {
        self.posix = true;
        self
    }

    /// Runs in `/proc`, where nothing belongs to the user.
    fn in_proc(mut self) -> Row {
        self.at = Some("/proc");
        self
    }

    /// Runs in `/dev/pts`, where `T` is a terminal that the row opens itself, with
    /// the first mode. It must end with the second.
    fn on_terminal(mut self, before: u32, after: u32) -> Row {
        self.at = Some("/dev/pts");
        self.terminal = Some([before, after]);
        self
    }

    /// The modes that change, and what they become.
    fn sets(mut self, modes: &[(&'static str, u32)]) -> Row {
        self.sets = modes.to_vec();
        self
    }

    fn prints(mut self, lines: &[&str]) -> Row {
        self.stdout = lines.iter().map(|line| format!("{line}\n")).collect();
        self
    }

    /// As `prints`, for a walk through a directory. GNU goes through the entries
    /// of each directory in the order in which the host lists them, and an entry
    /// comes before what is in it. Another host lists them in another order, so
    /// GNU's lines are put into the order of this one before they are compared.
    fn walks(mut self, lines: &[&str]) -> Row {
        self.walks = true;
        self.prints(lines)
    }

    /// The `-v` lines of `-R 700` for `d` in `FIXTURE` under this name.
    fn opens(self, name: &str) -> Row {
        let prefix = format!("{}/", name.trim_end_matches('/'));
        let mut lines = vec![
            format!("mode of '{name}' changed from 0755 (rwxr-xr-x) to 0700 (rwx------)"),
            format!("mode of '{prefix}s' changed from 0755 (rwxr-xr-x) to 0700 (rwx------)"),
            format!("mode of '{prefix}s/y' changed from 0640 (rw-r-----) to 0700 (rwx------)"),
            format!("mode of '{prefix}x' changed from 0644 (rw-r--r--) to 0700 (rwx------)"),
        ];
        for link in ["dl", "ld", "lf"] {
            lines.push(format!(
                "neither symbolic link '{prefix}{link}' nor referent has been changed"
            ));
        }
        self.walks(&lines.iter().map(String::as_str).collect::<Vec<_>>())
    }

    /// Exit 1, with `chmod: ` and each of these messages.
    fn fails(mut self, messages: &[&str]) -> Row {
        self.code = 1;
        self.stderr = messages
            .iter()
            .map(|text| format!("chmod: {text}\n"))
            .collect();
        self
    }

    /// Exit 0, with `chmod: ` and this message.
    fn warns(mut self, message: &str) -> Row {
        self.stderr = format!("chmod: {message}\n");
        self
    }

    /// Exit 1, with `chmod: `, this message and GNU's `Try` line.
    fn misused(mut self, message: &str) -> Row {
        self.code = 1;
        self.stderr = format!("chmod: {message}\n{HELP}");
        self
    }
}

/// Makes everything open, and then gives the last made its mode first.
fn make(root: &Path, setup: &[Setup]) {
    for one in setup {
        match *one {
            Dir(name, _) => std::fs::create_dir(root.join(name)).unwrap(),
            Setup::File(name, _) => std::fs::write(root.join(name), "").unwrap(),
            Fifo(name, _) => {
                let made = Command::new("mkfifo").arg(root.join(name)).status();
                assert!(made.unwrap().success(), "mkfifo");
            }
            Link(target, name) => symlink(target, root.join(name)).unwrap(),
        }
    }
    for one in setup.iter().rev() {
        if let Dir(name, mode) | Setup::File(name, mode) | Fifo(name, mode) = *one {
            set_mode(&root.join(name), mode);
        }
    }
}

fn set_mode(path: &Path, mode: u32) {
    std::fs::set_permissions(path, Permissions::from_mode(mode)).unwrap();
}

/// Every name below the folder, with its mode and what it is.
type Tree = BTreeMap<String, (String, &'static str)>;

fn octal(mode: u32) -> String {
    format!("{:04o}", mode & 0o7777)
}

/// Reads the folder. It opens each directory for that, and leaves it open.
fn tree(root: &Path) -> Tree {
    let mut found = Tree::new();
    let mut pending = vec![root.to_owned()];
    while let Some(path) = pending.pop() {
        let metadata = std::fs::symlink_metadata(&path).unwrap();
        let kind = metadata.file_type();
        let held = if kind.is_dir() {
            set_mode(&path, 0o700);
            let entries = std::fs::read_dir(&path).unwrap();
            pending.extend(entries.map(|entry| entry.unwrap().path()));
            "a directory"
        } else if kind.is_symlink() {
            "a link"
        } else {
            "a file"
        };
        let name = path.strip_prefix(root).unwrap().to_str().unwrap();
        if !name.is_empty() {
            found.insert(name.to_owned(), (octal(metadata.mode()), held));
        }
    }
    found
}

/// What `tree` finds in a folder with this setup and these changes to it.
fn expected_tree(setup: &[Setup], sets: &[(&str, u32)]) -> Tree {
    let full = |name: &str| match name.strip_prefix("../") {
        Some(outside) => outside.to_owned(),
        None if name == "." => "root".to_owned(),
        None => format!("root/{name}"),
    };
    let mut tree = Tree::from([("root".to_owned(), (octal(0o755), "a directory"))]);
    for one in setup {
        let (name, mode, kind) = match *one {
            Dir(name, mode) => (name, mode, "a directory"),
            Setup::File(name, mode) | Fifo(name, mode) => (name, mode, "a file"),
            Link(_, name) => (name, 0o777, "a link"),
        };
        tree.insert(full(name), (octal(mode), kind));
    }
    for (name, mode) in sets {
        let entry = tree.get_mut(&full(name));
        entry.unwrap_or_else(|| panic!("no {name} to change")).0 = octal(*mode);
    }
    tree
}

/// The name that a line of `-v` or `-c` is about, without a slash at its end.
fn named(line: &str) -> Option<&str> {
    Some(line.split('\'').nth(1)?.trim_end_matches('/'))
}

/// Where a walk through `operands` comes to `name`: the operand, and then in each
/// directory on the way the place that the host gives the next one. The place of
/// a directory is less than that of anything in it.
fn place(name: &str, operands: &[String], root: &Path) -> Vec<usize> {
    let covers = |operand: &str| {
        let rest = name.strip_prefix(operand);
        rest.is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
    };
    let starts = operands.iter().map(|operand| operand.trim_end_matches('/'));
    let owners = starts.enumerate().filter(|(_, operand)| covers(operand));
    let owner = owners.max_by_key(|(_, operand)| operand.len());
    let (at, operand) = owner.unwrap_or((0, name));
    let mut place = vec![at];
    let mut directory = root.join(operand);
    for part in name[operand.len()..]
        .split('/')
        .filter(|part| !part.is_empty())
    {
        let mut entries = std::fs::read_dir(&directory).unwrap();
        let at = entries.position(|entry| entry.unwrap().file_name() == part);
        place.push(at.unwrap_or_else(|| panic!("{directory:?} has no {part}")));
        directory.push(part);
    }
    place
}

fn in_host_order(text: &str, operands: &[String], root: &Path) -> String {
    let mut lines: Vec<&str> = text.split_inclusive('\n').collect();
    lines.sort_by_cached_key(|line| named(line).map(|name| place(name, operands, root)));
    lines.concat()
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

/// A terminal that this process has just opened.
struct Terminal {
    _controller: OwnedFd,
    device: File,
    name: String,
}

impl Terminal {
    /// Its group must be one that the user is not in, so that the kernel drops the
    /// set-group-ID bit. Without such a group the row cannot be run.
    fn open(mode: u32) -> Terminal {
        let mut ends = [0; 2];
        let none = std::ptr::null_mut();
        // SAFETY: `ends` has room for the two descriptors, and the call may be told
        // nothing else. Each descriptor then has one owner.
        let [controller, device] = unsafe {
            let made = libc::openpty(&mut ends[0], &mut ends[1], none, none.cast(), none.cast());
            assert_eq!(made, 0, "openpty: {}", std::io::Error::last_os_error());
            ends.map(|end| OwnedFd::from_raw_fd(end))
        };
        let device = File::from(device);
        let path = std::fs::read_link(format!("/proc/self/fd/{}", device.as_raw_fd())).unwrap();
        let name = path.strip_prefix("/dev/pts").expect("a terminal device");
        let group = device.metadata().unwrap().gid();
        let mut groups = vec![0; 65536];
        // SAFETY: `groups` has room for the number of groups that the call is told,
        // and the other two calls take nothing.
        let (count, own, user) = unsafe {
            let count = libc::getgroups(groups.len() as i32, groups.as_mut_ptr());
            (count, libc::getegid(), libc::geteuid())
        };
        groups.truncate(usize::try_from(count).expect("getgroups"));
        assert!(
            user != 0 && group != own && !groups.contains(&group),
            "NOT RUN: the user may set the set-group-ID bit of a new terminal \
             (user {user}, group {group})"
        );
        device
            .set_permissions(Permissions::from_mode(mode))
            .unwrap();
        Terminal {
            _controller: controller,
            name: name.to_str().unwrap().to_owned(),
            device,
        }
    }

    /// The text with the name in the place of `T`.
    fn named(&self, text: &str) -> String {
        text.replace("'T'", &format!("'{}'", self.name))
    }

    fn mode(&self) -> String {
        octal(self.device.metadata().unwrap().mode())
    }
}

/// The writing end of a new pipe that nobody reads.
fn unread_pipe() -> std::io::Result<OwnedFd> {
    let mut ends = [0; 2];
    // SAFETY: the call writes two descriptors to `ends`.
    if unsafe { libc::pipe(ends.as_mut_ptr()) } != 0 {
        return Err(std::io::Error::last_os_error());
    }
    // SAFETY: both descriptors are new and owned by nothing else. The reading
    // end closes here.
    let [_, writing] = ends.map(|end| unsafe { OwnedFd::from_raw_fd(end) });
    Ok(writing)
}

/// Runs `main` of the checked program for `row` in this forked child, whose
/// standard streams and working directory it replaces.
fn run_row(
    program: Program,
    row: &Row,
    args: &[String],
    root: &Path,
    out: &Path,
) -> Result<i32, String> {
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
    let root = row.at.map_or(root, Path::new);
    std::env::set_current_dir(root).map_err(text)?;
    let mut environment = vec![(b"LC_ALL".to_vec(), b"C".to_vec())];
    if row.posix {
        environment.push((b"POSIXLY_CORRECT".to_vec(), b"1".to_vec()));
    }
    let arguments: Vec<Vec<u8>> = args.iter().map(|arg| arg.clone().into()).collect();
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

fn differing_rows(name: &str, rows: &[Row]) -> Vec<String> {
    let started = Instant::now();
    let program = checked_tool();
    eprintln!("{name}: checked: {:?}", started.elapsed());
    let mut failures = Vec::new();
    let mut longest = Duration::ZERO;
    for row in rows {
        let dir = tempfile::tempdir_in("/tmp").unwrap();
        let out = tempfile::tempdir_in("/tmp").unwrap();
        let root = dir.path().join("root");
        std::fs::create_dir(&root).unwrap();
        make(&root, &row.setup);
        set_mode(&root, 0o755);
        let expected_tree = expected_tree(&row.setup, &row.sets);
        let terminal = row.terminal.map(|[before, _]| Terminal::open(before));
        let mut args = row.args.clone();
        if let Some(terminal) = &terminal {
            for arg in args.iter_mut().filter(|arg| *arg == "T") {
                arg.clone_from(&terminal.name);
            }
        }
        let args = &args;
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
                run_row(program, row, args, &root, out.path())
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
        if ended != Some(0) || !read("error").is_empty() {
            failures.push(format!("{args:?}: {ended:?}: {}", read("error")));
            continue;
        }
        let expected = (row.code.to_string(), row.stdout.clone(), row.stderr.clone());
        let expected = if let (Some(terminal), Some([_, after])) = (&terminal, row.terminal) {
            if terminal.mode() != octal(after) {
                failures.push(format!("{args:?}\n  left mode {}", terminal.mode()));
            }
            let named = |text: &str| terminal.named(text);
            (expected.0, named(&expected.1), named(&expected.2))
        } else if row.walks {
            // `tree` has opened every directory.
            let ordered = |text: &str| in_host_order(text, args, &root);
            (expected.0, ordered(&expected.1), ordered(&expected.2))
        } else {
            expected
        };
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

/// AC-1. Promise class: normative compatibility vector (the mode a file gets, and
/// what GNU says about it).
#[test]
fn modes_match_gnu() {
    check_rows(
        "modes",
        vec![
            row("644 f"),
            row("u+x f").sets(&[("f", 0o744)]),
            row("-v u+x f")
                .sets(&[("f", 0o744)])
                .prints(&["mode of 'f' changed from 0644 (rw-r--r--) to 0744 (rwxr--r--)"]),
            row("-v 7 f")
                .sets(&[("f", 0o7)])
                .prints(&["mode of 'f' changed from 0644 (rw-r--r--) to 0007 (------rwx)"]),
            row("-c u+w f"),
            row("-c go-r f")
                .sets(&[("f", 0o600)])
                .prints(&["mode of 'f' changed from 0644 (rw-r--r--) to 0600 (rw-------)"]),
            row("a=rX f d").sets(&[("d", 0o555), ("f", 0o444)]),
            row("u=g f").sets(&[("f", 0o444)]),
            row("u+rwx,g=rx,o= f").sets(&[("f", 0o750)]),
            row("000 l").sets(&[("f", 0o0)]),
            row("-v 1777 d")
                .sets(&[("d", 0o1777)])
                .prints(&["mode of 'd' changed from 0755 (rwxr-xr-x) to 1777 (rwxrwxrwt)"]),
            row("-v 0 g")
                .sets(&[("g", 0o0)])
                .prints(&["mode of 'g' changed from 0600 (rw-------) to 0000 (---------)"]),
            row("u+s,o+t f").sets(&[("f", 0o5644)]),
            row("u+u-w f").sets(&[("f", 0o444)]),
            row("-v 644 f nope")
                .prints(&[
                    "mode of 'f' retained as 0644 (rw-r--r--)",
                    "'nope' could not be accessed",
                ])
                .fails(&["cannot access 'nope': No such file or directory"]),
            row("-v 07777 f")
                .sets(&[("f", 0o7777)])
                .prints(&["mode of 'f' changed from 0644 (rw-r--r--) to 7777 (rwsrwsrwt)"]),
            row("-v 00000 f d")
                .sets(&[("d", 0o0), ("f", 0o0)])
                .prints(&[
                    "mode of 'f' changed from 0644 (rw-r--r--) to 0000 (---------)",
                    "mode of 'd' changed from 0755 (rwxr-xr-x) to 0000 (---------)",
                ]),
            row("-Rc go-r d")
                .sets(&[
                    ("d", 0o711),
                    ("d/s", 0o711),
                    ("d/s/y", 0o600),
                    ("d/x", 0o600),
                ])
                .walks(&[
                    "mode of 'd' changed from 0755 (rwxr-xr-x) to 0711 (rwx--x--x)",
                    "mode of 'd/s' changed from 0755 (rwxr-xr-x) to 0711 (rwx--x--x)",
                    "mode of 'd/s/y' changed from 0640 (rw-r-----) to 0600 (rw-------)",
                    "mode of 'd/x' changed from 0644 (rw-r--r--) to 0600 (rw-------)",
                ]),
            row("u=rwx,go= f").sets(&[("f", 0o700)]),
            row("-v +111 f")
                .sets(&[("f", 0o755)])
                .prints(&["mode of 'f' changed from 0644 (rw-r--r--) to 0755 (rwxr-xr-x)"]),
            row("-v +7,-1,=644 f").prints(&["mode of 'f' retained as 0644 (rw-r--r--)"]),
            row("755 d").with(&[Dir("d", 0o2755)]),
            row("00755 d")
                .sets(&[("d", 0o755)])
                .with(&[Dir("d", 0o2755)]),
            row("-v 0755 d")
                .prints(&["mode of 'd' retained as 2755 (rwxr-sr-x)"])
                .with(&[Dir("d", 0o2755)]),
            row("-v =755 d")
                .sets(&[("d", 0o755)])
                .prints(&["mode of 'd' changed from 2755 (rwxr-sr-x) to 0755 (rwxr-xr-x)"])
                .with(&[Dir("d", 0o2755)]),
            row("-v 4755 d")
                .sets(&[("d", 0o6755)])
                .prints(&["mode of 'd' changed from 2755 (rwxr-sr-x) to 6755 (rwsr-sr-x)"])
                .with(&[Dir("d", 0o2755)]),
            row("a=rx d")
                .sets(&[("d", 0o2555)])
                .with(&[Dir("d", 0o2755)]),
            row("g-s d").sets(&[("d", 0o755)]).with(&[Dir("d", 0o2755)]),
            row("644 nope").fails(&["cannot access 'nope': No such file or directory"]),
            row("-f 644 nope").fails(&[]),
            row("+007 f").sets(&[("f", 0o647)]),
            row("-Rv 700 d ld").sets(&OPENED).walks(&[
                "mode of 'd' changed from 0755 (rwxr-xr-x) to 0700 (rwx------)",
                "neither symbolic link 'd/ld' nor referent has been changed",
                "neither symbolic link 'd/lf' nor referent has been changed",
                "mode of 'd/s' changed from 0755 (rwxr-xr-x) to 0700 (rwx------)",
                "mode of 'd/s/y' changed from 0640 (rw-r-----) to 0700 (rwx------)",
                "neither symbolic link 'd/dl' nor referent has been changed",
                "mode of 'd/x' changed from 0644 (rw-r--r--) to 0700 (rwx------)",
                "mode of 'ld' retained as 0700 (rwx------)",
                "neither symbolic link 'ld/ld' nor referent has been changed",
                "neither symbolic link 'ld/lf' nor referent has been changed",
                "mode of 'ld/s' retained as 0700 (rwx------)",
                "mode of 'ld/s/y' retained as 0700 (rwx------)",
                "neither symbolic link 'ld/dl' nor referent has been changed",
                "mode of 'ld/x' retained as 0700 (rwx------)",
            ]),
            row("-R u+x ld").sets(&[("d/s/y", 0o740), ("d/x", 0o744)]),
            row("-v g+s d")
                .sets(&[("d", 0o2755)])
                .prints(&["mode of 'd' changed from 0755 (rwxr-xr-x) to 2755 (rwxr-sr-x)"]),
            row("755 d").sets(&[("d", 0o755)]).with(&[Dir("d", 0o1777)]),
            row("0755 d")
                .sets(&[("d", 0o755)])
                .with(&[Dir("d", 0o1777)]),
            row("-v 600 p")
                .sets(&[("p", 0o600)])
                .prints(&["mode of 'p' changed from 0644 (rw-r--r--) to 0600 (rw-------)"])
                .with(&[Fifo("p", 0o644)]),
        ],
    );
}

/// APP-COREUTILS-CHMOD-TWO-DIFFERENCES AC-1. Promise class: normative compatibility
/// vector. The kernel drops the set-group-ID bit of a file in a group that the user
/// is not in, and GNU looks at the file again to see whether anything changed. The
/// file is a terminal of the row's own.
#[test]
fn a_bit_that_the_kernel_drops_is_reported_as_gnu_does() {
    let changed = |change: &str| format!("mode of 'T' changed from {change}");
    check_rows(
        "dropped bits",
        vec![
            row("-c 2620 T").on_terminal(0o620, 0o620),
            row("-v 2620 T")
                .on_terminal(0o620, 0o620)
                .prints(&["mode of 'T' retained as 2620 (rw--wS---)"]),
            row("2620 T").on_terminal(0o620, 0o620),
            row("-v +s T")
                .on_terminal(0o620, 0o4620)
                .prints(&[&changed("0620 (rw--w----) to 6620 (rwS-wS---)")]),
            row("-c 2640 T")
                .on_terminal(0o620, 0o640)
                .prints(&[&changed("0620 (rw--w----) to 2640 (rw-r-S---)")]),
            row("-c 2620 T")
                .on_terminal(0o4620, 0o620)
                .prints(&[&changed("4620 (rwS-w----) to 2620 (rw--wS---)")]),
            row("-c 6620 T").on_terminal(0o4620, 0o4620),
            row("-v 620 T")
                .on_terminal(0o620, 0o620)
                .prints(&["mode of 'T' retained as 0620 (rw--w----)"]),
        ],
    );
}

/// APP-COREUTILS-CHMOD-TWO-DIFFERENCES. Promise class: normative compatibility
/// vector. `d/here` leads to `d`, so nobody can go through it once `d` may not be
/// searched, and GNU's second look at it fails. GNU looks again only where it has
/// something to say, and only after a change to one of the first three bits.
#[test]
fn a_second_look_that_fails_is_reported_as_gnu_does() {
    let here = [Link(".", "d/here")];
    let unseen = "getting new attributes of 'd/here': Permission denied";
    let retained = "mode of 'd/here' retained as 1600 (rw------T)";
    let closed = [("d", 0o1600)];
    check_rows(
        "second looks",
        vec![
            row("-v 1600 d/here")
                .given(&here)
                .sets(&closed)
                .prints(&[retained])
                .warns(unseen),
            row("-c 1600 d/here")
                .given(&here)
                .sets(&closed)
                .warns(unseen),
            row("-fv 1600 d/here")
                .given(&here)
                .sets(&closed)
                .prints(&[retained]),
            row("1600 d/here").given(&here).sets(&closed),
            row("-v 600 d/here")
                .given(&here)
                .sets(&[("d", 0o600)])
                .prints(&["mode of 'd/here' changed from 0755 (rwxr-xr-x) to 0600 (rw-------)"]),
            row("-v 1600 l")
                .sets(&[("f", 0o1600)])
                .prints(&["mode of 'l' changed from 0644 (rw-r--r--) to 1600 (rw------T)"]),
            // The message comes after the last lost line, so its reason is gone.
            row("-c 1600 f d/here")
                .given(&here)
                .into(Full)
                .sets(&[("f", 0o1600), ("d", 0o1600)])
                .fails(&[unseen, "write error"]),
        ],
    );
}

/// RT-FS-CHANGE-MODE-OF-THE-ENTRY AC-4. Promise class: normative compatibility
/// vector. `d/.` looks into `d`, so the look at it fails if `d` may not be searched,
/// and nothing is changed; the second look fails if the change closes `d`. `d/` is
/// the entry `d`, which needs neither.
#[test]
fn a_last_dot_needs_a_directory_that_may_be_searched() {
    let changed = |name: &str, change: &str| format!("mode of '{name}' changed from {change}");
    let closes = "0755 (rwxr-xr-x) to 1600 (rw------T)";
    let unseen = "getting new attributes of 'd/.': Permission denied";
    let refused = "cannot access 'd/.': Permission denied";
    check_rows(
        "a last dot",
        vec![
            row("-v 1600 d/")
                .sets(&[("d", 0o1600)])
                .prints(&[&changed("d/", closes)]),
            row("-v 1600 d/.")
                .sets(&[("d", 0o1600)])
                .prints(&["mode of 'd/.' retained as 1600 (rw------T)"])
                .warns(unseen),
            row("-c 1600 d/.").sets(&[("d", 0o1600)]).warns(unseen),
            row("1600 d/.").sets(&[("d", 0o1600)]),
            row("700 d/.").closed(0, 0o755).fails(&[refused]),
            row("-R 755 d/.").closed(0, 0o755).fails(&[refused]),
            row("-v 700 d/.")
                .closed(0o600, 0o755)
                .prints(&["'d/.' could not be accessed"])
                .fails(&[refused]),
            row("-f 700 d/.").closed(0, 0o755).fails(&[]),
            row("700 ld/.")
                .closed(0, 0o755)
                .given(&[Link("d", "ld")])
                .fails(&["cannot access 'ld/.': Permission denied"]),
            row("-v 700 d/")
                .closed(0, 0o755)
                .sets(&[("d", 0o700)])
                .prints(&[&changed("d/", "0000 (---------) to 0700 (rwx------)")]),
        ],
    );
}

/// APP-COREUTILS-CHMOD-TWO-DIFFERENCES AC-2. Promise class: normative compatibility
/// vector. GNU gives these modes under each of the umasks 022, 077 and 777. `f` has
/// 6755 before, and `d` 3755.
#[test]
fn clauses_that_the_umask_cannot_change_match_gnu() {
    let rows = [
        ("+t f d", 0o7755, 0o3755),
        ("-t f d", 0o6755, 0o2755),
        ("+s f d", 0o6755, 0o7755),
        ("-s f d", 0o755, 0o1755),
        ("+st f d", 0o7755, 0o7755),
        ("= f d", 0o0, 0o2000),
        ("=s f d", 0o6000, 0o6000),
        ("=t f d", 0o1000, 0o3000),
        ("+ f d", 0o6755, 0o3755),
        ("- f d", 0o6755, 0o3755),
        ("-- -t f d", 0o6755, 0o2755),
        ("+t+s f d", 0o7755, 0o7755),
        ("=st,u+x f d", 0o7100, 0o7100),
    ];
    let row = |(args, file, directory)| {
        row(args)
            .with(&[Setup::File("f", 0o6755), Dir("d", 0o3755)])
            .sets(&[("f", file), ("d", directory)])
    };
    check_rows("without a class", rows.map(row).into());
}

/// AC-1. Promise class: normative compatibility vector (the modes GNU refuses).
#[test]
fn invalid_modes_match_gnu() {
    check_rows(
        "invalid modes",
        vec![
            row("9 f").misused("invalid mode: '9'"),
            row("u+q f").misused("invalid mode: 'u+q'"),
            words(&["", "f"]).misused("invalid mode: ''"),
            row("l+x f").misused("invalid mode: 'l+x'"),
            row("77777 f").misused("invalid mode: '77777'"),
            row("u f").misused("invalid mode: 'u'"),
            row("644,u+x f").misused("invalid mode: '644,u+x'"),
            row("u+x, f").misused("invalid mode: 'u+x,'"),
            row(",u+x f").misused("invalid mode: ',u+x'"),
            row("u+7 f").misused("invalid mode: 'u+7'"),
            row("a+x+7 f").misused("invalid mode: 'a+x+7'"),
            row("+7+x f").misused("invalid mode: '+7+x'"),
            row("a=ur f").misused("invalid mode: 'a=ur'"),
            row("it's f").misused("invalid mode: 'it\\'s'"),
            words(&["a\tb", "f"]).misused("invalid mode: 'a\\tb'"),
            row("17777 f").misused("invalid mode: '17777'"),
            row("=17777 f").misused("invalid mode: '=17777'"),
            row("u+x,,g+x f").misused("invalid mode: 'u+x,,g+x'"),
            row("-v 9 nope").misused("invalid mode: '9'"),
            row("+x, f").misused("invalid mode: '+x,'"),
            row("-a f").misused("invalid mode: '-a'"),
            row("-vr f").misused("invalid mode: '-vr'"),
            row("-7 -c7 f").misused("invalid mode: '-7,-c7'"),
            row("-, f").misused("invalid mode: '-,'"),
            row("-7u f").misused("invalid mode: '-7u'"),
            row("-a-x f").misused("invalid mode: '-a-x'"),
        ],
    );
}

/// AC-1. Promise class: normative compatibility vector (which arguments are
/// options, which are a mode, and which are files).
#[test]
fn options_match_gnu() {
    check_rows(
        "options",
        vec![
            row("").misused("missing operand"),
            row("644").misused("missing operand after '644'"),
            row("-v").misused("missing operand"),
            row("-f 7").misused("missing operand after '7'"),
            row("--").misused("missing operand"),
            row("-- 7").misused("missing operand after '7'"),
            row("-7").misused("missing operand"),
            row("-q f").misused("invalid option -- 'q'"),
            row("-vq f").misused("invalid option -- 'q'"),
            row("-8 f").misused("invalid option -- '8'"),
            row("-v-7 f").misused("invalid option -- '-'"),
            row("--foo 7 f").misused("unrecognized option '--foo'"),
            row("-v -7 f")
                .sets(&[("f", 0o640)])
                .prints(&["mode of 'f' changed from 0644 (rw-r--r--) to 0640 (rw-r-----)"]),
            row("-v -044 f")
                .sets(&[("f", 0o600)])
                .prints(&["mode of 'f' changed from 0644 (rw-r--r--) to 0600 (rw-------)"]),
            row("-v -7 -1 f")
                .sets(&[("f", 0o640)])
                .prints(&["mode of 'f' changed from 0644 (rw-r--r--) to 0640 (rw-r-----)"]),
            row("-v u+x -7 f")
                .sets(&[("f", 0o640)])
                .prints(&[
                    "'u+x' could not be accessed",
                    "mode of 'f' changed from 0644 (rw-r--r--) to 0640 (rw-r-----)",
                ])
                .fails(&["cannot access 'u+x': No such file or directory"]),
            row("-v f -7 g").sets(&[("f", 0o640)]).prints(&[
                "mode of 'f' changed from 0644 (rw-r--r--) to 0640 (rw-r-----)",
                "mode of 'g' retained as 0600 (rw-------)",
            ]),
            row("-v -7 -- -7 f")
                .sets(&[("f", 0o640)])
                .prints(&[
                    "'-7' could not be accessed",
                    "mode of 'f' changed from 0644 (rw-r--r--) to 0640 (rw-r-----)",
                ])
                .fails(&["cannot access '-7': No such file or directory"]),
            row("-v -7 - f")
                .sets(&[("f", 0o640)])
                .prints(&[
                    "'-' could not be accessed",
                    "mode of 'f' changed from 0644 (rw-r--r--) to 0640 (rw-r-----)",
                ])
                .fails(&["cannot access '-': No such file or directory"]),
            row("-v -0,u+x f")
                .sets(&[("f", 0o744)])
                .prints(&["mode of 'f' changed from 0644 (rw-r--r--) to 0744 (rwxr--r--)"]),
            row("-v 7 f -- -R")
                .sets(&[("f", 0o7)])
                .walks(&[
                    "mode of 'f' changed from 0644 (rw-r--r--) to 0007 (------rwx)",
                    "'-R' could not be accessed",
                ])
                .fails(&["cannot access '-R': No such file or directory"]),
            row("-c -v 644 f").prints(&["mode of 'f' retained as 0644 (rw-r--r--)"]),
            row("-v -c 644 f"),
            row("-vc 7 f")
                .sets(&[("f", 0o7)])
                .prints(&["mode of 'f' changed from 0644 (rw-r--r--) to 0007 (------rwx)"]),
            row("-cv 644 f").prints(&["mode of 'f' retained as 0644 (rw-r--r--)"]),
            row("-vv 7 f")
                .sets(&[("f", 0o7)])
                .prints(&["mode of 'f' changed from 0644 (rw-r--r--) to 0007 (------rwx)"]),
            row("-f 9 f").misused("invalid mode: '9'"),
            row("-f -q f").misused("invalid option -- 'q'"),
            row("-fv 7 nope")
                .prints(&["'nope' could not be accessed"])
                .fails(&[]),
            row("-Rv -- 7 f")
                .sets(&[("f", 0o7)])
                .prints(&["mode of 'f' changed from 0644 (rw-r--r--) to 0007 (------rwx)"]),
            row("-v -- -7 f")
                .sets(&[("f", 0o640)])
                .prints(&["mode of 'f' changed from 0644 (rw-r--r--) to 0640 (rw-r-----)"]),
            row("7 f -v")
                .sets(&[("f", 0o7)])
                .prints(&["mode of 'f' changed from 0644 (rw-r--r--) to 0007 (------rwx)"]),
            row("-v 7 it's")
                .prints(&["\"it's\" could not be accessed"])
                .fails(&["cannot access \"it's\": No such file or directory"]),
            words(&["7", "a b"]).fails(&["cannot access 'a b': No such file or directory"]),
            words(&["7", "a\tb"]).fails(&["cannot access 'a'$'\\t''b': No such file or directory"]),
            words(&["7", ""]).fails(&["cannot access '': No such file or directory"]),
            words(&["-v", "7", "", "f"])
                .sets(&[("f", 0o7)])
                .prints(&[
                    "'' could not be accessed",
                    "mode of 'f' changed from 0644 (rw-r--r--) to 0007 (------rwx)",
                ])
                .fails(&["cannot access '': No such file or directory"]),
            // The first operand ends the options.
            row("7 f -v").posixly().sets(&[("f", 0o7)]).fails(&[NO_V]),
            row("7 -v f").posixly().sets(&[("f", 0o7)]).fails(&[NO_V]),
            row("-v 7 f -- g")
                .posixly()
                .sets(&[("f", 0o7), ("g", 0o7)])
                .prints(&[
                    "mode of 'f' changed from 0644 (rw-r--r--) to 0007 (------rwx)",
                    "'--' could not be accessed",
                    "mode of 'g' changed from 0600 (rw-------) to 0007 (------rwx)",
                ])
                .fails(&["cannot access '--': No such file or directory"]),
            row("f -7 g").posixly().misused("invalid mode: 'f'"),
        ],
    );
}

/// Promise class: normative compatibility vector. MEASURED: long and shortened names, what is
/// wrong with one, and modes among the options. CLAIMED: options are read as GNU reads them. THE
/// GAP: the options that the tool refuses, which are in `each_divergence_is_as_stated`.
#[test]
fn long_names_and_modes_among_the_options_match_gnu() {
    let changed = "mode of 'f' changed from 0644 (rw-r--r--) to 0600 (rw-------)";
    let told = |line: &str| row(line).sets(&[("f", 0o600)]).prints(&[changed]);
    let silent = |line: &str| row(line).sets(&[("f", 0o600)]);
    check_rows(
        "long names",
        vec![
            told("--verbose 600 f"),
            told("--verb 600 f"),
            told("--c 600 f"),
            told("600 --changes f"),
            silent("--pres 600 f"),
            silent("--no-pres 600 f"),
            silent("--rec 600 f"),
            row("--quiet 600 nope").fails(&[]),
            row("--s 600 nope").fails(&[]),
            row("--r 600 f")
                .misused("option '--r' is ambiguous; possibilities: '--recursive' '--reference'"),
            row("--ver 600 f")
                .misused("option '--ver' is ambiguous; possibilities: '--verbose' '--version'"),
            row("--=x").misused(
                "option '--=x' is ambiguous; possibilities: '--changes' '--dereference' \
                 '--recursive' '--no-dereference' '--no-preserve-root' '--preserve-root' \
                 '--quiet' '--reference' '--silent' '--verbose' '--help' '--version'",
            ),
            row("--preserve-root=x 600 f")
                .misused("option '--preserve-root' doesn't allow an argument"),
            row("--ref").misused("option '--reference' requires an argument"),
            // The whole argument is the mode, and a wrong letter counts only before its own.
            row("-va-w f").misused("invalid mode: '-va-w'"),
            row("-Ha-w f").misused("invalid mode: '-Ha-w'"),
            row("-7q f").misused("invalid mode: '-7q'"),
            row("-q7 f").misused("invalid option -- 'q'"),
            // A wrong option further on comes before a wrong mode.
            row("-7q f --foo").misused("unrecognized option '--foo'"),
            row("-v -- -v f").misused("invalid mode: '-v'"),
            row("f -7 -- -v").sets(&[("f", 0o640)]).fails(&[NO_V]),
        ],
    );
}

const NO_V: &str = "cannot access '-v': No such file or directory";

/// AC-1. Promise class: normative compatibility vector (operands that are links,
/// trees or missing).
#[test]
fn operands_match_gnu() {
    let long = "n".repeat(256);
    check_rows(
        "operands",
        vec![
            row("-Rv 700 d").sets(&OPENED).opens("d"),
            row("-R 700 d").sets(&OPENED),
            row("-Rc 700 d").sets(&OPENED).walks(&[
                "mode of 'd' changed from 0755 (rwxr-xr-x) to 0700 (rwx------)",
                "mode of 'd/s' changed from 0755 (rwxr-xr-x) to 0700 (rwx------)",
                "mode of 'd/s/y' changed from 0640 (rw-r-----) to 0700 (rwx------)",
                "mode of 'd/x' changed from 0644 (rw-r--r--) to 0700 (rwx------)",
            ]),
            row("-Rv 700 ld").sets(&OPENED).opens("ld"),
            row("-Rv 700 ll").sets(&OPENED).opens("ll"),
            row("-v 700 ll")
                .sets(&[("d", 0o700)])
                .prints(&["mode of 'll' changed from 0755 (rwxr-xr-x) to 0700 (rwx------)"]),
            row("-Rv 700 l")
                .sets(&[("f", 0o700)])
                .prints(&["mode of 'l' changed from 0644 (rw-r--r--) to 0700 (rwx------)"]),
            row("-Rv 700 dl")
                .prints(&["'dl' could not be accessed"])
                .fails(&["cannot operate on dangling symlink 'dl'"]),
            row("-v 700 dl")
                .prints(&["'dl' could not be accessed"])
                .fails(&["cannot operate on dangling symlink 'dl'"]),
            row("-c 700 dl").fails(&["cannot operate on dangling symlink 'dl'"]),
            row("-f 700 dl").fails(&[]),
            row("-fv 700 dl")
                .prints(&["'dl' could not be accessed"])
                .fails(&[]),
            row("700 ddl").fails(&["cannot operate on dangling symlink 'ddl'"]),
            row("-v 700 loop")
                .prints(&["'loop' could not be accessed"])
                .fails(&["cannot access 'loop': Too many levels of symbolic links"]),
            row("-Rv 700 ld/").sets(&OPENED).opens("ld/"),
            row("-Rv 700 d//").sets(&OPENED).opens("d/"),
            row("-v 700 l/")
                .prints(&["'l/' could not be accessed"])
                .fails(&["cannot access 'l/': Not a directory"]),
            row("-v 700 dl/")
                .prints(&["'dl/' could not be accessed"])
                .fails(&["cannot access 'dl/': No such file or directory"]),
            row("-v 700 pp/y")
                .sets(&[("d/s/y", 0o700)])
                .prints(&["mode of 'pp/y' changed from 0640 (rw-r-----) to 0700 (rwx------)"]),
            row("-Rv 700 d/.").sets(&OPENED).opens("d/."),
            row("-Rv 700 ./d").sets(&OPENED).opens("./d"),
            row("-v 700 d///x")
                .sets(&[("d/x", 0o700)])
                .prints(&["mode of 'd///x' changed from 0644 (rw-r--r--) to 0700 (rwx------)"]),
            row("-v 700 nope/x")
                .prints(&["'nope/x' could not be accessed"])
                .fails(&["cannot access 'nope/x': No such file or directory"]),
            row("-c 700 nope").fails(&["cannot access 'nope': No such file or directory"]),
            row("-Rfv 700 nope")
                .prints(&["'nope' could not be accessed"])
                .fails(&[]),
            row("-v 700 f/")
                .prints(&["'f/' could not be accessed"])
                .fails(&["cannot access 'f/': Not a directory"]),
            row("-v 700 f/x")
                .prints(&["'f/x' could not be accessed"])
                .fails(&["cannot access 'f/x': Not a directory"]),
            row("-R 700 d nope e")
                .sets(&[
                    ("d", 0o700),
                    ("d/s", 0o700),
                    ("d/s/y", 0o700),
                    ("d/x", 0o700),
                    ("e/i", 0o700),
                ])
                .fails(&["cannot access 'nope': No such file or directory"]),
            row("-v 700 loop/x")
                .prints(&["'loop/x' could not be accessed"])
                .fails(&["cannot access 'loop/x': Too many levels of symbolic links"]),
            row("-v 700 l/x")
                .prints(&["'l/x' could not be accessed"])
                .fails(&["cannot access 'l/x': Not a directory"]),
            row(&format!("-v 700 {long}"))
                .prints(&[&format!("'{long}' could not be accessed")])
                .fails(&[&format!("cannot access '{long}': File name too long")]),
            row("-v 700 d d").sets(&[("d", 0o700)]).prints(&[
                "mode of 'd' changed from 0755 (rwxr-xr-x) to 0700 (rwx------)",
                "mode of 'd' retained as 0700 (rwx------)",
            ]),
            row("-Rv 700 d d/x")
                .with(&SMALL)
                .sets(&[("d", 0o700), ("d/x", 0o700)])
                .prints(&[
                    "mode of 'd' changed from 0755 (rwxr-xr-x) to 0700 (rwx------)",
                    "mode of 'd/x' changed from 0644 (rw-r--r--) to 0700 (rwx------)",
                    "mode of 'd/x' retained as 0700 (rwx------)",
                ]),
            row("-v 755 .").prints(&["mode of '.' retained as 0755 (rwxr-xr-x)"]),
            row("-v 755 ./").prints(&["mode of './' retained as 0755 (rwxr-xr-x)"]),
            row("-Rv u+r .").with(&SMALL).walks(&[
                "mode of '.' retained as 0755 (rwxr-xr-x)",
                "mode of './d' retained as 0755 (rwxr-xr-x)",
                "mode of './d/x' retained as 0644 (rw-r--r--)",
                "neither symbolic link './ld' nor referent has been changed",
            ]),
            row("-R u+r ."),
        ],
    );
}

/// RT-FS-CHANGE-MODE-OF-THE-ROOT AC-3. Promise class: normative compatibility vector.
/// The working directory is an operand like any other, under each of its names. GNU
/// reads it after the change, so it stops where the change has closed it.
#[test]
fn the_working_directory_matches_gnu() {
    let here = [Link(".", "here"), Link("..", "d/up")];
    let changed =
        |name: &str, to: &str| format!("mode of '{name}' changed from 0755 (rwxr-xr-x) to {to}");
    let open = "0700 (rwx------)";
    let missed = "'.' could not be accessed";
    let unread = "cannot read directory '.': Permission denied";
    check_rows(
        "the working directory",
        vec![
            row("700 .").sets(&[(".", 0o700)]),
            row("-v 700 ./")
                .sets(&[(".", 0o700)])
                .prints(&[&changed("./", open)]),
            row("-c 711 ./.")
                .sets(&[(".", 0o711)])
                .prints(&[&changed("./.", "0711 (rwx--x--x)")]),
            row("-v 1700 .")
                .sets(&[(".", 0o1700)])
                .prints(&[&changed(".", "1700 (rwx-----T)")]),
            row("-v 000 .")
                .sets(&[(".", 0)])
                .prints(&[&changed(".", "0000 (---------)")]),
            row("000 . d")
                .sets(&[(".", 0)])
                .fails(&["cannot access 'd': Permission denied"]),
            row("-v 700 here")
                .given(&here)
                .sets(&[(".", 0o700)])
                .prints(&[&changed("here", open)]),
            row("-v 700 d/up")
                .given(&here)
                .sets(&[(".", 0o700)])
                .prints(&[&changed("d/up", open)]),
            row("-v 1600 here")
                .given(&here)
                .sets(&[(".", 0o1600)])
                .prints(&["mode of 'here' retained as 1600 (rw------T)"])
                .warns("getting new attributes of 'here': Permission denied"),
            row("-Rv 700 .")
                .with(&SMALL)
                .sets(&[(".", 0o700), ("d", 0o700), ("d/x", 0o700)])
                .walks(&[
                    &changed(".", open),
                    &changed("./d", open),
                    "mode of './d/x' changed from 0644 (rw-r--r--) to 0700 (rwx------)",
                    "neither symbolic link './ld' nor referent has been changed",
                ]),
            row("-R go= .")
                .with(&SMALL)
                .sets(&[(".", 0o700), ("d", 0o700), ("d/x", 0o600)]),
            row("-Rv 600 .")
                .sets(&[(".", 0o600)])
                .prints(&[&changed(".", "0600 (rw-------)"), missed])
                .fails(&[unread]),
            row("-Rv u-r .")
                .sets(&[(".", 0o355)])
                .prints(&[&changed(".", "0355 (-wxr-xr-x)"), missed])
                .fails(&[unread]),
            row("-R 000 .").sets(&[(".", 0)]).fails(&[unread]),
        ],
    );
}

/// AC-4. Promise class: normative compatibility vector (GNU changes a directory
/// before it reads it, so a tree can be opened from the top, and is closed at the
/// top).
#[test]
fn a_tree_that_cannot_be_entered_matches_gnu() {
    check_rows(
        "closed trees",
        vec![
            row("-Rv u-rx d")
                .sets(&[("d", 0o255)])
                .walks(&[
                    "mode of 'd' changed from 0755 (rwxr-xr-x) to 0255 (-w-r-xr-x)",
                    "'d' could not be accessed",
                ])
                .fails(&["cannot read directory 'd': Permission denied"])
                .closed(0o755, 0o755),
            row("-R u-rx d")
                .sets(&[("d", 0o255)])
                .fails(&["cannot read directory 'd': Permission denied"])
                .closed(0o755, 0o755),
            row("-Rv u-r d")
                .sets(&[("d", 0o355)])
                .walks(&[
                    "mode of 'd' changed from 0755 (rwxr-xr-x) to 0355 (-wxr-xr-x)",
                    "'d' could not be accessed",
                ])
                .fails(&["cannot read directory 'd': Permission denied"])
                .closed(0o755, 0o755),
            row("-Rv u-x d")
                .sets(&[("d", 0o655)])
                .walks(&[
                    "mode of 'd' changed from 0755 (rwxr-xr-x) to 0655 (rw-r-xr-x)",
                    "'d/s' could not be accessed",
                    "'d/x' could not be accessed",
                ])
                .fails(&[
                    "cannot access 'd/s': Permission denied",
                    "cannot access 'd/x': Permission denied",
                ])
                .closed(0o755, 0o755),
            row("-Rv u-w d")
                .sets(&[
                    ("d", 0o555),
                    ("d/s", 0o555),
                    ("d/s/y", 0o440),
                    ("d/x", 0o444),
                ])
                .walks(&[
                    "mode of 'd' changed from 0755 (rwxr-xr-x) to 0555 (r-xr-xr-x)",
                    "mode of 'd/s' changed from 0755 (rwxr-xr-x) to 0555 (r-xr-xr-x)",
                    "mode of 'd/s/y' changed from 0640 (rw-r-----) to 0440 (r--r-----)",
                    "mode of 'd/x' changed from 0644 (rw-r--r--) to 0444 (r--r--r--)",
                ])
                .closed(0o755, 0o755),
            row("-Rfv 000 d z")
                .sets(&[("d", 0o0), ("z", 0o0)])
                .walks(&[
                    "mode of 'd' changed from 0755 (rwxr-xr-x) to 0000 (---------)",
                    "'d' could not be accessed",
                    "mode of 'z' changed from 0600 (rw-------) to 0000 (---------)",
                ])
                .fails(&[])
                .closed(0o755, 0o755),
            row("-Rf 000 d z")
                .sets(&[("d", 0o0), ("z", 0o0)])
                .fails(&[])
                .closed(0o755, 0o755),
            row("-Rc 000 d z")
                .sets(&[("d", 0o0), ("z", 0o0)])
                .walks(&[
                    "mode of 'd' changed from 0755 (rwxr-xr-x) to 0000 (---------)",
                    "mode of 'z' changed from 0600 (rw-------) to 0000 (---------)",
                ])
                .fails(&["cannot read directory 'd': Permission denied"])
                .closed(0o755, 0o755),
            row("-Rv u+rx d z")
                .sets(&[
                    ("d", 0o500),
                    ("d/s", 0o500),
                    ("d/s/y", 0o740),
                    ("d/x", 0o744),
                    ("z", 0o700),
                ])
                .walks(&[
                    "mode of 'd' changed from 0000 (---------) to 0500 (r-x------)",
                    "mode of 'd/s' changed from 0000 (---------) to 0500 (r-x------)",
                    "mode of 'd/s/y' changed from 0640 (rw-r-----) to 0740 (rwxr-----)",
                    "mode of 'd/x' changed from 0644 (rw-r--r--) to 0744 (rwxr--r--)",
                    "mode of 'z' changed from 0600 (rw-------) to 0700 (rwx------)",
                ])
                .closed(0o0, 0o0),
            row("-Rv g+r d z")
                .sets(&[("d", 0o40), ("z", 0o640)])
                .walks(&[
                    "mode of 'd' changed from 0000 (---------) to 0040 (---r-----)",
                    "'d' could not be accessed",
                    "mode of 'z' changed from 0600 (rw-------) to 0640 (rw-r-----)",
                ])
                .fails(&["cannot read directory 'd': Permission denied"])
                .closed(0o0, 0o0),
            row("-R u+rx d")
                .sets(&[
                    ("d", 0o500),
                    ("d/s", 0o500),
                    ("d/s/y", 0o740),
                    ("d/x", 0o744),
                ])
                .closed(0o0, 0o0),
            row("-v g+r d/x")
                .prints(&["'d/x' could not be accessed"])
                .fails(&["cannot access 'd/x': Permission denied"])
                .closed(0o0, 0o0),
            row("-fv g+r d/x")
                .prints(&["'d/x' could not be accessed"])
                .fails(&[])
                .closed(0o0, 0o0),
            row("-R u=rwx d")
                .sets(&[
                    ("d", 0o700),
                    ("d/s", 0o700),
                    ("d/s/y", 0o740),
                    ("d/x", 0o744),
                ])
                .closed(0o0, 0o0),
            row("-Rv g+r d z")
                .sets(&[("d", 0o440), ("z", 0o640)])
                .walks(&[
                    "mode of 'd' changed from 0400 (r--------) to 0440 (r--r-----)",
                    "'d/s' could not be accessed",
                    "'d/x' could not be accessed",
                    "mode of 'z' changed from 0600 (rw-------) to 0640 (rw-r-----)",
                ])
                .fails(&[
                    "cannot access 'd/s': Permission denied",
                    "cannot access 'd/x': Permission denied",
                ])
                .closed(0o400, 0o755),
            row("-Rv g+r d/s")
                .prints(&["'d/s' could not be accessed"])
                .fails(&["cannot access 'd/s': Permission denied"])
                .closed(0o400, 0o755),
            row("-Rv g+r d z")
                .sets(&[("d", 0o140), ("z", 0o640)])
                .walks(&[
                    "mode of 'd' changed from 0100 (--x------) to 0140 (--xr-----)",
                    "'d' could not be accessed",
                    "mode of 'z' changed from 0600 (rw-------) to 0640 (rw-r-----)",
                ])
                .fails(&["cannot read directory 'd': Permission denied"])
                .closed(0o100, 0o755),
            row("-v g+r d/x")
                .prints(&["mode of 'd/x' retained as 0644 (rw-r--r--)"])
                .closed(0o100, 0o755),
            row("-Rv g+r d z")
                .sets(&[("d/s", 0o40), ("z", 0o640)])
                .walks(&[
                    "mode of 'd' retained as 0755 (rwxr-xr-x)",
                    "mode of 'd/s' changed from 0000 (---------) to 0040 (---r-----)",
                    "'d/s' could not be accessed",
                    "mode of 'd/x' retained as 0644 (rw-r--r--)",
                    "mode of 'z' changed from 0600 (rw-------) to 0640 (rw-r-----)",
                ])
                .fails(&["cannot read directory 'd/s': Permission denied"])
                .closed(0o755, 0o0),
            row("-Rc g+r d z")
                .sets(&[("d/s", 0o40), ("z", 0o640)])
                .walks(&[
                    "mode of 'd/s' changed from 0000 (---------) to 0040 (---r-----)",
                    "mode of 'z' changed from 0600 (rw-------) to 0640 (rw-r-----)",
                ])
                .fails(&["cannot read directory 'd/s': Permission denied"])
                .closed(0o755, 0o0),
            row("-Rf g+r d z")
                .sets(&[("d/s", 0o40), ("z", 0o640)])
                .fails(&[])
                .closed(0o755, 0o0),
            row("-Rv g+r d z")
                .sets(&[("d/s", 0o440), ("z", 0o640)])
                .walks(&[
                    "mode of 'd' retained as 0755 (rwxr-xr-x)",
                    "mode of 'd/s' changed from 0400 (r--------) to 0440 (r--r-----)",
                    "'d/s/y' could not be accessed",
                    "mode of 'd/x' retained as 0644 (rw-r--r--)",
                    "mode of 'z' changed from 0600 (rw-------) to 0640 (rw-r-----)",
                ])
                .fails(&["cannot access 'd/s/y': Permission denied"])
                .closed(0o755, 0o400),
            row("-R u+x d")
                .sets(&[
                    ("d", 0o700),
                    ("d/s", 0o700),
                    ("d/s/y", 0o740),
                    ("d/x", 0o744),
                ])
                .closed(0o600, 0o600),
            row("-Rv u+r d")
                .sets(&[("d", 0o700), ("d/s", 0o700)])
                .walks(&[
                    "mode of 'd' changed from 0300 (-wx------) to 0700 (rwx------)",
                    "mode of 'd/s' changed from 0300 (-wx------) to 0700 (rwx------)",
                    "mode of 'd/s/y' retained as 0640 (rw-r-----)",
                    "mode of 'd/x' retained as 0644 (rw-r--r--)",
                ])
                .closed(0o300, 0o300),
        ],
    );
}

/// AC-3. Promise class: durable invariant. A tree has links to files and
/// directories outside it, in the same folder and in another. `chmod -R` leaves
/// what they lead to as it is. GNU gives the same lines.
#[test]
fn nothing_behind_a_link_in_a_tree_is_changed() {
    const LINKS: [Setup; 5] = [
        Link("../../out/keep", "d/of"),
        Link("../../out", "d/od"),
        Link("../../../out/sub", "d/s/os"),
        Link("../../e", "d/s/le"),
        Link("..", "d/s/up"),
    ];
    let left = |name: &str| format!("neither symbolic link '{name}' nor referent has been changed");
    let kept: Vec<String> = [
        "d/dl", "d/ld", "d/lf", "d/od", "d/of", "d/s/le", "d/s/os", "d/s/up",
    ]
    .map(left)
    .into();
    let mut lines = vec![
        "mode of 'd' changed from 0755 (rwxr-xr-x) to 0700 (rwx------)",
        "mode of 'd/s' changed from 0755 (rwxr-xr-x) to 0700 (rwx------)",
        "mode of 'd/s/y' changed from 0640 (rw-r-----) to 0700 (rwx------)",
        "mode of 'd/x' changed from 0644 (rw-r--r--) to 0700 (rwx------)",
    ];
    lines.extend(kept.iter().map(String::as_str));
    check_rows(
        "links in a tree",
        vec![
            row("-R 700 d").given(&LINKS).sets(&OPENED),
            row("-Rv 700 d").given(&LINKS).sets(&OPENED).walks(&lines),
            row("-R a+rwx d").given(&LINKS).sets(&[
                ("d", 0o777),
                ("d/s", 0o777),
                ("d/s/y", 0o777),
                ("d/x", 0o777),
            ]),
        ],
    );
}

/// RT-FS-CHANGE-MODE-OF-THE-ENTRY AC-2. Promise class: durable invariant.
///
/// MEASURED: the streams, the exit code and all modes when an entry of the tree and
/// a link that leads out of the tree change places right after the tool's look at the
/// entry. The swap is made at a system call of the host, so no row depends on time.
/// CLAIMED: `-R` changes nothing behind a link, whenever the link came, and does not
/// walk through it. THE GAP: a directory above the entry that becomes a link is
/// followed, as the tool's page says.
#[cfg(target_arch = "x86_64")]
#[test]
fn an_entry_that_becomes_a_link_is_left_alone() {
    // The file, and a directory with something in it.
    for (name, setup) in [
        (
            "a",
            &[
                Dir("d", 0o755),
                Setup::File("d/a", 0o644),
                Setup::File("keep", 0o640),
                Link("../keep", "swapped"),
            ][..],
        ),
        (
            "s",
            &[
                Dir("d", 0o755),
                Dir("d/s", 0o755),
                Setup::File("d/s/y", 0o644),
                Dir("other", 0o750),
                Setup::File("other/y", 0o640),
                Link("../other", "swapped"),
            ][..],
        ),
    ] {
        let dir = tempfile::tempdir_in("/tmp").unwrap();
        let root = dir.path().join("root");
        std::fs::create_dir(&root).unwrap();
        set_mode(&root, 0o755);
        make(&root, setup);
        let swap = format!(
            r#"static int seen;
               if (call == SYS_openat && !strcmp(path, "{name}") && !seen++) swap("d/{name}", "swapped");"#
        );
        let library = name_swap::functions("", &swap);
        let ran = ken_run_with(&root, "", &["-Rv", "700", "d"], Some(&library));
        let told = format!(
            "mode of 'd' changed from 0755 (rwxr-xr-x) to 0700 (rwx------)\n\
             neither symbolic link 'd/{name}' nor referent has been changed\n"
        );
        assert_eq!(ran, (Some(0), told, String::new()), "{name}");
        // The two names have changed places, and only `d` has another mode.
        let inside = format!("root/d/{name}");
        let mut expected = Tree::new();
        for (place, about) in expected_tree(setup, &[("d", 0o700)]) {
            let now = match place.strip_prefix(&inside) {
                Some(rest) => format!("root/swapped{rest}"),
                None if place == "root/swapped" => inside.clone(),
                None => place,
            };
            expected.insert(now, about);
        }
        let seen = tree(dir.path());
        assert!(
            seen == expected,
            "{name}: {}",
            differences(&seen, &expected)
        );
    }
}

/// RT-FS-CHANGE-MODE-OF-THE-ENTRY. Promise class: normative compatibility vector for
/// the tool's own answer. The host's answer for a link is also that of a file system
/// without modes. GNU takes every entry for a link there, says so under `-v` alone and
/// exits 0.
#[cfg(target_arch = "x86_64")]
#[test]
fn a_file_system_without_modes_is_reported() {
    let setup = [Dir("d", 0o755), Setup::File("d/x", 0o644)];
    let dir = tempfile::tempdir_in("/tmp").unwrap();
    let root = dir.path().join("root");
    std::fs::create_dir(&root).unwrap();
    set_mode(&root, 0o755);
    make(&root, &setup);
    let library = name_swap::functions("if (gives_mode) answer = EOPNOTSUPP;", "");
    let ran = ken_run_with(&root, "", &["-R", "700", "d"], Some(&library));
    let refused =
        |name: &str| format!("chmod: changing permissions of '{name}': Operation not supported\n");
    let told = [refused("d"), refused("d/x")].concat();
    assert_eq!(ran, (Some(1), String::new(), told));
    let seen = tree(dir.path());
    assert_eq!(seen, expected_tree(&setup, &[]));
}

/// Promise class: normative compatibility vector (a file of somebody else cannot
/// be changed, not even to the mode it has, and a directory of somebody else is
/// still walked). Needs a user that is not root.
#[test]
fn files_of_somebody_else_match_gnu() {
    let denied = |name: &str| format!("changing permissions of '{name}': Operation not permitted");
    let (version, epoll) = (denied("version"), denied("sys/fs/epoll"));
    let watches = denied("sys/fs/epoll/max_user_watches");
    check_rows("files of somebody else", vec![
        row("-v 444 version")
            .in_proc()
            .prints(&["failed to change mode of 'version' from 0444 (r--r--r--) to 0444 (r--r--r--)"])
            .fails(&[&version]),
        row("-c 444 version").in_proc().fails(&[&version]),
        row("-f 444 version").in_proc().fails(&[]),
        row("-Rv u+r sys/fs/epoll")
            .in_proc()
            .prints(&[
                "failed to change mode of 'sys/fs/epoll' from 0555 (r-xr-xr-x) to 0555 (r-xr-xr-x)",
                "failed to change mode of 'sys/fs/epoll/max_user_watches' from 0644 (rw-r--r--) to 0644 (rw-r--r--)",
            ])
            .fails(&[&epoll, &watches]),
    ]);
}

/// Promise class: normative compatibility vector (GNU changes everything, and
/// knows why a write failed only if no message followed the last lost line).
#[test]
fn a_lost_line_is_reported_as_gnu_does() {
    let nope = "cannot access 'nope': No such file or directory";
    let why = "write error: No space left on device";
    let f = [("f", 0o7)];
    let both = [("f", 0o7), ("g", 0o7)];
    check_rows(
        "lost lines",
        vec![
            row("-v 7 f").into(Full).sets(&f).fails(&[why]),
            row("-c 7 f").into(Full).sets(&f).fails(&[why]),
            row("-c 644 f").into(Full),
            row("7 f").into(Full).sets(&f),
            row("-v 7 nope").into(Full).fails(&[nope, why]),
            row("-c 7 nope f").into(Full).sets(&f).fails(&[nope, why]),
            row("-c 7 f nope")
                .into(Full)
                .sets(&f)
                .fails(&[nope, "write error"]),
            row("-c 7 f nope g")
                .into(Full)
                .sets(&both)
                .fails(&[nope, why]),
            row("-fc 7 f nope").into(Full).sets(&f).fails(&[why]),
            row("-v 9 f").into(Full).misused("invalid mode: '9'"),
        ],
    );
}

/// APP-COREUTILS-ABSOLUTE-PATHS, AC-1. Promise class: normative compatibility vector. Operands
/// through `..` and links that lead out of the working directory.
#[test]
fn paths_that_lead_anywhere_match_gnu() {
    let far = [
        ("../out", 0o700),
        ("../out/keep", 0o700),
        ("../out/sub", 0o700),
    ];
    check_rows(
        "ways",
        vec![
            row("700 d/../f").sets(&[("f", 0o700)]),
            // The working directory, after it was closed.
            row("-v 000 . .")
                .sets(&[(".", 0)])
                .prints(&[
                    "mode of '.' changed from 0755 (rwxr-xr-x) to 0000 (---------)",
                    "'.' could not be accessed",
                ])
                .fails(&["cannot access '.': Permission denied"]),
            row("-c 1600 .")
                .sets(&[(".", 0o1600)])
                .warns("getting new attributes of '.': Permission denied"),
            row("700 ../root/f od/../root/g").sets(&[("f", 0o700), ("g", 0o700)]),
            row("-v 600 of")
                .sets(&[("../out/keep", 0o600)])
                .prints(&["mode of 'of' changed from 0644 (rw-r--r--) to 0600 (rw-------)"]),
            row("640 ../out/keep").sets(&[("../out/keep", 0o640)]),
            row("700 od").sets(&[("../out", 0o700)]),
            row("700 od/keep").sets(&[("../out/keep", 0o700)]),
            row("-R 700 ../out").sets(&far),
            row("-Rv 700 od").sets(&far).walks(&[
                "mode of 'od' changed from 0755 (rwxr-xr-x) to 0700 (rwx------)",
                "mode of 'od/keep' changed from 0644 (rw-r--r--) to 0700 (rwx------)",
                "mode of 'od/sub' changed from 0755 (rwxr-xr-x) to 0700 (rwx------)",
            ]),
            row("700 ../none").fails(&["cannot access '../none': No such file or directory"]),
            row("--no-preserve-root 700 f").sets(&[("f", 0o700)]),
        ],
    );
}

/// The accepted divergences. Promise class: normative compatibility vector for
/// the tool's own answers. The comments say what GNU does.
#[test]
fn each_divergence_is_as_stated() {
    let mut rows = vec![
        // GNU is ended by SIGPIPE, and prints nothing either.
        row("-v 7 f g")
            .into(Gone)
            .sets(&[("f", 0o7), ("g", 0o7)])
            .fails(&[]),
        // GNU has texts of its own.
        row("--vers -q").prints(&["chmod (Ken examples)"]),
        row("-v --help").prints(&HELP_TEXT),
    ];
    // Without `u`, `g`, `o` or `a`, GNU leaves the bits of the umask alone. The
    // tool names the first action that depends on them, and changes nothing.
    for (args, action) in [
        ("+x f", "+x"),
        ("=r f", "=r"),
        ("=X f", "=X"),
        ("+u f", "+u"),
        ("+xt f", "+xt"),
        ("+t-w f", "-w"),
        ("u+r,+x f", "+x"),
        ("+x-w,=r f", "+x"),
        ("+X+7 f", "+X"),
        ("-R +rX d", "+rX"),
        ("-x f", "-x"),
        ("-v -rwx f nope", "-rwx"),
        ("-7 -w f", "-w"),
        ("-- -w f", "-w"),
    ] {
        rows.push(row(args).fails(&[&format!(
            "'{action}' depends on the umask, which is unknown here; \
             write 'a{action}' to ignore it"
        )]));
    }
    // GNU obeys all of these.
    for letter in ['h', 'H', 'L', 'P'] {
        let message = format!("unsupported option '-{letter}'");
        rows.push(row(&format!("-v{letter} 700 f")).fails(&[&message]));
    }
    for (given, option) in [
        ("--reference=g", "--reference"),
        // The value is no mode.
        ("--ref -w", "--reference"),
        ("--de", "--dereference"),
        ("--no-d", "--no-dereference"),
    ] {
        let message = format!("unsupported option '{option}'");
        rows.push(row(&format!("{given} 700 f")).fails(&[&message]));
    }
    check_rows("divergences", rows);
}

/// GNU's answers for every clause with one action: a line has the modes that 0000,
/// 0644, 0755 and 7777 become, for a file and then for a directory, and the
/// clauses that do it. A clause has any of `u`, `g` and `o`, or `a`; a sign; and
/// any of `rwxXst`, in this order, or one of `u`, `g` and `o`. GNU gave the same
/// for `a` with any other letters beside it as for `a` alone, and for `s` and `t`
/// without a letter before the sign.
const MODES: &str = include_str!("fixtures/chmod_modes.tsv");

/// The clause that `MODES` has in the place of this one.
fn listed(clause: &str) -> String {
    let (who, action) = clause.split_at(clause.find(['+', '-', '=']).unwrap());
    let who = if who.is_empty() || who.contains('a') || who == "ugo" {
        "a"
    } else {
        who
    };
    format!("{who}{action}")
}

/// The subsets of the letters, each in the order of the letters.
fn subsets(letters: &str) -> Vec<String> {
    let mut all = vec![String::new()];
    for letter in letters.chars() {
        let more: Vec<String> = all.iter().map(|some| format!("{some}{letter}")).collect();
        all.extend(more);
    }
    all
}

/// Reads a mode and applies it with the functions that the tool imports, without the host.
const READER: &str = r#"
import Data.Filesystem.ModeChange (all_bits, no_bits)

import Data.Filesystem.ModeText (ModeTriple)

const no_three : ModeTriple = MkModeTriple False False False

fn answers (clauses : List Bytes) : Bytes =
  match clauses {
    Nil ↦ b"";
    Cons clause rest ↦
      bytes_concat
        (match read_mode clause {
          NoMode ↦ b"invalid";
          ModeActions limited actions ↦
            match limited {
              Some _ ↦ b"needs the umask";
              None ↦ bytes_concat (four_modes False actions) (four_modes True actions)
            }
        })
        (bytes_concat b"\n" (answers rest))
  }

fn four_modes (directory : Bool) (actions : List Action) : Bytes =
  bytes_concat
    (bytes_concat
      (one_mode directory actions no_bits)
      (one_mode directory actions
        (MkModeBits
          no_three
          (MkModeTriple True True False)
          (MkModeTriple True False False)
          (MkModeTriple True False False))))
    (bytes_concat
      (one_mode directory actions
        (MkModeBits
          no_three
          (MkModeTriple True True True)
          (MkModeTriple True False True)
          (MkModeTriple True False True)))
      (one_mode directory actions all_bits))

fn one_mode (directory : Bool) (actions : List Action) (mode : ModeBits) : Bytes =
  bytes_concat (mode_octal (changed_mode directory actions mode)) b" "
"#;

/// AC-2 for `+`. Promise class: normative compatibility vector. The mode reader is
/// asked without a host, about every clause and each of the eight files. For a
/// clause that depends on the umask it must say so, which is the tool's own. There is
/// one test for each sign, since all clauses in one took 276 s, and CI stops a
/// test at 360 s.
#[test]
fn the_mode_reader_matches_gnu_for_every_clause_that_adds() {
    compare_clauses("+");
}

/// AC-2 for `-`, as above. Promise class: normative compatibility vector.
#[test]
fn the_mode_reader_matches_gnu_for_every_clause_that_removes() {
    compare_clauses("-");
}

/// AC-2 for `=`, as above. Promise class: normative compatibility vector.
#[test]
fn the_mode_reader_matches_gnu_for_every_clause_that_assigns() {
    compare_clauses("=");
}

fn compare_clauses(sign: &'static str) {
    let worker = std::thread::Builder::new().stack_size(STACK);
    let compared = worker.spawn(move || differing_clauses(sign)).unwrap();
    let wrong = compared.join().expect("the clauses were compared");
    assert!(
        wrong.is_empty(),
        "{} clauses:\n{}",
        wrong.len(),
        wrong.join("\n")
    );
}

fn differing_clauses(sign: &str) -> Vec<String> {
    let started = Instant::now();
    let mut gnu: BTreeMap<&str, Vec<u32>> = BTreeMap::new();
    for line in MODES.lines() {
        let (modes, clauses) = line.split_once('\t').unwrap();
        let modes: Vec<u32> = modes
            .split(' ')
            .map(|mode| u32::from_str_radix(mode, 8).unwrap())
            .collect();
        for clause in clauses.split(' ') {
            gnu.insert(clause, modes.clone());
        }
    }
    let mut clauses = Vec::new();
    for who in subsets("ugoa") {
        for gift in subsets("rwxXst")
            .iter()
            .map(String::as_str)
            .chain(["u", "g", "o"])
        {
            clauses.push(format!("{who}{sign}{gift}"));
        }
    }
    assert_eq!(clauses.len(), 16 * 67);
    let (mut env, _) = checked_tool();
    let mut source = READER.to_owned();
    for (at, chunk) in clauses.chunks(CHUNK).enumerate() {
        let list = chunk
            .iter()
            .rev()
            .fold("(Nil Bytes)".to_owned(), |rest, clause| {
                format!("(Cons Bytes b\"{clause}\" {rest})")
            });
        writeln!(source, "\nconst chunk_{at} : Bytes = answers {list}").unwrap();
    }
    env.elaborate_file(&source).expect("the questions check");
    let mut store = store(&env);
    let mut wrong = Vec::new();
    for (at, chunk) in clauses.chunks(CHUNK).enumerate() {
        let Some(Decl::Transparent { body, ty, .. }) =
            env.env.lookup(env.globals[&format!("chunk_{at}")])
        else {
            panic!("chunk_{at} has no body");
        };
        let answer = eval_checked(body, ty, &env.env, &mut store);
        let Ok(EvalVal::Bytes(answer)) = answer else {
            panic!("chunk_{at}: {answer:?}");
        };
        let answer = String::from_utf8(answer).unwrap();
        assert_eq!(answer.lines().count(), chunk.len());
        for (clause, seen) in chunk.iter().zip(answer.lines()) {
            let modes = &gnu[listed(clause).as_str()];
            let depends =
                clause.starts_with(sign) && clause.contains(['r', 'w', 'x', 'X', 'u', 'g', 'o']);
            let expected = if depends {
                "needs the umask".to_owned()
            } else {
                modes.iter().map(|mode| format!("{mode:o} ")).collect()
            };
            if seen != expected {
                wrong.push(format!("{clause}: gave {seen}, expected {expected}"));
            }
        }
    }
    eprintln!(
        "{} clauses with {sign}: {:?}",
        clauses.len(),
        started.elapsed()
    );
    wrong
}

const CHUNK: usize = 45;

fn store(env: &ElabEnv) -> EvalStore {
    let mut store = EvalStore::for_prelude(&env.prelude_env);
    for (id, literal) in &env.num_values {
        let value = match literal {
            NumericLitVal::Int(n) => EvalVal::from(n.clone()),
            NumericLitVal::Float(f) => EvalVal::Float(*f),
            NumericLitVal::Float32(f) => EvalVal::Float32(*f),
            NumericLitVal::Decimal { coeff, exp } => {
                ken_interp::decimal_value(env.prelude_env.mkdecimalpair_id, coeff.clone(), *exp)
            }
            NumericLitVal::Str(s) => EvalVal::Str(s.clone()),
            NumericLitVal::Bytes(b) => EvalVal::Bytes(b.clone()),
        };
        store.num_values.insert(*id, value);
    }
    store.list_char_ids = Some(ListCharIds {
        nil_id: env.prelude_env.nil_id,
        cons_id: env.prelude_env.cons_id,
    });
    store
}

/// Runs the tool through `ken run` in `dir`, through a shell that adds this
/// redirection, and returns its exit code and streams.
fn ken_run(dir: &Path, redirection: &str, args: &[&str]) -> (Option<i32>, String, String) {
    ken_run_with(dir, redirection, args, None)
}

/// As `ken_run`, with the C functions of `library` before those of the C library.
fn ken_run_with(
    dir: &Path,
    redirection: &str,
    args: &[&str],
    library: Option<&str>,
) -> (Option<i32>, String, String) {
    ken_run_at_root(dir, redirection, args, library, Path::new("/"))
}

/// As `ken_run_with`. A library of `support/stated_root.rs` takes `root` for `/`.
fn ken_run_at_root(
    dir: &Path,
    redirection: &str,
    args: &[&str],
    library: Option<&str>,
    root: &Path,
) -> (Option<i32>, String, String) {
    let out = tempfile::tempdir_in("/tmp").unwrap();
    let create = |name: &str| File::create(out.path().join(name)).unwrap();
    let mut command = Command::new("/bin/sh");
    command
        .args(["-c", &format!("exec \"$@\" {redirection}"), "sh"])
        .arg(env!("CARGO_BIN_EXE_ken"))
        .arg("run")
        .arg(tool())
        .arg("--")
        .args(args)
        .current_dir(dir)
        .env_remove("RUST_MIN_STACK")
        .env("STATED_ROOT", root)
        .stdin(Stdio::null())
        .stdout(create("stdout"))
        .stderr(create("stderr"));
    if let Some(functions) = library {
        let (source, built) = (out.path().join("lib.c"), out.path().join("lib.so"));
        let start = "#define _GNU_SOURCE\n#include <errno.h>\n#include <fcntl.h>\n\
                     #include <stdio.h>\n#include <unistd.h>\n";
        std::fs::write(&source, format!("{start}{functions}")).unwrap();
        let mut cc = Command::new("cc");
        cc.args(["-shared", "-fPIC", "-o"]).arg(&built).arg(&source);
        assert!(cc.status().unwrap().success(), "compile lib.c");
        command.env("LD_PRELOAD", built);
    }
    let started = Instant::now();
    let mut child = command.spawn().expect("spawn ken run");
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

/// AC-1 and AC-3, through `ken run`. Promise class: normative compatibility
/// vector.
///
/// MEASURED: the order of the lines for a directory with 13 entries against the
/// order in which the host lists them. The row tests compare the lines of every
/// walk in the same way. CLAIMED: the order is GNU's. GNU `chmod -Rv` gave exactly
/// the host's order for eight trees on tmpfs and seven on ext4, of 2 to 10,001
/// entries in a directory and up to four levels. THE GAP: the eighth on ext4, a
/// directory of 10,001 entries, a stated divergence.
#[test]
fn ken_run_changes_a_tree_in_the_order_of_the_host() {
    let dir = tempfile::tempdir_in("/tmp").unwrap();
    let root = dir.path().join("root");
    std::fs::create_dir(&root).unwrap();
    make(&root, &FIXTURE);
    set_mode(&root, 0o755);
    let names = [
        "d/n1", "d/n2", "d/n3", "d/n4", "d/n5", "d/n6", "d/n7", "d/n8",
    ];
    for name in names {
        std::fs::write(root.join(name), "").unwrap();
    }
    make(&root, &[Link("../../out", "d/od")]);
    let entries = std::fs::read_dir(root.join("d")).unwrap();
    let host: Vec<String> = entries
        .map(|entry| format!("d/{}", entry.unwrap().file_name().to_str().unwrap()))
        .collect();
    let (code, stdout, stderr) = ken_run(&root, "", &["-Rv", "go=", "d"]);
    assert_eq!((code, stderr.as_str()), (Some(0), ""), "{stdout}");
    let told: Vec<&str> = stdout.lines().filter_map(named).collect();
    let inner = |name: &&str| *name != "d" && *name != "d/s/y";
    let entries: Vec<&str> = told.iter().copied().filter(inner).collect();
    assert_eq!(told[0], "d");
    assert_eq!(entries, host);
    let mut sets = vec![
        ("d", 0o700),
        ("d/s", 0o700),
        ("d/s/y", 0o600),
        ("d/x", 0o600),
    ];
    sets.extend(names.map(|name| (name, 0o600)));
    let mut setup = FIXTURE.to_vec();
    setup.extend(names.map(|name| Setup::File(name, 0)));
    setup.push(Link("../../out", "d/od"));
    assert_eq!(tree(dir.path()), expected_tree(&setup, &sets));
}

/// A divergence. Promise class: normative compatibility vector for the tool's
/// own answer. Standard output is closed. GNU changes the file too, but prints
/// `chmod: write error: Bad file descriptor` and exits 1.
#[test]
fn ken_run_does_not_see_a_closed_standard_output() {
    let dir = tempfile::tempdir_in("/tmp").unwrap();
    make(dir.path(), &[Setup::File("f", 0o644)]);
    let ran = ken_run(dir.path(), ">&-", &["-v", "600", "f"]);
    assert_eq!(ran, (Some(0), String::new(), String::new()));
    assert_eq!(tree(dir.path())["f"].0, "0600");
}

/// AC-3 of APP-COREUTILS-ABSOLUTE-PATHS. Promise class: normative compatibility vector (GNU's
/// words, recorded where `/` was that folder too).
///
/// MEASURED: with a library that gives the folder `d` or `d/s` as `/`, the exit code, both
/// streams and all modes. CLAIMED: `-R --preserve-root` changes nothing in the root, by
/// whatever name and also inside a tree, and goes on with the rest. THE GAP: the operand `/`
/// itself has no row, since no test may name it.
#[test]
fn ken_run_keeps_the_root() {
    let kept = |name: &str| {
        format!(
            "chmod: it is dangerous to operate recursively on '{name}' (same as '/')\n\
             chmod: use --no-preserve-root to override this failsafe\n"
        )
    };
    let f = [("f", 0o700)];
    for (root, args, sets, stderr) in [
        (
            "d",
            &["--preserve-root", "-R", "700", "d", "f"][..],
            &f[..],
            kept("d"),
        ),
        (
            "d",
            &["-Rf", "700", "./d//", "f", "--preserve-root"],
            &f,
            kept("./d/"),
        ),
        (
            "d",
            &["--preserve-root", "-R", "700", "ld"],
            &[],
            kept("ld"),
        ),
        (
            "d/s",
            &["--preserve-root", "-R", "700", "d"],
            &[("d", 0o700), ("d/x", 0o700)],
            kept("d/s"),
        ),
        (
            "d",
            &["--preserve-root", "700", "d"],
            &[("d", 0o700)],
            String::new(),
        ),
        ("d", &["-R", "700", "d"], &OPENED, String::new()),
        (
            "d",
            &["--preserve-root", "--no-preserve-root", "-R", "700", "d"],
            &OPENED,
            String::new(),
        ),
    ] {
        let outer = tempfile::tempdir_in("/tmp").unwrap();
        let folder = outer.path().join("root");
        std::fs::create_dir(&folder).unwrap();
        set_mode(&folder, 0o755);
        make(&folder, &FIXTURE);
        let library = Some(stated_root::SOURCE);
        let (code, stdout, seen) = ken_run_at_root(&folder, "", args, library, &folder.join(root));
        assert_eq!(seen, stderr, "{args:?}");
        let expected = i32::from(!stderr.is_empty());
        assert_eq!((code, stdout), (Some(expected), String::new()), "{args:?}");
        let differences = differences(&tree(outer.path()), &expected_tree(&FIXTURE, sets));
        assert!(differences.is_empty(), "{args:?}\n  {differences}");
    }
}
