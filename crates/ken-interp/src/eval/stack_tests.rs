//! Stated-stack instruments for RT-INTERP-CONSTANT-STACK-RECURSION
//! (Architect AC-0 `evt_33vqtxx764ynb`, obligations 3 to 5).
//!
//! Each row runs on a thread whose stack is set here with
//! `Builder::stack_size`, never by `RUST_MIN_STACK`, because the stated
//! size is the claim: the work is native-stack-bounded independently of the
//! data length. A row that regresses aborts the test process with a stack
//! overflow rather than failing an assertion.

use std::fmt::{self, Write as _};
use std::path::PathBuf;
use std::thread;

use ken_elaborator::{ElabEnv, NumericLitVal};

use super::*;

/// Value-walker rows: 256 KiB. The walkers build no deep native recursion,
/// so a fixed size well below every harness default makes the control
/// deterministic. A per-cell recursion over the 1M-cell list needs one
/// frame per cell, at least 16 bytes each, so 16 MiB at the very least.
const WALKER_STACK_BYTES: usize = 256 * 1024;

/// Evaluator rows: 8 MiB, which also covers elaborating the imported
/// packages on the same thread. The Architect measured the recursive
/// evaluator at 30,256 debug bytes per object-level call, so on this stack
/// it exhausts at about 277 calls: `from_host` passed at n = 256 and failed
/// at 512, `length` passed at 256 and failed at 512. The rows below use
/// n = 4096 and 4n = 16384 on the same stack, 14 and 59 times that bound.
const EVALUATOR_STACK_BYTES: usize = 8 * 1024 * 1024;

const SPINE_CELLS: usize = 1 << 20;
const N: usize = 4096;

fn on_stated_stack<R: Send + 'static>(
    bytes: usize,
    work: impl FnOnce() -> R + Send + 'static,
) -> R {
    thread::Builder::new()
        .name("stated-stack".to_owned())
        .stack_size(bytes)
        .spawn(work)
        .expect("spawn stated-stack thread")
        .join()
        .expect("stated-stack work completed")
}

/// A right-nested `Cons`-shaped spine of `cells` cells over `base`, built
/// without recursion. The ids are arbitrary: no row here consults a
/// declaration.
fn spine_over(cells: usize, label: i64, base: EvalVal) -> EvalVal {
    let mut value = EvalVal::Ctor {
        id: GlobalId(1),
        args: Fields::new(vec![base]),
    };
    for cell in 0..cells {
        value = EvalVal::Ctor {
            id: GlobalId(2),
            args: Fields::new(vec![
                EvalVal::Int(0),
                EvalVal::Int(label + cell as i64 % 7),
                value,
            ]),
        };
    }
    value
}

fn spine(cells: usize, label: i64) -> EvalVal {
    spine_over(cells, label, EvalVal::Int(0))
}

/// A spine whose every cell is a pair `(cell, rest)`.
fn pair_spine(cells: usize) -> EvalVal {
    let mut value = EvalVal::Int(-1);
    for cell in 0..cells {
        value = EvalVal::Pair {
            fst: PairPart::new(EvalVal::Int(cell as i64)),
            snd: PairPart::new(value),
        };
    }
    value
}

/// A sum with a million steps, over an operand that has no value.
fn stuck_sum(steps: usize, innermost: i64) -> EvalVal {
    let mut value = EvalVal::Int(innermost);
    for step in 0..steps {
        value = EvalVal::StuckPrim {
            id: GlobalId(3),
            args: Fields::new(vec![value, EvalVal::Int(step as i64)]),
        };
    }
    value
}

/// Matches on one another. Where `mentioned`, each branch mentions the match
/// before it too, so there are `2^steps` ways through the chain.
fn stuck_matches(steps: usize, innermost: i64, mentioned: bool) -> EvalVal {
    let methods: Rc<[Rc<Term>]> = vec![Rc::new(Term::var(0))].into();
    let mut value = EvalVal::Int(innermost);
    for _ in 0..steps {
        value = EvalVal::StuckMatch {
            fam: GlobalId(4),
            methods: methods.clone(),
            parts: Fields::new(vec![value; 1 + usize::from(mentioned)]),
        };
    }
    value
}

/// Counts what `Debug` writes without keeping it.
struct Counted(usize);

impl fmt::Write for Counted {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        self.0 += s.len();
        Ok(())
    }
}

