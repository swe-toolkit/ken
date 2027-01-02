//! APP-COREUTILS-CP: `examples/cp/cp.ken.md`, checked and run.
//!
//! The expected output, messages, exit codes and changes to the files are what
//! GNU coreutils 9.7 `cp` gave with `LC_ALL=C` for the same arguments, files and
//! mask, recorded as constants. No test runs a `cp` program. The tests named
//! `*_as_stated` pin the tool's own answers and say what GNU does.
//!
//! A `ken run` of this tool spends most of its time checking it. So a row test
//! checks the tool once, forks, and runs the checked program in one child for
//! each row, on the real host, with the library function behind `ken run`. The
//! tests that watch or disturb single system calls go through `ken run` itself,
//! since they load a library before all others.
#![cfg(target_os = "linux")]

use std::collections::BTreeMap;
use std::fs::File;
use std::io::Write;
use std::os::fd::{AsRawFd, OwnedFd};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{symlink, FileExt, FileTypeExt, MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use ken_elaborator::modules::{discover_source_path, SourcePathKind};
use ken_elaborator::{ElabEnv, ElabResult};

#[cfg(target_arch = "x86_64")]
#[path = "support/name_swap.rs"]
mod name_swap;

#[path = "support/checked_both_ways.rs"]
mod checked_both_ways;

#[path = "support/open_refusals.rs"]
mod open_refusals;

// One run of `ken run`, checking included. The watchdog leaves room for a shared
// CI runner.
const RUN: Duration = Duration::from_secs(300);

// One row in a forked child, without the checking. After a row that is killed the
// later ones do not run.
const ROW: Duration = Duration::from_secs(120);

// The stack `ken run` gives its elaboration and evaluation thread
// (`CLI_ELABORATION_STACK_BYTES` in ken-cli's main.rs). Stated so that these
// rows run on what the command runs on, not on the harness's default.
const STACK: usize = 256 * 1024 * 1024;

const HELP: &str = "\
usage: cp [OPTION]... SOURCE DEST
       cp [OPTION]... SOURCE... DIRECTORY
       cp [OPTION]... -t DIRECTORY SOURCE...
Copy SOURCE to DEST, or each SOURCE into DIRECTORY.

  -a, --archive               same as -dR --preserve=all
      --attributes-only       leave the contents out
      --backup[=HOW]          rename the file that is there, so that it
                              stays
  -b                          same as --backup
      --copy-contents         with -r, copy what a pipe or a device gives
  -d                          same as -P --preserve=links
      --debug                 print each copy, and how the contents were copied
  -L, --dereference           copy what a link leads to
  -H                          the same, only for a link given as SOURCE
  -f, --force                 replace a file that does not open for writing
  -i, --interactive           ask before a file is replaced
  -l, --link                  make hard links in the place of copies
  -n, --no-clobber            leave an existing file alone
  -P, --no-dereference        copy a link as a link (usual with -r)
      --no-preserve=LIST      do not keep these attributes
  -T, --no-target-directory   take DEST as a name, never as a directory
  -x, --one-file-system       do not enter directories of other file systems
      --parents, --path       name each copy with the whole path of its
                              SOURCE
      --preserve[=LIST]       keep these attributes, or those of -p
  -p                          same as --preserve=mode,ownership,timestamps
  -r, -R, --recursive         copy directories and what is in them
      --remove-destination    replace every file that is there
      --sparse=WHEN           accepted, and does nothing
      --reflink[=WHEN]        always (the default): fail, since Ken cannot
                              share the blocks of a file; auto, never: copy
      --strip-trailing-slashes
                              drop the slashes at the end of each SOURCE
  -S, --suffix=SUFFIX         put SUFFIX after the name of a backup, not ~
  -s, --symbolic-link         make symbolic links in the place of copies
  -t, --target-directory=DIR  copy every SOURCE into DIR
      --update[=WHICH]        replace these files: older (the default), all,
                              none, or none-fail with a message for each
  -u                          same as --update
  -v, --verbose               print each copy
      --keep-directory-symlink
                              with --copy-contents, fill the directory that
                              a link in the way leads to; not with
                              --remove-destination
      --context[=CTX]         accepted, and does nothing
  -Z                          same as --context
      --help                  print this text
      --version               print the tool's name

LIST has names from mode, timestamps, ownership, links, context, xattr
and all, with commas between them.
HOW is none, simple, numbered, or existing for a number if the file has a
numbered backup already. VERSION_CONTROL and SIMPLE_BACKUP_SUFFIX can hold HOW
and SUFFIX.
";
const TRY: &str = "Try 'cp --help' for more information.";

// What the tool asks for in one read, `chunk_capacity` in its text.
const CHUNK: usize = 65536;

fn tool() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/cp/cp.ken.md")
}

/// The files of every row: a name, the mode, and the text. A name that ends in a
/// slash is a folder. `n` and `no` are never there.
const FILES: [(&str, u32, &str); 38] = [
    ("a", 0o644, "A\n"),
    ("b", 0o644, "B\n"),
    ("x", 0o755, "X\n"),
    ("d/", 0o755, ""),
    ("d/i", 0o644, "I\n"),
    ("d/s/", 0o700, ""),
    ("d/s/j", 0o644, "J\n"),
    ("e/", 0o755, ""),
    ("w", 0, "W\n"),
    ("r", 0o444, "R\n"),
    ("p/", 0o755, ""),
    ("p/q", 0o644, "Q\n"),
    ("o/", 0o755, ""),
    ("o/a", 0o644, "O\n"),
    ("su", 0o6755, "S\n"),
    ("st/", 0o1777, ""),
    ("u/", 0o755, ""),
    ("u/v", 0o644, "U\n"),
    ("u/z/", 0o755, ""),
    ("u/z/z", 0o644, "Z\n"),
    ("u/k", 0, "K\n"),
    ("m/", 0o755, ""),
    ("m/d/", 0o755, ""),
    ("m/d/i", 0o600, "M\n"),
    ("k/", 0o755, ""),
    ("k/f", 0o644, "1\n"),
    ("y/", 0o755, ""),
    ("y/i/", 0o755, ""),
    ("t", 0o600, "T\n"),
    ("g/", 0o755, ""),
    ("c/", 0o755, ""),
    ("c/i", 0o644, "C\n"),
    ("c/s/", 0o755, ""),
    ("c/s/j", 0o644, "J\n"),
    ("v/", 0o755, ""),
    ("v/w/", 0o755, ""),
    ("v/w/z/", 0o755, ""),
    ("v/w/z/f", 0o644, "V\n"),
];

/// What each link leads to, and its name.
const LINKS: [(&str, &str); 16] = [
    ("a", "l"),
    ("none", "dl"),
    ("d", "ld"),
    ("b", "lb"),
    ("d/s", "lds"),
    ("loop", "loop"),
    ("r", "lr"),
    ("../a", "k/l"),
    ("../else/f", "away"),
    ("../d", "g/d"),
    ("o", "lo"),
    ("y/i", "li"),
    ("../y", "c/up"),
    ("s", "c/in"),
    ("../d", "g/lz"),
    ("../c", "g/c"),
];

/// Fills the folder of a row. `h` and `g/a` are other names of `a`, and `ff` is a
/// pipe.
fn fill(dir: &Path) {
    let set = |name: &str, mode| {
        std::fs::set_permissions(dir.join(name), PermissionsExt::from_mode(mode)).unwrap();
    };
    for (name, mode, text) in FILES {
        match name.strip_suffix('/') {
            Some(folder) => std::fs::create_dir(dir.join(folder)).unwrap(),
            None => std::fs::write(dir.join(name), text).unwrap(),
        }
        set(name, mode);
    }
    for (to, link) in LINKS {
        symlink(to, dir.join(link)).unwrap();
    }
    std::fs::hard_link(dir.join("a"), dir.join("h")).unwrap();
    std::fs::hard_link(dir.join("a"), dir.join("g/a")).unwrap();
    let pipe = std::ffi::CString::new(dir.join("ff").as_os_str().as_bytes()).unwrap();
    // SAFETY: `pipe` is a NUL-terminated path that outlives the call.
    assert_eq!(unsafe { libc::mkfifo(pipe.as_ptr(), 0o644) }, 0);
    set("ff", 0o644);
    set("p", 0o555);
    set("u/z", 0);
}

/// Every name below `dir` with its mode and text, `/` for a folder, or what a
/// link leads to. A `?` stands for what this user may not read.
fn left(dir: &Path) -> BTreeMap<String, String> {
    fn walk(dir: &Path, below: &str, found: &mut BTreeMap<String, String>) {
        let Ok(entries) = std::fs::read_dir(dir.join(below)) else {
            return;
        };
        for entry in entries {
            let name = format!("{below}{}", entry.unwrap().file_name().to_str().unwrap());
            let path = dir.join(&name);
            let metadata = std::fs::symlink_metadata(&path).unwrap();
            let mode = metadata.permissions().mode() & 0o7777;
            let kind = metadata.file_type();
            let what = if kind.is_symlink() {
                format!("-> {}", std::fs::read_link(&path).unwrap().display())
            } else if kind.is_dir() {
                format!("{mode:o}/")
            } else if kind.is_fifo() {
                format!("{mode:o} special")
            } else {
                let text = std::fs::read_to_string(&path);
                format!("{mode:o} {}", text.unwrap_or("?".into()))
            };
            if kind.is_dir() {
                walk(dir, &format!("{name}/"), found);
            }
            found.insert(name, what);
        }
    }
    let mut found = BTreeMap::new();
    walk(dir, "", &mut found);
    found
}

/// The difference between two answers of `left`: `NAME WHAT` for what is new or
/// has changed, and `-NAME` for what has gone.
fn changes(before: &BTreeMap<String, String>, after: &BTreeMap<String, String>) -> Vec<String> {
    let gone = before.keys().filter(|name| !after.contains_key(*name));
    let new = after
        .iter()
        .filter(|(name, what)| before.get(*name) != Some(*what));
    let mut all: Vec<String> = gone.map(|name| format!("-{name}")).collect();
    all.extend(new.map(|(name, what)| format!("{name} {what}")));
    all.sort();
    all
}

#[derive(Clone, Copy, PartialEq)]
enum Stdout {
    Kept,
    /// `/dev/full`, which refuses every write.
    Full,
    /// A pipe that nobody reads.
    Gone,
}

/// One run in a folder of its own: its arguments, mask and environment, and what
/// it must print, return and change. An `@` stands for the path of a second folder of the
/// test, which holds a file `f` and which no run may change.
#[derive(Clone)]
struct Row {
    args: Vec<String>,
    mask: libc::mode_t,
    posix: bool,
    stdout_is: Stdout,
    /// Every open that may create a file is refused.
    refuses_to_create: bool,
    /// Another process holds a lease on `b`.
    b_is_leased: bool,
    code: i32,
    /// The lines on stdout and stderr, in any order. The order of a folder's
    /// entries has a test of its own.
    stdout: Vec<String>,
    stderr: Vec<String>,
    changes: Vec<String>,
}

impl Row {
    fn placed(&self, other: &Path) -> Row {
        let place = |text: &String| text.replace('@', other.to_str().unwrap());
        Row {
            args: self.args.iter().map(place).collect(),
            stderr: self.stderr.iter().map(place).collect(),
            ..self.clone()
        }
    }
}

fn sorted<'a>(lines: impl IntoIterator<Item = &'a str>) -> Vec<String> {
    let mut lines: Vec<String> = lines.into_iter().map(str::to_owned).collect();
    lines.sort();
    lines
}

/// A row with these messages and changes. It ends with exit code 1 if there is a
/// message that is more than a warning.
fn row(args: &[&str], stdout: &str, messages: &[&str], changes: &[&str]) -> Row {
    let failures = messages.iter().filter(|why| !why.starts_with("warning: "));
    Row {
        args: args.iter().map(|&arg| arg.to_owned()).collect(),
        mask: 0o022,
        posix: false,
        stdout_is: Stdout::Kept,
        refuses_to_create: false,
        b_is_leased: false,
        code: (failures.count() > 0).into(),
        stdout: sorted(stdout.lines()),
        stderr: {
            let mut lines: Vec<String> = messages.iter().map(|why| format!("cp: {why}")).collect();
            lines.sort();
            lines
        },
        changes: sorted(changes.iter().copied()),
    }
}

/// The arguments of a table entry, which have no spaces in them.
fn words(args: &str) -> Vec<&str> {
    args.split(' ').filter(|word| !word.is_empty()).collect()
}

/// A row that refuses its arguments with this line and GNU's `Try` line.
fn misuse(args: &str, why: &str) -> Row {
    let mut row = row(&words(args), "", &[why], &[]);
    row.stderr.insert(0, TRY.into());
    row
}

type Case = (
    &'static str,
    &'static str,
    &'static [&'static str],
    &'static [&'static str],
);

