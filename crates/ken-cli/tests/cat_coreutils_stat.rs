//! APP-COREUTILS-STAT: `examples/stat/stat.ken.md`, checked and run.
//!
//! The expected text is what GNU coreutils 9.7 `stat` printed with `LC_ALL=C`
//! and `TZ=UTC` for the same arguments and an equal file, recorded as
//! constants. Values that the test cannot set (inode, device, owner, group,
//! blocks, birth and change of status) are read with `std::fs`, never with a
//! `stat` program. `each_divergence_is_as_stated` pins the tool's own answers
//! and says what GNU does.
//!
//! Most of the time of a `ken run` of this tool goes to checking the proofs of
//! the packages it imports. So a test here checks the tool once, forks, and
//! runs the checked program in one child for each row, on the real host, with
//! the library function behind `ken run`. The last test goes through `ken run`
//! itself.
#![cfg(target_os = "linux")]

use std::fs::{File, FileTimes, Metadata, Permissions};
use std::io::Write;
use std::os::fd::{AsRawFd, OwnedFd};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{symlink, FileTypeExt, MetadataExt, PermissionsExt};
use std::os::unix::net::UnixListener;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use ken_elaborator::modules::{discover_source_path, SourcePathKind};
use ken_elaborator::{ElabEnv, ElabResult};

// A run took 132 s, checking included, on a busy shared machine, and about
// 65 s of processor time. The watchdog leaves room for a shared CI runner.
const RUN: Duration = Duration::from_secs(600);

// One row in a forked child, without the checking. On that machine a row took
// up to 8 s on average.
const ROW: Duration = Duration::from_secs(120);

// The stack `ken run` gives its elaboration and evaluation thread
// (`CLI_ELABORATION_STACK_BYTES` in ken-cli's main.rs). Stated so that these
// rows run on what the command runs on, not on the harness's default.
const STACK: usize = 256 * 1024 * 1024;

const HELP: &str = "Try 'stat --help' for more information.\n";

const HELP_TEXT: &str = "\
usage: stat [OPTION]... FILE...
Print the metadata of each FILE. One of -c and -t is needed.

  -c, --format=FORMAT  print FORMAT for each FILE
  -t, --terse          print every field on one line
      --help           print this text
      --version        print the tool's name
";

fn tool() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/stat/stat.ken.md")
}

/// Where a row's output goes: two files, one file for both streams, or
/// `/dev/full`, where every write fails.
#[derive(Clone, Copy, PartialEq)]
enum Output {
    Apart,
    Together,
    Full,
    /// A pipe that nobody reads.
    Gone,
}

/// One run: its arguments, its working directory, and what it must print and
/// return.
struct Row {
    name: String,
    args: Vec<String>,
    dir: PathBuf,
    output: Output,
    posix: bool,
    code: i32,
    stdout: String,
    stderr: String,
}

impl Row {
    fn prints(mut self, stdout: &str) -> Row {
        self.stdout = stdout.to_owned();
        self
    }

    fn fails(mut self, stderr: &str) -> Row {
        self.stderr = stderr.to_owned();
        self.code = 1;
        self
    }

    fn within(mut self, dir: &Path) -> Row {
        self.dir = dir.to_owned();
        self
    }

    fn posix(mut self) -> Row {
        self.posix = true;
        self
    }

    fn to(mut self, output: Output) -> Row {
        self.output = output;
        self
    }
}

/// The files that the recorded rows are about:
///
/// ```text
/// f       3 bytes, mode 4751, read and modified 2024-02-29 12:34:56.000000789
/// e       empty, mode 666          z       empty, mode 0, modified in 1970
/// quarter modified 0.25 s before 1970
/// little  modified 1.04 s before 1970
/// d       a directory, mode 777    l       a symbolic link to f
/// p       a FIFO, mode 666         s       a socket, mode 777
/// -       1 byte
/// ```
struct Fixture {
    dir: tempfile::TempDir,
}

