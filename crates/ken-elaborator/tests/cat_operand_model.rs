//! CAT-SYSTEM-IO-OPERAND-SOURCE: the law on where an input is cut, and the laws of
//! `Capability.System.Operand` against the host model, as a program uses them.

#[path = "support/catalog_or.rs"]
mod catalog_or;

use std::collections::BTreeSet;

use ken_elaborator::{ElabEnv, ElabError};
use ken_kernel::KernelError;

const SQUEEZE: &str = include_str!("fixtures/operand_model/squeeze.ken");
const CUT_SHORT: &str = include_str!("fixtures/operand_model/cut_short.ken");

/// Where the program of `squeeze.ken` ends and its proof begins.
const PROOF: &str = "-- What can be seen at the end";

fn check(source: &str) -> Result<ElabEnv, ElabError> {
    let mut env = ElabEnv::new().expect("prelude");
    env.elaborate_isolated_file_strict_v1(&[catalog_or::catalog_root()], source)?;
    Ok(env)
}

fn changed(source: &str, from: &str, to: &str) -> String {
    assert_eq!(
        source.matches(from).count(),
        1,
        "the change finds its place: {from}"
    );
    source.replace(from, to)
}

fn is_mismatch(error: &ElabError) -> bool {
    matches!(
        error,
        ElabError::TypeMismatch { .. }
            | ElabError::KernelRejected {
                error: KernelError::TypeMismatch { .. },
                ..
            }
    )
}

/// AC-2. Promise class: durable invariant.
///
/// MEASURED: a program reads a file with `feedOperand` and writes what a pass gives. In every
/// world of the host model that refuses nothing it writes that pass over the whole file,
/// however many octets each read and each write takes, ends with success and leaves no handle
/// open. One fact shows a world in which the file comes in two pieces. CLAIMED: the laws on
/// the cut, on the pieces and on the opening join to a theorem about a whole program, with
/// public names only. THE GAP: reads that fail and releases that fail are in the laws, and
/// not in this theorem. Standard input has its own law and no program here.
#[test]
fn a_program_is_proved_over_the_whole_file() {
    check(SQUEEZE).unwrap_or_else(|error| panic!("{error:?}"));
}

/// AC-2 and the mutation of the frame. Promise class: durable invariant.
///
/// MEASURED: one fault each in the program, with the proof unchanged, and all are refused.
/// CLAIMED: the theorem speaks about the program. THE GAP: that no other proof exists for a
/// program with a fault follows from the theorem, not from these refusals.
#[test]
fn a_program_with_a_fault_is_not_proved() {
    let (program, proof) = SQUEEZE.split_at(SQUEEZE.find(PROOF).expect("the proof"));
    let next = "Ok _ ↦ Again Last Unit next;";
    for (case, from, to) in [
        (
            "the state is lost at a cut",
            next,
            "Ok _ ↦ Again Last Unit (None UInt8);",
        ),
        (
            "it stops after the first piece",
            next,
            "Ok _ ↦ Done Last Unit MkUnit;",
        ),
        (
            "it writes to standard error",
            "write ConsoleStream.Stdout",
            "write ConsoleStream.Stderr",
        ),
    ] {
        let source = format!("{}{proof}", changed(program, from, to));
        match check(&source) {
            Err(error) => assert!(is_mismatch(&error), "{case}: {error:?}"),
            Ok(_) => panic!("{case}, and it is taken"),
        }
    }
}

/// The mutation of the frame. Promise class: durable invariant.
///
/// MEASURED: the law on the cut is taken for a pass that keeps what it gets, and refused for the
/// same pass when it drops the last octet of each piece. CLAIMED: a tool that loses an octet
/// at a cut cannot use the law. THE GAP: none for passes with these two equations, since
/// the law is proved for all of them.
#[test]
fn a_piece_that_is_dropped_at_a_cut_has_no_law() {
    check(CUT_SHORT).unwrap_or_else(|error| panic!("{error:?}"));
    let drops = changed(
        CUT_SHORT,
        "Cons x rest ↦ keep_on a (keep_one a state x) rest",
        "Cons x rest ↦
      match rest {
        Nil ↦ MkStepped Unit a state (Nil a);
        Cons _ _ ↦ keep_on a (keep_one a state x) rest
      }",
    );
    let error = check(&drops).err().expect("a pass that drops an octet");
    assert!(is_mismatch(&error), "{error:?}");
}

/// Promise class: durable invariant.
///
/// MEASURED: loading each of the three packages after what it imports leaves `trusted_base()` as
/// it was, and its examples check. CLAIMED: the packages add no trust. THE GAP: none.
#[test]
fn the_packages_add_no_trust() {
    let mut env = ElabEnv::new().expect("prelude");
    let root = [catalog_or::catalog_root()];
    let mut load = |module: &str| {
        env.elaborate_module_from_roots(&root, module)
            .unwrap_or_else(|error| panic!("{module} loads: {error:?}"));
        env.env.trusted_base().into_iter().collect::<BTreeSet<_>>()
    };
    // What the three import, by way of the host model and of the lists.
    load("Capability.System.HostModel");
    let imported = load("Data.Collections.Derived");
    for module in [
        "Data.Collections.StepThrough",
        "Capability.System.Operand",
        "Capability.System.OperandModel",
    ] {
        assert_eq!(load(module), imported, "{module}");
    }
    for module in [
        "Data.Collections.StepThrough",
        "Capability.System.Operand",
        "Capability.System.OperandModel",
    ] {
        env.execute_loaded_entry_checked_fences(module)
            .unwrap_or_else(|error| panic!("the examples of {module} check: {error:?}"));
    }
}
