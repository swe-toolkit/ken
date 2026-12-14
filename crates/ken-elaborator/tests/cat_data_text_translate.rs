//! Checked clients for `spec/50-stdlib/78-byte-translation.md`, the byte
//! translation, deletion and squeezing package `Data.Text.Translate`.
//!
//! The seed `conformance/stdlib/text/seed-byte-translation.md` is run as
//! written: its Ken fence is selected by the section's own heading, never by
//! position in the file. Value rows are evaluated with the interpreter,
//! because the byte views and `uint8_to_int` are opaque to kernel conversion
//! and a closed `Refl` over a literal view would test that opacity instead of
//! the rows.

use std::collections::BTreeSet;
use std::path::PathBuf;

use ken_elaborator::{ElabEnv, NumericLitVal};
use ken_interp::eval::{eval_checked, EvalStore, EvalVal, ListCharIds};
use ken_kernel::{Decl, GlobalId, Term};

const MODULE: &str = "Data.Text.Translate";
const SEED: &str = include_str!("../../../conformance/stdlib/text/seed-byte-translation.md");
const SQUEEZE_HEADING: &str = "stdlib/text/squeeze-chunked";

/// The public operations and laws of §78 that are checked definitions.
const PUBLIC_DEFINITIONS: [&str; 16] = [
    "byte_member",
    "translate_byte",
    "translate_list",
    "translate_bytes",
    "delete_list",
    "delete_bytes",
    "squeeze_start",
    "squeeze_step",
    "squeeze_list",
    "squeeze_bytes",
    "squeeze_clean",
    "translate_append",
    "delete_append",
    "squeeze_chunked",
    "squeeze_no_repeat",
    "squeeze_fixed",
];

/// Rows elaborated after the package, as the seed's values are. T1-T5 pin
/// the translation rule of §78.1, S1 and C1/C2 the squeeze drop test of
/// §78.2, D1 deletion, and B1-B3 the byte views of §78.3.
const ROWS: &str = r#"
import Data.Text.Translate
  (delete_bytes, delete_list, squeeze_bytes, squeeze_clean, squeeze_list, translate_byte,
   translate_bytes)

const row_t1 : UInt8 = translate_byte (bytes_to_list b"aa") (bytes_to_list b"xy") (97 : UInt8)

const row_t2 : UInt8 = translate_byte (bytes_to_list b"abc") (bytes_to_list b"xy") (99 : UInt8)

const row_t3 : UInt8 = translate_byte (bytes_to_list b"ab") (bytes_to_list b"") (97 : UInt8)

const row_t4 : UInt8 = translate_byte (bytes_to_list b"ab") (bytes_to_list b"xyz") (113 : UInt8)

const row_t5 : UInt8 = translate_byte (bytes_to_list b"ab") (bytes_to_list b"xyz") (98 : UInt8)

const row_s1 : List UInt8 = squeeze_list (bytes_to_list b"b") (bytes_to_list b"aabb")

const row_d1 : List UInt8 = delete_list (bytes_to_list b"b") (bytes_to_list b"abcb")

const row_c1 : Bool = squeeze_clean (bytes_to_list b"b") (bytes_to_list b"aab")

const row_c2 : Bool = squeeze_clean (bytes_to_list b"b") (bytes_to_list b"abb")

const row_b1 : Bytes = translate_bytes (bytes_to_list b"ab") (bytes_to_list b"xy") b"abba"

const row_b2 : Bytes = delete_bytes (bytes_to_list b"b") b"abcb"

const row_b3 : Bytes = squeeze_bytes (bytes_to_list b"b") b"aabb"
"#;

/// Clients of the five laws at the §78.4 types, with open arguments. The
/// chunked law's right side is the client's own copy of the private
/// `squeeze_join_steps`.
const LAW_CLIENTS: &str = r#"
import Data.Text.Translate
  (MkSqueezeStep, SqueezeState, SqueezeStep, delete_append, delete_list, squeeze_chunked,
   squeeze_clean, squeeze_fixed, squeeze_list, squeeze_no_repeat, squeeze_step,
   translate_append, translate_list)

import Core.Classes.LawfulClasses (IsTrue)

import Data.Collections.Derived (list_append)

