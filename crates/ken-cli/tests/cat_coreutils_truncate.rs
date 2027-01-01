//! APP-COREUTILS-TRUNCATE: `examples/truncate/truncate.ken.md`, checked and run.
//!
//! The expected messages, exit codes and files are what GNU coreutils 9.7
//! `truncate` gave and left with `LC_ALL=C` for the same arguments and files,
//! recorded as constants. No test runs a `truncate` program. The test named
//! `*_as_stated` pins the tool's own answers and says what GNU does.
//!
//! A `ken run` of this tool spends most of its time checking it. So a row test
//! checks the tool once, forks, and runs the checked program in one child for
//! each row, on the real host, with the library function behind `ken run`.
#![cfg(target_os = "linux")]

use std::collections::BTreeMap;
use std::fs::File;
use std::io::{Read, Write};
use std::os::fd::AsRawFd;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{symlink, FileTypeExt, OpenOptionsExt, PermissionsExt};
use std::os::unix::net::UnixListener;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use ken_elaborator::modules::{discover_source_path, SourcePathKind};
use ken_elaborator::{ElabEnv, ElabResult};

#[path = "support/open_refusals.rs"]
mod open_refusals;

#[cfg(target_arch = "x86_64")]
#[path = "support/name_swap.rs"]
mod name_swap;

// One run of `ken run`, checking included. The watchdog leaves room for a shared
// CI runner.
const RUN: Duration = Duration::from_secs(240);

// One row in a forked child, without the checking. After a row that is killed
// the later ones do not run.
const ROW: Duration = Duration::from_secs(60);

// The stack `ken run` gives its elaboration and evaluation thread
// (`CLI_ELABORATION_STACK_BYTES` in ken-cli's main.rs). Stated so that these
// rows run on what the command runs on, not on the harness's default.
const STACK: usize = 256 * 1024 * 1024;

const TRY: &str = "Try 'truncate --help' for more information.\n";

fn tool() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/truncate/truncate.ken.md")
}

/// Fills `base` with `t`, where every row runs, and `out` beside it.
fn fill(base: &Path) {
    let dir = base.join("t");
    for folder in ["t", "t/d", "t/cl", "out"] {
        std::fs::create_dir(base.join(folder)).unwrap();
    }
    for (name, contents) in [
        ("f", "abcdefghij"),
        ("g", "xyz"),
        ("z", ""),
        ("ro", "ro"),
        ("d/x", "in"),
        ("cl/x", "x"),
        ("../out/o", "outside"),
    ] {
        std::fs::write(dir.join(name), contents).unwrap();
        set_mode(&dir.join(name), 0o644);
    }
    set_mode(&dir.join("ro"), 0o444);
    set_mode(&dir.join("cl"), 0);
    for (target, name) in [
        ("f", "l"),
        ("nope", "dl"),
        ("d", "ld"),
        ("../out/o", "lo"),
        ("loop", "loop"),
    ] {
        symlink(target, dir.join(name)).unwrap();
    }
    let pipe = std::ffi::CString::new(dir.join("p").as_os_str().as_bytes()).unwrap();
    // SAFETY: `pipe` is a C string that outlives the call.
    assert_eq!(unsafe { libc::mkfifo(pipe.as_ptr(), 0o644) }, 0);
    drop(UnixListener::bind(dir.join("k")).unwrap());
}

fn set_mode(path: &Path, mode: u32) {
    std::fs::set_permissions(path, PermissionsExt::from_mode(mode)).unwrap();
}

/// A file's length, its mode, and its first 4096 octets without the zeros at
/// their end. Of anything else its mode and what it is, with the length 0, which
/// no file with a text has.
type Contents = (u64, u32, String);

/// Every entry of `t`, `t/d`, `t/cl` and `out`, by its path from `t`: files,
/// folders, links with what they lead to, the pipe and the socket.
fn files(base: &Path) -> BTreeMap<String, Contents> {
    let mode_of = |about: &std::fs::Metadata| about.permissions().mode() & 0o7777;
    // This folder is opened here to be read, so its mode is taken before.
    let closed = mode_of(&std::fs::symlink_metadata(base.join("t/cl")).unwrap());
    set_mode(&base.join("t/cl"), 0o700);
    let mut found = BTreeMap::new();
    let folders = [
        ("t", ""),
        ("t/d", "d/"),
        ("t/cl", "cl/"),
        ("out", "../out/"),
    ];
    for (folder, before) in folders {
        for entry in std::fs::read_dir(base.join(folder)).unwrap() {
            let entry = entry.unwrap();
            let about = entry.metadata().unwrap();
            let name = format!("{before}{}", entry.file_name().into_string().unwrap());
            let mode = mode_of(&about);
            let kind = about.file_type();
            if !kind.is_file() {
                let what = if kind.is_symlink() {
                    let target = std::fs::read_link(entry.path()).unwrap();
                    format!("a link to {}", target.display())
                } else if kind.is_dir() {
                    "a folder".into()
                } else if kind.is_fifo() {
                    "a pipe".into()
                } else if kind.is_socket() {
                    "a socket".into()
                } else {
                    format!("{kind:?}")
                };
                let mode = if name == "cl" { closed } else { mode };
                found.insert(name, (0, mode, what));
                continue;
            }
            // The owner's right to read, for a file that has none.
            set_mode(&entry.path(), mode | 0o400);
            let mut start = Vec::new();
            let file = File::open(entry.path()).unwrap();
            file.take(4096).read_to_end(&mut start).unwrap();
            let used = start.iter().rposition(|octet| *octet != 0);
            start.truncate(used.map_or(0, |last| last + 1));
            found.insert(name, (about.len(), mode, start.escape_ascii().to_string()));
        }
    }
    found
}

/// A file that a run makes or changes: name, length, mode, and how it starts.
type Left<'a> = (&'a str, u64, u32, &'a str);

struct Row {
    args: Vec<String>,
    posix: bool,
    /// Somebody has the pipe `p` open for reading.
    pipe_is_read: bool,
    /// Every open that may create a file is refused.
    refuses_to_create: bool,
    /// Another process holds a lease on `f`.
    f_is_leased: bool,
    stderr: String,
    left: Vec<(String, Contents)>,
}

