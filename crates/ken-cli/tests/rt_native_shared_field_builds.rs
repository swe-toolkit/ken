//! LANG-NATIVE-SHARED-FIELD-LOSES-A-BUILD and
//! LANG-NATIVE-FUNCTION-RECORD-CHOSEN-AT-RUN-TIME: what the native build keeps in a
//! `let` so that it is computed once takes no build away. A value that nothing reads is
//! not compiled, and a number that also stands in a type is not computed by the build.
//!
//! **Promise classes.** That the native program answers as `ken run` does is a durable
//! invariant (`spec/40-runtime/42-evaluation.md` §2), and so is that these programs
//! build. The limit on processor time is none of the build's promises: it only ends a
//! build that would otherwise not end. The row that expects a refusal is a transition
//! sentinel and names what retires it.
//!
//! **MEASURED:** the exit status in both lanes, for a text of one octet and of six, and
//! that each build ends within [`SECONDS`] of processor time. **CLAIMED:** a value that
//! cannot fault and that nothing reads once the program is reduced is not compiled,
//! wherever it stands; and a computed number in a type costs the build nothing. **GAP:**
//! a function that is chosen at run time and reads a value only in a case that no call
//! takes still keeps the value.

#![cfg(target_os = "linux")]

use std::path::Path;
use std::process::{Command, Output};

const KEN: &str = env!("CARGO_BIN_EXE_ken");

/// The processor time that one build may take. An unoptimized compiler needs about a
/// tenth of it for each program here. One that computes the number in the type needs
/// many minutes.
const SECONDS: u32 = 60;

const PROFILE: &str = r#"{"runtime":{"invocation_epochs":18446744073709551615},"call_events":{"event_generations":18446744073709551615,"live_pending_slots":256},"invocation":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536},"persistent":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536}}"#;

/// A program that exits with `answer n`, where `n` is the length of its argument.
fn program(declarations: &str, answer: &str) -> String {
    format!(
        "program capabilities FS FullAccess

import Capability.Process.Exit (host_pure)

fn sum (xs : List Int) : Int = match xs {{ Nil ↦ (0 : Int); Cons x r ↦ add_int x (sum r) }}

fn map (f : Int → Int) (xs : List Int) : List Int =
  match xs {{ Nil ↦ Nil Int; Cons x r ↦ Cons Int (f x) (map f r) }}

const three : List Int =
  Cons Int (1 : Int) (Cons Int (2 : Int) (Cons Int (3 : Int) (Nil Int)))

{declarations}

fn answer (n : Int) : Int = {answer}

proc main (input : ProcessInput) (_caps : ProgramCaps FullAccess) : HostIO FullAccess ExitCode visits [FS] =
  match input {{ MkProcessInput arguments _ _ ↦ match arguments {{
    Nil ↦ host_pure FullAccess ExitCode ExitCode.Success;
    Cons text _ ↦ host_pure FullAccess ExitCode (ExitCode.Failure (int_to_uint8_raw (answer (bytes_length text)))) }} }}
"
    )
}

