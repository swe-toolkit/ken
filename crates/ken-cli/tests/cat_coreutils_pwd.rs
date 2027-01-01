//! APP-COREUTILS-PWD: `examples/pwd/pwd.ken.md`, checked and run.
//!
//! The expected output, messages and exit codes are what GNU coreutils 9.7 `pwd`
//! gave for the same arguments, environment, directory and standard output,
//! recorded as constants with the test's own folder written as `/d`. No test runs
//! a `pwd` program. The tests named `*_as_stated` pin the tool's own answers and
//! say what GNU does.
//!
//! A `ken run` of this tool spends most of its time checking it. So a row test
//! checks the tool once, forks, and runs the checked program in one child for
//! each row, on the real host, with the library function behind `ken run`. That
//! function takes the environment and the path of the working directory as
//! values. That the command passes on the directory it is started in is seen only
//! through `ken run`.
#![cfg(target_os = "linux")]

#[path = "support/exact_environment.rs"]
mod exact_environment;

use std::ffi::{CString, OsStr};
use std::fs::File;
use std::io::Write;
use std::os::fd::{AsRawFd, OwnedFd};
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use ken_elaborator::modules::{discover_source_path, SourcePathKind};
use ken_elaborator::{ElabEnv, ElabResult};

// One run of `ken run`, checking included. The watchdog leaves room for a shared
// CI runner.
const RUN: Duration = Duration::from_secs(240);

// One row in a forked child, without the checking.
const ROW: Duration = Duration::from_secs(60);

// The stack `ken run` gives its elaboration and evaluation thread
// (`CLI_ELABORATION_STACK_BYTES` in ken-cli's main.rs). Stated so that these
// rows run on what the command runs on, not on the harness's default.
const STACK: usize = 256 * 1024 * 1024;

fn tool() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/pwd/pwd.ken.md")
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Stdout {
    Kept,
    /// `/dev/full`, which refuses every write.
    Full,
    /// `/dev/null`, open for reading only.
    ReadOnly,
    /// A pipe that nobody reads.
    Gone,
}

impl Stdout {
    fn open(self, kept: &Path) -> File {
        match self {
            Stdout::Kept => File::create(kept).unwrap(),
            Stdout::Full => File::options().write(true).open("/dev/full").unwrap(),
            Stdout::ReadOnly => File::open("/dev/null").unwrap(),
            // The reader is dropped here.
            Stdout::Gone => File::from(OwnedFd::from(std::io::pipe().unwrap().1)),
        }
    }
}