/// MEASURED: a 1M-cell constructor spine and a 1M-cell pair spine are each
/// dropped on a 256 KiB stack. CLAIMED: dropping the last reference to a
/// value releases its constructor and pair spine without native recursion.
/// THE GAP: a chain that runs through closures' captured environments or
/// other non-spine containers still drops recursively.
#[test]
fn dropping_a_million_cell_spine_fits_a_small_stated_stack() {
    on_stated_stack(WALKER_STACK_BYTES, || {
        drop(spine(SPINE_CELLS, 0));
        drop(pair_spine(SPINE_CELLS));
        drop(stuck_matches(SPINE_CELLS, 0, true));
    });
}

/// MEASURED: derived `PartialEq` on separately built 1M-cell spines on a
/// 256 KiB stack: equal spines, and spines that differ only in the
/// innermost cell. CLAIMED: structural equality walks the spine on the heap
/// and still sees the deepest difference. THE GAP: as for drop.
#[test]
fn comparing_million_cell_spines_fits_a_small_stated_stack() {
    on_stated_stack(WALKER_STACK_BYTES, || {
        assert!(spine(SPINE_CELLS, 0) == spine(SPINE_CELLS, 0));
        assert!(
            spine_over(SPINE_CELLS, 0, EvalVal::Int(0))
                != spine_over(SPINE_CELLS, 0, EvalVal::Int(1))
        );
        assert!(pair_spine(SPINE_CELLS) == pair_spine(SPINE_CELLS));
        assert!(stuck_sum(SPINE_CELLS, 0) == stuck_sum(SPINE_CELLS, 0));
        assert!(stuck_sum(SPINE_CELLS, 0) != stuck_sum(SPINE_CELLS, 1));
        let matches = |innermost| stuck_matches(SPINE_CELLS, innermost, false);
        assert!(matches(0) == matches(0));
        assert!(matches(0) != matches(1));
    });
}

/// MEASURED: `{:?}` of a 1M-cell spine on a 256 KiB stack, the exact
/// `{:?}` and `{:#?}` text of a one-cell spine, and the `{:?}` text of a stuck
/// match. CLAIMED: printing a long
/// value does not recurse per cell, and keeps the derived layout in both
/// modes. THE GAP: `{:#?}` indents by depth, so its output for a deep spine
/// is quadratic in size; only its layout is checked, on the small value.
#[test]
fn debug_printing_a_million_cell_spine_fits_a_small_stated_stack() {
    on_stated_stack(WALKER_STACK_BYTES, || {
        let mut plain = Counted(0);
        write!(plain, "{:?}", spine(SPINE_CELLS, 0)).unwrap();
        assert!(plain.0 > SPINE_CELLS);
        let small = spine(1, 3);
        assert_eq!(
            format!("{small:?}"),
            "Ctor { id: g2, args: [Int(0), Int(3), Ctor { id: g1, args: [Int(0)] }] }"
        );
        assert_eq!(
            format!("{small:#?}"),
            "Ctor {\n    id: g2,\n    args: [\n        Int(\n            0,\n        ),\n        Int(\n            3,\n        ),\n        Ctor {\n            id: g1,\n            args: [\n                Int(\n                    0,\n                ),\n            ],\n        },\n    ],\n}"
        );
        assert_eq!(
            format!("{:?}", stuck_matches(1, 3, true)),
            format!(
                "StuckMatch {{ fam: g4, methods: [{:?}], parts: [Int(3), Int(3)] }}",
                Term::var(0)
            )
        );
    });
}

/// MEASURED: C5 value agreement and K3 publication of a 1M-cell spine on a
/// 256 KiB stack, including a spine with a closure in its last cell.
/// CLAIMED: both walks are heap-bounded, and the closure's refusal still
/// reaches the root. THE GAP: the K3 store's own walk of the record image
/// (in `ken-runtime`) is not exercised past the evaluator's conversion.
#[test]
fn agreement_and_publication_of_a_million_cell_spine_fit_a_small_stated_stack() {
    on_stated_stack(WALKER_STACK_BYTES, || {
        let a = spine(SPINE_CELLS, 0);
        assert!(values_agree(&a, &spine(SPINE_CELLS, 0), false));
        assert!(!values_agree(
            &spine_over(SPINE_CELLS, 0, EvalVal::Int(0)),
            &spine_over(SPINE_CELLS, 0, EvalVal::Int(1)),
            false
        ));
        let matches = |innermost| stuck_matches(SPINE_CELLS, innermost, true);
        assert!(values_agree(&matches(0), &matches(0), false));
        assert!(!values_agree(&matches(0), &matches(1), false));
        // Keep the converted record image out of this row's drop: dropping
        // it is the K3 value's own walk (see THE GAP).
        let image = to_rt(&a);
        assert!(image.is_some());
        std::mem::forget(image);
        let mut tail = EvalVal::Closure {
            body: Rc::new(Term::Var(0)),
            captured: Rc::new(Vec::new()),
            code_id: 1,
        };
        for cell in 0..SPINE_CELLS {
            tail = EvalVal::Ctor {
                id: GlobalId(2),
                args: Fields::new(vec![EvalVal::Int(cell as i64), tail]),
            };
        }
        assert!(
            to_rt(&tail).is_none(),
            "a nested closure refuses the whole value"
        );
    });
}

