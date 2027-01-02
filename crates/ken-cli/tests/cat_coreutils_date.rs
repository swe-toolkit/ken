//! APP-COREUTILS-DATE: `examples/date/date.ken.md`, checked and run.
//!
//! The expected text is what GNU coreutils 9.7 `date` printed with `LC_ALL=C`
//! and `TZ=UTC0` for the same arguments, recorded as constants. Where the tool
//! diverges, the row says what GNU does.
//!
//! Nearly all the time of a `ken run` of this tool, about a minute, goes to
//! checking the calendar package's proofs. So a test here checks the tool
//! once, forks, and runs the checked program in one child for each row, with
//! the library function behind `ken run` and a capturing host. The last three
//! tests go through `ken run` itself.
#![cfg(target_os = "linux")]

use std::fs::File;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use ken_elaborator::modules::{discover_source_path, SourcePathKind};
use ken_elaborator::{ElabEnv, ElabResult};

// A run took 131 to 164 s, checking included, on a machine with twice as many
// running jobs as cores, and about 60 s of processor time. The watchdog leaves
// room for a shared CI runner.
const RUN: Duration = Duration::from_secs(600);

// One row in a forked child, without the checking. On that machine a row took
// 1 to 6 s on average.
const ROW: Duration = Duration::from_secs(120);

// The stack `ken run` gives its elaboration and evaluation thread
// (`CLI_ELABORATION_STACK_BYTES` in ken-cli's main.rs). Stated so that these
// rows run on what the command runs on, not on the harness's default.
const STACK: usize = 256 * 1024 * 1024;

const TRY: &str = "Try 'date --help' for more information.\n";
const HELP: &str = "\
usage: date [OPTION]... [+FORMAT]
Print the current time in UTC, in the form of FORMAT.

  -d, --date=@SECONDS   print this time: seconds since 1970, with
                        an optional sign and fraction
  -I, --iso-8601[=FMT]  print the form of ISO 8601, up to FMT:
                        date (the default), hours, minutes, seconds
                        or ns
  -R, --rfc-email, --rfc-822, --rfc-2822
                        print the form used in email
  -u, --uct, --utc, --universal
                        print UTC whatever TZ says
      --help            print this text
      --version         print the tool's name";
const TWO_FORMS: &str = "date: multiple output formats specified\n";

fn tool() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/date/date.ken.md")
}

/// One run: its arguments, the value of `TZ`, whether `POSIXLY_CORRECT` is set, the host
/// clock in nanoseconds, and what it must print and return.
struct Row {
    name: String,
    args: Vec<String>,
    tz: Option<&'static str>,
    posix: bool,
    clock: i128,
    code: i32,
    stdout: String,
    stderr: String,
}

fn row(name: &str, args: &[&str]) -> Row {
    Row {
        name: name.to_owned(),
        args: args.iter().map(|arg| (*arg).to_owned()).collect(),
        tz: Some("UTC0"),
        posix: false,
        clock: 0,
        code: 0,
        stdout: String::new(),
        stderr: String::new(),
    }
}

impl Row {
    fn prints(mut self, line: &str) -> Row {
        self.stdout = format!("{line}\n");
        self
    }

    fn fails(mut self, stderr: &str) -> Row {
        self.code = 1;
        self.stderr = stderr.to_owned();
        self
    }

    fn tz(mut self, tz: Option<&'static str>) -> Row {
        self.tz = tz;
        self
    }

    fn posix(mut self) -> Row {
        self.posix = true;
        self
    }

    fn clock(mut self, nanoseconds: i128) -> Row {
        self.clock = nanoseconds;
        self
    }
}

#[path = "support/checked_both_ways.rs"]
mod checked_both_ways;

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

/// Runs `main` of the checked program for `row` and stores what it printed and
/// returned in `out`.
fn run_row(program: Program, row: &Row, out: &Path) -> Result<(), String> {
    let (env, results) = program;
    let arguments: Vec<Vec<u8>> = row
        .args
        .iter()
        .map(|arg| arg.clone().into_bytes())
        .collect();
    let mut environment = vec![(b"LC_ALL".to_vec(), b"C".to_vec())];
    if let Some(tz) = row.tz {
        environment.push((b"TZ".to_vec(), tz.as_bytes().to_vec()));
    }
    if row.posix {
        environment.push((b"POSIXLY_CORRECT".to_vec(), Vec::new()));
    }
    let mut host = ken_interp::CaptureHost::new(Vec::new());
    host.set_fixed_clock(row.clock);
    let seen = ken_cli::run_elaborated_program_effect_observation(
        env,
        results,
        &arguments,
        &environment,
        b"/",
        &mut host,
    )
    .map_err(|error| format!("run error: {error:?}"))?;
    if let Some(error) = seen.terminal_error {
        return Err(format!("terminal error: {error:?}"));
    }
    let save = |name: &str, bytes: &[u8]| {
        std::fs::write(out.join(name), bytes).map_err(|error| format!("save {name}: {error}"))
    };
    save("stdout", &seen.stdout)?;
    save("stderr", &seen.stderr)?;
    save("code", seen.exit_status.to_string().as_bytes())
}