impl Fixture {
    fn new() -> Fixture {
        let fixture = Fixture {
            dir: tempfile::tempdir_in("/tmp").unwrap(),
        };
        let leap_day = UNIX_EPOCH + Duration::new(1_709_210_096, 789);
        fixture.file("f", b"abc", leap_day, 0o4751);
        fixture.file("e", b"", leap_day, 0o666);
        fixture.file("z", b"", UNIX_EPOCH, 0);
        let before = |millis| UNIX_EPOCH - Duration::from_millis(millis);
        fixture.file("quarter", b"x", before(250), 0o644);
        fixture.file("little", b"x", before(1040), 0o644);
        fixture.file("-", b"x", leap_day, 0o644);
        let root = fixture.root();
        std::fs::create_dir(root.join("d")).unwrap();
        symlink("f", root.join("l")).unwrap();
        let made = Command::new("mkfifo").arg(root.join("p")).status();
        assert!(made.unwrap().success(), "mkfifo");
        drop(UnixListener::bind(root.join("s")).unwrap());
        for (name, mode) in [("d", 0o777), ("p", 0o666), ("s", 0o777)] {
            std::fs::set_permissions(root.join(name), Permissions::from_mode(mode)).unwrap();
        }
        fixture
    }

    fn root(&self) -> &Path {
        self.dir.path()
    }

    fn file(&self, name: &str, contents: &[u8], time: SystemTime, mode: u32) {
        make_file(&self.root().join(name), contents, time, mode);
    }

    fn metadata(&self, name: &str) -> Metadata {
        std::fs::symlink_metadata(self.root().join(name)).unwrap()
    }

    /// A row that ends with exit code 0, no output and no message until it is
    /// told otherwise.
    fn row(&self, name: &str, args: &[&str]) -> Row {
        Row {
            name: name.to_owned(),
            args: args.iter().map(|arg| (*arg).to_owned()).collect(),
            dir: self.root().to_owned(),
            output: Output::Apart,
            posix: false,
            code: 0,
            stdout: String::new(),
            stderr: String::new(),
        }
    }

    /// The text of one FORMAT for one file, without the newline at its end.
    fn format(&self, name: &str, format: &str, file: &str, text: &str) -> Row {
        self.row(name, &["-c", format, file])
            .prints(&format!("{text}\n"))
    }
}

