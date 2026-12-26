//! RT-INTERP-TYPE-ARGUMENT-FAULTS: a type that a program passes on is not a
//! computation (`42 §3.2`). A division by zero in it raises no fault, and the
//! value beside it is computed as before.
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
const ANSWERS: [&[(&str, &str)]; 4] = [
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
];
const FAULTS: [&str; 8] = [
    "beside_a_fault",
    "value_fault",
    "field_fault",
    "second_use_fault",
    "second_use_inside_fault",
    "second_half_fault",
    "outer_half_fault",
    "inner_half_fault",
];

struct Program(tempfile::TempDir);

impl Program {
    /// A program that prints each of `names` on a line.
    fn printing(names: &[&str]) -> Self {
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
            format!("{HEADER}\n{FIXTURE}{MAIN}{main}\n"),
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
/// them faults or makes the value beside it unknown. THE GAP: the one partial
/// primitive that faults, by a zero divisor; `mod_int` shares its arm.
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
