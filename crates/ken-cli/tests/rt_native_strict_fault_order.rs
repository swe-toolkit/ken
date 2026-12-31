//! RT-NATIVE-STRICT-FAULT-ORDER AC-1, AC-2 and AC-3: a native program faults
//! where the interpreter does, after exactly the output the interpreter writes.
//!
//! Each row is one small program that divides by a number it is given and also
//! writes `x`. `ken native-build` builds it, then the artifact and `ken run`
//! run with the same arguments. The divisor is the length of the first
//! argument, so one binary shows both the fault and the ordinary result.
//!
//! **Promise classes.** That both lanes write the same output before the same
//! kind of end is a durable invariant (`spec/40-runtime/42-evaluation.md` §2,
//! `45 §4`). Each expected output and status is a normative compatibility
//! vector from strict evaluation. The `..._is_refused_not_...` row is a
//! transition sentinel, and names what retires it.
//!
//! **MEASURED:** stdout, and whether each lane faults or completes. **CLAIMED:**
//! native lowering runs every strict computation that can fault where the
//! interpreter runs it. **GAP:** `div_int` and `mod_int` are the only faults
//! here, and no row says which of two faults comes first.
//!
//! **Control.** Each row runs with divisor 2 as well, and must then complete, so
//! a refused build or a program that always traps cannot pass.

#![cfg(target_os = "linux")]

use std::path::{Path, PathBuf};
use std::process::Command;

const PRELUDE: &str = r#"program capabilities FS APartial

import Capability.Console.Text (write)

import Capability.Process.Exit (host_bind, host_console, host_pure)

data Two = MkTwo Int Int

proc put (text : String) : HostIO APartial (Result IOError Unit) visits [Console] =
  host_console APartial (Result IOError Unit) (write ConsoleStream.Stdout (bytes_encode text))

proc after (m : HostIO APartial ExitCode) : HostIO APartial ExitCode visits [Console] =
  host_bind APartial (Result IOError Unit) ExitCode (put "x") (λ_. m)

fn leave (q : Int) : HostIO APartial ExitCode =
  host_pure APartial ExitCode (ExitCode.Failure (int_to_uint8_raw q))

fn quotient_of (divisor : Int) : Int = div_int (6 : Int) divisor
"#;

/// Where a row's expression stands. The two are normalized differently: a call
/// in `main` can be reduced there, and a body of its own is lowered alone.
#[derive(Clone, Copy)]
enum Place {
    Main,
    Procedure,
}

/// `body` is a `HostIO APartial ExitCode` over `d`, the divisor, `flag`, the
/// length of the second argument, and `text`, the second argument's octets.
fn program(place: Place, helpers: &str, body: &str) -> String {
    let (declared, chosen) = match place {
        Place::Procedure => (
            format!(
                "proc body (d : Int) (flag : Int) (text : List UInt8) : \
                 HostIO APartial ExitCode visits [Console] =\n  {body}\n"
            ),
            "body (bytes_length first) (bytes_length second) (bytes_to_list second)".to_owned(),
        ),
        Place::Main => (
            String::new(),
            body.replace("{d}", "(bytes_length first)")
                .replace("{flag}", "(bytes_length second)")
                .replace("{text}", "(bytes_to_list second)"),
        ),
    };
    format!(
        "{PRELUDE}\n{helpers}\n{declared}
proc main (input : ProcessInput) (_caps : ProgramCaps APartial) : \
         HostIO APartial ExitCode visits [Console] =
  match input {{
    MkProcessInput arguments _ _ ↦
      match arguments {{
        Nil ↦ leave (99 : Int);
        Cons first later ↦
          match later {{
            Nil ↦ leave (98 : Int);
            Cons second _ ↦ {chosen}
          }}
      }}
  }}
"
    )
}

#[derive(Debug, PartialEq, Eq)]
enum End {
    /// Completed with this status and an empty stderr.
    Exit(i32),
    /// The interpreter names a zero divisor, or the starter reports a trap.
    /// Which trap line the starter prints is not part of the claim.
    Fault,
    Other(String),
}

