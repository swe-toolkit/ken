//! Native admission and parity for dependent motives with erased fields.
#![cfg(all(target_os = "linux", target_env = "gnu"))]

use std::fs;
use std::os::unix::fs::symlink;
use std::path::Path;
use std::process::{Command, Output};

const KEN: &str = env!("CARGO_BIN_EXE_ken");
const DECISION_MIN: &str =
    include_str!("fixtures/rt_native_dependent_motive_rows/decision_min.ken");
const P1: &str = include_str!("fixtures/rt_native_dependent_motive_rows/p1.ken");
const P3: &str = include_str!("fixtures/rt_native_dependent_motive_rows/p3.ken");
const P4: &str = include_str!("fixtures/rt_native_dependent_motive_rows/p4.ken");
const SMALL_PROFILE: &str = concat!(
    r#"{"runtime":{"invocation_epochs":18446744073709551615},"#,
    r#""call_events":{"event_generations":18446744073709551615,"live_pending_slots":64},"#,
    r#""invocation":{"nodes":64,"words":256,"data_bytes":512,"native_int_limbs":64},"#,
    r#""persistent":{"nodes":64,"words":256,"data_bytes":512,"native_int_limbs":64}}"#,
);
// Resource budget from the measured p3 fixture, which keeps at least 1024
// Tag values live before traversing the list. Not an oracle for collection.
const LARGE_PROFILE: &str = concat!(
    r#"{"runtime":{"invocation_epochs":18446744073709551615},"#,
    r#""call_events":{"event_generations":18446744073709551615,"live_pending_slots":256},"#,
    r#""invocation":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536},"#,
    r#""persistent":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536}}"#,
);

/// A scratch directory with this checkout's catalog beside the sources in it.
/// `ken` finds the catalog only by walking up from the source file, so a
/// temporary directory outside the checkout has none without this link.
fn scratch_with_catalog() -> tempfile::TempDir {
    let scratch = tempfile::tempdir().expect("scratch directory");
    let packages = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages");
    let link = scratch.path().join("catalog/packages");
    fs::create_dir_all(link.parent().unwrap()).expect("create the catalog directory");
    symlink(packages, link).expect("link the checkout's packages");
    scratch
}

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

fn native_build(root: &Path, source: &str, profile: &str) -> Output {
    fs::write(root.join("main.ken"), source).expect("write Ken fixture");
    fs::write(root.join("profile.json"), profile).expect("write resource profile");
    fs::create_dir(root.join("native")).expect("create native output directory");
    run(
        root,
        KEN,
        &["native-build", "main.ken", "native", "profile.json"],
    )
}

// Promise class: durable invariant (evaluation §5 and runtime IR §5).
// Measure: the emitted starter and `ken run` agree on the observed exit and
// streams; an expected exit independently rules out a shared error. Claim:
// erasure preserves the ground result on these dependent matches. The arm
// reversions, not parity alone, identify the enabling compiler paths.
fn assert_parity(name: &str, source: &str, profile: &str, cases: &[(&[&str], i32)]) {
    let scratch = scratch_with_catalog();
    let root = scratch.path();
    let build = native_build(root, source, profile);
    assert!(
        build.status.success(),
        "{name}: native-build must succeed ({:?}): {}",
        build.status,
        String::from_utf8_lossy(&build.stderr)
    );
    for &(args, expected) in cases {
        let mut reference_args = vec!["run", "main.ken", "--"];
        reference_args.extend_from_slice(args);
        let reference = run(root, KEN, &reference_args);
        let native = run(root, "./native/ken-starter", args);
        assert_eq!(
            reference.status.code(),
            Some(expected),
            "{name} ken run {args:?}: {reference:?}"
        );
        assert_eq!(
            native.status, reference.status,
            "{name} native {args:?}: {native:?}"
        );
        assert_eq!(native.stdout, reference.stdout, "{name} stdout {args:?}");
        assert_eq!(native.stderr, reference.stderr, "{name} stderr {args:?}");
    }
}

#[test]
fn decision_min_matches_ken_run() {
    assert_parity("decision_min", DECISION_MIN, LARGE_PROFILE, &[(&[], 12)]);
}

#[test]
fn p1_omega_only_dependency_matches_ken_run() {
    assert_parity("p1", P1, SMALL_PROFILE, &[(&[], 27), (&["one"], 23)]);
}

#[test]
fn p3_erased_constructor_fields_match_ken_run() {
    assert_parity("p3", P3, LARGE_PROFILE, &[(&[], 24), (&["one"], 22)]);
}

// Transition sentinel for the current motive-admission boundary. A future
// extension admitting Type-sorted parameter-dependent fields must replace
// this refusal with a parity row. The pin is for this Wrap field, not for
// rejection of every possible motive with a relevant dependency.
#[test]
fn p4_type_sorted_dependency_refuses_native_build() {
    let scratch = scratch_with_catalog();
    let output = native_build(scratch.path(), P4, SMALL_PROFILE);
    let stderr = std::str::from_utf8(&output.stderr).expect("UTF-8 diagnostic");
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    assert!(
        stderr.lines().any(|line| {
            line.starts_with("error[E0075]:")
                && line.contains("in lane unsupported_dependent_motive:")
        }),
        "{stderr}"
    );
    assert!(output.stdout.is_empty());
    assert!(fs::read_dir(scratch.path().join("native"))
        .unwrap()
        .next()
        .is_none());
}