fn catalog_env(source: &str) -> (ElabEnv, EvalStore) {
    let mut env = ElabEnv::new().expect("base env");
    env.set_catalog_roots_v1(&[
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages")
    ])
    .expect("checked catalog root");
    env.elaborate_file(source).expect("probe source elaborates");
    let mut store = EvalStore::for_prelude(&env.prelude_env);
    for (id, literal) in &env.num_values {
        let value = match literal {
            NumericLitVal::Int(n) => EvalVal::from(n.clone()),
            NumericLitVal::Float(f) => EvalVal::Float(*f),
            NumericLitVal::Float32(f) => EvalVal::Float32(*f),
            NumericLitVal::Decimal { coeff, exp } => {
                decimal_value(env.prelude_env.mkdecimalpair_id, coeff.clone(), *exp)
            }
            NumericLitVal::Str(s) => EvalVal::Str(s.clone()),
            NumericLitVal::Bytes(b) => EvalVal::Bytes(b.clone()),
        };
        store.num_values.insert(*id, value);
    }
    store.list_char_ids = Some(ListCharIds {
        nil_id: env.prelude_env.nil_id,
        cons_id: env.prelude_env.cons_id,
    });
    (env, store)
}

/// `name xs` for a native `List UInt8` of `n` octets.
fn call_on_octets(env: &ElabEnv, store: &mut EvalStore, name: &str, n: usize) -> EvalVal {
    let ids = store.list_char_ids.clone().expect("list ids");
    let bytes: Vec<u8> = (0..n).map(|i| (i % 251) as u8).collect();
    let input = build_list_uint8(&bytes, &ids, EvalVal::Unknown, store);
    let id = *env
        .globals
        .get(name)
        .unwrap_or_else(|| panic!("{name} is declared"));
    let call = Term::App(Box::new(Term::const_(id, vec![])), Box::new(Term::Var(0)));
    eval(&[input], &call, &env.env, store)
}

fn nat_value(value: &EvalVal, env: &ElabEnv) -> usize {
    let ids = CheckedNatIds::from_prelude(&env.prelude_env);
    usize::try_from(ids.count(value).expect("ground Nat")).expect("Nat fits usize")
}

/// Only language-layer packages (`Data.Collections.List`,
/// `Data.Numeric.FixedWidth`), which every CI shard carries. The catalog's
/// own `from_host`/`to_host` are exercised at n and 4n by
/// `tests/cat_interp_constant_stack_recursion.rs`. `widened` and `narrowed`
/// have their shapes: recursion in a constructor argument, and a match on
/// the recursive result inside a match on a computed head.
const PROBE: &str = r#"
import Data.Collections.List (length)
import Data.Numeric.FixedWidth (intToUInt8)

fn widened (xs : List UInt8) : List Int =
  match xs {
    Nil ↦ Nil Int;
    Cons x rest ↦ Cons Int (uint8_to_int x) (widened rest)
  }

fn narrowed (ns : List Int) : Option (List UInt8) =
  match ns {
    Nil ↦ Some (List UInt8) (Nil UInt8);
    Cons n rest ↦
      match intToUInt8 n {
        None ↦ None (List UInt8);
        Some byte ↦
          match narrowed rest {
            None ↦ None (List UInt8);
            Some tail ↦ Some (List UInt8) (Cons UInt8 byte tail)
          }
      }
  }

fn round_trip (xs : List UInt8) : Option (List UInt8) = narrowed (widened xs)

fn octet_count (xs : List UInt8) : Nat = length UInt8 xs

fn bump (n : Nat) : Nat = Suc n

fn bumped (xs : List UInt8) : Nat =
  match xs {
    Nil ↦ Zero;
    Cons _ rest ↦ bump (bumped rest)
  }

fn rebuilt (xs : List UInt8) : List UInt8 =
  match xs {
    Nil ↦ Nil UInt8;
    Cons x rest ↦
      let
        tail = rebuilt rest
      in
        Cons UInt8 x tail
  }
"#;