struct Built {
    directory: tempfile::TempDir,
    source: PathBuf,
}

fn build(source_text: &str) -> Result<Built, String> {
    // Under the workspace, so the program finds `catalog/packages` above it.
    let directory = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    let source = directory.path().join("program.ken");
    std::fs::write(&source, source_text).unwrap();
    let profile = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/rt_native_result_join_phase/profile.json");
    let output = Command::new(env!("CARGO_BIN_EXE_ken"))
        .arg("native-build")
        .arg(&source)
        .arg(directory.path().join("artifact"))
        .arg(profile)
        .output()
        .unwrap();
    if output.status.success() {
        Ok(Built { directory, source })
    } else {
        Err(String::from_utf8_lossy(&output.stderr).into_owned())
    }
}

impl Built {
    fn native(&self, arguments: &[&str]) -> (String, End) {
        let starter = self.directory.path().join("artifact/ken-starter");
        let mut command = Command::new(starter);
        observe(command.args(arguments), 1, |stderr| {
            stderr.starts_with("ken native trap: ")
        })
    }

    fn interpreted(&self, arguments: &[&str]) -> (String, End) {
        let mut command = Command::new(env!("CARGO_BIN_EXE_ken"));
        command.arg("run").arg(&self.source).arg("--");
        observe(command.args(arguments), 101, |stderr| {
            stderr.contains("_int has zero divisor")
        })
    }
}

fn observe(
    command: &mut Command,
    fault_status: i32,
    is_fault: impl Fn(&str) -> bool,
) -> (String, End) {
    let output = command.output().unwrap();
    let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
    let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
    let end = match output.status.code() {
        Some(code) if code == fault_status && is_fault(&stderr) => End::Fault,
        Some(code) if stderr.is_empty() => End::Exit(code),
        _ => End::Other(format!("{}: {stderr}", output.status)),
    };
    (stdout, end)
}

/// Checks each `(first argument, second argument, stdout, end)` in both lanes.
#[track_caller]
fn assert_rows(source_text: &str, rows: &[(&str, &str, &str, End)]) {
    let built = build(source_text).unwrap_or_else(|error| panic!("native build: {error}"));
    for (first, second, stdout, end) in rows {
        let arguments = [*first, *second];
        let interpreted = built.interpreted(&arguments);
        assert_eq!(
            (interpreted.0.as_str(), &interpreted.1),
            (*stdout, end),
            "{arguments:?}: interpreter"
        );
        let native = built.native(&arguments);
        assert_eq!(
            (native.0.as_str(), &native.1),
            (*stdout, end),
            "{arguments:?}: native"
        );
    }
}

/// Divisor 0 faults after `before`; divisor 2 completes with `x` and `status`.
#[track_caller]
fn assert_faults_after(before: &str, source_text: &str, completed: &str, status: i32) {
    assert_rows(
        source_text,
        &[
            ("", "z", before, End::Fault),
            ("ab", "z", completed, End::Exit(status)),
        ],
    );
}

// AC-1: one row for each shape the frame names.

#[test]
fn a_let_read_after_the_write_faults_before_it() {
    let source = program(
        Place::Procedure,
        "",
        "let q : Int = div_int (6 : Int) d in after (leave q)",
    );
    assert_faults_after("", &source, "x", 3);
}

#[test]
fn a_let_never_read_still_faults() {
    let source = program(
        Place::Main,
        "",
        "let q : Int = div_int (6 : Int) {d} in after (leave (5 : Int))",
    );
    assert_faults_after("", &source, "x", 5);
}

