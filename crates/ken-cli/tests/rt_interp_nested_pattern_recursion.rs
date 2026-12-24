//! RT-INTERP-NESTED-PATTERN-RECURSION-DOUBLES AC-1: under `ken run`, a nested
//! pattern costs what the flat one costs, and a program is not stopped by work
//! it never asks for.
//!
//! Interpreter only. Native still runs some of this work when it can see the
//! list's constructor; its own package corrects that.

use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

// Locally every run here took about 2 s, checking included. The limit leaves
// room for a shared CI runner and stops the exponential form.
const LIMIT: Duration = Duration::from_secs(60);

const COMMON: &str = "program capabilities FS APartial

import Capability.Process.Exit (host_pure)

data Entry = MkEntry Int Int

data Boxed = MkBoxed Entry Int

data Item = MkItem Bool Int

data Tree = Leaf | Node Entry Tree Tree

record Rec { key : Int, val : Int }

fn repeat_entry (n : Nat) (key : Int) (value : Int) : List Entry =
  match n { Zero ↦ Nil Entry; Suc m ↦ Cons Entry (MkEntry key value) (repeat_entry m key value) }
";

/// Whether the program `COMMON` + `declarations` exits 0 when `condition`
/// holds. `condition` may use `first`, the length of the first argument.
struct Program {
    _directory: tempfile::TempDir,
    source: PathBuf,
}

impl Program {
    fn new(declarations: &str, condition: &str) -> Self {
        // Inside the checkout, so the program resolves the catalog.
        let directory = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
        let source = directory.path().join("program.ken");
        let text = format!(
            "{COMMON}
{declarations}

fn holds (first : Int) : Bool = {condition}

proc main (input : ProcessInput) (_caps : ProgramCaps APartial) : HostIO APartial ExitCode visits [FS] =
  match input {{
    MkProcessInput arguments _ _ ↦
      match arguments {{
        Nil ↦ host_pure APartial ExitCode (ExitCode.Failure 3);
        Cons argument _ ↦
          match holds (bytes_length argument) {{
            True ↦ host_pure APartial ExitCode ExitCode.Success;
            False ↦ host_pure APartial ExitCode (ExitCode.Failure 5)
          }}
      }}
  }}
"
        );
        std::fs::write(&source, text).unwrap();
        Self {
            _directory: directory,
            source,
        }
    }

    /// The exit code, standard error and time of `ken run` with the argument
    /// `x`. No exit code within [`LIMIT`] is `None`.
    fn run(&self) -> (Option<i32>, String, Duration) {
        let errors = self.source.with_extension("stderr");
        let started = Instant::now();
        let mut child = Command::new(env!("CARGO_BIN_EXE_ken"))
            .arg("run")
            .arg(&self.source)
            .args(["--", "x"])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(std::fs::File::create(&errors).unwrap())
            .spawn()
            .unwrap();
        let code = loop {
            if let Some(status) = child.try_wait().unwrap() {
                break status.code();
            }
            if started.elapsed() > LIMIT {
                child.kill().unwrap();
                child.wait().unwrap();
                break None;
            }
            std::thread::sleep(Duration::from_millis(5));
        };
        let taken = started.elapsed();
        (code, std::fs::read_to_string(&errors).unwrap(), taken)
    }
}

/// Durable invariant. MEASURED: `ken run` on 200 elements, whole process, best
/// of up to three pairs. CLAIMED: the nested form finishes, within twice the
/// flat form's time. GAP: start-up and checking dominate both times; the step
/// counts in `ken-interp` show that each element costs the same.
#[test]
fn a_nested_pattern_over_200_elements_costs_what_the_flat_one_costs() {
    let find = |arm: &str| {
        format!("fn find (want : Int) (xs : List Entry) : Int =\n  match xs {{ Nil ↦ 0; {arm} }}")
    };
    let rest = "match eq_int key want { True ↦ value; False ↦ find want rest }";
    let elements = (0..200).fold("Zero".to_owned(), |n, _| format!("(Suc {n})"));
    let condition = format!("eq_int (find 9 (repeat_entry {elements} first 2)) 0");
    let nested = Program::new(
        &find(&format!("Cons (MkEntry key value) rest ↦ {rest}")),
        &condition,
    );
    let flat = Program::new(
        &find(&format!(
            "Cons p rest ↦ match p {{ MkEntry key value ↦ {rest} }}"
        )),
        &condition,
    );
    let mut pairs = Vec::new();
    for _ in 0..3 {
        let (code, errors, flat_time) = flat.run();
        assert_eq!(code, Some(0), "flat: {errors}");
        let (code, errors, nested_time) = nested.run();
        assert_eq!(code, Some(0), "nested, after {nested_time:?}: {errors}");
        pairs.push((flat_time, nested_time));
        if nested_time <= flat_time * 2 {
            return;
        }
    }
    panic!("nested took more than twice the flat time: (flat, nested) = {pairs:?}");
}

/// The arm for a found entry answers; the arm for any other divides by its
/// value. Every list below starts with a found entry and holds a zero later.
const ANSWER: &str = "match eq_int k 1 { True ↦ 7; False ↦ div_int 10 v }";

fn pick(ty: &str, arms: &str) -> String {
    format!(
        "fn pick (xs : {ty}) : Int =\n  match xs {{ {} }}",
        arms.replace("ANSWER", ANSWER)
    )
}

/// Durable invariant. MEASURED: exit 0 from programs whose first element
/// answers and whose second would divide by zero. CLAIMED: `ken run` does not
/// evaluate a recursive result that the program never asks for. GAP: one zero
/// divisor per program is the only fault used.
fn assert_answers(rows: &[(&str, String, &str)]) {
    for (name, declarations, condition) in rows {
        let (code, errors, taken) = Program::new(declarations, condition).run();
        assert_eq!(code, Some(0), "{name}, after {taken:?}: {errors}");
    }
}