/// Checks the tool once, runs every row in its own child process, and fails
/// with all the rows that differ.
fn check_rows(rows: Vec<Row>) {
    let worker = std::thread::Builder::new()
        .stack_size(STACK)
        .spawn(move || differing_rows(&rows, checked_tool()))
        .unwrap();
    let failures = worker.join().expect("the row runner finished");
    assert!(failures.is_empty(), "\n{}", failures.join("\n"));
}

/// The same with the tool checked from source and with saved modules
/// (`LANG-RUN-LOADS-SAVED-MODULES`, AC-1).
fn check_rows_both_ways(rows: Vec<Row>) {
    let worker = std::thread::Builder::new()
        .stack_size(STACK)
        .spawn(move || {
            let programs = checked_both_ways::checked_both_ways(&tool());
            programs.map(|(way, program)| (way, differing_rows(&rows, program)))
        })
        .unwrap();
    for (way, failures) in worker.join().expect("the row runner finished") {
        assert!(failures.is_empty(), "{way}:\n{}", failures.join("\n"));
    }
}

fn differing_rows(rows: &[Row], program: Program) -> Vec<String> {
    let started = Instant::now();
    let mut failures = Vec::new();
    for row in rows {
        let dir = tempfile::tempdir_in("/tmp").unwrap();
        // SAFETY: the child runs only the interpreter with a capturing host,
        // which starts no thread and takes neither the harness's locks nor its
        // output streams. It leaves through `_exit`, so it never returns into
        // the harness. glibc keeps the allocator usable in a forked child.
        let child = unsafe { libc::fork() };
        assert!(child >= 0, "fork: {}", std::io::Error::last_os_error());
        if child == 0 {
            let ran = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                run_row(program, row, dir.path())
            }));
            if let Ok(Err(error)) = &ran {
                let _ = std::fs::write(dir.path().join("error"), error);
            }
            // SAFETY: `_exit` ends the child at once, without unwinding.
            unsafe { libc::_exit(if matches!(ran, Ok(Ok(()))) { 0 } else { 1 }) };
        }
        let ended = wait_for(child);
        let read = |name: &str| {
            std::fs::read(dir.path().join(name))
                .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
                .unwrap_or_else(|_| "nothing".to_owned())
        };
        if ended != Some(0) {
            let name = &row.name;
            failures.push(format!(
                "{name}: the child ended with {ended:?}: {}",
                read("error")
            ));
            continue;
        }
        let expected = (row.code.to_string(), row.stdout.clone(), row.stderr.clone());
        let seen = (read("code"), read("stdout"), read("stderr"));
        if seen != expected {
            let (name, args) = (&row.name, &row.args);
            failures.push(format!(
                "{name}: {args:?}\n  printed  {seen:?}\n  expected {expected:?}"
            ));
        }
    }
    eprintln!("date with {} rows: {:?}", rows.len(), started.elapsed());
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

/// Promise class: normative compatibility vector (GNU's bytes for each form).
#[test]
fn each_form_matches_gnu() {
    let leap = "@951782400";
    let fraction = "@951786305.0123";
    check_rows_both_ways(vec![
        row("no form", &["-d", leap]).prints("Tue Feb 29 00:00:00 UTC 2000"),
        row("-R", &["-d", leap, "-R"]).prints("Tue, 29 Feb 2000 00:00:00 +0000"),
        row("--rfc-email", &["--rfc-email", "-d", leap]).prints("Tue, 29 Feb 2000 00:00:00 +0000"),
        row("-I", &["-d", leap, "-I"]).prints("2000-02-29"),
        row("-Idate", &["-d", leap, "-Idate"]).prints("2000-02-29"),
        row("-Ihours", &["-d", leap, "-Ihours"]).prints("2000-02-29T00+00:00"),
        row("-Iminutes", &["-d", leap, "-Iminutes"]).prints("2000-02-29T00:00+00:00"),
        row("-Iseconds", &["-d", leap, "-Iseconds"]).prints("2000-02-29T00:00:00+00:00"),
        row("--iso-8601=seconds", &["-d", leap, "--iso-8601=seconds"])
            .prints("2000-02-29T00:00:00+00:00"),
        row("-Ins", &["-d", leap, "-Ins"]).prints("2000-02-29T00:00:00,000000000+00:00"),
        // A time whose hour, minute and second differ, and shortened names.
        row("--iso-8601", &["--iso-8601", "-d", fraction]).prints("2000-02-29"),
        row("-Ih", &["-d", fraction, "-Ih"]).prints("2000-02-29T01+00:00"),
        row("-uIm", &["-d", fraction, "-uIm"]).prints("2000-02-29T01:05+00:00"),
        row("--iso-8601=n", &["-d", fraction, "--iso-8601=n"])
            .prints("2000-02-29T01:05:05,012300000+00:00"),
        row("-Rud", &["-Rud", fraction]).prints("Tue, 29 Feb 2000 01:05:05 +0000"),
        row("a year below 1000", &["-d", "@-62006468155"]).prints("Thu Feb  3 13:04:05 UTC 0005"),
        row("two forms", &["-d", leap, "-R", "-I"]).fails(TWO_FORMS),
        row("a form twice", &["-d", leap, "-R", "-R"]).fails(TWO_FORMS),
        row("a form and a format", &["-d", leap, "+%s", "-R"]).fails(TWO_FORMS),
    ]);
}

