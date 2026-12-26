//! APP-COREUTILS-BASENC: `examples/basenc/basenc.ken.md`, checked and run.
//!
//! The expected output, messages and exit codes are what GNU coreutils 9.7
//! `basenc` gave with `LC_ALL=C` for the same arguments, input and files,
//! recorded as constants. No test runs a `basenc` program. The tests named
//! `*_as_stated` pin the tool's own answers and say what GNU does.
//!
//! A `ken run` of this tool spends most of its time checking it. So a row test
//! checks the tool once, forks, and runs the checked program in one child for
//! each row, on the real host, with the library function behind `ken run`.
#![cfg(target_os = "linux")]

use std::fs::File;
use std::io::Write;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use ken_elaborator::modules::{discover_source_path, SourcePathKind};
use ken_elaborator::{ElabEnv, ElabResult};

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

const TRY: &str = "Try 'basenc --help' for more information.\n";

// What the tool asks for in one read, `chunk_capacity` in its text.
const CHUNK: usize = 4096;

fn tool() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/basenc/basenc.ken.md")
}

/// The folder of every row. `in` holds what standard input gives.
fn fill(dir: &Path) {
    let files: [(&str, &[u8]); 8] = [
        ("a", b"abc"),
        ("e", b""),
        ("b", b"\xff\xfe\xfd\xfc"),
        ("l", &[b'x'; 60]),
        ("h", b"hello world\n"),
        ("t", b"616263"),
        ("-d", b"dash"),
        ("un", b"no"),
    ];
    for (name, contents) in files {
        std::fs::write(dir.join(name), contents).unwrap();
    }
    std::fs::set_permissions(dir.join("un"), PermissionsExt::from_mode(0)).unwrap();
    std::fs::create_dir(dir.join("d")).unwrap();
    let links = [
        ("a", "link"),
        ("loop", "loop"),
        ("none", "lost"),
        ("/etc/hostname", "away"),
    ];
    for (to, link) in links {
        std::os::unix::fs::symlink(to, dir.join(link)).unwrap();
    }
    let pipe = std::ffi::CString::new(dir.join("pipe").as_os_str().as_bytes()).unwrap();
    // SAFETY: `pipe` is a NUL-terminated path that outlives the call.
    assert_eq!(unsafe { libc::mkfifo(pipe.as_ptr(), 0o600) }, 0);
}

enum Stdin {
    Regular(Vec<u8>),
    /// The folder `d`.
    Folder,
    /// Each read gets one of these texts, and then the end of the input.
    Pieces(Vec<Vec<u8>>),
    /// The same, but the input does not end: a read after the last text waits
    /// for ever.
    Endless(Vec<Vec<u8>>),
}
use Stdin::{Endless, Folder, Pieces, Regular};

#[derive(PartialEq)]
enum Stdout {
    Kept,
    /// `/dev/full`, which refuses every write.
    Full,
    /// A pipe that nobody reads.
    Gone,
}

/// One run in a folder of its own: its arguments, standard input and
/// environment, and what it must print and return.
struct Row {
    args: Vec<Vec<u8>>,
    stdin: Stdin,
    posix: bool,
    stdout_is: Stdout,
    /// The host cannot close what the run opens.
    closes_fail: bool,
    /// The start of the output, which has to be there before an endless input
    /// ends. It then ends.
    early: Option<Vec<u8>>,
    code: i32,
    stdout: Vec<u8>,
    stderr: String,
}

