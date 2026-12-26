//! CAT-DATA-BINARY-BYTES-JOIN: the law of `bytes_join`, and what it trusts. What the
//! function gives when it runs is in `ken-cli`'s test of the same name.

#[path = "support/catalog_or.rs"]
mod catalog_or;

use std::collections::BTreeSet;

use ken_elaborator::ElabEnv;
use ken_kernel::{postulates_reachable, Term};

const MODULE: &str = "Data.Binary.BytesJoin";
const CONTRACTS: &str = "Data.Binary.BytesPrimitiveContracts";

fn load(env: &mut ElabEnv, module: &str) {
    env.elaborate_module_from_roots(&[catalog_or::catalog_root()], module)
        .unwrap_or_else(|error| panic!("{module} loads: {error:?}"));
}

/// AC-1. Promise class: durable invariant.
///
/// MEASURED: a client that states the law for every list of parts, with nothing but
/// public names, checks by the law `octets` of `bytes_join`; the postulates that
/// the law reaches; and the trusted base before and after the module loads.
/// CLAIMED: the law holds for every list, by the two named facts about primitives
/// and no other, and the module declares no axiom. THE GAP: that the primitives do
/// what those two facts say is not proved here.
#[test]
fn the_octets_of_a_join_are_the_octets_of_its_parts() {
    let mut env = ElabEnv::new().expect("prelude");
    for provider in [
        "Data.Collections.Derived",
        "Core.Logic.Transport",
        CONTRACTS,
    ] {
        load(&mut env, provider);
    }
    let before: BTreeSet<_> = env.env.trusted_base().into_iter().collect();
    load(&mut env, MODULE);
    env.execute_loaded_entry_checked_fences(MODULE)
        .expect("the module's fences check");
    let after: BTreeSet<_> = env.env.trusted_base().into_iter().collect();
    assert_eq!(after, before, "the module adds no trust");

    env.elaborate_file(
        "import Data.Binary.BytesJoin (bytes_join)\n\
         import Data.Collections.Derived (list_concat, map)\n\
         theorem client (parts : List Bytes)\n\
             : Equal (List UInt8) (bytes_to_list (bytes_join parts))\n\
                 (list_concat UInt8 (map Bytes (List UInt8) bytes_to_list parts)) =\n\
           (proof octets for bytes_join) parts",
    )
    .expect("a client gets the law as AC-1 states it");

    let postulates = |name: &str| {
        let term = Term::const_(env.globals[name], Vec::new());
        postulates_reachable(&env.env, &term)
    };
    let mut allowed = postulates(&format!("{CONTRACTS}.bytes_concat_list_view"));
    allowed.extend(postulates("list_bytes_roundtrip"));
    assert_eq!(allowed.len(), 2, "each fact is one postulate");
    assert_eq!(
        postulates(&format!("{MODULE}.bytes_join::octets")),
        allowed,
        "what the law trusts"
    );
}