fn client_join (set : List UInt8) (s : SqueezeState) (a : List UInt8) (b : List UInt8)
    : SqueezeStep =
  match squeeze_step set s a {
    MkSqueezeStep e1 s1 ↦
      match squeeze_step set s1 b {
        MkSqueezeStep e2 s2 ↦ MkSqueezeStep (list_append UInt8 e1 e2) s2
      }
  }

theorem use_translate_append
      (s1 : List UInt8) (s2 : List UInt8) (a : List UInt8) (b : List UInt8)
    : Equal (List UInt8)
        (translate_list s1 s2 (list_append UInt8 a b))
        (list_append UInt8 (translate_list s1 s2 a) (translate_list s1 s2 b)) =
  translate_append s1 s2 a b

theorem use_delete_append (set : List UInt8) (a : List UInt8) (b : List UInt8)
    : Equal (List UInt8)
        (delete_list set (list_append UInt8 a b))
        (list_append UInt8 (delete_list set a) (delete_list set b)) =
  delete_append set a b

theorem use_squeeze_chunked
      (set : List UInt8) (s : SqueezeState) (a : List UInt8) (b : List UInt8)
    : Equal SqueezeStep (squeeze_step set s (list_append UInt8 a b)) (client_join set s a b) =
  squeeze_chunked set s a b

theorem use_squeeze_no_repeat (set : List UInt8) (xs : List UInt8)
    : IsTrue (squeeze_clean set (squeeze_list set xs)) =
  squeeze_no_repeat set xs

theorem use_squeeze_fixed
      (set : List UInt8) (xs : List UInt8) (clean : IsTrue (squeeze_clean set xs))
    : Equal (List UInt8) (squeeze_list set xs) xs =
  squeeze_fixed set xs clean

theorem use_squeeze_idempotent (set : List UInt8) (xs : List UInt8)
    : Equal (List UInt8) (squeeze_list set (squeeze_list set xs)) (squeeze_list set xs) =
  squeeze_fixed set (squeeze_list set xs) (squeeze_no_repeat set xs)
"#;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages")
}

/// The modules `Translate` imports, loaded first so that the trust
/// comparison isolates what `Translate` itself adds.
fn providers() -> ElabEnv {
    let mut env = ElabEnv::new().expect("compiler base");
    for provider in [
        "Core.Classes.LawfulClasses",
        "Core.Logic.Transport",
        "Data.Collections.Derived",
    ] {
        env.elaborate_module_from_roots(&[root()], provider)
            .unwrap_or_else(|error| panic!("provider {provider} roots-loads: {error:?}"));
    }
    env
}

fn loaded() -> ElabEnv {
    let mut env = providers();
    env.elaborate_module_from_roots(&[root()], MODULE)
        .expect("Translate roots-loads");
    env
}

/// The single Ken fence of the seed section whose `##` heading is `heading`.
fn fence(heading: &str) -> &'static str {
    let marker = format!("\n## {heading}\n");
    let start = SEED
        .find(&marker)
        .unwrap_or_else(|| panic!("seed has a `{heading}` section"))
        + marker.len();
    let section = match SEED[start..].find("\n## ") {
        Some(end) => &SEED[start..start + end],
        None => &SEED[start..],
    };
    let blocks: Vec<&'static str> = section
        .split("\n```ken\n")
        .skip(1)
        .map(|part| {
            part.split_once("\n```")
                .expect("Ken fence has closing delimiter")
                .0
        })
        .collect();
    assert_eq!(blocks.len(), 1, "`{heading}` carries one Ken fence");
    blocks[0]
}

fn owned(env: &ElabEnv, name: &str) -> GlobalId {
    env.globals[&format!("{MODULE}.{name}")]
}

fn lit_to_eval(value: &NumericLitVal, mkdecimalpair_id: GlobalId) -> EvalVal {
    match value {
        NumericLitVal::Int(n) => EvalVal::from(n.clone()),
        NumericLitVal::Float(f) => EvalVal::Float(*f),
        NumericLitVal::Float32(f) => EvalVal::Float32(*f),
        NumericLitVal::Decimal { coeff, exp } => {
            ken_interp::decimal_value(mkdecimalpair_id, coeff.clone(), *exp)
        }
        NumericLitVal::Str(s) => EvalVal::Str(s.clone()),
        NumericLitVal::Bytes(b) => EvalVal::Bytes(b.clone()),
    }
}

