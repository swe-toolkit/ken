//! CAT-ORD-NAT-CANONICAL-OWNER acceptance controls.
//!
//! Promise classes: the identity, ownership, trust, and behavior controls are
//! durable invariants. Pair floor realization and the checked Conjunction
//! import close Compare's former Strict frontier; ownership controls remain
//! on the compatibility loader. These controls use parsed module identities,
//! loader-produced `GlobalId`s, and the class registry. They do not treat
//! repository prose or frozen numeric ids as an oracle.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use ken_elaborator::modules::PRELUDE_FLOOR_NAMES;
use ken_elaborator::{literate, parser, Decl, ElabEnv, ExportForm};
use ken_kernel::{Decl as KernelDecl, GlobalId, Term};

#[path = "../../tests/support/catalog_or.rs"]
mod catalog_or;

include!("../../tests/support/catalog_private/cat_ord_nat_canonical_owner.rs");

fn term_mentions(term: &Term, target: GlobalId) -> bool {
    match term {
        Term::Const { id, .. } | Term::IndFormer { id, .. } | Term::Constructor { id, .. }
            if *id == target =>
        {
            true
        }
        Term::Elim { fam, .. } if *fam == target => true,
        _ => term
            .children()
            .into_iter()
            .any(|child| term_mentions(child, target)),
    }
}

fn canonical_ord_nat(env: &ElabEnv) -> (GlobalId, GlobalId, GlobalId) {
    // Class globals use their defined-at qualified key. Compare checked
    // identities, never numeric allocation positions or ambient spellings.
    let ord = env.globals[&format!("{LAWFUL}.Ord")];
    let nat = env.globals["Nat"];
    let mut matches = env
        .class_env
        .instances
        .iter()
        .filter(|((class, head), info)| {
            env.globals.get(class) == Some(&ord)
                && env.globals.get(head) == Some(&nat)
                && info.class_name == *class
        });
    let (_, instance) = matches
        .next()
        .expect("the loader registry must contain Ord at the exact native Nat identity");
    assert!(
        matches.next().is_none(),
        "the loader registry must contain exactly one Ord entry at the exact native Nat identity"
    );
    (ord, nat, instance.instance_id)
}

/// MEASURED: the instance registry contains one entry keyed by the canonical
/// class and native Nat identities; its package/module provenance is the class
/// provider. CLAIMED: LawfulClasses is the defined-at owner and no Order or
/// second dictionary registration exists. THE GAP: this remains compatibility
/// evidence until the later catalog re-entry closes its independent frontier.
#[test]
fn registry_has_one_lawful_classes_owned_ord_nat_dictionary() {
    let env = load_order();
    let (ord, _nat, dictionary) = canonical_ord_nat(&env);
    let class = env
        .globals
        .get("Core.Classes.LawfulClasses.Ord")
        .and_then(|id| env.class_env.class_by_id(*id))
        .expect("canonical Ord class metadata");
    assert_eq!(class.projection.type_id, ord);

    let info = env
        .class_env
        .instances
        .values()
        .find(|info| info.instance_id == dictionary)
        .expect("canonical dictionary registry entry");
    assert_eq!(info.defining_package, LAWFUL);
    assert_eq!(info.module_id, class.module_id);
    assert_eq!(
        env.class_env.global_modules.get(&dictionary),
        Some(&class.module_id),
        "the dictionary GlobalId must be defined in the class owner's module"
    );
}

