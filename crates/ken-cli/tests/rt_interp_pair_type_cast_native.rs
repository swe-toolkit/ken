//! RT-INTERP-PAIR-TYPE-CAST AC-1 and AC-3: programs whose answers pass through
//! a cast between pair types run to the kernel's value under `ken run` and in
//! the native build.
#![cfg(all(target_os = "linux", target_env = "gnu"))]

use std::fs;
use std::os::unix::fs::symlink;
use std::path::Path;
use std::process::{Command, Output};

const KEN: &str = env!("CARGO_BIN_EXE_ken");
const HEADER: &str = "\
program capabilities FS APartial
import Capability.Console.Text (print_line)
import Capability.Process.Exit (host_bind, host_console, host_program_then, host_pure)
";
const CASTS: &str = include_str!("fixtures/rt_interp_pair_type_cast.ken");
const LISTS: &str = include_str!("fixtures/rt_interp_pair_type_agreement.ken");
const COMPARISONS: &str = include_str!("fixtures/rt_interp_type_comparison.ken");
const PRINTER: &str = r#"
proc ticks (n : Nat) : HostIO APartial Unit visits [Console] =
  match n {
    Zero ↦ host_pure APartial Unit MkUnit;
    Suc m ↦
      host_bind APartial Unit Unit
        (host_console APartial Unit (print_line "tick"))
        (λ_. ticks m)
  }
proc show (name : String) (n : Nat) : HostIO APartial Unit visits [Console] =
  host_bind APartial Unit Unit (host_console APartial Unit (print_line name)) (λ_. ticks n)
proc main (_input : ProcessInput) (_caps : ProgramCaps APartial)
    : HostIO APartial ExitCode visits [Console] =
"#;
const PROFILE: &str = concat!(
    r#"{"runtime":{"invocation_epochs":18446744073709551615},"#,
    r#""call_events":{"event_generations":18446744073709551615,"live_pending_slots":256},"#,
    r#""invocation":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536},"#,
    r#""persistent":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536}}"#,
);
/// The fixture's answers and their values, in four programs because native
/// planning time grows faster than a program's length. The fixture proves the
/// same values by `Refl`, so it is refused if the kernel computes anything else.
const PROGRAMS: [[(&str, usize); 4]; 4] = [
    [
        ("pair_of_data", 1),
        ("pair_with_function", 2),
        ("function_to_pair", 2),
        ("option_of_pair", 2),
    ],
    [
        ("nested_pair", 2),
        ("refined_number", 1),
        ("proof_packed", 1),
        ("closed_proof_packed", 1),
    ],
    [
        ("dependent_proof", 1),
        ("refined_pair", 2),
        ("refined_pair_function", 2),
        ("option_of_refined_pair", 2),
    ],
    [
        ("refined_pair_field", 2),
        ("proof_first", 1),
        ("proof_field", 1),
        ("proof_then_refined_field", 2),
    ],
];

fn run(root: &Path, program: &str, args: &[&str]) -> Output {
    Command::new("timeout")
        .args(["--kill-after=5s", "120s", program])
        .args(args)
        .current_dir(root)
        .env_remove("RUST_MIN_STACK")
        .env_remove("KEN_CLI_DEBUG_WORKER_STACK_KIB")
        .output()
        .unwrap_or_else(|error| panic!("run {program} {args:?}: {error}"))
}

fn prints_the_kernels_values(fixture: &str, answers: &[(&str, usize)]) {
    let scratch = tempfile::tempdir().expect("scratch directory");
    let root = scratch.path();
    // `ken` finds the catalog only by walking up from the source file.
    let packages = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages");
    let link = root.join("catalog/packages");
    fs::create_dir_all(link.parent().unwrap()).expect("create the catalog directory");
    symlink(packages, link).expect("link the checkout's packages");

    let mut main = String::new();
    let mut expected = String::new();
    for (name, count) in answers {
        main += &format!("  host_bind APartial Unit ExitCode (show \"{name}\" {name}) (λ_.\n");
        expected += &format!("{name}\n{}", "tick\n".repeat(*count));
    }
    main += "  host_program_then APartial (print_line \"end\") ExitCode.Success";
    main += &")".repeat(answers.len());
    expected += "end\n";
    let program = format!("{HEADER}\n{fixture}{PRINTER}{main}\n");
    fs::write(root.join("main.ken"), program).expect("write the program");
    fs::write(root.join("profile.json"), PROFILE).expect("write the resource profile");
    fs::create_dir(root.join("native")).expect("create the native output directory");

    let interpreted = run(root, KEN, &["run", "main.ken"]);
    assert!(interpreted.status.success(), "ken run: {interpreted:?}");
    assert_eq!(String::from_utf8_lossy(&interpreted.stdout), expected);

    let built = run(
        root,
        KEN,
        &["native-build", "main.ken", "native", "profile.json"],
    );
    assert!(built.status.success(), "native-build: {built:?}");
    let native = run(root, "./native/ken-starter", &[]);
    assert!(native.status.success(), "native: {native:?}");
    assert_eq!(String::from_utf8_lossy(&native.stdout), expected);
}

