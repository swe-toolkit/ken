use std::{collections::BTreeSet, path::PathBuf};

use ken_elaborator::ElabEnv;
use ken_kernel::GlobalId;

/// Durable invariant. MEASURED: the kernel's nonempty trusted identity set is
/// unchanged across the package load. CLAIMED: the checked policy adds no
/// assumptions. GAP: provider trust is inherited; the exact provider preload
/// isolates the policy's contribution and makes no claim about host execution.
#[test]
fn supervisor_package_adds_no_trusted_identities() {
    let roots = [PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages")];
    let mut env = ElabEnv::new().expect("strict prelude");
    for provider in [
        "Data.Numeric.Nat.Arithmetic",
        "Core.Logic.Transport",
        "Core.Classes.LawfulClasses",
        "Data.Numeric.Nat.Order",
        "Data.Collections.Derived",
        "Data.Collections.List",
    ] {
        env.elaborate_module_from_roots(&roots, provider)
            .unwrap_or_else(|error| panic!("preload {provider}: {error:?}"));
    }
    let before: BTreeSet<GlobalId> = env.env.trusted_base().into_iter().collect();
    assert!(!before.is_empty(), "the pre-source floor must be present");
    let checked = env
        .elaborate_module_from_roots(&roots, "Capability.Process.Supervisor")
        .expect("check the transition and all its proofs");
    assert!(
        !checked.is_empty(),
        "the package must contribute checked declarations"
    );
    let after: BTreeSet<GlobalId> = env.env.trusted_base().into_iter().collect();
    eprintln!("Supervisor trust: {} -> {}", before.len(), after.len());
    assert_eq!(after, before, "Supervisor changed the trusted identity set");
}
