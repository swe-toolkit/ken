//! RT-INTERP-TYPE-ARGUMENT-FAULTS: a type that a program passes on is not a
//! computation (`42 §3.2`). A division by zero in it raises no fault, and the
//! value beside it is computed as before.
//!
//! RT-INTERP-EQUATION-SIDE-FAULTS: nor are the two sides of the equation that a
//! value is moved along. They belong to the type of its proof.
//!
//! RT-INTERP-OVERFLOW-IN-AN-EQUATION-SIDE: such a side can lack a value for
//! another reason than a zero divisor. It then keeps its operation all the same.
//!
//! RT-INTERP-STUCK-MATCH-IN-AN-EQUATION-SIDE: a side can match on such a number.
//! It then keeps its branches and what they mention.
//!
//! The fixture has one constant for each place where a type can stand. `ken run`
//! prints each of them from a program of its own, so a failure names the place;
//! native programs print a group at a time, since building them takes longer.
#![cfg(all(target_os = "linux", target_env = "gnu"))]

use std::fs;
use std::os::unix::fs::symlink;
use std::path::Path;
use std::process::{Command, Output};

const KEN: &str = env!("CARGO_BIN_EXE_ken");
const HEADER: &str = "\
program capabilities FS APartial
import Capability.Console.Text (write)
import Capability.Process.Exit (host_bind, host_console, host_pure)
";
const FIXTURE: &str = include_str!("fixtures/rt_interp_type_argument.ken");
const MAIN: &str = r#"
fn digit (n : Nat) : String =
  match n { Zero ↦ "0\n"; Suc m ↦ match m { Zero ↦ "1\n"; Suc _ ↦ "2\n" } }
proc show (n : Nat) : HostIO APartial (Result IOError Unit) visits [Console] =
  host_console APartial (Result IOError Unit) (write ConsoleStream.Stdout (bytes_encode (digit n)))
proc main (_input : ProcessInput) (_caps : ProgramCaps APartial)
    : HostIO APartial ExitCode visits [Console] =
"#;
const PROFILE: &str = concat!(
    r#"{"runtime":{"invocation_epochs":18446744073709551615},"#,
    r#""call_events":{"event_generations":18446744073709551615,"live_pending_slots":256},"#,
    r#""invocation":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536},"#,
    r#""persistent":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536}}"#,
);

/// The answers and their values. The fixture proves each but `beside_a_value`.
const ANSWERS: [&[(&str, &str)]; 8] = [
    &[
        ("of_constructor", "1"),
        ("under_cast", "1"),
        ("in_pair", "1"),
        ("in_list", "1"),
    ],
    &[
        ("named_type", "1"),
        ("claimed", "1"),
        ("of_function", "1"),
        ("family", "1"),
    ],
    &[
        ("proposition", "1"),
        ("matched", "1"),
        ("let_name", "2"),
        ("pair_part", "2"),
        ("below_let", "2"),
    ],
    &[
        ("generic_body", "1"),
        ("composed", "1"),
        ("variable_field", "1"),
        ("beside_a_value", "1"),
    ],
    // Along an equation. `uncalled` is a row for the fault alone: it does not
    // read the moved value, so it answers 1 also where the sides disagree.
    &[
        ("uncalled", "1"),
        ("moved", "1"),
        ("moved_and_called", "1"),
        ("same_operation", "1"),
        ("named_operation", "1"),
        ("same_match", "1"),
        ("shared_part", "1"),
    ],
    // Along an equation whose sides match on the stuck number.
    &[
        ("named_match", "1"),
        ("sum_over_match", "1"),
        ("match_on_match", "1"),
        ("branch_with_number", "1"),
        ("branch_with_function", "1"),
    ],
    // Along an equation whose sides are out of range.
    &[
        ("sum_overflows", "1"),
        ("sum_under_a_name", "1"),
        ("unsigned_sum_overflows", "1"),
        ("negation_overflows", "1"),
    ],
    &[
        ("overflow_in_a_list", "1"),
        ("overflow_in_a_sum", "1"),
        ("overflow_read_before", "1"),
    ],
];
const FAULTS: [&str; 10] = [
    "beside_a_fault",
    "value_fault",
    "field_fault",
    "second_use_fault",
    "second_use_inside_fault",
    "second_half_fault",
    "outer_half_fault",
    "inner_half_fault",
    "moved_fault",
    "after_move_fault",
];

