//! APP-COREUTILS-UNAME: `examples/uname/uname.ken.md`, checked and run.
//!
//! `fixtures/coreutils_uname/gnu.txt` has the arguments and what GNU coreutils 9.7 `uname`
//! gave for them with `LC_ALL=C`. A library stated the five texts of the system as `<s>`,
//! `<n>`, `<r>`, `<v>` and `<m>`. A row puts the texts of this machine in their place, as
//! its own `uname` gives them. The test named `*_as_stated` pins the tool's own answers and
//! says what GNU does.
//!
//! A `ken run` of this tool spends most of its time checking it. So a row test checks the
//! tool once, forks, and runs the checked program in one child for each row, on the real
//! host, with the library function behind `ken run`.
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

const FIXTURE: &str = include_str!("fixtures/coreutils_uname/gnu.txt");

fn tool() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/uname/uname.ken.md")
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

/// Arguments and what must come of them, with the marks of the fixture for the texts of
/// the system.
#[derive(Clone, Debug)]
struct Row {
    group: &'static str,
    args: Vec<Vec<u8>>,
    posix: bool,
    /// The error with which the system refuses to say its names.
    refused: Option<u32>,
    stdout: Out,
    output: Vec<u8>,
    errors: Vec<u8>,
    exit: i32,
}

impl Row {
    fn new(group: &'static str, args: &str) -> Row {
        let args = args.split(' ').filter(|arg| !arg.is_empty());
        let octets = |arg: &str| match arg {
            "\"\"" => Vec::new(),
            _ => unescaped(arg),
        };
        Row {
            group,
            args: args.map(octets).collect(),
            posix: false,
            refused: None,
            stdout: Out::Kept,
            output: Vec::new(),
            errors: Vec::new(),
            exit: 0,
        }
    }

    /// Exit 1, with this line on stderr after the tool's name.
    fn fails(mut self, line: &str) -> Row {
        self.errors.extend(format!("uname: {line}\n").bytes());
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

/// Undoes the escapes of the fixture: `\\`, `\n`, `\s` for a space, `\x..`.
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

/// The rows of the fixture, in order. Below a line `$ OPERANDS` come what differs from the
/// usual surroundings, the output, the lines on stderr after `!`, and the exit code.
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
            "posix" => row.posix = true,
            "full" => row.stdout = Out::Full,
            "refused" => row.refused = Some(text.parse().unwrap()),
            "out" => row.output = unescaped(text),
            "!" => row.errors.extend([&unescaped(text)[..], b"\n"].concat()),
            "exit" => row.exit = text.parse().unwrap(),
            other => panic!("mark {other}"),
        }
    }
    rows
}

