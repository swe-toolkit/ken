//! APP-COREUTILS-SLEEP: the literate `examples/sleep/sleep.ken.md` on a
//! real host.
//!
//! The byte rows run the tool through `ken run` and compare its exit code,
//! stdout and stderr. Their expected values were recorded from GNU
//! coreutils 9.7 `sleep` with `LC_ALL=C` on the same argv, not computed
//! from the tool, except where a row says it pins one of the divergences
//! `sleep.ken.md` states.
//!
//! The clock rows run the tool in this process and read the host's effect
//! trace: the program's one `monotonic_now` reading and the deadline it
//! passes to `sleep_until`. The wait is timed on that same process-wide
//! clock, from the program's reading to the end of the run. A whole `ken
//! run` spends about 8 s checking the program first, which would hide a
//! 150 ms wait, and the interpreter's own work before the reading would
//! pad it.
#![cfg(target_os = "linux")]

use std::ffi::OsStr;
use std::fs::File;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use ken_host::{CanonicalOutcomeV1, CanonicalReplyV1, CanonicalRequestV1};

// A run took about 8 s locally, checking included. The watchdog is many
// times that, to absorb a shared CI runner.
const RUN: Duration = Duration::from_secs(240);

// The stack the `ken` binary gives its elaboration worker
// (`CLI_ELABORATION_STACK_BYTES` in `src/main.rs`), so that the clock rows
// elaborate under the same provision as `ken run`.
const ELABORATION_STACK: usize = 256 * 1024 * 1024;

const TRY: &[u8] = b"Try 'sleep --help' for more information.\n";

fn source() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/sleep/sleep.ken.md")
}

struct Ran {
    code: i32,
    stdout: Vec<u8>,
    stderr: Vec<u8>,
}

/// Runs `ken run` on the tool with `args` and waits for it under the
/// watchdog. `posix`: whether `POSIXLY_CORRECT` is set.
fn run(args: &[&[u8]], posix: bool) -> Ran {
    let dir = tempfile::tempdir_in("/tmp").unwrap();
    let started = Instant::now();
    let mut ken = Command::new(env!("CARGO_BIN_EXE_ken"));
    match posix {
        true => ken.env("POSIXLY_CORRECT", ""),
        false => ken.env_remove("POSIXLY_CORRECT"),
    };
    let mut child = ken
        .arg("run")
        .arg(source())
        .arg("--")
        .args(args.iter().map(|arg| OsStr::from_bytes(arg)))
        .current_dir(dir.path())
        .env("LC_ALL", "C")
        .env_remove("RUST_MIN_STACK")
        .stdin(Stdio::null())
        .stdout(File::create(dir.path().join("stdout")).unwrap())
        .stderr(File::create(dir.path().join("stderr")).unwrap())
        .spawn()
        .expect("spawn ken run");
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
    eprintln!("sleep {args:?}: {:?} (watchdog {RUN:?})", started.elapsed());
    Ran {
        code: status.code().expect("the tool exited with a code"),
        stdout: std::fs::read(dir.path().join("stdout")).unwrap(),
        stderr: std::fs::read(dir.path().join("stderr")).unwrap(),
    }
}

/// Asserts the exit code and stderr of one run that writes no output.
fn runs(args: &[&[u8]], code: i32, stderr: &[u8]) {
    runs_with(args, false, code, b"", stderr);
}

/// Asserts the exit code, stdout and stderr of one run.
fn runs_with(args: &[&[u8]], posix: bool, code: i32, stdout: &[u8], stderr: &[u8]) {
    let ran = run(args, posix);
    assert_eq!(
        (
            ran.code,
            String::from_utf8_lossy(&ran.stdout),
            String::from_utf8_lossy(&ran.stderr)
        ),
        (
            code,
            String::from_utf8_lossy(stdout),
            String::from_utf8_lossy(stderr)
        ),
        "sleep {:?}",
        args.iter()
            .map(|arg| String::from_utf8_lossy(arg))
            .collect::<Vec<_>>()
    );
}

/// The stderr GNU writes for operands refused as time intervals, each
/// already quoted.
fn invalid(quoted: &[&str]) -> Vec<u8> {
    let mut out = Vec::new();
    for name in quoted {
        out.extend_from_slice(b"sleep: invalid time interval ");
        out.extend_from_slice(name.as_bytes());
        out.push(b'\n');
    }
    out.extend_from_slice(TRY);
    out
}