/// The head of each program below. Its exit status is 10 and what `main` computes; `n` is
/// the number of operands.
const HEAD: &str = r#"program capabilities FS ReadOnly
import Capability.Console.Text (print_line)
import Capability.Process.Exit (host_bind, host_console, host_pure)
fn count (xs : List Bytes) : Nat = match xs { Nil ↦ Zero; Cons _ r ↦ Suc (count r) }
fn num (n : Nat) : Int = match n { Zero ↦ 0; Suc m ↦ add_int 1 (num m) }
fn bit (b : Bool) : Int = match b { True ↦ 1; False ↦ 2 }
fn Holds (b : Bool) : Prop = Equal Bool b True
fn small (n : Nat) : Bool = match n { Zero ↦ True; Suc m ↦ small m }
theorem eqb (b : Bool) : Equal Bool b b = Refl
theorem yes (b : Bool) : Holds True = eqb True
theorem rfl (n : Nat) : Equal Nat n n = Refl
theorem all (n : Nat) : Holds (small n) = match n { Zero ↦ yes True; Suc m ↦ all m }
data Fin : Nat → Type where { FZero : (n : Nat) → Fin (Suc n); FSuc : (n : Nat) → Fin n → Fin (Suc n) }
fn rank (n : Nat) (x : Fin n) : Int = match x { FZero _ ↦ 1; FSuc m y ↦ add_int 1 (rank m y) }
proc say (t : String) : HostIO ReadOnly Unit visits [Console] = host_console ReadOnly Unit (print_line t)
"#;

/// A program whose `main` ends with 10 and `value`.
fn ending_with(declarations: &str, value: &str) -> String {
    format!(
        "{HEAD}{declarations}\n\
         proc main (input : ProcessInput) (_caps : ProgramCaps ReadOnly) \
         : HostIO ReadOnly ExitCode visits [Console] =\n  \
         match input {{ MkProcessInput a _ _ ↦ \
         let n : Nat = count a in \
         host_pure ReadOnly ExitCode (ExitCode.Failure (int_to_uint8_raw (add_int 10 ({value})))) }}\n"
    )
}

/// A program whose `main` performs `action`, which answers a `ty`, and then ends with 10
/// and `value`, which may name the answer `x`.
fn performing(declarations: &str, ty: &str, action: &str, value: &str) -> String {
    format!(
        "{HEAD}{declarations}\n\
         proc main (input : ProcessInput) (_caps : ProgramCaps ReadOnly) \
         : HostIO ReadOnly ExitCode visits [Console] =\n  \
         match input {{ MkProcessInput a _ _ ↦ \
         host_bind ReadOnly ({ty}) ExitCode ({action}) (λx. \
         host_pure ReadOnly ExitCode (ExitCode.Failure (int_to_uint8_raw (add_int 10 ({value}))))) }}\n"
    )
}

const OPERANDS: [&str; 3] = ["1", "2", "3"];

/// Builds the program, and runs it with 0 to 3 operands and under `ken run`. Each line of
/// `ends` is the output and the exit status. `None` is a fault.
fn assert_ends(name: &str, source: &str, ends: [(&str, Option<i32>); 4]) {
    let scratch = scratch_with_catalog();
    let root = scratch.path();
    let build = native_build(root, source, LARGE_PROFILE);
    let refusal = String::from_utf8_lossy(&build.stderr);
    assert!(build.status.success(), "{name}: {refusal}");
    for (count, (output, end)) in ends.into_iter().enumerate() {
        let operands = &OPERANDS[..count];
        let mut reference = vec!["run", "main.ken", "--"];
        reference.extend_from_slice(operands);
        let reference = run(root, KEN, &reference);
        let native = run(root, "./native/ken-starter", operands);
        assert_eq!(
            reference.status.code(),
            Some(end.unwrap_or(101)),
            "{name} {operands:?}: {reference:?}"
        );
        assert_eq!(
            native.status.code(),
            Some(end.unwrap_or(1)),
            "{name} {operands:?}: {native:?}"
        );
        let trap = String::from_utf8_lossy(&native.stderr).contains("ken native trap");
        assert_eq!(trap, end.is_none(), "{name} {operands:?}: {native:?}");
        for (lane, run) in [("ken run", reference), ("native", native)] {
            let printed = String::from_utf8_lossy(&run.stdout);
            assert_eq!(printed, output, "{name} {operands:?} {lane}");
        }
    }
}

