//! KERNEL-RECURSIVE-OCCURRENCE-AT-ITS-OWN-PARAMETERS, through the command: a data type
//! holds itself at its own parameters only (`spec/10-kernel/14-inductive.md` §1, §3).
//! The forms and the kernel's own answer are in
//! `ken-kernel/tests/recursive_occurrence_at_own_parameters.rs`.
//!
//! **Promise class:** durable invariants.
//!
//! **MEASURED:** whether `ken check` accepts a program and with which code it refuses
//! one, and the status with which `ken run` ends. **CLAIMED:** the four programs that
//! proved a false equation, or stopped the interpreter, are refused where they declare
//! their data type. **GAP:** nothing is said about another way to a false proof.

use std::process::{Command, Output};

/// `ken COMMAND` over a program with this text.
fn ken(command: &str, text: &str) -> Output {
    let directory = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    let program = directory.path().join("program.ken");
    std::fs::write(&program, text).unwrap();
    Command::new(env!("CARGO_BIN_EXE_ken"))
        .arg(command)
        .arg(program)
        .output()
        .unwrap()
}

#[track_caller]
fn refused_at_its_declaration(text: &str) {
    let checked = ken("check", text);
    let message = String::from_utf8_lossy(&checked.stderr);
    assert_eq!(checked.status.code(), Some(1), "{message}");
    assert!(message.contains("K0009"), "{message}");
}

/// `held` is the first parameter of the `Bag` that `Join` holds.
fn bag(held: &str, goal: &str) -> String {
    format!(
        "data Bag (b : Bool) (a : Type) : Type where {{
  End : Equal Bool b True → Bag b a;
  One : Equal Bool b True → a → Bag b a;
  Join : Bag {held} a → Bag b a }}
data Tree = Node (Bag False Tree)
theorem wrong (t : Tree) : {goal} =
  match t {{ Node bag ↦ match bag {{
    End p ↦ p; One p _ ↦ p; Join inner ↦ induction hypothesis for inner }} }}
"
    )
}

const NOTHING: &str = "= wrong (Node (Join False Tree (End True Tree Proved)))\n";

#[test]
fn a_proof_of_bottom() {
    let proof = format!("theorem nothing : Bottom {NOTHING}");
    refused_at_its_declaration(&(bag("True", "Bottom") + &proof));
    // At its own parameter the same induction is a proof, and nothing starts it.
    let own = bag("b", "Bottom");
    assert!(ken("check", &own).status.success());
    assert_eq!(ken("check", &(own + &proof)).status.code(), Some(1));
}

#[test]
fn a_proof_that_false_is_true() {
    let goal = "Equal Bool False True";
    let proof = format!("theorem false_is_true : {goal} {NOTHING}");
    refused_at_its_declaration(&(bag("True", goal) + &proof));
    assert!(ken("check", &bag("b", goal)).status.success());
}

/// With the equation a number becomes `Bytes`.
#[test]
fn a_number_as_bytes() {
    let goal = "Equal Bool False True";
    let text = format!(
        "{}theorem false_is_true : {goal} {NOTHING}
fn Pick (b : Bool) : Type = match b {{ True ↦ Bytes; False ↦ Int }}
fn number (n : Int) : Pick False = n
fn as_bytes (n : Int) : Bytes = J (λz _. Pick z) (number n) false_is_true\n",
        bag("True", goal)
    );
    refused_at_its_declaration(&text);
}

/// A match on `Up n`, which holds an `Up (Suc n)`, stopped the interpreter. With the
/// number as an index the program runs.
#[test]
fn a_match_on_a_family_that_grows() {
    let program = |data: &str| {
        format!(
            "program capabilities FS FullAccess
import Capability.Process.Exit (host_pure)
{data}
fn first (t : Up Zero) : Int = match t {{ Stop NUMBER x ↦ x; More NUMBER x _ ↦ x }}
const answer : Int = first (More Zero 7 (Stop (Suc Zero) 5))
proc main (_i : ProcessInput) (_c : ProgramCaps FullAccess) : HostIO FullAccess ExitCode visits [FS] =
  host_pure FullAccess ExitCode (ExitCode.Failure (int_to_uint8_raw answer))
"
        )
    };
    let parameter = "data Up (n : Nat) : Type where {
  Stop : Int → Up n; More : Int → Up (Suc n) → Up n }";
    let index = "data Up : Nat → Type where {
  Stop : (n : Nat) → Int → Up n; More : (n : Nat) → Int → Up (Suc n) → Up n }";
    refused_at_its_declaration(&program(parameter).replace("NUMBER ", ""));
    let ran = ken("run", &program(index).replace("NUMBER", "_"));
    assert_eq!(ran.status.code(), Some(7), "{ran:?}");
}
