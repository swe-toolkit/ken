//! LANG-PRELUDE-BOOL-OPERATIONS-DERIVED: the `Bool` operations are the
//! functions of `Core.Classes.LawfulClasses`, and the prelude's narrowing
//! conversions, which used the old primitives, are matches.
//!
//! A program holds a list of checks, each a number, an answer and the answer
//! expected, and exits with the number of the first that differs. So one run
//! covers every row of a test, and its exit code names the row that fails.

use std::fmt::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

// Locally a `ken run` took 2 to 9 s, checking included, and a native build 5 to
// 12 s. The limit leaves room for a shared CI runner.
const LIMIT: Duration = Duration::from_secs(120);

const RESOURCE_PROFILE: &str = r#"{"runtime":{"invocation_epochs":18446744073709551615},"call_events":{"event_generations":18446744073709551615,"live_pending_slots":64},"invocation":{"nodes":4096,"words":16384,"data_bytes":65536,"native_int_limbs":4096},"persistent":{"nodes":4096,"words":16384,"data_bytes":65536,"native_int_limbs":4096}}"#;

const HEADER: &str = "program capabilities FS APartial

import Capability.Process.Exit (host_pure)
";

const CHECKS: &str = "
data Check = MkCheck Int Int Int

fn first_wrong (checks : List Check) : Int =
  match checks {
    Nil ↦ 0;
    Cons check rest ↦
      match check {
        MkCheck number answer expected ↦
          match eq_int answer expected { True ↦ first_wrong rest; False ↦ number }
      }
  }

fn bit (b : Bool) : Int = match b { True ↦ 1; False ↦ 0 }
";

/// `main` calls `row` with the length of its first argument.
const MAIN: &str = "
proc main (input : ProcessInput) (_caps : ProgramCaps APartial)
  : HostIO APartial ExitCode visits [FS] =
  match input {
    MkProcessInput arguments _ _ ↦
      match arguments {
        Nil ↦ host_pure APartial ExitCode (ExitCode.Failure 255);
        Cons first _ ↦
          let wrong = row (bytes_length first)
          in
            match eq_int wrong 0 {
              True ↦ host_pure APartial ExitCode ExitCode.Success;
              False ↦ host_pure APartial ExitCode (ExitCode.Failure (int_to_uint8_raw wrong))
            }
      }
  }
";

/// A program whose `row` is the first wrong one of `checks`, pairs of an
/// `Int` expression, which may use `n`, and its value.
fn with_checks(imports: &str, declarations: &str, checks: &[(String, i32)]) -> String {
    let mut list = String::new();
    for (index, (answer, expected)) in checks.iter().enumerate() {
        write!(
            list,
            "(Cons Check (MkCheck {} {answer} {expected})\n    ",
            index + 1
        )
        .unwrap();
    }
    list.push_str("(Nil Check)");
    list.push_str(&")".repeat(checks.len()));
    format!("{HEADER}{imports}{CHECKS}{declarations}\nfn row (n : Int) : Int =\n  first_wrong {list}\n{MAIN}")
}

/// A program on disk, inside the checkout so that it finds the catalog.
struct Program {
    directory: tempfile::TempDir,
    source: PathBuf,
}

impl Program {
    fn new(text: &str) -> Self {
        let directory = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
        let source = directory.path().join("program.ken");
        std::fs::write(&source, text).unwrap();
        Self { directory, source }
    }

    /// The exit code and standard error of `command`.
    fn finish(&self, command: &mut Command) -> (Option<i32>, String) {
        let errors = self.directory.path().join("stderr");
        let mut child = command
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(std::fs::File::create(&errors).unwrap())
            .spawn()
            .unwrap();
        let started = Instant::now();
        let code = loop {
            if let Some(status) = child.try_wait().unwrap() {
                break status.code();
            }
            if started.elapsed() > LIMIT {
                child.kill().unwrap();
                child.wait().unwrap();
                panic!("{command:?} took more than {LIMIT:?}");
            }
            std::thread::sleep(Duration::from_millis(5));
        };
        (code, std::fs::read_to_string(&errors).unwrap())
    }

    fn run(&self, argument: &str) -> (Option<i32>, String) {
        let mut command = Command::new(env!("CARGO_BIN_EXE_ken"));
        self.finish(command.arg("run").arg(&self.source).args(["--", argument]))
    }

