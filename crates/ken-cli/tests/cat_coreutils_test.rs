//! APP-COREUTILS-TEST: `examples/test/test.ken.md`, checked and run.
//!
//! The expected exit codes and messages are what GNU coreutils 9.7 `test` gave
//! with `LC_ALL=C` for the same arguments and files, recorded as constants. No
//! test runs a `test` program. `an_unanswered_question_exits_2` pins the tool's
//! own answers and says what GNU does.
//!
//! A row test makes the files, checks the tool once, forks, and runs the checked
//! program in one child for each row, on the real host, with the library
//! function behind `ken run`, as `cat_coreutils_rm.rs` does. The last test goes
//! through `ken run` itself.
#![cfg(target_os = "linux")]

use std::fs::{File, FileTimes, Permissions};
use std::io::Write;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{symlink, PermissionsExt};
use std::os::unix::net::UnixListener;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant, SystemTime};

use ken_elaborator::modules::{discover_source_path, SourcePathKind};
use ken_elaborator::{ElabEnv, ElabResult};

// A whole `ken run` of this tool took 33 s on a busy shared machine, nearly all
// of it checking. The watchdog leaves room for a shared CI runner.
const RUN: Duration = Duration::from_secs(600);

// One row in a forked child, without the checking. The longest took 2.3 s.
const ROW: Duration = Duration::from_secs(120);

// The stack `ken run` gives its elaboration and evaluation thread
// (`CLI_ELABORATION_STACK_BYTES` in ken-cli's main.rs). Stated so that these
// rows run on what the command runs on, not on the harness's default.
const STACK: usize = 256 * 1024 * 1024;

fn tool() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/test/test.ken.md")
}

/// One run, and how it must end. It never writes to standard output.
struct Row {
    args: Vec<Vec<u8>>,
    /// The standard stream that is a terminal.
    terminal: Option<i32>,
    code: i32,
    stderr: String,
}

/// Each character stands for one octet, so `\u{ff}` is the octet 255.
fn row(args: &[&str], code: i32, stderr: String) -> Row {
    let octets = |arg: &&str| arg.chars().map(|c| u8::try_from(c).unwrap()).collect();
    Row {
        args: args.iter().map(octets).collect(),
        terminal: None,
        code,
        stderr,
    }
}

fn yes(args: &[&str]) -> Row {
    row(args, 0, String::new())
}

fn no(args: &[&str]) -> Row {
    row(args, 1, String::new())
}

fn refused(args: &[&str], message: &str) -> Row {
    row(args, 2, format!("test: {message}\n"))
}

impl Row {
    fn with_terminal(mut self, stream: i32) -> Row {
        self.terminal = Some(stream);
        self
    }
}

/// The files that every row sees, in a folder `root` beside a file `outside`.
fn planted() -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir_in("/tmp").unwrap();
    let root = dir.path().join("root");
    let at = |name: &str| root.join(name);
    let mode = |name: &str, bits| {
        std::fs::set_permissions(at(name), Permissions::from_mode(bits)).unwrap();
    };
    let day = |days: u64| SystemTime::UNIX_EPOCH + Duration::from_secs(days * 86400);
    let times = |name: &str, changed: SystemTime, read: SystemTime| {
        let times = FileTimes::new().set_modified(changed).set_accessed(read);
        File::open(at(name)).unwrap().set_times(times).unwrap();
    };
    std::fs::write(dir.path().join("outside"), "x").unwrap();
    for name in ["", "d", "shut", "sticky"] {
        std::fs::create_dir(at(name)).unwrap();
    }
    for name in ["f", "d/y", "shut/x", "group"] {
        std::fs::write(at(name), "x").unwrap();
    }
    for name in ["e", "old", "old2", "new"] {
        std::fs::write(at(name), "").unwrap();
    }
    std::fs::hard_link(at("f"), at("h")).unwrap();
    for (target, name) in [
        ("f", "lf"),
        ("lf", "llf"),
        ("d", "ld"),
        ("p", "lp"),
        ("none", "dl"),
        ("old", "lold"),
        ("loop", "loop"),
        ("shut/x", "lshut"),
        ("../outside", "lout"),
    ] {
        symlink(target, at(name)).unwrap();
    }
    symlink(at("f"), at("labs")).unwrap();
    let fifo = Command::new("mkfifo").arg(at("p")).status().unwrap();
    assert!(fifo.success(), "mkfifo");
    drop(UnixListener::bind(at("sock")).unwrap());
    // Changed after it was read, and read after it was changed.
    times("f", day(11000), day(10000));
    times("old", day(10000), day(11000));
    // Later than `old` by one nanosecond, and read at the same moment.
    let next = day(10000) + Duration::from_nanos(1);
    times("old2", next, next);
    times("new", day(20000), day(20000));
    mode("f", 0o4755);
    mode("group", 0o2755);
    mode("sticky", 0o1777);
    mode("d", 0o755);
    mode("e", 0o644);
    mode("shut", 0);
    (dir, root)
}