/// A row that ends with exit code 0 and this output, until it is told
/// otherwise.
fn row(args: &[&str], stdout: impl AsRef<[u8]>) -> Row {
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
fn words(args: &str) -> Vec<&str> {
    args.split(' ').filter(|word| !word.is_empty()).collect()
}

/// A row whose arguments have no spaces in them.
fn of(args: &str, stdout: impl AsRef<[u8]>) -> Row {
    row(&words(args), stdout)
}

impl Row {
    fn reads(mut self, stdin: Stdin) -> Row {
        self.stdin = stdin;
        self
    }

    /// The octets of the file `in` and of standard input.
    fn with_in(self, text: impl AsRef<[u8]>) -> Row {
        self.reads(Regular(text.as_ref().to_vec()))
    }

    fn into_full(mut self) -> Row {
        self.stdout_is = Stdout::Full;
        self
    }

    fn posix(mut self) -> Row {
        self.posix = true;
        self
    }

    /// Exit 1 with these lines on standard error, each after `basenc: `.
    fn reports(mut self, lines: &[&str]) -> Row {
        self.code = 1;
        self.stderr = lines
            .iter()
            .map(|line| format!("basenc: {line}\n"))
            .collect();
        self
    }

    /// Exit 1 with this line and GNU's `Try` line.
    fn misuses(self, line: &str) -> Row {
        let mut row = self.reports(&[line]);
        row.stderr.push_str(TRY);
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
        let dir = tempfile::tempdir_in("/tmp").unwrap();
        let out = tempfile::tempdir_in("/tmp").unwrap();
        fill(dir.path());
        if let Regular(text) = &row.stdin {
            std::fs::write(dir.path().join("in"), text).unwrap();
        }
        // Opening a named pipe waits for its other end, in GNU too. This is
        // both ends, and it does not wait.
        let mut both_ends = File::options();
        both_ends.read(true).write(true);
        let _pipe = both_ends.open(dir.path().join("pipe")).unwrap();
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
/// AC-1. Promise class: normative compatibility vector. The commands of the work
/// package, in its order.
#[test]
fn commands_match_gnu() {
    let rows = vec![
        of("--base64 a", "YWJj\n"),
        of("--base64 e", ""),
        of("--base64 b", "//79/A==\n"),
        of("--base64 l", "eHh4eHh4eHh4eHh4eHh4eHh4eHh4eHh4eHh4eHh4eHh4eHh4eHh4eHh4eHh4eHh4eHh4eHh4eHh4\neHh4\n"),
        of("--base64 h", "aGVsbG8gd29ybGQK\n"),
        of("--base64 -w 5 b", "//79/\nA==\n"),
        of("--base64 -w 0 b", "//79/A=="),
        of("--base64url a", "YWJj\n"),
        of("--base64url e", ""),
        of("--base64url b", "__79_A==\n"),
        of("--base64url l", "eHh4eHh4eHh4eHh4eHh4eHh4eHh4eHh4eHh4eHh4eHh4eHh4eHh4eHh4eHh4eHh4eHh4eHh4eHh4\neHh4\n"),
        of("--base64url h", "aGVsbG8gd29ybGQK\n"),
        of("--base64url -w 5 b", "__79_\nA==\n"),
        of("--base64url -w 0 b", "__79_A=="),
        of("--base32 a", "MFRGG===\n"),
        of("--base32 e", ""),
        of("--base32 b", "777P37A=\n"),
        of("--base32 l", "PB4HQ6DYPB4HQ6DYPB4HQ6DYPB4HQ6DYPB4HQ6DYPB4HQ6DYPB4HQ6DYPB4HQ6DYPB4HQ6DYPB4H\nQ6DYPB4HQ6DYPB4HQ6DY\n"),
        of("--base32 h", "NBSWY3DPEB3W64TMMQFA====\n"),
        of("--base32 -w 5 b", "777P3\n7A=\n"),
        of("--base32 -w 0 b", "777P37A="),
        of("--base32hex a", "C5H66===\n"),
        of("--base32hex e", ""),
        of("--base32hex b", "VVVFRV0=\n"),
        of("--base32hex l", "F1S7GU3OF1S7GU3OF1S7GU3OF1S7GU3OF1S7GU3OF1S7GU3OF1S7GU3OF1S7GU3OF1S7GU3OF1S7\nGU3OF1S7GU3OF1S7GU3O\n"),
        of("--base32hex h", "D1IMOR3F41RMUSJCCG50====\n"),
        of("--base32hex -w 5 b", "VVVFR\nV0=\n"),
        of("--base32hex -w 0 b", "VVVFRV0="),
        of("--base16 a", "616263\n"),
        of("--base16 e", ""),
        of("--base16 b", "FFFEFDFC\n"),
        of("--base16 l", "7878787878787878787878787878787878787878787878787878787878787878787878787878\n78787878787878787878787878787878787878787878\n"),
        of("--base16 h", "68656C6C6F20776F726C640A\n"),
        of("--base16 -w 5 b", "FFFEF\nDFC\n"),
        of("--base16 -w 0 b", "FFFEFDFC"),
        of("--base2msbf a", "011000010110001001100011\n"),
        of("--base2msbf e", ""),
        of("--base2msbf b", "11111111111111101111110111111100\n"),
        of("--base2msbf l", "0111100001111000011110000111100001111000011110000111100001111000011110000111\n1000011110000111100001111000011110000111100001111000011110000111100001111000\n0111100001111000011110000111100001111000011110000111100001111000011110000111\n1000011110000111100001111000011110000111100001111000011110000111100001111000\n0111100001111000011110000111100001111000011110000111100001111000011110000111\n1000011110000111100001111000011110000111100001111000011110000111100001111000\n011110000111100001111000\n"),
        of("--base2msbf h", "0110100001100101011011000110110001101111001000000111011101101111011100100110\n11000110010000001010\n"),
        of("--base2msbf -w 5 b", "11111\n11111\n11111\n01111\n11011\n11111\n00\n"),
        of("--base2msbf -w 0 b", "11111111111111101111110111111100"),
        of("--base2lsbf a", "100001100100011011000110\n"),
        of("--base2lsbf e", ""),
        of("--base2lsbf b", "11111111011111111011111100111111\n"),
        of("--base2lsbf l", "0001111000011110000111100001111000011110000111100001111000011110000111100001\n1110000111100001111000011110000111100001111000011110000111100001111000011110\n0001111000011110000111100001111000011110000111100001111000011110000111100001\n1110000111100001111000011110000111100001111000011110000111100001111000011110\n0001111000011110000111100001111000011110000111100001111000011110000111100001\n1110000111100001111000011110000111100001111000011110000111100001111000011110\n000111100001111000011110\n"),
        of("--base2lsbf h", "0001011010100110001101100011011011110110000001001110111011110110010011100011\n01100010011001010000\n"),
        of("--base2lsbf -w 5 b", "11111\n11101\n11111\n11011\n11110\n01111\n11\n"),
        of("--base2lsbf -w 0 b", "11111111011111111011111100111111"),
        of("--z85 a", "").reports(&["invalid input (length must be multiple of 4 characters)"]),
        of("--z85 e", ""),
        of("--z85 b", "%nI#{\n"),
        of("--z85 l", "CZaETCZaETCZaETCZaETCZaETCZaETCZaETCZaETCZaETCZaETCZaETCZaETCZaETCZaETCZaET\n"),
        of("--z85 h", "xK#0@zY<mxA+]m[\n"),
        of("--z85 -w 5 b", "%nI#{\n"),
        of("--z85 -w 0 b", "%nI#{"),
        of("--base58 a", "").misuses("unrecognized option '--base58'"),
        of("--base58 e", "").misuses("unrecognized option '--base58'"),
        of("--base58 b", "").misuses("unrecognized option '--base58'"),
        of("--base58 l", "").misuses("unrecognized option '--base58'"),
        of("--base58 h", "").misuses("unrecognized option '--base58'"),
        of("--base58 -w 5 b", "").misuses("unrecognized option '--base58'"),
        of("--base58 -w 0 b", "").misuses("unrecognized option '--base58'"),
        of("a", "").misuses("missing encoding type"),
        of("--base16 nosuch", "").reports(&["nosuch: No such file or directory"]),
        of("--base16 d", "").reports(&["read error: Is a directory"]),
        of("--base16 a b", "").misuses("extra operand 'b'"),
        of("--base16 --base2msbf b", "11111111111111101111110111111100\n"),
        of("--base2msbf --base16 b", "FFFEFDFC\n"),
        of("--base16 -w x a", "").reports(&["invalid wrap size: 'x'"]),
        of("--base16 -w -1 a", "").reports(&["invalid wrap size: '-1'"]),
        row(&["--base16", "-w", "", "a"], "").reports(&["invalid wrap size: ''"]),
        of("--base16 -w 99999999999999999999 a", "616263"),
        of("--nope a", "").misuses("unrecognized option '--nope'"),
        of("-q a", "").misuses("invalid option -- 'q'"),
        of("--base16 -- a", "616263\n"),
        of("--base a", "").misuses("option '--base' is ambiguous; possibilities: '--base64' '--base64url' '--base32' '--base32hex' '--base16' '--base2msbf' '--base2lsbf'"),
        of("--base2 a", "").misuses("option '--base2' is ambiguous; possibilities: '--base2msbf' '--base2lsbf'"),
        of("--base64u b", "__79_A==\n"),
        of("--base16 -d in", "abc").with_in("616263"),
        of("--base16 -d in", "abc").with_in("6162\n63\n"),
        of("--base16 -d in", "ab").with_in("61626").reports(&["invalid input"]),
        of("--base16 -d in", "ab").with_in("6162zz").reports(&["invalid input"]),
        of("--base16 -d in", b"\xff\xfe").with_in("fffe"),
        of("--base16 -d in", b"\xff\xfe").with_in("FfFe"),
        of("--base16 -d -i in", "abc").with_in("61-62 63"),
        of("--base16 -d -i in", "ab").with_in("6162g"),
        of("--base16 -d in", "a").with_in("61 62").reports(&["invalid input"]),
        of("--base64url -d in", b"\xff\xfe\xfd\xfc").with_in("__79_A=="),
        of("--base64url -d in", b"\xff\xfe\xfd\xfc").with_in("__79_A"),
        of("--base64url -d in", "").with_in("//79/A==").reports(&["invalid input"]),
        of("--base64url -d -i in", b"\xff\xfe\xfd\xfc").with_in("__#79_A=="),
        of("--base64url -d in", b"\xff\xfe\xfd\xfcabc").with_in("__79_A==YWJj"),
        of("--base64url -d in", "").with_in("+/79").reports(&["invalid input"]),
        of("--base64 -d in", "").with_in("__79").reports(&["invalid input"]),
        of("--base32hex -d in", b"\xff\xfe\xfd\xfc").with_in("VVVFRV0="),
        of("--base32hex -d in", "abc").with_in("C5H66==="),
        of("--base32hex -d in", "abc").with_in("C5H66"),
        of("--base32hex -d in", "").with_in("c5h66===").reports(&["invalid input"]),
        of("--base32hex -d -i in", "abc").with_in("C5-H66==="),
        of("--base32hex -d in", "abc").with_in("C5H66W==").reports(&["invalid input"]),
        of("--base2msbf -d in", "ab").with_in("0110000101100010"),
        of("--base2msbf -d in", "").with_in("0110000").reports(&["invalid input"]),
        of("--base2msbf -d in", "").with_in("01100002").reports(&["invalid input"]),
        of("--base2msbf -d -i in", "a").with_in("0110x0001"),
        of("--base2lsbf -d in", "ab").with_in("1000011001000110"),
        of("--base2lsbf -d in", "ab").with_in("10000110\n01000110\n"),
        of("--z85 -d in", b"\x86O\xd2o\xb5Y\xf7[").with_in("HelloWorld"),
        of("--z85 -d in", b"\x86O\xd2o").with_in("Hello"),
        of("--z85 -d in", "").with_in("Hell").reports(&["invalid input"]),
        of("--z85 -d in", "").with_in("Hel~o").reports(&["invalid input"]),
        of("--z85 -d -i in", b"\x86O\xd2o").with_in("Hel~lo"),
        of("--z85 -d in", "").with_in("%nSc1").reports(&["invalid input"]),
        of("--z85 -d in", "").with_in("#####").reports(&["invalid input"]),
    ];
    check_rows("commands_match_gnu", rows);
}

/// AC-1. Promise class: normative compatibility vector (what GNU takes as an
/// option, a COLS and an operand, and what it says when it refuses).
#[test]
fn options_match_gnu() {
    let rows = vec![
        of("--base16", ""),
        of("--base16 -", ""),
        of("--base16 - -", "").misuses("extra operand '-'"),
        of("--base16 a a", "").misuses("extra operand 'a'"),
        of("a --base16", "616263\n"),
        of("a", "").misuses("missing encoding type"),
        of("--base16 -d t", "abc"),
        of("--base16 --decode t", "abc"),
        of("--base16 --dec t", "abc"),
        of("--base16 --d t", "abc"),
        of("--base16 --i -d t", "abc"),
        of("--base16 --ignore-garbage -di t", "abc"),
        of("--base16 -id t", "abc"),
        of("--base16 -dw t", "").reports(&["invalid wrap size: 't'"]),
        of("--base16 -dw 5 t", "abc"),
        of("--base16 -dw5 t", "abc"),
        of("--base16 -w3 a", "616\n263\n"),
        of("--base16 --wrap=3 a", "616\n263\n"),
        of("--base16 --wrap 3 a", "616\n263\n"),
        of("--base16 --w=3 a", "616\n263\n"),
        of("--base16 --wrap= a", "").reports(&["invalid wrap size: ''"]),
        of("--base16 --wrap", "").misuses("option '--wrap' requires an argument"),
        of("--base16 -w", "").misuses("option requires an argument -- 'w'"),
        of("--base16 --decode=x t", "").misuses("option '--decode' doesn't allow an argument"),
        of("--base16=x a", "").misuses("option '--base16' doesn't allow an argument"),
        of("--base=x a", "").misuses("option '--base=x' is ambiguous; possibilities: '--base64' '--base64url' '--base32' '--base32hex' '--base16' '--base2msbf' '--base2lsbf'"),
        of("--ignore=x a", "").misuses("option '--ignore-garbage' doesn't allow an argument"),
        of("--b a", "").misuses("option '--b' is ambiguous; possibilities: '--base64' '--base64url' '--base32' '--base32hex' '--base16' '--base2msbf' '--base2lsbf'"),
        of("--base6 a", "").misuses("option '--base6' is ambiguous; possibilities: '--base64' '--base64url'"),
        of("--base64 a", "YWJj\n"),
        of("--base3 a", "").misuses("option '--base3' is ambiguous; possibilities: '--base32' '--base32hex'"),
        of("--base32 a", "MFRGG===\n"),
        of("--base1 a", "616263\n"),
        of("--base16m a", "").misuses("unrecognized option '--base16m'"),
        of("--base2m a", "011000010110001001100011\n"),
        of("--base2l a", "100001100100011011000110\n"),
        of("--z a", "").reports(&["invalid input (length must be multiple of 4 characters)"]),
        of("--z85 b", "%nI#{\n"),
        of("--z8=1 b", "").misuses("option '--z85' doesn't allow an argument"),
        of("--nope=x a", "").misuses("unrecognized option '--nope=x'"),
        of("--= a", "").misuses("option '--=' is ambiguous; possibilities: '--decode' '--wrap' '--ignore-garbage' '--base64' '--base64url' '--base32' '--base32hex' '--base16' '--base2msbf' '--base2lsbf' '--z85' '--help' '--version'"),
        of("--=x a", "").misuses("option '--=x' is ambiguous; possibilities: '--decode' '--wrap' '--ignore-garbage' '--base64' '--base64url' '--base32' '--base32hex' '--base16' '--base2msbf' '--base2lsbf' '--z85' '--help' '--version'"),
        of("--base16 -D a", "").misuses("invalid option -- 'D'"),
        of("--base16 -di -x t", "").misuses("invalid option -- 'x'"),
        of("-x -w y", "").misuses("invalid option -- 'x'"),
        of("-w y -x", "").reports(&["invalid wrap size: 'y'"]),
        of("-w y", "").reports(&["invalid wrap size: 'y'"]),
        of("-w y a b", "").reports(&["invalid wrap size: 'y'"]),
        of("-w 5 a", "").misuses("missing encoding type"),
        of("--base16 a b -w x", "").reports(&["invalid wrap size: 'x'"]),
        of("--base16 a b --nope", "").misuses("unrecognized option '--nope'"),
        of("--base16 -- a -d", "").misuses("extra operand '-d'"),
        of("--base16 -- -d", "64617368\n"),
        row(&["--base16", ""], "").reports(&["'': No such file or directory"]),
        row(&["--base16", "-w", " 3", "a"], "616\n263\n"),
        of("--base16 -w +3 a", "616\n263\n"),
        of("--base16 -w -0 a", "616263"),
        row(&["--base16", "-w", "3 ", "a"], "").reports(&["invalid wrap size: '3 '"]),
        of("--base16 -w 3k a", "").reports(&["invalid wrap size: '3k'"]),
        of("--base16 -w 3K a", "").reports(&["invalid wrap size: '3K'"]),
        of("--base16 -w 0x3 a", "").reports(&["invalid wrap size: '0x3'"]),
        of("--base16 -w 03 a", "616\n263\n"),
        row(&["--base16", "-w", " +3", "a"], "616\n263\n"),
        row(&["--base16", "-w", "+ 3", "a"], "").reports(&["invalid wrap size: '+ 3'"]),
        of("--base16 -w ++3 a", "").reports(&["invalid wrap size: '++3'"]),
        of("--base16 -w + a", "").reports(&["invalid wrap size: '+'"]),
        row(&["--base16", "-w", " ", "a"], "").reports(&["invalid wrap size: ' '"]),
        of("--base16 -w 9223372036854775807 a", "616263\n"),
        of("--base16 -w 9223372036854775808 a", "616263"),
        of("--base16 -w -9223372036854775809 a", "").reports(&["invalid wrap size: '-9223372036854775809'"]),
        of("--base16 -w 99999999999999999999x a", "").reports(&["invalid wrap size: '99999999999999999999x'"]),
        of("--base16 -w 3'x a", "").reports(&["invalid wrap size: '3\\'x'"]),
        of("--base16 -w 3b a", "").reports(&["invalid wrap size: '3b'"]),
        of("--base16 -d -w x t", "").reports(&["invalid wrap size: 'x'"]),
        of("--base16 -d -w -1 t", "").reports(&["invalid wrap size: '-1'"]),
        of("--base16 -d -w 5 t", "abc"),
        of("--base16 -w x -w 5 a", "").reports(&["invalid wrap size: 'x'"]),
        of("--base16 -w 5 -w 3 a", "616\n263\n"),
        of("--z85 -w 4 a", "").reports(&["invalid input (length must be multiple of 4 characters)"]),
        of("--z85 a", "").reports(&["invalid input (length must be multiple of 4 characters)"]),
        of("--z85 -d t", b"\x12\xb5%\x19").reports(&["invalid input"]),
        of("--z85 --base16 a", "616263\n"),
        of("--base16 -d -d t", "abc"),
        of("--base16 -d d", "").reports(&["read error: Is a directory"]),
        of("--base16 -d nosuch", "").reports(&["nosuch: No such file or directory"]),
        of("--base16 nosuch/x", "").reports(&["nosuch/x: No such file or directory"]),
        of("--base16 a/x", "").reports(&["a/x: Not a directory"]),
        row(&["--base16", "no such"], "").reports(&["'no such': No such file or directory"]),
        of("--base16 a/", "").reports(&["a/: Not a directory"]),
        of("--base16 d/", "").reports(&["read error: Is a directory"]),
        of("--base16 a'b x y", "").misuses("extra operand 'x'"),
        row(&["--base16", "x y", "z w"], "").misuses("extra operand 'z w'"),
        of("--base16 -i a", "616263\n"),
        of("--base16 -i t", "363136323633\n"),
        of("--bas a", "").misuses("option '--bas' is ambiguous; possibilities: '--base64' '--base64url' '--base32' '--base32hex' '--base16' '--base2msbf' '--base2lsbf'"),
        of("--base64 --base32 a b", "").misuses("extra operand 'b'"),
        of("--", "").misuses("missing encoding type"),
        of("--base16 --", ""),
        of("-", "").misuses("missing encoding type"),
        of("-- --base16", "").misuses("missing encoding type"),
        of("a b", "").misuses("missing encoding type"),
        of("a b c", "").misuses("missing encoding type"),
        row(&["--base16", "-w", "\t3", "a"], "616\n263\n"),
        row(&["--base16", "-w", "\n3", "a"], "616\n263\n"),
        row(&["--base16", "-w", "\r3", "a"], "616\n263\n"),
        row(&["--base16", "-w", "\x0b3", "a"], "616\n263\n"),
        row(&["--base16", "-w", "\x0c3", "a"], "616\n263\n"),
        of("--base16 -w - a", "").reports(&["invalid wrap size: '-'"]),
        of("--base16 -w 1 a", "6\n1\n6\n2\n6\n3\n"),
        of("--base16 -w 6 a", "616263\n"),
        of("--base16 -w 7 a", "616263\n"),
        of("--base64 --z85 b", "%nI#{\n"),
        of("--base64=", "").misuses("option '--base64' doesn't allow an argument"),
        of("--z85= b", "").misuses("option '--z85' doesn't allow an argument"),
        of("--base64 -wd a", "").reports(&["invalid wrap size: 'd'"]),
        of("--base16 -d -w0 t", "abc"),
        of("--base16 -w0d t", "").reports(&["invalid wrap size: '0d'"]),
        of("--base16 --wrap=5x a", "").reports(&["invalid wrap size: '5x'"]),
        of("--base16 --wrap 5x a", "").reports(&["invalid wrap size: '5x'"]),
        of("--w x a", "").reports(&["invalid wrap size: 'x'"]),
        of("--base16 --wrap -- -d", "").reports(&["invalid wrap size: '--'"]),
        of("--base16 -w -- -d", "").reports(&["invalid wrap size: '--'"]),
        of("--base16 --bogus nosuch", "").misuses("unrecognized option '--bogus'"),
        of("--base16 nosuch a", "").misuses("extra operand 'a'"),
        of("--base16 -id", ""),
        of("--base16 -- -- a", "").misuses("extra operand 'a'"),
        of("--base16 - a", "").misuses("extra operand 'a'"),
        of("--base64url -w 1 b", "_\n_\n7\n9\n_\nA\n=\n=\n"),
        of("--base16 un", "").reports(&["un: Permission denied"]),
        of("--base16 link", "616263\n"),
        of("--base16 lost", "").reports(&["lost: No such file or directory"]),
        of("--base16 loop", "").reports(&["loop: Too many levels of symbolic links"]),
        of("--base16 ./a", "616263\n"),
        of("--base16 x:y", "").reports(&["'x:y': No such file or directory"]),
        of("--base16 a'b", "").reports(&["\"a'b\": No such file or directory"]),
        row(&["--base16", "a\nb"], "").reports(&["'a'$'\\n''b': No such file or directory"]),
        of("--base16 $x", "").reports(&["'$x': No such file or directory"]),
        of("--base16 a a'b", "").misuses("extra operand 'a\\'b'"),
        row(&["--base16", "a", "a\nb"], "").misuses("extra operand 'a\\nb'"),
        of("--base16 -w $x a", "").reports(&["invalid wrap size: '$x'"]),
        of("--base16 d/x", "").reports(&["d/x: No such file or directory"]),
        of("--base16 link/x", "").reports(&["link/x: Not a directory"]),
        of("--base16 .", "").reports(&["read error: Is a directory"]),
        // POSIXLY_CORRECT ends the options at the first operand.
        of("--base16 a -d", "").posix().misuses("extra operand '-d'"),
        of("a --base16", "").posix().misuses("missing encoding type"),
        of("--base16 -d t", "abc").posix(),
        of("--base16 -- a", "616263\n").posix(),
    ];
    check_rows("options_match_gnu", rows);
}

/// The texts of one encoding: a text, the octets it gives, and whether it is
/// valid.
type Texts<'a> = (&'a str, &'a [(&'a str, &'a [u8], bool)]);

fn decoding_rows(options: &str, table: &[Texts]) -> Vec<Row> {
    let mut rows = Vec::new();
    for (encoding, texts) in table {
        for (text, octets, valid) in *texts {
            let row = of(&format!("{encoding} {options}"), octets).with_in(text);
            rows.push(if *valid {
                row
            } else {
                row.reports(&["invalid input"])
            });
        }
    }
    rows
}

/// AC-1. Promise class: normative compatibility vector (which octets GNU gives
/// for a short text, and whether it calls the text valid).
#[test]
fn short_base64_texts_decode_as_gnu_does() {
    let texts: &[Texts] = &[
        (
            "--base64",
            &[
                ("Q", b"", false),
                ("A", b"", false),
                ("=", b"", false),
                ("QQ", b"A", true),
                ("QA", b"@", true),
                ("Q=", b"", false),
                ("AQ", b"\x01", true),
                ("AA", b"\0", true),
                ("A=", b"", false),
                ("=Q", b"", false),
                ("=A", b"", false),
                ("==", b"", false),
                ("QQQ", b"A\x04", true),
                ("QQA", b"A\0", true),
                ("QQ=", b"A", false),
                ("QAQ", b"@\x04", true),
                ("QAA", b"@\0", true),
                ("QA=", b"@", false),
                ("Q=Q", b"", false),
                ("Q=A", b"", false),
                ("Q==", b"", false),
                ("AQQ", b"\x01\x04", true),
                ("AQA", b"\x01\0", true),
                ("AQ=", b"\x01", false),
                ("AAQ", b"\0\x04", true),
                ("AAA", b"\0\0", true),
                ("AA=", b"\0", false),
                ("A=Q", b"", false),
                ("A=A", b"", false),
                ("A==", b"", false),
                ("=QQ", b"", false),
                ("=QA", b"", false),
                ("=Q=", b"", false),
                ("=AQ", b"", false),
                ("=AA", b"", false),
                ("=A=", b"", false),
                ("==Q", b"", false),
                ("==A", b"", false),
                ("===", b"", false),
                ("QQ==", b"A", true),
                ("QQ=A", b"A", false),
                ("QQ=Q", b"A", false),
                ("QQA=", b"A\0", true),
                ("QQQ=", b"A\x04", true),
                ("QQE=", b"A\x01", true),
                ("QQQQ", b"A\x04\x10", true),
                ("Q===", b"", false),
                ("====", b"", false),
                ("=QQQ", b"", false),
                ("Q=QQ", b"", false),
                ("Q=Q=", b"", false),
                ("QQ=\n", b"A", true),
                ("QQ=\n\n", b"A", true),
                ("QQ\n=", b"A", false),
                ("QQ\n=\n", b"A", true),
                ("QQE=\n", b"A\x01", true),
                ("QR==", b"A", false),
                ("QR=\n", b"A", false),
                ("QQE\n", b"A\x01", true),
                ("QQ==\n", b"A", true),
                ("QQ=\n=", b"A", true),
                ("\n", b"", true),
                ("\n\nQ\nQ", b"A", true),
                ("QQ==QQ==", b"AA", true),
                ("QQ==QQ", b"AA", true),
                ("QQ==QQ=", b"AA", false),
                ("QQ==QQ=\n", b"AA", true),
                ("QQ===", b"A", false),
                ("QQ==Q", b"A", false),
                ("QQ==!", b"A", false),
                ("QQ=!", b"A", false),
                ("QQ=!\n", b"A", false),
                ("QQ!=", b"A", false),
                ("QQ!=\n", b"A", false),
                ("QQ!", b"A", false),
                ("!", b"", false),
                ("Q!QQ", b"", false),
                ("QQ!Q", b"A", false),
                ("QQE!", b"A\x01", false),
                ("QQ=\n!", b"A", false),
                ("QUJDQQ=Q", b"ABCA", false),
                ("QUJDRA!!RUZH", b"ABCD", false),
                ("QUJD QUJD", b"ABC", false),
                ("QUJD\r\n", b"ABC", false),
                ("QUJD\tQUJD", b"ABC", false),
                ("QUJDQUI", b"ABCAB", true),
                ("QUJD=", b"ABC", false),
                ("Q-_Q", b"", false),
                ("QUJD\0", b"ABC", false),
            ],
        ),
        (
            "--base64url",
            &[
                ("__-_", b"\xff\xff\xbf", true),
                ("QQ!=", b"A", false),
                ("_-==", b"\xff", false),
                ("_-=\n", b"\xff", false),
                ("_w", b"\xff", true),
                ("_w==", b"\xff", true),
                ("_w=\n", b"\xff", true),
                ("__8=", b"\xff\xff", true),
                ("__8", b"\xff\xff", true),
                ("a-b_", b"k\xe6\xff", true),
                ("a+b_", b"", false),
            ],
        ),
    ];
    check_rows(
        "short_base64_texts_decode_as_gnu_does",
        decoding_rows("-d", texts),
    );
}

/// As `short_base64_texts_decode_as_gnu_does`.
#[test]
fn short_base32_texts_decode_as_gnu_does() {
    let texts: &[Texts] = &[
        (
            "--base32",
            &[
                ("E", b"", false),
                ("A", b"", false),
                ("=", b"", false),
                ("EE", b"!", true),
                ("EA", b" ", true),
                ("E=", b"", false),
                ("AE", b"\x01", true),
                ("AA", b"\0", true),
                ("A=", b"", false),
                ("=E", b"", false),
                ("=A", b"", false),
                ("==", b"", false),
                ("IE======", b"A", true),
                ("IE=", b"", false),
                ("IE==", b"", false),
                ("IE=\n", b"A", true),
                ("IE=====", b"", false),
                ("IE=====\n", b"A", true),
                ("IE", b"A", true),
                ("IF", b"A", false),
                ("IF=\n", b"A", false),
                ("IF======", b"A", false),
                ("IFB", b"A", false),
                ("IFB=====", b"A", false),
                ("IFB=\n", b"A", false),
                ("IFBA", b"AB", true),
                ("IFBA====", b"AB", true),
                ("IFBA=\n", b"AB", true),
                ("IFBA===", b"", false),
                ("IFBB====", b"AB", false),
                ("IFBEG", b"ABC", true),
                ("IFBEG===", b"ABC", true),
                ("IFBEG=\n", b"ABC", true),
                ("IFBEG==", b"", false),
                ("IFBEG==\n", b"ABC", true),
                ("IFBEGR", b"ABC", false),
                ("IFBEGR==", b"ABC", false),
                ("IFBEGRA", b"ABCD", true),
                ("IFBEGRA=", b"ABCD", true),
                ("IFBEGRB=", b"ABCD", false),
                ("IFBEGRCF", b"ABCDE", true),
                ("IFBEGRCFI", b"ABCDE", false),
                ("IFBEGRCFIE", b"ABCDEA", true),
                ("IFBEGRCFIE=", b"ABCDE", false),
                ("IFBEGRCFIE======IE", b"ABCDEAA", true),
                ("IE!", b"A", false),
                ("IE=!", b"A", false),
                ("IE!=", b"", false),
                ("IE!=\n", b"A", false),
                ("IE=A", b"A", false),
                ("IE====A=", b"A", false),
                ("IE=====A", b"A", false),
                ("IE=====A\n", b"A", false),
                ("I!======", b"", false),
                ("IFBA!===", b"AB", false),
                ("========", b"", false),
                ("=\n", b"", false),
                ("ie======", b"", false),
                ("IF1E", b"A", false),
                ("IF8E", b"A", false),
                ("IFBE GRCF", b"AB", false),
                ("I\nE\n=\n=\n=\n=\n=\n=\n", b"A", true),
                ("IE======!", b"A", false),
                ("IFBEG=G=\n", b"ABC", false),
            ],
        ),
        (
            "--base32hex",
            &[
                ("84======", b"A", true),
                ("84", b"A", true),
                ("85", b"A", false),
                ("VVVVVVVV", b"\xff\xff\xff\xff\xff", true),
                ("vv", b"", false),
                ("84=\n", b"A", true),
                ("8AHG====", b"B\xa3", true),
                ("84=", b"", false),
            ],
        ),
    ];
    check_rows(
        "short_base32_texts_decode_as_gnu_does",
        decoding_rows("-d", texts),
    );
}

/// As `short_base64_texts_decode_as_gnu_does`, for the encodings without filling.
#[test]
fn short_unfilled_texts_decode_as_gnu_does() {
    let texts: &[Texts] = &[
        (
            "--base16",
            &[
                ("4", b"", false),
                ("41", b"A", true),
                ("414", b"A", false),
                ("4142", b"AB", true),
                ("4a4B", b"JK", true),
                ("4G", b"", false),
                ("G4", b"", false),
                ("41 42", b"A", false),
                ("41\n42\n", b"AB", true),
                ("4\n1", b"A", true),
                ("41=", b"A", false),
                ("4=", b"", false),
                ("=", b"", false),
                ("=\n", b"", false),
                ("41==", b"A", false),
                ("414=", b"A", false),
                ("4!", b"", false),
                ("41!", b"A", false),
                ("!", b"", false),
                ("\n", b"", true),
                ("4142434!44", b"ABC", false),
            ],
        ),
        (
            "--base2msbf",
            &[
                ("0", b"", false),
                ("01000001", b"A", true),
                ("0100000", b"", false),
                ("010000010", b"A", false),
                ("01000001\n01000010", b"AB", true),
                ("0100\n0001", b"A", true),
                ("01000002", b"", false),
                ("010000012", b"A", false),
                ("0100000=", b"", false),
                ("01000001=", b"A", false),
                ("2", b"", false),
                ("0 1000001", b"", false),
                ("\n", b"", true),
            ],
        ),
        (
            "--base2lsbf",
            &[
                ("0", b"", false),
                ("01000001", b"\x82", true),
                ("0100000", b"", false),
                ("010000010", b"\x82", false),
                ("01000001\n01000010", b"\x82B", true),
                ("0100\n0001", b"\x82", true),
                ("01000002", b"", false),
                ("010000012", b"\x82", false),
                ("0100000=", b"", false),
                ("01000001=", b"\x82", false),
                ("2", b"", false),
                ("0 1000001", b"", false),
                ("\n", b"", true),
            ],
        ),
        (
            "--z85",
            &[
                ("H", b"", false),
                ("Hell", b"", false),
                ("Hello", b"\x86O\xd2o", true),
                ("HelloW", b"\x86O\xd2o", false),
                ("HelloWorld", b"\x86O\xd2o\xb5Y\xf7[", true),
                ("Hel\nlo", b"\x86O\xd2o", true),
                ("Hello\n", b"\x86O\xd2o", true),
                ("%nSc0", b"\xff\xff\xff\xff", true),
                ("%nSc1", b"", false),
                ("%nSb#", b"\xff\xff\xff\xfe", true),
                ("%nT00", b"", false),
                ("%o000", b"", false),
                ("#####", b"", false),
                ("Hello#####", b"\x86O\xd2o", false),
                ("Hel~o", b"", false),
                ("Hello~", b"\x86O\xd2o", false),
                ("Hel lo", b"", false),
                ("Hel=o", b"\x86O\xe1`", true),
                ("=====", b"\xcf\xcc\x0b\x9a", true),
                ("Hel\"o", b"", false),
                ("00000", b"\0\0\0\0", true),
                ("HelloWor,d", b"\x86O\xd2o", false),
                ("Hello%nSc1Hello", b"\x86O\xd2o", false),
                ("Hello\r\n", b"\x86O\xd2o", false),
            ],
        ),
    ];
    check_rows(
        "short_unfilled_texts_decode_as_gnu_does",
        decoding_rows("-d", texts),
    );
}

/// AC-1. Promise class: normative compatibility vector (what `-i` skips).
#[test]
fn garbage_is_ignored_as_gnu_does() {
    let texts: &[Texts] = &[
        (
            "--base64",
            &[
                ("Q!Q", b"A", true),
                ("QQ!==", b"A", true),
                ("QQ=\n", b"A", false),
                ("QQ=!", b"A", false),
                ("QQ= =", b"A", true),
                ("Q Q E", b"A\x01", true),
                ("!=", b"", false),
                ("!", b"", true),
                ("QQ==\t!", b"A", true),
                ("Q=!=", b"", false),
                ("QUJD\0\u{ff}QUJD", b"ABCABC", true),
            ],
        ),
        (
            "--base32",
            &[
                ("I E", b"A", true),
                ("IE=\n", b"", false),
                ("IE=====!=", b"A", true),
                ("ie", b"", true),
                ("I!E", b"A", true),
                ("IFBEGRCF!", b"ABCDE", true),
            ],
        ),
        (
            "--base16",
            &[
                ("4g1", b"A", true),
                ("4 1 4", b"A", false),
                ("4=", b"", false),
                ("4=1", b"", false),
                ("zz", b"", true),
            ],
        ),
        (
            "--base2lsbf",
            &[
                ("2222", b"", true),
                ("0 1 0 0 0 0 0 1", b"\x82", true),
                ("0100000=", b"", false),
            ],
        ),
        (
            "--z85",
            &[
                ("H e l l o", b"\x86O\xd2o", true),
                ("Hel\"lo", b"\x86O\xd2o", true),
                ("Hel~", b"", false),
                ("%nSc,1", b"", false),
                ("H\nello", b"\x86O\xd2o", true),
            ],
        ),
        (
            "--base64url",
            &[("_/-+-_", b"\xff\xef\xbf", true), ("Q+Q", b"A", true)],
        ),
        (
            "--base32hex",
            &[("WXYZ", b"", true), ("8W4X===Y===", b"A", true)],
        ),
    ];
    // Every octet but `=`, which `-i` does not skip, and in z85 every octet but
    // NUL. Base2 has only two symbols, so its text is there four times.
    let all: &[(&str, &[u8])] = &[
        ("--base64", b"\xfb\xfd5\xdb~9\xeb\xbf=\0\x10\x83\x10Q\x87 \x92\x8b0\xd3\x8fA\x14\x93QU\x97a\x96\x9bq\xd7\x9f\x82\x18\xa3\x92Y\xa7\xa2\x9a\xab\xb2\xdb\xaf\xc3\x1c\xb3"),
        ("--base64url", b"\xfbMv\xdf\x8ez\xef\xcf@\x04 \xc4\x14a\xc8$\xa2\xcc4\xe3\xd0E$\xd4Ue\xd8g\xf6\x9bq\xd7\x9f\x82\x18\xa3\x92Y\xa7\xa2\x9a\xab\xb2\xdb\xaf\xc3\x1c\xb3"),
        ("--base32", b"\xd6\xf9\xdf|\x01\x10\xc8S\x1d\tR\xd8\xd7>\x11\x94\xe9[_\x19"),
        ("--base32hex", b"\0D2\x14\xc7BT\xb65\xcf\x84e:V\xd7\xc6u\xbew\xdf"),
        ("--base16", b"\x01#Eg\x89\xab\xcd\xef\xab\xcd\xef"),
        ("--base2msbf", b"U"),
        ("--base2lsbf", b"\xaa"),
        ("--z85", b"\xd6\xaf\xa6\xc5\xec*\xdb\xa1\xc3n\xb9\x16\t{\x98\xe9\x19?\xa2\x9c\xe8\xe0\xa9\x07w\xad\x9f\x10\x87k\x9f\xf1\x97)\xa0\xd2\xa6\xe7\xa1\xb3\xb6\xa5\xa2\xa3\xf5%c\xe2(\xf7\x9a\xab8\xb5\x9b\x8cHs\x9cmX1\x9dNg\xef\xac\xa1"),
    ];
    let mut rows = decoding_rows("-d -i", texts);
    for (encoding, octets) in all {
        let counted = if *encoding == "--z85" { 0 } else { b'=' };
        let text: Vec<u8> = (0..=255).filter(|octet| *octet != counted).collect();
        let times = if encoding.starts_with("--base2") {
            4
        } else {
            1
        };
        rows.push(of(&format!("{encoding} -d -i"), octets).with_in(text.repeat(times)));
    }
    check_rows("garbage_is_ignored_as_gnu_does", rows);
}

/// AC-2. Promise class: normative compatibility vector for GNU's text, and
/// durable invariant for the way back.
///
/// The input is all 256 octets and a zero, repeated once for each octet of a
/// group. 257 has no common factor with a group's length, so every octet is once
/// in each place.
#[test]
fn every_octet_in_every_place_comes_back() {
    let mut rows = Vec::new();
    for (encoding, group, text) in GNU_TEXTS {
        let once: Vec<u8> = (0..=255).chain([0]).collect();
        let octets = once.repeat(group);
        let places: std::collections::BTreeSet<_> = octets
            .iter()
            .zip(0..)
            .map(|(octet, at)| (at % group, octet))
            .collect();
        assert_eq!(places.len(), 256 * group);
        rows.push(of(encoding, text).with_in(&octets));
        rows.push(of(&format!("{encoding} -d"), &octets).with_in(text));
    }
    check_rows("every_octet_in_every_place_comes_back", rows);
}

/// The rows for one input that arrives an octet at a time, and cut in two at each
/// place.
fn cut(args: &str, input: &[u8], output: &[u8]) -> Vec<Row> {
    let single = input.iter().map(|octet| vec![*octet]).collect();
    let mut rows = vec![of(args, output).reads(Pieces(single))];
    rows.extend((1..input.len()).map(|at| {
        let (first, second) = input.split_at(at);
        of(args, output).reads(Pieces(vec![first.to_vec(), second.to_vec()]))
    }));
    rows
}

/// Two groups or more of octets, and GNU's text for `-w 5`.
const CODED: [(&str, &[u8], &str); 8] = [
    ("--base64", b"\x01\xfeA\n\x80\x7f\x10", "Af5BC\noB/EA\n==\n"),
    (
        "--base64url",
        b"\x01\xfeA\n\x80\x7f\x10",
        "Af5BC\noB_EA\n==\n",
    ),
    (
        "--base32",
        b"\x01\xfeA\n\x80\x7f\x10\xfe3Z\x01",
        "AH7EC\nCUAP4\nIP4M2\n2AE==\n====\n",
    ),
    (
        "--base32hex",
        b"\x01\xfeA\n\x80\x7f\x10\xfe3Z\x01",
        "07V42\n2K0FS\n8FSCQ\nQ04==\n====\n",
    ),
    ("--base16", b"\x01\xfe", "01FE\n"),
    ("--base2msbf", b"\x01\xfe", "00000\n00111\n11111\n0\n"),
    ("--base2lsbf", b"\x01\xfe", "10000\n00001\n11111\n1\n"),
    ("--z85", b"\x01\xfeA\n\x80\x7f\x10\xfe", "0SCv(\nFpwdf\n"),
];

/// AC-3. Promise class: durable invariant.
///
/// MEASURED: the text for octets that arrive one at a time, and cut at each
/// place. CLAIMED: where a read ends changes nothing. THE GAP: the theorem
/// `run_in_parts` in the tool is about the octets of each read; these rows and
/// those of the next two tests are about the reading and writing around it.
#[test]
fn where_a_read_ends_does_not_show_in_the_text() {
    let rows = CODED.iter().flat_map(|(encoding, octets, text)| {
        cut(&format!("{encoding} -w 5"), octets, text.as_bytes())
    });
    check_rows(
        "where_a_read_ends_does_not_show_in_the_text",
        rows.collect(),
    );
}

/// AC-3. As `where_a_read_ends_does_not_show_in_the_text`, for the way back.
#[test]
fn where_a_read_ends_does_not_show_in_the_octets() {
    let rows = CODED.iter().flat_map(|(encoding, octets, text)| {
        cut(&format!("{encoding} -d"), text.as_bytes(), octets)
    });
    check_rows(
        "where_a_read_ends_does_not_show_in_the_octets",
        rows.collect(),
    );
}

/// AC-3. As `where_a_read_ends_does_not_show_in_the_text`, for texts that GNU
/// calls invalid, and for one that is valid only because it ends in a newline.
#[test]
fn where_a_read_ends_does_not_show_in_a_refusal() {
    let refused: &[(&str, &str, &[u8])] = &[
        ("--base64", "TWFuTQ=T", b"ManM"),
        ("--base64", "TWFuTQ=", b"ManM"),
        ("--base64url", "TWF!uuuu", b"Ma"),
        ("--base32", "MFRA=A==", b"ab"),
        ("--base32", "MFRGGZDFME=", b"abcde"),
        ("--base16", "6162zz", b"ab"),
        ("--base2msbf", "010000010", b"A"),
        ("--base2lsbf", "0100002", b""),
        ("--z85", "HelloHel~o", b"\x86O\xd2o"),
        ("--z85", "Hello%nSc1", b"\x86O\xd2o"),
    ];
    let mut rows = cut("--base64 -d", b"TWFuTQ=\n", b"ManM");
    for (encoding, text, octets) in refused {
        let cuts = cut(&format!("{encoding} -d"), text.as_bytes(), octets);
        rows.extend(cuts.into_iter().map(|row| row.reports(&["invalid input"])));
    }
    check_rows("where_a_read_ends_does_not_show_in_a_refusal", rows);
}

/// AC-3. Promise class: durable invariant. The output of one read is there before
/// the next, and nothing is read after a bad symbol, or after a lost write once
/// the output comes to more than 4096 octets.
#[test]
fn an_endless_input_gives_output_and_can_end_the_run() {
    let mut slow = of("--base64", "YWJjZGVm\n").reads(Endless(vec![b"abcdef".to_vec()]));
    slow.early = Some(b"YWJjZGVm".to_vec());
    let bits = vec![b'x'; 512];
    let rows = vec![
        slow,
        of("--base16 -d", "ab")
            .reads(Endless(vec![b"6162z6".to_vec()]))
            .reports(&["invalid input"]),
        of("--base2msbf", "")
            .reads(Endless(vec![bits]))
            .into_full()
            .reports(&["write error: No space left on device"]),
    ];
    check_rows("an_endless_input_gives_output_and_can_end_the_run", rows);
}

/// AC-1. Promise class: normative compatibility vector. GNU finds a wrong length
/// before it writes the text of the last 30720 octets of z85 input, complete
/// groups included.
#[test]
fn a_z85_input_of_a_wrong_length_gives_what_gnu_gives() {
    // Without an LF at the end.
    let lines = vec!["0".repeat(76); 38400 / 76 + 1].join("\n");
    let text = &lines[..38400 + 38400 / 76];
    let wrong = "invalid input (length must be multiple of 4 characters)";
    let rows = vec![
        of("--z85", "").with_in("abcde").reports(&[wrong]),
        of("--z85", text).with_in(vec![0; 30725]).reports(&[wrong]),
    ];
    check_rows("a_z85_input_of_a_wrong_length_gives_what_gnu_gives", rows);
}

/// AC-1. Promise class: normative compatibility vector (what GNU says when a
/// write or a close fails).
#[test]
fn failed_writes_and_closes_match_gnu() {
    let lost = "write error: No space left on device";
    let wrong = "invalid input (length must be multiple of 4 characters)";
    let full = |args: &str, text: &str| of(args, "").with_in(text).into_full();
    let mut closing = of("--base16 a", "616263\n").reports(&["a: Input/output error"]);
    closing.closes_fail = true;
    let mut invalid = of("--base16 -d h", "").reports(&["invalid input"]);
    invalid.closes_fail = true;
    let rows = vec![
        full("--base16", "abc").reports(&[lost]),
        full("--base16", ""),
        full("--base16 -d", "616263").reports(&[lost]),
        full("--base16 -d", "6162zz").reports(&["invalid input", "write error"]),
        full("--base16 -d", "zz").reports(&["invalid input"]),
        full("--base16 -d", "61626").reports(&["invalid input", "write error"]),
        full("--z85", "abcde").reports(&[wrong]),
        full("--z85", "abcd").reports(&[lost]),
        // The bad symbol is in the second read. The output before it has 4092
        // octets, and then 4098.
        full("--base64 -d", &format!("{}!", "TWFu".repeat(1364)))
            .reports(&["invalid input", "write error"]),
        full(
            "--base64 -d",
            &format!("{}\n{}!", "TWFu".repeat(1366), "\n".repeat(4096)),
        )
        .reports(&[lost]),
        full("d --base16", "").reports(&["read error: Is a directory"]),
        closing,
        invalid,
    ];
    check_rows("failed_writes_and_closes_match_gnu", rows);
}

/// Promise class: transition sentinel for the divergences in the tool's text.
/// Each row says what GNU does. A row retires when the tool or the host gains
/// what it lacks here.
#[test]
fn each_divergence_is_as_stated() {
    let unknown =
        |args: &str, name: &str| of(args, "").misuses(&format!("unrecognized option '{name}'"));
    let denied = |name: &str| {
        of(&format!("--base16 {name}"), "").reports(&[&format!("{name}: Capability denied")])
    };
    let rows = vec![
        // GNU prints its own texts.
        unknown("--help", "--help"),
        unknown("--version", "--version"),
        unknown("--base16 --h a", "--h"),
        unknown("--vers", "--vers"),
        // GNU says that the option takes no argument.
        unknown("--help=x", "--help=x"),
        // GNU opens them.
        denied("/etc/hostname"),
        denied("d/../a"),
        denied("away"),
        // GNU gives the octet B1 and exits 0.
        of("--base32hex -d", "")
            .with_in("W4")
            .reports(&["invalid input"]),
        // GNU gives no octets.
        of("--base64url -d", "Man")
            .with_in("TWFu+")
            .reports(&["invalid input"]),
        of("--base64url -d", "ManM")
            .with_in("TWFuTQ/=")
            .reports(&["invalid input"]),
        // GNU reads a named pipe.
        of("--base16 pipe", "").reports(&["read error: Illegal seek"]),
    ];
    check_rows("each_divergence_is_as_stated", rows);
}

/// Runs the tool through `ken run`, in a folder that `fill` made, with the
/// standard streams where the shell's `redirection` puts them.
fn ken_run(args: &str, redirection: &str) -> (Option<i32>, Vec<u8>, String) {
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

/// AC-1. Promise class: normative compatibility vector. The tool as the command
/// runs it: a file, a message and the exit code.
#[test]
fn ken_run_prints_and_reports() {
    let (code, stdout, stderr) = ken_run("--base64url -d h", "");
    assert_eq!(code, Some(1));
    assert_eq!(stdout, b"\x85\xe9e");
    assert_eq!(stderr, "basenc: invalid input\n");
}

/// Promise class: transition sentinel for the stated divergences of the standard
/// streams. GNU ends by SIGPIPE when the reader has gone, and prints
/// `Bad file descriptor` for a closed stream. A row retires when `ken` leaves
/// SIGPIPE alone or the host reports a closed stream.
#[test]
fn closed_streams_end_as_stated() {
    let quiet = (Some(0), Vec::new(), String::new());
    std::thread::scope(|scope| {
        let input = scope.spawn(|| ken_run("--base16", "<&-"));
        let output = ken_run("--base16 a", ">&-");
        assert_eq!(input.join().unwrap(), quiet, "closed standard input");
        assert_eq!(output, quiet, "closed standard output");
    });
    let mut gone = of("--base16 a", "").reports(&["write error: Broken pipe"]);
    gone.stdout_is = Stdout::Gone;
    check_rows("closed_streams_end_as_stated", vec![gone]);
}

/// GNU's text for the octets in `every_octet_in_every_place_comes_back`, by
/// encoding, and the octets in a group.
const GNU_TEXTS: [(&str, usize, &str); 8] = [
    (
        "--base64",
        3,
        r##"AAECAwQFBgcICQoLDA0ODxAREhMUFRYXGBkaGxwdHh8gISIjJCUmJygpKissLS4vMDEyMzQ1Njc4
OTo7PD0+P0BBQkNERUZHSElKS0xNTk9QUVJTVFVWV1hZWltcXV5fYGFiY2RlZmdoaWprbG1ub3Bx
cnN0dXZ3eHl6e3x9fn+AgYKDhIWGh4iJiouMjY6PkJGSk5SVlpeYmZqbnJ2en6ChoqOkpaanqKmq
q6ytrq+wsbKztLW2t7i5uru8vb6/wMHCw8TFxsfIycrLzM3Oz9DR0tPU1dbX2Nna29zd3t/g4eLj
5OXm5+jp6uvs7e7v8PHy8/T19vf4+fr7/P3+/wAAAQIDBAUGBwgJCgsMDQ4PEBESExQVFhcYGRob
HB0eHyAhIiMkJSYnKCkqKywtLi8wMTIzNDU2Nzg5Ojs8PT4/QEFCQ0RFRkdISUpLTE1OT1BRUlNU
VVZXWFlaW1xdXl9gYWJjZGVmZ2hpamtsbW5vcHFyc3R1dnd4eXp7fH1+f4CBgoOEhYaHiImKi4yN
jo+QkZKTlJWWl5iZmpucnZ6foKGio6SlpqeoqaqrrK2ur7CxsrO0tba3uLm6u7y9vr/AwcLDxMXG
x8jJysvMzc7P0NHS09TV1tfY2drb3N3e3+Dh4uPk5ebn6Onq6+zt7u/w8fLz9PX29/j5+vv8/f7/
AAABAgMEBQYHCAkKCwwNDg8QERITFBUWFxgZGhscHR4fICEiIyQlJicoKSorLC0uLzAxMjM0NTY3
ODk6Ozw9Pj9AQUJDREVGR0hJSktMTU5PUFFSU1RVVldYWVpbXF1eX2BhYmNkZWZnaGlqa2xtbm9w
cXJzdHV2d3h5ent8fX5/gIGCg4SFhoeIiYqLjI2Oj5CRkpOUlZaXmJmam5ydnp+goaKjpKWmp6ip
qqusra6vsLGys7S1tre4ubq7vL2+v8DBwsPExcbHyMnKy8zNzs/Q0dLT1NXW19jZ2tvc3d7f4OHi
4+Tl5ufo6err7O3u7/Dx8vP09fb3+Pn6+/z9/v8A
"##,
    ),
    (
        "--base64url",
        3,
        r##"AAECAwQFBgcICQoLDA0ODxAREhMUFRYXGBkaGxwdHh8gISIjJCUmJygpKissLS4vMDEyMzQ1Njc4
OTo7PD0-P0BBQkNERUZHSElKS0xNTk9QUVJTVFVWV1hZWltcXV5fYGFiY2RlZmdoaWprbG1ub3Bx
cnN0dXZ3eHl6e3x9fn-AgYKDhIWGh4iJiouMjY6PkJGSk5SVlpeYmZqbnJ2en6ChoqOkpaanqKmq
q6ytrq-wsbKztLW2t7i5uru8vb6_wMHCw8TFxsfIycrLzM3Oz9DR0tPU1dbX2Nna29zd3t_g4eLj
5OXm5-jp6uvs7e7v8PHy8_T19vf4-fr7_P3-_wAAAQIDBAUGBwgJCgsMDQ4PEBESExQVFhcYGRob
HB0eHyAhIiMkJSYnKCkqKywtLi8wMTIzNDU2Nzg5Ojs8PT4_QEFCQ0RFRkdISUpLTE1OT1BRUlNU
VVZXWFlaW1xdXl9gYWJjZGVmZ2hpamtsbW5vcHFyc3R1dnd4eXp7fH1-f4CBgoOEhYaHiImKi4yN
jo-QkZKTlJWWl5iZmpucnZ6foKGio6SlpqeoqaqrrK2ur7CxsrO0tba3uLm6u7y9vr_AwcLDxMXG
x8jJysvMzc7P0NHS09TV1tfY2drb3N3e3-Dh4uPk5ebn6Onq6-zt7u_w8fLz9PX29_j5-vv8_f7_
AAABAgMEBQYHCAkKCwwNDg8QERITFBUWFxgZGhscHR4fICEiIyQlJicoKSorLC0uLzAxMjM0NTY3
ODk6Ozw9Pj9AQUJDREVGR0hJSktMTU5PUFFSU1RVVldYWVpbXF1eX2BhYmNkZWZnaGlqa2xtbm9w
cXJzdHV2d3h5ent8fX5_gIGCg4SFhoeIiYqLjI2Oj5CRkpOUlZaXmJmam5ydnp-goaKjpKWmp6ip
qqusra6vsLGys7S1tre4ubq7vL2-v8DBwsPExcbHyMnKy8zNzs_Q0dLT1NXW19jZ2tvc3d7f4OHi
4-Tl5ufo6err7O3u7_Dx8vP09fb3-Pn6-_z9_v8A
"##,
    ),
    (
        "--base32",
        5,
        r##"AAAQEAYEAUDAOCAJBIFQYDIOB4IBCEQTCQKRMFYYDENBWHA5DYPSAIJCEMSCKJRHFAUSUKZMFUXC
6MBRGIZTINJWG44DSOR3HQ6T4P2AIFBEGRCFIZDUQSKKJNGE2TSPKBIVEU2UKVLFOWCZLJNVYXK6
L5QGCYTDMRSWMZ3INFVGW3DNNZXXA4LSON2HK5TXPB4XU634PV7H7AEBQKBYJBMGQ6EITCULRSGY
5D4QSGJJHFEVS2LZRGM2TOOJ3HU7UCQ2FI5EUWTKPKFJVKV2ZLNOV6YLDMVTWS23NN5YXG5LXPF5
X274BQOCYPCMLRWHZDE4VS6MZXHM7UGR2LJ5JVOW27MNTWW33TO55X7A4HROHZHF43T6R2PK5PWO
33XP6DY7F47U6X3PP6HZ7L57Z7P674AAAAICAMCAKBQHBAEQUCYMBUHA6EARCIJRIFIWC4MBSGQ3
DQOR4HZAEERCGJBFEYTSQKJKFMWC2LRPGAYTEMZUGU3DOOBZHI5TYPJ6H5AECQSDIRCUMR2IJFFE
WTCNJZHVAUKSKNKFKVSXLBMVUW24LVPF6YDBMJRWIZLGM5UGS2TLNRWW433QOFZHG5DVOZ3XQ6L2
PN6H27T7QCAYFA4EQWDIPCEJRKFYZDMOR6IJDEUTSSKZNF4YTGNJXHE5T2P2BINCUOSKLJVHVCU2
VK5MVWXK7MFRWKZ3JNNWW64LTOV3XS635P6AYHBMHRGFY3D4RSOKZPGM3TWP2DI5FU6U2XLNPWGZ
3LN5ZXO637QODYXD4TS6NZ7I5HVOX3HN53X7B4PS6P2PL5XX7D47V6747X7P6AAAAEBAGBAFAYDQ
QCIKBMGA2DQPCAIREEYUCULBOGAZDINRYHI6D4QCCIRDEQSSMJZIFEVCWLBNFYXTAMJSGM2DKNRX
HA4TUOZ4HU7D6QCBIJBUIRKGI5EESSSLJRGU4T2QKFJFGVCVKZLVQWK2LNOF2XS7MBQWEY3EMVTG
O2DJNJVWY3LON5YHC4TTOR2XM53YPF5HW7D5PZ7YBAMCQOCILBUHRCEYVC4MRWHI7EERSKJZJFMW
S6MJTGU3TSOZ5H5AUGRKHJFFU2T2RKNKVOWK3LVPWCY3FM5UWW3LPOFZXK53ZPN6X7AMDQWDYTC4
NR6IZHFMXTGNZ3H5BUOS2PKNLVWX3DM5VW643XPN7YHB4LR6JZPG47UOT2XL5TW6537Q6HZPH5HV
6337R6P27P6P37X7AAAACAQDAQCQMBYIBEFAWDANBYHRAEISCMKBKFQXDAMRUGY4DUPB6IBBEIRS
IJJGE4UCSKRLFQWS4LZQGEZDGNBVGY3TQOJ2HM6D2PR7IBAUEQ2EIVDEOSCJJJFUYTKOJ5IFCUST
KRKVMV2YLFNFWXC5LZPWAYLCMNSGKZTHNBUWU23MNVXG64DROJZXI5LWO54HS6T3PR6X474AQGBI
HBEFQ2DYRCMKROGI3DUPSCIZFE4USWLJPGEZTKNZZHM6T6QKDIVDUSS2NJ5IVGVKXLFNV2X3BMNS
WO2LLNVXXC43VO54XW7L7QGBYLB4JROGY7EMTSWLZTG45T6Q2HJNHVGV23L5RWO23PON3XW74DQ6
FY7E4XTOP2HJ5LV6Z3PO57YPD4XT6T27N57Y7H5PX7H5737QAAABAIBQIBIGA4EASCQLBQGQ4DYQ
CEJBGFAVCYLRQGI2DMOB2HQ7EAQSEIZEEUTCOKBJFIVSYLJOF4YDCMRTGQ2TMNZYHE5DWPB5HY7U
AQKCINCEKRSHJBEUUS2MJVHE6UCRKJJVIVKWK5MFSWS3LROV4X3AMFRGGZDFMZTWQ2LKNNWG23TP
OBYXE43UOV3HO6DZPJ5XY7L6P6AIDAUDQSCYNB4IRGFIXDENR2HZBEMSSOKJLFUXTCMZVG44TWPJ
7IFBUKR2JJNGU6UKTKVLVSW25L5QWGZLHNFVW233RON2XO6L3PV7YDA4FQ6EYXDMPSGJZLF4ZTOO
Z7INDUWT2TK5NV6Y3HNNXXG533P6BYPC4PSOLZXH5DU6V27M5XXO74HR6LZ7J5PW674PT6X37T67
57YA
"##,
    ),
    (
        "--base32hex",
        5,
        r##"000G40O40K30E209185GO38E1S8124GJ2GAHC5OO34D1M70T3OFI08924CI2A9H750KIKAPC5KN2
UC1H68PJ8D9M6SS3IEHR7GUJSFQ085146H258P3KGIAA9D64QJIFA18L4KQKALB5EM2PB9DLONAU
BTG62OJ3CHIMCPR8D5L6MR3DDPNN0SBIEDQ7ATJNF1SNKURSFLV7V041GA1O91C6GU48J2KBHI6O
T3SGI699754LIQBPH6CQJEE9R7KVK2GQ58T4KMJAFA59LALQPBDELUOB3CLJMIQRDDTON6TBNF5T
NQVS1GE2OF2CBHM7P34SLIUCPN7CVK6HQB9T9LEMQVCDJMMRRJETTNV0S7HE7P75SRJUHQFATFME
RRNFU3OV5SVKUNRFFU7PVBTVPVFUVS0000820C20A1G7104GK2OC1K70U40H289H858M2SC1I6GR
3GEHS7P044H269154OJIGA9A5CM2QBHF60OJ4CPK6KR3EE1P78TJOF9U7T042GI38H2KCHQ89554
MJ2D9P7L0KAIADA5ALINB1CLKMQSBLF5UO31C9HM8PB6CTK6IQJBDHMMSRRGE5P76T3LEPRNGUBQ
FDU7QVJVG20O50S4GM38F249HA5OP3CEHU8934KJIIAPD5SOJ6D9N74TJQFQ18D2KEIAB9L7L2KQ
LATCLMNAVC5HMAPR9DDMMUSBJELRNIURTFU0O71C7H65OR3SHIEAPF6CRJMFQ38T5KUKQNBDFM6P
RBDTPNEURVGE3ON3SJIUDPV8T7LENR7DTRNV1SFIUFQFBTNNV3SVLUVSVNVFU000041061050O3G
G28A1C60Q3GF208H44OK2KB1E60P38DHO78U3SG228H34GIIC9P854L2MB1D5ONJ0C9I6CQ3ADHN
70SJKEPS7KV3UG21891K8HA68T44IIIB9H6KSJQGA5956L2LAPBLGMAQBDE5QNIVC1GM4OR4CLJ6
EQ39D9LMORBEDTO72SJJEHQNCTROF5T7MV3TFPVO10C2GE28B1K7H24OL2SCHM78V44HIA9P95CM
IUC9J6KRJIEPT7T0K6HA7955KQJQHADALEMARBLFM2OR5CTKMMRBFE5PNATRPFDUNV0C3GM3OJ2S
DHU8P75CNJ6DPR7T1KEIQFADBLMNR3CTLMUSRNFDVO71SBHU9PF6SVKEJQNBTJMUTRVGU7PF7T7L
URRVHUFQVFUFRVNV000020G30G2GC1O81450M30D1O7H048I2CA1A5GN30CHK6OS3KF1U81148HI
89964SK2IAHB5GMISBPG64P36D1L6ORJGE9Q7CU3QFHV810K4GQ48L34EI29995KOJAE9T852KIJ
AHALCLQOB5D5MN2TBPFM0OB2CDI6APJ7D1KMKQRCDLN6US3HE9PN8TBMETS7IUJRFHUNSVS0G618
7145GQ3OH2CAHE68R3KFI28P54SKIMB9F64PJADPP7CUJUGA38L3KIIQD9T8L6LANB5DLQNR1CDI
MEQBBDLNN2SRLETSNMVBVG61OB1S9HE6OV4CJIMBPJ6STJUGQ79D7L6LQRBTHMEQRFEDRNMVS3GU
5OV4SNJEFQ79TBLUPRFETVOF3SNJUJQVDTVOV7TFNV7TVRVG0001081G81860S40I2GB1G6GS3OG
2491650L2OBHG68Q3CE1Q7GV40GI48P44KJ2EA1958LIOB9E5SO32CHJ6GQJCDPO74T3MF1T7OVK
0GA28D24AHI7914KKIQC9L74UK2HA99L8LAMATC5IMIRBHELSNR0C5H66P35CPJMGQBADDM6QRJF
E1ON4SRKELR7EU3PF9TNOVBUFU0830K3GI2OD1S8H658N34DHQ7P14CIIEA9B5KNJ2CPL6SSJMF9
V851KAHQ99D6KUKAJALBLIMQTBTGM6PB7D5LMQRRHEDQNEUBRFLVO30S5GU4ON3CFI69PB5SPJEE
PV8D3KMJQJATDLUOR7DDNN6TRRFU1OF2SFIEBPN7T3KULQVCTNNEVS7HUBPV9TFMUVSFJUNRVJUV
TVO0
"##,
    ),
    (
        "--base16",
        1,
        r##"000102030405060708090A0B0C0D0E0F101112131415161718191A1B1C1D1E1F202122232425
262728292A2B2C2D2E2F303132333435363738393A3B3C3D3E3F404142434445464748494A4B
4C4D4E4F505152535455565758595A5B5C5D5E5F606162636465666768696A6B6C6D6E6F7071
72737475767778797A7B7C7D7E7F808182838485868788898A8B8C8D8E8F9091929394959697
98999A9B9C9D9E9FA0A1A2A3A4A5A6A7A8A9AAABACADAEAFB0B1B2B3B4B5B6B7B8B9BABBBCBD
BEBFC0C1C2C3C4C5C6C7C8C9CACBCCCDCECFD0D1D2D3D4D5D6D7D8D9DADBDCDDDEDFE0E1E2E3
E4E5E6E7E8E9EAEBECEDEEEFF0F1F2F3F4F5F6F7F8F9FAFBFCFDFEFF00
"##,
    ),
    (
        "--base2msbf",
        1,
        r##"0000000000000001000000100000001100000100000001010000011000000111000010000000
1001000010100000101100001100000011010000111000001111000100000001000100010010
0001001100010100000101010001011000010111000110000001100100011010000110110001
1100000111010001111000011111001000000010000100100010001000110010010000100101
0010011000100111001010000010100100101010001010110010110000101101001011100010
1111001100000011000100110010001100110011010000110101001101100011011100111000
0011100100111010001110110011110000111101001111100011111101000000010000010100
0010010000110100010001000101010001100100011101001000010010010100101001001011
0100110001001101010011100100111101010000010100010101001001010011010101000101
0101010101100101011101011000010110010101101001011011010111000101110101011110
0101111101100000011000010110001001100011011001000110010101100110011001110110
1000011010010110101001101011011011000110110101101110011011110111000001110001
0111001001110011011101000111010101110110011101110111100001111001011110100111
1011011111000111110101111110011111111000000010000001100000101000001110000100
1000010110000110100001111000100010001001100010101000101110001100100011011000
1110100011111001000010010001100100101001001110010100100101011001011010010111
1001100010011001100110101001101110011100100111011001111010011111101000001010
0001101000101010001110100100101001011010011010100111101010001010100110101010
1010101110101100101011011010111010101111101100001011000110110010101100111011
0100101101011011011010110111101110001011100110111010101110111011110010111101
1011111010111111110000001100000111000010110000111100010011000101110001101100
0111110010001100100111001010110010111100110011001101110011101100111111010000
1101000111010010110100111101010011010101110101101101011111011000110110011101
1010110110111101110011011101110111101101111111100000111000011110001011100011
1110010011100101111001101110011111101000111010011110101011101011111011001110
1101111011101110111111110000111100011111001011110011111101001111010111110110
1111011111111000111110011111101011111011111111001111110111111110111111110000
0000
"##,
    ),
    (
        "--base2lsbf",
        1,
        r##"0000000010000000010000001100000000100000101000000110000011100000000100001001
0000010100001101000000110000101100000111000011110000000010001000100001001000
1100100000101000101010000110100011101000000110001001100001011000110110000011
1000101110000111100011111000000001001000010001000100110001000010010010100100
0110010011100100000101001001010001010100110101000011010010110100011101001111
0100000011001000110001001100110011000010110010101100011011001110110000011100
1001110001011100110111000011110010111100011111001111110000000010100000100100
0010110000100010001010100010011000101110001000010010100100100101001011010010
0011001010110010011100101111001000001010100010100100101011001010001010101010
1010011010101110101000011010100110100101101011011010001110101011101001111010
1111101000000110100001100100011011000110001001101010011001100110111001100001
0110100101100101011011010110001101101011011001110110111101100000111010001110
0100111011001110001011101010111001101110111011100001111010011110010111101101
1110001111101011111001111110111111100000000110000001010000011100000100100001
1010000101100001111000010001000110010001010100011101000100110001101100010111
0001111100010000100110001001010010011100100100101001101010010110100111101001
0001100110011001010110011101100100111001101110010111100111111001000001011000
0101010001011100010100100101101001010110010111100101000101011001010101010101
1101010100110101101101010111010111110101000011011000110101001101110011010010
1101101011010110110111101101000111011001110101011101110111010011110110111101
0111110111111101000000111000001101000011110000110010001110100011011000111110
0011000100111001001101010011110100110011001110110011011100111111001100001011
1000101101001011110010110010101110101011011010111110101100011011100110110101
1011110110110011101110111011011110111111101100000111100001110100011111000111
0010011110100111011001111110011100010111100101110101011111010111001101111011
0111011101111111011100001111100011110100111111001111001011111010111101101111
1110111100011111100111110101111111011111001111111011111101111111111111110000
0000
"##,
    ),
    (
        "--z85",
        4,
        r##"009c61o!#m2NH?C3>iWS5d]J*6CRx17-skh9337xar.{NbQB=+c[cR@eg&FcfFLssg=mfIi5%2Yj
uU>)kTv.7l}6Nnnj=ADoIFnTp/ga?r8($2sxO*itWpVyu$0IOwmYv=xLzi%y&a6dAb/]tBAI+JCZ
jQZE0{D[FpSr8GOteoH(41EJe-<UKDCY&L:dM3N3<zjOsMmzPRn9PQ[%@^ShV!$TGwUeU^7HuW6^
uKXvGh.YUh4]Z})[9-kP:p:JqPF+*1CV^9Zp<!yAd4/Xb0k*$*&A&nJXQ<MkK!>&}x#)cTlf[Bu8
v].4}L}1:^-@qDS{000330%w=i2m7Ry3K^EO4?Gr=6bhe%7z[2d8YP>ta0qZJbp1MZcNZz[d>An8
febaogC*%Eh-J/Uj3kU&kr}I3lQTvjm[uizoh55PpF:[^q=D:$s6eQetu>DuuTNqKv}od.xj#0]y
IW<9z/xYpB98LFCx!yVDWHl<E$i94Gm[@kHLQ!AI&rTQKc2G!LA.t#MZBhfO1c4vPp?)LQOK--R(
lO{Te@CaUDUpqV:vcGX45#WYs+?>ZREX5.]fKl:h(xB+GOkR=^p7/!6#}0/vX^g*UySw?@9FM<k/
s:>JIf}(*j3b[9](r]yR.H{XsNX}#3A(@@r310S@Me1{Uzu3jvmK4I69.5!+@]78E/98xfUp9V(H
Fa%OuVcmph<dL054e?X[kgby:AhA9PQiY/C!k0Ip#lpjdfmN{0vn>R&LpesX-qD3K{r--yat3Clq
usd8GvQ&}Ww[L^>yhmT5zF%GlA=VtBC6wgRDv73/ET=)0F}F-gHkgOwII)BMJ/Po:L9qb}My0#bN
WY?rO$zWHQnaJXRL*w(S&Jk6Uck7mVA{{CWZS=SY1tR*Zq4F1.O:sh-(Dfx+fe2N=D<>+^:MZ@/4
nNc*s$As?RWnI&]xaY>i7%)(G^*7)^GVn]7hID{v[vT}UQi?@@h@#0rJua1Qkhq2)}4G4gS)W5Ft
->6=4P585:Cl9uDpBaTecRb{<#/djM&0eInXgf!$Kwh8WxMixxk:jW87}k%^}bmmG^rnLhSHo?[F
XqbQs(rArg6sZ23mu0Z(CvpA.SwObN*x>?B1zeKohADlbxB-}$ND3T*+EsuV@FR5JcG[+wsIhEjI
JGf6YK=>])M6N=7NvoRnOT#EDP}XrTRkye?SJ922T/!>iV9HZyWyiMOXW]z=Y$Rm%.nsad-M2%t:
&./J=cBUZ^BcH[!Z&v8*1Lio?qm5E&O@[U<(U:&(fvQ3)E6Dj[:=qz{4FdP}tg0^@R(/%
"##,
    ),
];