/// Promise class: normative compatibility vector (what `-d` accepts, and
/// GNU's text and exit code for what it does not).
#[test]
fn each_operand_matches_gnu() {
    let leap = "@951782400";
    let invalid = |operand: &str| {
        row(&format!("-d {operand}"), &["-d", operand])
            .fails(&format!("date: invalid date '{operand}'\n"))
    };
    let count = |operand: &str, printed: &str| {
        row(&format!("-d {operand}"), &["-d", operand, "+%s.%N"]).prints(printed)
    };
    let extra = |operand: &str| {
        format!("date: extra operand '{operand}'\nTry 'date --help' for more information.\n")
    };
    let lacks_plus = |operand: &str| {
        format!(
            "date: the argument '{operand}' lacks a leading '+';\n\
             when using an option to specify date(s), any non-option\n\
             argument must be a format string beginning with '+'\n\
             Try 'date --help' for more information.\n"
        )
    };
    check_rows(vec![
        invalid("@1."),
        invalid("@.5"),
        invalid("@"),
        invalid("@x"),
        invalid("@5x"),
        invalid("@-"),
        invalid("@1.5.5"),
        row("an operand GNU quotes", &["-d", "@it's\n\\é"])
            .fails("date: invalid date '@it\\'s\\n\\\\\\303\\251'\n"),
        count("@-1.5", "-2.500000000"),
        count("@-1.0", "-1.000000000"),
        count("@+5", "5.000000000"),
        count("@00012.25", "12.250000000"),
        // Digits past the ninth only round a negative time down.
        count("@1.9999999999", "1.999999999"),
        count("@-1.0000000001", "-2.999999999"),
        count("@-1.9999999999", "-2.000000000"),
        // The first and the last second.
        count("@-62167219200", "-62167219200.000000000"),
        count("@253402300799.999999999", "253402300799.999999999"),
        row(
            "the last -d wins",
            &["-d", "x", "--date=@1", "--date", "@2", "-ud@3", "+%s"],
        )
        .prints("3"),
        row("an option after the format", &["-d", leap, "+%T", "-u"])
            .tz(Some("EST5"))
            .prints("00:00:00"),
        row("-- ends the options", &["-d", leap, "--", "+%T"]).prints("00:00:00"),
        row("an option after --", &["-d", leap, "+%T", "--", "-u"]).fails(&extra("-u")),
        row("a second operand", &["-d", leap, "+%T", "+%T"]).fails(&extra("+%T")),
        row("no plus", &["-d", leap, "x"]).fails(&lacks_plus("x")),
        row("a lone dash", &["-d", leap, "-"]).fails(&lacks_plus("-")),
        row("an empty format", &["-d", leap, "+"]).prints(""),
        // An operand error comes before a bad date, and a bad date before a
        // refused directive.
        row("a bad date and no plus", &["-d", "@x", "y"]).fails(&lacks_plus("y")),
        row("a bad date and %q", &["-d", "@x", "+%q"]).fails("date: invalid date '@x'\n"),
        // The clock, with no -d. 2026-12-22 and half a second before 1970.
        row("the clock", &["+%F %s.%N"])
            .clock(1_797_940_406_000_000_001)
            .prints("2026-12-22 1797940406.000000001"),
        row("the clock before 1970", &["+%F %s.%N"])
            .clock(-500_000_000)
            .prints("1969-12-31 -1.500000000"),
    ]);
}

// The flags and widths that every directive is printed with, in the order of
// the texts in the tables below.
const PREFIXES: [&str; 10] = ["", "-", "_", "0", "^", "#", "12", "_12", "012", "-12"];