/// Builds the program in `folder`.
fn build(folder: &Path, text: &str) -> Output {
    let [source, artifact, profile] =
        ["program.ken", "artifact", "profile.json"].map(|name| folder.join(name));
    std::fs::write(&source, text).unwrap();
    std::fs::write(&profile, PROFILE).unwrap();
    std::fs::create_dir(&artifact).unwrap();
    Command::new("sh")
        .args(["-c", r#"ulimit -c 0; ulimit -t "$0"; exec "$@""#])
        .arg(SECONDS.to_string())
        .args([KEN, "native-build"])
        .args([source, artifact, profile])
        .output()
        .unwrap()
}

/// Under the workspace, so the program finds `catalog/packages` above it.
fn folder() -> tempfile::TempDir {
    tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap()
}

/// The program builds and answers `one` for a text of one octet and `six` for one of
/// six, as `ken run` does.
#[track_caller]
fn answers(declarations: &str, answer: &str, [one, six]: [i32; 2]) {
    let folder = folder();
    let built = build(folder.path(), &program(declarations, answer));
    assert!(built.status.success(), "{answer}: {built:?}");
    let executable = String::from_utf8(built.stdout).unwrap();
    for (argument, expected) in [("x", one), ("xxxxxx", six)] {
        let interpreted = Command::new(KEN)
            .arg("run")
            .arg(folder.path().join("program.ken"))
            .args(["--", argument])
            .status()
            .unwrap();
        let native = Command::new(executable.trim())
            .arg(argument)
            .status()
            .unwrap();
        assert_eq!(
            (native.code(), interpreted.code()),
            (Some(expected), Some(expected)),
            "{answer}, {argument}: native, then interpreter"
        );
    }
}

/// Native code has no form for `int_to_int64_raw`, so a program that has to compute
/// this field is refused.
const PAIR: &str = "let p : (_ : Int) × Int64 = (add_int n n, int_to_int64_raw n) in";
const TWICE: &str = "add_int (p.1) (p.1)";

/// The field is a number that native code has no form for, a comparison of `Float`, and
/// an `Int` from a fold that native code refuses.
#[test]
fn a_field_that_nothing_reads_is_not_compiled() {
    let record = "record Both { few : Int, wide : Int64 }";
    let folds = "
data Tree = Leaf Int | Node Int Tree (List Tree)

fn heavy (t : Tree) : Int = match t { Leaf k ↦ k; Node k a others ↦ match others {
  Nil ↦ (0 : Int); Cons _ rest ↦ add_int (heavy a) (add_int k (recursive result for rest)) } }

fn grow (n : Int) (k : Nat) : Tree = match k {
  Zero ↦ Leaf n; Suc m ↦ Node n (grow (add_int n (1 : Int)) m) (Cons Tree (Leaf n) (Nil Tree)) }

fn depth (n : Int) : Nat =
  match leq_int n (3 : Int) { True ↦ Suc Zero; False ↦ Suc (Suc Zero) }";
    let float = "eq_float (match leq_int n (3 : Int) { True ↦ (1.5 : Float); False ↦ (2.5 : Float) }) (1.5 : Float)";
    for (declarations, answer) in [
        ("", format!("{PAIR} {TWICE}")),
        (record, "let r : Both = ({ few = add_int n n, wide = int_to_int64_raw n } : Both) in add_int r.few r.few".into()),
        ("", format!("let p : (_ : Int) × Bool = (add_int n n, {float}) in {TWICE}")),
        (folds, format!("let p : (_ : Int) × Int = (add_int n n, heavy (grow n (depth n))) in {TWICE}")),
    ] {
        answers(declarations, &answer, [4, 24]);
    }
}

/// The pair is handed to a function, made by one, read in each of two arms, and holds a
/// value that a `let` names before.
#[test]
fn an_unread_field_is_not_compiled_wherever_its_pair_goes() {
    let handed = "fn both (p : (_ : Int) × Int64) : Int = add_int (p.1) (p.1)";
    let made = "fn make (n : Int) : (_ : Int) × Int64 = (add_int n n, int_to_int64_raw n)";
    answers(handed, &format!("{PAIR} both p"), [4, 24]);
    answers(made, &format!("let p = make n in {TWICE}"), [4, 24]);
    let arms = "match leq_int n (3 : Int) { True ↦ p.1; False ↦ add_int (p.1) (1 : Int) }";
    answers("", &format!("{PAIR} {arms}"), [2, 13]);
    let named = "let w : Int64 = int_to_int64_raw n in add_int ((n, w).1) ((n, w).1)";
    answers("", named, [2, 12]);
}

/// A proof and a type name the field, and nothing that runs reads it.
#[test]
fn a_field_that_only_a_proof_or_a_type_names_is_not_compiled() {
    let declarations = "
record Both { few : Int, wide : Int64 }

fn few_of (b : Both) : Int = b.few

data Fine : Type where { MkFine : (x : Int) → Equal Int x x → Fine }

fn fine (g : Fine) : Int = match g { MkFine x _ ↦ x }

theorem about (p : Both) : Equal Int (few_of p) (few_of p) = Refl

data Mark (w : Int64) : Type where { MkMark : Int → Mark w }

fn marked (w : Int64) (o : Option (Mark w)) : Int =
  match o { None ↦ (0 : Int); Some m ↦ match m { MkMark x ↦ x } }";
    let both = "let p : Both = ({ few = add_int n n, wide = int_to_int64_raw n } : Both) in";
    let proof =
        "fine (match leq_int n (3 : Int) { True ↦ MkFine p.few (about p); False ↦ MkFine n Refl })";
    let named = "add_int p.few (marked p.wide (match leq_int n (3 : Int) {
        True ↦ Some (Mark p.wide) (MkMark p.wide p.few); False ↦ None (Mark p.wide) }))";
    answers(declarations, &format!("{both} {proof}"), [2, 6]);
    answers(declarations, &format!("{both} {named}"), [4, 12]);
}