/// A row that ends with exit code 0, says nothing and changes nothing, until it
/// is told otherwise.
fn row(args: &[&str]) -> Row {
    Row {
        args: args.iter().map(|arg| arg.to_string()).collect(),
        posix: false,
        pipe_is_read: false,
        refuses_to_create: false,
        f_is_leased: false,
        stderr: String::new(),
        left: Vec::new(),
    }
}

/// The row of the arguments in `args`, with a space between two of them.
fn of(args: &str) -> Row {
    row(&args.split(' ').collect::<Vec<_>>())
}

impl Row {
    fn posix(mut self) -> Row {
        self.posix = true;
        self
    }

    fn with_a_reader(mut self) -> Row {
        self.pipe_is_read = true;
        self
    }

    fn refusing_to_create(mut self) -> Row {
        self.refuses_to_create = true;
        self
    }

    fn with_f_leased(mut self) -> Row {
        self.f_is_leased = true;
        self
    }

    /// Exits 1 after these messages.
    fn reports(mut self, messages: &[&str]) -> Row {
        for message in messages {
            self.stderr += &format!("truncate: {message}\n");
        }
        self
    }

    /// Exits 1 after this message and the pointer to the help.
    fn misuses(self, message: &str) -> Row {
        let mut row = self.reports(&[message]);
        row.stderr += TRY;
        row
    }

    fn leaves(mut self, files: &[Left]) -> Row {
        for (name, length, mode, start) in files {
            let contents = (*length, *mode, start.to_string());
            self.left.push((name.to_string(), contents));
        }
        self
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

/// Runs `main` of the checked program in this forked child, whose standard
/// streams, directory and mask it replaces.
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
    unsafe { libc::umask(0o022) };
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
        let begun = Instant::now();
        let base = tempfile::tempdir_in("/tmp").unwrap();
        fill(base.path());
        let dir = base.path().join("t");
        let reader = row.pipe_is_read.then(|| {
            let mut options = File::options();
            options.read(true).custom_flags(libc::O_NONBLOCK);
            options.open(dir.join("p")).unwrap()
        });
        let lease = row
            .f_is_leased
            .then(|| open_refusals::lease(&dir.join("f")));
        let out = tempfile::tempdir_in("/tmp").unwrap();
        let at = |name: &str| out.path().join(name);
        // The child may not be able to create its answer.
        for name in ["code", "error"] {
            File::create(at(name)).unwrap();
        }
        let streams = [
            File::open("/dev/null").unwrap(),
            File::create(at("stdout")).unwrap(),
            File::create(at("stderr")).unwrap(),
        ];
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
            let answer = File::options().write(true).open(at(name));
            let _ = answer.and_then(|mut file| file.write_all(text.as_bytes()));
            // SAFETY: `_exit` ends the child at once, without unwinding.
            unsafe { libc::_exit(0) };
        }
        drop((stdout, stderr));
        let ended = wait_for(child);
        drop((reader, lease));
        longest = longest.max(begun.elapsed());
        let read = |name: &str| {
            let octets = std::fs::read(at(name)).unwrap_or_default();
            String::from_utf8_lossy(&octets).into_owned()
        };
        if ended != Some(0) || !read("error").is_empty() {
            failures.push(format!("{:?}: {ended:?}: {}", row.args, read("error")));
            if ended.is_none() {
                break;
            }
            continue;
        }
        let seen = (read("code"), read("stdout"), read("stderr"));
        if let Some(why) = difference(row, seen, base.path()) {
            failures.push(format!("{:?}\n  {why}", row.args));
        }
    }
    eprintln!(
        "{name}: {} rows: {:?}, the longest {longest:?}",
        rows.len(),
        started.elapsed()
    );
    failures
}