// GNU's output for `%`, each of PREFIXES, and the directive, joined by `|`:
// at @951786305.0123, 2000-02-29 01:05:05.0123, a Tuesday,
const MORNING: [(&str, &str); 39] = [
    ("a", "Tue|Tue|Tue|Tue|TUE|TUE|         Tue|         Tue|000000000Tue|Tue"),
    ("A", "Tuesday|Tuesday|Tuesday|Tuesday|TUESDAY|TUESDAY|     Tuesday|     Tuesday|00000Tuesday|Tuesday"),
    ("b", "Feb|Feb|Feb|Feb|FEB|FEB|         Feb|         Feb|000000000Feb|Feb"),
    ("B", "February|February|February|February|FEBRUARY|FEBRUARY|    February|    February|0000February|February"),
    ("c", "Tue Feb 29 01:05:05 2000|Tue Feb 29 01:05:05 2000|Tue Feb 29 01:05:05 2000|Tue Feb 29 01:05:05 2000|TUE FEB 29 01:05:05 2000|Tue Feb 29 01:05:05 2000|Tue Feb 29 01:05:05 2000|Tue Feb 29 01:05:05 2000|Tue Feb 29 01:05:05 2000|Tue Feb 29 01:05:05 2000"),
    ("C", "20|20|20|20|20|20|000000000020|          20|000000000020|20"),
    ("d", "29|29|29|29|29|29|000000000029|          29|000000000029|29"),
    ("D", "02/29/00|02/29/0|02/29/ 0|02/29/00|02/29/00|02/29/00|    02/29/00|    02/29/ 0|000002/29/00|02/29/0"),
    ("e", "29|29|29|29|29|29|          29|          29|000000000029|29"),
    ("F", "2000-02-29|2000-02-29|2000-02-29|2000-02-29|2000-02-29|2000-02-29|002000-02-29|  2000-02-29|002000-02-29|2000-02-29"),
    ("h", "Feb|Feb|Feb|Feb|FEB|FEB|         Feb|         Feb|000000000Feb|Feb"),
    ("H", "01|1| 1|01|01|01|000000000001|           1|000000000001|1"),
    ("I", "01|1| 1|01|01|01|000000000001|           1|000000000001|1"),
    ("j", "060|60| 60|060|060|060|000000000060|          60|000000000060|60"),
    ("k", " 1|1| 1|01| 1| 1|           1|           1|000000000001|1"),
    ("l", " 1|1| 1|01| 1| 1|           1|           1|000000000001|1"),
    ("m", "02|2| 2|02|02|02|000000000002|           2|000000000002|2"),
    ("M", "05|5| 5|05|05|05|000000000005|           5|000000000005|5"),
    ("n", "\n|\n|\n|\n|\n|\n|           \n|           \n|00000000000\n|\n"),
    ("N", "012300000|012300000|0123     |012300000|012300000|012300000|012300000000|0123        |012300000000|0123"),
    ("p", "AM|AM|AM|AM|AM|am|          AM|          AM|0000000000AM|AM"),
    ("P", "am|am|am|am|am|am|          am|          am|0000000000am|am"),
    ("r", "01:05:05 AM|01:05:05 AM|01:05:05 AM|01:05:05 AM|01:05:05 AM|01:05:05 AM| 01:05:05 AM| 01:05:05 AM|001:05:05 AM|01:05:05 AM"),
    ("R", "01:05|01:05|01:05|01:05|01:05|01:05|       01:05|       01:05|000000001:05|01:05"),
    ("s", "951786305|951786305|951786305|951786305|951786305|951786305|000951786305|   951786305|000951786305|951786305"),
    ("S", "05|5| 5|05|05|05|000000000005|           5|000000000005|5"),
    ("t", "\t|\t|\t|\t|\t|\t|           \t|           \t|00000000000\t|\t"),
    ("T", "01:05:05|01:05:05|01:05:05|01:05:05|01:05:05|01:05:05|    01:05:05|    01:05:05|000001:05:05|01:05:05"),
    ("u", "2|2|2|2|2|2|000000000002|           2|000000000002|2"),
    ("w", "2|2|2|2|2|2|000000000002|           2|000000000002|2"),
    ("x", "02/29/00|02/29/00|02/29/00|02/29/00|02/29/00|02/29/00|    02/29/00|    02/29/00|000002/29/00|02/29/00"),
    ("X", "01:05:05|01:05:05|01:05:05|01:05:05|01:05:05|01:05:05|    01:05:05|    01:05:05|000001:05:05|01:05:05"),
    ("y", "00|0| 0|00|00|00|000000000000|           0|000000000000|0"),
    ("Y", "2000|2000|2000|2000|2000|2000|000000002000|        2000|000000002000|2000"),
    ("z", "+0000|+0|   +0|+0000|+0000|+0000|+00000000000|          +0|+00000000000|+0"),
    ("Z", "UTC|UTC|UTC|UTC|UTC|utc|         UTC|         UTC|000000000UTC|UTC"),
    (":z", "+00:00|+0:00| +0:00|+00:00|+00:00|+00:00|+00000000:00|       +0:00|+00000000:00|+0:00"),
    ("::z", "+00:00:00|+0:00:00| +0:00:00|+00:00:00|+00:00:00|+00:00:00|+00000:00:00|    +0:00:00|+00000:00:00|+0:00:00"),
    (":::z", "+00|+0| +0|+00|+00|+00|+00000000000|          +0|+00000000000|+0"),
];

