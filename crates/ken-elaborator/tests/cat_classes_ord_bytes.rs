//! CAT-CLASSES-ORD-BYTES acceptance: lawful `Ord UInt8` and `Ord Bytes` in
//! `Core.Classes.LawfulClasses`, transported through `uint8_to_int` and
//! `bytes_to_list` (frame `docs/program/issues/CAT-CLASSES-ORD-BYTES.md`,
//! Architect AC-0 ruling `evt_3vq93919qr8t9`).
//!
//! Promise class: durable invariants. The order rows are relations the
//! `LC_ALL=C` byte collation fixes (prefix first, heads decide, unsigned
//! bytes); the trust rows are checked-identity relations, not counts.
//!
//! The byte views are opaque to kernel conversion
//! (`crates/ken-elaborator/src/bytes.rs`), so a closed `Proved` row cannot
//! reduce. The order rows therefore evaluate the checked `leq` field of each
//! landed dictionary with the interpreter (Architect AC-1 ruling
//! `evt_4769r7j7aqea3`), as `cat_sub1b_uint8_deceq.rs` does for `DecEq Bytes`.

#[path = "support/catalog_or.rs"]
mod catalog_or;

use std::collections::BTreeSet;

use ken_elaborator::ElabEnv;
use ken_interp::eval::{apply, eval, EvalStore, EvalVal, ListCharIds};
use ken_kernel::{Decl, GlobalId, Term};

const LAWFUL: &str = "Core.Classes.LawfulClasses";
const ORD: &str = "Core.Classes.LawfulClasses.Ord";

fn lawful_env() -> (ElabEnv, Vec<GlobalId>) {
    let mut env = ElabEnv::new().expect("base env");
    let owned = env
        .elaborate_module_from_roots(&[catalog_or::catalog_root()], LAWFUL)
        .expect("LawfulClasses must roots-load with its new Ord instances");
    (env, owned)
}

fn ord_instance(env: &ElabEnv, owned: &[GlobalId], head: &str) -> GlobalId {
    let id = env
        .class_env
        .instance_search(ORD, head)
        .unwrap_or_else(|| panic!("Ord {head} must be registered"));
    assert!(
        owned.contains(&id),
        "Ord {head} must resolve to a LawfulClasses-owned dictionary"
    );
    id
}

fn instance_for_list(env: &ElabEnv, owned: &[GlobalId]) -> GlobalId {
    ord_instance(env, owned, "List")
}

/// Every global reachable from `roots` through checked declarations.
fn reachable(env: &ElabEnv, roots: &[GlobalId]) -> BTreeSet<GlobalId> {
    let mut seen = BTreeSet::new();
    let mut pending = roots.to_vec();
    while let Some(id) = pending.pop() {
        if !seen.insert(id) {
            continue;
        }
        if let Some(declaration) = env.env.lookup(id) {
            pending.extend(catalog_or::declaration_references(declaration));
        }
    }
    seen
}

fn trusted_reachable(env: &ElabEnv, roots: &[GlobalId]) -> BTreeSet<GlobalId> {
    let trusted: BTreeSet<_> = env.env.trusted_base().into_iter().collect();
    reachable(env, roots)
        .intersection(&trusted)
        .copied()
        .collect()
}

