//! CAT-ORDER-PUB-EXPORT D0/D1 acceptance controls.
//!
//! Promise class: durable invariants. The public Order facade must keep the
//! four operations it defines reachable at their provider `GlobalId`s while
//! carrying the canonical LawfulClasses relation and dictionary identities.
//! These controls use the roots loader, kernel artifacts, and class-registry
//! provenance; repository text and numeric allocation order are not oracles.

use std::collections::BTreeSet;
use std::path::PathBuf;

use ken_elaborator::{ElabEnv, ElabError};
use ken_kernel::{GlobalId, KernelError, Term};

include!("../../tests/support/catalog_private/cat_order_pub_export.rs");

/// MEASURED: an Order-only selective consumer retains the Order `sub`
/// `GlobalId`, the LawfulClasses `leq_nat` `GlobalId`, and the carried registry
/// dictionary provenance. CLAIMED: widening the local operation surface does
/// not disturb the canonical ownership migration. THE GAP: this is ordinary
/// compatibility-root evidence, not the deferred Strict Pair closure.
#[test]
fn selective_consumer_preserves_local_and_reexported_provider_identities() {
    let mut env = load_order();
    let order_sub = env.globals[&format!("{ORDER}.sub")];
    let lawful_leq = env.globals[&format!("{LAWFUL}.leq_nat")];
    let ord = env.globals[&format!("{LAWFUL}.Ord")];
    let nat = env.globals["Nat"];
    let mut dictionaries = env
        .class_env
        .instances
        .iter()
        .filter(|((class, head), info)| {
            env.globals.get(class) == Some(&ord)
                && env.globals.get(head) == Some(&nat)
                && info.class_name == *class
        });
    let (_, dictionary) = dictionaries
        .next()
        .expect("the loader registry must contain canonical Ord Nat");
    assert!(
        dictionaries.next().is_none(),
        "the loader registry must contain exactly one canonical Ord Nat dictionary"
    );
    let dictionary_id = dictionary.instance_id;
    assert_eq!(dictionary.defining_package, LAWFUL);

    env.elaborate_file(
        "import Data.Numeric.Nat.Order (Ord, sub, leq_nat)\n\
         fn cat_order_pub_sub_identity (x : Nat) (y : Nat) : Nat = sub x y\n\
         fn cat_order_pub_leq_identity (x : Nat) (y : Nat) : Bool = leq_nat x y\n\
         fn cat_order_pub_dictionary (x : Nat) (y : Nat) : Bool where Ord Nat = d.leq x y\n\
         theorem cat_order_pub_sub_zero\n\
           : Equal Nat (cat_order_pub_sub_identity (Suc Zero) Zero) (Suc Zero) = Proved\n\
         theorem cat_order_pub_leq_zero_one\n\
           : Equal Bool (cat_order_pub_leq_identity Zero (Suc Zero)) True = Proved",
    )
    .expect("Order selective consumer must resolve local and re-exported identities");

    assert_transparent_body_mentions(&env, "cat_order_pub_sub_identity", order_sub);
    assert_transparent_body_mentions(&env, "cat_order_pub_leq_identity", lawful_leq);
    assert!(!env.globals.contains_key(&format!("{ORDER}.leq_nat")));
    assert!(
        !env.globals
            .contains_key(&format!("{ORDER}.bool_or::eq_true_of_or")),
        "Order must not mint a bridge alias"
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
    assert_eq!(resolution.instance_id, dictionary_id);
    assert_eq!(resolution.defining_package, LAWFUL);
}