// and at @-62006468155, 0005-02-03 13:04:05, a Thursday.
const YEAR_FIVE: [(&str, &str); 39] = [
    ("a", "Thu|Thu|Thu|Thu|THU|THU|         Thu|         Thu|000000000Thu|Thu"),
    ("A", "Thursday|Thursday|Thursday|Thursday|THURSDAY|THURSDAY|    Thursday|    Thursday|0000Thursday|Thursday"),
    ("b", "Feb|Feb|Feb|Feb|FEB|FEB|         Feb|         Feb|000000000Feb|Feb"),
    ("B", "February|February|February|February|FEBRUARY|FEBRUARY|    February|    February|0000February|February"),
    ("c", "Thu Feb  3 13:04:05 5|Thu Feb  3 13:04:05 5|Thu Feb  3 13:04:05 5|Thu Feb  3 13:04:05 5|THU FEB  3 13:04:05 5|Thu Feb  3 13:04:05 5|Thu Feb  3 13:04:05 5|Thu Feb  3 13:04:05 5|Thu Feb  3 13:04:05 5|Thu Feb  3 13:04:05 5"),
    ("C", "00|0| 0|00|00|00|000000000000|           0|000000000000|0"),
    ("d", "03|3| 3|03|03|03|000000000003|           3|000000000003|3"),
    ("D", "02/03/05|02/03/5|02/03/ 5|02/03/05|02/03/05|02/03/05|    02/03/05|    02/03/ 5|000002/03/05|02/03/5"),
    ("e", " 3|3| 3|03| 3| 3|           3|           3|000000000003|3"),
    ("F", "0005-02-03|5-02-03|5-02-03|5-02-03|0005-02-03|0005-02-03|000005-02-03|     5-02-03|000005-02-03|5-02-03"),
    ("h", "Feb|Feb|Feb|Feb|FEB|FEB|         Feb|         Feb|000000000Feb|Feb"),
    ("H", "13|13|13|13|13|13|000000000013|          13|000000000013|13"),
    ("I", "01|1| 1|01|01|01|000000000001|           1|000000000001|1"),
    ("j", "034|34| 34|034|034|034|000000000034|          34|000000000034|34"),
    ("k", "13|13|13|13|13|13|          13|          13|000000000013|13"),
    ("l", " 1|1| 1|01| 1| 1|           1|           1|000000000001|1"),
    ("m", "02|2| 2|02|02|02|000000000002|           2|000000000002|2"),
    ("M", "04|4| 4|04|04|04|000000000004|           4|000000000004|4"),
    ("n", "\n|\n|\n|\n|\n|\n|           \n|           \n|00000000000\n|\n"),
    ("N", "000000000|000000000|0        |000000000|000000000|000000000|000000000000|0           |000000000000|0"),
    ("p", "PM|PM|PM|PM|PM|pm|          PM|          PM|0000000000PM|PM"),
    ("P", "pm|pm|pm|pm|pm|pm|          pm|          pm|0000000000pm|pm"),
    ("r", "01:04:05 PM|01:04:05 PM|01:04:05 PM|01:04:05 PM|01:04:05 PM|01:04:05 PM| 01:04:05 PM| 01:04:05 PM|001:04:05 PM|01:04:05 PM"),
    ("R", "13:04|13:04|13:04|13:04|13:04|13:04|       13:04|       13:04|000000013:04|13:04"),
    ("s", "-62006468155|-62006468155|-62006468155|-62006468155|-62006468155|-62006468155|-62006468155|-62006468155|-62006468155|-62006468155"),
    ("S", "05|5| 5|05|05|05|000000000005|           5|000000000005|5"),
    ("t", "\t|\t|\t|\t|\t|\t|           \t|           \t|00000000000\t|\t"),
    ("T", "13:04:05|13:04:05|13:04:05|13:04:05|13:04:05|13:04:05|    13:04:05|    13:04:05|000013:04:05|13:04:05"),
    ("u", "4|4|4|4|4|4|000000000004|           4|000000000004|4"),
    ("w", "4|4|4|4|4|4|000000000004|           4|000000000004|4"),
    ("x", "02/03/05|02/03/05|02/03/05|02/03/05|02/03/05|02/03/05|    02/03/05|    02/03/05|000002/03/05|02/03/05"),
    ("X", "13:04:05|13:04:05|13:04:05|13:04:05|13:04:05|13:04:05|    13:04:05|    13:04:05|000013:04:05|13:04:05"),
    ("y", "05|5| 5|05|05|05|000000000005|           5|000000000005|5"),
    ("Y", "0005|5|   5|0005|0005|0005|000000000005|           5|000000000005|5"),
    ("z", "+0000|+0|   +0|+0000|+0000|+0000|+00000000000|          +0|+00000000000|+0"),
    ("Z", "UTC|UTC|UTC|UTC|UTC|utc|         UTC|         UTC|000000000UTC|UTC"),
    (":z", "+00:00|+0:00| +0:00|+00:00|+00:00|+00:00|+00000000:00|       +0:00|+00000000:00|+0:00"),
    ("::z", "+00:00:00|+0:00:00| +0:00:00|+00:00:00|+00:00:00|+00:00:00|+00000:00:00|    +0:00:00|+00000:00:00|+0:00:00"),
    (":::z", "+00|+0| +0|+00|+00|+00|+00000000000|          +0|+00000000000|+0"),
];