/// SOURCE: frame AC-2; Architect ruling `evt_3vq93919qr8t9` §4.
/// PROMISE CLASS: durable checked-identity invariant.
/// MEASURED: both new dictionaries and the Bytes comparator and its four
/// attached laws are LawfulClasses-owned transparent declarations outside
/// `trusted_base()`. The trusted identities reachable from each new
/// dictionary are a subset of those reachable from the dictionaries and
/// injectivity lemmas it transports (`Ord Int` and `uint8_to_int_injective`
/// for UInt8; `Ord (List a)`, `Ord UInt8` and `bytes_to_list_injective` for
/// Bytes), and the trusted identities reachable from `Ord UInt8` are nonempty.
/// CLAIMED: the four laws on each carrier are kernel-checked fields that
/// introduce no trust of their own; inherited Int axioms and the byte
/// roundtrip postulates remain transitive trust.
/// THE GAP: the reachability relation cannot see an unreferenced `axiom`
/// declared elsewhere in the file; the frame's before/after identity-set
/// comparison against the base is the handoff's measurement for that.
#[test]
fn ac2_new_order_dictionaries_are_checked_and_inherit_only_existing_trust() {
    let (env, owned) = lawful_env();
    let trusted: BTreeSet<_> = env.env.trusted_base().into_iter().collect();

    let uint8 = ord_instance(&env, &owned, "UInt8");
    let bytes = ord_instance(&env, &owned, "Bytes");
    let mut checked = vec![
        ("Ord UInt8".to_string(), uint8),
        ("Ord Bytes".to_string(), bytes),
    ];
    for name in [
        "bytes_ord_leq",
        "bytes_ord_leq::refl",
        "bytes_ord_leq::antisym",
        "bytes_ord_leq::trans",
        "bytes_ord_leq::total",
    ] {
        let id = catalog_or::provider_owned_id(&env, &owned, LAWFUL, name)
            .unwrap_or_else(|error| panic!("{name}: {error}"));
        checked.push((name.to_string(), id));
    }
    for (name, id) in &checked {
        assert!(
            matches!(env.env.lookup(*id), Some(Decl::Transparent { .. })),
            "{name} must be a kernel-checked transparent declaration"
        );
        assert!(
            !trusted.contains(id),
            "{name} must not itself enter trusted_base()"
        );
    }

    let int = ord_instance(&env, &owned, "Int");
    let list = instance_for_list(&env, &owned);
    let uint8_injective =
        catalog_or::provider_owned_id(&env, &owned, LAWFUL, "uint8_to_int_injective")
            .expect("uint8_to_int_injective");
    let bytes_injective =
        catalog_or::provider_owned_id(&env, &owned, LAWFUL, "bytes_to_list_injective")
            .expect("bytes_to_list_injective");

    let uint8_trust = trusted_reachable(&env, &[uint8]);
    let uint8_inputs = trusted_reachable(&env, &[int, uint8_injective]);
    assert!(
        !uint8_trust.is_empty(),
        "Ord UInt8 must reach the inherited Ord Int axioms (non-vacuity)"
    );
    assert!(
        uint8_trust.is_subset(&uint8_inputs),
        "Ord UInt8 reaches trust beyond Ord Int and uint8_to_int_injective: {:?}",
        uint8_trust.difference(&uint8_inputs).collect::<Vec<_>>()
    );

    let bytes_trust = trusted_reachable(&env, &[bytes]);
    let bytes_inputs = trusted_reachable(&env, &[list, uint8, bytes_injective]);
    assert!(
        bytes_trust.is_subset(&bytes_inputs),
        "Ord Bytes reaches trust beyond Ord List, Ord UInt8 and bytes_to_list_injective: {:?}",
        bytes_trust.difference(&bytes_inputs).collect::<Vec<_>>()
    );
}

/// The `leq` field term of the landed dictionary: the first component of its
/// checked record body, so the rows evaluate the instance, not a copy.
fn leq_field(env: &ElabEnv, owned: &[GlobalId], head: &str) -> Term {
    let id = ord_instance(env, owned, head);
    match env.env.lookup(id) {
        Some(Decl::Transparent {
            body: Term::Pair(leq, _),
            ..
        }) => (**leq).clone(),
        other => panic!("Ord {head} must be a checked record dictionary, got {other:?}"),
    }
}

fn decide(
    env: &ElabEnv,
    store: &mut EvalStore,
    function: &EvalVal,
    left: EvalVal,
    right: EvalVal,
) -> bool {
    let applied = apply(function.clone(), left, &env.env, store);
    match apply(applied, right, &env.env, store) {
        EvalVal::Bool(value) => value,
        EvalVal::Ctor { id, .. } if id == env.globals["True"] => true,
        EvalVal::Ctor { id, .. } if id == env.globals["False"] => false,
        other => panic!("expected a Bool decision, got {other:?}"),
    }
}

