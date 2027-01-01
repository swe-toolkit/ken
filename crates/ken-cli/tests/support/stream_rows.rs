//! Runs a tool of `examples/` that reads its input and writes a text, on rows of a table, and
//! compares the output, the messages and the exit code.
//!
//! The test that uses this module names the tool, `TOOL`, and fills the folder in which every
//! row runs, with `fill`. Standard input comes from a file, `in` in that folder, from the
//! folder `d` in it, or in pieces. Standard output is kept, full, or a pipe without a reader,
//! and the closing of files can fail.
//!
//! A `ken run` of a tool spends most of its time checking it. So a row test checks the tool
//! once, forks, and runs the checked program in one child for each row, on the real host, with
//! the library function behind `ken run`. `ken_run` is the command itself.
#![allow(dead_code)] // Each including test binary uses a subset.

use std::fs::File;
use std::io::Write;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use ken_elaborator::modules::{discover_source_path, SourcePathKind};
use ken_elaborator::{ElabEnv, ElabResult};

use super::{fill, TOOL};

// One run of `ken run`, checking included. The watchdog leaves room for a shared
// CI runner.
const RUN: Duration = Duration::from_secs(300);

// One row in a forked child, without the checking. The longest input is one of
// 30725 octets, at about 1.5 ms of processor time each. After a row that is
// killed the later ones do not run.
const ROW: Duration = Duration::from_secs(280);

// The stack `ken run` gives its elaboration and evaluation thread
// (`CLI_ELABORATION_STACK_BYTES` in ken-cli's main.rs). Stated so that these
// rows run on what the command runs on, not on the harness's default.
const STACK: usize = 256 * 1024 * 1024;

// What a tool asks for in one read, `piece_length` of `Capability.System.Operand`.
pub const CHUNK: usize = 4096;

pub fn tool() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../examples/{TOOL}/{TOOL}.ken.md"))
}

pub enum Stdin {
    Regular(Vec<u8>),
    /// The folder `d`.
    Folder,
    /// Each read gets one of these texts, and then the end of the input.
    Pieces(Vec<Vec<u8>>),
    /// The same, but the input does not end: a read after the last text waits
    /// for ever.
    Endless(Vec<Vec<u8>>),
}
pub use Stdin::{Endless, Folder, Pieces, Regular};

#[derive(PartialEq)]
pub enum Stdout {
    Kept,
    /// `/dev/full`, which refuses every write.
    Full,
    /// A pipe that nobody reads.
    Gone,
}

/// One run in a folder of its own: its arguments, standard input and
/// environment, and what it must print and return.
pub struct Row {
    args: Vec<Vec<u8>>,
    stdin: Stdin,
    posix: bool,
    pub stdout_is: Stdout,
    /// The host cannot close what the run opens.
    pub closes_fail: bool,
    /// The start of the output, which has to be there before an endless input
    /// ends. It then ends.
    pub early: Option<Vec<u8>>,
    code: i32,
    stdout: Vec<u8>,
    stderr: String,
}

/// A row that ends with exit code 0 and this output, until it is told
/// otherwise.
pub fn row(args: &[&str], stdout: impl AsRef<[u8]>) -> Row {
    Row {
        args: args.iter().map(|arg| arg.as_bytes().to_vec()).collect(),
        stdin: Regular(Vec::new()),
        posix: false,
        stdout_is: Stdout::Kept,
        closes_fail: false,
        early: None,
        code: 0,
        stdout: stdout.as_ref().to_vec(),
        stderr: String::new(),
    }
}

/// The arguments of a table entry, which have no spaces in them.
pub fn words(args: &str) -> Vec<&str> {
    args.split(' ').filter(|word| !word.is_empty()).collect()
}

/// A row whose arguments have no spaces in them.
pub fn of(args: &str, stdout: impl AsRef<[u8]>) -> Row {
    row(&words(args), stdout)
}

impl Row {
    pub fn reads(mut self, stdin: Stdin) -> Row {
        self.stdin = stdin;
        self
    }

    /// The octets of the file `in` and of standard input.
    pub fn with_in(self, text: impl AsRef<[u8]>) -> Row {
        self.reads(Regular(text.as_ref().to_vec()))
    }

    pub fn into_full(mut self) -> Row {
        self.stdout_is = Stdout::Full;
        self
    }

    pub fn posix(mut self) -> Row {
        self.posix = true;
        self
    }