/// MEASURED: an Order-only selective import resolves the relation to the
/// provider GlobalId and implicit dispatch records the same registry identity
/// and defining package. CLAIMED: the facade carries identities without an
/// alias or dictionary redeclaration. THE GAP: attached-proof identity is
/// pinned independently below.
#[test]
fn order_facade_carries_relation_and_dictionary_identities() {
    let mut env = load_order();
    let provider_leq = env.globals[&format!("{LAWFUL}.leq_nat")];
    let (_, _, dictionary) = canonical_ord_nat(&env);

    env.elaborate_file(
        "import Data.Numeric.Nat.Order (Ord, leq_nat)\n\
         fn cat_ord_facade_probe (x : Nat) (y : Nat) : Bool where Ord Nat =\n\
           leq_nat x y\n\
         theorem cat_ord_behavior_probe\n\
           : Equal Bool (cat_ord_facade_probe Zero (Suc Zero)) True = Proved",
    )
    .expect("Order-only consumer must resolve the facade and its carried dictionary");

    let probe = env.globals["cat_ord_facade_probe"];
    let (_, body) = env
        .env
        .transparent_body(probe)
        .expect("consumer probe must remain transparent");
    assert!(
        term_mentions(&body, provider_leq),
        "the Order public path must resolve to the LawfulClasses leq_nat GlobalId"
    );
    let resolution = env
        .resolution_provenance
        .iter()
        .rev()
        .find(|resolution| {
            resolution.class_name == "Core.Classes.LawfulClasses.Ord"
                && resolution.head_type == "Nat"
        })
        .expect("Order-only consumer must record Ord Nat resolution provenance");
    assert_eq!(resolution.instance_id, dictionary);
    assert_eq!(resolution.defining_package, LAWFUL);
}

fn named_axiom_trust_id(env: &ElabEnv, named: GlobalId) -> GlobalId {
    let (_, body) = env
        .env
        .transparent_body(named)
        .expect("named axiom must be transparent");
    let opaque = match body {
        Term::Const { id, .. } => id,
        other => panic!("named axiom must directly cite one opaque: {other:?}"),
    };
    assert_eq!(
        body,
        Term::const_(opaque, vec![]),
        "no wrapper or level arguments"
    );
    assert!(matches!(
        env.env.lookup(opaque),
        Some(ken_kernel::Decl::Opaque { .. })
    ));
    opaque
}

fn owned_ord_int_law_ids(env: &ElabEnv, lawful_owned: &[GlobalId]) -> BTreeSet<GlobalId> {
    let ord = env
        .globals
        .get("Core.Classes.LawfulClasses.Ord")
        .and_then(|id| env.class_env.class_by_id(*id))
        .expect("registered Ord class")
        .projection
        .type_id;
    assert!(
        lawful_owned.contains(&ord),
        "the Ord class must belong to LawfulClasses"
    );
    let class = env.class_env.class_by_id(ord).expect("owned Ord class");
    assert_eq!(
        class.projection.field_names,
        ["leq", "refl", "antisym", "trans", "total"]
    );
    let ord_int_type = Term::app(
        Term::const_(ord, vec![]),
        Term::const_(env.numeric_env.int_id, vec![]),
    );
    let instances: Vec<_> = lawful_owned
        .iter()
        .copied()
        .filter(|id| matches!(env.env.lookup(*id), Some(ken_kernel::Decl::Transparent { ty, .. }) if *ty == ord_int_type))
        .collect();
    assert_eq!(
        instances.len(),
        1,
        "one owned Ord Int dictionary by checked class/head IDs"
    );
    let (_, body) = env
        .env
        .transparent_body(instances[0])
        .expect("owned Ord Int record");
    let mut laws = BTreeSet::new();
    for (idx, name) in [
        "ord_int_refl",
        "ord_int_antisym",
        "ord_int_trans",
        "ord_int_total",
    ]
    .into_iter()
    .enumerate()
    {
        let mut field = &body;
        for _ in 0..idx + 1 {
            field = match field {
                Term::Pair(_, tail) => tail,
                other => panic!("Ord Int record must contain law {name}: {other:?}"),
            };
        }
        let field_id = match field {
            Term::Pair(value, _) => match value.as_ref() {
                Term::Const { id, .. } => *id,
                other => panic!("Ord Int law {name} must be a named constant: {other:?}"),
            },
            other => panic!("Ord Int law {name} must have a record field: {other:?}"),
        };
        let named = catalog_or::provider_owned_id(env, lawful_owned, LAWFUL, name)
            .unwrap_or_else(|error| panic!("LawfulClasses axiom {name}: {error}"));
        assert_eq!(
            field_id, named,
            "Ord Int law {name} must use its owned axiom"
        );
        let opaque = named_axiom_trust_id(env, named);
        let aliases: BTreeSet<_> = lawful_owned
            .iter()
            .copied()
            .filter(|id| {
                env.env
                    .transparent_body(*id)
                    .is_some_and(|(_, body)| body == Term::const_(opaque, vec![]))
            })
            .collect();
        assert_eq!(
            aliases,
            BTreeSet::from([named]),
            "one owned name per Ord Int axiom"
        );
        assert!(
            laws.insert(opaque),
            "the four Ord Int trust IDs must be distinct"
        );
    }
    assert_eq!(laws.len(), 4, "exactly four Ord Int law identities");
    laws
}