fn make_store(env: &ElabEnv) -> EvalStore {
    let mut store = EvalStore::for_prelude(&env.prelude_env);
    let mkdecimalpair_id = env.prelude_env.mkdecimalpair_id;
    for (id, value) in &env.num_values {
        store
            .num_values
            .insert(*id, lit_to_eval(value, mkdecimalpair_id));
    }
    store.list_char_ids = Some(ListCharIds {
        nil_id: env.prelude_env.nil_id,
        cons_id: env.prelude_env.cons_id,
    });
    store
}

fn eval_id(env: &ElabEnv, store: &mut EvalStore, id: GlobalId, label: &str) -> EvalVal {
    match env.env.lookup(id) {
        Some(Decl::Transparent { body, ty, .. }) => {
            eval_checked(body, ty, &env.env, store).expect("checked body erases")
        }
        other => panic!("`{label}` must be transparent, got {other:?}"),
    }
}

/// A decoded value of one row.
#[derive(Debug, PartialEq, Eq)]
enum Row {
    Byte(u8),
    List(Vec<u8>),
    Bytes(Vec<u8>),
    Bool(bool),
}

struct Decoder<'a> {
    env: &'a ElabEnv,
}

impl Decoder<'_> {
    fn bool(&self, value: &EvalVal) -> bool {
        match value {
            EvalVal::Bool(value) => *value,
            EvalVal::Ctor { id, args } if *id == self.env.globals["True"] && args.is_empty() => {
                true
            }
            EvalVal::Ctor { id, args } if *id == self.env.globals["False"] && args.is_empty() => {
                false
            }
            other => panic!("expected Bool, got {other:?}"),
        }
    }

    fn byte(&self, value: &EvalVal) -> u8 {
        match value {
            EvalVal::Int(n) => u8::try_from(*n).expect("UInt8 value in range"),
            other => panic!("expected UInt8, got {other:?}"),
        }
    }

    /// The elements of a built-in `List`, whatever parameters the constructor
    /// carries: `Cons` ends with its head and tail.
    fn list<'v>(&self, value: &'v EvalVal) -> Vec<&'v EvalVal> {
        let prelude = &self.env.prelude_env;
        let mut items = Vec::new();
        let mut cursor = value;
        loop {
            match cursor {
                EvalVal::Ctor { id, .. } if *id == prelude.nil_id => return items,
                EvalVal::Ctor { id, args } if *id == prelude.cons_id && args.len() >= 2 => {
                    items.push(&args[args.len() - 2]);
                    cursor = &args[args.len() - 1];
                }
                other => panic!("expected List, got {other:?}"),
            }
        }
    }

    fn decode(&self, value: &EvalVal, shape: &Row) -> Row {
        match shape {
            Row::Byte(_) => Row::Byte(self.byte(value)),
            Row::List(_) => Row::List(
                self.list(value)
                    .into_iter()
                    .map(|item| self.byte(item))
                    .collect(),
            ),
            Row::Bytes(_) => match value {
                EvalVal::Bytes(bytes) => Row::Bytes(bytes.clone()),
                other => panic!("expected Bytes, got {other:?}"),
            },
            Row::Bool(_) => Row::Bool(self.bool(value)),
        }
    }
}

fn evaluate(env: &ElabEnv, store: &mut EvalStore, name: &str, shape: &Row) -> Row {
    let id = *env
        .globals
        .get(name)
        .unwrap_or_else(|| panic!("value `{name}` is defined"));
    let value = eval_id(env, store, id, name);
    Decoder { env }.decode(&value, shape)
}

fn cites(env: &ElabEnv, client: &str, law: &str) {
    let (_, body) = env
        .env
        .transparent_body(env.globals[client])
        .expect("checked client body");
    let owner = owned(env, law);
    let mut pending = vec![&body];
    while let Some(term) = pending.pop() {
        if matches!(term, Term::Const { id, .. } if *id == owner) {
            return;
        }
        pending.extend(term.children());
    }
    panic!("{client} must cite the owned {law} Const");
}

