//! APP-COREUTILS-EXPR: `examples/expr/expr.ken.md`, checked and run.
//!
//! The expected streams and exit codes are what GNU coreutils 9.7 `expr` gave
//! with `LC_ALL=C` for the same operands, recorded as constants. No test runs an
//! `expr` program. `each_divergence_is_as_stated` and
//! `a_closed_output_is_as_stated` pin the tool's own answers and say what GNU
//! does.
//!
//! Most of the time of a `ken run` of this tool goes to checking the packages it
//! imports. So a row test here checks the tool once, forks, and runs the checked
//! program in one child for each row, on the real host, with the library
//! function behind `ken run`. The last two tests go through `ken run` itself.
#![cfg(target_os = "linux")]

use std::ffi::OsStr;
use std::io::Write;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use ken_elaborator::modules::{discover_source_path, SourcePathKind};
use ken_elaborator::{ElabEnv, ElabResult};

use Output::{Full, Gone, Kept};

// One run of `ken run`, checking included. It took 34 to 75 s on a busy shared
// machine. The watchdog leaves room for a shared CI runner.
const RUN: Duration = Duration::from_secs(300);

// One row in a forked child, without the checking. The longest took 3.1 s on
// that machine.
const ROW: Duration = Duration::from_secs(120);

// The stack `ken run` gives its elaboration and evaluation thread
// (`CLI_ELABORATION_STACK_BYTES` in ken-cli's main.rs). Stated so that these
// rows run on what the command runs on, not on the harness's default.
const STACK: usize = 256 * 1024 * 1024;

const HELP: &str = "Try 'expr --help' for more information.\n";

/// Standard output: a file, `/dev/full`, which refuses every write, or a pipe
/// that nobody reads.
#[derive(Clone, Copy, PartialEq)]
enum Output {
    Kept,
    Full,
    Gone,
}

fn tool() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/expr/expr.ken.md")
}

/// One run, and what it must print and return.
#[derive(Clone)]
struct Row {
    args: Vec<Vec<u8>>,
    output: Output,
    code: i32,
    stdout: Vec<u8>,
    stderr: String,
}

/// The operands of an expression, which a space separates. `''` is an empty
/// one, as in a shell.
fn words(expression: &str) -> Vec<Vec<u8>> {
    let operand = |word: &str| match word {
        "''" => Vec::new(),
        _ => word.as_bytes().to_vec(),
    };
    expression.split(' ').map(operand).collect()
}

fn operands(args: &[&[u8]]) -> Vec<Vec<u8>> {
    args.iter().map(|arg| arg.to_vec()).collect()
}

/// These operands give this value, and the exit code says whether it is empty
/// or zero.
fn gives(args: Vec<Vec<u8>>, value: &[u8], code: i32) -> Row {
    Row {
        args,
        output: Kept,
        code,
        stdout: [value, b"\n"].concat(),
        stderr: String::new(),
    }
}

/// These operands are refused with exit code 2 and this message.
fn refuses(args: Vec<Vec<u8>>, message: &str) -> Row {
    Row {
        args,
        output: Kept,
        code: 2,
        stdout: Vec::new(),
        stderr: format!("expr: {message}\n"),
    }
}

/// Expressions, their values and their exit codes.
fn values(rows: &[(&str, &str, i32)]) -> Vec<Row> {
    rows.iter()
        .map(|(expression, value, code)| gives(words(expression), value.as_bytes(), *code))
        .collect()
}

