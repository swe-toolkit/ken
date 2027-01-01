//! APP-COREUTILS-PRINTENV: `examples/printenv/printenv.ken.md`, checked and run.
//!
//! The expected output, messages and exit codes are what GNU coreutils 9.7
//! `printenv` gave for the same arguments, environment and standard output,
//! recorded as constants. No test runs a `printenv` program. The tests named
//! `*_as_stated` pin the tool's own answers and say what GNU does.
//!
//! A `ken run` of this tool spends most of its time checking it. So a row test
//! checks the tool once, forks, and runs the checked program in one child for
//! each row, on the real host, with the library function behind `ken run`. That
//! function takes the environment as a list. How the command reads its own
//! environment is seen only through `ken run`, so those tests start it with
//! `execve`, which passes on every entry as it is.
#![cfg(target_os = "linux")]

#[path = "support/exact_environment.rs"]
mod exact_environment;

use std::ffi::OsStr;
use std::fs::File;
use std::io::Write;
use std::os::fd::{AsRawFd, OwnedFd};
use std::os::unix::ffi::OsStrExt;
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
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/printenv/printenv.ken.md")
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
    /// No descriptor 1 at all.
    Closed,
}

impl Stdout {
    fn open(self, kept: &Path) -> File {
        match self {
            Stdout::Kept | Stdout::Closed => File::create(kept).unwrap(),
            Stdout::Full => File::options().write(true).open("/dev/full").unwrap(),
            Stdout::ReadOnly => File::open("/dev/null").unwrap(),
            // The reader is dropped here.
            Stdout::Gone => File::from(OwnedFd::from(std::io::pipe().unwrap().1)),
        }
    }
}