#[test]
fn a_let_read_in_one_branch_faults_whichever_branch_is_taken() {
    let source = program(
        Place::Procedure,
        "",
        "let q : Int = div_int (6 : Int) d in after
    (match eq_int flag (0 : Int) { True ↦ leave (5 : Int); False ↦ leave q })",
    );
    assert_rows(
        &source,
        &[
            ("", "", "", End::Fault),
            ("", "z", "", End::Fault),
            ("ab", "", "x", End::Exit(5)),
            ("ab", "z", "x", End::Exit(3)),
        ],
    );
}

#[test]
fn an_argument_faults_before_the_body_writes() {
    let source = program(
        Place::Main,
        "proc finish (q : Int) : HostIO APartial ExitCode visits [Console] = after (leave q)\n",
        "finish (div_int (6 : Int) {d})",
    );
    assert_faults_after("", &source, "x", 3);
}

#[test]
fn a_constructor_field_faults_before_the_arm_writes() {
    let source = program(
        Place::Procedure,
        "",
        "match MkTwo (div_int (6 : Int) d) (3 : Int) { MkTwo a _ ↦ after (leave a) }",
    );
    assert_faults_after("", &source, "x", 3);
}

#[test]
fn a_constructor_field_the_arm_drops_still_faults() {
    let source = program(
        Place::Procedure,
        "",
        "match MkTwo (div_int (6 : Int) d) (3 : Int) { MkTwo _ b ↦ after (leave b) }",
    );
    assert_faults_after("", &source, "x", 3);
}

#[test]
fn a_helper_call_faults_where_it_is_called() {
    let source = program(
        Place::Procedure,
        "",
        "let q : Int = quotient_of d in after (leave (5 : Int))",
    );
    assert_faults_after("", &source, "x", 5);
}

#[test]
fn a_recursive_call_faults_where_it_is_called() {
    let source = program(
        Place::Procedure,
        "fn countdown (left : List UInt8) (divisor : Int) : Int =
  match left {
    Nil ↦ div_int (6 : Int) divisor;
    Cons _ rest ↦ countdown rest divisor
  }
",
        "let q : Int = countdown text d in after (leave (5 : Int))",
    );
    assert_faults_after("", &source, "x", 5);
}

// The rest of the ruling's rows (evt_39dhwz72909wk, section 6).

#[test]
fn a_fault_after_a_write_keeps_that_write() {
    let source = program(
        Place::Procedure,
        "",
        "host_bind APartial (Result IOError Unit) ExitCode (put \"p\")
    (λ_. let q : Int = div_int (6 : Int) d in after (leave q))",
    );
    assert_faults_after("p", &source, "px", 3);
}

#[test]
fn a_second_fault_that_depends_on_the_first_keeps_its_place() {
    let source = program(
        Place::Procedure,
        "",
        "let q : Int = add_int (quotient_of d) (mod_int (6 : Int) d) in
    let r : Int = quotient_of q in after (leave r)",
    );
    assert_faults_after("", &source, "x", 2);
}

/// The recursive function never uses what it computes.
#[test]
fn a_recursive_function_that_drops_a_known_callback_still_faults() {
    let source = program(
        Place::Procedure,
        "fn go (fuel : Nat) (n : Int) (k : Int → Int) : Int =
  match fuel {
    Zero ↦ 3;
    Suc smaller ↦ let u : Int = k n in go smaller n k
  }
",
        "let q : Int = go (Suc (Suc Zero)) d (λv. div_int (6 : Int) v) in after (leave q)",
    );
    assert_faults_after("", &source, "x", 3);
}

/// `iter` recurses on a run-time list, so its body stays a unit of its own and
/// does not show what `f` is.
#[test]
fn a_call_of_an_unknown_function_still_faults() {
    let source = program(
        Place::Procedure,
        "fn iter (f : Int → Int) (left : List UInt8) (a : Int) : Int =
  match left {
    Nil ↦ a;
    Cons _ rest ↦ let u : Int = f a in iter f rest a
  }
",
        "let q : Int = iter (λv. div_int (6 : Int) v) (bytes_to_list (bytes_encode \"abc\")) d in
    after (leave (3 : Int))",
    );
    assert_faults_after("", &source, "x", 3);
}