/// SOURCE: frame AC-1; Architect rulings `evt_3vq93919qr8t9` §§2, 5 and
/// `evt_4769r7j7aqea3` (evaluated observations).
/// PROMISE CLASS: durable behavior invariant.
/// MEASURED: the `leq` field of the LawfulClasses-owned `Ord Bytes` and
/// `Ord UInt8` dictionaries, evaluated on raw bytes, is `true` for a proper
/// prefix, the empty buffer against `[]`, `[00]`, `[ff]` and `[ff 00]`,
/// `0x7f <= 0x80`, and `[61 ff] <= [62]` (the first differing bytes decide
/// before length, as `LC_ALL=C sort` puts `a\xff` before `b`); and `false`
/// for the reverses `[61 00] <= [61]` and `[62] <= [61 ff]`, a nonempty
/// buffer against the empty one, and the refused twin `0x80 <= 0x7f`, at both
/// the byte and the byte-string level.
/// CLAIMED: `Ord Bytes` is unsigned byte-wise lexicographic order with a
/// proper prefix first, the `LC_ALL=C` collation the `sort` client needs.
/// THE GAP: finite rows; the general order laws are the kernel-checked
/// instance fields, not these evaluations. A signed carrier or a reversed
/// UInt8 comparison turns the twin rows `true`; a length-first (shortlex)
/// order flips both heads rows; a constant comparator fails one of each pair.
#[test]
fn ac1_bytes_order_is_unsigned_lexicographic_with_prefix_first() {
    let (env, owned) = lawful_env();
    let mut store = EvalStore::for_prelude(&env.prelude_env);
    store.list_char_ids = Some(ListCharIds {
        nil_id: env.prelude_env.nil_id,
        cons_id: env.prelude_env.cons_id,
    });

    let mut mismatches = Vec::new();
    let bytes_leq = eval(&[], &leq_field(&env, &owned, "Bytes"), &env.env, &mut store);
    for (row, left, right, expected) in [
        ("prefix_first", &[0x61][..], &[0x61, 0x00][..], true),
        ("prefix_reverse", &[0x61, 0x00][..], &[0x61][..], false),
        ("heads_decide", &[0x61, 0xff][..], &[0x62][..], true),
        ("heads_reverse", &[0x62][..], &[0x61, 0xff][..], false),
        ("empty_empty", &[][..], &[][..], true),
        ("empty_00", &[][..], &[0x00][..], true),
        ("empty_ff", &[][..], &[0xff][..], true),
        ("empty_ff_00", &[][..], &[0xff, 0x00][..], true),
        ("nonempty_empty", &[0x00][..], &[][..], false),
        ("unsigned_7f_80", &[0x7f][..], &[0x80][..], true),
        ("refused_twin_80_7f", &[0x80][..], &[0x7f][..], false),
    ] {
        let actual = decide(
            &env,
            &mut store,
            &bytes_leq,
            EvalVal::Bytes(left.to_vec()),
            EvalVal::Bytes(right.to_vec()),
        );
        if actual != expected {
            mismatches.push(format!(
                "Ord Bytes row {row}: {left:02x?} <= {right:02x?} is {actual}, expected {expected}"
            ));
        }
    }

    let uint8_leq = eval(&[], &leq_field(&env, &owned, "UInt8"), &env.env, &mut store);
    for (row, left, right, expected) in [
        ("unsigned_7f_80", 0x7f_u8, 0x80_u8, true),
        ("refused_twin_80_7f", 0x80, 0x7f, false),
        ("equal_ff", 0xff, 0xff, true),
    ] {
        let actual = decide(
            &env,
            &mut store,
            &uint8_leq,
            EvalVal::Int(i64::from(left)),
            EvalVal::Int(i64::from(right)),
        );
        if actual != expected {
            mismatches.push(format!(
                "Ord UInt8 row {row}: {left:#04x} <= {right:#04x} is {actual}, expected {expected}"
            ));
        }
    }
    assert!(
        mismatches.is_empty(),
        "order rows disagree:\n{}",
        mismatches.join("\n")
    );
}
