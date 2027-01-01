//! RT-NATIVE-WRITE-AFTER-A-KEPT-QUOTIENT: a program keeps the answer of a division,
//! writes, and then writes what a nested match on a run-time value answers.
//!
//! A quotient that can fault is computed before the first write and kept as a word.
//! That word surrounds the later match, whose scrutinee `mk n` is a constructor that
//! the compiler takes apart while it builds the program. The second kind of row has
//! such a word in a field of that constructor itself.
//!
//! Durable invariant for every row. MEASURED: the two written octets and the exit
//! code, natively for an argument of each length from 1 to 8, and by `ken run` for
//! some of them, in the first row for all. CLAIMED: they are what the arithmetic
//! beside each row says, which this file computes itself, and a division by zero
//! stops the program before the first write. THE GAP: one shape of `main`, two
//! writes, and `div_int` as the fault. A field before the one that is matched first
//! was never seen to be a word, so no row has it.
#![cfg(all(target_os = "linux", target_env = "gnu"))]

use std::path::Path;
use std::process::Command;

/// `q` in `main`, and its value for `n`; `None` is a division by zero.
struct Kept {
    source: &'static str,
    value: fn(u8) -> Option<u8>,
}

/// The kept quotient: it faults for a multiple of 4.
const QUOTIENT: Kept = Kept {
    source: "div_int n (mod_int n 4)",
    value: |n| n.checked_div(n % 4),
};
const SUM: Kept = Kept {
    source: "add_int n (mod_int 7 4)",
    value: |n| Some(n + 3),
};
const PRODUCT: Kept = Kept {
    source: "add_int n (mul_int 7 4)",
    value: |n| Some(n + 28),
};
const NO_FAULT: Kept = Kept {
    source: "div_int n 4",
    value: |n| Some(n / 4),
};

/// `mk` and `f` for a constructor that holds an option.
const OPTION: &str = "
data D = P Int | Q (Option Int)
fn mk (n : Int) : D = match even n { True ↦ P (add_int n 3); False ↦ Q (held n) }
fn f (d : D) : Int = match d { P a ↦ a; Q None ↦ 8; Q (Some v) ↦ v }
";
const LIST: &str = "
data D = P Int | Q (List UInt8)
fn octets (n : Int) : List UInt8 =
  match eq_int n 3 { True ↦ Nil UInt8; False ↦ Cons UInt8 (int_to_uint8_raw n) (Nil UInt8) }
fn mk (n : Int) : D = match even n { True ↦ P (add_int n 3); False ↦ Q (octets n) }
fn f (d : D) : Int = match d { P a ↦ a; Q Nil ↦ 8; Q (Cons v _) ↦ uint8_to_int v }
";
const NUMBER: &str = "
data D = P Int | Q Int
fn mk (n : Int) : D = match even n { True ↦ P (add_int n 3); False ↦ Q n }
fn f (d : D) : Int = match d { P a ↦ a; Q v ↦ v }
";
const TWO_OPTIONS: &str = "
data D = P Int | Q (Option Int) (Option Int)
fn mk (n : Int) : D =
  match even n { True ↦ P (add_int n 3); False ↦ Q (held n) (held (sub_int n 2)) }
fn f (d : D) : Int = match d {
  P a ↦ a;
  Q None None ↦ 1;
  Q None (Some w) ↦ w;
  Q (Some v) None ↦ mul_int v 2;
  Q (Some v) (Some w) ↦ add_int (mul_int v 3) w }
";
/// A constructor of the same type stands behind the two options.
const TWO_OPTIONS_AND_A_TREE: &str = "
data D = L Int | N (Option Int) (Option Int) D
fn mk (n : Int) : D =
  match even n { True ↦ L (add_int n 3); False ↦ N (held n) (held (sub_int n 2)) (L n) }
fn g (d : D) : Int = match d { L a ↦ a; N _ _ _ ↦ 7 }
fn f (d : D) : Int = match d {
  L a ↦ a;
  N None None l ↦ g l;
  N None (Some w) l ↦ w;
  N (Some v) None l ↦ add_int v (g l);
  N (Some v) (Some w) l ↦ add_int (mul_int v 3) w }