fn rows_of(table: &[Case], mask: libc::mode_t) -> Vec<Row> {
    let one = |(args, stdout, why, changes): &Case| Row {
        mask,
        ..row(&words(args), stdout, why, changes)
    };
    table.iter().map(one).collect()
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

/// Runs `main` of the checked program for `row` in this forked child, whose
/// standard streams, mask and working directory it replaces.
fn run_row(program: Program, row: &Row, dir: &Path, streams: [File; 3]) -> Result<i32, String> {
    let (env, results) = program;
    for (file, stream) in streams.iter().zip(0..) {
        // SAFETY: both descriptors are open, and this process is a forked
        // child whose standard streams nothing else uses.
        if unsafe { libc::dup2(file.as_raw_fd(), stream) } != stream {
            return Err(std::io::Error::last_os_error().to_string());
        }
    }
    drop(streams);
    std::env::set_current_dir(dir).map_err(|error| error.to_string())?;
    // SAFETY: `umask` only sets the mask of this process.
    unsafe { libc::umask(row.mask) };
    if row.refuses_to_create {
        open_refusals::refuse_to_create().map_err(|error| error.to_string())?;
    }
    let mut environment: Vec<(Vec<u8>, Vec<u8>)> = vec![(b"LC_ALL".into(), b"C".into())];
    if row.posix {
        environment.push((b"POSIXLY_CORRECT".into(), Vec::new()));
    }
    let args: Vec<Vec<u8>> = row.args.iter().map(|arg| arg.clone().into()).collect();
    let seen = ken_cli::run_elaborated_program_effect_observation(
        env,
        results,
        &args,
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
        .spawn(move || differing_rows(name, &rows, checked_tool()))
        .unwrap();
    let failures = worker.join().expect("the row runner finished");
    assert!(failures.is_empty(), "\n{}", failures.join("\n"));
}

/// The same with the tool checked from source and with saved modules
/// (`LANG-RUN-LOADS-SAVED-MODULES`, AC-1).
fn check_rows_both_ways(name: &'static str, rows: Vec<Row>) {
    let worker = std::thread::Builder::new()
        .stack_size(STACK)
        .spawn(move || {
            let programs = checked_both_ways::checked_both_ways(&tool());
            programs.map(|(way, program)| (way, differing_rows(name, &rows, program)))
        })
        .unwrap();
    for (way, failures) in worker.join().expect("the row runner finished") {
        assert!(failures.is_empty(), "{way}:\n{}", failures.join("\n"));
    }
}

fn differing_rows(name: &str, rows: &[Row], program: Program) -> Vec<String> {
    let started = Instant::now();
    let mut failures = Vec::new();
    let mut longest = Duration::ZERO;
    for row in rows {
        let begun = Instant::now();
        let outer = tempfile::tempdir_in("/tmp").unwrap();
        let place = tempfile::tempdir_in(outer.path()).unwrap();
        let (dir, other) = (place.path().join("w"), place.path().join("else"));
        let out = tempfile::tempdir_in("/tmp").unwrap();
        std::fs::create_dir(&other).unwrap();
        std::fs::write(other.join("f"), "E\n").unwrap();
        let other_before = left(&other);
        std::fs::create_dir(&dir).unwrap();
        fill(&dir);
        let row = &row.placed(&other);
        let before = left(&dir);
        let lease = row
            .b_is_leased
            .then(|| open_refusals::lease(&dir.join("b")));
        let at = |name: &str| out.path().join(name);
        // The child may not be able to create its answer.
        for name in ["code", "error"] {
            File::create(at(name)).unwrap();
        }
        let stdout = match row.stdout_is {
            Stdout::Kept => File::create(at("stdout")).unwrap(),
            Stdout::Full => File::options().write(true).open("/dev/full").unwrap(),
            // The reader is dropped here.
            Stdout::Gone => File::from(OwnedFd::from(std::io::pipe().unwrap().1)),
        };
        let stdin = File::open("/dev/null").unwrap();
        let streams = [stdin, stdout, File::create(at("stderr")).unwrap()];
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
                run_row(program, row, &dir, streams)
            }));
            let (name, text) = match ran {
                Ok(Ok(code)) => ("code", code.to_string()),
                Ok(Err(error)) => ("error", error),
                Err(_) => ("error", "panic".to_owned()),
            };
            // The mask of the row may not keep the harness from reading this.
            // SAFETY: `umask` only sets the mask of this process.
            unsafe { libc::umask(0o022) };
            let answer = File::options().write(true).open(at(name));
            let _ = answer.and_then(|mut file| file.write_all(text.as_bytes()));
            // SAFETY: `_exit` ends the child at once, without unwinding.
            unsafe { libc::_exit(0) };
        }
        drop((stdout, stderr));
        let ended = wait_for(child);
        drop(lease);
        longest = longest.max(begun.elapsed());
        let read = |name: &str| std::fs::read_to_string(at(name)).unwrap_or_default();
        let args = &row.args;
        if ended != Some(0) || !read("error").is_empty() {
            failures.push(format!("{args:?}: {ended:?}: {}", read("error")));
            if ended.is_none() {
                break;
            }
            continue;
        }
        let mut wrong = Vec::new();
        let mut compare = |what: &str, seen: Vec<String>, expected: &Vec<String>| {
            if seen != *expected {
                wrong.push(format!("{what} {seen:?}\n  expected {expected:?}"));
            }
        };
        compare("exit", vec![read("code")], &vec![row.code.to_string()]);
        compare("stderr", sorted(read("stderr").lines()), &row.stderr);
        if row.stdout_is == Stdout::Kept {
            compare("stdout", sorted(read("stdout").lines()), &row.stdout);
        }
        compare("changes", changes(&before, &left(&dir)), &row.changes);
        compare(
            "outside",
            changes(&other_before, &left(&other)),
            &Vec::new(),
        );
        if !wrong.is_empty() {
            failures.push(format!("{args:?} {:o}\n  {}", row.mask, wrong.join("\n  ")));
        }
        open_up(&dir);
    }
    eprintln!(
        "{name}: {} rows: {:?}, the longest {longest:?} (watchdog {ROW:?})",
        rows.len(),
        started.elapsed()
    );
    failures
}

