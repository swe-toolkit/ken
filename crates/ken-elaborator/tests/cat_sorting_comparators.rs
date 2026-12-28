//! APP-COREUTILS-SORT-KEYS-AND-MODES: the laws of `Algorithm.Sorting.Comparators` and
//! `Data.Text.VersionOrder`, and what they trust. Which order `version_leq` is, is in
//! `ken-cli`'s test `cat_coreutils_sort`, on recorded output of GNU `sort -V`.

#[path = "support/catalog_or.rs"]
mod catalog_or;

use std::collections::BTreeSet;

use ken_elaborator::ElabEnv;

fn load(env: &mut ElabEnv, module: &str) {
    env.elaborate_module_from_roots(&[catalog_or::catalog_root()], module)
        .unwrap_or_else(|error| panic!("{module} loads: {error:?}"));
}

/// The modules that both import, loaded first, so that the comparison of trust is about the
/// two modules only.
fn providers() -> ElabEnv {
    let mut env = ElabEnv::new().expect("prelude");
    for provider in [
        "Core.Classes.LawfulClasses",
        "Data.Collections.Derived",
        "Algorithm.Sorting.MergeSort",
    ] {
        load(&mut env, provider);
    }
    env
}

/// The frame's deliverable, "proved" and "no new axiom". Promise class: durable invariant.
///
/// MEASURED: the trusted base before and after both modules load, and that their examples
/// check. CLAIMED: neither module declares an axiom. THE GAP: the laws of the numbers and
/// octets that they rest on come from `Core.Classes.LawfulClasses`, with its own axioms.
#[test]
fn both_modules_add_no_trust() {
    let mut env = providers();
    let trusted = |env: &ElabEnv| -> BTreeSet<_> { env.env.trusted_base().into_iter().collect() };
    let before = trusted(&env);
    for module in ["Algorithm.Sorting.Comparators", "Data.Text.VersionOrder"] {
        load(&mut env, module);
        env.execute_loaded_entry_checked_fences(module)
            .unwrap_or_else(|error| panic!("the fences of {module} check: {error:?}"));
        assert_eq!(trusted(&env), before, "{module} adds no trust");
    }
}

/// The frame's deliverable, "so `merge_sort_agrees` holds for it". Promise class: durable
/// invariant.
///
/// MEASURED: a client that makes an order from any two lawful comparators, one of them read
/// from a key and in reverse or not, and gets the agreement of the two sorts for it from
/// public names; and the same for the order of versions. CLAIMED: the laws of the parts are
/// enough, in the form in which `merge_sort_agrees` takes them. THE GAP: the client says
/// nothing of which order the parts are.
#[test]
fn an_order_made_from_lawful_parts_serves_merge_sort() {
    let mut env = providers();
    load(&mut env, "Algorithm.Sorting.Comparators");
    load(&mut env, "Data.Text.VersionOrder");
    env.elaborate_file(
        "import Algorithm.Sorting.Comparators\n\
           (Total, Transitive, all_equivalent, by_key, then_by, turned)\n\
         import Algorithm.Sorting.MergeSort (merge_sort, merge_sort_agrees)\n\
         import Data.Collections.Derived (sort)\n\
         import Data.Text.VersionOrder (version_leq)\n\
         fn made (a : Type) (b : Type) (key : a → b) (p : b → b → Bool) (q : a → a → Bool)\n\
             (r : Bool) : a → a → Bool =\n\
           then_by a (by_key a b key (turned b p r)) (then_by a q (all_equivalent a))\n\
         theorem client (a : Type) (b : Type) (key : a → b) (p : b → b → Bool)\n\
             (q : a → a → Bool) (r : Bool) (pt : Total b p) (pn : Transitive b p)\n\
             (qt : Total a q) (qn : Transitive a q) (xs : List a)\n\
             : Equal (List a) (merge_sort a (made a b key p q r) xs)\n\
                 (sort a (made a b key p q r) xs) =\n\
           merge_sort_agrees a (made a b key p q r)\n\
             (then_by::total a (by_key a b key (turned b p r)) (then_by a q (all_equivalent a))\n\
               (by_key::total a b key (turned b p r) (turned::total b p pt r))\n\
               (then_by::total a q (all_equivalent a) qt (all_equivalent::total a)))\n\
             (then_by::transitive a (by_key a b key (turned b p r))\n\
               (then_by a q (all_equivalent a))\n\
               (by_key::transitive a b key (turned b p r) (turned::transitive b p pn r))\n\
               (then_by::transitive a q (all_equivalent a) qn (all_equivalent::transitive a)))\n\
             xs\n\
         theorem versions (xs : List Bytes)\n\
             : Equal (List Bytes) (merge_sort Bytes version_leq xs) (sort Bytes version_leq xs) =\n\
           merge_sort_agrees Bytes version_leq version_leq::total version_leq::transitive xs",
    )
    .expect("a client gets the laws");
}
