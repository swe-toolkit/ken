//! A native build accepts a call whose proof premise has the callee's type only
//! once a recursive function unfolds (`16 §8.2`, `42 §3.2`).
//!
//! The native path normalizes bodies with recursive functions opaque, so a
//! premise `Holds (small (Suc k))` does not fit `Holds (small k)` there, though
//! the kernel admitted it. Sources are inline; the catalog is read for `main`.

#![cfg(all(target_os = "linux", target_env = "gnu"))]

const HEADER: &str = "\
program capabilities FS ReadOnly
import Capability.Console.Text (print_line)
import Capability.Process.Exit (host_bind, host_console, host_program_then, host_pure)
fn Holds (b : Bool) : Prop = Equal Bool b True
";

/// Prints one `tick` for each `Suc` of `answer`, then `end`.
const MAIN: &str = "
proc ticks (n : Nat) : HostIO ReadOnly Unit visits [Console] =
  match n {
    Zero ↦ host_pure ReadOnly Unit MkUnit;
    Suc m ↦ host_bind ReadOnly Unit Unit (host_console ReadOnly Unit (print_line \"tick\")) (λ_. ticks m)
  }
proc main (_input : ProcessInput) (_caps : ProgramCaps ReadOnly) : HostIO ReadOnly ExitCode visits [Console] =
  host_bind ReadOnly Unit ExitCode (ticks answer) (λ_. host_program_then ReadOnly (print_line \"end\") ExitCode.Success)
";

/// `small k` and `small (Suc k)` agree by unfolding `small`. `t` is recursive
/// and takes the premise at `k`. `addZ_id m` is an equation that stays stuck.
const SMALL: &str = "\
fn small (n : Nat) : Bool = match n { Zero ↦ True; Suc m ↦ small m }
theorem ssame (n : Nat) : Equal Bool (small n) (small n) = Refl
fn addZ (n : Nat) : Nat = match n { Zero ↦ Zero; Suc k ↦ Suc (addZ k) }
theorem rfl0 (n : Nat) : Equal Nat n n = Refl
theorem addZ_id (n : Nat) : Equal Nat (addZ n) n = match n { Zero ↦ rfl0 Zero; Suc k ↦ addZ_id k }
fn t (n : Nat) (k : Nat) (p : Holds (small k)) : Nat = match n { Zero ↦ Zero; Suc m ↦ t m k p }
";

const FIN: &str = "\
data Fin : Nat → Type where {
  FZero : (n : Nat) → Fin (Suc n);
  FSuc : (n : Nat) → Fin n → Fin (Suc n)
}
";

const FEQ: &str = "\
fn feq (n : Nat) (x : Fin n) (y : Fin n) : Bool =
  match x {
    FZero m ↦ match y { FZero _ ↦ True; FSuc _ j ↦ False };
    FSuc m i ↦ match y { FZero _ ↦ False; FSuc _ j ↦ feq m i j }
  }
const f1 : Fin (Suc (Suc Zero)) = FSuc (Suc Zero) (FZero Zero)
theorem same (n : Nat) (x : Fin n) (y : Fin n) : Equal Bool (feq n x y) (feq n x y) = Refl
fn other (n : Nat) (x : Fin n) (y : Fin n) (p : Holds (feq n x y)) : Nat = Suc Zero
";

fn catalog_roots() -> [std::path::PathBuf; 1] {
    [std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages")]
}

fn run_reference(name: &str, source: &str) -> (i32, String) {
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
    .unwrap_or_else(|error| panic!("{name}: {error:?}"));
    let stdout = String::from_utf8(host.stdout().to_vec()).expect("text output");
    (outcome.exit_status, stdout)
}

/// The native run's exit status and output, or the refusal's code and text.
fn native(source: &str) -> Result<(i32, String), (String, String)> {
    let dir = tempfile::tempdir().expect("isolated artifact directory");
    let built = ken_cli::build_native_program_with_roots(
        source,
        ken_cli::SourceFormat::Ken,
        &catalog_roots(),
        "native-program",
        dir.path(),
        ken_runtime::boundary_resource_profile::starter_smoke_profile(),
    )
    .map_err(|error| (error.code().as_str().to_string(), error.to_string()))?;
    let run = std::process::Command::new(&built.artifact.executable_path)
        .current_dir(dir.path())
        .output()
        .expect("native executable runs");
    assert!(run.stderr.is_empty(), "{run:?}");
    let stdout = String::from_utf8(run.stdout).expect("text output");
    Ok((run.status.code().expect("exit status"), stdout))
}

fn assert_two_ticks(name: &str, declarations: &str, answer: &str) {
    let source = format!("{HEADER}{declarations}const answer : Nat = {answer}\n{MAIN}");
    let expected = (0, "tick\ntick\nend\n".to_string());
    assert_eq!(run_reference(name, &source), expected, "{name}");
    assert_eq!(native(&source), Ok(expected), "{name}");
}

/// `s` holds its premise at `Suc k`, calls `t` at `k` inside `scrutinee`, and
/// recurs. It answers 2 when each scrutinee computes `Zero`.
fn assert_refined_call(name: &str, helpers: &str, scrutinee: &str) {
    let declarations = format!(
        "{SMALL}{helpers}fn s (n : Nat) (k : Nat) (p : Holds (small (Suc k))) : Nat =\n  \
         match n {{ Zero ↦ Suc (Suc Zero); Suc m ↦ match ({scrutinee}) {{ Zero ↦ s m k p; Suc _ ↦ Zero }} }}\n"
    );
    assert_two_ticks(
        name,
        &declarations,
        "s (Suc (Suc Zero)) Zero (ssame (Suc Zero))",
    );
}

/// Promise class: durable invariant. MEASURED: a transport over the refined
/// call builds, and the artifact prints what the interpreter prints, wherever
/// the transport is the thing evaluation waits on: alone, applied, projected
/// either way, or matched on. CLAIMED: a transport is computed whenever the
/// kernel would compute it, although recursive functions are opaque to
/// normalization. THE GAP: one stuck equation and constant motives.
#[test]
fn a_transport_over_a_refined_call_is_computed() {
    for (name, helpers, scrutinee) in [
        ("alone", "", "J (λ_ _. Nat) (t m k p) (addZ_id m)"),
        (
            "applied",
            "",
            "(J (λ_ _. Nat → Nat) (λ_. t m k p) (addZ_id m)) Zero",
        ),
        (
            "first component",
            "",
            "pair_fst Nat Nat (J (λ_ _. Pair Nat Nat) \
             (mk_pair Nat Nat (t m k p) (Suc Zero)) (addZ_id m))",
        ),
        (
            "second component",
            "",
            "pair_snd Nat Nat (J (λ_ _. Pair Nat Nat) \
             (mk_pair Nat Nat (Suc Zero) (t m k p)) (addZ_id m))",
        ),
        (
            "matched on",
            "fn konst (n : Nat) : Bool = True\n\
             fn pick (b : Bool) : Nat → Nat = match b { True ↦ λz. z; False ↦ λ_. Suc Zero }\n",
            "(pick (J (λ_ _. Bool) (konst (t m k p)) (addZ_id m))) Zero",
        ),
    ] {
        assert_refined_call(name, helpers, scrutinee);
    }
}

/// Promise class: durable invariant. MEASURED: the transport over the refined
/// call also builds and prints what the interpreter prints when the callee
/// divides by a parameter. CLAIMED: the order-preserving reduction of a body
/// that can fault (`42 §3`) computes a transport as the ordinary one does. THE
/// GAP: the division succeeds; which faults come first is
/// `rt_native_strict_fault_order`'s subject.
#[test]
fn a_transport_over_a_refined_call_that_can_fault_is_computed() {
    assert_refined_call(
        "can fault",
        "fn quot (n : Nat) (k : Nat) (d : Int) (p : Holds (small k)) : Nat =\n  \
         match n {\n    \
         Zero ↦ match (eq_int (div_int (6 : Int) d) (6 : Int)) { True ↦ Zero; False ↦ Suc Zero };\n    \
         Suc m ↦ quot m k d p\n  }\n",
        "J (λ_ _. Nat) (quot m k (1 : Int) p) (addZ_id m)",
    );
}

/// Promise class: durable invariant. MEASURED: the transport also builds and
/// prints what the interpreter prints when a division runs before it and the
/// transport itself cannot fault. CLAIMED: once nothing that can fault is left,
/// the order-preserving reduction computes a transport as the ordinary one
/// does. THE GAP: the division succeeds.
#[test]
fn a_transport_that_runs_after_a_division_is_computed() {
    let declarations = format!(
        "{SMALL}fn two (n : Nat) (k : Nat) (p : Holds (small k)) : Nat =\n  \
         match n {{ Zero ↦ Suc (Suc Zero); Suc m ↦ two m k p }}\n\
         fn s (n : Nat) (k : Nat) (x : Int) (p : Holds (small (Suc k))) : Nat =\n  \
         match n {{\n    \
         Zero ↦ Zero;\n    \
         Suc m ↦ match m {{\n      \
         Zero ↦ let d : Int = div_int (6 : Int) x in J (λ_ _. Nat) (two m k p) (addZ_id m);\n      \
         Suc q ↦ s q k x p\n    }}\n  }}\n"
    );
    assert_two_ticks(
        "after a division",
        &declarations,
        "s (Suc (Suc (Suc Zero))) Zero (1 : Int) (ssame (Suc Zero))",
    );
}

/// Promise class: durable invariant. MEASURED: when the transport changes an
/// index, so that the refined call stays under a cast, the program builds and
/// prints what the interpreter prints. CLAIMED: erasure is planned at the types
/// the kernel admitted. THE GAP: one indexed family.
#[test]
fn a_refined_call_under_an_index_transport_is_planned() {
    let helpers = format!(
        "{FIN}fn val (n : Nat) (x : Fin n) : Nat = match x {{ FZero _ ↦ Zero; FSuc _ i ↦ Suc Zero }}\n\
         fn ur (n : Nat) (k : Nat) (b : Nat) (p : Holds (small k)) : Fin (Suc (addZ b)) =\n  \
         match n {{ Zero ↦ FZero (addZ b); Suc m ↦ ur m k b p }}\n"
    );
    assert_refined_call(
        "index transport",
        &helpers,
        "val (Suc m) (J (λy _. Fin (Suc y)) (ur m k m p) (addZ_id m))",
    );
}

/// Promise class: durable invariant. MEASURED: a partial recursive call whose
/// missing parameter has a type over the refined premise builds and prints what
/// the interpreter prints. CLAIMED: a missing parameter is classified as a
/// proof or a value at the type the kernel admitted. THE GAP: one missing
/// parameter, which is a value.
#[test]
fn a_partial_call_over_a_refined_premise_is_expanded() {
    let declarations = format!(
        "{SMALL}\
data Tag : (b : Bool) → Holds b → Type where {{ MkTag : (b : Bool) → (q : Holds b) → Tag b q }}
fn app (n : Nat) (k : Nat) (p : Holds (small k)) (f : Tag (small k) p → Nat) : Nat =
  match n {{ Zero ↦ f (MkTag (small k) p); Suc m ↦ app m k p f }}
fn s (n : Nat) (k : Nat) (p : Holds (small (Suc k))) (w : Tag (small k) p) : Nat =
  match n {{ Zero ↦ Suc (Suc Zero); Suc m ↦ app n k p (s m k p) }}
"
    );
    assert_two_ticks(
        "partial call",
        &declarations,
        "s (Suc (Suc Zero)) Zero (ssame Zero) (MkTag (small Zero) (ssame Zero))",
    );
}

/// Promise class: durable invariant (`spec/10-kernel/16-observational.md` section 8.2: a
/// proof is nothing at run time). MEASURED: a match whose arms take a proof, called with one
/// behind it, builds and prints what the interpreter prints. CLAIMED: the proof goes into
/// the arms, so none of them answers a function. THE GAP: one program, whose proof has a
/// type that does not depend on what is matched on.
#[test]
fn a_proof_behind_a_match_goes_into_its_arms() {
    assert_two_ticks(
        "proof behind a match",
        "theorem yes (b : Bool) : Equal Bool b b = Refl
fn s (n : Nat) (p : Holds True) : Nat =
  (match n { Zero ↦ λq. Suc Zero; Suc m ↦ λq. Suc (s m q) } : Holds True → Nat) p\n",
        "s (Suc Zero) (yes True)",
    );
}

/// `s` over two `Fin n`, with its four arms.
fn nested(head: &str, arms: [&str; 4]) -> String {
    let [zero_zero, zero_suc, suc_zero, suc_suc] = arms;
    format!(
        "{FIN}{FEQ}{head} =\n  match x {{\n    \
         FZero m ↦ match y {{ FZero _ ↦ {zero_zero}; FSuc _ j ↦ {zero_suc} }};\n    \
         FSuc m i ↦ match y {{ FZero _ ↦ {suc_zero}; FSuc _ j ↦ {suc_suc} }}\n  }}\n"
    )
}

/// Promise class: transition sentinel. It retires with
/// `LANG-NATIVE-RECURSIVE-FUNCTION-ANSWERS-A-FUNCTION`. MEASURED: a recursive function over
/// two indexed arguments that passes its premise on runs in the interpreter and is refused
/// by the native build if it answers a function: of a number, or of the premise itself.
/// CLAIMED: what is refused is the function that a recursive call answers. With a `Nat`
/// for an answer the same match builds (the next test). THE GAP: lowering past it is
/// unmeasured.
#[test]
fn a_recursive_function_that_passes_its_premise_on_and_answers_a_function_is_refused() {
    let call = "s (Suc (Suc Zero)) f1 f1 (same (Suc (Suc Zero)) f1 f1)";
    for (name, declarations, answer, lane) in [
        (
            "function result",
            nested(
                "fn s (n : Nat) (x : Fin n) (y : Fin n) (p : Holds (feq n x y)) : Nat → Nat",
                ["λk. Suc k", "λk. k", "λk. k", "λk. s m i j p (Suc k)"],
            ),
            format!("{call} Zero"),
            ("N0001", "callee is not a closure"),
        ),
        (
            "lambda-bound premise",
            nested(
                "fn s (n : Nat) (x : Fin n) (y : Fin n) : Holds (feq n x y) → Nat",
                [
                    "λp. Suc Zero",
                    "λp. Zero",
                    "λp. Zero",
                    "λp. Suc (s m i j p)",
                ],
            ),
            call.to_string(),
            ("E0075", "unsupported_dependent_motive"),
        ),
    ] {
        let source = format!("{HEADER}{declarations}const answer : Nat = {answer}\n{MAIN}");
        let expected = (0, "tick\ntick\nend\n".to_string());
        assert_eq!(run_reference(name, &source), expected, "{name}");
        let (code, text) = native(&source).expect_err(name);
        assert_eq!(code, lane.0, "{name}: {text}");
        assert!(text.contains(lane.1), "{name}: {text}");
    }
}

/// Promise class: durable invariant. MEASURED: the same match builds and prints
/// what the interpreter prints when the recursion passes `p` on, when `p` goes to
/// another function, when it is unused, and when the recursion has no premise.
/// CLAIMED: a premise about both indexed arguments is nothing at run time. THE
/// GAP: the second and the third are inlined at closed arguments.
#[test]
fn a_nested_indexed_match_with_a_premise_matches_the_interpreter() {
    let with_premise = "fn s (n : Nat) (x : Fin n) (y : Fin n) (p : Holds (feq n x y)) : Nat";
    let call = "s (Suc (Suc Zero)) f1 f1 (same (Suc (Suc Zero)) f1 f1)";
    for (name, head, last, answer) in [
        ("passed on", with_premise, "Suc (s m i j p)", call),
        (
            "passed elsewhere",
            with_premise,
            "Suc (other m i j p)",
            call,
        ),
        ("unused", with_premise, "Suc (Suc Zero)", call),
        (
            "no premise",
            "fn s (n : Nat) (x : Fin n) (y : Fin n) : Nat",
            "Suc (s m i j)",
            "s (Suc (Suc Zero)) f1 f1",
        ),
    ] {
        assert_two_ticks(
            name,
            &nested(head, ["Suc Zero", "Zero", "Zero", last]),
            answer,
        );
    }
}
