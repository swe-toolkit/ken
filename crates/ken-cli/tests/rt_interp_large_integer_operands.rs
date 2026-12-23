//! RT-INTERP-LARGE-INTEGER-OPERANDS AC-1: under `ken run`, `bytes_at`,
//! `bytes_slice`, `add_uint64` and `wrapping_add_uint64` answer for operands
//! that do not fit a signed 64-bit integer.
//!
//! Durable invariants: each expected answer is the operation's specified one
//! (spec 38 §1.2, 18a §5), at and on both sides of each boundary.

use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

// Locally a run took under 3 s, checking included. The limit leaves room for a
// shared CI runner.
const LIMIT: Duration = Duration::from_secs(60);

const TWO_63: &str = "9223372036854775808";
const TWO_64: &str = "18446744073709551616";

/// `row` is one of the four helpers below applied to operands and an expected
/// answer. `zero` is computed from the argument, so no operand is a literal.
const HELPERS: &str = "program capabilities FS APartial

import Capability.Console.Text (write)
import Capability.Process.Exit (host_bind, host_console, host_pure)
import Data.Numeric.FixedWidth (intToUInt64)

fn at (abc : Bytes) (zero : Int) (index : Int) (byte : Int) : Bool =
  match bytes_at abc (add_int zero index) {
    None |-> eq_int byte (sub_int 0 1);
    Some found |-> eq_int (uint8_to_int found) byte
  }

fn slice (abc : Bytes) (zero : Int) (start : Int) (len : Int) (size : Int) : Bool =
  match bytes_slice abc (add_int zero start) (add_int zero len) {
    None |-> eq_int size (sub_int 0 1);
    Some found |-> eq_int (bytes_length found) size
  }

fn on_uint64 (f : UInt64 -> UInt64 -> UInt64) (zero : Int) (x : Int) (y : Int)
  (sum : Int) : Bool =
  match intToUInt64 (add_int zero x) {
    None |-> False;
    Some a |-> match intToUInt64 (add_int zero y) {
      None |-> False;
      Some b |-> eq_int (uint64_to_int (f a b)) sum
    }
  }

fn plus (abc : Bytes) (zero : Int) (x : Int) (y : Int) (sum : Int) : Bool =
  on_uint64 add_uint64 zero x y sum

fn wraps (abc : Bytes) (zero : Int) (x : Int) (y : Int) (sum : Int) : Bool =
  on_uint64 wrapping_add_uint64 zero x y sum