/// The five texts of this machine beside their marks, octet by octet.
struct Texts(Vec<(&'static [u8], Vec<u8>)>);

impl Texts {
    fn of_this_machine() -> Texts {
        let text = |(mark, option): (&'static str, &str)| {
            let told = Command::new("uname").arg(option).output().unwrap();
            assert!(told.status.success(), "uname {option}: {told:?}");
            let text = told.stdout.strip_suffix(b"\n").unwrap().to_vec();
            (mark.as_bytes(), text)
        };
        let marks = [
            ("<s>", "-s"),
            ("<n>", "-n"),
            ("<r>", "-r"),
            ("<v>", "-v"),
            ("<m>", "-m"),
        ];
        Texts(marks.map(text).into())
    }

    /// `text` with the machine's texts in the place of their marks.
    fn fill(&self, text: &[u8]) -> Vec<u8> {
        let mut octets = Vec::new();
        let mut rest = text;
        while let Some(first) = rest.first() {
            match self.0.iter().find(|(mark, _)| rest.starts_with(mark)) {
                Some((mark, text)) => {
                    octets.extend(text);
                    rest = &rest[mark.len()..];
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

/// Makes `uname` fail with `errno` in this process, for good.
fn refuse_names(errno: u32) {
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
            libc::SYS_uname as u32,
        ),
        step(
            libc::BPF_RET | libc::BPF_K,
            0,
            libc::SECCOMP_RET_ERRNO | errno,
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
    if let Some(errno) = row.refused {
        refuse_names(errno);
    }
    let environment: Vec<(Vec<u8>, Vec<u8>)> = match row.posix {
        true => vec![(b"POSIXLY_CORRECT".to_vec(), b"1".to_vec())],
        false => Vec::new(),
    };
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
    let texts = Texts::of_this_machine();
    assert!(!rows.is_empty(), "{name}: no rows");
    let failures = std::thread::scope(|scope| {
        let work = || {
            let started = Instant::now();
            let mut program = Some(checked_tool());
            eprintln!("{name}: checked: {:?}", started.elapsed());
            let run = |row| difference(&mut program, &texts, row);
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
fn difference(program: &mut Option<Program>, texts: &Texts, row: &Row) -> Option<String> {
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
    let exit: Option<i32> = String::from_utf8(read("code")).unwrap().parse().ok();
    let (output, errors) = (texts.fill(&row.output), row.errors.clone());
    let (gave, said) = (read("stdout"), read("stderr"));
    if exit == Some(row.exit) && gave == output && said == errors {
        return None;
    }
    let short = |octets: &[u8]| octets[..octets.len().min(300)].escape_ascii().to_string();
    let args = row.args.iter().map(|arg| short(arg));
    Some(format!(
        "[{}] {:?} {}\n  gave     exit {exit:?}, \"{}\", stderr \"{}\"\n  expected exit {}, \"{}\", stderr \"{}\"",
        row.group,
        args.collect::<Vec<_>>(),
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

/// AC-1. Promise class: normative compatibility vector. Each letter, each two of them in
/// both orders, and more of them. The words come in one order, and each comes once.
#[test]
fn letters_match_gnu() {
    check_groups("letters_match_gnu", &["letters"]);
}

/// AC-1. Promise class: normative compatibility vector. Long names, arguments that are
/// refused, a standard output that is full, and a system that refuses to say its names.
#[test]
fn names_errors_and_streams_match_gnu() {
    let groups = ["long", "operands", "streams"];
    check_groups("names_errors_and_streams_match_gnu", &groups);
}

/// Promise class: normative compatibility vector, for what the tool itself says. The page
/// states each of these differences from GNU.
#[test]
fn each_divergence_is_as_stated() {
    let row = |args: &str| Row::new("", args);
    // GNU says `Function not implemented`. `IOError` has one case for that and for this.
    let mut unsupported = row("-a").fails("cannot get system name: Operation not supported");
    unsupported.refused = Some(libc::ENOSYS as u32);
    let rows = [
        unsupported,
        row("--version").prints("uname (Ken examples)"),
        row("x --ver -x").prints("uname (Ken examples)"),
        // GNU is ended by SIGPIPE. Neither has a message.
        Row {
            exit: 1,
            ..row("-a").into(Out::Gone)
        },
        // GNU reports `Bad file descriptor` and exits 1.
        row("-a").into(Out::Closed),
    ];
    check_rows("each_divergence_is_as_stated", &rows);
}

/// `ken run` itself: exit code, output and messages. With `library` it runs behind that
/// library.
fn ken_run(args: &[&str], library: Option<&Path>) -> (Option<i32>, Vec<u8>, String) {
    let kept = tempfile::tempdir_in("/tmp").unwrap();
    let at = |name: &str| kept.path().join(name);
    let mut command = Command::new(env!("CARGO_BIN_EXE_ken"));
    if let Some(library) = library {
        command.env("LD_PRELOAD", library);
    }
    let mut run = command
        .arg("run")
        .arg(tool().canonicalize().unwrap())
        .arg("--")
        .args(args)
        .env("LC_ALL", "C")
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

/// States five texts that all differ. The name of the machine has an octet that is not
/// UTF-8 and a newline.
const STATED: &str = r#"
#include <string.h>
#include <sys/utsname.h>
int uname(struct utsname *names) {
  memset(names, 0, sizeof *names);
  strcpy(names->sysname, "system");
  strcpy(names->nodename, "n\xff\n");
  strcpy(names->release, "release");
  strcpy(names->version, "version 1");
  strcpy(names->machine, "machine");
  return 0;
}
"#;

/// Promise class: durable invariant. Through `ken run`: each text of the system has its
/// own place whatever the machine says, and is written octet by octet. `--help` ends a run
/// before the rest is read.
#[test]
fn ken_run_writes_the_texts_as_they_are() {
    let work = tempfile::tempdir_in("/tmp").unwrap();
    let (source, library) = (work.path().join("stated.c"), work.path().join("stated.so"));
    std::fs::write(&source, STATED).unwrap();
    let mut cc = Command::new("cc");
    cc.args(["-shared", "-fPIC", "-o"])
        .args([&library, &source]);
    assert!(cc.status().unwrap().success(), "compile stated.c");
    let (exit, output, errors) = ken_run(&["-a"], Some(&library));
    let expected = b"system n\xff\n release version 1 machine GNU/Linux\n";
    assert_eq!(
        output.escape_ascii().to_string(),
        expected.escape_ascii().to_string()
    );
    assert_eq!((exit, errors.as_str()), (Some(0), ""));

    let (exit, output, errors) = ken_run(&["-s", "--help", "--nosuch"], None);
    let help = String::from_utf8(output).unwrap();
    assert!(help.starts_with("usage: uname "), "{help}");
    assert_eq!((exit, errors.as_str()), (Some(0), ""));
}