/// MEASURED: the ownership closure adds the pre-existing audited Ord Int
/// postulates and the existing String structural-view retraction imported by the
/// class owner, while the Nat relation, bridge, and dictionary are transparent
/// and executable on a concrete non-degenerate case. CLAIMED: moving ownership
/// adds no new trusted declaration and changes no Nat behavior. THE GAP: equality
/// of source bodies is not claimed; behavior and kernel artifact kinds are the
/// oracle.
#[test]
fn ownership_move_preserves_trust_posture_and_behavior() {
    let mut env = ElabEnv::new().expect("base environment");
    let before: BTreeSet<_> = env.env.trusted_base().into_iter().collect();
    env.elaborate_module_from_roots(&[catalog_root()], ORDER)
        .expect("compatibility roots build Order");
    let after: BTreeSet<_> = env.env.trusted_base().into_iter().collect();
    let lawful_owned = env
        .elaborate_module_from_roots(&[catalog_root()], LAWFUL)
        .expect("the canonical class owner must remain loaded");
    let bijection_owned = env
        .elaborate_module_from_roots(&[catalog_root()], "Data.Text.StringBijection")
        .expect("the existing retraction provider must remain loaded");
    let retraction = catalog_or::provider_owned_id(
        &env,
        &bijection_owned,
        "Data.Text.StringBijection",
        "string_to_list_char_retraction",
    )
    .expect("the retraction must retain its own provider identity");
    let mut expected = owned_ord_int_law_ids(&env, &lawful_owned);
    assert!(
        expected.insert(named_axiom_trust_id(&env, retraction)),
        "the retraction is separate from Ord Int"
    );
    assert_eq!(expected.len(), 5, "four Ord Int axioms plus the retraction");
    let added: BTreeSet<_> = after.difference(&before).copied().collect();
    assert_eq!(
        added, expected,
        "ownership closure must add exactly the owned ID set"
    );

    let leq = env.globals[&format!("{LAWFUL}.leq_nat")];
    let bridge = env.globals[&format!("{LAWFUL}.bool_or::eq_true_of_or")];
    let (_, _, dictionary) = canonical_ord_nat(&env);
    for id in [leq, bridge, dictionary] {
        assert!(
            env.env.transparent_body(id).is_some(),
            "the migrated Nat component must stay kernel-checked and transparent"
        );
        assert!(
            !after.contains(&id),
            "the migrated Nat component adds no trust"
        );
    }

    env.elaborate_file(
        "import Data.Numeric.Nat.Order (leq_nat)\n\
         import Core.Classes.LawfulClasses (Ord_instance_Nat)\n\
         theorem cat_ord_lt_behavior\n\
           : Equal Bool (leq_nat Zero (Suc Zero)) True = Proved\n\
         theorem cat_ord_gt_behavior\n\
           : Equal Bool (leq_nat (Suc Zero) Zero) False = Proved\n\
         fn cat_ord_dictionary_leq (x : Nat) (y : Nat) : Bool =\n\
           (Ord_instance_Nat).leq x y\n\
         theorem cat_ord_dictionary_behavior\n\
           : Equal Bool (cat_ord_dictionary_leq Zero (Suc Zero)) True = Proved",
    )
    .expect("the relation must preserve opposite concrete behavior");
}
