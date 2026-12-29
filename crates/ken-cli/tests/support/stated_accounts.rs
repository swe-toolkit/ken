//! Runs a tool behind `accounts.c`, a library that stands before the C library and states the
//! accounts and the numbers of the process. GNU's answers were recorded behind the same
//! library, so no row depends on the machine, and no test runs a tool of the system.
//!
//! A `ken run` of a tool spends most of its time checking it. So a row test starts itself
//! again behind the library, checks the tool once, forks, and runs the checked program in one
//! child for each row, on the real host, with the library function behind `ken run`.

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

const ACCOUNTS: &str = include_str!("../fixtures/coreutils_id/accounts.c");

/// Set in a process that runs behind the library with the accounts.
const BEHIND_ACCOUNTS: &str = "TEST_BEHIND_ACCOUNTS";

/// The process of a row that does not state another one.
const USUAL: &str = "1000,1000,1000,1000,1000,27,998";

fn source_of(tool: &str) -> PathBuf {
    let examples = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples");
    examples.join(tool).join(format!("{tool}.ken.md"))
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Out {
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
pub struct Row {
    group: &'static str,
    tool: &'static str,
    /// The line of the fixture.
    line: String,
    args: Vec<Vec<u8>>,
    posix: Option<&'static str>,
    process: &'static str,
    /// The calls that fail, as `accounts.c` names them.
    broken: &'static str,
    stdout: Out,
    pub output: Vec<u8>,
    pub errors: Vec<u8>,
    pub exit: i32,
}

impl Row {
    /// The line as a fixture has it: the settings, each with a `=`, the tool, and its
    /// arguments.
    pub fn new(group: &'static str, line: &'static str) -> Row {
        let tool = line.split(' ').find(|word| !word.contains('='));
        let tool = tool.expect("a tool");
        let mut row = Row {
            group,
            tool,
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
        for word in words.by_ref().take_while(|word| *word != tool) {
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
    pub fn fails(mut self, line: &str) -> Row {
        self.errors
            .extend(format!("{}: {line}\n", self.tool).bytes());
        self.exit = 1;
        self
    }

    pub fn prints(mut self, line: &str) -> Row {
        self.output.extend(format!("{line}\n").bytes());
        self
    }

    pub fn into(mut self, stdout: Out) -> Row {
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
fn gnu_rows(fixture: &'static str) -> Vec<Row> {
    let mut rows: Vec<Row> = Vec::new();
    let mut group = "";
    for line in fixture.lines() {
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
pub fn accounts(folder: &Path) -> PathBuf {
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
pub fn is_behind_accounts(test: &str) -> bool {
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
fn checked_tool(tool: &str) -> Program {
    let found = discover_source_path(&source_of(tool)).expect("the tool exists");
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

/// Checks the tool of the rows once, runs every row in its own child process, and fails with
/// all the rows that differ. `name` is that of the test that calls this.
pub fn check_rows(name: &str, rows: &[Row]) {
    let tool = rows.first().expect("a row").tool;
    assert!(rows.iter().all(|row| row.tool == tool), "{name}: one tool");
    if !is_behind_accounts(name) {
        return;
    }
    let failures = std::thread::scope(|scope| {
        let work = || {
            let started = Instant::now();
            let mut program = Some(checked_tool(tool));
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
fn rows_of(fixture: &'static str, groups: &[&str]) -> Vec<Row> {
    let rows = gnu_rows(fixture).into_iter();
    let rows: Vec<Row> = rows.filter(|row| groups.contains(&row.group)).collect();
    for group in groups {
        assert!(rows.iter().any(|row| row.group == *group), "no {group}");
    }
    rows
}

pub fn check_groups(name: &str, fixture: &'static str, groups: &[&str]) {
    check_rows(name, &rows_of(fixture, groups));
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

/// `ken run` itself behind the library: exit code, output and messages.
pub fn ken_run(tool: &str, args: &[&str], library: &Path) -> (Option<i32>, Vec<u8>, String) {
    let kept = tempfile::tempdir_in("/tmp").unwrap();
    let at = |name: &str| kept.path().join(name);
    let mut run = Command::new(env!("CARGO_BIN_EXE_ken"))
        .arg("run")
        .arg(source_of(tool).canonicalize().unwrap())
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