#[test]
fn a_list_known_in_any_degree_is_read_only_as_far_as_the_answer() {
    let nested = || pick("List Entry", "Nil ↦ 0; Cons (MkEntry k v) rest ↦ ANSWER");
    assert_answers(&[
        ("literal", nested(), "eq_int (pick (Cons Entry (MkEntry 1 5) (Cons Entry (MkEntry 2 0) (Nil Entry)))) 7"),
        ("values from an argument", nested(), "eq_int (pick (Cons Entry (MkEntry first 5) (repeat_entry (Suc Zero) 2 (sub_int first 1)))) 7"),
        ("literal head", nested(), "eq_int (pick (Cons Entry (MkEntry 1 5) (repeat_entry (Suc (Suc Zero)) 2 0))) 7"),
        ("built by recursion", format!("{}\n\nfn count_up (n : Nat) (key : Int) : List Entry =\n  match n {{ Zero ↦ Nil Entry; Suc m ↦ Cons Entry (MkEntry key 0) (count_up m (add_int key 1)) }}", nested()), "eq_int (pick (count_up (Suc (Suc (Suc Zero))) 1)) 7"),
    ]);
}

#[test]
fn no_nested_constructor_pattern_evaluates_an_unread_result() {
    let top = || pick("Tree", "Leaf ↦ 0; Node (MkEntry k v) left right ↦ ANSWER");
    assert_answers(&[
        ("left child", top(), "eq_int (pick (Node (MkEntry 1 5) (Node (MkEntry 2 0) Leaf Leaf) (Node (MkEntry 1 1) Leaf Leaf))) 7"),
        ("right child", top(), "eq_int (pick (Node (MkEntry 1 5) (Node (MkEntry 1 1) Leaf Leaf) (Node (MkEntry 2 0) Leaf Leaf))) 7"),
        ("two elements", pick("List Int", "Nil ↦ 0; Cons k Nil ↦ k; Cons k (Cons v rest) ↦ ANSWER"), "eq_int (pick (Cons Int 1 (Cons Int 5 (Cons Int 0 (Nil Int))))) 7"),
        ("two constructors deep", pick("List Boxed", "Nil ↦ 0; Cons (MkBoxed (MkEntry k v) extra) rest ↦ ANSWER"), "eq_int (pick (Cons Boxed (MkBoxed (MkEntry 1 5) 3) (Cons Boxed (MkBoxed (MkEntry 2 0) 3) (Nil Boxed)))) 7"),
        ("wildcard and fall-through", pick("List (Option Int)", "Nil ↦ 0; Cons (Some v) _ ↦ 7; Cons None rest ↦ match rest { Nil ↦ div_int 10 0; Cons _ _ ↦ 7 }"), "eq_int (pick (Cons (Option Int) (Some Int 5) (Cons (Option Int) (None Int) (Nil (Option Int))))) 7"),
    ]);
}

#[test]
fn no_other_nested_pattern_evaluates_an_unread_result() {
    assert_answers(&[
        ("Bool", pick("List Item", "Nil ↦ 0; Cons (MkItem True v) rest ↦ 7; Cons (MkItem False v) rest ↦ div_int 10 v"), "eq_int (pick (Cons Item (MkItem True 5) (Cons Item (MkItem False 0) (Nil Item)))) 7"),
        ("literal", pick("List Int", "Nil ↦ 0; Cons 1 rest ↦ 7; Cons v rest ↦ div_int 10 v"), "eq_int (pick (Cons Int 1 (Cons Int 0 (Nil Int)))) 7"),
        ("alias", pick("List Entry", "Nil ↦ 0; Cons ((MkEntry k v) as e) rest ↦ ANSWER"), "eq_int (pick (Cons Entry (MkEntry 1 5) (Cons Entry (MkEntry 2 0) (Nil Entry)))) 7"),
        ("tuple", pick("List ((l : Int) × Int)", "Nil ↦ 0; Cons (k, v) rest ↦ ANSWER"), "eq_int (pick (Cons ((l : Int) × Int) (1, 5) (Cons ((l : Int) × Int) (2, 0) (Nil ((l : Int) × Int))))) 7"),
        ("constructor in a tuple", pick("List ((l : Entry) × Int)", "Nil ↦ 0; Cons (MkEntry k v, extra) rest ↦ ANSWER"), "eq_int (pick (Cons ((l : Entry) × Int) (MkEntry 1 5, 3) (Cons ((l : Entry) × Int) (MkEntry 2 0, 3) (Nil ((l : Entry) × Int))))) 7"),
        ("record", pick("List Rec", "Nil ↦ 0; Cons { key = k, val = v } rest ↦ ANSWER"), "eq_int (pick (Cons Rec (1, 5) (Cons Rec (2, 0) (Nil Rec)))) 7"),
    ]);
}

/// The control for the rows above: the same division, asked for, stops the
/// program. So exit 0 there means that the division did not run.
#[test]
fn a_division_the_program_asks_for_still_stops_it() {
    let (code, errors, _) = Program::new(
        &pick("List Entry", "Nil ↦ 0; Cons (MkEntry k v) rest ↦ ANSWER"),
        "eq_int (pick (Cons Entry (MkEntry 2 0) (Nil Entry))) 7",
    )
    .run();
    assert!(
        code != Some(0) && errors.contains("zero divisor"),
        "{code:?}: {errors}"
    );
}
