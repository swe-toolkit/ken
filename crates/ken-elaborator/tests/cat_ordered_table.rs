//! CAT-COLLECTIONS-BALANCED-MAP: what `Data.Collections.OrderedTable` promises to a program
//! that imports it (spec 52 §3), and what it trusts. How the table behaves when it runs is in
//! `ken-cli`'s test `cat_ordered_table_runs`.

#[path = "support/catalog_or.rs"]
mod catalog_or;

use std::collections::BTreeSet;

use ken_elaborator::ElabEnv;

const TABLE: &str = "Data.Collections.OrderedTable";
const OCTETS: &str = "Protocol.Encoding.Varint";

fn load(env: &mut ElabEnv, module: &str) {
    env.elaborate_module_from_roots(&[catalog_or::catalog_root()], module)
        .unwrap_or_else(|error| panic!("{module} loads: {error:?}"));
}

fn with(modules: &[&str]) -> ElabEnv {
    let mut env = ElabEnv::new().expect("prelude");
    modules.iter().for_each(|module| load(&mut env, module));
    env
}

/// "Proved, without `Axiom`". Promise class: durable invariant.
///
/// MEASURED: the trusted base before and after the table and the octets load, and that the
/// examples of the table's page check. CLAIMED: neither the table nor the order of octets
/// declares an axiom. THE GAP: the instance for `Int` in `LawfulClasses` has axioms, and a
/// table with such keys rests on them.
#[test]
fn the_table_and_the_order_of_octets_add_no_trust() {
    // The modules that the two import, so that only the two are compared.
    let mut env = with(&[
        "Core.Classes.LawfulClasses",
        "Data.Collections.Derived",
        "Data.Numeric.FixedWidth",
        "Data.Numeric.Nat.Order",
    ]);
    let trusted = |env: &ElabEnv| -> BTreeSet<_> { env.env.trusted_base().into_iter().collect() };
    let before = trusted(&env);
    for module in [TABLE, OCTETS] {
        load(&mut env, module);
        assert_eq!(trusted(&env), before, "{module} adds no trust");
    }
    env.execute_loaded_entry_checked_fences(TABLE)
        .expect("the examples check");
}