/// Promise, these four rows: durable invariant. MEASURED: each answer prints
/// the value the fixture proves, under `ken run` and in the native build.
/// CLAIMED: the interpreter evaluates a cast between pair types as the kernel
/// reduces it, and native agrees. THE GAP: which fault changes which answer is
/// shown per row in `ken-interp`, not here.
#[test]
fn pairs_of_data_and_functions() {
    prints_the_kernels_values(CASTS, &PROGRAMS[0]);
}

#[test]
fn pairs_that_pack_a_number_with_a_proof() {
    prints_the_kernels_values(CASTS, &PROGRAMS[1]);
}

#[test]
fn refined_pairs() {
    prints_the_kernels_values(CASTS, &PROGRAMS[2]);
}

#[test]
fn proofs_and_refinements_in_fields() {
    prints_the_kernels_values(CASTS, &PROGRAMS[3]);
}

/// RT-INTERP-PAIR-TYPE-AGREEMENT AC-1. Promise: durable invariant. MEASURED:
/// seven answers, each read from a list of pairs that an indexed match
/// returns, print the value the fixture proves, under `ken run` and in the
/// native build. CLAIMED: how the pair type is written does not change the
/// answer. THE GAP: `rt_interp_pair_type_agreement` in `ken-interp` has the
/// spellings that no match produces, and the types that must not agree.
#[test]
fn lists_of_pairs() {
    let answers = [
        ("inline_pairs", 1),
        ("named_pairs", 2),
        ("unused_function", 1),
        ("indexed_second_part", 2),
        ("function_to_pairs", 1),
        ("beside_the_list", 2),
        ("inside_the_pair", 1),
    ];
    let (first, second) = answers.split_at(4);
    prints_the_kernels_values(LISTS, first);
    prints_the_kernels_values(LISTS, second);
}

/// RT-INTERP-TYPE-COMPARISON-FAULTS-AND-STOPS-SHORT AC-1. Promise, these three
/// rows: durable invariant. MEASURED: answers that pass through a cast between
/// types in which a division by zero stands print the value the fixture proves,
/// under `ken run` and in the native build. CLAIMED: a type that nothing reads
/// does not stop a program, wherever in the cast it is evaluated: in the
/// comparison, as the type itself, or as the type of a field. THE GAP: a zero
/// divisor in a type that is an argument of a value still stops `ken run`, and
/// `ken-interp` has the types that must not agree.
#[test]
fn types_that_divide_by_zero_under_a_binder() {
    let answers = [
        ("behind_a_function", 1),
        ("behind_a_function_in_a_list", 1),
        ("behind_a_stuck_part", 1),
        ("index_in_a_list", 1),
    ];
    prints_the_kernels_values(COMPARISONS, &answers);
}

#[test]
fn types_that_divide_by_zero_in_an_index_or_a_field() {
    let answers = [
        ("index_of_the_whole_type", 1),
        ("index_in_the_first_part", 1),
        ("index_in_the_second_part", 1),
        ("type_of_a_field", 1),
    ];
    prints_the_kernels_values(COMPARISONS, &answers);
}

/// AC-1 and AC-2. MEASURED: the same for pair and function types that are
/// written in place, up to two deep, with a part that is stuck on the number
/// bound before it, and for one that has a name. CLAIMED: they are compared part
/// by part, at any depth. THE GAP: a named type against the same type written
/// out is not compared, and no row here has one.
#[test]
fn types_written_in_place() {
    let answers = [
        ("written_pair", 1),
        ("written_function", 1),
        ("named_pair", 1),
        ("pairs_two_deep", 1),
        ("functions_two_deep", 1),
        ("function_in_a_pair", 1),
    ];
    let (first, second) = answers.split_at(3);
    prints_the_kernels_values(COMPARISONS, first);
    prints_the_kernels_values(COMPARISONS, second);
}
