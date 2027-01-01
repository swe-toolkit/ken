//! APP-COREUTILS-CAT-IS-PROVED: `Data.Binary.EveryOctet`, the step from the 256 octets to one that
//! is not known.

#[path = "support/catalog_or.rs"]
mod catalog_or;

use std::collections::BTreeSet;

use ken_elaborator::{ElabEnv, ElabError};

const MODULE: &str = "Data.Binary.EveryOctet";

fn load(env: &mut ElabEnv, module: &str) {
    env.elaborate_module_from_roots(&[catalog_or::catalog_root()], module)
        .unwrap_or_else(|error| panic!("{module} loads: {error:?}"));
}

/// Promise class: durable invariant. MEASURED: the trusted base before and after the module loads,
/// after what it imports, and its example. CLAIMED: the package rests on no fact of its own about
/// octets. THE GAP: its premise, which a theorem that uses it has to state.
#[test]
fn the_package_adds_no_trust() {
    let mut env = ElabEnv::new().expect("prelude");
    for provider in ["Core.Logic.Transport", "Data.Collections.Derived"] {
        load(&mut env, provider);
    }
    let trusted = |env: &ElabEnv| -> BTreeSet<_> { env.env.trusted_base().into_iter().collect() };
    let before = trusted(&env);
    load(&mut env, MODULE);
    env.execute_loaded_entry_checked_fences(MODULE)
        .expect("the example checks");
    assert_eq!(trusted(&env), before);
}

/// Promise class: durable invariant. MEASURED: a client that claims for an octet below the limit,
/// or for one at most the limit, that `holds_for_an_octet` gives it from a computation of all
/// cases, with the limits 256, 255, 1 and 0. CLAIMED: the list has every code from 0 to 255 and no
/// other, so a claim that fails for one of them is refused. THE GAP: that each code stands in the
/// list once, which no theorem needs.
#[test]
fn a_claim_that_fails_for_one_octet_is_refused() {
    let client = |claim: &str| -> Result<(), ElabError> {
        let unit = format!(
            "import Core.Classes.LawfulClasses (IsTrue, bool_not)\n\n\
             import {MODULE} (holds_for_an_octet, is_octet)\n\n\
             fn fits (x : UInt8) : Bool = {claim}\n\n\
             theorem for_any (x : UInt8) (known : IsTrue (is_octet x)) : IsTrue (fits x) =\n  \
               holds_for_an_octet fits x Proved known\n"
        );
        let mut env = ElabEnv::new().expect("prelude");
        env.elaborate_isolated_file_strict_v1(&[catalog_or::catalog_root()], &unit)
            .map(|_| ())
    };
    for (claim, holds) in [
        ("leq_int (uint8_to_int x) 255", true),
        ("leq_int (uint8_to_int x) 254", false),
        ("leq_int 0 (uint8_to_int x)", true),
        ("leq_int 1 (uint8_to_int x)", false),
        ("bool_not (eq_int (uint8_to_int x) 128)", false),
    ] {
        match client(claim) {
            Ok(()) => assert!(holds, "{claim} was accepted"),
            Err(ElabError::KernelRejected { .. }) => assert!(!holds, "{claim} was refused"),
            Err(other) => panic!("{claim}: {other:?}"),
        }
    }
}
