//! The computational IH collector walks a raw body beside its checked view.
//! The view drops every Σ node the Ω erasure plan collapses, so the collector
//! must drop the same nodes before it compares the two sides.

use std::collections::BTreeSet;

use ken_elaborator::compiler_driver::{
    prepare_native_program_sources, CompilerDriverError, CompilerSource, NativeProgramBuildError,
    NativeProgramPreparationV1,
};
use ken_runtime::{
    CheckedComputationalIHCallTemplateV1, CheckedComputationalIHSlotTemplateV1,
    OrientedSubcontinuationPlanV1, ORIENTED_SUBCONTINUATION_PLAN_V1_HEADER,
};

/// `Char` is a range-refined `Int`, so its value is a Σ pair whose proof half
/// erases. `grow` builds the tree from the process arguments, which no
/// normalizer can evaluate, so the recursive body survives to IH collection.
const PRELUDE: &str = "program capabilities FS FullAccess
import Capability.Process.Exit (host_pure)
import Core.Classes.LawfulClasses (charToInt, intToChar)
fn char_or_zero (code : Int) : Char =
  match intToChar code { Some ch ↦ ch; None ↦ '0' }
data Bag (a : Type) : Type where {
  Empty : Bag a; One : a → Bag a; Join : Bag a → Bag a → Bag a
}
data Tree = Leaf | Node Int (Bag Tree)
fn grow (items : List Bytes) : Tree =
  match items {
    Nil ↦ Leaf;
    Cons item rest ↦
      Node (bytes_length item) (Join Tree (One Tree (grow rest)) (Empty Tree))
  }
";

const MAIN: &str = "proc main (input : ProcessInput) (_caps : ProgramCaps FullAccess)
  : HostIO FullAccess ExitCode visits [FS] =
  match input {
    MkProcessInput arguments _ _ ↦
      host_pure FullAccess ExitCode (classify (fold (grow arguments)))
  }
";

fn prepare(body: &str) -> Result<NativeProgramPreparationV1, NativeProgramBuildError> {
    prepare_native_program_sources(
        "ih-collapsed-sigma",
        vec![
            CompilerSource::new("main.ken", &format!("{PRELUDE}{body}{MAIN}"))
                .with_roots(vec![std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                    .join("../../catalog/packages")]),
        ],
    )
}

fn oriented_plan(prepared: &NativeProgramPreparationV1) -> OrientedSubcontinuationPlanV1 {
    let mut plans = prepared
        .runtime_program()
        .erased_core
        .metadata
        .checked_core
        .metadata
        .values()
        .filter(|bytes| bytes.starts_with(ORIENTED_SUBCONTINUATION_PLAN_V1_HEADER));
    let plan = plans
        .next()
        .expect("the prepared program carries one oriented plan");
    assert!(plans.next().is_none(), "more than one oriented plan");
    OrientedSubcontinuationPlanV1::decode(plan).expect("the oriented plan decodes")
}

/// The constructor and position of every slot that a call names. `fold` is inlined, so its
/// seeds belong to `main`. Every recursive field has a slot, but only the results that
/// `fold` reads have a call.
fn called(plan: &OrientedSubcontinuationPlanV1) -> BTreeSet<(&str, u64)> {
    plan.computational_ih_calls
        .iter()
        .map(|call| {
            let slot = slot_of(plan, call);
            let constructor = slot
                .constructor
                .rsplit("::")
                .next()
                .expect("a constructor name");
            (constructor, slot.recursive_position)
        })
        .collect()
}

fn slot_of<'a>(
    plan: &'a OrientedSubcontinuationPlanV1,
    call: &CheckedComputationalIHCallTemplateV1,
) -> &'a CheckedComputationalIHSlotTemplateV1 {
    plan.computational_ih_slots
        .iter()
        .find(|slot| slot.slot_template_id == call.slot_template_id)
        .expect("each call names a collected slot")
}

/// Promise class: durable invariant. MEASURED: a recursive body holding the
/// refined `Char` value `(add_int code 48, proof)` prepares and keeps its IH
/// slot and call seeds. CLAIMED: the collector reads a collapsed pair as the
/// view does. THE GAP: this row does not execute the program.
#[test]
fn collapsed_char_over_a_primitive_application_keeps_its_ih_seeds() {
    let prepared = prepare(
        "fn fold (tree : Tree) : List Char =
  match tree {
    Leaf ↦ Nil Char;
    Node code bag ↦
      match bag {
        Empty ↦ Nil Char;
        One child ↦ fold child;
        Join left _right ↦
          Cons Char (char_or_zero (add_int code (48 : Int)))
            (recursive result for left)
      }
  }
fn classify (chars : List Char) : ExitCode =
  match chars { Nil ↦ ExitCode.Failure 41; Cons _ _ ↦ ExitCode.Failure 12 }
",
    )
    .unwrap_or_else(|error| panic!("the collapsed pair must align with its view: {error:?}"));
    let plan = oriented_plan(&prepared);
    assert_eq!(called(&plan), BTreeSet::from([("Join", 0), ("One", 0)]));
}