/// Expressions, and the messages they are refused with.
fn refusals(rows: &[(&str, &str)]) -> Vec<Row> {
    rows.iter()
        .map(|(expression, message)| refuses(words(expression), message))
        .collect()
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

/// A new pipe: the reading end and the writing end.
fn pipe() -> std::io::Result<(OwnedFd, OwnedFd)> {
    let mut ends = [0; 2];
    // SAFETY: the call writes two descriptors to `ends`.
    if unsafe { libc::pipe(ends.as_mut_ptr()) } != 0 {
        return Err(std::io::Error::last_os_error());
    }
    // SAFETY: both descriptors are new and owned by nothing else.
    Ok(unsafe { (OwnedFd::from_raw_fd(ends[0]), OwnedFd::from_raw_fd(ends[1])) })
}

/// Runs `main` of the checked program for `row` in this forked child, whose
/// standard streams it replaces.
fn run_row(program: Program, row: &Row, out: &Path) -> Result<i32, String> {
    let (env, results) = program;
    let text = |error: std::io::Error| error.to_string();
    let create = |name: &str| std::fs::File::create(out.join(name));
    let stdin: OwnedFd = std::fs::File::open("/dev/null").map_err(text)?.into();
    let stdout: OwnedFd = match row.output {
        Kept => create("stdout").map_err(text)?.into(),
        Full => {
            let full = std::fs::File::options().write(true).open("/dev/full");
            full.map_err(text)?.into()
        }
        // The reading end closes here.
        Gone => pipe().map_err(text)?.1,
    };
    let stderr: OwnedFd = create("stderr").map_err(text)?.into();
    for (file, stream) in [(&stdin, 0), (&stdout, 1), (&stderr, 2)] {
        // SAFETY: both descriptors are open, and this process is a forked
        // child whose standard streams nothing else uses.
        if unsafe { libc::dup2(file.as_raw_fd(), stream) } != stream {
            return Err(text(std::io::Error::last_os_error()));
        }
    }
    let environment = [(b"LC_ALL".to_vec(), b"C".to_vec())];
    let seen = ken_cli::run_elaborated_program_effect_observation(
        env,
        results,
        &row.args,
        &environment,
        out.as_os_str().as_bytes(),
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
                run_row(program, row, out.path())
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
        let read = |name: &str| std::fs::read(out.path().join(name)).unwrap_or_default();
        let shown = |octets: &[u8]| octets.escape_ascii().to_string();
        let args: Vec<String> = row.args.iter().map(|arg| shown(arg)).collect();
        let error = read("error");
        if ended != Some(0) || !error.is_empty() {
            failures.push(format!("{args:?}: {ended:?}: {}", shown(&error)));
            continue;
        }
        let expected = (
            row.code.to_string(),
            shown(&row.stdout),
            shown(row.stderr.as_bytes()),
        );
        let seen = (
            shown(&read("code")),
            shown(&read("stdout")),
            shown(&read("stderr")),
        );
        if seen != expected {
            failures.push(format!(
                "{args:?}\n  gave     {seen:?}\n  expected {expected:?}"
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

/// Promise class: normative compatibility vector (where GNU cuts, and the
/// sizes it prints).
/// The rows of the work package that print a value.
const FRAME_VALUES: &[(&str, &str, i32)] = &[
    ("3 + 4 * 2", "11", 0),
    ("10 - 3 - 2", "5", 0),
    ("7 / -2", "-3", 0),
    ("-7 % 3", "-1", 0),
    (
        "99999999999999999999 * 99999999999999999999",
        "9999999999999999999800000000000000000001",
        0,
    ),
    ("010 + 1", "11", 0),
    ("5 = 05", "1", 0),
    ("10 < 9", "0", 1),
    ("a10 < a9", "1", 0),
    ("0", "0", 1),
    ("00", "00", 1),
    ("-0", "-0", 1),
    ("''", "", 1),
    ("1 | 1 / 0", "1", 0),
    ("0 & 1 / 0", "0", 1),
    ("0 | ''", "0", 1),
    ("0 | 00", "0", 1),
    ("abc : a.c", "3", 0),
    ("abc : b", "0", 1),
    ("substr abcdef 2 3", "bcd", 0),
    ("substr abc 0 2", "", 1),
    ("index abcdef xd", "4", 0),
    ("length abc", "3", 0),
    ("length + length", "6", 0),
    ("+ match", "match", 0),
    ("-- -5 + 3", "-2", 0),
];

/// The rows of the work package that are refused.
const FRAME_REFUSALS: &[(&str, &str)] = &[
    ("1 + a", "non-integer argument"),
    ("+1 + 1", "non-integer argument"),
    ("7 / 0", "division by zero"),
    ("5 % 0", "division by zero"),
    ("1 +", "syntax error: missing argument after '+'"),
    ("1 2", "syntax error: unexpected argument '2'"),
    ("( 1", "syntax error: expecting ')' after '1'"),
    (")", "syntax error: unexpected ')'"),
    ("abc : \\(a", "Unmatched ( or \\("),
];

/// Each level groups to the left, and binds looser than the next.
const GROUPING: &[(&str, &str, i32)] = &[
    ("100 / 10 / 5", "2", 0),
    ("100 / 10 * 5", "50", 0),
    ("100 % 7 % 3", "2", 0),
    ("2 * 7 % 4", "2", 0),
    ("10 - 3 + 2", "9", 0),
    ("10 - 2 * 3", "4", 0),
    ("1 + 1 = 2", "1", 0),
    ("2 = 1 + 1", "1", 0),
    ("3 > 2 > 1", "0", 1),
    ("0 = 1 = 0", "1", 0),
    ("1 < 2 = 1", "1", 0),
    ("0 & 0 = 0", "0", 1),
    ("1 & 2 & 3", "1", 0),
    ("0 | 0 | 5", "5", 0),
    ("1 | 2 & 0", "1", 0),
    ("0 & 1 | 5", "5", 0),
    ("2 & 0 | 0", "0", 1),
    ("2 * abc : a.c", "6", 0),
    ("abc : a.c * 2", "6", 0),
    ("aab : a* : 2", "1", 0),
    ("aab : a* : 3", "0", 1),
    ("10 - ( 3 - 2 )", "9", 0),
    ("( 1 + 2 ) * 3", "9", 0),
    ("( ( 7 ) )", "7", 0),
    ("2 * ( 3 + 4 ) * 5", "70", 0),
    ("( 0 | 1 ) + 1", "2", 0),
    ("( length abc ) * 2", "6", 0),
    ("( 010 )", "010", 0),
];

/// What `|` and `&` give, and that the side that does not count is only read.
const CHOICES: &[(&str, &str, i32)] = &[
    ("5 | 6", "5", 0),
    ("'' | 6", "6", 0),
    ("-0 | 6", "6", 0),
    ("00 | 6", "6", 0),
    ("- | 6", "-", 0),
    ("0 | -0", "0", 1),
    ("'' | ''", "0", 1),
    ("0 | abc", "abc", 0),
    ("5 & 6", "5", 0),
    ("5 & 0", "0", 1),
    ("5 & ''", "0", 1),
    ("5 & -00", "0", 1),
    ("0 & 6", "0", 1),
    ("'' & 6", "0", 1),
    ("5 & abc", "5", 0),
    ("1 | 1 + a", "1", 0),
    ("0 & 1 + a", "0", 1),
    ("0 & 1 % 0", "0", 1),
    ("1 | abc : \\(a", "1", 0),
    ("1 | match abc \\(a", "1", 0),
    ("1 | substr abc 1 x", "1", 0),
    ("0 & length abc", "0", 1),
    ("0 & ( 1 / 0 ) | 5", "5", 0),
    ("1 | 0 & 1 / 0", "1", 0),
    ("0 | 0 & 1 / 0", "0", 1),
    ("1 | ( 0 | 1 / 0 )", "1", 0),
    ("1 | ( 1 | 1 / 0 ) + a", "1", 0),
    ("1 | 1 / 0 | 1 / 0", "1", 0),
    ("0 & ( 0 | 1 / 0 ) & 1 / 0", "0", 1),
    ("1 | 2 + 3 < 4 * 5", "1", 0),
];

/// Numbers are compared as numbers, and anything else octet by octet.
const COMPARISONS: &[(&str, &str, i32)] = &[
    ("2 < 10", "1", 0),
    ("2 <= 10", "1", 0),
    ("2 = 10", "0", 1),
    ("2 == 10", "0", 1),
    ("2 != 10", "1", 0),
    ("2 >= 10", "0", 1),
    ("2 > 10", "0", 1),
    ("10 < 2", "0", 1),
    ("10 <= 2", "0", 1),
    ("10 = 2", "0", 1),
    ("10 == 2", "0", 1),
    ("10 != 2", "1", 0),
    ("10 >= 2", "1", 0),
    ("10 > 2", "1", 0),
    ("7 < 007", "0", 1),
    ("7 <= 007", "1", 0),
    ("7 = 007", "1", 0),
    ("7 == 007", "1", 0),
    ("7 != 007", "0", 1),
    ("7 >= 007", "1", 0),
    ("7 > 007", "0", 1),
    ("b < a", "0", 1),
    ("b <= a", "0", 1),
    ("b = a", "0", 1),
    ("b == a", "0", 1),
    ("b != a", "1", 0),
    ("b >= a", "1", 0),
    ("b > a", "1", 0),
    ("2 < 10x", "0", 1),
    ("2 <= 10x", "0", 1),
    ("2 = 10x", "0", 1),
    ("2 == 10x", "0", 1),
    ("2 != 10x", "1", 0),
    ("2 >= 10x", "1", 0),
    ("2 > 10x", "1", 0),
    ("-0 = 0", "1", 0),
    ("-2 < -1", "1", 0),
    ("-10 < 9", "1", 0),
    ("- < 0", "1", 0),
    ("'' < a", "1", 0),
    ("a < ''", "0", 1),
    ("'' = ''", "1", 0),
    ("ab < abc", "1", 0),
    ("A < a", "1", 0),
    ("+1 = 1", "0", 1),
    ("1 = é", "0", 1),
    ("é > z", "1", 0),
    ("99999999999999999999 > 99999999999999999998", "1", 0),
    ("-99999999999999999999 < 1", "1", 0),
];

/// Signs, leading zeros and sizes.
const ARITHMETIC: &[(&str, &str, i32)] = &[
    ("-7 / 2", "-3", 0),
    ("7 % -3", "1", 0),
    ("-7 % -3", "-1", 0),
    ("-6 / 3", "-2", 0),
    ("0 / 5", "0", 1),
    ("0 * -5", "0", 1),
    ("0 / -5", "0", 1),
    ("-5 + 5", "0", 1),
    ("-0 + 0", "0", 1),
    ("2 - -3", "5", 0),
    ("-007 + 0", "-7", 0),
    ("007 * 1", "7", 0),
    ("1 - 5", "-4", 0),
    ("-3 % 3", "0", 1),
    ("9999999999999999 + 1", "10000000000000000", 0),
    ("10000000000000000 - 1", "9999999999999999", 0),
    ("10000000000000000 + 0", "10000000000000000", 0),
    ("-9999999999999999 - 1", "-10000000000000000", 0),
    (
        "10000000000000000 * 10000000000000000",
        "100000000000000000000000000000000",
        0,
    ),
    (
        "99999999999999999999999999999999 + 1",
        "100000000000000000000000000000000",
        0,
    ),
    (
        "100000000000000000000000000000000 + 7",
        "100000000000000000000000000000007",
        0,
    ),
    (
        "12345678901234567890123456789012345678901234567890 / 1234567890",
        "10000000001000000000100000000010000000001",
        0,
    ),
    (
        "12345678901234567890123456789012345678901234567890 % 1234567891",
        "320217990",
        0,
    ),
    (
        "-12345678901234567890 * 98765432109876543210",
        "-1219326311370217952237463801111263526900",
        0,
    ),
    ("9223372036854775807 + 1", "9223372036854775808", 0),
    ("-9223372036854775808 - 1", "-9223372036854775809", 0),
    ("18446744073709551616 / 4294967296", "4294967296", 0),
    ("1 - 100000000000000000000", "-99999999999999999999", 0),
    ("100000000000000000000 - 100000000000000000000", "0", 1),
];

/// Calls, and which operands are names.
const CALLS: &[(&str, &str, i32)] = &[
    ("length ''", "0", 1),
    ("length é", "2", 0),
    ("index '' a", "0", 1),
    ("index abc ''", "0", 1),
    ("index abc z", "0", 1),
    ("index abcdef dcb", "2", 0),
    ("index abcabc c", "3", 0),
    ("index éa a", "3", 0),
    ("substr abcdef 2 100", "bcdef", 0),
    ("substr abcdef 6 1", "f", 0),
    ("substr abcdef 6 2", "f", 0),
    ("substr abcdef 7 1", "", 1),
    ("substr abcdef -1 3", "", 1),
    ("substr abcdef 2 0", "", 1),
    ("substr abcdef 2 -1", "", 1),
    ("substr abcdef a 1", "", 1),
    ("substr abcdef 1 a", "", 1),
    ("substr abcdef 1 ''", "", 1),
    ("substr abcdef 02 03", "bcd", 0),
    ("substr abcdef 2 99999999999999999999", "bcdef", 0),
    ("substr abcdef 99999999999999999999 1", "", 1),
    ("substr '' 1 1", "", 1),
    ("substr 000 1 2", "00", 1),
    ("substr a-0b 2 2", "-0", 1),
    ("length 1 + 2", "3", 0),
    ("length ( 1 + 2 )", "1", 0),
    ("length length abc", "1", 0),
    ("length substr abcdef 2 3", "3", 0),
    ("length abc : a", "0", 1),
    ("index substr abcdef 2 3 c", "2", 0),
    ("substr abc 1 ( 1 + 1 )", "ab", 0),
    ("substr abc 1 + 1", "a", 0),
    ("substr match abc .. 1 1", "2", 0),
    ("match abc a.c", "3", 0),
    ("match abc abc : 1", "0", 1),
    ("match index abc c 3", "1", 0),
    ("length + +", "1", 0),
    ("+ 1 + 1", "2", 0),
    ("+ ( = + (", "1", 0),
    ("index + index + x", "5", 0),
    ("+ --", "--", 0),
    ("-- --", "--", 0),
    ("-- --help", "--help", 0),
    ("1 + + 2", "3", 0),
    ("*", "*", 0),
    (":", ":", 0),
    ("=", "=", 0),
    ("&", "&", 0),
    ("+ +", "+", 0),
    ("-5", "-5", 0),
    ("--5", "--5", 0),
    ("--x", "--x", 0),
    ("-help", "-help", 0),
];

/// How much a pattern matches at the start of the text.
const PATTERNS: &[(&str, &str, i32)] = &[
    ("abc : ^abc", "3", 0),
    ("abc : .*c", "3", 0),
    ("abc : x*", "0", 1),
    ("abc : ''", "0", 1),
    ("'' : ''", "0", 1),
    ("'' : a*", "0", 1),
    ("abc : abc$", "3", 0),
    ("abc : ab$", "0", 1),
    ("abc : b*", "0", 1),
    ("aaa : a\\{2\\}", "2", 0),
    ("aaa : a\\{1,\\}", "3", 0),
    ("aaa : a\\{,2\\}", "2", 0),
    ("abc : a\\|abc", "3", 0),
    ("abc : x\\|", "0", 1),
    ("aab : a\\+b", "3", 0),
    ("ab : c\\?a", "1", 0),
    ("*a : *a", "2", 0),
    ("abc : [[:alpha:]]*", "3", 0),
    ("a]b : []a]*", "2", 0),
    ("abc : [^c]*", "2", 0),
    ("a.c : a\\.c", "3", 0),
    ("abc : a\\.c", "0", 1),
    ("a^b : a^b", "3", 0),
    ("a$b : a$b", "3", 0),
    ("abc : \\babc\\b", "3", 0),
    ("abc : \\w*", "3", 0),
    ("éa : .", "1", 0),
    ("é : ..", "2", 0),
    ("010 : .*", "3", 0),
    ("0 : 0", "1", 0),
    ("abc : \\<ab", "2", 0),
    ("a+b : a+", "2", 0),
];

/// Expressions that are not complete, or that go on after their end.
const SYNTAX: &[(&str, &str)] = &[
    ("+", "syntax error: missing argument after '+'"),
    ("+ + +", "syntax error: missing argument after '+'"),
    ("1 |", "syntax error: missing argument after '|'"),
    ("1 *", "syntax error: missing argument after '*'"),
    ("1 + +", "syntax error: missing argument after '+'"),
    ("1 =", "syntax error: missing argument after '='"),
    ("a b +", "syntax error: unexpected argument 'b'"),
    ("length", "syntax error: missing argument after 'length'"),
    (
        "length length",
        "syntax error: missing argument after 'length'",
    ),
    (
        "length length length",
        "syntax error: missing argument after 'length'",
    ),
    ("match", "syntax error: missing argument after 'match'"),
    ("match a", "syntax error: missing argument after 'a'"),
    ("substr", "syntax error: missing argument after 'substr'"),
    ("substr a", "syntax error: missing argument after 'a'"),
    ("substr a 1", "syntax error: missing argument after '1'"),
    ("index", "syntax error: missing argument after 'index'"),
    ("index a", "syntax error: missing argument after 'a'"),
    ("index a b c", "syntax error: unexpected argument 'c'"),
    ("match a b c", "syntax error: unexpected argument 'c'"),
    ("substr a 1 2 3", "syntax error: unexpected argument '3'"),
    ("length a b", "syntax error: unexpected argument 'b'"),
    ("1 2 3", "syntax error: unexpected argument '2'"),
    ("* 1", "syntax error: unexpected argument '1'"),
    ("= 1", "syntax error: unexpected argument '1'"),
    ("-- -- --", "syntax error: unexpected argument '--'"),
    ("--help x", "syntax error: unexpected argument 'x'"),
    ("x --help", "syntax error: unexpected argument '--help'"),
    ("'' ''", "syntax error: unexpected argument ''"),
    ("1 ''", "syntax error: unexpected argument ''"),
    ("1 (", "syntax error: unexpected argument '('"),
    ("1 )", "syntax error: unexpected argument ')'"),
    ("1 match", "syntax error: unexpected argument 'match'"),
    ("( )", "syntax error: unexpected ')'"),
    ("(", "syntax error: missing argument after '('"),
    ("( ( 1", "syntax error: expecting ')' after '1'"),
    ("( ( 1 )", "syntax error: expecting ')' after ')'"),
    ("( 1 2", "syntax error: expecting ')' instead of '2'"),
    ("( 1 + 2", "syntax error: expecting ')' after '2'"),
    ("( 1 +", "syntax error: missing argument after '+'"),
    ("( 1 + )", "syntax error: unexpected ')'"),
    ("( 1 ) )", "syntax error: unexpected argument ')'"),
    ("( 1 ) 2", "syntax error: unexpected argument '2'"),
    ("( a ( b", "syntax error: expecting ')' instead of '('"),
    ("length )", "syntax error: unexpected ')'"),
    ("+ 1 2", "syntax error: unexpected argument '2'"),
    ("1 é", "syntax error: unexpected argument '\\303\\251'"),
    ("1 a'b", "syntax error: unexpected argument 'a\\'b'"),
    ("1 \\", "syntax error: unexpected argument '\\\\'"),
    ("1 | (", "syntax error: missing argument after '('"),
    ("0 & ( 1", "syntax error: expecting ')' after '1'"),
    ("1 | 1 2", "syntax error: unexpected argument '2'"),
    ("1 | 1 +", "syntax error: missing argument after '+'"),
    ("1 | substr a 1", "syntax error: missing argument after '1'"),
    ("1 | )", "syntax error: unexpected ')'"),
];

/// What a value is refused for, and which of two reasons comes first.
const FAILURES: &[(&str, &str)] = &[
    ("1 / a", "non-integer argument"),
    ("a / 0", "non-integer argument"),
    ("a * b", "non-integer argument"),
    ("- + 1", "non-integer argument"),
    ("'' + 1", "non-integer argument"),
    ("1 + ''", "non-integer argument"),
    ("1e3 + 1", "non-integer argument"),
    ("0x10 + 1", "non-integer argument"),
    ("1.5 + 1", "non-integer argument"),
    ("1 * 2x", "non-integer argument"),
    ("é + 1", "non-integer argument"),
    ("2 - - 3", "non-integer argument"),
    ("1 / 0 | 1", "division by zero"),
    ("0 | 1 / 0", "division by zero"),
    ("1 & 1 / 0", "division by zero"),
    ("0 & 1 | 1 / 0", "division by zero"),
    ("1 / -0", "division by zero"),
    ("1 % 00", "division by zero"),
    ("1 / 0 2", "division by zero"),
    ("1 2 / 0", "syntax error: unexpected argument '2'"),
    ("1 / 0 )", "division by zero"),
    ("( 1 / 0", "division by zero"),
    ("1 / 0 + )", "division by zero"),
    ("1 / 0 : (", "syntax error: missing argument after '('"),
    ("1 + a +", "non-integer argument"),
    ("abc + 1 x", "non-integer argument"),
    ("abc : \\(a x", "Unmatched ( or \\("),
    ("abc : a\\)", "Unmatched ) or \\)"),
    ("abc : [", "Invalid regular expression"),
    ("abc : a\\{2", "Unmatched \\{"),
    ("abc : a\\{3,2\\}", "Invalid content of \\{\\}"),
    ("abc : a\\{1a\\}", "Invalid content of \\{\\}"),
    ("abc : a\\", "Trailing backslash"),
    ("abc : [[:foo:]]", "Invalid character class name"),
    ("abc : [[.xx.]]", "Invalid collation character"),
    ("abc : a\\{99999\\}", "Regular expression too big"),
    ("match abc \\(a", "Unmatched ( or \\("),
    ("length match abc \\(a", "Unmatched ( or \\("),
];

/// AC-1. Promise class: normative compatibility vector (the values, messages
/// and exit codes are GNU's).
#[test]
fn frame_rows_match_gnu() {
    let mut rows = [values(FRAME_VALUES), refusals(FRAME_REFUSALS)].concat();
    rows.push(refuses(
        operands(&[b" 1", b"+", b"1"]),
        "non-integer argument",
    ));
    // Without an expression, GNU also says where to find help.
    for nothing in [operands(&[]), operands(&[b"--"])] {
        let mut row = refuses(nothing, "missing operand");
        row.stderr.push_str(HELP);
        rows.push(row);
    }
    check_rows("frame", rows);
}

/// AC-1 and AC-3. Promise class: normative compatibility vector (GNU's
/// grouping, and which side GNU evaluates).
#[test]
fn operators_match_gnu() {
    check_rows(
        "operators",
        [values(GROUPING), values(CHOICES), values(COMPARISONS)].concat(),
    );
}

/// AC-1. Promise class: normative compatibility vector (GNU's values). The long
/// product is checked against arithmetic: (10^n - 1)^2 is n - 1 nines, an
/// eight, n - 1 zeros and a one.
#[test]
fn numbers_and_calls_match_gnu() {
    const N: usize = 1000;
    let nines = "9".repeat(N);
    let square = format!("{}8{}1", &nines[1..], "0".repeat(N - 1));
    let mut rows = [values(ARITHMETIC), values(CALLS)].concat();
    rows.push(gives(
        words(&format!("{nines} * {nines}")),
        square.as_bytes(),
        0,
    ));
    rows.push(gives(
        words(&format!("{square} / {nines}")),
        nines.as_bytes(),
        0,
    ));
    // Octets that are not text, and a value of more than one line.
    rows.push(gives(operands(&[b"length", b"\xff\xfe"]), b"2", 0));
    rows.push(gives(operands(&[b"\xff"]), b"\xff", 0));
    rows.push(gives(
        operands(&[b"substr", b"\xc3\xa9", b"2", b"1"]),
        b"\xa9",
        0,
    ));
    rows.push(gives(operands(&[b"a\nb"]), b"a\nb", 0));
    rows.push(refuses(
        operands(&[b"\xff", b"+", b"1"]),
        "non-integer argument",
    ));
    check_rows("numbers and calls", rows);
}

/// AC-1. Promise class: normative compatibility vector (GNU's matches and
/// reasons).
#[test]
fn patterns_match_gnu() {
    let mut rows = values(PATTERNS);
    // A newline is an octet like any other.
    rows.push(gives(operands(&[b"a\nb", b":", b".*"]), b"3", 0));
    rows.push(gives(operands(&[b"a\nb", b":", b"a$"]), b"0", 1));
    rows.push(gives(operands(&[b"\xff", b":", b"."]), b"1", 0));
    check_rows("patterns", rows);
}

/// AC-1. Promise class: normative compatibility vector (GNU's messages).
#[test]
fn refusals_match_gnu() {
    let mut rows = [refusals(SYNTAX), refusals(FAILURES)].concat();
    let unexpected = |shown: &str| format!("syntax error: unexpected argument '{shown}'");
    rows.push(refuses(
        operands(&[b"1", b"a\nb \xff\x01\t"]),
        &unexpected("a\\nb \\377\\001\\t"),
    ));
    rows.push(refuses(
        operands(&[b"(", b"a b"]),
        "syntax error: expecting ')' after 'a b'",
    ));
    check_rows("refusals", rows);
}

/// AC-1 and AC-2. Promise class: normative compatibility vector (GNU's exit
/// codes). A value that cannot be written ends with 3, even if it is zero. A
/// refusal writes nothing to standard output.
#[test]
fn a_full_device_matches_gnu() {
    const FULL: &str = "expr: write error: No space left on device\n";
    let full = |expression: &str| Row {
        output: Full,
        code: 3,
        stdout: Vec::new(),
        stderr: FULL.to_owned(),
        ..gives(words(expression), b"", 0)
    };
    let refused = Row {
        output: Full,
        ..refuses(words("1 / 0"), "division by zero")
    };
    check_rows("a full device", vec![full("1 + 1"), full("0"), refused]);
}

/// The tool's own answers where they differ from GNU's. Promise class:
/// transition sentinel. A row goes red when its divergence is closed, and is
/// then replaced by GNU's answer, which stands beside it.
#[test]
fn each_divergence_is_as_stated() {
    let mut rows = refusals(&[
        // GNU prints the text that the group matched: `b`, an empty line and `a`.
        ("abc : a\\(.\\)c", "Groups are not supported"),
        ("abc : \\(x\\)", "Groups are not supported"),
        ("match abc \\(a\\).*", "Groups are not supported"),
        // GNU prints `ab`, and `Invalid back reference`.
        ("abab : \\(ab\\)\\1", "Back-references are not supported"),
        ("abc : \\1", "Back-references are not supported"),
        // GNU prints 0.
        ("abc : a\\{256\\}", "Regular expression too big"),
    ]);
    // GNU prints its help and its version.
    rows.extend(values(&[
        ("--help", "--help", 0),
        ("--h", "--h", 0),
        ("--version", "--version", 0),
    ]));
    // GNU is ended by SIGPIPE.
    rows.push(Row {
        output: Gone,
        code: 3,
        stdout: Vec::new(),
        stderr: "expr: write error: Broken pipe\n".to_owned(),
        ..gives(words("1 + 1"), b"", 0)
    });
    check_rows("divergences", rows);
}

/// AC-1, through `ken run`. Promise class: normative compatibility vector
/// (GNU's answers).
#[test]
fn ken_run_evaluates() {
    let none = String::new;
    let runs = [
        (
            ">\"$OUT\"",
            "3 + 4 * 2",
            (Some(0), "11\n".to_owned(), none()),
        ),
        (
            ">\"$OUT\"",
            "substr abc 0 2",
            (Some(1), "\n".to_owned(), none()),
        ),
        (
            ">\"$OUT\"",
            "7 / 0",
            (Some(2), none(), "expr: division by zero\n".to_owned()),
        ),
    ];
    std::thread::scope(|scope| {
        for (redirection, expression, expected) in runs {
            scope.spawn(move || {
                let seen = ken_run(redirection, expression);
                assert_eq!(seen, expected, "{expression} {redirection}");
            });
        }
    });
}

/// The tool's own answer for a closed standard output, through `ken run`.
/// Promise class: transition sentinel. It goes red when a write to a closed
/// output fails, and is then replaced by GNU's answer: `expr: write error: Bad
/// file descriptor`, exit 3.
#[test]
fn a_closed_output_is_as_stated() {
    let seen = ken_run(">&-", "1 + 1");
    assert_eq!(seen, (Some(0), String::new(), String::new()));
}

/// Runs the tool with standard output going where the shell's `redirection`
/// says. `$OUT` is the file that is read back.
fn ken_run(redirection: &str, expression: &str) -> (Option<i32>, String, String) {
    let out = tempfile::tempdir_in("/tmp").unwrap();
    let stdout = out.path().join("stdout");
    std::fs::write(&stdout, b"").unwrap();
    let started = Instant::now();
    let mut child = Command::new("/bin/sh")
        .args(["-c", &format!("exec \"$@\" {redirection}"), "sh"])
        .arg(env!("CARGO_BIN_EXE_ken"))
        .arg("run")
        .arg(tool())
        .arg("--")
        .args(words(expression).iter().map(|word| OsStr::from_bytes(word)))
        .env("OUT", &stdout)
        .env_remove("RUST_MIN_STACK")
        .stdin(Stdio::null())
        .stderr(std::fs::File::create(out.path().join("stderr")).unwrap())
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
