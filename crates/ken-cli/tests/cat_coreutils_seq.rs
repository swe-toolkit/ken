//! APP-COREUTILS-SEQ: the literate `examples/seq/seq.ken.md` on a real host.
//!
//! The output, the messages and the exit codes are recorded from GNU coreutils 9.7 `seq` with
//! `LC_ALL=C` on the same arguments. No test runs a `seq` program.
//! `the_separator_continues_across_writes` builds bytes equal to GNU's in Rust. The tests named
//! `*_as_stated` pin the tool's own answers and say what GNU does.
#![cfg(target_os = "linux")]

use std::path::Path;

#[path = "support/stream_rows.rs"]
mod stream_rows;
use stream_rows::{check_rows, ken_run, of, row, Stdout};

const TOOL: &str = "seq";

/// The tool reads no file.
fn fill(_dir: &Path) {}

/// Promise class: normative compatibility vector. The width is that of the wider of the FIRST
/// and LAST operands as written: LAST counts though it is never printed, leading zeros and the
/// minus sign count, blanks and a plus sign do not, and INCREMENT does not. The zeros go after
/// the minus sign.
#[test]
fn equal_width_comes_from_the_operand_text() {
    let rows = vec![
        of("-w -3 3", "-3\n-2\n-1\n00\n01\n02\n03\n"),
        of("-w 10 -3 -2", "10\n07\n04\n01\n-2\n"),
        of("-w -1 -3 -12", "-01\n-04\n-07\n-10\n"),
        of("-w 1 4 10", "01\n05\n09\n"),
        of("-w 001 3", "001\n002\n003\n"),
        of("-w +3 9", "3\n4\n5\n6\n7\n8\n9\n"),
        of("-w 1 0010 30", "01\n11\n21\n"),
        of("-w 007 9", "007\n008\n009\n"),
        of("-w -05 0", "-05\n-04\n-03\n-02\n-01\n000\n"),
        of("-w 1 100 5", "1\n"),
        row(&["-w", " 2", "3"], "2\n3\n"),
        row(&["-w", "\t+2", "3"], "2\n3\n"),
    ];
    check_rows("equal_width_comes_from_the_operand_text", rows);
}

/// Promise class: normative compatibility vector.
#[test]
fn sequences_match_gnu() {
    let rows = vec![
        of("5 -2 0", "5\n3\n1\n"),
        of("-1 -2 -5", "-1\n-3\n-5\n"),
        of("1 0", ""),
        of("0", ""),
        of("-3", ""),
        of("-3 -1", "-3\n-2\n-1\n"),
        of("+2 3", "2\n3\n"),
        of("3 -1", ""),
        of(
            "18446744073709551615 18446744073709551617",
            "18446744073709551615\n18446744073709551616\n18446744073709551617\n",
        ),
        row(&[" 2", "3"], "2\n3\n"),
        row(&["\t-1"], ""),
    ];
    check_rows("sequences_match_gnu", rows);
}

/// The tool writes up to 100 values at a time, so 205 values take three writes. The expected
/// bytes are built here and equal GNU `seq -s, 205`: a comma between every two values, the two
/// pairs that straddle a write included, and one LF at the end.
#[test]
fn the_separator_continues_across_writes() {
    let values: Vec<String> = (1..=205).map(|value| value.to_string()).collect();
    let all = format!("{}\n", values.join(","));
    check_rows(
        "the_separator_continues_across_writes",
        vec![of("-s, 205", all)],
    );
}

