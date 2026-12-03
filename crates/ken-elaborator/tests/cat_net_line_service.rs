//! NETWORK-SERVICE AC-1: the pure policy adds no trusted identities.

use ken_elaborator::ElabEnv;
use ken_kernel::GlobalId;
use std::{collections::BTreeSet, path::PathBuf};

fn trusted(env: &ElabEnv) -> BTreeSet<GlobalId> {
    env.env.trusted_base().into_iter().collect()
}

/// Durable invariant. MEASURED: identities before and after elaborating
/// Capability.Net.LineService in the same environment. CLAIMED: the package
/// and its proofs add no assumptions. GAP: this is a delta, not a claim
/// about the absence of inherited trust or about the effectful example.
#[test]
fn line_service_preserves_the_preloaded_trusted_identity_set() {
    let roots = [PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages")];
    let mut env = ElabEnv::new().expect("prelude");
    for provider in [
        "Data.Numeric.Nat.Arithmetic",
        "Core.Logic.Transport",
        "Core.Classes.LawfulClasses",
        "Core.Logic.OrdResult",
        "Data.Numeric.Nat.Order",
        "Data.Collections.Derived",
        "Data.Collections.List",
    ] {
        env.elaborate_module_from_roots(&roots, provider)
            .unwrap_or_else(|error| panic!("load {provider}: {error:?}"));
    }
    let before = trusted(&env);
    let ids = env
        .elaborate_module_from_roots(&roots, "Capability.Net.LineService")
        .expect("the protocol and its laws check");
    let after = trusted(&env);
    eprintln!(
        "LineService: {} checked ids, trust {} -> {}",
        ids.len(),
        before.len(),
        after.len()
    );
    assert_eq!(
        before, after,
        "the protocol must not add trusted identities"
    );
}