// Rows of the frame at @951786305.0123, and combinations of flags.
const PADDED: [(&str, &str); 56] = [
    ("%-m", "2"),
    ("%_H", " 1"),
    ("%5S", "00005"),
    ("%3N", "012"),
    ("%-N", "012300000"),
    ("%_5N", "0123 "),
    ("%10s", "0951786305"),
    ("%10a", "       Tue"),
    ("%010a", "0000000Tue"),
    ("%12T", "    01:05:05"),
    ("%^b", "FEB"),
    ("%#p", "am"),
    ("%5%", "   %5%"),
    ("%5Q", "  %5Q"),
    ("%f", "%f"),
    ("%-5f", "%-5f"),
    ("%_5f", " %_5f"),
    ("%05f", "0%05f"),
    ("%^5f", " %^5F"),
    ("%#5f", " %#5f"),
    ("%.3S", "%.3S"),
    ("%5%Y", "   %52000"),
    ("%:", "%:"),
    ("%5:Y", "  %5:Y"),
    ("%:%", "%:%"),
    ("%::::z", "%::::z"),
    ("%5::::z", "%5::::z"),
    ("%^:q", "%^:q"),
    ("%é", "%é"),
    ("%5é", "  %5é"),
    ("%%", "%"),
    ("%%%", "%%"),
    ("%1H", "1"),
    ("%1Y", "2000"),
    ("%3e", " 29"),
    ("%-_e", "29"),
    ("%_-e", "29"),
    ("%_0e", "29"),
    ("%-05e", "00029"),
    ("%^#a", "TUE"),
    ("%#^p", "am"),
    ("%^p", "AM"),
    ("%#^c", "TUE FEB 29 01:05:05 2000"),
    ("%0-N", "0123"),
    ("%-0N", "012300000"),
    ("%-_3N", "012"),
    ("%1N", "0"),
    ("%11N", "01230000000"),
    ("%_11N", "0123       "),
    ("%5:z", "+0:00"),
    ("%9::z", "+00:00:00"),
    ("%_7z", "     +0"),
    ("%14F", "00002000-02-29"),
    ("%_14F", "    2000-02-29"),
    ("%9F", "2000-02-29"),
    ("%", "%"),
];

/// One format holding every entry of a table, and GNU's output for it. The
/// entries are joined by LF and US, which no entry prints together.
fn table_row(name: &str, time: &str, table: &[(&str, &str)]) -> Row {
    let formats: Vec<&str> = table.iter().map(|(format, _)| *format).collect();
    let printed: Vec<&str> = table.iter().map(|(_, printed)| *printed).collect();
    let separator = "\n\u{1f}";
    row(
        name,
        &["-d", time, &format!("+{}", formats.join(separator))],
    )
    .prints(&printed.join(separator))
}

/// Promise class: normative compatibility vector (GNU's bytes for each
/// directive with each flag and a width).
#[test]
fn each_directive_matches_gnu() {
    let mut rows = Vec::new();
    for (time, table) in [("@951786305.0123", &MORNING), ("@-62006468155", &YEAR_FIVE)] {
        // One row for each directive, so a failure names it.
        for (directive, printed) in table {
            let formats: Vec<String> = PREFIXES
                .iter()
                .map(|prefix| format!("%{prefix}{directive}"))
                .collect();
            let name = format!("%{directive} at {time}");
            rows.push(
                row(&name, &["-d", time, &format!("+{}", formats.join("|"))]).prints(printed),
            );
        }
    }
    rows.push(table_row("padded", "@951786305.0123", &PADDED));
    rows.push(row("noon and midnight", &["-d", "@43200", "+%I %l %p"]).prints("12 12 PM"));
    rows.push(row("an unfinished width", &["-d", "@0", "+a%5"]).prints("a   %5"));
    rows.push(row("an unfinished flag", &["-d", "@0", "+%-"]).prints("%-"));
    rows.push(row("midnight", &["-d", "@0", "+%I %l %p %k"]).prints("12 12 AM  0"));
    // 1970-01-04 was a Sunday, which %u and %w number differently.
    rows.push(row("a Sunday", &["-d", "@259200", "+%a %u %w"]).prints("Sun 7 0"));
    rows.push(row("a negative count", &["-d", "@-5", "+%6s|%_6s|%-6s"]).prints("-00005|    -5|-5"));
    check_rows(rows);
}

