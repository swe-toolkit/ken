//! APP-COREUTILS-ID: `examples/id/id.ken.md`, checked and run.
//!
//! `fixtures/coreutils_id/gnu.txt` has the command lines, and what GNU coreutils 9.7 `id`
//! gave for them with `LC_ALL=C`. The accounts and the numbers of the process come from the
//! library `accounts.c` beside it, which stands before the C library, for GNU as for the
//! tool. So no row depends on the machine, and no test runs an `id` program. The tests named
//! `*_as_stated` pin the tool's own answers and say what GNU does.
//!
//! A `ken run` of this tool spends most of its time checking it. So a row test starts
//! itself again behind the library, checks the tool once, forks, and runs the checked
//! program in one child for each row, on the real host, with the library function behind
//! `ken run`.
#![cfg(target_os = "linux")]

use std::fs::File;
use std::io::Write;
use std::os::fd::{AsRawFd, OwnedFd};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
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

const FIXTURE: &str = include_str!("fixtures/coreutils_id/gnu.txt");
const ACCOUNTS: &str = include_str!("fixtures/coreutils_id/accounts.c");

/// Set in a process that runs behind the library with the accounts.
const BEHIND_ACCOUNTS: &str = "ID_TEST_BEHIND_ACCOUNTS";

/// The process of a row that does not state another one.
const USUAL: &str = "1000,1000,1000,1000,1000,27,998";

fn tool() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/id/id.ken.md")
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Out {
    Kept,
    /// The file that standard error goes to as well.
    WithErrors,
    /// `/dev/full`, which refuses every write.
    Full,
    /// A pipe that nobody reads.
    Gone,
    Closed,
}

/// A command line, its surroundings, and what must come of it.
#[derive(Clone, Debug)]
struct Row {
    group: &'static str,
    /// The line of the fixture.
    line: String,
    args: Vec<Vec<u8>>,
    posix: Option<&'static str>,
    process: &'static str,
    /// The calls that fail, as `accounts.c` names them.
    broken: &'static str,
    stdout: Out,
    output: Vec<u8>,
    errors: Vec<u8>,
    exit: i32,
}

impl Row {
    fn new(group: &'static str, line: &'static str) -> Row {
        let mut row = Row {
            group,
            line: line.to_owned(),
            args: Vec::new(),
            posix: None,
            process: USUAL,
            broken: "",
            stdout: Out::Kept,
            output: Vec::new(),
            errors: Vec::new(),
            exit: 0,
        };
        let mut words = line.split(' ');
        for word in words.by_ref().take_while(|word| *word != "id") {
            match word.split_once('=').expect("a setting before the command") {
                ("as", process) => row.process = process,
                ("broken", calls) => row.broken = calls,
                ("stdout", "full") => row.stdout = Out::Full,
                ("POSIXLY_CORRECT", value) => row.posix = Some(value),
                other => panic!("setting {other:?}"),
            }
        }
        let octets = |arg: &str| match arg {
            "\"\"" => Vec::new(),
            _ => unescaped(arg),
        };
        row.args = words.map(octets).collect();
        row
    }

    /// Exit 1, with this line on stderr after the tool's name.
    fn fails(mut self, line: &str) -> Row {
        self.errors.extend(format!("id: {line}\n").bytes());
        self.exit = 1;
        self
    }

    fn prints(mut self, line: &str) -> Row {
        self.output.extend(format!("{line}\n").bytes());
        self
    }

    fn into(mut self, stdout: Out) -> Row {
        self.stdout = stdout;
        self
    }
}

/// Undoes the escapes of the fixture.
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
            b't' => b'\t',
            b's' => b' ',
            b'0' => 0,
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

/// The rows of the fixture, in order, whose first lines say how they are written.
fn gnu_rows() -> Vec<Row> {
    let mut rows: Vec<Row> = Vec::new();
    let mut group = "";
    for line in FIXTURE.lines() {
        let (mark, text) = line.split_once(' ').unwrap_or((line, ""));
        match mark {
            "#" => continue,
            "==" => {
                group = text;
                continue;
            }
            "$" => {
                rows.push(Row::new(group, text));
                continue;
            }
            _ => {}
        }
        let row = rows.last_mut().expect("a row before its lines");
        match mark {
            "out" => row.output = unescaped(text),
            "!" => row.errors.extend([&unescaped(text)[..], b"\n"].concat()),
            "exit" => row.exit = text.parse().unwrap(),
            other => panic!("mark {other}"),
        }
    }
    rows
}

/// Compiles the library with the accounts into this folder.
fn accounts(folder: &Path) -> PathBuf {
    let (source, library) = (folder.join("accounts.c"), folder.join("accounts.so"));
    std::fs::write(&source, ACCOUNTS).unwrap();
    let mut cc = Command::new("cc");
    cc.args(["-shared", "-fPIC", "-o"])
        .args([&library, &source]);
    assert!(cc.status().unwrap().success(), "compile accounts.c");
    library
}

