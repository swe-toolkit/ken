//! A constructor pattern nested in a recursive constructor's field leaves the
//! method short of its IH binders: the nested match's methods bind them. The
//! runtime match census and erasure must both read that shape.

use std::collections::BTreeSet;

use ken_elaborator::compiler_driver::{
    prepare_native_program_sources, CompilerDriverError, CompilerSource, NativeProgramBuildError,
    NativeProgramPreparationV1,
};
use ken_elaborator::erasure::ErasureError;
use ken_elaborator::ElabError;
use ken_runtime::{OrientedSubcontinuationPlanV1, ORIENTED_SUBCONTINUATION_PLAN_V1_HEADER};

/// `main` builds its input from the process arguments, which no normalizer can
/// evaluate, so the matches under test survive to the census.
const PRELUDE: &str = "program capabilities FS FullAccess
import Capability.Console.Text (write)
import Capability.Process.Exit (host_bind, host_console, host_pure)
data Reply = MkReply Int Int
fn replies (words : List Bytes) : List Reply =
  match words {
    Nil ↦ Nil Reply;
    Cons word rest ↦ Cons Reply (MkReply (bytes_length word) (2 : Int)) (replies rest)
  }
data Bag (a : Type) : Type where {
  Empty : Bag a; One : a → Bag a; Join : Bag a → Bag a → Bag a
}
data Tree = Leaf | Node (Option Int) (Bag Tree)
fn grow (items : List Bytes) : Tree =
  match items {
    Nil ↦ Leaf;
    Cons item rest ↦
      Node (Some Int (bytes_length item)) (Join Tree (One Tree (grow rest)) (Empty Tree))
  }
";

fn prepare(body: &str) -> Result<NativeProgramPreparationV1, NativeProgramBuildError> {
    prepare_native_program_sources(
        "nested-pattern-ih",
        vec![
            CompilerSource::new("main.ken", &format!("{PRELUDE}{body}"))
                .with_roots(vec![std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                    .join("../../catalog/packages")]),
        ],
    )
}

/// `main` returns the Int that `answer` computes from the arguments.
fn prepare_value(
    answer: &str,
    body: &str,
) -> Result<NativeProgramPreparationV1, NativeProgramBuildError> {
    prepare(&format!(
        "{body}proc main (input : ProcessInput) (_caps : ProgramCaps FullAccess)
  : HostIO FullAccess ExitCode visits [FS] =
  match input {{
    MkProcessInput arguments _ _ ↦
      host_pure FullAccess ExitCode (ExitCode.Failure (int_to_uint8_raw ({answer})))
  }}
"
    ))
}

/// Constructor and recursive position of every IH the program calls.
fn called_ihs(prepared: &NativeProgramPreparationV1) -> BTreeSet<(String, u64)> {
    let plan = prepared
        .runtime_program()
        .erased_core
        .metadata
        .checked_core
        .metadata
        .values()
        .find(|bytes| bytes.starts_with(ORIENTED_SUBCONTINUATION_PLAN_V1_HEADER))
        .expect("the prepared program carries an oriented plan");
    let plan = OrientedSubcontinuationPlanV1::decode(plan).expect("the oriented plan decodes");
    plan.computational_ih_calls
        .iter()
        .map(|call| {
            let slot = plan
                .computational_ih_slots
                .iter()
                .find(|slot| slot.slot_template_id == call.slot_template_id)
                .expect("each call names a collected slot");
            let constructor = slot
                .constructor
                .rsplit("::")
                .next()
                .expect("a constructor name");
            (constructor.to_owned(), slot.recursive_position)
        })
        .collect()
}

/// Source: LANG-DATAGRAM-RUNTIME-MATCH-CENSUS-CONS-BINDER AC-1, the pin: a
/// nested-pattern `Cons` method (the AC-0 shape) that reddens at the census arm
/// when the repair is reverted. Spec 34 §3.1: a nested pattern compiles to a
/// nested eliminator under the method's first fields. Promise class: durable
/// invariant. MEASURED: a recursive function that splits its list's head in the
/// `Cons` pattern prepares, and calls no IH. CLAIMED: the census and erasure
/// accept the short method. THE GAP: this row does not run the program;
/// ken-cli's nested-subpattern rows do.
#[test]
fn unread_ih_behind_a_nested_head_pattern_prepares() {
    let prepared = prepare_value(
        "weigh (replies arguments)",
        "fn weigh (items : List Reply) : Int =
  match items {
    Nil ↦ (1 : Int);
    Cons (MkReply a b) rest ↦ add_int a (add_int b (weigh rest))
  }
",
    )
    .unwrap_or_else(|error| panic!("a nested head pattern is lawful: {error:?}"));
    assert_eq!(called_ihs(&prepared), BTreeSet::new());
}