/// The arguments, the exit code, and what goes to stdout and stderr.
type Case<'a> = (&'a [&'a [u8]], i32, &'a [u8], &'a [u8]);

/// One entry of the environment: its name and its value.
type Entry<'a> = (&'a [u8], &'a [u8]);

/// The environment and the path of the working directory.
type Place<'a> = (&'a [Entry<'a>], &'a [u8]);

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
/// streams it replaces.
fn run_row(
    program: Program,
    args: &[&[u8]],
    (environment, directory): Place,
    streams: [File; 3],
) -> Result<i32, String> {
    let (env, results) = program;
    for (file, stream) in streams.iter().zip(0..) {
        // SAFETY: both descriptors are open, and this process is a forked
        // child whose standard streams nothing else uses.
        if unsafe { libc::dup2(file.as_raw_fd(), stream) } != stream {
            return Err(std::io::Error::last_os_error().to_string());
        }
    }
    drop(streams);
    std::env::set_current_dir(OsStr::from_bytes(directory)).map_err(|error| error.to_string())?;
    let args: Vec<Vec<u8>> = args.iter().map(|arg| arg.to_vec()).collect();
    let environment: Vec<(Vec<u8>, Vec<u8>)> = environment
        .iter()
        .map(|(name, value)| (name.to_vec(), value.to_vec()))
        .collect();
    let seen = ken_cli::run_elaborated_program_effect_observation(
        env,
        results,
        &args,
        &environment,
        directory,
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

/// The rows of one place and one kind of standard output.
struct Table<'a>(Place<'a>, Stdout, &'a [Case<'a>]);

/// Checks the tool once, runs every row in its own child process, and fails
/// with all the rows that differ.
fn check_rows(name: &'static str, tables: &[Table]) {
    let failures = std::thread::scope(|scope| {
        std::thread::Builder::new()
            .stack_size(STACK)
            .spawn_scoped(scope, || differing_rows(name, tables))
            .unwrap()
            .join()
            .expect("the row runner finished")
    });
    assert!(failures.is_empty(), "\n{}", failures.join("\n"));
}

fn differing_rows(name: &str, tables: &[Table]) -> Vec<String> {
    let started = Instant::now();
    let program = checked_tool();
    eprintln!("{name}: checked: {:?}", started.elapsed());
    let mut failures = Vec::new();
    let mut rows = 0;
    for Table(place, stdout_is, cases) in tables {
        for case in *cases {
            rows += 1;
            let dir = tempfile::tempdir_in("/tmp").unwrap();
            let at = |name: &str| dir.path().join(name);
            let streams = [
                File::open("/dev/null").unwrap(),
                stdout_is.open(&at("stdout")),
                File::create(at("stderr")).unwrap(),
            ];
            // The child writes through its copy of this process's standard
            // streams. Holding both locks across the fork, with nothing
            // buffered, means that no other thread holds one in the child,
            // which has only this thread and may take them again.
            let mut stdout = std::io::stdout().lock();
            let stderr = std::io::stderr().lock();
            stdout.flush().unwrap();
            // SAFETY: the child runs only the interpreter, which starts no
            // thread and takes no lock of the harness's but the two held here.
            // It leaves through `_exit`, so it never returns into the harness.
            // glibc keeps the allocator usable in a forked child.
            let child = unsafe { libc::fork() };
            assert!(child >= 0, "fork: {}", std::io::Error::last_os_error());
            if child == 0 {
                let ran = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    run_row(program, case.0, *place, streams)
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
            let ended = wait_for(child);
            let read = |name: &str| std::fs::read(at(name)).unwrap_or_default();
            let code = String::from_utf8(read("code")).unwrap().parse().ok();
            if let Some(why) = difference(case, code, &read("stdout"), &read("stderr")) {
                let error = String::from_utf8_lossy(&read("error")).into_owned();
                let pwd = place.0.iter().find(|entry| entry.0 == b"PWD");
                let pwd = pwd.map(|entry| entry.1.escape_ascii().to_string());
                failures.push(format!("PWD {pwd:?} {stdout_is:?} {ended:?} {error} {why}"));
            }
        }
    }
    eprintln!("{name}: {rows} rows: {:?}", started.elapsed());
    failures
}

/// How a run differs from what `case` expects, if it does.
fn difference(case: &Case, code: Option<i32>, stdout: &[u8], stderr: &[u8]) -> Option<String> {
    let (args, expected, output, message) = case;
    let show = |code: Option<i32>, stdout: &[u8], stderr: &[u8]| {
        let (stdout, stderr) = (stdout.escape_ascii(), stderr.escape_ascii());
        format!("exit {code:?}, stdout \"{stdout}\", stderr \"{stderr}\"")
    };
    let seen = show(code, stdout, stderr);
    let wanted = show(Some(*expected), output, message);
    let args: Vec<_> = args
        .iter()
        .map(|arg| arg.escape_ascii().to_string())
        .collect();
    (seen != wanted).then(|| format!("{args:?}\n  gave     {seen}\n  expected {wanted}"))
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

/// Runs the tool through `ken run` in `directory`, with exactly `environment`.
/// The child calls `last` in that directory, just before it becomes `ken`.
fn check_command(
    directory: &Path,
    environment: &[&[u8]],
    last: impl FnMut() -> std::io::Result<()> + Send + Sync + 'static,
    case: &Case,
) {
    let kept = tempfile::tempdir_in("/tmp").unwrap();
    let (out, err) = (kept.path().join("stdout"), kept.path().join("stderr"));
    let mut command = Command::new(env!("CARGO_BIN_EXE_ken"));
    command
        .arg("run")
        .arg(tool().canonicalize().unwrap())
        .arg("--")
        .args(case.0.iter().map(|arg| OsStr::from_bytes(arg)))
        .current_dir(directory)
        .stdin(Stdio::null())
        .stdout(File::create(&out).unwrap())
        .stderr(File::create(&err).unwrap());
    // SAFETY: every caller's `last` makes at most one system call.
    unsafe { command.pre_exec(last) };
    exact_environment::set_exact_environment(&mut command, environment);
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
    let read = |path: &Path| std::fs::read(path).unwrap_or_default();
    let why = difference(case, status.code(), &read(&out), &read(&err));
    assert!(why.is_none(), "{}", why.unwrap_or_default());
}

fn nothing() -> std::io::Result<()> {
    Ok(())
}

fn checked(returned: libc::c_int) -> std::io::Result<()> {
    match returned {
        0 => Ok(()),
        _ => Err(std::io::Error::last_os_error()),
    }
}

/// `before`, the path of `inside`, and `after`.
fn around(before: &[u8], inside: &Path, after: &[u8]) -> Vec<u8> {
    [before, inside.as_os_str().as_bytes(), after].concat()
}

const WARNING: &[u8] = b"pwd: ignoring non-option arguments\n";

/// The folder that the rows write as `/d`.
struct Folder {
    _made: tempfile::TempDir,
    path: Vec<u8>,
}

impl Folder {
    fn new() -> Folder {
        let made = tempfile::tempdir_in("/tmp").unwrap();
        let root = made.path().canonicalize().unwrap();
        for name in ["real/sub", "real/.x", "real/..x/...", "\u{e9}\n s"] {
            std::fs::create_dir_all(root.join(name)).unwrap();
        }
        std::os::unix::fs::symlink("real", root.join("link")).unwrap();
        Folder {
            path: root.into_os_string().into_vec(),
            _made: made,
        }
    }

    /// `text` with this folder for each `/d` that is a name of its own.
    fn at(&self, text: &[u8]) -> Vec<u8> {
        let mut octets = Vec::new();
        let mut rest = text;
        while let Some(first) = rest.first() {
            let named = rest.strip_prefix(b"/d");
            match named.filter(|more| matches!(more.first(), None | Some(b'/' | b'\n'))) {
                Some(more) => {
                    octets.extend(&self.path);
                    rest = more;
                }
                None => {
                    octets.push(*first);
                    rest = &rest[1..];
                }
            }
        }
        octets
    }
}

/// The lines GNU writes for an option it does not know.
macro_rules! misuse {
    ($why:literal) => {
        concat!("pwd: ", $why, "\nTry 'pwd --help' for more information.\n").as_bytes()
    };
}

/// AC-1. Promise class: normative compatibility vector. `PWD` has two slashes
/// at its end, so an answer shows which of the two paths was printed.
#[test]
fn options_are_read_as_by_gnu() {
    let folder = Folder::new();
    let real = folder.at(b"/d/real");
    let (physical, logical) = (&folder.at(b"/d/real\n")[..], &folder.at(b"/d/real//\n")[..]);
    let x = misuse!("invalid option -- 'x'");
    let foo = misuse!("unrecognized option '--foo'");
    let cases: &[Case] = &[
        (&[], 0, physical, b""),
        (&[b"-P"], 0, physical, b""),
        (&[b"-L"], 0, logical, b""),
        (&[b"-L", b"-P"], 0, physical, b""),
        (&[b"-P", b"-L"], 0, logical, b""),
        (&[b"-LP"], 0, physical, b""),
        (&[b"-PL"], 0, logical, b""),
        (&[b"-LPL", b"-LLP", b"-PPL"], 0, logical, b""),
        (&[b"--"], 0, physical, b""),
        (&[b"-L", b"--"], 0, logical, b""),
        (&[b"--", b"-L"], 0, physical, WARNING),
        (&[b"--", b"--"], 0, physical, WARNING),
        (&[b"--", b"-x"], 0, physical, WARNING),
        (&[b"x"], 0, physical, WARNING),
        (&[b"x", b"y"], 0, physical, WARNING),
        (&[b""], 0, physical, WARNING),
        (&[b"-"], 0, physical, WARNING),
        (&[b"-L", b"-"], 0, logical, WARNING),
        (&[b"-L", b"x"], 0, logical, WARNING),
        (&[b"x", b"-L"], 0, logical, WARNING),
        (&[b"-L", b"x", b"-P"], 0, physical, WARNING),
        (&[b"x", b"--", b"-L"], 0, physical, WARNING),
        (&[b"-x"], 1, b"", x),
        (&[b"-Lx"], 1, b"", x),
        (&[b"-xy"], 1, b"", x),
        (&[b"-L-"], 1, b"", misuse!("invalid option -- '-'")),
        (
            &[b"-\xff"],
            1,
            b"",
            b"pwd: invalid option -- '\xff'\nTry 'pwd --help' for more information.\n",
        ),
        (&[b"x", b"-x"], 1, b"", x),
        (&[b"-x", b"--foo"], 1, b"", x),
        (&[b"--foo", b"-x"], 1, b"", foo),
        (&[b"x", b"--foo"], 1, b"", foo),
        (
            &[b"--foo=3"],
            1,
            b"",
            misuse!("unrecognized option '--foo=3'"),
        ),
        (&[b"---"], 1, b"", misuse!("unrecognized option '---'")),
        (&[b"--logical"], 0, logical, b""),
        (&[b"-L", b"--physical"], 0, physical, b""),
        (&[b"x", b"--l", b"--p"], 0, physical, WARNING),
        (&[b"--p"], 0, physical, b""),
        (
            &[b"--logical=3"],
            1,
            b"",
            misuse!("option '--logical' doesn't allow an argument"),
        ),
        (
            &[b"--="],
            1,
            b"",
            misuse!(
                "option '--=' is ambiguous; possibilities: '--logical' '--physical' '--help' '--version'"
            ),
        ),
    ];
    // `-L` is the default then, and the first ARG ends the options.
    let posix: &[Case] = &[
        (&[], 0, logical, b""),
        (&[b"-P"], 0, physical, b""),
        (&[b"-L"], 0, logical, b""),
        (&[b"-P", b"-L"], 0, logical, b""),
        (&[b"-L", b"-P"], 0, physical, b""),
        (&[b"x", b"-P"], 0, logical, WARNING),
        (&[b"-P", b"x", b"-L"], 0, physical, WARNING),
        (&[b"x", b"-x"], 0, logical, WARNING),
        (&[b"", b"-P"], 0, logical, WARNING),
        (&[b"-", b"-P"], 0, logical, WARNING),
        (&[b"--", b"-P"], 0, logical, WARNING),
        (&[b"-x"], 1, b"", x),
    ];
    let of_real = folder.at(b"/d/real//");
    let pwd: Entry = (b"PWD", &of_real);
    check_rows(
        "options_are_read_as_by_gnu",
        &[
            Table((&[pwd], &real), Stdout::Kept, cases),
            Table(
                (&[(b"POSIXLY_CORRECT", b""), pwd], &real),
                Stdout::Kept,
                posix,
            ),
        ],
    );
}

/// The longest path that Linux takes.
const LONGEST: usize = 4095;

/// AC-1. Promise class: normative compatibility vector. Each row is `-L` with
/// one value of `PWD`, and `None` is no `PWD`. GNU prints `PWD` if it leads to the
/// directory and has no component `.` or `..`, and otherwise the directory.
#[test]
fn pwd_is_printed_or_passed_over_as_by_gnu() {
    let folder = Folder::new();
    let at = |text: &[u8]| folder.at(text);
    let (real, link) = (&at(b"/d/real")[..], &at(b"/d/link")[..]);
    let slashes_and = |count: usize, path: &[u8]| [&vec![b'/'; count - path.len()], path].concat();
    let and_slashes = |path: &[u8], count: usize| [path, &vec![b'/'; count - path.len()]].concat();
    let too_long = [
        slashes_and(LONGEST + 1, real),
        and_slashes(real, LONGEST + 1),
        and_slashes(link, LONGEST + 1),
    ];
    let longest = [
        slashes_and(LONGEST, real),
        and_slashes(real, LONGEST),
        and_slashes(link, LONGEST),
    ];
    // The directory, and the values of `PWD` for which GNU prints the directory.
    let unusable: [&[u8]; 16] = [
        b"",
        b"real",
        b"./real",
        b"real/",
        b" /d/real",
        b"/d/real/.",
        b"/d/real/./",
        b"/d/./real",
        b"/./d/real",
        b"/d/link/.",
        b"/d/link/../link",
        b"/d/real/.x/..",
        b"/d/real/.x/../",
        b"/d/real/..",
        b"/..",
        b"/.",
    ];
    let elsewhere: [&[u8]; 14] = [
        b"/",
        b"/d",
        b"/d/rea",
        b"/d/realx",
        b"/d/real\n",
        b"/d/real/sub",
        b"/d/link/sub",
        b"/d/.real",
        b"/d/..real",
        b"/d/...",
        b"/dreal",
        b"/D/real",
        b"/dev/null",
        b"/proc/self/none",
    ];
    let mut passed_over: Vec<(Vec<u8>, Option<Vec<u8>>)> = vec![(real.into(), None)];
    let values = unusable.iter().chain(&elsewhere).map(|value| at(value));
    passed_over.extend(values.chain(too_long).map(|pwd| (real.into(), Some(pwd))));
    let at_root: [&[u8]; 4] = [b"/.", b"/..", b"/tmp/..", b"/tmp"];
    passed_over.push((b"/".to_vec(), None));
    passed_over.extend(at_root.map(|pwd| (b"/".to_vec(), Some(pwd.to_vec()))));
    // The directory, and the values of `PWD` that GNU prints as they stand.
    let as_it_stands: [(&[u8], &[u8]); 21] = [
        (b"/d/real", b"/d/real"),
        (b"/d/real", b"/d/real/"),
        (b"/d/real", b"/d/real//"),
        (b"/d/real", b"/d//real"),
        (b"/d/real", b"//d/real"),
        (b"/d/real", b"///d//real///"),
        (b"/d/real", b"/d/link"),
        (b"/d/real", b"/d/link/"),
        (b"/d/real", b"//d//link//"),
        (b"/d/real", b"/proc/self/cwd"),
        (b"/d/real/sub", b"/d/link/sub"),
        (b"/d/real/.x", b"/d/real/.x"),
        (b"/d/real/.x", b"/d/real/.x/"),
        (b"/d/real/..x", b"/d/real/..x"),
        (b"/d/real/..x", b"/d/real/..x/"),
        (b"/d/real/..x/...", b"/d/real/..x/.../"),
        (b"/d/\xc3\xa9\n s", b"/d/\xc3\xa9\n s/"),
        (b"/", b"/"),
        (b"/", b"//"),
        (b"/", b"///"),
        (b"/", b"/proc/self/root"),
    ];
    let mut printed: Vec<(Vec<u8>, Vec<u8>)> = Vec::new();
    printed.extend(as_it_stands.map(|(directory, pwd)| (at(directory), at(pwd))));
    printed.extend(longest.map(|pwd| (real.into(), pwd)));
    let rows = passed_over
        .iter()
        .map(|(directory, pwd)| (&directory[..], pwd.as_deref(), &directory[..]))
        .chain(
            printed
                .iter()
                .map(|(directory, pwd)| (&directory[..], Some(&pwd[..]), &pwd[..])),
        );
    check_logical(
        "pwd_is_printed_or_passed_over_as_by_gnu",
        rows.map(|(directory, pwd, path)| (directory, pwd, 0, [path, b"\n"].concat(), &b""[..])),
    );
}

const LOGICAL: &[&[u8]] = &[b"-L"];

/// `-L` in a directory with one value of `PWD`: the exit code, stdout, stderr.
type Logical<'a> = (&'a [u8], Option<&'a [u8]>, i32, Vec<u8>, &'a [u8]);

fn check_logical<'a>(name: &'static str, rows: impl Iterator<Item = Logical<'a>>) {
    let rows: Vec<Logical> = rows.collect();
    let entries: Vec<Vec<Entry>> = rows
        .iter()
        .map(|row| row.1.iter().map(|pwd| (&b"PWD"[..], *pwd)).collect())
        .collect();
    let cases: Vec<[Case; 1]> = rows
        .iter()
        .map(|row| [(LOGICAL, row.2, &row.3[..], row.4)])
        .collect();
    let tables: Vec<Table> = rows
        .iter()
        .zip(&entries)
        .zip(&cases)
        .map(|((row, entries), cases)| Table((&entries[..], row.0), Stdout::Kept, &cases[..]))
        .collect();
    check_rows(name, &tables);
}

/// AC-1. Promise class: normative compatibility vector.
#[test]
fn a_failed_write_is_reported_as_by_gnu() {
    let full = b"pwd: write error: No space left on device\n";
    let to_full: &[Case] = &[
        (&[], 1, b"", full),
        (&[b"x"], 1, b"", &[WARNING, full].concat()),
        (&[b"-L"], 1, b"", full),
        (&[b"-x"], 1, b"", misuse!("invalid option -- 'x'")),
    ];
    let folder = Folder::new();
    let (real, link) = (folder.at(b"/d/real"), folder.at(b"/d/link"));
    let pwd: &[Entry] = &[(b"PWD", &link)];
    check_rows(
        "a_failed_write_is_reported_as_by_gnu",
        &[Table((pwd, &real), Stdout::Full, to_full)],
    );
}

/// Promise class: normative compatibility vector; the tool's own answers, each a
/// stated divergence. GNU has texts of its own for its help and version. It ends by
/// SIGPIPE where the reader has gone. It reports `Bad file descriptor`, with exit 1,
/// where stdout is only for reading.
#[test]
fn each_other_divergence_is_as_stated() {
    let folder = Folder::new();
    let real = folder.at(b"/d/real");
    let link: &[Entry] = &[(b"PWD", &folder.at(b"/d/link"))];
    let help: &[u8] = b"usage: pwd [OPTION]...
Print the path of the working directory.

  -L, --logical   print PWD, if it names the directory
  -P, --physical  print the path without links (default)
      --help      print this text
      --version   print the tool's name

If POSIXLY_CORRECT is set, -L is the default.
";
    // No warning about the ARG.
    let texts: &[Case] = &[
        (&[b"--help"], 0, help, b""),
        (&[b"x", b"--h", b"-x"], 0, help, b""),
        (&[b"--version"], 0, b"pwd (Ken examples)\n", b""),
    ];
    check_rows(
        "each_other_divergence_is_as_stated",
        &[
            Table((link, &real), Stdout::Kept, texts),
            Table((link, &real), Stdout::Gone, &[(&[], 1, b"", b"")]),
            Table((link, &real), Stdout::ReadOnly, &[(&[], 0, b"", b"")]),
        ],
    );
}

/// AC-1. Promise class: normative compatibility vector.
///
/// MEASURED: `ken run` started in a link to a directory. CLAIMED: the tool gets
/// the path that the system has for the directory it is started in, and `PWD` as
/// the environment has it. THE GAP: the other tests, which pass on both as values.
#[test]
fn the_command_prints_the_directory_it_is_started_in() {
    let made = tempfile::tempdir_in("/tmp").unwrap();
    let folder = made.path().canonicalize().unwrap();
    let (real, link) = (folder.join("real"), folder.join("link"));
    std::fs::create_dir(&real).unwrap();
    std::os::unix::fs::symlink("real", &link).unwrap();
    let printed = around(b"", &real, b"\n");
    let of_link = around(b"PWD=", &link, b"");
    check_command(&link, &[&of_link], nothing, &(&[], 0, &printed, b""));
    let of_real = around(b"PWD=/", &real, b"");
    let printed = around(b"/", &real, b"\n");
    check_command(
        &link,
        &[&of_real, &of_link],
        nothing,
        &(&[b"-L"], 0, &printed, b""),
    );
}

/// AC-2. Promise class: normative compatibility vector. In the first run `PWD`
/// goes through a link. In the second nobody may search a directory on the way,
/// so `PWD` cannot be looked up, and the path comes without the extra slash.
#[test]
fn the_command_looks_pwd_up_as_gnu_does() {
    let made = tempfile::tempdir_in("/tmp").unwrap();
    let folder = made.path().canonicalize().unwrap();
    let (real, link) = (folder.join("real"), folder.join("link"));
    let inner = real.join("inner");
    std::fs::create_dir_all(&inner).unwrap();
    std::os::unix::fs::symlink("real", &link).unwrap();
    let of_link = around(b"PWD=", &link, b"");
    let printed = around(b"", &link, b"\n");
    check_command(&link, &[&of_link], nothing, &(&[b"-L"], 0, &printed, b""));
    let extra = around(b"", &real, b"//inner");
    let printed = around(b"", &inner, b"\n");
    let of_inner = [b"PWD=", &extra[..]].concat();
    let path = CString::new(real.as_os_str().as_bytes()).unwrap();
    // The child is in `inner` when it takes away the right to search `real`.
    // SAFETY: `path` is a string that ends with a null octet.
    let lock = move || checked(unsafe { libc::chmod(path.as_ptr(), 0) });
    let run = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        check_command(&inner, &[&of_inner], lock, &(&[b"-L"], 0, &printed, b""));
    }));
    let mode = std::fs::metadata(&real).unwrap().permissions().mode() & 0o777;
    // So that the folder can be removed.
    std::fs::set_permissions(&real, std::fs::Permissions::from_mode(0o700)).unwrap();
    run.unwrap_or_else(|failure| std::panic::resume_unwind(failure));
    assert_eq!(mode, 0, "the directory above could not be searched");
}