/// Lets the harness remove every folder below `dir`.
fn open_up(dir: &Path) {
    let _ = std::fs::set_permissions(dir, PermissionsExt::from_mode(0o700));
    for entry in std::fs::read_dir(dir).unwrap() {
        let entry = entry.unwrap();
        if entry.file_type().unwrap().is_dir() {
            open_up(&entry.path());
        }
    }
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

/// AC-1. Promise class: normative compatibility vector (what GNU copies, with
/// which mode, and what it prints).
#[test]
fn files_are_copied_as_by_gnu() {
    let table: &[Case] = &[
        ("a n", "", &[], &["n 644 A\n"]),
        ("a b", "", &[], &["b 644 A\n"]),
        ("a e", "", &[], &["e/a 644 A\n"]),
        ("a e/", "", &[], &["e/a 644 A\n"]),
        ("a e/n", "", &[], &["e/n 644 A\n"]),
        ("a no", "", &[], &["no 644 A\n"]),
        ("a ld", "", &[], &["d/a 644 A\n"]),
        ("a ld/", "", &[], &["d/a 644 A\n"]),
        ("a ld/n", "", &[], &["d/n 644 A\n"]),
        ("a lb", "", &[], &["b 644 A\n"]),
        ("a e/.", "", &[], &["e/a 644 A\n"]),
        ("l n", "", &[], &["n 644 A\n"]),
        ("l e", "", &[], &["e/l 644 A\n"]),
        ("lb n", "", &[], &["n 644 B\n"]),
        ("x n", "", &[], &["n 755 X\n"]),
        ("x b", "", &[], &["b 644 X\n"]),
        ("t n", "", &[], &["n 600 T\n"]),
        ("su n", "", &[], &["n 755 S\n"]),
        ("su b", "", &[], &["b 644 S\n"]),
        ("r n", "", &[], &["n 444 R\n"]),
        ("-- a n", "", &[], &["n 644 A\n"]),
        ("a n -r", "", &[], &["n 644 A\n"]),
        ("-T a n", "", &[], &["n 644 A\n"]),
        ("-T a b", "", &[], &["b 644 A\n"]),
        ("-T l n", "", &[], &["n 644 A\n"]),
        ("-T -T a n", "", &[], &["n 644 A\n"]),
        ("-f a b", "", &[], &["b 644 A\n"]),
        ("-f a lb", "", &[], &["b 644 A\n"]),
        ("-f a w", "", &[], &["w 644 A\n"]),
        ("-f a r", "", &[], &["r 644 A\n"]),
        ("-f a p/q", "", &[], &["p/q 644 A\n"]),
        ("-f a d", "", &[], &["d/a 644 A\n"]),
        ("-f a loop", "", &[], &["loop 644 A\n"]),
        ("-fv a r", "'a' -> 'r'\nremoved 'r'\n", &[], &["r 644 A\n"]),
        ("-fv a w", "'a' -> 'w'\nremoved 'w'\n", &[], &["w 644 A\n"]),
        (
            "-fv a loop",
            "'a' -> 'loop'\nremoved 'loop'\n",
            &[],
            &["loop 644 A\n"],
        ),
        (
            "-fv a lr",
            "'a' -> 'lr'\nremoved 'lr'\n",
            &[],
            &["lr 644 A\n"],
        ),
        (
            "-frv k/f r",
            "'k/f' -> 'r'\nremoved 'r'\n",
            &[],
            &["r 644 1\n"],
        ),
        ("-fv a b", "'a' -> 'b'\n", &[], &["b 644 A\n"]),
        ("-r su n", "", &[], &["n 755 S\n"]),
        ("-n a b", "", &[], &[]),
        ("-n a n", "", &[], &["n 644 A\n"]),
        ("-n a e", "", &[], &["e/a 644 A\n"]),
        ("-n a d/i", "", &[], &[]),
        ("-n w b", "", &[], &[]),
        ("-n a a", "", &[], &[]),
        ("-n a h", "", &[], &[]),
        ("-n a l", "", &[], &[]),
        ("-n a ff", "", &[], &[]),
        ("-nT a d", "", &[], &[]),
        ("-n -f a b", "", &[], &[]),
        ("-f -n a r", "", &[], &[]),
        ("-v a n", "'a' -> 'n'\n", &[], &["n 644 A\n"]),
        ("-v a ld", "'a' -> 'ld/a'\n", &[], &["d/a 644 A\n"]),
        ("-v ./a e", "'./a' -> 'e/a'\n", &[], &["e/a 644 A\n"]),
        ("-v o//a e", "'o//a' -> 'e/a'\n", &[], &["e/a 644 O\n"]),
        ("-v a e//", "'a' -> 'e/a'\n", &[], &["e/a 644 A\n"]),
        ("-v a e/.", "'a' -> 'e/./a'\n", &[], &["e/a 644 A\n"]),
        ("-vvv a n", "'a' -> 'n'\n", &[], &["n 644 A\n"]),
        ("a p/q", "", &[], &["p/q 644 A\n"]),
        ("d/i e", "", &[], &["e/i 644 I\n"]),
    ];
    let mut rows = rows_of(table, 0o022);
    // With POSIXLY_CORRECT the first operand ends the options.
    let mut posix = row(
        &["a", "e", "-v"],
        "",
        &["target '-v': No such file or directory"],
        &[],
    );
    posix.posix = true;
    rows.push(posix);
    rows.push(row(&["a", "n m"], "", &[], &["n m 644 A\n"]));
    rows.push(row(
        &["-r", "d", ""],
        "",
        &[],
        &["i 644 I\n", "s 700/", "s/j 644 J\n"],
    ));
    check_rows_both_ways("files_are_copied_as_by_gnu", rows);
}

/// AC-1. Promise class: normative compatibility vector (several sources, and
/// which of them is refused).
#[test]
fn several_sources_match_gnu() {
    let table: &[Case] = &[
        // The name in the last two is two quotes.
        (
            "d/i a/i e",
            "",
            &["cannot stat 'a/i': Not a directory"],
            &["e/i 644 I\n"],
        ),
        ("a ''", "", &[], &["'' 644 A\n"]),
        (
            "'' n",
            "",
            &["cannot stat \"''\": No such file or directory"],
            &[],
        ),
        ("a b e", "", &[], &["e/a 644 A\n", "e/b 644 B\n"]),
        (
            "-v a b e",
            "'a' -> 'e/a'\n'b' -> 'e/b'\n",
            &[],
            &["e/a 644 A\n", "e/b 644 B\n"],
        ),
        ("a b e/", "", &[], &["e/a 644 A\n", "e/b 644 B\n"]),
        ("a b ld", "", &[], &["d/a 644 A\n", "d/b 644 B\n"]),
        ("a h e", "", &[], &["e/a 644 A\n", "e/h 644 A\n"]),
        ("a l e", "", &[], &["e/a 644 A\n", "e/l 644 A\n"]),
        ("l a e", "", &[], &["e/a 644 A\n", "e/l 644 A\n"]),
        ("-r a h e", "", &[], &["e/a 644 A\n", "e/h 644 A\n"]),
        ("-t e a b", "", &[], &["e/a 644 A\n", "e/b 644 B\n"]),
        ("-t ld a b", "", &[], &["d/a 644 A\n", "d/b 644 B\n"]),
        ("-t lds a", "", &[], &["d/s/a 644 A\n"]),
        ("-te a", "", &[], &["e/a 644 A\n"]),
        (
            "a a e",
            "",
            &["warning: source file 'a' specified more than once"],
            &["e/a 644 A\n"],
        ),
        (
            "a ./a e",
            "",
            &["warning: source file './a' specified more than once"],
            &["e/a 644 A\n"],
        ),
        (
            "a a a e",
            "",
            &[
                "warning: source file 'a' specified more than once",
                "warning: source file 'a' specified more than once",
            ],
            &["e/a 644 A\n"],
        ),
        (
            "-n a a e",
            "",
            &["warning: source file 'a' specified more than once"],
            &["e/a 644 A\n"],
        ),
        (
            "-v a a e",
            "'a' -> 'e/a'\n",
            &["warning: source file 'a' specified more than once"],
            &["e/a 644 A\n"],
        ),
        (
            "r r e",
            "",
            &["warning: source file 'r' specified more than once"],
            &["e/r 444 R\n"],
        ),
        (
            "-r d d e",
            "",
            &["warning: source directory 'd' specified more than once"],
            &["e/d 755/", "e/d/i 644 I\n", "e/d/s 700/", "e/d/s/j 644 J\n"],
        ),
        (
            "-r d ./d e",
            "",
            &["warning: source directory './d' specified more than once"],
            &["e/d 755/", "e/d/i 644 I\n", "e/d/s 700/", "e/d/s/j 644 J\n"],
        ),
        (
            "a o/a e",
            "",
            &["will not overwrite just-created 'e/a' with 'o/a'"],
            &["e/a 644 A\n"],
        ),
        (
            "-f a o/a e",
            "",
            &["will not overwrite just-created 'e/a' with 'o/a'"],
            &["e/a 644 A\n"],
        ),
        (
            "-v a o/a e",
            "'a' -> 'e/a'\n",
            &["will not overwrite just-created 'e/a' with 'o/a'"],
            &["e/a 644 A\n"],
        ),
        ("-n a o/a e", "", &[], &["e/a 644 A\n"]),
        (
            "-r a o/a e",
            "",
            &["will not overwrite just-created 'e/a' with 'o/a'"],
            &["e/a 644 A\n"],
        ),
        (
            "o/a a e",
            "",
            &["will not overwrite just-created 'e/a' with 'a'"],
            &["e/a 644 O\n"],
        ),
        (
            "a o/a a e",
            "",
            &[
                "will not overwrite just-created 'e/a' with 'o/a'",
                "warning: source file 'a' specified more than once",
            ],
            &["e/a 644 A\n"],
        ),
        (
            "a no b e",
            "",
            &["cannot stat 'no': No such file or directory"],
            &["e/a 644 A\n", "e/b 644 B\n"],
        ),
        (
            "no no e",
            "",
            &[
                "cannot stat 'no': No such file or directory",
                "cannot stat 'no': No such file or directory",
            ],
            &[],
        ),
        (
            "w w e",
            "",
            &[
                "cannot open 'w' for reading: Permission denied",
                "warning: source file 'w' specified more than once",
            ],
            &[],
        ),
        (
            "d a e",
            "",
            &["-r not specified; omitting directory 'd'"],
            &["e/a 644 A\n"],
        ),
        (
            "d d e",
            "",
            &[
                "-r not specified; omitting directory 'd'",
                "-r not specified; omitting directory 'd'",
            ],
            &[],
        ),
        (
            "-r a w d e",
            "",
            &["cannot open 'w' for reading: Permission denied"],
            &[
                "e/a 644 A\n",
                "e/d 755/",
                "e/d/i 644 I\n",
                "e/d/s 700/",
                "e/d/s/j 644 J\n",
            ],
        ),
        ("a b n", "", &["target 'n': No such file or directory"], &[]),
        (
            "a b no/",
            "",
            &["target 'no/': No such file or directory"],
            &[],
        ),
        ("a b a", "", &["target 'a': Not a directory"], &[]),
        ("a b lb", "", &["target 'lb': Not a directory"], &[]),
        ("a a b", "", &["target 'b': Not a directory"], &[]),
        (
            "-t no a",
            "",
            &["target directory 'no': No such file or directory"],
            &[],
        ),
        (
            "-t a b",
            "",
            &["target directory 'a': Not a directory"],
            &[],
        ),
        (
            "-t dl a",
            "",
            &["target directory 'dl': No such file or directory"],
            &[],
        ),
        (
            "-t loop a",
            "",
            &["target directory 'loop': Too many levels of symbolic links"],
            &[],
        ),
        (
            "-tno a",
            "",
            &["target directory 'no': No such file or directory"],
            &[],
        ),
        (
            "-t e -t d a",
            "",
            &["multiple target directories specified"],
            &[],
        ),
        (
            "-T -t e a",
            "",
            &["cannot combine --target-directory (-t) and --no-target-directory (-T)"],
            &[],
        ),
        (
            "-Tt e a",
            "",
            &["cannot combine --target-directory (-t) and --no-target-directory (-T)"],
            &[],
        ),
        ("-r d a b", "", &["target 'b': Not a directory"], &[]),
        (
            "-r d/s d e",
            "",
            &["will not create hard link 'e/d/s' to directory 'e/s'"],
            &["e/d 755/", "e/d/i 644 I\n", "e/s 700/", "e/s/j 644 J\n"],
        ),
        (
            "-r d ld/ e",
            "",
            &["will not create hard link 'e/ld' to directory 'e/d'"],
            &["e/d 755/", "e/d/i 644 I\n", "e/d/s 700/", "e/d/s/j 644 J\n"],
        ),
        (
            "-r d d/. e",
            "",
            &["will not create hard link 'e/.' to directory 'e/d'"],
            &["e/d 755/", "e/d/i 644 I\n", "e/d/s 700/", "e/d/s/j 644 J\n"],
        ),
        (
            "-r d d/s e",
            "",
            &[],
            &[
                "e/d 755/",
                "e/d/i 644 I\n",
                "e/d/s 700/",
                "e/d/s/j 644 J\n",
                "e/s 700/",
                "e/s/j 644 J\n",
            ],
        ),
        (
            "-r d m/d e",
            "",
            &[],
            &["e/d 755/", "e/d/i 644 M\n", "e/d/s 700/", "e/d/s/j 644 J\n"],
        ),
    ];
    let mut rows = rows_of(table, 0o022);
    let missing = "cannot stat '': No such file or directory";
    rows.push(row(&["", "a", "e"], "", &[missing], &["e/a 644 A\n"]));
    let target = "target '': No such file or directory";
    rows.push(row(&["a", "b", ""], "", &[target], &[]));
    let folder = "target directory '': No such file or directory";
    rows.push(row(&["-t", "", "a"], "", &[folder], &[]));
    check_rows("several_sources_match_gnu", rows);
}

/// AC-1. Promise class: normative compatibility vector (which source GNU takes
/// for an earlier one again, and which it refuses).
#[test]
fn repeated_sources_match_gnu() {
    let table: &[Case] = &[
        // One file under one name in two folders is two sources. A link to a
        // folder is another folder, unless the path goes through it.
        (
            "a g/a e",
            "",
            &["will not overwrite just-created 'e/a' with 'g/a'"],
            &["e/a 644 A\n"],
        ),
        (
            "g/a a e",
            "",
            &["will not overwrite just-created 'e/a' with 'a'"],
            &["e/a 644 A\n"],
        ),
        (
            "-v a g/a a e",
            "'a' -> 'e/a'\n",
            &[
                "will not overwrite just-created 'e/a' with 'g/a'",
                "warning: source file 'a' specified more than once",
            ],
            &["e/a 644 A\n"],
        ),
        (
            "-v g/a a g/a e",
            "'g/a' -> 'e/a'\n",
            &[
                "will not overwrite just-created 'e/a' with 'a'",
                "warning: source file 'g/a' specified more than once",
            ],
            &["e/a 644 A\n"],
        ),
        ("-n a g/a e", "", &[], &["e/a 644 A\n"]),
        (
            "-f a g/a e",
            "",
            &["will not overwrite just-created 'e/a' with 'g/a'"],
            &["e/a 644 A\n"],
        ),
        (
            "-r a g/a e",
            "",
            &["will not overwrite just-created 'e/a' with 'g/a'"],
            &["e/a 644 A\n"],
        ),
        (
            "-t e a g/a",
            "",
            &["will not overwrite just-created 'e/a' with 'g/a'"],
            &["e/a 644 A\n"],
        ),
        (
            "o/a lo/a e",
            "",
            &["will not overwrite just-created 'e/a' with 'lo/a'"],
            &["e/a 644 O\n"],
        ),
        (
            "o/a lo//a e",
            "",
            &["will not overwrite just-created 'e/a' with 'lo//a'"],
            &["e/a 644 O\n"],
        ),
        (
            "o/a lo/./a e",
            "",
            &["warning: source file 'lo/./a' specified more than once"],
            &["e/a 644 O\n"],
        ),
        (
            "o/a o//a e",
            "",
            &["warning: source file 'o//a' specified more than once"],
            &["e/a 644 O\n"],
        ),
        (
            "lo/a lo/a e",
            "",
            &["warning: source file 'lo/a' specified more than once"],
            &["e/a 644 O\n"],
        ),
        (
            "-v o/a lo/a lo/./a e",
            "'o/a' -> 'e/a'\n",
            &[
                "will not overwrite just-created 'e/a' with 'lo/a'",
                "warning: source file 'lo/./a' specified more than once",
            ],
            &["e/a 644 O\n"],
        ),
        (
            "a a .",
            "",
            &[
                "'a' and './a' are the same file",
                "warning: source file 'a' specified more than once",
            ],
            &[],
        ),
        (
            "a g/a g",
            "",
            &[
                "'a' and 'g/a' are the same file",
                "'g/a' and 'g/a' are the same file",
            ],
            &[],
        ),
        (
            "a g/a p",
            "",
            &[
                "cannot create regular file 'p/a': Permission denied",
                "cannot create regular file 'p/a': Permission denied",
            ],
            &[],
        ),
        (
            "a a p",
            "",
            &[
                "cannot create regular file 'p/a': Permission denied",
                "warning: source file 'a' specified more than once",
            ],
            &[],
        ),
        // A folder is known again only if its copy had begun.
        (
            "-r d g/d/ e",
            "",
            &["warning: source directory 'g/d/' specified more than once"],
            &["e/d 755/", "e/d/i 644 I\n", "e/d/s 700/", "e/d/s/j 644 J\n"],
        ),
        (
            "-r d d .",
            "",
            &[
                "'d' and './d' are the same file",
                "'d' and './d' are the same file",
            ],
            &[],
        ),
        (
            "-r d d d .",
            "",
            &[
                "'d' and './d' are the same file",
                "'d' and './d' are the same file",
                "'d' and './d' are the same file",
            ],
            &[],
        ),
        (
            "-rv d d .",
            "",
            &[
                "'d' and './d' are the same file",
                "'d' and './d' are the same file",
            ],
            &[],
        ),
        (
            "-r d ld/ .",
            "",
            &[
                "'d' and './d' are the same file",
                "'ld/' and './ld' are the same file",
            ],
            &[],
        ),
        (
            "-r d d p",
            "",
            &[
                "cannot create directory 'p/d': Permission denied",
                "cannot create directory 'p/d': Permission denied",
            ],
            &[],
        ),
        (
            "-r d ld/ p",
            "",
            &[
                "cannot create directory 'p/d': Permission denied",
                "cannot create directory 'p/ld': Permission denied",
            ],
            &[],
        ),
        (
            "-r y/i y/i d",
            "",
            &[
                "cannot overwrite non-directory 'd/i' with directory 'y/i'",
                "cannot overwrite non-directory 'd/i' with directory 'y/i'",
            ],
            &[],
        ),
        (
            "-r y/i li/ d",
            "",
            &["cannot overwrite non-directory 'd/i' with directory 'y/i'"],
            &["d/li 755/"],
        ),
        (
            "-r d ld/ d e",
            "",
            &[
                "will not create hard link 'e/ld' to directory 'e/d'",
                "warning: source directory 'd' specified more than once",
            ],
            &["e/d 755/", "e/d/i 644 I\n", "e/d/s 700/", "e/d/s/j 644 J\n"],
        ),
        (
            "-rn d d d .",
            "",
            &[
                "cannot copy a directory, 'd', into itself, './d'",
                "cannot copy a directory, 'd', into itself, './d'",
            ],
            &[],
        ),
        (
            "-rn d/s d/s ld",
            "",
            &["cannot copy a directory, 'd/s', into itself, 'ld/s'"],
            &[],
        ),
        (
            "-rn ld/s ld/s d",
            "",
            &["warning: source directory 'ld/s' specified more than once"],
            &[],
        ),
        (
            "-rn d g/d/ .",
            "",
            &["warning: source directory 'g/d/' specified more than once"],
            &[],
        ),
        (
            "-rn d ld/ .",
            "",
            &["cannot overwrite non-directory './ld' with directory 'ld/'"],
            &[],
        ),
        (
            "-rn d d/. .",
            "",
            &["will not create hard link './.' to directory './d'"],
            &[],
        ),
        // The same folder under two names, of which `./d` is itself.
        (
            "-rn g/lz/ d .",
            "",
            &["will not create hard link './d' to directory './lz'"],
            &["lz 755/", "lz/i 644 I\n", "lz/s 700/", "lz/s/j 644 J\n"],
        ),
        (
            "-r g/lz/ d .",
            "",
            &["'d' and './d' are the same file"],
            &["lz 755/", "lz/i 644 I\n", "lz/s 700/", "lz/s/j 644 J\n"],
        ),
        (
            "-rn d g/lz/ .",
            "",
            &["will not create hard link './lz' to directory './d'"],
            &[],
        ),
        ("-rn d .", "", &[], &[]),
        // A folder that is its own target stays as it is, but GNU still goes through it.
        (
            "-rn v/w/z v/w v",
            "",
            &["will not create hard link 'v/w/z' to directory 'v/z'"],
            &["v/z 755/", "v/z/f 644 V\n"],
        ),
        (
            "-r v/w/z v/w v",
            "",
            &["'v/w' and 'v/w' are the same file"],
            &["v/z 755/", "v/z/f 644 V\n"],
        ),
        ("-rn v/w v", "", &[], &[]),
        (
            "-rn v/w/z v .",
            "",
            &["will not create hard link './v/w/z' to directory './z'"],
            &["z 755/", "z/f 644 V\n"],
        ),
        (
            "-rn d/s d .",
            "",
            &["will not create hard link './d/s' to directory './s'"],
            &["s 700/", "s/j 644 J\n"],
        ),
        // A link or a pipe that is named twice is one source, as a file is. A link of the
        // same name in another folder is another source.
        (
            "-rn k/l k/l k",
            "",
            &["warning: source file 'k/l' specified more than once"],
            &[],
        ),
        (
            "-rnv k/l k/f k/l k",
            "",
            &["warning: source file 'k/l' specified more than once"],
            &[],
        ),
        ("-rn k/l l k", "", &[], &[]),
        (
            "-rn ff ff .",
            "",
            &["warning: source file 'ff' specified more than once"],
            &[],
        ),
        (
            "-n ff ff .",
            "",
            &["warning: source file 'ff' specified more than once"],
            &[],
        ),
        (
            "-rn dl dl .",
            "",
            &["warning: source file 'dl' specified more than once"],
            &[],
        ),
        // `d/.` puts `s` where the operand `d/s` went.
        (
            "-r d/s d/. e",
            "",
            &["warning: source directory 'd/.' specified more than once"],
            &["e/i 644 I\n", "e/s 700/", "e/s/j 644 J\n"],
        ),
        (
            "-rv d/s d/. e",
            "'d/s' -> 'e/s'\n'd/s/j' -> 'e/s/j'\n'd/./i' -> 'e/./i'\n",
            &["warning: source directory 'd/.' specified more than once"],
            &["e/i 644 I\n", "e/s 700/", "e/s/j 644 J\n"],
        ),
        (
            "-r d/s d/./ d/. e",
            "",
            &[
                "warning: source directory 'd/./' specified more than once",
                "warning: source directory 'd/.' specified more than once",
            ],
            &["e/i 644 I\n", "e/s 700/", "e/s/j 644 J\n"],
        ),
        (
            "-r v/w/z v/. e",
            "",
            &["will not create hard link 'e/./w/z' to directory 'e/z'"],
            &["e/w 755/", "e/z 755/", "e/z/f 644 V\n"],
        ),
        (
            "-rn d/s d/. d",
            "",
            &["cannot copy a directory, 'd/.', into itself, 'd/.'"],
            &[],
        ),
        (
            "-rn d/s d/. ld",
            "",
            &["cannot copy a directory, 'd/.', into itself, 'ld/.'"],
            &[],
        ),
        (
            "-rn d/s d/. d/s d",
            "",
            &[
                "cannot copy a directory, 'd/.', into itself, 'd/.'",
                "cannot copy a directory, 'd/s', into itself, 'd/s'",
            ],
            &[],
        ),
        // A link or a pipe is passed over where something has the name of its copy.
        ("-rn k .", "", &[], &[]),
        ("-rn g/lz g", "", &[], &[]),
        ("-rn l k", "", &[], &[]),
        ("-rnT l a", "", &[], &[]),
        ("-rnT ff d", "", &[], &[]),
        ("-rnT ff dl", "", &[], &[]),
        ("-nT ff a", "", &[], &[]),
        (
            "-rn u .",
            "",
            &["cannot access 'u/z': Permission denied"],
            &[],
        ),
        (
            "-rnv d d/s .",
            "'d/s' -> './s'\n'd/s/j' -> './s/j'\n",
            &[],
            &["s 700/", "s/j 644 J\n"],
        ),
        (
            "-rn d d e",
            "",
            &["warning: source directory 'd' specified more than once"],
            &["e/d 755/", "e/d/i 644 I\n", "e/d/s 700/", "e/d/s/j 644 J\n"],
        ),
    ];
    check_rows("repeated_sources_match_gnu", rows_of(table, 0o022));
}

/// Promise class: normative compatibility vector. MEASURED: what is wrong with an option, an old
/// name of one, and the warning that comes before a refusal. CLAIMED: options are read as GNU
/// reads them. THE GAP: a few options; the recorded rows of `cat_coreutils_cp_links.rs` have more.
#[test]
fn options_match_gnu() {
    let warning = "warning: ignoring --context; it requires an SELinux-enabled kernel";
    let warned = |mut row: Row| {
        row.stderr.push(format!("cp: {warning}"));
        row.stderr.sort();
        row
    };
    let rows = vec![
        misuse(
            "--=x a n",
            "option '--=x' is ambiguous; possibilities: '--archive' '--attributes-only' \
             '--backup' '--copy-contents' '--debug' '--dereference' '--force' '--interactive' \
             '--link' '--no-clobber' '--no-dereference' '--no-preserve' '--no-target-directory' \
             '--one-file-system' '--parents' '--path' '--preserve' '--recursive' \
             '--remove-destination' '--sparse' '--reflink' '--strip-trailing-slashes' '--suffix' \
             '--symbolic-link' '--target-directory' '--update' '--verbose' \
             '--keep-directory-symlink' '--context' '--help' '--version'",
        ),
        // Two names of one option.
        row(&["--pa", "a", "e"], "", &[], &["e/a 644 A\n"]),
        row(&["--path", "a", "e"], "", &[], &["e/a 644 A\n"]),
        misuse("--path=1 a n", "option '--path' doesn't allow an argument"),
        misuse(
            "--no-t=1 a n",
            "option '--no-target-directory' doesn't allow an argument",
        ),
        misuse("-u=x a n", "invalid option -- '='"),
        misuse("a n -bS", "option requires an argument -- 'S'"),
        misuse("a n --sp", "option '--sparse' requires an argument"),
        row(
            &["-te", "a", "-te"],
            "",
            &["multiple target directories specified"],
            &[],
        ),
        // The warning is out before the option that is wrong.
        warned(misuse("--cont=q -Q a n", "invalid option -- 'Q'")),
        misuse("-Q --cont=q a n", "invalid option -- 'Q'"),
        warned(misuse("--context=q", "missing file operand")),
    ];
    check_rows("options_match_gnu", rows);
}

/// AC-1. Promise class: normative compatibility vector (GNU's messages, and that
/// nothing changes).
#[test]
fn refusals_match_gnu() {
    let table: &[Case] = &[
        // The way goes through the source and ends nowhere.
        (
            "-r c c/no/n",
            "",
            &["cannot create directory 'c/no/n': No such file or directory"],
            &[],
        ),
        (
            "-r c c/in/no/n",
            "",
            &["cannot create directory 'c/in/no/n': No such file or directory"],
            &[],
        ),
        (
            "a no/n",
            "",
            &["cannot create regular file 'no/n': No such file or directory"],
            &[],
        ),
        (
            "a no/no/n",
            "",
            &["cannot create regular file 'no/no/n': No such file or directory"],
            &[],
        ),
        (
            "a no/n/",
            "",
            &["cannot create regular file 'no/n/': No such file or directory"],
            &[],
        ),
        (
            "a n/",
            "",
            &["cannot create regular file 'n/': Not a directory"],
            &[],
        ),
        (
            "a n//",
            "",
            &["cannot create regular file 'n//': Not a directory"],
            &[],
        ),
        (
            "a n/.",
            "",
            &["cannot create regular file 'n/.': No such file or directory"],
            &[],
        ),
        (
            "a e/n/",
            "",
            &["cannot create regular file 'e/n/': Not a directory"],
            &[],
        ),
        (
            "a e/s/n",
            "",
            &["cannot create regular file 'e/s/n': No such file or directory"],
            &[],
        ),
        (
            "a d/i/n",
            "",
            &["cannot stat 'd/i/n': Not a directory"],
            &[],
        ),
        ("a d/i/", "", &["cannot stat 'd/i/': Not a directory"], &[]),
        (
            "a d/i/.",
            "",
            &["cannot stat 'd/i/.': Not a directory"],
            &[],
        ),
        ("a l/", "", &["cannot stat 'l/': Not a directory"], &[]),
        ("a l/n", "", &["cannot stat 'l/n': Not a directory"], &[]),
        (
            "a dl",
            "",
            &["not writing through dangling symlink 'dl'"],
            &[],
        ),
        (
            "a dl/",
            "",
            &["cannot create regular file 'dl/': Not a directory"],
            &[],
        ),
        (
            "-f a dl",
            "",
            &["not writing through dangling symlink 'dl'"],
            &[],
        ),
        (
            "-n a dl",
            "",
            &["not writing through dangling symlink 'dl'"],
            &[],
        ),
        (
            "-r a dl",
            "",
            &["not writing through dangling symlink 'dl'"],
            &[],
        ),
        (
            "no n",
            "",
            &["cannot stat 'no': No such file or directory"],
            &[],
        ),
        (
            "no/ n",
            "",
            &["cannot stat 'no/': No such file or directory"],
            &[],
        ),
        ("a/ n", "", &["cannot stat 'a/': Not a directory"], &[]),
        ("a/x n", "", &["cannot stat 'a/x': Not a directory"], &[]),
        ("d/i/ n", "", &["cannot stat 'd/i/': Not a directory"], &[]),
        ("lb/ n", "", &["cannot stat 'lb/': Not a directory"], &[]),
        (
            "dl n",
            "",
            &["cannot stat 'dl': No such file or directory"],
            &[],
        ),
        (
            "-n dl n",
            "",
            &["cannot stat 'dl': No such file or directory"],
            &[],
        ),
        (
            "-n no b",
            "",
            &["cannot stat 'no': No such file or directory"],
            &[],
        ),
        (
            "loop n",
            "",
            &["cannot stat 'loop': Too many levels of symbolic links"],
            &[],
        ),
        (
            "a loop",
            "",
            &["cannot stat 'loop': Too many levels of symbolic links"],
            &[],
        ),
        (
            "-n a loop",
            "",
            &["cannot stat 'loop': Too many levels of symbolic links"],
            &[],
        ),
        (
            "-n loop n",
            "",
            &["cannot stat 'loop': Too many levels of symbolic links"],
            &[],
        ),
        (
            "w n",
            "",
            &["cannot open 'w' for reading: Permission denied"],
            &[],
        ),
        (
            "a w",
            "",
            &["cannot create regular file 'w': Permission denied"],
            &[],
        ),
        (
            "-v a w",
            "'a' -> 'w'\n",
            &["cannot create regular file 'w': Permission denied"],
            &[],
        ),
        (
            "a r",
            "",
            &["cannot create regular file 'r': Permission denied"],
            &[],
        ),
        (
            "a p/n",
            "",
            &["cannot create regular file 'p/n': Permission denied"],
            &[],
        ),
        (
            "-f a p/n",
            "",
            &["cannot create regular file 'p/n': Permission denied"],
            &[],
        ),
        (
            "-f a no/n",
            "",
            &["cannot create regular file 'no/n': No such file or directory"],
            &[],
        ),
        (
            "-f a n/",
            "",
            &["cannot create regular file 'n/': Not a directory"],
            &[],
        ),
        (
            "-r a p",
            "",
            &["cannot create regular file 'p/a': Permission denied"],
            &[],
        ),
        (
            "d n",
            "",
            &["-r not specified; omitting directory 'd'"],
            &[],
        ),
        (
            "d e",
            "",
            &["-r not specified; omitting directory 'd'"],
            &[],
        ),
        (
            "-n d b",
            "",
            &["-r not specified; omitting directory 'd'"],
            &[],
        ),
        (
            "-T d n",
            "",
            &["-r not specified; omitting directory 'd'"],
            &[],
        ),
        (
            "-T d a",
            "",
            &["-r not specified; omitting directory 'd'"],
            &[],
        ),
        (
            "-f d/s e",
            "",
            &["-r not specified; omitting directory 'd/s'"],
            &[],
        ),
        (
            ". e",
            "",
            &["-r not specified; omitting directory '.'"],
            &[],
        ),
        (
            "-T a e",
            "",
            &["cannot overwrite directory 'e' with non-directory 'a'"],
            &[],
        ),
        (
            "-T a d",
            "",
            &["cannot overwrite directory 'd' with non-directory 'a'"],
            &[],
        ),
        (
            "-T a ld",
            "",
            &["cannot overwrite directory 'ld' with non-directory 'a'"],
            &[],
        ),
        (
            "-v a no/n",
            "'a' -> 'no/n'\n",
            &["cannot create regular file 'no/n': No such file or directory"],
            &[],
        ),
        (
            "it's n",
            "",
            &["cannot stat \"it's\": No such file or directory"],
            &[],
        ),
        // The `-v` line comes before the files are opened, and after the checks.
        (
            "-v a dl",
            "'a' -> 'dl'\n",
            &["not writing through dangling symlink 'dl'"],
            &[],
        ),
        (
            "-vf a dl",
            "'a' -> 'dl'\n",
            &["not writing through dangling symlink 'dl'"],
            &[],
        ),
        (
            "-vn a dl",
            "'a' -> 'dl'\n",
            &["not writing through dangling symlink 'dl'"],
            &[],
        ),
        (
            "-rv a dl",
            "'a' -> 'dl'\n",
            &["not writing through dangling symlink 'dl'"],
            &[],
        ),
        (
            "-v w dl",
            "'w' -> 'dl'\n",
            &["cannot open 'w' for reading: Permission denied"],
            &[],
        ),
        (
            "-n w dl",
            "",
            &["cannot open 'w' for reading: Permission denied"],
            &[],
        ),
        (
            "-v a no/n",
            "'a' -> 'no/n'\n",
            &["cannot create regular file 'no/n': No such file or directory"],
            &[],
        ),
        (
            "-v a d/i/x",
            "",
            &["cannot stat 'd/i/x': Not a directory"],
            &[],
        ),
        (
            "-v a loop",
            "",
            &["cannot stat 'loop': Too many levels of symbolic links"],
            &[],
        ),
        (
            "-vT a d",
            "",
            &["cannot overwrite directory 'd' with non-directory 'a'"],
            &[],
        ),
        ("-v a h", "", &["'a' and 'h' are the same file"], &[]),
    ];
    let usage = [
        ("", "missing file operand"),
        ("a", "missing destination file operand after 'a'"),
        ("-- a", "missing destination file operand after 'a'"),
        ("a -r", "missing destination file operand after 'a'"),
        ("-T a", "missing destination file operand after 'a'"),
        ("-T a b e", "extra operand 'e'"),
        ("-T a b e x", "extra operand 'e'"),
        ("-t e", "missing file operand"),
        ("-t no", "missing file operand"),
        ("-t", "option requires an argument -- 't'"),
        ("-rt", "option requires an argument -- 't'"),
        ("-q a b", "invalid option -- 'q'"),
    ];
    let mut rows = rows_of(table, 0o022);
    rows.extend(usage.map(|(args, why)| misuse(args, why)));
    let missing = "cannot stat '': No such file or directory";
    rows.push(row(&["", "n"], "", &[missing], &[]));
    let unmade = "cannot create regular file '': No such file or directory";
    rows.push(row(&["a", ""], "", &[unmade], &[]));
    rows.push(row(&["-n", "a", ""], "", &[unmade], &[]));
    for option in ["-v", "-vf", "-vn", "-rv"] {
        rows.push(row(&[option, "a", ""], "'a' -> ''\n", &[unmade], &[]));
    }
    let unread = "cannot open 'w' for reading: Permission denied";
    rows.push(row(&["-v", "w", ""], "'w' -> ''\n", &[unread], &[]));
    let folder = "cannot overwrite directory '' with non-directory 'a'";
    rows.push(row(&["-T", "a", ""], "", &[folder], &[]));
    rows.push(row(&["-vT", "a", ""], "", &[folder], &[]));
    rows.push(row(&["-nT", "a", ""], "", &[], &[]));
    check_rows("refusals_match_gnu", rows);
}

/// AC-1 and AC-5. Promise class: normative compatibility vector (what GNU copies
/// of a tree, with which modes, and that one entry that cannot be copied does not
/// stop the rest).
#[test]
fn trees_are_copied_as_by_gnu() {
    let again: &[&str] = &["warning: source file 'l' specified more than once"];
    let table: &[Case] = &[
        // A link is copied as a link.
        ("-r l n", "", &[], &["n -> a"]),
        ("-r a l e", "", &[], &["e/a 644 A\n", "e/l -> a"]),
        ("-r l a", "", &["'l' and 'a' are the same file"], &[]),
        ("-r ld n", "", &[], &["n -> d"]),
        ("-r k n", "", &[], &["n 755/", "n/f 644 1\n", "n/l -> ../a"]),
        ("-rn l e", "", &[], &["e/l -> a"]),
        (
            "-rn k n",
            "",
            &[],
            &["n 755/", "n/f 644 1\n", "n/l -> ../a"],
        ),
        ("-r l l e", "", again, &["e/l -> a"]),
        ("-rn l l e", "", again, &["e/l -> a"]),
        // The way to the copy leaves the source by a link: `c/up` leads to `y`.
        (
            "-r c c/up",
            "",
            &[],
            &[
                "y/c 755/",
                "y/c/i 644 C\n",
                "y/c/in -> s",
                "y/c/s 755/",
                "y/c/s/j 644 J\n",
                "y/c/up -> ../y",
            ],
        ),
        (
            "-r c c/up/n",
            "",
            &[],
            &[
                "y/n 755/",
                "y/n/i 644 C\n",
                "y/n/in -> s",
                "y/n/s 755/",
                "y/n/s/j 644 J\n",
                "y/n/up -> ../y",
            ],
        ),
        // Two links are on the way: `g/c` leads to `c`, and `up` out of it. The last
        // one counts.
        (
            "-r c g/c/up/n",
            "",
            &[],
            &[
                "y/n 755/",
                "y/n/i 644 C\n",
                "y/n/in -> s",
                "y/n/s 755/",
                "y/n/s/j 644 J\n",
                "y/n/up -> ../y",
            ],
        ),
        // `li` leads to `y/i`, and one folder of `u` may not be read.
        (
            "-r u li",
            "",
            &[
                "cannot access 'u/z': Permission denied",
                "cannot open 'u/k' for reading: Permission denied",
            ],
            &["y/i/u 755/", "y/i/u/v 644 U\n", "y/i/u/z 0/"],
        ),
        // `c/up` leads to `y`.
        ("-r c/s c/up", "", &[], &["y/s 755/", "y/s/j 644 J\n"]),
        (
            "-R d e",
            "",
            &[],
            &["e/d 755/", "e/d/i 644 I\n", "e/d/s 700/", "e/d/s/j 644 J\n"],
        ),
        (
            "-r d/. e",
            "",
            &[],
            &["e/i 644 I\n", "e/s 700/", "e/s/j 644 J\n"],
        ),
        (
            "-r a d e",
            "",
            &[],
            &[
                "e/a 644 A\n",
                "e/d 755/",
                "e/d/i 644 I\n",
                "e/d/s 700/",
                "e/d/s/j 644 J\n",
            ],
        ),
        (
            "-r d n",
            "",
            &[],
            &["n 755/", "n/i 644 I\n", "n/s 700/", "n/s/j 644 J\n"],
        ),
        (
            "-R d n",
            "",
            &[],
            &["n 755/", "n/i 644 I\n", "n/s 700/", "n/s/j 644 J\n"],
        ),
        (
            "-rR d n",
            "",
            &[],
            &["n 755/", "n/i 644 I\n", "n/s 700/", "n/s/j 644 J\n"],
        ),
        (
            "d -r n",
            "",
            &[],
            &["n 755/", "n/i 644 I\n", "n/s 700/", "n/s/j 644 J\n"],
        ),
        (
            "-v -r d n",
            "'d' -> 'n'\n'd/i' -> 'n/i'\n'd/s' -> 'n/s'\n'd/s/j' -> 'n/s/j'\n",
            &[],
            &["n 755/", "n/i 644 I\n", "n/s 700/", "n/s/j 644 J\n"],
        ),
        (
            "-rv d e",
            "'d' -> 'e/d'\n'd/i' -> 'e/d/i'\n'd/s' -> 'e/d/s'\n'd/s/j' -> 'e/d/s/j'\n",
            &[],
            &["e/d 755/", "e/d/i 644 I\n", "e/d/s 700/", "e/d/s/j 644 J\n"],
        ),
        (
            "-rv d/ e",
            "'d/' -> 'e/d'\n'd/i' -> 'e/d/i'\n'd/s' -> 'e/d/s'\n'd/s/j' -> 'e/d/s/j'\n",
            &[],
            &["e/d 755/", "e/d/i 644 I\n", "e/d/s 700/", "e/d/s/j 644 J\n"],
        ),
        (
            "-rv d// e//",
            "'d//' -> 'e/d'\n'd/i' -> 'e/d/i'\n'd/s' -> 'e/d/s'\n'd/s/j' -> 'e/d/s/j'\n",
            &[],
            &["e/d 755/", "e/d/i 644 I\n", "e/d/s 700/", "e/d/s/j 644 J\n"],
        ),
        (
            "-rv d/. e",
            "'d/./i' -> 'e/./i'\n'd/./s' -> 'e/./s'\n'd/./s/j' -> 'e/./s/j'\n",
            &[],
            &["e/i 644 I\n", "e/s 700/", "e/s/j 644 J\n"],
        ),
        (
            "-rv d/. n",
            "'d/.' -> 'n'\n'd/./i' -> 'n/i'\n'd/./s' -> 'n/s'\n'd/./s/j' -> 'n/s/j'\n",
            &[],
            &["n 755/", "n/i 644 I\n", "n/s 700/", "n/s/j 644 J\n"],
        ),
        (
            "-rv ./d e",
            "'./d' -> 'e/d'\n'./d/i' -> 'e/d/i'\n'./d/s' -> 'e/d/s'\n'./d/s/j' -> 'e/d/s/j'\n",
            &[],
            &["e/d 755/", "e/d/i 644 I\n", "e/d/s 700/", "e/d/s/j 644 J\n"],
        ),
        (
            "-rvT d ./n/",
            "'d' -> './n/'\n'd/i' -> './n/i'\n'd/s' -> './n/s'\n'd/s/j' -> './n/s/j'\n",
            &[],
            &["n 755/", "n/i 644 I\n", "n/s 700/", "n/s/j 644 J\n"],
        ),
        (
            "-r d n/",
            "",
            &[],
            &["n 755/", "n/i 644 I\n", "n/s 700/", "n/s/j 644 J\n"],
        ),
        (
            "-r ld/ n",
            "",
            &[],
            &["n 755/", "n/i 644 I\n", "n/s 700/", "n/s/j 644 J\n"],
        ),
        (
            "-T -r d e",
            "",
            &[],
            &["e/i 644 I\n", "e/s 700/", "e/s/j 644 J\n"],
        ),
        ("-rT p e", "", &[], &["e/q 644 Q\n"]),
        ("-rT p d", "", &[], &["d/q 644 Q\n"]),
        ("-rT e p", "", &[], &[]),
        ("-r p n", "", &[], &["n 555/", "n/q 644 Q\n"]),
        ("-r p e", "", &[], &["e/p 555/", "e/p/q 644 Q\n"]),
        ("-r st n", "", &[], &["n 1755/"]),
        ("-r y n", "", &[], &["n 755/", "n/i 755/"]),
        (
            "-r m e",
            "",
            &[],
            &["e/m 755/", "e/m/d 755/", "e/m/d/i 600 M\n"],
        ),
        (
            "-rv m/d d",
            "'m/d' -> 'd/d'\n'm/d/i' -> 'd/d/i'\n",
            &[],
            &["d/d 755/", "d/d/i 600 M\n"],
        ),
        ("-rvT m/d d", "'m/d/i' -> 'd/i'\n", &[], &["d/i 644 M\n"]),
        (
            "-rvT d m",
            "'d/i' -> 'm/i'\n'd/s' -> 'm/s'\n'd/s/j' -> 'm/s/j'\n",
            &[],
            &["m/i 644 I\n", "m/s 700/", "m/s/j 644 J\n"],
        ),
        (
            "-r d m",
            "",
            &[],
            &["m/d/i 600 I\n", "m/d/s 700/", "m/d/s/j 644 J\n"],
        ),
        ("-rn d m", "", &[], &["m/d/s 700/", "m/d/s/j 644 J\n"]),
        ("-rnT m/d d", "", &[], &[]),
        ("-rnT m/d y", "", &[], &[]),
        ("-rnT d d", "", &[], &[]),
        (
            "-rvn d e",
            "'d' -> 'e/d'\n'd/i' -> 'e/d/i'\n'd/s' -> 'e/d/s'\n'd/s/j' -> 'e/d/s/j'\n",
            &[],
            &["e/d 755/", "e/d/i 644 I\n", "e/d/s 700/", "e/d/s/j 644 J\n"],
        ),
        ("-rT d/s d", "", &[], &["d/j 644 J\n"]),
        (
            "-r d e/no/x",
            "",
            &["cannot create directory 'e/no/x': No such file or directory"],
            &[],
        ),
        (
            "-r d no/n",
            "",
            &["cannot create directory 'no/n': No such file or directory"],
            &[],
        ),
        (
            "-r d no/n/",
            "",
            &["cannot create directory 'no/n/': No such file or directory"],
            &[],
        ),
        (
            "-r d n/.",
            "",
            &["cannot create directory 'n/.': No such file or directory"],
            &[],
        ),
        (
            "-r d p",
            "",
            &["cannot create directory 'p/d': Permission denied"],
            &[],
        ),
        (
            "-rT d/s p",
            "",
            &["cannot create regular file 'p/j': Permission denied"],
            &[],
        ),
        (
            "-r d a",
            "",
            &["cannot overwrite non-directory 'a' with directory 'd'"],
            &[],
        ),
        ("-r d a/", "", &["cannot stat 'a/': Not a directory"], &[]),
        ("-r d a/n", "", &["cannot stat 'a/n': Not a directory"], &[]),
        (
            "-r d/. a",
            "",
            &["cannot overwrite non-directory 'a' with directory 'd/.'"],
            &[],
        ),
        (
            "-rf d a",
            "",
            &["cannot overwrite non-directory 'a' with directory 'd'"],
            &[],
        ),
        (
            "-rn d b",
            "",
            &["cannot overwrite non-directory 'b' with directory 'd'"],
            &[],
        ),
        (
            "-r d lb",
            "",
            &["cannot overwrite non-directory 'lb' with directory 'd'"],
            &[],
        ),
        (
            "-r d dl",
            "",
            &["cannot overwrite non-directory 'dl' with directory 'd'"],
            &[],
        ),
        (
            "-r d dl/",
            "",
            &["cannot create directory 'dl/': File exists"],
            &[],
        ),
        (
            "-r d loop",
            "",
            &["cannot overwrite non-directory 'loop' with directory 'd'"],
            &[],
        ),
        (
            "-rf d dl",
            "",
            &["cannot overwrite non-directory 'dl' with directory 'd'"],
            &[],
        ),
        (
            "-rT d lds",
            "",
            &["cannot overwrite non-directory 'lds' with directory 'd'"],
            &[],
        ),
        (
            "-rT y d",
            "",
            &["cannot overwrite non-directory 'd/i' with directory 'y/i'"],
            &[],
        ),
        (
            "-rT m/d y",
            "",
            &["cannot overwrite directory 'y/i' with non-directory 'm/d/i'"],
            &[],
        ),
        (
            "-rv u n",
            "'u' -> 'n'\n'u/k' -> 'n/k'\n'u/v' -> 'n/v'\n'u/z' -> 'n/z'\n",
            &[
                "cannot access 'u/z': Permission denied",
                "cannot open 'u/k' for reading: Permission denied",
            ],
            &["n 755/", "n/v 644 U\n", "n/z 0/"],
        ),
        (
            "-r u/z n",
            "",
            &["cannot access 'u/z': Permission denied"],
            &["n 0/"],
        ),
        (
            "-rT u e",
            "",
            &[
                "cannot access 'u/z': Permission denied",
                "cannot open 'u/k' for reading: Permission denied",
            ],
            &["e/v 644 U\n", "e/z 0/"],
        ),
        (
            "-r no n",
            "",
            &["cannot stat 'no': No such file or directory"],
            &[],
        ),
        (
            "-r d/i/x n",
            "",
            &["cannot stat 'd/i/x': Not a directory"],
            &[],
        ),
        (
            "-rnT d ld",
            "",
            &["cannot overwrite non-directory 'ld' with directory 'd'"],
            &[],
        ),
        ("-rnT ld/ d", "", &[], &[]),
        (
            "-rn d g",
            "",
            &["cannot overwrite non-directory 'g/d' with directory 'd'"],
            &[],
        ),
        ("-r d g", "", &["'d' and 'g/d' are the same file"], &[]),
    ];
    check_rows("trees_are_copied_as_by_gnu", rows_of(table, 0o022));
}

/// AC-2. Promise class: normative compatibility vector (GNU's messages), and
/// durable invariant.
///
/// MEASURED: for source and copy that are one file, by the same path, another
/// path, a link, a hard link or a folder's link, the message and that no file
/// has changed, its text included. CLAIMED: a copy never empties its source. THE
/// GAP: no row changes a name while the tool runs. The tool writes in place and
/// cuts at the end, so that would lose nothing either, but it is not shown here.
#[test]
fn a_copy_never_empties_its_source() {
    let table: &[Case] = &[
        ("a a", "", &["'a' and 'a' are the same file"], &[]),
        ("a ./a", "", &["'a' and './a' are the same file"], &[]),
        ("a .", "", &["'a' and './a' are the same file"], &[]),
        ("a ./", "", &["'a' and './a' are the same file"], &[]),
        ("-T a a", "", &["'a' and 'a' are the same file"], &[]),
        ("-f a a", "", &["'a' and 'a' are the same file"], &[]),
        ("-r a a", "", &["'a' and 'a' are the same file"], &[]),
        ("a h", "", &["'a' and 'h' are the same file"], &[]),
        ("-f a h", "", &["'a' and 'h' are the same file"], &[]),
        ("-f h a", "", &["'h' and 'a' are the same file"], &[]),
        ("a l", "", &["'a' and 'l' are the same file"], &[]),
        ("-f a l", "", &["'a' and 'l' are the same file"], &[]),
        ("-T a l", "", &["'a' and 'l' are the same file"], &[]),
        ("l a", "", &["'l' and 'a' are the same file"], &[]),
        ("-f l a", "", &["'l' and 'a' are the same file"], &[]),
        ("l l", "", &["'l' and 'l' are the same file"], &[]),
        ("b lb", "", &["'b' and 'lb' are the same file"], &[]),
        ("w w", "", &["'w' and 'w' are the same file"], &[]),
        ("r r", "", &["'r' and 'r' are the same file"], &[]),
        ("-f r r", "", &["'r' and 'r' are the same file"], &[]),
        ("-r a l", "", &["'a' and 'l' are the same file"], &[]),
        ("-r a h", "", &["'a' and 'h' are the same file"], &[]),
        ("d/i ld", "", &["'d/i' and 'ld/i' are the same file"], &[]),
        ("ld/i d", "", &["'ld/i' and 'd/i' are the same file"], &[]),
        (
            "-t ld d/i",
            "",
            &["'d/i' and 'ld/i' are the same file"],
            &[],
        ),
        ("-rT d d", "", &["'d' and 'd' are the same file"], &[]),
        ("-rT d ./d", "", &["'d' and './d' are the same file"], &[]),
        ("-rT d ld", "", &["'d' and 'ld' are the same file"], &[]),
        ("-r d/s d", "", &["'d/s' and 'd/s' are the same file"], &[]),
    ];
    check_rows("a_copy_never_empties_its_source", rows_of(table, 0o022));
}

/// AC-1 and AC-3. Promise class: normative compatibility vector (GNU's modes
/// under four masks).
#[test]
fn modes_follow_the_source_and_the_mask() {
    let mut rows = Vec::new();
    let mut under = |mask, table: &[Case]| rows.extend(rows_of(table, mask));
    under(
        0o077,
        &[
            ("a n", "", &[], &["n 600 A\n"]),
            ("x n", "", &[], &["n 700 X\n"]),
            ("t n", "", &[], &["n 600 T\n"]),
            ("su n", "", &[], &["n 700 S\n"]),
            ("r n", "", &[], &["n 400 R\n"]),
            ("-f a r", "", &[], &["r 600 A\n"]),
            (
                "-r d n",
                "",
                &[],
                &["n 700/", "n/i 600 I\n", "n/s 700/", "n/s/j 600 J\n"],
            ),
            ("-r st n", "", &[], &["n 1700/"]),
            ("-r p n", "", &[], &["n 500/", "n/q 600 Q\n"]),
            (
                "-r d e",
                "",
                &[],
                &["e/d 700/", "e/d/i 600 I\n", "e/d/s 700/", "e/d/s/j 600 J\n"],
            ),
        ],
    );
    under(
        0o027,
        &[
            ("a n", "", &[], &["n 640 A\n"]),
            ("x n", "", &[], &["n 750 X\n"]),
            ("t n", "", &[], &["n 600 T\n"]),
            ("su n", "", &[], &["n 750 S\n"]),
            ("r n", "", &[], &["n 440 R\n"]),
            ("-f a r", "", &[], &["r 640 A\n"]),
            (
                "-r d n",
                "",
                &[],
                &["n 750/", "n/i 640 I\n", "n/s 700/", "n/s/j 640 J\n"],
            ),
            ("-r st n", "", &[], &["n 1750/"]),
            ("-r p n", "", &[], &["n 550/", "n/q 640 Q\n"]),
            (
                "-r d e",
                "",
                &[],
                &["e/d 750/", "e/d/i 640 I\n", "e/d/s 700/", "e/d/s/j 640 J\n"],
            ),
        ],
    );
    under(
        0,
        &[
            ("a n", "", &[], &["n 644 A\n"]),
            ("x n", "", &[], &["n 755 X\n"]),
            ("t n", "", &[], &["n 600 T\n"]),
            ("su n", "", &[], &["n 755 S\n"]),
            ("r n", "", &[], &["n 444 R\n"]),
            ("-f a r", "", &[], &["r 644 A\n"]),
            (
                "-r d n",
                "",
                &[],
                &["n 755/", "n/i 644 I\n", "n/s 700/", "n/s/j 644 J\n"],
            ),
            ("-r st n", "", &[], &["n 1777/"]),
            ("-r p n", "", &[], &["n 555/", "n/q 644 Q\n"]),
            (
                "-r d e",
                "",
                &[],
                &["e/d 755/", "e/d/i 644 I\n", "e/d/s 700/", "e/d/s/j 644 J\n"],
            ),
        ],
    );
    under(
        0o200,
        &[
            ("a n", "", &[], &["n 444 A\n"]),
            ("x n", "", &[], &["n 555 X\n"]),
            ("t n", "", &[], &["n 400 T\n"]),
            ("su n", "", &[], &["n 555 S\n"]),
            ("r n", "", &[], &["n 444 R\n"]),
            ("-f a r", "", &[], &["r 444 A\n"]),
            (
                "-r d n",
                "",
                &[],
                &["n 555/", "n/i 444 I\n", "n/s 500/", "n/s/j 444 J\n"],
            ),
            ("-r st n", "", &[], &["n 1577/"]),
            ("-r p n", "", &[], &["n 555/", "n/q 444 Q\n"]),
            (
                "-r d e",
                "",
                &[],
                &["e/d 555/", "e/d/i 444 I\n", "e/d/s 500/", "e/d/s/j 444 J\n"],
            ),
        ],
    );
    check_rows("modes_follow_the_source_and_the_mask", rows);
}

/// AC-1. Promise class: normative compatibility vector (GNU's exit code and
/// message when a `-v` line is lost, and that the copies are made all the same).
#[test]
fn lost_lines_match_gnu() {
    let with_reason = "write error: No space left on device";
    let missing = "cannot stat 'no': No such file or directory";
    let twice = "warning: source file 'a' specified more than once";
    let omitted = "-r not specified; omitting directory 'd'";
    let copied: &[&str] = &["e/a 644 A\n"];
    let table: [(&str, &[&str], &[&str]); 5] = [
        ("-v a n", &[with_reason], &["n 644 A\n"]),
        ("-v a a e", &[twice, "write error"], copied),
        ("-v a d e", &[omitted, "write error"], copied),
        ("-v no a e", &[missing, with_reason], copied),
        ("-v a no e", &[missing, "write error"], copied),
    ];
    let rows = table.map(|(args, why, changes)| Row {
        stdout_is: Stdout::Full,
        ..row(&words(args), "", why, changes)
    });
    check_rows("lost_lines_match_gnu", rows.into());
}

/// Promise class: transition sentinel for the divergences in the tool's text.
/// Each row says what GNU does. A row retires when the tool gains the option or
/// the host gains what it lacks here.
#[test]
fn each_divergence_is_as_stated() {
    let of = |args: &str, why: &[&str], changes: &[&str]| row(&words(args), "", why, changes);
    let pipe = "not copying special file 'ff'";
    let again = |name: &str| format!("warning: source file '{name}' specified more than once");
    let inside =
        |from: &str, to: &str| format!("cannot copy a directory, '{from}', into itself, '{to}'");
    let mut rows = vec![
        // GNU makes a pipe.
        of("-r ff n", &[pipe], &[]),
        of("-r ff a e", &[pipe], &["e/a 644 A\n"]),
        // With -n too, where the name is free.
        of("-rn ff e", &[pipe], &[]),
        // GNU makes one, and gives the same warning.
        of("-r ff ff e", &[pipe, &again("ff")], &[]),
        // GNU copies a part of the tree first.
        of("-r d d", &[&inside("d", "d/d")], &[]),
        of("-r d d/n", &[&inside("d", "d/n")], &[]),
        of("-r d d/s", &[&inside("d", "d/s/d")], &[]),
        of(
            "-r d d d/s",
            &[
                &inside("d", "d/s/d"),
                "warning: source directory 'd' specified more than once",
            ],
            &[],
        ),
        of("-r d ./d/s/n", &[&inside("d", "./d/s/n")], &[]),
        of("-r d ld", &[&inside("d", "ld/d")], &[]),
        of("-rT d d/s", &[&inside("d", "d/s")], &[]),
        of("-rn d d", &[&inside("d", "d/d")], &[]),
        of("-r . e", &[&inside(".", "e/.")], &[]),
        of("-r . d/n", &[&inside(".", "d/n")], &[]),
        // The same through a link: `lds` leads to `d/s`, `c/in` to `c/s`, and `c/up`
        // to `y`.
        of("-r d lds", &[&inside("d", "lds/d")], &[]),
        of("-r d g/lz/s", &[&inside("d", "g/lz/s/d")], &[]),
        of("-r c c/s", &[&inside("c", "c/s/c")], &[]),
        of("-r c c/in", &[&inside("c", "c/in/c")], &[]),
        of("-r y c/up", &[&inside("y", "c/up/y")], &[]),
        of("-r . lds", &[&inside(".", "lds/.")], &[]),
        of("-r . c/up", &[&inside(".", "c/up/.")], &[]),
        // GNU copies a part and says `will not create hard link 'c/in/n/s/n' to
        // directory 'c/in/n'`.
        of("-r c c/in/n", &[&inside("c", "c/in/n")], &[]),
        of("-r y g/c/up/n", &[&inside("y", "g/c/up/n")], &[]),
        // GNU's mode is 644.
        Row {
            mask: 0o111,
            ..of("x n", &[], &["n 755 X\n"])
        },
        // GNU's mode is 355.
        Row {
            mask: 0o400,
            ..of("x n", &[], &["n 255 ?"])
        },
    ];
    // GNU prints its own text.
    let mut version = of("--version", &[], &[]);
    version.stdout = vec!["cp (Ken examples)".into()];
    rows.push(version);
    let mut help = of("--he -Q", &[], &[]);
    help.stdout = HELP.lines().map(Into::into).collect();
    help.stdout.sort();
    rows.push(help);
    // GNU ends by SIGPIPE, and prints nothing either.
    let mut gone = of("-v a n", &[], &["n 644 A\n"]);
    gone.code = 1;
    gone.stdout_is = Stdout::Gone;
    rows.push(gone);
    check_rows("each_divergence_is_as_stated", rows);
}

/// What a run of `ken run` came to.
struct Ran {
    code: Option<i32>,
    stdout: String,
    stderr: String,
}

/// Runs the tool through `ken run` in `dir`, with the C functions of `library`
/// before those of the C library, and stdout where `redirection` puts it.
fn ken_run(dir: &Path, args: &[&str], library: Option<&str>, redirection: &str) -> Ran {
    let out = tempfile::tempdir_in("/tmp").unwrap();
    let output = |name: &str| File::create(out.path().join(name)).unwrap();
    let mut command = Command::new("/bin/sh");
    command
        .args(["-c", &format!("umask 022; exec \"$@\" {redirection}"), "sh"])
        .arg(env!("CARGO_BIN_EXE_ken"))
        .arg("run")
        .arg(tool())
        .arg("--")
        .args(args)
        .current_dir(dir)
        .env_remove("RUST_MIN_STACK")
        .env_remove("POSIXLY_CORRECT")
        .stdin(Stdio::null())
        .stdout(output("stdout"))
        .stderr(output("stderr"));
    if let Some(functions) = library {
        let (source, built) = (out.path().join("lib.c"), out.path().join("lib.so"));
        let start = "#define _GNU_SOURCE\n#include <dlfcn.h>\n#include <errno.h>\n\
                     #include <fcntl.h>\n#include <stdio.h>\n#include <sys/stat.h>\n\
                     #include <unistd.h>\n";
        std::fs::write(&source, format!("{start}{functions}")).unwrap();
        let mut cc = Command::new("cc");
        cc.args(["-shared", "-fPIC", "-o"]).arg(&built).arg(&source);
        assert!(cc.arg("-ldl").status().unwrap().success(), "compile lib.c");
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
            panic!("ken run exceeded {RUN:?}");
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    eprintln!("cp {args:?}: {:?} (watchdog {RUN:?})", started.elapsed());
    let read = |name: &str| std::fs::read_to_string(out.path().join(name)).unwrap();
    Ran {
        code: status.code(),
        stdout: read("stdout"),
        stderr: read("stderr"),
    }
}

/// Octets that differ from one place to the next.
fn octets(length: usize) -> Vec<u8> {
    (0..length).map(|at| (at * 7 + at / 251) as u8).collect()
}

/// The copies are a normative compatibility vector: GNU gave the same contents.
/// Their space on the disk is a divergence, and pins the tool's own answer. Two
/// files have a hole at the start, in the middle and at the end, and the second
/// chunk is all hole. One copy is new. The other goes over a longer
/// file without zeros, so a hole that is passed over would show its old octets.
/// GNU's copies had holes too, and took no more space than the sources.
#[test]
fn holes_in_a_file_are_copied_as_zeros() {
    let dir = tempfile::tempdir_in("/tmp").unwrap();
    let mut contents = vec![0; 2 * CHUNK + 40_000];
    contents[20_000..20_003].copy_from_slice(b"one");
    contents[2 * CHUNK + 4_000..2 * CHUNK + 4_003].copy_from_slice(b"two");
    for name in ["s", "t"] {
        let file = File::create(dir.path().join(name)).unwrap();
        file.set_len(contents.len() as u64).unwrap();
        file.write_all_at(b"one", 20_000).unwrap();
        file.write_all_at(b"two", 2 * CHUNK as u64 + 4_000).unwrap();
    }
    std::fs::create_dir(dir.path().join("e")).unwrap();
    std::fs::write(dir.path().join("e/t"), vec![b'X'; contents.len() + 20_000]).unwrap();
    let ran = ken_run(dir.path(), &["s", "t", "e"], None, "");
    assert_eq!(
        (ran.code, ran.stdout.as_str(), ran.stderr.as_str()),
        (Some(0), "", "")
    );
    let space = |name: &str| std::fs::metadata(dir.path().join(name)).unwrap().blocks() * 512;
    for name in ["s", "t", "e/s", "e/t"] {
        let seen = std::fs::read(dir.path().join(name)).unwrap();
        assert!(seen == contents, "{name} has other contents");
    }
    for (source, copy) in [("s", "e/s"), ("t", "e/t")] {
        assert!(space(source) < contents.len() as u64, "{source} has holes");
        assert!(space(copy) >= contents.len() as u64, "{copy} has holes");
    }
}

/// Writes a line to `LOG` before each write to a file: the file's mode, its
/// length, and the offset and length of the write.
const LOGGING: &str = r#"
ssize_t pwrite64(int fd, const void *buf, size_t count, off64_t offset) {
  static ssize_t (*next)(int, const void *, size_t, off64_t) = 0;
  if (!next) next = dlsym(RTLD_NEXT, "pwrite64");
  struct stat64 st;
  fstat64(fd, &st);
  FILE *log = fopen("LOG", "a");
  fprintf(log, "%o %ld %ld %zu\n", st.st_mode & 07777, (long)st.st_size, (long)offset, count);
  fclose(log);
  return next(fd, buf, count, offset);
}
"#;

/// AC-3 and AC-4. Promise class: durable invariant.
///
/// MEASURED: the mode and length of the copy before each write, seen from below
/// the tool, for a new file and for an existing longer one, and the copies'
/// octets. CLAIMED: a new file has its source's mode before its first octet, a
/// file longer than the largest read is copied in pieces, and an existing file
/// is not emptied first. THE GAP: the writes are seen where the C library makes
/// them, so a write by any other way would not be.
#[test]
fn a_copy_has_its_mode_before_its_first_octet() {
    let dir = tempfile::tempdir_in("/tmp").unwrap();
    let long = octets(2 * CHUNK + 5);
    let source = dir.path().join("private");
    std::fs::write(&source, &long).unwrap();
    std::fs::set_permissions(&source, PermissionsExt::from_mode(0o600)).unwrap();
    let old = dir.path().join("old");
    std::fs::write(&old, octets(3 * CHUNK)).unwrap();
    std::fs::set_permissions(&old, PermissionsExt::from_mode(0o640)).unwrap();
    let log = dir.path().join("LOG");
    let run = |name: &str| {
        let library = LOGGING.replace("LOG", log.to_str().unwrap());
        let ran = ken_run(dir.path(), &["private", name], Some(&library), "");
        assert_eq!((ran.code, ran.stderr.as_str()), (Some(0), ""));
        assert!(
            std::fs::read(dir.path().join(name)).unwrap() == long,
            "{name}"
        );
        let seen = std::fs::read_to_string(&log).unwrap();
        std::fs::remove_file(&log).unwrap();
        seen
    };
    assert_eq!(
        run("new"),
        "600 0 0 65536\n600 65536 65536 65536\n600 131072 131072 5\n"
    );
    assert_eq!(
        run("old"),
        "640 196608 0 65536\n640 196608 65536 65536\n640 196608 131072 5\n"
    );
    let mode = |name: &str| {
        let metadata = std::fs::metadata(dir.path().join(name)).unwrap();
        metadata.mode() & 0o7777
    };
    assert_eq!((mode("new"), mode("old")), (0o600, 0o640));
}

/// APP-COREUTILS-CP-LINKS-AND-ATTRIBUTES AC-3. Promise class: durable invariant.
///
/// MEASURED: with `-a`, the modes of the new folder and of the new file at each write, seen
/// from below the tool, and the modes at the end; and the modes that are left when every
/// write fails. The sources have rights for others, and one has the set-user-ID bit.
/// CLAIMED: only the owner can go into a new folder while it is filled, a file has the
/// permissions of its source before its first octet and the set-user-ID bit after the last
/// one, and a copy that fails has no right that its source lacks. THE GAP: a run that is
/// killed is not seen; the folder is then left for its owner only, as at each write here.
#[test]
fn nothing_is_open_to_more_people_than_its_source() {
    const MODES: &str = r#"
ssize_t pwrite64(int fd, const void *buf, size_t count, off64_t offset) {
  static ssize_t (*next)(int, const void *, size_t, off64_t) = 0;
  if (!next) next = dlsym(RTLD_NEXT, "pwrite64");
  struct stat file, folder;
  fstat(fd, &file);
  stat("n", &folder);
  FILE *log = fopen("LOG", "a");
  fprintf(log, "%o in %o\n", file.st_mode & 07777, folder.st_mode & 07777);
  fclose(log);
  if (FAILS) { errno = ENOSPC; return -1; }
  return next(fd, buf, count, offset);
}
"#;
    let kept = tempfile::tempdir_in("/tmp").unwrap();
    let log = kept.path().join("log");
    for fails in [false, true] {
        let dir = tempfile::tempdir_in("/tmp").unwrap();
        let root = dir.path();
        std::fs::create_dir(root.join("t")).unwrap();
        let entries = [("t/f", 0o604), ("t/su", 0o4711), ("t", 0o755)];
        for (name, mode) in entries {
            if name != "t" {
                std::fs::write(root.join(name), name).unwrap();
            }
            std::fs::set_permissions(root.join(name), PermissionsExt::from_mode(mode)).unwrap();
        }
        let library = MODES
            .replace("LOG", log.to_str().unwrap())
            .replace("FAILS", if fails { "1" } else { "0" });
        let ran = ken_run(root, &["-a", "t", "n"], Some(&library), "");
        let mut modes: Vec<String> = std::fs::read_to_string(&log)
            .unwrap()
            .lines()
            .map(str::to_owned)
            .collect();
        modes.sort();
        assert_eq!(modes, ["604 in 700", "711 in 700"]);
        std::fs::remove_file(&log).unwrap();
        for (name, source) in entries {
            let copy = std::fs::metadata(root.join(name.replacen('t', "n", 1))).unwrap();
            let mode = copy.mode() & 0o7777;
            assert_eq!(mode & !source, 0, "{name}: {mode:o}, fails: {fails}");
            assert!(fails || mode == source, "{name}: {mode:o}");
        }
        let why = |name: &str| format!("cp: error writing 'n/{name}': No space left on device");
        let expected = match fails {
            true => vec![why("f"), why("su")],
            false => Vec::new(),
        };
        assert_eq!(sorted(ran.stderr.lines()), expected);
        assert_eq!(ran.code, Some(fails.into()));
    }
}

/// APP-COREUTILS-CP-LINKS-AND-ATTRIBUTES. Promise class: durable invariant.
///
/// MEASURED: the message, the exit code and all files when a second file `z` takes the
/// name of the copy after its octets and its times. CLAIMED: the set-user-ID bit is given
/// only while the name leads to the copy. THE GAP: a swap between that look and the change
/// of the mode; the tool finds it out afterwards, from the file that it holds.
#[cfg(target_arch = "x86_64")]
#[test]
fn a_special_bit_does_not_go_to_another_file() {
    let dir = tempfile::tempdir_in("/tmp").unwrap();
    let root = dir.path();
    for (name, mode) in [("s", 0o4711), ("z", 0o755)] {
        std::fs::write(root.join(name), name).unwrap();
        std::fs::set_permissions(root.join(name), PermissionsExt::from_mode(mode)).unwrap();
    }
    let library = name_swap::functions("", r#"if (sets_times) swap("n", "z");"#);
    let ran = ken_run(root, &["-p", "s", "n"], Some(&library), "");
    assert_eq!(
        (ran.code, ran.stderr.as_str()),
        (
            Some(1),
            "cp: skipping file 'n', as it was replaced while being copied\n"
        )
    );
    // `n` is the file that was `z`.
    let found: Vec<String> = left(root)
        .into_iter()
        .map(|(name, what)| format!("{name} {what}"))
        .collect();
    assert_eq!(found, ["n 755 z", "s 4711 s", "z 711 s"]);
}

/// RT-FS-METADATA-OF-AN-OPEN-FILE AC-4. Promise class: durable invariant.
///
/// MEASURED: the exit code, the message and all files, when a second file `z`
/// has the name of the new copy, of an old copy or of the source at one exact
/// point of the run and not before. The swap is made at a system call of the
/// host, so no row depends on time. CLAIMED: the tool reads and writes only the
/// file that it looked at, and no octet goes into a new file without its mode.
/// Each comparison has a row that needs it: the mode of the new file, its
/// identity, the identity of an old copy, and that of the source. THE GAP: a
/// swap after the last look cannot be seen; a new file has its mode by then.
#[cfg(target_arch = "x86_64")]
#[test]
fn a_file_that_was_replaced_is_not_read_or_written() {
    let made = r#"if (call == SYS_openat && (flags & O_EXCL)) swap("n", "z");"#;
    let mode_given = r#"if (gives_mode) swap("n", "z");"#;
    let around_mode = [made, mode_given].concat();
    let old_opened = r#"if (opens("old", O_WRONLY)) swap("old", "z");"#;
    let source_opened = r#"if (opens("s", O_RDONLY)) swap("s", "z");"#;
    let (s, old, z) = (("s", 0o640, "S"), ("old", 0o644, "O"), ("z", 0o644, "Z"));
    for (before, after, name, skipped, left) in [
        // Between the making of the copy and its mode: `z` gets the mode, and the
        // new file is open to others.
        (
            "",
            made,
            "n",
            "n",
            vec![("n", 0o640, "Z"), old, s, ("z", 0o644, "")],
        ),
        // After the mode, which the new file has.
        (
            "",
            mode_given,
            "n",
            "n",
            vec![("n", 0o644, "Z"), old, s, ("z", 0o640, "")],
        ),
        // Only while the mode is given. The name leads to the new file again.
        (
            "",
            &around_mode,
            "n",
            "n",
            vec![("n", 0o644, ""), old, s, ("z", 0o640, "Z")],
        ),
        // Only while the file is opened. Its name leads to it again.
        (old_opened, old_opened, "old", "old", vec![old, s, z]),
        (source_opened, source_opened, "n", "s", vec![old, s, z]),
    ] {
        let dir = tempfile::tempdir_in("/tmp").unwrap();
        for (name, mode, text) in [s, old, z] {
            let path = dir.path().join(name);
            std::fs::write(&path, text).unwrap();
            std::fs::set_permissions(&path, PermissionsExt::from_mode(mode)).unwrap();
        }
        let library = name_swap::functions(before, after);
        let ran = ken_run(dir.path(), &["s", name], Some(&library), "");
        let message =
            format!("cp: skipping file '{skipped}', as it was replaced while being copied\n");
        let expected: Vec<_> = left
            .into_iter()
            .map(|(name, mode, text)| (name.to_owned(), format!("{mode:o} {text}")))
            .collect();
        let mut seen: Vec<_> = std::fs::read_dir(dir.path())
            .unwrap()
            .map(|entry| {
                let entry = entry.unwrap();
                let mode = entry.metadata().unwrap().mode() & 0o7777;
                let text = std::fs::read_to_string(entry.path()).unwrap();
                let name = entry.file_name().into_string().unwrap();
                (name, format!("{mode:o} {text}"))
            })
            .collect();
        seen.sort();
        assert!(
            (ran.code, &ran.stderr, &seen) == (Some(1), &message, &expected),
            "before: {before}\nafter: {after}\ngave {:?}\n{}{seen:#?}\nnot {expected:#?}",
            ran.code,
            ran.stderr
        );
    }
}

/// AC-6 of APP-COREUTILS-CP-CHOWN-AND-INSTALL-DIFFERENCES. Promise class: normative compatibility
/// vector: GNU 9.7 gave each message and each exit code here.
///
/// MEASURED: the messages, the exit code and all entries, when an entry comes into the folder
/// `e` after the tool has made it and before the next system call that opens something.
/// CLAIMED: GNU takes each name in a folder that it has just made for a free one, and so does
/// the tool. So what has come there stays, with `-b`, `-f`, `-n` and `--remove-destination` too.
/// Only a link that `-f` makes and the second name of a copy take its place. THE GAP: an entry
/// that comes just before a link is put in its place.
#[cfg(target_arch = "x86_64")]
#[test]
fn what_comes_into_a_new_folder_stays() {
    let appears = r#"
        struct stat about;
        if (!lstat("e", &about) && !lstat("mine", &about))
          syscall(SYS_renameat2, AT_FDCWD, "mine", AT_FDCWD, NAME, 1 /* RENAME_NOREPLACE */);"#;
    let exists = |what: &str| format!("cp: cannot create {what}: File exists\n");
    let file = || exists("regular file 'e/a'");
    let link = || exists("symbolic link 'e/l'");
    let folder = || exists("directory 'e/s'");
    let dangling = || "cp: not writing through dangling symlink 'e/a'\n".to_owned();
    let taken = || "cp: cannot create hard link 'e/a' to 'd/a': File exists\n".to_owned();
    // What comes, under which name, the options, and the message. Without one it is replaced.
    for (kind, name, options, message) in [
        ("file", "e/a", "-r", Some(file())),
        ("file", "e/a", "-a", Some(file())),
        ("file", "e/a", "-rb", Some(file())),
        ("file", "e/a", "-rf", Some(file())),
        ("file", "e/a", "-rn", Some(file())),
        ("file", "e/a", "-ru", Some(file())),
        ("file", "e/a", "-r --remove-destination", Some(file())),
        ("link", "e/a", "-r", Some(dangling())),
        ("file", "e/a", "-rl", Some(taken())),
        ("file", "e/a", "-rlf", None),
        ("file", "e/l", "-r", Some(link())),
        ("file", "e/l", "-rf", None),
        ("folder", "e/s", "-r", Some(folder())),
        ("folder", "e/s", "-rb", Some(folder())),
        ("file", "e/s", "-r", Some(folder())),
    ] {
        let dir = tempfile::tempdir_in("/tmp").unwrap();
        let root = dir.path();
        let mine = root.join("mine");
        std::fs::create_dir_all(root.join("d/s")).unwrap();
        for (name, text) in [("d/a", "A"), ("d/s/b", "B")] {
            std::fs::write(root.join(name), text).unwrap();
        }
        symlink("a", root.join("d/l")).unwrap();
        match kind {
            "file" => std::fs::write(&mine, "mine").unwrap(),
            "link" => symlink("d/s/b", &mine).unwrap(),
            _ => std::fs::create_dir(&mine).unwrap(),
        }
        let came = std::fs::symlink_metadata(&mine).unwrap().ino();
        let library = name_swap::functions(&appears.replace("NAME", &format!("\"{name}\"")), "");
        let args: Vec<&str> = options.split(' ').chain(["d", "e"]).collect();
        let ran = ken_run(root, &args, Some(&library), "");
        let expected = (
            Some(message.is_some().into()),
            message.clone().unwrap_or_default(),
        );
        assert_eq!((ran.code, ran.stderr), expected, "{kind} {name} {options}");
        let there = std::fs::symlink_metadata(root.join(name)).unwrap().ino();
        assert_eq!(there == came, message.is_some(), "{kind} {name} {options}");
        if kind == "file" && message.is_some() {
            let text = std::fs::read_to_string(root.join(name)).unwrap();
            assert_eq!(text, "mine", "{kind} {name} {options}");
        }
        // All others are copied.
        let copied = |name: &str| std::fs::symlink_metadata(root.join(name)).is_ok();
        assert!(["e/a", "e/l", "e/s"].into_iter().all(copied), "{options}");
        assert_eq!(copied("e/s/b"), name != "e/s", "{kind} {name} {options}");
    }
}

/// AC-6. Promise class: normative compatibility vector. Of two names of one file GNU makes the
/// copy under the first, and the second name of the copy takes the place of what has come there.
#[cfg(target_arch = "x86_64")]
#[test]
fn the_second_name_of_a_copy_replaces_what_comes_into_a_new_folder() {
    for second in [false, true] {
        let dir = tempfile::tempdir_in("/tmp").unwrap();
        let root = dir.path();
        std::fs::create_dir(root.join("d")).unwrap();
        std::fs::write(root.join("d/h1"), "H").unwrap();
        std::fs::hard_link(root.join("d/h1"), root.join("d/h2")).unwrap();
        std::fs::write(root.join("mine"), "mine").unwrap();
        // Two names of one file are copied in the order in which the host lists them.
        let name = format!("e/{}", listed(&root.join("d"))[usize::from(second)].1);
        let appears = format!(
            r#"struct stat about;
        if (!lstat("e", &about))
          syscall(SYS_renameat2, AT_FDCWD, "mine", AT_FDCWD, "{name}", 1);"#
        );
        let library = name_swap::functions(&appears, "");
        let ran = ken_run(root, &["-a", "d", "e"], Some(&library), "");
        let text = |name: &str| std::fs::read_to_string(root.join(name)).unwrap();
        let message = match second {
            true => String::new(),
            false => format!("cp: cannot create regular file '{name}': File exists\n"),
        };
        assert_eq!((ran.code, ran.stderr), (Some((!second).into()), message));
        assert_eq!(text(&name), if second { "H" } else { "mine" });
        let same = |name: &str| std::fs::metadata(root.join(name)).unwrap().ino();
        assert_eq!(same("e/h1") == same("e/h2"), second);
    }
}

/// RT-FS-CHANGE-MODE-OF-THE-ENTRY AC-3. Promise class: durable invariant.
///
/// MEASURED: the messages, the exit code and all entries when the new copy, a file
/// or a directory, and a link change places after the tool made the copy and before
/// it opens the name to give the mode. The swap is made at a system call of the
/// host, so no row depends on time. The link leads to an entry of the same folder,
/// which the tool may reach. CLAIMED: neither mode change of the tool goes through a
/// link in the place of the copy. Each has a row of its own: a file and a directory
/// get their mode in different places. A directory that has the name DEST itself is opened
/// first, and that is refused. THE GAP: the directory is empty. What happens to its entries
/// is in `cat_coreutils_trees_from_an_open_folder`.
#[cfg(target_arch = "x86_64")]
#[test]
fn a_mode_is_not_given_through_a_link_in_the_place_of_the_copy() {
    let file_made = r#"if (call == SYS_openat && (flags & O_EXCL)) swap("n", "link");"#;
    // The tool looks at the directory that it made, and holds nothing of it after.
    let directory_seen = |name: &str, whole: &str| {
        format!(
            r#"
        static int done;
        struct stat made;
        if (call == SYS_openat && !strcmp(path, "{name}") && !lstat("{whole}", &made) && !done++)
          swap("{whole}", "link");"#
        )
    };
    let refused =
        |name: &str| format!("cp: cannot set the mode of '{name}': Operation not supported\n");
    for (directory, after, args, expected, message) in [
        (
            false,
            file_made.to_owned(),
            &["s", "n"][..],
            ["link 644 ", "n -> aim"],
            refused("n"),
        ),
        (
            true,
            directory_seen("n", "n"),
            &["-r", "s", "n"][..],
            ["link 755/", "n -> aim"],
            "cp: cannot stat 'n': Not a directory\n".to_owned(),
        ),
        (
            true,
            directory_seen("s", "t/s"),
            &["-r", "s", "t"][..],
            ["link 755/", "t/s -> aim"],
            refused("t/s"),
        ),
    ] {
        let dir = tempfile::tempdir_in("/tmp").unwrap();
        let root = dir.path();
        // `aim` has another mode than the source, and than a new entry. The group may
        // read the source, so the copy is not private from the start and needs a change.
        std::fs::create_dir(root.join("t")).unwrap();
        for (name, mode) in [("s", 0o740), ("aim", 0o750), ("t/aim", 0o750)] {
            let path = root.join(name);
            if directory {
                std::fs::create_dir(&path).unwrap();
            } else {
                std::fs::write(&path, name).unwrap();
            }
            std::fs::set_permissions(&path, PermissionsExt::from_mode(mode)).unwrap();
        }
        symlink("aim", root.join("link")).unwrap();
        let before = left(root);
        let library = name_swap::functions("", &after);
        let ran = ken_run(root, args, Some(&library), "");
        assert_eq!(changes(&before, &left(root)), expected, "{args:?}");
        assert_eq!((ran.code, ran.stderr), (Some(1), message), "{args:?}");
    }
}

/// RT-FS-OPEN-AN-EXISTING-FILE-TO-WRITE AC-4. Promise class: normative
/// compatibility vector for the first rows (GNU writes into the file), and
/// durable invariant for the lease.
///
/// MEASURED: the messages and all files where every open that may create is
/// refused, and where another process holds a lease on the copy. `h` and `g/a`
/// are other names of `a`, so they change with it only if the tool writes into
/// the same file. CLAIMED: an existing file is written where Linux lets it be
/// written, `-f` removes nothing then, and it does not remove a file that is only
/// in use. The row for a new file shows that the refusal is there. THE GAP: the
/// refusal is a filter on `openat` and not a real folder of
/// `fs.protected_regular`, which takes a second user.
#[test]
fn an_existing_file_is_written_where_none_may_be_created() {
    let into_a = ["a 644 B\n", "g/a 644 B\n", "h 644 B\n"];
    let none_new = "cannot create regular file 'n': Permission denied";
    let in_use = "cannot create regular file 'b': Resource temporarily unavailable";
    let mut rows = Vec::new();
    for (args, stdout, why, changes) in [
        ("b a", "", &[][..], &into_a[..]),
        ("-f b a", "", &[], &into_a),
        ("-fv b a", "'b' -> 'a'\n", &[], &into_a),
        ("a n", "", &[none_new], &[]),
    ] {
        rows.push(Row {
            refuses_to_create: true,
            ..row(&words(args), stdout, why, changes)
        });
    }
    for args in ["a b", "-f a b"] {
        rows.push(Row {
            b_is_leased: true,
            ..row(&words(args), "", &[in_use], &[])
        });
    }
    check_rows(
        "an_existing_file_is_written_where_none_may_be_created",
        rows,
    );
}

/// RT-FS-OPEN-AN-EXISTING-FILE-TO-WRITE AC-4. Promise class: durable invariant.
///
/// MEASURED: the exit code, the message and what has the name of the copy when
/// the old copy goes away, or a pipe that nobody reads takes its place, right
/// before the tool opens it. CLAIMED: a file that has gone is made again, with
/// `-f` and without, and a pipe is not waited for and not removed. THE GAP: the
/// host's answer decides, so another reason with the same number would be taken
/// the same way.
#[cfg(target_arch = "x86_64")]
#[test]
fn an_old_copy_that_goes_away_is_made_again() {
    let gone = r#"if (opens("old", O_WRONLY)) syscall(SYS_unlinkat, AT_FDCWD, "old", 0);"#;
    let piped = r#"if (opens("old", O_WRONLY)) swap("old", "pipe");"#;
    let no_reader = "cp: cannot create regular file 'old': No such device or address\n";
    for (before, args, code, message, mode) in [
        (gone, &["s", "old"][..], 0, "", Some(0o600)),
        (gone, &["-f", "s", "old"], 0, "", Some(0o600)),
        (piped, &["-f", "s", "old"], 1, no_reader, None),
    ] {
        let dir = tempfile::tempdir_in("/tmp").unwrap();
        for (name, mode, text) in [("s", 0o600, "S"), ("old", 0o644, "O")] {
            let path = dir.path().join(name);
            std::fs::write(&path, text).unwrap();
            std::fs::set_permissions(&path, PermissionsExt::from_mode(mode)).unwrap();
        }
        let made = Command::new("mkfifo").arg(dir.path().join("pipe")).status();
        assert!(made.unwrap().success(), "mkfifo");
        let library = name_swap::functions(before, "");
        let ran = ken_run(dir.path(), args, Some(&library), "");
        let old = dir.path().join("old");
        let about = std::fs::symlink_metadata(&old).unwrap();
        let file = about.file_type().is_file().then(|| {
            assert_eq!(std::fs::read_to_string(&old).unwrap(), "S", "{args:?}");
            about.mode() & 0o7777
        });
        assert_eq!(
            (ran.code, ran.stderr.as_str(), file),
            (Some(code), message, mode),
            "{args:?} {before}"
        );
        assert_eq!(about.file_type().is_fifo(), mode.is_none(), "{args:?}");
    }
}

/// Promise class: durable invariant (a copy in its own source ends).
///
/// MEASURED: a run in which `up` stops leading to `y` and leads to `d/s` right after
/// the tool has looked through `d`. CLAIMED: the copying stops at the copy itself. THE
/// GAP: the walk through `d` before that, which the rows of
/// `each_divergence_is_as_stated` need.
#[cfg(target_arch = "x86_64")]
#[test]
fn a_copy_that_comes_to_lie_in_its_source_ends() {
    let looked_through = r#"
        static int done;
        if (call == SYS_openat && (flags & O_DIRECTORY) && !(flags & O_PATH) &&
            strcmp(path, "s") == 0 && !done++)
          swap("up", "z");"#;
    let dir = tempfile::tempdir_in("/tmp").unwrap();
    let root = dir.path();
    for folder in ["d", "d/s", "y"] {
        std::fs::create_dir(root.join(folder)).unwrap();
        std::fs::set_permissions(root.join(folder), PermissionsExt::from_mode(0o755)).unwrap();
    }
    std::fs::write(root.join("d/i"), "I\n").unwrap();
    std::fs::set_permissions(root.join("d/i"), PermissionsExt::from_mode(0o644)).unwrap();
    symlink("y", root.join("up")).unwrap();
    symlink("d/s", root.join("z")).unwrap();
    let before = left(root);
    let library = name_swap::functions("", looked_through);
    // With `up` alone the tool would not take the way through the link again.
    let ran = ken_run(root, &["-r", "d", "up/n"], Some(&library), "");
    assert_eq!(
        (ran.code, ran.stderr.as_str()),
        (
            Some(1),
            "cp: cannot copy a directory, 'd', into itself, 'up/n'\n"
        )
    );
    let made = [
        "d/s/n 755/",
        "d/s/n/i 644 I\n",
        "d/s/n/s 755/",
        "up -> d/s",
        "z -> y",
    ];
    assert_eq!(changes(&before, &left(root)), made);
}

/// Fails the call of `name` at the offset of the second piece with `errno`.
fn failing(name: &str, buffer: &str, errno: &str) -> String {
    format!(
        "ssize_t {name}(int fd, {buffer} *buf, size_t count, off64_t offset) {{\n\
         static ssize_t (*next)(int, {buffer} *, size_t, off64_t) = 0;\n\
         if (!next) next = dlsym(RTLD_NEXT, \"{name}\");\n\
         if (offset == {CHUNK}) {{ errno = {errno}; return -1; }}\n\
         return next(fd, buf, count, offset);\n}}\n"
    )
}

/// AC-4. Promise class: normative compatibility vector (the message of GNU for a
/// failing `read` or `write`, and that the copy ends where the failure was).
#[test]
fn a_failure_half_way_is_reported() {
    let dir = tempfile::tempdir_in("/tmp").unwrap();
    let long = octets(2 * CHUNK);
    std::fs::write(dir.path().join("s"), &long).unwrap();
    std::fs::write(dir.path().join("old"), octets(3 * CHUNK)).unwrap();
    let read = failing("pread64", "void", "EIO");
    let write = failing("pwrite64", "const void", "ENOSPC");
    for (library, name, why) in [
        (&read, "new", "error reading 's': Input/output error"),
        (&read, "old", "error reading 's': Input/output error"),
        (
            &write,
            "old",
            "error writing 'old': No space left on device",
        ),
    ] {
        let ran = ken_run(dir.path(), &["s", name], Some(library), "");
        assert_eq!((ran.code, ran.stderr), (Some(1), format!("cp: {why}\n")));
        let copy = std::fs::read(dir.path().join(name)).unwrap();
        assert!(copy == long[..CHUNK], "{name}: {} octets", copy.len());
    }
}

/// The names in `folder` with their inode numbers, in the order in which this host
/// lists them.
fn listed(folder: &Path) -> Vec<(u64, String)> {
    std::fs::read_dir(folder)
        .unwrap()
        .map(|entry| entry.unwrap())
        .map(|entry| {
            let name = entry.file_name().into_string().unwrap();
            (entry.metadata().unwrap().ino(), name)
        })
        .collect()
}

/// Makes `folder` with nine files, some of them under new names. Some file systems
/// list a folder in the order in which its names were made, or in reverse, so the
/// new names make sure that the listing has another order than the inode numbers.
fn make_shuffled(folder: &Path) {
    std::fs::create_dir(folder).unwrap();
    for name in ["f5", "f2", "f9", "f7", "f1", "f8", "f3", "f6", "f4"] {
        std::fs::write(folder.join(name), name).unwrap();
    }
    for (old, new) in [("f2", "g2"), ("f8", "g8"), ("f1", "g1")] {
        std::fs::rename(folder.join(old), folder.join(new)).unwrap();
    }
}

/// AC-1 and AC-2. Promise class: normative compatibility vector. GNU copies the
/// entries of a folder in the order of their inode numbers, and names of one file
/// in the order in which the host lists them. The test first makes sure that this
/// is neither the listing nor its reverse, and that the names of one file do not
/// come in the reverse of their order.
///
/// A closed standard output takes every line, with exit 0; GNU prints
/// `write error: Bad file descriptor` and exits 1, which is a stated divergence.
#[test]
fn entries_are_copied_in_inode_order() {
    let dir = tempfile::tempdir_in("/tmp").unwrap();
    let folder = dir.path().join("d");
    make_shuffled(&folder);
    for (old, new) in [("f5", "a1"), ("g8", "z1"), ("f5", "z2"), ("g8", "a2")] {
        std::fs::hard_link(folder.join(old), folder.join(new)).unwrap();
    }
    let listed = listed(&folder);
    let by_inode = |mut names: Vec<(u64, String)>| {
        names.sort_by_key(|&(inode, _)| inode);
        names
    };
    let names = by_inode(listed.clone());
    let reversed: Vec<_> = listed.iter().rev().cloned().collect();
    assert!(names != listed && names != reversed && names != by_inode(reversed));
    let lines = names
        .iter()
        .map(|(_, name)| format!("'d/{name}' -> 'n/{name}'\n"));
    let expected: String = std::iter::once("'d' -> 'n'\n".into())
        .chain(lines)
        .collect();
    let ran = ken_run(dir.path(), &["-rv", "d", "n"], None, "");
    assert_eq!(
        (ran.code, ran.stdout, ran.stderr),
        (Some(0), expected, String::new())
    );
    let closed = ken_run(dir.path(), &["-rv", "d", "m"], None, ">&-");
    assert_eq!((closed.code, closed.stderr), (Some(0), String::new()));
    let copied = std::fs::read_dir(dir.path().join("m")).unwrap().count();
    assert_eq!(copied, names.len());
}

/// Promise class: transition sentinel for a stated divergence. In a folder that
/// may be listed but not searched, no entry can be examined. GNU takes the inode
/// numbers from the listing and reports the entries in their order. Ken's listing
/// has none, so the tool keeps the order of the listing. The messages themselves,
/// the exit code and the files are GNU's. This row retires when a directory entry
/// has its inode number.
#[test]
fn unsearchable_entries_are_reported_as_listed() {
    let dir = tempfile::tempdir_in("/tmp").unwrap();
    let folder = dir.path().join("d");
    make_shuffled(&folder);
    let listed = listed(&folder);
    let mut names = listed.clone();
    names.sort();
    assert!(names != listed);
    let set = |path: &Path, mode| {
        std::fs::set_permissions(path, PermissionsExt::from_mode(mode)).unwrap();
    };
    set(&folder, 0o444);
    let ran = ken_run(dir.path(), &["-r", "d", "n"], None, "");
    set(&folder, 0o755);
    let expected: String = listed
        .iter()
        .map(|(_, name)| format!("cp: cannot stat 'd/{name}': Permission denied\n"))
        .collect();
    assert_eq!(
        (ran.code, ran.stdout, ran.stderr),
        (Some(1), String::new(), expected)
    );
    let copy = dir.path().join("n");
    let mode = std::fs::metadata(&copy).unwrap().permissions().mode() & 0o7777;
    assert_eq!(mode, 0o444);
    set(&copy, 0o755);
    assert_eq!(std::fs::read_dir(&copy).unwrap().count(), 0);
}
