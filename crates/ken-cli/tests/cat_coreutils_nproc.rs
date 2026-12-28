//! APP-COREUTILS-NPROC: `examples/nproc/nproc.ken.md`, checked and run.
//!
//! The answer depends on the machine, so each row runs GNU `nproc` as it is installed
//! beside the tool, with the same arguments, variables and processors, and compares the
//! output, the messages and the exit code. `fixtures/coreutils_nproc/commands.txt` has the
//! command lines. The test named `*_as_stated` pins the tool's own answers and says what
//! GNU does.
//!
//! A `ken run` of this tool spends most of its time checking it. So a row test checks the
//! tool once, forks, and runs the checked program in one child for each row, on the real
//! host, with the library function behind `ken run`.
#![cfg(target_os = "linux")]

use std::ffi::OsStr;
use std::fs::File;
use std::io::Write;
use std::os::fd::{AsRawFd, OwnedFd};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::time::{Duration, Instant};

use ken_elaborator::modules::{discover_source_path, SourcePathKind};
use ken_elaborator::{ElabEnv, ElabResult};

// One run of `ken run`. Checking the tool alone takes about 10 s of processor time.
const RUN: Duration = Duration::from_secs(300);

// One row in a forked child, without the checking.
const ROW: Duration = Duration::from_secs(120);

// The stack `ken run` gives its elaboration and evaluation thread
// (`CLI_ELABORATION_STACK_BYTES` in ken-cli's main.rs). Stated so that these rows run
// on what the command runs on, not on the harness's default.
const STACK: usize = 256 * 1024 * 1024;

const FIXTURE: &str = include_str!("fixtures/coreutils_nproc/commands.txt");

fn tool() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/nproc/nproc.ken.md")
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Out {
    Kept,
    /// `/dev/full`, which refuses every write.
    Full,
    /// A pipe that nobody reads.
    Gone,
    Closed,
}

/// A command line and its surroundings.
#[derive(Clone, Debug)]
struct Row {
    group: &'static str,
    /// The line of the fixture.
    line: &'static str,
    args: Vec<Vec<u8>>,
    environment: Vec<(Vec<u8>, Vec<u8>)>,
    /// How many of the processors that this test may use are left to the run.
    usable: Option<usize>,
    stdout: Out,
    /// Whether the system refuses to say which processors the process may use.
    refused: bool,
}

impl Row {
    /// `[NAME=VALUE]... nproc [ARGUMENT]...`, as the head of the fixture explains.
    fn new(group: &'static str, line: &'static str) -> Row {
        let mut row = Row {
            group,
            line,
            args: Vec::new(),
            environment: Vec::new(),
            usable: None,
            stdout: Out::Kept,
            refused: false,
        };
        let mut words = line.split(' ');
        for word in words.by_ref().take_while(|word| *word != "nproc") {
            match word.split_once('=').expect("NAME=VALUE") {
                ("usable", count) => row.usable = Some(count.parse().unwrap()),
                ("stdout", "full") => row.stdout = Out::Full,
                (name, value) => {
                    let variable = (name.as_bytes().to_vec(), unescaped(value));
                    row.environment.push(variable);
                }
            }
        }
        row.args = words
            .map(|word| match word {
                "\"\"" => Vec::new(),
                _ => unescaped(word),
            })
            .collect();
        row
    }

    fn into(mut self, stdout: Out) -> Row {
        self.stdout = stdout;
        self
    }

    fn processors(&self) -> Option<Vec<usize>> {
        self.usable
            .map(|count| usable_processors().into_iter().take(count).collect())
    }
}

/// The processors that this thread may use, by number.
fn usable_processors() -> Vec<usize> {
    // SAFETY: a `cpu_set_t` is an array of words, for which all zeros is a value. The call
    // writes at most the length that is given.
    unsafe {
        let mut set: libc::cpu_set_t = std::mem::zeroed();
        let status = libc::sched_getaffinity(0, std::mem::size_of_val(&set), &mut set);
        assert_eq!(status, 0, "{}", std::io::Error::last_os_error());
        let numbers = 0..libc::CPU_SETSIZE as usize;
        numbers
            .filter(|&number| libc::CPU_ISSET(number, &set))
            .collect()
    }
}

/// Lets this process run on `processors` alone. It allocates nothing.
fn keep_processors(processors: &[usize]) -> std::io::Result<()> {
    // SAFETY: as in `usable_processors`. The numbers come from there, so each has its bit.
    unsafe {
        let mut set: libc::cpu_set_t = std::mem::zeroed();
        for &number in processors {
            libc::CPU_SET(number, &mut set);
        }
        match libc::sched_setaffinity(0, std::mem::size_of_val(&set), &set) {
            0 => Ok(()),
            _ => Err(std::io::Error::last_os_error()),
        }
    }
}

