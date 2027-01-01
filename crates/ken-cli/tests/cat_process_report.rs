//! CAT-PROCESS-REPORT-FOR-EVERY-TOOL: what a tool on `Capability.Process.Report` says and how it
//! exits, through `ken run`. The fixture gives 3 for a failure and 4 for a run without one, and
//! takes each step from a word of its command line.
//!
//! That the two kinds of loss are GNU's is shown by the rows of the tools, such as `cut`.
#![cfg(target_os = "linux")]

use std::fs::File;
use std::path::Path;
use std::process::{Command, Stdio};

/// The exit code and the messages.
fn ends(steps: &str, stdout: Stdio) -> (Option<i32>, String) {
    let fixture = "tests/fixtures/process_report/tool.ken";
    let mut ken = Command::new(env!("CARGO_BIN_EXE_ken"));
    ken.arg("run")
        .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join(fixture));
    ken.arg("--")
        .args(steps.split_whitespace())
        .stdin(Stdio::null())
        .stdout(stdout);
    let ran = ken
        .stderr(Stdio::piped())
        .spawn()
        .unwrap()
        .wait_with_output()
        .unwrap();
    (ran.status.code(), String::from_utf8(ran.stderr).unwrap())
}

/// Every write fails with `No space left on device`.
fn full() -> Stdio {
    File::options()
        .write(true)
        .open("/dev/full")
        .unwrap()
        .into()
}

/// The reader is dropped here.
fn without_a_reader() -> Stdio {
    std::io::pipe().unwrap().1.into()
}

/// AC-2. Promise class: normative compatibility vector for the package's own answers.
///
/// MEASURED: the exit code of runs with and without a failure. CLAIMED: a tool has its own code
/// for a failure and its own for a run without one. THE GAP: one pair of codes; the laws of the
/// package hold for every pair.
#[test]
fn a_tool_exits_with_its_own_codes() {
    let hint = "Try 'tool --help' for more information.\n";
    for (steps, code, said) in [
        ("", 4, String::new()),
        ("text", 4, String::new()),
        ("warning", 4, "tool: a warning\n".to_owned()),
        ("message text", 3, "tool: a message\n".to_owned()),
        ("silent", 3, String::new()),
        ("nope", 3, format!("tool: not a step: 'nope'\n{hint}")),
    ] {
        assert_eq!(ends(steps, Stdio::null()), (Some(code), said), "{steps}");
    }
}

/// Promise class: normative compatibility vector for the package's own answers.
///
/// MEASURED: messages and exit code where standard output refuses every write; the rule of the
/// fixture ends the run at 4,096 octets. CLAIMED: the octets of `put_text` count, a message and a
/// warning set the count back, a loss below the number lets the run go on, and one at the number
/// ends it with the words of the rule, said once. THE GAP: one number, and no write that succeeds
/// between two that fail.
#[test]
fn a_lost_piece_ends_the_run_once_there_is_enough_of_it() {
    let at_once = "tool: lost at once: No space left on device\n";
    let at_the_end = "tool: write error: No space left on device\n";
    for (steps, said) in [
        ("text 95", at_the_end),
        ("text 96 message", at_once),
        ("text 200 message", at_once),
        (
            "text message 200 message",
            "tool: a message\ntool: a message\ntool: write error\n",
        ),
        (
            "text warning 200 warning",
            "tool: a warning\ntool: a warning\ntool: write error\n",
        ),
        (
            "200 message 200",
            "tool: a message\ntool: write error: No space left on device\n",
        ),
    ] {
        assert_eq!(ends(steps, full()), (Some(3), said.to_owned()), "{steps}");
    }
}

/// AC-1. Promise class: normative compatibility vector; GNU's tools are ended by SIGPIPE.
///
/// MEASURED: messages and exit code where the reader of a pipe has gone. CLAIMED: nothing is said
/// about it, a piece ends the run, and after `put_text` the run goes on. THE GAP: a reader that
/// goes while the tool runs.
#[test]
fn nothing_is_said_about_a_reader_that_has_gone() {
    for (steps, said) in [
        ("text", ""),
        ("95 message", ""),
        ("text message", "tool: a message\n"),
        ("message 95 message", "tool: a message\n"),
    ] {
        assert_eq!(
            ends(steps, without_a_reader()),
            (Some(3), said.to_owned()),
            "{steps}"
        );
    }
}

/// AC-2. Promise class: normative compatibility vector. MEASURED: the text that `decimal_text`
/// of `Capability.Parsing.Numeric` gives for six numbers. CLAIMED: it is the number in decimal,
/// also below zero. THE GAP: that the digits have the number's value is not proved there.
#[test]
fn a_number_is_written_with_its_sign() {
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("out");
    let ended = ends("numbers", File::create(&out).unwrap().into());
    assert_eq!(ended, (Some(4), String::new()));
    let numbers: [i128; 6] = [0, 7, -1, -10, i64::MIN.into(), 10_i128.pow(20)];
    let lines: String = numbers.iter().map(|number| format!("{number}\n")).collect();
    assert_eq!(std::fs::read_to_string(&out).unwrap(), lines);
}