/// Promise class: normative compatibility vector. The first operand ends the options, and a
/// negative number is an operand, but not after `-s` or `--separator` without a value.
#[test]
fn options_match_gnu() {
    let rows = vec![
        of("3", "1\n2\n3\n"),
        of("-s, 3", "1,2,3\n"),
        of("-s ab -w 2", "1ab2\n"),
        of("-ws, 3", "1,2,3\n"),
        of("-sw 3", "1w2w3\n"),
        of("-s -1 3", "1-12-13\n"),
        of("-s -5 3", "1-52-53\n"),
        of("-s -5 -1 1", "-1-50-51\n"),
        of("-ws -5 -1 1", "-1-500-501\n"),
        of("-w -- -2 0", "-2\n-1\n00\n"),
        of("-- 3", "1\n2\n3\n"),
        of("-- -3 -1", "-3\n-2\n-1\n"),
        of("--equal-width 9 10", "09\n10\n"),
        of("--eq 9 10", "09\n10\n"),
        of("--e 9 10", "09\n10\n"),
        of("--separator=: 3", "1:2:3\n"),
        of("--separator : 3", "1:2:3\n"),
        of("--sep -5 3", "1-52-53\n"),
        of("--s -5 -1 1", "-1-50-51\n"),
        of("--separator= 3", "123\n"),
        row(&["-s", "", "3"], "123\n"),
        row(&["--separator", "", "3"], "123\n"),
        of("-s: -s, 3", "1,2,3\n"),
        of("-s: --sep=, 3", "1,2,3\n"),
        of("-s: -w --equal-width 9 10", "09:10\n"),
        of("--separator=-5 -1 1", "-1-50-51\n"),
        of("-w -3 -1", "-3\n-2\n-1\n"),
        row(&["-s", "\n", "2"], "1\n2\n"),
        row(&["-s", "é", "2"], b"1\xc3\xa92\n"),
        of("3", "1\n2\n3\n").posix(),
        of("-w 9 10", "09\n10\n").posix(),
    ];
    check_rows("options_match_gnu", rows);
}

/// Promise class: normative compatibility vector.
#[test]
fn refusals_match_gnu() {
    let rows = vec![
        of("", "").misuses("missing operand"),
        of("-w", "").misuses("missing operand"),
        of("--", "").misuses("missing operand"),
        of("1 2 3 4", "").misuses("extra operand '4'"),
        of("1 2 3 4 5", "").misuses("extra operand '4'"),
        of("x", "").misuses("invalid floating point argument: 'x'"),
        of("x y", "").misuses("invalid floating point argument: 'x'"),
        of("1 y", "").misuses("invalid floating point argument: 'y'"),
        of("1 2 z", "").misuses("invalid floating point argument: 'z'"),
        of("1 x y", "").misuses("invalid floating point argument: 'x'"),
        row(&[""], "").misuses("invalid floating point argument: ''"),
        of("-", "").misuses("invalid floating point argument: '-'"),
        of("3 -w", "").misuses("invalid floating point argument: '-w'"),
        of("1 -s, 3", "").misuses("invalid floating point argument: '-s,'"),
        of("-5 -w 3", "").misuses("invalid floating point argument: '-w'"),
        of("-- -w 3", "").misuses("invalid floating point argument: '-w'"),
        of("+-3", "").misuses("invalid floating point argument: '+-3'"),
        of("--3", "").misuses("unrecognized option '--3'"),
        of("-x 3", "").misuses("invalid option -- 'x'"),
        of("-w5 3", "").misuses("invalid option -- '5'"),
        of("-wx", "").misuses("invalid option -- 'x'"),
        of("-s", "").misuses("option requires an argument -- 's'"),
        of("-ws", "").misuses("option requires an argument -- 's'"),
        of("3 -s", "").misuses("invalid floating point argument: '-s'"),
        of("--separator", "").misuses("option '--separator' requires an argument"),
        of("--sep", "").misuses("option '--separator' requires an argument"),
        of("--equal-width=1 3", "").misuses("option '--equal-width' doesn't allow an argument"),
        of("--e=1 3", "").misuses("option '--equal-width' doesn't allow an argument"),
        of("--help=1", "").misuses("option '--help' doesn't allow an argument"),
        of("--nope 3", "").misuses("unrecognized option '--nope'"),
        of("--nope=3", "").misuses("unrecognized option '--nope=3'"),
        of("--=3", "").misuses("option '--=3' is ambiguous; possibilities: '--equal-width' '--format' '--separator' '--help' '--version'"),
        of("--h=1", "").misuses("option '--help' doesn't allow an argument"),
        of("--v=1", "").misuses("option '--version' doesn't allow an argument"),
        of("1 0 5", "").misuses("invalid Zero increment value: '0'"),
        of("1 00 5", "").misuses("invalid Zero increment value: '00'"),
        of("1 -0 5", "").misuses("invalid Zero increment value: '-0'"),
        of("1 +0 5", "").misuses("invalid Zero increment value: '+0'"),
        of("1 0 x", "").misuses("invalid Zero increment value: '0'"),
        of("x 0 1", "").misuses("invalid floating point argument: 'x'"),
        of("-x x", "").misuses("invalid option -- 'x'"),
        of("x -x", "").misuses("invalid floating point argument: 'x'"),
        of("-s, x", "").misuses("invalid floating point argument: 'x'"),
        row(&["a'b"], "").misuses("invalid floating point argument: 'a\\'b'"),
        row(&["a\nb"], "").misuses("invalid floating point argument: 'a\\nb'"),
    ];
    check_rows("refusals_match_gnu", rows);
}