/// `many n` counts to the square of 128, and the build cannot shorten that.
const TAGGED: &str = "
fn count (left : Nat) (sum : Int) : Int =
  match left { Zero ↦ sum; Suc less ↦ count less (add_int sum (1 : Int)) }

fn outer (left : Nat) (inner : Nat) (sum : Int) : Int =
  match left { Zero ↦ sum; Suc less ↦ outer less inner (count inner sum) }

fn twice (n : Nat) : Nat = match n { Zero ↦ Zero; Suc less ↦ Suc (Suc (twice less)) }

fn many (n : Int) : Int =
  let k = twice (twice (twice (twice (twice (twice (twice (Suc Zero))))))) in outer k k n

data Tagged (n : Int) : Type where { Tag : Int → Tagged n }

fn tag (k : Int) : Tagged k = Tag k k

fn plain (k : Int) (x : Int) : Tagged k = Tag k x

fn untag (k : Int) (t : Tagged k) : Int = match t { Tag x ↦ x }

data Any : Type where { Of : (k : Int) → Tagged k → Any }

fn get (a : Any) : Int = match a { Of _ t ↦ match t { Tag x ↦ x } }

fn number (a : Any) : Int = match a { Of k _ ↦ k }

fn some (o : Option Any) : Int = match o { None ↦ (0 : Int); Some a ↦ get a }

fn second (p : (k : Int) × Tagged k) : Int = match p.2 { Tag x ↦ x }

fn inside (n : Int) (t : Tagged (many n)) : Int =
  let a : Any = Of (many n) t in mod_int (add_int (get a) (get a)) (200 : Int)

data Held : Type where { MkHeld : (x : Int) → Equal Int x x → Held }

fn held (h : Held) : Int = match h { MkHeld x _ ↦ x }

theorem about (k : Int) : Equal Int k k = Refl";

/// The number is a field that the type of the next one names. The value is read twice.
#[test]
fn a_number_in_the_type_of_a_field_is_not_computed_by_the_build() {
    for answer in [
        "let a : Any = Of (many n) (tag (many n)) in mod_int (add_int (get a) (get a)) (200 : Int)",
        "let a : Any = Of (many n) (tag (many n)) in mod_int (add_int (get a) (number a)) (200 : Int)",
        "let o : Option Any = Some Any (Of (many n) (tag (many n))) in mod_int (add_int (some o) (some o)) (200 : Int)",
        "let p : (k : Int) × Tagged k = (many n, tag (many n)) in mod_int (add_int (second p) (second p)) (200 : Int)",
        "let a : Held = MkHeld (many n) (about (many n)) in mod_int (add_int (held a) (held a)) (200 : Int)",
    ] {
        answers(TAGGED, answer, [170, 180]);
    }
}

/// The number is a parameter of the value's own type, and stands in the type of a
/// parameter of the function that reads it.
#[test]
fn a_number_in_the_type_of_a_value_is_not_computed_by_the_build() {
    let twice = "mod_int (add_int (untag (many n) t) (untag (many n) t)) (200 : Int)";
    let tagged = format!("let t : Tagged (many n) = tag (many n) in {twice}");
    answers(TAGGED, &tagged, [170, 180]);
    answers(TAGGED, "inside n (tag (many n))", [170, 180]);
    let plain = "let a : Any = Of (many n) (plain (many n) n) in add_int (get a) (get a)";
    answers(TAGGED, plain, [2, 12]);
}

/// The same with the square of 256. The build does not even ask about the number as if it
/// were a type: that would compute it a few times, too few to show with 128.
#[test]
fn a_larger_number_in_a_type_costs_the_build_no_more() {
    let half = "twice (Suc Zero)";
    assert_eq!(TAGGED.matches(half).count(), 1);
    let larger = TAGGED.replace(half, &format!("twice ({half})"));
    let named = "let k : Int = many n in let t : Tagged k = tag k in let a : Any = Of k t in mod_int (add_int (get a) (number a)) (200 : Int)";
    answers(&larger, named, [74, 84]);
}

/// A function that is chosen while the program runs, and a loop that runs it.
const CHOSEN: &str = "let f : Int → Int = choose n in sum (map (λx. f x) three)";

/// `body` is what the arm for a text of up to three octets answers, after it has named a
/// number that native code has no form for.
fn choose(body: &str) -> String {
    format!(
        "
fn choose (n : Int) : Int → Int = match leq_int n (3 : Int) {{
  True ↦ (let w : Int64 = int_to_int64_raw n in {body}); False ↦ λx. x }}"
    )
}

