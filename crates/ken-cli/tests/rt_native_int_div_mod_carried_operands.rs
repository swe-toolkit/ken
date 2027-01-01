//! RT-NATIVE-READ-RANGE-BOUNDARY-CARRIER-PRIMITIVE-OPERAND AC-1 and AC-2: a
//! native program divides an `Int` computed from its arguments, and takes its
//! remainder, exactly as the interpreter does.
//!
//! One fixture reads the dividend, the divisor and the expected results as
//! decimal arguments, so one native build serves every row of a test. Each row
//! runs the artifact and `ken run` with the same arguments.
//!
//! **Promise classes.** Agreement between the two lanes is a durable invariant.
//! Each expected quotient and remainder is a normative compatibility vector:
//! division truncates toward zero, the remainder follows the dividend, and a
//! zero divisor never yields a value (`spec/10-kernel/18a-primitive-registry.md`
//! §5.2). The vectors were computed outside Ken, from magnitudes and signs.
//!
//! **MEASURED:** the program's own comparison of each result with the expected
//! value given to it, and how each lane ends at a zero divisor. **CLAIMED:** the
//! native results are exact for operands of any size. **GAP:** the rows reach
//! four limbs, and `eq_int` is trusted to compare them.
//!
//! **Control.** With `div_int` and `mod_int` outside the native primitive set,
//! the build fails with "BoundaryCarrier: a primitive-call operand is a
//! specialized-only surface and a carried boundary word has no compile-time
//! template for it to read".

#![cfg(target_os = "linux")]

use std::path::{Path, PathBuf};
use std::process::Command;

const BOTH_AGREE: i32 = 40;
const QUOTIENT_DIFFERS: i32 = 41;
const REMAINDER_DIFFERS: i32 = 42;
const BOTH_DIFFER: i32 = 43;

const BY_ZERO: &str = "ken native trap: division by zero\n";

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name)
}

#[derive(Debug, PartialEq, Eq)]
struct Outcome {
    status: Option<i32>,
    stdout: String,
    stderr: String,
}

fn run(command: &mut Command, directory: &Path) -> Outcome {
    let output = command
        .current_dir(directory)
        .output()
        .unwrap_or_else(|error| panic!("{command:?}: {error}"));
    Outcome {
        status: output.status.code(),
        stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
    }
}

struct Program {
    source: PathBuf,
    directory: tempfile::TempDir,
}

impl Program {
    fn build() -> Self {
        let source = fixture("int_div_mod_carried_operands.ken");
        let directory = tempfile::tempdir().unwrap();
        let build = run(
            Command::new(env!("CARGO_BIN_EXE_ken"))
                .arg("native-build")
                .arg(&source)
                .arg(directory.path())
                .arg(fixture("rt_native_result_join_phase/profile.json")),
            directory.path(),
        );
        assert_eq!(build.status, Some(0), "native build: {}", build.stderr);
        Self { source, directory }
    }

    fn native(&self, arguments: &[&str]) -> Outcome {
        run(
            Command::new(self.directory.path().join("ken-starter")).args(arguments),
            self.directory.path(),
        )
    }

    fn interpreted(&self, arguments: &[&str]) -> Outcome {
        run(
            Command::new(env!("CARGO_BIN_EXE_ken"))
                .arg("run")
                .arg(&self.source)
                .arg("--")
                .args(arguments),
            self.directory.path(),
        )
    }
}