#[test]
fn an_argument_a_recursive_function_drops_still_faults() {
    let source = program(
        Place::Procedure,
        "fn drop (left : List UInt8) (q : Int) : Int =
  match left {
    Nil ↦ 3;
    Cons _ rest ↦ drop rest q
  }
",
        "let q : Int = drop text (div_int (6 : Int) d) in after (leave q)",
    );
    assert_faults_after("", &source, "x", 3);
}

/// `after` writes before it performs its argument, but computing the argument
/// comes first.
#[test]
fn a_host_computation_passed_as_an_argument_faults_before_the_callee_writes() {
    let source = program(
        Place::Procedure,
        "",
        "after (let q : Int = div_int (6 : Int) d in
    host_bind APartial (Result IOError Unit) ExitCode (put \"m\") (λ_. leave q))",
    );
    assert_faults_after("", &source, "xm", 3);
}

/// Projecting one side of a pair does not run a binder for the other side, so
/// this is the row that needs normalization to bind a value's fields itself. A
/// constructor's arm binds every field already.
#[test]
fn the_side_of_a_pair_that_is_not_projected_still_faults() {
    let source = program(
        Place::Procedure,
        "fn both (divisor : Int) : (a : Int) × Int = (div_int (6 : Int) divisor, (3 : Int))\n",
        "let q : Int = (both d).2 in after (leave q)",
    );
    assert_faults_after("", &source, "x", 3);
}

/// The same projection when the pair comes from a call whose premise has the
/// callee's type only once the recursive `small` unfolds.
#[test]
fn the_unprojected_side_of_a_refined_call_still_faults() {
    let source = program(
        Place::Procedure,
        "fn Holds (b : Bool) : Prop = Equal Bool b True
fn small (n : Nat) : Bool = match n { Zero ↦ True; Suc m ↦ small m }
theorem small_holds (n : Nat) : Holds (small n) =
  match n { Zero ↦ Proved; Suc m ↦ small_holds m }
fn both (divisor : Int) (k : Nat) (p : Holds (small k)) : (a : Int) × Int =
  (div_int (6 : Int) divisor, (3 : Int))
fn second (divisor : Int) (k : Nat) (p : Holds (small (Suc k))) : Int = (both divisor k p).2
",
        "after (leave (second d Zero (small_holds (Suc Zero))))",
    );
    assert_faults_after("", &source, "x", 3);
}

/// The same projection when a recursive function computes the pair's type. The
/// second type is the control: the same type, written out.
#[test]
fn the_unprojected_side_of_a_pair_whose_type_is_computed_still_faults() {
    for pair in ["Computed (Suc Zero)", "(a : Int) × Int"] {
        let helpers = format!(
            "fn Computed (n : Nat) : Type = match n {{ Zero ↦ (a : Int) × Int; Suc m ↦ Computed m }}
fn both (divisor : Int) : {pair} = (div_int (6 : Int) divisor, (3 : Int))
"
        );
        let source = program(Place::Procedure, &helpers, "after (leave (both d).2)");
        assert_faults_after("", &source, "x", 3);
    }
}

/// LANG-NATIVE-PAIR-BEHIND-A-LET AC-3: a recursive function gets a record whose number has
/// a name in front of it, because the record reads it more than once. The division is in the
/// field that nobody reads, or in the number itself, and it runs before the write or after it.
#[test]
fn a_record_behind_a_let_faults_where_it_is_made() {
    let helpers = "record Made { low : Int, high : Int, unread : Int }
fn go (m : Made) (n : Nat) (acc : Int) : Int =
  match n { Zero ↦ add_int acc m.low; Suc k ↦ go m k (add_int acc m.high) }
fn by (n : Int) : Made = { low = mul_int n 3, high = add_int n 4, unread = div_int 6 n }
";
    for (number, status) in [("(mul_int d 1)", 18), ("(div_int 6 d)", 23)] {
        let value = format!("(go (by {number}) (Suc (Suc Zero)) 0)");
        let source = program(Place::Procedure, helpers, &format!("after (leave {value})"));
        assert_faults_after("", &source, "x", status);
        let later = format!(
            "host_bind APartial (Result IOError Unit) ExitCode (put \"x\") (λ_. leave {value})"
        );
        let source = program(Place::Procedure, helpers, &later);
        assert_faults_after("x", &source, "x", status);
    }
}

#[test]
fn a_function_value_faults_only_when_it_is_called() {
    let source = program(
        Place::Procedure,
        "",
        "let f : Int → Int = λv. div_int (6 : Int) v in
    host_bind APartial (Result IOError Unit) ExitCode (put \"x\") (λ_. leave (f d))",
    );
    assert_faults_after("x", &source, "x", 3);
}

// RT-NATIVE-FAULT-ORDER-FUNCTION-RESULT AC-1: a call that divides and then
// returns a function has already faulted, whether or not the function is used.

/// Divides, then returns a function.
const DIVIDES: &str = "fn k (d : Int) : Int → Int =
  let q : Int = div_int (6 : Int) d in λx. add_int q x
";

/// The function that comes back is chosen by a `match` on the quotient.
const CHOOSES: &str = "fn k (d : Int) : Int → Int =
  match eq_int (div_int (6 : Int) d) (3 : Int) {
    True ↦ λx. add_int (3 : Int) x;
    False ↦ λx. x
  }
";

/// A recursive function that takes a function, and one to partially apply.
const TOTAL: &str = "fn scale (k : Int) (x : Int) : Int = mul_int k x
fn total (f : Int → Int) (left : List UInt8) (a : Int) : Int =
  match left {
    Nil ↦ a;
    Cons _ rest ↦ total f rest (add_int a (f (1 : Int)))
  }
";

const AFTER_X: &str = "host_bind APartial (Result IOError Unit) ExitCode (put \"x\")";

#[test]
fn a_call_that_returns_a_function_nobody_reads_still_faults() {
    for helpers in [DIVIDES, CHOOSES] {
        let source = program(
            Place::Procedure,
            helpers,
            "let g : Int → Int = k d in after (leave (5 : Int))",
        );
        assert_faults_after("", &source, "x", 5);
    }
}

#[test]
fn a_call_that_returns_a_function_faults_before_the_function_is_used() {
    for helpers in [DIVIDES, CHOOSES] {
        let source = program(
            Place::Procedure,
            helpers,
            &format!("let g : Int → Int = k d in {AFTER_X} (λ_. leave (g (1 : Int)))"),
        );
        assert_faults_after("", &source, "x", 4);
    }
}

#[test]
fn a_function_in_an_unread_constructor_field_still_faults() {
    for helpers in [DIVIDES, CHOOSES] {
        let source = program(
            Place::Procedure,
            &format!("{helpers}data Holder = MkHolder (Int → Int) Int\n"),
            "match MkHolder (k d) (3 : Int) { MkHolder _ b ↦ after (leave b) }",
        );
        assert_faults_after("", &source, "x", 3);
    }
}

#[test]
fn a_recursive_call_that_returns_an_unread_function_still_faults() {
    let source = program(
        Place::Procedure,
        "fn k (left : List UInt8) (d : Int) : Int → Int =
  match left {
    Nil ↦ let q : Int = div_int (6 : Int) d in λx. add_int q x;
    Cons _ rest ↦ k rest d
  }
",
        "let g : Int → Int = k text d in after (leave (5 : Int))",
    );
    assert_faults_after("", &source, "x", 5);
}

/// What `host_bind` runs next is an argument too, so it is computed first.
#[test]
fn a_computed_continuation_faults_before_the_write_it_follows() {
    let source = program(
        Place::Procedure,
        "fn next (d : Int) : Result IOError Unit → HostIO APartial ExitCode =
  let q : Int = div_int (6 : Int) d in λ_. leave q
",
        &format!("{AFTER_X} (next d)"),
    );
    assert_faults_after("", &source, "x", 3);
}

/// `total` stays a call, and native lowering takes its function argument only as
/// a written lambda, so the division has to be bound before the call.
#[test]
fn a_function_argument_of_a_recursive_call_faults_before_the_call() {
    for (argument, status) in [("scale (div_int (6 : Int) d)", 3), ("k d", 4)] {
        let source = program(
            Place::Procedure,
            &format!("{TOTAL}{DIVIDES}"),
            &format!("after (leave (total ({argument}) text (0 : Int)))"),
        );
        assert_faults_after("", &source, "x", status);
    }
}

/// The function comes back from an arm that itself divides. The division runs when
/// the arm is chosen, before the write, whether the function is read or not. With an
/// empty second argument the other arm is chosen, and a zero divisor does not fault.
#[test]
fn a_function_from_an_arm_that_divides_faults_before_the_write() {
    for (answer, divided, other) in [("5 : Int", 5, 5), ("g (1 : Int)", 4, 1)] {
        let source = program(
            Place::Procedure,
            "fn k (d : Int) (flag : Int) : Int → Int =
  match eq_int flag (0 : Int) {
    True ↦ λx. x;
    False ↦ let q : Int = div_int (6 : Int) d in λx. add_int q x
  }
",
            &format!("let g : Int → Int = k d flag in after (leave ({answer}))"),
        );
        assert_rows(
            &source,
            &[
                ("", "z", "", End::Fault),
                ("ab", "z", "x", End::Exit(divided)),
                ("", "", "x", End::Exit(other)),
            ],
        );
    }
}

/// A recursive function that calls `f a` through `call`, then goes on with
/// `next`. It stays a unit of its own, so it does not show what `f` is.
fn calls_through(call: &str, next: &str) -> String {
    format!(
        "fn same (f : Int → Int) : Int → Int = f
fn pick (n : Int) (f : Int → Int) : Int → Int =
  match eq_int n (7 : Int) {{ True ↦ λx. x; False ↦ f }}
fn go (left : List UInt8) (f : Int → Int) (a : Int) : Int =
  match left {{
    Nil ↦ f (2 : Int);
    Cons _ rest ↦ let u : Int = {call} in go rest f {next}
  }}
"
    )
}

#[test]
fn an_unknown_function_reached_through_a_value_still_faults() {
    for (call, next) in [
        ("f a", "a"),
        ("same f a", "a"),
        ("(f, a).1 a", "a"),
        // A `match` chooses between a lambda and the function. The second row
        // also reads what the call gives.
        ("pick a f a", "a"),
        ("pick a f a", "u"),
    ] {
        let source = program(
            Place::Procedure,
            &calls_through(call, next),
            "let q : Int = go text (λv. div_int (6 : Int) v) d in after (leave (5 : Int))",
        );
        assert_faults_after("", &source, "x", 5);
    }
}

// A division that a program only reaches later is not a fault now.

#[test]
fn a_division_in_a_later_continuation_of_an_arm_waits_for_it() {
    let source = program(
        Place::Procedure,
        "",
        "after (match eq_int flag (0 : Int) {
    True ↦ leave (5 : Int);
    False ↦ host_bind APartial (Result IOError Unit) ExitCode (put \"b\")
      (λ_. leave (div_int (6 : Int) d))
  })",
    );
    assert_rows(
        &source,
        &[
            ("", "", "x", End::Exit(5)),
            ("", "z", "xb", End::Fault),
            ("ab", "z", "xb", End::Exit(3)),
        ],
    );
}

/// A host computation chosen by the quotient: the choice is made now, and
/// performed after the write.
#[test]
fn a_division_that_chooses_a_host_computation_faults_before_the_write() {
    let source = program(
        Place::Procedure,
        "",
        "after (match eq_int (div_int (6 : Int) d) (0 : Int) {
    True ↦ leave (5 : Int);
    False ↦ leave (4 : Int)
  })",
    );
    assert_faults_after("", &source, "x", 4);
}

