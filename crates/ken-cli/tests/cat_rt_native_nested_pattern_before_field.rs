//! RT-NATIVE-NESTED-PATTERN-BEFORE-A-FIELD: a match that splits one field of a
//! constructor, and that has a later field, builds natively and does what
//! `ken run` does.
//!
//! The arms of such a match are functions of the later fields. Native code
//! cannot carry a function as a match's answer, so the arms are given those
//! fields before the program is erased.
#![cfg(all(target_os = "linux", target_env = "gnu"))]

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const PROFILE: &str = r#"{"runtime":{"invocation_epochs":18446744073709551615},"call_events":{"event_generations":18446744073709551615,"live_pending_slots":64},"invocation":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536},"persistent":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536}}"#;

/// What one run of a program is given: standard input and arguments.
type Given = (&'static str, &'static [&'static str]);

/// Read from standard input: nothing, a relative path and an absolute one.
const INPUTS: [Given; 3] = [("", &[]), ("zz", &[]), ("/a", &[])];
/// The argument's length decides the split field, and a program that divides
/// does so by one less than it: `a` divides by zero.
const ARGUMENTS: [Given; 2] = [("", &["a"]), ("", &["aaa"])];

/// How a run ended.
#[derive(Debug, PartialEq, Eq)]
enum End {
    /// The exit code and what was written.
    Exit(Option<i32>, Vec<u8>),
    /// A zero divisor: named by `ken run`, a trap in the native program.
    Fault,
}

/// The program sits inside the checkout, so it finds the catalog.
fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/rt_native_nested_pattern_before_field")
        .join(name)
        .with_extension("ken")
}

fn limited(seconds: &str, program: &Path) -> Command {
    let mut command = Command::new("timeout");
    command.arg(seconds).arg(program);
    command
}

fn end(scratch: &Path, command: &mut Command, (input, arguments): Given) -> End {
    let given = scratch.join("input");
    std::fs::write(&given, input).unwrap();
    let output = command
        .args(arguments)
        .stdin(Stdio::from(std::fs::File::open(&given).unwrap()))
        .output()
        .unwrap();
    let errors = String::from_utf8_lossy(&output.stderr);
    let code = output.status.code();
    let interpreter = code == Some(101) && errors.contains("_int has zero divisor");
    if interpreter || (code == Some(1) && errors.starts_with("ken native trap: ")) {
        return End::Fault;
    }
    End::Exit(code, output.stdout)
}

/// Builds the program and compares each run with `ken run`, whose own ends are
/// `expected`: an exit code, or `None` for a fault.
fn agrees(name: &str, given: &[Given], expected: &[Option<i32>]) {
    let ken = Path::new(env!("CARGO_BIN_EXE_ken"));
    let scratch = tempfile::tempdir().unwrap();
    let (profile, artifact) = (
        scratch.path().join("profile.json"),
        scratch.path().join("native"),
    );
    std::fs::write(&profile, PROFILE).unwrap();
    let build = limited("300s", ken)
        .arg("native-build")
        .args([&fixture(name), &artifact, &profile])
        .output()
        .unwrap();
    let errors = String::from_utf8_lossy(&build.stderr);
    assert_eq!(build.status.code(), Some(0), "native-build: {errors}");
    assert_eq!(given.len(), expected.len());
    for (given, expected) in given.iter().zip(expected) {
        let mut run = limited("120s", ken);
        run.arg("run").arg(fixture(name)).arg("--");
        let interpreted = end(scratch.path(), &mut run, *given);
        let code = match &interpreted {
            End::Exit(code, _) => *code,
            End::Fault => None,
        };
        assert_eq!(code, *expected, "ken run, {given:?}: {interpreted:?}");
        let mut run = limited("60s", &artifact.join("ken-starter"));
        assert_eq!(
            end(scratch.path(), &mut run, *given),
            interpreted,
            "{given:?}"
        );
    }
}

macro_rules! rows {
    ($($(#[$doc:meta])* $name:ident: ($fixture:expr, $given:expr, $expected:expr);)*) => {
        $($(#[$doc])* #[test] fn $name() { agrees($fixture, &$given, &$expected); })*
    };
}

// Durable invariant (`42 §3`: a match runs the chosen arm on the fields).
// MEASURED: exit code and output of each native run against `ken run`, and the
// codes of `ken run` itself. CLAIMED: the order of a constructor's fields and
// the spelling of the match do not decide whether a program builds. THE GAP:
// which of two faults comes first cannot be seen, because native code reports
// both alike.
rows! {
    /// The later field is computed, and one arm answers it.
    a_later_list: ("later_list", INPUTS, [Some(72), Some(7), Some(73)]);
    /// No arm reads the later field.
    a_later_field_that_no_arm_reads: ("later_unused", INPUTS, [Some(72), Some(7), Some(73)]);
    /// Both arms name the later field.
    a_later_field_named_in_both_arms: ("later_in_both", INPUTS, [Some(72), Some(7), Some(7)]);
    /// The later field is a number.
    a_later_number: ("later_int", INPUTS, [Some(72), Some(7), Some(73)]);
    /// Control: the field that is not split comes first.
    an_earlier_field: ("earlier_field", INPUTS, [Some(72), Some(7), Some(73)]);
    /// Control: the same program written as two matches.
    two_matches: ("two_matches", INPUTS, [Some(72), Some(7), Some(73)]);
    /// The value is the answer of the catalog's `path_parse`.
    a_parsed_path: ("parsed_path", INPUTS, [Some(72), Some(7), Some(73)]);
    /// `relative_argument` of `examples/tree_mirror`.
    the_relative_argument_of_tree_mirror: (
        "relative_argument", INPUTS, [Some(72), Some(7), Some(73)]);
    /// Two later fields.
    two_later_fields: ("two_later", ARGUMENTS, [Some(0), Some(5)]);
    /// The split field has three constructors.
    a_field_of_three_constructors: ("three_constructors", ARGUMENTS, [Some(0), Some(5)]);
    /// The pattern on the split field has a pattern inside it.
    a_pattern_two_levels_deep: ("two_levels", ARGUMENTS, [Some(0), Some(5)]);
    /// The split field is a list, whose type recurs.
    a_split_list: ("split_list", ARGUMENTS, [Some(0), Some(5)]);
    /// An arm writes a computed later field to the console.
    an_arm_that_writes_a_computed_field: ("writes_computed", ARGUMENTS, [Some(0), Some(0)]);
    /// An arm writes a later field that is a plain variable.
    an_arm_that_writes_a_plain_field: ("writes_plain", ARGUMENTS, [Some(0), Some(0)]);
    /// The split field divides by zero.
    a_fault_in_the_split_field: ("fault_split", ARGUMENTS, [None, Some(0)]);
    /// The later field divides by zero, and no arm reads it.
    a_fault_in_a_field_that_no_arm_reads: ("fault_unread", ARGUMENTS, [None, Some(0)]);
    /// The later field divides by zero, and an arm reads it.
    a_fault_in_a_field_that_an_arm_reads: ("fault_read", ARGUMENTS, [None, Some(0)]);
    /// Two later fields divide by zero.
    a_fault_in_each_of_two_later_fields: ("fault_two_later", ARGUMENTS, [None, Some(5)]);
    /// The split field and the later one divide by zero.
    a_fault_in_the_split_field_and_the_later_one: (
        "fault_split_and_later", ARGUMENTS, [None, Some(0)]);
    /// A proof about the match stands beside its value. The proof is kept as
    /// written, so the match has to keep its form.
    a_proof_about_the_match_beside_its_value: ("proof_plain", ARGUMENTS, [Some(0), Some(5)]);
    /// The match stands only in what a proof states.
    a_match_that_only_a_proof_names: ("proof_type_only", ARGUMENTS, [Some(0), Some(5)]);
}