/// What a run gave.
#[derive(PartialEq)]
struct Answer {
    output: Vec<u8>,
    errors: Vec<u8>,
    exit: Option<i32>,
}

impl Answer {
    fn new(output: &[u8], errors: &str, exit: i32) -> Answer {
        Answer {
            output: output.to_vec(),
            errors: errors.as_bytes().to_vec(),
            exit: Some(exit),
        }
    }

    fn shown(&self) -> String {
        let short = |octets: &[u8]| octets[..octets.len().min(300)].escape_ascii().to_string();
        format!(
            "exit {:?}, \"{}\", stderr \"{}\"",
            self.exit,
            short(&self.output),
            short(&self.errors)
        )
    }
}

impl From<Output> for Answer {
    fn from(run: Output) -> Answer {
        Answer {
            output: run.stdout,
            errors: run.stderr,
            exit: run.status.code(),
        }
    }
}

/// `nproc` as it is installed, with only the variables that a row states.
fn installed() -> Command {
    let mut command = Command::new("nproc");
    command
        .env_clear()
        .env("PATH", std::env::var_os("PATH").unwrap())
        .env("LC_ALL", "C")
        .stdin(Stdio::null());
    command
}

/// What GNU answers in the surroundings of `row`.
fn gnu_answer(row: &Row) -> Answer {
    let text = |octets: &[u8]| OsStr::from_bytes(octets).to_owned();
    let mut command = installed();
    command.args(row.args.iter().map(|arg| text(arg)));
    for (name, value) in &row.environment {
        command.env(text(name), text(value));
    }
    if row.stdout == Out::Full {
        command.stdout(File::options().write(true).open("/dev/full").unwrap());
    }
    if let Some(processors) = row.processors() {
        // SAFETY: the closure makes one system call and allocates nothing.
        unsafe { command.pre_exec(move || keep_processors(&processors)) };
    }
    command.output().expect("run the installed nproc").into()
}

/// These rows compare with GNU `nproc`, and not with another tool of that name.
fn assert_gnu_is_installed() {
    let told = installed().arg("--version").output().unwrap();
    let text = String::from_utf8_lossy(&told.stdout);
    assert!(text.starts_with("nproc (GNU coreutils) "), "{text}");
}

/// Undoes the escapes of the fixture: `\\`, `\n`, `\s` for a space, `\xHH`.
fn unescaped(text: &str) -> Vec<u8> {
    let mut octets = Vec::new();
    let mut rest = text.bytes();
    while let Some(octet) = rest.next() {
        if octet != b'\\' {
            octets.push(octet);
            continue;
        }
        octets.push(match rest.next().expect("an escape") {
            b'n' => b'\n',
            b's' => b' ',
            b'\\' => b'\\',
            b'x' => {
                let digits = [rest.next().unwrap(), rest.next().unwrap()];
                u8::from_str_radix(std::str::from_utf8(&digits).unwrap(), 16).unwrap()
            }
            other => panic!("escape {other}"),
        });
    }
    octets
}

/// The rows of these groups of the fixture.
fn rows_of(groups: &[&str]) -> Vec<Row> {
    let mut rows: Vec<Row> = Vec::new();
    let mut group = "";
    for line in FIXTURE.lines().filter(|line| !line.starts_with('#')) {
        match line.strip_prefix("== ") {
            Some(name) => group = name,
            None => rows.push(Row::new(group, line)),
        }
    }
    rows.retain(|row| groups.contains(&row.group));
    for group in groups {
        assert!(rows.iter().any(|row| row.group == *group), "no {group}");
    }
    rows
}