// AC-3: a fault in the branch that is not taken does not happen.

#[test]
fn a_host_computation_in_an_untaken_branch_does_not_fault() {
    let source = program(
        Place::Procedure,
        "",
        "host_bind APartial Int ExitCode
    (match eq_int flag (0 : Int) {
      True ↦ host_pure APartial Int (5 : Int);
      False ↦ host_pure APartial Int (div_int (6 : Int) d)
    })
    (λr. after (leave r))",
    );
    assert_rows(
        &source,
        &[
            ("", "", "x", End::Exit(5)),
            ("", "z", "", End::Fault),
            ("ab", "z", "x", End::Exit(3)),
        ],
    );
}

#[test]
fn an_unread_value_from_an_untaken_branch_does_not_fault() {
    let source = program(
        Place::Procedure,
        "",
        "let q : Int = match eq_int flag (0 : Int) {
      True ↦ 5;
      False ↦ div_int (6 : Int) d
    } in after (leave (3 : Int))",
    );
    assert_rows(
        &source,
        &[
            ("", "", "x", End::Exit(3)),
            ("", "z", "", End::Fault),
            ("ab", "z", "x", End::Exit(3)),
        ],
    );
}

/// Transition sentinel. `m` is a host computation chosen by a `match`, one arm
/// can fault, and `m` is performed only after a write. Native lowering cannot
/// yet hold such a value, so it refuses the program. Building it anyway would
/// print `x` before the fault. Retired by the change that lowers a stored host
/// computation; this program then becomes an ordinary row: a fault with empty
/// output.
#[test]
fn a_chosen_host_computation_that_can_fault_is_refused_not_reordered() {
    let source = program(
        Place::Procedure,
        "",
        "let m : HostIO APartial ExitCode = match eq_int flag (0 : Int) {
      True ↦ leave (5 : Int);
      False ↦ leave (div_int (6 : Int) d)
    } in after m",
    );
    let refusal = build(&source)
        .err()
        .expect("the program is refused, or its row needs promoting");
    assert!(
        refusal.contains("error[E0079]")
            && refusal.contains("the continuation returns a variable that may hold a computation"),
        "{refusal}"
    );
}