fn refused(problem: &str) -> Vec<u8> {
    let mut out = format!("sleep: {problem}\n").into_bytes();
    out.extend_from_slice(TRY);
    out
}

/// What an in-process run of the tool observed.
struct Observed {
    code: i32,
    stdout: Vec<u8>,
    stderr: Vec<u8>,
    /// The program's `monotonic_now` reading, if it read the clock.
    now: Option<i128>,
    /// The deadline the program passed to `sleep_until`, if it slept.
    deadline: Option<i128>,
    /// The same clock, read here after the run returned.
    end: i128,
}

/// A monotonic reading as the trace carries it: signed big-endian bytes.
fn signed(bytes: &[u8]) -> i128 {
    let negative = bytes.first().is_some_and(|byte| byte & 0x80 != 0);
    bytes
        .iter()
        .fold(if negative { -1 } else { 0 }, |value, byte| {
            (value << 8) | i128::from(*byte)
        })
}

/// Runs the tool in this process with `args` and returns what the host
/// observed. The host's monotonic clock is process-wide, so `end` is on the
/// same clock as the program's reading and deadline.
fn observe(args: &[&str]) -> Observed {
    let args: Vec<Vec<u8>> = args.iter().map(|arg| arg.as_bytes().to_vec()).collect();
    let (sender, receiver) = mpsc::channel();
    std::thread::Builder::new()
        .name("sleep-observed".to_owned())
        .stack_size(ELABORATION_STACK)
        .spawn(move || {
            let path = source();
            let discovered = ken_elaborator::modules::discover_source_path(&path).unwrap();
            let roots: Vec<PathBuf> = match &discovered.kind {
                ken_elaborator::modules::SourcePathKind::Isolated(root) => {
                    root.iter().cloned().collect()
                }
                ken_elaborator::modules::SourcePathKind::CatalogUnit(_) => {
                    panic!("examples/sleep is not a catalog unit")
                }
            };
            let text = std::fs::read_to_string(&discovered.canonical).unwrap();
            let dir = tempfile::tempdir_in("/tmp").unwrap();
            let mut host = ken_interp::PosixHost::new_at(dir.path());
            let observation = ken_cli::run_program_effect_observation(
                &text,
                ken_cli::SourceFormat::LiterateKen,
                &roots,
                &args,
                &[(b"LC_ALL".to_vec(), b"C".to_vec())],
                dir.path().as_os_str().as_bytes(),
                &mut host,
            )
            .unwrap_or_else(|error| panic!("the run failed: {error:?}"));
            let end = i128::try_from(ken_host::monotonic_nanoseconds_v1()).unwrap();
            let mut now = None;
            let mut deadline = None;
            for event in &observation.effect_trace {
                match (&event.request, &event.outcome) {
                    (
                        CanonicalRequestV1::ClockMonotonicNow,
                        CanonicalOutcomeV1::Success(CanonicalReplyV1::MonotonicInstant(bytes)),
                    ) => {
                        assert_eq!(now, None, "one clock reading");
                        now = Some(signed(bytes));
                    }
                    (CanonicalRequestV1::ClockSleepUntil { deadline: d }, _) => {
                        assert_eq!(deadline, None, "one sleep");
                        deadline = Some(i128::from(*d));
                    }
                    _ => {}
                }
            }
            sender
                .send(Observed {
                    code: observation.exit_status,
                    stdout: observation.stdout,
                    stderr: observation.stderr,
                    now,
                    deadline,
                    end,
                })
                .unwrap();
        })
        .unwrap();
    receiver
        .recv_timeout(RUN)
        .unwrap_or_else(|_| panic!("the in-process run exceeded {RUN:?} or panicked"))
}

/// Normative compatibility vector: GNU's silence and exit 0 for a total of
/// zero, or one at most 0.1 s.
#[test]
fn small_totals_exit_0_silently() {
    runs(&[b"0"], 0, b"");
    runs(&[b"0d"], 0, b"");
    runs(&[b"0.000000000001"], 0, b"");
    runs(&[b"--", b"0"], 0, b"");
    runs(&[b"0", b"0.1"], 0, b"");
    runs(&[b"0s", b"0m", b"0h"], 0, b"");
    runs(&[b"0.", b".05"], 0, b"");
}