/// Makes `sched_getaffinity` fail with `EPERM` in this process, for good.
fn refuse_affinity() {
    let step = |code: u32, jf, k| libc::sock_filter {
        code: code as u16,
        jt: 0,
        jf,
        k,
    };
    let number = std::mem::offset_of!(libc::seccomp_data, nr) as u32;
    let mut filter = [
        step(libc::BPF_LD | libc::BPF_W | libc::BPF_ABS, 0, number),
        step(
            libc::BPF_JMP | libc::BPF_JEQ | libc::BPF_K,
            1,
            libc::SYS_sched_getaffinity as u32,
        ),
        step(
            libc::BPF_RET | libc::BPF_K,
            0,
            libc::SECCOMP_RET_ERRNO | libc::EPERM as u32,
        ),
        step(libc::BPF_RET | libc::BPF_K, 0, libc::SECCOMP_RET_ALLOW),
    ];
    let program = libc::sock_fprog {
        len: filter.len() as u16,
        filter: filter.as_mut_ptr(),
    };
    // SAFETY: the kernel copies the filter before the call returns.
    let done = unsafe {
        libc::prctl(libc::PR_SET_NO_NEW_PRIVS, 1, 0, 0, 0) == 0
            && libc::prctl(
                libc::PR_SET_SECCOMP,
                libc::SECCOMP_MODE_FILTER,
                &raw const program,
            ) == 0
    };
    assert!(done, "{}", std::io::Error::last_os_error());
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

/// Runs `main` of the checked program in this forked child, with `streams` for its standard
/// streams.
fn run_row((env, results): Program, row: &Row, streams: [File; 3]) -> Result<i32, String> {
    for (file, stream) in streams.iter().zip(0..) {
        // SAFETY: both descriptors are open, and this process is a forked child whose
        // standard streams nothing else uses.
        if unsafe { libc::dup2(file.as_raw_fd(), stream) } != stream {
            return Err(std::io::Error::last_os_error().to_string());
        }
    }
    drop(streams);
    if row.stdout == Out::Closed {
        // SAFETY: nothing in this child uses descriptor 1 but the program.
        unsafe { libc::close(1) };
    }
    if let Some(processors) = row.processors() {
        keep_processors(&processors).map_err(|error| error.to_string())?;
    }
    if row.refused {
        refuse_affinity();
    }
    let seen = ken_cli::run_elaborated_program_effect_observation(
        env,
        results,
        &row.args,
        &row.environment,
        b"/",
        &mut ken_interp::PosixHost::new(),
    )
    .map_err(|error| format!("run error: {error:?}"))?;
    if let Some(error) = &seen.terminal_error {
        return Err(format!("terminal error: {error:?}"));
    }
    // As the exit of `ken run` does.
    let _ = std::io::stdout().flush();
    Ok(seen.exit_status)
}

/// Checks the tool once, runs every row in its own child process, and fails with all the
/// rows whose answer is not the expected one.
fn check_rows(name: &str, rows: &[(Row, Answer)]) {
    assert!(!rows.is_empty(), "{name}: no rows");
    let failures = std::thread::scope(|scope| {
        let work = || {
            let started = Instant::now();
            let mut program = Some(checked_tool());
            eprintln!("{name}: checked: {:?}", started.elapsed());
            let run = |(row, expected): &(Row, Answer)| difference(&mut program, row, expected);
            let failures: Vec<String> = rows.iter().filter_map(run).collect();
            eprintln!("{name}: {} rows: {:?}", rows.len(), started.elapsed());
            failures
        };
        let worker = std::thread::Builder::new().stack_size(STACK);
        let worker = worker.spawn_scoped(scope, work).unwrap();
        worker.join().expect("the row runner finished")
    });
    assert!(
        failures.is_empty(),
        "\n{} of {} differ\n{}",
        failures.len(),
        rows.len(),
        failures.join("\n")
    );
}

/// Compares the rows of these groups with GNU.
fn check_groups(name: &str, groups: &[&str]) {
    assert_gnu_is_installed();
    let with_gnu = |row: Row| {
        let answer = gnu_answer(&row);
        (row, answer)
    };
    let rows: Vec<(Row, Answer)> = rows_of(groups).into_iter().map(with_gnu).collect();
    check_rows(name, &rows);
}

/// How the run of `row` differs from what is expected, if it does.
fn difference(program: &mut Option<Program>, row: &Row, expected: &Answer) -> Option<String> {
    let kept = tempfile::tempdir_in("/tmp").unwrap();
    let at = |name: &str| kept.path().join(name);
    // The child writes through its copy of this process's standard streams. Holding both
    // locks across the fork, with nothing buffered, means that no other thread holds one
    // in the child, which has only this thread and may take them again.
    let mut out_lock = std::io::stdout().lock();
    let err_lock = std::io::stderr().lock();
    let streams = [
        File::open("/dev/null").unwrap(),
        match row.stdout {
            Out::Kept => File::create(at("stdout")).unwrap(),
            Out::Full => File::options().write(true).open("/dev/full").unwrap(),
            // The reader is dropped here.
            Out::Gone => File::from(OwnedFd::from(std::io::pipe().unwrap().1)),
            // The child closes it.
            Out::Closed => File::options().write(true).open("/dev/null").unwrap(),
        },
        File::create(at("stderr")).unwrap(),
    ];
    out_lock.flush().unwrap();
    // SAFETY: the child runs only the interpreter, which starts no thread and takes no
    // lock of the harness's but the two held here. It leaves through `_exit`, so it never
    // returns into the harness. glibc keeps the allocator usable in a forked child.
    let child = unsafe { libc::fork() };
    assert!(child >= 0, "fork: {}", std::io::Error::last_os_error());
    if child == 0 {
        let program = program.take().expect("the checked program");
        let ran = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            run_row(program, row, streams)
        }));
        let (name, text) = match ran {
            Ok(Ok(code)) => ("code", code.to_string()),
            Ok(Err(error)) => ("failure", error),
            Err(_) => ("failure", "panic".to_owned()),
        };
        let _ = std::fs::write(at(name), text);
        // SAFETY: `_exit` ends the child at once, without unwinding.
        unsafe { libc::_exit(0) };
    }
    drop(streams);
    drop((out_lock, err_lock));
    wait_for(child, ROW);
    let read = |name: &str| std::fs::read(at(name)).unwrap_or_default();
    let gave = Answer {
        output: read("stdout"),
        errors: read("stderr"),
        exit: String::from_utf8(read("code")).unwrap().parse().ok(),
    };
    if gave == *expected {
        return None;
    }
    Some(format!(
        "[{}] {} {}\n  gave     {}\n  expected {}",
        row.group,
        row.line,
        String::from_utf8_lossy(&read("failure")),
        gave.shown(),
        expected.shown(),
    ))
}