";

/// `f (mk n)` for `OPTION` and `LIST`.
fn one_option(n: u8) -> u8 {
    match n {
        3 => 8,
        n if n % 2 == 0 => n + 3,
        n => n,
    }
}

/// What `held` answers in Ken.
fn held(n: i16) -> Option<i16> {
    (n != 3).then_some(n)
}

/// `main` for one constructor: `q` is kept, then `first` and `last` are written.
fn program(kept: &Kept, shape: &str, first: &str, last: &str) -> String {
    format!(
        "program capabilities FS FullAccess
import Capability.Console.Text (write)
import Capability.Process.Exit (host_bind, host_console, host_pure)
fn even (n : Int) : Bool = eq_int (mod_int n 2) 0
fn held (n : Int) : Option Int = match eq_int n 3 {{ True ↦ None Int; False ↦ Some Int n }}
{shape}
proc put (n : Int) : HostIO FullAccess (Result IOError Unit) visits [Console] =
  host_console FullAccess (Result IOError Unit)
    (write ConsoleStream.Stdout (list_to_bytes (Cons UInt8 (int_to_uint8_raw n) (Nil UInt8))))
proc main (input : ProcessInput) (_caps : ProgramCaps FullAccess) : HostIO FullAccess ExitCode visits [FS, Console] =
  match input {{ MkProcessInput arguments _ _ ↦ match arguments {{
    Nil ↦ host_pure FullAccess ExitCode (ExitCode.Failure 9);
    Cons argument _ ↦
      let n : Int = bytes_length argument in
      let q : Int = {} in
      host_bind FullAccess (Result IOError Unit) ExitCode (put ({first})) (λ_.
        host_bind FullAccess (Result IOError Unit) ExitCode (put ({last})) (λ_.
          host_pure FullAccess ExitCode (ExitCode.Failure 5))) }} }}
",
        kept.source
    )
}

/// Builds the program and runs it natively with an argument of every length, and
/// with `ken run` for the lengths in `interpreted`. `written` gives the two octets
/// for a length and its `q`.
#[track_caller]
fn check(kept: &Kept, program: &str, interpreted: &[u8], written: impl Fn(u8, u8) -> [u8; 2]) {
    // Under the workspace, so the program finds `catalog/packages` above it.
    let work = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    let source = work.path().join("program.ken");
    std::fs::write(&source, program).unwrap();
    let ken = env!("CARGO_BIN_EXE_ken");
    let artifact = work.path().join("artifact");
    let built = Command::new(ken)
        .arg("native-build")
        .args([&source, &artifact])
        .arg(
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("tests/fixtures/rt_native_result_join_phase/profile.json"),
        )
        .output()
        .unwrap();
    assert!(built.status.success(), "{built:?}");
    for length in EVERY {
        let argument = "x".repeat(length.into());
        let mut interpreter = Command::new(ken);
        interpreter.arg("run").arg(&source).arg("--");
        let native = Command::new(artifact.join("ken-starter"));
        for (lane, fault, mut command) in [
            ("ken run", (101, "div_int has zero divisor"), interpreter),
            ("native", (1, "ken native trap: "), native),
        ] {
            if lane == "ken run" && !interpreted.contains(&length) {
                continue;
            }
            let output = command.arg(&argument).output().unwrap();
            let stderr = String::from_utf8_lossy(&output.stderr);
            let holds = match (kept.value)(length) {
                Some(q) => {
                    output.stdout == written(length, q)
                        && stderr.is_empty()
                        && output.status.code() == Some(5)
                }
                None => {
                    output.stdout.is_empty()
                        && output.status.code() == Some(fault.0)
                        && stderr.contains(fault.1)
                }
            };
            assert!(holds, "{lane} with {length} octets: {output:?}");
        }
    }
}

/// 3 reaches the arm of `None`, an even number that of `P`, 4 and 8 the fault.
const EVERY: [u8; 8] = [1, 2, 3, 4, 5, 6, 7, 8];
/// One length for each way through the arms of an odd number.
const ODD: [u8; 3] = [3, 5, 7];