/// Normative compatibility vector: GNU's message, `Try` line and exit 1
/// for an operand outside the grammar.
#[test]
fn an_invalid_interval_is_reported_with_the_try_line() {
    runs(&[b"x"], 1, &invalid(&["'x'"]));
    runs(&[b"1x"], 1, &invalid(&["'1x'"]));
    runs(&[b"."], 1, &invalid(&["'.'"]));
    runs(&[b"1S"], 1, &invalid(&["'1S'"]));
    runs(&[b"0 "], 1, &invalid(&["'0 '"]));
}

/// Normative compatibility vector: every refused operand is named, in
/// order, before one `Try` line, and the valid ones are not waited for.
#[test]
fn every_invalid_operand_is_named_before_one_try_line() {
    runs(&[b"0", b"x", b"y"], 1, &invalid(&["'x'", "'y'"]));
    runs(&[b"x", b"5", b""], 1, &invalid(&["'x'", "''"]));
}

/// Normative compatibility vector: GNU's C-locale quoting of a refused
/// operand.
#[test]
fn a_refused_operand_is_quoted_in_the_c_locale_style() {
    runs(&[b"it's"], 1, &invalid(&[r"'it\'s'"]));
    runs(&[br"a\b"], 1, &invalid(&[r"'a\\b'"]));
    runs(&[b"n\nl"], 1, &invalid(&[r"'n\nl'"]));
    runs(&[b"\x80"], 1, &invalid(&[r"'\200'"]));
}

/// Normative compatibility vector: GNU's missing-operand refusal.
#[test]
fn no_argument_is_a_missing_operand() {
    runs(&[], 1, &refused("missing operand"));
}

/// Normative compatibility vector: an option is refused wherever it sits,
/// before any operand is read; long options exit 1 as GNU does for an
/// unknown one.
#[test]
fn an_option_is_refused_before_any_operand_is_read() {
    runs(&[b"-x"], 1, &refused("invalid option -- 'x'"));
    runs(&[b"-1"], 1, &refused("invalid option -- '1'"));
    runs(&[b"-0"], 1, &refused("invalid option -- '0'"));
    runs(&[b"-xy"], 1, &refused("invalid option -- 'x'"));
    runs(&[b"0", b"-x"], 1, &refused("invalid option -- 'x'"));
    runs(&[b"x", b"-y"], 1, &refused("invalid option -- 'y'"));
    runs(&[b"--foo"], 1, &refused("unrecognized option '--foo'"));
    let value = "option '--help' doesn't allow an argument";
    runs(&[b"0", b"--h=1"], 1, &refused(value));
    let both = "option '--=1' is ambiguous; possibilities: '--help' '--version'";
    runs(&[b"--=1"], 1, &refused(both));
}

/// Normative compatibility vector: `--` ends the options, a lone `-` is an
/// operand, and `--` with nothing after it is no operand at all.
#[test]
fn a_double_dash_ends_the_options() {
    runs(&[b"--", b"-1"], 1, &invalid(&["'-1'"]));
    runs(&[b"--", b"--"], 1, &invalid(&["'--'"]));
    runs(&[b"0", b"--", b"-x"], 1, &invalid(&["'-x'"]));
    runs(&[b"-"], 1, &invalid(&["'-'"]));
    runs(&[b"--"], 0, b"");
}

/// Normative compatibility vector: with `POSIXLY_CORRECT` the first operand
/// ends the options as `--` does.
#[test]
fn posixly_correct_ends_the_options_at_the_first_operand() {
    let posix = |args: &[&[u8]], stderr: &[u8]| runs_with(args, true, 1, b"", stderr);
    posix(&[b"0", b"-x"], &invalid(&["'-x'"]));
    posix(&[b"0", b"--help"], &invalid(&["'--help'"]));
    posix(&[b"-x", b"0"], &refused("invalid option -- 'x'"));
}