// AC-2: the four cases of `conformance/runtime/evaluation/seed-strict-faults.md`.
// Their divisors are literals, so each divisor is its own program.

/// `cell` writes one item, and a new line after it when `i` is a multiple of
/// `width`.
const CELL: &str = r#"
proc cell (i : Int) (width : Int) : HostIO APartial (Result IOError Unit) visits [Console] =
  match eq_int (mod_int i width) (0 : Int) { True ↦ put "o\n"; False ↦ put "o" }
"#;

/// Runs `write` once and exits with 3. The width is the first argument's
/// length and the item's number is the second's.
#[track_caller]
fn assert_one_write_chosen_by_a_quotient(helpers: &str, write: &str) {
    let body =
        format!("host_bind APartial (Result IOError Unit) ExitCode ({write}) (λ_. leave (3 : Int))");
    let source = program(Place::Main, helpers, &body);
    assert_rows(
        &source,
        &[
            ("ab", "abcde", "o", End::Exit(3)),
            ("ab", "abcd", "o\n", End::Exit(3)),
            ("", "abcd", "", End::Fault),
        ],
    );
}

#[test]
fn a_quotient_that_chooses_a_write_faults_before_it() {
    assert_one_write_chosen_by_a_quotient(CELL, "cell {flag} {d}");
}