fn verdict (row : Bool) : Bytes =
  match row { True |-> bytes_encode \"y\"; False |-> bytes_encode \"n\" }
";

/// `ken run` of a program that prints `y` or `n` for each row: whether it
/// succeeded, its standard output and its standard error.
fn run(helper: &str, rows: &[&str]) -> (bool, String, String) {
    let verdicts = rows
        .iter()
        .rev()
        .fold("bytes_encode \"\"".to_owned(), |rest, row| {
            format!("bytes_concat (verdict ({helper} abc zero {row})) ({rest})")
        });
    let text = format!(
        "{HELPERS}
fn verdicts (abc : Bytes) (zero : Int) : Bytes = {verdicts}

proc main (input : ProcessInput) (_caps : ProgramCaps APartial)
  : HostIO APartial ExitCode visits [FS, Console] =
  match input {{ MkProcessInput arguments _ _ |-> match arguments {{
    Nil |-> host_pure APartial ExitCode (ExitCode.Failure 3);
    Cons abc _ |->
      host_bind APartial (Result IOError Unit) ExitCode
        (host_console APartial (Result IOError Unit)
          (write ConsoleStream.Stdout (verdicts abc (sub_int (bytes_length abc) 3))))
        (\\_. host_pure APartial ExitCode ExitCode.Success)
  }} }}
"
    );
    // Inside the checkout, so the program resolves the catalog.
    let directory = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    let path = |name: &str| directory.path().join(name);
    std::fs::write(path("program.ken"), text).unwrap();
    let file = |name: &str| std::fs::File::create(path(name)).unwrap();
    let mut child = Command::new(env!("CARGO_BIN_EXE_ken"))
        .arg("run")
        .arg(path("program.ken"))
        .args(["--", "abc"])
        .stdin(Stdio::null())
        .stdout(file("out"))
        .stderr(file("err"))
        .spawn()
        .unwrap();
    let started = Instant::now();
    let status = loop {
        if let Some(status) = child.try_wait().unwrap() {
            break status;
        }
        if started.elapsed() > LIMIT {
            child.kill().unwrap();
            child.wait().unwrap();
            panic!("no answer within {LIMIT:?}");
        }
        std::thread::sleep(Duration::from_millis(5));
    };
    let read = |name: &str| std::fs::read_to_string(path(name)).unwrap();
    (status.success(), read("out"), read("err"))
}

fn every_row_holds(helper: &str, rows: &[&str]) {
    let (success, out, err) = run(helper, rows);
    assert!(success, "{helper}: {err}");
    assert_eq!(out, "y".repeat(rows.len()), "{helper} rows {rows:?}: {err}");
}

/// The byte, or -1 for `None`. An index of 2^64 must not wrap to 0.
#[test]
fn bytes_at_answers_none_for_an_index_of_any_size() {
    every_row_holds(
        "at",
        &[
            "0 97",
            "2 99",
            "3 (sub_int 0 1)",
            "(sub_int 0 1) (sub_int 0 1)",
            "9223372036854775807 (sub_int 0 1)",
            &format!("{TWO_63} (sub_int 0 1)"),
            &format!("{TWO_64} (sub_int 0 1)"),
            &format!("(sub_int 0 {TWO_63}) (sub_int 0 1)"),
            "(sub_int 0 9223372036854775809) (sub_int 0 1)",
            &format!("(sub_int 0 {TWO_64}) (sub_int 0 1)"),
        ],
    );
}

/// The slice's length, or -1 for `None`, with each operand large in turn. The
/// last row's end does not fit 64 bits although its start does.
#[test]
fn bytes_slice_answers_none_for_a_span_of_any_size() {
    every_row_holds(
        "slice",
        &[
            "1 2 2",
            "3 0 0",
            "2 2 (sub_int 0 1)",
            &format!("0 {TWO_63} (sub_int 0 1)"),
            &format!("{TWO_63} 1 (sub_int 0 1)"),
            &format!("0 {TWO_64} (sub_int 0 1)"),
            &format!("{TWO_64} 1 (sub_int 0 1)"),
            "(sub_int 0 9223372036854775809) 1 (sub_int 0 1)",
            "0 (sub_int 0 9223372036854775809) (sub_int 0 1)",
            "18446744073709551615 1 (sub_int 0 1)",
        ],
    );
}

#[test]
fn add_uint64_adds_over_the_whole_type() {
    every_row_holds(
        "plus",
        &[
            "3 4 7",
            &format!("9223372036854775807 1 {TWO_63}"),
            &format!("{TWO_63} 1 9223372036854775809"),
            &format!("1 {TWO_63} 9223372036854775809"),
            "18446744073709551614 1 18446744073709551615",
        ],
    );
}

/// The checked sum has no value past 2^64 - 1, so the program stops, as it
/// does for the narrower widths. It must not print a wrapped sum.
#[test]
fn add_uint64_still_stops_on_overflow() {
    for row in ["18446744073709551615 1 0", &format!("{TWO_63} {TWO_63} 0")] {
        let (success, out, err) = run("plus", &[row]);
        assert!(!success, "{row}: {out}");
        assert_eq!(out, "", "{row}");
        assert!(err.contains("X0001"), "{row}: {err}");
    }
}

#[test]
fn wrapping_add_uint64_adds_modulo_two_to_the_64() {
    every_row_holds(
        "wraps",
        &[
            "3 4 7",
            &format!("{TWO_63} 1 9223372036854775809"),
            &format!("1 {TWO_63} 9223372036854775809"),
            &format!("{TWO_63} {TWO_63} 0"),
            "18446744073709551615 1 0",
            "18446744073709551615 18446744073709551615 18446744073709551614",
        ],
    );
}