/// Promise class: normative compatibility vector; the host's own answer, a
/// stated divergence. `ken run` ends before the program starts. GNU prints `pwd:
/// couldn't find directory entry in '..' with matching i-node` and exits 1.
#[test]
fn a_removed_directory_is_as_stated() {
    let made = tempfile::tempdir_in("/tmp").unwrap();
    let gone = made.path().join("gone");
    std::fs::create_dir(&gone).unwrap();
    let path = CString::new(gone.as_os_str().as_bytes()).unwrap();
    // SAFETY: `path` is a string that ends with a null octet.
    let remove = move || checked(unsafe { libc::rmdir(path.as_ptr()) });
    let message = b"error[C0021]: ken run: cannot read working directory: \
        No such file or directory (os error 2)\n";
    check_command(&gone, &[], remove, &(&[], 1, b"", message));
    assert!(!gone.exists());
}

/// Promise class: normative compatibility vector; the tool's own answer, a
/// stated divergence. GNU prints `pwd: write error: Bad file descriptor` and
/// exits 1.
#[test]
fn a_closed_output_is_as_stated() {
    // SAFETY: the child is about to become `ken` and uses descriptor 1 no more.
    let close = || checked(unsafe { libc::close(1) });
    check_command(Path::new("/"), &[], close, &(&[], 0, b"", b""));
}
