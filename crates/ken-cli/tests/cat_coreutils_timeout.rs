//! APP-COREUTILS-TIMEOUT: `examples/timeout/timeout.ken.md` on a real
//! host, through `ken run`.
//!
//! Each fixed row is one invocation from the frame's table, with the exit
//! code and stderr GNU coreutils 9.7 `timeout` printed for it with
//! `LC_ALL=C`; none of them prints to stdout. The two deviation rows pin the
//! frame's D1 and D2.
#![cfg(target_os = "linux")]

#[path = "support/exact_environment.rs"]
mod exact_environment;
#[path = "support/refused_start.rs"]
mod refused_start;

use std::fs::File;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

// A run took about 60 s locally, one run at a time: checking the tool and
// its imports is most of it, before COMMAND starts. The test binary runs
// its rows on parallel threads, which slows each run; ten times the solo
// time absorbs that and a shared CI runner. Every timing row's COMMAND
// would run for at most 3 s on its own, so the bound is the check's.
const RUN: Duration = Duration::from_secs(600);

// GNU's `Try` line names its argv[0]; the frame compares it by these ends.
const TRY_PREFIX: &str = "Try '";
const TRY_SUFFIX: &str = " --help' for more information.";

const HELP: &str = "\
usage: timeout [OPTION]... DURATION COMMAND [ARG]...
Run COMMAND, and send it TERM if it still runs after DURATION.

  -k, --kill-after=DURATION  send KILL so long after the first signal
  -p, --preserve-status      exit with the status of COMMAND, always
  -s, --signal=SIGNAL        send this signal instead of TERM
      --help                 print this text
      --version              print the tool's name

A DURATION is a number of seconds such as 5 or 0.2, with s, m, h or d after it
for another unit. 0 sets no limit.
";

fn tool() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/timeout/timeout.ken.md")
}

struct Ran {
    code: i32,
    stdout: Vec<u8>,
    stderr: String,
}

/// Runs timeout with `args` in `dir`, with stdin from /dev/null and stdout
/// and stderr in files, so a descendant left running holds no pipe of the
/// test's.
fn run_in(dir: &Path, args: &[&str]) -> Ran {
    let out = dir.join(".stdout");
    let err = dir.join(".stderr");
    let started = Instant::now();
    let mut child = Command::new(env!("CARGO_BIN_EXE_ken"))
        .arg("run")
        .arg(tool())
        .arg("--")
        .args(args)
        .current_dir(dir)
        .env_remove("RUST_MIN_STACK")
        .stdin(Stdio::null())
        .stdout(File::create(&out).unwrap())
        .stderr(File::create(&err).unwrap())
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
    eprintln!(
        "timeout {args:?}: {:?} (watchdog {RUN:?})",
        started.elapsed()
    );
    Ran {
        code: status.code().expect("timeout exited with a code"),
        stdout: std::fs::read(&out).unwrap(),
        stderr: String::from_utf8(std::fs::read(&err).unwrap()).unwrap(),
    }
}

fn run(args: &[&str]) -> Ran {
    let dir = tempfile::tempdir_in("/tmp").unwrap();
    run_in(dir.path(), args)
}

/// The row: exit `code`, empty stdout and exactly `stderr`.
fn runs(args: &[&str], code: i32, stderr: &str) {
    let ran = run(args);
    assert_eq!((ran.code, ran.stderr.as_str()), (code, stderr), "{args:?}");
    assert!(ran.stdout.is_empty(), "{args:?}");
}

/// The row for a refused operand: exit 125, empty stdout, `first` as the
/// first stderr line, then GNU's `Try` line by its two ends.
fn refused(args: &[&str], first: &str) {
    let ran = run(args);
    assert_eq!(ran.code, 125, "{args:?}: {}", ran.stderr);
    assert!(ran.stdout.is_empty(), "{args:?}");
    let lines: Vec<&str> = ran.stderr.lines().collect();
    assert_eq!(lines.len(), 2, "{args:?}: {}", ran.stderr);
    assert!(ran.stderr.ends_with('\n'), "{args:?}");
    assert_eq!(lines[0], first, "{args:?}");
    assert!(
        lines[1].starts_with(TRY_PREFIX) && lines[1].ends_with(TRY_SUFFIX),
        "{args:?}: {}",
        lines[1]
    );
}

/// Promise class: normative compatibility vector. GNU exits 124 when the
/// 0.2 s limit passes before `sleep 2` ends; a `sleep` left to end would
/// exit 0.
#[test]
fn a_passed_limit_exits_124() {
    runs(&["0.2", "sleep", "2"], 124, "");
}

/// Promise class: normative compatibility vector. Under
/// `--preserve-status` GNU exits with the child's status, 128 + 15 for the
/// TERM it sent.
#[test]
fn preserve_status_exits_143_for_term() {
    runs(&["--preserve-status", "0.2", "sleep", "2"], 143, "");
}