/// Lets the folder be removed again.
fn open_up(root: &Path) {
    std::fs::set_permissions(root.join("shut"), Permissions::from_mode(0o755)).unwrap();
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

/// Both ends of a new terminal.
fn terminal() -> std::io::Result<(OwnedFd, OwnedFd)> {
    let mut ends = [0; 2];
    let none = std::ptr::null_mut();
    // SAFETY: the call writes two descriptors to `ends`, and takes null for the
    // name, the attributes and the size.
    let made = unsafe {
        let (first, second) = (&mut ends[0] as *mut _, &mut ends[1] as *mut _);
        libc::openpty(first, second, none, none.cast(), none.cast())
    };
    if made != 0 {
        return Err(std::io::Error::last_os_error());
    }
    // SAFETY: both descriptors are new and owned by nothing else.
    Ok(unsafe { (OwnedFd::from_raw_fd(ends[0]), OwnedFd::from_raw_fd(ends[1])) })
}

/// Runs `main` of the checked program for `row` in this forked child, whose
/// standard streams and working directory it replaces.
fn run_row(program: Program, row: &Row, root: &Path, out: &Path) -> Result<i32, String> {
    let (env, results) = program;
    let text = |error: std::io::Error| error.to_string();
    let (_keyboard, screen) = terminal().map_err(text)?;
    let files = [
        File::open("/dev/null").map_err(text)?,
        File::create(out.join("stdout")).map_err(text)?,
        File::create(out.join("stderr")).map_err(text)?,
    ];
    for (stream, file) in (0..).zip(&files) {
        let source = if row.terminal == Some(stream) {
            screen.as_raw_fd()
        } else {
            file.as_raw_fd()
        };
        // SAFETY: both descriptors are open, and this process is a forked
        // child whose standard streams nothing else uses.
        if unsafe { libc::dup2(source, stream) } != stream {
            return Err(text(std::io::Error::last_os_error()));
        }
    }
    std::env::set_current_dir(root).map_err(text)?;
    let environment = vec![(b"LC_ALL".to_vec(), b"C".to_vec())];
    let seen = ken_cli::run_elaborated_program_effect_observation(
        env,
        results,
        &row.args,
        &environment,
        root.as_os_str().as_bytes(),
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
        .spawn(move || {
            let (_dir, root) = planted();
            let failures = differing_rows(name, &rows, &root);
            open_up(&root);
            failures
        })
        .unwrap();
    let failures = worker.join().expect("the row runner finished");
    assert!(failures.is_empty(), "\n{}", failures.join("\n"));
}

fn shown(args: &[Vec<u8>]) -> String {
    let words: Vec<String> = args
        .iter()
        .map(|arg| format!("\"{}\"", arg.escape_ascii()))
        .collect();
    words.join(" ")
}

fn differing_rows(name: &str, rows: &[Row], root: &Path) -> Vec<String> {
    let started = Instant::now();
    let program = checked_tool();
    eprintln!("{name}: checked: {:?}", started.elapsed());
    let mut failures = Vec::new();
    let mut longest = Duration::ZERO;
    for row in rows {
        let out = tempfile::tempdir_in("/tmp").unwrap();
        let begun = Instant::now();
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
                run_row(program, row, root, out.path())
            }));
            let (name, text) = match ran {
                Ok(Ok(code)) => ("code", code.to_string()),
                Ok(Err(error)) => ("error", error),
                Err(_) => ("error", "panic".to_owned()),
            };
            let _ = std::fs::write(out.path().join(name), text);
            // SAFETY: `_exit` ends the child at once, without unwinding.
            unsafe { libc::_exit(0) };
        }
        drop((stdout, stderr));
        let ended = wait_for(child);
        longest = longest.max(begun.elapsed());
        let read = |name: &str| {
            std::fs::read(out.path().join(name))
                .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
                .unwrap_or_default()
        };
        let args = shown(&row.args);
        if ended != Some(0) || !read("error").is_empty() {
            failures.push(format!("{args}: {ended:?}: {}", read("error")));
            continue;
        }
        let expected = (row.code.to_string(), String::new(), row.stderr.clone());
        let seen = (read("code"), read("stdout"), read("stderr"));
        if seen != expected {
            failures.push(format!(
                "{args}\n  gave     {seen:?}\n  expected {expected:?}"
            ));
        }
    }
    eprintln!(
        "{name}: {} rows: {:?}, the longest {longest:?} (watchdog {ROW:?})",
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

/// AC-1. Promise class: normative compatibility vector (GNU's exit codes for
/// one text, and for two that are compared).
#[test]
fn texts_match_gnu() {
    let mut rows = vec![no(&[]), no(&[""])];
    // One argument is a text, whatever it says.
    for text in [
        "a",
        "-n",
        "-z",
        "-f",
        "-e",
        "!",
        "(",
        ")",
        "=",
        "-t",
        "--help",
        "--version",
    ] {
        rows.push(yes(&[text]));
    }
    rows.extend([
        yes(&["-n", "a"]),
        no(&["-n", ""]),
        yes(&["-z", ""]),
        no(&["-z", "a"]),
        yes(&["a", "=", "a"]),
        yes(&["a", "==", "a"]),
        yes(&["a", "!=", "b"]),
        no(&["a", "!=", "a"]),
        yes(&["a", "<", "b"]),
        no(&["a", "<", "a"]),
        yes(&["b", ">", "a"]),
        no(&["a", ">", "a"]),
        no(&["a", "<", ""]),
        yes(&["Z", "<", "a"]),
        yes(&["a", "<", "\u{ff}"]),
        yes(&["", "=", ""]),
        yes(&["-f", "=", "-f"]),
        yes(&["!", "=", "!"]),
        yes(&["(", "=", "("]),
        // `=` itself is compared with the text after `-l`.
        no(&["a", "=", "-l", "a"]),
        yes(&["a", "=", "-l", "="]),
        yes(&["-l", "a", "=", "a"]),
    ]);
    check_rows("texts", rows);
}

/// AC-1. Promise class: normative compatibility vector (GNU's exit codes for
/// one file).
#[test]
fn file_checks_match_gnu() {
    let names = ["f", "e", "d", "lf", "ld", "dl", "p", "none"];
    let mut rows = Vec::new();
    for (flag, holds) in [
        ("-e", "f e d lf ld p"),
        ("-f", "f e lf"),
        ("-d", "d ld"),
        ("-s", "f d lf ld"),
        ("-h", "lf ld dl"),
        ("-L", "lf ld dl"),
        ("-p", "p"),
        ("-S", ""),
        ("-b", ""),
        ("-c", ""),
        ("-u", "f lf"),
        ("-g", ""),
        ("-k", ""),
    ] {
        for name in names {
            if holds.split(' ').any(|held| held == name) {
                rows.push(yes(&[flag, name]));
            } else {
                rows.push(no(&[flag, name]));
            }
        }
    }
    let long = "n".repeat(300);
    rows.extend([
        yes(&["-S", "sock"]),
        yes(&["-g", "group"]),
        yes(&["-k", "sticky"]),
        yes(&["-p", "lp"]),
        yes(&["-f", "llf"]),
        yes(&["-f", "ld/y"]),
        no(&["-e", ""]),
        no(&["-f", "d/"]),
        yes(&["-d", "d/"]),
        no(&["-f", "f/"]),
        yes(&["-d", "ld/"]),
        no(&["-h", "ld/"]),
        no(&["-f", "f/x"]),
        yes(&["-d", "."]),
        // The host cannot reach these, so GNU says no.
        no(&["-e", "loop"]),
        yes(&["-h", "loop"]),
        no(&["-e", "shut/x"]),
        no(&["-h", "shut/x"]),
        no(&["-e", "lshut"]),
        no(&["-e", &long]),
        yes(&["-N", "f"]),
        no(&["-N", "old"]),
        no(&["-N", "old2"]),
        no(&["-N", "none"]),
        no(&["-t", "0"]),
        yes(&["-t", "0"]).with_terminal(0),
        no(&["-t", "0"]).with_terminal(1),
        yes(&["-t", "1"]).with_terminal(1),
        yes(&["-t", " +2 "]).with_terminal(2),
        no(&["-t", "2"]).with_terminal(0),
        no(&["-t", "-1"]),
        no(&["-t", "2147483648"]),
        refused(&["-t", "x"], "invalid integer 'x'"),
        refused(&["-t", ""], "invalid integer ''"),
    ]);
    check_rows("files", rows);
}

/// AC-1. Promise class: normative compatibility vector (GNU's exit codes for
/// two files).
#[test]
fn pairs_of_files_match_gnu() {
    check_rows(
        "pairs",
        vec![
            yes(&["new", "-nt", "old"]),
            no(&["old", "-nt", "new"]),
            yes(&["old", "-ot", "new"]),
            no(&["new", "-ot", "old"]),
            no(&["old", "-nt", "old"]),
            no(&["old", "-ot", "old"]),
            yes(&["old2", "-nt", "old"]),
            yes(&["old", "-ot", "old2"]),
            yes(&["new", "-nt", "lold"]),
            yes(&["f", "-nt", "none"]),
            no(&["none", "-nt", "f"]),
            yes(&["none", "-ot", "f"]),
            no(&["f", "-ot", "none"]),
            no(&["none", "-nt", "none"]),
            no(&["none", "-ot", "none"]),
            yes(&["f", "-nt", "dl"]),
            yes(&["f", "-nt", ""]),
            yes(&["f", "-ef", "h"]),
            yes(&["f", "-ef", "lf"]),
            yes(&["d/", "-ef", "ld"]),
            no(&["f", "-ef", "e"]),
            no(&["none", "-ef", "none"]),
            no(&["f", "-ef", "none"]),
            no(&["", "-ef", ""]),
            refused(&["-l", "f", "-nt", "e"], "-nt does not accept -l"),
            refused(&["f", "-ef", "-l", "f"], "-ef does not accept -l"),
        ],
    );
}

/// AC-1. Promise class: normative compatibility vector (GNU's exit codes and
/// messages for two numbers).
#[test]
fn numbers_match_gnu() {
    let mut rows = Vec::new();
    for (name, less, equal, greater) in [
        ("-eq", false, true, false),
        ("-ne", true, false, true),
        ("-lt", true, false, false),
        ("-le", true, true, false),
        ("-gt", false, false, true),
        ("-ge", false, true, true),
    ] {
        for (a, holds) in [("1", less), ("2", equal), ("3", greater)] {
            let args = [a, name, "2"];
            rows.push(if holds { yes(&args) } else { no(&args) });
        }
    }
    for seven in ["7", "007", "+7", " 7", "7 ", "\t\n\u{b}\u{c}\r +7 \n"] {
        rows.push(yes(&[seven, "-eq", "7"]));
    }
    for text in [
        "", " ", "x", "- 7", "1.5", "0x10", "+", "-", "+-7", "--7", "7 7",
    ] {
        let message = format!("invalid integer '{text}'");
        rows.push(refused(&[text, "-eq", "7"], &message));
    }
    let large = "99999999999999999999999";
    rows.extend([
        yes(&["010", "-eq", "10"]),
        yes(&["-0", "-eq", "0"]),
        no(&["-007", "-eq", "7"]),
        yes(&["-5", "-lt", "-4"]),
        yes(&[large, "-gt", "99999999999999999999998"]),
        refused(&["1", "-eq", "x"], "invalid integer 'x'"),
        refused(&["x", "-eq", "y"], "invalid integer 'x'"),
        refused(&["7\u{a0}", "-eq", "7"], "invalid integer '7\\240'"),
        // The script's own spellings of refused numbers.
        refused(&["", "-eq", "0"], "invalid integer ''"),
        refused(&["x", "-eq", "1"], "invalid integer 'x'"),
        refused(&["1.5", "-eq", "1"], "invalid integer '1.5'"),
        refused(&["0x10", "-eq", "16"], "invalid integer '0x10'"),
        yes(&["-l", "abc", "-eq", "3"]),
        yes(&["3", "-eq", "-l", "abc"]),
        yes(&["-l", "ab", "-lt", "-l", "abc"]),
        refused(&["-l", "a", "-eq", "x"], "invalid integer 'x'"),
    ]);
    check_rows("numbers", rows);
}

/// AC-1. Promise class: normative compatibility vector (how GNU reads `!`,
/// `-a`, `-o` and parentheses, by the number of arguments).
#[test]
fn joined_questions_match_gnu() {
    check_rows(
        "joined",
        vec![
            no(&["!", "a"]),
            yes(&["!", ""]),
            yes(&["!", "!", "a"]),
            no(&["!", "!"]),
            no(&["!", "a", "=", "a"]),
            no(&["!", "-f", "f"]),
            yes(&["(", "a", ")"]),
            no(&["(", "", ")"]),
            no(&["(", "a", "=", "b", ")"]),
            no(&["(", "!", "a", ")"]),
            no(&["!", "(", "a", ")"]),
            yes(&["a", "-a", "b"]),
            no(&["a", "-a", ""]),
            yes(&["", "-o", "b"]),
            no(&["", "-o", ""]),
            yes(&["a", "-a", "", "-o", "c"]),
            yes(&["", "-a", "a", "-o", "c"]),
            // `-a` binds tighter than `-o`.
            yes(&["a", "-o", "", "-a", ""]),
            no(&["a", "=", "a", "-a", "b", "=", "c"]),
            yes(&["!", "", "-a", ""]),
            // With more arguments, `!` negates only the next question.
            no(&["!", "", "-a", "", "-o", ""]),
            yes(&["(", "", "-o", "a", ")", "-a", "b"]),
            yes(&["!", "(", "", "-a", "a", ")", "-a", "a"]),
            // The first `)` ends the count, but not the expression.
            yes(&["(", "a", "-a", "(", "b", ")", ")"]),
            no(&["(", "a", "-a", "!", "(", "b", ")", ")"]),
            yes(&["-f", "f", "-a", "!", "-d", "f", "-a", "1", "-lt", "2"]),
        ],
    );
}

/// AC-1. Promise class: normative compatibility vector (GNU's messages for
/// arguments that make no question).
#[test]
fn refusals_match_gnu() {
    let missing =
        |args: &[&str], last: &str| refused(args, &format!("missing argument after '{last}'"));
    let binary =
        |args: &[&str], name: &str| refused(args, &format!("'{name}': binary operator expected"));
    let unary =
        |args: &[&str], name: &str| refused(args, &format!("'{name}': unary operator expected"));
    let extra = |args: &[&str], name: &str| refused(args, &format!("extra argument '{name}'"));
    check_rows(
        "refusals",
        vec![
            missing(&["x", "-o", "-f"], "-f"),
            unary(&["-a", "a"], "-a"),
            unary(&["-o", "a"], "-o"),
            missing(&["a", "b"], "b"),
            binary(&["a", "b", "c"], "b"),
            extra(&["a", "b", "c", "d"], "b"),
            missing(&["a", "="], "="),
            missing(&["=", "a"], "a"),
            binary(&["-f", "f", "f"], "f"),
            missing(&["(", "a"], "a"),
            binary(&["(", "a", "b"], "a"),
            missing(&["a", ")"], ")"),
            missing(&["(", ")"], ")"),
            refused(&["(", "a", "=", "a"], "')' expected"),
            unary(&["-q", "f"], "-q"),
            binary(&["-q", "f", "x"], "f"),
            binary(&["a", "-zz", "b"], "-zz"),
            missing(&["-zz", "f"], "f"),
            extra(&["a", "=", "b", "c"], "c"),
            extra(&["a", "=", "a", "b", "c", "d"], "b"),
            missing(&["1", "-eq", "1", "-a"], "-a"),
            missing(&["-e", "f", "-a", "-e"], "-e"),
            missing(&["a", "-a"], "-a"),
            missing(&["!", "a", "b"], "b"),
            extra(&["-n", "-a", "a"], "a"),
            unary(&["--", "a"], "--"),
            binary(&["a", "=~", "b"], "=~"),
            unary(&["-v", "PATH"], "-v"),
            unary(&["-l", "a"], "-l"),
            unary(&["!", "-q", "f"], "-q"),
            missing(&["it's", "b"], "b"),
            missing(&["a\nb", "c"], "c"),
            binary(&["\u{ff}", "b", "c"], "b"),
            binary(&["a", "it's", "b"], "it\\'s"),
            binary(&["a", "x\ny", "b"], "x\\ny"),
            binary(&["a", "\u{ff}", "b"], "\\377"),
            binary(&["a", "", "b"], ""),
            binary(&["a", "p q", "b"], "p q"),
            // The last argument of the command line is the one that is named.
            missing(&["(", "a", "b", ")"], ")"),
            missing(&["(", "(", "a", ")", "-o", "b", ")"], ")"),
            refused(&["(", "a", "-a", "b", "c"], "')' expected, found 'c'"),
            refused(&["(", "1", "-eq", "-l", ")"], "')' expected"),
            // The first problem from the left counts, on either side of `-o`.
            refused(&["a", "-o", "x", "-eq", "1"], "invalid integer 'x'"),
            refused(&["x", "-eq", "1", "b"], "invalid integer 'x'"),
        ],
    );
}

/// Promise class: normative compatibility vector. Names that lead out of the folder, and
/// links with a whole path.
#[test]
fn names_outside_the_folder_are_answered() {
    check_rows(
        "outside",
        vec![
            yes(&["-c", "/dev/null"]),
            yes(&["-d", "/"]),
            yes(&["-e", "../outside"]),
            yes(&["-d", ".."]),
            no(&["-e", "../none"]),
            no(&["-e", "../outside/"]),
            yes(&["-f", "d/../f"]),
            yes(&["-f", "ld/../f"]),
            yes(&["-f", "lout"]),
            yes(&["-f", "labs"]),
            yes(&["-u", "labs"]),
            yes(&["-h", "lout"]),
            yes(&["-L", "labs"]),
            no(&["-L", "../outside"]),
            yes(&["lout", "-nt", "none"]),
            yes(&["f", "-ef", "labs"]),
            yes(&["lout", "-ef", "../outside"]),
            no(&["lout", "-ef", "labs"]),
            // A link on the proc file system, which leads to a pipe.
            yes(&["-e", "/proc/self/fd/1"]),
            no(&["-e", "/proc/self/fd/none"]),
        ],
    );
}

/// AC-2 and the accepted divergences. Promise class: normative compatibility
/// vector for the tool's own answers. A question that the host does not answer
/// ends with exit code 2 and a message, never with a "no", wherever it stands.
#[test]
fn an_unanswered_question_exits_2() {
    let mut rows = Vec::new();
    let mut asks = |question: &[&str], operand: &str, reason: &str| {
        let message = format!("cannot check '{operand}': {reason}");
        let around = |before: &[&str], after: &[&str]| {
            refused(&[before, question, after].concat(), &message)
        };
        rows.extend([
            around(&[], &[]),
            around(&["!"], &[]),
            around(&["("], &[")"]),
            around(&["a", "-a"], &[]),
            around(&["", "-a"], &[]),
            around(&["a", "-o"], &[]),
            around(&["", "-o"], &[]),
            around(&[], &["-a", ""]),
            around(&[], &["-o", "a"]),
        ]);
    };
    // GNU answers yes to these, and no to `-x e`.
    for flag in ["-r", "-w", "-x", "-O", "-G"] {
        asks(&[flag, "f"], "f", &format!("{flag} is not supported"));
    }
    asks(&["-x", "e"], "e", "-x is not supported");
    // GNU answers no to this.
    asks(&["-t", "99"], "99", "Operation not supported");
    check_rows("unanswered", rows);
}

/// Runs the tool through `ken run` in `dir` and returns its exit code and
/// streams.
fn ken_run(dir: &Path, args: &[&str]) -> (Option<i32>, String, String) {
    let out = tempfile::tempdir_in("/tmp").unwrap();
    let create = |name: &str| File::create(out.path().join(name)).unwrap();
    let started = Instant::now();
    let mut child = Command::new(env!("CARGO_BIN_EXE_ken"))
        .arg("run")
        .arg(tool())
        .arg("--")
        .args(args)
        .current_dir(dir)
        .env_remove("RUST_MIN_STACK")
        .stdin(Stdio::null())
        .stdout(create("stdout"))
        .stderr(create("stderr"))
        .spawn()
        .expect("spawn ken run");
    let status = loop {
        if let Some(status) = child.try_wait().unwrap() {
            break status;
        }
        if started.elapsed() > RUN {
            let _ = child.kill();
            let _ = child.wait();
            panic!("ken run: exceeded {RUN:?}");
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    eprintln!("ken run: {:?} (watchdog {RUN:?})", started.elapsed());
    let read = |name: &str| std::fs::read_to_string(out.path().join(name)).unwrap();
    (status.code(), read("stdout"), read("stderr"))
}

/// AC-1 and AC-2, through `ken run`, which gives the program its right to
/// follow links. Promise class: normative compatibility vector.
#[test]
fn ken_run_answers_with_its_exit_code() {
    let (_dir, root) = planted();
    let (nothing, message) = (
        String::new(),
        "test: cannot check 'f': -r is not supported\n",
    );
    let runs = [
        (
            vec!["-f", "ld"],
            (Some(1), nothing.clone(), nothing.clone()),
        ),
        (vec!["!", "-r", "f"], (Some(2), nothing, message.to_owned())),
    ];
    let seen: Vec<_> = runs.iter().map(|(args, _)| ken_run(&root, args)).collect();
    open_up(&root);
    for ((args, expected), seen) in runs.iter().zip(&seen) {
        assert_eq!(seen, expected, "{args:?}");
    }
}