/// Promise class: normative compatibility vector; GNU's messages and exit codes.
#[test]
fn a_failed_write_matches_gnu() {
    let rows = vec![
        of("3", "")
            .into_full()
            .reports(&["write error: No space left on device"]),
        of("1 0", "").into_full(),
        of("x", "")
            .into_full()
            .misuses("invalid floating point argument: 'x'"),
        of("-s, 300", "")
            .into_full()
            .reports(&["write error: No space left on device"]),
    ];
    check_rows("a_failed_write_matches_gnu", rows);
}

/// The tool's own answers. Promise class: transition sentinel for the refused numbers and for
/// `--format`, which go when the tool takes them; normative compatibility vector for the rest.
#[test]
fn each_divergence_is_as_stated() {
    let whole = |operand: &str| {
        row(&[operand], "").reports(&[&format!("only whole numbers are supported: '{operand}'")])
    };
    let format = "unsupported option '--format'";
    let help = "\
usage: seq [OPTION]... [FIRST [INCREMENT]] LAST
Print the whole numbers from FIRST to LAST in steps of INCREMENT. Both are 1
if they are not given.

  -w, --equal-width    zeros in front, so that all are equally wide
  -s, --separator=SEP  SEP between the values, not a newline
      --help           print this text
      --version        print the tool's name
";
    let mut gone = of("3", "").reports(&[]);
    gone.stdout_is = Stdout::Gone;
    let rows = vec![
        // GNU prints these sequences.
        whole("1.5"),
        whole(".5"),
        whole("-.5"),
        whole("-1.5"),
        whole("1e2"),
        whole("0x10"),
        whole("+1.0"),
        whole(" 2."),
        of("-w -.5 2", "").reports(&["only whole numbers are supported: '-.5'"]),
        of("1 1.5 x", "").reports(&["only whole numbers are supported: '1.5'"]),
        of("-s -.5 1.5", "").reports(&["only whole numbers are supported: '1.5'"]),
        // GNU goes on without an end.
        whole("inf"),
        // GNU says `invalid 'not-a-number' argument: 'nan'`.
        whole("nan"),
        // GNU calls these an `invalid floating point argument`.
        whole("5x"),
        whole("3-"),
        whole("-5x-"),
        whole("3 "),
        // GNU takes a format.
        of("-f %g 3", "").reports(&[format]),
        of("-wf%g 3", "").reports(&[format]),
        of("--format=%g 3", "").reports(&[format]),
        of("--f %g 3", "").reports(&[format]),
        // GNU computes a negative sequence in `long double` and starts this one at
        // `-18446744073709551616`.
        of(
            "-18446744073709551617 -18446744073709551615",
            "-18446744073709551617\n-18446744073709551616\n-18446744073709551615\n",
        ),
        // GNU prints `18446744073709551616` twice.
        of(
            "-w 18446744073709551615 18446744073709551617",
            "18446744073709551615\n18446744073709551616\n18446744073709551617\n",
        ),
        // GNU keeps the sign of a negative zero.
        of("-w -0 1", "00\n01\n"),
        of("-0 1", "0\n1\n"),
        of("--help", help),
        of("-w --he x", help),
        of("--version", "seq (Ken examples)\n"),
        // GNU is ended by SIGPIPE.
        gone,
    ];
    check_rows("each_divergence_is_as_stated", rows);
}

/// Promise class: normative compatibility vector. The same through `ken run`, and the tool's own
/// answer for a closed standard output, where GNU says `write error: Bad file descriptor`.
#[test]
fn ken_run_prints_a_sequence() {
    let printed = (
        Some(0),
        b"01,02,03,04,05,06,07,08,09,10\n".to_vec(),
        String::new(),
    );
    assert_eq!(ken_run("-ws, 10", ""), printed);
    let closed = (Some(0), Vec::new(), String::new());
    assert_eq!(ken_run("3", ">&-"), closed);
}