/// `choose` binds `pick`'s answer inside an arm, and `main` binds `choose`'s.
fn prepare_bind_over(pick: &str) -> Result<NativeProgramPreparationV1, NativeProgramBuildError> {
    prepare(&format!(
        "proc put (text : Bytes) (code : Int) : HostIO FullAccess Int visits [Console] =
  host_bind FullAccess (Result IOError Unit) Int
    (host_console FullAccess (Result IOError Unit) (write ConsoleStream.Stdout text))
    (λ_. host_pure FullAccess Int code)
proc send (items : List Bytes) (code : Int) : HostIO FullAccess Int visits [Console] =
  match items {{
    Nil ↦ host_pure FullAccess Int code;
    Cons text rest ↦
      host_bind FullAccess Int Int (put text code) (λnext. send rest next)
  }}
proc pick (words : List Bytes) : HostIO FullAccess Int visits [Console] =
  match words {{ Nil ↦ host_pure FullAccess Int (40 : Int); {pick} }}
proc choose (words : List Bytes) : HostIO FullAccess Int visits [Console] =
  match words {{
    Nil ↦ host_pure FullAccess Int (9 : Int);
    Cons _ rest ↦
      host_bind FullAccess Int Int (pick rest) (λcode. host_pure FullAccess Int (add_int code (1 : Int)))
  }}
proc main (input : ProcessInput) (_caps : ProgramCaps FullAccess)
  : HostIO FullAccess ExitCode visits [FS, Console] =
  match input {{
    MkProcessInput arguments _ _ ↦
      host_bind FullAccess Int ExitCode (choose arguments)
        (λcode. host_pure FullAccess ExitCode (ExitCode.Failure (int_to_uint8_raw code)))
  }}
"
    ))
}

/// Source: LANG-DATAGRAM-RUNTIME-MATCH-CENSUS-CONS-BINDER AC-1 (gets past the
/// census) and Architect ruling `evt_1k3jsx3kxh7xs`: `branch_body` returns
/// `None` only where the old peel failed, so a nested arm is read as not
/// direct. Spec 34 §3.1 for the nested arm. Promise class: durable invariant.
/// MEASURED: a bind over a HostIO match with a nested pattern prepares, inside
/// the arm of another bound computation; only that position asks the
/// direct-style classifier about the match's arms. CLAIMED: the classifier
/// reads a nested arm as not direct instead of failing on its arity. THE GAP:
/// the row stops at preparation.
#[test]
fn bind_over_a_nested_pattern_match_prepares() {
    prepare_bind_over(
        "Cons first (Cons second _) ↦ put second (bytes_length first);
         Cons _ Nil ↦ host_pure FullAccess Int (30 : Int)",
    )
    .unwrap_or_else(|error| panic!("the nested arm is only not direct: {error:?}"));
}

/// Source: Architect ruling `evt_1k3jsx3kxh7xs` (`branch_body` reads a nested
/// arm as not direct) and spec 47 §4: a case with no lowering is refused
/// loudly, never lowered arbitrarily. Promise class: transition sentinel.
/// Retire it when a work package extends the direct-style route to nested arms;
/// this row then becomes that package's positive row. MEASURED: a performing
/// call in a nested arm is refused by name, where the same call in a flat arm
/// prepares. CLAIMED: an arm read as not direct fails closed. THE GAP: one
/// performing member.
#[test]
fn performing_call_in_a_nested_arm_under_a_bind_is_refused_by_name() {
    prepare_bind_over("Cons _ rest ↦ send rest (20 : Int)")
        .unwrap_or_else(|error| panic!("a flat performing arm is direct: {error:?}"));
    match prepare_bind_over(
        "Cons _ (Cons _ rest) ↦ send rest (20 : Int);
         Cons _ Nil ↦ host_pure FullAccess Int (30 : Int)",
    ) {
        Err(NativeProgramBuildError::Erasure(ErasureError::ExpressionLowering {
            lane: "host_computation_as_data",
            ..
        })) => {}
        Err(other) => panic!("expected the refusal by name, got {other:?}"),
        Ok(_) => panic!("a performing call under a nested arm has no direct lowering"),
    }
}