#[test]
fn a_quotient_that_chooses_a_write_in_place_faults_before_it() {
    let write = r#"match eq_int (mod_int {flag} {d}) (0 : Int) { True ↦ put "o\n"; False ↦ put "o" }"#;
    assert_one_write_chosen_by_a_quotient("", write);
}

#[test]
fn a_quotient_in_a_pure_helper_that_chooses_a_write_faults_before_it() {
    let helpers = r#"
fn multiple (i : Int) (width : Int) : Bool = eq_int (mod_int i width) (0 : Int)

proc cell (i : Int) (width : Int) : HostIO APartial (Result IOError Unit) visits [Console] =
  match multiple i width { True ↦ put "o\n"; False ↦ put "o" }
"#;
    assert_one_write_chosen_by_a_quotient(helpers, "cell {flag} {d}");
}

#[test]
fn a_let_bound_quotient_that_chooses_a_write_faults_before_it() {
    let helpers = r#"
proc cell (i : Int) (width : Int) : HostIO APartial (Result IOError Unit) visits [Console] =
  let left : Int = mod_int i width in
  match eq_int left (0 : Int) { True ↦ put "o\n"; False ↦ put "o" }
"#;
    assert_one_write_chosen_by_a_quotient(helpers, "cell {flag} {d}");
}