/// The exit statuses of a program without output.
fn silent(ends: [i32; 4]) -> [(&'static str, Option<i32>); 4] {
    ends.map(|end| ("", Some(end)))
}

/// SOURCE: `spec/40-runtime/42-evaluation.md` §2; Architect evt_kmas5e1vzqhc. Promise class:
/// durable invariant. MEASURED: functions whose answer's type names the matched number only
/// in the index of a family, also as the parameter of a list and in the catalog's
/// `fin_elements`, and functions of a type that a match computes to be `Int` in each arm,
/// with 0 to 3 operands. CLAIMED: a type that differs only in what is not there at run time
/// is one type for native code. THE GAP: three programs, one indexed family.
#[test]
fn an_answer_whose_type_differs_only_in_an_index_builds() {
    let fins = ending_with(
        "fn up (m : Nat) (xs : List (Fin m)) : List (Fin (Suc m)) = match xs { \
           Nil ↦ Nil (Fin (Suc m)); Cons x r ↦ Cons (Fin (Suc m)) (FSuc m x) (up m r) }\n\
         fn each (n : Nat) : List (Fin n) = match n { \
           Zero ↦ Nil (Fin Zero); Suc m ↦ Cons (Fin (Suc m)) (FZero m) (up m (each m)) }\n\
         fn total (n : Nat) (xs : List (Fin n)) : Int = match xs { \
           Nil ↦ 0; Cons x r ↦ add_int (rank n x) (total n r) }",
        "total n (each n)",
    );
    // 1 + 2 + … + n
    assert_ends("list of Fin", &fins, silent([10, 11, 13, 16]));
    let computed = ending_with(
        "fn Ans (n : Nat) : Type = match n { Zero ↦ Int; Suc _ ↦ Int }\n\
         fn f (n : Nat) : Ans n = match n { Zero ↦ 3; Suc _ ↦ 4 }\n\
         fn take (n : Nat) : Ans n → Int = match n { Zero ↦ λx. x; Suc _ ↦ λx. add_int x 1 }",
        "let v : Ans n = f n in add_int (take n v) (take n v)",
    );
    assert_ends("computed type", &computed, silent([16, 20, 20, 20]));
}

/// SOURCE: as above, and evt_74fh9260n50qd. Promise class: durable invariant. MEASURED:
/// functions of two premises about the matched number, with a number behind, between or
/// after them, or with a part of a pair, and one whose premise is another proposition in
/// each arm; in `faults` the arm for 0 divides by its argument and the other one does not
/// read it. CLAIMED: each arm gets its arguments in their order, and only the chosen arm
/// runs. THE GAP: five programs, one matched family.
#[test]
fn a_function_of_premises_about_the_matched_value_builds() {
    let both = "fn f (n : Nat) : Holds (small n) → Equal Nat n n → Int = match n { \
                Zero ↦ λp q. 3; Suc m ↦ λp q. add_int 4 (num m) }";
    let both = ending_with(both, "f n (all n) (rfl n)");
    assert_ends("two premises", &both, silent([13, 14, 15, 16]));
    let between = "fn f (n : Nat) : Holds (small n) → (d : Int) → Equal Nat n n → Int → Int = \
                   match n { Zero ↦ λp d q e. sub_int d e; \
                   Suc m ↦ λp d q e. add_int (sub_int e d) (num m) }";
    let between = ending_with(between, "f n (all n) 9 (rfl n) 11");
    assert_ends("between", &between, silent([8, 12, 13, 14]));
    // `h` counts its first operand down and hands `v` on, so the pair is not known.
    let part = ending_with(
        "fn f (n : Nat) : Equal Nat n n → (d : Int) → Equal Nat n n → Int = match n { \
           Zero ↦ λp d q. d; Suc m ↦ λp d q. add_int d (num m) }\n\
         fn h (k : Nat) (n : Nat) (v : Pair Int Int) : Int = match k { \
           Zero ↦ add_int (f n (rfl n) v.1 (rfl n)) v.2; Suc j ↦ h j n v }",
        "let v : Pair Int Int = (3, num n) in h n n v",
    );
    assert_ends("part of a pair", &part, silent([13, 14, 16, 18]));
    let claims = ending_with(
        "fn Claim (n : Nat) : Prop = match n { \
           Zero ↦ Holds True; Suc _ ↦ Equal Nat Zero Zero }\n\
         theorem claim (n : Nat) : Claim n = match n { Zero ↦ yes True; Suc _ ↦ rfl Zero }\n\
         fn g (n : Nat) : Claim n → Int = match n { Zero ↦ λp. 3; Suc _ ↦ λq. 4 }",
        "g n (claim n)",
    );
    assert_ends("two propositions", &claims, silent([13, 14, 14, 14]));
    let faults = "fn f (n : Nat) : Equal Nat n n → Holds (small n) → (d : Int) → Int = \
                  match n { Zero ↦ λp q d. div_int 6 d; Suc m ↦ λp q d. 5 }";
    let faults = ending_with(faults, "f n (rfl n) (all n) 0");
    let fifteen = ("", Some(15));
    assert_ends("faults", &faults, [("", None), fifteen, fifteen, fifteen]);
}

/// SOURCE: `spec/40-runtime/42-evaluation.md` §2 and §5a; evt_kmas5e1vzqhc. Promise class:
/// durable invariant. MEASURED: actions that print while they fold over the number of
/// operands and answer a `Fin` or a list of them, one whose answer nobody reads, and one
/// behind two premises. CLAIMED: each action runs once and in its place. THE GAP: four
/// programs, all with the console.
#[test]
fn an_action_whose_answer_has_such_a_type_runs_once_and_in_order() {
    let some = |ends: [(&'static str, i32); 4]| ends.map(|(output, end)| (output, Some(end)));
    let pick = "proc pick (n : Nat) : HostIO ReadOnly (Fin (Suc n)) visits [Console] = match n { \
        Zero ↦ host_bind ReadOnly Unit (Fin (Suc Zero)) (say \"zero\") \
          (λ_. host_pure ReadOnly (Fin (Suc Zero)) (FZero Zero)); \
        Suc m ↦ host_bind ReadOnly Unit (Fin (Suc (Suc m))) (say \"more\") \
          (λ_. host_bind ReadOnly (Fin (Suc m)) (Fin (Suc (Suc m))) (pick m) \
            (λx. host_pure ReadOnly (Fin (Suc (Suc m))) (FSuc (Suc m) x))) }";
    let pick = performing(
        pick,
        "Fin (Suc (count a))",
        "pick (count a)",
        "rank (Suc (count a)) x",
    );
    let ends = some([
        ("zero\n", 11),
        ("more\nzero\n", 12),
        ("more\nmore\nzero\n", 13),
        ("more\nmore\nmore\nzero\n", 14),
    ]);
    assert_ends("fin", &pick, ends);
    let unread =
        "proc pick (n : Nat) : HostIO ReadOnly (List (Fin n)) visits [Console] = match n { \
        Zero ↦ host_bind ReadOnly Unit (List (Fin Zero)) (say \"zero\") \
          (λ_. host_pure ReadOnly (List (Fin Zero)) (Nil (Fin Zero))); \
        Suc m ↦ host_bind ReadOnly (List (Fin m)) (List (Fin (Suc m))) (pick m) \
          (λ_. host_bind ReadOnly Unit (List (Fin (Suc m))) (say \"more\") \
            (λ_. host_pure ReadOnly (List (Fin (Suc m))) (Nil (Fin (Suc m))))) }";
    let unread = performing(
        unread,
        "List (Fin (count a))",
        "pick (count a)",
        "num (count a)",
    );
    let ends = some([
        ("zero\n", 10),
        ("zero\nmore\n", 11),
        ("zero\nmore\nmore\n", 12),
        ("zero\nmore\nmore\nmore\n", 13),
    ]);
    assert_ends("unread", &unread, ends);
    let premises = performing(
        "proc act (n : Nat) : Holds (small n) → Equal Nat n n → \
         HostIO ReadOnly Unit visits [Console] = match n { \
         Zero ↦ λp q. say \"zero\"; Suc m ↦ λp q. say \"more\" }",
        "Unit",
        "act (count a) (all (count a)) (rfl (count a))",
        "num (count a)",
    );
    let ends = some([
        ("zero\n", 10),
        ("more\n", 11),
        ("more\n", 12),
        ("more\n", 13),
    ]);
    assert_ends("premises", &premises, ends);
}

/// SOURCE: `spec/40-runtime/42-evaluation.md` §2; Architect evt_tcg4n483er45. Promise class:
/// durable invariant. MEASURED: functions of two or three vectors of one length that match
/// on one of them, on each in turn, or pass them on in another order, and of a shorter
/// vector or a `Fin` beside the matched one; where the length is `Suc n`, or known from an
/// outer match, the arm for `VNil` can't be reached. CLAIMED: such an arm takes the other
/// arguments and is nothing at run time. THE GAP: eight programs, one matched family; the
/// other argument is never computed in the call.
#[test]
fn a_match_on_one_of_several_vectors_of_a_length_builds() {
    const VEC: &str = "data Vec (A : Type) : Nat → Type where { VNil : Vec A Zero; \
        VCons : (n : Nat) → A → Vec A n → Vec A (Suc n) }\n\
      fn sum (n : Nat) (v : Vec Int n) : Int = match v { \
        VNil ↦ 0; VCons m a xs ↦ add_int a (sum m xs) }\n\
      fn rep (n : Nat) (x : Int) : Vec Int n = match n { \
        Zero ↦ VNil Int; Suc m ↦ VCons Int m x (rep m x) }\n";
    let longer = "(n : Nat) (w : Vec Int (Suc n)) (u : Vec Int (Suc n)) : Int";
    let three = "(n : Nat) (v : Vec Int n) (w : Vec Int n) (u : Vec Int n)";
    // `h` calls `f` after it counted its first operand down, so that `f` stays a function
    // of operands that are not known.
    let counted = |f: String| {
        format!("{f}\nfn h (k : Nat) {longer} = match k {{ Zero ↦ f n w u; Suc j ↦ h j n w u }}")
    };
    let twice = "h n n (rep (Suc n) 2) (rep (Suc n) 3)";
    let thrice = "f n (rep n 1) (rep n 2) (rep n 3)";
    for (name, declarations, value, ends) in [
        (
            "one of two",
            counted(format!(
                "fn f {longer} = match w {{ VCons m b ys ↦ add_int b 1 }}"
            )),
            twice.to_string(),
            [13, 13, 13, 13],
        ),
        (
            "the other one is read",
            counted(format!(
                "fn f {longer} = match w {{ VCons m b ys ↦ add_int b (sum (Suc m) u) }}"
            )),
            twice.to_string(),
            [15, 18, 21, 24],
        ),
        (
            "a shorter one is read",
            format!(
                "fn f (n : Nat) (w : Vec Int n) (v : Vec Int (Suc n)) : Int = \
                 match v {{ VCons m a xs ↦ add_int a (sum m w) }}\n\
                 fn h (k : Nat) (n : Nat) (w : Vec Int n) (v : Vec Int (Suc n)) : Int = \
                 match k {{ Zero ↦ f n w v; Suc j ↦ h j n w v }}"
            ),
            "h n n (rep n 3) (rep (Suc n) 2)".to_string(),
            [12, 15, 18, 21],
        ),
        (
            "a number below the length is read",
            format!(
                "fn f (n : Nat) (w : Fin (Suc n)) (v : Vec Int (Suc n)) : Int = \
                 match v {{ VCons m a xs ↦ add_int a (rank (Suc m) w) }}\n\
                 fn h (k : Nat) (n : Nat) (w : Fin (Suc n)) (v : Vec Int (Suc n)) : Int = \
                 match k {{ Zero ↦ f n w v; Suc j ↦ h j n w v }}"
            ),
            "h n n (FZero n) (rep (Suc n) 2)".to_string(),
            [13, 13, 13, 13],
        ),
        (
            "each in turn",
            format!(
                "fn f {three} : Int = match v {{ VNil ↦ 0; VCons m a xs ↦ match w {{ \
                   VCons _ b ys ↦ match u {{ VCons _ c zs ↦ add_int a (add_int b c) }} }} }}\n\
                 fn h (k : Nat) {three} : Int = match k {{ \
                   Zero ↦ f n v w u; Suc j ↦ h j n v w u }}"
            ),
            "h n n (rep n 1) (rep n 2) (rep n 3)".to_string(),
            [10, 16, 16, 16],
        ),
        (
            "passed on in another order",
            format!(
                "fn f {three} : Int = match v {{ VNil ↦ sum n u; VCons m a xs ↦ match w {{ \
                   VCons _ b ys ↦ add_int b (f m xs ys xs) }} }}"
            ),
            thrice.to_string(),
            [10, 12, 14, 16],
        ),
        (
            "a vector of sums",
            format!(
                "fn f {three} : Vec Int n = match v {{ VNil ↦ VNil Int; VCons m a xs ↦ match w {{ \
                   VCons _ b ys ↦ match u {{ VCons _ c zs ↦ \
                     VCons Int m (add_int a (add_int b c)) (f m xs ys zs) }} }} }}"
            ),
            format!("sum n ({thrice})"),
            [10, 16, 22, 28],
        ),
        (
            "every arm is reached",
            format!(
                "fn f {three} : Int = match v {{ \
                   VNil ↦ sum n w; VCons m b ys ↦ add_int b (sum n u) }}\n\
                 fn h (k : Nat) (n : Nat) (w : Vec Int n) : Int = match k {{ \
                   Zero ↦ f n w w w; Suc j ↦ h j n w }}"
            ),
            "h n n (rep n 2)".to_string(),
            [10, 14, 16, 18],
        ),
    ] {
        let declarations = format!("{VEC}{declarations}");
        assert_ends(name, &ending_with(&declarations, &value), silent(ends));
    }
}

/// Asserts that the native build refuses the program with E0075, and that `ken run` ends with
/// `with_one` for one operand.
fn assert_unsupported(name: &str, source: &str, with_one: i32) {
    // `index` is refused at the cast from the type that an arm answers to the one it has to.
    let lane = match name {
        "index" => "in lane unsupported_checked_body_shape:",
        _ => "in lane unsupported_dependent_motive:",
    };
    assert_refused(name, source, ["error[E0075]:", lane], ("", with_one));
}

/// Asserts that the native build refuses the program with all of `causes` and writes nothing,
/// and what `ken run` prints and how it ends with one operand.
fn assert_refused(name: &str, source: &str, causes: [&str; 2], with_one: (&str, i32)) {
    let scratch = scratch_with_catalog();
    let root = scratch.path();
    let build = native_build(root, source, LARGE_PROFILE);
    let refusal = String::from_utf8_lossy(&build.stderr);
    assert_eq!(build.status.code(), Some(1), "{name}: {refusal}");
    for cause in causes {
        assert!(refusal.contains(cause), "{name}: {refusal}");
    }
    let mut written = fs::read_dir(root.join("native")).unwrap();
    assert!(written.next().is_none(), "{name}");
    let reference = run(root, KEN, &["run", "main.ken", "--", "1"]);
    let printed = String::from_utf8_lossy(&reference.stdout);
    let (output, status) = with_one;
    assert_eq!(
        (&*printed, reference.status.code()),
        (output, Some(status)),
        "{name}: {reference:?}"
    );
}

/// SOURCE: evt_74fh9260n50qd, the programs `k_res` and `k_act`. Promise class: transition
/// sentinels. They retire when a match can take an argument that computes. MEASURED: the
/// native build refuses each, with this code and cause, and `ken run` runs it with one
/// operand. CLAIMED: no recursive result and no action is handed into an arm, where it would
/// run once for each use or not at all. THE GAP: one program each.
#[test]
fn an_argument_that_recurs_or_acts_is_refused() {
    let premises = "Equal Nat n n → Holds (small n)";
    let f = format!(
        "fn f (n : Nat) : {premises} → (d : Int) → Int = match n {{ \
           Zero ↦ λp q d. d; Suc m ↦ λp q d. add_int d 2 }}\n\
         fn g (n : Nat) : Int = match n {{ Zero ↦ 1; Suc m ↦ f m (rfl m) (all m) (g m) }}"
    );
    let act = format!(
        "proc act (n : Nat) : {premises} → HostIO ReadOnly Unit → \
           HostIO ReadOnly Unit visits [Console] = match n {{ \
           Zero ↦ λp q x. x; Suc m ↦ λp q x. say \"more\" }}"
    );
    let motive = ["error[E0075]:", "in lane unsupported_dependent_motive:"];
    let count = "(count a)";
    for (name, source, causes, with_one) in [
        ("recursive result", ending_with(&f, "g n"), motive, ("", 11)),
        (
            "action",
            performing(
                &act,
                "Unit",
                &format!("act {count} (rfl {count}) (all {count}) (say \"given\")"),
                &format!("num {count}"),
            ),
            motive,
            ("more\n", 11),
        ),
    ] {
        assert_refused(name, &source, causes, with_one);
    }
}

/// SOURCE: evt_74fh9260n50qd, the program `k_inner`; `spec/40-runtime/42-evaluation.md` §2.
/// Promise class: durable invariant. MEASURED: an arm answers what a recursive function
/// answers, a function that takes the arm's argument; both lanes end alike for zero to three
/// operands. CLAIMED: the arm's argument becomes an argument of the recursive function. THE
/// GAP: one program.
#[test]
fn an_arm_answers_a_function_that_a_recursion_answers() {
    let inner = "fn g (k : Nat) : Int → Int = match k { \
           Zero ↦ λd. d; Suc j ↦ λd. add_int 1 (g j (add_int d d)) }\n\
         fn f (n : Nat) (k : Nat) : Equal Nat n n → Holds (small n) → (d : Int) → Int = \
           match n { Zero ↦ λp q d. d; Suc m ↦ λp q. g k }";
    assert_ends(
        "fold in an arm",
        &ending_with(inner, "f n n (rfl n) (all n) 3"),
        silent([13, 17, 24, 37]),
    );
}

/// SOURCE: evt_kmas5e1vzqhc and evt_74fh9260n50qd. Promise class: durable invariant for the
/// first five, whose values differ at run time: a number or a truth value, as an argument,
/// in a list, as a field of a family chosen by a number and as the index of a family, and a
/// function of a proof or of a number. The last two are transition sentinels: they retire
/// when a match can take an argument that computes. MEASURED: `ken run` runs each with one
/// operand, and the native build refuses it as E0075. CLAIMED: native code never reads a
/// value in the form of another type. THE GAP: seven programs.
#[test]
fn an_answer_whose_type_differs_at_run_time_is_refused() {
    let ans = "fn Ans (n : Nat) : Type = match n { Zero ↦ Int; Suc _ ↦ Bool }\n\
               fn f (n : Nat) : Ans n = match n { Zero ↦ 3; Suc _ ↦ True }\n";
    let take = "fn take (n : Nat) : Ans n → Int = match n { Zero ↦ λx. x; Suc _ ↦ λx. bit x }";
    let read = "let v : Ans n = f n in add_int (take n v) (take n v)";
    let list = "fn each (n : Nat) : List (Ans n) = match n { \
                  Zero ↦ Cons (Ans Zero) 3 (Nil (Ans Zero)); \
                  Suc m ↦ Cons (Ans (Suc m)) True (Nil (Ans (Suc m))) }\n\
                fn len (n : Nat) (xs : List (Ans n)) : Int = match xs { \
                  Nil ↦ 0; Cons _ r ↦ add_int 1 (len n r) }";
    let hold = "data Hold (n : Nat) : Type where { MkHold : Ans n → Hold n }\n\
                fn hold (n : Nat) : Hold n = match n { \
                  Zero ↦ MkHold Zero 3; Suc m ↦ MkHold (Suc m) True }\n\
                fn read (n : Nat) (h : Hold n) : Int = match h { MkHold _ ↦ 5 }";
    let index = "data Kind : Type → Type where { AnInt : Kind Int; ABool : Kind Bool }\n\
                 fn of (a : Type) (k : Kind a) : a = match k { AnInt ↦ 3; ABool ↦ True }\n\
                 fn h (j : Nat) (k : Kind Int) : Int = match j { Zero ↦ of Int k; Suc i ↦ h i k }";
    // The arm that takes a proof is the second one: if the first arm did, the match would be
    // refused also as one that still waits for a proof.
    let mixed =
        "fn Arg (n : Nat) : Type = match n { Zero ↦ Int → Int; Suc _ ↦ Holds True → Int }\n\
                 fn f (n : Nat) : Arg n = match n { Zero ↦ λx. add_int x 1; Suc _ ↦ λp. 3 }\n\
                 fn take (n : Nat) : Arg n → Int = match n { \
                   Zero ↦ λg. g 5; Suc _ ↦ λg. g (yes True) }";
    let same = "fn Ans (n : Nat) : Type = match n { Zero ↦ Int; Suc _ ↦ Int }\n\
                fn f (n : Nat) : Ans n = match n { Zero ↦ 3; Suc _ ↦ 4 }\n\
                fn take (n : Nat) : Ans n → Int = match n { Zero ↦ λx. x; Suc _ ↦ λx. add_int x 1 }";
    // Bound first: an argument that computes would be refused whatever its type.
    let take_twice = "let g : Arg n = f n in add_int (take n g) (take n g)";
    let computes = "fn f (n : Nat) : Equal Nat n n → Holds (small n) → Int → Int = match n { \
                    Zero ↦ λp q d. 3; Suc m ↦ λp q d. add_int d 1 }";
    for (name, declarations, value, with_one) in [
        ("argument", format!("{ans}{take}"), read, 12),
        ("list", format!("{ans}{list}"), "len n (each n)", 11),
        ("field", format!("{ans}{hold}"), "read n (hold n)", 15),
        ("index", index.into(), "h n AnInt", 13),
        ("proof or number", mixed.into(), take_twice, 16),
        ("a computed value", same.into(), "take n (f n)", 15),
        (
            "computes",
            computes.into(),
            "f n (rfl n) (all n) (div_int 6 (num n))",
            17,
        ),
    ] {
        assert_unsupported(name, &ending_with(&declarations, value), with_one);
    }
}

/// A bracket around a body that answers `value`, and prints `text` first if there is one.
fn bracket(text: &str, value: &str) -> String {
    let answer = format!("host_pure ReadOnly Bd (ResourceBodyOk Int Int ({value}))");
    let body = match text {
        "" => answer,
        text => format!("host_bind ReadOnly Unit Bd (say \"{text}\") (λ_. {answer})"),
    };
    format!(
        "host_bind ReadOnly Closed Int (withBuffer ReadOnly Int Int 8 (λ_. {body})) \
         (λr. host_pure ReadOnly Int (got r))"
    )
}

/// A program that performs `h n n` with the arguments `given`, after `n` calls of `h` by
/// itself, and ends with 10 and its answer. `h` takes the `parameters`, pairs of a name and a
/// type, and then does `call`, which is a call of `f`. `f` takes `n` and is of type `ty`.
fn through_a_loop(
    (ty, f): (&str, &str),
    parameters: &[(&str, &str)],
    call: &str,
    given: &str,
) -> String {
    const ACT: &str = "HostIO ReadOnly Int visits [FS, Console]";
    let taken: String = parameters
        .iter()
        .map(|(name, ty)| format!(" ({name} : {ty})"))
        .collect();
    let names: String = parameters
        .iter()
        .map(|(name, _)| format!(" {name}"))
        .collect();
    let declarations = format!(
        "const Bd : Type = ResourceBodyResult Int Int\n\
         const Closed : Type = Result ResourceError (ResourceBracketResult Int Int)\n\
         fn got (r : Closed) : Int = match r {{ Err _ ↦ 50; Ok b ↦ match b {{ \
           ResourceBracketOk x ↦ x; ResourceBracketBodyError x ↦ add_int 20 x; \
           ResourceBracketReleaseError _ ↦ 51; \
           ResourceBracketBodyAndReleaseError _ _ ↦ 52 }} }}\n\
         data Vec : Nat → Type where {{ VNil : Vec Zero; \
           VCons : (n : Nat) → Int → Vec n → Vec (Suc n) }}\n\
         fn sum (n : Nat) (v : Vec n) : Int = match v {{ VNil ↦ 0; \
           VCons m a xs ↦ add_int a (sum m xs) }}\n\
         fn rep (n : Nat) (x : Int) : Vec n = match n {{ Zero ↦ VNil; \
           Suc m ↦ VCons m x (rep m (add_int x 1)) }}\n\
         proc f (n : Nat) {ty}{ACT} = {f}\n\
         proc h (k : Nat) (n : Nat){taken} : {ACT} = match k {{ Zero ↦ {call}; \
           Suc j ↦ h j n{names} }}"
    );
    let source = performing(
        &declarations,
        "Int",
        &format!("h (count a) (count a) {given}"),
        "x",
    );
    source
        .replace(
            "visits [Console] =\n  match input",
            "visits [FS, Console] =\n  match input",
        )
        .replace(
            "import Capability.Process.Exit",
            "import Capability.System.Resource (ResourceBodyOk, ResourceBodyErr, \
             ResourceBodyResult, ResourceBracketOk, ResourceBracketBodyError, \
             ResourceBracketReleaseError, ResourceBracketBodyAndReleaseError, \
             ResourceBracketResult, withBuffer)\nimport Capability.Process.Exit",
        )
}

/// What each of the programs below prints.
const A_OR_B: [&str; 4] = ["a\n", "b\n", "b\n", "b\n"];
const PREMISES: &str = ": Equal Nat n n → Holds (small n) → ";

/// SOURCE: `spec/40-runtime/42-evaluation.md` §2; evt_2ay0cnrkmpkv1. Promise class: durable
/// invariant. MEASURED: an action that takes a number or two vectors behind its match is
/// called with a variable, and its arms open a bracket whose body prints; beside each, the
/// same with a literal, without the print, with the parameters in front of the match, and
/// with one vector only. CLAIMED: the arm reads the variable itself, so the code after a step
/// does not keep one value twice. THE GAP: seven programs, one kind of bracket.
#[test]
fn an_arm_that_opens_a_bracket_takes_a_variable() {
    let arms = |a: &str, b: &str| {
        let (a, b) = (bracket(a, "1"), bracket(b, "2"));
        format!("match n {{ Zero ↦ λp q d. {a}; Suc m ↦ λp q d. {b} }}")
    };
    let ty = format!("{PREMISES}Int → ");
    let in_front = "(p : Equal Nat n n) (q : Holds (small n)) (d : Int) : ";
    let call = |argument: &str| format!("f n (rfl n) (all n) {argument}");
    let number = [("e", "Int")];
    let loud = arms("a", "b");
    for (name, f, call, output) in [
        ("variable", (&*ty, loud.clone()), call("e"), A_OR_B),
        ("literal", (&*ty, loud.clone()), call("4"), A_OR_B),
        ("quiet", (&*ty, arms("", "")), call("e"), [""; 4]),
        (
            "parameter",
            (in_front, loud.replace("λp q d. ", "")),
            call("e"),
            A_OR_B,
        ),
    ] {
        let source = through_a_loop((f.0, &f.1), &number, &call, "5");
        let mut ends = [11, 12, 12, 12].into_iter();
        assert_ends(name, &source, output.map(|text| (text, ends.next())));
    }

    let arms = |a: &str, b: &str, read: &str| {
        let (a, b) = (bracket(a, "0"), bracket(b, &format!("add_int x {read}")));
        format!("match v {{ VNil ↦ {a}; VCons m x xs ↦ {b} }}")
    };
    let vectors = [("v", "Vec n"), ("w", "Vec n"), ("u", "Vec n")];
    let numbers = [("v", "Vec n"), ("w", "Int"), ("u", "Int")];
    let three = "(v : Vec n) (w : Vec n) (u : Vec n) : ";
    let one = "(v : Vec n) (w : Int) (u : Int) : ";
    let given = [
        "(rep (count a) 1) (rep (count a) 2) (rep (count a) 3)",
        "(rep (count a) 1) 2 3",
    ];
    let sum = "(sum (Suc m) u)";
    for (name, f, parameters, given, output, ends) in [
        (
            "three vectors",
            (three, arms("a", "b", sum)),
            vectors,
            given[0],
            A_OR_B,
            [10, 14, 18, 23],
        ),
        (
            "quiet vectors",
            (three, arms("", "", sum)),
            vectors,
            given[0],
            [""; 4],
            [10, 14, 18, 23],
        ),
        (
            "one vector",
            (one, arms("a", "b", "u")),
            numbers,
            given[1],
            A_OR_B,
            [10, 14, 14, 14],
        ),
    ] {
        let source = through_a_loop((f.0, &f.1), &parameters, "f n v w u", given);
        let mut ends = ends.into_iter();
        assert_ends(name, &source, output.map(|text| (text, ends.next())));
    }
}

/// SOURCE: as above. Promise class: durable invariant. MEASURED: one value gets a second name
/// in front of such a bracket: by a `let` of the source, in an arm that takes the variable or
/// in one that reads a parameter, and by two parameters that are given the same variable.
/// CLAIMED: however many names a value has, native code keeps it once. THE GAP: three
/// programs, two names each.
#[test]
fn a_value_with_two_names_in_front_of_a_bracket_is_kept_once() {
    let arms = |taken: &str, named: &str| {
        let (a, b) = ("add_int (add_int c d) 1", "add_int (add_int c d) 2");
        let (a, b) = (bracket("a", a), bracket("b", b));
        format!("match n {{ Zero ↦ {taken}{named}{a}; Suc m ↦ {taken}{named}{b} }}")
    };
    let named = "let c : Int = d in ";
    let in_front = "(p : Equal Nat n n) (q : Holds (small n)) (d : Int) : ";
    let (one, two) = (
        format!("{PREMISES}Int → "),
        format!("{PREMISES}Int → Int → "),
    );
    for (name, ty, f, call) in [
        (
            "arm",
            &*one,
            arms("λp q d. ", named),
            "f n (rfl n) (all n) e",
        ),
        (
            "parameter",
            in_front,
            arms("", named),
            "f n (rfl n) (all n) e",
        ),
        (
            "twice",
            &*two,
            arms("λp q d c. ", ""),
            "f n (rfl n) (all n) e e",
        ),
    ] {
        let source = through_a_loop((ty, &f), &[("e", "Int")], call, "5");
        let mut ends = [21, 22, 22, 22].into_iter();
        assert_ends(name, &source, A_OR_B.map(|text| (text, ends.next())));
    }
}

/// SOURCE: `spec/40-runtime/42-evaluation.md` §2 and §3.3; evt_5yeqadz161gqj. Promise class:
/// durable invariant. MEASURED: an argument that divides is computed in front of the call, and
/// the run that divides by zero prints nothing; and two functions of 40 levels, where each
/// level reads what the one below answers under a name of its own, as such an argument or as
/// the result of a fold. CLAIMED: only a plain variable loses its second name: what computes
/// does so once, where it stands. THE GAP: three programs; that the deep ones end in time is
/// what shows that no level computes twice.
#[test]
fn an_argument_that_computes_is_computed_once_and_in_its_place() {
    let (a, b) = ("add_int (add_int d d) 1", "add_int (add_int d d) 2");
    let (a, b) = (bracket("a", a), bracket("b", b));
    let f = format!("match n {{ Zero ↦ λp q d. {a}; Suc m ↦ λp q d. {b} }}");
    let call = "let x : Int = div_int 12 (sub_int e (num n)) in f n (rfl n) (all n) x";
    let ty = format!("{PREMISES}Int → ");
    let source = through_a_loop((&ty, &f), &[("e", "Int")], call, "3");
    let ends = [
        ("a\n", Some(19)),
        ("b\n", Some(24)),
        ("b\n", Some(36)),
        ("", None),
    ];
    assert_ends("in its place", &source, ends);

    let many = "fn four (n : Nat) : Nat = Suc (Suc (Suc (Suc n)))\n\
                fn many (n : Nat) : Nat = four (four (four (four (four (four (four (four (four (four n)))))))))\n";
    let argument = "fn f (n : Nat) : Equal Nat n n → Holds (small n) → Int → Int = match n { \
          Zero ↦ λp q d. add_int d (match leq_int d 2 { True ↦ 1; False ↦ 0 }); \
          Suc m ↦ λp q d. match leq_int d 9 { True ↦ add_int d 1; False ↦ 3 } }\n\
        fn w (k : Nat) (n : Nat) : Int = match k { Zero ↦ 1; \
          Suc j ↦ let x : Int = div_int 60 (sub_int 65 (w j n)) in f n (rfl n) (all n) x }";
    let source = ending_with(&format!("{many}{argument}"), "w (many n) n");
    assert_ends("an argument", &source, silent([11, 11, 11, 11]));

    let result = "data R = RL Int | RN (List R)\n\
        fn chain (n : Nat) (k : Int) : R = match n { Zero ↦ RL k; \
          Suc m ↦ RN (Cons R (chain m k) (Nil R)) }\n\
        fn deep (t : R) : Int = match t { RL k ↦ div_int 60 k; RN c ↦ match c { Nil ↦ 1; \
          Cons p _ ↦ let x : Int = (recursive result for p) in match leq_int x 90 { \
            True ↦ add_int 1 (sub_int (add_int x x) x); False ↦ x } } }";
    let value = "deep (chain (many n) (sub_int 3 (num n)))";
    let source = ending_with(&format!("{many}{result}"), value);
    let ends = [("", Some(70)), ("", Some(81)), ("", Some(101)), ("", None)];
    assert_ends("a result", &source, ends);
}