/// Promise class: normative compatibility vector. `-s INT` sends INT, and
/// the preserved status is 128 + 2.
#[test]
fn preserve_status_exits_130_for_int() {
    runs(
        &["-s", "INT", "--preserve-status", "0.2", "sleep", "2"],
        130,
        "",
    );
}

/// Promise class: normative compatibility vector. A KILL that ends the
/// child exits 137 without `--preserve-status`.
#[test]
fn kill_signal_exits_137() {
    runs(&["-s", "KILL", "0.2", "sleep", "2"], 137, "");
}

/// Promise class: normative compatibility vector. The child ignores TERM,
/// so `-k 0.2` sends KILL 0.2 s after it, and the run exits 137.
#[test]
fn kill_after_grace_exits_137() {
    runs(
        &["-k", "0.2", "0.2", "sh", "-c", "trap \"\" TERM; sleep 3"],
        137,
        "",
    );
}

/// Promise class: normative compatibility vector. A child that ends in
/// time passes its status on: 0 for `true`.
#[test]
fn a_command_in_time_exits_0() {
    runs(&["5", "true"], 0, "");
}

/// Promise class: normative compatibility vector. `false` in time exits 1.
#[test]
fn a_failing_command_in_time_exits_1() {
    runs(&["5", "false"], 1, "");
}

/// Promise class: normative compatibility vector. A COMMAND found in no
/// PATH directory exits 127 with GNU's message.
#[test]
fn a_missing_command_exits_127() {
    runs(
        &["5", "nope-cmd"],
        127,
        "timeout: failed to run command 'nope-cmd': No such file or directory\n",
    );
}

/// Promise class: normative compatibility vector. A file without execute
/// permission exits 126 with GNU's message.
#[test]
fn a_command_that_cannot_run_exits_126() {
    runs(
        &["5", "/etc/passwd"],
        126,
        "timeout: failed to run command '/etc/passwd': Permission denied\n",
    );
}

/// Promise class: normative compatibility vector. GNU gives a file without a
/// first line such as `#!/bin/sh` to `/bin/sh`, and the limit holds for it.
#[test]
fn a_script_without_a_first_line_has_the_limit() {
    let dir = tempfile::tempdir_in("/tmp").unwrap();
    let path = dir.path().join("plain");
    std::fs::write(&path, "echo \"$0\" \"$@\"\nexec sleep \"$1\"\n").unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    let ran = run_in(dir.path(), &["1", "./plain", "9"]);
    assert_eq!((ran.code, ran.stderr.as_str()), (124, ""));
    assert_eq!(ran.stdout, b"./plain 9\n");
}

/// Promise class: normative compatibility vector. GNU goes on to the next
/// directory if a file server has the file no more. The command is `/bin/sh`.
#[test]
fn a_directory_that_is_gone_is_passed_over() {
    let dir = tempfile::tempdir_in("/tmp").unwrap();
    let mut command = Command::new(env!("CARGO_BIN_EXE_ken"));
    command
        .arg("run")
        .arg(tool())
        .args(["--", "5", "sh", "-c", "exit 7"])
        .env("PATH", "gone:/bin");
    refused_start::refuse_start(&mut command, dir.path(), "gone/sh", libc::ESTALE);
    let ran = command.output().unwrap();
    assert_eq!((ran.status.code(), &ran.stderr[..]), (Some(7), &b""[..]));
}

/// Promise class: normative compatibility vector; the tool's own answer, a
/// stated divergence. GNU starts the command, which gets the entry `=x`.
#[test]
fn an_entry_with_an_empty_name_exits_126() {
    let mut command = Command::new(env!("CARGO_BIN_EXE_ken"));
    let args = ["--", "5", "/usr/bin/env"];
    command.arg("run").arg(tool()).args(args);
    exact_environment::set_exact_environment(&mut command, &[b"=x", b"A=1"]);
    let ran = command.output().unwrap();
    assert_eq!(
        (
            ran.status.code(),
            String::from_utf8_lossy(&ran.stdout).as_ref(),
            String::from_utf8_lossy(&ran.stderr).as_ref(),
        ),
        (
            Some(126),
            "",
            "timeout: failed to run command '/usr/bin/env': Invalid argument\n"
        )
    );
}

/// Promise class: normative compatibility vector. A COMMAND that is a
/// symbolic link to itself gives ELOOP, which `IOError` does not name.
#[test]
fn a_command_that_is_a_link_to_itself_exits_126() {
    let dir = tempfile::tempdir_in("/tmp").unwrap();
    std::os::unix::fs::symlink("loop", dir.path().join("loop")).unwrap();
    let ran = run_in(dir.path(), &["5", "./loop"]);
    assert_eq!(
        (ran.code, ran.stderr.as_str()),
        (
            126,
            "timeout: failed to run command './loop': Too many levels of symbolic links\n"
        )
    );
    assert!(ran.stdout.is_empty());
}

/// Promise class: normative compatibility vector. A DURATION outside the
/// grammar exits 125 with GNU's message and `Try` line.
#[test]
fn an_invalid_duration_exits_125() {
    refused(&["x", "sleep", "1"], "timeout: invalid time interval 'x'");
}