/// Promise class: normative compatibility vector. MEASURED: shortened and joined options, and
/// GNU's text for what is wrong with one. CLAIMED: options are read as GNU reads them. THE GAP:
/// the options that the tool refuses, which are in the next test.
#[test]
fn options_match_gnu() {
    let time = "@951782400";
    let wrong = |args: &[&str], problem: &str| {
        row(&args.join(" "), args).fails(&format!("date: {problem}\n{TRY}"))
    };
    let words = "Valid arguments are:\n  - 'hours'\n  - 'minutes'\n  - 'date'\n  - 'seconds'\n  \
                 - 'ns'";
    let (email, standard) = (
        "Tue, 29 Feb 2000 00:00:00 +0000",
        "Tue Feb 29 00:00:00 UTC 2000",
    );
    check_rows(vec![
        // A short start that fits several names of one option.
        row("--u", &["--u", "-d", time])
            .tz(Some("EST5"))
            .prints(standard),
        row("--uct", &["--uct", "-d", time])
            .tz(Some("EST5"))
            .prints(standard),
        row("--da --rfc-e", &["--da", time, "--rfc-e"]).prints(email),
        row("--rfc-822", &["--rfc-822", "--dat=@951782400"]).prints(email),
        row("--rfc-2822", &["--rfc-28", "-d", time]).prints(email),
        row("--iso=s", &["--iso=s", "-d", time]).prints("2000-02-29T00:00:00+00:00"),
        wrong(
            &["--r"],
            "option '--r' is ambiguous; possibilities: '--reference' '--resolution' \
             '--rfc-email' '--rfc-822' '--rfc-2822' '--rfc-3339'",
        ),
        // Of the first option that fits, only the first name is listed.
        wrong(
            &["--rfc"],
            "option '--rfc' is ambiguous; possibilities: '--rfc-email' '--rfc-3339'",
        ),
        wrong(
            &["--=x"],
            "option '--=x' is ambiguous; possibilities: '--date' '--debug' '--file' \
             '--iso-8601' '--reference' '--resolution' '--rfc-email' '--rfc-822' '--rfc-2822' \
             '--rfc-3339' '--set' '--uct' '--utc' '--universal' '--help' '--version'",
        ),
        wrong(&["--u=1"], "option '--uct' doesn't allow an argument"),
        wrong(&["--nope"], "unrecognized option '--nope'"),
        wrong(&["-ux"], "invalid option -- 'x'"),
        wrong(&["-ud"], "option requires an argument -- 'd'"),
        wrong(&["--dat"], "option '--date' requires an argument"),
        wrong(
            &["-Ifoo", "-Q"],
            &format!("invalid argument 'foo' for '--iso-8601'\n{words}"),
        ),
        wrong(
            &["--iso-8601="],
            &format!("ambiguous argument '' for '--iso-8601'\n{words}"),
        ),
        // A wrong word comes before the second form, and that before a bad date.
        wrong(
            &["-R", "-I="],
            &format!("invalid argument '=' for '--iso-8601'\n{words}"),
        ),
        row("a bad date and two forms", &["-d", "x", "-R", "-I"]).fails(TWO_FORMS),
        // With POSIXLY_CORRECT the first operand ends the options.
        wrong(&["-d", time, "+%Y", "-u"], "extra operand '-u'").posix(),
        row("options first", &["-d", time, "-u", "+%Y"])
            .posix()
            .prints("2000"),
    ]);
}