/// Two sides made equal by an axiom, and a value moved along them.
const POSTULATED: &str = "
const first : TYPE = FIRST

const second : TYPE = SECOND

axiom postulated : Equal TYPE first second

const along_postulated : Nat =
  kept
    (INDEXED second)
    (J (λz _. Kept (INDEXED z)) (MkKept (INDEXED first) one) postulated)
";

struct Program(tempfile::TempDir);

impl Program {
    /// A program that prints each of `names` on a line.
    fn printing(names: &[&str]) -> Self {
        Self::printing_with("", names)
    }

    /// The same, where `declarations` follow the fixture's.
    fn printing_with(declarations: &str, names: &[&str]) -> Self {
        let scratch = tempfile::tempdir().expect("scratch directory");
        let root = scratch.path();
        // `ken` finds the catalog only by walking up from the source file.
        let packages = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages");
        let link = root.join("catalog/packages");
        fs::create_dir_all(link.parent().unwrap()).expect("create the catalog directory");
        symlink(packages, link).expect("link the checkout's packages");
        let mut main = String::new();
        for name in names {
            main += &format!(
                "  host_bind APartial (Result IOError Unit) ExitCode (show {name}) (λ_.\n"
            );
        }
        main += "  host_pure APartial ExitCode ExitCode.Success";
        main += &")".repeat(names.len());
        fs::write(
            root.join("main.ken"),
            format!("{HEADER}\n{FIXTURE}{declarations}{MAIN}{main}\n"),
        )
        .expect("write the program");
        fs::write(root.join("profile.json"), PROFILE).expect("write the resource profile");
        fs::create_dir(root.join("native")).expect("create the native output directory");
        Program(scratch)
    }

    fn command(&self, program: &str, args: &[&str]) -> Output {
        Command::new("timeout")
            .args(["--kill-after=5s", "120s", program])
            .args(args)
            .current_dir(self.0.path())
            .env_remove("RUST_MIN_STACK")
            .env_remove("KEN_CLI_DEBUG_WORKER_STACK_KIB")
            .output()
            .unwrap_or_else(|error| panic!("run {program} {args:?}: {error}"))
    }

    fn interpreted(&self) -> Output {
        self.command(KEN, &["run", "main.ken"])
    }

    fn native(&self) -> Output {
        let built = self.command(KEN, &["native-build", "main.ken", "native", "profile.json"]);
        assert!(built.status.success(), "native-build: {built:?}");
        self.command("./native/ken-starter", &[])
    }
}

/// The lines printed, or how the program stopped.
fn printed(output: &Output) -> String {
    if output.status.success() {
        return String::from_utf8_lossy(&output.stdout).into_owned();
    }
    let error = String::from_utf8_lossy(&output.stderr);
    format!("{:?}: {error}", output.status.code())
}