/// Waits for the child, and kills it after `limit`.
fn wait_for(child: libc::pid_t, limit: Duration) {
    let started = Instant::now();
    let mut status: libc::c_int = 0;
    loop {
        // SAFETY: `child` is this process's own child and is waited for only here;
        // `status` is a valid out-pointer.
        let waited = unsafe { libc::waitpid(child, &mut status, libc::WNOHANG) };
        if waited == child {
            return;
        }
        let error = std::io::Error::last_os_error();
        assert!(
            waited == 0 || error.kind() == std::io::ErrorKind::Interrupted,
            "waitpid: {error}"
        );
        if started.elapsed() > limit {
            // SAFETY: the child has not been reaped, so the id is still its own.
            unsafe { libc::kill(child, libc::SIGKILL) };
        }
        std::thread::sleep(Duration::from_millis(2));
    }
}

/// AC-1. Promise class: normative compatibility vector. All processors and those that the
/// run may use, which are one, three or all that this test may use.
#[test]
fn processors_match_gnu() {
    // With one processor all the counts are equal, and the rows would show nothing.
    assert!(
        usable_processors().len() > 1,
        "these rows need two processors"
    );
    check_groups("processors_match_gnu", &["processors"]);
}

/// AC-1. Promise class: normative compatibility vector. What the two variables may hold,
/// what they change, and that `--ignore` comes after them.
#[test]
fn variables_match_gnu() {
    check_groups("variables_match_gnu", &["variables"]);
}

/// AC-1. Promise class: normative compatibility vector. The number after `--ignore`, the
/// names of the options, arguments that are refused, and a standard output that is full.
#[test]
fn options_and_errors_match_gnu() {
    check_groups("options_and_errors_match_gnu", &["options", "streams"]);
}

/// Promise class: normative compatibility vector, for what the tool itself says. The page
/// states each of these differences from GNU.
#[test]
fn each_divergence_is_as_stated() {
    let row = |line| Row::new("", line);
    // GNU takes another count of the system then.
    let mut refused = row("nproc --all");
    refused.refused = true;
    let unknown = "nproc: cannot get number of processors: Operation not permitted\n";
    let own_name = || Answer::new(b"nproc (Ken examples)\n", "", 0);
    let rows = [
        (refused, Answer::new(b"", unknown, 1)),
        (row("nproc --ver"), own_name()),
        (row("nproc x --version --bad"), own_name()),
        // GNU is ended by SIGPIPE.
        (
            row("nproc").into(Out::Gone),
            Answer::new(b"", "nproc: write error: Broken pipe\n", 1),
        ),
        // GNU reports `Bad file descriptor` and exits 1.
        (row("nproc").into(Out::Closed), Answer::new(b"", "", 0)),
    ];
    check_rows("each_divergence_is_as_stated", &rows);
}

