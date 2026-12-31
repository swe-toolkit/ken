//! LANG-NATIVE-CHOICE-BETWEEN-PAIRS-HOLDS-A-NESTED-FOLD: which results a fold gets.
//!
//! SOURCE: `spec/40-runtime/42-evaluation.md` section 3.3 (each recursive argument of a
//! match has the result of its own fold); the Architect's ruling `evt_2qy80rt3k6dv1`.

use super::native_program_example_exclusion::on_native_stack;
use super::*;

/// A tree type `X` and a fold over it, which native preparation writes out where it is
/// used.
const TREE: &str = "data X = XLeaf Int | XNode (List X)
fn x_row (n : List Bytes) : List X =
  match n { Nil ↦ Nil X; Cons _ rest ↦ Cons X (XLeaf 1) (x_row rest) }
fn x_sum (t : X) : Int =
  match t {
    XLeaf k ↦ k;
    XNode kids ↦ match kids { Nil ↦ 1; Cons c rest ↦ add_int (recursive result for c) (recursive result for rest) }
  }
";

const PROGRAM: &str = "data Fn = MkFn (Int → Int → Int)
fn boxed (n : List Bytes) : Fn =
  match n { Nil ↦ MkFn (λa. λb. add_int (mul_int 2 a) b); Cons _ _ ↦ MkFn (λa. λb. add_int (mul_int 3 a) b) }
fn answer (n : List Bytes) : Int =
  match boxed n {
    MkFn f ↦ let k : Int = f (a_sum (ANode (a_row n))) 1
      in add_int (add_int (add_int k k) (b_sum (BNode (b_row n)))) (f (c_sum (CNode (c_row n))) (d_sum (DNode (d_row n))))
  }

proc main (input : ProcessInput) (_caps : ProgramCaps FullAccess) : HostIO FullAccess ExitCode visits [FS, Console] =
  match input { MkProcessInput words _ _ ↦ host_pure FullAccess ExitCode (ExitCode.Failure (int_to_uint8_raw (answer words))) }
";

/// Promise class: durable invariant. MEASURED: `answer` of one prepared program, with a
/// fold in the value and one in the body of a `let`, and one in the function and one in
/// the argument of a call, each over a type of its own. The slots that each decoded match
/// finds among the seeds of the checked walk, asked for from the first match on and from
/// the last one on. CLAIMED: the checked walk and the decoder give a match the same node,
/// and a match finds the slots of its own node, in whichever order the matches are
/// lowered. THE GAP: nothing is lowered here; `two_folds_in_one_call` and
/// `in_a_let_and_after_it` of `rt_native_fold_over_a_runtime_tree` run such programs.
#[test]
fn a_match_finds_its_own_slots_in_any_order() {
    on_native_stack(|| {
        let trees = ["A", "B", "C", "D"].map(|name| {
            TREE.replace('X', name)
                .replace("x_", &format!("{}_", name.to_lowercase()))
        });
        let head = "program capabilities FS FullAccess\n\nimport Capability.Process.Exit (host_pure)\n";
        let text = [head, &trees.concat(), PROGRAM].concat();
        let packages = concat!(env!("CARGO_MANIFEST_DIR"), "/../../catalog/packages");
        let source = CompilerSource::new("src/main.ken", text).with_roots(vec![packages.into()]);
        let prepared = prepare_native_program_sources("fold_slots", vec![source])
            .unwrap_or_else(|error| panic!("the program prepares: {error:?}"));
        let (package, selection) = prepared.normalized_host_body_view_input_for_test();
        let owner = StableSymbol::declaration("fold_slots", &[], "answer");
        let validated = validated_checked_core_package(package).unwrap();
        let mut view = validated_declaration_body_view(validated, selection, &owner).unwrap();
        crate::checked_core::project_lifted_ih_uses(&mut view.body, &package.artifact.semantic)
            .unwrap();

        let seeds: Vec<_> = prepared
            .fold_slot_seeds_for_test()
            .iter()
            .filter(|seed| seed.owner == owner)
            .cloned()
            .collect();
        let mut own = BTreeMap::<_, BTreeSet<_>>::new();
        for seed in &seeds {
            own.entry(seed.checked_node_id)
                .or_default()
                .insert(seed.slot_template_id);
        }
        assert!(own.len() >= 4, "each of the four trees has a fold: {own:?}");
        for last_first in [false, true] {
            let seeds = seeds.clone();
            let found =
                crate::erasure::slots_found_by_matches(&owner, &view.body, seeds, last_first)
                    .expect("each match finds slots, and none is left over");
            assert_eq!(found, own, "from the last match on: {last_first}");
        }
    });
}