/// Each row is dividend, divisor, quotient, remainder. The last three rows give
/// wrong expectations, so the program is seen to tell the two results apart: the
/// swapped row is what exchanging the two operations would make agree, and the
/// floored row is what flooring division would.
#[test]
fn division_and_remainder_of_carried_operands_equal_the_interpreter() {
    let rows: &[([&str; 4], i32)] = &[
        (["7", "3", "2", "1"], BOTH_AGREE),
        (["-7", "3", "-2", "-1"], BOTH_AGREE),
        (["7", "-2", "-3", "1"], BOTH_AGREE),
        (["-7", "-2", "3", "-1"], BOTH_AGREE),
        (["0", "-5", "0", "0"], BOTH_AGREE),
        (["2", "9", "0", "2"], BOTH_AGREE),
        // The edges of one machine word.
        (
            ["-9223372036854775808", "-1", "9223372036854775808", "0"],
            BOTH_AGREE,
        ),
        (
            ["-9223372036854775808", "3", "-3074457345618258602", "-2"],
            BOTH_AGREE,
        ),
        (
            ["9223372036854775808", "-9223372036854775808", "-1", "0"],
            BOTH_AGREE,
        ),
        // Several limbs by one.
        (
            ["1180591620717411303431", "10", "118059162071741130343", "1"],
            BOTH_AGREE,
        ),
        (
            [
                "-6277101735386680763835789423207666416102355444464034512895",
                "-18446744073709551615",
                "340282366920938463481821351505477763073",
                "0",
            ],
            BOTH_AGREE,
        ),
        // Several limbs by several.
        (
            [
                "-5444517870735015415413993718908291383313",
                "340282366920938463463374607431768211459",
                "-15",
                "-340282366920938463463374607431768211428",
            ],
            BOTH_AGREE,
        ),
        (
            [
                "1606938044258990275541962092341162602522202993782792835313721",
                "-1180591620717411303431",
                "-1361129467683753853845427979194824916992",
                "56493153725735514169",
            ],
            BOTH_AGREE,
        ),
        (
            [
                "6277101735386680763835789423207666416083908700390324961285",
                "340282366920938463454151235394913435648",
                "18446744073709551616",
                "170141183460469231713240559642174554117",
            ],
            BOTH_AGREE,
        ),
        // A divisor longer than the dividend.
        (
            [
                "340282366920938463463374607431768211459",
                "5444517870735015415413993718908291383313",
                "0",
                "340282366920938463463374607431768211459",
            ],
            BOTH_AGREE,
        ),
        // Wrong expectations: swapped, floored quotient, floored remainder.
        (["-7", "3", "-1", "-2"], BOTH_DIFFER),
        (["-7", "3", "-3", "-1"], QUOTIENT_DIFFERS),
        (["-7", "3", "-2", "2"], REMAINDER_DIFFERS),
    ];
    let program = Program::build();
    for (arguments, status) in rows {
        let expected = Outcome {
            status: Some(*status),
            stdout: String::new(),
            stderr: String::new(),
        };
        assert_eq!(
            program.interpreted(arguments),
            expected,
            "{arguments:?}: interpreter"
        );
        assert_eq!(program.native(arguments), expected, "{arguments:?}: native");
    }
}

/// Neither lane returns a value from a zero divisor. The expected results given
/// here are zeros, so a lane that made up a zero would exit 40. Three arguments
/// ask for the remainder alone, which reaches `mod_int` without `div_int`.
/// The native program names the division in a line of its own
/// (RT-NATIVE-DIVISION-BY-ZERO-DIAGNOSTIC).
#[test]
fn a_zero_divisor_yields_no_value_in_either_lane() {
    let program = Program::build();
    let big = "1180591620717411303431";
    for (symbol, arguments) in [
        ("div_int", &["7", "0", "0", "0"][..]),
        ("div_int", &[big, "0", "0", "0"][..]),
        ("mod_int", &["7", "0", "0"][..]),
        ("mod_int", &[big, "0", "0"][..]),
    ] {
        let interpreted = program.interpreted(arguments);
        assert_eq!(
            interpreted.status,
            Some(101),
            "{arguments:?}: {interpreted:?}"
        );
        assert!(
            interpreted
                .stderr
                .contains(&format!("{symbol} has zero divisor")),
            "{arguments:?}: {interpreted:?}"
        );
        let native = program.native(arguments);
        assert_eq!(native.status, Some(1), "{arguments:?}: {native:?}");
        assert_eq!(native.stdout, "", "{arguments:?}: {native:?}");
        assert_eq!(native.stderr, BY_ZERO, "{arguments:?}: {native:?}");
    }
    // The same artifact divides by a nonzero divisor, so exit 1 above is the
    // zero divisor's and not a program that always traps.
    for arguments in [&["7", "3", "2", "1"][..], &["7", "3", "1"][..]] {
        let control = program.native(arguments);
        assert_eq!(
            control.status,
            Some(BOTH_AGREE),
            "{arguments:?}: {control:?}"
        );
    }
}

/// The profile of these programs holds 65,536 nodes. A dividend of 100,000 digits
/// needs more, and the program ends before it divides. A helper of the runtime
/// answers that with the number that also stands for a division by zero.
#[test]
fn a_program_without_room_does_not_blame_a_division() {
    let program = Program::build();
    let long = format!("{}7", "0".repeat(100_000));
    let arguments = [long.as_str(), "3", "2", "1"];
    let native = program.native(&arguments);
    assert_eq!(native.status, None, "{native:?}");
    assert_eq!(
        native.stderr,
        "ken native trap: capacity exhausted: persistent nodes: limit 65536, requested 65537\n"
    );
    let interpreted = program.interpreted(&arguments);
    assert_eq!(interpreted.status, Some(BOTH_AGREE), "{interpreted:?}");
}