/// `ken run` itself with the tool, in the C locale. `prepare` may change the command.
fn ken_run(args: &[&str], before: &[&str], prepare: impl Fn(&mut Command)) -> Answer {
    let ken = env!("CARGO_BIN_EXE_ken");
    let tool = tool().canonicalize().unwrap();
    let words = [before, &[ken, "run", tool.to_str().unwrap(), "--"], args].concat();
    let kept = tempfile::tempdir_in("/tmp").unwrap();
    let at = |name: &str| kept.path().join(name);
    let mut command = Command::new(words[0]);
    command
        .args(&words[1..])
        .env("LC_ALL", "C")
        .env_remove("OMP_NUM_THREADS")
        .env_remove("OMP_THREAD_LIMIT")
        .stdin(Stdio::null())
        .stdout(File::create(at("stdout")).unwrap())
        .stderr(File::create(at("stderr")).unwrap());
    prepare(&mut command);
    let mut run = command.spawn().unwrap();
    let started = Instant::now();
    let status = loop {
        if let Some(status) = run.try_wait().unwrap() {
            break status;
        }
        if started.elapsed() > RUN {
            let _ = run.kill();
            panic!("ken run took more than {RUN:?}");
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    let read = |name: &str| std::fs::read(at(name)).unwrap();
    Answer {
        output: read("stdout"),
        errors: read("stderr"),
        exit: status.code(),
    }
}

fn assert_answer(name: &str, gave: &Answer, expected: &Answer) {
    assert!(
        gave == expected,
        "{name}\n  gave     {}\n  expected {}",
        gave.shown(),
        expected.shown()
    );
}

/// AC-1. Promise class: normative compatibility vector. `ken run` and GNU, both under
/// `taskset` with one processor, and both with the variables in their real environment.
#[test]
fn ken_run_matches_gnu_on_one_processor_and_with_variables() {
    assert_gnu_is_installed();
    let one = usable_processors()[0].to_string();
    let taskset = ["taskset", "-c", &one];
    let gnu = Command::new("taskset")
        .args([&taskset[1..], &["nproc"]].concat())
        .env("LC_ALL", "C")
        .env_remove("OMP_NUM_THREADS")
        .env_remove("OMP_THREAD_LIMIT")
        .output()
        .unwrap();
    let gnu = Answer::from(gnu);
    assert_answer("GNU", &gnu, &Answer::new(b"1\n", "", 0));
    assert_answer("taskset", &ken_run(&[], &taskset, |_| {}), &gnu);

    let with_variables = |command: &mut Command| {
        command
            .env("OMP_NUM_THREADS", "900")
            .env("OMP_THREAD_LIMIT", "700");
    };
    let mut gnu = installed();
    with_variables(gnu.arg("--ignore=30"));
    let gnu = Answer::from(gnu.output().unwrap());
    assert_answer("GNU", &gnu, &Answer::new(b"670\n", "", 0));
    let gave = ken_run(&["--ignore=30"], &[], with_variables);
    assert_answer("variables", &gave, &gnu);
}

/// States that the number of the installed processors is not known.
const UNKNOWN: &str = r#"
#define _GNU_SOURCE
#include <dlfcn.h>
#include <unistd.h>
long sysconf(int name) {
  if (name == _SC_NPROCESSORS_CONF) return -1;
  return ((long (*)(int))dlsym(RTLD_NEXT, "sysconf"))(name);
}
"#;

/// Promise class: normative compatibility vector, for what the tool itself says. Through
/// `ken run`: a number that the system does not know is an error also if the answer does
/// not need it, and `--help` ends a run before the rest is read.
#[test]
fn ken_run_reports_an_unknown_number_and_prints_the_help() {
    let work = tempfile::tempdir_in("/tmp").unwrap();
    let (source, library) = (
        work.path().join("unknown.c"),
        work.path().join("unknown.so"),
    );
    std::fs::write(&source, UNKNOWN).unwrap();
    let mut cc = Command::new("cc");
    cc.args(["-shared", "-fPIC", "-o"])
        .args([&library, &source])
        .arg("-ldl");
    assert!(cc.status().unwrap().success(), "compile unknown.c");
    let gave = ken_run(&[], &[], |command| {
        command.env("LD_PRELOAD", &library);
    });
    let unknown = "nproc: cannot get number of processors: Operation not supported\n";
    assert_answer("unknown", &gave, &Answer::new(b"", unknown, 1));

    let gave = ken_run(&["--ignore=1", "--help", "--nosuch"], &[], |_| {});
    let help = String::from_utf8_lossy(&gave.output);
    assert!(help.starts_with("usage: nproc "), "{help}");
    assert_eq!((gave.exit, &gave.errors[..]), (Some(0), &b""[..]));
}