/// Divergence pin (`sleep.ken.md`, Divergences): the texts are the tool's own.
/// GNU has others, also with exit 0 and for any start of the two names.
#[test]
fn help_and_version_are_the_tools_own() {
    let help: &[u8] = b"usage: sleep NUMBER[SUFFIX]...
   or: sleep OPTION
Wait for the sum of the NUMBERs, which may have a fraction. SUFFIX is s for
seconds, as without one, m for minutes, h for hours or d for days.

      --help     print this text
      --version  print the tool's name
";
    runs_with(&[b"--help"], false, 0, help, b"");
    runs_with(&[b"x", b"--h"], false, 0, help, b"");
    runs_with(&[b"--version"], false, 0, b"sleep (Ken examples)\n", b"");
}

/// Divergence pins (`sleep.ken.md`, Divergences): forms GNU reads with
/// `strtod` are invalid intervals, and a total past the clock is the tool's
/// own refusal.
#[test]
fn divergences_are_refused_without_waiting() {
    runs(&[b"1e-9"], 1, &invalid(&["'1e-9'"]));
    runs(&[b"inf"], 1, &invalid(&["'inf'"]));
    runs(&[b"0x0p0"], 1, &invalid(&["'0x0p0'"]));
    runs(&[b" 0"], 1, &invalid(&["' 0'"]));
    runs(&[b"+0"], 1, &invalid(&["'+0'"]));
    runs(
        &[b"18446744073.709551616"],
        1,
        b"sleep: time interval too long for the clock\n",
    );
}

/// Durable invariant: the deadline is the reading plus the exact sum of
/// the operands in nanoseconds, rounded up once, and the run lasts from the
/// reading to at least that deadline. The rounding rows tell a sum taken
/// before rounding (`5e-10 + 5e-10` is 1 ns) from one rounded per operand
/// (2 ns). The suffix rows give each scale a nonzero value, alone and in a
/// sum with an unsuffixed operand. The upper bound absorbs a slow runner.
#[test]
fn the_deadline_is_the_reading_plus_the_total() {
    let rows: [(&[&str], i128); 11] = [
        (&["0.15"], 150_000_000),
        (&["0.05", "0.1"], 150_000_000),
        (&["0.000000000001"], 1),
        (&["0.0000000015"], 2),
        (&["0.0000000005", "0.0000000005"], 1),
        (&["0", "0d"], 0),
        (&["0.000000001s"], 1),
        (&["0.000000001m"], 60),
        (&["0.000000001h"], 3_600),
        (&["0.000000001d"], 86_400),
        (&["0.000000001m", "0.000000001h", "0.1"], 100_003_660),
    ];
    for (args, total) in rows {
        let seen = observe(args);
        let now = seen.now.expect("the program read the clock");
        let deadline = seen.deadline.expect("the program slept");
        let ran = Duration::from_nanos(u64::try_from(seen.end - now).unwrap());
        eprintln!(
            "sleep {args:?}: exit {}, ran {ran:?} from its reading",
            seen.code
        );
        assert_eq!(
            (seen.code, seen.stdout.as_slice(), seen.stderr.as_slice()),
            (0, &b""[..], &b""[..]),
            "sleep {args:?}"
        );
        assert_eq!(deadline - now, total, "sleep {args:?}");
        assert!(seen.end >= deadline, "sleep {args:?} returned early");
        assert!(ran < Duration::from_secs(2), "sleep {args:?} ran {ran:?}");
    }
}

/// Durable invariant: an operand GNU would wait on, for 1 ns, forever or
/// past the clock, is refused without a sleep: `1e-9` and `inf` before the
/// clock is read, and a total past the clock after one reading.
#[test]
fn a_refused_total_does_not_sleep() {
    let rows: [(&[&str], &[u8], bool); 3] = [
        (&["1e-9"], b"sleep: invalid time interval '1e-9'\n", false),
        (&["inf"], b"sleep: invalid time interval 'inf'\n", false),
        (
            &["0", "18446744073.709551616"],
            b"sleep: time interval too long for the clock\n",
            true,
        ),
    ];
    for (args, first, reads) in rows {
        let seen = observe(args);
        let mut stderr = first.to_vec();
        if !reads {
            stderr.extend_from_slice(TRY);
        }
        assert_eq!(
            (seen.code, String::from_utf8_lossy(&seen.stderr)),
            (1, String::from_utf8_lossy(&stderr)),
            "sleep {args:?}"
        );
        assert_eq!(seen.now.is_some(), reads, "sleep {args:?} clock reading");
        assert_eq!(seen.deadline, None, "sleep {args:?} slept");
    }
}