/// The laws of the table, as a client states them. Promise class: durable invariant.
///
/// MEASURED: for any key type, value type, order and table, a client proves each law from the
/// public names, with no premise about the table; one of them for keys that are lists of
/// octets; and that `octets_order` decides as the instance for lists does. CLAIMED: the laws
/// hold for every table that a program can have, and the two orders are one. THE GAP: the
/// statements are the client's, so a law that the package drops or weakens turns this red,
/// and one that it adds is not seen.
#[test]
fn a_client_gets_every_law_without_a_premise() {
    let mut env = with(&[TABLE, OCTETS]);
    env.elaborate_file(
        "import Core.Classes.LawfulClasses (IsTrue, Ord, Ord_instance_List, leq_nat, ord_leq_at)\n\
         import Core.Logic.Not (Not)\n\
         import Data.Numeric.Nat.Arithmetic (half, two_to)\n\
         import Data.Collections.OrderedTable\n\
           (Ascending, OrderedTable, delete, depth, empty, insert, lookup, lookup_deleted,\n\
             lookup_in, lookup_inserted, lookup_listed, lookup_not_deleted, lookup_not_inserted,\n\
             size, to_list, update, updated_is_inserted)\n\
         import Protocol.Encoding.Varint\n\
           (Octet, Ord_instance_Octet, octets_order, octets_order_agrees)\n\
         theorem nothing (k : Type) (v : Type) (d : Ord k) (key : k)\n\
             : Equal (Option v) (lookup k v d key (empty k v d)) (None v) =\n\
           empty::missing k v d key\n\
         theorem inserted (k : Type) (v : Type) (d : Ord k) (key : k) (val : v)\n\
             (t : OrderedTable k v (ord_leq_at k d))\n\
             : Equal (Option v) (lookup k v d key (insert k v d key val t)) (Some v val) =\n\
           lookup_inserted k v d key val t\n\
         theorem not_inserted (k : Type) (v : Type) (d : Ord k) (key : k) (val : v) (other : k)\n\
             (apart : Not (Equal k other key)) (t : OrderedTable k v (ord_leq_at k d))\n\
             : Equal (Option v) (lookup k v d other (insert k v d key val t)) (lookup k v d other t) =\n\
           lookup_not_inserted k v d key val other apart t\n\
         theorem updated (k : Type) (v : Type) (d : Ord k) (key : k) (change : Option v → v)\n\
             (t : OrderedTable k v (ord_leq_at k d))\n\
             : Equal (OrderedTable k v (ord_leq_at k d)) (update k v d key change t)\n\
                 (insert k v d key (change (lookup k v d key t)) t) =\n\
           updated_is_inserted k v d key change t\n\
         theorem deleted (k : Type) (v : Type) (d : Ord k) (key : k)\n\
             (t : OrderedTable k v (ord_leq_at k d))\n\
             : Equal (Option v) (lookup k v d key (delete k v d key t)) (None v) =\n\
           lookup_deleted k v d key t\n\
         theorem not_deleted (k : Type) (v : Type) (d : Ord k) (key : k) (other : k)\n\
             (apart : Not (Equal k other key)) (t : OrderedTable k v (ord_leq_at k d))\n\
             : Equal (Option v) (lookup k v d other (delete k v d key t)) (lookup k v d other t) =\n\
           lookup_not_deleted k v d key other apart t\n\
         theorem ascends (k : Type) (v : Type) (d : Ord k) (t : OrderedTable k v (ord_leq_at k d))\n\
             : Ascending k v d (to_list k v d t) =\n\
           to_list::ascending k v d t\n\
         theorem listed (k : Type) (v : Type) (d : Ord k) (key : k)\n\
             (t : OrderedTable k v (ord_leq_at k d))\n\
             : Equal (Option v) (lookup k v d key t)\n\
                 (lookup_in k v d key (to_list k v d t)) =\n\
           lookup_listed k v d key t\n\
         theorem shallow (k : Type) (v : Type) (d : Ord k) (t : OrderedTable k v (ord_leq_at k d))\n\
             : IsTrue (leq_nat (two_to (half (depth k v d t))) (Suc (size k v d t))) =\n\
           depth::logarithmic k v d t\n\
         const words : Ord (List Octet) = Ord_instance_List Octet Ord_instance_Octet\n\
         theorem of_octets (v : Type) (key : List Octet) (val : v)\n\
             (t : OrderedTable (List Octet) v (ord_leq_at (List Octet) words))\n\
             : Equal (Option v) (lookup (List Octet) v words key (insert (List Octet) v words key val t))\n\
                 (Some v val) =\n\
           lookup_inserted (List Octet) v words key val t\n\
         theorem one_order (xs : List Octet) (ys : List Octet)\n\
             : Equal Bool (ord_leq_at (List Octet) octets_order xs ys)\n\
                 (ord_leq_at (List Octet) words xs ys) =\n\
           octets_order_agrees xs ys",
    )
    .expect("a client gets the laws");
}

/// A program cannot make a table that is not valid, or search one by another order. Promise
/// class: durable invariant.
///
/// MEASURED: a client that imports the constructor of the table, the tree or a constructor of
/// the tree is refused, and so is one that searches a table by another order than its own; the
/// same client with its own order is accepted. CLAIMED: only the operations make tables. THE
/// GAP: the refusals are for the names of today.
#[test]
fn only_the_operations_make_a_table() {
    let mut env = with(&[TABLE]);
    for hidden in ["MkOrderedTable", "Tree", "Node", "Leaf"] {
        let import = format!("import Data.Collections.OrderedTable ({hidden})");
        let refused = env.elaborate_file(&import).expect_err(hidden);
        assert!(
            format!("{refused:?}").contains(hidden),
            "{hidden}: {refused:?}"
        );
    }
    let search = |order: &str| {
        format!(
            "import Core.Classes.LawfulClasses (Ord, ord_leq_at)\n\
             import Data.Collections.OrderedTable (OrderedTable, lookup)\n\
             fn found (k : Type) (v : Type) (own : Ord k) (other : Ord k) (key : k)\n\
                 (t : OrderedTable k v (ord_leq_at k own)) : Option v = lookup k v {order} key t"
        )
    };
    with(&[TABLE])
        .elaborate_file(&search("own"))
        .expect("its own order");
    with(&[TABLE])
        .elaborate_file(&search("other"))
        .expect_err("another order");
}