fn byte(c: char) -> Row {
    Row::Byte(u8::try_from(u32::from(c)).expect("ASCII row byte"))
}

/// Source: §78.5 and the frame's AC-1 and AC-3. Promise class: durable
/// invariant.
/// MEASURED: loading Translate after its import closure leaves the
/// `trusted_base()` identity set equal; each public operation and each of the
/// five laws is a Transparent declaration owned by the loaded module, the two
/// public data types are owned by it, and their constructors resolve under
/// its name.
/// CLAIMED: the operations and the five Completion laws are checked
/// definitions that add no trusted identity.
/// THE GAP: this fixes neither the inherited provider trust nor an export
/// count; extra private helpers or proof refactors stay green. A new trusted
/// identity, a postulated law, or a missing public name is breaking.
#[test]
fn exact_trust_and_owned_public_api() {
    let mut env = providers();
    let before = env.env.trusted_base().into_iter().collect::<BTreeSet<_>>();
    assert!(!before.is_empty(), "providers inherit a nonempty trust set");
    let loaded = env
        .elaborate_module_from_roots(&[root()], MODULE)
        .expect("Translate roots-loads");
    let after = env.env.trusted_base().into_iter().collect::<BTreeSet<_>>();
    eprintln!(
        "Translate trusted GlobalIds: {} -> {}",
        before.len(),
        after.len()
    );
    assert_eq!(before, after, "Translate adds no trusted GlobalIds");
    for name in PUBLIC_DEFINITIONS {
        let id = owned(&env, name);
        assert!(loaded.contains(&id), "Translate owns {name}");
        assert!(
            matches!(env.env.lookup(id), Some(Decl::Transparent { .. })),
            "{name} is a checked Transparent declaration"
        );
    }
    for name in ["SqueezeState", "SqueezeStep"] {
        assert!(loaded.contains(&owned(&env, name)), "Translate owns {name}");
    }
    for name in ["MkSqueezeState", "MkSqueezeStep"] {
        assert!(
            env.globals.contains_key(&format!("{MODULE}.{name}")),
            "Translate exports constructor {name}"
        );
    }
}

/// Source: seed case `squeeze-chunked` and §78.2, through the case's own
/// block. Promise class: durable invariant.
/// MEASURED: the block elaborates against the package on its own;
/// `whole_squeeze` and `split_squeeze` evaluate to `b"ab"`, and the twin
/// `reset_squeeze` evaluates to `b"abb"`, which is unequal to `b"ab"`.
/// CLAIMED: the carried byte crosses a chunk boundary, so a run split by the
/// boundary is still squeezed; a client that passed `squeeze_start` to the
/// second chunk would emit the first `b` of that chunk.
/// THE GAP: finite rows check outputs, not the generic `squeeze_chunked`
/// law, which the kernel checks in the package. The twin is required to
/// elaborate and evaluate, so an import or evaluation failure panics here
/// instead of counting as the expected disagreement. A twin that agreed with
/// the positive rows, or a positive row other than `b"ab"`, is breaking.
#[test]
fn seed_squeeze_chunked_rows_and_reset_twin() {
    let mut env = loaded();
    env.elaborate_file(fence(SQUEEZE_HEADING))
        .expect("the squeeze-chunked block elaborates");
    let mut store = make_store(&env);
    let positive = Row::List(b"ab".to_vec());
    for name in ["whole_squeeze", "split_squeeze"] {
        let actual = evaluate(&env, &mut store, name, &positive);
        assert_eq!(actual, positive, "{name}");
    }
    let twin = evaluate(&env, &mut store, "reset_squeeze", &positive);
    assert_eq!(twin, Row::List(b"abb".to_vec()), "twin value");
    assert_ne!(twin, positive, "the twin fails the byte comparison");
}