/// Folds `grow`'s tree into a list, and exits by whether that list is empty.
fn fold_bag(arms: &str) -> Result<NativeProgramPreparationV1, NativeProgramBuildError> {
    prepare(&format!(
        "fn fold (tree : Tree) : List Int =
  match tree {{
    Leaf ↦ Nil Int;
    Node _ bag ↦ match bag {{ {arms} }}
  }}
fn classify (codes : List Int) : ExitCode =
  match codes {{ Nil ↦ ExitCode.Failure 41; Cons _ _ ↦ ExitCode.Failure 12 }}
proc main (input : ProcessInput) (_caps : ProgramCaps FullAccess)
  : HostIO FullAccess ExitCode visits [FS] =
  match input {{
    MkProcessInput arguments _ _ ↦
      host_pure FullAccess ExitCode (classify (fold (grow arguments)))
  }}
"
    ))
}

/// Source: LANG-DATAGRAM-RUNTIME-MATCH-CENSUS-CONS-BINDER AC-1, the pin's
/// second row: an IH the method actually reads still classifies as used.
/// Promise class: durable invariant. MEASURED: a fold that reads an IH in a
/// full-arity method prepares and calls that IH. CLAIMED: accepting short
/// methods did not stop a full one from counting as computational. THE GAP: one
/// carrier stands for all.
#[test]
fn ih_read_with_flat_patterns_is_still_used() {
    let prepared = fold_bag(
        "Empty ↦ Nil Int; One child ↦ fold child;
         Join left _ ↦ Cons Int (1 : Int) (recursive result for left)",
    )
    .unwrap_or_else(|error| panic!("a flat IH read is supported: {error:?}"));
    assert_eq!(
        called_ihs(&prepared),
        BTreeSet::from([("Join".to_owned(), 0), ("One".to_owned(), 0)])
    );
}

/// Source: Architect ruling `evt_1k3jsx3kxh7xs`, answer 2: an IH read through a
/// nested pattern is refused by name in `nested_pattern_ih_use`. Spec 34 §3.1.1
/// sets when `recursive result for` is valid. Promise class: transition
/// sentinel. Retire it when the surface admits this read; the row must then
/// assert `nested_pattern_ih_use` until erasure supports the read. MEASURED: a
/// match with a nested pattern cannot name an IH at all. CLAIMED: source cannot
/// reach the native refusal `nested_pattern_ih_use`, which erasure's unit rows
/// therefore cover. THE GAP: one spelling.
#[test]
fn surface_refuses_an_ih_read_beside_a_nested_pattern() {
    let refused = fold_bag(
        "Empty ↦ Nil Int; One child ↦ fold child;
         Join left (One _) ↦ recursive result for left; Join _ _ ↦ Nil Int",
    );
    assert!(
        matches!(
            refused,
            Err(NativeProgramBuildError::Driver(
                CompilerDriverError::Elaboration(ElabError::StructuralResultOutOfScope { .. })
            ))
        ),
        "expected the surface refusal, got {:?}",
        refused.err()
    );
}

/// Source: Architect ruling `evt_1k3jsx3kxh7xs`, answer 3: a lifted IH in a
/// short method is refused by the same rule. Spec 47 §4 (loud refusal). Promise
/// class: transition sentinel. Retire it when native erasure realizes a lifted
/// IH under a short method, which retires the `nested_lifted_ih_use` refusal.
/// MEASURED: `Node` has a lifted IH for its `Bag`, and a method that splits its
/// other field is refused although that IH is unread. CLAIMED: no source
/// carries a lifted IH into the short-method walk. THE GAP: the walk's own
/// refusal of a lifted IH is a unit row.
#[test]
fn lifted_ih_constructor_with_a_nested_pattern_is_refused_by_name() {
    let refused = prepare_value(
        "code (grow arguments)",
        "fn code (tree : Tree) : Int =
  match tree {
    Leaf ↦ (3 : Int);
    Node (Some found) _ ↦ found;
    Node None _ ↦ (4 : Int)
  }
",
    );
    match refused {
        Err(NativeProgramBuildError::Driver(CompilerDriverError::MissingClosureMetadata {
            section: "nested_lifted_ih_use",
            ..
        })) => {}
        Err(other) => panic!("expected the lifted-IH refusal, got {other:?}"),
        Ok(_) => panic!("a lifted IH must not reach native erasure"),
    }
}
