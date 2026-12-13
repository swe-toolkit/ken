//! Private-registry leg of the priority-queue Ord fixture.

use ken_elaborator::ElabEnv;
use ken_kernel::GlobalId;

#[path = "../../tests/support/cat_pq_ord_fixture.rs"]
mod cat_pq_ord_fixture;

const LAWFUL: &str = "Core.Classes.LawfulClasses";

fn canonical_ord_nat_id(env: &ElabEnv) -> GlobalId {
    let ord = env.globals[&format!("{LAWFUL}.Ord")];
    let nat = env.globals["Nat"];
    let mut matches = env
        .class_env
        .instances
        .iter()
        .filter_map(|((class, head), info)| {
            (env.globals.get(class) == Some(&ord) && env.globals.get(head) == Some(&nat))
                .then_some(info.instance_id)
        });
    let id = matches.next().expect("canonical Ord Nat instance");
    assert!(matches.next().is_none(), "exactly one canonical Ord Nat");
    id
}

/// Promise class: durable invariant. Distinct spellings must not add an
/// instance at the same checked Ord and Nat identities in this fixture.
/// MEASURED: one resolved identity, and the shared fixture's key names it.
/// CLAIMED: the runtime leg uses that identity, not a spelling-key lookup
/// in the instance registry. GAP: the runtime leg runs in another crate.
#[test]
fn canonical_ord_nat_selection_is_unique_and_named() {
    let mut env = ElabEnv::new().expect("closed prelude");
    env.elaborate_module_from_roots(
        &[std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages")],
        "Data.Collections.PriorityQueue",
    )
    .expect("PriorityQueue must elaborate through its declared provider import");
    cat_pq_ord_fixture::elaborate_ord_fixture(&mut env);
    assert_eq!(
        canonical_ord_nat_id(&env),
        env.globals[cat_pq_ord_fixture::CANONICAL_ORD_NAT_KEY],
        "the pinned key must name the unique resolved Ord Nat instance"
    );
}