/// How a run differs from what the row expects, if it does. `seen` is the exit
/// code, stdout and stderr.
fn difference(row: &Row, seen: (String, String, String), base: &Path) -> Option<String> {
    let untouched = tempfile::tempdir_in("/tmp").unwrap();
    fill(untouched.path());
    let mut expected = files(untouched.path());
    expected.extend(row.left.iter().cloned());
    let left = files(base);
    let code = i32::from(!row.stderr.is_empty()).to_string();
    let mut wrong = Vec::new();
    if seen != (code.clone(), String::new(), row.stderr.clone()) {
        let wanted = &row.stderr;
        wrong.push(format!("gave {seen:?}\n  expected {code} {wanted:?}"));
    }
    if left != expected {
        wrong.push(format!("left {left:?}\n  expected {expected:?}"));
    }
    (!wrong.is_empty()).then(|| wrong.join("\n  "))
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

/// AC-1. Promise class: normative compatibility vector (what GNU leaves and
/// says).
#[test]
fn files_and_messages_match_gnu() {
    let rows = vec![
        of("-s 4 f").leaves(&[("f", 4, 0o644, "abcd")]),
        of("-s 0 f").leaves(&[("f", 0, 0o644, "")]),
        of("-s 15 f").leaves(&[("f", 15, 0o644, "abcdefghij")]),
        of("-s +5 f").leaves(&[("f", 15, 0o644, "abcdefghij")]),
        of("-s -3 f").leaves(&[("f", 7, 0o644, "abcdefg")]),
        of("-s -30 f").leaves(&[("f", 0, 0o644, "")]),
        of("-s <4 f g").leaves(&[("f", 4, 0o644, "abcd")]),
        of("-s >4 f g").leaves(&[("g", 4, 0o644, "xyz")]),
        of("-s /4 f g").leaves(&[("f", 8, 0o644, "abcdefgh"), ("g", 0, 0o644, "")]),
        of("-s %4 f g").leaves(&[("f", 12, 0o644, "abcdefghij"), ("g", 4, 0o644, "xyz")]),
        of("-s 1K f").leaves(&[("f", 1024, 0o644, "abcdefghij")]),
        of("-s 1kB f").leaves(&[("f", 1000, 0o644, "abcdefghij")]),
        of("-s 1KiB f").leaves(&[("f", 1024, 0o644, "abcdefghij")]),
        of("-s 1k f").leaves(&[("f", 1024, 0o644, "abcdefghij")]),
        of("-s 1m g").leaves(&[("g", 1048576, 0o644, "xyz")]),
        of("-s 1MB g").leaves(&[("g", 1000000, 0o644, "xyz")]),
        row(&["-s", " 4", "f"]).leaves(&[("f", 4, 0o644, "abcd")]),
        row(&["-s", "< 4", "f"]).leaves(&[("f", 4, 0o644, "abcd")]),
        of("-s 010 f"),
        of("-s 4 new").leaves(&[("new", 4, 0o644, "")]),
        of("-c -s 4 new"),
        of("-c -s 4 f new").leaves(&[("f", 4, 0o644, "abcd")]),
        of("-s 4 nodir/x").reports(&["cannot open 'nodir/x' for writing: No such file or directory"]),
        of("-s 4 d").reports(&["cannot open 'd' for writing: Is a directory"]),
        of("-s 4 l").leaves(&[("f", 4, 0o644, "abcd")]),
        of("-s 4 dl").leaves(&[("nope", 4, 0o644, "")]),
        of("-s 4 ro").reports(&["cannot open 'ro' for writing: Permission denied"]),
        of("-s 4 f d g").reports(&["cannot open 'd' for writing: Is a directory"]).leaves(&[("f", 4, 0o644, "abcd"), ("g", 4, 0o644, "xyz")]),
        row(&["-s", "4", ""]).reports(&["cannot open '' for writing: No such file or directory"]),
        of("-s 4 f/").reports(&["cannot open 'f/' for writing: Is a directory"]),
        of("-s 4 newd/").reports(&["cannot open 'newd/' for writing: Is a directory"]),
        of("-r g f").leaves(&[("f", 3, 0o644, "abc")]),
        of("-r g -s +2 f").leaves(&[("f", 5, 0o644, "abcde")]),
        of("-r nope f").reports(&["cannot stat 'nope': No such file or directory"]),
        of("-r g new").leaves(&[("new", 3, 0o644, "")]),
        of("-r l g").leaves(&[("g", 10, 0o644, "xyz")]),
        of("f -s 4").leaves(&[("f", 4, 0o644, "abcd")]),
        of("-s4 f").leaves(&[("f", 4, 0o644, "abcd")]),
        of("-s 4 -s 5 f").leaves(&[("f", 5, 0o644, "abcde")]),
        of("-s +4 -s 5 f").leaves(&[("f", 15, 0o644, "abcdefghij")]),
        of("-s 4 -- -a").leaves(&[("-a", 4, 0o644, "")]),
        of("-s 4 -").leaves(&[("-", 4, 0o644, "")]),
        of("-s 4 f f").leaves(&[("f", 4, 0o644, "abcd")]),
        of("-s +4 f f").leaves(&[("f", 18, 0o644, "abcdefghij")]),
        of("-cs4 f new").leaves(&[("f", 4, 0o644, "abcd")]),
        of("-cr g f new").leaves(&[("f", 3, 0o644, "abc")]),
        of("-rg f").leaves(&[("f", 3, 0o644, "abc")]),
        of("-rgs f").reports(&["cannot stat 'gs': No such file or directory"]),
        of("-r g -r f z").leaves(&[("z", 10, 0o644, "")]),
        of("-c -c -s 4 f").leaves(&[("f", 4, 0o644, "abcd")]),
        of("-s 4 -- f -c").leaves(&[("-c", 4, 0o644, ""), ("f", 4, 0o644, "abcd")]),
        of("-r f f"),
        row(&["-s", "+4", "f", "d", "g", "ro", "", "z", "p", "k", "new", "ld/x", "l", "dl", "loop"]).reports(&["cannot open 'd' for writing: Is a directory", "cannot open 'ro' for writing: Permission denied", "cannot open '' for writing: No such file or directory", "cannot open 'p' for writing: No such device or address", "cannot open 'k' for writing: No such device or address", "cannot open 'loop' for writing: Too many levels of symbolic links"]).leaves(&[("d/x", 6, 0o644, "in"), ("f", 18, 0o644, "abcdefghij"), ("g", 7, 0o644, "xyz"), ("new", 4, 0o644, ""), ("nope", 4, 0o644, ""), ("z", 4, 0o644, "")]),
        of("-s 4 ./f d/new ld d/. cl/x n/x f/x").reports(&["cannot open 'ld' for writing: Is a directory", "cannot open 'd/.' for writing: Is a directory", "cannot open 'cl/x' for writing: Permission denied", "cannot open 'n/x' for writing: No such file or directory", "cannot open 'f/x' for writing: Not a directory"]).leaves(&[("d/new", 4, 0o644, ""), ("f", 4, 0o644, "abcd")]),
        row(&["-c", "-s", "4", "f/", "d", "ro", "p", "k", ".", "", "nodir/x", "f/x", "cl/x", "cl/new", "loop", "dl", "dl/", "new/", "loop/", "z"]).reports(&["cannot open 'f/' for writing: Not a directory", "cannot open 'd' for writing: Is a directory", "cannot open 'ro' for writing: Permission denied", "cannot open 'p' for writing: No such device or address", "cannot open 'k' for writing: No such device or address", "cannot open '.' for writing: Is a directory", "cannot open 'f/x' for writing: Not a directory", "cannot open 'cl/x' for writing: Permission denied", "cannot open 'cl/new' for writing: Permission denied", "cannot open 'loop' for writing: Too many levels of symbolic links", "cannot open 'loop/' for writing: Too many levels of symbolic links"]).leaves(&[("z", 4, 0o644, "")]),
        of("-s 4 f/ l/ dl/ new// d/ ld/ loop/ p/ . cl cl/ d/new/ d//new/ nodir/x/ f/x/ cl/x/ cl/new/ loop/x/ new/. f/. g").reports(&["cannot open 'f/' for writing: Is a directory", "cannot open 'l/' for writing: Is a directory", "cannot open 'dl/' for writing: Is a directory", "cannot open 'new//' for writing: Is a directory", "cannot open 'd/' for writing: Is a directory", "cannot open 'ld/' for writing: Is a directory", "cannot open 'loop/' for writing: Is a directory", "cannot open 'p/' for writing: Is a directory", "cannot open '.' for writing: Is a directory", "cannot open 'cl' for writing: Is a directory", "cannot open 'cl/' for writing: Is a directory", "cannot open 'd/new/' for writing: Is a directory", "cannot open 'd//new/' for writing: Is a directory", "cannot open 'nodir/x/' for writing: No such file or directory", "cannot open 'f/x/' for writing: Not a directory", "cannot open 'cl/x/' for writing: Permission denied", "cannot open 'cl/new/' for writing: Permission denied", "cannot open 'loop/x/' for writing: Too many levels of symbolic links", "cannot open 'new/.' for writing: No such file or directory", "cannot open 'f/.' for writing: Not a directory"]).leaves(&[("g", 4, 0o644, "xyz")]),
        row(&["-r", "", "f"]).reports(&["cannot stat '': No such file or directory"]),
        of("-r dl f").reports(&["cannot stat 'dl': No such file or directory"]),
        of("-r nodir/x f").reports(&["cannot stat 'nodir/x': No such file or directory"]),
        of("-r f/ g").reports(&["cannot stat 'f/': Not a directory"]),
        of("-r cl/x f").reports(&["cannot stat 'cl/x': Permission denied"]),
        of("-r loop f").reports(&["cannot stat 'loop': Too many levels of symbolic links"]),
        of("-r k f").reports(&["cannot get the size of 'k': No such device or address"]),
        of("-r ro f").leaves(&[("f", 2, 0o644, "ab")]),
        of("-r z f").leaves(&[("f", 0, 0o644, "")]),
        of("-r g -s >2 f").leaves(&[("f", 3, 0o644, "abc")]),
        of("-r g -s >5 f").leaves(&[("f", 5, 0o644, "abcde")]),
        of("-r g -s <2 f").leaves(&[("f", 2, 0o644, "ab")]),
        of("-r g -s %2 f").leaves(&[("f", 4, 0o644, "abcd")]),
        of("-r g -s /2 f").leaves(&[("f", 2, 0o644, "ab")]),
        of("-r g -s -1 f").leaves(&[("f", 2, 0o644, "ab")]),
        of("-r g -s -9 f").leaves(&[("f", 0, 0o644, "")]),
        row(&["-s", "4", "n/a b", "n/a'b", "n/a\nb", "n/$x", "n/a'\"b"]).reports(&["cannot open 'n/a b' for writing: No such file or directory", "cannot open \"n/a'b\" for writing: No such file or directory", "cannot open 'n/a'$'\\n''b' for writing: No such file or directory", "cannot open 'n/$x' for writing: No such file or directory", "cannot open 'n/a'\\''\"b' for writing: No such file or directory"]),
        of("-r n'x f").reports(&["cannot stat \"n'x\": No such file or directory"]),
        row(&["-s", "4", "a b", "a'b", "a\nb"]).leaves(&[("a\nb", 4, 0o644, ""), ("a b", 4, 0o644, ""), ("a'b", 4, 0o644, "")]),
    ];
    check_rows("files_and_messages_match_gnu", rows);
}

/// AC-1. Promise class: normative compatibility vector (which part of an earlier
/// `-s` a later one keeps, and where the options end).
#[test]
fn repeated_options_match_gnu() {
    let rows = vec![
        of("-s +4 -s <3 f").leaves(&[("f", 3, 0o644, "abc")]),
        of("-s 5 -s +4 f").leaves(&[("f", 14, 0o644, "abcdefghij")]),
        of("-s -3 -s 2 f").leaves(&[("f", 12, 0o644, "abcdefghij")]),
        of("-s <4 -s 20 f"),
        of("-s <4 -s >12 f").leaves(&[("f", 12, 0o644, "abcdefghij")]),
        of("-s /4 -s 3 f").leaves(&[("f", 9, 0o644, "abcdefghi")]),
        of("-s 0 -s /4 f").leaves(&[("f", 8, 0o644, "abcdefgh")]),
        of("-s -9223372036854775808 -s 3 f").leaves(&[("f", 13, 0o644, "abcdefghij")]),
        of("-s 4 f -c new").posix().leaves(&[
            ("-c", 4, 0o644, ""),
            ("f", 4, 0o644, "abcd"),
            ("new", 4, 0o644, ""),
        ]),
        of("f -s 4")
            .posix()
            .misuses("you must specify either '--size' or '--reference'"),
    ];
    check_rows("repeated_options_match_gnu", rows);
}

/// Promise class: normative compatibility vector. Long names, whole and shortened, and letters
/// that share an argument.
#[test]
fn option_forms_match_gnu() {
    let rows = vec![
        of("--size=4 f").leaves(&[("f", 4, 0o644, "abcd")]),
        of("--size 4 f").leaves(&[("f", 4, 0o644, "abcd")]),
        of("--si 4 f").leaves(&[("f", 4, 0o644, "abcd")]),
        of("--s=+2 f").leaves(&[("f", 12, 0o644, "abcdefghij")]),
        of("-s 4 --size=6 f").leaves(&[("f", 6, 0o644, "abcdef")]),
        of("--size=-3 f").leaves(&[("f", 7, 0o644, "abcdefg")]),
        of("--reference=g f").leaves(&[("f", 3, 0o644, "abc")]),
        of("--ref g f").leaves(&[("f", 3, 0o644, "abc")]),
        of("--r=g -s +1 f").leaves(&[("f", 4, 0o644, "abcd")]),
        of("--no-create -s 4 new f").leaves(&[("f", 4, 0o644, "abcd")]),
        of("--no -s 4 new f").leaves(&[("f", 4, 0o644, "abcd")]),
        of("-c --size=4 new"),
        of("-cs4 f new").leaves(&[("f", 4, 0o644, "abcd")]),
        of("-crg f new").leaves(&[("f", 3, 0o644, "abc")]),
        of("f --size=4 g").leaves(&[("f", 4, 0o644, "abcd"), ("g", 4, 0o644, "xyz")]),
        of("-s 4 -- f --size=3").leaves(&[("--size=3", 4, 0o644, ""), ("f", 4, 0o644, "abcd")]),
        of("--size=<4 -- f g").leaves(&[("f", 4, 0o644, "abcd")]),
        of("--size=4 f --no-create new").leaves(&[("f", 4, 0o644, "abcd")]),
        of("-s 4 f --no-create").posix().leaves(&[("--no-create", 4, 0o644, ""), ("f", 4, 0o644, "abcd")]),
        of("--size f").reports(&["Invalid number: 'f'"]),
        of("--size").misuses("option '--size' requires an argument"),
        of("--reference").misuses("option '--reference' requires an argument"),
        of("--ref").misuses("option '--reference' requires an argument"),
        of("f --size").misuses("option '--size' requires an argument"),
        of("--no-create=1 f").misuses("option '--no-create' doesn't allow an argument"),
        of("--size=x f").reports(&["Invalid number: 'x'"]),
        of("--size= f").reports(&["Invalid number: ''"]),
        of("--size=+1 --size=+2 f").misuses("multiple relative modifiers specified"),
        of("--reference=g --size=4 f").misuses("you must specify a relative '--size' with '--reference'"),
        of("--reference=nope f").reports(&["cannot stat 'nope': No such file or directory"]),
        of("--=3 f").misuses("option '--=3' is ambiguous; possibilities: '--no-create' '--io-blocks' '--reference' '--size' '--help' '--version'"),
        of("--h=1 f").misuses("option '--help' doesn't allow an argument"),
        of("--version=1").misuses("option '--version' doesn't allow an argument"),
        of("--no-create").misuses("you must specify either '--size' or '--reference'"),
        of("--size=4").misuses("missing file operand"),
        of("--size=4 --nope f").misuses("unrecognized option '--nope'"),
        of("--size=4x --nope f").reports(&["Invalid number: '4x'"]),
        of("--nope --size=4x f").misuses("unrecognized option '--nope'"),
        of("-cs").misuses("option requires an argument -- 's'"),
        of("-ro").misuses("missing file operand"),
        of("--s").misuses("option '--size' requires an argument"),
        of("-5 f").misuses("invalid option -- '5'"),
        of("-s 4 -5 f").misuses("invalid option -- '5'"),
    ];
    check_rows("option_forms_match_gnu", rows);
}

/// AC-3. Promise class: normative compatibility vector (what GNU refuses), and a
/// durable invariant: a refused command changes no file and creates none.
#[test]
fn a_refused_command_changes_nothing() {
    let rows = vec![
        of("f").misuses("you must specify either '--size' or '--reference'"),
        of("-s 4").misuses("missing file operand"),
        row(&[""]).misuses("you must specify either '--size' or '--reference'"),
        of("-r g -s 4 f").misuses("you must specify a relative '--size' with '--reference'"),
        of("-x f").misuses("invalid option -- 'x'"),
        of("-s").misuses("option requires an argument -- 's'"),
        of("-s %0 f").reports(&["division by zero"]),
        of("-s /0 f").reports(&["division by zero"]),
        of("-s /0").reports(&["division by zero"]),
        of("-s %0K f").reports(&["division by zero"]),
        of("-s /4 -s 0 f").reports(&["division by zero"]),
        of("-s /0 -s 4 f").reports(&["division by zero"]),
        of("-s /0 -x f").reports(&["division by zero"]),
        of("-s 1b f").reports(&["Invalid number: '1b'"]),
        of("-s 1w f").reports(&["Invalid number: '1w'"]),
        of("-s 1B f").reports(&["Invalid number: '1B'"]),
        of("-s 1D f").reports(&["Invalid number: '1D'"]),
        of("-s 1bD f").reports(&["Invalid number: '1bD'"]),
        of("-s 1KiD f").reports(&["Invalid number: '1KiD'"]),
        of("-s 1KBD f").reports(&["Invalid number: '1KBD'"]),
        of("-s 1x f").reports(&["Invalid number: '1x'"]),
        row(&["-s", "", "f"]).reports(&["Invalid number: ''"]),
        of("-s abc f").reports(&["Invalid number: 'abc'"]),
        of("-s +-3 f").reports(&["Invalid number: '+-3'"]),
        of("-s 0x4 f").reports(&["Invalid number: '0x4'"]),
        of("-s 4K+1 f").reports(&["Invalid number: '4K+1'"]),
        of("-s 9223372036854775808 f").reports(&[
            "Invalid number: '9223372036854775808': Value too large for defined data type",
        ]),
        of("-s 8E f").reports(&["Invalid number: '8E': Value too large for defined data type"]),
        of("-s 1Z f").reports(&["Invalid number: '1Z': Value too large for defined data type"]),
        of("-s 1Q f").reports(&["Invalid number: '1Q': Value too large for defined data type"]),
        of("-s 4x f new").reports(&["Invalid number: '4x'"]),
        of("-s 4x -x f").reports(&["Invalid number: '4x'"]),
        of("-x -s 4x f").misuses("invalid option -- 'x'"),
        of("-s 4x").reports(&["Invalid number: '4x'"]),
        of("-r nope -s 4 f").misuses("you must specify a relative '--size' with '--reference'"),
        of("-r nope -s 4x f").reports(&["Invalid number: '4x'"]),
        of("-r g -s 0 f").misuses("you must specify a relative '--size' with '--reference'"),
        of("-r g").misuses("missing file operand"),
        of("-r nope").misuses("missing file operand"),
        of("-r g -s 4").misuses("you must specify a relative '--size' with '--reference'"),
        of("-r").misuses("option requires an argument -- 'r'"),
        of("-s 4 -r").misuses("option requires an argument -- 'r'"),
        of("-c f new").misuses("you must specify either '--size' or '--reference'"),
        of("-c").misuses("you must specify either '--size' or '--reference'"),
        of("-cx f").misuses("invalid option -- 'x'"),
        of("-xc f").misuses("invalid option -- 'x'"),
        of("-io -s 1 f").misuses("invalid option -- 'i'"),
        of("--foo f").misuses("unrecognized option '--foo'"),
        of("-s4c f").reports(&["Invalid number: '4c'"]),
        of("-- f -s 4").misuses("you must specify either '--size' or '--reference'"),
        of("-s -- f").reports(&["Invalid number: '--'"]),
        of("f -s").misuses("option requires an argument -- 's'"),
        of("--").misuses("you must specify either '--size' or '--reference'"),
        of("-s4 --").misuses("missing file operand"),
        of("-").misuses("you must specify either '--size' or '--reference'"),
        of("-s +4 -s +5 f").misuses("multiple relative modifiers specified"),
        of("-s -3 -s +2 f").misuses("multiple relative modifiers specified"),
        of("-s <4 -s +5 f").misuses("multiple relative modifiers specified"),
        of("-s +4 -s -3 f").misuses("multiple relative modifiers specified"),
    ];
    check_rows("a_refused_command_changes_nothing", rows);
}

/// AC-2 and AC-3. Promise class: normative compatibility vector (which SIZE GNU
/// refuses, and which part of it the message quotes).
#[test]
fn a_refused_size_changes_nothing() {
    let invalid = [
        ("<<4", "<4"),
        ("< <4", "<4"),
        (" <<4", "<4"),
        (" 4x", "4x"),
        (" +4x", "+4x"),
        ("/ 4x", "4x"),
        ("/", ""),
        ("<", ""),
        ("+", "+"),
        ("-", "-"),
        (" ", ""),
        ("+ 4", "+ 4"),
        ("+K", "+K"),
        ("-K", "-K"),
        ("--4", "--4"),
        ("-+4", "-+4"),
        ("+<4", "+<4"),
        ("+4 ", "+4 "),
        ("4 ", "4 "),
        ("4'5", "4\\'5"),
        ("+\t4", "+\\t4"),
        ("4\n", "4\\n"),
        ("4.5", "4.5"),
        ("1Ki", "1Ki"),
        ("1kb", "1kb"),
        ("1kIB", "1kIB"),
        ("1KK", "1KK"),
        ("B", "B"),
        ("1bB", "1bB"),
        ("~4", "~4"),
        ("\\4", "\\\\4"),
        ("99999999999999999999x", "99999999999999999999x"),
        ("1Yx", "1Yx"),
        ("-0x", "-0x"),
        ("1p", "1p"),
        ("1pB", "1pB"),
        ("1piB", "1piB"),
        ("1e", "1e"),
        ("1eB", "1eB"),
        ("1z", "1z"),
        ("1y", "1y"),
        ("1r", "1r"),
        ("1q", "1q"),
        ("1qiB", "1qiB"),
    ];
    let too_large = [
        ("99999999999999999999", "99999999999999999999"),
        ("+9223372036854775808", "+9223372036854775808"),
        ("-9223372036854775809", "-9223372036854775809"),
        ("<8E", "8E"),
        ("/8E", "8E"),
        ("%8E", "8E"),
        (">8E", "8E"),
        ("+8E", "+8E"),
        ("10EB", "10EB"),
        ("1Z", "1Z"),
        ("1ZB", "1ZB"),
        ("1ZiB", "1ZiB"),
        ("1Y", "1Y"),
        ("1YB", "1YB"),
        ("1YiB", "1YiB"),
        ("1R", "1R"),
        ("1RB", "1RB"),
        ("1RiB", "1RiB"),
        ("1Q", "1Q"),
        ("1QB", "1QB"),
        ("1QiB", "1QiB"),
    ];
    let twice_relative = ["<+4", "< +4", "/-0", "%-4"];
    let command = |size: &str| row(&["-s", size, "f", "new"]);
    let mut rows = Vec::new();
    for (size, quoted) in invalid {
        rows.push(command(size).reports(&[&format!("Invalid number: '{quoted}'")]));
    }
    for (size, quoted) in too_large {
        let why = "Value too large for defined data type";
        rows.push(command(size).reports(&[&format!("Invalid number: '{quoted}': {why}")]));
    }
    for size in twice_relative {
        rows.push(command(size).misuses("multiple relative modifiers specified"));
    }
    check_rows("a_refused_size_changes_nothing", rows);
}

/// The row of `-s SIZE f g z`, which are 10, 3 and 0 octets long. `lengths` has
/// the length GNU asks for each, or `over` where that is above 2^63 - 1.
///
/// A file system may have a lower limit. So a file as long as that is first made
/// here, and if that fails, the tool has to report the same length and reason.
fn lengths(size: &str, lengths: &str) -> Row {
    let mut row = row(&["-s", size, "f", "g", "z"]);
    let here = tempfile::tempfile_in("/tmp").unwrap();
    for ((name, start), length) in [("f", "abcdefghij"), ("g", "xyz"), ("z", "")]
        .into_iter()
        .zip(lengths.split(' '))
    {
        if length == "over" {
            row = row.reports(&[&format!("overflow extending size of file '{name}'")]);
            continue;
        }
        let number: u64 = length.parse().unwrap();
        row = match here.set_len(number) {
            Ok(()) => {
                let kept = start.len().min(number.try_into().unwrap_or(usize::MAX));
                row.leaves(&[(name, number, 0o644, &start[..kept])])
            }
            Err(error) => {
                assert_eq!(error.raw_os_error(), Some(libc::EFBIG));
                let what = format!("failed to truncate '{name}' at {length} bytes");
                row.reports(&[&format!("{what}: File too large")])
            }
        };
    }
    row
}

/// AC-2. Promise class: normative compatibility vector (the length GNU asks for).
#[test]
fn new_lengths_match_gnu() {
    let table = [
        ("0", "0 0 0"),
        ("1", "1 1 1"),
        ("4", "4 4 4"),
        (
            "9223372036854775807",
            "9223372036854775807 9223372036854775807 9223372036854775807",
        ),
        ("+0", "10 3 0"),
        ("+1", "11 4 1"),
        ("+4", "14 7 4"),
        ("+9223372036854775807", "over over 9223372036854775807"),
        ("-0", "10 3 0"),
        ("-1", "9 2 0"),
        ("-4", "6 0 0"),
        ("-9223372036854775807", "0 0 0"),
        ("<0", "0 0 0"),
        ("<1", "1 1 0"),
        ("<4", "4 3 0"),
        ("<9223372036854775807", "10 3 0"),
        (">0", "10 3 0"),
        (">1", "10 3 1"),
        (">4", "10 4 4"),
        (
            ">9223372036854775807",
            "9223372036854775807 9223372036854775807 9223372036854775807",
        ),
        ("/1", "10 3 0"),
        ("/4", "8 0 0"),
        ("/9223372036854775807", "0 0 0"),
        ("%1", "10 3 0"),
        ("%4", "12 4 0"),
        (
            "%9223372036854775807",
            "9223372036854775807 9223372036854775807 0",
        ),
        ("K", "1024 1024 1024"),
        ("kB", "1000 1000 1000"),
        (
            "EiB",
            "1152921504606846976 1152921504606846976 1152921504606846976",
        ),
        ("%K", "1024 1024 0"),
        ("/K", "0 0 0"),
        ("%KiB", "1024 1024 0"),
        (
            "8EB",
            "8000000000000000000 8000000000000000000 8000000000000000000",
        ),
        (
            "9EB",
            "9000000000000000000 9000000000000000000 9000000000000000000",
        ),
        ("-8E", "0 0 0"),
        ("-9223372036854775808", "0 0 0"),
        ("+08", "18 11 8"),
        ("<08", "8 3 0"),
        ("\t4", "4 4 4"),
        ("\n4", "4 4 4"),
        ("\x0b4", "4 4 4"),
        ("\x0c4", "4 4 4"),
        ("\x0d4", "4 4 4"),
        (" +4", "14 7 4"),
        (" -3", "7 0 0"),
        (" < 4", "4 3 0"),
        ("/ 4", "8 0 0"),
    ];
    check_rows(
        "new_lengths_match_gnu",
        table.map(|(size, now)| lengths(size, now)).into(),
    );
}

/// AC-2. Promise class: normative compatibility vector (GNU's units).
#[test]
fn units_match_gnu() {
    let units: [(u64, &str); 12] = [
        (1_024, "k kiB K KiB"),
        (1_000, "kB KB kD KD"),
        (1_048_576, "m miB M MiB"),
        (1_000_000, "mB MB mD MD"),
        (1_073_741_824, "g giB G GiB"),
        (1_000_000_000, "gB GB gD GD"),
        (1_099_511_627_776, "t tiB T TiB"),
        (1_000_000_000_000, "tB TB tD TD"),
        (1_125_899_906_842_624, "P PiB"),
        (1_000_000_000_000_000, "PB PD"),
        (1_152_921_504_606_846_976, "E EiB"),
        (1_000_000_000_000_000_000, "EB ED"),
    ];
    let mut rows = Vec::new();
    for (size, names) in units {
        for unit in names.split(' ') {
            rows.push(lengths(
                &format!("1{unit}"),
                &format!("{size} {size} {size}"),
            ));
        }
    }
    // Only 0 of these fits.
    for unit in "Z ZB ZD ZiB Y YB YD YiB R RB RD RiB Q QB QD QiB".split(' ') {
        rows.push(lengths(&format!("0{unit}"), "0 0 0"));
    }
    check_rows("units_match_gnu", rows);
}

/// RT-FS-OPEN-AN-EXISTING-FILE-TO-WRITE AC-5. Promise class: normative
/// compatibility vector (what GNU says and leaves).
///
/// MEASURED: the messages and the files where every open that may create is
/// refused, for a pipe that somebody reads, and for a file under a lease.
/// CLAIMED: with `-c` the tool never asks to create a file, so it cannot create
/// one that went away, and it does not wait. The row without `-c` shows that the
/// refusal is there. THE GAP: the refusal is a filter on `openat` and not a real
/// folder of `fs.protected_regular`, which takes a second user.
#[test]
fn an_existing_file_is_opened_without_creating() {
    let unwritable = |why| format!("cannot open 'f' for writing: {why}");
    let rows = vec![
        of("-c -s 4 f new dl")
            .refusing_to_create()
            .leaves(&[("f", 4, 0o644, "abcd")]),
        of("-c -s +2 g l")
            .refusing_to_create()
            .leaves(&[("f", 12, 0o644, "abcdefghij"), ("g", 5, 0o644, "xyz")]),
        of("-s 4 f")
            .refusing_to_create()
            .reports(&[&unwritable("Permission denied")]),
        of("-c -s 4 p")
            .with_a_reader()
            .reports(&["failed to truncate 'p' at 4 bytes: Invalid argument"]),
        of("-c -r f p")
            .with_a_reader()
            .reports(&["failed to truncate 'p' at 10 bytes: Invalid argument"]),
        of("-c -s +4 p")
            .with_a_reader()
            .reports(&["cannot get the size of 'p': Illegal seek"]),
        of("-c -s 1 f")
            .with_f_leased()
            .reports(&[&unwritable("Resource temporarily unavailable")]),
    ];
    check_rows("an_existing_file_is_opened_without_creating", rows);
}

/// APP-COREUTILS-ABSOLUTE-PATHS, AC-1. Promise class: normative compatibility vector. A link
/// that leads out of the working directory, and paths through `..`, for FILE and RFILE. Whole
/// paths are in `cat_coreutils_follow_links.rs`.
#[test]
fn paths_that_lead_anywhere_match_gnu() {
    let far = |length, text| [("../out/o", length, 0o644, text)];
    let rows = vec![
        of("-s 4 lo").leaves(&far(4, "outs")),
        of("-c -s 4 lo").leaves(&far(4, "outs")),
        of("-s +1 ../out/o").leaves(&far(8, "outside")),
        of("-s 4 d/../f").leaves(&[("f", 4, 0o644, "abcd")]),
        of("-r lo f").leaves(&[("f", 7, 0o644, "abcdefg")]),
        of("-r ../out/o f").leaves(&[("f", 7, 0o644, "abcdefg")]),
        of("-c -s 4 ../out/none"),
        of("-s 4 ../none/f")
            .reports(&["cannot open '../none/f' for writing: No such file or directory"]),
        of("-s 4 ../out").reports(&["cannot open '../out' for writing: Is a directory"]),
    ];
    check_rows("paths_that_lead_anywhere_match_gnu", rows);
}

/// Promise class: transition sentinel. Each row is a difference from GNU that the
/// tool's text states, and goes when the tool can do what GNU does.
#[test]
fn each_divergence_is_as_stated() {
    let blocks = "unsupported option '--io-blocks'";
    let rows = vec![
        // GNU counts blocks.
        of("-o -s 1 f").reports(&[blocks]),
        of("-cos 1 f").reports(&[blocks]),
        of("--io-blocks -s 1 f").reports(&[blocks]),
        of("--io -s 1 f").reports(&[blocks]),
        // On ext4 GNU takes 2^63 - 1 for the length of a directory.
        of("-r d f").reports(&["cannot get the size of 'd': Invalid argument"]),
        of("-r d -s <4 f").reports(&["cannot get the size of 'd': Invalid argument"]),
        // GNU waits for a writer before it says so.
        of("-r p f").reports(&["cannot get the size of 'p': Illegal seek"]),
        // GNU opens the pipe and fails with `Invalid argument`, as the tool does
        // with `-c`.
        of("-s 4 p g")
            .with_a_reader()
            .reports(&["cannot open 'p' for writing: No such device or address"])
            .leaves(&[("g", 4, 0o644, "xyz")]),
    ];
    check_rows("each_divergence_is_as_stated", rows);
}

/// Runs the tool through `ken run` in the folder `t` of `base`, with `library`
/// loaded before all others. The answer is its exit code, stdout and stderr.
fn ken_run(base: &Path, args: &[&str], library: Option<&Path>) -> (Option<i32>, String, String) {
    let out = tempfile::tempdir_in("/tmp").unwrap();
    let output = |name: &str| File::create(out.path().join(name)).unwrap();
    let started = Instant::now();
    let mut command = Command::new(env!("CARGO_BIN_EXE_ken"));
    if let Some(library) = library {
        command.env("LD_PRELOAD", library);
    }
    let mut child = command
        .arg("run")
        .arg(tool())
        .arg("--")
        .args(args)
        .current_dir(base.join("t"))
        .env_remove("RUST_MIN_STACK")
        .env_remove("POSIXLY_CORRECT")
        .stdin(Stdio::null())
        .stdout(output("stdout"))
        .stderr(output("stderr"))
        .spawn()
        .expect("spawn ken run");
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
    eprintln!("ken run: {:?} (watchdog {RUN:?})", started.elapsed());
    let read = |name: &str| std::fs::read_to_string(out.path().join(name)).unwrap();
    (status.code(), read("stdout"), read("stderr"))
}

/// The texts that GNU has too, but not these. Promise class: normative compatibility vector for
/// the tool's own answer. They end a run before a file is changed.
#[test]
fn ken_run_prints_its_own_help() {
    let base = tempfile::tempdir_in("/tmp").unwrap();
    fill(base.path());
    // The first look opens the folder `cl` and leaves it open.
    files(base.path());
    let before = files(base.path());
    let help = "\
usage: truncate [OPTION]... FILE...
Set the length of each FILE. A longer file ends in zeros.

  -c, --no-create        create no file
  -r, --reference=RFILE  start from the length of RFILE
  -s, --size=SIZE        the new length, or the change of it
      --help             print this text
      --version          print the tool's name

SIZE is a number, with K (1024), KB (1000), M, MB, and so on for G T P E Z Y R Q.
A + or - before it changes the length, < and > give a limit, and / and % round.
";
    for (args, text) in [
        (&["-s", "4", "f", "--help"][..], help),
        (&["--vers", "-x"], "truncate (Ken examples)\n"),
    ] {
        let printed = (Some(0), text.to_owned(), String::new());
        assert_eq!(ken_run(base.path(), args, None), printed);
    }
    assert!(files(base.path()) == before);
}

/// Promise class: normative compatibility vector. The same through `ken run`.
#[test]
fn ken_run_changes_files_and_reports() {
    let base = tempfile::tempdir_in("/tmp").unwrap();
    fill(base.path());
    let directory = "truncate: cannot open 'd' for writing: Is a directory\n";
    assert_eq!(
        ken_run(base.path(), &["-s", "+4", "f", "d", "l", "new"], None),
        (Some(1), String::new(), directory.to_owned())
    );
    let left = files(base.path());
    let about = |name: &str| (left[name].0, left[name].2.as_str());
    assert_eq!(about("f"), (18, "abcdefghij"));
    assert_eq!(about("new"), (4, ""));
}

/// RT-FS-OPEN-AN-EXISTING-FILE-TO-WRITE AC-5. Promise class: durable invariant.
///
/// MEASURED: the length of both files when `f` and `g` exchange their names right
/// before the tool opens `f` to write. CLAIMED: a relative SIZE starts from the
/// length of the file that is open, and not from what a look at the name gave.
/// THE GAP: a file that grows between the question and the change is not seen,
/// with GNU neither.
#[cfg(target_arch = "x86_64")]
#[test]
fn a_relative_size_starts_from_the_open_file() {
    let base = tempfile::tempdir_in("/tmp").unwrap();
    fill(base.path());
    let source = base.path().join("swap.c");
    let built = base.path().join("swap.so");
    let functions = name_swap::functions(r#"if (opens("f", O_WRONLY)) swap("f", "g");"#, "");
    let start = "#define _GNU_SOURCE\n#include <errno.h>\n#include <fcntl.h>\n\
                 #include <stdio.h>\n#include <unistd.h>\n";
    std::fs::write(&source, format!("{start}{functions}")).unwrap();
    let mut cc = Command::new("cc");
    cc.args(["-shared", "-fPIC", "-o"]).arg(&built).arg(&source);
    assert!(cc.status().unwrap().success(), "compile swap.c");
    assert_eq!(
        ken_run(base.path(), &["-s", "+1", "f"], Some(&built)),
        (Some(0), String::new(), String::new())
    );
    let left = files(base.path());
    let about = |name: &str| (left[name].0, left[name].2.as_str());
    // `f` is the file that was `g`.
    assert_eq!((about("f"), about("g")), ((4, "xyz"), (10, "abcdefghij")));
}