fn make_file(path: &Path, contents: &[u8], time: SystemTime, mode: u32) {
    let mut file = File::create(path).unwrap();
    file.write_all(contents).unwrap();
    file.set_permissions(Permissions::from_mode(mode)).unwrap();
    file.set_times(FileTimes::new().set_accessed(time).set_modified(time))
        .unwrap();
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
fn run_row(program: Program, row: &Row, out: &Path) -> Result<i32, String> {
    let (env, results) = program;
    let create = |name: &str| File::create(out.join(name)).map_err(|error| error.to_string());
    let stderr = create("stderr")?;
    let stdout = match row.output {
        Output::Apart => create("stdout")?,
        Output::Together => stderr.try_clone().map_err(|error| error.to_string())?,
        Output::Full => File::options()
            .write(true)
            .open("/dev/full")
            .map_err(|error| error.to_string())?,
        // The reader is dropped here.
        Output::Gone => OwnedFd::from(std::io::pipe().map_err(|error| error.to_string())?.1).into(),
    };
    let mut environment = vec![(b"LC_ALL".to_vec(), b"C".to_vec())];
    if row.posix {
        environment.push((b"POSIXLY_CORRECT".to_vec(), Vec::new()));
    }
    for (file, stream) in [(&stdout, 1), (&stderr, 2)] {
        // SAFETY: both descriptors are open, and this process is a forked
        // child whose standard streams nothing else uses.
        if unsafe { libc::dup2(file.as_raw_fd(), stream) } != stream {
            return Err(std::io::Error::last_os_error().to_string());
        }
    }
    std::env::set_current_dir(&row.dir).map_err(|error| error.to_string())?;
    let arguments: Vec<Vec<u8>> = row.args.iter().map(|arg| arg.clone().into()).collect();
    let seen = ken_cli::run_elaborated_program_effect_observation(
        env,
        results,
        &arguments,
        &environment,
        row.dir.as_os_str().as_bytes(),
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
fn check_rows(rows: Vec<Row>) {
    let worker = std::thread::Builder::new()
        .stack_size(STACK)
        .spawn(move || differing_rows(&rows))
        .unwrap();
    let failures = worker.join().expect("the row runner finished");
    assert!(failures.is_empty(), "\n{}", failures.join("\n"));
}

fn differing_rows(rows: &[Row]) -> Vec<String> {
    let started = Instant::now();
    let program = checked_tool();
    eprintln!("stat checked: {:?}", started.elapsed());
    let mut failures = Vec::new();
    for row in rows {
        let out = tempfile::tempdir_in("/tmp").unwrap();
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
        let read = |name: &str| {
            std::fs::read(out.path().join(name))
                .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
                .unwrap_or_default()
        };
        let (name, args) = (&row.name, &row.args);
        if ended != Some(0) || !read("error").is_empty() {
            failures.push(format!("{name}: {args:?}: {ended:?}: {}", read("error")));
            continue;
        }
        let expected = (row.code.to_string(), row.stdout.clone(), row.stderr.clone());
        let seen = (read("code"), read("stdout"), read("stderr"));
        if seen != expected {
            failures.push(format!(
                "{name}: {args:?}\n  printed  {seen:?}\n  expected {expected:?}"
            ));
        }
    }
    eprintln!("stat with {} rows: {:?}", rows.len(), started.elapsed());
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

/// Promise class: normative compatibility vector (GNU's bytes for each
/// directive, flag, width and precision).
#[test]
fn each_directive_matches_gnu() {
    let fx = Fixture::new();
    let mut rows = vec![
        fx.format(
            "fields of a file",
            "%n %s %B %h %a %A %f %F",
            "f",
            "f 3 512 1 4751 -rwsr-x--x 89e9 regular file",
        ),
        fx.row("kinds", &["-c", "%F|%f|%A|%a", "e", "d", "l", "p", "s"])
            .prints(
                "regular empty file|81b6|-rw-rw-rw-|666\n\
                 directory|41ff|drwxrwxrwx|777\n\
                 symbolic link|a1ff|lrwxrwxrwx|777\n\
                 fifo|11b6|prw-rw-rw-|666\n\
                 socket|c1ff|srwxrwxrwx|777\n",
            ),
        fx.format(
            "a character device",
            "%F %t %T %r %R %Hr %Lr %#t %#R %5t|",
            "null",
            "character special file 1 3 259 103 1 3 0x1 0x103     1|",
        )
        .within(Path::new("/dev")),
        fx.format("not a device", "%t %T %r %R %Hr %Lr", "f", "0 0 0 0 0 0"),
        fx.format(
            "widths and precisions of a number",
            "%5s|%-5s|%05s|%.3s|%8.3s|%08.3s",
            "f",
            "    3|3    |00003|003|     003|     003",
        ),
        fx.format("precision 0 of 0", "%.0s|%.s|%5.0s|", "e", "||     |"),
        fx.format(
            "marks of a base",
            "%#a|%.6a|%#f|%-#8fx|%#t|%#s|%#.8f|%#08f",
            "f",
            "04751|004751|0x89e9|0x89e9  x|0|3|0x000089e9|0x0089e9",
        ),
        fx.format(
            "mode 0",
            "%a|%#a|%5a|%f|%A",
            "z",
            "0|0|    0|8000|----------",
        ),
        fx.format(
            "text",
            "%05n|%-5n|%.3F|%.3A|%.3x|%8.2A|%.F|%40x|",
            "f",
            "    f|f    |reg|-rw|202|      -r||     2024-02-29 12:34:56.000000789 +0000|",
        ),
        fx.format(
            "signs",
            "%+s|% s|%+Y|% Y|%+ Y|%'s|%Is|%I5s|%'Y",
            "f",
            "3|3|+1709210096| 1709210096|+1709210096|3|3|    3|1709210096",
        ),
        fx.format(
            "dates and seconds",
            "%x|%y|%X|%Y",
            "f",
            "2024-02-29 12:34:56.000000789 +0000|2024-02-29 12:34:56.000000789 +0000\
             |1709210096|1709210096",
        ),
        fx.format(
            "precision of a time",
            "%.Y|%.0Y|%.3Y|%.10Y",
            "f",
            "1709210096.000000789|1709210096|1709210096.000|1709210096.0000007890",
        ),
        fx.format(
            "width of a time",
            "%16.3Y|%016.3Y|%-16.3Y|%-016.3Y|%+016.3Y|%- 16.3Y|%20Y|%020Y|%016.0Y|",
            "f",
            "  1709210096.000|001709210096.000|1709210096.000  |1709210096.000  \
             |+01709210096.000| 1709210096.000 |          1709210096\
             |00000000001709210096|0000001709210096|",
        ),
        fx.format(
            "a quarter second before 1970",
            "%Y %.0Y %.1Y %.2Y %06.2Y %12.2Y %-12.2Y| %.Y %y",
            "quarter",
            "-1 -1 -0.2 -0.25 -00.25        -0.25 -0.25       | -0.250000000 \
             1969-12-31 23:59:59.750000000 +0000",
        ),
        fx.format(
            "only zeros kept before 1970",
            "%Y %.0Y %.1Y %.2Y %.3Y %08.1Y",
            "little",
            "-2 -2 -2.0 -1.04 -1.040 -00002.0",
        ),
        fx.format("the start of 1970", "%Y|%.1Y|%+.1Y", "z", "0|0.0|+0.0"),
        fx.format(
            "an unknown birth",
            "%w|%W|%.3W|%.W|%5w|%5W|%.0W|%+W",
            "version",
            "-|0|0.000|0.000000000|    -|    0|0|+0",
        )
        .within(Path::new("/proc")),
        fx.format(
            "unknown directives",
            "%q %5q %.q %H %Hs %.-3Y %HHd %L| %H%",
            "f",
            "? ? ? ? ?s ?3Y ?Hd ?| ?%",
        ),
        fx.format(
            "percent signs and escapes",
            "%%|%5n%%|\\n|%",
            "f",
            "%|    f%|\\n|%",
        ),
        fx.format(
            "a modifier",
            "%5Hr|%.5Lr|%05Hr|%#Lr",
            "f",
            "    0|00000|00000|0",
        ),
        fx.format("an empty format", "", "f", ""),
    ];
    for (format, before, directive) in [
        ("%5%", "", "%5%"),
        ("x%5%y", "x", "%5%"),
        ("x%5", "x", "%5"),
        ("%s%-", "3", "%-"),
        ("%.", "", "%."),
        ("%'%", "", "%\\'%"),
    ] {
        rows.push(
            fx.row("an invalid directive", &["-c", format, "f", "d"])
                .prints(before)
                .fails(&format!("stat: '{directive}': invalid directive\n")),
        );
    }
    check_rows(rows);
}

/// Promise class: normative compatibility vector (GNU's options, messages,
/// order of the two streams, and exit codes).
#[test]
fn each_command_line_matches_gnu() {
    let fx = Fixture::new();
    let mut rows = vec![
        fx.row(
            "the name of each file",
            &["-c", "%n", "f", "d/", "d/.", "."],
        )
        .prints("f\nd/\nd/.\n.\n"),
        fx.row("an option after a file", &["f", "-c%s", "e"])
            .prints("3\n0\n"),
        fx.row("the last format wins", &["-c", "%s", "--format=%n", "f"])
            .prints("f\n"),
        fx.row("a format in the next argument", &["--format", "%n", "f"])
            .prints("f\n"),
        fx.row("a format beats terse", &["-c", "%n", "-t", "--terse", "f"])
            .prints("f\n"),
        fx.row("a cluster", &["-tc", "%n", "f"]).prints("f\n"),
        fx.row("the rest of a cluster is the format", &["-ct", "f"])
            .prints("t\n"),
        fx.row("option forms", &["--form=%n", "f"]).prints("f\n"),
        fx.row("option forms", &["--fo", "%s", "f"]).prints("3\n"),
        fx.row("option forms", &["--te", "-c", "%n", "f"])
            .prints("f\n"),
        fx.row("option forms", &["-c", "%n", "f", "-t"])
            .prints("f\n")
            .fails("stat: cannot statx '-t': No such file or directory\n")
            .posix(),
        fx.row("the end of the options", &["-c", "%n", "--", "-t", "f"])
            .prints("f\n")
            .fails("stat: cannot statx '-t': No such file or directory\n"),
        fx.row(
            "files that cannot be examined",
            &["-c", "%n", "f/", "", "it's", "f", "a\nb", "nope/x", "d"],
        )
        .to(Output::Together)
        .fails(
            "stat: cannot statx 'f/': Not a directory\n\
             stat: cannot statx '': No such file or directory\n\
             stat: cannot statx \"it's\": No such file or directory\n\
             f\n\
             stat: cannot statx 'a'$'\\n''b': No such file or directory\n\
             stat: cannot statx 'nope/x': No such file or directory\n\
             d\n",
        ),
        fx.row(
            "text before an invalid directive",
            &["-c", "%n%5%", "nope", "f", "d"],
        )
        .to(Output::Together)
        .fails(
            "stat: cannot statx 'nope': No such file or directory\n\
                 fstat: '%5%': invalid directive\n",
        ),
        fx.row("a failed write", &["-c", "%n", "f", "d"])
            .to(Output::Full)
            .fails("stat: write error: No space left on device\n"),
        fx.row(
            "a failed write before a message",
            &["-c", "%n", "f", "nope"],
        )
        .to(Output::Full)
        .fails(
            "stat: cannot statx 'nope': No such file or directory\n\
                 stat: write error\n",
        ),
        fx.row(
            "failed writes around a message",
            &["-c", "%n", "f", "nope", "d"],
        )
        .to(Output::Full)
        .fails(
            "stat: cannot statx 'nope': No such file or directory\n\
                 stat: write error: No space left on device\n",
        ),
        fx.row("nothing to write", &["-c", "%5%", "f"])
            .to(Output::Full)
            .fails("stat: '%5%': invalid directive\n"),
    ];
    for (args, problem) in [
        (&[][..], "missing operand"),
        (&["-t"], "missing operand"),
        (&["-c", "%n"], "missing operand"),
        (&["-z"], "invalid option -- 'z'"),
        (&["-tz", "f"], "invalid option -- 'z'"),
        (&["f", "-c"], "option requires an argument -- 'c'"),
        (&["f", "--format"], "option '--format' requires an argument"),
        (
            &["--terse=3", "f"],
            "option '--terse' doesn't allow an argument",
        ),
        (&["--bogus=3", "f"], "unrecognized option '--bogus=3'"),
        (&["--ter=1", "f"], "option '--terse' doesn't allow an argument"),
        (&["--f=%n", "f"], "option '--f=%n' is ambiguous; possibilities: '--file-system' '--format'"),
        (&["--=3"], "option '--=3' is ambiguous; possibilities: '--dereference' '--file-system' '--format' '--printf' '--terse' '--cached' '--help' '--version'"),
        (&["-c", "%n", "--nope", "f"], "unrecognized option '--nope'"),
        (&["-5", "f"], "invalid option -- '5'"),
        (&["--format="], "missing operand"),
        (&["--h=1"], "option '--help' doesn't allow an argument"),
        (&["--c"], "option '--cached' requires an argument"),
        (&["--p"], "option '--printf' requires an argument"),
        (&["--t"], "missing operand"),
        (&["--d=1", "f"], "option '--dereference' doesn't allow an argument"),
        (&["--file-system=1", "f"], "option '--file-system' doesn't allow an argument"),
    ] {
        rows.push(
            fx.row("a refused command line", args)
                .fails(&format!("stat: {problem}\n{HELP}")),
        );
    }
    check_rows(rows);
}

/// The date and time of `seconds` in UTC, from the count of days in the
/// proleptic Gregorian calendar.
fn utc(seconds: i64, nanos: i64) -> String {
    let (mut days, second) = (seconds.div_euclid(86_400), seconds.rem_euclid(86_400));
    let mut year = 1970;
    let leap = |year: i64| year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    while days >= 365 + i64::from(leap(year)) {
        days -= 365 + i64::from(leap(year));
        year += 1;
    }
    let february = 28 + i64::from(leap(year));
    let mut month = 1;
    for length in [31, february, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31] {
        if days < length {
            break;
        }
        days -= length;
        month += 1;
    }
    let (hour, minute) = (second / 3600, second / 60 % 60);
    let (day, second) = (days + 1, second % 60);
    format!("{year:04}-{month:02}-{day:02} {hour:02}:{minute:02}:{second:02}.{nanos:09} +0000")
}

/// Promise class: durable invariant. A field that the host sets is the value
/// that `std::fs` reads for the same file.
#[test]
fn each_host_field_is_the_hosts() {
    let fx = Fixture::new();
    let split = |device: u64| (libc::major(device), libc::minor(device));
    let on_host = |name: &str, dir: &Path, file: &str| {
        let meta = std::fs::symlink_metadata(dir.join(file)).unwrap();
        let (dev, rdev) = (meta.dev(), meta.rdev());
        let ((major, minor), (rmajor, rminor)) = (split(dev), split(rdev));
        let (sec, nsec) = (meta.ctime(), meta.ctime_nsec());
        fx.format(
            name,
            "%s %b %o %h %i|%u %g|%d %D %Hd %Ld|%r %R %Hr %Lr %t %T|%Z %.Z %z",
            file,
            &format!(
                "{} {} {} {} {}|{} {}|{dev} {dev:x} {major} {minor}\
                 |{rdev} {rdev:x} {rmajor} {rminor} {rmajor:x} {rminor:x}\
                 |{sec} {sec}.{nsec:09} {}",
                meta.size(),
                meta.blocks(),
                meta.blksize(),
                meta.nlink(),
                meta.ino(),
                meta.uid(),
                meta.gid(),
                utc(sec, nsec),
            ),
        )
        .within(dir)
    };
    let nodes = || {
        let nodes = std::fs::read_dir("/dev").unwrap().map(Result::unwrap);
        nodes.filter_map(|node| Some((node.metadata().ok()?, node.file_name().into_string().ok()?)))
    };
    let (_, wide) = nodes()
        .filter(|(meta, _)| meta.file_type().is_char_device() || meta.file_type().is_block_device())
        .max_by_key(|(meta, _)| libc::minor(meta.rdev()))
        .expect("/dev holds a device");
    // Two numbers that differ tell the owner from the group.
    let shadow = std::fs::symlink_metadata("/etc/shadow").map(|meta| (meta, "shadow".to_owned()));
    let (place, owned) = match shadow {
        Ok((meta, name)) if meta.uid() != meta.gid() => ("/etc", name),
        _ => {
            let (_, name) = nodes()
                .find(|(meta, _)| meta.uid() != meta.gid())
                .expect("/etc/shadow or a node in /dev has a group unlike its owner");
            ("/dev", name)
        }
    };

    let meta = fx.metadata("f");
    let born = meta.created().unwrap().duration_since(UNIX_EPOCH).unwrap();
    let (born_sec, born_nsec) = (born.as_secs() as i64, i64::from(born.subsec_nanos()));
    let terse = format!(
        "f 3 {} 89e9 {} {} {:x} {} 1 0 0 1709210096 1709210096 {} {born_sec} {}\n",
        meta.blocks(),
        meta.uid(),
        meta.gid(),
        meta.dev(),
        meta.ino(),
        meta.ctime(),
        meta.blksize(),
    );
    check_rows(vec![
        on_host("a file", fx.root(), "f"),
        on_host("a directory", fx.root(), "d"),
        on_host("the null device", Path::new("/dev"), "null"),
        on_host("the widest minor number", Path::new("/dev"), &wide),
        on_host("an owner unlike the group", Path::new(place), &owned),
        fx.format(
            "the birth of a file",
            "%W %.W %w",
            "f",
            &format!(
                "{born_sec} {born_sec}.{born_nsec:09} {}",
                utc(born_sec, born_nsec)
            ),
        ),
        fx.row("terse", &["-t", "f"]).prints(&terse),
    ]);
}

/// Promise class: normative compatibility vector (the tool's own stated
/// answers where it differs from GNU).
#[test]
fn each_divergence_is_as_stated() {
    let fx = Fixture::new();
    // Any second that fits 64 bits is a time on tmpfs.
    let far = tempfile::tempdir_in("/dev/shm").unwrap();
    let at = |seconds: i64| {
        let distance = Duration::from_secs(seconds.unsigned_abs());
        if seconds < 0 {
            UNIX_EPOCH - distance
        } else {
            UNIX_EPOCH + distance
        }
    };
    for (name, seconds) in [
        ("first", -62_167_219_200),
        ("before", -62_167_219_201),
        ("last", 253_402_300_799),
        ("after", 253_402_300_800),
    ] {
        make_file(&far.path().join(name), b"", at(seconds), 0o644);
    }
    let mut rows = vec![
        // GNU prints the default form.
        fx.row("the default form", &["f"])
            .fails("stat: the default output is not supported; use -c FORMAT or -t\n"),
        // GNU prints the names, the quoted name, the mount point and the
        // security context.
        fx.row("refused directives", &["-c", "x%U%5G%s%N%m%C", "f"])
            .fails(
                "stat: unsupported directive '%U'\n\
             stat: unsupported directive '%5G'\n\
             stat: unsupported directive '%N'\n\
             stat: unsupported directive '%m'\n\
             stat: unsupported directive '%C'\n",
            ),
        // GNU reads standard input.
        fx.row("a lone dash", &["-c", "%n %s", "-"]).prints("- 1\n"),
        // GNU writes as many columns as it is asked for.
        fx.row(
            "a width or precision above the limit",
            &["-c", "%65536s%.65536Y%99999999999999999999n", "f"],
        )
        .fails(
            "stat: width or precision above 65535 in directive '%65536s'\n\
             stat: width or precision above 65535 in directive '%.65536Y'\n\
             stat: width or precision above 65535 in directive '%99999999999999999999n'\n",
        ),
        fx.format(
            "a width at the limit",
            "%65535s",
            "f",
            &format!("{:>65535}", 3),
        ),
        fx.format(
            "a precision at the limit",
            "%.65535Y",
            "f",
            &format!("1709210096.000000789{}", "0".repeat(65526)),
        ),
        // GNU writes two spaces after the first time and eight after the second.
        fx.format(
            "a width too small for a time",
            "%12.3Y|%12.Y|",
            "f",
            "1709210096.000|1709210096.000000789|",
        ),
        // GNU prints the years -001 and 10000.
        fx.row(
            "years outside the calendar",
            &["-c", "%y", "first", "before", "last", "after"],
        )
        .within(far.path())
        .prints(
            "0000-01-01 00:00:00.000000000 +0000\n\
                 -62167219201.000000000\n\
                 9999-12-31 23:59:59.000000000 +0000\n\
                 253402300800.000000000\n",
        ),
        // The two texts are the tool's own.
        fx.row("the help", &["-t", "--he", "f"]).prints(HELP_TEXT),
        fx.row("the version", &["--vers"])
            .prints("stat (Ken examples)\n"),
        // GNU is ended by SIGPIPE.
        fx.row("no reader", &["-c", "%n", "f", "nope"])
            .to(Output::Gone)
            .fails(""),
    ];
    // GNU accepts each of these.
    for option in [
        "-L",
        "-f",
        "--dereference",
        "--file-system",
        "--printf",
        "--cached",
    ] {
        let value = match option {
            "--printf" => "--printf=%n",
            "--cached" => "--cached=never",
            _ => option,
        };
        rows.push(
            fx.row("a refused option", &["-c", "%n", value, "f"])
                .fails(&format!("stat: unsupported option '{option}'\n")),
        );
    }
    check_rows(rows);
}

/// Promise class: normative compatibility vector. `ken run` gives the tool
/// its arguments, the working directory and both streams, and passes the exit
/// code through. `TZ` is the tool's own stated divergence: with it GNU prints
/// `07:34:56.000000789 -0500`.
#[test]
fn ken_run_reports_each_file() {
    let fx = Fixture::new();
    let out = tempfile::tempdir_in("/tmp").unwrap();
    let path = |name: &str| out.path().join(name);
    let mut command = Command::new(env!("CARGO_BIN_EXE_ken"));
    command
        .arg("run")
        .arg(tool())
        .args(["--", "-c", "%n %s %a %y", "f", "nope", "e"])
        .current_dir(fx.root())
        .env_remove("RUST_MIN_STACK")
        .env("TZ", "EST5")
        .stdin(File::open("/dev/null").unwrap())
        .stdout(File::create(path("stdout")).unwrap())
        .stderr(File::create(path("stderr")).unwrap());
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
    let read = |name: &str| std::fs::read_to_string(path(name)).unwrap();
    assert_eq!(
        read("stderr"),
        "stat: cannot statx 'nope': No such file or directory\n"
    );
    assert_eq!(
        read("stdout"),
        "f 3 4751 2024-02-29 12:34:56.000000789 +0000\n\
         e 0 666 2024-02-29 12:34:56.000000789 +0000\n"
    );
    assert_eq!(status.code(), Some(1));
}