/// Promise class: normative compatibility vector (the tool's own text and exit
/// code where it diverges from GNU). Each comment says what GNU does.
#[test]
fn each_divergence_is_an_error() {
    let time = "@951782400";
    let unsupported = |directives: &[&str]| -> String {
        directives
            .iter()
            .map(|directive| format!("date: unsupported directive '{directive}'\n"))
            .collect()
    };
    let out_of_range = |time: &str| format!("date: time '{time}' is out of range\n");
    let zone =
        |name: &str| format!("date: unsupported time zone TZ='{name}'; use -u to print UTC\n");
    let refused = |args: &[&str], option: &str| {
        row(&args.join(" "), args).fails(&format!("date: unsupported option '{option}'\n"))
    };
    let standard = "Tue Feb 29 00:00:00 UTC 2000";
    check_rows(vec![
        // GNU prints Mon Feb 28 19:00:00 EST 2000.
        row("TZ=EST5", &["-d", time])
            .tz(Some("EST5"))
            .fails(&zone("EST5")),
        // GNU prints Mon Feb 28 23:00:00 UTC 2000: the zone west by an hour.
        row("TZ=UTC1", &["-d", time])
            .tz(Some("UTC1"))
            .fails(&zone("UTC1")),
        row("TZ=EST5 -u", &["-u", "-d", time])
            .tz(Some("EST5"))
            .prints(standard),
        row("TZ=EST5 --utc", &["--utc", "-d", time])
            .tz(Some("EST5"))
            .prints(standard),
        row("TZ=EST5 --universal", &["--universal", "-d", time])
            .tz(Some("EST5"))
            .prints(standard),
        row("TZ=UTC", &["-d", time])
            .tz(Some("UTC"))
            .prints(standard),
        // GNU names this zone Universal instead of UTC.
        row("TZ empty", &["-d", time]).tz(Some("")).prints(standard),
        row("TZ unset", &["-d", time]).tz(None).prints(standard),
        // GNU gives each of these a meaning. Every one in a format is named,
        // and the rest of the format is not printed.
        row(
            "refused directives",
            &["-d", time, "+%Y%G%g%V%U%W%q %Ey%OS%+4Y%5E%+%-10G%Ez"],
        )
        .fails(&unsupported(&[
            "%G", "%g", "%V", "%U", "%W", "%q", "%Ey", "%OS", "%+4Y", "%5E", "%+", "%-10G", "%Ez",
        ])),
        // GNU prints a field of any width.
        row("a field too wide", &["-d", time, "+%1048577d%-1048577d"])
            .fails("date: field too wide in directive '%1048577d'\n"),
        // GNU prints both years, as 10000 and -001 with %Y.
        row("after 9999", &["-d", "@253402300800"]).fails(&out_of_range("@253402300800")),
        row("before 0000", &["-d", "@-62167219200.5"]).fails(&out_of_range("@-62167219200.5")),
        // GNU reads many more spellings, and these three.
        row("-d now", &["-d", "now"]).fails("date: invalid date 'now'\n"),
        row("-d @1,5", &["-d", "@1,5"]).fails("date: invalid date '@1,5'\n"),
        row("-d empty", &["-d", ""]).fails("date: invalid date ''\n"),
        // GNU does what each of these asks for.
        refused(&["-r", "/"], "-r"),
        refused(&["--ref=/"], "--reference"),
        refused(&["-f", "/dev/null"], "-f"),
        refused(&["--file", "/dev/null"], "--file"),
        refused(&["-us@5"], "-s"),
        refused(&["--set", "@5"], "--set"),
        refused(&["--resolution"], "--resolution"),
        refused(&["--deb"], "--debug"),
        refused(&["--rfc-3339=date"], "--rfc-3339"),
        row("an operand without -d", &["122212002026"])
            .fails("date: setting the clock is not supported\n"),
        // GNU has texts of its own.
        row("--version", &["--vers", "-Q"]).prints("date (Ken examples)"),
        row("--help", &["--he"]).prints(HELP),
    ]);
}

struct Ran {
    code: i32,
    stdout: String,
    stderr: String,
}

/// Runs the tool through `ken run`. `full_stdout` sends stdout to `/dev/full`,
/// so the write to it fails.
fn ken_run(args: &[&str], tz: Option<&str>, full_stdout: bool) -> Ran {
    let dir = tempfile::tempdir_in("/tmp").unwrap();
    let path = |name: &str| dir.path().join(name);
    let stdout = if full_stdout {
        File::options().write(true).open("/dev/full").unwrap()
    } else {
        File::create(path("stdout")).unwrap()
    };
    let mut command = Command::new(env!("CARGO_BIN_EXE_ken"));
    command
        .arg("run")
        .arg(tool())
        .arg("--")
        .args(args)
        .current_dir(dir.path())
        .env_remove("RUST_MIN_STACK")
        .env_remove("TZ")
        .stdin(File::open("/dev/null").unwrap())
        .stdout(stdout)
        .stderr(File::create(path("stderr")).unwrap());
    if let Some(tz) = tz {
        command.env("TZ", tz);
    }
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
    eprintln!("date {args:?}: {:?} (watchdog {RUN:?})", started.elapsed());
    Ran {
        code: status.code().expect("date exited with a code"),
        stdout: std::fs::read_to_string(path("stdout")).unwrap_or_default(),
        stderr: std::fs::read_to_string(path("stderr")).unwrap(),
    }
}

/// Promise class: durable invariant. With no `-d` the tool prints the host's
/// current second, with `TZ` unset.
#[test]
fn the_current_second_is_the_hosts() {
    let host_second = || {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs()
    };
    let before = host_second();
    let ran = ken_run(&["+%s"], None, false);
    let after = host_second();
    assert_eq!((ran.code, ran.stderr.as_str()), (0, ""));
    let printed: u64 = ran.stdout.trim_end().parse().expect("a count of seconds");
    assert!(
        (before..=after).contains(&printed),
        "{printed} is not in {before}..={after}"
    );
}

/// Promise class: normative compatibility vector. `ken run` passes `TZ` and
/// the exit code through.
#[test]
fn ken_run_refuses_another_zone() {
    let ran = ken_run(&["-d", "@0"], Some("EST5"), false);
    assert_eq!(
        (ran.code, ran.stdout.as_str(), ran.stderr.as_str()),
        (
            1,
            "",
            "date: unsupported time zone TZ='EST5'; use -u to print UTC\n"
        )
    );
}

/// Promise class: normative compatibility vector; GNU's message and exit code.
#[test]
fn a_failed_write_matches_gnu() {
    let ran = ken_run(&["-u", "-d", "@0"], None, true);
    assert_eq!(
        (ran.code, ran.stderr.as_str()),
        (1, "date: write error: No space left on device\n")
    );
}