/// The arguments, the exit code, and what goes to stdout and stderr.
type Case<'a> = (&'a [&'a [u8]], i32, &'a [u8], &'a str);

/// One entry of the environment: its name and its value.
type Entry<'a> = (&'a [u8], &'a [u8]);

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
    environment: &[Entry],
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
        b"/",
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

/// The rows of one environment and one kind of standard output.
struct Table<'a>(&'a [Entry<'a>], Stdout, &'a [Case<'a>]);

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
    for Table(environment, stdout_is, cases) in tables {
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
                    run_row(program, case.0, environment, streams)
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
                failures.push(format!("{stdout_is:?} {ended:?} {error} {why}"));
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
    let wanted = show(Some(*expected), output, message.as_bytes());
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

/// Runs the tool through `ken run`, with exactly the entries of `environment`,
/// whatever they look like, and in their order.
fn check_command(environment: &[&[u8]], stdout_is: Stdout, case: &Case) {
    let dir = tempfile::tempdir_in("/tmp").unwrap();
    let (out, err) = (dir.path().join("stdout"), dir.path().join("stderr"));
    let mut command = Command::new(env!("CARGO_BIN_EXE_ken"));
    command
        .arg("run")
        .arg(tool())
        .arg("--")
        .args(case.0.iter().map(|arg| OsStr::from_bytes(arg)))
        .current_dir(dir.path())
        .stdin(Stdio::null())
        .stdout(stdout_is.open(&out))
        .stderr(File::create(&err).unwrap());
    if stdout_is == Stdout::Closed {
        // SAFETY: `close` may be called between fork and exec.
        unsafe {
            command.pre_exec(|| match libc::close(1) {
                0 => Ok(()),
                _ => Err(std::io::Error::last_os_error()),
            });
        }
    }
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
    assert!(why.is_none(), "{stdout_is:?} {}", why.unwrap_or_default());
}

const PLAIN: [Entry; 4] = [
    (b"LC_ALL", b"C"),
    (b"A", b"1"),
    (b"B", b""),
    (b"A.x", b"dot"),
];

/// `A` stands three times, one name is empty, as that of the entry `=x=y` is, and
/// one name and one value are not UTF-8.
const ODD: [Entry; 7] = [
    (b"A", b"1"),
    (b"A", b"2"),
    (b"", b"x=y"),
    (b"A", b""),
    (b"V", b"=a=b="),
    (b"W", b"\xff\n\x01z"),
    (b"\xfe", b"q"),
];

/// AC-1. Promise class: normative compatibility vector.
#[test]
fn values_are_printed_as_by_gnu() {
    let plain: &[Case] = &[
        (&[], 0, b"LC_ALL=C\nA=1\nB=\nA.x=dot\n", ""),
        (&[b"-0"], 0, b"LC_ALL=C\0A=1\0B=\0A.x=dot\0", ""),
        (&[b"A"], 0, b"1\n", ""),
        (&[b"B"], 0, b"\n", ""),
        (&[b"A.x"], 0, b"dot\n", ""),
        (&[b"A", b"B"], 0, b"1\n\n", ""),
        (&[b"A", b"A"], 0, b"1\n1\n", ""),
        (&[b"-0", b"A", b"B"], 0, b"1\0\0", ""),
        (&[b"nope"], 1, b"", ""),
        (&[b"A", b"nope", b"B"], 1, b"1\n\n", ""),
        (&[b"nope", b"A"], 1, b"1\n", ""),
        (&[b"A.x", b"A."], 1, b"dot\n", ""),
        (&[b"AA"], 1, b"", ""),
        (&[b"a"], 1, b"", ""),
        (&[b"A=1"], 1, b"", ""),
        (&[b""], 1, b"", ""),
        (&[b"", b"A"], 1, b"1\n", ""),
    ];
    let odd: &[Case] = &[
        (
            &[],
            0,
            b"A=1\nA=2\n=x=y\nA=\nV==a=b=\nW=\xff\n\x01z\n\xfe=q\n",
            "",
        ),
        (&[b"A"], 0, b"1\n2\n\n", ""),
        (&[b"A", b"A"], 0, b"1\n2\n\n1\n2\n\n", ""),
        (&[b"-0", b"W", b"A"], 0, b"\xff\n\x01z\x001\x002\0\0", ""),
        (&[b"V"], 0, b"=a=b=\n", ""),
        (&[b"V="], 1, b"", ""),
        (&[b"\xfe"], 0, b"q\n", ""),
        (&[b""], 1, b"", ""),
        (&[b"", b"V"], 1, b"=a=b=\n", ""),
        (&[b"=x"], 1, b"", ""),
        (&[b"="], 1, b"", ""),
        (&[b"=x="], 1, b"", ""),
    ];
    let empty: &[Case] = &[(&[], 0, b"", ""), (&[b"A"], 1, b"", "")];
    check_rows(
        "values_are_printed_as_by_gnu",
        &[
            Table(&PLAIN, Stdout::Kept, plain),
            Table(&ODD, Stdout::Kept, odd),
            Table(&[], Stdout::Kept, empty),
        ],
    );
}

/// The lines GNU writes for an option it does not know.
macro_rules! misuse {
    ($why:literal) => {
        concat!(
            "printenv: ",
            $why,
            "\nTry 'printenv --help' for more information.\n"
        )
    };
}

/// AC-1. Promise class: normative compatibility vector.
#[test]
fn options_are_read_as_by_gnu() {
    let x = misuse!("invalid option -- 'x'");
    let foo = misuse!("unrecognized option '--foo'");
    let cases: &[Case] = &[
        (&[b"-0", b"A"], 0, b"1\0", ""),
        (&[b"-00", b"A"], 0, b"1\0", ""),
        (&[b"-0", b"-0", b"A"], 0, b"1\0", ""),
        (&[b"-0", b"--", b"A"], 0, b"1\0", ""),
        (&[b"--", b"A"], 0, b"1\n", ""),
        (&[b"--", b"-0"], 1, b"", ""),
        (&[b"--", b"--"], 1, b"", ""),
        (&[b"-"], 1, b"", ""),
        (&[b"-", b"A"], 1, b"1\n", ""),
        (&[b"-0", b"-"], 1, b"", ""),
        (&[b"A", b"-0"], 1, b"1\n", ""),
        (&[b"A", b"--"], 1, b"1\n", ""),
        (&[b"A", b"-x"], 1, b"1\n", ""),
        (&[b"-x"], 2, b"", x),
        (&[b"-0x"], 2, b"", x),
        (&[b"-xy"], 2, b"", x),
        (&[b"-0", b"-x"], 2, b"", x),
        (&[b"--foo"], 2, b"", foo),
        (&[b"--foo", b"-x"], 2, b"", foo),
        (
            &[b"--foo=3"],
            2,
            b"",
            misuse!("unrecognized option '--foo=3'"),
        ),
        (&[b"---"], 2, b"", misuse!("unrecognized option '---'")),
        (&[b"--null", b"A"], 0, b"1\0", ""),
        (&[b"--n", b"-0", b"A"], 0, b"1\0", ""),
        (&[b"A", b"--null"], 1, b"1\n", ""),
        (
            &[b"--null=3"],
            2,
            b"",
            misuse!("option '--null' doesn't allow an argument"),
        ),
        (
            &[b"--=1"],
            2,
            b"",
            misuse!("option '--=1' is ambiguous; possibilities: '--null' '--help' '--version'"),
        ),
    ];
    // `POSIXLY_CORRECT` changes nothing.
    let posix: &[Entry] = &[(b"A", b"1"), (b"POSIXLY_CORRECT", b"1")];
    check_rows(
        "options_are_read_as_by_gnu",
        &[
            Table(&PLAIN, Stdout::Kept, cases),
            Table(posix, Stdout::Kept, &[(&[b"A", b"-0"], 1, b"1\n", "")]),
        ],
    );
}

/// The longest value whose line GNU keeps back until its end.
const KEPT_BACK: usize = 4095;

/// AC-1. Promise class: normative compatibility vector. With nothing to print,
/// an output that takes no data is no error.
#[test]
fn a_failed_write_is_reported_as_by_gnu() {
    let full = "printenv: write error: No space left on device\n";
    let x = misuse!("invalid option -- 'x'");
    let value = vec![b'q'; KEPT_BACK];
    let long: &[Entry] = &[(b"V", &value)];
    let to_full: &[Case] = &[
        (&[], 2, b"", full),
        (&[b"A"], 2, b"", full),
        (&[b"B"], 2, b"", full),
        (&[b"A", b"nope"], 2, b"", full),
        (&[b"nope"], 1, b"", ""),
        (&[b"-x"], 2, b"", x),
        (&[b"--help"], 2, b"", full),
    ];
    check_rows(
        "a_failed_write_is_reported_as_by_gnu",
        &[
            Table(&PLAIN, Stdout::Full, to_full),
            Table(&PLAIN, Stdout::ReadOnly, &[(&[b"nope"], 1, b"", "")]),
            Table(&[], Stdout::Full, &[(&[], 0, b"", "")]),
            Table(&[], Stdout::ReadOnly, &[(&[], 0, b"", "")]),
            Table(long, Stdout::Full, &[(&[b"V"], 2, b"", full)]),
        ],
    );
}

/// Promise class: normative compatibility vector; the tool's own answers, each
/// a stated divergence. GNU has texts of its own for its help and version. A
/// longer line than `KEPT_BACK` gives it no reason on a full device. It ends by
/// SIGPIPE where the reader has gone. It reports `Bad file descriptor`, with exit
/// 2, where stdout is only for reading.
#[test]
fn each_divergence_is_as_stated() {
    let help: &[u8] = b"usage: printenv [OPTION]... [NAME]...
Print the value of each NAME, or the whole environment if there is no NAME.

  -0, --null     end each entry or value with a NUL, not a newline
      --help     print this text
      --version  print the tool's name
";
    let texts: &[Case] = &[
        (&[b"--help"], 0, help, ""),
        (&[b"-0", b"--h", b"-x"], 0, help, ""),
        (&[b"--version"], 0, b"printenv (Ken examples)\n", ""),
    ];
    let value = vec![b'q'; KEPT_BACK + 1];
    let long: &[Entry] = &[(b"V", &value)];
    let full = "printenv: write error: No space left on device\n";
    check_rows(
        "each_divergence_is_as_stated",
        &[
            Table(&PLAIN, Stdout::Kept, texts),
            Table(long, Stdout::Full, &[(&[b"V"], 2, b"", full)]),
            Table(&PLAIN, Stdout::Gone, &[(&[b"A"], 2, b"", "")]),
            Table(&PLAIN, Stdout::ReadOnly, &[(&[b"A"], 0, b"", "")]),
        ],
    );
}

/// AC-2. Promise class: normative compatibility vector.
///
/// MEASURED: the output of `ken run`, started by `execve` with `A` twice and
/// with names out of alphabetical order. CLAIMED: every entry reaches the tool,
/// in the order given. THE GAP: an entry that no name can ask for, which
/// `entries_that_are_not_name_and_value_are_as_stated` has.
#[test]
fn every_entry_of_a_name_reaches_the_tool() {
    let environment: &[&[u8]] = &[b"LC_ALL=C", b"Z=0", b"A=1", b"B=", b"A=2"];
    let all = b"LC_ALL=C\nZ=0\nA=1\nB=\nA=2\n";
    check_command(environment, Stdout::Kept, &(&[], 0, all, ""));
    check_command(environment, Stdout::Kept, &(&[b"A"], 0, b"1\n2\n", ""));
}

/// Promise class: normative compatibility vector; the host's own answer, a
/// stated divergence. GNU prints all five entries.
#[test]
fn entries_that_are_not_name_and_value_are_as_stated() {
    let environment: &[&[u8]] = &[b"NOEQ", b"=x", b"=x=y", b"", b"A=1"];
    check_command(environment, Stdout::Kept, &(&[], 0, b"=x\n=x=y\nA=1\n", ""));
}

/// Promise class: normative compatibility vector; the tool's own answer, a
/// stated divergence. GNU prints `printenv: write error: Bad file descriptor`
/// and exits 2.
#[test]
fn a_closed_output_is_as_stated() {
    check_command(&[b"A=1"], Stdout::Closed, &(&[b"A"], 0, b"", ""));
}