/// A new line after every `width` items, one item for each octet of `text`.
#[test]
fn a_loop_that_starts_a_new_line_by_a_quotient_faults_before_its_first_write() {
    let helpers = format!(
        r#"{CELL}
proc cells (items : List UInt8) (i : Int) (width : Int) : HostIO APartial ExitCode visits [Console] =
  match items {{
    Nil ↦ leave (3 : Int);
    Cons _ rest ↦ host_bind APartial (Result IOError Unit) ExitCode (cell i width)
      (λ_. cells rest (add_int i (1 : Int)) width)
  }}
"#
    );
    let source = program(Place::Main, &helpers, "cells {text} (1 : Int) {d}");
    assert_rows(
        &source,
        &[
            ("ab", "abcde", "oo\noo\no", End::Exit(3)),
            ("abc", "abcdef", "ooo\nooo\n", End::Exit(3)),
            ("", "abcde", "", End::Fault),
            ("", "", "", End::Exit(3)),
        ],
    );
}

#[track_caller]
fn assert_conformance_case(before: &str, body: &str, completed: &str, status: i32) {
    for (divisor, stdout, end) in [
        ("0", before, End::Fault),
        ("2", completed, End::Exit(status)),
    ] {
        let source = format!(
            "{PRELUDE}
proc main (_input : ProcessInput) (_caps : ProgramCaps APartial) : \
             HostIO APartial ExitCode visits [Console] =
  {}
",
            body.replace("{divisor}", divisor)
        );
        assert_rows(&source, &[("", "", stdout, end)]);
    }
}

#[test]
fn conformance_unread_strict_division_faults() {
    assert_conformance_case(
        "",
        "let quotient = div_int 6 {divisor} in host_pure APartial ExitCode ExitCode.Success",
        "",
        0,
    );
}

#[test]
fn conformance_read_strict_division_faults() {
    assert_conformance_case(
        "",
        "let quotient = div_int 6 {divisor} in
    match eq_int quotient 3 {
      True ↦ host_pure APartial ExitCode ExitCode.Success;
      False ↦ host_pure APartial ExitCode (ExitCode.Failure 2)
    }",
        "",
        0,
    );
}

#[test]
fn conformance_strict_fault_precedes_later_effect() {
    assert_conformance_case(
        "",
        "let quotient = div_int 6 {divisor} in
    host_bind APartial (Result IOError Unit) ExitCode (put \"x\")
      (λ_. host_pure APartial ExitCode (ExitCode.Failure (int_to_uint8_raw quotient)))",
        "x",
        3,
    );
}

#[test]
fn conformance_strict_fault_preserves_prior_effect() {
    assert_conformance_case(
        "p",
        "host_bind APartial (Result IOError Unit) ExitCode (put \"p\")
    (λ_. let quotient = div_int 6 {divisor} in
      host_bind APartial (Result IOError Unit) ExitCode (put \"x\")
        (λ_. host_pure APartial ExitCode (ExitCode.Failure (int_to_uint8_raw quotient))))",
        "px",
        3,
    );
}