/// MEASURED: on one 8 MiB stated stack, at n = 4096 and 4n = 16384 octets:
/// `narrowed (widened xs)` returns `Some xs`; `length` returns n; and two
/// probe recursions, one through a user function's argument (`bump (bumped
/// rest)`, the `decimal_rev` shape) and one through a `let` binding, return
/// n and the input. CLAIMED: the evaluator's native stack does not grow
/// with the length of the data a structural recursion walks: constructor
/// arguments, a match on a recursive result, function arguments and let
/// bindings all wait on the heap. THE GAP: two lengths on one stack show
/// independence of n for these shapes only; eliminator-IH recursion and
/// W-style IHs are covered by the evaluator's own rows, not here.
#[test]
fn structural_recursions_at_n_and_4n_share_one_small_stated_stack() {
    on_stated_stack(EVALUATOR_STACK_BYTES, || {
        let (env, mut store) = catalog_env(PROBE);
        let ids = store.list_char_ids.clone().expect("list ids");
        for n in [N, 4 * N] {
            let bytes: Vec<u8> = (0..n).map(|i| (i % 251) as u8).collect();
            let round_trip = call_on_octets(&env, &mut store, "round_trip", n);
            let EvalVal::Ctor { id, args } = &round_trip else {
                panic!("round_trip at {n}: {round_trip:?}");
            };
            assert_eq!(*id, env.prelude_env.some_id, "round_trip at {n} is Some");
            assert_eq!(
                list_uint8_to_bytes(args.last().expect("payload"), &ids),
                Some(bytes.clone()),
                "round_trip at {n} returns its input"
            );
            let count = call_on_octets(&env, &mut store, "octet_count", n);
            assert_eq!(nat_value(&count, &env), n, "length at {n}");
            let bumped = call_on_octets(&env, &mut store, "bumped", n);
            assert_eq!(nat_value(&bumped, &env), n, "bumped at {n}");
            let rebuilt = call_on_octets(&env, &mut store, "rebuilt", n);
            assert_eq!(
                list_uint8_to_bytes(&rebuilt, &ids),
                Some(bytes),
                "rebuilt at {n}"
            );
        }
    });
}

// ── Shared closure code ──────────────────────────────────────────────────

const CLOSURE_PER_CELL: &str = r#"
fn readers (xs : List UInt8) : List (Bool → UInt8) =
  match xs {
    Nil ↦ Nil (Bool → UInt8);
    Cons x rest ↦ Cons (Bool → UInt8) (λflag. x) (readers rest)
  }

fn choosers (xs : List UInt8) : List (Bool → Bool) =
  match xs {
    Nil ↦ Nil (Bool → Bool);
    Cons x rest ↦ Cons (Bool → Bool) (λflag. flag) (choosers rest)
  }
"#;

/// The closures a list holds, first cell first.
fn closures(mut list: &EvalVal) -> Vec<(*const Term, *const Env, u64)> {
    let mut found = Vec::new();
    while let EvalVal::Ctor { args, .. } = list {
        let [.., head, tail] = args.as_slice() else {
            break;
        };
        let EvalVal::Closure {
            body,
            captured,
            code_id,
        } = head
        else {
            panic!("a cell holds a closure, got {head:?}");
        };
        found.push((Rc::as_ptr(body), Rc::as_ptr(captured), *code_id));
        list = tail;
    }
    found
}

/// A recursion creates one closure per element, and each captures its own
/// environment. All of them share one copy of the body. This counts
/// allocations, not process memory.
#[test]
fn closures_of_one_lambda_share_one_body_at_n_and_4n() {
    on_stated_stack(EVALUATOR_STACK_BYTES, || {
        let (env, mut store) = catalog_env(CLOSURE_PER_CELL);
        let mut bodies = std::collections::HashSet::new();
        for n in [64, 256] {
            let value = call_on_octets(&env, &mut store, "readers", n);
            let found = closures(&value);
            assert_eq!(found.len(), n);
            let captured: std::collections::HashSet<_> = found.iter().map(|c| c.1).collect();
            assert_eq!(captured.len(), n, "each closure keeps its own environment");
            let held: std::collections::HashSet<_> = found.iter().map(|c| c.0).collect();
            assert_eq!(held.len(), 1, "one body for all {n} closures");
            bodies.extend(held);
        }
        assert_eq!(
            bodies.len(),
            1,
            "the second run reuses the first run's body"
        );

        let other = closures(&call_on_octets(&env, &mut store, "choosers", 1));
        let first = closures(&call_on_octets(&env, &mut store, "readers", 1));
        assert_ne!(other[0].0, first[0].0, "different bodies stay apart");
        assert_ne!(other[0].2, first[0].2);
    });
}