    /// Exit 1 with these lines on standard error, each after the name of the tool.
    pub fn reports(mut self, lines: &[&str]) -> Row {
        self.code = 1;
        self.stderr = lines
            .iter()
            .map(|line| format!("{TOOL}: {line}\n"))
            .collect();
        self
    }

    /// Exit 1 with this line and GNU's `Try` line.
    pub fn misuses(self, line: &str) -> Row {
        let mut row = self.reports(&[line]);
        row.stderr
            .push_str(&format!("Try '{TOOL} --help' for more information.\n"));
        row
    }
}

/// The octets for a message, cut short when there are many.
fn shown(octets: &[u8]) -> String {
    let start = octets[..octets.len().min(200)].escape_ascii();
    format!("{} octets \"{start}\"", octets.len())
}

/// A packet socket that holds `texts`, and its other end. A read takes one
/// packet at most, so the texts are the pieces in which the input arrives.
fn packets(texts: &[Vec<u8>]) -> (File, File) {
    let mut ends = [0; 2];
    // SAFETY: `ends` has room for the two descriptors, and each then has one
    // owner.
    let (reader, mut writer) = unsafe {
        let made = libc::socketpair(libc::AF_UNIX, libc::SOCK_SEQPACKET, 0, ends.as_mut_ptr());
        assert_eq!(made, 0, "{}", std::io::Error::last_os_error());
        let own = |end| File::from(OwnedFd::from_raw_fd(end));
        (own(ends[0]), own(ends[1]))
    };
    for text in texts {
        assert!(!text.is_empty() && text.len() <= CHUNK);
        assert_eq!(writer.write(text).unwrap(), text.len());
    }
    (reader, writer)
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
/// standard streams and working directory it replaces.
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
    let mut environment: Vec<(Vec<u8>, Vec<u8>)> = vec![(b"LC_ALL".into(), b"C".into())];
    if row.posix {
        environment.push((b"POSIXLY_CORRECT".into(), Vec::new()));
    }
    if row.closes_fail {
        fail_later_closes()?;
    }
    let seen = ken_cli::run_elaborated_program_effect_observation(
        env,
        results,
        &row.args,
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

/// From here on, no descriptor above the three standard streams can be closed in
/// this process: `close` answers EIO and leaves it open.
fn fail_later_closes() -> Result<(), String> {
    let step = |code: u32, jt: u8, jf: u8, k: u32| libc::sock_filter {
        code: code as u16,
        jt,
        jf,
        k,
    };
    let load = libc::BPF_LD | libc::BPF_W | libc::BPF_ABS;
    let answer = libc::BPF_RET | libc::BPF_K;
    let arguments = std::mem::offset_of!(libc::seccomp_data, args) as u32;
    let mut filter = [
        step(
            load,
            0,
            0,
            std::mem::offset_of!(libc::seccomp_data, nr) as u32,
        ),
        step(
            libc::BPF_JMP | libc::BPF_JEQ | libc::BPF_K,
            0,
            2,
            libc::SYS_close as u32,
        ),
        // The low half of the first argument, on a little-endian machine.
        step(load, 0, 0, arguments),
        step(libc::BPF_JMP | libc::BPF_JGE | libc::BPF_K, 1, 0, 3),
        step(answer, 0, 0, libc::SECCOMP_RET_ALLOW),
        step(answer, 0, 0, libc::SECCOMP_RET_ERRNO | libc::EIO as u32),
    ];
    let program = libc::sock_fprog {
        len: filter.len() as u16,
        filter: filter.as_mut_ptr(),
    };
    // SAFETY: `program` points at `filter`, and the kernel copies both before it
    // returns. The filter binds only this forked child.
    let done = unsafe {
        libc::prctl(libc::PR_SET_NO_NEW_PRIVS, 1, 0, 0, 0) == 0
            && libc::prctl(libc::PR_SET_SECCOMP, libc::SECCOMP_MODE_FILTER, &program) == 0
    };
    done.then_some(())
        .ok_or_else(|| std::io::Error::last_os_error().to_string())
}

/// Checks the tool once, runs every row in its own child process, and fails
/// with all the rows that differ.
pub fn check_rows(name: &'static str, rows: Vec<Row>) {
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
        let dir = tempfile::tempdir_in("/tmp").unwrap();
        let out = tempfile::tempdir_in("/tmp").unwrap();
        fill(dir.path());
        if let Regular(text) = &row.stdin {
            std::fs::write(dir.path().join("in"), text).unwrap();
        }
        let at = |name: &str| out.path().join(name);
        let mut other_end = None;
        let stdin = match &row.stdin {
            Regular(_) => File::open(dir.path().join("in")).unwrap(),
            Folder => File::open(dir.path().join("d")).unwrap(),
            Pieces(texts) => packets(texts).0,
            Endless(texts) => {
                let (reader, writer) = packets(texts);
                other_end = Some(writer);
                reader
            }
        };
        let stdout = match row.stdout_is {
            Stdout::Kept => File::create(at("stdout")).unwrap(),
            Stdout::Full => File::options().write(true).open("/dev/full").unwrap(),
            // The reader is dropped here.
            Stdout::Gone => File::from(OwnedFd::from(std::io::pipe().unwrap().1)),
        };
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
            // Only the parent may keep the input from ending.
            drop(other_end);
            let ran = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                run_row(program, row, dir.path(), streams)
            }));
            let (name, text) = match ran {
                Ok(Ok(code)) => ("code", code.to_string()),
                Ok(Err(error)) => ("error", error),
                Err(_) => ("error", "panic".to_owned()),
            };
            let _ = std::fs::write(at(name), text);
            // SAFETY: `_exit` ends the child at once, without unwinding.
            unsafe { libc::_exit(0) };
        }
        drop((stdout, stderr));
        if let Some(start) = &row.early {
            while begun.elapsed() < ROW && std::fs::read(at("stdout")).unwrap() != *start {
                std::thread::sleep(Duration::from_millis(5));
            }
            let seen = std::fs::read(at("stdout")).unwrap();
            if seen != *start {
                failures.push(format!("before the input ended: {}", shown(&seen)));
            }
            other_end = None;
        }
        let ended = wait_for(child);
        drop(other_end);
        longest = longest.max(begun.elapsed());
        let read = |name: &str| std::fs::read(at(name)).unwrap_or_default();
        let lossy = |name: &str| String::from_utf8_lossy(&read(name)).into_owned();
        let shown_args = row.args.iter().map(|arg| arg.escape_ascii().to_string());
        let args: Vec<String> = shown_args.collect();
        if ended != Some(0) || !read("error").is_empty() {
            failures.push(format!("{args:?}: {ended:?}: {}", lossy("error")));
            if ended.is_none() {
                break;
            }
            continue;
        }
        let mut wrong = Vec::new();
        let (code, stderr, stdout) = (lossy("code"), lossy("stderr"), read("stdout"));
        if code != row.code.to_string() {
            wrong.push(format!("exit {code}, expected {}", row.code));
        }
        if stderr != row.stderr {
            wrong.push(format!("stderr {stderr:?}\n  expected {:?}", row.stderr));
        }
        if row.stdout_is == Stdout::Kept && stdout != row.stdout {
            let (seen, expected) = (shown(&stdout), shown(&row.stdout));
            wrong.push(format!("stdout {seen}\n  expected {expected}"));
        }
        if !wrong.is_empty() {
            failures.push(format!("{args:?}\n  {}", wrong.join("\n  ")));
        }
    }
    eprintln!(
        "{name}: {} rows: {:?}, the longest {longest:?}",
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

/// AC-1. Promise class: normative compatibility vector (what GNU prints).
/// Runs the tool through `ken run`, in a folder that `fill` made, with the
/// standard streams where the shell's `redirection` puts them.
pub fn ken_run(args: &str, redirection: &str) -> (Option<i32>, Vec<u8>, String) {
    let dir = tempfile::tempdir_in("/tmp").unwrap();
    fill(dir.path());
    let out = tempfile::tempdir_in("/tmp").unwrap();
    let output = |name: &str| File::create(out.path().join(name)).unwrap();
    let mut command = Command::new("/bin/sh");
    command
        .args(["-c", &format!("exec \"$@\" {redirection}"), "sh"])
        .arg(env!("CARGO_BIN_EXE_ken"))
        .arg("run")
        .arg(tool())
        .arg("--")
        .args(words(args))
        .current_dir(dir.path())
        .env_remove("RUST_MIN_STACK")
        .env_remove("POSIXLY_CORRECT")
        .stdin(Stdio::null())
        .stdout(output("stdout"))
        .stderr(output("stderr"));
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
    eprintln!("ken run: {:?} (watchdog {RUN:?})", started.elapsed());
    let read = |name: &str| std::fs::read(out.path().join(name)).unwrap();
    let stderr = String::from_utf8(read("stderr")).unwrap();
    (status.code(), read("stdout"), stderr)
}