/// Promise class: normative compatibility vector. A SIGNAL that names no
/// signal exits 125 with GNU's message and `Try` line.
#[test]
fn an_invalid_signal_exits_125() {
    refused(
        &["-s", "FOO", "1", "true"],
        "timeout: 'FOO': invalid signal",
    );
}

/// Promise class: normative compatibility vector; the messages and exit codes are GNU's.
/// MEASURED: long, shortened and joined options, what is wrong with one, and missing operands.
/// CLAIMED: options are read as GNU reads them. THE GAP: the options that the tool refuses, which
/// are in the next test.
#[test]
fn options_match_gnu() {
    runs(&["--sig=INT", "--p", "0.2", "sleep", "2"], 130, "");
    runs(
        &["-psINT", "--kill-after", "5", "0.2", "sleep", "2"],
        130,
        "",
    );
    runs(&["--k=5", "--", "5", "sh", "-c", "exit 7"], 7, "");
    let help = "Try 'timeout --help' for more information.\n";
    // The options end at DURATION, so what follows is COMMAND.
    let found = "timeout: failed to run command '--': No such file or directory\n";
    runs(&["5", "--", "true"], 127, found);
    for args in [&[][..], &["5"], &["x"], &["-s", "KILL"]] {
        runs(args, 125, help);
    }
    let wrong = |args: &[&str], problem: &str| {
        runs(args, 125, &format!("timeout: {problem}\n{help}"));
    };
    wrong(
        &["--=x"],
        "option '--=x' is ambiguous; possibilities: '--foreground' '--kill-after' \
         '--preserve-status' '--signal' '--verbose' '--help' '--version'",
    );
    wrong(
        &["--v", "1", "true"],
        "option '--v' is ambiguous; possibilities: '--verbose' '--version'",
    );
    wrong(&["-Q"], "invalid option -- 'Q'");
    wrong(&["--nope"], "unrecognized option '--nope'");
    wrong(&["-pk"], "option requires an argument -- 'k'");
    wrong(&["--signal"], "option '--signal' requires an argument");
    wrong(
        &["--preserve-status=1", "1", "true"],
        "option '--preserve-status' doesn't allow an argument",
    );
    // The first wrong one counts, also if it is the value of an option.
    wrong(&["-s", "FOO", "-Q"], "'FOO': invalid signal");
    wrong(&["--k=x", "-Q"], "invalid time interval 'x'");
}

/// Promise class: normative compatibility vector for the tool's own answers. GNU does what the
/// two options ask for, and has texts of its own.
#[test]
fn other_options_are_refused() {
    for (given, option) in [
        ("-pf", "-f"),
        ("--f", "--foreground"),
        ("--verb", "--verbose"),
    ] {
        let refused = format!("timeout: unsupported option '{option}'\n");
        runs(&[given, "5", "true"], 125, &refused);
    }
    let version = run(&["--vers", "-Q"]);
    assert_eq!((version.code, version.stderr.as_str()), (0, ""));
    assert_eq!(version.stdout, b"timeout (Ken examples)\n");
    let help = run(&["--help"]);
    assert_eq!((help.code, help.stderr.as_str()), (0, ""));
    assert_eq!(String::from_utf8(help.stdout).unwrap(), HELP);
}

/// D1. Promise class: transition sentinel, named for the `ChildSignal`
/// boundary; it goes red when `ChildSignal` admits signal 34, which retires
/// it. `parse_signal` reads `34`, which no `ChildSignal` case sends, so the
/// tool refuses it before COMMAND starts, where GNU sends it and exits 124.
#[test]
fn d1_a_signal_outside_child_signal_is_unsupported() {
    runs(
        &["-s", "34", "0.2", "sleep", "2"],
        125,
        "timeout: '34': unsupported signal\n",
    );
}

/// D2. Promise class: transition sentinel, named for the child-only
/// boundary; it goes red when timeout signals a process group, which
/// retires it. TERM reaches only the shell, so the subshell it backgrounded
/// survives and creates `survived` about 1 s later. GNU signals the group,
/// the subshell dies with the shell, and `survived` never appears. The run
/// still exits 124 under both.
#[test]
fn d2_only_the_child_is_signalled() {
    let dir = tempfile::tempdir_in("/tmp").unwrap();
    let ran = run_in(
        dir.path(),
        &[
            "0.2",
            "sh",
            "-c",
            "(sleep 1; touch survived) >/dev/null 2>&1 & sleep 3",
        ],
    );
    assert_eq!((ran.code, ran.stderr.as_str()), (124, ""));
    assert!(ran.stdout.is_empty());
    let marker = dir.path().join("survived");
    let waited = Instant::now();
    while !marker.exists() && waited.elapsed() < Duration::from_secs(10) {
        std::thread::sleep(Duration::from_millis(50));
    }
    assert!(marker.exists(), "the backgrounded subshell was signalled");
}