/// Source: §78.1-§78.3, the Architect's AC-0 amendments to AC-1 (rows
/// T1-T4, S1 and D1), and Foundation QA's T5. Promise class: normative
/// compatibility vector: each expected byte is the contract's answer for its
/// input.
/// MEASURED: every row in `ROWS`, elaborated after the package and evaluated
/// by the interpreter, equals its expected value: T1 `y`, T2 `y`, T3 `a`,
/// T4 `q`, T5 `y`, S1 `"aab"`, D1 `"ac"`, C1 true, C2 false, B1 `"xyyx"`,
/// B2 `"ac"` and B3 `"aab"`.
/// CLAIMED: translation takes the last occurrence in `set1` (T1), extends a
/// short `set2` with its last byte (T2), is the identity for an empty `set2`
/// (T3) or an absent byte (T4), and at the last `set1` position uses the
/// aligned `set2` byte, not the extra tail of a longer `set2` (T5); squeezing
/// drops only repeats that are in the set (S1, C1, C2); deletion keeps
/// exactly the bytes outside the set (D1); the `_bytes` forms are the list
/// operations through the byte views (B1-B3).
/// THE GAP: finite rows, not the rules over every input. The append laws
/// hold for any per-byte map or filter and the squeeze laws for any drop
/// test, so these rows are what pin the rules themselves. A first-occurrence
/// translation (T1 `x`), a hit that takes the last `set2` byte instead of
/// the aligned one (T5 `z`), a squeeze test without the membership conjunct
/// (S1 `"ab"`), or a deletion that keeps the set (D1 `"bb"`) is breaking.
#[test]
fn translation_squeeze_and_deletion_rows() {
    let mut env = loaded();
    env.elaborate_file(ROWS).expect("the rows elaborate");
    let mut store = make_store(&env);
    let rows = [
        ("row_t1", byte('y')),
        ("row_t2", byte('y')),
        ("row_t3", byte('a')),
        ("row_t4", byte('q')),
        ("row_t5", byte('y')),
        ("row_s1", Row::List(b"aab".to_vec())),
        ("row_d1", Row::List(b"ac".to_vec())),
        ("row_c1", Row::Bool(true)),
        ("row_c2", Row::Bool(false)),
        ("row_b1", Row::Bytes(b"xyyx".to_vec())),
        ("row_b2", Row::Bytes(b"ac".to_vec())),
        ("row_b3", Row::Bytes(b"aab".to_vec())),
    ];
    let mut mismatches = Vec::new();
    for (name, expected) in &rows {
        let actual = evaluate(&env, &mut store, name, expected);
        if &actual != expected {
            mismatches.push(format!("{name}: {actual:?}, expected {expected:?}"));
        }
    }
    assert!(
        mismatches.is_empty(),
        "rows disagree:\n{}",
        mismatches.join("\n")
    );
}

/// Source: §78.4. Promise class: durable invariant.
/// MEASURED: the client block elaborates against the package, and each of
/// its six clients' bodies cites the exact owned law Const; the chunked
/// client's right side is its own copy of the private composition.
/// CLAIMED: the five laws are usable at the §78.4 types and binder orders
/// with open arguments, and `squeeze_fixed` applied to `squeeze_no_repeat`
/// gives idempotence.
/// THE GAP: a client that type-checks by unfolding instead of applying the
/// law would not cite it, so the citation is asserted. A change of premise,
/// binder order or result type is breaking.
#[test]
fn law_clients_cite_owned_laws() {
    let mut env = loaded();
    env.elaborate_file(LAW_CLIENTS)
        .expect("law clients elaborate");
    for (client, law) in [
        ("use_translate_append", "translate_append"),
        ("use_delete_append", "delete_append"),
        ("use_squeeze_chunked", "squeeze_chunked"),
        ("use_squeeze_no_repeat", "squeeze_no_repeat"),
        ("use_squeeze_fixed", "squeeze_fixed"),
        ("use_squeeze_idempotent", "squeeze_fixed"),
    ] {
        cites(&env, client, law);
    }
}

/// Source: the package's `Using it` example. Promise class: durable
/// invariant.
/// MEASURED: after the roots load, executing the entry's checked fences
/// succeeds, so `translate_example_two_reads` (`cong` applied to
/// `squeeze_chunked`) kernel-checks.
/// CLAIMED: the documented client reading of the chunked law holds.
/// THE GAP: the roots loader records but never executes `ken example`
/// fences, and no catalog-wide test executes this entry's; without this test
/// the example is checked only by a manual `ken check`. A stale example is
/// breaking.
#[test]
fn using_it_example_checks() {
    let mut env = loaded();
    env.execute_loaded_entry_checked_fences(MODULE)
        .expect("Translate checked fences execute");
}