#[test]
fn a_nested_match_after_a_kept_quotient_and_a_write() {
    let text = program(&QUOTIENT, OPTION, "q", "f (mk n)");
    check(&QUOTIENT, &text, &EVERY, |n, q| [q, one_option(n)]);
}

/// These built before.
#[test]
fn the_same_after_a_value_that_cannot_fault() {
    for kept in [&SUM, &PRODUCT, &NO_FAULT] {
        let text = program(kept, OPTION, "q", "f (mk n)");
        check(kept, &text, &ODD, |n, q| [q, one_option(n)]);
    }
}

/// This built before.
#[test]
fn a_flat_match_after_a_kept_quotient_and_a_write() {
    let text = program(&QUOTIENT, NUMBER, "q", "f (mk n)");
    let answer = |n| if n % 2 == 0 { n + 3 } else { n };
    check(&QUOTIENT, &text, &ODD, |n, q| [q, answer(n)]);
}

#[test]
fn the_payload_is_a_list() {
    let text = program(&QUOTIENT, LIST, "q", "f (mk n)");
    check(&QUOTIENT, &text, &ODD, |n, q| [q, one_option(n)]);
}

/// The arms read `q` behind the fields that they bind, so an environment in another
/// order gives another octet.
#[test]
fn only_the_last_write_reads_the_quotient() {
    let last = "match mk n {
          P a ↦ add_int a (mul_int q 10);
          Q None ↦ add_int 8 (mul_int q 10);
          Q (Some v) ↦ add_int v (mul_int q 10) }";
    let text = program(&QUOTIENT, OPTION, "n", last);
    check(&QUOTIENT, &text, &ODD, |n, q| [n, one_option(n) + 10 * q]);
}

#[test]
fn two_kept_quotients() {
    let last = "match mk n {
          P a ↦ add_int a (add_int (mul_int q 10) (mul_int r 50));
          Q None ↦ add_int 8 (add_int (mul_int q 10) (mul_int r 50));
          Q (Some v) ↦ add_int v (add_int (mul_int q 10) (mul_int r 50)) }";
    let text = program(&QUOTIENT, OPTION, "q", last);
    let binding = "let r : Int = mod_int (add_int n 9) (mod_int n 4) in\n      host_bind";
    let text = text.replacen(
        "host_bind FullAccess (Result",
        &format!("{binding} FullAccess (Result"),
        1,
    );
    assert!(text.contains(binding));
    check(&QUOTIENT, &text, &ODD, |n, q| {
        [q, one_option(n) + 10 * q + 50 * ((n + 9) % (n % 4))]
    });
}

/// The second option is a word when the first is matched. No quotient is needed for
/// that.
#[test]
fn two_nested_fields_in_one_constructor() {
    for kept in [&SUM, &QUOTIENT] {
        let text = program(kept, TWO_OPTIONS, "q", "add_int (f (mk n)) q");
        check(kept, &text, &ODD, |n, q| {
            let m = i16::from(n);
            let answer = match (held(m), held(m - 2)) {
                _ if n % 2 == 0 => m + 3,
                (None, None) => 1,
                (None, Some(w)) => w,
                (Some(v), None) => 2 * v,
                (Some(v), Some(w)) => 3 * v + w,
            };
            [q, u8::try_from(answer).unwrap() + q]
        });
    }
}

#[test]
fn a_constructor_behind_two_nested_fields() {
    for kept in [&SUM, &QUOTIENT] {
        let text = program(kept, TWO_OPTIONS_AND_A_TREE, "q", "add_int (f (mk n)) q");
        check(kept, &text, &ODD, |n, q| {
            let m = i16::from(n);
            let answer = match (held(m), held(m - 2)) {
                _ if n % 2 == 0 => m + 3,
                (None, None) => m,
                (None, Some(w)) => w,
                (Some(v), None) => v + m,
                (Some(v), Some(w)) => 3 * v + w,
            };
            [q, u8::try_from(answer).unwrap() + q]
        });
    }
}