/// The arm's function holds the number in a pair of which it reads the other half, or
/// gives it to a function that names it in a proof only. The choice does not keep it.
/// That a choice keeps what is read, computed once, is held by
/// `rt_native_function_built_once`.
#[test]
fn a_choice_between_functions_keeps_nothing_that_goes_unread() {
    let proof = "
theorem same (p : Int64) : Equal Int64 p p = Refl

fn with_proof (p : Int64) (x : Int) (e : Equal Int64 p p) : Int = x

data Fine : Type where { MkFine : (x : Int) → Equal Int x x → Fine }

fn few (x : Int) (w : Int64) : Int = x

theorem about (x : Int) (w : Int64) : Equal Int (few x w) (few x w) = Refl

fn fine (g : Fine) : Int = match g { MkFine x _ ↦ x }

fn stuck (x : Int) (w : Int64) : Fine = match leq_int x (2 : Int) {
  True ↦ MkFine x (about x w); False ↦ MkFine (add_int x (1 : Int)) Refl }";
    let pair = "let p : (_ : Int) × Int64 = (add_int n n, w) in λx. add_int x (p.1)";
    let further = "match leq_int n (1 : Int) { True ↦ λx. add_int x ((n, w).1); False ↦ λx. add_int x (2 : Int) }";
    for (before, body, one) in [
        ("", pair, 12),
        ("", further, 9),
        (proof, "λx. with_proof w (add_int x n) (same w)", 9),
        (proof, "λx. fine (stuck x w)", 7),
    ] {
        answers(&format!("{before}{}", choose(body)), CHOSEN, [one, 6]);
    }
}

/// A record of a function and a value of type `wide`, chosen at run time. The loop reads
/// only the function.
fn choose_record(wide: &str, value: &str) -> String {
    format!(
        "
data Rated = MkRated (Int → Int) {wide}

fn run (r : Rated) (x : Int) : Int = match r {{ MkRated f _ ↦ f x }}

fn choose (n : Int) : Rated = match leq_int n (3 : Int) {{
  True ↦ MkRated (λx. add_int x n) ({value}); False ↦ MkRated (λx. x) ({value}) }}"
    )
}

const CHOSEN_RECORD: &str = "let r : Rated = choose n in sum (map (λx. run r x) three)";

/// The choice still keeps the other field, so the program builds if native code has a
/// form for it: see [`a_number_without_a_native_form_is_refused_where_it_is_kept`].
#[test]
fn a_chosen_record_builds_with_a_field_that_nothing_reads() {
    answers(&choose_record("Int", "add_int n n"), CHOSEN_RECORD, [9, 6]);
}

/// The function reads the number, but the loop drops every answer.
#[test]
fn a_choice_between_functions_that_goes_unread_is_not_compiled() {
    let choose = choose("λx. add_int x (int64_to_int w)");
    let declarations = format!("fn first_of (a : Int) (b : Int) : Int = a\n{choose}");
    let dropped = "let f : Int → Int = choose n in sum (map (λx. first_of x (f x)) three)";
    answers(&declarations, dropped, [6, 6]);
}

/// Native code has no form for `int_to_int64_raw`: a field that is read is refused, and
/// so is a number that the chosen function reads in a case that no call takes, or that
/// stands in a chosen record. The other rows build for the reason they give, not because
/// there is such a form.
///
/// Promise class of this row: transition sentinel. It goes when native code has a form
/// for that primitive.
#[test]
fn a_number_without_a_native_form_is_refused_where_it_is_kept() {
    let untaken = "
fn choose (n : Int) : Bool → Int → Int = match leq_int n (3 : Int) {
  True ↦ (let w : Int64 = int_to_int64_raw n in
    λb. λx. match b { True ↦ add_int x n; False ↦ int64_to_int w });
  False ↦ λb. λx. x }";
    let case = "let f : Bool → Int → Int = choose n in sum (map (λx. f True x) three)";
    let read = format!("{PAIR} add_int (p.1) (add_int (p.1) (int64_to_int (p.2)))");
    let record = choose_record("Int64", "int_to_int64_raw n");
    for (declarations, answer) in [
        ("", read.as_str()),
        (untaken, case),
        (&record, CHOSEN_RECORD),
    ] {
        let folder = folder();
        let built = build(folder.path(), &program(declarations, answer));
        assert_eq!(built.status.code(), Some(1), "{answer}: {built:?}");
        let refusal = String::from_utf8_lossy(&built.stderr);
        assert!(refusal.contains("int_to_int64_raw"), "{answer}: {refusal}");
    }
}
