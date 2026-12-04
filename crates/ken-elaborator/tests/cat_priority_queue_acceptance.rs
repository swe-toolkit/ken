//! CAT-PRIORITY-QUEUE tested-computation acceptance.
//!
//! Authority: `spec/50-stdlib/58a-priority-queues.md` and
//! `conformance/stdlib/collections/seed-priority-queue.md`.
//!
//! These tests execute the selected persistent leftist realization through its
//! exact public identities and inspect its private nodes only at a Rust test
//! boundary. They provide finite computational and structural-cost evidence;
//! the provider's private Ken terms separately prove the general semantic laws.
//! A machine-checked complexity theorem remains outside this suite.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::rc::Rc;

use ken_elaborator::{ElabEnv, ElabError};
use ken_interp::eval::{apply, eval, eval_checked, EvalStore, EvalVal};
use ken_kernel::{Decl, GlobalId, KernelError, Term};

include!("support/catalog_private/cat_priority_queue_acceptance.rs");

fn expect_unbound(result: Result<Vec<GlobalId>, ElabError>, expected: &str) {
    match result {
        Err(ElabError::UnboundName { name, .. }) => assert_eq!(name, expected),
        Err(other) => panic!("expected UnboundName for {expected}, got {other:?}"),
        Ok(_) => panic!("private name {expected} unexpectedly resolved"),
    }
}

/// Promise class: durable invariant.
///
/// MEASURED: the provider-only trusted-base set is unchanged after the package
/// roots-loads. CLAIMED: this package introduces no Axiom, postulate, primitive,
/// or trusted carrier. THE GAP: inherited provider assumptions remain inherited
/// and are not reclassified by this zero-new-delta check.
#[test]
fn package_adds_zero_trusted_declarations() {
    let mut env = ElabEnv::new().expect("base environment");
    env.elaborate_module_from_roots(&[catalog_root()], LAWFUL)
        .expect("lawful provider must roots-load");
    let before: BTreeSet<_> = env.env.trusted_base().into_iter().collect();
    env.elaborate_module_from_roots(&[catalog_root()], MODULE)
        .expect("PriorityQueue must roots-load after its provider");
    let after: BTreeSet<_> = env.env.trusted_base().into_iter().collect();
    assert_eq!(before, after, "PriorityQueue must add zero trust");
}

/// Promise class: normative compatibility vector.
///
/// MEASURED: the five operations, selected workers, and representative checked
/// law terms are direct declarations, while public and private identities reach
/// the real selective-import resolver. CLAIMED: the six specified identities
/// are usable while workers and intrinsic proofs remain private. THE GAP: actual
/// export-map closure, including all re-exports, is asserted at the private
/// owner seam in `modules.rs`.
#[test]
fn direct_declarations_and_private_names_reach_the_import_boundary() {
    let (mut env, direct_ids) = load_module();
    let direct_ids: BTreeSet<_> = direct_ids.into_iter().collect();
    let direct_names = env
        .globals
        .iter()
        .filter_map(|(name, id)| {
            let local = name.strip_prefix(&format!("{MODULE}."))?;
            direct_ids.contains(id).then_some(local.to_owned())
        })
        .collect::<BTreeSet<_>>();
    for name in [
        "PriorityQueue",
        "rank",
        "make_node",
        "meld",
        "empty",
        "insert",
        "find_min",
        "pop_min",
        "merge",
        "merge_valid",
        "merge_count",
        "pop_min_global",
        "drain_count",
        "drain_nondecreasing",
        "malformed_cache_refuted",
        "malformed_balance_refuted",
        "malformed_heap_order_refuted",
    ] {
        assert!(
            direct_names.contains(name),
            "missing direct checked declaration {name}"
        );
    }
    let api = Api::from_env(&env);
    assert!(
        !direct_ids.contains(&api.empty_ctor) && !direct_ids.contains(&api.node_ctor),
        "constructors are attached to the direct inductive rather than top-level module items"
    );

    let expected = BTreeSet::from([
        "PriorityQueue".to_owned(),
        "empty".to_owned(),
        "insert".to_owned(),
        "find_min".to_owned(),
        "pop_min".to_owned(),
        "merge".to_owned(),
    ]);
    let mut observed = BTreeSet::new();
    for name in [
        "PriorityQueue",
        "Empty",
        "Node",
        "rank",
        "make_node",
        "meld",
        "empty",
        "insert",
        "find_min",
        "pop_min",
        "merge",
    ] {
        match env.elaborate_file(&format!("import {MODULE} ({name})")) {
            Ok(_) => {
                observed.insert(name.to_owned());
            }
            Err(ElabError::UnboundName { name: rejected, .. }) => {
                assert_eq!(rejected, format!("{MODULE}.{name}"));
            }
            Err(other) => panic!("unexpected selective-import result for {name}: {other:?}"),
        }
    }
    assert_eq!(observed, expected);

    env.elaborate_file(&format!("import {MODULE}"))
        .expect("qualified privacy checks must bind the module prefix");
    env.elaborate_file(
        "import Core.Classes.LawfulClasses (Ord, ord_leq_at)\n\
         import Data.Collections.PriorityQueue (PriorityQueue, empty, merge, pop_min)\n\
         fn cat_pq_privacy_positive (k : Type) (v : Type) (d : Ord k)\n\
           : PriorityQueue k v (ord_leq_at k d) = empty k v d",
    )
    .expect("same-boundary positive public client");
    for private in [
        "Empty",
        "Node",
        "meld",
        "make_node",
        "merge_valid",
        "merge_count",
        "pop_min_global",
        "drain_count",
        "drain_nondecreasing",
    ] {
        expect_unbound(
            env.elaborate_file(&format!("import {MODULE} ({private})")),
            &format!("{MODULE}.{private}"),
        );
    }

    for (private, expression) in [
        (
            "Empty",
            "Data.Collections.PriorityQueue.Empty k v (ord_leq_at k d)",
        ),
        (
            "Node",
            "Data.Collections.PriorityQueue.Node k v (ord_leq_at k d)",
        ),
        (
            "meld",
            "Data.Collections.PriorityQueue.meld k v (ord_leq_at k d) q q",
        ),
        (
            "make_node",
            "Data.Collections.PriorityQueue.make_node k v (ord_leq_at k d)",
        ),
    ] {
        expect_unbound(
            env.elaborate_file(&format!(
                "fn cat_pq_qualified_{private} (k : Type) (v : Type) (d : Ord k) \
                 (q : PriorityQueue k v (ord_leq_at k d)) \
                 : PriorityQueue k v (ord_leq_at k d) = {expression}"
            )),
            &format!("{MODULE}.{private}"),
        );
    }

    // Keep the exact internal identities live for later private-boundary tests.
    assert!(matches!(
        env.env.lookup(api.carrier),
        Some(Decl::Inductive(_))
    ));
    assert!(env.env.constructor(api.empty_ctor).is_some());
    assert!(env.env.constructor(api.node_ctor).is_some());
    for id in [api.rank, api.make_node, api.meld] {
        assert!(matches!(env.env.lookup(id), Some(Decl::Transparent { .. })));
    }
}