/// Whether this process runs behind the library. If it does not, this starts the test of
/// this name again in one that does, and waits for it to pass.
fn is_behind_accounts(test: &str) -> bool {
    if std::env::var_os(BEHIND_ACCOUNTS).is_some() {
        return true;
    }
    let work = tempfile::tempdir_in("/tmp").unwrap();
    let ran = Command::new(std::env::current_exe().unwrap())
        .args([test, "--exact", "--nocapture"])
        .env("LD_PRELOAD", accounts(work.path()))
        .env("ACCOUNTS_PROCESS", USUAL)
        .env(BEHIND_ACCOUNTS, "1")
        .output()
        .unwrap();
    let output = String::from_utf8_lossy(&ran.stdout);
    eprintln!("{output}{}", String::from_utf8_lossy(&ran.stderr));
    assert!(
        ran.status.success(),
        "{test} behind the library: {}",
        ran.status
    );
    assert!(
        output.contains("1 passed"),
        "{test} did not run behind the library"
    );
    false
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
    if row.stdout == Out::WithErrors {
        // SAFETY: as above.
        unsafe { libc::dup2(1, 2) };
    }
    drop(streams);
    if row.stdout == Out::Closed {
        // SAFETY: nothing in this child uses descriptor 1 but the program.
        unsafe { libc::close(1) };
    }
    // The library reads these two when the program asks.
    std::env::set_var("ACCOUNTS_PROCESS", row.process);
    std::env::set_var("ACCOUNTS_BROKEN", row.broken);
    let posix = row.posix.iter();
    let environment: Vec<(Vec<u8>, Vec<u8>)> = posix
        .map(|value| (b"POSIXLY_CORRECT".to_vec(), value.as_bytes().to_vec()))
        .collect();
    let seen = ken_cli::run_elaborated_program_effect_observation(
        env,
        results,
        &row.args,
        &environment,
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
/// rows that differ.
fn check_rows(name: &str, rows: &[Row]) {
    assert!(!rows.is_empty(), "{name}: no rows");
    if !is_behind_accounts(name) {
        return;
    }
    let failures = std::thread::scope(|scope| {
        let work = || {
            let started = Instant::now();
            let mut program = Some(checked_tool());
            eprintln!("{name}: checked: {:?}", started.elapsed());
            let run = |row| difference(&mut program, row);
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

/// The rows of these groups of the fixture.
fn rows_of(groups: &[&str]) -> Vec<Row> {
    let rows = gnu_rows().into_iter();
    let rows: Vec<Row> = rows.filter(|row| groups.contains(&row.group)).collect();
    for group in groups {
        assert!(rows.iter().any(|row| row.group == *group), "no {group}");
    }
    rows
}

fn check_groups(name: &str, groups: &[&str]) {
    check_rows(name, &rows_of(groups));
}

/// How a run differs from what `row` expects, if it does.
fn difference(program: &mut Option<Program>, row: &Row) -> Option<String> {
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
            Out::Kept | Out::WithErrors => File::create(at("stdout")).unwrap(),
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
    let exit: Option<i32> = String::from_utf8(read("code")).unwrap().parse().ok();
    let (output, errors) = (row.output.clone(), row.errors.clone());
    let (gave, said) = (read("stdout"), read("stderr"));
    if exit == Some(row.exit) && gave == output && said == errors {
        return None;
    }
    let short = |octets: &[u8]| octets[..octets.len().min(300)].escape_ascii().to_string();
    Some(format!(
        "[{}] $ {} {}\n  gave     exit {exit:?}, \"{}\", stderr \"{}\"\n  expected exit {}, \"{}\", stderr \"{}\"",
        row.group,
        row.line,
        String::from_utf8_lossy(&read("failure")),
        short(&gave),
        short(&said),
        row.exit,
        short(&output),
        short(&errors),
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

/// AC-1. Promise class: normative compatibility vector. What the process is: each option
/// alone and with the others, a real and an effective number that differ, and lists of
/// groups that hold a number twice or lack the effective one.
#[test]
fn the_process_matches_gnu() {
    check_groups("the_process_matches_gnu", &["process"]);
}

/// AC-1. Promise class: normative compatibility vector. Numbers that have no name, and
/// names that cannot be looked up where GNU does not mind.
#[test]
fn numbers_without_a_name_match_gnu() {
    check_groups("numbers_without_a_name_match_gnu", &["nameless"]);
}

/// AC-1. Promise class: normative compatibility vector. One user and more of them, some of
/// them missing, with several groups, a group on two lines, another spelling of the name, a
/// shared number, a hundred groups and names of any octets.
#[test]
fn users_match_gnu() {
    check_groups("users_match_gnu", &["users"]);
}

/// AC-1. Promise class: normative compatibility vector. How a USER is written: as a number,
/// as a name of digits, and as neither.
#[test]
fn numbers_match_gnu() {
    check_groups("numbers_match_gnu", &["numbers"]);
}

/// AC-1. Promise class: normative compatibility vector. Options that are refused, alone or
/// together, long names and their beginnings, and an output that is full.
#[test]
fn options_and_streams_match_gnu() {
    let groups = ["options", "long", "streams"];
    check_groups("options_and_streams_match_gnu", &groups);
}

/// AC-2. Promise class: normative compatibility vector, for what the tool itself says. The
/// account database fails. MEASURED: look-ups of a user by name and by number, of a name for
/// a number, and of the groups of a user. CLAIMED: none of them is reported as a missing
/// user or as a list of groups that is whole. THE GAP: the failure is stated by a library.
#[test]
fn a_failing_database_is_reported_as_stated() {
    let failed = "Input/output error";
    let row = |line| Row::new("", line);
    let rows = [
        // GNU says `'ann': no such user`, and for a number `no such user: Input/output error`.
        row("broken=u id ann").fails(&format!("cannot look up user 'ann': {failed}")),
        row("broken=u id -u +1000").fails(&format!("cannot look up user '+1000': {failed}")),
        row("id 6666").fails(&format!("cannot look up user '6666': {failed}")),
        row("id broken ann -u")
            .fails(&format!("cannot look up user 'broken': {failed}"))
            .prints("1000"),
        // GNU leaves the reason out.
        row("broken=u id -un")
            .fails(&format!("cannot find name for user ID 1000: {failed}"))
            .prints("1000"),
        row("broken=g id -Gn")
            .fails(&format!("cannot find name for group ID 1000: {failed}"))
            .fails(&format!("cannot find name for group ID 27: {failed}"))
            .fails(&format!("cannot find name for group ID 998: {failed}"))
            .prints("1000 27 998"),
        // GNU prints the user's own group as the only one, or what the C library has kept.
        row("broken=g id ann").fails(&format!("failed to get groups for user 'ann': {failed}")),
        row("broken=g id -G ann +0")
            .fails(&format!("failed to get groups for user 'ann': {failed}"))
            .fails(&format!("failed to get groups for user '+0': {failed}")),
        // These need no group.
        row("broken=g id -u ann").prints("1000"),
        row("broken=g id -g ann").prints("1000"),
        // GNU prints `1000`, for it does not ask for the groups here.
        row("broken=l id -u").fails(&format!(
            "cannot get the users and groups of this process: {failed}"
        )),
    ];
    check_rows("a_failing_database_is_reported_as_stated", &rows);
}

/// Promise class: normative compatibility vector, for what the tool itself says. The page
/// states each of these differences from GNU.
#[test]
fn each_divergence_is_as_stated() {
    let row = |line| Row::new("", line);
    let nobody = "'': no such user: No such file or directory";
    let mut merged = row("id -Gn bob").into(Out::WithErrors);
    merged.output = b"id: cannot find name for group ID 5555\nusers 5555 sudo\n".to_vec();
    merged.exit = 1;
    let rows = [
        row("id --version").prints("id (Ken examples)"),
        row("id ann --ver -x").prints("id (Ken examples)"),
        // GNU gives the reason only if no user was looked up before.
        row("id -u ann \"\"").prints("1000").fails(nobody),
        // GNU writes `users `, then the message, then `5555 sudo`.
        merged,
        // GNU is ended by SIGPIPE.
        row("id").into(Out::Gone).fails("write error: Broken pipe"),
        // GNU reports `Bad file descriptor` and exits 1.
        row("id").into(Out::Closed),
    ];
    check_rows("each_divergence_is_as_stated", &rows);
}

/// Promise class: durable invariant. Through `ken run`: the options and the users arrive, a
/// missing user is reported, and `--help` ends a run before the rest is read.
#[test]
fn ken_run_prints_users_and_the_help() {
    let work = tempfile::tempdir_in("/tmp").unwrap();
    let library = accounts(work.path());
    let (exit, output, errors) = ken_run(&["ann", "nosuch", "-u"], &library);
    assert_eq!(String::from_utf8_lossy(&output), "1000\n");
    let missing = "id: 'nosuch': no such user\n";
    assert_eq!((exit, errors.as_str()), (Some(1), missing));

    let (exit, output, errors) = ken_run(&["-u", "--help", "--nosuch"], &library);
    let help = String::from_utf8(output).unwrap();
    assert!(help.starts_with("usage: id "), "{help}");
    assert_eq!((exit, errors.as_str()), (Some(0), ""));
}

/// `ken run` itself behind the library: exit code, output and messages.
fn ken_run(args: &[&str], library: &Path) -> (Option<i32>, Vec<u8>, String) {
    let kept = tempfile::tempdir_in("/tmp").unwrap();
    let at = |name: &str| kept.path().join(name);
    let mut run = Command::new(env!("CARGO_BIN_EXE_ken"))
        .arg("run")
        .arg(tool().canonicalize().unwrap())
        .arg("--")
        .args(args)
        .env("LC_ALL", "C")
        .env("LD_PRELOAD", library)
        .env("ACCOUNTS_PROCESS", USUAL)
        .env_remove("POSIXLY_CORRECT")
        .stdin(Stdio::null())
        .stdout(File::create(at("stdout")).unwrap())
        .stderr(File::create(at("stderr")).unwrap())
        .spawn()
        .unwrap();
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
    let errors = String::from_utf8(read("stderr")).unwrap();
    (status.code(), read("stdout"), errors)
}