    fn build(&self) -> PathBuf {
        let profile = self.directory.path().join("profile.json");
        std::fs::write(&profile, RESOURCE_PROFILE).unwrap();
        let artifact = self.directory.path().join("native");
        let mut command = Command::new(env!("CARGO_BIN_EXE_ken"));
        command
            .arg("native-build")
            .args([&self.source, &artifact, &profile]);
        let (code, errors) = self.finish(&mut command);
        assert_eq!(code, Some(0), "{errors}");
        artifact.join("ken-starter")
    }

    fn native(&self, artifact: &Path, argument: &str) -> (Option<i32>, String) {
        self.finish(Command::new(artifact).arg(argument))
    }
}

const BOOL_IMPORT: &str = "\nimport Core.Classes.LawfulClasses (bool_and, bool_not, bool_or)\n";

/// Each operation on every pair of operands, each operand both written and
/// computed, and in the two recursions that the primitives stopped.
fn bool_checks() -> Vec<(String, i32)> {
    let operands = [
        ("True", true),
        ("False", false),
        ("(eq_int n n)", true),
        ("(eq_int n 99)", false),
    ];
    let mut checks = Vec::new();
    for (a, x) in operands {
        checks.push((format!("(bit (bool_not {a}))"), i32::from(!x)));
        for (b, y) in operands {
            checks.push((format!("(bit (bool_and {a} {b}))"), i32::from(x && y)));
            checks.push((format!("(bit (bool_or {a} {b}))"), i32::from(x || y)));
        }
    }
    let list = |last: &str| format!("(Cons Int n (Cons Int {last} (Nil Int)))");
    checks.push((format!("(bit (all_positive {}))", list("5")), 1));
    checks.push((format!("(bit (all_positive {}))", list("0")), 0));
    checks.push(("(bit (even (Suc (Suc Zero))))".to_owned(), 1));
    checks.push(("(bit (even (Suc Zero)))".to_owned(), 0));
    checks
}

const RECURSIONS: &str = "
fn all_positive (xs : List Int) : Bool =
  match xs { Nil ↦ True; Cons x rest ↦ bool_and (leq_int 1 x) (all_positive rest) }

fn even (n : Nat) : Bool = match n { Zero ↦ True; Suc m ↦ bool_not (even m) }
";

/// Durable invariant (spec 33 section 6.1). MEASURED: in both lanes, each
/// operation on every pair of written and computed operands. CLAIMED: the form
/// of a `Bool` does not change an operation's answer. GAP: one computed form,
/// the result of a comparison.
#[test]
fn each_operation_answers_for_written_and_computed_operands() {
    let program = Program::new(&with_checks(BOOL_IMPORT, RECURSIONS, &bool_checks()));
    let passed = (Some(0), String::new());
    assert_eq!(program.run("xx"), passed, "ken run");
    let artifact = program.build();
    assert_eq!(program.native(&artifact, "xx"), passed, "native");
}

/// Durable invariant (spec 42 section 2 and 33 section 6.1). MEASURED: in both
/// lanes, the end of a program whose second operand divides by zero and is not
/// needed, and the same with a divisor of 2. CLAIMED: an operand is evaluated
/// before the operation, so its fault stops the program. GAP: the first
/// operand's fault is not measured.
#[test]
fn a_fault_in_an_unneeded_operand_stops_the_program() {
    for (operation, first, answer) in [
        ("bool_and", "eq_int n 99", 0),
        ("bool_or", "leq_int n 99", 1),
    ] {
        let row = format!(
            "\nfn row (n : Int) : Int =\n  match eq_int (bit ({operation} ({first}) (eq_int (div_int 14 (sub_int n 1)) 7))) {answer} {{ True ↦ 0; False ↦ 1 }}\n"
        );
        let program = Program::new(&format!("{HEADER}{BOOL_IMPORT}{CHECKS}{row}{MAIN}"));
        let passed = (Some(0), String::new());
        let artifact = program.build();
        assert_eq!(
            program.run("xxx"),
            passed,
            "ken run, {operation}, divisor 2"
        );
        assert_eq!(
            program.native(&artifact, "xxx"),
            passed,
            "native, {operation}, divisor 2"
        );
        let (code, errors) = program.run("x");
        assert_eq!(code, Some(101), "ken run, {operation}: {errors}");
        assert!(
            errors.contains("_int has zero divisor"),
            "{operation}: {errors}"
        );
        let (code, errors) = program.native(&artifact, "x");
        assert_eq!(code, Some(1), "native, {operation}: {errors}");
        assert!(
            errors.starts_with("ken native trap: "),
            "{operation}: {errors}"
        );
    }
}