/// The fold that keeps its result for `left` in a pair with a proof. `pick` recurses over
/// `right`, so the pair is an argument of the program and no normalizer takes it apart.
const PUT_IN_A_PAIR: &str = "fn pick (bag : Bag Tree) (number : (x : Int) × Equal Int x x) : Int =
  match bag {
    Empty ↦ number.1;
    One _ ↦ number.1;
    Join left _ ↦ add_int (5 : Int) (pick left number)
  }
fn fold (tree : Tree) : Int =
  match tree {
    Leaf ↦ (0 : Int);
    Node code bag ↦
      match bag {
        Empty ↦ code;
        One child ↦ fold child;
        Join left right ↦ pick right (recursive result for left, Refl)
      }
  }
fn classify (number : Int) : ExitCode = ExitCode.Failure (int_to_uint8_raw number)
";

/// The fold that reads a character's code out of its result for `left`. `charToInt` is a
/// collapsed first projection, so the view shows a bare IH variable.
const READ_OUT: &str = "fn fold (tree : Tree) : Char =
  match tree {
    Leaf ↦ '0';
    Node code bag ↦
      match bag {
        Empty ↦ '0';
        One child ↦ fold child;
        Join left _right ↦
          char_or_zero (add_int (charToInt (recursive result for left)) code)
      }
  }
fn classify (char : Char) : ExitCode =
  match leq_int (charToInt char) (48 : Int) {
    True ↦ ExitCode.Failure 41; False ↦ ExitCode.Failure 12
  }
";

/// Promise class: durable invariant. MEASURED: a call whose result is read through a
/// collapsed projection, or put into a collapsed pair, states the same type as its slot.
/// CLAIMED: a call seed states the type of the recursive result, not of the term around it.
/// THE GAP: the octets agree because neither answer type names a variable; the two are
/// written under different binders.
#[test]
fn a_call_states_the_type_of_its_slot() {
    for body in [READ_OUT, PUT_IN_A_PAIR] {
        let prepared = prepare(body).unwrap_or_else(|error| panic!("{body}{error:?}"));
        let plan = oriented_plan(&prepared);
        assert_eq!(
            called(&plan),
            BTreeSet::from([("Join", 0), ("One", 0)]),
            "{body}"
        );
        for call in &plan.computational_ih_calls {
            let slot = slot_of(&plan, call);
            assert_eq!(call.result_interface, slot.ih_interface, "{body}");
        }
    }
}

/// Promise class: transition sentinel, retired when native code can keep a function in an
/// answer. The answer is a function with a proof, and the program calls the function, so a
/// collapsed projection stands in the head of the application. Collection refuses it by
/// name.
#[test]
fn a_function_called_out_of_a_collapsed_answer_is_refused_by_name() {
    let refused = prepare(
        "fn keep (f : Int → Int) : (g : Int → Int) × ((z : Int) → Equal Int z z) = (f, λz. Refl)
fn fold (tree : Tree) : (g : Int → Int) × ((z : Int) → Equal Int z z) =
  match tree {
    Leaf ↦ keep (λn. n);
    Node code bag ↦
      match bag {
        Empty ↦ keep (λn. n);
        One child ↦ fold child;
        Join left _right ↦
          let v : Int = (recursive result for left).1 code in keep (λn. add_int n v)
      }
  }
fn classify (answer : (g : Int → Int) × ((z : Int) → Equal Int z z)) : ExitCode =
  ExitCode.Failure (int_to_uint8_raw (answer.1 (2 : Int)))
",
    );
    match refused {
        Err(NativeProgramBuildError::Driver(CompilerDriverError::MissingClosureMetadata {
            section: "checked computational IH call under a collapsed sigma",
            ..
        })) => {}
        Err(other) => panic!("expected the collapsed-sigma IH refusal, got {other:?}"),
        Ok(prepared) => panic!(
            "a function under a collapsed sigma must not lose its call seed silently: {:?}",
            oriented_plan(&prepared)
        ),
    }
}
