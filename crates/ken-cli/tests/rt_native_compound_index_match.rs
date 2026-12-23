//! A match on a vector at `Suc n` whose result type names `n` builds natively.
//!
//! Each match stands in a function that a recursive call reaches with unknown
//! arguments, so the compiler lowers it and does not compute it away. Spec 34
//! §3.2, 42 §3.2. Sources are inline; the catalog is read for `main`.

#![cfg(all(target_os = "linux", target_env = "gnu"))]

const HEADER: &str = "\
program capabilities FS APartial
import Capability.Console.Text (print_line)
import Capability.Process.Exit (host_bind, host_console, host_program_then, host_pure)
data V (a : Type) : Nat → Type where { VN : V a Zero; VC : (n : Nat) → a → V a n → V a (Suc n) }
fn mk (n : Nat) : V Nat n = match n { Zero ↦ VN Nat; Suc k ↦ VC Nat k (Suc n) (mk k) }
fn first (n : Nat) (xs : V Nat n) : Nat = match xs { VN ↦ Zero; VC _ x rest ↦ x }
";

/// Prints one `tick` for each `Suc` of `answer`, then `end`.
const MAIN: &str = "
proc ticks (n : Nat) : HostIO APartial Unit visits [Console] =
  match n {
    Zero ↦ host_pure APartial Unit MkUnit;
    Suc m ↦ host_bind APartial Unit Unit (host_console APartial Unit (print_line \"tick\")) (λ_. ticks m)
  }
proc main (_input : ProcessInput) (_caps : ProgramCaps APartial) : HostIO APartial ExitCode visits [Console] =
  host_bind APartial Unit ExitCode (ticks answer) (λ_. host_program_then APartial (print_line \"end\") ExitCode.Success)
";

fn catalog_roots() -> [std::path::PathBuf; 1] {
    [std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages")]
}

fn interpreted(source: &str) -> (i32, String) {
    let dir = tempfile::tempdir().expect("isolated interpreter directory");
    let mut host = ken_interp::CaptureHost::new(Vec::new());
    let outcome = ken_cli::run_program(
        source,
        ken_cli::SourceFormat::Ken,
        &catalog_roots(),
        &[],
        &[],
        dir.path().as_os_str().as_encoded_bytes(),
        &mut host,
    )
    .unwrap_or_else(|error| panic!("{source}: {error:?}"));
    let stdout = String::from_utf8(host.stdout().to_vec()).expect("text output");
    (outcome.exit_status, stdout)
}

fn native(source: &str) -> (i32, String) {
    let dir = tempfile::tempdir().expect("isolated artifact directory");
    let built = ken_cli::build_native_program_with_roots(
        source,
        ken_cli::SourceFormat::Ken,
        &catalog_roots(),
        "native-program",
        dir.path(),
        ken_runtime::boundary_resource_profile::starter_smoke_profile(),
    )
    .unwrap_or_else(|error| panic!("{source}: [{}] {error}", error.code().as_str()));
    let run = std::process::Command::new(&built.artifact.executable_path)
        .current_dir(dir.path())
        .output()
        .expect("native executable runs");
    assert!(run.stderr.is_empty(), "{run:?}");
    let stdout = String::from_utf8(run.stdout).expect("text output");
    (run.status.code().expect("exit status"), stdout)
}

/// `mk n` holds n + 1, n, .., 2. The program prints `ticks` lines before `end`, interpreted and native.
fn assert_ticks(declarations: &str, answer: &str, ticks: usize) {
    let source = format!("{HEADER}{declarations}const answer : Nat = {answer}\n{MAIN}");
    let expected = (0, format!("{}end\n", "tick\n".repeat(ticks)));
    assert_eq!(interpreted(&source), expected, "{source}");
    assert_eq!(native(&source), expected, "{source}");
}

const TWO: &str = "(Suc (Suc Zero))";

/// Promise class: durable invariant. MEASURED: `tail`, called on an argument
/// the compiler does not know, builds and prints the head of the tail, as the
/// interpreter does. CLAIMED: a result type that names `n` does not by itself
/// need a motive that native lowering cannot read. THE GAP: the call to `tail`
/// is inlined into its caller.
#[test]
fn a_tail_of_an_unknown_vector_matches_the_interpreter() {
    assert_ticks(
        "fn tail (n : Nat) (xs : V Nat (Suc n)) : V Nat n = match xs { VC _ x rest ↦ rest }
fn go (k : Nat) (n : Nat) (v : V Nat (Suc n)) : Nat =
  match k { Zero ↦ first n (tail n v); Suc j ↦ go j n v }
",
        &format!("go (Suc Zero) (Suc Zero) (mk {TWO})"),
        2,
    );
}

/// Promise class: durable invariant. MEASURED: a function that returns the
/// tail from inside its own match, and calls itself there, builds and prints
/// the length of the result. CLAIMED: the same holds when the match is the
/// function's outermost term and cannot be inlined away. THE GAP: one field is
/// returned.
#[test]
fn a_recursive_function_that_returns_a_tail_matches_the_interpreter() {
    assert_ticks(
        "fn len (n : Nat) (xs : V Nat n) : Nat = match xs { VN ↦ Zero; VC m x rest ↦ Suc (len m rest) }
fn rt (k : Nat) (n : Nat) (v : V Nat (Suc n)) : V Nat n =
  match v { VC _ x rest ↦ match k { Zero ↦ rest; Suc j ↦ rt j n v } }
",
        &format!("len (Suc Zero) (rt (Suc Zero) (Suc Zero) (mk {TWO}))"),
        1,
    );
}

/// Promise class: durable invariant. MEASURED: a match whose result type names
/// both `Suc n` and `n` builds, and prints a number read from each component.
/// CLAIMED: naming the matched index in the result does not move the match
/// when the result mentions neither the vector nor anything typed at that
/// index. THE GAP: one result shape.
#[test]
fn a_vector_paired_with_its_tail_matches_the_interpreter() {
    assert_ticks(
        "data P2 (a : Type) (b : Type) : Type where { MkP : a → b → P2 a b }
fn pair (n : Nat) (xs : V Nat (Suc n)) : P2 (V Nat (Suc n)) (V Nat n) =
  match xs { VC k x rest ↦ MkP (V Nat (Suc k)) (V Nat k) (VC Nat k x rest) rest }
fn both (n : Nat) (p : P2 (V Nat (Suc n)) (V Nat n)) : Nat =
  match p { MkP a b ↦ match first n b { Zero ↦ Zero; Suc _ ↦ first (Suc n) a } }
fn go (k : Nat) (n : Nat) (v : V Nat (Suc n)) : Nat =
  match k { Zero ↦ both n (pair n v); Suc j ↦ go j n v }
",
        &format!("go (Suc Zero) (Suc Zero) (mk {TWO})"),
        3,
    );
}