/// Durable invariant (spec 33 section 6.1: one identity for each operation).
/// MEASURED: a program that names an old primitive is refused as an unbound
/// name. CLAIMED: the prelude has no second `Bool` operation. GAP: only the
/// three old names are tried.
#[test]
fn the_old_primitives_are_unbound() {
    for (name, call) in [
        ("and_bool", "and_bool True True"),
        ("or_bool", "or_bool True True"),
        ("not_bool", "not_bool True"),
    ] {
        let program = Program::new(&format!("fn uses (n : Int) : Bool = {call}\n"));
        let mut command = Command::new(env!("CARGO_BIN_EXE_ken"));
        let (code, errors) = program.finish(command.arg("check").arg(&program.source));
        assert_eq!(code, Some(1), "{name}: {errors}");
        assert!(
            errors.contains("UnboundName") && errors.contains(name),
            "{errors}"
        );
    }
}

/// A conversion's suffix, the function that widens again, and its bounds.
/// `USize`, `ISize` and `CInt` have the widths of this target.
const CONVERSIONS: [(&str, &str, i128, i128); 11] = [
    ("Int8", "int8", -(1 << 7), (1 << 7) - 1),
    ("Int16", "int16", -(1 << 15), (1 << 15) - 1),
    ("Int32", "int32", -(1 << 31), (1 << 31) - 1),
    ("Int64", "int64", -(1 << 63), (1 << 63) - 1),
    ("UInt8", "uint8", 0, (1 << 8) - 1),
    ("UInt16", "uint16", 0, (1 << 16) - 1),
    ("UInt32", "uint32", 0, (1 << 32) - 1),
    ("UInt64", "uint64", 0, (1 << 64) - 1),
    ("USize", "usize", 0, (1 << 64) - 1),
    ("ISize", "isize", -(1 << 63), (1 << 63) - 1),
    ("CInt", "cint", -(1 << 31), (1 << 31) - 1),
];

/// For each conversion that `keep` names, one below its least value, the
/// least, the greatest and one above. `n` is 2, so no operand is a literal.
fn conversions(keep: impl Fn(&str) -> bool) -> Program {
    let kept: Vec<_> = CONVERSIONS.iter().filter(|row| keep(row.0)).collect();
    let mut imports = String::new();
    let mut functions = String::new();
    let mut checks = Vec::new();
    for (name, snake, least, greatest) in kept {
        writeln!(imports, "\nimport Data.Numeric.FixedWidth (intTo{name})").unwrap();
        let (refused, accepted) = match *name {
            "USize" | "ISize" | "CInt" => ("Err _", "Ok x"),
            _ => ("None", "Some x"),
        };
        writeln!(
            functions,
            "\nfn as_{snake} (v : Int) : Int =\n  match intTo{name} v {{ {refused} ↦ 0; {accepted} ↦ match eq_int ({snake}_to_int x) v {{ True ↦ 1; False ↦ 2 }} }}"
        )
        .unwrap();
        for (value, expected) in [
            (least - 1, 0),
            (*least, 1),
            (*greatest, 1),
            (greatest + 1, 0),
        ] {
            let value = if value < 2 {
                format!("(sub_int n {})", 2 - value)
            } else {
                format!("(add_int n {})", value - 2)
            };
            checks.push((format!("(as_{snake} {value})"), expected));
        }
    }
    Program::new(&with_checks(&imports, &functions, &checks))
}

/// Durable invariant (spec 18a section 5.7). MEASURED: under `ken run`, every
/// narrowing conversion at its two limits and one beyond each. CLAIMED: a
/// conversion answers exactly the values of its type, unchanged. GAP: values
/// further out are not tried.
#[test]
fn every_narrowing_conversion_holds_at_its_limits() {
    let program = conversions(|_| true);
    assert_eq!(program.run("xx"), (Some(0), String::new()));
}

/// Durable invariant (spec 18a section 5.7). As above, natively, for the least
/// type and for the one whose upper limit does not fit 64 signed bits.
#[test]
fn native_narrowing_conversions_hold_at_their_limits() {
    let program = conversions(|name| name == "UInt8" || name == "UInt64");
    let artifact = program.build();
    assert_eq!(program.native(&artifact, "xx"), (Some(0), String::new()));
}