/// Promise class: durable invariant (`42 §3.2`).
///
/// MEASURED: what `ken run` prints for each answer. CLAIMED: a type is told by
/// its checked type at every place where the evaluator meets one, and none of
/// them faults or makes the value beside it unknown. THE GAP: one width of each
/// operation that can be out of range; the unit row
/// `a_primitive_without_an_answer_keeps_its_operands_only_in_a_type` in
/// `ken-interp` has the others. `mod_int` shares the arm of `div_int`.
#[test]
fn a_type_does_not_fault_under_ken_run() {
    let wrong: Vec<_> = ANSWERS
        .iter()
        .copied()
        .flatten()
        .filter_map(|(name, value)| {
            let found = printed(&Program::printing(&[name]).interpreted());
            (found != format!("{value}\n")).then_some((name, found))
        })
        .collect();
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// Promise class: durable invariant. MEASURED and CLAIMED: the native build
/// prints the same values. THE GAP: it erases types, so this row guards the
/// agreement of the lanes and not the repair.
#[test]
fn a_type_does_not_fault_in_a_native_program() {
    for answers in ANSWERS {
        let (names, values): (Vec<_>, Vec<_>) = answers.iter().copied().unzip();
        let values = values.join("\n") + "\n";
        let found = printed(&Program::printing(&names).native());
        assert_eq!(found, values, "{names:?}");
    }
}

/// Promise class: durable invariant (`42 §2`).
///
/// MEASURED: a value that divides by zero, as an argument, as an argument
/// beside a type with the same division, as a constructor's field, and through
/// a constant that a type mentions first: alone, inside a constructor, and in a
/// pair beside the half that is read. Each program stops in both lanes and
/// prints nothing. CLAIMED: only the type is outside the fault rule, and its
/// evaluation ends where the type ends. THE GAP: the native message does not
/// name the divisor yet, so its row reads that the program trapped;
/// `beside_a_value` above is the same program with another divisor.
#[test]
fn a_value_beside_a_type_still_faults() {
    for name in FAULTS {
        let program = Program::printing(&[name]);
        for (lane, output, reason) in [
            ("ken run", program.interpreted(), "zero divisor"),
            ("native", program.native(), "ken native trap"),
        ] {
            let error = String::from_utf8_lossy(&output.stderr);
            assert!(!output.status.success(), "{name}, {lane}: {output:?}");
            assert_eq!(output.stdout, b"", "{name}, {lane}");
            assert!(error.contains(reason), "{name}, {lane}: {error}");
        }
    }
}

/// Promise class: durable invariant (`42 §3.2`, `§3.3`).
///
/// MEASURED: a value moved along a postulated equation in `ken run`: between two
/// sides that are the same operation on the same operands, and between two that
/// differ in one operand, in the operation, in one branch of a match or in one
/// number that a branch mentions. CLAIMED: two sides are not equal
/// because both are stuck, and the axiom is not asked. THE GAP: no program can
/// write a fixed-width product, so the sum and the product here are of `Int`,
/// over a stuck operand; the unit rows in `ken-interp` have more pairs, `add_int8`
/// against `mul_int8` among them.
#[test]
fn a_value_is_not_moved_between_stuck_sides_that_differ() {
    let quotient = ("Int", "Whole", "six_over (less_two two)");
    let sum = ("Int8", "At8", "add_int8 (small two) (int_to_int8_raw 100)");
    let of_quotient = (
        "Int",
        "Whole",
        "add_int (six_over (less_two two)) (number two)",
    );
    let matched = ("Int", "Whole", "picked (six_over (less_two two))");
    let captured = (
        "Int",
        "Whole",
        "holding (number one) (six_over (less_two two))",
    );
    for ((ty, indexed, first), second) in [
        (quotient, "div_int 7 (less_two two)"),
        (sum, "add_int8 (small two) (int_to_int8_raw 101)"),
        (sum, "add_int8 (int_to_int8_raw 101) (int_to_int8_raw 100)"),
        (sum, "neg_int8 (least two)"),
        (
            of_quotient,
            "mul_int (six_over (less_two two)) (number two)",
        ),
        (matched, "picked_other (six_over (less_two two))"),
        (matched, "picked (div_int 7 (less_two two))"),
        (captured, "holding (number two) (six_over (less_two two))"),
    ] {
        let moved = |second: &str| {
            let declarations = POSTULATED
                .replace("TYPE", ty)
                .replace("INDEXED", indexed)
                .replace("FIRST", first)
                .replace("SECOND", second);
            printed(&Program::printing_with(&declarations, &["along_postulated"]).interpreted())
        };
        assert_eq!(moved(first), "1\n", "{first}");
        let refused = moved(second);
        assert!(refused.contains("error[X0002]"), "{second}: {refused}");
    }
}

/// Promise class: transition sentinel. It retires when a stuck match keeps an
/// argument or a projection that follows it; then both rows move to `ANSWERS`.
///
/// MEASURED: a value moved between two sides that apply, or project, the same
/// match on `6/0`, each step of one side under another function name. `ken run` refuses, and native
/// prints the proved answer. CLAIMED: the limit fails closed. THE GAP: the other
/// limits have unit rows in `ken-interp`: a branch that mentions a function, and
/// branches that are equal only when they are unfolded.
#[test]
fn an_applied_or_projected_stuck_match_is_not_compared_yet() {
    const LIMITS: [&str; 2] = ["applied_match", "projected_match"];
    for name in LIMITS {
        let refused = printed(&Program::printing(&[name]).interpreted());
        assert!(refused.contains("error[X0002]"), "{name}: {refused}");
    }
    assert_eq!(printed(&Program::printing(&LIMITS).native()), "1\n1\n");
}
